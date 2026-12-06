## Summary
<!-- Concise explanation of what this change does and why it was made. -->

## Changes Made
-

## Related Decisions / ADRs
<!-- Link any created or updated ADR under docs/decisions/ (or write N/A). -->
- ADR:

## Verification & Testing
<!-- Record exact commands executed, pass/fail outcomes, and physical hardware status if applicable. -->
- [ ] `df -h` checked before and after downloads/builds (low-storage dev environment discipline)
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets --all-features -- -D warnings`
- [ ] `xvfb-run --auto-servernum cargo test --all` (or `cargo test --all` on Windows)
- [ ] `python3 ./scripts/validate-icons.py` (if UI/branding assets touched)
- [ ] Focused test suite: `cargo test --test <name>`

## Global PR Rules Checklist
- [ ] **Branching:** Changes are on a dedicated branch off `main` (never committed directly to `main`)
- [ ] **Changelog:** Updated [`CHANGELOG.md`](../CHANGELOG.md) under `[Unreleased]` (or target release section) **before merging to `main`**
- [ ] **Planning Hygiene:** Confirmed zero `.planning/` files are staged or tracked (`git status` / `git ls-files .planning`)
- [ ] **Safety & Architecture:** Preserved unprivileged GUI boundary, fail-closed board validation, and honest `None`/`Unavailable` telemetry
- [ ] **No Unrequested Bloat:** No unnecessary dependencies, generated build output, or unverified hardware claims added
