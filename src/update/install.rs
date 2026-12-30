//! A standalone copy of the running browser replaces only gio.exe in its parent.
use super::{MAX_DOWNLOAD, Release, Result, program, sha};
use ring::rand::{SecureRandom, SystemRandom};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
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
const RESTORE_5: &str = "Không thể khôi phục bản cũ (Windows 5). Kiểm tra quyền truy cập và ứng dụng hoặc phần mềm diệt virus đang giữ tệp. Giữ lại thư mục .gio-update-… để khôi phục.";
const RESTORE_32: &str = "Không thể khôi phục bản cũ vì ứng dụng khác hoặc phần mềm diệt virus đang sử dụng tệp (Windows 32). Giữ lại thư mục .gio-update-… để khôi phục.";
const RESTORE_33: &str = "Không thể khôi phục bản cũ vì ứng dụng khác hoặc phần mềm diệt virus đang khóa tệp (Windows 33). Giữ lại thư mục .gio-update-… để khôi phục.";
const PREFIX: &str = ".gio-update-";
const APP: &str = "gio.exe";
const DISPLACED: &str = "gio.exe.displaced";
const KEEP: &str = "restore-failed";
const LEGACY_DLL: &str = "WebView2Loader.dll";

fn file_error(error: io::Error) -> &'static str {
    match error.raw_os_error() {
        Some(5) if cfg!(windows) => {
            "Windows từ chối truy cập tệp cập nhật (mã 5). Kiểm tra quyền truy cập hoặc thử lại sau khi ứng dụng khác hay phần mềm diệt virus nhả tệp."
        }
        Some(32) if cfg!(windows) => {
            "Tệp cập nhật đang được ứng dụng khác hoặc phần mềm diệt virus sử dụng (Windows 32). Vui lòng thử lại."
        }
        Some(33) if cfg!(windows) => {
            "Tệp cập nhật đang bị ứng dụng khác hoặc phần mềm diệt virus khóa (Windows 33). Vui lòng thử lại."
        }
        _ => IO,
    }
}

fn gate() -> Result<File> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(IO)?).join("GioBrowser");
    fs::create_dir_all(&root).map_err(file_error)?;
    File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("browser-update.lock"))
        .map_err(file_error)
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
        let running = Self::shared(f)?;
        #[cfg(windows)]
        if let Ok(root) = folder() {
            let _ = thread::Builder::new().spawn(move || sweep(&root));
        }
        Ok(running)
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
    path.symlink_metadata()
        .is_ok_and(|m| regular_metadata(&m, dir))
}

fn regular_metadata(m: &fs::Metadata, dir: bool) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        } // reparse point
    }
    if dir { m.is_dir() } else { m.is_file() }
}

fn missing(path: &Path) -> bool {
    matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

fn fresh(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = File::create_new(path).map_err(file_error)?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(file_error)
}

fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    if !regular(path, false) {
        return Err(INVALID);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes))
        .map_err(file_error)?;
    if bytes.len() > max {
        return Err(INVALID);
    }
    Ok(bytes)
}

// A second window can start during confirmation. Pin the directory until
// handoff; the startup sweeper must open it exclusively before deleting files.
#[cfg(windows)]
fn stage_handle(stage: &Path, exclusive: bool) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let handle = File::options()
        .read(true)
        .share_mode(if exclusive {
            0
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE
        })
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(stage)?;
    if !regular_metadata(&handle.metadata()?, true) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(handle)
}

pub struct Prepared {
    #[cfg(windows)]
    guard: Option<File>,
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
        fs::create_dir(&path).map_err(file_error)?;
        let stage = Self {
            #[cfg(windows)]
            guard: Some(stage_handle(&path, false).map_err(file_error)?),
            path,
            release,
        };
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
        #[cfg(windows)]
        drop(self.guard.take());
        if !self.path.as_os_str().is_empty() {
            discard(&self.path);
        }
    }
}

fn remove_staged_files(stage: &Path) -> bool {
    let mut done = true;
    for name in ["package.zip", "gio.exe.new", "gio.exe.old", DISPLACED] {
        let path = stage.join(name);
        if regular(&path, false) && fs::remove_file(path).is_err() {
            done = false;
        }
    }
    done
}

fn discard(stage: &Path) {
    if !regular(stage, true) {
        return;
    }
    remove_staged_files(stage);
    let helper = stage.join(APP);
    if regular(&helper, false) {
        let _ = fs::remove_file(helper);
    }
    let _ = fs::remove_dir(stage);
}

// A mapped helper cannot be deleted on Windows. Leave the whole stage alone
// until it exits, even if the user is still reading an error dialog.
fn reap(stage: &Path) -> bool {
    if !regular(stage, true) {
        return true;
    }
    #[cfg(windows)]
    let Ok(guard) = stage_handle(stage, true) else {
        return false;
    };
    if !missing(&stage.join(KEEP)) {
        return true;
    }
    let helper = stage.join(APP);
    if regular(&helper, false) {
        if fs::remove_file(helper).is_err() {
            return false;
        }
    } else if !missing(&helper) {
        return false;
    }
    // The exiting parent may still have its displaced image mapped after
    // the helper exits. Keep retrying within the existing cleanup timeout.
    if !remove_staged_files(stage) {
        return false;
    }
    #[cfg(windows)]
    drop(guard);
    let _ = fs::remove_dir(stage);
    true
}

#[cfg(windows)]
fn sweep(root: &Path) {
    if !regular(root, true) {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().is_some_and(valid_stage) {
            reap(&entry.path());
        }
    }
}

#[cfg(windows)]
fn replace_file(source: &Path, dest: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let (from, to) = (wide(source), wide(dest));
    let deadline = std::time::Instant::now() + Duration::from_secs(12);
    loop {
        // Both paths are NUL-terminated. No overwrite or cross-volume copy:
        // every destination must be vacant, including during rollback.
        let error = match source.symlink_metadata() {
            Err(e) => e,
            Ok(m) if !regular_metadata(&m, false) => return Err(io::ErrorKind::InvalidInput.into()),
            Ok(_) if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } != 0 => return Ok(()),
            Ok(_) => io::Error::last_os_error(),
        };
        if !matches!(error.raw_os_error(), Some(5 | 32 | 33))
            || std::time::Instant::now() >= deadline
        {
            return Err(error);
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(windows)]
fn install_windows(dest: &Path, stage: &Path, restart: impl FnOnce() -> Result<()>) -> Result<()> {
    let restore_error = |e: io::Error| match e.raw_os_error() {
        Some(5) => RESTORE_5,
        Some(32) => RESTORE_32,
        Some(33) => RESTORE_33,
        _ => RESTORE,
    };
    let next = stage.join("gio.exe.new");
    let displaced = stage.join(DISPLACED);
    // Windows can rename a mapped executable even when overwriting it fails.
    replace_file(dest, &displaced).map_err(file_error)?;
    let error = match replace_file(&next, dest) {
        Err(error) => file_error(error),
        Ok(()) => match restart() {
            Ok(()) => return Ok(()),
            Err(RESTORE) => return Err(RESTORE), // Another window took the update lock.
            Err(error) => {
                replace_file(dest, &next).map_err(restore_error)?;
                error
            }
        },
    };
    replace_file(&displaced, dest)
        .or_else(|_| replace_file(&stage.join("gio.exe.old"), dest))
        .map_err(restore_error)?;
    Err(error)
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
    #[cfg(windows)]
    install_windows(&dest, stage, restart)?;
    #[cfg(not(windows))]
    {
        fs::rename(&next, &dest).map_err(file_error)?;
        if let Err(error) = restart() {
            if error == RESTORE {
                return Err(RESTORE);
            }
            fs::rename(&backup, &dest).map_err(|_| RESTORE)?;
            return Err(error);
        }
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
    if !regular(&root.join(APP), false) {
        return Err(err);
    }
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
    if !regular(root, true) || !regular(stage, true) {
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
                let result = restart(root, token);
                if result.is_err() {
                    // The child needed the gate released to start. Never roll
                    // back under a different browser that entered meanwhile.
                    let lock = gate().map_err(|_| RESTORE)?;
                    if !gate_lock::acquire(&lock, true) {
                        return Err(RESTORE);
                    }
                    held = Some(lock);
                }
                result
            });
            drop(held);
            if matches!(result, Err(RESTORE | RESTORE_5 | RESTORE_32 | RESTORE_33)) {
                // Preserve recovery copies across future browser startups.
                let _ = File::create_new(stage.join(KEEP));
            } else {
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
// retry cleanup of this specific stage. Never recursively delete a CLI-supplied path.
pub fn cleanup(token: String) {
    if !valid_stage(&token) {
        return;
    }
    let Ok(root) = folder() else { return };
    thread::spawn(move || {
        if !regular(&root, true) {
            return;
        }
        let path = root.join(token);
        for _ in 0..120 {
            thread::sleep(Duration::from_millis(250));
            if reap(&path) {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests;
