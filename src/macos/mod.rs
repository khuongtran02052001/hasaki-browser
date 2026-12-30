//! Tao owns the event loop. AppKit only sends value messages, never mutable Rust pointers.
mod updater;
use gio::{
    profile::Profile,
    scene::{self, Mark},
    switcher::{Choice, Switcher, Target},
    theme::Theme,
    *,
};
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_void},
    fs,
    path::PathBuf,
    sync::OnceLock,
    time::Instant,
};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::macos::WindowExtMacOS,
    window::{Window, WindowBuilder},
};
use wry_mac::{
    PageLoadEvent, Rect, WebView, WebViewBuilder, WebViewBuilderExtDarwin, WebViewExtMacOS,
    dpi::{LogicalPosition, LogicalSize},
};
include!(concat!(env!("OUT_DIR"), "/lex.rs"));
unsafe extern "C" {
    fn hs_init(window: *mut c_void);
    fn hs_dark() -> bool;
    fn hs_sync(x: i32, y: i32, w: i32, h: i32, url: *const c_char, dark: bool);
    fn hs_path(xy: *const f32, n: usize, color: u32, width: f32, end: u32, y: f32, z: f32);
    fn hs_text(
        s: *const c_char,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        color: u32,
        bold: bool,
        center: bool,
    );
    fn hs_focus();
    fn hs_notify_profile();
    fn hs_suggestions(query: *const c_char, json: *const c_char);
    fn hs_setup(ptr: *const c_void, js: *const c_char, rules: *const c_char, url: *const c_char);
    fn hs_stop(ptr: *const c_void);
    fn hs_menu(json: *const c_char);
    fn hs_prompt(title: *const c_char, prefix: *const c_char);
    fn hs_password(profile: *const c_char, origin: *const c_char);
    fn hs_alert(message: *const c_char, ask: bool) -> bool;
}
fn c(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}
fn alert(text: &str) {
    unsafe {
        hs_alert(c(text).as_ptr(), false);
    }
}
fn prompt(title: &str, prefix: &str) {
    unsafe { hs_prompt(c(title).as_ptr(), c(prefix).as_ptr()) }
}
fn menu(items: Vec<(String, String)>) {
    if !items.is_empty() {
        unsafe { hs_menu(c(&serde_json::json!(items).to_string()).as_ptr()) }
    }
}
enum Msg {
    Evict(u64, String),
    Cmd(String),
    Page(u64, String, bool),
    Title(u64, String),
    Checked(update::Result<Option<update::Release>>),
    Ready(update::Result<PathBuf>),
}
thread_local! {
 static EVENTS:RefCell<Option<EventLoopProxy<Msg>>>=const{RefCell::new(None)};
 static PAINT:RefCell<Option<scene::Scene>>=const{RefCell::new(None)};
}
#[unsafe(no_mangle)]
extern "C" fn hs_event(s: *const c_char) {
    let cmd = unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned();
    EVENTS.with(|cell| {
        if let Some(proxy) = cell.borrow().as_ref() {
            let _ = proxy.send_event(Msg::Cmd(cmd));
        }
    });
}
#[unsafe(no_mangle)]
extern "C" fn hs_draw() {
    PAINT.with(|cell| {
        if let Some(scene) = cell.borrow().as_ref() {
            let mut xy = Vec::new();
            for mark in &scene.marks {
                unsafe {
                    match mark {
                        Mark::Fill(points, color, _) | Mark::Stroke(points, color, _) => {
                            xy.clear();
                            for (x, y) in points {
                                xy.extend([*x, *y]);
                            }
                            let (end, y, z) = if let Mark::Fill(_, _, Some(g)) = mark {
                                *g
                            } else {
                                (0, 0., 0.)
                            };
                            hs_path(
                                xy.as_ptr(),
                                points.len(),
                                *color,
                                if let Mark::Stroke(_, _, width) = mark {
                                    *width
                                } else {
                                    0.
                                },
                                end,
                                y,
                                z,
                            )
                        }
                        Mark::Text((x, y, w, h), s, size, color, bold, center) => {
                            let label = s
                                .replace("Ctrl+", "⌘")
                                .replace("Shift+", "⇧")
                                .replace("F12", "⌘⌥I");
                            hs_text(
                                c(&label).as_ptr(),
                                *x,
                                *y,
                                *w,
                                *h,
                                *size,
                                *color,
                                *bold,
                                *center,
                            )
                        }
                        Mark::Spinner(x, y, color, start) => {
                            xy.clear();
                            for i in 0..=26 {
                                let a = (start + i as f32 * 10.).to_radians();
                                xy.extend([*x as f32 + 6. * a.cos(), *y as f32 + 6. * a.sin()]);
                            }
                            hs_path(xy.as_ptr(), 27, *color, 2., 0, 0., 0.)
                        }
                        Mark::Favicon(..) => {}
                    }
                }
            }
        }
    });
}
fn lookup(term: &str) -> Option<String> {
    use serde_json::Value;
    use std::io::Read;
    static INDEX: OnceLock<Vec<String>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let Some((_, bytes)) = LEX.iter().find(|x| x.0 == "index.json") else {
            return vec![];
        };
        serde_json::from_slice::<Value>(bytes)
            .ok()
            .and_then(|v| serde_json::from_value(v["starts"].clone()).ok())
            .unwrap_or_default()
    });
    let mut key = term
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
        .replace('’', "'");
    for _ in 0..2 {
        let n = index.partition_point(|s| s <= &key).checked_sub(1)?;
        let name = format!("{n}.bin");
        let (_, data) = LEX.iter().find(|x| x.0 == name)?;
        let block: Value =
            serde_json::from_reader(flate2::read::GzDecoder::new(*data).take(8 << 20)).ok()?;
        let value = block.get(&key)?;
        if let Some(alias) = value.as_str() {
            key = alias.into();
            continue;
        }
        let mut text = format!("{key} {}", value[0].as_str().unwrap_or_default());
        for item in value[1].as_array()?.iter().take(4) {
            text.push_str(&format!(
                "\n{}  {}",
                item[0].as_str().unwrap_or_default(),
                item[1]
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        return Some(text);
    }
    None
}
#[unsafe(no_mangle)]
extern "C" fn hs_lookup(s: *const c_char) -> *mut c_char {
    c(&lookup(&unsafe { CStr::from_ptr(s) }.to_string_lossy()).unwrap_or_default()).into_raw()
}
#[unsafe(no_mangle)]
extern "C" fn hs_free(p: *mut c_char) {
    drop(unsafe { CString::from_raw(p) })
}
#[test]
fn bundled_lookup() {
    assert!(lookup("hello").is_some());
}
struct Tab {
    pin: bool,
    container: Option<String>,
    last: Instant,
    id: u64,
    url: String,
    title: String,
    submitted: Option<Box<str>>,
    view: Option<WebView>,
    loading: bool,
}
impl Tab {
    fn snapshot(&self) -> session::SavedTab {
        session::SavedTab {
            url: self.url.clone(),
            title: self.title.clone(),
            pin: self.pin,
            container: self.container.clone(),
            muted: false,
        }
    }
    fn name(&self) -> String {
        if !self.title.is_empty() {
            self.title.clone()
        } else if self.url.is_empty() {
            "Tab mới".into()
        } else {
            self.url.clone()
        }
    }
}
struct App {
    session: Option<session::Store>,
    closed: session::Closed,
    tabs: Vec<Tab>,
    active: usize,
    first: usize,
    drag: Option<Box<scene::TabDrag>>,
    serial: u64,
    window: Window,
    proxy: EventLoopProxy<Msg>,
    profile: Profile,
    root: PathBuf,
    theme: Theme,
    marks: bool,
    bookmarks: Vec<Entry>,
    history: Vec<Entry>,
    history_cleared: Option<std::time::SystemTime>,
    home_recent: Option<Vec<(String, String)>>,
    updates: update::Updates,
    start: Instant,
}
impl App {
    fn size(&self) -> (i32, i32) {
        self.window
            .inner_size()
            .to_logical::<i32>(self.window.scale_factor())
            .into()
    }
    fn bounds(&self) -> Rect {
        let (w, h) = self.size();
        let y = scene::content_top(self.marks);
        Rect {
            position: LogicalPosition::new(0, y).into(),
            size: LogicalSize::new(w.max(1), (h - y).max(1)).into(),
        }
    }
    fn save_session(&self) {
        if let Some(store) = &self.session {
            let snap = session::Session::capture(
                self.active,
                self.tabs.iter().map(|t| Some(t.snapshot())),
            );
            if let Err(err) = store.save(&self.profile.dir, snap) {
                eprintln!("Session save failed: {err}")
            }
        }
    }
    fn insert_tab(&mut self, index: usize, tab: session::SavedTab) {
        self.serial += 1;
        self.active = index;
        self.tabs.insert(
            index,
            Tab {
                pin: tab.pin,
                container: tab.container,
                last: Instant::now(),
                id: self.serial,
                url: tab.url,
                title: tab.title,
                submitted: None,
                view: None,
                loading: false,
            },
        );
    }
    fn new_tab(&mut self) {
        self.insert_tab(self.tabs.len(), session::SavedTab::default());
        unsafe { hs_focus() }
    }
    fn open(&mut self, text: &str) {
        self.navigate(text, false)
    }
    fn navigate(&mut self, text: &str, submitted: bool) {
        let Some(url) = to_url(text) else { return };
        let id = self.tabs[self.active].id;
        let typed = if submitted {
            history_url(&url).map(String::into_boxed_str)
        } else {
            None
        };
        if let Some(v) = &self.tabs[self.active].view {
            if let Err(e) = v.load_url(&url) {
                alert(&e.to_string())
            } else {
                self.tabs[self.active].submitted = typed;
            }
            return;
        }
        let store = self.tabs[self.active].container.as_ref().map_or_else(
            || self.profile.name.clone(),
            |n| format!("{}/container/{n}", self.profile.name),
        );
        let page = self.proxy.clone();
        let title = self.proxy.clone();
        let v = WebViewBuilder::new()
            .with_bounds(self.bounds())
            .with_devtools(true)
            .with_initialization_script(include_str!("../guard.js"))
            .with_data_store_identifier(apple_policy::store_id(&store))
            .with_navigation_handler(|u| u == "about:blank" || permitted(&u))
            .with_document_title_changed_handler(move |s| {
                let _ = title.send_event(Msg::Title(id, clean_label(&s)));
            })
            .with_on_page_load_handler(move |kind, url| {
                if permitted(&url) {
                    let _ =
                        page.send_event(Msg::Page(id, url, matches!(kind, PageLoadEvent::Started)));
                }
            })
            .build_as_child(&self.window);
        match v {
            Ok(view) => {
                let wk = view.webview();
                unsafe {
                    hs_setup(
                        std::ptr::from_ref(&*wk).cast(),
                        c(include_str!("lookup.js")).as_ptr(),
                        c(&apple_policy::rules()).as_ptr(),
                        c(&url).as_ptr(),
                    )
                }
                let t = &mut self.tabs[self.active];
                t.view = Some(view);
                t.submitted = typed;
                t.url = url;
                t.loading = true;
            }
            Err(e) => alert(&e.to_string()),
        }
    }
    fn paint(&self) {
        let (w, h) = self.size();
        let active = self.active;
        let t = &self.tabs[active];
        let dark = self
            .theme
            .resolve(|| Some(u32::from(!unsafe { hs_dark() })));
        let first = self.first;
        let badge = self.updates.badge();
        let home = t.url.is_empty();
        let frame = scene::Frame {
            w,
            h,
            show_marks: self.marks,
            proxy: false,
            loading: t.loading,
            spin: self.start.elapsed().as_secs_f32() * 300.,
            bookmarks: self
                .bookmarks
                .iter()
                .enumerate()
                .map(|(i, e)| (i, e.title.clone()))
                .collect(),
            bookmark_count: self.bookmarks.len(),
            dns: profile::Dns::System,
            profile: self.profile.label().into(),
            color: self.profile.color,
            fade: 255,
            previous_mouse: (-1, -1),
            slide: None,
            drag: self.drag.as_deref(),
            secure: t.url.starts_with("https://"),
            maximized: self.window.is_maximized(),
            blocked: 0,
            blocking: true,
            zoom: 100,
            downloads: None,
            ram: None,
            dark,
            home,
            empty: home,
            centered: false,
            installed: false,
            urban: false,
            pane: 0,
            installing: false,
            badge,
            saved: self.bookmarks.iter().any(|e| e.url == t.url),
            tabs: self
                .tabs
                .iter()
                .enumerate()
                .skip(first)
                .take(scene::visible_rows(w))
                .map(|(index, t)| scene::Row {
                    index,
                    name: t.name(),
                    sleeping: t.view.is_none() && !t.url.is_empty(),
                    muted: false,
                    audible: false,
                    pin: t.pin,
                    loading: t.loading,
                    blank: t.url.is_empty(),
                    favicon: false,
                    fraction: 1.,
                })
                .collect(),
            count: self.tabs.len(),
            active,
            mouse: (-1, -1),
            recent: self.home_recent.as_deref().unwrap_or_default(),
        };
        PAINT.with(|cell| cell.replace(Some(scene::compose(&frame))));
        let (x, y, b, l) = scene::edit_rect(scene::field(w, false, badge), false, 1., 20);
        unsafe { hs_sync(x, y, b, l, c(&t.url).as_ptr(), dark) }
    }
    fn layout(&mut self) {
        if self.tabs[self.active].url.is_empty() {
            self.home_recent
                .get_or_insert_with(|| suggest::RecentFile::new(&self.profile.dir).home_links());
        } else {
            self.home_recent = None;
        }
        if self.drag.is_none() {
            self.first =
                scene::first_visible(self.size().0, self.tabs.len(), self.active, self.first);
        }
        for (i, t) in self.tabs.iter().enumerate() {
            if let Some(v) = &t.view {
                let _ = v.set_visible(i == self.active);
                if i == self.active {
                    let _ = v.set_bounds(self.bounds());
                }
            }
        }
        self.paint()
    }
    fn check(&mut self, manual: bool) {
        if self.updates.check(manual, Instant::now()) {
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                let _ = proxy.send_event(Msg::Checked(updater::check()));
            });
        }
    }
    fn sync_history_clear(&mut self) {
        let cleared = suggest::RecentFile::new(&self.profile.dir).cleared_at();
        if self.history_cleared != cleared {
            self.history_cleared = cleared;
            if self.home_recent.take().is_some() {
                self.paint();
            }
            self.closed.clear();
            self.history.clear();
            for tab in &mut self.tabs {
                tab.submitted = None;
            }
        }
    }
    fn suggestions(&mut self, text: &str) -> Vec<suggest::Suggestion> {
        self.sync_history_clear();
        suggest::RecentFile::new(&self.profile.dir)
            .load()
            .unwrap_or_default()
            .suggest(text, &self.history, &self.bookmarks)
    }
    fn finish_drag(&mut self, cancel: bool) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        if let Some(i) = drag.finish(&mut self.tabs, &mut self.active, cancel) {
            self.active = i;
            return true;
        }
        self.paint();
        false
    }
    fn command(&mut self, s: &str) -> bool {
        self.finish_drag(true);
        let (key, arg) = s.split_once(':').unwrap_or((s, ""));
        let idx = arg.parse::<usize>().unwrap_or(self.active);
        let tab = &self.tabs[self.active];
        let view = tab.view.as_ref();
        match key {
            "click" | "double" | "middle" => {
                if let Some((x, y)) = arg.split_once(':') {
                    let point = (x.parse().unwrap_or(-1), y.parse().unwrap_or(-1));
                    let action = PAINT.with(|cell| {
                        cell.borrow()
                            .as_ref()?
                            .hits
                            .iter()
                            .rev()
                            .find(|hit| hit.has(point))
                            .map(|h| h.1.clone())
                    });
                    if let Some(cmd) = action {
                        if key == "middle" {
                            if let Some(i) = cmd
                                .strip_prefix("tab:")
                                .or_else(|| cmd.strip_prefix("close:"))
                            {
                                return self.command(&format!("close:{i}"));
                            }
                            return true;
                        }
                        if let Some(i) = cmd.strip_prefix("tab:").and_then(|n| n.parse().ok()) {
                            self.drag = scene::TabDrag::press(
                                self.size().0,
                                self.tabs.len(),
                                self.first,
                                i,
                                point.0,
                            );
                            return true;
                        }
                        return self.command(&cmd);
                    }
                    if key != "middle" && point.1 < scene::STRIP {
                        if key == "double" {
                            self.window.set_maximized(!self.window.is_maximized());
                        } else {
                            let _ = self.window.drag_window();
                        }
                    }
                }
            }
            "quit" | "window-close" => return false,
            "minimize" => self.window.set_minimized(true),
            "maximize" => self.window.set_maximized(!self.window.is_maximized()),
            "container" => prompt("Tên container", "isolate:"),
            "isolate"
                if (1..=24).contains(&arg.len())
                    && arg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') =>
            {
                let url = tab.url.clone();
                self.new_tab();
                self.tabs[self.active].container = Some(arg.to_owned());
                if permitted(&url) {
                    self.open(&url)
                }
            }
            "restore" => {
                if let Some((i, t)) = self
                    .closed
                    .pop(self.tabs.len(), self.tabs.partition_point(|t| t.pin))
                {
                    self.insert_tab(i, t);
                }
            }
            "new" => self.new_tab(),
            "tab" if idx < self.tabs.len() => self.active = idx,
            "close" if idx < self.tabs.len() && !self.tabs[idx].pin => {
                self.closed.push(idx, self.tabs[idx].snapshot());
                if self.tabs.len() == 1 {
                    self.tabs.clear();
                    return false;
                }
                self.tabs.remove(idx);
                self.active =
                    (self.active - usize::from(idx < self.active)).min(self.tabs.len() - 1);
            }
            "focus" | "search" => unsafe { hs_focus() },
            "open" | "go" => self.navigate(arg, key == "open"),
            "back" => {
                if let Some(v) = view {
                    let _ = v.go_back();
                }
            }
            "forward" => {
                if let Some(v) = view {
                    let _ = v.go_forward();
                }
            }
            "reload" => {
                if let Some(v) = view {
                    let _ = v.reload();
                }
            }
            "stop" => {
                if let Some(v) = view {
                    unsafe { hs_stop(std::ptr::from_ref(&*v.webview()).cast()) }
                }
            }
            "devtools" => {
                if let Some(v) = view {
                    v.open_devtools()
                } else {
                    alert("Mở trang web để dùng Web Inspector.")
                }
            }
            "tabs" => menu(
                self.tabs
                    .iter()
                    .enumerate()
                    .map(|(i, t)| (t.name(), format!("tab:{i}")))
                    .collect(),
            ),
            "quick" => prompt("Tìm tab, dấu trang và lịch sử phiên", "find:"),
            "find" => {
                self.sync_history_clear();
                let choices = self
                    .tabs
                    .iter()
                    .enumerate()
                    .map(|(i, t)| Choice::new(&t.name(), &t.url, Target::Tab(i), false))
                    .collect();
                let mut model = Switcher::new(choices, &self.bookmarks, &self.history);
                model.search(arg);
                let mut rows = vec![];
                while let Some(item) = model.get(rows.len()) {
                    rows.push((
                        item.title.clone(),
                        match &item.target {
                            Target::Tab(i) => format!("tab:{i}"),
                            Target::Listener(url)
                            | Target::Bookmark(url)
                            | Target::History(url) => format!("go:{url}"),
                        },
                    ));
                }
                if rows.is_empty() {
                    rows = self
                        .suggestions(arg)
                        .into_iter()
                        .map(|r| (r.title, format!("go:{}", r.url)))
                        .collect()
                }
                menu(rows)
            }
            "clear-history" => {
                if unsafe {
                    hs_alert(
                        c("Xóa lịch sử và URL gần đây của hồ sơ này?").as_ptr(),
                        true,
                    )
                } {
                    self.closed.clear();
                    self.history.clear();
                    self.home_recent = None;
                    for tab in &mut self.tabs {
                        tab.submitted = None;
                    }
                    let _ = session::Store::clear(&self.profile.dir);
                    if let Err(e) = suggest::RecentFile::new(&self.profile.dir).clear() {
                        alert(&format!("Không thể xóa URL gần đây: {e}"));
                    } else {
                        self.history_cleared =
                            suggest::RecentFile::new(&self.profile.dir).cleared_at();
                        unsafe { hs_notify_profile() };
                    }
                }
            }
            "marks" => {
                self.marks = !self.marks;
                let _ = replace(
                    &self.profile.dir.join("bookmarks-bar"),
                    if self.marks { b"1" } else { b"0" },
                );
            }
            "mark" => {
                if let Some(e) = self.bookmarks.get(idx) {
                    self.open(&e.url.clone())
                }
            }
            "bookmarks" => menu(
                self.bookmarks
                    .iter()
                    .enumerate()
                    .map(|(i, e)| (e.title.clone(), format!("mark:{i}")))
                    .collect(),
            ),
            "bookmark" if permitted(&tab.url) => {
                if let Some(i) = self.bookmarks.iter().position(|e| e.url == tab.url) {
                    self.bookmarks.remove(i);
                } else {
                    self.bookmarks.push(Entry {
                        ts: now(),
                        title: tab.name(),
                        url: tab.url.clone(),
                    });
                }
                save(&self.profile.dir.join("bookmarks.tsv"), &self.bookmarks);
            }
            "theme" => menu(
                Theme::OPTIONS
                    .iter()
                    .enumerate()
                    .map(|(i, m)| (m.label().into(), format!("mode:{i}")))
                    .collect(),
            ),
            "mode" if idx < 3 => {
                self.theme = Theme::OPTIONS[idx];
                let _ = self.theme.save(&self.profile.dir);
            }
            "profile" => {
                let mut rows: Vec<_> = Profile::list(&self.root)
                    .into_iter()
                    .map(|p| (p.label().to_string(), format!("start:{}", p.name)))
                    .collect();
                rows.extend([
                    ("Tạo hồ sơ…".into(), "create".into()),
                    ("Đổi tên hồ sơ hiện tại…".into(), "rename".into()),
                ]);
                menu(rows)
            }
            "rename" => prompt("Tên hiển thị", "rename-to:"),
            "rename-to" => {
                if let Err(e) = self.profile.rename(&self.root, arg) {
                    alert(e)
                }
            }
            "create" => prompt("Tên hồ sơ mới", "create-id:"),
            "create-id" => match Profile::create(&self.root, arg) {
                Ok(p) => return self.command(&format!("start:{}", p.name)),
                Err(e) => alert(e),
            },
            "start" => {
                if let Ok(p) = Profile::open(&self.root, arg)
                    && p.dir.is_dir()
                    && let Ok(path) = std::env::current_exe()
                {
                    let _ = std::process::Command::new(path)
                        .args(["--profile", &p.name])
                        .spawn();
                }
            }
            "menu" => menu(
                [
                    ("Tab mới   ⌘T", "new"),
                    ("Mở lại tab vừa đóng   ⇧⌘T", "restore"),
                    ("Tab container", "container"),
                    ("Tìm nhanh   ⌘K", "quick"),
                    ("Xóa lịch sử…", "clear-history"),
                    ("Dấu trang   ⇧⌘B", "marks"),
                    ("Hồ sơ", "profile"),
                    ("Giao diện", "theme"),
                    ("Mật khẩu · Keychain", "vault"),
                    ("Tiện ích", "extensions"),
                    ("Web Inspector   ⌥⌘I", "devtools"),
                    ("Kiểm tra cập nhật", "check"),
                ]
                .map(|(a, b)| (a.into(), b.into()))
                .into(),
            ),
            "vault" => {
                if let Some(site) = origin(&tab.url) {
                    unsafe {
                        hs_password(
                            c(&self.profile.name.to_ascii_lowercase()).as_ptr(),
                            c(&site).as_ptr(),
                        )
                    }
                } else {
                    alert("Chỉ lưu mật khẩu cho trang HTTPS.")
                }
            }
            "extensions" => alert(&format!(
                "Từ điển Anh – Việt ngoại tuyến · {LEX_VERSION}\nChỉ hỗ trợ từ điển tích hợp trên macOS. Không hỗ trợ tiện ích Chrome hoặc Urban VPN."
            )),
            "adblock" => alert("Bộ lọc WebKit đang bật. Bỏ qua localhost và CAPTCHA."),
            "proxy" => alert("Sử dụng cài đặt mạng của macOS."),
            "ram" | "sleep" => alert("WebKit quản lý tài nguyên các tab nền."),
            "check" => self.check(true),
            "update" => {
                if unsafe {
                    hs_alert(
                        c("Cài bản cập nhật đã xác minh và mở lại Hasaki?").as_ptr(),
                        true,
                    )
                } && let Some(r) = self.updates.download()
                {
                    let tx = self.proxy.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send_event(Msg::Ready(updater::stage(&r)));
                    });
                }
            }
            _ => {}
        }
        true
    }
}
pub fn run() {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let root = PathBuf::from(home).join("Library/Application Support/HasakiBrowser");
    let mut args = std::env::args().skip(1);
    let first = args.next();
    let named = first.as_deref() == Some("--profile");
    let name = if named {
        args.next().unwrap_or_default()
    } else {
        "Default".into()
    };
    let Ok(profile) = Profile::open(&root, &name) else {
        return;
    };
    let dir = profile.dir.clone();
    let Ok(_lease) = profile.enter(&root) else {
        return;
    };
    if profile.prepare_data(&root).is_err() {
        return;
    }
    let events = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = events.create_proxy();
    EVENTS.with(|slot| slot.replace(Some(proxy.clone())));
    let window = WindowBuilder::new()
        .with_title("Hasaki Browser")
        .with_inner_size(LogicalSize::new(1180, 760))
        .with_min_inner_size(LogicalSize::new(750, 450))
        .build(&events)
        .unwrap();
    unsafe { hs_init(window.ns_window()) }
    let mut app = App {
        session: session::Store::open(&dir, session::local).ok(),
        closed: session::Closed::default(),
        tabs: vec![],
        active: 0,
        first: 0,
        drag: None,
        serial: 0,
        window,
        proxy,
        profile,
        root,
        theme: Theme::load(&dir),
        marks: fs::read_to_string(dir.join("bookmarks-bar")).is_ok_and(|s| s == "1"),
        bookmarks: load(&dir.join("bookmarks.tsv")),
        history: vec![],
        history_cleared: suggest::RecentFile::new(&dir).cleared_at(),
        home_recent: None,
        updates: update::Updates::new(!named, Instant::now()),
        start: Instant::now(),
    };
    if let Some(saved) = app.session.as_ref().and_then(|store| store.load(&dir)) {
        for tab in saved.tabs {
            app.insert_tab(app.tabs.len(), tab)
        }
        app.active = saved.active;
    }
    if let Some(url) = if named { args.next() } else { first }
        && permitted(&url)
    {
        app.insert_tab(
            app.tabs.len(),
            session::SavedTab {
                url,
                ..Default::default()
            },
        );
    }
    if app.tabs.is_empty() {
        app.new_tab()
    }
    let initial = app.tabs[app.active].url.clone();
    if !initial.is_empty() {
        app.open(&initial)
    }
    app.layout();
    events.run(move |event, _, flow| {
        // AppKit can terminate the process from the Dock without a window close.
        if matches!(event, Event::LoopDestroyed) {
            if !matches!(flow, ControlFlow::ExitWithCode(_)) {
                app.save_session();
            }
            return;
        }
        if matches!(flow, ControlFlow::ExitWithCode(_)) {
            return;
        }
        let mut changed = true;
        match event {
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } => {
                app.sync_history_clear();
                app.home_recent = None;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.save_session();
                *flow = ControlFlow::Exit;
                return;
            }
            Event::WindowEvent {
                event:
                    WindowEvent::Resized(_)
                    | WindowEvent::ThemeChanged(_)
                    | WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                app.finish_drag(true);
            }
            Event::UserEvent(Msg::Evict(id, url)) => {
                if let Some((i, t)) = app.tabs.iter_mut().enumerate().find(|(_, t)| t.id == id)
                    && !t.pin
                    && i != app.active
                    && t.url == url
                    && !t.loading
                    && t.last.elapsed().as_secs() > 120
                {
                    t.view.take();
                }
            }
            Event::UserEvent(Msg::Cmd(cmd)) if cmd == "profile-changed" => {
                app.sync_history_clear();
                changed = false;
            }
            Event::UserEvent(Msg::Cmd(cmd)) => {
                if let Some(x) = cmd
                    .strip_prefix("drag:")
                    .or_else(|| cmd.strip_prefix("drop:"))
                {
                    changed = false;
                    if let Some(drag) = &mut app.drag
                        && let Ok(x) = x.parse()
                    {
                        let moved = drag.move_to(&mut app.tabs, &mut app.active, x, true);
                        if cmd.starts_with("drop:") {
                            changed = app.finish_drag(false);
                        } else if moved {
                            app.paint();
                        }
                    }
                } else if cmd == "cancel-drag" {
                    changed = app.finish_drag(true);
                } else if let Some(wheel) = cmd.strip_prefix("wheel:") {
                    changed = false;
                    if app.drag.is_none()
                        && let Some((dx, y)) = wheel.split_once(':')
                        && (0..scene::STRIP).contains(&y.parse().unwrap_or(-1))
                    {
                        let last = app
                            .tabs
                            .len()
                            .saturating_sub(scene::visible_rows(app.size().0));
                        app.first = app
                            .first
                            .saturating_add_signed(dx.parse().unwrap_or(0))
                            .min(last);
                        app.paint();
                    }
                } else if let Some(query) = cmd.strip_prefix("suggest:") {
                    let rows: Vec<_> = app
                        .suggestions(query)
                        .into_iter()
                        .map(|row| (row.title, row.label, row.url))
                        .collect();
                    let json = serde_json::json!(rows).to_string();
                    unsafe { hs_suggestions(c(query).as_ptr(), c(&json).as_ptr()) }
                    changed = false;
                } else if app.drag.is_some() && cmd.starts_with("middle:") {
                    changed = false;
                } else if !app.command(&cmd) {
                    app.save_session();
                    *flow = ControlFlow::Exit;
                    return;
                } else if app.drag.is_some() {
                    changed = false;
                }
            }
            Event::UserEvent(Msg::Page(id, url, started)) => {
                app.sync_history_clear();
                if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == id) {
                    tab.url = url;
                    tab.loading = started;
                    if started {
                        tab.title.clear();
                    } else {
                        let _ = suggest::RecentFile::new(&app.profile.dir).navigation(
                            tab.submitted.take().as_deref(),
                            &tab.url,
                            &tab.title,
                        );
                        app.home_recent = None;
                        if let Some(url) = history_url(&tab.url) {
                            let title = if tab.title.is_empty() || tab.url != url {
                                url.clone()
                            } else {
                                tab.title.clone()
                            };
                            app.history.insert(
                                0,
                                Entry {
                                    ts: now(),
                                    title,
                                    url,
                                },
                            );
                            app.history.truncate(300);
                        }
                    }
                }
            }
            Event::UserEvent(Msg::Title(id, s)) => {
                if let Some(t) = app.tabs.iter_mut().find(|t| t.id == id) {
                    if !t.loading && t.title.is_empty() && !s.is_empty() {
                        let _ = suggest::RecentFile::new(&app.profile.dir).update_title(&t.url, &s);
                        app.home_recent = None;
                    }
                    t.title = s;
                }
            }
            Event::UserEvent(Msg::Checked(result)) => {
                if app.updates.checked(&result, Instant::now()) {
                    match result {
                        Ok(Some(_)) => {
                            app.command("update");
                        }
                        Ok(None) => alert("Đang dùng phiên bản mới nhất."),
                        Err(e) => alert(e),
                    }
                }
            }
            Event::UserEvent(Msg::Ready(result)) => {
                app.updates.finished(Instant::now());
                match result.and_then(updater::install) {
                    Ok(()) => {
                        app.save_session();
                        *flow = ControlFlow::Exit;
                        return;
                    }
                    Err(e) => alert(e),
                }
            }
            Event::NewEvents(tao::event::StartCause::ResumeTimeReached { .. }) => {
                app.check(false);
                changed = app.tabs.iter().any(|t| t.loading);
                if app.drag.is_some() && !changed {
                    app.paint();
                }
            }
            _ => changed = false,
        }
        if changed {
            app.tabs[app.active].last = Instant::now();
            let active = &app.tabs[app.active];
            if active.view.is_none() && !active.url.is_empty() {
                let u = active.url.clone();
                app.open(&u);
            }
            if app.tabs.iter().filter(|t| t.view.is_some()).count() > 8
                && let Some(t) = app
                    .tabs
                    .iter_mut()
                    .filter(|t| {
                        t.view.is_some()
                            && !t.pin
                            && !t.loading
                            && !private_page(&t.url)
                            && t.last.elapsed().as_secs() > 120
                    })
                    .min_by_key(|t| t.last)
                && let Some(v) = &t.view
            {
                let p = app.proxy.clone();
                let id = t.id;
                let url = t.url.clone();
                let _ = v.evaluate_script_with_callback(
                    include_str!("../safe_to_sleep.js"),
                    move |s| {
                        if s.parse::<u32>().is_ok() {
                            let _ = p.send_event(Msg::Evict(id, url.clone()));
                        }
                    },
                );
            }
            app.layout()
        }
        let due = if app.drag.as_ref().is_some_and(|d| d.animating()) {
            Some(Instant::now() + std::time::Duration::from_millis(16))
        } else if app.tabs.iter().any(|t| t.loading) {
            Some(Instant::now() + std::time::Duration::from_millis(33))
        } else {
            app.updates.due
        };
        *flow = due.map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
    });
}
