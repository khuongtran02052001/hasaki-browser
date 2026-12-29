use gio::profile::{Dns, IP_CHECK, Network, Profile};
use std::{fs, path::Path};
#[test]
fn separate_sessions_keep_default_path_and_never_traverse() {
    let root = Path::new("root");
    assert_eq!(Profile::open(root, "DEFAULT").unwrap().dir, root);
    let dirs =
        ["Admin", "User", "Staging", "QA-2"].map(|name| Profile::open(root, name).unwrap().dir);
    assert!(dirs[0] != dirs[1] && dirs[1] != dirs[2]);
    assert_eq!(dirs[0], Profile::open(root, "ADMIN").unwrap().dir);
    for name in [
        "",
        "Urban",
        "../admin",
        "C:\\user",
        "x/y",
        "X.",
        "--flag",
        "a b",
        "foo:bar",
        "u\u{0}ser",
    ] {
        assert!(Profile::open(root, name).is_err());
    }
}
#[test]
fn proxy_doh_roundtrip_and_no_switch_injection() {
    let mut net = Network::default();
    assert_eq!(net.flags(), "");
    for addr in [
        "ftp://a:1",
        "https://example.org",
        "http://x:0",
        "http://me:password@x:80",
        "http://x:99 --no-sandbox",
        "http://x:90/x",
        "socks5://host:65?x",
        "http://host:81;direct://",
        "http://x:1\n--foo",
        "http://x:99999",
    ] {
        assert!(net.set_proxy(addr).is_err(), "{addr}");
    }
    let root = std::env::temp_dir().join(format!("gio-profile-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    for addr in [
        "http://localhost:80",
        "socks5://127.0.0.1:1080",
        "http://[::1]:8080",
    ] {
        net.set_proxy(addr).unwrap();
        for dns in Dns::OPTIONS {
            net.dns = dns;
            net.save(&root).unwrap();
            assert_eq!(net, Network::load(&root).unwrap());
            assert!(net.flags().contains(&format!("--proxy-server={addr}")));
            assert_eq!(net.flags().contains("DnsOverHttps"), dns != Dns::System);
            assert!(!net.flags().contains("--disable-"));
        }
    }
    fs::write(root.join("network.json"), "corrupt").unwrap();
    assert!(Network::load(&root).is_err());
    fs::remove_dir_all(root).unwrap();
    assert!(IP_CHECK.starts_with("https://"));
}
#[test]
fn only_default_and_explicit_profiles_are_listed_and_deletion_is_guarded() {
    assert_eq!(gio::profile::NAMES, ["Default"]);
    let root = std::env::temp_dir().join(format!("gio-list-{}", std::process::id()));
    fs::create_dir_all(root.join("profiles/p-urban")).unwrap();
    fs::create_dir_all(root.join("profiles/p-default")).unwrap();
    assert_eq!(Profile::choices(&root), ["Default"]);
    assert_eq!(Profile::open(&root, "default").unwrap().label(), "Mặc định");
    let qa = Profile::open(&root, "QA").unwrap();
    fs::create_dir(&qa.dir).unwrap();
    fs::write(qa.dir.join("name"), "QA").unwrap();
    assert_eq!(Profile::choices(&root), ["Default", "QA"]);
    let active = qa.enter(&root).unwrap();
    for name in ["QA", "Default", "Urban", "../foo"] {
        assert!(Profile::remove(&root, name).is_err());
    }
    drop(active);
    Profile::remove(&root, "qa").unwrap();
    assert!(!qa.dir.exists() && root.exists());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn renaming_changes_only_the_label_even_for_the_open_default_profile() {
    let root = std::env::temp_dir().join(format!("hasaki-rename-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mut default = Profile::open(&root, "DEFAULT").unwrap();
    let mut work = Profile::create(&root, "Work").unwrap();
    let work_dir = work.dir.clone();
    let lease = default.enter(&root).unwrap();
    fs::create_dir(root.join("webview")).unwrap();
    let files = [
        "bookmarks.tsv",
        "history.dpapi",
        "local.dpapi",
        "webview/site",
    ];
    for file in files {
        fs::write(root.join(file), file).unwrap();
    }
    default.rename(&root, "Cá nhân").unwrap();
    assert_eq!(default.name, "Default");
    assert_eq!(default.label(), "Cá nhân");
    assert_eq!(default.dir, root);
    assert_eq!(fs::read_to_string(root.join("name")).unwrap(), "Cá nhân");
    assert!(!root.join("profiles/p-default").exists());
    assert_eq!(Profile::open(&root, "default").unwrap(), default);
    assert_eq!(Profile::urban(&root).label(), "Urban");
    assert!(Profile::remove(&root, "default").is_err());
    for file in files {
        assert_eq!(fs::read_to_string(root.join(file)).unwrap(), file);
    }
    for invalid in [
        "",
        " ",
        "../bad",
        "bad\nname",
        "x\u{202e}y",
        "x\u{200b}y",
        "URBAN",
        "CÁ NHÂN",
        "default",
    ] {
        assert!(work.rename(&root, invalid).is_err(), "{invalid:?}");
    }
    assert!(work.rename(&root, &"Đ".repeat(33)).is_err());
    assert_eq!(work.label(), "Work");
    work.rename(&root, &"Đ".repeat(32)).unwrap();
    assert_eq!(work.dir, work_dir);
    assert_eq!(
        Profile::open(&root, "WORK").unwrap().label(),
        "Đ".repeat(32)
    );
    work.rename(&root, "Dev").unwrap();
    assert!(Profile::create(&root, "dEV").is_err());
    assert!(default.rename(&root, "dev").is_err());
    assert!(default.rename(&root, "work").is_err());
    assert_eq!(
        Profile::list(&root)
            .iter()
            .map(Profile::label)
            .collect::<Vec<_>>(),
        ["Cá nhân", "Dev"]
    );
    fs::write(root.join("name"), "Bad\tLabel").unwrap();
    assert_eq!(Profile::open(&root, "Default").unwrap().label(), "Mặc định");
    drop(lease);
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn quick_proxy_accepts_authority_or_full_uri_and_keeps_dns() {
    let cfg = Network::quick("http", "localhost:8080", Dns::AdGuard).unwrap();
    assert_eq!(cfg.proxy(), "http://localhost:8080");
    assert_eq!(cfg.dns, Dns::AdGuard);
    let mut direct = Network::default();
    direct.remember_disabled(&cfg);
    assert!(direct.flags().is_empty());
    assert_eq!(direct.last_proxy(), cfg.proxy());
    assert_eq!(direct.proxy(), "");
    assert_eq!(
        Network::quick("http", "socks5://127.0.0.1:1080", Dns::System)
            .unwrap()
            .proxy(),
        "socks5://127.0.0.1:1080"
    );
    assert!(Network::quick("socks5", "a:99 --bad", Dns::System).is_err());
    assert_eq!(
        Network::quick("", "host:8888", Dns::System)
            .unwrap()
            .flags(),
        ""
    );
}
