// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Autocomplete multi-select: filter options and select several with space.
//!
//! Run with `cargo run --example autocomplete_multiselect`.

use futures::executor::block_on;
use termask::ansi::inverse;
use termask::prompts::autocomplete::{
    AutoInitial, AutoValue, AutocompleteOptions, AutocompletePrompt, OptionSource,
};
use termask::prompts::select::{OptionLike, SelectOption};

fn main() {
    block_on(run());
}

async fn run() {
    let frameworks = vec![
        SelectOption {
            value: "angular".to_string(),
            label: Some("Angular".to_string()),
            hint: Some("Frontend/UI".to_string()),
            disabled: false,
        },
        SelectOption {
            value: "django".to_string(),
            label: Some("Django".to_string()),
            hint: Some("Python Backend".to_string()),
            disabled: false,
        },
        SelectOption {
            value: "express".to_string(),
            label: Some("Express".to_string()),
            hint: Some("Node.js Backend".to_string()),
            disabled: false,
        },
        SelectOption {
            value: "nextjs".to_string(),
            label: Some("Next.js".to_string()),
            hint: Some("React Framework".to_string()),
            disabled: false,
        },
        SelectOption {
            value: "react".to_string(),
            label: Some("React".to_string()),
            hint: Some("Frontend/UI".to_string()),
            disabled: false,
        },
        SelectOption {
            value: "svelte".to_string(),
            label: Some("Svelte".to_string()),
            hint: Some("Frontend/UI".to_string()),
            disabled: false,
        },
        SelectOption {
            value: "vue".to_string(),
            label: Some("Vue.js".to_string()),
            hint: Some("Frontend/UI".to_string()),
            disabled: false,
        },
    ];

    let prompt: AutocompletePrompt<String, SelectOption<String>> =
        AutocompletePrompt::new(AutocompleteOptions {
            render: Box::new(|ctx| {
                let selected = ctx.value().cloned().unwrap_or(AutoValue::Many(Vec::new()));
                let selected_values = match &selected {
                    AutoValue::Many(values) => values.clone(),
                    AutoValue::One(value) => vec![value.clone()],
                };

                let mut lines = vec![format!(
                    "Select frameworks (type to filter): {}",
                    ctx.user_input_with_cursor()
                )];
                for (index, option) in ctx.extra.filtered_options.iter().enumerate() {
                    let checked = if selected_values.contains(option.value()) {
                        "[x]"
                    } else {
                        "[ ]"
                    };
                    let label = option.label().unwrap_or(option.value().as_str());
                    let hint = option
                        .hint()
                        .map(|hint| format!(" ({hint})"))
                        .unwrap_or_default();
                    let row = format!("{checked} {label}{hint}");
                    lines.push(if index == ctx.extra.option_cursor {
                        format!("  {}", inverse(&row))
                    } else {
                        format!("  {row}")
                    });
                }
                if ctx.extra.filtered_options.is_empty() {
                    lines.push("  No matches.".to_string());
                }
                Some(lines.join("\n"))
            }),
            options: OptionSource::Static(frameworks),
            filter: None,
            multiple: Some(true),
            placeholder: Some("Type to filter...".to_string()),
            complete_on_tab: Some(false),
            initial_value: Some(AutoInitial::Many(vec!["react".to_string()])),
            accessible: None,
            initial_user_input: None,
            validate: None,
            input: None,
            output: None,
            signal: None,
        });

    match prompt.prompt().await {
        Ok(Some(AutoValue::Many(values))) => {
            if values.is_empty() {
                println!("No frameworks selected.");
            } else {
                println!("Selected: {}", values.join(", "));
            }
        }
        Ok(Some(AutoValue::One(value))) => println!("Selected: {value}"),
        Ok(None) | Err(_) => println!("Cancelled."),
    }
}
