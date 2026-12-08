# Settings & Preferences Baseline Audit (`B2`) — Notebox Phase 2 Stage 0

**Repository:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow`\
**Branch / HEAD:** `feature/ui-refined-package` @ `7d45cdc7` (post-Phase 1 checkpoint)  
**Audit Date:** 2026-12-07  
**Audit Mode:** Read-only Stage 0 Baseline Audit (source inspection, Rust/TS schema & test verification; zero edits to `src/`, `src-tauri/`, tests, or `package.json`)  
**Scope:** Every existing control in [SettingsModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte), priority controls (`Interface density`, `Editor Font Size`, `Default Startup View`, `Note-lock behavior`), plus `Theme/Appearance`, `Vault Path` fallback, `Copy Path`, `Auto-save/Debounce` claims, `Total Notes` metric, `Database Status`, `Keyboard Shortcuts`, and `Font Family / Mono / Line Height / Zoom`.

---

## 1. Executive Summary & Classification Totals

| Classification | Count | Summary |
|---|---:|---|
| **Verified Defect** | **13** | `SET-01` through `SET-13` (3 High, 9 Medium, 1 Low) |
| **Design Recommendation** | **4** | `SET-DR-01` through `SET-DR-04` |
| **Hypothesis** | **3** | `SET-H-01` through `SET-H-03` |
| **Unverified State** | **4** | `SET-UV-01` through `SET-UV-04` |
| **Total Findings** | **24** | Covers all 6 Settings categories, modal shell, and note-lock/zoom/font cross-cutting behaviors |

**Core Takeaways:**
1. **Three primary settings controls fail their functional contract:** `Interface density` (`SET-01`) is component-local inert state; `Editor Font Size` (`SET-02`) fails to update the mounted TipTap editor or override `src/app.css` / early `onMount` init; and `Default Startup View` (`SET-03`) restores filters *after* `loadNotes()` without reloading the note list.
2. **Note-lock exposes decrypted content in open tabs and plaintext `session.json` (`SET-04`):** Locking an already-open note leaves decrypted text visible in `appState.tabs`, and `persistSession()` serializes `TabState.content` in plaintext to `.notebox/session.json`, bypassing password protection on restart.
3. **Storage & status telemetry misleads users (`SET-06`–`SET-09`):** Hardcoded developer path `C:\Users\[LOCAL_USER]\Documents\Notebox` appears in two fallbacks, `Total Notes` displays filtered `appState.notes.length`, `Database & Vault Status` is hardcoded `Connected & Verified`, `Copy Path` swallows errors silently, and `Active (400ms)` / `Disk Sync: Immediate` misstate actual debounces (`400ms`/`500ms`/`1000ms`) and `PRAGMA synchronous = NORMAL`.
4. **Shortcuts & documentation drift (`SET-10`–`SET-13`):** No `Ctrl+,` Settings shortcut exists, 3 live global shortcuts are missing from the catalog, `1.65` specimen line-height mismatches `.ProseMirror` (`1.7`/`1.75`), `py-0.2` is invalid Tailwind, `zoomLevel` is non-persistent, and documented Font Family / Reveal in File Explorer controls are absent.

---

## 2. Complete Control-by-Control Audit Matrix

Every control in [SettingsModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte) (plus cross-cutting `Note-Lock` and `Font Family / Mono / Zoom`) is audited across all 6 required dimensions.

### 2.1 Priority Scope Controls

#### 1. Interface Density (`Comfortable` / `Compact` / `Spacious`) — *Appearance*
1. **Intended behavior:** Scale application-wide spacing/row density across panels and controls (`06_SETTINGS_AND_THEME_IMPLEMENTATION.md:8`, `19_UI_UX_REMEDIATION_ROADMAP.md:214`). *(Note: `00_REQUIREMENTS_MATRIX.md:92` `DEF-34` later marked this `DEFERRED — cosmetic`.)*
2. **Current implementation:** [SettingsModal.svelte:24, 374-402](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L24). Local component `$state<'comfortable' | 'compact' | 'spacious'>('comfortable')`. Clicking buttons mutates only local `density`.
3. **Persisted?** **No.** Absent from [appState.svelte.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts), [SessionState](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/types/index.ts#L73-L90), and Rust [models/session.rs](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs#L19-L47).
4. **Consumed?** **No.** Zero CSS rules (`src/app.css` has no `data-density` selector) or component classes read `density`.
5. **UI responds immediately?** **Partial (button highlight only).** Active pill border/background updates inside the modal, with zero workspace layout change.
6. **Survives application restart?** **No.** Resets to `'comfortable'` on reload (and resets even if component unmounts; while mounted across modal open/close it stays in memory).

#### 2. Editor Font Size (Slider `12–24px` + Presets `13, 15, 17, 19, 21px`) — *Editor*
1. **Intended behavior:** Adjust writing text size (`12–24px`) inside document content and persist across restarts ([SettingsModal.svelte:414-447](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L414-L447), [appState.svelte.ts:55, 206, 695](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L55)).
2. **Current implementation:** Range `<input min="12" max="24" bind:value={appState.fontSize}>` and 5 preset buttons mutate `appState.fontSize` and call `appState.scheduleSessionSave()` (`SettingsModal.svelte:424-445`).
3. **Persisted?** **Yes (with 1000ms debounce).** Saved as `SessionState.font_size` in `.notebox/session.json` via `save_session` ([appState.svelte.ts:695](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L695), [models/session.rs:39-40](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs#L39-L40), default `15`). Risk of loss if closed `<1000ms` after change (`SET-H-01`).
4. **Consumed?** **Partially / Broken for live Editor.**
   - `SettingsModal.svelte:471, 473` reads `{appState.fontSize}px` reactively in the Live Typography Specimen.
   - [Editor.svelte:313](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L313) injects `style: \`font-size: ${appState.fontSize}px;\`` **once** inside `initEditor()` during `onMount` (`:340-342`), with no `$effect` updating TipTap attributes on change.
   - [app.css:931-935](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css#L931-L935) sets `.editor-content-container .ProseMirror { font-size: 15px; }` (and `onMount` runs before async `appState.init()` finishes restoring `savedSession.font_size` at [appState.svelte.ts:206, 237](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L206)).
5. **UI responds immediately?** **No** in the Editor (`ProseMirror` stays `15px`); **Yes** inside `SettingsModal` Live Typography Specimen.
6. **Survives application restart?** **Stored value survives, visual effect does NOT** because `Editor.onMount` initializes before async `get_session()` resolves and never re-applies `appState.fontSize` to `.ProseMirror`.

#### 3. Default Startup View (`All Notes` / `Pinned Notes` / `Last Session`) — *General*
1. **Intended behavior:** Choose which notes view opens when starting Notebox (`'all'`, `'pinned'`, or `'last_session'` restoring previous folder/tag/smart-folder selection) ([SettingsModal.svelte:212-252](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L212-L252)).
2. **Current implementation:** Buttons set `appState.startupView` (`'all' | 'pinned' | 'last_session'`) and call `appState.scheduleSessionSave()` (`SettingsModal.svelte:220-245`). Startup restoration runs in [appState.svelte.ts:185-239](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L185-L239).
3. **Persisted?** **Yes (with 1000ms debounce).** Saved as `startup_view` in `SessionState` ([appState.svelte.ts:696](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L696), [models/session.rs:41-42](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs#L41-L42), default `"all"`).
4. **Consumed?** **Broken at startup.** `appState.init()` calls `await this.loadNotes()` at [appState.svelte.ts:170](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L170) *before* reading `sessionService.getSession()` (`:175`) and restoring `selectedSmartFolder` / `selectedFolderId` / `selectedTag` (`:189-201`, `:220-232`). `loadNotes()` is **never called again** after filter restoration (only `loadCounts()` at `:254`).
5. **UI responds immediately?** N/A (applies on startup; selecting option immediately highlights pill in Settings without changing current workspace view, which is appropriate for a startup preference).
6. **Survives application restart?** **Setting survives, NoteList ignores it on startup:** `Sidebar` highlights the restored `Pinned` or `last_session` folder/tag, but `NoteList` still renders `All Notes` from the pre-session `loadNotes()` call. Also, when no tabs are restored (`:245-251`), `:247` opens `this.notes[0]` from the unfiltered `All Notes` array.

#### 4. Note-Lock Behavior (Cross-Cutting Security / `PasswordModal`)
1. **Intended behavior:** Protect sensitive notes with AES-256-GCM encryption (`PasswordModal.svelte:162`), requiring password entry to view/unlock locked notes ([NoteList.svelte:90-96](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte#L90-L96), [commands/notes.rs:473-559](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L473-L559)).
2. **Current implementation:** No Settings toggle exists in `SettingsModal.svelte`. Triggered via [Toolbar.svelte:344-357](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte#L344-L357) and [NoteList.svelte:89-97, 388-400](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte#L89-L97); handled by [PasswordModal.svelte:18-107](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte#L18-L107) and Rust `lock_note` / `unlock_note` / `remove_note_lock`.
3. **Persisted?** Note lock flag (`locked`, `password_hash`) and encrypted `.md` file are persisted in SQLite & disk (`commands/notes.rs:485-490`). **Critical flaw:** unlocked `tab.content` is persisted in **plaintext** inside `.notebox/session.json` (`appState.svelte.ts:683`, [models/session.rs:8](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs#L8), [commands/session.rs:35](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/session.rs#L35)).
4. **Consumed?** Partially: `NoteList` checks `note.locked` on card click (`:90`), and `search.rs:28, 64` excludes `n.locked = 1`. However, `appState.init()` (`:177`), `TabBar` (`:19-21`), and `Editor` (`:452-456`) load `tab.content` directly without checking `locked`.
5. **UI responds immediately?** **No (security gap):** `handleLockSubmit()` (`PasswordModal.svelte:31-35`) leaves any already-open tab for that note open with decrypted `tab.content` visible (`Editor` & `TabBar`), and Rust `lock_note` (`commands/notes.rs:493`) keeps the key in `state.unlocked_keys`. Additionally, `Toolbar`'s Lock button (`Toolbar.svelte:334, 84-88`) disappears if the user browses Trash or another folder (`AUD-16`).
6. **Survives application restart?** **Broken for open locked tabs:** If a locked note was open in a tab before exit, `.notebox/session.json` restores its plaintext `content` directly into `Editor` on restart without requesting the password.

---

### 2.2 Remaining Settings Controls (All 6 Categories + Modal Shell)

| Control (`SettingsModal.svelte`) | 1. Intended Behavior | 2. Current Implementation (`file:line`) | 3. Persisted? | 4. Consumed? | 5. Immediate UI Response? | 6. Survives Restart? |
|---|---|---|---|---|---|---|
| **Modal Shell, Backdrop, `Escape`, `Tab` Trap & Nav Rail** | Accessible 2-col modal (`SettingsModal.svelte:101-203`) | `SettingsModal.svelte:21, 101-203`; trigger `TitleBar.svelte:273-280`. No `Ctrl+,` in `+page.svelte:70-166`. | `activeCategory` not persisted (in-memory while mounted; resets on app restart). | Yes (`appState.settingsOpen`). | Yes (opens/closes immediately; focus lands on `X` `:129-133`; no focus restore on close). | N/A (`settingsOpen` always `false` on launch). |
| **Confirm tag deletion** *(General)* | Prompt before deleting a tag (`SettingsModal.svelte:261-272`) | `bind:checked={appState.confirmTagDelete}` + `scheduleSessionSave()`. Checked in `Sidebar.svelte:91-97`. | Yes (`SessionState.confirm_tag_delete`, `models/session.rs:43-44`, default `true`, 1000ms debounce). | Yes (`Sidebar.svelte:92`). | Yes (`deletingTag` dialog skipped when `false`). | Yes (unless closed `<1s` after toggle). |
| **Confirm permanent note purge** *(General)* | Prompt before permanently deleting trashed notes (`SettingsModal.svelte:273-284`) | `bind:checked={appState.confirmPermanentDelete}` + `scheduleSessionSave()`. Checked in `NoteList.svelte:157, 272, 445`. | Yes (`SessionState.confirm_permanent_delete`, `models/session.rs:45-46`, default `true`, 1000ms debounce). | Yes (`NoteList.svelte:157, 272, 445`). | Yes (skips `ConfirmModal` when `false`). | Yes (unless closed `<1s` after toggle). |
| **Live Auto-Save & WAL Mode** *(General)* | Honest status badge & persistence telemetry (`SettingsModal.svelte:289-309`) | Hardcoded static JSX (`Active (400ms)` `:296`, `SQLite WAL Journal: Active` `:302`, `Disk Sync: Immediate` `:306`). | N/A (read-only info). | N/A. Actual debounces: title `400ms` (`appState:518`), body `500ms` (`:550`), session `1000ms` (`:678`); SQLite `WAL` + `synchronous = NORMAL` (`db/mod.rs:58-59`). | Static (does not reflect save errors or `400ms`/`500ms` split). | Static. |
| **Color Theme Grid (6 Themes)** *(Appearance)* | Switch across 6 palettes (`warm-paper`, `midnight`, `forest`, `ocean`, `lavender`, `sunset`) (`SettingsModal.svelte:321-371`) | Calls `appState.setTheme(pal.id)` -> `applyTheme()` sets `data-theme` on `<html>` (`appState.svelte.ts:257-277`) + `scheduleSessionSave()`. Synced with `TitleBar:208-269` & `Ctrl+Shift+D`. | Yes (`SessionState.theme`, `models/session.rs:33-34`, 1000ms debounce). Note Rust default `"warm-paper"` (`:51`) vs TS `'lavender'` (`appState:53`). | Yes (`app.css:53-377`, `@custom-variant dark` `:2`). **Caveat:** `'light'` resolves via OS dark mode to `'midnight'` (`appState:259-264`), and `PALETTES` hexes drift (`types/index.ts:125-186`). | Yes (immediate full-app theme swap). | Yes (unless closed `<1s` after change; legacy `'light'` breaks under dark OS). |
| **Word Wrap** *(Editor)* | Soft-wrap long lines in Editor (`SettingsModal.svelte:450-465`) | Toggles `appState.wordWrap` + `scheduleSessionSave()`. Shared with `TitleBar:176`, `Toolbar:311`, `StatusBar:97`. | Yes (`SessionState.word_wrap`, `models/session.rs:37-38`, default `true`, 1000ms debounce). | Yes (`Editor.svelte:547` switches `.editor-wrap` vs `.editor-no-wrap`, `app.css:889-913`). | Yes (immediate CSS wrap toggle + `TitleBar`/`Toolbar`/`StatusBar` sync). | Yes (unless closed `<1s` after change). |
| **Live Typography Specimen** *(Editor)* | Accurate preview of editor font size & line-height (`SettingsModal.svelte:468-483`) | Inline `font-size: {appState.fontSize}px; line-height: 1.65;` (`:473`), label `{appState.fontSize}px / 1.65 line-height` (`:471`). | N/A (preview). | Reads `appState.fontSize`, **contradicts** `.ProseMirror` (`1.7` at `app.css:933`, `1.75` at `:430`, hardcoded `15px` at `:934`). | Specimen updates immediately, misleading user vs live Editor. | N/A. |
| **Font Family / Mono / Line Height** *(Editor — Doc `06`)* | Configurable typography family, line height, tab size, spellcheck (`06_SETTINGS_AND_THEME_IMPLEMENTATION.md:9, 36`) | **Not implemented.** `--font-sans` & `--font-mono` are static `:root` constants (`app.css:5-6`); no UI controls exist in `SettingsModal.svelte`. | No. | Static CSS vars only. | N/A (absent). | N/A. |
| **Editor Zoom (`zoomLevel`)** *(StatusBar / Shortcuts)* | Scale editor view `10%–500%` (`zoom.ts:7-9`, `StatusBar.svelte:64-92`) | **Not in `SettingsModal`**. Controlled via `StatusBar` `-/100%/+`, `Ctrl++/-/0`, `Ctrl+Wheel` (`Editor.svelte:437-445, 561`). | **No.** Absent from `SessionState` (`types/index.ts:73-90`, `models/session.rs:19-47`). | Yes (`Editor.svelte:561` `style="zoom: {appState.zoomLevel}%;"`). | Yes. | **No** (always resets to `100%` on restart). |
| **Local Vault Directory** *(Storage)* | Display active filesystem vault path (`SettingsModal.svelte:495-520`) | `{appState.vaultPath \|\| 'C:\\Users\\[LOCAL_USER]\\Documents\\Notebox'}` (`:515`); `appState.init()` loads `get_vault_path` (`ipc.ts:368` has same hardcoded fallback). | Read-only backend path (`db/mod.rs:156, 318-377`). | Displayed in Storage card & used by `copyVaultPath()`. | Displays fallback `C:\Users\[LOCAL_USER]\...` if `vaultPath` is empty/unloaded. | Backend path persists; hardcoded fallback leaks dev username if IPC fails/non-Tauri. |
| **Copy Path** *(Storage)* | Copy vault path to clipboard with confirmation/error feedback (`SettingsModal.svelte:92-99, 501-509`) | `navigator.clipboard.writeText(appState.vaultPath).then(...).catch(() => {})`; toggles `copiedVault` for 2s. | N/A. | Calls clipboard API only if `appState.vaultPath` truthy (no fallback/disabled UI when empty). | Shows `'Copied!'` on resolve; **silent no-op** if rejected or empty. | N/A. |
| **Markdown & SQLite Format Cards** *(Storage)* | Document `.md` & `.notebox/notebox.db` (`FTS5 + WAL`) (`SettingsModal.svelte:523-549`) | Static informational cards (`db/mod.rs:25, 58, 75` confirm `.notebox/notebox.db`, WAL, FTS5). | N/A. | N/A. | Static. | Static. |
| **Database & Vault Status** *(Storage)* | Reflect live SQLite/vault connection health (`SettingsModal.svelte:552-558`) | Hardcoded `Connected & Verified` badge (`:556`), never bound to `init()` IPC success/error. | N/A. | N/A. | Static green badge even if IPC calls fail. | Static. |
| **Vault Metrics (`Total Notes`, `Tags Indexed`, `Folders`)** *(Storage)* | Show total indexed notes, tags, and folders (`SettingsModal.svelte:559-572`) | `Total Notes`: `{appState.notes.length}` (`:562`); `Tags Indexed`: `{appState.tags.length}` (`:566`); `Folders`: `{appState.folders.length}` (`:570`). | Backend SQLite. | `Tags` & `Folders` accurate; `Total Notes` reads filtered `notes.length` instead of `appState.allCount`. | Updates when `notes`/`tags`/`folders` reload, so `Total Notes` drops to `0` in an empty folder or `2` in Trash. | Reloads from DB on restart. |
| **Search Shortcuts Input** *(Shortcuts)* | Filter shortcuts by description, key, or group (`SettingsModal.svelte:69-78, 585-594`) | `bind:value={shortcutSearch}` filters `allShortcuts` via `$derived`. | No (in-memory while mounted). | Yes (`filteredShortcuts`). | Yes (instant live filtering + empty state `:629-633`). | Resets on app restart. |
| **Keyboard Shortcuts Catalog** *(Shortcuts)* | Accurate catalog of all app shortcuts (`SettingsModal.svelte:41-67, 598-634`) | Static array `allShortcuts` (`21` items across 4 groups). Missing `Ctrl+,`, `Ctrl+Shift+S`, `Ctrl+P`, `Ctrl+Shift+P`; `Ctrl+F` vs `Ctrl+H` redundant. | N/A. | Read-only catalog; disconnected from `+page.svelte:70-166`. | Static. | Static. |
| **About Specs & External Links** *(About)* | Show version `0.1.0`, stack, license, and working GitHub/MIT links (`SettingsModal.svelte:638-710`) | Version `v0.1.0 (Production)` matches `package.json:3` & `tauri.conf.json:4`. Links use `<a href=... target="_blank" rel="noreferrer">` (`:688-706`), not `@tauri-apps/plugin-opener`. | N/A. | `opener:default` enabled in `capabilities/default.json:8`, unused by `<a target="_blank">`. | Static; WebView2 click behavior unverified (`SET-H-02`). | Static. |

---

## 3. Verified Defects (`SET-01` – `SET-13`)

### `SET-01` — `Interface density` Selector Is Non-Functional & Unpersisted
1. **Finding ID:** `SET-01` (matches `AUD-06` / `DEF-34`)
2. **Description:** The `Interface density` 3-button selector (`Comfortable`, `Compact`, `Spacious`) in `Settings > Appearance` only mutates local component state and has zero effect on UI spacing or persisted session settings.
3. **Reproduction steps:**
   1. Open Settings (`TitleBar` gear icon) → `Appearance`.
   2. Click `Compact` or `Spacious` under `Interface density`.
   3. Observe workspace panels, nav rows, and note cards; close Settings or restart the app and re-open `Appearance`.
4. **Expected behavior:** Selecting a density option updates `document.documentElement.dataset.density` (or equivalent density tokens), scales workspace spacing immediately, and persists in `SessionState` across restarts—OR, if deferred per `00_REQUIREMENTS_MATRIX.md:92`, is not presented as an active interactive setting.
5. **Actual behavior:** Only the local button highlight changes; workspace layout spacing is completely unchanged, and restarting resets `density` to `'comfortable'`.
6. **Affected component:** `SettingsModal.svelte`, `appState.svelte.ts`, `types/index.ts`, `src-tauri/src/models/session.rs`, `src/app.css`.
7. **Relevant source location:** [SettingsModal.svelte:24, 374-402](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L24), [types/index.ts:73-90](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/types/index.ts#L73-L90), [models/session.rs:19-47](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs#L19-L47), [00_REQUIREMENTS_MATRIX.md:92](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/00_REQUIREMENTS_MATRIX.md#L92).
8. **Severity:** **High**
9. **User impact:** Users are misled by an interactive control that does nothing and silently discards their selection on restart.
10. **Proposed minimal correction:** Pending user clarification: either (a) add `density` (`#[serde(default = "default_density")]`) to `SessionState`, expose `appState.density`, bind `data-density` on `<html>`, and add `:root[data-density="compact|comfortable|spacious"]` rules in `src/app.css`; or (b) hide/disable with an explicit deferred label.
11. **Regression tests required:**
    - Vitest: `appState.setDensity('compact')` updates `document.documentElement.dataset.density` and serializes `SessionState.density`.
    - Rust `cargo test`: `SessionState` deserializes legacy JSON lacking `density` with default `"comfortable"` and round-trips `"compact"`/`"spacious"`.
    - Live WebView2 check: switching density changes computed nav row / card padding and survives restart.

---

### `SET-02` — `Editor Font Size` Does Not Update Live TipTap Editor or Survive Restart Visually
1. **Finding ID:** `SET-02` (matches `AUD-06`)
2. **Description:** Adjusting the `Editor Font Size` slider (`12–24px`) or preset buttons (`13/15/17/19/21px`) updates only the Settings preview specimen, never the mounted TipTap `.ProseMirror` editor—neither immediately nor after restart.
3. **Reproduction steps:**
   1. Open a note in the Editor, then open Settings → `Editor`.
   2. Drag `Editor Font Size` to `21px` (or click `21px` preset).
   3. Close Settings and inspect `.ProseMirror` computed `font-size`.
   4. Restart Notebox (after >1s so `session.json` saves `font_size: 21`) and inspect `.ProseMirror` computed `font-size`.
4. **Expected behavior:** Changing `appState.fontSize` immediately updates the Editor's body font size to `21px` and restores `21px` on restart.
5. **Actual behavior:** `Editor.svelte:313` embeds `font-size: ${appState.fontSize}px;` once inside `initEditor()` during `onMount` (`:340`), with no reactive `$effect` to update `editor.setOptions` or a CSS custom property. Furthermore, `app.css:934` sets `.editor-content-container .ProseMirror { font-size: 15px; }`, and `Editor.onMount` runs before async `appState.init()` (`+page.svelte:175`) loads `savedSession.font_size`.
6. **Affected component:** `Editor.svelte`, `src/app.css`, `SettingsModal.svelte`.
7. **Relevant source location:** [Editor.svelte:310-315, 340-342](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L310-L315), [app.css:931-935](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css#L931-L935), [SettingsModal.svelte:424-446](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L424-L446).
8. **Severity:** **High**
9. **User impact:** Users with visual/ergonomic font-size needs cannot resize editor prose text at all despite a prominent slider and presets.
10. **Proposed minimal correction:** Remove hardcoded `font-size: 15px;` at `app.css:934` (replace with `font-size: var(--editor-font-size, 15px);`), bind `--editor-font-size: {appState.fontSize}px;` reactively on `.editor-content-container` (or `.editor-page-container`), and remove the static inline `style` in `Editor.svelte:313` (preserving `zoom` isolation on `.editor-page-container`).
11. **Regression tests required:**
    - Vitest AST/CSS test: `Editor.svelte` binds `--editor-font-size` (without breaking `zoom-isolation.test.ts` on `.editor-outer-container`/`.editor-page-container`) and `app.css` does not hardcode `font-size: 15px` over it.
    - Live WebView2 check: changing `appState.fontSize` `15 -> 20` immediately changes computed `.ProseMirror` `fontSize` to `20px` and persists across reload.

---

### `SET-03` — `Default Startup View` Race Loads Unfiltered `All Notes` List on Launch
1. **Finding ID:** `SET-03` (matches `AUD-06`)
2. **Description:** Setting `Default Startup View` to `Pinned Notes` (or `Last Session` on a folder/tag/Trash) updates the Sidebar highlight on startup, but `NoteList` continues showing `All Notes` because `loadNotes()` executes before session restoration.
3. **Reproduction steps:**
   1. Set Settings → `General` → `Default Startup View` to `Pinned Notes` (or select a folder/tag and set `Last Session`).
   2. Wait >1s for `save_session`, then restart Notebox.
   3. Observe `Sidebar` selection vs `NoteList` cards.
4. **Expected behavior:** On startup, `NoteList` displays only notes matching the restored `startupView` filter (`Pinned` or saved folder/tag/smart-folder), and if no tabs were saved, auto-opens the first note from that filtered list.
5. **Actual behavior:** `appState.init()` calls `await this.loadNotes()` at line `170` with default `selectedSmartFolder = 'all'`, then restores `startupView` filters at lines `189-201` / `220-232`, and never re-calls `this.loadNotes()`.
6. **Affected component:** `appState.svelte.ts`.
7. **Relevant source location:** [appState.svelte.ts:170, 185-254](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L170).
8. **Severity:** **High**
9. **User impact:** `Default Startup View` (`Pinned Notes` and `Last Session`) produces an inconsistent state where Sidebar says `Pinned` while `NoteList` shows unpinned/all notes.
10. **Proposed minimal correction:** In `appState.init()`, restore session filters before the initial `await this.loadNotes()` (or re-call `await this.loadNotes()` immediately after restoring `selectedFolderId` / `selectedTag` / `selectedSmartFolder` and before the `:245` empty-tabs fallback).
11. **Regression tests required:**
    - Vitest unit test mocking `sessionService.getSession()` (`startup_view: 'pinned'`) and asserting `noteService.getNotes` is called with `(null, null, 'pinned', ...)` after session restore and `appState.notes` contains only pinned notes.
    - Keep `CORR-04` (`fidelity-corrections.test.ts:51-56`) passing.

---

### `SET-04` — Note-Lock Leaves Decrypted Content Visible in Open Tabs & Persisted Plaintext in `session.json`
1. **Finding ID:** `SET-04` (expands `AUD-07` with `session.json` persistence proof)
2. **Description:** Locking a note does not close or redact an already-open tab for that note, unlocked note content is saved in plaintext inside `.notebox/session.json`, and `PasswordModal` has raw IPC error strings, missing loading/Cancel guards, and missing password visibility toggle.
3. **Reproduction steps:**
   1. Open a note in the Editor (or unlock an existing locked note so its tab opens).
   2. Click Lock in `Toolbar` or `NoteList` context menu and set a password (`PasswordModal`).
   3. Observe the active tab and Editor immediately after locking; inspect `.notebox/session.json` after 1s; restart Notebox.
4. **Expected behavior:** Locking a note flushes/warns if dirty, immediately closes or redacts any matching tab in `appState.tabs`, clears `unlocked_keys` (or requires unlock on access), and `persistSession()` never writes plaintext `content` of locked notes to `session.json`. On restart, locked tabs require password unlock before displaying content.
5. **Actual behavior:**
   - `handleLockSubmit()` (`PasswordModal.svelte:31-35`) calls `loadNotes()` and closes the modal without closing or clearing any matching tab in `appState.tabs`, leaving full decrypted text visible on screen.
   - `commands/notes.rs:493` inserts `(id, password)` into `state.unlocked_keys` on `lock_note` instead of keeping it locked.
   - `handleUnlockSubmit()` (`PasswordModal.svelte:57, 65`) writes decrypted `noteDetail.content` into `appState.tabs`, and `persistSession()` (`appState.svelte.ts:683`) writes all `tabs` (including plaintext `content`) to `.notebox/session.json` (`models/session.rs:8`, `commands/session.rs:35`). On restart, `appState.init()` (`:177`) restores `savedSession.tabs` directly into `Editor` with no `locked` check.
   - `PasswordModal.svelte:37, 76, 103` renders raw `e?.toString()` Rust errors, `:164, 166` omit `|| 'Untitled Note'`, `:174-205` has no `<form>` or Show/Hide toggle, and `:218-227` leaves Cancel enabled while `isSubmitting` with no spinner/loading label.
6. **Affected component:** `PasswordModal.svelte`, `appState.svelte.ts`, `src-tauri/src/commands/notes.rs`, `src-tauri/src/commands/session.rs`, `src-tauri/src/models/session.rs`.
7. **Relevant source location:** [PasswordModal.svelte:18-107, 160-245](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte#L18-L107), [appState.svelte.ts:175-178, 681-705](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L175-L178), [models/session.rs:4-16](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs#L4-L16), [commands/session.rs:28-42](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/session.rs#L28-L42), [commands/notes.rs:473-528](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L473-L528).
8. **Severity:** **High**
9. **User impact:** Password-protected notes remain readable both on screen immediately after locking and in plaintext `.notebox/session.json` across restarts, defeating note encryption confidentiality.
10. **Proposed minimal correction:**
    - Before `lockNote()`, save dirty tab changes (or confirm) and immediately close matching `appState.tabs` entries on success; do not insert into `unlocked_keys` during `lock_note`.
    - In `persistSession()`, redact/omit `content` (or exclude locked note tabs) before saving `session.json`, and in `init()` / `openNoteInTab()` gate locked tabs behind `PasswordModal`.
    - Wrap `PasswordModal` inputs in `<form onsubmit>`, add Show/Hide toggle, map Rust error strings to plain messages, disable Cancel/Submit with loading text, and add `'Untitled Note'` fallback.
11. **Regression tests required:**
    - Vitest: locking an open note removes/redacts its tab from `appState.tabs`; `persistSession()` never serializes plaintext `content` for locked `note_id`s.
    - Rust `cargo test`: `lock_note` does not leave key in `unlocked_keys`; `read_note` after `lock_note` returns `[LOCKED NOTE]` placeholder.

---

### `SET-05` — Legacy `'light'` Theme Alias Resolves to `'midnight'` Under Dark OS & `PALETTES` Hex Drift
1. **Finding ID:** `SET-05` (matches `AUD-41`, `AUD-48`)
2. **Description:** `appState.applyTheme('light')` shares the OS `prefers-color-scheme: dark` branch with `'system'`, resolving `'light'` to dark `'midnight'` on dark-mode Windows; additionally, `PALETTES` preview hexes in `types/index.ts` drift from `src/app.css` (and Rust `default_theme()` uses `"warm-paper"` while TS defaults to `'lavender'`).
3. **Reproduction steps:**
   1. On Windows Dark Mode (`prefers-color-scheme: dark`), call `appState.applyTheme('light')` (or load a session with `"theme": "light"`).
   2. Compare `PALETTES` (`types/index.ts:167-175`) against `:root[data-theme="lavender"]` (`src/app.css:270-306`).
4. **Expected behavior:** `'light'` unconditionally resolves to `'lavender'` (matching `src/app.css:271`), `'system'` follows `prefers-color-scheme`, and `PALETTES` swatches match `src/app.css` tokens 1:1.
5. **Actual behavior:** `appState.svelte.ts:259-264` maps `theme === 'light'` to `'midnight'` when `prefers-color-scheme: dark` matches; `PALETTES` Lavender uses `#8b5cf6` / `#f8f4fb` / `#281438` instead of `#8A4EF5` / `#FBF7FE` / `#1E1233` (plus minor dot mismatches in other themes); Rust `models/session.rs:51` `default_theme()` returns `"warm-paper"` vs frontend `'lavender'` (`appState.svelte.ts:53, 203`).
6. **Affected component:** `appState.svelte.ts`, `types/index.ts`, `models/session.rs`, `SettingsModal.svelte`, `TitleBar.svelte`.
7. **Relevant source location:** [appState.svelte.ts:53, 203, 259-267](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L259-L267), [types/index.ts:125-186](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/types/index.ts#L125-L186), [app.css:270-306](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css#L270-L306), [models/session.rs:51](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs#L51).
8. **Severity:** **Medium**
9. **User impact:** A user or legacy session selecting `'light'` unexpectedly gets dark `'midnight'`, and theme card swatches show inaccurate colors.
10. **Proposed minimal correction:** Split `if (theme === 'system')` from `else if (theme === 'light') { resolved = 'lavender'; }`; sync `PALETTES` hexes with `src/app.css`; align Rust `default_theme()` to `"lavender"` (or document intentionally).
11. **Regression tests required:**
    - Vitest: mock `matchMedia('(prefers-color-scheme: dark)')` returning `true`, verify `applyTheme('light')` sets `'lavender'` and `applyTheme('system')` sets `'midnight'`.
    - Vitest: `PALETTES` `accent`, `bg`, `text` values match `src/app.css` theme tokens with 0 mismatches.

---

### `SET-06` — Hardcoded Developer Username Vault Path Fallback (`C:\Users\[LOCAL_USER]\...`)
1. **Finding ID:** `SET-06` (matches `AUD-23` part 1)
2. **Description:** Both `SettingsModal.svelte` and `src/lib/services/ipc.ts` fall back to the developer's personal Windows path `'C:\\Users\\[LOCAL_USER]\\Documents\\Notebox'`.
3. **Reproduction steps:**
   1. Run the frontend outside Tauri (dev preview/browser) or before `get_vault_path` resolves / on IPC failure.
   2. Open Settings → `Storage` and inspect `Local Vault Directory`.
4. **Expected behavior:** Display a neutral loading/unconfigured placeholder (e.g., `'Vault path unavailable'` or `''`) when `vaultPath` is unavailable.
5. **Actual behavior:** Displays `C:\Users\[LOCAL_USER]\Documents\Notebox` to any user whose `vaultPath` is empty or fails to load.
6. **Affected component:** `SettingsModal.svelte`, `src/lib/services/ipc.ts`.
7. **Relevant source location:** [SettingsModal.svelte:515](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L515), [ipc.ts:368](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/services/ipc.ts#L368).
8. **Severity:** **Medium**
9. **User impact:** Exposes a developer's local username/path in production UI and misleads users about where their notes are stored if IPC fails.
10. **Proposed minimal correction:** Replace `'C:\\Users\\[LOCAL_USER]\\Documents\\Notebox'` in `ipc.ts:368` with `''` and in `SettingsModal.svelte:515` with `'Unavailable (local vault not connected)'` (or `'Loading vault path...'`).
11. **Regression tests required:**
    - Vitest: assert `grep`/source of `src/` contains zero occurrences of `[LOCAL_USER]` and `sessionService.getVaultPath()` returns `''` in non-Tauri environments.

---

### `SET-07` — `Copy Path` Silently Fails on Clipboard Error or Empty Vault Path
1. **Finding ID:** `SET-07` (matches `AUD-23` part 5)
2. **Description:** Clicking `Copy Path` in `Settings > Storage` silently ignores empty `appState.vaultPath` and swallows `navigator.clipboard.writeText` rejections with an empty `.catch(() => {})`.
3. **Reproduction steps:**
   1. Open Settings → `Storage` when `appState.vaultPath` is `''` or when clipboard permission is denied.
   2. Click `Copy Path`.
4. **Expected behavior:** Button is `disabled` when `vaultPath` is empty, and clipboard failures surface a visible error notification/message (while `Copied!` feedback only clears after the latest timer).
5. **Actual behavior:** Button stays clickable and performs a silent no-op when empty or when `writeText` rejects (`SettingsModal.svelte:92-99`).
6. **Affected component:** `SettingsModal.svelte`.
7. **Relevant source location:** [SettingsModal.svelte:23, 92-99, 501-509](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L92-L99).
8. **Severity:** **Medium**
9. **User impact:** Users receive no indication that copying failed or that no vault path is loaded.
10. **Proposed minimal correction:** Disable `Copy Path` when `!appState.vaultPath`, clear any prior `copiedTimer` before setting a new 2s timeout, and show an error toast/inline status on clipboard failure.
11. **Regression tests required:**
    - Vitest: mock `navigator.clipboard.writeText` rejecting and verify error feedback is triggered; verify empty `vaultPath` disables the button.

---

### `SET-08` — `General` Auto-Save (`Active (400ms)`) & `Disk Sync: Immediate` Claims Contradict Actual Implementation
1. **Finding ID:** `SET-08` (matches `AUD-23` part 3)
2. **Description:** The `Live Auto-Save & WAL Mode` card in `Settings > General` claims `Active (400ms)` and `Disk Sync: Immediate`, whereas content saves debounce at `500ms`, session/settings saves debounce at `1000ms` with no close-time flush, and SQLite runs `PRAGMA synchronous = NORMAL`.
3. **Reproduction steps:**
   1. Open Settings → `General` and read the `Live Auto-Save & WAL Mode` card (`:289-309`).
   2. Compare against `appState.svelte.ts` timers (`:518`, `:550`, `:678`) and `src-tauri/src/db/mod.rs:58-59`.
4. **Expected behavior:** Reported auto-save debounce and durability mode accurately match the actual runtime intervals and SQLite configuration (or timers are unified to match the stated `400ms`).
5. **Actual behavior:**
   - Title edits debounce `400ms` (`appState.svelte.ts:518`).
   - Body edits debounce `500ms` (`appState.svelte.ts:550`).
   - Session/settings persistence debounces `1000ms` (`appState.svelte.ts:678`) with no `beforeunload`/window-close flush.
   - SQLite configures `PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;` (`db/mod.rs:58-59`), which is WAL-safe for app crashes but not `synchronous = FULL` immediate OS-level disk flush on every commit.
6. **Affected component:** `SettingsModal.svelte`, `appState.svelte.ts`, `src-tauri/src/db/mod.rs`.
7. **Relevant source location:** [SettingsModal.svelte:295-307](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L295-L307), [appState.svelte.ts:515-518, 547-550, 674-679](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L515-L550), [db/mod.rs:56-60](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/db/mod.rs#L56-L60).
8. **Severity:** **Medium**
9. **User impact:** Overstates persistence guarantees and misreports timing; combined with the un-flushed 1000ms session debounce, rapid close after changing a setting can silently lose the preference.
10. **Proposed minimal correction:** Unify content/title auto-save debounce or display accurate copy (e.g., `Active (400–500ms)` and `WAL Mode (Normal Sync)`), and flush pending `autoSaveTimer`/`sessionSaveTimer` on window close/beforeunload. Keep `SETT-01` regex (`SQLite WAL Journal: Active`) satisfied in `phase-2-3-polish.test.ts:194`.
11. **Regression tests required:**
    - Vitest: verify `SETT-01` still passes; test close/flush helper executes pending `persistSession()` synchronously/immediately without waiting 1000ms.

---

### `SET-09` — `Total Notes` Shows Filtered List Count & `Database & Vault Status` Is Hardcoded
1. **Finding ID:** `SET-09` (matches `AUD-23` parts 2 & 4)
2. **Description:** `Settings > Storage` displays `appState.notes.length` (the currently active Sidebar filter count) as `Total Notes`, and hardcodes the `Connected & Verified` database status badge without checking actual backend connectivity.
3. **Reproduction steps:**
   1. Select an empty folder (or `Recently Deleted` containing 2 trashed notes).
   2. Open Settings → `Storage` and inspect `Total Notes` and `Database & Vault Status`.
4. **Expected behavior:** `Total Notes` displays total active notes in the vault (`appState.allCount`), and `Database & Vault Status` reflects actual initialization/IPC health (`Connected` vs `Disconnected / Error` when not in Tauri or if DB IPC fails).
5. **Actual behavior:** `SettingsModal.svelte:562` renders `{appState.notes.length}` (showing `0` in an empty folder or `2` when viewing Trash), and `:556` renders static `Connected & Verified` even in browser fallback mode or after IPC failures.
6. **Affected component:** `SettingsModal.svelte`, `appState.svelte.ts`.
7. **Relevant source location:** [SettingsModal.svelte:553-563](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L553-L563), [appState.svelte.ts:91, 315-341](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L315-L341).
8. **Severity:** **Medium**
9. **User impact:** Users see their vault appear empty (`0` Total Notes) when viewing an empty folder or see false green `Connected & Verified` status if backend initialization/IPC fails.
10. **Proposed minimal correction:** Change `{appState.notes.length}` to `{appState.allCount}` (update `SETT-03` in `phase-2-3-polish.test.ts:209` in lockstep), and track `dbConnected` / `isTauri` in `appState` from `init()` / IPC health to drive the badge dynamically.
11. **Regression tests required:**
    - Vitest: update `SETT-03` to assert `{appState.allCount}`; add unit test verifying `Total Notes` equals `allCount` while `selectedFolderId` points to an empty folder.

---

### `SET-10` — Shortcuts Catalog Drift, Missing `Ctrl+,`, and Unguarded Modal Shortcuts
1. **Finding ID:** `SET-10` (matches `AUD-11` & `AUD-36` part 1)
2. **Description:** `Settings > Shortcuts` omits 3 live shortcuts (`Ctrl+Shift+S`, `Ctrl+P`, `Ctrl+Shift+P`), no `Ctrl+,` Settings shortcut exists, `Ctrl+F` and `Ctrl+H` duplicate the exact same Find & Replace UI, and global shortcuts in `+page.svelte` still fire while `SettingsModal` (or any other modal) is open.
3. **Reproduction steps:**
   1. Press `Ctrl+,` anywhere in the app → nothing happens.
   2. Open Settings → `Shortcuts` and search for `Pin` or `Export` or `Print` → 0 results for `Ctrl+Shift+P`, `Ctrl+Shift+S`, `Ctrl+P`.
   3. With `SettingsModal` open, press `Ctrl+K`, `Ctrl+N`, `Ctrl+W`, or `Ctrl+1` → background workspace mutates behind the modal.
4. **Expected behavior:** `Ctrl+,` opens/toggles `SettingsModal` and appears in the catalog; all live global shortcuts are listed in a single shared registry; `handleKeydown` ignores workspace shortcuts while a modal is open (`hasOpenModal`).
5. **Actual behavior:** `+page.svelte:70-166` has no `Ctrl+,` handler and no modal guard; `SettingsModal.svelte:41-67` hardcodes 21 items missing `Ctrl+Shift+S` (`+page.svelte:104-106`), `Ctrl+P` (`:125-127`), and `Ctrl+Shift+P` (`:119-124`). Also `Ctrl+1/2/3` (`:128`) and `Ctrl+N/T/W/S/F/H/K` do not exclude `e.altKey`, and `Ctrl+F` (`:107`) opens the same Find+Replace bar as `Ctrl+H` (`:110`).
6. **Affected component:** `SettingsModal.svelte`, `src/routes/+page.svelte`, `appState.svelte.ts`.
7. **Relevant source location:** [SettingsModal.svelte:41-67](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L41-L67), [+page.svelte:70-166](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte#L70-L166).
8. **Severity:** **Medium**
9. **User impact:** Keyboard users cannot open Settings with `Ctrl+,`, cannot discover `Pin` (`Ctrl+Shift+P`) or `Export` (`Ctrl+P` / `Ctrl+Shift+S`) in the Shortcuts reference, and risk mutating tabs/notes behind open dialogs.
10. **Proposed minimal correction:** Extract a shared shortcut metadata array, add `Ctrl+,` (`e.key === ','`) in `+page.svelte` (plus catalog entries for `Ctrl+,`, `Ctrl+Shift+S`, `Ctrl+P`, `Ctrl+Shift+P`), and guard `+page.svelte:70` with `if (appState.hasOpenModal) return;`.
11. **Regression tests required:**
    - Vitest: verify `Ctrl+,` opens `SettingsModal`; verify global shortcuts (`Ctrl+N`, `Ctrl+W`, `Ctrl+K`) are blocked when `settingsOpen === true`; verify catalog covers every `+page.svelte` shortcut.

---

### `SET-11` — Live Specimen Line-Height Mismatch (`1.65` vs `1.7`/`1.75`) & Invalid `py-0.2` Utility
1. **Finding ID:** `SET-11` (matches `AUD-36` parts 2 & 3)
2. **Description:** `Settings > Editor` Live Typography Specimen displays and styles `1.65 line-height` while `.ProseMirror` renders `1.7` (`app.css:933`) / `1.75` (`app.css:430`), and theme type badges in `Settings > Appearance` use invalid Tailwind class `py-0.2`.
3. **Reproduction steps:**
   1. Inspect `SettingsModal.svelte:471, 473` vs `src/app.css:430, 933`.
   2. Inspect `SettingsModal.svelte:343` (`class="text-[9.5px] px-1 py-0.2 ..."`).
4. **Expected behavior:** Specimen `line-height` matches `.ProseMirror` (`1.7` or unified `--editor-line-height`), and theme type badge uses valid `py-0.5` (`2px`) on a clean font size (`10px`).
5. **Actual behavior:** Specimen shows `1.65` while actual editor uses `1.7`; `py-0.2` produces `0px` vertical padding because `0.2` is not a Tailwind spacing step.
6. **Affected component:** `SettingsModal.svelte`, `src/app.css`.
7. **Relevant source location:** [SettingsModal.svelte:343, 471, 473](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L343), [app.css:430, 933](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css#L430).
8. **Severity:** **Medium**
9. **User impact:** Preview specimen slightly misrepresents editor vertical rhythm, and theme `light`/`dark` pills render with collapsed vertical padding.
10. **Proposed minimal correction:** Unify line-height via `--editor-line-height: 1.7` in `app.css` and `SettingsModal.svelte:471, 473`; change `py-0.2` to `py-0.5` (and `text-[9.5px]` to `text-[10px]`).
11. **Regression tests required:**
    - Vitest: assert zero `py-0.2` occurrences in `SettingsModal.svelte` and consistent `line-height` token usage.

---

### `SET-12` — `SettingsModal` Accessibility, Contrast & Selection Styling Defects
1. **Finding ID:** `SET-12` (consolidates Settings-specific parts of `AUD-03`, `AUD-17`, `AUD-18`, `AUD-20`, `AUD-24`, `AUD-29`, `AUD-30`, `AUD-31`, `AUD-50`)
2. **Description:** `SettingsModal` has WCAG contrast failures (`text-white` on `--accent` and `opacity-*` dimming), unlabeled inputs, missing ARIA states/live regions, duplicate `<main>`, focus-trap gaps (includes disabled controls, no drift recovery, no invoker focus restore), and a double border on selected theme cards.
3. **Reproduction steps:**
   1. Open Settings across themes (`Midnight`, `Forest`, `Warm Paper`, `Ocean`, `Sunset`), switch to `Editor` (`Word Wrap: Enabled` / active size preset) and `Appearance` (`opacity-60`), `Storage` (`opacity-60`), `Shortcuts` (`opacity-40`).
   2. Navigate via keyboard (`Tab` / `Shift+Tab`, `Escape`) and inspect DOM roles/labels.
4. **Expected behavior:** All text & buttons meet WCAG 2.1 AA (`>=4.5:1`), all inputs/toggles have accessible names & `aria-pressed`, no duplicate `<main>`, focus trap skips disabled controls and restores focus to the invoker button on close, and selected theme cards use a single clean `1.5px` border.
5. **Actual behavior:**
   - `text-white` on `bg-[var(--accent)]` (`SettingsModal.svelte:440, 461`) fails `4.5:1` in 5/6 themes (`2.14:1` Midnight, `2.54:1` Forest, `2.80:1` Sunset, `3.21:1` Warm Paper, `4.10:1` Ocean).
   - `opacity-40/60/70` (`:343, 471, 561, 565, 569, 615, 662, 667`) drops calibrated `--text-tertiary`/`--text-secondary` below `4.5:1` (`1.85–3.77:1`).
   - Font-size range `<input>` (`:424`) and shortcut search `<input>` (`:587`) lack `<label>`/`aria-label` (and slider lacks `aria-valuetext`); option/toggle buttons (`:218-250, 326, 377-400, 434, 455`) lack `aria-pressed`; `:202` adds a second `<main>` landmark; `:629-633` lacks `role="status"` live region; `:108-122` trap omits `:not([disabled])` and drift check; closing Settings drops focus to `document.body`; `:328` stacks `border + ring-1 + ring-offset-1` (double border).
6. **Affected component:** `SettingsModal.svelte`, `src/app.css`.
7. **Relevant source location:** [SettingsModal.svelte:101-136, 165-173, 202, 218-250, 326-345, 377-400, 424-465, 471, 561-569, 587, 615, 629-633, 662-667](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L101-L136).
8. **Severity:** **Medium** *(contains `High` contrast sub-items `AUD-03`/`AUD-24`)*
9. **User impact:** Screen-reader and keyboard users encounter unlabeled sliders/search fields, lost focus on close, and low-contrast labels/buttons across 5 themes.
10. **Proposed minimal correction:** Replace `text-white` with `var(--accent-contrast)` (`bg-[var(--accent-solid,var(--accent))]`); remove `opacity-40/60/70` from readable text; swap `<main>` (`:202`) to `<div>`; add `aria-label` + `aria-valuetext` on slider & search input; add `aria-pressed`; add `role="status"` on shortcut filter count/empty state; use shared dialog action (window `Escape`, `:not([disabled])` trap, invoker restore); replace `ring-1 ring-offset-1` with single `1.5px` `--border-card-active`.
11. **Regression tests required:**
    - Vitest contrast check across all 6 themes (`>=4.5:1` for `--accent-contrast` and zero `opacity-[467]0` on readable text in `SettingsModal.svelte`).
    - Vitest/DOM check: zero unlabeled inputs, single `<main>` on page, and focus restored to Settings gear button on close.

---

### `SET-13` — Documented Editor/Storage Controls Absent & `zoomLevel` Unpersisted
1. **Finding ID:** `SET-13`
2. **Description:** `docs/uiux/06_SETTINGS_AND_THEME_IMPLEMENTATION.md` specifies Settings controls that are absent in `SettingsModal.svelte` (`Font family`, `line height`, `tab size`, `spellcheck`, `Reveal in File Explorer`), while active Editor `zoomLevel` (`10%–500%`) is omitted from both `SettingsModal` and `SessionState` persistence.
3. **Reproduction steps:**
   1. Compare `06_SETTINGS_AND_THEME_IMPLEMENTATION.md:9-10, 36` against `SettingsModal.svelte:406-574`.
   2. Zoom Editor to `130%` via `StatusBar` `+` or `Ctrl+=`, then restart Notebox.
4. **Expected behavior:** Documentation and implemented Settings controls align, and user clarification establishes whether `zoomLevel` and `Font Family` / `Reveal in File Explorer` belong in scope.
5. **Actual behavior:** `SettingsModal > Editor` only exposes `Editor Font Size` and `Word Wrap`; `--font-sans` and `--font-mono` (`app.css:5-6`) are static; `Storage` has `Copy Path` without `Reveal in File Explorer`; `appState.zoomLevel` (`appState.svelte.ts:56, 747-761`) is not saved in `SessionState` (`types/index.ts:73-90`, `models/session.rs:19-47`) and always resets to `100%` on restart.
6. **Affected component:** `SettingsModal.svelte`, `appState.svelte.ts`, `types/index.ts`, `models/session.rs`, `docs/uiux/06_SETTINGS_AND_THEME_IMPLEMENTATION.md`.
7. **Relevant source location:** [06_SETTINGS_AND_THEME_IMPLEMENTATION.md:9-10, 36](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/06_SETTINGS_AND_THEME_IMPLEMENTATION.md#L9-L10), [SettingsModal.svelte:406-574](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L406-L574), [appState.svelte.ts:56, 682-699, 747-761](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L56), [app.css:5-6](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css#L5-L6).
8. **Severity:** **Low**
9. **User impact:** Zoom resets to `100%` on every restart, and documented typography/explorer capabilities are unavailable in UI.
10. **Proposed minimal correction:** Do not invent new controls until user clarifies scope (`Section 7`); update `06_SETTINGS_AND_THEME_IMPLEMENTATION.md` to match approved scope and optionally add `zoom_level` (`#[serde(default = "default_zoom")]`) to `SessionState` if persistence is desired.
11. **Regression tests required:**
    - If `zoom_level` persistence is approved: Rust `SessionState` legacy JSON deserialization test + Vitest `persistSession`/`init` round-trip test.

---

## 4. Design Recommendations (`SET-DR-01` – `SET-DR-04`)

- **`SET-DR-01` (Initial Modal Focus on Close `X`):** `SettingsModal.svelte:127-134` focuses the top-right `X` close button `40ms` after opening (`AUD-53`). Focusing the active category button in the left nav rail (or modal heading `tabindex="-1"`) avoids accidental dismissal when pressing `Enter`/`Space`.
- **`SET-DR-02` (Quadruple `Word Wrap` Duplication):** `appState.wordWrap` is toggled in 4 separate UI locations ([TitleBar.svelte:176](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TitleBar.svelte#L176), [Toolbar.svelte:311](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte#L311), [StatusBar.svelte:97](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/StatusBar.svelte#L97), [SettingsModal.svelte:455](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L455)), consuming `32px` of narrow `Toolbar` width (`AUD-27`). Removing the duplicate `Toolbar` button (pending `CORR-11` approval) reduces clutter.
- **`SET-DR-03` (`SettingsModal` Category Persistence & Reset):** `activeCategory` (`SettingsModal.svelte:21`) stays on whichever category was last viewed during the same app session, then resets to `'general'` on restart. Decide intentionally whether opening Settings should always start on `'general'` or persist across sessions.
- **`SET-DR-04` (Cross-Platform Shortcut Labels):** `SettingsModal.svelte:43-66` hardcodes `'Ctrl + ...'` even though `+page.svelte:72` handles `e.ctrlKey || e.metaKey` (`Cmd` on macOS, as noted in `db/mod.rs:270`). Consider platform-aware `Cmd`/`Ctrl` formatting if macOS builds are targeted.

---

## 5. Hypotheses (`SET-H-01` – `SET-H-03`)

- **`SET-H-01` (Lost Preference Changes on Rapid App Close):** Because `SettingsModal` delegates persistence to `appState.scheduleSessionSave()` (`1000ms` timeout at `appState.svelte.ts:674-679`) and neither `+page.svelte` nor `TitleBar.svelte` nor `src-tauri/src/lib.rs` flushes `sessionSaveTimer` on `beforeunload` or window close, toggling a preference (`startupView`, `confirmTagDelete`, `confirmPermanentDelete`, `fontSize`, `wordWrap`, `theme`) and closing Notebox within `<1000ms` will likely drop the change. *(Code-observed mechanism; not runtime-executed in this read-only audit.)*
- **`SET-H-02` (External `<a target="_blank">` Links in `About` Tab):** `SettingsModal.svelte:688-706` uses plain HTML `<a target="_blank" rel="noreferrer">` for `GitHub Repository` and `MIT License` instead of `@tauri-apps/plugin-opener` (`openUrl()`), despite `opener:default` being declared in `src-tauri/capabilities/default.json:8` (`AUD-56`). In Windows WebView2, clicking these may fail or open unexpectedly inside the app, and `color: var(--accent)` gives `3.21:1` contrast on Warm Paper.
- **`SET-H-03` (`SettingsModal` Scrollability at `800×500` Across Uncaptured Tabs):** Phase 1 (`20_PHASE_1_IMPLEMENTATION_REPORT.md:65, 77`) verified `Shortcuts` (`365px` overflow, scrollable) and `Appearance` at `1200×800`, leaving `General`, `Editor`, `Storage`, and `About` uncaptured post-Phase 1. Based on `<main class="... overflow-y-auto">` (`SettingsModal.svelte:202`) and `.settings-dialog-surface` (`app.css:946-950`), all 4 remaining tabs should clamp to `768×468` and scroll cleanly at `800×500`, pending runtime capture.

---

## 6. Unverified States (`SET-UV-01` – `SET-UV-04`)

- **`SET-UV-01` (Post-Phase 1 Native Screenshots for 4 Settings Tabs):** Live WebView2 PNGs post-Phase 1 exist only for `Appearance` (`1200×800`) and `Shortcuts` (`1200×800`, `800×500`) in `docs/uiux/phase-1-evidence/`. `General`, `Editor`, `Storage`, and `About` lack post-Phase 1 native PNG verification.
- **`SET-UV-02` (Live Runtime Lock/Unlock + Restart & `About` Link Clicks):** Runtime execution of locking an open note, inspecting `.notebox/session.json` on disk, restarting Notebox, clicking `GitHub Repository`/`MIT License`, and rejecting `navigator.clipboard.writeText` on `Copy Path` in `notebox.exe` was not run in this read-only audit.
- **`SET-UV-03` (Assistive Technology Speech Output):** Live screen-reader output (NVDA / Windows Narrator) for `SettingsModal` slider, checkboxes, theme cards, and shortcut filtering is unverified (`AUD-58`).
- **`SET-UV-04` (Backend Vault Path Migration & Session Corruption Paths):** Runtime behavior of `default_vault_path()` legacy folder renames (`NoteFlow` / `Vellum` → `Notebox` in `src-tauri/src/db/mod.rs:318-377`) and malformed `session.json` error handling (`commands/session.rs:24`) were inspected in source only.

---

## 7. Unsupported / Ambiguous Controls Flagged for User Clarification

1. **`Interface density` (`SettingsModal.svelte:374-402`):** `00_REQUIREMENTS_MATRIX.md:92` (`DEF-34`) marked it `DEFERRED`, whereas `19_UI_UX_REMEDIATION_ROADMAP.md:214` plans to wire `data-density` + `SessionState.density`. **Clarify:** Implement `Compact`/`Comfortable`/`Spacious` token scaling + persistence in Phase 4, or remove/disable the control?
2. **Documented-Only Editor & Storage Controls (`06_SETTINGS_AND_THEME_IMPLEMENTATION.md:9-10, 36`):** Doc `06` mentions `Font family` (System Sans, SF Pro, Inter, Monospace), `line height`, `tab size`, `spellcheck`, and `Reveal in File Explorer`, none of which exist in `SettingsModal.svelte`. **Clarify:** Were these intentionally excluded from v0.1.0 (update doc `06` to match reality), or should any be built?
3. **`Word Wrap` Consolidation (`SettingsModal.svelte:450-465` vs `TitleBar`, `Toolbar`, `StatusBar`):** All 4 controls toggle the same `appState.wordWrap` boolean. **Clarify:** Approve removing the duplicate `WrapText` button from `Toolbar.svelte:311` (and updating `CORR-11` test) while keeping `Settings > Editor`, `TitleBar`, and `StatusBar`?
4. **`Default Startup View` Scope (`SettingsModal.svelte:212-252`):** Currently `All Notes` and `Pinned Notes` still restore previously open tabs (`savedSession.tabs`) and only override the `NoteList` sidebar filter. **Clarify:** Is that Notepad-style tab restoration intentional for all 3 startup-view options (only changing the `NoteList` filter), or should `All Notes`/`Pinned Notes` affect opened tabs too?
5. **Note-Lock Policy & Session Storage (`PasswordModal.svelte`, `session.rs`):** There is no lock-behavior preference in `SettingsModal`. **Clarify:** Confirm that locking a note should save/prompt-if-dirty and immediately close/redact its open tab, AND that `persistSession()` must omit/redact `content` for locked notes so restarting requires password re-entry.
6. **Editor `Zoom` Persistence & Unified `Line-Height`:** `zoomLevel` (`10%–500%`) is not in `SettingsModal` and resets to `100%` on restart; `SettingsModal:471` shows `1.65` line-height vs `.ProseMirror` `1.7` (`app.css:933`) / `1.75` (`app.css:430`). **Clarify:** Keep `zoomLevel` transient per-session or persist in `SessionState`? And confirm `1.7` as the single ProseMirror + Specimen line-height?
7. **Shortcut Overlaps (`Ctrl+F` vs `Ctrl+H`; `Ctrl+P` vs `Ctrl+Shift+S`):** Both `Ctrl+F` and `Ctrl+H` open the full `FindReplace` bar; both `Ctrl+P` and `Ctrl+Shift+S` open `ExportModal`. **Clarify:** Should `Ctrl+F` open a compact Find-only bar (`19_UI_UX_REMEDIATION_ROADMAP.md:205`)? Should `Ctrl+P` invoke `window.print()` directly or remain an `ExportModal` alias?
8. **Legacy `'light'` Theme Resolution (`appState.svelte.ts:259` vs `app.css:271`):** Confirm `'light'` should resolve unconditionally to `'lavender'`, decoupled from `'system'` OS `prefers-color-scheme: dark`.
