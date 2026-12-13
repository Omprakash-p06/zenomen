# Linux Hardware & Driver Profile: HP Victus 15-fb0xxx (`8A3D` / `F.22`)

- **Date:** 2026-12-13
- **Status:** Observed Hardware & Kernel Reference
- **Device:** `Victus by HP Gaming Laptop 15-fb0xxx` (`103C_5335M7 HP VICTUS`)
- **Motherboard / BIOS:** Board `8A3D` (`35.48`), BIOS `F.22` (`07/23/2024`)
- **OS / Kernel Tested:** Linux Mint `22.3 (Zena)`, Ubuntu kernel `7.0.0-44-generic`

---

## 1. Purpose

This document records the live Linux kernel interfaces, driver bindings, power-management behavior, and firmware boundaries observed on the **HP Victus 15-fb0xxx (`8A3D / F.22`)**. For the auto-fan lockup investigation and Windows vs. Linux cooling restoration protocol, see [`AUTO_FAN_VALIDATION.md`](AUTO_FAN_VALIDATION.md).

---

## 2. Core System Hardware & Kernel Drivers

| Subsystem | Hardware Identity | Active Kernel Driver | Exposed Interfaces |
|---|---|---|---|
| **CPU & Scaling** | AMD Ryzen 5 5600H (6C / 12T) | `amd-pstate-epp` | `/sys/devices/system/cpu/cpufreq/policy0/` (`balance_performance`) |
| **CPU Thermals** | AMD K10 / ACPI Thermal Zone | `k10temp`, `acpitz` | `hwmon4` (`k10temp/temp1_input`), `hwmon1` (`acpitz/temp1_input`) |
| **Integrated GPU** | AMD Cezanne Radeon Vega (`06:00.0`, `1002:1638`) | `amdgpu` | `/sys/class/drm/card1` (`card1-eDP-1`), `hwmon8`, `amdgpu_bl1` backlight |
| **Discrete GPU** | NVIDIA GeForce RTX 3050 Mobile (`01:00.0`, `10de:25a2`, subsys `103c:8a3d`) | `nvidia` (`595.112.07`) | `nvidia-smi` (CUDA `13.2`), `/proc/driver/nvidia/gpus/0000:01:00.0/power` |
| **Wi-Fi / BT** | MediaTek MT7922 (`03:00.0`, `14c3:0616`) | `mt7921e` | `hwmon7` (`mt7921_phy0/temp1_input`) |
| **Ethernet** | Realtek PCIe GbE (`eno1`) | `r8169` | `enp2s0-*::lan` LEDs |
| **USB-C PD** | ACPI UCSI Controller | `ucsi_acpi` | `hwmon6`, `ucsi-source-psy-USBC000:001` |
| **Battery** | HP Primary Li-ion (`BAT0`) | ACPI battery | `/sys/class/power_supply/BAT0/` (no `power_now` sysfs file; `voltage_now` / `current_now` exposed) |
| **Keyboard Backlight** | Non-RGB single-color backlight | N/A (EC-managed) | No `rgb_zones` or `hp_omen::kbd_backlight` LED node exists |

---

## 3. `hp-wmi` Driver Behavior on Kernel `7.0.0-44-generic`

Inspecting `/lib/modules/7.0.0-44-generic/kernel/drivers/platform/x86/hp/hp-wmi.ko.zst` and `/sys/devices/platform/hp-wmi/` shows:

1. **WMI GUID Bindings:**
   - Command interface: `5FB7F034-2C63-45E9-BE91-3D44E2C707E4`
   - Event interface: `95F24279-4D7B-4334-9387-ACCDC67EF61C`

2. **Board Table Coverage (`8A3D`):**
   - Although Victus S driver functions (`is_victus_s_board`, `hp_wmi_get_fan_speed_victus_s`, `hp_wmi_fan_speed_set`, `hp_wmi_hwmon_keep_alive_handler`, `platform_profile_victus_s_set_ec`, `victus_s_powersource_event`) are compiled into `hp-wmi.ko.zst`, the compiled DMI board string table lists `8A15`, `8A25`, `8A42`, `8A4D` and **omits `8A3D`**.
   - Upstream patch series (e.g., adding explicit `8A3D` entries to `victus_s` thermal/board parameter tables) track adding full Victus S / `pwm1` support for this board.

3. **Exposed `hwmon` & `platform-profile` Interfaces:**
   - `/sys/devices/platform/hp-wmi/hwmon/hwmon5/` exposes `fan1_input`, `fan2_input`, `pwm1_enable`, and `name` (`hp`).
   - **`pwm1` is not exposed** on `7.0.0-44-generic`: userspace cannot write raw PWM duty levels (`pwm1_enable = 1` curves are unavailable).
   - `/sys/devices/platform/hp-wmi/platform-profile/platform-profile-0/` (mirrored at `/sys/firmware/acpi/platform_profile`) exposes four choices: `cool`, `quiet`, `balanced`, `performance`.
   - Switching `pwm1_enable` from `0` (Max Fan) back to `2` (Auto) triggers the EC curve-stall behavior documented in [`AUTO_FAN_VALIDATION.md`](AUTO_FAN_VALIDATION.md) §4.4, so `zenomen-hw` refuses that transition on `8A3D`.
   - **Windows vs. Linux Auto restoration:** Windows uses the board's validated three-step firmware sequence. On the tested Linux kernel the generic path clears Max and the curve stalls. A newer kernel that maps the board to Victus S takes a different path and sends `0x2E {0,0}`, which is unsafe on this BIOS. The presence of the upstream board mapping alone does not establish a safe Linux restore.

4. **Internal Display & Backlight:**
   - In this muxless hybrid layout, the eDP panel (`card1-eDP-1`) and backlight (`amdgpu_bl1`) are driven by the AMD `amdgpu` iGPU rather than the NVIDIA dGPU.

---

## 4. `hp_bioscfg` (`firmware_attributes_class`) Limitations

- The `hp_bioscfg` driver loads at boot, creating `/sys/class/firmware-attributes/hp-bioscfg/attributes/` with only `pending_reboot` and `Sure_Start`.
- Boot kernel logs record:
  ```text
  hp_bioscfg: Returned error 0x3, "Invalid command value/Feature not supported"
  ```
- Unlike HP commercial laptops (EliteBook / ProBook), consumer Victus `F.22` firmware does not expose writable power/thermal BIOS attributes through `hp_bioscfg`.

---

## 5. NVIDIA Hybrid Graphics, Secure Boot & RTD3 (`D3cold`)

The discrete `NVIDIA GeForce RTX 3050 Mobile` (`0000:01:00.0`) runs in an `on-demand` PRIME configuration (`/etc/prime-discrete`) with `/lib/modprobe.d/nvidia-runtimepm.conf` setting `NVreg_DynamicPowerManagement=0x02` and `nouveau` blacklisted (`/lib/modprobe.d/nvidia-graphics-drivers.conf`).

### Key Observations
1. **Secure Boot Dependency:**
   - The system boots with `SecureBoot enabled`. When the `nvidia` DKMS module (`595.112.07` for `7.0.0-44-generic`) is not loaded/trusted, **no driver binds to `01:00.0`**, `nvidia-smi` fails (`couldn't communicate with the NVIDIA driver`), and the GPU remains powered in `D0` (`power/control = on`) because neither `nvidia` nor `nouveau` manages PCI runtime PM.
   - Once `nvidia` is properly loaded (`Kernel driver in use: nvidia`), `power/control` switches to `auto` and `nvidia-smi` / ZenOmen GPU telemetry work normally (`~52°C`, `P8`, `3W / 60W` at idle).

2. **Fine-Grained RTD3 (`D3cold`) Stayed Active Under Xorg:**
   - Reading `/proc/driver/nvidia/gpus/0000:01:00.0/power` with driver `595.112.07` active showed:
     - `Runtime D3 status: Enabled (fine-grained)` (`Video Memory Self Refresh: Supported`, `Video Memory Off: Supported`)
     - `Notebook Dynamic Boost: Supported` (however, `nvidia-powerd` systemd service is `not-found`)
     - `S0ix Power Management: Platform Support: Supported`, `Status: Disabled`
   - Despite RTD3 being enabled, `/sys/bus/pci/devices/0000:01:00.0/power/runtime_suspended_time` measured `0 ms` (`runtime_active_time = 189309 ms`) because `/usr/lib/xorg/Xorg` held a `4 MiB` allocation on the dGPU, keeping `Video Memory: Active` (`D0`).

---

## 6. Sleep Modes (`s2idle` / Modern Standby Only)

- `/sys/power/mem_sleep` reports `[s2idle]` only (`/sys/power/state`: `freeze mem`); ACPI S3 `deep` sleep is absent from firmware.
- `nvidia-suspend` and `nvidia-resume` systemd units are `enabled`, while NVIDIA `S0ix Power Management` is `Disabled`.
- Lid-close sleep/wake cycles execute `s2idle` (`S0ix`) transitions, which in user observations coincided with EC Auto fan restoration without a reboot (see [`AUTO_FAN_VALIDATION.md`](AUTO_FAN_VALIDATION.md) §4.4 for current evidence status and limitations).


## 7. Validate a Linux Auto recovery

Begin with a cool machine in verified Max mode. Record the boot ID, kernel and BIOS, fan mode, both tachometers, and CPU/GPU temperatures. Suspend and wake the system through the desktop, then repeat those observations without writing Auto. The boot ID must match, and the journal should show suspend entry and exit. A candidate recovery must change the mode to Auto, allow the fans to settle, and show sustained temperature-dependent RPM response under monitored demand. Around 2,700–3,200 RPM is a useful observed range at moderate demand, not a target: the firmware curve decides the speeds, and cool idle may legitimately read zero.

Repeat from Max before treating sleep as reliable. If the mode remains Max, the experiment leaves the system in its known cooling state. If Auto reads back but both fans stop as temperatures climb, stop the workload and restore Max. Do not induce the known stall with a direct Auto write to run this test.

A permanent driver fix should select a separately validated board and BIOS path, preserve the active thermal policy where it can be established, and verify both successful mode changes and physical fan response. The Windows sequence is a candidate for a Linux driver test, not an approved substitute for the running driver's sysfs behavior.


### December 13 signed DKMS test

The signed driver `zenomen-8a3d-auto-v1` loaded through DKMS on
`7.0.0-44-generic` with Secure Boot enabled. The driver returned Auto
after the restore write. Both fans then stopped after coast-down and
stayed at 0 RPM through a bounded CPU ramp reaching 67.4 °C. The test
stopped the workload and selected Max. Both tachometers recovered. This
build did not validate Linux Auto restoration and cannot unlock the
daemon's guard.
