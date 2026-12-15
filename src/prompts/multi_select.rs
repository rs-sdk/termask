// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

use std::sync::Arc;

use crate::key::{Key, KeyInput};
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared};
use crate::settings::Action;
use crate::signal::AbortSignal;
use crate::utils::find_cursor;
use crate::validation::SharedValidate;

use super::select::OptionLike;
use super::{default_input, default_output};

/// Options for [`MultiSelectPrompt`].
pub struct MultiSelectOptions<V, O> {
    pub render: RenderFn<Vec<V>, MultiSelectState<V, O>>,
    pub options: Vec<O>,
    pub initial_values: Option<Vec<V>>,
    /// Retained for API compatibility.
    pub required: Option<bool>,
    /// Initial cursor target.
    pub cursor_at: Option<V>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<Vec<V>>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// Per-prompt state for the multi-select prompt.
pub struct MultiSelectState<V, O> {
    pub options: Vec<O>,
    /// Highlighted option index.
    pub cursor: usize,
    _marker: std::marker::PhantomData<fn() -> V>,
}

pub type MultiSelectPrompt<V, O> = Prompt<Vec<V>, MultiSelectState<V, O>>;

impl<V, O> MultiSelectState<V, O>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    fn enabled_values(&self) -> Vec<V> {
        self.options
            .iter()
            .filter(|o| !o.disabled())
            .map(|o| o.value().clone())
            .collect()
    }

    /// Select or deselect all enabled options.
    pub fn toggle_all(&mut self, shared: &mut Shared<Vec<V>>) {
        let enabled = self.enabled_values();
        let value = shared.value.clone().unwrap_or_default();
        let others: Vec<V> = value
            .iter()
            .filter(|v| !enabled.contains(v))
            .cloned()
            .collect();
        let all_selected = enabled.iter().all(|v| value.contains(v));
        shared.value = Some(if all_selected {
            others
        } else {
            others.into_iter().chain(enabled).collect()
        });
    }

    /// Invert the current selection.
    pub fn toggle_invert(&mut self, shared: &mut Shared<Vec<V>>) {
        let Some(value) = shared.value.clone() else {
            return;
        };
        let enabled = self.enabled_values();
        let others: Vec<V> = value
            .iter()
            .filter(|v| !enabled.contains(v))
            .cloned()
            .collect();
        let not_selected: Vec<V> = enabled
            .iter()
            .filter(|v| !value.contains(v))
            .cloned()
            .collect();
        shared.value = Some(others.into_iter().chain(not_selected).collect());
    }

    /// Toggle the option at the cursor.
    pub fn toggle_value(&mut self, shared: &mut Shared<Vec<V>>) {
        let Some(option_value) = self.options.get(self.cursor).map(|o| o.value().clone()) else {
            // `Vec<V>` cannot represent an absent value (empty options edge),
            // so this is a documented no-op.
            return;
        };
        let mut value = shared.value.clone().unwrap_or_default();
        if value.contains(&option_value) {
            value.retain(|v| v != &option_value);
        } else {
            value.push(option_value);
        }
        shared.value = Some(value);
    }
}

impl<V, O> Prompt<Vec<V>, MultiSelectState<V, O>>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    pub fn new(opts: MultiSelectOptions<V, O>) -> Self {
        let mut shared = Shared::base(
            false,
            Some(opts.input.unwrap_or_else(default_input)),
            opts.output.unwrap_or_else(default_output),
        );
        shared.accessible_override = opts.accessible;
        shared.initial_user_input = opts.initial_user_input;
        shared.validate = opts.validate;
        shared.signal = opts.signal;
        shared.value = Some(opts.initial_values.unwrap_or_default());

        let options = opts.options;
        let cursor0 = opts
            .cursor_at
            .as_ref()
            .and_then(|cv| options.iter().position(|o| o.value() == cv))
            .map(|i| i as isize)
            .unwrap_or(0)
            .max(0) as usize;
        let cursor = if options.get(cursor0).map(|o| o.disabled()).unwrap_or(false) {
            find_cursor(cursor0 as isize, 1, &options)
        } else {
            cursor0
        };

        Prompt::from_inner(Inner {
            shared,
            extra: MultiSelectState {
                options,
                cursor,
                _marker: std::marker::PhantomData,
            },
            render: Some(opts.render),
        })
    }
}

impl<V, O> PromptState<Vec<V>> for MultiSelectState<V, O>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    fn cursor(&self, _shared: &Shared<Vec<V>>) -> usize {
        self.cursor
    }

    fn on_key(&mut self, shared: &mut Shared<Vec<V>>, char: Option<&str>, key: &Key) {
        match key.name.as_deref() {
            Some("a") => self.toggle_all(shared),
            Some("i") => self.toggle_invert(shared),
            // Some IMEs commit an ideographic space (U+3000) with no key
            // name; treat it as space.
            None if char == Some("　") => self.toggle_value(shared),
            _ => {}
        }
    }

    fn on_cursor(&mut self, shared: &mut Shared<Vec<V>>, action: Action) {
        match action {
            Action::Left | Action::Up => {
                self.cursor = find_cursor(self.cursor as isize, -1, &self.options)
            }
            Action::Down | Action::Right => {
                self.cursor = find_cursor(self.cursor as isize, 1, &self.options)
            }
            Action::Space => self.toggle_value(shared),
            _ => {}
        }
    }
}
