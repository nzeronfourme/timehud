//! Thin Windows shell integration: click-through, always-on-top, sound and links.
//! Every call is best-effort; failures leave the app usable.

#![cfg(windows)]

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, POINT, RECT, WAIT_OBJECT_0,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMNCRENDERINGPOLICY, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY,
};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn, HGDIOBJ};
use windows::Win32::Media::Audio::{PlaySoundW, SND_FLAGS, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    SYNCHRONIZATION_SYNCHRONIZE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClientRect, GetCursorPos, GetWindowLongW, GetWindowRect, SetWindowLongW,
    SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNORMAL, WS_EX_TRANSPARENT,
};

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

/// Groups the process under a stable app identity for the taskbar and tray.
pub fn set_app_user_model_id() {
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("nzeronfourme.timehud"));
    }
}

/// Returns false when another TimeHUD instance already holds the named mutex.
/// That second launch signals the show event so the running card reveals itself.
pub fn ensure_single_instance() -> bool {
    unsafe {
        let Ok(_mutex) = CreateMutexW(None, true, w!("Local\\TimeHUD.SingleInstance")) else {
            return true;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(event) = OpenEventW(
                EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                false,
                w!("Local\\TimeHUD.Show"),
            ) {
                let _ = SetEvent(event);
                let _ = CloseHandle(event);
            }
            return false;
        }
        // The auto-reset event lives as long as the process; the handle is kept
        // for the whole run so other launches can signal it.
        let _event = CreateEventW(None, false, false, w!("Local\\TimeHUD.Show"));
        true
    }
}

/// Consumes a pending reveal request made by a second launch.
pub fn show_requested() -> bool {
    unsafe {
        let Ok(event) = OpenEventW(
            SYNCHRONIZATION_SYNCHRONIZE,
            false,
            w!("Local\\TimeHUD.Show"),
        ) else {
            return false;
        };
        let signaled = WaitForSingleObject(event, 0) == WAIT_OBJECT_0;
        let _ = CloseHandle(event);
        signaled
    }
}

/// Mouse events fall through to whatever is behind the clock.
pub fn set_click_through(raw: isize, enabled: bool) {
    if raw == 0 {
        return;
    }
    unsafe {
        let current = GetWindowLongW(hwnd(raw), GWL_EXSTYLE);
        let style = if enabled {
            current | WS_EX_TRANSPARENT.0 as i32
        } else {
            current & !(WS_EX_TRANSPARENT.0 as i32)
        };
        if style != current {
            SetWindowLongW(hwnd(raw), GWL_EXSTYLE, style);
        }
    }
}

/// Shapes the tray popup window to a rounded region and turns off its
/// rectangular non-client shadow. Returns false while the window is not ready.
pub fn shape_tray_popup(scale: f32) -> bool {
    unsafe {
        let Ok(window) = FindWindowW(None, w!("TimeHUD.Tray")) else {
            return false;
        };
        let mut rect = RECT::default();
        if GetClientRect(window, &mut rect).is_err() {
            return false;
        }
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        if width <= 0 || height <= 0 {
            return false;
        }
        let radius = (12.0 * scale).round().max(6.0) as i32;
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
        if region.is_invalid() {
            return false;
        }
        if SetWindowRgn(window, Some(region), true) == 0 {
            // The system owns the region only after a successful call.
            let _ = DeleteObject(HGDIOBJ(region.0));
            return false;
        }
        let policy = DWMNCRP_DISABLED;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_NCRENDERING_POLICY,
            &policy as *const _ as *const core::ffi::c_void,
            core::mem::size_of::<DWMNCRENDERINGPOLICY>() as u32,
        );
        true
    }
}

/// Current cursor position in physical screen pixels.
pub fn cursor_pos() -> Option<(i32, i32)> {
    unsafe {
        let mut point = POINT::default();
        GetCursorPos(&mut point).ok()?;
        Some((point.x, point.y))
    }
}

/// Window rectangle in physical screen pixels: (left, top, right, bottom).
pub fn window_rect(raw: isize) -> Option<(i32, i32, i32, i32)> {
    if raw == 0 {
        return None;
    }
    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(hwnd(raw), &mut rect).ok()?;
        Some((rect.left, rect.top, rect.right, rect.bottom))
    }
}

/// True while the physical left mouse button is held, even if the pointer has
/// left the window. Polling this keeps a move from sticking.
pub fn left_button_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

/// Moves the window without resizing, reordering or activating it.
pub fn move_window(raw: isize, x: i32, y: i32) {
    if raw == 0 {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd(raw),
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Moves and resizes the window without reordering or activating it.
pub fn set_window_rect(raw: isize, x: i32, y: i32, width: i32, height: i32) {
    if raw == 0 {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd(raw),
            None,
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn set_always_on_top(raw: isize, enabled: bool) {
    if raw == 0 {
        return;
    }
    unsafe {
        let insert_after = if enabled {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let _ = SetWindowPos(
            hwnd(raw),
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Plays an in-memory WAV and returns when it finishes. Call from a worker thread.
pub fn play_sound_blocking(bytes: &[u8]) {
    let flags = SND_FLAGS(SND_MEMORY.0 | SND_NODEFAULT.0);
    unsafe {
        let _ = PlaySoundW(PCWSTR(bytes.as_ptr() as *const u16), None, flags);
    }
}

pub fn open_url(url: &str) {
    let wide = HSTRING::from(url);
    unsafe {
        let _ = ShellExecuteW(
            None,
            windows::core::w!("open"),
            &wide,
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

/// Adds or removes the per-user Run entry so Windows launches TimeHUD at
/// sign-in. Failures are ignored (the app stays usable; the checkbox simply
/// does not take effect).
pub fn set_autostart(enabled: bool) {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };
    unsafe {
        let subkey = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let mut key = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut key,
        )
        .is_err()
        {
            return;
        }
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                // REG_SZ data as bytes: UTF-16 code units plus the NUL.
                let mut wide: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().collect();
                wide.push(0);
                let bytes = std::slice::from_raw_parts(
                    wide.as_ptr() as *const u8,
                    wide.len() * std::mem::size_of::<u16>(),
                );
                let _ = RegSetValueExW(key, w!("TimeHUD"), Some(0), REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(key, w!("TimeHUD"));
        }
        let _ = RegCloseKey(key);
    }
}
