// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! The concrete prompt types — one module per prompt.
//!
//! Each prompt is a type alias `XPrompt = Prompt<T, XState>` plus an
//! inherent `new(options)` constructor; behavior lives in the
//! [`PromptState`](crate::prompt::PromptState) impl for `XState`.

pub mod autocomplete;
pub mod confirm;
pub mod date;
pub mod group_multiselect;
pub mod multi_line;
pub mod multi_select;
pub mod password;
pub mod select;
pub mod select_key;
pub mod text;

use std::sync::Arc;

use crate::key::KeyInput;
use crate::output::Output;

pub(crate) fn default_input() -> Arc<dyn KeyInput> {
    Arc::new(crate::key::CrosstermInput::stdin())
}

pub(crate) fn default_output() -> Arc<dyn Output> {
    Arc::new(crate::output::StdoutOutput)
}
