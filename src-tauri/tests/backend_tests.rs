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
            auto_follow_active_tab: true,
            font_size: 15,
            line_height: 1.3,
            paragraph_spacing: 0.0,
            startup_view: "all".to_string(),
            confirm_tag_delete: true,
            confirm_permanent_delete: true,
            density: "comfortable".to_string(),
            zoom_level: Some(100),
            sort_by: Some("updated".to_string()),
            custom_ui_colors: None,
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

    #[test]
    fn test_bootstrap_app_core_returns_complete_state_and_redacts_locked_notes() {
        use notebox_lib::commands::notes::{create_note_core, delete_note_core, lock_note_core};
        use notebox_lib::commands::session::{bootstrap_app_core, save_session_core};
        use notebox_lib::models::TabState;
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().expect("Failed to create tempdir");
        let db = Database::new(dir.path().to_path_buf()).expect("Failed to init db");
        let keys = Mutex::new(HashMap::new());

        let normal = create_note_core(
            &db,
            None,
            Some("Work Plan".to_string()),
            Some("1. Step one\n2. Step two #work".to_string()),
        )
        .expect("create normal note");
        let secret = create_note_core(
            &db,
            None,
            Some("Top Secret".to_string()),
            Some("Classified secret payload".to_string()),
        )
        .expect("create secret note");
        lock_note_core(&db, &keys, secret.id.clone(), "VaultPass123!".to_string())
            .expect("lock note");
        let trashed = create_note_core(
            &db,
            None,
            Some("Old Note".to_string()),
            Some("Trashed content".to_string()),
        )
        .expect("create trash note");
        delete_note_core(&db, &keys, trashed.id.clone(), false).expect("soft delete");

        // Case 1: Brand-new session (no session.json) -> initial_note preloads first unlocked note
        let first_boot = bootstrap_app_core(&db, &keys).expect("bootstrap without session");
        assert!(first_boot.session.is_none());
        assert!(first_boot.session_error.is_none());
        assert!(first_boot.folders.len() >= 3);
        assert_eq!(first_boot.trash_notes.len(), 1);
        assert!(first_boot.all_notes.iter().any(|n| n.id == normal.id && n.tags.iter().any(|t| t == "work")));
        let locked_summary = first_boot.all_notes.iter().find(|n| n.id == secret.id).expect("secret in list");
        assert!(locked_summary.locked);
        assert_eq!(locked_summary.preview, "");
        let initial = first_boot.initial_note.expect("initial_note should preload unlocked note");
        assert!(!initial.locked);

        // Case 2: Saved session containing a locked tab + unlocked tab -> locked tab redacted, no extra initial_note
        let session = SessionState {
            tabs: vec![
                TabState {
                    id: "t-secret".to_string(),
                    note_id: Some(secret.id.clone()),
                    title: "Top Secret".to_string(),
                    content: "MUST BE SCRUBBED".to_string(),
                    is_dirty: true,
                    cursor_line: 1,
                    cursor_ch: 1,
                    scroll_top: 0.0,
                },
                TabState {
                    id: "t-normal".to_string(),
                    note_id: Some(normal.id.clone()),
                    title: "Work Plan".to_string(),
                    content: "1. Step one\n2. Step two #work".to_string(),
                    is_dirty: false,
                    cursor_line: 1,
                    cursor_ch: 1,
                    scroll_top: 0.0,
                },
            ],
            active_tab_id: Some("t-normal".to_string()),
            sidebar_width: 240,
            note_list_width: 300,
            sidebar_collapsed: false,
            note_list_collapsed: false,
            selected_folder_id: None,
            selected_tag: None,
            selected_smart_folder: Some("all".to_string()),
            theme: "forest".to_string(),
            view_mode: "list".to_string(),
            word_wrap: true,
            auto_follow_active_tab: true,
            font_size: 15,
            line_height: 1.3,
            paragraph_spacing: 0.0,
            startup_view: "all".to_string(),
            confirm_tag_delete: true,
            confirm_permanent_delete: true,
            density: "comfortable".to_string(),
            zoom_level: Some(100),
            sort_by: Some("updated".to_string()),
            custom_ui_colors: None,
        };
        save_session_core(&db, session).expect("save session");

        let restored_boot = bootstrap_app_core(&db, &keys).expect("bootstrap with session");
        assert!(restored_boot.initial_note.is_none());
        let restored_session = restored_boot.session.expect("session present");
        let secret_tab = restored_session.tabs.iter().find(|t| t.id == "t-secret").unwrap();
        assert_eq!(secret_tab.content, "");
        assert!(!secret_tab.is_dirty);
    }

    #[test]
    fn test_batched_tag_loading_and_grouped_counts_on_many_notes() {
        use notebox_lib::commands::folders::get_folders_core;
        use notebox_lib::commands::notes::{create_note_core, get_notes_core};
        use notebox_lib::commands::tags::get_tags_core;

        let dir = tempdir().expect("Failed to create tempdir");
        let db = Database::new(dir.path().to_path_buf()).expect("Failed to init db");
        let folders = get_folders_core(&db).expect("folders");
        let work_folder = folders.iter().find(|f| f.name == "Work").unwrap().id.clone();

        for i in 0..40 {
            let folder = if i % 2 == 0 { Some(work_folder.clone()) } else { None };
            let tag_str = if i % 3 == 0 { "#alpha #beta" } else { "#alpha" };
            create_note_core(
                &db,
                folder,
                Some(format!("Batch Note {}", i)),
                Some(format!("Body {} {}", i, tag_str)),
            )
            .expect("create note");
        }

        let notes = get_notes_core(&db, None, None, Some("all".to_string()), None).expect("get_notes");
        assert_eq!(notes.len(), 41); // 40 + Welcome note
        let alpha_notes = notes.iter().filter(|n| n.tags.iter().any(|t| t == "alpha")).count();
        let beta_notes = notes.iter().filter(|n| n.tags.iter().any(|t| t == "beta")).count();
        assert_eq!(alpha_notes, 40);
        assert_eq!(beta_notes, 14); // 0, 3, 6, ..., 39

        let updated_folders = get_folders_core(&db).expect("updated folders");
        let work_count = updated_folders.iter().find(|f| f.id == work_folder).unwrap().note_count;
        assert_eq!(work_count, 20);

        let updated_tags = get_tags_core(&db).expect("updated tags");
        let alpha_tag_count = updated_tags.iter().find(|t| t.name == "alpha").unwrap().note_count;
        let beta_tag_count = updated_tags.iter().find(|t| t.name == "beta").unwrap().note_count;
        assert_eq!(alpha_tag_count, 40);
        assert_eq!(beta_tag_count, 14);
    }

    #[test]
    fn test_deferred_checklist_sync_marker_runs_once() {
        let dir = tempdir().expect("Failed to create tempdir");
        let vault = dir.path().to_path_buf();
        let db = Database::new(vault.clone()).expect("Failed to init db");

        // Freshly seeded vault writes marker so startup never re-scans
        assert!(db.checklist_sync_marker_path().exists());
        assert!(!db.sync_checklist_flags_if_needed());

        // Simulate legacy vault without marker and an un-backfilled checklist note
        fs::remove_file(db.checklist_sync_marker_path()).unwrap();
        fs::write(vault.join("legacy.md"), "# Legacy\n- [ ] Unsynced task").unwrap();
        {
            let conn = db.lock();
            conn.execute(
                "INSERT INTO notes (id, title, file_path, has_checklist, is_trash) VALUES ('legacy-1', 'Legacy', 'legacy.md', 0, 0)",
                [],
            )
            .unwrap();
        }

        // Re-opening Database::new must NOT blockingly scan disk synchronously
        drop(db);
        let db2 = Database::new(vault.clone()).expect("Reopen db");
        let before_flag: i64 = db2
            .lock()
            .query_row("SELECT has_checklist FROM notes WHERE id = 'legacy-1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before_flag, 0, "Database::new must not synchronously scan .md files pre-window");

        // Deferred one-time sync runs once, updates DB, and creates marker
        assert!(db2.sync_checklist_flags_if_needed());
        let after_flag: i64 = db2
            .lock()
            .query_row("SELECT has_checklist FROM notes WHERE id = 'legacy-1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(after_flag, 1);
        assert!(db2.checklist_sync_marker_path().exists());
        assert!(!db2.sync_checklist_flags_if_needed(), "Second call must short-circuit via marker");
    }

    #[test]
    fn test_theme_bg_color_resolution_and_startup_window_state() {
        use notebox_lib::{read_saved_theme_bg_color, resolve_theme_bg_color, StartupWindowState};
        use tauri::window::Color;

        assert_eq!(resolve_theme_bg_color(Some("warm-paper")), Color(0xed, 0xe5, 0xd8, 0xff));
        assert_eq!(resolve_theme_bg_color(Some("midnight")), Color(0x0d, 0x12, 0x18, 0xff));
        assert_eq!(resolve_theme_bg_color(Some("forest")), Color(0x0b, 0x15, 0x10, 0xff));
        assert_eq!(resolve_theme_bg_color(Some("ocean")), Color(0xdc, 0xe7, 0xf2, 0xff));
        assert_eq!(resolve_theme_bg_color(Some("lavender")), Color(0xfa, 0xf5, 0xfb, 0xff));
        assert_eq!(resolve_theme_bg_color(Some("sunset")), Color(0x1a, 0x12, 0x15, 0xff));
        assert_eq!(resolve_theme_bg_color(None), Color(0xfa, 0xf5, 0xfb, 0xff));

        let dir = tempdir().unwrap();
        // Missing session.json -> default lavender
        assert_eq!(read_saved_theme_bg_color(dir.path()), Color(0xfa, 0xf5, 0xfb, 0xff));

        // Valid session.json -> exact saved theme
        let nb_dir = dir.path().join(".notebox");
        fs::create_dir_all(&nb_dir).unwrap();
        fs::write(nb_dir.join("session.json"), r#"{"theme":"forest","tabs":[]}"#).unwrap();
        assert_eq!(read_saved_theme_bg_color(dir.path()), Color(0x0b, 0x15, 0x10, 0xff));

        // Corrupt session.json -> safe fallback
        fs::write(nb_dir.join("session.json"), "{broken json").unwrap();
        assert_eq!(read_saved_theme_bg_color(dir.path()), Color(0xfa, 0xf5, 0xfb, 0xff));

        // StartupWindowState is strictly idempotent
        let win_state = StartupWindowState::new();
        assert!(!win_state.is_shown());
        assert!(win_state.mark_shown());
        assert!(win_state.is_shown());
        assert!(!win_state.mark_shown());
    }

    #[test]
    fn test_session_typography_defaults_and_roundtrip() {
        // Legacy session JSON lacking line_height / paragraph_spacing hydrates to calibrated Notepad defaults
        let legacy_json = r#"{
            "tabs": [],
            "active_tab_id": null,
            "selected_folder_id": null,
            "selected_tag": null,
            "selected_smart_folder": "all"
        }"#;
        let parsed: SessionState = serde_json::from_str(legacy_json).expect("legacy session parse");
        assert!((parsed.line_height - 1.3).abs() < 1e-6);
        assert!((parsed.paragraph_spacing - 0.0).abs() < 1e-6);

        // Custom spacing round-trips cleanly
        let custom_json = r#"{
            "tabs": [],
            "active_tab_id": null,
            "selected_folder_id": null,
            "selected_tag": null,
            "selected_smart_folder": "all",
            "line_height": 1.45,
            "paragraph_spacing": 0.35
        }"#;
        let custom: SessionState = serde_json::from_str(custom_json).expect("custom session parse");
        assert!((custom.line_height - 1.45).abs() < 1e-6);
        assert!((custom.paragraph_spacing - 0.35).abs() < 1e-6);
    }

    #[test]
    fn test_lists_save_and_reopen_integrity_in_vault() {
        use notebox_lib::commands::notes::{create_note_core, read_note_core, save_note_core};
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().unwrap();
        let db = Database::new(dir.path().to_path_buf()).unwrap();
        let keys = Mutex::new(HashMap::new());

        let initial_md = "1. First\n2. Second\n   - Nested A\n   - Nested B\n\n- Bullet 1\n- Bullet 2\n\n- [ ] Check 1\n- [x] Check 2";
        let created = create_note_core(&db, None, Some("Lists Integrity".to_string()), Some(initial_md.to_string())).unwrap();
        let read1 = read_note_core(&db, &keys, created.id.clone()).unwrap();
        assert_eq!(read1.content, initial_md);

        let updated_md = format!("{}\n3. Third", initial_md);
        save_note_core(&db, &keys, created.id.clone(), updated_md.clone(), Some("Lists Integrity".to_string())).unwrap();
        let read2 = read_note_core(&db, &keys, created.id).unwrap();
        assert_eq!(read2.content, updated_md);
        assert!(read2.has_checklist);
    }

    #[test]
    fn test_relock_note_revokes_key_and_blocks_read_save_export_and_soft_delete() {
        use notebox_lib::commands::notes::{
            create_note_core, delete_note_core, export_note_core, lock_note_core, read_note_core,
            relock_note_core, save_note_core, unlock_note_core,
        };
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().unwrap();
        let db = Database::new(dir.path().to_path_buf()).unwrap();
        let keys = Mutex::new(HashMap::new());

        let created = create_note_core(
            &db,
            None,
            Some("Vault Secret".to_string()),
            Some("Initial secret payload".to_string()),
        )
        .unwrap();

        lock_note_core(&db, &keys, created.id.clone(), "AlphaPass123!".to_string()).unwrap();

        // While locked (unauthenticated): read returns placeholder, save & export fail
        let locked_read = read_note_core(&db, &keys, created.id.clone()).unwrap();
        assert!(locked_read.content.starts_with("[LOCKED NOTE]"));
        assert!(save_note_core(&db, &keys, created.id.clone(), "Overwrite".to_string(), None).is_err());
        assert!(export_note_core(&db, &keys, created.id.clone(), "md".to_string()).is_err());

        // Unlock -> read, save, and export succeed
        let unlocked = unlock_note_core(&db, &keys, created.id.clone(), "AlphaPass123!".to_string()).unwrap();
        assert_eq!(unlocked.content, "Initial secret payload");
        save_note_core(
            &db,
            &keys,
            created.id.clone(),
            "Updated secret payload".to_string(),
            Some("Vault Secret".to_string()),
        )
        .unwrap();
        let exported = export_note_core(&db, &keys, created.id.clone(), "md".to_string()).unwrap();
        assert_eq!(exported, "Updated secret payload");

        // Relock -> revokes key immediately; read returns placeholder, save & export fail
        relock_note_core(&keys, created.id.clone()).unwrap();
        assert!(!keys.lock().unwrap().contains_key(&created.id));
        let relocked_read = read_note_core(&db, &keys, created.id.clone()).unwrap();
        assert!(relocked_read.content.starts_with("[LOCKED NOTE]"));
        assert!(save_note_core(&db, &keys, created.id.clone(), "Tamper".to_string(), None).is_err());
        assert!(export_note_core(&db, &keys, created.id.clone(), "md".to_string()).is_err());

        // On disk the file stays encrypted (no plaintext leak)
        let on_disk = fs::read_to_string(dir.path().join(&created.file_path)).unwrap();
        assert!(!on_disk.contains("Updated secret payload"));

        // Unlock again, then soft-delete -> must revoke unlocked key immediately
        let reunlocked = unlock_note_core(&db, &keys, created.id.clone(), "AlphaPass123!".to_string()).unwrap();
        assert_eq!(reunlocked.content, "Updated secret payload");
        assert!(keys.lock().unwrap().contains_key(&created.id));

        delete_note_core(&db, &keys, created.id.clone(), false).unwrap();
        assert!(
            !keys.lock().unwrap().contains_key(&created.id),
            "Soft-deleting a locked note must revoke its unlocked session key"
        );
        let trashed_read = read_note_core(&db, &keys, created.id.clone()).unwrap();
        assert!(trashed_read.content.starts_with("[LOCKED NOTE]"));
    }

    #[test]
    fn test_multiple_locked_notes_authenticate_independently_in_backend() {
        use notebox_lib::commands::notes::{
            create_note_core, lock_note_core, read_note_core, relock_note_core, unlock_note_core,
        };
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().unwrap();
        let db = Database::new(dir.path().to_path_buf()).unwrap();
        let keys = Mutex::new(HashMap::new());

        let note_a = create_note_core(&db, None, Some("Secret A".to_string()), Some("Payload A".to_string())).unwrap();
        let note_b = create_note_core(&db, None, Some("Secret B".to_string()), Some("Payload B".to_string())).unwrap();

        lock_note_core(&db, &keys, note_a.id.clone(), "Pass-A-111".to_string()).unwrap();
        lock_note_core(&db, &keys, note_b.id.clone(), "Pass-B-222".to_string()).unwrap();

        // Wrong password must fail and never insert key
        assert!(unlock_note_core(&db, &keys, note_a.id.clone(), "Pass-B-222".to_string()).is_err());
        assert!(!keys.lock().unwrap().contains_key(&note_a.id));

        // Unlock A -> A readable, B remains locked
        let detail_a = unlock_note_core(&db, &keys, note_a.id.clone(), "Pass-A-111".to_string()).unwrap();
        assert_eq!(detail_a.content, "Payload A");
        let read_b = read_note_core(&db, &keys, note_b.id.clone()).unwrap();
        assert!(read_b.content.starts_with("[LOCKED NOTE]"));

        // Unlock B with its own password -> B readable; relocking A locks only A
        let detail_b = unlock_note_core(&db, &keys, note_b.id.clone(), "Pass-B-222".to_string()).unwrap();
        assert_eq!(detail_b.content, "Payload B");
        relock_note_core(&keys, note_a.id.clone()).unwrap();

        assert!(read_note_core(&db, &keys, note_a.id.clone()).unwrap().content.starts_with("[LOCKED NOTE]"));
        assert_eq!(read_note_core(&db, &keys, note_b.id.clone()).unwrap().content, "Payload B");
    }

    #[test]
    fn test_export_and_duplicate_enforce_unlocked_keys_not_magic_prefix() {
        use notebox_lib::commands::notes::{
            create_note_core, duplicate_note_core, export_note_core, lock_note_core,
            relock_note_core, unlock_note_core,
        };
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().unwrap();
        let db = Database::new(dir.path().to_path_buf()).unwrap();
        let keys = Mutex::new(HashMap::new());

        let literal_prefix_body = "[LOCKED NOTE] literal user documentation text";
        let note = create_note_core(
            &db,
            None,
            Some("Lock Docs".to_string()),
            Some(literal_prefix_body.to_string()),
        )
        .unwrap();

        lock_note_core(&db, &keys, note.id.clone(), "DocPass123!".to_string()).unwrap();

        // Locked & unauthenticated -> both export and duplicate must fail
        assert!(export_note_core(&db, &keys, note.id.clone(), "md".to_string()).is_err());
        assert!(duplicate_note_core(&db, &keys, note.id.clone()).is_err());

        // Unlocked -> export and duplicate succeed even when real content starts with "[LOCKED NOTE]"
        let unlocked = unlock_note_core(&db, &keys, note.id.clone(), "DocPass123!".to_string()).unwrap();
        assert_eq!(unlocked.content, literal_prefix_body);
        let exported = export_note_core(&db, &keys, note.id.clone(), "md".to_string()).unwrap();
        assert_eq!(exported, literal_prefix_body);
        let copy = duplicate_note_core(&db, &keys, note.id.clone()).unwrap();
        assert_eq!(copy.title, "Lock Docs (Copy)");

        // Relocked -> blocked again
        relock_note_core(&keys, note.id.clone()).unwrap();
        assert!(export_note_core(&db, &keys, note.id.clone(), "md".to_string()).is_err());
        assert!(duplicate_note_core(&db, &keys, note.id).is_err());
    }

    #[test]
    fn test_locked_note_tags_isolated_while_locked_and_restored_after_unlock() {
        use notebox_lib::commands::notes::{
            create_note_core, get_notes_core_with_keys, lock_note_core, read_note_core,
            relock_note_core, remove_note_lock_core, unlock_note_core,
        };
        use notebox_lib::commands::session::bootstrap_app_core;
        use notebox_lib::commands::tags::{create_tag_core, get_tags_core_with_keys, update_tag_core_with_keys};
        use std::collections::HashMap;
        use std::sync::Mutex;

        let dir = tempdir().unwrap();
        let db = Database::new(dir.path().to_path_buf()).unwrap();
        let keys = Mutex::new(HashMap::new());

        let manual = create_tag_core(&db, "manualempty".to_string(), Some("#0284c7".to_string())).unwrap();
        let secret = create_note_core(
            &db,
            None,
            Some("Vault Secret".to_string()),
            Some("Classified body #secretalpha #shared".to_string()),
        )
        .unwrap();
        let _public = create_note_core(
            &db,
            None,
            Some("Public Note".to_string()),
            Some("Open note #shared".to_string()),
        )
        .unwrap();

        let tags_before = get_tags_core_with_keys(&db, Some(&keys)).unwrap();
        let secret_tag_id = tags_before
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case("secretalpha"))
            .expect("secretalpha tag should exist before locking")
            .id
            .clone();
        // Give secretalpha a distinct custom color to verify metadata preservation
        update_tag_core_with_keys(
            &db,
            Some(&keys),
            secret_tag_id.clone(),
            None,
            Some("#ec4899".to_string()),
        )
        .unwrap();

        // Lock secret note -> unauthenticated queries must hide #secretalpha everywhere
        lock_note_core(&db, &keys, secret.id.clone(), "LockSecret123!".to_string()).unwrap();

        let tags_while_locked = get_tags_core_with_keys(&db, Some(&keys)).unwrap();
        assert!(
            !tags_while_locked.iter().any(|t| t.name.eq_ignore_ascii_case("secretalpha")),
            "Locked-only tag #secretalpha must not appear while locked"
        );
        let shared_while_locked = tags_while_locked
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case("shared"))
            .expect("shared tag must stay visible for public note");
        assert_eq!(shared_while_locked.note_count, 1);
        assert!(tags_while_locked.iter().any(|t| t.id == manual.id && t.note_count == 0));

        let notes_while_locked = get_notes_core_with_keys(&db, Some(&keys), None, None, Some("all".to_string()), None).unwrap();
        let locked_card = notes_while_locked.iter().find(|n| n.id == secret.id).unwrap();
        assert!(locked_card.tags.is_empty(), "Locked note card summary must expose no tags");

        let tag_filtered = get_notes_core_with_keys(&db, Some(&keys), None, Some("secretalpha".to_string()), None, None).unwrap();
        assert!(tag_filtered.is_empty(), "Filtering by #secretalpha while locked must return no locked notes");

        let shared_filtered = get_notes_core_with_keys(&db, Some(&keys), None, Some("shared".to_string()), None, None).unwrap();
        assert_eq!(shared_filtered.len(), 1);
        assert_ne!(shared_filtered[0].id, secret.id);

        let unauth_read = read_note_core(&db, &keys, secret.id.clone()).unwrap();
        assert!(unauth_read.tags.is_empty());

        let boot = bootstrap_app_core(&db, &keys).unwrap();
        assert!(!boot.tags.iter().any(|t| t.name.eq_ignore_ascii_case("secretalpha")));
        assert!(boot.all_notes.iter().find(|n| n.id == secret.id).unwrap().tags.is_empty());

        // Unlock -> restores tag associations, IDs, custom color, and Sidebar count
        let unlocked = unlock_note_core(&db, &keys, secret.id.clone(), "LockSecret123!".to_string()).unwrap();
        assert!(unlocked.tags.iter().any(|t| t.eq_ignore_ascii_case("secretalpha")));
        assert!(unlocked.tags.iter().any(|t| t.eq_ignore_ascii_case("shared")));

        let tags_after_unlock = get_tags_core_with_keys(&db, Some(&keys)).unwrap();
        let restored_tag = tags_after_unlock
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case("secretalpha"))
            .expect("secretalpha must be restored after unlock");
        assert_eq!(restored_tag.id, secret_tag_id);
        assert_eq!(restored_tag.color, "#ec4899");
        assert_eq!(restored_tag.note_count, 1);
        assert_eq!(
            tags_after_unlock.iter().find(|t| t.name.eq_ignore_ascii_case("shared")).unwrap().note_count,
            2
        );

        let notes_after_unlock = get_notes_core_with_keys(&db, Some(&keys), None, None, Some("all".to_string()), None).unwrap();
        let unlocked_card = notes_after_unlock.iter().find(|n| n.id == secret.id).unwrap();
        assert!(unlocked_card.tags.iter().any(|t| t.eq_ignore_ascii_case("secretalpha")));

        // Relock -> hides again immediately
        relock_note_core(&keys, secret.id.clone()).unwrap();
        let tags_after_relock = get_tags_core_with_keys(&db, Some(&keys)).unwrap();
        assert!(!tags_after_relock.iter().any(|t| t.name.eq_ignore_ascii_case("secretalpha")));
        assert!(read_note_core(&db, &keys, secret.id.clone()).unwrap().tags.is_empty());

        // Permanent lock removal -> restores tags cleanly
        remove_note_lock_core(&db, &keys, secret.id.clone(), "LockSecret123!".to_string()).unwrap();
        let tags_permanent = get_tags_core_with_keys(&db, Some(&keys)).unwrap();
        assert_eq!(
            tags_permanent.iter().find(|t| t.name.eq_ignore_ascii_case("secretalpha")).unwrap().note_count,
            1
        );
        assert_eq!(
            tags_permanent.iter().find(|t| t.name.eq_ignore_ascii_case("shared")).unwrap().note_count,
            2
        );
    }

    #[test]
    fn test_session_auto_follow_active_tab_serde_default_and_roundtrip() {
        use notebox_lib::commands::session::{get_session_core, save_session_core};

        let dir = tempdir().unwrap();
        let vault_path = dir.path().to_path_buf();
        let db = Database::new(vault_path.clone()).unwrap();

        // Legacy session JSON without auto_follow_active_tab defaults to true
        let notebox_dir = vault_path.join(".notebox");
        std::fs::create_dir_all(&notebox_dir).unwrap();
        let legacy_json = r#"{
          "tabs": [],
          "active_tab_id": null,
          "selected_folder_id": null,
          "selected_tag": null,
          "selected_smart_folder": "all"
        }"#;
        std::fs::write(notebox_dir.join("session.json"), legacy_json).unwrap();

        let loaded_legacy = get_session_core(&db).unwrap().expect("session should load");
        assert!(loaded_legacy.auto_follow_active_tab, "auto_follow_active_tab must default to true");

        // Saving false persists and round-trips cleanly
        let mut updated = loaded_legacy.clone();
        updated.auto_follow_active_tab = false;
        save_session_core(&db, updated).unwrap();

        let reloaded = get_session_core(&db).unwrap().expect("updated session should load");
        assert!(!reloaded.auto_follow_active_tab);
    }

    #[test]
    fn test_session_custom_ui_colors_backward_compat_roundtrip_and_startup_bg() {
        use notebox_lib::commands::session::{get_session_core, save_session_core};
        use notebox_lib::read_saved_theme_bg_color;
        use serde_json::json;
        use tauri::window::Color;

        let dir = tempdir().unwrap();
        let vault_path = dir.path().to_path_buf();
        let db = Database::new(vault_path.clone()).unwrap();

        // 1. Existing session JSON without custom_ui_colors loads cleanly as None
        let notebox_dir = vault_path.join(".notebox");
        std::fs::create_dir_all(&notebox_dir).unwrap();
        let legacy_json = r#"{
          "tabs": [],
          "active_tab_id": null,
          "selected_folder_id": null,
          "selected_tag": null,
          "selected_smart_folder": "all",
          "theme": "midnight"
        }"#;
        std::fs::write(notebox_dir.join("session.json"), legacy_json).unwrap();
        let loaded = get_session_core(&db).unwrap().unwrap();
        assert!(loaded.custom_ui_colors.is_none());
        assert_eq!(read_saved_theme_bg_color(&vault_path), Color(0x0d, 0x12, 0x18, 0xff));

        // 2. Saving custom_ui_colors persists and overrides startup bg when activeOverrideTheme matches
        let mut with_custom = loaded;
        with_custom.custom_ui_colors = Some(json!({
            "activeOverrideTheme": "midnight",
            "perTheme": {
                "midnight": {
                    "enabled": true,
                    "mode": "advanced",
                    "tokens": {
                        "bgPrimary": "#1A2B3C",
                        "accent": "#8B5CF6"
                    }
                }
            }
        }));
        save_session_core(&db, with_custom).unwrap();
        let reloaded = get_session_core(&db).unwrap().unwrap();
        assert!(reloaded.custom_ui_colors.is_some());
        assert_eq!(read_saved_theme_bg_color(&vault_path), Color(0x1a, 0x2b, 0x3c, 0xff));

        // 3. Invalid hex falls back safely to predefined base theme bg
        let mut bad_hex = reloaded;
        bad_hex.custom_ui_colors = Some(json!({
            "activeOverrideTheme": "midnight",
            "perTheme": {
                "midnight": {
                    "enabled": true,
                    "mode": "advanced",
                    "tokens": { "bgPrimary": "NOT_HEX" }
                }
            }
        }));
        save_session_core(&db, bad_hex).unwrap();
        assert_eq!(read_saved_theme_bg_color(&vault_path), Color(0x0d, 0x12, 0x18, 0xff));
    }
}

