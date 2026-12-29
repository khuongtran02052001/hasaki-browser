// COM event arguments must stay on the WebView2 UI thread. Only the tab ID
// travels through Tao, so no unsafe Send and no reentrant controller creation.
struct PendingPopup {
    opener: Id,
    url: String,
    request: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Drop for PendingPopup {
    fn drop(&mut self) {
        // Complete even on a closed opener, failed controller or stopped event loop.
        unsafe {
            let _ = self.deferral.Complete();
        }
    }
}

thread_local! {
    static PENDING_POPUP: RefCell<Option<PendingPopup>> = const { RefCell::new(None) };
}

fn smoke_origin(url: &str) -> Option<url::Origin> {
    if std::env::var_os("GIO_SMOKE_TEST").is_none() || !permitted(url) {
        return None;
    }
    let u = url::Url::parse(url).ok()?;
    (u.scheme() == "http" && u.host_str() == Some("127.0.0.1") && u.port().is_some())
        .then(|| u.origin())
}

fn link_popup(
    args: &ICoreWebView2NewWindowRequestedEventArgs,
    target: &str,
) -> windows_core::Result<bool> {
    unsafe {
        let source = args
            .cast::<ICoreWebView2NewWindowRequestedEventArgs3>()?
            .OriginalSourceFrameInfo()?;
        let mut kind = COREWEBVIEW2_FRAME_KIND_UNKNOWN;
        source
            .cast::<ICoreWebView2FrameInfo2>()?
            .FrameKind(&mut kind)?;
        if kind != COREWEBVIEW2_FRAME_KIND_MAIN_FRAME || ai_enabled() {
            return Ok(false);
        }
        let mut raw = windows_core::PWSTR::null();
        source.Source(&mut raw)?;
        let url = webview2_com::take_pwstr(raw);
        if figma::popup(&url, target) {
            return Ok(true);
        }
        // The isolated smoke harness uses an HTTP loopback origin. Restrict
        // its initial popup to that exact origin or an empty first document.
        Ok(smoke_origin(&url).is_some_and(|parent| {
            matches!(target, "" | "about:blank") || smoke_origin(target) == Some(parent)
        }))
    }
}

fn watch_popups(c: &ICoreWebView2, id: Id, events: EventLoopProxy<Ev>) -> windows_core::Result<()> {
    let mut token = 0;
    unsafe {
        c.add_NewWindowRequested(
            &webview2_com::NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(request) = args else { return Ok(()) };
                request.SetHandled(true)?;
                let mut gesture = BOOL(0);
                request.IsUserInitiated(&mut gesture)?;
                if !gesture.as_bool() {
                    return Ok(());
                }
                let mut raw = windows_core::PWSTR::null();
                request.Uri(&mut raw)?;
                let url = webview2_com::take_pwstr(raw);
                let queue = GetKeyState(VK_CONTROL as i32) < 0;
                if !queue && link_popup(&request, &url).unwrap_or(false) {
                    if PENDING_POPUP.with_borrow(Option::is_some) {
                        return Ok(());
                    }
                    let deferral = request.GetDeferral()?;
                    PENDING_POPUP.replace(Some(PendingPopup {
                        opener: id,
                        url,
                        request,
                        deferral,
                    }));
                    if events.send_event(Ev::Popup(id)).is_err() {
                        PENDING_POPUP.take();
                    }
                } else if permitted(&url) {
                    let _ = events.send_event(Ev::New(id, url, queue));
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

impl App {
    fn open_popup(&mut self, id: Id) {
        let Some(pending) = PENDING_POPUP.take() else {
            return;
        };
        if pending.opener != id
            || self.tab().id != id
            || self.view().is_none()
            || self.tab().closing()
        {
            return;
        }
        let url = if pending.url.is_empty() {
            "about:blank"
        } else {
            &pending.url
        };
        let container = self.tab().container.clone();
        self.push(url.to_owned());
        let i = self.tabs.len() - 1;
        self.tabs[i].opener = Some(id);
        self.tabs[i].container = container;
        match self.build_view(self.tabs[i].id, url, i, Some(&pending.request)) {
            Ok(view) => {
                self.tabs[i].view = Some(view);
                drop(pending);
                self.select(i);
                self.begin_open();
            }
            Err(_) => {
                self.tabs.pop();
                drop(pending);
                info(
                    self.hwnd(),
                    "Không mở được cửa sổ đăng nhập. Hãy thử lại từ tab Figma.",
                );
            }
        }
    }

    fn close_popup(&mut self, id: Id) {
        // Only the linked controller installs this callback. Use its stable
        // ID even after a redirect, reorder, or navigation away from login.
        self.finish_drag(true);
        if let Some(i) = self.idx(id) {
            if self.tabs.len() == 1 {
                self.new_tab(String::new());
            }
            self.remove_tab(i);
            self.layout();
        }
    }
}
