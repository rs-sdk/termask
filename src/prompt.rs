// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! The base [`Prompt`] type and its shared prompt machinery.
//!
//! # Architecture notes
//!
//! Per-prompt state lives in a [`PromptState`] implementor `S` stored
//! alongside the shared core; the base loop calls trait hooks during event
//! dispatch. Public `on`/`once`/`emit` are preserved for observers — their
//! callbacks are payload-only and cannot mutate the prompt.
//!
//! All prompt state is behind a `RefCell`, so methods take `&self`. This
//! enables the synchronous `press_*` driving API used by the test suite.
//! The [`Prompt::prompt`] future is therefore `!Send`; run it with
//! `futures::executor::block_on`, `tokio::task::spawn_local`, or any
//! single-threaded executor.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::task::{Context, Poll};

use futures::channel::mpsc;
use futures::StreamExt;

use crate::ansi::{cursor, erase, SHOW_CURSOR};
use crate::key::{InputEvent, Key, KeyInput};
use crate::output::Output;
use crate::settings::{is_accessible, is_action_key, Action};
use crate::signal::AbortSignal;
use crate::utils::{diff_lines, get_columns, get_rows};
use crate::validation::{SharedValidate, ValidationOutcome};
use crate::wrap::wrap_hard;

/// Prompt lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermaskState {
    Initial,
    Active,
    Cancel,
    Submit,
    Error,
    Validating,
}

impl TermaskState {
    /// The string form (`'initial'`, `'active'`, ...).
    pub fn as_str(self) -> &'static str {
        match self {
            TermaskState::Initial => "initial",
            TermaskState::Active => "active",
            TermaskState::Cancel => "cancel",
            TermaskState::Submit => "submit",
            TermaskState::Error => "error",
            TermaskState::Validating => "validating",
        }
    }
}

/// Result of [`Prompt::prompt`]: `Ok(value)` on submit (value may be `None`),
/// `Err(Cancel)` on cancel.
pub type PromptResult<T> = Result<Option<T>, crate::utils::Cancel>;

/// Events emitted by a prompt.
#[derive(Debug, Clone)]
pub enum PromptEvent<T> {
    Initial(Option<T>),
    Active(Option<T>),
    Cancel(Option<T>),
    Submit(Option<T>),
    Error(Option<T>),
    Validating(Option<T>),
    Cursor(Action),
    Key(Option<String>, Key),
    Value(Option<T>),
    UserInput(String),
    Confirm(bool),
    Finalize,
    BeforePrompt,
}

/// Event kinds for [`Prompt::on`]/[`Prompt::once`]/[`Prompt::emit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    Initial,
    Active,
    Cancel,
    Submit,
    Error,
    Validating,
    Cursor,
    Key,
    Value,
    UserInput,
    Confirm,
    Finalize,
    BeforePrompt,
}

impl<T> PromptEvent<T> {
    fn kind(&self) -> EventKind {
        match self {
            PromptEvent::Initial(_) => EventKind::Initial,
            PromptEvent::Active(_) => EventKind::Active,
            PromptEvent::Cancel(_) => EventKind::Cancel,
            PromptEvent::Submit(_) => EventKind::Submit,
            PromptEvent::Error(_) => EventKind::Error,
            PromptEvent::Validating(_) => EventKind::Validating,
            PromptEvent::Cursor(_) => EventKind::Cursor,
            PromptEvent::Key(_, _) => EventKind::Key,
            PromptEvent::Value(_) => EventKind::Value,
            PromptEvent::UserInput(_) => EventKind::UserInput,
            PromptEvent::Confirm(_) => EventKind::Confirm,
            PromptEvent::Finalize => EventKind::Finalize,
            PromptEvent::BeforePrompt => EventKind::BeforePrompt,
        }
    }
}

type SubscriberCb<T> = Box<dyn FnMut(PromptEvent<T>)>;

pub(crate) struct Subscriber<T> {
    kind: EventKind,
    once: bool,
    cb: SubscriberCb<T>,
}

/// Readline-equivalent line editor for `track = true` prompts.
///
/// Indices are **character** indices (unlike readline, which counts UTF-16
/// code units; see crate docs).
#[derive(Debug, Default)]
pub(crate) struct LineEditor {
    pub line: String,
    pub cursor: usize,
}

impl LineEditor {
    fn len(&self) -> usize {
        self.line.chars().count()
    }

    /// `write(text)`: replace the whole line, cursor at end.
    pub fn write(&mut self, text: &str) {
        self.line = text.to_string();
        self.cursor = self.len();
    }

    /// Insert `text` at the cursor (readline inserts the emitted `char`).
    fn insert(&mut self, text: &str) {
        let byte_pos = char_to_byte(&self.line, self.cursor);
        self.line.insert_str(byte_pos, text);
        self.cursor += text.chars().count();
    }

    /// Backspace: delete the character before the cursor.
    fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let start = char_to_byte(&self.line, self.cursor - 1);
        let end = char_to_byte(&self.line, self.cursor);
        self.line.replace_range(start..end, "");
        self.cursor -= 1;
    }

    /// Delete: remove the character at the cursor.
    fn delete(&mut self) {
        if self.cursor >= self.len() {
            return;
        }
        let start = char_to_byte(&self.line, self.cursor);
        let end = char_to_byte(&self.line, self.cursor + 1);
        self.line.replace_range(start..end, "");
    }

    fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    fn move_right(&mut self) {
        if self.cursor < self.len() {
            self.cursor += 1;
        }
    }

    fn move_home(&mut self) {
        self.cursor = 0;
    }

    fn move_end(&mut self) {
        self.cursor = self.len();
    }

    /// ctrl+u: clear the whole line.
    fn clear(&mut self) {
        self.line.clear();
        self.cursor = 0;
    }

    /// ctrl+k: kill from cursor to end of line.
    fn kill_to_end(&mut self) {
        let byte_pos = char_to_byte(&self.line, self.cursor);
        self.line.truncate(byte_pos);
    }

    /// ctrl+w: delete the word before the cursor.
    fn delete_word_back(&mut self) {
        let chars: Vec<char> = self.line.chars().collect();
        let mut i = self.cursor.min(chars.len());
        while i > 0 && chars[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !chars[i - 1].is_whitespace() {
            i -= 1;
        }
        let start = char_to_byte(&self.line, i);
        let end = char_to_byte(&self.line, self.cursor);
        self.line.replace_range(start..end, "");
        self.cursor = i;
    }
}

/// Byte offset of char-index `idx` in `s`.
pub(crate) fn char_to_byte(s: &str, idx: usize) -> usize {
    s.char_indices().nth(idx).map(|(b, _)| b).unwrap_or(s.len())
}

/// Shared prompt state common to all prompt types.
pub struct Shared<T> {
    pub state: TermaskState,
    pub error: String,
    pub value: Option<T>,
    pub user_input: String,
    /// Cursor position reported for tracked prompts.
    pub cursor: usize,
    pub track: bool,
    pub accessible_override: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<T>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Arc<dyn Output>,
    pub signal: Option<AbortSignal>,

    // Internal machinery.
    pub(crate) editor: LineEditor,
    pub(crate) closed: bool,
    /// Set by hooks that need `close()` mid-event (e.g. confirm's y/n).
    pub(crate) close_requested: bool,
    pub(crate) started: bool,
    /// Whether the submit/cancel resolvers are armed: controls whether
    /// close() emits cursor.show.
    pub(crate) armed: bool,
    pub(crate) prev_frame: String,
    pub(crate) subscribers: Vec<Subscriber<T>>,
    pub(crate) result: Option<PromptResult<T>>,
    pub(crate) event_tx: Option<mpsc::UnboundedSender<InputEvent>>,
    /// Deferred `set_user_input` calls made by hooks. Drained by the base
    /// after each hook dispatch so `on_user_input` can't recurse.
    pub(crate) pending_user_input: std::collections::VecDeque<(String, bool)>,
    /// Which state's `cursor.show` was already written by an early submit
    /// (select-key), so `close_inner` doesn't emit it twice.
    pub(crate) cursor_show_for: Option<TermaskState>,
    /// An in-flight async validation. While present the prompt is in
    /// `'validating'` state and keypresses are dropped.
    pub(crate) pending_validation: Option<PendingValidation>,
    /// Set by [`RenderContext::clear_user_input`] (e.g. password's
    /// `clearOnError` render path). Drained by [`Prompt::render_inner`]
    /// right after the render callback returns.
    pub(crate) clear_user_input_requested: Cell<bool>,
}

/// State carried across the async-validation await in `handle_keypress`.
pub(crate) struct PendingValidation {
    pub fut: crate::validation::ValidateFuture,
    /// The `char`/`key` of the return keypress, replayed through
    /// `key_tail` once validation resolves (the key handler continues
    /// after the `await`).
    pub char: Option<String>,
    pub key: Key,
    /// Resolution recorded by [`Prompt::validation_progress`]; lets the
    /// stored future be consumed exactly once.
    pub result: Option<Result<ValidationOutcome, String>>,
}

impl<T: Clone> Shared<T> {
    /// Default-initialized shared state; prompt constructors fill in the
    /// option-derived fields afterwards.
    pub(crate) fn base(
        track: bool,
        input: Option<Arc<dyn KeyInput>>,
        output: Arc<dyn Output>,
    ) -> Self {
        Shared {
            state: TermaskState::Initial,
            error: String::new(),
            value: None,
            user_input: String::new(),
            cursor: 0,
            track,
            accessible_override: None,
            initial_user_input: None,
            validate: None,
            input,
            output,
            signal: None,
            editor: LineEditor::default(),
            closed: false,
            close_requested: false,
            started: false,
            armed: false,
            prev_frame: String::new(),
            subscribers: Vec::new(),
            result: None,
            event_tx: None,
            pending_user_input: std::collections::VecDeque::new(),
            cursor_show_for: None,
            pending_validation: None,
            clear_user_input_requested: Cell::new(false),
        }
    }

    /// Set the value and emit a `'value'` event.
    pub(crate) fn set_value(&mut self, value: Option<T>) {
        self.value = value;
        let event = PromptEvent::Value(self.value.clone());
        self.emit_public(event);
    }

    /// `emit` restricted to public subscribers (hook handlers are
    /// dispatched separately).
    pub(crate) fn emit_public(&mut self, event: PromptEvent<T>) {
        let kind = event.kind();
        let mut i = 0;
        while i < self.subscribers.len() {
            if self.subscribers[i].kind != kind {
                i += 1;
                continue;
            }
            let once = self.subscribers[i].once;
            let cb = &mut self.subscribers[i].cb;
            cb(event.clone());
            if once {
                self.subscribers.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Ask the base loop to close the prompt after the current dispatch.
    pub fn request_close(&mut self) {
        self.close_requested = true;
    }

    /// `set_user_input(value, write)` as seen by hooks: updates the field
    /// immediately and queues the `userInput` event + readline write for the
    /// base to dispatch after the current hook returns (avoids reentrant
    /// `on_user_input` calls).
    pub fn set_user_input(&mut self, value: &str, write: bool) {
        self.user_input = value.to_string();
        self.pending_user_input
            .push_back((value.to_string(), write));
    }

    /// `clear_user_input` as seen by hooks.
    pub fn clear_user_input(&mut self) {
        self.editor.clear();
        self.cursor = 0;
        self.set_user_input("", false);
    }

    /// Emitting `'submit'` (as used by select-key) fires the submit event
    /// and runs the armed resolver effects **without** `close()`. The rest
    /// of the key handler still runs — finalize fires and `close()` writes
    /// the newline and re-emits `submit`.
    pub fn submit_early(&mut self) {
        if self.armed && self.cursor_show_for != Some(TermaskState::Submit) {
            self.output.write(SHOW_CURSOR);
            self.cursor_show_for = Some(TermaskState::Submit);
        }
        if let Some(input) = &self.input {
            let _ = input.set_raw_mode(false);
        }
        let value = self.value.clone();
        self.emit_public(PromptEvent::Submit(value.clone()));
        // The promise resolves on the first 'submit' emit; a later
        // 'cancel' in the same keypress cannot override it.
        if self.result.is_none() {
            self.result = Some(Ok(value));
        }
        if let Some(tx) = &self.event_tx {
            let _ = tx.unbounded_send(InputEvent::Closed);
        }
    }
}

/// Per-prompt state and behavior hooks.
pub struct Inner<T, S> {
    pub shared: Shared<T>,
    pub extra: S,
    pub render: Option<RenderFn<T, S>>,
}

/// Render callback type: receives a [`RenderContext`] each frame.
pub type RenderFn<T, S> =
    Box<dyn for<'a, 'b> FnMut(&'b mut RenderContext<'a, T, S>) -> Option<String>>;

/// Context passed to render callbacks.
pub struct RenderContext<'a, T, S> {
    pub shared: &'a Shared<T>,
    pub extra: &'a S,
}

impl<'a, T, S: PromptState<T>> RenderContext<'a, T, S> {
    pub fn state(&self) -> TermaskState {
        self.shared.state
    }
    pub fn error(&self) -> &str {
        &self.shared.error
    }
    pub fn value(&self) -> Option<&T> {
        self.shared.value.as_ref()
    }
    pub fn user_input(&self) -> &str {
        &self.shared.user_input
    }
    pub fn cursor(&self) -> usize {
        self.extra.cursor(self.shared)
    }
    pub fn user_input_with_cursor(&self) -> String {
        self.extra.user_input_with_cursor(self.shared)
    }
    pub fn accessible(&self) -> bool {
        is_accessible(self.shared.accessible_override)
    }

    /// Clears the tracked input after this frame renders (e.g. password's
    /// `clearOnError` path), without re-rendering.
    pub fn clear_user_input(&self) {
        self.shared.clear_user_input_requested.set(true);
    }
}

/// Behavior hooks for a concrete prompt type.
pub trait PromptState<T> {
    /// Whether this key should delete the tracked char before the hook
    /// runs (`ctrl+h` is written to readline first).
    fn is_action_key(&self, char: Option<&str>, key: &Key) -> bool {
        let _ = key;
        char == Some("\t")
    }

    /// `should_submit` — whether `return` submits.
    fn should_submit(&mut self, _shared: &mut Shared<T>, _char: Option<&str>, _key: &Key) -> bool {
        true
    }

    /// `on('cursor')` handler.
    fn on_cursor(&mut self, _shared: &mut Shared<T>, _action: Action) {}

    /// `on('key')` handler.
    fn on_key(&mut self, _shared: &mut Shared<T>, _char: Option<&str>, _key: &Key) {}

    /// `on('userInput')` handler.
    fn on_user_input(&mut self, _shared: &mut Shared<T>, _input: &str) {}

    /// `on('confirm')` handler.
    fn on_confirm(&mut self, _shared: &mut Shared<T>, _confirm: bool) {}

    /// `on('finalize')` handler.
    fn on_finalize(&mut self, _shared: &mut Shared<T>) {}

    /// `cursor` getter used by render contexts and [`Prompt::cursor`].
    fn cursor(&self, shared: &Shared<T>) -> usize {
        shared.cursor
    }

    /// `user_input_with_cursor` getter.
    fn user_input_with_cursor(&self, shared: &Shared<T>) -> String {
        shared.user_input.clone()
    }
}

/// Per-prompt state for a bare [`Prompt`], which tests and embedders can
/// instantiate directly.
#[derive(Debug, Default, Clone, Copy)]
pub struct BaseState;

impl<T: Clone> PromptState<T> for BaseState {}

/// Options for [`BasePrompt`].
pub struct BaseOptions<T> {
    pub render: RenderFn<T, BaseState>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<T>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// The unmodified base prompt.
pub type BasePrompt<T> = Prompt<T, BaseState>;

impl<T: Clone> BasePrompt<T> {
    pub fn new(opts: BaseOptions<T>) -> Self {
        Self::with_track(opts, true)
    }

    /// Constructs the base prompt with optional readline line tracking;
    /// `track = false` disables it (cursor alias events fire instead).
    pub fn with_track(opts: BaseOptions<T>, track: bool) -> Self {
        let mut shared = Shared::base(
            track,
            Some(opts.input.unwrap_or_else(crate::prompts::default_input)),
            opts.output.unwrap_or_else(crate::prompts::default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = opts.initial_user_input;
        shared.validate = opts.validate;
        shared.signal = opts.signal;
        Prompt::from_inner(Inner {
            shared,
            extra: BaseState,
            render: Some(opts.render),
        })
    }
}

/// The prompt type: shared core + per-type state.
pub struct Prompt<T, S: PromptState<T>> {
    inner: RefCell<Inner<T, S>>,
}

impl<T, S> Prompt<T, S>
where
    T: Clone,
    S: PromptState<T>,
{
    /// Build a prompt from parts (used by each prompt type's `new`).
    pub(crate) fn from_inner(inner: Inner<T, S>) -> Self {
        Prompt {
            inner: RefCell::new(inner),
        }
    }

    // ---------------- public getters ----------------

    pub fn state(&self) -> TermaskState {
        self.inner.borrow().shared.state
    }

    pub fn error(&self) -> String {
        self.inner.borrow().shared.error.clone()
    }

    pub fn value(&self) -> Option<T> {
        self.inner.borrow().shared.value.clone()
    }

    pub fn user_input(&self) -> String {
        self.inner.borrow().shared.user_input.clone()
    }

    /// The `cursor` getter (delegates to the prompt state's view).
    pub fn cursor(&self) -> usize {
        let inner = self.inner.borrow();
        inner.extra.cursor(&inner.shared)
    }

    /// `user_input_with_cursor` getter.
    pub fn user_input_with_cursor(&self) -> String {
        let inner = self.inner.borrow();
        inner.extra.user_input_with_cursor(&inner.shared)
    }

    /// Whether accessible mode is enabled for this prompt.
    pub fn accessible(&self) -> bool {
        is_accessible(self.inner.borrow().shared.accessible_override)
    }

    /// Access the per-prompt state (e.g. date segment info).
    pub fn with_extra<R>(&self, f: impl FnOnce(&S) -> R) -> R {
        f(&self.inner.borrow().extra)
    }

    /// Mutable access to both shared state and per-prompt state — used by
    /// prompt constructors to run setup that needs both (e.g. date's
    /// `#refresh`, which writes `user_input` and `value`).
    pub(crate) fn with_inner_mut<R>(&self, f: impl FnOnce(&mut Inner<T, S>) -> R) -> R {
        f(&mut self.inner.borrow_mut())
    }

    /// Mutable access to per-prompt state between events.
    pub fn with_extra_mut<R>(&self, f: impl FnOnce(&mut S) -> R) -> R {
        f(&mut self.inner.borrow_mut().extra)
    }

    /// Subscribe to an event. The callback receives a cloned
    /// [`PromptEvent`] payload and cannot mutate the prompt.
    pub fn on(&self, kind: EventKind, cb: impl FnMut(PromptEvent<T>) + 'static) {
        self.inner.borrow_mut().shared.subscribers.push(Subscriber {
            kind,
            once: false,
            cb: Box::new(cb),
        });
    }

    /// Subscribe once.
    pub fn once(&self, kind: EventKind, cb: impl FnMut(PromptEvent<T>) + 'static) {
        self.inner.borrow_mut().shared.subscribers.push(Subscriber {
            kind,
            once: true,
            cb: Box::new(cb),
        });
    }

    /// Emit an event. Events the prompt itself listens to
    /// (`key`, `cursor`, `confirm`, `userInput`, `finalize`) are routed
    /// through the same hook dispatch as real keypresses. Other events go
    /// straight to public subscribers.
    pub fn emit(&self, event: PromptEvent<T>) {
        match event {
            PromptEvent::Key(char, key) => {
                let mut inner = self.inner.borrow_mut();
                Self::emit_key(&mut inner, char.as_deref(), &key);
            }
            PromptEvent::Cursor(action) => {
                let mut inner = self.inner.borrow_mut();
                Self::emit_cursor(&mut inner, action);
            }
            PromptEvent::Confirm(confirm) => {
                let mut inner = self.inner.borrow_mut();
                Self::emit_confirm(&mut inner, confirm);
            }
            PromptEvent::UserInput(input) => {
                let mut guard = self.inner.borrow_mut();
                let inner = &mut *guard;
                if !inner.shared.closed {
                    inner.extra.on_user_input(&mut inner.shared, &input);
                    Self::drain_user_input(inner);
                    inner.shared.emit_public(PromptEvent::UserInput(input));
                    Self::drain_user_input(inner);
                }
            }
            PromptEvent::Finalize => {
                let mut inner = self.inner.borrow_mut();
                Self::emit_finalize(&mut inner);
            }
            other => {
                self.inner.borrow_mut().shared.emit_public(other);
            }
        }
    }

    /// The prompt result once closed, if any.
    pub fn result(&self) -> Option<PromptResult<T>> {
        self.inner.borrow().shared.result.clone()
    }

    /// Take the result, consuming it.
    pub fn take_result(&self) -> Option<PromptResult<T>> {
        self.inner.borrow_mut().shared.result.take()
    }

    /// Drain any user-input events queued outside key dispatch (used by
    /// constructors like date's `#refresh`).
    pub(crate) fn pump_user_input(&self) {
        let mut inner = self.inner.borrow_mut();
        Self::drain_user_input(&mut inner);
    }

    /// `clear_user_input` — clears the readline line and emits `userInput('')`.
    /// Public so [`crate::prompts::password::PasswordPrompt::clear`] can use it.
    pub fn clear_user_input(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.shared.editor.clear();
        inner.shared.cursor = 0;
        Self::set_user_input_inner(&mut inner, Some(""), false);
    }

    /// Public synchronous start: raw mode, reader thread (when the prompt is
    /// driven by [`Prompt::prompt`]), initial input, first render.
    /// Returns `false` if the prompt already resolved (pre-aborted signal).
    pub fn start(&self) -> bool {
        self.ensure_started(None)
    }

    // ---------------- lifecycle ----------------

    fn ensure_started(&self, event_tx: Option<mpsc::UnboundedSender<InputEvent>>) -> bool {
        let mut inner = self.inner.borrow_mut();
        if inner.shared.started {
            return inner.shared.result.is_none();
        }

        // Pre-aborted signal: cancel immediately, before any rendering or
        // raw-mode changes.
        if let Some(signal) = &inner.shared.signal {
            if signal.aborted() {
                inner.shared.state = TermaskState::Cancel;
                drop(inner);
                self.close_inner();
                return false;
            }
        }

        inner.shared.event_tx = event_tx;
        inner.shared.started = true;

        // Raw mode + reader thread for keypress input.
        if let Some(input) = inner.shared.input.clone() {
            let _ = input.set_raw_mode(true);
            if let Some(tx) = inner.shared.event_tx.clone() {
                let reader_input = input.clone();
                std::thread::spawn(move || loop {
                    match reader_input.read_event() {
                        Ok(Some(ev)) => {
                            if tx.unbounded_send(ev).is_err() {
                                break;
                            }
                        }
                        Ok(None) | Err(_) => {
                            let _ = tx.unbounded_send(InputEvent::End);
                            break;
                        }
                    }
                });
            }
        }

        // initialUserInput
        if let Some(initial) = inner.shared.initial_user_input.clone() {
            Self::set_user_input_inner(&mut inner, Some(initial.as_str()), true);
        }

        // First render: writes cursor.hide + frame, flips state to 'active'.
        Self::render_inner(&mut inner);
        inner.shared.armed = true;
        true
    }

    /// Run the prompt to completion.
    ///
    /// The returned future is `!Send` (see module docs).
    pub async fn prompt(&self) -> PromptResult<T> {
        let (tx, mut rx) = mpsc::unbounded();
        if !self.ensure_started(Some(tx)) {
            return self.take_result().unwrap_or(Err(crate::utils::CANCEL));
        }

        let mut abort_fut = self
            .inner
            .borrow()
            .shared
            .signal
            .as_ref()
            .map(|s| s.aborted_future());

        loop {
            // While an async validation is in flight, race it against the
            // event stream and the abort signal — keypresses arriving
            // during 'validating' are dropped inside `handle_keypress`.
            if self.is_validating() {
                enum Step {
                    Event(Option<InputEvent>),
                    Abort,
                    Validated,
                }
                let val = self.validation_progress();
                futures::pin_mut!(val);
                let next = rx.next();
                futures::pin_mut!(next);
                let step = match abort_fut.take() {
                    Some(abort) => {
                        match futures::future::select(futures::future::select(next, val), abort)
                            .await
                        {
                            futures::future::Either::Left((
                                futures::future::Either::Left((ev, _)),
                                abort_back,
                            )) => {
                                abort_fut = Some(abort_back);
                                Step::Event(ev)
                            }
                            futures::future::Either::Left((
                                futures::future::Either::Right(((), _)),
                                abort_back,
                            )) => {
                                abort_fut = Some(abort_back);
                                Step::Validated
                            }
                            futures::future::Either::Right((_, _)) => Step::Abort,
                        }
                    }
                    None => match futures::future::select(next, val).await {
                        futures::future::Either::Left((ev, _)) => Step::Event(ev),
                        futures::future::Either::Right(((), _)) => Step::Validated,
                    },
                };
                match step {
                    Step::Event(event) => match event {
                        Some(InputEvent::Key(key)) => {
                            self.handle_keypress(key.char.clone(), &key).await
                        }
                        Some(InputEvent::Resize) => self.render(),
                        Some(InputEvent::End) => self.on_input_end(),
                        Some(InputEvent::Closed) | None => break,
                    },
                    Step::Abort => {
                        self.handle_abort();
                        break;
                    }
                    Step::Validated => {
                        self.drive_pending_validation().await;
                        if self.inner.borrow().shared.result.is_some() {
                            break;
                        }
                        continue;
                    }
                }
            } else {
                let event = match &mut abort_fut {
                    Some(fut) => {
                        let next = rx.next();
                        futures::pin_mut!(next);
                        match futures::future::select(next, &mut *fut).await {
                            futures::future::Either::Left((ev, _)) => ev,
                            futures::future::Either::Right((_, _)) => {
                                self.handle_abort();
                                None
                            }
                        }
                    }
                    None => rx.next().await,
                };

                match event {
                    Some(InputEvent::Key(key)) => {
                        self.handle_keypress(key.char.clone(), &key).await
                    }
                    Some(InputEvent::Resize) => self.render(),
                    Some(InputEvent::End) => self.on_input_end(),
                    Some(InputEvent::Closed) | None => break,
                }
            }

            if self.inner.borrow().shared.result.is_some() {
                break;
            }
        }

        // Release the reader thread.
        if let Some(input) = self.inner.borrow().shared.input.clone() {
            input.request_stop();
        }
        if let Some(tx) = self.inner.borrow_mut().shared.event_tx.take() {
            drop(tx);
        }

        self.take_result().unwrap_or(Err(crate::utils::CANCEL))
    }

    /// Synchronously drive one key event — the test-friendly equivalent of
    /// `input.emit('keypress', char, key)` while `prompt()` is running.
    /// Starts the prompt lazily if needed.
    pub async fn press_key(&self, key: Key) {
        // `ensure_started` returns false once the prompt has resolved —
        // close() removes the keypress listener, so late events are ignored.
        if !self.ensure_started(None) {
            return;
        }
        self.handle_keypress(key.char.clone(), &key).await;
        self.finish_if_closed();
    }

    /// Drive a key given char + name, e.g.
    /// `input.emit('keypress', char, { name })`.
    pub async fn press(&self, char: Option<&str>, name: Option<&str>) {
        let key = Key {
            char: char.map(|s| s.to_string()),
            name: name.map(|s| s.to_string()),
            ..Key::default()
        };
        self.press_key(key).await;
    }

    /// Drive a single character keypress (`input.emit('keypress', 'x', {name:'x'})`).
    pub async fn press_char(&self, c: char) {
        self.press_key(Key::ch(c)).await;
    }

    /// Drive a resize event (`output.emit('resize')`).
    pub fn press_resize(&self) {
        if !self.ensure_started(None) {
            return;
        }
        self.render();
    }

    /// Drive an input-end event (`input.close()` + resume).
    pub fn press_end(&self) {
        if !self.ensure_started(None) {
            return;
        }
        self.on_input_end();
    }

    /// Drive the abort signal's effect.
    pub fn press_abort(&self) {
        if !self.ensure_started(None) {
            return;
        }
        self.handle_abort();
    }

    /// Assign `value` directly. Unlike [`Shared::set_value`] this does not
    /// emit a `'value'` event.
    pub fn set_value(&self, value: Option<T>) {
        self.inner.borrow_mut().shared.value = value;
    }

    /// Whether an async validation is currently in flight.
    pub fn is_validating(&self) -> bool {
        self.inner.borrow().shared.pending_validation.is_some()
    }

    fn take_pending_validation(&self) -> Option<PendingValidation> {
        self.inner.borrow_mut().shared.pending_validation.take()
    }

    /// A future that resolves once the stored pending validation has
    /// produced its result. Polls the stored future in place; the result
    /// is recorded so [`Self::drive_pending_validation`] never re-polls
    /// a completed future. Resolves immediately when nothing is pending.
    fn validation_progress(&self) -> impl std::future::Future<Output = ()> + '_ {
        futures::future::poll_fn(move |cx| {
            let mut inner = self.inner.borrow_mut();
            let Some(pv) = inner.shared.pending_validation.as_mut() else {
                return Poll::Ready(());
            };
            if pv.result.is_some() {
                return Poll::Ready(());
            }
            match pv.fut.as_mut().poll(cx) {
                Poll::Ready(res) => {
                    pv.result = Some(res);
                    Poll::Ready(())
                }
                Poll::Pending => Poll::Pending,
            }
        })
    }

    /// Complete a stored pending validation: apply the result, replay
    /// the submit tail (`key_tail`), and finish the keypress.
    ///
    /// `prompt()` drives this itself; tests call it explicitly after a
    /// `'validating'` keypress.
    pub async fn drive_pending_validation(&self) -> bool {
        let Some(mut pv) = self.take_pending_validation() else {
            return false;
        };
        let res = match pv.result.take() {
            Some(res) => res,
            None => pv.fut.await,
        };
        {
            let mut inner = self.inner.borrow_mut();
            Self::apply_validation(&mut inner, res);
            Self::key_tail(&mut inner, pv.char.as_deref(), &pv.key, true);
        }
        self.finish_keypress().await;
        true
    }

    fn finish_if_closed(&self) {
        let mut inner = self.inner.borrow_mut();
        if inner.shared.closed && inner.shared.result.is_none() {
            Self::finalize_result(&mut inner);
        }
    }

    fn finalize_result(inner: &mut Inner<T, S>) {
        // First resolution wins (select-key's early `emit('submit')` beats
        // a later cancel in the same keypress).
        if inner.shared.result.is_none() {
            inner.shared.result = Some(if inner.shared.state == TermaskState::Cancel {
                Err(crate::utils::CANCEL)
            } else {
                Ok(inner.shared.value.clone())
            });
        }
        // Wake prompt() if it's parked on the channel.
        if let Some(tx) = &inner.shared.event_tx {
            let _ = tx.unbounded_send(InputEvent::Closed);
        }
    }

    // ---------------- internals ----------------

    fn handle_abort(&self) {
        // Abort handling: state=cancel, finalize, render, close.
        let should = {
            let mut inner = self.inner.borrow_mut();
            if inner.shared.state == TermaskState::Submit
                || inner.shared.state == TermaskState::Cancel
                || inner.shared.closed
            {
                false
            } else {
                inner.shared.state = TermaskState::Cancel;
                Self::emit_finalize(&mut inner);
                true
            }
        };
        if should {
            self.render();
            self.close_inner();
        }
    }

    fn on_input_end(&self) {
        let should = {
            let mut inner = self.inner.borrow_mut();
            if inner.shared.state == TermaskState::Submit
                || inner.shared.state == TermaskState::Cancel
            {
                false
            } else {
                inner.shared.state = TermaskState::Cancel;
                Self::emit_finalize(&mut inner);
                true
            }
        };
        if should {
            self.render();
            self.close_inner();
        }
    }

    /// Close the prompt.
    ///
    /// This has **no idempotence guard**: every call writes `'\n'` and
    /// re-emits the state event to whatever subscribers remain (none after
    /// the first call, since subscribers are cleared). Confirm's
    /// `y`/`n` path calls `close()` mid-keypress and the end of the key
    /// handler calls it again — producing the double newline.
    fn close_inner(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.shared.closed = true;

        // '\n' is written before setRawMode(false).
        inner.shared.output.write("\n");
        if let Some(input) = inner.shared.input.clone() {
            let _ = input.set_raw_mode(false);
            input.request_stop();
        }

        // Emit the state event with the value to public subscribers.
        let state = inner.shared.state;
        let value = inner.shared.value.clone();
        let event = match state {
            TermaskState::Cancel => PromptEvent::Cancel(value),
            TermaskState::Submit => PromptEvent::Submit(value),
            TermaskState::Error => PromptEvent::Error(value),
            TermaskState::Validating => PromptEvent::Validating(value),
            TermaskState::Active => PromptEvent::Active(value),
            TermaskState::Initial => PromptEvent::Initial(value),
        };
        inner.shared.emit_public(event);

        if inner.shared.armed && inner.shared.cursor_show_for != Some(state) {
            inner.shared.output.write(SHOW_CURSOR);
            inner.shared.cursor_show_for = Some(state);
        }

        inner.shared.subscribers.clear();
        Self::finalize_result(&mut inner);
    }

    /// `set_user_input` orchestration: field + userInput event (hook + public)
    /// + optional readline write.
    fn set_user_input_inner(inner: &mut Inner<T, S>, value: Option<&str>, write: bool) {
        inner.shared.user_input = value.unwrap_or("").to_string();
        if !inner.shared.closed {
            let input = inner.shared.user_input.clone();
            inner.extra.on_user_input(&mut inner.shared, &input);
            inner.shared.emit_public(PromptEvent::UserInput(input));
        }
        if write && inner.shared.track {
            let text = inner.shared.user_input.clone();
            inner.shared.editor.write(&text);
            inner.shared.cursor = inner.shared.editor.cursor;
        }
    }

    /// Drain [`Shared::pending_user_input`] queued by hooks, dispatching each
    /// entry exactly like `set_user_input` (field already set; emit event;
    /// then readline write). Loops until empty in case a hook re-queues.
    fn drain_user_input(inner: &mut Inner<T, S>) {
        let mut guard = 0;
        while let Some((input, write)) = inner.shared.pending_user_input.pop_front() {
            guard += 1;
            if guard > 64 {
                // Pathological requeue loop; bail to avoid hanging.
                break;
            }
            if inner.shared.closed {
                continue;
            }
            inner.shared.user_input = input.clone();
            inner.extra.on_user_input(&mut inner.shared, &input);
            inner.shared.emit_public(PromptEvent::UserInput(input));
            if write && inner.shared.track {
                inner.shared.editor.write(&inner.shared.user_input.clone());
                inner.shared.cursor = inner.shared.editor.cursor;
            }
        }
    }

    /// Emit finalize to hook + public subscribers (skipped once closed).
    fn emit_finalize(inner: &mut Inner<T, S>) {
        if inner.shared.closed {
            return;
        }
        inner.extra.on_finalize(&mut inner.shared);
        inner.shared.emit_public(PromptEvent::Finalize);
        Self::drain_user_input(inner);
    }

    /// Dispatch a cursor action: hook first, then public subscribers.
    fn emit_cursor(inner: &mut Inner<T, S>, action: Action) {
        if inner.shared.closed {
            return;
        }
        inner.extra.on_cursor(&mut inner.shared, action);
        Self::drain_user_input(inner);
        inner.shared.emit_public(PromptEvent::Cursor(action));
        Self::drain_user_input(inner);
    }

    /// Dispatch a key event: hook first, then public subscribers.
    fn emit_key(inner: &mut Inner<T, S>, char: Option<&str>, key: &Key) {
        if inner.shared.closed {
            return;
        }
        inner.extra.on_key(&mut inner.shared, char, key);
        Self::drain_user_input(inner);
        inner
            .shared
            .emit_public(PromptEvent::Key(char.map(|s| s.to_string()), key.clone()));
        Self::drain_user_input(inner);
    }

    fn emit_confirm(inner: &mut Inner<T, S>, confirm: bool) {
        if inner.shared.closed {
            return;
        }
        inner.extra.on_confirm(&mut inner.shared, confirm);
        Self::drain_user_input(inner);
        inner.shared.emit_public(PromptEvent::Confirm(confirm));
        Self::drain_user_input(inner);
    }

    /// Render a frame with diffing and cursor restoration.
    fn render_inner(inner: &mut Inner<T, S>) {
        let columns = get_columns(&*inner.shared.output);
        let frame_raw = {
            let mut ctx = RenderContext {
                shared: &inner.shared,
                extra: &inner.extra,
            };
            match inner.render.as_mut() {
                Some(render) => render(&mut ctx).unwrap_or_default(),
                None => String::new(),
            }
        };
        // A render callback may request `clear_user_input` (password's
        // `clearOnError`). Apply it now — after the frame was computed.
        if inner.shared.clear_user_input_requested.replace(false) {
            inner.shared.editor.clear();
            inner.shared.cursor = 0;
            Self::set_user_input_inner(inner, Some(""), false);
        }
        let frame = wrap_hard(&frame_raw, columns);
        if frame == inner.shared.prev_frame {
            return;
        }

        if inner.shared.state == TermaskState::Initial {
            inner.shared.output.write("\u{1b}[?25l");
        } else {
            let diff = diff_lines(&inner.shared.prev_frame, &frame);
            let rows = get_rows(&*inner.shared.output);
            Self::restore_cursor(inner);
            if let Some(diff) = diff {
                let diff_offset_after = diff.num_lines_after.saturating_sub(rows);
                let diff_offset_before = diff.num_lines_before.saturating_sub(rows);
                let diff_line = diff.lines.iter().copied().find(|&l| l >= diff_offset_after);

                let Some(diff_line) = diff_line else {
                    inner.shared.prev_frame = frame;
                    return;
                };

                if diff.lines.len() == 1 {
                    inner.shared.output.write(&cursor::move_rel(
                        0,
                        diff_line as isize - diff_offset_before as isize,
                    ));
                    inner.shared.output.write(&erase::lines(1));
                    let lines: Vec<&str> = frame.split('\n').collect();
                    if let Some(line) = lines.get(diff_line) {
                        inner.shared.output.write(line);
                    }
                    let lines_len = lines.len();
                    inner.shared.prev_frame = frame;
                    inner.shared.output.write(&cursor::move_rel(
                        0,
                        lines_len as isize - diff_line as isize - 1,
                    ));
                    return;
                } else if diff.lines.len() > 1 {
                    let diff_line = if diff_offset_after < diff_offset_before {
                        diff_offset_after
                    } else {
                        let adjusted = diff_line - diff_offset_before;
                        if adjusted > 0 {
                            inner
                                .shared
                                .output
                                .write(&cursor::move_rel(0, adjusted as isize));
                        }
                        diff_line
                    };
                    inner.shared.output.write(&erase::down(1));
                    let lines: Vec<&str> = frame.split('\n').collect();
                    let start = diff_line.min(lines.len());
                    inner.shared.output.write(&lines[start..].join("\n"));
                    inner.shared.prev_frame = frame;
                    return;
                }
            }
            inner.shared.output.write(&erase::down(1));
        }

        inner.shared.output.write(&frame);
        if inner.shared.state == TermaskState::Initial {
            inner.shared.state = TermaskState::Active;
        }
        inner.shared.prev_frame = frame;
    }

    fn restore_cursor(inner: &mut Inner<T, S>) {
        let columns = get_columns(&*inner.shared.output);
        let lines = wrap_hard(&inner.shared.prev_frame, columns)
            .split('\n')
            .count()
            .saturating_sub(1);
        inner
            .shared
            .output
            .write(&cursor::move_rel(-999, -(lines as isize)));
    }

    /// `render` on resize / explicit calls.
    pub fn render(&self) {
        let mut inner = self.inner.borrow_mut();
        Self::render_inner(&mut inner);
    }

    /// The full key-press handler.
    // The prompt future is `!Send` by design (RefCell state, !Send render
    // callbacks); borrows are always dropped before each `.await`.
    #[allow(clippy::await_holding_refcell_ref)]
    async fn handle_keypress(&self, char: Option<String>, key: &Key) {
        {
            let mut inner = self.inner.borrow_mut();
            if inner.shared.state == TermaskState::Validating {
                return;
            }

            let char_ref = char.as_deref().filter(|c| !c.is_empty());

            // Track-mode line sync: readline has already processed the key
            // (updating editor.line/editor.cursor) before the key handler runs.
            if inner.shared.track && key.name.as_deref() != Some("return") {
                Self::editor_handle_key(&mut inner.shared.editor, char_ref, key);
                if key.name.is_some() && inner.extra.is_action_key(char_ref, key) {
                    // Delete the char the editor just inserted
                    // (e.g. autocomplete's tab).
                    inner.shared.editor.backspace();
                }
                inner.shared.cursor = inner.shared.editor.cursor;
                let line = inner.shared.editor.line.clone();
                Self::set_user_input_inner(&mut inner, Some(&line), false);
            }

            if inner.shared.state == TermaskState::Error {
                inner.shared.state = TermaskState::Active;
            }

            // cursor events (aliases only when not tracking)
            if let Some(name) = key.name.as_deref() {
                if !inner.shared.track {
                    if let Some(action) = alias_action(name) {
                        Self::emit_cursor(&mut inner, action);
                    }
                }
                if let Some(action) = Action::from_key_name(name) {
                    Self::emit_cursor(&mut inner, action);
                }
            }

            // confirm event on y/n
            if let Some(c) = char_ref {
                let lower = c.to_lowercase();
                if lower == "y" || lower == "n" {
                    Self::emit_confirm(&mut inner, lower == "y");
                }
            }

            // key event
            Self::emit_key(&mut inner, char_ref, key);

            // return → maybe submit (with validation)
            let mut submit_attempt = false;
            if key.name.as_deref() == Some("return")
                && Self::should_submit(&mut inner, char_ref, key)
            {
                submit_attempt = true;
                // `set_user_input` emits `userInput` synchronously, so
                // hooks like multi-line's newline insertion update `value`
                // before `validate` reads it. Drain the deferred queue here
                // to preserve that ordering.
                Self::drain_user_input(&mut inner);
                let mut pending: Option<crate::validation::ValidateFuture> = None;
                if let Some(validate) = inner.shared.validate.clone() {
                    let value = inner.shared.value.clone();
                    let mut fut = validate.validate(value);
                    // Poll once with a noop waker: ready → sync path;
                    // pending → 'validating' state (async path).
                    let waker = futures::task::noop_waker();
                    let mut cx = Context::from_waker(&waker);
                    match fut.as_mut().poll(&mut cx) {
                        Poll::Ready(res) => {
                            Self::apply_validation(&mut inner, res);
                        }
                        Poll::Pending => {
                            pending = Some(fut);
                        }
                    }
                }
                if pending.is_some() {
                    // Set 'validating' and render; the rest of the keypress
                    // (cancel check, finalize, close) runs when the stored
                    // future is driven to completion.
                    inner.shared.state = TermaskState::Validating;
                    inner.shared.pending_validation = Some(PendingValidation {
                        fut: pending.take().unwrap(),
                        char: char.clone(),
                        key: key.clone(),
                        result: None,
                    });
                    drop(inner);
                    self.render();
                    return;
                }
            }

            Self::key_tail(&mut inner, char.as_deref(), key, submit_attempt);
        }

        self.finish_keypress().await;
    }

    /// `should_submit` call (split borrows: hooks get `&mut S` + `&mut Shared`).
    fn should_submit(inner: &mut Inner<T, S>, char: Option<&str>, key: &Key) -> bool {
        inner.extra.should_submit(&mut inner.shared, char, key)
    }

    /// Everything `handle_keypress` does after the submit/validation step:
    /// submit-state promotion, the cancel-key check, and the deferred
    /// user-input drain.
    fn key_tail(inner: &mut Inner<T, S>, char: Option<&str>, key: &Key, submit_attempt: bool) {
        if submit_attempt && inner.shared.state != TermaskState::Error {
            inner.shared.state = TermaskState::Submit;
        }

        // cancel key
        let candidates = [char, key.name.as_deref(), key.sequence.as_deref()];
        if is_action_key(
            candidates.into_iter().flatten().filter(|s| !s.is_empty()),
            Action::Cancel,
        ) {
            inner.shared.state = TermaskState::Cancel;
        }

        // `should_submit`/`set_user_input` calls made outside `emit`
        // (e.g. multi-line's newline insertion) drain here.
        Self::drain_user_input(inner);
    }

    /// Shared tail of `handle_keypress`: emit finalize, render, close.
    async fn finish_keypress(&self) {
        // A hook that called close() mid-dispatch (confirm's y/n) has
        // already cleared subscribers, so finalize and the remaining emits
        // are no-ops — but the end-of-keypress close() still runs (writing
        // the second '\n').
        let mid_close = {
            let mut inner = self.inner.borrow_mut();
            if inner.shared.close_requested {
                inner.shared.close_requested = false;
                true
            } else {
                false
            }
        };
        if mid_close {
            self.close_inner();
        }
        {
            let mut inner = self.inner.borrow_mut();
            let done = inner.shared.state == TermaskState::Submit
                || inner.shared.state == TermaskState::Cancel;
            if done {
                Self::emit_finalize(&mut inner);
            }
        }
        self.render();
        {
            let inner = self.inner.borrow_mut();
            let done = inner.shared.state == TermaskState::Submit
                || inner.shared.state == TermaskState::Cancel;
            if done {
                drop(inner);
                self.close_inner();
            }
        }
        self.finish_if_closed();
    }

    fn apply_validation(inner: &mut Inner<T, S>, res: Result<ValidationOutcome, String>) {
        let problem = match res {
            Ok(ValidationOutcome::Valid) => None,
            // An empty-string problem is treated as no problem (valid).
            Ok(ValidationOutcome::Invalid(msg)) if msg.is_empty() => None,
            Ok(ValidationOutcome::Invalid(msg)) => Some(msg),
            Err(err) => {
                if err.is_empty() {
                    Some("Validation failed".to_string())
                } else {
                    Some(err)
                }
            }
        };
        if let Some(problem) = problem {
            inner.shared.error = problem;
            inner.shared.state = TermaskState::Error;
            // For tracked prompts the editor already tracks user_input,
            // so writing it again would be a no-op.
        }
    }

    /// Readline's own line editing for tracked prompts.
    fn editor_handle_key(editor: &mut LineEditor, char: Option<&str>, key: &Key) {
        let name = key.name.as_deref();

        match name {
            Some("backspace") => {
                editor.backspace();
                return;
            }
            Some("delete") => {
                editor.delete();
                return;
            }
            Some("left") => {
                editor.move_left();
                return;
            }
            Some("right") => {
                editor.move_right();
                return;
            }
            Some("home") => {
                editor.move_home();
                return;
            }
            Some("end") => {
                editor.move_end();
                return;
            }
            _ => {}
        }

        if key.ctrl {
            if let Some(n) = name {
                match n {
                    "a" => editor.move_home(),
                    "e" => editor.move_end(),
                    "b" => editor.move_left(),
                    "f" => editor.move_right(),
                    "h" => editor.backspace(),
                    "u" => editor.clear(),
                    "k" => editor.kill_to_end(),
                    "w" => editor.delete_word_back(),
                    _ => {}
                }
            }
            return;
        }

        // Printable insertion.
        if let Some(c) = char {
            if c.is_empty() || c.starts_with('\u{1b}') {
                return;
            }
            match name {
                Some("return") | Some("escape") | Some("up") | Some("down") | Some("pageup")
                | Some("pagedown") => return,
                _ => {}
            }
            editor.insert(c);
        }
    }
}

/// Look up a key name in the alias map only (used when `!track`).
fn alias_action(key: &str) -> Option<Action> {
    crate::settings::settings().aliases.get(key).copied()
}
