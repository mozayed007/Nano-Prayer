//! Native Windows prayer card. Displaying it does not start or wake a WebView.

use crate::commands::{self, AppState};
use crate::prayer_alert::{self, ActiveAlert, AlertAction, AlertKind, DISPLAY_SECONDS};
use chrono::Utc;
use nano_pray_core::config::Theme;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Manager};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("NanoPrayer.NativePrayerAlert");
const CARD_WIDTH: i32 = 384;
const CARD_HEIGHT: i32 = 162;
const CLOSE: u16 = 1;
const PRAYED: u16 = 2;
const DISMISS: u16 = 3;
const REMIND: u16 = 4;
const EXPIRY_TIMER: usize = 1;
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
    alert: Arc<ActiveAlert>,
    palette: Palette,
    rtl: bool,
    dpi: u32,
    heading: HFONT,
    body: HFONT,
    button: HFONT,
}

struct ButtonData {
    original_proc: isize,
    id: u16,
    pointer: isize,
}

impl PopupData {
    fn px(&self, value: i32) -> i32 {
        (value * self.dpi as i32 + 48) / 96
    }

    fn rect(&self, x: i32, y: i32, width: i32, height: i32) -> RECT {
        let x = if self.rtl { CARD_WIDTH - x - width } else { x };
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + width),
            bottom: self.px(y + height),
        }
    }
}

impl Drop for PopupData {
    fn drop(&mut self) {
        for font in [self.heading, self.body, self.button] {
            if !font.is_invalid() {
                let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    surface: u32,
    border: u32,
    foreground: u32,
    muted: u32,
    accent: u32,
    accent_fill: u32,
    accent_border: u32,
}

fn mix(base: u32, tint: u32, percent: u32) -> u32 {
    [0, 8, 16].into_iter().fold(0, |result, shift| {
        let base = (base >> shift) & 255;
        let tint = (tint >> shift) & 255;
        let channel = (base * (100 - percent) + tint * percent + 50) / 100;
        result | (channel << shift)
    })
}

impl Palette {
    // Match the app's surface and accent tokens in app.css.
    fn new(light: bool, accent: &str) -> Self {
        let source = accent
            .strip_prefix('#')
            .filter(|value| value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .and_then(|value| u32::from_str_radix(value, 16).ok())
            .unwrap_or(0x7891df);
        let (surface, border, foreground, muted, hairline, base, source_percent) = if light {
            (
                0xfafbfb, 0xd9dbe3, 0x182033, 0x515e75, 0xdcdee6, 0x111629, 36,
            )
        } else {
            (
                0x1b2937, 0x374858, 0xeef1f8, 0xaeb8ce, 0x374858, 0xf4f6ff, 38,
            )
        };
        let accent = mix(base, source, source_percent);
        Self {
            surface,
            border,
            foreground,
            muted,
            accent,
            accent_fill: mix(surface, source, 14),
            accent_border: mix(hairline, accent, 34),
        }
    }
}

fn color(rgb: u32) -> COLORREF {
    COLORREF(((rgb & 0xff) << 16) | (rgb & 0xff00) | (rgb >> 16))
}

pub fn show(app: &AppHandle, alert: Arc<ActiveAlert>) {
    let handle = app.clone();
    let requested = Arc::clone(&alert);
    if let Err(error) = app.run_on_main_thread(move || {
        let current = handle
            .state::<AppState>()
            .alerts
            .lock()
            .is_ok_and(|alerts| {
                alerts
                    .active(Utc::now())
                    .is_some_and(|active| active.id == requested.id)
            });
        if !current {
            return;
        }
        match open(&handle, Arc::clone(&requested)) {
            Ok(true) => {}
            Ok(false) => send_fallback(&handle, &requested),
            Err(error) => {
                tracing::warn!("Could not display native prayer alert: {error}");
                send_fallback(&handle, &requested);
            }
        }
    }) {
        tracing::warn!("Could not schedule native prayer alert: {error}");
        send_fallback(app, &alert);
    }
}

fn send_fallback(app: &AppHandle, alert: &ActiveAlert) {
    if let Err(error) =
        commands::send_notification(app.clone(), alert.title.clone(), alert.body.clone())
    {
        tracing::warn!("Could not send Windows prayer notification: {error}");
    }
}

pub fn close(app: &AppHandle, id: u64) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || unsafe {
        let hwnd = handle.state::<PopupState>().window();
        if popup_data(hwnd)
            .as_ref()
            .is_some_and(|data| data.alert.id == id)
        {
            let _ = DestroyWindow(hwnd);
        }
    }) {
        tracing::warn!("Could not close native prayer alert: {error}");
    }
}

pub fn hide_for_main(app: &AppHandle) {
    // Called by Tauri's main-window focus handler on the UI thread.
    let hwnd = app.state::<PopupState>().window();
    if !hwnd.0.is_null() {
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

struct SecondaryMonitor {
    foreground: HMONITOR,
    available: HMONITOR,
}

unsafe extern "system" fn select_secondary(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let selection = &mut *(data.0 as *mut SecondaryMonitor);
    if monitor != selection.foreground {
        selection.available = monitor;
        return false.into();
    }
    true.into()
}

unsafe fn popup_work_area() -> Option<RECT> {
    let state = SHQueryUserNotificationState().ok();
    if matches!(state, Some(QUNS_NOT_PRESENT | QUNS_PRESENTATION_MODE)) {
        return None;
    }
    let foreground = GetForegroundWindow();
    let mut monitor = if foreground.0.is_null() {
        MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
    } else {
        MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST)
    };
    if state == Some(QUNS_RUNNING_D3D_FULL_SCREEN) {
        let mut selection = SecondaryMonitor {
            foreground: monitor,
            available: HMONITOR::default(),
        };
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(select_secondary),
            LPARAM((&mut selection as *mut SecondaryMonitor) as isize),
        );
        monitor = selection.available;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(monitor, &mut info)
        .as_bool()
        .then_some(info.rcWork)
}

fn appearance(app: &AppHandle, main: Option<&tauri::WebviewWindow>) -> (Palette, bool) {
    let state = app.state::<AppState>();
    let appearance = state
        .config
        .lock()
        .map(|config| config.appearance.clone())
        .unwrap_or_default();
    let light = match appearance.theme {
        Theme::Light => true,
        Theme::Dark => false,
        Theme::System => main.and_then(|window| window.theme().ok()) == Some(tauri::Theme::Light),
    };
    let rtl = matches!(appearance.language.as_str(), "ar" | "fa" | "ur");
    (Palette::new(light, &appearance.accent_color), rtl)
}

fn open(app: &AppHandle, alert: Arc<ActiveAlert>) -> Result<bool, String> {
    let state = app.state::<PopupState>();
    let main = app.get_webview_window("main");
    let main_foreground = || {
        main.as_ref()
            .and_then(|window| window.hwnd().ok())
            .is_some_and(|hwnd| hwnd.0 == unsafe { GetForegroundWindow() }.0)
    };
    unsafe {
        let previous = state.window();
        if !previous.0.is_null() {
            DestroyWindow(previous).map_err(|error| error.to_string())?;
        }
        if main_foreground() {
            return Ok(true);
        }
        let Some(work) = popup_work_area() else {
            return Ok(false);
        };
        let instance = HINSTANCE(GetModuleHandleW(None).map_err(|error| error.to_string())?.0);
        REGISTERED
            .get_or_init(|| register(instance))
            .as_ref()
            .map_err(Clone::clone)?;

        let (palette, rtl) = appearance(app, main.as_ref());
        let mut data = Some(PopupData {
            app: app.clone(),
            alert,
            palette,
            rtl,
            dpi: 96,
            heading: HFONT::default(),
            body: HFONT::default(),
            button: HFONT::default(),
        });
        // Create on the destination monitor before querying the card's own DPI.
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            CLASS,
            w!("NanoPrayer"),
            WS_POPUP | WS_CLIPCHILDREN,
            work.left,
            work.top,
            1,
            1,
            HWND::default(),
            HMENU::default(),
            instance,
            Some((&mut data as *mut Option<PopupData>).cast()),
        )
        .map_err(|error| error.to_string())?;
        state.0.store(hwnd.0 as isize, Ordering::Relaxed);
        let result = (|| -> windows::core::Result<bool> {
            let dpi = GetDpiForWindow(hwnd).max(96);
            {
                let data = &mut *popup_data(hwnd);
                data.dpi = dpi;
                data.heading = make_font(data.px(18), 700);
                data.body = make_font(data.px(14), 400);
                data.button = make_font(data.px(14), 600);
            }
            let data = &*popup_data(hwnd);
            let width = data.px(CARD_WIDTH);
            let height = data.px(CARD_HEIGHT);
            let margin = data.px(16);
            let x = if data.rtl {
                work.left + margin
            } else {
                (work.right - width - margin).max(work.left)
            };
            let y = (work.bottom - height - margin).max(work.top);

            populate(hwnd, instance, data)?;
            let rounded = CreateRoundRectRgn(0, 0, width + 1, height + 1, data.px(32), data.px(32));
            if !rounded.is_invalid() && SetWindowRgn(hwnd, rounded, false) == 0 {
                let _ = DeleteObject(HGDIOBJ(rounded.0));
            }

            if main_foreground() {
                return Ok(false);
            }
            let remaining = (data.alert.display_until - Utc::now())
                .num_milliseconds()
                .min(DISPLAY_SECONDS * 1_000);
            if remaining <= 0 {
                return Ok(false);
            }
            if SetTimer(hwnd, EXPIRY_TIMER, remaining as u32, None) == 0 {
                return Err(windows::core::Error::from_win32());
            }
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )?;
            Ok(true)
        })();
        if matches!(result, Ok(false)) {
            let _ = DestroyWindow(hwnd);
            // The in-app card handles a focus change while the native one was being prepared.
            return Ok(true);
        }
        if result.is_err() {
            let _ = DestroyWindow(hwnd);
        }
        result.map_err(|error| error.to_string())
    }
}

unsafe fn register(instance: HINSTANCE) -> Result<(), String> {
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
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
        5,
        0,
        w!("Segoe UI"),
    )
}

fn button_label(id: u16, kind: AlertKind) -> &'static str {
    match id {
        CLOSE => "Dismiss alert",
        PRAYED => "I Prayed",
        DISMISS if kind == AlertKind::OnTime => "Stop & Dismiss",
        DISMISS => "Dismiss",
        REMIND => "Remind in 5 min",
        _ => "",
    }
}

unsafe fn populate(hwnd: HWND, instance: HINSTANCE, data: &PopupData) -> windows::core::Result<()> {
    let ids: &[u16] = if data.alert.can_remind {
        &[PRAYED, DISMISS, REMIND]
    } else {
        &[PRAYED, DISMISS]
    };
    let gap = 8;
    let usable = CARD_WIDTH - 40;
    let width = (usable - gap * (ids.len() as i32 - 1)) / ids.len() as i32;
    let last_x = CARD_WIDTH - 20;
    let buttons = ids.iter().enumerate().map(|(index, &id)| {
        let x = 20 + index as i32 * (width + gap);
        let width = if index == ids.len() - 1 {
            last_x - x
        } else {
            width
        };
        (id, data.rect(x, 100, width, 42))
    });
    for (id, bounds) in buttons.chain([(CLOSE, data.rect(342, 12, 30, 30))]) {
        let button = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            &HSTRING::from(button_label(id, data.alert.alert_type)),
            WS_CHILD | WS_VISIBLE,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            hwnd,
            HMENU(usize::from(id) as *mut c_void),
            instance,
            None,
        )?;
        let original_proc =
            SetWindowLongPtrW(button, GWLP_WNDPROC, button_proc as *const () as isize);
        if original_proc == 0 {
            return Err(windows::core::Error::from_win32());
        }
        let state = Box::new(ButtonData {
            original_proc,
            id,
            pointer: 0,
        });
        SetWindowLongPtrW(button, GWLP_USERDATA, Box::into_raw(state) as isize);
    }
    Ok(())
}

unsafe fn rounded_rect(dc: HDC, rect: RECT, radius: i32, fill: u32, border: u32) {
    let brush = CreateSolidBrush(color(fill));
    let pen = CreatePen(PS_SOLID, 1, color(border));
    let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
    let _ = RoundRect(
        dc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius * 2,
        radius * 2,
    );
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn draw_text(
    dc: HDC,
    label: &str,
    mut rect: RECT,
    font: HFONT,
    rgb: u32,
    flags: DRAW_TEXT_FORMAT,
) {
    let mut words: Vec<u16> = label.encode_utf16().collect();
    let old = SelectObject(dc, HGDIOBJ(font.0));
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, color(rgb));
    DrawTextW(dc, &mut words, &mut rect, flags | DT_NOPREFIX);
    SelectObject(dc, old);
}

unsafe fn draw_icon(dc: HDC, data: &PopupData, tile: RECT) {
    let pen = CreatePen(PS_SOLID, data.px(2), color(data.palette.accent));
    let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    let point = |x, y| POINT {
        x: tile.left + data.px(15 + x),
        y: tile.top + data.px(15 + y),
    };
    let points =
        |coords: &[(i32, i32)]| coords.iter().map(|&(x, y)| point(x, y)).collect::<Vec<_>>();
    let line = |coords: &[(i32, i32)]| {
        let _ = Polyline(dc, &points(coords));
    };
    let curve = |coords: &[(i32, i32)]| {
        let _ = PolyBezier(dc, &points(coords));
    };
    match data.alert.alert_type {
        AlertKind::Before => {
            line(&[(4, 18), (22, 18), (19, 14), (19, 10)]);
            line(&[(4, 18), (7, 14), (7, 10)]);
            curve(&[(7, 10), (7, 2), (19, 2), (19, 10)]);
            curve(&[(11, 21), (11, 24), (15, 24), (15, 21)]);
        }
        AlertKind::OnTime => {
            line(&[(5, 12), (21, 12), (21, 22), (5, 22), (5, 12)]);
            line(&[(5, 16), (21, 16)]);
            line(&[(3, 22), (23, 22)]);
            curve(&[
                (9, 12),
                (9, 9),
                (10, 7),
                (13, 5),
                (16, 7),
                (17, 9),
                (17, 12),
            ]);
        }
        AlertKind::After | AlertKind::Repeat => {
            let first = point(4, 4);
            let last = point(23, 23);
            let _ = Ellipse(dc, first.x, first.y, last.x, last.y);
            line(&[(13, 8), (13, 13), (18, 16)]);
        }
    }
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn paint_card(hwnd: HWND, data: &PopupData) {
    let mut paint = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut paint);
    let palette = data.palette;
    rounded_rect(
        dc,
        data.rect(0, 0, CARD_WIDTH, CARD_HEIGHT),
        data.px(16),
        palette.surface,
        palette.border,
    );
    let tile = data.rect(20, 20, 56, 56);
    rounded_rect(
        dc,
        tile,
        data.px(16),
        palette.accent_fill,
        palette.accent_border,
    );
    draw_icon(dc, data, tile);
    let align = if data.rtl { DT_RIGHT } else { DT_LEFT };
    draw_text(
        dc,
        &data.alert.title,
        data.rect(92, 23, 245, 26),
        data.heading,
        palette.foreground,
        align | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_text(
        dc,
        &data.alert.body,
        data.rect(92, 50, 245, 48),
        data.body,
        palette.muted,
        align | DT_WORDBREAK | DT_END_ELLIPSIS,
    );
    let _ = EndPaint(hwnd, &paint);
}

unsafe fn paint_button(hwnd: HWND, data: &PopupData, id: u16, pointer: isize) {
    let mut paint = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut paint);
    let mut rect = RECT::default();
    let _ = GetClientRect(hwnd, &mut rect);
    let palette = data.palette;
    let highlighted = pointer != 0;
    let (fill, border, text) = match id {
        CLOSE => {
            let fill = if highlighted {
                mix(palette.surface, palette.foreground, 10)
            } else {
                palette.surface
            };
            (fill, fill, palette.muted)
        }
        REMIND => {
            let fill = if highlighted {
                mix(palette.accent_fill, palette.accent, 14)
            } else {
                palette.accent_fill
            };
            (fill, palette.accent_border, palette.accent)
        }
        _ => {
            let tint = match id {
                PRAYED => 0x10b981,
                DISMISS if data.alert.alert_type == AlertKind::OnTime => 0xef4444,
                _ => palette.foreground,
            };
            let border = if tint == palette.foreground {
                palette.border
            } else {
                mix(palette.surface, tint, 40)
            };
            (
                mix(palette.surface, tint, if highlighted { 25 } else { 15 }),
                border,
                palette.foreground,
            )
        }
    };
    let background = CreateSolidBrush(color(palette.surface));
    let _ = FillRect(dc, &rect, background);
    let _ = DeleteObject(HGDIOBJ(background.0));
    rounded_rect(
        dc,
        rect,
        data.px(if id == CLOSE { 8 } else { 12 }),
        fill,
        border,
    );
    let label = if id == CLOSE {
        "✕"
    } else {
        button_label(id, data.alert.alert_type)
    };
    draw_text(
        dc,
        label,
        rect,
        data.button,
        text,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    let _ = EndPaint(hwnd, &paint);
}

unsafe fn popup_data(hwnd: HWND) -> *mut PopupData {
    if hwnd.0.is_null() {
        return std::ptr::null_mut();
    }
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupData
}

unsafe fn take_action(hwnd: HWND, action: AlertAction) {
    let Some(data) = popup_data(hwnd).as_ref() else {
        return;
    };
    let app = data.app.clone();
    let id = data.alert.id;
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = prayer_alert::respond(&app, id, action) {
            tracing::warn!("Native prayer alert action failed: {error}");
        }
    });
}

unsafe extern "system" fn button_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ButtonData;
    let Some(state_ref) = state.as_ref() else {
        return DefWindowProcW(hwnd, message, wparam, lparam);
    };
    let original_proc = state_ref.original_proc;
    match message {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            if let Some(data) = GetParent(hwnd)
                .ok()
                .and_then(|parent| popup_data(parent).as_ref())
            {
                paint_button(hwnd, data, state_ref.id, state_ref.pointer);
                return LRESULT(0);
            }
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_MOUSELEAVE
        | WM_CANCELMODE | BM_CLICK => {
            // The standard button mouse procedure can set focus. Handle the click while keeping
            // the native button's name and role available to Windows accessibility clients.
            let pointer = state_ref.pointer;
            let id = state_ref.id;
            let next = match message {
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => 2,
                WM_MOUSELEAVE | WM_CANCELMODE | BM_CLICK => 0,
                WM_LBUTTONUP => 1,
                _ => pointer.max(1),
            };
            if pointer == 0 && next != 0 {
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                });
            }
            if pointer != next {
                (*state).pointer = next;
                let _ = InvalidateRect(hwnd, None, false);
            }
            if message == BM_CLICK || (message == WM_LBUTTONUP && pointer == 2) {
                if let Ok(parent) = GetParent(hwnd) {
                    SendMessageW(
                        parent,
                        WM_COMMAND,
                        WPARAM(usize::from(id)),
                        LPARAM(hwnd.0 as isize),
                    );
                }
            }
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, original_proc);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(state));
        }
        _ => {}
    }
    let original_proc = std::mem::transmute::<isize, WNDPROC>(original_proc);
    CallWindowProcW(original_proc, hwnd, message, wparam, lparam)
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
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if let Some(data) = popup_data(hwnd).as_ref() {
                paint_card(hwnd, data);
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_COMMAND if lparam.0 != 0 && (wparam.0 >> 16) == BN_CLICKED as usize => {
            match (wparam.0 & 0xffff) as u16 {
                CLOSE | DISMISS => take_action(hwnd, AlertAction::Dismiss),
                PRAYED => take_action(hwnd, AlertAction::Prayed),
                REMIND => take_action(hwnd, AlertAction::Remind),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            take_action(hwnd, AlertAction::Dismiss);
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
