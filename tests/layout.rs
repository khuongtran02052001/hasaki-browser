use gio::scene::*;
fn rect(s: &Scene, name: &str) -> Box2 {
    s.hits.iter().find(|h| h.1 == name).unwrap().0
}
fn layout<'a>(w: i32, h: i32, dark: bool, compact: bool, pane: i32) -> Frame<'a> {
    let _ = compact;
    let count = visible_rows(w);
    let tabs = (0..count)
        .map(|index| Row {
            index,
            name: "Tài liệu".into(),
            sleeping: false,
            muted: false,
            audible: false,
            pin: false,
            loading: false,
            favicon: false,
            fraction: 1.,
            blank: index == 0,
        })
        .collect();
    Frame {
        w,
        h,
        spin: 32.,
        proxy: dark,
        loading: false,
        show_marks: false,
        bookmarks: vec![],
        bookmark_count: 0,
        dns: gio::profile::Dns::System,
        profile: "Default".into(),
        color: 0,
        fade: 255,
        previous_mouse: (-1, -1),
        slide: None,
        drag: None,
        secure: false,
        maximized: false,
        blocked: 0,
        blocking: true,
        zoom: 100,
        downloads: None,
        ram: None,
        dark,
        home: true,
        empty: true,
        centered: false,
        installed: pane > 0,
        urban: pane > 0,
        pane,
        installing: false,
        badge: gio::update::Badge::Hidden,
        saved: false,
        tabs,
        count,
        active: 0,
        mouse: (-1, -1),
        recent: &[],
    }
}
#[test]
fn controls_stay_onscreen_and_do_not_lose_last_close() {
    for (w, h) in [
        (650, 420),
        (944, 600),
        (945, 600),
        (1200, 800),
        (1500, 940),
        (2560, 1440),
    ] {
        for (dark, compact, pane) in [(false, false, 0), (true, true, 0), (true, false, 390)] {
            let f = layout(w, h, dark, compact, pane);
            let s = compose(&f);
            for Hit((x, y, ww, hh), cmd) in &s.hits {
                assert!(
                    *x >= 0 && *y >= 0 && *ww > 0 && *hh > 0 && x + ww <= w && y + hh <= h,
                    "{cmd} at {x},{y} {ww}x{hh} in {w}x{h}"
                );
                if cmd.starts_with("tab:") {
                    assert!(y + hh <= h - 148);
                }
            }
            for cmd in [
                "new", "focus", "profile", "ram", "close:0", "bookmark", "theme", "menu",
            ] {
                let hit = s.hits.iter().find(|r| r.1 == cmd).unwrap();
                let (x, y, d, e) = hit.0;
                let first = s
                    .hits
                    .iter()
                    .rev()
                    .find(|v| v.has((x + d / 2, y + e / 2)))
                    .unwrap();
                assert_eq!(first.1, cmd, "{w}x{h}");
            }
            assert_eq!(s.hits.iter().any(|r| r.1 == "urban"), pane > 0);
            assert!(s.hits.iter().all(|r| r.1 != "translate"));
            if let Some((x, y, b, _)) = search(w - pane, h, BAR) {
                assert!(x >= 0 && x + b <= w - pane && y + 56 < h);
            }
        }
    }
}
#[test]
fn larger_tab_controls_are_clickable_all_the_way_to_the_edges() {
    for w in [650, 1280] {
        let f = layout(w, 720, true, false, 0);
        let s = compose(&f);
        for (cmd, size) in [("new", 36), ("close:0", 26), ("tabs", 32)] {
            let (x, y, b, h) = rect(&s, cmd);
            assert_eq!((b, h), (size, size));
            for (a, d) in [(x, y), (x + b - 1, y + h - 1)] {
                assert_eq!(hit_test(w, f.h, f.count, false, a, d), Zone::Client);
                assert_eq!(s.hits.iter().rev().find(|v| v.has((a, d))).unwrap().1, cmd);
            }
        }
        let (x, _, b, _) = rect(&s, "new");
        assert_eq!(
            hit_test(w, f.h, f.count, false, x + b + 2, TAB_CENTER),
            Zone::Caption
        );
        let toolbar = chrome_only(&f);
        assert_eq!(rect(&toolbar, "focus").3, 34);
        for cmd in ["back", "forward", "reload"] {
            let (x, y, width, height) = rect(&toolbar, cmd);
            assert_eq!((width, height), (36, 36));
            assert_eq!(hit_test(w, f.h, f.count, false, x, y), Zone::Client);
            assert!(x + width <= rect(&toolbar, "focus").0);
        }
    }
}

#[test]
fn recent_row_is_capped_and_never_moves_defaults_into_an_empty_cell() {
    let recent: Vec<_> = (0..5)
        .map(|i| (format!("Site {i}"), format!("https://example.org/{i}")))
        .collect();
    let defaults = [
        "https://github.com/",
        "http://localhost:5173/",
        "https://docs.rs/",
        "https://mail.google.com/",
        "https://www.youtube.com/",
        "https://stackoverflow.com/",
        "https://linear.app/",
        "https://chatgpt.com/",
    ];
    for (w, h) in [(650, 420), (760, 500), (1280, 720), (1440, 900)] {
        for count in 0..=5 {
            let mut f = layout(w, h, count % 2 == 0, false, 0);
            f.show_marks = true;
            f.bookmarks.push((0, "Bookmark".into()));
            f.bookmark_count = 1;
            f.recent = &recent[..count];
            let s = compose(&f);
            let tiles = s
                .hits
                .iter()
                .filter(|v| v.1.starts_with("go:"))
                .collect::<Vec<_>>();
            let n = count.min(4);
            assert_eq!(tiles.len(), n + 8);
            let (first, middle, last) = (tiles[0].0, tiles[n].0, tiles[n + 4].0);
            assert_eq!(first.0, middle.0);
            assert_eq!(middle.0, last.0);
            assert_eq!(first.1 == middle.1, count == 0);
            assert!(middle.1 + middle.3 < last.1 && last.1 + last.3 <= h);
            if n > 0 {
                assert!(first.1 + first.3 < middle.1);
            }
            for i in 0..n {
                assert_eq!(tiles[i].1, format!("go:https://example.org/{i}"));
                assert_eq!(tiles[i].0.1, first.1);
                assert_eq!(tiles[i].0.0, tiles[n + i].0.0);
            }
            for (i, url) in defaults.iter().enumerate() {
                let tile = tiles[n + i];
                assert_eq!(tile.1, format!("go:{url}"));
                assert_eq!(tile.0.1, if i < 4 { middle.1 } else { last.1 });
                assert!(tile.0.3 >= 42);
            }
        }
    }
    let mut urban = layout(1280, 720, false, false, 0);
    urban.urban = true;
    urban.recent = &recent;
    assert!(!compose(&urban).hits.iter().any(|v| v.1.starts_with("go:")));
}

#[test]
fn no_background_art_or_quick_links_for_running_site() {
    let mut f = layout(1240, 800, true, false, 0);
    f.home = false;
    f.empty = false;
    let s = compose(&f);
    assert!(s.marks.len() < 180);
    assert!(
        s.hits
            .iter()
            .all(|r| r.1 != "search" && !r.1.starts_with("go:"))
    );
}

#[test]
fn the_badge_is_clickable_without_covering_the_address_or_urban_controls() {
    use gio::update::Badge;
    for w in [650, 944, 945, 1200, 1920] {
        for dark in [false, true] {
            for installed in [false, true] {
                let mut f = layout(w, 500, dark, false, 0);
                f.installed = installed;
                assert!(!compose(&f).hits.iter().any(|hit| hit.1 == "update"));
                for badge in [
                    Badge::Available,
                    Badge::Downloading(30),
                    Badge::Downloading(100),
                ] {
                    f.badge = badge;
                    let s = compose(&f);
                    let hit = s.hits.iter().find(|h| h.1 == "update").unwrap();
                    let (x, y, width, height) = hit.0;
                    let (left, _, len, _) = field(w, installed, badge);
                    assert!(len >= 133 && x > left + len);
                    let red = s.marks.iter().find_map(|m| match m {
                        Mark::Fill(points, 0xf63753, _) => Some(points),
                        _ => None,
                    });
                    assert_eq!(red.is_some(), badge == Badge::Available);
                    if let Some(points) = red {
                        assert!(
                            points
                                .iter()
                                .all(|(x, y)| hit.has((x.round() as i32, y.round() as i32)))
                        );
                    }
                    for p in [
                        (x, y),
                        (x + width - 1, y + height - 1),
                        (x + width / 2, y + height / 2),
                    ] {
                        let hits: Vec<_> = s
                            .hits
                            .iter()
                            .filter(|h| h.has(p))
                            .map(|h| h.1.as_str())
                            .collect();
                        assert_eq!(hits, ["update"]);
                    }
                }
            }
        }
    }
}

#[test]
fn titlebar_routes_drag_resize_tabs_and_buttons_at_each_dpi() {
    for (w, h) in [(650, 420), (1280, 820)] {
        let mut f = layout(w, h, true, false, 0);
        f.count = 50;
        let scene = compose(&f);
        assert_eq!(hit_test(w, h, f.count, false, w - 169, 20), Zone::Caption);
        for (x, y, a, b) in [
            (1, 1, -1, -1),
            (w - 1, 1, 1, -1),
            (1, h - 1, -1, 1),
            (w - 1, h - 1, 1, 1),
            (1, 100, -1, 0),
            (w - 2, 100, 1, 0),
            (250, 1, 0, -1),
            (250, h - 1, 0, 1),
        ] {
            assert_eq!(hit_test(w, h, f.count, false, x, y), Zone::Resize(a, b));
            assert!(!matches!(
                hit_test(w, h, f.count, true, x, y),
                Zone::Resize(..)
            ));
        }
        for dpi in [1.0, 1.25, 1.5] {
            let pixel = |v: i32| (v as f64 * dpi).round() as i32;
            let logical = |v: i32| (pixel(v) as f64 / dpi).round() as i32;
            for Hit((x, y, b, d), cmd) in &scene.hits {
                if *y >= STRIP {
                    continue;
                }
                assert_eq!(
                    hit_test(w, h, f.count, false, logical(x + b / 2), logical(y + d / 2)),
                    Zone::Client,
                    "{cmd}"
                );
            }
            let area = field(w, true, gio::update::Badge::Available);
            let (x, y, b, height) = edit_rect(area, false, dpi, pixel(18));
            assert!(x >= pixel(area.0 + 30) && x + b <= pixel(area.0 + area.2 - 34));
            assert!((2 * y + height - pixel(area.1) - pixel(area.1 + area.3)).abs() <= 1);
        }
        let first = first_visible(w, 50, 49, 0);
        assert_eq!(first + visible_rows(w), 50);
        assert_eq!(first_visible(w, 50, 0, first), 0);
        assert!(!scene.hits.iter().any(|v| v.1 == "close:1"));
        f.mouse = (
            42 + (scene.hits.iter().find(|v| v.1 == "tab:0").unwrap().0).2 + 20,
            20,
        );
        assert!(compose(&f).hits.iter().any(|v| v.1 == "close:1"));
    }
}

#[test]
fn bookmarks_have_distinct_targets_and_leave_space_for_overflow() {
    for w in [650, 1280] {
        let mut frame = layout(w, 420, false, false, 0);
        frame.bookmarks = (0..50).map(|n| (n, format!("Site {n}"))).collect();
        frame.bookmark_count = 50;
        assert_eq!(frame.top(), BAR);
        assert!(
            !compose(&frame)
                .hits
                .iter()
                .any(|h| h.1.starts_with("mark:"))
        );
        frame.show_marks = true;
        assert_eq!(frame.top(), BAR + 28);
        let hits = compose(&frame).hits;
        assert!(hits.iter().any(|h| h.1 == "mark:0"));
        assert!(hits.iter().any(|h| h.1 == "bookmarks"));
        for h in hits.iter().filter(|h| h.1.starts_with("mark:")) {
            let (x, y, b, d) = h.0;
            assert!(y >= BAR && y + d <= frame.top() && x + b < w);
            assert_eq!(
                hits.iter()
                    .filter(|r| r.has((x + b / 2, y + d / 2)))
                    .count(),
                1
            );
        }
    }
}
#[test]
fn tab_baselines_separator_and_urban_top_at_each_scale() {
    for width in [650, 900, 1280] {
        let mut f = layout(width, 720, false, false, 0);
        let plain = compose(&f);
        let (x, y, w, h) = rect(&plain, "tab:0");
        f.mouse = (x + w + 10, TAB_CENTER);
        let hover = compose(&f);
        assert_eq!(rect(&hover, "tab:1"), rect(&plain, "tab:1"));
        assert_eq!(rect(&hover, "tab:1"), (x + w, y, w, h));
        assert_eq!(y + h, STRIP);
        for scale in [1.0, 1.25, 1.5] {
            let px = |a: i32| (a as f64 * scale).round() as i32;
            for cmd in ["close:0", "close:1"] {
                let (_, t, _, height) = rect(&hover, cmd);
                assert!((px(t) + px(t + height) - 2 * px(TAB_CENTER)).abs() <= 1);
            }
        }
        for mark in &hover.marks {
            if let Mark::Fill(pts, c, ..) = mark
                && *c == palette(false).line
            {
                assert!(
                    !pts.iter().any(|&(a, b)| b == (STRIP - 1) as f32
                        && a > x as f32
                        && a < (x + w) as f32)
                );
            }
        }
        for marks in [false, true] {
            let (a, b, c, d) = panel_bounds(width, 720, marks);
            assert_eq!((a + c, b, b + d), (width, content_top(marks), 720));
        }
        assert!(plain.hits.iter().any(|h| h.1 == "proxy"));
        f.loading = true;
        assert!(compose(&f).hits.iter().any(|h| h.1 == "stop"));
    }
}
#[test]
fn animation_has_bounded_duration_and_monotone_width() {
    assert_eq!(
        (motion_fraction(0, false), motion_fraction(140, false)),
        (0., 1.)
    );
    assert_eq!(
        (motion_fraction(0, true), motion_fraction(120, true)),
        (1., 0.)
    );
    for ms in 0..150 {
        assert!(motion_fraction(ms, false) <= motion_fraction(ms + 1, false));
        assert!(motion_fraction(ms, true) >= motion_fraction(ms + 1, true));
    }
}

#[test]
fn a_failed_page_has_a_retry_target_and_never_reuses_the_start_screen() {
    for (w, h) in [(650, 420), (1200, 800), (1920, 1080)] {
        for dark in [false, true] {
            let mut f = layout(w, h, dark, false, 0);
            f.empty = false;
            f.tabs[0].blank = false;
            let retry = compose(&f);
            assert!(
                retry
                    .hits
                    .iter()
                    .any(|v| v.1 == "reload" && v.0.1 > f.top())
            );
            assert!(
                !retry
                    .hits
                    .iter()
                    .any(|v| v.1 == "search" || v.1.starts_with("go:"))
            );
            f.home = false;
            assert!(!compose(&f).hits.iter().any(|v| v.0.1 >= f.top()));
        }
    }
}
#[test]
fn strip_and_full_paint_agree_for_one_to_three_tabs_across_transitions() {
    for count in 1..=3 {
        for active in 0..count {
            let mut frame = layout(1280, 720, false, false, 0);
            frame.tabs.truncate(count);
            frame.count = count;
            frame.active = active;
            for ms in [0, 1, 16, 64, 119, 120, 139, 140] {
                for closing in [true, false] {
                    frame.tabs[active].fraction = motion_fraction(ms, closing);
                    frame.mouse = (310, TAB_CENTER);
                    let strip = strip_only(&frame);
                    let full = compose(&frame);
                    let tabs = |s: &Scene| {
                        s.hits
                            .iter()
                            .filter(|v| v.1.starts_with("tab:") || v.1.starts_with("close:"))
                            .map(|v| (v.0, v.1.clone()))
                            .collect::<Vec<_>>()
                    };
                    assert_eq!(tabs(&strip), tabs(&full));
                    for ((_, y, w, h), id) in tabs(&strip) {
                        assert!(w > 0);
                        if id.starts_with("tab:") {
                            assert_eq!((y, y + h), (TAB_TOP, STRIP));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn animated_tab_text_and_highlights_stay_inside_the_strip_at_fractional_dpi() {
    for w in [650, 759, 760, 1001, 1280, 1920] {
        let mut f = layout(w, 420, false, false, 0);
        f.count = 50;
        f.active = 1;
        f.color = 0x00aaee;
        for row in &mut f.tabs {
            row.name = format!("{} {} 🚀", row.index, "Tài liệu".repeat(40));
        }
        for ms in [0, 1, 3, 9, 17, 28, 49, 100, 140] {
            f.tabs[1].fraction = motion_fraction(ms, false);
            let s = strip_only(&f);
            let mut end = 0;
            for Hit((x, y, width, h), id) in &s.hits {
                if id.starts_with("tab:") {
                    assert!(*x >= end);
                    end = x + width;
                    assert_eq!(y + h, STRIP);
                } else if id == "new" {
                    assert!(*x >= end && x + width <= w - 138);
                }
            }
            for m in &s.marks {
                match m {
                    Mark::Fill(points, ..) | Mark::Stroke(points, ..) => {
                        for (x, y) in points {
                            assert!(
                                (0.0..=w as f32).contains(x) && (0.0..=STRIP as f32).contains(y),
                                "{x},{y} at {w}"
                            );
                        }
                    }
                    Mark::Text((x, y, width, h), label, ..) => {
                        let tab = format!("tab:{}", label.split_whitespace().next().unwrap());
                        let (left, top, tw, th) = s.hits.iter().find(|hit| hit.1 == tab).unwrap().0;
                        for scale in [1., 1.25, 1.5] {
                            let px = |a: i32| (a as f64 * scale).round() as i32;
                            assert!(px(*x) > px(left + 26) && px(x + width) < px(left + tw - 26));
                            assert!(px(*y) > px(top + 2) && px(y + h) < px(top + th));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn toolbar_avatar_and_label_track_renames_even_at_minimum_width() {
    for w in [650, 760, 1200] {
        let mut frame = layout(w, 500, true, false, 0);
        frame.profile = "đội thiết kế".into();
        let scene = compose(&frame);
        let hit = scene.hits.iter().find(|h| h.1 == "profile").unwrap();
        for text in ["Đ", frame.profile.as_str()] {
            assert!(scene.marks.iter().any(|m| matches!(m,
                Mark::Text((x, y, width, height), label, ..)
                if label == text && hit.has((*x, y + height / 2))
                    && hit.has((x + width - 1, y + height / 2))
            )));
        }
    }
}
#[test]
fn compact_toolbar_keeps_one_network_control_and_no_duplicate_extension_picker() {
    for w in [650, 759, 760, 959, 960, 1280, 1920] {
        for h in [420, 600, 900] {
            let mut f = layout(w, h, true, false, 0);
            f.installed = true;
            f.profile = "A".repeat(32);
            f.badge = gio::update::Badge::Available;
            let recent: Vec<_> = (0..8)
                .map(|i| ("B".repeat(250), format!("https://example.org/{i}")))
                .collect();
            f.recent = &recent;
            let s = compose(&f);
            let tools = s
                .hits
                .iter()
                .filter(|hit| (STRIP..BAR).contains(&hit.0.1))
                .collect::<Vec<_>>();
            for id in [
                "profile", "proxy", "ram", "adblock", "theme", "menu", "urban", "update",
            ] {
                assert_eq!(tools.iter().filter(|hit| hit.1 == id).count(), 1);
            }
            assert!(s.hits.iter().all(|hit| hit.1 != "extensions"));
            let (x, _, b, _) = field(w, true, f.badge);
            assert!(b >= 200);
            let mut right = x + b;
            for hit in tools.iter().filter(|hit| hit.0.0 >= x + b) {
                let (left, _, width, _) = hit.0;
                assert!(left >= right && left + width <= w);
                right = left + width;
            }
            let links = s
                .hits
                .iter()
                .filter(|hit| hit.1.starts_with("go:"))
                .collect::<Vec<_>>();
            assert_eq!(links.len(), 12);
            for hit in links {
                let (x, y, b, d) = hit.0;
                assert!(x >= 0 && x + b <= w && y + d <= h);
                assert_eq!(
                    s.hits
                        .iter()
                        .filter(|v| v.has((x + b / 2, y + d / 2)))
                        .count(),
                    1
                );
            }
        }
    }
}

#[test]
fn hasaki_palette_chrome_and_home() {
    let d = palette(true);
    assert_eq!(
        [
            d.side, d.bar, d.field, d.line, d.hover, d.accent, d.sky, d.green, d.ink, d.soft
        ],
        [
            0x0e1117, 0x161b22, 0x0d1117, 0x262c36, 0x30363d, 0x14b8a6, 0x38bdf8, 0x22c55e,
            0xf0f6fc, 0x8b949e
        ]
    );
    let l = palette(false);
    assert_eq!(
        [l.side, l.bar, l.line, l.accent, l.ink, l.soft],
        [0xf3f5f8, 0xffffff, 0xd8dee6, 0x0d9488, 0x0f172a, 0x475569]
    );
    assert_eq!(
        (STRIP, BAR - STRIP, BOOKMARKS, menu::WIDTH),
        (42, 44, 28, 368)
    );
    for dark in [true, false] {
        let mut f = layout(1280, 820, dark, false, 0);
        f.show_marks = true;
        let s = compose(&f);
        for name in ["quick", "sleep", "devtools"] {
            assert!(s.hits.iter().any(|h| h.1 == name && h.0.1 > f.top()));
        }
        assert_eq!(s.hits.iter().filter(|h| h.1.starts_with("go:")).count(), 8);
        assert!(
            s.marks
                .iter()
                .any(|m| matches!(m,Mark::Text(_,text,..) if text=="Hasaki"))
        );
        let version = format!("v{} · ", gio::update::VERSION);
        assert!(s.marks.iter().any(|m| matches!(m,
            Mark::Text(_, text, ..) if text.starts_with(&version)
        )));
        for scale in [1., 1.25, 1.5] {
            let field = field(f.w, false, f.badge);
            let (x, _, w, _) = edit_rect(field, false, scale, 19);
            assert!(x + w < ((field.0 + field.2 - 87) as f64 * scale) as i32);
        }
    }
}
#[test]
fn tab_drag_keeps_the_active_page_and_rolls_back_on_cancel() {
    let w = 1200;
    let mut f = layout(w, 720, false, false, 0);
    f.tabs.truncate(4);
    f.count = 4;
    let (x, _, width, _) = rect(&strip_only(&f), "tab:1");
    let down = x + 11;
    for selected in 0..4 {
        for cancel in [false, true] {
            let mut ids = [51, 72, 83, 94];
            let mut active = selected;
            let page_id = ids[active];
            let mut drag = TabDrag::press(w, ids.len(), 0, 1, down).unwrap();
            assert!(!drag.move_to(&mut ids, &mut active, down + 6, true));
            assert_eq!(drag.lifted(), None);
            assert!(drag.move_to(&mut ids, &mut active, down + 7, true));
            assert_eq!(drag.lifted(), Some(1));
            drag.move_to(&mut ids, &mut active, down + width - 1, true);
            assert_eq!(ids, [51, 72, 83, 94]);
            drag.move_to(&mut ids, &mut active, down + width, true);
            assert_eq!(ids, [51, 83, 72, 94]);
            assert_eq!(ids[active], page_id);
            assert!(drag.animating());
            drag.move_to(&mut ids, &mut active, w * 2, true);
            assert_eq!(ids, [51, 83, 94, 72]);
            assert_eq!(ids[active], page_id);
            assert_eq!(drag.finish(&mut ids, &mut active, cancel), None);
            assert_eq!(ids[active], page_id);
            assert_eq!(
                ids,
                if cancel {
                    [51, 72, 83, 94]
                } else {
                    [51, 83, 94, 72]
                }
            );
        }
    }
}

#[test]
fn tab_drag_clamps_and_paints_grabbed_tab_last_in_a_scrolled_strip() {
    let w = 750;
    let first = 3;
    fn scrolled(w: i32, first: usize, drag: Option<&TabDrag>) -> Frame<'_> {
        let mut f = layout(w, 500, true, false, 0);
        for row in &mut f.tabs {
            row.index += first;
        }
        f.count = 12;
        f.active = 4;
        f.drag = drag;
        f
    }
    let f = scrolled(w, first, None);
    let mut ids: Vec<_> = (0..f.count).collect();
    let mut active = f.active;
    let (x, y, width, _) = rect(&strip_only(&f), "tab:4");
    let down = x + 24;
    let mut drag = TabDrag::press(w, f.count, first, 4, down).unwrap();
    drag.move_to(&mut ids, &mut active, down - 23, false);
    let f = scrolled(w, first, Some(&drag));
    let scene = strip_only(&f);
    assert_eq!(rect(&scene, "tab:4").0, x - 23);
    let hit = scene
        .hits
        .iter()
        .rev()
        .find(|h| h.has((x - 15, y + 10)))
        .unwrap();
    assert_eq!(hit.1, "tab:4");
    assert_eq!(rect(&compose(&f), "tab:4"), rect(&scene, "tab:4"));
    let close = scene
        .hits
        .iter()
        .rev()
        .find(|h| h.has((x - 23 + width - 16, TAB_CENTER)))
        .unwrap();
    assert_eq!(close.1, "close:4");
    drag.move_to(&mut ids, &mut active, -500, false);
    assert_eq!(active, first);
    assert_eq!(ids[..5], [0, 1, 2, 4, 3]);
    assert!(!drag.animating());
    let clamped = scrolled(w, first, Some(&drag));
    assert_eq!(rect(&strip_only(&clamped), "tab:3").0, x - width);
    assert_eq!(drag.finish(&mut ids, &mut active, true), None);
    assert_eq!(active, 4);
    let press = TabDrag::press(w, ids.len(), first, 4, down).unwrap();
    assert_eq!(press.finish(&mut ids, &mut active, false), Some(4));
}

#[test]
fn motion_and_idle_cleanup() {
    assert_eq!(
        (OPEN_MS, CLOSE_MS, SLIDE_MS, HOVER_MS, POPUP_MS),
        (140, 120, 120, 90, 110)
    );
    assert_eq!(motion_fraction(70, false), 0.875);
    assert_eq!(motion_fraction(60, true), 0.5);
    assert!(1. - motion_fraction(20, true) < 0.1);
    assert_eq!(popup_frame(0), (0, 6));
    assert_eq!(popup_frame(110), (255, 0));
    for ms in 0..125 {
        assert!(popup_frame(ms).0 <= popup_frame(ms + 1).0);
        assert!(popup_frame(ms).1 >= popup_frame(ms + 1).1);
    }
    assert!(!needs_frames(true, false, false, false, false));
    assert!(!needs_frames(false, true, false, true, true));
    assert!(needs_frames(false, false, true, false, false));
    for i in 0..4 {
        assert!(needs_frames(true, i == 0, i == 1, i == 2, i == 3));
    }
}
#[test]
fn stripe_slides_and_pill_lerps_without_changing_click_targets() {
    let mut f = layout(1280, 820, true, false, 0);
    f.color = 0xabc123;
    let start = rect(&compose(&f), "tab:0").0;
    f.active = 1;
    let end = rect(&compose(&f), "tab:1").0;
    let (x, y, w, h) = rect(&compose(&f), "ram");
    f.mouse = (x + w / 2, y + h / 2);
    let p = palette(true);
    for fade in [0, 127, 255] {
        f.fade = fade;
        f.slide = Some((start, fade as f32 / 255.));
        let s = chrome_only(&f);
        assert_eq!(rect(&s, "ram"), (x, y, w, h));
        let stripe = s
            .marks
            .iter()
            .find_map(|m| match m {
                Mark::Fill(pts, 0xabc123, _) if pts.iter().all(|pt| pt.1 <= 8.) => {
                    Some(pts.iter().map(|pt| pt.0).fold(f32::MAX, f32::min) as i32)
                }
                _ => None,
            })
            .unwrap();
        assert!((stripe - 9 - start - ((end - start) * i32::from(fade) / 255)).abs() <= 1);
        let fill = s
            .marks
            .iter()
            .find_map(|m| match m {
                Mark::Fill(pts, c, _)
                    if pts
                        .iter()
                        .any(|pt| pt.0 == x as f32 && pt.1 == (y + h / 2) as f32) =>
                {
                    Some(*c)
                }
                _ => None,
            })
            .unwrap();
        match fade {
            0 => assert_eq!(fill, p.field),
            255 => assert_eq!(fill, p.hover),
            _ => assert!(fill > p.field && fill < p.hover),
        }
    }
}

#[test]
fn drag_coalesces_bursts_tracks_scrolled_bounds_and_stops_after_drop() {
    for scale in [1.0_f64, 1.25, 1.5] {
        let dip = |x: i32| ((x as f64 * scale).round() / scale).round() as i32;
        let mut ids = [0, 1, 2, 3, 4, 5];
        let mut active = 3;
        let mut f = layout(1450, 900, true, false, 0);
        f.count = ids.len();
        f.tabs.truncate(f.count);
        let down = rect(&strip_only(&f), "tab:1").0 + 10;
        let mut drag = TabDrag::press(1450, ids.len(), 1, 2, dip(down)).unwrap();
        for x in down..=2400 {
            drag.queue(dip(x));
        }
        assert_eq!(drag.lifted(), None);
        assert!(drag.animating());
        assert!(drag.frame(&mut ids, &mut active, true));
        assert_eq!(ids, [0, 1, 3, 4, 5, 2]);
        assert_eq!(ids[active], 3);
        assert!(drag.animating());
        drag.queue(i32::MIN);
        assert!(drag.frame(&mut ids, &mut active, true));
        assert_eq!(drag.lifted(), Some(1));
        assert_eq!(ids, [0, 2, 1, 3, 4, 5]);
        let mut gesture = Some(drag);
        gesture.as_mut().unwrap().queue(i32::MAX);
        assert_eq!(
            gesture.take().unwrap().finish(&mut ids, &mut active, false),
            None
        );
        assert_eq!(ids, [0, 1, 3, 4, 5, 2]);
        assert_eq!(ids[active], 3);
        assert!(!needs_frames(
            true,
            false,
            false,
            false,
            gesture.is_some_and(|d| d.animating())
        ));
    }
}

#[test]
fn drop_before_first_timer_uses_release_and_cancel_discards_queued_swap() {
    for cancel in [false, true] {
        let mut ids = [1, 2, 3];
        let mut active = 0;
        let mut drag = TabDrag::press(
            1100,
            3,
            0,
            0,
            rect(&strip_only(&layout(1100, 720, false, false, 0)), "tab:0").0 + 10,
        )
        .unwrap();
        drag.queue(1099);
        assert_eq!(drag.finish(&mut ids, &mut active, cancel), None);
        assert_eq!(ids, if cancel { [1, 2, 3] } else { [2, 3, 1] });
        assert_eq!(ids[active], 1);
    }
}

#[test]
fn split_view_and_docked_edges_are_exact_at_fractional_dpi() {
    for d in [1.0_f64, 1.25, 1.5] {
        for client in [(1471_u32, 901_u32), (977, 617), (1921, 1081)] {
            let w = (client.0 as f64 / d).round() as i32;
            let h = (client.1 as f64 / d).round() as i32;
            let convert = |r| client_pixels(r, d, client);
            for show in [false, true] {
                let top = content_top(show);
                for split in [1, 137, 338, 441] {
                    let page = (0, top, w - split, h - top);
                    let dock = convert((w - split, top, split, h - top));
                    let (left, right) = split_mobile(page);
                    let a = convert(left);
                    let b = convert(right);
                    assert_eq!(a.0 + a.2, b.0);
                    assert_eq!(b.0 + b.2, dock.0);
                    assert_eq!(dock.0 + dock.2, client.0 as i32);
                    assert_eq!(a.1, dock.1);
                    assert_eq!(a.1 + a.3, client.1 as i32);
                    let above = convert((0, top, w, h - top - 223));
                    let below = convert((0, h - 223, w, 223));
                    assert_eq!(above.1 + above.3, below.1);
                    assert_eq!(below.1 + below.3, client.1 as i32);
                }
            }
        }
    }
}

#[test]
fn pinned_tabs_protect_against_close_and_surface_audio_controls() {
    let mut f = layout(1250, 800, true, false, 0);
    f.tabs[0].pin = true;
    f.tabs[0].muted = true;
    f.tabs[1].audible = true;
    f.zoom = 125;
    f.downloads = Some(37);
    let s = compose(&f);
    assert!(!s.hits.iter().any(|h| h.1 == "close:0"));
    assert_eq!(rect(&s, "tab:0").2, PIN_WIDTH);
    let (x, _, width, _) = rect(&s, "new");
    let edge = x + width + 2;
    assert_eq!(frame_hit(f.w, f.h, edge, false, edge - 3, 20), Zone::Client);
    assert_eq!(frame_hit(f.w, f.h, edge, false, edge, 20), Zone::Caption);
    assert!(rect(&s, "mute:0").0 < rect(&s, "tab:1").0);
    assert!(rect(&s, "mute:1").0 > rect(&s, "tab:1").0);
    f.active = 1;
    let audio = compose(&f);
    let (mute, _, width, _) = rect(&audio, "mute:1");
    assert!(mute + width <= rect(&audio, "close:1").0);
    f.active = 0;
    assert!(rect(&s, "zoom-reset").2 > 0);
    assert!(rect(&s, "downloads").2 > 0);
    f.zoom = 100;
    f.tabs[1].audible = false;
    assert!(
        !compose(&f)
            .hits
            .iter()
            .any(|h| h.1 == "zoom-reset" || h.1 == "mute:1")
    );
}
