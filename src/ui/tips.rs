//! One native tooltip per window. Reuse the hit boxes rather than maintaining
//! another layout for icon-only controls. The labels are static, never URLs.
use super::*;
use std::cell::Cell;
use windows_sys::{
    Win32::UI::Controls::{
        TOOLTIPS_CLASSW, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_NEWTOOLRECTW, TTS_NOPREFIX, TTTOOLINFOW,
    },
    core::{PCWSTR, w},
};

const LABELS: [(&str, PCWSTR); 16] = [
    ("downloads", w!("Tải xuống (Ctrl+J)")),
    ("zoom-reset", w!("Đặt lại thu phóng (Ctrl+0)")),
    ("tabs", w!("Danh sách tab (Ctrl+B)")),
    ("back", w!("Quay lại (Alt+←)")),
    ("forward", w!("Tiến tới (Alt+→)")),
    ("reload", w!("Tải lại (F5)")),
    ("stop", w!("Dừng tải")),
    ("bookmark", w!("Thêm hoặc bỏ dấu trang (Ctrl+D)")),
    ("urban", w!("Urban VPN")),
    ("provider-help", w!("Hướng dẫn Urban VPN")),
    ("proxy", w!("Proxy và DNS của hồ sơ")),
    ("adblock", w!("Chặn quảng cáo trên trang này")),
    ("ram", w!("Quản lý RAM")),
    ("theme", w!("Giao diện · Theo hệ thống, Sáng, Tối")),
    ("profile", w!("Hồ sơ")),
    ("menu", w!("Menu Hasaki (F10)")),
];

const DOCK_LABELS: [(&str, PCWSTR); 1] = [("clear", w!("Xóa danh sách"))];
pub(super) type DockTips = Tips<{ DOCK_LABELS.len() }>;

pub struct Tips<const N: usize = { LABELS.len() }> {
    handle: HWND,
    owner: HWND,
    bounds: Cell<[Box2; N]>,
}
impl Tips {
    pub fn new(owner: HWND) -> Self {
        Self::create(owner, &LABELS)
    }
    pub fn sync(&self, hits: &[Hit], scale: f64) {
        let toolbar = hits.iter().filter(|Hit((_, y, _, _), command)| {
            *y < scene::BAR && (*y >= scene::STRIP || command == "tabs")
        });
        self.update(toolbar, scale, &LABELS);
    }
}

impl DockTips {
    pub(super) fn dock(owner: HWND) -> Self {
        Self::create(owner, &DOCK_LABELS)
    }
    pub(super) fn sync(&self, hits: &[Hit], scale: f64) {
        self.update(hits.iter(), scale, &DOCK_LABELS);
    }
    pub(super) fn close(&self) {
        // A child dock's popup can be owned by the browser's top-level window.
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
        }
    }
}

impl<const N: usize> Tips<N> {
    fn create(owner: HWND, labels: &[(&str, PCWSTR); N]) -> Self {
        unsafe {
            let handle = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                TOOLTIPS_CLASSW,
                null(),
                WS_POPUP | TTS_NOPREFIX,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                null_mut(),
                null(),
            );
            let tips = Self {
                handle,
                owner,
                bounds: Cell::new([(0, 0, 0, 0); N]),
            };
            if !handle.is_null() {
                for (i, &(_, label)) in labels.iter().enumerate() {
                    tips.send(i, label, (0, 0, 0, 0), TTM_ADDTOOLW);
                }
            }
            tips
        }
    }
    fn send(&self, i: usize, label: PCWSTR, (left, top, right, bottom): Box2, message: u32) {
        let tool = TTTOOLINFOW {
            cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32,
            hwnd: self.owner,
            uFlags: TTF_SUBCLASS,
            uId: i + 1,
            rect: RECT {
                left,
                top,
                right,
                bottom,
            },
            lpszText: label.cast_mut(),
            ..Default::default()
        };
        unsafe {
            SendMessageW(self.handle, message, 0, &tool as *const _ as isize);
        }
    }
    fn update<'a>(
        &self,
        hits: impl Iterator<Item = &'a Hit>,
        scale: f64,
        labels: &[(&str, PCWSTR); N],
    ) {
        if self.handle.is_null() {
            return;
        }
        let mut next = [(0, 0, 0, 0); N];
        for Hit((x, y, w, h), command) in hits {
            if let Some(i) = labels.iter().position(|(key, _)| *key == command) {
                next[i] = (
                    px(*x, scale),
                    px(*y, scale),
                    px(x + w, scale),
                    px(y + h, scale),
                );
            }
        }
        let previous = self.bounds.replace(next);
        for (i, area) in next.into_iter().enumerate() {
            if area != previous[i] {
                self.send(i, labels[i].1, area, TTM_NEWTOOLRECTW);
            }
        }
    }
}
