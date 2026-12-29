// Desktop commands kept separate from WebView creation.
impl App {
    fn auto(&mut self) {
        if self.limit != AUTO {
            return;
        }
        let mut stats = windows_sys::Win32::System::SystemInformation::MEMORYSTATUSEX::default();
        stats.dwLength = std::mem::size_of_val(&stats) as u32;
        if unsafe {
            windows_sys::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut stats)
        } != 0
        {
            self.budget = auto_limit(
                stats.dwMemoryLoad,
                stats.ullAvailPhys / (1024 * 1024),
                self.budget,
            );
        }
    }
    fn queue_url(&mut self, url: &str) {
        if let Some(url) = queue_url(url, self.tabs.iter().map(|t| &t.url)) {
            self.push(url);
            self.begin_open();
            self.addr.set(&self.tab().url);
            self.redraw();
        }
    }
    fn shield(&mut self) {
        let h = self.hwnd();
        let site = self
            .view()
            .and_then(|v| v.url().ok())
            .and_then(|v| origin(&v).or_else(|| http_origin(&v)))
            .unwrap_or_else(|| "Chưa có trang web".into());
        let menu = Menu::new(
            "Bảo mật và dữ liệu",
            vec![
                Item::new("globe", &site),
                Item::new("history", "Lưu thêm lịch sử bằng DPAPI")
                    .selected(self.remember)
                    .group(),
                Item::new("trash", "Xóa lịch sử và địa chỉ gần đây").danger(),
                Item::new("trash", "Xóa cookie, bộ nhớ đệm và dữ liệu web…").danger(),
                Item::new("shield", "Quyền trang web").group(),
            ],
        )
        .submenu();
        match flyout::show(h, self.dark, Anchor::Right, &menu) {
            Some(0) | Some(4) => info(
                h,
                &format!(
                    "{site}\n\nHasaki chặn chứng chỉ lỗi, liên kết mở ứng dụng ngoài và quyền đọc clipboard, thông báo, truy cập tệp. Camera, micrô và vị trí cần thao tác trên cùng nguồn HTTPS và quyết định của WebView2.\n\nMỗi hồ sơ tự lưu tối đa 300 địa chỉ gần đây bằng DPAPI để gợi ý, kể cả khi tắt lưu lịch sử. Khi bật Urban, Hasaki tạm dừng lưu và đọc các gợi ý này. Xóa lịch sử sẽ xóa cả địa chỉ gần đây."
                ),
            ),
            Some(1) => {
                if !self.remember {
                    if !ask(
                        h,
                        "Lưu lịch sử phiên này và các phiên sau bằng DPAPI? Tên miền và đường dẫn có thể chứa thông tin cá nhân. Hasaki bỏ truy vấn, phần sau dấu # và một số đường dẫn nhạy cảm.",
                    ) {
                        return;
                    }
                    if fs::write(self.dir.join("remember"), "1").is_err() {
                        info(h, "Không lưu được tùy chọn.");
                        return;
                    }
                    self.remember = true;
                    self.dirty_history = true;
                    self.flush();
                } else if ask(
                    h,
                    "Dừng lưu và xóa tệp lịch sử Hasaki? Hồ sơ vẫn lưu tối đa 300 địa chỉ gần đây cho gợi ý. Chọn Xóa lịch sử để xóa cả các địa chỉ này.",
                ) {
                    let file = self.dir.join("history.dpapi");
                    if (file.exists() && fs::remove_file(file).is_err())
                        || fs::remove_file(self.dir.join("remember")).is_err()
                    {
                        info(h, "Không xóa được tệp hoặc cài đặt.");
                        return;
                    }
                    self.remember = false;
                }
            }
            Some(2)
                if ask(
                    h,
                    "Xóa lịch sử, địa chỉ gần đây và tab vừa đóng của hồ sơ này? Cookie vẫn được giữ.",
                ) =>
            {
                self.clear_history()
            }
            Some(3)
                if ask(
                    h,
                    "Xóa dữ liệu web của hồ sơ này? Bạn có thể bị đăng xuất. Trang đang mở có thể ghi lại dữ liệu.",
                ) =>
            {
                if let Some(view) = self.view() {
                    match crate::privacy::clear(view) {
                        Ok(()) => info(h, "Đã xóa dữ liệu web."),
                        Err(e) => info(h, &format!("Không xóa được dữ liệu web. {e}")),
                    }
                } else {
                    info(h, "Cần mở một trang web trước để WebView2 khởi tạo hồ sơ.")
                }
            }
            _ => {}
        }
    }
    fn is_panel(&self, id: Id) -> bool {
        self.panel
            .as_ref()
            .is_some_and(|(current, _)| *current == id)
    }
    fn hide_panel(&mut self) {
        self.urban_panel = false;
        self.panel_check = None;
        self.panel.take();
        self.layout();
        if let Some(v) = self.view() {
            let _ = v.focus();
        } else {
            self.addr.focus()
        }
    }
    fn panel_error(&mut self, reason: &str) {
        let urban = self.urban_panel;
        self.hide_panel();
        if urban {
            info(
                self.hwnd(),
                &format!(
                    "{reason}\n\nChưa xác nhận kết nối VPN. Cập nhật WebView2 Evergreen rồi mở lại bảng Urban. Có thể xem trang Urban VPN cho Windows trong menu Tiện ích."
                ),
            );
        } else {
            info(self.hwnd(), reason);
        }
    }
    fn provider_help(&mut self) {
        info(
            self.hwnd(),
            "Chọn quốc gia trong bảng Urban và bấm Connect nếu cần. Chỉ tin trạng thái được Urban xác nhận. Bấm Urban để hiện hoặc ẩn bảng. Đóng bảng không phải lệnh ngắt VPN. Ngắt trong Urban trước khi thoát.\n\nTiện ích chỉ chạy trong hồ sơ này. Nếu bảng lỗi, dùng mục Urban VPN cho Windows trong menu Tiện ích. Ứng dụng Windows có thể đổi kết nối của cả máy.",
        );
    }
    fn poll_panel(&mut self) {
        let Some((due, sent)) = self.panel_check else {
            return;
        };
        if Instant::now() < due {
            return;
        }
        let Some((id, v)) = &self.panel else {
            self.panel_check = None;
            return;
        };
        let p = self.proxy.clone();
        let id = *id;
        // Only check whether the packaged mount point rendered. Never read text,
        // the selected country, form values or the user's connection state.
        if !sent
            && v.evaluate_script_with_callback(
                "document.getElementById('app') ? Boolean(document.getElementById('app').childElementCount) : null",
                move |value| {
                    let _ = p.send_event(Ev::PanelChecked(id, value.parse::<bool>().ok()));
                },
            )
            .is_ok()
        {
            self.panel_check = Some((Instant::now() + Duration::from_secs(6), true));
        } else {
            // Some runtimes decline script inspection of extensions. Unknown is
            // not proof of a blank popup and must not dismiss a functioning panel.
            self.panel_check=None;
        }
    }
    pub fn urban_enabled(&self) -> bool {
        self.addons
            .find(addons::Kind::Urban)
            .is_some_and(|a| a.enabled)
    }
    fn open_panel(&mut self, url: &str, urban: bool) -> AddonResult<()> {
        if self.panel.is_some() {
            self.hide_panel();
        }
        self.next_id += 1;
        let id = self.next_id;
        let view = self.make(id, url)?;
        view.set_visible(true)?;
        let _ = view.focus();
        self.panel = Some((id, view));
        self.urban_panel = urban;
        if urban {
            self.panel_check = Some((Instant::now() + Duration::from_secs(15), false));
        }
        self.layout();
        Ok(())
    }
    fn urban_open(&mut self) {
        if self.urban_panel {
            self.hide_panel();
        } else if let Some(url) = self
            .addons
            .find(addons::Kind::Urban)
            .and_then(addons::Addon::popup_url)
        {
            if let Err(e) = self.open_panel(&url, true) {
                info(self.hwnd(), &format!("Không mở được bảng Urban. {e}"));
            }
        } else {
            self.extensions();
        }
    }
    fn extensions(&mut self) {
        let h = self.hwnd();
        if self.installing {
            info(h, "Đang tải Urban VPN Proxy…");
            return;
        }
        let mut menu = Menu::profile_extensions(&self.addons);
        menu.title = format!("Tiện ích · {}", self.profile.label());
        // Never adopt an old shared installation. Only Default offers cleanup.
        if self.profile.name == "Default"
            && [
                "urban.crx",
                "urban-profile",
                "urban-addon",
                "urban-next",
                "urban-previous",
            ]
            .iter()
            .any(|p| self.dir.join(p).exists())
        {
            menu.items.push(
                Item::new("trash", "Dọn dữ liệu Urban bản cũ…")
                    .danger()
                    .command("urban-legacy"),
            );
        }
        let Some(i) = flyout::show(h, self.dark, Anchor::Right, &menu) else {
            return;
        };
        match menu.items[i].command {
            "website" => self.new_tab(urban::WINDOWS_APP.into()),
            "privacy" => self.new_tab("https://www.urban-vpn.com/about-us/privacy/".into()),
            "urban-legacy" => {
                if ask(
                    h,
                    "Xóa gói cũ và toàn bộ cookie, dữ liệu web của cửa sổ Urban riêng trước phiên bản 1.1.2? Các tiện ích đã cài theo hồ sơ được giữ nguyên.",
                ) && let Err(e) = urban::uninstall_legacy(&self.dir)
                {
                    info(h, e);
                }
            }
            "urban-install" => {
                if !self.network.proxy().is_empty() {
                    info(
                        h,
                        "Tắt proxy thủ công trong Proxy và DNS trước khi cài Urban VPN.",
                    );
                    return;
                }
                if !ask(
                    h,
                    &format!(
                        "Tải Urban VPN Proxy từ Chrome Web Store và bật trong hồ sơ {}?\n\nChỉ dành cho người từ 18 tuổi. Urban có thể quản lý proxy, tab, tiện ích và đọc, sửa dữ liệu trên mọi trang trong hồ sơ này, kể cả khi VPN chưa kết nối. Tùy tính năng và chấp thuận, hãng có thể xử lý địa chỉ web và nội dung trao đổi với AI.\n\nKhi bật Urban, Hasaki khóa kho mật khẩu và cài đặt proxy của hồ sơ này. Nên tạo hồ sơ riêng nếu có dữ liệu nhạy cảm. Kiểm tra kết nối trong bảng Urban.",
                        self.profile.label()
                    ),
                ) {
                    return;
                }
                self.installing = true;
                self.layout();
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let _ = proxy.send_event(Ev::UrbanDownloaded(crate::provider::download()));
                });
            }
            action => {
                if let Err(e) = self.manage_addon(action, i) {
                    info(h, &format!("Không thể thay đổi tiện ích. {e}"));
                }
            }
        }
    }
    fn about(&self) {
        let status = if self.addons.dictionary_off {
            "Tra nhanh đang tắt."
        } else if self.dictionary_id.is_some() {
            "Đã nạp tiện ích tra nhanh."
        } else if self.view().is_none() {
            "Tra nhanh nạp khi bạn mở trang web."
        } else {
            "WebView2 không nạp được tiện ích tra nhanh."
        };
        info(
            self.hwnd(),
            &format!(
                "Hasaki Browser v{version}  ·  Windows x64\nRust + WebView2  ·  Dựa trên Ferrite (MIT)\n\n{status}\nBôi đen để tra Anh–Việt. Chỉ gửi tới MyMemory sau khi đồng ý. Tự dịch có hiệu lực trong tài liệu hiện tại.\n\nDữ liệu từ điển: Từ điển Anh–Việt thichhoc.com (thichhoc-dict), giấy phép CC BY-SA 4.0.\nhttps://github.com/thichhoc-org/thichhoc-dict\nNguồn gốc: WordNet 3.1 (Princeton), CMUdict (CMU), Wiktionary.\nĐã chỉnh sửa dữ liệu.\n\nCtrl+L  Thanh địa chỉ     Ctrl+B  Danh sách tab\nAlt+Enter  Xếp tab chờ     Ctrl+Shift+S  Cho tab nghỉ",
                version = env!("CARGO_PKG_VERSION")
            ),
        )
    }
    fn tabs_context(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let t = &self.tabs[i];
        let menu = Menu::new(
            "Tùy chọn tab",
            vec![
                Item::new("pin", if t.pin { "Bỏ ghim tab" } else { "Ghim tab" }),
                Item::new(
                    if t.muted { "muted" } else { "speaker" },
                    if t.muted {
                        "Bật tiếng tab"
                    } else {
                        "Tắt tiếng tab"
                    },
                ),
                Item::new("copy", "Nhân đôi tab"),
                Item::new("tabs", "Chuyển sang cửa sổ mới"),
                Item::new(
                    "close",
                    if t.pin {
                        "Bỏ ghim để đóng"
                    } else {
                        "Đóng tab"
                    },
                ),
                Item::new("trash", "Đóng các tab khác…").danger(),
            ],
        );
        match flyout::show(self.hwnd(), self.dark, Anchor::Pointer, &menu) {
            Some(0) => self.toggle_pin(i),
            Some(1) => self.toggle_mute(i),
            Some(2) => self.duplicate(i),
            Some(3) => self.detach(i),
            Some(4) if !self.tabs[i].pin => {
                let _ = self.proxy.send_event(Ev::Cmd(format!("close:{i}")));
            }
            Some(5)
                if ask(
                    self.hwnd(),
                    "Đóng các tab khác? Dữ liệu chưa lưu có thể mất.",
                ) =>
            {
                self.tabs[i].motion = None;
                self.select(i);
                for j in (0..self.tabs.len()).rev() {
                    if j != i {
                        self.close_tab(j);
                    }
                }
                self.layout();
            }
            _ => {}
        }
    }
}
impl App {
    fn quick_switch(&mut self) {
        use switcher::{Choice, Switcher, Target};
        let mut items: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| {
                Choice::new(
                    &t.label(),
                    &t.url,
                    Target::Tab(i),
                    t.view.is_none() && !t.url.is_empty(),
                )
            })
            .collect();
        for endpoint in radar::listeners() {
            let url = format!("http://{endpoint}/");
            items.push(Choice::new(
                &format!("Localhost · {}", endpoint.port()),
                &url,
                Target::Listener(url.clone()),
                false,
            ));
        }
        let index = Switcher::new(items, &self.bookmarks, &self.history);
        match quick::show(self.hwnd(), index, self.dark, self.window.scale_factor()) {
            Some(Target::Tab(i)) => self.select(i),
            Some(Target::Listener(url) | Target::History(url) | Target::Bookmark(url)) => {
                self.go(&url)
            }
            None => {}
        }
    }
    fn bookmark_context(&mut self, index: usize) {
        let hwnd = self.hwnd();
        let Some(row) = self.bookmarks.get(index) else {
            return;
        };
        let mut entries = self.bookmarks.clone();
        let menu = Menu::new(
            "Dấu trang",
            vec![
                Item::new("plus", "Mở trong tab mới"),
                Item::new("star", "Chỉnh sửa…"),
                Item::new("trash", "Xóa dấu trang").danger(),
            ],
        );
        match flyout::show(hwnd, self.dark, Anchor::Pointer, &menu) {
            Some(0) => {
                self.new_tab(row.url.clone());
                return;
            }
            Some(1) => {
                let Some(title) = prompt(hwnd, "Sửa dấu trang", "Tên hiển thị", &row.title)
                else {
                    return;
                };
                let Some(url) = prompt(hwnd, "Sửa dấu trang", "Địa chỉ trang web", &row.url)
                else {
                    return;
                };
                if !permitted(&url) || private_page(&url) {
                    info(hwnd, "Địa chỉ không được lưu làm dấu trang.");
                    return;
                }
                entries[index].title = clean_label(&title);
                entries[index].url = url;
            }
            Some(2) => {
                entries.remove(index);
            }
            _ => return,
        }
        save(&self.dir.join("bookmarks.tsv"), &entries);
        self.bookmarks = entries;
        self.redraw();
    }
}

type AddonResult<T> = Result<T, Box<dyn std::error::Error>>;
enum AddonChange {
    Dictionary,
    Local(PathBuf),
    Muse(PathBuf),
    Urban(Vec<u8>),
    Toggle(usize),
    Delete(usize),
}
impl App {
    fn load_addons(&mut self, v: &WebView) -> AddonResult<()> {
        let mut changed = false;
        let h = self.hwnd();
        for a in &mut self.addons.entries {
            if !a.enabled {
                crate::extension::disable(v, &a.runtime)?;
                continue;
            }
            let result = a
                .validate(&self.dir)
                .map_err(Into::into)
                .and_then(|_| crate::extension::enable(v, &a.runtime, &a.path(&self.dir)));
            match result {
                Ok(id) if a.runtime != id => {
                    a.runtime = id;
                    changed = true;
                }
                Ok(_) => {}
                Err(e) => {
                    crate::extension::disable(v, &a.runtime)?;
                    a.enabled = false;
                    changed = true;
                    info(h, &format!("Không nạp được {}. {e}", a.label()));
                }
            }
        }
        if changed {
            self.layout();
            self.addons.save(&self.dir)?;
        }
        Ok(())
    }
    fn manage_addon(&mut self, action: &str, i: usize) -> AddonResult<()> {
        let h = self.hwnd();
        let change = match action {
            "addon" => {
                let a = &self.addons.entries[i];
                let menu = Menu::addon(a);
                let Some(row) = flyout::show(h, self.dark, Anchor::Right, &menu) else {
                    return Ok(());
                };
                match menu.items[row].command {
                    "popup" => {
                        let url = a.popup_url().ok_or("Tiện ích chưa được bật.")?;
                        return self.open_panel(&url, a.kind == addons::Kind::Urban);
                    }
                    "toggle"
                        if !a.enabled
                            && a.kind == addons::Kind::Urban
                            && !self.network.proxy().is_empty() =>
                    {
                        return Err(
                            "Tắt proxy thủ công trong Proxy và DNS trước khi bật Urban VPN.".into(),
                        );
                    }
                    "toggle" => AddonChange::Toggle(i),
                    "delete"
                        if ask(
                            h,
                            &format!(
                                "Gỡ {} và xóa thư mục tiện ích khỏi hồ sơ {}?",
                                a.label(),
                                self.profile.label()
                            ),
                        ) =>
                    {
                        AddonChange::Delete(i)
                    }
                    _ => return Ok(()),
                }
            }
            "muse-import" | "addon-import" => {
                let muse = action == "muse-import";
                let Some(path) = pick_addon(h, self.dark, self.profile.label(), muse)? else {
                    return Ok(());
                };
                if muse {
                    AddonChange::Muse(path)
                } else {
                    AddonChange::Local(path)
                }
            }
            "dictionary" => AddonChange::Dictionary,
            _ => return Ok(()),
        };
        self.apply_addon(change)
    }
    fn apply_addon(&mut self, change: AddonChange) -> AddonResult<()> {
        if !self.profile_lock.exclusive() {
            return Err("Đóng cửa sổ khác của cùng hồ sơ rồi thử lại.".into());
        }
        let result = self.change_addon(change);
        self.profile_lock.share();
        self.layout();
        result
    }
    fn change_addon(&mut self, change: AddonChange) -> AddonResult<()> {
        use crate::extension::{add, disable, enable, remove, translate};
        // Re-read under the profile lease, including after an asynchronous download.
        let mut next = addons::Catalog::load(&self.dir)?;
        if next != self.addons {
            return Err("Danh sách tiện ích đã thay đổi. Mở lại hồ sơ.".into());
        }
        if self.panel.is_some() {
            self.hide_panel();
        }
        if self.addons.dictionary_off
            && self.addons.enabled().next().is_none()
            && self.tabs.iter().any(|t| t.view.is_some())
        {
            return Err(
                "Hãy đóng các tab web và bật tiện ích từ Tab mới để khởi tạo lại WebView2.".into(),
            );
        }
        // No controller on the start page unless the user explicitly manages an extension.
        let temporary = if self
            .tabs
            .iter()
            .all(|t| t.container.is_some() || t.view.is_none())
        {
            Some(
                WebViewBuilder::new_with_web_context(&mut self.ctx)
                    .with_visible(false)
                    .with_focused(false)
                    .with_additional_browser_args(self.network.browser_args())
                    .with_browser_extensions_enabled(true)
                    .build_as_child(&self.window)?,
            )
        } else {
            None
        };
        let v = self
            .tabs
            .iter()
            .filter(|t| t.container.is_none())
            .find_map(|t| t.view.as_ref())
            .or(temporary.as_ref())
            .ok_or("WebView2 chưa sẵn sàng")?;
        if matches!(change, AddonChange::Dictionary) {
            let path = dictionary_root(&self.root, &self.dir);
            next.dictionary_off = !next.dictionary_off;
            let id = match &self.dictionary_id {
                Some(id) => id.clone(),
                None => translate(v, path)?,
            };
            if next.dictionary_off {
                remove(v, &id)?;
            }
            if let Err(e) = next.save(&self.dir) {
                if next.dictionary_off {
                    let _ = translate(v, path);
                } else {
                    let _ = remove(v, &id);
                }
                return Err(e.into());
            }
            self.dictionary_id = (!next.dictionary_off).then_some(id);
        } else if let AddonChange::Delete(i) = change {
            remove(v, &next.entries[i].runtime)?;
            return Ok(self.addons.uninstall(&self.dir, i)?);
        } else if let AddonChange::Toggle(i) = change {
            let a = &self.addons.entries[i];
            if a.enabled {
                disable(v, &a.runtime)?;
            } else {
                a.validate(&self.dir)?;
                next.entries[i].runtime = enable(v, &a.runtime, &a.path(&self.dir))?;
            }
            next.entries[i].enabled = !a.enabled;
            if let Err(e) = next.save(&self.dir) {
                if a.enabled {
                    enable(v, &a.runtime, &a.path(&self.dir))?;
                } else {
                    disable(v, &next.entries[i].runtime)?;
                }
                return Err(e.into());
            }
        } else {
            let mut a = match change {
                AddonChange::Local(path) => addons::import(&self.dir, &path)?,
                AddonChange::Muse(path) => addons::import_muse(&self.dir, &path)?,
                AddonChange::Urban(bytes) => addons::import_urban(&self.dir, &bytes)?,
                _ => unreachable!(),
            };
            let path = a.path(&self.dir);
            a.runtime = match add(v, &path) {
                Ok(id) => id,
                Err(e) => {
                    let _ = addons::discard(&self.dir, &a);
                    return Err(e);
                }
            };
            if next.entries.iter().any(|b| b.runtime == a.runtime)
                || self.dictionary_id.as_ref() == Some(&a.runtime)
            {
                let _ = remove(v, &a.runtime);
                let _ = addons::discard(&self.dir, &a);
                for b in next
                    .entries
                    .iter()
                    .filter(|b| b.enabled && b.runtime == a.runtime)
                {
                    add(v, &b.path(&self.dir))?;
                }
                if self.dictionary_id.as_ref() == Some(&a.runtime) {
                    translate(v, dictionary_root(&self.root, &self.dir))?;
                }
                return Err("ID tiện ích đã có trong hồ sơ.".into());
            }
            next.entries.push(a.clone());
            if let Err(e) = next.save(&self.dir) {
                remove(v, &a.runtime)?;
                addons::discard(&self.dir, &a)?;
                return Err(e.into());
            }
        }
        self.addons = next;
        Ok(())
    }
}
