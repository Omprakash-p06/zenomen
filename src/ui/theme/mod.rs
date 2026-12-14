//! Theme system combining colors, typography, and spacing for ZenOmen GPUI.

pub mod colors;
pub mod spacing;
pub mod typography;

#[cfg(feature = "gpui-ui")]
pub use colors::ThemeColors;
pub use colors::{Palette, RgbaColor};
pub use spacing::Spacing;
#[cfg(feature = "gpui-ui")]
pub use typography::register_bundled_fonts;
pub use typography::{FONT_MONO, FONT_UI, FontWeight, TextStyle, Typography};

#[cfg(feature = "gpui-ui")]
use gpui::{App, Global, ReadGlobal};

/// Global design-system token container registered in GPUI's app context.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub dark_mode: bool,
    #[cfg(feature = "gpui-ui")]
    pub colors: ThemeColors,
    pub spacing: Spacing,
    pub typography: Typography,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            dark_mode: true,
            #[cfg(feature = "gpui-ui")]
            colors: ThemeColors::dark(),
            spacing: Spacing::default(),
            typography: Typography::default(),
        }
    }
}

#[cfg(feature = "gpui-ui")]
impl Global for Theme {}

#[cfg(feature = "gpui-ui")]
impl Theme {
    /// Read the active theme global from GPUI's `App` context.
    pub fn global(cx: &App) -> &Self {
        <Self as ReadGlobal>::global(cx)
    }
}

/// Convenience extension trait for reading [`Theme`] from any GPUI context.
#[cfg(feature = "gpui-ui")]
pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

#[cfg(feature = "gpui-ui")]
impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        Theme::global(self)
    }
}
