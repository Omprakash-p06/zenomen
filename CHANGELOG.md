# Changelog

All notable changes to **ZenOmen** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

> **Mandatory PR Policy:** Every Pull Request targeting `main` **must** add a concise, accurate entry under `[Unreleased]` (or under the target release heading for release PRs) before merging into `main`.

---

## [Unreleased]

## [1.3.1] - 2026-12-28

### Fixed
- Fixed Windows CPU frequency sampling (`src/hardware/windows/cpu.rs`) always returning `0 MHz` on multi-core CPUs because `CallNtPowerInformation(ProcessorInformation)` was given a single-processor output buffer (`STATUS_BUFFER_TOO_SMALL`); it now allocates a buffer sized for all logical processors (growing on `STATUS_BUFFER_TOO_SMALL`) and averages active core frequencies. Also updated the Overview CPU detail line (`src/ui/screens/overview.rs`) to omit unavailable `0 MHz` readings rather than rendering a fabricated zero.
- Raised GitHub Releases update-check timeouts in `src/update.rs` (`5s` connect, `12s` read, `15s` overall, up from `6s` total) with one automatic retry on transient timeouts and a clearer timeout message, preventing spurious startup check failures while Wi-Fi is coming up or during brief API latency spikes.

## [1.3.0] - 2026-12-15

### Added
- Network download/upload throughput (bytes/sec) on the Overview screen with sparklines and in-window peak readouts, fed by Linux `/proc/net/dev` and Windows `GetIfTable2` interface counters (loopback excluded). The first tick after launch and any tick after an interface counter reset honestly report `Unavailable` instead of a fabricated rate.

### Fixed
- GPUI window is now torn down (not merely hidden) on close-to-tray, releasing the renderer, GPU surfaces and glyph atlas; window bounds are restored on recreation and a hidden present-message window lets second launches recreate the window from tray residency. Tray entry also trims the process working set after a short delay (debug build measured 113.8 MB → 3.9 MB resident working set; committed private memory retained by allocator arenas is unchanged), so tray-resident ZenOmen no longer holds a full window's footprint.

## [1.2.0] - 2026-12-14

### Changed
- Migrated the production desktop UI from Slint to standalone GPUI (`gpui = 0.3.0`, `gpui_platform = 0.3.0`), replacing `src/app.rs` and `ui/` with `src/ui/` (`ShellEntity`, `TelemetryEntity`, `HardwareControlEntity`, Indigo + Gold dark-first palette, bundled `Inter` & `JetBrains Mono` in `data/fonts/`, custom `TitlebarOptions`, and GPUI `canvas` + `PathBuilder` telemetry charts/sparklines across all 6 screens).
- Refreshed all 6 screenshots in `docs/screenshots/` (`overview.png`, `cooling.png`, `performance.png`, `lighting.png`, `settings.png`, `diagnostics.png`) and `README.md` from the rendered GPUI desktop application.
- Updated CI and release workflows (`.github/workflows/ci.yml`, `.github/workflows/release.yml`) and Debian package dependencies in `Cargo.toml` for GPUI's native Linux graphics/windowing libraries (`libwayland-dev`, `libxkbcommon-x11-dev`, `libvulkan-dev`, `pkg-config`).
- Updated `AGENTS.md`, `CLAUDE.md`, and `GEMINI.md` to reference the installed GPUI and UI taste skills (`gpui-kit`, `gpui-kit-design-guides`, `cnwzhu/gpui-skills`, and `product-ui-taste`) for GPUI development.

### Removed
- Removed `slint`, `slint-build`, `src/app.rs`, and the legacy `ui/` Slint source directory after achieving 6-screen feature parity in GPUI.

## [1.1.1] - 2026-12-14

### Fixed
- Replace `pkcon --noninteractive install-local` with `pkexec /usr/bin/apt-get install -y` in the Linux `.deb` updater (`src/update/linux.rs`) so desktop Polkit authentication prompts properly instead of failing with PackageKit exit status `7`.

### Added
- Ed25519 cryptographic signing for consolidated `SHA256SUMS` (`SHA256SUMS.sig`) in `.github/workflows/release.yml` and embedded public-key signature verification in Linux in-app updates (`src/update/linux.rs`).

## [1.1.0] - 2026-12-13

### Added
- Linux Settings can download and verify an official x86-64 update, install it through PackageKit or replace a writable AppImage, and restart ZenOmen when the installation succeeds.
- Experimental Linux DKMS trials (`v1` and `v2`, omitting `0x10` / `EC0.OMCC = 1`) on HP Victus 8A3D/F.22: both fans still remained at `0 RPM` under load (`67.4 °C` / `72.5 °C`), so ZenOmen keeps the Auto-write guard active on unpatched stock kernels.

### Fixed
- Linux tray hosts can look up the `Open` and `Quit` DBusMenu items and dispatch `Quit`; when no tray host is available, closing the window exits cleanly.

## [1.0.3] - 2026-12-13

### Added
- Canonical repository agent and contributor governance files: `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, and `CONTRIBUTING.md`.
- Global Pull Request rules in `.github/PULL_REQUEST_TEMPLATE.md` enforcing `CHANGELOG.md` updates before merge, `.planning/` exclusion, disk-space checks (`df -h`), and test verification.
- Architecture Decision Records index and template in [`docs/decisions/README.md`](docs/decisions/README.md) plus [`ADR-006`](docs/decisions/ADR-006-board-safety-and-release-packaging.md).
- Application UI screenshots in [`README.md`](README.md).
- Release readiness audit ([`docs/release/1.0.0_RELEASE_AUDIT.md`](docs/release/1.0.0_RELEASE_AUDIT.md)), verification checklist ([`docs/release/1.0.0_RELEASE_CHECKLIST.md`](docs/release/1.0.0_RELEASE_CHECKLIST.md)), auto-fan hardware validation runbook ([`docs/hardware/AUTO_FAN_VALIDATION.md`](docs/hardware/AUTO_FAN_VALIDATION.md)), Linux device profile ([`docs/hardware/LINUX_VICTUS_8A3D.md`](docs/hardware/LINUX_VICTUS_8A3D.md)), and OS installation guides ([`LINUX_INSTALLATION.md`](docs/installation/LINUX_INSTALLATION.md), [`WINDOWS_INSTALLATION.md`](docs/installation/WINDOWS_INSTALLATION.md)).
- Automatic update check against GitHub Releases ([`src/update.rs`](src/update.rs)). Settings' "Check for updates" now queries `releases/latest` at startup (and on demand), compares the tag with the running version, and reports "Up to date" or the new version. Controlled by `[updates] check_for_updates` in `config.toml` (default on, and old configs without the section still load). Nothing is downloaded or installed: replacing the running binary needs signature verification and privileged per-platform installers, so the app only links to the release page.

### Changed
- Code-quality and safety hardening from static audit (`ohmyrust audit`, density `15.0/KLOC` → `8.6/KLOC`): removed production `.unwrap()`/`.expect()` calls in [`src/service/windows/server.rs`](src/service/windows/server.rs) and [`src/main.rs`](src/main.rs), replaced `LoadLibraryA` + `std::mem::transmute` in [`src/hardware/windows/cpu.rs`](src/hardware/windows/cpu.rs) with direct `windows_sys::Win32::System::Power::CallNtPowerInformation`, replaced silent `let _ =` channel/I/O error drops with explicit logging in [`src/core/worker.rs`](src/core/worker.rs), [`src/desktop/`](src/desktop/mod.rs), and [`src/rgb/migration.rs`](src/rgb/migration.rs), switched mutation RPC synchronization in [`src/core/worker.rs`](src/core/worker.rs) to bounded `mpsc::sync_channel(1)`, added `reason = "..."` justifications to `#[allow(...)]` attributes, and documented `// SAFETY:` invariants across touched FFI blocks.
- Renumbered duplicate `ADR-002-windows-hardware-interface.md` to [`ADR-005-windows-hardware-interface.md`](docs/decisions/ADR-005-windows-hardware-interface.md) and cleaned stale `.planning/` documentation links in `README.md`.
- Pinned WiX Toolset to `4.0.6` (MS-RL) in [`.github/workflows/release.yml`](.github/workflows/release.yml) and consolidated MSI definition at [`packaging/windows/wix/ZenOmen.wxs`](packaging/windows/wix/ZenOmen.wxs) (removed duplicate `packaging/windows/ZenOmen.wxs`).
- Hardened [`packaging/linux/AppRun`](packaging/linux/AppRun) with binary presence/execute checks and [`tests/linux_gpu_tests.rs`](tests/linux_gpu_tests.rs) timeout handling under concurrent test runs.
- Release publishing is now idempotent: [`.github/workflows/release.yml`](.github/workflows/release.yml) generates the notes once into `release-notes.md` and publishes that `body_path`, instead of `generate_release_notes` appending a duplicate "What's Changed" block on every re-run.

### Fixed
- Complete the Linux tray menu queries used by desktop panels and quit on window close when a tray host is unavailable.
- Standalone `SetFanMode("auto")` requests on HP Victus `8A3D` in [`src/service/windows/server.rs`](src/service/windows/server.rs) now use the validated `SafeFallback(Balanced)` EC thermal-profile restoration sequence (`0x27=0` -> `0x10=120` -> `0x1A [0xFF, 0x00]`) instead of refusing standalone **Auto** in the Cooling tab, and [`docs/hardware/LINUX_VICTUS_8A3D.md`](docs/hardware/LINUX_VICTUS_8A3D.md) documents the Windows vs. Linux `Auto` restoration boundary.
- Windows overlapped named-pipe reads in [`src/service/windows/server.rs`](src/service/windows/server.rs) (`read_overlapped_chunk`) now call `GetOverlappedResult` when `ReadFile` returns `ERROR_MORE_DATA`, retrieving the actual transferred byte count instead of leaving `bytes_read` at `0` and disconnecting the client (`os error 233`).
- Windows GUI (`zenomen.exe`) now uses `#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]` in [`src/main.rs`](src/main.rs) so launching ZenOmen from Start Menu, Desktop, or the installer no longer spawns a background terminal window.
- Windows "Enable Service" UAC elevation in [`src/desktop/system_integration.rs`](src/desktop/system_integration.rs) now invokes `ShellExecuteExW` (`runas`, `SW_HIDE`) directly on `zenomen.exe --install-service` rather than spawning visible PowerShell and `net.exe` console windows.
- Windows service installation/upgrades ([`src/service/windows/lifecycle.rs`](src/service/windows/lifecycle.rs), [`packaging/windows/inno/ZenOmen.iss`](packaging/windows/inno/ZenOmen.iss), [`packaging/windows/wix/ZenOmen.wxs`](packaging/windows/wix/ZenOmen.wxs)): `register_service()` now quotes `BINARY_PATH_NAME`, updates existing SCM service configuration via `ChangeServiceConfigW` on upgrades instead of failing with `ERROR_SERVICE_EXISTS`, and immediately starts `ZenOmenHardwareService` (`StartServiceW` -> wait for `SERVICE_RUNNING`) so `\\.\pipe\ZenOmen.Hardware.v1` works right after installation without manual service startup. Inno Setup also stops any running service in `PrepareToInstall` before replacing files, and `uninstall_service()` stops the service cleanly before `DeleteService`.
- Windows named pipe server ([`src/service/windows/pipe.rs`](src/service/windows/pipe.rs), [`src/service/windows/server.rs`](src/service/windows/server.rs)) now uses `FILE_FLAG_OVERLAPPED` with event-backed `ConnectNamedPipe`/`ReadFile`/`WriteFile` so SCM stop/shutdown wakes the accept loop cleanly within 200 ms instead of blocking indefinitely on `ConnectNamedPipe`.
- Corrected the Linux auto-fan validation guidance to match the current guard and on-request stall check; it no longer describes the superseded profile re-arm behavior as active.
- Linux auto-fan restoration no longer writes `pwm1_enable=2` on board `8A3D`. On Ubuntu kernel `7.0.0-44` that write reads back as `auto` while the EC curve stays off: the tachometers fall to 0 RPM within ~6 s and still read 0 RPM at 76 °C, 85 °C, 89 °C and 92 °C. Re-applying the active ACPI thermal profile, `0 -> 2`, `1 -> 2`, `max -> profile -> auto`, sweeping `cool`/`quiet`/`balanced`/`performance`, and reloading `hp_wmi` (including a write afterwards) all failed to restart the fans. Max Fan restored airflow in the test, and reboot restored automatic control. A later sleep/resume coincided with Auto returning, but repeatability is unknown. `zenomen-hw` now refuses the destructive write with `AutoRestoreUnavailable` (with recovery guidance that preserves the current fan setting) and reports an already-latched curve (auto byte, 0 RPM, CPU ≥ 70 °C) instead of claiming healthy automatic control. The real cure belongs in the kernel driver's `8A3D` fan and thermal-profile tables — see [`docs/hardware/AUTO_FAN_VALIDATION.md`](docs/hardware/AUTO_FAN_VALIDATION.md) §4.4. This supersedes the earlier re-arm and tachometer-verification change, whose "stall did not reproduce" result was a coast-down measurement artifact.
- Polkit `CheckAuthorization` is now bounded by a 20 s timeout. Without it, a privileged fan or power call on a session whose authentication agent never answers stayed blocked forever and left the caller's D-Bus call hanging; it now returns a clear "authentication agent prompt was not answered" error.

### Security
- Bumped the transitive `url` crate from `2.5.8` to `2.5.9` (with `form_urlencoded` `1.2.2` → `1.2.3`) to remediate [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592), a stack overflow in `Url::origin()` on nested `blob:` URLs. `url` is not a direct dependency — it arrives via `slint-build`, `slint-macros`, and `webbrowser`. Restores a clean `cargo audit` gate.

---

## [1.0.0] - 2026-11-11

### Added
- **Cross-Platform Hardware Control Center** in Rust (edition 2024) and Slint (`<=40 MB` GUI RSS target, `<=15 MB` daemon RSS target).
- **Privileged Daemon Architecture (`zenomen-hw`):**
  - Linux system D-Bus interface (`com.zenomen.Hardware1`) with PolicyKit (`com.zenomen.hardware.control`) authorization and `write_and_verify` sysfs verification.
  - Windows Service (`ZenOmenHardwareService`) over SDDL-secured Named Pipe (`\\.\pipe\ZenOmen.Hardware.v1`) with active console session checks and direct HP BIOS WMI (`hpqBIntM`) execution.
- **Board `8A3D` (BIOS `F.22`) Safe Fan & Power Support:**
  - Verified Max Fan (`0x27=1`) and safe 3-step Auto restoration (`0x27=0` -> `0x10` -> `0x1A`), blocking unsafe `0x2E {0,0}` EC reset.
  - Honest *"Accepted, unverified"* reporting for thermal profiles without EC register read-back.
- **Telemetry & Charts:** CPU, GPU (DRM + async `nvidia-smi` watcher + DXGI VRAM), RAM, battery, dual-process memory metrics, and rolling 30–300 s SVG sparkline/chart rendering.
- **RGB Lighting & Migration:** Four-zone, legacy, and kernel-patch sysfs support on Linux plus non-destructive OpenOMEN RGB profile import.
- **Packaging & Distribution:**
  - Automated `.deb` (with systemd/D-Bus maintainer scripts) and `.AppImage` builds for Linux.
  - Automated Inno Setup `.exe`, WiX `.msi`, and portable `.zip` builds for Windows x64.
- **Comprehensive Test Suite:** 322 automated tests (84 unit tests in `src/` and 238 integration tests across 19 files in `tests/`).

---

## [0.1.0] - 2026-11-11

### Changed
- Initial clean baseline release tree removing internal pre-release planning artifacts and establishing public repository hygiene.
