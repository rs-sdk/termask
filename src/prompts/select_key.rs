// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

use std::sync::Arc;

use crate::key::KeyInput;
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared};
use crate::signal::AbortSignal;
use crate::validation::SharedValidate;

use super::select::OptionLike;
use super::{default_input, default_output};

/// Options for [`SelectKeyPrompt`].
pub struct SelectKeyOptions<V, O> {
    pub render: RenderFn<V, SelectKeyState<V, O>>,
    pub options: Vec<O>,
    /// Matched against the first character of each option's value.
    pub initial_value: Option<V>,
    /// Case-sensitive first-letter matching.
    pub case_sensitive: Option<bool>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<V>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// Per-prompt state for the select-key prompt.
pub struct SelectKeyState<V, O> {
    pub options: Vec<O>,
    /// Highlighted option index (informational only — selection is by key).
    pub cursor: usize,
    /// First letter of each option's value, lowercased unless
    /// `case_sensitive`.
    pub keys: Vec<Option<String>>,
    pub case_sensitive: bool,
    _marker: std::marker::PhantomData<fn() -> V>,
}

/// `V` is the option value type.
pub type SelectKeyPrompt<V, O> = Prompt<V, SelectKeyState<V, O>>;

impl<V, O> Prompt<V, SelectKeyState<V, O>>
where
    V: Clone + AsRef<str>,
    O: OptionLike<V>,
{
    pub fn new(opts: SelectKeyOptions<V, O>) -> Self {
        let mut shared = Shared::base(
            false,
            Some(opts.input.unwrap_or_else(default_input)),
            opts.output.unwrap_or_else(default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = opts.initial_user_input;
        shared.validate = opts.validate;
        shared.signal = opts.signal;

        let options = opts.options;
        let case_sensitive = opts.case_sensitive == Some(true);
        let keys: Vec<Option<String>> = options
            .iter()
            .map(|o| {
                let first = o.value().as_ref().chars().next()?;
                Some(if case_sensitive {
                    first.to_string()
                } else {
                    first.to_lowercase().to_string()
                })
            })
            .collect();
        let cursor = opts
            .initial_value
            .as_ref()
            .and_then(|iv| keys.iter().position(|k| k.as_deref() == Some(iv.as_ref())))
            .unwrap_or(0);
        let cursor = if options.get(cursor).map(|o| o.disabled()).unwrap_or(false) {
            0
        } else {
            cursor
        };

        Prompt::from_inner(Inner {
            shared,
            extra: SelectKeyState {
                options,
                cursor,
                keys,
                case_sensitive,
                _marker: std::marker::PhantomData,
            },
            render: Some(opts.render),
        })
    }
}

impl<V, O> PromptState<V> for SelectKeyState<V, O>
where
    V: Clone + AsRef<str>,
    O: OptionLike<V>,
{
    fn cursor(&self, _shared: &Shared<V>) -> usize {
        self.cursor
    }

    fn on_key(&mut self, shared: &mut Shared<V>, char: Option<&str>, _key: &crate::key::Key) {
        let Some(key) = char else { return };
        if key.is_empty() {
            return;
        }
        let cased_key = if self.case_sensitive {
            key.to_string()
        } else {
            key.to_lowercase()
        };
        if !self
            .keys
            .iter()
            .any(|k| k.as_deref() == Some(cased_key.as_str()))
        {
            return;
        }
        let found = self.options.iter().find(|o| {
            if o.disabled() {
                return false;
            }
            let initial = o.value().as_ref().chars().next();
            match initial {
                None => false,
                Some(c) => {
                    if self.case_sensitive {
                        c.to_string() == cased_key
                    } else {
                        c.to_lowercase().to_string() == cased_key
                    }
                }
            }
        });
        if let Some(option) = found {
            shared.value = Some(option.value().clone());
            shared.state = crate::prompt::TermaskState::Submit;
            shared.submit_early();
        }
    }
}
