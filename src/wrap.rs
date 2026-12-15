// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! ANSI-aware text wrapping.
//!
//! Wraps a string to a column width while preserving ANSI escape
//! sequences, used by the prompts with hard wrapping and no trimming.
//!
//! Display width uses [`unicode_width`], which may differ from other
//! width tables on a few ambiguous-width characters.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Remove ANSI escape sequences (CSI, OSC, and single-char escapes) —
/// display width is measured on the stripped string.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: ESC [ ... final byte in 0x40..=0x7e
            Some('[') => {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            // OSC: ESC ] ... terminated by BEL or ESC \
            Some(']') => {
                let mut prev_esc = false;
                for c in chars.by_ref() {
                    if c == '\u{7}' {
                        break;
                    }
                    if prev_esc && c == '\\' {
                        break;
                    }
                    prev_esc = c == '\u{1b}';
                }
            }
            // Two-char escape sequences (e.g. ESC ( B)
            Some('(' | ')' | '*' | '+') => {
                chars.next();
            }
            // Any other single-character escape
            Some(_) => {}
            None => {}
        }
    }
    out
}

/// Display width of a string (ANSI escape sequences are stripped before
/// measuring).
pub fn string_width(s: &str) -> usize {
    if s.contains('\u{1b}') {
        UnicodeWidthStr::width(strip_ansi(s).as_str())
    } else {
        UnicodeWidthStr::width(s)
    }
}

/// Width of a single character (0 for control characters).
pub fn char_width(c: char) -> usize {
    UnicodeWidthChar::width(c).unwrap_or(0)
}

#[derive(Debug, Clone, Copy)]
pub struct WrapOptions {
    /// Break words longer than `columns` (`hard`).
    pub hard: bool,
    /// Trim whitespace at line starts/ends (default `true`).
    pub trim: bool,
    /// Allow wrapping mid-word when a word doesn't fit (default `true`).
    pub word_wrap: bool,
}

impl Default for WrapOptions {
    fn default() -> Self {
        Self {
            hard: false,
            trim: true,
            word_wrap: true,
        }
    }
}

const ESC: char = '\u{1b}';
const CSI: char = '\u{9b}';
const END_CODE: f64 = 39.0;
const ANSI_ESCAPE_BELL: char = '\u{7}';
const ANSI_SGR_TERMINATOR: char = 'm';
const ANSI_ESCAPE_LINK: &str = "\u{1b}]8;;";

fn get_closing_code(opening_code: f64) -> Option<f64> {
    if (30.0..=37.0).contains(&opening_code) || (90.0..=97.0).contains(&opening_code) {
        Some(39.0)
    } else if (40.0..=47.0).contains(&opening_code) || (100.0..=107.0).contains(&opening_code) {
        Some(49.0)
    } else {
        match opening_code as i64 {
            1 | 2 => Some(22.0),
            3 => Some(23.0),
            4 => Some(24.0),
            7 => Some(27.0),
            8 => Some(28.0),
            9 => Some(29.0),
            0 => Some(0.0),
            _ => None,
        }
    }
}

fn wrap_ansi_code(code: f64) -> String {
    format!("\u{1b}[{code}m")
}

fn wrap_ansi_hyperlink(url: &str) -> String {
    format!("\u{1b}]8;;{url}\u{7}")
}

/// An ANSI escape group matched by the group-scanning regex
/// (`/(?:\[(?<code>\d+)m|\]8;;(?<uri>.*)\u0007)/y`), evaluated at the position
/// immediately after an ESC or CSI character.
struct AnsiGroup {
    code: Option<f64>,
    uri: Option<String>,
}

fn parse_ansi_group(text: &str, pos: usize) -> Option<AnsiGroup> {
    let rest = &text[pos..];
    let bytes = rest.as_bytes();
    if bytes.first() == Some(&b'[') {
        // `\[(?<code>\d+)m`
        let mut i = 1;
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i > start && bytes.get(i) == Some(&b'm') {
            let code = rest[start..i].parse::<f64>().ok()?;
            return Some(AnsiGroup {
                code: Some(code),
                uri: None,
            });
        }
        return None;
    }
    if rest.starts_with("]8;;") {
        // `\]8;;(?<uri>.*)\u0007`
        let uri_start = pos + 4;
        if let Some(end) = text[uri_start..].find('\u{7}') {
            return Some(AnsiGroup {
                code: None,
                uri: Some(text[uri_start..uri_start + end].to_string()),
            });
        }
    }
    None
}

/// Append `word` to `rows`, breaking long words as needed.
fn wrap_word(rows: &mut Vec<String>, word: &str, columns: usize) {
    let chars: Vec<char> = word.chars().collect();
    let mut is_inside_escape = false;
    let mut is_inside_link_escape = false;
    let mut visible = rows.last().map(|r| string_width(r)).unwrap_or(0);
    let mut idx = 0usize;

    while idx < chars.len() {
        let character = chars[idx];
        let character_length = char_width(character);
        if visible + character_length <= columns {
            rows.last_mut().unwrap().push(character);
        } else {
            rows.push(character.to_string());
            visible = 0;
        }

        if character == ESC || character == CSI {
            is_inside_escape = true;
            // Check whether an OSC-8 hyperlink starts just after the escape.
            let rest: String = chars[idx + 1..].iter().collect();
            is_inside_link_escape = rest.starts_with(ANSI_ESCAPE_LINK);
        }
        if is_inside_escape {
            if is_inside_link_escape {
                if character == ANSI_ESCAPE_BELL {
                    is_inside_escape = false;
                    is_inside_link_escape = false;
                }
            } else if character == ANSI_SGR_TERMINATOR {
                is_inside_escape = false;
            }
        } else {
            visible += character_length;
            let next_done = idx + 1 >= chars.len();
            if visible == columns && !next_done {
                rows.push(String::new());
                visible = 0;
            }
        }
        idx += 1;
    }

    // If the last row is empty and there is more than one row, merge it back.
    let last_empty = rows.last().map(|r| r.is_empty()).unwrap_or(false);
    if visible == 0 && last_empty && rows.len() > 1 {
        let last = rows.pop().unwrap();
        rows.last_mut().unwrap().push_str(&last);
    }
}

/// Trim trailing whitespace runs.
fn string_visible_trim_spaces_right(string: &str) -> String {
    let words: Vec<&str> = string.split(' ').collect();
    let mut last = words.len();
    while last > 0 {
        if string_width(words[last - 1]) > 0 {
            break;
        }
        last -= 1;
    }
    if last == words.len() {
        return string.to_string();
    }
    let mut out = words[..last].join(" ");
    out.push_str(&words[last..].join(""));
    out
}

fn exec_line(line: &str, columns: usize, options: WrapOptions) -> String {
    let trim = options.trim;
    if trim && line.trim().is_empty() {
        return String::new();
    }

    let mut return_value = String::new();
    let mut escape_code: Option<f64> = None;
    let mut escape_url: Option<String> = None;

    let words: Vec<&str> = line.split(' ').collect();
    let mut rows: Vec<String> = vec![String::new()];
    let mut row_length = 0usize;

    for (index, word) in words.iter().enumerate() {
        let word = *word;
        if trim {
            let row = rows.last().cloned().unwrap_or_default();
            let trimmed = row.trim_start().to_string();
            if row.len() != trimmed.len() {
                *rows.last_mut().unwrap() = trimmed.clone();
                row_length = string_width(&trimmed);
            }
        }

        if index != 0 {
            if row_length >= columns && (!options.word_wrap || !trim) {
                rows.push(String::new());
                row_length = 0;
            }
            if row_length > 0 || !trim {
                rows.last_mut().unwrap().push(' ');
                row_length += 1;
            }
        }

        let word_length = string_width(word);
        if options.hard && word_length > columns {
            // f64 math is used so the calculation may go negative or produce
            // ±Infinity/NaN (`columns` may be 0) rather than panicking.
            let remaining_columns = columns as f64 - row_length as f64;
            let breaks_starting_this_line =
                1.0 + ((word_length as f64 - remaining_columns - 1.0) / columns as f64).floor();
            let breaks_starting_next_line = ((word_length as f64 - 1.0) / columns as f64).floor();
            if breaks_starting_next_line < breaks_starting_this_line {
                rows.push(String::new());
            }
            wrap_word(&mut rows, word, columns);
            row_length = rows.last().map(|r| string_width(r)).unwrap_or(0);
            continue;
        }
        if row_length + word_length > columns && row_length > 0 && word_length > 0 {
            if !options.word_wrap && row_length < columns {
                wrap_word(&mut rows, word, columns);
                row_length = rows.last().map(|r| string_width(r)).unwrap_or(0);
                continue;
            }
            rows.push(String::new());
            row_length = 0;
        }
        if row_length + word_length > columns && !options.word_wrap {
            wrap_word(&mut rows, word, columns);
            row_length = rows.last().map(|r| string_width(r)).unwrap_or(0);
            continue;
        }
        rows.last_mut().unwrap().push_str(word);
        row_length += word_length;
    }

    let rows: Vec<String> = if trim {
        rows.iter()
            .map(|row| string_visible_trim_spaces_right(row))
            .collect()
    } else {
        rows
    };
    let pre_string = rows.join("\n");

    // Second pass: re-open SGR codes / hyperlinks after embedded newlines,
    // scanning for ANSI escape groups to re-open.
    let chars: Vec<(usize, char)> = pre_string.char_indices().collect();
    for (pos, &(byte_idx, character)) in chars.iter().enumerate() {
        return_value.push(character);
        if character == ESC || character == CSI {
            if let Some(group) = parse_ansi_group(&pre_string, byte_idx + character.len_utf8()) {
                if let Some(code) = group.code {
                    escape_code = if code == END_CODE { None } else { Some(code) };
                } else if let Some(uri) = group.uri {
                    escape_url = if uri.is_empty() { None } else { Some(uri) };
                }
            }
        }
        let next_is_lf = chars.get(pos + 1).map(|&(_, c)| c == '\n').unwrap_or(false);
        if next_is_lf {
            if escape_url.is_some() {
                return_value.push_str(&wrap_ansi_hyperlink(""));
            }
            if let Some(code) = escape_code {
                if let Some(closing) = get_closing_code(code) {
                    return_value.push_str(&wrap_ansi_code(closing));
                }
            }
        } else if character == '\n' {
            if let Some(code) = escape_code {
                if get_closing_code(code).is_some() {
                    return_value.push_str(&wrap_ansi_code(code));
                }
            }
            if let Some(url) = &escape_url {
                return_value.push_str(&wrap_ansi_hyperlink(url));
            }
        }
    }

    return_value
}

/// Wrap `string` to `columns` display columns, ANSI-aware.
///
/// Note: callers needing NFC normalization should normalize before
/// calling.
pub fn wrap_ansi(string: &str, columns: usize, options: WrapOptions) -> String {
    string
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| exec_line(line, columns, options))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Convenience wrapper for the prompts' hard-wrapping usage.
pub fn wrap_hard(text: &str, columns: usize) -> String {
    wrap_ansi(
        text,
        columns,
        WrapOptions {
            hard: true,
            trim: false,
            ..WrapOptions::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_wraps_long_words() {
        assert_eq!(wrap_hard("abcdefgh", 4), "abcd\nefgh");
        assert_eq!(wrap_hard("abcdefghijklmnop", 7), "abcdefg\nhijklmn\nop");
    }

    /// Strip CSI (`ESC [ ... m`) and OSC-8 hyperlink sequences.
    fn strip_ansi(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\u{1b}' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if c.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
                Some(']') => {
                    for c in chars.by_ref() {
                        if c == '\u{7}' {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn preserves_ansi_across_wrap() {
        let input = "\u{1b}[31mhello world foo bar\u{1b}[39m";
        let out = wrap_hard(input, 10);
        assert!(out.contains('\n'));
        // All visible characters survive in order; ANSI codes don't count
        // as width.
        assert_eq!(strip_ansi(&out).replace('\n', ""), strip_ansi(input));
    }
}
