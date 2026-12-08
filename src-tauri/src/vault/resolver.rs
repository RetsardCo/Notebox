use crate::db::Database;
use crate::vault::config::{
    config_file_path, config_root_dir, default_installed_vault_dir, load_config_pointer,
    migration_journal_path, normalize_for_compare, save_config_pointer_atomic, ConfigPointer,
    CONFIG_SCHEMA_VERSION,
};
use crate::vault::lock::VaultLock;
use crate::vault::migration::{recover_interrupted_migration, MigrationRecoveryOutcome};
use crate::vault::portable::{
    detect_and_prepare_portable_with_roots, is_portable_active, PortableBootstrapOutcome,
    PortableLayout, PORTABLE_INITIALIZED_MARKER,
};
use crate::vault::win32::{
    classify_io_error_kind, is_drive_or_share_unavailable, probe_directory_writable,
};
use crate::vault::{VaultDiagnostic, VaultDiagnosticKind, VaultMode, VaultStatusPayload};
use chrono::Utc;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct VaultEnvironment {
    pub env_vault_override: Option<String>,
    pub local_data_dir: Option<PathBuf>,
    pub roaming_data_dir: Option<PathBuf>,
    pub documents_dir: Option<PathBuf>,
    pub home_dir: Option<PathBuf>,
    pub exe_dir: Option<PathBuf>,
    pub allow_portable_override: bool,
    pub portable_previously_initialized: Option<bool>,
}

impl VaultEnvironment {
    pub fn from_system() -> Self {
        Self::from_system_with_portable(None)
    }

    pub fn from_system_with_portable(portable: Option<&PortableLayout>) -> Self {
        let env_vault_override = std::env::var("NOTEBOX_VAULT_DIR").ok();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let allow_portable_override = std::env::var("NOTEBOX_ALLOW_PORTABLE_OVERRIDE")
            .ok()
            .is_some_and(|v| v.trim() == "1");
        let portable_previously_initialized = portable.map(|l| l.previously_initialized);

        // NOTEBOX_TEST_PROFILE_ROOT allows native Windows tests to simulate a clean user profile
        // without mutating real %LOCALAPPDATA%, %APPDATA%, or %USERPROFILE%\Documents\Notebox.
        if let Ok(profile_root) = std::env::var("NOTEBOX_TEST_PROFILE_ROOT") {
            let trimmed = profile_root.trim();
            if !trimmed.is_empty() {
                let root = PathBuf::from(trimmed);
                return Self {
                    env_vault_override,
                    local_data_dir: Some(root.join("LocalAppData")),
                    roaming_data_dir: Some(root.join("RoamingAppData")),
                    documents_dir: Some(root.join("Documents")),
                    home_dir: Some(root.join("Home")),
                    exe_dir,
                    allow_portable_override,
                    portable_previously_initialized,
                };
            }
        }

        Self {
            env_vault_override,
            local_data_dir: dirs::data_local_dir(),
            roaming_data_dir: dirs::config_dir(),
            documents_dir: dirs::document_dir(),
            home_dir: dirs::home_dir(),
            exe_dir,
            allow_portable_override,
            portable_previously_initialized,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ResolvedVaultStartup {
    Ready {
        mode: VaultMode,
        vault_path: PathBuf,
        config_path: Option<PathBuf>,
        lock_dir: Option<PathBuf>,
        allow_seed_defaults: bool,
        persist_config_after_open: bool,
        legacy_vault_detected: Option<PathBuf>,
        previous_vault_path: Option<PathBuf>,
        runtime_cache_path: Option<PathBuf>,
    },
    Blocked {
        status: VaultStatusPayload,
    },
}

fn blocked_payload(
    mode: VaultMode,
    vault_path: &Path,
    config_path: Option<&Path>,
    legacy_vault_detected: Option<&Path>,
    runtime_cache_path: Option<&Path>,
    diagnostic: VaultDiagnostic,
) -> VaultStatusPayload {
    VaultStatusPayload {
        connected: false,
        mode,
        vault_path: vault_path.to_string_lossy().to_string(),
        config_path: config_path.map(|p| p.to_string_lossy().to_string()),
        legacy_vault_detected: legacy_vault_detected.map(|p| p.to_string_lossy().to_string()),
        diagnostic: Some(diagnostic),
        previous_vault_path: None,
        migration_recovery_notice: None,
        runtime_cache_path: runtime_cache_path.map(|p| p.to_string_lossy().to_string()),
    }
}

fn build_blocked_status(
    mode: VaultMode,
    vault_path: &Path,
    config_path: Option<&Path>,
    legacy_vault_detected: Option<&Path>,
    diagnostic: VaultDiagnostic,
) -> ResolvedVaultStartup {
    ResolvedVaultStartup::Blocked {
        status: blocked_payload(mode, vault_path, config_path, legacy_vault_detected, None, diagnostic),
    }
}

fn find_nearest_existing_ancestor(path: &Path) -> Option<PathBuf> {
    let mut cursor = Some(path);
    while let Some(curr) = cursor {
        if curr.exists() {
            return Some(curr.to_path_buf());
        }
        cursor = curr.parent();
    }
    None
}

pub fn directory_has_vault_artifacts(vault_path: &Path) -> bool {
    let db_candidates = [
        vault_path.join(".notebox").join("notebox.db"),
        vault_path.join(".noteflow").join("noteflow.db"),
        vault_path.join(".vellum").join("vellum.db"),
        vault_path.join(".notebox").join("noteflow.db"),
        vault_path.join(".notebox").join("session.json"),
    ];
    if db_candidates.iter().any(|p| p.exists()) {
        return true;
    }

    if let Ok(entries) = fs::read_dir(vault_path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("md") {
                return true;
            }
            if p.is_dir() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with('.') {
                    continue;
                }
                if let Ok(sub_entries) = fs::read_dir(&p) {
                    for sub in sub_entries.flatten() {
                        let sp = sub.path();
                        if sp.is_file() && sp.extension().and_then(|e| e.to_str()) == Some("md") {
                            return true;
                        }
                    }
                }
            }
        }
    }

    false
}

/// Non-mutating validation of an existing SQLite vault database.
pub fn validate_existing_sqlite_db(vault_path: &Path, config_path: Option<&Path>) -> Result<(), VaultDiagnostic> {
    let db_path = vault_path.join(".notebox").join("notebox.db");
    if !db_path.exists() {
        return Ok(());
    }

    let conn = Connection::open(&db_path).map_err(|err| VaultDiagnostic {
        kind: VaultDiagnosticKind::CorruptedDatabase,
        title: "Vault database cannot be opened".to_string(),
        message: "Notebox found notebox.db but SQLite failed to open it cleanly.".to_string(),
        detail: format!("{}: {}", db_path.display(), err),
        path: Some(vault_path.to_string_lossy().to_string()),
        config_path: config_path.map(|p| p.to_string_lossy().to_string()),
        can_retry: false,
    })?;

    let quick_check: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|err| VaultDiagnostic {
            kind: VaultDiagnosticKind::CorruptedDatabase,
            title: "Corrupted vault database".to_string(),
            message: "SQLite quick_check failed while verifying your vault index.".to_string(),
            detail: format!("{}: {}", db_path.display(), err),
            path: Some(vault_path.to_string_lossy().to_string()),
            config_path: config_path.map(|p| p.to_string_lossy().to_string()),
            can_retry: false,
        })?;

    if !quick_check.eq_ignore_ascii_case("ok") {
        return Err(VaultDiagnostic {
            kind: VaultDiagnosticKind::CorruptedDatabase,
            title: "Corrupted vault database".to_string(),
            message: "Notebox halted startup to protect your Markdown notes after database integrity check failed."
                .to_string(),
            detail: format!("PRAGMA quick_check returned: {}", quick_check),
            path: Some(vault_path.to_string_lossy().to_string()),
            config_path: config_path.map(|p| p.to_string_lossy().to_string()),
            can_retry: false,
        });
    }

    for required in ["folders", "notes", "notes_fts"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1 AND type = 'table'",
                [required],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            return Err(VaultDiagnostic {
                kind: VaultDiagnosticKind::CorruptedDatabase,
                title: "Incomplete or corrupted database schema".to_string(),
                message: format!("Required SQLite table '{}' is missing from notebox.db.", required),
                detail: format!("Database file: {}", db_path.display()),
                path: Some(vault_path.to_string_lossy().to_string()),
                config_path: config_path.map(|p| p.to_string_lossy().to_string()),
                can_retry: false,
            });
        }
    }

    Ok(())
}

fn check_existing_vault_directory(
    vault_path: &Path,
    config_path: Option<&Path>,
    require_non_empty: bool,
) -> Result<(), VaultDiagnostic> {
    if is_drive_or_share_unavailable(vault_path) {
        return Err(VaultDiagnostic {
            kind: VaultDiagnosticKind::UnavailableDrive,
            title: "Vault drive or share unavailable".to_string(),
            message: "The drive or network location containing your configured vault is offline."
                .to_string(),
            detail: format!("Configured vault location: {}", vault_path.display()),
            path: Some(vault_path.to_string_lossy().to_string()),
            config_path: config_path.map(|p| p.to_string_lossy().to_string()),
            can_retry: true,
        });
    }

    if !vault_path.exists() {
        return Err(VaultDiagnostic {
            kind: VaultDiagnosticKind::MissingVault,
            title: "Configured vault not found".to_string(),
            message:
                "Notebox could not find your existing vault folder and refused to overwrite it with an empty vault."
                    .to_string(),
            detail: format!("Missing directory: {}", vault_path.display()),
            path: Some(vault_path.to_string_lossy().to_string()),
            config_path: config_path.map(|p| p.to_string_lossy().to_string()),
            can_retry: true,
        });
    }

    probe_directory_writable(vault_path).map_err(|kind| {
        let (title, message) = match kind {
            VaultDiagnosticKind::ReadOnlyDirectory => (
                "Vault directory is read-only",
                "Notebox cannot save notes or SQLite changes in a read-only directory.",
            ),
            VaultDiagnosticKind::UnavailableDrive => (
                "Vault drive unavailable",
                "The storage drive for your vault became unavailable.",
            ),
            _ => (
                "Permission denied accessing vault",
                "Notebox does not have permission to read or write files in this vault folder.",
            ),
        };
        VaultDiagnostic {
            kind,
            title: title.to_string(),
            message: message.to_string(),
            detail: format!("Target directory: {}", vault_path.display()),
            path: Some(vault_path.to_string_lossy().to_string()),
            config_path: config_path.map(|p| p.to_string_lossy().to_string()),
            can_retry: true,
        }
    })?;

    if require_non_empty && !directory_has_vault_artifacts(vault_path) {
        return Err(VaultDiagnostic {
            kind: VaultDiagnosticKind::EmptyVault,
            title: "Configured vault directory is empty".to_string(),
            message:
                "Your configured vault directory contains no database or Markdown notes. Notebox halted instead of re-seeding default sample notes."
                    .to_string(),
            detail: format!("Empty vault directory: {}", vault_path.display()),
            path: Some(vault_path.to_string_lossy().to_string()),
            config_path: config_path.map(|p| p.to_string_lossy().to_string()),
            can_retry: true,
        });
    }

    Ok(())
}

/// Discovers an existing legacy Documents/Home vault strictly read-only (zero silent `fs::rename`).
pub fn discover_legacy_vault(env: &VaultEnvironment) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(ref docs) = env.documents_dir {
        candidates.push(docs.join("Notebox"));
        candidates.push(docs.join("NoteFlow"));
        candidates.push(docs.join("Vellum"));
    }
    if let Some(ref home) = env.home_dir {
        candidates.push(home.join("Notebox"));
        candidates.push(home.join("NoteFlow"));
        candidates.push(home.join("Vellum"));
    }

    for candidate in candidates {
        if candidate.exists() && directory_has_vault_artifacts(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Authoritative startup vault resolution following 5-tier precedence:
/// Tier 2 Portable Mode (`<exe_dir>\portable.flag`, unless `NOTEBOX_VAULT_DIR` + `NOTEBOX_ALLOW_PORTABLE_OVERRIDE=1`)
/// Tier 1: `NOTEBOX_VAULT_DIR` (config-isolated test/automation override)
/// Tier 3: `%LOCALAPPDATA%\NoteboxData\config.json` (plus interrupted-migration check)
/// Tier 4: Legacy `%USERPROFILE%\Documents\Notebox` discovery (zero silent rename)
/// Tier 5: First-launch initialization at `%LOCALAPPDATA%\NoteboxData\vault\` + `config.json`
pub fn resolve_startup_vault(env: &VaultEnvironment) -> ResolvedVaultStartup {
    if is_portable_active(
        env.exe_dir.as_deref(),
        env.env_vault_override.as_deref(),
        env.allow_portable_override,
    ) {
        if let Some(exe_dir) = env.exe_dir.as_deref() {
            match detect_and_prepare_portable_with_roots(
                exe_dir,
                env.env_vault_override.as_deref(),
                env.allow_portable_override,
                env.local_data_dir.as_deref(),
                env.roaming_data_dir.as_deref(),
            ) {
                PortableBootstrapOutcome::Blocked(diag) => {
                    return ResolvedVaultStartup::Blocked {
                        status: blocked_payload(
                            VaultMode::Portable,
                            &exe_dir.join("vault"),
                            None,
                            None,
                            Some(&exe_dir.join("runtime-cache")),
                            diag,
                        ),
                    };
                }
                PortableBootstrapOutcome::Ready(layout) => {
                    let vault_path = layout.vault_path.clone();
                    let runtime_cache_path = layout.runtime_cache_path.clone();
                    let previously_initialized = env
                        .portable_previously_initialized
                        .unwrap_or(layout.previously_initialized);

                    let allow_seed_defaults = if vault_path.exists() {
                        if !vault_path.is_dir() {
                            return ResolvedVaultStartup::Blocked {
                                status: blocked_payload(
                                    VaultMode::Portable,
                                    &vault_path,
                                    None,
                                    None,
                                    Some(&runtime_cache_path),
                                    VaultDiagnostic {
                                        kind: VaultDiagnosticKind::InvalidConfiguration,
                                        title: "Invalid portable vault path".to_string(),
                                        message: "Expected portable vault directory, but found a file."
                                            .to_string(),
                                        detail: vault_path.display().to_string(),
                                        path: Some(vault_path.to_string_lossy().to_string()),
                                        config_path: None,
                                        can_retry: false,
                                    },
                                ),
                            };
                        }
                        if let Err(diag) = check_existing_vault_directory(&vault_path, None, false) {
                            return ResolvedVaultStartup::Blocked {
                                status: blocked_payload(
                                    VaultMode::Portable,
                                    &vault_path,
                                    None,
                                    None,
                                    Some(&runtime_cache_path),
                                    diag,
                                ),
                            };
                        }
                        if directory_has_vault_artifacts(&vault_path) {
                            false
                        } else if previously_initialized {
                            return ResolvedVaultStartup::Blocked {
                                status: blocked_payload(
                                    VaultMode::Portable,
                                    &vault_path,
                                    None,
                                    None,
                                    Some(&runtime_cache_path),
                                    VaultDiagnostic {
                                        kind: VaultDiagnosticKind::EmptyVault,
                                        title: "Portable vault directory is empty".to_string(),
                                        message: "Your portable vault folder exists without database or notes. Notebox halted instead of re-seeding defaults."
                                            .to_string(),
                                        detail: vault_path.display().to_string(),
                                        path: Some(vault_path.to_string_lossy().to_string()),
                                        config_path: None,
                                        can_retry: true,
                                    },
                                ),
                            };
                        } else {
                            true
                        }
                    } else if previously_initialized {
                        return ResolvedVaultStartup::Blocked {
                            status: blocked_payload(
                                VaultMode::Portable,
                                &vault_path,
                                None,
                                None,
                                Some(&runtime_cache_path),
                                VaultDiagnostic {
                                    kind: VaultDiagnosticKind::MissingVault,
                                    title: "Portable vault folder not found".to_string(),
                                    message: "Your previously initialized portable vault folder is missing. Notebox halted instead of overwriting it."
                                        .to_string(),
                                    detail: format!("Missing directory: {}", vault_path.display()),
                                    path: Some(vault_path.to_string_lossy().to_string()),
                                    config_path: None,
                                    can_retry: true,
                                },
                            ),
                        };
                    } else {
                        if let Err(kind) = probe_directory_writable(exe_dir) {
                            return ResolvedVaultStartup::Blocked {
                                status: blocked_payload(
                                    VaultMode::Portable,
                                    &vault_path,
                                    None,
                                    None,
                                    Some(&runtime_cache_path),
                                    VaultDiagnostic {
                                        kind,
                                        title: "Cannot create portable vault".to_string(),
                                        message: "Executable directory is not writable for creating portable vault."
                                            .to_string(),
                                        detail: exe_dir.display().to_string(),
                                        path: Some(vault_path.to_string_lossy().to_string()),
                                        config_path: None,
                                        can_retry: true,
                                    },
                                ),
                            };
                        }
                        if let Err(err) = fs::create_dir_all(&vault_path) {
                            let kind = classify_io_error_kind(&err, &vault_path);
                            return ResolvedVaultStartup::Blocked {
                                status: blocked_payload(
                                    VaultMode::Portable,
                                    &vault_path,
                                    None,
                                    None,
                                    Some(&runtime_cache_path),
                                    VaultDiagnostic {
                                        kind,
                                        title: "Failed to initialize portable vault directory".to_string(),
                                        message: "Notebox could not create the portable vault folder.".to_string(),
                                        detail: err.to_string(),
                                        path: Some(vault_path.to_string_lossy().to_string()),
                                        config_path: None,
                                        can_retry: true,
                                    },
                                ),
                            };
                        }
                        true
                    };

                    return ResolvedVaultStartup::Ready {
                        mode: VaultMode::Portable,
                        lock_dir: Some(vault_path.join(".notebox")),
                        vault_path,
                        config_path: None,
                        allow_seed_defaults,
                        persist_config_after_open: false,
                        legacy_vault_detected: None,
                        previous_vault_path: None,
                        runtime_cache_path: Some(runtime_cache_path),
                    };
                }
                PortableBootstrapOutcome::NotPortable
                | PortableBootstrapOutcome::OverrideAllowedByEnv => {}
            }
        }
    }

    // Tier 1: Explicit automated-test / env override (strictly config-isolated)
    if let Some(ref raw) = env.env_vault_override {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let override_path = PathBuf::from(trimmed);
            if is_drive_or_share_unavailable(&override_path) {
                return build_blocked_status(
                    VaultMode::EnvOverride,
                    &override_path,
                    None,
                    None,
                    VaultDiagnostic {
                        kind: VaultDiagnosticKind::UnavailableDrive,
                        title: "Override vault drive unavailable".to_string(),
                        message: "NOTEBOX_VAULT_DIR points to an unavailable drive or share."
                            .to_string(),
                        detail: format!("Override path: {}", override_path.display()),
                        path: Some(trimmed.to_string()),
                        config_path: None,
                        can_retry: true,
                    },
                );
            }
            if override_path.exists() {
                if let Err(diag) = check_existing_vault_directory(&override_path, None, false) {
                    return build_blocked_status(
                        VaultMode::EnvOverride,
                        &override_path,
                        None,
                        None,
                        diag,
                    );
                }
            } else if let Some(ancestor) = find_nearest_existing_ancestor(&override_path) {
                if let Err(kind) = probe_directory_writable(&ancestor) {
                    return build_blocked_status(
                        VaultMode::EnvOverride,
                        &override_path,
                        None,
                        None,
                        VaultDiagnostic {
                            kind,
                            title: "Cannot create override vault".to_string(),
                            message: "Parent directory for NOTEBOX_VAULT_DIR is not writable."
                                .to_string(),
                            detail: format!("Ancestor: {}", ancestor.display()),
                            path: Some(trimmed.to_string()),
                            config_path: None,
                            can_retry: true,
                        },
                    );
                }
            }
            return ResolvedVaultStartup::Ready {
                mode: VaultMode::EnvOverride,
                lock_dir: Some(override_path.join(".notebox")),
                vault_path: override_path,
                config_path: None,
                allow_seed_defaults: true,
                persist_config_after_open: false,
                legacy_vault_detected: None,
                previous_vault_path: None,
                runtime_cache_path: None,
            };
        }
    }

    let local_data_dir = env.local_data_dir.as_deref();
    let roaming_data_dir = env.roaming_data_dir.as_deref();
    let config_root = local_data_dir.map(config_root_dir);
    let config_path = local_data_dir.map(config_file_path);

    let legacy_detected = discover_legacy_vault(env);

    // Tier 3: Installed Configuration Pointer (%LOCALAPPDATA%\NoteboxData\config.json)
    if let Some(ref cfg_path) = config_path {
        match load_config_pointer(cfg_path, local_data_dir, roaming_data_dir) {
            Err(diag) => {
                let target_hint = diag
                    .path
                    .as_deref()
                    .map(PathBuf::from)
                    .or_else(|| local_data_dir.map(default_installed_vault_dir))
                    .unwrap_or_default();
                return build_blocked_status(
                    VaultMode::InstalledConfig,
                    &target_hint,
                    Some(cfg_path),
                    legacy_detected.as_deref(),
                    diag,
                );
            }
            Ok(Some(pointer)) => {
                let target_vault = PathBuf::from(pointer.vault_path.trim());
                if let Err(diag) = check_existing_vault_directory(&target_vault, Some(cfg_path), true) {
                    return build_blocked_status(
                        VaultMode::InstalledConfig,
                        &target_vault,
                        Some(cfg_path),
                        legacy_detected.as_deref(),
                        diag,
                    );
                }
                return ResolvedVaultStartup::Ready {
                    mode: VaultMode::InstalledConfig,
                    vault_path: target_vault,
                    config_path: Some(cfg_path.clone()),
                    lock_dir: config_root,
                    allow_seed_defaults: false,
                    persist_config_after_open: false,
                    legacy_vault_detected: legacy_detected,
                    previous_vault_path: pointer
                        .previous_vault_path
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(PathBuf::from),
                    runtime_cache_path: None,
                };
            }
            Ok(None) => {}
        }
    }

    // Tier 4: Existing Legacy Documents Vault (backward-compatible open in place, zero silent rename)
    if let Some(ref legacy_path) = legacy_detected {
        if let Err(diag) = check_existing_vault_directory(legacy_path, config_path.as_deref(), false) {
            return build_blocked_status(
                VaultMode::LegacyDocuments,
                legacy_path,
                config_path.as_deref(),
                Some(legacy_path),
                diag,
            );
        }
        return ResolvedVaultStartup::Ready {
            mode: VaultMode::LegacyDocuments,
            vault_path: legacy_path.clone(),
            config_path,
            lock_dir: config_root,
            allow_seed_defaults: false,
            persist_config_after_open: false,
            legacy_vault_detected: Some(legacy_path.clone()),
            previous_vault_path: None,
            runtime_cache_path: None,
        };
    }

    // Tier 5: Fresh First-Launch Initialization (%LOCALAPPDATA%\NoteboxData\vault\ + config.json)
    let first_launch_vault = local_data_dir
        .map(default_installed_vault_dir)
        .or_else(|| env.documents_dir.as_ref().map(|d| d.join("Notebox")))
        .or_else(|| env.home_dir.as_ref().map(|h| h.join("Notebox")))
        .unwrap_or_else(|| PathBuf::from("NoteboxData").join("vault"));

    if is_drive_or_share_unavailable(&first_launch_vault) {
        return build_blocked_status(
            VaultMode::FirstLaunch,
            &first_launch_vault,
            config_path.as_deref(),
            None,
            VaultDiagnostic {
                kind: VaultDiagnosticKind::UnavailableDrive,
                title: "Local data drive unavailable".to_string(),
                message: "Cannot initialize the default installed vault because the target drive is unavailable."
                    .to_string(),
                detail: format!("Target path: {}", first_launch_vault.display()),
                path: Some(first_launch_vault.to_string_lossy().to_string()),
                config_path: config_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                can_retry: true,
            },
        );
    }

    if let Some(ancestor) = find_nearest_existing_ancestor(&first_launch_vault) {
        if let Err(kind) = probe_directory_writable(&ancestor) {
            return build_blocked_status(
                VaultMode::FirstLaunch,
                &first_launch_vault,
                config_path.as_deref(),
                None,
                VaultDiagnostic {
                    kind,
                    title: "Cannot initialize default vault".to_string(),
                    message: "Local application data storage is not writable.".to_string(),
                    detail: format!("Parent folder: {}", ancestor.display()),
                    path: Some(first_launch_vault.to_string_lossy().to_string()),
                    config_path: config_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                    can_retry: true,
                },
            );
        }
    }

    ResolvedVaultStartup::Ready {
        mode: VaultMode::FirstLaunch,
        vault_path: first_launch_vault,
        config_path,
        lock_dir: config_root,
        allow_seed_defaults: true,
        persist_config_after_open: true,
        legacy_vault_detected: None,
        previous_vault_path: None,
        runtime_cache_path: None,
    }
}

pub fn open_startup_vault(
    env: &VaultEnvironment,
) -> (Option<Arc<Database>>, VaultStatusPayload, Option<VaultLock>) {
    let mut held_recovery_lock: Option<(PathBuf, VaultLock)> = None;
    let mut migration_recovery_notice: Option<String> = None;

    let portable_active = is_portable_active(
        env.exe_dir.as_deref(),
        env.env_vault_override.as_deref(),
        env.allow_portable_override,
    );
    let env_override_active = env
        .env_vault_override
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());

    if !portable_active && !env_override_active {
        if let Some(local) = env.local_data_dir.as_deref() {
            let journal = migration_journal_path(local);
            if journal.exists() {
                let cfg_root = config_root_dir(local);
                let cfg_path = config_file_path(local);
                let default_vault = default_installed_vault_dir(local);
                let lock = match VaultLock::acquire(&cfg_root) {
                    Ok(l) => l,
                    Err(kind) => {
                        let diag = VaultDiagnostic {
                            kind,
                            title: "Could not lock migration control directory".to_string(),
                            message: "Another Notebox process may own this vault during migration recovery."
                                .to_string(),
                            detail: format!("Lock folder: {}", cfg_root.display()),
                            path: Some(default_vault.to_string_lossy().to_string()),
                            config_path: Some(cfg_path.to_string_lossy().to_string()),
                            can_retry: true,
                        };
                        return (
                            None,
                            blocked_payload(
                                VaultMode::InstalledConfig,
                                &default_vault,
                                Some(&cfg_path),
                                None,
                                None,
                                diag,
                            ),
                            None,
                        );
                    }
                };

                match recover_interrupted_migration(env, Some(&lock)) {
                    Ok(outcome) => {
                        migration_recovery_notice = match outcome {
                            MigrationRecoveryOutcome::CleanedOrphan { stage, source_path } => {
                                Some(format!(
                                    "Recovered from an interrupted migration ({:?} stage). Original vault remains intact at {}.",
                                    stage, source_path
                                ))
                            }
                            MigrationRecoveryOutcome::CompletedPromotion { destination_path, .. } => {
                                Some(format!(
                                    "Completed interrupted vault migration safely into {}.",
                                    destination_path
                                ))
                            }
                            MigrationRecoveryOutcome::NoJournal
                            | MigrationRecoveryOutcome::CleanedCommitted { .. } => None,
                        };
                        held_recovery_lock = Some((cfg_root, lock));
                    }
                    Err(diag) => {
                        return (
                            None,
                            blocked_payload(
                                VaultMode::InstalledConfig,
                                &default_vault,
                                Some(&cfg_path),
                                None,
                                None,
                                diag,
                            ),
                            None,
                        );
                    }
                }
            }
        }
    }

    match resolve_startup_vault(env) {
        ResolvedVaultStartup::Blocked { mut status } => {
            status.migration_recovery_notice = migration_recovery_notice;
            (None, status, None)
        }
        ResolvedVaultStartup::Ready {
            mode,
            vault_path,
            config_path,
            lock_dir,
            allow_seed_defaults,
            persist_config_after_open,
            legacy_vault_detected,
            previous_vault_path,
            runtime_cache_path,
        } => {
            let acquired_lock = if let Some(ref ldir) = lock_dir {
                if let Some((held_dir, held_lock)) = held_recovery_lock.take() {
                    if normalize_for_compare(&held_dir) == normalize_for_compare(ldir) {
                        Some(held_lock)
                    } else {
                        drop(held_lock);
                        match VaultLock::acquire(ldir) {
                            Ok(lock) => Some(lock),
                            Err(kind) => {
                                let diag = VaultDiagnostic {
                                    kind,
                                    title: "Could not lock vault directory".to_string(),
                                    message: "Another Notebox process may already own this vault or permissions are denied."
                                        .to_string(),
                                    detail: format!("Lock folder: {}", ldir.display()),
                                    path: Some(vault_path.to_string_lossy().to_string()),
                                    config_path: config_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                                    can_retry: true,
                                };
                                return (
                                    None,
                                    blocked_payload(
                                        mode,
                                        &vault_path,
                                        config_path.as_deref(),
                                        legacy_vault_detected.as_deref(),
                                        runtime_cache_path.as_deref(),
                                        diag,
                                    ),
                                    None,
                                );
                            }
                        }
                    }
                } else {
                    match VaultLock::acquire(ldir) {
                        Ok(lock) => Some(lock),
                        Err(kind) => {
                            let diag = VaultDiagnostic {
                                kind,
                                title: "Could not lock vault directory".to_string(),
                                message: "Another Notebox process may already own this vault or permissions are denied."
                                    .to_string(),
                                detail: format!("Lock folder: {}", ldir.display()),
                                path: Some(vault_path.to_string_lossy().to_string()),
                                config_path: config_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                                can_retry: true,
                            };
                            return (
                                None,
                                blocked_payload(
                                    mode,
                                    &vault_path,
                                    config_path.as_deref(),
                                    legacy_vault_detected.as_deref(),
                                    runtime_cache_path.as_deref(),
                                    diag,
                                ),
                                None,
                            );
                        }
                    }
                }
            } else {
                drop(held_recovery_lock);
                None
            };

            if let Err(diag) = validate_existing_sqlite_db(&vault_path, config_path.as_deref()) {
                return (
                    None,
                    blocked_payload(
                        mode,
                        &vault_path,
                        config_path.as_deref(),
                        legacy_vault_detected.as_deref(),
                        runtime_cache_path.as_deref(),
                        diag,
                    ),
                    None,
                );
            }

            match Database::open_with_options(vault_path.clone(), allow_seed_defaults) {
                Ok(db) => {
                    if mode == VaultMode::Portable {
                        if let Some(ref cache_dir) = runtime_cache_path {
                            let _ = fs::create_dir_all(cache_dir);
                            let _ = fs::write(cache_dir.join(PORTABLE_INITIALIZED_MARKER), b"1");
                        }
                    }
                    if persist_config_after_open {
                        if let Some(ref cfg_path) = config_path {
                            let pointer = ConfigPointer {
                                schema_version: CONFIG_SCHEMA_VERSION,
                                vault_path: vault_path.to_string_lossy().to_string(),
                                previous_vault_path: None,
                                previous_vault_archived_at: None,
                                last_verified_at: Some(Utc::now().to_rfc3339()),
                            };
                            if let Err(err) = save_config_pointer_atomic(cfg_path, &pointer) {
                                let diag = VaultDiagnostic {
                                    kind: VaultDiagnosticKind::PermissionDenied,
                                    title: "Failed to persist storage configuration".to_string(),
                                    message: "Vault initialized, but config.json could not be written."
                                        .to_string(),
                                    detail: err,
                                    path: Some(vault_path.to_string_lossy().to_string()),
                                    config_path: Some(cfg_path.to_string_lossy().to_string()),
                                    can_retry: true,
                                };
                                return (
                                    None,
                                    blocked_payload(
                                        mode,
                                        &vault_path,
                                        Some(cfg_path),
                                        None,
                                        runtime_cache_path.as_deref(),
                                        diag,
                                    ),
                                    None,
                                );
                            }
                        }
                    }

                    let status = VaultStatusPayload {
                        connected: true,
                        mode,
                        vault_path: vault_path.to_string_lossy().to_string(),
                        config_path: config_path.map(|p| p.to_string_lossy().to_string()),
                        legacy_vault_detected: legacy_vault_detected
                            .map(|p| p.to_string_lossy().to_string()),
                        diagnostic: None,
                        previous_vault_path: previous_vault_path
                            .map(|p| p.to_string_lossy().to_string()),
                        migration_recovery_notice,
                        runtime_cache_path: runtime_cache_path
                            .map(|p| p.to_string_lossy().to_string()),
                    };
                    (Some(Arc::new(db)), status, acquired_lock)
                }
                Err(err) => {
                    let lower = err.to_ascii_lowercase();
                    let kind = if lower.contains("permission") || lower.contains("access denied") {
                        VaultDiagnosticKind::PermissionDenied
                    } else if lower.contains("readonly") || lower.contains("read-only") {
                        VaultDiagnosticKind::ReadOnlyDirectory
                    } else if is_drive_or_share_unavailable(&vault_path) {
                        VaultDiagnosticKind::UnavailableDrive
                    } else {
                        VaultDiagnosticKind::CorruptedDatabase
                    };
                    let diag = VaultDiagnostic {
                        kind,
                        title: "Failed to open vault database".to_string(),
                        message: "Notebox halted startup to prevent vault damage.".to_string(),
                        detail: err,
                        path: Some(vault_path.to_string_lossy().to_string()),
                        config_path: config_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                        can_retry: true,
                    };
                    (
                        None,
                        blocked_payload(
                            mode,
                            &vault_path,
                            config_path.as_deref(),
                            legacy_vault_detected.as_deref(),
                            runtime_cache_path.as_deref(),
                            diag,
                        ),
                        None,
                    )
                }
            }
        }
    }
}
