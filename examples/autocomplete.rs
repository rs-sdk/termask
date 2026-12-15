// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Autocomplete prompt with filtering and Tab-to-complete.
//!
//! Run with `cargo run --example autocomplete`.

use futures::executor::block_on;
use termask::ansi::inverse;
use termask::prompts::autocomplete::{
    AutoValue, AutocompleteOptions, AutocompletePrompt, OptionSource,
};
use termask::prompts::select::{OptionLike, SelectOption};

fn main() {
    block_on(run());
}

async fn run() {
    let cities = ["Tokyo", "Toronto", "Toulouse", "Berlin", "Buenos Aires"];
    let options: Vec<SelectOption<&str>> = cities.into_iter().map(SelectOption::new).collect();

    let prompt: AutocompletePrompt<&str, SelectOption<&str>> =
        AutocompletePrompt::new(AutocompleteOptions {
            render: Box::new(|ctx| {
                let mut lines = vec![format!("City: {}", ctx.user_input_with_cursor())];
                for (index, option) in ctx.extra.filtered_options.iter().enumerate() {
                    let label = option.value().to_string();
                    lines.push(if index == ctx.extra.option_cursor {
                        format!("  {}", inverse(&label))
                    } else {
                        format!("  {label}")
                    });
                }
                if let Some(placeholder) = &ctx.extra.placeholder {
                    if ctx.user_input().is_empty() && ctx.extra.filtered_options.is_empty() {
                        lines.push(format!("  {placeholder}"));
                    }
                }
                Some(lines.join("\n"))
            }),
            options: OptionSource::Static(options),
            filter: None,
            multiple: Some(false),
            placeholder: Some("Type to filter, Tab to complete".to_string()),
            complete_on_tab: Some(true),
            initial_value: None,
            accessible: None,
            initial_user_input: None,
            validate: None,
            input: None,
            output: None,
            signal: None,
        });

    match prompt.prompt().await {
        Ok(Some(AutoValue::One(city))) => println!("City: {city}"),
        Ok(Some(AutoValue::Many(cities))) => println!("Cities: {}", cities.join(", ")),
        Ok(None) | Err(_) => println!("Cancelled."),
    }
}
