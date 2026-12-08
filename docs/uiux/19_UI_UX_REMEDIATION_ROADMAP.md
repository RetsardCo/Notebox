# 19 — Phased UI/UX, HCI & Accessibility Remediation Roadmap

**Application:** Notebox (`0.1.0` — Tauri v2 + SvelteKit 5 + TipTap v3 + Tailwind CSS v4.3.3)  
**Repository:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow`\
**Baseline:** `feature/ui-refined-package` @ `312979fd8955d09f1504673d0484158b9907b9b4` *(uncommitted Phase 2.3 / Final UI Repair / Phase 16.1 changes preserved)*  
**Date:** 2026-12-06 (Asia/Manila)  
**Companion Audit:** [18_COMPREHENSIVE_UI_UX_HCI_AUDIT.md](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/18_COMPREHENSIVE_UI_UX_HCI_AUDIT.md)

---

## 1. Preserved Product Architecture & Non-Negotiable Constraints

This roadmap is an **incremental hardening and polish plan — NOT a redesign**. Every phase MUST respect the following constraints:

1. **Preserve the Three-Panel Floating Island Workspace:** `Sidebar` · `NoteList` · `Editor` framed on recessed `--bg-canvas` with `16px` island radii, flex-shrinkable side panels, and the uniform `44px` `.panel-header-bar` datum (`CORR-01`).
2. **Preserve All Six Curated Themes:** `warm-paper`, `midnight`, `forest`, `ocean`, `lavender` (default), and `sunset` — retain each palette's distinct calm writing identity while calibrating contrast and elevation polarity.
3. **Preserve Existing Features & Zero Browser-Native Dialogs:** Keep all note/folder/tag CRUD, pinning, encryption locking, checklists, wiki-links/backlinks, tabbing, zoom isolation, export formats, search, shortcuts catalog, non-destructive Recently Deleted flow, and custom `ConfirmModal` (`0` native `alert`/`confirm`/`prompt`).
4. **Never Weaken Tests to Pass:** Existing regex pins in [layout.test.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/layout.test.ts), [phase-2-3-polish.test.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts), and [fidelity-corrections.test.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/fidelity-corrections.test.ts) may only be updated in lockstep with an explicit architectural/token upgrade, paired with stronger behavioral/contrast tests. Every new regression test must fail before its fix and pass after.
5. **Protect User Vault Data:** Never empty, mutate, or run destructive tests against the user's live SQLite vault (`2` active notes, `2` pre-existing trashed notes, folders, tags, `3` open tabs). Run all visual verification requiring Empty Trash or synthetic notes against an isolated disposable vault.
6. **Small, Verified Commits:** Gate each phase independently through `npm test`, `npm run check`, `npm run build`, `cargo test` (when `src-tauri/` changes), `git diff --check`, and targeted native WebView2 inspection before starting the next phase.

---

## 2. Phase Ordering & Dependency Graph

```mermaid
flowchart LR
  P1["Phase 1: CSS Cascade & dark: Variant (P0)"]
  P2["Phase 2: Contrast & 6-Theme Calibration (P1-P3)"]
  P3["Phase 3: Workspace Layout & State Integrity (P1-P2)"]
  P4["Phase 4: Feedback, Settings & Workflows (P1-P2)"]
  P5["Phase 5: Accessibility, Keyboard & Focus (P1-P2)"]
  P6["Phase 6: Token & Typography Consolidation (P2)"]
  P7["Phase 7: Polish & Isolated-Vault QA (P3 + UV)"]

  P1 --> P2
  P1 --> P3
  P2 --> P4
  P1 --> P4
  P3 --> P5
  P4 --> P5
  P2 --> P6
  P3 --> P6
  P5 --> P6
  P6 --> P7
```

*(Note: After Phase 1 lands, **Phase 2** and **Phase 3** have low file overlap and can proceed in parallel if desired. **Phase 4** depends on Phase 2 semantic status tokens for toast/badge styling. **Phase 5** lands after DOM/modal updates in Phases 3–4 so accessibility hardening runs once cleanly.)*

### Master Overview Table (`58 / 58` Findings)

| Phase | Title | Priorities | Findings Count | Finding IDs | Backend (`src-tauri`) Impact? |
|---|---|---|---:|---|:---:|
| **Phase 1** | CSS Cascade Foundation & `dark:` Variant Binding | `P0` | **2** | `AUD-01`, `AUD-02` | None |
| **Phase 2** | Color Contrast, Semantic Status & 6-Theme Calibration | `P1`–`P3` | **10** | `AUD-03`, `AUD-04`, `AUD-05`, `AUD-24`, `AUD-26`, `AUD-39`, `AUD-40`, `AUD-41`, `AUD-48`, `AUD-51` | None |
| **Phase 3** | Workspace Layout, Overflow & Active-Note Integrity | `P1`–`P2` | **9** | `AUD-14`, `AUD-15`, `AUD-16`, `AUD-27`, `AUD-32`, `AUD-33`, `AUD-34`, `AUD-35`, `AUD-46` | None |
| **Phase 4** | Global Feedback, Settings Wiring & Critical Workflows | `P1`–`P2` | **13** | `AUD-06`, `AUD-07`, `AUD-13`, `AUD-19`, `AUD-21`, `AUD-22`, `AUD-23`, `AUD-25`, `AUD-28`, `AUD-36`, `AUD-37`, `AUD-38`, `AUD-47` | Optional serde `density` default |
| **Phase 5** | Accessibility, Keyboard Operability & Focus Architecture | `P1`–`P2` | **12** | `AUD-08`, `AUD-09`, `AUD-10`, `AUD-11`, `AUD-12`, `AUD-17`, `AUD-18`, `AUD-20`, `AUD-29`, `AUD-30`, `AUD-31`, `AUD-45` | None |
| **Phase 6** | Design-System Token, CSS & Typography Consolidation | `P2` | **3** | `AUD-42`, `AUD-43`, `AUD-44` | None |
| **Phase 7** | Micro-Polish, Ergonomics & Isolated-Vault Verification | `P3` + Unverified | **9** | `AUD-49`, `AUD-50`, `AUD-52`, `AUD-53`, `AUD-54`, `AUD-55`, `AUD-56`, `AUD-57`, `AUD-58` | Opener permission check (`AUD-56`) |
| **Total** | | `P0`–`P3` | **58** | **`AUD-01`..`AUD-58`** | Minimal |

---

## 3. Detailed Implementation Phases

### Phase 1 — CSS Cascade Foundation & `dark:` Variant Binding (`P0`)

- **Goal:** Eliminate both root-cause Tailwind CSS v4 cascade defects so the app's existing `353` spacing utilities and `82` `dark:*` utilities actually take effect according to Notebox's `data-theme`.
- **Findings Resolved (`2`):** `AUD-01` (Critical/P0), `AUD-02` (High/P0).
- **Exact Target Files:**
  - [src/app.css](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) (`:1`, `:378-382`, plus verifying base `body` reset placement)
  - [src/lib/components/layout/TitleBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TitleBar.svelte) (`:81` immediate mitigation: swap `-space-x-1` → `gap-0` so traffic-light targets do not overlap when margins activate)
  - [src/lib/utils/phase-2-3-polish.test.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts) (add static guard prohibiting unlayered `* { ... margin: 0; padding: 0; }` and requiring `@custom-variant dark`)
- **Concrete Implementation Steps:**
  1. Immediately below `@import "tailwindcss";` at `src/app.css:1`, declare:
     ```css
     @custom-variant dark (&:where(
       [data-theme="midnight"], [data-theme="forest"], [data-theme="sunset"], [data-theme="dark"],
       [data-theme="midnight"] *, [data-theme="forest"] *, [data-theme="sunset"] *, [data-theme="dark"] *
     ));
     ```
  2. Wrap the global reset (`src/app.css:378-382`) inside `@layer base { *, *::before, *::after { box-sizing: border-box; } }` (deferring `margin: 0; padding: 0;` to Tailwind v4 Preflight, which is already inside `@layer base`).
  3. Inspect `build/_app/immutable/assets/*.css` after `npm run build` to confirm:
     - Zero unlayered universal `* { margin: 0; padding: 0; }` selectors remain.
     - Compiled `.dark\:*` selectors target `[data-theme="..."]` instead of `@media (prefers-color-scheme: dark)`.
  4. Immediately remove `-space-x-1` on `TitleBar.svelte:81` (preventing `4px` traffic-light overlap once negative margin utility activates).
  5. Do **NOT** delete existing inline `padding: 24px` (`ConfirmModal.svelte:85`, `Sidebar.svelte:701,803`) or unlayered `.shortcut-list-row` yet — keep `CONF-01` intact until Phase 6 review.
- **Dependencies:** None. **Must be executed and visually verified first** because all subsequent layout and spacing measurements depend on active Tailwind utilities.
- **Regression Risks & Mandatory Blast-Radius Checks:**
  - **All 353 suppressed `p*/m*/space-*` utilities across 233 elements activate at once.** Verify every single one of these 12 components in live native WebView2:
    - `TitleBar`: confirm red close dot shifts inward from `x=0` to `x=16px` (`px-4`), gear shifts inward from right edge, no vertical wrap inside `38px` bar.
    - `Sidebar`: verify search pill wrapper (`px-3 pt-2.5 pb-1`) + inner `px-3` + `Ctrl K` `<kbd>` (`px-1.5 py-0.5`) do **not** clip `Ctrl K` at `200px` min width (`800×600`). Note expected latent 3-way row stagger (`AUD-35`, fixed in Phase 3).
    - `NoteList`: verify header `Delete All` renders high-contrast dark red on `warm-paper`, `ocean`, `lavender` while Windows OS is in dark mode! Verify empty-search `New Note` CTA grows from `55×16px` to padded pill (`>=32px` height).
    - `TabBar` & `Toolbar`: re-measure overflow width at `1200×800`, `1024×768`, and `800×600` (`CORR-11` right 5 utility buttons must still have `0/5` clipped).
    - `Editor`: confirm `mb-5` below the horizontal divider activates (`20px` gap above first paragraph `UI`).
    - `SettingsModal`: inspect all **6 categories** at `1200×800` AND `800×500` (`Shortcuts` 21 rows must still scroll cleanly inside `768×468` with `16px` outer inset).
    - `ConfirmModal`, `ExportModal`, `PasswordModal`, `Edit/Delete Tag`, `Theme Picker`, `Note Context Menu`: verify inner card padding, button heights, and `8px`/`16px` viewport clamping remain intact.
  - **Existing Tests Verified:** `layout.test.ts` (`R2.2–R2.11`), `phase-2-3-polish.test.ts` (`CONF-01`, `CONF-03`, `SC-01`, `TAB-02`, `TITLE-01`, 12 contrast tests), `fidelity-corrections.test.ts` (`CORR-01..12`). All should stay green with **zero** existing test modifications required in Phase 1.
- **Measurable Acceptance Criteria:**
  - Computed `padding-left` of `TitleBar` = `16px` (`0px → 16px`).
  - Computed `padding` of `ExportModal`/`PasswordModal` cards = `20px` (`0px → 20px`, promoted to `24px` in Phase 4).
  - Computed `padding` of `SettingsModal` right pane = `24px` (`0px → 24px`); `ConfirmModal` buttons height `>= 32px` (`~16px → >=32px`); empty-search `New Note` height `>= 32px` (`16px → >=32px`).
  - `Delete All` text contrast on `warm-paper` under Windows dark mode rises from **`1.65:1` (`1.44:1` blended) → `>= 4.5:1`** (note: finish exact token lift to `#b91c1c` `>=6.0:1` in Phase 2).
  - `npm test`, `npm run check`, `npm run build` exit `0`; `0/5` right toolbar utilities clipped across `1200×800`, `1024×768`, `800×600`.

---

### Phase 2 — Color Contrast, Semantic Status Tokens & 6-Theme Calibration (`P1`–`P3`)

- **Goal:** Bring **100%** of interactive text, primary CTAs, status badges, destructive actions, backlinks, and active card borders into WCAG 2.1 AA compliance (`>= 4.5:1` text, `>= 3.0:1` active UI indicators) across all 6 themes while restoring clear monotonic text and surface elevation hierarchies.
- **Findings Resolved (`10`):** `AUD-03`, `AUD-04`, `AUD-05`, `AUD-24`, `AUD-26`, `AUD-39`, `AUD-40`, `AUD-41`, `AUD-48`, `AUD-51`.
- **Exact Target Files:**
  - [src/app.css](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) (`:51-376` all 6 theme blocks, `:616-621` `mark`, `:633-634` `.wiki-link`, `:1102` range track)
  - [src/lib/types/index.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/types/index.ts) (`:125-186` `PALETTES` hex sync)
  - [src/lib/stores/appState.svelte.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts) (`:259-264` split `'light'` from `'system'`)
  - [src/lib/components/modals/ConfirmModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ConfirmModal.svelte) (`:91, :120, :125, :155-157`)
  - [src/lib/components/modals/SettingsModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte) (`:295, :338, :343, :363, :440, :461, :471, :532, :545, :555, :561-569, :615, :662, :667`)
  - [src/lib/components/modals/PasswordModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte) (`:209`)
  - [src/lib/components/layout/StatusBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/StatusBar.svelte) (`:28-35, :49`)
  - [src/lib/components/layout/NoteList.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte) (`:161, :213, :217, :222, :262, :276, :297, :422, :450`)
  - [src/lib/components/layout/Sidebar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte) (`:248, :549, :670-671, :739, :778, :807, :820, :836`)
  - [src/lib/components/layout/TitleBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TitleBar.svelte) (`:202, :224, :243, :247, :259`)
  - [src/lib/components/layout/Toolbar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte) (`:136` and active formatting toggles)
  - [src/lib/utils/phase-2-3-polish.test.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts) & [src/lib/utils/layout.test.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/layout.test.ts)
- **Concrete Implementation Steps:**
  1. Add per-theme semantic tokens: `--status-{success,warning,danger,info}-{text,bg,border,solid,contrast}`, `--border-control` (`~2.0–3.0:1`), `--accent-solid` (Warm Paper `#9a5d1c`, Ocean `#0275b2`), and `--highlight-{bg,text}` (replacing neon `#ffeb3b` on `.ProseMirror mark`).
  2. Replace all `text-white` over `bg-[var(--accent)]` with `color: var(--accent-contrast)` (`bg-[var(--accent-solid,var(--accent))]`). Set Sunset `--accent-contrast: #150d10` (`6.83:1`).
  3. Switch `StatusBar:49`, `.wiki-link`, and active light-theme toolbar icons from `var(--accent)` to `var(--accent-text)`; deepen Ocean `--accent-text` to `#025e8f` (`>=4.5:1` on `--bg-card-active`).
  4. Replace all `60` hardcoded status palette classes + inline `#ef4444` with semantic `--status-*` tokens.
  5. Remove `opacity-40/60/70/75/80` from readable text (keep opacity solely for decorative hairline rules/dots).
  6. Re-step 4-tier text tokens monotonically per theme (`CR(primary) > CR(secondary) > CR(tertiary) >= CR(muted)`): e.g., lift Midnight `--text-secondary` to `#b8c7d9`, temper Forest `--text-secondary` to `#9bd9bc`, resolve tiny `0.04–0.08` tertiary/muted inversions in Ocean, Lavender, Sunset.
  7. Calibrate surface tokens: Ocean `--bg-modal: #f4f8fc` (separating `#ffffff` inputs/cards); lighten Warm Paper (`#fcfaf6`) & Ocean (`#f5f9fd`) `--bg-card-hover`; bump active card borders (`WP: #b0702a`, `Lavender: #7c3aed` pending user sign-off on Lavender pin); separate Midnight `card-hover` / `card-active` luminance; tune Lavender `--accent-text: #5b21b6` & `--bg-titlebar: #EFE5FA`; deepen Ocean `--scrollbar-thumb` (`#a8c2d8`).
  8. Split `'light'` (`→ 'lavender'`) from `'system'` in `appState.svelte.ts:259-264`.
  9. Sync `PALETTES` in `src/lib/types/index.ts` with `src/app.css` and replace swatch `border-black/10` with `var(--border)`.
- **Dependencies:** Phase 1 (`@custom-variant dark` active).
- **Regression Risks & Test Pins:**
  - `layout.test.ts:67-86` (`R2.9–R2.11`) pins Lavender `#ECE0F8`, `#FCF8FE`, `#F1E8FA`, `#9D76F5`, `#FFFFFF`, `#DDD3EE` — confirm Lavender border change (`#9D76F5 → #7c3aed`) and update test pin in lockstep.
  - `phase-2-3-polish.test.ts:71-72` (`CONF-03`) asserts `bg-red-600 hover:bg-red-700` & `bg-red-100 dark:bg-red-500/20` — update when switching `ConfirmModal` to `--status-danger-*`.
  - Keep all `12` existing contrast tests (`phase-2-3-polish.test.ts:266-288`) passing **without** loosening thresholds.
- **Measurable Acceptance Criteria:**
  - New automated Vitest matrix passes across all `6` themes:
    - `--accent-contrast` on `--accent-solid` (or `--accent`) **`>= 4.5:1`** (6/6 pass; up from 1/6 white-on-accent & 3/6 `--accent-contrast`).
    - `--accent-text` on `--bg-statusbar`, `--bg-editor`, and `--bg-card-active` **`>= 4.5:1`** (6/6 pass).
    - `--status-{success,warning,danger,info}-text` on `--bg-statusbar`, `--bg-notelist`, and `--bg-modal` **`>= 4.5:1`** (e.g., `Saved` `2.07–2.16:1 → >= 4.5:1`, `Move to Trash` `3.50–4.36:1 → >= 4.5:1`).
    - Strict monotonic text order `CR(primary) > CR(secondary) > CR(tertiary) >= CR(muted)` on `--bg-editor` (6/6 pass).
    - `--border-card-active` vs `--bg-notelist` **`>= 3.0:1`** (6/6 pass).
    - Ocean `--bg-modal` vs `--bg-input` **`> 1.05:1`** (`1.00:1 → ~1.06:1`).
    - `PALETTES` hex sync unit test = `0` mismatches; `setTheme('light')` resolves to `'lavender'` even when `prefers-color-scheme: dark` is mocked `true`.
    - `0` readable text elements dimmed via `opacity-[0-8]0`.

---

### Phase 3 — Workspace Layout, Overflow & Active-Note State Integrity (`P1`–`P2`)

- **Goal:** Fix all visible responsive wrapping/clipping defects across `1200×800`, `1024×768`, `800×600`, and `800×500`, stabilize splitter resizing, align Sidebar vertical scan lines, remove phantom editor scrollbars, and decouple active-tab metadata from filtered NoteList queries.
- **Findings Resolved (`9`):** `AUD-14`, `AUD-15`, `AUD-16`, `AUD-27`, `AUD-32`, `AUD-33`, `AUD-34`, `AUD-35`, `AUD-46`.
- **Exact Target Files:**
  - [src/app.css](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) (`.editor-panel` `container-type: inline-size`, `StatusBar` `@container` rules, `[role="tab"]:focus-visible`, `<=1100px` `--notelist-min-width: 240px`, `.editor-content-container .ProseMirror` flex-fill replacing `min-height: 500px`, single-source `<=820px` editor padding)
  - [src/lib/components/layout/StatusBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/StatusBar.svelte) (`whitespace-nowrap shrink-0`, `.statusbar-word-separator` on `:39`)
  - [src/lib/components/layout/TabBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TabBar.svelte) (`padding: 6px 4px` track, `min-w-[96px]` narrow, active-tab `scrollIntoView` inside `ResizeObserver`)
  - [src/lib/components/layout/Toolbar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte) (`:84-88` use `openNoteRecords`, edge-fade gradient signifiers, optional `WrapText` deduplication pending approval)
  - [src/lib/components/layout/Editor.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte) (`:521-533` cached metadata + omit null folder fallback, `:593` divider rhythm, `:599` remove `min-h-[500px]`)
  - [src/lib/components/layout/Sidebar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte) (`:279-600` unified `h-8 px-3 gap-2` + `16px` icon slot, `:296` `{appState.allCount}`)
  - [src/lib/components/layout/NoteList.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte) (`:139-140` `gap-2 min-w-0`, `:354-359` trash footer gap & accurate copy)
  - [src/routes/+page.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte) (`:43-58` DOM-measured gutter & sidebar width + dynamic viewport upper clamp + unmount cleanup)
  - [src/lib/stores/appState.svelte.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts) (`openNoteRecords` cache map; unify session restore bounds to `200..380` & `240..480`)
- **Concrete Implementation Steps:**
  1. Add `container-type: inline-size` on `.editor-panel`. Make `StatusBar` items `whitespace-nowrap shrink-0`, add `.statusbar-word-separator` to line `39`, and replace `@media (max-width: 900px)` hiding with `@container` breakpoints (`>=540px` full; `400–539px` hide `Ln/Col`; `<400px` hide backlinks, word count, and separator).
  2. Change `.editor-panel [role="tab"]:focus-visible` to `outline: 2px solid var(--border-focus); outline-offset: -2px;` (preserves `TAB-02`!), lower tab `min-width` to `96px` in narrow containers, and call `activeEl.scrollIntoView({ behavior: 'instant', inline: 'nearest' })` inside `ResizeObserver`.
  3. Add `openNoteRecords: Record<string, Note>` in `appState` synchronized on open, save, pin, lock, rename, restore, and purged on permanent delete; point `Toolbar` & `Editor` metadata lookups to it. Never fall back to `new Date()` for a persisted `note_id`. Omit `'Personal'` when `folder_name` is empty.
  4. Replace `min-height: 500px` (`Editor.svelte:599` & `app.css:929`) with flex-fill (`flex: 1 1 auto; min-height: 0;` wrapper + `min-height: 100%` `.ProseMirror`); set header vertical rhythm `title mb: 8px`, `meta mb: 12px`, `divider mb: 20px`.
  5. Standardize Sidebar Quick Access, Folders, and Tags rows to `h-8 px-3 gap-2` with centered `16px` icon/dot slot; fix `:296` to `{appState.allCount}`.
  6. Fix `@media (max-width: 1100px)` `--notelist-min-width: 240px` (increasing `800px` slack from `6px → 16px` with `6px` gutters or `8px` with `8px` gutters); update `onMouseMoveSplitter` to read rendered widths via `getBoundingClientRect()` & `getComputedStyle()`, dynamically clamping against `workspaceWidth - editorMin - siblingMin - gutters`; unify session restore clamps (`200..380`, `240..480`).
  7. Add `gap-2 min-w-0` on NoteList header & update `trash-summary-footer` copy (`"Use card icons or menu"`).
  8. Add edge-fade gradients beside `Toolbar` scroll chevrons; remove redundant `WrapText` from `Toolbar` *only if explicitly approved* (reclaiming `32px`; update `CORR-11` simultaneously).
- **Dependencies:** Phase 1.
- **Regression Risks & Test Pins:**
  - Verify `container-type: inline-size` on `.editor-panel` does not change flex sizing (`flex: 1 1 0%`) or clip popovers (none live inside `.editor-panel`).
  - Confirm clicking empty space beneath a 2-line note still focuses the end of ProseMirror (`Editor.svelte:426-432`).
  - Verify `TAB-02`, `CORR-02`, `CORR-05`, `CORR-08`, `CORR-10`, `CORR-11` stay green.
- **Measurable Acceptance Criteria:**
  - `StatusBar` line height / rendered rects confirm **1 single line** (`scrollHeight <= 32px`, `0` wrapped labels) at `1200×800`, `1024×768`, `800×600`, `800×500`, AND `0` orphaned separators; collapsing both sidebars at `800×600` restores full `StatusBar` metrics (`788px > 540px`).
  - `[role="tab"]:focus-visible` renders **all 4 outline sides intact** (top/bottom/left/right visible) in native screenshot.
  - Active tab `×` close button stays `100%` within `[scrollLeft, scrollLeft + clientWidth]` after resizing `1200×800 → 800×600`.
  - Switching to `Recently Deleted` preserves all `5` right toolbar actions and unchanged note edit date (`November 26`, not `December 6`).
  - 2-line note exhibits **`scrollHeight <= clientHeight` (`0px` phantom overflow)** at `1200×800`, `1024×768`, `800×600`, and `800×500`.
  - Sidebar text labels across Quick Access, Folders, and Tags share identical computed `left` coordinate (`±0px`); `All Notes` displays `0` when active vault has `0` notes and Trash has `2`.

---

### Phase 4 — Global Feedback, Settings Wiring & Critical Workflows (`P1`–`P2`)

- **Goal:** Make every visible setting honest, close the locked-note open-tab exposure, eliminate silent IPC failures via a lightweight toast/undo system, fix search/FindReplace lifecycles, harden confirmation queueing, and unify modal bounds & menu clamping.
- **Findings Resolved (`13`):** `AUD-06`, `AUD-07`, `AUD-13`, `AUD-19`, `AUD-21`, `AUD-22`, `AUD-23`, `AUD-25`, `AUD-28`, `AUD-36`, `AUD-37`, `AUD-38`, `AUD-47`.
- **Exact Target Files:**
  - **New:** `src/lib/components/layout/ToastHost.svelte` (lightweight accessible non-blocking toast stack using `--status-*` tokens)
  - [src/lib/stores/appState.svelte.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts) (toast queue + `pushToast`/`dismissToast`, IPC catch notifications, soft-delete Undo action, `density` state, `init()` post-session `loadNotes()`, `dbConnected` flag, `isSearching` `finally` + request ID, clear `searchQuery` on view switch, `resolveConfirm()` queue/connected-invoker fix)
  - [src/lib/types/index.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/types/index.ts) (optional `density?: 'compact' | 'comfortable' | 'spacious'` on `SessionState`)
  - `src-tauri/src/` session struct (add `#[serde(default)]` `density: Option<String>` if persisted in Rust SQLite session JSON)
  - [src/routes/+page.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte) (mount `<ToastHost />`, add `Ctrl+,` Settings shortcut, shared shortcut registry)
  - [src/lib/services/ipc.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/services/ipc.ts) (`:368` remove hardcoded `'C:\\Users\\[LOCAL_USER]\\Documents\\Notebox'` fallback in `safeInvoke('get_vault_path', ...)`)
  - [src/lib/components/modals/SettingsModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte) (wire `density`, remove `C:\Users\[LOCAL_USER]\...` fallback, use `appState.allCount`, accurate debounce badge, live `dbConnected` status, `Copy Path` error/disabled handling, sync shortcuts + `py-0.5` + `line-height: 1.7`)
  - [src/lib/components/layout/Editor.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte) (`$effect` reactive `fontSize` via `--editor-font-size`, `findText()` returning `{ total, current }` with ProseMirror match decoration without `.focus()` steal)
  - [src/lib/components/layout/FindReplace.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/FindReplace.svelte) (live `"2 of 5"` / `"No matches"`, container `Escape`, disable Replace when empty, flex-grow inputs replacing `md:w-48`, Find-only vs Find+Replace mode)
  - [src/lib/components/modals/PasswordModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte) (close/redact matching open tab on lock, `<form onsubmit>`, Show/Hide password toggle, human error mapping, submitting spinner + disable Submit & Cancel, `'Untitled Note'` fallback)
  - [src/lib/components/modals/ConfirmModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ConfirmModal.svelte) (track `confirmOptions` in `$effect` + `clearTimeout` cleanup, `.modal-dialog-surface`)
  - [src/lib/components/modals/ExportModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ExportModal.svelte) (try/catch + toast, HTML-escape `tab.title`, disable when `!activeTab`, remove unused `noteService` import, `bg-black/45`, `.modal-dialog-surface`)
  - [src/lib/components/layout/NoteList.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte) (contextual empty states + `Clear Search` CTA, remove duplicated `"This cannot be undone."` suffix)
  - [src/lib/components/layout/Sidebar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte) (sync search input directly to `appState.searchQuery`, port `fixed` + `ResizeObserver` clamping & window `Escape` to Tag menu, `.modal-dialog-surface` on inline tag modals, `isDeletingTag` guard + inline `role="alert"` + singular pluralization)
  - [src/app.css](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) (`:root[data-density="..."]` rules, shared `.modal-dialog-surface`, remove hardcoded `font-size: 15px` at `:931`, ProseMirror search-match decoration styles)
- **Concrete Implementation Steps:**
  1. Implement `ToastHost.svelte` (`bottom-12 right-4`, `role="status"` / `role="alert"`, auto-dismiss + manual close + optional `Undo` button) and wire all `12+` silent `catch` blocks and `Move to Trash` soft-delete.
  2. Wire `data-density` on `<html>` driven by `appState.density` + backward-compatible `SessionState` persistence; wire reactive `--editor-font-size` in `Editor.svelte`; re-run `await this.loadNotes()` in `appState.init()` after restoring saved filters.
  3. On `noteService.lockNote()`, save or warn if open tab is dirty, then immediately close/clear any matching `appState.tabs` entry so decrypted text never lingers on screen. Finish `PasswordModal` form/toggle/error-mapping/loading locks.
  4. Replace `C:\Users\[LOCAL_USER]\Documents\Notebox` fallbacks in both `SettingsModal.svelte:515` and `src/lib/services/ipc.ts:368` with `''` / `'Not configured'`; switch `Total Notes` to `appState.allCount`; fix `Active (400ms)` & `Connected & Verified`; guard `Copy Path`.
  5. Apply `.modal-dialog-surface` (`max-width: min(<size>, calc(100vw - 32px)); max-height: calc(100dvh - 32px); overflow-y: auto;`) and standardize `24px` (`p-6`) padding across all modals.
  6. Update `executeSearch()` (`appState.svelte.ts:399`) with monotonic `requestId` + `finally { this.isSearching = false }`; clear `searchQuery` on folder/smart-folder/tag selection; render view-specific empty states (`Clear Search` on Search).
  7. Wire `FindReplace` live match counts, non-focus-stealing `Enter` stepping via ProseMirror decoration, bar-level `Escape`, empty-query disabled buttons, and responsive flex inputs (`<= 2` rows at `320px`).
  8. Fix `ConfirmModal` queued `$effect` & detached-invoker fallback; deduplicate `"This cannot be undone."`; port `clampContextMenu` to Sidebar tag menu; add `isDeletingTag` + pluralization; fix `ExportModal` HTML escaping, backdrop, & toast; extract shared shortcut list + add `Ctrl+,` + fix `py-0.2 → py-0.5` + `line-height: 1.7`.
- **Dependencies:** Phase 1 (active padding) & Phase 2 (`--status-*` tokens for toasts/badges).
- **Regression Risks & Test Pins:**
  - Verify `cargo test` passes with old session JSON lacking `density` (`#[serde(default)]`).
  - Check `phase-2-3-polish.test.ts` assertions `SETT-01..04`, `SC-01..03` (shortcut count if asserted as `21 → 25`), `CONF-08`, `F-DIA-08`, and `NoteList.svelte:18` contract comment.
  - Check `zoom.test.ts` / `zoom-isolation.test.ts` after reactive `--editor-font-size` change.
- **Measurable Acceptance Criteria:**
  - Switching `Compact` / `Comfortable` / `Spacious` mutates `document.documentElement.dataset.density`, visibly shifts computed nav row height (`28 / 32 / 36px`), and persists across reload.
  - Moving Editor Font Size slider `15 → 20` immediately changes computed `.ProseMirror` `fontSize` to `20px` without reload and persists across reload.
  - Startup view `'pinned'` loads **only** pinned notes after reload.
  - Locking an already-open note removes/redacts its tab in `0` frames after IPC success (`0` decrypted chars visible).
  - Triggering mocked IPC failure renders visible toast (`role="alert"`) — `0` silent error paths.
  - Pressing `Enter` 3× in `FindReplace` keeps `document.activeElement === findInput` and updates `"1 of N" → "2 of N" → "3 of N"`; bar height at `800×500` `<= 76px` (`Find+Replace`) / `<= 44px` (`Find-only`).
  - `grep "[LOCAL_USER]" src/` returns **0 matches**.
  - `appState.isSearching` returns to `false` after both resolved and rejected searches.

---

### Phase 5 — Accessibility, Keyboard Operability & Focus Architecture (`P1`–`P2`)

- **Goal:** Achieve complete keyboard-only operability, consistent high-visibility theme focus rings, reliable focus trapping/restoration, WCAG 2.2 AA `24×24px` target sizes, valid ARIA semantics, live-region status announcements, reduced-motion support, and keyboard-visible tooltips.
- **Findings Resolved (`12`):** `AUD-08`, `AUD-09`, `AUD-10`, `AUD-11`, `AUD-12`, `AUD-17`, `AUD-18`, `AUD-20`, `AUD-29`, `AUD-30`, `AUD-31`, `AUD-45`.
- **Exact Target Files:**
  - **New:** `src/lib/actions/dialog.ts` (shared Svelte dialog action: `Tab` trap w/ `:not([disabled])` + drift recovery, window `Escape` w/ `stopPropagation`, autofocus target, invoker capture/restore)
  - **New:** `src/lib/components/ui/Tooltip.svelte` (or lightweight action: hover + `focus-visible`, `Escape`-dismissible, `role="tooltip"`)
  - [src/app.css](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) (global `@layer base` `:focus-visible`, `:focus-within` search wrappers, `@media (prefers-reduced-motion: reduce)`, property-scoped transitions)
  - [src/routes/+page.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/routes/+page.svelte) (`appState.hasOpenModal` guard in `handleKeydown`, keyboard-resizable splitters `tabindex="0"` + `ArrowLeft`/`ArrowRight` ±16px + `Home` + `aria-label`/`min`/`max`)
  - [src/lib/stores/appState.svelte.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/stores/appState.svelte.ts) (`hasOpenModal` getter tracking all modals including `exportModalOpen` and inline tag modals)
  - [src/lib/components/modals/ExportModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ExportModal.svelte) & [src/lib/components/modals/PasswordModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/PasswordModal.svelte) (attach shared `dialog` action, `aria-labelledby`/`describedby`, `aria-label="Close dialog"` on `X`, `role="alert"` + `aria-invalid` on errors)
  - [src/lib/components/modals/ConfirmModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ConfirmModal.svelte) (`aria-describedby` pointing to full body wrapper including `detail` & destructive banner)
  - [src/lib/components/modals/SettingsModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte) (attach `dialog` action, replace `<main>` with `<div>`, add labels + `aria-valuetext` on slider, `aria-pressed` on options, `role="status"` on filter count, `32×32px` close `X`)
  - [src/lib/components/layout/TitleBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TitleBar.svelte) (drop `role="region"` from `<header>`, remove duplicate `onkeydown` at `:214`, restore focus on theme select & `Escape`, `aria-expanded`/`aria-haspopup` on trigger, `aria-pressed` on toggles, roving arrow nav in Theme Picker)
  - [src/lib/components/layout/Sidebar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Sidebar.svelte) (move actions from `onmousedown` to `onclick` on `:397, :513, :531, :545`, add `aria-label` on all inputs/icon buttons, named `TAG_COLORS`, `aria-current` on smart folders, `role="alertdialog"` on `Delete Tag`, flatten nested buttons in Folder rows mirroring Tag rows `:560-600`, `Space` key handler, `>=24×24px` targets, roving arrow nav in Tag menu)
  - [src/lib/components/layout/NoteList.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte) (replace overlaid `opacity-0` Sort `<select>` with theme-aware accessible menu button showing active sort checkmark, flatten nested buttons on cards, add focus-reveal sibling `⋯` menu button + `Shift+F10`/`ContextMenu`, `Space` key handler, `role="menuitem"`/`separator`, pass card element as `invokerElement` before `confirm()`, `>=24×24px` trash `Restore`/`Delete` targets, remove duplicate menu `onkeydown`)
  - [src/lib/components/layout/TabBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TabBar.svelte) (`role="tablist"`, flatten nested tab close `<button>`, `group-focus-within:opacity-70`, `Space` & `ArrowLeft`/`ArrowRight` roving tab nav)
  - [src/lib/components/layout/Toolbar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Toolbar.svelte) (`aria-label="Text style"` on `<select>`, `aria-pressed` on pinned toggles)
  - [src/lib/components/layout/FindReplace.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/FindReplace.svelte) (`aria-label` on inputs & Prev/Next/Close buttons, `>=24×24px` targets, focus restore on close)
  - [src/lib/components/layout/StatusBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/StatusBar.svelte) (`role="status" aria-live="polite"` on save status, `aria-pressed` on wrap toggle, `>=24×24px` zoom `-/+` buttons)
  - [src/lib/components/layout/Editor.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte) (`aria-label="Note title"` on title field)
- **Concrete Implementation Steps:**
  1. Build `src/lib/actions/dialog.ts` and adopt across all 6 modal dialogs; unify `<svelte:window>` `Escape` with `stopPropagation()`.
  2. Add global `@layer base` `:focus-visible` (excluding `.ProseMirror`) and `:focus-within` rings on composite search wrappers.
  3. Guard `+page.svelte` `handleKeydown` with `if (appState.hasOpenModal) return;` (preserving native text editing keys inside inputs).
  4. Convert `onmousedown`-only Sidebar buttons to `onclick` (retaining `onmousedown={(e) => e.preventDefault()}` strictly for blur prevention).
  5. Replace `NoteList` overlaid Sort `<select>` with a single theme-aware menu button (`aria-haspopup="menu"`, `aria-expanded`, checkmarked active option, tooltip `"Sort: <Active>"`).
  6. Enforce explicit `min-w-6 min-h-6` (`>=24×24px`) on all compact icon buttons & color swatches, `28×28px` on header actions, `32px` on menu rows & close `X`, `36px` on modal CTAs.
  7. Flatten nested interactive buttons in `NoteList` cards, `Sidebar` folder rows, and `TabBar` tabs using the verified sibling pattern from `Sidebar.svelte:560-600`; add `⋯` keyboard trigger for `NoteList` menu.
  8. Add missing ARIA roles/states (`aria-pressed`, `aria-expanded`, `aria-current`, `role="tablist"`, `role="menuitem"`, `role="alertdialog"`), drop duplicate `<main>` and `<header role="region">`, wire all missing labels + named `TAG_COLORS`, and add `role="alert"` / `role="status"` live regions (debouncing filter count `300ms`).
  9. Add `@media (prefers-reduced-motion: reduce)` and replace critical icon-only `title` attributes with `Tooltip.svelte` (`hover` + `focus-visible`).
- **Dependencies:** Phases 1, 3, and 4.
- **Regression Risks & Test Pins:**
  - Verify `CORR-12` (Theme Picker & Context Menu `Escape`) after removing duplicate element `onkeydown` handlers.
  - Check DOM selectors `.editor-panel [role="tab"]` & `.notelist-card-item` (`TAB-02`, `layout.test.ts`) after flattening nested buttons.
  - Confirm `Restore` (`24px`) + `Delete` (`24px`) + `4px` gap fit cleanly beside note titles at `240px` NoteList min-width.
  - Confirm `Ctrl+C`/`Ctrl+V`/`Ctrl+A` continue working inside `PasswordModal` and `SettingsModal` inputs with `hasOpenModal === true`.
- **Measurable Acceptance Criteria:**
  - **0** interactive controls below `24×24px` (computed `rect.width >= 24 && rect.height >= 24` across TitleBar, Sidebar, NoteList, TabBar, Toolbar, FindReplace, StatusBar, and all 6 modals).
  - **0** nested interactive elements (`button button`, `[role="button"] button`, `[role="tab"] button`).
  - **0** unlabeled inputs, selects, or icon buttons (`computed accessible name !== ""`).
  - **100%** of 6 modals + Theme Picker + Note/Tag menus pass automated/CDP check: mouse open → `Escape` closes → `document.activeElement` restored to invoker (or next sibling card if deleted).
  - Pressing `Ctrl+K`, `Ctrl+W`, `Ctrl+N`, `Ctrl+P` while any modal is open produces **0** background mutations or focus escapes.
  - `Duplicate Note`, Sort, New Tag creation (including color swatch selection), and splitter resizing succeed **100% keyboard-only** (mouse unplugged).
  - `matchMedia('(prefers-reduced-motion: reduce)')` stops `scroll-smooth`, `active:scale-95`, and animations while keeping `.transition-none` (`CORR-08`).

---

### Phase 6 — Design-System Token, CSS & Typography Consolidation (`P2`)

- **Goal:** Eliminate CSS technical debt, expose authoritative 4px tokens through Tailwind v4 `@theme inline`, remove dead/duplicate rules, replace dead animation classes, tame inline-style sprawl, and unify the UI typography scale.
- **Findings Resolved (`3`):** `AUD-42`, `AUD-43`, `AUD-44`.
- **Exact Target Files:**
  - [src/app.css](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) (`@theme inline`, merge duplicate `:root`/`.note-metadata-line`/`footer`/`@media` blocks, remove 4 dead `.h-10` selectors, snap off-4px values to Section 13 spec, replace hardcoded shadows `:851, :1062` with `--shadow-*`, add reduced-motion `@keyframes modal-enter`)
  - [src/lib/components/modals/ConfirmModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/ConfirmModal.svelte) (replace dead `animate-in fade-in zoom-in-95` with CSS `@keyframes`)
  - Component `.svelte` files (incrementally swap `outline-none → outline-hidden`, eliminate fractional `text-[9.5/10.5/11.5px]` and `<10px` UI text, replace repetitive inline `style=` where `@theme inline` applies, map `shadow-*` to theme-aware `--shadow-*`)
  - [docs/uiux/03_DESIGN_SYSTEM.md](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/docs/uiux/03_DESIGN_SYSTEM.md) (sync `--tabbar-height: 44px`, add `--panel-header-height: 44px`, document `@theme inline`, `data-density`, semantic status/border tokens, updated palette hexes, and 6-step type scale)
  - [src/lib/utils/layout.test.ts](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/layout.test.ts) (sync literal padding regexes `10px → 12px`, `10px 12px → 12px`, `28px 40px 48px → 32px 40px 48px` if snapped to 4px grid, and remove legacy `--bg-notelist-*` only after updating `R2.10`)
- **Concrete Implementation Steps:**
  1. Confirm via `grep` that `markdown.ts` does **not** emit `.note-callout` or `.note-hero-banner` before pruning lines `641-653, 665-672`.
  2. Delete the 4 dead `.h-10` selectors (`:787, :855, :935, :996`) and merge duplicate `:root`, `.note-metadata-line`, `.editor-panel footer`, `.ProseMirror` `line-height`, and `@media (max-width: 900px)` blocks. Fix Warm Paper `"Default"` comment (`:51`).
  3. Expose core 4px spacing, 5-step radii, bar heights, and semantic colors via `@theme inline`; remove truly dead unreferenced custom properties (keeping `0` undefined `var()` refs).
  4. Replace hardcoded shadows (`:851, :1062`) with `var(--shadow-card)` / `var(--shadow-sm)` and wire `--shadow-md` / `--shadow-lg` onto popovers & modals.
  5. Replace dead `animate-in fade-in zoom-in-95` with a crisp `140ms` `@keyframes` modal reveal gated by `prefers-reduced-motion`.
  6. Swap `10` `outline-none` usages to `outline-hidden` so Windows High Contrast Mode keeps outlines.
  7. Consolidate UI typography to the 6-step scale (`10 / 11 / 12 / 14 / 16 / 28–30px`); remove all `.5px` fractional sizes.
  8. Update `docs/uiux/03_DESIGN_SYSTEM.md` to match runtime 1:1.
- **Dependencies:** Phases 1–5 complete so token refactoring does not collide with active functional/a11y diffs.
- **Regression Risks & Test Pins:**
  - `layout.test.ts:38, 44, 54, 74-75` and `phase-2-3-polish.test.ts:226` (`SC-01` `shortcut-list shadow-2xs`). Update in lockstep only where values intentionally move onto the 4px grid.
- **Measurable Acceptance Criteria:**
  - Unused CSS custom properties reduced from **`34 / 85 (40.0%)` → `0`**.
  - Undefined `var(--*)` references = **`0`**.
  - Duplicate `:root` / `.note-metadata-line` / `footer` / `@media (max-width: 900px)` / dead `.h-10` selectors = **`0`**.
  - Distinct UI `text-*` size classes reduced from **`13` → `<= 6`** (zero `.5px` fractional values).
  - Dead `animate-in` / invalid `py-0.2` class strings = **`0`**.
  - `03_DESIGN_SYSTEM.md` matches `src/app.css` token values `100%`.

---

### Phase 7 — Micro-Polish, Ergonomics & Isolated-Vault Verification (`P3` + Unverified States)

- **Goal:** Finish low-severity visual craft items, implement optional ergonomics refinements, verify hypotheses (`AUD-57`), and close **all** previously unverified visual, runtime, and assistive-technology states (`AUD-56`, `AUD-58`) using a **disposable isolated test vault**.
- **Findings Resolved (`9`):** `AUD-49`, `AUD-50`, `AUD-52`, `AUD-53`, `AUD-54`, `AUD-55`, `AUD-56`, `AUD-57`, `AUD-58`.
- **Exact Target Files:**
  - [src/lib/components/layout/NoteList.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/NoteList.svelte) (`:71-77` strip raw `- [ ]`/`- [x]` in `cleanPreview()`, `:327` `📁` → `<Folder size={11} />`)
  - [src/lib/components/layout/StatusBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/StatusBar.svelte) (`:52` `🔗` → `<Link2 size={12} />`)
  - [src/lib/components/layout/TitleBar.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/TitleBar.svelte) (`:81-117` `group-focus-within/dots:opacity-100`, `:138` preserve `data-tauri-drag-region` drag across centered title)
  - [src/lib/components/modals/SettingsModal.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/modals/SettingsModal.svelte) (`:125-136` autofocus active category rail button instead of Close `X`, `:328-330, :380-396` single `1.5px` selected card border, `:688-706` wire `@tauri-apps/plugin-opener` `openUrl()` + `var(--accent-text)`)
  - [src/lib/components/layout/Editor.svelte](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/components/layout/Editor.svelte) & [src/app.css](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.css) (optional readable-width `max-width: 780px` toggle in Editor settings; auto-sizing wrapping `<textarea rows="1">` note title scaling to `24px` at `<=820px`)
  - [src/app.html](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/app.html) (`:7` `<title>Notebox</title>`)
  - [package.json](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/package.json) (`:34` remove unused `lucide-svelte` dependency after confirming `0` imports)
  - `src-tauri/capabilities/` (verify opener URL permission if wiring `openUrl()`)
- **Concrete Implementation Steps:**
  1. Update `cleanPreview()` to convert task checkboxes to clean `☐ ` / `☑ ` (or `· `) markers; add unit tests for `[ ]`, `[x]`, `[X]`, and narrow wrap.
  2. Replace `border + ring-1 + ring-offset-1` on selected Settings Appearance cards/pills with single `border-[1.5px] border-[var(--border-card-active)]`.
  3. Swap `🔗` and `📁` emojis for `@lucide/svelte` `<Link2 size={12} />` and `<Folder size={11} />` (`aria-hidden="true"`); harmonize icon sizes onto `12 / 14 / 16 / 20px`; uninstall unused `lucide-svelte`.
  4. Keep TitleBar center title draggable; reveal macOS traffic-light glyphs on `group-focus-within/dots:opacity-100` (keep macOS aesthetic unless platform-native Windows controls are explicitly requested); change `src/app.html:7` to `<title>Notebox</title>`.
  5. Autofocus the active left-rail category when opening `SettingsModal`; wire `openUrl()` on About external links with `var(--accent-text)`.
  6. Add auto-wrapping note title `<textarea rows="1">` (preserving `Enter`-to-body jump) and optional `Readable prose width (780px)` setting (preserving left-aligned `editor-no-wrap`).
  7. **Execute Isolated-Vault Native Verification & AT Protocol (Section 5 below)** — testing hypotheses `AUD-57` (CSS `zoom` at `125%–200%` inside `800×600`, WebView2 client export download) and archiving screenshots for every `AUD-58` state!
- **Dependencies:** Phases 1–6.
- **Regression Risks:**
  - Verify `Enter` inside `<textarea>` note title still moves cursor to body without inserting a newline (`Editor.svelte:486-493`).
  - Keep `layout.test.ts` `R2.7` (no `min-w-max`) and `zoom*.test.ts` green.
- **Measurable Acceptance Criteria:**
  - `0` Unicode emoji characters rendered as UI chrome; `0` `lucide-svelte` entries in `package.json`.
  - Dragging directly on the centered TitleBar note title moves the frameless Tauri window.
  - `cleanPreview("- [ ] item - [x] done")` outputs `0` raw `[ ]` / `[x]` tokens.
  - About external links open cleanly in default system browser (`0` blocked popups or in-app navigation hijacks).
  - `100%` of `AUD-58` states captured in isolated-vault native screenshots (`Empty Recently Deleted`, all 6 Settings tabs, `ExportModal`, `PasswordModal`, `FindReplace`, Tag Menu, `Edit/Delete Tag`, rich ProseMirror blocks across dark/light themes, collapsed panels, `wordWrap = false`, Windows light OS + dark theme, live `fontSize` & `zoom` checks, plus NVDA/Narrator pass log).

---

## 4. Regression Test-Pin Coordination Matrix

| Test File & Line | Test ID | Currently Asserts | Affected Phase | Required Action |
|---|---|---|---|---|
| [layout.test.ts:29-34](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/layout.test.ts#L29-L34) | `R2.2` | `px-3`, `space-y-4` strings in `Sidebar.svelte` | Phase 1 / 3 | Stays green; add computed-style or unlayered-reset negative test |
| [layout.test.ts:38-45](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/layout.test.ts#L38-L45) | `R2.3–R2.4` | Literal `padding: 10px` & `10px 12px` in `app.css` | Phase 6 | Update in lockstep when snapping to `12px` / `var(--d-card-pad)` |
| [layout.test.ts:54-55](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/layout.test.ts#L54-L55) | `R2.6` | Literal `padding: 28px 40px 48px` in `app.css` | Phase 6 | Update in lockstep when snapping to `32px 40px 48px` / `var(--d-editor-pad)` |
| [layout.test.ts:67-86](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/layout.test.ts#L67-L86) | `R2.9–R2.11` | Lavender hex pins (`#ECE0F8`, `#FCF8FE`, `#F1E8FA`, `#9D76F5`, `--bg-notelist-*`) | Phase 2 / 6 | Confirm Lavender visual change with user, update pin in lockstep |
| [phase-2-3-polish.test.ts:60](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts#L60) | `CONF-01` | `padding: 24px` in `ConfirmModal.svelte` | Phase 1 / 6 | Keep `24px` (if moved to `.modal-dialog-surface`, update assertion to verify `24px` class/rule) |
| [phase-2-3-polish.test.ts:71-72](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts#L71-L72) | `CONF-03` | `bg-red-600 hover:bg-red-700`, `bg-red-100 dark:bg-red-500/20` | Phase 2 | Update to verify `--status-danger-*` tokens + contrast `>= 4.5:1` |
| [phase-2-3-polish.test.ts:201](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts#L201) | `SETT-02` | `font-size: {appState.fontSize}px` in `SettingsModal.svelte` | Phase 4 | Preserve + add live `Editor.svelte` reactive `fontSize` test |
| [phase-2-3-polish.test.ts:226](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts#L226) | `SC-01` | `class="shortcut-list shadow-2xs"` + row divider | Phase 4 / 6 | Keep intact (or sync if shadow migrated to `--shadow-xs`) |
| [phase-2-3-polish.test.ts:255-259](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts#L255-L259) | `TAB-02` | `.editor-panel [role="tab"]:focus-visible` + `outline: 2px solid var(--border-focus)` | Phase 3 / 5 | Keep exact selector & `outline`; adjust `outline-offset: -2px` |
| [phase-2-3-polish.test.ts:261-263](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts#L261-L263) | `TITLE-01` | `w-7 h-7 ... hover:bg-black/5` | Phase 1 / 2 | Preserved automatically by `@custom-variant dark` |
| [phase-2-3-polish.test.ts:266-288](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/phase-2-3-polish.test.ts#L266-L288) | `P2 Contrast` | 12 tests (`6 themes × tertiary/muted >= 4.5:1`) | Phase 2 | Keep `100%` passing; expand with `--accent-contrast`, `--accent-text`, `--status-*`, and monotonic order |
| [fidelity-corrections.test.ts:19-21,76,86-88](file:///C:/Users/[LOCAL_USER]/.gemini/antigravity/scratch/noteflow/src/lib/utils/fidelity-corrections.test.ts#L19-L21) | `CORR-01..12` | `44px` header, `.transition-none`, `240px` min-width, toolbar pin, global `Escape` | Phase 3 / 5 | Keep all passing; only update `CORR-11` button count if `WrapText` removal is approved |

---

## 5. Isolated Test-Vault Visual & Assistive-Technology Verification Protocol

Run after each major milestone (full sweep at the end of **Phase 7**) using a **separate temporary vault path** (never mutating the user's SQLite database):

1. **Automated Build & Unit Gate:**
   - `npm test` → all suites pass (`0` failed, `0` skipped)
   - `npm run check` → `0` errors, `0` warnings
   - `npm run build` → exit `0`
   - `cargo test --manifest-path src-tauri/Cargo.toml` → all backend tests pass (when `src-tauri/` touched)
   - `git diff --check` → exit `0`
2. **Native WebView2 Visual Capture Matrix (`notebox.exe` via CDP `--remote-debugging-port=9222`):**
   - **6 Themes × `1200×800`:** `warm-paper`, `midnight`, `forest`, `ocean`, `lavender`, `sunset` — under **BOTH** Windows Dark Mode AND Windows Light Mode (`emulateMediaFeatures` `prefers-color-scheme: light` & `dark`).
   - **4 Viewports:** `1200×800`, `1024×768`, `800×600`, `800×500` (3-panel open, Sidebar collapsed, both collapsed, wide persisted widths `380/480` flex-shrink).
   - **All 6 Settings Categories:** `General`, `Appearance` (3 densities), `Editor` (live `fontSize` `12/15/20px`), `Storage`, `Shortcuts` (full / filtered / 0-match), `About` (external link click).
   - **All Floating UI & Previously Uncaptured States:** `ConfirmModal` (destructive, non-destructive, queued 2×), `ExportModal`, `PasswordModal` (`lock` on open tab, `unlock`, `remove_lock`, validation error), `FindReplace` (`1200×800` & `800×500`), `Theme Picker`, `Note Context Menu`, `Tag Context Menu` + expanded color picker, `Edit Tag`, `Delete Tag`, `ToastHost` (IPC error + soft-delete `Undo`).
   - **Application States (Isolated Vault):** Empty All Notes, Empty Search (`Clear Search` CTA), **Empty Recently Deleted** (`0` trashed notes), Populated Recently Deleted, Pinned Note, Locked Note, Checklists, `wordWrap = false` horizontal scroll, Zoom `125% / 150% / 200%` at `800×600`, and Rich ProseMirror Fixture (`<mark>`, `<blockquote>`, `<table>`, `<pre>/<code>`, `taskList`, `.wiki-link`, `<img>`) in 1 light + 1 dark theme.
3. **Screen-Reader & Keyboard-Only Script (Windows Narrator or NVDA):**
   - Tab completely through `TitleBar → Sidebar → NoteList → TabBar → Toolbar → Editor → StatusBar` without a mouse; confirm every label, state (`pressed`/`expanded`/`current`), and visible focus ring.
   - Create inline tag + pick named color swatch using keyboard only (`Enter`/`Space`).
   - Change Sort order, open card `⋯` menu, trigger `Duplicate Note`, resize both splitters via `ArrowLeft`/`ArrowRight`.
   - Open `ConfirmModal`, `SettingsModal`, `ExportModal`, `PasswordModal`: confirm role announcement (`dialog`/`alertdialog`), title + description read, `Tab`/`Shift+Tab` stays trapped, `Ctrl+K`/`Ctrl+W` blocked, `Escape` dismisses and restores focus.
   - Trigger `PasswordModal` invalid input, note save (`Saving... → Saved`), and shortcut filter change: confirm live-region announcements without focus steal.

---

## 6. Complete Finding-to-Phase Traceability (`58 / 58`)

- **Phase 1 (2):** `AUD-01`, `AUD-02`
- **Phase 2 (10):** `AUD-03`, `AUD-04`, `AUD-05`, `AUD-24`, `AUD-26`, `AUD-39`, `AUD-40`, `AUD-41`, `AUD-48`, `AUD-51`
- **Phase 3 (9):** `AUD-14`, `AUD-15`, `AUD-16`, `AUD-27`, `AUD-32`, `AUD-33`, `AUD-34`, `AUD-35`, `AUD-46`
- **Phase 4 (13):** `AUD-06`, `AUD-07`, `AUD-13`, `AUD-19`, `AUD-21`, `AUD-22`, `AUD-23`, `AUD-25`, `AUD-28`, `AUD-36`, `AUD-37`, `AUD-38`, `AUD-47`
- **Phase 5 (12):** `AUD-08`, `AUD-09`, `AUD-10`, `AUD-11`, `AUD-12`, `AUD-17`, `AUD-18`, `AUD-20`, `AUD-29`, `AUD-30`, `AUD-31`, `AUD-45`
- **Phase 6 (3):** `AUD-42`, `AUD-43`, `AUD-44`
- **Phase 7 (9):** `AUD-49`, `AUD-50`, `AUD-52`, `AUD-53`, `AUD-54`, `AUD-55`, `AUD-56`, `AUD-57`, `AUD-58`

*(Total mapped: `2 + 10 + 9 + 13 + 12 + 3 + 9 = 58 / 58`. Zero unmapped or duplicated findings.)*
