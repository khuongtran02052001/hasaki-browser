use gio::{
    Entry, radar,
    scene::{Split, StripLayout, TabDrag},
    session::{Closed, SavedTab, Session, Store, move_tab, pin_target, zoom_step},
    suggest::Recent,
};
use std::{fs, io};
use zeroize::Zeroizing;

fn tab(host: &str) -> SavedTab {
    SavedTab {
        url: format!("https://{host}/"),
        title: host.into(),
        container: Some("FE-dev".into()),
        pin: false,
        muted: true,
    }
}
fn copy(bytes: &[u8], _: bool) -> io::Result<Zeroizing<Vec<u8>>> {
    Ok(Zeroizing::new(bytes.to_vec()))
}

#[test]
fn profile_restore_keeps_selected_page_and_private_urls_out_of_storage() {
    let dir = std::env::temp_dir().join(format!("hasaki-session-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let other = dir.join("other");
    fs::create_dir(&other).unwrap();
    let mut pin = tab("pinned.test");
    pin.pin = true;
    let mut query = tab("example.test");
    query.url.push_str("docs?token=secret#sensitive");
    query.title = "secret".into();
    let mut items = vec![
        Some(query),
        None,
        Some(tab("normal.test")),
        Some(pin.clone()),
    ];
    for url in [
        "file:///private",
        "javascript:alert(1)",
        "about:blank",
        "data:text/html,abc",
        "https://user:pass@site.test",
        "https://a.test/oauth",
        "https://passwords.google.com/",
    ] {
        items.push(Some(SavedTab {
            url: url.into(),
            ..Default::default()
        }));
    }
    let snapshot = Session::capture(2, items);
    assert_eq!(snapshot.active, 1);
    assert_eq!(snapshot.tabs.len(), 3);
    assert_eq!(snapshot.tabs[0].url, "https://example.test/docs");
    assert!(snapshot.tabs[0].title.is_empty());
    {
        let store = Store::open(&dir, copy).unwrap();
        store.save(&dir, snapshot).unwrap();
        let second = Store::open(&dir, copy).unwrap();
        assert!(second.load(&dir).is_none());
        second.save(&dir, Session::default()).unwrap();
        assert!(Store::open(&other, copy).unwrap().load(&other).is_none());
    }
    {
        let store = Store::open(&dir, copy).unwrap();
        let session = store.load(&dir).unwrap();
        assert_eq!(session.tabs[0], pin);
        assert_eq!(session.active, 2);
        assert_eq!(session.tabs[session.active], tab("normal.test"));
        store.save(&dir, Session::default()).unwrap();
        assert!(store.load(&dir).is_none());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn undo_close_is_lifo_bounded_and_respects_new_pin_boundary() {
    let mut closed = Closed::default();
    for i in 0..30 {
        closed.push(i, tab(&format!("site{i}.test")));
    }
    closed.push(2, tab("accounts.google.com"));
    for i in (5..30).rev() {
        assert_eq!(
            closed.pop(20, 7),
            Some((i.clamp(7, 20), tab(&format!("site{i}.test"))))
        );
    }
    assert!(closed.pop(0, 0).is_none());
    closed.push(1, tab("clear.test"));
    closed.clear();
    assert!(closed.pop(0, 0).is_none());
}

#[test]
fn pin_and_duplicate_keep_selection_audio_and_container() {
    let mut tabs = [tab("first.test"), tab("second.test"), tab("last.test")];
    let mut active = 1;
    let to = pin_target(2, 0);
    tabs[2].pin = true;
    move_tab(&mut tabs, &mut active, 2, to);
    assert_eq!(active, 2);
    assert_eq!(tabs[active].title, "second.test");
    assert!(tabs[0].pin);
    assert_eq!(tabs[0].duplicate(), tab("last.test"));
    assert_eq!(pin_target(0, 2), 1);
}

#[test]
fn drag_tear_off_preserves_exact_target_and_rolls_back_order() {
    let strip = StripLayout::new(960, 32, 2);
    let visible = strip.indices(31, strip.reveal(31, 0)).collect::<Vec<_>>();
    assert_eq!(&visible[..2], &[0, 1]);
    assert_eq!(visible.last(), Some(&31));
    let mut drag = TabDrag::press_in(strip, 0, 2, 2, 157).unwrap();
    let mut ids: Vec<_> = (0..32).collect();
    let mut active = 2;
    drag.move_to(&mut ids, &mut active, 630, false);
    assert_ne!(active, 2);
    assert_eq!(drag.tear_off(40, 32), None);
    assert_eq!(drag.tear_off(120, 1), None);
    assert_eq!(drag.tear_off(-60, 32), Some(2));
    drag.finish(&mut ids, &mut active, true);
    assert_eq!(ids, (0..32).collect::<Vec<_>>());
    assert_eq!(active, 2);
    let mut page = tab("local.test");
    page.url.push_str("docs?q=one#two");
    assert_eq!(page.transfer(), Some(page.clone()));
    page.container = Some("../other".into());
    assert_eq!(page.transfer(), None);
}

#[test]
fn autocomplete_uses_local_prefixes_and_preserves_target_scheme() {
    let entry = |url: &str| Entry {
        title: "Local".into(),
        url: url.into(),
        ts: 0,
    };
    let recent = Recent::default();
    let history = [entry("http://localhost:5173/")];
    let marks = [
        entry("https://abc.test/Case"),
        entry("https://abc.test/login?token=secret"),
    ];
    let complete = |s| recent.inline(s, &history, &marks);
    let c = complete("loc").unwrap();
    assert_eq!(
        (c.display.as_str(), c.url.as_str()),
        ("localhost:5173/", "http://localhost:5173/")
    );
    assert_eq!(complete("ABC").unwrap().display, "ABC.test/Case");
    assert_eq!(complete("https://abc").unwrap().url, marks[0].url);
    for value in [
        "",
        " ",
        "loc al",
        "host",
        "abc.test/c",
        "github",
        "localhost:5173/",
        "abc.test/login",
    ] {
        assert!(complete(value).is_none(), "{value}");
    }
}

#[test]
fn radar_filters_and_converts_network_order() {
    let listener =
        |addr: &str, port: u16| radar::local_listener(addr.parse().unwrap(), port.to_be().into());
    assert_eq!(listener("0.0.0.0", 6006), listener("127.0.0.1", 6006));
    assert_eq!(listener("::1", 5555).unwrap().to_string(), "[::1]:5555");
    assert_eq!(listener("127.0.0.1", 5173).unwrap().port(), 5173);
    assert!(listener("192.0.2.1", 3000).is_none());
    assert!(listener("::", 8080).is_none());
    assert!(listener("127.0.0.1", 0).is_none());
}

#[cfg(windows)]
#[test]
fn radar_finds_ephemeral_listener_without_connecting() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let start = std::time::Instant::now();
    let found = radar::listeners();
    eprintln!("GetExtendedTcpTable {:?}", start.elapsed());
    assert!(found.contains(&server.local_addr().unwrap()));
    server.set_nonblocking(true).unwrap();
    assert_eq!(
        server.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
fn zoom_and_split_presets_are_bounded() {
    assert_eq!(zoom_step(100, 1), 110);
    assert_eq!(zoom_step(110, -1), 100);
    assert_eq!(zoom_step(125, 0), 100);
    assert_eq!(zoom_step(500, 1), 500);
    let area = (0, 80, 1400, 1100);
    assert_eq!(Split::Half.bounds(area).1, (700, 80, 700, 1100));
    assert_eq!(Split::Mobile.bounds(area).1, (1010, 80, 390, 844));
    assert_eq!(Split::Tablet.bounds(area).1, (632, 80, 768, 1024));
}
