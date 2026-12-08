# Notebox Phase 3 — Storage Architecture Audit (Stage 0)

**Repository:** `RetsardCo/Notebox` (`noteflow`)
**Branch:** `feature/ui-refined-package`
**Verified Baseline Commit:** `35f6aed11f8cb698618b3898c14102931cd63745` (`feat(uiux): complete Phase 2.1 and 2.2 reliability, security, and editor improvements`)
**Working Tree Status at Audit:** Clean tracked tree (`0` modified tracked files, `0` staged files; only `.vitest/json/output.json` untracked).
**Scope:** Stage 0 read-only audit. Zero source modifications, zero installer builds, and zero access to live vault `%USERPROFILE%\Documents\Notebox`.

---

## 1. Executive Summary

Notebox currently couples user vault storage, silent legacy renames, configuration/session persistence, and SQLite database startup directly inside a single path resolver (`default_vault_path()` -> `%USERPROFILE%\Documents\Notebox`) with fatal `.expect(...)` termination on failure and no explicit separation between application binaries, machine-local configuration, vault user data, WebView2 runtime cache, and portable execution.

In addition, validating [VAULT_STORAGE_AND_MIGRATION_AUDIT.md](../uiux/VAULT_STORAGE_AND_MIGRATION_AUDIT.md) against the Phase 3 requirements surfaces a critical configuration-location conflict that must be resolved before Stage 1:

- Placing `config.json` in **`%LOCALAPPDATA%\Notebox\config.json`** collides directly with the NSIS binary install directory (`$INSTDIR = $LOCALAPPDATA\Notebox` in generated `installer.nsi:537`).
- Placing `config.json` in **`%APPDATA%\Notebox\config.json`** pushes machine-local paths (`%LOCALAPPDATA%\NoteboxData\vault\`, `D:\...`, local `.migration-journal.json`) into **Windows Roaming Profiles**, breaking a second domain-joined PC with false missing-vault errors.
- **Recommended Choice for Stage 1:** **`%LOCALAPPDATA%\NoteboxData\config.json`** (sibling pointer outside `vault\`, outside `$INSTDIR = %LOCALAPPDATA%\Notebox\`, outside `com.notebox.app`, and machine-local with zero roaming-profile leakage).

---

## 2. Existing Storage Architecture Inventory (Area A)

Every persistent read and write path currently implemented in `35f6aed11f8cb698618b3898c14102931cd63745`:

| Component | Source Location | Persistent On-Disk Path(s) | Current Behavior & Risk Findings |
|---|---|---|---|
| **Vault Resolver** | `src-tauri/src/db/mod.rs:375-446` (`resolve_vault_path_with_override`, `default_vault_path`) | 1. `NOTEBOX_VAULT_DIR` env var<br>2. `%USERPROFILE%\Documents\Notebox` (or `NoteFlow` / `Vellum` renamed on sight)<br>3. `%USERPROFILE%\Notebox` (`NoteFlow` / `Vellum` renamed on sight)<br>4. Relative `"Notebox"` | **High risk:** Runs silent side-effecting `fs::rename` from `NoteFlow`/`Vellum` to `Notebox` at startup without confirmation. `Documents\` is frequently OneDrive Known Folder Move (KFM) or Windows Defender Controlled Folder Access protected. Relative `"Notebox"` fallback resolves inside `C:\Program Files\Notebox\` when MSI shortcuts set `WorkingDirectory="INSTALLDIR"`. |
| **SQLite DB, WAL & FTS5** | `src-tauri/src/db/mod.rs:15-98`<br>`src-tauri/src/db/schema.rs:1-68` | `<vault>\.notebox\notebox.db`<br>`<vault>\.notebox\notebox.db-wal`<br>`<vault>\.notebox\notebox.db-shm` | Copies `.noteflow/noteflow.db` or `.vellum/vellum.db` via raw `let _ = fs::copy(...)` (drops `-wal`/`-shm` frames and ignores copy errors). Enables `foreign_keys = ON`, `journal_mode = WAL`, `synchronous = NORMAL`. Creates 5 tables (`folders`, `notes`, `tags`, `note_tags`, `smart_folders`) + `notes_fts` (`fts5`). Runs `seed_defaults()` whenever `folders` count == `0` — meaning an accidentally empty or missing configured vault silently creates a brand-new `Welcome to Notebox.md` vault instead of stopping. |
| **Markdown Notes** | `src-tauri/src/commands/notes.rs` | `<vault>\<rel_file_path>` (e.g., `Personal\Welcome to Notebox.md`, root/folder `.md` files) | All note operations resolve `db.get_vault_path().join(file_path)`. Permanent delete (`delete_note`, `empty_trash`, `purge_old_trash`) removes `.md` and DB rows while leaving `.assets/images/<note_id>/` intact on disk. |
| **Locked-Note Encryption** | `src-tauri/src/commands/crypto.rs:8-78`<br>`src-tauri/src/commands/notes.rs:319-435` | Encrypted `.md` payload on disk (`AES-256-GCM`); `notes.password_hash` (`SHA-256`) in DB | Content encrypted with `SHA256(b"noteflow-key-salt-" \|\| password)` and AES-256-GCM: modern notes prepend a 12-byte `OsRng` nonce (`decrypt_content` also retains legacy `[7u8; 12]` fallback). Locked notes redact `preview` (`""`), omit locked plaintext from `notes_fts`, gate reads/writes/tags behind `AppState.unlocked_keys`, and hide locked tags until unlocked. Migration must preserve encrypted `.md` files strictly as opaque byte sequences without decrypting. |
| **Attachments & Images** | `src-tauri/src/commands/images.rs:8-100` | `<vault>\.assets\images\<note_id>\<uuid>.<ext>` | `paste_image` and `import_image` store images relative to `db.get_assets_dir()`. Currently does not validate `note_id`/`ext` against path traversal and `get_image_data` returns raw OS path debug info (`{:?}`, `L79`) on missing files. |
| **Session Persistence & Checklists** | `src-tauri/src/commands/session.rs:24-106`<br>`src-tauri/src/models/session.rs:1-71`<br>`src-tauri/src/db/mod.rs:188-202` | `<vault>\.notebox\session.json` (fallback `.noteflow\session.json`)<br>`<vault>\.notebox\.checklist_synced_v1` | `get_session_core` and `read_saved_theme_bg_color` check `.notebox` and `.noteflow` (omitting `.vellum\session.json`). `save_session_core` writes fixed `session.json.tmp` -> `fs::rename` without `File::sync_all()`, and redacts locked note tab contents via `redact_locked_tabs`. |
| **Frontend WebView2 State** | `src/app.html:21,33`<br>`src/lib/stores/appState.svelte.ts:939-954`<br>`SettingsModal.svelte:686` | `%LOCALAPPDATA%\com.notebox.app\EBWebView\` (`localStorage`: `notebox:theme`, `notebox:density`) | WebView2 uses Tauri default `%LOCALAPPDATA%\com.notebox.app\EBWebView` unless `WEBVIEW2_USER_DATA_FOLDER` is set prior to WebView2 creation. In portable launches today, `localStorage` leaks onto the host machine instead of `<exe_dir>\runtime-cache\`. Additionally, `SettingsModal.svelte:686` advises users to sync live vaults via OneDrive/Dropbox. |

---

## 3. Tauri Startup & Windows Environment Initialization Order (Area B)

Trace of startup execution from `src-tauri/src/main.rs` -> `src-tauri/src/lib.rs:228-355` and `src-tauri/tauri.conf.json:13-22`:

1. `main.rs` (`L2-5`, `windows_subsystem = "windows"`) invokes `notebox_lib::run()`.
2. `lib.rs::run()` calls `default_vault_path()` (`L229`) — zero error handling, no portable detection, no `config.json`.
3. Calls `read_saved_theme_bg_color(&vault_dir)` (`L230`).
4. Calls `Database::new(vault_dir).expect("Failed to initialize Notebox database")` (`L231`). Because `Cargo.toml` sets `panic = "abort"` (`L47`), **any permission error, read-only directory, missing drive, or corrupted SQLite DB aborts the process with zero UI dialog or recovery option**.
5. Builds `tauri::Builder::default()` (`L242`) with managed `AppState`, `CloseLifecycleState`, `StartupWindowState` and `tauri_plugin_opener`.
6. `.run(tauri::generate_context!())` creates the declarative `"main"` window from `tauri.conf.json:13-22` (`width: 1200`, `height: 800`, `decorations: false`, **`visible: false`**) and initializes the Windows WebView2 environment **before** `.setup()` executes.
7. `.setup()` (`L247-271`) sets WebView2 background color, spawns a `1500 ms` fail-safe window reveal timer, and spawns a `200 ms` deferred maintenance thread (`purge_old_trash()`, `sync_checklist_flags_if_needed()`).
8. Frontend `onMount()` (`src/routes/+page.svelte:295-318`) calls `bootstrap_app` -> shows window via `show_main_window` after 2 animation frames.

**Critical WebView2 Ordering Rule:**
- WebView2 reads `WEBVIEW2_USER_DATA_FOLDER` during window/environment creation inside `.run(...)`.
- Therefore, **portable detection (`<exe_dir>\portable.flag`), read-only/system-dir preflight for portable launches, and `WEBVIEW2_USER_DATA_FOLDER` assignment MUST run at the very start of `lib.rs::run()` before `tauri::Builder::default()` and before any background threads exist.**
- Because `Cargo.toml` uses Rust `edition = "2024"`, `std::env::set_var` is `unsafe` and is sound **only** while single-threaded at process entry before Tauri or helper threads spawn.

---

## 4. Existing Windows Packaging Audit (Area C)

Verified read-only without building installers:

- **`src-tauri/tauri.conf.json`:** `"productName": "Notebox"`, `"version": "0.1.0"`, `"identifier": "com.notebox.app"`, `"bundle": { "active": true, "targets": "all" }`. No `"windows"`, `"nsis"`, or `"wix"` overrides exist.
- **`src-tauri/Cargo.toml`:** `name = "notebox"`, `version = "0.1.0"`, `authors = ["you"]`, `edition = "2024"`, `rusqlite = 0.33 (bundled)`, `uuid = 1`, `chrono = 0.4`, `dirs = 6`, `base64 = 0.22`, `sha2 = 0.10`, `aes-gcm = 0.10`, `walkdir = 2`.
- **`package.json`:** `"build:app": "tauri build"`, no portable ZIP packaging script; `.github/` does not exist.
- **Generated NSIS (`src-tauri/target/release/nsis/x64/installer.nsi`, stale `2026-11-09`):**
  - Default `INSTALLMODE = "currentUser"` installs into **`$LOCALAPPDATA\Notebox`** (`L537`).
  - `Section Uninstall` (`L791-890`) removes `notebox.exe`, `uninstall.exe`, empty `$INSTDIR`, and shortcuts. If the user checks *"Delete the application data"* (`L449-481, 865-879`), NSIS deletes `$APPDATA\com.notebox.app` and `$LOCALAPPDATA\com.notebox.app` (`BUNDLEID`).
- **Generated WiX MSI (`src-tauri/target/release/wix/x64/main.wxs`, stale `2026-11-09`):**
  - `InstallScope="perMachine"` (`C:\Program Files\Notebox\`), shortcuts set `WorkingDirectory="INSTALLDIR"`. If Notebox falls back to a relative path (`"Notebox"`), MSI launches would attempt writing into read-only `Program Files`. `PrevInstallDirNoName` (`L61`) reads `HKCU\Software\notebox\Notebox` (shared with NSIS).

---

## 5. Validation of Prior Audit & Final Configuration-Location Decision (Area D)

Validating `docs/uiux/VAULT_STORAGE_AND_MIGRATION_AUDIT.md` against current source (`35f6aed`) and Stage 0–3 requirements confirms all runtime findings above remain accurate, with **two refinements required for Phase 3**:

### 5.1 Configuration Pointer Location Tradeoff (Windows 10/11)

| Candidate Location for `config.json` | NSIS `$INSTDIR` (`%LOCALAPPDATA%\Notebox\`) Safety | NSIS "Delete app data" (`com.notebox.app`) Safety | Windows AD Roaming Profile Behavior | Verdict |
|---|---|---|---|---|
| `%LOCALAPPDATA%\Notebox\config.json` *(Stage 1 prompt proposal)* | **UNSAFE** — Same directory as `notebox.exe` & `uninstall.exe`. Leaves `$INSTDIR` non-empty on uninstall (`RMDir "$INSTDIR"` fails) and violates clean binary/config separation. | Safe | Machine-local | **Reject** (conflicts with NSIS `$INSTDIR`) |
| `%APPDATA%\Notebox\config.json` *(Prior audit proposal)* | Safe | Safe | **Roams across PCs** — copies machine-local `vault_path` (`C:\Users\...\AppData\Local\NoteboxData\vault\` or `D:\`) & `.migration-journal.json` onto another workstation, causing false missing-vault errors. | **Defer / Not Recommended** |
| **`%LOCALAPPDATA%\NoteboxData\config.json`** *(Stage 0 recommendation)* | **100% Isolated** (sibling folder `NoteboxData`) | **100% Isolated** | **Machine-local** (stays paired with `%LOCALAPPDATA%\NoteboxData\vault\`), immune to OneDrive KFM, zero admin privileges required. *(Alternative `%LOCALAPPDATA%\NoteboxConfig\config.json` has identical safety properties if separate config root is preferred.)* | **RECOMMENDED** |

### 5.2 Dependency & Schema Decision

- **SQLite Schema:** **Zero schema migrations** required (`schema.rs` unchanged for Phase 3). Database snapshots use SQLite `3.48.0` (`rusqlite` bundled) `VACUUM INTO ?1` or `rusqlite::backup::Backup`.
- **Rust Dependencies:** **Zero new crates needed.** `sha2` (checksums), `walkdir` (safe symlink-free traversal with `.follow_links(false)`), `dirs` (Windows Known Folders), `serde`/`serde_json` (`config.json` + `.migration-journal.json`), and `rusqlite` are already present. Minimal Win32 API checks (`GetDiskFreeSpaceExW`, `GetFileAttributesW`, `CreateFileW` exclusive lock / lockfile, `MessageBoxW` for pre-WebView2 portable fatal errors) can use small self-contained `#[cfg(windows)] extern "system"` bindings directly against `kernel32.dll` / `user32.dll` (and `fs::OpenOptions` + `os::windows` attributes where sufficient), keeping `Cargo.lock` untouched.
