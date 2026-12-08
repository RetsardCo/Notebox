# Notebox Phase 2.1 — Startup Performance, Editor Typography & List Integrity Report

**Repository:** `RetsardCo/Notebox` (`noteflow`)
**Branch:** `feature/ui-refined-package`
**Baseline Commit:** `792cc59fa2d552a63834f45fe9b05d93acaa8292` (Phase 2 Release)
**Release State:** Unstaged & Uncommitted (`0` staged files, `0` commits, `0` pushes; live vault `C:\Users\[LOCAL_USER]\Documents\Notebox` untouched; `0` running `notebox.exe`).

---

## 1. Executive Summary

All approved Phase 2.1 work is implemented and independently verified across automated suites, isolated disposable `%TEMP%` native release benchmarks, typography DOM/visual comparisons, and Phase 2 Alt+F4 close-lifecycle regression probes:

- **Startup P0 + P1 (`RC-1`, `RC-2`, `RC-3`, `RC-4`; `RC-5` & `RC-6` deferred as instructed):**
  - Eliminated **100% of blank white (`#FFFFFF`), `#121212` compositor, and wrong-theme Lavender (`#FBF7FE`) flashes** across every cold empty-profile, warm, and 500-note run (`0.0 ms` blank / `0.0 ms` wrong theme; saved `Forest` paints cleanly on the first visible frame).
  - Cut 25-note **fully interactive time by `-53.6%` (cold: `1,356 ms -> 629.7 ms`) and `-55.5%` (warm: `1,607 ms -> 714.9 ms`)** and fixed the Phase 2 `setEditable()` startup save storm (`Welcome to Notebox.md` SHA-256 & mtime unchanged `6/6` runs).
  - Eliminated the 500-note pre-window disk scan stall (**native HWND creation `1,934 ms -> 43.9 ms` (`44.1×` faster)**; **500-note uncached fully interactive `3,011 ms -> 891.4 ms` (`-70.4%`, `3.38×` faster)**).
- **Editor Typography & `Settings > Editor` Controls:**
  - Calibrated defaults directly against Windows 11 Notepad (`Consolas 14.67 px` `18.0 px` pitch, `5.0 px` clear gap, `1.385` pitch/ink ratio) vs. Notebox (`Segoe UI 15 px`): selected **`line_height = 1.30` (`19.5 px` pitch, `5.5 px` clear gap, `1.393` pitch/ink ratio)** over `1.35` (`20.25 px`) and **`paragraph_spacing = 0.0` (`0em`)**.
  - Consecutive single-Enter paragraph distance dropped **`-55.2%`** (`43.55 px -> 19.50 px` at `15 px`), checklist rows dropped from `49.5 px -> 22.75 px`, and table cells dropped from `60.5 px -> 36.5 px`, with live sliders/presets persisted via `#[serde(default)]` in `.notebox/session.json` (zero SQLite migrations).
- **List Formatting & Markdown Integrity:**
  - Restored visible `disc`/`circle`/`square` and `decimal` markers stripped by Tailwind v4 Preflight (`src/app.css`).
  - Rewrote list serialization in `src/lib/utils/markdown.ts` with balanced-tag recursion + preserved top-level block `<img>` separation + nested list/block separation inside `<li>`.

---

## 2. File-Level Change Ledger (`20` Modified Tracked Files, `+1,588 / -251`, `1` New Test File)

### Stage 2 — Startup P0/P1 Remediation (`RC-1`..`RC-4`; `RC-5`/`RC-6` Deferred)
| File | Summary of Change |
|---|---|
| [tauri.conf.json](../../src-tauri/tauri.conf.json) | Added `"visible": false` to `"main"` window so Windows never shows an unstyled `#FFFFFF` surface before WebView2 finishes painting. |
| [lib.rs](../../src-tauri/src/lib.rs) | Added lock-free `read_saved_theme_bg_color` / `resolve_theme_bg_color` matching all 6 `--bg-window` colors natively via `set_background_color`; added idempotent `StartupWindowState` + `show_main_window` + `1,500 ms` fail-safe reveal timer; deferred `purge_old_trash()` and `sync_checklist_flags_if_needed()` onto a background thread (`200 ms` after `setup`); registered `bootstrap_app` and `show_main_window`; preserved `CloseLifecycleState` intact. |
| [db/mod.rs](../../src-tauri/src/db/mod.rs) | Removed blocking `purge_old_trash()` / `sync_checklist_flags()` from `Database::new()`; released DB mutex during disk I/O and batched `UPDATE`s in one transaction; added one-time `.notebox/.checklist_synced_v1` marker (also seeded for brand-new vaults). |
| [commands/notes.rs](../../src-tauri/src/commands/notes.rs) | Eliminated per-note N+1 tag queries in `get_notes_core` with a single `HashMap` query; released SQLite mutex before disk I/O in `read_note_core` and cloned unlocked password before `read_to_string`/decrypt; converted only startup-blocking `get_notes` and `read_note` to `async fn` via `spawn_blocking`. |
| [commands/folders.rs](../../src-tauri/src/commands/folders.rs) | Replaced correlated per-folder `COUNT(*)` subquery in `get_folders_core` with a single `LEFT JOIN ... GROUP BY`. |
| [commands/tags.rs](../../src-tauri/src/commands/tags.rs) | Replaced correlated per-tag `COUNT(*)` subquery in `get_tags_core` with a single `LEFT JOIN ... GROUP BY`. |
| [commands/session.rs](../../src-tauri/src/commands/session.rs) | Added `BootstrapPayload`, `bootstrap_app_core`, and `async fn bootstrap_app` (plus `async fn get_session`), collapsing 11–13 sequential startup IPCs into 1 batched call while preserving lock redaction; kept `save_session` synchronous `pub fn` to avoid concurrent `session.json.tmp` file races. |
| [app.html](../../src/app.html) | Set `<title>Notebox</title>`; added inline `<head>` bootstrap restoring cached `notebox:theme` / `notebox:density` or setting `data-theme-pending="1"` (with `1,000 ms` safety timeout) on cold empty profiles. |
| [+page.svelte](../../src/routes/+page.svelte) | Awaited `appState.init()` and revealed main window inside `.finally(...)` after `tick()` + double `requestAnimationFrame` via `windowLifecycleService.showMainWindow()`. |
| [ipc.ts](../../src/lib/services/ipc.ts) | Added `sessionService.bootstrapApp()` and `windowLifecycleService.showMainWindow()`. |
| [Editor.svelte](../../src/lib/components/layout/Editor.svelte) | Fixed RC-4: passed `false` (`emitUpdate = false`) to all 3 `editor.setEditable(...)` calls (with `editor.isEditable !== ...` guards), guarded `onUpdate` with `if (isInternalUpdate || !transaction.docChanged) return;`, removed conflicting `leading-relaxed`, and bound `--editor-line-height` / `--editor-paragraph-spacing`. |
| [appState.svelte.ts](../../src/lib/stores/appState.svelte.ts) | Wired `init()` to single `bootstrap_app` IPC (retaining Vitest non-Tauri fallback without dead `loadSmartFolders()`); derived `pinnedCount`/`checklistCount` in-memory; cached `theme`/`density` to `localStorage`; added clamped `lineHeight`/`paragraphSpacing` state + setters + session persistence. |

### Stages 3–5 — Typography, Lists, Markdown & Regressions
| File | Summary of Change |
|---|---|
| [models/session.rs](../../src-tauri/src/models/session.rs) & [types/index.ts](../../src/lib/types/index.ts) | Added backward-compatible `#[serde(default)]` `line_height` (`1.3`) and `paragraph_spacing` (`0.0`) to `SessionState` in `.notebox/session.json` (zero SQLite schema changes). |
| [app.css](../../src/app.css) | Hid pending cold-profile `body` cleanly (`:root[data-theme-pending="1"] body { opacity: 0; visibility: hidden; }`); bound `.ProseMirror` / `.ProseMirror p` to `--editor-line-height` (`1.3`) and `--editor-paragraph-spacing` (`0em`); scoped `li p, ul[data-type="taskList"] li p, th p, td p { margin-bottom: 0; }`; dynamically centered checklist checkboxes; restored `disc`/`circle`/`square` and `decimal` list markers. |
| [SettingsModal.svelte](../../src/lib/components/modals/SettingsModal.svelte) | Added independent **Line Spacing** (`1.15–2.00×`, presets `1.20 / 1.30 / 1.50 / 1.75`) and **Paragraph Spacing** (`0–1.25em`, presets `0 / 0.25 / 0.60 / 1.15`) controls under `Settings > Editor`, unified active pill contrast via `--accent-contrast` across font-size & spacing pills, and updated `Live Typography Specimen`. |
| [markdown.ts](../../src/lib/utils/markdown.ts) | Rewrote list conversion using balanced-tag recursion (`serializeListBlock` + nesting-safe `convertMarkedTaskLists`) supporting ordered/bulleted/nested lists and checklists; preserved `\n\n` for bare top-level block `<img>` tags and `\n` before blockquotes/code blocks inside `<li>`. |
| [backend_tests.rs](../../src-tauri/tests/backend_tests.rs) | Added 6 Rust integration tests covering `bootstrap_app_core`, N+1 tag batching, one-time checklist sync marker, native theme BG resolution & reveal state, session typography defaults, and vault list save/reopen integrity (`25/25` total). |
| [markdown.test.ts](../../src/lib/utils/markdown.test.ts), [phase2-stage-b.test.ts](../../src/lib/utils/phase2-stage-b.test.ts), [phase2-1-regressions.test.ts](../../src/lib/utils/phase2-1-regressions.test.ts) | Updated CSS var test assertions; added list/nested-list/block-image/`li` block separation tests and `RC-1..RC-4` / typography / `save_session` / `data-theme-pending` regression tests (`244/244` Vitest total). |

---

## 3. Startup Performance Comparison (`792cc59` Baseline vs. Phase 2.1 Post-Fix Release Binary)

All Phase 2.1 native measurements ran against a freshly built release binary (`%TEMP%\notebox-phase21-target\release\notebox.exe`, `7,351,808 B`, `opt-level = 3`, `lto = true`) in isolated `%TEMP%` disposable vaults (`forest` dark theme).

### 3.1 25-Note Vault (3 Cold Profile + 3 Warm Profile, `ms` from `T0`)

| Milestone | Baseline Cold (`792cc59`) | Phase 2.1 Cold (#1 / #2 / #3 -> **Avg**) | Delta | Baseline Warm (`792cc59`) | Phase 2.1 Warm (#1 / #2 / #3 -> **Avg**) | Delta |
|---|---:|---|---:|---:|---|---:|
| **Native HWND created** | 70 | `41.8 / 44.1 / 41.3` -> **42.4** | **-39.4%** | 58 | `40.7 / 36.8 / 45.6` -> **41.0** | **-29.3%** |
| **Native HWND visible** | 70 *(white)* | `607.1 / 619.6 / 578.2` -> **601.6** | intentional | 58 *(white)* | `749.8 / 671.0 / 647.4` -> **689.4** | intentional |
| **Blank white (`#FFFFFF`) duration** | **413** | `0.0 / 0.0 / 0.0` -> **0.0** | **-100%** | **495** | `0.0 / 0.0 / 0.0` -> **0.0** | **-100%** |
| **Blank `#121212` compositor duration** | **40** | `0.0 / 0.0 / 0.0` -> **0.0** | **-100%** | **59** | `0.0 / 0.0 / 0.0` -> **0.0** | **-100%** |
| **Wrong Lavender (`#FBF7FE`) flash** | ~448 | `0.0 / 0.0 / 0.0` -> **0.0** | **-100%** | ~285 | `0.0 / 0.0 / 0.0` -> **0.0** | **-100%** |
| **Workspace DOM mounted** | 620 | `483.2 / 487.3 / 454.7` -> **475.1** | **-23.4%** | 731 | `626.7 / 542.7 / 494.5` -> **554.6** | **-24.1%** |
| **Initial 25 notes loaded** | 677 | `601.8 / 609.9 / 573.0` -> **594.9** | **-12.1%** | 908 | `742.9 / 666.8 / 640.2` -> **683.3** | **-24.7%** |
| **Session restored (`forest`, 3 tabs)** | 802 | `601.8 / 609.9 / 573.0` -> **594.9** | **-25.8%** | 1,044 | `742.9 / 666.8 / 640.2` -> **683.3** | **-34.6%** |
| **Correct theme (`forest`) painted** | 971 | `607.1 / 619.6 / 578.2` -> **601.6** | **-38.0%** | 897 | `749.8 / 671.0 / 647.4` -> **689.4** | **-23.1%** |
| **Fully interactive (`Saved`, 2× rAF)** | **1,356** | `637.0 / 643.9 / 608.3` -> **629.7** | **-53.6%** | **1,607** | `770.1 / 699.8 / 674.7` -> **714.9** | **-55.5%** |
| `Welcome to Notebox.md` SHA-256 unchanged | Fail | **3/3 True** | fixed | Fail | **3/3 True** | fixed |

### 3.2 500-Note Vault (`ms` from `T0`)

| Milestone | Baseline `500-prime` | Phase 2.1 `500-prime` | Delta | Baseline `500-warm` | Phase 2.1 `500-warm` | Delta |
|---|---:|---:|---:|---:|---:|---:|
| **Native HWND created** | **1,934** | **43.9** | **-97.7% (44.1× faster)** | 77 | **42.9** | **-44.3%** |
| **Blank white / `#121212` / Wrong Lavender** | — | **0.0 / 0.0 / 0.0** | **0 ms flash** | — | **0.0 / 0.0 / 0.0** | **0 ms flash** |
| **Workspace DOM mounted** | 2,496 | **622.0** | **-75.1%** | 608 | **475.0** | **-21.9%** |
| **500 notes loaded / Session restored** | 2,770 / 2,983 | **876.8 / 876.8** | **-68.3% / -70.6%** | 915 / 1,049 | **677.8 / 677.8** | **-25.9% / -35.4%** |
| **Correct theme (`forest`) painted** | — | **881.4** | immediate | — | **685.4** | immediate |
| **Fully interactive (`Saved`, 2× rAF)** | **3,011** | **891.4** | **-70.4% (3.38× faster)** | **1,068** | **688.8** | **-35.5%** |

*(Boundary note: True post-reboot cold-disk WebView2 runtime DLL paging was not tested because Edge/WebView2 runtime DLLs remained in host Windows standby RAM; user's live vault was never inspected.)*

---

## 4. Typography Calibration, Visual Evidence & Rich-Block Verification

- **Font-Metric Calibration (`Windows 11 Notepad` vs. `Notebox`):**
  - Windows 11 Notepad (`Consolas` 11 pt = `14.67 px`): TrueType `hhea` = `17.17 px`, measured glyph ink height = `13 px`, measured line pitch = **`18.0 px`**, clear inter-line gap = `5.0 px`, pitch/ink ratio = **`1.385`**.
  - Notebox (`Segoe UI` `15 px`): TrueType `hhea` = `19.95 px`, glyph ink height = `14 px`:
    - `1.35` (`20.25 px`) leaves `6.25 px` clear gap (pitch/ink `1.446`, +25% looser than Notepad).
    - **`1.30` (`19.50 px`)** leaves `5.5 px` clear gap, pitch/ink **`1.393`** (within **0.6%** of Notepad's `1.385`), and avoids clipping Segoe UI's `19.95 px` line metrics or crowding inline `<code>`/checkboxes.
- **Measured Live DOM (`1200×800`, `15 px` Segoe UI):** Consecutive single-Enter paragraph step fell from **`43.55 px -> 19.50 px` (-55.2%)**, intra-paragraph line height fell from `26.25 px -> 19.50 px`, checklist row height fell from `49.5 px -> 22.75 px`, table cell height fell from `60.5 px -> 36.5 px`, and `ul`/`ol` restored visible `disc`/`decimal` markers while keeping `li p`, `taskList li p`, `th p`, and `td p` at `margin-bottom: 0`.
- **Visual Captures (`docs/uiux/phase-2-1-evidence/`):**
  - Notepad Reference: [windows_notepad_reference.png](./phase-2-1-evidence/windows_notepad_reference.png)
  - Before vs. After (`Warm Paper`, `1200×800`): [notebox_current_spacing_warm_paper.png](./phase-2-1-evidence/notebox_current_spacing_warm_paper.png) -> [notebox_after_spacing_warm_paper.png](./phase-2-1-evidence/notebox_after_spacing_warm_paper.png)
  - Before vs. After (`Forest`, `1200×800`): [notebox_current_spacing_forest.png](./phase-2-1-evidence/notebox_current_spacing_forest.png) -> [notebox_after_spacing_forest.png](./phase-2-1-evidence/notebox_after_spacing_forest.png)
  - Checklists, Nested Lists, Blockquotes, Code Blocks & Tables (`Warm Paper`): [notebox_after_lists_and_structures.png](./phase-2-1-evidence/notebox_after_lists_and_structures.png)
  - `Settings > Editor` Controls (`Warm Paper`): [notebox_settings_editor_spacing.png](./phase-2-1-evidence/notebox_settings_editor_spacing.png)

---

## 5. Automated Suites & Alt+F4 Close-Integrity Verification (After Final Edit)

| Check | Result |
|---|---|
| `npm test` (`vitest run`) | **PASS (exit `0`)** — `11/11` files, **`244/244` tests passed** (`0` failed, `0` skipped) |
| `npm run check` (`svelte-check`) | **PASS (exit `0`)** — `0` errors, `0` warnings |
| `npm run build` (`vite build`) | **PASS (exit `0`)** — Production client/SSR static bundle built cleanly |
| `cargo test --manifest-path src-tauri/Cargo.toml` | **PASS (exit `0`)** — **`25/25` tests passed** (`0` failed, `0` ignored, `0` compiler warnings) |
| `git diff --check` | **PASS (exit `0`)** — `0` whitespace or conflict-marker issues |
| **Alt+F4 Probe A** (`WM_CLOSE` `94.5 ms` post-edit) | **PASS** — `exit_code = 0`, `persisted_in_md = true`, `persisted_in_session = true` |
| **Alt+F4 Probe B** (`3×` rapid `WM_CLOSE` burst) | **PASS** — `exit_code = 0`, `persisted_in_md = true`, `persisted_in_session = true` |
| **Alt+F4 Probe C** (In-app `TitleBar` close button) | **PASS** — `exit_code = 0`, `persisted_in_md = true`, `persisted_in_session = true` |
| **Alt+F4 Probe D** (Read-only `.md` failed flush modal) | **PASS** — stayed open (`Keep Open` preserved edits); `Close Without Saving` exited `0` |

---

## 6. Release Restriction Compliance

- **No SQLite migrations:** `src-tauri/src/db/schema.rs` untouched (`0` lines diff).
- **No new dependencies:** `package.json` and `src-tauri/Cargo.toml` untouched (`0` lines diff).
- **No redesign or color recalibration:** Existing 6 theme palettes, 3 density scales, heading scale, and 3-column layout preserved intact.
- **No security/integrity weakening:** Lock redaction (`redact_locked_tabs`, locked preview clearing, locked tab exclusion on bootstrap) and Phase 2 close lifecycle verified intact.
- **No commit or push executed:** Working tree remains unstaged at `792cc59` awaiting user approval.
