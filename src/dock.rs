//! A single inspection, owned by App until its active WebView changes.
//! A generation on the outer event queue isolates late callbacks after close.
mod cdp;
use gio::dock_data as data;
pub(crate) mod draw;

use crate::{ui::dock_window::DockWindow, vault};
use cdp::{Reply, Session};
use data::Data;
use gio::scene::Box2;
use serde_json::Value;
use std::{cell::RefCell, path::Path, rc::Rc};
use windows_sys::Win32::Foundation::HWND;

pub(crate) type SendEvent = Rc<dyn Fn(Message)>;
pub(crate) enum Message {
    Action(String),
    Query(String),
    Drag(i32),
    Event(&'static str, String),
    Reply(Reply, Option<Value>),
    Memory(u64, Option<usize>),
    Measure,
}
pub enum Effect {
    None,
    Layout,
    Close,
    Full,
    Copy(vault::Clip),
}
const SIDES: [&str; 4] = ["undock", "left", "bottom", "right"];

#[derive(Default)]
pub(crate) struct Model {
    pub(crate) dark: bool,
    pub(crate) side: usize,
    pub(crate) tab: usize,
    data: Data,
    filter: usize,
    pub(crate) query: String,
    selected: Option<usize>,
    detail: usize,
    scroll: usize,
    store: usize,
    items: Vec<(String, String)>,
    jwt: Vec<bool>,
    device: usize,
    vitals: [String; 6],
    note: String,
    body: String,
    waiting_for_body: bool,
    seq: u64,
    epoch: u64,
}
impl Model {
    fn filtered(&self) -> impl Iterator<Item = (usize, &data::Request)> {
        let q = self.query.to_lowercase();
        self.data
            .requests
            .iter()
            .enumerate()
            .rev()
            .filter(move |(_, r)| {
                r.matches(self.filter)
                    && (q.is_empty()
                        || r.url.to_lowercase().contains(&q)
                        || r.status.to_string().contains(&q)
                        || r.method.to_lowercase().contains(&q))
            })
    }
    fn filtered_logs(&self) -> impl Iterator<Item = &data::Log> {
        let q = self.query.to_lowercase();
        self.data.logs.iter().rev().filter(move |l| {
            if q == "fe" {
                let text = l.message.to_lowercase();
                return l.level == "error"
                    || ["react", "next.js", "hydration", "webpack", "vite"]
                        .iter()
                        .any(|w| text.contains(w));
            }
            q.is_empty() || l.message.to_lowercase().contains(&q) || l.level.contains(&q)
        })
    }
    fn count(&self) -> usize {
        match self.tab {
            0 => self.filtered().count(),
            1 => self.filtered_logs().count(),
            2 => self.items.len(),
            _ => 0,
        }
    }
    fn reset_selection(&mut self) {
        self.scroll = 0;
        self.selected = None;
        self.seq += 1;
        self.body.clear();
        self.waiting_for_body = false;
    }
    fn request(&self) -> Option<&data::Request> {
        self.data.requests.get(self.selected?)
    }
    pub(crate) fn detail_text(&self) -> String {
        if self.tab == 2 {
            if let Some((key, value)) = self.selected.and_then(|i| self.items.get(i)) {
                return format!(
                    "{key}\n{}",
                    data::decode_jwt(value).unwrap_or_else(|| pretty(value))
                );
            }
            return "Chọn một mục để xem giá trị hoặc giải mã JWT tại máy.".into();
        }
        if self.tab != 0 {
            return String::new();
        }
        let Some(request) = self.request() else {
            return "Chọn request để xem chi tiết.".into();
        };
        match self.detail {
            0 => request.headers(),
            1 if request.payload.is_empty() => "Không có payload.".into(),
            1 => pretty(&request.payload),
            _ => self.body.clone(),
        }
    }

    fn receive(&mut self, method: &str, value: &Value) -> bool {
        // Keep selection on the same request when the bounded ring evicts a row.
        let key = (self.tab == 0)
            .then(|| self.request())
            .flatten()
            .map(|r| (r.id.clone(), r.url.clone()));
        self.data.event(method, value);
        if let Some((id, url)) = key {
            self.selected = self
                .data
                .requests
                .iter()
                .position(|r| r.id == id && r.url == url);
            if self.selected.is_none() {
                self.reset_selection();
                return true;
            }
            return value["requestId"] == id;
        }
        false
    }
    fn result(&mut self, reply: Reply, value: Option<Value>) {
        let ok = value.is_some();
        let v = value.unwrap_or_default();
        match reply {
            Reply::Enable(name) if !ok => self.note = format!("Không bật được CDP {name}."),
            Reply::Body(n) if n == self.seq => {
                self.body = if v["base64Encoded"] == true {
                    "Dữ liệu nhị phân (Base64).".into()
                } else if let Some(text) = v["body"].as_str() {
                    if text.len() > 128 * 1024 {
                        format!(
                            "{}…\nĐã rút gọn.",
                            text.chars().take(64000).collect::<String>()
                        )
                    } else {
                        pretty(text)
                    }
                } else {
                    "Không có response hoặc dữ liệu đã hết hạn.".into()
                };
            }
            Reply::Storage(n) if n == self.seq && self.tab == 2 => {
                self.items.clear();
                self.jwt.clear();
                let rows = if self.store == 0 {
                    &v["cookies"]
                } else {
                    &v["entries"]
                };
                self.note = if rows.is_array() {
                    String::new()
                } else {
                    "Không đọc được kho của trang này.".into()
                };
                let mut size = 0;
                for row in rows.as_array().into_iter().flatten() {
                    let (key, value) = if self.store == 0 {
                        (&row["name"], &row["value"])
                    } else {
                        (&row[0], &row[1])
                    };
                    if let (Some(key), Some(value)) = (key.as_str(), value.as_str()) {
                        size += key.len() + value.len();
                        if self.items.len() >= 512 || size > 2 * 1024 * 1024 {
                            self.note = "Danh sách đã rút gọn.".into();
                            break;
                        }
                        self.jwt.push(data::decode_jwt(value).is_some());
                        self.items.push((key.to_owned(), value.to_owned()));
                    }
                }
            }
            Reply::Device(mode) if mode == self.device && !ok => {
                self.note = "Không áp dụng được kích thước viewport.".into();
            }
            Reply::Timing(n) if n == self.epoch => {
                let timing = &v["result"]["value"];
                self.vitals[5] = timing["inp"]
                    .as_f64()
                    .map_or_else(|| "—".into(), |n| format!("{n:.0} ms"));
                self.vitals[0] = timing["lcp"]
                    .as_f64()
                    .map_or_else(|| "—".into(), |ms| format!("{:.2} s", ms / 1000.));
                self.vitals[1] = timing["cls"]
                    .as_f64()
                    .map_or_else(|| "—".into(), |n| format!("{n:.3}"));
            }
            Reply::Performance(n) if n == self.epoch => {
                for metric in v["metrics"].as_array().into_iter().flatten() {
                    let Some(value) = metric["value"].as_f64() else {
                        continue;
                    };
                    match metric["name"].as_str() {
                        Some("Nodes") => self.vitals[2] = format!("{value:.0}"),
                        Some("JSHeapUsedSize") => self.vitals[3] = format!("{:.1} MB", value / 1e6),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}
fn pretty(text: &str) -> String {
    serde_json::from_str::<Value>(text).map_or_else(|_| text.to_owned(), |v| format!("{v:#}"))
}

pub struct Dock {
    session: Session,
    window: DockWindow,
    model: Rc<RefCell<Model>>,
    width: i32,
    height: i32,
    send: SendEvent,
}
impl Dock {
    pub fn open(
        webview: &wry::WebView,
        owner: HWND,
        dark: bool,
        dir: &Path,
        send: SendEvent,
    ) -> Option<Self> {
        let side = std::fs::read_to_string(dir.join("dock-side"))
            .ok()
            .and_then(|s| SIDES.iter().position(|&a| a == s.trim()))
            .filter(|&side| side != 0) // Undock is explicit and only for this inspection.
            .unwrap_or(3);
        let model = Rc::new(RefCell::new(Model {
            side,
            dark,
            vitals: std::array::from_fn(|_| "—".into()),
            ..Default::default()
        }));
        let window = DockWindow::new(owner, side == 0, model.clone(), send.clone())?;
        let session = Session::open(webview, send.clone()).ok()?;
        window.sync();
        Some(Self {
            session,
            window,
            model,
            send,
            width: 440,
            height: 300,
        })
    }
    pub fn split(&self, area: Box2) -> (Box2, Option<Box2>) {
        split(area, self.model.borrow().side, self.width, self.height)
    }
    pub fn layout(&self, pixels: Option<Box2>) {
        self.window.place(pixels);
    }
    pub fn attached(&self) -> bool {
        self.model.borrow().side != 0
    }
    pub fn theme(&self, dark: bool) {
        self.model.borrow_mut().dark = dark;
        self.window.sync();
    }
    pub fn navigation(&self, url: &str, loading: bool) {
        let mut m = self.model.borrow_mut();
        if loading {
            m.epoch += 1;
            m.items.clear();
            m.jwt.clear();
            m.reset_selection();
            m.vitals = std::array::from_fn(|_| "—".into());
        } else if m.tab == 2 {
            self.refresh(&mut m, url);
        } else if m.tab == 3 {
            self.session.measure(m.epoch);
        }
        drop(m);
        self.window.sync();
    }
    fn refresh(&self, m: &mut Model, url: &str) {
        m.reset_selection();
        m.items.clear();
        m.jwt.clear();
        m.note = "Đang đọc dữ liệu trang…".into();
        self.session.storage(m.store, url, m.seq);
    }
    fn response(&self, m: &mut Model) {
        if m.detail != 2 || m.tab != 0 {
            return;
        }
        m.seq += 1;
        m.waiting_for_body = m.request().is_some_and(|r| !r.finished);
        if let Some(r) = m.request() {
            if !r.finished {
                m.body = "Đang tải…".into();
            } else if r.failed || r.kind == "WebSocket" || (300..400).contains(&r.status) {
                m.body = "Không có nội dung response.".into();
            } else {
                self.session.body(&r.id, m.seq);
                m.body = "Đang đọc response…".into();
            }
        }
    }
    pub fn handle(&mut self, msg: Message, owner: HWND, url: &str, dir: &Path) -> Effect {
        let mut m = self.model.borrow_mut();
        let mut effect = Effect::None;
        let mut sync = true;
        match msg {
            Message::Event(method, text) => {
                let Ok(value) = serde_json::from_str(&text) else {
                    return Effect::None;
                };
                sync = m.receive(method, &value);
                if sync && m.waiting_for_body && m.request().is_some_and(|r| r.finished) {
                    self.response(&mut m);
                }
                if !sync && m.tab > 1 {
                    return Effect::None;
                }
            }
            Message::Reply(key, value) => m.result(key, value),
            Message::Memory(n, mb) if n == m.epoch => {
                m.vitals[4] = mb.map_or_else(|| "—".into(), |v| format!("{v} MB"));
            }
            Message::Measure if m.tab == 3 => {
                self.session.measure(m.epoch);
                return Effect::None;
            }
            Message::Query(q) => {
                if m.query == q {
                    return Effect::None;
                }
                m.query = q;
                m.reset_selection();
            }
            Message::Drag(size) => {
                if m.side == 2 {
                    self.height = size.clamp(220, 520);
                } else {
                    self.width = size.clamp(340, 680);
                }
                return Effect::Layout;
            }
            Message::Action(action) => {
                let (cmd, arg) = action.split_once(':').unwrap_or((&action, ""));
                let i = arg.parse::<usize>().unwrap_or(usize::MAX);
                m.note.clear();
                match cmd {
                    "close" => return Effect::Close,
                    "full" => return Effect::Full,
                    "side" if i < 4 && m.side != i => {
                        if (m.side == 0) != (i == 0) {
                            drop(m);
                            let Some(next) = DockWindow::new(
                                owner,
                                i == 0,
                                self.model.clone(),
                                self.send.clone(),
                            ) else {
                                self.model.borrow_mut().note = "Không tạo được cửa sổ Dock.".into();
                                self.window.invalidate();
                                return Effect::None;
                            };
                            self.window = next;
                            m = self.model.borrow_mut();
                        }
                        m.side = i;
                        if i != 0
                            && gio::replace(&dir.join("dock-side"), SIDES[i].as_bytes()).is_err()
                        {
                            m.note = "Không lưu được vị trí Dock.".into();
                        }
                        effect = Effect::Layout;
                    }
                    "tab" if i < 4 && m.tab != i => {
                        m.tab = i;
                        m.reset_selection();
                        m.items.clear();
                        m.jwt.clear();
                        m.query.clear();
                        if i == 2 {
                            self.refresh(&mut m, url);
                        }
                        if i == 3 {
                            self.session.measure(m.epoch);
                        }
                    }
                    "filter" if i < 4 => {
                        m.filter = i;
                        m.reset_selection();
                    }
                    "clear" => {
                        m.reset_selection();
                        if m.tab == 1 {
                            m.data.logs.clear();
                        } else {
                            m.data.requests.clear();
                        }
                    }
                    "request" if i < m.data.requests.len() => {
                        m.selected = Some(i);
                        self.response(&mut m);
                    }
                    "detail" if i < 3 => {
                        m.detail = i;
                        self.response(&mut m);
                    }
                    "copy" => {
                        let cmd = m.request().map(data::Request::curl).unwrap_or_default();
                        if cmd.is_empty() {
                            m.note = "Không thể sao chép request thiếu dữ liệu.".into();
                        } else if let Ok(clip) = vault::copy(owner, &cmd) {
                            m.note =
                                "Đã sao chép cURL · PowerShell 7 · Có thể chứa dữ liệu riêng tư."
                                    .into();
                            effect = Effect::Copy(clip);
                        } else {
                            m.note = "Không mở được clipboard.".into();
                        }
                    }
                    "store" if i < 3 => {
                        m.store = i;
                        self.refresh(&mut m, url);
                    }
                    "refresh" if m.tab == 2 => self.refresh(&mut m, url),
                    "refresh" if m.tab == 3 => self.session.measure(m.epoch),
                    "item" if i < m.items.len() => m.selected = Some(i),
                    "device" if i < 3 => {
                        m.device = i;
                        self.session.device(i);
                    }
                    "up" => m.scroll = m.scroll.saturating_sub(3),
                    "down" => m.scroll = (m.scroll + 3).min(m.count().saturating_sub(1)),
                    _ => {}
                }
            }
            _ => return Effect::None,
        }
        drop(m);
        if sync {
            self.window.sync()
        } else {
            self.window.invalidate()
        }
        effect
    }
}

// The input rectangle has already excluded the toolbar, bookmarks and Urban.
// Give the viewport the remaining pixels, even during a minimized WM_SIZE.
fn split((x, y, w, h): Box2, side: usize, width: i32, height: i32) -> (Box2, Option<Box2>) {
    let width = width
        .clamp(340, 680)
        .min((w - 120.min((w / 3).max(1))).max(0));
    let height = height
        .clamp(220, 520)
        .min((h - 80.min((h / 3).max(1))).max(0));
    match side {
        1 => ((x + width, y, w - width, h), Some((x, y, width, h))),
        2 => ((x, y, w, h - height), Some((x, y + h - height, w, height))),
        3 => ((x, y, w - width, h), Some((x + w - width, y, width, h))),
        _ => ((x, y, w, h), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_sides_partition_the_available_viewport() {
        for area in [
            (0, 78, 1200, 722),
            (0, 106, 650, 314),
            (20, 106, 294, 314),
            (0, 78, 1, 1),
        ] {
            assert_eq!(split(area, 0, 440, 300), (area, None));
            for side in 1..=3 {
                for extent in [0, 400, 900] {
                    let ((x, y, w, h), dock) = split(area, side, extent, extent);
                    let (a, b, c, d) = dock.unwrap();
                    assert!(w >= 1 && h >= 1 && c >= 0 && d >= 0);
                    assert_eq!(w * h + c * d, area.2 * area.3);
                    assert!(x + w <= a || a + c <= x || y + h <= b || b + d <= y);
                    assert_eq!((x.min(a), y.min(b)), (area.0, area.1));
                    assert_eq!(
                        ((x + w).max(a + c), (y + h).max(b + d)),
                        (area.0 + area.2, area.1 + area.3)
                    );
                }
            }
        }
        assert_eq!(
            split((0, 0, 1200, 800), 3, 900, 0).1,
            Some((520, 0, 680, 800))
        );
        assert_eq!(
            split((0, 0, 1200, 800), 2, 0, 0).1,
            Some((0, 580, 1200, 220))
        );
    }
    #[test]
    fn late_responses_and_storage_do_not_cross_selections() {
        let mut m = Model {
            tab: 2,
            seq: 2,
            ..Default::default()
        };
        let rows = Some(serde_json::json!({"cookies":[{"name":"key","value":"sample"}]}));
        m.result(Reply::Storage(1), rows.clone());
        assert!(m.items.is_empty());
        m.result(Reply::Storage(2), rows);
        assert_eq!(m.items.len(), 1);
        m.reset_selection();
        m.result(Reply::Body(2), Some(serde_json::json!({"body":"stale"})));
        assert!(m.body.is_empty());
    }
}
