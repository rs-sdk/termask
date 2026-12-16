# termask

> Interactive terminal prompts for Rust — with keyboard navigation, validation, and accessible rendering.

![Rust](https://img.shields.io/badge/rust-2021%20edition-orange)
![License](https://img.shields.io/badge/license-MIT-blue)
![Prompts](https://img.shields.io/badge/prompts-10-6aa84f)
![MSRV](https://img.shields.io/badge/MSRV-1.82-blue)
[![CI](https://github.com/rs-sdk/termask/actions/workflows/ci.yml/badge.svg)](https://github.com/rs-sdk/termask/actions/workflows/ci.yml)

`termask` is a low-level prompt toolkit for building terminal forms and input flows. It gives you a render-driven prompt engine, typed prompt state, and scripted input/output doubles for tests.

## At a glance

| Prompt | Purpose | Key type |
|---|---|---|
| `text` | Single-line text input | `String` |
| `password` | Masked secret input | `String` |
| `confirm` | Yes / no choice | `bool` |
| `select` | Pick one option | `V` |
| `multi_select` | Pick many options | `Vec<V>` |
| `group_multiselect` | Pick many options across groups | `Vec<V>` |
| `autocomplete` | Filter/select from options (single or multi) | `AutoValue<V>` |
| `select_key` | Pick by pressing a key | `V` |
| `multi_line` | Multi-line text editor | `String` |
| `date` | Segmented date entry (`Y/M/D`) | `chrono::NaiveDate` |

## Highlights

- **Async prompt loop** — `prompt().await` resolves to `Ok(Some(value))`, `Ok(None)`, or `Err(CANCEL)`.
- **Render-driven UI** — you control the frame; termask handles diffing, cursor restore, and redraws.
- **Validation** — sync and async validators via the `Validate` trait (`sync_validate` / `async_validate`).
- **Keyboard-first** — arrows, tab, space, enter, ctrl+c; configurable action aliases via `settings`.
- **Accessible mode** — text fallback rendering when accessibility mode is enabled.
- **Testable by design** — `ScriptedInput` + `BufferOutput` let you drive prompts headlessly.

## Quick start

```rust,no_run
use futures::executor::block_on;
use termask::prompts::text::{TextOptions, TextPrompt};

fn main() {
    let prompt = TextPrompt::new(TextOptions {
        render: Box::new(|ctx| Some(format!("What is your name? {}", ctx.user_input_with_cursor()))),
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

    match block_on(prompt.prompt()) {
        Ok(Some(value)) => println!("Hello, {value}!"),
        Ok(None) => println!("Empty submit"),
        Err(_) => println!("Cancelled"),
    }
}
```

> `prompt()` is `!Send` (single-threaded). Use `futures::executor::block_on`, `tokio::task::spawn_local`, or another single-threaded executor.

## Result model

```text
Ok(Some(value))  -> submitted with a value
Ok(None)         -> submitted empty / no value
Err(CANCEL)      -> cancelled (Ctrl+C / abort)
```

For scripted/test usage, prompts also expose `start()`, `press_key(...)`, `press(...)`, `press_char(...)`, `press_resize()`, `press_end()`, and `press_abort()`.

## Examples

Runnable examples live in [`examples/`](examples/README.md):

| Example | What it shows | Run |
|---|---|---|
| `basic` | text, password, confirm flow | `cargo run --example basic` |
| `selection` | select, multi-select, select-key | `cargo run --example selection` |
| `autocomplete` | filter + Tab completion | `cargo run --example autocomplete` |
| `autocomplete_multiselect` | autocomplete in multi-select mode | `cargo run --example autocomplete_multiselect` |
| `default_value` | placeholder/default value behavior | `cargo run --example default_value` |
| `text_validation` | sync + async validation | `cargo run --example text_validation` |
| `advanced` | multi-line, date, grouped multi-select | `cargo run --example advanced` |
| `spinner` | custom spinner (intro/start/message/stop) | `cargo run --example spinner` |
| `progress` | custom progress bar | `cargo run --example progress` |
| `headless` | scripted input, no TTY required | `cargo run --example headless` |
| `prompt_events` | prompt event subscription, headless | `cargo run --example prompt_events` |
| `settings` | global settings and aliases | `cargo run --example settings` |

## Guides

- [Custom rendering](docs/custom-rendering.md)
- [Validation](docs/validation.md) — sync, async, and Standard Schema validators
- [Headless testing](docs/headless-testing.md) — `ScriptedInput` and `BufferOutput`
- [Accessibility](docs/accessibility.md)
- [Abort signals](docs/abort-signals.md)
- [Async executors](docs/async-executors.md) — `block_on` and `spawn_local`
- [Public API coverage](docs/api-coverage.md)

## Architecture

```text
┌────────────────────────────┐
│        Prompt<T, S>        │  render loop + key handling + diffing
├────────────────────────────┤
│ Shared<T>   │   S: State   │  shared core + per-prompt state/hooks
├─────────────┼──────────────┤
│ KeyInput    │   Output     │  terminal/scripted input + real/buffer output
└─────────────┴──────────────┘
```

Core modules:

- `prompts::*` — concrete prompt types (`text`, `password`, `confirm`, `select`, `multi_select`, `group_multiselect`, `autocomplete`, `multi_line`, `date`, `select_key`).
- `prompt` — base `Prompt` engine, render context, events, and lifecycle.
- `key` — `Key`, `KeyInput`, `CrosstermInput`, `PendingInput`, `ScriptedInput`.
- `output` — `Output`, `StdoutOutput`, `BufferOutput`.
- `validation` — `Validate`, `sync_validate`, `async_validate`.
- `settings` — global settings/action aliases.
- `signal` — `AbortSignal`.
- `ansi` / `wrap` / `utils` — rendering and terminal helpers.

## Supported platforms and MSRV

`termask` supports Linux, macOS, and Windows on ANSI-compatible terminals. CI runs formatting, linting, tests, doctests, examples, and documentation builds on all three operating systems.

The minimum supported Rust version is **1.82**. The MSRV may be raised in minor or major releases and will be noted in the changelog and release notes; patch releases keep the existing MSRV. If you need a newer Rust version, check the crate's `rust-version` field or the [release notes](CHANGELOG.md).

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --examples
```

See [RELEASE.md](RELEASE.md) for the release checklist, changelog policy, migration guidance, and rollback steps.

## License

MIT © KhulnaSoft, Ltd.
