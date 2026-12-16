// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Global settings: key aliases, messages, guide mode, and accessibility.
//!
//! This example does not open a prompt; run it with
//! `cargo run --example settings`.

use std::collections::HashMap;

use termask::settings::{
    is_accessible, is_action_key, update_settings, Action, MessagesUpdate, TermaskSettings,
};

fn main() {
    let mut aliases = HashMap::new();
    aliases.insert("g".to_string(), Action::Up);
    aliases.insert("G".to_string(), Action::Down);

    update_settings(TermaskSettings {
        aliases: Some(aliases),
        messages: Some(MessagesUpdate {
            cancel: Some("Aborted by user.".to_string()),
            ..MessagesUpdate::default()
        }),
        with_guide: Some(false),
        accessible: Some(true),
        date: None,
    });

    assert!(is_action_key(["g"], Action::Up));
    assert!(is_action_key(["G"], Action::Down));
    assert!(is_accessible(None));

    println!("Settings updated: g/G navigate, accessibility enabled.");
}
