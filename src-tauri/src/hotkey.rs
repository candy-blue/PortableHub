use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, mpsc};

#[cfg(windows)]
use std::thread::{self, JoinHandle};

pub const MOD_ALT_FLAG: u32 = 0x0001;
pub const MOD_CONTROL_FLAG: u32 = 0x0002;
pub const MOD_SHIFT_FLAG: u32 = 0x0004;
pub const MOD_WIN_FLAG: u32 = 0x0008;
pub const MOD_NOREPEAT_FLAG: u32 = 0x4000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyStatus {
    pub registered: bool,
    pub active_hotkey: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum CaptureEvent {
    Preview(String),
    Complete(String),
    Cancelled,
    Error(String),
}

/// Maps a Win32 Virtual-Key code to the canonical key name accepted by `parse_hotkey`.
pub fn vk_to_key_name(vk: u32) -> Option<String> {
    let name = match vk {
        0x20 => "Space",
        0x09 => "Tab",
        0x0D => "Enter",
        0x08 => "Backspace",
        0x2D => "Insert",
        0x2E => "Delete",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x26 => "Up",
        0x28 => "Down",
        0x25 => "Left",
        0x27 => "Right",
        0xC0 => "`",
        0xBD => "-",
        0xBB => "=",
        0xDB => "[",
        0xDD => "]",
        0xDC => "\\",
        0xBA => ";",
        0xDE => "'",
        0xBC => ",",
        0xBE => ".",
        0xBF => "/",
        k if (b'A' as u32..=b'Z' as u32).contains(&k) => {
            return Some((k as u8 as char).to_string());
        }
        k if (b'0' as u32..=b'9' as u32).contains(&k) => {
            return Some((k as u8 as char).to_string());
        }
        k if (0x60..=0x69).contains(&k) => {
            return Some(format!("Numpad{}", k - 0x60));
        }
        k if (0x70..=0x7B).contains(&k) => {
            return Some(format!("F{}", k - 0x70 + 1));
        }
        _ => return None,
    };
    Some(name.to_string())
}

/// Parses a human-readable hotkey specification (e.g. `"Ctrl+Alt+Space"`) into `(modifiers, vk)`.
pub fn parse_hotkey(spec: &str) -> Result<(u32, u32), String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("快捷键不能为空".to_string());
    }

    let mut mods: u32 = 0;
    let mut vk: Option<u32> = None;

    for raw_part in trimmed.split('+') {
        let token = raw_part.trim().to_ascii_lowercase();
        if token.is_empty() {
            continue;
        }
        match token.as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL_FLAG,
            "alt" => mods |= MOD_ALT_FLAG,
            "shift" => mods |= MOD_SHIFT_FLAG,
            "win" | "meta" | "super" | "windows" => mods |= MOD_WIN_FLAG,
            other => {
                if vk.is_some() {
                    return Err(format!("快捷键包含多个主键: {}", spec));
                }
                vk = Some(parse_vk(other)?);
            }
        }
    }

    if mods == 0 {
        return Err("全局快捷键至少需要包含一个修饰键 (Ctrl / Alt / Shift / Win)".to_string());
    }
    let key = vk.ok_or_else(|| "全局快捷键缺少主键".to_string())?;

    // Disallow single Ctrl + letter A-Z to avoid hijacking system copy/paste/select-all shortcuts
    if mods == MOD_CONTROL_FLAG && (b'A' as u32..=b'Z' as u32).contains(&key) {
        return Err(
            "为避免覆盖系统复制/粘贴等常用快捷键，请搭配 Alt、Shift 或 Win 组合使用".to_string(),
        );
    }

    Ok((mods | MOD_NOREPEAT_FLAG, key))
}

fn parse_vk(token: &str) -> Result<u32, String> {
    match token {
        "space" => Ok(0x20),
        "tab" => Ok(0x09),
        "enter" | "return" => Ok(0x0D),
        "backspace" | "back" => Ok(0x08),
        "insert" | "ins" => Ok(0x2D),
        "delete" | "del" => Ok(0x2E),
        "home" => Ok(0x24),
        "end" => Ok(0x23),
        "pageup" | "pgup" => Ok(0x21),
        "pagedown" | "pgdn" => Ok(0x22),
        "up" | "arrowup" => Ok(0x26),
        "down" | "arrowdown" => Ok(0x28),
        "left" | "arrowleft" => Ok(0x25),
        "right" | "arrowright" => Ok(0x27),
        "`" | "backquote" | "grave" | "tilde" => Ok(0xC0),
        "-" | "minus" => Ok(0xBD),
        "=" | "equal" => Ok(0xBB),
        "[" | "bracketleft" => Ok(0xDB),
        "]" | "bracketright" => Ok(0xDD),
        "\\" | "backslash" => Ok(0xDC),
        ";" | "semicolon" => Ok(0xBA),
        "'" | "quote" => Ok(0xDE),
        "," | "comma" => Ok(0xBC),
        "." | "period" => Ok(0xBE),
        "/" | "slash" => Ok(0xBF),
        t if t.len() == 1 => {
            let ch = t.as_bytes()[0];
            if ch.is_ascii_lowercase() {
                Ok((ch - b'a' + b'A') as u32)
            } else if ch.is_ascii_digit() {
                Ok(ch as u32)
            } else {
                Err(format!("不支持的按键: {}", token))
            }
        }
        t if t.starts_with("numpad") && t.len() == 7 => {
            let ch = t.as_bytes()[6];
            if ch.is_ascii_digit() {
                Ok(0x60 + (ch - b'0') as u32)
            } else {
                Err(format!("不支持的小键盘按键: {}", token))
            }
        }
        t if t.starts_with('f') && t.len() <= 3 => {
            let num: u32 = t[1..]
                .parse()
                .map_err(|_| format!("不支持的按键: {}", token))?;
            if (1..=12).contains(&num) {
                Ok(0x70 + num - 1)
            } else {
                Err(format!("不支持的功能键: {}", token))
            }
        }
        _ => Err(format!("不支持的按键: {}", token)),
    }
}

enum HotkeyCommand {
    Register {
        spec: String,
        mods: u32,
        vk: u32,
        reply: mpsc::Sender<Result<(), String>>,
    },
    Unregister {
        reply: mpsc::Sender<Result<(), String>>,
    },
    Suspend {
        reply: mpsc::Sender<()>,
    },
    Resume {
        reply: mpsc::Sender<Result<(), String>>,
    },
    Shutdown,
}

#[cfg(windows)]
pub struct HotkeyManager {
    tx: mpsc::Sender<HotkeyCommand>,
    hwnd_raw: usize,
    status: Arc<Mutex<HotkeyStatus>>,
    join: Option<JoinHandle<()>>,
}

#[cfg(windows)]
impl HotkeyManager {
    const HOTKEY_ID: i32 = 9001;
    const WM_WAKE: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 11;

    pub fn new<F>(on_trigger: F) -> Self
    where
        F: Fn() + Send + 'static,
    {
        let (cmd_tx, cmd_rx) = mpsc::channel::<HotkeyCommand>();
        let (hwnd_tx, hwnd_rx) = mpsc::channel::<usize>();
        let status = Arc::new(Mutex::new(HotkeyStatus {
            registered: false,
            active_hotkey: None,
            last_error: None,
        }));
        let status_bg = Arc::clone(&status);

        let join = thread::spawn(move || {
            use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM};
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
                HWND_MESSAGE, MSG, RegisterClassW, TranslateMessage, WM_HOTKEY, WM_QUIT, WNDCLASSW,
            };

            unsafe extern "system" fn hotkey_wnd_proc(
                hwnd: HWND,
                msg: u32,
                wparam: WPARAM,
                lparam: LPARAM,
            ) -> LRESULT {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }

            let unique_class = format!(
                "PortableHub_HotkeyWnd_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            );
            let class_w: Vec<u16> = unique_class
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };

            let mut wc: WNDCLASSW = unsafe { std::mem::zeroed() };
            wc.lpfnWndProc = Some(hotkey_wnd_proc);
            wc.hInstance = hinstance;
            wc.lpszClassName = class_w.as_ptr();

            let hwnd = unsafe {
                RegisterClassW(&wc);
                CreateWindowExW(
                    0,
                    class_w.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    std::ptr::null_mut(),
                    hinstance,
                    std::ptr::null(),
                )
            };

            let _ = hwnd_tx.send(hwnd as usize);
            if hwnd.is_null() {
                return;
            }

            let mut current_binding: Option<(String, u32, u32)> = None;
            let mut is_registered = false;
            let mut suspended = false;
            let mut msg: MSG = unsafe { std::mem::zeroed() };

            loop {
                let state = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
                if state <= 0 || msg.message == WM_QUIT {
                    break;
                }

                if msg.message == WM_HOTKEY && msg.wParam as i32 == Self::HOTKEY_ID {
                    if !suspended {
                        on_trigger();
                    }
                    continue;
                }

                if msg.message == Self::WM_WAKE {
                    let mut should_exit = false;
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            HotkeyCommand::Register {
                                spec,
                                mods,
                                vk,
                                reply,
                            } => {
                                suspended = false;
                                let prev = current_binding.clone();
                                if is_registered {
                                    unsafe {
                                        UnregisterHotKey(hwnd, Self::HOTKEY_ID);
                                    }
                                    is_registered = false;
                                }

                                let ok = unsafe { RegisterHotKey(hwnd, Self::HOTKEY_ID, mods, vk) };
                                if ok != 0 {
                                    is_registered = true;
                                    current_binding = Some((spec.clone(), mods, vk));
                                    if let Ok(mut st) = status_bg.lock() {
                                        st.registered = true;
                                        st.active_hotkey = Some(spec);
                                        st.last_error = None;
                                    }
                                    let _ = reply.send(Ok(()));
                                } else {
                                    let code = unsafe { GetLastError() };
                                    let err_msg = if code == 1409 {
                                        format!("快捷键 {} 已被其他程序或系统占用", spec)
                                    } else {
                                        format!("注册全局快捷键 {} 失败 (错误码 {})", spec, code)
                                    };

                                    // Rollback to previous working hotkey so user isn't left broken
                                    if let Some((prev_spec, prev_mods, prev_vk)) = prev {
                                        let restored = unsafe {
                                            RegisterHotKey(
                                                hwnd,
                                                Self::HOTKEY_ID,
                                                prev_mods,
                                                prev_vk,
                                            )
                                        };
                                        if restored != 0 {
                                            is_registered = true;
                                            current_binding =
                                                Some((prev_spec.clone(), prev_mods, prev_vk));
                                            if let Ok(mut st) = status_bg.lock() {
                                                st.registered = true;
                                                st.active_hotkey = Some(prev_spec);
                                                st.last_error = Some(err_msg.clone());
                                            }
                                        } else {
                                            current_binding = None;
                                            if let Ok(mut st) = status_bg.lock() {
                                                st.registered = false;
                                                st.active_hotkey = None;
                                                st.last_error = Some(err_msg.clone());
                                            }
                                        }
                                    } else if let Ok(mut st) = status_bg.lock() {
                                        st.registered = false;
                                        st.active_hotkey = None;
                                        st.last_error = Some(err_msg.clone());
                                    }

                                    let _ = reply.send(Err(err_msg));
                                }
                            }
                            HotkeyCommand::Unregister { reply } => {
                                suspended = false;
                                if is_registered {
                                    unsafe {
                                        UnregisterHotKey(hwnd, Self::HOTKEY_ID);
                                    }
                                    is_registered = false;
                                }
                                current_binding = None;
                                if let Ok(mut st) = status_bg.lock() {
                                    st.registered = false;
                                    st.active_hotkey = None;
                                    st.last_error = None;
                                }
                                let _ = reply.send(Ok(()));
                            }
                            HotkeyCommand::Suspend { reply } => {
                                suspended = true;
                                if is_registered {
                                    unsafe {
                                        UnregisterHotKey(hwnd, Self::HOTKEY_ID);
                                    }
                                    is_registered = false;
                                }
                                let _ = reply.send(());
                            }
                            HotkeyCommand::Resume { reply } => {
                                suspended = false;
                                if !is_registered {
                                    if let Some((ref spec, mods, vk)) = current_binding {
                                        let ok = unsafe {
                                            RegisterHotKey(hwnd, Self::HOTKEY_ID, mods, vk)
                                        };
                                        if ok != 0 {
                                            is_registered = true;
                                            if let Ok(mut st) = status_bg.lock() {
                                                st.registered = true;
                                                st.active_hotkey = Some(spec.clone());
                                                st.last_error = None;
                                            }
                                            let _ = reply.send(Ok(()));
                                        } else {
                                            let err_msg =
                                                format!("恢复快捷键 {} 失败，可能已被占用", spec);
                                            if let Ok(mut st) = status_bg.lock() {
                                                st.registered = false;
                                                st.last_error = Some(err_msg.clone());
                                            }
                                            let _ = reply.send(Err(err_msg));
                                        }
                                        continue;
                                    }
                                }
                                let _ = reply.send(Ok(()));
                            }
                            HotkeyCommand::Shutdown => {
                                should_exit = true;
                            }
                        }
                    }
                    if should_exit {
                        break;
                    }
                    continue;
                }

                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            if is_registered {
                unsafe {
                    UnregisterHotKey(hwnd, Self::HOTKEY_ID);
                }
            }
            unsafe {
                DestroyWindow(hwnd);
            }
        });

        let hwnd_raw = hwnd_rx.recv().unwrap_or(0);
        Self {
            tx: cmd_tx,
            hwnd_raw,
            status,
            join: Some(join),
        }
    }

    fn wake(&self) -> Result<(), String> {
        if self.hwnd_raw == 0 {
            return Err("快捷键监听窗口初始化失败".to_string());
        }
        let posted = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                self.hwnd_raw as windows_sys::Win32::Foundation::HWND,
                Self::WM_WAKE,
                0,
                0,
            )
        };
        if posted == 0 {
            return Err("无法唤醒快捷键服务线程".to_string());
        }
        Ok(())
    }

    pub fn status(&self) -> HotkeyStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(HotkeyStatus {
                registered: false,
                active_hotkey: None,
                last_error: None,
            })
    }

    pub fn register(&self, spec: &str) -> Result<(), String> {
        let (mods, vk) = parse_hotkey(spec)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(HotkeyCommand::Register {
                spec: spec.trim().to_string(),
                mods,
                vk,
                reply: reply_tx,
            })
            .map_err(|_| "快捷键服务线程已停止".to_string())?;
        self.wake()?;
        reply_rx
            .recv()
            .map_err(|_| "快捷键服务线程未响应".to_string())?
    }

    pub fn unregister(&self) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(HotkeyCommand::Unregister { reply: reply_tx })
            .map_err(|_| "快捷键服务线程已停止".to_string())?;
        self.wake()?;
        reply_rx
            .recv()
            .map_err(|_| "快捷键服务线程未响应".to_string())?
    }

    pub fn suspend(&self) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(HotkeyCommand::Suspend { reply: reply_tx })
            .map_err(|_| "快捷键服务线程已停止".to_string())?;
        self.wake()?;
        let _ = reply_rx.recv();
        Ok(())
    }

    pub fn resume(&self) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(HotkeyCommand::Resume { reply: reply_tx })
            .map_err(|_| "快捷键服务线程已停止".to_string())?;
        self.wake()?;
        reply_rx
            .recv()
            .map_err(|_| "快捷键服务线程未响应".to_string())?
    }
}

#[cfg(windows)]
impl Drop for HotkeyManager {
    fn drop(&mut self) {
        let _ = self.tx.send(HotkeyCommand::Shutdown);
        let _ = self.wake();
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(not(windows))]
pub struct HotkeyManager {
    status: Arc<Mutex<HotkeyStatus>>,
}

#[cfg(not(windows))]
impl HotkeyManager {
    pub fn new<F>(_on_trigger: F) -> Self
    where
        F: Fn() + Send + 'static,
    {
        Self {
            status: Arc::new(Mutex::new(HotkeyStatus {
                registered: false,
                active_hotkey: None,
                last_error: None,
            })),
        }
    }

    pub fn status(&self) -> HotkeyStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn register(&self, spec: &str) -> Result<(), String> {
        let _ = parse_hotkey(spec)?;
        if let Ok(mut st) = self.status.lock() {
            st.registered = true;
            st.active_hotkey = Some(spec.to_string());
            st.last_error = None;
        }
        Ok(())
    }

    pub fn unregister(&self) -> Result<(), String> {
        if let Ok(mut st) = self.status.lock() {
            st.registered = false;
            st.active_hotkey = None;
            st.last_error = None;
        }
        Ok(())
    }

    pub fn suspend(&self) -> Result<(), String> {
        Ok(())
    }

    pub fn resume(&self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_hotkey_combinations() {
        assert_eq!(
            parse_hotkey("Ctrl+Alt+Space").unwrap(),
            (
                MOD_CONTROL_FLAG | MOD_ALT_FLAG | MOD_NOREPEAT_FLAG,
                0x20
            )
        );
        assert_eq!(
            parse_hotkey("ctrl + shift + k").unwrap(),
            (
                MOD_CONTROL_FLAG | MOD_SHIFT_FLAG | MOD_NOREPEAT_FLAG,
                b'K' as u32
            )
        );
        assert_eq!(
            parse_hotkey("Alt+F1").unwrap(),
            (MOD_ALT_FLAG | MOD_NOREPEAT_FLAG, 0x70)
        );
        assert_eq!(
            parse_hotkey("Win+Shift+P").unwrap(),
            (
                MOD_WIN_FLAG | MOD_SHIFT_FLAG | MOD_NOREPEAT_FLAG,
                b'P' as u32
            )
        );
        assert_eq!(
            parse_hotkey("Alt+,").unwrap(),
            (MOD_ALT_FLAG | MOD_NOREPEAT_FLAG, 0xBC)
        );
        assert_eq!(
            parse_hotkey("Ctrl+Alt+Numpad1").unwrap(),
            (
                MOD_CONTROL_FLAG | MOD_ALT_FLAG | MOD_NOREPEAT_FLAG,
                0x61
            )
        );
        assert_eq!(
            parse_hotkey("Ctrl+Shift+Up").unwrap(),
            (
                MOD_CONTROL_FLAG | MOD_SHIFT_FLAG | MOD_NOREPEAT_FLAG,
                0x26
            )
        );
    }

    #[test]
    fn rejects_invalid_hotkeys() {
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("Space").is_err());
        assert!(parse_hotkey("Ctrl+Alt").is_err());
        assert!(parse_hotkey("Ctrl+UnknownKey").is_err());
        assert!(parse_hotkey("Ctrl+A+B").is_err());
        assert!(parse_hotkey("Ctrl+C").is_err());
    }

    #[test]
    fn vk_to_key_name_roundtrips_with_parse_hotkey() {
        let cases = [
            (0x20, "Space", "Alt+Space"),
            (0x20, "Space", "Ctrl+Alt+Space"),
            (0x73, "F4", "Alt+F4"),
            (b'P' as u32, "P", "Win+Shift+P"),
            (0x26, "Up", "Ctrl+Shift+Up"),
            (0x61, "Numpad1", "Alt+Numpad1"),
            (0xC0, "`", "Alt+`"),
            (0xBC, ",", "Alt+,"),
            (0xBE, ".", "Ctrl+Alt+."),
            (0xBF, "/", "Ctrl+Alt+/"),
            (0xBD, "-", "Alt+-"),
            (0xBB, "=", "Alt+="),
            (0xDB, "[", "Alt+["),
            (0xDD, "]", "Alt+]"),
            (0xDC, "\\", "Alt+\\"),
            (0xBA, ";", "Alt+;"),
            (0xDE, "'", "Alt+'"),
        ];
        for (vk, expected_name, combo) in cases {
            assert_eq!(vk_to_key_name(vk).as_deref(), Some(expected_name));
            let (_, parsed_vk) = parse_hotkey(combo).unwrap();
            assert_eq!(parsed_vk, vk);
        }
        assert!(vk_to_key_name(0x10).is_none()); // Shift modifier
        assert!(vk_to_key_name(0x12).is_none()); // Alt modifier
    }

    #[cfg(windows)]
    #[test]
    fn registers_suspends_resumes_and_unregisters_on_windows() {
        let mgr = HotkeyManager::new(|| {});
        mgr.register("Ctrl+Alt+Shift+F11").unwrap();
        let st = mgr.status();
        assert!(st.registered);
        assert_eq!(st.active_hotkey.as_deref(), Some("Ctrl+Alt+Shift+F11"));

        mgr.suspend().unwrap();
        mgr.resume().unwrap();
        assert!(mgr.status().registered);

        // Switch to another hotkey cleanly
        mgr.register("Ctrl+Alt+Shift+F10").unwrap();
        assert_eq!(
            mgr.status().active_hotkey.as_deref(),
            Some("Ctrl+Alt+Shift+F10")
        );

        mgr.unregister().unwrap();
        assert!(!mgr.status().registered);
    }
}
