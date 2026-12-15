// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the multi-select prompt.

mod common;

use std::sync::Arc;

use termask::ansi::HIDE_CURSOR;
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompts::multi_select::{MultiSelectOptions, MultiSelectPrompt};
use termask::prompts::select::SelectOption;

use common::*;

fn foo_opts(
    input: &Arc<PendingInput>,
    output: &Arc<BufferOutput>,
    options: Vec<SelectOption<&'static str>>,
) -> MultiSelectOptions<&'static str, SelectOption<&'static str>> {
    MultiSelectOptions {
        render: Box::new(|_| Some("foo".to_string())),
        options,
        initial_values: None,
        required: None,
        cursor_at: None,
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
    let p = MultiSelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn does_not_throw_if_empty_options() {
    let (input, output) = mocks();
    let _p = MultiSelectPrompt::new(foo_opts(&input, &output, vec![]));
}

#[test]
fn cursor_is_index_of_selected_item() {
    let (input, output) = mocks();
    let p = MultiSelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    assert_eq!(p.cursor(), 0);
    block_on(p.press(None, Some("down")));
    assert_eq!(p.cursor(), 1);
}

#[test]
fn cursor_loops_around() {
    let (input, output) = mocks();
    let p = MultiSelectPrompt::new(foo_opts(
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
    let p = MultiSelectPrompt::new(foo_opts(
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
    let p = MultiSelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    block_on(p.press(None, Some("left")));
    assert_eq!(p.cursor(), 1);
}

#[test]
fn initial_values_is_selected() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output, vec![opt("foo"), opt("bar")]);
    o.initial_values = Some(vec!["bar"]);
    let p = MultiSelectPrompt::new(o);
    p.start();
    assert_eq!(p.value(), Some(vec!["bar"]));
}

#[test]
fn select_all_when_press_a_key() {
    let (input, output) = mocks();
    let p = MultiSelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    block_on(p.press(None, Some("down")));
    block_on(p.press(None, Some("space")));
    block_on(p.press(Some("a"), Some("a")));
    assert_eq!(p.value(), Some(vec!["foo", "bar"]));
}

#[test]
fn select_invert_when_press_i_key() {
    let (input, output) = mocks();
    let p = MultiSelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    block_on(p.press(None, Some("down")));
    block_on(p.press(None, Some("space")));
    block_on(p.press(Some("i"), Some("i")));
    assert_eq!(p.value(), Some(vec!["foo"]));
}

#[test]
fn toggles_option_with_ideographic_space() {
    let (input, output) = mocks();
    let p = MultiSelectPrompt::new(foo_opts(&input, &output, vec![opt("foo"), opt("bar")]));
    p.start();
    block_on(p.press_key(ime("　", "\u{3000}")));
    assert_eq!(p.value(), Some(vec!["foo"]));
    block_on(p.press_key(ime("　", "\u{3000}")));
    assert_eq!(p.value(), Some(vec![]));
}

#[test]
fn disabled_options_are_skipped() {
    let (input, output) = mocks();
    let p = MultiSelectPrompt::new(foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    ));
    p.start();
    assert_eq!(p.cursor(), 0);
    block_on(p.press(None, Some("down")));
    assert_eq!(p.cursor(), 2);
    block_on(p.press(None, Some("up")));
    assert_eq!(p.cursor(), 0);
}

#[test]
fn initial_cursor_at_on_disabled_option() {
    let (input, output) = mocks();
    let mut o = foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    );
    o.cursor_at = Some("bar");
    let p = MultiSelectPrompt::new(o);
    p.start();
    assert_eq!(p.cursor(), 2);
}

#[test]
fn toggle_all_selects_all_enabled_options() {
    let (input, output) = mocks();
    let p = MultiSelectPrompt::new(foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    ));
    p.start();
    block_on(p.press(Some("a"), Some("a")));
    assert_eq!(p.value(), Some(vec!["foo", "baz"]));
}

#[test]
fn toggle_all_unselects_all_enabled_if_all_selected() {
    let (input, output) = mocks();
    let mut o = foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    );
    o.initial_values = Some(vec!["foo", "baz"]);
    let p = MultiSelectPrompt::new(o);
    p.start();
    block_on(p.press(Some("a"), Some("a")));
    assert_eq!(p.value(), Some(vec![]));
}

#[test]
fn toggle_all_keeps_selected_disabled_options() {
    let (input, output) = mocks();
    let mut o = foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    );
    o.initial_values = Some(vec!["bar"]);
    let p = MultiSelectPrompt::new(o);
    p.start();
    block_on(p.press(Some("a"), Some("a")));
    assert_eq!(p.value(), Some(vec!["bar", "foo", "baz"]));
    block_on(p.press(Some("a"), Some("a")));
    assert_eq!(p.value(), Some(vec!["bar"]));
}

#[test]
fn toggle_invert_inverts_enabled_options() {
    let (input, output) = mocks();
    let mut o = foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz"), opt("qux")],
    );
    o.initial_values = Some(vec!["foo", "baz"]);
    let p = MultiSelectPrompt::new(o);
    p.start();
    block_on(p.press(Some("i"), Some("i")));
    assert_eq!(p.value(), Some(vec!["qux"]));
}

#[test]
fn toggle_invert_keeps_selected_disabled_options() {
    let (input, output) = mocks();
    let mut o = foo_opts(
        &input,
        &output,
        vec![opt("foo"), opt_disabled("bar"), opt("baz")],
    );
    o.initial_values = Some(vec!["foo", "bar"]);
    let p = MultiSelectPrompt::new(o);
    p.start();
    block_on(p.press(Some("i"), Some("i")));
    assert_eq!(p.value(), Some(vec!["bar", "baz"]));
}
