//! Cooling and fan control screen model and GPUI view.

use crate::core::events::AppCommand;
use crate::core::state::AppState;

#[cfg(feature = "gpui-ui")]
use crate::core::events::ScreenId;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::action_button::{ButtonVariant, render_action_button};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::capability_notice::{
    render_capability_notice, render_control_error_banner,
};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::{IconName, render_icon};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::section_card::section_card;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::status_pill::{StatusTone, render_status_pill};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::unavailable_panel::render_unavailable_panel;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::value_readout::render_value_readout;
#[cfg(feature = "gpui-ui")]
use crate::ui::entities::{HardwareControlEntity, ShellEntity, TelemetryEntity};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct CoolingScreen {
    pub fan_mode: String,
    pub pending_fan_mode: Option<String>,
    pub fan_control_supported: bool,
    pub fan_rpm_supported: bool,
    pub fan_readouts: Vec<(String, u32)>,
}

impl CoolingScreen {
    pub fn from_state(state: &AppState) -> Self {
        let fan_readouts = state
            .latest_snapshot
            .as_ref()
            .map(|s| {
                s.fan_rpms
                    .iter()
                    .enumerate()
                    .map(|(i, &rpm)| (format!("Fan {}", i + 1), rpm))
                    .collect()
            })
            .unwrap_or_default();

        Self {
            fan_mode: state.fan_mode.clone(),
            pending_fan_mode: state.pending_fan_mode.clone(),
            fan_control_supported: state.capabilities.fan_control,
            fan_rpm_supported: state.capabilities.fan_rpm,
            fan_readouts,
        }
    }

    pub fn set_mode_command(&self, mode: &str) -> AppCommand {
        AppCommand::SetFanMode(mode.to_string())
    }
}

#[cfg(feature = "gpui-ui")]
pub struct CoolingView {
    telemetry: Entity<TelemetryEntity>,
    hw: Entity<HardwareControlEntity>,
    shell: Entity<ShellEntity>,
}

#[cfg(feature = "gpui-ui")]
impl CoolingView {
    pub fn new(
        telemetry: Entity<TelemetryEntity>,
        hw: Entity<HardwareControlEntity>,
        shell: Entity<ShellEntity>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&telemetry, |_, _, cx| cx.notify()).detach();
        cx.observe(&hw, |_, _, cx| cx.notify()).detach();
        Self {
            telemetry,
            hw,
            shell,
        }
    }
}

#[cfg(feature = "gpui-ui")]
impl Render for CoolingView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let c = theme.colors;
        let t = self.telemetry.read(cx).clone();
        let hw = self.hw.read(cx).clone();
        let service_connected = hw.service_status.is_connected();

        let mut root = div().flex().flex_col().w_full().gap_4();

        if let Some(err_msg) = hw.last_control_error.clone() {
            let shell_elev = self.shell.clone();
            let shell_dismiss = self.shell.clone();
            root = root.child(render_control_error_banner(
                "Hardware Control Verification Failed",
                err_msg,
                service_connected,
                move |_, _, cx| {
                    shell_elev
                        .read(cx)
                        .send(AppCommand::RequestServiceElevation);
                },
                move |_, _, cx| {
                    shell_dismiss.read(cx).send(AppCommand::DismissControlError);
                },
                cx,
            ));
        }

        // Fan speed tachometer section
        let mut tach_section = section_card("Fan speed tachometer (RPM)", cx);
        if hw.capabilities.has_fan_rpm() {
            let fan_entries: Vec<(SharedString, Option<u32>)> = match &t.latest_snapshot {
                Some(snap) if !snap.fan_rpms.is_empty() => snap
                    .fan_rpms
                    .iter()
                    .enumerate()
                    .map(|(i, rpm)| (SharedString::from(format!("Fan {}", i + 1)), Some(*rpm)))
                    .collect(),
                _ => vec![("Fan 1".into(), None), ("Fan 2".into(), None)],
            };

            let mut row = div().flex().flex_row().flex_wrap().w_full().gap_3();
            for (idx, (label, rpm_opt)) in fan_entries.into_iter().enumerate() {
                let (tone, status_label) = match rpm_opt {
                    None => (StatusTone::Info, "Reading..."),
                    Some(0) => (StatusTone::Info, "Stopped"),
                    Some(_) => (StatusTone::Cool, "Active"),
                };
                let value_str: SharedString = rpm_opt
                    .map(|r| r.to_string().into())
                    .unwrap_or_else(|| "Waiting…".into());
                let unit_str: SharedString = if rpm_opt.is_some() {
                    "RPM".into()
                } else {
                    "".into()
                };

                row = row.child(
                    div()
                        .id(("cooling-fan", idx))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .flex_1()
                        .min_w(px(220.0))
                        .h(px(84.0))
                        .px_4()
                        .rounded_md()
                        .bg(c.bg_canvas)
                        .border_1()
                        .border_color(c.border_subtle)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .child(render_icon(IconName::Fan, 15.0, c.accent_gold))
                                        .child(
                                            div()
                                                .text_size(px(theme.typography.label_px))
                                                .font_family(theme.typography.font_ui)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c.text_secondary)
                                                .child(label),
                                        ),
                                )
                                .child(render_value_readout(
                                    value_str,
                                    unit_str,
                                    if rpm_opt.is_some() {
                                        theme.typography.readout_md_px
                                    } else {
                                        theme.typography.body_px
                                    },
                                    rpm_opt.is_none().then_some(c.text_secondary),
                                    cx,
                                )),
                        )
                        .child(render_status_pill(tone, status_label, None, false, cx)),
                );
            }
            tach_section = tach_section.child(row);
        } else {
            let shell = self.shell.clone();
            let reason = if hw.is_windows {
                "HP BIOS does not expose hardware tachometer RPM telemetry on Windows. Fan control mode below is independent and active."
            } else {
                "No fan tachometer was found in hwmon, so no RPM reading can be shown."
            };
            tach_section = tach_section.child(render_unavailable_panel(
                "cooling-rpm-unavail",
                "Fan RPM reading isn't available on this machine",
                reason,
                move |_, _, cx| {
                    shell.update(cx, |s, cx| {
                        s.navigate(ScreenId::Diagnostics);
                        cx.notify();
                    });
                },
                cx,
            ));
        }

        // Fan control mode section
        let active_mode = if !hw.fan_mode.is_empty() {
            hw.fan_mode.as_str()
        } else {
            t.latest_snapshot
                .as_ref()
                .map(|s| s.fan_mode.as_str())
                .unwrap_or("")
        };
        let mode_label = match active_mode {
            "" => "Unavailable",
            "auto" => "Auto",
            "max" => "Max",
            "manual" => "Manual",
            other => other,
        };
        let mode_tone = if active_mode.is_empty() {
            StatusTone::Unavailable
        } else if active_mode == "max" {
            StatusTone::Warm
        } else {
            StatusTone::Cool
        };

        let status_copy: SharedString = if let Some(ref pending) = hw.pending_fan_mode {
            format!("Applying {pending} and verifying read-back...").into()
        } else if hw.is_windows {
            "Verified by reading back state with retry/backoff (8A3D safe restore guard active)."
                .into()
        } else {
            "Verified by reading back state from sysfs with retry/backoff.".into()
        };

        let mut control_section = section_card("Fan control mode", cx).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(render_status_pill(
                    mode_tone,
                    mode_label,
                    active_mode.is_empty().then_some(IconName::Unavailable),
                    false,
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(if hw.pending_fan_mode.is_some() {
                            c.accent_gold
                        } else {
                            c.text_secondary
                        })
                        .child(status_copy),
                ),
        );

        if hw.capabilities.has_fan_control() {
            let pending = hw.pending_fan_mode.is_some();
            let modes = [
                ("auto", "Auto", "Dynamic BIOS curve · Balanced acoustics"),
                (
                    "max",
                    "Max (100%)",
                    "Full fan speed · Maximum thermal headroom",
                ),
            ];

            let mut mode_row = div().flex().flex_row().flex_wrap().w_full().gap_3();
            for (idx, (mode_id, title, subtitle)) in modes.into_iter().enumerate() {
                let selected = active_mode == mode_id;
                let clickable = !selected && !pending;
                let shell = self.shell.clone();
                let hover_bg = c.bg_elevated;

                let mut tile = div()
                    .id(("fan-mode-tile", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .flex_1()
                    .min_w(px(220.0))
                    .h(px(68.0))
                    .px_4()
                    .rounded_md()
                    .bg(if selected { c.bg_elevated } else { c.bg_canvas })
                    .border_1()
                    .border_color(if selected {
                        c.accent_primary
                    } else {
                        c.border_subtle
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_size(px(theme.typography.body_px))
                                    .font_family(theme.typography.font_ui)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if selected {
                                        c.accent_gold
                                    } else {
                                        c.text_primary
                                    })
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(theme.typography.label_px))
                                    .font_family(theme.typography.font_ui)
                                    .text_color(c.text_secondary)
                                    .child(subtitle),
                            ),
                    )
                    .when(selected, |el| {
                        el.child(render_status_pill(
                            StatusTone::Cool,
                            "Active",
                            None,
                            false,
                            cx,
                        ))
                    });

                if clickable {
                    tile = tile
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .active(|s| s.opacity(0.88))
                        .on_click(move |_, _, cx| {
                            shell
                                .read(cx)
                                .send(AppCommand::SetFanMode(mode_id.to_string()));
                        });
                } else if pending && !selected {
                    tile = tile.opacity(0.5);
                }
                mode_row = mode_row.child(tile);
            }

            control_section = control_section.child(mode_row);

            if !service_connected {
                let shell = self.shell.clone();
                let offline_msg = if hw.is_windows {
                    "Hardware service (ZenOmenHardwareService) is offline. Start the service to apply fan control."
                } else {
                    "Hardware service (com.zenomen.Hardware1) is disconnected. Enable it to apply hardware changes."
                };
                control_section = control_section.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .p_3()
                        .rounded_md()
                        .bg(c.bg_elevated)
                        .border_1()
                        .border_color(c.border_subtle)
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(theme.typography.label_px))
                                .font_family(theme.typography.font_ui)
                                .text_color(c.text_secondary)
                                .child(offline_msg),
                        )
                        .child(render_action_button(
                            "cooling-enable-service",
                            "Enable Service",
                            ButtonVariant::Secondary,
                            true,
                            false,
                            None,
                            move |_, _, cx| {
                                shell.read(cx).send(AppCommand::RequestServiceElevation);
                            },
                            cx,
                        )),
                );
            }
        } else {
            let reason = if hw.is_windows {
                "Fan control is not supported on this motherboard profile."
            } else {
                "Fan control is not available on this machine (no writable pwm1_enable interface detected in sysfs)."
            };
            control_section = control_section.child(render_capability_notice(reason, cx));
        }

        root.child(tach_section)
            .child(control_section)
            .into_any_element()
    }
}
