# ADR-006: Fail-Closed Board Validation & Cross-Platform Release Packaging

- **Status:** Accepted (2026-12-06)
- **Date:** 2026-12-06
- **Decision Owner:** ZenOmen Maintainers & Release Engineering
- **Supersedes:** none
- **Related:** `src/service/windows/profiles.rs`, `src/service/windows/authorization.rs`, `src/service/windows/victus_s.rs`, `.github/workflows/release.yml`, `docs/hardware/AUTO_FAN_VALIDATION.md`

## Context

ZenOmen supports both Linux and Windows 10/11 gaming laptops from HP (OMEN and Victus lines). Two cross-cutting risks emerged during pre-1.0.0 hardening:

1. **Hardware Fragmentation & EC Lockups:** HP motherboards and BIOS revisions differ significantly in WMI opcode behavior. On HP Victus `8A3D` (BIOS `F.22`), issuing opcode `0x2E {0,0}` during auto-fan restoration stalls the embedded controller at 0 RPM under load. Granting write permissions by family name alone risks unsafe firmware mutations on untested boards.
2. **CI Toolchain Licensing & Packaging Fragmentation:** Automated Windows MSI generation with WiX v5 failed in CI (`WIX7015`) due to mandatory acceptance of the Open Source Maintenance Fee (OSMF) EULA, while duplicate `.wxs` manifests risked packaging drift. On Linux, Type-2 AppImage launches failed silently on Linux Mint 21/22 without FUSE 2 compatibility documentation and binary checks in `AppRun`.

## Decision

1. **Fail-Closed Board + BIOS Authorization:**
   - Every Windows hardware mutation must pass `authorize_mutation()` against an explicit `BoardProfile` AND physical `BoardValidation` (matching both Board ID and BIOS version).
   - Unrecognized boards remain read-only for telemetry and reject hardware writes.
   - Board `8A3D / F.22` explicitly prohibits `0x2E {0,0}` and restores automatic fan control via the validated 3-step sequence (`0x27=0` -> `0x10=120` -> `0x1A`). On Linux, the service refuses transitions to Auto on `8A3D` because the exposed driver interface cannot safely restore the firmware curve. An already-active Auto request performs no firmware write. The experimental Linux DKMS driver returned Auto during a live trial, but both tachometers stayed at zero at 67.4 °C. An exact loaded version match identifies the failed experiment in errors and does not authorize the restore. See the [Linux validation record](../hardware/AUTO_FAN_VALIDATION.md#44-zenomens-linux-restoration-path) for the observed sleep/resume recovery and its limits.
   - Unreadable EC registers (thermal profile `0x95` on `8A3D`) must report *"Accepted, unverified"* rather than fabricating verification.
2. **Compliant, Platform-Isolated Packaging:**
   - Pin WiX Toolset to `4.0.6` (MS-RL license) in `.github/workflows/release.yml` and consolidate on `packaging/windows/wix/ZenOmen.wxs`.
   - Maintain strict OS isolation across release jobs (`zenomen_<ver>_amd64.deb` + `ZenOmen-<ver>-x86_64.AppImage` on Linux; `ZenOmen-Setup-x64.exe` + `ZenOmen-x64.msi` + `ZenOmen-windows-x64.zip` on Windows).
   - Enforce pre-merge `CHANGELOG.md` updates and `.planning/` exclusion from git tracking.

## Consequences

- **Positive:** Prevents silent firmware misconfiguration on unverified HP laptops; keeps Windows MSI builds deterministic and license-clean; provides clear Linux Mint AppImage guidance.
- **Negative / Accepted:** Newly released HP motherboards default to read-only until a physical validation report is submitted and ratified in `profiles.rs`.
