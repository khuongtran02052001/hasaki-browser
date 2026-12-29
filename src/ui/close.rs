use super::{surface::*, *};

const CLOSE: i32 = 101;
const W: i32 = 464;
const H: i32 = 188;
struct Dialog<'a> {
    title: &'a str,
    detail: &'a str,
    dark: bool,
    scale: f64,
    labels: (&'static str, &'static str),
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(h, GWLP_USERDATA, l);
        }
        let Some(data) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Dialog<'_>).as_ref() else {
            return 0;
        };
        let d = data.scale;
        let p = palette(data.dark);
        match msg {
            WM_INITDIALOG => {
                let mut r = RECT::default();
                GetWindowRect(GetWindow(h, GW_OWNER), &mut r);
                let (width, height) = (px(W, d), px(H, d));
                place(
                    h,
                    (r.left + r.right - width) / 2,
                    (r.top + r.bottom - height) / 2,
                    width,
                    height,
                    false,
                );
                corners(h, width, height, px(12, d));
                let margins = windows_sys::Win32::UI::Controls::MARGINS {
                    cxLeftWidth: 1,
                    cxRightWidth: 1,
                    cyTopHeight: 1,
                    cyBottomHeight: 1,
                };
                DwmExtendFrameIntoClientArea(h, &margins);
                SetWindowTextW(h, wide(data.title).as_ptr());
                let keep = button(h, d, IDCANCEL, data.labels.0, (210, 121, 112, 44));
                button(h, d, CLOSE, data.labels.1, (330, 121, 110, 44));
                SendMessageW(h, DM_SETDEFID, IDCANCEL as usize, 0);
                dismiss_outside(h, true);
                SetFocus(keep);
                return 0;
            }
            WM_COMMAND if w >> 16 == 0 => {
                // Escape and the default Enter action both cancel. Only the close button accepts.
                EndDialog(h, (w as u16 as i32 == CLOSE) as isize);
            }
            WM_CLOSE => {
                EndDialog(h, 0);
            }
            WM_DRAWITEM if l != 0 => {
                let item = &*(l as *const windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT);
                draw_button(item, d, p, item.CtlID == CLOSE as u32, false);
            }
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut s = canvas();
                s.rect((-1, -1, W + 2, H + 2), 0, p.line);
                s.rect((1, 1, W - 2, H - 2), 12, p.bar);
                s.rect((25, 21, 35, 4), 2, p.accent);
                s.text((24, 36, W - 48, 34), data.title, 17, p.ink, true, false);
                s.text((24, 72, W - 48, 26), data.detail, 14, p.soft, false, false);
                surface::paint(h, d, &s.marks);
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                return 0;
            }
            _ => return 0,
        }
        1
    }
}
pub fn close_dialog(owner: HWND, title: &str, detail: &str, dark: bool, scale: f64) -> bool {
    let data = Dialog {
        title,
        detail,
        dark,
        scale,
        labels: ("Giữ lại", "Đóng"),
    };
    graphics_ready() && modal(owner, Some(procedure), &data, WS_EX_LAYERED) == 1
}

pub fn offer_shortcuts(owner: HWND, dark: bool, scale: f64) -> bool {
    let data = Dialog {
        title: "Tạo lối tắt Hasaki Browser?",
        detail: "Thêm vào Desktop và Start Menu của tài khoản này.",
        dark,
        scale,
        labels: ("Để sau", "Tạo lối tắt"),
    };
    graphics_ready() && modal(owner, Some(procedure), &data, WS_EX_LAYERED) == 1
}
