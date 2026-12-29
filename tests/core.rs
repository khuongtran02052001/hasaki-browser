use gio::*;
#[test]
fn urls() {
    assert_eq!(to_url("example.com").unwrap(), "https://example.com/");
    assert_eq!(to_url("localhost:3000").unwrap(), "http://localhost:3000/");
    assert_eq!(
        to_url("gió & rust").unwrap(),
        "https://www.google.com/search?q=gi%C3%B3+%26+rust"
    );
    assert_eq!(
        to_url("https://test.net/a b").unwrap(),
        "https://test.net/a%20b"
    );
    for bad in [
        "file:///C:/test",
        "javascript:alert(1)",
        "javascript:alert(document.cookie)",
        "data:text/html,abc",
        "https://name:secret@host.com/",
        "chrome://settings",
        "https://bad\\evil.com",
        "about:blank",
    ] {
        assert!(!permitted(bad));
        assert!(to_url(bad).is_none(), "{bad}");
    }
}
fn pages() -> Vec<Page> {
    (1..=20)
        .map(|i| Page {
            id: i,
            inactive_secs: 30 - i,
            live: true,
            protected: false,
        })
        .collect()
}
#[test]
fn budget() {
    let mut p = pages();
    p[0].protected = true;
    assert_eq!(candidates(&p, 20, 3, false), (2..=18).collect::<Vec<u64>>());
    assert_eq!(candidates(&p, 20, 1, false).len(), 18);
    assert_eq!(candidates(&p, 20, 6, false).len(), 14);
}
#[test]
fn idle_grace_and_laziness() {
    let mut p = pages();
    for t in p.iter_mut().skip(3) {
        t.live = false;
    }
    assert!(candidates(&p, 3, 3, false).is_empty());
    p[0].inactive_secs = 180;
    p[1].inactive_secs = 2;
    assert_eq!(candidates(&p, 3, 3, false), vec![1]);
    assert_eq!(candidates(&p, 3, 1, false), vec![1]);
    assert_eq!(candidates(&p, 3, 0, true), vec![1, 2]);
    assert!(candidates(&p, 3, 0, false).is_empty());
}
#[test]
fn protected() {
    let mut p = pages();
    for t in &mut p {
        t.protected = true;
    }
    assert!(candidates(&p, 20, 1, true).is_empty());
}
#[test]
fn credentials() {
    let sample = "\u{feff}name,url,username,password,note\r\nX,https://ExAmple.com:443/login,\"a,b\",\"mật \"\"khẩu\"\"\n123\",ignored\r\nX,http://example.com,foo,bar,\r\n";
    let (a, skipped) = read_csv(sample.as_bytes()).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(skipped, 1);
    assert_eq!(a[0].site, "https://example.com");
    assert_eq!(a[0].user.as_str(), "a,b");
    assert_eq!(a[0].secret.as_str(), "mật \"khẩu\"\n123");
}
#[test]
fn exact_origins() {
    for other in [
        "http://example.com/",
        "https://example.com.attacker.test",
        "https://sub.example.com/",
        "https://example.com:444/",
        "https://example.com@attacker.test",
    ] {
        assert_ne!(origin("https://example.com/"), origin(other));
    }
}
#[test]
fn bad_csv() {
    for data in [
        "foo,bar\n",
        "url,username,password\nhttps://a.test,user\n",
        "url,username,password\nhttp://test.org,a,b\n",
    ] {
        assert!(read_csv(data.as_bytes()).is_err())
    }
}
#[test]
fn history_roundtrip() {
    let p = std::env::temp_dir().join(format!("gio-test-{}.tsv", std::process::id()));
    save(
        &p,
        &[Entry {
            ts: 5,
            url: "https://a.b/".into(),
            title: "x\ty".into(),
        }],
    );
    let back = load(&p);
    assert_eq!(
        (back[0].ts, back[0].url.as_str(), back[0].title.as_str()),
        (5, "https://a.b/", "x y")
    );
    std::fs::remove_file(p).unwrap();
}

#[test]
fn exclude_vault_urls() {
    for u in [
        "https://passwords.google.com/a",
        "https://accounts.google.com/",
        "https://vault.bitwarden.com/",
        "https://vault.bitwarden.eu/",
    ] {
        assert!(private_page(u));
        assert!(history_url(u).is_none());
    }
}
#[test]
fn tab_stress_and_pins() {
    let mut p = (0..1000u64)
        .map(|id| Page {
            id,
            live: true,
            inactive_secs: 30,
            protected: id == 138,
        })
        .collect::<Vec<_>>();
    let v = candidates(&p, 777, 3, false);
    assert_eq!(v.len(), 997);
    assert!(!v.contains(&138) && !v.contains(&777));
    for i in v {
        p[i as usize].live = false;
    }
    assert!(candidates(&p, 777, 3, false).is_empty());
}

#[test]
fn adaptive_budget() {
    assert_eq!(auto_limit(90, 5000, 3), 1);
    assert_eq!(auto_limit(70, 899, 2), 1);
    assert_eq!(auto_limit(85, 4000, 1), 1);
    assert_eq!(auto_limit(74, 2700, 2), 2);
    assert_eq!(auto_limit(69, 2700, 1), 3);
    assert_eq!(auto_limit(10, 1400, 3), 2);
    let mut p = pages();
    p.truncate(2);
    p[0].inactive_secs = 90;
    assert_eq!(candidates(&p, 2, 2, false), vec![1]);
}
#[test]
fn history_omits_sensitive_fields() {
    assert_eq!(
        history_url("https://site.test/post?user=secret#private").unwrap(),
        "https://site.test/post"
    );
    for s in [
        "https://a.test/login",
        "https://a.test/ai/token/123",
        "https://a.test/checkOut",
        "https://a.test/%72eset",
        "http://a.test/",
        "https://a.test/oauth2",
        "file:///a",
    ] {
        assert!(history_url(s).is_none())
    }
}
#[test]
fn restrict_plaintext() {
    for s in [
        "https://a.test/",
        "http://127.0.0.1:9000",
        "http://[::1]",
        "http://localhost:30",
    ] {
        assert!(http_origin(s).is_none())
    }
    assert_eq!(
        http_origin("http://localhost.evil.test:81/a").unwrap(),
        "http://localhost.evil.test:81"
    );
    assert_eq!(http_origin("http://a.test:80/a").unwrap(), "http://a.test");
}
#[test]
fn queue_keeps_first_copy() {
    let existing = ["https://one.test/"];
    assert!(queue_url("one.test", existing.iter()).is_none());
    assert!(queue_url("https://accounts.google.com/", existing.iter()).is_none());
    assert_eq!(
        queue_url("two.test", existing.iter()).unwrap(),
        "https://two.test/"
    );
}
#[test]
fn no_old_website_translation() {
    let code = include_str!("../extension/translate/translate.js");
    assert!(!code.contains("window.open("));
    assert!(!code.contains("innerHTML"));
    assert!(!include_str!("../src/ui.rs").contains("\"translate\""));
    assert!(!include_str!("../src/desktop.rs").contains("translate.google.com"));
    assert!(!include_str!("../extension/translate/worker.js").contains("translate.google.com"));
}

#[test]
fn last_tab_or_window_prompts_before_removal() {
    for window in [false, true] {
        assert!(gio::close_prompt(1, window).unwrap().contains("cuối cùng"));
    }
    assert!(gio::close_prompt(3, false).is_none());
    assert!(gio::close_prompt(3, true).unwrap().contains("3 tab"));
}
#[test]
fn provider_panel_routes_are_strict_and_never_regular_pages() {
    use gio::urban::*;
    assert_eq!(panel_url(ID).as_deref(), Some(PANEL));
    assert!(panel_url("abcdefghijklmnopqrstuvwxyzabcdef").is_none());
    assert!(panel_url("../popup").is_none());
    assert!(panel_url("").is_none());
    let alt = panel_url(&"p".repeat(32)).unwrap();
    for suffix in ["", "?v=1#abc", "#welcome"] {
        assert!(panel_navigation(&alt, &format!("{alt}{suffix}")));
    }
    for url in [
        PANEL,
        "file:///tmp",
        "https://example.test/",
        "about:blank",
        &format!("{alt}.bak"),
    ] {
        assert!(!panel_navigation(&alt, url));
    }
    assert!(!gio::permitted(&alt));
    assert!(!panel_navigation("", ""));
}

#[test]
fn share_new_dictionary_but_do_not_duplicate_03_registration() {
    let root = std::env::temp_dir().join(format!("gio-lex-check-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let legacy = root.join("urban-profile");
    assert_eq!(gio::dictionary_root(&root, &root), root);
    assert_eq!(gio::dictionary_root(&root, &legacy), root);
    std::fs::create_dir_all(legacy.join("GioTranslate3")).unwrap();
    assert_eq!(gio::dictionary_root(&root, &legacy), legacy);
    assert_eq!(gio::dictionary_root(&root, &root), root);
    std::fs::remove_dir_all(root).unwrap();
}
