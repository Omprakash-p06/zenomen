//! Application configuration, desktop integration, and updates screen model + GPUI view.

use crate::config::AppConfig;
use crate::core::events::AppCommand;

#[cfg(feature = "gpui-ui")]
use std::sync::atomic::Ordering;

#[cfg(feature = "gpui-ui")]
use crate::ui::components::action_button::{ButtonVariant, render_action_button};
#[cfg(feature = "gpui-ui")]
use crate::ui::components::capability_notice::render_capability_notice;
#[cfg(feature = "gpui-ui")]
use crate::ui::components::section_card::section_card;
#[cfg(feature = "gpui-ui")]
use crate::ui::entities::ShellEntity;
#[cfg(feature = "gpui-ui")]
use crate::ui::theme::Theme;
#[cfg(feature = "gpui-ui")]
use crate::update::UpdateStatus;
#[cfg(feature = "gpui-ui")]
use gpui::{
    App, Context, Entity, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsScreen {
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub autostart: bool,
    pub polling_interval_ms: u64,
    pub history_window: usize,
}

impl SettingsScreen {
    pub fn from_config(config: &AppConfig) -> Self {
        Self {
            start_minimized: config.general.start_minimized,
            close_to_tray: config.general.close_to_tray,
            autostart: config.general.autostart,
            polling_interval_ms: config.telemetry.polling_interval_ms,
            history_window: config.telemetry.history_window,
        }
    }

    pub fn set_start_minimized_command(&self, enabled: bool) -> AppCommand {
        AppCommand::SetStartMinimized(enabled)
    }

    pub fn set_close_to_tray_command(&self, enabled: bool) -> AppCommand {
        AppCommand::SetCloseToTray(enabled)
    }

    pub fn set_autostart_command(&self, enabled: bool) -> AppCommand {
        AppCommand::SetAutostart(enabled)
    }

    pub fn set_polling_interval_command(&self, interval_ms: u64) -> AppCommand {
        AppCommand::SetPollingInterval(interval_ms)
    }

    pub fn set_history_window_command(&self, window: usize) -> AppCommand {
        AppCommand::SetHistoryWindow(window)
    }
}

#[cfg(feature = "gpui-ui")]
fn render_toggle_row<F>(
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    checked: bool,
    on_toggle: F,
    cx: &App,
) -> impl IntoElement
where
    F: Fn(bool, &mut Window, &mut App) + 'static,
{
    let theme = Theme::global(cx);
    let c = theme.colors;

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .flex_1()
                .child(
                    div()
                        .text_size(px(theme.typography.body_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_secondary)
                        .child(subtitle),
                ),
        )
        .child(
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .justify_end()
                .when(!checked, |el| el.justify_start())
                .w(px(44.0))
                .h(px(24.0))
                .p(px(2.0))
                .rounded_full()
                .bg(if checked {
                    c.accent_primary
                } else {
                    c.bg_elevated
                })
                .border_1()
                .border_color(if checked {
                    c.accent_primary_hover
                } else {
                    c.border_subtle
                })
                .cursor_pointer()
                .hover(|s| s.opacity(0.9))
                .on_click(move |_, window, cx| on_toggle(!checked, window, cx))
                .child(div().size(px(18.0)).rounded_full().bg(if checked {
                    c.text_primary
                } else {
                    c.text_secondary
                })),
        )
}

#[cfg(feature = "gpui-ui")]
fn render_segment_chip<F>(
    id: (&'static str, usize),
    label: &'static str,
    selected: bool,
    on_click: F,
    cx: &App,
) -> impl IntoElement
where
    F: Fn(&mut Window, &mut App) + 'static,
{
    let theme = Theme::global(cx);
    let c = theme.colors;
    let hover_bg = c.bg_elevated;

    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .px_3()
        .rounded_md()
        .bg(if selected { c.bg_elevated } else { c.bg_canvas })
        .border_1()
        .border_color(if selected {
            c.accent_primary
        } else {
            c.border_subtle
        })
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(
            div()
                .text_size(px(theme.typography.label_px))
                .font_family(theme.typography.font_mono)
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if selected {
                    c.accent_gold
                } else {
                    c.text_primary
                })
                .child(label),
        )
}

#[cfg(feature = "gpui-ui")]
pub struct SettingsView {
    shell: Entity<ShellEntity>,
}

#[cfg(feature = "gpui-ui")]
impl SettingsView {
    pub fn new(shell: Entity<ShellEntity>, cx: &mut Context<Self>) -> Self {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        Self { shell }
    }
}

#[cfg(feature = "gpui-ui")]
impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let c = theme.colors;
        let sh = self.shell.read(cx).clone();

        let mut root = div().flex().flex_col().w_full().gap_4();

        if let Some(notice) = sh.config_corrupt_notice.clone() {
            root = root.child(render_capability_notice(
                format!("Configuration Recovered: {notice}"),
                cx,
            ));
        }

        // Desktop Integration
        let s_auto = self.shell.clone();
        let s_min = self.shell.clone();
        let s_tray = self.shell.clone();
        let desktop_card = section_card("Desktop Integration", cx)
            .child(render_toggle_row(
                "toggle-autostart",
                "Launch at Login (Autostart)",
                "Start ZenOmen automatically when logging into desktop session",
                sh.config.general.autostart,
                move |enabled, _, cx| {
                    s_auto.update(cx, |s, cx| {
                        s.config.general.autostart = enabled;
                        s.send(AppCommand::SetAutostart(enabled));
                        cx.notify();
                    });
                },
                cx,
            ))
            .child(render_toggle_row(
                "toggle-start-minimized",
                "Start Minimized to System Tray",
                "Hide window into system tray on startup without showing main interface",
                sh.config.general.start_minimized,
                move |enabled, _, cx| {
                    s_min.update(cx, |s, cx| {
                        s.config.general.start_minimized = enabled;
                        s.send(AppCommand::SetStartMinimized(enabled));
                        cx.notify();
                    });
                },
                cx,
            ))
            .child(render_toggle_row(
                "toggle-close-to-tray",
                "Close Window to System Tray",
                "Closing window hides to system tray instead of exiting process",
                sh.config.general.close_to_tray,
                move |enabled, _, cx| {
                    s_tray.update(cx, |s, cx| {
                        s.config.general.close_to_tray = enabled;
                        s.close_to_tray.store(enabled, Ordering::Relaxed);
                        s.send(AppCommand::SetCloseToTray(enabled));
                        cx.notify();
                    });
                },
                cx,
            ));

        // Telemetry & Sampling
        let polling_opts = [
            (500_u64, "500ms (2 Hz)"),
            (1000, "1000ms (Default)"),
            (2000, "2000ms (Power Saver)"),
        ];
        let mut polling_row = div().flex().flex_row().flex_wrap().gap_2();
        for (idx, (ms, label)) in polling_opts.into_iter().enumerate() {
            let s_poll = self.shell.clone();
            polling_row = polling_row.child(render_segment_chip(
                ("poll-rate", idx),
                label,
                sh.config.telemetry.polling_interval_ms == ms,
                move |_, cx| {
                    s_poll.update(cx, |s, cx| {
                        s.config.telemetry.polling_interval_ms = ms;
                        s.send(AppCommand::SetPollingInterval(ms));
                        cx.notify();
                    });
                },
                cx,
            ));
        }

        let window_opts = [
            (30_usize, "30s"),
            (60, "60s (1m)"),
            (120, "120s (Default)"),
            (300, "300s (5m)"),
        ];
        let mut window_row = div().flex().flex_row().flex_wrap().gap_2();
        for (idx, (secs, label)) in window_opts.into_iter().enumerate() {
            let s_win = self.shell.clone();
            window_row = window_row.child(render_segment_chip(
                ("hist-win", idx),
                label,
                sh.config.telemetry.history_window == secs,
                move |_, cx| {
                    s_win.update(cx, |s, cx| {
                        s.config.telemetry.history_window = secs;
                        s.send(AppCommand::SetHistoryWindow(secs));
                        cx.notify();
                    });
                },
                cx,
            ));
        }

        let sampling_card = section_card("Telemetry & Sampling", cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(theme.typography.body_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_primary)
                            .child("Sensor Polling Rate"),
                    )
                    .child(
                        div()
                            .text_size(px(theme.typography.label_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_secondary)
                            .child("Hardware sampling interval (SYS-09 clamped between 500ms and 5000ms)"),
                    )
                    .child(polling_row),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(theme.typography.body_px))
                            .font_family(theme.typography.font_ui)
                            .text_color(c.text_primary)
                            .child("Chart History Window"),
                    )
                    .child(window_row),
            );

        // About & Updates
        let update_available = sh.update_status.is_available();
        let update_busy = matches!(
            sh.update_status,
            UpdateStatus::Checking | UpdateStatus::Installing
        );
        let update_installed = matches!(sh.update_status, UpdateStatus::Installed);
        let s_check = self.shell.clone();
        let s_open = self.shell.clone();
        let s_restart = self.shell.clone();
        #[cfg(all(target_os = "linux", feature = "ui", target_arch = "x86_64"))]
        let s_install = self.shell.clone();

        let about_row = |label: &'static str, val: SharedString, mono: bool| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_4()
                .child(
                    div()
                        .w(px(120.0))
                        .text_size(px(theme.typography.label_px))
                        .font_family(theme.typography.font_ui)
                        .text_color(c.text_secondary)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(theme.typography.body_px))
                        .font_family(if mono {
                            theme.typography.font_mono
                        } else {
                            theme.typography.font_ui
                        })
                        .text_color(c.text_primary)
                        .child(val),
                )
        };

        let mut update_actions = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2p5()
            .pt_1();

        if !update_installed {
            update_actions = update_actions.child(render_action_button(
                "settings-check-updates",
                "Check for updates",
                ButtonVariant::Secondary,
                !update_busy,
                update_busy,
                None,
                move |_, _, cx| {
                    s_check.read(cx).send(AppCommand::CheckForUpdates);
                },
                cx,
            ));
        }
        #[cfg(all(target_os = "linux", feature = "ui", target_arch = "x86_64"))]
        if update_available && sh.can_install_update {
            update_actions = update_actions.child(render_action_button(
                "settings-install-update",
                "Download and install",
                ButtonVariant::Primary,
                !update_busy,
                false,
                None,
                move |_, _, cx| {
                    s_install.read(cx).send(AppCommand::InstallUpdate);
                },
                cx,
            ));
        }
        if update_available {
            update_actions = update_actions.child(render_action_button(
                "settings-open-releases",
                "Open release page",
                ButtonVariant::Link,
                true,
                false,
                None,
                move |_, _, _| {
                    let _ = s_open;
                    if let Err(e) = crate::desktop::releases::open_releases_page() {
                        tracing::warn!(error = %e, "could not open the releases page");
                    }
                },
                cx,
            ));
        }
        if update_installed {
            update_actions = update_actions.child(render_action_button(
                "settings-restart",
                "Restart ZenOmen",
                ButtonVariant::Primary,
                true,
                false,
                None,
                move |_, _, cx| {
                    s_restart
                        .read(cx)
                        .restart_requested
                        .store(true, Ordering::SeqCst);
                    cx.quit();
                },
                cx,
            ));
        }

        update_actions = update_actions.child(
            div()
                .text_size(px(theme.typography.label_px))
                .font_family(theme.typography.font_ui)
                .text_color(if update_available {
                    c.accent_gold
                } else {
                    c.text_secondary
                })
                .child(sh.update_status.message()),
        );

        let about_card = section_card("About", cx)
            .child(about_row("Version", env!("CARGO_PKG_VERSION").into(), true))
            .child(about_row("Provider", sh.provider_mode.into(), false))
            .child(about_row(
                "Theme",
                "Indigo & Gold Dark (GPUI)".into(),
                false,
            ))
            .child(update_actions);

        let persist_notice = render_capability_notice(
            "All settings are automatically persisted to config.toml using atomic writes (SYS-06).",
            cx,
        );

        root.child(desktop_card)
            .child(sampling_card)
            .child(about_card)
            .child(persist_notice)
            .into_any_element()
    }
}
