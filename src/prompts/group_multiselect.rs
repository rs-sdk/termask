// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

use std::sync::Arc;

use crate::key::{Key, KeyInput};
use crate::output::Output;
use crate::prompt::{Inner, Prompt, PromptState, RenderFn, Shared};
use crate::settings::Action;
use crate::signal::AbortSignal;
use crate::validation::SharedValidate;

use super::select::OptionLike;
use super::{default_input, default_output};

/// A flattened entry in the group multi-select list.
///
/// Groups are flattened into a header row per group followed by that group's
/// selectable items. [`FlatEntry::Header`] is the group header row;
/// [`FlatEntry::Item`] is a selectable option tagged with its group name.
#[derive(Debug, Clone)]
pub enum FlatEntry<O> {
    /// Group header row carrying the group name.
    Header { group: String },
    /// A selectable option tagged with its group name.
    Item { option: O, group: String },
}

impl<O> FlatEntry<O> {
    /// Whether this entry is a group header.
    pub fn is_header(&self) -> bool {
        matches!(self, FlatEntry::Header { .. })
    }
}

/// Options for [`GroupMultiSelectPrompt`].
pub struct GroupMultiSelectOptions<V, O> {
    pub render: RenderFn<Vec<V>, GroupMultiSelectState<V, O>>,
    /// Groups in display order (a map would lose ordering guarantees, so a
    /// Vec of pairs is used).
    pub groups: Vec<(String, Vec<O>)>,
    pub initial_values: Option<Vec<V>>,
    pub required: Option<bool>,
    pub cursor_at: Option<V>,
    /// Whether group headers are selectable (default true).
    pub selectable_groups: Option<bool>,
    pub accessible: Option<bool>,
    pub initial_user_input: Option<String>,
    pub validate: Option<SharedValidate<Vec<V>>>,
    pub input: Option<Arc<dyn KeyInput>>,
    pub output: Option<Arc<dyn Output>>,
    pub signal: Option<AbortSignal>,
}

/// Per-prompt state for the group multi-select prompt.
pub struct GroupMultiSelectState<V, O> {
    /// Flattened entries (headers + items).
    pub entries: Vec<FlatEntry<O>>,
    /// Highlighted entry index.
    pub cursor: usize,
    /// Whether group headers are selectable.
    pub selectable_groups: bool,
    _marker: std::marker::PhantomData<fn() -> V>,
}

pub type GroupMultiSelectPrompt<V, O> = Prompt<Vec<V>, GroupMultiSelectState<V, O>>;

impl<V, O> GroupMultiSelectState<V, O>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    /// Non-header entries belonging to the given group.
    pub fn group_items(&self, group: &str) -> Vec<&O> {
        self.entries
            .iter()
            .filter_map(|e| match e {
                FlatEntry::Item { option, group: g } if g == group => Some(option),
                _ => None,
            })
            .collect()
    }

    /// Whether all items in a group are selected.
    pub fn is_group_selected(&self, shared: &Shared<Vec<V>>, group: &str) -> bool {
        let Some(value) = &shared.value else {
            return false;
        };
        self.group_items(group)
            .iter()
            .all(|o| value.contains(o.value()))
    }

    /// Toggle the entry at the cursor.
    pub fn toggle_value(&mut self, shared: &mut Shared<Vec<V>>) {
        let Some(entry) = self.entries.get(self.cursor) else {
            return;
        };
        let mut value = shared.value.clone().unwrap_or_default();
        match entry {
            FlatEntry::Header { group } => {
                let group = group.clone();
                let grouped: Vec<V> = self
                    .group_items(&group)
                    .iter()
                    .map(|o| o.value().clone())
                    .collect();
                if self.is_group_selected(shared, &group) {
                    value.retain(|v| !grouped.contains(v));
                } else {
                    value.extend(grouped);
                }
                // Deduplicate while preserving order.
                let mut deduped: Vec<V> = Vec::with_capacity(value.len());
                for v in value {
                    if !deduped.contains(&v) {
                        deduped.push(v);
                    }
                }
                shared.value = Some(deduped);
            }
            FlatEntry::Item { option, .. } => {
                let option_value = option.value().clone();
                if value.contains(&option_value) {
                    value.retain(|v| v != &option_value);
                } else {
                    value.push(option_value);
                }
                shared.value = Some(value);
            }
        }
    }
}

impl<V, O> Prompt<Vec<V>, GroupMultiSelectState<V, O>>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    pub fn new(opts: GroupMultiSelectOptions<V, O>) -> Self {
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

        let selectable_groups = opts.selectable_groups != Some(false);
        let mut entries: Vec<FlatEntry<O>> = Vec::new();
        for (group, items) in opts.groups {
            entries.push(FlatEntry::Header {
                group: group.clone(),
            });
            for option in items {
                entries.push(FlatEntry::Item {
                    option,
                    group: group.clone(),
                });
            }
        }

        // Find the cursor target among flattened item values — headers carry
        // the group name as their value, but V is generic so only item values
        // can be matched here (documented difference for V=String edge cases).
        let found = opts.cursor_at.as_ref().and_then(|cv| {
            entries.iter().position(|e| match e {
                FlatEntry::Item { option, .. } => option.value() == cv,
                FlatEntry::Header { .. } => false,
            })
        });
        let min_cursor = if selectable_groups { 0 } else { 1 };
        let cursor = found.map(|i| i.max(min_cursor)).unwrap_or(min_cursor);

        Prompt::from_inner(Inner {
            shared,
            extra: GroupMultiSelectState {
                entries,
                cursor,
                selectable_groups,
                _marker: std::marker::PhantomData,
            },
            render: Some(opts.render),
        })
    }
}

impl<V, O> PromptState<Vec<V>> for GroupMultiSelectState<V, O>
where
    V: Clone + PartialEq,
    O: OptionLike<V>,
{
    fn cursor(&self, _shared: &Shared<Vec<V>>) -> usize {
        self.cursor
    }

    fn on_key(&mut self, shared: &mut Shared<Vec<V>>, char: Option<&str>, key: &Key) {
        // Treat ideographic spaces as if they were normal spaces.
        if key.name.is_none() && char == Some("　") {
            self.toggle_value(shared);
        }
    }

    fn on_cursor(&mut self, shared: &mut Shared<Vec<V>>, action: Action) {
        let len = self.entries.len();
        if len == 0 {
            return;
        }
        let step = |cursor: usize, delta: isize| -> usize {
            let next = cursor as isize + delta;
            if next < 0 {
                len - 1
            } else if next >= len as isize {
                0
            } else {
                next as usize
            }
        };
        match action {
            Action::Left | Action::Up => {
                self.cursor = step(self.cursor, -1);
                if !self.selectable_groups
                    && self
                        .entries
                        .get(self.cursor)
                        .map(|e| e.is_header())
                        .unwrap_or(false)
                {
                    self.cursor = step(self.cursor, -1);
                }
            }
            Action::Down | Action::Right => {
                self.cursor = step(self.cursor, 1);
                if !self.selectable_groups
                    && self
                        .entries
                        .get(self.cursor)
                        .map(|e| e.is_header())
                        .unwrap_or(false)
                {
                    self.cursor = step(self.cursor, 1);
                }
            }
            Action::Space => self.toggle_value(shared),
            _ => {}
        }
    }
}
