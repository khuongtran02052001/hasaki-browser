// One-shot aggregate counters in the user's Windows session, only on demand.
// Only PROCESS_QUERY_LIMITED_INFORMATION is requested. No process contents.
use std::{collections::HashSet, mem::size_of};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::{Diagnostics::ToolHelp::*, RemoteDesktop::ProcessIdToSessionId},
};
fn session(pid: u32) -> Option<u32> {
    let mut n = 0;
    (unsafe { ProcessIdToSessionId(pid, &mut n) } != 0).then_some(n)
}
use crate::usage::usage;
fn groups() -> Option<[HashSet<u32>; 2]> {
    let root = std::process::id();
    let mine = session(root)?;
    let mut gio = HashSet::from([root]);
    let mut chrome = HashSet::new();
    let mut children = vec![];
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut ent = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snapshot, &mut ent);
        while ok != 0 {
            let n = ent
                .szExeFile
                .iter()
                .position(|&x| x == 0)
                .unwrap_or(ent.szExeFile.len());
            let name = String::from_utf16_lossy(&ent.szExeFile[..n]);
            let pid = ent.th32ProcessID;
            if name.eq_ignore_ascii_case("chrome.exe") && session(pid) == Some(mine) {
                chrome.insert(pid);
            }
            if name.eq_ignore_ascii_case("msedgewebview2.exe") && session(pid) == Some(mine) {
                children.push((pid, ent.th32ParentProcessID));
            }
            ok = Process32NextW(snapshot, &mut ent);
        }
        CloseHandle(snapshot);
    }
    loop {
        let old = gio.len();
        for &(pid, ppid) in &children {
            if gio.contains(&ppid) {
                gio.insert(pid);
            }
        }
        if gio.len() == old {
            break;
        }
    }
    Some([gio, chrome])
}
pub fn report(live: usize) -> String {
    let Some(groups) = groups() else {
        return "Windows không cung cấp được số liệu.".into();
    };
    let results = groups.map(|g| g.into_iter().map(usage).collect::<Vec<_>>());
    let precise = results.iter().flatten().flatten().all(|(_, p)| p.is_some());
    let label = if precise {
        "RAM riêng đang dùng (Private Working Set)"
    } else {
        "Tổng Working Set, có thể tính trùng vùng nhớ dùng chung"
    };
    let mut report = format!("{label}\n\n");
    for (i, rows) in results.iter().enumerate() {
        let name = if i == 0 {
            "Hasaki + WebView2"
        } else {
            "Chrome"
        };
        if rows.is_empty() {
            report.push_str(&format!("{name} chưa chạy\n"));
            continue;
        }
        let n = rows.iter().flatten().count();
        if n == 0 {
            report.push_str(&format!("{name} không đọc được số liệu\n"));
            continue;
        }
        let total: usize = rows
            .iter()
            .flatten()
            .map(|(w, p)| if precise { p.unwrap_or_default() } else { *w })
            .sum();
        report.push_str(&format!(
            "{name}    {:.1} MiB   ({n}/{} tiến trình)\n",
            total as f64 / 1048576.,
            rows.len()
        ));
    }
    if live > 0 && results[0].len() == 1 || results.iter().any(|g| g.iter().any(Option::is_none)) {
        report.push_str("\nThiếu tiến trình hoặc quyền đọc. Không dùng lần đo này để so sánh.\n");
    }
    report.push_str("\nĐo cửa sổ Hasaki này và các tiến trình WebView2 con, cùng mọi chrome.exe trong phiên Windows. Để so sánh, chỉ mở một cửa sổ mỗi bên, truy cập cùng các trang và chờ ổn định. Đây là số đo tại thời điểm bấm.");
    report
}
