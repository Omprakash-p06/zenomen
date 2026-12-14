//! Canvas-backed sparkline renderer for metric cards.

#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{
    App, IntoElement, PathBuilder, Pixels, Point, Rgba, canvas, div, linear_color_stop,
    linear_gradient, point, prelude::*, px,
};

/// Paint contiguous non-gap segments of a 0..100 normalized series onto a GPUI window.
#[cfg(feature = "gpui-ui")]
pub fn paint_series_segments(
    samples: &[Option<f32>],
    capacity: usize,
    bounds: gpui::Bounds<Pixels>,
    stroke_color: Rgba,
    stroke_width_px: f32,
    fill_alpha: f32,
    window: &mut gpui::Window,
) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width <= 1.0 || height <= 1.0 {
        return;
    }

    let reported = samples
        .iter()
        .filter(|sample| sample.is_some_and(|v| v.is_finite()))
        .count();
    if reported < 2 {
        return;
    }

    let cap = capacity.max(samples.len()).max(2);
    let step = width / (cap - 1) as f32;
    let start_offset = width - step * samples.len().saturating_sub(1) as f32;
    let bottom_y = bounds.origin.y + bounds.size.height;

    let mut segments: Vec<Vec<Point<Pixels>>> = Vec::new();
    let mut current: Vec<Point<Pixels>> = Vec::new();

    for (index, sample) in samples.iter().enumerate() {
        let Some(value) = sample.filter(|v| v.is_finite()) else {
            if current.len() >= 2 {
                segments.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            continue;
        };

        let x = bounds.origin.x + px(start_offset + step * index as f32);
        let y = bounds.origin.y + px(height * (1.0 - value.clamp(0.0, 100.0) / 100.0));
        current.push(point(x, y));
    }
    if current.len() >= 2 {
        segments.push(current);
    }

    for seg in segments {
        if fill_alpha > 0.0 {
            let mut fill = PathBuilder::fill();
            fill.move_to(point(seg[0].x, bottom_y));
            for p in &seg {
                fill.line_to(*p);
            }
            if let Some(last) = seg.last() {
                fill.line_to(point(last.x, bottom_y));
            }
            fill.close();
            if let Ok(path) = fill.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        180.0,
                        linear_color_stop(stroke_color.alpha(fill_alpha), 0.0),
                        linear_color_stop(stroke_color.alpha(0.0), 1.0),
                    ),
                );
            }
        }

        let mut stroke = PathBuilder::stroke(px(stroke_width_px));
        stroke.move_to(seg[0]);
        for p in &seg[1..] {
            stroke.line_to(*p);
        }
        if let Ok(path) = stroke.build() {
            window.paint_path(path, stroke_color);
        }
    }
}

/// Render a compact 28px sparkline canvas inside a metric card.
#[cfg(feature = "gpui-ui")]
pub fn render_sparkline(
    samples: Vec<Option<f32>>,
    capacity: usize,
    color: Rgba,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::global(cx);
    let _ = theme;
    div().w_full().h(px(28.0)).child(
        canvas(
            move |_, _, _| {},
            move |bounds, _, window, _| {
                paint_series_segments(&samples, capacity, bounds, color, 1.5, 0.14, window);
            },
        )
        .size_full(),
    )
}
