# Notebox Phase 2 — Stage C Native Windows WebView2 QA Report

**Environment & Isolation Proof**
- **Repo / Binary:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow` (`src-tauri/target/debug/notebox.exe`, built `2026-12-07 13:55:31` for full matrix; rechecked `2026-12-07 14:17:33` / `build/index.html 14:17:03` post-#106 for `FindReplace` & narrow `TabBar`)
- **Runtime:** Native Windows WebView2 (`http://tauri.localhost/`, `Edg/158.0.0.0`) over CDP `127.0.0.1:9230`
- **Mandatory First Assertion:** `Boolean(window.__TAURI_INTERNALS__) === true`, `get_vault_path()` === `C:\Users\[LOCAL_USER]\.gemini\antigravity\brain\[SESSION_ID]\scratch\stage-c-isolated-vault`
- **Safety:** Zero source edits (`src/`, `src-tauri/`, `tests/` read-only); `C:\Users\[LOCAL_USER]\Documents\Notebox` untouched; all spawned `notebox.exe` and Vite processes stopped (`Get-Process notebox` empty).

---

## 1. Baseline vs Final Comparison Summary

| Area | Phase 2 Baseline (`NATIVE_BASELINE_NOTES.md`) | Stage C Final (Native WebView2, `stage-c-isolated-vault`) | Status |
|---|---|---|---|
| **StatusBar (`1024x768` w/ backlinks)** | 4 items wrapped to 2 lines (`33px` child rect > `28px` `clientHeight`) | `scrollHeight: 28px`, `0` wrapped labels (`🔗 2 backlinks` visible), `0` orphan `\|` | **PASS** |
| **StatusBar (`800x600` / `800x500` / collapsed)** | Single-line via media query hiding metrics (`<=900px`) | `28px` `scrollHeight`, `0` orphan `\|`; `800x600_collapsed` restores all 6 metrics (`Saved`, words, `🔗 2 backlinks`, `Ln/Col`, `100%`, `Wrap`) | **PASS** |
| **Sidebar Quick Access (`800x600` / `800x500`)** | `"Recently Deleted"` wrapped onto 2 lines at `200px` width | `1` line across all 4 items (`All Notes`, `Pinned`, `Checklists`, `Recently Deleted`), equal `labelLeft`, `All Notes 0` when all active notes trashed | **PASS** |
| **Editor 2-Line Phantom Scroll** | `scrollHeight: 679 > clientHeight: 620` (`+59px` phantom scrollbar) | `scrollHeight === clientHeight` (`0px` phantom overflow) at all 4 viewports (`1200x800`, `1024x768`, `800x600`, `800x500`, `800x600_collapsed`) | **PASS** |
| **TabBar Focus & Narrow Close `×`** | Active `×` clipped by `4.2px` at `800x600`; `:focus-visible` clipped `9px` at `1024x768` | Normal tabs (`120–131px`) & long-titled tab (`"Very Long Meeting Notes..."`) pass 4-sided `:focus-visible` unclipped (`left/right/top/bottom: true`, `Home`/`End`/`ArrowLeft` OK); at `800x500` (`185px` narrow `tablist`), `max-width: min(200px, 100%)` clamps long tab to `177px` (`close.insideTablist: true`, `insideScrollWindow: true`, `hitIsClose: true`); at `800x600` (`215px` `tablist`), `200px` tab fits cleanly | **PASS** |
| **Toolbar Right Utilities** | `0/5` clipped (included redundant `WrapText`) | `0/4` clipped at all 4 viewports; `WrapText` absent from Toolbar (`wrapTextButtons: 0`, `wrapSvg: 0`), preserved in TitleBar/StatusBar/Settings | **PASS** |
| **FindReplace Bar (`800x500`)** | `3` rows, `121px` height | Tightened to **`2` rows, `69px` height** (`offsetHeight: 69px`, `clientHeight: 68px` at `800x500` in both `forest` & `lavender`, `800x600`, `1024x768`; `37px` / `1` row at `1200x800` & `800x600_collapsed`); meets `<= 2` rows AND `<= 76px` | **PASS** |
| **6 Themes + Legacy `'light'`** | 6 themes switched cleanly | All 6 themes (`warm-paper`, `midnight`, `forest`, `ocean`, `lavender`, `sunset`) verified at `1200x800` (`0` overflow); cold start w/ `"theme": "light"` under Windows dark mode (`AppsUseLightTheme=0`, `mmDark=true`) resolves to `lavender` | **PASS** |
| **3 Interface Densities** | Compact/Comfortable/Spacious produced identical `32px` / `10px 12px` DOM | `data-density` switches nav rows `28 / 32 / 36px`, card padding `7px 10px / 10px 12px / 13px 14px`, card gap `6 / 8 / 10px`, tab height `24 / 28 / 30px`; `0` horizontal overflow | **PASS** |
| **Settings `fontSize` Live Update** | `.ProseMirror` stayed `15px` when `fontSize` set to `21` | `15px -> 21px` updates computed `.ProseMirror` `fontSize` to `21px` immediately; 6 Settings tabs fit `800x500`; `0` hardcoded `[LOCAL_USER]`; `Connected & Verified`, `Total Notes 12` | **PASS** |
| **Recently Deleted & Undo Toast** | `Pin`/`Lock` missing; no Undo toast | `Move to Trash` shows `7s` `Undo` toast (survives theme switch, guards double-click, auto-expires at `7.9s`, restores ID/folder/tags/tab); trashed tab shows `Pin`/`Lock` + Read-Only banner + `Restore` | **PASS** |
| **Lock Security (`session.json`)** | — | Locking open `Secret Note` closes tab immediately; `0` plaintext chars in `session.json` after flush (`hadPlaintextBeforeLock: true -> false`); `PasswordModal` unlock reopens plaintext | **PASS** |
| **ExportModal & FindReplace Enter** | `Escape` did not close `ExportModal` | `Escape` closes `ExportModal` immediately; HTML export escapes `<title>Export A &amp; B &lt;i&gt;Test&lt;/i&gt;</title>`; `FindReplace` `3× Enter` keeps `findInput` focus (`1 of 6`..`4 of 6`), `0` body edits | **PASS** |
| **Full Process Restart** | — | Restarting `notebox.exe` preserves `density='compact'`, `fontSize=21`, `startupView='pinned'`, `zoomLevel=110`, `sortBy='title'`, `PINNED \| 2 notes` filter, and `9` open tabs | **PASS** |

---

## 2. Part A — Viewport Matrix (`forest` & `lavender`)

All measurements captured via CDP on `notebox.exe` (`stage-c-isolated-vault`) after #93 rebuild, with `FindReplace` and narrow `TabBar` re-verified on `notebox.exe` (`14:17:33`) post-#106 (`forest` `FindReplace` measured across all 5 viewports; `lavender` `FindReplace` re-measured at `800x500`, other `lavender` viewports prior to #106 noted with `*`):

| Theme | Viewport | Panels (`sidebar / notelist / editor`) | StatusBar (`sh`, `wrapped`, `orphan \|`, shown metrics) | Sidebar Quick Access (`lines`, `leftsEq`) | Editor 2-line `phantomPx` | Toolbar (`clipped`, `WrapText`) | FindReplace (`h`, `rows`) |
|---|---|---|---|---|---|---|---|
| `forest` | `1200x800` | `240 / 300 / 620` | `28px`, `0`, `0`, all 6 | `[1,1,1,1]`, `true` | `0px` (`620/620`) | `0/4`, `0` | `37px`, `1` row |
| `forest` | `1024x768` | `240 / 300 / 444` | `28px`, `0`, `0`, 5 (pos hidden) | `[1,1,1,1]`, `true` | `0px` (`588/588`) | `0/4`, `0` | `69px`, `2` rows |
| `forest` | `800x600` | `203 / 253 / 320` | `28px`, `0`, `0`, 3 (Save, Zoom, Wrap) | `[1,1,1,1]`, `true` | `0px` (`428/428`) | `0/4`, `0` | `69px`, `2` rows |
| `forest` | `800x500` | `203 / 253 / 320` | `28px`, `0`, `0`, 3 (Save, Zoom, Wrap) | `[1,1,1,1]`, `true` | `0px` (`328/328`) | `0/4`, `0` | `69px`, `2` rows |
| `forest` | `800x600_collapsed` | `0 / 0 / 788` | `28px`, `0`, `0`, **all 6 restored** | N/A (collapsed) | `0px` (`428/428`) | `0/4`, `0` | `37px`, `1` row |
| `lavender` | `1200x800` | `240 / 300 / 620` | `28px`, `0`, `0`, all 6 | `[1,1,1,1]`, `true` | `0px` (`620/620`) | `0/4`, `0` | `45px*`, `1` row |
| `lavender` | `1024x768` | `240 / 300 / 444` | `28px`, `0`, `0`, 5 (pos hidden) | `[1,1,1,1]`, `true` | `0px` (`588/588`) | `0/4`, `0` | `79px*`, `2` rows |
| `lavender` | `800x600` | `203 / 253 / 320` | `28px`, `0`, `0`, 3 (Save, Zoom, Wrap) | `[1,1,1,1]`, `true` | `0px` (`428/428`) | `0/4`, `0` | `79px*`, `2` rows |
| `lavender` | `800x500` | `203 / 253 / 320` | `28px`, `0`, `0`, 3 (Save, Zoom, Wrap) | `[1,1,1,1]`, `true` | `0px` (`328/328`) | `0/4`, `0` | `69px`, `2` rows |
| `lavender` | `800x600_collapsed` | `0 / 0 / 788` | `28px`, `0`, `0`, **all 6 restored** | N/A (collapsed) | `0px` (`428/428`) | `0/4`, `0` | `45px*`, `1` row |

**Detailed Viewport Notes:**
- **StatusBar backlinks at `1024x768`:** `"Alpha"` active with `"🔗 2 backlinks"` renders on a single line (`scrollHeight: 28px`, `0` wrapped labels, `0` orphaned `|`).
- **Sidebar `{allCount}` = `0`:** Trashing all 12 active notes and returning to `All Notes` displays `"All Notes 0"`; restoring returns `"All Notes 12"`.
- **TabBar (`1200x800 -> 800x500`):** At `1200x800` (`tablist.clientWidth: 485px`) and `1024x768` (`309px`), all tabs including the `200px` `"Very Long Meeting Notes..."` tab have `close.insideTablist: true`, `hitIsClose: true`, and 4-sided unclipped `:focus-visible`. Post-#102 recheck (`forest` & `lavender`): at `800x600` (`215px` `tablist`), the `200px` long tab has `close.insideTablistRect: true`, `insideScrollWindow: true`, `hitIsClose: true`, and 4-sided `:focus-visible` unclipped (`left/right/top/bottom: true`); at `800x500` (`185px` narrow `tablist` with scroll arrows), `max-width: min(200px, 100%)` clamps the long tab to `177px` (`close.insideTablistRect: true`, `insideScrollWindow: true` `[1069, 1254]`, `hitIsClose: true`), and `:focus-visible` via `End` / `Home` / `ArrowLeft` is 4-sided unclipped (`allFourUnclipped: true`).
- **`FindReplace` Post-#106 (`800x500`):** Re-verified `offsetHeight: 69px` (`clientHeight: 68px`, `2` rows) at `800x500` in both `forest` and `lavender` (`37px` / `1` row at `1200x800` & `800x600_collapsed`), and `3× Enter` preserves `findInput` focus (`"1 of 6"`..`"4 of 6"`, `0` body edits).

---

## 3. Part B — 6 Themes (`1200x800`) & Legacy `'light' -> 'lavender'`

| Theme | `data-theme` | `--accent` | `body` `backgroundColor` | Panel Horizontal Overflow | StatusBar `sh` / `wrapped` / `orphan \|` |
|---|---|---|---|---|---|
| `warm-paper` | `warm-paper` | `#c48137` | `rgb(251, 248, 242)` | `false` (`0/3`) | `28px` / `0` / `0` |
| `midnight` | `midnight` | `#38bdf8` | `rgb(18, 24, 32)` | `false` (`0/3`) | `28px` / `0` / `0` |
| `forest` | `forest` | `#10b981` | `rgb(16, 28, 22)` | `false` (`0/3`) | `28px` / `0` / `0` |
| `ocean` | `ocean` | `#0284c7` | `rgb(240, 245, 250)` | `false` (`0/3`) | `28px` / `0` / `0` |
| `lavender` | `lavender` | `#8a4ef5` | `rgb(251, 247, 254)` | `false` (`0/3`) | `28px` / `0` / `0` |
| `sunset` | `sunset` | `#f97316` | `rgb(34, 24, 28)` | `false` (`0/3`) | `28px` / `0` / `0` |

- **Legacy `'light'` under Windows Dark Mode:** Verified OS `HKCU:\...\Personalize\AppsUseLightTheme = 0` (`matchMedia('(prefers-color-scheme: dark)').matches === true`). With `stage-c-isolated-vault\.notebox\session.json` set to `"theme": "light"`, cold-launching `notebox.exe` resolved `data-theme="lavender"` (`bodyBg: rgb(251, 247, 254)`, `--accent: #8a4ef5`).

---

## 4. Part C — 3 Interface Densities

| `data-density` | Quick Access Nav (`All Notes` / `Pinned` / `Recently Deleted`) | Folder Row (`Personal`) | Tag Row (`#important`) | `.notelist-card-item` Padding / Gap | Tab Height | Sidebar Horizontal Overflow |
|---|---|---|---|---|---|---|
| `compact` | `28px` | `28px` | `30px` | `7px 10px` / `6px` | `24px` | `false` |
| `comfortable` (baseline) | `32px` | `32px` | `36px` | `10px 12px` / `8px` | `28px` | `false` |
| `spacious` | `36px` | `36px` | `40px` | `13px 14px` / `10px` | `30px` | `false` |

Across all 6 themes × 3 densities (`18` combinations verified in `results_BC.json`), `hOverflow` remained `false` on Sidebar, NoteList, and Editor, and StatusBar remained `28px`.

---

## 5. Part D — Interactive, Security & Full Process Restart Workflows

1. **Multi-Tab Edit & Switch Flush:** Typed `" EDIT-ALPHA-FLUSH"` in `Tab Alpha`, immediately switched to `Tab Beta` before the 500ms autosave timer, typed `" EDIT-BETA-FLUSH"`, switched back, and waited 1.4s. Both `.ProseMirror` DOM and SQLite `read_note` IPC confirmed both edits persisted (`alphaDomHasEdit: true`, `alphaDbHasEdit: true`, `betaDomHasEdit: true`, `betaDbHasEdit: true`).
2. **Soft-Delete `Undo` Toast & ToastHost Theme Resilience:** Clicking `Move to Trash` on `Tab Gamma` (inside `Personal` with `#important`) closed the tab and opened `[role="status"]` `"Moved \"Tab Gamma\" to Trash Undo"` (`durationMs: 7000`). Switching theme `forest -> lavender -> forest` updated toast background/border cleanly (`rgb(250, 245, 251)` / `rgb(138, 78, 245)`). Double-clicking `Undo` rapidly restored `Tab Gamma` (`idMatch: true`, `folderIdMatch: true`, `tagsMatch: true`, `isTrashFalse: true`, `tabGammaRestored: true`, `toastDismissed: true`) with no duplicate/error. Expiration test confirmed toast appeared on soft-delete and auto-dismissed after `7.9s`.
3. **Recently Deleted Toolbar, Read-Only Banner, ConfirmModal & `emptyTrash`:**
   - Opening trashed `Trash Disp 1` in `Recently Deleted` kept `Pin Note` and `Lock Note` visible in Toolbar (`pinBtnPresent: true`, `lockBtnPresent: true`), set `.ProseMirror` `contenteditable="false"`, and rendered `[role="status"]` `"Note is in Recently Deleted — restore to edit."` with `Restore`. Clicking `Restore` removed the banner and restored `contenteditable="true"`.
   - `Permanently Delete Note` and `Delete All Notes in Recently Deleted` (`emptyTrash`) both opened `[role="alertdialog"]` (`ConfirmModal`) with `Cancel` focused (`focused: "Cancel"` across 3 triggers including cancel-then-reopen), and confirming `Delete` closed open trashed tabs (`t1ClosedAfterPermDelete: true`, `t2ClosedAfterEmptyTrash: true`).
4. **Note Lock Security (`session.json` Redaction):**
   - Verified `TOPSECRET-PLAINTEXT-42` was present in `session.json` while `Secret Note` was open unlocked (`hadPlaintextBeforeLock: true`).
   - Locking `Secret Note` via `Toolbar > Lock Note` + `PasswordModal` closed its tab immediately (`tabClosedImmediately: true`). Reading `stage-c-isolated-vault\.notebox\session.json` directly after the 1000ms session save flush confirmed `0` plaintext characters (`hasPlaintextInSessionAfterFlush: false`).
   - Clicking `Secret Note` in NoteList opened `PasswordModal`, and submitting the password unlocked and reopened the tab with `"TOPSECRET-PLAINTEXT-42"`.
5. **Settings (`fontSize`, `800x500` 6-Tab Fit, `Storage` Accuracy):**
   - Changing `Editor > Font Size` from `15` to `21` updated computed `.ProseMirror` `fontSize` from `"15px"` to `"21px"` immediately.
   - All 6 Settings tabs (`General`, `Appearance`, `Editor`, `Storage`, `Shortcuts`, `About`) fit within `800x500` (`fitsAll: true`).
   - Stripping the dynamic vault directory path confirmed `0` hardcoded `[LOCAL_USER]` strings (`anyHardcoded[LOCAL_USER]: false`); `Storage` displayed `Connected & Verified`, `Total Notes 12`, `Tags Indexed 4`, `Folders 3` (matching live vault IPC count `12`).
6. **`FindReplace` Keyboard Navigation:** Pressing `Ctrl+F`, typing `"needle"`, and pressing `Enter` `3×` preserved `document.activeElement === findInput` on all 4 checks (`"1 of 6"`, `"2 of 6"`, `"3 of 6"`, `"4 of 6"`) with `0` edits to `.ProseMirror` (`zeroBodyEdits: true`).
7. **`ExportModal` Escape & HTML Escaping:** Pressing `Escape` immediately after opening `ExportModal` closed it (`exportClosedOnEsc: true`). Exporting `"Export A & B <i>Test</i>"` as HTML produced `<title>Export A &amp; B &lt;i&gt;Test&lt;/i&gt;</title>`.
8. **Full Process Restart Persistence:**
   - Configured `density='compact'`, `fontSize=21`, `startupView='pinned'`, `zoomLevel=110`, `sortBy='title'`, closed `notebox.exe` completely, and relaunched `notebox.exe` with `NOTEBOX_VAULT_DIR=stage-c-isolated-vault`.
   - Verified post-restart: `data-density="compact"`, `.ProseMirror` `fontSize: "21px"`, `startup_view: "pinned"` (`PINNED | 2 notes`, `["Pinned Note", "Welcome to Notebox"]`), `zoomLevel: 110` (`"110%"`), `sortBy: "title"` (`aria-label="Sort notes (Title)"`), and `9` open tabs (`activeTab: "Export A & B <i>Test</i>"`) survived.
9. **OS `Alt+F4` / `WM_CLOSE` Sub-400ms Flush, Burst & Failed-Flush Recovery (Option A Verified in `%TEMP%\notebox-altf4-verify-*`):**
   - *Before Option A (`beforeunload` only):* Posting `WM_CLOSE` `107ms` after typing to top-level HWND exited in `160ms` with `MARKER_PERSISTED_IN_MD=False` and `MARKER_PERSISTED_IN_SESSION=False`.
   - *After Option A (`CloseLifecycleState` + `WindowEvent::CloseRequested` + `requestAppClose()`):*
     - **Sub-400ms `WM_CLOSE` (`110ms` post-edit):** `EXITED_CLEANLY=True` (`213ms`, `EXIT_CODE=0`), `MARKER_PERSISTED_IN_MD=True`, `MARKER_PERSISTED_IN_SESSION=True`.
     - **3× rapid `WM_CLOSE` burst:** Single clean exit (`EXIT_CODE=0`), `MARKER_PERSISTED_IN_MD=True`, `MARKER_PERSISTED_IN_SESSION=True`.
     - **In-app `TitleBar` close (`14ms` post-edit):** `EXITED_CLEANLY=True` (`EXIT_CODE=0`), `MARKER_PERSISTED_IN_MD=True`, `MARKER_PERSISTED_IN_SESSION=True`.
     - **Failed flush (`attrib +R` read-only `.md` -> `WM_CLOSE`):** `PREMATURE_EXIT_ON_FAILED_FLUSH=False`; rendered error toasts + `ConfirmModal` (`"Unsaved Changes Could Not Be Saved"`); `Keep Open` dismissed modal and retained edit in `.ProseMirror` (`STILL_ALIVE_AFTER_KEEP_OPEN=True`); second `WM_CLOSE` + `Close Without Saving` exited cleanly (`EXIT_CODE=0`).

---

## 6. Screenshot Inventory (`docs/uiux/phase-2-evidence/final_*.png`)

- **Viewports & Collapsed (`forest` & `lavender`):**
  - `final_workspace_forest_1200x800.png`, `final_workspace_forest_1024x768.png`, `final_workspace_forest_800x600.png`, `final_workspace_forest_800x500.png`, `final_workspace_forest_800x600_collapsed.png`
  - `final_workspace_lavender_1200x800.png`, `final_workspace_lavender_1024x768.png`, `final_workspace_lavender_800x600.png`, `final_workspace_lavender_800x500.png`, `final_workspace_lavender_800x600_collapsed.png`
  - `final_editor-2line_forest_1200x800.png`, `final_editor-2line_forest_1024x768.png`, `final_editor-2line_forest_800x600.png`, `final_editor-2line_forest_800x500.png`, `final_editor-2line_forest_800x600_collapsed.png`, `final_editor-2line_lavender_800x500.png`
  - `final_tabbar_forest_1200x800.png`, `final_tabbar_forest_1024x768.png`, `final_tabbar_forest_800x600.png`, `final_tabbar_forest_800x500.png`, `final_tabbar_forest_800x600_collapsed.png`, `final_tabbar_lavender_800x600.png`, `final_tabbar_lavender_800x500.png`, `final_tabbar_lavender_800x600_collapsed.png`
  - `final_tabbar-focus_forest_1024x768.png`, `final_tabbar-focus_forest_800x600.png`, `final_tabbar-focus_forest_800x500.png`, `final_tabbar-focus_forest_800x600_collapsed.png`, `final_tabbar-focus_lavender_800x500.png`
  - `final_find-replace_forest_1200x800.png`, `final_find-replace_forest_800x500.png`, `final_find-replace_lavender_800x500.png`
- **Themes & Legacy Mapping (`1200x800`):**
  - `final_theme_warm-paper_1200x800.png`, `final_theme_midnight_1200x800.png`, `final_theme_forest_1200x800.png`, `final_theme_ocean_1200x800.png`, `final_theme_lavender_1200x800.png`, `final_theme_sunset_1200x800.png`
  - `final_legacy-light-dark-mode_lavender_1200x800.png`
- **Densities (`1200x800`):**
  - `final_density_compact_forest_1200x800.png`, `final_density_comfortable_forest_1200x800.png`, `final_density_spacious_forest_1200x800.png`
  - `final_density_compact_lavender_1200x800.png`, `final_density_comfortable_lavender_1200x800.png`, `final_density_spacious_lavender_1200x800.png`
  - `final_density_compact_midnight_1200x800.png`
- **Interactive, Security, Settings & Restart Workflows:**
  - `final_toast-soft-delete-undo_forest_1200x800.png`
  - `final_recently-deleted-readonly_forest_1200x800.png`
  - `final_password-modal-unlock_forest_1200x800.png`
  - `final_export-modal_forest_1200x800.png`
  - `final_settings-storage_forest_800x500.png`, `final_settings-shortcuts_forest_800x500.png`
  - `final_restart-persisted_compact_pinned_1200x800.png`
  - `final_close-failed-flush-confirm_1200x800.png`
