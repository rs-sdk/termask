// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the date prompt.

mod common;

use std::sync::Arc;

use chrono::NaiveDate;
use termask::ansi::HIDE_CURSOR;
use termask::key::{Key, PendingInput};
use termask::output::BufferOutput;
use termask::prompts::date::{DateFormat, DateOptions, DatePrompt, SegmentType};
use termask::utils::CANCEL;

use common::*;

fn d(iso: &str) -> NaiveDate {
    NaiveDate::parse_from_str(&iso[..10], "%Y-%m-%d").unwrap()
}

fn opts(input: &Arc<PendingInput>, output: &Arc<BufferOutput>) -> DateOptions {
    DateOptions {
        render: Box::new(|_| Some("foo".to_string())),
        format: Some(DateFormat::Ymd),
        locale: None,
        separator: None,
        default_value: None,
        initial_value: None,
        min_date: None,
        max_date: None,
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
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn initial_value_displays_correctly() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(p.user_input(), "2025/01/15");
    assert_eq!(p.value(), Some(d("2025-01-15")));
}

#[test]
fn left_right_navigates_between_segments() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (0, 0)
    );
    block_on(p.press(None, Some("right")));
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (1, 0)
    );
    block_on(p.press(None, Some("right")));
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (2, 0)
    );
    block_on(p.press(None, Some("left")));
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (1, 0)
    );
}

#[test]
fn up_down_increments_and_decrements_segment() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("up")));
    assert_eq!(p.user_input(), "2025/02/15");
    block_on(p.press(None, Some("down")));
    assert_eq!(p.user_input(), "2025/01/15");
}

#[test]
fn up_down_on_one_segment_leaves_others_blank() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    assert_eq!(p.user_input(), "____/__/__");
    block_on(p.press(None, Some("up")));
    assert_eq!(p.user_input(), "0001/__/__");
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("up")));
    assert_eq!(p.user_input(), "0001/01/__");
}

#[test]
fn min_max_date_up_on_blank_starts_at_min() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.min_date = Some(d("2025-03-10"));
    o.max_date = Some(d("2025-11-20"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(p.user_input(), "____/__/__");
    block_on(p.press(None, Some("up")));
    assert_eq!(p.user_input(), "2025/__/__");
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("up")));
    assert_eq!(p.user_input(), "2025/03/__");
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("up")));
    assert_eq!(p.user_input(), "2025/03/10");
}

#[test]
fn min_max_date_down_on_blank_starts_at_max() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.min_date = Some(d("2025-03-10"));
    o.max_date = Some(d("2025-11-20"));
    let p = DatePrompt::new(o);
    p.start();
    block_on(p.press(None, Some("down")));
    assert_eq!(p.user_input(), "2025/__/__");
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("down")));
    assert_eq!(p.user_input(), "2025/11/__");
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("down")));
    assert_eq!(p.user_input(), "2025/11/20");
}

#[test]
fn digit_by_digit_editing_left_to_right() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (0, 0)
    );
    for c in ['2', '0', '2', '3'] {
        block_on(p.press_key(seq(&c.to_string())));
    }
    assert_eq!(p.user_input(), "2023/01/15");
}

#[test]
fn backspace_clears_entire_segment() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-12-21"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(p.user_input(), "2025/12/21");
    block_on(p.press(None, Some("backspace")));
    assert_eq!(p.user_input(), "____/12/21");
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (0, 0)
    );
}

#[test]
fn backspace_clears_segment_at_first_char() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    block_on(p.press_key(seq("2")));
    assert_eq!(p.user_input(), "___2/__/__");
    block_on(p.press_key(Key {
        char: Some("\u{7f}".to_string()),
        sequence: Some("\u{7f}".to_string()),
        ..Key::default()
    }));
    assert_eq!(p.user_input(), "____/__/__");
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (0, 0)
    );
}

#[test]
fn digit_input_jumps_to_next_segment_when_complete() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    for c in "2025".chars() {
        block_on(p.press_key(seq(&c.to_string())));
    }
    assert_eq!(p.user_input(), "2025/__/__");
    assert_eq!(
        (
            p.segment_cursor().segment_index,
            p.segment_cursor().position_in_segment
        ),
        (1, 0)
    );
}

#[test]
fn submit_returns_date_for_valid_date() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-31"));
    let p = DatePrompt::new(o);
    p.start();
    block_on(p.press(None, Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some(d("2025-01-31")))));
}

#[test]
fn can_cancel() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    block_on(p.press(Some("escape"), Some("escape")));
    assert_eq!(p.take_result(), Some(Err(CANCEL)));
}

#[test]
fn default_value_used_when_invalid_date_submitted() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.default_value = Some(d("2025-06-15"));
    let p = DatePrompt::new(o);
    p.start();
    block_on(p.press(None, Some("return")));
    assert_eq!(p.take_result(), Some(Ok(Some(d("2025-06-15")))));
}

#[test]
fn supports_mdy_format() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.format = Some(DateFormat::Mdy);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(p.user_input(), "01/15/2025");
}

#[test]
fn supports_dmy_format() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.format = Some(DateFormat::Dmy);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(p.user_input(), "15/01/2025");
}

#[test]
fn rejects_invalid_month_via_pending_tens_digit() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    block_on(p.press(None, Some("right")));
    block_on(p.press_key(seq("1")));
    assert_eq!(p.segment_values().month, "01");
    block_on(p.press_key(seq("3")));
    assert_eq!(p.inline_error(), "There are only 12 months in a year");
}

#[test]
fn rejects_invalid_day_via_pending_tens_digit() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("right")));
    block_on(p.press_key(seq("2")));
    block_on(p.press_key(seq("0")));
    assert_eq!(p.inline_error(), "");
}

#[test]
fn accepts_day_31_via_pending_tens_digit() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    for c in "2024123".chars() {
        block_on(p.press_key(seq(&c.to_string())));
    }
    assert_eq!(p.user_input(), "2024/12/03");
    assert_eq!(p.segment_cursor().segment_index, 2);
    block_on(p.press_key(seq("1")));
    assert_eq!(p.user_input(), "2024/12/31");
    assert_eq!(p.value(), Some(d("2024-12-31")));
}

#[test]
fn accepts_day_31_as_first_segment_in_dmy() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.format = Some(DateFormat::Dmy);
    let p = DatePrompt::new(o);
    p.start();
    for c in "31122024".chars() {
        block_on(p.press_key(seq(&c.to_string())));
    }
    assert_eq!(p.user_input(), "31/12/2024");
    assert_eq!(p.value(), Some(d("2024-12-31")));
}

#[test]
fn rejects_day_above_31_via_pending_tens_digit() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    block_on(p.press(None, Some("right")));
    block_on(p.press(None, Some("right")));
    block_on(p.press_key(seq("3")));
    block_on(p.press_key(seq("2")));
    assert_eq!(p.inline_error(), "There are only 31 days in any month");
    assert_eq!(p.segment_values().day, "03");
}

#[test]
fn segment_values_reflects_current_input() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    let sv = p.segment_values();
    assert_eq!(sv.year, "2025");
    assert_eq!(sv.month, "01");
    assert_eq!(sv.day, "15");
}

#[test]
fn segment_cursor_tracks_position() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    block_on(p.press(None, Some("right")));
    let c = p.segment_cursor();
    assert_eq!(c.segment_index, 1);
    assert_eq!(c.position_in_segment, 0);
}

#[test]
fn segment_values_updates_on_submit() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.initial_value = Some(d("2025-01-15"));
    let p = DatePrompt::new(o);
    p.start();
    block_on(p.press(None, Some("return")));
    let sv = p.segment_values();
    assert_eq!(sv.year, "2025");
    assert_eq!(sv.month, "01");
    assert_eq!(sv.day, "15");
}

#[test]
fn formatted_value_returns_formatted_string() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.format = Some(DateFormat::Mdy);
    o.initial_value = Some(d("2025-03-15"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(p.formatted_value(), "03/15/2025");
}

#[test]
fn segments_exposes_segment_config() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.format = Some(DateFormat::Dmy);
    let p = DatePrompt::new(o);
    p.start();
    let segs = p.segments();
    assert_eq!(segs.len(), 3);
    assert_eq!(segs[0].kind, SegmentType::Day);
    assert_eq!(segs[0].len, 2);
    assert_eq!(segs[1].kind, SegmentType::Month);
    assert_eq!(segs[2].kind, SegmentType::Year);
    assert_eq!(segs[2].len, 4);
}

#[test]
fn separator_defaults_to_slash() {
    let (input, output) = mocks();
    let p = DatePrompt::new(opts(&input, &output));
    p.start();
    assert_eq!(p.separator(), "/");
}

#[test]
fn locale_auto_detects_format() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.format = None;
    o.locale = Some("en-US".to_string());
    o.initial_value = Some(d("2025-03-15"));
    let p = DatePrompt::new(o);
    p.start();
    let segs = p.segments();
    assert_eq!(segs[0].kind, SegmentType::Month);
    assert_eq!(segs[1].kind, SegmentType::Day);
    assert_eq!(segs[2].kind, SegmentType::Year);
}

#[test]
fn explicit_format_overrides_locale() {
    let (input, output) = mocks();
    let mut o = opts(&input, &output);
    o.format = Some(DateFormat::Ymd);
    o.locale = Some("en-US".to_string());
    o.initial_value = Some(d("2025-03-15"));
    let p = DatePrompt::new(o);
    p.start();
    assert_eq!(p.segments()[0].kind, SegmentType::Year);
}
