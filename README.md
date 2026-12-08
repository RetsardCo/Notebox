# Notebox

Local-first desktop note-taking application for Windows 10 and Windows 11 (x64).

Notebox combines a three-column workspace, multi-tab editing with session restore, and plain-file Markdown storage indexed locally with SQLite FTS5. Notes stay on your machine with no account, telemetry, or cloud dependency.

## Screenshots

### Warm Paper Workspace
![Notebox Warm Paper workspace](docs/screenshots/workspace-warm-paper.png)

### Midnight Theme
![Notebox Midnight theme](docs/screenshots/workspace-midnight.png)

### Custom UI Colors
![Notebox Custom UI Colors panel](docs/screenshots/custom-ui-colors.png)

### Find and Replace
![Notebox Find and Replace](docs/screenshots/find-replace.png)

## Features

### Workspace and Navigation
- **Three-column layout:** Collapsible sidebar for smart views, folders, and tags; middle list with note cards and timestamps; resizable editor pane.
- **Multi-tab editing:** Open multiple notes or unsaved scratchpad tabs at once, switch tabs from the keyboard (`Ctrl+Tab` / `Ctrl+Shift+Tab`), middle-click to close, and scroll overflowing tab strips smoothly with mouse wheel, trackpad, or navigation arrows.
- **Session restore and auto-save:** Edits save automatically in the background. Reopening Notebox restores open tabs, unsaved scratchpads, and workspace state.
- **Status bar:** Live word count, line/column indicator, editor zoom (`60%` to `200%`), and word-wrap toggle.

### Editing and Formatting
- **Rich Markdown editor (Tiptap):** Headings (H1–H3), bold, italic, underline, strikethrough, highlight, blockquotes, horizontal rules, inline code, and fenced code blocks stored as standard `.md` files.
- **Checklists and tables:** Interactive task lists mapped to `- [ ]` / `- [x]` and editable Markdown tables.
- **Local images:** Paste from clipboard, drag and drop, or import images via file picker. Images are stored inside the vault under `.assets/images/{note_id}/`.
- **Find and replace:** In-note search, replace, and replace-all (`Ctrl+F` or `Ctrl+H`).

### Organization, Security, and Export
- **Folders, tags, and smart views:** Hierarchical folders on disk, automatic `#tag` indexing with color labels, plus quick views for All Notes, Pinned, Checklists, and Recently Deleted.
- **Full-text search:** Local SQLite FTS5 search across note titles and bodies (`Ctrl+K`).
- **Locked notes:** Optional password protection using AES-256-GCM encryption with random 96-bit nonces.
- **Trash and recovery:** Soft-delete notes with restore or permanent delete.
- **Export and print:** Export individual notes to Markdown (`.md`), Plain Text (`.txt`), or HTML (`.html`), or print / save to PDF through the Windows print dialog.

### Themes and Custom UI Colors
- **Six built-in themes:** Warm Paper, Midnight, Forest, Ocean, Lavender, and Sunset.
- **Custom UI Colors:** Override theme colors in Settings -> Appearance using either Simple mode (accent color with automatic adapted states) or Advanced mode (per-token hex and RGB controls for backgrounds, surface, text, border, hover, selection, and accent). Includes live preview, WCAG contrast checks with one-click contrast adjustment, and per-theme reset.

## Installation and Distribution (Windows x64)

### System Requirements
- Windows 10 (version 1809 or later) or Windows 11, 64-bit (x64)
- Microsoft Edge WebView2 Runtime (preinstalled on most Windows 10/11 systems; the installer downloads the runtime automatically if missing)

### Installed Mode (NSIS Installer)
Download `Notebox-1.0.0-win-x64-setup.exe` from the [Releases](https://github.com/RetsardCo/Notebox/releases) page and run it.
- Installs per-user into `%LOCALAPPDATA%\Notebox\notebox.exe` without requiring administrator privileges.
- Uninstalling removes the application binaries and shortcuts while keeping your notes vault intact.

### Portable Mode (ZIP Archive)
Download `Notebox-1.0.0-win-x64-portable.zip` and extract the entire archive to a writable folder (such as `D:\Apps\Notebox\` or a USB drive) before running `notebox.exe`.
- Do not launch `notebox.exe` directly from inside Windows Explorer's ZIP preview; `portable.flag` must sit next to the executable.
- Portable Mode keeps all vault data and WebView2 cache inside the extracted folder and does not read or modify an Installed Mode vault.
- For safety, Portable Mode refuses to start inside read-only folders or protected system/installed paths.

### Verifying Downloads
Release artifacts are unsigned and published alongside `SHA256SUMS.txt`. Verify a download in PowerShell:

```powershell
Get-FileHash .\Notebox-1.0.0-win-x64-setup.exe -Algorithm SHA256
```

Compare the output against the matching entry in `SHA256SUMS.txt`.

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

## Technology Stack

- **Desktop shell:** Tauri 2 (Windows WebView2)
- **Backend:** Rust (Edition 2024), `rusqlite` with bundled SQLite FTS5, `aes-gcm`, `sha2`, `serde`
- **Frontend:** Svelte 5 (Runes), TypeScript, Tailwind CSS v4, Vite
- **Editor:** Tiptap 3 (ProseMirror), `marked`
- **Icons:** Lucide (`@lucide/svelte`)

## Development

### Prerequisites
- Node.js (v20+)
- Rust and Cargo (v1.85+, `x86_64-pc-windows-msvc` toolchain)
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

## License

Licensed under the [MIT License](LICENSE). Third-party component licenses and notices are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
