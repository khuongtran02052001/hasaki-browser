//! A temporary Win32 dialog, painted from the same layout as the inspection
//! renderer. Only the visible rows are painted, even for very long tab lists.
use super::{surface::*, *};
use gio::scene::menu::{GAP, Item, Menu, Page, Target, WIDTH};
use std::cell::Cell;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;

pub const MAIN_MENU: u32 = WM_APP + 0x4a5;
pub fn back(owner: HWND) {
    // The preceding modal loop must unwind before opening the next surface.
    unsafe {
        PostMessageW(owner, MAIN_MENU, 0, 0);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Anchor {
    Right,
    Left,
    Pointer,
}

struct Popup<'a> {
    menu: &'a Menu,
    page: Cell<Page>,
    hover: Cell<Option<Target>>,
    pressed: Cell<Option<Target>>,
    pointer: Cell<Option<(i32, i32)>>,
    keyboard: Cell<bool>,
    dark: bool,
    origin: POINT,
    scale: f64,
}
impl Popup<'_> {
    fn at(&self, l: LPARAM) -> Option<Target> {
        let dip = |n: i16| (n as f64 / self.scale).floor() as i32;
        self.menu
            .hit(self.page.get(), dip(l as i16), dip((l >> 16) as i16))
    }
    fn select(&self, h: HWND, target: Option<Target>) {
        if self.hover.replace(target) != target {
            unsafe {
                InvalidateRect(h, null(), 0);
            }
        }
    }
    fn scroll(&self, h: HWND, amount: isize) {
        let old = self.page.get();
        let page = self
            .menu
            .page(old.height, old.first.saturating_add_signed(amount));
        if old != page {
            self.page.set(page);
            self.hover.set(None);
            self.pressed.set(None);
            unsafe {
                InvalidateRect(h, null(), 0);
            }
        }
    }
    fn activate(&self, h: HWND, target: Target) {
        match target {
            Target::Back => unsafe {
                EndDialog(h, -2);
            },
            Target::Close => unsafe {
                EndDialog(h, 0);
            },
            Target::Row(i) => unsafe {
                EndDialog(h, i as isize + 1);
            },
            Target::Up => self.scroll(h, -3),
            Target::Down => self.scroll(h, 3),
        }
    }
    fn key(&self, h: HWND, key: u16) {
        let page = self.page.get();
        let current = self.hover.get();
        let count = self.menu.items.len();
        let step = page.end - page.first;
        let selected = if let Some(Target::Row(i)) = current {
            Some(i)
        } else {
            None
        };
        let next = match key {
            VK_LEFT if self.menu.back => return self.activate(h, Target::Back),
            VK_ESCAPE => return self.activate(h, Target::Close),
            VK_RETURN | VK_SPACE => {
                if let Some(t) = current {
                    self.activate(h, t);
                }
                return;
            }
            VK_HOME => 0,
            VK_END => count - 1,
            VK_PRIOR => selected.unwrap_or(page.first).saturating_sub(step),
            VK_NEXT => (selected.unwrap_or(page.first) + step).min(count - 1),
            VK_TAB if unsafe { GetKeyState(VK_SHIFT as i32) } < 0 => {
                selected.map_or(page.end - 1, |i| (i + count - 1) % count)
            }
            VK_UP => selected.map_or(page.end - 1, |i| (i + count - 1) % count),
            VK_DOWN | VK_TAB => selected.map_or(page.first, |i| (i + 1) % count),
            _ => return,
        };
        self.keyboard.set(true);
        self.page.set(self.menu.reveal(page, next));
        self.select(h, Some(Target::Row(next)));
    }
}

unsafe extern "system" fn dialog(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(h, GWLP_USERDATA, l);
        }
        let Some(s) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Popup<'_>).as_ref() else {
            return 0;
        };
        match msg {
            WM_INITDIALOG => {
                let width = px(WIDTH, s.scale);
                let height = px(s.page.get().height, s.scale);
                SetWindowTextW(h, wide(&s.menu.title).as_ptr());
                place(h, s.origin.x, s.origin.y, width, height, false);
                corners(h, width, height, px(14, s.scale));
                dismiss_outside(h, false);
                SetFocus(h);
                return 0;
            }
            WM_GETDLGCODE => {
                SetWindowLongPtrW(h, DWLP_MSGRESULT as i32, DLGC_WANTALLKEYS as isize);
                return 1;
            }
            WM_KEYDOWN => s.key(h, w as u16),
            WM_COMMAND => match w as u16 as i32 {
                IDCANCEL => s.activate(h, Target::Close),
                IDOK => s.key(h, VK_RETURN),
                _ => return 0,
            },
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                // The window moves while entering. Only physical pointer movement
                // should override a selection made with the keyboard.
                let mut screen = POINT::default();
                GetCursorPos(&mut screen);
                let pos = Some((screen.x, screen.y));
                let prev = s.pointer.replace(pos);
                if prev != pos && (prev.is_some() || !s.keyboard.get()) {
                    s.keyboard.set(false);
                    s.select(h, s.at(l));
                }
            }
            WM_MOUSELEAVE => {
                s.pointer.set(None);
                if !s.keyboard.get() {
                    s.select(h, None);
                }
            }
            WM_LBUTTONDOWN => {
                s.keyboard.set(false);
                let target = s.at(l);
                s.pressed.set(target);
                s.select(h, target);
                SetCapture(h);
            }
            WM_LBUTTONUP => {
                let pressed = s.pressed.take();
                if GetCapture() == h {
                    ReleaseCapture();
                }
                if let Some(t) = s.at(l)
                    && pressed == Some(t)
                {
                    s.activate(h, t);
                }
            }
            WM_CAPTURECHANGED => s.pressed.set(None),
            WM_MOUSEWHEEL => {
                let delta = (w >> 16) as i16;
                s.scroll(h, -3 * delta.signum() as isize);
            }
            WM_CLOSE => s.activate(h, Target::Close),
            WM_PAINT => surface::paint(
                h,
                s.scale,
                &s.menu.paint(s.page.get(), s.dark, s.hover.get()),
            ),
            WM_ERASEBKGND => return 1,
            WM_NCDESTROY => {
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                return 0;
            }
            _ => return 0,
        }
        1
    }
}

// Keep every toolbar panel below the address row even when the bottom
// of the browser falls outside the work area. Context menus follow the pointer.
pub(super) fn bounds(owner: HWND, anchor: Anchor, scale: f64) -> Option<(POINT, i32)> {
    unsafe {
        let mut area = RECT::default();
        if GetClientRect(owner, &mut area) == 0 {
            return None;
        }
        let mut origin = POINT {
            x: if anchor == Anchor::Left {
                px(GAP, scale)
            } else {
                area.right - px(WIDTH + GAP, scale)
            },
            y: px(scene::BAR + GAP, scale),
        };
        let mut room = area.bottom - origin.y - px(GAP, scale);
        if anchor == Anchor::Pointer {
            GetCursorPos(&mut origin);
        } else {
            ClientToScreen(owner, &mut origin);
            let mut mon = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST), &mut mon) != 0 {
                room = room.min(mon.rcWork.bottom - origin.y - px(GAP, scale));
            }
        }
        if GetCapture() == owner {
            ReleaseCapture();
        }
        Some((origin, (room as f64 / scale).floor() as i32))
    }
}

pub fn show(owner: HWND, dark: bool, anchor: Anchor, menu: &Menu) -> Option<usize> {
    if menu.items.is_empty() {
        return None;
    }
    let scale =
        unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(owner).max(96) as f64 / 96. };
    let (origin, available) = bounds(owner, anchor, scale)?;
    let height = menu.height(available);
    let first = menu
        .items
        .iter()
        .position(|item| item.selected)
        .unwrap_or(0);
    let page = menu.reveal(menu.page(height, 0), first);
    let s = Popup {
        menu,
        page: Cell::new(page),
        hover: Cell::new(None),
        pressed: Cell::new(None),
        pointer: Cell::new(None),
        keyboard: Cell::new(false),
        dark,
        origin,
        scale,
    };
    let result = modal(owner, Some(dialog), &s, WS_EX_TOOLWINDOW | WS_EX_LAYERED);
    if result == -2 {
        back(owner);
    }
    usize::try_from(result)
        .ok()?
        .checked_sub(1)
        .filter(|&i| i < menu.items.len())
}

// Older command lists use blank separators and positional IDs. Convert once
// so their actions keep the original IDs while separators can never be picked.
pub fn choose(
    h: HWND,
    dark: bool,
    title: &str,
    icon: &'static str,
    items: &[String],
) -> Option<usize> {
    let mut indices = vec![];
    let mut rows = vec![];
    let mut group = false;
    for (i, label) in items.iter().enumerate() {
        if label.is_empty() {
            group = true;
            continue;
        }
        let mut row = Item::new(icon, label);
        if group {
            row = row.group();
            group = false;
        }
        rows.push(row);
        indices.push(i);
    }
    let menu = Menu::new(title, rows).submenu();
    show(h, dark, Anchor::Right, &menu).map(|i| indices[i])
}
