//! ZenOmen color design tokens (Indigo + Gold Hardware Aesthetic).
//!
//! Dark-first, low-glare neutral surface hierarchy avoiding pure `#000000`
//! and reserving brand/status accents strictly for active states and thermal semantics.

#[cfg(feature = "gpui-ui")]
use gpui::{Hsla, Rgba};

/// Portable 8-bit RGBA color token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    /// Construct an opaque RGB color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Construct an RGBA color with explicit alpha.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Format as `#RRGGBBAA`.
    pub fn to_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
    }

    /// Convert to GPUI [`Rgba`].
    #[cfg(feature = "gpui-ui")]
    pub fn to_gpui(self) -> Rgba {
        Rgba {
            r: self.r as f32 / 255.0,
            g: self.g as f32 / 255.0,
            b: self.b as f32 / 255.0,
            a: self.a as f32 / 255.0,
        }
    }

    /// Convert to GPUI [`Hsla`].
    #[cfg(feature = "gpui-ui")]
    pub fn to_hsla(self) -> Hsla {
        self.to_gpui().into()
    }
}

/// Canonical color palette constants.
pub struct Palette;

impl Palette {
    // Neutral Surface Hierarchy (Dark-First, Low-Glare)
    pub const BG_CANVAS: RgbaColor = RgbaColor::rgb(0x0E, 0x10, 0x15);
    pub const BG_SIDEBAR: RgbaColor = RgbaColor::rgb(0x12, 0x15, 0x1C);
    pub const BG_SURFACE: RgbaColor = RgbaColor::rgb(0x16, 0x1A, 0x23);
    pub const BG_ELEVATED: RgbaColor = RgbaColor::rgb(0x1D, 0x22, 0x2E);

    // Legacy aliases retained for view-model compatibility
    pub const BG_APP: RgbaColor = Self::BG_CANVAS;
    pub const BG_SURFACE_HOVER: RgbaColor = Self::BG_ELEVATED;
    pub const BG_SURFACE_ACTIVE: RgbaColor = RgbaColor::rgb(0x24, 0x2A, 0x38);

    // 1px Hairline Borders
    pub const BORDER_SUBTLE: RgbaColor = RgbaColor::rgb(0x24, 0x2A, 0x38);
    pub const BORDER_STRONG: RgbaColor = RgbaColor::rgb(0x32, 0x3B, 0x4E);
    pub const BORDER_FOCUS: RgbaColor = Self::ACCENT_PRIMARY;

    // Text Hierarchy (WCAG AA/AAA on bg.surface)
    pub const TEXT_PRIMARY: RgbaColor = RgbaColor::rgb(0xEE, 0xF1, 0xF7);
    pub const TEXT_SECONDARY: RgbaColor = RgbaColor::rgb(0x9C, 0xA6, 0xBA);
    pub const TEXT_MUTED: RgbaColor = RgbaColor::rgb(0x64, 0x6F, 0x84);

    // Brand Accents (Indigo + Gold)
    pub const ACCENT_PRIMARY: RgbaColor = RgbaColor::rgb(0x63, 0x66, 0xF1);
    pub const ACCENT_PRIMARY_HOVER: RgbaColor = RgbaColor::rgb(0x81, 0x8C, 0xF8);
    pub const ACCENT_GOLD: RgbaColor = RgbaColor::rgb(0xD4, 0xA8, 0x53);

    // Thermal & Service Semantics
    pub const STATUS_COOL: RgbaColor = RgbaColor::rgb(0x22, 0xC5, 0x5E);
    pub const STATUS_WARM: RgbaColor = RgbaColor::rgb(0xF5, 0x9E, 0x0B);
    pub const STATUS_HOT: RgbaColor = RgbaColor::rgb(0xEF, 0x44, 0x44);

    // Semantic aliases
    pub const STATUS_SUCCESS: RgbaColor = Self::STATUS_COOL;
    pub const STATUS_WARNING: RgbaColor = Self::STATUS_WARM;
    pub const STATUS_ERROR: RgbaColor = Self::STATUS_HOT;
    pub const STATUS_INFO: RgbaColor = Self::ACCENT_PRIMARY;

    // Chart Traces
    pub const CHART_CPU: RgbaColor = Self::ACCENT_PRIMARY;
    pub const CHART_GPU: RgbaColor = Self::ACCENT_GOLD;
    pub const CHART_RAM: RgbaColor = Self::STATUS_COOL;
}

/// Resolved GPUI colors exposed through [`crate::ui::theme::Theme`].
#[cfg(feature = "gpui-ui")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeColors {
    pub bg_canvas: Rgba,
    pub bg_sidebar: Rgba,
    pub bg_surface: Rgba,
    pub bg_elevated: Rgba,
    pub border_subtle: Rgba,
    pub border_strong: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent_primary: Rgba,
    pub accent_primary_hover: Rgba,
    pub accent_gold: Rgba,
    pub status_cool: Rgba,
    pub status_warm: Rgba,
    pub status_hot: Rgba,
    pub chart_cpu: Rgba,
    pub chart_gpu: Rgba,
    pub chart_ram: Rgba,
    pub transparent: Rgba,
}

#[cfg(feature = "gpui-ui")]
impl Default for ThemeColors {
    fn default() -> Self {
        Self::dark()
    }
}

#[cfg(feature = "gpui-ui")]
impl ThemeColors {
    /// Default dark Indigo + Gold hardware palette.
    pub fn dark() -> Self {
        Self {
            bg_canvas: Palette::BG_CANVAS.to_gpui(),
            bg_sidebar: Palette::BG_SIDEBAR.to_gpui(),
            bg_surface: Palette::BG_SURFACE.to_gpui(),
            bg_elevated: Palette::BG_ELEVATED.to_gpui(),
            border_subtle: Palette::BORDER_SUBTLE.to_gpui(),
            border_strong: Palette::BORDER_STRONG.to_gpui(),
            text_primary: Palette::TEXT_PRIMARY.to_gpui(),
            text_secondary: Palette::TEXT_SECONDARY.to_gpui(),
            text_muted: Palette::TEXT_MUTED.to_gpui(),
            accent_primary: Palette::ACCENT_PRIMARY.to_gpui(),
            accent_primary_hover: Palette::ACCENT_PRIMARY_HOVER.to_gpui(),
            accent_gold: Palette::ACCENT_GOLD.to_gpui(),
            status_cool: Palette::STATUS_COOL.to_gpui(),
            status_warm: Palette::STATUS_WARM.to_gpui(),
            status_hot: Palette::STATUS_HOT.to_gpui(),
            chart_cpu: Palette::CHART_CPU.to_gpui(),
            chart_gpu: Palette::CHART_GPU.to_gpui(),
            chart_ram: Palette::CHART_RAM.to_gpui(),
            transparent: Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
        }
    }

    /// Semantic thermal color for temperature in Celsius.
    pub fn thermal_color(&self, temp_c: f32) -> Rgba {
        if temp_c > 80.0 {
            self.status_hot
        } else if temp_c >= 65.0 {
            self.status_warm
        } else {
            self.status_cool
        }
    }
}
