// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Single-select, multi-select and key-driven selection prompts.
//!
//! Run with `cargo run --example selection`.

use futures::executor::block_on;
use termask::ansi::inverse;
use termask::prompts::multi_select::{MultiSelectOptions, MultiSelectPrompt};
use termask::prompts::select::{OptionLike, SelectOption, SelectOptions, SelectPrompt};
use termask::prompts::select_key::{SelectKeyOptions, SelectKeyPrompt};

fn main() {
    block_on(run());
}

async fn run() {
    let single_options: Vec<SelectOption<&str>> = vec![
        SelectOption {
            value: "tokio",
            label: Some("Tokio".to_string()),
            hint: Some("async runtime".to_string()),
            disabled: false,
        },
        SelectOption {
            value: "smol",
            label: Some("Smol".to_string()),
            hint: None,
            disabled: false,
        },
        SelectOption {
            value: "async-std",
            label: Some("async-std".to_string()),
            hint: Some("maintenance mode".to_string()),
            disabled: true,
        },
    ];

    let select: SelectPrompt<&str, SelectOption<&str>> = SelectPrompt::new(SelectOptions {
        render: Box::new(|ctx| {
            let mut lines = vec!["Pick a runtime (↑/↓, Enter):".to_string()];
            for (index, option) in ctx.extra.options.iter().enumerate() {
                let label = option
                    .label()
                    .map(str::to_string)
                    .unwrap_or_else(|| option.value().to_string());
                let hint = option
                    .hint()
                    .map(|hint| format!(" ({hint})"))
                    .unwrap_or_default();
                let row = format!("{label}{hint}");
                lines.push(if index == ctx.cursor() {
                    format!("> {}", inverse(&row))
                } else {
                    format!("  {row}")
                });
            }
            Some(lines.join("\n"))
        }),
        options: single_options,
        initial_value: None,
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: None,
        output: None,
        signal: None,
    });

    let runtime = match select.prompt().await {
        Ok(Some(value)) => value,
        Ok(None) | Err(_) => {
            println!("Cancelled.");
            return;
        }
    };
    println!("Runtime: {runtime}");

    let features = vec![
        SelectOption::new("logging"),
        SelectOption::new("metrics"),
        SelectOption::new("tracing"),
    ];

    let multi: MultiSelectPrompt<&str, SelectOption<&str>> =
        MultiSelectPrompt::new(MultiSelectOptions {
            render: Box::new(|ctx| {
                let selected = ctx.value().cloned().unwrap_or_default();
                let mut lines = vec!["Pick features (space toggles, Enter submits):".to_string()];
                for (index, option) in ctx.extra.options.iter().enumerate() {
                    let value = option.value();
                    let checked = if selected.contains(value) { "x" } else { " " };
                    let row = format!("[{checked}] {}", value);
                    lines.push(if index == ctx.cursor() {
                        format!("> {}", inverse(&row))
                    } else {
                        format!("  {row}")
                    });
                }
                Some(lines.join("\n"))
            }),
            options: features,
            initial_values: None,
            required: None,
            cursor_at: None,
            accessible: None,
            initial_user_input: None,
            validate: None,
            input: None,
            output: None,
            signal: None,
        });

    match multi.prompt().await {
        Ok(Some(values)) => println!("Features: {}", values.join(", ")),
        Ok(None) | Err(_) => println!("Cancelled."),
    }

    let actions = vec![
        SelectOption::new("Commit"),
        SelectOption::new("Push"),
        SelectOption::new("Deploy"),
    ];

    let key_prompt: SelectKeyPrompt<&str, SelectOption<&str>> =
        SelectKeyPrompt::new(SelectKeyOptions {
            render: Box::new(|ctx| {
                let mut lines = vec!["Press the first letter of an action (c/p/d):".to_string()];
                for (index, option) in ctx.extra.options.iter().enumerate() {
                    let key = ctx
                        .extra
                        .keys
                        .get(index)
                        .and_then(|key| key.as_deref())
                        .unwrap_or("?");
                    let row = format!("[{key}] {}", option.value());
                    lines.push(if index == ctx.cursor() {
                        format!("> {}", inverse(&row))
                    } else {
                        format!("  {row}")
                    });
                }
                Some(lines.join("\n"))
            }),
            options: actions,
            initial_value: None,
            case_sensitive: None,
            accessible: None,
            initial_user_input: None,
            validate: None,
            input: None,
            output: None,
            signal: None,
        });

    match key_prompt.prompt().await {
        Ok(Some(value)) => println!("Action: {value}"),
        Ok(None) | Err(_) => println!("Cancelled."),
    }
}
