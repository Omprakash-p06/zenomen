//! Inline capability notice and hardware control error banner components.

#[cfg(feature = "gpui-ui")]
use crate::ui::components::action_button::{ButtonVariant, render_action_button};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::{IconName, render_icon};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

#[cfg(feature = "gpui-ui")]
pub fn render_capability_notice(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let theme = Theme::global(cx);
    let c = &theme.colors;

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2p5()
        .w_full()
        .p_3()
        .rounded_md()
        .bg(c.bg_elevated)
        .border_1()
        .border_color(c.border_subtle)
        .child(render_icon(IconName::Warning, 16.0, c.accent_gold))
        .child(
            div()
                .flex_1()
                .text_size(px(theme.typography.label_px))
                .font_family(theme.typography.font_ui)
                .text_color(c.text_secondary)
                .child(text.into()),
        )
}

/// Shared hardware control error banner rendered at the top of control screens.
#[cfg(feature = "gpui-ui")]
pub fn render_control_error_banner<F1, F2>(
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
    service_connected: bool,
    on_enable_service: F1,
    on_dismiss: F2,
    cx: &App,
) -> impl IntoElement
where
    F1: Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    F2: Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
{
    let theme = Theme::global(cx);
    let c = &theme.colors;

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .w_full()
        .p_4()
        .rounded_md()
        .bg(c.bg_elevated)
        .border_1()
        .border_color(c.status_hot)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .flex_1()
                .child(render_icon(IconName::Warning, 18.0, c.status_hot))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child(
                            div()
                                .text_size(px(theme.typography.body_px))
                                .font_family(theme.typography.font_ui)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.status_hot)
                                .child(title.into()),
                        )
                        .child(
                            div()
                                .text_size(px(theme.typography.label_px))
                                .font_family(theme.typography.font_ui)
                                .text_color(c.text_primary)
                                .child(message.into()),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .when(!service_connected, |el| {
                    el.child(render_action_button(
                        "err-enable-service",
                        "Enable Service",
                        ButtonVariant::Secondary,
                        true,
                        false,
                        None,
                        on_enable_service,
                        cx,
                    ))
                })
                .child(render_action_button(
                    "err-dismiss",
                    "Dismiss",
                    ButtonVariant::Ghost,
                    true,
                    false,
                    None,
                    on_dismiss,
                    cx,
                )),
        )
}
