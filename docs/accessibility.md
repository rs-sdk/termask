# Accessibility

`termask` exposes an accessibility mode but does not choose a separate render tree for you. Your render callback should inspect `ctx.accessible()` and return a plain, linear frame when it is enabled.

## Resolution order

`accessible` is resolved in this order:

1. The prompt option `accessible: Some(bool)`.
2. `termask::settings::update_settings(TermaskSettings { accessible: Some(bool), .. })`.
3. The `ACCESSIBLE` environment variable: any non-empty value except `0` and `false` enables it.

Check the resolved value with `prompt.accessible()` or `ctx.accessible()` inside render.

## Example

```rust,no_run
use futures::executor::block_on;
use termask::prompts::text::{TextOptions, TextPrompt};

let prompt = TextPrompt::new(TextOptions {
    render: Box::new(|ctx| {
        if ctx.accessible() {
            // Plain text is easier for screen readers: no inverse video,
            // cursor blocks, spinners, or color-only state.
            Some(format!("Name: {}\nError: {}", ctx.user_input(), ctx.error()))
        } else {
            Some(format!("Name: {}", ctx.user_input_with_cursor()))
        }
    }),
    accessible: None, // falls back to settings, then ACCESSIBLE
    initial_value: None,
    initial_user_input: None,
    validate: None,
    input: None,
    output: None,
    signal: None,
    placeholder: None,
    default_value: None,
});

let _ = block_on(prompt.prompt());
```

## Guidelines

- Prefer text labels over symbols that only make sense visually.
- Include `ctx.error()` in accessible frames; do not rely on color alone.
- Keep keyboard navigation unchanged; accessibility mode changes presentation, not input semantics.
- For option prompts, render the full option list as text rather than relying on a moving terminal cursor.
- Test accessible rendering with `BufferOutput` by setting `accessible: Some(true)` or configuring global settings before constructing the prompt.
