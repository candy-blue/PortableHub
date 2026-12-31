use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use chrono::Utc;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::database::DbState;
use crate::icon;
use crate::models::{Category, Software};
use crate::settings::UserSettings;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupIconBlob {
    pub file_name: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupArchivePayload {
    pub format_version: u32,
    pub app_version: String,
    pub created_at: String,
    pub settings: UserSettings,
    pub categories: Vec<Category>,
    pub software: Vec<Software>,
    #[serde(default)]
    pub icons: Vec<BackupIconBlob>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonExportPayload {
    pub format_version: u32,
    pub app_version: String,
    pub exported_at: String,
    pub categories: Vec<Category>,
    pub software: Vec<Software>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub file_path: String,
    pub categories_count: usize,
    pub software_count: usize,
    pub icons_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub db_size_bytes: u64,
    pub icons_count: usize,
    pub icons_size_bytes: u64,
    pub orphan_icons_count: usize,
    pub orphan_icons_bytes: u64,
    pub missing_paths_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub removed_count: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathRepairSuggestion {
    pub old_prefix: String,
    pub new_prefix: String,
    pub match_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingPathAnalysis {
    pub missing_count: usize,
    pub suggestions: Vec<PathRepairSuggestion>,
}

pub fn export_phbackup(
    dest_path: &Path,
    db: &DbState,
    icons_dir: &Path,
    settings: UserSettings,
) -> Result<BackupSummary, String> {
    let categories = db.get_categories().map_err(|e| e.to_string())?;
    let mut software = db.get_all_software().map_err(|e| e.to_string())?;

    let mut icons = Vec::new();
    let mut packed_names = HashSet::new();

    for item in &mut software {
        if let Some(ref icon_path) = item.icon_path {
            let p = Path::new(icon_path);
            if p.is_file() {
                if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                    let fname_owned = fname.to_string();
                    if packed_names.insert(fname_owned.clone()) {
                        if let Ok(bytes) = std::fs::read(p) {
                            icons.push(BackupIconBlob {
                                file_name: fname_owned.clone(),
                                data_base64: BASE64.encode(bytes),
                            });
                        }
                    }
                    // Store portable basename reference inside archive
                    item.icon_path = Some(fname_owned);
                }
            }
        }
    }

    // Also include any icons directly in icons_dir referenced by basename
    let _ = icons_dir;

    let payload = BackupArchivePayload {
        format_version: 2,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        created_at: Utc::now().to_rfc3339(),
        settings,
        categories,
        software,
        icons,
    };

    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    let json_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&json_bytes)
        .map_err(|e| format!("压缩备份包失败: {}", e))?;
    let compressed = encoder
        .finish()
        .map_err(|e| format!("完成备份包写入失败: {}", e))?;

    let tmp_path = dest_path.with_extension("phbackup.tmp");
    std::fs::write(&tmp_path, compressed).map_err(|e| format!("写入备份文件失败: {}", e))?;
    std::fs::rename(&tmp_path, dest_path).map_err(|e| format!("保存备份文件失败: {}", e))?;

    Ok(BackupSummary {
        file_path: dest_path.to_string_lossy().into_owned(),
        categories_count: payload.categories.len(),
        software_count: payload.software.len(),
        icons_count: payload.icons.len(),
    })
}

pub fn restore_phbackup(
    src_path: &Path,
    db: &DbState,
    db_path: &Path,
    icons_dir: &Path,
    current_settings: UserSettings,
) -> Result<(BackupSummary, UserSettings), String> {
    let raw = std::fs::read(src_path).map_err(|e| format!("读取备份文件失败: {}", e))?;

    let json_bytes = if raw.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = GzDecoder::new(&raw[..]);
        let mut out = Vec::new();
        decoder
            .read_to_end(&mut out)
            .map_err(|e| format!("解压备份文件失败，文件可能已损坏: {}", e))?;
        out
    } else {
        raw
    };

    let mut payload: BackupArchivePayload = serde_json::from_slice(&json_bytes)
        .map_err(|e| format!("无法识别的 .phbackup 备份格式: {}", e))?;

    // 1. Create automatic safety rollback point before mutating live data
    if let Some(data_dir) = db_path.parent() {
        let backups_dir = data_dir.join("backups");
        let _ = std::fs::create_dir_all(&backups_dir);
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let safety_path = backups_dir.join(format!("pre-restore-{}.phbackup", stamp));
        let _ = export_phbackup(&safety_path, db, icons_dir, current_settings);
    }

    // 2. Restore icon PNG files and remap IconPath to local icons_dir
    std::fs::create_dir_all(icons_dir).map_err(|e| e.to_string())?;
    let mut restored_icons = 0usize;
    for blob in &payload.icons {
        let safe_name = Path::new(&blob.file_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if safe_name.is_empty() {
            continue;
        }
        if let Ok(bytes) = BASE64.decode(&blob.data_base64) {
            let target = icons_dir.join(safe_name);
            if std::fs::write(&target, bytes).is_ok() {
                restored_icons += 1;
            }
        }
    }

    for item in &mut payload.software {
        if let Some(ref raw_icon) = item.icon_path {
            if let Some(fname) = Path::new(raw_icon).file_name().and_then(|n| n.to_str()) {
                let candidate = icons_dir.join(fname);
                if candidate.is_file() {
                    item.icon_path = Some(candidate.to_string_lossy().into_owned());
                } else if !Path::new(raw_icon).is_file() {
                    item.icon_path = icon::extract_and_cache_icon(icons_dir, &item.exe_path);
                }
            }
        }
    }

    // 3. Replace categories and software inside one SQLite transaction
    db.replace_library_from_backup(&payload.categories, &payload.software)
        .map_err(|e| format!("恢复软件库数据失败: {}", e))?;

    let summary = BackupSummary {
        file_path: src_path.to_string_lossy().into_owned(),
        categories_count: payload.categories.len(),
        software_count: payload.software.len(),
        icons_count: restored_icons,
    };

    Ok((summary, payload.settings))
}

pub fn export_library_json(dest_path: &Path, db: &DbState) -> Result<BackupSummary, String> {
    let categories = db.get_categories().map_err(|e| e.to_string())?;
    let software = db.get_all_software().map_err(|e| e.to_string())?;

    let payload = JsonExportPayload {
        format_version: 2,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        exported_at: Utc::now().to_rfc3339(),
        categories,
        software,
    };

    let pretty = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    std::fs::write(dest_path, pretty).map_err(|e| format!("导出 JSON 清单失败: {}", e))?;

    Ok(BackupSummary {
        file_path: dest_path.to_string_lossy().into_owned(),
        categories_count: payload.categories.len(),
        software_count: payload.software.len(),
        icons_count: 0,
    })
}

pub fn import_library_json(
    src_path: &Path,
    db: &DbState,
    icons_dir: &Path,
) -> Result<usize, String> {
    let raw = std::fs::read_to_string(src_path).map_err(|e| format!("读取 JSON 清单失败: {}", e))?;
    let mut payload: JsonExportPayload =
        serde_json::from_str(&raw).map_err(|e| format!("JSON 清单格式无效: {}", e))?;

    for item in &mut payload.software {
        let icon_exists = item
            .icon_path
            .as_deref()
            .map(|p| !p.is_empty() && Path::new(p).is_file())
            .unwrap_or(false);
        if !icon_exists && Path::new(&item.exe_path).is_file() {
            item.icon_path = icon::extract_and_cache_icon(icons_dir, &item.exe_path);
        }
    }

    db.merge_imported_library(&payload.categories, &payload.software)
        .map_err(|e| format!("导入 JSON 清单失败: {}", e))
}

pub fn analyze_missing_paths(db: &DbState) -> Result<MissingPathAnalysis, String> {
    let software = db.get_all_software().map_err(|e| e.to_string())?;
    let missing: Vec<&Software> = software
        .iter()
        .filter(|s| !Path::new(&s.exe_path).exists())
        .collect();

    if missing.is_empty() {
        return Ok(MissingPathAnalysis {
            missing_count: 0,
            suggestions: Vec::new(),
        });
    }

    // Group missing software by old drive root (e.g., "E:\")
    let mut by_drive: HashMap<String, Vec<&str>> = HashMap::new();
    for item in &missing {
        let bytes = item.exe_path.as_bytes();
        if bytes.len() >= 3 && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/') {
            let drive_prefix = format!("{}:\\", (bytes[0] as char).to_ascii_uppercase());
            by_drive
                .entry(drive_prefix)
                .or_default()
                .push(&item.exe_path[3..]);
        }
    }

    // Probe currently mounted drive roots A:\ .. Z:\ for matching relative paths
    let mounted_drives: Vec<char> = (b'C'..=b'Z')
        .map(|b| b as char)
        .filter(|&letter| PathBuf::from(format!("{}:\\", letter)).is_dir())
        .collect();

    let mut suggestions = Vec::new();
    for (old_prefix, rel_paths) in &by_drive {
        let old_letter = old_prefix.chars().next().unwrap_or(' ');
        for &candidate_letter in &mounted_drives {
            if candidate_letter.eq_ignore_ascii_case(&old_letter) {
                continue;
            }
            let new_prefix = format!("{}:\\", candidate_letter);
            let matched = rel_paths
                .iter()
                .filter(|rel| Path::new(&format!("{}{}", new_prefix, rel)).is_file())
                .count();
            if matched > 0 {
                suggestions.push(PathRepairSuggestion {
                    old_prefix: old_prefix.clone(),
                    new_prefix,
                    match_count: matched,
                });
            }
        }
    }

    suggestions.sort_by(|a, b| b.match_count.cmp(&a.match_count));

    Ok(MissingPathAnalysis {
        missing_count: missing.len(),
        suggestions,
    })
}

pub fn compute_storage_stats(
    db: &DbState,
    db_path: &Path,
    icons_dir: &Path,
) -> Result<StorageStats, String> {
    let software = db.get_all_software().map_err(|e| e.to_string())?;
    let missing_paths_count = software.iter().filter(|s| s.is_missing).count();

    let mut db_size_bytes = std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
    let wal_path = PathBuf::from(format!("{}-wal", db_path.to_string_lossy()));
    if let Ok(m) = std::fs::metadata(&wal_path) {
        db_size_bytes += m.len();
    }

    let referenced: HashSet<String> = software
        .iter()
        .filter_map(|s| s.icon_path.as_deref())
        .map(|p| p.replace('/', "\\").to_lowercase())
        .collect();

    let mut icons_count = 0usize;
    let mut icons_size_bytes = 0u64;
    let mut orphan_icons_count = 0usize;
    let mut orphan_icons_bytes = 0u64;

    if let Ok(entries) = std::fs::read_dir(icons_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                icons_count += 1;
                icons_size_bytes += sz;
                let norm = p.to_string_lossy().replace('/', "\\").to_lowercase();
                if !referenced.contains(&norm) {
                    orphan_icons_count += 1;
                    orphan_icons_bytes += sz;
                }
            }
        }
    }

    Ok(StorageStats {
        db_size_bytes,
        icons_count,
        icons_size_bytes,
        orphan_icons_count,
        orphan_icons_bytes,
        missing_paths_count,
    })
}

pub fn cleanup_orphan_icons(db: &DbState, icons_dir: &Path) -> Result<CleanupResult, String> {
    let software = db.get_all_software().map_err(|e| e.to_string())?;
    let referenced: HashSet<String> = software
        .iter()
        .filter_map(|s| s.icon_path.as_deref())
        .map(|p| p.replace('/', "\\").to_lowercase())
        .collect();

    let mut removed_count = 0usize;
    let mut freed_bytes = 0u64;

    if let Ok(entries) = std::fs::read_dir(icons_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let norm = p.to_string_lossy().replace('/', "\\").to_lowercase();
                if !referenced.contains(&norm) {
                    let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    if std::fs::remove_file(&p).is_ok() {
                        removed_count += 1;
                        freed_bytes += sz;
                    }
                }
            }
        }
    }

    Ok(CleanupResult {
        removed_count,
        freed_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrip_phbackup_export_and_restore() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("phbackup_test_{}", nanos));
        let icons_a = dir.join("icons_a");
        let icons_b = dir.join("icons_b");
        std::fs::create_dir_all(&icons_a).unwrap();
        std::fs::create_dir_all(&icons_b).unwrap();

        let icon_file = icons_a.join("demo.png");
        std::fs::write(&icon_file, b"fake_png_bytes").unwrap();

        let db_a = DbState::new(dir.join("a.db")).unwrap();
        let cat = db_a
            .add_category(Category {
                id: 0,
                name: "Dev".into(),
                icon: Some("Code".into()),
                color: Some("#6864f5".into()),
                sort_order: 2,
                is_system: false,
                created_at: String::new(),
                updated_at: String::new(),
            })
            .unwrap();

        db_a.add_software(Software {
            id: 0,
            root_id: None,
            name: "CodePortable".into(),
            exe_path: "D:\\Tools\\Code.exe".into(),
            relative_path: None,
            description: Some("Editor".into()),
            arguments: None,
            working_directory: None,
            icon_path: Some(icon_file.to_string_lossy().into_owned()),
            category_id: cat.id,
            is_favorite: true,
            launch_count: 7,
            last_launched_at: None,
            sort_order: 1,
            run_as_admin: false,
            single_instance: true,
            tags: Some("ide".into()),
            linked_software_ids: None,
            created_at: String::new(),
            updated_at: String::new(),
            is_missing: false,
            is_running: false,
            category_name: String::new(),
        })
        .unwrap();

        let mut cfg = UserSettings::default();
        cfg.accent_color = "#10b981".into();

        let backup_path = dir.join("snapshot.phbackup");
        let exported = export_phbackup(&backup_path, &db_a, &icons_a, cfg.clone()).unwrap();
        assert_eq!(exported.software_count, 1);
        assert_eq!(exported.icons_count, 1);

        let db_b_path = dir.join("b.db");
        let db_b = DbState::new(db_b_path.clone()).unwrap();
        let (restored_sum, restored_cfg) =
            restore_phbackup(&backup_path, &db_b, &db_b_path, &icons_b, UserSettings::default())
                .unwrap();

        assert_eq!(restored_sum.software_count, 1);
        assert_eq!(restored_cfg.accent_color, "#10b981");
        assert!(icons_b.join("demo.png").is_file());

        let apps_b = db_b.get_all_software().unwrap();
        assert_eq!(apps_b.len(), 1);
        assert_eq!(apps_b[0].name, "CodePortable");
        assert_eq!(apps_b[0].category_name, "Dev");
        assert!(apps_b[0]
            .icon_path
            .as_deref()
            .unwrap()
            .contains("icons_b"));

        drop(db_a);
        drop(db_b);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
