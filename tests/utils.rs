// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for `block`, cursor, and settings utilities.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use termask::ansi::{cursor, SHOW_CURSOR};
use termask::key::{Key, ScriptedInput};
use termask::output::BufferOutput;
use termask::settings::{is_accessible, update_settings, TermaskSettings};
use termask::utils::{block, diff_lines, find_cursor, find_text_cursor, BlockOptions, HasDisabled};

struct Opt {
    disabled: bool,
}

impl HasDisabled for Opt {
    fn disabled(&self) -> bool {
        self.disabled
    }
}

fn opts(disabled: &[bool]) -> Vec<Opt> {
    disabled.iter().map(|&d| Opt { disabled: d }).collect()
}

// ---------------- findCursor ----------------

#[test]
fn find_cursor_same_when_all_disabled() {
    let o = opts(&[true, true]);
    assert_eq!(find_cursor(0, 1, &o), 0);
}

#[test]
fn find_cursor_skips_disabled() {
    let o = opts(&[false, true, false]);
    assert_eq!(find_cursor(0, 1, &o), 2);
    assert_eq!(find_cursor(2, -1, &o), 0);
}

#[test]
fn find_cursor_wraps() {
    let o = opts(&[false, false, false]);
    assert_eq!(find_cursor(2, 1, &o), 0);
    assert_eq!(find_cursor(0, -1, &o), 2);
}

#[test]
fn find_cursor_empty() {
    let o: Vec<Opt> = vec![];
    assert_eq!(find_cursor(0, 1, &o), 0);
    assert_eq!(find_cursor(0, -1, &o), 0);
}

// ---------------- findTextCursor ----------------

#[test]
fn text_cursor_horizontal() {
    let v = "Hello\nWorld";
    assert_eq!(find_text_cursor(0, 1, 0, v), 1);
    assert_eq!(find_text_cursor(5, 1, 0, v), 6);
    assert_eq!(find_text_cursor(5, -1, 0, v), 4);
}

#[test]
fn text_cursor_vertical() {
    let v = "Hello\nWorld";
    assert_eq!(find_text_cursor(0, 0, 1, v), 6);
    assert_eq!(find_text_cursor(6, 0, -1, v), 0);
}

#[test]
fn text_cursor_both_axes() {
    let v = "Line 1\nLine 2\nLine 3";
    assert_eq!(find_text_cursor(0, 1, 1, v), 8);
    assert_eq!(find_text_cursor(7, 1, 1, v), 15);
    assert_eq!(find_text_cursor(14, -1, -1, v), 6);
}

#[test]
fn text_cursor_empty() {
    assert_eq!(find_text_cursor(0, 1, 0, ""), 0);
    assert_eq!(find_text_cursor(0, 0, 1, ""), 0);
}

#[test]
fn text_cursor_single_line() {
    let v = "Single line";
    assert_eq!(find_text_cursor(0, 1, 0, v), 1);
    assert_eq!(find_text_cursor(5, -1, 0, v), 4);
    assert_eq!(find_text_cursor(0, 0, 1, v), 0);
}

#[test]
fn text_cursor_end_of_line() {
    let v = "Hello\nWorld";
    assert_eq!(find_text_cursor(5, 1, 0, v), 6);
    assert_eq!(find_text_cursor(11, -1, 0, v), 10);
}

// ---------------- diffLines ----------------

#[test]
fn diff_lines_identical() {
    assert!(diff_lines("a\nb", "a\nb").is_none());
}

#[test]
fn diff_lines_reports_changed_indices() {
    let d = diff_lines("a\nb\nc", "a\nX\nc").unwrap();
    assert_eq!(d.lines, vec![1]);
    assert_eq!(d.num_lines_before, 3);
    assert_eq!(d.num_lines_after, 3);
}

// ---------------- block ----------------

fn block_pair() -> (Arc<ScriptedInput>, Arc<BufferOutput>) {
    (
        Arc::new(ScriptedInput::new()),
        Arc::new(BufferOutput::new()),
    )
}

fn give_worker_time() {
    std::thread::sleep(Duration::from_millis(60));
}

#[test]
fn block_clears_output_on_keypress() {
    let (input, output) = block_pair();
    let guard = block(BlockOptions {
        input: Some(input.clone()),
        output: Some(output.clone()),
        ..Default::default()
    });
    input.push_key(Key::named("x"));
    give_worker_time();
    guard.stop();
    assert_eq!(
        output.buffer(),
        vec![
            "\u{1b}[?25l".to_string(),
            cursor::move_rel(-1, 0),
            SHOW_CURSOR.to_string(),
        ]
    );
}

#[test]
fn block_return_clears_vertically() {
    let (input, output) = block_pair();
    let guard = block(BlockOptions {
        input: Some(input.clone()),
        output: Some(output.clone()),
        ..Default::default()
    });
    input.push_key(Key::named("return"));
    give_worker_time();
    guard.stop();
    assert_eq!(
        output.buffer(),
        vec![
            "\u{1b}[?25l".to_string(),
            cursor::move_rel(0, -1),
            SHOW_CURSOR.to_string(),
        ]
    );
}

#[test]
fn block_ignores_keys_after_dispose() {
    let (input, output) = block_pair();
    let guard = block(BlockOptions {
        input: Some(input.clone()),
        output: Some(output.clone()),
        ..Default::default()
    });
    guard.stop();
    let len = output.buffer().len();
    input.push_key(Key::named("x"));
    give_worker_time();
    assert_eq!(output.buffer().len(), len);
}

#[test]
fn block_does_not_clear_when_overwrite_false() {
    let (input, output) = block_pair();
    let guard = block(BlockOptions {
        input: Some(input.clone()),
        output: Some(output.clone()),
        overwrite: Some(false),
        ..Default::default()
    });
    input.push_key(Key::named("x"));
    give_worker_time();
    guard.stop();
    assert_eq!(
        output.buffer(),
        vec!["\u{1b}[?25l".to_string(), SHOW_CURSOR.to_string()]
    );
}

#[test]
fn block_ctrl_c_calls_on_cancel() {
    let (input, output) = block_pair();
    let fired = Arc::new(AtomicBool::new(false));
    let fired2 = fired.clone();
    let guard = block(BlockOptions {
        input: Some(input.clone()),
        output: Some(output.clone()),
        on_cancel: Some(Arc::new(move || {
            fired2.store(true, Ordering::SeqCst);
        })),
        ..Default::default()
    });
    input.push_key(Key::ctrl_char("\x03", "c"));
    give_worker_time();
    guard.stop();
    assert!(fired.load(Ordering::SeqCst));
    // hide cursor, show cursor on cancel, show cursor again on dispose
    assert_eq!(
        output.buffer(),
        vec![
            "\u{1b}[?25l".to_string(),
            SHOW_CURSOR.to_string(),
            SHOW_CURSOR.to_string(),
        ]
    );
}

// ---------------- isAccessible ----------------

// All cases in one test: env var and global settings are process-wide.
#[test]
fn accessible_resolution() {
    // ACCESSIBLE env var cases
    for (value, expected) in [
        ("", false),
        ("0", false),
        ("false", false),
        ("1", true),
        ("true", true),
        ("yes", true),
    ] {
        std::env::set_var("ACCESSIBLE", value);
        termask::settings_mut().accessible = None;
        assert_eq!(is_accessible(None), expected, "env={value:?}");
    }
    std::env::remove_var("ACCESSIBLE");
    assert!(!is_accessible(None));

    // updateSettings({ accessible: true }) enables it
    update_settings(TermaskSettings {
        accessible: Some(true),
        ..Default::default()
    });
    assert!(is_accessible(None));

    // updateSettings({ accessible: false }) overrides the env var
    std::env::set_var("ACCESSIBLE", "1");
    update_settings(TermaskSettings {
        accessible: Some(false),
        ..Default::default()
    });
    assert!(!is_accessible(None));
    std::env::remove_var("ACCESSIBLE");

    // per-call option (reset the global first)
    termask::settings_mut().accessible = None;
    assert!(is_accessible(Some(true)));
    assert!(!is_accessible(Some(false)));
    std::env::set_var("ACCESSIBLE", "1");
    assert!(is_accessible(None)); // falls through to env
    std::env::remove_var("ACCESSIBLE");

    // reset global for other tests in this binary
    termask::settings_mut().accessible = None;
}
