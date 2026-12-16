// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Output abstraction for prompt rendering targets.
//!
//! Methods take `&self` (interior mutability) so outputs can be shared
//! between the prompt loop and the input reader thread.
//!
//! ```
//! use termask::output::{BufferOutput, Output};
//!
//! let output = BufferOutput::new();
//! output.write("hello");
//! assert_eq!(output.text(), "hello");
//! ```

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// A writable output target (terminal or buffer).
///
/// `Send + Sync` because [`crate::utils::block`] shares the output with a
/// reader thread.
pub trait Output: Send + Sync {
    /// Write a string chunk (like `output.write(data)`).
    fn write(&self, data: &str);

    /// Terminal width in columns; defaults to 80.
    fn columns(&self) -> usize {
        80
    }

    /// Terminal height in rows; defaults to 20.
    fn rows(&self) -> usize {
        20
    }

    /// Whether this output is an interactive TTY.
    fn is_tty(&self) -> bool {
        false
    }
}

/// [`Output`] writing to stdout.
pub struct StdoutOutput;

impl Output for StdoutOutput {
    fn write(&self, data: &str) {
        let mut out = io::stdout().lock();
        let _ = out.write_all(data.as_bytes());
        let _ = out.flush();
    }

    fn columns(&self) -> usize {
        crossterm::terminal::size()
            .map(|(w, _)| w as usize)
            .unwrap_or(80)
    }

    fn rows(&self) -> usize {
        crossterm::terminal::size()
            .map(|(_, h)| h as usize)
            .unwrap_or(20)
    }

    fn is_tty(&self) -> bool {
        use std::io::IsTerminal;
        io::stdout().is_terminal()
    }
}

/// In-memory output for tests.
///
/// `buffer` collects every written chunk.
/// `columns`/`rows` can be set to simulate a sized terminal.
pub struct BufferOutput {
    buffer: Mutex<Vec<String>>,
    pub columns: AtomicUsize,
    pub rows: AtomicUsize,
    /// Whether the output emulates a terminal — tests set this to emulate
    /// a TTY (defaults to false, like a piped stream).
    pub is_tty: AtomicBool,
}

impl BufferOutput {
    pub fn new() -> Self {
        BufferOutput {
            buffer: Mutex::new(Vec::new()),
            columns: AtomicUsize::new(80),
            rows: AtomicUsize::new(20),
            is_tty: AtomicBool::new(false),
        }
    }

    /// All chunks written so far (equivalent to `output.buffer`).
    pub fn buffer(&self) -> Vec<String> {
        self.buffer.lock().unwrap().clone()
    }

    /// Concatenation of all written chunks.
    pub fn text(&self) -> String {
        self.buffer.lock().unwrap().concat()
    }

    /// Clear the recorded buffer.
    pub fn clear(&self) {
        self.buffer.lock().unwrap().clear();
    }

    /// Last written chunk, if any.
    pub fn last(&self) -> Option<String> {
        self.buffer.lock().unwrap().last().cloned()
    }
}

impl Default for BufferOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl Output for BufferOutput {
    fn write(&self, data: &str) {
        self.buffer.lock().unwrap().push(data.to_string());
    }

    fn columns(&self) -> usize {
        self.columns.load(Ordering::Relaxed)
    }

    fn rows(&self) -> usize {
        self.rows.load(Ordering::Relaxed)
    }

    fn is_tty(&self) -> bool {
        self.is_tty.load(Ordering::Relaxed)
    }
}
