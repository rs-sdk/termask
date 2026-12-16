# Custom rendering

Every prompt takes a `render` callback. The callback receives a `RenderContext` and returns the complete frame for the current state as `Option<String>`:

- `Some(frame)` renders `frame`.
- `None` renders an empty frame.
- Multi-line frames are supported.
- Frames are wrapped to the output width and diffed automatically between renders.

The callback is a `'static`, `FnMut` trait object, so move owned data into it with `move` when the frame needs app state.

## `RenderContext` helpers

| Method | Purpose |
|---|---|
| `state()` | Current `TermaskState` (`initial`, `active`, `submit`, `cancel`, `error`, `validating`). |
| `error()` | Current validation error message. |
| `value()` | Current submitted value, if any. |
| `user_input()` | Current raw input text. |
| `cursor()` | Prompt cursor index (delegates to the prompt state). |
| `user_input_with_cursor()` | Input text with the cursor position visualized. |
| `accessible()` | Whether accessible mode is enabled. |
| `clear_user_input()` | Clear tracked input after this frame (used by password's `clearOnError` pattern). |
| `extra` | The concrete prompt state (`TextState`, `SelectState`, ...). |
| `shared` | Shared prompt state for advanced cases. |

## Example: render a select prompt

```rust,no_run
use futures::executor::block_on;
use termask::ansi::inverse;
use termask::prompts::select::{OptionLike, SelectOption, SelectOptions, SelectPrompt};
use termask::utils::HasDisabled;

fn main() {
    let options = vec![
        SelectOption::new("tokio"),
        SelectOption::new("smol"),
        SelectOption { disabled: true, ..SelectOption::new("async-std") },
    ];

    let prompt: SelectPrompt<&str, SelectOption<&str>> = SelectPrompt::new(SelectOptions {
        render: Box::new(|ctx| {
            let mut lines = vec!["Pick a runtime:".to_string()];
            for (index, option) in ctx.extra.options.iter().enumerate() {
                let label = option
                    .label()
                    .map(str::to_string)
                    .unwrap_or_else(|| option.value().to_string());
                let row = if option.disabled() {
                    format!("{label} (disabled)")
                } else {
                    label
                };
                lines.push(if index == ctx.cursor() {
                    format!("> {}", inverse(&row))
                } else {
                    format!("  {row}")
                });
            }
            Some(lines.join("\n"))
        }),
        options,
        initial_value: None,
        accessible: None,
        initial_user_input: None,
        validate: None,
        input: None,
        output: None,
        signal: None,
    });

    let _ = block_on(prompt.prompt());
}
```

## Tips

- Keep rendering synchronous and cheap; `prompt()` awaits input, not rendering.
- Use `ctx.state()` and `ctx.error()` to show submit/cancel/error frames.
- Use `ctx.user_input_with_cursor()` for text-like prompts instead of manually positioning a cursor block.
- Check `ctx.accessible()` before emitting cursor-position graphics or color-only cues; see the [accessibility guide](accessibility.md).
- Call `prompt.render()` or `press_resize()` in tests to force a frame without a key event.
