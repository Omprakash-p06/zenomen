//! Hardware backend executing verified sysfs writes with retry and read-back validation.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::hardware::SensorRegistry;
use crate::service::types::{FanMode, HardwareControlError, PowerProfileStatus, PresetResult};

/// DMI boards whose EC does not resume its automatic fan curve after hp-wmi
/// hands cooling back.
///
/// Two kernel generations reach the same dead state differently: kernels that
/// map the board to Victus S parameters end the `pwm1_enable=2` write with the
/// `0x2E {0x00, 0x00}` automatic-level sentinel, while kernels that do not map
/// it only clear Max Fan (`0x27=0`). Either way this EC needs its thermal
/// profile re-applied before the curve drives the fans again (the `8A3D / F.22`
/// invariant in AGENTS.md, `docs/hardware/AUTO_FAN_VALIDATION.md` §4).
///
/// Userspace cannot send WMI commands, so the validated Windows restore
/// (`0x27=0 -> 0x10 -> 0x1A`) is reachable here only through
/// `platform_profile`, whose kernel handler issues the thermal-profile write.
///
/// Mirrors `victus_s::EC_THERMAL_PROFILE_BOARDS` on the Windows path.
const EC_THERMAL_PROFILE_BOARDS: &[&str] = &["8A3D"];

/// Time the EC needs to act on a re-applied thermal profile before the
/// tachometers are worth sampling.
const AUTO_CURVE_SETTLE: Duration = Duration::from_millis(500);
/// Poll cadence while waiting for the EC curve to drive a tachometer.
const AUTO_CURVE_POLL: Duration = Duration::from_millis(250);
/// Poll attempts, bounding the observation window to ~2 s.
const AUTO_CURVE_POLLS: usize = 8;
/// CPU package temperature at or above which a stopped fan means the curve is
/// stalled rather than parked.
///
/// The EC legitimately stops the fans while the machine is cool
/// (`docs/hardware/AUTO_FAN_VALIDATION.md` §3.2), and the validation runbook
/// requires the curve to resume well before 70 °C (§5.2). 50 °C keeps a safety
/// margin without claiming the EC's undocumented activation threshold.
const AUTO_CURVE_STALL_TEMP_C: f32 = 50.0;

/// Verified write helper with exponential backoff retry.
/// Writes `target` to `path`, sleeps `initial_delay`, and checks read-back.
/// If read-back fails to match after `max_retries`, returns `VerificationFailed`.
pub fn write_and_verify(
    path: &Path,
    target: &str,
    max_retries: usize,
    initial_delay: Duration,
) -> Result<(), HardwareControlError> {
    let target_trimmed = target.trim();
    let mut delay = initial_delay;

    for _attempt in 1..=max_retries {
        fs::write(path, target_trimmed).map_err(|e| {
            HardwareControlError::IoError(format!("Write to {} failed: {e}", path.display()))
        })?;

        std::thread::sleep(delay);

        let read_back = fs::read_to_string(path).map_err(|e| {
            HardwareControlError::IoError(format!("Read-back from {} failed: {e}", path.display()))
        })?;

        if read_back.trim().eq_ignore_ascii_case(target_trimmed) {
            return Ok(());
        }

        delay = delay.saturating_mul(2);
    }

    let actual = fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_string();
    Err(HardwareControlError::VerificationFailed {
        target: target_trimmed.to_string(),
        actual,
        retries: max_retries,
    })
}

/// Backend hardware controller targeting sysfs interfaces under a configurable root directory.
#[derive(Debug, Clone)]
pub struct HardwareBackend {
    sysfs_root: PathBuf,
}

impl Default for HardwareBackend {
    fn default() -> Self {
        Self::new("/")
    }
}

impl HardwareBackend {
    /// Construct a new hardware backend using `root` as the base filesystem prefix.
    pub fn new<P: Into<PathBuf>>(root: P) -> Self {
        Self {
            sysfs_root: root.into(),
        }
    }

    /// Resolve base sysfs path by prefixing `sysfs_root`.
    fn resolve_path(&self, rel: &str) -> PathBuf {
        let trimmed = rel.trim_start_matches('/');
        self.sysfs_root.join(trimmed)
    }

    /// Discover the `pwm1_enable` control path for HP WMI fan control.
    pub fn find_fan_control_path(&self) -> Result<PathBuf, HardwareControlError> {
        // 1. Direct path check under /sys/devices/platform/hp-wmi/hwmon/hwmon*/pwm1_enable
        let hp_wmi_hwmon = self.resolve_path("sys/devices/platform/hp-wmi/hwmon");
        if hp_wmi_hwmon.is_dir()
            && let Ok(entries) = fs::read_dir(&hp_wmi_hwmon)
        {
            for entry in entries.flatten() {
                let pwm_path = entry.path().join("pwm1_enable");
                if pwm_path.exists() {
                    return Ok(pwm_path);
                }
            }
        }

        // 2. Fallback: search /sys/class/hwmon/hwmon* for name == "hp" or "hp-wmi" with pwm1_enable
        let class_hwmon = self.resolve_path("sys/class/hwmon");
        if class_hwmon.is_dir()
            && let Ok(entries) = fs::read_dir(&class_hwmon)
        {
            for entry in entries.flatten() {
                let dir = entry.path();
                let name_path = dir.join("name");
                let pwm_path = dir.join("pwm1_enable");

                if pwm_path.exists()
                    && let Ok(name) = fs::read_to_string(&name_path)
                {
                    let name_trim = name.trim();
                    if name_trim == "hp" || name_trim == "hp-wmi" {
                        return Ok(pwm_path);
                    }
                }
            }
        }

        Err(HardwareControlError::InterfaceMissing(
            "No writable pwm1_enable fan control interface found".to_string(),
        ))
    }

    /// Read current fan mode from sysfs.
    pub fn get_fan_mode(&self) -> Result<FanMode, HardwareControlError> {
        let path = self.find_fan_control_path()?;
        let content = fs::read_to_string(&path).map_err(|e| {
            HardwareControlError::IoError(format!("Failed to read {}: {e}", path.display()))
        })?;
        Ok(FanMode::from_sysfs(&content))
    }

    /// Read current fan RPMs from discovered fan tachometer interfaces.
    pub fn get_fan_rpms(&self) -> Vec<u32> {
        let mut fan_entries: Vec<(usize, PathBuf)> = Vec::new();
        // Check hp-wmi hwmon directory first, then fallback to sys/class/hwmon
        let search_dirs = [
            self.resolve_path("sys/devices/platform/hp-wmi/hwmon"),
            self.resolve_path("sys/class/hwmon"),
        ];

        for base in search_dirs {
            if !base.is_dir() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(&base) {
                for entry in entries.flatten() {
                    let dir = entry.path();
                    if let Ok(files) = fs::read_dir(&dir) {
                        for file in files.flatten() {
                            let name = file.file_name().to_string_lossy().to_string();
                            if let Some(idx) = name
                                .strip_suffix("_input")
                                .and_then(|p| p.strip_prefix("fan"))
                                .and_then(|s| s.parse::<usize>().ok())
                            {
                                fan_entries.push((idx, file.path()));
                            }
                        }
                    }
                    if !fan_entries.is_empty() {
                        break;
                    }
                }
            }
            if !fan_entries.is_empty() {
                break;
            }
        }

        fan_entries.sort_by_key(|(idx, _)| *idx);
        fan_entries.dedup_by_key(|(idx, _)| *idx);

        fan_entries
            .into_iter()
            .filter_map(|(_, path)| {
                fs::read_to_string(path)
                    .ok()
                    .and_then(|c| c.trim().parse::<u32>().ok())
            })
            .collect()
    }

    /// Read the DMI board name (`8A3D`, ...) when sysfs exposes it.
    fn board_name(&self) -> Option<String> {
        let path = self.resolve_path("sys/class/dmi/id/board_name");
        fs::read_to_string(path)
            .ok()
            .map(|name| name.trim().to_uppercase())
            .filter(|name| !name.is_empty())
    }

    /// `true` when this board's EC stalls on hp-wmi's `0x2E {0,0}` auto write
    /// and needs its EC thermal profile re-applied before the curve resumes.
    ///
    /// Fails closed: an unreadable DMI tree reports `false`, so unlisted boards
    /// keep plain `pwm1_enable` semantics.
    fn requires_thermal_profile_rearm(&self) -> bool {
        self.board_name()
            .is_some_and(|board| EC_THERMAL_PROFILE_BOARDS.contains(&board.as_str()))
    }

    /// `true` when a tachometer interface exists and every fan reports 0 RPM.
    fn fans_report_stopped(&self) -> bool {
        let rpms = self.get_fan_rpms();
        !rpms.is_empty() && rpms.iter().all(|rpm| *rpm == 0)
    }

    /// Sample CPU package temperature via the shared sensor registry.
    ///
    /// `None` means the machine exposes no readable CPU temperature sensor, so
    /// cooling demand cannot be judged and nothing is claimed about it.
    fn cpu_temp_celsius(&self) -> Option<f32> {
        let registry = SensorRegistry::scan_roots(
            &self.resolve_path("sys/class/hwmon"),
            &self.resolve_path("sys/firmware/acpi"),
        );
        registry.read_cpu_temp()
    }

    /// `true` when the fans are stopped while the CPU is hot enough that the EC
    /// curve must be driving them.
    fn auto_curve_stalled(&self) -> bool {
        self.fans_report_stopped()
            && self
                .cpu_temp_celsius()
                .is_some_and(|temp| temp >= AUTO_CURVE_STALL_TEMP_C)
    }

    /// Re-apply the active ACPI thermal profile to re-arm the EC fan curve.
    ///
    /// The value written is the one already active, so no thermal or power
    /// setting changes; the write exists purely to make the kernel program the
    /// EC thermal profile again. Kernels that map this board to Victus S run
    /// `0x10` + `0x1A` (the validated Windows step); kernels that do not map it
    /// run the generic thermal-profile write (`0x4C`). Neither emits
    /// `0x2E {0,0}`.
    fn reapply_thermal_profile(&self) -> Result<(), HardwareControlError> {
        let profile = self.get_power_profile()?;
        let path = self.resolve_path("sys/firmware/acpi/platform_profile");
        fs::write(&path, &profile).map_err(|e| {
            HardwareControlError::IoError(format!("Write to {} failed: {e}", path.display()))
        })?;
        tracing::info!(
            profile = %profile,
            "Re-applied the ACPI thermal profile to re-arm the EC fan curve"
        );
        Ok(())
    }

    /// Wait for the EC curve to actually drive the fans after an auto restore.
    ///
    /// Returns `Ok` as soon as any tachometer reports a non-zero speed, and
    /// when the fans are stopped while the machine is cool: the EC parks them
    /// at idle by design. Stopped fans with a hot CPU are a stalled curve, and
    /// that is never reported as a successful restore.
    fn wait_for_fan_curve(&self) -> Result<(), HardwareControlError> {
        for _ in 0..AUTO_CURVE_POLLS {
            let rpms = self.get_fan_rpms();
            if rpms.is_empty() || rpms.iter().any(|rpm| *rpm > 0) {
                // No tachometer to judge by, or the curve is driving a fan.
                return Ok(());
            }
            if !self.auto_curve_stalled() {
                return Ok(());
            }
            std::thread::sleep(AUTO_CURVE_POLL);
        }

        Err(HardwareControlError::VerificationFailed {
            target: "auto".to_string(),
            actual: "fans report 0 RPM with the CPU above 50 °C: the EC did not \
                     resume its automatic curve"
                .to_string(),
            retries: AUTO_CURVE_POLLS,
        })
    }

    /// Hand cooling back to the EC and prove that it took over.
    ///
    /// `mode_written` is `true` when this call wrote `pwm1_enable`, i.e. when
    /// the kernel just sent the `0x2E {0,0}` sentinel that stalls this board.
    /// The re-arm must then run unconditionally: fans are still coasting down
    /// from the previous override, so the stall is not observable yet.
    fn restore_auto_fan_curve(&self, mode_written: bool) -> Result<(), HardwareControlError> {
        let rearm_required = mode_written || self.auto_curve_stalled();
        let mut rearm_error = None;

        if rearm_required {
            if let Err(e) = self.reapply_thermal_profile() {
                tracing::warn!(
                    error = %e,
                    "Could not re-apply the thermal profile; relying on tachometer verification"
                );
                rearm_error = Some(e);
            }
            std::thread::sleep(AUTO_CURVE_SETTLE);
        }

        match self.wait_for_fan_curve() {
            Ok(()) => Ok(()),
            // A stalled fan is the real failure; a failed re-arm explains why.
            Err(stall) => Err(rearm_error.unwrap_or(stall)),
        }
    }

    /// Set fan mode with verification.
    /// Strictly supports "auto" and "max" in v1.
    pub fn set_fan_mode(&self, mode_str: &str) -> Result<String, HardwareControlError> {
        let target_mode = FanMode::parse_requested(mode_str)?;
        let sysfs_val = target_mode.as_sysfs_value().ok_or_else(|| {
            HardwareControlError::UnsupportedMode(format!(
                "Mode '{mode_str}' has no valid sysfs mapping"
            ))
        })?;

        let path = self.find_fan_control_path()?;

        // Writing `pwm1_enable` is not free: hp-wmi re-runs the full fan
        // sequence on every write, including the `0x2E {0,0}` sentinel that
        // stalls the EC on affected boards. An already-active `auto` has
        // nothing to change and must not be written again.
        let already_active = self
            .get_fan_mode()
            .ok()
            .is_some_and(|current| current == target_mode);
        let auto_already_active = already_active && target_mode == FanMode::Auto;

        if !auto_already_active {
            write_and_verify(&path, sysfs_val, 3, Duration::from_millis(50))?;
        }

        if target_mode == FanMode::Auto && self.requires_thermal_profile_rearm() {
            self.restore_auto_fan_curve(!auto_already_active)?;
        }

        // Re-read confirmed mode
        let confirmed = self.get_fan_mode()?;
        Ok(confirmed.as_str().to_string())
    }

    /// Read advertised ACPI platform profile choices.
    pub fn get_power_profile_choices(&self) -> Result<Vec<String>, HardwareControlError> {
        let path = self.resolve_path("sys/firmware/acpi/platform_profile_choices");
        if !path.exists() {
            return Err(HardwareControlError::InterfaceMissing(
                "ACPI platform_profile_choices interface not found".to_string(),
            ));
        }

        let content = fs::read_to_string(&path).map_err(|e| {
            HardwareControlError::IoError(format!("Failed to read {}: {e}", path.display()))
        })?;

        let choices: Vec<String> = content
            .split_whitespace()
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .collect();

        Ok(choices)
    }

    /// Read currently active ACPI platform profile.
    pub fn get_power_profile(&self) -> Result<String, HardwareControlError> {
        let path = self.resolve_path("sys/firmware/acpi/platform_profile");
        if !path.exists() {
            return Err(HardwareControlError::InterfaceMissing(
                "ACPI platform_profile interface not found".to_string(),
            ));
        }

        let content = fs::read_to_string(&path).map_err(|e| {
            HardwareControlError::IoError(format!("Failed to read {}: {e}", path.display()))
        })?;

        Ok(content.trim().to_string())
    }

    /// Set ACPI platform profile with verification against advertised choices.
    pub fn set_power_profile(&self, requested: &str) -> Result<String, HardwareControlError> {
        if requested.contains('\n')
            || requested.contains('\r')
            || requested.contains('/')
            || requested.contains('\0')
        {
            return Err(HardwareControlError::InvalidParameter(format!(
                "Invalid power profile name '{requested}': contains illegal characters"
            )));
        }

        let target = requested.trim().to_lowercase();
        if target.is_empty() {
            return Err(HardwareControlError::InvalidParameter(
                "Power profile name cannot be empty".to_string(),
            ));
        }

        let choices = self.get_power_profile_choices()?;
        if !choices.iter().any(|c| c.eq_ignore_ascii_case(&target)) {
            return Err(HardwareControlError::InvalidParameter(format!(
                "Profile '{target}' is not advertised by platform_profile_choices ({:?})",
                choices
            )));
        }

        let path = self.resolve_path("sys/firmware/acpi/platform_profile");
        write_and_verify(&path, &target, 3, Duration::from_millis(50))?;

        let confirmed = self.get_power_profile()?;
        Ok(confirmed)
    }

    /// Apply a combined preset (Quiet, Balanced, Gaming) coordinating power profile and fan mode.
    /// Returns a structured `PresetResult` detailing what was applied without false claims of atomicity.
    pub fn apply_preset(&self, preset_name: &str) -> Result<PresetResult, HardwareControlError> {
        let normalized = preset_name.trim().to_lowercase();
        let choices = self.get_power_profile_choices().unwrap_or_default();

        let (target_power, target_fan) = match normalized.as_str() {
            "gaming" => ("performance", "max"),
            "balanced" => ("balanced", "auto"),
            "quiet" => {
                // If "quiet" is supported, use it; otherwise fallback to "cool" or "low-power"
                if choices.iter().any(|c| c == "quiet") {
                    ("quiet", "auto")
                } else if choices.iter().any(|c| c == "cool") {
                    ("cool", "auto")
                } else if choices.iter().any(|c| c == "low-power") {
                    ("low-power", "auto")
                } else {
                    ("balanced", "auto")
                }
            }
            other => {
                return Err(HardwareControlError::InvalidParameter(format!(
                    "Unknown preset '{other}'. Supported presets are 'quiet', 'balanced', 'gaming'"
                )));
            }
        };

        let mut power_applied = false;
        let mut confirmed_power_profile = None;
        let mut fan_applied = false;
        let mut confirmed_fan_mode = None;
        let mut error_messages = Vec::new();

        // 1. Apply power profile
        match self.set_power_profile(target_power) {
            Ok(confirmed) => {
                power_applied = true;
                confirmed_power_profile = Some(confirmed);
            }
            Err(e) => error_messages.push(format!("Power profile '{target_power}' failed: {e}")),
        }

        // 2. Apply fan mode
        match self.set_fan_mode(target_fan) {
            Ok(confirmed) => {
                fan_applied = true;
                confirmed_fan_mode = Some(confirmed);
            }
            Err(e) => error_messages.push(format!("Fan mode '{target_fan}' failed: {e}")),
        }

        let partial_success = (power_applied != fan_applied) && (power_applied || fan_applied);
        let message = if power_applied && fan_applied {
            format!(
                "Preset '{normalized}' successfully applied (profile: {target_power}, fan: {target_fan})"
            )
        } else if partial_success {
            format!(
                "Preset '{normalized}' partially applied. {}",
                error_messages.join("; ")
            )
        } else {
            format!(
                "Preset '{normalized}' failed. {}",
                error_messages.join("; ")
            )
        };

        // Neither leg applied: the D-Bus call must fail, not return success with
        // a message that happens to contain the word "failed".
        if !power_applied && !fan_applied {
            return Err(HardwareControlError::VerificationFailed {
                target: normalized,
                actual: error_messages.join("; "),
                retries: 0,
            });
        }

        Ok(PresetResult {
            preset_name: normalized,
            power_applied,
            confirmed_power_profile,
            fan_applied,
            confirmed_fan_mode,
            display_applied: false,
            confirmed_refresh_rate: None,
            partial_success,
            message,
            power_profile_status: if power_applied {
                Some(PowerProfileStatus::ProfileVerified)
            } else {
                None
            },
        })
    }

    /// Discover the active RGB lighting interface variant and path (RGB-01).
    pub fn find_rgb_interface(
        &self,
    ) -> Result<(crate::hardware::rgb::RgbInterfaceVariant, PathBuf), HardwareControlError> {
        // 1. FourZone: /sys/devices/platform/hp-wmi/rgb_zones/zone00
        let four_zone_dir = self.resolve_path("sys/devices/platform/hp-wmi/rgb_zones");
        if four_zone_dir.join("zone00").exists() {
            return Ok((
                crate::hardware::rgb::RgbInterfaceVariant::FourZone,
                four_zone_dir,
            ));
        }

        // 2. Legacy: /sys/devices/platform/hp-wmi/keyboardleds
        let legacy = self.resolve_path("sys/devices/platform/hp-wmi/keyboardleds");
        if legacy.exists() {
            return Ok((crate::hardware::rgb::RgbInterfaceVariant::Legacy, legacy));
        }

        // 3. KernelPatch: /sys/class/leds/hp_omen::kbd_backlight/zone_colors
        let kernel_patch = self.resolve_path("sys/class/leds/hp_omen::kbd_backlight/zone_colors");
        if kernel_patch.exists() {
            return Ok((
                crate::hardware::rgb::RgbInterfaceVariant::KernelPatch,
                kernel_patch,
            ));
        }

        Err(HardwareControlError::InterfaceMissing(
            "No supported HP keyboard RGB interface detected".to_string(),
        ))
    }

    /// Read active 4-zone colors from sysfs (if supported by active interface variant).
    pub fn get_rgb_colors(&self) -> Result<[crate::rgb::RgbColor; 4], HardwareControlError> {
        let (variant, path) = self.find_rgb_interface()?;
        match variant {
            crate::hardware::rgb::RgbInterfaceVariant::FourZone => {
                let mut colors = [crate::rgb::RgbColor::default(); 4];
                for (i, slot) in colors.iter_mut().enumerate() {
                    let zone_path = path.join(format!("zone0{i}"));
                    let content = fs::read_to_string(&zone_path).map_err(|e| {
                        HardwareControlError::IoError(format!(
                            "Failed to read {}: {e}",
                            zone_path.display()
                        ))
                    })?;
                    *slot = crate::rgb::RgbColor::from_hex(&content)
                        .map_err(|e| HardwareControlError::InvalidParameter(e.to_string()))?;
                }
                Ok(colors)
            }
            crate::hardware::rgb::RgbInterfaceVariant::Legacy => {
                let content = fs::read_to_string(&path).map_err(|e| {
                    HardwareControlError::IoError(format!("Failed to read {}: {e}", path.display()))
                })?;
                let trimmed = content.trim();
                if trimmed.len() != 24 {
                    return Err(HardwareControlError::InvalidParameter(format!(
                        "Legacy keyboardleds returned invalid length (expected 24, got {})",
                        trimmed.len()
                    )));
                }
                let mut colors = [crate::rgb::RgbColor::default(); 4];
                for i in 0..4 {
                    let hex_slice = &trimmed[i * 6..(i + 1) * 6];
                    colors[i] = crate::rgb::RgbColor::from_hex(hex_slice)
                        .map_err(|e| HardwareControlError::InvalidParameter(e.to_string()))?;
                }
                Ok(colors)
            }
            crate::hardware::rgb::RgbInterfaceVariant::KernelPatch => {
                let bytes = fs::read(&path).map_err(|e| {
                    HardwareControlError::IoError(format!("Failed to read {}: {e}", path.display()))
                })?;
                if bytes.len() != 12 {
                    return Err(HardwareControlError::InvalidParameter(format!(
                        "KernelPatch zone_colors returned invalid length (expected 12 bytes, got {})",
                        bytes.len()
                    )));
                }
                let mut colors = [crate::rgb::RgbColor::default(); 4];
                for i in 0..4 {
                    colors[i] =
                        crate::rgb::RgbColor::new(bytes[i * 3], bytes[i * 3 + 1], bytes[i * 3 + 2]);
                }
                Ok(colors)
            }
        }
    }

    /// Apply 4-zone colors to hardware using the discovered variant with verification (RGB-08).
    pub fn apply_rgb_hardware(
        &self,
        colors: &[crate::rgb::RgbColor; 4],
    ) -> Result<(), HardwareControlError> {
        let (variant, path) = self.find_rgb_interface()?;
        match variant {
            crate::hardware::rgb::RgbInterfaceVariant::FourZone => {
                for (i, color) in colors.iter().enumerate() {
                    let zone_path = path.join(format!("zone0{i}"));
                    let hex = color.to_hex_raw();
                    write_and_verify(&zone_path, &hex, 3, Duration::from_millis(10))?;
                }
                Ok(())
            }
            crate::hardware::rgb::RgbInterfaceVariant::Legacy => {
                let payload = format!(
                    "{}{}{}{}",
                    colors[0].to_hex_raw(),
                    colors[1].to_hex_raw(),
                    colors[2].to_hex_raw(),
                    colors[3].to_hex_raw()
                );
                write_and_verify(&path, &payload, 3, Duration::from_millis(10))?;
                Ok(())
            }
            crate::hardware::rgb::RgbInterfaceVariant::KernelPatch => {
                let bytes: [u8; 12] = [
                    colors[0].r,
                    colors[0].g,
                    colors[0].b,
                    colors[1].r,
                    colors[1].g,
                    colors[1].b,
                    colors[2].r,
                    colors[2].g,
                    colors[2].b,
                    colors[3].r,
                    colors[3].g,
                    colors[3].b,
                ];
                fs::write(&path, bytes).map_err(|e| {
                    HardwareControlError::IoError(format!(
                        "Write to {} failed: {e}",
                        path.display()
                    ))
                })?;
                let read_back = fs::read(&path).map_err(|e| {
                    HardwareControlError::IoError(format!(
                        "Read-back from {} failed: {e}",
                        path.display()
                    ))
                })?;
                if read_back != bytes {
                    return Err(HardwareControlError::VerificationFailed {
                        target: format!("{bytes:?}"),
                        actual: format!("{read_back:?}"),
                        retries: 1,
                    });
                }
                Ok(())
            }
        }
    }
}
