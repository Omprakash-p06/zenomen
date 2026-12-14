//! Navigation sidebar component for GPUI.

use crate::core::events::{AppCommand, ScreenId};

#[cfg(feature = "gpui-ui")]
use crate::ui::components::icons::{IconName, render_brand_emblem, render_icon};
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use gpui::{App, FocusHandle, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq)]
pub struct SidebarItem {
    pub screen: ScreenId,
    pub title: &'static str,
    pub icon_name: &'static str,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidebarView {
    pub active_screen: ScreenId,
    pub app_version: String,
    pub items: Vec<SidebarItem>,
}

impl SidebarView {
    pub fn new(active_screen: ScreenId, app_version: impl Into<String>) -> Self {
        let items = vec![
            SidebarItem {
                screen: ScreenId::Overview,
                title: "Overview",
                icon_name: "enso",
                is_active: active_screen == ScreenId::Overview,
            },
            SidebarItem {
                screen: ScreenId::Cooling,
                title: "Cooling",
                icon_name: "fan",
                is_active: active_screen == ScreenId::Cooling,
            },
            SidebarItem {
                screen: ScreenId::Performance,
                title: "Performance",
                icon_name: "power",
                is_active: active_screen == ScreenId::Performance,
            },
            SidebarItem {
                screen: ScreenId::Lighting,
                title: "Lighting",
                icon_name: "keyboard",
                is_active: active_screen == ScreenId::Lighting,
            },
            SidebarItem {
                screen: ScreenId::Settings,
                title: "Settings",
                icon_name: "settings",
                is_active: active_screen == ScreenId::Settings,
            },
            SidebarItem {
                screen: ScreenId::Diagnostics,
                title: "Diagnostics",
                icon_name: "stethoscope",
                is_active: active_screen == ScreenId::Diagnostics,
            },
        ];

        Self {
            active_screen,
            app_version: app_version.into(),
            items,
        }
    }

    pub fn handle_select(&mut self, screen: ScreenId) -> AppCommand {
        self.active_screen = screen;
        for item in &mut self.items {
            item.is_active = item.screen == screen;
        }
        AppCommand::Navigate(screen)
    }
}

/// Render the persistent left navigation rail integrated with the top titlebar region.
#[cfg(feature = "gpui-ui")]
pub fn render_sidebar<F>(
    active_screen: ScreenId,
    service_connected: bool,
    row_focus_handles: &[FocusHandle; 6],
    on_select: F,
    cx: &App,
) -> impl IntoElement
where
    F: Fn(ScreenId, &mut Window, &mut App) + Clone + 'static,
{
    let theme = Theme::global(cx);
    let c = &theme.colors;
    let items = SidebarView::new(active_screen, env!("CARGO_PKG_VERSION")).items;

    let mut nav_list = div().flex().flex_col().gap_1().px_2().flex_1();

    for (idx, item) in items.into_iter().enumerate() {
        let screen = item.screen;
        let is_active = item.is_active;
        let icon = IconName::from_name(item.icon_name);
        let on_select_cb = on_select.clone();
        let focus_handle = &row_focus_handles[idx];
        let hover_bg = c.bg_elevated;
        let focus_border = c.border_strong;

        let mut row = div()
            .id(("sidebar-nav", idx))
            .track_focus(focus_handle)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(36.0))
            .px_2p5()
            .rounded_md()
            .border_1()
            .border_color(c.transparent)
            .bg(if is_active {
                c.bg_elevated
            } else {
                c.transparent
            })
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .focus_visible(move |style| style.border_color(focus_border))
            .on_click(move |_, window, cx| on_select_cb(screen, window, cx));

        let left = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2p5()
            .child(
                div()
                    .w(px(3.0))
                    .h(px(16.0))
                    .rounded_full()
                    .bg(if is_active {
                        c.accent_primary
                    } else {
                        c.transparent
                    }),
            )
            .child(render_icon(
                icon,
                16.0,
                if is_active {
                    c.accent_gold
                } else {
                    c.text_secondary
                },
            ))
            .child(
                div()
                    .text_size(px(theme.typography.body_px))
                    .font_family(theme.typography.font_ui)
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active {
                        c.text_primary
                    } else {
                        c.text_secondary
                    })
                    .child(item.title),
            );

        let shortcut = div()
            .text_size(px(theme.typography.label_px))
            .font_family(theme.typography.font_mono)
            .text_color(c.text_muted)
            .child(SharedString::from(format!("{}", idx + 1)));

        row = row.child(left).child(shortcut);
        nav_list = nav_list.child(row);
    }

    div()
        .flex()
        .flex_col()
        .w(px(theme.spacing.sidebar_width_px))
        .h_full()
        .flex_shrink_0()
        .bg(c.bg_sidebar)
        .border_r_1()
        .border_color(c.border_subtle)
        .child(
            // Integrated brand header extending cleanly to top window edge
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2p5()
                .h(px(theme.spacing.titlebar_height_px + 20.0))
                .px_4()
                .child(render_brand_emblem(26.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(theme.typography.heading_px))
                                .font_family(theme.typography.font_ui)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_primary)
                                .child("ZenOmen"),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_family(theme.typography.font_mono)
                                .text_color(c.accent_gold)
                                .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                        ),
                ),
        )
        .child(nav_list)
        .child(
            div()
                .p_3()
                .border_t_1()
                .border_color(c.border_subtle)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().size(px(7.0)).rounded_full().bg(if service_connected {
                            c.status_cool
                        } else {
                            c.text_muted
                        }))
                        .child(
                            div()
                                .text_size(px(theme.typography.label_px))
                                .font_family(theme.typography.font_ui)
                                .text_color(c.text_secondary)
                                .child(if service_connected {
                                    "Service Online"
                                } else {
                                    "Service Offline"
                                }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_family(theme.typography.font_mono)
                        .text_color(c.text_muted)
                        .child("Ctrl+1-6"),
                ),
        )
}
