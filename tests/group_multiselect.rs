// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the group multi-select prompt.

mod common;

use std::sync::Arc;

use termask::ansi::HIDE_CURSOR;
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompts::group_multiselect::{GroupMultiSelectOptions, GroupMultiSelectPrompt};
use termask::prompts::select::SelectOption;

use common::*;

fn foo_opts(
    input: &Arc<PendingInput>,
    output: &Arc<BufferOutput>,
) -> GroupMultiSelectOptions<&'static str, SelectOption<&'static str>> {
    GroupMultiSelectOptions {
        render: Box::new(|_| Some("foo".to_string())),
        groups: vec![(
            "group".to_string(),
            vec![SelectOption::new("foo"), SelectOption::new("bar")],
        )],
        initial_values: None,
        required: None,
        cursor_at: None,
        selectable_groups: None,
        accessible: None,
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
    let p = GroupMultiSelectPrompt::new(foo_opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn toggles_option_with_ideographic_space() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.selectable_groups = Some(false);
    let p = GroupMultiSelectPrompt::new(o);
    p.start();
    block_on(p.press_key(ime("　", "\u{3000}")));
    assert_eq!(p.value(), Some(vec!["foo"]));
    block_on(p.press_key(ime("　", "\u{3000}")));
    assert_eq!(p.value(), Some(vec![]));
}

#[test]
fn does_not_throw_if_empty_options() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.groups = vec![];
    let p = GroupMultiSelectPrompt::new(o);
    p.start();
    block_on(p.press(None, Some("space")));
}
