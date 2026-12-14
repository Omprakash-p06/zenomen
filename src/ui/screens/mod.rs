//! High-level screen models and GPUI screen views for ZenOmen.

pub mod cooling;
pub mod diagnostics;
pub mod lighting;
pub mod overview;
pub mod performance;
pub mod settings;

pub use cooling::CoolingScreen;
pub use diagnostics::DiagnosticsScreen;
pub use lighting::LightingScreen;
pub use overview::OverviewScreen;
pub use performance::PerformanceScreen;
pub use settings::SettingsScreen;

#[cfg(feature = "gpui-ui")]
pub use cooling::CoolingView;
#[cfg(feature = "gpui-ui")]
pub use diagnostics::DiagnosticsView;
#[cfg(feature = "gpui-ui")]
pub use lighting::LightingView;
#[cfg(feature = "gpui-ui")]
pub use overview::OverviewView;
#[cfg(feature = "gpui-ui")]
pub use performance::PerformanceView;
#[cfg(feature = "gpui-ui")]
pub use settings::SettingsView;
