# ADR-007: Linux updates from Settings

- **Status:** Proposed
- **Date:** 2026-12-13
- **Decision Owner:** ZenOmen Maintainers
- **Related:** `src/update/linux.rs`, `src/main.rs`, `.github/workflows/release.yml`

## Context

The Debian installer restarts the hardware service, but the user GUI can continue running the old executable and retain the single-instance D-Bus name. AppImage users need to replace the image before reopening it. Both distributions publish a GitHub Releases asset with an associated SHA-256 digest.

## Decision

Settings downloads the matching x86-64 Linux release asset to a private temporary location. Before installation it compares the downloaded byte count and SHA-256 digest against GitHub's release metadata and checks the exact repository, release tag, and asset name. Trust in the release comes from authenticated GitHub HTTPS and project release access. The digest is a content integrity check and is not an independent signature.

Debian installations verify `SHA256SUMS` against the embedded Ed25519 public key (`SHA256SUMS.sig`) and then invoke `pkexec /usr/bin/apt-get install -y` so the desktop Polkit agent prompts for authorization cleanly. ZenOmen checks the installed Debian version before offering to restart. The AppImage is replaced by an atomic rename after verification, using a temporary file in the same directory and preserving executable permissions. The GUI shuts down cleanly and drops the session D-Bus name before it starts the replacement executable. Windows and installations without a matching installer can use the release page.

## Verification and rollback

Mock tests check exact asset selection, size limits and digest mismatches. Before release, exercise a Debian update with a desktop authorization agent and an AppImage update from a user-writable directory. Check the new GUI version after restart and confirm the installed package and running service versions on Debian. A refused or interrupted download leaves the active install in place. To roll back an installed version, install or run the previous official package or AppImage using the platform's normal procedure.
