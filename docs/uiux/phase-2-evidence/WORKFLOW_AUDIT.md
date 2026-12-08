# Notebox Phase 2 Stage 0 — Workflow, IPC & Feedback Baseline Audit (`B1, B3–B7`)

**Repository:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow`\
**Branch / HEAD:** `feature/ui-refined-package` @ `7d45cdc7c916f17f5996232b6205d3dcbb30ddfc`  
**Stack:** Svelte 5 (Runes) + TypeScript + Tauri v2 + Rust + SQLite (WAL + FTS5) + TipTap v3  
**Auditor:** Agent 4 (`p2-workflow-auditor`) — Workflow & Feedback Auditor  
**Audit Scope:** `B1` (Global Feedback & Error Propagation), `B3` (Note / Folder / Tag Workflows), `B4` (`ConfirmModal` & `ExportModal`), `B5` (`PasswordModal` & `FindReplace`), `B6` (Rust IPC & SQLite Error Propagation / Migrations), `B7` (Undo & Recovery Feasibility Assessment)  
**Companion Baseline Docs:** [18_COMPREHENSIVE_UI_UX_HCI_AUDIT.md](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/18_COMPREHENSIVE_UI_UX_HCI_AUDIT.md), [19_UI_UX_REMEDIATION_ROADMAP.md](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/19_UI_UX_REMEDIATION_ROADMAP.md), [20_PHASE_1_IMPLEMENTATION_REPORT.md](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/20_PHASE_1_IMPLEMENTATION_REPORT.md), [PHASE_1_GITHUB_CHECKPOINT.md](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/git/PHASE_1_GITHUB_CHECKPOINT.md)

---

## 1. Executive Summary & Classification Counts

Direct source inspection of the frontend (`appState.svelte.ts`, `ipc.ts`, `+page.svelte`, `markdown.ts`, all 4 modals, and all 8 layout components) and the Rust backend (`src-tauri/src/lib.rs`, `db/`, `models/`, `commands/`) establishes that Notebox has clean structural building blocks (non-destructive `is_trash` soft-delete with `restore_note`, custom `ConfirmModal` with `0` native browser dialogs, `#[serde(default)]` session deserialization, and SQLite WAL mode), **but suffers from systemic error-swallowing and state-synchronization gaps across the IPC boundary**.

Most critically, `safeInvoke()` in [ipc.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/services/ipc.ts#L15-L26) catches production Tauri command failures and returns mock `fallback` data for **17 of 26** service methods — including `saveNote`, `readNote`, `createNote`, `createTag`, `updateTag`, and `searchNotes` — turning disk/SQLite failures into **false `"Saved"` / success states** while mutating in-memory `mockNotes`/`mockTags`. Combined with **30+ silent `catch` blocks** across `appState` and UI components, zero global toast/alert surfaces, decrypted locked-note persistence inside `.notebox/session.json`, `FindReplace` focus theft that causes a second `Enter` keystroke to overwrite matched text, and Rust `let _ =` / `.unwrap_or_default()` suppression, users receive almost no truthful feedback when workflows fail.

### Finding Classification Summary (`28` Total Findings)

| Classification | Count | IDs |
|---|---:|---|
| **Verified Defect** | **20** | `WF-01` .. `WF-20` |
| **Design Recommendation** | **4** | `WF-DR-01` .. `WF-DR-04` |
| **Hypothesis** | **2** | `WF-HYP-01` .. `WF-HYP-02` |
| **Unverified State** | **2** | `WF-UV-01` .. `WF-UV-02` |
| **Total** | **28** | |

*(Severity breakdown across the 20 Verified Defects: `Critical`: **1** (`WF-01`) · `High`: **10** (`WF-02`–`WF-06`, `WF-08`, `WF-12`, `WF-13`, `WF-15`, `WF-16`, `WF-17`) · `Medium`: **9** (`WF-07`, `WF-09`–`WF-11`, `WF-14`, `WF-18`–`WF-20`). Note: `WF-01` + `WF-17` overlap with `AUD-06`/`AUD-23`/`AUD-41`; exact cross-references are noted.)*

### Scope Coverage Matrix (`B1, B3–B7`)

| Scope Item | Area Audited | Key Findings |
|---|---|---|
| **B1** | Global feedback surfaces, silent `catch` blocks, false success | `WF-01`, `WF-02`, `WF-03`, `WF-04`, `WF-16`, `WF-17` |
| **B3** | Note, Folder & Tag CRUD, counts, active state, wiki-links | `WF-03`, `WF-04`, `WF-05`, `WF-06`, `WF-07`, `WF-08`, `WF-09`, `WF-10`, `WF-18`, `WF-19`, `WF-20` |
| **B4** | `ConfirmModal` & `ExportModal` workflows | `WF-11`, `WF-12`, `WF-DR-02`, `WF-DR-04`, `WF-HYP-01` |
| **B5** | `PasswordModal` / Lock & `FindReplace` reliability | `WF-13`, `WF-14`, `WF-15`, `WF-DR-01`, `WF-DR-03` |
| **B6** | Rust IPC & SQLite error propagation + migration safety | `WF-01`, `WF-08`, `WF-16`, `WF-HYP-02`, `WF-UV-01`, `WF-UV-02` |
| **B7** | Undo & Recovery Feasibility Assessment (7 criteria) | Section 8 (**Implement** for Soft-Delete only; **Defer** for Permanent Delete / Empty Trash / Folder / Tag) |

---

## 2. Global Feedback Mechanisms & Error Propagation Audit (`B1`)

### 2.1 Existing UI Feedback Surfaces

| Surface | Location | States Represented | Missing / Broken |
|---|---|---|---|
| **Global Toast / Alert Host** | *None* | None | No `ToastHost` or notification queue in `appState` or `+page.svelte` (`WF-02`, `AUD-13`). |
| **StatusBar Save Capsule** | [StatusBar.svelte:26-37](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/StatusBar.svelte#L26-L37) | `'saving' \| 'dirty' \| 'saved'` | No `'error'` state; lacks `role="status"` / `aria-live="polite"`; single global state shared across all tabs (`WF-04`). |
| **ConfirmModal** | [ConfirmModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ConfirmModal.svelte) | Blocking `alertdialog` / `dialog` | Queueing focus race & duplicate warning copy (`WF-11`). |
| **PasswordModal Inline Error** | [PasswordModal.svelte:208-213](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte#L208-L213) | `errorMessage` | Raw `e?.toString()` Rust error text; no `role="alert"`/`aria-invalid`; no submitting spinner (`WF-14`). |
| **Edit Tag Inline Error** | [Sidebar.svelte:738-740](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte#L738-L740) | `editTagError` | Unreachable for IPC failures in Tauri mode because `tagService.updateTag` swallows errors via `safeInvoke` (`WF-01`); missing `role="alert"`. |
| **Settings Vault Copy** | [SettingsModal.svelte:92-99,508](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L92-L99) | `copiedVault` (`2s`) | Silent `.catch(() => {})` on clipboard reject; silent no-op if `vaultPath` empty (`WF-02`, `WF-17`). |
| **Settings DB & Save Badges** | [SettingsModal.svelte:295-297,555-557](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L295-L297) | Static strings | Hardcoded `Active (400ms)` (vs `500ms` content / `1000ms` session) and hardcoded `Connected & Verified` regardless of DB/IPC status (`WF-17`). |

### 2.2 `safeInvoke()` Fallback Error-Swallowing Matrix ([ipc.ts:15-26](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/services/ipc.ts#L15-L26))

When `isTauri === true` and `invoke(cmd, args)` rejects, `safeInvoke` logs `console.warn` and **returns `fallback` whenever `fallback !== undefined`**:

| Service Method | Source Line | Fallback Supplied? | Production Failure Consequence |
|---|---|---|---|
| `noteService.createNote` | `ipc.ts:113` | **Yes** (fake `NoteSummary` + mutates `mockNotes`) | UI opens fake non-existent note; later edits fail silently. |
| `noteService.readNote` | `ipc.ts:135` | **Yes** (empty `content: ''` `NoteDetail`) | Failed DB/disk read opens blank editor pretending note is empty. |
| `noteService.saveNote` | `ipc.ts:145` | **Yes** (`found \|\| mockNotes[0]`) | **False `"Saved"`**: clears `tab.is_dirty` and sets `saveStatus = 'saved'`! |
| `noteService.duplicateNote` | `ipc.ts:199` | **Yes** (`mockNotes[0]`) | Attempts to open mock `'note-welcome'` instead of reporting failure. |
| `noteService.getNotes` | `ipc.ts:225-230` | **Yes** (filtered `mockNotes`) | Replaces real vault list with mock sample notes on query error. |
| `noteService.emptyTrash` | `ipc.ts:241` | **Yes** (`count` from `mockNotes`) | Pretends trash emptied successfully. |
| `noteService.exportNote` | `ipc.ts:245` | **Yes** (`''`) | *(Unused by `ExportModal.svelte`.)* |
| `folderService.getFolders` | `ipc.ts:251` | **Yes** (`mockFolders`) | Replaces real folders with mock `Personal` / `Work`. |
| `folderService.createFolder` | `ipc.ts:265` | **Yes** (fake `Folder` + mutates `mockFolders`) | Pretends folder was created. |
| `folderService.getSmartFolders` | `ipc.ts:284` | **Yes** (3 mock smart folders) | Masks SQLite error on startup. |
| `tagService.getTags` | `ipc.ts:298` | **Yes** (`mockTags`) | Replaces real tags with mock `work` / `personal` / `ideas`. |
| `tagService.createTag` | `ipc.ts:304` | **Yes** (fake `Tag` + mutates `mockTags`) | Swallows Rust duplicate/empty/DB error and closes input cleanly. |
| `tagService.updateTag` | `ipc.ts:319` | **Yes** (`t \|\| { ... }`) | Swallows Rust `"Tag not found"` / duplicate errors; `Sidebar.svelte:217` `catch` becomes unreachable in Tauri! |
| `searchService.searchNotes` | `ipc.ts:340` | **Yes** (`[]`) | Search SQL/FTS failure looks identical to `"No notes found"`. |
| `imageService.pasteImage` / `importImage` / `getImageData` | `ipc.ts:346,350,354` | **Yes** (`''`) | `Editor.svelte:198` inserts broken `<img src="" data-src="">` instead of showing error. |
| `sessionService.getSession` | `ipc.ts:360` | **Yes** (`null`) | Corrupted `session.json` parse error silently discards open tabs without warning. |
| `sessionService.getVaultPath` | `ipc.ts:368` | **Yes** (`'C:\\Users\\[LOCAL_USER]\\Documents\\Notebox'`) | Leaks hardcoded developer path (`AUD-23`). |
| `deleteNote`, `restoreNote`, `moveNote`, `pinNote`, `lockNote`, `unlockNote`, `removeNoteLock`, `renameFolder`, `deleteFolder`, `createSmartFolder`, `deleteSmartFolder`, `deleteTag`, `saveSession` | `ipc.ts:156..364` | **No** (`undefined`) | Throws error up to callers, where **all except `PasswordModal`** swallow it in `console.error`/`console.warn`. |

### 2.3 Exhaustive Frontend Silent `catch` & False-Success Inventory

- **`appState.svelte.ts` (20 catch sites):** `:154` (`openNoteByTitle` wiki-link create), `:163` (`init` `getVaultPath`), `:240` (`init` `getSession`), `:294` (`loadFolders`), `:302` (`loadTags`), `:310` (`loadSmartFolders`), `:326` (`loadCounts`), `:338` (`loadNotes`), `:409` (`executeSearch` — also leaves `isSearching = true`!), `:456` (`openNoteInTab`), `:577` (`saveActiveNote`), `:601` (`convertScratchToNote` — **causes `saveActiveNote:572` to falsely set `saveStatus = 'saved'`!**), `:612` (`createNewNote`), `:628` (`deleteNote`), `:639` (`restoreNote`), `:650` (`emptyTrash`), `:659` (`togglePinNote`), `:669` (`duplicateNote`), `:702` (`persistSession`), `:816` (`resolveConfirm` focus).
- **`Sidebar.svelte` (5 catch sites + 1 unguarded await):** `:123` (`handleCreateFolder`), `:153` (`handleCreateTag`), `:166` (`handleRenameFolder` — `finally` closes edit input silently), `:189` (`handleDeleteFolder`), `:227` (`handleConfirmDeleteTag` — dialog stays stuck open); plus `:650-654` (`updateTag` color swatch has **zero** `try/catch`).
- **`Editor.svelte` (3 catch sites):** `:200` (`handleImageFile`), `:395` (`loadTabContent` `getImageData`), `:516` (`navigator.clipboard.writeText`).
- **`TitleBar.svelte` (3 catch sites):** `:24` (`handleClose`), `:36` (`handleMinimize`), `:48` (`handleToggleMaximize`).
- **`SettingsModal.svelte` (1 catch site):** `:97` (`copyVaultPath`).
- **`+page.svelte` (1 catch site):** `:88` (`navigator.clipboard.writeText`).

---

## 3. Note, Folder & Tag Workflows Audit (`B3`)

### 3.1 Note Workflow Matrix

| Workflow | Entry Points | Verified Defects / Gaps |
|---|---|---|
| **Create Note** | `NoteList:197`, `+page:92` (`Ctrl+N`), `Editor:619`, `openNoteByTitle` | No in-flight guard against double-click/`Ctrl+N`. Creating while viewing `Recently Deleted` / `Pinned` / `Checklists` / Folder / Tag omits the new note from `appState.notes`, dropping Toolbar `Pin`/`Lock` & Editor metadata (`WF-05`). Empty `'Scratchpad'` tab (`title === 'Scratchpad'`, `is_dirty === true`) converts to a persisted empty note on `Ctrl+S` (`WF-03`). |
| **Edit & Auto-Save** | `Editor:316-325, 571-583`, `appState:499-604`, `+page:103` (`Ctrl+S`) | Debounced `saveActiveNote()` targets `this.activeTab` rather than the edited `tabId`, dropping pending saves if switching tabs within 400–500ms; global `saveStatus` misreports other tabs' dirty state; `updated.title` from `save_note` is discarded; `convertScratchToNote` failure falsely sets `saveStatus = 'saved'`; rapid tab switching during async `getImageData` can overwrite the new tab (`WF-03`, `WF-04`, `WF-18`). |
| **Rename Note** | `Editor:480-484, 571-583` (`400ms` debounce) | Empty title `""` saves sanitized title in DB/NoteList while keeping `tab.title === ""` (`WF-04`). |
| **Soft Delete (Trash)** | `NoteList:295` (card icon), `NoteList:418` (context menu) | Closes matching tabs without flushing or cancelling pending `autoSaveTimer`, silently losing dirty edits (`WF-06`); zero toast/Undo feedback (`WF-02`). |
| **Open Trashed Note** | `NoteList:89-97` | Clicking a trashed card opens it in an editable `Editor` tab (`setEditable(true)`) and auto-saves edits to `is_trash = 1` (`WF-07`). |
| **Restore Note** | `NoteList:257-261, 429-432` | No feedback toast; if original folder was deleted, Rust silently moves it to uncategorized (`notes.rs:413`); open tab loses toolbar/metadata when restored from Trash view (`WF-05`). |
| **Permanent Delete & Empty Trash** | `NoteList:155-160, 269-275, 440-448` | `emptyTrash()` **never closes open tabs** for purged notes (`WF-06`); card/menu permanent delete drops focus to `document.body` (`WF-11`); duplicate `"This cannot be undone."` copy (`WF-11`). |
| **Duplicate Note** | `NoteList:402-406` (right-click only) | Keyboard-unreachable (`AUD-31`); omits `await appState.loadFolders()` so folder `note_count` stays stale (`WF-08`). |
| **Wiki-Links** | `Editor:415-423`, `markdown.ts:32-36`, `appState:144-158` | `markdown.ts:35` sets `data-note-title`, while `Editor.svelte:418` reads `data-wiki-title`, breaking aliased links `[[Title|Alias]]`; `openNoteByTitle` searches only filtered `this.notes`, creating duplicate notes when target lives in another view (`WF-19`). |

### 3.2 Folder & Tag Workflow Matrix

| Workflow | Location | Verified Defects / Gaps |
|---|---|---|
| **Folder Create** | `Sidebar:113-126, 370-409`; `folders.rs:41-68` | `onblur` auto-creates even on outside click; `Cancel` button is `onmousedown`-only (`AUD-09`). `folders` table has no `UNIQUE(name)` and Rust joins `name` directly to `vault_path` with zero path-traversal/invalid-char sanitization (`WF-08`). |
| **Folder Rename** | `Sidebar:158-171, 427-440`; `folders.rs:71-114` | Fails silently (`finally` clears edit state); misses `appState.loadNotes()` so card folder pills stay stale; Rust ignores `fs::rename` errors (`let _ =`) causing DB/disk desync (`WF-08`, `WF-16`). |
| **Folder Delete** | `Sidebar:173-193`; `folders.rs:117-161` | Deleting the **active folder** skips `loadFolders()` (deleted folder stays in Sidebar!) and `selectFolder(null)` leaves `selectedSmartFolder = null` (no active sidebar pill); deleting any folder skips `loadNotes()`; Rust `fs::remove_dir_all(vault_path.join(&fname))` can wipe another same-named folder's `.md` files (`WF-08`). |
| **Tag Create** | `Sidebar:128-156, 493-555`; `tags.rs:39-71` | `Add`/`Cancel`/swatches are `onmousedown`-only (`AUD-09`); `safeInvoke` swallows Rust errors (`WF-01`). |
| **Tag Apply / Sync** | `notes.rs:31-46, 143-158, 314-331` | Tags are derived from `#tag` words in `.md` content on save; `extract_tags` is case-sensitive (`#Work` creates a duplicate `'Work'` alongside `'work'`) while UI checks are case-insensitive (`WF-08`). |
| **Tag Rename / Color** | `Sidebar:200-220, 645-662`; `tags.rs:83-145` | `update_tag` updates SQLite only — `#oldtag` remains in `.md` files & `notes_fts`, so next `save_note` resurrects the old tag! Menu swatch click lacks `try/catch`; `safeInvoke` swallows `update_tag` errors (`WF-01`, `WF-08`, `WF-09`). |
| **Tag Delete** | `Sidebar:91-97, 222-230, 788-843`; `tags.rs:74-80` | Deletes SQLite rows only — `#tag` text stays in `.md` files and resurrects on next save (`WF-08`); no `isDeletingTag` lock, no error UI, `"1 notes"` grammar bug (`WF-09`). |
| **Folder/Tag Active State & Search** | `Sidebar:58-61, 412, 558`; `appState:343-357, 391-412` | Selecting a folder/tag/smart-folder does not clear `searchQuery` or `searchInput`, trapping user in search; `isSearching` never resets to `false` (`WF-10`). |

---

## 4. `ConfirmModal` & `ExportModal` Workflows (`B4`)

### 4.1 `ConfirmModal` Queueing, Cleanup, Focus & Copy ([ConfirmModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ConfirmModal.svelte), [appState.svelte.ts:763-830](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L763-L830))

- **Queueing (`confirmQueue`):** FIFO queue resolves promises cleanly (`CONF-08` passes), **but** `ConfirmModal.svelte:9-22` `$effect` only observes `appState.confirmModalOpen`. When `resolveConfirm()` pops item #2 from `confirmQueue`, `confirmModalOpen` remains `true`, so `$effect` **does not re-run** and dialog #2 never focuses `Cancel`/`Confirm` (`WF-11`). Also the `setTimeout(..., 50)` has no cleanup function.
- **Stale `confirmOptions` cleanup:** `resolveConfirm()` clears `this.confirmOptions = null` and `this.confirmResolve = null` before shifting the queue (`:809-810`). However, `isConfirmSubmitting` resets synchronously inside `resolveConfirm()` (`:824, :828`) before callers' async work runs (`WF-DR-04`).
- **Focus restoration:** `resolveConfirm()` runs `setTimeout(() => invoker.focus(), 50)` unconditionally (`:812-818`), **even when `confirmQueue.length > 0`**, pulling focus out of queued dialog #2 back to the background! It also ignores `invoker.isConnected` (lost after card deletion) and `NoteList:444` closes the context menu before calling `confirm()`.
- **Destructive confirmation copy:** `ConfirmModal:127` always displays `"This action cannot be undone."` when `destructive === true`, duplicating the `"This cannot be undone."` suffix passed by `NoteList:157, 272, 445`. `aria-describedby="confirm-dialog-desc"` omits `opts.detail` and the warning banner.

### 4.2 `ExportModal` Workflow ([ExportModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ExportModal.svelte), [notes.rs:694-712](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L694-L712))

| Check | Current Implementation | Status |
|---|---|---|
| **Failure handling** | No `try/catch` in `downloadFile`, `exportAsMarkdown`, `exportAsText`, `exportAsHtml`, or `handlePrint`; `exportNote` IPC is unused dead code (`WF-12`). | **Fail (`WF-12`)** |
| **Invalid path / filename** | Raw `${tab.title \|\| 'Note'}.ext` passed to `a.download` without stripping `<>:"/\|?*` (`WF-12`). | **Fail (`WF-12`)** |
| **Permissions & file exists** | Client `<a download>` + immediate `URL.revokeObjectURL(url)` (`:22`) + `onClose()` (`:23`) gives zero feedback on WebView2 write failure or overwrite (`WF-12`, `WF-HYP-01`). | **Fail (`WF-12`)** |
| **User cancellation** | Cannot detect Save As / Print dialog cancellation; no misreported error currently *only* because there is no native dialog, **but** adding Tauri `dialog.save()` later MUST treat `null` strictly as silent cancellation, NOT an error (`WF-12`, `WF-DR-02`). | **Gap / Guardrail** |
| **HTML escaping** | `ExportModal.svelte:53` (`<title>${tab.title \|\| 'Note'}</title>`) and `notes.rs:707` inject **unescaped** `tab.title` (and `notes.rs:707` unescaped `note.content`). Embedded `.assets/images/` are unresolved in `.html` export (`WF-12`). | **Fail (`WF-12`)** |
| **Empty / missing `activeTab`** | `Ctrl+P` and `Ctrl+Shift+S` (`+page.svelte:104-106,125-127`) open `ExportModal` when `!activeTab`; option buttons remain enabled (`.md`/`.txt`/`.html` no-op silently; `Print` prints empty shell!) (`WF-12`). | **Fail (`WF-12`)** |
| **Loading indicator** | None (`isExporting` absent) (`WF-12`). | **Fail (`WF-12`)** |

---

## 5. Password/Lock & `FindReplace` Workflows (`B5`)

### 5.1 Password / Lock Workflow ([PasswordModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte), [notes.rs:473-559](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L473-L559))

- **Critical Privacy / Session Leak (`WF-13`):**
  1. Locking an open note (`handleLockSubmit`, `PasswordModal.svelte:31-35`) leaves its tab open on screen with decrypted `tab.content`, while `notes.rs:482` encrypts only the stale on-disk file and caches the password in `unlocked_keys`.
  2. Even worse, `appState.persistSession()` (`appState.svelte.ts:682-699`) writes `tabs` — including plaintext `content` — into `.notebox/session.json`. On restart, `appState.init()` (`:177`) restores `savedSession.tabs` directly into `Editor` **without checking `note.locked`**, bypassing the password lock completely! Any subsequent edit on that restored tab fails in Rust (`notes.rs:293`: `"Cannot save locked note without unlocking"`) and is silently masked as `"Saved"` by `safeInvoke` (`WF-01`).
- **Secondary Reliability Gaps (`WF-13`, `WF-14`):** `handleUnlockSubmit` omits `scheduleSessionSave()` and uses collision-prone `'tab-' + Date.now()`; `handleRemoveLockSubmit` discards dirty tab edits without warning (`PasswordModal.svelte:94-99`); no `<form onsubmit>`, no Show/Hide password toggle, raw `e?.toString()` error strings without `role="alert"`, Cancel stays enabled during `isSubmitting`, no loading text on submit button, empty note title renders `""`, and no window `Escape` / `Tab` trap / autofocus / `X` `aria-label` (`AUD-07`, `AUD-08`).

### 5.2 `FindReplace` Workflow ([FindReplace.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/FindReplace.svelte), [Editor.svelte:120-186](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L120-L186))

- **Data-Loss Focus Bug (`WF-15`):** `Editor.findText()` (`:157`) calls `editor.chain().focus().setTextSelection(...)`. Pressing `Enter` in the Find input highlights the match **and steals focus into ProseMirror**. Pressing `Enter` a second time to advance to the next match **deletes the selected text and inserts a newline into the note**!
- **Reliability & UX Gaps (`WF-15`):** `matchCount` and `currentMatchIndex` (`FindReplace.svelte:7-8`) are never updated or displayed; zero `"No matches"` feedback; `Replace` / `Replace All` are enabled when `findQuery === ''`; `getMatches()` (`Editor.svelte:124-136`) scans per-text-node, missing phrases spanning inline marks (`hello **world**`); `Ctrl+F` fails to re-focus Find input when bar is already open; `Escape` works only inside the two `<input>`s (`:71, :97`) without restoring editor focus; `w-32 md:w-48` wraps to 3 rows inside `320px` editor panels (`AUD-22`).

---

## 6. Rust IPC & SQLite Error Propagation & Migration Safety (`B6`)

### 6.1 Migration & Schema Safety Verification ([db/mod.rs](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/db/mod.rs), [schema.rs](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/db/schema.rs), [models/session.rs](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/models/session.rs))

- **No unsafe migrations needed or present:**
  - Table creation uses `CREATE TABLE IF NOT EXISTS` (`folders`, `notes`, `tags`, `note_tags`, `smart_folders`, `notes_fts`).
  - Legacy DB/session copies (`.noteflow`, `.vellum`) run only when target `.notebox/notebox.db` or `session.json` does not exist (`db/mod.rs:31-51`).
  - Incremental column migration `ALTER TABLE notes ADD COLUMN has_checklist BOOLEAN DEFAULT 0` (`db/mod.rs:78`) is safely idempotent.
  - `SessionState` (`models/session.rs:18-47`) uses `#[serde(default = ...)]` on optional/added fields (confirmed backward-compatible by `backend_tests.rs:168-220`); any future `density` field must follow the same `#[serde(default)]` pattern with **zero SQLite schema migration required**.
- **Startup Side-Effect Defects Found:**
  - `sync_checklist_flags()` (`db/mod.rs:114-154`) queries `WHERE is_trash = 0` without `AND locked = 0`, resetting `has_checklist = 0` on locked notes whose ciphertext doesn't match `- [ ]` (`WF-16`).
  - `purge_old_trash()` (`db/mod.rs:93`) compares RFC3339 `Local::now()` strings against SQLite UTC `datetime('now', '-30 days')` (`WF-HYP-02`).

### 6.2 How Rust/SQLite Errors Reach (or Fail to Reach) the UI

1. **Inside Rust (`WF-16`):** While primary SQL calls return `Result<T, String>`, `read_note` (`notes.rs:215, 222`) and `lock_note` (`notes.rs:482`) swallow `fs::read_to_string` failures via `.unwrap_or_default()`; `move_note`, `rename_folder`, `delete_folder`, `empty_trash`, `create_note`, `save_note`, `delete_note` ignore filesystem/FTS/SQL errors via `let _ =`; and `notes.rs:660` / mutex `.lock().unwrap()` can panic.
2. **At `ipc.ts` (`WF-01`):** `safeInvoke` swallows rejected Promises on 17 methods and returns mock `fallback` objects.
3. **At `appState` / Components (`WF-02`):** Almost every remaining `catch` logs to `console.error`/`console.warn` with zero user-facing alert or toast. Only `PasswordModal` displays caught errors to the user (as raw `e?.toString()` strings).

---

## 7. Undo & Recovery Feasibility Assessment (`B7`)

### 7.1 Scope Evaluated

- **Candidate A — Soft-Delete (`Move to Trash`, `deleteNote(noteId, false)`):** Moves note to `Recently Deleted` (`is_trash = 1`).
- **Candidate B — Hard Destructive Actions (`deleteNote(noteId, true)`, `emptyTrash()`, `deleteFolder()`, `deleteTag()`):** Permanently deletes `.md` files, directories, or database/FTS/tag-relation rows.

### 7.2 Seven-Criteria Feasibility Matrix (Soft-Delete Undo)

| # | Criterion | Assessment for Soft-Delete (`Move to Trash`) |
|---|---|---|
| 1 | **Captured state** | Capture `{ noteId, title, wasOpenInTab, tabSnapshot?: { tabId, index, wasActive, isDirty, title, content, cursor_line, cursor_ch, scroll_top } }` before invoking `deleteNote(noteId, false)`. Because `deleteNote` currently discards dirty tab edits (`WF-06`), either flush `saveNote` prior to trashing OR capture `tabSnapshot` so Undo restores unsaved edits too. |
| 2 | **Restorable scope** | **Strictly limited** to reverting `is_trash: 1 -> 0` via existing `noteService.restoreNote(noteId)` (`notes.rs:389-420`) and reopening the closed tab if `wasOpenInTab === true`. Must **not** cover permanent delete, `emptyTrash`, folder delete, or tag delete. |
| 3 | **Duration** | Ephemeral toast TTL of **6–8 seconds** (with pause-on-hover/focus recommended for WCAG 2.2.1). After expiry, the note remains safely recoverable from `Recently Deleted` for 30 days (`db/mod.rs:93`), so toast expiry never causes data loss. |
| 4 | **Invalidation** | Dismiss/invalidate the toast for `noteId` immediately if: (a) user clicks `Undo` (one-shot, guarded against double-click), (b) user triggers `deleteNote(noteId, true)` or `emptyTrash()`, (c) user manually clicks `Restore` on `noteId` in `Recently Deleted`, or (d) app closes/reloads (in-memory toast only). |
| 5 | **Concurrent edits** | If user switches views (`All Notes` -> Folder/Trash) or opens/edits Note B before clicking `Undo` on Note A: `restoreNote(noteId)` restores Note A in SQLite without touching Note B's editor/buffer. Reopening Note A's tab should restore it to `appState.tabs` without clobbering Note B's `is_dirty` state or pending `autoSaveTimer`. Multiple rapid soft-deletes stack independent per-`noteId` Undo toasts. If Note A's folder was deleted before Undo, Rust `restore_note` (`notes.rs:404-415`) already falls back safely to `folder_id = NULL`. |
| 6 | **Persistence restore** | `restore_note` updates SQLite `is_trash = 0`; the `.md` file, `notes_fts`, `note_tags`, `pinned`, and `locked` fields are untouched by soft-delete. *(Minor caveat: `restore_note` sets `updated_at = Local::now()`; acceptable for Phase 4, or optionally preserve prior `updated_at`.)* If `tabSnapshot.isDirty` was captured, restore dirty flag & trigger save. |
| 7 | **Undo failure handling** | Prerequisite: remove `safeInvoke` fallback swallowing (`WF-01`). If `restoreNote(noteId)` rejects (e.g., DB locked, note missing), dismiss the Undo toast, surface a `role="alert"` error toast (`"Could not restore '<title>': <reason>"`), and run `loadNotes()` + `loadFolders()` + `loadTags()` to resync UI with disk/DB reality. |

### 7.3 Feasibility & Safety Recommendation (`Implement` vs `Defer`)

- **IMPLEMENT in Phase 4: Toast Undo for Soft-Delete (`Move to Trash`) ONLY.**  
  **Rationale:** `is_trash` is already non-destructive, `.md` files stay untouched on disk, and `restore_note` (including orphaned-folder fallback) is already implemented and tested in Rust. Implementing a bounded `6–8s` Undo toast with the invalidation rules above is **high-value, low-risk, and cleanly reversible**, provided `WF-01` (`safeInvoke` error propagation) and `WF-06` (flush/capture dirty tab before close) land alongside it.
- **DEFER (Do NOT implement Undo) for Permanent Delete, Empty Trash, Folder Delete, and Tag Delete.**  
  **Rationale:** `delete_note(..., true)` and `empty_trash` immediately unlink `.md` files (`fs::remove_file`) and delete `notes` + `notes_fts` + `note_tags` rows; `delete_folder` moves files and calls `fs::remove_dir_all`. Safe Undo for those operations would require a transactional staging/shadow-vault store and image-asset refcounting — high complexity and high corruption risk. Keep them gated behind hardened `ConfirmModal` (`confirmPermanentDelete`, `confirmTagDelete`, `WF-11`).

---

## 8. Complete Findings Catalog

### 8.1 Verified Defects (`WF-01` .. `WF-20` — All 11 Required Fields Included)

---

#### `WF-01` — `safeInvoke()` Swallows Production Tauri Errors and Returns Mock Data (`Critical`)
1. **Finding ID:** `WF-01` *(Verified Defect)*
2. **Description:** `safeInvoke()` in `src/lib/services/ipc.ts` catches rejected Tauri `invoke()` calls and returns the optional `fallback` mock argument whenever `fallback !== undefined`, masking real Rust/SQLite/filesystem failures in production across 17 service methods.
3. **Reproduction steps:**
   1. Run native Tauri build (`isTauri === true`).
   2. Cause any Rust command with a fallback (e.g., `save_note` on a read-only file, `update_tag` with a duplicate name, or `read_note` on a missing row) to return `Err(...)`.
   3. Observe UI response.
4. **Expected behavior:** When `isTauri === true`, `safeInvoke()` must rethrow the Rust error so callers (`appState`, `Sidebar`, `Editor`) handle the failure and notify the user; `fallback` mock fixtures must only be used when `!isTauri` (pure browser preview/unit test).
5. **Actual behavior:** `safeInvoke` logs `console.warn` and returns `fallback` (`mockNotes[0]`, empty `NoteDetail`, fake `Tag`, `[]`, `''`, or `'C:\\Users\\[LOCAL_USER]\\Documents\\Notebox'`). `saveActiveNote()` clears `tab.is_dirty = false` and displays `"Saved"` even though `save_note` failed; `updateTag`'s `catch` block in `Sidebar.svelte:217` is unreachable.
6. **Affected component:** IPC Service Layer (`ipc.ts`) and all consumers (`appState`, `Sidebar`, `Editor`, `SettingsModal`).
7. **Relevant source location:** [ipc.ts:15-26](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/services/ipc.ts#L15-L26) and fallback calls at `:113, 135, 145, 199, 225-230, 241, 245, 251, 265, 284, 298, 304, 319, 340, 346, 350, 354, 360, 368`.
8. **Severity:** **Critical**
9. **User impact:** Silent data loss (false `"Saved"` badge after failed disk/DB write), phantom mock notes/tags replacing vault data, broken images inserted silently, and unreachable modal error banners.
10. **Proposed minimal correction:** Remove the `if (fallback !== undefined) return fallback;` branch inside `if (isTauri)` in `safeInvoke()` so every Tauri error always rejects; keep `fallback` solely for the `!isTauri` branch, and remove hardcoded `C:\Users\[LOCAL_USER]\Documents\Notebox` fallback (`:368`).
11. **Regression tests required:** Vitest unit test mocking `isTauri = true` and a rejecting `@tauri-apps/api/core` `invoke` asserting `saveNote`, `readNote`, `createNote`, `updateTag`, `searchNotes`, and `getVaultPath` reject instead of returning fallback objects.

---

#### `WF-02` — Zero Global Feedback / Toast Surface & 30+ Silent `catch` Blocks (`High`)
1. **Finding ID:** `WF-02` *(Verified Defect — maps to `AUD-13`)*
2. **Description:** The application has no global toast/alert notification host, and 30+ `catch` blocks across `appState.svelte.ts`, `Sidebar.svelte`, `Editor.svelte`, `TitleBar.svelte`, `SettingsModal.svelte`, and `+page.svelte` log only to `console.error`/`console.warn` or empty catches.
3. **Reproduction steps:**
   1. Trigger an IPC or browser API failure in `deleteNote`, `restoreNote`, `emptyTrash`, `pinNote`, `createFolder`, `renameFolder`, `deleteFolder`, `deleteTag`, `pasteImage`, or `copyVaultPath`.
   2. Observe the main workspace UI.
4. **Expected behavior:** Failures surface a visible, accessible non-blocking toast (`role="alert"`) or inline error banner explaining what failed; key successes (export, restore, soft-delete Undo) provide brief `role="status"` confirmation.
5. **Actual behavior:** All 30+ error paths fail silently (`console.error` only), `Sidebar` tag deletion stays stuck open with no message, `handleRenameFolder` closes its input pretending success, and `copyVaultPath` ignores clipboard errors.
6. **Affected component:** `appState.svelte.ts`, `+page.svelte`, `Sidebar.svelte`, `Editor.svelte`, `TitleBar.svelte`, `SettingsModal.svelte`.
7. **Relevant source location:** [appState.svelte.ts:154-156,294-340,409-411,456-458,577-580,601-671,702-704](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L577-L580); [Sidebar.svelte:123-191,227-229,650-654](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte#L123-L191); [Editor.svelte:200-202,395-397,516](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L200-L202); [SettingsModal.svelte:92-99](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L92-L99); [TitleBar.svelte:24-50](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TitleBar.svelte#L24-L50).
8. **Severity:** **High**
9. **User impact:** Users cannot distinguish failed saves, deletes, restores, or folder/tag operations from succeeded ones, risking silent data loss.
10. **Proposed minimal correction:** Add `toasts` queue + `pushToast`/`dismissToast` to `appState`, mount `ToastHost.svelte` (`bottom-12 right-4`, `role="status"`/`role="alert"`) in `+page.svelte`, and wire every IPC/clipboard/window `catch` block to `pushToast({ type: 'error', ... })`.
11. **Regression tests required:** Vitest store tests verifying rejected IPC calls push an error toast onto `appState.toasts` without unhandled rejections, plus component test checking `ToastHost` renders `role="alert"` and auto/manual dismissal.

---

#### `WF-03` — False `'Saved'` Status When `convertScratchToNote()` Fails & Empty `'Scratchpad'` Saved on `Ctrl+S` (`High`)
1. **Finding ID:** `WF-03` *(Verified Defect)*
2. **Description:** `saveActiveNote()` marks `this.saveStatus = 'saved'` unconditionally after `await this.convertScratchToNote()`, even when `convertScratchToNote()` caught and swallowed an IPC error. Separately, pressing `Ctrl+S` on an empty `'Scratchpad'` tab creates a persisted empty note because `'Scratchpad' !== 'Untitled'`.
3. **Reproduction steps:**
   1. Open a scratch tab (`Scratchpad`) or type content into a scratch tab.
   2. Cause `noteService.createNote` to reject, then trigger `Ctrl+S` or wait 500ms for auto-save; inspect `StatusBar`.
   3. Separately, press `Ctrl+S` on a newly spawned empty `'Scratchpad'` tab.
4. **Expected behavior:** (a) On `createNote` failure, `saveStatus` must reflect error/dirty (never `'saved'`); (b) an untouched empty `'Scratchpad'` tab must not be persisted into the vault on `Ctrl+S`.
5. **Actual behavior:** (a) `convertScratchToNote()` logs to console and returns normally, so `saveActiveNote()` sets `this.saveStatus = 'saved'` while `tab.note_id` remains `null` and `tab.is_dirty` remains `true`; (b) empty `'Scratchpad'` passes `tab.title !== 'Untitled'` at `:570` and creates an empty note in SQLite.
6. **Affected component:** `AppStore` (`appState.svelte.ts`).
7. **Relevant source location:** [appState.svelte.ts:249,415-430,472,570-576,585-604](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L570-L604).
8. **Severity:** **High**
9. **User impact:** Users see a green `✓ Saved` indicator for an unpersisted scratch note that actually failed to save, or accidentally clutter their vault with blank `"Scratchpad"` files.
10. **Proposed minimal correction:** Make `convertScratchToNote()` rethrow (or return `boolean`) so `saveActiveNote()` enters its error path and sets `saveStatus = 'dirty'`/`'error'` + error toast; update `:570` guard to exclude default `'Scratchpad'` when `tab.content.trim().length === 0`.
11. **Regression tests required:** Vitest tests verifying: (1) rejected `createNote` during `saveActiveNote()` on a scratch tab does NOT set `saveStatus = 'saved'` and emits error feedback; (2) `saveActiveNote()` on an untouched empty `'Scratchpad'` does not invoke `createNote`.

---

#### `WF-04` — Debounced Auto-Save Saves Wrong/Active Tab After Tab Switch & Global `saveStatus` Misleads (`High`)
1. **Finding ID:** `WF-04` *(Verified Defect)*
2. **Description:** `updateActiveNoteTitle()` and `updateTabContent()` schedule a debounced `this.saveActiveNote()` with no `tabId` parameter. Switching tabs before the 400–500ms timer fires causes `saveActiveNote()` to inspect the newly active tab instead of the edited tab. Additionally, `saveStatus` is a global scalar rather than per-tab, and `saveActiveNote()` ignores `updated.title` returned by `saveNote`.
3. **Reproduction steps:**
   1. Open Note A and Note B in two tabs.
   2. Edit Note A, then immediately click Note B within 400ms.
   3. Observe `StatusBar` and wait 1 second; inspect Note A's `is_dirty` and SQLite/disk content.
4. **Expected behavior:** Debounced auto-save flushes or targets the edited `tabId` (and `StatusBar` reflects the active tab's state, or pending edits are flushed on tab switch); `tab.title` syncs with `updated.title`.
5. **Actual behavior:** `saveActiveNote()` checks `this.activeTab` (Note B, `is_dirty === false`), returns early at `:558`, leaves Note A unsaved (`is_dirty === true`), and leaves `StatusBar` displaying `"Unsaved"` for clean Note B.
6. **Affected component:** `AppStore` (`appState.svelte.ts`), `StatusBar.svelte`.
7. **Relevant source location:** [appState.svelte.ts:101,499-521,523-554,556-583](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L499-L583).
8. **Severity:** **High**
9. **User impact:** Rapid editing across tabs silently leaves edits unsaved on disk until manual save or revisit, and shows inaccurate `"Unsaved"`/`"Saved"` status.
10. **Proposed minimal correction:** Parameterize `saveTab(tabId: string)` (or flush dirty tab before switching in `setActiveTab`/`closeTab`), derive displayed `StatusBar` dirty state from `activeTab?.is_dirty`, and assign `tab.title = updated.title` after `saveNote`.
11. **Regression tests required:** Vitest test editing Tab A, switching to clean Tab B before debounce elapses, advancing fake timers, and asserting `noteService.saveNote` is called with Tab A's `note_id` and content.

---

#### `WF-05` — Active-Tab Metadata & Toolbar Controls Disappear / Falsify Date in Trash or Filtered Views (`High`)
1. **Finding ID:** `WF-05` *(Verified Defect — maps to `AUD-16` & `AUD-34`)*
2. **Description:** `Toolbar.svelte` and `Editor.svelte` look up the open tab's note inside `appState.notes` (which `loadNotes()` overwrites with only the currently selected sidebar filter). Creating a note while in Trash/filtered view or switching sidebar views drops the active tab's note from `appState.notes`.
3. **Reproduction steps:**
   1. Open an existing note edited on an earlier date (e.g., Nov 26).
   2. Click `Recently Deleted` (or any Folder/Tag excluding that note) in `Sidebar`, OR click `New Note` while viewing `Recently Deleted`.
   3. Inspect `Toolbar` right utility buttons and `Editor` metadata line.
4. **Expected behavior:** `Pin Note`, `Lock Note`, real edited date, and real folder name (or omitted/Uncategorized when `folder_name` is null) persist accurately regardless of active sidebar filter.
5. **Actual behavior:** `Pin Note` and `Lock Note` buttons vanish from `Toolbar`, `Editor` metadata falsely displays today's date (`new Date().toISOString()`) and `'Personal'` (`note?.folder_name || 'Personal'`).
6. **Affected component:** `AppStore`, `Toolbar.svelte`, `Editor.svelte`.
7. **Relevant source location:** [appState.svelte.ts:331-341](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L331-L341); [Toolbar.svelte:84-88,334-357](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte#L84-L88); [Editor.svelte:521-533](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L521-L533).
8. **Severity:** **High**
9. **User impact:** Core note actions (`Pin`, `Lock`) disappear mid-session and the editor displays falsified dates and folder ownership.
10. **Proposed minimal correction:** Maintain `openNoteRecords: Record<string, NoteSummary>` in `appState` updated on open, create, save, pin, lock, restore, folder rename/delete, and cleared on permanent delete; point `Toolbar` and `Editor` lookups to `openNoteRecords` and never fall back to `new Date()` or `'Personal'`.
11. **Regression tests required:** Vitest + component tests verifying switching to `trash` preserves `activeNote` metadata (`updated_at`, `pinned`, `locked`, `folder_name`) for open tabs and omits `'Personal'` when `folder_name` is `null`.

---

#### `WF-06` — `emptyTrash()` Leaves Orphan Tabs Open & `deleteNote(false)` Discards Dirty Edits (`High`)
1. **Finding ID:** `WF-06` *(Verified Defect)*
2. **Description:** `emptyTrash()` permanently deletes all trashed notes without closing matching open tabs in `appState.tabs`, while `deleteNote(noteId, false)` closes matching open tabs without flushing or cancelling pending `autoSaveTimer`.
3. **Reproduction steps:**
   1. Open a trashed note in a tab (possible via `WF-07`), then click `Delete All` in `Recently Deleted`.
   2. Separately, edit an active note and immediately click `Move to Trash` before the 500ms auto-save completes.
4. **Expected behavior:** `emptyTrash()` closes all tabs whose `note_id` belonged to trashed notes; soft-deleting an open dirty tab cancels its pending timer and flushes/preserves edits (or captures snapshot for Undo) before closing the tab.
5. **Actual behavior:** After `emptyTrash()`, the deleted note's tab stays open and subsequent saves fail with `"Note not found"` (masked by `safeInvoke`). After `deleteNote(noteId, false)`, pending edits are silently lost and `autoSaveTimer` later fires on whichever tab becomes active.
6. **Affected component:** `AppStore` (`appState.svelte.ts`).
7. **Relevant source location:** [appState.svelte.ts:617-631,644-653](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L617-L653).
8. **Severity:** **High**
9. **User impact:** Orphaned ghost tabs fail to save after trash purge; unsaved edits made right before soft-delete are lost instead of preserved in Trash.
10. **Proposed minimal correction:** In `emptyTrash()`, capture trashed `note_id`s (or close any tab whose `openNoteRecords[t.note_id]?.is_trash` is true) and purge `openNoteRecords`. In `deleteNote(noteId, false)`, clear `autoSaveTimer` and flush dirty `tab` via `saveNote` (or capture snapshot) before `closeTab`.
11. **Regression tests required:** Vitest tests verifying `emptyTrash()` closes open tabs for purged notes and `deleteNote(id, false)` flushes dirty tab content before trashing.

---

#### `WF-07` — Trashed Notes Open in Editable Mode & Auto-Save While in Trash (`Medium`)
1. **Finding ID:** `WF-07` *(Verified Defect)*
2. **Description:** Clicking a note in `Recently Deleted` opens it in `Editor` with `editor.setEditable(true)` and triggers normal auto-save writes against a trashed record without any read-only protection or trashed banner.
3. **Reproduction steps:**
   1. Navigate to `Recently Deleted` in `Sidebar`.
   2. Click any trashed note card.
   3. Type into the title or body in `Editor`.
4. **Expected behavior:** Trashed notes should either open read-only with a `"This note is in Recently Deleted — Restore"` banner, or block editing until restored.
5. **Actual behavior:** `handleNoteClick()` calls `openNoteInTab(note.id)` and `Editor` allows full editing and auto-saves changes onto the trashed note.
6. **Affected component:** `NoteList.svelte`, `Editor.svelte`.
7. **Relevant source location:** [NoteList.svelte:89-97](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte#L89-L97); [Editor.svelte:355](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L355).
8. **Severity:** **Medium**
9. **User impact:** Users can unintentionally edit notes slated for 30-day auto-purge without realizing the note is still in Trash.
10. **Proposed minimal correction:** Set `editor.setEditable(!isTrashed)` and disable title editing when `openNoteRecords[tab.note_id]?.is_trash` is true, showing a compact banner with a `Restore Note` action.
11. **Regression tests required:** Component/store test confirming trashed notes open non-editable with a Restore action and become editable immediately after `restoreNote()`.

---

#### `WF-08` — Folder Delete/Rename State Desync, Same-Name Folder Disk Wipe Risk & Tag-in-Markdown Resurrection (`High`)
1. **Finding ID:** `WF-08` *(Verified Defect)*
2. **Description:** Multiple Folder and Tag CRUD state/persistence defects cause UI list desync, potential file loss across duplicate folder names, and tag resurrection on note save:
   - Deleting the **currently selected folder** in `Sidebar.svelte:184-185` omits `await appState.loadFolders()` (leaving the deleted folder in Sidebar!), doesn't `await` `selectFolder(null)`, and leaves `selectedSmartFolder = null` (no active sidebar highlight!).
   - Renaming or deleting any folder omits `appState.loadNotes()`; `duplicateNote` omits `appState.loadFolders()`.
   - `folders` table has no `UNIQUE(name)` and `create_folder`/`rename_folder` allow duplicate names & path characters; `delete_folder` executes `fs::remove_dir_all(vault_path.join(&fname))`, deleting on-disk files of any other folder sharing that name!
   - `update_tag` and `delete_tag` update SQLite `tags`/`note_tags` only, leaving `#oldtag` inside `.md` files and `notes_fts`; next `save_note` re-extracts `#oldtag` from markdown and resurrects the old/deleted tag. `extract_tags` is case-sensitive (`#Work` != `work`).
3. **Reproduction steps:**
   1. Select a folder in Sidebar and delete it -> deleted folder stays in Sidebar and `All Notes` is unhighlighted.
   2. Create two folders named `"Work"`, put a note in folder #2, delete folder #1 -> `fs::remove_dir_all(vault/Work)` deletes folder #2's `.md` file on disk.
   3. Rename or delete a tag `#todo` that appears in a note body, then edit & save that note -> `#todo` reappears in Sidebar Tags.
4. **Expected behavior:** Active folder delete refreshes folders, awaits `selectSmartFolder('all')`, and reloads notes; folder names are unique/sanitized and `delete_folder` never removes files belonging to another folder; tag rename/delete syncs `#tag` tokens (or separates manual vs inline tags cleanly) and `extract_tags` matches tags case-insensitively.
5. **Actual behavior:** Deleted folder lingers in Sidebar, note cards show stale folder badges, duplicate folder names collide on disk, and renamed/deleted tags resurrect on note save.
6. **Affected component:** `Sidebar.svelte`, `appState.svelte.ts`, `folders.rs`, `tags.rs`, `notes.rs`, `schema.rs`.
7. **Relevant source location:** [Sidebar.svelte:158-193](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte#L158-L193); [appState.svelte.ts:343-349,664-672](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L664-L672); [folders.rs:41-161](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/folders.rs#L117-L161); [tags.rs:74-145](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/tags.rs#L74-L145); [notes.rs:31-46,314-331](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L314-L331).
8. **Severity:** **High**
9. **User impact:** Potential deletion of unrelated `.md` files when duplicate folder names exist, stale folder counts/badges, broken sidebar active state, and deleted/renamed tags coming back unexpectedly.
10. **Proposed minimal correction:**
    - In `Sidebar.svelte`: on active folder delete, `await appState.selectSmartFolder('all')`, `await appState.loadFolders()`, and `await appState.loadNotes()`; reload notes on folder rename/delete; reload folders in `duplicateNote()`.
    - In Rust `folders.rs`: enforce case-insensitive duplicate-name check + filename sanitization (`..`, `/`, `\`, `<>:"|?*`), and only remove empty dir (`fs::remove_dir`, not `remove_dir_all`) if no other folder shares the path.
    - In Rust `notes.rs` / `tags.rs`: match existing tags case-insensitively in `save_note`/`create_note`, and either rewrite `#tag` tokens + FTS in affected notes on `update_tag`/`delete_tag` (reloading open tabs) or maintain explicit `note_tags` separately from inline extraction.
11. **Regression tests required:** Rust `backend_tests.rs` tests for duplicate/invalid folder names, non-destructive `delete_folder`, case-insensitive tag sync, and tag rename/delete persistence across `save_note`; frontend test for active folder deletion updating `folders` and `selectedSmartFolder`.

---

#### `WF-09` — Sidebar Tag Menu Unhandled Color-Update Promise, Missing `isDeletingTag` Guard & Keyboard/Blur Bugs (`Medium`)
1. **Finding ID:** `WF-09` *(Verified Defect — maps to `AUD-09` & `AUD-47`)*
2. **Description:** Tag deletion lacks an `isDeletingTag` in-flight guard, inline error UI, and singular `"1 note"` grammar; tag menu color swatch click (`Sidebar.svelte:650-654`) awaits `appState.updateTag` with no `try/catch`; inline New Folder `onblur` creates folders on outside click, and inline Tag/Folder controls only listen to `onmousedown`.
3. **Reproduction steps:**
   1. Double-click `Delete Tag` rapidly (or fail `delete_tag` IPC) -> fires duplicate deletes / dialog freezes with console-only error.
   2. Click a tag color swatch when `updateTag` rejects -> unhandled promise rejection.
   3. Focus New Tag `Add` or swatches via `Tab` and press `Enter`/`Space` -> no action.
4. **Expected behavior:** Single-flight `isDeletingTag` lock + `role="alert"` error banner + singular `"1 note"` grammar; `try/catch` + toast on swatch update; `onclick` handlers with `onmousedown={(e) => e.preventDefault()}` solely for blur suppression.
5. **Actual behavior:** Double-click sends duplicate IPC calls; failures are silent; `"from 1 notes"` renders; keyboard users cannot create tags inline.
6. **Affected component:** `Sidebar.svelte`.
7. **Relevant source location:** [Sidebar.svelte:222-230,385-406,512-553,645-662,818,833-839](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte#L222-L230).
8. **Severity:** **Medium**
9. **User impact:** Keyboard block on tag creation, confusing stuck delete dialog on failure, and unhandled async rejections.
10. **Proposed minimal correction:** Add `isDeletingTag`, inline `deleteTagError` (`role="alert"`), and singular pluralization; wrap tag-menu `updateTag` in `try/catch` + toast; move inline button actions from `onmousedown` to `onclick`.
11. **Regression tests required:** Component tests verifying keyboard `Enter`/`Space` on inline tag swatches/`Add`/`Cancel`, `isDeletingTag` disable state during pending delete, and singular `"1 note"` copy.

---

#### `WF-10` — Search Lifecycle Stuck `isSearching`, Stale Async Race & Persistent Query Trap (`Medium`)
1. **Finding ID:** `WF-10` *(Verified Defect — maps to `AUD-21`)*
2. **Description:** `executeSearch()` sets `isSearching = true` without `finally` or a monotonic request ID; selecting a Sidebar folder/smart-folder/tag fails to clear `appState.searchQuery` or `Sidebar.svelte`'s local `searchInput`; empty states lack `Clear Search` and show wrong copy.
3. **Reproduction steps:**
   1. Type `"nonexistent"` in `#sidebar-search-input`.
   2. Click `All Notes` or `Personal` in `Sidebar`.
   3. Observe `NoteList` header and empty state.
4. **Expected behavior:** `isSearching` always resets in `finally`, stale responses are discarded, clicking any sidebar view clears search, and Empty Search offers a `Clear Search` CTA.
5. **Actual behavior:** `isSearching` stays `true` permanently; `NoteList` remains stuck on `Search: "nonexistent"` (`0 notes`) with no active sidebar item and only a `New Note` CTA.
6. **Affected component:** `appState.svelte.ts`, `Sidebar.svelte`, `NoteList.svelte`.
7. **Relevant source location:** [appState.svelte.ts:343-357,391-412](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L399-L412); [Sidebar.svelte:23,99-111](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte#L99-L111); [NoteList.svelte:210-231](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte#L210-L231).
8. **Severity:** **Medium**
9. **User impact:** Users appear trapped in an empty search list even after clicking folders in the sidebar.
10. **Proposed minimal correction:** Add monotonic `searchRequestId` + `finally { this.isSearching = false }` in `executeSearch()`, clear `searchQuery`/`searchResults` in `selectFolder`/`selectTag`/`selectSmartFolder`, bind `Sidebar` input directly to `appState.searchQuery`, and add `Clear Search` CTA in `NoteList`.
11. **Regression tests required:** Vitest tests for `isSearching` reset on resolve/reject, out-of-order search resolution ignoring stale results, and `selectFolder` clearing `searchQuery`.

---

#### `WF-11` — `ConfirmModal` Queued Focus Theft, Detached Invoker & Duplicate Destructive Copy (`Medium`)
1. **Finding ID:** `WF-11` *(Verified Defect — maps to `AUD-19`, `AUD-30`, `AUD-38`)*
2. **Description:** `ConfirmModal`'s `$effect` tracks only `confirmModalOpen` (failing to focus queued dialog #2 and leaking its `50ms` timeout), `resolveConfirm` restores focus to dialog #1's invoker even when `confirmQueue.length > 0` without checking `isConnected`, `NoteList` closes its context menu before calling `confirm()`, `aria-describedby` excludes detail/warning text, and permanent-delete prompts duplicate `"This cannot be undone."`.
3. **Reproduction steps:**
   1. Enqueue two `appState.confirm(...)` prompts and confirm #1 -> focus jumps to background invoker instead of #2's safe button.
   2. Trigger permanent delete from Trash card or context menu and cancel/confirm -> focus drops to `document.body`; dialog reads `"This cannot be undone."` twice.
4. **Expected behavior:** Each queued dialog focuses its safe button on display; invoker focus restores only when queue empties and `invoker.isConnected` (otherwise falling back to next card/CTA); warning copy appears once and is included in `aria-describedby`.
5. **Actual behavior:** Queued dialog #2 receives no focus and loses focus after 50ms; deleted-card invoker drops focus; duplicated warning copy.
6. **Affected component:** `ConfirmModal.svelte`, `appState.svelte.ts`, `NoteList.svelte`.
7. **Relevant source location:** [ConfirmModal.svelte:9-22,83,124-129](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ConfirmModal.svelte#L9-L22); [appState.svelte.ts:792-830](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L804-L830); [NoteList.svelte:157,272,444-445](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte#L441-L448).
8. **Severity:** **Medium**
9. **User impact:** Keyboard focus is lost or stolen during queued/destructive confirmations and screen readers miss `detail` + warning context.
10. **Proposed minimal correction:** Track `appState.confirmOptions` in `$effect` with `clearTimeout` cleanup; restore focus in `resolveConfirm` only when `confirmQueue.length === 0`, checking `invoker?.isConnected` with fallback to `.notelist-card-item` / list container; pass card element before `closeContextMenu()`; deduplicate `"This cannot be undone."` and point `aria-describedby` to the message+detail+warning wrapper.
11. **Regression tests required:** Vitest/DOM tests for queued focus transition, detached invoker fallback, and non-duplicated destructive copy.

---

#### `WF-12` — `ExportModal` Unescaped HTML `<title>`, Unsanitized Filename, Silent Failure & Missing `!activeTab` Guard (`High`)
1. **Finding ID:** `WF-12` *(Verified Defect — maps to `AUD-08`, `AUD-37`)*
2. **Description:** `ExportModal.svelte` interpolates unescaped `tab.title` into `<title>`, passes unsanitized `tab.title` as filename, revokes Blob URL synchronously after `a.click()` with zero error/success/loading feedback, leaves buttons active when `!appState.activeTab` (including `window.print()` on empty shell via `Ctrl+P`/`Ctrl+Shift+S`), and lacks dialog `Escape`/trap/`X` `aria-label`. Unused Rust `export_note` (`notes.rs:707`) also fails to HTML-escape `title` and `content`.
3. **Reproduction steps:**
   1. Set note title to `Q1 / Q2 </title><script>alert(1)</script>`, export as HTML -> unescaped `<script>` emitted in `<title>`, illegal filename chars `/<>` in download name.
   2. Close all tabs or trigger `Ctrl+P` / `Ctrl+Shift+S` when `!activeTab` -> `ExportModal` opens with `"Note"`, `.md`/`.txt`/`.html` buttons do nothing silently, and `Print` prints the app shell.
4. **Expected behavior:** Escape HTML in `<title>`; sanitize filename characters; disable export options (and prevent modal open) when `!activeTab`; wrap export in `try/catch` + `isExporting` lock + status/error toast; defer `URL.revokeObjectURL`; harden dialog `Escape`/trap/labels.
5. **Actual behavior:** Unescaped HTML `<title>`, unsanitized filename, silent no-ops/unverified downloads, broken window `Escape`, and unused `noteService` import.
6. **Affected component:** `ExportModal.svelte`, `+page.svelte`, `notes.rs`.
7. **Relevant source location:** [ExportModal.svelte:3,13-75,80-108,113-159](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ExportModal.svelte#L13-L75); [+page.svelte:104-106,125-127](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte#L104-L106); [notes.rs:694-712](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L694-L712).
8. **Severity:** **High**
9. **User impact:** HTML injection in exported `.html` files, broken/invalid filenames on Windows, silent export failures, and confusing no-op UI when no note is open.
10. **Proposed minimal correction:** HTML-escape `tab.title` via shared `escapeHtml`; sanitize Windows filename chars; guard `Ctrl+P`/`Ctrl+Shift+S` & disable buttons when `!appState.activeTab`; add `isExporting` + `try/catch` + toast + delayed `URL.revokeObjectURL`; remove unused `noteService` import (and escape/remove unused `export_note` in Rust); apply shared dialog action. *(If native `dialog.save()` is added later, treat `null` strictly as user cancellation, never error.)*
11. **Regression tests required:** Unit test for `escapeHtml` on `<title>` & filename sanitization; component test verifying disabled state when `!activeTab`, loading lock, error toast on failure, and `Escape` dismissal.

---

#### `WF-13` — Password/Lock Security & Session Leak: Open Tab Exposed on Lock and Decrypted Content Persisted in `session.json` (`High`)
1. **Finding ID:** `WF-13` *(Verified Defect — extends `AUD-07`)*
2. **Description:** (1) Locking an open note leaves its decrypted tab open on screen, while Rust `lock_note` encrypts stale disk text (ignoring dirty tab edits) and keeps the password in `unlocked_keys`. (2) `persistSession()` writes `tabs` with **plaintext `content`** to `.notebox/session.json`. On restart, `appState.init()` restores `savedSession.tabs` directly into `Editor` without checking `note.locked`, exposing locked note content without a password prompt — and subsequent saves fail in Rust (`"Cannot save locked note without unlocking"`) while `safeInvoke` falsely reports `"Saved"`.
3. **Reproduction steps:**
   1. Unlock a locked note (or lock an open note) so it remains in `appState.tabs`.
   2. Wait 1s for `persistSession()` to write `.notebox/session.json`, then restart Notebox.
   3. Observe `Editor` on startup (and try editing/saving).
4. **Expected behavior:** Locking an open note flushes/warns dirty edits and closes/redacts its open tab (and clears `unlocked_keys` unless explicitly unlocked); `session.json` must **never** store plaintext `content` for `note_id`-backed locked notes (or `init()` must strip/close locked tabs until unlocked via `PasswordModal`).
5. **Actual behavior:** Plaintext decrypted content of locked notes is written to `session.json` and displayed immediately upon app restart without authentication.
6. **Affected component:** `PasswordModal.svelte`, `appState.svelte.ts`, `Editor.svelte`, `notes.rs`, `session.rs`.
7. **Relevant source location:** [PasswordModal.svelte:18-107](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte#L18-L107); [appState.svelte.ts:175-180,681-705](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L681-L705); [notes.rs:286-294,473-496](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L473-L496).
8. **Severity:** **High**
9. **User impact:** Encryption password protection is bypassed both immediately after locking an open note and across restarts via `session.json`.
10. **Proposed minimal correction:**
    - In `handleLockSubmit()`: flush dirty tab edits before `lockNote()`, close/redact any matching `appState.tabs` entry, and remove `id` from Rust `unlocked_keys` on `lock_note` (so the user must unlock intentionally to view again).
    - In `persistSession()`: redact `content: ''` for any tab whose `note_id` is locked (only scratch tabs `note_id === null` need inline content persistence, and persisted unlocked notes can be re-read via `read_note` on startup!).
    - In `init()`: verify restored `tabs` against `notes` / `read_note`; close or lock-gate any `locked` tab instead of rendering cached `session.json` content.
    - Also call `scheduleSessionSave()` in `handleUnlockSubmit` and warn/flush before overwriting dirty tab in `handleRemoveLockSubmit`.
11. **Regression tests required:** Vitest tests verifying `handleLockSubmit()` closes/redacts matching open tab and `persistSession()` strips content for locked notes; Rust test confirming `lock_note` does not leave key in `unlocked_keys` (or requires `unlock_note` before `read_note` returns plaintext).

---

#### `WF-14` — `PasswordModal` Form Ergonomics, Raw Rust Errors & Disabled-Control Gaps (`Medium`)
1. **Finding ID:** `WF-14` *(Verified Defect — maps to `AUD-07`, `AUD-08`, `AUD-30`)*
2. **Description:** `PasswordModal.svelte` prints raw `e?.toString()` Rust errors without `role="alert"`/`aria-invalid`, omits `<form>` and Show/Hide toggle, leaves `Cancel` enabled during `isSubmitting` with no loading label, renders `""` for empty note titles, and lacks window `Escape`, `Tab` trap, autofocus, and `X` `aria-label`.
3. **Reproduction steps:**
   1. Open `PasswordModal` by clicking a locked note or via context menu.
   2. Submit wrong password -> raw string shown without alert role; press `Escape` after mouse open -> does not close; tab around -> focus escapes modal.
4. **Expected behavior:** `<form onsubmit>`, password visibility toggle, user-friendly error mapping with `role="alert"` & `aria-invalid`, disabled `Cancel` + `"Locking..."`/`"Unlocking..."` loading label, `'Untitled Note'` fallback, and full dialog focus/Escape/label hardening.
5. **Actual behavior:** Raw exceptions, no visibility toggle, Escape/focus trap broken, Cancel clickable while submitting.
6. **Affected component:** `PasswordModal.svelte`.
7. **Relevant source location:** [PasswordModal.svelte:18-107,112-246](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte#L112-L246).
8. **Severity:** **Medium**
9. **User impact:** Confusing technical error messages, accessibility failure for mouse-opened modal dismissal, and no password visibility verification.
10. **Proposed minimal correction:** Wrap fields in `<form onsubmit>`, add Show/Hide toggle, map backend errors to friendly text (`role="alert"` + `aria-invalid`), disable both `Cancel` & `Submit` with loading text during `isSubmitting`, add `|| 'Untitled Note'`, and attach shared dialog action.
11. **Regression tests required:** Component tests verifying `<form>` submit, `role="alert"` error display, disabled Cancel/Submit while pending, and `Escape`/focus-trap behavior.

---

#### `WF-15` — `FindReplace` Focus Theft Deletes Matched Text on Second `Enter`, Plus Unwired Match Counts (`High`)
1. **Finding ID:** `WF-15` *(Verified Defect — maps to `AUD-22`)*
2. **Description:** `Editor.findText()` calls `editor.chain().focus().setTextSelection(...)`, stealing focus out of the Find input into ProseMirror with the matched text selected. Pressing `Enter` again to step to the next match replaces the selected text in the note with a newline! Meanwhile `matchCount`/`currentMatchIndex` are dead variables, `Replace`/`Replace All` stay enabled on empty queries, `getMatches()` misses cross-mark matches, `Escape` works only inside inputs, and `w-32 md:w-48` wraps to 3 rows at `320px`.
3. **Reproduction steps:**
   1. Open `Find & Replace` (`Ctrl+H`), type a word present twice in the note.
   2. Press `Enter` twice in the Find input.
   3. Observe the note body.
4. **Expected behavior:** Pressing `Enter` repeatedly steps through matches (`"1 of 2" -> "2 of 2"`) while keeping focus inside the Find input (`document.activeElement === findInput`), highlighting matches via non-destructive ProseMirror decorations.
5. **Actual behavior:** First `Enter` steals focus to ProseMirror with match 1 selected; second `Enter` overwrites match 1 with a newline! Match count UI is absent.
6. **Affected component:** `FindReplace.svelte`, `Editor.svelte`, `+page.svelte`.
7. **Relevant source location:** [FindReplace.svelte:7-8,22-44,62-129](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/FindReplace.svelte#L62-L129); [Editor.svelte:120-186](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L140-L159); [+page.svelte:107-112](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte#L107-L112).
8. **Severity:** **High**
9. **User impact:** **Data corruption** when pressing `Enter` twice to step through search matches, plus zero visibility into match counts/empty results.
10. **Proposed minimal correction:** Remove `.focus()` from `findText()` (highlight matches via ProseMirror decoration plugin and scroll match into view), add `e.preventDefault()` on Find `Enter`, return `{ total, current }` to render `"X of Y"` / `"No matches"`, disable `Replace`/`Replace All` when `!findQuery`, handle `Escape` at bar level with editor focus restoration, focus Find input on `Ctrl+F`, and use flex-grow inputs (`flex-1 min-w-[100px]`).
11. **Regression tests required:** Component/editor tests verifying `document.activeElement === findInput` across 3 `Enter` presses, zero document mutation on `Enter`, `"1 of N"`/`"No matches"` updates, and disabled `Replace` on empty query.

---

#### `WF-16` — Rust Backend Ignores File/SQLite Errors (`let _ =` / `.unwrap_or_default()`) & Corrupts Locked Checklist Flags (`High`)
1. **Finding ID:** `WF-16` *(Verified Defect)*
2. **Description:** Multiple Rust Tauri commands suppress `std::fs` and `rusqlite` errors with `let _ =` or `.unwrap_or_default()` while returning `Ok(...)`, causing silent empty reads, encrypted empty files, DB-to-disk path desync, and false `empty_trash` counts. Additionally, startup `sync_checklist_flags()` scans locked encrypted notes and clears `has_checklist = 0`.
3. **Reproduction steps:**
   1. Delete or lock permissions on a note's `.md` file on disk and invoke `read_note` or `lock_note`.
   2. Or cause `fs::rename` to fail during `move_note` / `rename_folder` / `delete_folder`.
   3. Or restart app with a locked note that originally contained a checklist.
4. **Expected behavior:** File read/write/rename errors propagate as `Err(String)` without mutating SQLite or encrypting empty strings; `sync_checklist_flags()` skips `locked = 1` notes; FTS/tag failures are logged or propagated cleanly; mutex/query `.unwrap()` calls return `Err` instead of panicking.
5. **Actual behavior:** `read_note` returns `Ok` with `content: ""`; `lock_note` encrypts `""`; `move_note`/`rename_folder`/`delete_folder` update DB paths even when `fs::rename` failed; `empty_trash` increments `count` on failed deletes; `sync_checklist_flags()` resets `has_checklist = 0` on locked notes.
6. **Affected component:** Rust backend (`notes.rs`, `folders.rs`, `tags.rs`, `session.rs`, `db/mod.rs`).
7. **Relevant source location:** [notes.rs:114,145,153-156,215,222,316-331,376,378,413,441,451,482,654-667,683-685](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L215-L223); [folders.rs:57,82,84,103,143,145,152](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/folders.rs#L78-L152); [tags.rs:76](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/tags.rs#L76); [db/mod.rs:114-154](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/db/mod.rs#L114-L154).
8. **Severity:** **High**
9. **User impact:** Silent file loss/overwrite when `.md` files are temporarily inaccessible, orphaned/broken file paths after folder/note moves, and locked checklist notes disappearing from `Checklists`.
10. **Proposed minimal correction:** Propagate `fs::read_to_string`, `fs::create_dir_all`, `fs::rename`, `fs::remove_file`, and `UPDATE` errors via `.map_err(|e| e.to_string())?` (performing FS rename before committing DB path updates inside a transaction); exclude `locked = 1` in `sync_checklist_flags()`; replace `.unwrap()` in `get_notes:660` and mutex locks with `.map_err(...)`.
11. **Regression tests required:** Rust `backend_tests.rs` tests verifying: (1) `read_note` & `lock_note` return `Err` when `.md` file is missing; (2) `sync_checklist_flags()` preserves `has_checklist = 1` on locked notes; (3) `move_note` does not update DB `file_path` if disk rename fails.

---

#### `WF-17` — Inert Settings Controls, Startup View Race, Hardcoded `[LOCAL_USER]` Path & Inaccurate Status Badges (`High`)
1. **Finding ID:** `WF-17` *(Verified Defect — maps to `AUD-06`, `AUD-23`, `AUD-41`)*
2. **Description:** `SettingsModal`'s `Interface density` is unwired local `$state`; `Editor` `fontSize` is injected statically once at mount and overridden by `app.css:931` (`15px`); `appState.init()` loads notes before restoring `startup_view` filters; Storage shows hardcoded `C:\Users\[LOCAL_USER]\Documents\Notebox`, `Connected & Verified`, and filtered `appState.notes.length`; General claims `Active (400ms)` (vs `500ms` content / `1000ms` session); `applyTheme('light')` resolves to `'midnight'` under dark OS.
3. **Reproduction steps:**
   1. Set `Default Startup View` to `Pinned Notes` and reload -> Sidebar highlights `Pinned`, NoteList shows `All Notes`.
   2. Change `Interface density` or `Editor Font Size` -> live workspace/TipTap doesn't respond.
   3. Open `Storage` while viewing an empty folder -> `Total Notes` displays `0`.
4. **Expected behavior:** `init()` reloads notes after restoring `startup_view`; `density` & `fontSize` drive reactive CSS variables (`data-density`, `--editor-font-size`) and persist; Storage displays `appState.allCount`, real `dbConnected` state, and empty/`Not configured` fallback; General displays accurate debounce timing; `'light'` resolves to `'lavender'`.
5. **Actual behavior:** Startup view race, inert density, non-reactive font size, hardcoded developer path and status badges, wrong note count.
6. **Affected component:** `appState.svelte.ts`, `SettingsModal.svelte`, `Editor.svelte`, `ipc.ts`, `app.css`.
7. **Relevant source location:** [appState.svelte.ts:170,189-239,259-264](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L170-L264); [SettingsModal.svelte:24,296,374-402,424-446,515,556,562](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L515-L563); [Editor.svelte:313](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L313); [app.css:931](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css#L931).
8. **Severity:** **High**
9. **User impact:** Multiple visible preferences fail to work as labeled, and Storage/General cards report misleading diagnostics and developer paths.
10. **Proposed minimal correction:** Re-call `await this.loadNotes()` in `init()` after restoring filters; wire `data-density` + `#[serde(default)]` `density` in `SessionState`; bind `--editor-font-size` reactively; fix `[LOCAL_USER]` fallbacks, `allCount`, `dbConnected`, debounce badge, and `'light'` resolution.
11. **Regression tests required:** Vitest tests for `init()` with `startup_view: 'pinned'`, `setTheme('light')` under mocked dark `matchMedia`, `0` `"[LOCAL_USER]"` strings in `src/`, and reactive `density`/`fontSize` updates.

---

#### `WF-18` — Async `loadTabContent()` & `openNoteInTab()` Race Conditions (`Medium`)
1. **Finding ID:** `WF-18` *(Verified Defect)*
2. **Description:** `Editor.loadTabContent(tabId, content)` performs async `await imageService.getImageData()` calls before writing `editor.commands.setContent(...)` and uses a global `300ms` `setTimeout(() => isInternalUpdate = false, 300)` without checking whether `appState.activeTab?.id === tabId`. Meanwhile, `openNoteInTab(noteId)` has no in-flight dedup guard before `readNote` resolves.
3. **Reproduction steps:**
   1. Quickly switch from Tab A (containing `.assets/images/...` references) to Tab B.
   2. Or double-click a note card rapidly before `readNote()` finishes.
4. **Expected behavior:** Stale `loadTabContent` runs must abort if `activeTabId !== tabId`; `openNoteInTab` must coalesce concurrent opens for the same `noteId`.
5. **Actual behavior:** Tab A's resolved image load can overwrite Tab B's ProseMirror editor content; rapid clicks can push duplicate tabs for one `note_id`.
6. **Affected component:** `Editor.svelte`, `AppStore` (`appState.svelte.ts`).
7. **Relevant source location:** [Editor.svelte:54,350-405](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L350-L405); [appState.svelte.ts:432-459](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L432-L459).
8. **Severity:** **Medium**
9. **User impact:** Wrong note content can flash or overwrite an active tab during fast navigation, or duplicate tabs can open for one note.
10. **Proposed minimal correction:** Track a monotonic `loadSeq` in `Editor.svelte` and bail before `setContent` / `isInternalUpdate` reset if `seq !== currentLoadSeq || appState.activeTab?.id !== tabId`; track `openingNoteIds: Set<string>` in `appState.openNoteInTab`.
11. **Regression tests required:** Unit/component tests simulating slow `getImageData` across tab switch and concurrent `openNoteInTab(sameId)` calls.

---

#### `WF-19` — Wiki-Link Attribute Mismatch (`data-wiki-title` vs `data-note-title`) & Filtered Duplicate Creation (`Medium`)
1. **Finding ID:** `WF-19` *(Verified Defect)*
2. **Description:** `markdown.ts` renders wiki-links with `data-note-title="..."`, whereas `Editor.handleEditorClick` reads `data-wiki-title`. Additionally, `openNoteByTitle()` searches only `this.notes` (the currently filtered view), so clicking a link to a note outside the active folder/tag creates a duplicate note instead of opening the existing one.
3. **Reproduction steps:**
   1. Write an aliased wiki-link `[[Existing Note|Display Alias]]` or click `[[Note In Work Folder]]` while viewing `Personal` folder.
4. **Expected behavior:** `Editor` reads `data-note-title` (opening `"Existing Note"`), and `openNoteByTitle` checks all non-trashed notes before creating a new note.
5. **Actual behavior:** Aliased link opens/creates a note titled `"Display Alias"`; filtered view creates a duplicate note even when the target exists in another folder.
6. **Affected component:** `Editor.svelte`, `markdown.ts`, `appState.svelte.ts`.
7. **Relevant source location:** [markdown.ts:35](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/markdown.ts#L35); [Editor.svelte:418](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte#L418); [appState.svelte.ts:144-158](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L144-L158).
8. **Severity:** **Medium**
9. **User impact:** Broken aliased wiki-links and unexpected duplicate notes when navigating between folders.
10. **Proposed minimal correction:** Read `wikiTarget.getAttribute('data-note-title') || wikiTarget.getAttribute('data-wiki-title') || wikiTarget.textContent` in `Editor.svelte:418`; query `noteService.getNotes(null, null, 'all')` inside `openNoteByTitle` before creating a new note.
11. **Regression tests required:** Unit test for `openNoteByTitle` matching notes outside active folder filter and resolving `data-note-title` aliases.

---

#### `WF-20` — Global Shortcuts Execute Behind Open Modals & Splitter Listeners Leak on Unmount (`Medium`)
1. **Finding ID:** `WF-20` *(Verified Defect — maps to `AUD-11` & `AUD-32`)*
2. **Description:** `+page.svelte`'s `handleKeydown` runs without checking whether any modal is open, allowing `Ctrl+K`, `Ctrl+W`, `Ctrl+N`, `Ctrl+P`, `Ctrl+Shift+S` to mutate background state behind modals. Also `onMount` cleanup does not detach active `mousemove`/`mouseup` splitter listeners on unmount, and `onMouseMoveSplitter` uses stale hardcoded `10px` gutters.
3. **Reproduction steps:**
   1. Open `SettingsModal`, `ConfirmModal`, `PasswordModal`, or `ExportModal`.
   2. Press `Ctrl+W`, `Ctrl+N`, `Ctrl+K`, or `Ctrl+P`.
4. **Expected behavior:** Global app shortcuts (other than native text editing inside modal inputs and modal `Escape`/`Tab`) are blocked while `appState.hasOpenModal` is true; splitter drag cleans up on destroy and reads DOM gutters/widths.
5. **Actual behavior:** `Ctrl+W` closes tabs behind open dialogs, `Ctrl+K` moves focus to hidden sidebar search, and `Ctrl+P` stacks `ExportModal` over active dialogs.
6. **Affected component:** `+page.svelte`, `appState.svelte.ts`.
7. **Relevant source location:** [+page.svelte:25-68,70-166,174-182](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte#L70-L166).
8. **Severity:** **Medium**
9. **User impact:** Accidental tab closure, note creation, modal stacking, and focus loss behind open dialogs.
10. **Proposed minimal correction:** Expose `hasOpenModal` (covering all 6 modal states) and guard `handleKeydown` with `if (appState.hasOpenModal) return;`; remove active drag listeners in `onMount` cleanup and compute DOM gutters/rendered sidebar width dynamically.
11. **Regression tests required:** Component/integration tests confirming `Ctrl+W`, `Ctrl+N`, `Ctrl+K`, `Ctrl+P` perform zero mutations when each modal is open.

---

### 8.2 Design Recommendations (`WF-DR-01` .. `WF-DR-04`)

| ID | Classification | Component & Location | Recommendation |
|---|---|---|---|
| **`WF-DR-01`** | Design Recommendation | [crypto.rs:8-24](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/crypto.rs#L8-L24), [notes.rs:493](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L493) | Password hashing and key derivation currently use static salts (`"noteflow-salt-"`, `"noteflow-key-salt-"`) with single-pass SHA-256, and `unlocked_keys` retains session keys indefinitely until app exit. Recommend migrating to Argon2id/PBKDF2 with per-note salt (versioned payload header for backward compatibility) and clearing `unlocked_keys` when a note is re-locked or its tab is closed. |
| **`WF-DR-02`** | Design Recommendation | [ExportModal.svelte:13-75](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ExportModal.svelte#L13-L75), [SettingsModal.svelte:688-706](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte#L688-L706) | Replace client-side `<a download>` in `ExportModal` with Tauri native `dialog.save()` + Rust `fs::write` (requiring `tauri-plugin-dialog` capability) so permission errors, overwrites, and user cancellation (`null` path — must NOT trigger an error!) are handled deterministically; inline `.assets/images/` data URLs in exported `.html`; wire `SettingsModal` external links via `@tauri-apps/plugin-opener` `openUrl()`. |
| **`WF-DR-03`** | Design Recommendation | [FindReplace.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/FindReplace.svelte), [+page.svelte:107-112](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte#L107-L112) | Differentiate `Ctrl+F` (compact Find-only row) vs `Ctrl+H` (Find + Replace row), add Case-Sensitive toggle, and add a confirmation or match-count summary on `Replace All` for large notes. |
| **`WF-DR-04`** | Design Recommendation | [appState.svelte.ts:804-830](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts#L804-L830) | `isConfirmSubmitting` currently resets synchronously in `resolveConfirm()` before async destructive IPC (`emptyTrash`, `deleteFolder`) finishes. Consider supporting optional async `onConfirm` or caller-managed loading state on destructive buttons (`emptyTrash`, `deleteFolder`). |

### 8.3 Hypotheses (`WF-HYP-01` .. `WF-HYP-02`)

| ID | Classification | Component & Location | Hypothesis & Verification Method |
|---|---|---|---|
| **`WF-HYP-01`** | Hypothesis | [ExportModal.svelte:13-24](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ExportModal.svelte#L13-L24) | Synchronous `URL.revokeObjectURL(url)` immediately after `a.click()` may race with Windows WebView2's asynchronous download pipeline on larger notes or non-ASCII filenames, causing intermittent empty/failed downloads without JS exceptions. **Verify** in native `notebox.exe` with large notes and special-character titles (`AUD-57`). |
| **`WF-HYP-02`** | Hypothesis | [db/mod.rs:93](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/db/mod.rs#L93), [notes.rs:381](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src-tauri/src/commands/notes.rs#L381) | `purge_old_trash()` compares `updated_at` (stored via `Local::now().to_rfc3339()`, e.g., `2026-12-07T09:53:00+08:00`) against SQLite UTC `datetime('now', '-30 days')` (`'YYYY-MM-DD HH:MM:SS'`). Unnormalized local offset and `'T'` vs `' '` lexical comparison can shift the 30-day expiry window. **Verify** via unit test in `backend_tests.rs` across timezone offsets and day boundaries. |

### 8.4 Unverified States (`WF-UV-01` .. `WF-UV-02`)

| ID | Classification | Scope | Unverified Runtime Details |
|---|---|---|---|
| **`WF-UV-01`** | Unverified State | Live Native IPC Failure, Slow-IPC & Print/Download Dialogs | Under read-only baseline audit rules, forced SQLite/disk errors (read-only vault permissions, missing `.md` file, corrupted `session.json`, `empty_trash` failure), `window.print()` cancellation, and WebView2 `<a download>` Save As cancellation/overwrite outcomes were verified by source inspection only and remain untested in live `notebox.exe` (`AUD-58`). |
| **`WF-UV-02`** | Unverified State | Legacy Vault Migration & Live `Empty Recently Deleted` | `Database::new()` legacy `.noteflow`/`.vellum` migration paths (`db/mod.rs:31-51`) and destructive `emptyTrash` flows were verified against unit tests (`backend_tests.rs`) rather than the user's live vault to protect user notes. |
