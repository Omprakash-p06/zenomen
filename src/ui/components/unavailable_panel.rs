//! Honest unavailable subsystem panel with direct link to Diagnostics.

#[cfg(feature = "gpui-ui")]
use crate::ui::components::action_button::{ButtonVariant, render_action_button};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::{IconName, render_icon};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, ElementId, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

#[cfg(feature = "gpui-ui")]
pub fn render_unavailable_panel<F>(
    id: impl Into<ElementId>,
    heading: impl Into<SharedString>,
    reason: impl Into<SharedString>,
    on_open_diagnostics: F,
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
        .gap_4()
        .w_full()
        .p_4()
        .rounded_lg()
        .bg(c.bg_surface)
        .border_1()
        .border_color(c.border_subtle)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .flex_1()
                .child(render_icon(IconName::Unavailable, 20.0, c.text_muted))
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
                                .text_color(c.text_primary)
                                .child(heading.into()),
                        )
                        .child(
                            div()
                                .text_size(px(theme.typography.label_px))
                                .font_family(theme.typography.font_ui)
                                .text_color(c.text_secondary)
                                .child(reason.into()),
                        ),
                ),
        )
        .child(render_action_button(
            id,
            "Open Diagnostics",
            ButtonVariant::Secondary,
            true,
            false,
            None,
            on_open_diagnostics,
            cx,
        ))
}
