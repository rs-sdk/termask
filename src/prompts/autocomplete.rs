// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Value type is [`AutoValue`]: `One(v)` for single-select, `Many(vec)` for
//! `multiple: true`.

use std::sync::Arc;

use crate::key::{Key, KeyInput};
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared};
use crate::signal::AbortSignal;
use crate::utils::find_cursor;
use crate::validation::SharedValidate;

use super::select::OptionLike;
use super::{default_input, default_output};

/// Submitted value of an autocomplete prompt.
#[derive(Debug, Clone, PartialEq)]
pub enum AutoValue<V> {
    /// Single-select result.
    One(V),
    /// `multiple: true` result.
    Many(Vec<V>),
}

/// Dynamic option getter receiving the current user input.
pub type DynamicOptions<O> = Arc<dyn Fn(&str) -> Vec<O> + Send + Sync>;

/// Option source: a static list or a function evaluated on each access.
///
/// The dynamic getter receives the current user input as its argument.
#[derive(Clone)]
pub enum OptionSource<O> {
    Static(Vec<O>),
    Dynamic(DynamicOptions<O>),
}

impl<O: Clone> OptionSource<O> {
    /// Current options when the user input is empty.
    pub fn get(&self) -> Vec<O> {
        self.get_with_input("")
    }

    /// Current options given the prompt's current user input.
    pub fn get_with_input(&self, input: &str) -> Vec<O> {
        match self {
            OptionSource::Static(v) => v.clone(),
            OptionSource::Dynamic(f) => f(input),
        }
    }
}

/// Normalize selected values into a submitted value based on the mode.
fn normalised_value<V: Clone>(multiple: bool, values: &[V]) -> Option<AutoValue<V>> {
    if multiple {
        Some(AutoValue::Many(values.to_vec()))
    } else {
        values.first().cloned().map(AutoValue::One)
    }
}

/// Find the index of the selected value among the items.
fn cursor_for_value<V: PartialEq, O: OptionLike<V>>(selected: Option<&V>, items: &[O]) -> usize {
    let Some(selected) = selected else {
        return 0;
    };
    if items.is_empty() {
        return 0;
    }
    items
        .iter()
        .position(|item| item.value() == selected)
        .unwrap_or(0)
}

/// Default filter: case-insensitive label/value substring match.
fn default_filter<V, O>(input: &str, option: &O) -> bool
where
    V: ToString,
    O: OptionLike<V>,
{
    let label = option
        .label()
        .map(|s| s.to_string())
        .unwrap_or_else(|| option.value().to_string());
    label.to_lowercase().contains(&input.to_lowercase())
}

/// How `initial_value` was provided (a single value or an array).
pub enum AutoInitial<V> {
    /// A single value.
    Single(V),
    /// An array of values.
    Many(Vec<V>),
}

/// Options for [`AutocompletePrompt`].
pub struct AutocompleteOptions<V, O> {
    pub render: AutocompleteRender<V, O>,
    pub options: OptionSource<O>,
    /// When `options` is dynamic, this is used as-is (no default filter);
    /// otherwise it defaults to [`default_filter`].
    pub filter: Option<AutocompleteFilter<O>>,
    /// Multi-select mode.
    pub multiple: Option<bool>,
    /// Tab on empty input fills the placeholder.
    pub placeholder: Option<String>,
    /// Tab completes with the focused value.
    pub complete_on_tab: Option<bool>,
    pub initial_value: Option<AutoInitial<V>>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<AutoValue<V>>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// Per-prompt state for the autocomplete prompt.
pub struct AutocompleteState<V, O> {
    pub filtered_options: Vec<O>,
    pub multiple: bool,
    pub is_navigating: bool,
    pub selected_values: Vec<V>,
    pub focused_value: Option<V>,
    /// Highlighted option index.
    pub option_cursor: usize,
    pub last_user_input: String,
    pub filter_fn: Option<AutocompleteFilter<O>>,
    pub options_source: OptionSource<O>,
    pub placeholder: Option<String>,
    pub complete_on_tab: bool,
    _marker: std::marker::PhantomData<fn() -> V>,
}

/// Render callback type for [`AutocompletePrompt`].
pub type AutocompleteRender<V, O> = RenderFn<AutoValue<V>, AutocompleteState<V, O>>;

/// Option filter function type.
pub type AutocompleteFilter<O> = Arc<dyn Fn(&str, &O) -> bool + Send + Sync>;

/// Prompt type for autocomplete input.
pub type AutocompletePrompt<V, O> = Prompt<AutoValue<V>, AutocompleteState<V, O>>;

impl<V, O> AutocompleteState<V, O>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    /// Toggle a value in the selected set.
    pub fn toggle_selected_inner(&mut self, value: V) {
        if self.filtered_options.is_empty() {
            return;
        }
        if self.multiple {
            if self.selected_values.contains(&value) {
                self.selected_values.retain(|v| v != &value);
            } else {
                self.selected_values.push(value);
            }
        } else {
            self.selected_values = vec![value];
        }
    }

    /// Clear all selected values.
    pub fn deselect_all_inner(&mut self) {
        self.selected_values.clear();
    }
}

impl<V, O> Prompt<AutoValue<V>, AutocompleteState<V, O>>
where
    V: Clone + PartialEq + ToString + 'static,
    O: OptionLike<V> + 'static,
{
    pub fn new(opts: AutocompleteOptions<V, O>) -> Self {
        let options_source = opts.options;
        // The options getter reads the current user input; at construction
        // time that is the initial user input.
        let options =
            options_source.get_with_input(opts.initial_user_input.as_deref().unwrap_or(""));
        let multiple = opts.multiple == Some(true);
        // Dynamic options → opts.filter (possibly none); static →
        // opts.filter ?? default_filter.
        let filter_fn = match &options_source {
            OptionSource::Dynamic(_) => opts.filter,
            OptionSource::Static(_) => opts
                .filter
                .or_else(|| Some(Arc::new(default_filter::<V, O>) as AutocompleteFilter<O>)),
        };

        // Initial values resolution: a single initial value is ignored
        // unless multiple is false, in which case the first option is used.
        let mut initial_values: Option<Vec<V>> = match &opts.initial_value {
            Some(AutoInitial::Many(v)) if multiple => Some(v.clone()),
            Some(AutoInitial::Many(v)) => Some(v.iter().take(1).cloned().collect()),
            Some(AutoInitial::Single(_)) | None => {
                if !multiple && !options.is_empty() {
                    Some(vec![options[0].value().clone()])
                } else {
                    None
                }
            }
        };

        let mut extra = AutocompleteState {
            filtered_options: options.clone(),
            multiple,
            is_navigating: false,
            selected_values: Vec::new(),
            focused_value: None,
            option_cursor: 0,
            last_user_input: String::new(),
            filter_fn,
            options_source,
            placeholder: opts.placeholder,
            complete_on_tab: opts.complete_on_tab == Some(true),
            _marker: std::marker::PhantomData,
        };

        if let Some(values) = initial_values.take() {
            for selected_value in values {
                if let Some(index) = options.iter().position(|o| o.value() == &selected_value) {
                    extra.toggle_selected_inner(selected_value);
                    extra.option_cursor = index;
                }
            }
        }
        extra.focused_value = options.get(extra.option_cursor).map(|o| o.value().clone());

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
            extra,
            render: Some(opts.render),
        })
    }

    /// Clear all selected values.
    pub fn deselect_all(&self) {
        self.with_extra_mut(|s| s.deselect_all_inner());
    }

    /// Toggle a value in the selected set.
    pub fn toggle_selected(&self, value: V) {
        self.with_extra_mut(|s| s.toggle_selected_inner(value));
    }

    /// Evaluate and return the current option source.
    pub fn options(&self) -> Vec<O> {
        self.with_extra(|s| s.options_source.get())
    }

    /// The currently filtered options.
    pub fn filtered_options(&self) -> Vec<O> {
        self.with_extra(|s| s.filtered_options.clone())
    }

    /// The currently selected values.
    pub fn selected_values(&self) -> Vec<V> {
        self.with_extra(|s| s.selected_values.clone())
    }
}

impl<V, O> PromptState<AutoValue<V>> for AutocompleteState<V, O>
where
    V: Clone + PartialEq + ToString + 'static,
    O: OptionLike<V> + 'static,
{
    /// The cursor is the *option* cursor.
    fn cursor(&self, _shared: &Shared<AutoValue<V>>) -> usize {
        self.option_cursor
    }

    fn is_action_key(&self, char: Option<&str>, key: &Key) -> bool {
        char == Some("\t")
            || (self.multiple
                && self.is_navigating
                && key.name.as_deref() == Some("space")
                && char.is_some())
    }

    fn on_key(&mut self, shared: &mut Shared<AutoValue<V>>, char: Option<&str>, key: &Key) {
        let _ = char;
        let name = key.name.as_deref();
        let is_up = name == Some("up");
        let is_down = name == Some("down");
        let is_return = name == Some("return");

        let options = self.options_source.get_with_input(&shared.user_input);
        let is_empty_or_only_tab = shared.user_input.is_empty() || shared.user_input == "\t";
        let placeholder_matches_option = self
            .placeholder
            .as_deref()
            .map(|p| {
                !p.is_empty()
                    && options.iter().any(|opt| {
                        !opt.disabled()
                            && self.filter_fn.as_ref().map(|f| f(p, opt)).unwrap_or(true)
                    })
            })
            .unwrap_or(false);

        // Tab with empty input + placeholder: fill input with placeholder.
        if name == Some("tab") && is_empty_or_only_tab && placeholder_matches_option {
            if shared.user_input == "\t" {
                shared.clear_user_input();
            }
            if let Some(placeholder) = self.placeholder.clone() {
                shared.set_user_input(&placeholder, true);
            }
            self.is_navigating = false;
            return;
        }

        // Tab completion: fill input with the focused option's value.
        if name == Some("tab")
            && self.complete_on_tab
            && !self.multiple
            && self.focused_value.is_some()
        {
            // Capture the focused value as a string before clearing resets it.
            let Some(focused) = &self.focused_value else {
                return;
            };
            let completion = focused.to_string();
            shared.clear_user_input();
            shared.set_user_input(&completion, true);
            self.is_navigating = false;
            return;
        }

        if is_up || is_down {
            self.option_cursor = find_cursor(
                self.option_cursor as isize,
                if is_up { -1 } else { 1 },
                &self.filtered_options,
            );
            self.focused_value = self
                .filtered_options
                .get(self.option_cursor)
                .map(|o| o.value().clone());
            if !self.multiple {
                self.selected_values = self.focused_value.iter().cloned().collect();
            }
            self.is_navigating = true;
        } else if is_return {
            shared.value = normalised_value(self.multiple, &self.selected_values);
        } else {
            if self.multiple {
                if self.focused_value.is_some()
                    && (name == Some("tab") || (self.is_navigating && name == Some("space")))
                {
                    let v = self.focused_value.clone().unwrap();
                    self.toggle_selected_inner(v);
                } else {
                    self.is_navigating = false;
                }
            } else {
                // Only checks whether a focused value is present; falsy V
                // values like 0/'' are therefore still accepted, which is a
                // limitation for non-string value types.
                if self.focused_value.is_some() {
                    self.selected_values = self.focused_value.iter().cloned().collect();
                }
                self.is_navigating = false;
            }
        }
    }

    fn on_user_input(&mut self, shared: &mut Shared<AutoValue<V>>, value: &str) {
        if value != self.last_user_input {
            self.last_user_input = value.to_string();
            let options = self.options_source.get_with_input(value);
            if !value.is_empty() {
                if let Some(filter) = &self.filter_fn {
                    self.filtered_options = options
                        .iter()
                        .filter(|opt| filter(value, opt))
                        .cloned()
                        .collect();
                } else {
                    self.filtered_options = options;
                }
            } else {
                self.filtered_options = options;
            }
            let value_cursor =
                cursor_for_value(self.focused_value.as_ref(), &self.filtered_options);
            self.option_cursor = find_cursor(value_cursor as isize, 0, &self.filtered_options);
            self.focused_value = match self.filtered_options.get(self.option_cursor) {
                Some(opt) if !opt.disabled() => Some(opt.value().clone()),
                _ => None,
            };
            if !self.multiple {
                if self.focused_value.is_some() {
                    let v = self.focused_value.clone().unwrap();
                    self.toggle_selected_inner(v);
                } else {
                    self.deselect_all_inner();
                }
            }
        }
        let _ = shared;
    }

    fn user_input_with_cursor(&self, shared: &Shared<AutoValue<V>>) -> String {
        use crate::ansi::{inverse, inverse_hidden};
        if shared.user_input.is_empty() {
            return inverse_hidden("_");
        }
        let chars: Vec<char> = shared.user_input.chars().collect();
        if shared.cursor >= chars.len() {
            return format!("{}█", shared.user_input);
        }
        let pre: String = chars[..shared.cursor].iter().collect();
        let cursor_char = chars[shared.cursor].to_string();
        let rest: String = chars[shared.cursor + 1..].iter().collect();
        format!("{pre}{}{rest}", inverse(&cursor_char))
    }
}
