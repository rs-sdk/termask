// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the confirm prompt.

mod common;

use std::sync::Arc;

use termask::ansi::HIDE_CURSOR;
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompt::TermaskState;
use termask::prompts::confirm::{ConfirmOptions, ConfirmPrompt};

use common::*;

fn opts(input: &Arc<PendingInput>, output: &Arc<BufferOutput>) -> ConfirmOptions {
    ConfirmOptions {
        render: Box::new(|_| Some("foo".to_string())),
        accessible: None,
        active: "yes".to_string(),
        inactive: "no".to_string(),
        initial_value: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
    }
}

#[test]
fn renders_render_result() {
    let (input, output) = mocks();
    let p = ConfirmPrompt::new(opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn sets_value_and_submits_on_confirm_y() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(true);
    let p = ConfirmPrompt::new(o);
    p.start();
    block_on(p.press(Some("y"), Some("y")));
    assert_eq!(p.value(), Some(true));
    assert_eq!(p.state(), TermaskState::Submit);
}

#[test]
fn sets_value_and_submits_on_confirm_n() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(true);
    let p = ConfirmPrompt::new(o);
    p.start();
    block_on(p.press(Some("n"), Some("n")));
    assert_eq!(p.value(), Some(false));
    assert_eq!(p.state(), TermaskState::Submit);
}

#[test]
fn cursor_is_1_when_inactive() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(false);
    let p = ConfirmPrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.cursor(), 1);
}

#[test]
fn cursor_is_0_when_active() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(true);
    let p = ConfirmPrompt::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.cursor(), 0);
}
