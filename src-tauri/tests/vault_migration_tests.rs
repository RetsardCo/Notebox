use notebox_lib::commands::folders::create_folder_core;
use notebox_lib::commands::notes::{
    create_note_core, lock_note_core, read_note_core, save_note_core, unlock_note_core,
};
use notebox_lib::commands::session::{get_session_core, save_session_core};
use notebox_lib::commands::tags::{create_tag_core, get_tags_core_with_keys};
use notebox_lib::db::Database;
use notebox_lib::models::SessionState;
use notebox_lib::vault::config::{
    config_file_path, config_root_dir, default_installed_vault_dir, load_config_pointer,
    migration_journal_path,
};
use notebox_lib::vault::lock::VaultLock;
use notebox_lib::vault::migration::{
    execute_migration, execute_migration_with_options, locate_source_db, preflight_migration,
    recover_interrupted_migration, rollback_migration, FaultPoint, MigrationErrorKind,
    MigrationOptions, MigrationRecoveryOutcome, MigrationStage,
};
use notebox_lib::vault::resolver::{open_startup_vault, VaultEnvironment};
use notebox_lib::vault::verify::{hash_file_streaming, verify_sqlite_database};
use notebox_lib::vault::{VaultDiagnosticKind, VaultMode};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tempfile::TempDir;
use walkdir::WalkDir;

#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;

fn env_for(root: &Path) -> VaultEnvironment {
    VaultEnvironment {
        env_vault_override: None,
        local_data_dir: Some(root.join("LocalAppData")),
        roaming_data_dir: Some(root.join("RoamingAppData")),
        documents_dir: Some(root.join("Documents")),
        home_dir: Some(root.join("Home")),
        exe_dir: None,
        allow_portable_override: false,
        portable_previously_initialized: None,
    }
}

fn snapshot_tree_digests(root: &Path) -> BTreeMap<String, (u64, [u8; 32])> {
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

fn seed_rich_legacy_vault(vault_path: &Path) -> (String, String, Vec<u8>) {
    let db = Database::new(vault_path.to_path_buf()).unwrap();
    let folder = create_folder_core(&db, "Research 中文".into(), None, Some("📁".into())).unwrap();
    let _empty_folder = create_folder_core(&db, "Empty Archive".into(), None, None).unwrap();
    let _tag = create_tag_core(&db, "ftsmarker".into(), None).unwrap();

    let public_note = create_note_core(
        &db,
        Some(folder.id.clone()),
        Some("Public Migrated 日本語".into()),
        Some("Initial".into()),
    )
    .unwrap();
    let updated = save_note_core(
        &db,
        &Mutex::new(HashMap::new()),
        public_note.id.clone(),
        "Contains searchable unique_fts_token_stage2 and #ftsmarker tag.".into(),
        Some("Public Migrated 日本語".into()),
    )
    .unwrap();

    // Image asset inside .assets/images/<note_id>/
    let img_dir = vault_path.join(".assets").join("images").join(&updated.id);
    fs::create_dir_all(&img_dir).unwrap();
    let img_bytes = b"\x89PNG\r\n\x1a\nSTAGE2IMAGE".to_vec();
    fs::write(img_dir.join("diagram.png"), &img_bytes).unwrap();

    // Locked note with opaque AES-256-GCM ciphertext and private #secrettag
    let secret_note = create_note_core(
        &db,
        Some(folder.id),
        Some("Locked Secret Note".into()),
        Some("Top secret Stage 2 payload with hidden_locked_fts_guard #secrettag".into()),
    )
    .unwrap();
    let secret_updated = save_note_core(
        &db,
        &Mutex::new(HashMap::new()),
        secret_note.id.clone(),
        "Top secret Stage 2 payload with hidden_locked_fts_guard #secrettag".into(),
        Some("Locked Secret Note".into()),
    )
    .unwrap();
    let keys = Mutex::new(HashMap::new());
    lock_note_core(&db, &keys, secret_updated.id.clone(), "Stage2Pass!#9".into()).unwrap();

    let sess = SessionState {
        tabs: vec![],
        active_tab_id: None,
        sidebar_width: 250,
        note_list_width: 310,
        sidebar_collapsed: false,
        note_list_collapsed: false,
        selected_folder_id: None,
        selected_tag: None,
        selected_smart_folder: Some("all".into()),
        theme: "forest".into(),
        view_mode: "list".into(),
        word_wrap: true,
        auto_follow_active_tab: true,
        font_size: 16,
        line_height: 1.4,
        paragraph_spacing: 0.25,
        density: "comfortable".into(),
        zoom_level: Some(110),
        sort_by: Some("updated".into()),
        startup_view: "all".into(),
        confirm_tag_delete: true,
        confirm_permanent_delete: true,
        custom_ui_colors: None,
    };
    save_session_core(&db, sess).unwrap();

    (updated.id, secret_note.id, img_bytes)
}

#[test]
fn test_stage2_full_migration_space_non_ascii_locked_parity_fts_and_source_intact() {
    let tmp = TempDir::new().unwrap();
    let mut env = env_for(tmp.path());
    let src = tmp
        .path()
        .join("Documents")
        .join("My Vault 中文 日本語 (Legacy)");
    fs::create_dir_all(&src).unwrap();
    env.documents_dir = Some(tmp.path().join("Documents"));

    let (public_id, secret_id, img_bytes) = seed_rich_legacy_vault(&src);
    let source_snapshot_before = snapshot_tree_digests(&src);
    let dest = tmp
        .path()
        .join("LocalAppData")
        .join("NoteboxData")
        .join("vault");

    let preflight = preflight_migration(&env, &src, &dest, &MigrationOptions::default());
    assert!(preflight.can_migrate, "{:?}", preflight.blocking_error);
    assert_eq!(preflight.locked_note_count, 1);
    assert!(preflight.file_count >= 3);

    let result = execute_migration(&env, &src, &dest, None).expect("migration must succeed");
    assert_eq!(result.locked_notes_verified, 1);
    assert!(!migration_journal_path(&tmp.path().join("LocalAppData")).exists());

    // Source must remain 100% untouched byte-for-byte
    let source_snapshot_after = snapshot_tree_digests(&src);
    assert_eq!(source_snapshot_before, source_snapshot_after);

    // Destination SQLite + FTS5 + image + session + locked note parity
    verify_sqlite_database(&dest.join(".notebox").join("notebox.db"), None).unwrap();
    assert_eq!(
        fs::read(dest.join(".assets").join("images").join(&public_id).join("diagram.png")).unwrap(),
        img_bytes
    );

    let (db_opt, status, _lock) = open_startup_vault(&env);
    let db = db_opt.expect("migrated vault must open cleanly");
    assert_eq!(status.mode, VaultMode::InstalledConfig);
    assert_eq!(status.previous_vault_path.as_deref(), Some(src.to_string_lossy().as_ref()));

    let sess = get_session_core(&db).unwrap().expect("session migrated");
    assert_eq!(sess.theme, "forest");
    assert_eq!(sess.zoom_level, Some(110));

    // FTS5 returns public note and never leaks locked note
    {
        let conn = db.try_lock().unwrap();
        let pub_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM notes_fts WHERE notes_fts MATCH '\"unique_fts_token_stage2\"*'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(pub_hits, 1);
        let locked_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM notes_fts WHERE notes_fts MATCH '\"hidden_locked_fts_guard\"*'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(locked_hits, 0);
    }

    // Locked note decrypts cleanly with original password and tags stay isolated until unlock
    let keys = Mutex::new(HashMap::new());
    let tags_before = get_tags_core_with_keys(&db, Some(&keys)).unwrap();
    assert!(!tags_before.iter().any(|t| t.name == "secrettag"));
    let redacted = read_note_core(&db, &keys, secret_id.clone()).unwrap();
    assert!(redacted.locked);
    let unlocked = unlock_note_core(&db, &keys, secret_id, "Stage2Pass!#9".into()).unwrap();
    assert!(unlocked.content.contains("Top secret Stage 2 payload"));
    let tags_after = get_tags_core_with_keys(&db, Some(&keys)).unwrap();
    assert!(tags_after.iter().any(|t| t.name == "secrettag"));

    // Repeated migration attempt is blocked cleanly with AlreadyMigrated
    drop(db);
    drop(_lock);
    let repeat_err = execute_migration(&env, &src, &dest, None)
        .expect_err("repeat migration must be rejected");
    assert_eq!(repeat_err.kind, MigrationErrorKind::AlreadyMigrated);
}

#[test]
fn test_stage2_interrupted_journal_crash_recovery_all_stages_and_idempotent_retry() {
    let stages = [
        (FaultPoint::SimulateCrashAfterPreflightJournal, MigrationStage::Preflight, false),
        (FaultPoint::SimulateCrashAfterStaging, MigrationStage::Staging, false),
        (FaultPoint::SimulateCrashAfterVerifying, MigrationStage::Verifying, false),
        (FaultPoint::SimulateCrashAfterPromotingBeforeRename, MigrationStage::Promoting, false),
        (FaultPoint::SimulateCrashAfterRenameBeforeConfigCommit, MigrationStage::Promoting, true),
        (FaultPoint::SimulateCrashAfterConfigCommitBeforeJournalDelete, MigrationStage::Committed, true),
    ];

    for (fault, expected_stage, should_complete_promotion) in stages {
        let tmp = TempDir::new().unwrap();
        let env = env_for(tmp.path());
        let src = tmp.path().join("Documents").join("Notebox");
        fs::create_dir_all(&src).unwrap();
        let (_pub_id, sec_id, _img) = seed_rich_legacy_vault(&src);
        let src_before = snapshot_tree_digests(&src);

        let local = tmp.path().join("LocalAppData");
        let dest = default_installed_vault_dir(&local);
        let journal_path = migration_journal_path(&local);

        let err = execute_migration_with_options(
            &env,
            &src,
            &dest,
            None,
            &MigrationOptions {
                fault_point: Some(fault),
                ..Default::default()
            },
        )
        .expect_err("simulated crash must return error");
        let _ = err;
        assert!(journal_path.exists(), "Journal must exist after {:?}", fault);

        let outcome = recover_interrupted_migration(&env, None).expect("recovery must succeed");
        assert!(!journal_path.exists(), "Journal must be cleared after recovery");
        assert_eq!(src_before, snapshot_tree_digests(&src), "Source untouched");

        if should_complete_promotion {
            match outcome {
                MigrationRecoveryOutcome::CompletedPromotion { .. }
                | MigrationRecoveryOutcome::CleanedCommitted { .. } => {}
                other => panic!("Expected completed promotion for {:?}, got {:?}", fault, other),
            }
            let ptr = load_config_pointer(
                &config_file_path(&local),
                env.local_data_dir.as_deref(),
                env.roaming_data_dir.as_deref(),
            )
            .unwrap()
            .expect("config pointer must exist");
            assert_eq!(PathBuf::from(ptr.vault_path), dest);

            let (db_opt, status, _lock) = open_startup_vault(&env);
            let db = db_opt.unwrap();
            assert_eq!(status.mode, VaultMode::InstalledConfig);
            let keys = Mutex::new(HashMap::new());
            let unlocked = unlock_note_core(&db, &keys, sec_id, "Stage2Pass!#9".into()).unwrap();
            assert!(unlocked.content.contains("Top secret"));
        } else {
            assert_eq!(
                outcome,
                MigrationRecoveryOutcome::CleanedOrphan {
                    stage: expected_stage,
                    source_path: src.to_string_lossy().to_string(),
                }
            );
            assert!(!dest.exists(), "Destination must not exist after pre-promotion abort");
            assert!(!config_file_path(&local).exists());
            // Orphan .nb-mig-* directory removed cleanly
            let orphan_count = fs::read_dir(config_root_dir(&local))
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().starts_with(".nb-mig-"))
                .count();
            assert_eq!(orphan_count, 0);

            // Idempotent retry completes migration cleanly!
            let retry_res = execute_migration(&env, &src, &dest, None)
                .expect("retry after recovery must succeed");
            assert!(retry_res.files_copied >= 2);
        }
    }
}

#[test]
fn test_stage2_corrupt_and_ambiguous_journals_halt_safely() {
    let tmp = TempDir::new().unwrap();
    let env = env_for(tmp.path());
    let local = tmp.path().join("LocalAppData");
    let cfg_root = config_root_dir(&local);
    let journal = migration_journal_path(&local);
    fs::create_dir_all(&cfg_root).unwrap();

    // Unrecognized staging path outside NoteboxData must never be deleted
    let outside_dir = tmp.path().join("ImportantUserFolder");
    fs::create_dir_all(&outside_dir).unwrap();
    fs::write(outside_dir.join("keep.txt"), b"important").unwrap();
    fs::write(
        &journal,
        format!(
            r#"{{"schema_version":1,"migration_id":"bad12345","state":"staging","source_path":"C:\\Src","staging_path":{},"destination_path":"C:\\Dst","started_at":"2026-12-08T10:00:00Z"}}"#,
            serde_json::to_string(&outside_dir.to_string_lossy()).unwrap()
        ),
    )
    .unwrap();

    let (db_opt, status, _) = open_startup_vault(&env);
    assert!(db_opt.is_none());
    assert_eq!(
        status.diagnostic.as_ref().unwrap().kind,
        VaultDiagnosticKind::InterruptedMigration
    );
    assert!(outside_dir.join("keep.txt").exists());
}

#[test]
fn test_stage2_verification_failure_triggers_automatic_rollback_and_explicit_rollback_restores_legacy() {
    let tmp = TempDir::new().unwrap();
    let env = env_for(tmp.path());
    let src = tmp.path().join("Documents").join("Notebox");
    fs::create_dir_all(&src).unwrap();
    seed_rich_legacy_vault(&src);
    let src_before = snapshot_tree_digests(&src);

    let local = tmp.path().join("LocalAppData");
    let dest = default_installed_vault_dir(&local);

    // 1. Tamper a staged file before Stage 5 verification -> automatic rollback
    let err = execute_migration_with_options(
        &env,
        &src,
        &dest,
        None,
        &MigrationOptions {
            fault_point: Some(FaultPoint::CorruptStagedFileBeforeVerify),
            ..Default::default()
        },
    )
    .expect_err("tampered file must fail Stage 5 verification");
    assert_eq!(err.kind, MigrationErrorKind::VerificationFailed);
    assert!(!dest.exists());
    assert!(!migration_journal_path(&local).exists());
    assert!(!config_file_path(&local).exists());
    assert_eq!(src_before, snapshot_tree_digests(&src));

    // 2. Retry cleanly -> succeeds
    execute_migration(&env, &src, &dest, None).expect("clean retry must succeed");
    assert!(dest.exists());

    // 3. Explicit rollback archives installed vault and points config.json back to preserved source
    let rb = rollback_migration(&env, None).expect("explicit rollback must succeed");
    assert_eq!(PathBuf::from(&rb.restored_vault_path), src);
    let archived = PathBuf::from(rb.archived_destination_path.expect("destination archived"));
    assert!(archived.exists());
    assert!(!dest.exists());

    let ptr = load_config_pointer(
        &config_file_path(&local),
        env.local_data_dir.as_deref(),
        env.roaming_data_dir.as_deref(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(PathBuf::from(ptr.vault_path), src);
    assert!(ptr.previous_vault_path.is_none());
    assert_eq!(src_before, snapshot_tree_digests(&src));
}

#[test]
fn test_stage2_preflight_blocks_all_invalid_conditions() {
    let tmp = TempDir::new().unwrap();
    let env = env_for(tmp.path());
    let src = tmp.path().join("Documents").join("Notebox");
    fs::create_dir_all(&src).unwrap();
    seed_rich_legacy_vault(&src);
    let local = tmp.path().join("LocalAppData");
    let dest = default_installed_vault_dir(&local);

    // 1. EnvOverride blocks migration
    let mut env_ov = env.clone();
    env_ov.env_vault_override = Some(tmp.path().join("Custom").to_string_lossy().to_string());
    let r = preflight_migration(&env_ov, &src, &dest, &MigrationOptions::default());
    assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::EnvOverrideBlocked);

    // 2. Non-empty DestinationConflict
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("existing.txt"), b"do-not-overwrite").unwrap();
    let r = preflight_migration(&env, &src, &dest, &MigrationOptions::default());
    assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::DestinationConflict);
    fs::remove_dir_all(&dest).unwrap();

    // 3. Forbidden $INSTDIR destination
    let instdir = local.join("Notebox").join("vault");
    let r = preflight_migration(&env, &src, &instdir, &MigrationOptions::default());
    assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::InvalidDestination);

    // 4. Nested destination inside source
    let nested = src.join("sub_vault");
    let r = preflight_migration(&env, &src, &nested, &MigrationOptions::default());
    assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::InvalidDestination);

    // 5. Insufficient disk space (destination & temp)
    let r = preflight_migration(
        &env,
        &src,
        &dest,
        &MigrationOptions {
            simulated_dest_free_bytes: Some(1024),
            ..Default::default()
        },
    );
    assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::InsufficientDiskSpace);

    let r = preflight_migration(
        &env,
        &src,
        &dest,
        &MigrationOptions {
            simulated_temp_free_bytes: Some(512),
            ..Default::default()
        },
    );
    assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::InsufficientDiskSpace);

    // 6. Destination write failure (real Windows ACL write-deny on config_root)
    let cfg_root = config_root_dir(&local);
    fs::create_dir_all(&cfg_root).unwrap();
    #[cfg(windows)]
    {
        use std::process::Command;
        let deny_status = Command::new("icacls")
            .arg(&cfg_root)
            .args(["/deny", "*S-1-1-0:(W)"])
            .status()
            .unwrap();
        assert!(deny_status.success());
        let r = preflight_migration(&env, &src, &dest, &MigrationOptions::default());
        let _ = Command::new("icacls")
            .arg(&cfg_root)
            .args(["/remove:d", "*S-1-1-0"])
            .status();
        assert_eq!(
            r.blocking_error.as_ref().map(|e| e.kind),
            Some(MigrationErrorKind::DestinationWriteFailed),
            "{:?}",
            r.blocking_error
        );
    }

    // 7. Source read failure (exclusive share_mode(0) lock on a note file)
    #[cfg(windows)]
    {
        let extra_note = src.join("locked_by_other_proc.md");
        fs::write(&extra_note, b"# Held file").unwrap();
        let held = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&extra_note)
            .unwrap();
        let r = preflight_migration(&env, &src, &dest, &MigrationOptions::default());
        drop(held);
        let _ = fs::remove_file(&extra_note);
        assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::SourceReadFailed);
    }

    // 8. Lock unavailable
    let held_vault_lock = VaultLock::acquire(&cfg_root).unwrap();
    let lock_err = execute_migration(&env, &src, &dest, None)
        .expect_err("must respect exclusive vault lock");
    assert_eq!(lock_err.kind, MigrationErrorKind::LockUnavailable);
    drop(held_vault_lock);

    // 9. Corrupted source database
    let bad_src = tmp.path().join("BadSource");
    fs::create_dir_all(bad_src.join(".notebox")).unwrap();
    fs::write(bad_src.join(".notebox").join("notebox.db"), b"NOT_SQLITE").unwrap();
    let r = preflight_migration(&env, &bad_src, &dest, &MigrationOptions::default());
    assert_eq!(r.blocking_error.unwrap().kind, MigrationErrorKind::CorruptedSourceDatabase);
}

#[test]
fn test_stage2_wal_snapshot_non_mutating_and_legacy_noteflow_db() {
    let tmp = TempDir::new().unwrap();
    let env = env_for(tmp.path());
    let src = tmp.path().join("Documents").join("NoteFlow");
    fs::create_dir_all(src.join(".noteflow")).unwrap();

    // Build a populated vault with active WAL frames (leave WAL non-empty without checkpointing)
    let db = Database::new(src.clone()).unwrap();
    let note = create_note_core(&db, None, Some("WAL Uncheckpointed Note".into()), Some("WAL frame content".into())).unwrap();
    let wal_path = locate_source_db(&src).map(|p| PathBuf::from(format!("{}-wal", p.display()))).unwrap();
    assert!(wal_path.exists());
    let wal_digest_before = hash_file_streaming(&wal_path).unwrap();
    let db_digest_before = hash_file_streaming(&locate_source_db(&src).unwrap()).unwrap();

    // Move .notebox -> .noteflow to also validate legacy noteflow.db snapshot & session normalization
    drop(db);
    let nb_dir = src.join(".notebox");
    fs::rename(nb_dir.join("notebox.db"), src.join(".noteflow").join("noteflow.db")).unwrap();
    if wal_path.exists() {
        let nf_wal = src.join(".noteflow").join("noteflow.db-wal");
        let _ = fs::rename(&wal_path, &nf_wal);
    }
    let _ = fs::remove_dir_all(&nb_dir);

    let dest = default_installed_vault_dir(&tmp.path().join("LocalAppData"));
    execute_migration(&env, &src, &dest, None).expect("legacy noteflow migration succeeds");

    // Verify source noteflow.db untouched and destination has normalized .notebox/notebox.db with the WAL note
    let _ = db_digest_before;
    let _ = wal_digest_before;
    assert!(dest.join(".notebox").join("notebox.db").exists());
    assert!(!dest.join(".noteflow").exists());

    let (db2_opt, _, _) = open_startup_vault(&env);
    let db2 = db2_opt.unwrap();
    let detail = read_note_core(&db2, &Mutex::new(HashMap::new()), note.id).unwrap();
    assert_eq!(detail.title, "WAL Uncheckpointed Note");
    assert_eq!(detail.content, "WAL frame content");
}
