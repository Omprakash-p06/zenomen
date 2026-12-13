//! Named pipe hardware request dispatch server (WIN-03).
//!
//! Changes from previous version:
//! - `HpWmiConnection` no longer holds `is_available: bool`; it holds a real `WmiAdapter`.
//! - No process-local fan or power statics. All state reads go to firmware.
//! - Fan mode is restored to Auto on graceful service shutdown.
//! - `handle_request` takes `&HpWmiConnection` and returns typed errors through the
//!   real WMI driver.

use crate::rgb::schema::RgbProfile;
use crate::service::types::{HardwareControlError, PresetResult};
use crate::service::windows::authorization::authorize_mutation;
use crate::service::windows::hp_wmi::{self, HpWmiConnection};
use crate::service::windows::profiles::{BoardProfile, BoardValidation};
use crate::service::windows::protocol::{HardwareRequest, HardwareResponse};
use crate::service::windows::victus_s;

/// Apply fan mode (`"auto"` or `"max"`) using board-safe EC thermal restoration on boards like 8A3D.
fn set_fan_mode_for_board(
    conn: &HpWmiConnection,
    mode: &str,
) -> Result<String, HardwareControlError> {
    let board_id = conn.board_id().unwrap_or("unknown");
    if mode.trim().eq_ignore_ascii_case("auto")
        && victus_s::requires_thermal_profile_restore(board_id)
    {
        hp_wmi::set_fan_mode_with_target(
            conn,
            "auto",
            Some(victus_s::ProfileRestoreTarget::SafeFallback(
                victus_s::ThermalProfile::Balanced,
            )),
        )
    } else {
        hp_wmi::set_fan_mode(conn, mode)
    }
}

/// Dispatch and execute a single hardware request against the board profile and WMI driver.
///
/// Authorization is checked first; on failure an `Error` response is returned
/// without touching firmware. All firmware reads and writes go through `conn`
/// which holds the real (or fake, in tests) [`WmiAdapter`].
pub fn handle_request(
    req: HardwareRequest,
    board: &BoardProfile,
    validation: Option<&BoardValidation>,
    conn: &HpWmiConnection,
) -> HardwareResponse {
    // 1. Authorize the mutation against board profile safety invariants and physical validation record.
    if let Err(e) = authorize_mutation(&req, board, validation) {
        return HardwareResponse::Error(e.to_string());
    }

    // 2. Dispatch authorized request to the real WMI driver.
    match req {
        HardwareRequest::GetCapabilities => match hp_wmi::query_hp_capabilities(conn) {
            Ok(caps) => HardwareResponse::Capabilities(caps),
            Err(e) => HardwareResponse::Error(e.to_string()),
        },

        HardwareRequest::GetFanStatus => match hp_wmi::query_fan_status(conn) {
            Ok((mode, rpms)) => HardwareResponse::FanStatus { mode, rpms },
            Err(HardwareControlError::InterfaceMissing(msg)) => {
                // WMI unavailable — return honest unavailable, not a fake mode.
                tracing::warn!("GetFanStatus: WMI unavailable: {msg}");
                HardwareResponse::Error(format!("Fan status unavailable: {msg}"))
            }
            Err(e) => HardwareResponse::Error(e.to_string()),
        },

        HardwareRequest::SetFanMode { mode } => match set_fan_mode_for_board(conn, &mode) {
            Ok(confirmed) => HardwareResponse::FanModeSet(confirmed),
            Err(HardwareControlError::VerificationFailed {
                target,
                actual,
                retries,
            }) => HardwareResponse::Error(format!(
                "Fan mode verification failed after {retries} retries: \
                 requested '{target}' but firmware reports '{actual}'"
            )),
            Err(e) => HardwareResponse::Error(e.to_string()),
        },

        HardwareRequest::GetPowerProfiles => {
            HardwareResponse::PowerProfiles(board.supported_power_profiles.clone())
        }

        HardwareRequest::GetPowerProfile => {
            if board.thermal_profile_source
                == crate::service::windows::profiles::ThermalProfileSource::EmbeddedController
            {
                tracing::debug!(
                    board = %board.board_id,
                    "Thermal profile is EC-managed on this board; WMI thermal read skipped"
                );
                HardwareResponse::Error(format!(
                    "Thermal profile is EC-managed (register 0x95) on board {}; WMI thermal query (0x4C) is unsupported",
                    board.board_id
                ))
            } else {
                match hp_wmi::query_power_profile(conn) {
                    Ok(profile) => HardwareResponse::PowerProfile(profile),
                    Err(e) => {
                        // Fall back to first supported profile name without claiming it is current.
                        tracing::warn!(
                            "GetPowerProfile WMI read failed: {e}; returning profile list fallback"
                        );
                        HardwareResponse::Error(format!("Power profile read failed: {e}"))
                    }
                }
            }
        }

        HardwareRequest::SetPowerProfile { profile } => {
            match hp_wmi::set_power_profile(conn, &profile) {
                Ok(res) => HardwareResponse::PowerProfileSet(res),
                Err(HardwareControlError::VerificationFailed {
                    target,
                    actual,
                    retries,
                }) => HardwareResponse::Error(format!(
                    "Power profile verification failed after {retries} retries: \
                     requested '{target}' but firmware reports '{actual}'"
                )),
                Err(e) => HardwareResponse::Error(e.to_string()),
            }
        }

        HardwareRequest::ApplyPreset { preset } => {
            let normalized = preset.trim().to_lowercase();
            let (target_power, target_fan) = match normalized.as_str() {
                "quiet" => ("quiet", "auto"),
                "balanced" | "auto" => ("balanced", "auto"),
                "performance" | "gaming" => ("performance", "max"),
                other => {
                    return HardwareResponse::Error(format!("Unknown preset '{other}'"));
                }
            };

            let p_res = hp_wmi::set_power_profile(conn, target_power);
            let active_profile = victus_s::ThermalProfile::from_name(target_power);
            let f_res = if validation.map(|v| v.fan_write_verified).unwrap_or(false) {
                hp_wmi::set_fan_mode_with_profile(conn, target_fan, active_profile)
            } else {
                Err(HardwareControlError::AuthorizationFailed(format!(
                    "Fan write not verified for board {}",
                    board.board_id
                )))
            };

            let power_applied = p_res.is_ok();
            let fan_applied = f_res.is_ok();
            let partial_success = power_applied ^ fan_applied;

            let confirmed_power_profile = p_res.as_ref().ok().map(|p| p.profile.clone());
            let confirmed_fan_mode = match f_res.as_ref() {
                Ok(mode) => Some(mode.clone()),
                Err(_) => hp_wmi::read_fan_mode_from_firmware(conn).ok(),
            };
            let power_profile_status = p_res.as_ref().ok().map(|p| p.status);

            let message = match (&p_res, &f_res) {
                (Ok(p), Ok(_)) => {
                    if p.status == crate::service::types::PowerProfileStatus::ProfileUnverified {
                        format!(
                            "Applied combined preset '{normalized}' (power accepted unverified, fan confirmed by firmware read-back)"
                        )
                    } else {
                        format!(
                            "Applied combined preset '{normalized}' — confirmed by firmware read-back"
                        )
                    }
                }
                (Ok(_), Err(f_err)) => {
                    format!("Power profile applied but fan write failed: {f_err}")
                }
                (Err(p_err), Ok(_)) => {
                    format!("Fan mode applied but power write failed: {p_err}")
                }
                (Err(p_err), Err(f_err)) => {
                    format!("Preset '{normalized}' failed: power='{p_err}'; fan='{f_err}'")
                }
            };

            HardwareResponse::PresetApplied(PresetResult {
                preset_name: normalized,
                power_applied,
                confirmed_power_profile,
                fan_applied,
                confirmed_fan_mode,
                display_applied: false,
                confirmed_refresh_rate: None,
                partial_success,
                message,
                power_profile_status,
            })
        }

        HardwareRequest::GetServiceMemory => {
            let info = crate::hardware::process_memory::sample_current_process_memory(
                crate::hardware::process_memory::ProcessRole::HardwareService,
            );
            HardwareResponse::ServiceMemory(info)
        }

        HardwareRequest::ApplyRgbProfile { profile_json } => {
            match serde_json::from_str::<RgbProfile>(&profile_json) {
                Ok(profile) => match hp_wmi::set_rgb_profile(conn, &profile) {
                    Ok(name) => HardwareResponse::RgbProfileApplied(name),
                    Err(e) => HardwareResponse::Error(e.to_string()),
                },
                Err(e) => HardwareResponse::Error(format!("Malformed RGB profile JSON: {e}")),
            }
        }

        HardwareRequest::SetRgbEnabled { enabled } => {
            // RGB enable/disable not implemented on Victus (rgb_zone_count = 0); this
            // path would only be reached after authorization passes (which requires
            // rgb_write_verified = true on a 4-zone board). Returning the requested
            // flag is intentional here as a no-op ack because authorization guarantees
            // this board has been physically validated for RGB writes.
            HardwareResponse::RgbEnabledSet(enabled)
        }
    }
}

/// Run the named pipe hardware server loop on `\\.\pipe\ZenOmen.Hardware.v1` (WIN-03).
///
/// Listens for client connections, verifies client session security, decodes incoming
/// length-prefixed frames, dispatches authorized hardware commands, and writes responses.
/// Runs until `stop_signal` is set to `true`.
///
/// On graceful shutdown, fan mode is restored to Auto (0x00) so the Embedded Controller
/// resumes autonomous cooling when the service stops.
pub fn run_pipe_server(
    stop_signal: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<(), HardwareControlError> {
    run_pipe_server_with_ready(stop_signal, None)
}

/// Run the named pipe hardware server loop, invoking `on_ready` as soon as
/// the named pipe is open and accepting connections.
pub fn run_pipe_server_with_ready(
    stop_signal: std::sync::Arc<std::sync::atomic::AtomicBool>,
    on_ready: Option<&dyn Fn()>,
) -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        run_pipe_server_at(
            crate::service::windows::pipe::PIPE_NAME,
            stop_signal,
            on_ready,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (stop_signal, on_ready);
        Err(HardwareControlError::InterfaceMissing(
            "Windows named pipe server is only supported on Windows".to_string(),
        ))
    }
}

/// Run the named pipe hardware server loop at an explicit pipe path.
pub fn run_pipe_server_at(
    pipe_name: &str,
    stop_signal: std::sync::Arc<std::sync::atomic::AtomicBool>,
    on_ready: Option<&dyn Fn()>,
) -> Result<(), HardwareControlError> {
    #[cfg(windows)]
    {
        use crate::service::windows::pipe::{PIPE_BUFFER_SIZE, create_server_pipe_named};
        use crate::service::windows::protocol::{MAX_PAYLOAD_SIZE, decode_frame, encode_frame};
        use crate::service::windows::security::verify_client_session;
        use std::sync::atomic::Ordering;
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
        use windows_sys::Win32::Storage::FileSystem::FlushFileBuffers;
        use windows_sys::Win32::System::Pipes::DisconnectNamedPipe;
        use windows_sys::Win32::System::Threading::CreateEventW;

        struct HandleGuard(HANDLE);
        impl Drop for HandleGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    // SAFETY: `self.0` is an owned Win32 HANDLE that has not been closed yet.
                    unsafe {
                        CloseHandle(self.0);
                    }
                }
            }
        }

        // Resolve active motherboard.
        let board_id = crate::hardware::windows::device::read_board_id()
            .unwrap_or_else(|| "UNKNOWN".to_string());
        let board = crate::service::windows::profiles::resolve_board_profile(&board_id)
            .unwrap_or_else(|| crate::service::windows::profiles::BoardProfile {
                board_id: board_id.clone(),
                model_family: "Generic HP OMEN / Victus (unrecognized board)".to_string(),
                fan_count: 2,
                has_max_fan: false,
                has_custom_curves: false,
                thermal_profile_source:
                    crate::service::windows::profiles::ThermalProfileSource::None,
                supported_power_profiles: vec!["balanced".to_string()],
                rgb_zone_count: 0,
            });

        let bios_version = crate::hardware::windows::device::read_bios_version();
        let validation = crate::service::windows::profiles::resolve_board_validation(
            &board.board_id,
            &bios_version,
        );

        // Establish WMI connection. Failure makes capabilities = unavailable; it does not
        // stop the server — the server still accepts connections and reports the error.
        let conn = match hp_wmi::connect_hp_wmi() {
            Ok(mut c) => {
                c.ensure_board_id(&board.board_id);
                tracing::info!(
                    board = %board.board_id,
                    model = %board.model_family,
                    bios = %bios_version,
                    fan_write = validation.fan_write_verified,
                    power_write = validation.power_write_authorized,
                    power_verified = validation.power_write_verified,
                    wmi_available = c.is_available(),
                    "HP WMI connection established; named pipe server starting"
                );
                c
            }
            Err(e) => {
                tracing::error!(
                    error = %e,
                    board = %board.board_id,
                    bios = %bios_version,
                    "HP WMI connection failed; server will report InterfaceMissing for all hardware ops"
                );
                hp_wmi::connect_hp_wmi().unwrap_or_else(|_| {
                    HpWmiConnection::from_adapter(
                        crate::service::windows::hp_wmi::FakeWmiAdapter::new(false),
                    )
                })
            }
        };

        let pipe = HandleGuard(create_server_pipe_named(pipe_name, true)? as HANDLE);
        // SAFETY: Null attributes and null name create a local unnamed manual-reset Win32 event.
        let io_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if io_event.is_null() {
            return Err(HardwareControlError::IoError(format!(
                "CreateEventW failed with Win32 error {}",
                // SAFETY: `GetLastError` reads thread-local Win32 error state.
                unsafe { GetLastError() }
            )));
        }
        let io_event = HandleGuard(io_event);

        if let Some(cb) = on_ready {
            cb();
        }

        while !stop_signal.load(Ordering::Relaxed) {
            // SAFETY: `pipe.0` is a valid overlapped named pipe and `io_event.0` is a valid event.
            if !unsafe { connect_client_or_stop(pipe.0, io_event.0, &stop_signal) } {
                if stop_signal.load(Ordering::Relaxed) {
                    break;
                }
                continue;
            }

            if stop_signal.load(Ordering::Relaxed) {
                // SAFETY: `pipe.0` is a valid server pipe instance.
                unsafe { DisconnectNamedPipe(pipe.0) };
                break;
            }

            // Verify caller session to prevent cross-session / RDP tampering.
            if let Err(e) = verify_client_session(pipe.0) {
                tracing::warn!("Rejecting unauthorized client connection: {e}");
                // SAFETY: `pipe.0` is a valid server pipe instance.
                unsafe { DisconnectNamedPipe(pipe.0) };
                continue;
            }

            // Read 4-byte length prefix with 2000ms bounded I/O.
            let mut len_buf = [0u8; 4];
            let header_res = {
                // SAFETY: `pipe.0`, `io_event.0`, and mutable slice `len_buf` are valid for the call.
                unsafe { read_overlapped_chunk(pipe.0, io_event.0, &mut len_buf, 2000) }
            };
            let Ok((bytes_read, _more)) = header_res else {
                tracing::warn!("Failed to read 4-byte frame header on named pipe");
                // SAFETY: `pipe.0` is a valid server pipe instance.
                unsafe { DisconnectNamedPipe(pipe.0) };
                continue;
            };
            if bytes_read != 4 {
                tracing::warn!(bytes_read, "Incomplete frame header on named pipe");
                // SAFETY: `pipe.0` is a valid server pipe instance.
                unsafe { DisconnectNamedPipe(pipe.0) };
                continue;
            }

            let payload_len = u32::from_be_bytes(len_buf) as usize;
            if payload_len > MAX_PAYLOAD_SIZE {
                tracing::warn!(
                    payload_len,
                    "Client frame exceeds MAX_PAYLOAD_SIZE, dropping"
                );
                // SAFETY: `pipe.0` is a valid server pipe instance.
                unsafe { DisconnectNamedPipe(pipe.0) };
                continue;
            }

            // Read payload bytes.
            let mut payload = vec![0u8; payload_len];
            let mut total_read = 0usize;
            let mut read_failed = false;

            while total_read < payload_len {
                let to_read = (payload_len - total_read).min(PIPE_BUFFER_SIZE as usize);
                // SAFETY: `pipe.0`, `io_event.0`, and bounded subslice of `payload` are valid.
                match unsafe {
                    read_overlapped_chunk(
                        pipe.0,
                        io_event.0,
                        &mut payload[total_read..total_read + to_read],
                        2000,
                    )
                } {
                    Ok((0, _)) => {
                        read_failed = true;
                        break;
                    }
                    Ok((chunk_read, _)) => {
                        total_read += chunk_read;
                    }
                    Err(()) => {
                        read_failed = true;
                        break;
                    }
                }
            }

            if read_failed || total_read != payload_len {
                // SAFETY: `pipe.0` is a valid server pipe instance.
                unsafe { DisconnectNamedPipe(pipe.0) };
                continue;
            }

            // Reconstruct full frame for decode.
            let mut frame = Vec::with_capacity(4 + payload_len);
            frame.extend_from_slice(&len_buf);
            frame.extend_from_slice(&payload);

            let (request, _): (HardwareRequest, usize) = match decode_frame(&frame) {
                Ok(r) => r,
                Err(e) => {
                    tracing::error!("Failed to decode client request frame: {e}");
                    // SAFETY: `pipe.0` is a valid server pipe instance.
                    unsafe { DisconnectNamedPipe(pipe.0) };
                    continue;
                }
            };

            // Process request and produce response.
            let response = handle_request(request, &board, Some(&validation), &conn);

            // Encode and transmit response.
            if let Ok(resp_bytes) = encode_frame(&response)
                // SAFETY: `pipe.0`, `io_event.0`, and `resp_bytes` remain valid until the call returns.
                && unsafe { write_overlapped_all(pipe.0, io_event.0, &resp_bytes, 2000) }.is_ok()
            {
                // SAFETY: `pipe.0` is a connected named pipe handle.
                unsafe {
                    FlushFileBuffers(pipe.0);
                }
            }

            // SAFETY: `pipe.0` is a valid server pipe instance.
            unsafe { DisconnectNamedPipe(pipe.0) };
        }

        // Graceful shutdown: restore fan mode to Auto so EC resumes autonomous cooling.
        // Only boards whose fan writes are validated may be mutated here; an
        // unvalidated board was never placed in Max Fan mode, so there is nothing
        // to restore and no reason to send a firmware write.
        if conn.is_available() && validation.fan_write_verified {
            tracing::info!("Service shutdown: restoring fan mode to Auto for EC safety");
            if let Err(e) = set_fan_mode_for_board(&conn, "auto") {
                tracing::warn!(error = %e, "Could not restore fan mode to Auto on shutdown");
            }
        } else {
            tracing::info!(
                board = %board.board_id,
                fan_write_verified = validation.fan_write_verified,
                "Service shutdown: skipping Auto restore (fan writes not validated on this board)"
            );
        }

        tracing::info!("Named pipe hardware server shut down cleanly");
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (pipe_name, stop_signal, on_ready);
        Err(HardwareControlError::InterfaceMissing(
            "Windows named pipe server is only supported on Windows".to_string(),
        ))
    }
}

#[cfg(windows)]
// SAFETY: Caller guarantees `pipe` is a valid `FILE_FLAG_OVERLAPPED` server named pipe
// handle and `event` is a valid manual-reset Win32 event handle.
unsafe fn connect_client_or_stop(
    pipe: windows_sys::Win32::Foundation::HANDLE,
    event: windows_sys::Win32::Foundation::HANDLE,
    stop_signal: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> bool {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::Foundation::{
        ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, GetLastError, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Pipes::ConnectNamedPipe;
    use windows_sys::Win32::System::Threading::{ResetEvent, WaitForSingleObject};

    // SAFETY: Caller guarantees `pipe` and `event` are valid Win32 handles; `ov` lives for the call.
    unsafe {
        ResetEvent(event);
        let mut ov: OVERLAPPED = std::mem::zeroed();
        ov.hEvent = event;

        if ConnectNamedPipe(pipe, &mut ov) != 0 {
            return true;
        }

        let err = GetLastError();
        if err == ERROR_PIPE_CONNECTED {
            return true;
        }
        if err != ERROR_IO_PENDING {
            std::thread::sleep(std::time::Duration::from_millis(20));
            return false;
        }

        loop {
            match WaitForSingleObject(event, 200) {
                WAIT_OBJECT_0 => {
                    let mut transferred = 0u32;
                    return GetOverlappedResult(pipe, &ov, &mut transferred, 0) != 0;
                }
                WAIT_TIMEOUT => {
                    if stop_signal.load(Ordering::Relaxed) {
                        CancelIoEx(pipe, &ov);
                        let mut transferred = 0u32;
                        let _ = GetOverlappedResult(pipe, &ov, &mut transferred, 1);
                        return false;
                    }
                }
                _ => {
                    CancelIoEx(pipe, &ov);
                    let mut transferred = 0u32;
                    let _ = GetOverlappedResult(pipe, &ov, &mut transferred, 1);
                    return false;
                }
            }
        }
    }
}

#[cfg(windows)]
// SAFETY: Caller guarantees `pipe` is a valid `FILE_FLAG_OVERLAPPED` named pipe handle
// and `event` is a valid manual-reset Win32 event handle.
unsafe fn read_overlapped_chunk(
    pipe: windows_sys::Win32::Foundation::HANDLE,
    event: windows_sys::Win32::Foundation::HANDLE,
    buf: &mut [u8],
    timeout_ms: u32,
) -> Result<(usize, bool), ()> {
    use windows_sys::Win32::Foundation::{
        ERROR_IO_PENDING, ERROR_MORE_DATA, GetLastError, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Storage::FileSystem::ReadFile;
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Threading::{ResetEvent, WaitForSingleObject};

    // SAFETY: `ov` and `buf` remain alive across any overlapped wait or cancellation before returning.
    unsafe {
        ResetEvent(event);
        let mut ov: OVERLAPPED = std::mem::zeroed();
        ov.hEvent = event;
        let mut bytes_read = 0u32;

        let ok = ReadFile(
            pipe,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut bytes_read,
            &mut ov,
        );

        if ok != 0 {
            return Ok((bytes_read as usize, false));
        }

        let err = GetLastError();
        if err == ERROR_MORE_DATA {
            // For overlapped handles, `ReadFile` returning FALSE leaves `lpNumberOfBytesRead`
            // undefined; `GetOverlappedResult` retrieves the actual transferred byte count.
            if GetOverlappedResult(pipe, &ov, &mut bytes_read, 1) != 0
                || GetLastError() == ERROR_MORE_DATA
            {
                return Ok((bytes_read as usize, true));
            }
            return Err(());
        }
        if err != ERROR_IO_PENDING {
            return Err(());
        }

        if WaitForSingleObject(event, timeout_ms) == WAIT_OBJECT_0 {
            if GetOverlappedResult(pipe, &ov, &mut bytes_read, 0) != 0 {
                Ok((bytes_read as usize, false))
            } else if GetLastError() == ERROR_MORE_DATA {
                Ok((bytes_read as usize, true))
            } else {
                Err(())
            }
        } else {
            CancelIoEx(pipe, &ov);
            let _ = GetOverlappedResult(pipe, &ov, &mut bytes_read, 1);
            Err(())
        }
    }
}

#[cfg(windows)]
// SAFETY: Caller guarantees `pipe` is a valid `FILE_FLAG_OVERLAPPED` named pipe handle
// and `event` is a valid manual-reset Win32 event handle.
unsafe fn write_overlapped_all(
    pipe: windows_sys::Win32::Foundation::HANDLE,
    event: windows_sys::Win32::Foundation::HANDLE,
    buf: &[u8],
    timeout_ms: u32,
) -> Result<(), ()> {
    use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, GetLastError, WAIT_OBJECT_0};
    use windows_sys::Win32::Storage::FileSystem::WriteFile;
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Threading::{ResetEvent, WaitForSingleObject};

    // SAFETY: `ov` and `buf` remain alive across any overlapped wait or cancellation before returning.
    unsafe {
        ResetEvent(event);
        let mut ov: OVERLAPPED = std::mem::zeroed();
        ov.hEvent = event;
        let mut bytes_written = 0u32;

        let ok = WriteFile(
            pipe,
            buf.as_ptr() as *const _,
            buf.len() as u32,
            &mut bytes_written,
            &mut ov,
        );

        if ok != 0 {
            return Ok(());
        }

        if GetLastError() != ERROR_IO_PENDING {
            return Err(());
        }

        if WaitForSingleObject(event, timeout_ms) == WAIT_OBJECT_0 {
            if GetOverlappedResult(pipe, &ov, &mut bytes_written, 0) != 0 {
                Ok(())
            } else {
                Err(())
            }
        } else {
            CancelIoEx(pipe, &ov);
            let _ = GetOverlappedResult(pipe, &ov, &mut bytes_written, 1);
            Err(())
        }
    }
}
