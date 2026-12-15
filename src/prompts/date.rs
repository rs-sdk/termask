// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Uses `chrono::NaiveDate` for the submitted value (UTC midnight). The
//! prompt supports segment editing, bounds clamping, locale format
//! detection, and a pending-tens-digit flow.
//!
//! Locale format detection uses a locale prefix table to approximate the
//! segment order and separator; Rust has no ICU equivalent in scope. Pass
//! `format` (and `separator`) for exact control.

use std::sync::Arc;

use chrono::{Datelike, Months, NaiveDate};

use crate::key::{Key, KeyInput};
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared};
use crate::settings::{settings, Action};
use crate::signal::AbortSignal;
use crate::validation::SharedValidate;

use super::{default_input, default_output};

/// The date component represented by a format segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentType {
    Year,
    Month,
    Day,
}

/// A single editable segment of a date format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub kind: SegmentType,
    pub len: usize,
}

const SEGMENTS: [(char, Segment); 3] = [
    (
        'Y',
        Segment {
            kind: SegmentType::Year,
            len: 4,
        },
    ),
    (
        'M',
        Segment {
            kind: SegmentType::Month,
            len: 2,
        },
    ),
    (
        'D',
        Segment {
            kind: SegmentType::Day,
            len: 2,
        },
    ),
];

/// Build the segment list from a format string.
fn segments_for(fmt: &str) -> Vec<Segment> {
    fmt.chars()
        .filter_map(|c| SEGMENTS.iter().find(|(k, _)| *k == c).map(|(_, s)| *s))
        .collect()
}

/// Result of [`detect_locale_format`].
struct DetectedFormat {
    segments: Vec<Segment>,
    separator: String,
}

fn order_for(order: &[SegmentType]) -> Vec<Segment> {
    order
        .iter()
        .map(|kind| match kind {
            SegmentType::Year => SEGMENTS[0].1,
            SegmentType::Month => SEGMENTS[1].1,
            SegmentType::Day => SEGMENTS[2].1,
        })
        .collect()
}

/// Detect the segment order from a locale using a prefix table
/// (see module docs). Order follows common layouts: CJK → YMD, most of
/// Europe/LatAm/Africa/Asia → DMY, US-style English and unlisted locales →
/// MDY.
fn detect_locale_format(locale: Option<&str>) -> DetectedFormat {
    let loc = locale.unwrap_or("en-US").to_lowercase();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| loc.starts_with(p));

    let order: &[SegmentType] = if starts(&["ja", "zh", "ko"]) {
        &[SegmentType::Year, SegmentType::Month, SegmentType::Day]
    } else if starts(&[
        "en-gb", "en-au", "en-ie", "en-nz", "en-za", "en-in", "en-150", "en-ke", "en-ng", "en-ug",
        "en-tz", "en-zw", "en-bw", "en-na", "en-mz", "en-mu", "pt", "es", "nl", "de", "fr", "it",
        "ru", "uk", "be", "pl", "cs", "sk", "hu", "ro", "bg", "hr", "sl", "sr", "mk", "bs", "me",
        "et", "lv", "lt", "fi", "sv", "no", "nb", "nn", "da", "is", "fo", "ga", "cy", "gd", "mt",
        "lb", "rm", "co", "sc", "fur", "lij", "nap", "pms", "vec", "lld", "gl", "ca", "eu", "ast",
        "an", "ext", "oc", "br", "kw", "io", "ia", "vo", "sq", "hy", "ka", "az", "kk", "uz", "mn",
        "ne", "si", "km", "lo", "my", "bn", "ta", "te", "kn", "ml", "gu", "pa", "ur", "hi", "th",
        "vi", "id", "ms", "fil", "ceb", "jv", "su", "am", "ti", "sw", "af", "zu", "xh", "st", "tn",
        "ts", "ss", "ve", "nr", "nd", "rw", "lg", "ak", "ee", "el", "tr", "he", "ar", "fa", "ps",
        "sd", "ug", "yi", "dv", "bo", "dz", "ii", "mni", "sat", "sa",
    ]) {
        &[SegmentType::Day, SegmentType::Month, SegmentType::Year]
    } else {
        &[SegmentType::Month, SegmentType::Day, SegmentType::Year]
    };

    // Separators vary by locale ('.', '-', '/', ' '); approximate the
    // common ones: Germanic/Central-European locales tend toward '.' or '-',
    // the rest '/'.
    let separator = if starts(&[
        "de", "nl", "cs", "sk", "hu", "pl", "ro", "bg", "hr", "sl", "et", "lv", "lt", "uk", "ru",
        "sr", "mk", "sq", "hy", "ka", "az", "kk", "uz", "mn", "ne", "si", "my", "lo", "km", "th",
        "vi", "id", "ms", "fil", "ceb", "jv", "su", "am", "ti", "sw", "af", "zu", "xh", "st", "tn",
        "ts", "ss", "ve", "nr", "nd", "rw", "lg", "ak", "ee", "fo", "ga", "cy", "gd", "mt", "lb",
        "rm", "co", "sc", "fur", "lij", "nap", "pms", "vec", "lld", "gl", "ca", "eu", "ast", "an",
        "ext", "oc", "br", "kw", "io", "ia", "vo",
    ]) {
        if starts(&["de", "nl"]) {
            "."
        } else {
            "-"
        }
    } else {
        "/"
    };

    DetectedFormat {
        segments: order_for(order),
        separator: separator.to_string(),
    }
}

/// String segment values for a date (`'____'`, `'__'`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateParts {
    pub year: String,
    pub month: String,
    pub day: String,
}

/// Supported date segment orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFormat {
    Ymd,
    Mdy,
    Dmy,
}

impl DateFormat {
    fn as_str(self) -> &'static str {
        match self {
            DateFormat::Ymd => "YMD",
            DateFormat::Mdy => "MDY",
            DateFormat::Dmy => "DMY",
        }
    }
}

/// Parse a segment value into a number, treating `_` as zero.
fn parse_segment_to_num(s: &str) -> i64 {
    let cleaned: String = if s.is_empty() {
        "0".to_string()
    } else {
        s.chars().map(|c| if c == '_' { '0' } else { c }).collect()
    };
    cleaned.parse::<i64>().unwrap_or(0)
}

/// Parse the date parts into (year, month, day) numbers.
fn parse(parts: &DateParts) -> (i64, i64, i64) {
    (
        parse_segment_to_num(&parts.year),
        parse_segment_to_num(&parts.month),
        parse_segment_to_num(&parts.day),
    )
}

/// Number of days in the given 1-based month. A zero year/month defaults to
/// 2001/1; out-of-range months roll over via `checked_add_months` for the
/// ranges reachable here.
fn days_in_month(year: i64, month: i64) -> u32 {
    let y = if year == 0 { 2001 } else { year };
    let m = if month == 0 { 1 } else { month };
    if m < 0 {
        return 31;
    }
    NaiveDate::from_ymd_opt(y.clamp(i32::MIN as i64, i32::MAX as i64) as i32, 1, 1)
        .and_then(|d| {
            d.checked_add_months(Months::new(
                u32::try_from(m).unwrap_or(u32::MAX).min(u32::MAX / 2),
            ))
        })
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(31)
}

/// Validate parts into a (year, month, day) triple.
fn valid_parts(parts: &DateParts) -> Option<(i64, i64, i64)> {
    let (year, month, day) = parse(parts);
    if year == 0 || !(1..=9999).contains(&year) {
        return None;
    }
    if !(1..=12).contains(&month) {
        return None;
    }
    if day < 1 {
        return None;
    }
    let d = NaiveDate::from_ymd_opt(year as i32, month as u32, day as u32)?;
    Some((d.year() as i64, d.month() as i64, d.day() as i64))
}

/// Convert valid parts into a `NaiveDate` (UTC date).
fn to_date(parts: &DateParts) -> Option<NaiveDate> {
    let (y, m, d) = valid_parts(parts)?;
    NaiveDate::from_ymd_opt(y as i32, m as u32, d as u32)
}

/// Compute the min/max bounds for a segment given the current date.
fn segment_bounds(
    kind: SegmentType,
    ctx: (i64, i64),
    min_date: Option<NaiveDate>,
    max_date: Option<NaiveDate>,
) -> (i64, i64) {
    let min_p = min_date.map(|d| (d.year() as i64, d.month() as i64, d.day() as i64));
    let max_p = max_date.map(|d| (d.year() as i64, d.month() as i64, d.day() as i64));
    match kind {
        SegmentType::Year => (
            min_p.map(|p| p.0).unwrap_or(1),
            max_p.map(|p| p.0).unwrap_or(9999),
        ),
        SegmentType::Month => (
            match min_p {
                Some(p) if ctx.0 == p.0 => p.1,
                _ => 1,
            },
            match max_p {
                Some(p) if ctx.0 == p.0 => p.1,
                _ => 12,
            },
        ),
        SegmentType::Day => (
            match min_p {
                Some(p) if ctx.0 == p.0 && ctx.1 == p.1 => p.2,
                _ => 1,
            },
            match max_p {
                Some(p) if ctx.0 == p.0 && ctx.1 == p.1 => p.2,
                _ => days_in_month(ctx.0, ctx.1) as i64,
            },
        ),
    }
}

/// Options for [`DatePrompt`].
pub struct DateOptions {
    pub render: RenderFn<NaiveDate, DateState>,
    /// Explicit format; when `None`, locale detection is used.
    pub format: Option<DateFormat>,
    pub locale: Option<String>,
    pub separator: Option<String>,
    pub default_value: Option<NaiveDate>,
    pub initial_value: Option<NaiveDate>,
    pub min_date: Option<NaiveDate>,
    pub max_date: Option<NaiveDate>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<NaiveDate>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// The active segment index and the position within that segment.
#[derive(Debug, Clone, Copy, Default)]
pub struct SegmentCursor {
    pub segment_index: usize,
    pub position_in_segment: usize,
}

/// Per-prompt state for the date prompt.
pub struct DateState {
    pub segments: Vec<Segment>,
    pub separator: String,
    pub segment_values: DateParts,
    pub min_date: Option<NaiveDate>,
    pub max_date: Option<NaiveDate>,
    pub segment_cursor: SegmentCursor,
    pub segment_selected: bool,
    pub pending_tens_digit: Option<String>,
    pub inline_error: String,
    /// Default value, used as a fallback when finalizing.
    default_value: Option<NaiveDate>,
}

/// Prompt type for date input.
pub type DatePrompt = Prompt<NaiveDate, DateState>;

impl DateState {
    /// Format the given parts into a display string using the active segments.
    fn format(&self, parts: &DateParts) -> String {
        self.segments
            .iter()
            .map(|s| match s.kind {
                SegmentType::Year => parts.year.as_str(),
                SegmentType::Month => parts.month.as_str(),
                SegmentType::Day => parts.day.as_str(),
            })
            .collect::<Vec<_>>()
            .join(&self.separator)
    }

    /// Refresh the shared input and value from the current segments.
    fn refresh(&mut self, shared: &mut Shared<NaiveDate>) {
        let display = self.format(&self.segment_values);
        shared.set_user_input(&display, false);
        shared.set_value(to_date(&self.segment_values));
    }

    /// Clamp and return the active segment and its index.
    fn seg(&mut self) -> Option<(Segment, usize)> {
        if self.segments.is_empty() {
            return None;
        }
        let index = self
            .segment_cursor
            .segment_index
            .min(self.segments.len() - 1);
        let segment = self.segments[index];
        self.segment_cursor.position_in_segment = self
            .segment_cursor
            .position_in_segment
            .min(segment.len.saturating_sub(1));
        Some((segment, index))
    }

    /// Move the active segment by `direction`.
    fn navigate(&mut self, direction: i64) {
        self.inline_error.clear();
        self.pending_tens_digit = None;
        let Some((_, index)) = self.seg() else {
            return;
        };
        let len = self.segments.len() as i64;
        self.segment_cursor.segment_index = (index as i64 + direction).clamp(0, len - 1) as usize;
        self.segment_cursor.position_in_segment = 0;
        self.segment_selected = true;
    }

    /// Adjust the active segment value by `direction`.
    fn adjust(&mut self, shared: &mut Shared<NaiveDate>, direction: i64) {
        let Some((segment, _)) = self.seg() else {
            return;
        };
        let raw = self.raw_of(segment.kind);
        let is_blank = raw.chars().all(|c| c == '_');
        let num = parse_segment_to_num(&raw);
        let (cy, cm, _) = parse(&self.segment_values);
        let (min, max) = segment_bounds(segment.kind, (cy, cm), self.min_date, self.max_date);
        let next = if is_blank {
            if direction == 1 {
                min
            } else {
                max
            }
        } else {
            (num + direction).clamp(min, max)
        };
        self.set_raw(
            segment.kind,
            format!("{:0>width$}", next, width = segment.len),
        );
        self.segment_selected = true;
        self.pending_tens_digit = None;
        self.refresh(shared);
    }

    /// Raw segment value for `kind`.
    fn raw_of(&self, kind: SegmentType) -> String {
        match kind {
            SegmentType::Year => self.segment_values.year.clone(),
            SegmentType::Month => self.segment_values.month.clone(),
            SegmentType::Day => self.segment_values.day.clone(),
        }
    }

    /// Write a raw segment value for `kind`.
    fn set_raw(&mut self, kind: SegmentType, value: String) {
        match kind {
            SegmentType::Year => self.segment_values.year = value,
            SegmentType::Month => self.segment_values.month = value,
            SegmentType::Day => self.segment_values.day = value,
        }
    }

    /// Validate a single segment, returning an error message if invalid.
    fn validate_segment(&self, parts: &DateParts, kind: SegmentType) -> Option<String> {
        let (_, month, day) = parse(parts);
        let msgs = &settings().date.messages;
        if kind == SegmentType::Month && !(0..=12).contains(&month) {
            return Some(msgs.invalid_month.clone());
        }
        if kind == SegmentType::Day && !(0..=31).contains(&day) {
            return Some((msgs.invalid_day)(31, "any month"));
        }
        None
    }

    /// Handle a key/character input event.
    fn on_key_inner(&mut self, shared: &mut Shared<NaiveDate>, char: Option<&str>, key: &Key) {
        // Backspace
        let is_backspace = key.name.as_deref() == Some("backspace")
            || key.sequence.as_deref() == Some("\x7f")
            || key.sequence.as_deref() == Some("\x08")
            || char == Some("\x7f")
            || char == Some("\x08");
        if is_backspace {
            self.inline_error.clear();
            let Some((segment, _)) = self.seg() else {
                return;
            };
            if self.raw_of(segment.kind).chars().all(|c| c == '_') {
                self.navigate(-1);
                return;
            }
            self.set_raw(segment.kind, "_".repeat(segment.len));
            self.segment_selected = true;
            self.segment_cursor.position_in_segment = 0;
            self.refresh(shared);
            return;
        }

        // Tab navigation
        if key.name.as_deref() == Some("tab") {
            self.inline_error.clear();
            let Some((_, index)) = self.seg() else {
                return;
            };
            let dir: i64 = if key.shift { -1 } else { 1 };
            let next = index as i64 + dir;
            if next >= 0 && next < self.segments.len() as i64 {
                self.segment_cursor.segment_index = next as usize;
                self.segment_cursor.position_in_segment = 0;
                self.segment_selected = true;
            }
            return;
        }

        // Digit input.
        let is_digit = char
            .map(|c| c.len() == 1 && c.bytes().next().is_some_and(|b| b.is_ascii_digit()))
            .unwrap_or(false);
        if !is_digit {
            return;
        }
        let c = char.unwrap();
        let Some((segment, index)) = self.seg() else {
            return;
        };

        let display = self.raw_of(segment.kind);
        let is_blank = display.chars().all(|ch| ch == '_');

        // Pending tens digit: complete the two-digit entry.
        if self.segment_selected && self.pending_tens_digit.is_some() && !is_blank {
            let new_val = format!("{}{}", self.pending_tens_digit.as_deref().unwrap(), c);
            let mut new_parts = self.segment_values.clone();
            match segment.kind {
                SegmentType::Year => new_parts.year = new_val.clone(),
                SegmentType::Month => new_parts.month = new_val.clone(),
                SegmentType::Day => new_parts.day = new_val.clone(),
            }
            if let Some(err) = self.validate_segment(&new_parts, segment.kind) {
                self.inline_error = err;
                self.pending_tens_digit = None;
                self.segment_selected = false;
                return;
            }
            self.inline_error.clear();
            self.set_raw(segment.kind, new_val);
            self.pending_tens_digit = None;
            self.segment_selected = false;
            self.refresh(shared);
            if index < self.segments.len() - 1 {
                self.segment_cursor.segment_index = index + 1;
                self.segment_cursor.position_in_segment = 0;
                self.segment_selected = true;
            }
            return;
        }

        // Clear-on-type: typing into a selected filled segment clears it.
        if self.segment_selected && !is_blank {
            self.set_raw(segment.kind, "_".repeat(segment.len));
            self.segment_cursor.position_in_segment = 0;
        }
        self.segment_selected = false;
        self.pending_tens_digit = None;

        let display = self.raw_of(segment.kind);
        let first_blank = display.find('_').map(|i| i as i64).unwrap_or(-1);
        let pos = if first_blank >= 0 {
            first_blank
        } else {
            (self.segment_cursor.position_in_segment as i64).min(segment.len as i64 - 1)
        };
        if pos < 0 || pos >= segment.len as i64 {
            return;
        }
        let pos = pos as usize;

        let mut new_val = String::with_capacity(display.len());
        new_val.push_str(&display[..pos]);
        new_val.push_str(c);
        new_val.push_str(&display[pos + 1..]);

        // Smart digit placement.
        let mut should_stay_selected = false;
        if pos == 0
            && display == "__"
            && (segment.kind == SegmentType::Month || segment.kind == SegmentType::Day)
        {
            let digit = c.parse::<i64>().unwrap_or(0);
            new_val = format!("0{c}");
            should_stay_selected = digit
                <= if segment.kind == SegmentType::Month {
                    1
                } else {
                    3
                };
        }
        if segment.kind == SegmentType::Year {
            // Left-pad the accumulated digits with underscores.
            let digits: String = display.chars().filter(|ch| *ch != '_').collect();
            let combined = format!("{digits}{c}");
            new_val = format!(
                "{}{}",
                "_".repeat(segment.len.saturating_sub(combined.len())),
                combined
            );
        }

        if !new_val.contains('_') {
            let mut new_parts = self.segment_values.clone();
            match segment.kind {
                SegmentType::Year => new_parts.year = new_val.clone(),
                SegmentType::Month => new_parts.month = new_val.clone(),
                SegmentType::Day => new_parts.day = new_val.clone(),
            }
            if let Some(err) = self.validate_segment(&new_parts, segment.kind) {
                self.inline_error = err;
                return;
            }
        }
        self.inline_error.clear();

        self.set_raw(segment.kind, new_val.clone());

        // Clamp only when the current segment is fully entered — validation
        // checks the *whole* DateParts, so this is a no-op until all
        // segments are filled.
        if !new_val.contains('_') {
            if let Some((year, month, day)) = valid_parts(&self.segment_values) {
                let max_day = days_in_month(year, month);
                self.segment_values.year = format!("{:04}", year.clamp(0, 9999));
                self.segment_values.month = format!("{:02}", month.clamp(1, 12));
                self.segment_values.day = format!("{:02}", day.clamp(1, max_day as i64));
            }
        }
        self.refresh(shared);

        // Advance cursor using the pre-clamp value.
        let next_blank = new_val.find('_').map(|i| i as i64).unwrap_or(-1);
        if should_stay_selected {
            self.segment_selected = true;
            self.pending_tens_digit = Some(c.to_string());
        } else if next_blank >= 0 {
            self.segment_cursor.position_in_segment = next_blank as usize;
        } else if first_blank >= 0 && index < self.segments.len() - 1 {
            self.segment_cursor.segment_index = index + 1;
            self.segment_cursor.position_in_segment = 0;
            self.segment_selected = true;
        } else {
            self.segment_cursor.position_in_segment = (pos + 1).min(segment.len.saturating_sub(1));
        }
    }
}

impl DatePrompt {
    pub fn new(opts: DateOptions) -> Self {
        let detected = if opts.format.is_some() {
            None
        } else {
            Some(detect_locale_format(opts.locale.as_deref()))
        };
        let segments = opts
            .format
            .map(|f| segments_for(f.as_str()))
            .or_else(|| detected.as_ref().map(|d| d.segments.clone()))
            .unwrap_or_default();
        let separator = opts
            .separator
            .clone()
            .or_else(|| detected.map(|d| d.separator))
            .unwrap_or_else(|| "/".to_string());

        let initial_date = opts.initial_value.or(opts.default_value);
        let segment_values = if let Some(d) = initial_date {
            DateParts {
                year: format!("{:04}", d.year()),
                month: format!("{:02}", d.month()),
                day: format!("{:02}", d.day()),
            }
        } else {
            DateParts {
                year: "____".to_string(),
                month: "__".to_string(),
                day: "__".to_string(),
            }
        };
        let display = segments
            .iter()
            .map(|s| match s.kind {
                SegmentType::Year => segment_values.year.as_str(),
                SegmentType::Month => segment_values.month.as_str(),
                SegmentType::Day => segment_values.day.as_str(),
            })
            .collect::<Vec<_>>()
            .join(&separator);

        let mut shared = Shared::base(
            false,
            Some(opts.input.unwrap_or_else(default_input)),
            opts.output.unwrap_or_else(default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = opts.initial_user_input.or(Some(display));
        shared.validate = opts.validate;
        shared.signal = opts.signal;

        let default_value = opts.default_value;
        let extra = DateState {
            segments,
            separator,
            segment_values,
            min_date: opts.min_date,
            max_date: opts.max_date,
            segment_cursor: SegmentCursor::default(),
            segment_selected: true,
            pending_tens_digit: None,
            inline_error: String::new(),
            default_value,
        };
        let prompt = Prompt::from_inner(Inner {
            shared,
            extra,
            render: Some(opts.render),
        });
        // Refresh the displayed value after construction.
        prompt.with_inner_mut(|inner| inner.extra.refresh(&mut inner.shared));
        prompt.pump_user_input();
        prompt
    }

    /// `inlineError` public field accessor.
    pub fn inline_error(&self) -> String {
        self.with_extra(|s| s.inline_error.clone())
    }

    /// Getter for the segment cursor (returns a copy).
    pub fn segment_cursor(&self) -> SegmentCursor {
        self.with_extra(|s| s.segment_cursor)
    }

    /// Getter for the segment values (returns a copy).
    pub fn segment_values(&self) -> DateParts {
        self.with_extra(|s| s.segment_values.clone())
    }

    /// `segments` getter.
    pub fn segments(&self) -> Vec<Segment> {
        self.with_extra(|s| s.segments.clone())
    }

    /// `separator` getter.
    pub fn separator(&self) -> String {
        self.with_extra(|s| s.separator.clone())
    }

    /// `formattedValue` getter.
    pub fn formatted_value(&self) -> String {
        self.with_extra(|s| {
            s.segments
                .iter()
                .map(|seg| match seg.kind {
                    SegmentType::Year => s.segment_values.year.as_str(),
                    SegmentType::Month => s.segment_values.month.as_str(),
                    SegmentType::Day => s.segment_values.day.as_str(),
                })
                .collect::<Vec<_>>()
                .join(&s.separator)
        })
    }
}

impl PromptState<NaiveDate> for DateState {
    fn on_cursor(&mut self, shared: &mut Shared<NaiveDate>, action: Action) {
        match action {
            Action::Right => self.navigate(1),
            Action::Left => self.navigate(-1),
            Action::Up => self.adjust(shared, 1),
            Action::Down => self.adjust(shared, -1),
            _ => {}
        }
    }

    fn on_key(&mut self, shared: &mut Shared<NaiveDate>, char: Option<&str>, key: &Key) {
        self.on_key_inner(shared, char, key);
    }

    fn on_finalize(&mut self, shared: &mut Shared<NaiveDate>) {
        // Assign the value directly on finalization; no value-change event
        // is emitted.
        let (year, month, day) = parse(&self.segment_values);
        if year != 0 && month != 0 && day != 0 {
            let max_day = days_in_month(year, month);
            self.segment_values.day = format!("{:02}", day.min(max_day as i64));
        }
        shared.value = to_date(&self.segment_values).or(self.default_value);
    }
}
