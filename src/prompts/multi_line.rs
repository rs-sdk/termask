// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Unlike the tracked prompts, this prompt manages `userInput`/`cursor`
//! itself (`track = false`): arrows move a text cursor via
//! [`find_text_cursor`], characters are inserted at the cursor, and
//! `return` inserts a newline unless double-pressed at the end (or Tab
//! moves focus to the submit button when `show_submit` is set).

use std::sync::Arc;

use crate::ansi::inverse;
use crate::key::{Key, KeyInput};
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared, TermaskState};
use crate::signal::AbortSignal;
use crate::utils::find_text_cursor;
use crate::validation::SharedValidate;

use super::{default_input, default_output};

/// Which part of a `show_submit` multi-line prompt has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    #[default]
    Editor,
    Submit,
}

/// Options for [`MultiLinePrompt`].
pub struct MultiLineOptions {
    pub render: RenderFn<String, MultiLineState>,
    pub accessible: Option<bool>,
    /// Used as the initial user input when `initial_user_input` is `None`.
    pub initial_value: Option<String>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<String>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
    pub placeholder: Option<String>,
    pub default_value: Option<String>,
    /// Show a submit target toggled with Tab.
    pub show_submit: Option<bool>,
}

/// Per-prompt state for the multi-line prompt.
pub struct MultiLineState {
    pub show_submit: bool,
    last_key_was_return: bool,
    /// Which part currently has focus.
    pub focused: Focus,
    default_value: Option<String>,
}

pub type MultiLinePrompt = Prompt<String, MultiLineState>;

/// Whether the input is a control character (checks the first `char`; see
/// crate docs for the UTF-16 index-unit difference).
fn is_control_character(char: &str) -> bool {
    let Some(c) = char.chars().next() else {
        return false;
    };
    let code = c as u32;
    code == 0x7f || (code < 0x20 && char != "\t" && char != "\n")
}

/// Splice `insert` into `text` at char-index `cursor`.
fn splice_at(text: &str, cursor: usize, insert: &str) -> String {
    let byte_pos = crate::prompt::char_to_byte(text, cursor);
    let mut out = String::with_capacity(text.len() + insert.len());
    out.push_str(&text[..byte_pos]);
    out.push_str(insert);
    out.push_str(&text[byte_pos..]);
    out
}

/// Remove the char at char-index `idx`.
fn remove_char_at(text: &str, idx: usize) -> String {
    let start = crate::prompt::char_to_byte(text, idx);
    let end = crate::prompt::char_to_byte(text, idx + 1);
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(&text[end..]);
    out
}

impl MultiLineState {
    /// Insert text at the cursor.
    fn insert_at_cursor(&mut self, shared: &mut Shared<String>, char: &str) {
        if shared.user_input.is_empty() {
            shared.set_user_input(char, false);
            return;
        }
        let new = splice_at(&shared.user_input, shared.cursor, char);
        shared.set_user_input(&new, false);
    }

    /// Move the text cursor for a navigation action.
    fn handle_cursor(&mut self, shared: &mut Shared<String>, action: &str) {
        let text = shared.value.clone().unwrap_or_default();
        let (dx, dy) = match action {
            "up" => (0, -1),
            "down" => (0, 1),
            "left" => (-1, 0),
            "right" => (1, 0),
            _ => return,
        };
        shared.cursor = find_text_cursor(shared.cursor, dx, dy, &text);
    }
}

impl Prompt<String, MultiLineState> {
    pub fn new(opts: MultiLineOptions) -> Self {
        let initial_user_input = opts.initial_user_input.or(opts.initial_value);
        let mut shared = Shared::base(
            false,
            Some(opts.input.unwrap_or_else(default_input)),
            opts.output.unwrap_or_else(default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = initial_user_input.clone();
        shared.validate = opts.validate;
        shared.signal = opts.signal;
        if let Some(initial) = &initial_user_input {
            // Initialize the text cursor at the end of the initial input.
            shared.cursor = initial.chars().count();
        }

        let extra = MultiLineState {
            show_submit: opts.show_submit.unwrap_or(false),
            last_key_was_return: false,
            focused: Focus::Editor,
            default_value: opts.default_value,
        };
        let prompt = Prompt::from_inner(Inner {
            shared,
            extra,
            render: Some(opts.render),
        });
        prompt.pump_user_input();
        prompt
    }
}

impl PromptState<String> for MultiLineState {
    fn on_key(&mut self, shared: &mut Shared<String>, char: Option<&str>, key: &Key) {
        if let Some(name) = key.name.as_deref() {
            if matches!(name, "up" | "down" | "left" | "right") {
                self.last_key_was_return = false;
                self.handle_cursor(shared, name);
                // With char indices the cursor is always on a valid boundary
                // (unlike UTF-16 surrogate pairs).
                return;
            }
        }
        if char == Some("\t") && self.show_submit {
            self.focused = match self.focused {
                Focus::Editor => Focus::Submit,
                Focus::Submit => Focus::Editor,
            };
            return;
        }
        if key.name.as_deref() == Some("return") {
            return;
        }
        self.last_key_was_return = false;
        if key.name.as_deref() == Some("backspace") && shared.cursor > 0 {
            let start = shared.cursor - 1;
            let new = remove_char_at(&shared.user_input, start);
            shared.set_user_input(&new, false);
            shared.cursor = start;
            return;
        }
        if key.name.as_deref() == Some("delete")
            && shared.cursor < shared.user_input.chars().count()
        {
            let new = remove_char_at(&shared.user_input, shared.cursor);
            shared.set_user_input(&new, false);
            return;
        }
        if let Some(c) = char {
            if !is_control_character(c) {
                if self.show_submit && self.focused == Focus::Submit {
                    self.focused = Focus::Editor;
                }
                self.insert_at_cursor(shared, c);
                shared.cursor += c.chars().count();
            }
        }
    }

    fn should_submit(
        &mut self,
        shared: &mut Shared<String>,
        _char: Option<&str>,
        _key: &Key,
    ) -> bool {
        if self.show_submit {
            if self.focused == Focus::Submit {
                return true;
            }
            self.insert_at_cursor(shared, "\n");
            shared.cursor += 1;
            return false;
        }
        let was_return = self.last_key_was_return;
        self.last_key_was_return = true;
        let len = shared.user_input.chars().count();
        if was_return && shared.cursor == len {
            // Remove the trailing newline when submitting at the end.
            let prev = crate::prompt::char_to_byte(&shared.user_input, shared.cursor - 1);
            let next = crate::prompt::char_to_byte(&shared.user_input, shared.cursor);
            if &shared.user_input[prev..next] == "\n" {
                let mut new = String::with_capacity(shared.user_input.len());
                new.push_str(&shared.user_input[..prev]);
                new.push_str(&shared.user_input[next..]);
                shared.set_user_input(&new, false);
                shared.cursor -= 1;
            }
            return true;
        }
        self.insert_at_cursor(shared, "\n");
        shared.cursor += 1;
        false
    }

    fn on_user_input(&mut self, shared: &mut Shared<String>, input: &str) {
        shared.set_value(Some(input.to_string()));
    }

    fn on_finalize(&mut self, shared: &mut Shared<String>) {
        if shared.value.as_deref().is_none_or(|v| v.is_empty()) {
            shared.value = self.default_value.clone();
        }
        if shared.value.is_none() {
            shared.value = Some(String::new());
        }
    }

    fn user_input_with_cursor(&self, shared: &Shared<String>) -> String {
        if shared.state == TermaskState::Submit {
            return shared.user_input.clone();
        }
        let user_input = &shared.user_input;
        let chars: Vec<char> = user_input.chars().collect();
        if shared.cursor >= chars.len() {
            return format!("{user_input}█");
        }
        let pre: String = chars[..shared.cursor].iter().collect();
        let cursor_char = chars[shared.cursor];
        let rest: String = chars[shared.cursor + 1..].iter().collect();
        if cursor_char == '\n' {
            return format!("{pre}█\n{rest}");
        }
        format!("{pre}{}{rest}", inverse(&cursor_char.to_string()))
    }
}
