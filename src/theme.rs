//! Store the preference, never the resolved Windows color, in the profile.
use std::{fs, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub const OPTIONS: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Theo hệ thống",
            Self::Light => "Sáng",
            Self::Dark => "Tối",
        }
    }

    pub fn load(dir: &Path) -> Self {
        // Releases before the three-way picker only wrote 0 or 1 on user action.
        match fs::read_to_string(dir.join("dark"))
            .as_deref()
            .map(str::trim)
        {
            Ok("0") => Self::Light,
            Ok("1") => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn save(self, dir: &Path) -> std::io::Result<()> {
        let value = match self {
            Self::System => "system",
            Self::Light => "0",
            Self::Dark => "1",
        };
        crate::replace(&dir.join("dark"), value.as_bytes())
    }

    pub fn resolve(self, apps_use_light_theme: impl FnOnce() -> Option<u32>) -> bool {
        match self {
            Self::System => apps_use_light_theme() == Some(0),
            Self::Light => false,
            Self::Dark => true,
        }
    }

    #[cfg(windows)]
    pub fn dark(self) -> bool {
        use windows_sys::{Win32::System::Registry::*, core::w};
        self.resolve(|| {
            let mut value = 0u32;
            let mut size = size_of::<u32>() as u32;
            let status = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                    w!("AppsUseLightTheme"),
                    RRF_RT_REG_DWORD,
                    std::ptr::null_mut(),
                    (&mut value as *mut u32).cast(),
                    &mut size,
                )
            };
            (status == 0 && size == 4).then_some(value)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_follows_windows_and_manual_modes_override_it_until_reset() {
        let dir = std::env::temp_dir().join(format!("hasaki-theme-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mode = Theme::load(&dir);
        assert_eq!(mode, Theme::System);
        assert!(mode.resolve(|| Some(0)));
        assert!(!mode.resolve(|| Some(1)));
        assert!(!mode.resolve(|| None));
        for (stored, expected) in [
            ("1", Theme::Dark),
            ("0", Theme::Light),
            ("?", Theme::System),
        ] {
            fs::write(dir.join("dark"), stored).unwrap();
            assert_eq!(Theme::load(&dir), expected);
        }
        for mode in [Theme::Light, Theme::Dark, Theme::System] {
            mode.save(&dir).unwrap();
            let reloaded = Theme::load(&dir);
            assert_eq!(reloaded, mode);
            for value in [0, 1] {
                assert_eq!(
                    reloaded.resolve(|| {
                        assert_eq!(mode, Theme::System);
                        Some(value)
                    }),
                    mode == Theme::Dark || (mode == Theme::System && value == 0)
                );
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
