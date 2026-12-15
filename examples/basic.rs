// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! A small profile-setup flow using text, password and confirm prompts.
//!
//! Run with `cargo run --example basic`.

use futures::executor::block_on;
use termask::ansi::inverse;
use termask::prompts::confirm::{ConfirmOptions, ConfirmPrompt};
use termask::prompts::password::{PasswordOptions, PasswordPrompt};
use termask::prompts::text::{TextOptions, TextPrompt};
use termask::validation::sync_validate;

fn main() {
    block_on(run());
}

async fn run() {
    // Text input with a placeholder and synchronous validation.
    let name_prompt = TextPrompt::new(TextOptions {
        render: Box::new(|ctx| {
            Some(format!(
                "What is your name? {}",
                ctx.user_input_with_cursor()
            ))
        }),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: Some(sync_validate(|value: Option<String>| {
            match value.as_deref() {
                Some(value) if !value.trim().is_empty() => None,
                _ => Some("Please enter a name.".to_string()),
            }
        })),
        input: None,
        output: None,
        signal: None,
        placeholder: Some("Ada Lovelace".to_string()),
        default_value: None,
    });

    let name = match name_prompt.prompt().await {
        Ok(Some(name)) => name,
        Ok(None) => {
            println!("No name entered.");
            return;
        }
        Err(_) => {
            println!("Cancelled.");
            return;
        }
    };

    // Password input is masked in the rendered frame.
    let password_prompt = PasswordPrompt::new(PasswordOptions {
        render: Box::new(|ctx| Some(format!("Password: {}", ctx.user_input_with_cursor()))),
        accessible: None,
        initial_user_input: None,
        validate: Some(sync_validate(|value: Option<String>| {
            if value.as_deref().is_some_and(|value| value.len() >= 8) {
                None
            } else {
                Some("Use at least 8 characters.".to_string())
            }
        })),
        input: None,
        output: None,
        signal: None,
        mask: None,
    });

    if password_prompt.prompt().await.is_err() {
        println!("Cancelled.");
        return;
    }

    // Confirm switches between two labels with the left/right arrow keys.
    // The renderer is `'static`, so move a copy of the name into it.
    let display_name = name.clone();
    let confirm_prompt = ConfirmPrompt::new(ConfirmOptions {
        render: Box::new(move |ctx| {
            let choice = if ctx.cursor() == 0 {
                &ctx.extra.active
            } else {
                &ctx.extra.inactive
            };
            Some(format!(
                "Create a profile for {display_name}? {}",
                inverse(choice)
            ))
        }),
        accessible: None,
        active: "Yes".to_string(),
        inactive: "No".to_string(),
        initial_value: Some(true),
        initial_user_input: None,
        validate: None,
        input: None,
        output: None,
        signal: None,
    });

    match confirm_prompt.prompt().await {
        Ok(Some(true)) => println!("Profile created for {name}."),
        Ok(Some(false)) | Ok(None) => println!("Skipped."),
        Err(_) => println!("Cancelled."),
    }
}
