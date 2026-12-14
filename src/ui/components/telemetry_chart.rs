//! Historical multi-series telemetry chart visualizer (GPUI canvas + PathBuilder).

#[cfg(feature = "gpui-ui")]
use crate::ui::components::sparkline::paint_series_segments;
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{
    App, FontWeight, IntoElement, PathBuilder, Rgba, SharedString, canvas, div, point, prelude::*,
    px, quad,
};

#[derive(Debug, Clone, PartialEq)]
pub struct TelemetryChart {
    pub title: String,
    pub series_name: String,
    pub unit: String,
    pub history_seconds: usize,
    pub data_points: Vec<Option<f32>>,
    pub min_val: f32,
    pub max_val: f32,
}

impl TelemetryChart {
    pub fn new(
        title: impl Into<String>,
        series_name: impl Into<String>,
        unit: impl Into<String>,
        history_seconds: usize,
        data_points: Vec<Option<f32>>,
        min_val: f32,
        max_val: f32,
    ) -> Self {
        Self {
            title: title.into(),
            series_name: series_name.into(),
            unit: unit.into(),
            history_seconds,
            data_points,
            min_val,
            max_val,
        }
    }

    pub fn latest_value(&self) -> Option<f32> {
        self.data_points.iter().rev().flatten().copied().next()
    }
}

#[cfg(feature = "gpui-ui")]
fn has_plottable_series(samples: &[Option<f32>]) -> bool {
    samples
        .iter()
        .filter(|sample| sample.is_some_and(|v| v.is_finite()))
        .count()
        >= 2
}

#[cfg(feature = "gpui-ui")]
fn legend_item(swatch: Rgba, label: &'static str, cx: &App) -> impl IntoElement {
    let theme = Theme::global(cx);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(div().size(px(8.0)).rounded_sm().bg(swatch))
        .child(
            div()
                .text_size(px(theme.typography.label_px))
                .font_family(theme.typography.font_ui)
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.colors.text_secondary)
                .child(label),
        )
}

/// Render the wide multi-series utilization history chart (`CPU`, `GPU`, `RAM`).
#[cfg(feature = "gpui-ui")]
pub fn render_telemetry_chart(
    cpu_samples: Vec<Option<f32>>,
    gpu_samples: Vec<Option<f32>>,
    ram_samples: Vec<Option<f32>>,
    capacity: usize,
    window_seconds: usize,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::global(cx);
    let c = theme.colors;
    let has_any = has_plottable_series(&cpu_samples)
        || has_plottable_series(&gpu_samples)
        || has_plottable_series(&ram_samples);

    let grid_color = c.border_subtle;
    let threshold_color = c.status_warm.alpha(0.35);

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap_2p5()
        .p_3()
        .rounded_md()
        .bg(c.bg_canvas)
        .border_1()
        .border_color(c.border_subtle)
        .child(
            div()
                .relative()
                .w_full()
                .h(px(164.0))
                .child(
                    canvas(
                        move |_, _, _| {},
                        move |bounds, _, window, _| {
                            let h = f32::from(bounds.size.height);
                            let w = f32::from(bounds.size.width);
                            if w <= 1.0 || h <= 1.0 {
                                return;
                            }

                            // 100%, 50%, 0% hairline horizontal rules
                            for ratio in [0.0_f32, 0.5, 1.0] {
                                let y = bounds.origin.y + px((h - 1.0) * ratio);
                                let line_bounds = gpui::Bounds {
                                    origin: point(bounds.origin.x, y),
                                    size: gpui::size(bounds.size.width, px(1.0)),
                                };
                                window.paint_quad(quad(
                                    line_bounds,
                                    px(0.0),
                                    grid_color,
                                    px(0.0),
                                    gpui::transparent_black(),
                                    Default::default(),
                                ));
                            }

                            // Dashed 80% threshold guide
                            let y80 = bounds.origin.y + px(h * 0.20);
                            let mut dash_builder =
                                PathBuilder::stroke(px(1.0)).dash_array(&[px(5.0), px(4.0)]);
                            dash_builder.move_to(point(bounds.origin.x, y80));
                            dash_builder.line_to(point(bounds.origin.x + bounds.size.width, y80));
                            if let Ok(path) = dash_builder.build() {
                                window.paint_path(path, threshold_color);
                            }

                            paint_series_segments(
                                &ram_samples,
                                capacity,
                                bounds,
                                c.chart_ram,
                                1.75,
                                0.08,
                                window,
                            );
                            paint_series_segments(
                                &gpu_samples,
                                capacity,
                                bounds,
                                c.chart_gpu,
                                2.0,
                                0.12,
                                window,
                            );
                            paint_series_segments(
                                &cpu_samples,
                                capacity,
                                bounds,
                                c.chart_cpu,
                                2.0,
                                0.18,
                                window,
                            );
                        },
                    )
                    .size_full(),
                )
                .when(!has_any, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(theme.typography.body_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_secondary)
                            .child("Waiting for first reading"),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_4()
                        .child(legend_item(c.chart_cpu, "CPU", cx))
                        .child(legend_item(c.chart_gpu, "GPU", cx))
                        .child(legend_item(c.chart_ram, "RAM", cx)),
                )
                .child(
                    div()
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_mono)
                        .text_color(c.text_muted)
                        .child(SharedString::from(format!(
                            "Window: {}s · 80% guide",
                            window_seconds
                        ))),
                ),
        )
}
