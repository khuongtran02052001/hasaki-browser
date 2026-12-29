//! Helpers for application-owned Win32 popups. Coordinates are always logical.
use super::*;
use gio::scene::{Palette, Scene};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};

// A layered popup always has its full hit area. Keep the clock and final screen
// y in the x64 subclass reference, never in borrowed dialog data or a bitmap.
use crate::desktop::FRAME_TIMER;
use windows_sys::Win32::{System::SystemInformation::GetTickCount64, UI::HiDpi::GetDpiForWindow};
fn stop_entry(h: HWND) {
    unsafe {
        if RemoveWindowSubclass(h, Some(entry), FRAME_TIMER) != 0 {
            KillTimer(h, FRAME_TIMER);
        }
    }
}
unsafe extern "system" fn entry(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_TIMER && w == id {
            let ms = (GetTickCount64() as u32).wrapping_sub(data as u32) as u64;
            let y = (data >> 32) as i32;
            let (alpha, dy) = scene::popup_frame(ms);
            if ms >= scene::POPUP_MS {
                stop_entry(h);
            }
            let mut r = RECT::default();
            let top = y - px(dy, GetDpiForWindow(h) as f64 / 96.);
            if GetWindowRect(h, &mut r) != 0 && r.top != top {
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    top,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
                );
            }
            SetLayeredWindowAttributes(h, 0, alpha.max(1), LWA_ALPHA);
            return 0;
        }
        if msg == WM_NCDESTROY || (msg == WM_SHOWWINDOW && w == 0) {
            stop_entry(h);
        }
        DefSubclassProc(h, msg, w, l)
    }
}
fn enter(h: HWND, y: i32) -> i32 {
    unsafe {
        // A refreshed omnibox is repositioned with no second entrance animation.
        stop_entry(h);
        if IsWindowVisible(h) == 0 && animations_enabled() {
            let data = ((y as u32 as usize) << 32) | (GetTickCount64() as u32 as usize);
            if SetWindowSubclass(h, Some(entry), FRAME_TIMER, data) != 0
                && SetTimer(h, FRAME_TIMER, 16, None) != 0
                && SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA) != 0
            {
                // Alpha zero is click-through. Arm hit testing immediately, before show.
                SetLayeredWindowAttributes(h, 0, 1, LWA_ALPHA);
                return y - px(scene::popup_frame(0).1, GetDpiForWindow(h) as f64 / 96.);
            }
            stop_entry(h);
        }
        SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        y
    }
}

pub(super) fn canvas() -> Scene {
    Scene {
        marks: vec![],
        hits: vec![],
        mouse: (-1, -1),
    }
}
pub(super) fn place(h: HWND, x: i32, y: i32, w: i32, height: i32, show: bool) {
    unsafe {
        let mut mon = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut pos = POINT { x, y };
        if GetMonitorInfoW(MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST), &mut mon) != 0 {
            let r = mon.rcWork;
            pos.x = x.min(r.right - w).max(r.left);
            pos.y = y.min(r.bottom - height).max(r.top);
        }
        SetWindowPos(
            h,
            HWND_TOP,
            pos.x,
            enter(h, pos.y),
            w,
            height,
            SWP_NOACTIVATE | if show { SWP_SHOWWINDOW } else { 0 },
        );
    }
}
pub(super) fn corners(hwnd: HWND, w: i32, h: i32, r: i32) {
    unsafe {
        let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, 2 * r, 2 * r);
        if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
    }
}
pub(super) fn paint(h: HWND, scale: f64, marks: &[Mark]) {
    paint_panel(h, scale, marks, false);
}
pub(super) fn paint_panel(h: HWND, scale: f64, marks: &[Mark], dock: bool) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(h, &mut ps);
        let mut area = RECT::default();
        GetClientRect(h, &mut area);
        let (w, height) = (area.right, area.bottom);
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, height);
        if !dc.is_null() && !bmp.is_null() {
            let old = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            Tile {
                dc,
                scale,
                ox: 0,
                oy: 0,
                w,
                h: height,
            }
            .render(marks, &[], dock);
            BitBlt(screen, 0, 0, w, height, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
        }
        DeleteObject(bmp);
        DeleteDC(dc);
        EndPaint(h, &ps);
    }
}
pub(super) fn button(h: HWND, scale: f64, id: i32, label: &str, (x, y, w, height): Box2) -> HWND {
    unsafe {
        CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            wide(label).as_ptr(),
            WS_VISIBLE | WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
            px(x, scale),
            px(y, scale),
            px(w, scale),
            px(height, scale),
            h,
            id as usize as _,
            null_mut(),
            null(),
        )
    }
}
pub(super) fn draw_button(item: &DRAWITEMSTRUCT, d: f64, p: Palette, accent: bool, selected: bool) {
    let w = item.rcItem.right;
    let h = item.rcItem.bottom;
    let width = (w as f64 / d).round() as i32;
    let height = (h as f64 / d).round() as i32;
    let mut s = canvas();
    s.rect((-1, -1, width + 3, height + 3), 0, p.bar);
    let focus = item.itemState & ODS_FOCUS != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    if focus {
        s.rect((0, 0, width, height), height / 2, p.accent);
    }
    s.rect((1, 1, width - 2, height - 2), height / 2, p.bar);
    s.rect(
        (3, 3, width - 6, height - 6),
        height / 2 - 3,
        if pressed {
            p.hover
        } else if accent {
            p.accent
        } else if selected {
            p.tint
        } else {
            p.field
        },
    );
    let ink = if accent && !pressed {
        p.bar
    } else if selected {
        p.accent
    } else {
        p.ink
    };
    let mut label = [0; 128];
    unsafe {
        let n = GetWindowTextW(item.hwndItem, label.as_mut_ptr(), 128);
        s.text(
            (6, 0, width - 12, height),
            &String::from_utf16_lossy(&label[..n as usize]),
            13,
            ink,
            true,
            true,
        );
        SetBkMode(item.hDC, TRANSPARENT as i32);
        Tile {
            dc: item.hDC,
            scale: d,
            ox: 0,
            oy: 0,
            w,
            h,
        }
        .draw(&s.marks);
    }
}
// The borrowed state is only accessed by this thread for the lifetime of the modal call.
pub(super) fn modal<T>(owner: HWND, proc: DLGPROC, data: &T, ex: u32) -> isize {
    let mut words = [0u32; 6];
    let template = DLGTEMPLATE {
        style: WS_POPUP | WS_CLIPCHILDREN,
        dwExtendedStyle: ex,
        cx: 200,
        cy: 100,
        ..Default::default()
    };
    unsafe {
        let ptr = words.as_mut_ptr().cast::<DLGTEMPLATE>();
        ptr.write(template);
        DialogBoxIndirectParamW(
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
            ptr,
            owner,
            proc,
            data as *const T as isize,
        )
    }
}

// DialogBox disables its owner. A click on that disabled window does not generate
// WM_ACTIVATE or a mouse event in the dialog. A separate, nonactivating owned
// window catches just those clicks, including clicks over a WebView child.
pub(super) fn dismiss_outside(dialog: HWND, dim: bool) {
    unsafe {
        let owner = GetWindow(dialog, GW_OWNER);
        let mut r = RECT::default();
        if owner.is_null() || GetWindowRect(owner, &mut r) == 0 {
            return;
        }
        const BLACK_RECT: u32 = 4; // STATIC SS_BLACKRECT
        let layer = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            wide("STATIC").as_ptr(),
            wide("Hasaki.Dismiss").as_ptr(),
            WS_POPUP | BLACK_RECT,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            owner,
            null_mut(),
            null_mut(),
            null(),
        );
        if SetWindowSubclass(dialog, Some(watch_dialog), 1, layer as usize) == 0 {
            if !layer.is_null() {
                DestroyWindow(layer);
            }
            return;
        }
        if layer.is_null() {
            return;
        }
        // Alpha zero is click-through. Keep the proxy popover visually neutral.
        if SetLayeredWindowAttributes(layer, 0, if dim { 35 } else { 1 }, LWA_ALPHA) != 0
            && SetWindowSubclass(layer, Some(outside), 1, dialog as usize) != 0
        {
            SetWindowPos(
                layer,
                dialog,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSIZE | SWP_NOMOVE,
            );
        }
    }
}
unsafe extern "system" fn outside(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    dialog: usize,
) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => return HTCLIENT as isize,
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
                PostMessageW(dialog as HWND, WM_CLOSE, 0, 0);
                return 0;
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(h, Some(outside), id);
            }
            _ => {}
        }
        DefSubclassProc(h, msg, w, l)
    }
}
unsafe extern "system" fn watch_dialog(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        let layer = data as HWND;
        match msg {
            WM_ACTIVATE if w as u16 as u32 == WA_INACTIVE => {
                // A validation message owned by this dialog is still part of it.
                if IsWindowEnabled(h) != 0 && (l == 0 || GetWindow(l as HWND, GW_OWNER) != h) {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                }
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(h, Some(watch_dialog), id);
                if !layer.is_null() && GetWindow(layer, GW_OWNER) == GetWindow(h, GW_OWNER) {
                    DestroyWindow(layer);
                }
            }
            _ => {}
        }
        DefSubclassProc(h, msg, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn final_frame_disarms_native_timer_and_keeps_full_client_area() {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                100,
                94,
                368,
                324,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            let start = (GetTickCount64() as u32).wrapping_sub(111);
            let data = (100usize << 32) | start as usize;
            assert_ne!(SetWindowSubclass(hwnd, Some(entry), FRAME_TIMER, data), 0);
            assert_ne!(SetTimer(hwnd, FRAME_TIMER, 16, None), 0);
            SendMessageW(hwnd, WM_TIMER, FRAME_TIMER, 0);
            let mut bounds = RECT::default();
            GetClientRect(hwnd, &mut bounds);
            assert_eq!((bounds.right, bounds.bottom), (368, 324));
            assert_eq!(KillTimer(hwnd, FRAME_TIMER), 0);
            assert_eq!(RemoveWindowSubclass(hwnd, Some(entry), FRAME_TIMER), 0);
            DestroyWindow(hwnd);
        }
    }
}
