//! Flat section container with 1px hairline border (no nested cards).

#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{AnyElement, App, Div, FontWeight, SharedString, div, prelude::*, px};

#[cfg(feature = "gpui-ui")]
pub fn section_card(title: impl Into<SharedString>, cx: &App) -> Div {
    let theme = Theme::global(cx);
    let c = &theme.colors;

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(c.bg_surface)
        .border_1()
        .border_color(c.border_subtle)
        .child(
            div()
                .text_size(px(theme.typography.heading_px))
                .font_family(theme.typography.font_ui)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.text_primary)
                .child(title.into()),
        )
}

#[cfg(feature = "gpui-ui")]
pub fn section_card_with_accessory(
    title: impl Into<SharedString>,
    accessory: AnyElement,
    cx: &App,
) -> Div {
    let theme = Theme::global(cx);
    let c = &theme.colors;

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap_3()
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
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .text_size(px(theme.typography.heading_px))
                        .font_family(theme.typography.font_ui)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_primary)
                        .child(title.into()),
                )
                .child(accessory),
        )
}
