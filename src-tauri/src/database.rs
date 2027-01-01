use std::path::{Path, PathBuf};
use std::sync::Mutex;
use chrono::Utc;
use rusqlite::{params, Connection, Result};
use crate::models::{Category, Software, SoftwareScanCandidate};

pub struct DbState {
    pub conn: Mutex<Connection>,
}

impl DbState {
    pub fn new(db_path: PathBuf) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }

        let conn = Connection::open(&db_path)?;
        let state = Self {
            conn: Mutex::new(conn),
        };

        state.migrate()?;
        Ok(state)
    }

    pub fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        // 1. Enable WAL mode and foreign keys
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;

        // 2. SchemaVersion Table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS SchemaVersion (
                Version INTEGER PRIMARY KEY,
                AppliedAt TEXT NOT NULL
            );",
            [],
        )?;

        let current_version: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(Version), 0) FROM SchemaVersion;",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        if current_version < 1 {
            self.apply_v1(&conn)?;
        }
        if current_version < 2 {
            self.apply_v2(&conn)?;
        }
        if current_version < 3 {
            self.apply_v3(&conn)?;
        }

        Ok(())
    }

    fn apply_v1(&self, conn: &Connection) -> Result<()> {
        let tx = conn.unchecked_transaction()?;

        tx.execute(
            "CREATE TABLE IF NOT EXISTS RootDirectory (
                Id INTEGER PRIMARY KEY AUTOINCREMENT,
                Name TEXT NOT NULL,
                Path TEXT NOT NULL,
                IsAvailable INTEGER NOT NULL DEFAULT 1,
                CreatedAt TEXT NOT NULL
            );",
            [],
        )?;

        tx.execute(
            "CREATE TABLE IF NOT EXISTS Category (
                Id INTEGER PRIMARY KEY AUTOINCREMENT,
                Name TEXT NOT NULL,
                Icon TEXT,
                Color TEXT,
                SortOrder INTEGER NOT NULL DEFAULT 0,
                IsSystem INTEGER NOT NULL DEFAULT 0,
                CreatedAt TEXT NOT NULL,
                UpdatedAt TEXT NOT NULL
            );",
            [],
        )?;

        tx.execute(
            "CREATE TABLE IF NOT EXISTS Software (
                Id INTEGER PRIMARY KEY AUTOINCREMENT,
                RootId INTEGER,
                Name TEXT NOT NULL,
                ExePath TEXT NOT NULL,
                RelativePath TEXT,
                Description TEXT,
                Arguments TEXT,
                WorkingDirectory TEXT,
                IconPath TEXT,
                CategoryId INTEGER NOT NULL,
                IsFavorite INTEGER NOT NULL DEFAULT 0,
                LaunchCount INTEGER NOT NULL DEFAULT 0,
                LastLaunchedAt TEXT,
                SortOrder INTEGER NOT NULL DEFAULT 0,
                RunAsAdmin INTEGER NOT NULL DEFAULT 0,
                SingleInstance INTEGER NOT NULL DEFAULT 1,
                Tags TEXT,
                CreatedAt TEXT NOT NULL,
                UpdatedAt TEXT NOT NULL,
                FOREIGN KEY (CategoryId) REFERENCES Category(Id) ON DELETE RESTRICT,
                FOREIGN KEY (RootId) REFERENCES RootDirectory(Id) ON DELETE SET NULL
            );",
            [],
        )?;

        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_software_name ON Software(Name);
             CREATE INDEX IF NOT EXISTS idx_software_categoryid ON Software(CategoryId);
             CREATE INDEX IF NOT EXISTS idx_software_sortorder ON Software(SortOrder);
             CREATE INDEX IF NOT EXISTS idx_software_lastlaunchedat ON Software(LastLaunchedAt);
             CREATE INDEX IF NOT EXISTS idx_software_isfavorite ON Software(IsFavorite);",
        )?;

        let category_count: i64 = tx
            .query_row("SELECT COUNT(*) FROM Category;", [], |r| r.get(0))
            .unwrap_or(0);

        if category_count == 0 {
            let now = Utc::now().to_rfc3339();
            tx.execute(
                "INSERT INTO Category (Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7);",
                params!["其他", "Apps24", "#6B7280", 1, 1, now, now],
            )?;
        }

        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO SchemaVersion (Version, AppliedAt) VALUES (1, ?1);",
            params![now],
        )?;

        tx.commit()?;
        Ok(())
    }

    fn apply_v2(&self, conn: &Connection) -> Result<()> {
        let tx = conn.unchecked_transaction()?;

        let has_other: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM Category WHERE Name = '其他';",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let now = Utc::now().to_rfc3339();
        if has_other == 0 {
            tx.execute(
                "INSERT INTO Category (Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt)
                 VALUES ('其他', 'Apps24', '#6B7280', 1, 1, ?1, ?2);",
                params![now, now],
            )?;
        }

        tx.execute_batch(
            "DELETE FROM Category
             WHERE IsSystem = 1
               AND Name IN ('开发工具', '系统工具', '网络工具', '办公工具', '图形图像', '多媒体', '文件管理', '安全工具')
               AND Id NOT IN (SELECT DISTINCT CategoryId FROM Software WHERE CategoryId IS NOT NULL);",
        )?;

        tx.execute(
            "INSERT INTO SchemaVersion (Version, AppliedAt) VALUES (2, ?1);",
            params![now],
        )?;

        tx.commit()?;
        Ok(())
    }

    fn apply_v3(&self, conn: &Connection) -> Result<()> {
        let tx = conn.unchecked_transaction()?;

        let has_column: bool = {
            let mut stmt = tx.prepare("PRAGMA table_info(Software);")?;
            let col_names = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let found = col_names
                .flatten()
                .any(|col| col.eq_ignore_ascii_case("LinkedSoftwareIds"));
            found
        };

        if !has_column {
            tx.execute("ALTER TABLE Software ADD COLUMN LinkedSoftwareIds TEXT;", [])?;
        }

        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO SchemaVersion (Version, AppliedAt) VALUES (3, ?1);",
            params![now],
        )?;

        tx.commit()?;
        Ok(())
    }

    fn lookup_category_name(conn: &Connection, category_id: i64) -> String {
        conn.query_row(
            "SELECT Name FROM Category WHERE Id = ?1;",
            params![category_id],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| "其他".to_string())
    }

    pub fn get_categories(&self) -> Result<Vec<Category>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT Id, Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt
             FROM Category
             ORDER BY SortOrder ASC, Id ASC;",
        )?;

        let iter = stmt.query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                icon: row.get(2)?,
                color: row.get(3)?,
                sort_order: row.get(4)?,
                is_system: row.get::<_, i64>(5)? != 0,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })?;

        let mut list = Vec::new();
        for item in iter {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn get_all_software(&self) -> Result<Vec<Software>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.Id, s.RootId, s.Name, s.ExePath, s.RelativePath, s.Description,
                    s.Arguments, s.WorkingDirectory, s.IconPath, s.CategoryId, s.IsFavorite,
                    s.LaunchCount, s.LastLaunchedAt, s.SortOrder, s.RunAsAdmin, s.SingleInstance,
                    s.Tags, s.LinkedSoftwareIds, s.CreatedAt, s.UpdatedAt,
                    COALESCE(c.Name, '其他') as CategoryName
             FROM Software s
             LEFT JOIN Category c ON s.CategoryId = c.Id
             ORDER BY s.SortOrder ASC, s.Id ASC;",
        )?;

        let iter = stmt.query_map([], |row| {
            let exe_path: String = row.get(3)?;
            let is_missing = !Path::new(&exe_path).exists();

            Ok(Software {
                id: row.get(0)?,
                root_id: row.get(1)?,
                name: row.get(2)?,
                exe_path,
                relative_path: row.get(4)?,
                description: row.get(5)?,
                arguments: row.get(6)?,
                working_directory: row.get(7)?,
                icon_path: row.get(8)?,
                category_id: row.get(9)?,
                is_favorite: row.get::<_, i64>(10)? != 0,
                launch_count: row.get(11)?,
                last_launched_at: row.get(12)?,
                sort_order: row.get(13)?,
                run_as_admin: row.get::<_, i64>(14)? != 0,
                single_instance: row.get::<_, i64>(15)? != 0,
                tags: row.get(16)?,
                linked_software_ids: row.get(17)?,
                created_at: row.get(18)?,
                updated_at: row.get(19)?,
                is_missing,
                is_running: false,
                category_name: row.get(20)?,
            })
        })?;

        let mut list = Vec::new();
        for item in iter {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn get_software_missing_icons(&self) -> Result<Vec<(i64, String)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT Id, ExePath, IconPath FROM Software;")?;
        let iter = stmt.query_map([], |row| {
            let id: i64 = row.get(0)?;
            let exe_path: String = row.get(1)?;
            let icon_path: Option<String> = row.get(2)?;
            Ok((id, exe_path, icon_path))
        })?;

        let mut missing = Vec::new();
        for entry in iter.flatten() {
            let (id, exe_path, icon_path) = entry;
            if !Path::new(&exe_path).exists() {
                continue;
            }
            let needs_icon = match icon_path {
                None => true,
                Some(ref p) if p.trim().is_empty() => true,
                Some(ref p) => !Path::new(p).exists(),
            };
            if needs_icon {
                missing.push((id, exe_path));
            }
        }
        Ok(missing)
    }

    pub fn get_software_exe_pairs(&self) -> Result<Vec<(i64, String)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT Id, ExePath FROM Software;")?;
        let iter = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        let mut pairs = Vec::new();
        for item in iter {
            pairs.push(item?);
        }
        Ok(pairs)
    }

    pub fn update_software_icon_path(&self, id: i64, icon_path: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE Software SET IconPath = ?1, UpdatedAt = ?2 WHERE Id = ?3;",
            params![icon_path, now, id],
        )?;
        Ok(())
    }

    /// Rewrites software icon paths to `icons_dir/<filename>` when the migrated icon file exists
    /// under the active icons directory (e.g. after migrating legacy data/ to C: AppData).
    pub fn rebase_icons_dir(&self, icons_dir: &Path) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let rows: Vec<(i64, String)> = {
            let mut stmt = conn.prepare(
                "SELECT Id, IconPath FROM Software WHERE IconPath IS NOT NULL AND TRIM(IconPath) != '';",
            )?;
            let iter = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
            let mut out = Vec::new();
            for item in iter {
                out.push(item?);
            }
            out
        };

        let target_norm = icons_dir
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        let now = Utc::now().to_rfc3339();
        let mut updated = 0usize;

        for (id, raw_icon) in rows {
            let p = Path::new(&raw_icon);
            let parent_norm = p
                .parent()
                .map(|d| {
                    d.to_string_lossy()
                        .replace('/', "\\")
                        .trim_end_matches('\\')
                        .to_ascii_lowercase()
                })
                .unwrap_or_default();
            if parent_norm == target_norm && p.is_file() {
                continue;
            }
            if let Some(file_name) = p.file_name() {
                let candidate = icons_dir.join(file_name);
                if candidate.is_file() {
                    let next_path = candidate.to_string_lossy().into_owned();
                    if next_path != raw_icon {
                        conn.execute(
                            "UPDATE Software SET IconPath = ?1, UpdatedAt = ?2 WHERE Id = ?3;",
                            params![next_path, now, id],
                        )?;
                        updated += 1;
                    }
                }
            }
        }
        Ok(updated)
    }

    pub fn toggle_favorite(&self, id: i64) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let current: i64 = conn.query_row(
            "SELECT IsFavorite FROM Software WHERE Id = ?1;",
            params![id],
            |r| r.get(0),
        )?;

        let next = if current == 0 { 1 } else { 0 };
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE Software SET IsFavorite = ?1, UpdatedAt = ?2 WHERE Id = ?3;",
            params![next, now, id],
        )?;

        Ok(next == 1)
    }

    pub fn record_launch(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE Software
             SET LaunchCount = LaunchCount + 1, LastLaunchedAt = ?1, UpdatedAt = ?1
             WHERE Id = ?2;",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn delete_software(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM Software WHERE Id = ?1;", params![id])?;
        Ok(())
    }

    pub fn add_software(&self, mut software: Software) -> Result<Software> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        software.created_at = now.clone();
        software.updated_at = now.clone();

        conn.execute(
            "INSERT INTO Software (
                RootId, Name, ExePath, RelativePath, Description, Arguments,
                WorkingDirectory, IconPath, CategoryId, IsFavorite, LaunchCount,
                LastLaunchedAt, SortOrder, RunAsAdmin, SingleInstance, Tags,
                LinkedSoftwareIds, CreatedAt, UpdatedAt
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19
            );",
            params![
                software.root_id,
                software.name,
                software.exe_path,
                software.relative_path,
                software.description,
                software.arguments,
                software.working_directory,
                software.icon_path,
                software.category_id,
                if software.is_favorite { 1 } else { 0 },
                software.launch_count,
                software.last_launched_at,
                software.sort_order,
                if software.run_as_admin { 1 } else { 0 },
                if software.single_instance { 1 } else { 0 },
                software.tags,
                software.linked_software_ids,
                software.created_at,
                software.updated_at,
            ],
        )?;

        software.id = conn.last_insert_rowid();
        software.category_name = Self::lookup_category_name(&conn, software.category_id);
        software.is_missing = !Path::new(&software.exe_path).exists();
        Ok(software)
    }

    pub fn update_software(&self, mut software: Software) -> Result<Software> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        software.updated_at = now.clone();

        conn.execute(
            "UPDATE Software SET
                RootId = ?1, Name = ?2, ExePath = ?3, RelativePath = ?4,
                Description = ?5, Arguments = ?6, WorkingDirectory = ?7,
                IconPath = ?8, CategoryId = ?9, IsFavorite = ?10,
                SortOrder = ?11, RunAsAdmin = ?12, SingleInstance = ?13,
                Tags = ?14, LinkedSoftwareIds = ?15, UpdatedAt = ?16
             WHERE Id = ?17;",
            params![
                software.root_id,
                software.name,
                software.exe_path,
                software.relative_path,
                software.description,
                software.arguments,
                software.working_directory,
                software.icon_path,
                software.category_id,
                if software.is_favorite { 1 } else { 0 },
                software.sort_order,
                if software.run_as_admin { 1 } else { 0 },
                if software.single_instance { 1 } else { 0 },
                software.tags,
                software.linked_software_ids,
                software.updated_at,
                software.id,
            ],
        )?;

        software.category_name = Self::lookup_category_name(&conn, software.category_id);
        software.is_missing = !Path::new(&software.exe_path).exists();
        Ok(software)
    }

    pub fn add_category(&self, mut category: Category) -> Result<Category> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        category.created_at = now.clone();
        category.updated_at = now.clone();

        conn.execute(
            "INSERT INTO Category (Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7);",
            params![
                category.name,
                category.icon,
                category.color,
                category.sort_order,
                if category.is_system { 1 } else { 0 },
                category.created_at,
                category.updated_at,
            ],
        )?;

        category.id = conn.last_insert_rowid();
        Ok(category)
    }

    pub fn update_category(&self, mut category: Category) -> Result<Category> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        category.updated_at = now;

        conn.execute(
            "UPDATE Category
             SET Name = ?1, Icon = ?2, Color = ?3, SortOrder = ?4, UpdatedAt = ?5
             WHERE Id = ?6;",
            params![
                category.name,
                category.icon,
                category.color,
                category.sort_order,
                category.updated_at,
                category.id,
            ],
        )?;
        Ok(category)
    }

    pub fn update_software_sort_orders(&self, ordered_ids: &[i64]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();
        for (idx, id) in ordered_ids.iter().enumerate() {
            tx.execute(
                "UPDATE Software SET SortOrder = ?1, UpdatedAt = ?2 WHERE Id = ?3;",
                params![(idx + 1) as i64, now, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_category_sort_orders(&self, ordered_ids: &[i64]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();
        for (idx, id) in ordered_ids.iter().enumerate() {
            tx.execute(
                "UPDATE Category SET SortOrder = ?1, UpdatedAt = ?2 WHERE Id = ?3;",
                params![(idx + 1) as i64, now, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn batch_replace_path_prefix(&self, old_prefix: &str, new_prefix: &str) -> Result<usize> {
        let old_norm = old_prefix.trim().replace('/', "\\");
        let new_norm = new_prefix.trim().replace('/', "\\");
        if old_norm.is_empty() || new_norm.is_empty() || old_norm.eq_ignore_ascii_case(&new_norm) {
            return Ok(0);
        }

        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let rows: Vec<(i64, String, Option<String>)> = {
            let mut stmt = tx.prepare("SELECT Id, ExePath, WorkingDirectory FROM Software;")?;
            let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            mapped.flatten().collect()
        };

        let old_low = old_norm.to_lowercase();
        let now = Utc::now().to_rfc3339();
        let mut updated_count = 0usize;

        for (id, exe_path, working_dir) in rows {
            let exe_norm = exe_path.replace('/', "\\");
            if exe_norm.to_lowercase().starts_with(&old_low) {
                let suffix = &exe_norm[old_norm.len()..];
                let replaced_exe = if new_norm.ends_with('\\') && suffix.starts_with('\\') {
                    format!("{}{}", new_norm, &suffix[1..])
                } else {
                    format!("{}{}", new_norm, suffix)
                };

                let replaced_wd = working_dir.map(|wd| {
                    let wd_norm = wd.replace('/', "\\");
                    if wd_norm.to_lowercase().starts_with(&old_low) {
                        let wd_suffix = &wd_norm[old_norm.len()..];
                        if new_norm.ends_with('\\') && wd_suffix.starts_with('\\') {
                            format!("{}{}", new_norm, &wd_suffix[1..])
                        } else {
                            format!("{}{}", new_norm, wd_suffix)
                        }
                    } else {
                        wd
                    }
                });

                tx.execute(
                    "UPDATE Software SET ExePath = ?1, WorkingDirectory = ?2, UpdatedAt = ?3 WHERE Id = ?4;",
                    params![replaced_exe, replaced_wd, now, id],
                )?;
                updated_count += 1;
            }
        }

        tx.commit()?;
        Ok(updated_count)
    }

    pub fn replace_library_from_backup(
        &self,
        categories: &[Category],
        software: &[Software],
    ) -> Result<()> {
        use std::collections::HashMap;

        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();

        tx.execute("DELETE FROM Software;", [])?;
        tx.execute("DELETE FROM Category;", [])?;

        let mut cat_id_map: HashMap<i64, i64> = HashMap::new();
        let mut system_fallback_id: Option<i64> = None;

        for cat in categories {
            tx.execute(
                "INSERT INTO Category (Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7);",
                params![
                    cat.name,
                    cat.icon,
                    cat.color,
                    cat.sort_order,
                    if cat.is_system { 1 } else { 0 },
                    if cat.created_at.is_empty() { &now } else { &cat.created_at },
                    if cat.updated_at.is_empty() { &now } else { &cat.updated_at },
                ],
            )?;
            let new_id = tx.last_insert_rowid();
            cat_id_map.insert(cat.id, new_id);
            if cat.is_system && system_fallback_id.is_none() {
                system_fallback_id = Some(new_id);
            }
        }

        let fallback_id = match system_fallback_id {
            Some(id) => id,
            None => {
                tx.execute(
                    "INSERT INTO Category (Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt)
                     VALUES ('其他', 'Apps24', '#6B7280', 99, 1, ?1, ?1);",
                    params![now],
                )?;
                tx.last_insert_rowid()
            }
        };

        for s in software {
            let mapped_cat = cat_id_map.get(&s.category_id).copied().unwrap_or(fallback_id);
            tx.execute(
                "INSERT INTO Software (
                    RootId, Name, ExePath, RelativePath, Description, Arguments,
                    WorkingDirectory, IconPath, CategoryId, IsFavorite, LaunchCount,
                    LastLaunchedAt, SortOrder, RunAsAdmin, SingleInstance, Tags,
                    LinkedSoftwareIds, CreatedAt, UpdatedAt
                ) VALUES (
                    NULL, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18
                );",
                params![
                    s.name,
                    s.exe_path,
                    s.relative_path,
                    s.description,
                    s.arguments,
                    s.working_directory,
                    s.icon_path,
                    mapped_cat,
                    if s.is_favorite { 1 } else { 0 },
                    s.launch_count,
                    s.last_launched_at,
                    s.sort_order,
                    if s.run_as_admin { 1 } else { 0 },
                    if s.single_instance { 1 } else { 0 },
                    s.tags,
                    s.linked_software_ids,
                    if s.created_at.is_empty() { &now } else { &s.created_at },
                    if s.updated_at.is_empty() { &now } else { &s.updated_at },
                ],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn merge_imported_library(
        &self,
        categories: &[Category],
        software: &[Software],
    ) -> Result<usize> {
        use std::collections::HashMap;

        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();

        let existing_cats: Vec<(i64, String)> = {
            let mut stmt = tx.prepare("SELECT Id, Name FROM Category;")?;
            let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            mapped.flatten().collect()
        };

        let mut by_name: HashMap<String, i64> = existing_cats
            .iter()
            .map(|(id, name)| (name.trim().to_lowercase(), *id))
            .collect();
        let fallback_id = existing_cats.first().map(|c| c.0).unwrap_or(1);

        let mut old_to_new_cat: HashMap<i64, i64> = HashMap::new();
        for cat in categories {
            let key = cat.name.trim().to_lowercase();
            if let Some(&existing_id) = by_name.get(&key) {
                old_to_new_cat.insert(cat.id, existing_id);
            } else {
                tx.execute(
                    "INSERT INTO Category (Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt)
                     VALUES (?1, ?2, ?3, ?4, 0, ?5, ?5);",
                    params![cat.name, cat.icon, cat.color, cat.sort_order, now],
                )?;
                let new_id = tx.last_insert_rowid();
                by_name.insert(key, new_id);
                old_to_new_cat.insert(cat.id, new_id);
            }
        }

        let mut inserted = 0usize;
        for s in software {
            let exists: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM Software WHERE LOWER(ExePath) = LOWER(?1);",
                    params![s.exe_path],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if exists == 0 {
                let target_cat = old_to_new_cat
                    .get(&s.category_id)
                    .copied()
                    .unwrap_or(fallback_id);
                tx.execute(
                    "INSERT INTO Software (
                        RootId, Name, ExePath, RelativePath, Description, Arguments,
                        WorkingDirectory, IconPath, CategoryId, IsFavorite, LaunchCount,
                        LastLaunchedAt, SortOrder, RunAsAdmin, SingleInstance, Tags,
                        LinkedSoftwareIds, CreatedAt, UpdatedAt
                    ) VALUES (
                        NULL, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17
                    );",
                    params![
                        s.name,
                        s.exe_path,
                        s.relative_path,
                        s.description,
                        s.arguments,
                        s.working_directory,
                        s.icon_path,
                        target_cat,
                        if s.is_favorite { 1 } else { 0 },
                        s.launch_count,
                        s.last_launched_at,
                        s.sort_order,
                        if s.run_as_admin { 1 } else { 0 },
                        if s.single_instance { 1 } else { 0 },
                        s.tags,
                        s.linked_software_ids,
                        now,
                    ],
                )?;
                inserted += 1;
            }
        }

        tx.commit()?;
        Ok(inserted)
    }

    pub fn delete_category(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;

        let is_system: i64 = tx.query_row(
            "SELECT IsSystem FROM Category WHERE Id = ?1;",
            params![id],
            |r| r.get(0),
        )?;

        if is_system != 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }

        let fallback_cat_id: i64 = tx
            .query_row(
                "SELECT Id FROM Category WHERE Id != ?1 ORDER BY SortOrder ASC, Id ASC LIMIT 1;",
                params![id],
                |r| r.get(0),
            )
            .unwrap_or(1);

        tx.execute(
            "UPDATE Software SET CategoryId = ?1 WHERE CategoryId = ?2;",
            params![fallback_cat_id, id],
        )?;

        tx.execute("DELETE FROM Category WHERE Id = ?1;", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn batch_add_software(&self, candidates: Vec<SoftwareScanCandidate>) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();
        let mut count = 0;

        for c in candidates {
            let exists: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM Software WHERE LOWER(ExePath) = LOWER(?1);",
                    params![c.exe_path],
                    |r| r.get(0),
                )
                .unwrap_or(0);

            if exists == 0 {
                tx.execute(
                    "INSERT INTO Software (
                        RootId, Name, ExePath, RelativePath, Description, IconPath,
                        CategoryId, IsFavorite, LaunchCount, RunAsAdmin, SingleInstance,
                        CreatedAt, UpdatedAt
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, 0, 1, ?8, ?8);",
                    params![
                        c.root_id,
                        c.name,
                        c.exe_path,
                        c.relative_path,
                        c.description,
                        c.icon_path,
                        c.suggested_category_id,
                        now,
                    ],
                )?;
                count += 1;
            }
        }

        tx.commit()?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("portablehub_db_test_{}_{}", label, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_software(category_id: i64, exe_path: &str) -> Software {
        Software {
            id: 0,
            root_id: None,
            name: "TestApp".into(),
            exe_path: exe_path.into(),
            relative_path: Some("TestApp\\test.exe".into()),
            description: Some("Demo app".into()),
            arguments: Some("--flag \"a b\"".into()),
            working_directory: None,
            icon_path: None,
            category_id,
            is_favorite: false,
            launch_count: 0,
            last_launched_at: None,
            sort_order: 1,
            run_as_admin: false,
            single_instance: true,
            tags: Some("tag1".into()),
            linked_software_ids: Some("2,3".into()),
            created_at: String::new(),
            updated_at: String::new(),
            is_missing: false,
            is_running: false,
            category_name: String::new(),
        }
    }

    #[test]
    fn fresh_db_migration_is_idempotent() {
        let dir = temp_db_dir("idempotent");
        let db_path = dir.join("PortableHub.db");

        let db = DbState::new(db_path.clone()).unwrap();
        db.migrate().unwrap();

        let cats = db.get_categories().unwrap();
        assert_eq!(cats.len(), 1);
        assert_eq!(cats[0].name, "其他");
        assert!(cats[0].is_system);

        let version: i64 = db
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT MAX(Version) FROM SchemaVersion;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 3);

        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_existing_v1_database_without_data_loss() {
        let dir = temp_db_dir("v1_compat");
        let db_path = dir.join("PortableHub.db");

        // Create a simulated v1 database at schema version 1
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE SchemaVersion (Version INTEGER PRIMARY KEY, AppliedAt TEXT NOT NULL);
                 CREATE TABLE RootDirectory (Id INTEGER PRIMARY KEY AUTOINCREMENT, Name TEXT NOT NULL, Path TEXT NOT NULL, IsAvailable INTEGER NOT NULL DEFAULT 1, CreatedAt TEXT NOT NULL);
                 CREATE TABLE Category (Id INTEGER PRIMARY KEY AUTOINCREMENT, Name TEXT NOT NULL, Icon TEXT, Color TEXT, SortOrder INTEGER NOT NULL DEFAULT 0, IsSystem INTEGER NOT NULL DEFAULT 0, CreatedAt TEXT NOT NULL, UpdatedAt TEXT NOT NULL);
                 CREATE TABLE Software (Id INTEGER PRIMARY KEY AUTOINCREMENT, RootId INTEGER, Name TEXT NOT NULL, ExePath TEXT NOT NULL, RelativePath TEXT, Description TEXT, Arguments TEXT, WorkingDirectory TEXT, IconPath TEXT, CategoryId INTEGER NOT NULL, IsFavorite INTEGER NOT NULL DEFAULT 0, LaunchCount INTEGER NOT NULL DEFAULT 0, LastLaunchedAt TEXT, SortOrder INTEGER NOT NULL DEFAULT 0, RunAsAdmin INTEGER NOT NULL DEFAULT 0, SingleInstance INTEGER NOT NULL DEFAULT 1, Tags TEXT, CreatedAt TEXT NOT NULL, UpdatedAt TEXT NOT NULL);
                 INSERT INTO SchemaVersion VALUES (1, '2026-01-01T00:00:00Z');
                 INSERT INTO Category (Name, Icon, Color, SortOrder, IsSystem, CreatedAt, UpdatedAt) VALUES ('CustomDev', 'Code', '#0078D4', 1, 0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
                 INSERT INTO Software (Name, ExePath, CategoryId, CreatedAt, UpdatedAt) VALUES ('OldApp', 'C:\\Missing\\old.exe', 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');",
            )
            .unwrap();
        }

        let db = DbState::new(db_path).unwrap();
        let cats = db.get_categories().unwrap();
        assert!(cats.iter().any(|c| c.name == "CustomDev"));
        assert!(cats.iter().any(|c| c.name == "其他"));

        let apps = db.get_all_software().unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "OldApp");
        assert_eq!(apps[0].category_name, "CustomDev");
        assert!(apps[0].is_missing);

        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn add_update_batch_and_delete_category() {
        let dir = temp_db_dir("crud");
        let db = DbState::new(dir.join("PortableHub.db")).unwrap();

        let custom_cat = db
            .add_category(Category {
                id: 0,
                name: "Tools".into(),
                icon: Some("Wrench".into()),
                color: Some("#10B981".into()),
                sort_order: 2,
                is_system: false,
                created_at: String::new(),
                updated_at: String::new(),
            })
            .unwrap();

        let added = db
            .add_software(sample_software(custom_cat.id, "C:\\Apps\\Demo.exe"))
            .unwrap();
        assert_eq!(added.category_name, "Tools");
        assert!(added.is_missing);

        let mut edited = added.clone();
        edited.name = "UpdatedDemo".into();
        edited.relative_path = Some("New\\Demo.exe".into());
        edited.sort_order = 9;
        edited.linked_software_ids = Some("5".into());
        let updated = db.update_software(edited).unwrap();
        assert_eq!(updated.name, "UpdatedDemo");
        assert_eq!(updated.relative_path.as_deref(), Some("New\\Demo.exe"));
        assert_eq!(updated.sort_order, 9);
        assert_eq!(updated.linked_software_ids.as_deref(), Some("5"));

        // Case-insensitive dedup + persisting optional fields
        let inserted = db
            .batch_add_software(vec![
                SoftwareScanCandidate {
                    name: "Dup".into(),
                    exe_path: "c:\\apps\\demo.exe".into(),
                    relative_path: None,
                    root_id: None,
                    icon_path: None,
                    suggested_category_id: custom_cat.id,
                    description: None,
                    selected: true,
                },
                SoftwareScanCandidate {
                    name: "Fresh".into(),
                    exe_path: "C:\\Apps\\Fresh.exe".into(),
                    relative_path: Some("Apps\\Fresh.exe".into()),
                    root_id: None,
                    icon_path: Some("C:\\Icons\\fresh.png".into()),
                    suggested_category_id: custom_cat.id,
                    description: Some("Fresh desc".into()),
                    selected: true,
                },
            ])
            .unwrap();
        assert_eq!(inserted, 1);

        let all = db.get_all_software().unwrap();
        let fresh = all.iter().find(|s| s.name == "Fresh").unwrap();
        assert_eq!(fresh.relative_path.as_deref(), Some("Apps\\Fresh.exe"));
        assert_eq!(fresh.icon_path.as_deref(), Some("C:\\Icons\\fresh.png"));
        assert_eq!(fresh.description.as_deref(), Some("Fresh desc"));

        // System category cannot be deleted
        assert!(db.delete_category(1).is_err());

        // Deleting custom category reassigns its software to fallback
        db.delete_category(custom_cat.id).unwrap();
        let after = db.get_all_software().unwrap();
        assert!(after.iter().all(|s| s.category_id == 1));

        // Batch path prefix repair & sort order updates
        let repaired = db
            .batch_replace_path_prefix("C:\\Apps\\", "E:\\Portable\\")
            .unwrap();
        assert_eq!(repaired, 2);
        let after_repair = db.get_all_software().unwrap();
        assert!(after_repair
            .iter()
            .all(|s| s.exe_path.starts_with("E:\\Portable\\")));

        let reversed_ids: Vec<i64> = after_repair.iter().rev().map(|s| s.id).collect();
        db.update_software_sort_orders(&reversed_ids).unwrap();
        let reordered = db.get_all_software().unwrap();
        assert_eq!(reordered[0].id, reversed_ids[0]);

        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rebases_migrated_icon_paths_into_active_icons_dir() {
        let dir = temp_db_dir("rebase_icons");
        let db_path = dir.join("PortableHub.db");
        let new_icons_dir = dir.join("icons");
        std::fs::create_dir_all(&new_icons_dir).unwrap();
        let migrated_icon = new_icons_dir.join("abcd1234.png");
        std::fs::write(&migrated_icon, b"png").unwrap();

        let db = DbState::new(db_path).unwrap();
        let mut sw = sample_software(1, "C:\\Apps\\Rebase.exe");
        sw.name = "RebaseApp".into();
        sw.icon_path = Some("D:\\OldPortable\\data\\icons\\abcd1234.png".into());
        let added = db.add_software(sw).unwrap();

        let updated = db.rebase_icons_dir(&new_icons_dir).unwrap();
        assert_eq!(updated, 1);

        let all = db.get_all_software().unwrap();
        let found = all.iter().find(|s| s.id == added.id).unwrap();
        assert_eq!(
            found.icon_path.as_deref(),
            Some(migrated_icon.to_string_lossy().as_ref())
        );

        // Running a second time is a no-op
        assert_eq!(db.rebase_icons_dir(&new_icons_dir).unwrap(), 0);

        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
