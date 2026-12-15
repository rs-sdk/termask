// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the multi-line prompt.
//!
//! Note: cursor positions are **char indices**, so astral characters
//! count as 1.

mod common;

use std::sync::Arc;

use termask::ansi::{inverse, HIDE_CURSOR};
use termask::key::{Key, PendingInput};
use termask::output::BufferOutput;
use termask::prompts::multi_line::{MultiLineOptions, MultiLinePrompt};
use termask::utils::CANCEL;

use common::*;

fn foo_opts(input: &Arc<PendingInput>, output: &Arc<BufferOutput>) -> MultiLineOptions {
    MultiLineOptions {
        render: Box::new(|_| Some("foo".to_string())),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
        placeholder: None,
        default_value: None,
        show_submit: None,
    }
}

#[test]
fn renders_render_result() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn sets_default_value_on_finalize_if_no_value() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.default_value = Some("bleep bloop".to_string());
    let p = MultiLinePrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("bleep bloop".to_string()))));
}

#[test]
fn keeps_value_on_finalize() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.default_value = Some("bleep bloop".to_string());
    let p = MultiLinePrompt::new(o);
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn sets_initial_value_from_initial_value() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.initial_value = Some("bleep bloop".to_string());
    let p = MultiLinePrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("bleep bloop".to_string()))));
}

#[test]
fn sets_initial_value_from_initial_user_input() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.initial_user_input = Some("bleep bloop".to_string());
    let p = MultiLinePrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("bleep bloop".to_string()))));
}

#[test]
fn can_get_cursor() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    assert_eq!(p.cursor(), 0);
}

#[test]
fn returns_value_on_submit() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.user_input_with_cursor(), "x");
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn double_return_does_not_submit_mid_value() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.user_input(), "x\n\ny");
    block_on(p.press(None, Some("escape")));
    assert_eq!(p.take_result(), Some(Err(CANCEL)));
}

#[test]
fn highlights_cursor_position() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    for c in "foo".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(None, Some("left")));
    assert_eq!(p.user_input_with_cursor(), format!("fo{}", inverse("o")));
}

#[test]
fn highlights_whole_astral_character() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_key(seq_char("👍")));
    block_on(p.press(None, Some("left")));
    assert_eq!(p.user_input_with_cursor(), format!("x{}", inverse("👍")));
}

#[test]
fn shows_cursor_at_end_if_beyond_value() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    for c in "foo".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(None, Some("right")));
    assert_eq!(p.user_input_with_cursor(), "foo█");
}

#[test]
fn return_inserts_newline() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.user_input(), "x\n");
}

#[test]
fn double_return_submits() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn double_return_inserts_when_show_submit_is_true() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.show_submit = Some(true);
    let p = MultiLinePrompt::new(o);
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some("\t"), Some("tab")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x\n\n".to_string()))));
}

#[test]
fn typing_when_submit_selected_jumps_back_to_text() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.show_submit = Some(true);
    let p = MultiLinePrompt::new(o);
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some("\t"), Some("tab")));
    block_on(p.press_char('y'));
    block_on(p.press(Some("\t"), Some("tab")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("xy".to_string()))));
}

#[test]
fn space_inserts_space() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(" "), Some("space")));
    assert_eq!(p.user_input(), "x ");
}

#[test]
fn shift_modifier_inserts_uppercase() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_key(shifted("X", "x")));
    assert_eq!(p.user_input(), "xX");
}

#[test]
fn typing_continues_after_astral_character() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_key(seq_char("👍")));
    block_on(p.press_char('x'));
    assert_eq!(p.user_input(), "👍x");
    // Char-index cursor (UTF-16 would be 3 — documented difference).
    assert_eq!(p.cursor(), 2);
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("👍x".to_string()))));
}

#[test]
fn backspace_deletes_previous_char() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("backspace")));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn delete_deletes_next_char() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("delete")));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn backspace_deletes_whole_astral_character() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_key(seq_char("👍")));
    block_on(p.press_key(Key {
        char: Some("\u{7f}".to_string()),
        name: Some("backspace".to_string()),
        sequence: Some("\u{7f}".to_string()),
        ..Key::default()
    }));
    assert_eq!(p.user_input(), "x");
    assert_eq!(p.cursor(), 1);
    block_on(p.press(None, Some("escape")));
}

#[test]
fn delete_deletes_whole_astral_character() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_key(seq_char("👍")));
    block_on(p.press_char('x'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("delete")));
    assert_eq!(p.user_input(), "x");
    assert_eq!(p.cursor(), 0);
    block_on(p.press(None, Some("escape")));
}

#[test]
fn delete_does_nothing_at_end() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(None, Some("delete")));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn backspace_does_nothing_at_start() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("backspace")));
    assert_eq!(p.user_input(), "x");
    block_on(p.press(None, Some("escape")));
}

#[test]
fn backspace_at_start_does_not_insert_control_character() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    // DEL and BS arrive as the backspace key's character
    block_on(p.press_key(Key {
        char: Some("\u{7f}".to_string()),
        name: Some("backspace".to_string()),
        sequence: Some("\u{7f}".to_string()),
        ..Key::default()
    }));
    assert_eq!(p.user_input(), "");
    block_on(p.press_key(Key {
        char: Some("\u{8}".to_string()),
        name: Some("backspace".to_string()),
        sequence: Some("\u{8}".to_string()),
        ..Key::default()
    }));
    assert_eq!(p.user_input(), "");
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn ctrl_combinations_do_not_insert_control_characters() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_key(ctrl("\u{1}", "a")));
    block_on(p.press_key(ctrl("\u{15}", "u")));
    assert_eq!(p.user_input(), "x");
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn tab_and_newline_characters_are_still_inserted() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_key(Key {
        char: Some("\t".to_string()),
        name: Some("tab".to_string()),
        sequence: Some("\t".to_string()),
        ..Key::default()
    }));
    block_on(p.press_key(Key {
        char: Some("\n".to_string()),
        name: Some("enter".to_string()),
        sequence: Some("\n".to_string()),
        ..Key::default()
    }));
    block_on(p.press_char('y'));
    assert_eq!(p.user_input(), "x\t\ny");
    block_on(p.press(None, Some("escape")));
}

#[test]
fn left_moves_left_until_start() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("left")));
    block_on(p.press_char('y'));
    assert_eq!(p.user_input(), "yx");
    block_on(p.press(None, Some("escape")));
}

#[test]
fn right_moves_right_until_end() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("right")));
    block_on(p.press_char('z'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("xyz".to_string()))));
}

#[test]
fn left_and_right_move_over_astral_character() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_key(seq_char("👍")));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("left")));
    block_on(p.press_char('a'));
    block_on(p.press(None, Some("right")));
    block_on(p.press_char('b'));
    assert_eq!(p.user_input(), "xa👍by");
    block_on(p.press(None, Some("escape")));
}

#[test]
fn left_moves_across_lines() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("left")));
    block_on(p.press_char('z'));
    assert_eq!(p.user_input(), "xz\ny");
    block_on(p.press(None, Some("escape")));
}

#[test]
fn right_moves_across_lines() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("right")));
    block_on(p.press_char('z'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x\nyz".to_string()))));
}

#[test]
fn up_moves_up_a_line() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("up")));
    block_on(p.press_char('z'));
    assert_eq!(p.user_input(), "xz\ny");
    block_on(p.press(None, Some("escape")));
}

#[test]
fn down_moves_down_a_line() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press_char('y'));
    block_on(p.press(None, Some("up")));
    block_on(p.press(None, Some("down")));
    block_on(p.press_char('z'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x\nyz".to_string()))));
}

#[test]
fn down_does_not_land_inside_astral_character() {
    let (input, output) = mocks();
    let p = MultiLinePrompt::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press_char('y'));
    block_on(p.press(Some(""), Some("return")));
    block_on(p.press_key(seq_char("👍")));
    block_on(p.press(None, Some("up")));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("down")));
    block_on(p.press_char('z'));
    assert_eq!(p.user_input(), "xy\nz👍");
    block_on(p.press(None, Some("escape")));
}
