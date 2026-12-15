// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Text input with synchronous and asynchronous validation.
//!
//! Run with `cargo run --example text_validation`.

use futures::executor::block_on;
use termask::prompts::text::{TextOptions, TextPrompt};
use termask::validation::{async_validate, sync_validate};

fn main() {
    block_on(run());
}

async fn run() {
    // ---------- Sync validation: a required name ----------
    // `sync_validate` wraps a closure `Fn(Option<String>) -> Option<String>`:
    // `None` means valid, `Some(message)` means invalid with that message.
    let name_prompt: TextPrompt = TextPrompt::new(TextOptions {
        render: Box::new(|ctx| {
            let mut line = format!("Name: {}", ctx.user_input_with_cursor());
            if !ctx.error().is_empty() {
                line.push_str(&format!("\n  error: {}", ctx.error()));
            }
            Some(line)
        }),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: Some(sync_validate(|value: Option<String>| {
            match value.as_deref() {
                Some(name) if !name.trim().is_empty() => None,
                _ => Some("Name is required.".to_string()),
            }
        })),
        input: None,
        output: None,
        signal: None,
        placeholder: Some("Ada Lovelace".to_string()),
        default_value: None,
    });

    match name_prompt.prompt().await {
        Ok(Some(name)) => println!("Hello, {name}!\n"),
        Ok(None) | Err(_) => {
            println!("Cancelled.\n");
            return;
        }
    }

    // ---------- Async validation: an email uniqueness check ----------
    // `async_validate` wraps an async closure that returns a future.
    let email_prompt: TextPrompt = TextPrompt::new(TextOptions {
        render: Box::new(|ctx| {
            let mut line = format!("Email: {}", ctx.user_input_with_cursor());
            if !ctx.error().is_empty() {
                line.push_str(&format!("\n  error: {}", ctx.error()));
            }
            Some(line)
        }),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: Some(async_validate(|value: Option<String>| {
            async move {
                // Simulate a network lookup: reserve a few addresses.
                let taken = ["alice@example.com", "bob@example.com"];
                match value.as_deref() {
                    Some(email) if taken.contains(&email.to_lowercase().as_str()) => {
                        Some(format!("{email} is already taken."))
                    }
                    _ => None,
                }
            }
        })),
        input: None,
        output: None,
        signal: None,
        placeholder: Some("ada@example.com".to_string()),
        default_value: None,
    });

    match email_prompt.prompt().await {
        Ok(Some(email)) => println!("Registered {email}."),
        Ok(None) | Err(_) => println!("Cancelled."),
    }
}
