use std::sync::OnceLock;

#[cfg(windows)]
mod win {
    use std::sync::OnceLock;
    use std::thread;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, WPARAM,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, GetMessageW,
        HWND_MESSAGE, MSG, PostMessageW, RegisterClassW, TranslateMessage, WM_APP, WNDCLASSW,
    };

    const MUTEX_NAME: &str = "Local\\PortableHub_SingleInstance_v2_Mutex";
    const WND_CLASS_NAME: &str = "PortableHub_SingleInstance_MsgClass_v2";
    const WND_TITLE_NAME: &str = "PortableHub_SingleInstance_MsgWindow_v2";
    const WM_ACTIVATE_EXISTING: u32 = WM_APP + 42;

    static WAKE_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync + 'static>> = OnceLock::new();

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    unsafe impl Send for SingleInstanceGuard {}
    unsafe impl Sync for SingleInstanceGuard {}

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_ACTIVATE_EXISTING {
            if let Some(cb) = WAKE_CALLBACK.get() {
                cb();
            }
            return 0;
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// Acquires the single-instance mutex. Returns `None` after signaling the primary
    /// running instance if another instance already holds the mutex.
    pub fn try_acquire_primary() -> Option<SingleInstanceGuard> {
        let mutex_wide = to_wide(MUTEX_NAME);
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_wide.as_ptr()) };
        if handle.is_null() {
            // Fail-open so the app still launches if mutex creation fails unexpectedly
            return Some(SingleInstanceGuard {
                handle: std::ptr::null_mut(),
            });
        }

        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            let class_wide = to_wide(WND_CLASS_NAME);
            let title_wide = to_wide(WND_TITLE_NAME);
            let target_hwnd = unsafe {
                FindWindowExW(
                    HWND_MESSAGE,
                    std::ptr::null_mut(),
                    class_wide.as_ptr(),
                    title_wide.as_ptr(),
                )
            };
            if !target_hwnd.is_null() {
                unsafe {
                    PostMessageW(target_hwnd, WM_ACTIVATE_EXISTING, 0, 0);
                }
            }
            unsafe {
                CloseHandle(handle);
            }
            return None;
        }

        Some(SingleInstanceGuard { handle })
    }

    pub fn spawn_wake_listener<F>(on_wake: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        let _ = WAKE_CALLBACK.set(Box::new(on_wake));

        thread::spawn(|| {
            let class_wide = to_wide(WND_CLASS_NAME);
            let title_wide = to_wide(WND_TITLE_NAME);
            let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };

            let mut wc: WNDCLASSW = unsafe { std::mem::zeroed() };
            wc.lpfnWndProc = Some(wnd_proc);
            wc.hInstance = hinstance;
            wc.lpszClassName = class_wide.as_ptr();

            unsafe {
                RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    0,
                    class_wide.as_ptr(),
                    title_wide.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    std::ptr::null_mut(),
                    hinstance,
                    std::ptr::null(),
                );
                if hwnd.is_null() {
                    return;
                }

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
    }
}

#[cfg(not(windows))]
mod non_win {
    pub struct SingleInstanceGuard;
    pub fn try_acquire_primary() -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
    pub fn spawn_wake_listener<F>(_on_wake: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
    }
}

#[cfg(windows)]
use win::{SingleInstanceGuard, spawn_wake_listener as inner_spawn, try_acquire_primary};
#[cfg(not(windows))]
use non_win::{SingleInstanceGuard, spawn_wake_listener as inner_spawn, try_acquire_primary};

static INSTANCE_GUARD: OnceLock<SingleInstanceGuard> = OnceLock::new();

/// Ensures only one PortableHub instance runs per user session.
/// If an instance is already running, signals it to bring its window to foreground and returns `false`.
pub fn acquire_or_notify_existing() -> bool {
    if let Some(guard) = try_acquire_primary() {
        let _ = INSTANCE_GUARD.set(guard);
        true
    } else {
        false
    }
}

pub fn start_activation_listener<F>(on_wake: F)
where
    F: Fn() + Send + Sync + 'static,
{
    inner_spawn(on_wake);
}
