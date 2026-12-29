use super::*;
use crate::update::{self, VERSION};
use std::io::Cursor;
use zip::{ZipWriter, write::SimpleFileOptions};

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        let mut id = [0; 16];
        SystemRandom::new().fill(&mut id).unwrap();
        let dir = env::temp_dir().join(format!("Gió test {:x}", u128::from_le_bytes(id)));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(APP), APP).unwrap();
        fs::write(dir.join("bookmarks.tsv"), "private").unwrap();
        Self(dir)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn pe(v: &str) -> Vec<u8> {
    // Minimal headers for offline validation. Tests never execute archive content.
    let mut data = vec![0; 192];
    data[..2].copy_from_slice(b"MZ");
    data[60] = 64;
    data[64..70].copy_from_slice(b"PE\0\0\x64\x86");
    data[88..90].copy_from_slice(&[0x0b, 0x02]);
    data[156] = 2;
    data.extend_from_slice(
        include_str!("../../../assets/gio.manifest")
            .replace("@GIO_VERSION@", v)
            .as_bytes(),
    );
    data
}
const V: &str = "99.12.1";
fn package(files: &[(&str, Vec<u8>)]) -> (Release, Vec<u8>) {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    (
        Release {
            version: V.into(),
            size: bytes.len(),
            sha256: sha(&bytes),
            asset_id: None,
            filename: String::new(),
        },
        bytes,
    )
}
fn fixture() -> (Release, Vec<u8>) {
    package(&[(APP, pe(V))])
}

#[test]
fn standalone_upgrade_preserves_profile_and_cleans_staging() {
    let root = &Folder::new().0;
    let (release, zip) = fixture();
    let stage = Prepared::in_folder(root, release, &zip).unwrap();
    assert!(valid_stage(
        stage.path.file_name().unwrap().to_str().unwrap()
    ));
    assert!(!stage.path.join(LEGACY_DLL).exists());
    let mut ran = false;
    apply_files(root, &stage.path, &stage.release, || {
        ran = true;
        assert_eq!(
            fs::read(stage.path.join("gio.exe.old")).unwrap(),
            APP.as_bytes()
        );
        assert_eq!(fs::read(root.join(APP)).unwrap(), pe(V));
        Ok(())
    })
    .unwrap();
    assert!(ran);
    assert_eq!(fs::read(root.join("bookmarks.tsv")).unwrap(), b"private");
    drop(stage);
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
}

#[test]
fn removes_only_the_legacy_loader_after_a_successful_restart() {
    let root = &Folder::new().0;
    let (release, zip) = fixture();
    fs::write(root.join(LEGACY_DLL), b"loader").unwrap();
    fs::write(root.join("Do-RAM-20-tab.exe"), b"meter").unwrap();
    let stage = Prepared::in_folder(root, release, &zip).unwrap();
    assert!(!stage.path.join(LEGACY_DLL).exists());
    apply_files(root, &stage.path, &stage.release, || {
        assert!(root.join(LEGACY_DLL).is_file());
        Ok(())
    })
    .unwrap();
    assert!(!root.join(LEGACY_DLL).exists());
    assert_eq!(fs::read(root.join("Do-RAM-20-tab.exe")).unwrap(), b"meter");
}

#[test]
fn closing_confirmation_does_not_replace_anything() {
    let root = &Folder::new().0;
    let (release, zip) = fixture();
    drop(Prepared::in_folder(root, release, &zip).unwrap());
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    assert_eq!(fs::read(root.join(APP)).unwrap(), APP.as_bytes());
}

#[test]
fn failed_restart_restores_exe_and_keeps_legacy_loader() {
    let root = &Folder::new().0;
    let (release, zip) = fixture();
    fs::write(root.join(LEGACY_DLL), b"loader").unwrap();
    let stage = Prepared::in_folder(root, release, &zip).unwrap();
    assert_eq!(
        apply_files(root, &stage.path, &stage.release, || {
            assert_eq!(fs::read(root.join(APP)).unwrap(), pe(V));
            Err("spawn")
        }),
        Err("spawn")
    );
    assert_eq!(fs::read(root.join(APP)).unwrap(), APP.as_bytes());
    assert_eq!(fs::read(root.join(LEGACY_DLL)).unwrap(), b"loader");
}

#[test]
fn changed_package_or_updated_installation_cancels_handoff() {
    let root = &Folder::new().0;
    let (release, mut zip) = fixture();
    let stage = Prepared::in_folder(root, release.clone(), &zip).unwrap();
    zip[5] ^= 1;
    fs::write(stage.path.join("package.zip"), &zip).unwrap();
    assert!(apply_files(root, &stage.path, &release, || panic!()).is_err());
    zip[5] ^= 1;
    fs::write(stage.path.join("package.zip"), zip).unwrap();
    fs::write(root.join(APP), "newer").unwrap();
    assert_eq!(
        apply_files(root, &stage.path, &release, || panic!()),
        Err(INVALID)
    );
    assert_eq!(fs::read(root.join(APP)).unwrap(), b"newer");
}

#[test]
fn invalid_version_platform_or_layout_is_rejected() {
    let mut wrong_arch = pe(V);
    wrong_arch[68] = 0x4c;
    let mut dll = pe(V);
    dll[87] = 32;
    let mut console = pe(V);
    console[156] = 3;
    for contents in [
        vec![],
        vec![(APP, pe(VERSION))],
        vec![(APP, wrong_arch)],
        vec![(APP, dll)],
        vec![(APP, console)],
        vec![("../gio.exe", pe(V))],
        vec![(APP, pe(V)), ("../bookmarks.tsv", vec![])],
        vec![(APP, pe(V)), (LEGACY_DLL, vec![])],
    ] {
        let (release, zip) = package(&contents);
        assert!(program(&release, &zip).is_err());
    }
    let (mut release, zip) = fixture();
    release.version = VERSION.into();
    assert!(program(&release, &zip).is_err());
    let (mut release, zip) = fixture();
    release.sha256 = "0".repeat(64);
    assert!(program(&release, &zip).is_err());
    for path in [
        "",
        ".gio-update-..",
        ".gio-update-1234",
        "C:\\tmp",
        ".gio-update-0000000000000000000000000000000/",
    ] {
        assert!(!valid_stage(path))
    }
}

#[test]
fn other_window_prevents_handoff_and_lock_can_be_retried() {
    let root = &Folder::new().0;
    let path = root.join("lock");
    let enter = || {
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .unwrap();
        Running::shared(lock).unwrap()
    };
    let primary = enter();
    let urban = enter();
    assert_eq!(primary.exclusive(), Err(BUSY));
    drop(urban);
    assert!(primary.exclusive().is_ok());
    let contender = File::options().read(true).write(true).open(&path).unwrap();
    assert!(Running::shared(contender).is_err());
    drop(primary);
    drop(enter());
}

#[test]
#[ignore = "set GIO_TEST_NEW_ZIP and GIO_TEST_NEW_VERSION to a later packaged Windows build"]
fn actual_release_archive() {
    use serde_json::json;
    let root = &Folder::new().0;
    let zip = fs::read(env::var_os("GIO_TEST_NEW_ZIP").unwrap()).unwrap();
    let v = env::var("GIO_TEST_NEW_VERSION").unwrap();
    let api = json!([{"tag_name":format!("browser-v{v}"),"draft":false,"prerelease":true,"assets":[{
        "name":format!("Gio-{v}-Windows-x64.zip"),"size":zip.len(),"state":"uploaded",
        "digest":format!("sha256:{}",sha(&zip)),
        "browser_download_url":format!("https://github.com/{}/releases/download/browser-v{v}/Gio-{v}-Windows-x64.zip",update::REPO)
    }]}]);
    // This fixture always contains a Windows ZIP, including on a macOS build host.
    let release = update::latest_for(update::Platform::Windows, |_| {
        Ok(api.to_string().into_bytes())
    })
    .unwrap()
    .unwrap();
    let stage = Prepared::in_folder(root, release, &zip).unwrap();
    apply_files(root, &stage.path, &stage.release, || Ok(())).unwrap();
    assert_eq!(
        fs::read(root.join(APP)).unwrap(),
        program(&stage.release, &zip).unwrap()
    );
    assert!(!root.join(LEGACY_DLL).exists());
    assert_eq!(fs::read(root.join("bookmarks.tsv")).unwrap(), b"private");
}
