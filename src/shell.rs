//! Per-user Windows integration. Never write UserChoice or launch an elevated helper.
use crate::ui::wide;
use std::{
    env,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile},
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{Interface, PCWSTR},
};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, HWND},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
            DataExchange::COPYDATASTRUCT,
            Registry::*,
            Threading::*,
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{GUID, w},
};

const NAME: &str = "Hasaki Browser";
const CLIENT: &str = r"Software\Clients\StartMenuInternet\HasakiBrowser";
const CLASS: &str = r"Software\Classes\HasakiHTML";
const SETTINGS: &str = "ms-settings:defaultapps?registeredAppUser=HasakiBrowser";
const IO: &str = "Không ghi được cấu hình Hasaki cho tài khoản Windows hiện tại.";
const LINK_ERROR: &str = "Không tạo đủ hai lối tắt. Kiểm tra quyền ghi Desktop và Start Menu.";
type Result<T> = std::result::Result<T, &'static str>;

fn allowed(first: Option<&str>, smoke: bool) -> bool {
    !smoke && !matches!(first, Some("--profile" | "--urban" | "--gio-measure"))
}
pub fn enabled() -> bool {
    allowed(
        env::args().nth(1).as_deref(),
        env::var_os("GIO_SMOKE_TEST").is_some(),
    )
}
pub fn offer(root: &Path) -> bool {
    enabled()
        && env::args_os().len() == 1
        && std::fs::File::create_new(root.join("hasaki-shortcuts-offered")).is_ok()
}

fn executable() -> Result<String> {
    env::current_exe()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
        .ok_or(IO)
}

fn associations(exe: &str, mut put: impl FnMut(&str, &str, &str) -> Result<()>) -> Result<()> {
    let icon = format!(r#""{exe}",0"#);
    let command = format!(r#""{exe}" "%1""#);
    let caps = format!(r"{CLIENT}\Capabilities");
    put(CLASS, "", "Hasaki HTML Document")?;
    put(CLASS, "FriendlyTypeName", "Hasaki HTML Document")?;
    put(CLASS, "URL Protocol", "")?;
    put(&format!(r"{CLASS}\DefaultIcon"), "", &icon)?;
    put(&format!(r"{CLASS}\shell\open\command"), "", &command)?;
    put(&format!(r"{CLASS}\Application"), "ApplicationName", NAME)?;
    put(&format!(r"{CLASS}\Application"), "ApplicationIcon", &icon)?;
    put(CLIENT, "", NAME)?;
    put(&format!(r"{CLIENT}\DefaultIcon"), "", &icon)?;
    put(
        &format!(r"{CLIENT}\shell\open\command"),
        "",
        &format!(r#""{exe}""#),
    )?;
    put(&caps, "ApplicationName", NAME)?;
    put(&caps, "ApplicationIcon", &icon)?;
    put(
        &caps,
        "ApplicationDescription",
        "Trình duyệt web Hasaki cho Windows",
    )?;
    put(
        &format!(r"{caps}\Startmenu"),
        "StartMenuInternet",
        "HasakiBrowser",
    )?;
    for protocol in ["http", "https"] {
        put(&format!(r"{caps}\URLAssociations"), protocol, "HasakiHTML")?;
    }
    for ext in [".htm", ".html"] {
        put(&format!(r"{caps}\FileAssociations"), ext, "HasakiHTML")?;
        put(
            &format!(r"Software\Classes\{ext}\OpenWithProgids"),
            "HasakiHTML",
            "",
        )?;
    }
    put(r"Software\RegisteredApplications", "HasakiBrowser", &caps)
}
fn set_value(key: &str, name: &str, value: &str) -> Result<()> {
    let mut handle = null_mut();
    let data = wide(value);
    unsafe {
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut handle,
            null_mut(),
        ) != 0
        {
            return Err(IO);
        }
        let result = RegSetValueExW(
            handle,
            wide(name).as_ptr(),
            0,
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        );
        RegCloseKey(handle);
        if result != 0 {
            return Err(IO);
        }
    }
    Ok(())
}
pub fn register(owner: HWND) -> Result<()> {
    if !enabled() {
        return Err(IO);
    }
    associations(&executable()?, set_value)?;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null());
        for url in [SETTINGS, "ms-settings:defaultapps"] {
            if ShellExecuteW(
                owner,
                w!("open"),
                wide(url).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as isize
                > 32
            {
                return Ok(());
            }
        }
    }
    Err("Đã đăng ký Hasaki. Windows không mở được mục Ứng dụng mặc định.")
}
fn folder(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let mut ptr = null_mut();
        let status = SHGetKnownFolderPath(id, KF_FLAG_CREATE as u32, null_mut(), &mut ptr);
        let path = if status >= 0 && !ptr.is_null() {
            use std::os::windows::ffi::OsStringExt;
            Ok(PathBuf::from(std::ffi::OsString::from_wide(
                PCWSTR(ptr).as_wide(),
            )))
        } else {
            Err(LINK_ERROR)
        };
        CoTaskMemFree(ptr.cast());
        path
    }
}
fn write_link(exe: &str, path: &Path) -> windows_core::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let target = wide(exe);
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(target.as_ptr()))?;
        link.SetIconLocation(PCWSTR(target.as_ptr()), 0)?;
        link.SetDescription(PCWSTR(wide(NAME).as_ptr()))?;
        if let Some(dir) = Path::new(exe).parent().and_then(Path::to_str) {
            link.SetWorkingDirectory(PCWSTR(wide(dir).as_ptr()))?;
        }
        link.cast::<IPersistFile>()?
            .Save(PCWSTR(file.as_ptr()), true)
    }
}
pub fn shortcuts() -> Result<()> {
    if !enabled() {
        return Err(LINK_ERROR);
    }
    let exe = executable()?;
    // Balance both S_OK and S_FALSE. The UI thread may already have an STA.
    unsafe {
        if CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) < 0 {
            return Err(LINK_ERROR);
        }
        let result = [FOLDERID_Desktop, FOLDERID_Programs]
            .iter()
            .try_for_each(|id| {
                let path = folder(id)?.join("Hasaki Browser.lnk");
                write_link(&exe, &path).map_err(|_| LINK_ERROR)
            });
        CoUninitialize();
        result
    }
}

// File associations accept a local, absolute HTML filename from Explorer only.
// Never add file: to the general web navigation or interprocess allowlist.
pub fn html_path(arg: &str) -> Option<String> {
    use std::path::{Component, Prefix};
    let path = Path::new(arg);
    let Component::Prefix(prefix) = path.components().next()? else {
        return None;
    };
    if !matches!(prefix.kind(), Prefix::Disk(_))
        || !path.is_absolute()
        || arg[2..].contains(':')
        || !matches!(
            path.extension()?.to_str()?.to_ascii_lowercase().as_str(),
            "htm" | "html"
        )
        || !path.is_file()
    {
        return None;
    }
    url::Url::from_file_path(path).ok().map(Into::into)
}

const DEFAULT: *const u16 = w!("HasakiBrowser.Default.Url.1");
const URL_V1: usize = 0x48415331;
const MAX_BYTES: u32 = 16_384;
fn web_link(s: &str) -> bool {
    s.len() <= MAX_BYTES as usize
        && s.split_once("://").is_some_and(|(proto, _)| {
            proto.eq_ignore_ascii_case("http") || proto.eq_ignore_ascii_case("https")
        })
        && gio::permitted(s)
}
fn same_binary(pid: u32, exe: &Path) -> bool {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        ok != 0 && String::from_utf16(&path[..len as usize]).is_ok_and(|s| Path::new(&s) == exe)
    }
}
pub fn forward() -> bool {
    let mut args = env::args().skip(1);
    let Some(url) = args.next() else {
        return false;
    };
    if args.next().is_some() || !web_link(&url) {
        return false;
    }
    let Ok(exe) = env::current_exe() else {
        return false;
    };
    struct Request<'a> {
        url: &'a str,
        exe: &'a Path,
        accepted: bool,
    }
    unsafe extern "system" fn visit(h: HWND, arg: isize) -> i32 {
        unsafe {
            if GetPropW(h, DEFAULT).is_null() {
                return 1;
            }
            let req = &mut *(arg as *mut Request<'_>);
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if !same_binary(pid, req.exe) {
                return 1;
            }
            let data = COPYDATASTRUCT {
                dwData: URL_V1,
                cbData: req.url.len() as u32,
                lpData: req.url.as_ptr().cast_mut().cast(),
            };
            AllowSetForegroundWindow(pid);
            let mut result = 0;
            if SendMessageTimeoutW(
                h,
                WM_COPYDATA,
                0,
                &data as *const _ as isize,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                2500,
                &mut result,
            ) != 0
                && result == 1
            {
                req.accepted = true;
                return 0;
            }
            1
        }
    }
    let mut req = Request {
        url: &url,
        exe: &exe,
        accepted: false,
    };
    unsafe {
        EnumWindows(Some(visit), &mut req as *mut _ as isize);
    }
    req.accepted
}

type Deliver = Box<dyn Fn(String) -> bool>;
thread_local! {static INBOX: std::cell::OnceCell<Deliver> = const {std::cell::OnceCell::new()};}
unsafe extern "system" fn receive(
    h: HWND,
    msg: u32,
    wparam: usize,
    l: isize,
    id: usize,
    _data: usize,
) -> isize {
    unsafe {
        if msg == WM_COPYDATA && l != 0 && InSendMessageEx(null()) & ISMEX_SEND != 0 {
            // WM_COPYDATA is marshalled by user32. Copy the bounded payload before
            // returning and defer all WebView work to the Tao event loop.
            let packet = &*(l as *const COPYDATASTRUCT);
            if packet.dwData != URL_V1
                || packet.lpData.is_null()
                || !(1..=MAX_BYTES).contains(&packet.cbData)
            {
                return 0;
            }
            let bytes =
                std::slice::from_raw_parts(packet.lpData.cast::<u8>(), packet.cbData as usize);
            if let Ok(url) = std::str::from_utf8(bytes)
                && web_link(url)
            {
                return INBOX.with(|slot| slot.get().is_some_and(|send| send(url.to_owned())))
                    as isize;
            }
            return 0;
        }
        if msg == WM_NCDESTROY {
            RemovePropW(h, DEFAULT);
            RemoveWindowSubclass(h, Some(receive), id);
        }
        DefSubclassProc(h, msg, wparam, l)
    }
}
pub fn listen(h: HWND, send: impl Fn(String) -> bool + 'static) {
    unsafe {
        if INBOX.with(|slot| slot.set(Box::new(send)).is_ok())
            && SetWindowSubclass(h, Some(receive), 1, 0) != 0
        {
            SetPropW(h, DEFAULT, h);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_shell_integration_in_isolated_sessions() {
        assert!(allowed(None, false));
        for arg in [
            None,
            Some("--profile"),
            Some("--urban"),
            Some("--gio-measure"),
        ] {
            assert!(!allowed(arg, true));
            if arg.is_some() {
                assert!(!allowed(arg, false));
            }
        }
    }
    #[test]
    fn only_existing_local_html_files_can_launch() {
        let path = env::temp_dir().join(format!("hasaki-test {}.HTML", std::process::id()));
        std::fs::File::create_new(&path).unwrap();
        let url = html_path(path.to_str().unwrap());
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            url.unwrap(),
            url::Url::from_file_path(&path).unwrap().as_str()
        );
        assert!(html_path(path.to_str().unwrap()).is_none());
        assert!(html_path(r"\\example.org\share\doc.html").is_none());
        assert!(html_path(r"C:\page.exe").is_none());
    }
    #[test]
    fn per_user_capabilities_follow_a_moved_exe_without_userchoice() {
        let mut values = std::collections::HashMap::new();
        for exe in [r"C:\old\gio.exe", r"D:\Mới đây\gio.exe"] {
            associations(exe, |p, k, v| {
                assert!(p.starts_with("Software\\") && !p.contains("UserChoice"));
                values.insert((p.to_owned(), k.to_owned()), v.to_owned());
                Ok(())
            })
            .unwrap();
            let read = |p: &str, k: &str| &values[&(p.to_owned(), k.to_owned())];
            assert_eq!(
                read(&format!(r"{CLASS}\shell\open\command"), ""),
                &format!(r#""{exe}" "%1""#)
            );
            assert_eq!(
                read(&format!(r"{CLASS}\DefaultIcon"), ""),
                &format!(r#""{exe}",0"#)
            );
            let caps = read(r"Software\RegisteredApplications", "HasakiBrowser");
            for (kind, key) in [
                ("URL", "https"),
                ("URL", "http"),
                ("File", ".htm"),
                ("File", ".html"),
            ] {
                assert_eq!(
                    read(&format!(r"{caps}\{kind}Associations"), key),
                    "HasakiHTML"
                );
            }
        }
    }
    #[test]
    fn only_bounded_web_urls_can_cross_windows() {
        assert!(web_link("https://example.org/a?q=1"));
        for arg in [
            "--profile",
            "file:///C:/a.htm",
            "chrome-extension://id",
            "https://user:pw@host",
            "javascript:alert(1)",
            "https://a/\0",
        ] {
            assert!(!web_link(arg));
        }
        assert!(!web_link(&format!(
            "https://host/{}",
            "a".repeat(MAX_BYTES as usize)
        )));
    }
}
