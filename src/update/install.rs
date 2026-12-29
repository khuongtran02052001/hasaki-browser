//! A standalone copy of the running browser replaces only gio.exe in its parent.
use super::{MAX_DOWNLOAD, Release, Result, program, sha};
use ring::rand::{SecureRandom, SystemRandom};
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

pub const APPLY: &str = "--gio-apply-update";
pub const CLEAN: &str = "--gio-after-update";
const BUSY: &str = "Đóng các cửa sổ Hasaki khác, kể cả Urban, rồi thử cập nhật lại.";
const IO: &str = "Không thể ghi tệp cập nhật. Giải nén Hasaki vào thư mục riêng có quyền ghi và kiểm tra dung lượng trống.";
const INVALID: &str = "Thư mục hoặc gói cập nhật không còn hợp lệ.";
const RESTORE: &str = "Không khôi phục được toàn bộ bản cũ. Giữ lại thư mục .gio-update-… chứa các tệp .old và giải nén Hasaki vào thư mục mới.";
const PREFIX: &str = ".gio-update-";
const APP: &str = "gio.exe";
const LEGACY_DLL: &str = "WebView2Loader.dll";

fn gate() -> Result<File> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(IO)?).join("GioBrowser");
    fs::create_dir_all(&root).map_err(|_| IO)?;
    File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("browser-update.lock"))
        .map_err(|_| IO)
}

// All processes coordinate on byte zero of the same file. It overlaps the
// whole-file locks used by older builds, without a range ending at u64::MAX.
#[cfg(windows)]
mod gate_lock {
    use std::{fs::File, os::windows::io::AsRawHandle};
    use windows_sys::Win32::{
        Storage::FileSystem::{
            LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx, UnlockFileEx,
        },
        System::IO::OVERLAPPED,
    };

    pub(super) fn acquire(file: &File, exclusive: bool) -> bool {
        let mut range = OVERLAPPED::default();
        let mut flags = LOCKFILE_FAIL_IMMEDIATELY;
        if exclusive {
            flags |= LOCKFILE_EXCLUSIVE_LOCK;
        }
        // gate() opens a synchronous handle. The offset is zero in both calls,
        // and the handle and OVERLAPPED live until the operation returns.
        unsafe { LockFileEx(file.as_raw_handle(), flags, 0, 1, 0, &mut range) != 0 }
    }

    pub(super) fn release(file: &File) -> bool {
        let mut range = OVERLAPPED::default();
        unsafe { UnlockFileEx(file.as_raw_handle(), 0, 1, 0, &mut range) != 0 }
    }
}

#[cfg(not(windows))]
mod gate_lock {
    use std::fs::File;

    pub(super) fn acquire(file: &File, exclusive: bool) -> bool {
        if exclusive {
            file.try_lock().is_ok()
        } else {
            file.try_lock_shared().is_ok()
        }
    }

    pub(super) fn release(file: &File) -> bool {
        file.unlock().is_ok()
    }
}

pub struct Running(File);
impl Running {
    pub fn enter() -> Result<Self> {
        let f = gate()?;
        Self::shared(f)
    }

    fn shared(f: File) -> Result<Self> {
        gate_lock::acquire(&f, false)
            .then_some(Self(f))
            .ok_or("Hasaki đang cập nhật. Vui lòng đợi ứng dụng mở lại.")
    }

    fn exclusive(&self) -> Result<()> {
        if !gate_lock::release(&self.0) {
            return Err(IO);
        }
        if !gate_lock::acquire(&self.0, true) {
            gate_lock::acquire(&self.0, false);
            return Err(BUSY);
        }
        Ok(())
    }
}

fn folder() -> Result<PathBuf> {
    let exe = env::current_exe().map_err(|_| IO)?;
    if !exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(APP)) {
        return Err("Giữ nguyên tên gio.exe để cập nhật.");
    }
    Ok(exe.parent().ok_or(IO)?.to_path_buf())
}

fn valid_stage(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn regular(path: &Path, dir: bool) -> bool {
    let Ok(m) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        } // reparse point
    }
    if dir { m.is_dir() } else { m.is_file() }
}

fn fresh(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = File::create_new(path).map_err(|_| IO)?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| IO)
}

fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    if !regular(path, false) {
        return Err(INVALID);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| IO)?;
    if bytes.len() > max {
        return Err(INVALID);
    }
    Ok(bytes)
}

pub struct Prepared {
    path: PathBuf,
    release: Release,
}
impl Prepared {
    pub fn stage(release: Release, zip: &[u8]) -> Result<Self> {
        Self::in_folder(&folder()?, release, zip)
    }
    fn in_folder(root: &Path, release: Release, zip: &[u8]) -> Result<Self> {
        // Fail before asking the user to give up any tabs.
        program(&release, zip)?;
        let mut nonce = [0; 16];
        SystemRandom::new().fill(&mut nonce).map_err(|_| IO)?;
        let path = root.join(format!("{PREFIX}{:032x}", u128::from_le_bytes(nonce)));
        fs::create_dir(&path).map_err(|_| IO)?;
        let stage = Self { path, release };
        fresh(
            &stage.path.join(APP),
            &read(&root.join(APP), 64 * 1024 * 1024)?,
        )?;
        fresh(&stage.path.join("package.zip"), zip)?;
        Ok(stage)
    }

    pub fn launch(mut self, running: &Running) -> Result<()> {
        check_origin(&folder()?, &self.path)?;
        running.exclusive()?;
        let child = Command::new(self.path.join(APP))
            .current_dir(&self.path)
            .args([
                APPLY,
                &self.release.version,
                &self.release.sha256,
                &self.release.size.to_string(),
            ])
            .spawn();
        if child.is_err() {
            gate_lock::release(&running.0);
            gate_lock::acquire(&running.0, false);
            return Err("Không mở được trình cập nhật. Đã giữ nguyên phiên Hasaki.");
        }
        self.path.clear(); // The helper owns this directory now.
        Ok(())
    }
}

impl Drop for Prepared {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty() {
            discard(&self.path);
        }
    }
}

fn discard(stage: &Path) {
    if !regular(stage, true) {
        return;
    }
    for name in ["package.zip", APP, "gio.exe.new", "gio.exe.old"] {
        let _ = fs::remove_file(stage.join(name));
    }
    let _ = fs::remove_dir(stage);
}

fn replace_file(source: &Path, dest: &Path) -> std::io::Result<()> {
    // A file scanner or the exiting process may briefly hold a section open.
    for _ in 0..20 {
        match fs::rename(source, dest) {
            Err(e) if cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                thread::sleep(Duration::from_millis(100))
            }
            result => return result,
        }
    }
    fs::rename(source, dest)
}

// Keep the rollback copy until the replacement has started successfully.
fn commit(
    root: &Path,
    stage: &Path,
    bytes: &[u8],
    restart: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let dest = root.join(APP);
    let next = stage.join("gio.exe.new");
    let backup = stage.join("gio.exe.old");
    fresh(&next, bytes)?;
    fresh(&backup, &read(&dest, 64 * 1024 * 1024)?)?;
    replace_file(&next, &dest).map_err(|_| IO)?;
    if let Err(error) = restart() {
        replace_file(&backup, &dest).map_err(|_| RESTORE)?;
        return Err(error);
    }
    // Best effort only. Never follow reparse points or delete a user's directory.
    let legacy = root.join(LEGACY_DLL);
    if regular(&legacy, false) {
        let _ = fs::remove_file(legacy);
    }
    Ok(())
}

fn restart(root: &Path, token: &str) -> Result<()> {
    let err = "Không mở được phiên bản mới. Đã khôi phục phiên bản trước.";
    let mut child = Command::new(root.join(APP))
        .current_dir(root)
        .args([CLEAN, token])
        .spawn()
        .map_err(|_| err)?;
    // CreateProcess can succeed even if the Windows loader immediately fails.
    for _ in 0..20 {
        thread::sleep(Duration::from_millis(100));
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                return Err(err);
            }
            break;
        }
    }
    Ok(())
}

fn check_origin(root: &Path, stage: &Path) -> Result<()> {
    if !regular(stage, true) {
        return Err(INVALID);
    }
    let current = read(&root.join(APP), 64 * 1024 * 1024)?;
    if sha(&current) != sha(&read(&stage.join(APP), 64 * 1024 * 1024)?) {
        return Err(INVALID);
    }
    Ok(())
}

fn apply_files(
    root: &Path,
    stage: &Path,
    release: &Release,
    restart: impl FnOnce() -> Result<()>,
) -> Result<()> {
    check_origin(root, stage)?;
    // Recheck after the handoff. Never trust an unpacked directory.
    let package = read(&stage.join("package.zip"), MAX_DOWNLOAD)?;
    let exe = program(release, &package)?;
    commit(root, stage, &exe, restart)
}

pub fn apply() -> Result<()> {
    let stage = folder()?;
    let token = stage
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| valid_stage(s))
        .ok_or(INVALID)?;
    if !regular(&stage, true) {
        return Err(INVALID);
    }
    let root = stage.parent().ok_or(INVALID)?;
    let args: Vec<_> = env::args().skip(2).collect();
    let [v, hash, size] = args.as_slice() else {
        return Err(INVALID);
    };
    let release = Release {
        version: v.clone(),
        sha256: hash.clone(),
        asset_id: None,
        filename: String::new(),
        size: size.parse().map_err(|_| INVALID)?,
    };
    // The owner holds this lock through normal browser shutdown. Never kill a process.
    let lock = gate()?;
    for _ in 0..300 {
        if gate_lock::acquire(&lock, true) {
            let mut held = Some(lock);
            let result = apply_files(root, &stage, &release, || {
                drop(held.take());
                restart(root, token)
            });
            drop(held);
            if result != Err(RESTORE) {
                if result.is_err() && check_origin(root, &stage).is_ok() {
                    let _ = restart(root, token);
                }
                discard(&stage);
            }
            return result;
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(BUSY)
}

// The running helper cannot delete its own EXE on Windows. Once it exits,
// remove only the helper. Never recursively delete a CLI-supplied path.
pub fn cleanup(token: String) {
    if !valid_stage(&token) {
        return;
    }
    let Ok(root) = folder() else { return };
    thread::spawn(move || {
        let path = root.join(token);
        for _ in 0..120 {
            thread::sleep(Duration::from_millis(250));
            if !regular(&path, true) {
                break;
            }
            if fs::remove_file(path.join(APP)).is_ok() || !path.join(APP).exists() {
                let _ = fs::remove_dir(&path);
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests;
