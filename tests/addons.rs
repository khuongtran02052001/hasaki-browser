use gio::{addons::*, profile::Profile, scene::menu::Menu};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "hasaki-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const MV3: &str = r#"{"name":"Muse","version":"2.4","manifest_version":3,"action":{"default_popup":"popup/index.html"}}"#;
fn archive(path: &Path, name: &str, link: bool) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opt = zip::write::SimpleFileOptions::default();
    z.start_file("manifest.json", opt).unwrap();
    z.write_all(MV3.as_bytes()).unwrap();
    z.start_file("popup/index.html", opt).unwrap();
    z.write_all(b"hello").unwrap();
    if link {
        z.add_symlink(name, "../../outside", opt).unwrap();
    } else {
        z.start_file(name, opt).unwrap();
    }
    z.finish().unwrap();
}
fn assert_clean(dir: &Path) {
    let catalog = Catalog::load(dir).unwrap();
    assert!(catalog.entries.is_empty());
    assert!(!dir.join("extensions").exists());
    assert!(!dir.join("extensions.json").exists());
    let menu = Menu::profile_extensions(&catalog);
    for cmd in ["muse-import", "urban-install"] {
        assert!(menu.items.iter().any(|row| row.command == cmd));
    }
    assert!(!menu.items.iter().any(|row| row.command == "addon"));
}
#[test]
fn clean_profiles_never_adopt_legacy_urban_files_or_unsigned_packages() {
    let root = &Tmp::new().0;
    let default = Profile::open(root, "Default").unwrap();
    assert_clean(&default.dir);
    let legacy = root.join("urban-addon");
    fs::create_dir(&legacy).unwrap();
    fs::write(legacy.join("manifest.json"), MV3).unwrap();
    let crx = root.join("urban.crx");
    archive(&crx, "worker.js", false);
    let work = Profile::create(root, "Work").unwrap();
    assert_clean(&work.dir);
    assert!(import_urban(&work.dir, &fs::read(&crx).unwrap()).is_err());
    assert_clean(&work.dir);
    assert_clean(&default.dir);
    assert!(crx.exists() && legacy.exists());
}
#[test]
#[ignore = "set GIO_TEST_CRX to an official Urban VPN CRX3, not included"]
fn signed_urban_install_is_private_to_the_selected_profile() {
    let crx = fs::read(std::env::var_os("GIO_TEST_CRX").unwrap()).unwrap();
    let root = &Tmp::new().0;
    let work = Profile::create(root, "Work").unwrap();
    let mut addon = import_urban(&work.dir, &crx).unwrap();
    addon.runtime = gio::urban::ID.into();
    assert_eq!(addon.kind, Kind::Urban);
    addon.validate(&work.dir).unwrap();
    let mut catalog = Catalog::load(&work.dir).unwrap();
    catalog.entries.push(addon);
    catalog.save(&work.dir).unwrap();
    let catalog = Catalog::load(&work.dir).unwrap();
    let menu = Menu::profile_extensions(&catalog);
    let urban = &catalog.entries[0];
    let worker = urban.path(&work.dir).join("service-worker/index.js");
    fs::write(worker, "void 0;").unwrap();
    assert!(urban.validate(&work.dir).is_err());
    assert!(!menu.items.iter().any(|row| row.command == "urban-install"));
    assert!(menu.items.iter().any(|row| row.command == "muse-import"));
    assert_clean(root);
    Profile::remove(root, "Work").unwrap();
    assert_clean(&Profile::create(root, "Work").unwrap().dir);
}
#[test]
fn profile_local_muse_zip_toggle_popup_and_uninstall() {
    let root = &Tmp::new().0;
    let a = Profile::create(root, "MuseDev").unwrap();
    let b = Profile::create(root, "Other").unwrap();
    assert_clean(&a.dir);
    let zip = root.join("Muse.zip");
    archive(&zip, "worker.js", false);
    let mut ext = import_muse(&a.dir, &zip).unwrap();
    ext.runtime = "b".repeat(32);
    assert_eq!(ext.kind, Kind::Muse);
    assert!(ext.enabled);
    ext.validate(&a.dir).unwrap();
    assert_eq!(
        ext.popup_url().unwrap(),
        format!("chrome-extension://{}/popup/index.html", ext.runtime)
    );
    let mut list = Catalog::load(&a.dir).unwrap();
    list.entries.push(ext);
    for enabled in [true, false, true] {
        list.entries[0].enabled = enabled;
        list.save(&a.dir).unwrap();
        list = Catalog::load(&a.dir).unwrap();
        assert_eq!(list.enabled().count(), usize::from(enabled));
        assert_eq!(list.entries[0].popup_url().is_some(), enabled);
        let menu = Menu::profile_extensions(&list);
        assert!(!menu.items.iter().any(|i| i.command == "muse-import"));
        let row = menu.items.iter().find(|i| i.command == "addon").unwrap();
        assert_eq!(row.selected, enabled);
        let actions = Menu::addon(&list.entries[0]);
        assert_eq!(
            actions.items.iter().any(|item| item.command == "popup"),
            enabled
        );
        assert!(actions.items.iter().any(|item| item.command == "toggle"));
        assert!(
            actions
                .items
                .iter()
                .any(|item| item.command == "delete" && item.danger)
        );
        assert_clean(&b.dir);
        assert_clean(root);
    }
    list.uninstall(&a.dir, 0).unwrap();
    assert_clean(&a.dir);
    assert_clean(&b.dir);
    assert!(zip.exists());
}
#[test]
fn deleting_and_recreating_a_profile_purges_only_its_copy() {
    let root = &Tmp::new().0;
    let zip = root.join("Muse.zip");
    archive(&zip, "worker.js", false);
    let a = Profile::create(root, "A").unwrap();
    let b = Profile::create(root, "B").unwrap();
    for p in [&a, &b] {
        let mut addon = import_muse(&p.dir, &zip).unwrap();
        addon.runtime = "c".repeat(32);
        let mut catalog = Catalog::load(&p.dir).unwrap();
        catalog.entries.push(addon);
        catalog.save(&p.dir).unwrap();
    }
    fs::create_dir(a.dir.join("webview")).unwrap();
    fs::write(a.dir.join("webview/state"), "private").unwrap();
    Profile::remove(root, "A").unwrap();
    assert!(!a.dir.exists());
    let fresh = Profile::create(root, "A").unwrap();
    assert_clean(&fresh.dir);
    assert!(!fresh.dir.join("webview").exists());
    let other = Catalog::load(&b.dir).unwrap();
    other.enabled().next().unwrap().validate(&b.dir).unwrap();
    assert_clean(root);
}
#[test]
fn existing_catalog_entries_stay_local_and_dictionary_preference_survives() {
    let root = &Tmp::new().0;
    let old = serde_json::json!({"entries": [{
        "id": "d".repeat(32), "runtime": "e".repeat(32), "name": "Muse",
        "version": "1", "popup": null, "enabled": true
    }]});
    fs::write(root.join("extensions.json"), old.to_string()).unwrap();
    let mut catalog = Catalog::load(root).unwrap();
    assert_eq!(catalog.entries[0].kind, Kind::Local);
    catalog.entries.clear();
    catalog.dictionary_off = true;
    catalog.save(root).unwrap();
    assert!(Catalog::load(root).unwrap().dictionary_off);
    catalog.dictionary_off = false;
    catalog.save(root).unwrap();
    assert_clean(root);
}
#[test]
fn zip_rejects_escapes_links_collisions_and_windows_devices() {
    let root = &Tmp::new().0;
    let zip = root.join("bad.zip");
    for name in [
        "../outside",
        "/ab",
        "a/../x",
        "c:/outside",
        "CON.txt",
        "a\\..\\x",
        "a:stream",
        "dir./x",
        "MANIFEST.JSON",
    ] {
        archive(&zip, name, false);
        assert!(import(root, &zip).is_err(), "{name}");
        assert!(import_muse(root, &zip).is_err(), "{name}");
    }
    archive(&zip, "link", true);
    assert!(import(root, &zip).is_err());
    assert!(import_muse(root, &zip).is_err());
    assert_clean(root);
}
#[test]
fn unpacked_muse_requires_scoped_scripts_on_import_and_reload() {
    let root = &Tmp::new().0;
    let src = root.join("source");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("inject.js"), "void 0;").unwrap();
    let manifest = |pattern: &str| {
        serde_json::json!({
            "name": "Muse", "version": "1", "manifest_version": 3,
            "content_scripts": [{
                "matches": ["https://muse.ai/*", pattern],
                "run_at": "document_start", "js": ["inject.js"]
            }]
        })
        .to_string()
    };
    let file = src.join("manifest.json");
    for pattern in [
        "<all_urls>",
        "*://*/*",
        "https://*/*",
        "https://example.org/*",
        "https://notmuse.ai/*",
        "https://muse.ai.example.org/*",
    ] {
        fs::write(&file, manifest(pattern)).unwrap();
        assert!(import_muse(root, &src).is_err(), "{pattern}");
        assert_clean(root);
    }
    fs::write(&file, manifest("https://*.muse.ai/*")).unwrap();
    let addon = import_muse(root, &src).unwrap();
    addon.validate(root).unwrap();
    let copy = addon.path(root).join("manifest.json");
    fs::write(copy, manifest("<all_urls>")).unwrap();
    assert!(addon.validate(root).is_err());
    discard(root, &addon).unwrap();
    assert_clean(root);
}
#[test]
fn unpacked_copies_verified_mv2_and_rejects_bad_manifests() {
    let root = &Tmp::new().0;
    let src = root.join("src");
    fs::create_dir(&src).unwrap();
    let file = src.join("manifest.json");
    let v2 = MV3.replace("action", "browser_action").replace(":3", ":2");
    fs::create_dir(src.join("popup")).unwrap();
    fs::write(src.join("popup/index.html"), "popup").unwrap();
    for bad in [
        "{}".to_string(),
        v2.replace(":2", ":4"),
        v2.replace("2.4", "-1"),
        v2.replace("popup/index.html", "../popup"),
        v2.replace("popup/index.html", "missing.html"),
    ] {
        fs::write(&file, bad).unwrap();
        assert!(import(root, &src).is_err());
        assert!(import_muse(root, &src).is_err());
    }
    fs::write(&file, v2).unwrap();
    let a = import(root, &src).unwrap();
    assert_eq!(a.name, "Muse");
    discard(root, &a).unwrap();
    assert!(file.exists());
    let big = src.join("big");
    fs::File::create(&big).unwrap().set_len(LIMIT + 1).unwrap();
    assert!(import(root, &src).is_err());
    assert!(import_muse(root, &src).is_err());
    fs::remove_file(big).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&file, src.join("link")).unwrap();
        assert!(import(root, &src).is_err());
        assert!(import_muse(root, &src).is_err());
    }
    assert_clean(root);
}

#[test]
fn interrupted_removal_leaves_a_disabled_entry_for_retry() {
    let root = &Tmp::new().0;
    let zip = root.join("Muse.zip");
    archive(&zip, "worker.js", false);
    let mut addon = import_muse(root, &zip).unwrap();
    addon.runtime = "f".repeat(32);
    let mut catalog = Catalog::default();
    catalog.entries.push(addon);
    catalog.save(root).unwrap();
    let folder = root.join("extensions");
    let backup = root.join("held");
    fs::rename(&folder, &backup).unwrap();
    fs::write(&folder, "blocked").unwrap();
    assert!(catalog.uninstall(root, 0).is_err());
    let mut retry = Catalog::load(root).unwrap();
    assert!(!retry.entries[0].enabled);
    fs::remove_file(&folder).unwrap();
    fs::rename(backup, folder).unwrap();
    retry.uninstall(root, 0).unwrap();
    assert_clean(root);
}

#[cfg(unix)]
#[test]
fn profile_and_web_data_links_cannot_alias_another_profile() {
    use std::os::unix::fs::symlink;
    let root = &Tmp::new().0;
    let a = Profile::create(root, "A").unwrap();
    let b = Profile::open(root, "B").unwrap();
    symlink(&a.dir, &b.dir).unwrap();
    assert!(b.prepare_data(root).is_err());
    fs::remove_file(&b.dir).unwrap();
    b.prepare_data(root).unwrap();
    symlink(&a.dir, b.dir.join("webview")).unwrap();
    assert!(b.prepare_data(root).is_err());
    symlink(&a.dir, b.dir.join("extensions")).unwrap();
    let zip = root.join("Muse.zip");
    archive(&zip, "worker.js", false);
    assert!(import_muse(&b.dir, &zip).is_err());
    assert_clean(&a.dir);
}
