//! Global status strip banner component for GPUI.

use crate::service::ServiceConnectionStatus;

#[cfg(feature = "gpui-ui")]
use crate::ui::components::action_button::{ButtonVariant, render_action_button};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::{IconName, render_icon};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, IntoElement, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct StatusStrip {
    pub service_status: ServiceConnectionStatus,
    pub polkit_status: String,
    pub battery_summary: Option<String>,
    pub fan_mode: String,
    pub power_profile: String,
    pub pending_mutation: Option<String>,
}

impl StatusStrip {
    pub fn new(
        service_status: ServiceConnectionStatus,
        polkit_status: impl Into<String>,
        fan_mode: impl Into<String>,
        power_profile: impl Into<String>,
    ) -> Self {
        Self {
            service_status,
            polkit_status: polkit_status.into(),
            battery_summary: None,
            fan_mode: fan_mode.into(),
            power_profile: power_profile.into(),
            pending_mutation: None,
        }
    }

    pub fn with_battery(mut self, summary: impl Into<String>) -> Self {
        self.battery_summary = Some(summary.into());
        self
    }

    pub fn with_pending(mut self, pending: impl Into<String>) -> Self {
        self.pending_mutation = Some(pending.into());
        self
    }
}

#[cfg(feature = "gpui-ui")]
pub fn render_status_strip<F>(
    status_text: impl Into<SharedString>,
    degraded: bool,
    on_inspect_diagnostics: F,
    cx: &App,
) -> impl IntoElement
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
{
    let theme = Theme::global(cx);
    let c = &theme.colors;

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .h(px(theme.spacing.status_strip_height_px))
        .px_6()
        .bg(if degraded {
            c.bg_elevated
        } else {
            c.bg_sidebar
        })
        .border_b_1()
        .border_color(if degraded {
            c.status_warm.alpha(0.55)
        } else {
            c.border_subtle
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_1()
                .when(degraded, |el| {
                    el.child(render_icon(IconName::Warning, 14.0, c.status_warm))
                })
                .when(!degraded, |el| {
                    el.child(div().size(px(6.0)).rounded_full().bg(c.status_cool))
                })
                .child(
                    div()
                        .truncate()
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(if degraded {
                            c.text_primary
                        } else {
                            c.text_secondary
                        })
                        .child(status_text.into()),
                ),
        )
        .when(degraded, |el| {
            el.child(render_action_button(
                "status-strip-diagnostics",
                "Inspect Diagnostics",
                ButtonVariant::Secondary,
                true,
                false,
                None,
                on_inspect_diagnostics,
                cx,
            ))
        })
}
