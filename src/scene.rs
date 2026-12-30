//! One vector layout for the native window and the inspection renderer.
//! Coordinates in device-independent pixels. No WebView or network for a new tab.
#![allow(clippy::too_many_arguments)]
use crate::update::Badge;
use std::f32::consts::{FRAC_PI_2, TAU};

mod drag;
pub use drag::TabDrag;
pub mod menu;
pub mod network;
pub type Box2 = (i32, i32, i32, i32);
pub type Pt = (f32, f32);
pub const STRIP: i32 = 42;
pub const TAB_TOP: i32 = 6;
pub const TAB_HEIGHT: i32 = STRIP - TAB_TOP;
pub const TAB_CENTER: i32 = TAB_TOP + TAB_HEIGHT / 2;
pub const OPEN_MS: u64 = 140;
pub const CLOSE_MS: u64 = 120;
pub const SLIDE_MS: u64 = 120;
pub const HOVER_MS: u64 = 90;
pub const POPUP_MS: u64 = 110;
pub fn ease_out(elapsed: u64, duration: u64) -> f32 {
    1. - (1. - elapsed.min(duration) as f32 / duration as f32).powi(3)
}
pub fn motion_fraction(ms: u64, closing: bool) -> f32 {
    if closing {
        let t = ms.min(CLOSE_MS) as f32 / CLOSE_MS as f32;
        1. - t * t * (3. - 2. * t)
    } else {
        ease_out(ms, OPEN_MS)
    }
}
pub fn popup_frame(ms: u64) -> (u8, i32) {
    let t = ease_out(ms, POPUP_MS);
    ((255. * t).round() as u8, (6. * (1. - t)).round() as i32)
}
pub fn needs_frames(
    visible: bool,
    loading: bool,
    moving: bool,
    hover: bool,
    sliding: bool,
) -> bool {
    moving || (visible && (loading || hover || sliding))
}
pub fn panel_bounds(w: i32, h: i32, marks: bool) -> Box2 {
    let top = content_top(marks);
    let width = (w - 145).clamp(320, 390).min(w.max(1));
    ((w - width).max(0), top, width, (h - top).max(1))
}
/// Share physical edges between WebView2, the mobile mirror, Urban and the Dock.
/// A logical round-trip can lose one pixel at 125% and 150% on odd client sizes.
pub fn client_pixels((x, y, w, h): Box2, scale: f64, client: (u32, u32)) -> Box2 {
    let edge = |v: i32, limit: u32| {
        if v >= (limit as f64 / scale).round() as i32 {
            limit as i32
        } else {
            (v as f64 * scale).round().max(0.) as i32
        }
    };
    let left = edge(x, client.0);
    let top = edge(y, client.1);
    (
        left,
        top,
        edge(x + w, client.0) - left,
        edge(y + h, client.1) - top,
    )
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    Half,
    Mobile,
    Tablet,
}
impl Split {
    pub fn device(self) -> Option<(i32, i32)> {
        match self {
            Self::Half => None,
            Self::Mobile => Some((390, 844)),
            Self::Tablet => Some((768, 1024)),
        }
    }
    pub fn bounds(self, (x, y, w, h): Box2) -> (Box2, Box2) {
        let (width, height) = self.device().unwrap_or((w / 2, h));
        let right = width
            .min((w - 180).max(w / 2))
            .min(w.saturating_sub(1).max(0));
        (
            (x, y, w - right, h),
            (x + w - right, y, right, h.min(height)),
        )
    }
}
pub fn split_mobile((x, y, w, h): Box2) -> (Box2, Box2) {
    let width = 390.min((w - 1).max(0) / 2);
    ((x, y, w - width, h), (x + w - width, y, width, h.min(844)))
}
pub const BAR: i32 = STRIP + 44;
pub const BOOKMARKS: i32 = 28;
pub fn content_top(show: bool) -> i32 {
    if show { BAR + BOOKMARKS } else { BAR }
}
const CAPTION_BUTTON: i32 = 46;
const TAB_START: i32 = 60;
const TOOLBAR_INSET: i32 = 5;
const NAV_BUTTON: i32 = 36;
const FIELD_LEFT: i32 = TOOLBAR_INSET + NAV_BUTTON * 3;
const NEW_TAB_SIZE: i32 = 36;
const NEW_TAB_GAP: i32 = 3;

fn tab_space(w: i32) -> i32 {
    (w - TAB_START - 3 * CAPTION_BUTTON - 92).max(1)
}
pub fn visible_rows(w: i32) -> usize {
    (tab_space(w) / 106).max(1) as usize
}
fn tab_width(w: i32, count: usize) -> i32 {
    (tab_space(w) / count.clamp(1, visible_rows(w)) as i32).min(206)
}
pub const PIN_WIDTH: i32 = 44;
#[derive(Clone, Copy, Debug)]
pub struct StripLayout {
    pins: usize,
    count: usize,
    pinned_slots: usize,
    slots: usize,
    width: i32,
}
impl StripLayout {
    pub fn new(w: i32, count: usize, pins: usize) -> Self {
        let pins = pins.min(count);
        let normal = count - pins;
        let space = tab_space(w);
        let reserve = if normal > 0 { 106 } else { 0 };
        let pinned_slots = pins.min(((space - reserve).max(0) / PIN_WIDTH) as usize);
        let free = space - pinned_slots as i32 * PIN_WIDTH;
        let slots = normal.min((free / 106).max(1) as usize);
        let width = (free / slots.max(1) as i32).min(206);
        Self {
            pins,
            count,
            pinned_slots,
            slots,
            width,
        }
    }
    pub fn last(self) -> usize {
        self.count - self.pins - self.slots
    }
    pub fn reveal(self, active: usize, first: usize) -> usize {
        if active < self.pins {
            return first.min(self.last());
        }
        let index = active - self.pins;
        first
            .min(index)
            .min(self.last())
            .max((index + 1).saturating_sub(self.slots))
    }
    fn pin_start(self, active: usize) -> usize {
        if active < self.pins {
            (active + 1).saturating_sub(self.pinned_slots)
        } else {
            0
        }
    }
    pub fn indices(self, active: usize, first: usize) -> impl Iterator<Item = usize> {
        let pin = self.pin_start(active);
        let start = self.pins + first.min(self.last());
        (pin..pin + self.pinned_slots).chain(start..start + self.slots)
    }
}
pub fn first_visible(w: i32, count: usize, active: usize, first: usize) -> usize {
    let n = visible_rows(w);
    first
        .min(active)
        .min(count.saturating_sub(n))
        .max((active + 1).saturating_sub(n))
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Client,
    Caption,
    Resize(i32, i32),
}
pub fn hit_test(w: i32, h: i32, count: usize, zoomed: bool, x: i32, y: i32) -> Zone {
    let end = TAB_START
        + tab_width(w, count) * count.min(visible_rows(w)) as i32
        + NEW_TAB_GAP
        + NEW_TAB_SIZE
        + 2;
    frame_hit(w, h, end, zoomed, x, y)
}
/// The live window supplies the edge actually painted, including pinned slots.
pub fn frame_hit(w: i32, h: i32, end: i32, zoomed: bool, x: i32, y: i32) -> Zone {
    if !zoomed {
        let edge = |p, max| {
            if p < 5 {
                -1
            } else if p >= max - 5 {
                1
            } else {
                0
            }
        };
        let (a, b) = (edge(x, w), edge(y, h));
        if (a, b) != (0, 0) {
            return Zone::Resize(a, b);
        }
    }
    if y < STRIP && x >= end && x < w - 3 * CAPTION_BUTTON {
        Zone::Caption
    } else {
        Zone::Client
    }
}
pub fn edit_rect((x, y, b, h): Box2, center: bool, d: f64, font_height: i32) -> Box2 {
    let px = |n: i32| (n as f64 * d).round() as i32;
    let (left, right) = if center {
        (48, 79)
    } else if b >= 360 {
        (32, 94)
    } else {
        (32, 35)
    };
    (
        px(x + left),
        (px(y) + px(y + h) - font_height) / 2,
        (px(x + b - right) - px(x + left)).max(1),
        font_height,
    )
}
fn update_space(w: i32, badge: Badge) -> i32 {
    if badge == Badge::Hidden {
        0
    } else if w < 960 {
        40
    } else {
        108
    }
}
// Use the same widths for native EDIT placement and for every toolbar target.
fn tools(w: i32) -> [i32; 7] {
    if w < 800 {
        return [32, 32, 60, 30, 32, 30, 32];
    }
    let (block, memory) = (54, 88);
    let profile = if w < 1060 { 96 } else { 132 };
    [
        block,
        if w >= 1060 { 84 } else { 36 },
        profile,
        memory,
        32,
        34,
        34,
    ]
}
pub fn field(w: i32, urban: bool, badge: Badge) -> Box2 {
    let right = TOOLBAR_INSET
        + tools(w).iter().sum::<i32>()
        + update_space(w, badge)
        + if urban { 38 } else { 0 };
    (
        FIELD_LEFT,
        STRIP + 5,
        (w - FIELD_LEFT - right - 6).max(90),
        34,
    )
}
const TILE_GAP: i32 = 10;
const MIN_TILE: i32 = 42;
const TILE_HEIGHT: i32 = 94;
const SEARCH_TO_TILES: i32 = 68;
const SEARCH_TO_TILES_WITH_KEYS: i32 = 115;

pub fn search(w: i32, h: i32, bar: i32) -> Option<Box2> {
    let space = h - bar;
    let minimum = SEARCH_TO_TILES + 3 * (MIN_TILE + TILE_GAP);
    if w < 425 || space < 60 + minimum {
        return None;
    }
    let sw = (w - 72).min(606);
    // Keep the native edit still when the first recent visit arrives. Center
    // between the two- and three-row layouts, with room for compact tiles.
    let below = SEARCH_TO_TILES_WITH_KEYS + 5 * (TILE_HEIGHT + TILE_GAP) / 2 - TILE_GAP;
    let offset = ((space + 110 - below) / 2)
        .min(space * 36 / 100)
        .max(116)
        .min(space - minimum);
    Some(((w - sw) / 2, bar + offset, sw, 46))
}
fn tint(a: u32, b: u32, amount: u8) -> u32 {
    let t = u32::from(amount);
    let channel = |n: u32| ((((a >> n) & 255) * (255 - t) + ((b >> n) & 255) * t) / 255) << n;
    channel(16) | channel(8) | channel(0)
}
#[derive(Debug)]
pub struct Hit(pub Box2, pub String);
impl Hit {
    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        let (l, t, w, h) = self.0;
        (l..l + w).contains(&x) && (t..t + h).contains(&y)
    }
}
pub enum Mark {
    Favicon(usize, i32, i32),
    Spinner(i32, i32, u32, f32),
    Fill(Vec<Pt>, u32, Option<(u32, f32, f32)>),
    Stroke(Vec<Pt>, u32, f32),
    Text(Box2, String, i32, u32, bool, bool),
}
pub struct Row {
    pub index: usize,
    pub name: String,
    pub sleeping: bool,
    pub pin: bool,
    pub audible: bool,
    pub muted: bool,
    pub loading: bool,
    pub blank: bool,
    pub favicon: bool,
    pub fraction: f32,
}
pub struct Frame<'a> {
    pub w: i32,
    pub h: i32,
    pub show_marks: bool,
    pub proxy: bool,
    pub loading: bool,
    pub spin: f32,
    pub bookmarks: Vec<(usize, String)>,
    pub bookmark_count: usize,
    pub dns: crate::profile::Dns,
    pub profile: String,
    pub color: u32,
    pub fade: u8,
    pub previous_mouse: (i32, i32),
    pub slide: Option<(i32, f32)>,
    pub drag: Option<&'a TabDrag>,
    pub secure: bool,
    pub maximized: bool,
    pub blocked: u32,
    pub blocking: bool,
    pub ram: Option<usize>,
    pub zoom: u32,
    pub downloads: Option<u8>,
    pub dark: bool,
    pub home: bool,
    pub empty: bool,
    pub centered: bool,
    pub installed: bool,
    pub urban: bool,
    pub pane: i32,
    pub installing: bool,
    pub badge: Badge,
    pub saved: bool,
    pub tabs: Vec<Row>,
    pub count: usize,
    pub active: usize,
    pub mouse: (i32, i32),
    pub recent: &'a [(String, String)],
}
impl Frame<'_> {
    fn background(&self, area: Box2, base: u32, over: u32) -> u32 {
        let (x, y, w, h) = area;
        let inside = |(a, b)| (x..x + w).contains(&a) && (y..y + h).contains(&b);
        let amount = match (inside(self.previous_mouse), inside(self.mouse)) {
            (true, true) => 255,
            (true, false) => 255 - self.fade,
            (false, true) => self.fade,
            _ => 0,
        };
        tint(base, over, amount)
    }
    pub fn top(&self) -> i32 {
        content_top(self.show_marks)
    }
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub sky: u32,
    pub green: u32,
    pub ink: u32,
    pub field: u32,
    pub soft: u32,
    pub accent: u32,
    pub hover: u32,
    pub side: u32,
    pub bar: u32,
    pub tint: u32,
    pub line: u32,
    pub active: u32,
}
pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            ink: 0xf0f6fc,
            soft: 0x8b949e,
            accent: 0x14b8a6,
            sky: 0x38bdf8,
            green: 0x22c55e,
            field: 0x0d1117,
            hover: 0x30363d,
            side: 0x0e1117,
            bar: 0x161b22,
            tint: 0x103530,
            line: 0x262c36,
            active: 0x161b22,
        }
    } else {
        Palette {
            ink: 0x0f172a,
            soft: 0x475569,
            accent: 0x0d9488,
            sky: 0x0369a1,
            green: 0x16a34a,
            field: 0xf3f5f8,
            hover: 0xe4eaf2,
            side: 0xf3f5f8,
            bar: 0xffffff,
            tint: 0xd8f4ef,
            line: 0xd8dee6,
            active: 0xffffff,
        }
    }
}
pub struct Scene {
    pub marks: Vec<Mark>,
    pub hits: Vec<Hit>,
    pub mouse: (i32, i32),
}
fn rounded((x, y, w, h): Box2, r: i32) -> Vec<Pt> {
    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
    if r <= 0 {
        return vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    }
    let r = (r as f32).min(w / 2.).min(h / 2.);
    let mut pts = Vec::with_capacity(36);
    for (a, (cx, cy)) in [
        (x + w - r, y + r),
        (x + w - r, y + h - r),
        (x + r, y + h - r),
        (x + r, y + r),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..=8 {
            let t = (a as f32 - 1. + j as f32 / 8.) * FRAC_PI_2;
            pts.push((cx + t.cos() * r, cy + t.sin() * r));
        }
    }
    pts
}
fn arc(c: Pt, r: f32, start: f32, end: f32) -> Vec<Pt> {
    (0..=24)
        .map(|i| {
            let t = (start + (end - start) * i as f32 / 24.) * TAU;
            (c.0 + r * t.cos(), c.1 + r * t.sin())
        })
        .collect()
}
impl Scene {
    pub fn rect(&mut self, b: Box2, r: i32, c: u32) {
        self.fill(rounded(b, r), c)
    }
    fn fill(&mut self, p: Vec<Pt>, c: u32) {
        self.marks.push(Mark::Fill(p, c, None));
    }
    fn line(&mut self, p: Vec<Pt>, c: u32, k: f32) {
        self.marks.push(Mark::Stroke(p, c, k));
    }
    fn dot(&mut self, x: i32, y: i32, r: i32, c: u32) {
        self.fill(arc((x as f32, y as f32), r as f32, 0., 1.), c);
    }
    pub fn text(&mut self, b: Box2, t: &str, size: i32, c: u32, bold: bool, center: bool) {
        self.marks
            .push(Mark::Text(b, t.to_owned(), size, c, bold, center))
    }
    fn hit(&mut self, b: Box2, cmd: &str) -> bool {
        let hit = Hit(b, cmd.into());
        let hover = hit.has(self.mouse);
        self.hits.push(hit);
        hover
    }
    // Same 64-unit geometry as assets/hasaki.svg. Only the monogram uses a gradient.
    fn logo(&mut self, x: i32, y: i32, size: i32) {
        let scale = size as f32 / 64.;
        let map = |(u, v): (i32, i32)| (x as f32 + u as f32 * scale, y as f32 + v as f32 * scale);
        let body = [
            (17, 12),
            (27, 12),
            (24, 29),
            (43, 25),
            (45, 12),
            (55, 12),
            (48, 52),
            (38, 52),
            (41, 35),
            (22, 39),
            (20, 52),
            (10, 52),
        ];
        self.rect((x, y, size, size), size / 4, 0x0e1117);
        self.marks.push(Mark::Fill(
            body.into_iter().map(map).collect(),
            0x14b8a6,
            Some((0x38bdf8, map((0, 12)).1, map((0, 52)).1)),
        ));
        self.fill(
            [(10, 33), (34, 30), (10, 37)]
                .into_iter()
                .map(map)
                .collect(),
            0x0e1117,
        );
    }
    // Icons use 24 x 24 units. No dependency on private-use character fonts.
    pub fn icon(&mut self, kind: &str, x: i32, y: i32, c: u32, s: f32) {
        let point = |(a, b): Pt| (x as f32 + (a - 12.) * s, y as f32 + (b - 12.) * s);
        let k = 1.9 * s;
        let mut paths: Vec<Vec<Pt>> = vec![];
        macro_rules! path{($($a:expr,$b:expr);+)=>{ paths.push(vec![$(($a as f32,$b as f32)),+]) }}
        match kind {
            "speaker" | "muted" => {
                path!(3,9;7,9;12,5;12,19;7,15;3,15;3,9);
                if kind == "speaker" {
                    path!(15,9;16,10;16,14;15,15);
                    path!(18,6;20,9;20,15;18,18);
                } else {
                    path!(15,9;21,15);
                    path!(21,9;15,15);
                }
            }
            "lock" => {
                path!(5,10;19,10;19,21;5,21;5,10);
                path!(8,10;8,6;9,4;11,3;13,3;15,4;16,6;16,10);
                path!(12,14;12,17);
            }
            "person" => {
                paths.push(arc((12., 8.), 4., 0., 1.));
                path!(4,21;4,19;6,16;9,15;15,15;18,16;20,19;20,21);
            }
            "trash" => {
                path!(3,6;21,6);
                path!(9,6;9,3;15,3;15,6);
                path!(6,7;7,21;17,21;18,7);
                path!(10,10;10,17);
                path!(14,10;14,17);
            }
            "info" => {
                paths.push(arc((12., 12.), 9.5, 0., 1.));
                path!(11,11;12,11;12,17);
                path!(12,7;12,7.5);
            }
            "check" => {
                path!(4,12;10,18;20,6);
            }
            "plus" => {
                path!(4,12;20,12);
                path!(12,4;12,20);
            }
            "back" => {
                path!(11,5;4,12;11,19);
                path!(4,12;20,12);
            }
            "forward" => {
                path!(13,5;20,12;13,19);
                path!(4,12;20,12);
            }
            "reload" => {
                paths.push(arc((12., 12.), 8.5, 0.04, 0.9));
                path!(19,2;19,7;14,7);
            }
            "history" => {
                paths.push(arc((12., 12.), 9., 0.55, 1.42));
                path!(3,4;3,10;9,10);
                path!(12,7;12,12;16,14);
            }
            "close" => {
                path!(6,6;18,18);
                path!(18,6;6,18);
            }
            "star" | "saved" => {
                let pts: Vec<_> = (0..=10)
                    .map(|i| {
                        let t = i as f32 * TAU / 10. - FRAC_PI_2;
                        let r = if i % 2 == 0 { 10. } else { 5.2 };
                        (12. + r * t.cos(), 12. + r * t.sin())
                    })
                    .collect();
                if kind == "saved" {
                    self.fill(pts.into_iter().map(point).collect(), c)
                } else {
                    paths.push(pts)
                }
            }
            "pin" => {
                path!(14,2;22,10;18,11;13,16;12,20;4,12;8,11;13,6;14,2);
                path!(8,16;3,21);
            }
            "globe" | "search" | "sun" | "key" => {
                let (cx, cy, r) = match kind {
                    "search" => (10., 10., 7.),
                    "sun" => (12., 12., 4.7),
                    "key" => (15.6, 8.1, 5.6),
                    _ => (12., 12., 9.5),
                };
                paths.push(arc((cx, cy), r, 0., 1.));
                if kind == "search" {
                    path!(15,15;21,21)
                }
                if kind == "key" {
                    path!(11,12;3,20;3,22;7,22;7,19;10,19;10,16;13,13);
                }
                if kind == "globe" {
                    path!(3,12;21,12);
                    paths.push(
                        arc((12., 12.), 9., 0., 1.)
                            .into_iter()
                            .map(|(x, y)| (12. + (x - 12.) * 0.42, y))
                            .collect(),
                    )
                }
                if kind == "sun" {
                    for i in 0..8 {
                        let t = i as f32 * TAU / 8.;
                        paths.push(
                            [8., 10.5]
                                .map(|r| (12. + t.cos() * r, 12. + t.sin() * r))
                                .to_vec(),
                        );
                    }
                }
            }
            "side" => {
                let mut p = rounded((2, 4, 20, 16), 3);
                p.push(p[0]);
                paths.push(p);
                path!(9,4;9,20);
            }
            "moon" => {
                let mut p = arc((12., 12.), 9.5, 0.02, 0.74);
                p.extend(arc((19.5, 4.5), 7.85, 0.53, 0.21));
                p.push(p[0]);
                paths.push(p)
            }
            "upgrade" => {
                paths.push(arc((12., 12.), 10., 0., 1.));
                path!(12,17;12,7);
                path!(7,12;12,7;17,12);
            }
            "downloads" => {
                path!(12,3;12,15);
                path!(7,10;12,15;17,10);
                path!(3,15;3,19;5,21;19,21;21,19;21,15);
            }
            "shield" => {
                path!(12,2;21,6;20,14;17,19;12,22;7,19;4,14;3,6;12,2);
                path!(8,12;11,15;16,9);
            }
            "menu" => {
                for a in [5., 12., 19.] {
                    self.fill(arc(point((12., a)), 1.8 * s, 0., 1.), c)
                }
            }
            "apps" => {
                for a in [3, 14] {
                    for b in [3, 14] {
                        let mut p = rounded((a, b, 7, 7), 2);
                        p.push(p[0]);
                        paths.push(p)
                    }
                }
            }
            "ram" => {
                path!(4,20;9,15;15,10);
                path!(7,17;6,12;8,8;12,6;17,5;21,3;20,12;18,16;14,19;10,19;7,17);
            }
            "list" => {
                path!(4,6;20,6);
                path!(4,12;20,12);
                path!(4,18;20,18);
            }
            "sleep" => {
                path!(3,11;11,11;3,20;11,20);
                path!(13,3;20,3;13,10;20,10);
            }
            "code" => {
                path!(7,7;2,12;7,17);
                path!(17,7;22,12;17,17);
                path!(14,4;10,20);
            }
            "terminal" => {
                path!(4,5;11,12;4,19);
                path!(12,19;21,19);
            }
            "mail" => {
                path!(3,19;3,5;12,12;21,5;21,19);
                path!(3,5;21,5);
                path!(3,19;21,19);
            }
            _ => {}
        }
        for p in paths {
            self.line(p.into_iter().map(point).collect(), c, k)
        }
    }
    fn action(&mut self, x: i32, y: i32, cmd: &str, icon: &str, p: Palette) {
        let r = if cmd == "bookmark" {
            17
        } else {
            NAV_BUTTON / 2
        };
        if self.hit((x - r, y - r, 2 * r, 2 * r), cmd) {
            self.rect((x - 16, y - 16, 32, 32), 10, p.hover);
        }
        self.icon(
            icon,
            x,
            y,
            if icon == "saved" { p.accent } else { p.soft },
            0.86,
        );
    }
    fn avatar(&mut self, x: i32, y: i32, label: &str, color: u32, p: Palette) {
        let ring = if color == 0 { p.accent } else { color };
        self.dot(x, y, 12, ring);
        self.dot(x, y, 10, p.bar);
        let initial = label
            .chars()
            .next()
            .unwrap_or('G')
            .to_uppercase()
            .to_string();
        self.text((x - 9, y - 10, 18, 20), &initial, 12, p.ink, true, true);
    }
    fn strip(&mut self, f: &Frame, p: Palette) {
        let w = f.w;
        // The strip owns [0, STRIP). Full paints and animation frames touch exactly
        // the same pixels, including when the toolbar starts on a half-pixel.
        self.rect((0, 0, w, STRIP), 0, p.side);
        let mid = STRIP / 2;
        self.logo(8, mid - 9, 18);
        let list = (27, mid - 16, 32, 32);
        self.hit(list, "tabs");
        self.rect(list, 9, f.background(list, p.side, p.hover));
        let cy = mid as f32;
        self.line(
            vec![(38., cy - 2.), (43., cy + 3.), (48., cy - 2.)],
            p.soft,
            1.8,
        );
        let mut stripe = None;
        let pins = f.tabs.iter().take_while(|t| t.pin).count();
        let geometry = StripLayout::new(w, f.count, pins);
        let base = geometry.width;
        let mut x = TAB_START;

        let rows = &f.tabs[..f.tabs.len().min(geometry.slots + geometry.pinned_slots)];
        let lifted = f.drag.and_then(TabDrag::lifted);
        // Paint the grabbed tab last so its label and close target stay on top.
        let front = lifted.and_then(|i| rows.iter().position(|t| t.index == i));
        for (pass, slot) in (0..rows.len()).chain(front).enumerate() {
            let t = &rows[slot];
            let tw = ((if t.pin { PIN_WIDTH } else { base }) as f32 * t.fraction.clamp(0., 1.))
                .round() as i32;
            if tw < 1 {
                continue;
            }
            let grabbed = pass == rows.len();
            let left = x;
            if !grabbed {
                x += tw;
                if Some(slot) == front {
                    continue;
                }
            }
            let x = f.drag.map_or(left, |d| d.position(t.index, left));
            let selected = t.index == f.active;
            let area = (x, TAB_TOP, tw, TAB_HEIGHT);
            let over = self.hit(area, &format!("tab:{}", t.index));
            let color = if selected {
                p.bar
            } else if grabbed {
                p.hover
            } else {
                f.background(area, p.side, p.hover)
            };
            if selected || color != p.side {
                // A square base joins the URL bar. Tiny opening/closing tabs never
                // borrow a corner or a pixel of text from their neighbours.
                let r = 8.min(tw / 2);
                if r == 0 {
                    self.rect(area, 0, color);
                } else {
                    let corners = rounded(area, r);
                    let mut top = Vec::with_capacity(20);
                    top.extend_from_slice(&corners[27..]);
                    top.extend_from_slice(&corners[..9]);
                    top.extend([
                        ((x + tw) as f32, (STRIP - 2) as f32),
                        (x as f32, (STRIP - 2) as f32),
                    ]);
                    self.fill(top, color);
                    self.rect((x, STRIP - 3, tw, 3), 0, color);
                }
            }
            if !selected
                && f.tabs
                    .get(slot + 1)
                    .is_some_and(|next| next.index != f.active)
            {
                self.rect((x + tw - 1, TAB_CENTER - 8, 1, 16), 0, p.line);
            }
            if selected && tw > 20 {
                let start = f.slide.map_or(x, |(from, progress)| {
                    let from = from.clamp(TAB_START, (w - 3 * CAPTION_BUTTON - tw).max(TAB_START));
                    from + ((x - from) as f32 * progress).round() as i32
                });
                stripe = Some((start + 9, TAB_TOP, tw - 18, 2));
            }
            let cy = TAB_CENTER;
            let audio = t.audible || t.muted;
            let ix = x + if t.pin && audio {
                11
            } else if t.pin {
                22
            } else {
                18
            };
            let ink = if selected { p.ink } else { p.soft };
            if tw >= 32 {
                if t.loading {
                    self.marks.push(Mark::Spinner(ix, cy, p.accent, f.spin));
                } else if t.blank {
                    self.logo(ix - 8, cy - 8, 16);
                } else if t.sleeping && !(t.pin && t.favicon) {
                    self.icon("moon", ix, cy, p.soft, 0.66);
                } else if t.favicon {
                    self.marks.push(Mark::Favicon(t.index, ix, cy));
                } else {
                    self.icon("globe", ix, cy, p.soft, 0.69);
                }
                if t.pin && !audio {
                    self.dot(ix + 6, cy + 6, 3, p.accent);
                }
            }
            if audio && ((t.pin && tw >= 42) || tw >= 90) {
                let cx = if t.pin { x + tw - 12 } else { x + tw - 44 };
                if self.hit((cx - 10, cy - 10, 20, 20), &format!("mute:{}", t.index)) {
                    self.dot(cx, cy, 10, p.line);
                }
                self.icon(
                    if t.muted { "muted" } else { "speaker" },
                    cx,
                    cy,
                    if t.muted { p.soft } else { p.accent },
                    0.77,
                );
            }
            let close = !t.pin && (over || selected) && tw >= 62;
            // Reserve the close target on hover so the title never reflows.
            let width = tw - if audio { 89 } else { 64 };
            if width >= 22 {
                self.text(
                    (x + 31, TAB_TOP + 3, width, TAB_HEIGHT - 6),
                    &t.name,
                    14,
                    if t.sleeping {
                        tint(ink, p.side, 62)
                    } else {
                        ink
                    },
                    selected,
                    false,
                );
            }
            if close {
                let cx = x + tw - 18;
                if self.hit((cx - 13, cy - 13, 26, 26), &format!("close:{}", t.index)) {
                    self.dot(cx, cy, 11, p.line);
                }
                self.icon("close", cx, cy, p.soft, 0.76);
            }
        }
        if let Some(b) = stripe {
            self.rect(b, 1, if f.color == 0 { p.accent } else { f.color });
        }
        let plus = (x + NEW_TAB_GAP, TAB_TOP, NEW_TAB_SIZE, NEW_TAB_SIZE);
        let plus_x = plus.0 + NEW_TAB_SIZE / 2;
        self.hit(plus, "new");
        self.dot(plus_x, TAB_CENTER, 15, f.background(plus, p.bar, p.hover));
        self.icon("plus", plus_x, TAB_CENTER, p.ink, 0.87);
        for (i, cmd) in ["minimize", "maximize", "window-close"]
            .into_iter()
            .enumerate()
        {
            let x = w - (3 - i as i32) * CAPTION_BUTTON;
            let b = (x, 0, CAPTION_BUTTON, STRIP);
            let hover = self.hit(b, cmd);
            let close = i == 2 && hover;
            if hover {
                self.rect(b, 0, if close { 0xd42b40 } else { p.hover });
            }
            let cx = x + CAPTION_BUTTON / 2;
            match i {
                0 => self.rect((cx - 5, mid, 10, 1), 0, p.ink),
                1 => {
                    let r = if f.maximized { 8 } else { 10 };
                    if f.maximized {
                        self.line(
                            vec![
                                ((cx - 2) as f32, cy - 4.),
                                ((cx - 2) as f32, cy - 6.),
                                ((cx + 5) as f32, cy - 6.),
                                ((cx + 5) as f32, cy + 2.),
                                ((cx + 3) as f32, cy + 2.),
                            ],
                            p.ink,
                            1.,
                        );
                    }
                    let mut square = rounded((cx - 5, mid + 5 - r, r, r), 1);
                    square.push(square[0]);
                    self.line(square, p.ink, 1.1);
                }
                _ => self.icon("close", cx, mid, if close { 0xffffff } else { p.ink }, 0.78),
            }
        }
    }
    fn keycap(&mut self, b: Box2, label: &str, p: Palette) {
        let (x, y, w, h) = b;
        self.rect(b, 5, p.line);
        self.rect((x + 1, y + 1, w - 2, h - 2), 4, p.bar);
        self.text(b, label, 11, p.soft, true, true);
    }
    fn header(&mut self, f: &Frame, p: Palette) {
        let w = f.w;
        let cy = (STRIP + BAR) / 2;
        self.rect((0, STRIP, w + 1, BAR - STRIP), 0, p.bar);
        self.rect((0, BAR - 1, w + 1, 1), 0, p.line);
        for (i, key) in ["back", "forward", if f.loading { "stop" } else { "reload" }]
            .into_iter()
            .enumerate()
        {
            self.action(
                TOOLBAR_INSET + NAV_BUTTON / 2 + NAV_BUTTON * i as i32,
                cy,
                key,
                if key == "stop" { "close" } else { key },
                p,
            );
        }
        let (x, y, b, h) = field(w, f.installed, f.badge);
        self.rect((x, y, b, h), h / 2, if f.dark { p.hover } else { p.line });
        self.rect((x + 1, y + 1, b - 2, h - 2), h / 2 - 1, p.field);
        self.hit((x, y, b, h), "focus");
        self.icon(
            if f.empty {
                "search"
            } else if f.secure {
                "lock"
            } else {
                "globe"
            },
            x + 16,
            cy,
            if f.secure { p.accent } else { p.soft },
            0.77,
        );
        if f.centered {
            let prompt = if b >= 310 {
                "Tìm kiếm hoặc nhập địa chỉ"
            } else {
                "Tìm kiếm"
            };
            self.text(
                (x + 32, y, b - if b >= 360 { 126 } else { 68 }, h),
                prompt,
                14,
                p.soft,
                false,
                false,
            );
        }
        if f.zoom != 100 && !f.centered {
            let badge = (x + b - 87, cy - 11, 50, 22);
            self.hit(badge, "zoom-reset");
            self.rect(badge, 8, f.background(badge, p.tint, p.hover));
            self.text(badge, &format!("{}%", f.zoom), 12, p.accent, true, true);
        } else if b >= 360 {
            self.keycap((x + b - 87, cy - 10, 49, 20), "Ctrl+L", p);
        }
        self.action(
            x + b - 17,
            cy,
            "bookmark",
            if f.saved { "saved" } else { "star" },
            p,
        );
        let mut left = x + b + 6;
        if f.installed {
            let area = (left, cy - 16, 34, 32);
            self.hit(area, "urban");
            self.rect(area, 10, f.background(area, p.bar, p.hover));
            self.rect((left + 6, cy - 11, 22, 22), 7, p.tint);
            self.text(
                (left + 6, cy - 11, 22, 22),
                if f.installing { "…" } else { "U" },
                13,
                p.accent,
                true,
                true,
            );
            left += 38;
        }
        let buttons = [
            "adblock",
            if f.urban { "provider-help" } else { "proxy" },
            "profile",
            "ram",
            "downloads",
            "theme",
            "menu",
        ];
        for (cmd, width) in buttons.into_iter().zip(tools(w)) {
            if cmd == "menu" {
                let extra = update_space(w, f.badge);
                if extra > 0 {
                    let button = (left, y, extra - 3, h);
                    self.hit(button, "update");
                    self.rect(button, 15, f.background(button, p.tint, p.hover));
                    let loading = matches!(f.badge, Badge::Downloading(_));
                    self.icon(
                        if loading { "downloads" } else { "upgrade" },
                        left + 17,
                        cy,
                        p.accent,
                        0.78,
                    );
                    if extra > 48 {
                        let label = match f.badge {
                            Badge::Downloading(progress) => format!("{progress}%"),
                            _ => "Cập nhật".into(),
                        };
                        self.text(
                            (left + 30, y, extra - 36, h),
                            &label,
                            13,
                            p.accent,
                            true,
                            true,
                        );
                    }
                    if !loading {
                        self.dot(left + extra - 11, y + 6, 4, 0xf63753);
                    }
                    left += extra;
                }
            }
            if cmd == "downloads" && f.downloads.is_none() {
                left += width;
                continue;
            }
            let cx = left + width / 2;
            let area = (left + 1, cy - 16, width - 2, 32);
            self.hit(area, cmd);
            let base = if matches!(
                cmd,
                "ram" | "proxy" | "provider-help" | "adblock" | "profile"
            ) {
                p.field
            } else {
                p.bar
            };
            self.rect(area, 16, f.background(area, base, p.hover));
            match cmd {
                "profile" => {
                    self.avatar(left + 17, cy, &f.profile, f.color, p);
                    self.text(
                        (left + 34, y, width - 42, h),
                        &f.profile,
                        12,
                        p.ink,
                        true,
                        false,
                    );
                }
                "proxy" | "provider-help" => {
                    let ix = if width > 40 { left + 16 } else { cx };
                    self.icon(
                        "globe",
                        ix,
                        cy,
                        if f.proxy { p.accent } else { p.soft },
                        0.73,
                    );
                    if f.proxy {
                        self.dot(ix + 6, cy + 6, 4, p.bar);
                        self.dot(ix + 6, cy + 6, 3, p.green);
                    }
                    if width > 40 {
                        let label = match f.dns {
                            crate::profile::Dns::System if f.proxy => "Proxy",
                            crate::profile::Dns::System => "DNS",
                            crate::profile::Dns::Cloudflare => "1.1.1.1",
                            crate::profile::Dns::AdGuard => "AdGuard",
                        };
                        self.text((left + 25, y, width - 31, h), label, 11, p.ink, false, true);
                    }
                }
                "downloads" => {
                    self.icon("downloads", cx, cy, p.soft, 0.76);
                    if let Some(percent @ 1..) = f.downloads {
                        self.rect((cx - 10, cy + 11, 20, 2), 1, p.line);
                        self.rect(
                            (cx - 10, cy + 11, (i32::from(percent) / 5).max(2), 2),
                            1,
                            p.accent,
                        );
                    }
                }
                "theme" => self.icon(if f.dark { "sun" } else { "moon" }, cx, cy, p.soft, 0.76),
                "menu" => self.icon("menu", cx, cy, p.ink, 0.84),
                _ => {
                    let shield = cmd == "adblock";
                    let color = if shield && f.blocking {
                        p.accent
                    } else {
                        p.soft
                    };
                    self.icon(
                        if shield { "shield" } else { "ram" },
                        if width > 40 { left + 14 } else { cx },
                        cy,
                        color,
                        0.78,
                    );
                    if width > 40 {
                        let value = if shield {
                            match (f.blocking, f.blocked) {
                                (false, _) => "–".into(),
                                (_, 1000..) => "1k+".into(),
                                (_, count) => count.to_string(),
                            }
                        } else {
                            f.ram
                                .map_or_else(|| "RAM".to_string(), |m| format!("{m} MB"))
                        };
                        self.text(
                            (left + 23, y, width - 25, h),
                            &value,
                            12,
                            p.ink,
                            false,
                            true,
                        );
                    }
                }
            }
            left += width;
        }
    }
    fn bookmarks(&mut self, f: &Frame, p: Palette) {
        if !f.show_marks {
            return;
        }
        self.rect((0, BAR - 1, f.w + 1, BOOKMARKS), 0, p.bar);
        self.rect((0, BAR + BOOKMARKS - 1, f.w + 1, 1), 0, p.line);
        if f.bookmarks.is_empty() {
            self.text(
                (14, BAR, f.w - 28, 26),
                "Ctrl+D  ·  Lưu trang đang mở vào thanh dấu trang",
                12,
                p.soft,
                false,
                false,
            );
            return;
        }
        let mut left = 7;
        let mut shown = 0;
        for (index, label) in &f.bookmarks {
            let width = (label.chars().take(20).count() as i32 * 8 + 35).clamp(62, 163);
            if left + width > f.w - 42 {
                break;
            }
            let area = (left, BAR + 1, width, 25);
            if self.hit(area, &format!("mark:{index}")) {
                self.rect(area, 7, p.hover);
            }
            self.icon("star", left + 13, BAR + 13, p.accent, 0.63);
            self.text(
                (left + 26, BAR, width - 30, 26),
                label,
                12,
                p.ink,
                false,
                false,
            );
            shown += 1;
            left += width + 3;
        }
        if shown < f.bookmark_count {
            self.hit((f.w - 40, BAR, 36, 26), "bookmarks");
            self.text((f.w - 40, BAR, 36, 26), "»", 17, p.soft, true, true);
        }
    }
    fn home(&mut self, f: &Frame, p: Palette) {
        let right = f.w - f.pane;
        let cx = right / 2;
        let top = f.top();
        self.rect((0, top, right + 1, f.h - top + 1), 0, p.side);
        if !f.empty {
            let cy = (f.h + top) / 2;
            self.text(
                (8, cy - 58, right - 16, 32),
                "Không hiển thị được trang",
                19,
                p.ink,
                true,
                true,
            );
            self.text(
                (8, cy - 21, right - 16, 26),
                "Địa chỉ đã được giữ lại. Nhấn F5 để thử lại.",
                14,
                p.soft,
                false,
                true,
            );
            let retry = (cx - 58, cy + 20, 116, 38);
            let hover = self.hit(retry, "reload");
            self.rect(retry, 18, if hover { p.hover } else { p.tint });
            self.text(retry, "Tải lại", 14, p.accent, true, true);
            return;
        }
        let Some((x, y, b, h)) = search(right, f.h, top) else {
            if f.urban {
                let help = (cx - 68, top + 48, 136, 34);
                self.hit(help, "provider-help");
                self.text(help, "Cách kết nối", 14, p.accent, true, true);
            }
            return;
        };
        if y - top >= 116 {
            self.logo(cx - 91, y - 110, 64);
            self.text(
                (cx - 17, y - 110, 122, 64),
                "Hasaki",
                32,
                p.ink,
                true,
                false,
            );
            let tag = (cx - 116, y - 40, 232, 23);
            self.rect(tag, 11, p.bar);
            self.text(
                tag,
                concat!(
                    "v",
                    env!("CARGO_PKG_VERSION"),
                    " · Siêu nhẹ cho lập trình viên"
                ),
                12,
                p.soft,
                false,
                true,
            );
        } else {
            let logo_y = (y + top - 36) / 2;
            self.logo(cx - 62, logo_y, 36);
            self.text((cx - 18, logo_y, 90, 36), "Hasaki", 23, p.ink, true, false);
        }
        let hover = self.hit((x, y, b, h), "search");
        self.rect(
            (x - 1, y - 1, b + 2, h + 2),
            26,
            if hover {
                p.accent
            } else if f.dark {
                p.hover
            } else {
                p.line
            },
        );
        self.rect((x, y, b, h), 25, p.field);
        self.icon("search", x + 24, y + h / 2, p.soft, 0.8);
        if !f.centered {
            self.text(
                (x + 48, y, b - 127, h),
                "Tìm kiếm hoặc nhập địa chỉ",
                15,
                p.soft,
                false,
                false,
            );
        }
        let enter = (x + b - 69, y + 11, 53, 24);
        self.hit(enter, "focus");
        self.keycap(enter, "Ctrl+L", p);
        if f.urban {
            for (i, (cmd, label)) in [("urban", "Bảng Urban"), ("provider-help", "Cách kết nối")]
                .into_iter()
                .enumerate()
            {
                let area = (cx - 138 + i as i32 * 140, y + 69, 136, 36);
                self.hit(area, cmd);
                self.rect(area, 14, p.active);
                self.text(area, label, 14, p.accent, true, true);
            }
            return;
        }
        let rows = if f.recent.is_empty() { 2 } else { 3 };
        let status =
            b >= 496 && y + SEARCH_TO_TILES_WITH_KEYS + rows * (MIN_TILE + TILE_GAP) <= f.h;
        if status {
            let mut left = cx - 242;
            for (key, label, cmd, width, kw, color) in [
                ("Ctrl+K", "Tìm nhanh", "quick", 148, 51, p.accent),
                ("Ctrl+Shift+S", "Nghỉ tab nền", "sleep", 193, 85, p.sky),
                ("F12", "DevTools", "devtools", 127, 34, p.accent),
            ] {
                let area = (left, y + 62, width, 32);
                let hover = self.hit(area, cmd);
                self.rect(area, 10, if hover { color } else { p.line });
                self.rect(
                    (left + 1, y + 63, width - 2, 30),
                    9,
                    if hover { p.hover } else { p.bar },
                );
                self.rect((left + 6, y + 67, kw, 22), 5, p.field);
                self.text((left + 6, y + 67, kw, 22), key, 11, color, true, true);
                self.text(
                    (left + kw + 8, y + 62, width - kw - 12, 32),
                    label,
                    12,
                    p.ink,
                    false,
                    true,
                );
                left += width + 8;
            }
        }
        let top = y + if status {
            SEARCH_TO_TILES_WITH_KEYS
        } else {
            SEARCH_TO_TILES
        };
        let gap = ((right - 36) / 4).min(180);
        let height = ((f.h - top) / rows - TILE_GAP).min(TILE_HEIGHT);
        let recent = f
            .recent
            .iter()
            .take(crate::suggest::HOME_LIMIT)
            .enumerate()
            .map(|(i, (label, url))| (i, label.as_str(), url.as_str(), "history", p.accent));
        // Leave unused cells in the recent row empty. Bookmarks stay in
        // their own bar and menu and never displace these eight shortcuts.
        let first_default = if f.recent.is_empty() { 0 } else { 4 };
        let defaults = [
            ("GitHub", "https://github.com/", "code"),
            ("Localhost", "http://localhost:5173/", "terminal"),
            ("Docs.rs", "https://docs.rs/", "list"),
            ("Gmail", "https://mail.google.com/", "mail"),
            ("YouTube", "https://www.youtube.com/", "apps"),
            ("Stack Overflow", "https://stackoverflow.com/", "list"),
            ("Linear", "https://linear.app/", "side"),
            ("ChatGPT", "https://chatgpt.com/", "globe"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (label, url, icon))| {
            let c = [
                p.accent, 0x548ce7, 0xd78042, 0xa279d9, 0xdd8651, 0x598ccc, 0xa279d9, p.accent,
            ][i];
            (first_default + i, label, url, icon, c)
        });
        for (i, label, url, icon, c) in recent.chain(defaults) {
            let ax = cx + (i as i32 % 4 - 2) * gap + 5;
            let by = top + (i as i32 / 4) * (height + TILE_GAP);
            let width = gap - TILE_GAP;
            let area = (ax, by, width, height);
            let over = self.hit(area, &format!("go:{url}"));
            self.rect(area, 12, if over { p.accent } else { p.line });
            self.rect(
                (ax + 1, by + 1, width - 2, height - 2),
                11,
                if over { p.hover } else { p.active },
            );
            if height >= 80 {
                let pad = (height - 72) / 2;
                self.rect((ax + 12, by + pad, 28, 28), 8, p.field);
                self.icon(icon, ax + 26, by + pad + 14, c, 0.72);
                self.text(
                    (ax + 13, by + pad + 35, width - 24, 20),
                    label,
                    13,
                    p.ink,
                    true,
                    false,
                );
                if let Ok(parsed) = url::Url::parse(url)
                    && let Some(host) = parsed.host_str()
                {
                    let domain = host.strip_prefix("www.").unwrap_or(host);
                    let short = parsed
                        .port()
                        .map_or_else(|| domain.to_owned(), |port| format!("{domain}:{port}"));
                    self.text(
                        (ax + 13, by + pad + 55, width - 24, 17),
                        &short,
                        12,
                        p.soft,
                        false,
                        false,
                    );
                }
            } else {
                self.icon(icon, ax + 19, by + height / 2, c, 0.73);
                self.text(
                    (ax + 35, by, width - 42, height),
                    label,
                    12,
                    p.ink,
                    true,
                    false,
                );
            }
        }
    }
}
pub fn compose(f: &Frame) -> Scene {
    let mut s = Scene {
        marks: Vec::new(),
        hits: Vec::new(),
        mouse: f.mouse,
    };
    let p = palette(f.dark);
    if f.home {
        s.home(f, p);
    }
    s.header(f, p);
    s.strip(f, p);
    s.bookmarks(f, p);
    s
}

pub fn quick(model: &crate::switcher::Switcher, dark: bool) -> Vec<Mark> {
    let p = palette(dark);
    let mut s = Scene {
        marks: vec![],
        hits: vec![],
        mouse: (-1, -1),
    };
    s.rect((0, 0, 570, 364), 0, p.bar);
    s.rect((10, 9, 550, 43), 12, p.field);
    s.icon("search", 29, 30, p.accent, 0.85);
    s.text((502, 9, 54, 43), "Esc", 12, p.soft, false, true);
    if model.get(0).is_none() {
        s.text(
            (10, 145, 550, 48),
            "Không tìm thấy kết quả",
            15,
            p.soft,
            false,
            true,
        );
    }
    for i in 0..6 {
        let n = model.start() + i;
        let Some(row) = model.get(n) else { break };
        let y = 60 + 45 * i as i32;
        if model.selected == n {
            s.rect((9, y, 552, 44), 9, p.tint);
        }
        s.text((22, y + 2, 422, 21), &row.title, 14, p.ink, true, false);
        s.text((22, y + 22, 422, 18), &row.url, 12, p.soft, false, false);
        s.text((454, y, 95, 44), row.kind(), 12, p.accent, true, true);
    }
    s.text(
        (15, 332, 540, 29),
        "↑ ↓   Di chuyển       Enter   Mở       Esc   Đóng",
        12,
        p.soft,
        false,
        true,
    );
    s.marks
}

pub fn chrome_only(f: &Frame) -> Scene {
    let mut s = strip_only(f);
    s.header(f, palette(f.dark));
    s
}
pub fn strip_only(f: &Frame) -> Scene {
    let mut s = Scene {
        marks: vec![],
        hits: vec![],
        mouse: f.mouse,
    };
    s.strip(f, palette(f.dark));
    s
}
