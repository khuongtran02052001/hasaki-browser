//! Shared geometry for the Win32 proxy controls and the offline preview.
use super::{Box2, Palette, Scene, menu};
pub const HEIGHT: i32 = 324;
pub const DIRECT: i32 = 10;
pub const HTTP: i32 = 11;
pub const SOCKS: i32 = 12;
pub const DNS: i32 = 15;
pub const DNS_LAST: i32 = 17;
pub const CHECK: i32 = 18;
pub const APPLY: i32 = 19;
pub const BACK: i32 = 21;
pub const CLOSE: i32 = 20;
pub const CANCEL: i32 = 2; // IDCANCEL
pub const INPUT_RECT: Box2 = (26, 111, 316, 20);
pub const BUTTONS: [(i32, &str, Box2); 11] = [
    (DIRECT, "Trực tiếp", (14, 57, 110, 36)),
    (HTTP, "HTTP", (129, 57, 110, 36)),
    (SOCKS, "SOCKS5", (244, 57, 110, 36)),
    (DNS, "Hệ thống", (14, 172, 110, 52)),
    (DNS + 1, "Cloudflare", (129, 172, 110, 52)),
    (DNS_LAST, "AdGuard", (244, 172, 110, 52)),
    (CHECK, "Kiểm tra IP", (14, 232, 110, 34)),
    (CANCEL, "Hủy", (141, 277, 86, 36)),
    (APPLY, "Áp dụng", (233, 277, 121, 36)),
    (BACK, "Menu chính", (9, 7, 30, 30)),
    (CLOSE, "Đóng", (329, 7, 30, 30)),
];
pub fn panel(p: Palette, ip: &str) -> Scene {
    let mut s = menu::background("Proxy & DNS · Hasaki", HEIGHT, p, true);
    s.rect((12, 55, 344, 40), 11, p.field);
    s.rect((16, 102, 336, 38), 9, p.hover);
    s.rect((17, 103, 334, 36), 8, p.field);
    s.text((18, 145, 330, 24), "DNS qua HTTPS", 13, p.ink, true, false);
    s.text((136, 232, 219, 34), ip, 12, p.soft, false, false);
    s.rect((1, 270, menu::WIDTH - 2, 1), 0, p.line);
    s
}
pub fn button(
    s: &mut Scene,
    p: Palette,
    id: i32,
    selected: bool,
    focus: bool,
    pressed: bool,
    origin: (i32, i32),
) {
    let Some((_, label, (_, _, w, h))) = BUTTONS.iter().copied().find(|v| v.0 == id) else {
        return;
    };
    let (x, y) = origin;
    let segmented = matches!(id, DIRECT | HTTP | SOCKS);
    let base = if segmented { p.field } else { p.bar };
    s.rect((x, y, w, h), 0, base);
    if matches!(id, CLOSE | BACK) {
        if focus || pressed {
            s.rect((x, y, w, h), 8, p.hover);
        }
        s.icon(
            if id == BACK { "back" } else { "close" },
            x + w / 2,
            y + h / 2,
            p.soft,
            0.76,
        );
        return;
    }
    let border = if selected || focus {
        p.accent
    } else if (DNS..=DNS_LAST).contains(&id) {
        p.line
    } else {
        base
    };
    let fill = if pressed {
        p.hover
    } else if id == APPLY {
        p.accent
    } else if selected {
        p.tint
    } else {
        p.field
    };
    let ink = if pressed {
        p.ink
    } else if id == APPLY {
        p.bar
    } else if selected {
        p.accent
    } else {
        p.ink
    };
    s.rect((x, y, w, h), 9, border);
    s.rect((x + 1, y + 1, w - 2, h - 2), 8, fill);
    if (DNS..=DNS_LAST).contains(&id) {
        let detail = ["Theo máy", "1.1.1.1", "94.140.14.14"][(id - DNS) as usize];
        s.text((x + 3, y + 5, w - 6, 21), label, 13, ink, true, true);
        s.text(
            (x + 3, y + 25, w - 6, 19),
            detail,
            11,
            if selected { p.accent } else { p.soft },
            false,
            true,
        );
    } else {
        s.text(
            (x + 4, y, w - 8, h),
            label,
            13,
            ink,
            selected || id == APPLY,
            true,
        );
    }
}
