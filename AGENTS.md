# ZenOmen Agent Instructions

These are the canonical repository rules for Codex, Claude Code (`CLAUDE.md`), Gemini CLI (`GEMINI.md`), and any agent or contributor working in **ZenOmen**. Native agent files mirror this document to guarantee uniform engineering, hardware-safety, storage, and Pull Request standards across all tools.

---

## 1. Establish Project and Task Context

- Before acting, read [`README.md`](README.md), [`CHANGELOG.md`](CHANGELOG.md), [`docs/decisions/README.md`](docs/decisions/README.md), and the relevant documents under [`docs/architecture/`](docs/architecture/), [`docs/hardware/`](docs/hardware/), [`docs/installation/`](docs/installation/), [`docs/release/`](docs/release/), and [`docs/testing/`](docs/testing/).
- **Local-only `.planning/` policy:** `.planning/` is strictly excluded from git tracking in [`.gitignore`](.gitignore) so `git pull` never overwrites or deletes local planning files. Treat `.planning/` as local scratch context only — never depend on it as shared repository state and never stage or commit files inside `.planning/`.
- Treat documentation and plans as guidance, not proof that code exists. Inspect the actual source (`src/`, `ui/`, `tests/`, `packaging/`, `Cargo.toml`) before editing, and ask only when requirements or firmware contracts are genuinely ambiguous.
- State a narrow goal and identify affected crates/modules, IPC contracts (`com.zenomen.Hardware1` D-Bus on Linux, `\\.\pipe\ZenOmen.Hardware.v1` Named Pipe on Windows), board validation gates, configuration schemas, and side effects before modifying code.

---

## 2. Graphicle and Impact Review Before Code Changes

Before changing unfamiliar code, synchronize and inspect the project code graph using Graphicle when available:

1. **Sync repository state:** Run `graphicle sync` (or `graphicle sync --quiet` / `--background`) to ensure on-disk Rust symbols and imports are indexed.
2. **Inspect project status:** Run `graphicle status` to verify graph generation, file coverage, and agent connectivity.
3. **Assess symbol provenance and caller/callee context:**
   - Run `graphicle graph explain "<symbol>"` (or `--all`) to inspect definitions and relationships.
   - Run `graphicle graph affected "<symbol>"` (`--depth N`, `--relation R`) to analyze downstream callers and blast radius.
   - Run `graphicle graph path "<source>" "<target>"` (`--directed` / `--undirected`) to trace dependency paths.
4. **Extract targeted context:**
   - Run `graphicle context "<question>"` to extract cited file/line evidence without invoking an LLM.
   - Run `graphicle graph query "<question>"` (`--budget N`, `--depth N`, `--seed <node/path>`) for scoped traversal.
   - Run `graphicle graph god-nodes` (`--top N`) before altering central modules such as `AppState`, `AppBridge`, `HardwareProvider`, or `HpWmiConnection`.

- Treat Graphicle as static relationship evidence, not a complete runtime call graph. Cross-check callers, platform `#[cfg(...)]` boundaries, GPUI views/actions, and tests with `rg` / direct file reads.
- If Graphicle is unavailable, unbuilt, or stale, state that limitation explicitly and proceed with direct source search and reading; never present a failed or stale query as complete coverage.

---

## 3. Storage Space & Low-Disk-Space Discipline (Mandatory)

The development environment has **limited available disk space** (e.g., `< 10 GB` free on the root NVMe volume). Every tool download, dependency resolution, and build artifact consumes substantial space quickly (Rust intermediate artifacts can exceed several gigabytes if unmanaged).

- **Always run `df -h` before and after** every plugin/tool download (`cargo install`, `dotnet tool`, `apt install`, `appimagetool`), every `cargo build` / `cargo test` / `cargo packager` run, and every packaging step.
- Monitor artifact directory sizes with `du -sh target/ dist/ 2>/dev/null || true`.
- Preserve `[profile.dev]` and `[profile.test]` settings in [`Cargo.toml`](Cargo.toml) (`debug = 0`, `incremental = false`) so `target/` does not balloon past disk limits.
- When only working on the privileged daemon or non-UI code, build with `--no-default-features --bin zenomen-hw` to avoid compiling GPUI unnecessarily.
- Clean up stale caches (`cargo clean` or pruning old `dist/` archives) whenever free disk space becomes constrained, and never leave large temporary archives or uncompressed debug artifacts behind.

---

## 4. Global Git Branching, PR, Changelog & Review Rules

These Pull Request and branching rules apply **globally across the entire ZenOmen repository**:

1. **Never Commit Directly to `main`:**
   - Always work on a dedicated topic or release branch created from `main` (e.g., `feat/<topic>`, `fix/<topic>`, `docs/<topic>`, `release/vX.Y.Z`).
2. **Pull Request & Comprehensive Review Required:**
   - Never merge any branch into `main` without opening a Pull Request using [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md).
   - Every PR requires a complete diff review, specification/safety verification, and passing CI gates on both Linux (`ubuntu-22.04`) and Windows (`windows-latest`).
3. **Mandatory `CHANGELOG.md` Update Before Merging PRs:**
   - Every PR targeting `main` **must** update [`CHANGELOG.md`](CHANGELOG.md) under `[Unreleased]` (or promote `[Unreleased]` to `[X.Y.Z] - YYYY-MM-DD` for release PRs) **before the PR is merged into `main`**.
4. **Strict `.planning/` Exclusion & `git pull` Protection:**
   - Never commit or force-add (`git add -f`) anything under `.planning/`.
   - Keep `.planning/` listed in [`.gitignore`](.gitignore) so `git pull`, `git merge`, and branch checkouts never modify, overwrite, or delete local `.planning/` folders. Verify `git ls-files .planning` stays empty before pushing.
5. **Architecture Decision Records (`docs/decisions/`):**
   - Author or update an ADR in [`docs/decisions/`](docs/decisions/README.md) whenever modifying privilege boundaries, IPC protocols, firmware/board safety rules, UI toolkits, or release packaging architecture.
6. **Safe Git Hygiene:**
   - Never commit credentials, personal logs, exported user diagnostics, or build outputs (`target/`, unrequested `dist/` binaries).
   - Never run destructive Git commands (`reset --hard`, `clean -fd`, force-push to `main`) unless explicitly instructed and target files are verified.

---

## 5. ZenOmen Engineering & Hardware Safety Constraints

- **Rust Toolchain & Target Separation:**
  - Rust edition 2024 (`1.85+` toolchain). Do not leak OS-specific crates across targets: keep `zbus`/`libc` under `[target.'cfg(target_os = "linux")'.dependencies]` and `windows-sys`/`winres` under `[target.'cfg(windows)'.dependencies]` in [`Cargo.toml`](Cargo.toml).
- **Strict Privilege Separation:**
  - `zenomen` (GUI) runs strictly as an unprivileged desktop user. It must never invoke `sudo`, elevate UAC at runtime, or perform raw sysfs/WMI hardware writes.
  - `zenomen-hw` owns all hardware mutations behind Polkit (`com.zenomen.hardware.control` over D-Bus on Linux) or an SDDL-restricted Named Pipe (`\\.\pipe\ZenOmen.Hardware.v1` with `WTSGetActiveConsoleSessionId()` verification on Windows).
- **Fail-Closed Board Authorization & EC Safety:**
  - Never authorize Windows firmware writes from a Board ID alone. Require both matching Board ID and BIOS version validation in [`src/service/windows/profiles.rs`](src/service/windows/profiles.rs) and [`authorization.rs`](src/service/windows/authorization.rs) per [`docs/testing/HP_BOARD_VALIDATION.md`](docs/testing/HP_BOARD_VALIDATION.md).
  - **Board `8A3D / F.22` invariant:** Never issue Victus S opcode `0x2E {0,0}` during auto-fan restoration (stalls EC at 0 RPM). Always use the validated 3-step sequence (`0x27=0` -> `0x10=120` -> `0x1A`).
  - Always perform read-back verification (`write_and_verify` on Linux; pre/post WMI readback on Windows). Where EC register readback is unavailable (thermal profile `0x95` on `8A3D`), honestly report *"Accepted, unverified"*.
- **Honest Telemetry & Single-Writer UI State:**
  - Missing or unreadable sensors must return `None` / `"Unavailable"`, never synthesized zeros (`0 RPM`, `0°C`, `0 MB`).
  - UI mutations flow strictly unidirectionally: GPUI action/click $\to$ `AppCommand` $\to$ `worker.rs` (`InFlightGuard`) $\to$ `AppEvent` $\to$ `AppState::apply` $\to$ `src/ui/entities.rs` (`ShellEntity` / `TelemetryEntity` / `HardwareControlEntity`).
- **GPUI Design System & Resource Budgets:**
  - Respect [`src/ui/theme/`](src/ui/theme/) tokens (`bg.canvas #0E1015`, `bg.sidebar #12151C`, `bg.surface #161A23`, `bg.elevated #1D222E`, `accent.primary #6366F1`, `accent.gold #D4A853`) and 4 px / 8 px spacing grid (`Spacing`).
  - Uphold `<= 80 MB` peak GUI working set with the window open (GPUI renderer baseline; the tray-resident window is torn down and trimmed — see [`docs/RESOURCE-BUDGET.md`](docs/RESOURCE-BUDGET.md)), `<= 0.1%` idle CPU, and `<= 15 MB` hardware daemon RSS.
- **Packaging & Asset Pipeline:**
  - Generate icons solely from the canonical 1024×1024 vector SVG (`data/icons/zenomen.svg`) via `scripts/branding/generate-branding.py`; never chain-downsample PNGs.
  - Maintain WiX Toolset pinned at `4.0.6` (MS-RL license) in `.github/workflows/release.yml` using `packaging/windows/wix/ZenOmen.wxs` and keep Linux/Windows release artifacts strictly isolated.
  - **Release Signing (Mandatory):** Ensure `ZENOMEN_RELEASE_SIGNING_KEY` (Ed25519 private key) is configured in GitHub Actions Secrets before tagging a release so `.github/workflows/release.yml` signs `SHA256SUMS` into `SHA256SUMS.sig` (verified by `src/update/linux.rs` against the embedded Ed25519 public key); never commit private keys to the repository.

---

## 6. Complete Test Suite & Verification Reference (326 Tests)

ZenOmen contains **326 automated tests**: **84 unit tests** in `src/` and **242 integration tests** across **19 suites** in `tests/`. All local and CI verification gates must pass before merging any PR.

### 6.1 Integration Test Suites (`tests/` — 242 Tests Total)

| Test Suite File | Count | OS Scope | What It Defines & Verifies |
|---|---:|---|---|
| [`tests/benchmark_tests.rs`](tests/benchmark_tests.rs) | 5 | Cross-platform | RSS/memory instrumentation, headless worker sampling, CPU delta math, visibility-gated pause/resume, prompt shutdown |
| [`tests/config_tests.rs`](tests/config_tests.rs) | 6 | Cross-platform | Default TOML config values, round-trip persistence, atomic temp-file writes, polling interval clamping, corrupt config backup recovery, missing file defaults |
| [`tests/degradation_tests.rs`](tests/degradation_tests.rs) | 8 | Cross-platform | Graceful degradation when fan hwmon, `pwm1_enable`, CPU temp sensors, `nvidia-smi`, RGB sysfs, or `zenomen-hw` service are absent; unauthorized fan write refusal; corrupt config recovery |
| [`tests/desktop_integration_tests.rs`](tests/desktop_integration_tests.rs) | 12 | Cross-platform | XDG autostart toggle & preservation of custom lines, D-Bus single-instance dispatch, StatusNotifierItem & DBusMenu layout/events, icon asset validation, GitHub releases URL safety, Windows path/autostart escaping |
| [`tests/diagnostics_tests.rs`](tests/diagnostics_tests.rs) | 2 | Cross-platform | `DiagnosticsReport` collection against mock sysfs roots and live host safety (zero panics) |
| [`tests/fan_control_tests.rs`](tests/fan_control_tests.rs) | 5 | Cross-platform | Fan mode state transitions, in-flight `pending-fan-mode` tracking, failed verification clearing, service status transitions, offline daemon handling |
| [`tests/hardware_service_tests.rs`](tests/hardware_service_tests.rs) | 14 | Cross-platform | `FanMode` parsing, `write_and_verify` retry/mismatch/IO errors, mock backend fan/power mutations, combined presets (full & partial success), 8A3D auto-restore thermal-profile re-arm and tachometer verification, polkit/dbus/systemd/desktop asset existence |
| [`tests/linux_gpu_tests.rs`](tests/linux_gpu_tests.rs) | 7 | `target_os = "linux"` | DRM `card*` primary filtering, dynamic DRM multi-GPU enumeration, `nvidia-smi` CSV parsing, async `NvidiaSampler` caching, missing/failing tool handling, 3-second stale sample expiration |
| [`tests/linux_procfs_tests.rs`](tests/linux_procfs_tests.rs) | 4 | `target_os = "linux"` | `/proc/stat` jiffies delta calculation, `/proc/meminfo` `MemAvailable` math, `/proc/cpuinfo` model extraction, live `LinuxHardwareProvider` sampling |
| [`tests/logging_tests.rs`](tests/logging_tests.rs) | 1 | `not(target_os = "windows")` | Non-blocking rotating file log delivery and double-init idempotency |
| [`tests/mock_hardware_tests.rs`](tests/mock_hardware_tests.rs) | 3 | Cross-platform | `MockHardware` `nominal`, `zero`, and `gap` scenarios (`None` periodic gaps) |
| [`tests/packaging_tests.rs`](tests/packaging_tests.rs) | 5 | Cross-platform | Embedded system integration assets match disk files, non-root privilege refusal, mock prefix install/uninstall, atomic write helper, `Cargo.toml` `.deb` file mappings |
| [`tests/power_preset_tests.rs`](tests/power_preset_tests.rs) | 6 | Cross-platform | Dynamic ACPI power profile enumeration/switching, combined preset orchestration, honest partial-success reporting, missing interface error handling, diagnostics service inclusion |
| [`tests/profile_orchestrator_tests.rs`](tests/profile_orchestrator_tests.rs) | 5 | Cross-platform | Preset target resolution (defaults, custom config, invalid inputs), Windows display refresh rate probe/wrapper |
| [`tests/rgb_tests.rs`](tests/rgb_tests.rs) | 9 | Cross-platform | Strict hex color validation, built-in RGB presets, unsupported animation field tracking, non-destructive OpenOMEN migration, 4-zone/legacy/kernel-patch discovery & verified writes |
| [`tests/sensor_registry_tests.rs`](tests/sensor_registry_tests.rs) | 11 | Cross-platform | CPU temperature priority (`k10temp` > `coretemp` > `acpitz`), missing sensor honesty, HP-WMI vs generic hwmon fan PWM isolation, measured battery presence, live host sensor init |
| [`tests/telemetry_history_tests.rs`](tests/telemetry_history_tests.rs) | 5 | Cross-platform | Rolling 120-sample ring-buffer eviction, dynamic capacity resizing for time window changes, SVG path breaks (`M` command) across `None` gaps, 3-series chart generation |
| [`tests/windows_service_tests.rs`](tests/windows_service_tests.rs) | 127 | `target_os = "windows"` | Named Pipe framing & 64 KB cap, SDDL/console session authorization, `BoardProfile` & `BoardValidation` gates, `FakeWmiAdapter` HP WMI opcodes (`0x2D`, `0x27`, `0x10`, `0x1A`), `8A3D/F.22` prohibition of `0x2E {0,0}`, 10-state fan & power validation runbook evaluators |
| [`tests/windows_telemetry_tests.rs`](tests/windows_telemetry_tests.rs) | 8 | `target_os = "windows"` | Win32 `FILETIME` CPU delta calculation, zero-delta `None` return, `GlobalMemoryStatusEx` RAM math, `GetSystemPowerStatus` battery parsing, DXGI GPU vendor recognition & VRAM sampling, sensor readings |

### 6.2 Co-Located Unit Tests (`src/` — 84 Tests Total)

| Module File | Count | Scope Covered |
|---|---:|---|
| [`src/core/state.rs`](src/core/state.rs) | 10 | Subsystem counts, initial waiting state, degraded detection, partial vs full samples, navigation, errors |
| [`src/core/telemetry.rs`](src/core/telemetry.rs) | 6 | Rolling eviction, empty/partial `<2` samples, valid SVG paths, `None`/`NaN`/`Inf` gap breaks, dynamic capacity resize |
| [`src/core/worker.rs`](src/core/worker.rs) | 2 | Re-entrant mutation rejection while in-flight, `InFlightGuard` persistence across caller timeouts |
| [`src/service/polkit.rs`](src/service/polkit.rs) | 1 | Polkit `CheckAuthorization` response D-Bus tuple signature |
| [`src/service/protocol.rs`](src/service/protocol.rs) | 6 | Binary frame round-trips, typed `RgbProfile` serialization, error carriage, oversized/truncated/bad-version/zero-ID rejection |
| [`src/service/windows/hp_wmi.rs`](src/service/windows/hp_wmi.rs) | 20 | WMI GUIDs, `"SECU"` signature, command families/opcodes, output size method selection, error mappings, `FakeWmiAdapter` fan/power/8A3D calls |
| [`src/service/windows/victus_s.rs`](src/service/windows/victus_s.rs) | 15 | `8A3D` Victus S routing, fan table header/rows & GPU offset parsing, all-zero rejection, RPM/level conversions, thermal profile values, observation evaluation |
| [`src/service/windows/wmi_diag.rs`](src/service/windows/wmi_diag.rs) | 2 | Diagnostic category display and non-panicking WMI metadata probe |
| [`src/service/windows/wmi_ffi.rs`](src/service/windows/wmi_ffi.rs) | 7 | Win32 COM `VARIANT` ABI layout, `ScopedVariant` lifecycle, `VT_I4` bit-pattern preservation, `VT_ARRAY | VT_UI1` SAFEARRAY construction |
| [`src/desktop/system_integration.rs`](src/desktop/system_integration.rs) | 1 | Atomic daemon binary copy and overwrite to prefix |
| [`src/hardware/unavailable.rs`](src/hardware/unavailable.rs) | 1 | Unsupported platform provider reports zero capabilities and `None` values |
| [`src/hardware/linux/cpu.rs`](src/hardware/linux/cpu.rs) | 5 | `/proc/stat` line parsing, jiffies delta percentage, `/proc/cpuinfo` model and MHz parsing |
| [`src/hardware/linux/gpu.rs`](src/hardware/linux/gpu.rs) | 3 | DRM card connector filtering, `nvidia-smi` output parsing, PCI vendor ID mapping |
| [`src/hardware/linux/hwmon.rs`](src/hardware/linux/hwmon.rs) | 3 | Millidegree-to-Celsius conversion, integer RPM parsing, trimmed sensor labels |
| [`src/hardware/linux/memory.rs`](src/hardware/linux/memory.rs) | 2 | `/proc/meminfo` `MemAvailable` memory computation and missing-key rejection |

### 6.3 Required Verification Commands

```bash
# 1. Check disk space before builds/tests
df -h

# 2. Formatting and strict Clippy lints (CI gates on both Linux & Windows)
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings

# 3. Full test suite (Linux requires headless Xvfb for GUI tests)
xvfb-run --auto-servernum cargo test --all
# On Windows:
# cargo test --all

# 4. Dependency vulnerability audit (Linux CI gate)
cargo audit

# 5. Vector/raster/ICO branding validation
python3 ./scripts/validate-icons.py

# 6. Check disk space after builds/tests
df -h
```

Do not claim CI or Windows tests passed on a Linux host unless observed in actual CI output or run on Windows; report platform-gated skips (`0 tests` on Linux for `windows_service_tests` / `windows_telemetry_tests`) honestly.

---

### 6.4 Rust audit and verification with `$ohmyrust`

Use the installed `$ohmyrust` skill for Rust changes. Prefer its MCP tools when connected. The CLI equivalents below run from the repository root. Review automatic changes and keep fixes within the task's scope.

```bash
ohmyrust doctor --cwd . --json
ohmyrust audit --cwd . --changed --json
ohmyrust audit --cwd . --json
ohmyrust fix --cwd . --json
df -h
ohmyrust fix --cwd . --apply --json
df -h
du -sh target dist 2>/dev/null || true
ohmyrust deps --cwd . --json
# The gate can compile and test. On Linux use Xvfb for the GUI tests.
df -h
xvfb-run -a ohmyrust gate --cwd . --strict --receipt --json
# On Windows: ohmyrust gate --cwd . --strict --receipt --json
df -h
ohmyrust inspect --json
```

For a specific audit finding, use `ohmyrust investigate --cwd . --rule RULE --json`, then `ohmyrust prescribe --cwd . --case CASE --json`. For disk pressure, inspect `ohmyrust clean --cwd . --json` before applying cleanup. Report failed, skipped, or degraded checks. The repository's Linux and Windows CI requirements still apply.

When doing GPUI development or migration work, read and follow the installed GPUI and UI taste skills (`gpui-kit`, `gpui-kit-design-guides`, `gpui-fundamentals`, `gpui-init`, `gpui-elements`, `gpui-entities`, `gpui-styling`, `gpui-actions`, `gpui-async`, `gpui-patterns`, `gpui-code-quality`, `gpui-testing`, `gpui-troubleshooting`, and `product-ui-taste`) before editing a GPUI view, theme, layout, or interaction.

---

## 7. Graphicle Comprehensive Command & Feature Reference

### 7.1 Top-Level CLI & Sync
- `graphicle setup` / `status` / `doctor` / `open` / `ask "<question>"` / `context "<question>"`
- `graphicle sync [OPTIONS] [PATH]` (`--background`, `--no-graph`, `--read-only`, `--json`, `--quiet`, `--project <PROJECT>`)
- `graphicle connect` / `disconnect` / `mcp` / `serve` / `sessions` / `backup` / `restore` / `offboard`
- `graphicle pack` / `plan` / `review` / `fix` / `wiki` / `usage` / `pixel` / `see` / `config` / `update`

### 7.2 Code Graph Engine (`graphicle graph`)
- Extraction & refresh: `extract <path>` (`--code-only`, `--force`, `--no-cluster`, `--no-dedup`, `--allow-partial`, `--timing`, `--mode deep`, `--cargo`, `--out <DIR>`), `update [path]`, `watch [path]`, `check-update`, `cluster-only`, `label`.
- Traversal & impact: `explain "<symbol>" [--all]`, `affected "<symbol>" [--depth N --relation R]`, `path "<src>" "<dst>" [--directed|--undirected]`, `query "<question>" [--budget N --depth N --dfs --seed X]`, `god-nodes [--top N --json]`.
- Diagnostics & export: `diagnose multigraph`, `benchmark`, `tree`, `export <html|callflow-html|obsidian|wiki|svg|graphml|neo4j|falkordb>`.
- Memory & hooks: `save-result`, `reflect`, `cache-check`, `merge-chunks`, `merge-semantic`, `merge-graphs`, `merge-driver`, `hook <install|uninstall|status>`, `hook-guard`, `install --platform <PLATFORM>`, `serve`.
- Standard exit codes: `0` (success), `3` (ambiguous symbol), `4` (node not found).

<!-- graphicle:start (added by graphicle setup; graphicle disconnect removes it) -->
## Graphicle
Use the `graphicle` MCP server for where or how something works, for questions across files or history, and before changing unfamiliar code: `recall_project` or `query_graph` with the question, then `get_node` and `get_neighbors` for one symbol; answers cite file and lines. For an exact identifier you already know, grep is enough.
Without the server, run `graphicle context "<question>"` in a terminal.
<!-- graphicle:end -->
