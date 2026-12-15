// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Drive a prompt without a terminal using scripted input and buffered output.
//!
//! This is the same technique the test suite uses; it needs no TTY.
//! Run with `cargo run --example headless`.

use std::sync::Arc;

use futures::executor::block_on;
use termask::key::{Key, ScriptedInput};
use termask::output::BufferOutput;
use termask::prompts::text::{TextOptions, TextPrompt};

fn main() {
    let input = Arc::new(ScriptedInput::new());
    let output = Arc::new(BufferOutput::new());

    // Queue "Ada" followed by Enter, then close the input stream.
    for ch in "Ada".chars() {
        input.push_key(Key::ch(ch));
    }
    input.push_key(Key::named("return"));
    input.end();

    let prompt = TextPrompt::new(TextOptions {
        render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: None,
        input: Some(input),
        output: Some(output.clone()),
        signal: None,
        placeholder: None,
        default_value: None,
    });

    match block_on(prompt.prompt()) {
        Ok(Some(name)) => {
            println!("Submitted: {name}");
            println!("Rendered frames: {}", output.buffer().len());
            println!("Final frame: {:?}", output.last());
        }
        Ok(None) => println!("Submitted an empty value."),
        Err(_) => println!("Cancelled."),
    }
}
