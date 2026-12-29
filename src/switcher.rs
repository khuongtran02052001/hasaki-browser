//! Build the index only while the user is searching. No network or web content.
use crate::Entry;
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Target {
    Tab(usize),
    Bookmark(String),
    History(String),
    Listener(String),
}
pub struct Choice {
    pub title: String,
    pub url: String,
    pub target: Target,
    pub sleeping: bool,
    index: String,
}
impl Choice {
    pub fn new(title: &str, url: &str, target: Target, sleeping: bool) -> Self {
        let title = crate::clean_label(if title.is_empty() { url } else { title });
        Self {
            index: format!("{title} {url}").to_lowercase(),
            title,
            url: url.into(),
            target,
            sleeping,
        }
    }
    pub fn kind(&self) -> &'static str {
        match self.target {
            Target::Tab(_) if self.sleeping => "Tab nghỉ",
            Target::Tab(_) => "Tab",
            Target::Bookmark(_) => "Dấu trang",
            Target::Listener(_) => "Máy chủ",
            Target::History(_) => "Lịch sử",
        }
    }
}
pub struct Switcher {
    items: Vec<Choice>,
    rows: Vec<usize>,
    pub selected: usize,
}
impl Switcher {
    pub fn new(mut items: Vec<Choice>, bookmarks: &[Entry], history: &[Entry]) -> Self {
        for r in bookmarks.iter().rev() {
            items.push(Choice::new(
                &r.title,
                &r.url,
                Target::Bookmark(r.url.clone()),
                false,
            ));
        }
        for r in history.iter().rev().take(100) {
            items.push(Choice::new(
                &r.title,
                &r.url,
                Target::History(r.url.clone()),
                false,
            ));
        }
        Self {
            rows: (0..items.len()).collect(),
            items,
            selected: 0,
        }
    }
    pub fn search(&mut self, text: &str) {
        let query = text.to_lowercase();
        self.rows.clear();
        self.rows.extend(
            self.items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    query
                        .split_whitespace()
                        .all(|word| item.index.contains(word))
                })
                .map(|(i, _)| i),
        );
        self.selected = 0;
    }
    pub fn step(&mut self, delta: isize) {
        if !self.rows.is_empty() {
            self.selected =
                (self.selected as isize + delta).rem_euclid(self.rows.len() as isize) as usize;
        }
    }
    pub fn get(&self, index: usize) -> Option<&Choice> {
        self.rows.get(index).and_then(|&i| self.items.get(i))
    }
    pub fn start(&self) -> usize {
        (self.selected + 1).saturating_sub(6)
    }
}
