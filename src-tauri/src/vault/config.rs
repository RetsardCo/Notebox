use crate::vault::win32::{classify_io_error_kind, replace_file_atomic};
use crate::vault::{VaultDiagnostic, VaultDiagnosticKind};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const CONFIG_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigPointer {
    pub schema_version: u32,
    pub vault_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_vault_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_vault_archived_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_verified_at: Option<String>,
}

pub fn config_root_dir(local_data_dir: &Path) -> PathBuf {
    local_data_dir.join("NoteboxData")
}

pub fn config_file_path(local_data_dir: &Path) -> PathBuf {
    config_root_dir(local_data_dir).join("config.json")
}

pub fn default_installed_vault_dir(local_data_dir: &Path) -> PathBuf {
    config_root_dir(local_data_dir).join("vault")
}

pub fn migration_journal_path(local_data_dir: &Path) -> PathBuf {
    config_root_dir(local_data_dir).join(".migration-journal.json")
}

pub fn normalize_for_compare(path: &Path) -> String {
    use std::path::Component;

    let mut stack: Vec<String> = Vec::new();
    let mut prefix_part = String::new();
    let mut has_root = false;

    for comp in path.components() {
        match comp {
            Component::Prefix(p) => {
                let raw = p.as_os_str().to_string_lossy().replace('/', "\\").to_ascii_lowercase();
                if let Some(rest) = raw.strip_prefix("\\\\?\\unc\\") {
                    prefix_part = format!("\\\\{}", rest);
                } else if let Some(rest) = raw.strip_prefix("\\\\?\\") {
                    prefix_part = rest.to_string();
                } else {
                    prefix_part = raw;
                }
            }
            Component::RootDir => {
                has_root = true;
            }
            Component::CurDir => {}
            Component::ParentDir => {
                stack.pop();
            }
            Component::Normal(s) => {
                stack.push(s.to_string_lossy().to_ascii_lowercase());
            }
        }
    }

    let mut out = String::new();
    if !prefix_part.is_empty() {
        out.push_str(&prefix_part);
    }
    if has_root {
        out.push('\\');
    }
    out.push_str(&stack.join("\\"));
    out.trim_end_matches('\\').to_string()
}

/// Canonicalizes the deepest existing ancestor of `path` (resolving 8.3 short names, symlinks,
/// and junctions), re-attaches non-existent trailing segments, and applies lexical normalization.
pub fn canonical_or_lexical_normalize(path: &Path) -> String {
    let mut missing_tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor: Option<&Path> = Some(path);

    while let Some(curr) = cursor {
        if curr.exists() {
            if let Ok(canon) = fs::canonicalize(curr) {
                let mut rebuilt = canon;
                for seg in missing_tail.iter().rev() {
                    rebuilt.push(seg);
                }
                return normalize_for_compare(&rebuilt);
            }
            break;
        }
        if let Some(name) = curr.file_name() {
            missing_tail.push(name.to_os_string());
        } else {
            break;
        }
        cursor = curr.parent();
    }

    normalize_for_compare(path)
}

pub fn is_same_or_nested(candidate: &Path, forbidden: &Path) -> bool {
    let cand = normalize_for_compare(candidate);
    let forb = normalize_for_compare(forbidden);
    if cand.is_empty() || forb.is_empty() {
        return false;
    }
    cand == forb || cand.starts_with(&format!("{}\\", forb))
}

pub fn is_same_or_nested_canonical(candidate: &Path, forbidden: &Path) -> bool {
    let cand = canonical_or_lexical_normalize(candidate);
    let forb = canonical_or_lexical_normalize(forbidden);
    if cand.is_empty() || forb.is_empty() {
        return false;
    }
    cand == forb || cand.starts_with(&format!("{}\\", forb))
}

/// Guards against storing user vaults inside NSIS `$INSTDIR` (`%LOCALAPPDATA%\Notebox`),
/// NSIS app-data wipe directories (`com.notebox.app`), or protected Windows OS directories.
pub fn is_forbidden_vault_path(
    candidate: &Path,
    local_data_dir: Option<&Path>,
    roaming_data_dir: Option<&Path>,
) -> Option<&'static str> {
    if let Some(local) = local_data_dir {
        if is_same_or_nested(candidate, &local.join("Notebox")) {
            return Some("Application installation directory (%LOCALAPPDATA%\\Notebox)");
        }
        if is_same_or_nested(candidate, &local.join("com.notebox.app")) {
            return Some("WebView2 runtime data directory (%LOCALAPPDATA%\\com.notebox.app)");
        }
    }
    if let Some(roaming) = roaming_data_dir {
        if is_same_or_nested(candidate, &roaming.join("com.notebox.app")) {
            return Some("NSIS app data wipe directory (%APPDATA%\\com.notebox.app)");
        }
    }

    for env_key in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "SystemRoot", "WINDIR"] {
        if let Ok(val) = std::env::var(env_key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && is_same_or_nested(candidate, Path::new(trimmed)) {
                return Some("Protected Windows system or Program Files directory");
            }
        }
    }

    None
}

pub fn load_config_pointer(
    config_path: &Path,
    local_data_dir: Option<&Path>,
    roaming_data_dir: Option<&Path>,
) -> Result<Option<ConfigPointer>, VaultDiagnostic> {
    if !config_path.exists() {
        return Ok(None);
    }

    let raw = fs::read_to_string(config_path).map_err(|err| {
        let kind = classify_io_error_kind(&err, config_path);
        VaultDiagnostic {
            kind,
            title: "Unable to read storage configuration".to_string(),
            message: "Notebox could not read config.json.".to_string(),
            detail: format!("Error reading {}: {}", config_path.display(), err),
            path: None,
            config_path: Some(config_path.to_string_lossy().to_string()),
            can_retry: true,
        }
    })?;

    let parsed: ConfigPointer = serde_json::from_str(&raw).map_err(|err| VaultDiagnostic {
        kind: VaultDiagnosticKind::InvalidConfiguration,
        title: "Invalid storage configuration".to_string(),
        message: "config.json contains invalid JSON and could not be parsed.".to_string(),
        detail: format!("JSON parse error in {}: {}", config_path.display(), err),
        path: None,
        config_path: Some(config_path.to_string_lossy().to_string()),
        can_retry: true,
    })?;

    if parsed.schema_version != CONFIG_SCHEMA_VERSION {
        return Err(VaultDiagnostic {
            kind: VaultDiagnosticKind::InvalidConfiguration,
            title: "Unsupported configuration version".to_string(),
            message: format!(
                "config.json uses unsupported schema_version {} (expected {}).",
                parsed.schema_version, CONFIG_SCHEMA_VERSION
            ),
            detail: format!("Configuration file: {}", config_path.display()),
            path: Some(parsed.vault_path),
            config_path: Some(config_path.to_string_lossy().to_string()),
            can_retry: false,
        });
    }

    let trimmed = parsed.vault_path.trim();
    let candidate = Path::new(trimmed);
    if trimmed.is_empty() || !candidate.is_absolute() {
        return Err(VaultDiagnostic {
            kind: VaultDiagnosticKind::InvalidConfiguration,
            title: "Invalid vault path in configuration".to_string(),
            message: "config.json must specify a non-empty absolute vault_path.".to_string(),
            detail: format!("Found vault_path={:?} in {}", parsed.vault_path, config_path.display()),
            path: if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            },
            config_path: Some(config_path.to_string_lossy().to_string()),
            can_retry: false,
        });
    }

    if let Some(reason) = is_forbidden_vault_path(candidate, local_data_dir, roaming_data_dir) {
        return Err(VaultDiagnostic {
            kind: VaultDiagnosticKind::InvalidConfiguration,
            title: "Unsafe configured vault path".to_string(),
            message: "config.json points inside a protected or uninstall-managed directory."
                .to_string(),
            detail: format!("{} -> {}", candidate.display(), reason),
            path: Some(trimmed.to_string()),
            config_path: Some(config_path.to_string_lossy().to_string()),
            can_retry: false,
        });
    }

    Ok(Some(parsed))
}

pub fn save_config_pointer_atomic(config_path: &Path, pointer: &ConfigPointer) -> Result<(), String> {
    let parent = config_path
        .parent()
        .ok_or_else(|| "Configuration path has no parent directory".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create config directory: {}", e))?;

    let payload = serde_json::to_string_pretty(pointer)
        .map_err(|e| format!("Failed to serialize config pointer: {}", e))?;

    let tmp_name = format!("config.{}.tmp", &Uuid::new_v4().simple().to_string()[..8]);
    let tmp_path = parent.join(tmp_name);

    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
            .map_err(|e| format!("Failed to create temporary config file: {}", e))?;
        f.write_all(payload.as_bytes())
            .map_err(|e| format!("Failed to write temporary config file: {}", e))?;
        f.sync_all()
            .map_err(|e| format!("Failed to sync temporary config file: {}", e))?;
    }

    replace_file_atomic(&tmp_path, config_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed to commit config.json atomically: {}", e)
    })?;

    Ok(())
}
