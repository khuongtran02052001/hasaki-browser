impl App {
    fn reload_profile_label(&mut self) {
        if let Ok(profile) = profile::Profile::open(&self.root, &self.profile.name)
            && profile.label() != self.profile.label()
        {
            self.profile = profile;
            self.update();
        }
    }
    fn profiles(&mut self) {
        use profile::Profile;
        let hwnd = self.hwnd();
        let mut profiles = Profile::list(&self.root);
        let choices = profiles
            .iter()
            .map(|p| (p.name.as_str(), p.label(), p.color))
            .collect::<Vec<_>>();
        let network = (!self.urban_enabled() && self.measurement.is_none()).then_some(
            if self.network.proxy().is_empty() {
                "Trực tiếp"
            } else {
                "Proxy"
            },
        );
        let menu = Menu::profiles(&choices, &self.profile.name, network);
        let Some(i) = flyout::show(hwnd, self.dark, Anchor::Right, &menu) else {
            return;
        };
        let action = menu.items[i].command;
        if action == "proxy" {
            let _ = self.proxy.send_event(Ev::Cmd("proxy".into()));
            return;
        }
        let labels = profiles
            .iter()
            .map(|p| p.label().to_owned())
            .collect::<Vec<_>>();
        if action == "rename" {
            let target = if profiles.len() == 1 {
                0
            } else if let Some(j) =
                choose(hwnd, self.dark, "Chọn hồ sơ cần đổi tên", "person", &labels)
            {
                j
            } else {
                return;
            };
            let profile = &mut profiles[target];
            if let Some(label) = prompt(
                hwnd,
                "Đổi tên hồ sơ",
                "Tên hiển thị · 1–32 ký tự",
                profile.label(),
            ) {
                match profile.rename(&self.root, &label) {
                    Ok(()) => {
                        self.reload_profile_label();
                        notify_profile_windows(hwnd);
                    }
                    Err(msg) => info(hwnd, msg),
                }
            }
            return;
        }
        if action == "remove" {
            if let Some(j) = choose(hwnd, self.dark, "Chọn hồ sơ cần xóa", "trash", &labels[1..])
            {
                let target = &profiles[j + 1];
                if target.name.eq_ignore_ascii_case(&self.profile.name) {
                    info(hwnd, "Hãy đóng hồ sơ này rồi xóa từ cửa sổ khác.");
                } else if ask(
                    hwnd,
                    &format!(
                        "Xóa vĩnh viễn hồ sơ {} cùng tiện ích, mật khẩu, lịch sử, dấu trang và dữ liệu web của hồ sơ này?",
                        target.label()
                    ),
                ) && let Err(msg) = Profile::remove(&self.root, &target.name)
                {
                    info(hwnd, msg);
                }
            }
            return;
        }
        let name = if let Some(profile) = profiles.get(i) {
            profile.name.clone()
        } else {
            let Some(name) = prompt(
                hwnd,
                "Tạo hồ sơ Hasaki",
                "Tên hồ sơ · 1–32 ký tự, ví dụ Cong-viec",
                "",
            ) else {
                return;
            };
            if let Err(msg) = Profile::create(&self.root, &name) {
                info(hwnd, msg);
                return;
            }
            name
        };
        if std::env::current_exe()
            .and_then(|exe| {
                std::process::Command::new(exe)
                    .args(["--profile", &name])
                    .spawn()
            })
            .is_err()
        {
            info(hwnd, "Không mở được hồ sơ.");
        }
    }
}
