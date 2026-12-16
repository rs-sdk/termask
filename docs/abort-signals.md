# Abort signals

Pass an `AbortSignal` to any prompt's `signal` option to cancel it programmatically. The signal is `Clone`, so the same signal can be shared by several prompts or stored by the application.

## API

- `AbortSignal::new()` creates a signal.
- `signal.aborted()` returns whether `abort()` was called.
- `signal.abort()` aborts the signal, wakes the prompt, and runs listeners.
- `signal.add_listener(...)` registers a synchronous callback.
- `signal.aborted_future()` returns a future that resolves on abort.

## Prompt behavior

```rust,no_run
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use futures::executor::block_on;
use termask::prompts::text::{TextOptions, TextPrompt};

let signal = termask::AbortSignal::new();
let prompt_signal = signal.clone();

let prompt = TextPrompt::new(TextOptions {
    render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
    accessible: None,
    initial_value: None,
    initial_user_input: None,
    validate: None,
    input: None,
    output: None,
    signal: Some(prompt_signal),
    placeholder: None,
    default_value: None,
});

thread::spawn(move || {
    thread::sleep(Duration::from_secs(2));
    signal.abort();
});

match block_on(prompt.prompt()) {
    Ok(value) => println!("Submitted: {value:?}"),
    Err(_) => println!("Cancelled by signal."),
}
```

Behavior details:

- Aborting before `prompt()`/`start()` resolves immediately as `Err(CANCEL)`.
- Aborting while `prompt()` is pending resolves as `Err(CANCEL)` and leaves the prompt in `TermaskState::Cancel`.
- Aborting after submit is ignored.
- In tests, `prompt.press_abort()` performs the same transition without a real signal.
- `add_listener` callbacks run synchronously inside `abort()`; keep them short and non-blocking.

See [`tests/prompt.rs`](../tests/prompt.rs) for abort-signal coverage.
