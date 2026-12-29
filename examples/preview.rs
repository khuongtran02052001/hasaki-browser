//! Recreate the native scene with vector primitives for visual inspection on Linux.
//! The OS title frame, edit-control caret and font metrics are not simulated.
use gio::scene::*;
use std::fmt::Write;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let dark = args.iter().any(|s| s == "dark");
    let urban = args.iter().any(|s| s == "urban");
    let small = args.iter().any(|s| s == "small");
    let retry = args.iter().any(|s| s == "retry");
    let popup = args
        .iter()
        .find(|a| matches!(a.as_str(), "menu" | "profiles" | "extensions" | "network"));
    let (w, h) = if small {
        (650, 420)
    } else if popup.is_some() {
        (1520, 900)
    } else {
        (1280, 820)
    };
    let tabs = [
        "khuongtran/tools",
        "Localhost:5173",
        if retry {
            "example.org"
        } else {
            "Hasaki · Tab mới"
        },
        "Rust Docs",
    ]
    .iter()
    .enumerate()
    .map(|(index, label)| Row {
        index,
        name: label.to_string(),
        sleeping: index == 3,
        muted: false,
        audible: false,
        pin: index == 0,
        blank: index == 2 && !retry,
        loading: index == 1,
        favicon: false,
        fraction: 1.,
    })
    .take(visible_rows(w))
    .collect();
    let show_marks =
        args.iter().any(|v| v == "marks") || (dark && !small && !urban && popup.is_none());
    let frame = Frame {
        w,
        h,
        spin: 32.,
        proxy: dark && popup.is_none(),
        loading: false,
        show_marks,
        bookmarks: ["GitHub", "API Reference", "Localhost", "CI", "Rust Book"]
            .into_iter()
            .enumerate()
            .map(|(i, s)| (i, s.into()))
            .collect(),
        bookmark_count: 5,
        dns: gio::profile::Dns::Cloudflare,
        profile: if dark { "Dev" } else { "Mặc định" }.into(),
        color: if dark { 0x14b8a6 } else { 0 },
        fade: 255,
        previous_mouse: (-1, -1),
        slide: None,
        drag: None,
        secure: retry,
        maximized: false,
        blocked: 14,
        blocking: true,
        zoom: 100,
        downloads: None,
        ram: Some(64),
        dark,
        home: true,
        empty: !retry,
        centered: !retry,
        installed: urban,
        urban,
        pane: 0,
        installing: false,
        badge: if args.iter().any(|s| s == "update") {
            gio::update::Badge::Available
        } else if args.iter().any(|s| s == "progress") {
            gio::update::Badge::Downloading(65)
        } else {
            gio::update::Badge::Hidden
        },
        saved: false,
        tabs,
        count: 4,
        active: 2,
        mouse: if popup.is_some() {
            (-1, -1)
        } else {
            (310, TAB_CENTER)
        },
        links: vec![],
    };
    let mut s = compose(&frame);
    if retry {
        let (x, y, b, hg) = field(w, frame.installed, frame.badge);
        s.marks.push(Mark::Text(
            (x + 32, y, b - 68, hg),
            "https://example.org/".into(),
            15,
            palette(dark).ink,
            false,
            false,
        ));
    } else if let Some((x, y, b, hg)) = search(w, h, content_top(show_marks)) {
        s.marks.push(Mark::Text(
            (x + 48, y, b - 127, hg),
            "Tìm kiếm hoặc nhập địa chỉ".into(),
            15,
            palette(dark).ink,
            false,
            false,
        ));
    }
    let overlay = s.marks.len();
    if let Some(name) = popup {
        use menu::{Menu, Target};
        if name == "network" {
            let p = palette(dark);
            let mut panel = network::panel(p, "IP đang dùng · ipify");
            panel.text(network::INPUT_RECT, "host:port", 14, p.soft, false, false);
            for (id, _, (x, y, _, _)) in network::BUTTONS {
                network::button(
                    &mut panel,
                    p,
                    id,
                    id == network::DIRECT || id == network::DNS + 1,
                    false,
                    false,
                    (x, y),
                );
            }
            s.marks.extend(panel.marks);
        } else {
            let menu = match name.as_str() {
                "profiles" => Menu::profiles(
                    &[
                        ("Default", "Mặc định", 0),
                        ("Dev", "Dev", 0x14b8a6),
                        ("project", "Dự án", 0x906bf2),
                    ],
                    if dark { "Dev" } else { "Default" },
                    Some("Trực tiếp"),
                ),
                "extensions" => Menu::profile_extensions(&Default::default()),
                _ => Menu::main(&frame.profile, frame.proxy, frame.ram, 0, dark, urban, true),
            };
            let page = menu.page(menu.height(h - BAR - 2 * menu::GAP), 0);
            s.marks.extend(menu.paint(page, dark, Some(Target::Row(2))));
        }
    }
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="Inter,Segoe UI,Arial,sans-serif" stroke-linejoin="round" stroke-linecap="round">"#
    );
    let pts = |points: Vec<Pt>| {
        points
            .into_iter()
            .map(|(x, y)| format!("{x:.2},{y:.2} "))
            .collect::<String>()
    };
    for (i, mark) in s.marks.into_iter().enumerate() {
        if i == overlay {
            writeln!(
                out,
                r#"<g transform="translate({} {})">"#,
                w - menu::WIDTH - menu::GAP,
                BAR + menu::GAP
            )
            .unwrap();
        }
        match mark {
            Mark::Spinner(x, y, color, start) => {
                let from = start.to_radians();
                let end = from + 260_f32.to_radians();
                writeln!(out,r##"<path d="M{} {} A6 6 0 1 1 {} {}" stroke="#{color:06x}" stroke-width="2" fill="none"/>"##,x as f32+6.*from.cos(),y as f32+6.*from.sin(),x as f32+6.*end.cos(),y as f32+6.*end.sin()).unwrap();
            }
            Mark::Favicon(..) => unreachable!("No remote icons in the offline preview"),
            Mark::Fill(v, c, g) => {
                let fill = if let Some((d, y, z)) = g {
                    write!(out,r##"<linearGradient id="g{i}" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="{y}" y2="{z}"><stop stop-color="#{c:06x}"/><stop offset="1" stop-color="#{d:06x}"/></linearGradient>"##).unwrap();
                    format!("url(#g{i})")
                } else {
                    format!("#{c:06x}")
                };
                writeln!(out, r#"<polygon points="{}" fill="{fill}"/>"#, pts(v)).unwrap();
            }
            Mark::Stroke(v, c, k) => writeln!(
                out,
                r##"<polyline points="{}" stroke="#{c:06x}" stroke-width="{k}" fill="none"/>"##,
                pts(v)
            )
            .unwrap(),
            Mark::Text((x, y, w, h), t, size, c, bold, center) => {
                let a = if center { "middle" } else { "start" };
                let left = if center { x + w / 2 } else { x };
                let top = y + h / 2 + (size as f32 * 0.34) as i32;
                let face = if t.ends_with(" MB") {
                    "Consolas,monospace"
                } else {
                    "Segoe UI,Arial,sans-serif"
                };
                let weight = if bold { 600 } else { 400 };
                let char_limit = (w as f32 / (size as f32 * 0.55)).floor() as usize;
                let t = if !center && t.chars().count() > char_limit && char_limit > 3 {
                    format!("{}…", t.chars().take(char_limit - 1).collect::<String>())
                } else {
                    t
                };
                let label = t.replace('&', "&amp;").replace('<', "&lt;");
                writeln!(out,r##"<text font-family="{face}" x="{left}" y="{top}" text-anchor="{a}" font-size="{size}" font-weight="{weight}" fill="#{c:06x}">{label}</text>"##).unwrap();
            }
        }
    }
    if popup.is_some() {
        out.push_str("</g>");
    }
    println!("{out}</svg>");
}
