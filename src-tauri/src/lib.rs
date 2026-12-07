pub mod commands;
pub mod db;
pub mod models;

use commands::notes::AppState;
use db::{default_vault_path, Database};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager, WindowEvent};

const DEFAULT_CLOSE_TIMEOUT_MS: u64 = 2000;
const MIN_CLOSE_TIMEOUT_MS: u64 = 100;
const MAX_CLOSE_TIMEOUT_MS: u64 = 30000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseRequestAction {
    AllowImmediateClose,
    StartFlush { epoch: u64 },
    IgnoreDuplicate,
    ForceExitAfterTimeout,
}

#[derive(Debug, Default)]
struct CloseStateInner {
    in_progress: bool,
    allow_close: bool,
    frontend_acked: bool,
    timed_out_unacked: bool,
    epoch: u64,
}

/// Coordinates native OS window close requests with async frontend save flushing.
#[derive(Debug, Default)]
pub struct CloseLifecycleState {
    inner: Mutex<CloseStateInner>,
}

impl CloseLifecycleState {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, CloseStateInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn on_close_requested(&self) -> CloseRequestAction {
        let mut inner = self.lock_inner();
        if inner.allow_close {
            return CloseRequestAction::AllowImmediateClose;
        }
        if inner.in_progress {
            return CloseRequestAction::IgnoreDuplicate;
        }
        if inner.timed_out_unacked {
            return CloseRequestAction::ForceExitAfterTimeout;
        }
        inner.in_progress = true;
        inner.frontend_acked = false;
        inner.timed_out_unacked = false;
        inner.epoch = inner.epoch.saturating_add(1);
        CloseRequestAction::StartFlush { epoch: inner.epoch }
    }

    pub fn ack_close_flush(&self, epoch: Option<u64>) -> bool {
        let mut inner = self.lock_inner();
        if inner.allow_close {
            return false;
        }
        if let Some(req_epoch) = epoch {
            if req_epoch != inner.epoch {
                return false;
            }
        }
        inner.in_progress = true;
        inner.frontend_acked = true;
        inner.timed_out_unacked = false;
        true
    }

    pub fn on_watchdog_timeout(&self, epoch: u64) -> bool {
        let mut inner = self.lock_inner();
        if inner.epoch != epoch || !inner.in_progress || inner.allow_close || inner.frontend_acked {
            return false;
        }
        // Keep allow_close = false so an unacked timeout never silently exits 0.
        inner.in_progress = false;
        inner.timed_out_unacked = true;
        true
    }

    pub fn cancel_close(&self) {
        let mut inner = self.lock_inner();
        inner.in_progress = false;
        inner.allow_close = false;
        inner.frontend_acked = false;
        inner.timed_out_unacked = false;
        inner.epoch = inner.epoch.saturating_add(1);
    }

    pub fn confirm_close(&self) {
        let mut inner = self.lock_inner();
        inner.in_progress = false;
        inner.allow_close = true;
        inner.frontend_acked = true;
        inner.timed_out_unacked = false;
        inner.epoch = inner.epoch.saturating_add(1);
    }
}

pub fn resolve_close_timeout_ms_from(raw: Option<&str>) -> u64 {
    raw.and_then(|s| s.trim().parse::<u64>().ok())
        .map(|v| v.clamp(MIN_CLOSE_TIMEOUT_MS, MAX_CLOSE_TIMEOUT_MS))
        .unwrap_or(DEFAULT_CLOSE_TIMEOUT_MS)
}

fn resolve_close_timeout_ms() -> u64 {
    let env_val = std::env::var("NOTEBOX_CLOSE_TIMEOUT_MS").ok();
    resolve_close_timeout_ms_from(env_val.as_deref())
}

#[derive(Serialize, Clone)]
struct CloseEpochPayload {
    epoch: u64,
}

mod lifecycle_commands {
    use super::CloseLifecycleState;
    use std::sync::Arc;
    use tauri::State;

    #[tauri::command]
    pub fn ack_close_flush(state: State<'_, Arc<CloseLifecycleState>>, epoch: Option<u64>) -> bool {
        state.ack_close_flush(epoch)
    }

    #[tauri::command]
    pub fn confirm_window_close(
        window: tauri::Window,
        state: State<'_, Arc<CloseLifecycleState>>,
    ) -> Result<(), String> {
        state.confirm_close();
        window.close().map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn cancel_window_close(state: State<'_, Arc<CloseLifecycleState>>) {
        state.cancel_close();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let vault_dir = default_vault_path();
    let database = Database::new(vault_dir).expect("Failed to initialize Notebox database");
    let state = AppState {
        db: Arc::new(database),
        unlocked_keys: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
    };
    let close_lifecycle = Arc::new(CloseLifecycleState::new());
    let event_close_lifecycle = Arc::clone(&close_lifecycle);

    tauri::Builder::default()
        .manage(state)
        .manage(close_lifecycle)
        .plugin(tauri_plugin_opener::init())
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() != "main" {
                    return;
                }
                match event_close_lifecycle.on_close_requested() {
                    CloseRequestAction::AllowImmediateClose => {}
                    CloseRequestAction::IgnoreDuplicate => {
                        api.prevent_close();
                    }
                    CloseRequestAction::ForceExitAfterTimeout => {
                        api.prevent_close();
                        window.app_handle().exit(1);
                    }
                    CloseRequestAction::StartFlush { epoch } => {
                        api.prevent_close();
                        let _ = window.emit("app://close-requested", CloseEpochPayload { epoch });
                        let watchdog_state = Arc::clone(&event_close_lifecycle);
                        let watchdog_window = window.clone();
                        let timeout_ms = resolve_close_timeout_ms();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(timeout_ms));
                            if watchdog_state.on_watchdog_timeout(epoch) {
                                eprintln!(
                                    "[notebox] Close flush timed out without frontend acknowledgment; close aborted."
                                );
                                let _ = watchdog_window
                                    .emit("app://close-timeout", CloseEpochPayload { epoch });
                            }
                        });
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Notes
            commands::notes::create_note,
            commands::notes::read_note,
            commands::notes::save_note,
            commands::notes::delete_note,
            commands::notes::restore_note,
            commands::notes::move_note,
            commands::notes::pin_note,
            commands::notes::lock_note,
            commands::notes::unlock_note,
            commands::notes::remove_note_lock,
            commands::notes::duplicate_note,
            commands::notes::get_notes,
            commands::notes::empty_trash,
            commands::notes::export_note,
            // Folders
            commands::folders::get_folders,
            commands::folders::create_folder,
            commands::folders::rename_folder,
            commands::folders::delete_folder,
            commands::folders::get_smart_folders,
            commands::folders::create_smart_folder,
            commands::folders::delete_smart_folder,
            // Tags
            commands::tags::get_tags,
            commands::tags::create_tag,
            commands::tags::update_tag,
            commands::tags::delete_tag,
            // Search
            commands::search::search_notes,
            // Images
            commands::images::paste_image,
            commands::images::import_image,
            commands::images::get_image_data,
            // Session & Vault
            commands::session::get_session,
            commands::session::save_session,
            commands::session::get_vault_path,
            // Window Close Lifecycle
            lifecycle_commands::ack_close_flush,
            lifecycle_commands::confirm_window_close,
            lifecycle_commands::cancel_window_close,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
