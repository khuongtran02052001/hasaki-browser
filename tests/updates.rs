use gio::update::{self, Badge, Platform, Release, Updates, VERSION};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn latest(get: impl FnMut(&str) -> update::Result<Vec<u8>>) -> update::Result<Option<Release>> {
    update::latest_for(Platform::Windows, get)
}
fn preview(v: &str) -> Value {
    let tag = format!("browser-v{v}");
    let name = format!("Gio-{v}-Windows-x64.zip");
    json!({
        "tag_name":tag,"draft":false, "prerelease":true,
        "assets":[{"name":name,"size":3,"state":"uploaded",
        "browser_download_url":format!("https://github.com/khuongtran02052001/hasaki-browser/releases/download/{tag}/{name}"),
        "digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}]
    })
}

fn select(rows: Vec<Value>) -> update::Result<Option<Release>> {
    latest(|_| Ok(serde_json::to_vec(&rows).unwrap()))
}

#[test]
fn selects_browser_preview_numerically_regardless_of_order() {
    let mut draft = preview("80.0.0");
    draft["draft"] = json!(true);
    let response = vec![
        preview("20.10.0"),
        preview("20.9.99"),
        draft,
        preview("99.1.2-beta"),
        json!({"tag_name":"muse-v100.0.0","draft":false}),
        json!({"tag_name":"neondeck-v101.0.0","draft":false}),
        json!({"tag_name":"v100.0.0","draft":false}),
    ];
    let release = select(response).unwrap().unwrap();
    assert_eq!(release.version, "20.10.0");
    assert_eq!(
        release.path(),
        "/khuongtran02052001/hasaki-browser/releases/download/browser-v20.10.0/Gio-20.10.0-Windows-x64.zip"
    );
    release.verify(b"abc").unwrap();
    assert!(release.verify(b"abd").is_err());
    assert!(release.verify(b"ab").is_err());
}

#[test]
fn ignores_downgrades_same_version_and_malformed_tags() {
    for v in [
        VERSION,
        "0.5.1",
        "0.0.0",
        "100",
        "99.0",
        "01.9.0",
        "+99.0.0",
        "99.9.9.0",
        "99999999999999.0.0",
        "99.0.0/../test",
        "99..0",
    ] {
        assert_eq!(select(vec![preview(v)]).unwrap(), None, "{v}");
    }
}

#[test]
fn requires_complete_metadata_and_pinned_asset() {
    for (key, value) in [
        ("name", json!("Gio-99.0.0-Full-Source.zip")),
        ("state", json!("starter")),
        ("size", json!(0)),
        ("size", json!(update::MAX_DOWNLOAD + 1)),
        ("digest", Value::Null),
        ("digest", json!("sha256:ab")),
        ("digest", json!(format!("sha256:{}", "x".repeat(64)))),
        (
            "browser_download_url",
            json!("https://github.com.evil.test/any.zip"),
        ),
    ] {
        let mut item = preview("99.0.0");
        item["assets"][0][key] = value;
        assert!(select(vec![preview("90.0.0"), item]).is_err(), "{key}");
    }
    let mut duplicate = preview("99.0.0");
    let asset = duplicate["assets"][0].clone();
    duplicate["assets"].as_array_mut().unwrap().push(asset);
    assert!(select(vec![duplicate]).is_err());
    assert!(latest(|_| Ok(b"not a list".to_vec())).is_err());
    assert!(latest(|_| Ok(br#"{"message":"Not Found"}"#.to_vec())).is_err());
    assert_eq!(latest(|_| Err("404")), Err("404"));
}

#[test]
fn paginates_beyond_unrelated_projects_and_honors_stable_builds() {
    let mut calls = 0;
    let result = latest(|path| {
        calls += 1;
        assert_eq!(
            path,
            if calls == 1 {
                "/repos/khuongtran02052001/hasaki-browser/releases?per_page=30"
            } else {
                "/repos/khuongtran02052001/hasaki-browser/releases?per_page=30&page=2"
            }
        );
        let mut stable = preview("31.0.0");
        stable["prerelease"] = json!(false);
        let rows = if calls == 1 {
            vec![json!({"tag_name":"muse-v1.0.0"}); 30]
        } else {
            vec![stable]
        };
        Ok(serde_json::to_vec(&rows).unwrap())
    })
    .unwrap()
    .unwrap();
    assert_eq!(calls, 2);
    assert_eq!(result.version, "31.0.0");
}

#[test]
fn check_and_click_state_machine_avoids_concurrent_jobs() {
    let now = Instant::now();
    let mut state = Updates::new(true, now);
    assert!(!state.check(false, now));
    assert!(state.check(false, now + Duration::from_secs(5)));
    assert!(!state.check(true, now)); // join one automatic check
    assert!(state.checked(&select(vec![preview("15.2.0")]), now));
    assert_eq!(state.due, Some(now + Duration::from_secs(21600)));
    assert_eq!(state.badge(), Badge::Available);
    assert!(state.download().is_some());
    assert!(state.download().is_none());
    assert!(!state.check(true, now));
    state.progress(55);
    assert_eq!(state.badge(), Badge::Downloading(55));
    state.finished(now);
    assert_eq!(state.badge(), Badge::Available);
    assert!(state.check(false, now + Duration::from_secs(21601)));
    assert!(!state.checked(&Err("offline"), now));
    assert_eq!(state.badge(), Badge::Available);
    assert_eq!(state.due, Some(now + Duration::from_secs(3600)));
    assert!(state.check(true, now));
    assert!(state.checked(&Ok(None), now));
    assert_eq!(state.badge(), Badge::Hidden);
}

#[test]
fn isolated_sessions_do_not_contact_github() {
    let now = Instant::now();
    let mut state = Updates::new(false, now);
    assert!(state.due.is_none());
    assert!(!state.check(true, now));
    assert!(!state.check(false, now + Duration::from_secs(999999)));
    assert!(state.download().is_none());
}

#[test]
fn assets_use_a_numeric_id_and_an_https_cdn_only() {
    let mut item = preview("88.0.0");
    item["assets"][0]["id"] = json!(215);
    let r = select(vec![item]).unwrap().unwrap();
    assert_eq!(
        r.asset_api_path().unwrap(),
        "/repos/khuongtran02052001/hasaki-browser/releases/assets/215"
    );
    let signed = "https://release-assets.githubusercontent.com/a?x=5%2F9&k=test";
    let (host, path) = update::asset_redirect(signed).unwrap();
    assert_eq!(host, "release-assets.githubusercontent.com");
    assert_eq!(path, "/a?x=5%2F9&k=test");
    for url in [
        "http://release-assets.githubusercontent.com/a",
        "https://release-assets.githubusercontent.com.example.org/a",
        "https://demo:pass@objects.githubusercontent.com/file",
        "https://objects.githubusercontent.com:4443/a",
        "https://api.github.com/user",
        "file:///tmp/test",
    ] {
        assert!(update::asset_redirect(url).is_err());
    }
}

#[test]
fn exact_multi_platform_notes_and_legacy_fallback() {
    let mut row = preview("99.0.0");
    let mut notes = String::new();
    for p in [Platform::Windows, Platform::Arm, Platform::Intel] {
        let name = p.name("99.0.0");
        let mut asset = row["assets"][0].clone();
        asset["name"] = json!(name);
        asset["browser_download_url"] = json!(format!(
            "https://github.com/{}/releases/download/browser-v99.0.0/{name}",
            update::REPO
        ));
        notes += &format!(
            "SHA-256 ({name}): {}\n",
            &asset["digest"].as_str().unwrap()[7..]
        );
        row["assets"].as_array_mut().unwrap().push(asset);
    }
    let pick = |p, body: &str| {
        let mut data = row.clone();
        data["body"] = json!(body);
        update::latest_for(p, |_| Ok(json!([data]).to_string().into_bytes()))
    };
    for p in [Platform::Windows, Platform::Arm, Platform::Intel] {
        let r = pick(p, &notes).unwrap().unwrap();
        assert!(r.path().ends_with(&p.name("99.0.0")));
        r.verify(b"abc").unwrap();
        assert!(pick(p, &notes.replace("ba78", "ffff")).is_err());
        assert!(pick(p, &notes.repeat(2)).is_err());
    }
    assert!(pick(Platform::Intel, "").is_err());
}

#[test]
fn standalone_channel_rejects_foreign_sources_and_unprefixed_tags() {
    assert_eq!(update::REPO, "khuongtran02052001/hasaki-browser");
    let mut row = preview("44.0.0");
    let foreign = row["assets"][0]["browser_download_url"]
        .as_str()
        .unwrap()
        .replace("hasaki-browser", "other-repo");
    row["assets"][0]["browser_download_url"] = json!(foreign);
    assert!(select(vec![row]).is_err());
    let mut row = preview("44.0.0");
    row["tag_name"] = json!("v44.0.0");
    assert!(select(vec![row]).unwrap().is_none());
}
