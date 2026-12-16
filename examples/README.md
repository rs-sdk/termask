# Examples

Runnable examples for `termask`. Build them all with `cargo build --examples`.

## Prerequisites

- Rust 1.82 or newer (the crate MSRV) and Cargo.
- A TTY for interactive examples. They read raw keyboard input and write ANSI frames to the terminal.
- No TTY is required for `headless`, `prompt_events`, or `settings`; those examples use scripted input, buffered output, or no prompt at all.

Interactive examples block until each prompt is submitted or cancelled. Press `Ctrl+C` to cancel the current prompt and return `Err(CANCEL)`.

## Examples

| Example | Source | Demonstrates | Run |
|---|---|---|---|
| `basic` | `basic.rs` | text, password, and confirm prompts in one flow | `cargo run --example basic` |
| `selection` | `selection.rs` | single-select, multi-select, and select-key prompts | `cargo run --example selection` |
| `autocomplete` | `autocomplete.rs` | autocomplete filtering and Tab completion | `cargo run --example autocomplete` |
| `autocomplete_multiselect` | `autocomplete_multiselect.rs` | autocomplete in multi-select mode | `cargo run --example autocomplete_multiselect` |
| `default_value` | `default_value.rs` | text placeholder and default-value behavior | `cargo run --example default_value` |
| `text_validation` | `text_validation.rs` | synchronous and asynchronous text validation | `cargo run --example text_validation` |
| `advanced` | `advanced.rs` | multi-line editor, date segments, and grouped multi-select | `cargo run --example advanced` |
| `spinner` | `spinner.rs` | custom spinner built with ANSI helpers (not a prompt type) | `cargo run --example spinner` |
| `progress` | `progress.rs` | custom progress bar built with ANSI helpers (not a prompt type) | `cargo run --example progress` |
| `headless` | `headless.rs` | `ScriptedInput` + `BufferOutput` prompt driving | `cargo run --example headless` |
| `prompt_events` | `prompt_events.rs` | subscribing to prompt events with scripted input | `cargo run --example prompt_events` |
| `settings` | `settings.rs` | global aliases, messages, guide mode, and accessibility settings | `cargo run --example settings` |

## Input behavior

- `↑` / `↓` or `k` / `j` — move between options when the prompt supports navigation.
- `Space` — toggle an option in multi-select prompts.
- `a` / `i` — select all / invert selection in multi-select prompts.
- `Tab` — complete a focused autocomplete value or toggle submit focus in multi-line prompts.
- `Enter` — submit the current prompt.
- `Ctrl+C` or `Escape` — cancel (resolves to `Err(CANCEL)`).

Every prompt example uses `futures::executor::block_on` because `Prompt::prompt()` is a single-threaded `!Send` future. A Tokio `LocalSet` with `spawn_local` works as well; see [the async executor guide](../docs/async-executors.md).
