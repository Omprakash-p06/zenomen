# Contributing to ZenOmen

Thank you for contributing to **ZenOmen**! To protect hardware safety, user privacy, and our strict resource budget (`<=80 MB` peak GUI working set with the window open, far less tray-resident; see `docs/RESOURCE-BUDGET.md`), all contributions and Pull Requests follow the global rules below.

---

## 1. Global Pull Request & Branching Rules

1. **Never Commit Directly to `main`:**
   - Always branch from `main` (e.g., `feat/...`, `fix/...`, `docs/...`, `release/vX.Y.Z`).
2. **Pull Request & Review Required Before Merging:**
   - All changes to `main` must arrive via a Pull Request using [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md).
   - Both Linux (`ubuntu-22.04`) and Windows (`windows-latest`) CI quality gates must pass before merge.
3. **Mandatory `CHANGELOG.md` Update Before Merge:**
   - Every PR targeting `main` **must** document its changes in [`CHANGELOG.md`](CHANGELOG.md) under `[Unreleased]` (or promote `[Unreleased]` to `[X.Y.Z]` on release PRs) **prior to merging**.
4. **Never Track `.planning/` in Git:**
   - `.planning/` is strictly local and gitignored in [`.gitignore`](.gitignore) so `git pull` never overwrites local planning notes. Never force-add (`git add -f`) `.planning/` files.
5. **Architecture Decision Records (ADRs):**
   - Any architectural, IPC security, packaging, or hardware-protocol change must include or update an ADR in [`docs/decisions/`](docs/decisions/README.md).
6. **Low-Storage Environment Discipline:**
   - Check available disk space (`df -h`) before and after downloading tools/plugins or running Cargo/packaging builds, and clean `target/` or `dist/` caches when needed.

---

## 2. Engineering & Hardware Safety Rules

- **Privilege Separation:** `zenomen` runs strictly unprivileged; all firmware/sysfs mutations live in `zenomen-hw`.
- **Fail-Closed Board Validation:** Never grant write authorization on Windows from a Board ID alone. Both Board ID and BIOS version must pass [`docs/testing/HP_BOARD_VALIDATION.md`](docs/testing/HP_BOARD_VALIDATION.md). Never emit `0x2E {0,0}` on `8A3D/F.22`.
- **Read-Back Verification & Honest Telemetry:** Verify every write via read-back; represent missing or unreadable sensors as `None`/`Unavailable`, never `0`.
- **Slint Design System:** Adhere to `ui/theme/` tokens and the 4 px layout grid.

---

## 3. Pre-PR Verification Gates

```bash
df -h
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
xvfb-run --auto-servernum cargo test --all
python3 ./scripts/validate-icons.py
```

On Windows, run `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test --all` (which executes the 135 Windows-gated integration tests in `tests/windows_service_tests.rs` and `tests/windows_telemetry_tests.rs`).
