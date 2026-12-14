//! System overview screen model and GPUI view.

use crate::core::state::AppState;
use crate::ui::components::MetricCard;

#[cfg(feature = "gpui-ui")]
use crate::core::events::ScreenId;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::IconName;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::metric_card::{MetricCardView, render_metric_card};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::section_card::section_card;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::telemetry_chart::render_telemetry_chart;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::unavailable_panel::render_unavailable_panel;
#[cfg(feature = "gpui-ui")]
use crate::ui::entities::{ShellEntity, TelemetryEntity};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct OverviewScreen {
    pub cpu_temp_card: MetricCard,
    pub cpu_util_card: MetricCard,
    pub gpu_temp_card: MetricCard,
    pub memory_card: MetricCard,
    pub fan_rpm_cards: Vec<MetricCard>,
    pub battery_card: Option<MetricCard>,
}

impl OverviewScreen {
    pub fn from_state(state: &AppState) -> Self {
        let snap = state.latest_snapshot.as_ref();

        let cpu_temp_str = snap
            .and_then(|s| s.cpu_temperature_c)
            .map(|t| format!("{t:.1}"))
            .unwrap_or_else(|| "--".to_string());
        let cpu_temp_card = MetricCard::new("CPU Temperature", cpu_temp_str, "°C");

        let cpu_util_str = snap
            .map(|s| format!("{:.1}", s.cpu_utilization))
            .unwrap_or_else(|| "--".to_string());
        let cpu_util_card = MetricCard::new("CPU Utilization", cpu_util_str, "%");

        let gpu_temp_str = snap
            .and_then(|s| s.gpu_temperature_c)
            .map(|t| format!("{t:.1}"))
            .unwrap_or_else(|| "--".to_string());
        let gpu_temp_card = MetricCard::new("GPU Temperature", gpu_temp_str, "°C");

        let memory_str = snap
            .map(|s| format!("{}", s.ram_used_mb))
            .unwrap_or_else(|| "--".to_string());
        let memory_card = MetricCard::new("Memory Used", memory_str, "MB");

        let mut fan_rpm_cards = Vec::new();
        if let Some(s) = snap {
            for (idx, rpm) in s.fan_rpms.iter().enumerate() {
                fan_rpm_cards.push(MetricCard::new(
                    format!("Fan {}", idx + 1),
                    format!("{rpm}"),
                    "RPM",
                ));
            }
        }

        let battery_card = snap.and_then(|s| s.battery.as_ref()).map(|b| {
            let status = match b.charging {
                Some(true) => "Charging",
                Some(false) => "Discharging",
                None => "Connected",
            };
            let pct = b
                .charge_percent
                .map(|p| format!("{p}"))
                .unwrap_or_else(|| "--".to_string());
            MetricCard::new("Battery", pct, "%").with_subtitle(status)
        });

        Self {
            cpu_temp_card,
            cpu_util_card,
            gpu_temp_card,
            memory_card,
            fan_rpm_cards,
            battery_card,
        }
    }
}

#[cfg(feature = "gpui-ui")]
pub struct OverviewView {
    telemetry: Entity<TelemetryEntity>,
    shell: Entity<ShellEntity>,
}

#[cfg(feature = "gpui-ui")]
impl OverviewView {
    pub fn new(
        telemetry: Entity<TelemetryEntity>,
        shell: Entity<ShellEntity>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&telemetry, |_, _, cx| cx.notify()).detach();
        Self { telemetry, shell }
    }
}

#[cfg(feature = "gpui-ui")]
impl Render for OverviewView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let c = theme.colors;
        let t = self.telemetry.read(cx).clone();
        let shell = self.shell.clone();

        let caps = t.capabilities;
        let any_metrics = caps.has_cpu_metrics()
            || caps.has_gpu_metrics()
            || caps.has_ram_metrics()
            || caps.has_fan_rpm();

        if !any_metrics {
            return div()
                .flex()
                .flex_col()
                .w_full()
                .gap_4()
                .child(render_unavailable_panel(
                    "overview-unavailable-diag",
                    "No hardware interfaces detected",
                    "This machine exposes none of the CPU, GPU, RAM or fan sensor interfaces ZenOmen can read.",
                    move |_, _, cx| {
                        shell.update(cx, |s, cx| {
                            s.navigate(ScreenId::Diagnostics);
                            cx.notify();
                        });
                    },
                    cx,
                ))
                .into_any_element();
        }

        let snap = t.latest_snapshot.as_ref();
        let points = t.history.points();
        let cap = t.history.capacity();
        let cpu_samples: Vec<Option<f32>> = points.iter().map(|p| p.cpu).collect();
        let gpu_samples: Vec<Option<f32>> = points.iter().map(|p| p.gpu).collect();
        let ram_samples: Vec<Option<f32>> = points.iter().map(|p| p.ram).collect();

        let cpu_val: SharedString = snap
            .filter(|_| caps.has_cpu_metrics())
            .map(|s| format!("{:.0}", s.cpu_utilization).into())
            .unwrap_or_default();
        let cpu_detail = snap.and_then(|s| {
            s.cpu_temperature_c.map(|temp| {
                SharedString::from(format!(
                    "CPU temp {temp:.0} °C · {} MHz",
                    s.cpu_frequency_mhz
                ))
            })
        });
        let cpu_value_color = snap
            .and_then(|s| s.cpu_temperature_c)
            .map(|temp| c.thermal_color(temp));

        let gpu_val: SharedString = snap
            .filter(|_| caps.has_gpu_metrics())
            .and_then(|s| s.gpu_utilization.map(|u| format!("{u:.0}").into()))
            .unwrap_or_default();
        let gpu_detail = snap.and_then(|s| {
            s.gpu_temperature_c
                .map(|temp| SharedString::from(format!("GPU temp {temp:.0} °C")))
        });
        let gpu_value_color = snap
            .and_then(|s| s.gpu_temperature_c)
            .map(|temp| c.thermal_color(temp));

        let ram_val: SharedString = snap
            .filter(|_| caps.has_ram_metrics() && snap.is_some_and(|sn| sn.ram_total_mb > 0))
            .map(|s| s.ram_used_mb.to_string().into())
            .unwrap_or_default();
        let ram_detail = snap
            .filter(|s| s.ram_total_mb > 0)
            .map(|s| SharedString::from(format!("of {} MB installed", s.ram_total_mb)));

        let fan_1: SharedString = snap
            .filter(|_| caps.has_fan_rpm())
            .and_then(|s| s.fan_rpms.first().map(|r| r.to_string().into()))
            .unwrap_or_default();
        let fan_2_detail = snap.and_then(|s| {
            s.fan_rpms
                .get(1)
                .map(|r| SharedString::from(format!("Fan 2 · {r} RPM")))
        });

        let cards_row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .w_full()
            .gap_4()
            .child(render_metric_card(
                MetricCardView {
                    label: "CPU utilization".into(),
                    icon: IconName::Cpu,
                    value: cpu_val,
                    unit: "%".into(),
                    detail: cpu_detail,
                    available: caps.has_cpu_metrics(),
                    accent: c.chart_cpu,
                    value_color: cpu_value_color,
                    sparkline_samples: Some(cpu_samples.clone()),
                    sparkline_capacity: cap,
                },
                cx,
            ))
            .child(render_metric_card(
                MetricCardView {
                    label: "GPU utilization".into(),
                    icon: IconName::Gpu,
                    value: gpu_val,
                    unit: "%".into(),
                    detail: gpu_detail,
                    available: caps.has_gpu_metrics(),
                    accent: c.chart_gpu,
                    value_color: gpu_value_color,
                    sparkline_samples: Some(gpu_samples.clone()),
                    sparkline_capacity: cap,
                },
                cx,
            ))
            .child(render_metric_card(
                MetricCardView {
                    label: "RAM usage".into(),
                    icon: IconName::Memory,
                    value: ram_val,
                    unit: "MB".into(),
                    detail: ram_detail,
                    available: caps.has_ram_metrics(),
                    accent: c.chart_ram,
                    value_color: None,
                    sparkline_samples: Some(ram_samples.clone()),
                    sparkline_capacity: cap,
                },
                cx,
            ))
            .child(render_metric_card(
                MetricCardView {
                    label: "Fan speed".into(),
                    icon: IconName::Fan,
                    value: fan_1,
                    unit: "RPM".into(),
                    detail: fan_2_detail,
                    available: caps.has_fan_rpm(),
                    accent: c.accent_gold,
                    value_color: None,
                    sparkline_samples: None,
                    sparkline_capacity: cap,
                },
                cx,
            ));

        let mem = &t.memory_telemetry;
        let mem_total = mem.total_working_set_str();
        let mem_breakdown = if mem.is_service_available {
            format!(
                "App: {} · Service: {}",
                mem.gui.format_working_set(),
                mem.service.format_working_set()
            )
        } else {
            format!("App: {} (Service Offline)", mem.gui.format_working_set())
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_4()
            .child(cards_row)
            .child(
                section_card("Utilization history", cx).child(render_telemetry_chart(
                    cpu_samples,
                    gpu_samples,
                    ram_samples,
                    cap,
                    t.history_window,
                    cx,
                )),
            )
            .child(
                section_card("ZenOmen Memory Footprint", cx).child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_6()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(theme.typography.label_px))
                                        .font_family(theme.typography.font_ui)
                                        .text_color(c.text_secondary)
                                        .child("Combined Working Set"),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme.typography.readout_md_px))
                                        .font_family(theme.typography.font_mono)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c.text_primary)
                                        .child(mem_total),
                                ),
                        )
                        .child(div().w(px(1.0)).h(px(36.0)).bg(c.border_subtle))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(theme.typography.label_px))
                                        .font_family(theme.typography.font_ui)
                                        .text_color(c.text_secondary)
                                        .child("Process Breakdown"),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme.typography.body_px))
                                        .font_family(theme.typography.font_mono)
                                        .text_color(c.text_secondary)
                                        .child(mem_breakdown),
                                ),
                        ),
                ),
            )
            .into_any_element()
    }
}
