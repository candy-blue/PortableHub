use std::sync::mpsc;

#[cfg(windows)]
use std::thread::{self, JoinHandle};

pub const MOD_ALT_FLAG: u32 = 0x0001;
pub const MOD_CONTROL_FLAG: u32 = 0x0002;
pub const MOD_SHIFT_FLAG: u32 = 0x0004;
pub const MOD_WIN_FLAG: u32 = 0x0008;
pub const MOD_NOREPEAT_FLAG: u32 = 0x4000;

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
            "win" | "meta" | "super" => mods |= MOD_WIN_FLAG,
            other => {
                if vk.is_some() {
                    return Err(format!("快捷键包含多个主键: {}", spec));
                }
                vk = Some(parse_vk(&other)?);
            }
        }
    }

    if mods == 0 {
        return Err("全局快捷键至少需要包含一个修饰键 (Ctrl / Alt / Shift / Win)".to_string());
    }
    let key = vk.ok_or_else(|| "全局快捷键缺少主键".to_string())?;
    Ok((mods | MOD_NOREPEAT_FLAG, key))
}

fn parse_vk(token: &str) -> Result<u32, String> {
    match token {
        "space" => Ok(0x20),
        "tab" => Ok(0x09),
        "enter" | "return" => Ok(0x0D),
        "`" | "backquote" | "grave" | "tilde" => Ok(0xC0),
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
        mods: u32,
        vk: u32,
        reply: mpsc::Sender<Result<(), String>>,
    },
    Unregister {
        reply: mpsc::Sender<Result<(), String>>,
    },
}

#[cfg(windows)]
pub struct HotkeyManager {
    tx: mpsc::Sender<HotkeyCommand>,
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

#[cfg(windows)]
impl HotkeyManager {
    const HOTKEY_ID: i32 = 1;
    const WM_WAKE: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1;

    pub fn new<F>(on_trigger: F) -> Self
    where
        F: Fn() + Send + 'static,
    {
        let (cmd_tx, cmd_rx) = mpsc::channel::<HotkeyCommand>();
        let (tid_tx, tid_rx) = mpsc::channel::<u32>();

        let join = thread::spawn(move || {
            use windows_sys::Win32::System::Threading::GetCurrentThreadId;
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, WM_HOTKEY, WM_QUIT,
            };

            let mut msg: MSG = unsafe { std::mem::zeroed() };
            // Force message queue creation before sending thread id back
            unsafe {
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            }
            let tid = unsafe { GetCurrentThreadId() };
            let _ = tid_tx.send(tid);

            let mut registered = false;

            loop {
                let status = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
                if status <= 0 || msg.message == WM_QUIT {
                    break;
                }

                if msg.message == WM_HOTKEY && msg.wParam as i32 == Self::HOTKEY_ID {
                    on_trigger();
                } else if msg.message == Self::WM_WAKE {
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            HotkeyCommand::Register { mods, vk, reply } => {
                                let prev = registered;
                                if prev {
                                    unsafe {
                                        UnregisterHotKey(std::ptr::null_mut(), Self::HOTKEY_ID);
                                    }
                                    registered = false;
                                }
                                let ok = unsafe {
                                    RegisterHotKey(std::ptr::null_mut(), Self::HOTKEY_ID, mods, vk)
                                };
                                if ok != 0 {
                                    registered = true;
                                    let _ = reply.send(Ok(()));
                                } else {
                                    let _ = reply.send(Err(
                                        "注册全局快捷键失败，可能已被其他程序占用".to_string(),
                                    ));
                                }
                            }
                            HotkeyCommand::Unregister { reply } => {
                                if registered {
                                    unsafe {
                                        UnregisterHotKey(std::ptr::null_mut(), Self::HOTKEY_ID);
                                    }
                                    registered = false;
                                }
                                let _ = reply.send(Ok(()));
                            }
                        }
                    }
                }
            }

            if registered {
                unsafe {
                    UnregisterHotKey(std::ptr::null_mut(), Self::HOTKEY_ID);
                }
            }
        });

        let thread_id = tid_rx.recv().unwrap_or(0);
        Self {
            tx: cmd_tx,
            thread_id,
            join: Some(join),
        }
    }

    pub fn register(&self, spec: &str) -> Result<(), String> {
        let (mods, vk) = parse_hotkey(spec)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(HotkeyCommand::Register {
                mods,
                vk,
                reply: reply_tx,
            })
            .map_err(|_| "快捷键线程已停止".to_string())?;
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                self.thread_id,
                Self::WM_WAKE,
                0,
                0,
            );
        }
        reply_rx
            .recv()
            .map_err(|_| "快捷键线程未响应".to_string())?
    }

    pub fn unregister(&self) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(HotkeyCommand::Unregister { reply: reply_tx })
            .map_err(|_| "快捷键线程已停止".to_string())?;
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                self.thread_id,
                Self::WM_WAKE,
                0,
                0,
            );
        }
        reply_rx
            .recv()
            .map_err(|_| "快捷键线程未响应".to_string())?
    }
}

#[cfg(windows)]
impl Drop for HotkeyManager {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    self.thread_id,
                    windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                    0,
                    0,
                );
            }
        }
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(not(windows))]
pub struct HotkeyManager;

#[cfg(not(windows))]
impl HotkeyManager {
    pub fn new<F>(_on_trigger: F) -> Self
    where
        F: Fn() + Send + 'static,
    {
        Self
    }

    pub fn register(&self, spec: &str) -> Result<(), String> {
        let _ = parse_hotkey(spec)?;
        Ok(())
    }

    pub fn unregister(&self) -> Result<(), String> {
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
    }

    #[test]
    fn rejects_invalid_hotkeys() {
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("Space").is_err());
        assert!(parse_hotkey("Ctrl+Alt").is_err());
        assert!(parse_hotkey("Ctrl+UnknownKey").is_err());
        assert!(parse_hotkey("Ctrl+A+B").is_err());
    }
}
