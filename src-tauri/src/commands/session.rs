use crate::commands::folders::get_folders_core;
use crate::commands::notes::{get_notes_core_with_keys, read_note_core, AppState};
use crate::commands::tags::get_tags_core_with_keys;
use crate::db::Database;
use crate::models::{Folder, NoteDetail, NoteSummary, SessionState, Tag};
use crate::vault::config::config_root_dir;
use crate::vault::lock::VaultLock;
use crate::vault::migration::{
    default_destination_vault, execute_migration, preflight_migration, rollback_migration,
    MigrationError, MigrationErrorKind, MigrationOptions, MigrationPreflightReport,
    MigrationResult, RollbackResult,
};
use crate::vault::resolver::{open_startup_vault, VaultEnvironment};
use crate::vault::win32::{is_drive_or_share_unavailable, replace_file_atomic};
use crate::vault::{VaultMode, VaultStatusPayload};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct MigrationExecutionResponse {
    pub result: MigrationResult,
    pub vault_status: VaultStatusPayload,
}

#[derive(Debug, Clone, Serialize)]
pub struct RollbackExecutionResponse {
    pub result: RollbackResult,
    pub vault_status: VaultStatusPayload,
}

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapPayload {
    pub vault_path: String,
    pub vault_status: VaultStatusPayload,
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
    let legacy_vellum_file = db.get_vault_path().join(".vellum").join("session.json");

    let path = if notebox_file.exists() {
        Some(notebox_file)
    } else if legacy_file.exists() {
        Some(legacy_file)
    } else if legacy_vellum_file.exists() {
        Some(legacy_vellum_file)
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
    if is_drive_or_share_unavailable(&db.get_vault_path()) {
        return Err(
            "Vault storage media is unavailable or disconnected. Keep Notebox open and reconnect your drive before saving."
                .to_string(),
        );
    }
    redact_locked_tabs(db, &mut session)?;

    let notebox_dir = db.get_vault_path().join(".notebox");
    fs::create_dir_all(&notebox_dir)
        .map_err(|e| format!("Failed to create .notebox directory: {}", e))?;
    let session_file = notebox_dir.join("session.json");
    let tmp_name = format!("session.{}.tmp", &Uuid::new_v4().simple().to_string()[..8]);
    let tmp_file = notebox_dir.join(tmp_name);

    let json = serde_json::to_string_pretty(&session).map_err(|e| e.to_string())?;

    // Atomic durable write with sync_all()
    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_file)
            .map_err(|e| format!("Failed to create tmp session: {}", e))?;
        f.write_all(json.as_bytes())
            .map_err(|e| format!("Failed to write tmp session: {}", e))?;
        f.sync_all()
            .map_err(|e| format!("Failed to sync tmp session: {}", e))?;
    }
    replace_file_atomic(&tmp_file, &session_file).map_err(|e| {
        let _ = fs::remove_file(&tmp_file);
        format!("Failed to replace session file: {}", e)
    })?;

    Ok(())
}

pub fn bootstrap_app_core_with_status(
    db: &Database,
    unlocked_keys: &Mutex<HashMap<String, String>>,
    vault_status: VaultStatusPayload,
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
        vault_status,
        folders,
        tags,
        session,
        session_error,
        all_notes,
        trash_notes,
        initial_note,
    })
}

pub fn bootstrap_app_core(
    db: &Database,
    unlocked_keys: &Mutex<HashMap<String, String>>,
) -> Result<BootstrapPayload, String> {
    let default_status = VaultStatusPayload::connected_default(VaultMode::EnvOverride, &db.get_vault_path());
    bootstrap_app_core_with_status(db, unlocked_keys, default_status)
}

#[tauri::command]
pub async fn bootstrap_app(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let status = state.get_vault_status();
    let Some(db) = state.get_db() else {
        return Ok(BootstrapPayload {
            vault_path: status.vault_path.clone(),
            vault_status: status,
            folders: Vec::new(),
            tags: Vec::new(),
            session: None,
            session_error: None,
            all_notes: Vec::new(),
            trash_notes: Vec::new(),
            initial_note: None,
        });
    };
    let unlocked_keys = Arc::clone(&state.unlocked_keys);
    tauri::async_runtime::spawn_blocking(move || bootstrap_app_core_with_status(&db, &unlocked_keys, status))
        .await
        .map_err(|e| format!("Failed to join bootstrap_app task: {}", e))?
}

#[tauri::command]
pub async fn get_session(state: State<'_, AppState>) -> Result<Option<SessionState>, String> {
    let db = state.require_db()?;
    tauri::async_runtime::spawn_blocking(move || get_session_core(&db))
        .await
        .map_err(|e| format!("Failed to join get_session task: {}", e))?
}

#[tauri::command]
pub fn save_session(state: State<'_, AppState>, session: SessionState) -> Result<(), String> {
    let db = state.require_db()?;
    save_session_core(&db, session)
}

#[tauri::command]
pub fn get_vault_path(state: State<'_, AppState>) -> Result<String, String> {
    if let Some(db) = state.get_db() {
        return Ok(db.get_vault_path().to_string_lossy().to_string());
    }
    Ok(state.get_vault_status().vault_path)
}

#[tauri::command]
pub fn get_vault_status(state: State<'_, AppState>) -> VaultStatusPayload {
    state.get_vault_status()
}

fn replace_startup_state(
    state: &AppState,
    new_db: Option<Arc<Database>>,
    new_status: VaultStatusPayload,
    new_lock: Option<VaultLock>,
) {
    {
        let mut db_guard = state.db.write().unwrap_or_else(|e| e.into_inner());
        *db_guard = new_db;
    }
    {
        let mut lock_guard = state.vault_lock.lock().unwrap_or_else(|e| e.into_inner());
        *lock_guard = new_lock;
    }
    {
        let mut status_guard = state.vault_status.write().unwrap_or_else(|e| e.into_inner());
        *status_guard = new_status;
    }
}

#[tauri::command]
pub fn retry_vault_connection(state: State<'_, AppState>) -> VaultStatusPayload {
    // Release old lock before re-probing in case this process held it previously.
    replace_startup_state(
        &state,
        None,
        state.get_vault_status(),
        None,
    );

    let (new_db, new_status, new_lock) = open_startup_vault(&VaultEnvironment::from_system());
    replace_startup_state(&state, new_db, new_status.clone(), new_lock);
    new_status
}

#[tauri::command]
pub fn recover_vault_migration(state: State<'_, AppState>) -> VaultStatusPayload {
    retry_vault_connection(state)
}

#[tauri::command]
pub fn get_migration_preflight(state: State<'_, AppState>) -> Result<MigrationPreflightReport, String> {
    let env = VaultEnvironment::from_system();
    let status = state.get_vault_status();
    if status.mode == VaultMode::Portable {
        let dest = default_destination_vault(&env).unwrap_or_else(|| PathBuf::from("NoteboxData\\vault"));
        return Ok(preflight_migration(
            &env,
            PathBuf::from(&status.vault_path).as_path(),
            &dest,
            &MigrationOptions::default(),
        ));
    }
    if status.mode == VaultMode::EnvOverride {
        let dest = default_destination_vault(&env).unwrap_or_else(|| PathBuf::from("NoteboxData\\vault"));
        return Ok(preflight_migration(
            &env,
            PathBuf::from(&status.vault_path).as_path(),
            &dest,
            &MigrationOptions::default(),
        ));
    }

    let source_path = match status.mode {
        VaultMode::LegacyDocuments => PathBuf::from(&status.vault_path),
        _ => match status.legacy_vault_detected {
            Some(ref p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => {
                let dest = default_destination_vault(&env)
                    .ok_or_else(|| "Local application data directory is unavailable".to_string())?;
                return Ok(preflight_migration(
                    &env,
                    PathBuf::from(&status.vault_path).as_path(),
                    &dest,
                    &MigrationOptions::default(),
                ));
            }
        },
    };

    let dest_path = default_destination_vault(&env)
        .ok_or_else(|| "Local application data directory is unavailable".to_string())?;
    Ok(preflight_migration(
        &env,
        &source_path,
        &dest_path,
        &MigrationOptions::default(),
    ))
}

#[tauri::command]
pub async fn run_vault_migration(state: State<'_, AppState>) -> Result<MigrationExecutionResponse, String> {
    let env = VaultEnvironment::from_system();
    let current_status = state.get_vault_status();
    if current_status.mode == VaultMode::Portable {
        return Err("Vault migration is disabled in Portable Mode.".to_string());
    }
    if current_status.mode == VaultMode::EnvOverride {
        return Err("Vault migration is disabled while NOTEBOX_VAULT_DIR is set.".to_string());
    }

    let source_path = match current_status.mode {
        VaultMode::LegacyDocuments => PathBuf::from(&current_status.vault_path),
        _ => match current_status.legacy_vault_detected {
            Some(ref p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => return Err("No legacy vault is currently eligible for migration.".to_string()),
        },
    };

    let dest_path = default_destination_vault(&env)
        .ok_or_else(|| "Local application data directory is unavailable".to_string())?;

    // Quiesce decrypted keys and close active DB handle before snapshot/promotion
    {
        let mut keys = state.unlocked_keys.lock().unwrap_or_else(|e| e.into_inner());
        keys.clear();
    }
    {
        let mut db_guard = state.db.write().unwrap_or_else(|e| e.into_inner());
        *db_guard = None;
    }

    // Ensure lock is held on %LOCALAPPDATA%\NoteboxData during migration
    let cfg_root = env
        .local_data_dir
        .as_deref()
        .map(config_root_dir)
        .ok_or_else(|| "Local application data directory unavailable".to_string())?;
    let mut lock_guard = state.vault_lock.lock().unwrap_or_else(|e| e.into_inner());
    if lock_guard.is_none() {
        *lock_guard = Some(VaultLock::acquire(&cfg_root).map_err(|k| {
            MigrationError::new(
                MigrationErrorKind::LockUnavailable,
                "Could not acquire exclusive vault lock before migration",
                format!("{:?}", k),
            )
            .display_string()
        })?);
    }

    let mig_res = execute_migration(&env, &source_path, &dest_path, lock_guard.as_ref());
    match mig_res {
        Ok(result) => {
            let opened_db = Database::open_with_options(dest_path.clone(), false)?;
            let new_status = VaultStatusPayload {
                connected: true,
                mode: VaultMode::InstalledConfig,
                vault_path: result.destination_path.clone(),
                config_path: Some(result.config_path.clone()),
                legacy_vault_detected: Some(result.source_path.clone()),
                diagnostic: None,
                previous_vault_path: Some(result.source_path.clone()),
                migration_recovery_notice: None,
                runtime_cache_path: None,
            };
            {
                let mut db_guard = state.db.write().unwrap_or_else(|e| e.into_inner());
                *db_guard = Some(Arc::new(opened_db));
            }
            {
                let mut status_guard = state.vault_status.write().unwrap_or_else(|e| e.into_inner());
                *status_guard = new_status.clone();
            }
            Ok(MigrationExecutionResponse {
                result,
                vault_status: new_status,
            })
        }
        Err(err) => {
            // Restore handle to the intact source vault so the app remains usable
            if let Ok(source_db) = Database::open_with_options(source_path, false) {
                let mut db_guard = state.db.write().unwrap_or_else(|e| e.into_inner());
                *db_guard = Some(Arc::new(source_db));
            }
            Err(err.display_string())
        }
    }
}

#[tauri::command]
pub async fn rollback_vault_migration(state: State<'_, AppState>) -> Result<RollbackExecutionResponse, String> {
    let current_status = state.get_vault_status();
    if current_status.mode == VaultMode::Portable {
        return Err("Vault rollback is disabled in Portable Mode.".to_string());
    }
    let env = VaultEnvironment::from_system();
    let prev_vault_hint = current_status.vault_path;
    {
        let mut keys = state.unlocked_keys.lock().unwrap_or_else(|e| e.into_inner());
        keys.clear();
    }
    {
        let mut db_guard = state.db.write().unwrap_or_else(|e| e.into_inner());
        *db_guard = None;
    }

    let rollback_res = {
        let lock_guard = state.vault_lock.lock().unwrap_or_else(|e| e.into_inner());
        rollback_migration(&env, lock_guard.as_ref())
    };

    match rollback_res {
        Ok(result) => {
            replace_startup_state(&state, None, state.get_vault_status(), None);
            let (new_db, new_status, new_lock) = open_startup_vault(&env);
            replace_startup_state(&state, new_db, new_status.clone(), new_lock);
            Ok(RollbackExecutionResponse {
                result,
                vault_status: new_status,
            })
        }
        Err(err) => {
            if !prev_vault_hint.is_empty() {
                if let Ok(db) = Database::open_with_options(PathBuf::from(prev_vault_hint), false) {
                    let mut db_guard = state.db.write().unwrap_or_else(|e| e.into_inner());
                    *db_guard = Some(Arc::new(db));
                }
            }
            Err(err.display_string())
        }
    }
}
