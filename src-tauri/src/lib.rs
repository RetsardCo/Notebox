pub mod commands;
pub mod db;
pub mod models;
pub mod vault;

use commands::notes::AppState;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::window::Color;
use tauri::{Emitter, Manager, WindowEvent};
use vault::resolver::{open_startup_vault, VaultEnvironment};

const DEFAULT_CLOSE_TIMEOUT_MS: u64 = 2000;
const MIN_CLOSE_TIMEOUT_MS: u64 = 100;
const MAX_CLOSE_TIMEOUT_MS: u64 = 30000;
const STARTUP_WINDOW_FALLBACK_MS: u64 = 1500;
const DEFERRED_MAINTENANCE_DELAY_MS: u64 = 200;

#[derive(Debug, Default)]
pub struct StartupWindowState {
    shown: AtomicBool,
}

impl StartupWindowState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the window as shown and returns `true` only on the first call.
    pub fn mark_shown(&self) -> bool {
        !self.shown.swap(true, Ordering::SeqCst)
    }

    pub fn is_shown(&self) -> bool {
        self.shown.load(Ordering::SeqCst)
    }
}

#[derive(Deserialize)]
struct ThemeOnlySession {
    theme: Option<String>,
    custom_ui_colors: Option<serde_json::Value>,
}

fn parse_hex_rgb_color(raw: &str) -> Option<Color> {
    let trimmed = raw.trim().strip_prefix('#')?;
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&trimmed[0..2], 16).ok()?;
        let g = u8::from_str_radix(&trimmed[2..4], 16).ok()?;
        let b = u8::from_str_radix(&trimmed[4..6], 16).ok()?;
        return Some(Color(r, g, b, 0xff));
    }
    None
}

/// Maps a persisted theme name to the exact `--bg-window` / `--bg-titlebar` RGBA color
/// defined in `src/app.css`, eliminating the blank white native window flash.
pub fn resolve_theme_bg_color(theme: Option<&str>) -> Color {
    match theme.map(|t| t.trim().to_ascii_lowercase()).as_deref() {
        Some("warm-paper") => Color(0xed, 0xe5, 0xd8, 0xff),
        Some("midnight") | Some("dark") => Color(0x0d, 0x12, 0x18, 0xff),
        Some("forest") => Color(0x0b, 0x15, 0x10, 0xff),
        Some("ocean") => Color(0xdc, 0xe7, 0xf2, 0xff),
        Some("sunset") => Color(0x1a, 0x12, 0x15, 0xff),
        _ => Color(0xfa, 0xf5, 0xfb, 0xff), // lavender / light default
    }
}

fn resolve_session_startup_bg_color(parsed: &ThemeOnlySession) -> Color {
    let lowered_theme = parsed
        .theme
        .as_deref()
        .map(|t| t.trim().to_ascii_lowercase());
    let base_theme = match lowered_theme.as_deref() {
        Some("dark") => "midnight",
        Some("light") | Some("system") | None => "lavender",
        Some(other) => other,
    };

    if let Some(custom) = parsed.custom_ui_colors.as_ref() {
        let active_override = custom
            .get("activeOverrideTheme")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase());
        if active_override.as_deref() == Some(base_theme) {
            if let Some(theme_entry) = custom.get("perTheme").and_then(|pt| pt.get(base_theme)) {
                let enabled = theme_entry
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let mode = theme_entry
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("advanced");
                if enabled && mode == "advanced" {
                    if let Some(bg_hex) = theme_entry
                        .get("tokens")
                        .and_then(|t| t.get("bgPrimary"))
                        .and_then(|v| v.as_str())
                    {
                        if let Some(color) = parse_hex_rgb_color(bg_hex) {
                            return color;
                        }
                    }
                }
            }
        }
    }

    resolve_theme_bg_color(parsed.theme.as_deref())
}

/// Performs a lightweight, lock-free partial read of `session.json`'s `theme` field
/// before window reveal so the native WebView2 background matches the user's saved theme.
pub fn read_saved_theme_bg_color(vault_dir: &Path) -> Color {
    let candidates = [
        vault_dir.join(".notebox").join("session.json"),
        vault_dir.join(".noteflow").join("session.json"),
        vault_dir.join(".vellum").join("session.json"),
    ];
    for path in candidates {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<ThemeOnlySession>(&raw) {
                return resolve_session_startup_bg_color(&parsed);
            }
            break;
        }
    }
    resolve_theme_bg_color(None)
}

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
    use super::{CloseLifecycleState, StartupWindowState};
    use std::sync::Arc;
    use tauri::State;

    #[tauri::command]
    pub fn show_main_window(
        window: tauri::WebviewWindow,
        startup_state: State<'_, Arc<StartupWindowState>>,
    ) -> Result<bool, String> {
        if !startup_state.mark_shown() {
            return Ok(false);
        }
        window.show().map_err(|e| e.to_string())?;
        let _ = window.set_focus();
        Ok(true)
    }

    #[tauri::command]
    pub fn ack_close_flush(state: State<'_, Arc<CloseLifecycleState>>, epoch: Option<u64>) -> bool {
        state.ack_close_flush(epoch)
    }

    #[tauri::command]
    pub fn confirm_window_close(
        window: tauri::Window,
        state: State<'_, Arc<CloseLifecycleState>>,
        app_state: State<'_, crate::commands::notes::AppState>,
    ) -> Result<(), String> {
        if let Some(db) = app_state.get_db() {
            db.checkpoint_wal_truncate();
        }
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
    let portable_layout = vault::portable::bootstrap_portable_for_process();
    let is_portable = portable_layout.is_some();
    if vault::win32::detect_webview2_runtime_version().is_none() {
        let msg = vault::win32::format_missing_webview2_message(is_portable);
        eprintln!("[notebox] WebView2 Runtime missing: {}", msg);
        vault::win32::show_native_error_dialog("Notebox — WebView2 Runtime Required", &msg);
        std::process::exit(3);
    }
    let (database, vault_status, vault_lock) =
        open_startup_vault(&VaultEnvironment::from_system_with_portable(portable_layout.as_ref()));
    let startup_bg_color = if vault_status.vault_path.trim().is_empty() {
        resolve_theme_bg_color(None)
    } else {
        read_saved_theme_bg_color(Path::new(&vault_status.vault_path))
    };
    let maintenance_db = database.clone();
    let state = AppState::from_startup(database, vault_status, vault_lock);
    let close_lifecycle = Arc::new(CloseLifecycleState::new());
    let event_close_lifecycle = Arc::clone(&close_lifecycle);
    let startup_window_state = Arc::new(StartupWindowState::new());
    let setup_startup_window_state = Arc::clone(&startup_window_state);

    tauri::Builder::default()
        .manage(state)
        .manage(close_lifecycle)
        .manage(startup_window_state)
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            if let Some(main_window) = app.get_webview_window("main") {
                let _ = main_window.set_background_color(Some(startup_bg_color));

                // Fail-safe reveal timer ensures the window can never stay hidden if JS fails.
                let fallback_window = main_window.clone();
                let fallback_state = Arc::clone(&setup_startup_window_state);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(STARTUP_WINDOW_FALLBACK_MS));
                    if fallback_state.mark_shown() {
                        let _ = fallback_window.show();
                        let _ = fallback_window.set_focus();
                    }
                });
            }

            // Defer non-critical disk maintenance off the pre-window startup path.
            if let Some(maint_db) = maintenance_db {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(DEFERRED_MAINTENANCE_DELAY_MS));
                    let _ = maint_db.purge_old_trash();
                    let _ = maint_db.sync_checklist_flags_if_needed();
                });
            }

            Ok(())
        })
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
            commands::notes::relock_note,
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
            commands::session::bootstrap_app,
            commands::session::get_session,
            commands::session::save_session,
            commands::session::get_vault_path,
            commands::session::get_vault_status,
            commands::session::retry_vault_connection,
            commands::session::recover_vault_migration,
            commands::session::get_migration_preflight,
            commands::session::run_vault_migration,
            commands::session::rollback_vault_migration,
            // Window Startup & Close Lifecycle
            lifecycle_commands::show_main_window,
            lifecycle_commands::ack_close_flush,
            lifecycle_commands::confirm_window_close,
            lifecycle_commands::cancel_window_close,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            let msg = vault::win32::format_runtime_startup_error(&err.to_string(), is_portable);
            eprintln!("[notebox] Fatal startup error: {}", err);
            vault::win32::show_native_error_dialog("Notebox — Startup Error", &msg);
            std::process::exit(3);
        });
}
