// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the text prompt.

mod common;

use std::sync::Arc;

use termask::ansi::{inverse, HIDE_CURSOR};
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompt::RenderFn;
use termask::prompts::text::{TextOptions, TextPrompt, TextState};

use common::*;

fn foo_render() -> RenderFn<String, TextState> {
    Box::new(|_| Some("foo".to_string()))
}

fn opts(input: &Arc<PendingInput>, output: &Arc<BufferOutput>) -> TextOptions {
    TextOptions {
        render: foo_render(),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
        placeholder: None,
        default_value: None,
    }
}

#[test]
fn renders_render_result() {
    let (input, output) = mocks();
    let p = TextPrompt::new(opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn sets_default_value_on_finalize_if_no_value() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.default_value = Some("bleep bloop".to_string());
    let p = TextPrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("bleep bloop".to_string()))));
}

#[test]
fn keeps_value_on_finalize() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.default_value = Some("bleep bloop".to_string());
    let p = TextPrompt::new(o);
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("x".to_string()))));
}

#[test]
fn can_get_cursor() {
    let (input, output) = mocks();
    let p = TextPrompt::new(opts(&input, &output));
    assert_eq!(p.cursor(), 0);
}

#[test]
fn returns_value_on_submit() {
    let (input, output) = mocks();
    let p = TextPrompt::new(opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.user_input_with_cursor(), "x");
}

#[test]
fn highlights_cursor_position() {
    let (input, output) = mocks();
    let p = TextPrompt::new(opts(&input, &output));
    p.start();
    for c in "foo".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(None, Some("left")));
    assert_eq!(p.user_input_with_cursor(), format!("fo{}", inverse("o")));
}

#[test]
fn shows_cursor_at_end_if_beyond_value() {
    let (input, output) = mocks();
    let p = TextPrompt::new(opts(&input, &output));
    p.start();
    for c in "foo".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(None, Some("right")));
    assert_eq!(p.user_input_with_cursor(), "foo█");
}

#[test]
fn does_not_use_placeholder_as_value_when_pressing_enter() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.placeholder = Some("  (hit Enter to use default)".to_string());
    o.default_value = Some("default-value".to_string());
    let p = TextPrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("default-value".to_string()))));
}

#[test]
fn returns_empty_string_when_no_value_and_no_default() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.placeholder = Some("  (hit Enter to use default)".to_string());
    let p = TextPrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("".to_string()))));
}
