# Notebox — Editor Line & Paragraph Spacing Audit (Stage 0)

**Repository:** `RetsardCo/Notebox` (`noteflow`)
**Branch:** `feature/ui-refined-package`
**Baseline Commit:** `792cc59fa2d552a63834f45fe9b05d93acaa8292` (Phase 2 Release)
**Audit Mode:** Strictly read-only — zero tracked/source files modified, zero CSS values altered pending approval.

---

## 1. Root Cause of Excessive Vertical Spacing

Inspection of `src/app.css`, `src/lib/components/layout/Editor.svelte`, and live WebView2 computed DOM metrics proves that the wide vertical spacing in Notebox is **not** simply a result of `line-height: 1.7` — it is caused by **three compounding CSS rules** (plus a separate Tailwind v4 Preflight list-marker issue):

1. **`.ProseMirror p` Overrides `line-height: 1.7` with `line-height: 1.75`:**
   - [Editor.svelte](../../src/lib/components/layout/Editor.svelte#L493) places Tailwind `leading-relaxed` (`1.625`) on `.ProseMirror` (overridden).
   - [src/app.css](../../src/app.css#L982) sets `.editor-content-container .ProseMirror { line-height: 1.7; }` (`25.5 px` at default `15 px`).
   - **However**, [src/app.css](../../src/app.css#L463-L466) directly targets `<p>`:
     ```css
     .ProseMirror p {
       margin-bottom: 1.15em;
       line-height: 1.75;
     }
     ```
     Direct element specificity on `<p>` overrides the container's inherited `1.7`, forcing every paragraph to render at **`line-height: 1.75` (`26.25 px` at `15 px`)**.
2. **Oversized Blanket Bottom Margin (`margin-bottom: 1.15em` = `17.25 px` at `15 px`):**
   - Pressing `Enter` once in TipTap creates a new `<p>`. Combining `line-height: 1.75` (`26.25 px`) with `margin-bottom: 1.15em` (`17.25 px`) pushes consecutive single-`Enter` short paragraphs to **`43.55 px` baseline-to-baseline** (**2.9× font size**, **2.42× Windows 11 Notepad's `18 px` step**).
3. **Unscoped `.ProseMirror p` Leak Into Lists, Checklists, and Tables:**
   - TipTap wraps paragraph content inside `<p>` for list items (`<li><p>`), task items (`ul[data-type="taskList"] li > div > p`), and table cells (`<th><p>`, `<td><p>`).
   - Only `blockquote p` ([src/app.css](../../src/app.css#L558-L564)) resets `margin-bottom: 0`. Live WebView2 computed metrics confirm:
     - Standard list `li p` inherits `margin-bottom: 17.25 px` and `line-height: 26.25 px`, bypassing `.ProseMirror li { margin-bottom: 0.35em; line-height: 1.65 }` ([L507-L510](../../src/app.css#L507-L510)).
     - Task items (`display: flex`, which suppresses margin collapse) inflate single-line checklist rows to **`43.5 px` + `6 px` = `49.5 px`**.
     - Table cells inflate to **`60.5 px`** per single-line row (`17.25 px` empty gap inside every cell).
4. **Visible List-Marker Defect Confirmed in Comparison Captures:**
   - Tailwind v4 Preflight (`@import "tailwindcss";` at [src/app.css](../../src/app.css#L1)) resets `ul, ol { list-style: none; }`, and [src/app.css](../../src/app.css#L501-L505) does not restore `list-style-type: disc` / `decimal` — causing bulleted lists (`First bulleted list item`, etc.) to render **without visible bullets** in the current UI.
   - *(Adjacent note: [src/lib/utils/markdown.ts](../../src/lib/utils/markdown.ts#L152-L155) also serializes `<ol><li>` into `- ` bullets on save; separate from CSS spacing and not touched unless explicitly approved.)*

---

## 2. Current CSS, Editor Controls & Persistence Inventory

| Component | File & Location | Current Behavior |
|---|---|---|
| Editor CSS custom properties | [Editor.svelte](../../src/lib/components/layout/Editor.svelte#L854) | Only binds `--editor-font-size: {appState.fontSize}px;`. |
| ProseMirror base & `<p>` | [src/app.css](../../src/app.css#L447-L466), [L979-L984](../../src/app.css#L979-L984) | `.ProseMirror` inherits `1.7` (`25.5 px`); `.ProseMirror p` overrides with `line-height: 1.75` (`26.25 px`) and `margin-bottom: 1.15em` (`17.25 px`). |
| Headings (`h1`–`h3`) | [src/app.css](../../src/app.css#L468-L499) | H1 `2.1em / lh 1.25 / mt 1.25em mb 0.5em`; H2 `1.5em / lh 1.3 / mt 1.15em mb 0.4em`; H3 `1.22em / lh 1.35 / mt 1em mb 0.35em`. Preserve unchanged. |
| Density (`data-density`) | [src/app.css](../../src/app.css#L47-L68), [L1164-L1188](../../src/app.css#L1164-L1188) | Controls Sidebar, NoteList, and TabBar metrics only; orthogonal to `.ProseMirror` typography. |
| `Settings > Editor` UI | [SettingsModal.svelte](../../src/lib/components/modals/SettingsModal.svelte#L433-L511) | Provides `Editor Font Size` (`12–24 px` + 4 presets) and `Word Wrap`; preview box hardcodes `1.7 line-height` ([L498, L500](../../src/lib/components/modals/SettingsModal.svelte#L498-L500)). |
| Session persistence | [models/session.rs](../../src-tauri/src/models/session.rs#L19-L63), [types/index.ts](../../src/lib/types/index.ts#L73-L93), [appState.svelte.ts](../../src/lib/stores/appState.svelte.ts#L109-L123) | Saved in `.notebox/session.json` using `#[serde(default)]` (no SQLite tables/columns involved). |
| Locked test assertions | [phase2-stage-b.test.ts](../../src/lib/utils/phase2-stage-b.test.ts#L294-L306) | Source-asserts `line-height: 1.7` in `src/app.css` and `SettingsModal.svelte` (update in lockstep once approved). |

---

## 3. Visual Comparison Evidence (Windows 11 Notepad vs. Current Notebox)

Captured live against Windows 11 Notepad (`680×560`) and the unmodified `792cc59` Notebox native build (`1200×800`, editor prose width `531 px`, Segoe UI `15 px`, Warm Paper & Forest themes):

- Windows 11 Notepad reference: [windows_notepad_reference.png](./phase-2-1-evidence/windows_notepad_reference.png)
- Current Notebox (`Warm Paper`, `1200×800`): [notebox_current_spacing_warm_paper.png](./phase-2-1-evidence/notebox_current_spacing_warm_paper.png)
- Current Notebox (`Forest`, `1200×800`): [notebox_current_spacing_forest.png](./phase-2-1-evidence/notebox_current_spacing_forest.png)

*(Notice in the Notebox captures: wide `43.55 px` jumps between consecutive single-`Enter` short paragraphs, and missing bullet discs under `Subsection Heading Level 3`.)*

| Metric | Windows 11 Notepad (Measured) | Current Notebox (`792cc59`, `15 px`) | Recommended Default (`1.35` / `0.25em`) | Flush Option (`1.35` / `0em`) |
|---|---:|---:|---:|---:|
| **Intra-paragraph line pitch** | `18.0 px` (~`1.23×`) | **`26.25 px`** (`1.75×`, **+46%**) | **`20.25 px`** (`1.35×`) | **`20.25 px`** (`1.35×`) |
| **Inter-paragraph extra gap** | `0.0 px` (single Enter) | **`17.25 px`** (`1.15em`) | **`3.75 px`** (`0.25em`) | **`0.0 px`** (`0em`) |
| **Consecutive short paragraph pitch** | **`18.0 px`** | **`43.55 px`** (**2.42× Notepad**) | **`24.0 px`** (**-45% vs. current**) | **`20.25 px`** (**-54% vs. current**) |
| **Single-line checklist row** | N/A | **`49.5 px`** (`43.5 + 6 px`) | **`~26.3 px`** (with `li p` reset) | **`~26.3 px`** (with `li p` reset) |
| **Single-line table cell** | N/A | **`60.5 px`** | **`~37.3 px`** (with `td p` reset) | **`~37.3 px`** (with `td p` reset) |

---

## 4. Recommended Notepad-Like Defaults & CSS Architecture

1. **Recommended Defaults:**
   - **Line Spacing:** **`1.35`** (`20.25 px` at `15 px` Segoe UI) — closely matches Notepad's compact vertical density (`18 px`) while leaving clean breathing room for proportional fonts, bold/italic ascenders/descenders, inline `<code>` pills, and zoom levels without overlap.
   - **Paragraph Spacing:** **`0.25em`** (`3.75 px` at `15 px`) — reduces consecutive short-paragraph distance by **45%** (`43.55 px → 24.0 px`) while preserving subtle paragraph separation for existing Markdown notes (important because [markdown.ts](../../src/lib/utils/markdown.ts#L177) collapses `\n{3,}` to `\n\n`, meaning double-Enter blank lines do not survive note reload).
   - *Flush alternative (`0em`):* Produces an exact single-Enter Notepad rhythm (`20.25 px` paragraph step) and is available as `None (0)` in settings if preferred as the default.
2. **Reactive CSS Binding ([Editor.svelte](../../src/lib/components/layout/Editor.svelte#L854)):**
   ```css
   style="--editor-font-size: {appState.fontSize}px; --editor-line-height: {appState.lineHeight}; --editor-paragraph-spacing: {appState.paragraphSpacing}em;"
   ```
3. **Scoped ProseMirror Rules ([src/app.css](../../src/app.css)):**
   - Remove redundant `.ProseMirror { line-height: 1.75; }` (`L452`) and Tailwind `leading-relaxed` (`Editor.svelte:493`); bind `.editor-content-container .ProseMirror { line-height: var(--editor-line-height, 1.35); }`.
   - Bind `.ProseMirror p { line-height: inherit; margin-bottom: var(--editor-paragraph-spacing, 0.25em); }` and `.ProseMirror > p:last-child { margin-bottom: 0; }`.
   - **Protect non-paragraph TipTap structures:**
     ```css
     .ProseMirror li p,
     .ProseMirror ul[data-type="taskList"] li p,
     .ProseMirror th p,
     .ProseMirror td p {
       margin-bottom: 0;
     }
     .ProseMirror li {
       line-height: var(--editor-line-height, 1.35);
       margin-bottom: 0.25em;
     }
     ul[data-type="taskList"] li > label {
       margin-top: max(0px, calc((1em * var(--editor-line-height, 1.35) - 17px) / 2));
     }
     ```
   - Preserve `h1`–`h3`, `blockquote`, `pre`, `img`, `hr`, and `table` outer spacing unchanged across all 6 themes and 3 density settings.
   - *(Recommended addition if approved):* Restore `list-style-type: disc;` on `.ProseMirror ul:not([data-type="taskList"])` and `list-style-type: decimal;` on `.ProseMirror ol`.

---

## 5. Proposed `Settings > Editor` Controls & Persistence Plan

### 5.1 Settings UI (`SettingsModal.svelte`)
Under `Settings > Editor` (directly alongside existing `Editor Font Size` and `Word Wrap`):
- **A. Line Spacing:**
  - Accessible `<label for="settings-line-height">` + `<input type="range" min="1.15" max="2.0" step="0.05">` + numeric readout (`1.35×`).
  - 4 quick presets: `Compact (1.25)`, `Default (1.35)`, `Balanced (1.50)`, `Relaxed (1.75)`.
- **B. Paragraph Spacing:**
  - Accessible `<label for="settings-paragraph-spacing">` + `<input type="range" min="0" max="1.25" step="0.05">` + numeric readout (`0.25em` / `0 (None)`).
  - 4 quick presets: `None (0)`, `Compact (0.25)`, `Normal (0.60)`, `Wide (1.15)`.
- **Contrast safeguard:** Active preset pills should use `background-color: var(--accent); color: var(--accent-contrast, #ffffff);` (fixing low contrast of `text-white` against `Midnight` `#38bdf8` and `Forest` `#10b981`).
- **Live Typography Specimen:** Update the preview box (`SettingsModal.svelte:495-510`) to render 2 consecutive short paragraphs + a wrapped multi-line paragraph driven live by `--editor-line-height` and `--editor-paragraph-spacing`.

### 5.2 Persistence & Backward Compatibility
- **Zero SQLite migrations** and **zero note-content changes**: settings apply purely via `.notebox/session.json` and runtime CSS custom properties.
- **[src-tauri/src/models/session.rs](../../src-tauri/src/models/session.rs#L19-L63):** Add `#[serde(default = "default_line_height")] pub line_height: f64` (`1.35`) and `#[serde(default = "default_paragraph_spacing")] pub paragraph_spacing: f64` (`0.25`) to `SessionState` and its `Default` impl. Existing `session.json` files without these keys automatically hydrate to the new Notepad-like defaults on first launch.
- **[src/lib/types/index.ts](../../src/lib/types/index.ts#L73-L93) & [appState.svelte.ts](../../src/lib/stores/appState.svelte.ts):** Add optional `line_height?: number` / `paragraph_spacing?: number` to `SessionState`, finite clamped hydration (`lineHeight` in `[1.15, 2.0]`, `paragraphSpacing` in `[0.0, 1.25]`), `setLineHeight()` / `setParagraphSpacing()`, and immediate `persistSession()` scheduling.

---

## 6. Risk Assessment & Remaining Visual Checks

| Risk | Severity | Mitigation |
|---|---|---|
| **Locked Phase 2 Test Assertions (`line-height: 1.7`)** | Low (Expected) | Update [phase2-stage-b.test.ts](../../src/lib/utils/phase2-stage-b.test.ts#L294-L306) alongside implementation and add unit + native checks for persistence, clamping, and live updates. |
| **Markdown Blank-Line Collapse (`\n{3,} -> \n\n`)** | Medium | Defaulting `paragraph_spacing` to `0.25em` preserves clean paragraph breaks in reloaded Markdown; if strict `0em` flush default is chosen, empty double-Enter lines will not persist across reload without touching `markdown.ts`. |
| **Checkbox & Inline Mark Compression at Tight Line Heights** | Low | Clamp lower bound at `1.15`, use dynamic checkbox vertical centering `calc(...)`, and visually verify at `12 px`, `15 px`, and `24 px` across all 6 themes and 3 densities. |
| **Dark-Theme Preset Pill Contrast (`Midnight` / `Forest`)** | Low | Bind active preset pill text color to `var(--accent-contrast, #ffffff)`. |
| **Lower-Document Structures Not Yet Framed in Baseline Captures** | Open Gap | Existing baseline captures show paragraphs, H2, H3, and bulleted list items; Stage C verification after approval must explicitly capture scrolled views of **numbered lists, checklists, blockquotes, code blocks, and tables**. |
