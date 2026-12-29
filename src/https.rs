//! Blocking HTTPS on background workers only. Never share WebView cookies or credentials.
use crate::ui::wide;
use gio::update::{self, Release, Result};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;

const FETCH: &str = "Không kết nối được tới máy chủ. Kiểm tra mạng và thử lại sau.";
struct Http(*mut c_void);
impl Http {
    fn checked(h: *mut c_void) -> Result<Self> {
        if h.is_null() { Err(FETCH) } else { Ok(Self(h)) }
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
const API: &str = "api.github.com";
const ABSENT: &str = "GitHub không tìm thấy kho hoặc gói phát hành Hasaki.";

// The standalone channel is public. Never consult legacy credentials on a 404.
pub fn check() -> Result<Option<Release>> {
    update::latest(|path| get(API, path, update::MAX_METADATA, |_| {}))
}

pub fn asset(release: &Release, progress: impl FnMut(usize)) -> Result<Vec<u8>> {
    get("github.com", &release.path(), release.size, progress)
}

pub fn get(
    host: &str,
    path: &str,
    limit: usize,
    mut progress: impl FnMut(usize),
) -> Result<Vec<u8>> {
    request(host, path, limit, &mut progress)
}

fn location(req: &Http) -> Result<String> {
    let mut buf = vec![0u16; 8192];
    let mut len = (buf.len() * 2) as u32;
    if unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_LOCATION,
            null(),
            buf.as_mut_ptr().cast(),
            &mut len,
            null_mut(),
        )
    } == 0
    {
        return Err(FETCH);
    }
    String::from_utf16(&buf[..len as usize / 2]).map_err(|_| FETCH)
}

fn request(
    host: &str,
    path: &str,
    limit: usize,
    progress: &mut dyn FnMut(usize),
) -> Result<Vec<u8>> {
    let api = host == API;
    let binary = api && path.starts_with(&format!("/repos/{}/releases/assets/", update::REPO));
    let accept = if api && !binary {
        "Accept: application/vnd.github+json\r\n"
    } else {
        "Accept: */*\r\n"
    };
    let headers = wide(if binary {
        "Accept: application/octet-stream\r\n"
    } else {
        accept
    });
    unsafe {
        let session = Http::checked(WinHttpOpen(
            wide(concat!("Hasaki/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 10000, 10000, 15000, 25000) == 0 {
            return Err(FETCH);
        }
        let c = Http::checked(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let req = Http::checked(WinHttpOpenRequest(
            c.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        for (option, value) in [
            (
                WINHTTP_OPTION_DISABLE_FEATURE,
                WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
            ),
            (
                WINHTTP_OPTION_REDIRECT_POLICY,
                if api {
                    WINHTTP_OPTION_REDIRECT_POLICY_NEVER
                } else {
                    WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP
                },
            ),
        ] {
            if WinHttpSetOption(req.0, option, (&value as *const u32).cast(), 4) == 0 {
                return Err(FETCH);
            }
        }
        if WinHttpSendRequest(
            req.0,
            headers.as_ptr(),
            (headers.len() - 1) as u32,
            null(),
            0,
            0,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(FETCH);
        }
        let mut status = 0u32;
        let mut len = 4u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut len,
            null_mut(),
        ) == 0
        {
            return Err(FETCH);
        }
        match status {
            200 => {}
            302 if binary => {
                let (cdn, signed_path) = update::asset_redirect(&location(&req)?)?;
                return request(&cdn, &signed_path, limit, progress);
            }
            401 | 403 | 429 => {
                return Err("GitHub từ chối truy cập hoặc đã giới hạn lượt kiểm tra. Thử lại sau.");
            }
            404 => return Err(ABSENT),
            _ => return Err(FETCH),
        }
        let start = std::time::Instant::now();
        let mut output = Vec::new();
        let mut chunk = [0u8; 32768];
        loop {
            let mut count = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut count,
            ) == 0
            {
                return Err(FETCH);
            }
            if count == 0 {
                break;
            }
            if start.elapsed().as_secs() > 180 {
                return Err(FETCH);
            }
            if output.len() + count as usize > limit {
                return Err("Dữ liệu vượt kích thước cho phép. Đã hủy tải.");
            }
            output.extend_from_slice(&chunk[..count as usize]);
            progress(output.len());
        }
        Ok(output)
    }
}
