//! Root GPUI application shell, fine-grained entities, and event bridge.
//!
//! Maintains strict separation between GPUI view-models and the core domain state.
//! Consumes typed [`AppEvent`] messages and dispatches typed [`AppCommand`] requests.

use std::sync::mpsc::SyncSender;

use crate::config::AppConfig;
use crate::core::events::{AppCommand, AppEvent, ScreenId};
use crate::core::state::AppState;
use crate::hardware::registry::SensorRegistry;
use crate::ui::components::SidebarView;
use crate::ui::screens::{
    CoolingScreen, DiagnosticsScreen, LightingScreen, OverviewScreen, PerformanceScreen,
    SettingsScreen,
};
use crate::ui::theme::Theme;

/// Portable view-model shell retained for non-GPUI inspection and tests.
pub struct GpuiApp {
    pub theme: Theme,
    pub state: AppState,
    pub active_screen: ScreenId,
    pub sidebar: SidebarView,
    pub overview: OverviewScreen,
    pub cooling: CoolingScreen,
    pub performance: PerformanceScreen,
    pub lighting: LightingScreen,
    pub settings: SettingsScreen,
    pub diagnostics: DiagnosticsScreen,
    pub command_sender: Option<SyncSender<AppCommand>>,
}

impl GpuiApp {
    pub fn new(command_sender: Option<SyncSender<AppCommand>>) -> Self {
        let state = AppState::default();
        let config = AppConfig::default();
        let active_screen = ScreenId::Overview;

        let sidebar = SidebarView::new(active_screen, env!("CARGO_PKG_VERSION"));
        let overview = OverviewScreen::from_state(&state);
        let cooling = CoolingScreen::from_state(&state);
        let performance = PerformanceScreen::from_state(&state);
        let lighting = LightingScreen::from_state(&state);
        let settings = SettingsScreen::from_config(&config);
        let diagnostics = DiagnosticsScreen::from_state(&state, None);

        Self {
            theme: Theme::default(),
            state,
            active_screen,
            sidebar,
            overview,
            cooling,
            performance,
            lighting,
            settings,
            diagnostics,
            command_sender,
        }
    }

    /// Dispatch a typed AppCommand to the core worker.
    pub fn send_command(&self, cmd: AppCommand) {
        if let Some(ref sender) = self.command_sender {
            let _ = sender.try_send(cmd);
        }
    }

    /// Fold an incoming AppEvent into the active UI state and sub-screens.
    pub fn handle_event(&mut self, event: AppEvent, registry: Option<&SensorRegistry>) {
        self.state.apply(&event);
        match event {
            AppEvent::TelemetryUpdated(_) | AppEvent::TelemetrySamplingFailed(_) => {
                self.overview = OverviewScreen::from_state(&self.state);
                self.cooling = CoolingScreen::from_state(&self.state);
                self.performance = PerformanceScreen::from_state(&self.state);
            }
            AppEvent::CapabilitiesLoaded(_) => {
                self.cooling = CoolingScreen::from_state(&self.state);
                self.lighting = LightingScreen::from_state(&self.state);
            }
            AppEvent::FanModeRequested(_) | AppEvent::FanModeChanged(_) => {
                self.cooling = CoolingScreen::from_state(&self.state);
            }
            AppEvent::PowerProfileChanged(_) | AppEvent::PresetApplied(_) => {
                self.performance = PerformanceScreen::from_state(&self.state);
            }
            AppEvent::RgbPowerChanged(_) | AppEvent::RgbProfileApplied(_) => {
                self.lighting = LightingScreen::from_state(&self.state);
            }
            AppEvent::ServiceStatusChanged(_) | AppEvent::PolkitStatusChanged(_) => {
                self.diagnostics = DiagnosticsScreen::from_state(&self.state, registry);
            }
            AppEvent::ConfigLoaded(config) => {
                self.settings = SettingsScreen::from_config(&config);
            }
            AppEvent::ScreenChanged(screen) => {
                self.active_screen = screen;
                self.sidebar = SidebarView::new(screen, env!("CARGO_PKG_VERSION"));
            }
            _ => {}
        }
    }
}

#[cfg(feature = "gpui-ui")]
mod runtime {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::future::poll_fn;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, SyncSender};
    use std::sync::{Arc, Mutex};
    use std::task::{Poll, Waker};

    use gpui::{
        App, Bounds, Context, Entity, FocusHandle, FontWeight, KeyBinding, QuitMode, SharedString,
        TitlebarOptions, Window, WindowBounds, WindowControlArea, WindowHandle, WindowOptions,
        actions, div, prelude::*, px, size,
    };
    use gpui_platform::application;

    use crate::config::AppConfig;
    use crate::core::benchmark::log_benchmark;
    use crate::core::events::{AppCommand, AppEvent, ScreenId};
    use crate::core::state::AppState;
    use crate::desktop::DesktopAction;
    use crate::hardware::HardwareCapabilities;
    use crate::hardware::registry::SensorRegistry;
    use crate::ui::components::action_button::{ButtonVariant, render_action_button};
    use crate::ui::components::sidebar::render_sidebar;
    use crate::ui::components::status_strip::render_status_strip;
    use crate::ui::entities::{
        HardwareControlEntity, SharedDiagnosticsContext, ShellEntity, TelemetryEntity,
        dispatch_command,
    };
    use crate::ui::screens::{
        CoolingView, DiagnosticsView, LightingView, OverviewView, PerformanceView, SettingsView,
    };
    use crate::ui::theme::{Theme, register_bundled_fonts};

    actions!(
        zenomen_ui,
        [
            Nav1,
            Nav2,
            Nav3,
            Nav4,
            Nav5,
            Nav6,
            RefreshTelemetryAction,
            EscapeAction,
            TabNext,
            TabPrev
        ]
    );

    /// Shed resident pages shortly after entering tray residency.
    ///
    /// Window teardown releases the renderer's committed allocations, but the
    /// process allocator retains freed heap arenas in the working set. A delayed
    /// `EmptyWorkingSet` on a side thread drops those resident pages (they
    /// re-fault on present); committed private memory is unchanged. Tray entry
    /// is rare, so the short-lived thread is immaterial.
    #[cfg(target_os = "windows")]
    fn trim_working_set_soon() {
        let _ = std::thread::Builder::new()
            .name("zenomen-tray-trim".to_string())
            .spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(750));
                // SAFETY: the pseudo-handle targets this process;
                // EmptyWorkingSet only discards its resident working-set pages.
                unsafe {
                    let _ = windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet(
                        windows_sys::Win32::System::Threading::GetCurrentProcess(),
                    );
                }
            });
    }

    /// Zero-dependency async MPSC queue that wakes GPUI's foreground task with zero polling.
    struct AsyncNotifyQueue<T> {
        inner: Mutex<(VecDeque<T>, Option<Waker>, bool)>,
    }

    impl<T> AsyncNotifyQueue<T> {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                inner: Mutex::new((VecDeque::new(), None, false)),
            })
        }

        fn push(&self, item: T) {
            let waker = {
                let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
                guard.0.push_back(item);
                guard.1.take()
            };
            if let Some(w) = waker {
                w.wake();
            }
        }

        fn close(&self) {
            let waker = {
                let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
                guard.2 = true;
                guard.1.take()
            };
            if let Some(w) = waker {
                w.wake();
            }
        }

        async fn recv(&self) -> Option<T> {
            poll_fn(|cx| {
                let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(item) = guard.0.pop_front() {
                    return Poll::Ready(Some(item));
                }
                if guard.2 {
                    return Poll::Ready(None);
                }
                guard.1 = Some(cx.waker().clone());
                Poll::Pending
            })
            .await
        }
    }

    /// Startup configuration handed from `src/main.rs` to the GPUI runtime.
    pub struct GpuiLaunchConfig {
        pub provider_mode: String,
        pub provider_label: String,
        pub config: AppConfig,
        pub corrupt_notice: Option<String>,
        pub capabilities: HardwareCapabilities,
        pub registry: Option<Arc<SensorRegistry>>,
        pub start_minimized: bool,
        pub tray_available: bool,
        pub command_sender: SyncSender<AppCommand>,
        pub event_receiver: mpsc::Receiver<AppEvent>,
        pub action_receiver: mpsc::Receiver<DesktopAction>,
        pub close_to_tray_flag: Arc<AtomicBool>,
        pub restart_requested: Arc<AtomicBool>,
    }

    struct SidebarPanel {
        shell: Entity<ShellEntity>,
        hw: Entity<HardwareControlEntity>,
        row_focus_handles: [FocusHandle; 6],
    }

    impl SidebarPanel {
        fn new(
            shell: Entity<ShellEntity>,
            hw: Entity<HardwareControlEntity>,
            cx: &mut Context<Self>,
        ) -> Self {
            cx.observe(&shell, |_, _, cx| cx.notify()).detach();
            cx.observe(&hw, |_, _, cx| cx.notify()).detach();
            let row_focus_handles = std::array::from_fn(|i| {
                cx.focus_handle().tab_index((i + 1) as isize).tab_stop(true)
            });
            Self {
                shell,
                hw,
                row_focus_handles,
            }
        }

        fn focus_active(&self, window: &mut Window, cx: &mut Context<Self>) {
            let idx = self.shell.read(cx).active_screen.index();
            if let Some(handle) = self.row_focus_handles.get(idx) {
                window.focus(handle, cx);
            }
        }
    }

    impl Render for SidebarPanel {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let active_screen = self.shell.read(cx).active_screen;
            let service_connected = self.hw.read(cx).service_status.is_connected();
            let shell = self.shell.clone();

            render_sidebar(
                active_screen,
                service_connected,
                &self.row_focus_handles,
                move |screen, _, cx| {
                    shell.update(cx, |s, cx| {
                        s.navigate(screen);
                        cx.notify();
                    });
                },
                cx,
            )
        }
    }

    struct StatusStripPanel {
        telemetry: Entity<TelemetryEntity>,
        shell: Entity<ShellEntity>,
    }

    impl StatusStripPanel {
        fn new(
            telemetry: Entity<TelemetryEntity>,
            shell: Entity<ShellEntity>,
            cx: &mut Context<Self>,
        ) -> Self {
            cx.observe(&telemetry, |_, _, cx| cx.notify()).detach();
            Self { telemetry, shell }
        }
    }

    impl Render for StatusStripPanel {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = self.telemetry.read(cx);
            let status_text = t.status_text.clone();
            let degraded = t.is_degraded;
            let shell = self.shell.clone();

            render_status_strip(
                status_text,
                degraded,
                move |_, _, cx| {
                    shell.update(cx, |s, cx| {
                        s.navigate(ScreenId::Diagnostics);
                        cx.notify();
                    });
                },
                cx,
            )
        }
    }

    struct ZenOmenWindow {
        focus_handle: FocusHandle,
        shell: Entity<ShellEntity>,
        hw: Entity<HardwareControlEntity>,
        sidebar: Entity<SidebarPanel>,
        status_strip: Entity<StatusStripPanel>,
        overview: Entity<OverviewView>,
        cooling: Entity<CoolingView>,
        performance: Entity<PerformanceView>,
        lighting: Entity<LightingView>,
        settings: Entity<SettingsView>,
        diagnostics: Entity<DiagnosticsView>,
    }

    impl ZenOmenWindow {
        fn new(
            shell: Entity<ShellEntity>,
            telemetry: Entity<TelemetryEntity>,
            hw: Entity<HardwareControlEntity>,
            diag_ctx: SharedDiagnosticsContext,
            cx: &mut Context<Self>,
        ) -> Self {
            cx.observe(&shell, |_, _, cx| cx.notify()).detach();
            let focus_handle = cx.focus_handle();

            let sidebar = cx.new(|cx| SidebarPanel::new(shell.clone(), hw.clone(), cx));
            let status_strip =
                cx.new(|cx| StatusStripPanel::new(telemetry.clone(), shell.clone(), cx));
            let overview = cx.new(|cx| OverviewView::new(telemetry.clone(), shell.clone(), cx));
            let cooling =
                cx.new(|cx| CoolingView::new(telemetry.clone(), hw.clone(), shell.clone(), cx));
            let performance = cx.new(|cx| PerformanceView::new(hw.clone(), shell.clone(), cx));
            let lighting = cx.new(|cx| LightingView::new(hw.clone(), shell.clone(), cx));
            let settings = cx.new(|cx| SettingsView::new(shell.clone(), cx));
            let diagnostics = cx.new(|cx| {
                DiagnosticsView::new(telemetry.clone(), hw.clone(), shell.clone(), diag_ctx, cx)
            });

            Self {
                focus_handle,
                shell,
                hw,
                sidebar,
                status_strip,
                overview,
                cooling,
                performance,
                lighting,
                settings,
                diagnostics,
            }
        }

        fn navigate_to(&mut self, screen: ScreenId, cx: &mut Context<Self>) {
            self.shell.update(cx, |s, cx| {
                s.navigate(screen);
                cx.notify();
            });
        }

        fn render_titlebar(
            &self,
            active_screen: ScreenId,
            cx: &mut Context<Self>,
        ) -> impl IntoElement {
            let theme = Theme::global(cx);
            let c = theme.colors;
            let shell = self.shell.clone();

            let ctrl_btn =
                |id: &'static str, area: WindowControlArea, glyph: &'static str, danger: bool| {
                    let hover_bg = if danger {
                        c.status_hot.alpha(0.85)
                    } else {
                        c.bg_elevated
                    };
                    div()
                        .id(id)
                        .window_control_area(area)
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(40.0))
                        .h_full()
                        .text_size(px(12.0))
                        .font_family(theme.typography.font_mono)
                        .text_color(c.text_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg).text_color(c.text_primary))
                        .on_click(move |_, window, cx| {
                            #[cfg(not(target_os = "windows"))]
                            match area {
                                WindowControlArea::Min => window.minimize_window(),
                                WindowControlArea::Max => window.zoom_window(),
                                WindowControlArea::Close => {
                                    let _ = cx;
                                    window.remove_window();
                                }
                                WindowControlArea::Drag => {}
                            }
                            #[cfg(target_os = "windows")]
                            {
                                let _ = (window, cx);
                            }
                        })
                        .child(glyph)
                };

            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .w_full()
                .h(px(theme.spacing.header_height_px))
                .pl_6()
                .bg(c.bg_canvas)
                .border_b_1()
                .border_color(c.border_subtle)
                .child(
                    div()
                        .id("titlebar-drag-area")
                        .window_control_area(WindowControlArea::Drag)
                        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                            #[cfg(not(target_os = "windows"))]
                            window.start_window_move();
                            #[cfg(target_os = "windows")]
                            let _ = window;
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_1()
                        .h_full()
                        .child(
                            div()
                                .text_size(px(theme.typography.title_px))
                                .font_family(theme.typography.font_ui)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_primary)
                                .child(active_screen.title()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .h_full()
                        .gap_3()
                        .when(active_screen == ScreenId::Overview, |el| {
                            el.child(render_action_button(
                                "header-refresh-telemetry",
                                "Refresh Telemetry",
                                ButtonVariant::Secondary,
                                true,
                                false,
                                None,
                                move |_, _, cx| {
                                    shell.read(cx).send(AppCommand::RefreshTelemetry);
                                },
                                cx,
                            ))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .h_full()
                                .child(ctrl_btn("win-min", WindowControlArea::Min, "─", false))
                                .child(ctrl_btn("win-max", WindowControlArea::Max, "□", false))
                                .child(ctrl_btn("win-close", WindowControlArea::Close, "✕", true)),
                        ),
                )
        }
    }

    impl Render for ZenOmenWindow {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (bg_canvas, text_primary, font_ui, max_content_width_px) = {
                let theme = Theme::global(cx);
                (
                    theme.colors.bg_canvas,
                    theme.colors.text_primary,
                    theme.typography.font_ui,
                    theme.spacing.max_content_width_px,
                )
            };
            let active_screen = self.shell.read(cx).active_screen;

            let screen_view = match active_screen {
                ScreenId::Overview => self.overview.clone().into_any_element(),
                ScreenId::Cooling => self.cooling.clone().into_any_element(),
                ScreenId::Performance => self.performance.clone().into_any_element(),
                ScreenId::Lighting => self.lighting.clone().into_any_element(),
                ScreenId::Settings => self.settings.clone().into_any_element(),
                ScreenId::Diagnostics => self.diagnostics.clone().into_any_element(),
            };

            div()
                .id("zenomen-shell")
                .track_focus(&self.focus_handle)
                .on_action(cx.listener(|this, _: &Nav1, _, cx| {
                    this.navigate_to(ScreenId::Overview, cx);
                }))
                .on_action(cx.listener(|this, _: &Nav2, _, cx| {
                    this.navigate_to(ScreenId::Cooling, cx);
                }))
                .on_action(cx.listener(|this, _: &Nav3, _, cx| {
                    this.navigate_to(ScreenId::Performance, cx);
                }))
                .on_action(cx.listener(|this, _: &Nav4, _, cx| {
                    this.navigate_to(ScreenId::Lighting, cx);
                }))
                .on_action(cx.listener(|this, _: &Nav5, _, cx| {
                    this.navigate_to(ScreenId::Settings, cx);
                }))
                .on_action(cx.listener(|this, _: &Nav6, _, cx| {
                    this.navigate_to(ScreenId::Diagnostics, cx);
                }))
                .on_action(cx.listener(|this, _: &RefreshTelemetryAction, _, cx| {
                    this.shell.read(cx).send(AppCommand::RefreshTelemetry);
                }))
                .on_action(cx.listener(|_this, _: &TabNext, window, cx| {
                    window.focus_next(cx);
                }))
                .on_action(cx.listener(|_this, _: &TabPrev, window, cx| {
                    window.focus_prev(cx);
                }))
                .on_action(cx.listener(|this, _: &EscapeAction, window, cx| {
                    if this.hw.read(cx).last_control_error.is_some() {
                        this.shell.read(cx).send(AppCommand::DismissControlError);
                    } else {
                        this.sidebar
                            .update(cx, |sidebar, cx| sidebar.focus_active(window, cx));
                    }
                }))
                .flex()
                .flex_row()
                .size_full()
                .bg(bg_canvas)
                .text_color(text_primary)
                .font_family(font_ui)
                .child(self.sidebar.clone())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.render_titlebar(active_screen, cx))
                        .child(self.status_strip.clone())
                        .child(
                            div()
                                .id("content-scroll")
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .overflow_y_scroll()
                                .p_6()
                                .child(
                                    div()
                                        .w_full()
                                        .max_w(px(max_content_width_px))
                                        .mx_auto()
                                        .child(screen_view),
                                ),
                        ),
                )
        }
    }

    #[derive(Clone)]
    struct WindowContextHandles {
        shell: Entity<ShellEntity>,
        telemetry: Entity<TelemetryEntity>,
        hw: Entity<HardwareControlEntity>,
        diag_ctx: SharedDiagnosticsContext,
        tray_available: bool,
        close_to_tray_flag: Arc<AtomicBool>,
        window_slot: Rc<RefCell<Option<WindowHandle<ZenOmenWindow>>>>,
        window_bounds_slot: Rc<RefCell<Option<WindowBounds>>>,
    }

    fn open_main_window(handles: WindowContextHandles, cx: &mut App) {
        let WindowContextHandles {
            shell,
            telemetry,
            hw,
            diag_ctx,
            tray_available,
            close_to_tray_flag,
            window_slot,
            window_bounds_slot,
        } = handles;
        let theme = Theme::global(cx);
        let default_bounds = Bounds::centered(
            None,
            size(
                px(theme.spacing.default_width_px),
                px(theme.spacing.default_height_px),
            ),
            cx,
        );
        // Restore the bounds captured when the previous window closed to the tray
        // so recreation does not reset position/size. Fullscreen reopens windowed
        // rather than grabbing the display uninvited from a tray launch.
        let bounds = match window_bounds_slot.borrow_mut().take() {
            Some(WindowBounds::Windowed(bounds)) => WindowBounds::Windowed(bounds),
            Some(WindowBounds::Maximized(bounds)) => WindowBounds::Maximized(bounds),
            Some(WindowBounds::Fullscreen(bounds)) => WindowBounds::Windowed(bounds),
            None => WindowBounds::Windowed(default_bounds),
        };
        let min_size = size(
            px(theme.spacing.min_width_px),
            px(theme.spacing.min_height_px),
        );

        let shell_close = shell.clone();
        let slot_open = window_slot.clone();
        let slot_close = window_slot;
        let bounds_close = window_bounds_slot.clone();

        cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                window_min_size: Some(min_size),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("ZenOmen")),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                focus: true,
                show: true,
                ..Default::default()
            },
            move |window, cx| {
                if let Some(handle) = window.window_handle().downcast::<ZenOmenWindow>() {
                    *slot_open.borrow_mut() = Some(handle);
                }

                let close_cmd = shell_close.read(cx).command_sender.clone();
                let close_flag = close_to_tray_flag.clone();
                let slot_inner = slot_close.clone();

                window.on_window_should_close(cx, move |window, cx| {
                    if tray_available && close_flag.load(Ordering::Relaxed) {
                        // Tear the GPUI window down instead of hiding it: the
                        // renderer, GPU surfaces and glyph atlas are released, so a
                        // tray-resident ZenOmen keeps only its worker/bridge memory.
                        // QuitMode::Explicit (set at launch) keeps the app alive with
                        // zero windows; tray Open and second launches recreate the
                        // window via open_main_window, restoring these bounds.
                        tracing::info!(
                            "window close requested; closing to tray (window torn down)"
                        );
                        *bounds_close.borrow_mut() = Some(window.window_bounds());
                        dispatch_command(close_cmd.as_ref(), AppCommand::SetUiVisible(false));
                        log_benchmark("tray-minimized");
                        #[cfg(target_os = "windows")]
                        trim_working_set_soon();

                        *slot_inner.borrow_mut() = None;
                        let _ = cx;
                        true
                    } else {
                        tracing::info!("window close requested; quitting application");
                        dispatch_command(close_cmd.as_ref(), AppCommand::Shutdown);
                        *slot_inner.borrow_mut() = None;
                        cx.quit();
                        true
                    }
                });

                cx.new(|cx| ZenOmenWindow::new(shell_close, telemetry, hw, diag_ctx, cx))
            },
        )
        .detach_and_log_err(cx);
    }

    fn apply_event_to_entities(
        event: AppEvent,
        shell: &Entity<ShellEntity>,
        telemetry: &Entity<TelemetryEntity>,
        hw: &Entity<HardwareControlEntity>,
        diag_ctx: &SharedDiagnosticsContext,
        cx: &mut gpui::AsyncApp,
    ) {
        let canonical = {
            let mut guard = diag_ctx.lock().unwrap_or_else(|p| p.into_inner());
            guard.0.apply(&event);
            guard.0.clone()
        };

        match event {
            AppEvent::TelemetryUpdated(_)
            | AppEvent::TelemetrySamplingFailed(_)
            | AppEvent::HistoryWindowChanged(_)
            | AppEvent::MemoryTelemetryUpdated(_) => {
                telemetry.update(cx, |t, cx| {
                    t.sync_from_state(&canonical);
                    cx.notify();
                });
            }
            AppEvent::CapabilitiesLoaded(_) => {
                telemetry.update(cx, |t, cx| {
                    t.sync_from_state(&canonical);
                    cx.notify();
                });
                hw.update(cx, |h, cx| {
                    h.sync_from_state(&canonical);
                    cx.notify();
                });
            }
            AppEvent::FanModeRequested(_)
            | AppEvent::FanModeChanged(_)
            | AppEvent::PowerProfileChanged(_)
            | AppEvent::PresetApplied(_)
            | AppEvent::RgbProfileApplied(_)
            | AppEvent::RgbPowerChanged(_)
            | AppEvent::ServiceStatusChanged(_)
            | AppEvent::PolkitStatusChanged(_)
            | AppEvent::ControlErrorDismissed
            | AppEvent::DisplayRefreshRateChanged(_) => {
                hw.update(cx, |h, cx| {
                    h.sync_from_state(&canonical);
                    cx.notify();
                });
            }
            AppEvent::ScreenChanged(screen) => {
                shell.update(cx, |s, cx| {
                    s.active_screen = screen;
                    cx.notify();
                });
            }
            AppEvent::ConfigLoaded(cfg) => {
                shell.update(cx, |s, cx| {
                    s.close_to_tray
                        .store(cfg.general.close_to_tray, Ordering::Relaxed);
                    s.config = cfg;
                    cx.notify();
                });
                telemetry.update(cx, |t, cx| {
                    t.sync_from_state(&canonical);
                    cx.notify();
                });
            }
            AppEvent::ConfigCorrupted(notice) => {
                shell.update(cx, |s, cx| {
                    s.config_corrupt_notice = Some(notice);
                    cx.notify();
                });
            }
            AppEvent::UpdateStatusChanged(status) => {
                shell.update(cx, |s, cx| {
                    s.update_status = status;
                    cx.notify();
                });
            }
        }
    }

    /// Background bridge threads returned by [`run_gpui_app`] for ordered teardown.
    pub struct GpuiBridgeThreads {
        pub event_pump: std::thread::JoinHandle<()>,
        pub desktop_actions: std::thread::JoinHandle<()>,
    }

    /// Launch and run the GPUI application event loop until quit.
    pub fn run_gpui_app(launch: GpuiLaunchConfig) -> std::io::Result<GpuiBridgeThreads> {
        let GpuiLaunchConfig {
            provider_mode,
            provider_label,
            config,
            corrupt_notice,
            capabilities,
            registry,
            start_minimized,
            tray_available,
            command_sender,
            event_receiver,
            action_receiver,
            close_to_tray_flag,
            restart_requested,
        } = launch;

        let mut initial_state = AppState {
            provider_label: provider_label.clone(),
            ..Default::default()
        };
        initial_state.apply(&AppEvent::CapabilitiesLoaded(capabilities));
        if let Some(ref notice) = corrupt_notice {
            initial_state.apply(&AppEvent::ConfigCorrupted(notice.clone()));
        }
        initial_state.apply(&AppEvent::ConfigLoaded(config.clone()));
        let diag_ctx: SharedDiagnosticsContext =
            Arc::new(Mutex::new((initial_state.clone(), registry)));

        let event_queue = AsyncNotifyQueue::new();
        let event_queue_tx = event_queue.clone();
        let event_pump_thread = std::thread::Builder::new()
            .name("zenomen-event-pump".to_string())
            .spawn(move || {
                for event in event_receiver {
                    event_queue_tx.push(event);
                }
                event_queue_tx.close();
            })?;

        let action_queue = AsyncNotifyQueue::new();
        let action_queue_tx = action_queue.clone();
        // Windows second launches signal this queue via the hidden present
        // window (installed on the GPUI thread below) when the main window has
        // been torn down for tray residency and cannot be found by title.
        #[cfg(target_os = "windows")]
        let present_queue = action_queue_tx.clone();
        let desktop_action_thread = std::thread::Builder::new()
            .name("zenomen-desktop-actions".to_string())
            .spawn(move || {
                for action in action_receiver {
                    let is_quit = matches!(action, DesktopAction::Quit);
                    action_queue_tx.push(action);
                    if is_quit {
                        break;
                    }
                }
                action_queue_tx.close();
            })?;

        let is_windows = cfg!(target_os = "windows") || provider_mode == "windows";

        application()
            .with_quit_mode(QuitMode::Explicit)
            .run(move |cx: &mut App| {
                register_bundled_fonts(cx);
                cx.set_global(Theme::default());

                // Created here, on the thread that will pump Win32 messages, so a
                // second launch can ask us to recreate the torn-down tray window.
                #[cfg(target_os = "windows")]
                crate::desktop::windows::install_present_window(move || {
                    present_queue.push(DesktopAction::PresentWindow);
                });

                cx.bind_keys([
                    KeyBinding::new("ctrl-1", Nav1, None),
                    KeyBinding::new("ctrl-2", Nav2, None),
                    KeyBinding::new("ctrl-3", Nav3, None),
                    KeyBinding::new("ctrl-4", Nav4, None),
                    KeyBinding::new("ctrl-5", Nav5, None),
                    KeyBinding::new("ctrl-6", Nav6, None),
                    KeyBinding::new("1", Nav1, None),
                    KeyBinding::new("2", Nav2, None),
                    KeyBinding::new("3", Nav3, None),
                    KeyBinding::new("4", Nav4, None),
                    KeyBinding::new("5", Nav5, None),
                    KeyBinding::new("6", Nav6, None),
                    KeyBinding::new("ctrl-r", RefreshTelemetryAction, None),
                    KeyBinding::new("escape", EscapeAction, None),
                    KeyBinding::new("tab", TabNext, None),
                    KeyBinding::new("shift-tab", TabPrev, None),
                ]);

                let shell = cx.new(|_| {
                    ShellEntity::new(
                        provider_mode,
                        provider_label,
                        config,
                        corrupt_notice,
                        close_to_tray_flag.clone(),
                        restart_requested,
                        Some(command_sender.clone()),
                    )
                });
                let telemetry = cx.new(|_| TelemetryEntity::from_state(&initial_state));
                let hw = cx.new(|_| HardwareControlEntity::from_state(&initial_state, is_windows));

                let window_slot: Rc<RefCell<Option<WindowHandle<ZenOmenWindow>>>> =
                    Rc::new(RefCell::new(None));
                let window_bounds_slot: Rc<RefCell<Option<WindowBounds>>> =
                    Rc::new(RefCell::new(None));

                let window_handles = WindowContextHandles {
                    shell: shell.clone(),
                    telemetry: telemetry.clone(),
                    hw: hw.clone(),
                    diag_ctx: diag_ctx.clone(),
                    tray_available,
                    close_to_tray_flag: close_to_tray_flag.clone(),
                    window_slot: window_slot.clone(),
                    window_bounds_slot,
                };

                if start_minimized && tray_available {
                    tracing::info!("starting minimized in system tray");
                    dispatch_command(Some(&command_sender), AppCommand::SetUiVisible(false));
                    log_benchmark("tray-minimized");
                    #[cfg(target_os = "windows")]
                    trim_working_set_soon();
                } else {
                    open_main_window(window_handles.clone(), cx);
                    cx.activate(true);
                }

                // Foreground async task pumping worker AppEvents into fine-grained GPUI entities
                let shell_ev = shell.clone();
                let tel_ev = telemetry.clone();
                let hw_ev = hw.clone();
                let diag_ev = diag_ctx.clone();
                cx.spawn(async move |cx| {
                    while let Some(event) = event_queue.recv().await {
                        apply_event_to_entities(event, &shell_ev, &tel_ev, &hw_ev, &diag_ev, cx);
                    }
                })
                .detach();

                // Foreground async task handling Tray / D-Bus single-instance actions
                let cmd_act = command_sender;
                let slot_act = window_slot;
                cx.spawn(async move |cx| {
                    while let Some(action) = action_queue.recv().await {
                        match action {
                            DesktopAction::PresentWindow => {
                                dispatch_command(Some(&cmd_act), AppCommand::SetUiVisible(true));
                                log_benchmark("dashboard-restored");

                                let existing = *slot_act.borrow();
                                if let Some(win) = existing {
                                    let _ = win.update(cx, |_, window, cx| {
                                        #[cfg(target_os = "windows")]
                                        {
                                            let _ =
                                                crate::desktop::windows::present_existing_window();
                                        }
                                        window.activate_window();
                                        cx.activate(true);
                                    });
                                } else {
                                    let handles = window_handles.clone();
                                    cx.update(|cx| {
                                        open_main_window(handles, cx);
                                        cx.activate(true);
                                    });
                                }
                            }
                            DesktopAction::SetFanModeAuto => {
                                dispatch_command(
                                    Some(&cmd_act),
                                    AppCommand::SetFanMode("auto".to_string()),
                                );
                            }
                            DesktopAction::SetFanModeMax => {
                                dispatch_command(
                                    Some(&cmd_act),
                                    AppCommand::SetFanMode("max".to_string()),
                                );
                            }
                            DesktopAction::Quit => {
                                dispatch_command(Some(&cmd_act), AppCommand::Shutdown);
                                cx.update(|cx| cx.quit());
                                break;
                            }
                        }
                    }
                })
                .detach();
            });

        Ok(GpuiBridgeThreads {
            event_pump: event_pump_thread,
            desktop_actions: desktop_action_thread,
        })
    }
}

#[cfg(feature = "gpui-ui")]
pub use runtime::{GpuiBridgeThreads, GpuiLaunchConfig, run_gpui_app};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{HardwareCapabilities, TelemetrySnapshot};
    use crate::ui::entities::{HardwareControlEntity, TelemetryEntity};
    use crate::ui::theme::{Palette, ThemeColors};

    #[test]
    fn palette_tokens_avoid_pure_black_and_preserve_indigo_gold() {
        assert_ne!(
            Palette::BG_CANVAS,
            crate::ui::theme::RgbaColor::rgb(0, 0, 0)
        );
        assert_eq!(Palette::ACCENT_PRIMARY.to_hex(), "#6366f1ff");
        assert_eq!(Palette::ACCENT_GOLD.to_hex(), "#d4a853ff");
        let colors = ThemeColors::dark();
        assert_eq!(colors.thermal_color(55.0), colors.status_cool);
        assert_eq!(colors.thermal_color(72.0), colors.status_warm);
        assert_eq!(colors.thermal_color(85.0), colors.status_hot);
    }

    #[test]
    fn gpui_app_and_entities_sync_from_canonical_state() {
        let mut app = GpuiApp::new(None);
        app.handle_event(
            AppEvent::CapabilitiesLoaded(HardwareCapabilities::all_supported()),
            None,
        );
        app.handle_event(
            AppEvent::TelemetryUpdated(TelemetrySnapshot {
                cpu_name: "Ryzen 7 5800H".into(),
                cpu_utilization: 42.0,
                cpu_temperature_c: Some(64.0),
                cpu_frequency_mhz: 3600,
                gpu_name: Some("RTX 3060".into()),
                gpu_utilization: Some(50.0),
                gpu_temperature_c: Some(61.0),
                ram_total_mb: 16384,
                ram_used_mb: 8192,
                fan_rpms: vec![2400, 2350],
                fan_mode: "auto".into(),
                power_profile: "balanced".into(),
                power_profiles: vec!["quiet".into(), "balanced".into()],
                rgb_profile: None,
                battery: None,
                network_download_bps: Some(5_000_000),
                network_upload_bps: Some(700_000),
            }),
            None,
        );
        app.handle_event(AppEvent::ScreenChanged(ScreenId::Cooling), None);

        assert_eq!(app.active_screen, ScreenId::Cooling);
        assert_eq!(app.overview.cpu_util_card.formatted_value, "42.0");
        assert_eq!(app.cooling.fan_readouts.len(), 2);

        let tel = TelemetryEntity::from_state(&app.state);
        assert!(!tel.is_degraded);
        assert!(tel.status_text.contains("10 of 11") || tel.status_text.contains("11 of 11"));

        let hw = HardwareControlEntity::from_state(&app.state, false);
        assert_eq!(hw.fan_mode, "auto");
        assert_eq!(hw.active_power_profile, "balanced");
    }
}
