//! A short, scrollable download list. The modal loop refreshes live operations
//! itself, even while the parent Tao window is waiting for the user's choice.
use super::{surface::*, *};
use crate::desktop::Download;
use std::cell::{Cell, RefCell};

const WIDTH: i32 = 394;
const ROW: i32 = 76;
const HEADER: i32 = 46;
const PAGE: usize = 4;
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Open,
    Folder,
    Cancel,
}
struct Shelf {
    rows: RefCell<Vec<Download>>,
    scale: f64,
    dark: bool,
    first: Cell<usize>,
    selected: Cell<usize>,
    result: Cell<Option<(usize, Action)>>,
}
impl Shelf {
    fn height(&self) -> i32 {
        HEADER + 10 + ROW * self.rows.borrow().len().clamp(1, PAGE) as i32
    }
    fn move_by(&self, delta: isize) {
        let len = self.rows.borrow().len();
        let next = self
            .selected
            .get()
            .saturating_add_signed(delta)
            .min(len.saturating_sub(1));
        self.selected.set(next);
        self.first.set(
            self.first
                .get()
                .min(next)
                .max((next + 1).saturating_sub(PAGE)),
        );
    }
    fn activate(&self, h: HWND, i: usize, folder: bool) {
        let rows = self.rows.borrow();
        let Some(row) = rows.get(i) else { return };
        let action = if row.done {
            if folder { Action::Folder } else { Action::Open }
        } else if row.op.is_some() && !folder {
            Action::Cancel
        } else {
            return;
        };
        self.result.set(Some((rows.len() - 1 - i, action)));
        unsafe {
            EndDialog(h, 1);
        }
    }
    fn draw(&self, h: HWND) {
        let mut s = canvas();
        let p = palette(self.dark);
        let height = self.height();
        s.rect((-1, -1, WIDTH + 2, height + 2), 0, p.line);
        s.rect((1, 1, WIDTH - 2, height - 2), 12, p.bar);
        let rows = self.rows.borrow();
        s.icon("downloads", 24, 23, p.accent, 0.83);
        s.text((44, 6, 245, 34), "Tệp tải xuống", 16, p.ink, true, false);
        s.icon("close", WIDTH - 23, 23, p.soft, 0.72);
        if rows.is_empty() {
            s.text(
                (16, HEADER, WIDTH - 32, ROW),
                "Chưa có tệp tải xuống",
                14,
                p.soft,
                false,
                true,
            );
        } else {
            s.text(
                (290, 9, 55, 28),
                &format!("{}/{}", self.selected.get() + 1, rows.len()),
                12,
                p.soft,
                false,
                true,
            );
        }
        for (slot, row) in rows.iter().skip(self.first.get()).take(PAGE).enumerate() {
            let y = HEADER + slot as i32 * ROW;
            s.rect(
                (9, y, WIDTH - 18, ROW - 4),
                9,
                if self.first.get() + slot == self.selected.get() {
                    p.tint
                } else {
                    p.field
                },
            );
            let name =
                gio::clean_label(&row.path.file_name().unwrap_or_default().to_string_lossy());
            s.text((19, y + 4, WIDTH - 38, 24), &name, 13, p.ink, true, false);
            let running = row.op.is_some();
            let status = if row.done {
                "Hoàn tất".into()
            } else if running {
                row.progress
                    .map_or_else(|| "Đang tải…".into(), |v| format!("Đang tải · {v}%"))
            } else {
                "Đã dừng".into()
            };
            s.text((19, y + 31, 144, 28), &status, 12, p.soft, false, false);
            if running || row.done {
                s.rect((174, y + 30, 80, 29), 8, p.bar);
                s.text(
                    (174, y + 30, 80, 29),
                    if running { "Hủy tải" } else { "Mở tệp" },
                    12,
                    p.ink,
                    true,
                    true,
                );
            }
            if row.done {
                s.rect((260, y + 30, 113, 29), 8, p.bar);
                s.text((260, y + 30, 113, 29), "Mở thư mục", 12, p.ink, true, true);
            }
            if running {
                s.rect((19, y + 63, WIDTH - 38, 3), 1, p.line);
                if let Some(n) = row.progress {
                    s.rect(
                        (19, y + 63, ((WIDTH - 38) * i32::from(n) / 100).max(1), 3),
                        1,
                        p.accent,
                    );
                }
            }
        }
        surface::paint(h, self.scale, &s.marks);
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(h, GWLP_USERDATA, l);
        }
        let Some(s) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Shelf).as_ref() else {
            return 0;
        };
        match msg {
            WM_INITDIALOG => {
                let mut at = POINT::default();
                let owner = GetWindow(h, GW_OWNER);
                let mut rect = RECT::default();
                GetClientRect(owner, &mut rect);
                at.x = rect.right - px(WIDTH + 10, s.scale);
                at.y = px(scene::BAR + 4, s.scale);
                ClientToScreen(owner, &mut at);
                let (width, height) = (px(WIDTH, s.scale), px(s.height(), s.scale));
                SetWindowTextW(h, wide("Tệp tải xuống").as_ptr());
                corners(h, width, height, px(12, s.scale));
                place(h, at.x, at.y, width, height, false);
                dismiss_outside(h, false);
                SetTimer(h, 1, 250, None);
                SetFocus(h);
                return 0;
            }
            WM_TIMER if w == 1 => {
                let mut active = false;
                for row in s.rows.borrow_mut().iter_mut().filter(|r| r.op.is_some()) {
                    row.poll();
                    active = true;
                }
                if !active {
                    KillTimer(h, 1);
                }
                InvalidateRect(h, null(), 0);
            }
            WM_LBUTTONUP => {
                let dip = |n: i16| (n as f64 / s.scale).floor() as i32;
                let (x, y) = (dip(l as i16), dip((l >> 16) as i16));
                if y < HEADER {
                    if x > WIDTH - 43 {
                        EndDialog(h, 0);
                    }
                } else {
                    let i = s.first.get() + ((y - HEADER) / ROW) as usize;
                    if i < s.rows.borrow().len() {
                        s.selected.set(i);
                        if (30..59).contains(&((y - HEADER) % ROW))
                            && ((174..254).contains(&x) || (260..373).contains(&x))
                        {
                            s.activate(h, i, x >= 260);
                        }
                        InvalidateRect(h, null(), 0);
                    }
                }
            }
            WM_MOUSEWHEEL | WM_KEYDOWN => {
                if msg == WM_MOUSEWHEEL {
                    s.move_by(-((w >> 16) as i16).signum() as isize);
                } else {
                    match w as u16 {
                        VK_ESCAPE => {
                            EndDialog(h, 0);
                        }
                        VK_UP => s.move_by(-1),
                        VK_DOWN => s.move_by(1),
                        VK_RETURN
                            if s.rows
                                .borrow()
                                .get(s.selected.get())
                                .is_some_and(|r| r.done) =>
                        {
                            s.activate(h, s.selected.get(), GetKeyState(VK_SHIFT as i32) < 0)
                        }
                        _ => return 0,
                    }
                }
                InvalidateRect(h, null(), 0);
            }
            WM_COMMAND | WM_CLOSE => {
                EndDialog(h, 0);
            }
            WM_ERASEBKGND => return 1,
            WM_PAINT => s.draw(h),
            WM_NCDESTROY => {
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                return 0;
            }
            _ => return 0,
        }
        1
    }
}
pub fn show(owner: HWND, dark: bool, scale: f64, rows: &[Download]) -> Option<(usize, Action)> {
    let shelf = Shelf {
        rows: RefCell::new(rows.iter().rev().cloned().collect()),
        dark,
        scale,
        first: Cell::new(0),
        selected: Cell::new(0),
        result: Cell::new(None),
    };
    modal(owner, Some(proc), &shelf, WS_EX_LAYERED);
    shelf.result.get()
}
