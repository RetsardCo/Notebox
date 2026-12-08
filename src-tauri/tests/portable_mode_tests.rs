use notebox_lib::commands::folders::{create_folder_core, get_folders_core};
use notebox_lib::commands::notes::{
    create_note_core, lock_note_core, read_note_core, save_note_core, unlock_note_core,
};
use notebox_lib::commands::session::{get_session_core, save_session_core};
use notebox_lib::commands::tags::{create_tag_core, get_tags_core_with_keys};
use notebox_lib::db::Database;
use notebox_lib::models::SessionState;
use notebox_lib::vault::config::{
    config_file_path, default_installed_vault_dir, migration_journal_path,
    save_config_pointer_atomic, ConfigPointer, CONFIG_SCHEMA_VERSION,
};
use notebox_lib::vault::lock::VaultLock;
use notebox_lib::vault::migration::{
    preflight_migration, rollback_migration, MigrationErrorKind, MigrationOptions,
};
use notebox_lib::vault::portable::{
    detect_and_prepare_portable, PortableBootstrapOutcome, PORTABLE_INITIALIZED_MARKER,
    PORTABLE_MARKER_FILE,
};
use notebox_lib::vault::resolver::{open_startup_vault, VaultEnvironment};
use notebox_lib::vault::verify::hash_file_streaming;
use notebox_lib::vault::{VaultDiagnosticKind, VaultMode};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tempfile::TempDir;
use walkdir::WalkDir;

fn portable_env(root: &Path, exe_dir: &Path, override_dir: Option<&str>, allow_override: bool) -> VaultEnvironment {
    VaultEnvironment {
        env_vault_override: override_dir.map(|s| s.to_string()),
        local_data_dir: Some(root.join("LocalAppData")),
        roaming_data_dir: Some(root.join("RoamingAppData")),
        documents_dir: Some(root.join("Documents")),
        home_dir: Some(root.join("Home")),
        exe_dir: Some(exe_dir.to_path_buf()),
        allow_portable_override: allow_override,
        portable_previously_initialized: None,
    }
}

fn snapshot_tree(root: &Path) -> BTreeMap<String, (u64, [u8; 32])> {
    let mut map = BTreeMap::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let e = entry.unwrap();
        if !e.file_type().is_file() {
            continue;
        }
        let rel = e
            .path()
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let digest = hash_file_streaming(e.path()).unwrap();
        map.insert(rel, (digest.size, digest.sha256));
    }
    map
}

#[test]
fn test_stage3_fresh_portable_launch_restart_persistence_and_non_ascii_spaces() {
    let tmp = TempDir::new().unwrap();
    let exe_dir = tmp.path().join("Portable App (Café 日本語 v3)");
    fs::create_dir_all(&exe_dir).unwrap();
    fs::write(exe_dir.join(PORTABLE_MARKER_FILE), b"portable").unwrap();

    let env = portable_env(tmp.path(), &exe_dir, None, false);
    let (db_opt, status, lock_opt) = open_startup_vault(&env);
    let db = db_opt.expect("fresh portable launch must succeed");
    assert!(lock_opt.is_some());
    assert!(status.connected);
    assert_eq!(status.mode, VaultMode::Portable);
    assert_eq!(PathBuf::from(&status.vault_path), exe_dir.join("vault"));
    assert_eq!(
        status.runtime_cache_path.as_deref(),
        Some(exe_dir.join("runtime-cache").to_string_lossy().as_ref())
    );
    assert!(status.config_path.is_none());
    assert!(exe_dir.join("vault").join(".notebox").join("notebox.db").exists());
    assert!(exe_dir.join("runtime-cache").join(PORTABLE_INITIALIZED_MARKER).exists());
    // Must not touch installed LocalAppData\NoteboxData
    assert!(!tmp.path().join("LocalAppData").join("NoteboxData").exists());

    let folder = create_folder_core(&db, "Portable Folder 中文".into(), None, None).unwrap();
    let _tag = create_tag_core(&db, "portabletag".into(), None).unwrap();
    let pub_note = create_note_core(&db, Some(folder.id.clone()), Some("Portable Note".into()), None).unwrap();
    save_note_core(
        &db,
        &Mutex::new(HashMap::new()),
        pub_note.id.clone(),
        "Portable body searchable_portable_fts_token #portabletag".into(),
        Some("Portable Note 日本語".into()),
    )
    .unwrap();

    let sec_note = create_note_core(&db, Some(folder.id), Some("Portable Secret".into()), None).unwrap();
    save_note_core(
        &db,
        &Mutex::new(HashMap::new()),
        sec_note.id.clone(),
        "Secret portable content #privatetag".into(),
        Some("Portable Secret".into()),
    )
    .unwrap();
    let keys = Mutex::new(HashMap::new());
    lock_note_core(&db, &keys, sec_note.id.clone(), "PortablePass#3".into()).unwrap();

    let sess = SessionState {
        tabs: vec![],
        active_tab_id: None,
        sidebar_width: 245,
        note_list_width: 305,
        sidebar_collapsed: false,
        note_list_collapsed: false,
        selected_folder_id: None,
        selected_tag: None,
        selected_smart_folder: Some("all".into()),
        theme: "ocean".into(),
        view_mode: "list".into(),
        word_wrap: true,
        auto_follow_active_tab: true,
        font_size: 16,
        line_height: 1.5,
        paragraph_spacing: 0.25,
        density: "spacious".into(),
        zoom_level: Some(125),
        sort_by: Some("updated".into()),
        startup_view: "all".into(),
        confirm_tag_delete: true,
        confirm_permanent_delete: true,
        custom_ui_colors: None,
    };
    save_session_core(&db, sess).unwrap();

    drop(db);
    drop(lock_opt);

    // Restart portable instance
    let (db2_opt, status2, lock2_opt) = open_startup_vault(&env);
    let db2 = db2_opt.expect("portable restart must succeed");
    assert_eq!(status2.mode, VaultMode::Portable);
    assert!(get_folders_core(&db2).unwrap().iter().any(|f| f.name == "Portable Folder 中文"));
    let sess2 = get_session_core(&db2).unwrap().expect("portable session preserved");
    assert_eq!(sess2.theme, "ocean");
    assert_eq!(sess2.zoom_level, Some(125));

    let keys2 = Mutex::new(HashMap::new());
    let detail = read_note_core(&db2, &keys2, pub_note.id).unwrap();
    assert_eq!(detail.title, "Portable Note 日本語");
    assert!(!get_tags_core_with_keys(&db2, Some(&keys2)).unwrap().iter().any(|t| t.name == "privatetag"));
    let unlocked = unlock_note_core(&db2, &keys2, sec_note.id, "PortablePass#3".into()).unwrap();
    assert!(unlocked.content.contains("Secret portable content"));

    // Migration and rollback strictly blocked in Portable Mode
    let pf = preflight_migration(
        &env,
        &exe_dir.join("vault"),
        &default_installed_vault_dir(&tmp.path().join("LocalAppData")),
        &MigrationOptions::default(),
    );
    assert_eq!(pf.blocking_error.unwrap().kind, MigrationErrorKind::PortableModeBlocked);
    let rb = rollback_migration(&env, None).expect_err("rollback blocked in portable mode");
    assert_eq!(rb.kind, MigrationErrorKind::PortableModeBlocked);

    drop(db2);
    drop(lock2_opt);
}

#[test]
fn test_stage3_portable_precedence_isolation_override_guard_and_marker_removal() {
    let tmp = TempDir::new().unwrap();
    let local = tmp.path().join("LocalAppData");
    let cfg_path = config_file_path(&local);
    let installed_vault = default_installed_vault_dir(&local);
    let legacy_docs = tmp.path().join("Documents").join("Notebox");

    // Pre-populate installed vault + config.json + legacy vault + corrupt migration journal
    {
        let inst_db = Database::new(installed_vault.clone()).unwrap();
        create_note_core(&inst_db, None, Some("Installed Only Note".into()), Some("Installed body".into())).unwrap();
    }
    save_config_pointer_atomic(
        &cfg_path,
        &ConfigPointer {
            schema_version: CONFIG_SCHEMA_VERSION,
            vault_path: installed_vault.to_string_lossy().to_string(),
            previous_vault_path: None,
            previous_vault_archived_at: None,
            last_verified_at: None,
        },
    )
    .unwrap();
    {
        let leg_db = Database::new(legacy_docs.clone()).unwrap();
        create_note_core(&leg_db, None, Some("Legacy Note".into()), Some("Legacy body".into())).unwrap();
    }
    let journal = migration_journal_path(&local);
    fs::write(&journal, r#"{"corrupt":true}"#).unwrap();

    let cfg_before = hash_file_streaming(&cfg_path).unwrap();
    let journal_before = hash_file_streaming(&journal).unwrap();

    let exe_dir = tmp.path().join("PortableDrive");
    fs::create_dir_all(&exe_dir).unwrap();
    fs::write(exe_dir.join(PORTABLE_MARKER_FILE), b"").unwrap();

    // Stray NOTEBOX_VAULT_DIR WITHOUT NOTEBOX_ALLOW_PORTABLE_OVERRIDE=1 must be ignored
    let stray_override = tmp.path().join("StrayOverride");
    let env_portable = portable_env(tmp.path(), &exe_dir, Some(&stray_override.to_string_lossy()), false);
    let (db_opt, status, lock_opt) = open_startup_vault(&env_portable);
    let db = db_opt.expect("portable takes precedence over installed/journal/stray override");
    assert_eq!(status.mode, VaultMode::Portable);
    assert_eq!(PathBuf::from(&status.vault_path), exe_dir.join("vault"));
    assert!(!stray_override.exists());

    // Installed config & corrupt journal left 100% untouched
    assert_eq!(cfg_before, hash_file_streaming(&cfg_path).unwrap());
    assert_eq!(journal_before, hash_file_streaming(&journal).unwrap());

    create_note_core(&db, None, Some("Portable Unique Note".into()), Some("Portable body".into())).unwrap();
    drop(db);
    drop(lock_opt);

    // Explicit NOTEBOX_ALLOW_PORTABLE_OVERRIDE=1 allows EnvOverride for automated tests
    let explicit_ov = tmp.path().join("AllowedOverride");
    let env_allowed = portable_env(tmp.path(), &exe_dir, Some(&explicit_ov.to_string_lossy()), true);
    let (ov_db, ov_status, ov_lock) = open_startup_vault(&env_allowed);
    assert!(ov_db.is_some());
    assert_eq!(ov_status.mode, VaultMode::EnvOverride);
    drop(ov_db);
    drop(ov_lock);

    // Remove portable.flag -> clean switch back to InstalledConfig while preserving portable vault intact
    let _ = fs::remove_file(&journal);
    let portable_vault_before = snapshot_tree(&exe_dir.join("vault"));
    fs::remove_file(exe_dir.join(PORTABLE_MARKER_FILE)).unwrap();

    let env_after_removal = portable_env(tmp.path(), &exe_dir, None, false);
    let (inst_db2, inst_status2, _inst_lock) = open_startup_vault(&env_after_removal);
    let _ = inst_db2.expect("installed vault resumes after marker removal");
    assert_eq!(inst_status2.mode, VaultMode::InstalledConfig);
    assert_eq!(PathBuf::from(&inst_status2.vault_path), installed_vault);
    assert_eq!(portable_vault_before, snapshot_tree(&exe_dir.join("vault")));
}

#[test]
fn test_stage3_portable_failure_states_readonly_protected_missing_corrupt_and_concurrent_lock() {
    let tmp = TempDir::new().unwrap();

    // 1. Protected Program Files directory blocked without fallback
    if let Ok(pf) = std::env::var("ProgramFiles") {
        let protected = Path::new(pf.trim()).join("NoteboxPortableBlockedCheck");
        // Test our forbidden path helper / detection on protected path string directly
        assert!(notebox_lib::vault::portable::is_forbidden_portable_dir(&protected).is_some());
    }

    // 2. Invalid file blocking runtime-cache
    let exe_bad_cache = tmp.path().join("BadCacheExeDir");
    fs::create_dir_all(&exe_bad_cache).unwrap();
    fs::write(exe_bad_cache.join(PORTABLE_MARKER_FILE), b"").unwrap();
    fs::write(exe_bad_cache.join("runtime-cache"), b"not-a-dir").unwrap();
    assert!(matches!(
        detect_and_prepare_portable(&exe_bad_cache, None, false),
        PortableBootstrapOutcome::Blocked(ref d) if d.kind == VaultDiagnosticKind::InvalidConfiguration
    ));

    // 3. Read-only exe_dir blocked cleanly on Windows ACL, then recovers when ACL restored
    let exe_ro = tmp.path().join("ReadOnlyExeDir");
    fs::create_dir_all(&exe_ro).unwrap();
    fs::write(exe_ro.join(PORTABLE_MARKER_FILE), b"").unwrap();
    #[cfg(windows)]
    {
        use std::process::Command;
        let deny = Command::new("icacls").arg(&exe_ro).args(["/deny", "*S-1-1-0:(W)"]).status().unwrap();
        assert!(deny.success());
        let outcome = detect_and_prepare_portable(&exe_ro, None, false);
        let _ = Command::new("icacls").arg(&exe_ro).args(["/remove:d", "*S-1-1-0"]).status();
        assert!(matches!(
            outcome,
            PortableBootstrapOutcome::Blocked(ref d)
                if matches!(d.kind, VaultDiagnosticKind::PermissionDenied | VaultDiagnosticKind::ReadOnlyDirectory)
        ));
    }

    // 4. Initialize portable vault, then test MissingVault, EmptyVault, CorruptedDatabase, and Concurrent VaultLock
    let exe_dir = tmp.path().join("PortableLifecycle");
    fs::create_dir_all(&exe_dir).unwrap();
    fs::write(exe_dir.join(PORTABLE_MARKER_FILE), b"").unwrap();
    let env = portable_env(tmp.path(), &exe_dir, None, false);
    let (db_opt, _, lock_opt) = open_startup_vault(&env);
    drop(db_opt);
    drop(lock_opt);

    // Concurrent lock contention (Instance 2 cannot corrupt vault locked by Instance 1)
    let held_lock = VaultLock::acquire(&exe_dir.join("vault").join(".notebox")).unwrap();
    let (c_db, c_status, c_lock) = open_startup_vault(&env);
    assert!(c_db.is_none() && c_lock.is_none());
    assert_eq!(c_status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::PermissionDenied);
    drop(held_lock);

    // Corrupted portable DB
    let db_path = exe_dir.join("vault").join(".notebox").join("notebox.db");
    fs::write(&db_path, b"CORRUPT_PORTABLE_SQLITE").unwrap();
    let (bad_db, bad_status, _) = open_startup_vault(&env);
    assert!(bad_db.is_none());
    assert_eq!(bad_status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::CorruptedDatabase);

    // Emptied previously-initialized portable vault -> EmptyVault (never re-seeds!)
    fs::remove_dir_all(exe_dir.join("vault")).unwrap();
    fs::create_dir_all(exe_dir.join("vault")).unwrap();
    let (emp_db, emp_status, _) = open_startup_vault(&env);
    assert!(emp_db.is_none());
    assert_eq!(emp_status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::EmptyVault);
    assert_eq!(fs::read_dir(exe_dir.join("vault")).unwrap().count(), 0);

    // Deleted previously-initialized portable vault -> MissingVault (never recreates!)
    fs::remove_dir_all(exe_dir.join("vault")).unwrap();
    let (miss_db, miss_status, _) = open_startup_vault(&env);
    assert!(miss_db.is_none());
    assert_eq!(miss_status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::MissingVault);
    assert!(!exe_dir.join("vault").exists());
}

#[test]
fn test_stage3_1_portable_path_boundary_hardening() {
    use notebox_lib::vault::config::{canonical_or_lexical_normalize, is_same_or_nested_canonical};
    use notebox_lib::vault::portable::{
        detect_and_prepare_portable_with_roots, is_forbidden_portable_dir,
        is_forbidden_portable_dir_with_roots,
    };

    let tmp = TempDir::new().unwrap();
    let local = tmp.path().join("LocalAppData");
    let roaming = tmp.path().join("RoamingAppData");
    fs::create_dir_all(&local).unwrap();
    fs::create_dir_all(&roaming).unwrap();

    // 1. Exact %LOCALAPPDATA%\Notebox ($INSTDIR) — existing directory
    let inst_dir = local.join("Notebox");
    fs::create_dir_all(&inst_dir).unwrap();
    fs::write(inst_dir.join(PORTABLE_MARKER_FILE), b"").unwrap();
    assert!(
        is_forbidden_portable_dir_with_roots(&inst_dir, Some(&local), Some(&roaming)).is_some()
    );
    assert!(matches!(
        detect_and_prepare_portable_with_roots(&inst_dir, None, false, Some(&local), Some(&roaming)),
        PortableBootstrapOutcome::Blocked(ref d) if d.kind == VaultDiagnosticKind::InvalidConfiguration
    ));
    let inst_env = portable_env(tmp.path(), &inst_dir, None, false);
    let (inst_db, inst_status, _) = open_startup_vault(&inst_env);
    assert!(inst_db.is_none());
    assert_eq!(
        inst_status.diagnostic.as_ref().unwrap().kind,
        VaultDiagnosticKind::InvalidConfiguration
    );
    assert!(!inst_dir.join("vault").exists());
    assert!(!inst_dir.join("runtime-cache").exists());

    // 2. Nested path inside %LOCALAPPDATA%\Notebox
    let nested_inst = inst_dir.join("bin").join("portable");
    assert!(
        is_forbidden_portable_dir_with_roots(&nested_inst, Some(&local), Some(&roaming)).is_some()
    );

    // 3. Case-variant paths (Windows case-insensitive boundary check, existing & non-existent)
    let case_variant_exact = local.join("NoTeBoX");
    let case_variant_nested = local.join("NOTEBOX").join("SubDir");
    assert!(
        is_forbidden_portable_dir_with_roots(&case_variant_exact, Some(&local), Some(&roaming))
            .is_some()
    );
    assert!(
        is_forbidden_portable_dir_with_roots(&case_variant_nested, Some(&local), Some(&roaming))
            .is_some()
    );

    // 4. Lexical traversal bypass attempt (%LOCALAPPDATA%\NoteboxBackup\..\Notebox)
    let backup_dir = local.join("NoteboxBackup");
    fs::create_dir_all(&backup_dir).unwrap();
    let traversal = backup_dir.join("..").join("Notebox");
    assert!(
        is_forbidden_portable_dir_with_roots(&traversal, Some(&local), Some(&roaming)).is_some()
    );

    // 5. Sibling path sharing prefix (%LOCALAPPDATA%\NoteboxBackup) MUST BE ALLOWED
    fs::write(backup_dir.join(PORTABLE_MARKER_FILE), b"").unwrap();
    assert!(
        is_forbidden_portable_dir_with_roots(&backup_dir, Some(&local), Some(&roaming)).is_none()
    );
    assert!(is_same_or_nested_canonical(&inst_dir, &inst_dir));
    assert!(!is_same_or_nested_canonical(&backup_dir, &inst_dir));
    assert_ne!(
        canonical_or_lexical_normalize(&backup_dir),
        canonical_or_lexical_normalize(&inst_dir)
    );
    let backup_env = portable_env(tmp.path(), &backup_dir, None, false);
    let (backup_db, backup_status, backup_lock) = open_startup_vault(&backup_env);
    assert!(backup_db.is_some(), "{:?}", backup_status.diagnostic);
    assert_eq!(backup_status.mode, VaultMode::Portable);
    drop(backup_db);
    drop(backup_lock);

    // 6. Existing protections preserved (ProgramFiles, Windows, com.notebox.app) + read-only check on real system %LOCALAPPDATA%\Notebox
    if let Ok(pf) = std::env::var("ProgramFiles") {
        let p = Path::new(pf.trim()).join("NoteboxPortable");
        assert!(is_forbidden_portable_dir_with_roots(&p, Some(&local), Some(&roaming)).is_some());
    }
    if let Ok(win) = std::env::var("SystemRoot") {
        let w = Path::new(win.trim()).join("NoteboxPortable");
        assert!(is_forbidden_portable_dir_with_roots(&w, Some(&local), Some(&roaming)).is_some());
    }
    assert!(
        is_forbidden_portable_dir_with_roots(&local.join("com.notebox.app"), Some(&local), Some(&roaming))
            .is_some()
    );
    assert!(
        is_forbidden_portable_dir_with_roots(
            &roaming.join("com.notebox.app").join("nested"),
            Some(&local),
            Some(&roaming)
        )
        .is_some()
    );
    if let Some(real_local) = dirs::data_local_dir() {
        let real_instdir = real_local.join("Notebox");
        assert!(
            is_forbidden_portable_dir(&real_instdir).is_some(),
            "Real %LOCALAPPDATA%\\Notebox must be rejected (read-only check)"
        );
    }
}
