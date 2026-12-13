# Experimental HP Victus Auto restore module

This patch targets the Ubuntu `linux-hwe-7.0` source package
`7.0.0-44.44~24.04.1` and kernel `7.0.0-44-generic`. The driver changes
the restore path only on board `8A3D` with BIOS `F.22`.

**Failed hardware trial (2026-12-13).** The signed module loaded and
firmware reported Auto, but both tachometers remained at 0 RPM after
coast-down, including at 67.4 °C under bounded CPU load. The test returned
the laptop to Max and both tachometers recovered. The daemon recognizes
this build for error reporting only. Do not use it as an Auto fix.

Apply Ubuntu's source-package changes to the original driver first. The
SHA-256 of the resulting `drivers/platform/x86/hp/hp-wmi.c` must be
`c6a11dd65dc72d5302028da92b55ce7e4e049febd088230bf2dbac8c3951fef6`.
Copy that file and this directory's `Makefile` and `dkms.conf` to a
staging directory. Apply the patch there with
`patch --fuzz=0 -p1 < /path/to/auto-restore.patch` and run `make` to
check the build. Review and copy the three staged source files under
`/usr/src/hp-wmi-8a3d-1.0/` before registering with DKMS.

The patch deliberately leaves the generic driver mapping and tachometer
interfaces in place. Inferring that Auto works from `pwm1` or
`fan1_target` would also allow kernels whose Victus S reset sends the
unsafe `0x2E {0,0}` firmware command. The patched path preserves the fan
state on module load, reads back Max via the firmware, and restores Auto
with the same command sequence as the Windows implementation. If the
active profile is unreadable or unrecognized, the restore uses Balanced.
On an explicit restore error, the driver attempts to restore and verify
Max. A successful mode readback still requires physical fan verification.

With Secure Boot enabled the module must be signed by a key already
trusted by the running kernel. Verify `modinfo -n hp_wmi` resolves to the
DKMS module and that `/sys/module/hp_wmi/version` reads
`zenomen-8a3d-auto-v1` after reload. A module file on disk does not
establish what is loaded.

Use the [hardware runbook](../../../docs/hardware/AUTO_FAN_VALIDATION.md)
to evaluate both tachometers under thermal demand, starting cool and
aborting promptly if either tachometer is unavailable or airflow fails.
Restore Max after any failed trial. To roll back the on-disk module, run
`sudo dkms remove -m hp-wmi-8a3d -v 1.0 -k 7.0.0-44-generic`.
Reboot to return to the stock driver without live-reloading its unsafe
initial fan-mode write.
