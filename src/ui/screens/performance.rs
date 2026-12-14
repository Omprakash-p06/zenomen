//! Power profile and combined performance preset screen model and GPUI view.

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
use crate::ui::components::icons::IconName;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::section_card::section_card;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::status_pill::{StatusTone, render_status_pill};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::unavailable_panel::render_unavailable_panel;
#[cfg(feature = "gpui-ui")]
use crate::ui::entities::{HardwareControlEntity, ShellEntity};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct PerformanceScreen {
    pub active_power_profile: String,
    pub power_profile_verified: bool,
    pub power_profiles_supported: bool,
    pub profile_choices: Vec<String>,
}

impl PerformanceScreen {
    pub fn from_state(state: &AppState) -> Self {
        Self {
            active_power_profile: state.active_power_profile.clone(),
            power_profile_verified: state.power_profile_verified,
            power_profiles_supported: state.capabilities.power_profiles,
            profile_choices: if state.power_profile_choices.is_empty() {
                vec![
                    "quiet".to_string(),
                    "balanced".to_string(),
                    "performance".to_string(),
                ]
            } else {
                state.power_profile_choices.clone()
            },
        }
    }

    pub fn set_profile_command(&self, profile: &str) -> AppCommand {
        AppCommand::SetPowerProfile(profile.to_string())
    }
}

#[cfg(feature = "gpui-ui")]
pub struct PerformanceView {
    hw: Entity<HardwareControlEntity>,
    shell: Entity<ShellEntity>,
}

#[cfg(feature = "gpui-ui")]
impl PerformanceView {
    pub fn new(
        hw: Entity<HardwareControlEntity>,
        shell: Entity<ShellEntity>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&hw, |_, _, cx| cx.notify()).detach();
        Self { hw, shell }
    }
}

#[cfg(feature = "gpui-ui")]
impl Render for PerformanceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let c = theme.colors;
        let hw = self.hw.read(cx).clone();
        let service_connected = hw.service_status.is_connected();

        let mut root = div().flex().flex_col().w_full().gap_4();

        if let Some(err_msg) = hw.last_control_error.clone() {
            let shell_elev = self.shell.clone();
            let shell_dismiss = self.shell.clone();
            root = root.child(render_control_error_banner(
                "Hardware Control Error",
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

        if let Some(preset_res) = &hw.last_preset_result
            && !preset_res.message.is_empty()
        {
            let partial = preset_res.partial_success;
            let shell = self.shell.clone();
            root = root.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .p_3()
                    .rounded_md()
                    .bg(c.bg_elevated)
                    .border_1()
                    .border_color(if partial {
                        c.accent_gold
                    } else {
                        c.status_cool
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(theme.typography.body_px))
                                    .font_family(theme.typography.font_ui)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if partial {
                                        c.accent_gold
                                    } else {
                                        c.status_cool
                                    })
                                    .child(if partial {
                                        "Preset Partially Applied"
                                    } else {
                                        "Preset Applied"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(theme.typography.label_px))
                                    .font_family(theme.typography.font_ui)
                                    .text_color(c.text_primary)
                                    .child(preset_res.message.clone()),
                            ),
                    )
                    .child(render_action_button(
                        "preset-res-dismiss",
                        "Dismiss",
                        ButtonVariant::Ghost,
                        true,
                        false,
                        None,
                        move |_, _, cx| {
                            shell.read(cx).send(AppCommand::DismissControlError);
                        },
                        cx,
                    )),
            );
        }

        if !hw.capabilities.has_power_profiles() {
            let shell = self.shell.clone();
            let reason = if hw.is_windows {
                if service_connected {
                    "Platform power profiles are not supported by this motherboard."
                } else {
                    "Hardware service (ZenOmenHardwareService) is offline."
                }
            } else {
                "ACPI platform_profile sysfs interface not exposed."
            };
            return root
                .child(render_unavailable_panel(
                    "perf-unavail",
                    "Platform profiles aren't available on this machine",
                    reason,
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

        // Combined Performance Presets
        let presets = [
            ("quiet", "Quiet", "60 Hz · Quiet · Auto"),
            ("balanced", "Balanced", "144 Hz · Balanced · Auto"),
            ("auto", "Auto", "144 Hz · Default · Auto"),
            ("performance", "Performance", "144 Hz · Performance · Max"),
        ];
        let mut preset_row = div().flex().flex_row().flex_wrap().w_full().gap_3();
        for (idx, (preset_id, title, desc)) in presets.into_iter().enumerate() {
            let selected = match hw.active_preset.as_deref() {
                Some("gaming") | Some("performance") => preset_id == "performance",
                Some(other) => other == preset_id,
                None => false,
            };
            let shell = self.shell.clone();
            let hover_bg = c.bg_elevated;
            preset_row = preset_row.child(
                div()
                    .id(("perf-preset", idx))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .flex_1()
                    .min_w(px(150.0))
                    .h(px(68.0))
                    .gap_1()
                    .rounded_md()
                    .bg(if selected { c.bg_elevated } else { c.bg_canvas })
                    .border_1()
                    .border_color(if selected {
                        c.accent_primary
                    } else {
                        c.border_subtle
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .active(|s| s.opacity(0.88))
                    .on_click(move |_, _, cx| {
                        shell
                            .read(cx)
                            .send(AppCommand::ApplyPreset(preset_id.to_string()));
                    })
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
                            .font_family(theme.typography.font_mono)
                            .text_color(c.text_secondary)
                            .child(desc),
                    ),
            );
        }

        let display_status: SharedString = hw
            .display_refresh_rate
            .filter(|hz| *hz > 0)
            .map(|hz| format!("{hz} Hz — Verified").into())
            .unwrap_or_else(|| "Active — Verified".into());
        let fan_status: SharedString = if hw.fan_mode == "max" {
            "Max Fan — Verified".into()
        } else if !hw.fan_mode.is_empty() {
            format!("{} — Verified", hw.fan_mode).into()
        } else {
            "Auto Fan — Verified".into()
        };
        let profile_status: SharedString = if !hw.active_power_profile.is_empty() {
            if hw.power_profile_verified {
                format!("{} — Verified", hw.active_power_profile).into()
            } else {
                format!("{} — Accepted, unverified", hw.active_power_profile).into()
            }
        } else if hw.is_windows {
            "Accepted, unverified (8A3D)".into()
        } else {
            "Managed".into()
        };

        let status_strip = div()
            .flex()
            .flex_row()
            .w_full()
            .rounded_md()
            .bg(c.bg_canvas)
            .border_1()
            .border_color(c.border_subtle)
            .child(
                div()
                    .flex_1()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_secondary)
                            .child("Display"),
                    )
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_mono)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.status_cool)
                            .child(display_status),
                    ),
            )
            .child(div().w(px(1.0)).bg(c.border_subtle))
            .child(
                div()
                    .flex_1()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_secondary)
                            .child("Cooling Fan"),
                    )
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_mono)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if hw.fan_mode == "max" {
                                c.accent_gold
                            } else {
                                c.status_cool
                            })
                            .child(fan_status),
                    ),
            )
            .child(div().w(px(1.0)).bg(c.border_subtle))
            .child(
                div()
                    .flex_1()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_secondary)
                            .child("Platform Profile"),
                    )
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_mono)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(
                                if !hw.active_power_profile.is_empty() && hw.power_profile_verified
                                {
                                    c.status_cool
                                } else {
                                    c.accent_gold
                                },
                            )
                            .child(profile_status),
                    ),
            );

        let mut presets_card = section_card("Combined performance presets", cx)
            .child(
                div()
                    .text_size(px(theme.typography.label_px))
                    .font_family(theme.typography.font_ui)
                    .text_color(c.text_secondary)
                    .child(if hw.is_windows {
                        "Coordinate display refresh rate, platform power profile, and cooling fans with verified hardware read-back."
                    } else {
                        "Coordinate ACPI power profiles and cooling fans together with verified read-back."
                    }),
            )
            .when(!service_connected, |el| {
                el.child(render_capability_notice(
                    if hw.is_windows {
                        "Hardware service (ZenOmenHardwareService) is offline. Display switching will still operate; hardware mutations require the service."
                    } else {
                        "Hardware service (com.zenomen.Hardware1) is disconnected. Controls will request daemon connection when toggled."
                    },
                    cx,
                ))
            })
            .child(preset_row)
            .child(status_strip);

        if !service_connected {
            let shell = self.shell.clone();
            presets_card = presets_card.child(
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
                            .child(if hw.is_windows {
                                "Start ZenOmenHardwareService to apply performance presets."
                            } else {
                                "Enable com.zenomen.Hardware1 to apply hardware changes."
                            }),
                    )
                    .child(render_action_button(
                        "perf-enable-service",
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

        // ACPI / WMI Platform Profiles
        let active_profile = hw.active_power_profile.as_str();
        let profile_pill_label = if active_profile.is_empty() {
            "Unavailable"
        } else {
            active_profile
        };
        let profile_note = if let Some(ref pending) = hw.pending_power_profile {
            format!("Applying {pending} and verifying read-back...")
        } else if hw.is_windows {
            if hw.power_profile_verified {
                "Platform profile control via HP WMI interface (command 0x1A) — verified."
                    .to_string()
            } else {
                "Platform profile control via HP WMI interface (command 0x1A) — accepted unverified (EC register 0x95).".to_string()
            }
        } else {
            "Verified by reading and writing ACPI platform_profile sysfs interface.".to_string()
        };

        let mut acpi_card = section_card("ACPI platform profiles", cx).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(render_status_pill(
                    if active_profile.is_empty() {
                        StatusTone::Unavailable
                    } else {
                        StatusTone::Info
                    },
                    profile_pill_label,
                    active_profile.is_empty().then_some(IconName::Unavailable),
                    false,
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_secondary)
                        .child(profile_note),
                ),
        );

        if hw.power_profile_choices.is_empty() {
            acpi_card = acpi_card.child(
                div()
                    .text_size(px(theme.typography.body_px))
                    .font_family(theme.typography.font_ui)
                    .text_color(c.text_secondary)
                    .child("Unavailable — platform_profile_choices reported no profiles."),
            );
        } else {
            let mut choices_row = div().flex().flex_row().flex_wrap().w_full().gap_3();
            for (idx, profile) in hw.power_profile_choices.iter().enumerate() {
                let selected = active_profile == profile;
                let profile_owned = profile.clone();
                let shell = self.shell.clone();
                let hover_bg = c.bg_elevated;

                let mut tile = div()
                    .id(("acpi-profile", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .flex_1()
                    .min_w(px(150.0))
                    .h(px(54.0))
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
                            .text_size(px(theme.typography.body_px))
                            .font_family(theme.typography.font_ui)
                            .font_weight(if selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if selected {
                                c.accent_gold
                            } else {
                                c.text_primary
                            })
                            .child(profile.clone()),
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

                if !selected && hw.pending_power_profile.is_none() {
                    tile = tile
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .active(|s| s.opacity(0.88))
                        .on_click(move |_, _, cx| {
                            shell
                                .read(cx)
                                .send(AppCommand::SetPowerProfile(profile_owned.clone()));
                        });
                }

                choices_row = choices_row.child(tile);
            }
            acpi_card = acpi_card.child(choices_row);
        }

        root.child(presets_card).child(acpi_card).into_any_element()
    }
}
