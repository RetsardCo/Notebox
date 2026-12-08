# Notebox Phase 3 — Implementation & Verification Plan (Stage 0)

**Baseline Commit:** `35f6aed11f8cb698618b3898c14102931cd63745` (`feature/ui-refined-package`)
**Rule Compliance:** Preserves all Phase 2.1/2.2 behavior, defers RC-5/RC-6, adds zero new Cargo/npm crates, keeps SQLite schema unchanged, never modifies live vault `%USERPROFILE%\Documents\Notebox`, and requires explicit user gate approvals between stages.

---

## 1. Gate Approval Summary Before Implementation

1. **Stage 0 Approval Requested Now:** Confirm `%LOCALAPPDATA%\NoteboxData\config.json` as the installed control-plane pointer (alongside `%LOCALAPPDATA%\NoteboxData\vault\`) instead of `%LOCALAPPDATA%\Notebox\config.json` (which collides with NSIS `$INSTDIR`) or `%APPDATA%\Notebox\config.json` (which roams machine-local paths across domain workstations).
2. **Stage 1 Gate:** After Stage 1 implementation & independent verification -> **STOP** before Stage 2 migration work.
3. **Stage 2 Gate:** All migration verification uses **disposable `%TEMP%` vaults only** -> **STOP** before any live-vault migration & before Stage 3 portable work.
4. **Stage 3 Gate:** Complete portable mode & side-by-side isolation verification -> **STOP** before Phase 4 installer/ZIP packaging or any Git commit/push.

---

## 2. Exact Staged Implementation Roadmap

### Stage 1 — Installed Storage Architecture (Zero Migration Execution Yet)
**Goal:** Separate configuration and user-vault resolution cleanly, eliminate silent empty-vault creation on broken/missing configs, eliminate `.expect()` crash-on-startup, and preserve backward compatibility with `Documents\Notebox`.

Planned file ledger:
- `src-tauri/src/vault/mod.rs` (new): Core `VaultMode` (`EnvOverride`, `Portable`, `InstalledConfig`, `LegacyDocuments`, `FirstLaunch`), `VaultHealthStatus` (all 8 diagnostic states), `StorageStartupOutcome`.
- `src-tauri/src/vault/config.rs` (new): Atomic `ConfigPointer` (`%LOCALAPPDATA%\NoteboxData\config.json`) load/validate/save (`sync_all()` + `.tmp` rename).
- `src-tauri/src/vault/resolver.rs` (new): 5-tier precedence & 8-condition health probe (replaces `resolve_vault_path_with_override` side effects; no silent `fs::rename` of `NoteFlow`/`Vellum`).
- `src-tauri/src/vault/win32.rs` (new): Minimal `#[cfg(windows)] extern "system"` wrappers (`kernel32.dll` `GetDiskFreeSpaceExW`, `GetFileAttributesW`; `user32.dll` `MessageBoxW`) — **zero new crates**.
- `src-tauri/src/vault/lock.rs` (new): Exclusive OS `.vault.lock` guard.
- `src-tauri/src/db/mod.rs` (edit): Split `Database::open_verified(...)` vs `Database::initialize_fresh(...)` so `seed_defaults()` only runs on genuine fresh initialization; copy legacy `.vellum/session.json` consistently; add clean WAL checkpoint (`PRAGMA wal_checkpoint(TRUNCATE)`) on shutdown.
- `src-tauri/src/commands/session.rs` (edit): Check `.vellum/session.json`, call `sync_all()` on temp session file before rename, return `vault_mode` / `vault_health` metadata in `BootstrapPayload`.
- `src-tauri/src/commands/images.rs` (edit): Companion containment/sanitization hardening on `note_id`, extension, and canonical `vault_path` prefix inside `get_image_data` (redacting OS path on error).
- `src-tauri/src/lib.rs` & `src-tauri/src/commands/notes.rs` (edit): Replace `Database::new(...).expect(...)` panic with structured `VaultStartupState` supporting **Vault Recovery UI** when health is degraded (`InvalidConfiguration`, `MissingVault`, `UnavailableDrive`, `PermissionDenied`, `ReadOnlyDirectory`, `EmptyVault`, `CorruptedDatabase`).
- `src/lib/components/modals/SettingsModal.svelte`, `src/lib/stores/appState.svelte.ts`, `src/lib/types/index.ts`, `+page.svelte` (edit): Update `Storage & Vault` card (accurate vault mode badge, remove unsafe OneDrive live-vault sync advice), render Vault Recovery UI when startup health fails.

### Stage 2 — Transactional Vault Migration (`Documents\Notebox` -> `%LOCALAPPDATA%\NoteboxData\vault\`)
**Goal:** Implement the 8-stage transactional migration & crash-recovery engine with rollback support, verified strictly against disposable `%TEMP%` vaults.

Planned file ledger:
- `src-tauri/src/vault/migration.rs` (new): `.migration-journal.json` state machine, `.nb-mig-<8hex>` sibling staging, preflight guards (capacity, reparse/symlink, OneDrive offline attributes, non-empty destination conflict), `VACUUM INTO` / `Backup` SQLite snapshot, streaming SHA-256 copy, atomic promotion, crash recovery, and rollback.
- `src-tauri/src/vault/verify.rs` (new): Independent post-copy re-hasher, locked-note opaque byte-parity check, `PRAGMA integrity_check`, `foreign_key_check`, `notes_fts` `integrity-check`, and table row-count parity.
- `src-tauri/src/lib.rs` & `SettingsModal.svelte` / migration dialog UI (edit): Register Tauri migration preflight/execute/rollback commands and guided UI progress/status states; startup interrupted-migration recovery check.
- `src-tauri/tests/vault_migration_tests.rs` (new): Automated Rust integration tests using `tempfile::TempDir`.

### Stage 3 — Explicit Portable Mode (`<exe_dir>\portable.flag`)
**Goal:** Full runtime & storage isolation for standalone/removable-drive portable distributions without cross-contaminating installed storage or shared WebView2 data.

Planned file ledger:
- `src-tauri/src/vault/portable.rs` & `resolver.rs` (edit): Detect `<exe_dir>\portable.flag` at process entry before thread spawn/Tauri builder; guard against read-only directories and `Program Files` / `Windows`; enforce `NOTEBOX_ALLOW_PORTABLE_OVERRIDE=1` guard so stray `NOTEBOX_VAULT_DIR` never breaks user portable isolation; set `WEBVIEW2_USER_DATA_FOLDER = <exe_dir>\runtime-cache\` prior to WebView2 init; show pre-WebView2 native `MessageBoxW` error & exit non-zero on unwritable/protected portable dirs; map removable-media disconnect errors cleanly.
- `src-tauri/src/lib.rs` (edit): Call pre-WebView2 portable bootstrap as the very first step of `run()`.
- Frontend status display (`SettingsModal.svelte`): Display `"Portable Mode"` badge and `<exe_dir>\vault\` / `<exe_dir>\runtime-cache\` status safely.

---

## 3. Required Verification & Acceptance Matrix

### 3.1 Automated Suite (Required After Every Implementation Stage)
- `cargo test --manifest-path src-tauri/Cargo.toml` (existing `30/30` + new resolver, migration, rollback, and portable unit/integration tests)
- `npm test` (existing `264/264` + new Stage 1–3 frontend state/recovery UI tests)
- `npm run check` (`0` errors, `0` warnings)
- `npm run build` (clean `build/`)
- `git diff --check` (`0` whitespace/conflict issues)

### 3.2 Native Windows Test Matrix (`--release`, Disposable `%TEMP%` Vaults Only)

| # | Mandatory Test Scenario | Stage | Concrete Pass Criteria |
|---|---|---|---|
| 1 | **Fresh installed-profile simulation** | 1 | Clean `%LOCALAPPDATA%` + `%APPDATA%` + empty `Documents` initializes `%LOCALAPPDATA%\NoteboxData\vault\` + `%LOCALAPPDATA%\NoteboxData\config.json` (zero notes in `$INSTDIR`). |
| 2 | **Existing Documents vault discovery** | 1 / 2 | Populated `%USERPROFILE%\Documents\Notebox` discovered without blind `fs::rename`; Stage 2 migrates cleanly to `%LOCALAPPDATA%\NoteboxData\vault\` while retaining original intact. |
| 3 | **Installed vault restart persistence** | 1 | Edits, folders, tags, session tabs, and theme persist cleanly across restart via `config.json` pointer (`0` duplicate seeds). |
| 4 | **Portable mode first launch** | 3 | Dir with `notebox.exe` + `portable.flag` initializes `<dir>\vault\` and `<dir>\runtime-cache\` with zero `%LOCALAPPDATA%\NoteboxData` or `EBWebView` writes. |
| 5 | **Portable mode restart persistence** | 3 | Edits, `session.json`, and `localStorage` (`notebox:theme`) persist inside `<dir>\vault\` & `<dir>\runtime-cache\` across portable restarts. |
| 6 | **Portable read-only directory** | 3 | Read-only ACL / protected dir + `portable.flag` shows native actionable error, exits non-zero, and writes nothing to installed vault or shared WebView2. |
| 7 | **Portable runtime-cache isolation** | 3 | Verify WebView2 `EBWebView` / `Local Storage` files created strictly under `<dir>\runtime-cache\`, not `%LOCALAPPDATA%\com.notebox.app\EBWebView`. |
| 8 | **Installed / portable co-existence isolation** | 3 | Distinct notes, themes (`forest` vs `warm-paper`), and locked notes stay 100% isolated between installed vault and portable vault on the same machine. |
| 9 | **Paths containing spaces** | 1–3 | `%TEMP%\My Notebox Vault (v3)\` works cleanly across `VACUUM INTO`, `.assets/images`, `session.json`, and `WEBVIEW2_USER_DATA_FOLDER`. |
| 10 | **Unavailable removable drive** | 1 / 3 | Non-existent drive letter (e.g. `Z:\MissingVault`) surfaces `UnavailableDrive` cleanly without panic or empty vault creation. |
| 11 | **Invalid config pointer** | 1 | Corrupt JSON or wrong `schema_version` in `config.json` opens Vault Recovery UI (`InvalidConfiguration`); existing data untouched. |
| 12 | **Interrupted migration recovery** | 2 | Simulated `.migration-journal.json` (`staging`) + `.nb-mig-*` leftover cleans orphan staging at boot, keeps source 100% intact, and allows clean retry. |
| 13 | **Migration rollback** | 2 | Forced Stage 5 failure or explicit rollback leaves `%LOCALAPPDATA%\NoteboxData\vault\` clean/absent, `config.json` unchanged, and source vault SHA-256 identical. |
| 14 | **SQLite integrity** | 2 | Migrated DB passes `PRAGMA integrity_check == "ok"`, `PRAGMA foreign_key_check == 0`, WAL checkpointing, and exact table row counts. |
| 15 | **FTS5 integrity** | 2 | `INSERT INTO notes_fts(notes_fts) VALUES('integrity-check')` passes and live search returns expected migrated notes. |
| 16 | **Locked-note encrypted-byte parity** | 2 | Every locked `.md` file has exact 1:1 SHA-256 parity pre- vs post-migration and unlocks cleanly with original password; locked notes stay excluded from FTS5. |
| 17 | **Attachment and image integrity** | 2 | All `.assets/images/<note_id>/*` assets copy with exact SHA-256 parity and render properly in Editor after migration. |

### 3.3 Independent Verification Gate & Rollback Discipline
- After each implementation stage finishes developer tests, run a **separate read-only verification agent** to audit code diff, invariants, security boundaries, and live `--release` evidence before requesting the next stage approval.
- Regression guard: re-run existing Phase 2.1 + 2.2 suites (`startup`, `Alt+F4`, `locked-tag isolation`, `table resize`, `zoom selection`, `tab auto-follow`) before closing Phase 3.
