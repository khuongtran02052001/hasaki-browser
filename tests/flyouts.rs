use gio::scene::{
    BAR, Mark,
    menu::{GAP, Item, Menu, Target, WIDTH},
    network,
};

#[test]
fn main_and_nested_menus_preserve_commands_and_hide_unavailable_actions() {
    for urban in [true, false] {
        for updates in [true, false] {
            let m = Menu::main("Default", false, Some(73), 3, false, urban, updates);
            let library = Menu::library();
            let commands = m
                .items
                .iter()
                .chain(&library.items)
                .map(|item| item.command)
                .collect::<std::collections::HashSet<_>>();
            assert_eq!(m.items.len() + library.items.len(), commands.len());
            for key in [
                "new",
                "quick",
                "profile",
                "ram",
                "library",
                "downloads",
                "history",
                "dock",
                "devtools",
                "extensions",
                "shield",
                "sleep",
                "theme",
                "about",
                "tabs",
                "bookmark-bar",
                "bookmarks",
                "restore",
            ] {
                assert!(commands.contains(key), "{key}");
            }
            assert_eq!(commands.contains("check-release"), updates);
            assert_eq!(commands.contains("proxy"), !urban);
            assert_eq!(commands.contains("vault"), !urban);
            assert!(!m.back && library.back);
            assert!(m.height(i32::MAX) <= 768 - BAR - 2 * GAP);
        }
    }
    let menu = Menu::profile_extensions(&Default::default());
    assert_eq!(
        menu.items
            .iter()
            .map(|item| item.command)
            .collect::<Vec<_>>(),
        [
            "muse-import",
            "urban-install",
            "addon-import",
            "dictionary",
            "privacy",
            "website"
        ]
    );
}
#[test]
fn profiles_highlight_only_the_current_identity_and_preserve_order() {
    let long = "x".repeat(32);
    let names = [
        ("Default", "Mặc định", 0),
        ("Dev", "Công việc", 0x01aabb),
        ("test", long.as_str(), 0xddddcc),
    ];
    let m = Menu::profiles(&names, "dev", Some("Trực tiếp"));
    assert_eq!(m.items[0].label, "Mặc định");
    assert_eq!(m.items[1].label, "Công việc");
    assert_eq!(m.items[1].avatar, Some(0x01aabb));
    assert!(m.items[1].selected);
    assert_eq!(m.items.iter().filter(|i| i.selected).count(), 1);
    assert_eq!(
        m.items.iter().map(|i| i.command).collect::<Vec<_>>(),
        [
            "open", "open", "open", "create", "rename", "proxy", "remove"
        ]
    );
    let one = Menu::profiles(&names[..1], "Default", None);
    assert_eq!(one.items.len(), 3);
    assert_eq!(one.items[1].command, "create");
    assert_eq!(one.items[2].command, "rename");
    let renamed = Menu::profiles(&[("Default", "Cá nhân", 0)], "DEFAULT", None);
    assert!(renamed.items[0].selected);
    assert_eq!(renamed.items[0].label, "Cá nhân");
    assert!(renamed.items.iter().all(|row| row.command != "remove"));
}

#[test]
fn theme_picker_shows_the_saved_mode_even_when_system_and_manual_colors_match() {
    use gio::theme::Theme;
    for (index, mode) in Theme::OPTIONS.into_iter().enumerate() {
        let picker = Menu::theme(mode);
        assert_eq!(
            picker
                .items
                .iter()
                .map(|i| i.label.as_str())
                .collect::<Vec<_>>(),
            ["Theo hệ thống", "Sáng", "Tối"]
        );
        assert_eq!(picker.items.iter().filter(|i| i.selected).count(), 1);
        assert!(picker.items[index].selected);
    }
}

#[test]
fn scrolling_and_keyboard_reveal_match_every_click_without_clipped_rows() {
    let long = Menu::new(
        "Danh sách tab",
        (0..50)
            .map(|n| {
                let i = Item::new("globe", format!("Tab {n}")).hint("Tên dài".repeat(25));
                if n % 4 == 0 { i.group() } else { i }
            })
            .collect(),
    )
    .submenu();
    for m in [long, Menu::main("Dev", true, None, 0, true, false, true)] {
        for h in [420, 501, 701, 768, 900] {
            let height = m.height(h - BAR - GAP * 2);
            assert!(BAR + GAP + height <= h - GAP);
            let mut page = m.page(height, 0);
            assert_eq!(m.hit(page, WIDTH - 24, 22), Some(Target::Close));
            assert_eq!(m.hit(page, 23, 22), m.back.then_some(Target::Back));
            assert_eq!(m.hit(page, 100, 43), None);
            for idx in (0..m.items.len()).chain((0..m.items.len()).rev()) {
                page = m.reveal(page, idx);
                assert!((page.first..page.end).contains(&idx));
                let mut count = 0;
                for mark in m.paint(page, idx % 2 == 0, Some(Target::Row(idx))) {
                    if let Mark::Text((x, y, w, h), label, ..) = mark {
                        assert!(
                            x >= 0 && y >= 0 && x + w <= WIDTH && y + h <= page.height && w > 0
                        );
                        if label == m.items[idx].label {
                            assert_eq!(m.hit(page, x + w / 2, y + h / 2), Some(Target::Row(idx)));
                            count += 1;
                        }
                    }
                }
                assert_eq!(count, 1);
                assert_eq!(
                    m.hit(page, WIDTH - 70, height - 20) == Some(Target::Up),
                    page.first > 0
                );
                assert_eq!(
                    m.hit(page, WIDTH - 28, height - 20) == Some(Target::Down),
                    page.end < m.items.len()
                );
            }
        }
    }
}
#[test]
fn network_controls_and_edit_fit_the_smallest_window_without_overlaps() {
    let mut areas = vec![network::INPUT_RECT];
    areas.extend(network::BUTTONS.iter().map(|v| v.2));
    for scale in [1., 1.25, 1.5] {
        let px = |n: i32| (n as f64 * scale).round() as i32;
        assert!(px(WIDTH + 2 * GAP) <= px(650) && px(BAR + GAP + network::HEIGHT + GAP) <= px(420));
        for (i, &(x, y, w, h)) in areas.iter().enumerate() {
            assert!(
                x >= 0
                    && y >= 0
                    && px(x) + px(w) <= px(WIDTH)
                    && px(y) + px(h) <= px(network::HEIGHT)
            );
            for &(a, b, c, d) in &areas[..i] {
                assert!(
                    px(x) + px(w) <= px(a)
                        || px(a) + px(c) <= px(x)
                        || px(y) + px(h) <= px(b)
                        || px(b) + px(d) <= px(y)
                );
            }
        }
    }
}

#[test]
fn system_commands_do_not_change_profile_and_network_navigation() {
    for urban in [false, true] {
        let m = Menu::main("Default", false, None, 0, true, urban, true);
        for id in ["default-browser", "shortcuts"] {
            assert!(m.items.iter().any(|i| i.command == id));
        }
        assert_eq!(m.items[2].command, "profile");
        if !urban {
            assert_eq!(m.items[3].command, "proxy");
            assert_eq!(
                m.hit(m.page(m.height(326), 0), 80, 169),
                Some(Target::Row(3))
            );
        }
    }
}
