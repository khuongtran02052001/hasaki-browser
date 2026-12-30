use crate::{dock, ui::*, vault};
use flyout::Anchor;
use gio::{
    scene::menu::{Item, Menu},
    *,
};
use std::{
    cell::{Cell, RefCell},
    fs,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use tao::{
    event::{ElementState, Event, MouseButton, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::{EventLoopBuilderExtWindows, IconExtWindows, WindowExtWindows},
    window::{Window, WindowBuilder},
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, Microsoft::Web::WebView2::Win32::*,
    SourceChangedEventHandler,
};
use windows_core::{BOOL, Interface};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
};
type Id = u64;
static AI_PORT: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
pub fn ai_enabled() -> bool {
    AI_PORT.get().is_some()
}
fn ai_allowed(url: &str) -> bool {
    !private_page(url) && filtering::site(url).is_some_and(|h| filtering::local(&h))
}
include!("frontend.rs");
pub struct Tab {
    id: Id,
    opener: Option<Id>,
    container: Option<String>,
    pub warm: bool,
    generation: u64,
    pub view: Option<WebView>,
    pub url: String,
    submitted: Option<Box<str>>,
    title: String,
    pub pin: bool,
    pub muted: bool,
    pub audible: bool,
    pub zoom: u32,
    detaching: bool,
    pub loading: bool,
    navigation: u64,
    icon_epoch: u64,
    pub favicon: Option<favicon::Favicon>,
    motion: Option<Motion>,
    last: Instant,
    probe: Option<Instant>,
    hold: Option<Instant>,
    scroll: u32,
    pub blocked: Rc<Cell<u32>>,
    http: Rc<RefCell<Option<String>>>,
}
impl Tab {
    pub fn label(&self) -> String {
        if self.url.contains("/finish_google_sso") && figma::callback(&self.url) {
            return "Figma · Đăng nhập".into();
        }
        if let Some(name) = &self.container {
            return format!(
                "[{}] {}",
                name.trim_start_matches("FE-"),
                if self.title.is_empty() {
                    &self.url
                } else {
                    &self.title
                }
            );
        }
        if !self.title.is_empty() {
            self.title.clone()
        } else if self.url.is_empty() {
            "Hasaki · Tab mới".into()
        } else {
            self.url.clone()
        }
    }
}
enum Ev {
    Dock(u64, dock::Message),
    Cmd(String),
    External(String),
    Detached(Id, String, bool),
    Key(Id, String),
    Source(Id),
    Blocked(Id),
    Title(Id, String),
    Load(Id, u64, Option<bool>),
    IconChanged(Id),
    Icon(Id, u64, Vec<u8>),
    Frame,
    Audio(Id),
    Zoom(Id, u32),
    Change(FrameChange),
    Dismiss,
    Activity(bool, bool),
    ProcessExit(Id, bool),
    Suggest(bool, isize),
    Pick(usize, usize),
    New(Id, String, bool),
    Popup(Id),
    ClosePopup(Id),
    Plain(Id, String, String),
    PanelFailed(Id, i32),
    PanelChecked(Id, Option<bool>),
    UrbanDownloaded(Result<Vec<u8>, &'static str>),
    CheckedRelease(update::Result<Option<update::Release>>),
    ReleaseProgress(u8),
    ReleaseReady(update::Result<update::install::Prepared>),
    Warm(Id, u64, bool),
    Capture(Id, u64, String),
    Probe(Id, u64, String),
    Downloads,
}
pub struct App {
    dock: Option<Box<dock::Dock>>,
    dock_generation: u64,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub addr: Address,
    tips: tips::Tips,
    restore_edit: bool,
    dropdown: omni::Dropdown,
    inline: Option<suggest::Completion>,
    pub bookmarks: Vec<Entry>,
    pub home_recent: Option<Vec<(String, String)>>,
    pub show_marks: bool,
    pub mouse: (i32, i32),
    window: Window,
    minimized: Option<Instant>,
    eco: bool,
    dual: Option<WebView>,
    split: scene::Split,
    ctx: WebContext,
    proxy: EventLoopProxy<Ev>,
    next_id: Id,
    history: Vec<Entry>,
    history_cleared: Option<std::time::SystemTime>,
    downloads: Vec<Download>,
    incoming: Rc<RefCell<Vec<Download>>>,
    download_due: Option<Instant>,
    dir: PathBuf,
    hits: Vec<Hit>,
    closed: session::Closed,
    session: Option<session::Store>,
    pub limit: usize,
    pub budget: usize,
    pub dark: bool,
    theme: theme::Theme,
    pub filter: Rc<filtering::Guard>,
    pub profile: profile::Profile,
    pub network: profile::Network,
    hover_start: Option<Instant>,
    pub previous_mouse: (i32, i32),
    sliding: Option<(i32, Instant)>,
    pub drag: Option<Box<scene::TabDrag>>,
    timer: bool,
    pub epoch: Instant,
    profile_lock: profile::Lease,
    pub first: usize,
    pub installing: bool,
    pub updates: update::Updates,
    running: Option<update::install::Running>,
    panel: Option<(Id, WebView)>,
    urban_panel: bool,
    panel_check: Option<(Instant, bool)>,
    measurement: Option<measure::Session>,
    root: PathBuf,
    remember: bool,
    extension_warning: bool,
    next_tick: Instant,
    ram_due: Instant,
    pub ram_mb: Option<usize>,
    clip: Option<vault::Clip>,
    dictionary_id: Option<String>,
    addons: addons::Catalog,
    dirty_history: bool,
}
fn key(v: u32) -> Option<String> {
    let down = |vk| unsafe { GetKeyState(vk as i32) < 0 };
    let (ctrl, alt, shift) = (down(VK_CONTROL), down(VK_MENU), down(VK_SHIFT));
    shortcut(v, ctrl, alt, shift)
}
fn shell_key(in_edit: bool, vk: u32, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    match vk {
        13 if in_edit && alt => Some("queue".into()),
        13 if in_edit => Some("enter".into()),
        27 => Some("escape".into()),
        38 if in_edit => Some("up".into()),
        40 if in_edit => Some("down".into()),
        _ => shortcut(vk, ctrl, alt, shift),
    }
}
fn shortcut(v: u32, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    let k = if ctrl && !alt {
        match v {
            9 if shift => "prev",
            9 => "next",
            84 if shift => "restore",
            84 => "new",
            87 | 115 => "close",
            76 => "focus",
            68 if shift => "dock",
            68 => "bookmark",
            66 if shift => "bookmark-bar",
            72 => "history",
            74 => "downloads",
            82 if shift => "hard",
            70 if shift => "fe",
            70 => "find",
            187 | 107 => "zoom-in",
            189 | 109 => "zoom-out",
            48 | 96 => "zoom-reset",
            82 => "reload",
            75 if shift => "vault",
            75 => "quick",
            66 => "tabs",
            80 if shift => "shield",
            83 if shift => "sleep",
            73 if shift => "devtools",
            69 if shift => "extensions",
            49..=57 => return Some(format!("nth:{}", v - 48)),
            _ => return None,
        }
    } else if alt && !ctrl {
        match v {
            70 => "menu",
            37 => "back",
            39 => "forward",
            _ => return None,
        }
    } else if v == 121 && !alt && !ctrl && !shift {
        "menu"
    } else if v == 123 && !alt && !ctrl {
        "devtools"
    } else if v == 116 {
        "reload"
    } else {
        return None;
    };
    Some(k.into())
}
pub(crate) fn core(v: &WebView) -> windows_core::Result<ICoreWebView2> {
    unsafe { v.controller().CoreWebView2() }
}
fn playing(v: &WebView) -> bool {
    let mut b = BOOL(0);
    unsafe {
        core(v)
            .and_then(|c| c.cast::<ICoreWebView2_8>())
            .and_then(|c| c.IsDocumentPlayingAudio(&mut b))
            .is_err()
            || b.as_bool()
    }
}
include!("tabs.rs");
include!("downloads.rs");
include!("web_controls.rs");
include!("actions.rs");
include!("motion.rs");
include!("tab_events.rs");
include!("popup.rs");
include!("profiles.rs");
include!("network.rs");
include!("updates.rs");
fn attach(v: &WebView, id: Id, p: EventLoopProxy<Ev>) -> windows_core::Result<()> {
    let c = core(v)?;
    let mut token = 0;
    unsafe {
        crate::privacy::attach(v)?;
        watch_process(&c, id, p.clone())?;
        c.Settings()?.SetIsStatusBarEnabled(true)?;
        watch_popups(&c, id, p.clone())?;
        let p1 = p.clone();
        c.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |_, _| {
                let _ = p1.send_event(Ev::Source(id));
                Ok(())
            })),
            &mut token,
        )?;
        v.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                    a.KeyEventKind(&mut kind)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    {
                        let mut vk = 0;
                        a.VirtualKey(&mut vk)?;
                        if let Some(cmd) = key(vk) {
                            a.SetHandled(true)?;
                            let _ = p.send_event(Ev::Key(id, cmd));
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}
impl App {
    pub fn hwnd(&self) -> HWND {
        self.window.hwnd() as HWND
    }
    pub fn size(&self) -> (i32, i32, f64) {
        let d = self.window.scale_factor();
        let s = self.window.inner_size().to_logical::<i32>(d);
        (s.width, s.height, d)
    }
    pub fn pane_width(&self) -> i32 {
        if self.panel.is_some() {
            self.panel_size()
        } else {
            0
        }
    }
    pub fn maximized(&self) -> bool {
        self.window.is_maximized()
    }
    fn panel_size(&self) -> i32 {
        let (w, h, _) = self.size();
        scene::panel_bounds(w, h, self.show_marks).2
    }
    fn panel_bounds(&self) -> Rect {
        let (w, h, _) = self.size();
        self.web_rect(scene::panel_bounds(w, h, self.show_marks))
    }
    fn pixels(&self, area: scene::Box2) -> scene::Box2 {
        let client = self.window.inner_size();
        scene::client_pixels(
            area,
            self.window.scale_factor(),
            (client.width, client.height),
        )
    }
    fn web_rect(&self, area: scene::Box2) -> Rect {
        let (x, y, w, h) = self.pixels(area);
        Rect {
            position: PhysicalPosition::new(x, y).into(),
            size: PhysicalSize::new(w.max(1) as u32, h.max(1) as u32).into(),
        }
    }
    fn web_area(&self) -> scene::Box2 {
        let (w, h, _) = self.size();
        let top = scene::content_top(self.show_marks);
        (0, top, (w - self.pane_width()).max(1), (h - top).max(1))
    }
    fn page_area(&self) -> scene::Box2 {
        let area = self.web_area();
        self.dock.as_ref().map_or(area, |dock| dock.split(area).0)
    }
    fn bounds(&self) -> Rect {
        let area = self.page_area();
        self.web_rect(if self.dual.is_some() {
            self.split.bounds(area).0
        } else {
            area
        })
    }
    fn position_views(&self, moved: bool) {
        if self.window.is_minimized() {
            return;
        }
        if let Some((_, panel)) = &self.panel {
            let _ = panel.set_bounds(self.panel_bounds());
        }
        if let Some(v) = &self.dual {
            let _ = v.set_bounds(self.web_rect(self.split.bounds(self.page_area()).1));
        }
        if let Some(v) = self.view() {
            let _ = v.set_bounds(self.bounds());
        }
        if moved {
            for v in self
                .view()
                .into_iter()
                .chain(self.dual.iter())
                .chain(self.panel.as_ref().map(|(_, v)| v))
            {
                unsafe {
                    let _ = v.controller().NotifyParentWindowPositionChanged();
                }
            }
        }
        // Place last to preserve sibling order when WebView2 is shown or recreated.
        if let Some(dock) = &self.dock {
            dock.layout(dock.split(self.web_area()).1.map(|area| self.pixels(area)));
        }
    }
    fn toggle_dock(&mut self) {
        if self.dock.take().is_none() {
            let Some(webview) = self.view() else {
                info(
                    self.hwnd(),
                    "Mở một trang web trước khi bật Hasaki Dev Dock.",
                );
                return;
            };
            let proxy = self.proxy.clone();
            let generation = self.dock_generation.wrapping_add(1);
            let send = Rc::new(move |msg| {
                let _ = proxy.send_event(Ev::Dock(generation, msg));
            });
            let Some(dock) = dock::Dock::open(webview, self.hwnd(), self.dark, &self.dir, send)
            else {
                info(self.hwnd(), "Không kết nối được Dev Dock với WebView2.");
                return;
            };
            self.dock_generation = generation;
            self.dock = Some(Box::new(dock));
        }
        self.layout();
    }
    fn recent_enabled(&self) -> bool {
        self.measurement.is_none() && !self.urban_enabled() && !self.urban_panel
    }
    fn sync_home_recent(&mut self) {
        if self.tab().url.is_empty() && self.recent_enabled() {
            self.home_recent
                .get_or_insert_with(|| crate::privacy::recent(&self.dir).home_links());
        } else {
            self.home_recent = None;
        }
    }
    fn suggest(&mut self, focus: bool, serial: isize) {
        if !self.addr.editing() || unsafe { GetForegroundWindow() } != self.hwnd() {
            self.dropdown.hide();
            return;
        }
        let text = self.addr.text();
        let query = if focus && text == self.tab().url {
            ""
        } else {
            &text
        };
        let rows = if self.recent_enabled() {
            self.sync_history_clear();
            let recent = crate::privacy::recent(&self.dir).load().unwrap_or_default();
            if !focus {
                self.inline = (serial != 0)
                    .then(|| recent.inline(query, &self.history, &self.bookmarks))
                    .flatten()
                    .filter(|c| self.addr.complete(serial, query, &c.display));
            }
            recent.suggest(query, &self.history, &self.bookmarks)
        } else {
            self.inline = None;
            suggest::suggest(query, &[], &self.bookmarks)
        };
        self.dropdown
            .show(self.hwnd(), self.addr.area, self.size().2, self.dark, rows);
    }
    fn activity(&mut self, active: bool, was_editing: bool) {
        self.mouse = (-1, -1);
        self.previous_mouse = self.mouse;
        self.hover_start = None;
        if !active {
            self.dropdown.hide();
            self.restore_edit = was_editing;
            self.redraw();
            return;
        }
        self.sync_history_clear();
        let hwnd = self.hwnd();
        if unsafe {
            GetForegroundWindow() != hwnd || IsIconic(hwnd) != 0 || IsWindowEnabled(hwnd) == 0
        } {
            return;
        }
        // Activation is posted asynchronously. Only invalidate the visible
        // shortcuts if this activation is still current and layout reloads them.
        self.home_recent = None;
        self.layout();
        for view in self
            .view()
            .into_iter()
            .chain(self.dual.iter())
            .chain(self.panel.as_ref().map(|(_, view)| view))
        {
            unsafe {
                let controller = view.controller();
                let _ = controller.NotifyParentWindowPositionChanged();
                let _ = controller.SetIsVisible(true);
            }
        }
        let focus = unsafe { GetFocus() };
        if focus.is_null() || focus == hwnd {
            if self.restore_edit || self.view().is_none() {
                self.addr.restore_focus();
            } else if let Some(v) = self.view() {
                let _ = v.focus();
            }
        }
        self.restore_edit = false;
        unsafe {
            use windows_sys::Win32::Graphics::Gdi::*;
            RedrawWindow(
                hwnd,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
        }
    }
    pub fn strip_layout(&self) -> scene::StripLayout {
        scene::StripLayout::new(self.size().0, self.tabs.len(), self.pins())
    }
    fn layout(&mut self) {
        self.dropdown.hide();
        self.sync_home_recent();
        let (w, _, d) = self.size();
        if self.drag.is_none() {
            self.first = self.strip_layout().reveal(self.active, self.first);
        }

        let center = if self.tab().url.is_empty() {
            scene::search(
                w - self.pane_width(),
                self.size().1,
                scene::content_top(self.show_marks),
            )
        } else {
            None
        };
        self.addr.layout(
            w,
            d,
            self.urban_enabled() || self.installing,
            self.updates.badge(),
            center,
            self.tab().zoom,
        );
        self.position_views(false);
        self.redraw();
    }
    fn redraw(&self) {
        self.window.request_redraw()
    }
    fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    fn view(&self) -> Option<&WebView> {
        self.tab().view.as_ref()
    }
    fn idx(&self, id: Id) -> Option<usize> {
        self.tabs
            .iter()
            .position(|t| t.id == id && t.view.is_some())
    }
    fn push(&mut self, url: String) {
        self.finish_drag(true);
        self.next_id += 1;
        self.tabs.push(Tab {
            id: self.next_id,
            opener: None,
            container: None,
            warm: false,
            generation: 0,
            view: None,
            url,
            submitted: None,
            title: String::new(),
            pin: false,
            muted: false,
            audible: false,
            zoom: 100,
            detaching: false,
            loading: false,
            navigation: 0,
            icon_epoch: 0,
            favicon: None,
            motion: None,
            last: Instant::now(),
            probe: None,
            hold: None,
            scroll: 0,
            blocked: Rc::new(Cell::new(0)),
            http: Rc::new(RefCell::new(None)),
        })
    }
    fn new_tab(&mut self, url: String) {
        if !url.is_empty() && !permitted(&url) {
            return;
        }
        self.push(url);
        self.select(self.tabs.len() - 1);
        self.begin_open();
    }
    fn make(&mut self, id: Id, url: &str) -> Result<WebView, Box<dyn std::error::Error>> {
        self.build_view(id, url, self.active, None)
    }
    fn build_view(
        &mut self,
        id: Id,
        url: &str,
        tab: usize,
        popup: Option<&ICoreWebView2NewWindowRequestedEventArgs>,
    ) -> Result<WebView, Box<dyn std::error::Error>> {
        if ai_enabled() && !ai_allowed(url) {
            return Err("AI chỉ dùng localhost".into());
        }
        let container = if filtering::extension_url(url) {
            None
        } else {
            self.tabs[tab].container.clone()
        };
        let isolated = container.is_some();
        let mut flags = self.network.browser_args();
        if let Some(port) = AI_PORT.get() {
            flags.push_str(&format!(
                " --remote-debugging-port={port} --remote-debugging-address=127.0.0.1"
            ));
        }
        let p = || self.proxy.clone();
        let p2 = p();
        let local_html = url.starts_with("file:///").then(|| url.to_owned());
        let trusted_panel = filtering::extension_url(url);
        if trusted_panel
            && !self
                .addons
                .enabled()
                .any(|a| a.popup_url().as_deref() == Some(url))
        {
            return Err("Bảng tiện ích chưa được bật trong hồ sơ này.".into());
        }
        let bounds = if trusted_panel {
            self.panel_bounds()
        } else {
            self.bounds()
        };
        let allowed = self.tabs[tab].http.clone();
        let source = Rc::new(RefCell::new(url.to_owned()));
        let page = source.clone();
        let count = if trusted_panel {
            Rc::new(Cell::new(0))
        } else {
            self.tabs[tab].blocked.clone()
        };
        let reset = count.clone();
        let plain = allowed.clone();
        let navigate = p();

        let linked = popup.is_some();
        let env = if linked {
            Some(self.view().ok_or("Missing opener")?.environment())
        } else {
            self.tabs
                .iter()
                .find_map(|t| t.view.as_ref().map(|v| v.environment()))
                .or_else(|| self.panel.as_ref().map(|(_, v)| v.environment()))
        };
        let new_environment = env.is_none();
        let mut b = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_bounds(bounds)
            .with_background_color(background(self.dark))
            .with_focused(false)
            .with_visible(false)
            .with_hotkeys_zoom(true)
            .with_devtools(true)
            .with_autoplay(false)
            // Override Wry's default switch list so SmartScreen is not switched off.
            .with_additional_browser_args(flags)
            .with_browser_extensions_enabled(
                !ai_enabled()
                    && (!self.addons.dictionary_off || self.addons.enabled().next().is_some()),
            )
            .with_navigation_handler(move |u| {
                if ai_enabled() && !ai_allowed(&u) {
                    return false;
                }
                if trusted_panel {
                    return urban::panel_navigation(&page.borrow(), &u);
                }
                if local_html.as_deref() == Some(u.as_str()) || (linked && u == "about:blank") {
                    return true;
                }
                if !permitted(&u) {
                    return false;
                }
                if let Some(site) = http_origin(&u) {
                    if allowed.borrow().as_deref() != Some(site.as_str()) {
                        let _ = navigate.send_event(Ev::Plain(id, site, u));
                        return false;
                    }
                } else {
                    allowed.borrow_mut().take();
                }
                page.replace(u);
                reset.set(0);
                true
            })
            .with_document_title_changed_handler(move |s| {
                let _ = p2.send_event(Ev::Title(id, clean_label(&s)));
            });
        if ai_enabled() {
            b = b.with_initialization_script(format!(
                "Object.defineProperty(window,'__hasakiDevId',{{value:{id}}})"
            ));
        }
        if !trusted_panel {
            b = b.with_initialization_script(include_str!("guard.js"));
        }
        if let Some(name) = container {
            b = b.with_profile_name(name);
        }
        if let Some(e) = env {
            b = b.with_environment(e)
        }
        let v = b.build_as_child(&self.window)?;
        set_background(&v, self.dark);
        if !trusted_panel {
            let tab = &self.tabs[tab];
            let _ = watch_controls(&v, id, self.proxy.clone());
            if tab.muted {
                unsafe {
                    core(&v)?.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
                }
            }
            if tab.zoom != 100 {
                unsafe {
                    v.controller().SetZoomFactor(f64::from(tab.zoom) / 100.)?;
                }
            }
        }
        attach(&v, id, self.proxy.clone())?;
        if !trusted_panel {
            tab_events(&v, id, self.proxy.clone())?;
        }
        // No Navigate before SetNewWindow. WebView2 binds the new window to
        // the original JS WindowProxy and performs the requested navigation.
        if let Some(request) = popup {
            let child = core(&v)?;
            let events = self.proxy.clone();
            let mut token = 0;
            unsafe {
                child.add_WindowCloseRequested(
                    &webview2_com::WindowCloseRequestedEventHandler::create(Box::new(
                        move |_, _| {
                            let _ = events.send_event(Ev::ClosePopup(id));
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                request.SetNewWindow(&child)?;
            }
        }
        // A profile keeps its normal filtering rules. Extension panels bypass them.
        if filtering::intercept_view(false, url) {
            let notifier = self.proxy.clone();
            crate::intercept::attach(&v, self.filter.clone(), source, plain, count, move || {
                let _ = notifier.send_event(Ev::Blocked(id));
            })?;
        }
        self.watch_downloads(&v, id)?;
        if !isolated
            && !ai_enabled()
            && !self.addons.dictionary_off
            && (self.dictionary_id.is_none() || new_environment)
            && !trusted_panel
        {
            match crate::extension::translate(&v, dictionary_root(&self.root, &self.dir)) {
                Ok(id) => self.dictionary_id = Some(id),
                Err(e) if !self.extension_warning => {
                    self.extension_warning = true;
                    info(
                        self.hwnd(),
                        &format!(
                            "WebView2 không nạp được Tra nhanh. Hãy cập nhật WebView2 Evergreen.\n{e}"
                        ),
                    );
                }
                _ => {}
            }
        }
        if !isolated
            && !ai_enabled()
            && self.addons.enabled().next().is_some()
            && (new_environment
                || !self
                    .tabs
                    .iter()
                    .any(|t| t.container.is_none() && t.view.is_some()))
        {
            self.load_addons(&v)?;
        }
        if trusted_panel {
            if !self
                .addons
                .enabled()
                .any(|a| a.popup_url().as_deref() == Some(url))
            {
                return Err("Không nạp được bảng tiện ích của hồ sơ này.".into());
            }
            let notifier = self.proxy.clone();
            unsafe {
                let mut token = 0;
                core(&v)?.add_NavigationCompleted(
                    &webview2_com::NavigationCompletedEventHandler::create(Box::new(
                        move |_, args| {
                            if let Some(a) = args {
                                let mut ok = BOOL(0);
                                a.IsSuccess(&mut ok)?;
                                if !ok.as_bool() {
                                    let mut code = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                                    a.WebErrorStatus(&mut code)?;
                                    if code != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                                        let _ = notifier.send_event(Ev::PanelFailed(id, code.0));
                                    }
                                }
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
            }
            // Navigate through WebView2 directly. No URL dispatch via the browser address field.
            unsafe {
                core(&v)?.Navigate(&windows_core::HSTRING::from(url))?;
            }
        } else if !linked {
            v.load_url(url)?;
        }
        Ok(v)
    }
    fn select(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let reattach = self.active != i && self.dock.as_ref().is_some_and(|d| d.attached());
        if self.active != i {
            self.dual.take();
            self.dock.take();
        }
        if self.active != i
            && let Some(prev) = self.tabs.get_mut(self.active)
        {
            prev.last = Instant::now();
            prev.probe = None;
            prev.generation += 1;
            if let Some(v) = &prev.view {
                let _ = v.set_visible(false);
                if !prev.pin {
                    let _ = v.set_memory_usage_level(MemoryUsageLevel::Low);
                }
            }
        }
        if self.active != i {
            self.sliding = self.stripe_origin();
        }
        self.active = i;
        self.tabs[i].warm = false;
        self.inline = None;
        self.restore_edit = false;
        self.addr.centered = self.tab().url.is_empty();
        self.layout();
        if !self.tab().url.is_empty() {
            clear_page(self);
        }
        self.auto();
        {
            let t = &mut self.tabs[i];
            t.last = Instant::now();
            t.probe = None;
            t.hold = None;
            t.generation += 1;
        }
        let url = self.tab().url.clone();
        self.addr.set(&url);
        if !url.is_empty() && self.view().is_none() {
            self.next_id += 1;
            let id = self.next_id;
            self.tabs[i].id = id;
            match self.make(id, &url) {
                Ok(view) => {
                    self.tabs[i].view = Some(view);
                    self.tabs[i].loading = true;
                }
                Err(e) => {
                    let help = "Không mở được trang. Kiểm tra WebView2 Evergreen Runtime.";
                    info(self.hwnd(), &format!("{help}\n\n{e}"));
                }
            }
        }
        if let Some(v) = self.view() {
            resume(v);
            let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
            if v.set_bounds(self.bounds()).is_err() || v.set_visible(true).is_err() {
                self.process_exit(self.tab().id, false);
                return;
            }
            if unsafe { GetForegroundWindow() } == self.hwnd() {
                let _ = v.focus();
            }
        } else {
            self.addr.focus()
        }
        if reattach && self.view().is_some() {
            // A fresh CDP session owns this tab. Ignore delayed events from its predecessor.
            self.toggle_dock();
        }
        self.update();
    }
    fn sync_native_theme(&self) {
        // Tao also handles WM_SETTINGCHANGE. Pin it to the resolved color so it
        // cannot overwrite an explicit profile choice while painting the frame.
        use tao::window::Theme::{Dark, Light};
        self.window
            .set_theme(Some(if self.dark { Dark } else { Light }));
        let [_, red, green, blue] = scene::palette(self.dark).side.to_be_bytes();
        self.window
            .set_background_color(Some((red, green, blue, 255)));
        self.addr.theme(self.dark);
    }
    fn apply_theme(&mut self) {
        let dark = self.theme.dark();
        if self.dark == dark {
            return;
        }
        self.dark = dark;
        self.sync_native_theme();
        for view in self
            .tabs
            .iter()
            .filter_map(|t| t.view.as_ref())
            .chain(self.dual.iter())
            .chain(self.panel.as_ref().map(|(_, v)| v))
        {
            set_background(view, dark);
        }
        if let Some(dock) = &self.dock {
            dock.theme(dark);
        }
        self.dropdown.hide();
        self.redraw();
    }
    fn update(&self) {
        if self.tabs.is_empty() {
            return;
        }
        if let Some(port) = AI_PORT.get() {
            self.window
                .set_title(&format!("Hasaki Browser Dev CDP {port}"));
            self.redraw();
            return;
        }
        self.window.set_title(&format!(
            "{}  ·  Hasaki Browser v{}  ·  {}",
            self.tab().label(),
            update::VERSION,
            self.profile.label()
        ));
        self.redraw();
    }
    fn confirm_close(&mut self, whole_window: bool) -> bool {
        close_prompt(self.tabs.len(), whole_window).is_none_or(|message| {
            let (title, body) = message
                .split_once("\n\n")
                .unwrap_or((&message, "Nội dung chưa lưu có thể mất."));
            self.stop_frames();
            close_dialog(self.hwnd(), title, body, self.dark, self.size().2)
        })
    }
    fn close_tab(&mut self, i: usize) -> bool {
        self.finish_drag(true);
        if i >= self.tabs.len()
            || self.tabs[i].closing()
            || self.tabs[i].pin
            || self.tabs[i].detaching
        {
            return true;
        }
        if self.tabs.iter().filter(|t| !t.closing()).count() == 1 {
            self.stop_frames();
            if !close_dialog(
                self.hwnd(),
                "Đóng tab cuối cùng?",
                "Cửa sổ sẽ đóng. Nội dung chưa lưu có thể mất.",
                self.dark,
                self.size().2,
            ) {
                return true;
            }
        }
        if self.tabs[i].opener.is_none() && !ai_enabled() {
            let slot = self.tabs[..i].iter().filter(|t| !t.closing()).count();
            self.closed.push(slot, self.tabs[i].snapshot());
        }
        if i == self.active && self.dock.take().is_some() {
            self.layout();
        }
        if !animations_enabled() {
            if self.tabs.len() == 1 {
                self.tabs.clear();
                return false;
            }
            self.remove_tab(i);
            self.layout();
            return true;
        }
        let initial = self.tabs[i].fraction();
        self.tabs[i].motion = Some(Motion {
            started: Instant::now(),
            closing: true,
            initial,
        });
        true
    }
    fn remove_tab(&mut self, i: usize) {
        self.dual.take();
        let current = self.active;
        if i == current {
            self.dock.take();
        }
        let t = self.tabs.remove(i);
        self.first = self.first.min(self.strip_layout().last());
        let parent = t.opener.and_then(|id| self.idx(id));
        drop(t);
        debug_assert!(!self.tabs.is_empty());
        self.active = (current - usize::from(i < current)).min(self.tabs.len() - 1);
        if i == current {
            self.select(parent.unwrap_or(self.active))
        } else {
            self.update()
        }
    }
    fn go(&mut self, s: &str) {
        if self.dual.take().is_some() {
            self.layout();
        }
        let Some(url) = to_url(s) else {
            info(
                self.hwnd(),
                "Chỉ hỗ trợ địa chỉ HTTP, HTTPS và từ khóa tìm kiếm.",
            );
            return;
        };
        let submitted = if self.recent_enabled() {
            history_url(&url).map(String::into_boxed_str)
        } else {
            None
        };
        if let Some(v) = self.view() {
            if v.load_url(&url).is_err() {
                info(self.hwnd(), "Không thể tải địa chỉ này.");
                return;
            }
            let _ = v.focus();
            self.addr.set(&self.tab().url);
            self.tabs[self.active].scroll = 0;
        } else {
            let t = &mut self.tabs[self.active];
            t.url = url;
            t.title.clear();
            t.scroll = 0;
            self.select(self.active);
        }
        if self.view().is_some() {
            self.tabs[self.active].submitted = submitted;
        }
    }
    fn source(&mut self, id: Id) {
        let Some(i) = self.idx(id) else { return };
        let t = &mut self.tabs[i];
        let Some(mut url) = t.view.as_ref().and_then(|v| v.url().ok()) else {
            return;
        };
        if !permitted(&url) {
            return;
        }
        // Keep the original navigation inside WebView2. The chrome, address
        // field and tab switcher never need the authorization response.
        if figma::callback(&url)
            && let Some(end) = url.find(['?', '#'])
        {
            url.truncate(end);
        }
        if url != t.url {
            t.title.clear();
            t.generation += 1;
            t.probe = None;
            t.scroll = 0;
        }
        t.url = url;
        if i == self.active && !self.addr.editing() && !self.restore_edit {
            self.addr.set(&t.url)
        }
        self.update();
    }
    fn record(&mut self, i: usize) {
        self.sync_history_clear();
        let submitted = self.tabs[i].submitted.take();
        // A popup opened blank can become a regular document. Stop keeping
        // the opener awake and restore ordinary history for that tab.
        if self.tabs[i].opener.is_some()
            && !figma::sign_in_target(&self.tabs[i].url)
            && smoke_origin(&self.tabs[i].url).is_none()
        {
            self.tabs[i].opener = None;
        }
        let t = &self.tabs[i];
        if t.opener.is_some() || !self.recent_enabled() {
            return;
        }
        let _ =
            crate::privacy::recent(&self.dir).navigation(submitted.as_deref(), &t.url, &t.title);
        if private_page(&t.url) {
            return;
        }
        if self.history.last().is_none_or(|e| e.url != t.url) {
            self.history.push(Entry {
                ts: now(),
                url: t.url.clone(),
                title: t.title.clone(),
            });
            let over = self.history.len().saturating_sub(500);
            self.history.drain(..over);
            self.dirty_history = true;
        }
    }
    fn flush(&mut self) {
        if self.dirty_history {
            if self.remember {
                let saved = crate::privacy::recent(&self.dir).lock().is_ok_and(|_lock| {
                    self.sync_history_clear();
                    !self.dirty_history || crate::privacy::persist(&self.dir, &self.history).is_ok()
                });
                if !saved {
                    info(self.hwnd(), "Không lưu được lịch sử DPAPI.");
                }
            }
            self.dirty_history = false;
        }
    }
    fn protected(&self, t: &Tab) -> bool {
        t.pin
            || t.detaching
            || t.audible
            || t.opener.is_some()
            || self.tabs.iter().any(|child| child.opener == Some(t.id))
            || t.loading
            || t.hold.is_some_and(|end| end > Instant::now())
            || self.downloads.iter().any(|d| d.id == t.id && d.running())
            || matches!(
                origin(&t.url).as_deref(),
                Some(
                    "https://passwords.google.com"
                        | "https://vault.bitwarden.com"
                        | "https://vault.bitwarden.eu"
                        | "https://meet.google.com"
                        | "https://teams.microsoft.com"
                )
            )
    }
    fn trim(&mut self, force: bool) {
        if ai_enabled() || self.limit == 0 && !force {
            return;
        }
        self.auto();
        if !force && self.tabs.iter().any(|t| t.probe.is_some()) {
            return;
        }
        let pages = self
            .tabs
            .iter()
            .map(|t| Page {
                id: t.id,
                inactive_secs: t.last.elapsed().as_secs(),
                live: t.view.is_some(),
                protected: self.protected(t)
                    || t.probe.is_some()
                    || (!force && t.last.elapsed().as_secs() < 35),
            })
            .collect::<Vec<_>>();
        for id in candidates(&pages, self.tab().id, self.budget, force) {
            let Some(i) = self.idx(id) else { continue };
            let t = &mut self.tabs[i];
            if let Some(v) = &t.view {
                if playing(v) {
                    t.hold = Some(Instant::now() + Duration::from_secs(20));
                    continue;
                }
                resume(v);
                t.warm = false;
                let p = self.proxy.clone();
                let generation = t.generation;
                let ok = v.evaluate_script_with_callback(
                    include_str!("safe_to_sleep.js"),
                    move |result| {
                        let _ = p.send_event(Ev::Probe(id, generation, result));
                    },
                );
                if ok.is_ok() {
                    t.probe = Some(Instant::now());
                }
            }
        }
    }
    fn finish_probe(&mut self, id: Id, g: u64, value: String) {
        let Some(i) = self.idx(id) else { return };
        if self.active == i || self.tabs[i].generation != g || self.tabs[i].probe.is_none() {
            return;
        }
        self.tabs[i].probe = None;
        if self.protected(&self.tabs[i]) {
            return;
        }
        let t = &mut self.tabs[i];
        let Some(v) = &t.view else { return };
        if v.url().ok().as_deref() != Some(t.url.as_str()) || playing(v) {
            return;
        }
        if let Ok(y) = value.parse::<u32>() {
            t.scroll = y;
            // Dropping Wry's child closes ICoreWebView2Controller and its HWND.
            t.audible = false;
            t.view.take();
            self.redraw();
        } else {
            t.hold = Some(Instant::now() + Duration::from_secs(30));
        }
    }
    fn measurement_tick(&mut self) {
        if let Some(session) = self.measurement.as_ref() {
            if self.limit == 0 && session.signal("balance").is_file() {
                self.limit = measure::TARGET;
                self.budget = measure::TARGET;
            }
            let count = self
                .tabs
                .iter()
                .filter(|t| t.view.is_some() && !t.loading)
                .count();
            let valid =
                self.tabs.len() == measure::TABS && self.tabs.iter().all(|t| t.url == session.url);
            let status = format!(
                "{} {} {} {}",
                self.tabs.len(),
                count,
                self.limit,
                valid as u8
            );
            let _ = replace(&session.signal("counts"), status.as_bytes());
        }
    }
    // Attach to the existing event loop. Never poll on a worker or wake
    // a minimized/background window just to refresh the number.
    fn sample_ram(&mut self) -> Option<Instant> {
        if Instant::now() < self.ram_due {
            return Some(self.ram_due);
        }
        if self.measurement.is_some()
            || self.window.is_minimized()
            || unsafe { GetForegroundWindow() } != self.hwnd()
        {
            return None;
        }
        let now = Instant::now();
        if now >= self.ram_due {
            self.ram_due = now + Duration::from_secs(6);
            let view = self
                .tabs
                .iter()
                .find_map(|t| t.view.as_ref())
                .or_else(|| self.panel.as_ref().map(|(_, v)| v));
            let current = crate::usage::resident_mb(view);
            if current != self.ram_mb {
                self.ram_mb = current;
                self.redraw();
            }
        }
        Some(self.ram_due)
    }
    fn tick(&mut self) {
        if Instant::now() < self.next_tick {
            return;
        }
        self.next_tick = Instant::now() + Duration::from_secs(3);
        if self
            .clip
            .as_ref()
            .is_some_and(|c| c.at.elapsed().as_secs() >= 12 && c.clear(self.hwnd()))
        {
            self.clip = None
        }
        for t in &mut self.tabs {
            if t.probe.is_some_and(|at| at.elapsed().as_secs() > 10) {
                t.generation += 1;
                t.probe = None;
                t.hold = Some(Instant::now() + Duration::from_secs(30))
            }
        }
        self.maintain();
        self.measurement_tick();
        self.poll_panel();
        self.flush();
        if self.tabs.len() > 1 {
            self.trim(false)
        }
    }
    fn sync_history_clear(&mut self) {
        let cleared = crate::privacy::recent(&self.dir).cleared_at();
        if self.history_cleared != cleared {
            self.reset_history(cleared);
        }
    }
    fn reset_history(&mut self, cleared: Option<std::time::SystemTime>) {
        self.history_cleared = cleared;
        if self.home_recent.take().is_some() {
            self.hits.retain(|hit| !hit.1.starts_with("go:"));
            self.redraw();
        }
        self.dropdown.hide();
        self.history.clear();
        self.inline = None;
        self.closed.clear();
        for tab in &mut self.tabs {
            tab.submitted = None;
        }
        self.dirty_history = false;
    }
    fn clear_history(&mut self) {
        let session_result = session::Store::clear(&self.dir);
        let result =
            crate::privacy::clear_history(&self.dir).and(session_result.map_err(Into::into));
        self.reset_history(crate::privacy::recent(&self.dir).cleared_at());
        notify_profile_windows(self.hwnd());
        if result.is_err() {
            info(
                self.hwnd(),
                "Không xóa được hết lịch sử và địa chỉ gần đây.",
            );
        }
    }
    fn navigate_menu(&mut self, history: bool) {
        let h = self.hwnd();
        let rows = if history {
            &self.history
        } else {
            &self.bookmarks
        };
        if rows.is_empty() && !(history && crate::privacy::recent(&self.dir).exists()) {
            info(
                h,
                if history {
                    "Chưa có lịch sử."
                } else {
                    "Nhấn Ctrl+D để đánh dấu trang."
                },
            );
            return;
        }
        let mut labels = rows
            .iter()
            .rev()
            .take(50)
            .map(|r| {
                format!(
                    "{}   ·   {}",
                    r.title.chars().take(45).collect::<String>(),
                    r.url.chars().take(64).collect::<String>()
                )
            })
            .collect::<Vec<_>>();
        if history {
            if !labels.is_empty() {
                labels.push(String::new());
            }
            labels.push("Xóa lịch sử của Hasaki…".into());
        }
        if let Some(i) = choose(
            h,
            self.dark,
            if history {
                "Lịch sử"
            } else {
                "Dấu trang"
            },
            if history { "history" } else { "star" },
            &labels,
        ) {
            if history && i == labels.len() - 1 {
                if ask(
                    h,
                    "Xóa lịch sử, địa chỉ gần đây và tab vừa đóng của hồ sơ này? Cookie và dữ liệu trang vẫn còn.",
                ) {
                    self.clear_history();
                }
            } else if let Some(row) = rows.iter().rev().nth(i) {
                self.go(&row.url.clone())
            }
        }
    }
    fn ram(&mut self) {
        let pin = self.tab().pin;
        let limits = [1, 3, 6, 0, AUTO];
        let mut items = [
            ("Siêu nhẹ", "1 · 45 giây"),
            ("Cân bằng", "3 · 3 phút"),
            ("Chuyển tab nhanh", "6 · 10 phút"),
            ("Không tự cho tab nghỉ", ""),
            ("Tự động", "1–3 trang"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (label, hint))| {
            Item::new("ram", label)
                .hint(hint)
                .selected(self.limit == limits[i])
        })
        .collect::<Vec<_>>();
        items.extend([
            Item::new(
                "pin",
                if pin {
                    "Bỏ giữ tab này"
                } else {
                    "Giữ tab này luôn hoạt động"
                },
            )
            .group(),
            Item::new("sleep", "Cho tab nền nghỉ").hint("Ctrl+Shift+S"),
            Item::new("info", "Cách Hasaki sử dụng RAM"),
            Item::new("list", "Đo RAM Hasaki và Chrome…"),
        ]);
        let menu = Menu::new("Quản lý RAM", items).submenu();
        match flyout::show(self.hwnd(), self.dark, Anchor::Right, &menu) {
            Some(i @ 0..=4) => {
                self.limit = limits[i];
                self.budget = if self.limit == AUTO { 3 } else { self.limit };
                let _ = fs::write(self.dir.join("limit"), self.limit.to_string());
                for t in &mut self.tabs {
                    t.generation += 1;
                    t.probe = None;
                }
                self.trim(false);
            }
            Some(5) => self.toggle_pin(self.active),
            Some(6) => self.trim(true),
            Some(8) => info(
                self.hwnd(),
                &crate::meter::report(self.tabs.iter().filter(|t| t.view.is_some()).count()),
            ),
            Some(7) => info(
                self.hwnd(),
                "RAM hiển thị bộ nhớ đang dùng của Hasaki và nhóm tiến trình WebView2 trong hồ sơ, ưu tiên bộ nhớ riêng. Số liệu làm mới mỗi 6 giây khi cửa sổ ở phía trước. Số trang có thể cao hơn mức đặt khi đang tải, phát âm thanh, soạn thảo hoặc được giữ. Chọn tab đang nghỉ để tải lại URL. Lịch sử lùi/tiến và trạng thái ứng dụng có thể mất.\n\nHãy giữ tab họp, giao dịch, tài liệu hoặc biểu mẫu quan trọng bằng tùy chọn Giữ tab này.",
            ),
            _ => {}
        }
    }
    fn passwords(&mut self) {
        let h = self.hwnd();
        if self.urban_enabled() {
            info(
                h,
                "Tắt Urban VPN trước khi mở kho mật khẩu trong hồ sơ này.",
            );
            return;
        }
        let path = self.dir.join("local.dpapi");
        let labels = [
            "Tài khoản cho trang này…",
            "Nhập hoặc thay kho từ CSV Chrome…",
            "",
            "Mở Google Password Manager",
            "Mở kho Bitwarden",
            "Hướng dẫn dùng chung Bitwarden với Chrome",
            "",
            "Xóa kho cục bộ của Hasaki…",
        ]
        .map(String::from);
        match choose(h, self.dark, "Mật khẩu", "key", &labels) {
            Some(0) => match vault::pick(h, self.dark, &path, || {
                self.view()
                    .and_then(|v| v.url().ok())
                    .and_then(|s| origin(&s))
            }) {
                Ok(Some(c)) => self.clip = Some(c),
                Err(e) => info(h, e),
                _ => {}
            },
            Some(1) => {
                if let Err(e) = vault::import(h, &path) {
                    info(h, e)
                }
            }
            Some(3) => self.new_tab("https://passwords.google.com/".into()),
            Some(4) => self.new_tab("https://vault.bitwarden.com/".into()),
            Some(5) => self.new_tab("https://bitwarden.com/help/import-from-chrome/".into()),
            Some(7) => {
                if ask(
                    h,
                    "Xóa vĩnh viễn kho mật khẩu cục bộ của Hasaki trên máy này?",
                ) {
                    if let Some(c) = self.clip.take() {
                        c.clear(h);
                    }
                    if fs::remove_file(path).is_err() {
                        info(h, "Không tìm thấy kho hoặc không thể xóa tệp.")
                    }
                }
            }
            _ => {}
        }
    }
    fn cmd(&mut self, m: &str) -> bool {
        let (c, arg) = m.split_once(':').unwrap_or((m, ""));
        if self.drag.is_some() {
            self.finish_drag(true);
            if c == "escape" {
                return true;
            }
        }
        let n = self.tabs.len();
        let h = self.hwnd();
        if c == "escape" && self.dropdown.visible() {
            self.dropdown.hide();
            return true;
        }
        if c == "up" || c == "down" {
            if !self.dropdown.visible() {
                self.suggest(true, 0);
            }
            self.dropdown.step(c == "up");
            return true;
        }
        let target = if matches!(c, "enter" | "submit") {
            self.dropdown.selected().or_else(|| {
                self.inline
                    .take()
                    .filter(|c| c.display == self.addr.text())
                    .map(|c| c.url)
            })
        } else {
            None
        };
        self.dropdown.hide();
        if c == "stop-ai" && ai_enabled() {
            return false;
        }
        if ai_enabled()
            && matches!(
                c,
                "vault"
                    | "extensions"
                    | "urban"
                    | "profile"
                    | "network"
                    | "proxy"
                    | "history"
                    | "bookmark"
                    | "restore"
            )
        {
            return true;
        }
        match c {
            "ai-tab" if ai_enabled() => {
                if let Ok(id) = arg.parse::<u64>() {
                    if id == 0 {
                        let url = if ai_allowed(&self.tab().url) {
                            self.tab().url.clone()
                        } else {
                            "http://localhost:5173/".into()
                        };
                        self.new_tab(url)
                    } else if let Some(i) = self.idx(id) {
                        self.select(i)
                    }
                }
            }
            "fe" => self.fe_menu(),
            "zoom-in" => self.zoom_by(1),
            "zoom-out" => self.zoom_by(-1),
            "zoom-reset" => self.zoom_by(0),
            "find" => {
                if let Some(v) = self.view() {
                    let _ = v.focus();
                    if show_find(v).is_err() {
                        info(h, "Hãy cập nhật WebView2 Evergreen để tìm trên trang.")
                    }
                }
            }
            "hard" => self.fe("hard"),
            "submit" if !self.addr.centered || self.addr.text().trim().is_empty() => {
                return self.cmd("search");
            }
            "submit" | "enter" => self.go(&target.unwrap_or_else(|| self.addr.text())),
            "queue" => self.queue_url(&self.addr.text()),
            "sleep" => self.trim(true),
            "dock" => self.toggle_dock(),
            "devtools" => {
                if let Some(v) = self.view() {
                    if core(v)
                        .and_then(|c| unsafe { c.OpenDevToolsWindow() })
                        .is_err()
                    {
                        info(h, "WebView2 không mở được DevTools cho trang này.");
                    }
                } else {
                    info(h, "Mở một trang web trước khi bật DevTools.");
                }
            }
            "minimize" => self.window.set_minimized(true),
            "maximize" => self.window.set_maximized(!self.window.is_maximized()),
            "window-close" => return !self.confirm_close(true),
            "profile" => self.profiles(),
            "proxy" => return self.network_popup(),
            "adblock" => {
                let page = &self.tab().url;
                if let Some(host) = filtering::site(page) {
                    if filtering::local(&host) {
                        info(h, "AdBlock luôn bỏ qua localhost, 127.0.0.1 và [::1].");
                    } else {
                        let action = if self.filter.enabled(&host) {
                            "Tắt"
                        } else {
                            "Bật"
                        };
                        if ask(
                            h,
                            &format!("{action} AdBlock riêng cho {host} và tải lại trang?"),
                        ) {
                            if self.filter.toggle(page).is_err() {
                                info(h, "Không lưu được ngoại lệ của hồ sơ.");
                            } else if let Some(v) = self.view() {
                                let _ = v.reload();
                            }
                        }
                    }
                } else {
                    info(
                        h,
                        "Mở một trang web để quản lý chặn quảng cáo cho tên miền đó.",
                    );
                }
            }
            "theme" => {
                let menu = Menu::theme(self.theme);
                if let Some(i) = flyout::show(h, self.dark, Anchor::Right, &menu) {
                    let mode = theme::Theme::OPTIONS[i];
                    if mode.save(&self.dir).is_ok() {
                        self.theme = mode;
                        self.apply_theme();
                    } else {
                        info(h, "Không lưu được giao diện của hồ sơ.");
                    }
                }
            }
            "shield" => self.shield(),
            "extensions" => self.extensions(),
            "urban" => self.urban_open(),
            "provider-help" if self.urban_enabled() => self.provider_help(),
            "escape" if self.panel.is_some() => self.hide_panel(),
            "escape" => {
                self.addr.set(&self.tab().url);
                if let Some(v) = self.view() {
                    let _ = v.focus();
                }
            }
            "search" | "focus" => {
                self.addr.centered = c == "search" && self.tab().url.is_empty();
                self.layout();
                self.addr.focus();
                self.suggest(true, 0);
            }
            "go" => self.go(arg),
            "back" | "forward" => {
                if let Some(v) = self.view()
                    && let Ok(cw) = core(v)
                {
                    unsafe {
                        let _ = if c == "back" {
                            cw.GoBack()
                        } else {
                            cw.GoForward()
                        };
                    }
                }
            }
            "stop" => {
                if let Some(v) = self.view()
                    && let Ok(c) = core(v)
                    && unsafe { c.Stop() }.is_ok()
                {
                    self.tabs[self.active].loading = false;
                }
            }
            "reload" => {
                if let Some(v) = self.view() {
                    let _ = v.reload();
                } else {
                    self.select(self.active)
                }
            }
            "quick" => self.quick_switch(),
            "bookmark-bar" => {
                self.show_marks = !self.show_marks;
                if fs::write(
                    self.dir.join("bookmarks-bar"),
                    if self.show_marks { "1" } else { "0" },
                )
                .is_err()
                {
                    info(h, "Không lưu được trạng thái thanh dấu trang.");
                }
                self.layout();
            }
            "mark" => {
                if let Some(entry) = arg
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| self.bookmarks.get(i))
                {
                    self.go(&entry.url.clone());
                }
            }
            "bookmark" => {
                let t = self.tab();
                if !t.url.is_empty() && !private_page(&t.url) {
                    if let Some(i) = self.bookmarks.iter().position(|e| e.url == t.url) {
                        self.bookmarks.remove(i);
                    } else {
                        self.bookmarks.push(Entry {
                            ts: now(),
                            url: t.url.clone(),
                            title: t.title.clone(),
                        })
                    }
                    save(&self.dir.join("bookmarks.tsv"), &self.bookmarks);
                }
            }
            "history" | "bookmarks" => self.navigate_menu(c == "history"),
            "downloads" => self.show_downloads(),
            "close" => return self.close_tab(arg.parse().unwrap_or(self.active)),
            "next" => self.select((self.active + 1) % n),
            "prev" => self.select((self.active + n - 1) % n),
            "tab" => {
                if let Ok(i) = arg.parse() {
                    self.select(i)
                }
            }
            "nth" => {
                if let Ok(i @ 1..=9) = arg.parse::<usize>() {
                    self.select(if i == 9 { n - 1 } else { i - 1 })
                }
            }
            "tabs" => {
                let items = self
                    .tabs
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let sleeping = t.view.is_none() && !t.url.is_empty();
                        Item::new(if sleeping { "moon" } else { "globe" }, t.label())
                            .selected(i == self.active)
                    })
                    .collect();
                if let Some(i) = flyout::show(
                    h,
                    self.dark,
                    Anchor::Left,
                    &Menu::new("Danh sách tab", items),
                ) {
                    self.select(i)
                }
            }
            "new" => self.new_tab(String::new()),
            "restore" => self.restore_closed(),
            "mute" => self.toggle_mute(arg.parse().unwrap_or(self.active)),
            "vault" => self.passwords(),
            "ram" => self.ram(),
            "update" if self.measurement.is_none() => self.download_release(),
            "library" => {
                let menu = Menu::library();
                if let Some(i) = flyout::show(h, self.dark, Anchor::Right, &menu) {
                    let _ = self.proxy.send_event(Ev::Cmd(menu.items[i].command.into()));
                }
            }
            "menu" => {
                let mut menu = Menu::main(
                    self.profile.label(),
                    !self.network.proxy().is_empty(),
                    self.ram_mb,
                    self.downloads.len(),
                    self.dark,
                    self.urban_enabled(),
                    self.measurement.is_none(),
                );
                // Keep the keyboard positions of Profiles and Proxy stable.
                // Group the Windows-only frontend tools with the Dev Dock.
                let tools = menu
                    .items
                    .iter()
                    .position(|item| item.command == "dock")
                    .unwrap_or(menu.items.len());
                menu.items.insert(
                    tools,
                    Item::new("code", "Frontend")
                        .hint("Ctrl+Shift+F")
                        .command("fe"),
                );
                if !crate::shell::enabled() {
                    menu.items
                        .retain(|item| !matches!(item.command, "default-browser" | "shortcuts"));
                }
                if let Some(row) = menu.items.iter_mut().find(|item| item.command == "theme") {
                    row.hint = self.theme.label().into();
                }
                if let Some(i) = flyout::show(h, self.dark, Anchor::Right, &menu) {
                    let action = menu.items[i].command;
                    if action == "check-release" {
                        self.check_release(true);
                    } else {
                        let _ = self.proxy.send_event(Ev::Cmd(action.into()));
                    }
                }
            }
            "default-browser" if crate::shell::enabled() => {
                if let Err(err) = crate::shell::register(h) {
                    info(h, err);
                }
            }
            "shortcuts" if crate::shell::enabled() => match crate::shell::shortcuts() {
                Ok(()) => info(
                    h,
                    "Đã tạo lối tắt Hasaki Browser trên Desktop và trong Start Menu.",
                ),
                Err(err) => info(h, err),
            },
            "about" => self.about(),
            _ => {}
        }
        self.update();
        true
    }
    fn event(&mut self, ev: Ev) -> bool {
        match ev {
            Ev::Dock(generation, msg) => {
                let owner = self.hwnd();
                if generation == self.dock_generation
                    && let Some(dock) = &mut self.dock
                {
                    match dock.handle(msg, owner, &self.tabs[self.active].url, &self.dir) {
                        dock::Effect::None => {}
                        dock::Effect::Copy(clip) => self.clip = Some(clip),
                        dock::Effect::Close => self.toggle_dock(),
                        dock::Effect::Full => return self.cmd("devtools"),
                        dock::Effect::Layout => self.layout(),
                    }
                }
            }
            Ev::Change(FrameChange::Geometry) => {
                geometry_received();
                if self.dock.is_some() {
                    self.position_views(true);
                }
            }
            Ev::Change(FrameChange::SystemTheme) => {
                if self.theme == theme::Theme::System {
                    self.apply_theme();
                }
            }
            Ev::Change(FrameChange::Profile) => {
                self.sync_history_clear();
                self.reload_profile_label();
            }
            Ev::Change(FrameChange::CaptureLost) => self.finish_drag(true),
            Ev::Change(FrameChange::TabRelease(px, py)) => {
                let y = (py as f64 / self.window.scale_factor()).round() as i32;
                if let Some(index) = self
                    .drag
                    .as_ref()
                    .and_then(|d| d.tear_off(y, self.tabs.len()))
                {
                    self.finish_drag(true);
                    self.detach(index);
                    return true;
                }
                if let Some(drag) = &mut self.drag {
                    let x = (px as f64 / self.window.scale_factor()).round() as i32;
                    drag.queue(x);
                    self.advance_drag(true);
                    self.finish_drag(false);
                }
            }
            Ev::Blocked(id) => {
                if self.tab().id == id {
                    self.redraw();
                }
            }
            Ev::Cmd(s) => return self.cmd(&s),
            Ev::Key(id, s) => {
                if id == self.tab().id || self.is_panel(id) {
                    return self.cmd(&s);
                }
            }
            Ev::Popup(id) => self.open_popup(id),
            Ev::ClosePopup(id) => self.close_popup(id),
            Ev::New(id, url, wait) => {
                if self.tab().id == id || self.is_panel(id) {
                    if wait && !private_page(&url) {
                        self.queue_url(&url)
                    } else {
                        self.new_tab(url)
                    }
                }
            }
            Ev::Plain(id, site, url) => {
                if self.tab().id == id && http_origin(&url).as_deref() == Some(site.as_str()) {
                    if ask(
                        self.hwnd(),
                        &format!(
                            "Kết nối không mã hóa. Chỉ cho phép HTTP tại {site} trong tab này?"
                        ),
                    ) {
                        self.tab().http.replace(Some(site));
                        self.go(&url)
                    } else if let Some(v) = self.view() {
                        let actual = v.url().ok().filter(|s| permitted(s)).unwrap_or_default();
                        self.tabs[self.active].url = actual.clone();
                        self.tabs[self.active].loading = false;
                        self.addr.set(&actual);
                        if actual.is_empty() {
                            self.dock.take();
                            self.tabs[self.active].view.take();
                            self.select(self.active);
                        }
                    }
                }
            }
            Ev::PanelFailed(id, code) if self.is_panel(id) => {
                self.panel_error(&format!(
                    "WebView2 không mở được bảng tiện ích. Mã điều hướng {code}."
                ));
            }
            Ev::PanelChecked(id, ready) if self.is_panel(id) => {
                self.panel_check = None;
                if ready == Some(false) {
                    self.panel_error("Bảng tiện ích trống sau khi chờ khởi tạo.");
                }
            }
            Ev::PanelFailed(..) | Ev::PanelChecked(..) => {}
            Ev::CheckedRelease(result) => self.checked_release(result),
            Ev::ReleaseProgress(percent) => {
                self.updates.progress(percent);
                self.redraw();
            }
            Ev::ReleaseReady(result) => return self.install_release(result),
            Ev::UrbanDownloaded(result) => {
                self.installing = false;
                match result {
                    Ok(bytes) => match self.apply_addon(AddonChange::Urban(bytes)) {
                        Ok(()) => self.urban_open(),
                        Err(e) => info(self.hwnd(), &format!("Không cài được Urban VPN. {e}")),
                    },
                    Err(e) => info(self.hwnd(), e),
                }
                self.layout();
            }
            Ev::Warm(id, g, ok) => {
                if let Some(i) = self.idx(id) {
                    let t = &mut self.tabs[i];
                    t.warm = ok && !t.pin && i != self.active && t.generation == g;
                    if !t.warm
                        && let Some(v) = &t.view
                    {
                        resume(v);
                    }
                    self.repaint_strip(false);
                }
            }
            Ev::Capture(id, nav, raw) => {
                if self.tab().id == id
                    && self.tab().navigation == nav
                    && let Some(v) = self.view()
                    && let Ok([x, y, w, h]) = serde_json::from_str::<[f64; 4]>(&raw)
                    && w > 0.0
                    && h > 0.0
                    && w * h < 64000000.0
                {
                    capture(
                        v,
                        json!({"format":"png","captureBeyondViewport":true,"clip":{"x":x,"y":y,"width":w,"height":h,"scale":1}}),
                        self.dir.clone(),
                    );
                }
            }
            Ev::Probe(id, g, v) => self.finish_probe(id, g, v),
            Ev::Source(id) => {
                self.source(id);
                if self.tab().id == id
                    && let Some(v) = &self.dual
                {
                    if ai_allowed(&self.tab().url) {
                        let _ = v.load_url(&self.tab().url);
                    } else {
                        self.dual.take();
                        self.layout();
                    }
                }
            }
            Ev::Dismiss => self.dropdown.hide(),
            Ev::Activity(active, edit) => self.activity(active, edit),
            Ev::ProcessExit(id, browser) => self.process_exit(id, browser),
            Ev::Suggest(focus, serial) => {
                if !focus || !self.addr.centered {
                    self.suggest(focus, serial);
                }
            }
            Ev::Pick(i, serial) => {
                if let Some(url) = self.dropdown.pick(i, serial) {
                    self.dropdown.hide();
                    self.go(&url);
                }
            }
            Ev::Detached(id, url, ok) => {
                self.finish_drag(true);
                if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                    self.tabs[i].detaching = false;
                    if !ok {
                        info(self.hwnd(), "Không tách được cửa sổ. Tab gốc được giữ lại.");
                    } else if self.tabs[i].url == url
                        && self.tabs.iter().filter(|t| !t.closing()).count() > 1
                        && !self.downloads.iter().any(|d| d.id == id && d.running())
                        && !self.tabs[i].closing()
                    {
                        self.remove_tab(i);
                        self.layout();
                    }
                }
            }
            Ev::External(url) => {
                let h = self.hwnd();
                self.dropdown.hide();
                unsafe {
                    if IsIconic(h) != 0 {
                        ShowWindow(h, SW_RESTORE);
                    }
                    SetForegroundWindow(h);
                }
                self.new_tab(url);
            }
            Ev::Frame => return self.advance_frames(false),
            Ev::Audio(id) => self.update_audio(id),
            Ev::Zoom(id, percent) => {
                if let Some(i) = self.idx(id) {
                    self.tabs[i].zoom = percent;
                    if self.active == i {
                        self.layout();
                    }
                }
            }
            Ev::IconChanged(id) => self.fetch_icon(id),
            Ev::Icon(id, epoch, bytes) => {
                if let Some(i) = self.idx(id)
                    && self.tabs[i].icon_epoch == epoch
                {
                    self.tabs[i].favicon = favicon::Favicon::decode(&bytes, self.size().2);
                    self.redraw();
                }
            }
            Ev::Load(id, nav, completed) => {
                let loading = completed.is_none();
                if let Some(i) = self.idx(id) {
                    let t = &mut self.tabs[i];
                    if loading {
                        t.navigation = nav;
                        t.icon_epoch += 1;
                        t.favicon = None;
                    } else if t.navigation != nav {
                        return true;
                    }
                }
                self.source(id);
                if id == self.tab().id
                    && let Some(dock) = &self.dock
                {
                    dock.navigation(&self.tab().url, loading);
                }
                if let Some(i) = self.idx(id) {
                    let t = &mut self.tabs[i];
                    t.loading = loading;
                    t.generation += 1;
                    t.probe = None;
                    if !loading {
                        if t.scroll > 0 {
                            if let Some(v) = &t.view {
                                let _ =
                                    v.evaluate_script(&format!("window.scrollTo(0,{})", t.scroll));
                            }
                            t.scroll = 0;
                        }
                        if completed == Some(true) {
                            self.record(i);
                        } else if let Some(typed) = t.submitted.take()
                            && self.recent_enabled()
                        {
                            // A failed navigation can leave Source pointing to the old page.
                            let _ = crate::privacy::recent(&self.dir).navigation(None, &typed, "");
                        }
                        self.home_recent = None;
                        self.sync_home_recent();
                        if self.tabs[i].favicon.is_none() {
                            self.fetch_icon(id);
                        }
                    }
                    self.update();
                }
            }
            Ev::Title(id, title) => {
                if let Some(i) = self.idx(id) {
                    let t = &self.tabs[i];
                    if t.opener.is_none()
                        && !t.loading
                        && t.title.is_empty()
                        && self.recent_enabled()
                    {
                        let _ = crate::privacy::recent(&self.dir).update_title(&t.url, &title);
                        self.home_recent = None;
                        self.sync_home_recent();
                    }
                    let t = &mut self.tabs[i];
                    t.title = title;
                    if let Some(e) = self
                        .history
                        .iter_mut()
                        .rev()
                        .take(20)
                        .find(|e| e.url == t.url && e.title.is_empty())
                    {
                        e.title = t.title.clone();
                        self.dirty_history = true;
                    }
                    self.update();
                }
            }
            Ev::Downloads => self.poll_downloads(),
        }
        true
    }
}

pub fn run() {
    let mut builder = EventLoopBuilder::<Ev>::with_user_event();
    let target = Rc::new(Cell::new(std::ptr::null_mut::<std::ffi::c_void>()));
    let queue: Rc<RefCell<Option<EventLoopProxy<Ev>>>> = Rc::new(RefCell::new(None));
    let edit = target.clone();
    let inbox = queue.clone();
    builder.with_msg_hook(move |msg| unsafe {
        let msg = &*(msg as *const MSG);
        if !edit.get().is_null()
            && let Some(p) = inbox.borrow().as_ref()
        {
            if msg.hwnd == GetParent(edit.get()) {
                match msg.message {
                    0x85d1 if ai_enabled() => {
                        let _ = p.send_event(Ev::Cmd(format!("ai-tab:{}", msg.wParam)));
                        return true;
                    }
                    flyout::MAIN_MENU => {
                        let _ = p.send_event(Ev::Cmd("menu".into()));
                        return true;
                    }
                    FRAME_ACTIVITY => {
                        let _ = p.send_event(Ev::Activity(msg.wParam != 0, msg.lParam != 0));
                        return true;
                    }
                    omni::REFRESH => {
                        let _ = p.send_event(Ev::Suggest(
                            msg.wParam == EN_SETFOCUS as usize,
                            msg.lParam,
                        ));
                        return true;
                    }
                    omni::DISMISS => {
                        let _ = p.send_event(Ev::Dismiss);
                        return true;
                    }
                    omni::PICK => {
                        let _ = p.send_event(Ev::Pick(msg.wParam, msg.lParam as usize));
                        return true;
                    }
                    _ => {}
                }
            }
            if matches!(
                msg.message,
                WM_LBUTTONDOWN
                    | WM_RBUTTONDOWN
                    | WM_MBUTTONDOWN
                    | WM_NCLBUTTONDOWN
                    | WM_NCRBUTTONDOWN
                    | WM_NCMBUTTONDOWN
            ) {
                if msg.hwnd == edit.get() {
                    let _ = p.send_event(Ev::Suggest(true, 0));
                } else if msg.hwnd == GetParent(edit.get())
                    || IsChild(GetParent(edit.get()), msg.hwnd) != 0
                {
                    let _ = p.send_event(Ev::Dismiss);
                }
            }
        }
        if !edit.get().is_null()
            && msg.message == WM_TIMER
            && msg.wParam == FRAME_TIMER
            && msg.hwnd == GetParent(edit.get())
        {
            if let Some(p) = inbox.borrow().as_ref() {
                let _ = p.send_event(Ev::Frame);
            }
            return true;
        }
        // The frame can hold focus on launch and after activation. Only the EDIT
        // owns text commands. WebView2 has its own AcceleratorKeyPressed handler.
        let address = edit.get();
        if address.is_null() || !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            return false;
        }
        let frame = GetParent(address);
        if msg.wParam == VK_ESCAPE as usize
            && GetCapture() == frame
            && let Some(p) = inbox.borrow().as_ref()
        {
            let _ = p.send_event(Ev::Change(FrameChange::CaptureLost));
            return true;
        }
        if IsWindowEnabled(frame) == 0 || (msg.hwnd != frame && msg.hwnd != address) {
            return false;
        }
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let alt = GetKeyState(VK_MENU as i32) < 0;
        let shift = GetKeyState(VK_SHIFT as i32) < 0;
        let in_edit = msg.hwnd == address;
        if in_edit && msg.wParam == VK_A as usize && ctrl && !alt {
            SendMessageW(address, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1);
            return true;
        }
        let command = shell_key(in_edit, msg.wParam as u32, ctrl, alt, shift);
        if let (Some(m), Some(p)) = (command, inbox.borrow().as_ref()) {
            if msg.lParam & (1 << 30) == 0 || matches!(m.as_str(), "up" | "down" | "prev" | "next")
            {
                let _ = p.send_event(Ev::Cmd(m));
            }
            return true;
        }
        false
    });
    let events = builder.build();
    *queue.borrow_mut() = Some(events.create_proxy());
    let window = WindowBuilder::new()
        .with_visible(false)
        .with_title("Hasaki Browser")
        .with_inner_size(LogicalSize::new(1200., 800.))
        .with_min_inner_size(LogicalSize::new(650., 420.))
        .with_window_icon(tao::window::Icon::from_resource(1, None).ok())
        .build(&events)
        .unwrap();
    let h = window.hwnd() as HWND;
    let Some(base) = std::env::var_os("LOCALAPPDATA") else {
        info(h, "Không tìm thấy LocalAppData.");
        return;
    };
    let measurement = measure::Session::from_args();
    if std::env::args().nth(1).as_deref() == Some("--gio-measure") && measurement.is_none() {
        info(h, "Phiên đo không hợp lệ. Mở Do-RAM-20-tab.exe để bắt đầu.");
        return;
    }
    let running = if measurement.is_none() {
        match update::install::Running::enter() {
            Ok(lock) => Some(lock),
            Err(error) => {
                info(h, error);
                return;
            }
        }
    } else {
        None
    };
    let root = if let Some(session) = &measurement {
        let path = session.signal("gio");
        if fs::create_dir(&path).is_err() {
            info(h, "Không tạo được hồ sơ đo mới.");
            return;
        }
        path
    } else {
        PathBuf::from(base).join("GioBrowser").join("preview-03")
    };
    if std::env::args().nth(1).as_deref() == Some("--urban") {
        info(
            h,
            "Mở Tiện ích trong hồ sơ muốn dùng Urban VPN để cài và quản lý.",
        );
        return;
    }
    let named = std::env::args().nth(1).as_deref() == Some("--profile");
    let name = if named {
        std::env::args().nth(2).unwrap_or_default()
    } else {
        "Default".into()
    };
    if let Some(value) =
        std::env::args().find_map(|a| a.strip_prefix("--ai-debug-port=").map(String::from))
    {
        let Ok(port) = value.parse::<u16>() else {
            return;
        };
        if !named || !name.eq_ignore_ascii_case("Dev") || port < 1024 || measurement.is_some() {
            info(h, "AI chỉ khả dụng với --profile Dev và cổng 1024–65535.");
            return;
        }
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_err() {
            info(h, "Cổng AI đang bận.");
            return;
        }
        if !ask(
            h,
            &format!(
                "Bật AI trên 127.0.0.1:{port}? Ứng dụng cục bộ có thể điều khiển toàn bộ phiên Dev. Chỉ dùng dữ liệu thử nghiệm. Bấm Stop AI để thoát."
            ),
        ) {
            return;
        }
        let _ = AI_PORT.set(port);
    }
    let profile = match profile::Profile::open(&root, &name) {
        Ok(value) => value,
        Err(e) => {
            info(h, e);
            return;
        }
    };
    if named && !wait_for_profile() {
        info(h, "Hồ sơ cũ chưa đóng. Hãy mở lại Hasaki.");
        return;
    }
    let profile_lock = match profile.enter(&root) {
        Ok(file) => file,
        Err(msg) => {
            info(h, msg);
            return;
        }
    };
    let dir = profile.dir.clone();
    if measurement.is_none() {
        let log_dir = dir.clone();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            if let Some(site) = panic.location() {
                let file = site.file().rsplit(['/', '\\']).next().unwrap_or("unknown");
                diagnostic(&log_dir, &format!("panic {file} line {}", site.line()));
            } else {
                diagnostic(&log_dir, "panic");
            }
            previous(panic);
        }));
    }
    if let Err(e) = profile.prepare_data(&root) {
        info(h, e);
        return;
    }
    let dir = if ai_enabled() {
        let d = dir.join("ai-session");
        if fs::create_dir_all(&d).is_err() {
            return;
        }
        d
    } else {
        dir
    };
    let network = match profile::Network::load(&dir) {
        Ok(net) => net,
        Err(e) => {
            info(h, e);
            return;
        }
    };
    let frame_events = events.create_proxy();
    install_frame(h, move |change| {
        let _ = frame_events.send_event(Ev::Change(change));
    });
    if measurement.is_none() && profile.name == "Default" {
        let relay = events.create_proxy();
        crate::shell::listen(h, move |url| relay.send_event(Ev::External(url)).is_ok());
    }
    let theme = theme::Theme::load(&dir);
    let dark = theme.dark();
    let addr = Address::new(h);
    target.set(addr.hwnd);
    let limit = fs::read_to_string(dir.join("limit"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .filter(|n| matches!(n, 0 | 1 | 3 | 6 | 99))
        .unwrap_or(AUTO);
    let limit = if measurement.is_some() { 0 } else { limit };
    let remember = dir.join("remember").is_file();
    let addons = if measurement.is_some() || ai_enabled() {
        addons::Catalog::default()
    } else {
        match addons::Catalog::load(&dir) {
            Ok(catalog) => catalog,
            Err(e) => {
                // WebView2 persists registrations. Never treat a corrupt catalog as empty.
                info(
                    h,
                    &format!(
                        "Không mở được hồ sơ. Kiểm tra {}. {e}",
                        dir.join("extensions.json").display()
                    ),
                );
                return;
            }
        }
    };
    let detached = named && std::env::args().nth(3).as_deref() == Some("--detached-tab");
    let session =
        if measurement.is_none() && !ai_enabled() && std::env::var_os("GIO_SMOKE_TEST").is_none() {
            session::Store::open(&dir, |bytes, seal| {
                vault::protect(bytes, seal).map_err(std::io::Error::other)
            })
            .ok()
        } else {
            None
        };
    let mut app = App {
        dock: None,
        dock_generation: 0,
        profile,
        network,
        filter: Rc::new(filtering::Guard::load(&dir)),
        window,
        addr,
        tips: tips::Tips::new(h),
        restore_edit: false,
        dropdown: omni::Dropdown::new(h),
        inline: None,
        proxy: events.create_proxy(),
        minimized: None,
        eco: false,
        dual: None,
        split: scene::Split::Half,
        ctx: WebContext::new(Some(if ai_enabled() {
            dir.join("automation")
        } else {
            dir.join("webview")
        })),
        bookmarks: load(&dir.join("bookmarks.tsv")),
        show_marks: fs::read_to_string(dir.join("bookmarks-bar")).is_ok_and(|s| s == "1"),
        history_cleared: crate::privacy::recent(&dir).cleared_at(),
        home_recent: None,
        history: if remember {
            crate::privacy::history(&dir)
        } else {
            vec![]
        },
        budget: if limit == AUTO { 3 } else { limit },
        dark,
        theme,
        hover_start: None,
        previous_mouse: (-1, -1),
        sliding: None,
        drag: None,
        epoch: Instant::now(),
        timer: false,
        profile_lock,
        first: 0,
        remember,
        installing: false,
        updates: update::Updates::new(measurement.is_none(), Instant::now()),
        running,
        panel: None,
        urban_panel: false,
        panel_check: None,
        measurement,
        root,
        extension_warning: false,
        tabs: vec![],
        active: 0,
        next_id: 0,
        mouse: (-1, -1),
        hits: vec![],
        downloads: vec![],
        incoming: Rc::default(),
        download_due: None,
        dir,
        closed: session::Closed::default(),
        session,
        limit,
        ram_due: Instant::now(),
        ram_mb: None,
        next_tick: Instant::now() + Duration::from_secs(3),
        clip: None,
        dictionary_id: None,
        addons,
        dirty_history: false,
    };
    let mut initial = 0;
    if detached {
        let Some(tab) = read_detached() else { return };
        app.append_saved(tab);
    } else if let Some(s) = &app.measurement {
        let url = s.url.clone();
        for _ in 0..measure::TABS {
            app.push(url.clone());
        }
    } else if std::env::args().nth(1).as_deref() == Some(update::install::CLEAN) {
        if let Some(token) = std::env::args().nth(2) {
            update::install::cleanup(token);
        }
    } else {
        for arg in std::env::args().skip(if named { 3 } else { 1 }) {
            if arg.starts_with("--ai-debug-port=") || arg == "--process-per-site" {
                continue;
            }
            if ai_enabled() && !ai_allowed(&arg) {
                continue;
            }
            if std::path::Path::new(&arg).is_absolute() {
                if !named && let Some(url) = crate::shell::html_path(&arg) {
                    app.push(url);
                } else {
                    info(h, "Chỉ mở được tệp .htm hoặc .html trên ổ đĩa cục bộ.");
                }
            } else if let Some(url) = to_url(&arg) {
                app.push(url)
            }
        }
    }
    if !detached
        && !app.urban_enabled()
        && let Some(snapshot) = app.session.as_ref().and_then(|store| store.load(&app.dir))
    {
        let requested = std::mem::take(&mut app.tabs);
        initial = if requested.is_empty() {
            snapshot.active
        } else {
            snapshot.tabs.len()
        };
        for tab in snapshot.tabs {
            app.append_saved(tab);
        }
        app.tabs.extend(requested);
    }
    if app.tabs.is_empty() {
        app.push(if ai_enabled() {
            "http://localhost:5173/".into()
        } else {
            String::new()
        })
    }
    app.sync_native_theme();
    app.window.set_visible(true);
    app.select(initial);
    if detached {
        use std::io::Write;
        if !app.tab().url.is_empty() && app.view().is_none() {
            return;
        }
        if std::io::stdout()
            .write_all(&[1])
            .and_then(|_| std::io::stdout().flush())
            .is_err()
        {
            return;
        }
    }
    if app.measurement.is_some() {
        for index in 1..measure::TABS {
            app.select(index);
        }
    }
    app.ram_mb = crate::usage::resident_mb(app.view());
    app.layout();
    if crate::shell::offer(&app.root)
        && offer_shortcuts(h, app.dark, app.size().2)
        && let Err(error) = crate::shell::shortcuts()
    {
        info(h, error);
    }
    let _ = app.proxy.send_event(Ev::Activity(true, false));
    events.run(move |event, _, flow| {
        if matches!(flow, ControlFlow::ExitWithCode(_)) {
            return;
        }
        let keep = match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Automated close is limited to the 20 original test URLs in a new temporary profile.
                let done = app.measurement.as_ref().is_some_and(|s| {
                    s.signal("finish").is_file()
                        && app.tabs.len() == measure::TABS
                        && app.tabs.iter().all(|t| t.url == s.url)
                });
                !done && !app.confirm_close(true)
            }
            Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                app.finish_drag(true);
                for i in 0..app.tabs.len() {
                    if app.tabs[i].view.is_some() {
                        app.fetch_icon(app.tabs[i].id);
                    }
                }
                app.layout();
                true
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                app.finish_drag(true);
                app.layout();
                true
            }
            Event::WindowEvent {
                event: WindowEvent::MouseWheel { delta, .. },
                ..
            } => {
                if app.drag.is_none() && (0..scene::STRIP).contains(&app.mouse.1) {
                    let (dx, dy) = match delta {
                        tao::event::MouseScrollDelta::LineDelta(x, y) => (x, y),
                        tao::event::MouseScrollDelta::PixelDelta(p) => (p.x as f32, p.y as f32),
                        _ => (0., 0.),
                    };
                    let step = if dx.abs() > dy.abs() { dx } else { dy };
                    let last = app.strip_layout().last();
                    if step != 0.0 {
                        let next = app
                            .first
                            .saturating_add_signed(if step > 0.0 { -1 } else { 1 })
                            .min(last);
                        if next != app.first {
                            app.first = next;
                            app.repaint_strip(false);
                        }
                    }
                }
                true
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(false),
                ..
            } => {
                if !app.addr.editing() || unsafe { GetForegroundWindow() } != app.hwnd() {
                    app.dropdown.hide();
                }
                true
            }
            Event::WindowEvent {
                event: WindowEvent::Moved(_),
                ..
            } => {
                app.dropdown.hide();
                true
            }
            Event::RedrawRequested(_) => {
                app.hits = paint(&app);
                app.tips.sync(&app.hits, app.window.scale_factor());
                true
            }
            Event::WindowEvent {
                event: WindowEvent::CursorMoved { position, .. },
                ..
            } => {
                let p = position.to_logical::<i32>(app.window.scale_factor());
                let next = (p.x, p.y);
                if let Some(drag) = &mut app.drag {
                    app.mouse = next;
                    drag.queue(p.x);
                } else {
                    app.hover(next);
                }
                true
            }
            Event::WindowEvent {
                event: WindowEvent::CursorLeft { .. },
                ..
            } => {
                if app.drag.is_none() {
                    app.hover((-1, -1));
                }
                true
            }
            Event::WindowEvent {
                event:
                    WindowEvent::MouseInput {
                        state: ElementState::Pressed,
                        button,
                        ..
                    },
                ..
            } => {
                if let Some(point) = button_point(app.window.scale_factor()) {
                    app.mouse = point;
                }
                if app.drag.is_some() {
                    // Other buttons must not act on a slot that is still moving.
                    true
                } else if let Some(hit) = app.hits.iter().rev().find(|v| v.has(app.mouse)) {
                    let s = hit.1.clone();
                    if button == MouseButton::Left
                        && let Some(i) = s.strip_prefix("tab:").and_then(|v| v.parse().ok())
                        && app.begin_drag(i)
                    {
                        true
                    } else if button == MouseButton::Left {
                        app.cmd(&s)
                    } else if let Some(i) = s
                        .strip_prefix("mark:")
                        .and_then(|v| v.parse::<usize>().ok())
                    {
                        if button == MouseButton::Right {
                            app.bookmark_context(i);
                        } else if button == MouseButton::Middle
                            && let Some(row) = app.bookmarks.get(i)
                        {
                            app.new_tab(row.url.clone());
                        }
                        true
                    } else if button == MouseButton::Right
                        && (s.starts_with("tab:") || s.starts_with("mute:"))
                    {
                        if let Some(i) = s.split_once(':').and_then(|(_, i)| i.parse().ok()) {
                            app.tabs_context(i);
                        }
                        true
                    } else if button == MouseButton::Middle
                        && (s.starts_with("tab:") || s.starts_with("close:"))
                    {
                        app.cmd(&s.replacen("tab:", "close:", 1))
                    } else {
                        true
                    }
                } else {
                    true
                }
            }
            Event::UserEvent(ev) => app.event(ev),
            _ => true,
        };
        if !keep || !app.sync_frames() {
            app.finish_drag(true);
            app.dock.take();
            app.stop_frames();
            app.save_session();
            app.flush();
            if let Some(c) = app.clip.take() {
                c.clear(app.hwnd());
            }
            *flow = ControlFlow::Exit;
        } else {
            app.tick();
            if app.download_due.is_some_and(|t| Instant::now() >= t) {
                app.poll_downloads()
            }
            if app.updates.due.is_some_and(|at| Instant::now() >= at) {
                app.check_release(false);
            }
            // Wake for a scheduled check even if a single blank tab is idle.
            let wake = if app.measurement.is_some()
                || app.panel_check.is_some()
                || app.clip.is_some()
                || app.dirty_history
                || (app.limit > 0
                    && app.tabs.len() > 1
                    && app
                        .tabs
                        .iter()
                        .enumerate()
                        .any(|(i, t)| i != app.active && t.view.is_some() && !t.pin))
            {
                Some(app.next_tick)
            } else {
                None
            };
            *flow = wake
                .into_iter()
                .chain(app.download_due)
                .chain(app.updates.due)
                .chain(app.sample_ram())
                .min()
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
        }
    })
}

#[cfg(test)]
mod event_tests {
    use super::*;
    #[test]
    fn only_terminal_main_process_events_discard_a_view() {
        assert_eq!(
            process_scope(COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED),
            Some(true)
        );
        assert_eq!(
            process_scope(COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED),
            Some(false)
        );
        assert_eq!(
            process_scope(COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE),
            None
        );
        assert_eq!(
            process_scope(COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED),
            None
        );
        assert_eq!(
            process_scope(COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED),
            None
        );
    }
    #[test]
    fn first_tab_and_reactivated_frame_share_browser_shortcuts() {
        for in_edit in [false, true] {
            assert_eq!(
                shell_key(in_edit, VK_D.into(), true, false, true).as_deref(),
                Some("dock")
            );
            assert_eq!(
                shell_key(in_edit, VK_D.into(), true, false, false).as_deref(),
                Some("bookmark")
            );
            assert_eq!(
                shell_key(in_edit, VK_I.into(), true, false, true).as_deref(),
                Some("devtools")
            );
            assert_eq!(
                shell_key(in_edit, VK_F12.into(), false, false, false).as_deref(),
                Some("devtools")
            );
            for (vk, shift, command) in [
                (VK_T, true, "restore"),
                (VK_F, false, "find"),
                (VK_F, true, "fe"),
                (VK_OEM_PLUS, false, "zoom-in"),
                (VK_OEM_MINUS, false, "zoom-out"),
                (VK_0, false, "zoom-reset"),
            ] {
                assert_eq!(
                    shell_key(in_edit, vk.into(), true, false, shift).as_deref(),
                    Some(command)
                );
            }
            for (vk, command) in [
                (VK_L, "focus"),
                (VK_K, "quick"),
                (VK_T, "new"),
                (VK_W, "close"),
            ] {
                let route = |ctrl, alt| shell_key(in_edit, vk.into(), ctrl, alt, false);
                assert_eq!(route(true, false).as_deref(), Some(command));
                assert!(route(false, false).is_none());
                assert!(route(true, true).is_none());
            }
        }
        for in_edit in [true, false] {
            assert_eq!(
                shell_key(in_edit, VK_F10.into(), false, false, false).as_deref(),
                Some("menu")
            );
            assert_eq!(
                shell_key(in_edit, VK_F.into(), false, true, false).as_deref(),
                Some("menu")
            );
            assert!(shell_key(in_edit, VK_F10.into(), false, false, true).is_none());
        }
        for vk in [VK_RETURN, VK_UP, VK_DOWN] {
            assert!(shell_key(false, vk.into(), false, false, false).is_none());
            assert!(shell_key(true, vk.into(), false, false, false).is_some());
        }
    }
}
