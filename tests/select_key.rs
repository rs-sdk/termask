// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the select-key prompt.

mod common;

use std::sync::Arc;

use termask::ansi::HIDE_CURSOR;
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompt::TermaskState;
use termask::prompts::select::SelectOption;
use termask::prompts::select_key::{SelectKeyOptions, SelectKeyPrompt};
use termask::utils::CANCEL;

use common::*;

type Opt = SelectOption<&'static str>;
type P = SelectKeyPrompt<&'static str, Opt>;

fn foo_opts(
    input: &Arc<PendingInput>,
    output: &Arc<BufferOutput>,
) -> SelectKeyOptions<&'static str, Opt> {
    SelectKeyOptions {
        render: Box::new(|_| Some("Choose an option".to_string())),
        options: vec![Opt::new("apple"), Opt::new("banana"), Opt::new("cherry")],
        initial_value: None,
        case_sensitive: None,
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
    }
}

fn opt(v: &'static str) -> Opt {
    Opt::new(v)
}

fn opt_disabled(v: &'static str) -> Opt {
    Opt {
        disabled: true,
        ..Opt::new(v)
    }
}

#[test]
fn renders_render_result() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "Choose an option".to_string()]
    );
}

#[test]
fn does_not_throw_if_empty_options() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.options = vec![];
    let p = P::new(o);
    p.start();
}

#[test]
fn submits_matching_key_case_insensitive_by_default() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('B'));
    assert_eq!(p.state(), TermaskState::Submit);
    assert_eq!(p.take_result(), Some(Ok(Some("banana"))));
}

#[test]
fn respects_case_sensitive_matching() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.options = vec![Opt::new("Apple"), Opt::new("Banana"), Opt::new("Cherry")];
    o.case_sensitive = Some(true);
    let p = P::new(o);
    p.start();

    block_on(p.press_char('b'));
    assert_eq!(p.state(), TermaskState::Active);
    assert_eq!(p.result(), None);

    block_on(p.press_char('B'));
    assert_eq!(p.take_result(), Some(Ok(Some("Banana"))));
}

#[test]
fn ignores_invalid_key() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('z'));
    assert_eq!(p.state(), TermaskState::Active);
    assert_eq!(p.result(), None);
    assert_eq!(p.value(), None);
}

#[test]
fn skips_disabled_option() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.options = vec![opt_disabled("apple"), opt("banana")];
    let p = P::new(o);
    p.start();

    block_on(p.press_char('a'));
    assert_eq!(p.state(), TermaskState::Active);
    assert_eq!(p.result(), None);

    block_on(p.press_char('b'));
    assert_eq!(p.take_result(), Some(Ok(Some("banana"))));
}

#[test]
fn initial_value_selects_matching_key_cursor() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.initial_value = Some("c");
    let p = P::new(o);
    p.start();
    assert_eq!(p.cursor(), 2);
}

#[test]
fn cancels_on_cancel_key() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press(Some("\u{3}"), Some("c")));
    assert_eq!(p.state(), TermaskState::Cancel);
    assert_eq!(p.take_result(), Some(Err(CANCEL)));
}
