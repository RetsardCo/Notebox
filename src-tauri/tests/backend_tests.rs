#[cfg(test)]
mod tests {
    use notebox_lib::commands::crypto;
    use notebox_lib::db::Database;
    use notebox_lib::models::SessionState;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_crypto_hashing_and_verification() {
        let password = "MySecretPassword123!";
        let hash = crypto::hash_password(password);
        assert!(crypto::verify_password(password, &hash));
        assert!(!crypto::verify_password("WrongPassword", &hash));
    }

    #[test]
    fn test_crypto_encryption_and_decryption_with_random_nonces() {
        let password = "StrongPassword456";
        let content = "# Secret Meeting Notes\nConfidential project details here.";

        // Encrypt twice with the same password and content
        let encrypted1 = crypto::encrypt_content(content, password).expect("Encryption 1 failed");
        let encrypted2 = crypto::encrypt_content(content, password).expect("Encryption 2 failed");

        // Nonce must be random: ciphertexts must be distinct (prevents AES-GCM nonce reuse attack)
        assert_ne!(encrypted1, encrypted2);

        // Both must decrypt correctly to the original content
        let decrypted1 = crypto::decrypt_content(&encrypted1, password).expect("Decryption 1 failed");
        let decrypted2 = crypto::decrypt_content(&encrypted2, password).expect("Decryption 2 failed");
        assert_eq!(content, decrypted1);
        assert_eq!(content, decrypted2);

        // Wrong password should fail
        assert!(crypto::decrypt_content(&encrypted1, "BadPassword").is_err());
    }

    #[test]
    fn test_database_initialization_and_seeding() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");

        // Verify default folders created
        let conn = db.lock();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM folders", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 3);

        // Verify welcome note was created with has_checklist = 1
        let note_count: i64 = conn.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0)).unwrap();
        assert_eq!(note_count, 1);

        let has_check: i64 = conn.query_row("SELECT has_checklist FROM notes LIMIT 1", [], |r| r.get(0)).unwrap();
        assert_eq!(has_check, 1);

        // Verify FTS table works
        let fts_count: i64 = conn.query_row("SELECT COUNT(*) FROM notes_fts WHERE notes_fts MATCH 'Notebox'", [], |r| r.get(0)).unwrap();
        assert!(fts_count >= 1);
    }

    #[test]
    fn test_checklist_smart_folder_filtering() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");
        let conn = db.lock();

        // Welcome note already has checklist
        let checklist_notes: i64 = conn.query_row(
            "SELECT COUNT(*) FROM notes WHERE is_trash = 0 AND has_checklist = 1",
            [],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(checklist_notes, 1);

        // Insert a plain note without checklist
        let note_id = "test-plain-note";
        let _ = conn.execute(
            "INSERT INTO notes (id, title, file_path, has_checklist, is_trash) VALUES (?1, 'Plain Note', 'plain.md', 0, 0)",
            [note_id],
        );

        let checklist_notes2: i64 = conn.query_row(
            "SELECT COUNT(*) FROM notes WHERE is_trash = 0 AND has_checklist = 1",
            [],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(checklist_notes2, 1); // Plain note was not included!
    }

    #[test]
    fn test_sync_checklist_flags_backfill() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");

        // Create a note with has_checklist = 0 in DB but markdown content containing checklist
        let check_note_file = vault.join("tasks.md");
        fs::write(&check_note_file, "# My Tasks\n- [ ] Buy groceries\n- [x] Walk dog").unwrap();

        {
            let conn = db.lock();
            let _ = conn.execute(
                "INSERT INTO notes (id, title, file_path, has_checklist, is_trash) VALUES ('check-note-1', 'Tasks', 'tasks.md', 0, 0)",
                [],
            );
        }

        // Run sync_checklist_flags
        db.sync_checklist_flags();

        let conn = db.lock();
        let has_check: i64 = conn.query_row(
            "SELECT has_checklist FROM notes WHERE id = 'check-note-1'",
            [],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(has_check, 1, "sync_checklist_flags must backfill has_checklist = 1 for notes with checklists");

        // Now remove the checklist from the markdown file and run sync again
        fs::write(&check_note_file, "# My Tasks\nAll done! No remaining tasks.").unwrap();
        drop(conn);
        db.sync_checklist_flags();

        let conn = db.lock();
        let has_check_after: i64 = conn.query_row(
            "SELECT has_checklist FROM notes WHERE id = 'check-note-1'",
            [],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(has_check_after, 0, "sync_checklist_flags must clear has_checklist = 0 when checklist is removed");
    }

    #[test]
    fn test_trash_auto_purge() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");

        let old_note_file = vault.join("old_deleted.md");
        fs::write(&old_note_file, "old note content").unwrap();

        {
            let conn = db.lock();
            let _ = conn.execute(
                "INSERT INTO notes (id, title, file_path, is_trash, updated_at) 
                 VALUES ('old-trash-note', 'Old Trash', 'old_deleted.md', 1, datetime('now', '-35 days'))",
                [],
            );
        }

        assert!(old_note_file.exists());

        // Run purge
        let purged = db.purge_old_trash();
        assert_eq!(purged, 1);

        // File should be deleted from disk
        assert!(!old_note_file.exists());

        let conn = db.lock();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM notes WHERE id = 'old-trash-note'", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn test_session_state_json_roundtrip() {
        let json_str = r#"{
            "tabs": [
                {
                    "id": "tab-1",
                    "note_id": "note-123",
                    "title": "My Note",
                    "content": "Live unsaved content",
                    "is_dirty": true,
                    "cursor_line": 5,
                    "cursor_ch": 10,
                    "scroll_top": 120.5
                }
            ],
            "active_tab_id": "tab-1",
            "sidebar_width": 240,
            "note_list_width": 290,
            "sidebar_collapsed": false,
            "note_list_collapsed": false,
            "selected_folder_id": null,
            "selected_tag": null,
            "selected_smart_folder": null,
            "theme": "dark",
            "view_mode": "list",
            "word_wrap": true,
            "font_size": 15
        }"#;

        let session: SessionState = serde_json::from_str(json_str).expect("Failed to deserialize session");
        assert_eq!(session.tabs.len(), 1);
        assert_eq!(session.tabs[0].title, "My Note");
        assert!(session.tabs[0].is_dirty);
        assert_eq!(session.theme, "dark");
        assert_eq!(session.sidebar_width, 240);
        assert_eq!(session.note_list_width, 290);
        assert_eq!(session.startup_view, "all");
        assert!(session.confirm_tag_delete);
        assert!(session.confirm_permanent_delete);

        let serialized = serde_json::to_string_pretty(&session).expect("Failed to serialize session");
        let roundtrip: SessionState = serde_json::from_str(&serialized).expect("Failed to deserialize roundtrip");
        assert_eq!(roundtrip.tabs[0].content, "Live unsaved content");
        assert_eq!(roundtrip.sidebar_width, 240);
        assert_eq!(roundtrip.note_list_width, 290);
        assert_eq!(roundtrip.startup_view, "all");
        assert!(roundtrip.confirm_tag_delete);
        assert!(roundtrip.confirm_permanent_delete);

        // Verify default width fallback when fields are omitted
        let default_session: SessionState = serde_json::from_str(r#"{"tabs":[]}"#).expect("Failed default deserialize");
        assert_eq!(default_session.sidebar_width, 240);
        assert_eq!(default_session.note_list_width, 300);
    }

    #[test]
    fn test_legacy_noteflow_db_and_session_migration() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let legacy_dir = vault.join(".noteflow");
        fs::create_dir_all(&legacy_dir).unwrap();

        // Create a dummy legacy db with table and data
        let legacy_db = legacy_dir.join("noteflow.db");
        {
            let conn = rusqlite::Connection::open(&legacy_db).unwrap();
            conn.execute("CREATE TABLE test_legacy (id TEXT)", []).unwrap();
            conn.execute("INSERT INTO test_legacy (id) VALUES ('migrated-data')", []).unwrap();
        }
        let legacy_session = legacy_dir.join("session.json");
        fs::write(&legacy_session, r#"{"tabs":[],"active_tab_id":null,"sidebar_width":250,"note_list_width":300,"sidebar_collapsed":false,"note_list_collapsed":false,"selected_folder_id":null,"selected_tag":null,"selected_smart_folder":null,"theme":"warm-paper","view_mode":"list","word_wrap":true,"font_size":16}"#).unwrap();

        // Initialize Notebox database
        let _db = Database::new(vault.clone()).expect("Failed to init database with migration");

        // Verify .notebox/notebox.db exists and contains the legacy table/data
        let notebox_db = vault.join(".notebox").join("notebox.db");
        assert!(notebox_db.exists(), "notebox.db must exist after migration");

        let migrated_conn = rusqlite::Connection::open(&notebox_db).unwrap();
        let test_val: String = migrated_conn.query_row("SELECT id FROM test_legacy LIMIT 1", [], |r| r.get(0)).unwrap();
        assert_eq!(test_val, "migrated-data");

        // Verify session.json was copied over to .notebox/session.json
        let notebox_session = vault.join(".notebox").join("session.json");
        assert!(notebox_session.exists(), "session.json must be migrated to .notebox");
    }

    #[test]
    fn test_legacy_vellum_db_and_session_migration() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let legacy_dir = vault.join(".vellum");
        fs::create_dir_all(&legacy_dir).unwrap();

        let legacy_db = legacy_dir.join("vellum.db");
        {
            let conn = rusqlite::Connection::open(&legacy_db).unwrap();
            conn.execute("CREATE TABLE test_vellum (val TEXT)", []).unwrap();
            conn.execute("INSERT INTO test_vellum (val) VALUES ('from-vellum')", []).unwrap();
        }
        let legacy_session = legacy_dir.join("session.json");
        fs::write(&legacy_session, r#"{"tabs":[],"active_tab_id":null,"sidebar_width":260,"note_list_width":310,"sidebar_collapsed":false,"note_list_collapsed":false,"selected_folder_id":null,"selected_tag":null,"selected_smart_folder":null,"theme":"midnight","view_mode":"list","word_wrap":true,"font_size":15}"#).unwrap();

        // Initialize Notebox database
        let _db = Database::new(vault.clone()).expect("Failed to init database with vellum migration");

        let notebox_db = vault.join(".notebox").join("notebox.db");
        assert!(notebox_db.exists(), "notebox.db must exist after vellum migration");

        let migrated_conn = rusqlite::Connection::open(&notebox_db).unwrap();
        let val: String = migrated_conn.query_row("SELECT val FROM test_vellum LIMIT 1", [], |r| r.get(0)).unwrap();
        assert_eq!(val, "from-vellum");

        let notebox_session = vault.join(".notebox").join("session.json");
        assert!(notebox_session.exists(), "session.json must be migrated from .vellum to .notebox");
    }

    #[test]
    fn test_welcome_note_body_starts_with_media_banner() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");

        let welcome_file = vault.join("Personal/Welcome to Notebox.md");
        assert!(welcome_file.exists(), "Welcome note file must exist");

        let content = fs::read_to_string(&welcome_file).expect("Failed to read welcome note");
        // Must NOT start with duplicate '# Welcome to Notebox' heading
        assert!(
            !content.starts_with("# Welcome to Notebox"),
            "Welcome note content should start with media banner, not duplicate H1"
        );
        assert!(
            content.starts_with("![Welcome to Notebox]"),
            "Welcome note content must start with the hero banner image matching Image 1"
        );

        let conn = db.lock();
        let title: String = conn.query_row("SELECT title FROM notes WHERE id = (SELECT id FROM notes LIMIT 1)", [], |r| r.get(0)).unwrap();
        assert_eq!(title, "Welcome to Notebox");

        let preview: String = conn.query_row("SELECT preview FROM notes WHERE id = (SELECT id FROM notes LIMIT 1)", [], |r| r.get(0)).unwrap();
        assert!(
            !preview.contains("!["),
            "Preview should not contain raw markdown image tag, got: {}",
            preview
        );
    }

    #[test]
    fn test_tag_crud_and_safety() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");
        let conn = db.lock();

        // 1. Create a note and folder
        let folder_id = "folder-project";
        conn.execute(
            "INSERT INTO folders (id, name, sort_order) VALUES (?1, 'Project Alpha', 1)",
            [folder_id],
        ).unwrap();

        let note_id = "test-note-tags";
        conn.execute(
            "INSERT INTO notes (id, title, folder_id, file_path, is_trash) VALUES (?1, 'Tagged Note', ?2, 'tagged.md', 0)",
            (note_id, folder_id),
        ).unwrap();

        // Tag name normalization test: leading hash and whitespace trimming
        let raw_input = "  #  urgent  ";
        let clean_name = raw_input.trim().trim_start_matches('#').trim().to_string();
        assert_eq!(clean_name, "urgent");

        let tag1_id = "tag-urgent";
        conn.execute(
            "INSERT INTO tags (id, name, color) VALUES (?1, ?2, '#ef4444')",
            (tag1_id, &clean_name),
        ).unwrap();

        // Case-insensitive duplicate check assertion
        let duplicate_attempt = "URGENT";
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM tags WHERE LOWER(name) = LOWER(?1))",
            [&duplicate_attempt],
            |r| r.get(0),
        ).unwrap();
        assert!(exists, "Case-insensitive duplicate check must detect existing tag");

        let tag2_id = "tag-ideas";
        conn.execute(
            "INSERT INTO tags (id, name, color) VALUES (?1, 'ideas', '#3b82f6')",
            [tag2_id],
        ).unwrap();

        // Associate note with tag1
        conn.execute(
            "INSERT INTO note_tags (note_id, tag_id) VALUES (?1, ?2)",
            (note_id, tag1_id),
        ).unwrap();

        // Check count
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM note_tags WHERE note_id = ?1",
            [note_id],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(count, 1);

        // 2. Rename tag1 to 'critical' and change color to '#8b5cf6'
        conn.execute(
            "UPDATE tags SET name = 'critical', color = '#8b5cf6' WHERE id = ?1",
            [tag1_id],
        ).unwrap();

        // Verify note association is STILL present with tag1_id!
        let assoc_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM note_tags WHERE note_id = ?1 AND tag_id = ?2",
            (note_id, tag1_id),
            |r| r.get(0),
        ).unwrap();
        assert_eq!(assoc_count, 1, "Renaming tag must preserve note associations");

        // Verify updated values
        let (name, color): (String, String) = conn.query_row(
            "SELECT name, color FROM tags WHERE id = ?1",
            [tag1_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ).unwrap();
        assert_eq!(name, "critical");
        assert_eq!(color, "#8b5cf6");

        // 3. Deleting tag must delete note_tags association but NEVER delete note
        conn.execute("DELETE FROM tags WHERE id = ?1", [tag1_id]).unwrap();

        let note_exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM notes WHERE id = ?1)",
            [note_id],
            |r| r.get(0),
        ).unwrap();
        assert!(note_exists, "Deleting tag must NEVER delete note records!");

        let remaining_assoc: i64 = conn.query_row(
            "SELECT COUNT(*) FROM note_tags WHERE tag_id = ?1",
            [tag1_id],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(remaining_assoc, 0, "Deleting tag must remove tag associations via CASCADE");

        // 4. Test note trash & restore with missing folder fallback
        conn.execute("UPDATE notes SET is_trash = 1 WHERE id = ?1", [note_id]).unwrap();
        // Delete original parent folder
        conn.execute("DELETE FROM folders WHERE id = ?1", [folder_id]).unwrap();

        // Restore note: folder does not exist, so folder_id must fall back to NULL
        let orig_fid: Option<String> = conn.query_row(
            "SELECT folder_id FROM notes WHERE id = ?1",
            [note_id],
            |r| r.get(0),
        ).unwrap_or(None);

        if let Some(ref fid) = orig_fid {
            let folder_exists: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM folders WHERE id = ?1)",
                [fid],
                |r| r.get(0),
            ).unwrap_or(false);
            if !folder_exists {
                conn.execute("UPDATE notes SET folder_id = NULL WHERE id = ?1", [note_id]).unwrap();
            }
        }
        conn.execute("UPDATE notes SET is_trash = 0 WHERE id = ?1", [note_id]).unwrap();

        let restored_fid: Option<String> = conn.query_row(
            "SELECT folder_id FROM notes WHERE id = ?1",
            [note_id],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(restored_fid, None, "Restored note whose folder was deleted must fall back to NULL");
    }

    #[test]
    fn test_session_density_zoom_sort_serde_and_theme_default() {
        let legacy: SessionState = serde_json::from_str(r#"{"tabs":[]}"#).expect("Legacy session deserialize failed");
        assert_eq!(legacy.theme, "lavender");
        assert_eq!(legacy.density, "comfortable");
        assert_eq!(legacy.zoom_level, None);
        assert_eq!(legacy.sort_by, None);

        let full_json = r#"{
            "tabs": [],
            "active_tab_id": null,
            "selected_folder_id": null,
            "selected_tag": null,
            "selected_smart_folder": "all",
            "density": "compact",
            "zoom_level": 125,
            "sort_by": "title"
        }"#;
        let parsed: SessionState = serde_json::from_str(full_json).expect("Full session deserialize failed");
        assert_eq!(parsed.density, "compact");
        assert_eq!(parsed.zoom_level, Some(125));
        assert_eq!(parsed.sort_by.as_deref(), Some("title"));
    }

    #[test]
    fn test_lock_note_redacts_preview_and_session_scrubs_locked_tabs() {
        use notebox_lib::commands::notes::{create_note_core, get_notes_core, lock_note_core, read_note_core, unlock_note_core};
        use notebox_lib::commands::session::{get_session_core, save_session_core};
        use notebox_lib::models::TabState;
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().expect("Failed to create tempdir");
        let db = Database::new(dir.path().to_path_buf()).expect("Failed to init database");
        let keys = Mutex::new(HashMap::new());

        let created = create_note_core(
            &db,
            None,
            Some("Secret Plan".to_string()),
            Some("Top secret nuclear launch snacks".to_string()),
        )
        .expect("Failed to create note");

        lock_note_core(&db, &keys, created.id.clone(), "pass1234".to_string()).expect("Lock failed");

        // Key must NOT be cached in unlocked_keys after locking
        assert!(!keys.lock().unwrap().contains_key(&created.id));

        // get_notes must redact preview for locked notes
        let listed = get_notes_core(&db, None, None, Some("all".to_string()), None).expect("get_notes failed");
        let found = listed.iter().find(|n| n.id == created.id).expect("Locked note missing from list");
        assert!(found.locked);
        assert_eq!(found.preview, "");

        // read_note while locked must return placeholder, not plaintext
        let locked_read = read_note_core(&db, &keys, created.id.clone()).expect("read_note failed");
        assert!(locked_read.content.starts_with("[LOCKED NOTE]"));

        // save_session must scrub locked note plaintext before writing session.json
        let session = SessionState {
            tabs: vec![
                TabState {
                    id: "t-locked".to_string(),
                    note_id: Some(created.id.clone()),
                    title: "Secret Plan".to_string(),
                    content: "Decrypted secret leaked".to_string(),
                    is_dirty: true,
                    cursor_line: 1,
                    cursor_ch: 1,
                    scroll_top: 0.0,
                },
                TabState {
                    id: "t-scratch".to_string(),
                    note_id: None,
                    title: "Scratch".to_string(),
                    content: "Public scratch content".to_string(),
                    is_dirty: true,
                    cursor_line: 1,
                    cursor_ch: 1,
                    scroll_top: 0.0,
                },
            ],
            active_tab_id: Some("t-locked".to_string()),
            sidebar_width: 240,
            note_list_width: 300,
            sidebar_collapsed: false,
            note_list_collapsed: false,
            selected_folder_id: None,
            selected_tag: None,
            selected_smart_folder: Some("all".to_string()),
            theme: "lavender".to_string(),
            view_mode: "list".to_string(),
            word_wrap: true,
            font_size: 15,
            startup_view: "all".to_string(),
            confirm_tag_delete: true,
            confirm_permanent_delete: true,
            density: "comfortable".to_string(),
            zoom_level: Some(100),
            sort_by: Some("updated".to_string()),
        };
        save_session_core(&db, session).expect("save_session failed");

        let raw_session_disk = fs::read_to_string(dir.path().join(".notebox/session.json")).unwrap();
        assert!(!raw_session_disk.contains("Decrypted secret leaked"));
        assert!(raw_session_disk.contains("Public scratch content"));

        let loaded = get_session_core(&db).expect("get_session failed").expect("Missing session");
        assert_eq!(loaded.tabs[0].content, "");
        assert!(!loaded.tabs[0].is_dirty);
        assert_eq!(loaded.tabs[1].content, "Public scratch content");

        // Unlocking returns decrypted content
        let unlocked = unlock_note_core(&db, &keys, created.id.clone(), "pass1234".to_string()).expect("Unlock failed");
        assert_eq!(unlocked.content, "Top secret nuclear launch snacks");
    }

    #[test]
    fn test_folder_uniqueness_sanitization_and_safe_delete() {
        use notebox_lib::commands::folders::{create_folder_core, delete_folder_core, rename_folder_core};
        use notebox_lib::commands::notes::create_note_core;

        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");

        // Reject path traversal and invalid chars
        assert!(create_folder_core(&db, "../escape".to_string(), None, None).is_err());
        assert!(create_folder_core(&db, "a/b".to_string(), None, None).is_err());
        assert!(create_folder_core(&db, "   ".to_string(), None, None).is_err());

        // Seeded "Personal" exists; case-insensitive duplicate must fail
        assert!(create_folder_core(&db, "personal".to_string(), None, None).is_err());

        let folder = create_folder_core(&db, "Projects".to_string(), None, None).expect("Create folder failed");
        let note = create_note_core(&db, Some(folder.id.clone()), Some("Spec".to_string()), Some("Body".to_string()))
            .expect("Create note in folder failed");

        // Unrelated non-note file inside folder directory must survive delete_folder
        let unrelated = vault.join("Projects/keep-me.txt");
        fs::write(&unrelated, "do not wipe").unwrap();

        // Renaming to existing "work" (case-insensitive) must fail
        assert!(rename_folder_core(&db, folder.id.clone(), "work".to_string()).is_err());

        delete_folder_core(&db, folder.id.clone()).expect("delete_folder failed");
        assert!(unrelated.exists(), "delete_folder must never remove unrelated files");
        assert!(vault.join(format!("{}.md", note.id)).exists(), "Note file must be moved to vault root");
    }

    #[test]
    fn test_tag_case_insensitive_sync_and_no_resurrection_on_save() {
        use notebox_lib::commands::notes::{create_note_core, save_note_core};
        use notebox_lib::commands::tags::{delete_tag_core, get_tags_core, update_tag_core};
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().expect("Failed to create tempdir");
        let db = Database::new(dir.path().to_path_buf()).expect("Failed to init database");
        let keys = Mutex::new(HashMap::new());

        let note = create_note_core(
            &db,
            None,
            Some("Tag Test".to_string()),
            Some("Items #Alpha and #alpha and #Beta".to_string()),
        )
        .expect("Create note failed");

        // Case-insensitive extraction creates only one Alpha + one Beta
        let tags = get_tags_core(&db).expect("get_tags failed");
        let alpha_matches: Vec<_> = tags.iter().filter(|t| t.name.eq_ignore_ascii_case("alpha")).collect();
        assert_eq!(alpha_matches.len(), 1);
        let alpha_id = alpha_matches[0].id.clone();

        // Rename Alpha -> Gamma; inline #Alpha/#alpha must rewrite so save_note does not resurrect Alpha
        update_tag_core(&db, alpha_id, Some("Gamma".to_string()), None).expect("update_tag failed");
        let disk_after_rename = fs::read_to_string(dir.path().join(&note.file_path)).unwrap();
        assert!(disk_after_rename.contains("#Gamma"));
        assert!(!disk_after_rename.to_lowercase().contains("#alpha"));

        save_note_core(&db, &keys, note.id.clone(), disk_after_rename, Some("Tag Test".to_string()))
            .expect("save_note after rename failed");
        let tags_after_save = get_tags_core(&db).expect("get_tags failed");
        assert!(!tags_after_save.iter().any(|t| t.name.eq_ignore_ascii_case("alpha")));
        assert!(tags_after_save.iter().any(|t| t.name == "Gamma"));

        // Delete Beta; inline #Beta must be stripped so save_note does not resurrect Beta
        let beta_id = tags_after_save.iter().find(|t| t.name == "Beta").unwrap().id.clone();
        delete_tag_core(&db, beta_id).expect("delete_tag failed");
        let disk_after_delete = fs::read_to_string(dir.path().join(&note.file_path)).unwrap();
        assert!(!disk_after_delete.contains("#Beta"));

        save_note_core(&db, &keys, note.id.clone(), disk_after_delete, Some("Tag Test".to_string()))
            .expect("save_note after delete failed");
        let tags_final = get_tags_core(&db).expect("get_tags failed");
        assert!(!tags_final.iter().any(|t| t.name.eq_ignore_ascii_case("beta")));
    }

    #[test]
    fn test_sync_checklist_flags_skips_locked_notes() {
        use notebox_lib::commands::notes::{create_note_core, lock_note_core};
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().expect("Failed to create tempdir");
        let db = Database::new(dir.path().to_path_buf()).expect("Failed to init database");
        let keys = Mutex::new(HashMap::new());

        let note = create_note_core(
            &db,
            None,
            Some("Locked Checklist".to_string()),
            Some("- [ ] Secret task".to_string()),
        )
        .expect("Create note failed");
        assert!(note.has_checklist);

        lock_note_core(&db, &keys, note.id.clone(), "secret123".to_string()).expect("Lock failed");
        db.sync_checklist_flags();

        let conn = db.lock();
        let has_check: bool = conn
            .query_row("SELECT has_checklist FROM notes WHERE id = ?1", [&note.id], |r| r.get(0))
            .unwrap();
        assert!(has_check, "sync_checklist_flags must not clear has_checklist on locked encrypted notes");
    }

    #[test]
    fn test_error_propagation_missing_file_move_and_html_escape() {
        use notebox_lib::commands::notes::{create_note_core, export_note_core, lock_note_core, move_note_core, read_note_core};
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init database");
        let keys = Mutex::new(HashMap::new());

        let xss_note = create_note_core(
            &db,
            None,
            Some("<script>alert(1)</script>".to_string()),
            Some("Body with <img onerror=alert(1)>".to_string()),
        )
        .expect("Create note failed");
        let exported_html = export_note_core(&db, &keys, xss_note.id.clone(), "html".to_string())
            .expect("Export HTML failed");
        assert!(exported_html.contains("<title>&lt;script&gt;alert(1)&lt;/script&gt;</title>"));
        assert!(!exported_html.contains("<script>alert(1)</script>"));
        assert!(exported_html.contains("&lt;img onerror=alert(1)&gt;"));

        // Removing .md on disk must make read_note, lock_note, and move_note fail without mutating DB
        fs::remove_file(vault.join(&xss_note.file_path)).unwrap();
        assert!(read_note_core(&db, &keys, xss_note.id.clone()).is_err());
        assert!(lock_note_core(&db, &keys, xss_note.id.clone(), "pass1234".to_string()).is_err());

        let folder_id: String = db.lock().query_row("SELECT id FROM folders LIMIT 1", [], |r| r.get(0)).unwrap();
        assert!(move_note_core(&db, xss_note.id.clone(), Some(folder_id)).is_err());
        let db_path_after: String = db.lock().query_row("SELECT file_path FROM notes WHERE id = ?1", [&xss_note.id], |r| r.get(0)).unwrap();
        assert_eq!(db_path_after, xss_note.file_path, "DB file_path must stay unchanged when move fails");
    }

    #[test]
    fn test_default_vault_path_honors_env_override() {
        use notebox_lib::db::resolve_vault_path_with_override;
        let resolved = resolve_vault_path_with_override(Some("C:\\temp\\isolated-notebox-vault"));
        assert_eq!(resolved, std::path::PathBuf::from("C:\\temp\\isolated-notebox-vault"));

        // Empty/whitespace override falls back to normal default resolution
        let fallback = resolve_vault_path_with_override(Some("   "));
        assert!(!fallback.as_os_str().is_empty());
    }

    #[test]
    fn test_close_lifecycle_state_transitions_and_timeout_safety() {
        use notebox_lib::{resolve_close_timeout_ms_from, CloseLifecycleState, CloseRequestAction};

        // 1. Normal Alt+F4 -> duplicate close ignored -> ack neutralizes watchdog -> confirm allows OS close
        let state = CloseLifecycleState::new();
        assert_eq!(state.on_close_requested(), CloseRequestAction::StartFlush { epoch: 1 });
        assert_eq!(state.on_close_requested(), CloseRequestAction::IgnoreDuplicate);
        assert!(state.ack_close_flush(Some(1)));
        assert!(!state.on_watchdog_timeout(1), "Acked close must not trigger unacked timeout");
        state.confirm_close();
        assert_eq!(state.on_close_requested(), CloseRequestAction::AllowImmediateClose);

        // 2. Unacked WebView watchdog timeout NEVER silently sets allow_close=true; second OS close exits non-zero
        let stalled = CloseLifecycleState::new();
        assert_eq!(stalled.on_close_requested(), CloseRequestAction::StartFlush { epoch: 1 });
        assert!(stalled.on_watchdog_timeout(1));
        assert!(!stalled.on_watchdog_timeout(1), "Watchdog fires at most once per epoch");
        assert_eq!(stalled.on_close_requested(), CloseRequestAction::ForceExitAfterTimeout);

        // 3. Failed save flush canceled ("Keep Open") resets state and bumps epoch so old watchdog is stale
        let retry = CloseLifecycleState::new();
        assert_eq!(retry.on_close_requested(), CloseRequestAction::StartFlush { epoch: 1 });
        assert!(retry.ack_close_flush(Some(1)));
        retry.cancel_close();
        assert!(!retry.on_watchdog_timeout(1), "Canceled epoch must not fire stale watchdog");
        assert_eq!(retry.on_close_requested(), CloseRequestAction::StartFlush { epoch: 3 });

        // 4. TitleBar-initiated ack (epoch=None) blocks concurrent native WM_CLOSE until confirmed
        let titlebar = CloseLifecycleState::new();
        assert!(titlebar.ack_close_flush(None));
        assert_eq!(titlebar.on_close_requested(), CloseRequestAction::IgnoreDuplicate);
        titlebar.confirm_close();
        assert_eq!(titlebar.on_close_requested(), CloseRequestAction::AllowImmediateClose);

        // 5. Timeout env helper clamps cleanly and defaults to 2000ms
        assert_eq!(resolve_close_timeout_ms_from(None), 2000);
        assert_eq!(resolve_close_timeout_ms_from(Some("10")), 100);
        assert_eq!(resolve_close_timeout_ms_from(Some("99999")), 30000);
        assert_eq!(resolve_close_timeout_ms_from(Some("350")), 350);
    }
}

