//! Read process-level counters only, never process contents.
use std::mem::size_of;
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::{ProcessStatus::*, Threading::*},
};
pub fn usage(pid: u32) -> Option<(usize, Option<usize>)> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let len = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let mut data = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: len,
            PrivateWorkingSetSize: usize::MAX,
            ..Default::default()
        };
        let precise = K32GetProcessMemoryInfo(
            p,
            (&mut data as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
            len,
        ) != 0;
        let result = if precise {
            let private = (data.PrivateWorkingSetSize <= data.WorkingSetSize
                && (data.WorkingSetSize == 0 || data.PrivateWorkingSetSize != 0))
                .then_some(data.PrivateWorkingSetSize);
            Some((data.WorkingSetSize, private))
        } else {
            let len = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let mut m = PROCESS_MEMORY_COUNTERS {
                cb: len,
                ..Default::default()
            };
            (K32GetProcessMemoryInfo(p, &mut m, len) != 0).then_some((m.WorkingSetSize, None))
        };
        CloseHandle(p);
        result
    }
}

/// Only count the shell and processes reported by its WebView2 environment.
/// Prefer the private working set. Fall back to the resident set on older Windows.
pub fn resident_mb(view: Option<&wry::WebView>) -> Option<usize> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment8;
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    let mut pids = vec![std::process::id()];
    if let Some(v) = view {
        let env = v.environment().cast::<ICoreWebView2Environment8>().ok()?;
        unsafe {
            let processes = env.GetProcessInfos().ok()?;
            let mut count = 0;
            processes.Count(&mut count).ok()?;
            for index in 0..count {
                let mut pid = 0;
                if let Ok(process) = processes.GetValueAtIndex(index)
                    && process.ProcessId(&mut pid).is_ok()
                    && pid > 0
                {
                    pids.push(pid as u32);
                }
            }
        }
    }
    pids.sort_unstable();
    pids.dedup();
    let mut bytes = 0usize;
    for pid in pids {
        if let Some((ws, private)) = usage(pid) {
            bytes = bytes.saturating_add(private.unwrap_or(ws));
        }
    }
    (bytes > 0).then(|| bytes.div_ceil(1_000_000))
}
