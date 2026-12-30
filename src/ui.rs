// Native Windows chrome. No WebView for controls, empty tabs or menus.
use crate::desktop::App;
pub use gio::scene::Hit;
use gio::scene::{self, Box2, Frame, Mark, Row, palette};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Graphics::{Dwm::*, GdiPlus as gp};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::EM_SETSEL, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
// Preserve WS_CAPTION and WS_THICKFRAME so Windows owns sizing, snapping and shadows.
// No pointer into App is retained by the subclass.
pub fn animations_enabled() -> bool {
    let mut enabled = 0i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        ) != 0
            && enabled != 0
    }
}
pub const FRAME_ACTIVITY: u32 = WM_APP + 0x4a4;
const FRAME_PROFILE: u32 = WM_APP + 0x4a7;
const PROFILE_WATCHER: *const u16 = windows_sys::core::w!("HasakiBrowser.Profile.1");
pub enum FrameChange {
    SystemTheme,
    Profile,
    TabRelease(i32, i32),
    CaptureLost,
    Geometry,
}
type FrameListener = Box<dyn Fn(FrameChange)>;
thread_local! {
    static FRAME_LISTENER: std::cell::OnceCell<FrameListener> = const { std::cell::OnceCell::new() };
    static GEOMETRY_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static BUTTON_POINT: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

pub fn geometry_received() {
    GEOMETRY_PENDING.set(false);
}
pub fn button_point(scale: f64) -> Option<(i32, i32)> {
    let dip = |v| (v as f64 / scale).round() as i32;
    BUTTON_POINT.take().map(|(x, y)| (dip(x), dip(y)))
}

/// Send no user data. Each window checks its own label and history-clear marker.
pub fn notify_profile_windows(owner: HWND) {
    unsafe extern "system" fn notify(hwnd: HWND, owner: LPARAM) -> i32 {
        unsafe {
            if hwnd as isize != owner && GetPropW(hwnd, PROFILE_WATCHER) == hwnd {
                PostMessageW(hwnd, FRAME_PROFILE, 0, 0);
            }
        }
        1
    }
    unsafe {
        EnumWindows(Some(notify), owner as isize);
    }
}
unsafe extern "system" fn title_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    caption_start: usize,
) -> LRESULT {
    unsafe {
        match msg {
            // Tao's MouseInput carries no position. Use the actual press point
            // even if a move was coalesced or focus changed since the last hover.
            WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN => {
                BUTTON_POINT.set(Some((l as i16 as i32, (l >> 16) as i16 as i32)));
            }
            // Queue the drop before Tao releases the mouse. ReleaseCapture
            // synchronously sends WM_CAPTURECHANGED, also on a normal drop.
            WM_LBUTTONUP | WM_CANCELMODE | WM_CAPTURECHANGED
                if msg != WM_CAPTURECHANGED || l as HWND != hwnd =>
            {
                FRAME_LISTENER.with(|slot| {
                    if let Some(send) = slot.get() {
                        send(if msg == WM_LBUTTONUP {
                            FrameChange::TabRelease(l as i16 as i32, (l >> 16) as i16 as i32)
                        } else {
                            FrameChange::CaptureLost
                        });
                    }
                });
            }
            WM_MOVING | WM_MOVE | WM_WINDOWPOSCHANGED | WM_SIZE | WM_EXITSIZEMOVE
            | WM_DPICHANGED | WM_ACTIVATE => {
                // Run Tao first. Publish the latest geometry, never a borrowed LPARAM.
                let result = DefSubclassProc(hwnd, msg, w, l);
                FRAME_LISTENER.with(|slot| {
                    if let Some(send) = slot.get()
                        && !GEOMETRY_PENDING.replace(true)
                    {
                        send(FrameChange::Geometry);
                    }
                });
                return result;
            }
            WM_SETTINGCHANGE | FRAME_PROFILE => {
                // The subclass also receives ImmersiveColorSet inside modal loops.
                // Never retain a sender's pointer. Re-read HKCU on the UI thread.
                FRAME_LISTENER.with(|slot| {
                    if let Some(send) = slot.get() {
                        send(if msg == WM_SETTINGCHANGE {
                            FrameChange::SystemTheme
                        } else {
                            FrameChange::Profile
                        });
                    }
                });
            }
            WM_NCACTIVATE => {
                // Keep Tao's focus bookkeeping, suppress the default caption repaint.
                let result = DefSubclassProc(hwnd, msg, w, -1);
                InvalidateRect(hwnd, null(), 0);
                return result;
            }
            WM_GETMINMAXINFO if l != 0 => {
                // Tao retains the DPI-aware minimum size. With our borderless client,
                // Windows must not place the top resize border above the work area.
                let result = DefSubclassProc(hwnd, msg, w, l);
                let mut mon = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mon) != 0
                {
                    let limits = &mut *(l as *mut MINMAXINFO);
                    limits.ptMaxPosition = POINT {
                        x: mon.rcWork.left - mon.rcMonitor.left,
                        y: mon.rcWork.top - mon.rcMonitor.top,
                    };
                    limits.ptMaxSize = POINT {
                        x: mon.rcWork.right - mon.rcWork.left,
                        y: mon.rcWork.bottom - mon.rcWork.top,
                    };
                }
                return result;
            }
            // Resizing changes the width of every tab. Keeping a previous
            // strip fragment during a resize can leave old titles over new ones.
            WM_NCCALCSIZE if l != 0 => return if w == 0 { 0 } else { WVR_REDRAW as isize },
            WM_NCHITTEST => {
                let mut pt = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                let mut r = RECT::default();
                ScreenToClient(hwnd, &mut pt);
                GetClientRect(hwnd, &mut r);
                let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(1) as f64 / 96.;
                let dip = |v: i32| (v as f64 / dpi).round() as i32;
                if crate::desktop::ai_enabled()
                    && (dip(r.right) - 340..dip(r.right) - 146).contains(&dip(pt.x))
                    && (4..33).contains(&dip(pt.y))
                {
                    return HTCLIENT as isize;
                }
                use scene::Zone::*;
                return match scene::frame_hit(
                    dip(r.right),
                    dip(r.bottom),
                    caption_start as i32,
                    IsZoomed(hwnd) != 0,
                    dip(pt.x),
                    dip(pt.y),
                ) {
                    Caption => HTCAPTION,
                    Client => HTCLIENT,
                    Resize(-1, -1) => HTTOPLEFT,
                    Resize(1, -1) => HTTOPRIGHT,
                    Resize(-1, 1) => HTBOTTOMLEFT,
                    Resize(1, 1) => HTBOTTOMRIGHT,
                    Resize(-1, _) => HTLEFT,
                    Resize(1, _) => HTRIGHT,
                    Resize(_, -1) => HTTOP,
                    Resize(_, _) => HTBOTTOM,
                } as LRESULT;
            }
            WM_NCDESTROY => {
                RemovePropW(hwnd, PROFILE_WATCHER);
                RemoveWindowSubclass(hwnd, Some(title_proc), id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}
pub fn install_frame(hwnd: HWND, send: impl Fn(FrameChange) + 'static) {
    FRAME_LISTENER.with(|slot| {
        let _ = slot.set(Box::new(send));
    });
    unsafe {
        let margins = windows_sys::Win32::UI::Controls::MARGINS {
            cyTopHeight: 1,
            ..Default::default()
        };
        DwmExtendFrameIntoClientArea(hwnd, &margins);
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&round as *const i32).cast(),
            4,
        );
        SetWindowSubclass(hwnd, Some(title_proc), 1, i32::MAX as usize);
        SetPropW(hwnd, PROFILE_WATCHER, hwnd);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        );
    }
}

thread_local! { static SETTING_ADDRESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
// Native EDIT sends EN_CHANGE synchronously. Backspace, delete, paste, IME
// composition and programmatic changes must never replace a deleted suffix.
thread_local! {
    static TYPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static EDIT_SERIAL: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}
unsafe extern "system" fn edit_color(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    key: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_ACTIVATE {
            // WM_SETFOCUS alone also fires when moving between controls in this window.
            let active = w as u16 as u32 != WA_INACTIVE && w >> 16 == 0;
            PostMessageW(
                hwnd,
                FRAME_ACTIVITY,
                active as usize,
                (GetFocus() as usize == key) as isize,
            );
        }
        if msg == WM_COMMAND && l as usize == key {
            let code = (w >> 16) as u32;
            if code == EN_KILLFOCUS {
                PostMessageW(hwnd, omni::DISMISS, 0, 0);
            }
            if matches!(code, EN_CHANGE | EN_SETFOCUS)
                && !SETTING_ADDRESS.get()
                && GetFocus() as usize == key
            {
                let serial = EDIT_SERIAL.get().wrapping_add(1);
                EDIT_SERIAL.set(serial);
                PostMessageW(
                    hwnd,
                    omni::REFRESH,
                    code as usize,
                    if TYPING.get() { serial } else { 0 },
                );
            }
        }
        if msg == WM_CTLCOLOREDIT && l as usize == key {
            let dc = w as HDC;
            let p = palette(data != 0);
            SetTextColor(dc, rgb(p.ink));
            SetBkColor(dc, rgb(p.field));
            SetDCBrushColor(dc, rgb(p.field));
            return GetStockObject(DC_BRUSH) as LRESULT;
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(edit_color), key);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn info(h: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            h,
            wide(s).as_ptr(),
            wide("Hasaki Browser").as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
pub fn ask(h: HWND, s: &str) -> bool {
    unsafe {
        MessageBoxW(
            h,
            wide(s).as_ptr(),
            wide("Hasaki Browser").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
        ) == IDYES
    }
}
/// Windows renders keyboard navigation and localization. Escape, X and Enter
/// on the default button keep the current state. Retain the native fallback.
pub fn confirm(h: HWND, heading: &str, detail: &str, accept: &str, cancel: &str) -> bool {
    use windows_sys::Win32::UI::Controls::{
        TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDF_ALLOW_DIALOG_CANCELLATION,
        TDF_POSITION_RELATIVE_TO_WINDOW, TaskDialogIndirect,
    };
    let strings = [
        wide("Hasaki Browser"),
        wide(heading),
        wide(detail),
        wide(accept),
        wide(cancel),
    ];
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: 1001,
            pszButtonText: strings[3].as_ptr(),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDCANCEL,
            pszButtonText: strings[4].as_ptr(),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: h,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        pszWindowTitle: strings[0].as_ptr(),
        pszMainInstruction: strings[1].as_ptr(),
        pszContent: strings[2].as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDCANCEL,
        ..Default::default()
    };
    let mut action = IDCANCEL;
    if unsafe { TaskDialogIndirect(&config, &mut action, null_mut(), null_mut()) } >= 0 {
        action == 1001
    } else {
        ask(h, &format!("{heading}\n\n{detail}\n\n{accept}?"))
    }
}
pub mod flyout;
pub mod tips;
pub use flyout::choose;

pub fn pick_addon(
    h: HWND,
    dark: bool,
    profile: &str,
    muse: bool,
) -> Result<Option<std::path::PathBuf>, Box<dyn std::error::Error>> {
    let title = if muse {
        "Cài Muse extension"
    } else {
        "Nạp tiện ích"
    };
    let Some(kind) = choose(
        h,
        dark,
        title,
        "apps",
        &["Tệp ZIP…".into(), "Thư mục chứa manifest.json…".into()],
    ) else {
        return Ok(None);
    };
    let Some(path) = crate::extension::pick(h, kind == 1)? else {
        return Ok(None);
    };
    let scope = if muse {
        "\nContent script của Muse chỉ được chạy trên HTTPS của muse.ai và các tên miền con."
    } else {
        ""
    };
    let approved = ask(
        h,
        &format!(
            "{title} vào hồ sơ {profile} từ {}?\n\nGói cục bộ chưa được xác minh nhà phát hành. Tiện ích có thể đọc và sửa dữ liệu theo quyền trong manifest.{scope} Chỉ nạp mã bạn tin cậy.",
            path.display()
        ),
    );
    Ok(approved.then_some(path))
}
fn rgb(c: u32) -> u32 {
    (c & 255) << 16 | (c & 0xff00) | c >> 16
}
fn px(x: i32, d: f64) -> i32 {
    (x as f64 * d).round() as i32
}
fn font(name: &str, size: i32, d: f64, bold: bool) -> HFONT {
    unsafe {
        CreateFontW(
            -px(size, d),
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide(name).as_ptr(),
        )
    }
}
fn address_selection(hwnd: HWND) -> (u32, u32) {
    let (mut start, mut end) = (0, 0);
    unsafe {
        SendMessageW(
            hwnd,
            windows_sys::Win32::UI::Controls::EM_GETSEL,
            std::ptr::from_mut(&mut start) as usize,
            std::ptr::from_mut(&mut end) as isize,
        );
    }
    (start, end)
}

// Let EDIT handle focus, capture and dragging. Only a click that gained focus
// and left a collapsed selection should select the whole address on release.
unsafe extern "system" fn address_input(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    pending: usize,
) -> LRESULT {
    unsafe {
        match msg {
            WM_LBUTTONDOWN => {
                const MODIFIERS: WPARAM = 0x0004 | 0x0008; // MK_SHIFT | MK_CONTROL
                // A pending inline completion must not move the user's new caret.
                EDIT_SERIAL.set(EDIT_SERIAL.get().wrapping_add(1));
                let first = GetFocus() != hwnd && w & MODIFIERS == 0;
                SetWindowSubclass(hwnd, Some(address_input), id, first as usize);
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS | WM_LBUTTONDBLCLK
                if pending != 0 =>
            {
                SetWindowSubclass(hwnd, Some(address_input), id, 0);
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(address_input), id);
            }
            _ => {}
        }
        let was = TYPING.replace(msg == WM_CHAR && (33..127).contains(&w));
        let result = DefSubclassProc(hwnd, msg, w, l);
        TYPING.set(was);
        if msg == WM_LBUTTONUP && pending != 0 && GetFocus() == hwnd {
            let (start, end) = address_selection(hwnd);
            if start == end {
                SendMessageW(hwnd, EM_SETSEL, 0, -1);
            }
        }
        result
    }
}

pub struct Address {
    pub hwnd: HWND,
    font: HFONT,
    dpi: f64,
    pub centered: bool,
    pub area: Box2,
}
impl Address {
    pub fn new(parent: HWND) -> Self {
        unsafe {
            SetWindowLongPtrW(
                parent,
                GWL_STYLE,
                GetWindowLongPtrW(parent, GWL_STYLE) | WS_CLIPCHILDREN as isize,
            );
            let hwnd = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                0,
                0,
                1,
                1,
                parent,
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            SetWindowSubclass(hwnd, Some(address_input), 1, 0);
            SendMessageW(
                hwnd,
                windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                16384,
                0,
            );
            SendMessageW(
                hwnd,
                windows_sys::Win32::UI::Controls::EM_SETCUEBANNER,
                1,
                wide("Tìm kiếm hoặc nhập địa chỉ").as_ptr() as isize,
            );
            Self {
                hwnd,
                centered: false,
                area: (0, 0, 0, 0),
                font: null_mut(),
                dpi: 0.0,
            }
        }
    }
    pub fn layout(
        &mut self,
        w: i32,
        d: f64,
        urban: bool,
        badge: gio::update::Badge,
        center: Option<Box2>,
        zoom: u32,
    ) {
        let area = if let Some(rect) = center.filter(|_| self.centered) {
            rect
        } else {
            self.centered = false;
            scene::field(w, urban, badge)
        };
        self.area = area;
        unsafe {
            if self.dpi != d {
                let next = font("Segoe UI", 15, d, false);
                SendMessageW(self.hwnd, WM_SETFONT, next as usize, 1);
                if !self.font.is_null() {
                    DeleteObject(self.font);
                }
                self.font = next;
                self.dpi = d;
            }
            let dc = GetDC(self.hwnd);
            let old = SelectObject(dc, self.font);
            let mut metrics = TEXTMETRICW::default();
            GetTextMetricsW(dc, &mut metrics);
            SelectObject(dc, old);
            ReleaseDC(self.hwnd, dc);
            let (x, y, mut width, height) =
                scene::edit_rect(area, self.centered, d, metrics.tmHeight.max(px(15, d)));
            if !self.centered && area.2 < 360 && zoom != 100 {
                width = (width - px(59, d)).max(1)
            }
            MoveWindow(self.hwnd, x, y, width, height, 1);
        }
    }
    pub fn theme(&self, dark: bool) {
        unsafe {
            let on = dark as i32;
            let color = rgb(palette(dark).side);
            let parent = GetParent(self.hwnd);
            DwmSetWindowAttribute(
                parent,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&on as *const i32).cast(),
                4,
            );
            DwmSetWindowAttribute(
                parent,
                DWMWA_CAPTION_COLOR as u32,
                (&color as *const u32).cast(),
                4,
            );
            SetWindowSubclass(
                GetParent(self.hwnd),
                Some(edit_color),
                self.hwnd as usize,
                dark as usize,
            );
            InvalidateRect(self.hwnd, null(), 1);
        }
    }
    pub fn set(&self, s: &str) {
        unsafe {
            let was_setting = SETTING_ADDRESS.replace(true);
            SetWindowTextW(self.hwnd, wide(s).as_ptr());
            SETTING_ADDRESS.set(was_setting);
            SendMessageW(self.hwnd, EM_SETSEL, 0, 0);
        }
    }
    pub fn complete(&self, serial: isize, typed: &str, display: &str) -> bool {
        if serial == 0 || serial != EDIT_SERIAL.get() || self.text() != typed {
            return false;
        }
        let n = typed.encode_utf16().count();
        unsafe {
            if address_selection(self.hwnd) != (n as u32, n as u32) {
                return false;
            }
            self.set(display);
            SendMessageW(self.hwnd, EM_SETSEL, n, -1);
        }
        true
    }
    pub fn text(&self) -> String {
        unsafe {
            let mut v = vec![0; 16385];
            let n = GetWindowTextW(self.hwnd, v.as_mut_ptr(), v.len() as i32);
            String::from_utf16_lossy(&v[..n as usize])
        }
    }
    pub fn focus(&self) {
        unsafe {
            SetFocus(self.hwnd);
            SendMessageW(self.hwnd, EM_SETSEL, 0, -1);
        }
    }
    pub fn restore_focus(&self) {
        // Do not select all, reset the caret or reopen a dismissed suggestion list.
        let previous = SETTING_ADDRESS.replace(true);
        unsafe {
            SetFocus(self.hwnd);
        }
        SETTING_ADDRESS.set(previous);
    }
    pub fn editing(&self) -> bool {
        unsafe { GetFocus() == self.hwnd }
    }
}
impl Drop for Address {
    fn drop(&mut self) {
        unsafe {
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
        }
    }
}

#[test]
fn address_first_click_selects_all_then_allows_caret_and_drag() {
    unsafe {
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            480,
            60,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!owner.is_null());
        let address = Address::new(owner);
        address.theme(true);
        let edit = address.hwnd;
        MoveWindow(edit, 0, 0, 460, 28, 0);
        let url = "https://stackoverflow.com/questions";
        address.set(url);
        let all = (0, url.encode_utf16().count() as u32);
        let click = |x: LPARAM| {
            SendMessageW(edit, WM_LBUTTONDOWN, 1, x | (10 << 16));
            SendMessageW(edit, WM_LBUTTONUP, 0, x | (10 << 16));
        };
        click(40);
        assert!(address.editing());
        assert_eq!(address_selection(edit), all);
        click(50);
        let (start, end) = address_selection(edit);
        assert_eq!(start, end);
        assert!(start > 0 && end < all.1);

        SetFocus(owner);
        SendMessageW(edit, WM_LBUTTONDOWN, 1, 20 | (10 << 16));
        SendMessageW(edit, WM_MOUSEMOVE, 1, 80 | (10 << 16));
        SendMessageW(edit, WM_LBUTTONUP, 0, 80 | (10 << 16));
        let (start, end) = address_selection(edit);
        assert!(start < end && end < all.1);
        assert_ne!(GetCapture(), edit);
        address.focus();
        assert_eq!(address_selection(edit), all);

        // Typing replaces the full selection, then selects only the suggested suffix.
        SendMessageW(edit, WM_CHAR, b'l' as usize, 0);
        assert!(address.complete(EDIT_SERIAL.get(), "l", "localhost"));
        assert_eq!(address_selection(edit), (1, 9));
        SendMessageW(edit, WM_CHAR, b'o' as usize, 0);
        let serial = EDIT_SERIAL.get();
        click(400);
        assert_eq!(address_selection(edit), (2, 2));
        assert!(!address.complete(serial, "lo", "localhost"));
        DestroyWindow(owner);
    }
}

fn frame(app: &App, strip_only: bool) -> Frame<'_> {
    let (w, h, _) = app.size();
    let current = &app.tabs[app.active];
    let tabs = app
        .strip_layout()
        .indices(app.active, app.first)
        .map(|index| {
            let t = &app.tabs[index];
            Row {
                muted: t.muted,
                audible: t.audible,
                index,
                name: t.label(),
                sleeping: t.warm || (t.view.is_none() && !t.url.is_empty()),
                blank: t.url.is_empty(),
                loading: t.loading,
                pin: t.pin,
                favicon: t.favicon.is_some(),
                fraction: t.fraction(),
            }
        })
        .collect();
    Frame {
        w,
        h,
        show_marks: app.show_marks,
        loading: current.loading,
        proxy: !app.network.proxy().is_empty(),
        spin: (app.epoch.elapsed().as_millis() % 900) as f32 * 0.4,
        bookmarks: if !strip_only && app.show_marks {
            app.bookmarks
                .iter()
                .enumerate()
                .rev()
                .take((w / 60) as usize + 1)
                .map(|(i, r)| {
                    (
                        i,
                        gio::clean_label(if r.title.is_empty() { &r.url } else { &r.title }),
                    )
                })
                .collect()
        } else {
            vec![]
        },
        bookmark_count: app.bookmarks.len(),
        dns: app.network.dns,
        profile: app.profile.label().into(),
        color: app.profile.color,
        fade: app.hover_level(),
        previous_mouse: app.previous_mouse,
        slide: app.stripe(),
        drag: app.drag.as_deref(),
        secure: current.view.is_some()
            && current.url.starts_with("https://")
            && !app.addr.editing(),
        maximized: app.maximized(),
        blocked: current.blocked.get(),
        blocking: gio::filtering::site(&current.url).is_none_or(|host| app.filter.enabled(&host)),
        ram: app.ram_mb,
        zoom: current.zoom,
        downloads: Some(app.download_progress()),
        dark: app.dark,
        home: current.view.is_none(),
        empty: current.url.is_empty(),
        centered: app.addr.centered,
        installed: app.urban_enabled() || app.installing,
        urban: app.urban_enabled(),
        pane: app.pane_width(),
        installing: app.installing,
        badge: app.updates.badge(),
        saved: app.bookmarks.iter().any(|e| e.url == current.url),
        tabs,
        count: app.tabs.len(),
        active: app.active,
        mouse: app.mouse,
        recent: app.home_recent.as_deref().unwrap_or_default(),
    }
}
fn graphics_ready() -> bool {
    use std::sync::OnceLock;
    static START: OnceLock<usize> = OnceLock::new();
    *START.get_or_init(|| unsafe {
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        let mut token = 0;
        if gp::GdiplusStartup(&mut token, &input, null_mut()) == 0 {
            token
        } else {
            0
        }
    }) != 0
}
type FillKey = (u32, Option<(u32, u32, u32)>);
// UI-thread ownership only. Bound the palette even when hover colours change.
#[derive(Default)]

struct PaintKit {
    pens: std::collections::HashMap<(u32, u32), *mut gp::GpPen>,
    fills: std::collections::HashMap<FillKey, *mut gp::GpBrush>,
    fonts: std::collections::HashMap<(i32, bool, &'static str), HFONT>,
    points: Vec<gp::PointF>,
    dpi: f64,
}
impl PaintKit {
    fn pen(&mut self, color: u32, width: f32) -> *mut gp::GpPen {
        *self
            .pens
            .entry((color, width.to_bits()))
            .or_insert_with(|| unsafe {
                let mut pen = null_mut();
                if gp::GdipCreatePen1(color, width, gp::UnitPixel, &mut pen) == 0 {
                    gp::GdipSetPenStartCap(pen, gp::LineCapRound);
                    gp::GdipSetPenEndCap(pen, gp::LineCapRound);
                    gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
                }
                pen
            })
    }
}
impl Drop for PaintKit {
    fn drop(&mut self) {
        unsafe {
            for &pen in self.pens.values() {
                if !pen.is_null() {
                    gp::GdipDeletePen(pen);
                }
            }
            for &brush in self.fills.values() {
                if !brush.is_null() {
                    gp::GdipDeleteBrush(brush);
                }
            }
            for &ft in self.fonts.values() {
                DeleteObject(ft);
            }
        }
    }
}
#[derive(Default)]
struct Band {
    dc: HDC,
    bmp: HBITMAP,
    width: i32,
    height: i32,
}
impl Drop for Band {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
        }
    }
}
thread_local! {
    static CHROME: std::cell::RefCell<Band> = Default::default();
    static INK: std::cell::RefCell<PaintKit> = Default::default();
}
struct Tile {
    dc: HDC,
    scale: f64,
    ox: i32,
    oy: i32,
    w: i32,
    h: i32,
}
impl Tile {
    fn draw(&self, marks: &[Mark]) {
        self.draw_tabs(marks, &[]);
    }
    fn draw_tabs(&self, marks: &[Mark], tabs: &[crate::desktop::Tab]) {
        self.render(marks, tabs, false)
    }
    fn render(&self, marks: &[Mark], tabs: &[crate::desktop::Tab], dock: bool) {
        INK.with(|cache| {
            let mut fallback = PaintKit::default();
            let mut state = cache.try_borrow_mut().ok();
            let kit = state.as_deref_mut().unwrap_or(&mut fallback);
            // Hover tints are transient. Do not drop cached pens and fonts when fills fill up.
            if kit.fills.len() > 128 {
                for (_, brush) in kit.fills.drain() {
                    if !brush.is_null() {
                        unsafe {
                            gp::GdipDeleteBrush(brush);
                        }
                    }
                }
            }
            if kit.dpi != self.scale || kit.pens.len() > 96 || kit.fonts.len() > 32 {
                *kit = PaintKit::default();
                kit.dpi = self.scale;
            }
            self.render_with(marks, tabs, dock, kit);
        });
    }
    fn render_with(
        &self,
        marks: &[Mark],
        tabs: &[crate::desktop::Tab],
        dock: bool,
        kit: &mut PaintKit,
    ) {
        let factor = self.scale as f32;
        let (x0, y0) = (self.ox as f32, self.oy as f32);
        let point = |(x, y): (f32, f32)| gp::PointF {
            X: x * factor - x0,
            Y: y * factor - y0,
        };
        let argb = |v| 0xff000000u32 | v;
        unsafe {
            let mut g = null_mut();
            if gp::GdipCreateFromHDC(self.dc, &mut g) != 0 {
                return;
            }
            gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
            gp::GdipSetPixelOffsetMode(g, gp::PixelOffsetModeHalf);
            let mut buffer = std::mem::take(&mut kit.points);
            for mark in marks {
                if let Mark::Favicon(index, x, y) = mark {
                    if self.oy == 0
                        && let Some(icon) = tabs.get(*index).and_then(|t| t.favicon.as_ref())
                    {
                        icon.draw(
                            g,
                            px(*x, self.scale) - self.ox,
                            px(*y, self.scale),
                            px(16, self.scale),
                        );
                    }
                    continue;
                }
                if let Mark::Spinner(x, y, color, angle) = mark {
                    let pen = kit.pen(argb(*color), 2. * factor);
                    if self.oy == 0 && !pen.is_null() {
                        let pos = point(((*x - 6) as f32, (*y - 6) as f32));
                        gp::GdipDrawArc(
                            g,
                            pen,
                            pos.X,
                            pos.Y,
                            12. * factor,
                            12. * factor,
                            *angle,
                            260.,
                        );
                    }
                    continue;
                }
                let (Mark::Fill(poly, ..) | Mark::Stroke(poly, ..)) = mark else {
                    continue;
                };
                if poly.iter().all(|p| p.1 * factor < y0 - 6.)
                    || poly.iter().all(|p| p.1 * factor > y0 + self.h as f32 + 6.)
                    || poly.iter().all(|p| p.0 * factor < x0 - 6.)
                    || poly.iter().all(|p| p.0 * factor > x0 + self.w as f32 + 6.)
                {
                    continue;
                }
                buffer.clear();
                buffer.extend(poly.iter().copied().map(point));
                let n = buffer.len() as i32;
                match mark {
                    Mark::Fill(_, color, gradient) => {
                        let key = (
                            *color,
                            gradient.map(|(end, a, b)| {
                                (
                                    end,
                                    (a * factor - y0).to_bits(),
                                    (b * factor - y0).to_bits(),
                                )
                            }),
                        );
                        let brush = *kit.fills.entry(key).or_insert_with(|| {
                            if let Some((end, a, b)) = gradient {
                                let mut ptr = null_mut();
                                gp::GdipCreateLineBrush(
                                    &point((0., *a)),
                                    &point((0., *b)),
                                    argb(*color),
                                    argb(*end),
                                    gp::WrapModeTileFlipXY,
                                    &mut ptr,
                                );
                                ptr.cast()
                            } else {
                                let mut ptr = null_mut();
                                gp::GdipCreateSolidFill(argb(*color), &mut ptr);
                                ptr.cast()
                            }
                        });
                        if !brush.is_null() {
                            // Snap both sides of straight fills to the same physical edge.
                            // This avoids a half-transparent seam on fractional-DPI monitors.
                            if let [a, b, c, d] = buffer.as_slice()
                                && a.Y == b.Y
                                && b.X == c.X
                                && c.Y == d.Y
                                && d.X == a.X
                            {
                                let (x, y) = (a.X.round() as i32, a.Y.round() as i32);
                                gp::GdipFillRectangleI(
                                    g,
                                    brush,
                                    x,
                                    y,
                                    c.X.round() as i32 - x,
                                    c.Y.round() as i32 - y,
                                );
                            } else {
                                gp::GdipFillPolygon2(g, brush, buffer.as_ptr(), n);
                            }
                        }
                    }
                    Mark::Stroke(_, color, k) => {
                        let pen = kit.pen(argb(*color), k * factor);
                        if !pen.is_null() {
                            gp::GdipDrawLines(g, pen, buffer.as_ptr(), n);
                        }
                    }
                    _ => {}
                }
            }
            gp::GdipDeleteGraphics(g);
            // Draw text only after GDI+ releases the DC, retaining native ClearType and ellipses.
            kit.points = buffer;
            for mark in marks {
                let Mark::Text((x, y, w, h), s, sz, color, bold, center) = mark else {
                    continue;
                };
                let mut r = RECT {
                    left: px(*x, self.scale) - self.ox,
                    top: px(*y, self.scale) - self.oy,
                    right: px(x + w, self.scale) - self.ox,
                    bottom: px(y + h, self.scale) - self.oy,
                };
                if r.right <= 0 || r.bottom <= 0 || r.top >= self.h || r.left >= self.w {
                    continue;
                }
                let face = if s.ends_with(" MB") || (dock && *sz == 12) {
                    "Consolas"
                } else {
                    "Segoe UI"
                };
                let ft = *kit
                    .fonts
                    .entry((*sz, *bold, face))
                    .or_insert_with(|| font(face, *sz, self.scale, *bold));
                let old = SelectObject(self.dc, ft);
                SetTextColor(self.dc, rgb(*color));
                let flags = DT_SINGLELINE
                    | DT_VCENTER
                    | DT_END_ELLIPSIS
                    | DT_NOPREFIX
                    | if *center { DT_CENTER } else { DT_LEFT };
                let mut text = wide(s);
                DrawTextW(self.dc, text.as_mut_ptr(), -1, &mut r, flags);
                SelectObject(self.dc, old);
            }
        }
    }
}
// Clear only exposed background, even if Tao has reset the frame styles on maximize.
// This also covers the interval between moving the home EDIT and the first web frame.
pub fn clear_page(app: &App) {
    unsafe {
        let hwnd = app.hwnd();
        let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE | DCX_CLIPCHILDREN);
        if dc.is_null() {
            return;
        }
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client);
        client.top = px(scene::content_top(app.show_marks), app.size().2);
        SetDCBrushColor(dc, rgb(palette(app.dark).side));
        FillRect(dc, &client, GetStockObject(DC_BRUSH));
        ReleaseDC(hwnd, dc);
    }
}
pub fn paint(app: &App) -> Vec<Hit> {
    paint_region(app, None)
}
pub fn paint_strip(app: &App, toolbar: bool) -> Vec<Hit> {
    paint_region(app, Some(if toolbar { scene::BAR } else { scene::STRIP }))
}
fn paint_region(app: &App, partial: Option<i32>) -> Vec<Hit> {
    let (w, h, d) = app.size();
    if w < 450 || h < 246 || app.tabs.is_empty() || !graphics_ready() {
        return Vec::new();
    }
    let layout = frame(app, partial.is_some());
    let mut scene = if partial == Some(scene::BAR) {
        scene::chrome_only(&layout)
    } else if partial.is_some() {
        scene::strip_only(&layout)
    } else {
        scene::compose(&layout)
    };
    if crate::desktop::ai_enabled() {
        let badge = (w - 340, 4, 194, 29);
        scene.rect((0, 0, w, 2), 0, 0xf97316);
        scene.rect(badge, 7, 0x9a3412);
        scene.text(
            badge,
            "AI đang điều khiển · Stop AI",
            12,
            0xffffff,
            true,
            true,
        );
        scene.hits.push(Hit(badge, "stop-ai".into()));
    }
    let top = layout.top();
    let win = app.hwnd();
    unsafe {
        if let Some(Hit((x, _, width, _), _)) = scene.hits.iter().find(|hit| hit.1 == "new") {
            SetWindowSubclass(win, Some(title_proc), 1, (x + width + 2) as usize);
        }
        let screen = GetDCEx(win, null_mut(), DCX_CACHE | DCX_CLIPCHILDREN);
        if screen.is_null() {
            return vec![];
        }
        CHROME.with(|storage| {
            let mut fallback = Band::default();
            let mut borrowed = storage.try_borrow_mut().ok();
            let strip = borrowed.as_deref_mut().unwrap_or(&mut fallback);
            if strip.dc.is_null() {
                strip.dc = CreateCompatibleDC(screen);
            }
            let dc = strip.dc;
            if dc.is_null() {
                return;
            }
            SetBkMode(dc, TRANSPARENT as i32);
            let mut band = |x, y, width, height| {
                let (ox, oy) = (px(x, d), px(y, d));
                let w = px(x + width, d) - ox;
                let h = px(y + height, d) - oy;
                if w < 1 || h < 1 {
                    return;
                }
                let cache = oy == 0;
                let bmp = if cache {
                    if strip.width != w || strip.height < h {
                        let new = CreateCompatibleBitmap(screen, w, h);
                        if new.is_null() {
                            return;
                        }
                        if !strip.bmp.is_null() {
                            DeleteObject(strip.bmp);
                        }
                        strip.bmp = new;
                        strip.width = w;
                        strip.height = h;
                    }
                    strip.bmp
                } else {
                    CreateCompatibleBitmap(screen, w, h)
                };
                if bmp.is_null() {
                    return;
                }
                let old = SelectObject(dc, bmp);
                let bg = palette(app.dark).side;
                SetDCBrushColor(dc, rgb(bg));
                FillRect(
                    dc,
                    &RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    },
                    GetStockObject(DC_BRUSH),
                );
                Tile {
                    dc,
                    scale: d,
                    ox,
                    oy,
                    w,
                    h,
                }
                .draw_tabs(&scene.marks, &app.tabs);
                BitBlt(screen, ox, oy, w, h, dc, 0, 0, SRCCOPY);
                SelectObject(dc, old);
                if !cache {
                    DeleteObject(bmp);
                }
            };
            band(0, 0, w + 1, partial.unwrap_or(top));
            if layout.home && partial.is_none() {
                for y in (top..h + 1).step_by(192) {
                    band(0, y, w - layout.pane + 1, (h + 1 - y).min(192));
                }
            }
        });
        ReleaseDC(win, screen);
    }
    scene.hits
}

// Standard modal dialog with a single EDIT. The template is DWORD-aligned and
// terminated by empty menu, class and title WORDs. The dialog owns its children.
struct Prompt<'a> {
    title: &'a str,
    hint: &'a str,
    initial: &'a str,
    value: Option<String>,
}
unsafe extern "system" fn prompt_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, l);
            let data = &*(l as *const Prompt<'_>);
            SetWindowTextW(hwnd, wide(data.title).as_ptr());
            let mut area = RECT::default();
            GetClientRect(hwnd, &mut area);
            let unit = |n: i32| n * area.bottom / 120;
            let child = |class: &str,
                         label: &str,
                         style: u32,
                         x: i32,
                         y: i32,
                         b: i32,
                         h: i32,
                         id: usize| {
                let ctrl = CreateWindowExW(
                    0,
                    wide(class).as_ptr(),
                    wide(label).as_ptr(),
                    WS_VISIBLE | WS_CHILD | style,
                    x,
                    unit(y),
                    b,
                    unit(h),
                    hwnd,
                    id as _,
                    null_mut(),
                    null(),
                );
                SendMessageW(
                    ctrl,
                    WM_SETFONT,
                    GetStockObject(DEFAULT_GUI_FONT) as usize,
                    1,
                );
                ctrl
            };
            child(
                "STATIC",
                data.hint,
                0,
                unit(12),
                9,
                area.right - unit(24),
                22,
                11,
            );
            let edit = child(
                "EDIT",
                data.initial,
                WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                unit(12),
                34,
                area.right - unit(24),
                26,
                10,
            );
            SendMessageW(
                edit,
                windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                8192,
                0,
            );
            child(
                "BUTTON",
                "Lưu",
                WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
                area.right - unit(186),
                78,
                unit(80),
                28,
                IDOK as usize,
            );
            child(
                "BUTTON",
                "Hủy",
                WS_TABSTOP,
                area.right - unit(94),
                78,
                unit(80),
                28,
                IDCANCEL as usize,
            );
            SetFocus(edit);
            SendMessageW(edit, EM_SETSEL, 0, -1);
            return 0;
        }
        if msg == WM_COMMAND {
            let id = w as u16 as i32;
            if id == IDOK || id == IDCANCEL {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Prompt<'_>;
                if id == IDOK && !ptr.is_null() {
                    let mut buf = vec![0; 8193];
                    let len = GetDlgItemTextW(hwnd, 10, buf.as_mut_ptr(), buf.len() as i32);
                    (*ptr).value = Some(
                        String::from_utf16_lossy(&buf[..len as usize])
                            .trim()
                            .to_string(),
                    );
                }
                EndDialog(hwnd, id as isize);
                return 1;
            }
        }
    }
    0
}
pub fn prompt(parent: HWND, title: &str, hint: &str, initial: &str) -> Option<String> {
    let mut data = Prompt {
        title,
        hint,
        initial,
        value: None,
    };
    let mut words = [0u32; 6];
    let template = DLGTEMPLATE {
        style: WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_CENTER | DS_MODALFRAME) as u32,
        cx: 255,
        cy: 78,
        ..Default::default()
    };
    unsafe {
        let ptr = words.as_mut_ptr().cast::<DLGTEMPLATE>();
        ptr.write(template);
        DialogBoxIndirectParamW(
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
            ptr,
            parent,
            Some(prompt_proc),
            (&mut data as *mut Prompt<'_>) as isize,
        );
    }
    data.value
}
pub mod quick;
pub(crate) mod shelf;

mod close;
pub(crate) mod dock_window;
pub mod favicon;
mod surface;
pub use close::{close_dialog, offer_shortcuts};

pub mod omni;
pub mod proxy;

#[cfg(test)]
#[test]
fn native_address_completion_selects_only_suffix_and_backspace_does_not_refill() {
    unsafe {
        let parent = CreateWindowExW(
            0,
            windows_sys::core::w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            360,
            40,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!parent.is_null());
        let addr = Address::new(parent);
        addr.theme(true);
        addr.focus();
        for ch in b"loc" {
            SendMessageW(addr.hwnd, WM_CHAR, *ch as usize, 0);
        }
        let serial = EDIT_SERIAL.get();
        assert_ne!(serial, 0);
        assert_eq!(addr.text(), "loc");
        assert!(addr.complete(serial, "loc", "localhost:5173/"));
        assert_eq!(addr.text(), "localhost:5173/");
        SendMessageW(addr.hwnd, WM_CHAR, VK_BACK as usize, 0);
        assert_eq!(addr.text(), "loc");
        assert!(!addr.complete(serial, "loc", "localhost:5173/"));
        let mut msg = MSG::default();
        let mut last = None;
        while PeekMessageW(&mut msg, parent, omni::REFRESH, omni::REFRESH, PM_REMOVE) != 0 {
            last = Some(msg.lParam);
        }
        assert_eq!(last, Some(0));
        drop(addr);
        DestroyWindow(parent);
    }
}
