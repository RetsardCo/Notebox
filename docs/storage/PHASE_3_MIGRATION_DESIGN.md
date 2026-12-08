# Notebox Phase 3 — Safe Transactional Vault Migration Design (Stage 0)

**Baseline Commit:** `35f6aed11f8cb698618b3898c14102931cd63745` (`feature/ui-refined-package`)
**Source (Default Trigger):** `%USERPROFILE%\Documents\Notebox` *(or user-picked custom move source in future Settings UI)*
**Destination (Default Target):** `%LOCALAPPDATA%\NoteboxData\vault\` *(configured atomically via `%LOCALAPPDATA%\NoteboxData\config.json`)*

---

## 1. Mandatory Migration Invariants

1. **Zero Source Mutation & Zero Source Deletion:** Migration NEVER edits, checkpoints-in-place, moves, renames, or deletes `%USERPROFILE%\Documents\Notebox`. The original folder remains intact as a full recovery copy until the user explicitly chooses to remove it later.
2. **Zero Destination Overwrite:** If the destination path exists and contains any entries, migration MUST abort cleanly with `DestinationConflict`.
3. **Zero SQLite Schema Changes:** Uses existing schema (`schema.rs` unchanged).
4. **Zero Decryption of Locked Notes:** AES-256-GCM locked `.md` files are copied strictly as opaque ciphertext bytes without prompting for passwords, decrypting plaintext, or writing keys to disk.
5. **Single-Instance Mutual Exclusion:** Acquires an OS-enforced lock file (`%LOCALAPPDATA%\NoteboxData\.vault.lock`) before preflight or state mutation so concurrent Notebox processes cannot race migration or startup.
6. **Verify-Before-Commit:** Authoritative `%LOCALAPPDATA%\NoteboxData\config.json` is written **only after** independent SHA-256 file parity, locked-note byte parity, SQLite `integrity_check`, `foreign_key_check`, FTS5 `integrity-check`, and table row-count parity all pass with zero errors.

---

## 2. Crash-Safe Journal & Staging Layout

```text
%LOCALAPPDATA%\NoteboxData\
├── .vault.lock                   # Exclusive Win32 handle preventing concurrent vault/migration startup
├── .migration-journal.json       # Crash-recovery state machine (never stores note content/keys)
├── config.json                   # Authoritative pointer written ONLY after Stage 6 atomic promotion
├── .nb-mig-<8hex>\               # Same-volume sibling staging dir (allows atomic NTFS rename -> vault\)
└── vault\                        # Active installed vault after promotion
```

### `.migration-journal.json` State Machine
```json
{
  "schema_version": 1,
  "migration_id": "a1b2c3d4",
  "state": "staging",
  "source_path": "C:\\Users\\<User>\\Documents\\Notebox",
  "staging_path": "C:\\Users\\<User>\\AppData\\Local\\NoteboxData\\.nb-mig-a1b2c3d4",
  "destination_path": "C:\\Users\\<User>\\AppData\\Local\\NoteboxData\\vault",
  "started_at": "2026-12-08T10:10:00Z"
}
```
Allowed states: `"preflight"` -> `"staging"` -> `"verifying"` -> `"promoting"` -> `"committed"` (then deleted).

---

## 3. Eight-Stage Transactional Pipeline

```mermaid
flowchart LR
    S0["0. Detect Legacy Vault\n(Skip in Portable / Env Override)"] --> S1["1. Preflight\nCanonicalize, Symlink/Reparse,\nOneDrive Offline, Conflict, Disk Space"]
    S1 --> S2["2. Quiesce & SQLite Snapshot\nPause Autosave, Clear Keys,\nVACUUM INTO staging .db"]
    S2 --> S3["3. Staging & Journal\n.nb-mig-<8hex> + .migration-journal.json"]
    S3 --> S4["4. Full Copy + Streaming SHA-256\n.md (plain + opaque locked),\n.assets/images, session.json"]
    S4 --> S5["5. Verification Gate\nRe-hash SHA-256, Locked Byte Parity,\nPRAGMA integrity_check, FK, FTS5"]
    S5 -- Pass --> S6["6. Atomic Promotion\nfs::rename(.nb-mig -> vault)\nconfig.tmp + sync_all + rename"]
    S5 -- Fail --> RB["Rollback\nRemove .nb-mig-<8hex>\nClear journal; Source untouched"]
    S6 --> S7["7. Open Verified Vault\nSource retained intact"]
```

### Stage Details & Mandatory Safeguards Covered

- **Stage 0 — Eligible Detection (#1):** Runs only in Installed Mode (blocked under Portable Mode or `NOTEBOX_VAULT_DIR`). Never triggers on empty dummy folders unless valid DB/notes exist.
- **Stage 1 — Comprehensive Preflight (#1–#4):**
  - Canonicalizes source and destination paths; rejects `source == destination`, nested paths (`dest` inside `source` or `source` inside `dest`), `$INSTDIR` (`%LOCALAPPDATA%\Notebox\`), `Program Files`, `%LOCALAPPDATA%\com.notebox.app`, and `%APPDATA%\com.notebox.app`.
  - **Conflict Detection (#3):** If `destination_path` exists and is non-empty -> **HARD STOP** (`DestinationConflict`).
  - **Unsafe Files, Symlinks & OneDrive Placeholders (#4):** Walks source with `walkdir::WalkDir::new(src).follow_links(false)`:
    - Rejects directory/file symlinks and Windows junctions (`FILE_ATTRIBUTE_REPARSE_POINT`) to prevent escape/cycles.
    - Detects unhydrated OneDrive cloud-only placeholders (`FILE_ATTRIBUTE_OFFLINE = 0x1000`, `FILE_ATTRIBUTE_RECALL_ON_OPEN = 0x00040000`, `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS = 0x00400000`) and fails fast cleanly instructing user to make files available offline first.
    - Verifies normalized staged paths remain `< 240` Windows characters (`MAX_PATH` margin) and checks `.nb-write-probe-<8hex>` writability in destination parent.
  - **Capacity Verification (#2):** Calls Win32 `GetDiskFreeSpaceExW` on both destination volume (`free_bytes >= source_total * 1.25 + 64 MiB`) and SQLite temp volume (`%TEMP%`, `free_bytes >= db_size * 2 + 32 MiB`).
- **Stage 2 — Quiesce & Non-Mutating SQLite Snapshot (#5, #6, #8):**
  - Stops autosave timers, awaits/cancels deferred maintenance (`purge_old_trash`, `sync_checklist_flags`), clears in-memory `unlocked_keys`, and flushes redacted `session.json` on the active instance before snapshotting.
  - Creates `.notebox/` inside `.nb-mig-<8hex>` and snapshots source `notebox.db` via SQLite 3.48.0 **`VACUUM INTO ?1`** (with `rusqlite::backup::Backup` fallback if source directory is strictly read-only and SQLite needs zero temp files inside source).
  - **Why `VACUUM INTO`:** Reads committed `notebox.db-wal` frames cleanly into a compact, self-contained single-file database in staging **without modifying, checkpointing, or truncating source DB/WAL files** (critical if `Documents\Notebox` is inside OneDrive or read-only).
- **Stage 3 — Sibling Staging & Journal (#15):** Creates `%LOCALAPPDATA%\NoteboxData\.nb-mig-<8hex>` on the exact same NTFS volume as `vault\` (enabling atomic `fs::rename`) and atomically writes `.migration-journal.json` (`state = "staging"`).
- **Stage 4 — Full Content Copy + Streaming SHA-256 (#7, #8, #9):**
  - Copies all `.md` files (plaintext & AES-256-GCM ciphertext bytes), `.assets/images/**`, `.notebox/session.json` (fallback `.noteflow/session.json` / `.vellum/session.json`), `.notebox/.checklist_synced_v1`, empty folder directories, and user files inside the vault while skipping SQLite live DB/WAL/SHM files (already snapshotted in Stage 2) and `.tmp`/`.vault.lock`.
  - Preserves file modified timestamps (`File::set_modified`) and records `BTreeMap<NormalizedRelPath, (u64, [u8; 32])>` (`sha2::Sha256`).
- **Stage 5 — Zero-Tolerance Verification Gate (#9, #10, #11):**
  - Transitions journal to `"verifying"`.
  - Re-walks staging directory independently, computing streaming SHA-256 for every file and asserting **exact 1:1 file count + byte length + SHA-256 match** against Stage 4 manifest.
  - **Locked-Note Byte Parity (#11):** Queries `SELECT id, file_path FROM notes WHERE locked = 1` from staged DB; verifies every locked note's file exists in both source and staging with identical byte size and SHA-256 digest without decrypting.
  - **SQLite & FTS5 Consistency (#10):** Opens staged `notebox.db` cleanly and asserts:
    - `PRAGMA integrity_check;` == `"ok"`
    - `PRAGMA foreign_key_check;` returns `0` rows
    - `INSERT INTO notes_fts(notes_fts) VALUES('integrity-check');` succeeds
    - Exact row-count parity with source DB for `folders`, `notes`, `tags`, `note_tags`, `smart_folders`, and `notes_fts`.
  - **Session & Asset Integrity:** Parses staged `session.json` cleanly via `serde_json::from_str::<SessionState>` (if present) and confirms all `.assets/images/...` files copied with matching hashes.
  - Any mismatch immediately triggers **Rollback**: deletes `.nb-mig-<8hex>`, marks journal rolled back / removes journal, leaving `source` and `config.json` 100% untouched.
- **Stage 6 — Atomic Promotion & Pointer Commit (#12, #13):**
  - Transitions journal to `"promoting"`.
  - Executes `fs::rename(staging_path, destination_path)` with bounded retries (`6 × 50–400 ms`) to tolerate transient Windows Defender / Windows Search Indexer directory handles.
  - Atomically writes `config.<8hex>.tmp` -> `File::sync_all()` -> `fs::rename(..., %LOCALAPPDATA%\NoteboxData\config.json)` recording `vault_path = destination_path` and `previous_vault_path = source_path`.
  - Transitions journal cleanly (deletes `.migration-journal.json`).
- **Stage 7–8 — Open Verified Vault (#13, #14, #15):** Initializes `Database::open_existing(destination_path)` with WAL active, retains `Documents\Notebox` untouched on disk.

---

## 4. Crash Recovery, Idempotency & Rollback Strategy (#14, #15)

| Crash / Interrupted Point | Startup Recovery Action (`before DB open`) | Idempotency / Safety Result |
|---|---|---|
| Crash in `"preflight"` or `"staging"` or `"verifying"` | `destination_path` untouched; `config.json` unchanged; orphan `.nb-mig-<8hex>` deleted cleanly; journal cleared and user notified migration can be safely retried. | Zero partial vault exposure; 100% intact source. |
| Crash in `"promoting"` **before** `fs::rename` completes | Same as above: delete `.nb-mig-<8hex>`, clear journal, boot from original source. | Zero data loss. |
| Crash in `"promoting"` **after** `fs::rename` promoted `vault\`, **before** `config.json` updated | Journal detects `staging_path` absent + `destination_path` present + `.notebox\notebox.db` valid -> completes `config.json` atomic pointer write (without re-copying!) after quick integrity check, then removes journal. | **Idempotent completion** without duplicate copy or conflict error! |
| **User / Error Rollback after promotion** | Rollback command atomically restores `config.json` `vault_path` back to preserved `previous_vault_path` (`Documents\Notebox`), optionally archives failed target as `vault.rollback-<ts>` (never silently deleting user files). | Original vault works identically (`0` edits lost). |
