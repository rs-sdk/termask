// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! ANSI escape sequences.
//!
//! ANSI escape sequences for cursor movement, erasing, scrolling, and
//! clearing, plus the small styling subset used by the prompts
//! (`inverse`, `hidden`).

pub const ESC: char = '\u{1b}';
const CSI: &str = "\u{1b}[";

/// Hide the cursor (`cursor.hide`).
pub const HIDE_CURSOR: &str = "\u{1b}[?25l";
/// Show the cursor (`cursor.show`).
pub const SHOW_CURSOR: &str = "\u{1b}[?25h";

pub mod cursor {
    use super::CSI;

    /// Move the cursor to an absolute position (`cursor.to`).
    pub fn to(x: usize, y: Option<usize>) -> String {
        match y {
            None => format!("{CSI}{}G", x + 1),
            Some(y) => format!("{CSI}{};{}H", y + 1, x + 1),
        }
    }

    /// Move the cursor relative to its current position (`cursor.move`).
    ///
    /// `x`/`y` may be negative.
    pub fn move_rel(x: isize, y: isize) -> String {
        let mut ret = String::new();
        if x < 0 {
            ret.push_str(&format!("{CSI}{}D", -x));
        } else if x > 0 {
            ret.push_str(&format!("{CSI}{x}C"));
        }
        if y < 0 {
            ret.push_str(&format!("{CSI}{}A", -y));
        } else if y > 0 {
            ret.push_str(&format!("{CSI}{y}B"));
        }
        ret
    }

    pub fn up(count: usize) -> String {
        format!("{CSI}{count}A")
    }
    pub fn down(count: usize) -> String {
        format!("{CSI}{count}B")
    }
    pub fn forward(count: usize) -> String {
        format!("{CSI}{count}C")
    }
    pub fn backward(count: usize) -> String {
        format!("{CSI}{count}D")
    }
    pub fn next_line(count: usize) -> String {
        format!("{CSI}E").repeat(count)
    }
    pub fn prev_line(count: usize) -> String {
        format!("{CSI}F").repeat(count)
    }
    /// Move cursor to beginning of line (`cursor.left`).
    pub fn left() -> &'static str {
        "\u{1b}[G"
    }
}

pub mod erase {
    use super::{cursor, CSI};

    /// Erase the whole screen (`erase.screen`).
    pub const SCREEN: &str = "\u{1b}[2J";
    /// Erase from cursor to beginning of screen, `count` times (`erase.up`).
    pub fn up(count: usize) -> String {
        format!("{CSI}1J").repeat(count)
    }
    /// Erase from cursor to end of screen, `count` times (`erase.down`).
    pub fn down(count: usize) -> String {
        format!("{CSI}J").repeat(count)
    }
    /// Erase the whole current line (`erase.line`).
    pub const LINE: &str = "\u{1b}[2K";
    /// Erase from cursor to end of line (`erase.lineEnd`).
    pub const LINE_END: &str = "\u{1b}[K";
    /// Erase from cursor to start of line (`erase.lineStart`).
    pub const LINE_START: &str = "\u{1b}[1K";

    /// Erase `count` lines (`erase.lines`).
    pub fn lines(count: usize) -> String {
        let mut clear = String::new();
        for i in 0..count {
            clear.push_str(LINE);
            if i < count - 1 {
                clear.push_str(&cursor::up(1));
            }
        }
        if count > 0 {
            clear.push_str(cursor::left());
        }
        clear
    }
}

/// Style text with SGR codes, mirroring Node's `util.styleText`.
///
/// `codes` are SGR parameters (e.g. `7` for inverse, `8` for hidden).
/// Opening codes are emitted in order; closing codes (the reset for each
/// SGR, per Node's `RESET_CODES`) are emitted in reverse order, matching
/// `util.styleText`.
pub fn style_text(codes: &[u8], text: &str) -> String {
    if codes.is_empty() {
        return text.to_string();
    }
    let opens: Vec<String> = codes.iter().map(|c| format!("{CSI}{c}m")).collect();
    let mut out = String::new();
    for open in &opens {
        out.push_str(open);
    }
    // Node >=22 `styleText` rewrites lone inner SGR resets: an inner
    // `\x1b[39m` (etc.) is *replaced* by the outer open codes for the
    // attribute it clears. Multi-param sequences, non-SGR escapes, and
    // `\x1b[0m` pass through untouched.
    let mut rest = text;
    while let Some(pos) = rest.find(ESC) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let bytes = after.as_bytes();
        // Scan a CSI sequence: ESC '[' params final-byte.
        let mut j = 2;
        let mut params = String::new();
        let mut final_ch = '\0';
        while j < bytes.len() {
            let b = bytes[j];
            if b.is_ascii_digit() || b == b';' || b == b'?' || b == b' ' {
                params.push(b as char);
                j += 1;
            } else {
                final_ch = b as char;
                break;
            }
        }
        let seq_end = if j < bytes.len() { j + 1 } else { bytes.len() };
        // Lone-param SGR reset that clears a tracked attribute?
        let reopen = if final_ch == 'm' && bytes.len() > 2 && !params.contains(';') {
            params
                .trim()
                .parse::<u8>()
                .ok()
                .and_then(close_group)
                .map(|g| {
                    codes
                        .iter()
                        .enumerate()
                        .filter(|(_, &c)| open_group(c) == Some(g))
                        .map(|(idx, _)| opens[idx].as_str())
                        .collect::<String>()
                })
                .filter(|r| !r.is_empty())
        } else {
            None
        };
        match reopen {
            // The whole `ESC[..m` sequence is replaced by the reopen codes.
            Some(reopen) => out.push_str(&reopen),
            None => out.push_str(&after[..seq_end]),
        }
        rest = &after[seq_end..];
    }
    out.push_str(rest);
    for &code in codes.iter().rev() {
        if let Some(reset) = reset_code(code) {
            out.push_str(&format!("{CSI}{reset}m"));
        }
    }
    out
}

/// Attribute group an opening SGR code belongs to (`None` = not tracked).
fn open_group(code: u8) -> Option<u8> {
    Some(match code {
        30..=37 | 38 | 90..=97 => 0,   // foreground
        40..=47 | 48 | 100..=107 => 1, // background
        1 | 2 => 2,                    // bold / dim
        3 => 3,                        // italic
        4 => 4,                        // underline
        5 | 6 => 5,                    // blink
        7 => 6,                        // inverse
        8 => 7,                        // hidden
        9 => 8,                        // strikethrough
        _ => return None,
    })
}

/// Attribute group an SGR *reset* code clears (`None` = not a tracked
/// reset — notably `0`, the full reset, which Node does not re-open for).
fn close_group(code: u8) -> Option<u8> {
    Some(match code {
        39 => 0,
        49 => 1,
        22 => 2,
        23 => 3,
        24 => 4,
        25 | 26 => 5,
        27 => 6,
        28 => 7,
        29 => 8,
        _ => return None,
    })
}

/// Inverse video (`styleText('inverse', text)`).
pub fn inverse(text: &str) -> String {
    style_text(&[7], text)
}

/// Inverse + hidden (`styleText(['inverse', 'hidden'], text)`).
pub fn inverse_hidden(text: &str) -> String {
    style_text(&[7, 8], text)
}

/// The SGR reset code Node's `styleText` emits for a given format code.
fn reset_code(code: u8) -> Option<u8> {
    Some(match code {
        1 | 2 => 22,
        3 => 23,
        4 => 24,
        7 => 27,
        8 => 28,
        9 => 29,
        30..=37 | 90..=97 => 39,
        40..=47 | 100..=107 => 49,
        0 => 0,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_move_cases() {
        assert_eq!(cursor::move_rel(-999, -2), "\u{1b}[999D\u{1b}[2A");
        assert_eq!(cursor::move_rel(0, 0), "");
        assert_eq!(erase::lines(2), "\u{1b}[2K\u{1b}[1A\u{1b}[2K\u{1b}[G");
        assert_eq!(HIDE_CURSOR, "\u{1b}[?25l");
        assert_eq!(SHOW_CURSOR, "\u{1b}[?25h");
    }

    #[test]
    fn style_text_codes() {
        assert_eq!(inverse("o"), "\u{1b}[7mo\u{1b}[27m");
        assert_eq!(
            inverse_hidden("_"),
            "\u{1b}[7m\u{1b}[8m_\u{1b}[28m\u{1b}[27m"
        );
    }
}
