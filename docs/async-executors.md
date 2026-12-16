# Async executors

`Prompt::prompt()` is asynchronous but intentionally `!Send`: prompt state uses `RefCell`, and render callbacks are arbitrary `FnMut` closures that may not be `Send`. Run it on a single-threaded executor or inside a task-local context.

## `futures::executor::block_on`

The simplest option for CLIs and examples:

```rust,no_run
use futures::executor::block_on;
use termask::prompts::text::{TextOptions, TextPrompt};

let prompt = TextPrompt::new(TextOptions {
    render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
    accessible: None,
    initial_value: None,
    initial_user_input: None,
    validate: None,
    input: None,
    output: None,
    signal: None,
    placeholder: None,
    default_value: None,
});

let result = block_on(prompt.prompt());
```

## Tokio `spawn_local`

With Tokio, keep prompt work on the thread that owns the `LocalSet`:

```rust,no_run
use termask::prompts::text::{TextOptions, TextPrompt};

# async fn demo() {
let local = tokio::task::LocalSet::new();
let result = local
    .run_until(async {
        let prompt = TextPrompt::new(TextOptions {
            render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
            accessible: None,
            initial_value: None,
            initial_user_input: None,
            validate: None,
            input: None,
            output: None,
            signal: None,
            placeholder: None,
            default_value: None,
        });
        tokio::task::spawn_local(async move { prompt.prompt().await })
            .await
            .expect("prompt task panicked")
    })
    .await;
# }
```

`spawn_local` is appropriate because the prompt future is `!Send`. Do not move a prompt future to `tokio::spawn` or another `Send`-requiring executor.

## Other executors

Any executor that can poll a `!Send` future on one thread works, including `futures::executor::LocalPool` and `async-std`'s local task facilities. The important constraint is that the prompt and its render callback remain on the same thread for the lifetime of `prompt()`.
