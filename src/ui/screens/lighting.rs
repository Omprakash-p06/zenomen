//! RGB lighting control screen model and GPUI view.

use crate::core::events::AppCommand;
use crate::core::state::AppState;
use crate::rgb::{RgbProfile, builtin_presets};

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
use crate::ui::theme::{RgbaColor, Theme};
#[cfg(feature = "gpui-ui")]
use gpui::{Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct LightingScreen {
    pub rgb_supported: bool,
    pub power_enabled: bool,
    pub active_preset_id: Option<String>,
    pub available_presets: Vec<RgbProfile>,
}

impl LightingScreen {
    pub fn from_state(state: &AppState) -> Self {
        Self {
            rgb_supported: state.capabilities.rgb_lighting,
            power_enabled: state.rgb_power_enabled,
            active_preset_id: state.active_rgb_profile.as_ref().map(|p| p.id.clone()),
            available_presets: builtin_presets(),
        }
    }

    pub fn apply_preset_command(&self, profile: RgbProfile) -> AppCommand {
        AppCommand::ApplyRgbProfile(profile)
    }

    pub fn toggle_power_command(&self) -> AppCommand {
        AppCommand::SetRgbPower(!self.power_enabled)
    }
}

#[cfg(feature = "gpui-ui")]
pub struct LightingView {
    hw: Entity<HardwareControlEntity>,
    shell: Entity<ShellEntity>,
}

#[cfg(feature = "gpui-ui")]
impl LightingView {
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
impl Render for LightingView {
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
                "RGB Lighting Error",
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

        if !hw.capabilities.has_rgb_lighting() {
            let shell = self.shell.clone();
            let reason = if hw.is_windows {
                "No supported OMEN 4-zone, legacy, or HP WMI RGB interface detected."
            } else {
                "No supported OMEN 4-zone, legacy, or kernel patch RGB interface detected."
            };
            return root
                .child(render_unavailable_panel(
                    "lighting-unavail",
                    "RGB control isn't available on this machine",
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

        let variant_name = hw.rgb_variant.map(|v| v.name()).unwrap_or("Four-Zone");
        let fallback_profile = builtin_presets().swap_remove(0);
        let profile = hw.active_rgb_profile.as_ref().unwrap_or(&fallback_profile);

        let power_enabled = hw.rgb_power_enabled;
        let shell_power = self.shell.clone();

        let header_row = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child(render_status_pill(
                        StatusTone::Cool,
                        "Supported",
                        Some(IconName::Keyboard),
                        false,
                        cx,
                    ))
                    .child(render_status_pill(
                        StatusTone::Info,
                        variant_name,
                        Some(IconName::Cpu),
                        false,
                        cx,
                    ))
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
                                    .text_color(c.text_primary)
                                    .child(SharedString::from(format!(
                                        "Active Profile: {}",
                                        profile.name
                                    ))),
                            )
                            .child(
                                div()
                                    .text_size(px(theme.typography.label_px))
                                    .font_family(theme.typography.font_ui)
                                    .text_color(c.text_secondary)
                                    .child(profile.description.clone()),
                            ),
                    ),
            )
            .child(render_action_button(
                "rgb-power-toggle",
                if power_enabled { "Turn Off" } else { "Turn On" },
                if power_enabled {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Primary
                },
                true,
                false,
                None,
                move |_, _, cx| {
                    shell_power
                        .read(cx)
                        .send(AppCommand::SetRgbPower(!power_enabled));
                },
                cx,
            ));

        let zone_labels = [
            "Zone 1 (Left)",
            "Zone 2 (WASD)",
            "Zone 3 (Center)",
            "Zone 4 (Right)",
        ];
        let mut zones_row = div().flex().flex_row().flex_wrap().w_full().gap_3();
        for (idx, zone) in profile.zones.iter().enumerate() {
            let zone_gpui = RgbaColor::rgb(zone.r, zone.g, zone.b).to_gpui();
            zones_row = zones_row.child(
                div()
                    .id(("rgb-zone", idx))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .flex_1()
                    .min_w(px(140.0))
                    .h(px(84.0))
                    .gap_1p5()
                    .rounded_md()
                    .bg(c.bg_canvas)
                    .border_1()
                    .border_color(zone_gpui.alpha(0.75))
                    .child(
                        div()
                            .w(px(36.0))
                            .h(px(10.0))
                            .rounded_sm()
                            .bg(zone_gpui)
                            .border_1()
                            .border_color(c.border_subtle),
                    )
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_primary)
                            .child(zone_labels[idx]),
                    )
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_mono)
                            .text_color(c.text_secondary)
                            .child(zone.to_hex()),
                    ),
            );
        }

        let mut keyboard_card = section_card("Keyboard Lighting (4-Zone)", cx).child(header_row);
        if !profile.unsupported_fields.is_empty() {
            keyboard_card = keyboard_card.child(render_capability_notice(
                format!(
                    "Static colors applied. Dynamic animation fields ({}) preserved for v2.",
                    profile.unsupported_fields.join(", ")
                ),
                cx,
            ));
        }
        keyboard_card = keyboard_card.child(zones_row);

        // Presets row
        let presets = builtin_presets();
        let mut presets_row = div().flex().flex_row().flex_wrap().w_full().gap_3();
        for (idx, preset) in presets.into_iter().enumerate() {
            let selected = profile.id.eq_ignore_ascii_case(&preset.id)
                || profile.name.eq_ignore_ascii_case(&preset.name);
            let preset_name = preset.name.clone();
            let shell = self.shell.clone();
            let hover_bg = c.bg_elevated;

            presets_row = presets_row.child(
                div()
                    .id(("rgb-preset", idx))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(120.0))
                    .h(px(40.0))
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
                            .send(AppCommand::ApplyRgbProfile(preset.clone()));
                    })
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if selected {
                                c.accent_gold
                            } else {
                                c.text_primary
                            })
                            .child(preset_name),
                    ),
            );
        }

        let presets_card = section_card("Lighting Presets", cx).child(presets_row);
        let migration_notice = render_capability_notice(
            if hw.is_windows {
                "OpenOMEN profiles in %LOCALAPPDATA%\\zenomen\\rgb\\ are automatically imported without modifying original files (RGB-05)."
            } else {
                "OpenOMEN profiles in ~/.config/openomen/rgb/ are automatically imported without modifying original files (RGB-05)."
            },
            cx,
        );

        root.child(keyboard_card)
            .child(presets_card)
            .child(migration_notice)
            .into_any_element()
    }
}
