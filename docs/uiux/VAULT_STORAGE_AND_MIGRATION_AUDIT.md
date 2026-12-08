# Notebox — Windows Installation, Vault Storage & Migration Architecture Audit

**Repository:** `RetsardCo/Notebox` (`noteflow`)
**Branch:** `feature/ui-refined-package` (Phase 2.1 + 2.2 working tree atop `792cc59`)
**Design Scope & Approval Status:** Approved architectural target and transactional migration design (**NOT yet authorized for implementation** — zero changes to default vault paths, installer configs, dependencies, or live vault `C:\Users\[LOCAL_USER]\Documents\Notebox`).
**Verified Toolchain (`Cargo.lock`, `package.json`):** Tauri `2.12.5`, `tauri-utils 2.10.2`, `tauri-plugin-opener 2.7.2`, `rusqlite 0.33.0` (`libsqlite3-sys 0.31.0`, bundled SQLite `3.48.0`), `dirs 6.0.0`, `sha2 0.10.9`, `aes-gcm 0.10.3`, `walkdir 2.5.0`, Svelte `5.56.3`, Tailwind `4.3.3`.

---

## Approved Windows Storage Layout (Decision Summary)

| Layer | Approved Windows Location | Purpose & Separation Rationale |
|---|---|---|
| **Application Binaries** | `%LOCALAPPDATA%\Notebox\` (or MSI `C:\Program Files\Notebox\`) | Executable (`notebox.exe`), DLLs, NSIS uninstallers. Strictly separated from user note data. |
| **Configuration Pointer** | `%APPDATA%\Notebox\config.json` | Small (`<1 KB`) atomic JSON pointer identifying the active vault path and archival metadata; zero plaintext note bodies or keys. |
| **Recommended Default User-Data Directory** | **`%LOCALAPPDATA%\NoteboxData\vault\`** | Houses `.md` notes, `.notebox/notebox.db`, `.notebox/session.json`, and `.assets/images/`. Avoids OneDrive Known Folder Move (`Documents`), avoids NSIS `$INSTDIR` binary collisions (`%LOCALAPPDATA%\Notebox\`), avoids NSIS app-data wipe (`%LOCALAPPDATA%\com.notebox.app`), and keeps potentially multi-GB SQLite + attachment vaults out of `%APPDATA%` Windows Roaming Profiles. |
| **Disposable WebView2 Runtime Cache** | `%LOCALAPPDATA%\com.notebox.app\EBWebView` | Managed by WebView2; kept outside the vault so *"Delete the application data"* during uninstall never touches `%LOCALAPPDATA%\NoteboxData\vault\`. |
| **Highest-Priority Override** | `NOTEBOX_VAULT_DIR` env var | Config-isolated override for tests/dev/power users; never reads/mutates `%APPDATA%\Notebox\config.json` and never triggers automatic migration. |
| **Portable Mode** | `<exe_dir>\portable.flag` -> `<exe_dir>\vault\` + `<exe_dir>\runtime-cache\` | Isolated vault and WebView2 runtime cache next to binary (blocked in read-only/system dirs such as `Program Files` / `Windows`). |

> [!IMPORTANT]
> **`%APPDATA%\Notebox\vault\` Explicitly Rejected as Default:** Storing SQLite databases, WAL journals, and `.assets/images/` attachments inside `%APPDATA%` risks slow Windows Roaming Profile logon/logoff synchronization, multi-GB quota bloat, and sync conflicts in enterprise/domain environments. Only the tiny `<1 KB` pointer file belongs in `%APPDATA%\Notebox\config.json`.

---

## 1. Current Vault-Path Resolution Architecture

### 1.1 Exhaustive Inventory (`src-tauri/` & `src/`)
| Location | Symbol / Role | Verified Behavior |
|---|---|---|
| `src-tauri/src/db/mod.rs:375-446` | `resolve_vault_path_with_override`, `default_vault_path` | Sole vault resolver: checks `NOTEBOX_VAULT_DIR`, then `dirs::document_dir()` (`Notebox`, else `fs::rename` `NoteFlow` -> `Notebox`, else `Vellum` -> `Notebox`), then `dirs::home_dir()`, else relative `"Notebox"`. |
| `src-tauri/src/db/mod.rs:9-98` | `Database::new` | Stores immutable `vault_path: PathBuf`; runs `create_dir_all` on vault, `.notebox`, `.assets/images`; raw `let _ = fs::copy` migrates `.noteflow/noteflow.db`, `.vellum/vellum.db`, and `session.json`; opens `.notebox/notebox.db` with `WAL` + `synchronous=NORMAL`; calls `seed_defaults()`. |
| `src-tauri/src/db/mod.rs:100-210,222-372` | `purge_old_trash`, `sync_checklist_flags*`, `seed_defaults` | `purge_old_trash` removes expired `.md` files without cleaning `.assets/images/<id>/`. `seed_defaults` seeds `Personal/`, `Work/`, `Ideas/`, `Personal/Welcome to Notebox.md` (referencing static `/welcome-banner.jpg`), and `.checklist_synced_v1`. |
| `src-tauri/src/lib.rs:59-75,228-268` | `read_saved_theme_bg_color`, `run` | Calls `default_vault_path()` -> `read_saved_theme_bg_color(&vault_dir)` (checks `.notebox` and `.noteflow` only, omitting `.vellum`) -> `Database::new(vault_dir).expect(...)`. Spawns 200 ms deferred maintenance thread (`Arc<Database>`). |
| `src-tauri/src/commands/session.rs:24-106,148,182-184` | `get_session_core`, `save_session_core`, `bootstrap_app_core`, `get_vault_path` | Checks `.notebox/session.json` and `.noteflow/session.json` (omitting `.vellum`). Writes fixed `.notebox/session.json.tmp` + `fs::rename` without `sync_all()`. |
| `src-tauri/src/commands/notes.rs` | `AppState`, CRUD, export, delete | `AppState.db` is immutable `Arc<Database>`. All note paths are vault-relative. `delete_note` (permanent) & `empty_trash` leave `.assets/images/<note_id>/` orphaned. `export_note_core` returns HTML/text in memory. |
| `src-tauri/src/commands/folders.rs`, `tags.rs` | Folder & inline tag sync | Manages vault subdirectories and inline `#tag` rewrites via `db.get_vault_path().join(...)`. |
| `src-tauri/src/commands/images.rs:25-99` | `paste_image`, `import_image`, `get_image_data` | Stores images under `.assets/images/{note_id}/{uuid}.{ext}`. Currently lacks strict sanitization of `note_id`/`extension`, canonical path containment in `get_image_data`, and redacts OS paths poorly on error (`L79`). |
| `src/lib/services/ipc.ts`, `appState.svelte.ts`, `app.html`, `SettingsModal.svelte:620-715` | Frontend vault state & Storage tab | Hydrates `vaultPath` from `bootstrap_app` (or `get_vault_path` outside Tauri). Caches `notebox:theme`/`density` in WebView2 `localStorage`. `SettingsModal.svelte` currently advises placing the live SQLite vault inside OneDrive/Dropbox. |

### 1.2 Architectural Gaps & `NOTEBOX_VAULT_DIR`
- **Gaps identified:** Side-effecting pre-UI `fs::rename` and dual-legacy split-brain (`Notebox` + `NoteFlow`); `read_saved_theme_bg_color` runs before legacy `.vellum` copy; raw `fs::copy` skips WAL sidecars; missing vault silently triggers `seed_defaults()` (empty replacement vault); `.expect(...)` + `panic = "abort"` hard-crashes on unwritable locations; unclosed WAL leaves `-wal`/`-shm` across exits; no single-instance OS lock prevents concurrent startup/migration races; relative `"Notebox"` fallback resolves into `Program Files` when launched from MSI `WorkingDirectory="INSTALLDIR"`.
- **`NOTEBOX_VAULT_DIR` preservation (`backend_tests.rs:716-724`):** Remains **Precedence #1** and runs **config-isolated** — never reading/mutating `%APPDATA%\Notebox\config.json` and never auto-migrating `Documents\Notebox`, surfacing an `"Environment Override"` badge in Settings.

---

## 2. Approved Windows Storage Location Analysis

### 2.1 Tradeoff Comparison (Windows 10 & Windows 11)
| Criterion | `Documents\Notebox` (Current) | `%APPDATA%\Notebox\vault\` (Rejected) | `%LOCALAPPDATA%\Notebox\` (Binaries Only) | **`%LOCALAPPDATA%\NoteboxData\vault\` (Approved Default)** | User-Selected Custom Path |
|---|---|---|---|---|---|
| **NSIS `$INSTDIR` collision (`installer.nsi:537`)** | Safe | Safe | **DIRECT COLLISION** (`notebox.exe` installs here!) | **Safe** (distinct sibling folder `NoteboxData`) | Preflight-guarded |
| **NSIS "Delete app data" (`com.notebox.app`)** | Safe | Safe | Mixes app binaries & notes | **Safe** (NSIS only wipes `com.notebox.app`) | Safe |
| **OneDrive KFM & Defender CFA** | **FAILS** (sync locks, hydration stalls, CFA blocks) | Immune | Immune | **Immune** | Warn if cloud/protected |
| **Non-admin edit under `Program Files` + Multi-user** | Yes | Yes | Yes | **Yes** | Preflight-checked |
| **Standalone Win10/11 SQLite WAL safety** | **Unsafe** (OneDrive conflicts) | Safe | Safe | **Safe** (local NTFS + clean-close `TRUNCATE`) | Safe on local NTFS; warn on SMB |
| **AD Roaming Profiles & Multi-GB Attachments** | Unsafe w/ KFM | **Bloats roaming profile** (slow logon/logoff) | Collides w/ `$INSTDIR` | **Optimal** (stays local, zero roaming profile bloat) | User-controlled |

### 2.2 Approved Target Architecture
- **Application Binaries (`%LOCALAPPDATA%\Notebox\` or `C:\Program Files\Notebox\`):** Strictly binaries, runtime assets, and uninstaller metadata; never stores notes, databases, or config.
- **Control-Plane Pointer (`%APPDATA%\Notebox\config.json`):** Tiny (`<1 KB`) atomic JSON storing `{ schema_version, vault_path, previous_vault_path, previous_vault_archived_at, last_verified_at }` — zero note plaintext or keys.
- **Approved Default Vault Data Root (`%LOCALAPPDATA%\NoteboxData\vault\`):** Avoids NSIS `%LOCALAPPDATA%\Notebox` binary collisions, avoids NSIS `com.notebox.app` uninstall wipes, avoids OneDrive Known Folder Move (`Documents`), avoids `%APPDATA%` Roaming Profile bloat from SQLite + attachments, and works without admin privileges across Windows 10/11 user accounts. Users can select any custom location (e.g., `D:\Notes\` or `%APPDATA%` backup folder) via `Settings > Storage > Vault Location`.
- **Disposable WebView2 Cache:** Stays in `%LOCALAPPDATA%\com.notebox.app\EBWebView`, separate from user notes.
- **Target Resolution Precedence:**
  1. `NOTEBOX_VAULT_DIR` (config-isolated dev/test override).
  2. Explicit Portable Mode (`<exe_dir>\portable.flag` in writable non-system, non-`Program Files` directory) -> uses `<exe_dir>\vault\` AND redirects WebView2 `data_directory` to `<exe_dir>\runtime-cache\` so zero host `%LOCALAPPDATA%` or `%APPDATA%` traces are written.
  3. `%APPDATA%\Notebox\config.json` active `vault_path` (if unreachable or corrupt JSON -> **STOP & show Vault Recovery UI**, never seed an empty replacement vault).
  4. First-run legacy detection (`Documents\Notebox`, `NoteFlow`, `Vellum`, `%USERPROFILE%\Notebox`) -> transactional migration into `%LOCALAPPDATA%\NoteboxData\vault\` (keeping the original folder untouched as a recovery copy).
  5. Fresh initialization at `%LOCALAPPDATA%\NoteboxData\vault\` + atomic `%APPDATA%\Notebox\config.json` creation.

---

## 3. Windows Installer & Uninstaller Compatibility Findings

Inspected `src-tauri/tauri.conf.json` (`targets: "all"`, no `bundle.windows` overrides) and the generated installers in `src-tauri/target/release/`:
- **NSIS (`target/release/nsis/x64/installer.nsi`):**
  - Defaults to `INSTALLMODE "currentUser"` (`$INSTDIR = %LOCALAPPDATA%\Notebox`, `L40, 537`).
  - Uninstall deletes binaries and empty `$INSTDIR`; checking *"Delete the application data"* (`L449-481, 877-878`) deletes `%APPDATA%\com.notebox.app` and `%LOCALAPPDATA%\com.notebox.app` — **`%LOCALAPPDATA%\NoteboxData\` and `%APPDATA%\Notebox\` are 100% untouched**.
  - **Interactive upgrade hazard:** Silent `/UPDATE` skips uninstall cleanup (`L866`), **but** interactive GUI upgrades (`$UpdateMode = 0`) default to *"Uninstall before installing"* (`L253-371`) and run old `uninstall.exe` without `/UPDATE`, showing the data-wipe checkbox (`com.notebox.app`).
  - `ALLOWDOWNGRADES "true"` (`L54`) permits schema downgrades; `downloadBootstrapper` (`L56, 600`) fails offline installs lacking WebView2.
- **WiX MSI (`target/release/wix/x64/main.wxs`):**
  - `InstallScope="perMachine"` into `C:\Program Files\Notebox`; upgrades/uninstalls never delete user data.
  - **Defects found:** (1) `PrevInstallDirNoName` (`L61`) reads NSIS `HKCU\Software\notebox\Notebox`, poisoning a later MSI's default `INSTALLDIR` to `%LOCALAPPDATA%\Notebox`; (2) `L119` bundles stale `noteflow_lib.dll` alongside `notebox_lib.dll`; (3) shortcuts set `WorkingDirectory="INSTALLDIR"`; (4) switching NSIS `currentUser` -> `perMachine` without an `NSIS_HOOK_PREINSTALL` HKCU detector creates duplicate side-by-side installs.
- **Recommended Future `bundle.windows` (for future implementation phase):** `"allowDowngrades": false`, `"webviewInstallMode": { "type": "embedBootstrapper", "silent": true }`, pin `wix.upgradeCode`, configure installer icons, keep `nsis.installMode: "currentUser"` (or add preinstall HKCU migration hook if moving to `perMachine`), and clean stale `target/release` artifacts before bundling.

---

## 4. Transactional Existing-Vault Migration & Rollback Design (`Documents\Notebox` -> `%LOCALAPPDATA%\NoteboxData\vault\`)

All migrations acquire a kernel-enforced single-instance lock (`.vault.lock`) and track state in `%APPDATA%\Notebox\.migration-journal.json`:

1. **Stage 0 — Detect:** Identify legacy `Documents\Notebox` (or user-picked move target) with `%LOCALAPPDATA%\NoteboxData\vault\` as default target; skip under `NOTEBOX_VAULT_DIR` or Portable Mode.
2. **Stage 1 — Preflight, Conflict, Symlink & OneDrive Check:** Canonicalize `src`/`dst`; forbid `src == dst`, nested paths, `Program Files`, `%LOCALAPPDATA%\Notebox` (binaries dir), `%LOCALAPPDATA%\com.notebox.app`, `%APPDATA%\com.notebox.app`, or exe dirs; allow `%LOCALAPPDATA%\NoteboxData\vault\`; run `.nb-write-probe-<8hex>` permission check. **Destination Conflict Gate:** if destination is non-empty -> **HARD STOP** (`DestinationConflict`, zero overwrite/merge). Walk source (`follow_links(false)`): reject/warn symlinks, enforce staged path length `< 240` chars (avoiding `MAX_PATH` errors), inspect Win32 `FILE_ATTRIBUTE_OFFLINE` / `RECALL_*` flags for OneDrive cloud placeholders, and check `GetDiskFreeSpaceExW` on both dest (`>= 1.25× src + 64 MiB`) and `%TEMP%` (`>= 2× DB + 32 MiB`).
3. **Stage 2 — Quiesce & Non-Mutating SQLite `3.48.0` Snapshot:** Pause autosave, cancel/await deferred background maintenance (`lib.rs:264-268`), clear `unlocked_keys`, flush redacted `session.json`. Snapshot source DB into `<staging>/.notebox/notebox.db` via **`VACUUM INTO ?1`** (or `rusqlite::backup::Backup`), reading committed `-wal` frames transparently **without mutating/checkpointing `Documents\Notebox`** (preventing OneDrive re-uploads or failing on read-only sources).
4. **Stage 3 — Sibling Staging & Journal:** Create `<dest_parent>/.nb-mig-<8hex>` (e.g., `%LOCALAPPDATA%\NoteboxData\.nb-mig-<8hex>`, short prefix on same volume for atomic NTFS rename) and record `state: "staging"` in `%APPDATA%\Notebox\.migration-journal.json` (zero note contents/keys).
5. **Stage 4 — Full File Copy + Streaming SHA-256 + Metadata:** Copy all `.md` notes (plaintext & encrypted as raw opaque bytes), `.assets/images/**`, `.notebox/session.json`, `.checklist_synced_v1`, empty folders, and custom files (skipping DB/WAL/SHM/locks/*.tmp); preserve mtimes (`File::set_modified`); record `BTreeMap<NormalizedSlashRelPath, (u64, [u8; 32])>`.
6. **Stage 5 — Zero-Tolerance Verification Gate:** Independently re-walk & re-hash every file in staging for 1:1 SHA-256 parity; confirm all locked `file_path` records exist byte-identical without decrypting; parse staged `session.json`; verify `PRAGMA integrity_check == "ok"`, `PRAGMA foreign_key_check == 0`, `INSERT INTO notes_fts(notes_fts) VALUES('integrity-check')`, exact table row counts, and `.assets/images/...` integrity (ignoring static `/welcome-banner.jpg`). Any error -> **ROLLBACK** (delete `.nb-mig-<8hex>`, clear journal; source & `config.json` untouched).
7. **Stage 6 — Atomic Promotion & Pointer Commit:** Same-volume NTFS `fs::rename` (with 6× AV/Indexer backoff retries) -> write `config.<8hex>.tmp` + `sync_all()` + atomic rename to `%APPDATA%\Notebox\config.json` (saving `previous_vault_path`) -> remove journal.
8. **Stage 7–8 — Launch Verified Vault & Retain Recovery Copy:** Open verified vault (re-enabling WAL via `Database::new`), leaving original `Documents\Notebox` **100% untouched as a recovery copy** until explicit user removal.

### Failure Handling Summary
- **Insufficient disk space / permission denial:** Aborts pre-write or rolls back `.nb-mig-<8hex>`; source & `config.json` untouched.
- **Interrupted copy / crash:** Startup detects `.migration-journal.json` (`staging`), cleans orphan `.nb-mig-<8hex>`, boots original intact vault, and offers retry.
- **Destination conflict / missing source / `SQLITE_BUSY`:** Hard-stops cleanly with actionable recovery choices — never overwrites data and never calls `seed_defaults()` into an accidental empty vault.

---

## 5. Data-Integrity, Security & Privacy Safeguards

- **AES-256-GCM Encrypted Notes (`crypto.rs:20-78`):** Copied exclusively as raw opaque ciphertext bytes (both random-nonce & legacy `[7u8; 12]` notes) with SHA-256 parity verification and zero password prompting.
- **Locked-Note Redaction:** `unlocked_keys` cleared and redacted `session.json` flushed before Stage 2 snapshot.
- **Companion Hardening (For Implementation Phase):** Sanitize `note_id`/`extension` in `images.rs:25-66`, enforce canonical containment in `get_image_data` (`L74-79`), expose Rust-validated `open_vault_folder` (never grant JS `opener:allow-open-path`), and avoid logging note content, keys, passwords, or raw `%USERPROFILE%` paths.

---

## 6. Future `Settings > Storage > Vault Location` UX Proposal & Implementation Plan

Grounded in `ui-ux-pro-max` guidelines (accessible `focus-visible:ring-2`, `role="alert"`, `aria-describedby`, `aria-busy`, `role="progressbar"`):
- **Extend Existing `Storage` Tab (`SettingsModal.svelte`):** Add semantic **Vault Source Pill** (`Default Local Storage`, `Custom Location`, `Legacy Documents`, `Env Override`, `Portable`), `Open Folder` & `Change Location…` actions, cloud-sync warning banner with quick move CTA, **`Verify Integrity`** live health summary, and conditional **`Recovery & Previous Location`** controls (`Open Backup`, `Restore Previous Location`, `Dismiss Notice` — never deletes files).
- **Guided `VaultMigrationModal.svelte`:** Picker (`tauri-plugin-dialog`) -> preflight/conflict checks -> non-dismissible 4-stage progress -> verified completion or failure recovery reassuring original vault was untouched.
- **Required Files (Future Phase Only):** New `src-tauri/src/vault/{mod,config,migration,verify,lock}.rs`; edits to `db/mod.rs`, `lib.rs`, `commands/{notes,session,images,folders,tags}.rs`, `Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `package.json`, `SettingsModal.svelte`, `VaultMigrationModal.svelte`, `VaultRecoveryBanner.svelte`, `ipc.ts`, `appState.svelte.ts`, `types/index.ts`, `+page.svelte`; plus `src-tauri/tests/vault_migration_tests.rs`.
- **11 Disposable-Directory Verification Scenarios (`%TEMP%\nb-test-*`):** (1) Fresh install -> `%LOCALAPPDATA%\NoteboxData\vault\` + `%APPDATA%\Notebox\config.json`, (2) Existing `Documents\Notebox` w/ live WAL, (3) Encrypted/locked notes parity, (4) Destination conflict hard-stop, (5) Interrupted crash recovery, (6) Insufficient disk space (dest & `%TEMP%`), (7) Permission denial, (8) NSIS/MSI upgrade hash parity, (9) Portable mode (`portable.flag` + `<exe_dir>\runtime-cache\`), (10) `NOTEBOX_VAULT_DIR` config isolation, (11) NSIS uninstall with *"Delete app data"* checked + MSI uninstall preserving both `%LOCALAPPDATA%\NoteboxData\vault\` and `%APPDATA%\Notebox\config.json`.

---

## 7. Risk Assessment & Approved Decisions Summary

| Risk | Likelihood / Impact | Concrete Mitigation |
|---|---|---|
| SQLite WAL corruption during copy / OneDrive sync | High / Critical | `VACUUM INTO` / `Backup` non-mutating snapshot + `integrity_check` + FTS5 + `foreign_key_check` + row parity |
| OneDrive cloud-only placeholder files in `Documents\Notebox` | High / High | Win32 `FILE_ATTRIBUTE_OFFLINE`/`RECALL_*` check + offline failure guard before migration |
| Antivirus / Search Indexer locks during staging rename | Med-High / Medium | Bounded retry (6× 50–400 ms) + clean staging rollback |
| Dual-vault split-brain (`Documents\Notebox` + new vault / side-by-side NSIS) | Medium / High | Explicit active-path UI + `.vault.lock` + HKCU preinstall check if NSIS `installMode` changes |
| `config.json` corruption or missing drive triggering empty seed | Low-Med / High | Atomic `.tmp` + `sync_all()` + rename; disable `seed_defaults()` fallback -> show Recovery UI |
| AD Roaming Profile bloat or NSIS `$INSTDIR` collision | Eliminated | Default vault placed at `%LOCALAPPDATA%\NoteboxData\vault\` while keeping `%APPDATA%\Notebox\config.json` tiny (`<1 KB`) and `%LOCALAPPDATA%\Notebox\` strictly for binaries |

**Approved Architecture & Remaining Open Decisions Before Future Implementation Phase:**
1. **Default Layout (APPROVED):** Binaries `%LOCALAPPDATA%\Notebox\`, pointer `%APPDATA%\Notebox\config.json`, default vault **`%LOCALAPPDATA%\NoteboxData\vault\`** (`%APPDATA%\Notebox\vault\` rejected). Implementation deferred until separately authorized.
2. **Runtime vault move strategy (Pending future implementation approval):** Atomic `config.json` update + clean `app.restart()` (lowest race risk) vs. hot-swapping `AppState.db` (`RwLock<Arc<Database>>`) across all ~35 commands.
3. **Orphaned `.assets/images/<deleted_note_id>/` & code signing (Pending future implementation approval):** Copy verbatim for safety vs. optional cleanup in Settings, plus Windows code signing before public installer distribution.
