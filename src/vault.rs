// Passwords are never passed to a web page or to injected JS. The import
// starts only after a native file picker and an explicit replacement prompt.
use crate::ui::{ask, choose, info, wide};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::Cryptography::*,
    System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT},
    UI::Controls::Dialogs::*,
};
use zeroize::{Zeroize, Zeroizing};
type Secret = Zeroizing<Vec<u8>>;
type VResult<T> = Result<T, &'static str>;
pub fn protect(bytes: &[u8], seal: bool) -> VResult<Secret> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as _,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if seal {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return Err("Windows không thể xử lý kho mật khẩu cho tài khoản này.");
        }
        let buf = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let copy = Zeroizing::new(buf.to_vec());
        buf.zeroize();
        LocalFree(out.pbData as _);
        Ok(copy)
    }
}
fn file_dialog(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        use std::os::windows::ffi::OsStringExt;
        let mut buf = vec![0u16; 32768];
        let filter = wide("Google Password Manager (*.csv)\0*.csv\0");
        let title = wide("Chọn tệp CSV đã xuất từ Chrome trên máy này");
        let mut opt = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd,
            lpstrTitle: title.as_ptr(),
            lpstrFilter: filter.as_ptr(),
            lpstrFile: buf.as_mut_ptr(),
            nMaxFile: buf.len() as u32,
            Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
            ..Default::default()
        };
        if GetOpenFileNameW(&mut opt) == 0 {
            return None;
        }
        let p = std::ffi::OsString::from_wide(&buf[..buf.iter().position(|&n| n == 0)?]);
        Some(p.into())
    }
}
pub fn import(h: HWND, path: &Path) -> VResult<()> {
    if !ask(
        h,
        "Trong Chrome, vào chrome://password-manager/settings rồi xuất mật khẩu.\n\nTệp CSV chứa mật khẩu đọc được. Chỉ chọn tệp của bạn trên máy này, sau đó xóa tệp và dọn Thùng rác. Nhập lại sẽ thay toàn bộ kho cục bộ của Hasaki.\n\nTiếp tục chọn tệp?",
    ) {
        return Ok(());
    }
    let Some(file) = file_dialog(h) else {
        return Ok(());
    };
    if file
        .extension()
        .is_none_or(|f| !f.eq_ignore_ascii_case("csv"))
    {
        return Err("Hãy chọn tệp .csv.");
    }
    let mut bytes = Zeroizing::new(vec![]);
    let limit = 16 * 1024 * 1024;
    fs::File::open(file)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|_| "Không đọc được tệp.")?;
    if bytes.len() as u64 > limit {
        return Err("CSV lớn hơn 16 MiB.");
    }
    let (rows, skip) = gio::read_csv(&bytes)?;
    if !ask(
        h,
        &format!(
            "Đã nhận {} tài khoản HTTPS. Bỏ qua {skip} dòng không hợp lệ hoặc không dùng HTTPS.\n\nGhi đè kho của Hasaki bằng dữ liệu này? Kho sẽ được mã hóa bằng Windows DPAPI cho người dùng hiện tại.",
            rows.len()
        ),
    ) {
        return Ok(());
    }
    let mut w = csv::Writer::from_writer(vec![]);
    let err = "Không tạo được kho. Kho cũ được giữ nguyên.";
    w.write_record(["url", "username", "password"])
        .map_err(|_| err)?;
    for r in &rows {
        w.write_record([r.site.as_str(), r.user.as_str(), r.secret.as_str()])
            .map_err(|_| err)?
    }
    let normalized = Zeroizing::new(w.into_inner().map_err(|_| err)?);
    let enc = protect(&normalized, true)?;
    if protect(&enc, false)? != normalized {
        return Err(err);
    }
    gio::replace(path, &enc).map_err(|_| err)?;
    info(
        h,
        "Đã nhập kho trên máy. Hãy xóa tệp CSV và dọn Thùng rác. Mở đúng trang HTTPS rồi chọn Mật khẩu để sử dụng.",
    );
    Ok(())
}
pub struct Clip {
    pub at: Instant,
    seq: u32,
}
impl Clip {
    pub fn clear(&self, h: HWND) -> bool {
        unsafe {
            if OpenClipboard(h) == 0 {
                return false;
            }
            let done = GetClipboardSequenceNumber() != self.seq || EmptyClipboard() != 0;
            CloseClipboard();
            done
        }
    }
}
fn put(fmt: u32, data: &[u8]) -> bool {
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len());
        if mem.is_null() {
            return false;
        }
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            GlobalFree(mem);
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
        GlobalUnlock(mem);
        if SetClipboardData(fmt, mem).is_null() {
            GlobalFree(mem);
            return false;
        }
        true
    }
}
pub(crate) fn copy(h: HWND, s: &str) -> VResult<Clip> {
    unsafe {
        let err = "Windows không cho phép sao chép. Hãy thử lại.";
        if OpenClipboard(h) == 0 {
            return Err(err);
        }
        let mut ok = EmptyClipboard() != 0;
        for key in [
            "ExcludeClipboardContentFromMonitorProcessing",
            "CanIncludeInClipboardHistory",
            "CanUploadToCloudClipboard",
        ] {
            let id = RegisterClipboardFormatW(wide(key).as_ptr());
            ok = ok && id != 0 && put(id, &[0; 4]);
        }
        let data = Zeroizing::new(wide(s));
        ok = ok
            && put(
                CF_UNICODETEXT as u32,
                std::slice::from_raw_parts(data.as_ptr().cast(), data.len() * 2),
            );
        let seq = GetClipboardSequenceNumber();
        CloseClipboard();
        if !ok {
            return Err(err);
        }
        Ok(Clip {
            seq,
            at: Instant::now(),
        })
    }
}
pub fn pick(
    h: HWND,
    dark: bool,
    path: &Path,
    current: impl Fn() -> Option<String>,
) -> VResult<Option<Clip>> {
    let site = current().ok_or("Mở trang đăng nhập HTTPS trước.")?;
    let data = fs::read(path).map_err(|_| "Chưa có kho cục bộ. Hãy nhập tệp CSV từ Chrome.")?;
    let plain = protect(&data, false)?;
    let (all, _) = gio::read_csv(&plain)?;
    let rows = all.iter().filter(|r| r.site == site).collect::<Vec<_>>();
    if rows.is_empty() {
        return Err("Không có tài khoản trùng chính xác địa chỉ HTTPS và cổng của trang.");
    }
    let labels = rows
        .iter()
        .map(|r| format!("{}   ·   {}", gio::clean_label(&r.user), site))
        .collect::<Vec<_>>();
    let Some(i) = choose(h, dark, "Tài khoản cho trang này", "person", &labels) else {
        return Ok(None);
    };
    let Some(k) = choose(
        h,
        dark,
        "Sao chép",
        "key",
        &["Sao chép tên đăng nhập".into(), "Sao chép mật khẩu".into()],
    ) else {
        return Ok(None);
    };
    if k == 1
        && !ask(
            h,
            &format!(
                "Sao chép mật khẩu cho {site}?\n\nỨng dụng khác có thể đọc clipboard. Hasaki sẽ thử xóa sau 12 giây nếu nội dung chưa thay đổi."
            ),
        )
    {
        return Ok(None);
    }
    if current() != Some(site) {
        return Err("Trang đã thay đổi. Vui lòng thử lại.");
    }
    copy(
        h,
        if k == 1 {
            &rows[i].secret
        } else {
            &rows[i].user
        },
    )
    .map(Some)
}

#[cfg(test)]
mod tests {
    #[test]
    fn dpapi_roundtrip() {
        let sample = b"dummy local test data";
        let bytes = super::protect(sample, true).unwrap();
        assert_ne!(bytes.as_slice(), sample);
        assert_eq!(super::protect(&bytes, false).unwrap().as_slice(), sample);
    }
}
