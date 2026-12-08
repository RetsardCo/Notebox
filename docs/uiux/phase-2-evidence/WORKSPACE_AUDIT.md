# Notebox Phase 2 Stage 0 — Workspace Baseline Audit (A1–A5)

**Auditor:** Agent 1 — Workspace Auditor (`p2-workspace-auditor`)  
**Repository:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow`\
**Branch / HEAD:** `feature/ui-refined-package` @ `7d45cdc7` (post-Phase 1 baseline; read-only audit)  
**Stack:** Svelte 5 + TypeScript + Tailwind CSS v4 + Tauri v2 + TipTap  
**Audit Date:** 2026-12-07  
**Design Preservation Contract:** Preserve the approved 3-panel floating-island workspace (`Sidebar` · `NoteList` · `Editor`), 6 curated themes (`warm-paper`, `midnight`, `forest`, `ocean`, `lavender`, `sunset`), typography, `10px` gutters (`6px` at `<=820px`), `16px` panel radius, and `12px` card radius.

---

## 1. Executive Summary & Post-Phase 1 Verification Delta

Baseline automated suite check (`npm test`): **7/7 test files passed, 179/179 tests passed**.

Every finding below was verified directly against the **current post-Phase 1 source files** and **post-Phase 1 native WebView2 screenshots** (`docs/uiux/phase-1-evidence/final_*.png`).

### Verified Fixed in Phase 1 (No Longer Broken in Current Code)
- **Tailwind v4 Utility Cascade (`AUD-01`):** `src/app.css:379-385` wraps `box-sizing: border-box` inside `@layer base`, removing the unlayered `* { margin: 0; padding: 0; }` reset. Utility classes (`px-*`, `py-*`, `mb-*`, `space-y-*`) now apply across `TitleBar`, `Sidebar`, `NoteList`, `TabBar`, `Toolbar`, `FindReplace`, `Editor`, and `StatusBar`.
- **Tailwind `dark:` Theme Variant (`AUD-02`):** `src/app.css:2` binds `@custom-variant dark` to `[data-theme="midnight|forest|sunset|dark"]`. `Delete All` in `NoteList.svelte:161` now renders high-contrast dark red on light themes under Windows Dark Mode (confirmed in `final_recently-deleted_warm-paper_1200x800.png`).
- **TitleBar Traffic-Light Overlap (`TITLE-02`):** `TitleBar.svelte:81` uses `gap-0` instead of `-space-x-1`, preventing button overlap with `16px` horizontal padding restored.

### Stage 0 Workspace Audit Summary Counts (A1–A5)

| Classification | Count | IDs |
|---|---:|---|
| **Verified Defect** | **21** | `WS-01` – `WS-21` |
| **Design Recommendation** | **4** | `DR-01` – `DR-04` |
| **Hypothesis** | **2** | `HYP-01` – `HYP-02` |
| **Unverified State** | **5** | `UV-01` – `UV-05` |
| **Total** | **32** | |

---

## 2. Verified Defects (`WS-01` – `WS-21`)

All 11 required fields are documented for every Verified Defect.

---

### A1. Sidebar (`Sidebar.svelte`, `+page.svelte`, `src/app.css`)

#### WS-01
1. **Finding ID:** `WS-01`
2. **Description:** Quick Access `"Recently Deleted"` wraps onto 2 lines inside a fixed `h-8` (`32px`) button at `200px` sidebar width, and restored Phase 1 padding exposes a 3-way horizontal text misalignment across Quick Access, Folders, and Tags.
3. **Reproduction steps:**
   1. Resize the Notebox window to `800x600` (where `.sidebar-panel` shrinks to `200px`).
   2. Observe the `"Recently Deleted"` row in Quick Access and compare the left text alignment of `All Notes`, `Personal`, and `#da` (also visible at `1024x768` and `1200x800`).
4. **Expected behavior:** Quick Access labels remain single-line (`truncate` with `min-w-0`), never overflowing a `32px` row height, and Quick Access, Folders, and Tags share a unified left text axis (`px-3` with a uniform `16px` icon/dot slot).
5. **Actual behavior:** Quick Access rows (`Sidebar.svelte:291-345`) omit `min-w-0` and `truncate` inside fixed `h-8` buttons, causing `"Recently Deleted"` to wrap onto 2 lines (`"Recently"` / `"Deleted"`) inside `32px` height (confirmed in `final_workspace_lavender_800x600.png`). Meanwhile, Quick Access (`px-3` + `15px` icon + `gap-2.5` = `37px`), Folders (`px-2.5` + `14px` icon + `gap-2.5` = `34px`), and Tags (`pl-3` + `10px` dot + `gap-2.5` = `32px`) start labels at 3 staggered horizontal coordinates (confirmed in `final_workspace_lavender_1024x768.png` and `final_focus-controls_forest_1200x800.png`).
6. **Affected component:** `Sidebar`
7. **Relevant source location:** `src/lib/components/layout/Sidebar.svelte:284-349, 414, 425-426, 568, 573-574`
8. **Severity:** Medium
9. **User impact:** `"Recently Deleted"` clips/crowds vertically in narrow windows (`800x600`/`800x500`), and staggered left scan lines degrade visual polish across the navigation rail.
10. **Proposed minimal correction:** Unify Quick Access, Folder, and Tag rows to `min-h-8 px-3 gap-2` with a shared `w-4 h-4 flex items-center justify-center shrink-0` leading slot for icons (`15px`/`14px`) and tag dots (`10px`), and add `min-w-0 flex-1 truncate text-left` to Quick Access label wrappers.
11. **Regression tests required:** Static/DOM test verifying uniform `px-3` row padding, `truncate` + `min-w-0` on Quick Access labels, and native `800x600` bounding-box check (`scrollHeight <= 34px` on `Recently Deleted` and equal `left` coordinate across `All Notes`, folder, and tag labels).

---

#### WS-02
1. **Finding ID:** `WS-02`
2. **Description:** `All Notes` sidebar counter uses a falsy logical OR (`||`), displaying the Trash count when the vault has `0` active notes.
3. **Reproduction steps:**
   1. Start with a vault containing `0` active notes and `2` notes in `Recently Deleted`.
   2. Click `Recently Deleted` in the Sidebar (`appState.notes` now holds the 2 trashed notes, while `appState.allCount === 0`).
   3. Inspect the badge count on `All Notes`.
4. **Expected behavior:** `All Notes` displays `0`.
5. **Actual behavior:** `{appState.allCount || appState.notes.length}` evaluates `0 || 2` and displays `2`.
6. **Affected component:** `Sidebar`
7. **Relevant source location:** `src/lib/components/layout/Sidebar.svelte:296`
8. **Severity:** Medium
9. **User impact:** Misleads users into believing active notes exist when all notes are trashed.
10. **Proposed minimal correction:** Replace `{appState.allCount || appState.notes.length}` with `{appState.allCount}`.
11. **Regression tests required:** Unit/component test verifying `All Notes` renders `0` when `appState.allCount === 0` and `appState.notes.length > 0`.

---

#### WS-03
1. **Finding ID:** `WS-03`
2. **Description:** Sidebar inline folder rename input (`w-28`) overflows narrow `200px` sidebar width, folder rows nest `<button>` inside `[role="button"]`, and folder action targets are `< 24x24px`.
3. **Reproduction steps:**
   1. Resize window to `800x600` (`200px` sidebar width; `174px` inner scroll container width).
   2. Hover/focus a folder row and click the Rename (`Edit2`) button (`Sidebar.svelte:454`).
   3. Observe the inline `<input>` (`w-28` = `112px`) next to the `14px` folder icon and `min-w-[44px]` trailing slot, or try activating the folder row via `Space` key.
4. **Expected behavior:** The inline rename `<input>` flexes (`flex-1 min-w-0`) without colliding with trailing controls; folder rows use the sibling-button DOM structure (no nested `<button>` inside `[role="button"]`), respond to `Enter` and `Space`, and have `>= 24x24px` rename/delete targets.
5. **Actual behavior:** At `200px` sidebar width (`174px` inner content), `px-2.5` (`20px`) + `14px` icon + `10px` gap + `w-28` (`112px`) + `min-w-[44px]` (`44px`) = `200px > 174px`, clipping/crowding the rename input. Folder rows nest `<button>` inside `<div role="button">` (`Sidebar.svelte:413-474`), ignore `Space` (`:421-423`), and render `20x20px` (`p-1` + `12px`) action buttons.
6. **Affected component:** `Sidebar`
7. **Relevant source location:** `src/lib/components/layout/Sidebar.svelte:413-474`
8. **Severity:** Medium
9. **User impact:** Folder renaming is cramped/clipped on narrow windows; nested interactive controls confuse assistive tech and `Space` does not select folders.
10. **Proposed minimal correction:** Refactor folder rows to the sibling wrapper pattern already used on Tags (`Sidebar.svelte:560-600`), add `flex-1 min-w-0` on the rename `<input>` container (`w-full min-w-0`), hide trailing actions while `editingFolderId === folder.id`, and enforce `min-w-6 min-h-6` (`24x24px`) on rename/delete buttons.
11. **Regression tests required:** AST/DOM test verifying zero nested `<button>` inside `[role="button"]` in `Sidebar.svelte`, `>= 24x24px` action hit targets, and `w-full min-w-0` (no fixed `w-28` overflow) at `200px` sidebar width.

---

#### WS-04
1. **Finding ID:** `WS-04`
2. **Description:** Sidebar Tag Context Menu uses `absolute` positioning inside an `overflow-y-auto` container without viewport clamping, flips upward prematurely when `tags.length <= 2`, and lacks `<svelte:window>` `Escape` handling.
3. **Reproduction steps:**
   1. Have 1 or 2 tags in the Sidebar (`tagIndex >= appState.tags.length - 2` is true for every tag).
   2. Open the `...` tag actions menu on the first tag, and click `Change color` to expand the color swatch grid.
   3. Observe clipping against the scroll container (`overflow-y-auto`) or sidebar edges (`overflow-hidden`), then press `Escape` when focus is not inside the menu div.
4. **Expected behavior:** Tag Context Menu renders via `fixed` positioning with `ResizeObserver` viewport clamping (matching `NoteList.svelte:24-49`), only flips upward when insufficient space exists below, and closes on window `Escape` while restoring focus to the `...` trigger button.
5. **Actual behavior:** `:606` positions the `w-44` menu `absolute` inside `.flex-1.overflow-y-auto` (`:276`), `:559` forces upward placement for the last 2 tags regardless of available space below, `:233` `<svelte:window>` handles `onclick` without `onkeydown`, and `:609` closes without restoring trigger focus.
6. **Affected component:** `Sidebar`
7. **Relevant source location:** `src/lib/components/layout/Sidebar.svelte:233, 276, 559, 603-678`
8. **Severity:** Medium
9. **User impact:** Tag context menus and expanded color swatches clip inside the scroll area or sidebar bounds, and `Escape` fails to dismiss if focus moves outside the menu container.
10. **Proposed minimal correction:** Port `fixed` + `ResizeObserver` viewport clamping from `NoteList.svelte:24-49`, handle `Escape` in `<svelte:window onkeydown>` (`Sidebar.svelte:233`), and store/restore focus to the invoking `MoreHorizontal` button.
11. **Regression tests required:** Component/CDP test opening Tag Context Menu + `Change color` with 1 tag and near the bottom of the viewport at `800x500`, asserting `rect.top >= 8`, `rect.bottom <= window.innerHeight - 8`, and `Escape` dismissal restoring trigger focus.

---

#### WS-05
1. **Finding ID:** `WS-05`
2. **Description:** Sidebar inline New Folder / New Tag controls bind actions exclusively to `onmousedown` (keyboard-inoperable) and render sub-`24px` interactive targets.
3. **Reproduction steps:**
   1. Click `+` next to `Tags` (or `Folders`) to open the inline creation card.
   2. Press `Tab` to focus a color swatch, `Add`, or `Cancel`, and press `Enter` or `Space`.
4. **Expected behavior:** `Enter` and `Space` activate the focused swatch, `Add`, and `Cancel` buttons, and interactive buttons/swatches meet `>= 24x24px` target sizing.
5. **Actual behavior:** `Sidebar.svelte:397` (New Folder Cancel), `:513` (New Tag Cancel), `:531` (8 color swatches), and `:545` (`Add`) attach handlers only to `onmousedown` (no `onclick`), so keyboard `Enter`/`Space` does nothing. Additionally, New Tag swatches (`14x14px`, `:535`), Tag menu swatches (`16x16px`, `:655`), and Search clear (`16x16px`, `:261`) are below `24x24px`.
6. **Affected component:** `Sidebar`
7. **Relevant source location:** `src/lib/components/layout/Sidebar.svelte:261, 397, 513, 531-539, 545-552, 655`
8. **Severity:** High
9. **User impact:** Keyboard-only users cannot pick a tag color, submit via `Add`, or cancel inline creation via `Cancel` buttons.
10. **Proposed minimal correction:** Keep `onmousedown={(e) => e.preventDefault()}` solely to prevent input blur flicker and move execution logic to `onclick`; expand compact swatches/clear button hit areas to `>= 24x24px` (`min-w-6 min-h-6` or padded wrapper).
11. **Regression tests required:** Automated/Playwright keyboard test pressing `Tab` -> `Enter`/`Space` on New Tag swatches, `Add`, and `Cancel` buttons and asserting tag creation/cancellation succeeds.

---

### A2. Note List (`NoteList.svelte`, `appState.svelte.ts`, `src/app.css`)

#### WS-06
1. **Finding ID:** `WS-06`
2. **Description:** NoteList header lacks `gap`/`min-w-0` so long search/folder titles collide with header action buttons, and the Sort control creates a double Tab stop with an inert `<button>` and invisible active sort state.
3. **Reproduction steps:**
   1. Type a long search query (e.g., `__NO_MATCH_PHASE1_TEST__`) in Sidebar Search and observe the NoteList header.
   2. Press `Tab` through the NoteList header to reach the Sort control (`NoteList.svelte:170-193`) and press `Enter`/`Space` on the second stop.
4. **Expected behavior:** Header title truncates cleanly with at least `8px` (`gap-2`) separation before action buttons; Sort is a single keyboard-accessible control with a clear focus ring and visible/discoverable active sort option.
5. **Actual behavior:** `NoteList.svelte:139` lacks `gap-2` and `:140` lacks `flex-1 min-w-0`, causing `SEARCH: "..."` to touch the Sort button (confirmed in `final_empty-search_lavender_1200x800.png`). In `:171-193`, an `opacity-0` `<select>` overlays an inert `<button aria-label="Sort Options">` (no `onclick`), creating 2 Tab stops where stop 1 has no visible focus ring and stop 2 does nothing on activation, while the active sort (`updated`/`created`/`title`) is hidden.
6. **Affected component:** `NoteList`
7. **Relevant source location:** `src/lib/components/layout/NoteList.svelte:139-149, 170-193`
8. **Severity:** High
9. **User impact:** Long view titles crowd header buttons, keyboard users hit a broken/invisible Sort focus state, and users cannot see the active sort mode.
10. **Proposed minimal correction:** Add `gap-2` on `:139` and `flex-1 min-w-0` on `:140`; replace the stacked `opacity-0 <select>` + dummy `<button>` with a single theme-aware custom menu button (`aria-haspopup="menu"`, `aria-expanded`, active checkmark, and tooltip `"Sort: <Active>"`).
11. **Regression tests required:** Component/CDP test verifying `>= 8px` gap between `.panel-header-bar` title and Sort/Delete All buttons on long search queries, single Tab stop on Sort control, and keyboard sort switching reloading `appState.loadNotes()`.

---

#### WS-07
1. **Finding ID:** `WS-07`
2. **Description:** NoteList card footer tag pills lack truncation/gap (clipping long tags or colliding with dates), `cleanPreview()` leaves raw `- [ ]`/`- [x]` syntax, cards nest interactive buttons, and trash/delete icons are `< 24x24px`.
3. **Reproduction steps:**
   1. Open a vault containing a checklist note (`- [ ] task`) and/or a note with a folder + long tag name at `800x600` (`250px` NoteList width).
   2. Inspect card previews and card footers, hover/tab to Trash card `Restore`/`Delete` buttons (`:257-281`) or active card `Move to Trash` (`:292-302`), and attempt to invoke `Duplicate Note` without a mouse.
4. **Expected behavior:** Card footers include `gap-2` and `min-w-0 truncate` on tag pills; checklist previews strip/prettify `- [ ]`/`- [x]` markers; cards avoid nested `<button>` inside `[role="button"]`, respond to `Space`, expose `Duplicate Note` via keyboard, and provide `>= 24x24px` action targets.
5. **Actual behavior:** `NoteList.svelte:316` lacks `gap-2`, `:321` lacks `min-w-0`, and `:333-344` tag pill lacks `truncate`/`max-w-*`, causing long tags to clip abruptly without ellipsis or touch the date. `cleanPreview()` (`:71-77`) leaves raw `- [ ]` / `- [x]` tokens in snippets (confirmed in `final_workspace_lavender_800x600.png` and `final_focus-controls_forest_1200x800.png`). Cards nest `<button>` inside `<div role="button">` (`:235-303`), ignore `Space` (`:240-242`), provide `17x17px` hover trash (`:297`) and adjacent `21x21px` trash `Restore`/`Delete` buttons (`:262, 276`), and make `Duplicate Note` right-click-only (`:239`).
6. **Affected component:** `NoteList`
7. **Relevant source location:** `src/lib/components/layout/NoteList.svelte:71-77, 235-347`
8. **Severity:** Medium
9. **User impact:** Long tags clip awkwardly on narrow cards, checklist previews look noisy, adjacent small trash buttons raise misclick risk, and `Duplicate Note` is unreachable via keyboard.
10. **Proposed minimal correction:** Add `gap-2` on `:316`, `min-w-0 flex-1 justify-end` on `:321`, and `min-w-0 max-w-[120px] truncate` on tag pills; strip/normalize `- [ ]`/`- [x]` in `cleanPreview()`; flatten nested buttons via sibling wrapper + focus-reveal `⋯` menu trigger (`Shift+F10` support); size action buttons `>= 24x24px`.
11. **Regression tests required:** Unit tests on `cleanPreview()` for `- [ ]`/`- [x]`/`[X]`; DOM/CSS tests for `min-w-0 truncate` on card footer tags, zero nested buttons, and `>= 24x24px` card action hit boxes.

---

#### WS-08
1. **Finding ID:** `WS-08`
2. **Description:** `appState.isSearching` never resets to `false`, folder/tag navigation fails to clear active search queries, and non-trash empty states show misleading copy without a `Clear Search` action.
3. **Reproduction steps:**
   1. Type a non-matching query (e.g. `zzzz`) into `#sidebar-search-input`.
   2. Observe `appState.isSearching` and the empty state in `NoteList`.
   3. Click `All Notes`, `Pinned`, `Checklists`, or any folder/tag in `Sidebar`.
4. **Expected behavior:** `isSearching` resets to `false` in `finally` (with stale-request protection); clicking any sidebar folder, smart folder, or tag clears `searchQuery` and `searchInput`; Empty Search offers a `Clear Search` CTA while Empty Folder/Pinned/Checklists show context-accurate messages.
5. **Actual behavior:** `executeSearch()` (`appState.svelte.ts:406`) sets `this.isSearching = true` and never resets it to `false`. Clicking any folder/tag/smart folder (`:343-397`) leaves `appState.searchQuery` and `Sidebar`'s local `searchInput` (`Sidebar.svelte:23`) populated—trapping `NoteList` on `SEARCH: "zzzz"` (`0 notes`) with zero highlighted sidebar row (`Sidebar.svelte:58-61` checks `!appState.searchQuery`, confirmed in `final_empty-search_lavender_1200x800.png`). All non-trash empty states display `"Create a new note or adjust your search filter"` (`NoteList.svelte:222`) with no `Clear Search` button.
6. **Affected component:** `NoteList`, `Sidebar`, `AppStore`
7. **Relevant source location:** `src/lib/stores/appState.svelte.ts:125-131, 343-357, 391-412`; `src/lib/components/layout/Sidebar.svelte:23, 58-61, 99-111`; `src/lib/components/layout/NoteList.svelte:99-102, 219-231`
8. **Severity:** High
9. **User impact:** Users get stranded in stale search results after clicking folders/tags in the sidebar, with no `Clear Search` recovery button in the empty state.
10. **Proposed minimal correction:** Add monotonic `searchSeq` + `try { ... } finally { this.isSearching = false; }` in `executeSearch()`, clear `searchQuery`/`searchResults` in `selectFolder`/`selectTag`/`selectSmartFolder`, sync Sidebar search input to `appState.searchQuery`, and render contextual empty states (`Clear Search` + `New Note` when `searchQuery` is non-empty).
11. **Regression tests required:** Store unit tests verifying `isSearching` returns `false` on success and error, stale responses are ignored, and `selectFolder`/`selectTag`/`selectSmartFolder` clear `searchQuery`; component test checking `Clear Search` CTA during empty search.

---

#### WS-09
1. **Finding ID:** `WS-09`
2. **Description:** `NoteList` `.trash-summary-footer` lacks horizontal `gap`, displays inaccurate helper copy, and destructive confirmation strings duplicate `"This cannot be undone."`.
3. **Reproduction steps:**
   1. Switch to `Recently Deleted` when trashed notes exist (narrow window `800x600` or `1200x800`).
   2. Inspect `.trash-summary-footer` at the bottom of `NoteList`.
   3. Click `Delete All` or trash card permanent delete to open `ConfirmModal`.
4. **Expected behavior:** Footer has `gap-2`, concise accurate copy matching the inline card `Restore` icon (or hides hint on `< 280px`), and `ConfirmModal` shows the irreversibility warning once.
5. **Actual behavior:** `NoteList.svelte:355-358` has no `gap-*` between `"2 notes in Recently Deleted"` and `"Restore from the note menu"` (contradicting inline card `Restore` buttons and risking collision at `240–250px` width; confirmed in `final_recently-deleted_warm-paper_1200x800.png`). Lines `:157, 272, 445` also append `"This cannot be undone."` right above `ConfirmModal`'s built-in `"This action cannot be undone."` banner.
6. **Affected component:** `NoteList`, `ConfirmModal`
7. **Relevant source location:** `src/lib/components/layout/NoteList.svelte:157, 272, 354-359, 445`; `src/app.css:1069-1075`
8. **Severity:** Low
9. **User impact:** Confusing trash footer instructions, potential text collision on narrow columns, and redundant warning text in delete prompts.
10. **Proposed minimal correction:** Add `gap-2 whitespace-nowrap` and update `:357` copy (e.g., `"Use card icons or menu"`, hiding hint at narrow widths); remove trailing `"This cannot be undone."` from `NoteList` prompt strings (updating `phase-2-3-polish.test.ts` regexes if needed while keeping `NoteList.svelte:18` contract anchor).
11. **Regression tests required:** Updated `CONF-06` / `CORR-03` string assertions and `240px` NoteList width bounding-box check confirming zero overlap in `.trash-summary-footer`.

---

### A3. Editor (`Editor.svelte`, `Toolbar.svelte`, `FindReplace.svelte`, `src/app.css`)

#### WS-10
1. **Finding ID:** `WS-10`
2. **Description:** Hardcoded `min-height: 500px` on the TipTap mount container and `.ProseMirror` forces a phantom vertical scrollbar on empty and 2-line notes across all 4 viewports.
3. **Reproduction steps:**
   1. Open an empty note or 2-line note (`a` with `"UI Workflow - unity package"`).
   2. Inspect `.editor-outer-container` vertical scrollbar at `1200x800`, `1024x768`, `800x600`, and `800x500`.
4. **Expected behavior:** Empty or short notes that fit within `.editor-outer-container` show no vertical scrollbar (`scrollHeight <= clientHeight`), while clicking empty space below the last paragraph still focuses the end of ProseMirror.
5. **Actual behavior:** `Editor.svelte:599` sets `min-h-[500px]` and `app.css:932` sets `.editor-content-container .ProseMirror { min-height: 500px; }`. Combined with `76px` container vertical padding and `~92px` header (`~668px` minimum height), `.editor-outer-container` (`~620px` at `1200x800`, `~588px` at `1024x768`, `~428px` at `800x600`, `~328px` at `800x500`) overflows at every viewport (`+48px` to `+340px` phantom scroll).
6. **Affected component:** `Editor`
7. **Relevant source location:** `src/lib/components/layout/Editor.svelte:597-600`; `src/app.css:931-935`
8. **Severity:** Medium
9. **User impact:** Users see a misleading scrollbar thumb suggesting unseen content below short or blank notes.
10. **Proposed minimal correction:** Replace `min-h-[500px]` (`Editor.svelte:599`) with `flex-1 min-h-0 flex flex-col` and replace `min-height: 500px` (`app.css:932`) with `flex: 1 1 auto; min-height: 100%;` so `.ProseMirror` fills available canvas height without forcing overflow.
11. **Regression tests required:** Native WebView2 assertion verifying `outer.scrollHeight <= outer.clientHeight` on a 2-line note at `1200x800`, `1024x768`, `800x600`, and `800x500`, plus click-below-text focus test (`Editor.svelte:426-432`).

---

#### WS-11
1. **Finding ID:** `WS-11`
2. **Description:** Unlayered `.note-metadata-line` `margin-bottom: 18px` overrides `mb-3` weakening header/divider grouping, and null `folder_name` falsifies membership in `'Personal'`.
3. **Reproduction steps:**
   1. Open an uncategorized note (e.g., `Game Dev Mini OJT` while `Personal` folder count in Sidebar is `0`).
   2. Inspect the metadata line (`November 26 • Personal • 1 min read`) and spacing above/below the horizontal divider (`Editor.svelte:584-593`).
4. **Expected behavior:** Metadata sits tighter to the divider (`12px`) than the divider sits to the prose (`20px`), and uncategorized notes omit `'Personal'` (showing `date • readTime` or `'Uncategorized'`).
5. **Actual behavior:** Unlayered `.note-metadata-line { margin-bottom: 18px }` (`app.css:927`) overrides Tailwind `@layer utilities` `mb-3` (`12px`), leaving `18px` above the rule vs `20px` (`mb-5`, active post-Phase 1) below it—the divider floats nearly midway. Meanwhile `Editor.svelte:529` defaults `note?.folder_name` to `'Personal'`, contradicting `Personal: 0` in the Sidebar (confirmed in all `final_workspace_*.png`).
6. **Affected component:** `Editor`
7. **Relevant source location:** `src/lib/components/layout/Editor.svelte:529, 584-593`; `src/app.css:658-666, 925-929`
8. **Severity:** Medium
9. **User impact:** Uncategorized notes falsely claim to belong to `Personal`, and the header divider spacing does not visually group metadata with the note title.
10. **Proposed minimal correction:** Remove redundant unlayered `margin-bottom: 18px` (`app.css:927`) and duplicate `.note-metadata-line` (`app.css:658-666` vs `:925-929`) so `mb-3` (`12px`) vs `mb-5` (`20px`) governs; conditionally render folder + separator in `Editor.svelte:529, 586-587` only when `note?.folder_name` is truthy.
11. **Regression tests required:** Unit/DOM test verifying uncategorized notes do not render `'Personal'` in `.note-metadata-line`, and computed `marginBottom` of `.note-metadata-line` (`12px`) < divider `marginBottom` (`20px`).

---

#### WS-12
1. **Finding ID:** `WS-12`
2. **Description:** Switching the Sidebar to `Recently Deleted` or any folder/tag excluding the active tab's note removes `Pin` and `Lock` toolbar buttons and replaces the note's edit date with today's date.
3. **Reproduction steps:**
   1. Open an active note edited on an earlier date (e.g., `Game Dev Mini OJT`, `November 26`).
   2. Click `Recently Deleted` (or `Work`) in the Sidebar.
   3. Inspect the Editor metadata date and the Toolbar right-side utility group.
4. **Expected behavior:** The open tab's metadata (`updated_at`, `folder_name`, `pinned`, `locked`) persists regardless of which Sidebar view is browsing `NoteList`, keeping all `5` right toolbar actions visible and showing the true `November 26` edit date.
5. **Actual behavior:** `Toolbar.svelte:86` and `Editor.svelte:522` look up `appState.notes.find(...)`, which only contains the currently filtered NoteList view. Selecting `Recently Deleted` makes `activeNote` `null`, hiding `Pin` and `Lock` buttons (`3/5` right utility buttons remain) and causing `Editor.svelte:523` to fall back to `new Date().toISOString()` (`December 7` instead of `November 26`, confirmed in `final_recently-deleted_warm-paper_1200x800.png`). Also `+page.svelte:122` (`Ctrl+Shift+P` Pin) silently fails when the open note is filtered out.
6. **Affected component:** `Toolbar`, `Editor`, `AppStore`, `+page.svelte`
7. **Relevant source location:** `src/lib/components/layout/Toolbar.svelte:84-88, 334-357`; `src/lib/components/layout/Editor.svelte:521-533`; `src/routes/+page.svelte:121-124`; `src/lib/stores/appState.svelte.ts:331-337`
8. **Severity:** High
9. **User impact:** Navigating folders or Trash corrupts the active note's displayed date and breaks toolbar `Pin`/`Lock` controls mid-editing.
10. **Proposed minimal correction:** Maintain a reactive `openNoteRecords: Record<string, NoteSummary | NoteDetail>` cache in `appState` populated on `openNoteInTab`/`init`/`saveActiveNote`/`togglePinNote`/lock/restore and purged on permanent delete; read active note metadata from that cache in `Toolbar`, `Editor`, and `Ctrl+Shift+P`.
11. **Regression tests required:** Store + component test opening Note A, switching filter to `trash`, and asserting `Toolbar` still renders `Pin`/`Lock` and `Editor` retains Note A's original `updated_at` date rather than today's date.

---

#### WS-13
1. **Finding ID:** `WS-13`
2. **Description:** In `wordWrap = false` mode, long lines stretch `.ProseMirror img` across full unwrapped width while cropping `max-height: 260px`; `.ProseMirror table` uses `overflow: hidden` (clipping wide tables on narrow windows); and `<=820px` applies double-nested horizontal padding.
3. **Reproduction steps:**
   1. Toggle `Word Wrap: Off` on a note containing both a long unwrapped line (`> 1000px`) and an embedded image, and inspect image geometry (`app.css:599-609, 889-913`).
   2. Insert a 3+ column table (or resize columns wider) and view at `800x600` (`259px` content width; `app.css:572-579, 1046-1052`).
4. **Expected behavior:** Images respect viewport/readable max-width without distorting across unwrapped text lines; wide tables remain horizontally scrollable inside the editor without clipping cells; `<=820px` defines editor padding in a single rule (`16px`–`18px` instead of nested `8px + 18px = 26px`).
5. **Actual behavior:** `.editor-no-wrap .editor-content-container` expands to `width: max-content !important` (`app.css:910`), forcing `.ProseMirror img { width: 100%; max-height: 260px; object-fit: cover; }` (`:600-603`) to stretch horizontally and crop vertically. `.ProseMirror table` sets `width: 100%; overflow: hidden;` (`:574-576`), preventing inner horizontal scroll on wide tables. At `<=820px`, `.editor-page-container` adds `padding-inline: 8px` (`:1047`) on top of `.editor-content-container` `padding: 22px 18px 36px` (`:1051`).
6. **Affected component:** `Editor`, `src/app.css`
7. **Relevant source location:** `src/app.css:572-579, 599-609, 889-913, 1046-1052`
8. **Severity:** Medium
9. **User impact:** Images distort in no-wrap mode, wide tables clip at narrow widths, and narrow `800x600` viewports lose extra horizontal writing space to redundant padding.
10. **Proposed minimal correction:** Constrain `.ProseMirror img` width in `.editor-no-wrap` (e.g., `max-width: 100%; width: auto;`), wrap/allow horizontal scroll on wide tables (`display: block; overflow-x: auto;` or scrollable table wrapper), and remove `.editor-page-container { padding-inline: 8px }` at `<=820px` so `.editor-content-container` is the sole padding source.
11. **Regression tests required:** CSS/DOM tests at `800x600` checking single-source horizontal padding on `.editor-content-container`, wide table scrollability, and image bounds in `.editor-no-wrap`.

---

#### WS-14
1. **Finding ID:** `WS-14`
2. **Description:** `FindReplace` wraps onto 2–3 rows due to viewport-based `md:w-48` inputs, omits live match counts, steals focus into TipTap on `Enter`, and leaves Replace buttons active on empty queries.
3. **Reproduction steps:**
   1. Press `Ctrl+H` at `1200x800` and `800x600`.
   2. Type a query that appears multiple times and press `Enter` twice in the Find input.
   3. Tab to `Close (X)` and press `Escape`.
4. **Expected behavior:** Find & Replace fits cleanly (`<= 2` rows even at `320px` editor width), displays live `"1 of N"` / `"No matches"` status, keeps focus inside the Find input when stepping via `Enter`/`Shift+Enter`, dismisses on `Escape` anywhere inside the bar, and disables Replace/Replace All when `findQuery` is empty.
5. **Actual behavior:** `w-32 md:w-48` (`FindReplace.svelte:73, 99`, always `192px` since window `minWidth >= 800px`) forces 2 rows at `1200x800` (confirmed in `final_find-replace_warm-paper_1200x800.png`) and 3 rows (`~116–130px`) at `800x600`/`800x500`. `matchCount`/`currentMatchIndex` (`:7-8`) are never wired. `Editor.svelte:157` calls `editor.chain().focus()`, pulling focus out of the Find input on first `Enter`. `Escape` (`:71, 97`) is only bound on the two `<input>`s, and Replace/Replace All have no `disabled={!findQuery}`.
6. **Affected component:** `FindReplace`, `Editor`
7. **Relevant source location:** `src/lib/components/layout/FindReplace.svelte:7-8, 51-130`; `src/lib/components/layout/Editor.svelte:140-159`; `src/app.css:1009-1012`
8. **Severity:** Medium
9. **User impact:** `FindReplace` consumes over a third of editor height on `800x500`, provides zero match feedback, and breaks repeated `Enter` navigation.
10. **Proposed minimal correction:** Replace `w-32 md:w-48` with `flex-1 min-w-[90px]`, return `{ total, current }` from `findText()` without calling `.focus()` on TipTap (highlight match via ProseMirror decoration/selection), bind `Escape` on the bar container, and disable Replace actions when `!findQuery`.
11. **Regression tests required:** Component/CDP test pressing `Enter` 3× in Find input confirming `document.activeElement` stays in Find input while match index increments, and `FindReplace` height check at `800x500`.

---

### A4. Tab Bar (`TabBar.svelte`, `appState.svelte.ts`, `+page.svelte`, `src/app.css`)

#### WS-15
1. **Finding ID:** `WS-15`
2. **Description:** `[role="tab"]:focus-visible` outline (`outline-offset: 2px`) is clipped along the left/right edges of the scroll container (which has `px-0` and `overflow-x-auto`) and sits flush against the `py-1` boundary.
3. **Reproduction steps:**
   1. Press `Tab` until keyboard focus lands on the first tab (`Tab 0`) or the last overflowing tab in `TabBar`.
   2. Inspect the 4 edges of the `2px solid var(--border-focus)` outline.
4. **Expected behavior:** All 4 sides (top, bottom, left, right) of the `[role="tab"]:focus-visible` ring are 100% visible without clipping.
5. **Actual behavior:** `app.css:1018-1022` sets `outline: 2px solid var(--border-focus); outline-offset: 2px;` (projecting `4px` outside the `28px` tab box). While Phase 1 restored `py-1` (`4px` top/bottom) on `TabBar.svelte:103`, `TabBar.svelte:103` still has `overflow-x-auto` (forcing `overflow-y: auto` clipping) and **zero horizontal padding (`px-0`)**, slicing off the left outline bar of Tab 0 at `scrollLeft = 0` and leaving zero margin top/bottom.
6. **Affected component:** `TabBar`, `src/app.css`
7. **Relevant source location:** `src/lib/components/layout/TabBar.svelte:103, 117`; `src/app.css:1018-1022`
8. **Severity:** High
9. **User impact:** Keyboard focus rings on tabs appear broken/clipped at container edges (WCAG 2.4.7 / 2.4.11 Focus Not Obscured).
10. **Proposed minimal correction:** Change `.editor-panel [role="tab"]:focus-visible` (`app.css:1018-1022`) to `outline: 2px solid var(--border-focus); outline-offset: -2px;` (preserving `TAB-02` assertion in `phase-2-3-polish.test.ts:257-258`) and add `px-1` (`4px`) horizontal breathing room on `TabBar.svelte:103`.
11. **Regression tests required:** Keep `TAB-02` passing (`outline: 2px solid var(--border-focus)`) and verify `outline-offset: -2px` + native screenshot check of focused Tab 0 showing all 4 outline sides intact.

---

#### WS-16
1. **Finding ID:** `WS-16`
2. **Description:** Shrinking the window does not scroll the active tab into view (hiding its `×` close button), tabs nest `<button>` inside `[role="tab"]`, and `TabBar` lacks `role="tablist"` and arrow/`Space` keyboard navigation.
3. **Reproduction steps:**
   1. Open 3+ tabs at `1200x800` and select a middle/right tab, then resize window down to `800x600`.
   2. Inspect TabBar active tab visibility and try navigating tabs with `ArrowLeft`/`ArrowRight` or activating with `Space`.
4. **Expected behavior:** Resizing the window keeps the active tab and its `×` close button scrolled into view; `TabBar` exposes `role="tablist"` with roving `ArrowLeft`/`ArrowRight` and `Space`/`Enter` support; tab close `<button>` is a sibling (not nested inside `[role="tab"]`) and becomes visible on `group-focus-within`.
5. **Actual behavior:** `TabBar.svelte:75` `ResizeObserver` calls `checkOverflow()` only (never calling `scrollIntoView` on the active tab when the container shrinks), and `min-w-[120px]` (`:117`) overflows rapidly at `320px` editor width (`final_workspace_lavender_800x600.png`). `checkOverflow()` (`:27, 54, 172`) relies on fixed `50ms`/`250ms` timeouts while scrolling uses `scroll-smooth`. `:99` lacks `role="tablist"`, `:107-149` nests `<button>` inside `[role="tab"]`, `:115` handles `Enter` only, and `:143` omits `group-focus-within:opacity-70`.
6. **Affected component:** `TabBar`
7. **Relevant source location:** `src/lib/components/layout/TabBar.svelte:27, 50-78, 99-151`
8. **Severity:** High
9. **User impact:** Active tabs and close buttons disappear off-screen when resizing narrower, and keyboard/screen-reader tab navigation violates WAI-ARIA Tabs pattern.
10. **Proposed minimal correction:** Scroll active tab into view (`behavior: 'instant', inline: 'nearest'`) inside `ResizeObserver`; reduce narrow-panel tab `min-width` to `96px`; add `role="tablist"` + `ArrowLeft`/`ArrowRight`/`Space` handlers; split close `<button>` out as a sibling of `[role="tab"]` with `group-focus-within:opacity-70`.
11. **Regression tests required:** Native/CDP test resizing `1200x800 -> 800x600` with 3 tabs and verifying active tab's `×` button stays within `[scrollLeft, scrollLeft + clientWidth]`; AST test confirming zero nested `<button>` inside `[role="tab"]` while keeping `.editor-panel [role="tab"]:focus-visible` functional.

---

#### WS-17
1. **Finding ID:** `WS-17`
2. **Description:** Closing or switching away from a dirty tab within the `400–500ms` auto-save debounce window silently discards edits or strands the previous tab unsaved.
3. **Reproduction steps:**
   1. Edit a note title or body in Tab A (`is_dirty = true`, `autoSaveTimer` scheduled for `400–500ms`).
   2. Immediately (< 400ms) press `Ctrl+W` / click `×` on Tab A, OR click Tab B (`setActiveTab`) / press `Ctrl+Tab` (`nextTab`).
   3. Wait 600ms and check `noteService.saveNote` / reopen Note A.
4. **Expected behavior:** Closing a dirty persisted tab flushes its pending save first (and clears `autoSaveTimer`); switching tabs saves the outgoing dirty tab rather than inspecting the newly selected clean tab.
5. **Actual behavior:** `saveActiveNote()` (`appState.svelte.ts:556-583`) always reads `this.activeTab`. `closeTab(tabId)` (`:461-476`) splices `tabId` from `this.tabs` and switches `activeTabId` without flushing `saveNote`, so pending edits in the closed tab are silently lost. `setActiveTab`/`nextTab`/`prevTab` (`:478-497`) switch `activeTabId` immediately while `autoSaveTimer` remains pending—when the timer fires, `this.activeTab` is now Tab B (clean), so Tab A stays `is_dirty: true` and `saveStatus` stays `'dirty'` unsaved.
6. **Affected component:** `AppStore`, `TabBar`
7. **Relevant source location:** `src/lib/stores/appState.svelte.ts:461-497, 515-520, 546-583`
8. **Severity:** High
9. **User impact:** Rapidly closing or switching tabs after typing can silently lose recent note edits.
10. **Proposed minimal correction:** Add `saveTab(tabId)` accepting a specific tab reference; flush `saveTab(outgoingTabId)` before switching or closing a dirty persisted tab and clear `autoSaveTimer` if no active dirty save remains.
11. **Regression tests required:** Unit tests in `appState` suite simulating edit -> immediate `closeTab()` and edit -> immediate `setActiveTab()`/`nextTab()`, asserting `noteService.saveNote` is invoked with the edited tab's content and title.

---

### A5. Toolbar, StatusBar & Splitters Across Viewports (`Toolbar.svelte`, `StatusBar.svelte`, `+page.svelte`, `TitleBar.svelte`, `src/app.css`)

#### WS-18
1. **Finding ID:** `WS-18`
2. **Description:** `Toolbar` left formatting strip severely overflows on narrow viewports (`0/13` tools visible at `800x600`, `~6/13` at `1024x768`), lacks scroll edge-fade signifiers, and wastes `32px` on a 4× duplicated `WrapText` button.
3. **Reproduction steps:**
   1. Open a note and view `Toolbar` at `1200x800`, `1024x768`, `800x600`, and `800x500`.
   2. Count visible formatting tools before scrolling via `>`.
4. **Expected behavior:** Formatting tools remain discoverable with clear edge-fade overflow signifiers beside chevrons, `0/5` right utility controls clip, and redundant `WrapText` clutter is minimized.
5. **Actual behavior:** Confirmed in `final_workspace_lavender_800x600.png`: at `800x600` (`320px` editor), restored Phase 1 padding (`px-3`, `px-2`, `mr-1`) leaves **only `Paragraph` select + divider + `>` chevron** visible (`0/13` formatting icons `Bold..HorizontalRule` visible without scrolling!), and `~6/13` at `1024x768`. Simultaneously, `WrapText` appears in 4 places (`TitleBar:176`, `Toolbar:311`, `StatusBar:97`, `SettingsModal:455`), occupying `32px` of pinned toolbar width. Also `Toolbar.svelte:119` `<select>` has `outline-none` and lacks `aria-label`, and `:311-367` utility buttons lack `aria-pressed`.
6. **Affected component:** `Toolbar`
7. **Relevant source location:** `src/lib/components/layout/Toolbar.svelte:91-368`; `src/lib/components/layout/TitleBar.svelte:176-186`; `src/lib/components/layout/StatusBar.svelte:97-106`
8. **Severity:** Medium
9. **User impact:** At `800x600` and `800x500`, even basic `Bold`/`Italic` buttons are completely scrolled off-screen unless the user clicks `>` or scrolls horizontally.
10. **Proposed minimal correction:** Add subtle CSS mask/edge-fade gradients when `canScrollLeft`/`canScrollRight` are true, tighten `Paragraph` select width/padding slightly at narrow `@container` widths (`e.g., max-w-[92px]`), and (with user/coordinator sign-off to update `CORR-11`) remove the duplicate `WrapText` button from `Toolbar` to expose `Bold`/`Italic` at `800x600`.
11. **Regression tests required:** Native `800x600` & `1024x768` verification confirming `0` right-utility buttons clipped (`CORR-11`), edge-fade visibility on overflow, and accessible `aria-label`/`aria-pressed` attributes.

---

#### WS-19
1. **Finding ID:** `WS-19`
2. **Description:** `StatusBar` wraps onto 2 lines inside its `30px` pill when narrow/with backlinks above `900px`, shows an orphaned `|` divider at `<=900px` (`800x600`, `800x500`), uses viewport `@media` instead of `@container`, and renders `< 24x24px` zoom `-/+` buttons.
3. **Reproduction steps:**
   1. View `StatusBar` at `800x600` and `800x500` (`<= 900px` viewport).
   2. View `StatusBar` at `1024x768` with default `240/300` panel widths or an active backlink, and at `800x600` with both Sidebar and NoteList collapsed (`788px` editor width).
4. **Expected behavior:** `StatusBar` stays strictly single-line (`whitespace-nowrap`, `scrollHeight <= 32px`), hides separators alongside their metrics (`0` orphan `|`), adapts to `.editor-panel` container width (`@container`) so collapsing sidebars restores metrics, and sizes zoom `-/+` targets `>= 24x24px`.
5. **Actual behavior:** At `800x600` (`final_workspace_lavender_800x600.png`), `StatusBar.svelte:39` (`<div class="w-px h-3.5 ...">`) lacks a hide class under `@media (max-width: 900px)` (`app.css:1081-1088`), leaving an orphaned `|` pipe beside `✓ Saved`. Above `900px`, `StatusBar` items lack `whitespace-nowrap shrink-0`, allowing 2-line wrap inside the fixed `30px` height (`app.css:1060`). Collapsing both sidebars at `800x600` (`788px` editor width) still hides word count/backlinks/`Ln, Col` because `app.css:1081` checks viewport width instead of container width. Zoom `-/+` buttons (`:66-91`) measure `15x15px` (`p-0.5` + `11px` icon).
6. **Affected component:** `StatusBar`, `src/app.css`
7. **Relevant source location:** `src/lib/components/layout/StatusBar.svelte:19-108`; `src/app.css:1057-1097`
8. **Severity:** High
9. **User impact:** Orphaned divider artifact at `800x600`/`800x500`, clipped/wrapped text in narrow 3-panel mode, missing metrics in distraction-free collapsed-sidebar mode, and tiny zoom hit areas.
10. **Proposed minimal correction:** Add `container-type: inline-size` on `.editor-panel`, add `whitespace-nowrap shrink-0` to StatusBar items, add `.statusbar-word-separator` to `StatusBar.svelte:39`, replace `@media (max-width: 900px)` with `@container` breakpoints (`>=540px` full; `400–539px` hide `Ln/Col`; `<400px` hide backlinks, word count, and `:39` separator), and give zoom `-/+` `min-w-6 min-h-6` (`24x24px`).
11. **Regression tests required:** Native CDP check across `1200x800`, `1024x768`, `800x600`, `800x500` (and collapsed-panel `800x600`) asserting `footer.scrollHeight <= 32`, `0` visible orphaned separators, and `>= 24x24px` zoom buttons.

---

#### WS-20
1. **Finding ID:** `WS-20`
2. **Description:** Panel splitters are keyboard-inoperable (`tabindex="-1"`), drag math lacks dynamic viewport clamping and live DOM width measurement (jumping when flex-shrunk), and `<=1100px` breakpoint increases `--notelist-min-width` from `240px` to `250px`.
3. **Reproduction steps:**
   1. Press `Tab` across workspace panels: splitters (`+page.svelte:211, 233`) are skipped.
   2. At `1200x800`, drag Sidebar to `380px` and NoteList to `480px`; resize window to `800x600` (panels flex-shrink); then drag the NoteList splitter slightly.
   3. Inspect `--notelist-min-width` at `<=1100px` (`app.css:1027`) vs `appState.svelte.ts:181-182` session clamps (`420`/`500`).
4. **Expected behavior:** Splitters are `tabindex="0"` with `ArrowLeft`/`ArrowRight`/`Home` resize and `aria-label`/`aria-valuemin`/`aria-valuemax`; drag handler reads live gutter and `getBoundingClientRect().width` of `.sidebar-panel`, dynamically clamping against `workspaceWidth - editorMin - siblingMin - gutters`; `--notelist-min-width` stays `240px` at `<=1100px`; session restore clamps match drag clamps (`200..380`, `240..480`); unmount cleans up active window listeners.
5. **Actual behavior:** Splitters have `tabindex="-1"` and no keyboard handler (`+page.svelte:207-236`). `onMouseMoveSplitter` (`:43-58`) hardcodes `outerGutter=10, panelGutter=10` (wrong at `<=820px` where CSS uses `6px`), omits dynamic viewport upper clamping, and subtracts nominal `appState.sidebarWidth` instead of rendered DOM width—causing the NoteList splitter to jump away from the cursor when flex-shrunk. `app.css:1027` increases `--notelist-min-width` to `250px` at `<=1100px` (leaving only `6px` slack at `800px` instead of `16px`). `appState.svelte.ts:181-182, 212-213` allow `420`/`500` vs `380`/`480`, `onMount` cleanup (`:178-181`) ignores active drag listeners, and `transition-[width]` (`:198, 220`) never runs due to `{#if}` unmounts.
6. **Affected component:** `+page.svelte`, `AppStore`, `src/app.css`
7. **Relevant source location:** `src/routes/+page.svelte:25-68, 178-181, 198, 207-236`; `src/app.css:684-691, 1024-1044`; `src/lib/stores/appState.svelte.ts:179-182, 210-213`
8. **Severity:** Medium
9. **User impact:** Keyboard users cannot resize panels; mouse users experience sudden splitter jumps on narrow windows after flex-shrinking; `800px` windows have unnecessarily tight `6px` width slack.
10. **Proposed minimal correction:** Make splitters `tabindex="0"` with `ArrowLeft`/`ArrowRight` (±16px) + `Home` + ARIA value attributes; measure live `.workspace-container` padding and `.sidebar-panel` `getBoundingClientRect().width` during drag with dynamic viewport upper clamp; keep `--notelist-min-width: 240px` at `<=1100px`; unify session bounds to `200..380` / `240..480`; clean up drag listeners in `onMount` return.
11. **Regression tests required:** Unit tests on splitter clamp math across `1200`/`1024`/`800` widths (normal & flex-shrunk), `CORR-05`/`CORR-08`/`CORR-10` passing, and keyboard `ArrowLeft`/`ArrowRight` resize test.

---

#### WS-21
1. **Finding ID:** `WS-21`
2. **Description:** Global `Ctrl+*` shortcuts fire behind open modals; `TitleBar` center note title blocks window dragging (`pointer-events-auto`), traffic-light glyphs remain hidden on keyboard focus, and Theme Picker `Escape` races with window handler skipping focus restoration.
3. **Reproduction steps:**
   1. Open any modal (`SettingsModal`, `ConfirmModal`, `PasswordModal`, `ExportModal`) and press `Ctrl+W`, `Ctrl+K`, `Ctrl+N`, or `Ctrl+P`.
   2. Try dragging the frameless window by the centered `TitleBar` note title (`TitleBar.svelte:138`), or tab to the traffic-light buttons (`:83-116`) to inspect hover glyphs.
   3. Open Theme Picker, tab inside it, and press `Escape`.
4. **Expected behavior:** Global shortcuts (except modal-local `Escape`/`Tab`/editing) do not mutate workspace state or steal focus behind open modals; dragging anywhere on the TitleBar center title moves the window; traffic-light glyphs appear on `group-focus-within/dots`; Theme Picker `Escape` restores focus to `themePickerBtnRef`.
5. **Actual behavior:** `+page.svelte:70-166` has no active-modal guard, so `Ctrl+W` closes tabs and `Ctrl+K` pulls focus behind modal backdrops into `#sidebar-search-input`. `TitleBar.svelte:138` sets `pointer-events-auto` on the title span (blocking Tauri drag on that rect), `:90/102/114` only use `group-hover/dots:opacity-100` (invisible on keyboard focus), `:75` sets `role="region"` on `<header>`, and `:214` element `onkeydown` sets `showThemePicker = false` before `:59` `<svelte:window>` runs, skipping `themePickerBtnRef?.focus()`.
6. **Affected component:** `+page.svelte`, `TitleBar`
7. **Relevant source location:** `src/routes/+page.svelte:70-166`; `src/lib/components/layout/TitleBar.svelte:58-64, 75, 90, 102, 114, 138, 214`
8. **Severity:** High
9. **User impact:** Keyboard shortcuts accidentally close tabs or mutate notes behind active dialogs, and Theme Picker `Escape` drops keyboard focus to `document.body`.
10. **Proposed minimal correction:** Add `appState.hasOpenModal` guard at top of `+page.svelte` `handleKeydown`; remove `pointer-events-auto` from `TitleBar:138` and `role="region"` from `:75`; add `group-focus-within/dots:opacity-100` on `:90, 102, 114`; remove duplicate `onkeydown` at `TitleBar:214` so `:58-64` handles `Escape` and restores focus cleanly.
11. **Regression tests required:** Shortcut guard unit/CDP tests verifying `Ctrl+W`/`Ctrl+K`/`Ctrl+N`/`Ctrl+P` are ignored while modals are open; `CORR-12` + Theme Picker `Escape` test asserting `document.activeElement === themePickerBtnRef`.

---

## 3. Design Recommendations (`DR-01` – `DR-04`)

| ID | Area | Observation & Location | Rationale & Suggested Refinement |
|---|---|---|---|
| **DR-01** | Editor (`A3`) | Unbounded prose line length (`app.css:879` `max-width: 100%`) stretches to `~135–150ch` when sidebars are collapsed at `1200x800`; single-line `<input>` (`Editor.svelte:571-582`) at `text-[30px]` clips note titles after ~13–15 chars at `800x600`. | Offer an optional readable prose measure cap (`max-width: 780px; margin-inline: auto;` in wrap mode only, preserving left-aligned `editor-no-wrap`) and replace title `<input>` with an auto-sizing wrapping `<textarea rows="1">` scaling to `24px` at `<=820px` (keeping `Enter`-to-body jump). |
| **DR-02** | Workspace Icons & Type Scale (`A1–A5`) | Color OS emojis (`🔗` in `StatusBar.svelte:52`, `📁` in `NoteList.svelte:327`) clash with monochrome `@lucide/svelte` iconography; fractional font sizes (`text-[11.5px]` `TabBar:129`, `text-[10.5px]` `NoteList:145, 334`, `app.css:1074`, `text-[9.5px]` `Sidebar:266`) risk subpixel blur at 100% Windows DPI. | Swap emojis for `<Link2 size={12} />` and `<Folder size={11} />` (`aria-hidden="true"`), and snap UI text sizes onto clean integer steps (`10 / 11 / 12 / 14 / 16 / 28–30px`). |
| **DR-03** | Editor Images (`A3`) | `.ProseMirror img` (`app.css:599-609`) forces `width: 100%; max-height: 260px; object-fit: cover;`, upscaling small screenshots/icons to full column width and cropping tall diagrams. | Consider `width: auto; max-width: 100%; max-height: 420px; object-fit: contain;` (or an explicit cover/contain option) so technical notes and screenshots remain uncropped. |
| **DR-04** | Toolbar / Chrome (`A5`) | `Word Wrap` toggle is duplicated 4× (`TitleBar:176`, `Toolbar:311`, `StatusBar:97`, `SettingsModal:455`), consuming `32px` of pinned `Toolbar` width at every viewport. | Removing `WrapText` from `Toolbar` (keeping `StatusBar`, `SettingsModal`, and optionally `TitleBar`) reclaims `32px` on narrow windows; requires coordinated update to `CORR-11` (`fidelity-corrections.test.ts`). |

---

## 4. Hypotheses (`HYP-01` – `HYP-02`)

| ID | Area | Hypothesis Statement & Source Anchor | Verification Needed |
|---|---|---|---|
| **HYP-01** | Editor Zoom (`A3`) | Applying CSS `zoom` (`125%–500%`) directly on `.editor-page-container` (`Editor.svelte:561`) scales `.editor-content-container` horizontal padding (`28px 40px 48px` / `18px` at `<=820px`, `app.css:881, 1051`) proportionally, which may squeeze readable text width excessively at `800x600` (e.g., `200%` zoom -> `160px` logical width minus `36px` padding) and trigger horizontal overflow on tables/code. | Run native WebView2 tests at `125%`, `150%`, `200%`, `500%` zoom across `1200x800` and `800x600` (`wordWrap` On & Off) and measure `.editor-outer-container` `scrollWidth` vs `clientWidth` and line wrap width. |
| **HYP-02** | StatusBar `1024x768` (`A5`) | `final_workspace_lavender_1024x768.png` showed a single-line StatusBar when `sidebarWidth=223, noteListWidth=289` (`472px` editor) and `0` backlinks; however, under default `240/300` panel widths (`444px` editor) or when `>=1` backlink indicator (`+~70px`) is rendered, `StatusBar.svelte:24, 58` (`gap-3.5`, no `whitespace-nowrap`) will wrap onto 2 lines inside the `30px` fixed pill at `1024x768`. | Run native WebView2 check at `1024x768` with default `240/300` panel widths and an active note containing `>= 1` backlink, measuring `footer.scrollHeight` and child line rects. |

---

## 5. Unverified States (`UV-01` – `UV-05`)

| ID | Area | Unverified State & Reason | Follow-Up Check Needed |
|---|---|---|---|
| **UV-01** | Note List (`A2`) | **Empty Recently Deleted state (`NoteList.svelte:211-218`):** Live vault contains 2 pre-existing user trashed notes; emptying Trash to capture this state was blocked by the data-preservation gate. | Capture and inspect in an isolated disposable test vault (`AUD-58` / Stage 0 QA). |
| **UV-02** | Editor (`A3`) | **Rich ProseMirror block rendering (`app.css:446-641`):** `<h1>`–`<h3>`, nested `<ul>`/`<ol>`/`taskList`, `<blockquote>`, `<pre><code>`, `<table>` (wide/resized columns), `<mark>`, `<img>`, and `.wiki-link` across all 6 themes and `wordWrap = false`. | Render a rich synthetic fixture note in an isolated vault across light/dark themes and `800x600` / `1200x800` viewports. |
| **UV-03** | Editor (`A3`) | **"No Note Open" empty state (`Editor.svelte:605-626`):** `closeTab()` (`appState.svelte.ts:472`) immediately opens `'Scratchpad'` when the last tab closes, making this overlay unreachable via normal UI actions post-Phase 1. | Verify layout/contrast in an isolated state or remove dead fallback if unreachable by design. |
| **UV-04** | Sidebar (`A1`) | **Inline New Folder/Tag creation, Folder rename (`w-28`) at `200px`, and Tag Context Menu + `Change color` overflow (`Sidebar.svelte:370-475, 493-678`):** Post-Phase 1 behavior inspected via source only; no live PNG captures exist. | Capture post-Phase 1 native WebView2 screenshots of inline inputs and Tag menu at `800x500` and `1200x800`. |
| **UV-05** | Splitters & Toggles (`A1, A5`) | **Collapsed-panel states (`sidebarCollapsed` / `noteListCollapsed`) and live mouse splitter drag under flex-shrink (`+page.svelte:43-58`):** Geometry verified via source math; live WebView2 drag delta and collapsed-panel StatusBar rendering not yet captured post-Phase 1. | Capture native collapsed-panel screenshots at `800x600` & `1200x800` and record live drag offset deltas. |

---

## 6. Clean Separation: Out-of-Scope / Phase 2, 4, 5, 6 Items

The following items were observed during workspace file inspection or documented in `docs/uiux/18_COMPREHENSIVE_UI_UX_HCI_AUDIT.md` and `docs/uiux/19_UI_UX_REMEDIATION_ROADMAP.md`, and are intentionally **separated from Workspace A1–A5 defect remediation** (assigned to specialized Phase 2/4/5/6 tracks or Agents 2–4):

- **Phase 2 (Color Contrast & 6-Theme Calibration — Agent 2):**
  - `--accent-contrast` (`text-white` on `--accent`) contrast failures on solid CTAs (`Sidebar.svelte:549, 778`, `NoteList.svelte:226`, `Editor.svelte:621`).
  - Status hue contrast (`Saved` `#00bc7d` / `Saving...` `#fe9a00` in `StatusBar.svelte:28-35`; inline `#ef4444` in `NoteList.svelte:422, 450` and `Sidebar.svelte:671`).
  - `var(--accent)` vs `var(--accent-text)` on small text (`StatusBar.svelte:49`, `.wiki-link` `app.css:637`, active `Toolbar` toggles `Toolbar.svelte:136`).
  - `opacity-40/60/75/90` text dimming (`NoteList.svelte:217, 222, 309`, `TitleBar.svelte:224, 247`), 4-tier text hierarchy inversions, `--bg-card-hover` / `--border-card-active` / `--scrollbar-thumb` calibration, and `PALETTES` hex sync (`TitleBar.svelte:243, 259`).
- **Phase 4 (Settings, Feedback & Workflows — Agents 3 & 4):**
  - Silent `catch` blocks across `appState.svelte.ts`, `Sidebar.svelte`, `Editor.svelte`, `TitleBar.svelte`, and lack of toast / soft-delete Undo UI (`AUD-13`).
  - `SettingsModal` (`density`, reactive `fontSize` in `Editor.svelte:313` + `app.css:934`, `startupView` `loadNotes()` ordering in `appState.svelte.ts:170`, `vaultPath` developer fallback `[LOCAL_USER]`, `Ctrl+,` shortcut).
  - `PasswordModal` open-tab redaction on `lockNote()`, `ExportModal` HTML escaping/error feedback, and `ConfirmModal` FIFO queue focus theft.
- **Phase 5 (Global A11y & Focus Architecture):**
  - Global `@layer base` `:focus-visible` rule (`app.css:1015-1022` currently omits `TitleBar`, `ThemePicker`, `FindReplace` inputs, context menus, `#sidebar-search-input`, `Toolbar` `<select>`, and `[role="button"]` cards/folders).
  - Missing `aria-label`s (e.g., `#sidebar-search-input`, folder/tag inputs, `FindReplace` inputs/chevrons/close, `Editor` title input, named `TAG_COLORS`), `role="alert"` / `aria-live` status regions, `prefers-reduced-motion: reduce`, and keyboard-visible `role="tooltip"` replacing 66 native `title=` attributes.
- **Phase 6 (CSS & Token Consolidation):**
  - Dead `.h-10` selectors (`app.css:790, 858, 862, 938, 999`), unused CSS custom properties (`--space-*`, `--radius-*`, `--accent-hover`, `--shadow-md/lg`), duplicate `:root` / `footer` / `.note-metadata-line` / `@media (max-width: 900px)` blocks, hardcoded shadows (`app.css:854, 1065`), and `outline-none` -> `outline-hidden`.
