//! Only the signed Urban VPN package is accepted. Nothing is fetched on startup.
//! Container format: chromium/src/components/crx_file/crx3.proto.
use base64::Engine;
use ring::{digest, signature};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Read},
    path::Path,
};

pub const ID: &str = "eppiocemhmnlbhjplcgkofciiegomcon";
pub const PANEL: &str = "chrome-extension://eppiocemhmnlbhjplcgkofciiegomcon/popup/index.html";
pub const MAX_DOWNLOAD: usize = 24 * 1024 * 1024;
pub(crate) const MAX_BYTES: u64 = 80 * 1024 * 1024;
const STORE: &[u8; 294] = include_bytes!("../assets/keys/webstore.der");
const URBAN: &[u8; 294] = include_bytes!("../assets/keys/urban.der");
const BAD: &str = "Tệp CRX3 hoặc chữ ký không hợp lệ. Hasaki đã hủy cài đặt.";
const FORMAT: &str = "Cấu trúc hoặc quyền Urban đã đổi. Cần kiểm tra lại trước khi cài.";
const IO: &str = "Không thể ghi Urban vào hồ sơ này.";
type Check<T> = Result<T, &'static str>;

// CRX3 uses only length-delimited fields here. Reject overflow and noncanonical headers.
fn varint(b: &mut &[u8]) -> Check<usize> {
    let mut n = 0usize;
    for shift in (0..28).step_by(7) {
        let (&v, more) = b.split_first().ok_or(BAD)?;
        *b = more;
        n |= usize::from(v & 127) << shift;
        if v & 128 == 0 {
            if v == 0 && shift > 0 {
                return Err(BAD);
            }
            return Ok(n);
        }
    }
    Err(BAD)
}
fn fields(mut b: &[u8]) -> Check<Vec<(usize, &[u8])>> {
    let mut out = vec![];
    while !b.is_empty() {
        let tag = varint(&mut b)?;
        if tag < 10 || tag % 8 != 2 || out.len() >= 16 {
            return Err(BAD);
        }
        let len = varint(&mut b)?;
        let (chunk, rest) = b.split_at_checked(len).ok_or(BAD)?;
        out.push((tag / 8, chunk));
        b = rest;
    }
    Ok(out)
}
fn field<'a>(f: &[(usize, &'a [u8])], tag: usize) -> Check<&'a [u8]> {
    let mut matches = f.iter().filter(|(n, _)| *n == tag);
    let x = matches.next().ok_or(BAD)?.1;
    if matches.next().is_some() {
        return Err(BAD);
    }
    Ok(x)
}
fn signed_zip(crx: &[u8]) -> Check<&[u8]> {
    if crx.len() < 12 || crx.len() > MAX_DOWNLOAD || &crx[..8] != b"Cr24\x03\0\0\0" {
        return Err(BAD);
    }
    let n = u32::from_le_bytes(crx[8..12].try_into().map_err(|_| BAD)?) as usize;
    if n > 65536 {
        return Err(BAD);
    }
    let (header, archive) = crx[12..].split_at_checked(n).ok_or(BAD)?;
    if !archive.starts_with(b"PK\x03\x04") {
        return Err(BAD);
    }
    let hdr = fields(header)?;
    let signed = field(&hdr, 10000)?;
    let expected = digest::digest(&digest::SHA256, URBAN);
    if field(&fields(signed)?, 1)? != &expected.as_ref()[..16] {
        return Err(BAD);
    }
    let mut msg = Vec::with_capacity(20 + signed.len() + archive.len());
    msg.extend_from_slice(b"CRX3 SignedData\0");
    msg.extend_from_slice(&(signed.len() as u32).to_le_bytes());
    msg.extend_from_slice(signed);
    msg.extend_from_slice(archive);
    let mut urban = false;
    let mut store = false;
    for &(_, raw) in hdr.iter().filter(|v| v.0 == 2) {
        let proof = fields(raw)?;
        let key = field(&proof, 1)?;
        let ok = if key == URBAN {
            &mut urban
        } else if key == STORE {
            &mut store
        } else {
            continue;
        };
        // Both fixed SPKI constants contain an RSA PKCS#1 key at offset 24.
        signature::UnparsedPublicKey::new(&signature::RSA_PKCS1_2048_8192_SHA256, &key[24..])
            .verify(&msg, field(&proof, 2)?)
            .map_err(|_| BAD)?;
        *ok = true;
    }
    if !(urban && store) {
        return Err(BAD);
    }
    Ok(archive)
}
fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 180
        && s.split('/').all(|part| {
            let name = part
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !part.starts_with(' ')
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"@-_.() ".contains(&c))
                && !matches!(name.as_str(), "aux" | "con" | "nul" | "prn")
                && !(name.len() == 4
                    && (name.starts_with("com") || name.starts_with("lpt"))
                    && name.as_bytes()[3].is_ascii_digit())
        })
}
fn allowed(v: &Value, names: &[&str]) -> bool {
    v.is_null()
        || v.as_array().is_some_and(|a| {
            a.iter()
                .all(|item| item.as_str().is_some_and(|n| names.contains(&n)))
        })
}
fn manifest(data: &[u8]) -> Check<(Vec<u8>, String)> {
    let mut m: Value = serde_json::from_slice(data).map_err(|_| FORMAT)?;
    let ver = m["version"].as_str().ok_or(FORMAT)?.to_string();
    let nums = ver
        .split('.')
        .map(|x| x.parse::<u16>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| FORMAT)?;
    if !(3..=4).contains(&nums.len())
        || nums[0] != 5
        || nums[1] < 16
        || m["manifest_version"] != 3
        || m["action"]["default_popup"] != "popup/index.html"
        || m["homepage_url"] != "https://www.urban-vpn.com/"
        || !allowed(
            &m["permissions"],
            &[
                "webRequestAuthProvider",
                "offscreen",
                "alarms",
                "management",
                "proxy",
                "scripting",
                "storage",
                "tabs",
                "webNavigation",
                "webRequest",
            ],
        )
        || !m["permissions"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "proxy"))
        || !allowed(&m["optional_permissions"], &["privacy"])
        || !allowed(
            &m["host_permissions"],
            &["<all_urls>", "https://*.bugsnag.com/*"],
        )
        || !m["optional_host_permissions"].is_null()
    {
        return Err(FORMAT);
    }
    // WebView2 takes an unpacked folder. Keep the original extension ID without changing code.
    m["key"] = Value::String(base64::engine::general_purpose::STANDARD.encode(URBAN));
    m.as_object_mut().ok_or(FORMAT)?.remove("update_url");
    Ok((serde_json::to_vec(&m).map_err(|_| FORMAT)?, ver))
}
/// Reserve the signed provider's key for the verified CRX installer.
pub(crate) fn check_key(value: &Value, urban: bool) -> Check<()> {
    let matches = value["key"].as_str().is_some_and(|key| {
        let key: String = key.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        base64::engine::general_purpose::STANDARD
            .decode(key)
            .is_ok_and(|bytes| bytes == URBAN)
    });
    if matches != urban {
        return Err("Chỉ cài Urban VPN bằng gói có chữ ký từ Chrome Web Store.");
    }
    if urban {
        manifest(&serde_json::to_vec(value).map_err(|_| FORMAT)?)?;
    }
    Ok(())
}

/// Verify before opening ZIP. Never extract over an existing directory.
pub fn extract(crx: &[u8], dest: &Path) -> Check<String> {
    let zip = signed_zip(crx)?;
    fs::create_dir(dest).map_err(|_| IO)?;
    unpack(zip, dest).inspect_err(|_| {
        let _ = fs::remove_dir_all(dest);
    })
}

pub(crate) fn extract_into(crx: &[u8], dest: &Path) -> Check<String> {
    unpack(signed_zip(crx)?, dest)
}

fn unpack(zip: &[u8], dest: &Path) -> Check<String> {
    let mut ar = zip::ZipArchive::new(Cursor::new(zip)).map_err(|_| FORMAT)?;
    if ar.len() > 1400 {
        return Err(FORMAT);
    }
    let mut names = HashSet::new();
    let mut remaining = MAX_BYTES;
    let mut version = None;
    for i in 0..ar.len() {
        let item = ar.by_index(i).map_err(|_| FORMAT)?;
        let name = item.name().trim_end_matches('/').to_string();
        if item.is_symlink() || !safe_name(&name) || !names.insert(name.to_ascii_lowercase()) {
            return Err(FORMAT);
        }
        if item.is_dir() || name.starts_with("_metadata/") {
            continue;
        }
        let size = item.size();
        if size > 12 * 1024 * 1024 || size > remaining {
            return Err(FORMAT);
        }
        remaining -= size;
        let path = dest.join(&name);
        fs::create_dir_all(path.parent().ok_or(IO)?).map_err(|_| IO)?;
        let mut data = vec![];
        item.take(size + 1)
            .read_to_end(&mut data)
            .map_err(|_| FORMAT)?;
        if data.len() as u64 != size {
            return Err(FORMAT);
        }
        if name == "manifest.json" {
            let (patched, v) = manifest(&data)?;
            data = patched;
            version = Some(v);
        }
        fs::write(path, data).map_err(|_| IO)?;
    }
    if !dest.join("popup/index.html").is_file() || !dest.join("service-worker/index.js").is_file() {
        return Err(FORMAT);
    }
    version.ok_or(FORMAT)
}

// Only used to clean up pre-1.1.2 installations, with explicit consent in Default.
fn lock(root: &Path) -> Check<fs::File> {
    let f = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("urban.lock"))
        .map_err(|_| IO)?;
    f.try_lock().map_err(|_|"Cửa sổ Urban hoặc trình cài đặt đang hoạt động. Đóng cửa sổ Urban trước khi thay đổi tiện ích.")?;
    Ok(f)
}
pub fn uninstall_legacy(root: &Path) -> Check<()> {
    let _lock = lock(root)?;
    let crx = root.join("urban.crx");
    if crx.exists() {
        fs::remove_file(&crx).map_err(|_| IO)?
    }
    for name in [
        "urban-addon",
        "urban-next",
        "urban-previous",
        "urban-profile",
    ] {
        let path = root.join(name);
        if path.exists() {
            fs::remove_dir_all(path).map_err(|_|"Đã ngừng nạp Urban. WebView2 còn giữ tệp. Đóng các cửa sổ Urban rồi chạy lại lệnh dọn dữ liệu.")?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_invalid_crx() {
        for bad in [
            b"".as_slice(),
            b"Cr24\x03\0\0\0\xff\xff\xff\xff",
            b"Cr24\x03\0\0\0\0\0\0\0PK\x03\x04",
        ] {
            assert!(signed_zip(bad).is_err());
        }
    }
    #[test]
    fn reject_malformed_length() {
        assert!(fields(&[10, 255, 255, 255, 255, 255]).is_err());
        assert!(fields(&[10, 7, 0]).is_err());
        assert!(field(&[(1, b"a"), (1, b"b")], 1).is_err());
    }
    #[test]
    fn extraction_paths() {
        for bad in [
            "../bad",
            "/abc",
            "x/../y",
            "./a",
            "a//b",
            "C:/f",
            "a\\b",
            "a/nul.txt",
            "con",
            "a. ",
            "x:y",
            "lpt1",
        ] {
            assert!(!safe_name(bad), "{bad}")
        }
        assert!(safe_name("_locales/en/messages.json"));
    }
    #[test]
    fn reject_new_permissions() {
        let mut m = serde_json::json!({"manifest_version":3,"action":{"default_popup":"popup/index.html"},
            "version":"5.16.0","permissions":["proxy"],"homepage_url":"https://www.urban-vpn.com/"});
        assert!(manifest(m.to_string().as_bytes()).is_ok());
        m["permissions"] = serde_json::json!(["proxy", "cookies"]);
        assert!(manifest(m.to_string().as_bytes()).is_err());
    }
    #[test]
    fn extension_id_matches_signer() {
        let hash = digest::digest(&digest::SHA256, URBAN);
        let id: String = hash.as_ref()[..16]
            .iter()
            .flat_map(|&b| [b >> 4, b & 15])
            .map(|b| (b'a' + b) as char)
            .collect();
        assert_eq!(id, ID);
        assert!(PANEL.starts_with(&format!("chrome-extension://{ID}/")));
    }
    #[test]
    fn locks_and_cleanup() {
        let root = std::env::temp_dir().join(format!("gio-lock-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let _lock = lock(&root).unwrap();
        fs::write(root.join("unrelated"), "preserve").unwrap();
        fs::write(root.join("urban.crx"), "dummy").unwrap();
        assert!(uninstall_legacy(&root).is_err());
        drop(_lock);
        uninstall_legacy(&root).unwrap();
        assert!(!root.join("urban.crx").exists());
        assert!(root.join("unrelated").exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod lifecycle {
    #[test]
    fn empty_profile_does_not_install() {
        let root = std::env::temp_dir().join(format!("gio-missing-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        assert!(crate::addons::import_urban(&root, b"not a signed file").is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        std::fs::remove_dir(root).unwrap();
    }
}

pub const WINDOWS_APP: &str = "https://www.urban-vpn.com/free-products/free-windows-vpn/";
/// The ID is supplied only by the AddBrowserExtension callback for our verified package.
pub fn panel_url(id: &str) -> Option<String> {
    (id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)))
        .then(|| format!("chrome-extension://{id}/popup/index.html"))
}
pub fn panel_navigation(expected: &str, url: &str) -> bool {
    !expected.is_empty() && url.split(['?', '#']).next() == Some(expected)
}
