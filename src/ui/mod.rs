//! GPUI cross-platform presentation layer for ZenOmen.

pub mod app;
pub mod components;
pub mod entities;
pub mod screens;
pub mod theme;

pub use app::GpuiApp;
#[cfg(feature = "gpui-ui")]
pub use app::{GpuiBridgeThreads, GpuiLaunchConfig, run_gpui_app};
pub use components::*;
pub use screens::*;
pub use theme::*;
