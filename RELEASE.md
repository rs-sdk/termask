# Release guide

`termask` uses [release-plz](https://release-plz.dev) for release PRs, version bumps, changelog generation, Git tags, GitHub releases, and crates.io publishing.

## Changelog policy

- Keep a Changelog format; see [`CHANGELOG.md`](CHANGELOG.md).
- Conventional commits drive the generated release notes (`feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`, `chore:`).
- Add manual context under `## [Unreleased]` only when a change needs explanation that the commit history does not provide.
- Do not rewrite released changelog sections except to fix formatting or factual errors.

## Versioning and migration policy

- Follow Semantic Versioning.
- Breaking public API changes require a major version bump (or a minor bump while the crate is `0.x`).
- Every breaking release must include a migration note. Add `docs/migrations/v<old>-to-v<new>.md` before merging the release PR and link it from the changelog and GitHub release notes.
- Deprecations should remain functional for at least one minor release unless the security policy requires immediate removal.
- MSRV changes are called out in the changelog and release notes. The MSRV may be raised in minor or major releases; patch releases keep the existing MSRV.

## Credentials

The release workflow expects these secrets:

- `RELEASE_PLZ_TOKEN` — PAT or GitHub App token allowed to create/update release PRs. `GITHUB_TOKEN` is intentionally not used for PR creation because of repository/org policy.
- `CARGO_REGISTRY_TOKEN` — crates.io API token with permission to publish `termask`.

If crates.io trusted publishing is configured instead of a registry token, update the `release` job condition and document the OIDC setup here before relying on it. The current workflow skips publishing when `CARGO_REGISTRY_TOKEN` is absent.

## Pre-release checklist

1. Confirm `main` is green in CI: stable Rust on Linux/macOS/Windows, MSRV, tests, doctests, examples, docs, and package check.
2. Run the **Release verification** workflow manually from the Actions tab.
3. Review the generated release PR: version bump, changelog, protected breaking commits, and any migration guide.
4. Check `Cargo.toml` metadata: `version`, `rust-version`, `repository`, `documentation`, `readme`, license, and keywords.
5. Confirm `Cargo.lock` is up to date and CI used `--locked`.
6. Confirm required repository secrets are configured without printing their values.
7. Merge the release PR only after review; release-plz then creates the tag, GitHub release, and crates.io publish job.

## Release verification

Use **Actions → Release verification → Run workflow** for a manual dry-run-style check. It runs formatting, clippy, tests, doctests, examples, documentation, and `cargo package` without publishing or tagging.

For a release-plz-level dry run, use the release-plz action's `dry_run` input in a temporary workflow or local release-plz invocation with credentials supplied through the environment. Do not run `release-plz release` locally against production credentials unless you intend to publish.

## Post-release verification

- Confirm the GitHub release and tag exist and point at the release commit.
- Confirm `cargo search termask` or `cargo info termask` shows the expected version.
- Check <https://docs.rs/termask> for the new version.
- Install or run a smoke prompt from the packaged crate in a clean environment.
- Record the published version in the next development cycle's changelog if follow-up work is needed.

## Rollback and recovery

- If a published version is broken, publish a patch release as soon as possible; do not delete the tag or rewrite release history.
- If the crate must be withdrawn from new installs, run `cargo yank --vers <version>` with a crates.io token that has yank permission, then document the reason in the changelog and GitHub release.
- If release-plz partially fails, rerun the failed workflow job after fixing credentials or repository settings; release-plz is designed to resume from repository state.
- If a bad tag or GitHub release was created, prefer publishing a corrective release over deleting history. Only delete remote refs with maintainer approval.
