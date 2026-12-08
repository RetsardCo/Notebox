# Phase 1 Implementation Report — Controlled Cascade, Theme Variant & TitleBar Fix

**Date:** 2026-12-07
**Branch:** `feature/ui-refined-package`
**HEAD:** `312979fd8955d09f1504673d0484158b9907b9b4`
**Scope:** Phase 1 only (`AUD-01`, `AUD-02`, and `TitleBar` traffic-light spacing adjustment)
**Authorized Modified / Created Files:**
- Modified: `src/app.css`, `src/lib/components/layout/TitleBar.svelte`, `src/lib/utils/phase-2-3-polish.test.ts`
- Created: `docs/uiux/20_PHASE_1_IMPLEMENTATION_REPORT.md` (and live native evidence PNGs in `docs/uiux/phase-1-evidence/`)

---

## A. Execution Summary

Phase 1 resolved the two systemic Tailwind CSS v4 foundation defects (`AUD-01` and `AUD-02`) and the latent `TitleBar` traffic-light negative-spacing issue under strict change control:

1. **Pre-Implementation Baseline (`@phase1-qa` Stage A):** Captured 20 native Windows WebView2 screenshots (`window.__TAURI_INTERNALS__` present, real SQLite vault loaded with 3 notes, 2 trash notes, 3 folders, 7 tags) and computed styles/bounding boxes across all 6 themes, 4 viewport sizes (`1200x800`, `1024x768`, `800x600`, `800x500`), and 8 OS-appearance × Notebox-theme combinations. Confirmed host OS Windows Dark Mode (`AppsUseLightTheme = 0`).
2. **Test-First Regression Guard (`src/lib/utils/phase-2-3-polish.test.ts`):** Added three Phase 1 regression assertions (`AUD-01`, `AUD-02`, `TITLE-02`) and verified all 3 failed (`176 passed | 3 failed` across 7 files) prior to editing implementation files.
3. **Minimal Implementation Patches:**
   - `src/app.css`: Added `@custom-variant dark` bound to `[data-theme="midnight|forest|sunset|dark"]` (and descendants) directly beneath `@import "tailwindcss";`, and replaced the unlayered `* { box-sizing: border-box; margin: 0; padding: 0; }` reset with `@layer base { *, *::before, *::after { box-sizing: border-box; } }`.
   - `src/lib/components/layout/TitleBar.svelte`: Replaced `-space-x-1` with `gap-0` on the `.group/dots` traffic-light button wrapper.
4. **Build, Static Checks & Compiled CSS Verification:** `npm test` (`179/179`), `npm run check` (`0` errors, `0` warnings), `npm run build`, standalone `cargo test` (`11/11`), and `git diff --check` all exited `0`. Direct inspection of `build/_app/immutable/assets/0.KGIb_JN9.css` confirmed zero unlayered `*` resets, layered `@layer utilities` spacing rules, and zero `@media (prefers-color-scheme: dark)` rules.
5. **Post-Edit Native Verification (`@phase1-qa` Stage B):** Re-ran the full native WebView2 capture matrix (20 `final_*` PNGs), 8-combo OS × theme verification, 10/10 accessibility/interaction checks, and 12-component visual comparison with **0 Phase 1 regressions**. Initial user session state was restored cleanly and `0` `notebox.exe` processes remain running.

---

## B. AUD-01 Verification — Tailwind v4 Cascade Reset

### Cascade Root Cause
`src/app.css` previously declared an unlayered universal reset at lines 378–382:
```css
* {
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}
```
In CSS Cascade Layers (`tailwindcss` `^4.3.3` via `@tailwindcss/vite` `^4.3.3`), unlayered rules have higher cascade priority than any `@layer` rule—including Tailwind v4's `@layer utilities` (`.p-*`, `.px-*`, `.py-*`, `.m-*`, `.space-y-*`). Consequently, utility padding and margin classes across the app were overridden to `0px` unless overridden by inline `style="padding: ..."` or explicit unlayered component CSS in `src/app.css`.

### Fix Applied (`src/app.css`)
Replaced lines 378–382 with:
```css
@layer base {
  *,
  *::before,
  *::after {
    box-sizing: border-box;
  }
}
```
Tailwind v4 Preflight (`node_modules/tailwindcss/preflight.css`) already provides `box-sizing: border-box; margin: 0; padding: 0; border: 0 solid;` inside `@layer base`, so placing `box-sizing: border-box` inside `@layer base` preserves Preflight reset semantics while restoring normal `@layer utilities` precedence.

### Compiled CSS Proof (`build/_app/immutable/assets/0.KGIb_JN9.css`, 68,152 bytes)
- Unlayered `* { ... }` rule count: `0` (`UNLAYERED_STAR_RESET=False`, `STAR_RULE_COUNT=0`).
- `@layer base` starts at byte offset `4033`: `@layer base{*,:after,:before,::backdrop{box-sizing:border-box;border:0 solid;margin:0;padding:0}...`.
- `@layer utilities` starts at byte offset `7779` (after `@layer base`) and emits spacing utilities including `.p-4{padding:calc(var(--spacing) * 4)}`, `.p-5{padding:calc(var(--spacing) * 5)}`, `.p-6{padding:calc(var(--spacing) * 6)}`, `.px-4{...}`, `.py-2{...}`, `.gap-0{gap:0}`, and `.space-y-4>:not(:last-child)){...}`.

### Computed Style Before → After Table (Live Native WebView2)

| Surface / Metric | Baseline (Before) | Final (After) | Result |
|---|---|---|---|
| **TitleBar** `paddingLeft` / `paddingRight` (`1200x800`) | `0px` / `0px` | `16px` / `16px` | PASS |
| **SettingsModal** `<main>` `padding` (`1200x800`) | `0px 0px 0px 0px` | `24px` (`p-6`) | PASS |
| **SettingsModal** `<aside>` `padding` (`1200x800`) | `0px 0px 0px 0px` | `12px` (`p-3`) | PASS |
| **SettingsModal** (`800x500`) surface bounds & scroll | `768x468` (`16px` inset), overflow `193px`, `scrollTop 120` | `768x468` (`16px` inset), overflow `365px`, `scrollTop 120` | PASS |
| **ExportModal** inner card `padding` / option `height` | `0px` / `31.3px` | `20px` (`p-5`) / `51.3px` | PASS |
| **PasswordModal** inner card `padding` / input `height` | `0px` / `18px` | `20px` (`p-5`) / `34px` | PASS |
| **ConfirmModal** `Cancel` / `Delete` `height` (`padding`) | `18px` (`0px`) / `16px` (`0px`) | `34px` (`8px 16px`) / `32px` (`8px 16px`) | PASS |
| **ThemePicker** (`800x500`) `padding` / row `height` | `0px` / `28.3px` (`withinViewport: true`) | `8px` (`p-2`) / `44.3px` (`withinViewport: true`, overflow `0px`) | PASS |
| **NoteContextMenu** (`1024x768`) `padding` / item `h` | `0px` / `16px` (`clampedWithin8px: true`) | `6px 0px` / `32px` (`clampedWithin8px: true`, `609..760`) | PASS |
| **EmptySearch** container `padding` / `New Note` CTA `height` | `0px` / `16px` (`0px` pad) | `24px` / `32px` (`8px 14px` pad) | PASS |

### All 12 Components Inspected (Read-Only + Live Native)
Inspected `SettingsModal.svelte`, `Sidebar.svelte`, `NoteList.svelte`, `TitleBar.svelte`, `PasswordModal.svelte`, `FindReplace.svelte`, `ConfirmModal.svelte`, `ExportModal.svelte`, `Editor.svelte`, `Toolbar.svelte`, `TabBar.svelte`, and `StatusBar.svelte`. No component defines a conflicting unlayered `<style>` block (the `<style>` string in `ExportModal.svelte:54` is only inside the HTML export template string). Component padding, margin, and `space-y-*` classes now apply uniformly across all 12 components without cascade conflict.

### Limitations
- Only `AUD-01` cascade restoration was performed; component-level spacing/layout enhancements scheduled for Phases 2–7 (such as `ExportModal`/`PasswordModal` `p-5` vs `p-6`, `SettingsModal` scrollability at `800x500` where overflow increased from `193px` to `365px` due to restored `p-6`/`p-4`/`space-y-*`, `FindReplace` wrapping in 3-panel `1200x800`, and `Recently Deleted` sidebar label wrapping at `800x600`) were intentionally left untouched.

---

## C. AUD-02 Verification — `@custom-variant dark` Theme Binding

### Theme Root & Theme IDs Verified
In `src/lib/stores/appState.svelte.ts:257-272`, `applyTheme()` writes `document.documentElement.setAttribute('data-theme', resolved)` on `<html>`:
- **Light themes (`dark:` inactive):** `warm-paper`, `ocean`, `lavender` (plus `light` and `:root:not([data-theme])` fallback).
- **Dark themes (`dark:` active):** `midnight`, `forest`, `sunset` (plus `dark` alias mapped to `midnight` in `appState.svelte.ts:265-266` and `:root[data-theme="dark"]` in `src/app.css:107`).
- Confirmed consistent across `src/lib/types/index.ts` (`PALETTES` `type: 'light' | 'dark'`) and all 6 theme blocks in `src/app.css:52-376`.

### Fix Applied (`src/app.css`)
Added directly under `@import "tailwindcss";`:
```css
@custom-variant dark (&:where([data-theme="midnight"], [data-theme="forest"], [data-theme="sunset"], [data-theme="dark"], [data-theme="midnight"] *, [data-theme="forest"] *, [data-theme="sunset"] *, [data-theme="dark"] *));
```

### Generated CSS Evidence (`build/_app/immutable/assets/0.KGIb_JN9.css`)
- `@media (prefers-color-scheme: dark)` occurrences: **`0`** (`HAS_PREFERS_DARK=False`).
- `.dark\:*` rules emitted: **`22`**, all scoped to `:where([data-theme=midnight],[data-theme=forest],[data-theme=sunset],[data-theme=dark],[data-theme=midnight] *,[data-theme=forest] *,[data-theme=sunset] *,[data-theme=dark] *)` — e.g.:
  - `.dark\:border-red-400\/20:where([data-theme=midnight],[data-theme=forest],[data-theme=sunset],[data-theme=dark],[data-theme=midnight] *,[data-theme=forest] *,[data-theme=sunset] *,[data-theme=dark] *){...}`
  - `.dark\:bg-red-500\/10:where(...)`
  - `.dark\:bg-red-500\/20:where(...)`

### 8 OS-Appearance × Notebox-Theme Matrix (Live Native WebView2 + CDP `Emulation.setEmulatedMedia`)
Host Windows setting: `HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme = 0` (Windows Dark Mode).

**Baseline (Before):** All 4 `os=dark` combos emitted dark-mode classes (`red-300`, `red-400`, `emerald-400`, `blue-400`) even on light themes (`warm-paper`, `ocean`, `lavender`), and all 4 `os=light` combos emitted light-mode classes (`red-600`, `emerald-600`, `blue-600`) even on dark themes (`midnight`, `forest`, `sunset`).

**Final (After):** All 8 combinations strictly follow Notebox's active `data-theme`, completely decoupled from OS `prefers-color-scheme`:

| # | Notebox Theme (`data-theme`) | Emulated OS `prefers-color-scheme` | `Delete All` `color` / `bg` | `ConfirmModal` Icon `color` / `bg` | `SettingsModal` Badges (`Zero lock-in` / `FTS5`) | `TitleBar` Hover Bg (`Toggle Sidebar`) | Result |
|---|---|---|---|---|---|---|---|
| 1 | `warm-paper` (light) | `light` | `oklch(0.577 0.245 27.325)` / `oklab(0.971 ... / 0.7)` | `oklch(0.577 0.245 27.325)` / `oklch(0.936 0.032 17.717)` | `oklch(0.596 0.145 163.225)` / `oklch(0.546 0.245 262.881)` | `oklab(0 0 0 / 0.036–0.044)` (`black/5`) | PASS |
| 2 | `warm-paper` (light) | `dark` | `oklch(0.577 0.245 27.325)` / `oklab(0.971 ... / 0.7)` | `oklch(0.577 0.245 27.325)` / `oklch(0.936 0.032 17.717)` | `oklch(0.596 0.145 163.225)` / `oklch(0.546 0.245 262.881)` | `oklab(0 0 0 / 0.036–0.044)` (`black/5`) | PASS |
| 3 | `midnight` (dark) | `light` | `oklch(0.808 0.114 19.571)` / `oklab(0.637 ... / 0.1)` | `oklch(0.704 0.191 22.216)` / `oklab(0.637 ... / 0.2)` | `oklch(0.765 0.177 163.223)` / `oklch(0.707 0.165 254.624)` | `oklab(0.999994 ... / 0.081–0.088)` (`white/10`) | PASS |
| 4 | `midnight` (dark) | `dark` | `oklch(0.808 0.114 19.571)` / `oklab(0.637 ... / 0.1)` | `oklch(0.704 0.191 22.216)` / `oklab(0.637 ... / 0.2)` | `oklch(0.765 0.177 163.223)` / `oklch(0.707 0.165 254.624)` | `oklab(0.999994 ... / 0.081–0.088)` (`white/10`) | PASS |
| 5 | `forest` (dark) | `light` | `oklch(0.808 0.114 19.571)` / `oklab(0.637 ... / 0.1)` | `oklch(0.704 0.191 22.216)` / `oklab(0.637 ... / 0.2)` | `oklch(0.765 0.177 163.223)` / `oklch(0.707 0.165 254.624)` | `oklab(0.999994 ... / 0.081–0.088)` (`white/10`) | PASS |
| 6 | `ocean` (light) | `dark` | `oklch(0.577 0.245 27.325)` / `oklab(0.971 ... / 0.7)` | `oklch(0.577 0.245 27.325)` / `oklch(0.936 0.032 17.717)` | `oklch(0.596 0.145 163.225)` / `oklch(0.546 0.245 262.881)` | `oklab(0 0 0 / 0.036–0.044)` (`black/5`) | PASS |
| 7 | `lavender` (light) | `dark` | `oklch(0.577 0.245 27.325)` / `oklab(0.971 ... / 0.7)` | `oklch(0.577 0.245 27.325)` / `oklch(0.936 0.032 17.717)` | `oklch(0.596 0.145 163.225)` / `oklch(0.546 0.245 262.881)` | `oklab(0 0 0 / 0.036–0.044)` (`black/5`) | PASS |
| 8 | `sunset` (dark) | `light` | `oklch(0.808 0.114 19.571)` / `oklab(0.637 ... / 0.1)` | `oklch(0.704 0.191 22.216)` / `oklab(0.637 ... / 0.2)` | `oklch(0.765 0.177 163.223)` / `oklch(0.707 0.165 254.624)` | `oklab(0.999994 ... / 0.081–0.088)` (`white/10`) | PASS |

### Limitations
- Native OS `prefers-color-scheme` is used only when `appState.applyTheme('system' | 'light')` resolves the initial theme name (not tested via live OS registry toggle during runtime because CDP `Emulation.setEmulatedMedia` exercises WebView2 media evaluation directly).

---

## D. TitleBar Correction

### Change Summary (`src/lib/components/layout/TitleBar.svelte:81`)
- **Original:** `<div class="flex items-center group/dots h-full py-1 -space-x-1" data-tauri-drag-region="false">`
- **After:** `<div class="flex items-center group/dots h-full py-1 gap-0" data-tauri-drag-region="false">`
- Preserved button dimensions (`w-6 h-6`), order (`Close`, `Minimize`, `Maximize / Restore`), `data-tauri-drag-region` attributes, and click handlers.

### Positions & Overlap Verification (`warm-paper`, `1200x800`)
- **Baseline:** `TitleBar` `paddingLeft: 0px`, `paddingRight: 0px` (due to `AUD-01`); `Close` `left=0..24`, `Minimize` `left=24..48`, `Maximize` `left=48..72` (`0px` overlap only because `* { margin: 0 }` suppressed `-space-x-1`, which otherwise would have overlapped each `24px` button by `4px`).
- **Final:** `TitleBar` `paddingLeft: 16px`, `paddingRight: 16px` (`px-4` restored); `Close` `left=16..40` (`24x24`), `Minimize` `left=40..64` (`24x24`), `Maximize` `left=64..88` (`24x24`); `overlapCloseMinPx: 0`, `overlapMinMaxPx: 0`.
- **Screenshot Evidence:** `baseline_workspace_warm-paper_1200x800.png` vs `final_workspace_warm-paper_1200x800.png`, and `baseline_recently-deleted_warm-paper_1200x800.png` vs `final_recently-deleted_warm-paper_1200x800.png`.
- **Drag & Button Verification:** `data-tauri-drag-region="true"` verified on `<header>`; `data-tauri-drag-region="false"` preserved on traffic-light wrapper and right controls; `Close`, `Minimize`, `Maximize / Restore`, `Toggle Sidebar`, `Toggle Notes Column`, `Toggle Word Wrap`, `Color Palette Switcher`, and `Settings` buttons verified present and interactive.

---

## E. Regression Results Across All 12 Components

### Component Matrix (Inspected & Verified in Native WebView2)

| # | Component | Status | Verified Details | Supporting Screenshots (`docs/uiux/phase-1-evidence/`) |
|---|---|---|---|---|
| 1 | `SettingsModal` | **Passed** | `p-6` `<main>` (`24px`), `p-3` `<aside>` (`12px`), `p-4`/`p-5` cards, `emerald-600`/`blue-600` vs `emerald-400`/`blue-400` badges match `data-theme`; fits `800x500` (`768x468`, `16px` inset) & scrolls cleanly | `final_settings-appearance_warm-paper_1200x800.png`, `final_settings-shortcuts_forest_1200x800.png`, `final_settings-shortcuts_midnight_800x500.png` |
| 2 | `Sidebar` | **Passed** | Restored `px-3 py-2` / `space-y-4` rhythm, `Ctrl+K` search focus verified, hover `dark:hover:bg-white/10` bound to dark `data-theme` | `final_workspace_{warm-paper,midnight,forest,ocean,lavender,sunset}_1200x800.png`, `final_focus-controls_forest_1200x800.png` |
| 3 | `NoteList` | **Passed** | `EmptySearch` container `24px` pad & `New Note` CTA `32px`; `RecentlyDeleted` `Delete All` uses high-contrast `red-600`/`red-50/70` on Warm Paper in Windows Dark OS; `NoteContextMenu` `6px 0px` pad, `32px` items, `8px` clamp | `final_empty-search_lavender_1200x800.png`, `final_recently-deleted_warm-paper_1200x800.png`, `final_context-menu_sunset_1024x768.png` |
| 4 | `TitleBar` | **Passed** | `16px` L/R padding (`px-4`), `gap-0` traffic lights (`16..40`, `40..64`, `64..88`), drag region intact, `ThemePicker` `8px` pad & `44.3px` rows within `800x500` viewport | `final_workspace_warm-paper_1200x800.png`, `final_theme-picker_ocean_800x500.png` |
| 5 | `PasswordModal` | **Passed** | `p-5` card (`20px` pad), `34px` input height, clean spacing across card elements | `final_password-modal_midnight_1200x800.png` |
| 6 | `FindReplace` | **Passed** | Clean padding/margins, hover states and button spacing restored; no Phase 1 regressions (pre-existing `flex-wrap` wrapping at `1200x800` 3-panel width is unchanged from baseline) | `final_find-replace_warm-paper_1200x800.png` |
| 7 | `ConfirmModal` | **Passed** | `role="alertdialog"`, `Cancel` autofocus, `34px`/`32px` buttons (`8px 16px` pad), icon/warning colors follow `data-theme` across all 8 OS×theme pairs, `Escape` & Cancel keep `trashCount === 2` unchanged | `final_confirm-modal_midnight_1200x800.png` |
| 8 | `ExportModal` | **Passed** | `p-5` card (`20px` pad), `51.3px` option button height, clean option spacing | `final_export-modal_warm-paper_1200x800.png` |
| 9 | `Editor` | **Passed** | Restored title `mb-1.5` & divider `mb-5` spacing, ProseMirror document typography, scrollability, and zoom intact across all 6 themes | `final_workspace_{warm-paper,midnight,forest,ocean,lavender,sunset}_1200x800.png` |
| 10 | `Toolbar` | **Passed** | `0/5` right utility buttons clipped at `1200x800`, `1024x768`, and `800x600` (`.editor-panel` scoped); chevron scroll controls and active states intact | `final_workspace_lavender_1200x800.png`, `final_workspace_lavender_1024x768.png`, `final_workspace_lavender_800x600.png` |
| 11 | `TabBar` | **Passed** | Tab `px-2.5`, close button `20px` hit target, focus outline (`rgb(16, 185, 129)` in Forest), theme hover variants intact | `final_focus-controls_forest_1200x800.png`, `final_workspace_warm-paper_1200x800.png` |
| 12 | `StatusBar` | **Passed** | Floating status capsule (`30px` height, `10px` margin, `14px` padding) and responsive `<= 900px` simplification intact | `final_workspace_lavender_800x600.png`, `final_workspace_warm-paper_1200x800.png` |

- **Passed:** 12 / 12
- **Failed (Phase 1):** 0 / 12
- **Not-verified:** 0 / 12
- **Section 10 Interaction & Accessibility Checks:** `10/10` passed (`nativeDialogsIntercepted: 0`) — keyboard `:focus-visible`, Tab navigation across TitleBar controls, `Escape` dismissal (Settings, ConfirmModal, ThemePicker, NoteContextMenu), `Cancel` autofocus on ConfirmModal, focus restoration on close, destructive cancel safety (`trashCount === 2`), outside-click dismissal, ThemePicker switching across all 6 themes, TitleBar drag region & window controls, and `Ctrl+K` focusing `#sidebar-search-input`.

---

## F. Exact Test & Build Results

| Command | Exit Code | Exact Result | Notes |
|---|---|---|---|
| `npm test` (Pre-edit) | `1` | `Test Files 1 failed \| 6 passed (7)` — `Tests 3 failed \| 176 passed (179)` | Confirmed `AUD-01`, `AUD-02`, `TITLE-02` failed prior to implementation edits |
| `npm test` (Post-edit) | `0` | `Test Files 7 passed (7)` — `Tests 179 passed (179)` (`3.54s`) | Includes all pre-existing 176 tests + 3 new Phase 1 tests |
| `npm run check` | `0` | `svelte-check found 0 errors and 0 warnings` | Ran `svelte-kit sync && svelte-check --tsconfig ./tsconfig.json` |
| `npm run build` | `0` | Built SSR + client (`40.82s`); output in `build/` | Emitted `build/_app/immutable/assets/0.KGIb_JN9.css` (`68.15 kB` / `68,152 bytes`) |
| `cargo test --manifest-path src-tauri/Cargo.toml` | `0` | `11 passed; 0 failed; 0 ignored` (`backend_tests.rs`, `0.07s`) + `0` unit/doc tests `ok` | Note: an initial chained invocation immediately post-build hit a transient `muda` rlib error (`exit 101`); two subsequent clean invocations both passed `11/11` with exit `0` |
| `git diff --check` | `0` | Clean exit `0` (only standard LF/CRLF working-copy notices) | Zero whitespace or conflict-marker errors |

---

## G. Complete Native Screenshot Evidence Index (`docs/uiux/phase-1-evidence/`)

Total files on disk: **40 PNGs** (20 `baseline_*` + 20 `final_*`), captured from the live native Tauri WebView2 app (`notebox.exe`) via CDP (`127.0.0.1:9222`).

| # | State | Theme | Viewport | Baseline PNG | Final PNG | What It Proves |
|---|---|---|---|---|---|---|
| 1 | Workspace (3-panel) | `warm-paper` | `1200x800` | `baseline_workspace_warm-paper_1200x800.png` | `final_workspace_warm-paper_1200x800.png` | TitleBar `16px` L/R inset, `gap-0` traffic lights, overall Warm Paper cascade spacing |
| 2 | Workspace (3-panel) | `midnight` | `1200x800` | `baseline_workspace_midnight_1200x800.png` | `final_workspace_midnight_1200x800.png` | Midnight dark theme spacing, hover/dark variant rendering, 3-panel layout |
| 3 | Workspace (3-panel) | `forest` | `1200x800` | `baseline_workspace_forest_1200x800.png` | `final_workspace_forest_1200x800.png` | Forest dark theme spacing, active accent/focus consistency, 3-panel layout |
| 4 | Workspace (3-panel) | `ocean` | `1200x800` | `baseline_workspace_ocean_1200x800.png` | `final_workspace_ocean_1200x800.png` | Ocean light theme spacing & `dark:` suppression under Windows Dark Mode |
| 5 | Workspace (3-panel) | `lavender` | `1200x800` | `baseline_workspace_lavender_1200x800.png` | `final_workspace_lavender_1200x800.png` | Lavender light theme spacing, toolbar `0/5` clipped, default palette integrity |
| 6 | Workspace (3-panel) | `sunset` | `1200x800` | `baseline_workspace_sunset_1200x800.png` | `final_workspace_sunset_1200x800.png` | Sunset dark theme spacing, card/editor proportions |
| 7 | Workspace responsive | `lavender` | `1024x768` | `baseline_workspace_lavender_1024x768.png` | `final_workspace_lavender_1024x768.png` | Toolbar `0/5` right utilities clipped, panel balance at medium width |
| 8 | Workspace responsive | `lavender` | `800x600` | `baseline_workspace_lavender_800x600.png` | `final_workspace_lavender_800x600.png` | Toolbar `0/5` right utilities clipped, responsive StatusBar capsule at `<= 900px` |
| 9 | Settings (Appearance) | `warm-paper` | `1200x800` | `baseline_settings-appearance_warm-paper_1200x800.png` | `final_settings-appearance_warm-paper_1200x800.png` | `<main>` `0px -> 24px` (`p-6`) & `<aside>` `0px -> 12px` (`p-3`) padding restored |
| 10 | Settings (Shortcuts) | `forest` | `1200x800` | `baseline_settings-shortcuts_forest_1200x800.png` | `final_settings-shortcuts_forest_1200x800.png` | Shortcuts list spacing & keycap alignment in dark theme |
| 11 | Settings (Shortcuts, short) | `midnight` | `800x500` | `baseline_settings-shortcuts_midnight_800x500.png` | `final_settings-shortcuts_midnight_800x500.png` | Modal fits `800x500` within `16px` inset (`768x468`) & scrolls (`scrollTop 120`) |
| 12 | ThemePicker popover | `ocean` | `800x500` | `baseline_theme-picker_ocean_800x500.png` | `final_theme-picker_ocean_800x500.png` | Popover `0px -> 8px` pad, row `28.3px -> 44.3px`, fits viewport (`overflow 0px`) |
| 13 | ConfirmModal (destructive) | `midnight` | `1200x800` | `baseline_confirm-modal_midnight_1200x800.png` | `final_confirm-modal_midnight_1200x800.png` | `Cancel`/`Delete` height `18/16px -> 34/32px` (`8px 16px` pad), dark icon styling, `Cancel` focus |
| 14 | NoteContextMenu (bottom/right) | `sunset` | `1024x768` | `baseline_context-menu_sunset_1024x768.png` | `final_context-menu_sunset_1024x768.png` | Menu `0px -> 6px 0px` pad, `16px -> 32px` items, `8px` viewport clamp (`609..760`) |
| 15 | ExportModal | `warm-paper` | `1200x800` | `baseline_export-modal_warm-paper_1200x800.png` | `final_export-modal_warm-paper_1200x800.png` | Card `0px -> 20px` (`p-5`) padding & option height `31.3px -> 51.3px` |
| 16 | PasswordModal | `midnight` | `1200x800` | `baseline_password-modal_midnight_1200x800.png` | `final_password-modal_midnight_1200x800.png` | Card `0px -> 20px` (`p-5`) padding & input height `18px -> 34px` |
| 17 | EmptySearch | `lavender` | `1200x800` | `baseline_empty-search_lavender_1200x800.png` | `final_empty-search_lavender_1200x800.png` | Empty container `0px -> 24px` pad & `New Note` CTA `16px -> 32px` (`8px 14px` pad) |
| 18 | RecentlyDeleted | `warm-paper` | `1200x800` | `baseline_recently-deleted_warm-paper_1200x800.png` | `final_recently-deleted_warm-paper_1200x800.png` | `Delete All` contrast fixed under Windows Dark OS (`red-300` -> `red-600` on `red-50/70`) |
| 19 | FindReplace bar | `warm-paper` | `1200x800` | `baseline_find-replace_warm-paper_1200x800.png` | `final_find-replace_warm-paper_1200x800.png` | FindReplace input/button padding restored without Phase 1 regressions |
| 20 | Focus controls (`:focus-visible`) | `forest` | `1200x800` | `baseline_focus-controls_forest_1200x800.png` | `final_focus-controls_forest_1200x800.png` | Keyboard `:focus-visible` outline (`rgb(16, 185, 129)`) clearly visible post-fix |

---

## H. Git Preservation Audit

- **Starting & Ending Branch / HEAD:** `feature/ui-refined-package` / `312979fd8955d09f1504673d0484158b9907b9b4` (unchanged; zero commits, resets, checkouts, restores, cleans, stashes, branch switches, merges, or pushes executed).
- **Pre-existing Modified Files Preserved Untouched (8 files):**
  - `M docs/uiux/03_DESIGN_SYSTEM.md`
  - `M src/lib/components/layout/NoteList.svelte`
  - `M src/lib/components/layout/Sidebar.svelte`
  - `M src/lib/components/layout/StatusBar.svelte`
  - `M src/lib/components/layout/Toolbar.svelte`
  - `M src/lib/components/modals/ConfirmModal.svelte`
  - `M src/lib/components/modals/SettingsModal.svelte`
  - `M src/lib/utils/fidelity-corrections.test.ts`
- **Authorized Phase 1 Modified Files (3 files — also pre-existing `M` before Phase 1, updated with minimal Phase 1 diffs only):**
  - `src/app.css`: `3A30403B...` → `316E080E88838807905CF63AFA818CC41367B7F039E609C576CCCED1758BCF91`
  - `src/lib/components/layout/TitleBar.svelte`: `F43BC899...` → `C06BBC1CE8BA6BD49EF8B1E34DDDDB0F23878DCCC5815CD1D67BFE8D737DE001`
  - `src/lib/utils/phase-2-3-polish.test.ts`: `6FF053DA...` → `381DA30EAFDD7177AA11EE2D9260A8C32ABEB3E368CB7CE43D6262F7AA114B8A`
- **Pre-existing Untracked Files & Directories Preserved:**
  - `?? docs/uiux/15_PHASE_2_3_1_ACCEPTANCE_AUDIT.md`
  - `?? docs/uiux/16_FINAL_UI_UX_REPAIR_REPORT.md`
  - `?? docs/uiux/17_PHASE_16_1_NATIVE_VISUAL_ACCEPTANCE.md`
  - `?? docs/uiux/18_COMPREHENSIVE_UI_UX_HCI_AUDIT.md` (`7A97947D54F2E9EB518F52160E97E79686910CB622363D862ABCC49B407C97FF` preserved)
  - `?? docs/uiux/19_UI_UX_REMEDIATION_ROADMAP.md` (`8140B6824F2D6E09CC3FEB0D5666C476FB0986FBC4F2DDC10CA0717FA7254A8F` preserved)
  - `?? docs/uiux/phase-16-1-evidence/`
- **New Phase 1 Untracked Artifacts:**
  - `?? docs/uiux/phase-1-evidence/` (40 PNGs)
  - `?? docs/uiux/20_PHASE_1_IMPLEMENTATION_REPORT.md` (this report)
- **Lingering Processes:** `0` `notebox.exe` processes running.

---

## I. Acceptance Decision

**Verdict: `PASS`**

All Phase 1 exit criteria are met and verified with automated checks, compiled CSS inspection, and live native Windows WebView2 evidence:
- `AUD-01` resolved: zero unlayered `* { margin: 0; padding: 0; }` rules remain; Tailwind `@layer utilities` spacing utilities take full effect across all 12 components (`SettingsModal` `<main>` `24px`, `ConfirmModal` buttons `34px`/`32px`, `EmptySearch` CTA `32px`, `ExportModal`/`PasswordModal` cards `20px`, `TitleBar` `16px` inset).
- `AUD-02` resolved: `@custom-variant dark` binds `dark:*` utilities to `[data-theme="midnight|forest|sunset|dark"]` (`0` `@media (prefers-color-scheme: dark)` rules in compiled CSS; `8/8` OS × theme combinations verified in live WebView2).
- `TitleBar` spacing fixed: `-space-x-1` replaced with `gap-0` (`0px` traffic-light overlap with `16px` `px-4` inset).
- Zero Phase 1 regressions, zero unauthorized edits, pre-existing worktree preserved intact, and all test/check/build gates pass (`179/179` Vitest, `0` svelte-check errors/warnings, Vite build clean, `11/11` Cargo backend tests, `git diff --check` exit `0`).
