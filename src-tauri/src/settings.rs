use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

fn default_true() -> bool {
    true
}

fn default_hotkey() -> String {
    "Ctrl+Alt+Space".to_string()
}

fn default_theme() -> String {
    "Light".to_string()
}

fn default_view_mode() -> String {
    "Grid".to_string()
}

fn default_tab() -> String {
    "all".to_string()
}

fn default_card_size() -> String {
    "Medium".to_string()
}

fn default_accent_color() -> String {
    "#4f46e5".to_string()
}

fn default_icon_size() -> u32 {
    40
}

fn default_sort_by() -> String {
    "Custom".to_string()
}

fn default_launch_click_mode() -> String {
    "DoubleClick".to_string()
}

fn default_surface_style() -> String {
    "Studio".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default)]
    pub start_minimized_to_tray: bool,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_true")]
    pub hotkey_enabled: bool,
    #[serde(default = "default_hotkey")]
    pub global_hotkey: String,
    #[serde(default)]
    pub hotkey_open_search: bool,
    #[serde(default = "default_true")]
    pub hide_after_hotkey_launch: bool,
    #[serde(default)]
    pub hide_after_launch: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_surface_style")]
    pub surface_style: String,
    #[serde(default)]
    pub use_mica: bool,
    #[serde(default = "default_view_mode")]
    pub view_mode: String,
    #[serde(default = "default_tab")]
    pub default_tab: String,
    #[serde(default = "default_card_size")]
    pub card_size: String,
    #[serde(default = "default_sort_by")]
    pub sort_by: String,
    #[serde(default = "default_launch_click_mode")]
    pub launch_click_mode: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_icon_size")]
    pub icon_size: u32,
    #[serde(default = "default_true")]
    pub show_category: bool,
    #[serde(default = "default_true")]
    pub show_pinned_bar: bool,
    #[serde(default = "default_true")]
    pub show_footer_hints: bool,
    #[serde(default = "default_true")]
    pub enable_animations: bool,
    #[serde(default)]
    pub pinned_order: Vec<i64>,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub skipped_version: Option<String>,
    #[serde(default)]
    pub last_update_check_at: Option<String>,
    #[serde(default)]
    pub window_width: Option<u32>,
    #[serde(default)]
    pub window_height: Option<u32>,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
    #[serde(default)]
    pub window_maximized: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            start_minimized_to_tray: false,
            minimize_to_tray: false,
            close_to_tray: true,
            hotkey_enabled: true,
            global_hotkey: default_hotkey(),
            hotkey_open_search: false,
            hide_after_hotkey_launch: true,
            hide_after_launch: false,
            theme: default_theme(),
            surface_style: default_surface_style(),
            use_mica: false,
            view_mode: default_view_mode(),
            default_tab: default_tab(),
            card_size: default_card_size(),
            sort_by: default_sort_by(),
            launch_click_mode: default_launch_click_mode(),
            accent_color: default_accent_color(),
            icon_size: default_icon_size(),
            show_category: true,
            show_pinned_bar: true,
            show_footer_hints: true,
            enable_animations: true,
            pinned_order: Vec::new(),
            auto_check_updates: true,
            skipped_version: None,
            last_update_check_at: None,
            window_width: None,
            window_height: None,
            window_x: None,
            window_y: None,
            window_maximized: false,
        }
    }
}

pub struct SettingsState {
    path: PathBuf,
    inner: Mutex<UserSettings>,
}

impl SettingsState {
    pub fn load(path: PathBuf) -> Self {
        let loaded = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<UserSettings>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            inner: Mutex::new(loaded),
        }
    }

    pub fn get(&self) -> UserSettings {
        self.inner.lock().unwrap().clone()
    }

    pub fn sync_in_memory(&self, updated: UserSettings) {
        *self.inner.lock().unwrap() = updated;
    }

    pub fn update_window_bounds(
        &self,
        width: Option<u32>,
        height: Option<u32>,
        x: Option<i32>,
        y: Option<i32>,
        maximized: bool,
    ) {
        let mut guard = self.inner.lock().unwrap();
        if !maximized {
            if let Some(w) = width {
                if w >= 640 {
                    guard.window_width = Some(w);
                }
            }
            if let Some(h) = height {
                if h >= 480 {
                    guard.window_height = Some(h);
                }
            }
            if let Some(px) = x {
                if px > -20000 {
                    guard.window_x = Some(px);
                }
            }
            if let Some(py) = y {
                if py > -20000 {
                    guard.window_y = Some(py);
                }
            }
        }
        guard.window_maximized = maximized;
    }

    pub fn flush(&self) -> Result<(), String> {
        let snapshot = self.get();
        self.write_to_disk(&snapshot)
    }

    fn write_to_disk(&self, settings: &UserSettings) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }

        let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
        let tmp_path = self.path.with_extension("json.tmp");
        std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp_path, &self.path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn save(&self, mut updated: UserSettings) -> Result<UserSettings, String> {
        // Preserve in-memory window geometry if frontend omitted or sent stale bounds
        {
            let current = self.inner.lock().unwrap();
            if updated.window_width.is_none() {
                updated.window_width = current.window_width;
            }
            if updated.window_height.is_none() {
                updated.window_height = current.window_height;
            }
            if updated.window_x.is_none() {
                updated.window_x = current.window_x;
            }
            if updated.window_y.is_none() {
                updated.window_y = current.window_y;
            }
        }

        self.write_to_disk(&updated)?;
        *self.inner.lock().unwrap() = updated.clone();
        Ok(updated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_settings_path(label: &str) -> (PathBuf, PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("portablehub_settings_test_{}_{}", label, nanos));
        let path = dir.join("settings.json");
        (dir, path)
    }

    #[test]
    fn defaults_and_roundtrip_save_reload() {
        let (dir, path) = temp_settings_path("roundtrip");
        let state = SettingsState::load(path.clone());
        let def = state.get();
        assert_eq!(def.global_hotkey, "Ctrl+Alt+Space");
        assert!(!def.hotkey_open_search);
        assert_eq!(def.surface_style, "Studio");
        assert!(def.pinned_order.is_empty());
        assert_eq!(def.theme, "Light");
        assert_eq!(def.default_tab, "all");
        assert_eq!(def.sort_by, "Custom");
        assert_eq!(def.launch_click_mode, "DoubleClick");
        assert!(def.hotkey_enabled);
        assert!(def.close_to_tray);
        assert!(def.auto_check_updates);
        assert!(def.enable_animations);
        assert!(!def.start_with_windows);

        let mut updated = UserSettings::default();
        updated.start_with_windows = true;
        updated.start_minimized_to_tray = true;
        updated.minimize_to_tray = true;
        updated.close_to_tray = false;
        updated.global_hotkey = "Ctrl+Shift+P".into();
        updated.hotkey_open_search = true;
        updated.theme = "Dark".into();
        updated.surface_style = "Aura".into();
        updated.use_mica = true;
        updated.pinned_order = vec![3, 1, 2];
        updated.view_mode = "List".into();
        updated.default_tab = "category:2".into();
        updated.card_size = "Large".into();
        updated.sort_by = "LaunchCount".into();
        updated.launch_click_mode = "SingleClick".into();
        updated.accent_color = "#3b82f6".into();
        updated.icon_size = 48;
        updated.show_category = false;
        updated.enable_animations = false;
        updated.window_width = Some(1280);
        updated.window_height = Some(800);

        state.save(updated.clone()).unwrap();

        let reloaded = SettingsState::load(path).get();
        assert_eq!(reloaded, updated);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_partial_settings_json() {
        let (dir, path) = temp_settings_path("legacy");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &path,
            r##"{"theme":"Dark","accentColor":"#10b981","iconSize":48,"fontFamily":"noto","fontScale":"Large"}"##,
        )
        .unwrap();

        let loaded = SettingsState::load(path).get();
        assert_eq!(loaded.theme, "Dark");
        assert_eq!(loaded.surface_style, "Studio");
        assert_eq!(loaded.accent_color, "#10b981");
        assert_eq!(loaded.icon_size, 48);
        assert_eq!(loaded.default_tab, "all");
        assert_eq!(loaded.sort_by, "Custom");
        assert_eq!(loaded.launch_click_mode, "DoubleClick");
        assert!(!loaded.hotkey_open_search);
        assert!(loaded.pinned_order.is_empty());
        assert!(loaded.show_pinned_bar);
        assert!(loaded.enable_animations);
        assert!(loaded.auto_check_updates);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
