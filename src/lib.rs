//! ZenOmen library crate.
//!
//! Exposes core application state, hardware provider abstraction, and the
//! GPUI desktop presentation layer.

// The UI is a default feature, not a hard dependency: `zenomen-hw` runs as root/SYSTEM
// and must not compile or link the GPUI toolkit it never creates a window with.
pub mod config;
pub mod core;
pub mod desktop;
pub mod hardware;
pub mod logging;
pub mod rgb;
pub mod service;
#[cfg(any(feature = "gpui-ui", feature = "ui"))]
pub mod ui;
pub mod update;
