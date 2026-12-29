//! Runs in a separate console so its memory does not count towards either browser.
#[cfg(windows)]
#[path = "../windows_bench.rs"]
mod bench;
#[cfg(windows)]
#[path = "../usage.rs"]
pub mod usage;
#[cfg(windows)]
fn main() {
    println!(
        "Hasaki {}   /   Đo RAM 20 tab\n\nChương trình mở Chrome và Hasaki trong hai hồ sơ tạm, cùng tải một trang cục bộ 20 lần. Hai cửa sổ thử sẽ tự đóng. Giữ nguyên các cửa sổ trong lúc đo.\n",
        env!("CARGO_PKG_VERSION")
    );
    if let Err(e) = bench::run() {
        eprintln!("Không có kết luận. {e}");
    }
    println!("\nNhấn Enter để thoát.");
    let _ = std::io::stdin().read_line(&mut String::new());
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Requires Windows x64 and desktop Chrome.")
}
