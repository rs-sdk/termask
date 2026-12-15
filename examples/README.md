# Examples

Runnable examples for `termask`. Build them all with `cargo build --examples`.

| Example | Prompts demonstrated | Run |
|---|---|---|
| `basic.rs` | text, password, confirm | `cargo run --example basic` |
| `selection.rs` | select, multi-select, select-key | `cargo run --example selection` |
| `autocomplete.rs` | autocomplete with filtering and Tab completion | `cargo run --example autocomplete` |
| `autocomplete_multiselect.rs` | autocomplete in multi-select mode | `cargo run --example autocomplete_multiselect` |
| `default_value.rs` | text prompt with placeholder/default value | `cargo run --example default_value` |
| `text_validation.rs` | text with sync and async validation | `cargo run --example text_validation` |
| `advanced.rs` | multi-line, date, grouped multi-select | `cargo run --example advanced` |
| `spinner.rs` | custom spinner (intro/start/message/stop) | `cargo run --example spinner` |
| `progress.rs` | custom progress bar (no TTY prompt API) | `cargo run --example progress` |
| `headless.rs` | scripted input / buffered output (no TTY needed) | `cargo run --example headless` |

All interactive examples use the real terminal input/output and need a TTY.
`headless.rs` uses `ScriptedInput` and `BufferOutput` instead, so it works in
CI and can be used as a template for tests or embedded drivers.

## Keys

- `↑` / `↓` or `k` / `j` — move between options
- `Space` — toggle an option in multi-select prompts
- `a` / `i` — select all / invert selection in multi-select prompts
- `Tab` — complete a focused autocomplete value, or toggle the submit target in multi-line prompts
- `Enter` — submit
- `Ctrl+C` — cancel (resolves to `Err(CANCEL)`)

Every example uses `futures::executor::block_on` because `Prompt::prompt()` is a
single-threaded future. A `tokio` runtime with `spawn_local` works as well.
