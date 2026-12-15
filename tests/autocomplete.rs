// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the autocomplete prompt.

mod common;

use std::sync::Arc;

use termask::ansi::{inverse, HIDE_CURSOR};
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompt::PromptEvent;
use termask::prompts::autocomplete::{
    AutoInitial, AutoValue, AutocompleteOptions, AutocompletePrompt, OptionSource,
};
use termask::prompts::select::SelectOption;

use common::*;

type Opt = SelectOption<&'static str>;
type P = AutocompletePrompt<&'static str, Opt>;

fn test_options() -> Vec<Opt> {
    ["apple", "banana", "cherry", "grape", "orange"]
        .iter()
        .map(|v| Opt {
            value: *v,
            label: Some(v[..1].to_uppercase() + &v[1..]),
            hint: None,
            disabled: false,
        })
        .collect()
}

fn labeled(v: &'static str) -> Opt {
    Opt {
        value: v,
        label: Some(v[..1].to_uppercase() + &v[1..]),
        hint: None,
        disabled: false,
    }
}

fn foo_opts(
    input: &Arc<PendingInput>,
    output: &Arc<BufferOutput>,
) -> AutocompleteOptions<&'static str, Opt> {
    AutocompleteOptions {
        render: Box::new(|_| Some("foo".to_string())),
        options: OptionSource::Static(test_options()),
        filter: None,
        multiple: None,
        placeholder: None,
        complete_on_tab: None,
        initial_value: None,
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
    let p = P::new(foo_opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn initial_options_match_provided_options() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    assert_eq!(p.filtered_options().len(), test_options().len());
    assert_eq!(p.cursor(), 0);
}

#[test]
fn cursor_navigation_with_event_emitter() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    assert_eq!(p.cursor(), 0);
    p.emit(PromptEvent::Key(
        Some("".to_string()),
        termask::key::Key::named("down"),
    ));
    assert_eq!(p.cursor(), 1);
    p.emit(PromptEvent::Key(
        Some("".to_string()),
        termask::key::Key::named("up"),
    ));
    assert_eq!(p.cursor(), 0);
}

#[test]
fn initial_value_selects_correct_option() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.initial_value = Some(AutoInitial::Many(vec!["cherry"]));
    let p = P::new(o);
    let cherry_index = test_options()
        .iter()
        .position(|o| o.value == "cherry")
        .unwrap();
    assert_eq!(p.cursor(), cherry_index);
    assert_eq!(p.selected_values(), vec!["cherry"]);
}

#[test]
fn initial_value_defaults_to_first_option_when_non_multiple() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    assert_eq!(p.cursor(), 0);
    assert_eq!(p.selected_values(), vec!["apple"]);
}

#[test]
fn initial_value_is_empty_when_multiple() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.multiple = Some(true);
    let p = P::new(o);
    assert_eq!(p.cursor(), 0);
    assert_eq!(p.selected_values(), Vec::<&str>::new());
}

#[test]
fn filtering_through_user_input() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    assert_eq!(p.filtered_options().len(), test_options().len());
    block_on(p.press_char('a'));
    assert!(p.filtered_options().len() < test_options().len());
    assert!(p.filtered_options().iter().any(|o| o.value == "apple"));
}

#[test]
fn default_filter_function_works_correctly() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('a'));
    block_on(p.press_char('p'));
    assert_eq!(
        p.filtered_options(),
        vec![labeled("apple"), labeled("grape")]
    );
    block_on(p.press_char('z'));
    assert_eq!(p.filtered_options(), Vec::<Opt>::new());
}

#[test]
fn submit_without_nav_resolves_to_first_option_in_non_multiple() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.selected_values(), vec!["apple"]);
    assert_eq!(p.take_result(), Some(Ok(Some(AutoValue::One("apple")))));
}

#[test]
fn submit_without_nav_resolves_to_empty_in_multiple() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.multiple = Some(true);
    let p = P::new(o);
    p.start();
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.selected_values(), Vec::<&str>::new());
    assert_eq!(
        p.take_result(),
        Some(Ok(Some(AutoValue::Many(Vec::<&str>::new()))))
    );
}

#[test]
fn tab_with_empty_input_and_placeholder_fills_input() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.placeholder = Some("apple".to_string());
    let p = P::new(o);
    p.start();
    block_on(p.press(Some("\t"), Some("tab")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.user_input(), "apple");
    assert_eq!(p.take_result(), Some(Ok(Some(AutoValue::One("apple")))));
}

#[test]
fn options_as_function_skips_default_filter() {
    let (input, output) = mocks();
    let dynamic = vec![labeled("apple"), labeled("banana")];
    let mut o = foo_opts(&input, &output);
    o.options = OptionSource::Dynamic(Arc::new(move |_input: &str| dynamic.clone()));
    let p = P::new(o);
    p.start();
    block_on(p.press_char('z'));
    assert_eq!(
        p.filtered_options(),
        vec![labeled("apple"), labeled("banana")]
    );
}

#[test]
fn options_as_function_applies_user_provided_filter() {
    let (input, output) = mocks();
    let dynamic = vec![labeled("apple"), labeled("banana"), labeled("cherry")];
    let mut o = foo_opts(&input, &output);
    o.options = OptionSource::Dynamic(Arc::new(move |_input: &str| dynamic.clone()));
    o.filter = Some(Arc::new(|search: &str, opt: &Opt| {
        opt.label
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .ends_with(&search.to_lowercase())
    }));
    let p = P::new(o);
    p.start();
    block_on(p.press_char('a'));
    assert_eq!(p.filtered_options(), vec![labeled("banana")]);
}

#[test]
fn tab_with_non_matching_placeholder_does_not_fill_input() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.placeholder = Some("Type to search...".to_string());
    let p = P::new(o);
    p.start();
    block_on(p.press(Some("\t"), Some("tab")));
    assert_ne!(p.user_input(), "Type to search...");
}

#[test]
fn complete_on_tab_fills_input_with_focused_option() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.complete_on_tab = Some(true);
    let p = P::new(o);
    p.start();
    for c in "ban".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(Some("\t"), Some("tab")));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.user_input(), "banana");
    assert_eq!(p.take_result(), Some(Ok(Some(AutoValue::One("banana")))));
}

#[test]
fn complete_on_tab_with_no_matches_leaves_input_unchanged() {
    let (input, output) = mocks();
    let mut o = foo_opts(&input, &output);
    o.complete_on_tab = Some(true);
    let p = P::new(o);
    p.start();
    for _ in 0..3 {
        block_on(p.press_char('z'));
    }
    block_on(p.press(Some("\t"), Some("tab")));
    assert_eq!(p.user_input(), "zzz");
}

#[test]
fn tab_does_not_complete_when_complete_on_tab_not_set() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    for c in "ban".chars() {
        block_on(p.press_char(c));
    }
    block_on(p.press(Some("\t"), Some("tab")));
    assert_eq!(p.user_input(), "ban");
}

#[test]
fn highlights_character_at_text_cursor() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('a'));
    block_on(p.press_char('p'));
    block_on(p.press(None, Some("left")));
    assert_eq!(p.user_input_with_cursor(), format!("a{}", inverse("p")));
}

#[test]
fn keeps_text_cursor_in_place_when_navigating_options() {
    let (input, output) = mocks();
    let p = P::new(foo_opts(&input, &output));
    p.start();
    block_on(p.press_char('a'));
    block_on(p.press_char('n'));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("left")));
    block_on(p.press(None, Some("down")));
    assert_eq!(p.cursor(), 1);
    assert_eq!(p.user_input_with_cursor(), format!("{}n", inverse("a")));
}
