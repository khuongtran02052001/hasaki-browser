#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod dock;
#[cfg(windows)]
mod https;
#[cfg(windows)]
mod intercept;
#[cfg(windows)]
mod meter;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod vault;
#[cfg(windows)]
fn main() {
    use gio::update::install;
    if std::env::args().nth(1).as_deref() == Some(install::APPLY) {
        if let Err(message) = install::apply() {
            ui::info(std::ptr::null_mut(), message);
        }
        return;
    }
    if !shell::forward() {
        desktop::run()
    }
}
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
fn main() {
    macos::run()
}
#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("Hasaki desktop requires Windows x64 and WebView2.")
}
#[cfg(windows)]
mod extension;
#[cfg(windows)]
mod privacy;
#[cfg(windows)]
mod provider;

#[cfg(windows)]
mod usage;
