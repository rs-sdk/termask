// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Text prompt with a default value and placeholder.
//!
//! Run with `cargo run --example default_value`.

use futures::executor::block_on;
use termask::prompts::text::{TextOptions, TextPrompt};
use termask::validation::sync_validate;

fn main() {
    block_on(run());
}

async fn run() {
    let default_path = "my-project".to_string();

    let prompt = TextPrompt::new(TextOptions {
        render: Box::new({
            let default_path = default_path.clone();
            move |ctx| {
                let mut line = "Enter the directory to bootstrap the project: ".to_string();
                let input = ctx.user_input_with_cursor();
                if input.is_empty() && ctx.user_input().is_empty() {
                    // Show the placeholder when nothing has been typed.
                    line.push_str(&format!("(hit Enter to use '{default_path}')"));
                } else {
                    line.push_str(&input);
                }
                if !ctx.error().is_empty() {
                    line.push_str(&format!("\n  {}", ctx.error()));
                }
                Some(line)
            }
        }),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: Some(sync_validate(|value: Option<String>| {
            let value = value.unwrap_or_default();
            if value.is_empty() {
                // Empty is allowed because default_value will be applied on submit.
                return None;
            }
            if value.contains(' ') {
                return Some("Directory cannot contain spaces.".to_string());
            }
            None
        })),
        input: None,
        output: None,
        signal: None,
        placeholder: Some(format!("(hit Enter to use '{default_path}')")),
        default_value: Some(default_path),
    });

    match prompt.prompt().await {
        Ok(Some(path)) => println!("Let's bootstrap the project in {path}"),
        Ok(None) | Err(_) => println!("Operation cancelled."),
    }
}
