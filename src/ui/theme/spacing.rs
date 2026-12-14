//! Spacing and layout metrics for ZenOmen desktop UI (4px/8px grid).

/// Window, shell, and spacing metrics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    pub default_width_px: f32,
    pub default_height_px: f32,
    pub min_width_px: f32,
    pub min_height_px: f32,
    pub sidebar_width_px: f32,
    pub titlebar_height_px: f32,
    pub header_height_px: f32,
    pub status_strip_height_px: f32,
    pub max_content_width_px: f32,
    pub xxs_px: f32,
    pub xs_px: f32,
    pub sm_px: f32,
    pub md_px: f32,
    pub lg_px: f32,
    pub xl_px: f32,
    pub radius_sm_px: f32,
    pub radius_md_px: f32,
    pub radius_lg_px: f32,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            default_width_px: Self::WINDOW_DEFAULT_WIDTH_PX,
            default_height_px: Self::WINDOW_DEFAULT_HEIGHT_PX,
            min_width_px: Self::WINDOW_MIN_WIDTH_PX,
            min_height_px: Self::WINDOW_MIN_HEIGHT_PX,
            sidebar_width_px: Self::SIDEBAR_WIDTH_PX,
            titlebar_height_px: Self::TITLEBAR_HEIGHT_PX,
            header_height_px: Self::HEADER_HEIGHT_PX,
            status_strip_height_px: Self::STATUS_STRIP_HEIGHT_PX,
            max_content_width_px: Self::MAX_CONTENT_WIDTH_PX,
            xxs_px: Self::PADDING_XXS,
            xs_px: Self::PADDING_XS,
            sm_px: Self::PADDING_SM,
            md_px: Self::PADDING_MD,
            lg_px: Self::PADDING_LG,
            xl_px: Self::PADDING_XL,
            radius_sm_px: Self::RADIUS_SM,
            radius_md_px: Self::RADIUS_MD,
            radius_lg_px: Self::RADIUS_LG,
        }
    }
}

impl Spacing {
    pub const WINDOW_DEFAULT_WIDTH_PX: f32 = 1180.0;
    pub const WINDOW_DEFAULT_HEIGHT_PX: f32 = 760.0;
    pub const WINDOW_MIN_WIDTH_PX: f32 = 940.0;
    pub const WINDOW_MIN_HEIGHT_PX: f32 = 620.0;
    pub const SIDEBAR_WIDTH_PX: f32 = 216.0;
    pub const TITLEBAR_HEIGHT_PX: f32 = 38.0;
    pub const HEADER_HEIGHT_PX: f32 = 60.0;
    pub const STATUS_STRIP_HEIGHT_PX: f32 = 38.0;
    pub const MAX_CONTENT_WIDTH_PX: f32 = 1040.0;

    pub const PADDING_XXS: f32 = 4.0;
    pub const PADDING_XS: f32 = 8.0;
    pub const PADDING_SM: f32 = 12.0;
    pub const PADDING_MD: f32 = 16.0;
    pub const PADDING_LG: f32 = 24.0;
    pub const PADDING_XL: f32 = 32.0;

    pub const RADIUS_SM: f32 = 4.0;
    pub const RADIUS_MD: f32 = 8.0;
    pub const RADIUS_LG: f32 = 12.0;
}
