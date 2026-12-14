//! Vector line icons and ZenOmen brand emblem for GPUI.

#[cfg(feature = "gpui-ui")]
use std::sync::{Arc, OnceLock};

#[cfg(feature = "gpui-ui")]
use gpui::{Image, ImageFormat, IntoElement, Rgba, Styled, img, px, svg};

/// Named 20x20 line glyphs matching ZenOmen's iconography spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconName {
    Enso,
    Cpu,
    Gpu,
    Memory,
    Fan,
    Power,
    Keyboard,
    Settings,
    Warning,
    Unavailable,
    Stethoscope,
    Network,
}

impl IconName {
    /// Map legacy string icon names to [`IconName`].
    pub fn from_name(name: &str) -> Self {
        match name {
            "enso" | "dashboard" => Self::Enso,
            "cpu" => Self::Cpu,
            "gpu" => Self::Gpu,
            "memory" | "ram" => Self::Memory,
            "fan" => Self::Fan,
            "power" | "speed" => Self::Power,
            "keyboard" | "palette" => Self::Keyboard,
            "settings" => Self::Settings,
            "network" => Self::Network,
            "warning" => Self::Warning,
            "unavailable" => Self::Unavailable,
            "stethoscope" | "diagnostics" | "build" => Self::Stethoscope,
            _ => Self::Enso,
        }
    }

    #[cfg(feature = "gpui-ui")]
    fn svg_bytes(self) -> &'static [u8] {
        match self {
            Self::Enso => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M 14.4 4.6 A 7.2 7.2 0 1 0 15.4 12.4"/></svg>"#,
            Self::Cpu => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 6 6 H 14 V 14 H 6 Z M 8.5 8.5 H 11.5 V 11.5 H 8.5 Z M 10 2.5 V 6 M 10 14 V 17.5 M 2.5 10 H 6 M 14 10 H 17.5"/></svg>"#,
            Self::Gpu => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 2.5 6 H 17.5 V 14 H 2.5 Z M 7.5 10 A 2.5 2.5 0 1 0 12.5 10 A 2.5 2.5 0 1 0 7.5 10 M 5 16 H 15"/></svg>"#,
            Self::Memory => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 2.5 7 H 17.5 V 13 H 2.5 Z M 6 13 V 16 M 10 13 V 16 M 14 13 V 16 M 6 9.5 H 14"/></svg>"#,
            Self::Fan => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 8.4 10 A 1.6 1.6 0 1 0 11.6 10 A 1.6 1.6 0 1 0 8.4 10 M 10 8.4 C 10 4.5 12.2 3 14 4.2 C 15.2 6.2 13 8.4 10 8.4 M 11.4 10.9 C 14.8 12.2 15.2 14.8 13.9 16.1 C 11.8 15.9 10.6 13.7 11.4 10.9 M 8.6 10.9 C 5.2 12.2 4.8 14.8 6.1 16.1 C 8.2 15.9 9.4 13.7 8.6 10.9"/></svg>"#,
            Self::Power => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 10 2.5 V 9.5 M 6.2 5.4 A 6.2 6.2 0 1 0 13.8 5.4"/></svg>"#,
            Self::Keyboard => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 2.5 6.5 H 17.5 V 13.5 H 2.5 Z M 5 9 V 10.5 M 8 9 V 10.5 M 11 9 V 10.5 M 14 9 V 10.5 M 6.5 12 H 13.5"/></svg>"#,
            Self::Settings => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 7.5 10 A 2.5 2.5 0 1 0 12.5 10 A 2.5 2.5 0 1 0 7.5 10 M 10 2 V 4 M 10 16 V 18 M 2 10 H 4 M 16 10 H 18 M 4.3 4.3 L 5.7 5.7 M 14.3 14.3 L 15.7 15.7 M 15.7 4.3 L 14.3 5.7 M 5.7 14.3 L 4.3 15.7"/></svg>"#,
            Self::Warning => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 10 2.5 L 18 17 H 2 Z M 10 8 V 12 M 10 14.6 V 14.7"/></svg>"#,
            Self::Unavailable => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 3 10 A 7 7 0 1 0 17 10 A 7 7 0 1 0 3 10 M 5.2 5.2 L 14.8 14.8"/></svg>"#,
            Self::Stethoscope => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 6 2.5 V 7 A 4 4 0 0 0 14 7 V 2.5 M 4 2.5 H 8 M 12 2.5 H 16 M 10 11 V 13 A 2.5 2.5 0 0 0 15 13 V 11.5 M 13.5 10.5 A 1.5 1.5 0 1 0 16.5 10.5 A 1.5 1.5 0 1 0 13.5 10.5"/></svg>"#,
            Self::Network => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M 6.5 3 V 11 M 6.5 11 L 3.8 8.3 M 6.5 11 L 9.2 8.3 M 13.5 17 V 9 M 13.5 9 L 10.8 11.7 M 13.5 9 L 16.2 11.7"/></svg>"#,
        }
    }
}

/// Render a monochrome vector icon tinted by `tint`.
#[cfg(feature = "gpui-ui")]
pub fn render_icon(icon: IconName, size_px: f32, tint: Rgba) -> impl IntoElement {
    svg()
        .data(icon.svg_bytes())
        .size(px(size_px))
        .flex_shrink_0()
        .text_color(tint)
}

#[cfg(feature = "gpui-ui")]
static ZENOMEN_LOGO_BYTES: &[u8] =
    include_bytes!("../../../data/icons/hicolor/128x128/apps/zenomen.png");

#[cfg(feature = "gpui-ui")]
static ZENOMEN_LOGO_IMAGE: OnceLock<Arc<Image>> = OnceLock::new();

/// Render the ZenOmen Indigo + Gold emblem from the bundled raster icon.
#[cfg(feature = "gpui-ui")]
pub fn render_brand_emblem(size_px: f32) -> impl IntoElement {
    let logo = ZENOMEN_LOGO_IMAGE.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            ZENOMEN_LOGO_BYTES.to_vec(),
        ))
    });
    img(Arc::clone(logo))
        .size(px(size_px))
        .rounded_sm()
        .flex_shrink_0()
}
