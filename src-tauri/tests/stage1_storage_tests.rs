use notebox_lib::commands::notes::{
    create_note_core, lock_note_core, read_note_core, unlock_note_core, AppState,
};
use notebox_lib::commands::session::{bootstrap_app_core_with_status, get_session_core, save_session_core};
use notebox_lib::db::Database;
use notebox_lib::models::SessionState;
use notebox_lib::vault::config::{
    config_file_path, default_installed_vault_dir, load_config_pointer, migration_journal_path,
    save_config_pointer_atomic, ConfigPointer, CONFIG_SCHEMA_VERSION,
};
use notebox_lib::vault::resolver::{open_startup_vault, resolve_startup_vault, ResolvedVaultStartup, VaultEnvironment};
use notebox_lib::vault::{VaultDiagnosticKind, VaultMode};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tempfile::TempDir;

fn env_for(root: &Path, env_override: Option<&str>) -> VaultEnvironment {
    VaultEnvironment {
        env_vault_override: env_override.map(|s| s.to_string()),
        local_data_dir: Some(root.join("LocalAppData")),
        roaming_data_dir: Some(root.join("RoamingAppData")),
        documents_dir: Some(root.join("Documents")),
        home_dir: Some(root.join("Home")),
        exe_dir: None,
        allow_portable_override: false,
        portable_previously_initialized: None,
    }
}

fn find_absent_drive_path() -> Option<PathBuf> {
    for letter in ['Q', 'R', 'V', 'W', 'X', 'Y', 'Z'] {
        let drive = PathBuf::from(format!("{}:\\", letter));
        if !drive.exists() {
            return Some(drive.join("MissingNoteboxVault"));
        }
    }
    None
}

#[test]
fn test_stage1_fresh_install_separates_vault_config_and_instdir() {
    let tmp = TempDir::new().unwrap();
    let env = env_for(tmp.path(), None);

    // Simulate an installed binary dir at LocalAppData\Notebox that already exists
    let inst_dir = tmp.path().join("LocalAppData").join("Notebox");
    fs::create_dir_all(&inst_dir).unwrap();

    let (db_opt, status, lock_opt) = open_startup_vault(&env);
    let db = db_opt.expect("fresh install should succeed");
    assert!(lock_opt.is_some());
    assert!(status.connected);
    assert_eq!(status.mode, VaultMode::FirstLaunch);

    let expected_vault = default_installed_vault_dir(&tmp.path().join("LocalAppData"));
    let expected_cfg = config_file_path(&tmp.path().join("LocalAppData"));
    assert_eq!(PathBuf::from(&status.vault_path), expected_vault);
    assert_eq!(status.config_path.as_deref(), Some(expected_cfg.to_string_lossy().as_ref()));
    assert!(expected_vault.join(".notebox").join("notebox.db").exists());
    assert!(expected_cfg.exists());

    // Application installation directory ($INSTDIR) and %APPDATA%\Notebox remain untouched
    assert_eq!(fs::read_dir(&inst_dir).unwrap().count(), 0);
    assert!(!tmp.path().join("RoamingAppData").join("Notebox").exists());

    // Read pointer back
    let pointer = load_config_pointer(
        &expected_cfg,
        env.local_data_dir.as_deref(),
        env.roaming_data_dir.as_deref(),
    )
    .unwrap()
    .expect("config.json must exist");
    assert_eq!(pointer.schema_version, CONFIG_SCHEMA_VERSION);
    assert_eq!(PathBuf::from(pointer.vault_path), expected_vault);

    // Edit and restart -> resolves as InstalledConfig without re-seeding
    let note = create_note_core(&db, None, Some("First Launch Note".into()), Some("Body text".into())).unwrap();
    drop(db);
    drop(lock_opt);

    let (db2_opt, status2, lock2_opt) = open_startup_vault(&env);
    let db2 = db2_opt.expect("reopen should succeed");
    assert!(lock2_opt.is_some());
    assert!(status2.connected);
    assert_eq!(status2.mode, VaultMode::InstalledConfig);
    let keys = Mutex::new(HashMap::new());
    let detail = read_note_core(&db2, &keys, note.id).unwrap();
    assert_eq!(detail.title, "First Launch Note");
    assert_eq!(detail.content, "Body text");
}

#[test]
fn test_stage1_legacy_documents_discovery_does_not_silently_rename() {
    let tmp = TempDir::new().unwrap();
    let legacy_nf = tmp.path().join("Documents").join("NoteFlow");
    {
        let db = Database::new(legacy_nf.clone()).unwrap();
        create_note_core(&db, None, Some("Legacy Note".into()), Some("Preserved body".into())).unwrap();
    }

    let env = env_for(tmp.path(), None);
    let (db_opt, status, lock_opt) = open_startup_vault(&env);
    let db = db_opt.expect("legacy vault should open cleanly");
    assert!(lock_opt.is_some());
    assert!(status.connected);
    assert_eq!(status.mode, VaultMode::LegacyDocuments);
    assert_eq!(PathBuf::from(&status.vault_path), legacy_nf);
    // Crucial invariant: legacy NoteFlow folder was NOT silently renamed to Documents\Notebox
    assert!(legacy_nf.exists());
    assert!(!tmp.path().join("Documents").join("Notebox").exists());
    // config.json is NOT written silently when running in legacy Documents compatibility mode
    assert!(!config_file_path(&tmp.path().join("LocalAppData")).exists());

    let keys = Mutex::new(HashMap::new());
    let boot = bootstrap_app_core_with_status(&db, &keys, status).unwrap();
    assert!(boot.all_notes.iter().any(|n| n.title == "Legacy Note"));
}

#[test]
fn test_stage1_env_override_is_config_isolated_and_ignores_existing_config() {
    let tmp = TempDir::new().unwrap();
    let local_app = tmp.path().join("LocalAppData");
    let cfg_path = config_file_path(&local_app);

    // Put a broken config.json in installed location — EnvOverride must ignore it completely
    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
    fs::write(&cfg_path, "{broken-json").unwrap();

    let space_vault = tmp.path().join("My Space Override Vault (v3)");
    let env = env_for(tmp.path(), Some(&space_vault.to_string_lossy()));

    let (db_opt, status, _lock) = open_startup_vault(&env);
    assert!(db_opt.is_some());
    assert!(status.connected);
    assert_eq!(status.mode, VaultMode::EnvOverride);
    assert_eq!(PathBuf::from(&status.vault_path), space_vault);
    assert!(status.config_path.is_none());
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), "{broken-json");
}

#[test]
fn test_stage1_distinct_diagnostic_states_never_seed_empty_replacements() {
    let tmp = TempDir::new().unwrap();
    let local_app = tmp.path().join("LocalAppData");
    let cfg_path = config_file_path(&local_app);
    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();

    // 1. InvalidConfiguration (malformed JSON)
    fs::write(&cfg_path, "{invalid json").unwrap();
    let env = env_for(tmp.path(), None);
    let (db, status, _) = open_startup_vault(&env);
    assert!(db.is_none());
    assert!(!status.connected);
    assert_eq!(status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::InvalidConfiguration);

    // 1b. InvalidConfiguration (forbidden NSIS $INSTDIR target, including .. traversal bypass)
    let bad_inst_ptr = ConfigPointer {
        schema_version: CONFIG_SCHEMA_VERSION,
        vault_path: local_app.join("NoteboxData").join("..").join("Notebox").to_string_lossy().to_string(),
        previous_vault_path: None,
        previous_vault_archived_at: None,
        last_verified_at: None,
    };
    save_config_pointer_atomic(&cfg_path, &bad_inst_ptr).unwrap();
    let (db, status, _) = open_startup_vault(&env);
    assert!(db.is_none());
    assert_eq!(status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::InvalidConfiguration);

    // 2. MissingVault (configured folder does not exist — MUST NOT recreate/seed!)
    let missing_vault = tmp.path().join("ExpectedVaultFolder");
    save_config_pointer_atomic(
        &cfg_path,
        &ConfigPointer {
            schema_version: CONFIG_SCHEMA_VERSION,
            vault_path: missing_vault.to_string_lossy().to_string(),
            previous_vault_path: None,
            previous_vault_archived_at: None,
            last_verified_at: None,
        },
    )
    .unwrap();
    let (db, status, _) = open_startup_vault(&env);
    assert!(db.is_none());
    assert_eq!(status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::MissingVault);
    assert!(!missing_vault.exists(), "Must NEVER silently create missing configured vault");

    // 3. EmptyVault (folder exists, contains no DB or .md notes — MUST NOT seed!)
    fs::create_dir_all(&missing_vault).unwrap();
    let (db, status, _) = open_startup_vault(&env);
    assert!(db.is_none());
    assert_eq!(status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::EmptyVault);
    assert_eq!(fs::read_dir(&missing_vault).unwrap().count(), 0);

    // 4. CorruptedDatabase
    fs::create_dir_all(missing_vault.join(".notebox")).unwrap();
    fs::write(missing_vault.join(".notebox").join("notebox.db"), b"NOT_A_VALID_SQLITE_HEADER").unwrap();
    let (db, status, _) = open_startup_vault(&env);
    assert!(db.is_none());
    assert_eq!(status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::CorruptedDatabase);

    // 5. UnavailableDrive (non-existent Windows drive letter)
    if let Some(unavail_path) = find_absent_drive_path() {
        save_config_pointer_atomic(
            &cfg_path,
            &ConfigPointer {
                schema_version: CONFIG_SCHEMA_VERSION,
                vault_path: unavail_path.to_string_lossy().to_string(),
                previous_vault_path: None,
                previous_vault_archived_at: None,
                last_verified_at: None,
            },
        )
        .unwrap();
        let (db, status, _) = open_startup_vault(&env);
        assert!(db.is_none());
        assert_eq!(status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::UnavailableDrive);
    }

    // 6. InterruptedMigration (.migration-journal.json present blocks startup safely)
    let journal = migration_journal_path(&local_app);
    fs::write(&journal, r#"{"schema_version":1,"state":"staging"}"#).unwrap();
    let (db, status, _) = open_startup_vault(&env);
    assert!(db.is_none());
    assert_eq!(status.diagnostic.as_ref().unwrap().kind, VaultDiagnosticKind::InterruptedMigration);
    let _ = fs::remove_file(&journal);
}

#[test]
fn test_stage1_appstate_locked_note_and_session_vellum_compat() {
    let tmp = TempDir::new().unwrap();
    let env = env_for(tmp.path(), None);

    let (db_opt, status, lock_opt) = open_startup_vault(&env);
    let db = db_opt.expect("init ok");
    let locked_note = create_note_core(&db, None, Some("Secret Vault Note".into()), Some("Top secret".into())).unwrap();
    let keys = Mutex::new(HashMap::new());
    lock_note_core(&db, &keys, locked_note.id.clone(), "VaultPass99!".into()).unwrap();

    // Save session with vellum fallback compatibility check & sync_all atomic save
    let mut sess = SessionState {
        tabs: vec![],
        active_tab_id: None,
        sidebar_width: 240,
        note_list_width: 300,
        sidebar_collapsed: false,
        note_list_collapsed: false,
        selected_folder_id: None,
        selected_tag: None,
        selected_smart_folder: Some("all".into()),
        theme: "forest".into(),
        view_mode: "list".into(),
        word_wrap: true,
        auto_follow_active_tab: true,
        font_size: 15,
        line_height: 1.3,
        paragraph_spacing: 0.0,
        density: "comfortable".into(),
        zoom_level: None,
        sort_by: None,
        startup_view: "all".into(),
        confirm_tag_delete: true,
        confirm_permanent_delete: true,
        custom_ui_colors: None,
    };
    save_session_core(&db, sess.clone()).unwrap();
    sess.theme = "sunset".into();
    // Simulate legacy .vellum session when .notebox/session.json doesn't exist
    let nb_sess = db.get_vault_path().join(".notebox").join("session.json");
    let vellum_dir = db.get_vault_path().join(".vellum");
    fs::create_dir_all(&vellum_dir).unwrap();
    fs::rename(&nb_sess, vellum_dir.join("session.json")).unwrap();
    let loaded_sess = get_session_core(&db).unwrap().expect("should read .vellum/session.json");
    assert_eq!(loaded_sess.theme, "forest");

    drop(db);
    drop(lock_opt);

    // Reopen through resolver (InstalledConfig) and verify locked note & password unlock intact
    let (db2_opt, status2, _lock2) = open_startup_vault(&env);
    assert!(status2.connected);
    assert_eq!(status2.mode, VaultMode::InstalledConfig);
    let db2 = db2_opt.unwrap();
    let keys2 = Mutex::new(HashMap::new());
    let redacted = read_note_core(&db2, &keys2, locked_note.id.clone()).unwrap();
    assert!(redacted.locked);
    assert!(redacted.content.contains("[LOCKED NOTE]"));
    let unlocked = unlock_note_core(&db2, &keys2, locked_note.id, "VaultPass99!".into()).unwrap();
    assert_eq!(unlocked.content, "Top secret");

    // Verify disconnected AppState cleanly blocks DB access with diagnostic message
    let blocked_state = AppState::from_startup(None, status.clone(), None);
    let err = blocked_state.require_db().err().expect("disconnected AppState must refuse DB");
    assert!(!err.is_empty());

    // Unused variant sanity check: Ready mode allows tests
    assert!(matches!(resolve_startup_vault(&env), ResolvedVaultStartup::Ready { .. }));
}

#[test]
fn test_stage1_readonly_permission_and_win32_error_classification() {
    use notebox_lib::vault::win32::classify_io_error_kind;

    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("ReadableDir");
    fs::create_dir_all(&dir).unwrap();

    // ERROR_WRITE_PROTECT (19) classifies explicitly as ReadOnlyDirectory
    let ro_err = std::io::Error::from_raw_os_error(19);
    assert_eq!(classify_io_error_kind(&ro_err, &dir), VaultDiagnosticKind::ReadOnlyDirectory);

    // Readable dir + readonly attribute with ACCESS_DENIED (5) -> ReadOnlyDirectory
    let mut perms = fs::metadata(&dir).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&dir, perms.clone()).unwrap();
    let acc_err = std::io::Error::from_raw_os_error(5);
    assert_eq!(classify_io_error_kind(&acc_err, &dir), VaultDiagnosticKind::ReadOnlyDirectory);

    // Clear readonly attribute; ACCESS_DENIED on normal/inaccessible path -> PermissionDenied
    perms.set_readonly(false);
    fs::set_permissions(&dir, perms).unwrap();
    assert_eq!(classify_io_error_kind(&acc_err, &dir), VaultDiagnosticKind::PermissionDenied);

    // Missing drive letter classifies as UnavailableDrive even under raw OS errors
    if let Some(unavail_path) = find_absent_drive_path() {
        let not_ready = std::io::Error::from_raw_os_error(21);
        assert_eq!(classify_io_error_kind(&not_ready, &unavail_path), VaultDiagnosticKind::UnavailableDrive);
    }
}

#[test]
fn test_stage1_vault_lock_acquired_before_sqlite_validation() {
    use notebox_lib::vault::lock::VaultLock;

    let tmp = TempDir::new().unwrap();
    let local_app = tmp.path().join("LocalAppData");
    let config_root = local_app.join("NoteboxData");
    let vault_dir = config_root.join("vault");
    let cfg_path = config_file_path(&local_app);

    fs::create_dir_all(vault_dir.join(".notebox")).unwrap();
    fs::write(vault_dir.join(".notebox").join("notebox.db"), b"CORRUPTED_BYTES").unwrap();
    save_config_pointer_atomic(
        &cfg_path,
        &ConfigPointer {
            schema_version: CONFIG_SCHEMA_VERSION,
            vault_path: vault_dir.to_string_lossy().to_string(),
            previous_vault_path: None,
            previous_vault_archived_at: None,
            last_verified_at: None,
        },
    )
    .unwrap();

    let env = env_for(tmp.path(), None);
    let held_lock = VaultLock::acquire(&config_root).unwrap();
    let (db_locked, status_locked, lock_locked) = open_startup_vault(&env);
    assert!(db_locked.is_none());
    assert!(lock_locked.is_none());
    assert_eq!(
        status_locked.diagnostic.as_ref().unwrap().kind,
        VaultDiagnosticKind::PermissionDenied,
        "Lock contention must fail before touching SQLite notebox.db"
    );

    drop(held_lock);
    let (db_corrupt, status_corrupt, _) = open_startup_vault(&env);
    assert!(db_corrupt.is_none());
    assert_eq!(
        status_corrupt.diagnostic.as_ref().unwrap().kind,
        VaultDiagnosticKind::CorruptedDatabase
    );
}
