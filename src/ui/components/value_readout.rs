//! High-visibility monospace value readout display component for GPUI.

use crate::ui::theme::{Palette, RgbaColor};

#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, FontWeight, IntoElement, Rgba, SharedString, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct ValueReadout {
    pub label: String,
    pub numeric_value: f32,
    pub unit: String,
    pub threshold_warn: Option<f32>,
    pub threshold_crit: Option<f32>,
}

impl ValueReadout {
    pub fn new(label: impl Into<String>, value: f32, unit: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            numeric_value: value,
            unit: unit.into(),
            threshold_warn: None,
            threshold_crit: None,
        }
    }

    pub fn with_thresholds(mut self, warn: f32, crit: f32) -> Self {
        self.threshold_warn = Some(warn);
        self.threshold_crit = Some(crit);
        self
    }

    pub fn status_color(&self) -> RgbaColor {
        if let Some(crit) = self.threshold_crit
            && self.numeric_value >= crit
        {
            Palette::STATUS_HOT
        } else if let Some(warn) = self.threshold_warn
            && self.numeric_value >= warn
        {
            Palette::STATUS_WARM
        } else {
            Palette::STATUS_COOL
        }
    }
}

/// Render a monospace telemetry value paired with its unit label.
#[cfg(feature = "gpui-ui")]
pub fn render_value_readout(
    value: impl Into<SharedString>,
    unit: impl Into<SharedString>,
    value_size_px: f32,
    value_color: Option<Rgba>,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::global(cx);
    let c = &theme.colors;
    let unit_str: SharedString = unit.into();

    div()
        .flex()
        .flex_row()
        .items_baseline()
        .gap_1p5()
        .child(
            div()
                .font_family(theme.typography.font_mono)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(value_size_px))
                .text_color(value_color.unwrap_or(c.text_primary))
                .child(value.into()),
        )
        .when(!unit_str.is_empty(), |el| {
            el.child(
                div()
                    .font_family(theme.typography.font_mono)
                    .text_size(px(theme.typography.label_px))
                    .text_color(c.text_muted)
                    .child(unit_str),
            )
        })
}
