use crate::models::SessionState;
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDigest {
    pub size: u64,
    pub sha256: [u8; 32],
}

impl FileDigest {
    pub fn hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in &self.sha256 {
            use std::fmt::Write as _;
            let _ = write!(&mut s, "{:02x}", b);
        }
        s
    }
}

#[derive(Debug, Clone, Default)]
pub struct MigrationManifest {
    pub files: BTreeMap<String, FileDigest>,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRowCounts {
    pub folders: i64,
    pub notes: i64,
    pub tags: i64,
    pub note_tags: i64,
    pub smart_folders: i64,
    pub notes_fts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationSummary {
    pub verified_files: usize,
    pub verified_bytes: u64,
    pub locked_notes_verified: usize,
    pub row_counts: TableRowCounts,
}

pub fn normalize_rel_path(root: &Path, full_path: &Path) -> Result<String, String> {
    let rel = full_path
        .strip_prefix(root)
        .map_err(|e| format!("Failed to strip prefix {} from {}: {}", root.display(), full_path.display(), e))?;
    Ok(rel.to_string_lossy().replace('\\', "/"))
}

pub fn hash_file_streaming(path: &Path) -> io::Result<FileDigest> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut size: u64 = 0;

    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += n as u64;
    }

    let digest: [u8; 32] = hasher.finalize().into();
    Ok(FileDigest { size, sha256: digest })
}

pub fn collect_table_row_counts(conn: &Connection) -> Result<TableRowCounts, String> {
    let count = |table: &str| -> Result<i64, String> {
        let sql = format!("SELECT COUNT(*) FROM {}", table);
        conn.query_row(&sql, [], |r| r.get(0))
            .map_err(|e| format!("Failed to count rows in {}: {}", table, e))
    };

    Ok(TableRowCounts {
        folders: count("folders")?,
        notes: count("notes")?,
        tags: count("tags")?,
        note_tags: count("note_tags")?,
        smart_folders: count("smart_folders")?,
        notes_fts: count("notes_fts")?,
    })
}

pub fn verify_sqlite_database(
    db_path: &Path,
    expected_counts: Option<&TableRowCounts>,
) -> Result<TableRowCounts, String> {
    if !db_path.exists() {
        return Err(format!("Database file missing: {}", db_path.display()));
    }

    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Failed to open staged SQLite DB {}: {}", db_path.display(), e))?;

    let mut integrity_stmt = conn
        .prepare("PRAGMA integrity_check")
        .map_err(|e| format!("Failed to prepare integrity_check: {}", e))?;
    let integrity_rows: Vec<String> = integrity_stmt
        .query_map([], |r| r.get(0))
        .map_err(|e| format!("Failed to execute integrity_check: {}", e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Failed to read integrity_check result: {}", e))?;
    if integrity_rows.len() != 1 || !integrity_rows[0].eq_ignore_ascii_case("ok") {
        return Err(format!("SQLite integrity_check failed: {:?}", integrity_rows));
    }

    let mut fk_stmt = conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(|e| format!("Failed to prepare foreign_key_check: {}", e))?;
    let fk_violations = fk_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("Failed to run foreign_key_check: {}", e))?
        .count();
    if fk_violations > 0 {
        return Err(format!("SQLite foreign_key_check found {} violation(s)", fk_violations));
    }

    for required in ["folders", "notes", "tags", "note_tags", "smart_folders", "notes_fts"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1 AND type = 'table'",
                [required],
                |r| r.get(0),
            )
            .map_err(|e| format!("Failed checking table {}: {}", required, e))?;
        if exists == 0 {
            return Err(format!("Required SQLite table '{}' is missing", required));
        }
    }

    conn.execute("INSERT INTO notes_fts(notes_fts) VALUES('integrity-check')", [])
        .map_err(|e| format!("FTS5 integrity-check failed: {}", e))?;

    let locked_in_fts: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM notes_fts f JOIN notes n ON f.note_id = n.id WHERE n.locked = 1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Failed to check locked note FTS isolation: {}", e))?;
    if locked_in_fts > 0 {
        return Err(format!(
            "Security invariant violated: {} locked note(s) present in notes_fts index",
            locked_in_fts
        ));
    }

    let counts = collect_table_row_counts(&conn)?;
    if let Some(expected) = expected_counts {
        if &counts != expected {
            return Err(format!(
                "Table row count mismatch: expected {:?}, got {:?}",
                expected, counts
            ));
        }
    }

    Ok(counts)
}

/// Verifies byte-for-byte SHA-256 parity of all locked note `.md` files without decrypting them.
pub fn verify_locked_notes_parity(
    source_root: &Path,
    dest_or_staged_root: &Path,
    db_path: &Path,
) -> Result<usize, String> {
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Failed to open DB for locked-note check: {}", e))?;

    let mut stmt = conn
        .prepare("SELECT id, file_path FROM notes WHERE locked = 1 ORDER BY id")
        .map_err(|e| format!("Failed to query locked notes: {}", e))?;
    let rows: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| format!("Failed to map locked notes: {}", e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Failed reading locked note rows: {}", e))?;

    for (note_id, rel_file_path) in &rows {
        let rel = rel_file_path.replace('\\', "/");
        let src_file = source_root.join(&rel);
        let dst_file = dest_or_staged_root.join(&rel);
        if !src_file.exists() {
            return Err(format!(
                "Source locked note missing: id={} path={}",
                note_id,
                src_file.display()
            ));
        }
        if !dst_file.exists() {
            return Err(format!(
                "Migrated locked note missing: id={} path={}",
                note_id,
                dst_file.display()
            ));
        }
        let src_digest = hash_file_streaming(&src_file)
            .map_err(|e| format!("Failed hashing source locked note {}: {}", src_file.display(), e))?;
        let dst_digest = hash_file_streaming(&dst_file)
            .map_err(|e| format!("Failed hashing migrated locked note {}: {}", dst_file.display(), e))?;
        if src_digest != dst_digest {
            return Err(format!(
                "Locked note byte/SHA-256 mismatch for id={} path={}",
                note_id, rel
            ));
        }
    }

    Ok(rows.len())
}

pub fn verify_staged_vault(
    source_root: &Path,
    staged_root: &Path,
    expected_manifest: &MigrationManifest,
    expected_counts: &TableRowCounts,
) -> Result<VerificationSummary, String> {
    let mut seen_keys: BTreeSet<String> = BTreeSet::new();
    let mut verified_bytes: u64 = 0;

    for entry in WalkDir::new(staged_root).follow_links(false) {
        let entry = entry.map_err(|e| format!("Failed walking staged directory: {}", e))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = normalize_rel_path(staged_root, entry.path())?;
        if rel == ".vault.lock"
            || rel == ".notebox/notebox.db"
            || rel == ".notebox/notebox.db-wal"
            || rel == ".notebox/notebox.db-shm"
        {
            continue;
        }

        let expected = expected_manifest.files.get(&rel).ok_or_else(|| {
            format!("Unexpected extra file in staged vault: {}", rel)
        })?;
        let actual = hash_file_streaming(entry.path())
            .map_err(|e| format!("Failed re-hashing staged file {}: {}", rel, e))?;
        if &actual != expected {
            return Err(format!(
                "SHA-256/size mismatch on staged file '{}': expected size={} sha256={}, got size={} sha256={}",
                rel,
                expected.size,
                expected.hex(),
                actual.size,
                actual.hex()
            ));
        }
        verified_bytes += actual.size;
        seen_keys.insert(rel);
    }

    if seen_keys.len() != expected_manifest.files.len() {
        let missing: Vec<&String> = expected_manifest
            .files
            .keys()
            .filter(|k| !seen_keys.contains(*k))
            .take(5)
            .collect();
        return Err(format!(
            "Staged file count mismatch: expected {}, got {} (sample missing: {:?})",
            expected_manifest.files.len(),
            seen_keys.len(),
            missing
        ));
    }

    let staged_db = staged_root.join(".notebox").join("notebox.db");
    let row_counts = verify_sqlite_database(&staged_db, Some(expected_counts))?;
    let locked_notes_verified = verify_locked_notes_parity(source_root, staged_root, &staged_db)?;

    let staged_session = staged_root.join(".notebox").join("session.json");
    if staged_session.exists() {
        let raw_sess = std::fs::read_to_string(&staged_session)
            .map_err(|e| format!("Failed reading staged session.json: {}", e))?;
        serde_json::from_str::<SessionState>(&raw_sess)
            .map_err(|e| format!("Staged session.json failed schema validation: {}", e))?;
    }

    Ok(VerificationSummary {
        verified_files: seen_keys.len(),
        verified_bytes,
        locked_notes_verified,
        row_counts,
    })
}
