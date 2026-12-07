use crate::commands::folders::get_folders_core;
use crate::commands::notes::{get_notes_core_with_keys, read_note_core, AppState};
use crate::commands::tags::get_tags_core_with_keys;
use crate::db::Database;
use crate::models::{Folder, NoteDetail, NoteSummary, SessionState, Tag};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::{Arc, Mutex};
use tauri::State;

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapPayload {
    pub vault_path: String,
    pub folders: Vec<Folder>,
    pub tags: Vec<Tag>,
    pub session: Option<SessionState>,
    pub session_error: Option<String>,
    pub all_notes: Vec<NoteSummary>,
    pub trash_notes: Vec<NoteSummary>,
    pub initial_note: Option<NoteDetail>,
}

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

pub fn bootstrap_app_core(
    db: &Database,
    unlocked_keys: &Mutex<HashMap<String, String>>,
) -> Result<BootstrapPayload, String> {
    let vault_path = db.get_vault_path().to_string_lossy().to_string();

    let (session, session_error) = match get_session_core(db) {
        Ok(s) => (s, None),
        Err(e) => (None, Some(e)),
    };

    let sort_by = session.as_ref().and_then(|s| s.sort_by.clone());
    let folders = get_folders_core(db)?;
    let tags = get_tags_core_with_keys(db, Some(unlocked_keys))?;
    let all_notes = get_notes_core_with_keys(
        db,
        Some(unlocked_keys),
        None,
        None,
        Some("all".to_string()),
        sort_by.clone(),
    )?;
    let trash_notes = get_notes_core_with_keys(
        db,
        Some(unlocked_keys),
        None,
        None,
        Some("trash".to_string()),
        sort_by,
    )?;

    // If no restorable unlocked tab exists in session, pre-read the first unlocked visible note
    // so first-ever launch also completes in a single IPC without leaking locked notes.
    let existing_unlocked_ids: HashSet<&str> = all_notes
        .iter()
        .chain(trash_notes.iter())
        .filter(|n| !n.locked)
        .map(|n| n.id.as_str())
        .collect();

    let has_restorable_tab = session.as_ref().is_some_and(|s| {
        s.tabs.iter().any(|t| match t.note_id.as_deref() {
            None => true,
            Some(id) => existing_unlocked_ids.contains(id),
        })
    });

    let initial_note = if !has_restorable_tab {
        let candidate_id = match session.as_ref().map(|s| s.startup_view.as_str()) {
            Some("pinned") => all_notes
                .iter()
                .find(|n| n.pinned && !n.locked)
                .map(|n| n.id.clone()),
            _ => all_notes.iter().find(|n| !n.locked).map(|n| n.id.clone()),
        };
        candidate_id.and_then(|id| read_note_core(db, unlocked_keys, id).ok())
    } else {
        None
    };

    Ok(BootstrapPayload {
        vault_path,
        folders,
        tags,
        session,
        session_error,
        all_notes,
        trash_notes,
        initial_note,
    })
}

#[tauri::command]
pub async fn bootstrap_app(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let db = Arc::clone(&state.db);
    let unlocked_keys = Arc::clone(&state.unlocked_keys);
    tauri::async_runtime::spawn_blocking(move || bootstrap_app_core(&db, &unlocked_keys))
        .await
        .map_err(|e| format!("Failed to join bootstrap_app task: {}", e))?
}

#[tauri::command]
pub async fn get_session(state: State<'_, AppState>) -> Result<Option<SessionState>, String> {
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || get_session_core(&db))
        .await
        .map_err(|e| format!("Failed to join get_session task: {}", e))?
}

#[tauri::command]
pub fn save_session(state: State<'_, AppState>, session: SessionState) -> Result<(), String> {
    save_session_core(&state.db, session)
}

#[tauri::command]
pub fn get_vault_path(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.db.get_vault_path().to_string_lossy().to_string())
}
