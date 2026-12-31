#[cfg(windows)]
const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "PortableHub";

#[cfg(windows)]
pub fn is_auto_start_enabled() -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_READ) else {
        return false;
    };
    key.get_value::<String, _>(VALUE_NAME)
        .map(|val| !val.trim().is_empty())
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn set_auto_start(enabled: bool, minimized: bool) -> Result<(), String> {
    use std::io::ErrorKind;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("无法获取程序路径: {}", e))?;
        let command = if minimized {
            format!("\"{}\" --minimized", exe.to_string_lossy())
        } else {
            format!("\"{}\"", exe.to_string_lossy())
        };
        let (key, _) = hkcu
            .create_subkey(RUN_SUBKEY)
            .map_err(|e| format!("打开注册表启动项失败: {}", e))?;
        key.set_value(VALUE_NAME, &command)
            .map_err(|e| format!("写入开机自启注册表失败: {}", e))?;
    } else {
        match hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_SET_VALUE) {
            Ok(key) => {
                if let Err(err) = key.delete_value(VALUE_NAME) {
                    if err.kind() != ErrorKind::NotFound {
                        return Err(format!("删除开机自启注册表项失败: {}", err));
                    }
                }
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => return Err(format!("打开注册表启动项失败: {}", err)),
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn is_auto_start_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_auto_start(_enabled: bool, _minimized: bool) -> Result<(), String> {
    Ok(())
}
