# Notebox — Phase 2 Stage 0 Baseline: State Integrity Audit (`A6–A7` & State Persistence)

**Repository:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow`\
**Branch / HEAD:** `feature/ui-refined-package` @ `7d45cdc` (`7d45cdc7`)  
**Stack:** Svelte 5 + TypeScript + Tauri v2 + Rust + SQLite (WAL / FTS5) + TipTap v3  
**Auditor:** Agent 2 (`p2-state-auditor` — State Integrity Auditor)  
**Scope:** Audit Areas 1–6 (`A6–A7` & State Persistence) verified directly against live source code and tests (read-only audit; zero source modifications).

---

## 1. Executive Summary & Classification Counts

| Classification | Count | IDs |
|---|---:|---|
| **Verified Defect** | **18** | `ST-01` .. `ST-18` |
| **Design Recommendation** | **4** | `ST-DR-01` .. `ST-DR-04` |
| **Hypothesis** | **2** | `ST-HYP-01` .. `ST-HYP-02` |
| **Unverified State** | **3** | `ST-UV-01` .. `ST-UV-03` |
| **Total Findings** | **27** | |

### Severity Breakdown (Verified Defects)
- **High (`6`):** `ST-01`, `ST-02`, `ST-03`, `ST-04`, `ST-05`, `ST-06`
- **Medium (`9`):** `ST-07`, `ST-08`, `ST-09`, `ST-10`, `ST-11`, `ST-12`, `ST-13`, `ST-14`, `ST-15`
- **Low (`3`):** `ST-16`, `ST-17`, `ST-18`

---

## 2. Scope Coverage Matrix (Areas 1–6)

| Audit Area | Live Code Verified | Key Findings |
|---|---|---|
| **1. Cross-Surface Synchronization** (`NoteList` selection, `Editor` document, `TabBar` active tab, internal active-note state, persisted note/session identity) | `appState.svelte.ts`, `Editor.svelte`, `TabBar.svelte`, `Toolbar.svelte`, `NoteList.svelte`, `StatusBar.svelte`, `+page.svelte` | `ST-01`, `ST-03`, `ST-05`, `ST-09`, `ST-14` |
| **2. Tab & Note Lifecycle** (note switching, switching back, multiple open tabs, closing inactive/active tab, creating new note) | `appState.svelte.ts:415-615, 664-672`, `TabBar.svelte`, `Editor.svelte`, `NoteList.svelte` | `ST-03`, `ST-05`, `ST-09`, `ST-10`, `ST-12`, `ST-17`, `ST-DR-04` |
| **3. Trash & Metadata Fallback** (delete active, restore, permanent delete, Recently Deleted listing/counts/badges, open-tab metadata fallback in Toolbar/Editor) | `appState.svelte.ts:617-653`, `NoteList.svelte:145-168, 255-359`, `Toolbar.svelte:84-88, 334-357`, `Editor.svelte:521-533`, `notes.rs:365-420, 674-691`, `db/mod.rs:85-112` | `ST-01`, `ST-06`, `ST-18`, `ST-DR-01` |
| **4. Folder & Tag State / Counts** (`allCount` vs `notes.length`, Trash exclusion, filter synchronization across folders/tags/search) | `Sidebar.svelte:23, 58-61, 99-193, 296, 412, 558`, `appState.svelte.ts:315-412`, `folders.rs:13`, `tags.rs:12-14, 131-133`, `search.rs:28, 64`, `SettingsModal.svelte:562` | `ST-07`, `ST-08`, `ST-11`, `ST-15`, `ST-DR-02`, `ST-DR-03` |
| **5. Startup & Session Persistence** (session bounds, `activeTabId`, restored view vs initial `loadNotes()`, window close flush, persisted UI/editor preferences) | `appState.svelte.ts:160-255, 674-705, 747-761`, `session.rs:7-42`, `models/session.rs:4-56`, `+page.svelte:43-58`, `TitleBar.svelte:18-28`, `Editor.svelte:313`, `app.css:934` | `ST-04`, `ST-13`, `ST-14`, `ST-HYP-01`, `ST-UV-01` |
| **6. Note-Lock & Open Tab Interaction** (locking an open decrypted tab, unlock/remove-lock tab sync, session.json plaintext leak, backend key cache) | `PasswordModal.svelte:11-107`, `notes.rs:212-220, 286-294, 473-559`, `lib.rs:15`, `appState.svelte.ts:144-148, 175-178, 246-247, 681-705` | `ST-02`, `ST-10`, `ST-16`, `ST-UV-01` |

---

## 3. Verified Defects (`ST-01` .. `ST-18`)

### `ST-01` — Active-Tab Metadata & Actions Coupled to Filtered `appState.notes`
1. **Finding ID:** `ST-01` *(corresponds to Roadmap `AUD-16` & `AUD-34`)*
2. **Description:** `Toolbar`, `Editor`, `+page.svelte` (`Ctrl+Shift+P`), `appState.currentBacklinks`, and `appState.openNoteByTitle` resolve the active tab's note record by searching the currently filtered `appState.notes` array instead of a filter-independent record cache.
3. **Reproduction steps:**
   1. Open a persisted note (e.g., created on an earlier date, uncategorized or in `Personal`) in a tab.
   2. Click `Recently Deleted` (or `Pinned`, `Checklists`, or another folder/tag that excludes the open note) in `Sidebar`.
   3. Observe `Toolbar` right actions, `Editor` metadata line, `StatusBar` backlinks, and try pressing `Ctrl+Shift+P` or clicking a `[[wiki-link]]` to a note outside the current filter.
4. **Expected behavior:** The active tab retains its true `updated_at` date, true folder (omitted or `'Uncategorized'` when `folder_name` is `null`), `Pin` and `Lock` toolbar controls, `Ctrl+Shift+P` shortcut, accurate non-trash backlinks, and wiki-link resolution regardless of which sidebar view is currently listed in `NoteList`.
5. **Actual behavior:**
   - `Toolbar.svelte:84-88` sets `activeNote = null`, hiding `Pin` and `Lock` buttons (`Toolbar.svelte:334-357`).
   - `Editor.svelte:521-533` falls back to `new Date().toISOString()` (showing today's date instead of `note.updated_at`) and `'Personal'` (`Editor.svelte:529`, even for uncategorized notes where `folder_name === null`).
   - `+page.svelte:121-124` (`Ctrl+Shift+P`) silently does nothing.
   - `appState.svelte.ts:134-142` (`currentBacklinks`) filters `this.notes`, dropping backlinks to `0` (or counting trashed notes when viewing `Recently Deleted`).
   - `appState.svelte.ts:144-158` (`openNoteByTitle`) searches only `this.notes`, creating a duplicate note instead of opening an existing note located outside the current filter.
6. **Affected component:** `Toolbar.svelte`, `Editor.svelte`, `src/routes/+page.svelte`, `appState.svelte.ts`, `StatusBar.svelte`
7. **Relevant source location:**
   - `src/lib/components/layout/Toolbar.svelte:84-88, 334-357`
   - `src/lib/components/layout/Editor.svelte:521-533`
   - `src/routes/+page.svelte:120-124`
   - `src/lib/stores/appState.svelte.ts:134-158, 331-341`
8. **Severity:** High
9. **User impact:** Essential note actions (`Pin`, `Lock`, `Ctrl+Shift+P`) vanish mid-session when browsing another folder or Trash; the editor displays fabricated dates and false `Personal` folder membership; wiki-links can silently create duplicate notes.
10. **Proposed minimal correction:** Maintain an `openNoteRecords: Record<string, NoteSummary | NoteDetail>` map in `appState` populated on open, save, pin, lock, unlock, restore, and purged on permanent delete/empty trash; point `Toolbar`, `Editor.getNoteMetadata`, and `Ctrl+Shift+P` to it. Never fall back to `new Date()` for a persisted `note_id`, and omit the folder segment (or show `'Uncategorized'`) when `folder_name` is `null`. Query/index non-trash notes independently for `currentBacklinks` and `openNoteByTitle`.
11. **Regression tests required:**
    - Unit/store test: switching `selectedSmartFolder` to `'trash'` or an empty folder preserves `openNoteRecords[activeTab.note_id]` date, folder (`null` ≠ `'Personal'`), `pinned`, and `locked` flags.
    - Component test: `Toolbar` renders `Pin` and `Lock` buttons and `Editor` shows original `updated_at` while viewing `Recently Deleted`.
    - Store test: `openNoteByTitle` resolves an existing non-trash note even when `appState.notes` is filtered to another folder.

---

### `ST-02` — Locking Does Not Redact/Close Open Tab, `session.json` Persists Decrypted Locked Content in Plaintext, and Restart Bypasses Unlock
1. **Finding ID:** `ST-02` *(extends Roadmap `AUD-07` with session persistence & backend findings)*
2. **Description:** Note encryption state is not enforced across open tabs or `session.json` persistence. Locking an already-open note leaves its decrypted tab open; unlocking a note writes decrypted `tab.content` in plaintext into `.notebox/session.json`; and restarting the app restores that decrypted plaintext without checking `note.locked` or prompting for the password.
3. **Reproduction steps:**
   1. Open a note in a tab (optionally with unsaved edits) and click `Lock Note` in `Toolbar` or `NoteList` context menu; submit a password.
   2. Observe the active editor tab remains open with full plaintext.
   3. Alternatively, unlock a locked note (`PasswordModal` -> `handleUnlockSubmit`), wait `>1000ms` for `persistSession()`, inspect `.notebox/session.json` on disk, then restart Notebox.
   4. After restart, inspect the restored tab and try editing it.
4. **Expected behavior:**
   - Locking an open note flushes/warns on dirty edits and immediately closes or redacts matching tabs in `appState.tabs` (and clears plaintext from `session.json`).
   - Unlocked note plaintext is never written unencrypted to `session.json` (or locked tabs are redacted/locked on startup before rendering and require `PasswordModal` unlock).
5. **Actual behavior:**
   - `PasswordModal.svelte:31-35` calls `noteService.lockNote(...)` and `loadNotes()`, leaving any open tab for `targetNoteForPassword.id` open with decrypted `tab.content` visible.
   - `notes.rs:482-493` encrypts the on-disk `.md` file (ignoring unsaved in-memory editor edits) and caches the password in `state.unlocked_keys`, while `notes.rs:487-490` leaves plaintext `preview` in SQLite (`NoteList.svelte:312` still displays it).
   - `appState.svelte.ts:681-705` and `session.rs:29-42` serialize `this.tabs` (including decrypted `tab.content`) in plaintext to `.notebox/session.json`.
   - On restart, `state.unlocked_keys` (`lib.rs:15`) is empty, yet `appState.init()` (`appState.svelte.ts:176-178`) restores `savedSession.tabs` verbatim, displaying the locked note's decrypted plaintext without authentication. Subsequent edits fail `save_note` (`notes.rs:286-294`: `"Cannot save locked note without unlocking"`), silently reverting `saveStatus` to `'dirty'` (`appState.svelte.ts:577-580`).
6. **Affected component:** `PasswordModal.svelte`, `appState.svelte.ts`, `src-tauri/src/commands/notes.rs`, `src-tauri/src/commands/session.rs`
7. **Relevant source location:**
   - `src/lib/components/modals/PasswordModal.svelte:31-35, 53-72`
   - `src/lib/stores/appState.svelte.ts:175-178, 246-247, 577-580, 681-705`
   - `src-tauri/src/commands/notes.rs:286-294, 473-496`
   - `src-tauri/src/commands/session.rs:29-42`
   - `src/lib/components/layout/NoteList.svelte:312`
8. **Severity:** High
9. **User impact:** Severe confidentiality/security failure—a locked note remains readable on screen after locking, its plaintext is stored unencrypted in `session.json` on disk, and restarting the application bypasses the password gate while silently breaking auto-save.
10. **Proposed minimal correction:**
    1. In `PasswordModal.handleLockSubmit()` / `appState`: save (or confirm discard if dirty) before calling `lock_note`, then immediately close matching tabs in `appState.tabs` and trigger `persistSession()`. Clear `unlocked_keys` entry on `lock_note` (or require explicit unlock) and redact `notes.preview` when `locked = 1`.
    2. In `persistSession()` / `save_session`: omit or redact `tab.content` for any tab whose `note_id` corresponds to a locked note.
    3. In `appState.init()`: cross-check restored tabs against note lock status; close/redact locked tabs and prompt via `PasswordModal` when selected.
11. **Regression tests required:**
    - Frontend store/component test: locking an active open note removes/redacts its tab from `appState.tabs` and clears `tab.content`.
    - Frontend startup test: restoring a `SessionState` containing a `locked` note's `note_id` never exposes decrypted content in `appState.tabs` or Editor.
    - Rust backend test: `lock_note` redacts `preview` (or `get_notes` suppresses `preview` when `locked = 1`), and `save_session` / `get_session` does not retain plaintext for locked notes.

---

### `ST-03` — Debounced Auto-Save Targets `this.activeTab` at Timer Fire Time & Drops Edits / Desyncs `saveStatus` on Tab Switch or Close
1. **Finding ID:** `ST-03`
2. **Description:** `updateActiveNoteTitle` (`400ms`) and `updateTabContent` (`500ms`) schedule `this.saveActiveNote()`, which reads `this.activeTab` when the timeout fires rather than saving the tab that was edited. Switching or closing tabs within the debounce window strands dirty edits unsaved and leaves `saveStatus` out of sync with the active tab.
3. **Reproduction steps:**
   1. Open Note A (Tab A) and Note B (Tab B, clean).
   2. Type a sentence in Tab A (`tabA.is_dirty = true`, `saveStatus = 'dirty'`, `500ms` timer started).
   3. Within `< 500ms`, click Tab B (`setActiveTab(tabB.id)`) or close Tab A (`closeTab(tabA.id)`).
   4. Wait `> 500ms` and inspect Tab A on disk, `tabA.is_dirty`, and `StatusBar`.
4. **Expected behavior:** Switching away from or closing a dirty tab flushes its pending auto-save (or saves by captured `tabId`), and `StatusBar`'s `saveStatus` always reflects the currently active tab's `is_dirty` state.
5. **Actual behavior:**
   - When the timer fires on Tab B, `saveActiveNote()` (`appState.svelte.ts:556-558`) checks `const tab = this.activeTab` (Tab B), sees `!tab.is_dirty`, returns early, leaves Tab A unsaved on disk (`tabA.is_dirty = true`), and leaves `appState.saveStatus` stuck on `'dirty'` (`"Unsaved"`) even though Tab B has no unsaved changes.
   - If Tab B was also dirty, `saveActiveNote()` saves Tab B and sets `appState.saveStatus = 'saved'` while Tab A remains unsaved.
   - `closeTab()` (`appState.svelte.ts:461-476`) splices the tab out without flushing `autoSaveTimer`, discarding edits made within the last `400–500ms`.
   - `setActiveTab`, `nextTab`, `prevTab`, `openNoteInTab`, `createScratchTab`, and `closeTab` never synchronize `this.saveStatus` with the newly active tab.
6. **Affected component:** `appState.svelte.ts`, `StatusBar.svelte`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:432-583` (`:461-497`, `:515-518`, `:547-550`, `:556-583`)
8. **Severity:** High
9. **User impact:** Silent data loss on quick tab close/switch; misleading `"Unsaved"` / `"Saved"` indicators in `StatusBar`.
10. **Proposed minimal correction:** Parameterize `saveTab(tabId: string)` (capturing `tab.id` when scheduling `autoSaveTimer`, or keeping per-tab timers), flush pending dirty saves when switching away from or closing a tab (`closeTab`), and recompute/sync `this.saveStatus` whenever `activeTabId` changes.
11. **Regression tests required:**
    - Store unit test: edit Tab A, immediately call `setActiveTab(tabB.id)`, advance fake timers 600ms -> verify `noteService.saveNote` was called for Tab A (`tabA.is_dirty === false`) and `saveStatus === 'saved'`.
    - Store unit test: edit Tab A, immediately call `closeTab(tabA.id)` -> verify Tab A's changes are flushed to `noteService.saveNote` before removal.

---

### `ST-04` — `appState.init()` Executes `loadNotes()` Before Restoring `startupView` and Saved Filters
1. **Finding ID:** `ST-04` *(corresponds to Roadmap `AUD-06` part 3)*
2. **Description:** `appState.init()` loads notes using default `'all'` filter state before fetching `session.json` and restoring `startupView` (`'all' | 'pinned' | 'last_session'`) and `selectedFolderId` / `selectedTag` / `selectedSmartFolder`, and never reloads `notes` afterward.
3. **Reproduction steps:**
   1. Open Settings -> General and set `Default Startup View` to `Pinned Notes` (or `Last Session` while a folder/tag is selected).
   2. Wait `>1000ms` for session save, then restart Notebox.
   3. Observe `Sidebar` highlight vs `NoteList` header and note cards.
4. **Expected behavior:** On startup, `NoteList` renders only the notes matching the restored `startupView` / filter (e.g., only pinned notes when `startupView === 'pinned'`, or the saved folder/tag when `startupView === 'last_session'`), and if no tabs were restored, the fallback tab opens the first note of that restored view.
5. **Actual behavior:** `appState.svelte.ts:170` runs `await this.loadNotes()` with `selectedSmartFolder = 'all'`. Lines `189-201` (and `220-232`) then update `selectedSmartFolder` / `selectedFolderId` / `selectedTag`, **without calling `loadNotes()` again**. Sidebar highlights `Pinned` (or the saved folder/tag), while `NoteList` displays `All Notes`. Additionally, if `!restored || this.tabs.length === 0`, line `246-247` opens `this.notes[0]` from `All Notes` instead of the restored view.
6. **Affected component:** `appState.svelte.ts`, `NoteList.svelte`, `Sidebar.svelte`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:167-255` (`:170`, `:189-201`, `:220-232`, `:245-251`)
8. **Severity:** High
9. **User impact:** `Default Startup View` (`Pinned Notes` / `Last Session`) misleads users on every launch by showing the wrong note list beneath a highlighted Sidebar filter.
10. **Proposed minimal correction:** Restore session state (and apply `startupView` filter selection) *before* calling `await this.loadNotes()` (or re-call `await this.loadNotes()` immediately after lines `189-232` and before the fallback `this.notes[0]` tab check at `:246`).
11. **Regression tests required:**
    - Store unit test: mock `sessionService.getSession()` returning `startup_view: 'pinned'` (and `'last_session'` with `selected_folder_id`); assert `noteService.getNotes` is called with `'pinned'` / `selected_folder_id` before `init()` resolves and `appState.notes` matches the restored view.

---

### `ST-05` — `Editor.svelte` 300ms `isInternalUpdate` Lock Drops Early Keystrokes & Uncancelled Async Image Load Overwrites Switched Tab
1. **Finding ID:** `ST-05`
2. **Description:** `Editor.loadTabContent()` holds `isInternalUpdate = true` across an asynchronous `imageService.getImageData()` loop and a `300ms` `setTimeout` without cancellation or stale-load guards.
3. **Reproduction steps:**
   1. Rapid-typing case: Switch to a tab and immediately type within `300ms`.
   2. Async-image race: Open Tab A containing `.assets/images/...` references, then immediately click Tab B before `imageService.getImageData` resolves.
4. **Expected behavior:** Typing immediately after switching tabs updates `tab.content` and triggers auto-save; switching away from a loading tab aborts stale `setContent()` calls so Tab A never overwrites Tab B's editor document.
5. **Actual behavior:**
   - `Editor.svelte:317`: `onUpdate` exits early (`if (isInternalUpdate) return;`) for `300ms` after `loadTabContent` (`Editor.svelte:402`), even though `setContent(html, { emitUpdate: false })` already suppresses update emission—silently dropping keystrokes from `appState.updateTabContent(md)`. Overlapping tab switches also collide on the single un-cleared `setTimeout`.
   - `Editor.svelte:385-401`: After `await imageService.getImageData(relPath)`, `loadTabContent` does not verify `lastLoadedTabId === tabId` or `appState.activeTabId === tabId`, allowing a slow Tab A image load to call `editor.commands.setContent(html)` over Tab B.
6. **Affected component:** `Editor.svelte`
7. **Relevant source location:**
   - `src/lib/components/layout/Editor.svelte:316-325, 350-405` (`:317`, `:356`, `:377-379`, `:385-402`)
8. **Severity:** High
9. **User impact:** Fast typists lose initial characters after switching tabs (never synced to `tab.content` or saved); switching away from an image-heavy note can replace the newly selected tab's visible document with the previous note's HTML.
10. **Proposed minimal correction:** Introduce a monotonic `loadGeneration` counter checked after every `await` in `loadTabContent` (aborting if `gen !== loadGeneration || appState.activeTabId !== tabId`), and wrap only synchronous `editor.commands.setContent(html, { emitUpdate: false })` in `isInternalUpdate = true; try { ... } finally { isInternalUpdate = false; }` (removing the `300ms` timeout).
11. **Regression tests required:**
    - Component/integration test: simulate delayed `imageService.getImageData` on Tab A, switch to Tab B before resolution, and verify Tab B's ProseMirror document is not overwritten when Tab A's promise resolves.
    - Component test: dispatch editor input immediately (`<50ms`) after `loadTabContent` and assert `appState.updateTabContent` is invoked.

---

### `ST-06` — `emptyTrash()` and Startup `purge_old_trash()` Leave Permanently Deleted Notes Open as Ghost Tabs
1. **Finding ID:** `ST-06`
2. **Description:** Unlike `deleteNote()`, neither `emptyTrash()` nor startup `purge_old_trash()` closes open tabs referencing permanently deleted notes.
3. **Reproduction steps:**
   1. Navigate to `Recently Deleted` and click a trashed note card (`NoteList.svelte:238`) so it opens in a tab.
   2. Click `Delete All` (`NoteList.svelte:155-160` -> `appState.emptyTrash()`).
   3. Observe `TabBar` and `Editor`, then edit the open tab.
   4. (Startup variant): Have an open tab in `session.json` for a trashed note older than 30 days so `Database::new` (`db/mod.rs:85`) purges it on launch.
4. **Expected behavior:** `emptyTrash()` closes all open tabs whose `note_id` was in Trash (just like `deleteNote` does), and `appState.init()` removes or reconciles restored tabs whose `note_id` no longer exists in SQLite.
5. **Actual behavior:**
   - `appState.svelte.ts:644-653` (`emptyTrash`) reloads `notes`, `folders`, and `tags` without closing matching tabs in `this.tabs`.
   - `appState.svelte.ts:175-178` restores `savedSession.tabs` without verifying `note_id` existence after `db.purge_old_trash()` (`db/mod.rs:85`).
   - Editing the remaining ghost tab triggers `save_note` (`notes.rs:275-281`) -> `Err("Note not found: ...")`, which `saveActiveNote()` (`appState.svelte.ts:577-580`) silently catches, leaving `saveStatus = 'dirty'` permanently and persisting a dead `note_id` into `session.json`.
6. **Affected component:** `appState.svelte.ts`, `TabBar.svelte`, `Editor.svelte`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:175-178, 577-580, 617-624, 644-653`
   - `src/lib/components/layout/NoteList.svelte:155-160, 238`
   - `src-tauri/src/db/mod.rs:85, 91-112`
   - `src-tauri/src/commands/notes.rs:275-281, 674-691`
8. **Severity:** High
9. **User impact:** Users can keep editing a deleted ghost tab after emptying Trash or auto-purge, with every auto-save failing silently and unsaved edits lost.
10. **Proposed minimal correction:** Before/after `noteService.emptyTrash()`, close all tabs in `this.tabs` matching trashed note IDs (or check against loaded trash IDs / `noteService.readNote`); in `appState.init()`, validate restored `tab.note_id` values against active/existing notes and prune stale tabs.
11. **Regression tests required:**
    - Store unit test: open a trashed note in a tab, call `emptyTrash()`, and assert the tab is closed from `appState.tabs`.
    - Store unit test: pass a `session.json` tab referencing a non-existent `note_id` to `init()` and assert the dead tab is dropped.

---

### `ST-07` — Search Lifecycle Desync: `isSearching` Never Resets, View Switching Fails to Clear Search, and Search Conflicts with Trash/Tag Filters
1. **Finding ID:** `ST-07` *(corresponds to Roadmap `AUD-21`)*
2. **Description:** Search state (`searchQuery`, `searchResults`, `isSearching`, and `Sidebar` local `searchInput`) is poorly synchronized with sidebar navigation and async IPC completion.
3. **Reproduction steps:**
   1. Type a query into `#sidebar-search-input` (e.g., `"nonexistent"`).
   2. Click `All Notes`, `Pinned`, `Personal`, or `#todo` in `Sidebar`.
   3. Alternatively, open `Recently Deleted` (with trashed notes present) and type a word from a trashed note in Search.
4. **Expected behavior:**
   - `isSearching` returns to `false` after search completes or errors, ignoring stale out-of-order responses.
   - Switching to a folder, smart folder, or tag clears active search (`searchQuery` and `Sidebar`'s input) and highlights the clicked sidebar item.
   - Searching either searches across the appropriate scope or clearly communicates scope.
5. **Actual behavior:**
   - `appState.svelte.ts:406`: `this.isSearching = true` is never reset to `false` in `try` or `catch`, and has no request counter for overlapping searches.
   - `appState.svelte.ts:343-397`: `selectFolder`, `selectTag`, and `selectSmartFolder` do not clear `searchQuery` or `searchResults`, and `Sidebar.svelte:23` stores a separate `searchInput` `$state('')`. After clicking a folder/tag, `NoteList.svelte:100` remains stuck on `Search: "..."`, all Sidebar items lose active styling (`Sidebar.svelte:58-61, 412, 558` check `!appState.searchQuery`), and `displayedNotes` intersects new `this.notes` with stale `searchResults`.
   - `appState.svelte.ts:125-131` + `search.rs:28, 64`: While in `Recently Deleted`, `search_notes` returns only `is_trash = 0` notes while `this.notes` contains only `is_trash = 1`, so `displayedNotes` always returns `[]` (`0 notes`).
6. **Affected component:** `appState.svelte.ts`, `Sidebar.svelte`, `NoteList.svelte`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:125-131, 343-357, 391-412`
   - `src/lib/components/layout/Sidebar.svelte:23, 58-61, 99-111, 254, 412, 558`
   - `src/lib/components/layout/NoteList.svelte:99-102`
   - `src-tauri/src/commands/search.rs:28, 64`
8. **Severity:** Medium
9. **User impact:** Users get trapped in a `Search: "..."` view with `0 notes` and broken sidebar highlights when clicking folders/tags, and cannot search inside `Recently Deleted`.
10. **Proposed minimal correction:** Add a monotonic `searchRequestId` + `finally { this.isSearching = false }` in `executeSearch()`, clear `searchQuery`/`searchResults` in `selectFolder`/`selectTag`/`selectSmartFolder`, bind `Sidebar`'s input directly to `appState.searchQuery` (removing duplicate `searchInput`), and decide/align Trash search behavior.
11. **Regression tests required:**
    - Store unit test: `executeSearch` sets `isSearching` back to `false` on both resolved and rejected IPC calls, and discards out-of-order responses.
    - Store unit test: `selectFolder`, `selectTag`, and `selectSmartFolder` reset `searchQuery === ''` and `searchResults === []`.

---

### `ST-08` — `Sidebar` `All Notes` Count Falls Back to `appState.notes.length` When `allCount === 0`
1. **Finding ID:** `ST-08` *(corresponds to Roadmap `AUD-35` part 2)*
2. **Description:** `Sidebar.svelte` renders the `All Notes` badge using logical OR (`||`) against `appState.allCount`.
3. **Reproduction steps:**
   1. Have `0` active (non-trashed) notes and `>= 1` note in `Recently Deleted`.
   2. Click `Recently Deleted` in `Sidebar` (`appState.notes` now holds the trashed notes).
   3. Inspect the `All Notes` counter badge in `Sidebar`.
4. **Expected behavior:** `All Notes` displays `0` (the count of non-trashed notes).
5. **Actual behavior:** `Sidebar.svelte:296` evaluates `{appState.allCount || appState.notes.length}`. Because `0` is falsy in JavaScript, `All Notes` displays `appState.notes.length` (the `Recently Deleted` count).
6. **Affected component:** `Sidebar.svelte`
7. **Relevant source location:**
   - `src/lib/components/layout/Sidebar.svelte:296`
   - `src/lib/stores/appState.svelte.ts:91, 317-318`
8. **Severity:** Medium
9. **User impact:** Misleading sidebar count when all notes are trashed, falsely implying active notes exist in `All Notes`.
10. **Proposed minimal correction:** Replace `{appState.allCount || appState.notes.length}` with `{appState.allCount}`.
11. **Regression tests required:**
    - Component/static test: with `appState.allCount = 0` and `appState.notes = [trashedNote]`, `All Notes` badge renders `"0"`.

---

### `ST-09` — `tab.title` Desyncs from Rust `sanitize_title` & Auto-Created `'Scratchpad'` Converts to Persisted Note on Empty `Ctrl+S`
1. **Finding ID:** `ST-09`
2. **Description:** `saveActiveNote()` and `convertScratchToNote()` ignore the `NoteSummary` returned by Rust `save_note` / `create_note`, leaving `tab.title` out of sync with Rust's `sanitize_title()`. Additionally, `createScratchTab('Scratchpad')` sets a non-`'Untitled'` title on an empty scratch tab, triggering accidental note creation on `Ctrl+S`.
3. **Reproduction steps:**
   1. Open a note with body `"First heading\nBody"`, clear the title input to `""`, and wait for auto-save (`400ms`).
   2. Observe `NoteList` card title vs `TabBar` tab title and `Editor` title input.
   3. Close the last tab (`closeTab` creates `'Scratchpad'`), then press `Ctrl+S` without typing anything.
4. **Expected behavior:** `tab.title` synchronizes with `updated.title` / `created.title` returned by Rust; an empty newly spawned scratch tab does not create a persisted `'Scratchpad'` note on `Ctrl+S`.
5. **Actual behavior:**
   - `appState.svelte.ts:565`: `const updated = await noteService.saveNote(...)` leaves `updated` unused; `tab.title` stays `""` (`TabBar` shows `"Untitled"`) while `NoteList` shows `"First heading"` from Rust `sanitize_title()` (`notes.rs:72-86`). Same in `convertScratchToNote()` (`:590-596`).
   - `appState.svelte.ts:472` (`closeTab`) and `:249` (`init`) call `createScratchTab('Scratchpad')` with `is_dirty: true`. In `saveActiveNote()` (`:570`), `(tab.title && tab.title !== 'Untitled' && tab.title.trim().length > 0)` evaluates `true` for `'Scratchpad'`, calling `convertScratchToNote()` and saving an empty `'Scratchpad'` note to SQLite.
6. **Affected component:** `appState.svelte.ts`, `TabBar.svelte`, `Editor.svelte`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:249, 415-430, 472, 565-576, 590-596`
   - `src-tauri/src/commands/notes.rs:72-86`
8. **Severity:** Medium
9. **User impact:** `TabBar` and `NoteList` show conflicting titles for the same note; closing the last tab and pressing `Ctrl+S` creates empty `"Scratchpad"` clutter notes.
10. **Proposed minimal correction:** Assign `tab.title = updated.title` in `saveActiveNote()` and `tab.title = created.title` in `convertScratchToNote()`; pass default `'Untitled'` (or check `tab.title !== 'Scratchpad'` / require non-empty `content` or user-edited title flag) before converting an empty scratch tab to a persisted note.
11. **Regression tests required:**
    - Store unit test: saving a note with empty title updates `tab.title` to `updated.title` returned by `saveNote`.
    - Store unit test: pressing `saveActiveNote()` on an untouched `createScratchTab('Scratchpad')` does not call `noteService.createNote`.

---

### `ST-10` — `openNoteInTab` Concurrent Duplicate-Tab / Active-Tab Race, Locked-Note Bypass, & `PasswordModal` Direct Tab Mutation
1. **Finding ID:** `ST-10`
2. **Description:** `openNoteInTab()` has an async check-then-push race that can create duplicate tabs for the same `note_id`, does not guard against locked notes when called outside `NoteList`, and `PasswordModal` bypasses `appState` tab helpers without saving session state.
3. **Reproduction steps:**
   1. Trigger `openNoteInTab(id)` twice before `noteService.readNote(id)` resolves (e.g., rapid double-click on a `NoteList` card), or click Note A then Note B while `readNote(A)` is slow.
   2. Click a `[[wiki-link]]` (`openNoteByTitle`) to a locked note, or launch with a locked note as `notes[0]` when `session.json` has no tabs.
   3. Unlock a note via `PasswordModal` and close the app within `1000ms` (or observe `TabBar` if its title changed).
4. **Expected behavior:** At most one tab exists per `note_id`; the most recently requested note becomes active; `openNoteInTab` triggers `PasswordModal` for locked notes (or refuses placeholder plaintext); `PasswordModal` updates tab title and schedules session save.
5. **Actual behavior:**
   - `appState.svelte.ts:434-455`: Both concurrent `openNoteInTab(id)` calls pass `this.tabs.find` before either pushes, producing two tabs for the same `note_id`. Slow `readNote(A)` resolving after `readNote(B)` overwrites `this.activeTabId`.
   - `appState.svelte.ts:148, 247`: Calling `openNoteInTab` on a locked note loads the literal string `"[LOCKED NOTE] Please enter password to view content."` (`notes.rs:219`) into `tab.content` instead of prompting `PasswordModal`.
   - `PasswordModal.svelte:55-72, 94-99`: Mutates `appState.tabs` / `activeTabId` directly without updating `existing.title` or calling `appState.scheduleSessionSave()`.
6. **Affected component:** `appState.svelte.ts`, `PasswordModal.svelte`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:144-149, 246-248, 432-459`
   - `src/lib/components/modals/PasswordModal.svelte:53-74, 94-99`
   - `src-tauri/src/commands/notes.rs:212-220`
8. **Severity:** Medium
9. **User impact:** Duplicate tabs for the same note can cause conflicting edits; clicking a wiki-link to a locked note displays raw sentinel text; unlocked tabs are not scheduled for session save.
10. **Proposed minimal correction:** Track an in-flight `pendingOpenRequests` map / monotonic `openRequestSeq` in `openNoteInTab()`, check `note.locked` before opening raw content (routing to `PasswordModal` unlock flow if locked and unauthenticated), and route `PasswordModal` tab updates through an `appState` helper that syncs `title` and calls `scheduleSessionSave()`.
11. **Regression tests required:**
    - Store unit test: two concurrent `openNoteInTab('id-1')` calls with a deferred `readNote` promise produce exactly 1 tab for `'id-1'`.
    - Store unit test: opening Note A (slow) then Note B (fast) leaves `activeTabId` on Note B.

---

### `ST-11` — Folder Rename / Delete & `duplicateNote` Leave `NoteList` Folder Badges, `Sidebar` Folder List, and Folder Counts Stale
1. **Finding ID:** `ST-11`
2. **Description:** Several folder and note mutations update only `folders` or only `notes`, leaving the complementary panel's state stale.
3. **Reproduction steps:**
   1. Rename a folder containing notes (`Sidebar` -> folder rename input). Observe `NoteList` card badges (`📁 <old name>`) and `Editor` metadata.
   2. Select a folder in `Sidebar` and delete it (`Sidebar` -> delete folder -> Confirm). Observe `Sidebar` folder list and `All Notes` active state.
   3. Delete a *non-selected* folder containing notes while viewing `All Notes`. Observe card badges.
   4. Right-click a note inside a folder and click `Duplicate Note`. Observe the folder's `note_count` in `Sidebar`.
4. **Expected behavior:** Renaming or deleting any folder refreshes both `folders` and `notes` (and deleting the active folder cleanly transitions to `All Notes`); duplicating a note refreshes `folders` (and `tags` if needed).
5. **Actual behavior:**
   - `Sidebar.svelte:163-165` (`handleRenameFolder`): Calls `loadFolders()` without `appState.loadNotes()`, leaving old `folder_name` on cards and `Editor`.
   - `Sidebar.svelte:183-188` (`handleDeleteFolder`): When `selectedFolderId === id`, calls `appState.selectFolder(null)` without `await` and **never calls `loadFolders()`**, leaving the deleted folder visible in `Sidebar` and leaving `selectedSmartFolder = null` (so `All Notes` is unhighlighted). When `selectedFolderId !== id`, calls `loadFolders()` without `loadNotes()`, leaving stale `📁 <deleted folder>` pills on cards.
   - `appState.svelte.ts:664-672` (`duplicateNote`): Calls `loadNotes()` without `loadFolders()`, leaving the parent folder's `note_count` stale.
6. **Affected component:** `Sidebar.svelte`, `appState.svelte.ts`, `NoteList.svelte`, `Editor.svelte`
7. **Relevant source location:**
   - `src/lib/components/layout/Sidebar.svelte:158-193`
   - `src/lib/stores/appState.svelte.ts:343-349, 664-672`
8. **Severity:** Medium
9. **User impact:** Deleted folders stay visible in Sidebar, renamed/deleted folder names linger on note cards and Editor metadata, and folder counts fail to increment after duplicating a note.
10. **Proposed minimal correction:** Call `await Promise.all([appState.loadFolders(), appState.loadNotes()])` after `renameFolder` and `deleteFolder`; if `selectedFolderId === id`, await `appState.selectSmartFolder('all')` (which sets `selectedSmartFolder = 'all'` and reloads notes); add `await this.loadFolders()` in `duplicateNote()`.
11. **Regression tests required:**
    - Component/store test: deleting the currently selected folder invokes `loadFolders()` and switches active view to `'all'` (`selectedSmartFolder === 'all'`, `selectedFolderId === null`).
    - Store test: `duplicateNote()` invokes `folderService.getFolders()` to refresh `folder.note_count`.

---

### `ST-12` — Creating a Note While Viewing a Filtered View (`Trash`, `Pinned`, `Checklists`, `Tag`, `Search`) Opens an Orphaned Note Missing from `NoteList`
1. **Finding ID:** `ST-12`
2. **Description:** `createNewNote()`, `convertScratchToNote()`, and `openNoteByTitle()` create a plain, unpinned, untagged, non-checklist note and reload `appState.notes` under the currently active filter.
3. **Reproduction steps:**
   1. Select `Pinned` (or `Checklists`, a `#tag`, or `Recently Deleted`) in `Sidebar`, or run a search query.
   2. Press `Ctrl+N` (or click the `New Note` button in `NoteList` header / empty state).
4. **Expected behavior:** Either the view switches to `All Notes` (or the target folder) so the newly created note appears selected in `NoteList`, or the UI clearly handles the created note without losing selection/metadata.
5. **Actual behavior:** `appState.svelte.ts:606-615` creates the note with `folderId ?? this.selectedFolderId` and calls `this.loadNotes()` while `selectedSmartFolder` (`'pinned'`/`'checklist'`/`'trash'`), `selectedTag`, or `searchQuery` remains active. The new note is excluded from `appState.notes` (`NoteList` does not list or highlight it) while opening in `Editor`—and because of `ST-01`, `Toolbar` omits Pin/Lock and `Editor` falls back to `'Personal'` / today's date.
6. **Affected component:** `appState.svelte.ts`, `NoteList.svelte`, `Sidebar.svelte`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:149-157, 585-615`
   - `src/lib/components/layout/NoteList.svelte:196-203, 223-229`
8. **Severity:** Medium
9. **User impact:** Creating a note while filtered makes the user think note creation failed (the note doesn't appear in the list) or leaves `NoteList` selection and `Editor` out of sync.
10. **Proposed minimal correction:** In `createNewNote()` (when not called from inside a matching folder), clear `searchQuery` and reset non-folder filters (`selectedTag = null; selectedSmartFolder = folderId || this.selectedFolderId ? null : 'all'`) before/with `loadNotes()`, or pass `openNoteRecords` so metadata stays accurate if filter is intentionally retained.
11. **Regression tests required:**
    - Store unit test: calling `createNewNote()` while `selectedSmartFolder === 'trash'` or `selectedTag === 'work'` transitions to a view where the created note is present in `appState.displayedNotes` and selected.

---

### `ST-13` — Session Persistence Gaps: Unvalidated `active_tab_id`, Bounds Drift, Unflushed Close Timers, `fontSize` Init Race, and Unpersisted `zoomLevel` / `sortBy`
1. **Finding ID:** `ST-13` *(partially overlaps Roadmap `AUD-06` & `AUD-32`)*
2. **Description:** Multiple gaps exist between runtime UI/session state and `.notebox/session.json` persistence/restoration.
3. **Reproduction steps:**
   1. Set `active_tab_id` in `session.json` to an ID not in `tabs`, or set `sidebar_width: 410` / `note_list_width: 495`; launch Notebox.
   2. Set `fontSize` to `20px` in Settings, restart Notebox, and inspect computed `.ProseMirror` font size.
   3. Change zoom (`Ctrl+=`) or sort order (`Title`), restart Notebox, and inspect zoom/sort.
   4. Edit a note or resize a panel and click the TitleBar Close button within `<1000ms`.
4. **Expected behavior:**
   - Restored `activeTabId` falls back to `tabs[0].id` if not found in `tabs`.
   - Session width bounds match splitter drag bounds (`200..380` and `240..480`).
   - Restored `fontSize` applies immediately to the mounted TipTap editor on startup and updates reactively (`AUD-06`).
   - Pending `autoSaveTimer` and `sessionSaveTimer` flush before window close.
   - `zoomLevel` and `sortBy` persist across restarts (or are documented as session-only).
5. **Actual behavior:**
   - `appState.svelte.ts:178` trusts `savedSession.active_tab_id` without checking `tabs.some(t => t.id === savedSession.active_tab_id)`; an invalid ID leaves `activeTab === null` (`"No Note Open"` overlay) even when `tabs.length > 0`.
   - `appState.svelte.ts:181-182, 212-213` clamp widths to `200..420` and `240..500`, contradicting `+page.svelte:50, 55` (`200..380`, `240..480`).
   - `Editor.svelte:313` injects `font-size` once in `onMount` before async `appState.init()` finishes, and `src/app.css:934` hardcodes `font-size: 15px;` on `.ProseMirror`.
   - `TitleBar.svelte:18-28` calls `getCurrentWindow().close()` directly without flushing `saveActiveNote()` or `persistSession()`; `+page.svelte:174-182` has no close/unload flush listener.
   - `zoomLevel` (`appState.svelte.ts:56, 747-761`) and `sortBy` (`appState.svelte.ts:36`, `NoteList.svelte:175`) are omitted from `SessionState` (`src/lib/types/index.ts:73-90`, `src-tauri/src/models/session.rs:19-47`) and always reset on restart. (Rust `default_theme` at `session.rs:51` also defaults to `"warm-paper"` vs frontend `'lavender'` at `appState.svelte.ts:53`.)
6. **Affected component:** `appState.svelte.ts`, `TitleBar.svelte`, `Editor.svelte`, `src/routes/+page.svelte`, `src/app.css`, `src/lib/types/index.ts`, `src-tauri/src/models/session.rs`
7. **Relevant source location:**
   - `src/lib/stores/appState.svelte.ts:36, 53, 56, 178, 181-182, 212-213, 674-705, 747-761`
   - `src/routes/+page.svelte:50, 55, 174-182`
   - `src/lib/components/layout/TitleBar.svelte:18-28`
   - `src/lib/components/layout/Editor.svelte:313, 340-342`
   - `src/app.css:931-935`
   - `src/lib/types/index.ts:73-90`
   - `src-tauri/src/models/session.rs:19-56`
8. **Severity:** Medium
9. **User impact:** Corrupted `active_tab_id` shows a blank `"No Note Open"` screen despite open tabs; last-second edits/resizes before closing are lost; `fontSize`, `zoomLevel`, and `sortBy` fail to persist across restarts.
10. **Proposed minimal correction:** Validate `activeTabId` membership in `savedSession.tabs`; unify panel width bounds (`200..380`, `240..480`); flush `saveActiveNote()` and `persistSession()` in `TitleBar.handleClose` and a `beforeunload`/Tauri `onCloseRequested` hook; drive `.ProseMirror` font size via reactive `--editor-font-size` CSS variable (`app.css:934` removal); optionally add `#[serde(default)]` `zoom_level` and `sort_by` to `SessionState`.
11. **Regression tests required:**
    - Store unit test: `init()` with `active_tab_id: "missing"` selects `tabs[0].id`, and clamps widths to `200..380` / `240..480`.
    - Rust serde test: `SessionState` deserializes legacy JSON lacking optional fields cleanly (`backend_tests.rs`).

---

### `ST-14` — `TabState` `cursor_line`, `cursor_ch`, and `scroll_top` Are Never Written or Restored
1. **Finding ID:** `ST-14`
2. **Description:** `TabState` defines and persists `cursor_line`, `cursor_ch`, and `scroll_top` in `session.json` (and the seeded Welcome Note explicitly advertises `"Every tab, unsaved scratch note, cursor position, and scroll location is restored instantly"`), yet no frontend code ever updates or restores these fields.
3. **Reproduction steps:**
   1. Open a long note, scroll halfway down, place the cursor at line 20, col 5.
   2. Switch to another tab and switch back, or restart Notebox.
4. **Expected behavior:** Returning to a tab or restarting restores the saved scroll offset and cursor position (or the unused fields/product claim are aligned).
5. **Actual behavior:** `appState.svelte.ts:422-424, 449-451` and `PasswordModal.svelte:67-69` always initialize `cursor_line: 1, cursor_ch: 1, scroll_top: 0`. `Editor.svelte` never writes scroll/selection positions back to `appState.activeTab` and `loadTabContent()` (`Editor.svelte:350-405`) never scrolls `.editor-outer-container` or sets TipTap selection to the tab's saved position.
6. **Affected component:** `Editor.svelte`, `appState.svelte.ts`, `src/lib/types/index.ts`, `src-tauri/src/models/session.rs`
7. **Relevant source location:**
   - `src/lib/types/index.ts:68-70`
   - `src-tauri/src/models/session.rs:10-15`
   - `src-tauri/src/db/mod.rs:249`
   - `src/lib/stores/appState.svelte.ts:422-424, 449-451`
   - `src/lib/components/layout/Editor.svelte:350-405, 546-548`
8. **Severity:** Medium
9. **User impact:** Users lose their reading/editing place in long notes on every tab switch and application restart, contradicting the Welcome Note's documented behavior.
10. **Proposed minimal correction:** Record `.editor-outer-container.scrollTop` (debounced/on tab leave) and cursor position onto `appState.activeTab.scroll_top` / `cursor_line` / `cursor_ch`, and restore `scrollTop` (and optional cursor selection) after `setContent` in `loadTabContent()`.
11. **Regression tests required:**
    - Component/store test: scrolling Tab A, switching to Tab B, and switching back restores `tabA.scroll_top` on `.editor-outer-container`.

---

### `ST-15` — `SettingsModal` Storage `Total Notes` Metric Displays Filtered `appState.notes.length`
1. **Finding ID:** `ST-15` *(corresponds to Roadmap `AUD-23` part 2)*
2. **Description:** `SettingsModal` Storage category renders `{appState.notes.length}` labeled `"Total Notes"`, which reflects the currently active folder/tag/smart-folder filter rather than the vault total.
3. **Reproduction steps:**
   1. Select an empty folder (`0` notes) or `Recently Deleted` (`2` trashed notes) when the vault has active notes.
   2. Open Settings -> Storage -> `Database & Vault Status`.
4. **Expected behavior:** `Total Notes` displays `appState.allCount` (total active notes in the vault, optionally noting Trash count).
5. **Actual behavior:** `SettingsModal.svelte:562` renders `{appState.notes.length}`, showing `0` in an empty folder or the trash count in `Recently Deleted`.
6. **Affected component:** `SettingsModal.svelte`
7. **Relevant source location:**
   - `src/lib/components/modals/SettingsModal.svelte:562`
   - `src/lib/utils/phase-2-3-polish.test.ts:209` *(existing test pin `SETT-03` asserts `\{appState\.notes\.length\}`)*
8. **Severity:** Medium
9. **User impact:** Users see inaccurate vault statistics depending on which sidebar filter happened to be active when opening Settings.
10. **Proposed minimal correction:** Replace `{appState.notes.length}` with `{appState.allCount}` and update `SETT-03` (`phase-2-3-polish.test.ts:209`) in lockstep.
11. **Regression tests required:**
    - Component/test update: update `SETT-03` in `phase-2-3-polish.test.ts` to assert `{appState.allCount}` and add a behavioral assertion verifying `Total Notes` equals `allCount` while `selectedSmartFolder === 'trash'`.

---

### `ST-16` — `PasswordModal` Leaves Stale `targetNoteForPassword` Reference When Dismissed
1. **Finding ID:** `ST-16`
2. **Description:** Closing or cancelling `PasswordModal` resets form inputs and error text but leaves `appState.targetNoteForPassword` pointing at the previous `NoteSummary`.
3. **Reproduction steps:**
   1. Open `PasswordModal` on Note A (Lock or Unlock), then click `Cancel`, `X`, backdrop, or press `Escape`.
   2. Inspect `appState.targetNoteForPassword`.
4. **Expected behavior:** Dismissing `PasswordModal` resets `appState.targetNoteForPassword = null` alongside form fields.
5. **Actual behavior:** `PasswordModal.svelte:11-16` (`resetForm()`) only clears `password`, `confirmPassword`, `errorMessage`, and `isSubmitting`, leaving `appState.targetNoteForPassword` non-null across modal dismissals.
6. **Affected component:** `PasswordModal.svelte`, `appState.svelte.ts`
7. **Relevant source location:**
   - `src/lib/components/modals/PasswordModal.svelte:11-16, 114-123, 149-152, 219-222`
   - `src/lib/stores/appState.svelte.ts:108`
8. **Severity:** Low
9. **User impact:** Holds a stale `NoteSummary` reference in global store state; if `passwordModalOpen` is ever toggled programmatically without reassigning `targetNoteForPassword`, operations act on the stale note.
10. **Proposed minimal correction:** Clear `appState.targetNoteForPassword = null;` inside `resetForm()`.
11. **Regression tests required:**
    - Component/store test: dismissing `PasswordModal` sets `appState.targetNoteForPassword` to `null`.

---

### `ST-17` — `FindReplace` Query & Match State Persist Across Tab Switches and Note Deletion
1. **Finding ID:** `ST-17` *(relates to Roadmap `AUD-22`)*
2. **Description:** `FindReplace.svelte` holds local `findQuery`, `replaceQuery`, `matchCount`, and `currentMatchIndex` without resetting or re-evaluating matches when `appState.activeTabId` changes or `!appState.activeTab`.
3. **Reproduction steps:**
   1. Open `FindReplace` (`Ctrl+H`) in Tab A, type a query, then switch to Tab B.
   2. Observe `FindReplace` bar state (`matchCount`/`currentMatchIndex` also remain `0` because `Editor.findText` returns `void`).
4. **Expected behavior:** Switching tabs clears or re-runs match calculation against the newly active tab's document, and `FindReplace` disables/resets cleanly when `!appState.activeTab`.
5. **Actual behavior:** `FindReplace.svelte:5-8` never reacts to `appState.activeTabId` changes, leaving prior tab query/counts stale.
6. **Affected component:** `FindReplace.svelte`, `Editor.svelte`
7. **Relevant source location:**
   - `src/lib/components/layout/FindReplace.svelte:5-8, 51-131`
   - `src/lib/components/layout/Editor.svelte:140-159`
8. **Severity:** Low
9. **User impact:** Minor confusion when switching tabs with Find & Replace open.
10. **Proposed minimal correction:** Recompute matches via `$effect` on `appState.activeTabId` when `appState.findReplaceOpen && findQuery`, or reset match counters on tab change.
11. **Regression tests required:**
    - Component test: switching `appState.activeTabId` updates/resets `FindReplace` match state for the new document.

---

### `ST-18` — `ConfirmModal` Queued Transition Skips Re-Focus & Steals Focus on Detached Deleted Card Invoker
1. **Finding ID:** `ST-18` *(corresponds to Roadmap `AUD-19`)*
2. **Description:** `appState.resolveConfirm()` fires invoker focus restoration even when another confirmation is queued in `confirmQueue` and does not check `invoker.isConnected` when a deleted card unmounts; `ConfirmModal`'s `$effect` tracks only `confirmModalOpen`, skipping initial safe-button focus on queued item #2.
3. **Reproduction steps:**
   1. Queue two confirmations (`appState.confirm(...)` twice) and confirm/cancel the first; or permanently delete a trashed note card via keyboard so its card button unmounts.
4. **Expected behavior:** Only when `confirmQueue` becomes empty does `resolveConfirm()` restore focus, and if `!invoker?.isConnected` (deleted card), focus moves to the next `.notelist-card-item` or empty-state CTA. When advancing to queued item #2, `ConfirmModal` focuses item #2's safe button.
5. **Actual behavior:** `ConfirmModal.svelte:9-22` watches `appState.confirmModalOpen` (which stays `true`), so item #2's button is not focused, while `appState.svelte.ts:812-818` runs `setTimeout(..., 50)` to pull focus back to item #1's invoker in the background; for deleted cards, `invoker.focus()` targets a detached node, dropping focus to `document.body`.
6. **Affected component:** `ConfirmModal.svelte`, `appState.svelte.ts`
7. **Relevant source location:**
   - `src/lib/components/modals/ConfirmModal.svelte:9-22`
   - `src/lib/stores/appState.svelte.ts:804-830`
8. **Severity:** Low
9. **User impact:** Keyboard focus is lost to `document.body` after permanently deleting a note or stolen into the background during chained confirmations.
10. **Proposed minimal correction:** Track `appState.confirmOptions` inside `ConfirmModal`'s `$effect` (with `clearTimeout` cleanup), restore invoker focus in `resolveConfirm()` only when `this.confirmQueue.length === 0`, and fall back to the next card / list container when `!invoker?.isConnected`.
11. **Regression tests required:**
    - Store/component test: chained `confirm()` calls keep focus inside dialog #2, and resolving after deleting a card focuses a connected element rather than `document.body`.

---

## 4. Design Recommendations (`ST-DR-01` .. `ST-DR-04`)

- **`ST-DR-01` — Trashed Note Editability in Editor (`Editor.svelte:355`, `notes.rs:260-362`, `db/mod.rs:93`):** Opening a trashed note from `Recently Deleted` sets `editor.setEditable(true)` and allows `save_note` to overwrite `updated_at`, silently resetting the 30-day auto-purge timer (`db/mod.rs:93`). Recommend either making trashed notes read-only in Editor with a `"Restore to edit"` banner or explicitly confirming that editing inside Trash is desired.
- **`ST-DR-02` — Redundant `loadCounts()` / `loadTags()` Queries on Every Save & Mutation (`appState.svelte.ts:315-341, 370-371, 386-387, 568-569, 625-627, 636-638, 647-649`):** `loadCounts()` executes 4 full `get_notes` IPC queries (each joining `note_tags` per note) plus `loadTags()`, and 6 callers invoke `loadTags()` a second time immediately after `loadNotes()`. Replace `loadCounts()` with a single lightweight SQL aggregate `get_counts` command and remove duplicate `loadTags()` calls.
- **`ST-DR-03` — SQLite Tag Rename/Delete vs Inline `#tag` Markdown Tokens (`tags.rs:74-145`, `notes.rs:314-331`):** Renaming or deleting a tag in `Sidebar` updates `tags`/`note_tags` in SQLite, leaving `#oldtag` text inside `.md` files. On the next `save_note`, `extract_tags(&content)` re-creates `#oldtag` in SQLite. Decide whether tag rename/delete should rewrite/strip inline `#tag` tokens or keep inline `#tag` extraction separate from manual tags.
- **`ST-DR-04` — Unreachable `"No Note Open"` Overlay (`closeTab` `appState.svelte.ts:471-473` vs `Editor.svelte:605-620`):** Closing the last tab immediately spawns `'Scratchpad'`, making `Editor.svelte`'s `"No Note Open"` empty overlay unreachable via tab closing. Confirm whether Notepad-style auto-scratchpad on closing the last tab is intended.

---

## 5. Hypotheses (`ST-HYP-01` .. `ST-HYP-02`)

- **`ST-HYP-01` — Window Close Flush Timing in Native WebView2 (`TitleBar.svelte:18-28`, `lib.rs`):** Adding an async `persistSession()` / `saveActiveNote()` flush inside JS `beforeunload` alone may race with WebView2 teardown on Alt+F4 or taskbar close unless intercepted via Tauri `CloseRequested` event (preventing close until IPC save completes). Requires native WebView2 verification.
- **`ST-HYP-02` — Rapid Multi-Tab `loadNotes()` Stale-Response Overwrite (`appState.svelte.ts:331-341, 568`):** Once `ST-03` is fixed with per-tab auto-save, overlapping `save_note` completions triggering `loadNotes()` / `loadCounts()` could resolve out of order under slow disk/DB I/O unless `loadNotes()` also uses a monotonic request counter.

---

## 6. Unverified States (`ST-UV-01` .. `ST-UV-03`)

- **`ST-UV-01` — Live Process-Restart Session & Lock Verification:** Startup restore behavior for locked tabs in `session.json`, `purge_old_trash()` ghost tabs, `startupView = 'pinned' | 'last_session'`, and `fontSize` across a full `notebox.exe` quit/relaunch cycle was verified in source (`appState.svelte.ts`, `session.rs`, `db/mod.rs`) and has not yet been executed in an isolated disposable vault runtime pass.
- **`ST-UV-02` — Async Image Resolution Tab-Switch Timing (`Editor.svelte:385-402`):** Verified statically by control-flow inspection; exact live reproduction with multi-image notes under rapid tab switching in WebView2 has not been executed.
- **`ST-UV-03` — Browser Mock Fallback vs Tauri IPC Error Behavior (`src/lib/services/ipc.ts:15-26, 28-246`):** Behavior when real Tauri `invoke()` rejects (with `fallback === undefined` vs fallback-bearing commands like `get_vault_path`) has not been exercised under simulated backend failures in live WebView2.
