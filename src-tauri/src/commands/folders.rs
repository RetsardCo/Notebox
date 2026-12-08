use crate::commands::notes::AppState;
use crate::db::Database;
use crate::models::{Folder, SmartFolder};
use std::fs;
use tauri::State;
use uuid::Uuid;

fn sanitize_folder_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Folder name cannot be empty".to_string());
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        return Err("Invalid folder name".to_string());
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control())
    {
        return Err("Folder name contains invalid characters".to_string());
    }
    if trimmed.ends_with('.') {
        return Err("Folder name cannot end with a period".to_string());
    }
    let upper = trimmed.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    ) {
        return Err("Folder name is a reserved system name".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn get_folders_core(db: &Database) -> Result<Vec<Folder>, String> {
    let conn = db.try_lock()?;

    let mut stmt = conn.prepare(
        "SELECT f.id, f.name, f.parent_id, f.icon, f.sort_order, f.created_at,
                COALESCE(nc.cnt, 0) as note_count
         FROM folders f
         LEFT JOIN (
             SELECT folder_id, COUNT(*) AS cnt
             FROM notes
             WHERE is_trash = 0 AND folder_id IS NOT NULL
             GROUP BY folder_id
         ) nc ON nc.folder_id = f.id
         ORDER BY f.sort_order ASC, f.name COLLATE NOCASE ASC",
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |r| {
        Ok(Folder {
            id: r.get(0)?,
            name: r.get(1)?,
            parent_id: r.get(2)?,
            icon: r.get(3)?,
            sort_order: r.get(4)?,
            created_at: r.get(5)?,
            note_count: r.get::<_, i64>(6)? as usize,
        })
    }).map_err(|e| e.to_string())?;

    let mut folders = Vec::new();
    for r in rows {
        folders.push(r.map_err(|e| e.to_string())?);
    }

    Ok(folders)
}

#[tauri::command]
pub fn get_folders(state: State<'_, AppState>) -> Result<Vec<Folder>, String> {
    let db = state.require_db()?;
    get_folders_core(&db)
}

pub fn create_folder_core(
    db: &Database,
    name: String,
    parent_id: Option<String>,
    icon: Option<String>,
) -> Result<Folder, String> {
    let clean_name = sanitize_folder_name(&name)?;
    let id = Uuid::new_v4().to_string();
    let folder_icon = icon.unwrap_or_else(|| "📁".to_string());
    let conn = db.try_lock()?;

    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM folders WHERE LOWER(name) = LOWER(?1))",
            [&clean_name],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists {
        return Err(format!("A folder named '{}' already exists", clean_name));
    }

    let on_disk_dir = db.get_vault_path().join(&clean_name);
    fs::create_dir_all(&on_disk_dir)
        .map_err(|e| format!("Failed to create folder directory: {}", e))?;

    conn.execute(
        "INSERT INTO folders (id, name, parent_id, icon, sort_order) VALUES (?1, ?2, ?3, ?4, 0)",
        (&id, &clean_name, &parent_id, &folder_icon),
    ).map_err(|e| e.to_string())?;

    Ok(Folder {
        id,
        name: clean_name,
        parent_id,
        icon: folder_icon,
        sort_order: 0,
        note_count: 0,
        created_at: chrono::Local::now().to_rfc3339(),
    })
}

#[tauri::command]
pub fn create_folder(
    state: State<'_, AppState>,
    name: String,
    parent_id: Option<String>,
    icon: Option<String>,
) -> Result<Folder, String> {
    let db = state.require_db()?;
    create_folder_core(&db, name, parent_id, icon)
}

pub fn rename_folder_core(db: &Database, id: String, name: String) -> Result<(), String> {
    let clean_name = sanitize_folder_name(&name)?;
    let conn = db.try_lock()?;

    let old_name: String = conn
        .query_row("SELECT name FROM folders WHERE id = ?1", [&id], |r| r.get(0))
        .map_err(|e| format!("Folder not found: {}", e))?;

    let duplicate: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM folders WHERE LOWER(name) = LOWER(?1) AND id != ?2)",
            (&clean_name, &id),
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if duplicate {
        return Err(format!("A folder named '{}' already exists", clean_name));
    }

    if old_name != clean_name {
        let old_dir = db.get_vault_path().join(&old_name);
        let new_dir = db.get_vault_path().join(&clean_name);
        if old_dir.exists() {
            if !old_name.eq_ignore_ascii_case(&clean_name) && new_dir.exists() {
                return Err(format!("Target directory '{}' already exists on disk", clean_name));
            }
            fs::rename(&old_dir, &new_dir)
                .map_err(|e| format!("Failed to rename folder directory: {}", e))?;
        } else {
            fs::create_dir_all(&new_dir)
                .map_err(|e| format!("Failed to create folder directory: {}", e))?;
        }

        // Update note file paths in this folder
        let mut stmt = conn
            .prepare("SELECT id, file_path FROM notes WHERE folder_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([&id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;

        let mut note_rows = Vec::new();
        for r in rows {
            note_rows.push(r.map_err(|e| e.to_string())?);
        }

        for (nid, old_path) in note_rows {
            let filename = std::path::Path::new(&old_path)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("");
            if !filename.is_empty() {
                let new_path = format!("{}/{}", clean_name, filename);
                conn.execute("UPDATE notes SET file_path = ?1 WHERE id = ?2", (&new_path, &nid))
                    .map_err(|e| e.to_string())?;
            }
        }

        conn.execute(
            "UPDATE folders SET name = ?1 WHERE id = ?2",
            (&clean_name, &id),
        ).map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub fn rename_folder(state: State<'_, AppState>, id: String, name: String) -> Result<(), String> {
    let db = state.require_db()?;
    rename_folder_core(&db, id, name)
}

pub fn delete_folder_core(db: &Database, id: String) -> Result<(), String> {
    let conn = db.try_lock()?;

    let fname: String = conn
        .query_row("SELECT name FROM folders WHERE id = ?1", [&id], |r| r.get(0))
        .map_err(|e| format!("Folder not found: {}", e))?;

    // Move all notes in this folder to the root vault directory
    let mut stmt = conn
        .prepare("SELECT id, file_path FROM notes WHERE folder_id = ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([&id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?;

    let mut note_rows = Vec::new();
    for r in rows {
        note_rows.push(r.map_err(|e| e.to_string())?);
    }

    for (nid, old_path) in note_rows {
        let mut filename = std::path::Path::new(&old_path)
            .file_name()
            .and_then(|f| f.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{}.md", nid));

        let old_full = db.get_vault_path().join(&old_path);
        let mut new_full = db.get_vault_path().join(&filename);
        if old_full != new_full && new_full.exists() {
            filename = format!("{}.md", nid);
            new_full = db.get_vault_path().join(&filename);
        }

        if old_full.exists() && old_full != new_full {
            fs::rename(&old_full, &new_full)
                .map_err(|e| format!("Failed to move note out of folder: {}", e))?;
        }
        conn.execute(
            "UPDATE notes SET folder_id = NULL, file_path = ?1 WHERE id = ?2",
            (&filename, &nid),
        )
        .map_err(|e| e.to_string())?;
    }

    let other_same_name: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM folders WHERE LOWER(name) = LOWER(?1) AND id != ?2",
            (&fname, &id),
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    if other_same_name == 0 {
        let folder_dir = db.get_vault_path().join(&fname);
        if folder_dir.exists() {
            let is_empty = fs::read_dir(&folder_dir)
                .map_err(|e| format!("Failed to inspect folder directory: {}", e))?
                .next()
                .is_none();
            if is_empty {
                fs::remove_dir(&folder_dir)
                    .map_err(|e| format!("Failed to remove empty folder directory: {}", e))?;
            }
        }
    }

    conn.execute("UPDATE notes SET folder_id = NULL WHERE folder_id = ?1", [&id])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM folders WHERE id = ?1", [&id])
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub fn delete_folder(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.require_db()?;
    delete_folder_core(&db, id)
}

#[tauri::command]
pub fn get_smart_folders(state: State<'_, AppState>) -> Result<Vec<SmartFolder>, String> {
    let db = state.require_db()?;
    let conn = db.try_lock()?;
    let mut stmt = conn.prepare(
        "SELECT id, name, filter_type, filter_json, icon FROM smart_folders",
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |r| {
        Ok(SmartFolder {
            id: r.get(0)?,
            name: r.get(1)?,
            filter_type: r.get(2)?,
            filter_json: r.get(3)?,
            icon: r.get(4)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn create_smart_folder(
    state: State<'_, AppState>,
    name: String,
    filter_type: String,
    filter_json: String,
    icon: Option<String>,
) -> Result<SmartFolder, String> {
    let db = state.require_db()?;
    let id = Uuid::new_v4().to_string();
    let icon_str = icon.unwrap_or_else(|| "🔍".to_string());
    let conn = db.try_lock()?;

    conn.execute(
        "INSERT INTO smart_folders (id, name, filter_type, filter_json, icon) VALUES (?1, ?2, ?3, ?4, ?5)",
        (&id, &name, &filter_type, &filter_json, &icon_str),
    ).map_err(|e| e.to_string())?;

    Ok(SmartFolder {
        id,
        name,
        filter_type,
        filter_json,
        icon: icon_str,
    })
}

#[tauri::command]
pub fn delete_smart_folder(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.require_db()?;
    let conn = db.try_lock()?;
    conn.execute("DELETE FROM smart_folders WHERE id = ?1", [&id])
        .map_err(|e| e.to_string())?;
    Ok(())
}
