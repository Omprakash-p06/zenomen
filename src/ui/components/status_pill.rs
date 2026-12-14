//! Semantic status pill component (glyph/dot + label, never color-only).

#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::{IconName, render_icon};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, FontWeight, IntoElement, SharedString, div, prelude::*, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    Cool,
    Warm,
    Hot,
    Info,
    Unavailable,
}

#[cfg(feature = "gpui-ui")]
pub fn render_status_pill(
    tone: StatusTone,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    filled: bool,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::global(cx);
    let c = &theme.colors;
    let color = match tone {
        StatusTone::Cool => c.status_cool,
        StatusTone::Warm => c.status_warm,
        StatusTone::Hot => c.status_hot,
        StatusTone::Info => c.accent_primary_hover,
        StatusTone::Unavailable => c.text_muted,
    };

    let bg = if filled { color } else { color.alpha(0.10) };
    let ink = if filled { c.bg_canvas } else { color };

    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .h(px(24.0))
        .px_2p5()
        .rounded_full()
        .border_1()
        .border_color(color.alpha(0.55))
        .bg(bg)
        .flex_shrink_0();

    if let Some(icon_name) = icon {
        row = row.child(render_icon(icon_name, 12.0, ink));
    } else {
        row = row.child(div().size(px(6.0)).rounded_full().bg(ink).flex_shrink_0());
    }

    row.child(
        div()
            .text_size(px(theme.typography.label_px))
            .font_family(theme.typography.font_ui)
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .whitespace_nowrap()
            .child(label.into()),
    )
}
