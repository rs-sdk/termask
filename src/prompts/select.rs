use std::sync::Arc;

use crate::key::KeyInput;
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared};
use crate::settings::Action;
use crate::signal::AbortSignal;
use crate::utils::{find_cursor, HasDisabled};
use crate::validation::SharedValidate;

use super::{default_input, default_output};

/// Option shape required by [`SelectPrompt`],
/// [`MultiSelectPrompt`](crate::prompts::multi_select::MultiSelectPrompt), etc.
///
/// Options provide a `value` and an optional `disabled` flag, plus whatever
/// fields the app's `render` reads (`label`, `hint`, ...). Implement this
/// trait (and [`HasDisabled`]) for custom option types; [`SelectOption`]
/// covers the common case.
pub trait OptionLike<V>: Clone + HasDisabled {
    /// The submitted value (`option.value`).
    fn value(&self) -> &V;
    /// Optional display label (`option.label`).
    fn label(&self) -> Option<&str> {
        None
    }
    /// Optional hint text (`option.hint`).
    fn hint(&self) -> Option<&str> {
        None
    }
}

/// A ready-made option type for select-style prompts.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectOption<V> {
    pub value: V,
    pub label: Option<String>,
    pub hint: Option<String>,
    pub disabled: bool,
}

impl<V> SelectOption<V> {
    pub fn new(value: V) -> Self {
        SelectOption {
            value,
            label: None,
            hint: None,
            disabled: false,
        }
    }
}

impl<V: Clone> OptionLike<V> for SelectOption<V> {
    fn value(&self) -> &V {
        &self.value
    }
    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
    fn hint(&self) -> Option<&str> {
        self.hint.as_deref()
    }
}

impl<V> HasDisabled for SelectOption<V> {
    fn disabled(&self) -> bool {
        self.disabled
    }
}

/// Options for [`SelectPrompt`].
pub struct SelectOptions<V, O> {
    pub render: RenderFn<V, SelectState<V, O>>,
    pub options: Vec<O>,
    pub initial_value: Option<V>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<V>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// Per-prompt state for the select prompt.
pub struct SelectState<V, O> {
    pub options: Vec<O>,
    /// Highlighted option index.
    pub cursor: usize,
    _marker: std::marker::PhantomData<fn() -> V>,
}

pub type SelectPrompt<V, O> = Prompt<V, SelectState<V, O>>;

impl<V, O> Prompt<V, SelectState<V, O>>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    pub fn new(opts: SelectOptions<V, O>) -> Self {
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
        let cursor0 = opts
            .initial_value
            .as_ref()
            .and_then(|iv| options.iter().position(|o| o.value() == iv))
            .unwrap_or(0);
        let cursor = if options.get(cursor0).map(|o| o.disabled()).unwrap_or(false) {
            find_cursor(cursor0 as isize, 1, &options)
        } else {
            cursor0
        };
        shared.value = options.get(cursor).map(|o| o.value().clone());

        Prompt::from_inner(Inner {
            shared,
            extra: SelectState {
                options,
                cursor,
                _marker: std::marker::PhantomData,
            },
            render: Some(opts.render),
        })
    }
}

impl<V, O> PromptState<V> for SelectState<V, O>
where
    V: Clone,
    O: OptionLike<V>,
{
    fn cursor(&self, _shared: &Shared<V>) -> usize {
        self.cursor
    }

    fn on_cursor(&mut self, shared: &mut Shared<V>, action: Action) {
        match action {
            Action::Left | Action::Up => {
                self.cursor = find_cursor(self.cursor as isize, -1, &self.options)
            }
            Action::Down | Action::Right => {
                self.cursor = find_cursor(self.cursor as isize, 1, &self.options)
            }
            _ => {}
        }
        // Direct assignment; no 'value' event is emitted.
        shared.value = self.options.get(self.cursor).map(|o| o.value().clone());
    }
}
