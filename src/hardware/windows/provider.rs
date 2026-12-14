//! Windows native hardware provider implementation (WIN-01).

use std::sync::Mutex;

use crate::hardware::network::NetworkSampler;
use crate::hardware::provider::{HardwareCapabilities, HardwareProvider, TelemetrySnapshot};
use crate::hardware::windows::{battery, cpu, gpu, memory, network, sensors};

/// Native hardware monitoring provider for Windows 10/11 systems (WIN-01).
pub struct WindowsHardwareProvider {
    cpu_sampler: Mutex<cpu::WindowsCpuSampler>,
    network_sampler: Mutex<NetworkSampler>,
    cpu_model: String,
    primary_gpu: Option<gpu::GpuAdapterInfo>,
    gpu_collector: Mutex<gpu::GpuPerformanceCollector>,
    has_battery: bool,
    board_profile: Option<crate::service::windows::profiles::BoardProfile>,
}

impl WindowsHardwareProvider {
    /// Create a new `WindowsHardwareProvider` initializing hardware discovery.
    pub fn new() -> Self {
        let cpu_model = cpu::read_cpu_model().unwrap_or_else(|| "Unknown CPU".to_string());

        let adapters = gpu::enumerate_gpu_adapters();
        // Prefer discrete GPU if present, else first adapter
        let primary_gpu = adapters
            .iter()
            .find(|a| a.is_discrete())
            .or_else(|| adapters.first())
            .cloned();

        let has_battery = battery::read_battery_presence();

        let board_id = crate::hardware::windows::device::read_board_id();
        let board_profile = board_id
            .as_deref()
            .and_then(crate::service::windows::profiles::resolve_board_profile);

        #[allow(
            unused_mut,
            reason = "sampler is mutated only when #[cfg(windows)] records initial times"
        )]
        let mut sampler = cpu::WindowsCpuSampler::new();
        #[cfg(windows)]
        if let Some(initial_times) = cpu::query_system_times() {
            sampler.record_initial(initial_times);
        }

        Self {
            cpu_sampler: Mutex::new(sampler),
            network_sampler: Mutex::new(NetworkSampler::new()),
            cpu_model,
            primary_gpu,
            gpu_collector: Mutex::new(gpu::GpuPerformanceCollector::new()),
            has_battery,
            board_profile,
        }
    }
}

impl Default for WindowsHardwareProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl HardwareProvider for WindowsHardwareProvider {
    fn capabilities(&self) -> HardwareCapabilities {
        let (fan_rpm, fan_control, power_profiles, rgb_lighting, rgb_variant) =
            if let Some(ref board) = self.board_profile {
                let variant = match board.rgb_zone_count {
                    4 => Some(crate::hardware::rgb::RgbInterfaceVariant::FourZone),
                    1 => Some(crate::hardware::rgb::RgbInterfaceVariant::Legacy),
                    _ => None,
                };
                let has_power = board.thermal_profile_source
                    != crate::service::windows::profiles::ThermalProfileSource::None
                    && !board.supported_power_profiles.is_empty();
                (
                    board.fan_count > 0,
                    board.has_max_fan || board.has_custom_curves,
                    has_power,
                    board.rgb_zone_count > 0,
                    variant,
                )
            } else {
                (false, false, false, false, None)
            };

        HardwareCapabilities {
            cpu_metrics: true,
            gpu_metrics: self.primary_gpu.is_some(),
            ram_metrics: true,
            fan_rpm,
            fan_control,
            power_profiles,
            rgb_lighting,
            rgb_variant,
            battery_metrics: self.has_battery,
        }
    }

    fn sample_telemetry(&self) -> Result<TelemetrySnapshot, String> {
        let mut sampler = self
            .cpu_sampler
            .lock()
            .map_err(|e| format!("CPU sampler lock poisoned: {e}"))?;

        let cpu_utilization = cpu::read_cpu_utilization(&mut sampler).unwrap_or(0.0);
        let cpu_frequency_mhz = cpu::read_cpu_frequency().unwrap_or(0.0) as u32;

        let (ram_used_mb, ram_total_mb) = memory::read_ram_usage();
        let (cpu_temp_c, gpu_temp_c) = sensors::read_temperature_sensors();

        let mut gpu_collector = self
            .gpu_collector
            .lock()
            .map_err(|e| format!("GPU collector lock poisoned: {e}"))?;

        let (gpu_name, gpu_utilization) = if let Some(ref gpu) = self.primary_gpu {
            (Some(gpu.name.clone()), gpu_collector.sample_utilization())
        } else {
            (None, None)
        };

        let battery = battery::sample_battery_telemetry();

        // Network throughput from GetIfTable2 cumulative octet counters. A
        // poisoned sampler lock degrades to "unavailable" rates rather than
        // failing the whole sample.
        let (network_download_bps, network_upload_bps) = match (
            network::read_network_counters(),
            self.network_sampler.lock(),
        ) {
            (Some((rx_bytes, tx_bytes)), Ok(mut sampler)) => sampler.sample(rx_bytes, tx_bytes),
            _ => (None, None),
        };

        let (fan_mode, power_profile, power_profiles) = if let Some(ref board) = self.board_profile
        {
            let (p_first, p_list) = if board.thermal_profile_source
                != crate::service::windows::profiles::ThermalProfileSource::None
            {
                let first = board
                    .supported_power_profiles
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "balanced".to_string());
                (first, board.supported_power_profiles.clone())
            } else {
                (String::new(), Vec::new())
            };
            ("auto".to_string(), p_first, p_list)
        } else {
            (String::new(), String::new(), Vec::new())
        };

        Ok(TelemetrySnapshot {
            cpu_name: self.cpu_model.clone(),
            cpu_utilization,
            cpu_temperature_c: cpu_temp_c,
            cpu_frequency_mhz,
            gpu_name,
            gpu_utilization,
            gpu_temperature_c: gpu_temp_c,
            ram_total_mb: ram_total_mb.unwrap_or(0) as u64,
            ram_used_mb: ram_used_mb.unwrap_or(0) as u64,
            fan_rpms: sensors::read_fan_rpms(),
            fan_mode,
            power_profile,
            power_profiles,
            rgb_profile: None,
            battery,
            network_download_bps,
            network_upload_bps,
        })
    }
}
