//! Profile paths are derived only from validated identifiers. No command-line
//! fragments from configuration are ever passed through to Chromium.
use std::{
    fs,
    path::{Path, PathBuf},
};
use url::Url;
pub const IP_CHECK: &str = "https://api.ipify.org?format=json";
pub const NAMES: [&str; 1] = ["Default"];
pub const BAD_NAME: &str =
    "Dùng 1–32 chữ cái Latin, chữ số, dấu gạch ngang hoặc gạch dưới. Tên Urban được giữ riêng.";
pub const BAD_PROXY: &str =
    "Nhập http://host:port hoặc socks5://host:port. Không nhập tài khoản, đường dẫn hoặc tham số.";
const BAD_CONFIG: &str = "Thiết lập mạng của hồ sơ bị lỗi. Kiểm tra network.json trước khi mở lại.";
const DUPLICATE: &str = "Tên hồ sơ đã tồn tại.";
const BUSY: &str = "Không thể thay đổi hồ sơ lúc này. Vui lòng thử lại.";

fn valid_label(label: &str) -> bool {
    (1..=32).contains(&label.chars().count())
        && label.trim() == label
        && !label.eq_ignore_ascii_case("urban")
        && label.chars().any(char::is_alphanumeric)
        && label.chars().all(|c| {
            c.is_alphanumeric()
                || matches!(
                    c,
                    ' ' | '-' | '_' | '.' | '\'' | '(' | ')' | '\u{300}'..='\u{36f}'
                )
        })
}

fn read_label(dir: &Path) -> Option<String> {
    let path = dir.join("name");
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 32 * 4 {
        return None;
    }
    fs::read_to_string(path).ok().filter(|s| valid_label(s))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// Stable CLI and lock identifier. Never derive paths from the display label.
    pub name: String,
    display: Option<String>,
    pub color: u32,
    pub dir: PathBuf,
}
impl Profile {
    pub fn open(root: &Path, name: &str) -> Result<Self, &'static str> {
        if name.is_empty()
            || name.len() > 32
            || !name.as_bytes()[0].is_ascii_alphanumeric()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || name.eq_ignore_ascii_case("urban")
        {
            return Err(BAD_NAME);
        }
        let key = name.to_ascii_lowercase();
        let id = NAMES
            .into_iter()
            .find(|n| n.eq_ignore_ascii_case(name))
            .unwrap_or(name);
        let color = match key.as_str() {
            "default" => 0,
            _ => [0x09a98c, 0x458deb, 0xe07391, 0x906bf2]
                [key.bytes().map(usize::from).sum::<usize>() % 4],
        };
        let dir = if key == "default" {
            root.to_owned()
        } else {
            root.join("profiles").join(format!("p-{key}"))
        };
        Ok(Self {
            name: id.to_string(),
            display: read_label(&dir),
            color,
            dir,
        })
    }
    pub fn urban(root: &Path) -> Self {
        Self {
            name: "Urban".into(),
            display: None,
            color: 0x8064dc,
            dir: root.join("urban-profile"),
        }
    }
    pub fn label(&self) -> &str {
        self.display
            .as_deref()
            .unwrap_or(if self.name == "Default" {
                "Mặc định"
            } else {
                &self.name
            })
    }
    // Serialize the uniqueness check and update across all profile windows.
    fn reserve_label(&self, root: &Path, label: &str) -> Result<fs::File, &'static str> {
        if !valid_label(label) {
            return Err("Dùng 1–32 ký tự, gồm chữ hoặc số. Tên Urban được giữ riêng.");
        }
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("profiles.lock"))
            .map_err(|_| BUSY)?;
        lock.try_lock().map_err(|_| BUSY)?;
        let key = label.to_lowercase();
        if (key == "mặc định" && self.name != "Default")
            || Self::list(root).iter().any(|other| {
                !self.name.eq_ignore_ascii_case(&other.name)
                    && (key == other.label().to_lowercase()
                        || label.eq_ignore_ascii_case(&other.name))
            })
        {
            return Err(DUPLICATE);
        }
        Ok(lock)
    }
    pub fn rename(&mut self, root: &Path, label: &str) -> Result<(), &'static str> {
        if self.dir != Self::open(root, &self.name)?.dir
            || !real_folder(&self.dir)
            || (self.name != "Default" && !real_folder(&root.join("profiles")))
        {
            return Err(BUSY);
        }
        let _lease = self.enter(root)?;
        let _reserved = self.reserve_label(root, label)?;
        crate::replace(&self.dir.join("name"), label.as_bytes())
            .map_err(|_| "Không lưu được tên hồ sơ.")?;
        self.display = Some(label.to_owned());
        Ok(())
    }
    pub fn create(root: &Path, name: &str) -> Result<Self, &'static str> {
        let mut profile = Self::open(root, name)?;
        if profile.dir.exists() {
            return Err(DUPLICATE);
        }
        let _reserved = profile.reserve_label(root, name)?;
        let parent = root.join("profiles");
        fs::create_dir_all(&parent).map_err(|_| BUSY)?;
        if !real_folder(&parent) || fs::create_dir(&profile.dir).is_err() {
            return Err("Không tạo được thư mục hồ sơ.");
        }
        if fs::write(profile.dir.join("name"), name).is_err() {
            let _ = fs::remove_dir(&profile.dir);
            return Err("Không lưu được tên hồ sơ.");
        }
        profile.display = Some(name.to_owned());
        Ok(profile)
    }
    // Keep locks outside the deleted tree. Concurrent windows share a read lock.
    fn gate(&self, root: &Path) -> std::io::Result<fs::File> {
        fs::create_dir_all(root)?;
        fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join(format!("profile-{}.lock", self.name.to_ascii_lowercase())))
    }
    pub fn enter(&self, root: &Path) -> Result<Lease, &'static str> {
        let file = self.gate(root).map_err(|_| "Không mở được khóa hồ sơ.")?;
        file.try_lock_shared()
            .map_err(|_| "Hồ sơ đang được thay đổi.")?;
        Ok(Lease(file))
    }
    /// Ensure a named profile cannot alias another profile's catalog or web data.
    /// Called with the profile lease held, before opening the first view.
    pub fn prepare_data(&self, root: &Path) -> Result<(), &'static str> {
        let ensure = |path: &Path| {
            if fs::create_dir_all(path).is_err() || !real_folder(path) {
                return Err("Không mở được thư mục dữ liệu hồ sơ an toàn.");
            }
            Ok(())
        };
        if self.name != "Default" {
            ensure(&root.join("profiles"))?;
        }
        ensure(&self.dir)?;
        let web = self.dir.join("webview");
        match fs::symlink_metadata(&web) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Ok(_) if real_folder(&web) => Ok(()),
            _ => Err("Thư mục dữ liệu web của hồ sơ không hợp lệ."),
        }
    }
    pub fn remove(root: &Path, name: &str) -> Result<(), &'static str> {
        let profile = Self::open(root, name)?;
        if profile.name == "Default"
            || !real_folder(&root.join("profiles"))
            || !real_folder(&profile.dir)
        {
            return Err("Chỉ có thể xóa hồ sơ tự tạo.");
        }
        let lock = profile
            .gate(root)
            .map_err(|_| "Không truy cập được hồ sơ.")?;
        lock.try_lock()
            .map_err(|_| "Hãy đóng mọi cửa sổ đang dùng hồ sơ này trước khi xóa.")?;
        fs::remove_dir_all(&profile.dir)
            .map_err(|_| "Không xóa được hồ sơ. Kiểm tra quyền và các cửa sổ đang mở.")
    }
    pub fn choices(root: &Path) -> Vec<String> {
        Self::list(root).into_iter().map(|p| p.name).collect()
    }
    pub fn list(root: &Path) -> Vec<Self> {
        let mut choices = NAMES.map(|id| Self::open(root, id).unwrap()).to_vec();
        if real_folder(&root.join("profiles"))
            && let Ok(entries) = fs::read_dir(root.join("profiles"))
        {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if let Some(s) = name.to_str().and_then(|s| s.strip_prefix("p-"))
                    && real_folder(&entry.path())
                    && let Ok(mut profile) = Self::open(root, s)
                    && !choices.iter().any(|a| a.name.eq_ignore_ascii_case(s))
                {
                    // Preserve legacy CLI spelling only for a case-only variation.
                    if profile.label().eq_ignore_ascii_case(s) {
                        profile.name = profile.label().to_owned();
                    }
                    choices.push(profile);
                }
            }
        }
        choices[NAMES.len()..].sort_by(|a, b| a.name.cmp(&b.name));
        choices
    }
}

pub struct Lease(fs::File);
impl Lease {
    pub fn exclusive(&self) -> bool {
        if self.0.unlock().is_err() {
            return false;
        }
        if self.0.try_lock().is_ok() {
            return true;
        }
        self.share();
        false
    }
    pub fn share(&self) {
        let _ = self.0.unlock();
        let _ = self.0.lock_shared();
    }
}
fn real_folder(path: &Path) -> bool {
    let Ok(m) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        } // junction or other reparse point
    }
    m.is_dir() && !m.is_symlink()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Dns {
    #[default]
    System,
    Cloudflare,
    AdGuard,
}
impl Dns {
    pub const OPTIONS: [Self; 3] = [Self::System, Self::Cloudflare, Self::AdGuard];
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Hệ thống",
            Self::Cloudflare => "Cloudflare · 1.1.1.1",
            Self::AdGuard => "AdGuard · 94.140.14.14",
        }
    }
    fn endpoint(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::Cloudflare => Some("https://cloudflare-dns.com/dns-query"),
            Self::AdGuard => Some("https://dns.adguard-dns.com/dns-query"),
        }
    }
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Network {
    proxy: Option<String>,
    disabled: Option<String>,
    pub dns: Dns,
}
impl Network {
    pub fn proxy(&self) -> &str {
        self.proxy.as_deref().unwrap_or("")
    }
    pub fn last_proxy(&self) -> &str {
        self.proxy
            .as_deref()
            .or(self.disabled.as_deref())
            .unwrap_or_default()
    }
    pub fn remember_disabled(&mut self, previous: &Self) {
        if self.proxy.is_none() && !previous.last_proxy().is_empty() {
            self.disabled = Some(previous.last_proxy().into());
        }
    }
    pub fn set_proxy(&mut self, s: &str) -> Result<(), &'static str> {
        if s.is_empty() {
            self.proxy = None;
            return Ok(());
        }
        let (scheme, authority) = s.split_once("://").ok_or(BAD_PROXY)?;
        if !matches!(scheme, "http" | "socks5")
            || authority.len() > 255
            || !authority
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-:[]".contains(&c))
        {
            return Err(BAD_PROXY);
        }
        let (host, port) = authority.rsplit_once(':').ok_or(BAD_PROXY)?;
        let port = port
            .parse::<u16>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or(BAD_PROXY)?;
        if host.is_empty() || host.starts_with('-') || host.contains("..") {
            return Err(BAD_PROXY);
        }
        let url = Url::parse(&format!("http://{host}:{port}")).map_err(|_| BAD_PROXY)?;
        let normalized = url.host_str().ok_or(BAD_PROXY)?;
        if !host.eq_ignore_ascii_case(normalized) {
            return Err(BAD_PROXY);
        }
        self.disabled = None;
        self.proxy = Some(format!("{scheme}://{normalized}:{port}"));
        Ok(())
    }
    pub fn quick(mode: &str, input: &str, dns: Dns) -> Result<Self, &'static str> {
        let mut result = Self {
            dns,
            ..Self::default()
        };
        if !mode.is_empty() {
            let addr = input.trim();
            let endpoint = if addr.contains("://") {
                addr.to_string()
            } else {
                format!("{mode}://{addr}")
            };
            result.set_proxy(&endpoint)?;
        }
        Ok(result)
    }
    pub fn browser_args(&self) -> String {
        let mut flags = vec!["--disable-background-networking --disable-sync --disable-default-apps --disable-domain-reliability --no-first-run --disk-cache-size=104857600".to_string()];
        if std::env::args().any(|a| a == "--process-per-site") {
            flags.push("--process-per-site".into());
        }
        let network = self.flags();
        if !network.is_empty() {
            flags.push(network);
        }
        flags.join(" ")
    }
    pub fn flags(&self) -> String {
        let mut flags = Vec::new();
        if let Some(proxy) = &self.proxy {
            flags.push(format!("--proxy-server={proxy}"));
        }
        if let Some(endpoint) = self.dns.endpoint() {
            flags
                .push("--enable-features=EncryptedClientHello,UseDnsHttpsSvcb,DnsOverHttps".into());
            flags.push("--dns-over-https-mode=secure".into());
            flags.push(format!("--dns-over-https-templates={endpoint}"));
        }
        flags.join(" ")
    }
    pub fn load(dir: &Path) -> Result<Self, &'static str> {
        let data = match fs::read(dir.join("network.json")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Ok(b) if b.len() < 1024 => b,
            _ => return Err(BAD_CONFIG),
        };
        let obj: serde_json::Value = serde_json::from_slice(&data).map_err(|_| BAD_CONFIG)?;
        let dns = match obj["dns"].as_str() {
            Some("system") => Dns::System,
            Some("cloudflare") => Dns::Cloudflare,
            Some("adguard") => Dns::AdGuard,
            _ => return Err(BAD_CONFIG),
        };
        let mut result = Self {
            dns,
            ..Self::default()
        };
        if let Some(text) = obj["disabled"].as_str() {
            result.set_proxy(text)?;
            result.disabled = result.proxy.take();
        }
        result.set_proxy(obj["proxy"].as_str().ok_or(BAD_CONFIG)?)?;
        Ok(result)
    }
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let dns = match self.dns {
            Dns::System => "system",
            Dns::Cloudflare => "cloudflare",
            Dns::AdGuard => "adguard",
        };
        crate::replace(
            &dir.join("network.json"),
            serde_json::json!({"proxy":self.proxy(),"dns":dns,"disabled":self.disabled})
                .to_string()
                .as_bytes(),
        )
    }
}
