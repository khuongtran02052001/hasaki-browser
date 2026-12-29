// Only pinned GitHub URLs. Never unpack a ZIP-supplied path.
use gio::update::{self, Platform, Release, Result};
use std::{
    fs,
    io::{Cursor, Read},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
const BAD: &str = "Gói Hasaki macOS không hợp lệ.";
const FAIL: &str = "Không thể thay thế ứng dụng. Kiểm tra quyền ghi thư mục và các cửa sổ khác.";
const APP: &str = "Hasaki Browser.app";
fn get(url: &str, max: usize) -> Result<Vec<u8>> {
    let output = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--max-time",
            "90",
            "--max-filesize",
            &max.to_string(),
            url,
        ])
        .output()
        .map_err(|_| FAIL)?;
    if !output.status.success() || output.stdout.len() > max {
        return Err("Không tải được bản cập nhật qua HTTPS.");
    }
    Ok(output.stdout)
}
pub fn check() -> Result<Option<Release>> {
    update::latest(|path| {
        get(
            &format!("https://api.github.com{path}"),
            update::MAX_METADATA,
        )
    })
}
fn bundle() -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|_| FAIL)?;
    if !exe.ends_with("Hasaki Browser.app/Contents/MacOS/hasaki") {
        return Err(FAIL);
    }
    Ok(exe.ancestors().nth(3).ok_or(FAIL)?.to_path_buf())
}
fn unpack(dir: &Path, release: &Release, data: &[u8]) -> Result<()> {
    release.verify(data)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| BAD)?;
    if !matches!(zip.len(), 4 | 5) {
        return Err(BAD);
    }
    let mut budget = 96u64 << 20;
    let ticket = (zip.len() == 5).then_some("CodeResources");
    for part in [
        "Info.plist",
        "MacOS/hasaki",
        "Resources/Hasaki.icns",
        "_CodeSignature/CodeResources",
    ]
    .into_iter()
    .chain(ticket)
    {
        let file = zip
            .by_name(&format!("{APP}/Contents/{part}"))
            .map_err(|_| BAD)?;
        let len = file.size();
        if len == 0 || len > budget || !file.is_file() || file.is_symlink() || file.encrypted() {
            return Err(BAD);
        }
        budget -= len;
        let path = dir.join("Contents").join(part);
        fs::create_dir_all(path.parent().ok_or(BAD)?).map_err(|_| FAIL)?;
        let mut out = fs::File::create_new(&path).map_err(|_| FAIL)?;
        if std::io::copy(&mut file.take(len + 1), &mut out).map_err(|_| BAD)? != len {
            return Err(BAD);
        }
        if part == "MacOS/hasaki" {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).map_err(|_| FAIL)?;
        }
    }
    for (key, expected) in [
        ("CFBundleShortVersionString", release.version.as_str()),
        ("CFBundleIdentifier", "com.hasaki.browser"),
        ("CFBundleExecutable", "hasaki"),
    ] {
        let value = Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw", "-o", "-"])
            .arg(dir.join("Contents/Info.plist"))
            .output()
            .map_err(|_| BAD)?;
        if !value.status.success() || String::from_utf8_lossy(&value.stdout).trim() != expected {
            return Err(BAD);
        }
    }
    let arch = if Platform::current() == Platform::Arm {
        "arm64"
    } else {
        "x86_64"
    };
    if !Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "--all-architectures"])
        .arg(dir)
        .status()
        .is_ok_and(|s| s.success())
    {
        return Err(BAD);
    }
    let mut magic = [0; 8];
    fs::File::open(dir.join("Contents/MacOS/hasaki"))
        .and_then(|mut f| f.read_exact(&mut magic))
        .map_err(|_| BAD)?;
    if magic
        != [
            0xcf,
            0xfa,
            0xed,
            0xfe,
            if arch == "arm64" { 12 } else { 7 },
            0,
            0,
            1,
        ]
    {
        return Err(BAD);
    }
    Ok(())
}
pub fn stage(r: &Release) -> Result<PathBuf> {
    let dest = bundle()?;
    let data = get(
        &format!("https://github.com{}", r.path()),
        update::MAX_DOWNLOAD,
    )?;
    r.verify(&data)?;
    let stage = dest.with_file_name(format!(".Hasaki-{}.app", std::process::id()));
    fs::create_dir(&stage).map_err(|_| FAIL)?;
    if let Err(e) = unpack(&stage, r, &data) {
        let _ = fs::remove_dir_all(stage);
        return Err(e);
    }
    Ok(stage)
}
pub fn install(stage: PathBuf) -> Result<()> {
    let dest = bundle()?;
    let backup = dest.with_file_name(format!("Hasaki-{}.app.old", update::VERSION));
    if backup.exists() {
        return Err(FAIL);
    }
    fs::rename(&dest, &backup).map_err(|_| FAIL)?;
    if fs::rename(&stage, &dest).is_err() {
        fs::rename(backup, dest).map_err(|_| FAIL)?;
        return Err(FAIL);
    }
    if !Command::new("/usr/bin/open")
        .arg("-n")
        .arg(&dest)
        .status()
        .is_ok_and(|s| s.success())
    {
        fs::rename(&dest, stage).map_err(|_| FAIL)?;
        fs::rename(backup, dest).map_err(|_| FAIL)?;
        return Err(FAIL);
    }
    Ok(())
}
