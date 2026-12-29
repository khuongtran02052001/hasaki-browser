// Track navigation IDs so a canceled previous navigation cannot stop a newer spinner.
fn tab_events(v: &WebView, id: Id, proxy: EventLoopProxy<Ev>) -> windows_core::Result<()> {
    use webview2_com::{
        FaviconChangedEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    };
    let c = core(v)?;
    let mut token = 0;
    unsafe {
        let start = proxy.clone();
        c.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut nav = 0;
                    a.NavigationId(&mut nav)?;
                    let _ = start.send_event(Ev::Load(id, nav, None));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let finish = proxy.clone();
        c.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut nav = 0;
                    a.NavigationId(&mut nav)?;
                    let mut ok = BOOL(0);
                    a.IsSuccess(&mut ok)?;
                    let _ = finish.send_event(Ev::Load(id, nav, Some(ok.as_bool())));
                }
                Ok(())
            })),
            &mut token,
        )?;
        if let Ok(api) = c.cast::<ICoreWebView2_15>() {
            let _ = api.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |_, _| {
                    let _ = proxy.send_event(Ev::IconChanged(id));
                    Ok(())
                })),
                &mut token,
            );
        }
    }
    Ok(())
}
impl App {
    fn fetch_icon(&mut self, id: Id) {
        use webview2_com::GetFaviconCompletedHandler;
        let Some(i) = self.idx(id) else { return };
        let t = &mut self.tabs[i];
        t.icon_epoch += 1;
        let epoch = t.icon_epoch;
        t.favicon = None;
        let Some(api) = t
            .view
            .as_ref()
            .and_then(|v| core(v).ok())
            .and_then(|c| c.cast::<ICoreWebView2_15>().ok())
        else {
            return;
        };
        let p = self.proxy.clone();
        unsafe {
            let _ = api.GetFavicon(
                COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                &GetFaviconCompletedHandler::create(Box::new(move |status, stream| {
                    if status.is_err() {
                        return Ok(());
                    }
                    if let Some(stream) = stream {
                        let mut bytes = Vec::new();
                        let mut buf = [0u8; 4096];
                        loop {
                            let mut read = 0;
                            let hr = stream.Read(
                                buf.as_mut_ptr().cast(),
                                buf.len() as u32,
                                Some(&mut read),
                            );
                            if hr.is_err()
                                || read as usize > buf.len()
                                || bytes.len() + read as usize > favicon::MAX_BYTES
                            {
                                return Ok(());
                            }
                            if read == 0 {
                                break;
                            }
                            bytes.extend_from_slice(&buf[..read as usize]);
                            if hr.0 != 0 {
                                break;
                            }
                        }
                        let _ = p.send_event(Ev::Icon(id, epoch, bytes));
                    }
                    Ok(())
                })),
            );
        }
        self.redraw();
    }
}

// Never tear down a controller inside WebView2's COM event callback.
fn process_scope(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> Option<bool> {
    match kind {
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Some(true),
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Some(false),
        // A transient hang, GPU restart or subframe failure doesn't invalidate a live tab.
        _ => None,
    }
}
fn watch_process(c: &ICoreWebView2, id: Id, proxy: EventLoopProxy<Ev>) -> windows_core::Result<()> {
    let mut token = 0;
    unsafe {
        c.add_ProcessFailed(
            &webview2_com::ProcessFailedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
                    args.ProcessFailedKind(&mut kind)?;
                    if let Some(browser) = process_scope(kind) {
                        let _ = proxy.send_event(Ev::ProcessExit(id, browser));
                    }
                }
                Ok(())
            })),
            &mut token,
        )
    }
}
impl App {
    fn process_exit(&mut self, id: Id, browser: bool) {
        // IDs change when recreating a view. Ignore late callbacks from closed tabs
        // and duplicate browser-exit notifications from the same environment.
        if self.idx(id).is_none() && !self.is_panel(id) {
            return;
        }
        let problem = if browser {
            "webview-browser"
        } else {
            "webview-page"
        };
        diagnostic(&self.dir, problem);
        if browser || self.tab().id == id {
            self.dock.take();
        }
        if browser {
            self.dictionary_id = None;
        }
        if browser || self.is_panel(id) {
            self.urban_panel = false;
            self.panel_check = None;
            self.panel.take();
        }
        for tab in &mut self.tabs {
            if tab.view.is_some() && (browser || tab.id == id) {
                tab.view.take();
                tab.favicon = None;
                tab.loading = false;
                tab.probe = None;
                tab.generation += 1;
                tab.scroll = 0;
                tab.title.clear();
            }
        }
        // Keep the last committed URL. An explicit Reload creates a fresh controller.
        self.layout();
        self.update();
    }
}

// Store one bounded, local record. Never include panic messages, URLs or user input.
fn diagnostic(dir: &std::path::Path, code: &str) {
    let _ = fs::write(
        dir.join("last-failure.txt"),
        format!(
            "{} gio {} {}\n",
            gio::now(),
            env!("CARGO_PKG_VERSION"),
            code
        ),
    );
}
