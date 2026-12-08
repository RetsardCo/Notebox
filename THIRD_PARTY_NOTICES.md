# Third-Party Notices

Notebox itself is licensed under the [MIT License](LICENSE).

Third-party libraries and components included in Notebox source builds or binary distributions retain their own original licenses and copyright notices. Including them in Notebox does not relicense those components under the MIT License.

Complete resolved dependency versions are recorded in `src-tauri/Cargo.lock` and `package-lock.json`.

---

## Mozilla Public License 2.0 (MPL-2.0) Components

Notebox's Windows binary (`notebox.exe`) links five unmodified transitive Rust crates licensed under the **Mozilla Public License, version 2.0 (MPL-2.0)**. Under Section 3.3 of the MPL-2.0 (*Distribution of a Larger Work*), these files remain governed by the MPL-2.0, and their source code is available from the upstream repositories and crates.io locations listed below:

| Crate | Version | Dependency Path | License | Upstream Source |
| :--- | :--- | :--- | :--- | :--- |
| `cssparser` | `0.37.0` | `tauri-utils` -> `dom_query` | MPL-2.0 | https://github.com/servo/rust-cssparser / https://crates.io/crates/cssparser/0.37.0 |
| `cssparser-macros` | `0.7.1` | `cssparser` | MPL-2.0 | https://github.com/servo/rust-cssparser / https://crates.io/crates/cssparser-macros/0.7.1 |
| `dtoa-short` | `0.3.5` | `cssparser` | MPL-2.0 | https://github.com/upsuper/dtoa-short / https://crates.io/crates/dtoa-short/0.3.5 |
| `option-ext` | `0.2.0` | `dirs` -> `dirs-sys` | MPL-2.0 | https://github.com/soc/option-ext / https://crates.io/crates/option-ext/0.2.0 |
| `selectors` | `0.38.0` | `tauri-utils` -> `dom_query` | MPL-2.0 | https://github.com/servo/stylo / https://crates.io/crates/selectors/0.38.0 |

*(Note: `lightningcss` packages in `package-lock.json` are `MPL-2.0` build-time development dependencies of `@tailwindcss/vite` and are not bundled into distributed binaries.)*

---

## Other Permissive & Copyleft-Free Runtime Dependencies

### Rust Crates (`src-tauri/Cargo.toml` & `src-tauri/Cargo.lock`)

| Component | Version | License | Upstream Source |
| :--- | :--- | :--- | :--- |
| `tauri` | `2.12.5` | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| `tauri-plugin-opener` | `2.7.2` | Apache-2.0 OR MIT | https://github.com/tauri-apps/plugins-workspace |
| `wry` | `0.57.1` | Apache-2.0 OR MIT | https://github.com/tauri-apps/wry |
| `tao` | `0.37.2` | Apache-2.0 | https://github.com/tauri-apps/tao |
| `dpi` | `0.1.2` | Apache-2.0 AND MIT | https://github.com/rust-windowing/winit |
| `rusqlite` | `0.33.0` | MIT | https://github.com/rusqlite/rusqlite |
| `libsqlite3-sys` (bundled SQLite) | `0.31.0` | MIT (SQLite core is Public Domain) | https://github.com/rusqlite/rusqlite |
| `aes-gcm` | `0.10.3` | Apache-2.0 OR MIT | https://github.com/RustCrypto/AEADs |
| `subtle` | `2.6.1` | BSD-3-Clause | https://github.com/dalek-cryptography/subtle |
| `sha2` | `0.10.9` | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| `serde` / `serde_json` | `1.0.229` / `1.0.154` | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `chrono` | `0.4.45` | MIT OR Apache-2.0 | https://github.com/chronotope/chrono |
| `dirs` | `6.0.0` | MIT OR Apache-2.0 | https://github.com/dirs-dev/dirs-rs |
| `uuid` | `1.29.0` | Apache-2.0 OR MIT | https://github.com/uuid-rs/uuid |
| `base64` | `0.22.1` | MIT OR Apache-2.0 | https://github.com/marshallpierce/rust-base64 |
| `walkdir` | `2.5.0` | Unlicense/MIT | https://github.com/BurntSushi/rust-walkdir |
| `brotli` | `9.1.1` | BSD-3-Clause AND MIT | https://github.com/dropbox/rust-brotli |
| `alloc-no-stdlib` / `alloc-stdlib` | `3.0.0` / `0.3.0` | BSD-3-Clause | https://github.com/dropbox/rust-alloc-no-stdlib |
| `foldhash` | `0.1.5` / `0.2.0` | Zlib | https://github.com/orlp/foldhash |
| `zlib-rs` | `0.6.8` | Zlib | https://github.com/trifectatechfoundation/zlib-rs |
| `icu_*` Unicode data crates | `2.x` | Unicode-3.0 | https://github.com/unicode-org/icu4x |

### Frontend Packages (`package.json` & `package-lock.json`)

| Package | Version | License | Upstream Source |
| :--- | :--- | :--- | :--- |
| `svelte` | `5.57.3` | MIT | https://github.com/sveltejs/svelte |
| `@tauri-apps/api` | `2.12.4` | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri |
| `@tauri-apps/plugin-opener` | `2.7.2` | MIT OR Apache-2.0 | https://github.com/tauri-apps/plugins-workspace |
| `@tiptap/*` & ProseMirror packages | `3.32.2` | MIT | https://github.com/ueberdosis/tiptap |
| `marked` | `18.1.2` | MIT | https://github.com/markedjs/marked |
| `@lucide/svelte` | `1.66.0` | ISC | https://github.com/lucide-icons/lucide |
| `aria-query` / `axobject-query` | `5.3.1` / `4.1.0` | Apache-2.0 | https://github.com/A11yance/aria-query |

---

## System Runtime Prerequisite

Notebox relies on the **Microsoft Edge WebView2 Runtime** on Windows 10/11 (installed or downloaded separately by the Windows installer, not redistributed as modified source code inside Notebox).
