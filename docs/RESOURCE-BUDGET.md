# ZenOmen Resource Budget & Degradation Specification

This document records the empirical memory and CPU budgets for ZenOmen on Linux, the methodology used to measure them, and the degradation matrix verified under missing or hostile hardware states.

---

## 1. Budget Targets vs Empirical Measurements

ZenOmen operates as two distinct processes with independent resource constraints:
1. **User Interface Process (`zenomen`)**: GPUI desktop application and hardware monitor client. Target: peak working set ≤ 80 MB with the window open (GPUI GPU-renderer baseline), < 15 MB resident when tray-resident (window torn down and working set trimmed, §4), idle dashboard CPU ≤ 0.1%, tray CPU ≈ 0% (polling halted).
2. **Hardware Service Daemon (`zenomen-hw`)**: Headless privileged D-Bus service for EC sysfs fan control and mode switching. Target: peak RSS ≤ 15 MB, idle CPU ≤ 0.01%.

> **Separation Notice**: The hardware service budget is reported separately and never added to the UI figure. Any combined sum is strictly informational and is not a budget.

### Stage Matrix (UI Process: `zenomen`)

| Stage | Budget | Measured | Evidence | Notes |
|---|---|---|---|---|
| **Warm Dashboard (window open)** | Peak WS ≤ 80 MB | Steady WS **55–62 MB**, private commit 71.5 MB; peak WS **78.5 MB** during navigation | Release build (installed v1.2.0), Windows Task Manager / process APIs | GPUI renderer + glyph atlas + DirectWrite baseline; flat over 30 s (62.2 → 61.9 MB), no growth |
| **Idle Dashboard CPU** | ≤ 0.10% | ≈0.02 CPU-s over 30 s (≈0.07% of one core) | Windows process CPU-time delta over 30 s idle | 1 Hz telemetry notify only; no animation loop |
| **Tray-Resident (window torn down)** | Resident WS < 15 MB | Debug build: WS **113.8 → 3.9 MB** after teardown + trim; committed private retained (allocator arenas) | Debug build live cycle: open → close-to-tray → second-launch restore (bounds exact) | Resident set is what Task Manager reports; committed private falls only by freed renderer allocations. Release tray soak pending (§3) |

> **Supersedes the Slint-era budget.** Under Slint/FemtoVG the GUI measured ≤ 28.5 MB peak `Private_Dirty` (Linux/Xvfb) against a ≤ 40 MB target. GPUI's GPU renderer baseline does not fit that budget with the window open, so the open-window budget is now ≤ 80 MB working set (measured peak 78.5 MB), and the footprint is recovered in tray residency by tearing the window down (§4). Slint-era measurements remain in git history (pre-1.2.0).

*\*Methodology notes*: On Windows, "memory" in Task Manager is the working set (resident pages); private commit includes retained allocator arenas and GPU-heap commitments that are not all resident. On Linux, `VmRSS` includes shared file-backed driver mappings (notably Mesa `llvmpipe` under headless Xvfb); use `Private_Dirty` from `/proc/<pid>/smaps_rollup` for heap truth and treat VmRSS as an upper bound.

\*\*Command & Window for Dashboard idle CPU:
`./scripts/measure-budget.sh dashboard-open 60 ./target/release/zenomen` (or `xvfb-run -a`). Sampling interval 1s over 60 seconds.

---

## 2. Hardware Service (`zenomen-hw`)

The hardware service daemon is a pure Rust service communicating over D-Bus (`com.zenomen.Hardware1`), free of any GUI toolkit or rendering dependencies.

- **Target RSS**: ≤ 15 MB
- **Measured Idle RSS**: **3.43 MB**
- **Measured Fan Read Active RSS**: **3.65 MB**
- **Measured CPU**: **0.0000%** (blocks on D-Bus event loop)
- **Verdict**: **PASS**

### Combined Total (Informational Only)
- **Total Combined RSS**: 16.59 MB (minimized UI) + 3.43 MB (hardware daemon) = **20.02 MB**
- **Total Combined Idle CPU**: **0.0000%**
*(Note: As specified above, this sum is informational only and is not a budget; the two processes run under distinct lifecycle and security contexts.)*

---

## 3. Two-hour tray soak

- **Status**: **NOT MEASURED**
- **Rationale**: Execution of a continuous 2-hour soak session (7200 seconds) cannot run within short automated environments. Per plan instructions (Task 05-02-04), this section is explicitly marked **NOT MEASURED** and must be executed in a dedicated live desktop soak session using:
  ```bash
  ./scripts/measure-budget.sh --soak 7200 tray-minimized ./target/release/zenomen --minimized
  ```
  Flatness criteria for human verification: open-window working set ≤ 80 MB; tray-resident resident-set growth after the post-trim warmup ≤ 1.0 MB. (The harness samples Linux `/proc`; on Windows verify with Task Manager/process counters, distinguishing resident working set from private commit.)

---

## 4. Visibility-Gated Sampling Architecture

To achieve the ≤ 0.02% CPU target when minimized:
1. `src/core/events.rs` provides `AppCommand::SetUiVisible(bool)`.
2. When the main window receives `on_close_requested` and hides to the tray, `SetUiVisible(false)` is dispatched to the background worker.
3. In `src/core/worker.rs`, when `ui_visible == false`, the periodic deadline timer is suppressed and the worker thread blocks indefinitely on `command_receiver.recv()`.
4. When restored from the system tray (`DesktopAction::PresentWindow`), `SetUiVisible(true)` triggers an immediate sample refresh so the user never sees stale metrics, before resuming periodic polling.
5. On tray entry the GPUI window is **destroyed, not hidden** (its bounds are saved first), releasing the D3D12/Vulkan renderer, GPU surfaces and glyph atlas. `QuitMode::Explicit` keeps the app alive with zero windows; tray Open (and, on Windows, a second launch signalling the hidden present-message window in `src/desktop/windows/single_instance.rs`) recreates the window at the saved bounds.
6. Shortly after tray entry (or a minimized start) on Windows, a delayed `EmptyWorkingSet` sheds resident pages from heap arenas the allocator retains after the renderer is freed. Committed private memory is unchanged; pages re-fault on present.

Empirical result: **0 delta jiffies over 10 seconds (0.0000% CPU)** while minimized. Memory (debug build, Windows, live cycle): open WS 113.8 MB → tray-resident **3.9 MB** after teardown + trim (private commit 132.9 → 127.6 MB retained by allocator arenas) → window recreated by a second launch at the exact pre-close bounds. Release-build tray numbers are pending the §3 soak.

---

## 5. Degradation Matrix

Every hardware failure, absent sysfs interface, missing external utility, or permission error cleanly degrades to an explained, non-crashing state. This matrix is verified automatically by `tests/degradation_tests.rs`.

| Input Failure / Absent Subsystem | Tested Scenario | Observed Behavior | Error / UI State | Test Name |
|---|---|---|---|---|
| **Fan Hwmon Absent** | No `hwmon*` device with `fan*_input` in `/sys/class/hwmon` | Clean discovery fallback | Fan RPM empty; CPU temp still loads; no panic | `degradation_01_fan_hwmon_absent_leaves_cpu_temp_working` |
| **PWM Enable Absent** | `pwm1_enable` sysfs node missing | Fan read succeeds, manual control disabled | Fan speed reported; manual control gracefully unavailable | `degradation_02_pwm_enable_absent_keeps_fan_rpm_reading` |
| **CPU Temp Absent** | No temp sensor in hwmon or thermal zones | CPU temperature sensor returns `None` | Rendered as "Unavailable" in UI (never fabricated `0°C`) | `degradation_03_no_cpu_temp_sensor_available` |
| **nvidia-smi Absent / Broken** | `nvidia-smi` binary missing, empty, or returning non-zero exit | Fallback without blocking | dGPU telemetry returns `None`; iGPU/system unaffected | `degradation_04_nvidia_smi_missing_degrades_dgpu_cleanly` |
| **RGB Sysfs Absent** | `/sys/devices/platform/hp-wmi/rgb_zones` does not exist | Interface detection returns `None` | Lighting screen displays clear "Hardware not supported" banner | `degradation_05_rgb_zone_files_absent_reports_none_variant` |
| **Hardware Daemon Down** | System bus service `com.zenomen.Hardware1` unavailable | Client reports `ServiceUnavailable` | Polkit/backend degrades with non-blocking error prompt | `degradation_06_hardware_service_absent_degrades_gracefully` |
| **Polkit Unauthorized** | Non-privileged caller or rejected Polkit auth | Mutating fan/mode call errors | Target hardware sysfs state is untouched; error propagated | `degradation_07_unauthorized_fan_write_preserves_hardware_state` |
| **Corrupt Config JSON** | Truncated or invalid syntax in `~/.config/zenomen/config.json` | Atomic recovery | Preserves `.bak` backup, restores default configuration | `degradation_08_corrupt_config_restores_defaults_and_preserves_backup` |
