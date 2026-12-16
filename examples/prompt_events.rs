// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Subscribe to prompt events while driving a prompt headlessly.
//!
//! Run with `cargo run --example prompt_events`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use termask::key::{Key, ScriptedInput};
use termask::output::BufferOutput;
use termask::prompt::EventKind;
use termask::prompts::text::{TextOptions, TextPrompt};

fn main() {
    let input = Arc::new(ScriptedInput::new());
    let output = Arc::new(BufferOutput::new());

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

    let events = Arc::new(Mutex::new(HashMap::<&'static str, usize>::new()));
    for (kind, name) in [
        (EventKind::Key, "key"),
        (EventKind::UserInput, "userInput"),
        (EventKind::Submit, "submit"),
        (EventKind::Finalize, "finalize"),
    ] {
        let events = events.clone();
        prompt.on(kind, move |_| {
            *events.lock().unwrap().entry(name).or_insert(0) += 1;
        });
    }

    let result = block_on(prompt.prompt());
    println!("Result: {result:?}");
    println!("Events: {:?}", events.lock().unwrap());
    println!("Rendered chunks: {}", output.buffer().len());
}
