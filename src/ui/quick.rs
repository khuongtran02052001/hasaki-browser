// Modal native palette. The EDIT keeps IME, selection and clipboard behavior.
// WM_PAINT reuses the same GDI+ renderer as the title strip.
use super::*;
use gio::switcher::{Switcher, Target};
use std::cell::RefCell;
struct Popup {
    model: RefCell<Switcher>,
    dark: bool,
    scale: f64,
    font: HFONT,
}
const MOVE: u32 = WM_APP + 27;
const ACCEPT: u32 = WM_APP + 28;
const CANCEL: u32 = WM_APP + 29;
unsafe extern "system" fn keys(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_GETDLGCODE && matches!(w, 13 | 27 | 38 | 40) {
            return DLGC_WANTALLKEYS as isize;
        }
        if msg == WM_KEYDOWN && matches!(w, 13 | 27 | 38 | 40) {
            PostMessageW(
                GetParent(h),
                match w {
                    13 => ACCEPT,
                    27 => CANCEL,
                    _ => MOVE,
                },
                w,
                0,
            );
            return 0;
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(h, Some(keys), id);
        }
        DefSubclassProc(h, msg, w, l)
    }
}
unsafe extern "system" fn dialog(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(h, GWLP_USERDATA, l);
            let state = &*(l as *const Popup);
            let scale = |x| px(x, state.scale);
            let mut area = RECT::default();
            GetWindowRect(GetWindow(h, GW_OWNER), &mut area);
            let (width, height) = (scale(570), scale(364));
            SetWindowPos(
                h,
                null_mut(),
                (area.left + area.right - width) / 2,
                (area.top + area.bottom - height) / 2,
                width,
                height,
                SWP_NOZORDER,
            );
            SetWindowTextW(h, wide("Tìm nhanh · Hasaki").as_ptr());
            let input = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                scale(46),
                scale(20),
                scale(454),
                scale(24),
                h,
                10usize as _,
                null_mut(),
                null(),
            );
            SendMessageW(input, WM_SETFONT, state.font as usize, 1);
            SendMessageW(
                input,
                windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                256,
                0,
            );
            SendMessageW(
                input,
                windows_sys::Win32::UI::Controls::EM_SETCUEBANNER,
                1,
                wide("Tìm tab, dấu trang hoặc lịch sử").as_ptr() as isize,
            );
            SetWindowSubclass(input, Some(keys), 1, 0);
            surface::corners(h, width, height, scale(12));
            surface::dismiss_outside(h, true);
            SetFocus(input);
            return 0;
        }
        let Some(state) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Popup).as_ref() else {
            return 0;
        };
        match msg {
            WM_CTLCOLOREDIT => {
                let p = palette(state.dark);
                let dc = w as HDC;
                SetTextColor(dc, rgb(p.ink));
                SetBkColor(dc, rgb(p.field));
                SetDCBrushColor(dc, rgb(p.field));
                return GetStockObject(DC_BRUSH) as isize;
            }
            WM_COMMAND if w as u16 == 10 && (w >> 16) as u32 == EN_CHANGE => {
                let mut text = [0; 257];
                let n = GetDlgItemTextW(h, 10, text.as_mut_ptr(), 257);
                state
                    .model
                    .borrow_mut()
                    .search(&String::from_utf16_lossy(&text[..n as usize]));
                InvalidateRect(h, null(), 0);
            }
            WM_LBUTTONDOWN => {
                let y = ((l >> 16) as i16 as f64 / state.scale) as i32;
                if (60..330).contains(&y) {
                    let row = state.model.borrow().start() + ((y - 60) / 45) as usize;
                    if state.model.borrow().get(row).is_some() {
                        state.model.borrow_mut().selected = row;
                        EndDialog(h, 1);
                    }
                }
            }
            MOVE | WM_MOUSEWHEEL => {
                let up = if msg == MOVE {
                    w == 38
                } else {
                    (w >> 16) as i16 > 0
                };
                state.model.borrow_mut().step(if up { -1 } else { 1 });
                InvalidateRect(h, null(), 0);
            }
            ACCEPT | WM_COMMAND if msg == ACCEPT || w as u16 == IDOK as u16 => {
                EndDialog(h, 1);
            }
            CANCEL | WM_CLOSE | WM_COMMAND if msg != WM_COMMAND || w as u16 == IDCANCEL as u16 => {
                EndDialog(h, 0);
            }
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let screen = BeginPaint(h, &mut ps);
                let (width, height) = (px(570, state.scale), px(364, state.scale));
                let dc = CreateCompatibleDC(screen);
                let bmp = CreateCompatibleBitmap(screen, width, height);
                if !dc.is_null() && !bmp.is_null() {
                    let old = SelectObject(dc, bmp);
                    SetBkMode(dc, TRANSPARENT as i32);
                    let marks = scene::quick(&state.model.borrow(), state.dark);
                    Tile {
                        dc,
                        scale: state.scale,
                        ox: 0,
                        oy: 0,
                        w: width,
                        h: height,
                    }
                    .draw(&marks);
                    BitBlt(screen, 0, 0, width, height, dc, 0, 0, SRCCOPY);
                    SelectObject(dc, old);
                }
                DeleteObject(bmp);
                DeleteDC(dc);
                EndPaint(h, &ps);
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
pub fn show(parent: HWND, model: Switcher, dark: bool, scale: f64) -> Option<Target> {
    if !graphics_ready() {
        return None;
    }
    let popup = Popup {
        model: RefCell::new(model),
        dark,
        scale,
        font: font("Segoe UI", 15, scale, false),
    };
    let mut words = [0u32; 6];
    let template = DLGTEMPLATE {
        style: WS_POPUP | WS_CLIPCHILDREN | DS_MODALFRAME as u32,
        cx: 250,
        cy: 180,
        ..Default::default()
    };
    let result = unsafe {
        let ptr = words.as_mut_ptr().cast::<DLGTEMPLATE>();
        ptr.write(template);
        let result = DialogBoxIndirectParamW(
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
            ptr,
            parent,
            Some(dialog),
            (&popup as *const Popup) as isize,
        );
        DeleteObject(popup.font);
        result
    };
    if result != 1 {
        return None;
    }
    let model = popup.model.into_inner();
    model.get(model.selected).map(|item| item.target.clone())
}
