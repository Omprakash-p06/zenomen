# Architecture Decision Records (ADRs)

This directory contains the Architecture Decision Records (**ADRs**) for **ZenOmen**.
Every significant architectural, hardware-safety, IPC security, packaging, or UI framework decision is recorded here so contributors and maintainers understand *why* the system is built the way it is.

---

## 1. Decision Index

| ID | Title | Status | Date | Scope |
|---|---|---|---|---|
| [ADR-001](ADR-001-ui-framework.md) | Retain Slint as the UI framework | Superseded by ADR-002 (active v1.0.0 runtime per ADR-004) | 2026-11-07 | UI Presentation |
| [ADR-002](ADR-002-gpui-ce-migration.md) | Migrate the production UI to GPUI-CE | Accepted (staged in `src/ui/`, Slint active in v1.0.0) | 2026-11-07 | UI Architecture |
| [ADR-003](ADR-003-windows-service-security.md) | Restricting Windows Hardware Service Named Pipe Security | Accepted | 2026-11-07 | Windows IPC Security |
| [ADR-004](ADR-004-cross-platform-ui.md) | UI Platform Abstraction and Hardware Worker Decoupling | Accepted | 2026-11-07 | Core & UI Architecture |
| [ADR-005](ADR-005-windows-hardware-interface.md) | Direct HP BIOS Interface via WMI `hpqBIntM` vs Kernel Drivers | Accepted | 2026-11-07 | Windows Hardware Driver |
| [ADR-006](ADR-006-board-safety-and-release-packaging.md) | Fail-Closed Board Validation & Cross-Platform Release Packaging | Accepted | 2026-12-06 | Hardware Safety & Packaging |
| [ADR-007](ADR-007-linux-in-app-updates.md) | Linux updates from Settings | Proposed | 2026-12-13 | Release Packaging |

---

## 2. Lifecycle & Status Definitions

- **Proposed**: Under discussion in a Pull Request; not yet ratified.
- **Accepted**: Approved and actively enforced in the codebase.
- **Superseded**: Replaced by a newer ADR (must link to the superseding ADR).
- **Deprecated**: No longer applicable due to platform or architectural removal.

---

## 3. When to Author a New ADR

Create or update an ADR in `docs/decisions/` whenever a change:
1. Modifies the privilege boundary (`zenomen` vs `zenomen-hw`, D-Bus/Polkit, or Windows Named Pipe SDDL).
2. Adds or alters an HP WMI opcode, Embedded Controller workaround, or motherboard safety invariant.
3. Changes the UI toolkit, state management model (`AppCommand` / `AppEvent` / `AppState`), or telemetry provider contract.
4. Changes release packaging formats, installer lifecycle, or platform dependencies (`Cargo.toml`).

---

## 4. Authoring Workflow & Naming Convention

1. Copy the template below into `docs/decisions/ADR-NNN-short-kebab-title.md`, incrementing the highest existing numeric ID (`007`, `008`, ...).
2. Add the new ADR to the index table in this file (`docs/decisions/README.md`).
3. Reference the ADR in the Pull Request description and update `CHANGELOG.md` before merging into `main`.

### Standard ADR Template

```markdown
# ADR-NNN: Concise Title

- **Status:** Proposed | Accepted | Superseded by [ADR-XXX](ADR-XXX-title.md)
- **Date:** YYYY-MM-DD
- **Decision Owner:** Team / Maintainer
- **Supersedes:** none | ADR-XXX
- **Related:** `path/to/code`, `docs/architecture/...`

## Context
Describe the technical problem, constraints (including <=40 MB RSS budget, hardware safety, or OS limitations), and why a decision is needed.

## Options Considered
1. **Option A** — Pros and cons.
2. **Option B** — Pros and cons.

## Decision
State the chosen approach clearly and unambiguously.

## Consequences
- **Positive:** Benefits and guarantees gained.
- **Negative / Accepted:** Trade-offs, maintenance obligations, or known constraints.

## Verification & Rollback
Specify tests or physical validation runbooks required, plus how to revert safely if needed.
```
