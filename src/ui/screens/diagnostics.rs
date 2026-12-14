//! System diagnostics inspection screen model and GPUI view.

use crate::core::diagnostics::DiagnosticsReport;
use crate::core::state::AppState;
use crate::hardware::registry::SensorRegistry;

#[cfg(feature = "gpui-ui")]
use crate::core::events::AppCommand;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::action_button::{ButtonVariant, render_action_button};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::section_card::section_card;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::status_pill::{StatusTone, render_status_pill};
#[cfg(feature = "gpui-ui")]
use crate::ui::entities::{
    HardwareControlEntity, SharedDiagnosticsContext, ShellEntity, TelemetryEntity,
};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticsScreen {
    pub service_name: String,
    pub service_status: String,
    pub authorization_status: String,
    pub detected_sensors: Vec<String>,
    pub export_status: Option<String>,
}

impl DiagnosticsScreen {
    pub fn from_state(state: &AppState, registry: Option<&SensorRegistry>) -> Self {
        let mut detected_sensors = Vec::new();
        if let Some(reg) = registry {
            if let Some(cpu) = &reg.cpu_temp {
                detected_sensors.push(format!("CPU: {} [{}]", cpu.driver, cpu.label));
            }
            for fan in &reg.fan_tachometers {
                detected_sensors.push(format!("Fan {}: [{}]", fan.index, fan.label));
            }
        }

        Self {
            service_name: "Hardware Service".to_string(),
            service_status: state.service_status.description().to_string(),
            authorization_status: state.polkit_status.clone(),
            detected_sensors,
            export_status: None,
        }
    }

    pub fn generate_report(
        &self,
        state: &AppState,
        registry: Option<&SensorRegistry>,
    ) -> DiagnosticsReport {
        crate::core::collect_diagnostics(state, registry)
    }
}

#[cfg(feature = "gpui-ui")]
pub struct DiagnosticsView {
    telemetry: Entity<TelemetryEntity>,
    hw: Entity<HardwareControlEntity>,
    shell: Entity<ShellEntity>,
    diag_ctx: SharedDiagnosticsContext,
}

#[cfg(feature = "gpui-ui")]
impl DiagnosticsView {
    pub fn new(
        telemetry: Entity<TelemetryEntity>,
        hw: Entity<HardwareControlEntity>,
        shell: Entity<ShellEntity>,
        diag_ctx: SharedDiagnosticsContext,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&telemetry, |_, _, cx| cx.notify()).detach();
        cx.observe(&hw, |_, _, cx| cx.notify()).detach();
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        Self {
            telemetry,
            hw,
            shell,
            diag_ctx,
        }
    }
}

#[cfg(feature = "gpui-ui")]
fn kv_row(label: &'static str, value: SharedString, mono: bool, cx: &App) -> impl IntoElement {
    let theme = Theme::global(cx);
    let c = theme.colors;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(180.0))
                .text_size(px(theme.typography.label_px))
                .font_family(theme.typography.font_ui)
                .text_color(c.text_secondary)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .truncate()
                .text_size(px(theme.typography.body_px))
                .font_family(if mono {
                    theme.typography.font_mono
                } else {
                    theme.typography.font_ui
                })
                .text_color(c.text_primary)
                .child(value),
        )
}

#[cfg(feature = "gpui-ui")]
impl Render for DiagnosticsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let c = theme.colors;
        let t = self.telemetry.read(cx).clone();
        let hw = self.hw.read(cx).clone();
        let sh = self.shell.read(cx).clone();

        let (report, fan_count) = {
            let guard = self.diag_ctx.lock().unwrap_or_else(|p| p.into_inner());
            let r = crate::core::collect_diagnostics(&guard.0, guard.1.as_deref());
            let fc = guard
                .1
                .as_ref()
                .map(|reg| reg.fan_tachometers.len())
                .unwrap_or(r.fan_sensors.len());
            (r, fc)
        };

        let model_name = report
            .product_name
            .clone()
            .or_else(|| report.sys_vendor.clone())
            .unwrap_or_else(|| "Unknown".to_string());
        let cpu_sensor = report.cpu_sensor.clone().unwrap_or_else(|| {
            if hw.is_windows {
                "Unavailable (unprivileged ring-3)".to_string()
            } else {
                "None detected".to_string()
            }
        });

        let bindings_card = section_card("System & Sensor Bindings", cx)
            .child(kv_row(
                "OS / Kernel:",
                format!("{} ({})", report.os_name, report.kernel_version).into(),
                false,
                cx,
            ))
            .child(kv_row("Model / Vendor:", model_name.into(), false, cx))
            .child(kv_row(
                "CPU temperature sensor:",
                cpu_sensor.into(),
                true,
                cx,
            ))
            .child(kv_row(
                "Tachometers:",
                format!("{fan_count} fan tachometer(s) detected").into(),
                false,
                cx,
            ));

        let service_connected = hw.service_status.is_connected();
        let service_title = if hw.is_windows {
            "Hardware Control Service (ZenOmenHardwareService)"
        } else {
            "Hardware Control Service (com.zenomen.Hardware1)"
        };
        let auth_label = if hw.is_windows {
            "Authorization:"
        } else {
            "Polkit Permissions:"
        };
        let isolation_label = if hw.is_windows {
            "Pipe Security:"
        } else {
            "Sandboxing:"
        };
        let isolation_text = if hw.is_windows {
            r"DACL: SYSTEM, Administrators, Interactive Users | Named Pipe: \\.\pipe\ZenOmen.Hardware.v1"
        } else {
            "ProtectSystem=strict, ReadWritePaths=/sys/devices/platform/hp-wmi /sys/firmware/acpi"
        };
        let shell_elev = self.shell.clone();

        let service_card = section_card(service_title, cx)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(180.0))
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_secondary)
                            .child("Service Status:"),
                    )
                    .child(render_status_pill(
                        if service_connected {
                            StatusTone::Cool
                        } else {
                            StatusTone::Unavailable
                        },
                        hw.service_status.description(),
                        None,
                        false,
                        cx,
                    ))
                    .when(!service_connected, |el| {
                        el.child(render_action_button(
                            "diag-enable-service",
                            "Enable Service",
                            ButtonVariant::Secondary,
                            true,
                            false,
                            None,
                            move |_, _, cx| {
                                shell_elev
                                    .read(cx)
                                    .send(AppCommand::RequestServiceElevation);
                            },
                            cx,
                        ))
                    }),
            )
            .child(kv_row(
                auth_label,
                hw.polkit_status.clone().into(),
                false,
                cx,
            ))
            .child(kv_row(isolation_label, isolation_text.into(), true, cx));

        // Capability Summary table
        let caps = t.capabilities;
        let is_win = hw.is_windows;
        let cap_rows = [
            (
                "CPU metrics",
                caps.has_cpu_metrics(),
                if is_win {
                    "PDH CPU performance counters unavailable."
                } else {
                    "No CPU temperature hwmon device (coretemp/k10temp) found."
                },
            ),
            (
                "GPU metrics",
                caps.has_gpu_metrics(),
                if is_win {
                    "No DirectX/DXGI adapter or NVAPI device detected."
                } else {
                    "No NVIDIA nvidia-smi or supported DRM card detected."
                },
            ),
            (
                "RAM metrics",
                caps.has_ram_metrics(),
                if is_win {
                    "GlobalMemoryStatusEx query failed."
                } else {
                    "/proc/meminfo could not be read."
                },
            ),
            (
                "Fan speed (RPM)",
                caps.has_fan_rpm(),
                if is_win {
                    "HP BIOS does not expose hardware tachometer RPM readings on Windows."
                } else {
                    "No fan tachometer found in hwmon."
                },
            ),
            (
                "Fan control",
                caps.has_fan_control(),
                if is_win {
                    "HP WMI fan control interface not exposed or service offline."
                } else {
                    "hp-wmi exposes no writable pwm1_enable here."
                },
            ),
            (
                "Power profiles",
                caps.has_power_profiles(),
                if is_win {
                    "HP WMI thermal profile interface not exposed or service offline."
                } else {
                    "ACPI platform_profile sysfs interface not exposed."
                },
            ),
            (
                "RGB lighting",
                caps.has_rgb_lighting(),
                if is_win {
                    "HP WMI 4-zone or omen-rgb interface not detected."
                } else {
                    "No supported OMEN 4-zone or legacy interface detected."
                },
            ),
            (
                "Battery",
                caps.has_battery_metrics(),
                if is_win {
                    "GetSystemPowerStatus query failed."
                } else {
                    "No /sys/class/power_supply battery device found."
                },
            ),
        ];

        let mut cap_card = section_card("Capability summary", cx).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_2()
                .child(
                    div()
                        .w(px(170.0))
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_secondary)
                        .child("Sensor interface"),
                )
                .child(
                    div()
                        .w(px(130.0))
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_secondary)
                        .child("Status"),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_secondary)
                        .child("Missing interface"),
                ),
        );

        for (idx, (name, ok, reason)) in cap_rows.into_iter().enumerate() {
            cap_card = cap_card.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .h(px(36.0))
                    .px_2()
                    .rounded_sm()
                    .bg(if idx.is_multiple_of(2) {
                        c.bg_canvas
                    } else {
                        c.transparent
                    })
                    .child(
                        div()
                            .w(px(170.0))
                            .text_size(px(theme.typography.body_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_primary)
                            .child(name),
                    )
                    .child(div().w(px(130.0)).child(render_status_pill(
                        if ok {
                            StatusTone::Cool
                        } else {
                            StatusTone::Unavailable
                        },
                        if ok { "Available" } else { "Unavailable" },
                        None,
                        false,
                        cx,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_secondary)
                            .child(if ok { "" } else { reason }),
                    ),
            );
        }

        // Memory Telemetry Table
        let mem = &t.memory_telemetry;
        let mem_row = |idx: usize,
                       name: &'static str,
                       pid: String,
                       ws: String,
                       priv_b: String,
                       peak: String,
                       highlight: bool| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .h(px(34.0))
                .px_2()
                .rounded_sm()
                .bg(if idx.is_multiple_of(2) {
                    c.bg_canvas
                } else {
                    c.transparent
                })
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme.typography.body_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_primary)
                        .child(name),
                )
                .child(
                    div()
                        .w(px(70.0))
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_mono)
                        .text_color(c.text_secondary)
                        .child(pid),
                )
                .child(
                    div()
                        .w(px(140.0))
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_mono)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if highlight {
                            c.accent_gold
                        } else {
                            c.text_primary
                        })
                        .child(ws),
                )
                .child(
                    div()
                        .w(px(110.0))
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_mono)
                        .text_color(c.text_primary)
                        .child(priv_b),
                )
                .child(
                    div()
                        .w(px(120.0))
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_mono)
                        .text_color(c.text_secondary)
                        .child(peak),
                )
        };

        let mem_card = section_card("Process Memory Telemetry (Working Set & Footprint)", cx)
            .child(mem_row(
                0,
                "ZenOmen GUI Application",
                if mem.gui.available {
                    mem.gui.pid.to_string()
                } else {
                    "-".into()
                },
                mem.gui.format_working_set(),
                mem.gui.format_private(),
                mem.gui.format_peak(),
                true,
            ))
            .child(mem_row(
                1,
                "Hardware Control Service (zenomen-hw)",
                if mem.is_service_available {
                    mem.service.pid.to_string()
                } else {
                    "-".into()
                },
                if mem.is_service_available {
                    mem.service.format_working_set()
                } else {
                    "Offline".into()
                },
                if mem.is_service_available {
                    mem.service.format_private()
                } else {
                    "Offline".into()
                },
                if mem.is_service_available {
                    mem.service.format_peak()
                } else {
                    "Offline".into()
                },
                mem.is_service_available,
            ))
            .child(mem_row(
                2,
                "Combined ZenOmen Footprint",
                "-".into(),
                mem.total_working_set_str(),
                "-".into(),
                "-".into(),
                false,
            ));

        let diag_ctx = self.diag_ctx.clone();
        let shell_export = self.shell.clone();

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_4()
            .child(bindings_card)
            .child(service_card)
            .child(cap_card)
            .child(mem_card)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(render_action_button(
                        "diag-export-btn",
                        "Export Diagnostics",
                        ButtonVariant::Primary,
                        true,
                        false,
                        None,
                        move |_, _, cx| {
                            let diag_ctx = diag_ctx.clone();
                            let shell = shell_export.clone();
                            cx.spawn(async move |cx| {
                                let status_msg = cx
                                    .background_executor()
                                    .spawn(async move {
                                        let guard = diag_ctx
                                            .lock()
                                            .unwrap_or_else(|p| p.into_inner());
                                        let report = crate::core::collect_diagnostics(
                                            &guard.0,
                                            guard.1.as_deref(),
                                        );
                                        drop(guard);

                                        let export_dir = {
                                            #[cfg(target_os = "windows")]
                                            {
                                                crate::desktop::windows::paths::resolve_app_data_paths()
                                                    .map(|paths| paths.local_app_data.join("diagnostics"))
                                                    .unwrap_or_else(|_| std::path::PathBuf::from("diagnostics"))
                                            }
                                            #[cfg(not(target_os = "windows"))]
                                            {
                                                crate::config::project_dirs()
                                                    .map(|dirs| dirs.config_dir().join("diagnostics"))
                                                    .unwrap_or_else(|| std::path::PathBuf::from("diagnostics"))
                                            }
                                        };
                                        let filename = format!(
                                            "zenomen-diagnostics-{}.json",
                                            report.timestamp.replace(':', "-")
                                        );
                                        let export_path = export_dir.join(filename);
                                        match crate::core::export_diagnostics_to_file(
                                            &report,
                                            &export_path,
                                        ) {
                                            Ok(()) => {
                                                tracing::info!(path = %export_path.display(), "diagnostics report exported successfully");
                                                format!("Exported to {}", export_path.display())
                                            }
                                            Err(err) => {
                                                tracing::error!(error = %err, "failed to export diagnostics report");
                                                format!("Export failed: {err}")
                                            }
                                        }
                                    })
                                    .await;

                                shell.update(cx, |s, cx| {
                                    s.export_status = status_msg;
                                    cx.notify();
                                });
                            })
                            .detach();
                        },
                        cx,
                    ))
                    .when(!sh.export_status.is_empty(), |el| {
                        el.child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_size(px(theme.typography.label_px))
                                .font_family(theme.typography.font_ui)
                                .text_color(c.text_secondary)
                                .child(sh.export_status.clone()),
                        )
                    }),
            )
            .into_any_element()
    }
}
