//! The same native scene can be hosted by a child or an owned overlapped
//! window. Only the window is replaced when changing hosts, never the session.
use super::*;
use crate::dock::{Message, Model, SendEvent, draw};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};
use windows_sys::Win32::UI::{
    Controls::{EM_SETLIMITTEXT, WM_MOUSELEAVE},
    HiDpi::GetDpiForWindow,
};

struct State {
    model: Rc<RefCell<Model>>,
    send: SendEvent,
    filter: HWND,
    detail: HWND,
    floating: bool,
    mouse: Cell<(i32, i32)>,
    drag: Cell<Option<(i32, i32)>>,
    hits: RefCell<Vec<Hit>>,
    tips: OnceCell<tips::DockTips>,
    text: RefCell<String>,
    scale: Cell<f64>,
    font: Cell<HFONT>,
    editing: Cell<bool>,
    measuring: Cell<bool>,
}
pub(crate) struct DockWindow {
    hwnd: HWND,
    state: Box<State>,
}
fn scale(h: HWND) -> f64 {
    (unsafe { GetDpiForWindow(h) } as f64 / 96.).max(1.)
}
fn size(h: HWND, d: f64) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(h, &mut r);
    }
    (
        (r.right as f64 / d).round() as i32,
        (r.bottom as f64 / d).round() as i32,
    )
}
fn text(h: HWND) -> String {
    let mut buf = [0; 513];
    let len = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len as usize])
}
impl DockWindow {
    pub(crate) fn new(
        owner: HWND,
        floating: bool,
        model: Rc<RefCell<Model>>,
        send: SendEvent,
    ) -> Option<Self> {
        if !graphics_ready() {
            return None;
        }
        let d = scale(owner);
        unsafe {
            let style = if floating {
                WS_OVERLAPPEDWINDOW
            } else {
                WS_CHILD
            };
            let h = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("Hasaki Dev Dock").as_ptr(),
                style | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | 0x100, // SS_NOTIFY
                if floating { CW_USEDEFAULT } else { 0 },
                0,
                px(760, d),
                px(550, d),
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            if h.is_null() {
                return None;
            }
            let edit = |style: u32| {
                CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    null(),
                    WS_CHILD | WS_TABSTOP | style,
                    0,
                    0,
                    0,
                    0,
                    h,
                    null_mut(),
                    null_mut(),
                    null(),
                )
            };
            let filter = edit(ES_AUTOHSCROLL as u32);
            let detail = edit((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32 | WS_VSCROLL);
            let state = Box::new(State {
                model,
                send,
                filter,
                detail,
                floating,
                mouse: Cell::new((-1, -1)),
                drag: Cell::new(None),
                hits: RefCell::default(),
                tips: OnceCell::new(),
                text: RefCell::default(),
                scale: Cell::new(0.),
                font: Cell::new(null_mut()),
                editing: Cell::new(false),
                measuring: Cell::new(false),
            });
            if filter.is_null()
                || detail.is_null()
                || SetWindowSubclass(h, Some(proc), 1, &*state as *const State as usize) == 0
            {
                DestroyWindow(h);
                return None;
            }
            SendMessageW(filter, EM_SETLIMITTEXT, 512, 0);
            // Install TTF_SUBCLASS after the dock subclass so it sees pointer messages.
            state.tips.get_or_init(|| tips::DockTips::dock(h));
            for child in [filter, detail] {
                SetWindowSubclass(child, Some(key_proc), 1, &*state as *const State as usize);
            }
            Some(Self { hwnd: h, state })
        }
    }
    pub(crate) fn place(&self, pixels: Option<Box2>) {
        unsafe {
            if self.state.floating {
                if IsWindowVisible(self.hwnd) == 0 {
                    ShowWindow(self.hwnd, SW_SHOWNORMAL);
                }
                return;
            }
            // A WS_CHILD moves with its parent. Never convert to screen coordinates
            // or recreate it because a resize briefly leaves too little space.
            let Some((x, y, w, h)) = pixels.filter(|r| r.2 > 0 && r.3 > 0) else {
                ShowWindow(self.hwnd, SW_HIDE);
                return;
            };
            let parent = GetParent(self.hwnd);
            if parent.is_null() || IsIconic(parent) != 0 {
                return;
            }
            let mut r = RECT::default();
            GetWindowRect(self.hwnd, &mut r);
            let mut point = POINT {
                x: r.left,
                y: r.top,
            };
            ScreenToClient(parent, &mut point);
            let same = (point.x, point.y, r.right - r.left, r.bottom - r.top) == (x, y, w, h);
            if same && IsWindowVisible(self.hwnd) != 0 && GetTopWindow(parent) == self.hwnd {
                return;
            }
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER;
            SetWindowPos(self.hwnd, HWND_TOP, x, y, w, h, flags);
        }
    }
    pub(crate) fn sync(&self) {
        let s = &self.state;
        let (query, detail, dark, measure) = {
            let m = s.model.borrow();
            (
                m.query.clone(),
                m.detail_text()
                    .replace('\0', "�")
                    .replace("\r\n", "\n")
                    .replace('\n', "\r\n"),
                m.dark as i32,
                m.tab == 3,
            )
        };
        unsafe {
            if s.floating {
                DwmSetWindowAttribute(
                    self.hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                    (&dark as *const i32).cast(),
                    4,
                );
            }
            if measure != s.measuring.replace(measure) {
                if measure {
                    SetTimer(self.hwnd, 1, 1500, None);
                } else {
                    KillTimer(self.hwnd, 1);
                }
            }
            if query != text(s.filter) {
                s.editing.set(true);
                SetWindowTextW(s.filter, wide(&query).as_ptr());
                s.editing.set(false);
            }
            if *s.text.borrow() != detail {
                SetWindowTextW(s.detail, wide(&detail).as_ptr());
                s.text.replace(detail);
            }
            s.position(self.hwnd);
            InvalidateRect(s.filter, null(), 1);
            InvalidateRect(s.detail, null(), 1);
        }
        self.invalidate();
    }
    pub(crate) fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
}
impl Drop for DockWindow {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                KillTimer(self.hwnd, 1);
                DestroyWindow(self.hwnd);
            }
            DeleteObject(self.state.font.get());
        }
    }
}

impl State {
    fn position(&self, h: HWND) {
        let d = scale(h);
        let (w, height) = size(h, d);
        let (filter, detail) = draw::fields(&self.model.borrow(), w, height);
        unsafe {
            if self.scale.replace(d) != d {
                let next = font("Consolas", 13, d, false);
                for field in [self.filter, self.detail] {
                    SendMessageW(field, WM_SETFONT, next as usize, 0);
                }
                DeleteObject(self.font.replace(next));
            }
            for (field, bounds) in [(self.filter, filter), (self.detail, detail)] {
                if let Some((x, y, width, height)) = bounds {
                    SetWindowPos(
                        field,
                        null_mut(),
                        px(x, d),
                        px(y, d),
                        px(width, d),
                        px(height, d),
                        SWP_SHOWWINDOW | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                } else {
                    ShowWindow(field, SW_HIDE);
                }
            }
        }
    }
    fn key(&self, key: usize) -> bool {
        let down = |key| unsafe { GetKeyState(key as i32) < 0 };
        let ctrl = down(VK_CONTROL) && down(VK_SHIFT);
        let cmd = match key as u16 {
            VK_F12 => "full",
            0x49 if ctrl => "full",
            0x44 if ctrl => "close",
            _ => return false,
        };
        (self.send)(Message::Action(cmd.into()));
        true
    }
}

unsafe extern "system" fn key_proc(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        let s = &*(data as *const State);
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(h, Some(key_proc), id);
        }
        if msg == WM_KEYDOWN {
            if s.key(w) {
                return 0;
            }
            if w == 0x41 && GetKeyState(VK_CONTROL as i32) < 0 {
                SendMessageW(h, EM_SETSEL, 0, -1);
                return 0;
            }
        }
        DefSubclassProc(h, msg, w, l)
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
        let d = scale(h);
        match msg {
            WM_NCHITTEST if !s.floating => return HTCLIENT as isize,
            WM_NCHITTEST => return DefWindowProcW(h, msg, w, l),
            WM_ERASEBKGND => return 1,
            WM_GETMINMAXINFO if s.floating && l != 0 => {
                (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                    x: px(362, d),
                    y: px(275, d),
                };
                return 0;
            }
            WM_DPICHANGED if s.floating && l != 0 => {
                let r = &*(l as *const RECT);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                s.position(h);
                return 0;
            }
            WM_SIZE | WM_DPICHANGED_AFTERPARENT => {
                s.position(h);
                InvalidateRect(h, null(), 0);
                return 0;
            }
            WM_KEYDOWN if s.key(w) => return 0,
            WM_TIMER if w == 1 => {
                (s.send)(Message::Measure);
                return 0;
            }
            WM_CLOSE => {
                (s.send)(Message::Action("close".into()));
                return 0;
            }
            WM_COMMAND
                if l as HWND == s.filter && (w >> 16) as u32 == EN_CHANGE && !s.editing.get() =>
            {
                (s.send)(Message::Query(text(s.filter)));
                return 0;
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC
                if l as HWND == s.filter || l as HWND == s.detail =>
            {
                let p = palette(s.model.borrow().dark);
                let dc = w as HDC;
                SetTextColor(dc, rgb(p.ink));
                SetBkColor(dc, rgb(p.field));
                SetDCBrushColor(dc, rgb(p.field));
                return GetStockObject(DC_BRUSH) as isize;
            }
            WM_PAINT => {
                let (width, height) = size(h, d);
                let panel = draw::draw(&s.model.borrow(), width, height, s.mouse.get());
                if let Some(tips) = s.tips.get() {
                    tips.sync(&panel.hits, d);
                }
                s.hits.replace(panel.hits);
                surface::paint_panel(h, d, &panel.marks, true);
                return 0;
            }
            WM_MOUSEWHEEL => {
                let cmd = if (w >> 16) as i16 > 0 { "up" } else { "down" };
                (s.send)(Message::Action(cmd.into()));
                return 0;
            }
            WM_CAPTURECHANGED => s.drag.set(None),
            WM_MOUSELEAVE => {
                s.mouse.set((-1, -1));
                InvalidateRect(h, null(), 0);
                return 0;
            }
            WM_LBUTTONUP if s.drag.take().is_some() => {
                ReleaseCapture();
                return 0;
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN => {
                let point = (
                    (l as i16 as f64 / d) as i32,
                    ((l >> 16) as i16 as f64 / d) as i32,
                );
                if msg == WM_MOUSEMOVE && s.drag.get().is_none() {
                    let previous = s.mouse.replace(point);
                    if previous == (-1, -1) {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut track);
                    }
                    if previous != point {
                        InvalidateRect(h, null(), 0);
                    }
                }
                let (width, height) = size(h, d);
                let side = s.model.borrow().side;
                let grip = match side {
                    1 => point.0 >= width - 5,
                    2 => point.1 < 5,
                    3 => point.0 < 5,
                    _ => false,
                };
                if grip || s.drag.get().is_some() {
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if side == 2 { IDC_SIZENS } else { IDC_SIZEWE },
                    ));
                    let mut cursor = POINT::default();
                    GetCursorPos(&mut cursor);
                    let at = if side == 2 { cursor.y } else { cursor.x };
                    if msg == WM_LBUTTONDOWN {
                        s.drag
                            .set(Some((at, if side == 2 { height } else { width })));
                        SetCapture(h);
                    } else if let Some((origin, base)) = s.drag.get() {
                        let delta = ((at - origin) as f64 / d).round() as i32;
                        (s.send)(Message::Drag(base + if side == 1 { delta } else { -delta }));
                    }
                    return 0;
                }
                if msg == WM_LBUTTONDOWN {
                    // Resolve clicks against current geometry after a resize or tab change.
                    UpdateWindow(h);
                }
                let hit = s
                    .hits
                    .borrow()
                    .iter()
                    .rev()
                    .find(|hit| hit.has(point))
                    .map(|hit| hit.1.clone());
                if msg == WM_LBUTTONDOWN {
                    SetFocus(h);
                    if let Some(cmd) = hit {
                        (s.send)(Message::Action(cmd));
                    }
                } else {
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if hit.is_some() { IDC_HAND } else { IDC_ARROW },
                    ));
                }
                return 0;
            }
            WM_DESTROY => {
                if let Some(tips) = s.tips.get() {
                    tips.close();
                }
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(h, Some(proc), id);
            }
            _ => {}
        }
        DefSubclassProc(h, msg, w, l)
    }
}
