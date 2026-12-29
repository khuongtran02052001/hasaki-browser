use session::SavedTab;

impl Tab {
    fn snapshot(&self) -> SavedTab {
        SavedTab {
            url: self.url.clone(),
            title: self.title.clone(),
            container: self.container.clone(),
            pin: self.pin,
            muted: self.muted,
        }
    }
}
impl App {
    fn pins(&self) -> usize {
        self.tabs.partition_point(|t| t.pin)
    }
    fn append_saved(&mut self, tab: SavedTab) {
        self.push(tab.url);
        let t = self.tabs.last_mut().unwrap();
        t.container = tab.container;
        t.pin = tab.pin;
        t.title = tab.title;
        t.muted = tab.muted;
    }
    fn insert_saved(&mut self, i: usize, tab: SavedTab) {
        let end = self.tabs.len();
        self.append_saved(tab);
        session::move_tab(&mut self.tabs, &mut self.active, end, i);
        self.select(i);
    }
    fn restore_closed(&mut self) {
        // Complete any outstanding close animations before reinserting at the old slot.
        for i in (0..self.tabs.len()).rev() {
            if self.tabs[i].closing() && self.tabs.len() > 1 {
                self.remove_tab(i);
            }
        }
        if let Some((i, tab)) = self.closed.pop(self.tabs.len(), self.pins()) {
            self.insert_saved(i, tab);
        }
    }
    fn toggle_pin(&mut self, i: usize) {
        self.finish_drag(true);
        if i >= self.tabs.len() || self.tabs[i].closing() || self.tabs[i].opener.is_some() {
            return;
        }
        let to = session::pin_target(i, self.pins());
        let t = &mut self.tabs[i];
        t.pin = !t.pin;
        t.generation += 1;
        t.probe = None;
        if t.pin
            && let Some(v) = &t.view
        {
            resume(v);
            t.warm = false;
            let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
        }
        session::move_tab(&mut self.tabs, &mut self.active, i, to);
        self.sliding = None;
        self.layout()
    }
    fn duplicate(&mut self, i: usize) {
        let Some(t) = self.tabs.get(i) else { return };
        if t.opener.is_some() || t.closing() || (!t.url.is_empty() && private_page(&t.url)) {
            return;
        }
        self.insert_saved((i + 1).max(self.pins()), t.snapshot().duplicate());
    }
    fn save_session(&self) {
        if let Some(store) = &self.session
            && !self.urban_enabled()
        {
            let snap = session::Session::capture(
                self.active,
                self.tabs
                    .iter()
                    .map(|t| (!t.closing() && t.opener.is_none()).then(|| t.snapshot())),
            );
            if store.save(&self.dir, snap).is_err() {
                info(self.hwnd(), "Không lưu được phiên tab của hồ sơ.")
            }
        }
    }
    fn detach(&mut self, i: usize) {
        if self.tabs.len() < 2 || ai_enabled() || self.measurement.is_some() {
            return;
        }
        let t = &self.tabs[i];
        let id = t.id;
        if t.opener.is_some()
            || t.detaching
            || self.tabs.iter().any(|t| t.opener == Some(id))
            || self.downloads.iter().any(|d| d.id == id && d.running())
        {
            return;
        }
        let Some(tab) = t.snapshot().transfer() else {
            info(
                self.hwnd(),
                "Không chuyển trang riêng tư hoặc địa chỉ không hợp lệ sang cửa sổ khác.",
            );
            return;
        };
        let proxy = self.proxy.clone();
        let name = self.profile.name.clone();
        self.tabs[i].detaching = true;
        std::thread::spawn(move || {
            let ok = launch_detached(&name, &tab).is_ok();
            let _ = proxy.send_event(Ev::Detached(id, tab.url, ok));
        });
    }
}

// Use inherited pipes, not the command line or a shared file, for page metadata.
// Keep the source tab until the new process has created its window and controller.
fn launch_detached(profile: &str, tab: &SavedTab) -> std::io::Result<()> {
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
    };
    let mut child = Command::new(std::env::current_exe()?)
        .args(["--profile", profile, "--detached-tab"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    input.write_all(&serde_json::to_vec(tab)?)?;
    drop(input);
    let mut ready = [0; 1];
    child.stdout.take().unwrap().read_exact(&mut ready)?;
    if ready != [1] {
        return Err(std::io::Error::other("Window not ready"));
    }
    Ok(())
}
fn read_detached() -> Option<SavedTab> {
    use std::io::Read;
    let tab: SavedTab = serde_json::from_reader(std::io::stdin().lock().take(128 * 1024)).ok()?;
    tab.transfer()
}
