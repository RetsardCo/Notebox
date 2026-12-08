# Notebox — Final Phase 2.1 + Phase 2.2 Independent Verification Report

**Repository:** `RetsardCo/Notebox` (`noteflow`)
**Branch:** `feature/ui-refined-package`
**Baseline Commit:** `792cc59fa2d552a63834f45fe9b05d93acaa8292` (Phase 2 Release)
**Scope:** Combined Phase 2.1 startup/typography/list fixes, Phase 2.2 security/selection fixes, all 4 release-blocker remediations, and Configurable Tab Auto-Follow (`Settings > Editor > Tab Behavior`). Zero commits, zero staging, zero pushes, and zero access to live vault `C:\Users\[LOCAL_USER]\Documents\Notebox`.
**Companion Architecture Design:** [VAULT_STORAGE_AND_MIGRATION_AUDIT.md](./VAULT_STORAGE_AND_MIGRATION_AUDIT.md) (design-only; updated to `%LOCALAPPDATA%\Notebox\` binaries, `%APPDATA%\Notebox\config.json` pointer, and `%LOCALAPPDATA%\NoteboxData\vault\` default user-data directory; migration NOT implemented)

---

## Overall Verdict: **PASS — READY FOR RELEASE REVIEW**

All 3 earlier release-blocking code defects, the async image-hydration hardening gap, and the **Restored Configurable Tab Auto-Follow Behavior** (`ON`: active-tab visual anchor enforcement after manual scrolling, wheel/trackpad gestures, scrollbar drags, chevrons, navigation, and creation; `OFF`: unrestricted free horizontal scrolling) are implemented and verified end-to-end on the **same single clean `--release` executable** (`7,368,704` bytes, `2026-12-07 23:45:29.503`, SHA-256 `55EFF5B8ADB733E48A6C4B224193088684ACDAF8762ACF6A2EBA12892C779B71`), with `0` uncaught JS exceptions across Suites A, B, D, E and the explicit 14-tab ON vs OFF manual-scroll enforcement suite, plus `5/5` automated check suites passing on the final working tree.

| Previous Finding / Scope Item | Resolution Summary | Final `--release` Result |
|---|---|---|
| **Defect 1 (High — P2.2-02):** Table column drag-resize blocked when text is selected | `Editor.svelte` exempts `pmEl.classList.contains('resize-cursor')`; `app.css` adds `.ProseMirror.resize-cursor { cursor: col-resize; }` and `.column-resize-handle` styling | **PASS** — Without selection (`541.22 -> 584 px`), with cell `"Cell B1"` selected (`584 -> 625 px`, selection preserved), with outside `"Alpha"` selected (`625 -> 586 px`, selection preserved) |
| **Defect 2 (Medium — P2.2-02):** High-zoom × `lineHeight: 2.0` inter-line dead zone | `editorSelection.ts` scales computed `lineHeight` & `MAX_HALF_LEADING_PX` via `parseCssZoom` / `getEffectiveZoomScale` / `computeLineHalfLeadingPx` | **PASS** — Inter-line caret placement `true` AND outer/below whitespace selection preservation `true` at **`75%`, `100%`, `125%`, `150%`** (`fontSize: 20 px`, `lineHeight: 2.0`) |
| **Defect 3 (Medium — P2.2-01):** Locked-note `#tag` metadata leak into `tags` / cards / Sidebar | `tags.rs` (`get_tags_core_with_keys`, `update_tag_core_with_keys`), `notes.rs` (`get_notes_core_with_keys`, `read_note_core`, `unlock_note_core`, `remove_note_lock_core`), `session.rs`, `appState.svelte.ts`, and `NoteList.svelte` preserve DB associations without deletion while hiding unauthenticated locked tags everywhere and restoring them on unlock | **PASS** — Locked `#secretalpha` hidden across Sidebar, NoteList cards, `get_tags`, `get_notes`, `read_note`, `bootstrap_app`, and `search_notes`; restored cleanly on unlock & permanent removal; re-hidden immediately on tab switch/relock |
| **Hardening #4 (P2.2-01):** Async image hydration pre-await window | `Editor.svelte` (`loadTabContent` + `isHydratingTab`) clears outgoing doc/undo (`resetEditorDocWithoutHistory('')`), disables editability (`setEditable(false, false)`), and matches both `data-src` & `src` `.assets/images/` before awaiting `imageService.getImageData` | **PASS** — `MutationObserver` confirmed cleared doc & `contenteditable="false"` before image data hydration completed; PNG rendered cleanly (`naturalWidth = 4`) |
| **Restored Feature:** Configurable Tab Auto-Follow (`Settings > Editor > Tab Behavior`) | `models/session.rs` (`auto_follow_active_tab` default `true` via `#[serde(default = "default_true")]`), `types/index.ts`, `SettingsModal.svelte` toggle switch, `appState.svelte.ts` (`tabActivationSeq` + `recordTabActivation`), `tabAutoFollow.ts` (`isTabFullyVisible`, `computeAutoFollowScrollLeft`), and `TabBar.svelte` (controlled `performControlledScroll` / `isProgrammaticScroll`, `handleScroll`/`handleScrollEnd`/`handlePointerDown` user-scroll restoration after wheel/trackpad/drag/chevrons, `scrollBy({ behavior: 'instant' })` wheel fix, gated `ResizeObserver`, `tabindex="-1"`, untouched `phase2-stage-a.test.ts` green) | **PASS (14-Tab Manual-Scroll Enforcement Suite + `6/6` Themes)** — Clean `23:45` `--release` build (`exceptions = 0`): **ON** restores `tb-7` after far-right (`1467 -> 824`, `el: [615, 747]`, settled), far-left (`0 -> 511`, `el: [928, 1060]`, settled), scrollbar drag (`1437 -> 824`), wheel (`1384 -> 824`), trackpad `deltaX` (`344 -> 507`), chevron clicks (`1072 -> 824`), plus `tb-13`/`Ctrl+Tab`/`ArrowRight`/`Ctrl+N`/`Ctrl+W`; **OFF** stays at `1437`, `0`, drag `1100`, wheel+trackpad `1437`, and edit+autosave `1437` (`visible: false`); live `ON->OFF`/`OFF->ON` + restart persistence pass in both modes |
| **Report Clarification:** Section 5.1 count typo in `PHASE_2_2_SECURITY_INTERACTION_REPORT.md` | Reconciled cleanly (`20/20` rows match Section 5.1 heading; release evidence moved here) | **Reconciled** |

---

## 1. Exact Git Baseline & Working-Tree Status

- **`git rev-parse HEAD`:** `792cc59fa2d552a63834f45fe9b05d93acaa8292` (`feature/ui-refined-package`)
- **Staged Files (`git diff --cached --name-only`):** `0` (zero staged, zero commits, zero pushes)
- **Running `notebox.exe` Processes:** `0`
- **Live Vault `C:\Users\[LOCAL_USER]\Documents\Notebox`:** Untouched (`0` reads/writes/access)
- **`git diff --stat`:** `24 files changed, 3110 insertions(+), 424 deletions(-)` (with `25` untracked release files including [tabAutoFollow.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/tabAutoFollow.ts) = `49` total staging candidates; `.vitest/json/output.json` excluded)

### Combined Change Ledger (`792cc59` -> Current Uncommitted Working Tree)
- **Phase 2.1 (Startup P0/P1 `RC-1..RC-4`, Typography, Lists & Markdown):**
  - `src-tauri/tauri.conf.json`, `src-tauri/src/lib.rs`, `src/app.html`, `src/app.css`, `src/routes/+page.svelte`
  - `src-tauri/src/db/mod.rs`, `src-tauri/src/commands/{folders,notes,session,tags}.rs`, `src-tauri/src/models/session.rs`
  - `src/lib/types/index.ts`, `src/lib/services/ipc.ts`, `src/lib/stores/appState.svelte.ts`
  - `src/lib/utils/{markdown.ts,markdown.test.ts,phase2-1-regressions.test.ts,phase2-stage-b.test.ts}`
  - `src/lib/components/layout/Editor.svelte`, `src/lib/components/modals/SettingsModal.svelte`
- **Phase 2.2 (`P2.2-01` Tab Security & `P2.2-02` Whitespace Selection Integrity):**
  - `src-tauri/src/commands/notes.rs` (`relock_note`, `unlocked_keys` enforcement), `src-tauri/src/lib.rs`
  - `src/lib/stores/appState.svelte.ts` (`unlockedNoteIds`, `relockNoteSession`, safe tab fallback), `src/lib/utils/editorSelection.ts`
  - `src/lib/components/layout/{Editor.svelte,NoteList.svelte,TabBar.svelte}`, `src/lib/components/modals/{ExportModal.svelte,PasswordModal.svelte}`
  - `src/lib/utils/phase2-2-security-selection.test.ts`, `src-tauri/tests/backend_tests.rs`
- **Release-Blocker Remediation (`Defects 1–3` + `Hardening #4`) & Configurable Tab Auto-Follow:**
  - `src/lib/components/layout/Editor.svelte`: `resize-cursor` mousedown exemption + pre-`await` image hydration doc scrub / `isHydratingTab`
  - `src/app.css`: `.ProseMirror.resize-cursor { cursor: col-resize; }`, `th, td { position: relative; }`, `.column-resize-handle`
  - `src/lib/utils/editorSelection.ts`: `parseCssZoom`, `getEffectiveZoomScale`, `computeLineHalfLeadingPx`
  - `src-tauri/src/commands/{tags.rs,notes.rs,session.rs}`, `src/lib/stores/appState.svelte.ts`, `src/lib/components/layout/NoteList.svelte`: locked-note tag metadata isolation & unlock/permanent-unlock restoration
  - `src-tauri/src/models/session.rs`, `src/lib/types/index.ts`, `src/lib/stores/appState.svelte.ts`, `src/lib/components/modals/SettingsModal.svelte`, `src/lib/utils/tabAutoFollow.ts`, `src/lib/components/layout/TabBar.svelte`, `src/lib/utils/phase2-2-security-selection.test.ts`: `auto_follow_active_tab` (`Settings > Editor > Tab Behavior` -> `Automatically Keep Active Tab Visible`, default ON), `tabActivationSeq` / `recordTabActivation`, `isTabFullyVisible` / `computeAutoFollowScrollLeft`, programmatic-vs-user scroll separation, manual-scroll/wheel/trackpad/scrollbar-drag/chevron enforcement when ON vs unrestricted scroll when OFF, `focus({ preventScroll: true })`, and `firstElementChild` `left: 0` wrap scroll
  - `docs/uiux/{VAULT_STORAGE_AND_MIGRATION_AUDIT.md,PHASE_2_FINAL_INDEPENDENT_VERIFICATION.md}`

---

## 2. Automated Verification Results (All 5 Commands Pass)

| # | Command | Result |
|---|---|---|
| 1 | `npm test` (`vitest run`) | **PASS (exit `0`)** — `12/12` files, **`264/264` tests passed** (`0` failed, `0` skipped) |
| 2 | `npm run check` (`svelte-check`) | **PASS (exit `0`)** — `0` errors, `0` warnings |
| 3 | `npm run build` (`vite build`) | **PASS (exit `0`)** — static bundle written to `build/` |
| 4 | `cargo test --manifest-path src-tauri/Cargo.toml` | **PASS (exit `0`)** — **`30/30` tests passed** (`0` failed, `0` ignored) |
| 5 | `git diff --check` | **PASS (exit `0`)** — `0` whitespace or conflict-marker issues |

*(New tests verify zoom-scaled half-leading across `75%`/`100%`/`125%`/`150%`, `resize-cursor` + async image scrub contracts, frontend & Rust locked-tag isolation + color/association restoration across lock/unlock/relock/remove-lock, `auto_follow_active_tab` legacy default `true` + persistence round-trip, and `tabActivationSeq` incrementing even when re-selecting an already-active tab.)*

---

## 3. Compiled `--release` Binaries & Live Native Verification

- **Compiled Executable (Suites A, B, D, E + 14-Tab Manual-Scroll Enforcement Suite):** `%TEMP%\notebox-phase21-target\release\notebox.exe`
  - **Size & Timestamp:** `7,368,704` bytes (`7.03 MiB`), `2026-12-07 23:45:29.503 +08:00`
  - **SHA-256:** `55EFF5B8ADB733E48A6C4B224193088684ACDAF8762ACF6A2EBA12892C779B71`
  - **Source-to-Binary Parity:** `0` source files in `src/`, `src-tauri/`, `tauri.conf.json`, `Cargo.toml`, or `package.json` postdate `23:45:29.503`.
- **Vaults:** Isolated disposable `%TEMP%` vaults only (`NOTEBOX_VAULT_DIR`); deleted after completion.

### 3.3b Tab Auto-Follow Manual-Scroll Enforcement Suite (`23:45` Clean `--release` Build, `14` Overflowing Tabs — **PASS, `0` JS exceptions**)

| Mode / Scenario (`tb-7` Active unless noted) | Initial / Displaced State (`scrollLeft`, `elRect`) | Final / Settled State (`scrollLeft`, `tlRect`, `elRect`, `visible`) |
|---|---|---|
| **ON** `1` Tab 7 initial anchor | — | `scrollLeft: 507`, `tlRect: [615, 1064]`, `elRect: [932, 1064]`, **`visible: true`** |
| **ON** `2` Manual far-right scroll (`maxScroll`) | `scrollLeft: 1467`, `elRect: [-28, 104]`, `visible: false` | Restored **`scrollLeft: 824`**, `elRect: [615, 747]`, **`visible: true`** (settled at `824` over +550 ms) |
| **ON** `3` Manual far-left scroll (`0`) | `scrollLeft: 0`, `elRect: [1439, 1571]`, `visible: false` | Restored **`scrollLeft: 511`**, `elRect: [928, 1060]`, **`visible: true`** (settled at `511` over +550 ms) |
| **ON** `4` Scrollbar pointer drag (`pointerdown` -> drag -> `pointerup`) | While down: `scrollLeft: 1437`, `elRect: [2, 134]`, `visible: false` | After release: **`scrollLeft: 824`**, `elRect: [615, 747]`, **`visible: true`** |
| **ON** `5` Mouse wheel burst (`dy=140 × 4`) | `scrollLeft: 1384`, `elRect: [55, 187]`, `visible: false` | Restored **`scrollLeft: 824`**, `elRect: [615, 747]`, **`visible: true`** |
| **ON** `6` Trackpad horizontal swipe (`dx=-120 × 4`) | `scrollLeft: 344`, `elRect: [1095, 1227]`, `visible: false` | Restored **`scrollLeft: 507`**, `elRect: [932, 1064]`, **`visible: true`** |
| **ON** `7` Chevron right button (`× 3`) | `scrollLeft: 1072`, `elRect: [367, 499]`, `visible: false` | Restored **`scrollLeft: 824`**, `elRect: [615, 747]`, **`visible: true`** |
| **ON** `8` Anchor shifts (`tb-13`, `Ctrl+Tab`, `ArrowRight`, `Ctrl+N`, `Ctrl+W`) | — | `tb-13`: `1327` (`[931, 1062]`), `Ctrl+Tab -> tb-14`: `1462` (`[933, 1064]`), `ArrowRight -> tb-1`: `0` (`[589, 720]`), `Ctrl+N`: `1610` (`[922, 1064]`), `Ctrl+W -> tb-14`: `1436` (`[959, 1090]`), all **`visible: true`** |
| **ON** `9` Live toggle `ON -> OFF` then far-right scroll | — | `scrollLeft: 1437`, `tlRect: [615, 1094]`, `elRect: [2, 134]`, **`visible: false`** (stops immediately) |
| **OFF** `1` Tab 7 initial | — | `scrollLeft: 0`, `tlRect: [585, 1064]`, `elRect: [1409, 1541]`, **`visible: false`** |
| **OFF** `2` Far-right scroll (after `850 ms`) | — | `scrollLeft: 1437`, `elRect: [2, 134]`, **`visible: false`** |
| **OFF** `3` Far-left scroll (`0`, after `850 ms`) | — | `scrollLeft: 0`, `elRect: [1409, 1541]`, **`visible: false`** |
| **OFF** `4` Scrollbar drag (`1100`, after `850 ms`) | — | `scrollLeft: 1100`, `elRect: [339, 471]`, **`visible: false`** |
| **OFF** `5` Wheel + trackpad `deltaX` (after `850 ms`) | — | `scrollLeft: 1437`, `elRect: [2, 134]`, **`visible: false`** |
| **OFF** `6` Edit & autosave active off-screen `tb-7` | `"EnforceOffEdit"` saved (`savedSeen: true`) | `scrollLeft: 1437` unchanged, `elRect: [2, 134]`, **`visible: false`** |
| **OFF** `7` Live toggle `OFF -> ON` while off-screen | — | Restored **`scrollLeft: 824`**, `elRect: [615, 747]`, **`visible: true`** |
| **Restart Persistence** (`OFF` & `ON` after app restart) | `OFF`: `aria-checked="false"` -> `scrollLeft: 1400`, `visible: false` | `ON`: `aria-checked="true"` -> far right `1500` restored **`scrollLeft: 824`**, `elRect: [615, 747]`, **`visible: true`** |
| **All 6 Themes** (`warm-paper`, `midnight`, `forest`, `ocean`, `lavender`, `sunset`) | — | `6/6` themes: `tabBarHeight: 44 px`, `activeTabHeight: 28 px`, `0` exceptions |

### 3.1 Suite A — Security, Locked-Note Tag Isolation/Restoration & Async Image Hydration (`--release`) — **PASS (`0` JS exceptions)**
| Check | Measured Live `--release` Result |
|---|---|
| `A1` Locked tag isolation (UI) | **PASS** — `sidebarShowsSecretTag = false`, `cardShowsSecretTag = false` |
| `A1` Locked tag isolation (Backend IPC) | **PASS** — `get_tags` omits `#secretalpha` & keeps `shared.note_count = 1`; `get_notes` card `tags.length = 0`; `get_notes(tag="secretalpha") = []`; `get_notes(tag="shared")` excludes locked note; `read_note` placeholder + `tags = []`; `bootstrap_app` omits `#secretalpha`; `search_notes("secretalpha") = []` |
| `A2` Unlock restoration | **PASS** — Password modal prompted first; valid password unlocked plaintext; `sidebarShowsSecretTag = true`, `cardShowsSecretTag = true`, backend `secretalpha.note_count = 1` |
| `A3` Tab switch / relock / `Ctrl+Z` | **PASS** — Switching away immediately hid `#secretalpha` from Sidebar, card (`tags = []`), and `read_note`; `tab[data-locked="true"]` prompted on click; `Ctrl+Z` leaked `false` |
| `A4` Async image hydration transition | **PASS** — `MutationObserver` captured `transitionCount = 3`: **`clearedBeforeDiagram = true`**, **`nonEditableBeforeLoad = true`**, then `.assets/images/` PNG hydrated (`imgSrcIsDataUrl = true`, `imgNaturalWidth = 4`, `afterEditable = "true"`) |
| `A5` Permanent lock removal + restart | **PASS** — `locked = false`, `tags = ["secretalpha"]`, `sidebarSecretCount = 1`, `sidebarSharedCount = 1` persisted cleanly |

### 3.2 Suite B — Table Resize & High-Zoom Inter-Line Matrix (`--release`) — **PASS (`0` JS exceptions)**
| Check | Measured Live `--release` Result |
|---|---|
| `B1` Table col resize (no selection) | **PASS** — `resizeCursorOnHover = true`, `541.22 px -> 584 px` |
| `B2a` Table col resize WITH cell selection (`"Cell B1"`) | **PASS** — `resizeCursorOnHover = true`, `584 px -> 625 px`, **`selectionAfter = "Cell B1"` (`selectionPreserved = true`)** |
| `B2b` Table col resize WITH outside selection (`"Alpha"`) | **PASS** — `resizeCursorOnHover = true`, `625 px -> 586 px`, **`selectionAfter = "Alpha"` (`selectionPreserved = true`)** |
| `B3` `75%` zoom + `fontSize: 20 px` + `lineHeight: 2.0` | **PASS** — `gapPx = 10`, `caretPlacedBetweenLines = true`, `outerWhitespacePreservedAlpha = true`, `belowWhitespacePreservedFinal = true` |
| `B3` `100%` zoom + `fontSize: 20 px` + `lineHeight: 2.0` | **PASS** — `gapPx = 13`, `caretPlacedBetweenLines = true`, `outerWhitespacePreservedAlpha = true`, `belowWhitespacePreservedFinal = true` |
| `B3` `125%` zoom + `fontSize: 20 px` + `lineHeight: 2.0` | **PASS** — `gapPx = 17`, `caretPlacedBetweenLines = true`, `outerWhitespacePreservedAlpha = true`, `belowWhitespacePreservedFinal = true` |
| `B3` `150%` zoom + `fontSize: 20 px` + `lineHeight: 2.0` | **PASS** — `gapPx = 20`, `caretPlacedBetweenLines = true`, `outerWhitespacePreservedAlpha = true`, `belowWhitespacePreservedFinal = true` |

### 3.3 Earlier Pre-Enforcement 10-Check Baseline Reference (Superseded by 3.3b)
*(All manual-scroll enforcement, live ON->OFF / OFF->ON toggles, edit+autosave stability, restart persistence, and 6-theme checks above ran fresh on the `23:45` binary in Section 3.3b.)*

### 3.4 Suite D — Startup & Theme Flash Check (`forest` Vault, `23:45` `--release`) — **PASS**
- **Cold launch (`829.5 ms` fully interactive, 3 sampled frames):** `0.0 ms` white / `0.0 ms` `#121212` / `0.0 ms` Lavender flash; `Welcome to Notebox.md` SHA-256 unchanged (`true`).
- **Warm launch (`845.2 ms` fully interactive, 2 sampled frames):** `0.0 ms` white / `0.0 ms` `#121212` / `0.0 ms` Lavender flash; `Welcome to Notebox.md` SHA-256 unchanged (`true`).

### 3.5 Suite E — Alt+F4 Close-Lifecycle Probes A–D (`23:45` `--release`) — **PASS (`4/4`)**
- **Probe A** (`107.8 ms` sub-400 ms `WM_CLOSE`): **PASS** (`exit_code = 0`, `in_md = true`, `in_session = true`)
- **Probe B** (`3×` rapid `WM_CLOSE` burst): **PASS** (`exit_code = 0`, `in_md = true`, `in_session = true`)
- **Probe C** (In-app `TitleBar` close button): **PASS** (`exit_code = 0`, `in_md = true`, `in_session = true`)
- **Probe D** (Read-only `.md` failed-flush `ConfirmModal`): **PASS** (`modal_seen = true`, `alive_after_keep = true`, `exit_code_after_discard = 0`)
