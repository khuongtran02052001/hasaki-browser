use gio::{Entry, suggest::*};
use std::{fs, path::Path};
fn entry(ts: u64, url: &str, title: &str) -> Entry {
    Entry {
        ts,
        url: url.into(),
        title: title.into(),
    }
}
#[test]
fn prefix_search_recency_bookmarks_and_local_fallback() {
    let hist = [
        entry(1, "https://old.test/g", "GitHub"),
        entry(2, "https://recent.test/g", "GitHub"),
    ];
    let marks = [entry(0, "https://some.test/", "GitHub docs")];
    let results = suggest("g", &hist, &marks);
    for site in ["github.com", "gmail.com", "google.com"] {
        assert!(results.iter().take(4).any(|r| r.label == site));
    }
    assert!(results.iter().any(|r| r.search));
    assert_eq!(suggest("google", &[], &[])[0].url, "https://google.com/");
    assert_eq!(suggest("GIT", &hist, &marks)[0].url, "https://github.com/");
    let local = suggest("github", &hist, &marks);
    assert_eq!(
        local
            .iter()
            .position(|r| r.label == "recent.test/g")
            .unwrap()
            + 1,
        local.iter().position(|r| r.label == "old.test/g").unwrap()
    );
    assert!(local.iter().any(|r| r.title == "GitHub docs"));
    let empty = suggest("", &hist, &marks);
    assert_eq!(empty.len(), 10);
    assert_eq!(empty[0].label, "recent.test/g");
    assert_eq!(
        suggest("localhost:9000", &[], &[])[0].url,
        "http://localhost:9000/"
    );
    assert!(suggest("a & b", &[], &[])[0].url.ends_with("q=a+%26+b"));
}
#[test]
fn session_history_cannot_restore_filtered_urls_in_the_omnibox() {
    let history = [
        entry(1, "https://fox.test/log?key=secret", "secret"),
        entry(2, "https://fox.test/oauth", "secret"),
        entry(3, "https://fox.test/page#hidden", "secret"),
    ];
    let marks = [entry(4, "https://fox.test/?mark=1", "My bookmark")];
    let rows = suggest("fox", &history, &marks);
    assert_eq!(rows[0].url, marks[0].url);
    assert!(!rows.iter().any(|r| r.title == "secret"));
}

#[test]
fn ten_max_dedup_and_keyboard_scrolling() {
    let entries: Vec<_> = (0..25)
        .map(|i| entry(i, &format!("https://git{i}.org/"), "Dev"))
        .collect();
    let rows = suggest("git", &entries, &entries);
    assert_eq!(rows.len(), 10);
    assert!(rows.iter().any(|s| s.search));
    assert_eq!(rows[0].label, "git24.org");
    assert_eq!(rows[1].label, "git23.org");
    let mut list = List {
        rows,
        visible: 3,
        ..List::default()
    };
    list.step(true);
    assert_eq!(
        (list.selected, list.first, list.at(4)),
        (Some(9), 7, Some(7))
    );
    assert_eq!(list.at(3), None);
    list.step(false);
    assert_eq!((list.selected, list.first), (Some(0), 0));
}

fn store(dir: &Path) -> RecentFile {
    // Exercise the same serialized data on both platforms. privacy.rs also
    // tests the actual DPAPI round trip in the Windows application.
    #[cfg(windows)]
    {
        RecentFile::new(dir, |bytes, _| Ok(bytes.to_vec().into()))
    }
    #[cfg(not(windows))]
    {
        RecentFile::new(dir)
    }
}

#[test]
fn recent_profile_prefix_restart_isolation_clear_and_deletion() {
    use gio::profile::Profile;
    let root = std::env::temp_dir().join(format!("hasaki-recent-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let a = Profile::create(&root, "Work").unwrap();
    let b = Profile::create(&root, "Home").unwrap();
    let facebook = "https://facebook.com/";
    store(&a.dir)
        .navigation(Some(facebook), facebook, "Work Facebook")
        .unwrap();
    store(&b.dir)
        .navigation(None, "https://fast.test/", "Personal")
        .unwrap();
    let loaded = store(&a.dir).load().unwrap();
    for prefix in ["f", "FA", "www.fa"] {
        let rows = loaded.suggest(prefix, &[], &[]);
        assert_eq!(rows[0].url, facebook);
        assert_eq!(rows[0].title, "Work Facebook");
        assert_eq!(rows.iter().filter(|r| r.url == facebook).count(), 1);
        assert!(!rows.iter().any(|r| r.label == "fast.test"));
    }
    let rows = store(&b.dir).load().unwrap().suggest("f", &[], &[]);
    assert_eq!(rows[0].label, "fast.test");
    assert_eq!(rows[1].label, "facebook.com");
    assert!(!rows.iter().any(|r| r.title == "Work Facebook"));
    assert_eq!(
        store(&a.dir).load().unwrap().suggest("f", &[], &[]),
        loaded.suggest("f", &[], &[])
    );
    let other_window = store(&a.dir);
    assert_eq!(
        other_window.home_links(),
        [("Work Facebook".into(), facebook.into())]
    );
    assert_eq!(store(&b.dir).home_links()[0].1, "https://fast.test/");
    assert_eq!(other_window.cleared_at(), None);
    store(&a.dir).clear().unwrap();
    assert!(other_window.home_links().is_empty());
    assert!(other_window.cleared_at().is_some());
    assert_eq!(store(&b.dir).cleared_at(), None);
    store(&a.dir).update_title(facebook, "Late title").unwrap();
    assert!(store(&a.dir).load().unwrap().is_empty());
    assert_eq!(store(&b.dir).load().unwrap().suggest("f", &[], &[]), rows);
    Profile::remove(&root, "Home").unwrap();
    assert!(!b.dir.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn home_shows_four_latest_distinct_urls_without_truncating_omnibox_history() {
    let root = std::env::temp_dir().join(format!("hasaki-home-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = store(&root);
    for page in [1, 1, 1, 2, 3, 4, 5] {
        file.navigation(
            None,
            &format!("https://site.test/{page}"),
            &format!("Page {page}"),
        )
        .unwrap();
    }
    let targets = || {
        store(&root)
            .home_links()
            .into_iter()
            .map(|(_, url)| url)
            .collect::<Vec<_>>()
    };
    let expected = |pages: [u8; 4]| pages.map(|page| format!("https://site.test/{page}"));
    assert_eq!(targets(), expected([5, 4, 3, 2]));
    file.navigation(None, "https://site.test/3?hidden#details", "hidden")
        .unwrap();
    assert_eq!(targets(), expected([3, 5, 4, 2]));
    assert_eq!(file.home_links()[0].0, "Page 3");
    file.navigation(None, "https://www.other.test/page?secret", "secret")
        .unwrap();
    file.navigation(None, "https://site.test/login", "private")
        .unwrap();
    assert_eq!(
        file.home_links()[0],
        (
            "other.test/page".into(),
            "https://www.other.test/page".into()
        )
    );
    assert!(
        file.load()
            .unwrap()
            .suggest("site", &[], &[])
            .iter()
            .any(|s| s.url == "https://site.test/1")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn redirects_are_counted_once_and_titles_cannot_restore_url_secrets() {
    let root = std::env::temp_dir().join(format!("hasaki-redirect-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = store(&root);
    for url in [
        "https://accounts.google.com/",
        "https://accounts.google.com./",
        "https://work.test/login",
        "http://plain.test/",
    ] {
        file.navigation(Some(url), url, "secret").unwrap();
    }
    assert!(!file.exists());
    let submitted = "https://first.test/path?secret=yes";
    let target = "https://final.test/page";
    file.navigation(Some(submitted), target, "").unwrap();
    file.update_title(target, "Final").unwrap();
    file.navigation(Some(submitted), "https://first.test/path#secret", submitted)
        .unwrap();
    file.update_title(submitted, "secret").unwrap();
    let rows = file.load().unwrap().suggest("f", &[], &[]);
    assert_eq!(rows[0].label, "first.test/path");
    assert_eq!(rows[1].title, "Final");
    let path = root.join(if cfg!(windows) {
        "recent.dpapi"
    } else {
        "recent.json"
    });
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("secret"));
    let visits: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(visits[0]["hit_count"], 2);
    assert_eq!(visits[1]["hit_count"], 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    fs::remove_dir_all(root).unwrap();
}
