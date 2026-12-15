// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the select prompt.

mod common;

use std::sync::Arc;

use termask::ansi::HIDE_CURSOR;
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompts::select::{SelectOption, SelectOptions, SelectPrompt};

use common::*;

fn foo_opts(
    input: &Arc<PendingInput>,
    output: &Arc<BufferOutput>,
    options: Vec<SelectOption<&'static str>>,
) -> SelectOptions<&'static str, SelectOption<&'static str>> {
    SelectOptions {
        render: Box::new(|_| Some("foo".to_string())),
        options,
        initial_value: None,
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
    }
}

fn opt(v: &'static str) -> SelectOption<&'static str> {
    SelectOption::new(v)
}

fn opt_disabled(v: &'static str) -> SelectOption<&'static str> {
    SelectOption {
        disabled: true,
        ..SelectOption::new(v)
    }
}

#[test]
fn renders_render_result() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn does_not_throw_if_empty_options() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(&input, &output, vec![]));
    p.start();
}

#[test]
fn cursor_is_index_of_selected_item() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    assert_eq!(p.cursor(), 0);
    block_on(p.press(None, Some("down")));
    assert_eq!(p.cursor(), 1);
}

#[test]
fn cursor_loops_around() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt("bar"), opt("baz")],
    ));
    p.start();
    assert_eq!(p.cursor(), 0);
    block_on(p.press(None, Some("up")));
    assert_eq!(p.cursor(), 2);
    block_on(p.press(None, Some("down")));
    assert_eq!(p.cursor(), 0);
}

#[test]
fn left_behaves_as_up() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt("bar"), opt("baz")],
    ));
    p.start();
    block_on(p.press(None, Some("left")));
    assert_eq!(p.cursor(), 2);
}

#[test]
fn right_behaves_as_down() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    block_on(p.press(None, Some("left")));
    assert_eq!(p.cursor(), 1);
}

#[test]
fn initial_value_is_selected() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output, vec![opt("foo"), opt("bar")]);
    o.initial_value = Some("bar");
    let p = SelectPrompt::new(o);
    p.start();
    assert_eq!(p.cursor(), 1);
}

#[test]
fn cursor_skips_disabled_options_down() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    ));
    p.start();
    assert_eq!(p.cursor(), 0);
    block_on(p.press(None, Some("down")));
    assert_eq!(p.cursor(), 2);
}

#[test]
fn cursor_skips_disabled_options_up() {
    let (input, output) = mocks();
    let mut o = foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    );
    o.initial_value = Some("baz");
    let p = SelectPrompt::new(o);
    p.start();
    assert_eq!(p.cursor(), 2);
    block_on(p.press(None, Some("up")));
    assert_eq!(p.cursor(), 0);
}

#[test]
fn cursor_skips_initial_disabled_option() {
    let (input, output) = mocks();
    let p = SelectPrompt::new(foo_opts(
        &input,
        &output,
        vec![opt_disabled("foo"), opt("bar"), opt("baz")],
    ));
    p.start();
    assert_eq!(p.cursor(), 1);
}
