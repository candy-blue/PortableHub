pub mod backup;
pub mod database;
pub mod dialog;
pub mod hotkey;
pub mod icon;
pub mod launcher;
pub mod models;
pub mod process_monitor;
pub mod scanner;
pub mod settings;
pub mod shortcut;
pub mod single_instance;
pub mod startup;
pub mod updater;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use backup::{BackupSummary, CleanupResult, MissingPathAnalysis, StorageStats};
use chrono::Utc;
use database::DbState;
use hotkey::{CaptureEvent, HotkeyManager, HotkeyStatus};
use models::{
    Category, DroppedAppProposal, IconUpdate, LaunchResult, Software, SoftwareScanCandidate,
};
use settings::{SettingsState, UserSettings};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, LogicalSize, Manager, PhysicalPosition, Size, State, WindowEvent};
use updater::{UpdateCheckResult, UpdateDownloadProgress};

static HOTKEY_RECORDING: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn setup_webview_hotkey_interceptor(window: &tauri::WebviewWindow, app_handle: tauri::AppHandle) {
    let _ = window.with_webview(move |wv| {
        use webview2_com::AcceleratorKeyPressedEventHandler;
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
            COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
        };
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        };

        let controller = wv.controller();
        let mut token: i64 = 0;

        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            if !HOTKEY_RECORDING.load(Ordering::Acquire) {
                return Ok(());
            }
            let Some(args) = args else {
                return Ok(());
            };

            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            let mut vk: u32 = 0;
            unsafe {
                args.KeyEventKind(&mut kind)?;
                args.VirtualKey(&mut vk)?;
            }

            let is_down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
            if !is_down {
                return Ok(());
            }

            // Escape cancels recording immediately
            if vk == 0x1B {
                unsafe {
                    args.SetHandled(true)?;
                }
                HOTKEY_RECORDING.store(false, Ordering::Release);
                if let Some(hk) = app_handle.try_state::<HotkeyManager>() {
                    let _ = hk.resume();
                }
                let _ = app_handle.emit("hotkey-capture-event", CaptureEvent::Cancelled);
                return Ok(());
            }

            // Let pure modifier keys pass straight through to DOM keydown/keyup so single Alt/Ctrl/Shift/Win preview works reliably
            let is_mod = matches!(
                vk,
                0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5
            );
            if is_mod {
                return Ok(());
            }

            let mod_down = |key: u16| -> bool {
                unsafe {
                    ((GetKeyState(key as i32) as u16) & 0x8000) != 0
                        || ((GetAsyncKeyState(key as i32) as u16) & 0x8000) != 0
                }
            };

            let mut mods: Vec<&'static str> = Vec::with_capacity(4);
            if mod_down(VK_CONTROL) {
                mods.push("Ctrl");
            }
            if mod_down(VK_MENU)
                || (kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN && vk != 0x79)
            {
                mods.push("Alt");
            }
            if mod_down(VK_SHIFT) {
                mods.push("Shift");
            }
            if mod_down(VK_LWIN) || mod_down(VK_RWIN) {
                mods.push("Win");
            }

            // Single non-modifier keys: block F1-F12 (e.g. F5 reload, F12 DevTools) during recording;
            // let others (like Space) pass through to DOM so both preview/error paths work seamlessly.
            if mods.is_empty() {
                if (0x70..=0x7B).contains(&vk) {
                    unsafe {
                        args.SetHandled(true)?;
                    }
                    let _ = app_handle.emit(
                        "hotkey-capture-event",
                        CaptureEvent::Error(
                            "请至少按住一个修饰键（Ctrl / Alt / Shift / Win）".to_string(),
                        ),
                    );
                }
                return Ok(());
            }

            // Intercept modifier combinations (Alt+Space, Alt+F4, Ctrl+W, Ctrl+R, Ctrl+Shift+I, etc.)
            // before WebView2 or DefWindowProc can trigger system menus, reload, or window close.
            unsafe {
                args.SetHandled(true)?;
            }

            let Some(key_name) = hotkey::vk_to_key_name(vk) else {
                let _ = app_handle.emit(
                    "hotkey-capture-event",
                    CaptureEvent::Error(format!(
                        "暂不支持该按键 (0x{:02X})，请尝试字母、数字、方向键、F1-F12 或 Space",
                        vk
                    )),
                );
                return Ok(());
            };

            let combo = format!("{}+{}", mods.join("+"), key_name);
            if let Err(err_msg) = hotkey::parse_hotkey(&combo) {
                let _ = app_handle.emit("hotkey-capture-event", CaptureEvent::Error(err_msg));
                return Ok(());
            }

            HOTKEY_RECORDING.store(false, Ordering::Release);
            let _ = app_handle.emit("hotkey-capture-event", CaptureEvent::Complete(combo));
            Ok(())
        }));

        unsafe {
            let _ = controller.add_AcceleratorKeyPressed(&handler, &mut token);
        }
    });
}

pub struct AppPaths {
    pub db_path: PathBuf,
    pub icons_dir: PathBuf,
    pub settings_path: PathBuf,
    pub is_portable: bool,
}

#[cfg(windows)]
fn force_window_foreground(window: &tauri::WebviewWindow) {
    if let Ok(hwnd_wrapper) = window.hwnd() {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::System::Threading::AttachThreadInput;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SW_RESTORE,
            SetForegroundWindow, ShowWindow,
        };

        let hwnd = hwnd_wrapper.0 as HWND;
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            let fore_hwnd = GetForegroundWindow();
            if !fore_hwnd.is_null() && fore_hwnd != hwnd {
                let fore_tid = GetWindowThreadProcessId(fore_hwnd, std::ptr::null_mut());
                let target_tid = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
                if fore_tid != 0 && target_tid != 0 && fore_tid != target_tid {
                    AttachThreadInput(fore_tid, target_tid, 1);
                    BringWindowToTop(hwnd);
                    SetForegroundWindow(hwnd);
                    AttachThreadInput(fore_tid, target_tid, 0);
                } else {
                    BringWindowToTop(hwnd);
                    SetForegroundWindow(hwnd);
                }
            } else {
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
            }
        }
    }
}

fn show_main_window(app: &tauri::AppHandle, open_search: bool, from_hotkey: bool) {
    let mut was_hidden = false;
    if let Some(window) = app.get_webview_window("main") {
        let is_vis = window.is_visible().unwrap_or(true);
        let is_min = window.is_minimized().unwrap_or(false);
        was_hidden = !is_vis || is_min;
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_always_on_top(true);
        #[cfg(windows)]
        force_window_foreground(&window);
        let _ = window.set_focus();
        let _ = window.set_always_on_top(false);
    }
    if open_search || from_hotkey {
        let _ = app.emit(
            "hotkey-quick-launch",
            serde_json::json!({
                "wasHidden": was_hidden,
                "openSearch": open_search,
                "fromHotkey": from_hotkey,
            }),
        );
    }
}

fn is_windows_11() -> bool {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_LOCAL_MACHINE;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(key) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
            if let Ok(build_str) = key.get_value::<String, _>("CurrentBuildNumber") {
                if let Ok(build) = build_str.trim().parse::<u32>() {
                    return build >= 22000;
                }
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn apply_window_appearance(app: &tauri::AppHandle, settings: &UserSettings) {
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(target_os = "windows")]
        {
            // Ensure Windows 11 native rounded corners and drop shadow on frameless window
            if let Ok(hwnd) = window.hwnd() {
                use windows_sys::Win32::Graphics::Dwm::{
                    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
                };
                let pref: u32 = DWMWCP_ROUND as u32;
                unsafe {
                    let _ = DwmSetWindowAttribute(
                        hwnd.0.cast(),
                        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                        (&pref as *const u32).cast(),
                        std::mem::size_of::<u32>() as u32,
                    );
                }
            }

            let _ = window_vibrancy::clear_mica(&window);
            if settings.use_mica {
                let is_dark = match settings.theme.as_str() {
                    "Dark" => Some(true),
                    "Light" => Some(false),
                    _ => None,
                };
                let _ = window_vibrancy::apply_mica(&window, is_dark);
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (window, settings);
        }
    }
}

fn restore_window_geometry(window: &tauri::WebviewWindow, settings: &UserSettings) {
    if let (Some(w), Some(h)) = (settings.window_width, settings.window_height) {
        if w >= 800 && h >= 560 {
            let _ = window.set_size(Size::Logical(LogicalSize {
                width: w as f64,
                height: h as f64,
            }));
        }
    }

    if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
        let mut on_valid_screen = false;
        if let Ok(monitors) = window.available_monitors() {
            for m in monitors {
                let pos = m.position();
                let sz = m.size();
                let left = pos.x - 120;
                let top = pos.y - 40;
                let right = pos.x + sz.width as i32 - 120;
                let bottom = pos.y + sz.height as i32 - 80;
                if x >= left && x <= right && y >= top && y <= bottom {
                    on_valid_screen = true;
                    break;
                }
            }
        }
        if on_valid_screen {
            let _ = window.set_position(PhysicalPosition::new(x, y));
        } else {
            let _ = window.center();
        }
    }

    if settings.window_maximized {
        let _ = window.maximize();
    }
}

#[tauri::command]
fn get_categories(db: State<'_, DbState>) -> Result<Vec<Category>, String> {
    db.get_categories().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_all_software(db: State<'_, DbState>) -> Result<Vec<Software>, String> {
    let mut list = db.get_all_software().map_err(|e| e.to_string())?;
    let pairs: Vec<(i64, String)> = list.iter().map(|s| (s.id, s.exe_path.clone())).collect();
    let running = process_monitor::find_running_software_ids(&pairs);
    if !running.is_empty() {
        for item in &mut list {
            if running.contains(&item.id) {
                item.is_running = true;
            }
        }
    }
    Ok(list)
}

#[tauri::command]
async fn get_running_software_ids(db: State<'_, DbState>) -> Result<Vec<i64>, String> {
    let pairs = db.get_software_exe_pairs().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || process_monitor::find_running_software_ids(&pairs))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_favorite(db: State<'_, DbState>, id: i64) -> Result<bool, String> {
    db.toggle_favorite(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_software(db: State<'_, DbState>, id: i64) -> Result<(), String> {
    db.delete_software(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn launch_software(
    db: State<'_, DbState>,
    software: Software,
    force_admin: bool,
) -> Result<LaunchResult, String> {
    let result = launcher::launch_software(&software, force_admin);
    if result.success {
        let _ = db.record_launch(software.id);
    }
    Ok(result)
}

#[tauri::command]
async fn scan_directory(
    paths: State<'_, AppPaths>,
    dir_path: String,
    default_category_id: i64,
) -> Result<Vec<SoftwareScanCandidate>, String> {
    let icons_dir = paths.icons_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut list = scanner::scan_directory(&dir_path, default_category_id);
        for candidate in &mut list {
            if candidate.icon_path.is_none() {
                candidate.icon_path = icon::extract_and_cache_icon(&icons_dir, &candidate.exe_path);
            }
        }
        list
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn add_software(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
    mut software: Software,
) -> Result<Software, String> {
    let needs_icon = software
        .icon_path
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    if needs_icon {
        software.icon_path = icon::extract_and_cache_icon(&paths.icons_dir, &software.exe_path);
    }
    db.add_software(software).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_software(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
    mut software: Software,
) -> Result<Software, String> {
    let needs_icon = software
        .icon_path
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    if needs_icon {
        software.icon_path = icon::extract_and_cache_icon(&paths.icons_dir, &software.exe_path);
    }
    db.update_software(software).map_err(|e| e.to_string())
}

#[tauri::command]
fn add_category(db: State<'_, DbState>, category: Category) -> Result<Category, String> {
    db.add_category(category).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_category(db: State<'_, DbState>, category: Category) -> Result<Category, String> {
    db.update_category(category).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_category(db: State<'_, DbState>, id: i64) -> Result<(), String> {
    db.delete_category(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_software_sort_orders(
    db: State<'_, DbState>,
    ordered_ids: Vec<i64>,
) -> Result<(), String> {
    db.update_software_sort_orders(&ordered_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_category_sort_orders(
    db: State<'_, DbState>,
    ordered_ids: Vec<i64>,
) -> Result<(), String> {
    db.update_category_sort_orders(&ordered_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn batch_add_software(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
    mut candidates: Vec<SoftwareScanCandidate>,
) -> Result<usize, String> {
    for c in &mut candidates {
        let needs_icon = c
            .icon_path
            .as_deref()
            .map(|s| s.trim().is_empty())
            .unwrap_or(true);
        if needs_icon {
            c.icon_path = icon::extract_and_cache_icon(&paths.icons_dir, &c.exe_path);
        }
    }
    db.batch_add_software(candidates).map_err(|e| e.to_string())
}

#[tauri::command]
async fn extract_icon(
    paths: State<'_, AppPaths>,
    exe_path: String,
) -> Result<Option<String>, String> {
    let icons_dir = paths.icons_dir.clone();
    tauri::async_runtime::spawn_blocking(move || icon::extract_and_cache_icon(&icons_dir, &exe_path))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn reextract_software_icon(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
    id: i64,
    exe_path: String,
) -> Result<Option<String>, String> {
    let icons_dir = paths.icons_dir.clone();
    let extracted = tauri::async_runtime::spawn_blocking(move || {
        // Delete existing cached hash file first so fresh exe icon resources are extracted
        if let Some(existing) = icon::extract_and_cache_icon(&icons_dir, &exe_path) {
            let _ = std::fs::remove_file(&existing);
        }
        icon::extract_and_cache_icon(&icons_dir, &exe_path)
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Some(ref icon_path) = extracted {
        let _ = db.update_software_icon_path(id, icon_path);
    }
    Ok(extracted)
}

#[tauri::command]
async fn refresh_missing_icons(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
) -> Result<Vec<IconUpdate>, String> {
    let missing = db.get_software_missing_icons().map_err(|e| e.to_string())?;
    if missing.is_empty() {
        return Ok(Vec::new());
    }

    let icons_dir = paths.icons_dir.clone();
    let extracted = tauri::async_runtime::spawn_blocking(move || {
        let mut updates = Vec::new();
        for (id, exe_path) in missing {
            if let Some(icon_path) = icon::extract_and_cache_icon(&icons_dir, &exe_path) {
                updates.push(IconUpdate { id, icon_path });
            }
        }
        updates
    })
    .await
    .map_err(|e| e.to_string())?;

    for upd in &extracted {
        let _ = db.update_software_icon_path(upd.id, &upd.icon_path);
    }

    Ok(extracted)
}

#[tauri::command]
async fn inspect_dropped_paths(
    paths: Vec<String>,
    default_category_id: i64,
    app_paths: State<'_, AppPaths>,
) -> Result<Vec<DroppedAppProposal>, String> {
    let icons_dir = app_paths.icons_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut proposals = Vec::new();
        for raw in paths {
            let p = Path::new(&raw);
            if let Some(prop) =
                shortcut::normalize_dropped_path(p, default_category_id, Some(&icons_dir))
            {
                proposals.push(prop);
            }
        }
        proposals
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(settings: State<'_, SettingsState>) -> UserSettings {
    settings.get()
}

#[tauri::command]
async fn pick_executable_file() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        dialog::pick_file(
            "选择可执行文件或快捷方式",
            "应用程序 (*.exe;*.bat;*.cmd;*.lnk)",
            "*.exe;*.bat;*.cmd;*.lnk",
        )
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_directory() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| dialog::pick_folder("选择目录"))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_custom_icon(paths: State<'_, AppPaths>) -> Result<Option<String>, String> {
    let icons_dir = paths.icons_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let selected = dialog::pick_file(
            "选择自定义图标",
            "图片与图标 (*.png;*.ico;*.jpg;*.jpeg;*.webp)",
            "*.png;*.ico;*.jpg;*.jpeg;*.webp",
        )?;
        icon::save_custom_icon(&icons_dir, &selected)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_app_data_info(paths: State<'_, AppPaths>) -> serde_json::Value {
    serde_json::json!({
        "isPortable": paths.is_portable,
        "dbPath": paths.db_path.to_string_lossy(),
        "settingsPath": paths.settings_path.to_string_lossy(),
        "iconsDir": paths.icons_dir.to_string_lossy(),
        "appVersion": updater::current_app_version(),
        "repoUrl": updater::REPO_WEB_URL,
        "releasesUrl": updater::RELEASES_WEB_URL,
        "isWin11": is_windows_11(),
    })
}

#[tauri::command]
fn update_settings(
    app: tauri::AppHandle,
    settings: State<'_, SettingsState>,
    hotkey: State<'_, HotkeyManager>,
    new_settings: UserSettings,
) -> Result<UserSettings, String> {
    let prev = settings.get();

    // 1. Validate & apply global hotkey (also retry when enabled but not currently registered)
    let hotkey_changed = prev.hotkey_enabled != new_settings.hotkey_enabled
        || prev.global_hotkey != new_settings.global_hotkey;
    let needs_hotkey_sync =
        hotkey_changed || (new_settings.hotkey_enabled && !hotkey.status().registered);
    if needs_hotkey_sync {
        if new_settings.hotkey_enabled {
            hotkey.register(&new_settings.global_hotkey)?;
        } else {
            hotkey.unregister()?;
        }
    }

    // 2. Apply auto-start registry entry if changed
    if prev.start_with_windows != new_settings.start_with_windows
        || prev.start_minimized_to_tray != new_settings.start_minimized_to_tray
    {
        if let Err(err) = startup::set_auto_start(
            new_settings.start_with_windows,
            new_settings.start_minimized_to_tray,
        ) {
            if hotkey_changed {
                if prev.hotkey_enabled {
                    let _ = hotkey.register(&prev.global_hotkey);
                } else {
                    let _ = hotkey.unregister();
                }
            }
            return Err(err);
        }
    }

    // 3. Apply Mica backdrop / dark hint if changed
    if prev.use_mica != new_settings.use_mica || prev.theme != new_settings.theme {
        apply_window_appearance(&app, &new_settings);
    }

    settings.save(new_settings)
}

#[tauri::command]
fn get_hotkey_status(hotkey: State<'_, HotkeyManager>) -> HotkeyStatus {
    hotkey.status()
}

#[tauri::command]
fn set_global_hotkey(
    settings: State<'_, SettingsState>,
    hotkey: State<'_, HotkeyManager>,
    enabled: bool,
    combo: String,
) -> Result<HotkeyStatus, String> {
    let trimmed = combo.trim().to_string();
    if enabled {
        hotkey.register(&trimmed)?;
    } else {
        hotkey.unregister()?;
    }

    let mut cur = settings.get();
    cur.hotkey_enabled = enabled;
    if !trimmed.is_empty() {
        cur.global_hotkey = trimmed;
    }
    settings.save(cur)?;
    Ok(hotkey.status())
}

#[tauri::command]
fn suspend_global_hotkey(hotkey: State<'_, HotkeyManager>) -> Result<(), String> {
    hotkey.suspend()
}

#[tauri::command]
fn resume_global_hotkey(hotkey: State<'_, HotkeyManager>) -> Result<(), String> {
    hotkey.resume()
}

#[tauri::command]
fn set_hotkey_recording(
    hotkey: State<'_, HotkeyManager>,
    recording: bool,
    resume: bool,
) -> Result<(), String> {
    if recording {
        let _ = hotkey.suspend();
        HOTKEY_RECORDING.store(true, Ordering::Release);
    } else {
        HOTKEY_RECORDING.store(false, Ordering::Release);
        if resume {
            let _ = hotkey.resume();
        }
    }
    Ok(())
}

#[tauri::command]
fn hide_main_window(app: tauri::AppHandle, settings: State<'_, SettingsState>) {
    let _ = settings.flush();
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
async fn check_for_updates(
    paths: State<'_, AppPaths>,
    settings: State<'_, SettingsState>,
) -> Result<UpdateCheckResult, String> {
    let prefer_installer = !paths.is_portable;
    let res = tauri::async_runtime::spawn_blocking(move || {
        updater::check_for_updates(prefer_installer)
    })
    .await
    .map_err(|e| e.to_string())?;

    if res.error_message.is_none() {
        let mut cur = settings.get();
        cur.last_update_check_at = Some(Utc::now().to_rfc3339());
        let _ = settings.save(cur);
    }

    Ok(res)
}

#[tauri::command]
async fn download_update_package(
    app: tauri::AppHandle,
    url: String,
    asset_name: Option<String>,
    expected_size: Option<u64>,
) -> Result<String, String> {
    let saved = tauri::async_runtime::spawn_blocking(move || {
        updater::download_update_asset(
            &url,
            asset_name.as_deref(),
            expected_size,
            |progress: UpdateDownloadProgress| {
                let _ = app.emit("update-download-progress", &progress);
            },
        )
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(saved.to_string_lossy().into_owned())
}

#[tauri::command]
fn cancel_update_download() -> Result<(), String> {
    updater::cancel_download();
    Ok(())
}

#[tauri::command]
fn install_downloaded_update(app: tauri::AppHandle, file_path: String) -> Result<(), String> {
    let target = Path::new(&file_path);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string());
    let _ = app.emit(
        "update-download-progress",
        UpdateDownloadProgress {
            stage: "installing".to_string(),
            downloaded_bytes: 0,
            total_bytes: None,
            speed_bytes_per_sec: 0,
            percent: 100.0,
            file_path: Some(file_path.clone()),
            file_name: file_name.clone(),
            message: Some("正在启动安装向导并退出当前窗口...".to_string()),
        },
    );

    if let Some(hk) = app.try_state::<HotkeyManager>() {
        let _ = hk.suspend();
    }

    if let Err(err) = updater::launch_installer_exe(target) {
        if let Some(hk) = app.try_state::<HotkeyManager>() {
            let _ = hk.resume();
        }
        let _ = app.emit(
            "update-download-progress",
            UpdateDownloadProgress {
                stage: "error".to_string(),
                downloaded_bytes: 0,
                total_bytes: None,
                speed_bytes_per_sec: 0,
                percent: 0.0,
                file_path: Some(file_path),
                file_name,
                message: Some(err.clone()),
            },
        );
        return Err(err);
    }

    let app_handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(350));
        app_handle.exit(0);
    });

    Ok(())
}

#[tauri::command]
fn reveal_file_in_explorer(file_path: String) -> Result<(), String> {
    updater::reveal_in_explorer(Path::new(&file_path))
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("仅支持打开 http/https 网页链接".to_string());
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        let target: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if code <= 32 {
            return Err("调用系统浏览器打开链接失败".to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = trimmed;
        Ok(())
    }
}

#[tauri::command]
fn get_storage_stats(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
) -> Result<StorageStats, String> {
    backup::compute_storage_stats(&db, &paths.db_path, &paths.icons_dir)
}

#[tauri::command]
fn cleanup_orphan_icons(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
) -> Result<CleanupResult, String> {
    backup::cleanup_orphan_icons(&db, &paths.icons_dir)
}

#[tauri::command]
async fn export_backup_archive(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
    settings: State<'_, SettingsState>,
) -> Result<Option<BackupSummary>, String> {
    let default_name = format!(
        "PortableHub-Backup-{}.phbackup",
        Utc::now().format("%Y%m%d")
    );
    let selected = tauri::async_runtime::spawn_blocking(move || {
        dialog::save_file(
            "导出 PortableHub 全量快照备份",
            &default_name,
            "phbackup",
            "PortableHub 快照备份 (*.phbackup)",
            "*.phbackup",
        )
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(dest) = selected else {
        return Ok(None);
    };

    let current_settings = settings.get();
    let summary = backup::export_phbackup(Path::new(&dest), &db, &paths.icons_dir, current_settings)?;
    Ok(Some(summary))
}

#[tauri::command]
async fn restore_backup_archive(
    app: tauri::AppHandle,
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
    settings: State<'_, SettingsState>,
    hotkey: State<'_, HotkeyManager>,
) -> Result<Option<BackupSummary>, String> {
    let selected = tauri::async_runtime::spawn_blocking(|| {
        dialog::pick_file(
            "选择要恢复的 PortableHub 备份包",
            "PortableHub 快照备份 (*.phbackup)",
            "*.phbackup",
        )
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(src) = selected else {
        return Ok(None);
    };

    let prev_settings = settings.get();
    let (summary, mut restored_settings) = backup::restore_phbackup(
        Path::new(&src),
        &db,
        &paths.db_path,
        &paths.icons_dir,
        prev_settings,
    )?;

    // Keep actual machine auto-start registry flag coherent
    restored_settings.start_with_windows = startup::is_auto_start_enabled();
    if restored_settings.hotkey_enabled {
        let _ = hotkey.register(&restored_settings.global_hotkey);
    } else {
        let _ = hotkey.unregister();
    }
    apply_window_appearance(&app, &restored_settings);
    let _ = settings.save(restored_settings);

    Ok(Some(summary))
}

#[tauri::command]
async fn export_software_json(db: State<'_, DbState>) -> Result<Option<BackupSummary>, String> {
    let default_name = format!("PortableHub-Library-{}.json", Utc::now().format("%Y%m%d"));
    let selected = tauri::async_runtime::spawn_blocking(move || {
        dialog::save_file(
            "导出软件库 JSON 清单",
            &default_name,
            "json",
            "JSON 清单 (*.json)",
            "*.json",
        )
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(dest) = selected else {
        return Ok(None);
    };

    let summary = backup::export_library_json(Path::new(&dest), &db)?;
    Ok(Some(summary))
}

#[tauri::command]
async fn import_software_json(
    db: State<'_, DbState>,
    paths: State<'_, AppPaths>,
) -> Result<Option<usize>, String> {
    let selected = tauri::async_runtime::spawn_blocking(|| {
        dialog::pick_file(
            "导入软件库 JSON 清单",
            "JSON 清单 (*.json)",
            "*.json",
        )
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(src) = selected else {
        return Ok(None);
    };

    let count = backup::import_library_json(Path::new(&src), &db, &paths.icons_dir)?;
    Ok(Some(count))
}

#[tauri::command]
fn analyze_missing_paths(db: State<'_, DbState>) -> Result<MissingPathAnalysis, String> {
    backup::analyze_missing_paths(&db)
}

#[tauri::command]
fn batch_repair_paths(
    db: State<'_, DbState>,
    old_prefix: String,
    new_prefix: String,
) -> Result<usize, String> {
    db.batch_replace_path_prefix(&old_prefix, &new_prefix)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        let p = Path::new(&path);
        if p.is_file() {
            Command::new("explorer")
                .raw_arg(format!("/select,\"{}\"", path))
                .spawn()
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        let target_dir = if p.is_dir() {
            p
        } else if let Some(parent) = p.parent() {
            parent
        } else {
            p
        };
        Command::new("explorer")
            .arg(target_dir.as_os_str())
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(())
    }
}

fn copy_legacy_data_dir(src_dir: &Path, dest_dir: &Path) {
    let _ = std::fs::create_dir_all(dest_dir);
    for file_name in ["PortableHub.db", "settings.json"] {
        let src_file = src_dir.join(file_name);
        let dest_file = dest_dir.join(file_name);
        if src_file.is_file() && !dest_file.exists() {
            let _ = std::fs::copy(&src_file, &dest_file);
        }
    }
    let src_icons = src_dir.join("icons");
    if src_icons.is_dir() {
        let dest_icons = dest_dir.join("icons");
        let _ = std::fs::create_dir_all(&dest_icons);
        if let Ok(entries) = std::fs::read_dir(&src_icons) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(name) = p.file_name() {
                        let dst = dest_icons.join(name);
                        if !dst.exists() {
                            let _ = std::fs::copy(&p, &dst);
                        }
                    }
                }
            }
        }
    }
}

fn resolve_app_paths(app: &tauri::AppHandle) -> AppPaths {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    // 1. Opt-in portable mode: only activate when `portable.flag` exists next to the executable
    if let Some(ref dir) = exe_dir {
        if dir.join("portable.flag").is_file() {
            let data_dir = dir.join("data");
            let _ = std::fs::create_dir_all(&data_dir);
            return AppPaths {
                db_path: data_dir.join("PortableHub.db"),
                icons_dir: data_dir.join("icons"),
                settings_path: data_dir.join("settings.json"),
                is_portable: true,
            };
        }
    }

    // 2. Default C: drive AppData directory (%APPDATA%\PortableHub)
    let tauri_app_data = app.path().app_data_dir().ok();
    let target_dir = std::env::var_os("APPDATA")
        .map(|base| PathBuf::from(base).join("PortableHub"))
        .or_else(|| tauri_app_data.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&target_dir);

    // 3. One-time lossless migration from legacy local `data/` or `com.candyblue.portablehub`
    if !target_dir.join("PortableHub.db").exists() {
        let mut legacy_candidates: Vec<PathBuf> = Vec::new();
        if let Some(ref dir) = exe_dir {
            legacy_candidates.push(dir.join("data"));
        }
        if let Some(ref old_tauri_dir) = tauri_app_data {
            if old_tauri_dir != &target_dir {
                legacy_candidates.push(old_tauri_dir.clone());
            }
        }

        for candidate in legacy_candidates {
            if candidate.join("PortableHub.db").is_file() {
                copy_legacy_data_dir(&candidate, &target_dir);
                break;
            }
        }
    }

    AppPaths {
        db_path: target_dir.join("PortableHub.db"),
        icons_dir: target_dir.join("icons"),
        settings_path: target_dir.join("settings.json"),
        is_portable: false,
    }
}

fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "open", "打开主窗口", true, None::<&str>)?;
    let quick_item = MenuItem::with_id(app, "quick-launch", "快速启动", true, None::<&str>)?;
    let update_item = MenuItem::with_id(app, "check-updates", "检查更新", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&open_item, &quick_item, &update_item, &separator, &quit_item],
    )?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("PortableHub")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app, false, false),
            "quick-launch" => show_main_window(app, true, false),
            "check-updates" => {
                show_main_window(app, false, false);
                let _ = app.emit("tray-check-updates", ());
            }
            "quit" => {
                if let Some(settings) = app.try_state::<SettingsState>() {
                    let _ = settings.flush();
                }
                if let Some(hotkey) = app.try_state::<HotkeyManager>() {
                    let _ = hotkey.unregister();
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle(), false, false);
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let _ = builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !single_instance::acquire_or_notify_existing() {
        return;
    }

    tauri::Builder::default()
        .setup(|app| {
            let paths = resolve_app_paths(app.handle());
            let _ = std::fs::create_dir_all(&paths.icons_dir);
            let _ = app
                .asset_protocol_scope()
                .allow_directory(&paths.icons_dir, true);

            let db_state =
                DbState::new(paths.db_path.clone()).expect("Failed to initialize SQLite database");
            let _ = db_state.rebase_icons_dir(&paths.icons_dir);

            let settings_state = SettingsState::load(paths.settings_path.clone());
            let mut current_settings = settings_state.get();
            current_settings.start_with_windows = startup::is_auto_start_enabled();
            settings_state.sync_in_memory(current_settings.clone());

            let wake_handle = app.handle().clone();
            single_instance::start_activation_listener(move || {
                show_main_window(&wake_handle, false, false);
            });

            let app_handle = app.handle().clone();
            let hotkey_manager = HotkeyManager::new(move || {
                let (open_search, close_to_tray) = app_handle
                    .try_state::<SettingsState>()
                    .map(|s| {
                        let cur = s.get();
                        (cur.hotkey_open_search, cur.close_to_tray)
                    })
                    .unwrap_or((false, true));

                if !open_search {
                    if let Some(window) = app_handle.get_webview_window("main") {
                        let visible = window.is_visible().unwrap_or(false);
                        let minimized = window.is_minimized().unwrap_or(false);
                        let focused = window.is_focused().unwrap_or(false);
                        if visible && !minimized && focused {
                            if close_to_tray {
                                let _ = window.hide();
                            } else {
                                let _ = window.minimize();
                            }
                            return;
                        }
                    }
                    show_main_window(&app_handle, false, true);
                } else {
                    show_main_window(&app_handle, true, true);
                }
            });
            if current_settings.hotkey_enabled {
                if let Err(err) = hotkey_manager.register(&current_settings.global_hotkey) {
                    eprintln!("Warning: could not register global hotkey: {}", err);
                }
            }

            if let Err(err) = setup_tray(app.handle()) {
                eprintln!("Warning: could not initialize system tray: {}", err);
            }

            if let Some(window) = app.get_webview_window("main") {
                restore_window_geometry(&window, &current_settings);
                #[cfg(windows)]
                setup_webview_hotkey_interceptor(&window, app.handle().clone());
            }
            apply_window_appearance(app.handle(), &current_settings);

            // Respect --minimized launch argument for silent auto-start
            if std::env::args().any(|arg| arg == "--minimized") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            app.manage(paths);
            app.manage(db_state);
            app.manage(settings_state);
            app.manage(hotkey_manager);
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                let is_min = window.is_minimized().unwrap_or(false);
                if is_min {
                    let min_to_tray = window
                        .app_handle()
                        .try_state::<SettingsState>()
                        .map(|s| s.get().minimize_to_tray)
                        .unwrap_or(false);
                    if min_to_tray {
                        let _ = window.hide();
                    }
                    return;
                }

                if let Some(state) = window.app_handle().try_state::<SettingsState>() {
                    let is_max = window.is_maximized().unwrap_or(false);
                    let scale = window.scale_factor().unwrap_or(1.0);
                    let logical_size = window.inner_size().ok().map(|sz| {
                        (
                            (sz.width as f64 / scale).round() as u32,
                            (sz.height as f64 / scale).round() as u32,
                        )
                    });
                    let pos = window.outer_position().ok();
                    state.update_window_bounds(
                        logical_size.map(|s| s.0),
                        logical_size.map(|s| s.1),
                        pos.map(|p| p.x),
                        pos.map(|p| p.y),
                        is_max,
                    );
                }
            }
            WindowEvent::Focused(false) => {
                if HOTKEY_RECORDING.swap(false, Ordering::AcqRel) {
                    if let Some(hotkey) = window.app_handle().try_state::<HotkeyManager>() {
                        let _ = hotkey.resume();
                    }
                    let _ = window.app_handle().emit("hotkey-capture-event", CaptureEvent::Cancelled);
                }
            }
            WindowEvent::CloseRequested { api, .. } => {
                let mut should_hide = true;
                if let Some(state) = window.app_handle().try_state::<SettingsState>() {
                    let _ = state.flush();
                    should_hide = state.get().close_to_tray;
                }
                if should_hide {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_categories,
            get_all_software,
            get_running_software_ids,
            add_software,
            update_software,
            toggle_favorite,
            delete_software,
            launch_software,
            scan_directory,
            batch_add_software,
            add_category,
            update_category,
            delete_category,
            update_software_sort_orders,
            update_category_sort_orders,
            open_folder,
            extract_icon,
            reextract_software_icon,
            refresh_missing_icons,
            inspect_dropped_paths,
            get_settings,
            update_settings,
            get_hotkey_status,
            set_global_hotkey,
            suspend_global_hotkey,
            resume_global_hotkey,
            set_hotkey_recording,
            hide_main_window,
            check_for_updates,
            download_update_package,
            cancel_update_download,
            install_downloaded_update,
            reveal_file_in_explorer,
            open_external_url,
            get_storage_stats,
            cleanup_orphan_icons,
            export_backup_archive,
            restore_backup_archive,
            export_software_json,
            import_software_json,
            analyze_missing_paths,
            batch_repair_paths,
            pick_executable_file,
            pick_directory,
            pick_custom_icon,
            get_app_data_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
