use std::path::Path;
use std::process::Command;
use crate::models::{LaunchResult, Software};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows_sys::Win32::UI::Shell::ShellExecuteW;
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn launch_software(software: &Software, force_admin: bool) -> LaunchResult {
    let exe_path = Path::new(&software.exe_path);
    if !exe_path.exists() {
        return LaunchResult {
            success: false,
            message: Some(format!("文件不存在: {}", software.exe_path)),
            process_id: None,
        };
    }

    let working_dir = if let Some(ref dir) = software.working_directory {
        if !dir.is_empty() && Path::new(dir).exists() {
            Path::new(dir).to_path_buf()
        } else {
            exe_path.parent().unwrap_or(Path::new(".")).to_path_buf()
        }
    } else {
        exe_path.parent().unwrap_or(Path::new(".")).to_path_buf()
    };

    let run_as_admin = force_admin || software.run_as_admin;
    let ext = exe_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let requires_shell = matches!(ext.as_str(), "bat" | "cmd" | "lnk");

    #[cfg(windows)]
    if run_as_admin || requires_shell {
        return launch_with_shell_execute(
            &software.exe_path,
            software.arguments.as_deref(),
            &working_dir,
            run_as_admin,
        );
    }

    // Normal launch
    let mut cmd = Command::new(&software.exe_path);
    cmd.current_dir(&working_dir);

    if let Some(ref args) = software.arguments {
        let trimmed = args.trim();
        if !trimmed.is_empty() {
            #[cfg(windows)]
            cmd.raw_arg(trimmed);
            #[cfg(not(windows))]
            for arg in trimmed.split_whitespace() {
                cmd.arg(arg);
            }
        }
    }

    match cmd.spawn() {
        Ok(child) => LaunchResult {
            success: true,
            message: None,
            process_id: Some(child.id()),
        },
        Err(e) => {
            #[cfg(windows)]
            {
                let _ = e;
                launch_with_shell_execute(
                    &software.exe_path,
                    software.arguments.as_deref(),
                    &working_dir,
                    false,
                )
            }
            #[cfg(not(windows))]
            {
                LaunchResult {
                    success: false,
                    message: Some(format!("启动失败: {}", e)),
                    process_id: None,
                }
            }
        }
    }
}

#[cfg(windows)]
fn launch_with_shell_execute(
    file_path: &str,
    args: Option<&str>,
    working_dir: &Path,
    as_admin: bool,
) -> LaunchResult {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let verb = if as_admin { "runas" } else { "open" };
    let wide_verb = to_wide(verb);
    let wide_file = to_wide(file_path);
    let wide_args = args
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(to_wide);
    let wide_dir = to_wide(working_dir.to_str().unwrap_or(""));

    let args_ptr = wide_args
        .as_ref()
        .map(|v| v.as_ptr())
        .unwrap_or(std::ptr::null());

    unsafe {
        let instance = ShellExecuteW(
            std::ptr::null_mut(),
            wide_verb.as_ptr(),
            wide_file.as_ptr(),
            args_ptr,
            wide_dir.as_ptr(),
            SW_SHOWNORMAL,
        );

        // Values <= 32 indicate error in ShellExecute
        let code = instance as usize;
        if code > 32 {
            LaunchResult {
                success: true,
                message: None,
                process_id: None,
            }
        } else {
            LaunchResult {
                success: false,
                message: Some(format!("ShellExecuteW 启动返回错误码: {}", code)),
                process_id: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_executable_returns_failure() {
        let sw = Software {
            id: 1,
            root_id: None,
            name: "Ghost".into(),
            exe_path: "Z:\\DefinitelyMissing\\no_such_app.exe".into(),
            relative_path: None,
            description: None,
            arguments: None,
            working_directory: None,
            icon_path: None,
            category_id: 1,
            is_favorite: false,
            launch_count: 0,
            last_launched_at: None,
            sort_order: 1,
            run_as_admin: false,
            single_instance: true,
            tags: None,
            linked_software_ids: None,
            created_at: String::new(),
            updated_at: String::new(),
            is_missing: true,
            is_running: false,
            category_name: String::new(),
        };

        let res = launch_software(&sw, false);
        assert!(!res.success);
        assert!(res.message.is_some());
        assert!(res.process_id.is_none());
    }
}
