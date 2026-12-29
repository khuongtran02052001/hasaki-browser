use serde_json::{Value, json};
fn resume(v: &WebView) {
    if let Ok(c) = core(v).and_then(|c| c.cast::<ICoreWebView2_3>()) {
        unsafe {
            let _ = c.Resume();
        }
    }
}
fn protocol(v: &WebView, name: &str, params: Value, done: impl FnOnce(Value) + 'static) {
    let Ok(c) = core(v) else { return };
    let cb = webview2_com::CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
        move |status, raw| {
            if status.is_ok() {
                done(serde_json::from_str(&raw).unwrap_or_default())
            }
            Ok(())
        },
    ));
    unsafe {
        let _ = c.CallDevToolsProtocolMethod(
            &windows_core::HSTRING::from(name),
            &windows_core::HSTRING::from(params.to_string()),
            &cb,
        );
    }
}
fn call(v: &WebView, name: &str, p: Value) {
    protocol(v, name, p, |_| {})
}
fn capture(v: &WebView, params: Value, dir: PathBuf) {
    protocol(v, "Page.captureScreenshot", params, move |r| {
        use base64::Engine;
        if let Some(data) = r["data"].as_str()
            && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data)
        {
            let file = dir.join(format!(
                "Hasaki-{}.png",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
            ));
            if fs::write(&file, bytes).is_ok() {
                let _ = std::process::Command::new("explorer.exe")
                    .arg("/select,")
                    .arg(file)
                    .spawn();
            }
        }
    })
}
impl App {
    fn maintain(&mut self) {
        use windows_sys::Win32::System::Threading::*;
        let eco = if self.window.is_minimized() {
            self.minimized
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs()
                >= 60
        } else {
            self.minimized = None;
            false
        };
        if eco != self.eco {
            let state = PROCESS_POWER_THROTTLING_STATE {
                Version: 1,
                ControlMask: 1,
                StateMask: u32::from(eco),
            };
            unsafe {
                if SetProcessInformation(
                    GetCurrentProcess(),
                    ProcessPowerThrottling,
                    (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
                    std::mem::size_of_val(&state) as u32,
                ) != 0
                {
                    self.eco = eco;
                }
            }
        }
        if ai_enabled() || self.measurement.is_some() || self.limit == 0 {
            return;
        }
        let mut m = windows_sys::Win32::System::SystemInformation::MEMORYSTATUSEX::default();
        m.dwLength = std::mem::size_of_val(&m) as u32;
        unsafe {
            windows_sys::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut m);
        }
        for i in 0..self.tabs.len() {
            let t = &self.tabs[i];
            if i == self.active
                || t.warm
                || t.probe.is_some()
                || self.protected(t)
                || t.last.elapsed().as_secs() < if m.dwMemoryLoad > 80 { 3 } else { 21 }
            {
                continue;
            }
            let Some(v) = &t.view else { continue };
            if playing(v) {
                continue;
            }
            if let Ok(c) = core(v).and_then(|c| c.cast::<ICoreWebView2_3>()) {
                let p = self.proxy.clone();
                let id = t.id;
                let g = t.generation;
                let cb =
                    webview2_com::TrySuspendCompletedHandler::create(Box::new(move |hr, ok| {
                        let _ = p.send_event(Ev::Warm(id, g, hr.is_ok() && ok));
                        Ok(())
                    }));
                if unsafe { c.TrySuspend(&cb) }.is_ok() {
                    self.tabs[i].warm = true;
                }
            }
        }
    }
    fn fe_menu(&mut self) {
        let rows = [
            ("Dev Dock · Console, JSON, Vitals", "dock"),
            ("Chia đôi · 50/50", "half"),
            ("Chia đôi · Mobile 390 × 844", "dual"),
            ("Chia đôi · Tablet 768 × 1024", "tablet"),
            ("Đóng khung phụ", "single"),
            ("Tab container", "container"),
            ("Đo CSS và màu · Esc để tắt", "inspect"),
            ("Chụp toàn trang", "full"),
            ("Chụp phần tử", "element"),
            ("Tải lại bỏ cache", "hard"),
            ("Tắt cache", "nocache"),
            ("Slow 3G", "slow"),
            ("Offline", "offline"),
            ("CPU ×4", "cpu"),
            ("Khôi phục mạng, CPU, cache", "reset"),
            ("Sửa Local Storage", "localStorage"),
            ("Sửa Session Storage", "sessionStorage"),
            ("Sửa cookie của trang", "cookie"),
            ("Xóa dữ liệu origin", "clear"),
        ];
        let menu = Menu::new(
            "Frontend",
            rows.iter()
                .map(|(title, _)| Item::new("code", *title))
                .collect(),
        );
        if let Some(i) = flyout::show(self.hwnd(), self.dark, Anchor::Right, &menu) {
            self.fe(rows[i].1)
        }
    }
    fn fe(&mut self, action: &str) {
        let h = self.hwnd();
        if action == "dock" {
            self.toggle_dock();
            return;
        }
        let url = self.tab().url.clone();
        if action == "container" {
            if let Some(name) = prompt(h, "Container", "Tên tài khoản thử nghiệm", "Dev")
                && (1..=24).contains(&name.len())
                && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            {
                self.push(if permitted(&url) { url } else { String::new() });
                self.tabs.last_mut().unwrap().container = Some(format!("FE-{name}"));
                self.select(self.tabs.len() - 1);
            }
            return;
        }
        if private_page(&url) {
            return;
        }
        if matches!(action, "dual" | "half" | "tablet" | "single") {
            let preset = match action {
                "dual" => scene::Split::Mobile,
                "tablet" => scene::Split::Tablet,
                _ => scene::Split::Half,
            };
            let close = action == "single" || (self.dual.is_some() && self.split == preset);
            self.dual.take();
            self.split = preset;
            if !close
                && ai_allowed(&url)
                && self.page_area().2 > 360
                && let Some(v) = self.view()
            {
                let env = v.environment();
                let bounds = self.web_rect(self.split.bounds(self.page_area()).1);
                let mut b = WebViewBuilder::new_with_web_context(&mut self.ctx)
                    .with_environment(env)
                    .with_background_color(background(self.dark))
                    .with_bounds(bounds)
                    .with_navigation_handler(|u| ai_allowed(&u))
                    .with_new_window_req_handler(|_, _| NewWindowResponse::Deny);
                if let Some(name) = self.tabs[self.active].container.clone() {
                    b = b.with_profile_name(name);
                }
                if let Ok(view) = b.build_as_child(&self.window)
                    && crate::privacy::attach(&view).is_ok()
                {
                    set_background(&view, self.dark);
                    let _ = self.watch_downloads(&view, self.tab().id);
                    if self.tab().muted {
                        let _ = core(&view)
                            .and_then(|c| unsafe { c.cast::<ICoreWebView2_8>()?.SetIsMuted(true) });
                    }
                    if let Some((width, height)) = self.split.device() {
                        call(
                            &view,
                            "Emulation.setDeviceMetricsOverride",
                            json!({"width":width,"height":height,"mobile":true,"deviceScaleFactor":1}),
                        );
                    }
                    let _ = view.load_url(&url);
                    self.dual = Some(view);
                }
            }
            self.layout();
            return;
        }
        let Some(v) = self.view() else { return };
        let Some(origin) = url::Url::parse(&url)
            .ok()
            .map(|u| u.origin().ascii_serialization())
        else {
            return;
        };
        match action {
            "hard" => call(v, "Page.reload", json!({"ignoreCache":true})),
            "nocache" => call(v, "Network.setCacheDisabled", json!({"cacheDisabled":true})),
            "cpu" => call(v, "Emulation.setCPUThrottlingRate", json!({"rate":4})),
            "slow" | "offline" | "reset" => {
                let slow = action == "slow";
                call(
                    v,
                    "Network.emulateNetworkConditions",
                    json!({"offline":action=="offline","latency":if slow{400}else{0},"downloadThroughput":if slow{50000}else{-1},"uploadThroughput":if slow{30000}else{-1}}),
                );
                if action == "reset" {
                    call(v, "Emulation.setCPUThrottlingRate", json!({"rate":1}));
                    call(
                        v,
                        "Network.setCacheDisabled",
                        json!({"cacheDisabled":false}),
                    );
                }
            }
            "inspect" => {
                let _ = v.evaluate_script(include_str!("inspect.js"));
            }
            "full" => {
                let p = self.proxy.clone();
                let id = self.tab().id;
                let nav = self.tab().navigation;
                protocol(v, "Page.getLayoutMetrics", json!({}), move |r| {
                    let box2 = &r["cssContentSize"];
                    let rect = json!([box2["x"], box2["y"], box2["width"], box2["height"]]);
                    let _ = p.send_event(Ev::Capture(id, nav, rect.to_string()));
                });
            }
            "element" => {
                if let Some(selector) = prompt(h, "Ảnh PNG", "CSS selector", "main") {
                    let p = self.proxy.clone();
                    let id = self.tab().id;
                    let nav = self.tab().navigation;
                    let expr = format!(
                        "(()=>{{if(location.origin!=={})return;const r=document.querySelector({})?.getBoundingClientRect();if(r)return [r.x+scrollX,r.y+scrollY,r.width,r.height]}})()",
                        json!(origin),
                        json!(selector)
                    );
                    let _ = v.evaluate_script_with_callback(&expr, move |raw| {
                        let _ = p.send_event(Ev::Capture(id, nav, raw));
                    });
                }
            }
            "clear" if ask(h, &format!("Xóa cookie và storage của {origin}?")) => {
                call(
                    v,
                    "Storage.clearDataForOrigin",
                    json!({"origin":origin,"storageTypes":"cookies,local_storage"}),
                );
                let _ = v.evaluate_script(&format!(
                    "if(location.origin==={})sessionStorage.clear()",
                    json!(origin)
                ));
            }
            "localStorage" | "sessionStorage" | "cookie" => {
                if let Some(key) = prompt(h, "Khóa", &origin, "")
                    && !key.is_empty()
                    && let Some(value) = prompt(h, "Giá trị", "Để trống để xóa", "")
                {
                    let expr = format!(
                        "(()=>{{if(location.origin!=={})return;const k={},v={},a={};if(a==='cookie')document.cookie=encodeURIComponent(k)+'='+encodeURIComponent(v)+'; Path=/; SameSite=Lax'+(v?'':'; Max-Age=0');else if(v)window[a].setItem(k,v);else window[a].removeItem(k)}})()",
                        json!(origin),
                        json!(key),
                        json!(value),
                        json!(action)
                    );
                    let _ = v.evaluate_script(&expr);
                }
            }
            _ => {}
        }
    }
}
