//! Windows Service Control Manager (SCM) integration and lifecycle (WIN-03).

use std::path::{Path, PathBuf};

use crate::service::types::HardwareControlError;

pub const SERVICE_NAME: &str = "ZenOmenHardwareService";
pub const SERVICE_DISPLAY_NAME: &str = "ZenOmen Hardware Control Service";

/// Resolve the privileged hardware daemon executable path from the current executable.
///
/// When invoked from `zenomen-hw.exe`, returns it directly. When invoked from
/// the GUI binary (`zenomen.exe --install-service`), resolves the sibling
/// `zenomen-hw.exe` in the same directory and verifies it exists.
pub fn resolve_service_exe_path(current_exe: &Path) -> Result<PathBuf, HardwareControlError> {
    let file_name = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if file_name == "zenomen-hw.exe" || file_name == "zenomen-hw" {
        return Ok(current_exe.to_path_buf());
    }

    let hw_name = if cfg!(windows) || file_name.ends_with(".exe") {
        "zenomen-hw.exe"
    } else {
        "zenomen-hw"
    };
    let sibling = current_exe.with_file_name(hw_name);
    if sibling.is_file() {
        Ok(sibling)
    } else {
        Err(HardwareControlError::InterfaceMissing(format!(
            "Hardware service binary not found at {}",
            sibling.display()
        )))
    }
}

/// Format an SCM binary path with quotes so spaces (e.g. `Program Files`) are
/// never ambiguous (`CWE-428`).
pub fn format_service_bin_path(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed.to_string()
    } else {
        format!("\"{trimmed}\"")
    }
}

#[cfg(windows)]
struct ScHandleGuard(windows_sys::Win32::System::Services::SC_HANDLE);

#[cfg(windows)]
impl Drop for ScHandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is an owned non-null `SC_HANDLE` not yet closed.
            unsafe {
                windows_sys::Win32::System::Services::CloseServiceHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
// SAFETY: Caller guarantees `service` is a valid open `SC_HANDLE` with `SERVICE_QUERY_STATUS`.
unsafe fn wait_for_service_state(
    service: windows_sys::Win32::System::Services::SC_HANDLE,
    desired_state: u32,
    timeout: std::time::Duration,
) -> Result<windows_sys::Win32::System::Services::SERVICE_STATUS, HardwareControlError> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{QueryServiceStatus, SERVICE_STATUS};

    let deadline = std::time::Instant::now() + timeout;
    loop {
        // SAFETY: `SERVICE_STATUS` is a C struct with no non-zero invariants; `service` is valid.
        let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
        // SAFETY: `service` is valid and `status` is stack-allocated and writable.
        if unsafe { QueryServiceStatus(service, &mut status) } == 0 {
            // SAFETY: Reads thread-local Win32 error code immediately after failed Win32 call.
            let err = unsafe { GetLastError() };
            return Err(HardwareControlError::IoError(format!(
                "QueryServiceStatus failed with Win32 error {err}"
            )));
        }
        if status.dwCurrentState == desired_state {
            return Ok(status);
        }
        if std::time::Instant::now() >= deadline {
            return Err(HardwareControlError::IoError(format!(
                "Timed out waiting for service state {desired_state} (current state: {}, exit code: {})",
                status.dwCurrentState, status.dwWin32ExitCode
            )));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(windows)]
// SAFETY: Caller guarantees `service` is a valid open `SC_HANDLE` with `SERVICE_STOP | SERVICE_QUERY_STATUS`.
unsafe fn stop_service_handle(
    service: windows_sys::Win32::System::Services::SC_HANDLE,
) -> Result<(), HardwareControlError> {
    use windows_sys::Win32::Foundation::{ERROR_SERVICE_NOT_ACTIVE, GetLastError};
    use windows_sys::Win32::System::Services::{
        ControlService, QueryServiceStatus, SERVICE_CONTROL_STOP, SERVICE_STATUS,
        SERVICE_STOP_PENDING, SERVICE_STOPPED,
    };

    // SAFETY: `SERVICE_STATUS` is zero-initializable; `service` is valid per caller contract.
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `service` is valid and `status` is writable.
    if unsafe { QueryServiceStatus(service, &mut status) } == 0 {
        // SAFETY: Reads thread-local Win32 error code immediately after failed Win32 call.
        let err = unsafe { GetLastError() };
        return Err(HardwareControlError::IoError(format!(
            "QueryServiceStatus failed with Win32 error {err}"
        )));
    }

    if status.dwCurrentState == SERVICE_STOPPED {
        return Ok(());
    }

    if status.dwCurrentState != SERVICE_STOP_PENDING {
        // SAFETY: `stop_status` is zero-initializable C struct for output.
        let mut stop_status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
        // SAFETY: `service` has stop rights and `stop_status` is writable.
        if unsafe { ControlService(service, SERVICE_CONTROL_STOP, &mut stop_status) } == 0 {
            // SAFETY: Reads thread-local Win32 error code immediately after failed Win32 call.
            let err = unsafe { GetLastError() };
            if err == ERROR_SERVICE_NOT_ACTIVE {
                return Ok(());
            }
            return Err(HardwareControlError::IoError(format!(
                "ControlService(STOP) failed with Win32 error {err}"
            )));
        }
    }

    // SAFETY: `service` remains open for query status polling.
    unsafe {
        wait_for_service_state(service, SERVICE_STOPPED, std::time::Duration::from_secs(15))
    }?;
    Ok(())
}

#[cfg(windows)]
// SAFETY: Caller guarantees `service` is a valid open `SC_HANDLE` with `SERVICE_START | SERVICE_QUERY_STATUS`.
unsafe fn ensure_service_running(
    service: windows_sys::Win32::System::Services::SC_HANDLE,
) -> Result<(), HardwareControlError> {
    use windows_sys::Win32::Foundation::{ERROR_SERVICE_ALREADY_RUNNING, GetLastError};
    use windows_sys::Win32::System::Services::{
        QueryServiceStatus, SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STATUS,
        SERVICE_STOP_PENDING, SERVICE_STOPPED, StartServiceW,
    };

    // SAFETY: `SERVICE_STATUS` is zero-initializable C struct; `service` is valid per caller contract.
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `service` is valid and `status` is writable.
    if unsafe { QueryServiceStatus(service, &mut status) } == 0 {
        // SAFETY: Reads thread-local Win32 error code immediately after failed Win32 call.
        let err = unsafe { GetLastError() };
        return Err(HardwareControlError::IoError(format!(
            "QueryServiceStatus failed with Win32 error {err}"
        )));
    }

    if status.dwCurrentState == SERVICE_RUNNING {
        return Ok(());
    }

    if status.dwCurrentState == SERVICE_STOP_PENDING {
        // SAFETY: `service` remains open for query status polling.
        unsafe {
            wait_for_service_state(service, SERVICE_STOPPED, std::time::Duration::from_secs(15))
        }?;
        status.dwCurrentState = SERVICE_STOPPED;
    }

    if status.dwCurrentState == SERVICE_STOPPED
        // SAFETY: `service` has `SERVICE_START` rights and takes zero arguments (`NULL`).
        && unsafe { StartServiceW(service, 0, std::ptr::null()) } == 0
    {
        // SAFETY: Reads thread-local Win32 error code immediately after failed Win32 call.
        let err = unsafe { GetLastError() };
        if err != ERROR_SERVICE_ALREADY_RUNNING {
            return Err(HardwareControlError::IoError(format!(
                "StartServiceW failed with Win32 error {err}"
            )));
        }
    }

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        // SAFETY: `service` is valid and `status` is writable.
        if unsafe { QueryServiceStatus(service, &mut status) } == 0 {
            // SAFETY: Reads thread-local Win32 error code immediately after failed Win32 call.
            let err = unsafe { GetLastError() };
            return Err(HardwareControlError::IoError(format!(
                "QueryServiceStatus failed with Win32 error {err}"
            )));
        }
        if status.dwCurrentState == SERVICE_RUNNING {
            return Ok(());
        }
        if status.dwCurrentState == SERVICE_STOPPED {
            return Err(HardwareControlError::IoError(format!(
                "Service stopped immediately after start (Win32 exit code {}, service exit code {})",
                status.dwWin32ExitCode, status.dwServiceSpecificExitCode
            )));
        }
        if status.dwCurrentState != SERVICE_START_PENDING && std::time::Instant::now() >= deadline {
            return Err(HardwareControlError::IoError(format!(
                "Unexpected service state {} while starting",
                status.dwCurrentState
            )));
        }
        if std::time::Instant::now() >= deadline {
            return Err(HardwareControlError::IoError(
                "Timed out waiting for ZenOmenHardwareService to reach SERVICE_RUNNING".to_string(),
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Register `zenomen-hw.exe` in SCM (updating configuration if already registered)
/// and start the service immediately so hardware control works right after install (WIN-03).
pub fn register_service() -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        let current_exe = std::env::current_exe()
            .map_err(|e| HardwareControlError::IoError(format!("Failed to get exe path: {e}")))?;
        let service_exe = resolve_service_exe_path(&current_exe)?;
        register_service_at(&service_exe)
    }
    #[cfg(not(windows))]
    {
        Err(HardwareControlError::InterfaceMissing(
            "SCM services are only supported on Windows".to_string(),
        ))
    }
}

/// Register the specified `zenomen-hw.exe` binary as an SCM-managed Windows service
/// and ensure it is started.
pub fn register_service_at(exe_path: &Path) -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{ERROR_SERVICE_EXISTS, GetLastError};
        use windows_sys::Win32::System::Services::{
            ChangeServiceConfigW, CreateServiceW, OpenSCManagerW, OpenServiceW,
            SC_MANAGER_ALL_ACCESS, SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL,
            SERVICE_NO_CHANGE, SERVICE_WIN32_OWN_PROCESS,
        };

        if !exe_path.is_file() {
            return Err(HardwareControlError::InterfaceMissing(format!(
                "Hardware service binary not found at {}",
                exe_path.display()
            )));
        }

        let quoted_bin = format_service_bin_path(exe_path);
        let exe_wide = to_wide_null(&quoted_bin);
        let name_wide = to_wide_null(SERVICE_NAME);
        let display_wide = to_wide_null(SERVICE_DISPLAY_NAME);

        // SAFETY: All wide string pointers are NUL-terminated and live across `CreateServiceW` /
        // `ChangeServiceConfigW`, and all returned `SC_HANDLE`s are wrapped in `ScHandleGuard`.
        unsafe {
            let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
            if scm.is_null() {
                return Err(HardwareControlError::AccessDenied(
                    "Administrator privileges required to open Service Control Manager".to_string(),
                ));
            }
            let _scm_guard = ScHandleGuard(scm);

            let service = CreateServiceW(
                scm,
                name_wide.as_ptr(),
                display_wide.as_ptr(),
                SERVICE_ALL_ACCESS,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                exe_wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(), // LocalSystem
                std::ptr::null(),
            );

            let service_handle = if !service.is_null() {
                ScHandleGuard(service)
            } else {
                let err = GetLastError();
                if err != ERROR_SERVICE_EXISTS {
                    return Err(HardwareControlError::IoError(format!(
                        "CreateServiceW failed with Win32 error {err}"
                    )));
                }

                let existing = OpenServiceW(scm, name_wide.as_ptr(), SERVICE_ALL_ACCESS);
                if existing.is_null() {
                    let open_err = GetLastError();
                    return Err(HardwareControlError::IoError(format!(
                        "OpenServiceW failed on existing service with Win32 error {open_err}"
                    )));
                }
                let guard = ScHandleGuard(existing);

                if ChangeServiceConfigW(
                    guard.0,
                    SERVICE_NO_CHANGE,
                    SERVICE_AUTO_START,
                    SERVICE_NO_CHANGE,
                    exe_wide.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    display_wide.as_ptr(),
                ) == 0
                {
                    let cfg_err = GetLastError();
                    return Err(HardwareControlError::IoError(format!(
                        "ChangeServiceConfigW failed with Win32 error {cfg_err}"
                    )));
                }

                guard
            };

            ensure_service_running(service_handle.0)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = exe_path;
        Err(HardwareControlError::InterfaceMissing(
            "SCM services are only supported on Windows".to_string(),
        ))
    }
}

/// Start the already-registered `ZenOmenHardwareService` and wait until running.
pub fn start_service() -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::Services::{
            OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_START,
        };

        let name_wide = to_wide_null(SERVICE_NAME);
        // SAFETY: `name_wide` is NUL-terminated UTF-16 and all `SC_HANDLE`s are managed by `ScHandleGuard`.
        unsafe {
            let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
            if scm.is_null() {
                return Err(HardwareControlError::AccessDenied(
                    "Administrator privileges required to open Service Control Manager".to_string(),
                ));
            }
            let _scm_guard = ScHandleGuard(scm);

            let service = OpenServiceW(
                scm,
                name_wide.as_ptr(),
                SERVICE_START | SERVICE_QUERY_STATUS,
            );
            if service.is_null() {
                let err = GetLastError();
                return Err(HardwareControlError::IoError(format!(
                    "OpenServiceW failed with Win32 error {err}"
                )));
            }
            let _service_guard = ScHandleGuard(service);
            ensure_service_running(service)
        }
    }
    #[cfg(not(windows))]
    {
        Err(HardwareControlError::InterfaceMissing(
            "SCM services are only supported on Windows".to_string(),
        ))
    }
}

/// Gracefully stop `ZenOmenHardwareService` if running and wait until stopped.
pub fn stop_service() -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{ERROR_SERVICE_DOES_NOT_EXIST, GetLastError};
        use windows_sys::Win32::System::Services::{
            OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_STOP,
        };

        let name_wide = to_wide_null(SERVICE_NAME);
        // SAFETY: `name_wide` is NUL-terminated UTF-16 and all `SC_HANDLE`s are managed by `ScHandleGuard`.
        unsafe {
            let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
            if scm.is_null() {
                return Err(HardwareControlError::AccessDenied(
                    "Administrator privileges required to open Service Control Manager".to_string(),
                ));
            }
            let _scm_guard = ScHandleGuard(scm);

            let service =
                OpenServiceW(scm, name_wide.as_ptr(), SERVICE_STOP | SERVICE_QUERY_STATUS);
            if service.is_null() {
                let err = GetLastError();
                if err == ERROR_SERVICE_DOES_NOT_EXIST {
                    return Ok(());
                }
                return Err(HardwareControlError::IoError(format!(
                    "OpenServiceW failed with Win32 error {err}"
                )));
            }
            let _service_guard = ScHandleGuard(service);
            stop_service_handle(service)
        }
    }
    #[cfg(not(windows))]
    {
        Err(HardwareControlError::InterfaceMissing(
            "SCM services are only supported on Windows".to_string(),
        ))
    }
}

/// Stop and uninstall zenomen-hw from the Service Control Manager.
pub fn uninstall_service() -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{ERROR_SERVICE_DOES_NOT_EXIST, GetLastError};
        use windows_sys::Win32::System::Services::{
            DeleteService, OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS, SERVICE_ALL_ACCESS,
        };

        let name_wide = to_wide_null(SERVICE_NAME);
        // SAFETY: `name_wide` is NUL-terminated UTF-16 and all `SC_HANDLE`s are managed by `ScHandleGuard`.
        unsafe {
            let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
            if scm.is_null() {
                return Err(HardwareControlError::AccessDenied(
                    "Administrator privileges required to open Service Control Manager".to_string(),
                ));
            }
            let _scm_guard = ScHandleGuard(scm);

            let service = OpenServiceW(scm, name_wide.as_ptr(), SERVICE_ALL_ACCESS);
            if service.is_null() {
                let err = GetLastError();
                if err == ERROR_SERVICE_DOES_NOT_EXIST {
                    return Ok(());
                }
                return Err(HardwareControlError::IoError(format!(
                    "Service not found in SCM (Win32 error {err})"
                )));
            }
            let _service_guard = ScHandleGuard(service);

            // Stop first so the executable lock is released and deletion does not
            // leave the service in ERROR_SERVICE_MARKED_FOR_DELETE until reboot.
            if let Err(e) = stop_service_handle(service) {
                tracing::warn!(error = %e, "Failed to stop service cleanly prior to DeleteService");
            }

            if DeleteService(service) == 0 {
                let err = GetLastError();
                return Err(HardwareControlError::IoError(format!(
                    "Failed to delete service from SCM (Win32 error {err})"
                )));
            }

            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        Err(HardwareControlError::InterfaceMissing(
            "SCM services are only supported on Windows".to_string(),
        ))
    }
}

#[cfg(windows)]
static SERVICE_STATUS_HANDLE_GLOBAL: std::sync::atomic::AtomicIsize =
    std::sync::atomic::AtomicIsize::new(0);

#[cfg(windows)]
static SERVICE_STOP_SIGNAL: std::sync::OnceLock<std::sync::Arc<std::sync::atomic::AtomicBool>> =
    std::sync::OnceLock::new();

#[cfg(windows)]
fn get_stop_signal() -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    SERVICE_STOP_SIGNAL
        .get_or_init(|| std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)))
        .clone()
}

/// Report the current status of the service to the SCM.
#[cfg(windows)]
fn report_service_status(
    status_handle: windows_sys::Win32::System::Services::SERVICE_STATUS_HANDLE,
    current_state: u32,
    win32_exit_code: u32,
    wait_hint: u32,
) {
    use windows_sys::Win32::System::Services::{
        SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_RUNNING, SERVICE_START_PENDING,
        SERVICE_STATUS, SERVICE_STOPPED, SERVICE_WIN32_OWN_PROCESS, SetServiceStatus,
    };

    static CHECK_POINT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

    let controls_accepted = if current_state == SERVICE_START_PENDING {
        0
    } else {
        SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
    };

    let check_point = if current_state == SERVICE_RUNNING || current_state == SERVICE_STOPPED {
        0
    } else {
        CHECK_POINT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    };

    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: current_state,
        dwControlsAccepted: controls_accepted,
        dwWin32ExitCode: win32_exit_code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: check_point,
        dwWaitHint: wait_hint,
    };

    // SAFETY: `status_handle` was issued by SCM and `&status` is a valid `SERVICE_STATUS` struct.
    unsafe {
        SetServiceStatus(status_handle, &status);
    }
}

#[cfg(windows)]
// SAFETY: Invoked by Windows SCM as the registered `LPHANDLER_FUNCTION_EX` callback.
unsafe extern "system" fn service_ctrl_handler(
    dw_control: u32,
    _dw_event_type: u32,
    _lp_event_data: *mut std::ffi::c_void,
    _lp_context: *mut std::ffi::c_void,
) -> u32 {
    use windows_sys::Win32::Foundation::{ERROR_CALL_NOT_IMPLEMENTED, NO_ERROR};
    use windows_sys::Win32::System::Services::{
        SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP,
        SERVICE_STOP_PENDING,
    };

    let handle = SERVICE_STATUS_HANDLE_GLOBAL.load(std::sync::atomic::Ordering::SeqCst);

    match dw_control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            tracing::info!("Received SCM stop/shutdown signal");
            let stop = get_stop_signal();
            stop.store(true, std::sync::atomic::Ordering::SeqCst);
            if handle != 0 {
                report_service_status(handle as _, SERVICE_STOP_PENDING, NO_ERROR, 3000);
            }
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

#[cfg(windows)]
// SAFETY: Invoked by Windows SCM as the `LPSERVICE_MAIN_FUNCTIONW` entrypoint.
unsafe extern "system" fn service_main(
    _dw_num_service_args: u32,
    _lp_service_arg_vectors: *mut windows_sys::core::PWSTR,
) {
    use windows_sys::Win32::Foundation::NO_ERROR;
    use windows_sys::Win32::System::Services::{
        RegisterServiceCtrlHandlerExW, SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STOPPED,
    };

    let name_wide = to_wide_null(SERVICE_NAME);

    // SAFETY: `name_wide` is NUL-terminated UTF-16 and `service_ctrl_handler` matches the Win32 ABI.
    let status_handle = unsafe {
        RegisterServiceCtrlHandlerExW(
            name_wide.as_ptr(),
            Some(service_ctrl_handler),
            std::ptr::null_mut(),
        )
    };

    if status_handle.is_null() {
        tracing::error!("RegisterServiceCtrlHandlerExW failed");
        return;
    }

    SERVICE_STATUS_HANDLE_GLOBAL.store(status_handle as isize, std::sync::atomic::Ordering::SeqCst);

    report_service_status(status_handle, SERVICE_START_PENDING, NO_ERROR, 3000);

    let stop_signal = get_stop_signal();
    let on_ready = || {
        report_service_status(status_handle, SERVICE_RUNNING, NO_ERROR, 0);
        tracing::info!("Windows hardware service running under SCM dispatcher");
    };

    let mut exit_code = NO_ERROR;
    if let Err(e) =
        crate::service::windows::server::run_pipe_server_with_ready(stop_signal, Some(&on_ready))
    {
        tracing::error!("Named pipe server exited with error: {e}");
        exit_code = 1;
    }

    report_service_status(status_handle, SERVICE_STOPPED, exit_code, 0);
    tracing::info!("Windows hardware service stopped");
}

/// Run the hardware control server directly in console mode (non-SCM).
pub fn run_console_service() -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        tracing::info!("Starting Windows hardware service in console mode");
        let stop_signal = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        crate::service::windows::server::run_pipe_server(stop_signal)
    }
    #[cfg(not(windows))]
    {
        Err(HardwareControlError::InterfaceMissing(
            "Windows service lifecycle is only supported on Windows".to_string(),
        ))
    }
}

/// Start service execution under SCM dispatcher, with automatic fallback to console mode.
pub fn run_service() -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::ERROR_FAILED_SERVICE_CONTROLLER_CONNECT;
        use windows_sys::Win32::System::Services::{
            SERVICE_TABLE_ENTRYW, StartServiceCtrlDispatcherW,
        };

        let mut name_wide = to_wide_null(SERVICE_NAME);

        let service_table = [
            SERVICE_TABLE_ENTRYW {
                lpServiceName: name_wide.as_mut_ptr(),
                lpServiceProc: Some(service_main),
            },
            SERVICE_TABLE_ENTRYW {
                lpServiceName: std::ptr::null_mut(),
                lpServiceProc: None,
            },
        ];

        // SAFETY: `service_table` is NUL-terminated (`lpServiceName = null`) and `name_wide` outlives the dispatch call.
        let success = unsafe { StartServiceCtrlDispatcherW(service_table.as_ptr()) };

        if success == 0 {
            // SAFETY: Reads thread-local Win32 error code immediately after failed dispatcher call.
            let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            if err == ERROR_FAILED_SERVICE_CONTROLLER_CONNECT {
                tracing::info!(
                    "Not launched by Service Control Manager; falling back to console mode"
                );
                return run_console_service();
            } else {
                return Err(HardwareControlError::IoError(format!(
                    "StartServiceCtrlDispatcherW failed with code {err}"
                )));
            }
        }

        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err(HardwareControlError::InterfaceMissing(
            "Windows service lifecycle is only supported on Windows".to_string(),
        ))
    }
}
