// Copyright (c) KhulnaSoft, Ltd. All rights reserved.
//
//! Tests for the base `Prompt` type.

mod common;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use termask::ansi::{cursor, erase, HIDE_CURSOR, SHOW_CURSOR};
use termask::key::Key;
use termask::output::BufferOutput;
use termask::prompt::{BaseOptions, BasePrompt, EventKind, PromptEvent, RenderFn, TermaskState};
use termask::settings::Action;
use termask::signal::AbortSignal;
use termask::utils::CANCEL;
use termask::validation::{
    async_validate, sync_validate, Issue, SchemaResult, StandardSchema, StandardValidate,
    ValidationOutcome,
};

use common::*;

use termask::key::PendingInput;

fn foo_render() -> RenderFn<String, termask::prompt::BaseState> {
    Box::new(|_| Some("foo".to_string()))
}

fn foo_opts(input: &Arc<PendingInput>, output: &Arc<BufferOutput>) -> BaseOptions<String> {
    BaseOptions {
        render: foo_render(),
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
    }
}

fn new_prompt(input: &Arc<PendingInput>, output: &Arc<BufferOutput>) -> BasePrompt<String> {
    BasePrompt::new(foo_opts(input, output))
}

#[test]
fn renders_render_result() {
    let (input, output) = mocks();
    let p = new_prompt(&input, &output);
    p.start();
    assert_eq!(
        output.buffer(),
        vec![HIDE_CURSOR.to_string(), "foo".to_string()]
    );
}

#[test]
fn rerenders_on_resize() {
    let (input, output) = mocks();
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let mut opts = foo_opts(&input, &output);
    opts.render = Box::new(move |_| {
        c.fetch_add(1, Ordering::SeqCst);
        Some("foo".to_string())
    });
    let p = BasePrompt::new(opts);
    p.start();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    p.press_resize();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn wraps_and_clears_frames_using_output_width() {
    for (columns, text, wrapped) in [
        (4usize, "abcdefgh", "abcd\nefgh"),
        (7usize, "abcdefghijklmnop", "abcdefg\nhijklmn\nop"),
    ] {
        let (input, output) = mocks();
        output.columns.store(columns, Ordering::SeqCst);
        let frame = Arc::new(Mutex::new(text.to_string()));
        let f = frame.clone();
        let mut opts = foo_opts(&input, &output);
        opts.render = Box::new(move |_| Some(f.lock().unwrap().clone()));
        let p = BasePrompt::new(opts);
        p.start();
        assert_eq!(
            output.buffer(),
            vec![HIDE_CURSOR.to_string(), wrapped.to_string()]
        );

        output.clear();
        *frame.lock().unwrap() = "x".to_string();
        p.press_resize();

        let lines = wrapped.split('\n').count();
        assert_eq!(
            output.buffer(),
            vec![
                cursor::move_rel(-999, -((lines - 1) as isize)),
                erase::down(1),
                "x".to_string(),
            ]
        );
        block_on(p.press_key(ctrl("\u{3}", "c")));
    }
}

#[test]
fn state_is_active_after_first_render() {
    let (input, output) = mocks();
    let p = new_prompt(&input, &output);
    assert_eq!(p.state(), TermaskState::Initial);
    p.start();
    assert_eq!(p.state(), TermaskState::Active);
}

#[test]
fn emits_truthy_confirm_on_y_press() {
    let (input, output) = mocks();
    let p = new_prompt(&input, &output);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    p.on(EventKind::Confirm, move |ev| {
        if let PromptEvent::Confirm(v) = ev {
            s.lock().unwrap().push(v);
        }
    });
    p.start();
    block_on(p.press(Some("y"), Some("y")));
    assert_eq!(*seen.lock().unwrap(), vec![true]);
}

#[test]
fn emits_falsey_confirm_on_n_press() {
    let (input, output) = mocks();
    let p = new_prompt(&input, &output);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    p.on(EventKind::Confirm, move |ev| {
        if let PromptEvent::Confirm(v) = ev {
            s.lock().unwrap().push(v);
        }
    });
    p.start();
    block_on(p.press(Some("n"), Some("n")));
    assert_eq!(*seen.lock().unwrap(), vec![false]);
}

#[test]
fn emits_key_event_for_unknown_chars() {
    let (input, output) = mocks();
    let p = new_prompt(&input, &output);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    p.on(EventKind::Key, move |ev| {
        if let PromptEvent::Key(c, _) = ev {
            s.lock().unwrap().push(c);
        }
    });
    p.start();
    block_on(p.press(Some("z"), Some("z")));
    assert_eq!(*seen.lock().unwrap(), vec![Some("z".to_string())]);
}

#[test]
fn emits_cursor_events_for_movement_keys() {
    let (input, output) = mocks();
    let p = new_prompt(&input, &output);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    p.on(EventKind::Cursor, move |ev| {
        if let PromptEvent::Cursor(a) = ev {
            s.lock().unwrap().push(a);
        }
    });
    p.start();
    for name in ["up", "down", "left", "right"] {
        block_on(p.press(None, Some(name)));
    }
    assert_eq!(
        *seen.lock().unwrap(),
        vec![Action::Up, Action::Down, Action::Left, Action::Right]
    );
}

#[test]
fn emits_cursor_events_for_aliases_when_not_tracking() {
    let (input, output) = mocks();
    let opts = foo_opts(&input, &output);
    let p = BasePrompt::with_track(opts, false);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    p.on(EventKind::Cursor, move |ev| {
        if let PromptEvent::Cursor(a) = ev {
            s.lock().unwrap().push(a);
        }
    });
    p.start();
    for (alias, action) in [
        ("k", Action::Up),
        ("j", Action::Down),
        ("h", Action::Left),
        ("l", Action::Right),
    ] {
        block_on(p.press(Some(alias), Some(alias)));
        assert_eq!(seen.lock().unwrap().last(), Some(&action));
    }
}

#[test]
fn aborts_on_abort_signal() {
    let (input, output) = mocks();
    let signal = AbortSignal::new();
    let mut opts = foo_opts(&input, &output);
    opts.signal = Some(signal.clone());
    let p = BasePrompt::new(opts);
    assert_eq!(p.state(), TermaskState::Initial);
    let sig2 = signal.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        sig2.abort();
    });
    let result = block_on(p.prompt());
    assert_eq!(result, Err(CANCEL));
    assert_eq!(p.state(), TermaskState::Cancel);
}

#[test]
fn renders_cancel_frame_on_abort_signal() {
    let (input, output) = mocks();
    let signal = AbortSignal::new();
    let finalize_count = Arc::new(AtomicUsize::new(0));
    let fc = finalize_count.clone();
    let mut opts = foo_opts(&input, &output);
    opts.signal = Some(signal.clone());
    opts.render = Box::new(move |ctx| {
        Some(
            if ctx.state() == TermaskState::Cancel {
                "cancelled"
            } else {
                "foo"
            }
            .to_string(),
        )
    });
    let p = BasePrompt::new(opts);
    p.on(EventKind::Finalize, move |_| {
        fc.fetch_add(1, Ordering::SeqCst);
    });
    let sig2 = signal.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        sig2.abort();
    });
    let result = block_on(p.prompt());
    assert_eq!(result, Err(CANCEL));
    assert_eq!(finalize_count.load(Ordering::SeqCst), 1);
    assert_eq!(
        output.buffer(),
        vec![
            HIDE_CURSOR.to_string(),
            "foo".to_string(),
            cursor::move_rel(-999, 0),
            cursor::move_rel(0, 0),
            erase::lines(1),
            "cancelled".to_string(),
            cursor::move_rel(0, 0),
            "\n".to_string(),
            SHOW_CURSOR.to_string(),
        ]
    );
}

#[test]
fn ignores_abort_signal_after_submit() {
    let (input, output) = scripted();
    input.push_key(Key {
        name: Some("return".to_string()),
        ..Key::default()
    });
    let signal = AbortSignal::new();
    let finalize_count = Arc::new(AtomicUsize::new(0));
    let fc = finalize_count.clone();
    let opts = BaseOptions::<String> {
        render: Box::new(move |ctx| {
            Some(
                if ctx.state() == TermaskState::Cancel {
                    "cancelled"
                } else {
                    "foo"
                }
                .to_string(),
            )
        }),
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: Some(signal.clone()),
    };
    let p = BasePrompt::new(opts);
    p.on(EventKind::Finalize, move |_| {
        fc.fetch_add(1, Ordering::SeqCst);
    });
    let result = block_on(p.prompt());
    assert!(result.is_ok());
    output.clear();
    let before = finalize_count.load(Ordering::SeqCst);
    signal.abort();
    assert_eq!(p.state(), TermaskState::Submit);
    assert_eq!(finalize_count.load(Ordering::SeqCst), before);
    assert!(output.buffer().is_empty());
}

#[test]
fn returns_immediately_if_signal_already_aborted() {
    let (input, output) = mocks();
    let signal = AbortSignal::new();
    signal.abort();
    let mut opts = foo_opts(&input, &output);
    opts.signal = Some(signal);
    let p = BasePrompt::new(opts);
    p.start();
    assert_eq!(p.state(), TermaskState::Cancel);
}

#[test]
fn cancels_when_input_ends() {
    let (input, output) = scripted();
    let mut opts = BaseOptions {
        render: foo_render(),
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
    };
    opts.input = Some(input.clone());
    let p = BasePrompt::new(opts);
    let inp = input.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        inp.end();
    });
    let result = block_on(p.prompt());
    assert_eq!(result, Err(CANCEL));
    assert_eq!(p.state(), TermaskState::Cancel);
    assert_eq!(
        output.buffer().last().map(String::as_str),
        Some(SHOW_CURSOR)
    );
}

#[test]
fn cancels_immediately_if_input_already_ended() {
    let (input, output) = scripted();
    input.end();
    let opts = BaseOptions {
        render: foo_render(),
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
    };
    let p = BasePrompt::new(opts);
    let result = block_on(p.prompt());
    assert_eq!(result, Err(CANCEL));
    assert_eq!(p.state(), TermaskState::Cancel);
}

#[test]
fn does_not_cancel_submitted_prompt_when_input_ends_after() {
    let (input, output) = scripted();
    input.push_key(Key {
        name: Some("return".to_string()),
        ..Key::default()
    });
    input.end();
    let opts = BaseOptions {
        render: foo_render(),
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: Some(input.clone()),
        output: Some(output.clone()),
        signal: None,
    };
    let p = BasePrompt::new(opts);
    let result = block_on(p.prompt());
    assert_eq!(result, Ok(None));
    assert_eq!(p.state(), TermaskState::Submit);
}

// ---------------- validation ----------------

fn valid_opts(
    input: &Arc<PendingInput>,
    output: &Arc<BufferOutput>,
    validate: termask::validation::SharedValidate<String>,
) -> BaseOptions<String> {
    let mut opts = foo_opts(input, output);
    opts.validate = Some(validate);
    opts
}

#[test]
fn accepts_invalid_initial_value() {
    let (input, output) = mocks();
    let p = BasePrompt::new(valid_opts(
        &input,
        &output,
        sync_validate(|value: Option<String>| {
            if value.as_deref() == Some("valid") {
                None
            } else {
                Some("must be valid".to_string())
            }
        }),
    ));
    p.set_value(Some("invalid".to_string()));
    p.start();
    assert_eq!(p.state(), TermaskState::Active);
    assert_eq!(p.error(), "");
}

#[test]
fn validates_value_on_return() {
    let (input, output) = mocks();
    let p = BasePrompt::new(valid_opts(
        &input,
        &output,
        sync_validate(|value: Option<String>| {
            if value.as_deref() == Some("valid") {
                None
            } else {
                Some("must be valid".to_string())
            }
        }),
    ));
    p.start();
    p.set_value(Some("invalid".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Error);
    assert_eq!(p.error(), "must be valid");
}

#[test]
fn validates_value_with_error_object() {
    let (input, output) = mocks();
    let p = BasePrompt::new(valid_opts(
        &input,
        &output,
        sync_validate(|value: Option<String>| {
            if value.as_deref() == Some("valid") {
                Ok(None)
            } else {
                Err("must be valid".to_string())
            }
        }),
    ));
    p.start();
    p.set_value(Some("invalid".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Error);
    assert_eq!(p.error(), "must be valid");
}

#[test]
fn validates_value_with_regex_validation() {
    let (input, output) = mocks();
    let p = BasePrompt::new(valid_opts(
        &input,
        &output,
        sync_validate(|value: Option<String>| {
            let v = value.unwrap_or_default();
            let ok = !v.is_empty() && v.chars().all(|c| c.is_ascii_uppercase());
            if ok {
                None
            } else {
                Some("Invalid value".to_string())
            }
        }),
    ));
    p.start();
    p.set_value(Some("Invalid Value $$$".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Error);
    assert_eq!(p.error(), "Invalid value");
}

#[test]
fn accepts_valid_value_with_regex_validation() {
    let (input, output) = mocks();
    let p = BasePrompt::new(valid_opts(
        &input,
        &output,
        sync_validate(|value: Option<String>| {
            let v = value.unwrap_or_default();
            let ok = !v.is_empty() && v.chars().all(|c| c.is_ascii_uppercase());
            if ok {
                None
            } else {
                Some("Invalid value".to_string())
            }
        }),
    ));
    p.start();
    p.set_value(Some("VALID".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Submit);
    assert_eq!(p.error(), "");
}

// ---------------- accessible ----------------

// Combined into one test: env var + global settings are process-wide and
// tests run in parallel threads.
#[test]
fn accessible_resolution_order() {
    // accessible: true option enables it.
    let (input, output) = mocks();
    let mut opts = foo_opts(&input, &output);
    opts.accessible = Some(true);
    assert!(BasePrompt::new(opts).accessible());

    // accessible: false option overrides the env var.
    std::env::set_var("ACCESSIBLE", "1");
    let (input, output) = mocks();
    let mut opts = foo_opts(&input, &output);
    opts.accessible = Some(false);
    assert!(!BasePrompt::new(opts).accessible());

    // falls through to the env var when option is unset.
    std::env::remove_var("ACCESSIBLE");
    termask::settings_mut().accessible = None;
    let (input, output) = mocks();
    let p = new_prompt(&input, &output);
    assert!(!p.accessible());
    std::env::set_var("ACCESSIBLE", "1");
    assert!(p.accessible());
    std::env::remove_var("ACCESSIBLE");
}

// ---------------- standard schema ----------------

/// `type("'valid'")` — a literal string schema producing
/// `must be "valid" (was "...")`.
struct LiteralValid;

impl StandardSchema<String> for LiteralValid {
    fn validate_schema(
        &self,
        value: Option<String>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<SchemaResult<String>, String>>>>
    {
        Box::pin(async move {
            let v = value.unwrap_or_default();
            if v == "valid" {
                Ok(SchemaResult::Success { value: v })
            } else {
                Ok(SchemaResult::Failure {
                    issues: vec![Issue {
                        message: format!("must be \"valid\" (was \"{v}\")"),
                    }],
                })
            }
        })
    }
}

fn literal_validate() -> termask::validation::SharedValidate<String> {
    Arc::new(StandardValidate::<_, String>(
        LiteralValid,
        std::marker::PhantomData,
    ))
}

#[test]
fn standard_schema_accepts_invalid_initial_value() {
    let (input, output) = mocks();
    let p = BasePrompt::new(valid_opts(&input, &output, literal_validate()));
    p.set_value(Some("invalid".to_string()));
    p.start();
    assert_eq!(p.state(), TermaskState::Active);
    assert_eq!(p.error(), "");
}

#[test]
fn standard_schema_validates_value_on_return() {
    let (input, output) = mocks();
    let p = BasePrompt::new(valid_opts(&input, &output, literal_validate()));
    p.start();
    p.set_value(Some("invalid".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Error);
    assert_eq!(p.error(), "must be \"valid\" (was \"invalid\")");
}

// ---------------- async validation ----------------

/// A validator gated on an [`AtomicBool`] — resolves only when the flag
/// is set.
fn gated_validate(
    outcome: ValidationOutcome,
) -> (termask::validation::SharedValidate<String>, Arc<AtomicBool>) {
    let gate = Arc::new(AtomicBool::new(false));
    let g = gate.clone();
    let validate = async_validate(move |_value: Option<String>| {
        let gate = g.clone();
        let outcome = outcome.clone();
        async move {
            futures::future::poll_fn(move |cx| {
                if gate.load(Ordering::SeqCst) {
                    Poll::Ready(())
                } else {
                    cx.waker().wake_by_ref();
                    Poll::Pending
                }
            })
            .await;
            outcome
        }
    });
    (validate, gate)
}

fn open_gate_later(gate: &Arc<AtomicBool>) {
    let g = gate.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(10));
        g.store(true, Ordering::SeqCst);
    });
}

#[test]
fn validates_value_with_async_validation() {
    let (input, output) = mocks();
    let (validate, gate) = gated_validate(ValidationOutcome::Invalid("Invalid value".to_string()));
    let p = BasePrompt::new(valid_opts(&input, &output, validate));
    p.start();
    p.set_value(Some("invalid".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Validating);
    open_gate_later(&gate);
    block_on(p.drive_pending_validation());
    assert_eq!(p.state(), TermaskState::Error);
    assert_eq!(p.error(), "Invalid value");
}

#[test]
fn accepts_valid_value_with_async_validation() {
    let (input, output) = mocks();
    let (validate, gate) = gated_validate(ValidationOutcome::Valid);
    let p = BasePrompt::new(valid_opts(&input, &output, validate));
    p.start();
    p.set_value(Some("valid".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Validating);
    open_gate_later(&gate);
    block_on(p.drive_pending_validation());
    assert_eq!(p.state(), TermaskState::Submit);
    assert_eq!(p.error(), "");
}

#[test]
fn shows_errors_rejected_by_async_validator() {
    let (input, output) = mocks();
    let (tx, rx) = futures::channel::oneshot::channel::<Result<ValidationOutcome, String>>();
    let slot = Arc::new(Mutex::new(Some(rx)));
    let validate = async_validate(move |_value: Option<String>| {
        let slot = slot.clone();
        async move {
            let rx = slot.lock().unwrap().take().unwrap();
            rx.await
                .unwrap_or_else(|_| Err("sender dropped".to_string()))
        }
    });
    let p = BasePrompt::new(valid_opts(&input, &output, validate));
    p.start();
    p.set_value(Some("anything".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Validating);
    tx.send(Err("async validator blew up".to_string())).unwrap();
    block_on(p.drive_pending_validation());
    assert_eq!(p.state(), TermaskState::Error);
    assert_eq!(p.error(), "async validator blew up");
}

#[test]
fn ignores_keypresses_while_async_validation_is_pending() {
    let (input, output) = mocks();
    let (tx, rx) = futures::channel::oneshot::channel::<ValidationOutcome>();
    let slot = Arc::new(Mutex::new(Some(rx)));
    let validate = async_validate(move |_value: Option<String>| {
        let slot = slot.clone();
        async move {
            let rx = slot.lock().unwrap().take().unwrap();
            rx.await.unwrap_or(ValidationOutcome::Valid)
        }
    });
    let p = BasePrompt::new(valid_opts(&input, &output, validate));
    p.start();
    p.set_value(Some("valid".to_string()));
    block_on(p.press(Some(""), Some("return")));
    assert_eq!(p.state(), TermaskState::Validating);

    let key_count = Arc::new(AtomicUsize::new(0));
    let kc = key_count.clone();
    p.on(EventKind::Key, move |_| {
        kc.fetch_add(1, Ordering::SeqCst);
    });
    block_on(p.press(Some("z"), Some("z")));
    block_on(p.press(Some("\u{3}"), Some("c")));
    assert_eq!(key_count.load(Ordering::SeqCst), 0);
    assert_eq!(p.state(), TermaskState::Validating);

    tx.send(ValidationOutcome::Valid).unwrap();
    block_on(p.drive_pending_validation());
    assert_eq!(p.state(), TermaskState::Submit);
    assert_eq!(p.error(), "");
}
