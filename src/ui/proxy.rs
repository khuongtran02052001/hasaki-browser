//! A GDI+ settings surface. Only the host:port EDIT and keyboard navigation are system controls.
use super::{surface::*, *};
use gio::profile::{Dns, Network};
use gio::scene::{
    menu::WIDTH,
    network::{
        self, APPLY, BUTTONS, CHECK, CLOSE, DIRECT, DNS, DNS_LAST, HEIGHT, HTTP, INPUT_RECT, SOCKS,
    },
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows_sys::Win32::UI::Controls::{ODS_FOCUS, ODS_SELECTED};
use wry::WebView;
const INPUT: i32 = 13;
const SCHEMES: [&str; 3] = ["", "http", "socks5"];
type Check<'a> = dyn FnMut(HWND, Rc<RefCell<String>>) -> Option<WebView> + 'a;
struct Settings<'a> {
    d: f64,
    dark: bool,
    anchor: POINT,
    mode: Cell<i32>,
    dns: Cell<Dns>,
    text: String,
    font: HFONT,
    ip: Rc<RefCell<String>>,
    check: RefCell<&'a mut Check<'a>>,
    probe: RefCell<Option<WebView>>,
    result: RefCell<Option<Network>>,
}
fn select_mode(h: HWND, s: &Settings<'_>, mode: i32) {
    s.mode.set(mode);
    unsafe {
        for id in [DIRECT, HTTP, SOCKS] {
            InvalidateRect(GetDlgItem(h, id), null(), 0);
        }
    }
}
unsafe extern "system" fn dialog(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(h, GWLP_USERDATA, l);
        }
        let Some(s) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Settings<'_>).as_ref() else {
            return 0;
        };
        let p = palette(s.dark);
        let d = s.d;
        let scale = |v| px(v, d);
        match msg {
            WM_INITDIALOG => {
                let (width, height) = (scale(WIDTH), scale(HEIGHT));
                place(h, s.anchor.x, s.anchor.y, width, height, false);
                corners(h, width, height, scale(14));
                SetWindowTextW(h, wide("Proxy & DNS · Hasaki").as_ptr());
                for (id, label, area) in BUTTONS[..3].iter().copied() {
                    button(h, d, id, label, area);
                }
                let (x, y, w, hg) = INPUT_RECT;
                let input = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    wide(&s.text).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                    scale(x),
                    scale(y),
                    scale(w),
                    scale(hg),
                    h,
                    INPUT as usize as _,
                    null_mut(),
                    null(),
                );
                SendMessageW(input, WM_SETFONT, s.font as usize, 1);
                SendMessageW(
                    input,
                    windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                    270,
                    0,
                );
                SendMessageW(
                    input,
                    windows_sys::Win32::UI::Controls::EM_SETCUEBANNER,
                    1,
                    wide("host:port").as_ptr() as isize,
                );
                for (id, label, area) in BUTTONS[3..].iter().copied() {
                    button(h, d, id, label, area);
                }
                select_mode(h, s, s.mode.get());
                dismiss_outside(h, false);
                SetFocus(input);
                SendMessageW(input, EM_SETSEL, 0, -1);
                return 0;
            }
            WM_CTLCOLOREDIT => {
                let dc = w as HDC;
                SetTextColor(dc, rgb(p.ink));
                SetBkColor(dc, rgb(p.field));
                SetDCBrushColor(dc, rgb(p.field));
                return GetStockObject(DC_BRUSH) as isize;
            }
            WM_DRAWITEM if l != 0 => {
                let item = &*(l as *const windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT);
                let id = item.CtlID as i32;
                let selected = if (DNS..=DNS_LAST).contains(&id) {
                    s.dns.get() == Dns::OPTIONS[(id - DNS) as usize]
                } else {
                    id == s.mode.get()
                };
                let mut scene = canvas();
                scene.rect((-1, -1, 130, 58), 0, p.bar);
                network::button(
                    &mut scene,
                    p,
                    id,
                    selected,
                    item.itemState & ODS_FOCUS != 0,
                    item.itemState & ODS_SELECTED != 0,
                    (0, 0),
                );
                SetBkMode(item.hDC, TRANSPARENT as i32);
                Tile {
                    dc: item.hDC,
                    scale: d,
                    ox: 0,
                    oy: 0,
                    w: item.rcItem.right,
                    h: item.rcItem.bottom,
                }
                .draw(&scene.marks);
            }
            WM_COMMAND
                if (w >> 16) as u32 == EN_CHANGE
                    && w as u16 as i32 == INPUT
                    && !GetDlgItem(h, APPLY).is_null() =>
            {
                let mut buf = [0; 271];
                let n = GetDlgItemTextW(h, INPUT, buf.as_mut_ptr(), 271);
                let value = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
                if value.trim_start().starts_with("socks5://") {
                    select_mode(h, s, SOCKS);
                } else if value.trim_start().starts_with("http://")
                    || (s.mode.get() == DIRECT && !value.trim().is_empty())
                {
                    select_mode(h, s, HTTP);
                }
            }
            WM_COMMAND if w >> 16 == 0 => match w as u16 as i32 {
                id @ DIRECT..=SOCKS => {
                    select_mode(h, s, id);
                    // A pasted scheme must not override a subsequent tile choice.
                    if id != DIRECT {
                        let mut buf = [0; 271];
                        let n = GetDlgItemTextW(h, INPUT, buf.as_mut_ptr(), 271);
                        let text = String::from_utf16_lossy(&buf[..n as usize]);
                        if let Some((scheme, addr)) = text.trim().split_once("://")
                            && matches!(scheme.to_ascii_lowercase().as_str(), "socks5" | "http")
                        {
                            SetDlgItemTextW(h, INPUT, wide(addr).as_ptr());
                        }
                        SetFocus(GetDlgItem(h, INPUT));
                    }
                }
                id @ DNS..=DNS_LAST => {
                    s.dns.set(Dns::OPTIONS[(id - DNS) as usize]);
                    for id in DNS..=DNS_LAST {
                        InvalidateRect(GetDlgItem(h, id), null(), 0);
                    }
                }
                CHECK => {
                    if let Ok(mut check) = s.check.try_borrow_mut() {
                        *s.ip.borrow_mut() = "Đang kiểm tra…".into();
                        InvalidateRect(h, null(), 0);
                        let probe = check(h, s.ip.clone());
                        if probe.is_none() {
                            *s.ip.borrow_mut() = "Không kiểm tra được IP".into();
                        }
                        s.probe.replace(probe);
                        InvalidateRect(h, null(), 0);
                    }
                }
                APPLY | IDOK => {
                    let mut text = [0; 271];
                    let n = GetDlgItemTextW(h, INPUT, text.as_mut_ptr(), 271);
                    let addr = String::from_utf16_lossy(&text[..n as usize]);
                    let mode = SCHEMES[(s.mode.get() - DIRECT) as usize];
                    match Network::quick(mode, &addr, s.dns.get()) {
                        Ok(config) => {
                            s.result.replace(Some(config));
                            EndDialog(h, 1);
                        }
                        Err(e) => info(h, e),
                    }
                }
                network::BACK => {
                    EndDialog(h, -2);
                }
                IDCANCEL | CLOSE => {
                    EndDialog(h, 0);
                }
                _ => return 0,
            },
            WM_CLOSE => {
                EndDialog(h, 0);
            }
            WM_PAINT => {
                let panel = network::panel(p, &s.ip.borrow());
                surface::paint(h, d, &panel.marks);
            }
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
pub fn show(
    parent: HWND,
    d: f64,
    dark: bool,
    net: &Network,
    check: &mut Check<'_>,
) -> Option<Network> {
    let (pt, _) = flyout::bounds(parent, flyout::Anchor::Right, d)?;
    let (scheme, addr) = net.last_proxy().split_once("://").unwrap_or(("http", ""));
    let last = if scheme == "socks5" { SOCKS } else { HTTP };
    let s = Settings {
        d,
        dark,
        anchor: pt,
        mode: Cell::new(if net.proxy().is_empty() { DIRECT } else { last }),
        dns: Cell::new(net.dns),
        text: addr.into(),
        font: font("Segoe UI", 15, d, false),
        ip: Rc::new(RefCell::new("IP đang dùng · ipify".into())),
        check: RefCell::new(check),
        probe: RefCell::default(),
        result: RefCell::default(),
    };
    let ok = modal(parent, Some(dialog), &s, WS_EX_TOOLWINDOW | WS_EX_LAYERED);
    unsafe {
        DeleteObject(s.font);
    }
    if ok == -2 {
        flyout::back(parent);
    }
    if ok == 1 { s.result.into_inner() } else { None }
}
