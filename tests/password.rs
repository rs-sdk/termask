// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the password prompt.

mod common;

use std::sync::Arc;

use termask::ansi::{inverse, inverse_hidden, HIDE_CURSOR};
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompt::RenderFn;
use termask::prompts::password::{PasswordOptions, PasswordPrompt, PasswordState};

use common::*;

fn foo_render() -> RenderFn<String, PasswordState> {
    Box::new(|_| Some("foo".to_string()))
}

fn opts(input: &Arc<PendingInput>, output: &Arc<BufferOutput>) -> PasswordOptions {
    PasswordOptions {
        render: foo_render(),
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
        mask: None,
    }
}

#[test]
fn renders_render_result() {
    let (input, output) = mocks();
    let p = PasswordPrompt::new(opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn returns_empty_string_on_empty_submit() {
    let (input, output) = mocks();
    let p = PasswordPrompt::new(opts(&input, &output));
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some("".to_string()))));
}

#[test]
fn can_get_cursor() {
    let (input, output) = mocks();
    let p = PasswordPrompt::new(opts(&input, &output));
    assert_eq!(p.cursor(), 0);
}

#[test]
fn returns_masked_value_on_submit() {
    let (input, output) = mocks();
    let p = PasswordPrompt::new(opts(&input, &output));
    p.start();
    for c in "foo".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.user_input_with_cursor(), "•••");
}

#[test]
fn renders_marker_at_end() {
    let (input, output) = mocks();
    let p = PasswordPrompt::new(opts(&input, &output));
    p.start();
    block_on(p.press_char('x'));
    assert_eq!(
        p.user_input_with_cursor(),
        format!("•{}", inverse_hidden("_"))
    );
}

#[test]
fn renders_cursor_inside_value() {
    let (input, output) = mocks();
    let p = PasswordPrompt::new(opts(&input, &output));
    p.start();
    for c in "xyz".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("left")));
    assert_eq!(p.user_input_with_cursor(), format!("•{}•", inverse("•")));
}

#[test]
fn renders_custom_mask() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.mask = Some("X".to_string());
    let p = PasswordPrompt::new(o);
    p.start();
    block_on(p.press_char('x'));
    assert_eq!(
        p.user_input_with_cursor(),
        format!("X{}", inverse_hidden("_"))
    );
}
