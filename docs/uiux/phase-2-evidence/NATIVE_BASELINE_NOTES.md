# Notebox Phase 2 — Native Windows WebView2 Baseline Notes & DOM Measurements

**Environment & Verification Gate**
- **Repo / Commit:** `C:\Users\[LOCAL_USER]\.gemini\antigravity\scratch\noteflow` (`feature/ui-refined-package`, HEAD `7d45cdc7c916f17f5996232f1d3dcbb30ddfc`)
- **Runtime:** Native `notebox.exe` (`src-tauri/target/debug/notebox.exe`) connected to Vite dev server (`http://localhost:1420/`) over Windows WebView2 CDP (`http://127.0.0.1:9229`)
- **Native Proof:** `Boolean(window.__TAURI_INTERNALS__) === true`, `userAgent` `Edg/158.0.0.0` (WebView2), real SQLite vault (`C:\Users\[LOCAL_USER]\Documents\Notebox`, 3 active notes, 3 folders, 1 tag, 5 trash notes)
- **Data Safety:** Zero user notes/folders/tags modified or deleted; initial session (`theme: "forest"`, `fontSize: 15`, `sidebarWidth: 223`, `noteListWidth: 289`, 3 open tabs, `active_tab_id: "tab-1795677642970-usks"`) restored cleanly.

---

## 1. Viewport Matrix (`forest` theme, 3-panel mode)

| Viewport | `sidebar` rect (`w×h`, `sw/cw`) | `notelist` rect (`w×h`, `sw/cw`) | `editorPanel` rect (`w×h`, `sw/cw`) | `toolbar` (`w`, right utils clipped) | `footer` StatusBar (`w×h`, `sh/ch`) | `overflowEls` inside `.workspace-container` |
|---|---|---|---|---|---|---|
| `1200x800` | `223×742` (`221/221`) | `289×742` (`287/287`) | `648×742` (`646/646`) | `646`, `0/5` clipped | `626×30` (`28/28`) | `1` (Toolbar format strip `549/431`) |
| `1024x768` | `223×710` (`221/221`) | `289×710` (`287/287`) | `472×710` (`470/470`) | `470`, `0/5` clipped | `450×30` (`28/28`) | `2` (TabBar strip `460/367`, Toolbar strip `549/255`) |
| `800x600` | `200×550` (`198/198`) | `256×550` (`254/254`) | `320×550` (`318/318`) | `318`, `0/5` clipped | `306×30` (`28/28`) | `2` (TabBar strip `460/215`, Toolbar strip `549/103`) |
| `800x500` | `200×450` (`198/198`) | `256×450` (`254/254`) | `320×450` (`318/318`) | `318`, `0/5` clipped | `306×30` (`28/28`) | `2` (TabBar strip `460/215`, Toolbar strip `549/103`) |

### Key Responsive Observations (Live Native DOM + Visual)
1. **Sidebar Quick Access label wrapping at `800x500` / `800x600`:** When Sidebar clamps to `200px` (`sw/cw = 198/198`), `"Recently Deleted"` in Quick Access wraps onto 2 lines inside its `h-8` (`32px`) row (observed in `baseline_workspace_forest_800x500.png` and `baseline_workspace_forest_800x600.png`).
2. **StatusBar wrapping at `1024x768` when backlinks > 0 (`footer` `height: 30px`, `clientHeight: 28px`):**
   - Below `900px`, `@media (max-width: 900px)` in `src/app.css:1081-1087` hides `.statusbar-word-count`, `.statusbar-position`, and `.statusbar-backlinks`, keeping `800x600` and `800x500` single-line (`Saved`, `100%`, `Wrap: On`).
   - At `1024x768` (`footer` width `450px`, `clientWidth: 448px`), those items are visible. With `🔗 1 backlink` present (tested non-destructively via an in-memory note summary), **4 status items wrap onto 2 lines**, expanding each child's rect height to **`33px`** (exceeding `footer` `clientHeight: 28px` and `y: 715.5 < footer.y: 717`): `82 words` (`h: 33`), `🔗 1 backlink` (`h: 33`), `Ln 26, Col 31` (`h: 33`), `Wrap: On` (`h: 33`).
3. **Toolbar right-utility buttons (`Toggle Word Wrap`, `Find and Replace`, `Pin Note`, `Lock Note`, `Share and Export Note`):**
   - `0/5` clipped across `1200x800` (`x: 1021..1177`, toolbar right `1189`), `1024x768` (`x: 845..1001`, toolbar right `1013`), `800x600` (`x: 625..781`, toolbar right `793`), and `800x500` (`x: 625..781`, toolbar right `793`).
   - However, at `800x600` / `800x500`, the formatting scroll strip shrinks to `clientWidth: 103px` (`scrollWidth: 549px`), showing only the `Paragraph` dropdown and scroll-right chevron.

---

## 2. Theme Matrix (`1200x800`, 3-panel mode)

All 6 themes switched cleanly via `data-theme` on `<html>`:

| Theme | `data-theme` | `--text-primary` | `--accent` | Computed `body` `backgroundColor` |
|---|---|---|---|---|
| `warm-paper` | `warm-paper` | `#2c221e` | `#c48137` | `rgb(251, 248, 242)` |
| `midnight` | `midnight` | `#f1f5f9` | `#38bdf8` | `rgb(18, 24, 32)` |
| `forest` | `forest` | `#ecfdf5` | `#10b981` | `rgb(16, 28, 22)` |
| `ocean` | `ocean` | `#0c2338` | `#0284c7` | `rgb(240, 245, 250)` |
| `lavender` | `lavender` | `#1E1233` | `#8A4EF5` | `rgb(251, 247, 254)` |
| `sunset` | `sunset` | `#fdf2f4` | `#f97316` | `rgb(34, 24, 28)` |

---

## 3. Component & State Measurements

### 3.1 Editor: 2-Line Phantom Scrollbar vs Long Document (`1200x800`)
- **2-Line Note (`UI`, real note `3ffbc9c3-ef8d-4f39-a3d1-43f3f1a5a884`):**
  - `.editor-panel` scroll container: `646×620` (`clientHeight: 620`), **`scrollHeight: 679`** (`vertOverflow: true`, **+59px phantom scrollbar**).
  - `.ProseMirror`: `559×500`, `min-height: 500px` (`proseMirrorParentMinHeight: "500px"`), `fontSize: "15px"`.
- **Long Document (in-memory synthetic tab, zero SQLite writes):**
  - `.editor-panel` scroll container: `646×620`, `scrollHeight: 2142` (`vertOverflow: true`); `.ProseMirror`: `559×1945`.

### 3.2 TabBar: Narrow Overflow, Clipped Close `×`, & Focus-Visible Clipping
- **8-Tab Overflow at `800x600` (`tabbar-overflow_forest_800x600.png`):**
  - `tabBar`: `x: 475, y: 45, width: 318, height: 44, right: 793`.
  - `tabScroll` (`[role="tablist"]` container): `x: 519, width: 185, right: 704, scrollWidth: 1688, clientWidth: 185` (`horizOverflow: true`).
  - Active tab (`idx: 5`, `"Very Long Meeting Notes With Stakeholders"`, `max-w-[200px]`): `rect: { x: 519.2, right: 719.2, width: 200, height: 28 }` — **exceeds `tabScroll` width (`185px`) by `15.2px`**.
  - Active tab close button (`button[aria-label="Close Tab"]`): `closeRect: { x: 688.2, right: 708.2, width: 20, height: 20 }` — **`right: 708.2 > tabScroll.right: 704` (`closeClippedByTabScroll: true`, clipped by `4.2px`)**, and obscured by the right scroll chevron.
- **Keyboard Focus Ring at `1024x768` (`tabbar-focus_forest_1024x768.png`):**
  - Focused `[role="tab"]` (`"Game Dev Mini OJT"` via `Tab` key): `outline: "rgb(16, 185, 129) solid 2px"`, `activeRect: { x: 578, y: 56.5, right: 751.86, bottom: 84.5, width: 173.86, height: 28 }`.
  - `tabScrollRect`: `{ x: 587, y: 52.5, right: 924, bottom: 88.5, overflowX: "auto", overflowY: "auto" }` — **`activeRect.x: 578 < tabScrollRect.x: 587`**, clipping `9px` of the tab's left edge and `:focus-visible` ring inside `tabScroll`.

### 3.3 Sidebar Overflow (`1200x800`, in-memory folders & tags)
- Scroll container: `scrollHeight: 860`, `clientHeight: 648` (`vertScroll: true`), `scrollWidth: 214`, `clientWidth: 214` (`horizOverflow: false`).
- Long folder names truncate cleanly via `.truncate` (`"Extremely Long Folder Name..."`: `scrollWidth: 382 > clientWidth: 102`).

### 3.4 NoteList Empty States & Recently Deleted with Open Tab (`1200x800`)
- **Search Empty State (`notelist-search-empty_forest_1200x800.png`):** `"No notes found / Create a new note or adjust your search filter / New Note"`, `emptyRect: 267×676`, `New Note` CTA `82.97×32`.
- **Trash Empty State (`notelist-trash-empty_forest_1200x800.png`):** `"Recently Deleted is empty / Notes moved to trash can be restored or permanently deleted."`, `rect: 267×676`.
- **Recently Deleted with Open Tab (`recently-deleted-open-tab_forest_1200x800.png`):**
  - Viewing `Recently Deleted` (5 real trashed notes) while `"Game Dev Mini OJT"` (`d5cf6528-18f0-438f-9fa2-5312484171f9`) remains the active open tab:
  - **Toolbar defect:** `Pin Note` and `Lock Note` buttons disappear completely (`pinBtnDisabled: null, lockBtnDisabled: null` — absent from Toolbar DOM), leaving only Word Wrap, Find, and Share.
  - **Metadata defect:** `.note-metadata-line` renders `"December 7 • Personal • 1 min read"` (falls back to current date/`Personal` because `appState.notes` holds only trashed notes so active tab metadata lookup misses).
  - `Delete All` button: `rect: 85.38×28`, `color: oklch(0.808 0.114 19.571)`, `bg: oklab(0.637 0.214213 0.1014 / 0.1)`.

### 3.5 FindReplace Bar (`1200x800` vs `800x600`)
- **`1200x800`:** `646×83` (`scrollWidth: 646`, `clientWidth: 646`), wraps into **`2` rows** (`y: 137/138` for Find + Replace inputs, `y: 177/178.5` for Replace/Replace All buttons + Close `×`).
- **`800x600`:** `318×121` (`scrollWidth: 318`, `clientWidth: 318`), wraps into **`3` rows** (`y: 133`, `y: 173`, `y: 211/212.5`), consuming `121px` of vertical height above the editor.

### 3.6 SettingsModal & Non-Destructive DOM Response Tests
- **`Appearance` (`1200x800`):** `mainRect: 702×467.5`, `mainPadding: "24px"`, `mainScrollHeight: 468`, `mainClientHeight: 468`.
- **Interface Density DOM Response Test (restored to `Comfortable`):**
  - Clicking `Compact`, `Spacious`, and `Comfortable` produced **identical** DOM/CSS metrics across all 3 states:
    - `html[data-density]: null`, `body.className: ""`
    - `.notelist-card-item`: `padding: "10px 12px"`, `height: 87.375` (unchanged)
    - Sidebar item button: `height: 32` (unchanged)
- **Editor Font Size DOM Response Test (`15px` -> `21px` -> `15px` via preset buttons):**
  - At `15px`: `appState.fontSize: 15`, `.ProseMirror` computed `fontSize: "15px"`, `--editor-font-size: ""`.
  - At `21px`: `appState.fontSize: 21`, yet `.ProseMirror` computed `fontSize` remained **`"15px"`** and `--editor-font-size` remained **`""`** (Live Typography Specimen updated, live Editor document did NOT respond).
  - Restored to `15px`.
- **`Storage` (`1200x800`):** `appState.vaultPath === "C:\\Users\\[LOCAL_USER]\\Documents\\Notebox"`, renders `Total Notes: 3`, `Tags Indexed: 1`, `Folders: 3`.
- **`Shortcuts` (`800x500`):** Dialog fits viewport (`800×500`), `<main>` scrolls cleanly (`mainScrollHeight: 778 > mainClientHeight: 413`).

### 3.7 Modals (`ExportModal` & `PasswordModal` at `1200x800`)
- **`ExportModal` (`baseline_export-modal_forest_1200x800.png`):**
  - Overlay `dialogRect: 1200×800`, `dialogPadding: "16px"`, card `cardPadding: "20px"`, title `"Share & Export Note"`.
  - **Keyboard defect observed:** Pressing `Escape` immediately after opening `ExportModal` via `Share and Export Note` button did **not** close the modal (`escClosedExport: false`) because `onkeydown` is on `<div role="dialog" tabindex="-1">` which is never focused on open. Closed cleanly via header `X` button without exporting.
- **`PasswordModal` (`baseline_password-modal_forest_1200x800.png`):**
  - Overlay `dialogRect: 1200×800`, `dialogPadding: "16px"`, inner `innerPadding: "20px"`, title `"Lock Note"`. Opened & closed non-destructively with zero SQLite lock mutations.

---

## 4. Baseline Screenshot Inventory (`26` PNGs in `docs/uiux/phase-2-evidence/`)

1. `baseline_workspace_warm-paper_1200x800.png`
2. `baseline_workspace_midnight_1200x800.png`
3. `baseline_workspace_forest_1200x800.png`
4. `baseline_workspace_ocean_1200x800.png`
5. `baseline_workspace_lavender_1200x800.png`
6. `baseline_workspace_sunset_1200x800.png`
7. `baseline_workspace_forest_1024x768.png`
8. `baseline_workspace_forest_800x600.png`
9. `baseline_workspace_forest_800x500.png`
10. `baseline_editor-2line-phantom_forest_1200x800.png`
11. `baseline_editor-long-doc_forest_1200x800.png`
12. `baseline_tabbar-overflow_forest_800x600.png`
13. `baseline_tabbar-focus_forest_1024x768.png`
14. `baseline_sidebar-overflow_forest_1200x800.png`
15. `baseline_notelist-search-empty_forest_1200x800.png`
16. `baseline_recently-deleted-open-tab_forest_1200x800.png`
17. `baseline_notelist-trash-empty_forest_1200x800.png`
18. `baseline_find-replace_forest_1200x800.png`
19. `baseline_find-replace_forest_800x600.png`
20. `baseline_settings-appearance_forest_1200x800.png`
21. `baseline_settings-editor_forest_1200x800.png`
22. `baseline_settings-storage_forest_1200x800.png`
23. `baseline_settings-shortcuts_forest_1200x800.png`
24. `baseline_settings-shortcuts_forest_800x500.png`
25. `baseline_export-modal_forest_1200x800.png`
26. `baseline_password-modal_forest_1200x800.png`
