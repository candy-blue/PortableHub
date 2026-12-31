use std::collections::HashSet;

#[cfg(windows)]
fn collect_running_executable_paths() -> HashSet<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::K32EnumProcesses;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    let mut pids = vec![0u32; 2048];
    let mut bytes_returned: u32 = 0;
    let ok = unsafe {
        K32EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * std::mem::size_of::<u32>()) as u32,
            &mut bytes_returned,
        )
    };
    if ok == 0 || bytes_returned == 0 {
        return HashSet::new();
    }

    let count = (bytes_returned as usize) / std::mem::size_of::<u32>();
    let mut paths = HashSet::with_capacity(count);
    let mut buf = [0u16; 1024];

    for &pid in &pids[..count] {
        if pid <= 4 {
            continue;
        }
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            continue;
        }
        let mut len = buf.len() as u32;
        let queried = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
        unsafe {
            CloseHandle(handle);
        }
        if queried != 0 && len > 0 {
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            paths.insert(normalize_win_path(&path));
        }
    }

    paths
}

#[cfg(not(windows))]
fn collect_running_executable_paths() -> HashSet<String> {
    HashSet::new()
}

fn normalize_win_path(raw: &str) -> String {
    raw.trim()
        .trim_start_matches(r"\\?\")
        .replace('/', "\\")
        .to_lowercase()
}

/// Given `(software_id, exe_path)` pairs, returns the IDs whose executable is currently running.
pub fn find_running_software_ids(entries: &[(i64, String)]) -> Vec<i64> {
    if entries.is_empty() {
        return Vec::new();
    }

    let active_paths = collect_running_executable_paths();
    if active_paths.is_empty() {
        return Vec::new();
    }

    let mut running_ids = Vec::new();
    for (id, exe_path) in entries {
        let norm = normalize_win_path(exe_path);
        if !norm.is_empty() && active_paths.contains(&norm) {
            running_ids.push(*id);
        }
    }
    running_ids
}
