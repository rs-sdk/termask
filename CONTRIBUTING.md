# Contributing to termask

Thanks for your interest in contributing.

## Before you start

- For bugs, please include a minimal reproduction (prompt type, code snippet, terminal, OS).
- For feature requests, describe the use case and expected behavior.
- For large changes, open an issue first so we can align on approach.

## Development setup

Requires Rust 1.82 or newer. CI runs with `--locked`, so keep `Cargo.lock` up to date when changing dependencies.

```sh
# Format
cargo fmt --all

# Lint (warnings are treated as errors in CI)
cargo clippy --all-targets --all-features -- -D warnings

# Tests
cargo test --all-features

# Build examples
cargo build --examples
```

## Pull requests

- Keep changes focused and small when possible.
- Add or update tests for behavior changes.
- Update `README.md` / examples when public API or usage changes.
- Use clear commit messages (Conventional Commits are preferred: `feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`).
- Make sure CI passes.

## Project structure

- `src/` — library code (prompt engine, prompt types, input/output, validation, utilities)
- `tests/` — integration-style prompt tests and shared harness
- `examples/` — runnable examples
- `docs/` — user guides and public API coverage review
- `CHANGELOG.md` / `RELEASE.md` — release notes policy and release checklist

## License

By contributing, you agree that your contributions will be licensed under the MIT License.
