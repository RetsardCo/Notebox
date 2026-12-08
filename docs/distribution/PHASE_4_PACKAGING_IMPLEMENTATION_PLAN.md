# Notebox Phase 4.1 — Windows Packaging Implementation Plan

**Branch:** `feature/ui-refined-package`
**Baseline Commit (Protected):** `bb87e911dd12e0f8a7d24118e24d5b859ccf3d69`
**Prerequisite:** Explicit user sign-off on decisions **D1–D6** in [PHASE_4_DISTRIBUTION_ARCHITECTURE.md](./PHASE_4_DISTRIBUTION_ARCHITECTURE.md#8-outstanding-decisions--risks-requiring-approval-before-phase-41) and approval to begin Phase 4.1 implementation.
**Scope Notice:** This document specifies the exact Phase 4.1 changes. Zero files are modified and zero installers/ZIPs are built during Phase 4.0.

---

## 1. Implementation Objectives

1. **Metadata & Binary Hygiene `[Proposed Design]`:** Replace placeholder `authors = ["you"]`, lowercase `CompanyName = "notebox"`, and empty copyright/URL fields; eliminate unused `cdylib` (`notebox_lib.dll`) emission if MSI/desktop-only packaging permits.
2. **Runtime Missing-WebView2 Hardening `[Proposed Design]`:** Eliminate the silent `#![windows_subsystem = "windows"]` + `panic = "abort"` crash when Microsoft Edge WebView2 Runtime is missing or corrupted by displaying an actionable native `MessageBoxW` before exit.
3. **NSIS Installer Configuration & Safety `[Proposed Design]`:** Lock down `bundle.windows` (`allowDowngrades: false`, explicit `webviewInstallMode`, `currentUser` install mode, branding icons, optional `NSIS_HOOK_PREINSTALL` portable-folder guard, optional `Delete app data` copy clarification).
4. **Deterministic Clean Build, Portable ZIP & Checksum Pipeline `[Proposed Design]`:** Create PowerShell packaging scripts using an isolated `CARGO_TARGET_DIR` (eliminating stale `noteflow_lib.dll` / `NoteFlow_*` / `Vellum Notes_*` cross-contamination), packaging both `Notebox-<ver>-win-x64-setup.exe` and `Notebox-<ver>-win-x64-portable.zip`, plus `SHA256SUMS.txt`.

---

## 2. File-by-File Implementation Specification

### Phase 4.1a — Cargo, Tauri Metadata & Runtime WebView2 Hardening

| Target File | Action | Exact Planned Change | Provenance |
|---|---|---|---|
| `src-tauri/Cargo.toml` | Modify | Update `authors` from `["you"]` to approved publisher (e.g. `["Notebox Contributors"]`), set `license = "MIT"`, optional `homepage`/`repository` fields. Narrow `[lib] crate-type = ["rlib"]` (since Notebox is Windows desktop only and `#[cfg_attr(mobile, ...)]` is unused) so Cargo stops emitting redundant `notebox_lib.dll` / `notebox_lib.lib`. | `[Verified: Repository]`, `[Proposed Design]` |
| `src-tauri/tauri.conf.json` | Modify | Populate `bundle.publisher`, `bundle.copyright`, `bundle.homepage`, `bundle.licenseFile` (`"../LICENSE"`), `bundle.shortDescription`, `bundle.category` (`"Productivity"`), set `bundle.targets` per **D1** (`["nsis"]` recommended, or `["nsis", "msi"]` with explicit `wix.upgradeCode = "137591d8-6ce5-559b-a575-92bff425e78c"`), and add `bundle.windows` settings below. | `[Verified: Repository]`, `[Supported: Official Docs]`, `[Proposed Design]` |
| `src-tauri/src/vault/win32.rs` | Modify | Add Windows-only `check_webview2_runtime_available() -> Result<(), String>` probing `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` (`pv`), `HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{...}`, and `HKCU\SOFTWARE\Microsoft\EdgeUpdate\Clients\{...}` via pure `winreg`/Win32 `RegOpenKeyExW` + `RegQueryValueExW` (zero new crates!), plus unit-testable `parse_webview2_pv_nonempty()` helper. | `[Verified: Repository]`, `[Proposed Design]` |
| `src-tauri/src/lib.rs` | Modify | 1) Before `tauri::Builder::default().run(...)`, call `vault::win32::check_webview2_runtime_available()` (bypassable only via explicit test flag/unit-test scope if headless). If missing, call `show_native_error_dialog("WebView2 Runtime Required", ...)` naming Microsoft's official Edge WebView2 download link (`https://developer.microsoft.com/en-us/microsoft-edge/webview2/`) and exit non-zero.<br>2) Replace `.expect("error while running tauri application")` at `lib.rs:370` with `.run(...).unwrap_or_else(|err| { show_native_error_dialog(...); std::process::exit(3); })` so any unexpected WebView2 initialization failure displays a native dialog instead of silent process abort. | `[Verified: Repository]`, `[Proposed Design]` |

#### Proposed `src-tauri/tauri.conf.json` Bundle Snippet (Pending Decisions D1–D6) `[Proposed Design]`

```jsonc
"bundle": {
  "active": true,
  "targets": ["nsis"], // per D1 (add "msi" only if enterprise deployment approved)
  "publisher": "Notebox Contributors", // per D3
  "copyright": "Copyright (c) 2026 Notebox Contributors", // per D3
  "licenseFile": "../LICENSE",
  "shortDescription": "Markdown notes, ideas, and knowledge workspace.",
  "category": "Productivity",
  "icon": [
    "icons/32x32.png",
    "icons/128x128.png",
    "icons/128x128@2x.png",
    "icons/icon.icns",
    "icons/icon.ico"
  ],
  "windows": {
    "allowDowngrades": false,
    "webviewInstallMode": {
      "type": "downloadBootstrapper",
      "silent": true
    },
    "nsis": {
      "installMode": "currentUser",
      "compression": "lzma",
      "installerIcon": "icons/icon.ico",
      "uninstallerIcon": "icons/icon.ico",
      "installerHooks": "nsis/hooks.nsh"
      // Optional per D3/D6: "customLanguageFiles": { "English": "nsis/English.nsh" }, "headerImage", "sidebarImage"
    }
    // Optional per D5 signing: "certificateThumbprint", "digestAlgorithm": "sha256", "timestampUrl", "tsp": true
  }
}
```

### Phase 4.1b — NSIS Hooks & Optional Localization Customization

| Target File | Action | Exact Planned Change | Provenance |
|---|---|---|---|
| `src-tauri/nsis/hooks.nsh` | Create | Implement `!macro NSIS_HOOK_PREINSTALL` checking `${If} ${FileExists} "$INSTDIR\portable.flag"` -> abort installer with an explicit warning preventing an accidental overwrite of a user's Portable Notebox folder inside custom `$INSTDIR` (preserving `$INSTDIR\vault\` intact). | `[Supported: Official Docs]`, `[Proposed Design]` |
| `src-tauri/nsis/English.nsh` *(optional per D6)* | Create | Copy Tauri 2.10.2 `English.nsh` baseline and refine `deleteAppData` string to clarify: `"Delete cached WebView2 browser data (your notes vault will not be deleted)"`. | `[Verified: Repository]`, `[Decision Required]` |

### Phase 4.1c — Clean Release Build, Portable ZIP & Checksum Scripts

| Target File | Action | Exact Planned Change | Provenance |
|---|---|---|---|
| `scripts/README-PORTABLE.txt` *(or `docs/distribution/README-PORTABLE.txt`)* | Create | Plain-text user guide embedded at root of the Portable ZIP covering: (1) MUST extract full ZIP before launching (do not run from Explorer ZIP preview), (2) automatic creation of `vault\` and `runtime-cache\`, (3) Microsoft WebView2 Runtime prerequisite, (4) backup/move/upgrade/remove instructions. | `[Proposed Design]` |
| `scripts/build-release.ps1` | Create | Reproducible Windows release packager that:<br>1. Verifies clean/expected git state and reads synchronized version from `tauri.conf.json` / `Cargo.toml` / `package.json` (fails fast if mismatched!).<br>2. Uses an **isolated temporary/clean `CARGO_TARGET_DIR`** (`$env:TEMP\notebox-release-target` or dedicated clean build dir) so stale DLLs/bundles cannot contaminate outputs.<br>3. Runs `npm run check`, `npm test`, `cargo test`, and `npx tauri build --bundles nsis`.<br>4. Packages `Notebox-<ver>-win-x64-portable.zip` using .NET `System.IO.Compression.ZipFile` containing **exactly**: `notebox.exe` (or `Notebox.exe` per D2), `portable.flag`, and `README-PORTABLE.txt`.<br>5. Copies installer to `dist/release/<ver>/Notebox-<ver>-win-x64-setup.exe`.<br>6. Optionally runs `signtool` if signing environment/cert configured (**D5**).<br>7. Generates `SHA256SUMS.txt` and validates ZIP extraction round-trip & file ledger. | `[Proposed Design]` |
| `.gitignore` | Modify | Add `/dist/` so local release bundles never pollute `git status`. | `[Proposed Design]` |

### Phase 4.1d — Documentation & Checksum Verification

- Update `README.md` or release notes template (only if requested) documenting Installed vs Portable downloads, SHA-256 verification commands (`Get-FileHash`), and Windows SmartScreen / WebView2 notes.

---

## 3. Execution Order & Verification Gates Inside Phase 4.1 `[Proposed Design]`

1. **Gate 4.1.1 — Metadata + WebView2 Hardening:**
   - Apply Cargo/Tauri metadata updates (`Cargo.toml`, `tauri.conf.json`) and WebView2 native guard (`win32.rs`, `lib.rs`).
   - Run `cargo test --manifest-path src-tauri/Cargo.toml` (all Phase 3 storage/migration/portable tests + new `win32` WebView2 PV/error tests must pass), `npm test`, `npm run check`, `npm run build`.
2. **Gate 4.1.2 — Isolated Clean NSIS + Portable Packaging Smoke Build:**
   - Run `scripts/build-release.ps1` into an isolated `CARGO_TARGET_DIR`.
   - Inspect generated `installer.nsi` in the isolated target directory (verify `ALLOWDOWNGRADES "false"`, publisher/copyright `VIAddVersionKey`, `NSIS_HOOK_PREINSTALL`, zero `noteflow_lib.dll`).
   - Inspect `Notebox-<ver>-win-x64-portable.zip` listing (exactly 3 files: executable, `portable.flag`, `README-PORTABLE.txt`).
   - Verify `SHA256SUMS.txt` matches every output file cleanly.
3. **Gate 4.1.3 — Controlled Validation Execution (Phase 4.2):**
   - Execute [PHASE_4_RELEASE_VALIDATION_MATRIX.md](./PHASE_4_RELEASE_VALIDATION_MATRIX.md) in disposable Windows sandboxes / clean user profiles without touching live `Documents\Notebox` or live `NoteboxData`.

---

## 4. Safety Guards & Rollback Plan

- **Zero Live-Data Risk:** `scripts/build-release.ps1` must assert `$env:LOCALAPPDATA\NoteboxData` and live user `Documents\Notebox` are never opened during packaging or automated packaging tests.
- **No Unapproved Signing/Publishing:** Packaging scripts must NOT invoke `gh release create`, `git push`, `git tag`, or install onto the developer host profile unless run explicitly inside an isolated sandbox/VM.
- **Clean Rollback of Phase 4.1 Code Changes:** Because Phase 3 is checkpointed cleanly at `bb87e911dd12e0f8a7d24118e24d5b859ccf3d69`, all Phase 4.1 changes can be audited via `git diff bb87e91..HEAD` or reverted cleanly without risking any Phase 3 storage, migration, or portable code.
