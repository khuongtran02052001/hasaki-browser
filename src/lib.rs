//! Pure policy and storage utilities shared with the headless tests.
use std::{fs, path::Path, time::SystemTime};
use url::Url;
use zeroize::Zeroizing;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub ts: u64,
    pub url: String,
    pub title: String,
}
pub fn load(path: &Path) -> Vec<Entry> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            let ts = p.next()?.parse().ok()?;
            let url = p.next()?;
            if !permitted(url) {
                return None;
            }
            Some(Entry {
                ts,
                url: url.into(),
                title: p.next().unwrap_or("").into(),
            })
        })
        .collect()
}
pub fn replace(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}
pub fn save(path: &Path, rows: &[Entry]) {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let body: String = rows
        .iter()
        .map(|e| format!("{}\t{}\t{}\n", e.ts, clean(&e.url), clean(&e.title)))
        .collect();
    let _ = replace(path, body.as_bytes());
}

fn web(s: &str) -> Option<Url> {
    if s.len() > 16384 || s.chars().any(|c| c.is_control() || c == '\\') {
        return None;
    }
    let u = Url::parse(s).ok()?;
    (matches!(u.scheme(), "http" | "https")
        && u.has_host()
        && u.username().is_empty()
        && u.password().is_none())
    .then_some(u)
}
pub fn permitted(s: &str) -> bool {
    web(s).is_some()
}
pub fn to_url(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.chars().any(char::is_control) || s.len() > 8192 {
        return None;
    }
    if s.contains("://") {
        return web(s).map(Into::into);
    }
    if !s.contains(char::is_whitespace) {
        let host = s.split(['/', '?', '#']).next()?;
        let local = host
            .split(':')
            .next()
            .is_some_and(|h| matches!(h, "localhost" | "127.0.0.1"))
            || host.starts_with("[::1]");
        if local || host.contains('.') || host.starts_with('[') {
            let scheme = if local { "http" } else { "https" };
            return web(&format!("{scheme}://{s}")).map(Into::into);
        }
        if host.contains(':') {
            return None;
        }
    }
    let mut u = Url::parse("https://www.google.com/search").ok()?;
    u.query_pairs_mut().append_pair("q", s);
    Some(u.into())
}
pub fn origin(s: &str) -> Option<String> {
    let u = web(s)?;
    (u.scheme() == "https").then(|| u.origin().ascii_serialization())
}
pub fn private_page(s: &str) -> bool {
    web(s).is_none_or(|u| {
        if figma::is_callback(&u) {
            return true;
        }
        matches!(
            u.host_str().map(|host| host.trim_end_matches('.')),
            Some(
                "translate.google.com"
                    | "passwords.google.com"
                    | "accounts.google.com"
                    | "vault.bitwarden.com"
                    | "vault.bitwarden.eu"
            )
        )
    })
}
pub fn clean_label(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(120)
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub id: u64,
    pub inactive_secs: u64,
    pub live: bool,
    pub protected: bool,
}
/// Return the oldest eligible IDs first. Limits are soft. Protected pages always win.
pub fn candidates(pages: &[Page], active: u64, limit: usize, force: bool) -> Vec<u64> {
    if limit == 0 && !force {
        return vec![];
    }
    let mut over = pages
        .iter()
        .filter(|p| p.live)
        .count()
        .saturating_sub(limit);
    let idle = match limit {
        1 => 45,
        2 => 90,
        3 => 180,
        _ => 600,
    };
    let mut eligible = pages
        .iter()
        .filter(|p| p.live && p.id != active && !p.protected && (force || p.inactive_secs >= 5))
        .collect::<Vec<_>>();
    eligible.sort_by_key(|p| std::cmp::Reverse(p.inactive_secs));
    eligible
        .into_iter()
        .filter_map(|p| {
            if force || over > 0 || p.inactive_secs >= idle {
                over = over.saturating_sub(1);
                Some(p.id)
            } else {
                None
            }
        })
        .collect()
}

pub struct Account {
    pub site: String,
    pub user: Zeroizing<String>,
    pub secret: Zeroizing<String>,
}
/// Reads only the explicit export format. No Chrome profile or browser database access.
pub fn read_csv(bytes: &[u8]) -> Result<(Vec<Account>, usize), &'static str> {
    let mut r = csv::ReaderBuilder::new().from_reader(bytes);
    let header = r
        .headers()
        .map_err(|_| "Không đọc được tiêu đề CSV.")?
        .clone();
    let col = |name: &str| {
        header
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case(name))
            .ok_or("Cần 3 cột url, username và password.")
    };
    let (a, b, c) = (col("url")?, col("username")?, col("password")?);
    let mut out: Vec<Account> = Vec::new();
    let mut skipped = 0;
    for row in r.records() {
        let row = row.map_err(|_| "Dòng CSV sai định dạng. Kho cũ được giữ nguyên.")?;
        let Some(site) = origin(&row[a]) else {
            skipped += 1;
            continue;
        };
        if row[c].is_empty() || row[c].contains('\0') || row[b].contains('\0') {
            skipped += 1;
            continue;
        }
        out.push(Account {
            site,
            user: Zeroizing::new(row[b].into()),
            secret: Zeroizing::new(row[c].into()),
        });
        if out.len() > 20000 {
            return Err("Tối đa 20.000 tài khoản.");
        }
    }
    if out.is_empty() {
        return Err("Không có mật khẩu hợp lệ cho trang HTTPS.");
    }
    Ok((out, skipped))
}

pub mod addons;
pub mod urban;

pub const AUTO: usize = 99;
/// Hysteresis prevents flapping around the available-memory thresholds.
pub fn auto_limit(load: u32, free_mib: u64, previous: usize) -> usize {
    if load >= 90 || free_mib < 900 || (previous == 1 && (load >= 84 || free_mib < 1280)) {
        1
    } else if load >= 76 || free_mib < 2048 || (previous <= 2 && (load >= 70 || free_mib < 2600)) {
        2
    } else {
        3
    }
}
pub fn http_origin(s: &str) -> Option<String> {
    let u = web(s)?;
    if u.scheme() != "http" || matches!(u.host_str(), Some("localhost" | "[::1]" | "127.0.0.1")) {
        None
    } else {
        Some(u.origin().ascii_serialization())
    }
}
pub fn history_url(s: &str) -> Option<String> {
    if private_page(s) {
        return None;
    }
    let mut u = web(s)?;
    if u.scheme() != "https" || sensitive_path(&u) {
        return None;
    }
    u.set_query(None);
    u.set_fragment(None);
    Some(u.into())
}
fn sensitive_path(u: &Url) -> bool {
    u.path().len() > 360
        || u.path().contains('%')
        || [
            "password", "verify", "reset", "token", "checkout", "oauth", "callback", "login",
            "auth", "signin", "payment", "recover", "session", "invite",
        ]
        .iter()
        .any(|v| u.path().to_lowercase().contains(v))
        || u.path().split('/').any(|p| p.len() > 48)
}
pub fn queue_url(input: &str, known: impl Iterator<Item = impl AsRef<str>>) -> Option<String> {
    let url = to_url(input)?;
    if private_page(&url) || known.into_iter().any(|e| e.as_ref() == url) {
        None
    } else {
        Some(url)
    }
}

/// The same decision is used by the window X, keyboard, tab menu and pointer.
pub fn close_prompt(tabs: usize, whole_window: bool) -> Option<String> {
    match tabs {
        0 => None,
        1 => Some("Đóng tab cuối cùng và thoát Hasaki?\n\nNội dung chưa lưu có thể mất.".into()),
        n if whole_window => Some(format!(
            "Đóng cửa sổ Hasaki và cả {n} tab?\n\nNội dung chưa lưu có thể mất."
        )),
        _ => None,
    }
}
pub mod scene;

pub mod measure;

/// WebView2 persists unpacked extensions by profile and directory. Keep the
/// original path in upgraded Urban profiles to avoid running two content scripts.
pub fn dictionary_root<'a>(root: &'a Path, profile: &'a Path) -> &'a Path {
    if profile != root && profile.join("GioTranslate3").is_dir() {
        profile
    } else {
        root
    }
}

pub mod figma;
pub mod filtering;
pub mod profile;
pub mod radar;
pub mod session;
pub mod suggest;
pub mod switcher;
pub mod theme;
pub mod update;

#[path = "macos/policy.rs"]
pub mod apple_policy;
#[path = "dock/data.rs"]
pub mod dock_data;
