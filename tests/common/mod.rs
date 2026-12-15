// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Shared test harness: scripted input (`PendingInput`, `ScriptedInput`)
//! and buffered output (`BufferOutput`) doubles, plus helpers that emit
//! keypress events like a terminal would.

#![allow(dead_code)]

use std::sync::Arc;

use termask::key::{Key, PendingInput, ScriptedInput};
use termask::output::BufferOutput;
use termask::prompt::{Prompt, PromptState};

/// A never-ending input plus a recording output — the default pairing
/// for tests that drive the prompt via `press_*`.
pub fn mocks() -> (Arc<PendingInput>, Arc<BufferOutput>) {
    (Arc::new(PendingInput::new()), Arc::new(BufferOutput::new()))
}

/// A scriptable input (events can be queued before `prompt()` runs) plus
/// a recording output — for tests that exercise the real async loop.
pub fn scripted() -> (Arc<ScriptedInput>, Arc<BufferOutput>) {
    (
        Arc::new(ScriptedInput::new()),
        Arc::new(BufferOutput::new()),
    )
}

pub fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    futures::executor::block_on(fut)
}

/// Drive one keypress like `input.emit('keypress', char, { name })`.
pub async fn press<T, S>(prompt: &Prompt<T, S>, char: Option<&str>, name: Option<&str>)
where
    T: Clone,
    S: PromptState<T>,
{
    prompt.press(char, name).await;
}

/// Drive a fully-specified [`Key`] (sequence/ctrl/shift variants).
pub async fn press_key<T, S>(prompt: &Prompt<T, S>, key: Key)
where
    T: Clone,
    S: PromptState<T>,
{
    prompt.press_key(key).await;
}

/// `input.emit('keypress', c, { name: c })` for a printable char.
pub async fn press_char<T, S>(prompt: &Prompt<T, S>, c: char)
where
    T: Clone,
    S: PromptState<T>,
{
    prompt.press_char(c).await;
}

/// A named key with no character payload (`{ name }` only).
pub fn named(name: &str) -> Key {
    Key::named(name)
}

/// `{ char, name }` pair, e.g. `('x', 'x')` or `('X', 'x')` with shift.
pub fn pair(char: &str, name: &str) -> Key {
    Key {
        char: Some(char.to_string()),
        name: Some(name.to_string()),
        ..Key::default()
    }
}

/// A digit/character key as emitted by terminals for date input:
/// `{ char, sequence }` with `name: undefined`.
pub fn seq(char: &str) -> Key {
    Key {
        char: Some(char.to_string()),
        sequence: Some(char.to_string()),
        ..Key::default()
    }
}

/// `{ char, name, sequence, ctrl: true }`.
pub fn ctrl(char: &str, name: &str) -> Key {
    Key::ctrl_char(char, name)
}

/// Astral/IME character with an explicit sequence and no name.
pub fn ime(char: &str, sequence: &str) -> Key {
    Key {
        char: Some(char.to_string()),
        sequence: Some(sequence.to_string()),
        ..Key::default()
    }
}

/// `{ char }` only — `name: undefined` (astral chars, IME commits).
pub fn seq_char(char: &str) -> Key {
    Key {
        char: Some(char.to_string()),
        ..Key::default()
    }
}

/// `{ char, name, shift: true }`.
pub fn shifted(char: &str, name: &str) -> Key {
    Key {
        char: Some(char.to_string()),
        name: Some(name.to_string()),
        shift: true,
        ..Key::default()
    }
}
