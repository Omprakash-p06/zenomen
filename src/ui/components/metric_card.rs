//! Modular telemetry metric card component for GPUI.

use crate::ui::theme::RgbaColor;

#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::{IconName, render_icon};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::sparkline::render_sparkline;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::status_pill::{StatusTone, render_status_pill};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::value_readout::render_value_readout;
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, FontWeight, IntoElement, Rgba, SharedString, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct MetricCard {
    pub title: String,
    pub formatted_value: String,
    pub unit: String,
    pub subtitle: Option<String>,
    pub status_color: Option<RgbaColor>,
    pub progress_ratio: Option<f32>,
}

impl MetricCard {
    pub fn new(
        title: impl Into<String>,
        value: impl Into<String>,
        unit: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            formatted_value: value.into(),
            unit: unit.into(),
            subtitle: None,
            status_color: None,
            progress_ratio: None,
        }
    }

    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn with_progress(mut self, ratio: f32) -> Self {
        self.progress_ratio = Some(ratio.clamp(0.0, 1.0));
        self
    }

    pub fn with_status_color(mut self, color: RgbaColor) -> Self {
        self.status_color = Some(color);
        self
    }
}

#[cfg(feature = "gpui-ui")]
pub struct MetricCardView {
    pub label: SharedString,
    pub icon: IconName,
    pub value: SharedString,
    pub unit: SharedString,
    pub detail: Option<SharedString>,
    pub available: bool,
    pub accent: Rgba,
    pub value_color: Option<Rgba>,
    pub sparkline_samples: Option<Vec<Option<f32>>>,
    pub sparkline_capacity: usize,
}

#[cfg(feature = "gpui-ui")]
pub fn render_metric_card(card: MetricCardView, cx: &App) -> impl IntoElement {
    let theme = Theme::global(cx);
    let c = &theme.colors;
    let is_waiting = card.available && card.value.is_empty();

    let display_value: SharedString = if !card.available {
        "Unavailable".into()
    } else if is_waiting {
        "—".into()
    } else {
        card.value
    };
    let display_unit: SharedString = if !card.available || is_waiting {
        "".into()
    } else {
        card.unit
    };

    let mut root = div()
        .flex()
        .flex_col()
        .justify_between()
        .flex_1()
        .min_w(px(200.0))
        .h(px(164.0))
        .p_4()
        .rounded_lg()
        .bg(c.bg_surface)
        .border_1()
        .border_color(c.border_subtle);

    // Header row: icon + label + optional unavailable badge
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(render_icon(
                    card.icon,
                    16.0,
                    if card.available {
                        card.accent
                    } else {
                        c.text_muted
                    },
                ))
                .child(
                    div()
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.text_secondary)
                        .child(card.label),
                ),
        )
        .when(!card.available, |el| {
            el.child(render_status_pill(
                StatusTone::Unavailable,
                "Unavailable",
                Some(IconName::Unavailable),
                false,
                cx,
            ))
        });

    let value_section = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(render_value_readout(
            display_value,
            display_unit,
            if !card.available || is_waiting {
                theme.typography.heading_px
            } else {
                theme.typography.readout_lg_px
            },
            if !card.available {
                Some(c.text_muted)
            } else if is_waiting {
                Some(c.text_secondary)
            } else {
                card.value_color
            },
            cx,
        ))
        .child(
            div()
                .h(px(16.0))
                .text_size(px(theme.typography.label_px))
                .font_family(theme.typography.font_mono)
                .text_color(c.text_secondary)
                .child(if !card.available {
                    SharedString::new_static("Sensor absent")
                } else if is_waiting {
                    SharedString::new_static("Waiting for first reading")
                } else {
                    card.detail.unwrap_or_default()
                }),
        );

    root = root.child(header).child(value_section);

    if let Some(samples) = card.sparkline_samples.filter(|_| card.available) {
        root = root.child(render_sparkline(
            samples,
            card.sparkline_capacity,
            card.accent,
            cx,
        ));
    } else {
        root = root.child(div().h(px(28.0)));
    }

    root
}
