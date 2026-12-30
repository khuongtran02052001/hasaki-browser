//! One native flyout layout. Actions retain their source index even when a
//! divider is present, the viewport scrolls or a title is ellipsized.
use super::{Box2, Mark, Palette, Scene, palette};
use crate::theme::Theme;
pub const WIDTH: i32 = 368;
// Keep the full Proxy & DNS panel below the toolbar even at 650 × 420.
pub const GAP: i32 = 5;
const HEADER: i32 = 44;
const ROW: i32 = 30;
const DIVIDER: i32 = 9;
const PAD: i32 = 8;
const FOOTER: i32 = 32;
const CLOSE: Box2 = (WIDTH - 39, 7, 30, 30);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Target {
    Close,
    Back,
    Up,
    Down,
    Row(usize),
}

#[derive(Default)]
pub struct Item {
    pub label: String,
    pub icon: &'static str,
    pub hint: String,
    pub command: &'static str,
    pub selected: bool,
    pub danger: bool,
    pub avatar: Option<u32>,
    group: bool,
}
impl Item {
    pub fn new(icon: &'static str, label: impl Into<String>) -> Self {
        Self {
            icon,
            label: label.into(),
            ..Self::default()
        }
    }
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
    pub fn group(mut self) -> Self {
        self.group = true;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn avatar(mut self, color: u32) -> Self {
        self.avatar = Some(color);
        self
    }
    pub fn command(mut self, command: &'static str) -> Self {
        self.command = command;
        self
    }
}

pub struct Menu {
    pub back: bool,
    pub title: String,
    pub items: Vec<Item>,
}
impl Menu {
    pub fn new(title: &str, items: Vec<Item>) -> Self {
        Self {
            back: false,
            title: title.into(),
            items,
        }
    }
    pub fn submenu(mut self) -> Self {
        self.back = true;
        self
    }
    pub fn library() -> Self {
        Self::new(
            "Tab và dấu trang",
            vec![
                Item::new("list", "Danh sách tab")
                    .hint("Ctrl+B")
                    .command("tabs"),
                Item::new("history", "Mở lại tab vừa đóng")
                    .hint("Ctrl+Shift+T")
                    .command("restore"),
                Item::new("star", "Dấu trang").command("bookmarks").group(),
                Item::new("side", "Thanh dấu trang")
                    .hint("Ctrl+Shift+B")
                    .command("bookmark-bar"),
            ],
        )
        .submenu()
    }
    pub fn main(
        profile: &str,
        proxy: bool,
        ram: Option<usize>,
        downloads: usize,
        dark: bool,
        urban: bool,
        updates: bool,
    ) -> Self {
        let row = |command, icon, label: &str, key: &str| {
            Item::new(icon, label).command(command).hint(key)
        };
        let mut items = vec![
            row("new", "plus", "Tab mới", "Ctrl+T"),
            row("quick", "search", "Tìm nhanh", "Ctrl+K"),
            row("profile", "person", "Hồ sơ", profile).group(),
        ];
        if !urban {
            items.push(row(
                "proxy",
                "globe",
                "Proxy và DNS",
                if proxy { "Proxy" } else { "Trực tiếp" },
            ));
            items.push(row("vault", "key", "Mật khẩu", "Ctrl+Shift+K"));
        }
        items.extend([
            row("shield", "shield", "Bảo mật và dữ liệu", "Ctrl+Shift+P"),
            row("extensions", "apps", "Tiện ích", "Ctrl+Shift+E"),
            row("library", "star", "Tab và dấu trang", "").group(),
            row("history", "history", "Lịch sử", "Ctrl+H"),
            row(
                "downloads",
                "downloads",
                "Tệp tải về",
                &downloads.to_string(),
            ),
            row(
                "ram",
                "ram",
                "Quản lý RAM",
                &ram.map_or_else(String::new, |m| format!("{m} MB")),
            )
            .group(),
            row("sleep", "sleep", "Cho tab nền nghỉ", "Ctrl+Shift+S"),
            row("dock", "terminal", "Hasaki Dev Dock", "Ctrl+Shift+D"),
            row("devtools", "terminal", "DevTools", "F12"),
            row("theme", if dark { "sun" } else { "moon" }, "Giao diện", "").group(),
        ]);
        items.push(row(
            "default-browser",
            "globe",
            "Đặt làm trình duyệt mặc định",
            "",
        ));
        items.push(row(
            "shortcuts",
            "side",
            "Tạo lối tắt Desktop & Start Menu",
            "",
        ));
        if updates {
            items.push(row(
                "check-release",
                "upgrade",
                "Kiểm tra cập nhật Hasaki",
                "",
            ));
        }
        items.push(row(
            "about",
            "info",
            "Giới thiệu Hasaki Browser",
            concat!("v", env!("CARGO_PKG_VERSION")),
        ));
        Self::new("Hasaki Browser", items)
    }
    pub fn theme(current: Theme) -> Self {
        let items = Theme::OPTIONS
            .into_iter()
            .map(|mode| {
                let icon = match mode {
                    Theme::System => "side",
                    Theme::Light => "sun",
                    Theme::Dark => "moon",
                };
                Item::new(icon, mode.label()).selected(mode == current)
            })
            .collect();
        Self::new("Giao diện", items).submenu()
    }
    pub fn profiles(profiles: &[(&str, &str, u32)], active: &str, network: Option<&str>) -> Self {
        let mut items = profiles
            .iter()
            .map(|&(id, label, color)| {
                let current = id.eq_ignore_ascii_case(active);
                Item::new("person", label)
                    .avatar(color)
                    .selected(current)
                    .hint(if current { "Đang dùng" } else { "" })
                    .command("open")
            })
            .collect::<Vec<_>>();
        items.push(
            Item::new("plus", "Tạo hồ sơ mới…")
                .group()
                .command("create"),
        );
        items.push(Item::new("person", "Đổi tên hồ sơ…").command("rename"));
        if let Some(status) = network {
            items.push(
                Item::new("globe", "Proxy và DNS")
                    .hint(status)
                    .command("proxy"),
            );
        }
        if profiles.len() > 1 {
            items.push(Item::new("trash", "Xóa hồ sơ…").danger().command("remove"));
        }
        Self::new("Hồ sơ", items).submenu()
    }
    pub fn profile_extensions(catalog: &crate::addons::Catalog) -> Self {
        use crate::addons::Kind;
        let mut rows = Vec::new();
        // Keep catalog indices stable regardless of the install options below.
        for a in &catalog.entries {
            rows.push(
                Item::new("apps", a.label())
                    .command("addon")
                    .selected(a.enabled)
                    .hint(if a.enabled { &a.version } else { "Đã tắt" }),
            );
        }
        if catalog.find(Kind::Muse).is_none() {
            rows.push(
                Item::new("plus", "Muse extension")
                    .hint("Cài từ máy…")
                    .command("muse-import"),
            );
        }
        if catalog.find(Kind::Urban).is_none() {
            rows.push(
                Item::new("globe", "Urban VPN")
                    .hint("Cài đặt…")
                    .command("urban-install"),
            );
        }
        rows.extend([
            Item::new("plus", "Nạp tiện ích khác (.zip hoặc thư mục)…").command("addon-import"),
            Item::new("list", "Từ điển Anh – Việt")
                .group()
                .selected(!catalog.dictionary_off)
                .hint(if catalog.dictionary_off {
                    "Đã tắt"
                } else {
                    "Đang bật"
                })
                .command("dictionary"),
            Item::new("shield", "Quyền và chính sách của Urban")
                .group()
                .command("privacy"),
            Item::new("downloads", "Urban VPN cho Windows")
                .hint("Trang chủ")
                .command("website"),
        ]);
        Self::new("Tiện ích", rows).submenu()
    }
    pub fn addon(a: &crate::addons::Addon) -> Self {
        let mut rows = Vec::new();
        if a.popup_url().is_some() {
            rows.push(Item::new("globe", "Mở bảng bên").command("popup"));
        }
        rows.extend([
            Item::new(
                "apps",
                if a.enabled {
                    "Tắt tiện ích"
                } else {
                    "Bật tiện ích"
                },
            )
            .command("toggle"),
            Item::new("trash", "Gỡ khỏi hồ sơ…")
                .danger()
                .command("delete"),
        ]);
        Self::new(a.label(), rows).submenu()
    }
    pub fn height(&self, available: i32) -> i32 {
        let rows = self.items.len() as i32;
        let groups = self.items.iter().skip(1).filter(|i| i.group).count() as i32;
        (HEADER + PAD * 2 + rows * ROW + groups * DIVIDER)
            .min(available.max(HEADER + PAD * 2 + ROW + FOOTER))
    }
    fn span(&self, start: usize, height: i32) -> usize {
        let mut room = height - HEADER - PAD * 2;
        if self.height(i32::MAX) > height {
            room -= FOOTER;
        }
        let mut end = start;
        for item in self.items.iter().skip(start) {
            room -= ROW
                + if end > start && item.group {
                    DIVIDER
                } else {
                    0
                };
            if room < 0 {
                break;
            }
            end += 1;
        }
        end
    }
    pub fn page(&self, height: i32, start: usize) -> Page {
        let mut first = start.min(self.items.len().saturating_sub(1));
        let end = self.span(first, height);
        if end == self.items.len() {
            while first > 0 && self.span(first - 1, height) == end {
                first -= 1;
            }
        }
        Page { first, end, height }
    }
    pub fn reveal(&self, mut page: Page, index: usize) -> Page {
        if index < page.first || index > page.end {
            return self.page(page.height, index);
        }
        if index == page.end && index < self.items.len() {
            page = self.page(page.height, page.first + 1);
            if page.end <= index {
                page = self.page(page.height, index)
            }
        }
        page
    }
    fn targets(&self, page: Page) -> impl Iterator<Item = (Target, Box2)> + '_ {
        // Mouse moves only perform hit testing. Avoid building a list per event.
        let header = std::iter::once((Target::Close, CLOSE))
            .chain(self.back.then_some((Target::Back, (9, 7, 30, 30))));
        let rows = (page.first..page.end).scan(HEADER + PAD, move |y, i| {
            if i > page.first && self.items[i].group {
                *y += DIVIDER;
            }
            let rect = (PAD, *y, WIDTH - 2 * PAD, ROW);
            *y += ROW;
            Some((Target::Row(i), rect))
        });
        header
            .chain(rows)
            .chain((page.first > 0).then_some((Target::Up, (WIDTH - 88, page.height - 33, 36, 28))))
            .chain(
                (page.end < self.items.len())
                    .then_some((Target::Down, (WIDTH - 46, page.height - 33, 36, 28))),
            )
    }
    pub fn hit(&self, page: Page, x: i32, y: i32) -> Option<Target> {
        self.targets(page)
            .find(|(_, (l, t, w, h))| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
            .map(|v| v.0)
    }
    pub fn paint(&self, page: Page, dark: bool, hover: Option<Target>) -> Vec<Mark> {
        let p = palette(dark);
        let mut s = background(&self.title, page.height, p, self.back);
        if page.first > 0 || page.end < self.items.len() {
            s.rect((16, page.height - 38, WIDTH - 32, 1), 0, p.line);
            s.text(
                (20, page.height - 33, 215, 28),
                &format!("{}–{} / {}", page.first + 1, page.end, self.items.len()),
                12,
                p.soft,
                false,
                false,
            );
        }
        for (target, b) in self.targets(page) {
            let (x, y, w, h) = b;
            let cy = y + h / 2;
            let over = hover == Some(target);
            if let Target::Row(i) = target {
                let item = &self.items[i];
                if item.group && i != page.first {
                    s.rect((16, y - 5, WIDTH - 32, 1), 0, p.line);
                }
                if over || item.selected {
                    s.rect(b, 8, if over { p.hover } else { p.tint });
                }
                let ink = if item.danger {
                    if dark { 0xff999e } else { 0xb2233e }
                } else {
                    p.ink
                };
                if let Some(color) = item.avatar {
                    s.avatar(x + 20, cy, &item.label, color, p);
                } else {
                    s.icon(
                        item.icon,
                        x + 20,
                        cy,
                        if item.danger {
                            ink
                        } else if item.selected {
                            p.accent
                        } else {
                            p.soft
                        },
                        0.78,
                    );
                }
                let mut right = x + w - 12;
                if matches!(
                    item.command,
                    "library"
                        | "extensions"
                        | "ram"
                        | "profile"
                        | "proxy"
                        | "vault"
                        | "shield"
                        | "theme"
                ) {
                    let a = right as f32 - 5.;
                    let c = cy as f32;
                    s.line(
                        vec![(a - 2., c - 4.), (a + 2., c), (a - 2., c + 4.)],
                        p.soft,
                        1.3,
                    );
                    right -= 18;
                }
                if item.selected {
                    s.icon("check", right - 9, cy, p.accent, 0.8);
                    right -= 26;
                }
                if !item.hint.is_empty() {
                    let key = item.hint.starts_with("Ctrl+") || item.hint == "F12";
                    let width = if key {
                        if item.hint == "F12" {
                            32
                        } else if item.hint.contains("Shift") {
                            88
                        } else {
                            52
                        }
                    } else {
                        (item.hint.chars().count() as i32 * 8 + 14).clamp(24, 112)
                    };
                    right -= width;
                    if !key {
                        s.rect((right, cy - 10, width, 20), 7, p.field);
                    }
                    s.text(
                        (right + 2, y, width - 4, h),
                        &item.hint,
                        12,
                        p.soft,
                        false,
                        true,
                    );
                    right -= 8;
                }
                s.text(
                    (x + 40, y, right - x - 40, h),
                    &item.label,
                    13,
                    ink,
                    item.selected,
                    false,
                );
            } else {
                if over {
                    s.rect(b, 8, p.hover);
                }
                if target == Target::Back {
                    s.icon("back", x + w / 2, cy, p.soft, 0.76);
                } else if target == Target::Close {
                    s.icon("close", x + w / 2, cy, p.soft, 0.76);
                } else {
                    let cx = (x + w / 2) as f32;
                    let dy = if target == Target::Up { 2. } else { -2. };
                    s.line(
                        vec![
                            (cx - 5., cy as f32 + dy),
                            (cx, cy as f32 - dy),
                            (cx + 5., cy as f32 + dy),
                        ],
                        p.ink,
                        1.5,
                    );
                }
            }
        }
        s.marks
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub first: usize,
    pub end: usize,
    pub height: i32,
}
pub fn background(title: &str, height: i32, p: Palette, back: bool) -> Scene {
    let mut s = Scene {
        marks: vec![],
        hits: vec![],
        mouse: (-1, -1),
    };
    s.rect((0, 0, WIDTH, height), 14, p.line);
    s.rect((1, 1, WIDTH - 2, height - 2), 13, p.bar);
    let left = if back { 48 } else { 18 };
    s.text(
        (left, 0, WIDTH - left - 48, HEADER),
        title,
        14,
        p.ink,
        true,
        false,
    );
    s.rect((1, HEADER - 1, WIDTH - 2, 1), 0, p.line);
    s
}
