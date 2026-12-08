# Notebox Phase 2.1 — Independent Verification Report

**Baseline Commit:** `792cc59fa2d552a63834f45fe9b05d93acaa8292`
**Final Verification Verdict:** **PASS** *(after resolving all 3 blocking defects & 2 targeted polish items found during initial independent code review)*

---

## 1. Initial Independent Code Audit Findings & Resolutions

An independent read-only review (`DeepInvestigator`) inspected every modified file (`git diff` across 20 tracked files + new test/evidence files) and ran a 22-case Vite SSR `markdown.ts` harness. All release restrictions (RC-1..RC-4 only, RC-5/RC-6 deferred, zero schema changes, zero new deps, zero lock-redaction regressions) passed on first inspection, while **3 blocking bugs** and **2 polish improvements** were identified, fixed, and re-verified:

1. **Blocking Fix #1 — `data-theme-pending="1"` No-Op on `display: contents` (`src/app.css`):**
   - *Finding:* `:root[data-theme-pending="1"] body > * { opacity: 0; }` targeted SvelteKit's `<div style="display: contents">`, which generates no principal box and does not inherit `opacity`, causing a ~104 ms Lavender `#FBF7FE` paint on cold empty profiles.
   - *Resolution & Proof:* Changed to `:root[data-theme-pending="1"] body { opacity: 0; visibility: hidden; }` and added source-level regression check in `phase2-1-regressions.test.ts`. Re-measured 3 cold empty-profile release runs + `500-prime`: **`wrong_lavender_ms = 0.0` across all 8/8 runs** (`first_visible_frame_class = "forest"` on the first visible pixel).
2. **Blocking Fix #2 — `save_session` Concurrent `session.json.tmp` Race (`src-tauri/src/commands/session.rs`):**
   - *Finding:* `save_session` does not run during startup, and running `save_session_core` via `async fn` + `spawn_blocking` allowed concurrent `persistSession()` calls (e.g., debounced save + `flushOnClose`) to race on `session.json.tmp`.
   - *Resolution & Proof:* Reverted `save_session` to synchronous `pub fn` (satisfying RC-2's startup-only async rule), added assertion in `phase2-1-regressions.test.ts`, and re-verified Alt+F4 Probes A–D cleanly (`persisted_in_md = true`, `persisted_in_session = true`, `exit_code = 0`).
3. **Blocking Fix #3 — Top-Level Block `<img>` & Nested `<li>` Block Separation (`src/lib/utils/markdown.ts`):**
   - *Finding:* TipTap's `CustomImage` (`inline: false`) emits top-level `<img ...>` outside `<p>`. Removing `\n\n` from `convertInlineHtml` and only restoring it on `<p><img></p>` fused bare images onto following blocks (`Welcome to Notebox.md` banner + `>` quote, or `<img><p>`). Similarly, `</p>` stripping inside `serializeListBlock` glued nested `<blockquote>` or `<pre>` onto preceding list text.
   - *Resolution & Proof:* Restored `\n\n` around remaining top-level `<img[^>]*>` tags after paragraph unwrapping and added `.replace(/<\/p>\s*(?=\S)/gi, '\n')` in `serializeListBlock`; added regression cases in `markdown.test.ts`.

### Polish Items Applied & Verified
- **`src-tauri/src/commands/notes.rs`:** Tightened `unlocked_keys` mutex scope in `read_note_core` by cloning the unlocked password before file read and decryption.
- **`src/lib/components/modals/SettingsModal.svelte`:** Switched active `Editor Font Size` preset pills from hardcoded `text-white` to `color: var(--accent-contrast, #ffffff)` so all settings pills meet WCAG contrast across dark/light themes (`Midnight`, `Forest`).

---

## 2. Re-Verified Test & Native Acceptance Summary

- **Automated Checks (Executed After Final Edit):**
  - `npm test`: **PASS** (`11/11` files, `244/244` tests)
  - `npm run check`: **PASS** (`0` errors, `0` warnings)
  - `npm run build`: **PASS** (`exit 0`)
  - `cargo test --manifest-path src-tauri/Cargo.toml`: **PASS** (`25/25` tests, `0` compiler warnings)
  - `git diff --check`: **PASS** (`exit 0`, `0` trailing whitespace)
- **Native Release Binary Benchmarks (Isolated `%TEMP%` Vaults, Rebuilt Binary `7,351,808 B`):**
  - **25-Note Cold (3 runs avg):** Native HWND `42.4 ms`, blank white `0.0 ms`, `#121212` `0.0 ms`, wrong Lavender `0.0 ms`, workspace DOM `475.1 ms`, 25 notes + session restored `594.9 ms`, `forest` theme visible `601.6 ms`, fully interactive **`629.7 ms`** (`-53.6%` vs `1,356 ms` baseline), `Welcome to Notebox.md` unchanged (`3/3`).
  - **25-Note Warm (3 runs avg):** Native HWND `41.0 ms`, blank `0.0 ms`, wrong theme `0.0 ms`, workspace DOM `554.6 ms`, notes + session `683.3 ms`, `forest` visible `689.4 ms`, fully interactive **`714.9 ms`** (`-55.5%` vs `1,607 ms` baseline), `Welcome to Notebox.md` unchanged (`3/3`).
  - **500-Note Uncached (`500-prime`) / Warm (`500-warm`):** Pre-window HWND `43.9 ms` (vs `1,934 ms`, `44.1×` faster) / `42.9 ms`; `0.0 ms` blank/wrong-theme flash; fully interactive **`891.4 ms`** (`-70.4%` vs `3,011 ms`) / **`688.8 ms`** (`-35.5%` vs `1,068 ms`).
  - **Alt+F4 Close-Lifecycle Probes A–D:** All 4 passed (`94.5 ms` `WM_CLOSE`, `3×` burst, `TitleBar` close, Read-Only `.md` `ConfirmModal` `Keep Open` vs `Close Without Saving`).

---

## 3. Disclosed Verification Boundaries & Non-Blocking Residual Notes

1. **True Post-Reboot Cold-Disk WebView2 DLL Paging:** Not directly measured because Edge/WebView2 runtime DLLs remained cached in Windows standby memory on the host; P0 hidden-window + P1 background maintenance mitigate cold-disk startup impact cleanly.
2. **Dark-Theme `Settings > Editor` & Alternate Theme/Density Screenshots:** Live pixel captures cover `Warm Paper` + `Forest` (`comfortable` density, `15 px`), `Settings > Editor` in `Warm Paper`, and rich document structures (`Warm Paper`); `Midnight`, `Ocean`, `Lavender`, `Sunset`, `compact`/`spacious` densities, and `12 px`/`24 px` extremes were verified via CSS tokens/calculations and automated assertions rather than 18 additional screenshots.
3. **Long-Running 500-Note Background Marker Creation in Live Process:** `500-prime` exited cleanly at `~1.6 s` while the deferred legacy disk scan was still running (`marker_created_after_launch = false` at exit); marker creation and one-time short-circuiting are proven by Rust test `test_deferred_checklist_sync_marker_runs_once`.
4. **Live Vault Safety:** `C:\Users\[LOCAL_USER]\Documents\Notebox` was never accessed or modified at any stage.
5. **Working Tree Hygiene Note:** Untracked `.vitest/` cache directory exists in the workspace root (`git status --short`: `?? .vitest/`) and must be excluded whenever staging the release commit.
