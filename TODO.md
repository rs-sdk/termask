# Improvement TODO

## 1. Prompt Test Coverage

- [x] Add a dedicated integration test file for `select_key`.
- [x] Cover key activation, disabled/invalid keys, cancellation, and rendering.
- [x] Add a public-surface coverage check or review table for prompt types, examples, tests, and documentation.
- [x] Document any public API intentionally lacking integration-test coverage.

**Done when:** Every public prompt type has dedicated test coverage or an explicit documented exception.

## 2. CI Hardening

- [x] Add an operating-system matrix for Linux, macOS, and Windows.
- [x] Add a stable-Rust validation job.
- [x] Define and add a minimum-supported-Rust-version (MSRV) job.
- [x] Verify formatting, linting, tests, doctests, examples, and docs consistently across supported platforms.
- [x] Add a crates.io package build/packaging check.

**Done when:** CI validates all supported platforms and Rust/toolchain policies.

## 3. Documentation

- [x] Add a custom-rendering guide.
- [x] Add a validation guide covering sync, async, and Standard Schema validators.
- [x] Add a headless-testing guide using `ScriptedInput` and `BufferOutput`.
- [x] Add an accessibility guide.
- [x] Add an abort-signals guide.
- [x] Add an async-executor guide covering `block_on` and `spawn_local`.
- [x] Add copyable examples for settings and prompt event handling.
- [x] Improve `examples/README.md` with prerequisites, input behavior, and source-file purpose.
- [x] Increase doctest coverage for the main public API workflows.

**Done when:** New users can complete text, validation, accessibility, and headless prompt flows without reading source code.

## 4. Package Metadata

- [x] Add `rust-version` to `Cargo.toml`.
- [x] Add `repository`, `documentation`, and `readme` metadata.
- [x] Document supported platforms in `README.md`.
- [x] Document the MSRV and update policy in `README.md` or `CONTRIBUTING.md`.

**Done when:** Package metadata and support policy are consistent and discoverable.

## 5. Release Readiness

- [x] Add a concise CHANGELOG or release-notes policy.
- [x] Add public API migration guidance for breaking releases.
- [x] Document a release verification checklist.
- [x] Add a release dry-run or manually triggered release verification workflow.
- [x] Document required release secrets (`RELEASE_PLZ_TOKEN`, `CARGO_REGISTRY_TOKEN`) and add a workflow check that skips release jobs when they are absent.
- [ ] Verify the configured secrets are valid and have the required permissions (release-plz PR creation; crates.io publish/yank). Requires a maintainer to confirm in repository settings or via a release-verification run.

**Done when:** Releases are repeatable, reviewable, and rollback or recovery steps are documented.
