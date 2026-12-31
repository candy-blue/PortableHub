use std::collections::HashSet;
use std::path::{Component, Path, PathBuf, Prefix};
use walkdir::WalkDir;
use crate::icon;
use crate::models::DroppedAppProposal;

const MAX_SHORTCUT_DEPTH: usize = 10;

#[derive(Debug, Clone)]
pub struct ResolvedShortcut {
    pub target_path: String,
    pub arguments: Option<String>,
    pub working_directory: Option<String>,
    pub description: Option<String>,
}

/// Checks whether the given path represents a drive root (e.g. `C:\`, `D:`, `\\server\share\`).
pub fn is_drive_root(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }

    // Handle bare drive letter like "C:" or "d:"
    if trimmed.len() == 2 {
        let mut chars = trimmed.chars();
        if let (Some(drive), Some(':')) = (chars.next(), chars.next()) {
            if drive.is_ascii_alphabetic() {
                return true;
            }
        }
    }

    let mut has_prefix = false;
    let mut only_root = true;
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Prefix(p) => {
                has_prefix = matches!(
                    p.kind(),
                    Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _)
                );
            }
            Component::RootDir => {}
            _ => {
                only_root = false;
                break;
            }
        }
    }

    has_prefix && only_root
}

/// Strips trailing architecture/packaging suffixes from an app name.
pub fn clean_app_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let suffixes = [
        "-win64", "_win64", " win64", "win64",
        "-win32", "_win32", " win32", "win32",
        "-64bit", "_64bit", " 64bit", "64bit",
        "-32bit", "_32bit", " 32bit", "32bit",
        "-x64", "_x64", " x64", "x64",
        "-x86", "_x86", " x86", "x86",
        "-portable", "_portable", " portable", "portable",
    ];

    let mut current = trimmed.to_string();
    loop {
        let lower = current.to_lowercase();
        let mut matched = false;
        for suffix in suffixes {
            if lower.ends_with(suffix) {
                let new_len = current.len() - suffix.len();
                let candidate = current[..new_len].trim_end_matches(['-', '_', ' ']).trim();
                if !candidate.is_empty() {
                    current = candidate.to_string();
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            break;
        }
    }

    if current.is_empty() {
        trimmed.to_string()
    } else {
        current
    }
}

#[cfg(windows)]
pub fn resolve_shortcut(lnk_path: &Path) -> Option<ResolvedShortcut> {
    use windows::core::{HSTRING, Interface};
    use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize, IPersistFile, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    if !lnk_path.is_file() {
        return None;
    }

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let should_uninit = hr == S_OK || hr == S_FALSE;
    if !should_uninit && hr != RPC_E_CHANGED_MODE {
        return None;
    }
    let _guard = ComGuard(should_uninit);

    let shell_link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let persist_file: IPersistFile = shell_link.cast().ok()?;

    let hpath = HSTRING::from(lnk_path.as_os_str());
    unsafe { persist_file.Load(&hpath, STGM_READ) }.ok()?;

    let wide_to_opt = |buf: &[u16]| -> Option<String> {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    };

    let mut path_buf = vec![0u16; 1024];
    unsafe { shell_link.GetPath(&mut path_buf, std::ptr::null_mut(), 0) }.ok()?;
    let target_path = wide_to_opt(&path_buf)?;

    let mut args_buf = vec![0u16; 2048];
    let arguments = if unsafe { shell_link.GetArguments(&mut args_buf) }.is_ok() {
        wide_to_opt(&args_buf)
    } else {
        None
    };

    let mut dir_buf = vec![0u16; 1024];
    let working_directory = if unsafe { shell_link.GetWorkingDirectory(&mut dir_buf) }.is_ok() {
        wide_to_opt(&dir_buf)
    } else {
        None
    };

    let mut desc_buf = vec![0u16; 1024];
    let description = if unsafe { shell_link.GetDescription(&mut desc_buf) }.is_ok() {
        wide_to_opt(&desc_buf)
    } else {
        None
    };

    Some(ResolvedShortcut {
        target_path,
        arguments,
        working_directory,
        description,
    })
}

#[cfg(not(windows))]
pub fn resolve_shortcut(_lnk_path: &Path) -> Option<ResolvedShortcut> {
    None
}

fn is_utility_exe_name(stem_lower: &str) -> bool {
    stem_lower.starts_with("unins")
        || stem_lower.starts_with("setup")
        || stem_lower.starts_with("install")
        || stem_lower.starts_with("update")
        || stem_lower.contains("crash")
        || stem_lower.contains("helper")
        || stem_lower.contains("elevate")
        || stem_lower.contains("service")
}

/// Finds the primary executable inside a dropped directory.
pub fn find_primary_exe_in_directory(dir_path: &Path) -> Option<PathBuf> {
    if !dir_path.is_dir() {
        return None;
    }

    let drive_root = is_drive_root(dir_path);
    let dir_name = if drive_root {
        String::new()
    } else {
        dir_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase()
    };

    let collect_exes = |max_depth: usize| -> Vec<PathBuf> {
        WalkDir::new(dir_path)
            .max_depth(max_depth)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .filter(|e| {
                e.path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            })
            .map(|e| e.into_path())
            .collect()
    };

    let mut exes = collect_exes(1);
    if exes.is_empty() && !drive_root {
        exes = collect_exes(3);
    }

    if exes.is_empty() {
        return None;
    }
    if exes.len() == 1 {
        return Some(exes.remove(0));
    }

    let filtered: Vec<PathBuf> = exes
        .iter()
        .filter(|p| {
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            !is_utility_exe_name(&stem)
        })
        .cloned()
        .collect();

    let candidates = if filtered.is_empty() { exes } else { filtered };

    if !dir_name.is_empty() {
        if let Some(matched) = candidates.iter().find(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case(&dir_name))
        }) {
            return Some(matched.clone());
        }
    }

    candidates
        .into_iter()
        .min_by_key(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.len())
                .unwrap_or(usize::MAX)
        })
}

pub fn normalize_dropped_path(
    dropped: &Path,
    default_category_id: i64,
    icons_dir: Option<&Path>,
) -> Option<DroppedAppProposal> {
    let mut visited = HashSet::new();
    normalize_dropped_path_inner(dropped, default_category_id, icons_dir, &mut visited, 0)
}

fn normalize_dropped_path_inner(
    dropped: &Path,
    default_category_id: i64,
    icons_dir: Option<&Path>,
    visited: &mut HashSet<String>,
    depth: usize,
) -> Option<DroppedAppProposal> {
    if depth > MAX_SHORTCUT_DEPTH || !dropped.exists() {
        return None;
    }

    let canonical_key = dropped
        .canonicalize()
        .unwrap_or_else(|_| dropped.to_path_buf())
        .to_string_lossy()
        .to_lowercase();

    if !visited.insert(canonical_key) {
        return None;
    }

    if dropped.is_dir() {
        let primary = find_primary_exe_in_directory(dropped)?;
        let raw_name = primary
            .file_stem()
            .or_else(|| dropped.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown");
        let exe_str = primary.to_string_lossy().to_string();
        let icon_path = icons_dir.and_then(|dir| icon::extract_and_cache_icon(dir, &exe_str));
        let working_directory = primary.parent().map(|p| p.to_string_lossy().to_string());

        return Some(DroppedAppProposal {
            name: clean_app_name(raw_name),
            exe_path: exe_str,
            arguments: None,
            working_directory,
            description: None,
            icon_path,
            suggested_category_id: default_category_id,
        });
    }

    if !dropped.is_file() {
        return None;
    }

    let ext = dropped
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "lnk" {
        let lnk_name = dropped
            .file_stem()
            .and_then(|s| s.to_str())
            .map(clean_app_name);
        let resolved = resolve_shortcut(dropped)?;
        let target = PathBuf::from(&resolved.target_path);
        let mut proposal = normalize_dropped_path_inner(
            &target,
            default_category_id,
            icons_dir,
            visited,
            depth + 1,
        )?;
        if let Some(name) = lnk_name {
            if !name.is_empty() {
                proposal.name = name;
            }
        }
        if resolved.arguments.is_some() {
            proposal.arguments = resolved.arguments;
        }
        if resolved.working_directory.is_some() {
            proposal.working_directory = resolved.working_directory;
        }
        if resolved.description.is_some() {
            proposal.description = resolved.description;
        }
        return Some(proposal);
    }

    if matches!(ext.as_str(), "exe" | "bat" | "cmd") {
        let raw_name = dropped
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown");
        let exe_str = dropped.to_string_lossy().to_string();
        let icon_path = icons_dir.and_then(|dir| icon::extract_and_cache_icon(dir, &exe_str));
        let working_directory = dropped.parent().map(|p| p.to_string_lossy().to_string());

        return Some(DroppedAppProposal {
            name: clean_app_name(raw_name),
            exe_path: exe_str,
            arguments: None,
            working_directory,
            description: None,
            icon_path,
            suggested_category_id: default_category_id,
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("portablehub_shortcut_test_{}_{}", label, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detects_drive_roots() {
        assert!(is_drive_root(Path::new("C:\\")));
        assert!(is_drive_root(Path::new("D:")));
        assert!(is_drive_root(Path::new("\\\\server\\share\\")));
        assert!(!is_drive_root(Path::new("C:\\PortableApps")));
        assert!(!is_drive_root(Path::new("C:\\PortableApps\\App")));
    }

    #[test]
    fn cleans_app_name_suffixes() {
        assert_eq!(clean_app_name("Notepad3-x64"), "Notepad3");
        assert_eq!(clean_app_name("Everything_Portable"), "Everything");
        assert_eq!(clean_app_name("7zFM win64"), "7zFM");
        assert_eq!(clean_app_name("Portable"), "Portable");
    }

    #[test]
    fn finds_primary_exe_in_directory() {
        let dir = temp_dir("primary_exe");
        let app_dir = dir.join("MyTool");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(app_dir.join("uninstall.exe"), b"").unwrap();
        std::fs::write(app_dir.join("MyTool-helper.exe"), b"").unwrap();
        std::fs::write(app_dir.join("MyTool.exe"), b"").unwrap();

        let primary = find_primary_exe_in_directory(&app_dir).unwrap();
        assert_eq!(primary.file_name().unwrap().to_str().unwrap(), "MyTool.exe");

        // Fallback to shortest name when none matches dir name
        let other_dir = dir.join("RandomFolder");
        std::fs::create_dir_all(&other_dir).unwrap();
        std::fs::write(other_dir.join("SuperLongUtility.exe"), b"").unwrap();
        std::fs::write(other_dir.join("App.exe"), b"").unwrap();
        let fallback = find_primary_exe_in_directory(&other_dir).unwrap();
        assert_eq!(fallback.file_name().unwrap().to_str().unwrap(), "App.exe");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalizes_supported_and_rejects_unsupported_dropped_paths() {
        let dir = temp_dir("normalize");
        let exe = dir.join("CoolApp-x64.exe");
        let bat = dir.join("Start.bat");
        let cmd = dir.join("Run.cmd");
        let txt = dir.join("readme.txt");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(&bat, b"").unwrap();
        std::fs::write(&cmd, b"").unwrap();
        std::fs::write(&txt, b"").unwrap();

        let p_exe = normalize_dropped_path(&exe, 2, None).unwrap();
        assert_eq!(p_exe.name, "CoolApp");
        assert_eq!(p_exe.suggested_category_id, 2);

        assert!(normalize_dropped_path(&bat, 2, None).is_some());
        assert!(normalize_dropped_path(&cmd, 2, None).is_some());
        assert!(normalize_dropped_path(&dir, 3, None).is_some());
        assert!(normalize_dropped_path(&txt, 2, None).is_none());
        assert!(normalize_dropped_path(&dir.join("missing.exe"), 2, None).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
