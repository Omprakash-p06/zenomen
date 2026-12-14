//! Fine-grained GPUI state entities bridging `AppState` and `AppCommand` to views.
//!
//! Splitting UI state into [`ShellEntity`], [`TelemetryEntity`], and
//! [`HardwareControlEntity`] ensures 1 Hz telemetry ticks only invalidate
//! telemetry-bound views instead of re-laying out the sidebar or settings forms.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};

use crate::config::AppConfig;
use crate::core::events::{AppCommand, ScreenId};
use crate::core::state::AppState;
use crate::core::telemetry::TelemetryHistory;
use crate::hardware::registry::SensorRegistry;
use crate::hardware::rgb::RgbInterfaceVariant;
use crate::hardware::{HardwareCapabilities, TelemetrySnapshot, ZenomenMemoryTelemetry};
use crate::rgb::RgbProfile;
use crate::service::client::ServiceConnectionStatus;
use crate::service::types::PresetResult;
use crate::update::UpdateStatus;

/// Queue an [`AppCommand`] without ever blocking the GPUI main thread.
pub fn dispatch_command(sender: Option<&SyncSender<AppCommand>>, command: AppCommand) {
    let Some(sender) = sender else {
        return;
    };
    match sender.try_send(command) {
        Ok(()) => {}
        Err(TrySendError::Full(dropped)) => {
            tracing::debug!(?dropped, "command queue full; request dropped");
        }
        Err(TrySendError::Disconnected(dropped)) => {
            tracing::warn!(?dropped, "command receiver is gone; request dropped");
        }
    }
}

/// Shell navigation, preferences, update status, and window-lifecycle state.
#[derive(Clone)]
pub struct ShellEntity {
    pub active_screen: ScreenId,
    pub provider_mode: String,
    pub provider_label: String,
    pub config: AppConfig,
    pub config_corrupt_notice: Option<String>,
    pub update_status: UpdateStatus,
    pub can_install_update: bool,
    pub export_status: String,
    pub close_to_tray: Arc<AtomicBool>,
    pub restart_requested: Arc<AtomicBool>,
    pub command_sender: Option<SyncSender<AppCommand>>,
}

impl ShellEntity {
    pub fn new(
        provider_mode: impl Into<String>,
        provider_label: impl Into<String>,
        config: AppConfig,
        corrupt_notice: Option<String>,
        close_to_tray: Arc<AtomicBool>,
        restart_requested: Arc<AtomicBool>,
        command_sender: Option<SyncSender<AppCommand>>,
    ) -> Self {
        close_to_tray.store(config.general.close_to_tray, Ordering::Relaxed);
        Self {
            active_screen: ScreenId::Overview,
            provider_mode: provider_mode.into(),
            provider_label: provider_label.into(),
            config,
            config_corrupt_notice: corrupt_notice,
            update_status: UpdateStatus::Unknown,
            can_install_update: {
                #[cfg(all(target_os = "linux", feature = "ui", target_arch = "x86_64"))]
                {
                    crate::update::supports_install()
                }
                #[cfg(not(all(target_os = "linux", feature = "ui", target_arch = "x86_64")))]
                {
                    false
                }
            },
            export_status: String::new(),
            close_to_tray,
            restart_requested,
            command_sender,
        }
    }

    pub fn send(&self, cmd: AppCommand) {
        dispatch_command(self.command_sender.as_ref(), cmd);
    }

    pub fn navigate(&mut self, screen: ScreenId) {
        self.active_screen = screen;
        self.send(AppCommand::Navigate(screen));
    }
}

/// 1 Hz live telemetry, chart history buffers, and global health status text.
#[derive(Clone)]
pub struct TelemetryEntity {
    pub capabilities: HardwareCapabilities,
    pub latest_snapshot: Option<TelemetrySnapshot>,
    pub history_window: usize,
    pub history: TelemetryHistory,
    pub last_sampling_error: Option<String>,
    pub memory_telemetry: ZenomenMemoryTelemetry,
    pub status_text: String,
    pub is_degraded: bool,
}

impl TelemetryEntity {
    pub fn from_state(state: &AppState) -> Self {
        Self {
            capabilities: state.capabilities,
            latest_snapshot: state.latest_snapshot.clone(),
            history_window: state.history_window,
            history: state.history.clone(),
            last_sampling_error: state.last_sampling_error.clone(),
            memory_telemetry: state.memory_telemetry.clone(),
            status_text: state.status_text(),
            is_degraded: state.is_degraded(),
        }
    }

    pub fn sync_from_state(&mut self, state: &AppState) {
        self.capabilities = state.capabilities;
        self.latest_snapshot = state.latest_snapshot.clone();
        self.history_window = state.history_window;
        self.history = state.history.clone();
        self.last_sampling_error = state.last_sampling_error.clone();
        self.memory_telemetry = state.memory_telemetry.clone();
        self.status_text = state.status_text();
        self.is_degraded = state.is_degraded();
    }
}

/// On-demand hardware control state (fan mode, power profiles, RGB, daemon status).
#[derive(Clone)]
pub struct HardwareControlEntity {
    pub capabilities: HardwareCapabilities,
    pub service_status: ServiceConnectionStatus,
    pub polkit_status: String,
    pub fan_mode: String,
    pub pending_fan_mode: Option<String>,
    pub active_power_profile: String,
    pub power_profile_verified: bool,
    pub power_profile_choices: Vec<String>,
    pub pending_power_profile: Option<String>,
    pub last_preset_result: Option<PresetResult>,
    pub active_preset: Option<String>,
    pub display_refresh_rate: Option<u32>,
    pub last_control_error: Option<String>,
    pub active_rgb_profile: Option<RgbProfile>,
    pub rgb_power_enabled: bool,
    pub rgb_variant: Option<RgbInterfaceVariant>,
    pub is_windows: bool,
}

impl HardwareControlEntity {
    pub fn from_state(state: &AppState, is_windows: bool) -> Self {
        Self {
            capabilities: state.capabilities,
            service_status: state.service_status.clone(),
            polkit_status: state.polkit_status.clone(),
            fan_mode: state.fan_mode.clone(),
            pending_fan_mode: state.pending_fan_mode.clone(),
            active_power_profile: state.active_power_profile.clone(),
            power_profile_verified: state.power_profile_verified,
            power_profile_choices: state.power_profile_choices.clone(),
            pending_power_profile: None,
            last_preset_result: state.last_preset_result.clone(),
            active_preset: state.active_preset.clone(),
            display_refresh_rate: state.display_refresh_rate,
            last_control_error: state.last_control_error.clone(),
            active_rgb_profile: state.active_rgb_profile.clone(),
            rgb_power_enabled: state.rgb_power_enabled,
            rgb_variant: state.rgb_variant,
            is_windows,
        }
    }

    pub fn sync_from_state(&mut self, state: &AppState) {
        self.capabilities = state.capabilities;
        self.service_status = state.service_status.clone();
        self.polkit_status = state.polkit_status.clone();
        self.fan_mode = state.fan_mode.clone();
        self.pending_fan_mode = state.pending_fan_mode.clone();
        self.active_power_profile = state.active_power_profile.clone();
        self.power_profile_verified = state.power_profile_verified;
        self.power_profile_choices = state.power_profile_choices.clone();
        self.last_preset_result = state.last_preset_result.clone();
        self.active_preset = state.active_preset.clone();
        self.display_refresh_rate = state.display_refresh_rate;
        self.last_control_error = state.last_control_error.clone();
        self.active_rgb_profile = state.active_rgb_profile.clone();
        self.rgb_power_enabled = state.rgb_power_enabled;
        self.rgb_variant = state.rgb_variant;
    }
}

/// Thread-safe handle to the canonical `AppState` and optional Linux `SensorRegistry`
/// for background diagnostics export.
pub type SharedDiagnosticsContext = Arc<std::sync::Mutex<(AppState, Option<Arc<SensorRegistry>>)>>;
