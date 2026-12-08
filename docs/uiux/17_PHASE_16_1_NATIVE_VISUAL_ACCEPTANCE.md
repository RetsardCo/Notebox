# Phase 16.1 — Native Visual & Interaction Acceptance Report

**Date:** 2026-12-06 (Asia/Manila)  
**Status:** All testable native visual, interaction, six-theme, and automated checks **PASS**; 1 state check (**Empty Recently Deleted**) **BLOCKED** by user-data preservation (live vault contains 2 pre-existing deleted notes).

---

## 1. Build Identity & Baseline Preservation

- **Repository:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow`
- **Branch:** `feature/ui-refined-package`
- **HEAD:** `312979fd8955d09f1504673d0484158b9907b9b4` (`feat(uiux): complete Phase 2.3 UI polish, custom ConfirmModal, and interaction consistency`)
- **Runtime Tested:** Real native Tauri desktop binary (`notebox.exe`, `Notebox 0.1.0`, WebView2 host with `window.__TAURI_INTERNALS__ === true` and live SQLite IPC via `npm run tauri dev` + `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"`). Zero mocked IPC or standalone browser screenshots used.
- **Uncommitted Baseline Preserved:** All prior Phase 2.3 / Final UI Repair modifications (`03_DESIGN_SYSTEM.md`, `app.css`, `NoteList.svelte`, `Sidebar.svelte`, `StatusBar.svelte`, `TitleBar.svelte`, `ConfirmModal.svelte`, `SettingsModal.svelte`, test files, and reports `15` & `16`) were preserved without branch switching, resetting, stashing, rebasing, merging, or pushing.
- **User Vault Protection:** User's 2 active notes, 2 existing trashed notes, folders, tags, 3 open tabs, and initial session preferences (`lavender`, `sidebarWidth: 223`, `noteListWidth: 289`) were preserved and restored after testing.

---

## 2. Priority 1 — Toolbar Accessibility Investigation & Fix

### Root Cause (Before Fix)
Live native CDP inspection of `Toolbar.svelte` with all 3 panels open revealed genuine horizontal clipping:
- Both the left formatting strip and the right utility group were placed inside a single `overflow-x-auto no-scrollbar` container (`scrollWidth: 661px`).
- With `.no-scrollbar` hiding scrollbars, no scroll chevrons, and no `onwheel` handler:
  - **`1200×800`** (`editorPanelWidth: 648px`, `toolbar clientWidth: 646px`, `overflowPx: 15px`): **`Share and Export Note` was clipped by `15px` (`visibleFully: false`)**.
  - **`1024×768`** (`editorPanelWidth: 472px`, `toolbar clientWidth: 470px`, `overflowPx: 191px`): **All 5 right-side utility actions** (`Toggle Word Wrap`, `Find and Replace`, `Pin Note`, `Lock Note`, `Share and Export Note`) were clipped off the right edge (`clippedRightPx: +63px` to `+191px`, `visibleFully: false`). Vertical mouse wheel scrolling (`deltaY: 120`) left `scrollLeft = 0`.
  - **`800×600`** (`editorPanelWidth: 320px`, `toolbar clientWidth: 318px`, `overflowPx: 343px`): **All 5 right-side utility actions** were clipped off the right edge (`clippedRightPx: +215px` to `+343px`, `visibleFully: false`).

### Minimal Fix Applied
Updated [`src/lib/components/layout/Toolbar.svelte`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte) and added regression test `CORR-11` in [`src/lib/utils/fidelity-corrections.test.ts`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/fidelity-corrections.test.ts):
- Removed `overflow-x-auto no-scrollbar` from the outer bar so the **Right Utility Tools** (`Toggle Word Wrap`, `Find and Replace`, `Pin Note`, `Lock Note`, `Share and Export Note`) stay **pinned (`shrink-0 pl-1 border-l`)** at the right edge of the toolbar at all window widths.
- Wrapped the left formatting tools in an independent `flex-1 min-w-0` scrollable container with conditional `ChevronLeft` / `ChevronRight` scroll buttons (`ResizeObserver` overflow detection matching `TabBar.svelte`), `onwheel` horizontal scrolling, and instant `onfocusin` `scrollIntoView({ behavior: 'instant', block: 'nearest', inline: 'nearest' })` for keyboard Tab navigation.

### Verified Measurements (After Fix)
| Window Size | Editor Width | Left Overflow | Right Actions Clipped? | Chevron / Wheel / Tab Behavior |
|---|---:|---:|:---:|---|
| `1200×800` | `648px` | `46px` (`clientWidth: 459`, `scrollWidth: 505`) | **0 / 5 clipped** (`visibleFully: true`, `clippedRightPx <= 0`) | `Scroll formatting tools right` (`24px`) visible |
| `1024×768` | `472px` | `222px` (`clientWidth: 283`, `scrollWidth: 505`) | **0 / 5 clipped** (`visibleFully: true`, `clippedRightPx <= 0`) | `ChevronRight` visible; wheel (`deltaY: 120`) scrolls `117px`; `Tab` walks all 18 formatting+utility controls cleanly and toggles `Find & Replace` |
| `800×600` | `320px` | `374px` (`clientWidth: 131`, `scrollWidth: 505`) | **0 / 5 clipped** (`visibleFully: true`, `clippedRightPx <= 0`) | `ChevronRight` visible; all 5 utility buttons fully clickable inside `[637..793]` |

---

## 3. Additional Defects Discovered & Corrected

1. **Theme Picker Ignored Global `Escape` (`src/lib/components/layout/TitleBar.svelte`)**:
   - *Cause:* `onkeydown` was attached only to `.theme-picker-popover` (`tabindex="-1"`), which did not hold focus when opened via mouse click. Real CDP `Escape` left `.theme-picker-popover` open (`escapeClosed: false`).
   - *Fix:* Added `onkeydown` to `<svelte:window>` to close `showThemePicker` on `Escape` and restore focus to `themePickerBtnRef`. Covered by `CORR-12`. Re-tested live: `escapeClosed: true`.
2. **Note Context Menu Ignored Global `Escape` (`src/lib/components/layout/NoteList.svelte`)**:
   - *Cause:* `onkeydown` was attached only to `.notelist-context-menu` (`tabindex="-1"`), which does not hold focus on right-click (`oncontextmenu`).
   - *Fix:* Added `onkeydown` to `<svelte:window>` when `activeContextMenuNoteId` is active. Covered by `CORR-12`. Re-tested live: `escapeClosed: true`.
3. **Settings Modal Horizontal Viewport Bound at `800×500` (`src/app.css`)**:
   - *Cause:* Unlayered `* { box-sizing: border-box; margin: 0; padding: 0; }` in `src/app.css` overrode Tailwind's backdrop `p-4` (`16px`), allowing `.settings-dialog-surface` (`max-w-4xl` = `896px`) to stretch edge-to-edge (`left: 0, right: 800, width: 800`) at `800×500`.
   - *Fix:* Added `max-width: min(896px, calc(100vw - 32px));` to `.settings-dialog-surface`. Preserves exact `896px` (`max-w-4xl`) width at `1200×800` (`left: 152, right: 1048`) and enforces 16px horizontal viewport margins (`768px` width, `left: 16, right: 784`) at `800×500`. Covered by `CORR-12`.
4. **Non-Redesigned Baseline Observation (`src/app.css:378-382`)**:
   - The baseline commit `312979f` contains an unlayered `* { box-sizing: border-box; margin: 0; padding: 0; }` rule that overrides `@layer utilities` padding/margin utilities (`p-*`, `px-*`, `py-*`) unless compensated by unlayered rules or inline styles (visible on the sidebar search `Ctrl K` badge margin, modal buttons, and Settings pane padding in both Phase 2.3 and Phase 16.1 captures). Per the Phase 16.1 no-redesign constraint, global reset layering was left untouched.

---

## 4. Acceptance Matrix

| Area / Requirement | Result | Observed Evidence |
|---|---|---|
| `1200×800` 3-panel native workspace | **PASS** | Sidebar `223px`, NoteList `289px`, Editor `648px`, toolbar & status bar visible; captured across all 6 themes. |
| `1024×768` 3-panel native layout & overflow | **PASS** | Sidebar `223px`, NoteList `289px`, Editor `472px`; tab overflow & toolbar left overflow chevron active; 5 right utility buttons unclipped. |
| `800×600` minimum width 3-panel layout | **PASS** | Sidebar `200px`, NoteList `256px`, Editor `320px`; no panel overlap; 5 right utility buttons unclipped. |
| Sidebar & Notes-column collapse / restore | **PASS** | Verified in initial Phase 16.1 pass and re-confirmed collapsing/expanding restored full 3-panel widths cleanly. |
| Persisted panel widths across native reload | **PASS** | Saved `sidebarWidth: 264`, `noteListWidth: 312`, ran `Page.reload`, confirmed exact `264` / `312` restored; at `800×600` Editor flex-shrunk cleanly to `320px`. |
| Toolbar right actions & overflow at `1200px` / `1024px` / `800px` | **PASS** | Fixed in `Toolbar.svelte`; 0 / 5 right actions clipped across all widths; wheel, chevron click, keyboard Tab walk, and Find & Replace activation verified. |
| **Warm Paper** theme (`warm-paper`) | **PASS** | Switched via Theme Picker, verified `data-theme="warm-paper"`, inspected workspace & Settings screenshots. |
| **Midnight** theme (`midnight`) | **PASS** | Switched via Theme Picker, verified `data-theme="midnight"`, inspected workspace, `800×500` Settings, and destructive ConfirmModal screenshots. |
| **Forest** theme (`forest`) | **PASS** | Switched via Theme Picker, verified `data-theme="forest"`, inspected workspace, Settings Shortcuts, and focused tab screenshots. |
| **Ocean** theme (`ocean`) | **PASS** | Switched via Theme Picker, verified `data-theme="ocean"`, persisted across `Page.reload`, inspected workspace, `800×500` Theme Picker, and non-destructive ConfirmModal screenshots. |
| **Lavender** theme (`lavender`) | **PASS** | Switched via Theme Picker, verified `data-theme="lavender"`, inspected `1200×800`, `1024×768`, `800×600`, and empty search screenshots. |
| **Sunset** theme (`sunset`) | **PASS** | Switched via Theme Picker, verified `data-theme="sunset"`, inspected workspace and clamped context-menu screenshots. |
| Settings 6 categories, shortcuts filter, & `800×500` scroll | **PASS** | Clicked all 6 categories (`General`, `Appearance`, `Editor`, `Storage`, `Shortcuts`, `About`); shortcuts filter `21 -> 1 ("Bold") -> 0`; at `800×500`, `rect = {left: 16, top: 16, right: 784, bottom: 484}` (`768×468`), `<main>` overflow `193px` scrolled to `scrollTop: 120`; closed via `Escape` and backdrop click. |
| Theme switching & persistence across reload | **PASS** | Switched to `ocean`, awaited 1000ms save debounce, reloaded native WebView, confirmed `data-theme="ocean"` restored from SQLite session; restored `lavender` afterward. |
| Theme Picker positioning, `Escape`, & outside-click | **PASS** | At `800×500`, `rect = {left: 478, top: 33, right: 766, bottom: 222}` cleanly within viewport; `Escape` & outside-click both dismiss popover after `TitleBar.svelte` fix. |
| Context menus near window edges (`1024×768` & `800×600`) | **PASS** | Clamped within 8px inset (`1024×768`: `bottom: 760 <= 760`; `800×600`: `bottom: 592 <= 592`); `Escape` & outside-click both dismiss menu after `NoteList.svelte` fix. |
| Search & `Ctrl+K` keyboard shortcut | **PASS** | Native `Ctrl+K` focused `#sidebar-search-input`; non-matching query filtered to 0 notes. |
| Tab selection & closing | **PASS** | Created disposable `__PHASE16_1_TEMP_NOTE__`, switched between existing and temporary tab (`count: 4`), closed temporary tab via close button (`count: 3`). |
| Empty NoteList state (Search empty & Empty Folder) | **PASS** | Centered `.notelist-empty-state` and visible `New Note` button verified visually in `empty-search_lavender_1200x800.png` (and `Personal` 0-note view). |
| Populated Recently Deleted state | **PASS** | Verified non-destructively (`trashCount: 2`, `Delete All` button, per-card `Restore` + `Permanently Delete` controls, footer count) in `recently-deleted_warm-paper_1200x800.png`. |
| **Empty Recently Deleted state** | **BLOCKED** | Live user SQLite vault contains 2 pre-existing deleted notes; emptying user trash to synthesize an empty-trash capture would destroy user data. Empty-list layout itself passed in Search & Folder views. |
| Confirmation dialog initial focus (destructive & non-destructive) | **PASS** | Destructive (`role="alertdialog"`) focused `Cancel`; non-destructive with Cancel (`role="dialog"`) focused `Apply` (confirming `UI-09`/`DEF-AUD-01` fix in live WebView2). Native browser dialogs intercepted: `0`. |
| Escape dismissal, outside-click dismissal, & focus restoration | **PASS** | Confirmed on destructive ConfirmModal (`Escape` & backdrop click left temp note in trash and restored focus to invoker `Permanently Delete Note`), non-destructive ConfirmModal (restored focus to `Settings`), SettingsModal, Theme Picker, and Context Menu. |
| Keyboard focus (`:focus-visible`) on `[role="tab"]` | **PASS** | Verified via real `Tab` key navigation on `.editor-panel [role="tab"]` (`matchesFocusVisible: true`, `outlineStyle: "solid"`, `outlineColor: "rgb(16, 185, 129)"` in Forest). |
| Durable native screenshots saved & inspected | **PASS** | 18 PNGs captured from live `notebox.exe` under `docs/uiux/phase-16-1-evidence/` and visually inspected. |

---

## 5. Screenshot Evidence Inventory (`docs/uiux/phase-16-1-evidence/`)

| Filename | Theme | Viewport | Size (bytes) | Verified Elements |
|---|---|---|---:|---|
| [workspace_warm-paper_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/workspace_warm-paper_1200x800.png) | `warm-paper` | `1200×800` | 65,958 | Full 3-panel workspace, contrast, pinned right toolbar |
| [workspace_midnight_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/workspace_midnight_1200x800.png) | `midnight` | `1200×800` | 65,696 | Full 3-panel dark palette, selection & editor legibility |
| [workspace_forest_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/workspace_forest_1200x800.png) | `forest` | `1200×800` | 65,263 | Full 3-panel dark green palette, contrast, toolbar |
| [workspace_ocean_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/workspace_ocean_1200x800.png) | `ocean` | `1200×800` | 66,209 | Full 3-panel light blue palette, contrast, toolbar |
| [workspace_lavender_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/workspace_lavender_1200x800.png) | `lavender` | `1200×800` | 65,892 | Full 3-panel light lavender palette, contrast, toolbar |
| [workspace_sunset_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/workspace_sunset_1200x800.png) | `sunset` | `1200×800` | 65,672 | Full 3-panel dark sunset palette, contrast, toolbar |
| [toolbar_lavender_1024x768.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/toolbar_lavender_1024x768.png) | `lavender` | `1024×768` | 63,664 | 3 panels visible, left overflow chevron `>` + all 5 right actions pinned |
| [toolbar_lavender_800x600.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/toolbar_lavender_800x600.png) | `lavender` | `800×600` | 55,832 | Min width 3 panels (`200+256+320`), tab chevron, left toolbar `>` + all 5 right actions pinned |
| [settings-appearance_warm-paper_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/settings-appearance_warm-paper_1200x800.png) | `warm-paper` | `1200×800` | 130,272 | `896px` Settings modal, 3×2 theme grid, active checkmark |
| [settings-shortcuts_forest_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/settings-shortcuts_forest_1200x800.png) | `forest` | `1200×800` | 141,863 | `896px` Shortcuts catalog, 21 compact separated rows, keycap badges |
| [settings-short-window_midnight_800x500.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/settings-short-window_midnight_800x500.png) | `midnight` | `800×500` | 66,039 | `768×468` Settings surface with 16px margin on all 4 sides, internal scroll (`scrollTop: 120`) |
| [theme-picker_ocean_800x500.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/theme-picker_ocean_800x500.png) | `ocean` | `800×500` | 63,060 | 6-palette Theme Picker popover bounded inside short viewport |
| [context-menu_sunset_1024x768.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/context-menu_sunset_1024x768.png) | `sunset` | `1024×768` | 66,197 | Note context menu clamped inside 8px bottom viewport inset (`bottom: 760`) |
| [empty-search_lavender_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/empty-search_lavender_1200x800.png) | `lavender` | `1200×800` | 59,871 | Search empty state centered with visible `New Note` CTA |
| [recently-deleted_warm-paper_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/recently-deleted_warm-paper_1200x800.png) | `warm-paper` | `1200×800` | 68,352 | Populated Recently Deleted (2 user notes preserved), `Delete All`, Restore/Delete buttons |
| [confirm-modal-destructive_midnight_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/confirm-modal-destructive_midnight_1200x800.png) | `midnight` | `1200×800` | 121,689 | `role="alertdialog"`, initial focus on `Cancel`, warning icon & styling |
| [confirm-modal-nondestructive_ocean_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/confirm-modal-nondestructive_ocean_1200x800.png) | `ocean` | `1200×800` | 113,523 | `role="dialog"`, initial focus on primary action `Apply` |
| [focus-controls_forest_1200x800.png](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/phase-16-1-evidence/focus-controls_forest_1200x800.png) | `forest` | `1200×800` | 65,755 | Keyboard `:focus-visible` theme focus ring (`rgb(16, 185, 129)`) on `[role="tab"]` |

---

## 6. Files Modified in Phase 16.1 Continuation

- [`src/lib/components/layout/Toolbar.svelte`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte) — Pinned right utility group outside scrollable left formatting strip; added overflow chevrons, wheel scroll, `ResizeObserver`, and instant focus scroll-into-view.
- [`src/lib/components/layout/TitleBar.svelte`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TitleBar.svelte) — Added `<svelte:window onkeydown>` `Escape` dismissal and trigger focus restoration for Theme Picker.
- [`src/lib/components/layout/NoteList.svelte`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte) — Added `<svelte:window onkeydown>` `Escape` dismissal for note context menu.
- [`src/app.css`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) — Added `max-width: min(896px, calc(100vw - 32px));` to `.settings-dialog-surface`.
- [`src/lib/utils/fidelity-corrections.test.ts`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/fidelity-corrections.test.ts) — Added regression tests `CORR-11` and `CORR-12`.
- [`docs/uiux/17_PHASE_16_1_NATIVE_VISUAL_ACCEPTANCE.md`](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/17_PHASE_16_1_NATIVE_VISUAL_ACCEPTANCE.md) & `docs/uiux/phase-16-1-evidence/*.png` (18 files).

---

## 7. Automated Checks (Executed Post-Final-Edit)

- `npm test`: **PASS** — `7` test files, `176 / 176` tests passed (`0` failed, `0` skipped).
- `npm run check`: **PASS** — `svelte-check found 0 errors and 0 warnings`.
- `npm run build`: **PASS** — Vite SSR + client production static build completed in `39.23s` (`build/`).
- `cargo test --manifest-path src-tauri/Cargo.toml`: **PASS** — `11 / 11` backend integration tests passed (`0` failed, `0` ignored).
- `git diff --check`: **PASS** — Exit code `0` (no whitespace/conflict errors).

---

## 8. Final Acceptance Determination

All automated checks (`npm test`, `npm run check`, `npm run build`, `cargo test`, `git diff --check`), six-theme native visual renders, responsive `1200×800` / `1024×768` / `800×600` / `800×500` checks, pinned toolbar reachability fixes, modal/popover `Escape` + outside-click + focus restoration checks, session persistence across reload, and 18 archived native PNG screenshots **PASS**.  
Because **Empty Recently Deleted** remains **BLOCKED** solely to avoid deleting the user's 2 pre-existing trashed notes in SQLite (while the shared `.notelist-empty-state` flex layout was visually verified via Empty Search and Empty Folder and permanent deletion was verified on a disposable test note), Phase 16.1 is **CONDITIONAL / COMPLETE WITH ONE USER-DATA-PRESERVATION BLOCK** rather than declared unconditionally green across every hypothetical empty state.
