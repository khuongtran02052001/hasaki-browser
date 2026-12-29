// Network flags are fixed for the lifetime of a WebView2 environment.
impl App {
    // This is a short-lived HTTPS content request, using the same network context as
    // site tabs (including SOCKS5). No WebView renders the UI or receives the user's input.
    fn check_ip(&mut self, dialog: HWND, result: Rc<RefCell<String>>) -> Option<WebView> {
        use webview2_com::{ExecuteScriptCompletedHandler, NavigationCompletedEventHandler};
        let mut builder = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_focused(false)
            .with_visible(false)
            .with_additional_browser_args(self.network.browser_args())
            .with_browser_extensions_enabled(
                !ai_enabled()
                    && (!self.addons.dictionary_off || self.addons.enabled().next().is_some()),
            )
            .with_navigation_handler(|u| {
                u == profile::IP_CHECK || u == "https://api.ipify.org/?format=json"
            })
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny);
        if let Some(env) = self
            .tabs
            .iter()
            .find_map(|t| t.view.as_ref().map(|v| v.environment()))
        {
            builder = builder.with_environment(env);
        }
        let probe = builder.build_as_child(&self.window).ok()?;
        crate::privacy::attach(&probe).ok()?;
        let api = core(&probe).ok()?;
        let target = Rc::downgrade(&result);
        let update = move |ip: Option<std::net::IpAddr>| {
            if let Some(result) = target.upgrade() {
                *result.borrow_mut() =
                    ip.map_or_else(|| "Không đọc được IP".into(), |ip| ip.to_string());
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::InvalidateRect(dialog, std::ptr::null(), 0);
                }
            }
        };
        let mut token = 0;
        unsafe {
            api.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                    let mut ok = BOOL(0);
                    if let Some(a) = args {
                        a.IsSuccess(&mut ok)?;
                    }
                    let Some(c) = sender.filter(|_| ok.as_bool()) else {
                        update(None);
                        return Ok(());
                    };
                    // Edge can render the JSON as a preformatted block or as plain text.
                    const READ_IP: &str = concat!(
                        "location.href === 'https://api.ipify.org/?format=json' ? ",
                        "JSON.parse(document.querySelector('pre')?.textContent || ",
                        "document.body.innerText).ip : null"
                    );
                    let show = update.clone();
                    let callback =
                        ExecuteScriptCompletedHandler::create(Box::new(move |status, text| {
                            let ip = status
                                .ok()
                                .and_then(|_| serde_json::from_str::<std::net::IpAddr>(&text).ok());
                            show(ip);
                            Ok(())
                        }));
                    if c.ExecuteScript(&windows_core::HSTRING::from(READ_IP), &callback)
                        .is_err()
                    {
                        update(None);
                    }
                    Ok(())
                })),
                &mut token,
            )
            .ok()?;
        }
        probe.load_url(profile::IP_CHECK).ok()?;
        Some(probe)
    }

    fn network_popup(&mut self) -> bool {
        if self.urban_enabled() || self.measurement.is_some() {
            return true;
        }
        let h = self.hwnd();
        let current = self.network.clone();
        let d = self.size().2;
        let dark = self.dark;
        let mut tested = false;
        let Some(mut config) = proxy::show(h, d, dark, &current, &mut |dialog, value| {
            tested = true;
            self.check_ip(dialog, value)
        }) else {
            return true;
        };
        config.remember_disabled(&current);
        if config == current {
            return true;
        }
        let restart =
            tested || self.dictionary_id.is_some() || self.tabs.iter().any(|t| t.view.is_some());
        if restart {
            if self.installing || self.downloads.iter().any(|d| d.status == "Đang tải") {
                info(
                    h,
                    "Đợi tải tệp và cài tiện ích hoàn tất trước khi đổi mạng.",
                );
                return true;
            }
            if !confirm(
                h,
                "Áp dụng cấu hình mạng?",
                "WebView2 cần mở lại hồ sơ để đổi mạng. Các tab sẽ đóng và nội dung chưa lưu có thể mất.",
                "Áp dụng và mở lại",
                "Giữ lại",
            ) {
                return true;
            }
        }
        if !self.profile_lock.exclusive() {
            info(
                h,
                "Hãy đóng các cửa sổ khác của cùng hồ sơ trước khi đổi mạng.",
            );
            return true;
        }
        if config.save(&self.dir).is_err() {
            self.profile_lock.share();
            info(h, "Không lưu được cấu hình mạng.");
            return true;
        }
        if !restart {
            self.network = config;
            self.profile_lock.share();
            self.redraw();
            return true;
        }
        if std::env::current_exe()
            .and_then(|exe| {
                std::process::Command::new(exe)
                    .args(["--profile", &self.profile.name])
                    .env("GIO_WAIT_FOR_PROFILE", std::process::id().to_string())
                    .spawn()
            })
            .is_ok()
        {
            return false;
        }
        let restored = current.save(&self.dir).is_ok();
        self.profile_lock.share();
        info(
            h,
            if restored {
                "Không mở lại được. Đã giữ cấu hình cũ."
            } else {
                "Không mở lại được. Kiểm tra network.json trước lần mở sau."
            },
        );
        true
    }
}
fn wait_for_profile() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0},
        System::Threading::*,
    };
    let Some(pid) = std::env::var("GIO_WAIT_FOR_PROFILE")
        .ok()
        .and_then(|p| p.parse::<u32>().ok())
    else {
        return true;
    };
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return true;
        }
        let done = WaitForSingleObject(handle, 15000) == WAIT_OBJECT_0;
        CloseHandle(handle);
        done
    }
}
