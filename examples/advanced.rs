// Copyright (c) KhulnaSoft, Ltd. All rights reserved.

//! Multi-line text, date entry and grouped multi-select prompts.
//!
//! Run with `cargo run --example advanced`.

use chrono::NaiveDate;
use futures::executor::block_on;
use termask::ansi::inverse;
use termask::prompts::date::{DateFormat, DateOptions, DatePrompt, SegmentType};
use termask::prompts::group_multiselect::{
    FlatEntry, GroupMultiSelectOptions, GroupMultiSelectPrompt,
};
use termask::prompts::multi_line::{Focus, MultiLineOptions, MultiLinePrompt};
use termask::prompts::select::{OptionLike, SelectOption};

fn main() {
    block_on(run());
}

async fn run() {
    let notes = MultiLinePrompt::new(MultiLineOptions {
        render: Box::new(|ctx| {
            let submit = if ctx.extra.focused == Focus::Submit {
                inverse("[ Submit ]")
            } else {
                "[ Submit ]".to_string()
            };
            Some(format!(
                "Notes (Enter adds a line, Tab toggles submit):\n{}\n\n{submit}",
                ctx.user_input_with_cursor()
            ))
        }),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: None,
        input: None,
        output: None,
        signal: None,
        placeholder: None,
        default_value: None,
        show_submit: Some(true),
    });

    match notes.prompt().await {
        Ok(Some(text)) => println!("Notes:\n{text}\n"),
        Ok(None) | Err(_) => println!("No notes entered.\n"),
    }

    let date = DatePrompt::new(DateOptions {
        render: Box::new(|ctx| {
            let parts = &ctx.extra.segment_values;
            let rendered: Vec<String> = ctx
                .extra
                .segments
                .iter()
                .enumerate()
                .map(|(index, segment)| {
                    let text = match segment.kind {
                        SegmentType::Year => parts.year.clone(),
                        SegmentType::Month => parts.month.clone(),
                        SegmentType::Day => parts.day.clone(),
                    };
                    if index == ctx.extra.segment_cursor.segment_index {
                        inverse(&text)
                    } else {
                        text
                    }
                })
                .collect();
            let mut frame = format!("Release date: {}", rendered.join(&ctx.extra.separator));
            if !ctx.extra.inline_error.is_empty() {
                frame.push_str(&format!("\n{}", ctx.extra.inline_error));
            }
            Some(frame)
        }),
        format: Some(DateFormat::Ymd),
        locale: None,
        separator: None,
        default_value: None,
        initial_value: None,
        min_date: NaiveDate::from_ymd_opt(2000, 1, 1),
        max_date: NaiveDate::from_ymd_opt(2100, 12, 31),
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: None,
        output: None,
        signal: None,
    });

    match date.prompt().await {
        Ok(Some(date)) => println!("Release date: {date}\n"),
        Ok(None) | Err(_) => println!("No date entered.\n"),
    }

    let groups: Vec<(String, Vec<SelectOption<&str>>)> = vec![
        (
            "Editor".to_string(),
            vec![SelectOption::new("vim"), SelectOption::new("vscode")],
        ),
        (
            "Shell".to_string(),
            vec![SelectOption::new("zsh"), SelectOption::new("fish")],
        ),
    ];

    let grouped: GroupMultiSelectPrompt<&str, SelectOption<&str>> =
        GroupMultiSelectPrompt::new(GroupMultiSelectOptions {
            render: Box::new(|ctx| {
                let selected = ctx.value().cloned().unwrap_or_default();
                let mut lines = vec!["Pick your tools (space toggles, Enter submits):".to_string()];
                for (index, entry) in ctx.extra.entries.iter().enumerate() {
                    match entry {
                        FlatEntry::Header { group } => lines.push(format!("  {group}:")),
                        FlatEntry::Item { option, .. } => {
                            let value = option.value();
                            let checked = if selected.contains(value) { "x" } else { " " };
                            let row = format!("[{checked}] {}", value);
                            lines.push(if index == ctx.extra.cursor {
                                format!("> {}", inverse(&row))
                            } else {
                                format!("  {row}")
                            });
                        }
                    }
                }
                Some(lines.join("\n"))
            }),
            groups,
            initial_values: None,
            required: None,
            cursor_at: None,
            selectable_groups: Some(false),
            accessible: None,
            initial_user_input: None,
            validate: None,
            input: None,
            output: None,
            signal: None,
        });

    match grouped.prompt().await {
        Ok(Some(values)) => println!("Tools: {}", values.join(", ")),
        Ok(None) | Err(_) => println!("Cancelled."),
    }
}
