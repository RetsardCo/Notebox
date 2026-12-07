use crate::commands::notes::AppState;
use crate::db::Database;
use crate::models::SessionState;
use std::collections::HashSet;
use std::fs;
use tauri::State;

fn redact_locked_tabs(db: &Database, session: &mut SessionState) -> Result<(), String> {
    let locked_ids: HashSet<String> = {
        let conn = db.try_lock()?;
        let mut stmt = conn
            .prepare("SELECT id FROM notes WHERE locked = 1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut ids = HashSet::new();
        for row in rows {
            ids.insert(row.map_err(|e| e.to_string())?);
        }
        ids
    };

    for tab in &mut session.tabs {
        if let Some(ref note_id) = tab.note_id {
            if locked_ids.contains(note_id) {
                tab.content.clear();
                tab.is_dirty = false;
            }
        }
    }

    Ok(())
}

pub fn get_session_core(db: &Database) -> Result<Option<SessionState>, String> {
    let notebox_file = db.get_vault_path().join(".notebox").join("session.json");
    let legacy_file = db.get_vault_path().join(".noteflow").join("session.json");

    let path = if notebox_file.exists() {
        Some(notebox_file)
    } else if legacy_file.exists() {
        Some(legacy_file)
    } else {
        None
    };

    let Some(session_path) = path else {
        return Ok(None);
    };

    let content = fs::read_to_string(&session_path).map_err(|e| e.to_string())?;
    let mut session: SessionState = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    redact_locked_tabs(db, &mut session)?;
    Ok(Some(session))
}

pub fn save_session_core(db: &Database, mut session: SessionState) -> Result<(), String> {
    redact_locked_tabs(db, &mut session)?;

    let notebox_dir = db.get_vault_path().join(".notebox");
    fs::create_dir_all(&notebox_dir)
        .map_err(|e| format!("Failed to create .notebox directory: {}", e))?;
    let session_file = notebox_dir.join("session.json");
    let tmp_file = notebox_dir.join("session.json.tmp");

    let json = serde_json::to_string_pretty(&session).map_err(|e| e.to_string())?;

    // Atomic write
    fs::write(&tmp_file, json).map_err(|e| format!("Failed to write tmp session: {}", e))?;
    fs::rename(&tmp_file, &session_file)
        .map_err(|e| format!("Failed to replace session file: {}", e))?;

    Ok(())
}

#[tauri::command]
pub fn get_session(state: State<'_, AppState>) -> Result<Option<SessionState>, String> {
    get_session_core(&state.db)
}

#[tauri::command]
pub fn save_session(state: State<'_, AppState>, session: SessionState) -> Result<(), String> {
    save_session_core(&state.db, session)
}

#[tauri::command]
pub fn get_vault_path(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.db.get_vault_path().to_string_lossy().to_string())
}
