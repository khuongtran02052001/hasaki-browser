//! Owned non-activating popup above the WebView child. The EDIT retains focus and IME.
use super::*;
use gio::suggest::{self, List, ROW};
use std::cell::{Cell, RefCell};
pub const REFRESH: u32 = WM_APP + 0x4a1;
pub const DISMISS: u32 = WM_APP + 0x4a2;
pub const PICK: u32 = WM_APP + 0x4a3;

struct State {
    list: RefCell<List>,
    dark: Cell<bool>,
    scale: Cell<f64>,
    width: Cell<i32>,
    serial: Cell<usize>,
    pointer: Cell<Option<(i32, i32)>>,
}
pub struct Dropdown {
    hwnd: HWND,
    state: Box<State>,
}
impl Dropdown {
    pub fn new(owner: HWND) -> Self {
        let state = Box::new(State {
            list: RefCell::default(),
            scale: Cell::new(1.),
            dark: Cell::new(false),
            width: Cell::new(0),
            serial: Cell::new(0),
            pointer: Cell::new(None),
        });
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                wide("STATIC").as_ptr(),
                wide("Gợi ý địa chỉ").as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            if !hwnd.is_null()
                && SetWindowSubclass(hwnd, Some(proc), 1, &*state as *const State as usize) == 0
            {
                DestroyWindow(hwnd);
                return Self {
                    hwnd: null_mut(),
                    state,
                };
            }
            Self { hwnd, state }
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) != 0 }
    }
    pub fn hide(&self) {
        if self.visible() {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        *self.state.list.borrow_mut() = List::default();
    }
    pub fn show(
        &self,
        owner: HWND,
        area: Box2,
        d: f64,
        dark: bool,
        rows: Vec<suggest::Suggestion>,
    ) {
        if self.hwnd.is_null() || rows.is_empty() || !graphics_ready() {
            self.hide();
            return;
        }
        let (x, y, width, h) = area;
        let mut at = POINT {
            x: px(x, d),
            y: px(y + h + 2, d),
        };
        let mut mon = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut visible = rows.len();
        unsafe {
            ClientToScreen(owner, &mut at);
            if GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST), &mut mon) != 0 {
                let available = (((mon.rcWork.bottom - at.y) as f64 / d) as i32 - 8) / ROW;
                visible = visible.min(available.max(1) as usize);
            }
        }
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt);
        }
        self.state.pointer.set(Some((pt.x, pt.y)));
        self.state.scale.set(d);
        self.state.dark.set(dark);
        self.state.width.set(width);
        self.state
            .serial
            .set(self.state.serial.get().wrapping_add(1));
        self.state.list.replace(List {
            rows,
            visible,
            ..List::default()
        });
        let (width, height) = (px(width, d), px(visible as i32 * ROW + 8, d));
        surface::corners(self.hwnd, width, height, px(11, d));
        surface::place(self.hwnd, at.x, at.y, width, height, true);
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
    pub fn step(&self, up: bool) {
        self.state.list.borrow_mut().step(up);
        if !self.hwnd.is_null() {
            unsafe {
                InvalidateRect(self.hwnd, null(), 0);
            }
        }
    }
    pub fn selected(&self) -> Option<String> {
        if !self.visible() {
            return None;
        }
        let list = self.state.list.borrow();
        Some(list.rows.get(list.selected?)?.url.clone())
    }
    pub fn pick(&self, index: usize, serial: usize) -> Option<String> {
        if !self.visible() || serial != self.state.serial.get() {
            return None;
        }
        self.state
            .list
            .borrow()
            .rows
            .get(index)
            .map(|s| s.url.clone())
    }
}
impl Drop for Dropdown {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() && IsWindow(self.hwnd) != 0 {
                RemoveWindowSubclass(self.hwnd, Some(proc), 1);
                DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn proc(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        let s = &*(data as *const State);
        let d = s.scale.get();
        match msg {
            WM_NCHITTEST => return HTCLIENT as isize,
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
            WM_ERASEBKGND => return 1,
            WM_MOUSEMOVE | WM_LBUTTONDOWN => {
                if msg == WM_MOUSEMOVE {
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    let here = Some((pt.x, pt.y));
                    if s.pointer.replace(here) == here {
                        return 0;
                    }
                }
                let y = (((l >> 16) as i16 as f64) / d).floor() as i32;
                let mut list = s.list.borrow_mut();
                if let Some(i) = list.at(y) {
                    if msg == WM_LBUTTONDOWN {
                        PostMessageW(GetWindow(h, GW_OWNER), PICK, i, s.serial.get() as isize);
                    } else if list.selected != Some(i) {
                        list.selected = Some(i);
                        InvalidateRect(h, null(), 0);
                    }
                }
                return 0;
            }
            WM_MOUSEWHEEL => {
                s.list.borrow_mut().step((w >> 16) as i16 > 0);
                InvalidateRect(h, null(), 0);
                return 0;
            }
            WM_PAINT => {
                let list = s.list.borrow();
                let p = palette(s.dark.get());
                let width = s.width.get();
                let height = ROW * list.visible as i32 + 8;
                let mut panel = surface::canvas();
                panel.rect((-1, -1, width + 2, height + 2), 0, p.line);
                panel.rect((1, 1, width - 2, height - 2), 10, p.bar);
                for (j, r) in list
                    .rows
                    .iter()
                    .skip(list.first)
                    .take(list.visible)
                    .enumerate()
                {
                    let top = 4 + j as i32 * ROW;
                    if list.selected == Some(list.first + j) {
                        panel.rect((4, top, width - 8, ROW), 8, p.tint);
                    }
                    panel.text(
                        (14, top + 1, width - 28, 21),
                        &r.title,
                        14,
                        p.ink,
                        true,
                        false,
                    );
                    panel.text(
                        (14, top + 21, width - 28, 18),
                        &r.label,
                        12,
                        p.accent,
                        false,
                        false,
                    );
                }
                drop(list);
                surface::paint(h, d, &panel.marks);
                return 0;
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(h, Some(proc), id);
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
    fn native_dropdown_selects_and_rejects_clicks_from_a_previous_query() {
        unsafe {
            let owner = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                10,
                10,
                460,
                200,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!owner.is_null());
            let popup = Dropdown::new(owner);
            let area = (0, 0, 360, 30);
            popup.show(owner, area, 1., false, suggest::suggest("git", &[], &[]));
            assert!(popup.visible());
            assert_eq!(
                SendMessageW(popup.hwnd, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATE as isize
            );
            popup.step(false);
            assert_eq!(popup.selected().as_deref(), Some("https://github.com/"));
            SendMessageW(popup.hwnd, WM_LBUTTONDOWN, 0, 8 | (10 << 16));
            let mut click = MSG::default();
            assert_ne!(PeekMessageW(&mut click, owner, PICK, PICK, PM_REMOVE), 0);
            assert_eq!(
                popup.pick(click.wParam, click.lParam as usize),
                popup.selected()
            );
            popup.show(
                owner,
                area,
                1.25,
                true,
                suggest::suggest("google", &[], &[]),
            );
            assert!(popup.pick(click.wParam, click.lParam as usize).is_none());
            popup.hide();
            assert!(!popup.visible() && popup.selected().is_none());
            drop(popup);
            DestroyWindow(owner);
        }
    }
}
