//! Hasaki's release channel. No page, extension, or configuration file supplies URLs.
use ring::digest::{SHA256, digest};
use serde_json::Value;
use std::{
    io::{Cursor, Read},
    time::{Duration, Instant},
};

pub mod install;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TAG_PREFIX: &str = "browser-v";
pub const REPO: &str = "khuongtran02052001/hasaki-browser";
pub const MAX_DOWNLOAD: usize = 48 * 1024 * 1024;
pub const MAX_METADATA: usize = 8 * 1024 * 1024;
pub type Result<T> = std::result::Result<T, &'static str>;

const METADATA: &str = "Không đọc được danh sách bản phát hành Hasaki trên GitHub.";
const ASSET: &str = "Bản phát hành Hasaki thiếu gói phù hợp hoặc thiếu SHA-256 hợp lệ.";
const BAD_ZIP: &str = "Gói Hasaki hỏng, sai phiên bản hoặc thiếu tệp Windows x64. Đã hủy cập nhật.";
const TOO_LARGE: &str = "Gói cập nhật vượt giới hạn 48 MiB.";

fn version(text: &str) -> Option<[u32; 3]> {
    let mut fields = text.split('.');
    let mut parts = [0; 3];
    for part in &mut parts {
        let s = fields.next()?;
        if !s.bytes().all(|b| b.is_ascii_digit()) || (s.starts_with('0') && s.len() > 1) {
            return None;
        }
        *part = s.parse().ok()?;
    }
    fields.next().is_none().then_some(parts)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub size: usize,
    sha256: String,
    asset_id: Option<u64>,
    filename: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Arm,
    Intel,
}
impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                Self::Arm
            } else {
                Self::Intel
            }
        } else {
            Self::Windows
        }
    }
    pub fn name(self, v: &str) -> String {
        let suffix = match self {
            Self::Windows => "Windows-x64",
            Self::Arm => "macOS-arm64",
            Self::Intel => "macOS-x86_64",
        };
        format!("Hasaki-{v}-{suffix}.zip")
    }
}
fn download_path(v: &str, name: &str) -> String {
    format!("/{REPO}/releases/download/{TAG_PREFIX}{v}/{name}")
}
impl Release {
    fn from_asset(
        v: &str,
        asset: &Value,
        filename: String,
        body: &str,
        platform: Platform,
    ) -> Result<Self> {
        let url = format!("https://github.com{}", download_path(v, &filename));
        if asset["state"] != "uploaded" || asset["browser_download_url"] != url {
            return Err(ASSET);
        }
        let size = asset["size"].as_u64().filter(|&s| s > 0).ok_or(ASSET)?;
        if size > MAX_DOWNLOAD as u64 {
            return Err(TOO_LARGE);
        }
        let valid = |s: &&str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
        let api = asset["digest"]
            .as_str()
            .map(|s| s.strip_prefix("sha256:").filter(valid).ok_or(ASSET))
            .transpose()?;
        let prefix = format!("SHA-256 ({filename}):");
        let mut notes = body
            .lines()
            .filter_map(|l| l.trim().strip_prefix(&prefix))
            .map(str::trim);
        let note = notes
            .next()
            .map(|n| Some(n).filter(valid).ok_or(ASSET))
            .transpose()?;
        if notes.next().is_some()
            || api
                .zip(note)
                .is_some_and(|(a, b)| !a.eq_ignore_ascii_case(b))
        {
            return Err(ASSET);
        }
        let sha256 = if platform == Platform::Windows {
            api.or(note)
        } else {
            note
        }
        .ok_or(ASSET)?;
        Ok(Self {
            filename,
            version: v.into(),
            size: size as usize,
            sha256: sha256.to_ascii_lowercase(),
            asset_id: asset["id"].as_u64().filter(|&id| id > 0),
        })
    }

    pub fn path(&self) -> String {
        download_path(&self.version, &self.filename)
    }

    pub fn asset_api_path(&self) -> Result<String> {
        let id = self.asset_id.ok_or(ASSET)?;
        Ok(format!("/repos/{REPO}/releases/assets/{id}"))
    }

    pub fn verify(&self, bytes: &[u8]) -> Result<()> {
        if self.size > MAX_DOWNLOAD || self.size != bytes.len() || sha(bytes) != self.sha256 {
            return Err(
                "Kích thước hoặc SHA-256 của gói tải về không khớp với GitHub. Đã hủy cập nhật.",
            );
        }
        Ok(())
    }
}

// GitHub may redirect an authenticated asset fetch. No Authorization header
// accompanies the new request, and the address is never shown or logged.
pub fn asset_redirect(location: &str) -> Result<(String, String)> {
    let url = url::Url::parse(location).map_err(|_| ASSET)?;
    let host = url.host_str().ok_or(ASSET)?;
    if url.scheme() != "https"
        || url.port().is_some()
        || url.password().is_some()
        || !url.username().is_empty()
        || url.fragment().is_some()
        || !matches!(
            host,
            "release-assets.githubusercontent.com"
                | "objects.githubusercontent.com"
                | "github-releases.githubusercontent.com"
        )
    {
        return Err(ASSET);
    }
    Ok((host.to_owned(), url[url::Position::BeforePath..].to_owned()))
}

fn sha(data: &[u8]) -> String {
    digest(&SHA256, data)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// Scan numeric versions because /releases/latest excludes previews
// and publication order may differ from version order.
pub fn latest(get: impl FnMut(&str) -> Result<Vec<u8>>) -> Result<Option<Release>> {
    latest_for(Platform::current(), get)
}
pub fn latest_for(
    platform: Platform,
    mut get: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<Option<Release>> {
    let mut best = version(VERSION).ok_or(METADATA)?;
    let mut selected = Ok(None);
    for page in 1..=17 {
        let mut path = format!("/repos/{REPO}/releases?per_page=30");
        if page > 1 {
            path.push_str(&format!("&page={page}"));
        }
        let bytes = get(&path)?;
        if bytes.len() > MAX_METADATA {
            return Err(METADATA);
        }
        let data: Value = serde_json::from_slice(&bytes).map_err(|_| METADATA)?;
        let rows = data.as_array().ok_or(METADATA)?;
        for row in rows {
            let Some(v) = row["tag_name"]
                .as_str()
                .and_then(|t| t.strip_prefix(TAG_PREFIX))
            else {
                continue;
            };
            let Some(number) = version(v) else { continue };
            if row["draft"] != false || number <= best {
                continue;
            }
            best = number;
            let mut name = platform.name(v);
            if platform == Platform::Windows
                && !row["assets"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|e| e["name"] == name))
            {
                name = format!("Gio-{v}-Windows-x64.zip");
            }
            let mut matches = row["assets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|a| a["name"] == name);
            selected = match (matches.next(), matches.next()) {
                (Some(asset), None) => Release::from_asset(
                    v,
                    asset,
                    name,
                    row["body"].as_str().unwrap_or_default(),
                    platform,
                )
                .map(Some),
                _ => Err(ASSET),
            };
        }
        if rows.len() < 30 {
            return selected;
        }
    }
    Err("Có quá nhiều bản phát hành để kiểm tra đầy đủ. Đã dừng cập nhật.")
}

fn check_pe(data: &[u8], v: &str) -> Result<()> {
    if !data.starts_with(b"MZ") || data.len() < 64 {
        return Err(BAD_ZIP);
    }
    let offset = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
    let pe = data
        .get(offset..)
        .filter(|p| p.len() >= 94)
        .ok_or(BAD_ZIP)?;
    if !pe.starts_with(b"PE\0\0\x64\x86")
        || pe[24..26] != [0x0b, 0x02]
        || pe[23] & 0x20 != 0
        || pe[92..94] != [2, 0]
    {
        return Err(BAD_ZIP);
    }
    let marker = format!(
        r#"<assemblyIdentity version="{v}.0" processorArchitecture="*" name="Gio.Desktop""#
    );
    if !data.windows(marker.len()).any(|w| w == marker.as_bytes()) {
        return Err(BAD_ZIP);
    }
    Ok(())
}

// Never extract archive paths. Read just the expected executable into bounded memory.
fn program(release: &Release, bytes: &[u8]) -> Result<Vec<u8>> {
    release.verify(bytes)?;
    if version(&release.version).ok_or(BAD_ZIP)? <= version(VERSION).ok_or(BAD_ZIP)? {
        return Err(BAD_ZIP);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| BAD_ZIP)?;
    if zip.len() != 1 {
        return Err(BAD_ZIP);
    }
    let file = zip.by_name("gio.exe").map_err(|_| BAD_ZIP)?;
    let size = file.size();
    if !file.is_file() || file.is_symlink() || file.encrypted() || size > 64 * 1024 * 1024 {
        return Err(BAD_ZIP);
    }
    let mut data = Vec::new();
    file.take(size + 1)
        .read_to_end(&mut data)
        .map_err(|_| BAD_ZIP)?;
    if data.len() as u64 != size {
        return Err(BAD_ZIP);
    }
    check_pe(&data, &release.version)?;
    Ok(data)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    Hidden,
    Available,
    Downloading(u8),
}

#[derive(Debug, PartialEq, Eq)]
enum Job {
    Idle,
    Checking(bool),
    Downloading(u8),
}

pub struct Updates {
    job: Job,
    pub available: Option<Release>,
    pub due: Option<Instant>,
}

impl Updates {
    pub fn new(enabled: bool, now: Instant) -> Self {
        Self {
            job: Job::Idle,
            available: None,
            due: enabled.then_some(now + Duration::from_secs(5)),
        }
    }

    pub fn badge(&self) -> Badge {
        match self.job {
            Job::Downloading(p) => Badge::Downloading(p),
            _ if self.available.is_some() => Badge::Available,
            _ => Badge::Hidden,
        }
    }

    pub fn check(&mut self, manual: bool, now: Instant) -> bool {
        if let Job::Checking(show) = &mut self.job {
            *show |= manual;
            return false;
        }
        if self.job != Job::Idle || !self.due.is_some_and(|at| manual || now >= at) {
            return false;
        }
        self.job = Job::Checking(manual);
        self.due = None;
        true
    }

    pub fn checked(&mut self, result: &Result<Option<Release>>, now: Instant) -> bool {
        let Job::Checking(manual) = self.job else {
            return false;
        };
        self.job = Job::Idle;
        // Preserve the previous release across transient network failures.
        if let Ok(release) = result {
            self.available.clone_from(release);
        }
        self.due = Some(now + Duration::from_secs(if result.is_ok() { 6 * 3600 } else { 3600 }));
        manual
    }

    pub fn download(&mut self) -> Option<Release> {
        if self.job != Job::Idle {
            return None;
        }
        let release = self.available.clone()?;
        self.job = Job::Downloading(0);
        self.due = None;
        Some(release)
    }

    pub fn progress(&mut self, percent: u8) {
        if let Job::Downloading(p) = &mut self.job {
            *p = percent.min(100);
        }
    }

    pub fn finished(&mut self, now: Instant) {
        self.job = Job::Idle;
        self.due = Some(now + Duration::from_secs(6 * 3600));
    }
}
