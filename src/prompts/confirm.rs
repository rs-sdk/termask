// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

use std::sync::Arc;

use crate::ansi::cursor;
use crate::key::KeyInput;
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared, TermaskState};
use crate::settings::Action;
use crate::signal::AbortSignal;
use crate::validation::SharedValidate;

use super::{default_input, default_output};

/// Options for [`ConfirmPrompt`].
pub struct ConfirmOptions {
    pub render: RenderFn<bool, ConfirmState>,
    pub accessible: Option<bool>,
    /// Label shown for the affirmative choice (required).
    pub active: String,
    /// Label shown for the negative choice (required).
    pub inactive: String,
    pub initial_value: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<bool>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// Per-prompt state for the confirm prompt.
pub struct ConfirmState {
    /// Label shown for the affirmative choice.
    pub active: String,
    /// Label shown for the negative choice.
    pub inactive: String,
}

pub type ConfirmPrompt = Prompt<bool, ConfirmState>;

impl Prompt<bool, ConfirmState> {
    pub fn new(opts: ConfirmOptions) -> Self {
        let mut shared = Shared::base(
            false,
            Some(opts.input.unwrap_or_else(default_input)),
            opts.output.unwrap_or_else(default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = opts.initial_user_input;
        shared.validate = opts.validate;
        shared.signal = opts.signal;
        shared.value = Some(opts.initial_value.unwrap_or(false));

        Prompt::from_inner(Inner {
            shared,
            extra: ConfirmState {
                active: opts.active,
                inactive: opts.inactive,
            },
            render: Some(opts.render),
        })
    }
}

impl PromptState<bool> for ConfirmState {
    fn cursor(&self, shared: &Shared<bool>) -> usize {
        if shared.value == Some(true) {
            0
        } else {
            1
        }
    }

    fn on_cursor(&mut self, shared: &mut Shared<bool>, _action: Action) {
        shared.value = Some(shared.value != Some(true));
    }

    fn on_user_input(&mut self, shared: &mut Shared<bool>, _input: &str) {
        let cursor = if shared.value == Some(true) { 0 } else { 1 };
        shared.value = Some(cursor == 0);
    }

    fn on_confirm(&mut self, shared: &mut Shared<bool>, confirm: bool) {
        shared.output.write(&cursor::move_rel(0, -1));
        shared.value = Some(confirm);
        shared.state = TermaskState::Submit;
        shared.request_close();
    }
}
