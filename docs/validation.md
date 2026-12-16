# Validation

Prompt options accept `validate: Option<SharedValidate<T>>`. Validation runs when the user submits with Enter; the validator receives the current value as `Option<T>` by value.

## Return values

Validators return one of the types accepted by `IntoValidation`:

- `Option<String>` / `Option<&str>`-style messages: `None` is valid, `Some(message)` is invalid.
- `String`: always invalid with that message.
- `Result<Option<String>, E>`: `Ok(None)` valid, `Ok(Some(message))` invalid, `Err(e)` invalid with `e.to_string()`.
- `ValidationOutcome`: explicit `Valid` or `Invalid(message)`.
- `Result<ValidationOutcome, String>`: explicit outcome or thrown error.

An invalid result puts the prompt in `TermaskState::Error`, stores the message for `ctx.error()`, and lets the user continue editing. The next keypress returns the prompt to `active`.

## Synchronous validation

Use `sync_validate` for cheap checks:

```rust,no_run
use termask::prompts::text::{TextOptions, TextPrompt};
use termask::validation::sync_validate;

let prompt = TextPrompt::new(TextOptions {
    render: Box::new(|ctx| {
        let mut frame = format!("Name: {}", ctx.user_input_with_cursor());
        if !ctx.error().is_empty() {
            frame.push_str(&format!("\n{}", ctx.error()));
        }
        Some(frame)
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
    placeholder: None,
    default_value: None,
});
```

## Asynchronous validation

Use `async_validate` for I/O such as uniqueness checks. The prompt enters `TermaskState::Validating` while the future is pending; keypresses during that time are ignored.

```rust,no_run
use termask::validation::async_validate;

let validate = async_validate(|value: Option<String>| async move {
    match value.as_deref() {
        Some(email) if email.ends_with("@example.com") => None,
        _ => Some("Use an @example.com address.".to_string()),
    }
});
```

In synchronous tests, a pending async validator leaves the prompt in `validating`; call `prompt.drive_pending_validation().await` to finish it.

## Standard Schema validators

`termask` includes a small Standard Schema adapter for schemas that implement `StandardSchema<T>`:

```rust,no_run
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use termask::validation::{Issue, SchemaResult, StandardSchema, StandardValidate, SharedValidate};

struct NonEmpty;

impl StandardSchema<String> for NonEmpty {
    fn validate_schema(
        &self,
        value: Option<String>,
    ) -> Pin<Box<dyn Future<Output = Result<SchemaResult<String>, String>> + Send>> {
        Box::pin(async move {
            let value = value.unwrap_or_default();
            if value.trim().is_empty() {
                Ok(SchemaResult::Failure {
                    issues: vec![Issue { message: "Value is required.".to_string() }],
                })
            } else {
                Ok(SchemaResult::Success { value })
            }
        })
    }
}

let validate: SharedValidate<String> = Arc::new(StandardValidate::<_, String>(
    NonEmpty,
    std::marker::PhantomData,
));
```

The adapter maps the first schema issue to a validation message. A schema may resolve synchronously or asynchronously; the prompt detects which by polling the returned future once.
