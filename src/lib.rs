// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! `termask` — an interactive terminal prompt toolkit.
//!
//! # Quick start
//!
//! ```no_run
//! use futures::executor::block_on;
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
//!
//! # Result model
//!
//! `prompt().await` resolves to:
//!
//! - `Ok(Some(value))` — submitted with a value.
//! - `Ok(None)` — submitted with no value.
//! - `Err(CANCEL)` — cancelled by the user or an abort signal.
//!
//! # Validation
//!
//! ```no_run
//! use termask::prompts::text::{TextOptions, TextPrompt};
//! use termask::validation::sync_validate;
//!
//! let prompt = TextPrompt::new(TextOptions {
//!     render: Box::new(|ctx| {
//!         let mut frame = format!("Name: {}", ctx.user_input_with_cursor());
//!         if !ctx.error().is_empty() {
//!             frame.push_str(&format!("\n{}", ctx.error()));
//!         }
//!         Some(frame)
//!     }),
//!     accessible: None,
//!     initial_value: None,
//!     initial_user_input: None,
//!     validate: Some(sync_validate(|value: Option<String>| {
//!         if value.as_deref().is_some_and(|v| !v.trim().is_empty()) {
//!             None
//!         } else {
//!             Some("Name is required.".to_string())
//!         }
//!     })),
//!     input: None,
//!     output: None,
//!     signal: None,
//!     placeholder: None,
//!     default_value: None,
//! });
//! ```
//!
//! # Headless testing
//!
//! ```
//! use std::sync::Arc;
//!
//! use futures::executor::block_on;
//! use termask::key::{Key, ScriptedInput};
//! use termask::output::BufferOutput;
//! use termask::prompts::text::{TextOptions, TextPrompt};
//!
//! let input = Arc::new(ScriptedInput::new());
//! let output = Arc::new(BufferOutput::new());
//! for ch in "Ada".chars() {
//!     input.push_key(Key::ch(ch));
//! }
//! input.push_key(Key::named("return"));
//! input.end();
//!
//! let prompt = TextPrompt::new(TextOptions {
//!     render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
//!     accessible: None,
//!     initial_value: None,
//!     initial_user_input: None,
//!     validate: None,
//!     input: Some(input),
//!     output: Some(output.clone()),
//!     signal: None,
//!     placeholder: None,
//!     default_value: None,
//! });
//!
//! assert_eq!(block_on(prompt.prompt()), Ok(Some("Ada".to_string())));
//! assert!(!output.buffer().is_empty());
//! ```
//!
//! # Settings and events
//!
//! ```no_run
//! use std::collections::HashMap;
//!
//! use termask::prompt::EventKind;
//! use termask::prompts::text::{TextOptions, TextPrompt};
//! use termask::settings::{update_settings, Action, TermaskSettings};
//!
//! let mut aliases = HashMap::new();
//! aliases.insert("g".to_string(), Action::Up);
//! update_settings(TermaskSettings {
//!     aliases: Some(aliases),
//!     ..TermaskSettings::default()
//! });
//!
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
//! prompt.on(EventKind::Submit, |_| println!("submitted"));
//! ```
//!
//! `prompt()` is `!Send`; use `futures::executor::block_on`, Tokio's
//! `LocalSet`/`spawn_local`, or another single-threaded executor. See the
//! [guides](https://github.com/rs-sdk/termask/tree/main/docs) for rendering,
//! validation, accessibility, abort signals, executors, and headless testing.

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
