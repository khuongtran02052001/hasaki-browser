// Native browser controls. Only the UI thread reads or changes update state.
impl App {
    fn check_release(&mut self, manual: bool) {
        if !self.updates.check(manual, Instant::now()) {
            if manual && let update::Badge::Downloading(p) = self.updates.badge() {
                info(self.hwnd(), &format!("Đang tải bản cập nhật Hasaki · {p}%"));
            }
            return;
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = crate::https::check();
            let _ = proxy.send_event(Ev::CheckedRelease(result));
        });
    }

    fn checked_release(&mut self, result: update::Result<Option<update::Release>>) {
        let manual = self.updates.checked(&result, Instant::now());
        self.layout();
        if !manual {
            return;
        }
        let h = self.hwnd();
        match result {
            Ok(None) => info(
                h,
                &format!("Hasaki {} đang là phiên bản mới nhất.", update::VERSION),
            ),
            Err(e) => info(h, e),
            Ok(Some(release)) => {
                if confirm(
                    h,
                    &format!("Có Hasaki {}", release.version),
                    &format!(
                        "Phiên bản hiện tại là {}. Tải {:.1} MiB từ GitHub Releases ({}). Hasaki sẽ hỏi trước khi đóng các tab để cài.",
                        update::VERSION,
                        release.size as f64 / 1048576.,
                        update::REPO
                    ),
                    "Tải bản cập nhật",
                    "Để sau",
                ) {
                    self.download_release();
                }
            }
        }
    }

    fn download_release(&mut self) {
        if self.installing || self.downloads.iter().any(|d| d.running()) {
            info(
                self.hwnd(),
                "Đợi tải tệp hoặc cài tiện ích xong rồi cập nhật Hasaki.",
            );
            return;
        }
        let Some(release) = self.updates.download() else {
            self.check_release(true);
            return;
        };
        self.redraw();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let mut last = 0;
            let bytes = crate::https::asset(&release, |len| {
                let pct = (100 * len / release.size) as u8;
                if pct == 100 || pct >= last + 5 {
                    let _ = proxy.send_event(Ev::ReleaseProgress(pct));
                    last = pct;
                }
            });
            let result = bytes.and_then(|data| update::install::Prepared::stage(release, &data));
            let _ = proxy.send_event(Ev::ReleaseReady(result));
        });
    }

    fn install_release(&mut self, result: update::Result<update::install::Prepared>) -> bool {
        self.updates.finished(Instant::now());
        self.redraw();
        let h = self.hwnd();
        let stage = match result {
            Ok(stage) => stage,
            Err(e) => {
                info(h, e);
                return true;
            }
        };
        let (Some(release), Some(running)) = (&self.updates.available, &self.running) else {
            return true;
        };
        if self.installing || self.downloads.iter().any(|d| d.running()) {
            info(
                h,
                "Hasaki đang tải tệp hoặc cài tiện ích. Đợi hoàn tất rồi bấm Cập nhật lại.",
            );
            return true;
        }
        if confirm(
            h,
            &format!("Cài Hasaki {} và mở lại?", release.version),
            &format!(
                "Đã kiểm tra SHA-256 của gói GitHub Releases.\n\nHasaki sẽ đóng {} tab và mở lại phiên với các địa chỉ đủ điều kiện. Nội dung chưa lưu có thể mất. Hồ sơ và dấu trang vẫn được giữ.\n\nĐóng các cửa sổ Hasaki khác và Urban trước khi cài.",
                self.tabs.len()
            ),
            "Cài đặt và mở lại",
            "Để sau",
        ) {
            match stage.launch(running) {
                Ok(()) => return false, // Same flush and clipboard cleanup as closing the window.
                Err(e) => info(h, e),
            }
        }
        true
    }
}
