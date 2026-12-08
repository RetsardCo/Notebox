# Notebox Phase 2.1 — Startup Performance Audit (Stage 0)

**Repository:** `RetsardCo/Notebox` (`noteflow`)
**Branch:** `feature/ui-refined-package`
**Baseline Commit:** `792cc59fa2d552a63834f45fe9b05d93acaa8292` (Phase 2 Release)
**Audit Mode:** Strictly read-only — zero tracked/source files modified, zero commits or pushes performed, zero access to live vault (`C:\Users\[LOCAL_USER]\Documents\Notebox`).
**Editor Typography Investigation:** Kept in [EDITOR_TYPOGRAPHY_AUDIT.md](./EDITOR_TYPOGRAPHY_AUDIT.md).

---

## 1. Executive Summary

Launching the released Phase 2 build (`792cc59`) displays a solid `#FFFFFF` `1200×800` native window almost immediately (`44–103 ms`), keeps it blank (`#FFFFFF` + intermediate WebView2 `#121212` compositor frame) for **`440–615 ms`**, then flashes the wrong light default theme (`Lavender`, `#FBF7FE`) for another **`199–483 ms`** before painting the user's saved theme (e.g., `Forest` at **`897–971 ms`** avg) and reaching full settled interactivity at **`1,356 ms` (cold) / `1,607 ms` (warm)** on a 25-note vault.

On a **500-note uncached vault**, pre-window synchronous disk scanning (`sync_checklist_flags()`) stalls native window creation itself for **`1,934 ms`** (**`25×` slower** than warm cached `77 ms`), pushing full interactivity to **`3,011 ms`**. Additionally, a Phase 2 (`792cc59`) regression in `Editor.svelte` triggers a spurious startup `Unsaved` → `save_note` → 7-IPC reload storm (`+541–560 ms`) AND silently overwrites ordered lists (`1. 2. 3.`) in `Welcome to Notebox.md` into bullet lists (`- `) on first launch.

---

## 2. Test Methodology & Cold vs. Warm Definitions

- **Binary Tested:** Unmodified release build compiled directly from `792cc59` (`CARGO_TARGET_DIR=%TEMP%\notebox-audit-target`, `custom-protocol`, `opt-level = 3`, `lto = true`, embedded `build/index.html` and `build/_app/`), because the pre-existing `src-tauri/target/release/notebox.exe` (`09/11/2026`) is pre-Phase 2.
- **Vault Isolation:** Disposable `%TEMP%` vaults only (`25`-note benchmark vault with `forest` dark theme + `3` open tabs, and `500`-note vault with plain active tab). Zero interaction with `C:\Users\[LOCAL_USER]\Documents\Notebox`.
- **Cold Start (App Profile Cold):** Fresh, empty `WEBVIEW2_USER_DATA_FOLDER` per run (new WebView2 profile, GPU/shader/LevelDB caches, newly spawned `msedgewebview2.exe` process tree).
  - *Boundary disclosed:* Resident Edge/WebView2 processes on the host kept OS standby RAM warm for WebView2 runtime DLLs; true post-reboot cold-disk OS paging adds further latency on top of the measured WebView2 init.
- **Warm Start:** Reuses an already-initialized `WEBVIEW2_USER_DATA_FOLDER` after a warmup run and clean exit of `notebox.exe` and child `msedgewebview2.exe` processes.
- **Uncached Disk Cold Vault (`500-prime`):** Freshly copied 500-note vault whose `.md` files had not yet been read into OS filesystem cache.
- **Measurement Tooling:** High-resolution Win32 wall-clock HWND/pixel sampler (`#FFFFFF`, `#121212`, `#FBF7FE`, `#0B1510`) paired with WebView2 CDP Performance/Navigation timestamps and frontend IPC/DOM instrumentation, all anchored to Windows process launch (`T0 = 0 ms`).

---

## 3. Baseline Startup Timeline (`792cc59`)

### 3.1 25-Note Vault (Production Release, 3 Cold + 3 Warm Runs, `ms` from `T0`)

| Milestone | Cold #1 | Cold #2 | Cold #3 | **Cold Avg** | Warm #1 | Warm #2 | Warm #3 | **Warm Avg** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **1. Process launch** | 0 | 0 | 0 | **0** | 0 | 0 | 0 | **0** |
| **2. SQLite/vault init (`Database::new()` upper bound = pre-HWND)** | <=58 | <=103 | <=48 | **<=70** | <=44 | <=66 | <=64 | **<=58** |
| **3. Native window creation & visible (`1200×800`, `#FFFFFF`)** | 58 | 103 | 48 | **70** | 44 | 66 | 64 | **58** |
| **4. WebView2 init (`CDP target` / `navigationStart`)** | 323 / 429 | 364 / 460 | 348 / 446 | **345 / 445** | 322 / 467 | 453 / 579 | 321 / 447 | **365 / 498** |
| **5. Frontend entry point execution (`domInteractive`)** | 466 | 496 | 483 | **482** | 536 | 641 | 490 | **556** |
| Pure blank white (`#FFFFFF`) visible duration | 407 | 400 | 433 | **413** | 501 | 562 | 421 | **495** |
| Total blank window (`#FFFFFF` + `#121212` clear) duration | 440 | 440 | 479 | **453** | 566 | 615 | 481 | **554** |
| First paint (`FP`) / First CSS pixel (`#FBF7FE` Lavender) | 477 / 498 | 516 / 543 | 498 / 527 | **497 / 523** | 563 / 610 | 667 / 681 | 503 / 545 | **578 / 612** |
| **6. First meaningful UI render (`workspace DOM` / `FCP`)** | 596 / 849 | 636 / 856 | 627 / 846 | **620 / 850** | 695 / 715 | 838 / 907 | 660 / 731 | **731 / 784** |
| **7. Initial note list loaded (`25` cards)** | 653 | 691 | 686 | **677** | 815 | 1019 | 890 | **908** |
| **8. Session restoration completed (`forest` + `3` tabs + editor text)** | 795 | 813 | 798 | **802** | 925 | 1146 | 1060 | **1044** |
| Final saved dark theme (`forest`) visibly painted | 981 | 972 | 960 | **971** | 809 | 1011 | 872 | **897** |
| **9. Application fully interactive (`Saved` + editable + 2× rAF)** | 1356* | 1365* | 1346* | **1356*** | 1483* | 1716* | 1621* | **1607*** |

*\*Note on Cold vs. Warm:* Opening and validating existing Chromium LevelDB/GPU/shader/Site-Characteristics caches in a reused `WEBVIEW2_USER_DATA_FOLDER` added `~50–150 ms` over an empty profile when OS WebView2 DLLs were already cached in standby RAM. On true post-reboot cold disk, OS runtime DLL paging dominates instead.
*\*All 25-note runs triggered the Phase 2 `Editor.svelte:722` `setEditable` spurious `Unsaved` → `save_note` + 7-IPC reload storm (`22` total startup IPCs), inflating `T8 -> T9` by `~550 ms`.*

> **Important Measurement Finding:** `notebox.db-shm` remains on disk across exits because `tauri::Builder::run` exits without explicitly dropping `rusqlite::Connection`. Polling for `-shm` file presence measures poll latency, not SQLite init. Because `Database::new()` runs synchronously right before window creation in `src-tauri/src/lib.rs`, **`tWinCreated` bounds SQLite + vault init completion.**

### 3.2 Vault-Size & Disk-Cache Scaling (`792cc59` Release, 500-Note Vault, Plain Active Tab)

| Milestone | 25-Note Warm Avg | 500-Note Uncached Cold (`500-prime`) | 500-Note Warm (`500-warm`) | Uncached vs. Warm Delta |
|---|---:|---:|---:|---:|
| **Native window created (after `Database::new()`)** | 58 ms | **1,934 ms** | **77 ms** | **+1,857 ms (25× slower)** |
| **WebView2 `navigationStart`** | 498 ms | 2,296 ms | 428 ms | +1,868 ms |
| **First CSS pixel (`#FBF7FE`)** | 612 ms | 2,359 ms | 523 ms | +1,836 ms |
| **Workspace DOM mounted** | 731 ms | 2,496 ms | 608 ms | +1,888 ms |
| **Initial note list loaded (`500` cards)** | 908 ms | 2,770 ms | 915 ms | +1,855 ms |
| **Session restoration completed** | 1,044 ms | 2,983 ms | 1,049 ms | +1,934 ms |
| **Fully interactive (`Saved`, no `setEditable` mismatch)** | *(~1,060 ms w/o storm)* | **3,011 ms** | **1,068 ms** | **+1,943 ms** |

*(In dev mode against Vite `127.0.0.1:1420`, unbundled ESM loading serves 131 resources vs. 36 in release, adding `~220–260 ms` to workspace mount and session restoration, with blank-window durations of `472–606 ms` `#FFFFFF` and up to `735 ms` including `#121212`.)*

---

## 4. Root-Cause Analysis (Code References & Mechanisms)

### RC-1 (CRITICAL): Visible-by-Default Window + Missing Native Background + Unstyled White First Paint
- [src-tauri/tauri.conf.json](../../src-tauri/tauri.conf.json#L13-L22): `"main"` window (`1200×800`, `decorations: false`) does not set `"visible": false` or `"backgroundColor"`. Windows shows a raw `#FFFFFF` HWND at `44–103 ms` — **~`400 ms` before WebView2 finishes initializing**.
- [src/routes/+layout.ts](../../src/routes/+layout.ts#L5-L6): `ssr = false; prerender = false;`, while [src/app.html](../../src/app.html#L1-L13) has no inline background or theme script.
- [src/app.css](../../src/app.css#L294) & [src/lib/stores/appState.svelte.ts](../../src/lib/stores/appState.svelte.ts#L619): `:root:not([data-theme])` defaults to `Lavender` (`#FBF7FE`), and `applyTheme()` waits for 5 sequential IPCs (`get_vault_path`, `get_folders`, `get_tags`, `get_smart_folders`, `get_session`) before setting `data-theme`.
- **Visual sequence proven:** `400–562 ms` blank `#FFFFFF` -> `33–65 ms` blank `#121212` -> `199–483 ms` wrong Lavender `#FBF7FE` flash -> final dark theme at `897–971 ms` avg.

### RC-2 (CRITICAL/HIGH): Synchronous Pre-Window `Database::new()` & Unbounded `O(N)` File Scan (`sync_checklist_flags`)
- [src-tauri/src/lib.rs](../../src-tauri/src/lib.rs#L155-L156): `Database::new(vault_dir)` executes synchronously on the main thread before `tauri::Builder::default().run(...)`, blocking WebView2 creation behind full vault startup.
- [src-tauri/src/db/mod.rs](../../src-tauri/src/db/mod.rs#L96-L99) & [L125-L165](../../src-tauri/src/db/mod.rs#L125-L165): Every launch synchronously runs `purge_old_trash()`, `seed_defaults()`, and `sync_checklist_flags()`. `sync_checklist_flags()` queries every non-trash unlocked note, calls `fs::read_to_string(&full_path)`, allocates `content.to_lowercase()`, scans 11 substrings, and runs autocommit `UPDATE`s — even though `create_note_core`, `save_note_core`, and `remove_note_lock_core` already update `has_checklist` on every write.
- **Measured impact:** **`1,934 ms`** pre-window stall on 500 uncached `.md` files (`25×` slower than cached `77 ms`), scaling linearly to multi-second white/delayed launches on larger vaults, HDDs, or OneDrive Files On-Demand.

### RC-3 (HIGH): 11-Call Sequential IPC Waterfall, Duplicate/Dead Queries, N+1 SQLite & 35 Sync Main-Thread Commands
- [src/lib/stores/appState.svelte.ts](../../src/lib/stores/appState.svelte.ts#L511-L689) & [L780-L811](../../src/lib/stores/appState.svelte.ts#L780-L811) execute **11 sequential `await` IPC round-trips** (12 on first launch with `read_note`):
  1. `get_vault_path` (`L514`)
  2. `get_folders` (`L520`) — correlated `COUNT(*)` subquery per folder ([folders.rs](../../src-tauri/src/commands/folders.rs#L42))
  3. `get_tags` (`L521`) — **Duplicate #1**; correlated `COUNT(*)` subquery per tag ([tags.rs](../../src-tauri/src/commands/tags.rs#L167-L169))
  4. `get_smart_folders` (`L522`) — **100% Dead Work** (`appState.smartFolders` is never read anywhere in `src/`; [Sidebar.svelte](../../src/lib/components/layout/Sidebar.svelte#L443-L523) hardcodes Quick Access items)
  5. `get_session` (`L526`) — parses `session.json` + queries locked note IDs ([session.rs](../../src-tauri/src/commands/session.rs#L9-L55))
  6. `get_notes(selectedView)` (`L807`)
  7. `get_notes('all')` (`L782`) — **Full Duplicate** whenever startup view is `'all'`
  8. `get_notes('pinned')` (`L786`) — loads full `NoteSummary[]` + tags just for `.length`
  9. `get_notes('checklist')` (`L788`) — loads full `NoteSummary[]` + tags just for `.length`
  10. `get_notes('trash')` (`L790`)
  11. `get_tags` (`L795`) — **Duplicate #2**
- **N+1 SQLite Tag Queries ([notes.rs](../../src-tauri/src/commands/notes.rs#L835-L847)):** `get_notes_core` prepares and executes a separate `SELECT` per returned note (`~2N–5N` statements across startup), and [schema.rs](../../src-tauri/src/db/schema.rs#L1-L68) has zero secondary indexes.
- **35 Synchronous Main-Thread Commands ([lib.rs](../../src-tauri/src/lib.rs#L202-L245)):** All 35 `#[tauri::command]` functions (`32` in `commands/*.rs` + `3` in `lib.rs`) are synchronous `pub fn`, running on Tauri's main window thread and contending on `Mutex<Connection>`.
- **Measured impact:** `358.2 ms` IPC waterfall span on 500 notes; parallel deduplication cuts 25-note IPC time `3.9×` (`42.9 ms → 11.0 ms`).

### RC-4 (HIGH): Phase 2 (`792cc59`) Regression — `setEditable()` Spurious Startup Save Storm & Markdown Corruption
- [src/lib/components/layout/Editor.svelte](../../src/lib/components/layout/Editor.svelte#L714-L723) (added in Phase 2, alongside [L557](../../src/lib/components/layout/Editor.svelte#L557) & [L679](../../src/lib/components/layout/Editor.svelte#L679)) calls `editor.setEditable(...)` without the 2nd argument (`emitUpdate = false`).
- In `@tiptap/core`, `setEditable(editable, emitUpdate = true)` unconditionally runs `this.emit("update", { transaction: this.state.tr })` (`docChanged === false`).
- `onUpdate` ([Editor.svelte](../../src/lib/components/layout/Editor.svelte#L496-L505)) does not check `transaction.docChanged`, converts HTML via lossy `htmlToMarkdown()`, marks clean notes `Unsaved`, and triggers `save_note` + 7 reload IPCs + `save_session`.
- **Measured impact:** Adds **`+541–560 ms`** to `fullyInteractiveMs` (`14 -> 22–24` startup IPCs) AND silently corrupts `Welcome to Notebox.md`'s numbered list (`1.–4.`) into `- ` bullets via [markdown.ts](../../src/lib/utils/markdown.ts#L152-L155) on first launch.

### RC-5 (HIGH): 716.8 KB Monolithic Chunk, Eager Modals/TipTap Construction & 1.13 MB Redundant Icon PNGs
- `build/_app/immutable/chunks/NMQ4C-do.js` is **`716,768 B`** and lacks `<link rel="modulepreload">` in `build/index.html`.
- [src/routes/+page.svelte](../../src/routes/+page.svelte#L10-L17) eagerly imports `Editor` (12 TipTap extensions + `marked`), `FindReplace`, `SettingsModal`, `PasswordModal`, `ExportModal`, and `ConfirmModal`.
- [Editor.svelte](../../src/lib/components/layout/Editor.svelte#L520-L522) constructs `new Editor(...)` synchronously on mount before any IPC runs, stalling the main thread **`98–146 ms`** between chunk load completion and the very first IPC (`get_vault_path`).
- `static/favicon.png` (`564,197 B`) and `static/notebox-icon.png` (`564,197 B`) are byte-identical **1.13 MB** PNGs fetched and decoded twice on startup ([app.html](../../src/app.html#L5), [TitleBar.svelte](../../src/lib/components/layout/TitleBar.svelte#L137)); [package.json](../../package.json#L34) still lists unused `lucide-svelte`.

### RC-6 (MEDIUM): Unvirtualized `NoteList`, Sequential Images, Duplicated Tab Content in `session.json` & Loose Backlinks Scan
- [NoteList.svelte](../../src/lib/components/layout/NoteList.svelte#L378): Renders all `N` note cards synchronously (`51 ms` at 25 notes; **`232.6 ms` main-thread freeze** at 500 notes).
- [Editor.svelte](../../src/lib/components/layout/Editor.svelte#L586-L607): Fetches embedded `.assets/images/...` sequentially via `await`.
- [models/session.rs](../../src-tauri/src/models/session.rs#L3-L16): Persists full Markdown `content` for every open tab inside `session.json`.
- [appState.svelte.ts](../../src/lib/stores/appState.svelte.ts#L453-L465): `currentBacklinks` scans `allNotesSnapshot` with loose substring matching (`n.title.toLowerCase().includes(...)`), inflating backlink counts (`110` on `Scale Note 1`).

---

## 5. Prioritized Optimization Proposals & Risk Assessment

*Constraints honored: UI layout preserved across all 6 themes and 3 densities; Phase 2 close/save lifecycle preserved; zero SQLite schema migrations; no arbitrary splash screen; lock/security redaction preserved.*

| Priority | Proposal | Target Files | Expected Impact | Risk & Mitigation |
|---|---|---|---|---|
| **P0** | **Hide Window Until First Styled Paint + Native Background Color:** Set `"visible": false` in `tauri.conf.json`; in Rust `setup()`, perform lightweight partial read of `.notebox/session.json`'s `theme` and call `window.set_background_color(...)` matching the exact theme background; cache last theme in `localStorage` applied synchronously by an inline `<head>` script in `src/app.html`; show window on first styled paint (`requestAnimationFrame` after theme+shell mount) via a Rust `show_main_window` command (or adding `"core:window:allow-show"` to `capabilities/default.json`) with a Rust-side fail-safe timer (~1500 ms) so the window can never stay hidden on error. | `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/lib.rs`, `src/app.html`, `src/routes/+page.svelte`, `src/lib/stores/appState.svelte.ts` | Eliminates **100% of the `400–562 ms` blank `#FFFFFF` window**, `#121212` flash, and `199–483 ms` wrong-theme Lavender flash. | **Low–Medium.** Risk: window remains hidden if JS errors before show. Mitigation: Rust fail-safe fallback timer (~1500 ms) + native test with missing/corrupt `session.json`. |
| **P0** | **Fix Phase 2 `setEditable()` Save Storm & Markdown Corruption:** Pass `false` as the 2nd argument (`emitUpdate = false`) to all 3 `editor.setEditable(...)` calls (`Editor.svelte:557, 679, 722`) and guard `onUpdate` with `if (isInternalUpdate \|\| !transaction.docChanged) return;`. | `src/lib/components/layout/Editor.svelte` | Eliminates **`+541–560 ms`** spurious startup save storm (`22–24 -> 13` IPCs) and halts silent corruption of `Welcome to Notebox.md` on launch. | **Very Low.** Pure bugfix; preserves all real edits (`docChanged === true`). Add Vitest regression check asserting zero `save_note` IPC calls on startup. |
| **P1** | **Move `sync_checklist_flags()` & `purge_old_trash()` Off Blocking Pre-Window Path + Async Commands:** Keep core SQLite connection/schema open in `setup()`, gate legacy `sync_checklist_flags()` behind a one-time `.notebox/.checklist_synced_v1` marker and run it + `purge_old_trash()` on a background thread after window init; convert heavy I/O Tauri commands to `async fn` via `tauri::async_runtime::spawn_blocking`. | `src-tauri/src/lib.rs`, `src-tauri/src/db/mod.rs`, `src-tauri/src/commands/*.rs` | Eliminates **`1,857 ms+`** uncached pre-window disk/AV stall on 500 notes (multi-second savings on large/OneDrive vaults) and keeps Win32/WebView2 event loop unblocked. | **Medium.** Risk: background `purge_old_trash()` racing with `get_session()` for 31-day-old trashed tabs. Mitigation: keep SQLite mutex serialized; fast indexed check or schedule purge right after initial bootstrap. |
| **P1** | **Batched `bootstrap_app` IPC + Remove Dead `get_smart_folders` + Fix N+1 Tag Query:** Remove dead `loadSmartFolders()` from startup; expose 1 `bootstrap_app` Rust command returning `{ vault_path, folders, tags, session, notes, trash_notes }`; derive `allCount`/`pinnedCount`/`checklistCount` in memory from `allNotesSnapshot` (dropping 3 redundant `get_notes` + duplicate `get_tags`); replace per-note N+1 tag queries in `get_notes_core` with 1 batched `SELECT nt.note_id, t.name FROM note_tags nt JOIN tags t ON t.id = nt.tag_id` `HashMap` lookup (zero schema change). | `src/lib/stores/appState.svelte.ts`, `src-tauri/src/commands/notes.rs`, `src-tauri/src/commands/session.rs` | Collapses **11–13 sequential IPCs -> 1**, cutting IPC/SQL latency by **~75–85%** (`43 ms -> ~8–11 ms` on 25 notes; `358 ms -> ~35–55 ms` on 500 notes). | **Low.** Preserve `startupView`, `openNoteRecords`, and `redact_locked_tabs`; ensure non-`'all'` startup views still populate `allNotesSnapshot` for counts/backlinks. |
| **P2** | **Lazy-Load Modals, Overlap `appState.init()` with TipTap Init & Shrink 1.13 MB PNG Icons:** Dynamically `import()` `SettingsModal`, `ExportModal`, `PasswordModal`, `ConfirmModal`, and `FindReplace`; kick off `appState.init()` concurrently before TipTap `new Editor(...)`; remove unused `lucide-svelte`; resize `notebox-icon.png` & `favicon.png` from `564 KB` each to compact `~3–5 KB` (`64×64` PNG / `.ico`). | `src/routes/+page.svelte`, `src/lib/components/layout/Editor.svelte`, `static/notebox-icon.png`, `static/favicon.png`, `package.json` | Cuts critical JS parse/mount stall by **`~80–120 ms`** and eliminates `1.13 MB` redundant PNG decode on startup. | **Low.** Local dynamic modal chunk loads in `~5–15 ms` on demand. Verify shortcuts and Phase 2 modal tests stay green. |
| **P2** | **Parallelize Embedded Image Loading:** Replace sequential `for ... await imageService.getImageData()` in `Editor.svelte:589-606` with `Promise.all` (re-checking `gen === loadGeneration` afterward). | `src/lib/components/layout/Editor.svelte` | Linear speedup for multi-image notes. | **Very Low.** Preserve active-tab cancellation check. |
| **P3** | **Virtualize/Progressive-Mount `NoteList` (100+ Notes) & Slim `session.json`:** Window `NoteList.svelte` (or render first ~30 cards immediately + rest via `requestIdleCallback`); store `content: ""` in `session.json` for clean persisted tabs and load on tab focus while keeping `is_dirty` & scratch content intact. | `src/lib/components/layout/NoteList.svelte`, `src/lib/stores/appState.svelte.ts`, `src-tauri/src/commands/session.rs` | Eliminates **`232.6 ms` freeze** on 500-note vaults and keeps `session.json` tiny. | **Medium.** Must preserve arrow-key navigation, density heights, context menus, and unsaved tab recovery. |

---

## 6. Known Boundaries & Unverified Items

1. **True Post-Reboot Cold-Disk WebView2 Runtime Paging:** Host Edge/WebView2 processes cached runtime DLLs in standby RAM; post-reboot cold disk adds extra WebView2 init latency, further increasing the value of P0 (hidden-until-ready window) and P1 (overlapping DB setup).
2. **Live User Vault Characteristics:** By strict safety policy, `C:\Users\[LOCAL_USER]\Documents\Notebox` was never inspected; vault note count, file sizes, image count, or OneDrive sync state on the user's actual vault are unknown (and any large/OneDrive vault directly amplifies RC-2).
