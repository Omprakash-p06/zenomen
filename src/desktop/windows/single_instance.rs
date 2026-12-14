//! Windows single-instance mutex and window activation (SYS-05).
//!
//! Uses a session-scoped Win32 mutex (`Local\ZenOmen.SingleInstance`) to enforce
//! single-instance execution. A secondary instance brings the primary window to the
//! foreground via `FindWindowW` and `SetForegroundWindow`, then terminates immediately.
//!
//! When the primary runs tray-resident without a top-level window (the GPUI window
//! is torn down on close-to-tray to release its renderer memory), there is no titled
//! window to find. The primary therefore also hosts a hidden message-only window
//! ([`install_present_window`]); a secondary instance posts it a registered
//! `ZenOmen.PresentWindow.v1` message ([`signal_present_window`]) and the primary
//! recreates its window from the callback.

use crate::desktop::DesktopError;

#[cfg(target_os = "windows")]
use std::sync::{Arc, OnceLock};
#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM,
    LRESULT, WPARAM,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Threading::CreateMutexW;
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowW, HWND_MESSAGE, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SW_RESTORE, SetForegroundWindow, ShowWindow, WNDCLASSW,
};

pub const SINGLE_INSTANCE_MUTEX_NAME: &str = r"Local\ZenOmen.SingleInstance";
pub const WINDOW_TITLE: &str = "ZenOmen";

/// RAII wrapper for the single-instance Win32 mutex handle.
#[derive(Debug)]
pub struct MutexHandle(
    #[cfg(target_os = "windows")] pub HANDLE,
    #[cfg(not(target_os = "windows"))] pub (),
);

// SAFETY: Win32 `HANDLE` is thread-safe to transfer and drop across threads when owned by `MutexHandle`.
unsafe impl Send for MutexHandle {}
// SAFETY: `MutexHandle` exposes no interior mutability over the raw `HANDLE`.
unsafe impl Sync for MutexHandle {}

impl Drop for MutexHandle {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: `self.0` is a valid owned mutex `HANDLE` closed once on drop.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

/// Result of checking whether this process is the primary instance on Windows.
pub enum SingleInstanceResult {
    /// Acquired primary instance mutex. Keep this guard alive for the process lifetime.
    Primary(MutexHandle),
    /// Another instance is already running; the primary window has been activated.
    AlreadyRunning,
    /// Single-instance mutex could not be created; running standalone.
    Disabled(String),
}

/// Acquire the session-scoped single-instance mutex.
pub fn acquire_single_instance() -> Result<SingleInstanceResult, DesktopError> {
    #[cfg(target_os = "windows")]
    {
        let mutex_name: Vec<u16> = format!("{SINGLE_INSTANCE_MUTEX_NAME}\0")
            .encode_utf16()
            .collect();
        // SAFETY: `mutex_name` is a null-terminated UTF-16 string.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };

        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            // SAFETY: `GetLastError` reads the calling thread's last Win32 error code.
            let code = unsafe { GetLastError() };
            return Ok(SingleInstanceResult::Disabled(format!(
                "CreateMutexW failed with code {code}"
            )));
        }

        // SAFETY: `GetLastError` checks whether `CreateMutexW` opened an existing mutex.
        let last_error = unsafe { GetLastError() };
        if last_error == ERROR_ALREADY_EXISTS {
            // Tray-resident primaries have no top-level window to find by title;
            // signal their hidden present window first, then fall back to
            // focusing the titled main window when one exists.
            if !signal_present_window() {
                let _ = present_existing_window();
            }
            // SAFETY: `handle` is valid and unused because another instance owns the primary mutex.
            unsafe {
                CloseHandle(handle);
            }
            return Ok(SingleInstanceResult::AlreadyRunning);
        }

        Ok(SingleInstanceResult::Primary(MutexHandle(handle)))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(SingleInstanceResult::Primary(MutexHandle(())))
    }
}

/// Bring the primary ZenOmen window to the foreground if currently running.
pub fn present_existing_window() -> Result<(), DesktopError> {
    #[cfg(target_os = "windows")]
    {
        let title: Vec<u16> = format!("{WINDOW_TITLE}\0").encode_utf16().collect();
        // SAFETY: `title` is a null-terminated UTF-16 string.
        let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };

        if !hwnd.is_null() {
            // SAFETY: `hwnd` is a non-null window handle returned by `FindWindowW`.
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

/// Window class of the hidden present-signal message window hosted by the primary.
#[cfg(target_os = "windows")]
pub const PRESENT_WINDOW_CLASS: &str = "ZenOmen.PresentWindow";

#[cfg(target_os = "windows")]
const PRESENT_MESSAGE_NAME: &str = "ZenOmen.PresentWindow.v1";

#[cfg(target_os = "windows")]
static PRESENT_CALLBACK: OnceLock<Arc<dyn Fn() + Send + Sync>> = OnceLock::new();
#[cfg(target_os = "windows")]
static PRESENT_MESSAGE: OnceLock<u32> = OnceLock::new();
#[cfg(target_os = "windows")]
static PRESENT_HWND: OnceLock<usize> = OnceLock::new();

/// Registered message a secondary instance posts to ask the tray-resident primary
/// to recreate and present its main window. Falls back to a fixed `WM_APP` value
/// if `RegisterWindowMessageW` fails (both sides compute the same value).
#[cfg(target_os = "windows")]
fn present_message() -> u32 {
    *PRESENT_MESSAGE.get_or_init(|| {
        let name: Vec<u16> = PRESENT_MESSAGE_NAME
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `name` is a null-terminated UTF-16 string for RegisterWindowMessageW.
        let msg = unsafe { RegisterWindowMessageW(name.as_ptr()) };
        if msg == 0 { 0x8000 + 0x4D1 } else { msg }
    })
}

#[cfg(target_os = "windows")]
// SAFETY: Win32 window procedure callback invoked by `DispatchMessageW` with valid
// `hwnd` for this present window; only forwards the registered present message.
unsafe extern "system" fn present_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == present_message() {
        if let Some(callback) = PRESENT_CALLBACK.get() {
            callback();
        }
        return 0;
    }
    // SAFETY: Default window procedure for unhandled messages on `hwnd`.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Host the hidden present-signal message window. Must be called on the thread
/// that pumps Win32 messages (the GPUI application thread, before its event loop
/// starts) so the window procedure is dispatched. The window and callback live
/// for the process lifetime by design; calling twice is a no-op after the first.
/// On non-Windows targets this is a no-op.
pub fn install_present_window<F>(_on_present: F)
where
    F: Fn() + Send + Sync + 'static,
{
    #[cfg(target_os = "windows")]
    {
        if PRESENT_HWND.get().is_some() {
            return;
        }
        if PRESENT_CALLBACK.set(Arc::new(_on_present)).is_err() {
            tracing::debug!("present window callback already installed; keeping the first");
        }

        // SAFETY: `GetModuleHandleW(null)` returns the current module's HINSTANCE.
        let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class_name: Vec<u16> = PRESENT_WINDOW_CLASS
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        let wnd_class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(present_window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        // SAFETY: `wnd_class` has a valid `lpfnWndProc` and null-terminated `lpszClassName`.
        // Re-registering an existing class fails harmlessly and is ignored.
        unsafe {
            RegisterClassW(&wnd_class);
        }

        // SAFETY: `class_name` is the just-registered null-terminated class name;
        // `HWND_MESSAGE` creates a message-only window owned by this thread.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null_mut(),
            )
        };
        if hwnd.is_null() {
            // SAFETY: Reads Win32 last error immediately following failed `CreateWindowExW`.
            let code = unsafe { GetLastError() };
            tracing::error!(code, "failed to create hidden present-signal window");
            return;
        }
        // Stored for the process lifetime on purpose: the HWND must outlive tray
        // cycles so a secondary instance can always find and signal it. It is a
        // message-only window with no rendering surface, so it retains no
        // measurable memory while the main window is torn down.
        let _ = PRESENT_HWND.set(hwnd as usize);
        tracing::info!("installed hidden present-signal window for single-instance launches");
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = &_on_present;
    }
}

/// Ask a running primary instance to present its window by posting the registered
/// present message to its hidden present window. Returns `false` when no such
/// window exists (primary not running this build, or installation failed);
/// callers then fall back to [`present_existing_window`].
pub fn signal_present_window() -> bool {
    #[cfg(target_os = "windows")]
    {
        let class_name: Vec<u16> = PRESENT_WINDOW_CLASS
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `class_name` is a null-terminated UTF-16 string for FindWindowW.
        let hwnd = unsafe { FindWindowW(class_name.as_ptr(), std::ptr::null()) };
        if hwnd.is_null() {
            return false;
        }
        // SAFETY: `hwnd` is a valid window handle returned by `FindWindowW`;
        // `present_message()` is a registered (or consistently derived) message.
        unsafe { PostMessageW(hwnd, present_message(), 0, 0) != 0 }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}
