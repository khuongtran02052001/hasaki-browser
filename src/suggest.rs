//! Local-only omnibox. Keep the navigation target separate from the abbreviated label.
use crate::{Entry, clean_label, history_url, web};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use url::Url;
use zeroize::Zeroizing;

pub const LIMIT: usize = 10;
const MAX_RECENT: usize = 300;
pub const HOME_LIMIT: usize = 4;
const SITES: &[(&str, &str)] = &[
    ("github.com", "GitHub"),
    ("gmail.com", "Gmail"),
    ("google.com", "Google"),
    ("youtube.com", "YouTube"),
    ("facebook.com", "Facebook"),
    ("wikipedia.org", "Wikipedia"),
    ("stackoverflow.com", "Stack Overflow"),
    ("developer.mozilla.org", "MDN Web Docs"),
    ("docs.rs", "Docs.rs"),
    ("rust-lang.org", "Rust"),
    ("gitlab.com", "GitLab"),
    ("microsoft.com", "Microsoft"),
    ("reddit.com", "Reddit"),
    ("vnexpress.net", "VnExpress"),
];

#[derive(Serialize, Deserialize)]
struct Visit {
    url: String,
    title: String,
    last_visited_ts: u64,
    hit_count: u32,
}

/// Newest first, including when several navigations finish in the same second.
#[derive(Default, Serialize)]
#[serde(transparent)]
pub struct Recent(Vec<Visit>);

pub struct Completion {
    pub display: String,
    pub url: String,
}

impl Recent {
    /// Match a literal URL prefix only. Never inline a search, title match or built-in site.
    pub fn inline(&self, typed: &str, history: &[Entry], marks: &[Entry]) -> Option<Completion> {
        if typed.is_empty() || typed.chars().any(char::is_whitespace) {
            return None;
        }
        self.0
            .iter()
            .map(|v| &v.url)
            .chain(history.iter().rev().map(|e| &e.url))
            .chain(marks.iter().rev().map(|e| &e.url))
            .find_map(|url| {
                let bare = url
                    .strip_prefix("https://")
                    .or_else(|| url.strip_prefix("http://"))?;
                let display = [bare, url.as_str()].into_iter().find(|s| {
                    s.len() > typed.len()
                        && s.get(..typed.len())
                            .is_some_and(|p| p.eq_ignore_ascii_case(typed))
                })?;
                let parsed = web(url)?;
                if crate::private_page(url)
                    || crate::sensitive_path(&parsed)
                    || parsed.query().is_some()
                    || parsed.fragment().is_some()
                    || display.encode_utf16().count() > 16384
                {
                    return None;
                }
                // A path may be case sensitive. Preserve both the input and the exact destination.
                let path_at = display.len().saturating_sub(parsed.path().len());
                if typed.len() > path_at
                    && typed.get(path_at..) != display.get(path_at..typed.len())
                {
                    return None;
                }
                Some(Completion {
                    display: format!("{typed}{}", &display[typed.len()..]),
                    url: url.clone(),
                })
            })
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn suggest(&self, raw: &str, history: &[Entry], marks: &[Entry]) -> Vec<Suggestion> {
        ranked(raw, &self.0, history, marks)
    }

    fn record(&mut self, url: String, title: String, ts: u64) {
        let mut visit = self
            .0
            .iter()
            .position(|v| v.url == url)
            .map(|i| self.0.remove(i))
            .unwrap_or(Visit {
                url,
                title: String::new(),
                last_visited_ts: 0,
                hit_count: 0,
            });
        if !title.is_empty() {
            visit.title = title;
        }
        visit.last_visited_ts = ts;
        visit.hit_count = visit.hit_count.saturating_add(1);
        self.0.insert(0, visit);
        self.0.truncate(MAX_RECENT);
    }
}

#[cfg(windows)]
type Protect = fn(&[u8], bool) -> io::Result<Zeroizing<Vec<u8>>>;

/// Short-lived handle. Only the active operation holds decrypted profile data.
pub struct RecentFile {
    path: PathBuf,
    #[cfg(windows)]
    protect: Protect,
}

impl RecentFile {
    pub fn new(dir: &Path, #[cfg(windows)] protect: Protect) -> Self {
        Self {
            path: dir.join(if cfg!(windows) {
                "recent.dpapi"
            } else {
                "recent.json"
            }),
            #[cfg(windows)]
            protect,
        }
    }

    pub fn exists(&self) -> bool {
        self.path.is_file()
    }

    /// The new tab shows visit order, independent of omnibox frequency scores.
    /// Keep just the four visible labels and filtered targets while it is open.
    pub fn home_links(&self) -> Vec<(String, String)> {
        self.load()
            .unwrap_or_default()
            .0
            .into_iter()
            .take(HOME_LIMIT)
            .map(|visit| {
                let title = clean_label(visit.title.trim());
                let label = if title.is_empty() {
                    let address = visit
                        .url
                        .trim_start_matches("https://")
                        .trim_end_matches('/');
                    clean_label(address.strip_prefix("www.").unwrap_or(address))
                } else {
                    title
                };
                (label, visit.url)
            })
            .collect()
    }

    pub fn load(&self) -> io::Result<Recent> {
        match fs::symlink_metadata(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Recent::default()),
            Err(e) => return Err(e),
            Ok(m) if !m.is_file() || m.len() > 1024 * 1024 => {
                return Err(io::ErrorKind::InvalidData.into());
            }
            _ => {}
        }
        let bytes = Zeroizing::new(fs::read(&self.path)?);
        #[cfg(windows)]
        let bytes = (self.protect)(&bytes, false)?;
        let mut recent = Recent(serde_json::from_slice(&bytes)?);
        recent.0.truncate(MAX_RECENT);
        recent
            .0
            .retain(|v| v.hit_count > 0 && history_url(&v.url).as_ref() == Some(&v.url));
        Ok(recent)
    }

    // Several windows may hold a shared lease on the same profile. Serialize
    // each read-modify-write with clear so old snapshots cannot resurrect URLs.
    pub fn lock(&self) -> io::Result<fs::File> {
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path.with_extension("lock"))?;
        file.lock()?;
        Ok(file)
    }

    fn save(&self, recent: &Recent) -> io::Result<()> {
        let bytes = Zeroizing::new(serde_json::to_vec(recent)?);
        #[cfg(windows)]
        let bytes = (self.protect)(&bytes, true)?;
        let tmp = self.path.with_extension("tmp");
        remove_if_present(&tmp)?;
        let mut options = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let result = options
            .write(true)
            .create_new(true)
            .open(&tmp)
            .and_then(|mut file| file.write_all(&bytes))
            .and_then(|_| fs::rename(&tmp, &self.path));
        if result.is_err() {
            let _ = remove_if_present(&tmp);
        }
        result
    }

    /// Keep a typed destination on redirect. Query or fragment changes alone
    /// should not cause a second hit for the same filtered URL.
    pub fn navigation(&self, submitted: Option<&str>, raw: &str, title: &str) -> io::Result<()> {
        let url = history_url(raw);
        let typed = submitted
            .and_then(history_url)
            .filter(|s| Some(s) != url.as_ref());
        if typed.is_none() && url.is_none() {
            return Ok(());
        }
        let _lock = self.lock()?;
        let mut recent = self.load()?;
        let now = crate::now();
        if let Some(typed) = typed {
            recent.record(typed, String::new(), now);
        }
        if let Some(url) = url {
            recent.record(url, recent_title(raw, title), now);
        }
        self.save(&recent)
    }

    /// Late document titles must neither count a second hit nor re-add a cleared URL.
    pub fn update_title(&self, raw: &str, title: &str) -> io::Result<()> {
        let title = recent_title(raw, title);
        if title.is_empty() || !self.exists() {
            return Ok(());
        }
        let Some(url) = history_url(raw) else {
            return Ok(());
        };
        let _lock = self.lock()?;
        let mut recent = self.load()?;
        if let Some(v) = recent
            .0
            .iter_mut()
            .find(|v| v.url == url && v.title != title)
        {
            v.title = title;
            self.save(&recent)?;
        }
        Ok(())
    }

    pub fn clear(&self) -> io::Result<()> {
        let _lock = self.lock()?;
        remove_if_present(&self.path)?;
        remove_if_present(&self.path.with_extension("tmp"))?;
        // An empty marker invalidates session history in other windows of
        // this same profile without an idle watcher or a copy of the URL list.
        let marker = self.path.with_extension("cleared");
        remove_if_present(&marker)?;
        fs::File::create_new(marker)?;
        Ok(())
    }

    pub fn cleared_at(&self) -> Option<std::time::SystemTime> {
        fs::symlink_metadata(self.path.with_extension("cleared"))
            .ok()?
            .modified()
            .ok()
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn recent_title(raw: &str, title: &str) -> String {
    // Search results and browser-generated fallback titles can echo stripped data.
    if raw.contains(['?', '#']) || title.contains("://") {
        String::new()
    } else {
        clean_label(title.trim())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub title: String,
    pub label: String,
    pub url: String,
    pub search: bool,
}
fn row(title: &str, u: Url) -> Suggestion {
    let host = u.host_str().unwrap_or_default();
    let title = clean_label(if title.is_empty() { host } else { title });
    let label = clean_label(if u.scheme() == "https" {
        u.as_str().trim_start_matches("https://")
    } else {
        u.as_str()
    });
    Suggestion {
        title,
        label: label.trim_end_matches('/').to_string(),
        url: u.into(),
        search: false,
    }
}

pub fn suggest(raw: &str, history: &[Entry], marks: &[Entry]) -> Vec<Suggestion> {
    ranked(raw, &[], history, marks)
}

fn ranked(raw: &str, recent: &[Visit], history: &[Entry], marks: &[Entry]) -> Vec<Suggestion> {
    let raw = raw.trim();
    if raw.len() > 8192 || raw.chars().any(char::is_control) {
        return vec![];
    }
    let lower = raw.to_lowercase();
    let q = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let q = q.strip_prefix("www.").unwrap_or(q);
    let mut rows = Vec::new();
    // Score only matching entries. Reserve space for an explicit Google action.
    if !raw.is_empty()
        && !raw.contains(char::is_whitespace)
        && (raw.contains("://")
            || raw.split('/').next().is_some_and(|h| {
                h.contains('.') || h.starts_with("localhost") || h.starts_with('[')
            }))
        && let Some(u) = crate::to_url(raw).and_then(|s| web(&s))
        && (raw.contains("://") || u.host_str().is_some_and(|h| q.starts_with(h)))
    {
        rows.push((0, Reverse(0), row("", u)));
    }
    for v in recent {
        let Some(u) = web(&v.url) else { continue };
        let host = u.host_str().unwrap_or_default().trim_start_matches("www.");
        let priority = if host == q || host.split('.').next() == Some(q) {
            1
        } else if host.starts_with(q)
            || v.url
                .trim_start_matches("https://")
                .trim_start_matches("www.")
                .to_lowercase()
                .starts_with(q)
        {
            2
        } else {
            continue;
        };
        // Each doubling earns an hour of recency. No wall-clock dependency:
        // stable sort preserves the saved order for ties, including after restart.
        let score = v
            .last_visited_ts
            .saturating_add(3600 * u64::from(v.hit_count.ilog2()));
        rows.push((priority, Reverse(score), row(&v.title, u)));
    }
    if !raw.is_empty() {
        let mut google = Url::parse("https://www.google.com/search").unwrap();
        google.query_pairs_mut().append_pair("q", raw);
        rows.push((
            5,
            Reverse(0),
            Suggestion {
                title: format!("Tìm kiếm \"{}\" trên Google", clean_label(raw)),
                label: "google.com/search".into(),
                url: google.into(),
                search: true,
            },
        ));
    }
    // Session history may contain unfiltered URLs. Never put stripped values
    // back in the omnibox through this fallback. Explicit bookmarks keep their target.
    let safe_history = history
        .iter()
        .rev()
        .take(500)
        .filter(|e| !e.url.contains(['?', '#']) && history_url(&e.url).is_some());
    for e in safe_history.chain(marks.iter().rev()) {
        if !q.is_empty() && !e.url.to_lowercase().contains(q) && !e.title.to_lowercase().contains(q)
        {
            continue;
        }
        let Some(u) = web(&e.url) else { continue };
        let host = u.host_str().unwrap_or_default().trim_start_matches("www.");
        let priority = if q.is_empty() {
            6
        } else if host == q || host.split('.').next() == Some(q) {
            3
        } else if host.starts_with(q)
            || u.as_str()
                .split_once("://")
                .is_some_and(|(_, s)| s.to_lowercase().starts_with(q))
        {
            4
        } else {
            6
        };
        rows.push((priority, Reverse(e.ts), row(&e.title, u)));
    }
    for &(host, title) in SITES {
        let score = if q.is_empty() {
            8
        } else if host == q || host.split('.').next() == Some(q) {
            3
        } else if host.starts_with(q) {
            4
        } else if host.contains(q) || title.to_lowercase().contains(q) {
            7
        } else {
            continue;
        };
        rows.push((
            score,
            Reverse(0),
            row(title, Url::parse(&format!("https://{host}/")).unwrap()),
        ));
    }
    rows.sort_by_key(|r| (r.0, r.1));
    let mut result = Vec::<Suggestion>::with_capacity(LIMIT);
    for (_, _, item) in rows {
        if result.len() == LIMIT - 1
            && !item.search
            && !raw.is_empty()
            && !result.iter().any(|s| s.search)
        {
            continue;
        }
        if !result.iter().any(|s| s.url == item.url) {
            result.push(item);
        }
        if result.len() == LIMIT {
            break;
        }
    }
    result
}

#[derive(Default)]
pub struct List {
    pub rows: Vec<Suggestion>,
    pub selected: Option<usize>,
    pub first: usize,
    pub visible: usize,
}
impl List {
    pub fn step(&mut self, up: bool) {
        let n = self.rows.len();
        if n == 0 {
            return;
        }
        let i = match (self.selected, up) {
            (Some(i), true) => (i + n - 1) % n,
            (Some(i), false) => (i + 1) % n,
            (None, true) => n - 1,
            (None, false) => 0,
        };
        self.selected = Some(i);
        self.first = self
            .first
            .min(i)
            .max((i + 1).saturating_sub(self.visible.max(1)));
    }
    pub fn at(&self, y: i32) -> Option<usize> {
        let nth = usize::try_from(y - 4).ok()? / ROW as usize;
        (nth < self.visible && self.first + nth < self.rows.len()).then_some(self.first + nth)
    }
}
pub const ROW: i32 = 42;

#[test]
fn recent_ranks_host_match_then_frequency_and_recency_and_evicts_oldest() {
    let mut recent = Recent::default();
    let mut record = |host: &str, ts| recent.record(format!("https://{host}/"), String::new(), ts);
    record("www.fa.test", 1);
    record("fast.test", 2);
    record("fast.test", 3);
    record("faster.test", 4);
    record("favourite.test", 7200);
    let rows = recent.suggest("fa", &[], &[]);
    assert_eq!(rows[0].label, "www.fa.test");
    assert_eq!(rows[1].label, "favourite.test");
    assert_eq!(rows[2].label, "fast.test");
    assert_eq!(rows[3].label, "faster.test");
    assert_eq!(rows[4].label, "facebook.com");
    for i in 0..301 {
        recent.record(format!("https://f{i}.test/"), String::new(), 10_000);
    }
    assert_eq!(recent.0.len(), 300);
    assert_eq!(recent.0.last().unwrap().url, "https://f1.test/");
    assert_eq!(recent.suggest("f", &[], &[])[0].label, "f300.test");
}
