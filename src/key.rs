// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Keyboard input abstraction.
//!
//! [`Key`] describes a single keypress (the emitted `char` plus key
//! metadata) and [`InputEvent`] is what the prompt loop consumes
//! (key, resize, end-of-input).
//!
//! [`KeyInput`] methods take `&self` (interior mutability) so a single input
//! can be shared between the consumer and a reader thread via `Arc`.
//!
//! ```
//! use termask::key::{Key, ScriptedInput};
//!
//! let input = ScriptedInput::new();
//! input.push_key(Key::ch('x'));
//! assert_eq!(input.len(), 1);
//! ```

use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// A single keypress: the emitted `char` plus key metadata.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Key {
    /// The literal character(s) emitted, if any (`None` when absent).
    /// May be a control sequence like `'\x03'` or a multi-char string such as
    /// `'escape'` when produced by a custom input source.
    pub char: Option<String>,
    /// The key name (`'return'`, `'backspace'`, `'up'`, `'x'`, ...).
    pub name: Option<String>,
    /// The raw escape sequence, if any.
    pub sequence: Option<String>,
    pub ctrl: bool,
    pub shift: bool,
    pub meta: bool,
    pub super_key: bool,
}

impl Key {
    /// A plain printable character key (e.g. `Key::ch('x')`).
    pub fn ch(c: char) -> Self {
        Key {
            char: Some(c.to_string()),
            name: Some(c.to_string()),
            ..Key::default()
        }
    }

    /// A named key with no character payload (e.g. `Key::named("return")`).
    pub fn named(name: &str) -> Self {
        Key {
            name: Some(name.to_string()),
            ..Key::default()
        }
    }

    /// A key carrying both a character and a name.
    pub fn with_char(mut self, c: char) -> Self {
        self.char = Some(c.to_string());
        self
    }

    /// A control-character key like Ctrl+C (`'\x03'`, name `'c'`, ctrl).
    pub fn ctrl_char(sequence: &str, name: &str) -> Self {
        Key {
            char: Some(sequence.to_string()),
            name: Some(name.to_string()),
            sequence: Some(sequence.to_string()),
            ctrl: true,
            ..Key::default()
        }
    }
}

/// Events delivered by an [`KeyInput`] to the prompt loop.
#[derive(Debug, Clone)]
pub enum InputEvent {
    Key(Key),
    /// Terminal was resized (stdout `resize` event).
    Resize,
    /// The input stream ended (stdin EOF / closed pipe).
    End,
    /// The prompt was closed programmatically; tells `prompt()` to return.
    Closed,
}

/// Source of input events. Implemented by [`CrosstermInput`] for real
/// terminals and by test doubles.
pub trait KeyInput: Send + Sync {
    /// Read the next event, blocking. `Ok(None)` signals end-of-input or a
    /// request to stop (see [`KeyInput::request_stop`]).
    fn read_event(&self) -> io::Result<Option<InputEvent>>;

    /// Non-blocking variant. Returns `Ok(None)` when no event is available.
    fn try_read_event(&self) -> io::Result<Option<InputEvent>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "try_read_event not implemented",
        ))
    }

    /// Enable/disable raw mode. Only meaningful for TTY inputs.
    fn set_raw_mode(&self, enabled: bool) -> io::Result<()>;

    /// Whether this input is an interactive TTY.
    fn is_tty(&self) -> bool;

    /// Ask a blocked `read_event` to return `Ok(None)` promptly.
    /// Default implementation does nothing.
    fn request_stop(&self) {}
}

/// [`KeyInput`] backed by `crossterm` reading from stdin.
pub struct CrosstermInput {
    tty: bool,
    interrupt: Option<Arc<AtomicBool>>,
}

impl CrosstermInput {
    /// Create an input reading key events from stdin.
    ///
    /// Always carries an interrupt flag so [`KeyInput::request_stop`] can
    /// unblock a parked `read_event` (otherwise the reader thread would stay
    /// blocked in `crossterm::event::poll` after the prompt closes).
    pub fn stdin() -> Self {
        let flag = Arc::new(AtomicBool::new(false));
        CrosstermInput {
            tty: stdin_is_tty(),
            interrupt: Some(flag),
        }
    }

    /// Create an input with an explicit interrupt flag.
    pub fn with_interrupt() -> (Self, Arc<AtomicBool>) {
        let flag = Arc::new(AtomicBool::new(false));
        (
            CrosstermInput {
                tty: stdin_is_tty(),
                interrupt: Some(flag.clone()),
            },
            flag,
        )
    }
}

fn stdin_is_tty() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}

impl KeyInput for CrosstermInput {
    fn read_event(&self) -> io::Result<Option<InputEvent>> {
        loop {
            if let Some(flag) = &self.interrupt {
                if flag.load(Ordering::SeqCst) {
                    return Ok(None);
                }
            }
            // With an interrupt flag, poll in short slices so request_stop is
            // observed promptly; otherwise block ~indefinitely.
            let timeout = if self.interrupt.is_some() {
                Duration::from_millis(50)
            } else {
                Duration::from_secs(3600)
            };
            match crossterm::event::poll(timeout) {
                Ok(true) => match crossterm::event::read() {
                    Ok(crossterm::event::Event::Key(ev)) => {
                        return Ok(Some(InputEvent::Key(key_from_crossterm(ev))))
                    }
                    Ok(crossterm::event::Event::Resize(_, _)) => {
                        return Ok(Some(InputEvent::Resize))
                    }
                    Ok(_) => continue,
                    Err(e) => return Err(e),
                },
                Ok(false) => continue,
                Err(e) => return Err(e),
            }
        }
    }

    fn set_raw_mode(&self, enabled: bool) -> io::Result<()> {
        if !self.tty {
            return Ok(());
        }
        if enabled {
            crossterm::terminal::enable_raw_mode()
        } else {
            crossterm::terminal::disable_raw_mode()
        }
    }

    fn is_tty(&self) -> bool {
        self.tty
    }

    fn request_stop(&self) {
        if let Some(flag) = &self.interrupt {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

fn key_from_crossterm(ev: crossterm::event::KeyEvent) -> Key {
    use crossterm::event::{KeyCode, KeyModifiers};

    let mods = ev.modifiers;
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let mut shift = mods.contains(KeyModifiers::SHIFT);
    let meta = mods.contains(KeyModifiers::ALT);

    let (name, sequence, char) = match ev.code {
        KeyCode::Enter => ("return".to_string(), "\r".to_string(), None),
        KeyCode::Backspace => ("backspace".to_string(), "\x7f".to_string(), None),
        KeyCode::Delete => ("delete".to_string(), "\x1b[3~".to_string(), None),
        KeyCode::Left => ("left".to_string(), "\x1b[D".to_string(), None),
        KeyCode::Right => ("right".to_string(), "\x1b[C".to_string(), None),
        KeyCode::Up => ("up".to_string(), "\x1b[A".to_string(), None),
        KeyCode::Down => ("down".to_string(), "\x1b[B".to_string(), None),
        KeyCode::Home => ("home".to_string(), "\x1b[H".to_string(), None),
        KeyCode::End => ("end".to_string(), "\x1b[F".to_string(), None),
        KeyCode::PageUp => ("pageup".to_string(), "\x1b[5~".to_string(), None),
        KeyCode::PageDown => ("pagedown".to_string(), "\x1b[6~".to_string(), None),
        KeyCode::Tab => ("tab".to_string(), "\t".to_string(), Some('\t')),
        KeyCode::BackTab => {
            shift = true;
            ("tab".to_string(), "\x1b[Z".to_string(), Some('\t'))
        }
        KeyCode::Esc => ("escape".to_string(), "\x1b".to_string(), None),
        KeyCode::Char(' ') => ("space".to_string(), " ".to_string(), Some(' ')),
        KeyCode::Char(c) => {
            if ctrl {
                // Node readline reports ctrl+<letter> with the control
                // character as the sequence.
                let seq = ctrl_sequence(c);
                let name = c.to_ascii_lowercase().to_string();
                return Key {
                    char: Some(seq.clone()),
                    name: Some(name),
                    sequence: Some(seq),
                    ctrl: true,
                    shift,
                    meta,
                    super_key: false,
                };
            }
            // Non-ASCII-printable characters get no `name`, matching
            // readline behavior relied upon by multi-select (U+3000).
            // Letters report their lowercase name with `shift` set, like
            // node readline (`name: 'a', shift: true` for Shift+A).
            let name = if c.is_ascii() && !c.is_control() {
                if c.is_ascii_alphabetic() {
                    c.to_ascii_lowercase().to_string()
                } else {
                    c.to_string()
                }
            } else {
                String::new()
            };
            (name, c.to_string(), Some(c))
        }
        _ => (String::new(), String::new(), None),
    };

    let name = if name.is_empty() { None } else { Some(name) };
    Key {
        char: char.map(|c| c.to_string()),
        name,
        sequence: if sequence.is_empty() {
            None
        } else {
            Some(sequence)
        },
        ctrl,
        shift,
        meta,
        super_key: false,
    }
}

/// Map `ctrl+<char>` to the control character node readline emits.
fn ctrl_sequence(c: char) -> String {
    match c.to_ascii_lowercase() {
        'a'..='z' => {
            let b = c.to_ascii_lowercase() as u8 - b'a' + 1;
            char::from(b).to_string()
        }
        '[' => "\x1b".to_string(),
        '\\' => "\x1c".to_string(),
        ']' => "\x1d".to_string(),
        '^' => "\x1e".to_string(),
        '_' => "\x1f".to_string(),
        '?' => "\x7f".to_string(),
        _ => c.to_string(),
    }
}

/// A scripted input for tests, mirroring `MockReadable`: events are pushed
/// externally and consumed by the prompt's reader thread (or directly).
#[derive(Default)]
pub struct ScriptedInput {
    inner: Mutex<ScriptedInner>,
    condvar: Condvar,
}

#[derive(Default)]
struct ScriptedInner {
    queue: VecDeque<InputEvent>,
    ended: bool,
}

impl ScriptedInput {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a key event (like `input.emit('keypress', char, key)`).
    pub fn push_key(&self, key: Key) {
        self.push(InputEvent::Key(key));
    }

    /// Queue a raw input event.
    pub fn push(&self, event: InputEvent) {
        let mut inner = self.inner.lock().unwrap();
        if !inner.ended {
            inner.queue.push_back(event);
            self.condvar.notify_one();
        }
    }

    /// Signal end-of-input (like closing the readable stream).
    pub fn end(&self) {
        self.request_stop();
    }

    /// Number of queued events (test helper).
    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl KeyInput for ScriptedInput {
    fn read_event(&self) -> io::Result<Option<InputEvent>> {
        let mut inner = self.inner.lock().unwrap();
        loop {
            if let Some(ev) = inner.queue.pop_front() {
                return Ok(Some(ev));
            }
            if inner.ended {
                return Ok(None);
            }
            inner = self.condvar.wait(inner).unwrap();
        }
    }

    fn try_read_event(&self) -> io::Result<Option<InputEvent>> {
        let inner = self.inner.lock().unwrap();
        if let Some(ev) = inner.queue.front() {
            let ev = ev.clone();
            drop(inner);
            let mut inner = self.inner.lock().unwrap();
            inner.queue.pop_front();
            return Ok(Some(ev));
        }
        if inner.ended {
            return Ok(None);
        }
        Ok(None)
    }

    fn set_raw_mode(&self, _enabled: bool) -> io::Result<()> {
        Ok(())
    }

    fn is_tty(&self) -> bool {
        false
    }

    fn request_stop(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.ended = true;
        drop(inner);
        self.condvar.notify_all();
    }
}

/// An input that never produces events and never ends (for tests that drive
/// the prompt manually via `press_key`).
#[derive(Default)]
pub struct PendingInput {
    inner: Mutex<bool>,
    condvar: Condvar,
}

impl PendingInput {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KeyInput for PendingInput {
    fn read_event(&self) -> io::Result<Option<InputEvent>> {
        let mut ended = self.inner.lock().unwrap();
        while !*ended {
            ended = self.condvar.wait(ended).unwrap();
        }
        Ok(None)
    }

    fn set_raw_mode(&self, _enabled: bool) -> io::Result<()> {
        Ok(())
    }

    fn is_tty(&self) -> bool {
        false
    }

    fn request_stop(&self) {
        *self.inner.lock().unwrap() = true;
        self.condvar.notify_all();
    }
}
