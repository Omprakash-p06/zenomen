//! ZenOmen typography styles and bundled font registration for GPUI.

#[cfg(feature = "gpui-ui")]
use std::borrow::Cow;

#[cfg(feature = "gpui-ui")]
use gpui::App;

/// Primary prose font family bundled in `data/fonts/`.
pub const FONT_UI: &str = "Inter";
/// Monospace font family for telemetry readouts (`°C`, `RPM`, `W`, `MHz`, `%`).
pub const FONT_MONO: &str = "JetBrains Mono";

#[cfg(feature = "gpui-ui")]
static INTER_REGULAR: &[u8] = include_bytes!("../../../data/fonts/Inter-Regular.ttf");
#[cfg(feature = "gpui-ui")]
static INTER_SEMIBOLD: &[u8] = include_bytes!("../../../data/fonts/Inter-SemiBold.ttf");
#[cfg(feature = "gpui-ui")]
static JETBRAINS_MONO_REGULAR: &[u8] =
    include_bytes!("../../../data/fonts/JetBrainsMono-Regular.ttf");

/// Register bundled `Inter` and `JetBrains Mono` fonts with GPUI's text system.
#[cfg(feature = "gpui-ui")]
pub fn register_bundled_fonts(cx: &App) {
    let fonts = vec![
        Cow::Borrowed(INTER_REGULAR),
        Cow::Borrowed(INTER_SEMIBOLD),
        Cow::Borrowed(JETBRAINS_MONO_REGULAR),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        tracing::warn!(error = %err, "failed to register bundled fonts; falling back to system fonts");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    Medium,
    SemiBold,
    Bold,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub font_family: &'static str,
    pub size_px: f32,
    pub weight: FontWeight,
    pub line_height_px: f32,
}

/// Canonical ZenOmen typography scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    pub font_ui: &'static str,
    pub font_mono: &'static str,
    pub title_px: f32,
    pub heading_px: f32,
    pub body_px: f32,
    pub label_px: f32,
    pub readout_lg_px: f32,
    pub readout_md_px: f32,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            font_ui: FONT_UI,
            font_mono: FONT_MONO,
            title_px: 20.0,
            heading_px: 15.0,
            body_px: 13.0,
            label_px: 11.5,
            readout_lg_px: 26.0,
            readout_md_px: 18.0,
        }
    }
}

impl Typography {
    pub const HEADING_LARGE: TextStyle = TextStyle {
        font_family: FONT_UI,
        size_px: 24.0,
        weight: FontWeight::Bold,
        line_height_px: 32.0,
    };

    pub const HEADING_MEDIUM: TextStyle = TextStyle {
        font_family: FONT_UI,
        size_px: 18.0,
        weight: FontWeight::SemiBold,
        line_height_px: 24.0,
    };

    pub const BODY: TextStyle = TextStyle {
        font_family: FONT_UI,
        size_px: 13.0,
        weight: FontWeight::Normal,
        line_height_px: 18.0,
    };

    pub const CAPTION: TextStyle = TextStyle {
        font_family: FONT_UI,
        size_px: 11.5,
        weight: FontWeight::Medium,
        line_height_px: 16.0,
    };

    pub const MONO_READOUT: TextStyle = TextStyle {
        font_family: FONT_MONO,
        size_px: 22.0,
        weight: FontWeight::Bold,
        line_height_px: 28.0,
    };
}
