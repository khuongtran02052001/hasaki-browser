//! Native EDIT placement and hit testing share the same DIP geometry as the scene.
use super::*;
use gio::scene::{Box2, Hit, Mark, Palette, Scene, palette};

const TOP: i32 = 102;
const FOOT: i32 = 22;
const ROW: i32 = 26;
const INSET: i32 = 6;

struct Layout {
    filter: Option<Box2>,
    list: Box2,
    detail: Option<Box2>,
}

fn layout(m: &Model, w: i32, h: i32) -> Layout {
    let width = w - INSET * 2;
    let height = h - TOP - FOOT;
    let controls = if m.tab == 0 { 222 } else { 48 };
    let filter = (m.tab <= 1).then_some((30, 76, w - controls - 46, 18));
    let mut list = (INSET, TOP, width, height);
    let detail = if !matches!(m.tab, 0 | 2) {
        None
    } else if w >= 630 && (h < 430 || w >= 760) {
        // A short bottom dock has room for the inspector beside the list.
        list.2 = (width * 54 / 100).min(width - 303);
        Some((INSET + list.2 + 1, TOP, width - list.2 - 1, height))
    } else {
        list.3 = ((height / 2 / ROW).max(1) * ROW).min(height - 60);
        Some((INSET, TOP + list.3 + 1, width, height - list.3 - 1))
    };
    Layout {
        filter,
        list,
        detail,
    }
}

pub(crate) fn fields(m: &Model, w: i32, h: i32) -> (Option<Box2>, Option<Box2>) {
    if w < 300 || h < 210 {
        return (None, None);
    }
    let areas = layout(m, w, h);
    (
        areas.filter,
        areas
            .detail
            .map(|(x, y, width, height)| (x + 5, y + 31, width - 10, height - 34)),
    )
}

fn hit(s: &mut Scene, b: Box2, cmd: impl Into<String>) -> bool {
    let action = Hit(b, cmd.into());
    let hover = action.has(s.mouse);
    s.hits.push(action);
    hover
}

fn button(s: &mut Scene, p: Palette, b: Box2, cmd: impl Into<String>, label: &str, active: bool) {
    let hover = hit(s, b, cmd);
    if active || hover {
        s.rect(b, 3, if active { p.tint } else { p.hover });
    }
    s.text(
        b,
        label,
        11,
        if active { p.accent } else { p.ink },
        active,
        true,
    );
}

fn stroke(s: &mut Scene, x: i32, y: i32, points: &[(i32, i32)], c: u32) {
    let points = points
        .iter()
        .map(|(a, b)| ((x + a) as f32, (y + b) as f32))
        .collect();
    s.marks.push(Mark::Stroke(points, c, 1.35));
}

fn header(s: &mut Scene, m: &Model, w: i32, p: Palette) {
    s.rect((0, 0, w, 68), 0, p.bar);
    stroke(s, 18, 18, &[(-5, -4), (-9, 0), (-5, 4)], p.accent);
    stroke(s, 18, 18, &[(5, -4), (9, 0), (5, 4)], p.accent);
    stroke(s, 18, 18, &[(2, -6), (-2, 6)], p.accent);
    s.text(
        (34, 4, w - 228, 28),
        "Hasaki Dev Dock",
        13,
        p.ink,
        true,
        false,
    );
    for i in 0..4 {
        let x = w - 178 + 28 * i as i32;
        let b = (x - 13, 6, 26, 24);
        let hover = hit(s, b, format!("side:{i}"));
        let active = m.side == i;
        if active || hover {
            s.rect(b, 4, if active { p.tint } else { p.hover });
        }
        let c = if active { p.accent } else { p.soft };
        if i == 0 {
            stroke(s, x, 18, &[(-4, -3), (-4, -6), (7, -6), (7, 3), (4, 3)], c);
            stroke(s, x, 18, &[(-7, -2), (3, -2), (3, 6), (-7, 6), (-7, -2)], c);
        } else {
            stroke(s, x, 18, &[(-7, -6), (7, -6), (7, 6), (-7, 6), (-7, -6)], c);
            let pane = match i {
                1 => (x - 6, 13, 4, 10),
                2 => (x - 6, 20, 12, 3),
                _ => (x + 2, 13, 4, 10),
            };
            s.rect(pane, 0, c);
        }
    }
    s.rect((w - 79, 7, 49, 22), 3, p.line);
    s.rect((w - 78, 8, 47, 20), 2, p.field);
    button(s, p, (w - 78, 8, 47, 20), "full", "F12 Full", false);
    let b = (w - 29, 6, 23, 24);
    if hit(s, b, "close") {
        s.rect(b, 3, p.hover);
    }
    stroke(s, w - 18, 18, &[(-4, -4), (4, 4)], p.ink);
    stroke(s, w - 18, 18, &[(-4, 4), (4, -4)], p.ink);
    s.rect((0, 35, w, 1), 0, p.line);
    s.rect((0, 67, w, 1), 0, p.line);
    let labels = [
        "Network",
        "Console",
        "Storage & JWT",
        if w < 408 {
            "Vitals"
        } else {
            "Vitals & Viewport"
        },
    ];
    let width = (w - INSET * 2).min(540);
    let mut x = INSET;
    for (i, label) in labels.iter().enumerate() {
        let end = INSET + width * [22, 44, 74, 100][i] / 100;
        let b = (x, 36, end - x, 31);
        let active = m.tab == i;
        if hit(s, b, format!("tab:{i}")) {
            s.rect(b, 0, p.hover);
        }
        s.text(
            b,
            label,
            if w < 440 { 11 } else { 13 },
            if active { p.accent } else { p.ink },
            active,
            true,
        );
        if active {
            s.rect((x + 4, 66, end - x - 8, 2), 0, p.accent);
        }
        x = end;
    }
}

fn controls(s: &mut Scene, m: &Model, w: i32, p: Palette, filter: Option<Box2>) {
    s.rect((0, 68, w, 33), 0, p.bar);
    s.rect((0, 101, w, 1), 0, p.line);
    let right = w - INSET;
    if let Some((x, _, width, _)) = filter {
        s.rect((INSET, 73, x + width, 24), 3, p.line);
        s.rect((INSET + 1, 74, x + width - 2, 22), 2, p.field);
        stroke(
            s,
            17,
            84,
            &[
                (-4, 0),
                (-3, -3),
                (0, -4),
                (3, -3),
                (4, 0),
                (3, 3),
                (0, 4),
                (-3, 3),
                (-4, 0),
            ],
            p.soft,
        );
        stroke(s, 17, 84, &[(3, 3), (7, 7)], p.soft);
        if m.tab == 0 {
            let mut left = right - 222;
            for (i, (label, width)) in [("All", 30), ("Fetch/XHR", 66), ("WS", 33), ("Errors", 46)]
                .into_iter()
                .enumerate()
            {
                button(
                    s,
                    p,
                    (left, 74, width - 1, 22),
                    format!("filter:{i}"),
                    label,
                    m.filter == i,
                );
                left += width;
            }
        }
        let clear = (right - 45, 74, 45, 22);
        let hover = hit(s, clear, "clear");
        if hover {
            s.rect(clear, 4, if m.dark { 0x45292d } else { 0xfee2e2 });
        }
        let color = match (m.dark, hover) {
            (true, false) => 0xf87171,
            (true, true) => 0xef4444,
            (false, _) => 0xdc2626,
        };
        let (x, y, width, height) = clear;
        s.icon("trash", x + width / 2, y + height / 2, color, 0.8);
    } else {
        let storage = m.tab == 2;
        let (labels, cmd, current) = if storage {
            (
                ["Cookies", "LocalStorage", "SessionStorage"],
                "store",
                m.store,
            )
        } else {
            (["Desktop", "Tablet 768", "Mobile 390"], "device", m.device)
        };
        let width = (right - INSET - 58).min(390);
        let mut left = INSET;
        for (i, label) in labels.iter().enumerate() {
            let end = INSET + width * [27, 61, 100][i] / 100;
            button(
                s,
                p,
                (left, 73, end - left - 1, 24),
                format!("{cmd}:{i}"),
                label,
                current == i,
            );
            left = end;
        }
        button(s, p, (right - 56, 73, 56, 24), "refresh", "Refresh", false);
    }
}

fn detail_bar(s: &mut Scene, m: &Model, p: Palette, b: Box2) {
    let (x, y, w, h) = b;
    if x == INSET {
        s.rect((x, y - 1, w, 1), 0, p.line);
    } else {
        s.rect((x - 1, y, 1, h), 0, p.line);
    }
    s.rect((x, y, w, 27), 0, p.bar);
    s.rect((x, y + 27, w, 1), 0, p.line);
    if m.tab == 2 {
        let jwt = m.selected.is_some_and(|i| m.jwt.get(i) == Some(&true));
        let label = if jwt {
            "JWT · Header / Payload / exp"
        } else {
            "Giá trị"
        };
        s.text((x + 8, y, w - 16, 27), label, 13, p.accent, true, false);
        return;
    }
    let width = ((w - 80) / 3).min(108);
    for (i, label) in ["Headers", "Payload", "Response"].into_iter().enumerate() {
        let left = x + i as i32 * width;
        let b = (left, y, width, 27);
        button(s, p, b, format!("detail:{i}"), label, m.detail == i);
        if m.detail == i {
            s.rect((left + 6, y + 26, width - 12, 2), 0, p.accent);
        }
    }
    s.rect((x + w - 77, y + 4, 73, 20), 3, p.line);
    s.rect((x + w - 76, y + 5, 71, 18), 2, p.field);
    button(
        s,
        p,
        (x + w - 76, y + 5, 71, 18),
        "copy",
        "Copy cURL",
        false,
    );
}

fn signed_colors(dark: bool) -> (u32, u32) {
    if dark {
        (0xff8182, 0xf5b857)
    } else {
        (0xb42333, 0x945400)
    }
}

fn row(s: &mut Scene, m: &Model, p: Palette, b: Box2, cmd: &str, index: usize) {
    let (x, y, _, h) = b;
    let hover = hit(s, b, format!("{cmd}:{index}"));
    if m.selected == Some(index) {
        s.rect(b, 0, p.tint);
        s.rect((x, y, 2, h), 0, p.accent);
    } else if hover {
        s.rect(b, 0, p.hover);
    }
}

fn request(s: &mut Scene, m: &Model, p: Palette, b: Box2, r: &data::Request) {
    let (x, y, w, h) = b;
    let (error, warn) = signed_colors(m.dark);
    let color = match r.status {
        _ if r.failed || r.status >= 400 => error,
        300..=399 => warn,
        200..=299 => p.accent,
        100..=199 => p.sky,
        _ => p.soft,
    };
    let ws = r.kind == "WebSocket";
    let method = if ws { "WS" } else { &r.method };
    let path = r
        .url
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]));
    let name = if w < 520 {
        path.filter(|path| *path != "/").unwrap_or(&r.url)
    } else {
        &r.url
    };
    let code = match r.status {
        0 if r.failed => "ERR".into(),
        0 => "…".into(),
        value => value.to_string(),
    };
    let time = if ws && !r.finished && r.status == 101 {
        "Live".into()
    } else if !r.finished && r.status == 0 {
        "…".into()
    } else if r.ms >= 10000. {
        format!("{:.1} s", r.ms / 1000.)
    } else {
        format!("{:.0} ms", r.ms)
    };
    let size = match r.bytes {
        0 if !r.finished => "—".into(),
        0..1024 => format!("{} B", r.bytes),
        1024..1_048_576 => format!("{:.1} KB", r.bytes as f64 / 1024.),
        _ => format!("{:.1} MB", r.bytes as f64 / 1_048_576.),
    };
    s.text(
        (x + 7, y, 47, h),
        method,
        12,
        if ws { warn } else { p.sky },
        true,
        false,
    );
    s.text((x + 55, y, w - 213, h), name, 12, p.ink, false, false);
    let right = x + w;
    s.rect(
        (right - 153, y + 4, 34, 18),
        3,
        if (200..300).contains(&r.status) {
            p.tint
        } else {
            p.hover
        },
    );
    s.text((right - 153, y, 34, h), &code, 12, color, true, true);
    s.text((right - 117, y, 54, h), &time, 12, p.soft, false, true);
    s.text((right - 62, y, 61, h), &size, 12, p.soft, false, true);
}

fn list(s: &mut Scene, m: &Model, p: Palette, b: Box2) {
    let (x, top, w, h) = b;
    let mut y = top;
    let count = (h / ROW).max(0) as usize;
    let mut next = |s: &mut Scene| {
        let b = (x, y, w, ROW);
        y += ROW;
        if (y - top) / ROW % 2 == 0 {
            s.rect(b, 0, p.bar);
        }
        b
    };
    match m.tab {
        0 => {
            for (i, r) in m.filtered().skip(m.scroll).take(count) {
                let b = next(s);
                row(s, m, p, b, "request", i);
                request(s, m, p, b, r);
            }
        }
        1 => {
            for log in m.filtered_logs().skip(m.scroll).take(count) {
                let (_, y, _, _) = next(s);
                let (error, warn) = signed_colors(m.dark);
                let c = match log.level.as_str() {
                    "error" => error,
                    "warning" => warn,
                    _ => p.sky,
                };
                s.text((x + 7, y, 56, ROW), &log.level, 12, c, true, false);
                s.text(
                    (x + 67, y, w - 73, ROW),
                    &log.message,
                    12,
                    p.ink,
                    false,
                    false,
                );
            }
        }
        _ => {
            for (i, (key, _)) in m.items.iter().enumerate().skip(m.scroll).take(count) {
                let b = next(s);
                row(s, m, p, b, "item", i);
                s.text((x + 7, b.1, w - 78, ROW), key, 12, p.ink, false, false);
                let jwt = m.jwt.get(i) == Some(&true);
                let (label, c) = if jwt {
                    ("JWT", p.accent)
                } else {
                    ("••••••", p.soft)
                };
                s.text((x + w - 65, b.1, 60, ROW), label, 12, c, true, true);
            }
        }
    }
    if y == top {
        let label = match m.tab {
            0 => "Chưa có yêu cầu phù hợp",
            1 => "Chưa có thông báo phù hợp",
            _ => "Không có dữ liệu",
        };
        s.text(b, label, 13, p.soft, false, true);
    }
}

fn vitals(s: &mut Scene, m: &Model, p: Palette, b: Box2) {
    let (x, y, w, h) = b;
    for (i, label) in ["LCP", "CLS", "DOM Nodes", "JS Heap", "Tab RAM", "INP ≈"]
        .into_iter()
        .enumerate()
    {
        let n = i as i32;
        let (name, value) = if w >= 530 {
            let left = x + n * w / 6;
            let width = (n + 1) * w / 6 - n * w / 6;
            if i != 0 {
                s.rect((left, y + 14, 1, h - 28), 0, p.line);
            }
            let mid = y + h / 2;
            ((left, mid - 25, width, 22), (left, mid, width, 22))
        } else {
            let height = (h / 6).min(58);
            let top = y + n * height;
            s.rect((x, top + height - 1, w, 1), 0, p.line);
            (
                (x + 12, top, w / 2 - 12, height),
                (x + w / 2, top, w / 2, height),
            )
        };
        s.text(name, label, 13, p.soft, false, w >= 530);
        s.text(value, &m.vitals[i], 12, p.accent, true, true);
    }
}

fn footer(s: &mut Scene, m: &Model, p: Palette, w: i32, h: i32) {
    let y = h - FOOT;
    s.rect((0, y, w, FOOT), 0, p.bar);
    s.rect((0, y, w, 1), 0, p.line);
    if m.note.is_empty() {
        let (error, warn) = signed_colors(m.dark);
        let total = |level: &str| m.data.logs.iter().filter(|l| l.level == level).count();
        s.text(
            (10, y, 80, FOOT),
            &format!("{} Errors", total("error")),
            12,
            error,
            true,
            false,
        );
        s.text(
            (92, y, 78, FOOT),
            &format!("{} Warn", total("warning")),
            12,
            warn,
            false,
            false,
        );
        s.text(
            (174, y, w - 182, FOOT),
            &format!("{} Requests", m.data.requests.len()),
            12,
            p.soft,
            false,
            false,
        );
    } else {
        s.text((10, y, w - 20, FOOT), &m.note, 12, p.ink, false, false);
    }
}

pub(crate) fn draw(m: &Model, w: i32, h: i32, mouse: (i32, i32)) -> Scene {
    let mut scene = Scene {
        marks: Vec::new(),
        hits: Vec::new(),
        mouse,
    };
    let s = &mut scene;
    let p = palette(m.dark);
    s.rect((0, 0, w, h), 0, p.field);
    if w < 300 || h < 210 {
        // Remain a child during narrow layouts, with a usable exit.
        if w >= 40 && h >= 32 {
            button(s, p, (w - 32, 4, 28, 24), "close", "×", false);
            if w >= 128 {
                s.text((6, 4, w - 40, 24), "Dev Dock", 12, p.ink, true, false);
            }
        }
        return scene;
    }
    let areas = layout(m, w, h);
    header(s, m, w, p);
    controls(s, m, w, p, areas.filter);
    if m.tab == 3 {
        vitals(s, m, p, areas.list);
    } else {
        list(s, m, p, areas.list);
    }
    if let Some(b) = areas.detail {
        detail_bar(s, m, p, b);
    }
    footer(s, m, p, w, h);
    // Leave the 5-DIP resize strip free of all controls.
    match m.side {
        1 | 3 => {
            let edge = if m.side == 1 { w - 5 } else { 0 };
            s.rect((edge, 0, 5, h), 0, p.line);
            s.rect((edge + 2, h / 2 - 20, 1, 40), 0, p.soft);
        }
        2 => {
            s.rect((0, 0, w, 5), 0, p.line);
            s.rect((w / 2 - 20, 2, 40, 1), 0, p.soft);
        }
        _ => {}
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn intersects((x, y, w, h): Box2, (a, b, c, d): Box2) -> bool {
        x < a + c && a < x + w && y < b + d && b < y + h
    }

    #[test]
    fn network_and_console_clear_hit_the_red_trash_icon_in_a_narrow_dock() {
        fn strokes(scene: &Scene, color: u32) -> Vec<(&[gio::scene::Pt], f32)> {
            scene
                .marks
                .iter()
                .filter_map(|mark| match mark {
                    Mark::Stroke(path, c, width) if *c == color => Some((path.as_slice(), *width)),
                    _ => None,
                })
                .collect()
        }
        for tab in [0, 1] {
            for (dark, mouse, color) in [
                (true, (-1, -1), 0xf87171),
                (true, (311, 85), 0xef4444),
                (false, (-1, -1), 0xdc2626),
                (false, (311, 85), 0xdc2626),
            ] {
                let m = Model {
                    tab,
                    dark,
                    ..Default::default()
                };
                let scene = draw(&m, 340, 220, mouse);
                let clear = scene.hits.iter().find(|hit| hit.has((311, 85))).unwrap();
                assert_eq!(clear.1, "clear");
                assert_eq!(clear.0, (289, 74, 45, 22));
                assert!(!clear.has((334, 85)));
                assert!(
                    !scene
                        .marks
                        .iter()
                        .any(|mark| matches!(mark, Mark::Text(_, text, ..) if text == "Clear"))
                );
                let tint = if dark { 0x45292d } else { 0xfee2e2 };
                assert_eq!(
                    scene
                        .marks
                        .iter()
                        .any(|mark| matches!(mark, Mark::Fill(_, c, _) if *c == tint)),
                    clear.has(mouse)
                );

                // Compare every stroke against the shared icon at the chip row's center.
                let mut icon = Scene {
                    marks: vec![],
                    hits: vec![],
                    mouse,
                };
                icon.icon("trash", 311, 85, color, 0.8);
                assert!(!icon.marks.is_empty());
                assert_eq!(strokes(&scene, color), strokes(&icon, color));
            }
        }
    }

    #[test]
    fn controls_and_native_fields_do_not_cover_splitter_or_each_other() {
        for (w, h) in [
            (340, 220),
            (340, 660),
            (629, 220),
            (630, 220),
            (680, 520),
            (1250, 220),
        ] {
            for side in 0..4 {
                for tab in 0..4 {
                    let mut m = Model {
                        side,
                        tab,
                        ..Default::default()
                    };
                    m.data.event(
                        "Network.requestWillBeSent",
                        &json!({"requestId":"test","request":{"url":"https://example.org/"}}),
                    );
                    m.items.push(("key".into(), "private value".into()));
                    let scene = draw(&m, w, h, (-1, -1));
                    let (filter, detail) = fields(&m, w, h);
                    assert_eq!(filter.is_some(), tab <= 1);
                    assert_eq!(detail.is_some(), matches!(tab, 0 | 2));
                    let mut areas = Vec::new();
                    for b @ (x, y, width, height) in
                        scene.hits.iter().map(|h| h.0).chain(filter).chain(detail)
                    {
                        assert!(
                            width > 0
                                && height > 0
                                && x >= 5
                                && y >= 5
                                && x + width <= w - 5
                                && y + height <= h
                        );
                        assert!(areas.iter().all(|other| !intersects(*other, b)), "{b:?}");
                        areas.push(b);
                    }
                    for i in 0..4 {
                        let hit = scene
                            .hits
                            .iter()
                            .find(|hit| hit.has((w - 178 + i * 28, 18)))
                            .unwrap();
                        assert_eq!(hit.1, format!("side:{i}"));
                    }
                    assert!(scene.hits.iter().any(|hit| hit.1 == "full"));
                    assert!(scene.hits.iter().any(|hit| hit.1 == "close"));
                }
            }
        }
    }

    #[test]
    fn only_an_indicator_appears_in_the_storage_list() {
        let m = Model {
            tab: 2,
            items: vec![
                ("local".into(), "sensitive".into()),
                ("jwt".into(), "sensitive".into()),
            ],
            jwt: vec![false, true],
            ..Default::default()
        };
        let scene = draw(&m, 420, 600, (-1, -1));
        assert!(scene.hits.iter().any(|hit| hit.1 == "item:1"));
        let has = |text: &str| {
            scene
                .marks
                .iter()
                .any(|mark| matches!(mark, Mark::Text(_,s,..) if s == text))
        };
        assert!(has("JWT") && has("••••••") && !has("sensitive"));
    }

    #[test]
    fn request_hits_preserve_indices_after_filter_and_scroll() {
        let mut m = Model {
            tab: 0,
            filter: 1,
            scroll: 1,
            ..Default::default()
        };
        for (i, kind) in ["Fetch", "Document", "XHR", "Fetch"]
            .into_iter()
            .enumerate()
        {
            m.data.event("Network.requestWillBeSent", &json!({"requestId":i.to_string(),"type":kind,"request":{"url":"https://example.org/"}}));
        }
        let scene = draw(&m, 440, 640, (-1, -1));
        let requests: Vec<_> = scene
            .hits
            .iter()
            .map(|hit| hit.1.as_str())
            .filter(|cmd| cmd.starts_with("request:"))
            .collect();
        assert_eq!(requests, ["request:2", "request:0"]);
    }
}
