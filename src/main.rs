#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

//! ZenOmen — lightweight hardware control center for HP OMEN and Victus laptops.
//!
//! Main entry point: manages single-instance enforcement, system tray integration,
//! close-to-tray lifecycle, monitoring worker orchestration, and the GPUI presentation shell.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;

use zenomen::core::{log_benchmark, spawn_monitoring_worker};
use zenomen::desktop::DesktopAction;
#[cfg(target_os = "linux")]
use zenomen::desktop::{SingleInstanceResult, ensure_single_instance, register_tray};
use zenomen::hardware::{HardwareProvider, MockHardware};

struct LaunchContext {
    provider: Arc<dyn HardwareProvider>,
    provider_mode: &'static str,
    provider_label: &'static str,
    registry_opt: Option<Arc<zenomen::hardware::SensorRegistry>>,
    config: zenomen::config::AppConfig,
    corrupt_notice: Option<String>,
    start_minimized: bool,
    tray_available: bool,
    action_receiver: mpsc::Receiver<DesktopAction>,
    #[cfg(target_os = "linux")]
    session_conn: Option<zbus::blocking::Connection>,
    #[cfg(target_os = "windows")]
    instance_guard: Option<zenomen::desktop::MutexHandle>,
    #[cfg(target_os = "windows")]
    tray_handle: Option<zenomen::desktop::TrayHandle>,
}

fn launch_gpui(ctx: LaunchContext) -> Result<(), Box<dyn std::error::Error>> {
    let LaunchContext {
        provider,
        provider_mode,
        provider_label,
        registry_opt,
        config,
        corrupt_notice,
        start_minimized,
        tray_available,
        action_receiver,
        #[cfg(target_os = "linux")]
        session_conn,
        #[cfg(target_os = "windows")]
        instance_guard,
        #[cfg(target_os = "windows")]
        tray_handle,
    } = ctx;
    let (command_sender, command_receiver) = mpsc::sync_channel(8);
    let (event_sender, event_receiver) = mpsc::channel();

    let capabilities = provider.capabilities();
    let check_for_updates = config.updates.check_for_updates;
    let close_to_tray_flag = Arc::new(AtomicBool::new(config.general.close_to_tray));
    let restart_requested = Arc::new(AtomicBool::new(false));
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let restart_exec_path = zenomen::update::restart_path();

    let worker = spawn_monitoring_worker(provider, event_sender, command_receiver);
    if check_for_updates {
        let _ = command_sender.try_send(zenomen::core::AppCommand::CheckForUpdates);
    }

    log_benchmark("warm-dashboard");

    let bridge_threads = zenomen::ui::run_gpui_app(zenomen::ui::GpuiLaunchConfig {
        provider_mode: provider_mode.to_string(),
        provider_label: provider_label.to_string(),
        config,
        corrupt_notice,
        capabilities,
        registry: registry_opt,
        start_minimized,
        tray_available,
        command_sender: command_sender.clone(),
        event_receiver,
        action_receiver,
        close_to_tray_flag,
        restart_requested: restart_requested.clone(),
    })?;

    if let Err(err) = command_sender.send(zenomen::core::AppCommand::Shutdown) {
        tracing::debug!(%err, "monitoring worker already stopped");
    }
    drop(command_sender);
    let _ = worker.join();
    let _ = bridge_threads.event_pump.join();

    #[cfg(target_os = "linux")]
    drop(session_conn);
    #[cfg(target_os = "windows")]
    {
        drop(tray_handle);
        drop(instance_guard);
    }
    let _ = bridge_threads.desktop_actions.join();

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if restart_requested.load(std::sync::atomic::Ordering::SeqCst)
        && let Some(path) = restart_exec_path
    {
        use std::os::unix::process::CommandExt;
        let mut command = std::process::Command::new(path);
        if let Some(appdir) = std::env::var_os("APPDIR") {
            for key in ["PATH", "LD_LIBRARY_PATH", "XDG_DATA_DIRS"] {
                if let Some(value) = std::env::var_os(key) {
                    let paths =
                        std::env::split_paths(&value).filter(|path| !path.starts_with(&appdir));
                    command.env(key, std::env::join_paths(paths)?);
                }
            }
            for key in ["APPDIR", "APPIMAGE", "OWD", "ARGV0"] {
                command.env_remove(key);
            }
        }
        return Err(command.exec().into());
    }

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _logging_guard = zenomen::logging::init();

    #[cfg(target_os = "linux")]
    if std::env::var("LC_CTYPE").is_err()
        && std::env::var("LC_ALL").is_err()
        && let Ok(lang) = std::env::var("LANG")
        && !lang.to_lowercase().contains("utf-8")
        && !lang.to_lowercase().contains("utf8")
    {
        // SAFETY: setting LC_CTYPE before starting any worker threads or window creation
        unsafe {
            std::env::set_var("LC_CTYPE", "C.UTF-8");
        }
    }

    #[cfg(not(target_os = "windows"))]
    if std::env::args().any(|a| a == "--install-system-integration") {
        match zenomen::desktop::install_system_integration() {
            Ok(()) => {
                println!("ZenOmen system integration installed successfully.");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("Error installing system integration: {e}");
                std::process::exit(1);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    if std::env::args().any(|a| a == "--uninstall-system-integration") {
        match zenomen::desktop::uninstall_system_integration() {
            Ok(()) => {
                println!("ZenOmen system integration uninstalled successfully.");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("Error uninstalling system integration: {e}");
                std::process::exit(1);
            }
        }
    }

    #[cfg(target_os = "windows")]
    if std::env::args().any(|a| a == "--install-system-integration" || a == "--install-service") {
        if let Err(e) = zenomen::desktop::windows::install_hardware_service() {
            tracing::error!(error = %e, "ZenOmen hardware service installation/start failed");
            return Err(e.into());
        }
        tracing::info!("ZenOmen hardware service installed and started successfully");
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    if std::env::args().any(|a| a == "--uninstall-system-integration" || a == "--uninstall-service")
    {
        if let Err(e) = zenomen::desktop::windows::uninstall_hardware_service() {
            tracing::error!(error = %e, "ZenOmen hardware service uninstallation failed");
            return Err(e.into());
        }
        tracing::info!("ZenOmen hardware service uninstalled successfully");
        return Ok(());
    }

    let config_path = zenomen::config::default_config_path()
        .unwrap_or_else(|| std::path::PathBuf::from("config.toml"));
    let (config, corrupt_notice) = zenomen::config::load_or_default(&config_path);

    let start_minimized = std::env::args().any(|arg| arg == "--minimized" || arg == "-m")
        || config.general.start_minimized;

    let (action_sender, action_receiver) = mpsc::sync_channel::<DesktopAction>(16);

    #[cfg(target_os = "linux")]
    let (session_conn, tray_available) = match ensure_single_instance(action_sender.clone()) {
        SingleInstanceResult::Primary(conn) => {
            let available = register_tray(&conn, action_sender.clone()).unwrap_or_else(|err| {
                tracing::warn!(%err, "system tray unavailable");
                false
            });
            (Some(conn), available)
        }
        SingleInstanceResult::AlreadyRunning => {
            return Ok(());
        }
        SingleInstanceResult::Disabled(e) => {
            tracing::warn!(error = %e, "running in standalone mode without session D-Bus");
            (None, false)
        }
    };

    #[cfg(target_os = "windows")]
    let (instance_guard, tray_handle) = {
        match zenomen::desktop::windows::acquire_single_instance() {
            Ok(zenomen::desktop::windows::SingleInstanceResult::Primary(handle)) => {
                let tray =
                    zenomen::desktop::windows::register_tray_icon(action_sender.clone()).ok();
                (Some(handle), tray)
            }
            Ok(zenomen::desktop::windows::SingleInstanceResult::AlreadyRunning) => {
                return Ok(());
            }
            Ok(zenomen::desktop::windows::SingleInstanceResult::Disabled(e)) => {
                tracing::warn!(error = %e, "running without single-instance mutex");
                let tray =
                    zenomen::desktop::windows::register_tray_icon(action_sender.clone()).ok();
                (None, tray)
            }
            Err(e) => {
                tracing::warn!(error = %e, "failed to check single-instance status");
                let tray =
                    zenomen::desktop::windows::register_tray_icon(action_sender.clone()).ok();
                (None, tray)
            }
        }
    };
    #[cfg(target_os = "windows")]
    let tray_available = tray_handle.is_some();
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let tray_available = false;
    drop(action_sender);

    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting ZenOmen");
    log_benchmark("cold-start");

    if let (Some(source_dir), Some(target_dir)) = (
        zenomen::rgb::default_openomen_rgb_dir(),
        zenomen::rgb::default_zenomen_rgb_dir(),
    ) {
        let report = zenomen::rgb::migrate_openomen_profiles(&source_dir, &target_dir);
        if report.total_scanned > 0 {
            tracing::info!(
                scanned = report.total_scanned,
                imported = report.imported.len(),
                preserved = report.preserved.len(),
                skipped = report.skipped.len(),
                "OpenOMEN RGB profiles migration report"
            );
        }
    }

    let mock_scenario = std::env::var("ZENOMEN_MOCK_SCENARIO").ok().and_then(|val| {
        let trimmed = val.trim();
        if trimmed.is_empty() {
            None
        } else if let Some(scenario) = zenomen::hardware::MockScenario::from_name(trimmed) {
            Some(scenario)
        } else {
            tracing::warn!(
                value = %trimmed,
                "unrecognized ZENOMEN_MOCK_SCENARIO value; ignoring"
            );
            None
        }
    });

    let (provider, scenario_name, registry_opt): (
        Arc<dyn HardwareProvider>,
        Option<&'static str>,
        Option<Arc<zenomen::hardware::SensorRegistry>>,
    ) = if let Some(scenario) = mock_scenario {
        let mock = Arc::new(MockHardware::new(scenario));
        let scenario_str = mock.scenario().name();
        (mock, Some(scenario_str), None)
    } else {
        #[cfg(target_os = "linux")]
        {
            let linux = Arc::new(zenomen::hardware::LinuxHardwareProvider::new());
            let reg = Arc::clone(linux.registry());
            (linux, None, Some(reg))
        }
        #[cfg(target_os = "windows")]
        {
            let windows = Arc::new(zenomen::hardware::WindowsHardwareProvider::new());
            (windows, None, None)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            (
                Arc::new(zenomen::hardware::UnavailableHardwareProvider::new())
                    as Arc<dyn HardwareProvider>,
                None,
                None,
            )
        }
    };

    let (provider_mode, provider_label) = if let Some(scenario) = scenario_name {
        tracing::info!(scenario, "mock hardware provider initialized");
        ("mock", "Mock provider")
    } else {
        #[cfg(target_os = "linux")]
        {
            tracing::info!("linux hardware provider initialized");
            ("linux", "Linux provider")
        }
        #[cfg(target_os = "windows")]
        {
            tracing::info!("windows hardware provider initialized");
            ("windows", "Windows provider")
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            tracing::warn!("no hardware provider is implemented for this platform");
            ("unavailable", "No hardware provider")
        }
    };

    launch_gpui(LaunchContext {
        provider,
        provider_mode,
        provider_label,
        registry_opt,
        config,
        corrupt_notice,
        start_minimized,
        tray_available,
        action_receiver,
        #[cfg(target_os = "linux")]
        session_conn,
        #[cfg(target_os = "windows")]
        instance_guard,
        #[cfg(target_os = "windows")]
        tray_handle,
    })?;

    tracing::info!("ZenOmen shut down cleanly");
    Ok(())
}
