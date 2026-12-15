// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Shared utilities: cancellation sentinel, line diffs, cursor movement,
//! text wrapping, and terminal blocking.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use crate::ansi::{cursor, erase, SHOW_CURSOR};
use crate::key::{InputEvent, Key, KeyInput};
use crate::output::Output;
use crate::settings::{is_action_key, Action};
use crate::wrap::{string_width, wrap_hard};

/// Sentinel returned when a prompt is cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancel;

/// The cancel sentinel value.
pub const CANCEL: Cancel = Cancel;

/// Whether the prompt result is the cancel sentinel.
pub fn is_cancel<T>(result: &Result<Option<T>, Cancel>) -> bool {
    result.is_err()
}

/// Indices of lines that differ between `a` and `b`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineDiff {
    pub lines: Vec<usize>,
    pub num_lines_before: usize,
    pub num_lines_after: usize,
    pub num_lines: usize,
}

/// Compute which lines differ between two frames (`diffLines`).
pub fn diff_lines(a: &str, b: &str) -> Option<LineDiff> {
    if a == b {
        return None;
    }
    let a_lines: Vec<&str> = a.split('\n').collect();
    let b_lines: Vec<&str> = b.split('\n').collect();
    let num_lines = a_lines.len().max(b_lines.len());
    let mut diff = Vec::new();
    for i in 0..num_lines {
        let al = a_lines.get(i).copied();
        let bl = b_lines.get(i).copied();
        if al != bl {
            diff.push(i);
        }
    }
    Some(LineDiff {
        lines: diff,
        num_lines_before: a_lines.len(),
        num_lines_after: b_lines.len(),
        num_lines,
    })
}

/// Move `cursor` by `delta` over options, skipping disabled ones and
/// wrapping around. A `delta` of `0` means "stay", except on a disabled
/// option where the search continues in direction `+1`.
pub fn find_cursor<T: HasDisabled>(cursor: isize, delta: isize, options: &[T]) -> usize {
    let has_enabled = options.iter().any(|o| !o.disabled());
    if !has_enabled {
        return cursor.max(0) as usize;
    }
    let mut cursor = cursor;
    let mut delta = delta;
    let max_cursor = (options.len() as isize - 1).max(0);
    loop {
        let new_cursor = cursor + delta;
        let clamped = if new_cursor < 0 {
            max_cursor
        } else if new_cursor > max_cursor {
            0
        } else {
            new_cursor
        };
        match options.get(clamped as usize) {
            Some(opt) if opt.disabled() => {
                cursor = clamped;
                // Continue one step in the current direction.
                delta = if delta < 0 { -1 } else { 1 };
            }
            _ => return clamped.max(0) as usize,
        }
    }
}

/// Trait for option-like values usable with [`find_cursor`].
pub trait HasDisabled {
    fn disabled(&self) -> bool;
}

/// Move a character cursor by (deltaX, deltaY) across a multi-line string.
/// Indices are **character** indices (astral characters count as 1).
pub fn find_text_cursor(cursor: usize, delta_x: isize, delta_y: isize, value: &str) -> usize {
    let lines: Vec<String> = value.split('\n').map(|s| s.to_string()).collect();
    let line_chars: Vec<Vec<char>> = lines.iter().map(|l| l.chars().collect()).collect();

    let mut cursor_y = 0usize;
    let mut cursor_x = cursor as isize;

    for line in &line_chars {
        if cursor_x <= line.len() as isize {
            break;
        }
        cursor_x -= line.len() as isize + 1;
        cursor_y += 1;
    }

    cursor_y = (cursor_y as isize + delta_y)
        .clamp(0, lines.len() as isize - 1)
        .max(0) as usize;

    // Clamp x into the current line, then walk for negative/positive overflow.
    let line_len = |y: usize| line_chars[y].len() as isize;
    cursor_x = cursor_x.min(line_len(cursor_y)) + delta_x;
    while cursor_x < 0 && cursor_y > 0 {
        cursor_y -= 1;
        cursor_x += line_len(cursor_y) + 1;
    }
    while cursor_x > line_len(cursor_y) && cursor_y + 1 < lines.len() {
        cursor_x -= line_len(cursor_y) + 1;
        cursor_y += 1;
    }
    cursor_x = cursor_x.clamp(0, line_len(cursor_y));

    let mut new_cursor = 0usize;
    for line in line_chars.iter().take(cursor_y) {
        new_cursor += line.len() + 1;
    }
    new_cursor + cursor_x as usize
}

/// Per-line formatter for [`wrap_text_with_prefix`].
pub type LineFormatter<'a> = &'a dyn Fn(&str, usize) -> String;

/// Options for [`block`].
#[derive(Default)]
pub struct BlockOptions {
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub overwrite: Option<bool>,
    pub hide_cursor: Option<bool>,
    /// Called when the cancel key is pressed. Defaults to exiting the
    /// process.
    pub on_cancel: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// Handle returned by [`block`]; dropping or calling [`BlockGuard::stop`]
/// restores the terminal.
pub struct BlockGuard {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    output: Arc<dyn Output>,
    hide_cursor: bool,
    input: Arc<dyn KeyInput>,
    done: bool,
}

/// Process one key event for `block()` — factored out so it can be unit
/// tested without threads.
pub fn handle_block_key(
    key: &Key,
    output: &dyn Output,
    overwrite: bool,
    hide_cursor: bool,
    on_cancel: &dyn Fn(),
) {
    let candidates = [
        key.char.as_deref(),
        key.name.as_deref(),
        key.sequence.as_deref(),
    ];
    if is_action_key(candidates.into_iter().flatten(), Action::Cancel) {
        if hide_cursor {
            output.write(SHOW_CURSOR);
        }
        on_cancel();
        return;
    }
    if !overwrite {
        return;
    }
    let name = key.name.as_deref();
    let dx = if name == Some("return") { 0 } else { -1 };
    let dy = if name == Some("return") { -1 } else { 0 };
    output.write(&cursor::move_rel(dx, dy));
    if output.is_tty() {
        output.write(erase::LINE_END);
    }
}

/// Block user input while a spinner/log runs.
///
/// Spawns a reader thread consuming [`KeyInput`] events. The returned guard
/// restores the cursor/raw mode when dropped or [`BlockGuard::stop`]ped.
///
/// Note: if the input never ends, dropping the guard leaves the reader
/// thread parked until process exit.
pub fn block(options: BlockOptions) -> BlockGuard {
    let input = options
        .input
        .unwrap_or_else(|| Arc::new(crate::key::CrosstermInput::stdin()) as Arc<dyn KeyInput>);
    let output = options
        .output
        .unwrap_or_else(|| Arc::new(crate::output::StdoutOutput) as Arc<dyn Output>);
    let overwrite = options.overwrite.unwrap_or(true);
    let hide_cursor = options.hide_cursor.unwrap_or(true);
    let on_cancel = options.on_cancel.unwrap_or_else(|| {
        Arc::new(|| -> () { std::process::exit(0) }) as Arc<dyn Fn() + Send + Sync>
    });

    if input.is_tty() {
        let _ = input.set_raw_mode(true);
    }

    if hide_cursor {
        output.write("\u{1b}[?25l");
    }

    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let output_thread = output.clone();
    let on_cancel_thread = on_cancel.clone();

    // The input is shared: the worker reads events while the guard can ask
    // it to stop and restore raw mode.
    let input_worker = input.clone();
    let input_guard = input.clone();
    let handle = std::thread::spawn(move || {
        loop {
            if stop_thread.load(Ordering::SeqCst) {
                break;
            }
            match input_worker.read_event() {
                Ok(Some(InputEvent::Key(ref key))) => {
                    handle_block_key(
                        key,
                        &*output_thread,
                        overwrite,
                        hide_cursor,
                        &*on_cancel_thread,
                    );
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => break,
            }
        }
        // Restore raw mode on exit.
        if input_worker.is_tty() {
            let _ = input_worker.set_raw_mode(false);
        }
    });

    BlockGuard {
        stop,
        handle: Some(handle),
        output,
        hide_cursor,
        input: input_guard,
        done: false,
    }
}

impl BlockGuard {
    /// Stop blocking and restore the terminal.
    pub fn stop(mut self) {
        self.shutdown();
        self.restore();
        self.done = true;
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Unblock a pending read_event so the worker can exit and restore
        // raw mode.
        self.input.request_stop();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }

    fn restore(&self) {
        if self.hide_cursor {
            self.output.write(SHOW_CURSOR);
        }
    }
}

impl Drop for BlockGuard {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        // Best effort: ask the worker to stop; do not block on join since a
        // custom KeyInput may not honor request_stop.
        self.stop.store(true, Ordering::SeqCst);
        self.input.request_stop();
        self.restore();
    }
}

/// Terminal width in columns for the given output.
pub fn get_columns(output: &dyn Output) -> usize {
    output.columns()
}

/// Terminal height in rows for the given output.
pub fn get_rows(output: &dyn Output) -> usize {
    output.rows()
}

/// Wrap `text` to the output width, prefixing each line.
#[allow(clippy::too_many_arguments)]
pub fn wrap_text_with_prefix(
    output: Option<&dyn Output>,
    text: &str,
    prefix: &str,
    start_prefix: Option<&str>,
    end_prefix: Option<&str>,
    line_formatter: Option<LineFormatter<'_>>,
) -> String {
    let columns = output.map(get_columns).unwrap_or(80);
    let prefix_width = string_width(prefix);
    let available = columns.saturating_sub(prefix_width);
    let wrapped = wrap_hard(text, available);
    let start = start_prefix.unwrap_or(prefix);
    let end = end_prefix.unwrap_or(prefix);
    let lines: Vec<&str> = wrapped.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let line_string = line_formatter
                .map(|f| f(line, index))
                .unwrap_or_else(|| line.to_string());
            if index == 0 {
                format!("{start}{line_string}")
            } else if index == last {
                format!("{end}{line_string}")
            } else {
                format!("{prefix}{line_string}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
