use crate::vault::config::is_same_or_nested_canonical;
use crate::vault::win32::{
    is_drive_or_share_unavailable, probe_directory_writable, show_native_error_dialog,
};
use crate::vault::{VaultDiagnostic, VaultDiagnosticKind};
use std::fs;
use std::path::{Path, PathBuf};

pub const PORTABLE_MARKER_FILE: &str = "portable.flag";
pub const PORTABLE_VAULT_DIR: &str = "vault";
pub const PORTABLE_RUNTIME_CACHE_DIR: &str = "runtime-cache";
pub const PORTABLE_INITIALIZED_MARKER: &str = ".vault-initialized";
pub const PORTABLE_OVERRIDE_ALLOW_ENV: &str = "NOTEBOX_ALLOW_PORTABLE_OVERRIDE";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortableLayout {
    pub exe_dir: PathBuf,
    pub marker_path: PathBuf,
    pub vault_path: PathBuf,
    pub runtime_cache_path: PathBuf,
    pub previously_initialized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortableBootstrapOutcome {
    NotPortable,
    OverrideAllowedByEnv,
    Ready(PortableLayout),
    Blocked(VaultDiagnostic),
}

pub fn is_portable_marker_present(exe_dir: &Path) -> bool {
    exe_dir.join(PORTABLE_MARKER_FILE).exists()
}

pub fn is_portable_active(
    exe_dir: Option<&Path>,
    env_vault_override: Option<&str>,
    allow_portable_override: bool,
) -> bool {
    let Some(dir) = exe_dir else {
        return false;
    };
    if !is_portable_marker_present(dir) {
        return false;
    }
    let has_override = env_vault_override
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    !(has_override && allow_portable_override)
}

fn resolve_profile_data_dirs() -> (Option<PathBuf>, Option<PathBuf>) {
    if let Ok(profile_root) = std::env::var("NOTEBOX_TEST_PROFILE_ROOT") {
        let trimmed = profile_root.trim();
        if !trimmed.is_empty() {
            let root = PathBuf::from(trimmed);
            return (Some(root.join("LocalAppData")), Some(root.join("RoamingAppData")));
        }
    }
    (dirs::data_local_dir(), dirs::config_dir())
}

pub fn is_forbidden_portable_dir_with_roots(
    exe_dir: &Path,
    local_data_dir: Option<&Path>,
    roaming_data_dir: Option<&Path>,
) -> Option<&'static str> {
    for env_key in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "SystemRoot", "WINDIR"] {
        if let Ok(val) = std::env::var(env_key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && is_same_or_nested_canonical(exe_dir, Path::new(trimmed)) {
                return Some("Protected Windows system or Program Files directory");
            }
        }
    }
    if let Some(local) = local_data_dir {
        if is_same_or_nested_canonical(exe_dir, &local.join("Notebox")) {
            return Some("Installed application directory (%LOCALAPPDATA%\\Notebox)");
        }
        if is_same_or_nested_canonical(exe_dir, &local.join("com.notebox.app")) {
            return Some("WebView2 runtime data directory (%LOCALAPPDATA%\\com.notebox.app)");
        }
    }
    if let Some(roaming) = roaming_data_dir {
        if is_same_or_nested_canonical(exe_dir, &roaming.join("com.notebox.app")) {
            return Some("NSIS app data directory (%APPDATA%\\com.notebox.app)");
        }
    }
    None
}

pub fn is_forbidden_portable_dir(exe_dir: &Path) -> Option<&'static str> {
    let (local, roaming) = resolve_profile_data_dirs();
    is_forbidden_portable_dir_with_roots(exe_dir, local.as_deref(), roaming.as_deref())
}

fn portable_write_error_diagnostic(kind: VaultDiagnosticKind, target: &Path, detail: &str) -> VaultDiagnostic {
    let (title, message) = match kind {
        VaultDiagnosticKind::UnavailableDrive => (
            "Portable drive unavailable",
            "The drive or folder containing Portable Notebox is unavailable or disconnected.",
        ),
        VaultDiagnosticKind::ReadOnlyDirectory => (
            "Portable folder is read-only",
            "Portable Mode requires write access to store notes and WebView2 runtime data in its own folder. Notebox refused to fall back to installed storage.",
        ),
        _ => (
            "Portable folder is inaccessible",
            "Portable Mode does not have permission to write in its executable directory. Notebox refused to fall back to installed storage.",
        ),
    };
    VaultDiagnostic {
        kind,
        title: title.to_string(),
        message: message.to_string(),
        detail: format!("{} ({})", target.display(), detail),
        path: Some(target.to_string_lossy().to_string()),
        config_path: None,
        can_retry: true,
    }
}

/// Evaluates Portable Mode eligibility and validates/prepares `<exe_dir>\runtime-cache\`
/// without ever reading or mutating `%LOCALAPPDATA%\NoteboxData\`.
pub fn detect_and_prepare_portable(
    exe_dir: &Path,
    env_vault_override: Option<&str>,
    allow_portable_override: bool,
) -> PortableBootstrapOutcome {
    let (local, roaming) = resolve_profile_data_dirs();
    detect_and_prepare_portable_with_roots(
        exe_dir,
        env_vault_override,
        allow_portable_override,
        local.as_deref(),
        roaming.as_deref(),
    )
}

pub fn detect_and_prepare_portable_with_roots(
    exe_dir: &Path,
    env_vault_override: Option<&str>,
    allow_portable_override: bool,
    local_data_dir: Option<&Path>,
    roaming_data_dir: Option<&Path>,
) -> PortableBootstrapOutcome {
    if !is_portable_marker_present(exe_dir) {
        return PortableBootstrapOutcome::NotPortable;
    }

    let has_override = env_vault_override
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    if has_override && allow_portable_override {
        return PortableBootstrapOutcome::OverrideAllowedByEnv;
    }

    if is_drive_or_share_unavailable(exe_dir) {
        return PortableBootstrapOutcome::Blocked(portable_write_error_diagnostic(
            VaultDiagnosticKind::UnavailableDrive,
            exe_dir,
            "Drive or UNC root unavailable",
        ));
    }

    if let Some(reason) = is_forbidden_portable_dir_with_roots(exe_dir, local_data_dir, roaming_data_dir) {
        return PortableBootstrapOutcome::Blocked(VaultDiagnostic {
            kind: VaultDiagnosticKind::InvalidConfiguration,
            title: "Unsupported Portable Mode location".to_string(),
            message:
                "Portable Mode cannot run inside the installed application directory or protected Windows folders. Move the portable folder to a user-writable directory or removable drive."
                    .to_string(),
            detail: format!("{} -> {}", exe_dir.display(), reason),
            path: Some(exe_dir.to_string_lossy().to_string()),
            config_path: None,
            can_retry: false,
        });
    }

    let marker_path = exe_dir.join(PORTABLE_MARKER_FILE);
    let vault_path = exe_dir.join(PORTABLE_VAULT_DIR);
    let runtime_cache_path = exe_dir.join(PORTABLE_RUNTIME_CACHE_DIR);

    // Record whether a portable vault has previously completed initialization before preparing directories.
    let previously_initialized = runtime_cache_path.join(PORTABLE_INITIALIZED_MARKER).exists()
        || vault_path.join(".notebox").join("notebox.db").exists();

    if runtime_cache_path.exists() {
        if !runtime_cache_path.is_dir() {
            return PortableBootstrapOutcome::Blocked(VaultDiagnostic {
                kind: VaultDiagnosticKind::InvalidConfiguration,
                title: "Invalid portable runtime-cache path".to_string(),
                message: "Expected runtime-cache to be a directory, but found a file.".to_string(),
                detail: runtime_cache_path.display().to_string(),
                path: Some(runtime_cache_path.to_string_lossy().to_string()),
                config_path: None,
                can_retry: false,
            });
        }
        if let Err(kind) = probe_directory_writable(&runtime_cache_path) {
            return PortableBootstrapOutcome::Blocked(portable_write_error_diagnostic(
                kind,
                &runtime_cache_path,
                "runtime-cache directory is not writable",
            ));
        }
        if !vault_path.exists() {
            if let Err(kind) = probe_directory_writable(exe_dir) {
                return PortableBootstrapOutcome::Blocked(portable_write_error_diagnostic(
                    kind,
                    exe_dir,
                    "Executable directory is not writable for creating portable vault",
                ));
            }
        }
    } else {
        if let Err(kind) = probe_directory_writable(exe_dir) {
            return PortableBootstrapOutcome::Blocked(portable_write_error_diagnostic(
                kind,
                exe_dir,
                "Executable directory is not writable for creating runtime-cache",
            ));
        }
        if let Err(err) = fs::create_dir_all(&runtime_cache_path) {
            let kind = crate::vault::win32::classify_io_error_kind(&err, &runtime_cache_path);
            return PortableBootstrapOutcome::Blocked(portable_write_error_diagnostic(
                kind,
                &runtime_cache_path,
                &err.to_string(),
            ));
        }
        if let Err(kind) = probe_directory_writable(&runtime_cache_path) {
            return PortableBootstrapOutcome::Blocked(portable_write_error_diagnostic(
                kind,
                &runtime_cache_path,
                "Created runtime-cache failed write verification",
            ));
        }
    }

    PortableBootstrapOutcome::Ready(PortableLayout {
        exe_dir: exe_dir.to_path_buf(),
        marker_path,
        vault_path,
        runtime_cache_path,
        previously_initialized,
    })
}

/// Process-entry Portable Mode bootstrap executed BEFORE spawning threads or initializing Tauri/WebView2.
pub fn bootstrap_portable_for_process() -> Option<PortableLayout> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))?;

    let env_override = std::env::var("NOTEBOX_VAULT_DIR").ok();
    let allow_override = std::env::var(PORTABLE_OVERRIDE_ALLOW_ENV)
        .ok()
        .is_some_and(|v| v.trim() == "1");

    match detect_and_prepare_portable(&exe_dir, env_override.as_deref(), allow_override) {
        PortableBootstrapOutcome::NotPortable | PortableBootstrapOutcome::OverrideAllowedByEnv => None,
        PortableBootstrapOutcome::Ready(layout) => {
            // Unconditionally isolate WebView2 cache prior to Tauri Builder startup (Rust 2024 requires unsafe at single-threaded entry).
            unsafe {
                std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &layout.runtime_cache_path);
            }
            Some(layout)
        }
        PortableBootstrapOutcome::Blocked(diag) => {
            let full_msg = format!(
                "{}\n\nPath: {}\n\nPortable Mode halted cleanly instead of accessing installed storage or shared WebView2 data.",
                diag.message,
                diag.detail
            );
            eprintln!("[notebox][portable] {}: {}", diag.title, full_msg);
            show_native_error_dialog(&diag.title, &full_msg);
            std::process::exit(2);
        }
    }
}
