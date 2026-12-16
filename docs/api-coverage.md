# Public API coverage review

This table is the public-surface review for prompt types. "Dedicated tests" means an integration test file under `tests/` exercises the prompt through the public `Prompt` API (`start`, `press_*`, `prompt`, getters, and results).

| Public prompt | Module | Integration tests | Runnable examples | Documentation / status |
|---|---|---|---|---|
| `TextPrompt` | `termask::prompts::text` | `tests/text.rs` | `basic`, `default_value`, `text_validation` | Covered; placeholder/default behavior and validation are exercised. |
| `PasswordPrompt` | `termask::prompts::password` | `tests/password.rs` | `basic` | Covered; masking and clear behavior are exercised. |
| `ConfirmPrompt` | `termask::prompts::confirm` | `tests/confirm.rs` | `basic` | Covered; yes/no submission and cursor state are exercised. |
| `SelectPrompt` | `termask::prompts::select` | `tests/select.rs` | `selection` | Covered; navigation, disabled options, and initial values are exercised. |
| `MultiSelectPrompt` | `termask::prompts::multi_select` | `tests/multi_select.rs` | `selection`, `advanced` via grouped variant | Covered; toggling, select-all/invert, disabled options, and ideographic space are exercised. |
| `GroupMultiSelectPrompt` | `termask::prompts::group_multiselect` | `tests/group_multiselect.rs` | `advanced` | Covered; group headers/items and selection behavior are exercised. |
| `AutocompletePrompt` | `termask::prompts::autocomplete` | `tests/autocomplete.rs` | `autocomplete`, `autocomplete_multiselect` | Covered; static/dynamic options, filtering, completion, and multi-select are exercised. |
| `MultiLinePrompt` | `termask::prompts::multi_line` | `tests/multi_line.rs` | `advanced` | Covered; newline insertion, cursor movement, submit focus, and defaults are exercised. |
| `DatePrompt` | `termask::prompts::date` | `tests/date.rs` | `advanced` | Covered; segment editing, bounds, formats, and messages are exercised. |
| `SelectKeyPrompt` | `termask::prompts::select_key` | `tests/select_key.rs` | `selection` | Covered; key activation, case sensitivity, disabled/invalid keys, cancellation, and rendering are exercised. |
| `BasePrompt` | `termask::prompt` | `tests/prompt.rs` | `headless` pattern | Covered as the underlying engine used by embedders and tests. |

## Supporting public surfaces

| Surface | Tests / documentation | Intentional coverage note |
|---|---|---|
| `Key`, `KeyInput`, `ScriptedInput`, `PendingInput` | `tests/common/mod.rs`, `tests/utils.rs`, prompt integration tests, [headless testing guide](headless-testing.md) | `CrosstermInput` is not integration-tested against a real TTY in CI; it is a thin adapter over `crossterm` and is covered by compilation, examples, and manual terminal use. |
| `Output`, `BufferOutput`, `StdoutOutput` | `tests/common/mod.rs`, prompt integration tests, [headless testing guide](headless-testing.md) | `StdoutOutput` writes to the process terminal and is not unit-tested; `BufferOutput` covers assertions. |
| `Validate`, `sync_validate`, `async_validate`, `StandardSchema`, `StandardValidate` | `tests/prompt.rs`, [validation guide](validation.md), doctests | Validator behavior is tested through prompt submit paths and direct doctests. |
| `settings`, `update_settings`, `Action`, `is_action_key`, `is_accessible` | `src/settings.rs` unit tests, prompt integration tests, [settings example](../examples/settings.rs), [accessibility guide](accessibility.md) | Global settings are process-wide; tests avoid relying on ordering by using explicit per-prompt options where possible. |
| `AbortSignal` | `tests/prompt.rs`, [abort signals guide](abort-signals.md) | Abort behavior is covered through `prompt()` and `press_abort()`. |
| `ansi`, `wrap`, `utils` | `tests/utils.rs`, prompt rendering tests | Internal rendering helpers are covered indirectly through output-buffer assertions. |

## Exceptions

- `CrosstermInput` and `StdoutOutput` intentionally lack scripted integration tests because they require a real terminal. Use `ScriptedInput` and `BufferOutput` for automated coverage.
- `examples/spinner.rs` and `examples/progress.rs` are demonstrations built from public ANSI/output utilities, not prompt types, so they do not have prompt-state tests.
