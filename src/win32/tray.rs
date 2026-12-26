use crate::win32::dpi::current_dpi_percent;
use crate::win32::to_wide_null;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, DeleteObject, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
    Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CW_USEDEFAULT, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetCursorPos, GetMessageW, GetWindowLongPtrW, HICON, ICONINFO, IDI_APPLICATION, KillTimer,
    LoadIconW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, TPM_BOTTOMALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
    WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{GUID, PCWSTR};

const WM_TRAYICON: u32 = WM_APP + 1;
const WM_TRAY_SET_VISIBLE: u32 = WM_APP + 2;
const TRAY_ICON_ID: u32 = 1;
const HOVER_TIMER_ID: usize = 1;
const HOVER_OPEN_DELAY_MS: u32 = 140;
const MENU_ID_OPEN_LAUNCHER: usize = 1001;
const MENU_ID_QUIT_APP: usize = 1002;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }

    pub fn expanded(self, pad: i32) -> Self {
        Self {
            left: self.left - pad,
            top: self.top - pad,
            right: self.right + pad,
            bottom: self.bottom + pad,
        }
    }

    pub fn center_x(self) -> i32 {
        self.left + (self.right - self.left) / 2
    }
}

pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    // SAFETY: `GetCursorPos` writes the current screen cursor coordinates into `pt`.
    unsafe { GetCursorPos(&mut pt).ok()? };
    Some((pt.x, pt.y))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Hover {
        cursor_x: i32,
        cursor_y: i32,
        icon_rect: ScreenRect,
    },
    LeftClick {
        cursor_x: i32,
        cursor_y: i32,
        icon_rect: ScreenRect,
    },
    OpenLauncher,
    Quit,
}

#[derive(Debug, Clone, Copy)]
pub struct TrayWorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub dpi_scale: f32,
}

pub fn work_area_for_point(x: i32, y: i32) -> TrayWorkArea {
    let pt = POINT { x, y };
    // SAFETY: `MonitorFromPoint` accepts a value `POINT` and returns a monitor handle (or null).
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info.cbSize` is initialized to the size of `MONITORINFO`.
    let has_info = unsafe { GetMonitorInfoW(hmon, &mut info).as_bool() };

    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    // SAFETY: `GetDpiForMonitor` writes into stack-allocated `u32` pointers.
    let dpi_scale = if unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
        .is_ok()
        && dpi_x > 0
    {
        dpi_x as f32 / 96.0
    } else {
        (current_dpi_percent() as f32 / 100.0).max(1.0)
    };

    if has_info {
        TrayWorkArea {
            left: info.rcWork.left,
            top: info.rcWork.top,
            right: info.rcWork.right,
            bottom: info.rcWork.bottom,
            dpi_scale,
        }
    } else {
        TrayWorkArea {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
            dpi_scale,
        }
    }
}

pub struct TrayHandle {
    hwnd_raw: isize,
    thread: Option<JoinHandle<()>>,
}

impl TrayHandle {
    pub fn start(initially_visible: bool) -> Result<(Self, Receiver<TrayEvent>), String> {
        let (event_tx, event_rx) = mpsc::channel::<TrayEvent>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();

        let thread = thread::Builder::new()
            .name("vnl-tray".to_string())
            .spawn(move || run_tray_thread(initially_visible, event_tx, ready_tx))
            .map_err(|err| format!("トレイ監視スレッドを起動できませんでした: {err}"))?;

        let hwnd_raw = ready_rx
            .recv()
            .map_err(|_| "トレイ監視スレッドの初期化応答を受信できませんでした".to_string())??;

        Ok((
            Self {
                hwnd_raw,
                thread: Some(thread),
            },
            event_rx,
        ))
    }

    pub fn set_visible(&self, visible: bool) {
        if self.hwnd_raw == 0 {
            return;
        }
        let hwnd = HWND(self.hwnd_raw as *mut _);
        // SAFETY: `PostMessageW` posts an asynchronous message to the tray message window.
        unsafe {
            let _ = PostMessageW(
                Some(hwnd),
                WM_TRAY_SET_VISIBLE,
                WPARAM(usize::from(visible)),
                LPARAM(0),
            );
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        if self.hwnd_raw != 0 {
            let hwnd = HWND(self.hwnd_raw as *mut _);
            // SAFETY: Posting `WM_CLOSE` signals the tray window to remove its icon and exit its loop.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            self.hwnd_raw = 0;
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

struct TrayState {
    tx: Sender<TrayEvent>,
    hicon: HICON,
    owns_icon: bool,
    visible: bool,
    hover_timer_armed: bool,
    taskbar_created_msg: u32,
}

impl TrayState {
    fn add_icon(&mut self, hwnd: HWND) {
        if self.visible {
            return;
        }
        let nid = build_notify_icon_data(hwnd, self.hicon);
        // SAFETY: `nid` is properly initialized with `cbSize` and valid `hwnd`/`hicon`.
        if unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() } {
            self.visible = true;
        }
    }

    fn remove_icon(&mut self, hwnd: HWND) {
        if !self.visible {
            return;
        }
        let nid = build_notify_icon_data(hwnd, self.hicon);
        // SAFETY: `nid` identifies the previously registered icon by `hWnd` and `uID`.
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
        self.visible = false;
    }
}

fn build_notify_icon_data(hwnd: HWND, hicon: HICON) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: hicon,
        ..Default::default()
    };
    let tip = to_wide_null("Visual Novel Launcher");
    let copy_len = tip.len().min(nid.szTip.len());
    nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
    nid
}

fn run_tray_thread(
    initially_visible: bool,
    event_tx: Sender<TrayEvent>,
    ready_tx: Sender<Result<isize, String>>,
) {
    // SAFETY: Passing `None` retrieves the handle of the current executable module.
    let hinstance = match unsafe { GetModuleHandleW(None) } {
        Ok(h) => h,
        Err(err) => {
            let _ = ready_tx.send(Err(format!("モジュールハンドル取得に失敗しました: {err}")));
            return;
        }
    };

    let class_name = to_wide_null("VisualNovelLauncherTrayWindow");
    let wnd_class = WNDCLASSW {
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };

    // SAFETY: `wnd_class` holds valid static proc pointer and null-terminated class name.
    unsafe {
        let _ = RegisterClassW(&wnd_class);
    }

    let window_name = to_wide_null("Visual Novel Launcher Tray");
    // SAFETY: Creates a hidden top-level message window (not shown) to receive tray callbacks and TaskbarCreated.
    let hwnd = match unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_name.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
    } {
        Ok(h) => h,
        Err(err) => {
            let _ = ready_tx.send(Err(format!(
                "トレイ用ウィンドウを作成できませんでした: {err}"
            )));
            return;
        }
    };

    let taskbar_msg_name = to_wide_null("TaskbarCreated");
    // SAFETY: `taskbar_msg_name` is a valid null-terminated UTF-16 string.
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(PCWSTR(taskbar_msg_name.as_ptr())) };

    let (hicon, owns_icon) = create_tray_icon();
    let mut state = Box::new(TrayState {
        tx: event_tx,
        hicon,
        owns_icon,
        visible: false,
        hover_timer_armed: false,
        taskbar_created_msg,
    });

    if initially_visible {
        state.add_icon(hwnd);
    }

    let state_ptr = Box::into_raw(state);
    // SAFETY: Storing `Box::into_raw` pointer in `GWLP_USERDATA`; reclaimed in `WM_DESTROY`.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
    }

    let _ = ready_tx.send(Ok(hwnd.0 as isize));

    let mut msg = MSG::default();
    // SAFETY: Standard Win32 message loop for the thread-owned hidden window.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: `GWLP_USERDATA` was set to a `TrayState` pointer or remains 0 before initialization.
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState };

    if !state_ptr.is_null() {
        // SAFETY: `state_ptr` is valid until `WM_DESTROY` reclaims it.
        let state = unsafe { &mut *state_ptr };

        if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
            if state.visible {
                state.visible = false;
                state.add_icon(hwnd);
            }
            return LRESULT(0);
        }

        match msg {
            WM_TRAY_SET_VISIBLE => {
                if wparam.0 != 0 {
                    state.add_icon(hwnd);
                } else {
                    state.remove_icon(hwnd);
                }
                return LRESULT(0);
            }
            WM_TRAYICON => {
                let mouse_msg = (lparam.0 & 0xffff) as u32;
                if mouse_msg == WM_MOUSEMOVE {
                    if !state.hover_timer_armed {
                        // SAFETY: Arms a one-shot hover delay timer on the tray window.
                        unsafe {
                            let _ = SetTimer(Some(hwnd), HOVER_TIMER_ID, HOVER_OPEN_DELAY_MS, None);
                        }
                        state.hover_timer_armed = true;
                    }
                } else if mouse_msg == WM_LBUTTONUP {
                    cancel_hover_timer(hwnd, state);
                    let (cx, cy) = cursor_pos().unwrap_or((0, 0));
                    let icon_rect = tray_icon_rect(hwnd, cx, cy);
                    let _ = state.tx.send(TrayEvent::LeftClick {
                        cursor_x: cx,
                        cursor_y: cy,
                        icon_rect,
                    });
                } else if mouse_msg == WM_RBUTTONUP || mouse_msg == WM_CONTEXTMENU {
                    cancel_hover_timer(hwnd, state);
                    show_context_menu(hwnd, &state.tx);
                }
                return LRESULT(0);
            }
            WM_TIMER => {
                if wparam.0 == HOVER_TIMER_ID {
                    cancel_hover_timer(hwnd, state);
                    if let Some((cx, cy)) = cursor_pos() {
                        let icon_rect = tray_icon_rect(hwnd, cx, cy);
                        if icon_rect.expanded(4).contains(cx, cy) {
                            let _ = state.tx.send(TrayEvent::Hover {
                                cursor_x: cx,
                                cursor_y: cy,
                                icon_rect,
                            });
                        }
                    }
                    return LRESULT(0);
                }
            }
            WM_CLOSE => {
                cancel_hover_timer(hwnd, state);
                // SAFETY: Triggers `WM_DESTROY` for clean teardown.
                let _ = unsafe { DestroyWindow(hwnd) };
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.remove_icon(hwnd);
                if state.owns_icon && !state.hicon.is_invalid() {
                    // SAFETY: `hicon` was created by `CreateIconIndirect` and is owned by `TrayState`.
                    let _ = unsafe { DestroyIcon(state.hicon) };
                }
                // SAFETY: Clear user data and reclaim the `Box<TrayState>` allocated in `run_tray_thread`.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(state_ptr));
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            _ => {}
        }
    } else if msg == WM_DESTROY {
        // SAFETY: Exit message loop if window destroyed before state attachment.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }

    // SAFETY: Forward unhandled messages to the default Win32 window procedure.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn cancel_hover_timer(hwnd: HWND, state: &mut TrayState) {
    if state.hover_timer_armed {
        // SAFETY: Cancels the timer previously registered with `SetTimer`.
        unsafe {
            let _ = KillTimer(Some(hwnd), HOVER_TIMER_ID);
        }
        state.hover_timer_armed = false;
    }
}

fn tray_icon_rect(hwnd: HWND, fallback_x: i32, fallback_y: i32) -> ScreenRect {
    let ident = NOTIFYICONIDENTIFIER {
        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        guidItem: GUID::zeroed(),
    };
    // SAFETY: `ident` has `cbSize` set and references our registered tray icon.
    if let Ok(rect) = unsafe { Shell_NotifyIconGetRect(&ident) }
        && rect.right > rect.left
        && rect.bottom > rect.top
    {
        return ScreenRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        };
    }
    ScreenRect {
        left: fallback_x - 16,
        top: fallback_y - 16,
        right: fallback_x + 16,
        bottom: fallback_y + 16,
    }
}

fn show_context_menu(hwnd: HWND, tx: &Sender<TrayEvent>) {
    // SAFETY: Creates a temporary Win32 popup menu destroyed before returning.
    let Ok(hmenu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };

    let open_label = to_wide_null("ランチャーを開く");
    let quit_label = to_wide_null("アプリを終了");

    // SAFETY: All label pointers are valid null-terminated UTF-16 buffers for the call duration.
    unsafe {
        let _ = AppendMenuW(
            hmenu,
            MF_STRING,
            MENU_ID_OPEN_LAUNCHER,
            PCWSTR(open_label.as_ptr()),
        );
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            hmenu,
            MF_STRING,
            MENU_ID_QUIT_APP,
            PCWSTR(quit_label.as_ptr()),
        );

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(hmenu);

        match cmd.0 as usize {
            MENU_ID_OPEN_LAUNCHER => {
                let _ = tx.send(TrayEvent::OpenLauncher);
            }
            MENU_ID_QUIT_APP => {
                let _ = tx.send(TrayEvent::Quit);
            }
            _ => {}
        }
    }
}

fn create_tray_icon() -> (HICON, bool) {
    const SIZE: usize = 32;
    let mut pixels = vec![0u8; SIZE * SIZE * 4]; // BGRA
    let mut mask = [0u8; (SIZE / 8) * SIZE];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let in_rounded_rect = is_inside_rounded_rect(x as f32 + 0.5, y as f32 + 0.5, 32.0, 7.0);
            if !in_rounded_rect {
                // Monochrome AND mask: 1 = transparent
                mask[y * (SIZE / 8) + (x / 8)] |= 1u8 << (7 - (x % 8));
                continue;
            }
            let is_v = is_inside_v_glyph(x as f32 + 0.5, y as f32 + 0.5);
            let idx = (y * SIZE + x) * 4;
            if is_v {
                // White glyph
                pixels[idx] = 0xff;
                pixels[idx + 1] = 0xff;
                pixels[idx + 2] = 0xff;
                pixels[idx + 3] = 0xff;
            } else {
                // Accent blue (#4f8ef7 -> BGRA: f7, 8e, 4f, ff)
                pixels[idx] = 0xf7;
                pixels[idx + 1] = 0x8e;
                pixels[idx + 2] = 0x4f;
                pixels[idx + 3] = 0xff;
            }
        }
    }

    // SAFETY: `pixels` and `mask` match the 32x32 32-bpp color and 1-bpp mask layouts.
    let color_bmp = unsafe {
        CreateBitmap(
            SIZE as i32,
            SIZE as i32,
            1,
            32,
            Some(pixels.as_ptr().cast()),
        )
    };
    // SAFETY: `mask` matches a 32x32 1-bpp monochrome bitmap.
    let mask_bmp =
        unsafe { CreateBitmap(SIZE as i32, SIZE as i32, 1, 1, Some(mask.as_ptr().cast())) };

    let icon_info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };

    // SAFETY: `CreateIconIndirect` copies the bitmap data; both bitmaps are deleted immediately after.
    let created = unsafe { CreateIconIndirect(&icon_info) };
    // SAFETY: Deleting temporary GDI bitmaps created above.
    unsafe {
        if !color_bmp.is_invalid() {
            let _ = DeleteObject(color_bmp.into());
        }
        if !mask_bmp.is_invalid() {
            let _ = DeleteObject(mask_bmp.into());
        }
    }

    if let Ok(hicon) = created
        && !hicon.is_invalid()
    {
        return (hicon, true);
    }

    // SAFETY: Fallback to the standard system application icon (shared, must not be destroyed).
    let fallback = unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() };
    (fallback, false)
}

fn is_inside_rounded_rect(x: f32, y: f32, size: f32, radius: f32) -> bool {
    let margin = 1.0;
    let min = margin;
    let max = size - margin;
    if x < min || x > max || y < min || y > max {
        return false;
    }
    let cx = if x < min + radius {
        min + radius
    } else if x > max - radius {
        max - radius
    } else {
        return true;
    };
    let cy = if y < min + radius {
        min + radius
    } else if y > max - radius {
        max - radius
    } else {
        return true;
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
}

fn is_inside_v_glyph(x: f32, y: f32) -> bool {
    if !(8.0..=24.5).contains(&y) {
        return false;
    }
    let t = (y - 8.0) / 16.5;
    let left_center = 9.0 + t * 7.0;
    let right_center = 23.0 - t * 7.0;
    let half_stroke = 2.0;
    (x - left_center).abs() <= half_stroke || (x - right_center).abs() <= half_stroke
}
