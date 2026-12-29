//! Only serializable navigation metadata crosses a window or profile boundary.
use crate::{clean_label, private_page, web};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs,
    io::{self, Write},
    path::Path,
};
use zeroize::Zeroizing;

#[derive(Clone, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub pin: bool,
    pub container: Option<String>,
    #[serde(default)]
    pub muted: bool,
}
impl SavedTab {
    pub fn validated(self) -> Option<Self> {
        let mut tab = self.transfer()?;
        if tab.url.is_empty() {
            return Some(tab);
        }
        let mut u = web(&tab.url)?;
        if crate::sensitive_path(&u) {
            return None;
        }
        if u.query().is_some() || u.fragment().is_some() {
            u.set_query(None);
            u.set_fragment(None);
            tab.title.clear();
        }
        tab.url = u.into();
        Some(tab)
    }
    pub fn transfer(&self) -> Option<Self> {
        let mut tab = self.clone();
        if let Some(name) = &self.container {
            #[cfg(windows)]
            let id = name.strip_prefix("FE-")?;
            #[cfg(not(windows))]
            let id = name.as_str();
            if !(1..=24).contains(&id.len())
                || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            {
                return None;
            }
        }
        if self.url.is_empty() {
            tab.title.clear();
        } else if private_page(&self.url) {
            return None;
        } else {
            tab.title = clean_label(&self.title);
        }
        Some(tab)
    }
    pub fn duplicate(&self) -> Self {
        Self {
            pin: false,
            ..self.clone()
        }
    }
}

#[derive(Default, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct Session {
    pub active: usize,
    pub tabs: Vec<SavedTab>,
}
impl Session {
    pub fn capture(active: usize, tabs: impl IntoIterator<Item = Option<SavedTab>>) -> Self {
        let mut out = Self::default();
        for (i, tab) in tabs.into_iter().enumerate() {
            if let Some(tab) = tab.and_then(SavedTab::validated) {
                if i <= active {
                    out.active = out.tabs.len()
                }
                out.tabs.push(tab);
            }
        }
        out
    }
    fn normalized(self) -> Self {
        let mut saved = Self::capture(self.active, self.tabs.into_iter().map(Some));
        if !saved.tabs.is_empty() {
            let pin = saved.tabs[saved.active].pin;
            let ordinal = saved.tabs[..saved.active]
                .iter()
                .filter(|t| t.pin == pin)
                .count();
            saved.tabs.sort_by_key(|t| !t.pin);
            saved.active = ordinal
                + if pin {
                    0
                } else {
                    saved.tabs.partition_point(|t| t.pin)
                };
        }
        saved
    }
}

#[derive(Default)]
pub struct Closed(VecDeque<(usize, SavedTab)>);
impl Closed {
    pub fn push(&mut self, index: usize, tab: SavedTab) {
        if !tab.url.is_empty() && private_page(&tab.url) {
            return;
        }
        if self.0.len() == 25 {
            self.0.pop_front();
        }
        self.0.push_back((index, tab));
    }
    pub fn pop(&mut self, len: usize, pins: usize) -> Option<(usize, SavedTab)> {
        let (index, tab) = self.0.pop_back()?;
        let target = if tab.pin {
            index.min(pins)
        } else {
            index.max(pins).min(len)
        };
        Some((target, tab))
    }
    pub fn clear(&mut self) {
        self.0.clear()
    }
}

/// Move the tab and keep the selected document, including across the pin boundary.
pub fn move_tab<T>(tabs: &mut [T], active: &mut usize, from: usize, to: usize) {
    if from < to {
        tabs[from..=to].rotate_left(1)
    } else {
        tabs[to..=from].rotate_right(1)
    }
    if *active == from {
        *active = to
    } else if from < *active && *active <= to {
        *active -= 1
    } else if to <= *active && *active < from {
        *active += 1
    }
}

pub fn pin_target(index: usize, pins: usize) -> usize {
    if index < pins { pins - 1 } else { pins }
}

pub fn zoom_step(current: u32, direction: i32) -> u32 {
    const LEVELS: [u32; 17] = [
        25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500,
    ];
    match direction {
        1 => LEVELS.into_iter().find(|&n| n > current).unwrap_or(500),
        -1 => LEVELS
            .into_iter()
            .rev()
            .find(|&n| n < current)
            .unwrap_or(25),
        _ => 100,
    }
}

pub type Protect = fn(&[u8], bool) -> io::Result<Zeroizing<Vec<u8>>>;
#[cfg(not(windows))]
pub fn local(bytes: &[u8], _: bool) -> io::Result<Zeroizing<Vec<u8>>> {
    Ok(Zeroizing::new(bytes.to_vec()))
}

/// Only the first window restores a profile. A second window may own it after
/// the first one exits, but cannot overwrite a live window's session.
pub struct Store {
    owner: fs::File,
    primary: bool,
    protect: Protect,
}
impl Store {
    pub fn open(dir: &Path, protect: Protect) -> io::Result<Self> {
        let owner = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("session.lock"))?;
        let primary = owner.try_lock().is_ok();
        Ok(Self {
            owner,
            primary,
            protect,
        })
    }
    fn path(dir: &Path) -> std::path::PathBuf {
        dir.join(if cfg!(windows) {
            "session.dpapi"
        } else {
            "session.json"
        })
    }
    pub fn clear(dir: &Path) -> io::Result<()> {
        match fs::remove_file(Self::path(dir)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
    pub fn load(&self, dir: &Path) -> Option<Session> {
        if !self.primary {
            return None;
        }
        let path = Self::path(dir);
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > 16 * 1024 * 1024 {
            return None;
        }
        let data = Zeroizing::new(fs::read(path).ok()?);
        let decoded = (self.protect)(&data, false).ok()?;
        Some(
            serde_json::from_slice::<Session>(&decoded)
                .ok()?
                .normalized(),
        )
    }
    pub fn save(&self, dir: &Path, snapshot: Session) -> io::Result<()> {
        if !self.primary && self.owner.try_lock().is_err() {
            return Ok(());
        }
        let snapshot = snapshot.normalized();
        if snapshot.tabs.is_empty() {
            return Self::clear(dir);
        }
        let data = Zeroizing::new(serde_json::to_vec(&snapshot)?);
        let sealed = (self.protect)(&data, true)?;
        let tmp = dir.join(format!("session-{}.tmp", std::process::id()));
        let mut opts = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.write(true).create_new(true).open(&tmp)?;
        let result = file.write_all(&sealed).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|_| fs::rename(&tmp, Self::path(dir)));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
