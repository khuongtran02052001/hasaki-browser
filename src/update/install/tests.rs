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

#[cfg(windows)]
#[test]
fn mapped_browser_can_be_displaced_and_live_helper_survives_sweep() {
    const CHILD: &str = "GIO_TEST_MAPPED_IMAGE";
    if env::var_os(CHILD).is_some() {
        // Child::wait closes the parent's end of the pipe.
        assert_eq!(std::io::stdin().read(&mut [0]).unwrap(), 0);
        return;
    }
    let root = &Folder::new().0;
    let stage = root.join(format!("{PREFIX}{:032x}", 1));
    fs::create_dir(&stage).unwrap();
    let (_, zip) = fixture();
    fs::write(stage.join("package.zip"), zip).unwrap();
    let run = |dir: &Path| {
        let exe = dir.join(APP);
        fs::copy(env::current_exe().unwrap(), &exe).unwrap();
        Command::new(exe)
            .args(["--exact", "update::install::tests::mapped_browser_can_be_displaced_and_live_helper_survives_sweep"])
            .env(CHILD, "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut browser = run(root);
    let mut helper = run(&stage);
    let mut staged = false;
    let result = commit(root, &stage, &pe(V), || {
        staged = stage.join("gio.exe.displaced").is_file() && stage.join("gio.exe.old").is_file();
        Ok(())
    });
    sweep(root);
    let intact = stage.join(APP).is_file() && stage.join("package.zip").is_file();
    let running = browser.try_wait().unwrap().is_none() && helper.try_wait().unwrap().is_none();
    let helper_status = helper.wait().unwrap();
    let retry = !reap(&stage) && stage.join(DISPLACED).is_file();
    let old_status = browser.wait().unwrap();
    assert!(running && old_status.success() && helper_status.success());
    result.unwrap();
    assert!(staged && intact && retry);
    assert_eq!(fs::read(root.join(APP)).unwrap(), pe(V));
    sweep(root);
    assert!(!stage.exists());
}

#[cfg(windows)]
#[test]
fn failed_second_rename_restores_original_without_restart() {
    let root = &Folder::new().0;
    let (release, zip) = fixture();
    let stage = Prepared::in_folder(root, release, &zip).unwrap();
    // Simulate a missing .new after extraction. Only the displaced image
    // is available, so a successful rollback must use that exact file.
    assert!(install_windows(&root.join(APP), &stage.path, || panic!()).is_err());
    assert_eq!(fs::read(root.join(APP)).unwrap(), APP.as_bytes());
    assert!(missing(&stage.path.join(DISPLACED)));
}

#[cfg(windows)]
#[test]
fn windows_lock_messages_include_the_os_code() {
    for code in [5, 32, 33] {
        let message = file_error(io::Error::from_raw_os_error(code));
        assert_ne!(message, IO);
        assert!(message.contains(&code.to_string()));
    }
    assert_eq!(file_error(io::Error::from_raw_os_error(112)), IO);
}

#[cfg(windows)]
#[test]
fn sweep_only_removes_known_files_from_unclaimed_stages() {
    let root = &Folder::new().0;
    let (release, zip) = fixture();
    let pending = Prepared::in_folder(root, release, &zip).unwrap();
    let stale = root.join(format!("{PREFIX}{:032x}", 1));
    let recovery = root.join(format!("{PREFIX}{:032x}", 2));
    let partial = root.join(format!("{PREFIX}{:032x}", 3));
    let invalid = root.join(format!("{PREFIX}bad"));
    for path in [&stale, &recovery, &partial, &invalid] {
        fs::create_dir(path).unwrap();
        fs::write(path.join("gio.exe.old"), b"old").unwrap();
    }
    for name in [APP, "package.zip", "gio.exe.new", DISPLACED] {
        fs::write(stale.join(name), name).unwrap();
    }
    fs::write(recovery.join(KEEP), b"").unwrap();
    fs::write(partial.join("notes.txt"), b"private").unwrap();
    sweep(root);
    check_origin(root, &pending.path).unwrap();
    assert_eq!(fs::read(pending.path.join("package.zip")).unwrap(), zip);
    assert!(missing(&stale));
    assert!(missing(&partial.join("gio.exe.old")));
    assert_eq!(fs::read(partial.join("notes.txt")).unwrap(), b"private");
    for path in [&recovery, &invalid] {
        assert_eq!(fs::read(path.join("gio.exe.old")).unwrap(), b"old");
    }
}

#[cfg(windows)]
#[test]
fn sharing_violation_can_outlast_two_seconds() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
    let root = &Folder::new().0;
    let (release, zip) = fixture();
    let stage = Prepared::in_folder(root, release, &zip).unwrap();
    let held = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(root.join(APP))
        .unwrap();
    let unlock = thread::spawn(move || {
        thread::sleep(Duration::from_millis(2300));
        drop(held);
    });
    let result = apply_files(root, &stage.path, &stage.release, || Ok(()));
    unlock.join().unwrap();
    result.unwrap();
    assert_eq!(fs::read(root.join(APP)).unwrap(), pe(V));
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
