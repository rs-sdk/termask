// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

use std::sync::Arc;

use crate::ansi::inverse;
use crate::key::KeyInput;
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared, TermaskState};
use crate::signal::AbortSignal;
use crate::validation::SharedValidate;

use super::{default_input, default_output};

/// Options for [`TextPrompt`].
pub struct TextOptions {
    pub render: RenderFn<String, TextState>,
    pub accessible: Option<bool>,
    /// Used as the initial user input when `initial_user_input` is `None`.
    pub initial_value: Option<String>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<String>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
    /// Consumed by the app's render function.
    pub placeholder: Option<String>,
    pub default_value: Option<String>,
}

/// Per-prompt state for the text prompt.
#[derive(Default)]
pub struct TextState {
    pub default_value: Option<String>,
}

pub type TextPrompt = Prompt<String, TextState>;

impl Prompt<String, TextState> {
    pub fn new(opts: TextOptions) -> Self {
        let mut shared = Shared::base(
            true,
            Some(opts.input.unwrap_or_else(default_input)),
            opts.output.unwrap_or_else(default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = opts.initial_user_input.or(opts.initial_value);
        shared.validate = opts.validate;
        shared.signal = opts.signal;

        let extra = TextState {
            default_value: opts.default_value,
        };
        Prompt::from_inner(Inner {
            shared,
            extra,
            render: Some(opts.render),
        })
    }
}

impl PromptState<String> for TextState {
    fn on_user_input(&mut self, shared: &mut Shared<String>, input: &str) {
        shared.set_value(Some(input.to_string()));
    }

    fn on_finalize(&mut self, shared: &mut Shared<String>) {
        if shared.value.as_deref().is_none_or(|v| v.is_empty()) {
            shared.value = self.default_value.clone();
        }
        if shared.value.is_none() {
            shared.value = Some(String::new());
        }
    }

    fn user_input_with_cursor(&self, shared: &Shared<String>) -> String {
        if shared.state == TermaskState::Submit {
            return shared.user_input.clone();
        }
        let user_input = &shared.user_input;
        let chars: Vec<char> = user_input.chars().collect();
        if shared.cursor >= chars.len() {
            return format!("{user_input}█");
        }
        let pre: String = chars[..shared.cursor].iter().collect();
        let cursor_char = chars[shared.cursor].to_string();
        let rest: String = chars[shared.cursor + 1..].iter().collect();
        format!("{pre}{}{rest}", inverse(&cursor_char))
    }
}
