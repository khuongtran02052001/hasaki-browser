use crate::usage::usage;
use gio::measure::{self, SAMPLES, Session, TABS, TARGET, server};
use std::{
    env,
    fmt::Write,
    fs, io,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command},
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::*,
    UI::WindowsAndMessaging::*,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn chrome() -> Result<PathBuf> {
    [
        "ProgramW6432",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "LOCALAPPDATA",
    ]
    .iter()
    .filter_map(env::var_os)
    .map(|p| PathBuf::from(p).join(r"Google\Chrome\Application\chrome.exe"))
    .find(|p| p.is_file())
    .ok_or_else(|| "Không tìm thấy Google Chrome ở các thư mục cài đặt chuẩn.".into())
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms))
}
fn processes() -> Result<Vec<(u32, u32)>> {
    let mut rows = vec![];
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error().into());
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut entry);
        while ok != 0 {
            rows.push((entry.th32ProcessID, entry.th32ParentProcessID));
            ok = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
    }
    Ok(rows)
}
#[derive(Clone, Copy, Debug)]
struct Ram {
    count: usize,
    working: usize,
    private: Option<usize>,
}
fn memory(pid: u32, rows: &[(u32, u32)]) -> Option<Ram> {
    let pids = measure::descendants(pid, rows);
    if pids.len() < 2 || !rows.iter().any(|&(id, _)| id == pid) {
        return None;
    }
    let mut r = Ram {
        count: pids.len(),
        working: 0,
        private: Some(0),
    };
    for child in pids {
        let (total, private) = usage(child)?;
        r.working += total;
        r.private = r.private.zip(private).map(|(a, b)| a + b);
    }
    Some(r)
}
fn expect(child: &mut Child) -> Result<()> {
    if let Some(status) = child.try_wait()? {
        return Err(format!("Phiên đo đã đóng sớm ({status}).").into());
    }
    Ok(())
}
fn wait_loaded(child: &mut Child, server: &server::Counters, n: usize) -> Result<()> {
    let start = Instant::now();
    loop {
        expect(child)?;
        let (loads, ready) = server.count();
        if ready == n && loads == n {
            return Ok(());
        }
        if loads > n || ready > n || start.elapsed().as_secs() > 100 {
            return Err(format!(
                "Đã nhận {loads} lần tải, {ready}/{n} xác nhận. Số trang khác dự kiến."
            )
            .into());
        }
        pause(250)
    }
}
fn status(s: &Session, limit: usize) -> bool {
    let live = if limit == 0 { TABS } else { limit };
    fs::read_to_string(s.signal("counts")).is_ok_and(|t| t == format!("{TABS} {live} {limit} 1"))
}
fn sample(
    s: &Session,
    server: &server::Counters,
    c: &mut Child,
    g: &mut Child,
    limit: usize,
) -> Result<Vec<[Ram; 2]>> {
    let start = Instant::now();
    while !status(s, limit) {
        expect(c)?;
        expect(g)?;
        if start.elapsed().as_secs() > 60 {
            let state = fs::read_to_string(s.signal("counts")).unwrap_or_default();
            return Err(format!("Hasaki chưa ổn định. Trạng thái tab {state}.").into());
        }
        pause(300);
    }
    pause(5500);
    let mut pairs = Vec::new();
    for _ in 0..28 {
        expect(c)?;
        expect(g)?;
        if server.count() != (2 * TABS, 2 * TABS) || !status(s, limit) {
            return Err("Trạng thái trang đã thay đổi trong lúc đo.".into());
        }
        let rows = processes()?;
        if let (Some(chrome), Some(gio)) = (memory(c.id(), &rows), memory(g.id(), &rows)) {
            pairs.push([chrome, gio]);
            if pairs.len() == SAMPLES {
                return Ok(pairs);
            }
        }
        pause(1000)
    }
    Err("Thiếu quyền đọc hoặc tiến trình thay đổi quá nhanh. Không đủ 7 cặp mẫu hợp lệ.".into())
}
fn mib(n: usize) -> f64 {
    n as f64 / 1048576.
}
fn describe(label: &str, pairs: &[[Ram; 2]], private: bool, text: &mut String) -> Result<()> {
    let value = |r: Ram| {
        if private {
            r.private.unwrap_or_default()
        } else {
            r.working
        }
    };
    let median = |idx: usize| {
        measure::median(pairs.iter().map(|p| value(p[idx])).collect()).unwrap_or_default()
    };
    let (c, g) = (median(0), median(1));
    if c == 0 || g == 0 {
        return Err("Mẫu trống.".into());
    }
    writeln!(
        text,
        "\n{label}\nChrome {:.1} MiB    |    Hasaki + WebView2 {:.1} MiB",
        mib(c),
        mib(g)
    )?;
    if private {
        let change = (g as f64 / c as f64 - 1.) * 100.;
        writeln!(
            text,
            "Chênh lệch Hasaki so với Chrome {change:+.1}% ({:+.1} MiB)",
            mib(g) - mib(c)
        )?;
    }
    writeln!(
        text,
        "Mẫu   Chrome MiB (tiến trình)   Hasaki MiB (tiến trình)"
    )?;
    for (i, [a, b]) in pairs.iter().enumerate() {
        writeln!(
            text,
            "{:>2}       {:>7.1} ({:>2})               {:>7.1} ({:>2})",
            i + 1,
            mib(value(*a)),
            a.count,
            mib(value(*b)),
            b.count
        )?;
    }
    Ok(())
}
fn close_window(child: &mut Child) {
    if !matches!(child.try_wait(), Ok(None)) {
        return;
    }
    unsafe extern "system" fn visit(hwnd: HWND, pid: isize) -> i32 {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner == pid as u32
                && IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER).is_null()
            {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            1
        }
    }
    unsafe {
        EnumWindows(Some(visit), child.id() as isize);
    }
}
struct Trial {
    s: Session,
    children: Vec<Child>,
}
impl Drop for Trial {
    fn drop(&mut self) {
        if !self.s.valid() {
            return;
        }
        let _ = fs::write(self.s.signal("finish"), "1");
        for app in &mut self.children {
            close_window(app);
        }
        for _ in 0..40 {
            if self
                .children
                .iter_mut()
                .all(|c| matches!(c.try_wait(), Ok(Some(_))))
            {
                pause(1200);
                for _ in 0..4 {
                    if fs::remove_dir_all(&self.s.dir).is_ok() {
                        return;
                    }
                    pause(500);
                }
                break;
            }
            pause(250);
        }
        eprintln!("Hồ sơ tạm chưa được dọn tại {}", self.s.dir.display());
    }
}
pub fn run() -> Result<()> {
    let chrome = chrome()?;
    let dir = env::current_exe()?
        .parent()
        .ok_or("Không có thư mục chương trình.")?
        .to_owned();
    let gio = dir.join("gio.exe");
    if !gio.is_file() {
        return Err("Cần giải nén cùng thư mục với gio.exe.".into());
    }
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port().to_string();
    let mut bytes = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes)
        .map_err(|_| "Không thiết lập được phiên đo.")?;
    let token = format!("{:032x}", u128::from_le_bytes(bytes));
    let session = Session::parse(&port, &token).ok_or("Cổng không hợp lệ.")?;
    fs::create_dir(&session.dir)?;
    fs::write(session.signal("session"), &session.url)?;
    let mut trial = Trial {
        s: session,
        children: Vec::new(),
    };
    let s = &trial.s;
    let server = server::start(listener, s.path.clone())?;
    println!("1/4    Tải 20 tab trên Chrome…");
    let mut cmd = Command::new(chrome);
    cmd.arg(format!("--user-data-dir={}", s.signal("chrome").display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--window-size=1200,800",
            "--new-window",
        ]);
    for _ in 0..TABS {
        cmd.arg(&s.url);
    }
    trial.children.push(cmd.spawn()?);
    wait_loaded(&mut trial.children[0], &server, TABS)?;
    println!("2/4    Tải 20 tab trên Hasaki…");
    trial.children.push(
        Command::new(gio)
            .args(["--gio-measure", &port, &token])
            .spawn()?,
    );
    let [c, g] = trial.children.as_mut_slice() else {
        return Err("Thiếu cửa sổ đo.".into());
    };
    wait_loaded(g, &server, 2 * TABS)?;
    println!("3/4    Đo khi cả hai vừa tải đủ 20 trang…");
    let fresh = sample(s, &server, c, g, 0)?;
    println!("4/4    Bật Cân bằng trên Hasaki. Chờ 17 tab nghỉ và đo lại…");
    fs::write(s.signal("balance"), "1")?;
    let balanced = sample(s, &server, c, g, TARGET)?;
    server.stopped.store(true, Ordering::SeqCst);
    let precise = fresh
        .iter()
        .chain(&balanced)
        .flatten()
        .all(|p| p.private.is_some());
    let mut report = format!(
        "Hasaki {}   /   Windows x64   /   20 tab cùng URL cục bộ\nHồ sơ mới, 600 đoạn văn và 6 MiB dữ liệu JS mỗi trang, 40/40 xác nhận tải.\nTrung vị 7 mẫu mỗi giai đoạn. Chỉ cây tiến trình hai cửa sổ thử, kể cả WebView2.\nChrome khởi động trước, Hasaki ở phía trước. Chrome dùng chế độ quản lý tab mặc định.\nSố lần tải không đảm bảo Chrome giữ đủ 20 bộ dựng trang trong RAM.\n",
        env!("CARGO_PKG_VERSION")
    );
    report.push_str(if precise{"Đơn vị MiB RAM riêng đang dùng (Private Working Set).\n"}else{"Chỉ có tổng Working Set, có thể đếm trùng vùng dùng chung. Không kết luận bên nào nhẹ hơn.\n"});
    describe(
        "A   •   Đã tải 20 tab mỗi bên, Hasaki chưa cho tab nghỉ",
        &fresh,
        precise,
        &mut report,
    )?;
    describe(
        "B   •   20 tab mỗi bên, Hasaki còn 3 trang chạy và 17 tab nghỉ",
        &balanced,
        precise,
        &mut report,
    )?;
    report.push_str(
        "\nKhi mở lại tab nghỉ, Hasaki tải lại trang. Kết quả chỉ áp dụng cho bài thử này.",
    );
    drop(trial);
    println!("\n{report}");
    let name = format!("Ket-qua-RAM-20-tab-{}-{}.txt", gio::now(), &token[..6]);
    let mut path = dir.join(&name);
    if fs::write(&path, &report).is_err() {
        path = env::temp_dir().join(name);
        fs::write(&path, &report)?;
    }
    println!("\nĐã lưu {}", path.display());
    Ok(())
}
