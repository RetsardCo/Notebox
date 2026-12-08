# Notebox Phase 4.0 — Windows Distribution Architecture

**Branch:** `feature/ui-refined-package`
**Accepted Phase 3 Baseline Commit:** `bb87e911dd12e0f8a7d24118e24d5b859ccf3d69`
**Target Platform:** Windows 10 (1809+) / Windows 11 x64
**Stack:** Tauri 2 (`2.12.5`), Rust (`1.99.1`), Svelte 5 (`5.56.3`), TypeScript (`~6.0.3`), SQLite (`rusqlite 0.33.0` bundled), Tiptap (`3.32.2`)
**Scope:** Stage 4.0 read-only audit & architecture specification. Zero packaging artifacts, installers, ZIPs, or code changes produced in this stage.

---

## 1. Provenance Legend

Every statement, finding, and design decision in Phase 4 documentation is tagged with its exact verification source:

- `[Verified: Repository]` — Directly observed in inspected repository files (`tauri.conf.json`, `Cargo.toml`, `Cargo.lock`, `package.json`, `build.rs`, `src-tauri/src/`, generated `installer.nsi` / `main.wxs`, `src-tauri/icons/`, or PE32+ inspection of `notebox.exe`).
- `[Supported: Official Docs]` — Grounded in installed Tauri `tauri-utils 2.10.2` configuration schemas, generated `wry 0.57.1` / NSIS 3.13 / WiX 3.14 templates inspected locally, or documented Windows / Microsoft WebView2 behavior.
- `[Proposed Design]` — Architectural recommendation proposed for Phase 4.1 implementation.
- `[Decision Required]` — Open policy or commercial/UX choice requiring explicit user approval prior to Phase 4.1 implementation.

---

## 2. Executive Summary & Existing Repository Audit

### 2.1 Audited Toolchain & Runtime Baseline `[Verified: Repository]`

| Component | Verified Value / Version | Evidence Source |
|---|---|---|
| Tauri CLI / Core / Build / Utils | `tauri-cli 2.12.4`, `tauri 2.12.5`, `tauri-build 2.7.4`, `tauri-utils 2.10.2` | `npx tauri --version`, `src-tauri/Cargo.lock` |
| WebView / Windowing / WinRes | `wry 0.57.1`, `tao 0.37.2`, `webview2-com 0.39.1`, `tauri-winres 0.3.7` | `src-tauri/Cargo.lock` |
| SQLite Engine | `rusqlite 0.33.0` (`features = ["bundled"]`, `libsqlite3-sys 0.31.0`) | `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` |
| Rust & Node Toolchain | `rustc 1.99.1`, `cargo 1.99.1`, `node v26.13.0`, `npm 11.20.0` | Local CLI inspection |
| Tauri Bundler Cache | `NSIS`, `NSIS-3.13`, `NSIS-plugins`, `WixTools314` | `%LOCALAPPDATA%\tauri` (`makensis`, `wix`, `signtool`, `7z` not on global `PATH`) |
| Build & Release Scripts | `package.json` `"build:app": "tauri build"`, `src-tauri/build.rs` (`tauri_build::build()`) | `package.json`, `src-tauri/build.rs` (no `.github/` CI workflows; `scripts/` has UI screenshot scripts only) |

### 2.2 Packaging Configuration, Assets & Conflicts Found `[Verified: Repository]`

| Area | Current State in Repository | Gap / Potential Conflict Identified | Provenance |
|---|---|---|---|
| `src-tauri/tauri.conf.json` Core Identity | `productName = "Notebox"`, `version = "0.1.0"`, `identifier = "com.notebox.app"`, `bundle.active = true`, `bundle.targets = "all"` | `bundle.publisher`, `bundle.copyright`, `bundle.homepage`, `bundle.licenseFile`, `bundle.shortDescription`, `bundle.longDescription`, `bundle.category` are all unset. `bundle.targets = "all"` builds both NSIS and WiX MSI unconditionally on Windows. | `[Verified: Repository]` |
| `src-tauri/tauri.conf.json` Windows Block | **Absent** (`bundle.windows` not configured) | Defaults to `installMode = "currentUser"` (NSIS), `webviewInstallMode = "downloadBootstrapper"`, `allowDowngrades = true`, `minimumWebview2Version = null`, `bundleVCRuntime = false`, `wix.upgradeCode = null` (auto UUIDv5), no signing config. | `[Verified: Repository]`, `[Supported: Official Docs]` |
| `src-tauri/Cargo.toml` Package & Lib | `name = "notebox"`, `version = "0.1.0"`, `authors = ["you"]`, `edition = "2024"`, `[lib] crate-type = ["staticlib", "cdylib", "rlib"]` | `authors = ["you"]` is a default scaffold placeholder. `cdylib` emits `notebox_lib.dll` into `target/release/`, which WiX later harvests into the MSI even though `notebox.exe` statically links `notebox_lib`. | `[Verified: Repository]` |
| Release Binary Metadata | PE32+ x64 (`7,707,136` B); `CompanyName = "notebox"` (auto-derived from `com.notebox.app`), `LegalCopyright = ""`, `OriginalFilename = ""`, `FileVersion = "0.1.0"` | `CompanyName` shows lowercase `"notebox"` instead of publisher name; `LegalCopyright` is blank despite `LICENSE` declaring `Copyright (c) 2026 Notebox Contributors`. | `[Verified: Repository]` |
| Icons & Installer Bitmaps | `src-tauri/icons/` contains `icon.ico` (68,436 B; 6 layers at 32bpp: 16, 24, 32, 48, 64, 256 px), `icon.png` (512x512), `32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png` (256x256), `icon.icns`, Store `Square*.png`, `android/`, `ios/`. | Application `.ico` is complete for Windows Explorer/Taskbar/Start Menu. Custom NSIS `headerImage` (150x57 BMP), `sidebarImage` (164x314 BMP), and explicit `installerIcon`/`uninstallerIcon` are unset (NSIS uses generic MUI icons/banners). | `[Verified: Repository]`, `[Supported: Official Docs]` |
| Stale Target Artifacts & WiX DLL Leak | `src-tauri/target/release/bundle/` still holds old `NoteFlow_0.1.0_*` and `Vellum Notes_0.1.0_*` installers alongside `Notebox_0.1.0_*`. `wix/x64/main.wxs:119` bundles **both** `notebox_lib.dll` and stale `noteflow_lib.dll`. | Building from a dirty `target/release/` leaks historical build artifacts into WiX MSI (`Notebox_0.1.0_x64_en-US.msi` grew to 5.65 MB vs NSIS 3.02 MB). Reproducible release builds must use an isolated clean `CARGO_TARGET_DIR` and narrow `crate-type`. | `[Verified: Repository]` |
| Missing WebView2 Runtime Handling | `main.rs:2` sets `#![windows_subsystem = "windows"]`; `Cargo.toml:47` sets `panic = "abort"`; `lib.rs:369-370` calls `.run(...).expect(...)`; `wry 0.57.1` returns `Err(WebView2Error)` without showing UI. | If WebView2 Runtime is absent (especially on Portable ZIP launches where no installer ran), `notebox.exe` terminates silently with zero visible diagnostic. | `[Verified: Repository]` |
| Generated NSIS vs WiX Behavior | Inspecting `src-tauri/target/release/nsis/x64/installer.nsi` and `wix/x64/main.wxs` shows defaults for shortcuts, Restart Manager, uninstall registry, and `"Delete the application data"`. | `allowDowngrades = true` permits silent/automated downgrades by default; WiX invokes hidden `powershell.exe` + `Invoke-WebRequest` (`main.wxs:200`) which triggers AV/EDR alerts and fails behind proxies/offline. | `[Verified: Repository]` |

---

## 3. Installed Distribution Architecture

### 3.1 Installer Technology Choice: NSIS Primary vs WiX MSI Feasibility

| Dimension | NSIS (`currentUser` Default) | WiX Toolset (`main.wxs` / MSI) | Evaluation |
|---|---|---|---|
| **Install Scope & Privileges** | `INSTALLMODE = "currentUser"`, `RequestExecutionLevel user` -> `%LOCALAPPDATA%\Notebox\` (`installer.nsi:40,104,537`). Zero UAC prompt for standard users. | `InstallScope="perMachine"` -> `ProgramFiles64Folder\Notebox` (`main.wxs:28,101`). Requires Administrator UAC elevation for install, upgrade, and uninstall. | `[Verified: Repository]` |
| **Alignment with Phase 3 Storage** | Installs binaries into `%LOCALAPPDATA%\Notebox\`, cleanly separated from `%LOCALAPPDATA%\NoteboxData\{config.json,vault\}` and `%LOCALAPPDATA%\com.notebox.app\EBWebView\`. Phase 3.1 `portable.rs:78` already blocks `%LOCALAPPDATA%\Notebox\` from activating Portable Mode. | Installs into `Program Files\Notebox\`, also blocked by `portable.rs:69-75`. However, per-machine installs share one binary across multiple Windows accounts while `NoteboxData` remains per-user. | `[Verified: Repository]` |
| **WebView2 Handling** | Native `NSISdl` (or embedded offline installer / bootstrapper) + registry detection across `HKLM\WOW6432Node`, `HKLM`, and `HKCU`. No PowerShell spawning. | Spawns hidden `powershell.exe Invoke-WebRequest` (`main.wxs:200`), frequently flagged by Windows Defender / EDR or blocked by PowerShell execution policy. | `[Verified: Repository]` |
| **DLL / Artifact Hygiene** | `installer.nsi:682-688` copies `MAINBINARYSRCPATH` (`notebox.exe`) explicitly; does not harvest stray DLLs unless declared in `resources`. | Auto-harvested `notebox_lib.dll` and stale `noteflow_lib.dll` (`main.wxs:119`). | `[Verified: Repository]` |
| **Downgrade Protection & UX** | Supports `allowDowngrades: false`, Restart Manager exact-path check (`CheckIfAppIsRunning`), opt-in desktop shortcut, optional branding bitmaps, custom NSIS hooks. | Enterprise GPO/Intune MSI deployment value only if enterprise IT requires `.msi`. WiX `UpgradeCode` must be pinned explicitly in `tauri.conf.json` so upgrades never create duplicate Add/Remove entries. | `[Supported: Official Docs]`, `[Proposed Design]` |

**Recommendation (`[Proposed Design]`):**
- **Primary Installer:** Ship **NSIS x64 setup** (`installer.nsi`, `installMode: "currentUser"`) as the single default installed distribution for consumer Windows 10/11 desktops.
- **MSI Feasibility (`[Decision Required]`):** Defer WiX `.msi` unless enterprise/Intune per-machine deployment is an explicit Phase 4 goal. If `.msi` is kept as secondary output, pin `bundle.windows.wix.upgradeCode = "137591d8-6ce5-559b-a575-92bff425e78c"` (matching the generated UUIDv5 already emitted in `main.wxs:18`), pin `version`, and clean `crate-type` so no redundant DLLs are shipped. Setting `bundle.targets = ["nsis"]` avoids shipping two conflicting installers with incompatible per-user vs per-machine defaults.

### 3.2 Installation Directory, Permissions & Filename Consistency

- **Installed Location (`[Verified: Repository]`):** `%LOCALAPPDATA%\Notebox\notebox.exe` and `%LOCALAPPDATA%\Notebox\uninstall.exe` (user-writable under standard Windows account; zero UAC prompts; protected against accidental Portable Mode via `portable.rs:78`).
- **Binary Filename Consistency (`[Verified: Repository]` / `[Proposed Design]`):** Tauri currently emits lowercase `notebox.exe` (`Cargo.toml:2` `name = "notebox"`), while Shortcuts and `ProductName` show `"Notebox"`. If `"Notebox.exe"` (capitalized) is desired in Explorer/Task Manager and the Portable ZIP, `bundle.mainBinaryName` cannot be assumed blindly without verifying Tauri's `nsis` template rename behavior (`installer.nsi:706-710` explicitly handles `OldMainBinaryName` migration during upgrades!).
  - **Safe Choice (`[Proposed Design]`):** Either keep `notebox.exe` internally (consistent with NSIS/WiX targets, zero `OldMainBinaryName` churn) OR test setting `"mainBinaryName": "Notebox"` in Phase 4.1 with explicit upgrade verification from `0.1.0` (`notebox.exe` -> `Notebox.exe`) `[Decision Required]`.

### 3.3 Shortcuts Policy (`Start Menu` & `Desktop`)

- **Start Menu Shortcut (`[Verified: Repository]`):**
  - Default `startMenuFolder = ""` writes `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Notebox.lnk` targeting `$INSTDIR\notebox.exe`, tagged with `System.AppUserModel.ID = "com.notebox.app"` (`installer.nsi:945-948`, `utils.nsh:78-102`).
  - Updating skips recreating deleted shortcuts during `/UPDATE` (`installer.nsi:935`), respecting user customization.
- **Desktop Shortcut (`[Verified: Repository]` / `[Proposed Design]`):**
  - Interactive NSIS Finish page presents an opt-in `"Create desktop shortcut"` checkbox (`MUI_FINISHPAGE_SHOWREADME`, `installer.nsi:430-432`). Silent (`/S`) and Passive (`/P`) installs create the desktop shortcut unless `/NS` is passed (`installer.nsi:743-746`).
  - Keep this behavior intact: opt-in interactive creation, automatic cleanup on uninstall when `IsShortcutTarget` matches `$INSTDIR\notebox.exe` (`installer.nsi:838-843`). Notice `IsShortcutTarget` guarantees uninstalling Installed Notebox **never** deletes a user-created Desktop shortcut pointing to a Portable copy!

### 3.4 Upgrade, Reinstall, Downgrade & Uninstall Policy

1. **Upgrades (`[Verified: Repository]` / `[Proposed Design]`):**
   - `RestorePreviousInstallLocation` reads `HKCU\Software\<publisher>\Notebox` (`installer.nsi:892-896`) so custom `$INSTDIR` paths (including paths with spaces/non-ASCII characters) are preserved across upgrades.
   - `CheckIfAppIsRunning` (`utils.nsh:24-75`) registers ONLY `$INSTDIR\notebox.exe` with Windows Restart Manager (`RmRegisterResources`), prompting to close/kill the installed process before replacing binaries — **never** terminating a Portable Notebox process running from another folder.
2. **Downgrades (`[Proposed Design]`):**
   - Set `bundle.windows.allowDowngrades = false` (`tauri.conf.json`). Leaving the default `true` permits older installers in `/P`, `/S`, or `/UPDATE` mode to silently overwrite newer binaries over a potentially newer vault/session format. With `false`, silent/passive/update downgrades abort cleanly (`installer.nsi:550-578`), and interactive downgrades require explicit uninstall-first choice.
3. **Uninstallation (`[Verified: Repository]`):**
   - `Section Uninstall` (`installer.nsi:791-890`) removes ONLY `$INSTDIR\notebox.exe`, `$INSTDIR\uninstall.exe`, empty `$INSTDIR` (`RMDir` non-recursive), matching Start Menu/Desktop shortcuts, Jump List destinations (`DeleteAppUserModelId`), `HKCU\...\Uninstall\Notebox`, and autostart `Run` entry.
   - Checking `"Delete the application data"` executes `RmDir /r "$APPDATA\com.notebox.app"` and `RmDir /r "$LOCALAPPDATA\com.notebox.app"` (`installer.nsi:877-878`). Because Phase 3 separated all user vaults and config into **`%LOCALAPPDATA%\NoteboxData\`** (and legacy **`%USERPROFILE%\Documents\Notebox\`**), **zero user notes, locked notes, attachments, or vault configs are deleted during uninstall — even if `"Delete the application data"` is checked.**

---

## 4. Portable Distribution Architecture

### 4.1 Archive Layout & Minimal Footprint

```text
Notebox-<version>-win-x64-portable\
├── notebox.exe          (or Notebox.exe if mainBinaryName decision approved; ~7.7 MB single self-contained PE32+ x64)
├── portable.flag        (0-byte or UTF-8 marker file activating Tier 2 Portable Mode)
└── README-PORTABLE.txt  (concise extraction, backup, relocation, and read-only media instructions)

Created automatically at runtime inside <exe_dir> (NOT inside the ZIP):
├── vault\               (.notebox\notebox.db, session.json, *.md, .assets\images\, .vault.lock)
└── runtime-cache\       (isolated WEBVIEW2_USER_DATA_FOLDER + .vault-initialized marker)
```

- **Zero External DLLs Required (`[Verified: Repository]`):** PE import inspection proves `notebox.exe` embeds `WebView2Loader` statically (`webview2-com 0.39.1`), bundles `sqlite3` statically (`rusqlite 0.33.0`), and links Windows 10/11 OS DLLs + UCRT only. No `.dll` files, Visual C++ Redistributables, or manifest sidecars need to accompany `notebox.exe` inside the ZIP.

### 4.2 Validation of Stage 3 Portable Isolation (`[Verified: Repository]`)

Inspected `src-tauri/src/vault/portable.rs` and `src-tauri/src/lib.rs:235-237`:

| Requirement | Verified Mechanism in Codebase | Status |
|---|---|---|
| Marker activation before WebView2/Tauri | `bootstrap_portable_for_process()` (`lib.rs:235`) executes at top of `run()`, prior to `open_startup_vault()` and `tauri::Builder::default()`. | `[Verified: Repository]` |
| Vault path = `<exe_dir>\vault\` | `portable.rs:182` sets `vault_path = exe_dir.join("vault")`. | `[Verified: Repository]` |
| WebView2 profile = `<exe_dir>\runtime-cache\` | `portable.rs:267` sets `WEBVIEW2_USER_DATA_FOLDER` to `<exe_dir>\runtime-cache\` before WebView2 COM initialization. | `[Verified: Repository]` |
| Zero installed-config dependency | `detect_and_prepare_portable()` (`portable.rs:141-249`) returns `PortableLayout` cleanly and resolver Tier 2 skips reading/writing `%LOCALAPPDATA%\NoteboxData\config.json`. | `[Verified: Repository]` |
| No silent fallback to installed storage | Read-only folders, unavailable drives, or forbidden directories (`%LOCALAPPDATA%\Notebox`, `Program Files`, `Windows`, `com.notebox.app`) trigger `PortableBootstrapOutcome::Blocked`, show native `MessageBoxW` (`win32.rs:268`), and call `std::process::exit(2)` (`portable.rs:271-280`). | `[Verified: Repository]` |
| Stray `NOTEBOX_VAULT_DIR` protection | `NOTEBOX_VAULT_DIR` cannot hijack Portable Mode unless `NOTEBOX_ALLOW_PORTABLE_OVERRIDE=1` is also set (`portable.rs:47-50,152-157`). | `[Verified: Repository]` |
| Path-boundary safety | `is_forbidden_portable_dir_with_roots` uses canonical + lexical ancestor matching (`portable.rs:64-91`), rejecting `%LOCALAPPDATA%\Notebox` and descendants while allowing `%LOCALAPPDATA%\NoteboxBackup`. | `[Verified: Repository]` |

### 4.3 Portable User Lifecycle Guide (for `README-PORTABLE.txt` & Release Docs) `[Proposed Design]`

1. **Extract (Critical):** Users MUST extract the entire ZIP archive to a writable folder (e.g., `D:\Apps\Notebox\` or USB flash drive `E:\Notebox\`). Double-clicking `notebox.exe` inside Windows Explorer's virtual ZIP preview extracts only the single EXE to a read-only/transient temp folder without `portable.flag`, which would unintentionally launch in Installed Mode or hit temp-folder issues. Include explicit instructions in `README-PORTABLE.txt` and Release Notes.
2. **Launch:** Run `notebox.exe` directly from the extracted folder. Wait for `vault\` and `runtime-cache\` to appear automatically next to `portable.flag`. (Prerequisite: Microsoft Edge WebView2 Runtime must be present on the host Windows PC — see Section 5.)
3. **Back Up:** Close Notebox cleanly (wait for process exit so SQLite WAL is checkpointed via `confirm_window_close` / `checkpoint_wal_truncate` at `lib.rs:220-222`), then copy `<exe_dir>\vault\` (or the entire portable folder).
4. **Move / Relocate:** Close Notebox cleanly, move or copy the entire extracted folder (preserving `notebox.exe`, `portable.flag`, and `vault\`; `runtime-cache\` may be copied or omitted and regenerated safely) to any writable path or USB drive, then launch `notebox.exe`. No absolute vault path is stored inside `portable.flag`.
5. **Upgrade Portable Edition Safely:** Close Notebox cleanly, back up `vault\`, extract the new ZIP over `<exe_dir>` replacing ONLY `notebox.exe` (and `README-PORTABLE.txt`), while **keeping `portable.flag` and `vault\` untouched**.
6. **Remove:** Close Notebox cleanly and delete the portable folder. No registry entries, Start Menu shortcuts, or `%LOCALAPPDATA%\NoteboxData\` files were created by Portable Mode.

---

## 5. WebView2 & Native Runtime Dependency Analysis

### 5.1 Verified Native Dependencies vs Assumptions `[Verified: Repository]`

Inspection of the release PE32+ binary (`%TEMP%\notebox-phase21-target\release\notebox.exe`) confirms:

- **Linked Import DLLs (`28` total, `0` delay-loaded):**
  `ADVAPI32.dll`, `KERNEL32.dll`, `USER32.dll`, `GDI32.dll`, `OLE32.dll`, `OLEAUT32.dll`, `SHELL32.dll`, `SHLWAPI.dll`, `COMBASE.dll`, `COMCTL32.dll`, `DWMAPI.dll`, `IMM32.dll`, `BCRYPT.dll`, `BCRYPTPRIMITIVES.dll`, `NTDLL.dll`, `api-ms-win-core-synch-l1-2-0.dll`, `api-ms-win-core-winrt-error-l1-1-0.dll`, plus 11 Windows Universal CRT API sets (`api-ms-win-crt-*-l1-1-0.dll`).
- **Confirmed NOT Required Externally:**
  - **Microsoft Visual C++ Redistributable (`vcruntime140.dll`, `msvcp140.dll`):** **NOT required** (`VCRUNTIME` and `MSVCP` absent from PE imports; Rust toolchain linked UCRT/static CRT cleanly). No need to enable `bundleVCRuntime: true`.
  - **External `sqlite3.dll`:** **NOT required** (`rusqlite` `bundled` feature statically compiles SQLite into `notebox.exe`).
  - **External `WebView2Loader.dll`:** **NOT required** (statically linked via `webview2-com` / `wry 0.57.1`).
- **Sole External Runtime Prerequisite:** **Microsoft Edge WebView2 Evergreen Runtime (x64)**.

### 5.2 Supported Windows Versions & Built-In Availability `[Supported: Official Docs]`

- **Supported Baseline (`[Proposed Design]` / `[Supported: Official Docs]`):** **Windows 10 (version 1809+, x64) and Windows 11 (x64)**.
  - Note: PE header reports OS/Subsystem `6.0`, and Universal CRT (`api-ms-win-crt-*`) ships inbox on Windows 10/11, while older Windows 7/8/8.1 require KB updates and lost WebView2 Evergreen updates after Edge 109 (`[Supported: Official Docs]`). Windows 11 ships WebView2 Evergreen pre-installed; most updated Windows 10 machines also have WebView2 installed under `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` (observed `pv=158.0.4370.61` on this host `[Verified: Repository]`), though stripped/enterprise/clean Windows 10 LTSC images may lack it.

### 5.3 Sufficiency of Tauri's Existing WebView2 Detection `[Verified: Repository]`

1. **Installer-Time (NSIS):** **Sufficient for online installs, INSUFFICIENT for offline installs.**
   - `installer.nsi:581-609` checks `HKLM\...\WOW6432Node\...\EdgeUpdate`, `HKLM\...\EdgeUpdate`, and `HKCU\...\EdgeUpdate` (`pv` value).
   - Because `webviewInstallMode` defaults to `downloadBootstrapper`, offline machines lacking WebView2 fail at `NSISdl::download` (`"Error: Downloading WebView2 Failed"` -> Abort).
2. **Runtime (Both Installed & Portable):** **INSUFFICIENT today (`[Verified: Repository]` Defect Found).**
   - If a user launches Portable `notebox.exe` on a clean Windows 10 VM without WebView2 (or uninstalls WebView2 later on an installed machine), `wry::webview2::InnerWebView::new` fails `GetAvailableCoreWebView2BrowserVersionString` / `CreateCoreWebView2EnvironmentWithOptions` (`wry-0.57.1/src/webview2/mod.rs:357-377,2023`) and bubbles `tauri::Error` to `lib.rs:369-370`:
     `.run(tauri::generate_context!()).expect("error while running tauri application");`
   - Because `main.rs:2` specifies `#![windows_subsystem = "windows"]` and `Cargo.toml:47` specifies `panic = "abort"`, **the process silently aborts with zero dialog or stderr visibility.**

**Mandatory Phase 4.1 Fix (`[Proposed Design]`):**
- Check `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}\pv` and `HKCU\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}\pv` (or EdgeWebView2 loader probe) **and** catch `Err(err)` from `tauri::Builder::default().run(...)` instead of `.expect(...)`, calling `crate::vault::win32::show_native_error_dialog` (`MessageBoxW`) with an actionable message naming the missing **Microsoft Edge WebView2 Runtime (x64)** and Microsoft's official download URL (`https://developer.microsoft.com/en-us/microsoft-edge/webview2/`), then exiting non-zero cleanly.

### 5.4 `webviewInstallMode` Trade-Off Matrix `[Supported: Official Docs]`

| Mode (`bundle.windows.webviewInstallMode`) | Installer Size Impact | Internet Required if WebView2 Missing? | Offline Machine Behavior (No WebView2) | Recommendation |
|---|---|---|---|---|
| `downloadBootstrapper` *(current default)* | `+0 MB` (~3 MB total NSIS) | **Yes** (downloads ~1.8 MB bootstrapper -> fetches full runtime) | Fails download cleanly with NSIS error | **Recommended primary NSIS mode** (`[Proposed Design]`) for GitHub downloads when WebView2 is standard on Win 10/11 |
| `embedBootstrapper` | `+~1.8 MB` (~4.8 MB) | **Yes** (still requires internet to fetch runtime) | Bootstrapper starts, then fails offline | Low value on Win 10/11 (mainly helped Win 7 TLS 1.2) |
| `offlineInstaller` | `+~127-160 MB` (~130-165 MB) | **No** (installs Evergreen system runtime offline) | **Succeeds 100% offline** | Offer only as optional offline bundle or document Microsoft Standalone Link `[Decision Required]` |
| `fixedRuntime` | `+~180+ MB` (plus unpatched Chromium) | No | Works offline, **no security patches** | **Rejected** — bloats binary & freezes browser security fixes |
| `skip` | `+0 MB` | No (installer ignores WebView2) | Install succeeds, app fails at launch | **Unsafe without pre-launch dialog** |

---

## 6. Release, Versioning, Code-Signing & Update Strategy

### 6.1 Versioning Policy `[Proposed Design]`

- Adopt **Semantic Versioning (`MAJOR.MINOR.PATCH`)** synchronized identically across:
  1. `src-tauri/tauri.conf.json` -> `version`
  2. `src-tauri/Cargo.toml` -> `[package].version`
  3. `package.json` -> `version`
  - (`tauri-utils` maps `0.1.0` -> Windows `VIProductVersion "0.1.0.0"` automatically `[Verified: Repository]`.)
- Increment rules:
  - `PATCH` (`0.1.x`): packaging hardening, bug fixes, zero breaking vault/DB schema changes.
  - `MINOR` (`0.x.0`): backward-compatible features or additive vault schema changes.
  - `MAJOR` (`x.0.0`): breaking changes or major milestones.

### 6.2 Release Artifact Naming & GitHub Releases Structure `[Proposed Design]`

Consistent, self-describing, whitespace-free release filenames:

| Artifact | Proposed Filename | Purpose |
|---|---|---|
| Primary Installer | `Notebox-<version>-win-x64-setup.exe` | Standard Windows 10/11 x64 NSIS user installer (`currentUser`) |
| Portable Package | `Notebox-<version>-win-x64-portable.zip` | Extract-and-run ZIP containing `notebox.exe` (or `Notebox.exe`), `portable.flag`, `README-PORTABLE.txt` |
| Optional Enterprise MSI *(if enabled)* | `Notebox-<version>-win-x64.msi` | Per-machine Windows Installer (only if MSI decision approved) |
| Optional Offline Setup *(if enabled)* | `Notebox-<version>-win-x64-offline-setup.exe` | NSIS bundle embedding WebView2 Evergreen Standalone x64 |
| Checksums | `SHA256SUMS.txt` | Canonical UTF-8 (LF) `<lowercase-sha256>  <filename>` manifest verified via `certutil -hashfile` / `Get-FileHash` |

**Note on Tauri Default Output Names (`[Verified: Repository]`):** `tauri build` emits `Notebox_<version>_x64-setup.exe` and `Notebox_<version>_x64_en-US.msi` into `<target>/release/bundle/`. The Phase 4.1 release packaging script copies and renames outputs deterministically into `dist/release/<version>/` (gitignored) and generates `SHA256SUMS.txt`.

### 6.3 Reproducibility & Build Hygiene `[Proposed Design]`

- **Isolated Clean Target (`[Verified: Repository]`):** The stale DLL leak (`noteflow_lib.dll`, `NoteFlow_0.1.0_*`, `Vellum Notes_0.1.0_*`) proves release builds must NEVER reuse an uncleaned developer `src-tauri/target/`. Release scripts must build against a dedicated fresh `CARGO_TARGET_DIR` (or execute `cargo clean` + clean `npm ci && npm run build`) from a committed Git tag/HEAD with clean `git status`.
- **Single-Crate Release Binary:** Switching `[lib] crate-type = ["rlib"]` in `Cargo.toml` eliminates unnecessary `notebox_lib.dll` and `.lib` build output on Windows desktop `[Proposed Design]`.

### 6.4 Code-Signing Strategy & SmartScreen Reality `[Supported: Official Docs]` / `[Decision Required]`

Tauri natively supports Authenticode signing on **every** PE output (`notebox.exe`, `uninstall.exe` via `UNINSTALLERSIGNCOMMAND`, `Notebox-*-setup.exe`, `.msi`) using `bundle.windows.certificateThumbprint` + `digestAlgorithm = "sha256"` + `timestampUrl` (`tsp = true` for RFC 3161) or a custom `signCommand` (`tauri-utils-2.10.2/src/config.rs`).

| Signing Tier | Mechanism | SmartScreen UX | Approximate Cost / Requirement | Decision Fit |
|---|---|---|---|---|
| **A. Unsigned** | No `signtool` / cert | Windows Defender SmartScreen triggers *"Windows protected your PC"* on downloaded `.exe` / `.zip` (`More info -> Run anyway`). `Publisher: Unknown`. | `$0`; relies on `SHA256SUMS.txt` + GitHub Release notes guidance. | Viable for early private/alpha testing if documented `[Decision Required]` |
| **B. Azure Trusted Signing / Cloud HSM EV/OV** | `signCommand` + Trusted Signing / hardware token (`signtool` or `AzureSignTool`) | Builds SmartScreen reputation rapidly (Trusted Signing / EV minimizes or removes warnings). Verifiable publisher identity. | Paid (~$9.99/mo Azure Trusted Signing for eligible US/CA entities or OV/EV HSM ~$100-$400/yr); SignPath.io offers free open-source tier after project vetting. | **Recommended for public distribution** `[Decision Required]` |

**Non-Negotiable Rule (`[Proposed Design]`):** If signing is enabled later, BOTH `notebox.exe` (inside setup and portable ZIP), `uninstall.exe` (via Tauri's `UNINSTALLERSIGNCOMMAND`), and the outer NSIS setup `.exe` MUST be signed with the same SHA-256 + RFC 3161 timestamp so Windows shows a consistent verified publisher across install, runtime, and uninstall.

### 6.5 Update & Rollback Strategy `[Proposed Design]`

- **Phase 4 Scope — Manual In-Place Upgrades Only (`[Proposed Design]`):** Do **not** embed `tauri-plugin-updater` right now (per prompt guidance: no premature auto-updater; additionally auto-updates require hosted `latest.json` endpoint infrastructure, Minisign private key management, and Code Signing for seamless UX).
- **Safe Manual Update Flow:**
  1. Installed users download the newer `Notebox-<new>-win-x64-setup.exe`, verify SHA-256, and run it -> NSIS upgrades binaries in `%LOCALAPPDATA%\Notebox\` while leaving `%LOCALAPPDATA%\NoteboxData\` intact.
  2. Portable users close Notebox, back up `vault\`, replace `notebox.exe`, and keep `portable.flag` + `vault\`.
- **Rollback Strategy (`[Proposed Design]`):** Keep previous release artifacts available on GitHub Releases. Note: with `allowDowngrades: false` in NSIS, intentionally rolling back an installed version requires running **Apps & Features / Uninstall Notebox** (with `"Delete the application data"` UNCHECKED — and safe even if checked!) followed by installing the prior `setup.exe`, ensuring the user never accidentally downgrades without seeing what happened.

---

## 7. Upgrade, Uninstall & Data Safety Architecture

### 7.1 Four-Layer Storage Separation Across Every Packaging Lifecycle Event

| Storage Path | Fresh Install | Upgrade (`0.1 -> 0.2`) | Reinstall (Same Ver) | Uninstall (`Delete app data` OFF) | Uninstall (`Delete app data` ON) | Portable Usage / Move / Upgrade |
|---|---|---|---|---|---|---|
| **1. Binaries (`%LOCALAPPDATA%\Notebox\`)** | Created (`notebox.exe`, `uninstall.exe`) | Closed via RM -> Replaced | Replaced | Removed (`exe`, `uninst`, empty dir) | Removed (`exe`, `uninst`, empty dir) | **Untouched** (`<exe_dir>\notebox.exe` used instead) |
| **2. Config Pointer (`%LOCALAPPDATA%\NoteboxData\config.json`)** | Created on Tier 5 launch (or absent until Tier 4 migration) | **Preserved 100%** | **Preserved 100%** | **Preserved 100%** | **Preserved 100%** (`installer.nsi:877-878` touches `com.notebox.app` only) | **Never read or written** |
| **3. Installed Vault (`%LOCALAPPDATA%\NoteboxData\vault\`)** | Created on Tier 5 launch | **Preserved 100%** | **Preserved 100%** | **Preserved 100%** | **Preserved 100%** | **Never read or written** |
| **4. Legacy Vault (`%USERPROFILE%\Documents\Notebox\`)** | Auto-detected by Tier 4 safely (no silent rename) | **Preserved 100%** | **Preserved 100%** | **Preserved 100%** | **Preserved 100%** | **Never read or written** |
| **5. WebView2 Cache (`%LOCALAPPDATA%\com.notebox.app\`)** | Created at runtime | **Preserved** | **Preserved** | **Preserved** | Removed (`RmDir /r` at `installer.nsi:878`) | **Never shared** (`<exe_dir>\runtime-cache\` used instead) |
| **6. Portable Vault (`<portable_dir>\vault\`)** | Untouched | **Untouched** (RM scoped to `$INSTDIR` only) | **Untouched** | **Untouched** | **Untouched** | Self-contained; survives move & `exe` replacement |

### 7.2 Why Installer Operations Cannot Trigger Portable Mode Inside `$INSTDIR`

1. **NSIS Never Writes `portable.flag` (`[Verified: Repository]`):** Inspected `installer.nsi` writes only `notebox.exe` (`line 683`) and `uninstall.exe` (`line 694`) to `$INSTDIR`.
2. **Runtime Hard-Block (`[Verified: Repository]`):** Even if a user manually drops `portable.flag` inside `%LOCALAPPDATA%\Notebox\` (or `Program Files\Notebox\`), Phase 3.1 `is_forbidden_portable_dir_with_roots` (`portable.rs:78`) rejects `%LOCALAPPDATA%\Notebox` and its subdirectories before WebView2 starts, displaying `"Unsupported Portable Mode location"` and exiting cleanly with code `2`.
3. **Defense-in-Depth NSIS Hook (`[Proposed Design]`):** Add a lightweight `NSIS_HOOK_PREINSTALL` guard in Phase 4.1 that fails loudly (or refuses to proceed without confirmation) if `$INSTDIR\portable.flag` or `$INSTDIR\vault\portable` unexpectedly exists when installing over an existing directory, preventing a user from accidentally picking their Portable folder as a custom `$INSTDIR` in the directory chooser.

### 7.3 Independence of Stage 2 Migration & Rollback `[Verified: Repository]`

- Stage 2 transactional migration (`src-tauri/src/vault/migration.rs`), `.migration-journal.json` crash recovery, and rollback operate exclusively inside application startup / Settings commands relative to `%LOCALAPPDATA%\NoteboxData\` and `%USERPROFILE%\Documents\Notebox`.
- Neither NSIS install/upgrade/uninstall nor Portable ZIP packaging executes migration code or touches `.migration-journal.json`, ensuring packaging and vault migration remain strictly decoupled.

---

## 8. Outstanding Decisions & Risks Requiring Approval Before Phase 4.1

| ID | Topic | Options | Recommended Default | Risk if Unresolved |
|---|---|---|---|---|
| **D1** `[Decision Required]` | **MSI Bundle Target** | **(A)** NSIS-only (`targets: ["nsis"]`) *(Recommended)* vs **(B)** NSIS + per-machine WiX MSI (`targets: ["nsis", "msi"]` with pinned `upgradeCode` & clean `crate-type = ["rlib"]`) | **(A) NSIS-only** for Phase 4; keep WiX out unless enterprise GPO deployment is needed | Shipping both creates per-user vs per-machine dual-install confusion; leaving `cdylib` leaks `notebox_lib.dll` into MSI |
| **D2** `[Decision Required]` | **Executable Filename** | **(A)** Keep lowercase `notebox.exe` vs **(B)** Set `bundle.mainBinaryName = "Notebox"` (`Notebox.exe`) | **(A) Keep `notebox.exe`** (or **(B)** if branded filename in Task Manager & ZIP is wanted; requires verifying NSIS `OldMainBinaryName` upgrade test) | Switching later triggers NSIS `$OldMainBinaryName` cleanup paths during upgrade |
| **D3** `[Decision Required]` | **Publisher, Copyright & Branding** | Exact strings for `publisher`, `copyright`, `homepage`, `Cargo.toml authors`, plus whether to add custom NSIS BMPs (`150x57`, `164x314`) | `publisher: "Notebox Contributors"` (or `"RetsardCo"`), `copyright: "Copyright (c) 2026 Notebox Contributors"`, custom `installerIcon` (`icons/icon.ico`), optional BMPs later | Current binary shows `CompanyName = "notebox"`, blank copyright, blank `OriginalFilename`, placeholder `authors = ["you"]` |
| **D4** `[Decision Required]` | **Offline WebView2 Packaging** | **(A)** Primary online `downloadBootstrapper` setup (~3 MB) + Portable runtime missing-WebView2 dialog vs **(B)** Also ship `Notebox-<ver>-win-x64-offline-setup.exe` (`offlineInstaller`, ~135+ MB) | **(A) Primary online bootstrapper + mandatory pre-launch `MessageBoxW` guard**; add offline setup only if air-gapped install is required | Portable ZIP & offline NSIS installs currently fail without actionable recovery when WebView2 is absent |
| **D5** `[Decision Required]` | **Code Signing Strategy** | **(A)** Unsigned with `SHA256SUMS.txt` + SmartScreen release note vs **(B)** Configure `certificateThumbprint` / `signCommand` (Azure Trusted Signing / OV / EV / SignPath) | **(A)** for internal/pre-release testing, **(B)** strongly recommended before public end-user release | Unsigned `.exe` & `.zip` downloads trigger Windows SmartScreen `"Unknown publisher"` warning |
| **D6** `[Decision Required]` | **Uninstaller `"Delete application data"` Labeling** | **(A)** Keep Tauri's `"Delete the application data"` checkbox (which deletes `com.notebox.app` WebView2 cache while preserving `NoteboxData\vault`) vs **(B)** Override NSIS `English.nsh` string to clarify `"Delete browser cache (your notes vault will be kept)"` | **(B) Clarify string in custom NSIS language override** | Users may assume `"Delete the application data"` deletes notes or worry that `NoteboxData` wasn't cleaned up |
