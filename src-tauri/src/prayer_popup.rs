//! Native Windows prayer alert. The WebView does not participate in displaying it.

use crate::commands::{self, ActiveAlertPayload, AppState};
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Manager};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetMonitorInfoW, GetSysColorBrush, MonitorFromWindow, COLOR_WINDOW,
    HFONT, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("NanoPrayer.NativePrayerAlert");
const DISMISS: u16 = 1;
const PRAYED: u16 = 2;
const EXPIRY_TIMER: usize = 1;
const EXPIRY_MS: u32 = 60_000;
static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();

#[derive(Default)]
pub struct PopupState(AtomicIsize);

impl PopupState {
    fn window(&self) -> HWND {
        HWND(self.0.load(Ordering::Relaxed) as *mut c_void)
    }
}

struct PopupData {
    app: AppHandle,
    alert: Arc<ActiveAlertPayload>,
    heading_font: HFONT,
    body_font: HFONT,
}

impl Drop for PopupData {
    fn drop(&mut self) {
        for font in [self.heading_font, self.body_font] {
            if !font.is_invalid() {
                // The controls are gone before the owning window releases its fonts.
                let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
            }
        }
    }
}

pub fn show(app: &AppHandle, alert: Arc<ActiveAlertPayload>) {
    let handle = app.clone();
    let requested = Arc::clone(&alert);
    if let Err(error) = app.run_on_main_thread(move || {
        let current = handle
            .state::<AppState>()
            .active_alert
            .lock()
            .is_ok_and(|active| {
                active
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &requested))
            });
        if current {
            match open(&handle, Arc::clone(&requested)) {
                Ok(true) => {}
                Ok(false) => send_fallback(&handle, &requested),
                Err(error) => {
                    tracing::warn!("Could not display native prayer alert: {error}");
                    send_fallback(&handle, &requested);
                }
            }
        }
    }) {
        tracing::warn!("Could not schedule native prayer alert: {error}");
        send_fallback(app, &alert);
    }
}

fn send_fallback(app: &AppHandle, alert: &ActiveAlertPayload) {
    if let Err(error) =
        commands::send_notification(app.clone(), alert.title.clone(), alert.body.clone())
    {
        tracing::warn!("Could not send Windows prayer notification: {error}");
    }
}

pub fn close(app: &AppHandle, alert: Arc<ActiveAlertPayload>) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || {
        let hwnd = handle.state::<PopupState>().window();
        // This closure and the popup's window procedure run on the same UI thread.
        unsafe {
            if popup_data(hwnd)
                .as_ref()
                .is_some_and(|data| Arc::ptr_eq(&data.alert, &alert))
            {
                let _ = DestroyWindow(hwnd);
            }
        }
    }) {
        tracing::warn!("Could not close native prayer alert: {error}");
    }
}

#[derive(Clone, Copy)]
struct Desktop {
    foreground: HWND,
    work_area: RECT,
    dpi: u32,
}

fn covers_monitor(window: RECT, monitor: RECT) -> bool {
    const TOLERANCE: i32 = 2;
    window.left <= monitor.left + TOLERANCE
        && window.top <= monitor.top + TOLERANCE
        && window.right >= monitor.right - TOLERANCE
        && window.bottom >= monitor.bottom - TOLERANCE
}

fn desktop_for_popup() -> Option<Desktop> {
    // Check Direct3D exclusive fullscreen through the shell and detect borderless
    // fullscreen from the foreground window's visible bounds on its own monitor.
    // The shell's generic busy state can also come from a background window.
    unsafe {
        if SHQueryUserNotificationState().is_ok_and(|state| {
            matches!(
                state,
                QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_NOT_PRESENT
            )
        }) {
            return None;
        }
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() {
            return None;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        if foreground != GetShellWindow() {
            let mut bounds = RECT::default();
            if DwmGetWindowAttribute(
                foreground,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&mut bounds as *mut RECT).cast(),
                size_of::<RECT>() as u32,
            )
            .is_err()
            {
                GetWindowRect(foreground, &mut bounds).ok()?;
            }
            if covers_monitor(bounds, info.rcMonitor) {
                return None;
            }
        }
        Some(Desktop {
            foreground,
            work_area: info.rcWork,
            dpi: GetDpiForWindow(foreground).max(96),
        })
    }
}

fn open(app: &AppHandle, alert: Arc<ActiveAlertPayload>) -> Result<bool, String> {
    let state = app.state::<PopupState>();
    // All HWND access is on the Tauri UI thread. Closing a previous surface here
    // leaves no popup behind when another reminder arrives during a game.
    unsafe {
        let previous = state.window();
        if !previous.0.is_null() {
            DestroyWindow(previous).map_err(|error| error.to_string())?;
        }
        let Some(desktop) = desktop_for_popup() else {
            return Ok(false);
        };
        let instance = HINSTANCE(GetModuleHandleW(None).map_err(|error| error.to_string())?.0);
        REGISTERED
            .get_or_init(|| register(instance))
            .as_ref()
            .map_err(Clone::clone)?;
        let px = |value: i32| (value * desktop.dpi as i32 + 48) / 96;
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let ex_style = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let mut rect = RECT {
            right: px(350),
            bottom: px(136),
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut rect, style, false, ex_style, desktop.dpi)
            .map_err(|error| error.to_string())?;
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let x = (desktop.work_area.right - width - px(16)).max(desktop.work_area.left);
        let y = (desktop.work_area.bottom - height - px(16)).max(desktop.work_area.top);
        let mut data = Some(PopupData {
            app: app.clone(),
            alert: Arc::clone(&alert),
            heading_font: make_font(px(19), 600),
            body_font: make_font(px(15), 400),
        });
        let hwnd = CreateWindowExW(
            ex_style,
            CLASS,
            w!("NanoPrayer"),
            style,
            x,
            y,
            width,
            height,
            HWND::default(),
            HMENU::default(),
            instance,
            Some((&mut data as *mut Option<PopupData>).cast()),
        )
        .map_err(|error| error.to_string())?;
        state.0.store(hwnd.0 as isize, Ordering::Relaxed);
        let result = populate(hwnd, instance, &alert, px).and_then(|()| {
            // Window creation can take long enough for the foreground to change.
            // Recheck before making it visible and never put it in the topmost band.
            if !desktop_for_popup().is_some_and(|now| now.foreground == desktop.foreground) {
                return Ok(false);
            }
            if SetTimer(hwnd, EXPIRY_TIMER, EXPIRY_MS, None) == 0 {
                return Err(windows::core::Error::from_win32());
            }
            SetWindowPos(
                hwnd,
                HWND_TOP,
                x,
                y,
                width,
                height,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )?;
            Ok(true)
        });
        if !matches!(result, Ok(true)) {
            let _ = DestroyWindow(hwnd);
        }
        result.map_err(|error| error.to_string())
    }
}

unsafe fn register(instance: HINSTANCE) -> Result<(), String> {
    let window_class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        hbrBackground: GetSysColorBrush(COLOR_WINDOW),
        lpszClassName: CLASS,
        ..Default::default()
    };
    if RegisterClassW(&window_class) == 0 {
        return Err(windows::core::Error::from_win32().to_string());
    }
    Ok(())
}

unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        0,
        0,
        w!("Segoe UI"),
    )
}

unsafe fn populate(
    hwnd: HWND,
    instance: HINSTANCE,
    alert: &ActiveAlertPayload,
    px: impl Fn(i32) -> i32,
) -> windows::core::Result<()> {
    let data = &*popup_data(hwnd);
    let controls = [
        (
            w!("STATIC"),
            HSTRING::from(&alert.title),
            0,
            16,
            12,
            318,
            25,
            data.heading_font,
        ),
        (
            w!("STATIC"),
            HSTRING::from(&alert.body),
            0,
            16,
            42,
            318,
            42,
            data.body_font,
        ),
        (
            w!("BUTTON"),
            HSTRING::from("Dismiss"),
            DISMISS,
            126,
            94,
            98,
            30,
            data.body_font,
        ),
        (
            w!("BUTTON"),
            HSTRING::from("I Prayed"),
            PRAYED,
            236,
            94,
            98,
            30,
            data.body_font,
        ),
    ];
    for (class, text, id, x, y, width, height, font) in controls {
        let child = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            &text,
            WS_CHILD | WS_VISIBLE,
            px(x),
            px(y),
            px(width),
            px(height),
            hwnd,
            HMENU(usize::from(id) as *mut c_void),
            instance,
            None,
        )?;
        if !font.is_invalid() {
            SendMessageW(child, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0));
        }
    }
    Ok(())
}

unsafe fn popup_data(hwnd: HWND) -> *mut PopupData {
    if hwnd.0.is_null() {
        return std::ptr::null_mut();
    }
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupData
}

unsafe fn take_action(hwnd: HWND, prayed: bool) {
    let Some(data) = popup_data(hwnd).as_ref() else {
        return;
    };
    let app = data.app.clone();
    let alert = Arc::clone(&data.alert);
    let _ = DestroyWindow(hwnd);
    tauri::async_runtime::spawn_blocking(move || {
        let result = if prayed {
            commands::complete_prayer(&app, &alert.prayer, Some(&alert))
        } else {
            commands::clear_active_alert(&app, Some(&alert))
        };
        if let Err(error) = result {
            tracing::warn!("Native prayer alert action failed: {error}");
        }
    });
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCCREATE => {
            let init = &*(lparam.0 as *const CREATESTRUCTW);
            let pending = &mut *(init.lpCreateParams as *mut Option<PopupData>);
            let Some(data) = pending.take() else {
                return LRESULT(0);
            };
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(Box::new(data)) as isize);
            LRESULT(1)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_COMMAND if lparam.0 != 0 && (wparam.0 >> 16) == BN_CLICKED as usize => {
            match (wparam.0 & 0xffff) as u16 {
                DISMISS => take_action(hwnd, false),
                PRAYED => take_action(hwnd, true),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            take_action(hwnd, false);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == EXPIRY_TIMER => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let data = popup_data(hwnd);
            if !data.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let data = Box::from_raw(data);
                let _ = data.app.state::<PopupState>().0.compare_exchange(
                    hwnd.0 as isize,
                    0,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppresses_monitor_filling_windows_on_primary_and_secondary_displays() {
        let primary = RECT {
            right: 1920,
            bottom: 1080,
            ..Default::default()
        };
        let secondary = RECT {
            left: -2560,
            top: -200,
            right: 0,
            bottom: 1240,
        };
        assert!(covers_monitor(primary, primary));
        assert!(covers_monitor(
            RECT {
                right: 1919,
                bottom: 1079,
                ..primary
            },
            primary
        ));
        assert!(covers_monitor(secondary, secondary));
        assert!(!covers_monitor(
            RECT {
                bottom: 1200,
                ..secondary
            },
            secondary
        ));
        assert!(!covers_monitor(
            RECT {
                right: 1400,
                ..primary
            },
            primary
        ));
    }
}
