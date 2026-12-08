pub mod config;
pub mod lock;
pub mod migration;
pub mod portable;
pub mod resolver;
pub mod verify;
pub mod win32;

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultMode {
    EnvOverride,
    Portable,
    InstalledConfig,
    LegacyDocuments,
    FirstLaunch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultDiagnosticKind {
    InvalidConfiguration,
    InterruptedMigration,
    UnavailableDrive,
    MissingVault,
    PermissionDenied,
    ReadOnlyDirectory,
    EmptyVault,
    CorruptedDatabase,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultDiagnostic {
    pub kind: VaultDiagnosticKind,
    pub title: String,
    pub message: String,
    pub detail: String,
    pub path: Option<String>,
    pub config_path: Option<String>,
    pub can_retry: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultStatusPayload {
    pub connected: bool,
    pub mode: VaultMode,
    pub vault_path: String,
    pub config_path: Option<String>,
    pub legacy_vault_detected: Option<String>,
    pub diagnostic: Option<VaultDiagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_vault_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_recovery_notice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_cache_path: Option<String>,
}

impl VaultStatusPayload {
    pub fn connected_default(mode: VaultMode, vault_path: &Path) -> Self {
        Self {
            connected: true,
            mode,
            vault_path: vault_path.to_string_lossy().to_string(),
            config_path: None,
            legacy_vault_detected: None,
            diagnostic: None,
            previous_vault_path: None,
            migration_recovery_notice: None,
            runtime_cache_path: None,
        }
    }
}
