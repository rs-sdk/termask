// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! `termask` — an interactive terminal prompt toolkit.
//!
//! Basic usage:
//!
//! ```no_run
//! use termask::prompts::text::{TextOptions, TextPrompt};
//!
//! # async fn demo() {
//! let prompt = TextPrompt::new(TextOptions {
//!     render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
//!     accessible: None,
//!     initial_value: None,
//!     initial_user_input: None,
//!     validate: None,
//!     input: None,
//!     output: None,
//!     signal: None,
//!     placeholder: None,
//!     default_value: None,
//! });
//! let result = prompt.prompt().await;
//! # }
//! ```

pub mod ansi;
pub mod key;
pub mod output;
pub mod prompt;
pub mod prompts;
pub mod settings;
pub mod signal;
pub mod utils;
pub mod validation;
pub mod wrap;

pub use key::{InputEvent, Key, KeyInput};
pub use output::{BufferOutput, Output, StdoutOutput};
pub use prompt::{PromptEvent, PromptResult, TermaskState};
pub use settings::{
    is_accessible, is_action_key, settings, settings_mut, update_settings, Action,
    InternalSettings, TermaskSettings,
};
pub use signal::AbortSignal;
pub use utils::{
    block, diff_lines, find_cursor, find_text_cursor, wrap_text_with_prefix, Cancel, CANCEL,
};
pub use validation::{run_validation, Validate, ValidationOutcome};
