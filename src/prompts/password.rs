// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

use std::sync::Arc;

use crate::ansi::{inverse, inverse_hidden};
use crate::key::KeyInput;
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared, TermaskState};
use crate::signal::AbortSignal;
use crate::validation::SharedValidate;

use super::{default_input, default_output};

/// Options for [`PasswordPrompt`].
pub struct PasswordOptions {
    pub render: RenderFn<String, PasswordState>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<String>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
    /// Character used to mask input (default `'•'`).
    pub mask: Option<String>,
}

/// Per-prompt state for the password prompt.
pub struct PasswordState {
    mask: String,
}

pub type PasswordPrompt = Prompt<String, PasswordState>;

impl Prompt<String, PasswordState> {
    pub fn new(opts: PasswordOptions) -> Self {
        let mut shared = Shared::base(
            true,
            Some(opts.input.unwrap_or_else(default_input)),
            opts.output.unwrap_or_else(default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = opts.initial_user_input;
        shared.validate = opts.validate;
        shared.signal = opts.signal;

        Prompt::from_inner(Inner {
            shared,
            extra: PasswordState {
                mask: opts.mask.unwrap_or_else(|| "•".to_string()),
            },
            render: Some(opts.render),
        })
    }

    /// Empties the user input.
    pub fn clear(&self) {
        self.clear_user_input();
    }
}

impl PasswordState {
    /// Every input character replaced by the mask.
    pub fn masked(&self, shared: &Shared<String>) -> String {
        shared
            .user_input
            .chars()
            .map(|_| self.mask.as_str())
            .collect()
    }
}

impl PromptState<String> for PasswordState {
    fn on_user_input(&mut self, shared: &mut Shared<String>, input: &str) {
        shared.set_value(Some(input.to_string()));
    }

    fn on_finalize(&mut self, shared: &mut Shared<String>) {
        if shared.value.is_none() {
            shared.value = Some(String::new());
        }
    }

    fn user_input_with_cursor(&self, shared: &Shared<String>) -> String {
        if shared.state == TermaskState::Submit || shared.state == TermaskState::Cancel {
            return self.masked(shared);
        }
        let masked = self.masked(shared);
        let chars: Vec<char> = masked.chars().collect();
        if shared.cursor >= chars.len() {
            return format!("{masked}{}", inverse_hidden("_"));
        }
        let pre: String = chars[..shared.cursor].iter().collect();
        let cursor_char = chars[shared.cursor].to_string();
        let rest: String = chars[shared.cursor + 1..].iter().collect();
        format!("{pre}{}{rest}", inverse(&cursor_char))
    }
}
