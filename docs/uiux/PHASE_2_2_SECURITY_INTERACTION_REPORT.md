# Notebox Phase 2.2 — Editor Security & Interaction Integrity Report

**Repository:** `RetsardCo/Notebox` (`noteflow`)
**Branch:** `feature/ui-refined-package`
**Baseline Commit:** `792cc59fa2d552a63834f45fe9b05d93acaa8292` (Phase 2 Release, with uncommitted Phase 2.1 work preserved intact)
**Release State:** Unstaged & Uncommitted (`0` staged files, `0` commits, `0` pushes; live vault `C:\Users\[LOCAL_USER]\Documents\Notebox` untouched; `0` running `notebox.exe`).

---

## 1. Executive Summary

Both post-Phase-2.1 defects were reproduced live in isolated `%TEMP%` disposable vaults against the pre-fix native release binary, diagnosed to their exact root causes, fixed across frontend and Rust backend layers, hardened through an independent adversarial audit (eliminating a ProseMirror `Ctrl+Z` cross-tab undo leak, a Svelte 5 `effect_update_depth_exceeded` reactive cycle, a `removeNoteLock` dirty-edit / transient-lock race, and high `line-height` / blurred-selection hit-testing gaps), and verified with automated suites (`263/263` Vitest, `28/28` Cargo, `0` `svelte-check` errors/warnings, clean `vite build`, clean `git diff --check`), live native WebView2 verification (with `0` runtime exceptions), and full Alt+F4 close-lifecycle regression probes (`A`–`D`):

- **ISSUE P2.2-01 (Critical Security — Locked Note Authentication Bypass Through Existing Tabs):** Confirmed as a **real authentication bypass combined with indefinite frontend/backend plaintext & key caching**. Fixed with strict tab-activation authentication gates, immediate plaintext scrubbing & key revocation (`relock_note`) on tab switch / tab close / soft-delete, deduplicated unlock prompts & IPCs, monotonic version race guards, locked-tab visual lock indicators, and Editor/Export defense-in-depth guards.
- **ISSUE P2.2-02 (High Usability — Editor Whitespace Click Clears Text Selection):** Confirmed as a **two-part defect**: (1) `Editor.svelte`'s `handleEditorClick` explicitly called `editor.chain().focus('end').run()` on any click in `.editor-content-container` outer padding (also wiping drag-selections released in padding), and (2) Chromium/ProseMirror native `mousedown` inside `.ProseMirror`'s full-height trailing region (`min-height: 100%`) and line whitespace collapsed selections onto the document end. Fixed via a dedicated capture-phase pointer hit classifier (`src/lib/utils/editorSelection.ts`) + removal of `focus('end')` in `handleEditorClick`.

---

## 2. Root-Cause Analysis (Stage 0 Findings)

### 2.1 ISSUE P2.2-01 — Locked Note Authentication Bypass Through Existing Tabs

**Classification:** Genuine authentication bypass + stale frontend plaintext cache + unrevoked backend decryption key.

**Pre-Fix Live Native Reproduction (`%TEMP%\notebox-phase21-target\release\notebox.exe`):**
- Locked note `"Secret Roadmap"` (`TOP SECRET LAUNCH CODE 9942`) was unlocked once, then the user switched away to `"Welcome to Notebox"`.
- Clicking `"Secret Roadmap"` in **All Notes** opened `PasswordModal` (`modalAfterListClick2: true`).
- Dismissing the modal and clicking `"Secret Roadmap"`'s **already-open tab** in `TabBar` **did NOT open `PasswordModal`** (`modalAfterTabClick: false`) and immediately rendered **`exposedPlaintextViaTab: "TOP SECRET LAUNCH CODE 9942"`**.

**Precise Code Mechanisms:**
1. **Unchecked tab activation (`src/lib/stores/appState.svelte.ts` `setActiveTab`, `nextTab`, `prevTab`, `removeTabsByIds`):** `setActiveTab(tabId)` switched `this.activeTabId = tabId` with zero check against `locked` or authentication state. `TabBar.svelte` click/keyboard navigation, `Ctrl+Tab`, and adjacent tab close fallback (`removeTabsByIds`) all routed directly into unguarded activation.
2. **Indefinite plaintext & decryption-key retention:**
   - Rust `unlock_note_core` (`src-tauri/src/commands/notes.rs`) cached `(id, password)` in `AppState.unlocked_keys` until app exit, permanent delete, `lock_note`, or `remove_note_lock` — never revoking on tab switch, tab close, or soft-delete.
   - Frontend `openUnlockedNoteTab` stored plaintext in `tab.content` AND cached `NoteDetail` (with `.content`) in `openNoteRecords[noteId]`, and never scrubbed either when leaving the tab.
3. **Weak prefix-based lock checks:** `openNoteInTab` and `Editor.svelte` only treated a tab as locked when `content.startsWith('[LOCKED NOTE]')`, so cached plaintext or redacted empty `""` tabs bypassed both the password prompt and `Editor.svelte` read-only guards.
4. **Cache & race gaps:** `closeTabsForLockedNote` spread `...existing` onto `openNoteRecords[noteId]` (preserving `.content` if `NoteDetail`), `lockNote` relied on a 1,000 ms debounced session save, an in-flight `read_note` racing with `lockNote` could reopen a pre-lock tab, `deleteNote` copied locked `tab.content` into `lastSoftDeletedNote.tabSnapshot`, and Rust `export_note_core` returned `Ok("[LOCKED NOTE]...")` instead of rejecting unauthenticated locked notes.

### 2.2 ISSUE P2.2-02 — Editor Whitespace Click Clears Text Selection

**Classification:** Explicit `focus('end')` click trap on outer container + unguarded `mousedown` in `.ProseMirror` empty whitespace regions.

**Pre-Fix Live Native Reproduction (`%TEMP%\notebox-phase21-target\release\notebox.exe`):**
- Starting with `"Alpha"` selected on Line 1 of a 3-paragraph note:
  - **Left whitespace click** (`pmRect.left - 20`, inside `.editor-content-container`'s `40px` left padding): `selectedText: ""`, `isCollapsed: true`, caret jumped to **`"Gamma final paragraph"`, offset `21` (`Ln 3, Col 22`)**.
  - **Below final paragraph click** (`lastRect.bottom + 80`, inside `.ProseMirror`'s stretched `min-height: 100%` area): `selectedText: ""`, `isCollapsed: true`, caret moved to **`"Gamma final paragraph"`, offset `4` (`Ln 3, Col 5`)**.

**Precise Code Mechanisms:**
1. **`Editor.svelte` `handleEditorClick`:** Executed `editor.chain().focus('end').run()` whenever `e.clientY >= editorRect.top && !target.closest('.ProseMirror')`. Because `.editor-content-container` has `padding: 28px 40px 48px`, any click in the `40px` left/right padding or `48px` bottom padding — AND any drag-selection started inside `.ProseMirror` and released in that padding (whose trailing `click` event targets the lowest common ancestor `.editor-content-container`) — cleared the selection and forced the caret to document end.
2. **`.ProseMirror` full-height empty area + native `mousedown`:** Because `.ProseMirror` has `flex: 1 1 auto; min-height: 100%`, clicks below `lastElementChild.getBoundingClientRect().bottom` or in horizontal whitespace outside rendered text line boxes still landed on `.ProseMirror`, causing Chromium/ProseMirror `mousedown` to collapse the DOM selection and map the point onto the final block.

---

## 3. Fix Design & Phase 2.2 Modified Files

### 3.1 Phase 2.2 Changes (Isolated on Top of Phase 2.1)

| File | Issue | Substance of Change |
|---|---|---|
| [notes.rs](../../src-tauri/src/commands/notes.rs) | P2.2-01 | Added `relock_note_core` & `#[tauri::command] pub fn relock_note` to immediately revoke a note's session key from `unlocked_keys`; revoked `unlocked_keys` on soft-delete in `delete_note_core`; enforced direct `unlocked_keys.contains_key(&id)` checks in `export_note_core` and `duplicate_note_core` (replacing fragile `"[LOCKED NOTE]"` prefix checks). Existing AES-256-GCM / SHA-256 crypto untouched. |
| [lib.rs](../../src-tauri/src/lib.rs) | P2.2-01 | Registered `commands::notes::relock_note` in `tauri::generate_handler!`. |
| [ipc.ts](../../src/lib/services/ipc.ts) | P2.2-01 | Added `noteService.relockNote(id)` IPC wrapper. |
| [appState.svelte.ts](../../src/lib/stores/appState.svelte.ts) | P2.2-01 | Added reactive `unlockedNoteIds`, `inFlightUnlocks` deduplication, `pendingRelocks` serialization, `lockedNoteVersions` race guard, `isNoteLocked` / `isNoteAuthenticated` / `isTabLocked` / `isTabLockedAndUnauthenticated`, `requestUnlockForNote`, and `relockNoteSession`. Hardened `setActiveTab`, `openNoteInTab`, `openUnlockedNoteTab`, `flushOutgoingTab`, `closeTab`, `removeTabsByIds` (`findSafeNextActiveTabId`), `lockNote` (immediate `persistSession()`), `unlockNote`, `removeNoteLock` (flushes dirty edits first and clears `locked` before revoking auth to avoid transient lock flash), `deleteNote`, `getNoteRecord` (includes `trashNotesSnapshot`), `syncOpenNoteRecordsFromLists`, `upsertNoteRecord` (strips plaintext/preview for locked notes), `updateTabContent`, `updateActiveNoteTitle`, and `init`. |
| [TabBar.svelte](../../src/lib/components/layout/TabBar.svelte) | P2.2-01 | Rendered `<Lock />` icon and `data-locked` attribute on locked tabs; preserved exact `title={tab.title \|\| 'Untitled'}` contract; prevented `ArrowLeft`/`ArrowRight` `requestAnimationFrame` focus steal when `PasswordModal` opens. |
| [NoteList.svelte](../../src/lib/components/layout/NoteList.svelte) | P2.2-01 | Routed locked-note clicks through deduplicated `appState.requestUnlockForNote(note)`. |
| [PasswordModal.svelte](../../src/lib/components/modals/PasswordModal.svelte) | P2.2-01 | Captured `targetId` before `await appState.unlockNote(...)` to prevent stale target closure on rapid switching. |
| [ExportModal.svelte](../../src/lib/components/modals/ExportModal.svelte) | P2.2-01 | Guarded `canExport` and all export/print handlers (`exportAsMarkdown`, `exportAsText`, `exportAsHtml`, `handlePrint`) with `!appState.isTabLockedAndUnauthenticated(appState.activeTab)`. |
| [+page.svelte](../../src/routes/+page.svelte) | P2.2-01 | Guarded `openExportModal()` against unauthenticated locked active tabs. |
| [editorSelection.ts](../../src/lib/utils/editorSelection.ts) *(new)* | P2.2-02 | Added pure geometric classifier (`classifyEditorPointerHit`, `shouldPreventEditorMouseDown`, `isScrollbarPointerEvent`, `inspectEditorPointerHit`) distinguishing `'text'`, `'empty-block'`, `'outer-whitespace'`, `'below-content'`, and `'inner-whitespace'` using tight `Range.getClientRects()` text line boxes expanded vertically by computed `line-height` half-leading (clamped to the block rect so wrapped lines have zero inter-line dead zone at `lineHeight` up to `2.0`), plus per-leaf empty-block detection for tables/lists. |
| [Editor.svelte](../../src/lib/components/layout/Editor.svelte) | P2.2-01 & P2.2-02 | Added `resetEditorDocWithoutHistory()` (`EditorState.create` + `editor.view.updateState`) to completely wipe ProseMirror `prosemirror-history` undo/redo stacks on `clearEditorForLockedOrEmptyState()` and `loadTabContent()` (preventing `Ctrl+Z` locked-note plaintext leaks); wrapped tab-sync `$effect` side-effects in Svelte 5 `untrack()` (eliminating `effect_update_depth_exceeded`); added unauthenticated locked-tab guards in `onUpdate` / `executeCommand` / `replaceText` / `replaceAllText` / `handleImageFile` / `loadTabContent` / `$effect` / title `readonly`; wired capture-phase `onmousedowncapture={handleEditorMouseDown}` exempting `.column-resize-handle` and gating blurred ProseMirror state with `editor.isFocused`; removed `editor.chain().focus('end').run()` from `handleEditorClick` while preserving `.wiki-link` handling. |
| [backend_tests.rs](../../src-tauri/tests/backend_tests.rs) | P2.2-01 | Added `test_relock_note_revokes_key_and_blocks_read_save_export_and_soft_delete`, `test_multiple_locked_notes_authenticate_independently_in_backend`, and `test_export_and_duplicate_enforce_unlocked_keys_not_magic_prefix` (`28/28` Rust tests). |
| [phase2-2-security-selection.test.ts](../../src/lib/utils/phase2-2-security-selection.test.ts) *(new)* | P2.2-01 & P2.2-02 | Added `19` Vitest unit/store/geometry/contract tests covering all 10 P2.2-01 access paths, `removeNoteLock` dirty-edit flush, trashed locked-note index awareness, ProseMirror history reset & `untrack` contracts, high `line-height` half-leading, and all P2.2-02 whitespace/selection cases (`263/263` Vitest tests). |

---

## 4. Automated Verification & Alt+F4 Regression Results

| Check | Result |
|---|---|
| `npm run check` (`svelte-check`) | **PASS (exit `0`)** — `0` errors, `0` warnings |
| `npm test` (`vitest run`) | **PASS (exit `0`)** — `12/12` files, **`263/263` tests passed** (`0` failed, `0` skipped) |
| `npm run build` (`vite build`) | **PASS (exit `0`)** — Production static bundle built cleanly |
| `cargo test --manifest-path src-tauri/Cargo.toml` | **PASS (exit `0`)** — **`28/28` tests passed** (`0` failed, `0` warnings) |
| `git diff --check` | **PASS (exit `0`)** — `0` whitespace or conflict-marker issues |
| **Alt+F4 Probe A** (sub-400 ms OS `WM_CLOSE` post-edit) | **PASS** — `exitCode = 0`, `inMd = true`, `inSession = true` |
| **Alt+F4 Probe B** (`3×` rapid OS `WM_CLOSE` burst) | **PASS** — `exitCode = 0`, `inMd = true`, `inSession = true` |
| **Alt+F4 Probe C** (In-app `TitleBar` Close Window button) | **PASS** — `exitCode = 0`, `inMd = true`, `inSession = true` |
| **Alt+F4 Probe D** (Read-only `.md` failed-flush `ConfirmModal`) | **PASS** — `modalVisible = true`, `aliveAfterKeepOpen = true`, `exitCodeAfterDiscard = 0` |

---

## 5. Independent Live Native Verification Results (Isolated `%TEMP%` Vaults)

Executed via WebView2 CDP against the freshly compiled native binary (`src-tauri/target/debug/notebox.exe` with embedded `build/`):

### 5.1 Locked-Note Security Matrix (`20/20` PASS — see [PHASE_2_FINAL_INDEPENDENT_VERIFICATION.md](./PHASE_2_FINAL_INDEPENDENT_VERIFICATION.md) for final `--release` gate)

| Check | Live Native Result |
|---|---|
| Locking active note closes tab immediately | **PASS** (`true`) |
| Locking active note clears editor DOM immediately | **PASS** (`true`) |
| Locking active note scrubs `session.json` on disk immediately | **PASS** (`true`) |
| Locked note `.md` file on disk is encrypted (no plaintext) | **PASS** (`true`) |
| Locking inactive open tab closes tab cleanly | **PASS** (`true`) |
| Opening locked note from All Notes requests password | **PASS** (`true`) |
| Incorrect password rejected with error alert & never exposes content | **PASS** (`true`) |
| Unlocking with valid password restores legitimate access | **PASS** (`true`) |
| Switching away marks tab `data-locked="true"` with Lock icon & scrubs content | **PASS** (`true`) |
| Clicking already-open locked tab requests password | **PASS** (`true`) |
| Clicking already-open locked tab NEVER exposes cached plaintext | **PASS** (`true`) |
| `Ctrl+Tab` onto locked tab requests password (no keyboard bypass) | **PASS** (`true`) |
| Multiple locked notes (`Secret Alpha` / `Secret Beta`) authenticate independently | **PASS** (`true`) |
| `session.json` on disk contains zero locked plaintext on close | **PASS** (`true`) |
| Restarting Notebox does not reveal locked content or tabs | **PASS** (`true`) |
| `Ctrl+Z` undo in another tab after switching away from or locking a locked note never leaks plaintext | **PASS** (`true`) |
| Rapid edit -> tab switch -> immediate re-unlock preserves edits & active session key | **PASS** (`true`) |
| Removing password lock on a dirty authenticated locked tab preserves edits with `0` reactive errors | **PASS** (`true`) |
| `TabBar` `ArrowRight` onto locked tab opens `PasswordModal` and focuses `#note-password-input` | **PASS** (`true`) |
| Zero uncaught runtime exceptions (`Runtime.exceptionThrown === 0`) across full native session | **PASS** (`0`) |

### 5.2 Editor Selection & Whitespace Interaction Matrix

| Check | Live Native Result |
|---|---|
| Click left outer whitespace (`pmRect.left - 20`): selection `"Alpha"` stays intact | **PASS** (`true`) |
| Click right outer whitespace (`pmRect.right + 20`): selection `"Alpha"` stays intact | **PASS** (`true`) |
| Click right inner whitespace (right of short line): selection `"Alpha"` stays intact | **PASS** (`true`) |
| Click below final paragraph (`lastRect.bottom + 80`): selection `"Alpha"` stays intact | **PASS** (`true`) |
| Click actual text (`"Beta"` on Ln 2): places caret normally at Ln 2 | **PASS** (`true`) |
| Click below final paragraph with NO selection: caret stays at Ln 2 (does NOT jump to end) | **PASS** (`true`) |
| Drag-select starting on text and releasing in left whitespace: selection remains intact | **PASS** (`true`) |
| `Shift+ArrowRight` (×5): extends selection by 5 chars normally | **PASS** (`true`) |
| `Ctrl+C`: copies `"Alpha"` cleanly | **PASS** (`true`) |
| Formatting selection (left whitespace click -> Bold): wraps `<strong>Alpha</strong>` | **PASS** (`true`) |
| Scrolling 40-paragraph note & clicking left whitespace near bottom boundary: selection intact | **PASS** (`true`) |
| CSS Zoom `75%` / `125%` / `150%`: whitespace clicks preserve selection & text clicks place caret | **PASS** (`true`) |
| `Word Wrap: Off` with horizontal scroll (`scrollLeft = 400`): text click places caret (`Ln 1, Col 63`) | **PASS** (`true`) |
| High `lineHeight: 2.0` + `fontSize: 20px`: inter-line click places caret (no dead zone) while outer/below whitespace preserves selection | **PASS** (`true`) |
| Selection in ProseMirror -> click Title `<input>` -> click right inner whitespace refocuses ProseMirror | **PASS** (`true`) |

---

## 6. Before / After Native Screenshots (`docs/uiux/phase-2-2-evidence/`)

| Scenario | Before (Phase 2.1 Binary) | After (Phase 2.2 Binary) |
|---|---|---|
| **P2.2-01:** Clicking already-open locked tab | [before_p22_01_tab_bypass.png](./phase-2-2-evidence/before_p22_01_tab_bypass.png) *(bypassed auth; exposed `TOP SECRET LAUNCH CODE 9942`)* | [after_p22_01_tab_requires_password.png](./phase-2-2-evidence/after_p22_01_tab_requires_password.png) *(immediately prompts `Unlock Note` modal; zero plaintext shown)* |
| **P2.2-02:** Left whitespace click with `"Alpha"` selected | [before_p22_02_left_whitespace_clears.png](./phase-2-2-evidence/before_p22_02_left_whitespace_clears.png) *(selection cleared; caret jumped to `Ln 3, Col 22`)* | [after_p22_02_left_whitespace_intact.png](./phase-2-2-evidence/after_p22_02_left_whitespace_intact.png) *(selection `"Alpha"` intact at `Ln 1, Col 1`; Lock icons shown on locked tabs)* |
| **P2.2-02:** Click below final paragraph with `"Alpha"` selected | [before_p22_02_below_para_clears.png](./phase-2-2-evidence/before_p22_02_below_para_clears.png) *(selection cleared; caret dropped to `Ln 3, Col 5`)* | [after_p22_02_below_para_intact.png](./phase-2-2-evidence/after_p22_02_below_para_intact.png) *(selection `"Alpha"` intact at `Ln 1, Col 1`)* |
| **P2.2-02:** Formatting preserved selection (Bold) | — | [after_p22_02_format_and_selection.png](./phase-2-2-evidence/after_p22_02_format_and_selection.png) *(`<strong>Alpha</strong>` applied cleanly after left whitespace click)* |

---

## 7. Updated Complete Working-Tree Change Ledger (Phase 2.1 + Phase 2.2 Combined)

**Tracked Modified Files (`24` total, `+2,253 / -339`, `0` staged, `0` committed):**
- **Phase 2.1 (preserved intact):** `src-tauri/src/commands/folders.rs`, `src-tauri/src/commands/session.rs`, `src-tauri/src/commands/tags.rs`, `src-tauri/src/db/mod.rs`, `src-tauri/src/models/session.rs`, `src-tauri/tauri.conf.json`, `src/app.css`, `src/app.html`, `src/lib/components/modals/SettingsModal.svelte`, `src/lib/types/index.ts`, `src/lib/utils/markdown.ts`, `src/lib/utils/markdown.test.ts`, `src/lib/utils/phase2-stage-b.test.ts`.
- **Phase 2.1 + Phase 2.2:** `src-tauri/src/commands/notes.rs`, `src-tauri/src/lib.rs`, `src-tauri/tests/backend_tests.rs`, `src/lib/components/layout/Editor.svelte`, `src/lib/services/ipc.ts`, `src/lib/stores/appState.svelte.ts`, `src/routes/+page.svelte`.
- **Phase 2.2 only:** `src/lib/components/layout/NoteList.svelte`, `src/lib/components/layout/TabBar.svelte`, `src/lib/components/modals/ExportModal.svelte`, `src/lib/components/modals/PasswordModal.svelte`.

**Untracked New Files:**
- **Phase 2.1:** `src/lib/utils/phase2-1-regressions.test.ts`, `docs/uiux/22_PHASE_2_1_IMPLEMENTATION_REPORT.md`, `docs/uiux/STARTUP_PERFORMANCE_AUDIT.md`, `docs/uiux/EDITOR_TYPOGRAPHY_AUDIT.md`, `docs/uiux/phase-2-1-evidence/`.
- **Phase 2.2:** `src/lib/utils/editorSelection.ts`, `src/lib/utils/phase2-2-security-selection.test.ts`, `docs/uiux/PHASE_2_2_SECURITY_INTERACTION_REPORT.md`, `docs/uiux/phase-2-2-evidence/`.
