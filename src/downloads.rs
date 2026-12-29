// DownloadOperation stays on WebView2's STA. The event loop only receives a wakeup.
#[derive(Clone)]
pub(crate) struct Download {
    id: Id,
    pub path: PathBuf,
    pub op: Option<ICoreWebView2DownloadOperation>,
    pub done: bool,
    pub progress: Option<u8>,
}
impl Download {
    fn running(&self) -> bool {
        self.op.is_some()
    }
    pub fn poll(&mut self) {
        let Some(op) = &self.op else { return };
        unsafe {
            let (mut got, mut total) = (0, 0);
            if op.BytesReceived(&mut got).is_ok()
                && op.TotalBytesToReceive(&mut total).is_ok()
                && total > 0
            {
                self.progress = Some((got.saturating_mul(100) / total).clamp(0, 100) as u8);
            }
            let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
            if op.State(&mut state).is_err() {
                self.op = None;
                return;
            }
            if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                return;
            }
            if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                let mut path = windows_core::PWSTR::null();
                if op.ResultFilePath(&mut path).is_ok() {
                    self.path = PathBuf::from(webview2_com::take_pwstr(path));
                    self.done = self.path.is_absolute();
                }
            }
            self.op = None;
        }
    }
}
impl App {
    fn watch_downloads(&self, v: &WebView, id: Id) -> windows_core::Result<()> {
        let incoming = Rc::downgrade(&self.incoming);
        let proxy = self.proxy.clone();
        let mut token = 0;
        unsafe {
            core(v)?.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
                &webview2_com::DownloadStartingEventHandler::create(Box::new(move |_, args| {
                    let (Some(args), Some(queue)) = (args, incoming.upgrade()) else {
                        return Ok(());
                    };
                    let op = args.DownloadOperation()?;
                    let mut path = windows_core::PWSTR::null();
                    args.ResultFilePath(&mut path)?;
                    let path = webview2_com::take_pwstr(path).into();
                    queue.borrow_mut().push(Download {
                        id,
                        path,
                        done: false,
                        progress: None,
                        op: Some(op),
                    });
                    let _ = proxy.send_event(Ev::Downloads);
                    // Keep WebView2's own download prompts and checks enabled.
                    Ok(())
                })),
                &mut token,
            )
        }
    }
    fn poll_downloads(&mut self) {
        self.downloads.append(&mut self.incoming.borrow_mut());
        let before = self.download_progress();
        for d in &mut self.downloads {
            d.poll();
        }
        while self.downloads.len() > 40 {
            let Some(i) = self.downloads.iter().position(|d| !d.running()) else {
                break;
            };
            self.downloads.remove(i);
        }
        let progress = self.download_progress();
        self.download_due = (progress > 0).then(|| Instant::now() + Duration::from_millis(250));
        if before != progress || progress > 0 {
            self.repaint_strip(true)
        }
    }
    pub fn download_progress(&self) -> u8 {
        self.downloads
            .iter()
            .rev()
            .find(|d| d.running())
            .map_or(0, |d| d.progress.unwrap_or(1).max(1))
    }
    fn show_downloads(&mut self) {
        self.poll_downloads();
        let owner = self.hwnd();
        let Some((index, action)) = shelf::show(owner, self.dark, self.size().2, &self.downloads)
        else {
            return;
        };
        let d = &mut self.downloads[index];
        d.poll();
        if action == shelf::Action::Cancel {
            if let Some(op) = &d.op
                && unsafe { op.Cancel() }.is_err()
            {
                info(owner, "Không hủy được lượt tải.")
            }
            self.poll_downloads();
            return;
        }
        if !d.done || !d.path.is_file() {
            info(owner, "Không tìm thấy tệp đã tải.");
            return;
        }
        match action {
            shelf::Action::Folder => {
                if let Some(windir) = std::env::var_os("WINDIR") {
                    let _ = std::process::Command::new(PathBuf::from(windir).join("explorer.exe"))
                        .arg("/select,")
                        .arg(&d.path)
                        .spawn();
                }
            }
            shelf::Action::Open => {
                use std::os::windows::ffi::OsStrExt;
                use windows_sys::Win32::UI::Shell::ShellExecuteW;
                let file: Vec<u16> = d.path.as_os_str().encode_wide().chain([0]).collect();
                if ask(
                    owner,
                    &format!(
                        "Mở tệp {}? Chỉ tiếp tục nếu bạn tin cậy nguồn tải.",
                        d.path.display()
                    ),
                ) {
                    let result = unsafe {
                        ShellExecuteW(
                            owner,
                            windows_sys::core::w!("open"),
                            file.as_ptr(),
                            std::ptr::null(),
                            std::ptr::null(),
                            SW_SHOWNORMAL,
                        )
                    };
                    if (result as usize) <= 32 {
                        info(owner, "Windows không mở được tệp này.")
                    }
                }
            }
            shelf::Action::Cancel => {}
        }
    }
}
