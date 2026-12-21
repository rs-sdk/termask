# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). `release-plz` generates release sections from conventional commits; use `### Added`, `### Changed`, `### Deprecated`, `### Removed`, `### Fixed`, and `### Security` headings under `## [Unreleased]` for manual notes.

## [2.1.0]

### Added

- Public API coverage review and prompt test coverage for `select_key`.
- Documentation guides for custom rendering, validation, headless testing, accessibility, abort signals, and async executors.
- Runnable `settings` and `prompt_events` examples.
- Manual release-verification workflow and expanded release credential checks.

### Changed

- CI now checks stable Rust on Linux, macOS, and Windows, plus an MSRV job.
- Package metadata now includes `rust-version`, `repository`, `documentation`, and `readme`.
- Minimum supported Rust version is 1.82.

## [Unreleased]

### Added

### Changed

