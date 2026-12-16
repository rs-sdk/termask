# Headless testing

`termask` prompts can run without a TTY. Use `ScriptedInput` to queue input events and `BufferOutput` to inspect rendered frames.

## Scripted prompt

```rust,no_run
use std::sync::Arc;

use futures::executor::block_on;
use termask::key::{Key, ScriptedInput};
use termask::output::BufferOutput;
use termask::prompts::text::{TextOptions, TextPrompt};

fn main() {
    let input = Arc::new(ScriptedInput::new());
    let output = Arc::new(BufferOutput::new());

    for ch in "Ada".chars() {
        input.push_key(Key::ch(ch));
    }
    input.push_key(Key::named("return"));
    input.end();

    let prompt = TextPrompt::new(TextOptions {
        render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
        accessible: None,
        initial_value: None,
        initial_user_input: None,
        validate: None,
        input: Some(input),
        output: Some(output.clone()),
        signal: None,
        placeholder: None,
        default_value: None,
    });

    let result = block_on(prompt.prompt());
    assert_eq!(result, Ok(Some("Ada".to_string())));
    assert!(!output.buffer().is_empty());
}
```

`ScriptedInput` methods:

- `push_key(Key)` queues one key event.
- `push(InputEvent)` queues key, resize, end, or closed events.
- `end()` ends the input stream after queued events are consumed.

`BufferOutput` methods:

- `buffer()` returns every written chunk.
- `text()` returns the concatenated output.
- `last()` returns the most recent chunk.
- `clear()` resets the recording.
- `columns`, `rows`, and `is_tty` simulate terminal properties.

## Manual driving

For unit-style tests that do not need the async event loop, use `PendingInput` plus the synchronous `press_*` API:

```rust,no_run
use futures::executor::block_on;
use termask::key::PendingInput;
use termask::output::BufferOutput;
use termask::prompts::text::{TextOptions, TextPrompt};

# fn demo(input: std::sync::Arc<PendingInput>, output: std::sync::Arc<BufferOutput>) {
let prompt = TextPrompt::new(TextOptions {
    render: Box::new(|ctx| Some(format!("Name: {}", ctx.user_input_with_cursor()))),
    accessible: None,
    initial_value: None,
    initial_user_input: None,
    validate: None,
    input: Some(input),
    output: Some(output),
    signal: None,
    placeholder: None,
    default_value: None,
});

prompt.start();
block_on(prompt.press_char('A'));
block_on(prompt.press_char('d'));
block_on(prompt.press_char('a'));
block_on(prompt.press(None, Some("return")));
assert_eq!(prompt.take_result(), Some(Ok(Some("Ada".to_string()))));
# }
```

Available drivers:

- `press_key(Key)` — full key payload including modifiers/sequences.
- `press(char, name)` — char/name pair.
- `press_char(char)` — printable character shortcut.
- `press_resize()` — rerender as if the terminal resized.
- `press_end()` — simulate input EOF.
- `press_abort()` — simulate the abort signal.
- `drive_pending_validation()` — complete a pending async validator in tests.

The complete working example is [`examples/headless.rs`](../examples/headless.rs), and [`examples/prompt_events.rs`](../examples/prompt_events.rs) shows event subscription with scripted input.
