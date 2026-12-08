use crate::vault::config::{
    config_file_path, config_root_dir, default_installed_vault_dir, is_forbidden_vault_path,
    is_same_or_nested, load_config_pointer, migration_journal_path, normalize_for_compare,
    save_config_pointer_atomic, ConfigPointer, CONFIG_SCHEMA_VERSION,
};
use crate::vault::lock::VaultLock;
use crate::vault::resolver::VaultEnvironment;
use crate::vault::verify::{
    collect_table_row_counts, normalize_rel_path, verify_locked_notes_parity,
    verify_sqlite_database, verify_staged_vault, FileDigest, MigrationManifest, TableRowCounts,
};
use crate::vault::win32::{
    classify_io_error_kind, get_disk_free_space_bytes, is_drive_or_share_unavailable,
    is_onedrive_offline_placeholder, is_symlink_or_junction, probe_directory_writable,
    rename_dir_with_retries, replace_file_atomic,
};
use crate::vault::{VaultDiagnostic, VaultDiagnosticKind};
use chrono::Utc;
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use walkdir::WalkDir;

pub const JOURNAL_SCHEMA_VERSION: u32 = 1;
const MAX_STAGED_UTF16_LEN: usize = 240;
const DEST_SPACE_OVERHEAD_BYTES: u64 = 64 * 1024 * 1024;
const TEMP_SPACE_OVERHEAD_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationStage {
    Preflight,
    Staging,
    Verifying,
    Promoting,
    Committed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationJournal {
    pub schema_version: u32,
    pub migration_id: String,
    pub state: MigrationStage,
    pub source_path: String,
    pub staging_path: String,
    pub destination_path: String,
    pub started_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationErrorKind {
    EnvOverrideBlocked,
    PortableModeBlocked,
    AlreadyMigrated,
    InvalidSource,
    InvalidDestination,
    DestinationConflict,
    SymlinkOrJunctionDetected,
    OneDrivePlaceholderOffline,
    PathTooLong,
    InsufficientDiskSpace,
    LockUnavailable,
    SourceReadFailed,
    DestinationWriteFailed,
    CorruptedSourceDatabase,
    VerificationFailed,
    PromotionFailed,
    JournalError,
    RollbackError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationError {
    pub kind: MigrationErrorKind,
    pub message: String,
    pub detail: String,
}

impl MigrationError {
    pub fn new(kind: MigrationErrorKind, message: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            detail: detail.into(),
        }
    }

    pub fn display_string(&self) -> String {
        if self.detail.is_empty() {
            self.message.clone()
        } else {
            format!("{} ({})", self.message, self.detail)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationPreflightReport {
    pub can_migrate: bool,
    pub source_path: String,
    pub destination_path: String,
    pub config_path: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub db_size_bytes: u64,
    pub locked_note_count: usize,
    pub required_dest_bytes: u64,
    pub available_dest_bytes: u64,
    pub required_temp_bytes: u64,
    pub available_temp_bytes: u64,
    pub blocking_error: Option<MigrationError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationResult {
    pub migration_id: String,
    pub source_path: String,
    pub destination_path: String,
    pub config_path: String,
    pub files_copied: usize,
    pub total_bytes_verified: u64,
    pub locked_notes_verified: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackResult {
    pub restored_vault_path: String,
    pub archived_destination_path: Option<String>,
    pub config_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationRecoveryOutcome {
    NoJournal,
    CleanedOrphan {
        stage: MigrationStage,
        source_path: String,
    },
    CompletedPromotion {
        destination_path: String,
        source_path: String,
    },
    CleanedCommitted {
        destination_path: String,
    },
}

/// Fault-injection controls exclusively used by automated crash-recovery and rollback tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultPoint {
    SimulateCrashAfterPreflightJournal,
    SimulateCrashAfterStaging,
    SimulateCrashAfterVerifying,
    SimulateCrashAfterPromotingBeforeRename,
    SimulateCrashAfterRenameBeforeConfigCommit,
    SimulateCrashAfterConfigCommitBeforeJournalDelete,
    CorruptStagedFileBeforeVerify,
}

#[derive(Debug, Clone, Default)]
pub struct MigrationOptions {
    pub simulated_dest_free_bytes: Option<u64>,
    pub simulated_temp_free_bytes: Option<u64>,
    pub fault_point: Option<FaultPoint>,
}

pub fn locate_source_db(source_root: &Path) -> Option<PathBuf> {
    [
        source_root.join(".notebox").join("notebox.db"),
        source_root.join(".noteflow").join("noteflow.db"),
        source_root.join(".vellum").join("vellum.db"),
        source_root.join(".notebox").join("noteflow.db"),
    ]
    .into_iter()
    .find(|p| p.exists() && p.is_file())
}

pub fn locate_source_session(source_root: &Path) -> Option<PathBuf> {
    [
        source_root.join(".notebox").join("session.json"),
        source_root.join(".noteflow").join("session.json"),
        source_root.join(".vellum").join("session.json"),
    ]
    .into_iter()
    .find(|p| p.exists() && p.is_file())
}

fn find_nearest_existing_dir(path: &Path) -> Option<PathBuf> {
    let mut cursor = Some(path);
    while let Some(curr) = cursor {
        if curr.exists() {
            if curr.is_dir() {
                return Some(curr.to_path_buf());
            }
            return curr.parent().map(|p| p.to_path_buf());
        }
        cursor = curr.parent();
    }
    None
}

fn encode_sqlite_uri_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let mut encoded = String::with_capacity(trimmed.len() + 16);
    for ch in trimmed.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            '?' => encoded.push_str("%3F"),
            '#' => encoded.push_str("%23"),
            ' ' => encoded.push_str("%20"),
            _ => encoded.push(ch),
        }
    }
    if encoded.starts_with('/') {
        format!("file:{}", encoded)
    } else {
        format!("file:/{}", encoded)
    }
}

fn open_source_db_readonly(db_path: &Path) -> Result<Connection, MigrationError> {
    let wal_path = PathBuf::from(format!("{}-wal", db_path.display()));
    let wal_nonempty = fs::metadata(&wal_path).map(|m| m.len() > 0).unwrap_or(false);

    // When no uncommitted WAL frames exist, immutable=1 guarantees zero -wal/-shm sidecar creation in source.
    if !wal_nonempty {
        let uri = format!("{}?mode=ro&immutable=1", encode_sqlite_uri_path(db_path));
        if let Ok(conn) = Connection::open_with_flags(
            uri,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) {
            return Ok(conn);
        }
    }

    Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|primary_err| {
        if wal_nonempty {
            MigrationError::new(
                MigrationErrorKind::SourceReadFailed,
                "Unable to read source vault database with pending WAL changes",
                format!("{}: {}", db_path.display(), primary_err),
            )
        } else {
            MigrationError::new(
                MigrationErrorKind::SourceReadFailed,
                "Unable to open source SQLite database for reading",
                format!("{}: {}", db_path.display(), primary_err),
            )
        }
    })
}

fn inspect_source_database(db_path: &Path) -> Result<(Connection, TableRowCounts, usize, u64), MigrationError> {
    let conn = open_source_db_readonly(db_path)?;

    let qc: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|e| {
            MigrationError::new(
                MigrationErrorKind::CorruptedSourceDatabase,
                "Source database quick_check failed",
                format!("{}: {}", db_path.display(), e),
            )
        })?;
    if !qc.eq_ignore_ascii_case("ok") {
        return Err(MigrationError::new(
            MigrationErrorKind::CorruptedSourceDatabase,
            "Source database failed integrity check",
            format!("PRAGMA quick_check returned: {}", qc),
        ));
    }

    for required in ["folders", "notes", "tags", "note_tags", "smart_folders", "notes_fts"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1 AND type = 'table'",
                [required],
                |r| r.get(0),
            )
            .map_err(|e| {
                MigrationError::new(
                    MigrationErrorKind::CorruptedSourceDatabase,
                    "Failed inspecting source SQLite schema",
                    format!("{}: {}", db_path.display(), e),
                )
            })?;
        if exists == 0 {
            return Err(MigrationError::new(
                MigrationErrorKind::CorruptedSourceDatabase,
                "Source database is missing required tables",
                format!("Missing table '{}' in {}", required, db_path.display()),
            ));
        }
    }

    let counts = collect_table_row_counts(&conn).map_err(|e| {
        MigrationError::new(
            MigrationErrorKind::CorruptedSourceDatabase,
            "Failed reading table counts from source database",
            e,
        )
    })?;

    let locked_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM notes WHERE locked = 1", [], |r| r.get(0))
        .unwrap_or(0);

    let main_bytes = fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
    let wal_path = PathBuf::from(format!("{}-wal", db_path.display()));
    let wal_bytes = fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);

    Ok((conn, counts, locked_count.max(0) as usize, main_bytes.saturating_add(wal_bytes)))
}

fn should_skip_relative_copy_entry(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        ".vault.lock"
            | ".notebox/.vault.lock"
            | ".notebox/notebox.db"
            | ".notebox/notebox.db-wal"
            | ".notebox/notebox.db-shm"
            | ".notebox/noteflow.db"
            | ".notebox/noteflow.db-wal"
            | ".notebox/noteflow.db-shm"
            | ".noteflow/noteflow.db"
            | ".noteflow/noteflow.db-wal"
            | ".noteflow/noteflow.db-shm"
            | ".vellum/vellum.db"
            | ".vellum/vellum.db-wal"
            | ".vellum/vellum.db-shm"
            | ".notebox/session.json"
            | ".noteflow/session.json"
            | ".vellum/session.json"
    ) {
        return true;
    }
    let file_name = lower.rsplit('/').next().unwrap_or(&lower);
    file_name.ends_with(".tmp") || file_name.starts_with(".nb-write-probe-")
}

fn validate_staged_path_length(staging_base_hint: &Path, rel: &str) -> Result<(), MigrationError> {
    let projected = staging_base_hint.join(rel.replace('/', "\\"));
    let utf16_len = projected.as_os_str().to_string_lossy().encode_utf16().count();
    if utf16_len >= MAX_STAGED_UTF16_LEN {
        return Err(MigrationError::new(
            MigrationErrorKind::PathTooLong,
            "A file path inside the vault exceeds safe Windows path length limits",
            format!("Length={} (>= {}): {}", utf16_len, MAX_STAGED_UTF16_LEN, projected.display()),
        ));
    }
    Ok(())
}

fn write_journal_atomic(journal_path: &Path, journal: &MigrationJournal) -> Result<(), MigrationError> {
    let parent = journal_path.parent().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorKind::JournalError,
            "Invalid migration journal path",
            journal_path.display().to_string(),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MigrationError::new(
            MigrationErrorKind::JournalError,
            "Failed creating config directory for migration journal",
            e.to_string(),
        )
    })?;

    let payload = serde_json::to_string_pretty(journal).map_err(|e| {
        MigrationError::new(
            MigrationErrorKind::JournalError,
            "Failed serializing migration journal",
            e.to_string(),
        )
    })?;

    let tmp_path = parent.join(format!(
        ".migration-journal.{}.tmp",
        &Uuid::new_v4().simple().to_string()[..8]
    ));

    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
            .map_err(|e| {
                MigrationError::new(
                    MigrationErrorKind::JournalError,
                    "Failed creating temporary migration journal",
                    e.to_string(),
                )
            })?;
        f.write_all(payload.as_bytes()).map_err(|e| {
            MigrationError::new(
                MigrationErrorKind::JournalError,
                "Failed writing temporary migration journal",
                e.to_string(),
            )
        })?;
        f.sync_all().map_err(|e| {
            MigrationError::new(
                MigrationErrorKind::JournalError,
                "Failed syncing migration journal to disk",
                e.to_string(),
            )
        })?;
    }

    replace_file_atomic(&tmp_path, journal_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        MigrationError::new(
            MigrationErrorKind::JournalError,
            "Failed committing migration journal atomically",
            e.to_string(),
        )
    })?;

    Ok(())
}

fn read_journal(journal_path: &Path) -> Result<MigrationJournal, String> {
    let raw = fs::read_to_string(journal_path)
        .map_err(|e| format!("Failed reading {}: {}", journal_path.display(), e))?;
    let journal: MigrationJournal = serde_json::from_str(&raw)
        .map_err(|e| format!("Malformed journal {}: {}", journal_path.display(), e))?;
    if journal.schema_version != JOURNAL_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported journal schema_version {} (expected {})",
            journal.schema_version, JOURNAL_SCHEMA_VERSION
        ));
    }
    if journal.migration_id.trim().is_empty()
        || journal.source_path.trim().is_empty()
        || journal.staging_path.trim().is_empty()
        || journal.destination_path.trim().is_empty()
    {
        return Err("Migration journal contains empty required path/id fields".to_string());
    }
    Ok(journal)
}

fn is_valid_sibling_staging_path(staging: &Path, config_root: &Path) -> bool {
    let Some(parent) = staging.parent() else {
        return false;
    };
    let Some(name) = staging.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    normalize_for_compare(parent) == normalize_for_compare(config_root)
        && name.starts_with(".nb-mig-")
}

fn cleanup_staging_and_journal(staging_path: &Path, journal_path: &Path) {
    if staging_path.exists() {
        let _ = fs::remove_dir_all(staging_path);
    }
    if journal_path.exists() {
        let _ = fs::remove_file(journal_path);
    }
}

fn preflight_error_report(
    source_path: &Path,
    destination_path: &Path,
    config_path: &Path,
    err: MigrationError,
) -> MigrationPreflightReport {
    MigrationPreflightReport {
        can_migrate: false,
        source_path: source_path.to_string_lossy().to_string(),
        destination_path: destination_path.to_string_lossy().to_string(),
        config_path: config_path.to_string_lossy().to_string(),
        file_count: 0,
        total_bytes: 0,
        db_size_bytes: 0,
        locked_note_count: 0,
        required_dest_bytes: 0,
        available_dest_bytes: 0,
        required_temp_bytes: 0,
        available_temp_bytes: 0,
        blocking_error: Some(err),
    }
}

pub fn default_destination_vault(env: &VaultEnvironment) -> Option<PathBuf> {
    env.local_data_dir.as_deref().map(default_installed_vault_dir)
}

pub fn preflight_migration(
    env: &VaultEnvironment,
    source_path: &Path,
    destination_path: &Path,
    options: &MigrationOptions,
) -> MigrationPreflightReport {
    let local_data_dir = env.local_data_dir.as_deref();
    let roaming_data_dir = env.roaming_data_dir.as_deref();
    let cfg_path = local_data_dir
        .map(config_file_path)
        .unwrap_or_else(|| PathBuf::from("NoteboxData").join("config.json"));

    if crate::vault::portable::is_portable_active(
        env.exe_dir.as_deref(),
        env.env_vault_override.as_deref(),
        env.allow_portable_override,
    ) {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::PortableModeBlocked,
                "Vault migration is disabled in Portable Mode",
                "Portable Mode is isolated to <exe_dir>\\vault\\.",
            ),
        );
    }

    if let Some(ref raw_override) = env.env_vault_override {
        if !raw_override.trim().is_empty() {
            return preflight_error_report(
                source_path,
                destination_path,
                &cfg_path,
                MigrationError::new(
                    MigrationErrorKind::EnvOverrideBlocked,
                    "Vault migration is disabled while NOTEBOX_VAULT_DIR override is active",
                    format!("NOTEBOX_VAULT_DIR={}", raw_override.trim()),
                ),
            );
        }
    }

    let Some(local_dir) = local_data_dir else {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidDestination,
                "Local application data directory is unavailable",
                "Cannot resolve %LOCALAPPDATA%\\NoteboxData",
            ),
        );
    };

    if !source_path.is_absolute() {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidSource,
                "Source vault path must be absolute",
                source_path.display().to_string(),
            ),
        );
    }

    if !destination_path.is_absolute() {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidDestination,
                "Destination vault path must be absolute",
                destination_path.display().to_string(),
            ),
        );
    }

    if let Some(reason) = is_forbidden_vault_path(destination_path, Some(local_dir), roaming_data_dir) {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidDestination,
                "Destination vault path points inside a protected or uninstall-managed folder",
                format!("{} -> {}", destination_path.display(), reason),
            ),
        );
    }

    if is_drive_or_share_unavailable(source_path) {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidSource,
                "Source vault drive or share is unavailable",
                source_path.display().to_string(),
            ),
        );
    }

    if is_drive_or_share_unavailable(destination_path) {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidDestination,
                "Destination drive or share is unavailable",
                destination_path.display().to_string(),
            ),
        );
    }

    if let Ok(Some(existing_ptr)) = load_config_pointer(&cfg_path, Some(local_dir), roaming_data_dir) {
        if normalize_for_compare(Path::new(&existing_ptr.vault_path))
            == normalize_for_compare(destination_path)
        {
            return preflight_error_report(
                source_path,
                destination_path,
                &cfg_path,
                MigrationError::new(
                    MigrationErrorKind::AlreadyMigrated,
                    "Vault is already configured at the target installed location",
                    destination_path.display().to_string(),
                ),
            );
        }
    }

    if !source_path.exists() || !source_path.is_dir() {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidSource,
                "Source vault directory does not exist",
                source_path.display().to_string(),
            ),
        );
    }

    match is_symlink_or_junction(source_path) {
        Ok(true) => {
            return preflight_error_report(
                source_path,
                destination_path,
                &cfg_path,
                MigrationError::new(
                    MigrationErrorKind::SymlinkOrJunctionDetected,
                    "Source vault root cannot be a symlink or NTFS junction",
                    source_path.display().to_string(),
                ),
            );
        }
        Ok(false) => {}
        Err(e) => {
            return preflight_error_report(
                source_path,
                destination_path,
                &cfg_path,
                MigrationError::new(
                    MigrationErrorKind::SourceReadFailed,
                    "Unable to inspect source vault attributes",
                    format!("{}: {}", source_path.display(), e),
                ),
            );
        }
    }

    if is_same_or_nested(source_path, destination_path)
        || is_same_or_nested(destination_path, source_path)
    {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::InvalidDestination,
                "Source and destination vault folders cannot overlap or be nested inside one another",
                format!("src={} dst={}", source_path.display(), destination_path.display()),
            ),
        );
    }

    // Strict conflict check: existing destination MUST be empty or absent
    if destination_path.exists() {
        if !destination_path.is_dir() {
            return preflight_error_report(
                source_path,
                destination_path,
                &cfg_path,
                MigrationError::new(
                    MigrationErrorKind::DestinationConflict,
                    "Destination path already exists as a file",
                    destination_path.display().to_string(),
                ),
            );
        }
        match fs::read_dir(destination_path) {
            Ok(mut entries) => {
                if entries.next().is_some() {
                    return preflight_error_report(
                        source_path,
                        destination_path,
                        &cfg_path,
                        MigrationError::new(
                            MigrationErrorKind::DestinationConflict,
                            "Destination vault directory already exists and is non-empty",
                            format!(
                                "Refused to overwrite existing destination contents at {}",
                                destination_path.display()
                            ),
                        ),
                    );
                }
            }
            Err(e) => {
                return preflight_error_report(
                    source_path,
                    destination_path,
                    &cfg_path,
                    MigrationError::new(
                        MigrationErrorKind::DestinationWriteFailed,
                        "Unable to inspect destination directory",
                        format!("{}: {}", destination_path.display(), e),
                    ),
                );
            }
        }
    }

    // Verify destination parent (or destination itself if existing empty dir) is writable before staging
    let write_probe_target = if destination_path.exists() {
        Some(destination_path.to_path_buf())
    } else {
        find_nearest_existing_dir(destination_path)
    };
    let Some(probe_dir) = write_probe_target else {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::DestinationWriteFailed,
                "No existing writable parent directory found for destination",
                destination_path.display().to_string(),
            ),
        );
    };
    if let Err(kind) = probe_directory_writable(&probe_dir) {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::DestinationWriteFailed,
                "Destination storage directory is not writable",
                format!("{} ({:?})", probe_dir.display(), kind),
            ),
        );
    }

    // Verify config_root is also writable for sibling staging + config.json
    let cfg_root = config_root_dir(local_dir);
    let cfg_probe_dir = find_nearest_existing_dir(&cfg_root).unwrap_or_else(|| cfg_root.clone());
    if let Err(kind) = probe_directory_writable(&cfg_probe_dir) {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::DestinationWriteFailed,
                "Configuration directory is not writable",
                format!("{} ({:?})", cfg_probe_dir.display(), kind),
            ),
        );
    }

    // Read-only DB inspection
    let Some(source_db) = locate_source_db(source_path) else {
        return preflight_error_report(
            source_path,
            destination_path,
            &cfg_path,
            MigrationError::new(
                MigrationErrorKind::CorruptedSourceDatabase,
                "Source vault does not contain a valid SQLite database",
                format!("Checked .notebox/.noteflow/.vellum under {}", source_path.display()),
            ),
        );
    };

    let (_conn, _counts, locked_note_count, db_size_bytes) = match inspect_source_database(&source_db) {
        Ok(info) => info,
        Err(err) => return preflight_error_report(source_path, destination_path, &cfg_path, err),
    };

    // Reserve conservative 12-char staging suffix in length budget check
    let staging_budget_prefix = cfg_root.join(".nb-mig-00000000");

    let mut file_count: usize = 0;
    let mut total_bytes: u64 = 0;
    for entry_res in WalkDir::new(source_path).follow_links(false) {
        let entry = match entry_res {
            Ok(e) => e,
            Err(err) => {
                return preflight_error_report(
                    source_path,
                    destination_path,
                    &cfg_path,
                    MigrationError::new(
                        MigrationErrorKind::SourceReadFailed,
                        "Failed reading entry inside source vault",
                        err.to_string(),
                    ),
                );
            }
        };

        let path = entry.path();
        if path == source_path {
            continue;
        }

        let sym_meta = match fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) => {
                return preflight_error_report(
                    source_path,
                    destination_path,
                    &cfg_path,
                    MigrationError::new(
                        MigrationErrorKind::SourceReadFailed,
                        "Failed reading file metadata inside source vault",
                        format!("{}: {}", path.display(), e),
                    ),
                );
            }
        };

        if is_onedrive_offline_placeholder(&sym_meta) {
            return preflight_error_report(
                source_path,
                destination_path,
                &cfg_path,
                MigrationError::new(
                    MigrationErrorKind::OneDrivePlaceholderOffline,
                    "Source vault contains cloud-only OneDrive placeholder files",
                    format!(
                        "Set 'Always keep on this device' before migrating: {}",
                        path.display()
                    ),
                ),
            );
        }

        if is_symlink_or_junction(path).unwrap_or(false) {
            return preflight_error_report(
                source_path,
                destination_path,
                &cfg_path,
                MigrationError::new(
                    MigrationErrorKind::SymlinkOrJunctionDetected,
                    "Source vault contains a symlink or NTFS junction which cannot be safely migrated",
                    path.display().to_string(),
                ),
            );
        }

        let rel = match normalize_rel_path(source_path, path) {
            Ok(r) => r,
            Err(e) => {
                return preflight_error_report(
                    source_path,
                    destination_path,
                    &cfg_path,
                    MigrationError::new(MigrationErrorKind::SourceReadFailed, "Invalid relative path", e),
                );
            }
        };

        if should_skip_relative_copy_entry(&rel) {
            continue;
        }

        if let Err(err) = validate_staged_path_length(&staging_budget_prefix, &rel) {
            return preflight_error_report(source_path, destination_path, &cfg_path, err);
        }

        if sym_meta.is_file() {
            if let Err(e) = File::open(path) {
                return preflight_error_report(
                    source_path,
                    destination_path,
                    &cfg_path,
                    MigrationError::new(
                        MigrationErrorKind::SourceReadFailed,
                        "Source vault file cannot be opened for reading",
                        format!("{}: {}", path.display(), e),
                    ),
                );
            }
            file_count += 1;
            total_bytes = total_bytes.saturating_add(sym_meta.len());
        }
    }

    if locate_source_session(source_path).is_some() {
        if let Err(err) = validate_staged_path_length(&staging_budget_prefix, ".notebox/session.json") {
            return preflight_error_report(source_path, destination_path, &cfg_path, err);
        }
    }

    let required_dest_bytes = total_bytes
        .saturating_add(db_size_bytes)
        .saturating_add((total_bytes.saturating_add(db_size_bytes)) / 4)
        .saturating_add(DEST_SPACE_OVERHEAD_BYTES);
    let required_temp_bytes = db_size_bytes
        .saturating_mul(2)
        .saturating_add(TEMP_SPACE_OVERHEAD_BYTES);

    let available_dest_bytes = match options.simulated_dest_free_bytes {
        Some(v) => v,
        None => match get_disk_free_space_bytes(&probe_dir) {
            Ok(v) => v,
            Err(e) => {
                return preflight_error_report(
                    source_path,
                    destination_path,
                    &cfg_path,
                    MigrationError::new(
                        MigrationErrorKind::DestinationWriteFailed,
                        "Unable to query destination disk free space",
                        e.to_string(),
                    ),
                );
            }
        },
    };

    if available_dest_bytes < required_dest_bytes {
        return MigrationPreflightReport {
            can_migrate: false,
            source_path: source_path.to_string_lossy().to_string(),
            destination_path: destination_path.to_string_lossy().to_string(),
            config_path: cfg_path.to_string_lossy().to_string(),
            file_count,
            total_bytes,
            db_size_bytes,
            locked_note_count,
            required_dest_bytes,
            available_dest_bytes,
            required_temp_bytes,
            available_temp_bytes: 0,
            blocking_error: Some(MigrationError::new(
                MigrationErrorKind::InsufficientDiskSpace,
                "Not enough free disk space on the destination volume",
                format!(
                    "Required {} bytes, available {} bytes",
                    required_dest_bytes, available_dest_bytes
                ),
            )),
        };
    }

    let temp_dir = std::env::temp_dir();
    let available_temp_bytes = match options.simulated_temp_free_bytes {
        Some(v) => v,
        None => get_disk_free_space_bytes(&temp_dir).unwrap_or(available_dest_bytes),
    };

    if available_temp_bytes < required_temp_bytes {
        return MigrationPreflightReport {
            can_migrate: false,
            source_path: source_path.to_string_lossy().to_string(),
            destination_path: destination_path.to_string_lossy().to_string(),
            config_path: cfg_path.to_string_lossy().to_string(),
            file_count,
            total_bytes,
            db_size_bytes,
            locked_note_count,
            required_dest_bytes,
            available_dest_bytes,
            required_temp_bytes,
            available_temp_bytes,
            blocking_error: Some(MigrationError::new(
                MigrationErrorKind::InsufficientDiskSpace,
                "Not enough free temporary disk space for SQLite snapshot",
                format!(
                    "Required {} bytes in TEMP, available {} bytes",
                    required_temp_bytes, available_temp_bytes
                ),
            )),
        };
    }

    MigrationPreflightReport {
        can_migrate: true,
        source_path: source_path.to_string_lossy().to_string(),
        destination_path: destination_path.to_string_lossy().to_string(),
        config_path: cfg_path.to_string_lossy().to_string(),
        file_count,
        total_bytes,
        db_size_bytes,
        locked_note_count,
        required_dest_bytes,
        available_dest_bytes,
        required_temp_bytes,
        available_temp_bytes,
        blocking_error: None,
    }
}

fn copy_file_streaming_sha256(src: &Path, dst: &Path) -> io::Result<FileDigest> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut reader = File::open(src)?;
    let src_meta = reader.metadata()?;
    let mut writer = OpenOptions::new().write(true).create_new(true).open(dst)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut size: u64 = 0;

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        size += n as u64;
    }

    writer.sync_all()?;
    if let Ok(mtime) = src_meta.modified() {
        let _ = writer.set_modified(mtime);
    }

    let digest: [u8; 32] = hasher.finalize().into();
    Ok(FileDigest { size, sha256: digest })
}

fn copy_vault_contents_to_staging(
    source_root: &Path,
    staging_root: &Path,
) -> Result<MigrationManifest, MigrationError> {
    let mut manifest = MigrationManifest::default();

    for entry_res in WalkDir::new(source_root).follow_links(false) {
        let entry = entry_res.map_err(|e| {
            MigrationError::new(
                MigrationErrorKind::SourceReadFailed,
                "Failed walking source vault during copy",
                e.to_string(),
            )
        })?;
        let src_path = entry.path();
        if src_path == source_root {
            continue;
        }

        let sym_meta = fs::symlink_metadata(src_path).map_err(|e| {
            MigrationError::new(
                MigrationErrorKind::SourceReadFailed,
                "Failed inspecting source entry",
                format!("{}: {}", src_path.display(), e),
            )
        })?;

        if is_onedrive_offline_placeholder(&sym_meta) {
            return Err(MigrationError::new(
                MigrationErrorKind::OneDrivePlaceholderOffline,
                "Cloud-only OneDrive placeholder encountered during copy",
                src_path.display().to_string(),
            ));
        }

        if is_symlink_or_junction(src_path).unwrap_or(false) {
            return Err(MigrationError::new(
                MigrationErrorKind::SymlinkOrJunctionDetected,
                "Symlink or NTFS junction encountered during copy",
                src_path.display().to_string(),
            ));
        }

        let rel = normalize_rel_path(source_root, src_path).map_err(|e| {
            MigrationError::new(MigrationErrorKind::SourceReadFailed, "Invalid relative path", e)
        })?;

        if should_skip_relative_copy_entry(&rel) {
            continue;
        }

        validate_staged_path_length(staging_root, &rel)?;
        let dst_path = staging_root.join(rel.replace('/', "\\"));

        if sym_meta.is_dir() {
            // Preserve empty folders cleanly, omitting empty legacy .noteflow/.vellum dirs
            let lower_rel = rel.to_ascii_lowercase();
            if lower_rel == ".noteflow" || lower_rel == ".vellum" {
                continue;
            }
            fs::create_dir_all(&dst_path).map_err(|e| {
                MigrationError::new(
                    MigrationErrorKind::DestinationWriteFailed,
                    "Failed creating folder in staging directory",
                    format!("{}: {}", dst_path.display(), e),
                )
            })?;
            continue;
        }

        if sym_meta.is_file() {
            let digest = copy_file_streaming_sha256(src_path, &dst_path).map_err(|e| {
                // Distinguish read failure vs destination write error cleanly
                let kind = if File::open(src_path).is_err() {
                    MigrationErrorKind::SourceReadFailed
                } else {
                    MigrationErrorKind::DestinationWriteFailed
                };
                MigrationError::new(
                    kind,
                    "Failed copying vault file into staging directory",
                    format!("{} -> {}: {}", src_path.display(), dst_path.display(), e),
                )
            })?;
            manifest.total_bytes = manifest.total_bytes.saturating_add(digest.size);
            manifest.files.insert(rel, digest);
        }
    }

    if let Some(src_session) = locate_source_session(source_root) {
        let dst_session = staging_root.join(".notebox").join("session.json");
        let digest = copy_file_streaming_sha256(&src_session, &dst_session).map_err(|e| {
            MigrationError::new(
                MigrationErrorKind::DestinationWriteFailed,
                "Failed normalizing session.json into staging directory",
                format!("{} -> {}: {}", src_session.display(), dst_session.display(), e),
            )
        })?;
        manifest.total_bytes = manifest.total_bytes.saturating_add(digest.size);
        manifest
            .files
            .insert(".notebox/session.json".to_string(), digest);
    }

    Ok(manifest)
}

fn ensure_destination_empty_and_removable(dst: &Path) -> Result<(), MigrationError> {
    if !dst.exists() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                MigrationError::new(
                    MigrationErrorKind::PromotionFailed,
                    "Failed creating destination parent folder",
                    e.to_string(),
                )
            })?;
        }
        return Ok(());
    }
    if !dst.is_dir() {
        return Err(MigrationError::new(
            MigrationErrorKind::DestinationConflict,
            "Destination exists and is not a directory",
            dst.display().to_string(),
        ));
    }
    let mut entries = fs::read_dir(dst).map_err(|e| {
        MigrationError::new(
            MigrationErrorKind::DestinationConflict,
            "Unable to verify empty destination before promotion",
            e.to_string(),
        )
    })?;
    if entries.next().is_some() {
        return Err(MigrationError::new(
            MigrationErrorKind::DestinationConflict,
            "Destination directory became non-empty prior to promotion",
            dst.display().to_string(),
        ));
    }
    fs::remove_dir(dst).map_err(|e| {
        MigrationError::new(
            MigrationErrorKind::PromotionFailed,
            "Failed removing empty placeholder directory at destination",
            e.to_string(),
        )
    })?;
    Ok(())
}

pub fn execute_migration(
    env: &VaultEnvironment,
    source_path: &Path,
    destination_path: &Path,
    existing_lock: Option<&VaultLock>,
) -> Result<MigrationResult, MigrationError> {
    execute_migration_with_options(
        env,
        source_path,
        destination_path,
        existing_lock,
        &MigrationOptions::default(),
    )
}

pub fn execute_migration_with_options(
    env: &VaultEnvironment,
    source_path: &Path,
    destination_path: &Path,
    existing_lock: Option<&VaultLock>,
    options: &MigrationOptions,
) -> Result<MigrationResult, MigrationError> {
    let local_dir = env.local_data_dir.as_deref().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorKind::InvalidDestination,
            "Local application data directory is unavailable",
            "Cannot resolve %LOCALAPPDATA%\\NoteboxData",
        )
    })?;

    let preflight = preflight_migration(env, source_path, destination_path, options);
    if let Some(err) = preflight.blocking_error {
        return Err(err);
    }

    let cfg_root = config_root_dir(local_dir);
    let _owned_lock = if existing_lock.is_none() {
        Some(VaultLock::acquire(&cfg_root).map_err(|kind| {
            MigrationError::new(
                MigrationErrorKind::LockUnavailable,
                "Could not acquire exclusive vault lock before migration",
                format!("{} ({:?})", cfg_root.display(), kind),
            )
        })?)
    } else {
        None
    };

    let journal_path = migration_journal_path(local_dir);
    if journal_path.exists() {
        return Err(MigrationError::new(
            MigrationErrorKind::JournalError,
            "An unresolved migration journal already exists",
            format!("Recover existing journal before starting a new migration: {}", journal_path.display()),
        ));
    }

    let migration_id = Uuid::new_v4().simple().to_string()[..8].to_string();
    let staging_path = cfg_root.join(format!(".nb-mig-{}", migration_id));
    let cfg_path = config_file_path(local_dir);

    let mut journal = MigrationJournal {
        schema_version: JOURNAL_SCHEMA_VERSION,
        migration_id: migration_id.clone(),
        state: MigrationStage::Preflight,
        source_path: source_path.to_string_lossy().to_string(),
        staging_path: staging_path.to_string_lossy().to_string(),
        destination_path: destination_path.to_string_lossy().to_string(),
        started_at: Utc::now().to_rfc3339(),
    };

    write_journal_atomic(&journal_path, &journal)?;
    if options.fault_point == Some(FaultPoint::SimulateCrashAfterPreflightJournal) {
        return Err(MigrationError::new(
            MigrationErrorKind::JournalError,
            "Simulated crash right after preflight journal creation",
            journal_path.display().to_string(),
        ));
    }

    // Stage 2: Create staging directory & advance journal to Staging
    if let Err(e) = fs::create_dir_all(staging_path.join(".notebox")) {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(MigrationError::new(
            MigrationErrorKind::DestinationWriteFailed,
            "Failed creating sibling staging directory",
            format!("{}: {}", staging_path.display(), e),
        ));
    }
    if let Err(e) = fs::create_dir_all(staging_path.join(".assets").join("images")) {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(MigrationError::new(
            MigrationErrorKind::DestinationWriteFailed,
            "Failed creating staged image assets directory",
            e.to_string(),
        ));
    }

    journal.state = MigrationStage::Staging;
    if let Err(e) = write_journal_atomic(&journal_path, &journal) {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(e);
    }

    // Non-mutating SQLite snapshot via VACUUM INTO ?1
    let source_db = locate_source_db(source_path).ok_or_else(|| {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        MigrationError::new(
            MigrationErrorKind::CorruptedSourceDatabase,
            "Source SQLite database missing during snapshot",
            source_path.display().to_string(),
        )
    })?;

    let (source_conn, expected_counts, _, _) = match inspect_source_database(&source_db) {
        Ok(v) => v,
        Err(e) => {
            cleanup_staging_and_journal(&staging_path, &journal_path);
            return Err(e);
        }
    };

    let staged_db_path = staging_path.join(".notebox").join("notebox.db");
    let staged_db_str = staged_db_path.to_string_lossy().to_string();
    if let Err(e) = source_conn.execute("VACUUM INTO ?1", params![staged_db_str]) {
        drop(source_conn);
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(MigrationError::new(
            MigrationErrorKind::DestinationWriteFailed,
            "SQLite VACUUM INTO staging snapshot failed",
            e.to_string(),
        ));
    }
    drop(source_conn);

    // Stage 4: Streaming SHA-256 copy of all notes, locked notes (opaque), assets, and session
    let manifest = match copy_vault_contents_to_staging(source_path, &staging_path) {
        Ok(m) => m,
        Err(e) => {
            cleanup_staging_and_journal(&staging_path, &journal_path);
            return Err(e);
        }
    };

    if options.fault_point == Some(FaultPoint::SimulateCrashAfterStaging) {
        return Err(MigrationError::new(
            MigrationErrorKind::JournalError,
            "Simulated crash during staging phase",
            staging_path.display().to_string(),
        ));
    }

    if options.fault_point == Some(FaultPoint::CorruptStagedFileBeforeVerify) {
        if let Some((first_rel, _)) = manifest.files.iter().next() {
            let target = staging_path.join(first_rel.replace('/', "\\"));
            let _ = fs::write(&target, b"TAMPERED_STAGING_CONTENT");
        }
    }

    // Stage 5: Verification Gate
    journal.state = MigrationStage::Verifying;
    if let Err(e) = write_journal_atomic(&journal_path, &journal) {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(e);
    }

    if options.fault_point == Some(FaultPoint::SimulateCrashAfterVerifying) {
        return Err(MigrationError::new(
            MigrationErrorKind::VerificationFailed,
            "Simulated crash during verification phase",
            staging_path.display().to_string(),
        ));
    }

    let verification = match verify_staged_vault(source_path, &staging_path, &manifest, &expected_counts) {
        Ok(summary) => summary,
        Err(err) => {
            cleanup_staging_and_journal(&staging_path, &journal_path);
            return Err(MigrationError::new(
                MigrationErrorKind::VerificationFailed,
                "Migrated staging verification failed; staging rolled back safely with source untouched",
                err,
            ));
        }
    };

    // Stage 6: Atomic Promotion
    journal.state = MigrationStage::Promoting;
    if let Err(e) = write_journal_atomic(&journal_path, &journal) {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(e);
    }

    if options.fault_point == Some(FaultPoint::SimulateCrashAfterPromotingBeforeRename) {
        return Err(MigrationError::new(
            MigrationErrorKind::PromotionFailed,
            "Simulated crash in promoting state before atomic rename",
            staging_path.display().to_string(),
        ));
    }

    if let Err(e) = ensure_destination_empty_and_removable(destination_path) {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(e);
    }

    if let Err(e) = rename_dir_with_retries(&staging_path, destination_path) {
        cleanup_staging_and_journal(&staging_path, &journal_path);
        return Err(MigrationError::new(
            MigrationErrorKind::PromotionFailed,
            "Failed atomically promoting verified staging directory to destination",
            format!("{} -> {}: {}", staging_path.display(), destination_path.display(), e),
        ));
    }

    if options.fault_point == Some(FaultPoint::SimulateCrashAfterRenameBeforeConfigCommit) {
        return Err(MigrationError::new(
            MigrationErrorKind::PromotionFailed,
            "Simulated crash after promoting vault directory before committing config.json",
            destination_path.display().to_string(),
        ));
    }

    let pointer = ConfigPointer {
        schema_version: CONFIG_SCHEMA_VERSION,
        vault_path: destination_path.to_string_lossy().to_string(),
        previous_vault_path: Some(source_path.to_string_lossy().to_string()),
        previous_vault_archived_at: Some(Utc::now().to_rfc3339()),
        last_verified_at: Some(Utc::now().to_rfc3339()),
    };

    if let Err(e) = save_config_pointer_atomic(&cfg_path, &pointer) {
        // Promotion already moved staging -> destination; preserve journal for startup recovery rather than deleting destination!
        return Err(MigrationError::new(
            MigrationErrorKind::PromotionFailed,
            "Promoted vault directory cleanly, but config.json commit failed",
            e,
        ));
    }

    journal.state = MigrationStage::Committed;
    let _ = write_journal_atomic(&journal_path, &journal);

    if options.fault_point == Some(FaultPoint::SimulateCrashAfterConfigCommitBeforeJournalDelete) {
        return Err(MigrationError::new(
            MigrationErrorKind::JournalError,
            "Simulated crash after committing config.json before journal cleanup",
            journal_path.display().to_string(),
        ));
    }

    let _ = fs::remove_file(&journal_path);

    Ok(MigrationResult {
        migration_id,
        source_path: source_path.to_string_lossy().to_string(),
        destination_path: destination_path.to_string_lossy().to_string(),
        config_path: cfg_path.to_string_lossy().to_string(),
        files_copied: verification.verified_files,
        total_bytes_verified: verification.verified_bytes,
        locked_notes_verified: verification.locked_notes_verified,
    })
}

fn build_interrupted_diag(
    title: impl Into<String>,
    message: impl Into<String>,
    detail: impl Into<String>,
    path: Option<String>,
    cfg_path: &Path,
) -> VaultDiagnostic {
    VaultDiagnostic {
        kind: VaultDiagnosticKind::InterruptedMigration,
        title: title.into(),
        message: message.into(),
        detail: detail.into(),
        path,
        config_path: Some(cfg_path.to_string_lossy().to_string()),
        can_retry: true,
    }
}

/// Deterministic crash-recovery routine executed BEFORE opening any vault DB when `.migration-journal.json` exists.
pub fn recover_interrupted_migration(
    env: &VaultEnvironment,
    existing_lock: Option<&VaultLock>,
) -> Result<MigrationRecoveryOutcome, VaultDiagnostic> {
    let Some(local_dir) = env.local_data_dir.as_deref() else {
        return Ok(MigrationRecoveryOutcome::NoJournal);
    };
    let cfg_root = config_root_dir(local_dir);
    let cfg_path = config_file_path(local_dir);
    let journal_path = migration_journal_path(local_dir);

    if !journal_path.exists() {
        return Ok(MigrationRecoveryOutcome::NoJournal);
    }

    let _owned_lock = if existing_lock.is_none() {
        Some(VaultLock::acquire(&cfg_root).map_err(|kind| VaultDiagnostic {
            kind,
            title: "Could not lock migration control directory".to_string(),
            message: "Another Notebox instance may be running migration recovery.".to_string(),
            detail: format!("Lock folder: {}", cfg_root.display()),
            path: Some(default_installed_vault_dir(local_dir).to_string_lossy().to_string()),
            config_path: Some(cfg_path.to_string_lossy().to_string()),
            can_retry: true,
        })?)
    } else {
        None
    };

    let journal = match read_journal(&journal_path) {
        Ok(j) => j,
        Err(detail) => {
            return Err(build_interrupted_diag(
                "Interrupted vault migration detected",
                "Migration journal is incomplete or malformed. Inspect or remove the unresolved journal safely before continuing.",
                detail,
                Some(default_installed_vault_dir(local_dir).to_string_lossy().to_string()),
                &cfg_path,
            ));
        }
    };

    let staging_path = PathBuf::from(journal.staging_path.trim());
    let dest_path = PathBuf::from(journal.destination_path.trim());
    let source_path = PathBuf::from(journal.source_path.trim());

    if !is_valid_sibling_staging_path(&staging_path, &cfg_root) {
        return Err(build_interrupted_diag(
            "Invalid migration staging location in journal",
            "Refused to clean an unrecognized staging folder outside NoteboxData.",
            format!("staging_path={}", staging_path.display()),
            Some(dest_path.to_string_lossy().to_string()),
            &cfg_path,
        ));
    }

    match journal.state {
        MigrationStage::Preflight | MigrationStage::Staging | MigrationStage::Verifying => {
            cleanup_staging_and_journal(&staging_path, &journal_path);
            Ok(MigrationRecoveryOutcome::CleanedOrphan {
                stage: journal.state,
                source_path: journal.source_path,
            })
        }
        MigrationStage::Promoting => {
            let staging_exists = staging_path.exists();
            let dest_non_empty = dest_path.exists()
                && fs::read_dir(&dest_path)
                    .map(|mut it| it.next().is_some())
                    .unwrap_or(true);

            if staging_exists && !dest_non_empty {
                cleanup_staging_and_journal(&staging_path, &journal_path);
                Ok(MigrationRecoveryOutcome::CleanedOrphan {
                    stage: MigrationStage::Promoting,
                    source_path: journal.source_path,
                })
            } else if !staging_exists && dest_non_empty {
                let dest_db = dest_path.join(".notebox").join("notebox.db");
                if let Err(err) = verify_sqlite_database(&dest_db, None) {
                    return Err(build_interrupted_diag(
                        "Promoted vault failed recovery verification",
                        "Migration stopped during promotion and the destination database failed integrity checks.",
                        err,
                        Some(dest_path.to_string_lossy().to_string()),
                        &cfg_path,
                    ));
                }
                if source_path.exists() {
                    if let Err(err) = verify_locked_notes_parity(&source_path, &dest_path, &dest_db) {
                        return Err(build_interrupted_diag(
                            "Promoted vault locked-note parity failed",
                            "Recovery could not verify all locked notes against the preserved source vault.",
                            err,
                            Some(dest_path.to_string_lossy().to_string()),
                            &cfg_path,
                        ));
                    }
                }
                let pointer = ConfigPointer {
                    schema_version: CONFIG_SCHEMA_VERSION,
                    vault_path: dest_path.to_string_lossy().to_string(),
                    previous_vault_path: Some(source_path.to_string_lossy().to_string()),
                    previous_vault_archived_at: Some(Utc::now().to_rfc3339()),
                    last_verified_at: Some(Utc::now().to_rfc3339()),
                };
                if let Err(err) = save_config_pointer_atomic(&cfg_path, &pointer) {
                    return Err(build_interrupted_diag(
                        "Failed completing config pointer during recovery",
                        "Promoted destination is valid, but config.json could not be updated.",
                        err,
                        Some(dest_path.to_string_lossy().to_string()),
                        &cfg_path,
                    ));
                }
                let _ = fs::remove_file(&journal_path);
                Ok(MigrationRecoveryOutcome::CompletedPromotion {
                    destination_path: journal.destination_path,
                    source_path: journal.source_path,
                })
            } else {
                Err(build_interrupted_diag(
                    "Ambiguous interrupted migration state",
                    "Both staging and destination directories exist or neither is complete. Manual inspection required.",
                    format!("staging={} dest={}", staging_path.display(), dest_path.display()),
                    Some(dest_path.to_string_lossy().to_string()),
                    &cfg_path,
                ))
            }
        }
        MigrationStage::Committed => {
            if let Ok(Some(_)) = load_config_pointer(&cfg_path, Some(local_dir), env.roaming_data_dir.as_deref()) {
                let _ = fs::remove_file(&journal_path);
                Ok(MigrationRecoveryOutcome::CleanedCommitted {
                    destination_path: journal.destination_path,
                })
            } else {
                Err(build_interrupted_diag(
                    "Committed migration missing valid config pointer",
                    "Journal reached committed stage but config.json is missing or invalid.",
                    format!("Expected config at {}", cfg_path.display()),
                    Some(dest_path.to_string_lossy().to_string()),
                    &cfg_path,
                ))
            }
        }
    }
}

pub fn rollback_migration(
    env: &VaultEnvironment,
    existing_lock: Option<&VaultLock>,
) -> Result<RollbackResult, MigrationError> {
    let Some(local_dir) = env.local_data_dir.as_deref() else {
        return Err(MigrationError::new(
            MigrationErrorKind::RollbackError,
            "Local application data directory unavailable",
            "Cannot resolve config.json",
        ));
    };

    if crate::vault::portable::is_portable_active(
        env.exe_dir.as_deref(),
        env.env_vault_override.as_deref(),
        env.allow_portable_override,
    ) {
        return Err(MigrationError::new(
            MigrationErrorKind::PortableModeBlocked,
            "Vault rollback is disabled in Portable Mode",
            "Portable Mode is isolated to <exe_dir>\\vault\\.",
        ));
    }

    if let Some(ref raw_override) = env.env_vault_override {
        if !raw_override.trim().is_empty() {
            return Err(MigrationError::new(
                MigrationErrorKind::EnvOverrideBlocked,
                "Rollback is disabled while NOTEBOX_VAULT_DIR override is active",
                raw_override.trim(),
            ));
        }
    }

    let cfg_root = config_root_dir(local_dir);
    let _owned_lock = if existing_lock.is_none() {
        Some(VaultLock::acquire(&cfg_root).map_err(|kind| {
            MigrationError::new(
                MigrationErrorKind::LockUnavailable,
                "Could not lock config directory for rollback",
                format!("{:?}", kind),
            )
        })?)
    } else {
        None
    };

    let cfg_path = config_file_path(local_dir);
    let pointer = load_config_pointer(&cfg_path, Some(local_dir), env.roaming_data_dir.as_deref())
        .map_err(|diag| {
            MigrationError::new(
                MigrationErrorKind::RollbackError,
                diag.title,
                diag.detail,
            )
        })?
        .ok_or_else(|| {
            MigrationError::new(
                MigrationErrorKind::RollbackError,
                "No installed vault configuration pointer exists to roll back",
                cfg_path.display().to_string(),
            )
        })?;

    let prev_raw = pointer.previous_vault_path.clone().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorKind::RollbackError,
            "Configuration does not record a previous legacy vault path",
            cfg_path.display().to_string(),
        )
    })?;
    let prev_path = PathBuf::from(prev_raw.trim());
    if !prev_path.exists() || !prev_path.is_dir() {
        return Err(MigrationError::new(
            MigrationErrorKind::RollbackError,
            "Preserved source vault folder no longer exists",
            prev_path.display().to_string(),
        ));
    }

    let prev_db = locate_source_db(&prev_path).ok_or_else(|| {
        MigrationError::new(
            MigrationErrorKind::RollbackError,
            "Preserved source vault does not contain a valid SQLite database",
            prev_path.display().to_string(),
        )
    })?;
    let _ = inspect_source_database(&prev_db).map_err(|e| {
        MigrationError::new(
            MigrationErrorKind::RollbackError,
            "Preserved source vault database failed integrity verification",
            e.display_string(),
        )
    })?;

    let current_dest = PathBuf::from(pointer.vault_path.trim());
    let mut archived_dest: Option<PathBuf> = None;
    if current_dest.exists()
        && normalize_for_compare(&current_dest) != normalize_for_compare(&prev_path)
    {
        let parent = current_dest.parent().unwrap_or(&cfg_root);
        let suffix = &Uuid::new_v4().simple().to_string()[..4];
        let stamp = Utc::now().format("%Y%m%d%H%M%S");
        let archive_path = parent.join(format!("vault.rollback-{}-{}", stamp, suffix));
        rename_dir_with_retries(&current_dest, &archive_path).map_err(|e| {
            let kind = classify_io_error_kind(&e, &current_dest);
            MigrationError::new(
                MigrationErrorKind::RollbackError,
                "Failed archiving current installed vault prior to rollback",
                format!("{} -> {} ({:?}): {}", current_dest.display(), archive_path.display(), kind, e),
            )
        })?;
        archived_dest = Some(archive_path);
    }

    let updated = ConfigPointer {
        schema_version: CONFIG_SCHEMA_VERSION,
        vault_path: prev_path.to_string_lossy().to_string(),
        previous_vault_path: None,
        previous_vault_archived_at: Some(Utc::now().to_rfc3339()),
        last_verified_at: Some(Utc::now().to_rfc3339()),
    };

    save_config_pointer_atomic(&cfg_path, &updated).map_err(|e| {
        MigrationError::new(
            MigrationErrorKind::RollbackError,
            "Failed updating config.json during rollback",
            e,
        )
    })?;

    Ok(RollbackResult {
        restored_vault_path: prev_path.to_string_lossy().to_string(),
        archived_destination_path: archived_dest.map(|p| p.to_string_lossy().to_string()),
        config_path: cfg_path.to_string_lossy().to_string(),
    })
}
