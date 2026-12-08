# Notebox Phase 3 — Path Resolution & Diagnostic State Specification (Stage 0)

**Baseline Commit:** `35f6aed11f8cb698618b3898c14102931cd63745` (`feature/ui-refined-package`)
**Status:** Stage 0 Specification — pending user approval before Stage 1 implementation.

---

## 1. Separated Four-Layer Storage Architecture

| Storage Layer | Installed Edition (NSIS / MSI) | Portable Edition (`<exe_dir>\portable.flag`) | Automated Test Override (`NOTEBOX_VAULT_DIR`) |
|---|---|---|---|
| **1. Application Binaries** | `%LOCALAPPDATA%\Notebox\` (NSIS `currentUser`) or `C:\Program Files\Notebox\` (MSI) | `<exe_dir>\` | Existing binary directory |
| **2. Application Configuration** | **`%LOCALAPPDATA%\NoteboxData\config.json`** *(Stage 0 recommendation)* | `<exe_dir>\portable.flag` *(marker only; never reads/writes installed `config.json`)* | None (**config-isolated**: never reads or mutates installed `config.json`) |
| **3. User Vault Data** (`.md`, `.notebox/notebox.db`, `.notebox/session.json`, `.assets/images/`) | **`%LOCALAPPDATA%\NoteboxData\vault\`** *(default)* or user-selected custom folder | `<exe_dir>\vault\` | Path supplied by `NOTEBOX_VAULT_DIR` |
| **4. WebView2 Runtime Cache** (`localStorage`, cache) | `%LOCALAPPDATA%\com.notebox.app\EBWebView\` *(default)* | **`<exe_dir>\runtime-cache\`** *(via `WEBVIEW2_USER_DATA_FOLDER` before WebView2 init)* | Honor caller `WEBVIEW2_USER_DATA_FOLDER` if set |

---

## 2. Authoritative 5-Tier Path Precedence Specification

Every startup resolves the active runtime mode and vault state **before** `tauri::Builder::default()` and **without** calling `Database::new(...).expect(...)` or silently seeding a replacement vault.

```mermaid
flowchart TD
    S(["Process Start: notebox_lib::run()"]) --> P{"<exe_dir>\\portable.flag exists?"}
    P -- Yes --> O1{"NOTEBOX_VAULT_DIR set AND\nNOTEBOX_ALLOW_PORTABLE_OVERRIDE=1?"}
    O1 -- Yes --> E["Tier 1: Test Override Mode\n(Config-Isolated, No Migration)"]
    O1 -- No --> PW{"Is <exe_dir> writable and NOT\nProgram Files / Windows?"}
    PW -- No --> PF["PRE-WINDOW ABORT\nNative error dialog + Exit(2)\n(Never fall back to installed or shared WebView2)"]
    PW -- Yes --> PM["Tier 2: Portable Mode\nWEBVIEW2_USER_DATA_FOLDER = <exe_dir>\\runtime-cache\nVault = <exe_dir>\\vault\\"]
    P -- No --> O2{"NOTEBOX_VAULT_DIR non-empty?"}
    O2 -- Yes --> E
    O2 -- No --> CFG{"<config_root>\\config.json exists?"}
    CFG -- Yes --> PARSE{"Valid JSON + schema_version=1\n+ non-empty vault_path?"}
    PARSE -- No --> REC["Vault Recovery UI\nState: InvalidConfiguration"]
    PARSE -- Yes --> JRN{".migration-journal.json\npending?"}
    JRN -- Yes --> RECJ["Recovery / Resume UI\nState: InterruptedMigration"]
    JRN -- No --> CHK["Tier 3: Probe Configured Vault\n(Drive -> Exists -> Access -> Writable -> DB Integrity)"]
    CFG -- No --> JRN0{".migration-journal.json\npending?"}
    JRN0 -- Yes --> RECJ
    JRN0 -- No --> LEG{"Legacy Documents vault exists?\n(%USERPROFILE%\\Documents\\Notebox / NoteFlow / Vellum\nor %USERPROFILE%\\Notebox)"}
    LEG -- Yes --> LM["Tier 4: Legacy Vault Detected\nOpen Safely / Offer Stage 2 Transactional Migration\n(Zero silent fs::rename!)"]
    LEG -- No --> FL["Tier 5: First-Launch Initialization\nCreate <localappdata>\\NoteboxData\\vault\\\nSeed Welcome note & write config.json atomically"]
```

### 2.1 Detailed Precedence Rules

1. **Tier 1 — Explicit Automated-Test Override (`NOTEBOX_VAULT_DIR`)**
   - When non-empty (trimmed), bypasses installed `config.json`, bypasses first-launch creation at `%LOCALAPPDATA%\NoteboxData\vault\`, and never triggers automatic legacy migration.
   - **Portable Isolation Guard:** If `<exe_dir>\portable.flag` exists, an ordinary launch with a stray user/system `NOTEBOX_VAULT_DIR` variable MUST **NOT** redirect a portable USB build into the local host vault. `NOTEBOX_VAULT_DIR` overrides portable mode **only** when `NOTEBOX_ALLOW_PORTABLE_OVERRIDE=1` is also explicitly set (for automated portable tests).

2. **Tier 2 — Portable Mode (`<exe_dir>\portable.flag`)**
   - Evaluated via `std::env::current_exe()` parent directory before creating any threads or Tauri runtime.
   - Verifies `<exe_dir>` is **not** under `%ProgramFiles%`, `%ProgramFiles(x86)%`, `%ProgramW6432%`, or `%SystemRoot%`, and passes a write probe in `<exe_dir>` (checking `runtime-cache\` creation/write capability and `vault\` parent writability).
   - If read-only or protected: displays a native Win32 `MessageBoxW` actionable error explaining why Portable Mode cannot run there and **exits non-zero immediately** — never falls back to `%LOCALAPPDATA%\NoteboxData\vault\`, `%USERPROFILE%\Documents\Notebox`, or shared WebView2 storage.
   - Programmatically sets `WEBVIEW2_USER_DATA_FOLDER` to `<exe_dir>\runtime-cache\` *before* `tauri::Builder::default()`.
   - **Removable Media Disconnection Handling:** If `<exe_dir>\vault\` becomes unreachable mid-session (`ERROR_NOT_READY`, `ERROR_DEV_NOT_EXIST`, `ERROR_BAD_NETPATH`, missing drive root), disk save/session commands return typed media-disconnected errors so frontend retains unsaved editor buffers in memory and displays a recovery prompt instead of crashing or creating a fallback local vault.

3. **Tier 3 — Installed Configuration Pointer (`%LOCALAPPDATA%\NoteboxData\config.json`)**
   - Minimal JSON control-plane file (`< 1 KB`):
     ```json
     {
       "schema_version": 1,
       "vault_path": "C:\\Users\\<User>\\AppData\\Local\\NoteboxData\\vault",
       "previous_vault_path": "C:\\Users\\<User>\\Documents\\Notebox",
       "previous_vault_archived_at": "2026-12-08T10:00:00Z",
       "last_verified_at": "2026-12-08T10:00:00Z"
     }
     ```
   - Never contains note bodies, titles, passwords, or keys. Written atomically (`config.<8hex>.tmp` -> `File::sync_all()` -> atomic `fs::rename`).
   - If `config.json` exists and fails validation or points to an unreachable/empty/corrupted vault -> Notebox starts into a **Vault Recovery UI** (`AppState` reports `VaultHealthStatus` with zero silent `seed_defaults()` replacement!).

4. **Tier 4 — Legacy Vault Discovery (`%USERPROFILE%\Documents\Notebox`)**
   - Applies ONLY in installed mode when `config.json` does **not** exist yet.
   - Detects existing `Documents\Notebox` (and read-only checks legacy `Documents\NoteFlow`, `Documents\Vellum`, `Home\Notebox`) **without performing blind `fs::rename`**.
   - Until migrated via Stage 2 (transactional copy + SHA-256 + SQLite verify -> `%LOCALAPPDATA%\NoteboxData\vault\`), `AppState` can either open the legacy vault safely or prompt Stage 2 migration without abandoning or corrupting user notes.

5. **Tier 5 — First-Launch Initialization**
   - Applies ONLY when no `config.json`, no `.migration-journal.json`, and no legacy vault exist.
   - Creates `%LOCALAPPDATA%\NoteboxData\vault\`, initializes `notebox.db` + `seed_defaults()`, and atomically writes `%LOCALAPPDATA%\NoteboxData\config.json`.

---

## 3. Eight Required Diagnostic Conditions (Distinct & Non-Conflated)

The storage resolver (`probe_vault_health()`) MUST evaluate and surface each condition independently — **never collapsing them into generic startup failure or empty initialization**:

| # | Condition Variant | Exact Detection Criteria | Safe Allowed Behavior | Strictly Forbidden Behavior |
|---|---|---|---|---|
| 1 | **`InvalidConfiguration`** | `config.json` exists but fails `fs::read`, fails JSON parse, has unknown `schema_version`, or has empty/non-absolute/malformed `vault_path`. | Enter Vault Recovery UI; show corrupt config path & error; allow user to browse/re-link existing vault or reset pointer safely (keeping backup `.corrupt`). | Overwriting `config.json` silently; creating an empty vault; launching with `Documents\Notebox` behind user's back. |
| 2 | **`InterruptedMigration`** | `%LOCALAPPDATA%\NoteboxData\.migration-journal.json` exists in non-terminal state, or orphan `.nb-mig-*` staging folder detected from prior crash. | Clean up unpromoted `.nb-mig-*` staging if journal state `< committed`; keep original source vault intact; surface Resume / Retry / Dismiss Migration UI. | Launching into half-copied staging vault or deleting source vault. |
| 3 | **`UnavailableDrive`** | Windows volume root (e.g. `E:\`, `\\server\share`) does not exist or returns `ERROR_NOT_READY` (`21`), `ERROR_PATH_NOT_FOUND` (`3`), `ERROR_BAD_UNIT` (`20`), `ERROR_BAD_NETPATH` (`53`). | Enter Vault Recovery UI identifying missing drive/network path; allow reconnect retry or choosing another vault. | Creating a local folder impersonating missing path or resetting `config.json`. |
| 4 | **`MissingVault`** | Drive root exists and is accessible, yet configured `vault_path` folder (or required `.notebox` structure on an already-configured pointer) does not exist. | Enter Vault Recovery UI showing exact missing path; let user restore from backup/location (`Documents\Notebox`), browse moved folder, or explicitly initialize new vault. | Silently `create_dir_all` + `seed_defaults()` into an empty replacement vault! |
| 5 | **`PermissionDenied`** | Accessing config, vault folder, or DB returns `io::ErrorKind::PermissionDenied` (NTFS ACL / Defender Controlled Folder Access). | Pre-window dialog if portable; Vault Recovery UI if installed, showing path + ACL/CFA guidance (`Grant access` or move to `%LOCALAPPDATA%\NoteboxData\vault\`). | Crashing via `.expect()` (`panic = "abort"`) or silently creating an alternate folder. |
| 6 | **`ReadOnlyDirectory`** | Read probe succeeds, but atomic probe write `.nb-write-probe-<8hex>` fails with read-only media/directory/attribute error (`ERROR_WRITE_PROTECT` `19`, `ERROR_ACCESS_DENIED`). | **Portable:** hard stop with pre-WebView2 native dialog + non-zero exit.<br>**Installed:** actionable read-only error blocking writes or offering recovery location. | Opening read-only folder and losing user edits silently, or falling back to local disk in Portable mode. |
| 7 | **`EmptyVault`** | Configured `vault_path` exists and is writable, **but** contains `0` `.md` files and no `.notebox\notebox.db` (or `notes` count == `0` when `config.json` records prior `last_verified_at`). | Distinguish intentional **Tier 5 fresh launch** vs configured non-empty vault suddenly empty -> warn user instead of auto-overwriting with `Welcome to Notebox.md`. | Overwriting an accidentally cleared folder with fresh default seed data silently. |
| 8 | **`CorruptedDatabase`** | `.notebox\notebox.db` exists but fails SQLite open, lacks core tables (`notes`, `folders`, `notes_fts`), or fails `PRAGMA quick_check` / `integrity_check`. | Enter Vault Recovery UI protecting `.md` files on disk; offer read-only `.md` inspection / backup copy before any repair/rebuild action. | Silently deleting `notebox.db` or silently running `DROP TABLE`. |
