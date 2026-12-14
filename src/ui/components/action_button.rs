//! Reusable semantic action button component for GPUI.

use crate::core::events::AppCommand;

#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{
    App, Div, ElementId, FocusHandle, FontWeight, SharedString, Stateful, Window, div, prelude::*,
    px,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Ghost,
    Link,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionButton {
    pub label: String,
    pub variant: ButtonVariant,
    pub is_enabled: bool,
    pub is_loading: bool,
    pub command: Option<AppCommand>,
}

impl ActionButton {
    pub fn new(label: impl Into<String>, variant: ButtonVariant) -> Self {
        Self {
            label: label.into(),
            variant,
            is_enabled: true,
            is_loading: false,
            command: None,
        }
    }

    pub fn with_command(mut self, cmd: AppCommand) -> Self {
        self.command = Some(cmd);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_enabled = !disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.is_loading = loading;
        self
    }
}

/// Build a styled GPUI button with semantic role, keyboard focus ring, hover/active, and disabled/loading states.
#[cfg(feature = "gpui-ui")]
#[allow(
    clippy::too_many_arguments,
    reason = "UI button builder accepts explicit styling and interaction flags"
)]
pub fn render_action_button<F>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    enabled: bool,
    loading: bool,
    focus_handle: Option<&FocusHandle>,
    on_click: F,
    cx: &App,
) -> Stateful<Div>
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
{
    let theme = Theme::global(cx);
    let c = &theme.colors;
    let interactive = enabled && !loading;

    let (bg, hover_bg, border_color, text_color) = match variant {
        ButtonVariant::Primary => (
            c.accent_primary,
            c.accent_primary_hover,
            c.accent_primary,
            c.text_primary,
        ),
        ButtonVariant::Secondary => (c.bg_surface, c.bg_elevated, c.border_subtle, c.text_primary),
        ButtonVariant::Danger => (
            c.bg_surface,
            c.status_hot.alpha(0.18),
            c.status_hot.alpha(0.65),
            c.status_hot,
        ),
        ButtonVariant::Ghost => (
            c.transparent,
            c.bg_elevated,
            c.transparent,
            c.text_secondary,
        ),
        ButtonVariant::Link => (
            c.transparent,
            c.transparent,
            c.transparent,
            c.accent_primary_hover,
        ),
    };

    let display_label = if loading {
        SharedString::from(format!("{}…", label.into()))
    } else {
        label.into()
    };

    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .px_3()
        .rounded_md()
        .border_1()
        .border_color(border_color)
        .bg(bg)
        .text_color(text_color)
        .text_size(px(theme.typography.label_px))
        .font_family(theme.typography.font_ui)
        .font_weight(if matches!(variant, ButtonVariant::Primary) {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .whitespace_nowrap()
        .child(display_label);

    if let Some(handle) = focus_handle {
        el = el.track_focus(handle);
    }

    let focus_border = c.border_strong;
    if interactive {
        el = el
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .active(|style| style.opacity(0.85))
            .focus_visible(move |style| style.border_color(focus_border))
            .on_click(on_click);
    } else {
        el = el.opacity(0.45).cursor_default();
    }

    el
}
