<div align="center">

<br />

<img src="static/notebox-icon.png" alt="Notebox logo" width="112" />

<h1>Notebox</h1>

<p><strong>Local-First Note-Taking — A Desktop Workspace for Your Ideas</strong></p>

<p>
  <a href="https://github.com/RetsardCo/Notebox/releases/tag/v1.0.0"><img src="https://img.shields.io/badge/Release-v1.0.0-16A34A?style=flat-square" alt="Release v1.0.0" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-2563EB?style=flat-square" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D4?style=flat-square" alt="Platform: Windows 10/11" />
  <img src="https://img.shields.io/badge/Tauri%202-4A6274?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Rust-D96B27?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
</p>

<p>
  <img src="https://img.shields.io/badge/Svelte%205-FF3E00?style=flat-square&logo=svelte&logoColor=white" alt="Svelte 5" />
  <img src="https://img.shields.io/badge/TypeScript-3178C6?style=flat-square&logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/Tailwind%20CSS%20v4-06B6D4?style=flat-square&logo=tailwindcss&logoColor=white" alt="Tailwind CSS v4" />
  <img src="https://img.shields.io/badge/SQLite-0F80CC?style=flat-square&logo=sqlite&logoColor=white" alt="SQLite" />
  <img src="https://img.shields.io/badge/Tiptap-374151?style=flat-square" alt="Tiptap" />
</p>

<p>
  <a href="#highlights">Highlights</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#technical-documentation">Documentation</a> ·
  <a href="#development">Development</a>
</p>

</div>

---

> **Notebox** is a local-first desktop note-taking application for Windows 10 and Windows 11 (x64) built for focused writing and organization. Powered by Tauri 2, Rust, Svelte 5, and SQLite FTS5, it combines a three-column workspace with plain-file Markdown storage and keeps all notes on your machine with no account, telemetry, or cloud dependency.
>
> Read the **[Complete Technical Documentation](docs/)** for information about the storage architecture, migration design, distribution packaging, UI design specification, and testing infrastructure.

---

## Highlights

| Area | Capabilities |
| :--- | :--- |
| **Three-Column Workspace** | Collapsible sidebar for smart views (All Notes, Pinned, Checklists, Recently Deleted), nested folders, and tags; middle note list with timestamps; resizable editor pane; live status bar with word count, line/column indicator, `60%`–`200%` zoom, and word-wrap toggle. |
| **Multi-Tab Editing & Session Restore** | Open multiple notes and unsaved scratchpads at once, cycle tabs with `Ctrl+Tab` / `Ctrl+Shift+Tab`, middle-click to close, scroll overflowing tab strips smoothly via mouse wheel, trackpad, or navigation arrows, and restore open tabs and layout automatically across restarts. |
| **Rich Markdown Editor** | Built on Tiptap 3 with H1–H3 headings, bold, italic, underline, strikethrough, highlight, blockquotes, horizontal rules, inline and fenced code blocks, interactive `- [ ]` / `- [x]` checklists, editable tables, and in-note Find and Replace (`Ctrl+F` / `Ctrl+H`). |
| **Local Vault & Full-Text Search** | Plain `.md` files stored on disk and indexed locally with SQLite FTS5 (`Ctrl+K`). Paste from clipboard, drag and drop, or import local images directly into `.assets/images/{note_id}/`. |
| **Security & Recovery** | Optional password-protected locked notes using AES-256-GCM encryption with random 96-bit nonces, plus soft-delete trash with restore and permanent delete. |
| **Themes & Custom UI Colors** | Six built-in themes (Warm Paper, Midnight, Forest, Ocean, Lavender, Sunset) plus Custom UI Colors in Simple mode (accent-driven) and Advanced mode (per-token hex/RGB controls), live preview, WCAG contrast checks with one-click contrast adjustment, and per-theme reset. |
| **Export & Print** | Export individual notes to Markdown (`.md`), Plain Text (`.txt`), or HTML (`.html`), or print / save to PDF through the Windows print dialog. |
| **Installed & Portable Modes** | Per-user NSIS Windows installer and self-contained Portable ZIP archive with isolated vault data and WebView2 runtime cache. |

---

## Screenshots

### Warm Paper Workspace

<p align="center">
  <img src="docs/screenshots/workspace-warm-paper.png" alt="Notebox Warm Paper workspace" width="860" />
  <br />
  <em>Three-column Warm Paper workspace showing folders, note list, tab strip, and Markdown editor.</em>
</p>

### Midnight Theme

<p align="center">
  <img src="docs/screenshots/workspace-midnight.png" alt="Notebox Midnight theme" width="860" />
  <br />
  <em>Midnight dark theme across sidebar, note cards, toolbar, and editor surface.</em>
</p>

### Custom UI Colors

<p align="center">
  <img src="docs/screenshots/custom-ui-colors.png" alt="Notebox Custom UI Colors panel" width="860" />
  <br />
  <em>Appearance settings with Simple and Advanced Custom UI Colors controls, live preview, and WCAG contrast checks.</em>
</p>

### Find and Replace

<p align="center">
  <img src="docs/screenshots/find-replace.png" alt="Notebox Find and Replace" width="860" />
  <br />
  <em>In-note Find and Replace bar for match navigation and batch replacement.</em>
</p>

---

## Installation

### System Requirements

- Windows 10 (version 1809 or later) or Windows 11, 64-bit (`x64`)
- Microsoft Edge WebView2 Runtime (preinstalled on most Windows 10/11 systems; the installer downloads the runtime automatically if missing)

### Download (`v1.0.0`)

Download the latest stable release from the **[Notebox v1.0.0 Release](https://github.com/RetsardCo/Notebox/releases/tag/v1.0.0)** page:

| Distribution | Artifact | Direct Download |
| :--- | :--- | :--- |
| **Windows Installer (NSIS)** | Per-user setup executable | [Notebox-1.0.0-win-x64-setup.exe](https://github.com/RetsardCo/Notebox/releases/download/v1.0.0/Notebox-1.0.0-win-x64-setup.exe) |
| **Portable Edition (ZIP)** | Self-contained folder archive | [Notebox-1.0.0-win-x64-portable.zip](https://github.com/RetsardCo/Notebox/releases/download/v1.0.0/Notebox-1.0.0-win-x64-portable.zip) |
| **Checksums** | Published SHA-256 manifest | [SHA256SUMS.txt](https://github.com/RetsardCo/Notebox/releases/download/v1.0.0/SHA256SUMS.txt) |

### Installed Mode (NSIS Installer)

Run [Notebox-1.0.0-win-x64-setup.exe](https://github.com/RetsardCo/Notebox/releases/download/v1.0.0/Notebox-1.0.0-win-x64-setup.exe):

- Installs per-user into `%LOCALAPPDATA%\Notebox\notebox.exe` without requiring administrator privileges.
- Uninstalling removes the application binaries and shortcuts while keeping your notes vault intact.

### Portable Mode (ZIP Archive)

Download [Notebox-1.0.0-win-x64-portable.zip](https://github.com/RetsardCo/Notebox/releases/download/v1.0.0/Notebox-1.0.0-win-x64-portable.zip) and extract the entire archive into a writable folder (such as `D:\Apps\Notebox\` or a USB drive) before launching `notebox.exe`:

- Do not launch `notebox.exe` directly from inside Windows Explorer's ZIP preview; `portable.flag` must sit alongside the executable.
- Portable Mode keeps all vault data and the WebView2 runtime cache inside the extracted folder and does not read or modify an Installed Mode vault.
- For safety, Portable Mode refuses to start inside read-only folders or protected system and installation paths.

### Verifying Downloads

Release binaries are currently unsigned. Verify your downloaded file against [SHA256SUMS.txt](https://github.com/RetsardCo/Notebox/releases/download/v1.0.0/SHA256SUMS.txt) in PowerShell before running it:

```powershell
Get-FileHash .\Notebox-1.0.0-win-x64-setup.exe -Algorithm SHA256
```

Compare the computed hash against the matching entry in `SHA256SUMS.txt`.

---

## Data and Storage

### Installed Mode Layout

- **Configuration pointer:** `%LOCALAPPDATA%\NoteboxData\config.json`
- **Default vault directory:** `%LOCALAPPDATA%\NoteboxData\vault\`
  - Note folders and `.md` files
  - `.assets\images\` — locally stored note images
  - `.notebox\notebox.db` — SQLite FTS5 index and metadata
  - `.notebox\session.json` — open tabs, layout, theme, and custom UI colors

Existing vaults stored in the legacy `%USERPROFILE%\Documents\Notebox\` location are detected automatically and can be moved to `%LOCALAPPDATA%\NoteboxData\vault\` using the built-in journaled migration tool with verification and rollback support.

### Portable Mode Layout

- `<portable_dir>\notebox.exe`
- `<portable_dir>\portable.flag` — activates Portable Mode
- `<portable_dir>\vault\` — Markdown files, `.assets\images\`, and `.notebox\`
- `<portable_dir>\runtime-cache\` — isolated WebView2 profile and cache

To back up your data in either mode, close Notebox and copy the `vault\` directory.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+N` | New note |
| `Ctrl+T` | New scratchpad tab |
| `Ctrl+W` | Close active tab |
| `Ctrl+S` | Save active note immediately |
| `Ctrl+Shift+S` | Open export and print modal |
| `Ctrl+P` | Print / Export modal |
| `Ctrl+K` | Focus sidebar note search |
| `Ctrl+F` | Open in-note Find and Replace |
| `Ctrl+H` | Toggle in-note Find and Replace |
| `Ctrl+,` | Open Settings |
| `Ctrl+\` | Toggle sidebar |
| `Ctrl+Shift+D` | Toggle light/dark theme |
| `Ctrl+Shift+P` | Pin or unpin active note |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Ctrl+1` / `Ctrl+2` / `Ctrl+3` | Apply Heading 1 / 2 / 3 |
| `Ctrl+Shift+C` | Toggle checklist |
| `Ctrl+Shift+K` | Insert code block |
| `Ctrl+Shift+T` | Insert table |
| `Ctrl+Shift+I` | Insert image |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom editor in / out / reset |

---

## Technical Documentation

| Document | Topic |
| :--- | :--- |
| [Documentation Index](docs/) | Complete repository documentation tree |
| [Storage Path Resolution Spec](docs/storage/PHASE_3_PATH_RESOLUTION_SPEC.md) | Installed vs. Portable mode path resolution and safety boundaries |
| [Vault Migration Design](docs/storage/PHASE_3_MIGRATION_DESIGN.md) | Journaled vault migration from legacy paths with verification and rollback |
| [Distribution Architecture](docs/distribution/PHASE_4_DISTRIBUTION_ARCHITECTURE.md) | Windows x64 NSIS installer, Portable ZIP, and WebView2 runtime packaging |
| [UI Design Specification](docs/internal/Notebox_UI_Design_Specification.md) | Workspace layout, theming tokens, and component design rules |
| [Testing Infrastructure](docs/internal/TEST_INFRA.md) | Frontend and backend automated test architecture |

---

## Development

### Prerequisites

- Node.js (`v20+`)
- Rust and Cargo (`v1.85+`, `x86_64-pc-windows-msvc` toolchain)
- Microsoft Edge WebView2 Runtime

### Run Locally

```powershell
git clone https://github.com/RetsardCo/Notebox.git
cd Notebox
npm install
npm run tauri dev
```

### Verification and Tests

```powershell
npm run check
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --jobs 2
```

### Release Packaging

Build the synchronized NSIS installer, portable ZIP archive, and `SHA256SUMS.txt` into `dist/release/<version>/`:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-release.ps1
```

---

## License

Licensed under the [MIT License](LICENSE). Third-party component licenses and attribution notices are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
