//! One local catalog per profile. Never install in place from the selected directory.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};
pub const LIMIT: u64 = 64 * 1024 * 1024;
const MAX_FILES: usize = 4096;
const INVALID: &str = "Tiện ích không hợp lệ hoặc đường dẫn không an toàn.";
const TOO_BIG: &str = "Tiện ích vượt giới hạn 64 MiB hoặc 4096 mục.";
fn check(ok: bool) -> io::Result<()> {
    ok.then_some(()).ok_or_else(|| io::Error::other(INVALID))
}
fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| (b'a'..=b'p').contains(&c))
}
fn safe(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 512
        && path.split('/').count() <= 32
        && path.split('/').all(|part| {
            let stem = part
                .split('.')
                .next()
                .unwrap_or_default()
                .trim_end()
                .to_ascii_lowercase();
            !part.is_empty()
                && !part.ends_with([' ', '.'])
                && !part.starts_with(' ')
                && !part.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
                && !part.chars().any(char::is_control)
                && !matches!(
                    stem.as_str(),
                    "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
                )
                && !["com", "lpt"].iter().any(|s| {
                    stem.strip_prefix(s).is_some_and(|v| {
                        v.chars().count() == 1
                            && v.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c))
                    })
                })
        })
}
fn metadata(path: &Path) -> io::Result<fs::Metadata> {
    let m = fs::symlink_metadata(path)?;
    check(!m.is_symlink() && (m.is_file() || m.is_dir()))?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        check(m.file_attributes() & 0x400 == 0)?;
    }
    Ok(m)
}
fn read(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let info = metadata(path)?;
    check(info.is_file() && info.len() <= max)?;
    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    check(bytes.len() as u64 <= max)?;
    Ok(bytes)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Local,
    Muse,
    Urban,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Addon {
    #[serde(default)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    urban_sha256: Option<[u8; 32]>,
    pub id: String, // Stable installation directory. Chromium derives a separate ID for keyless packages.
    pub runtime: String,
    pub name: String,
    pub version: String,
    pub popup: Option<String>,
    pub enabled: bool,
}
impl Addon {
    pub fn label(&self) -> &str {
        match self.kind {
            Kind::Local => &self.name,
            Kind::Muse => "Muse extension",
            Kind::Urban => "Urban VPN",
        }
    }
    pub fn path(&self, dir: &Path) -> PathBuf {
        dir.join("extensions").join(&self.id)
    }
    pub fn popup_url(&self) -> Option<String> {
        if !self.enabled || !valid_id(&self.runtime) {
            return None;
        }
        let path = self.popup.as_ref()?;
        if !safe(path) {
            return None;
        }
        let mut url = url::Url::parse(&format!("chrome-extension://{}/", self.runtime)).ok()?;
        url.path_segments_mut()
            .ok()?
            .clear()
            .extend(path.split('/'));
        Some(url.into())
    }
    pub fn validate(&self, dir: &Path) -> io::Result<()> {
        check(valid_id(&self.id))?;
        metadata(&dir.join("extensions"))?;
        let folder = self.path(dir);
        metadata(&folder)?;
        let current = manifest(&folder, self.kind)?;
        if self.kind == Kind::Urban {
            check(self.urban_sha256 == Some(urban_digest(&folder)?))?;
        }
        check(
            current.name == self.name
                && current.version == self.version
                && current.popup == self.popup,
        )
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub dictionary_off: bool,
    pub entries: Vec<Addon>,
}
impl Catalog {
    pub fn enabled(&self) -> impl Iterator<Item = &Addon> {
        self.entries.iter().filter(|a| a.enabled)
    }
    pub fn find(&self, kind: Kind) -> Option<&Addon> {
        self.entries.iter().find(|a| a.kind == kind)
    }
    pub fn load(dir: &Path) -> io::Result<Self> {
        let data = match read(&dir.join("extensions.json"), 1024 * 1024) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            result => result?,
        };
        let list: Self = serde_json::from_slice(&data)?;
        list.validate()?;
        Ok(list)
    }
    fn validate(&self) -> io::Result<()> {
        let mut ids = HashSet::new();
        let mut runtimes = HashSet::new();
        check(self.entries.len() <= 128)?;
        for kind in [Kind::Urban, Kind::Muse] {
            check(self.entries.iter().filter(|a| a.kind == kind).count() <= 1)?;
        }
        for ext in &self.entries {
            check(
                valid_id(&ext.id)
                    && ids.insert(&ext.id)
                    && valid_id(&ext.runtime)
                    && runtimes.insert(&ext.runtime)
                    && ext.popup.as_deref().is_none_or(safe),
            )?;
        }
        Ok(())
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        self.validate()?;
        if self.entries.is_empty() && !self.dictionary_off {
            return match fs::remove_file(dir.join("extensions.json")) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            };
        }
        let bytes = serde_json::to_vec_pretty(self)?;
        check(bytes.len() <= 1024 * 1024)?;
        let tmp = dir.join(format!("extensions-{}.tmp", random_id()?));
        let result = (|| {
            use std::io::Write;
            let mut file = File::create_new(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, dir.join("extensions.json"))
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    /// Called after WebView2 has removed the registration. A locked file leaves
    /// a disabled, retryable entry instead of an untracked directory.
    pub fn uninstall(&mut self, dir: &Path, index: usize) -> io::Result<()> {
        check(index < self.entries.len())?;
        self.entries[index].enabled = false;
        self.save(dir)?;
        discard(dir, &self.entries[index])?;
        let removed = self.entries.remove(index);
        if let Err(e) = self.save(dir) {
            self.entries.insert(index, removed);
            return Err(e);
        }
        Ok(())
    }
}
fn random_id() -> io::Result<String> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| io::Error::other(INVALID))?;
    Ok(bytes.map(|b| (b'a' + b % 16) as char).iter().collect())
}
fn muse_match(pattern: &str) -> bool {
    let Some((host, _)) = pattern
        .strip_prefix("https://")
        .and_then(|s| s.split_once('/'))
    else {
        return false;
    };
    let host = host.strip_prefix("*.").unwrap_or(host);
    host == "muse.ai"
        || host.strip_suffix(".muse.ai").is_some_and(|sub| {
            sub.split('.').all(|part| {
                !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            })
        })
}

fn manifest(folder: &Path, kind: Kind) -> io::Result<Addon> {
    let bytes = read(&folder.join("manifest.json"), 1024 * 1024)?;
    let value: serde_json::Value =
        serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))?;
    let field = |k: &str| {
        value[k]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
            .ok_or_else(|| io::Error::other(INVALID))
    };
    let name = field("name")?;
    let version = field("version")?;
    if kind == Kind::Muse
        && let Some(scripts) = value.get("content_scripts")
        && !scripts.as_array().is_some_and(|scripts| {
            scripts.iter().all(|script| {
                script["matches"].as_array().is_some_and(|patterns| {
                    !patterns.is_empty()
                        && patterns.iter().all(|s| s.as_str().is_some_and(muse_match))
                })
            })
        })
    {
        return Err(io::Error::other(
            "Content script của Muse chỉ được chạy trên HTTPS của muse.ai và các tên miền con.",
        ));
    }
    crate::urban::check_key(&value, kind == Kind::Urban).map_err(io::Error::other)?;
    check(
        matches!(value["manifest_version"].as_u64(), Some(2 | 3))
            && version.split('.').count() <= 4
            && version.split('.').all(|p| {
                !p.is_empty()
                    && p.bytes().all(|c| c.is_ascii_digit())
                    && (p == "0" || !p.starts_with('0'))
                    && p.parse::<u16>().is_ok()
            })
            && version.bytes().any(|b| b > b'0' && b <= b'9'),
    )?;
    let mut popup = None;
    for key in ["action", "browser_action"] {
        if let Some(action) = value.get(key) {
            check(action.is_object())?;
            if let Some(v) = action.get("default_popup") {
                let path = v.as_str().ok_or_else(|| io::Error::other(INVALID))?;
                if !path.is_empty() {
                    check(safe(path) && !path.contains(['#', '%']))?;
                    let mut p = folder.to_owned();
                    for part in path.split('/') {
                        p.push(part);
                        metadata(&p)?;
                    }
                    check(p.is_file())?;
                    popup = Some(path.to_owned());
                }
            }
        }
    }
    Ok(Addon {
        kind,
        urban_sha256: None,
        id: String::new(),
        runtime: String::new(),
        name: name.to_owned(),
        version: version.to_owned(),
        popup,
        enabled: true,
    })
}

struct CopyTree<'a> {
    root: &'a Path,
    names: HashSet<String>,
    left: u64,
}
impl CopyTree<'_> {
    fn target(&mut self, name: &str) -> io::Result<PathBuf> {
        if self.names.len() >= MAX_FILES {
            return Err(io::Error::other(TOO_BIG));
        }
        check(safe(name) && self.names.insert(name.to_lowercase()))?;
        Ok(self.root.join(name))
    }
    fn file(&mut self, target: &Path, size: u64, input: impl Read) -> io::Result<()> {
        if size > self.left {
            return Err(io::Error::other(TOO_BIG));
        }
        fs::create_dir_all(target.parent().unwrap())?;
        let mut out = File::create_new(target)?;
        let n = io::copy(&mut input.take(size + 1), &mut out)?;
        check(n == size)?;
        self.left -= n;
        Ok(())
    }
    fn folder(&mut self, source: &Path, prefix: &str) -> io::Result<()> {
        for item in fs::read_dir(source)? {
            let item = item?;
            let path = item.path();
            let part = item
                .file_name()
                .into_string()
                .map_err(|_| io::Error::other(INVALID))?;
            let name = format!("{prefix}{part}");
            let target = self.target(&name)?;
            let m = metadata(&path)?;
            if m.is_dir() {
                fs::create_dir(&target)?;
                self.folder(&path, &format!("{name}/"))?;
            } else {
                self.file(&target, m.len(), File::open(path)?)?;
            }
        }
        Ok(())
    }
    fn archive(&mut self, source: &Path) -> io::Result<()> {
        check(source.metadata()?.len() <= LIMIT + 8 * 1024 * 1024)?;
        let mut z = zip::ZipArchive::new(File::open(source)?)?;
        if z.len() > MAX_FILES {
            return Err(io::Error::other(TOO_BIG));
        }
        for i in 0..z.len() {
            let mut file = z.by_index(i)?;
            check(
                !file.is_symlink()
                    && file.enclosed_name().is_some()
                    && file
                        .unix_mode()
                        .is_none_or(|mode| matches!(mode & 0o170000, 0 | 0o040000 | 0o100000)),
            )?;
            let name = file.name();
            let target = self.target(name.strip_suffix('/').unwrap_or(name))?;
            if file.is_dir() {
                fs::create_dir_all(&target)?;
            } else {
                self.file(&target, file.size(), &mut file)?;
            }
        }
        Ok(())
    }
}
/// A failed import never publishes a catalog entry or retains a staging folder.
fn stage(dir: &Path, kind: Kind, copy: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<Addon> {
    let root = dir.join("extensions");
    if !root.try_exists()? {
        fs::create_dir(&root)?;
    }
    check(metadata(&root)?.is_dir())?;
    let id = random_id()?;
    let folder = root.join(&id);
    fs::create_dir(&folder)?;
    let result = (|| {
        copy(&folder)?;
        let mut addon = manifest(&folder, kind)?;
        if kind == Kind::Urban {
            addon.urban_sha256 = Some(urban_digest(&folder)?);
        }
        addon.id = id;
        Ok(addon)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&folder);
        let _ = fs::remove_dir(&root); // Only if empty.
    }
    result
}

fn import_local(dir: &Path, source: &Path, kind: Kind) -> io::Result<Addon> {
    let info = metadata(source)?;
    stage(dir, kind, |folder| {
        let mut tree = CopyTree {
            root: folder,
            names: HashSet::new(),
            left: LIMIT,
        };
        if info.is_dir() {
            check(!folder.canonicalize()?.starts_with(source.canonicalize()?))?;
            tree.folder(source, "")
        } else {
            tree.archive(source)
        }
    })
}

pub fn import(dir: &Path, source: &Path) -> io::Result<Addon> {
    import_local(dir, source, Kind::Local)
}

pub fn import_muse(dir: &Path, source: &Path) -> io::Result<Addon> {
    import_local(dir, source, Kind::Muse)
}

pub fn import_urban(dir: &Path, crx: &[u8]) -> io::Result<Addon> {
    stage(dir, Kind::Urban, |folder| {
        crate::urban::extract_into(crx, folder).map_err(io::Error::other)?;
        Ok(())
    })
}

// Check the unpacked, verified files before re-enabling or re-registering Urban.
// WebView2 can add its own _metadata directory, which the signed import excludes.
fn urban_digest(folder: &Path) -> io::Result<[u8; 32]> {
    use ring::digest::{Context, SHA256};
    let mut hash = Context::new(&SHA256);
    let mut remaining = crate::urban::MAX_BYTES;
    let mut count = 0;
    let mut pending = vec![String::new()];
    while let Some(prefix) = pending.pop() {
        let mut names = Vec::new();
        for entry in fs::read_dir(folder.join(&prefix))? {
            count += 1;
            check(count <= MAX_FILES)?;
            let part = entry?
                .file_name()
                .into_string()
                .map_err(|_| io::Error::other(INVALID))?;
            let name = format!("{prefix}{part}");
            check(safe(&name))?;
            names.push(name);
        }
        names.sort_unstable();
        for name in names {
            let path = folder.join(&name);
            if metadata(&path)?.is_dir() {
                if name != "_metadata" {
                    pending.push(format!("{name}/"));
                }
                continue;
            }
            let bytes = read(&path, remaining.min(12 * 1024 * 1024))?;
            remaining -= bytes.len() as u64;
            hash.update(name.as_bytes());
            hash.update(&[0]);
            hash.update(&(bytes.len() as u64).to_le_bytes());
            hash.update(&bytes);
        }
    }
    Ok(hash.finish().as_ref().try_into().unwrap())
}

pub fn discard(dir: &Path, addon: &Addon) -> io::Result<()> {
    check(valid_id(&addon.id))?;
    let root = dir.join("extensions");
    match metadata(&root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => check(result?.is_dir())?,
    }
    match fs::remove_dir_all(addon.path(dir)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        result => result?,
    }
    let _ = fs::remove_dir(root);
    Ok(())
}
