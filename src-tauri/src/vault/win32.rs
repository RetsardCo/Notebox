use crate::vault::VaultDiagnosticKind;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;

#[cfg(windows)]
const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
#[cfg(windows)]
const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
#[cfg(windows)]
const MB_OK_ICONERROR: u32 = 0x0000_0010;

#[cfg(windows)]
unsafe extern "system" {
    fn MoveFileExW(
        lp_existing_file_name: *const u16,
        lp_new_file_name: *const u16,
        dw_flags: u32,
    ) -> i32;

    fn GetDiskFreeSpaceExW(
        lp_directory_name: *const u16,
        lp_free_bytes_available_to_caller: *mut u64,
        lp_total_number_of_bytes: *mut u64,
        lp_total_number_of_free_bytes: *mut u64,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(
        h_wnd: isize,
        lp_text: *const u16,
        lp_caption: *const u16,
        u_type: u32,
    ) -> i32;
}

/// Replaces `dst` atomically with `src` using `MoveFileExW` (write-through) on Windows
/// or `fs::rename` on other platforms.
pub fn replace_file_atomic(src: &Path, dst: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let src_w: Vec<u16> = src.as_os_str().encode_wide().chain(Some(0)).collect();
        let dst_w: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        Err(io::Error::last_os_error())
    }
    #[cfg(not(windows))]
    {
        fs::rename(src, dst)
    }
}

/// Extracts the Windows volume root (`C:\` or `\\server\share\`) when `path` carries a prefix.
pub fn volume_root_for(path: &Path) -> Option<PathBuf> {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => {
            let mut root = PathBuf::from(prefix.as_os_str());
            root.push(std::path::MAIN_SEPARATOR_STR);
            Some(root)
        }
        _ => None,
    }
}

/// Returns `true` when the volume/UNC root for `path` is unmounted or offline.
/// Never treats a missing subfolder on an available local drive as `UnavailableDrive`.
pub fn is_drive_or_share_unavailable(path: &Path) -> bool {
    let Some(root) = volume_root_for(path) else {
        return false;
    };
    match fs::metadata(&root) {
        Ok(_) => false,
        Err(err) => !matches!(err.kind(), io::ErrorKind::PermissionDenied),
    }
}

pub fn classify_io_error_kind(err: &io::Error, path: &Path) -> VaultDiagnosticKind {
    match err.raw_os_error() {
        Some(19) => return VaultDiagnosticKind::ReadOnlyDirectory, // ERROR_WRITE_PROTECT
        Some(20 | 21 | 53 | 55 | 67 | 123) => return VaultDiagnosticKind::UnavailableDrive,
        _ => {}
    }

    if is_drive_or_share_unavailable(path) {
        return VaultDiagnosticKind::UnavailableDrive;
    }

    if err.kind() == io::ErrorKind::PermissionDenied || matches!(err.raw_os_error(), Some(5)) {
        // Distinguish read-only directory (readable, write denied / readonly flag) from opaque permission denial.
        let dir_readable = fs::read_dir(path).is_ok();
        let readonly_attr = fs::metadata(path)
            .map(|m| m.permissions().readonly())
            .unwrap_or(false);
        if dir_readable && readonly_attr {
            return VaultDiagnosticKind::ReadOnlyDirectory;
        }
        return VaultDiagnosticKind::PermissionDenied;
    }

    if err.kind() == io::ErrorKind::NotFound {
        return VaultDiagnosticKind::MissingVault;
    }

    VaultDiagnosticKind::PermissionDenied
}

/// Probes an existing directory for read + write capability using a unique temporary file,
/// cleanly distinguishing `UnavailableDrive`, `MissingVault`, `PermissionDenied`, and `ReadOnlyDirectory`.
pub fn probe_directory_writable(dir: &Path) -> Result<(), VaultDiagnosticKind> {
    if is_drive_or_share_unavailable(dir) {
        return Err(VaultDiagnosticKind::UnavailableDrive);
    }

    let meta = fs::metadata(dir).map_err(|e| classify_io_error_kind(&e, dir))?;
    if !meta.is_dir() {
        return Err(VaultDiagnosticKind::InvalidConfiguration);
    }

    if let Err(err) = fs::read_dir(dir) {
        return Err(classify_io_error_kind(&err, dir));
    }

    let probe_path = dir.join(format!(".nb-write-probe-{}", Uuid::new_v4().simple()));
    match OpenOptions::new().write(true).create_new(true).open(&probe_path) {
        Ok(mut f) => {
            let write_res = f.write_all(b"ok");
            drop(f);
            let _ = fs::remove_file(&probe_path);
            write_res.map_err(|e| classify_io_error_kind(&e, dir))
        }
        Err(err) => {
            let kind = classify_io_error_kind(&err, dir);
            if kind == VaultDiagnosticKind::PermissionDenied && meta.permissions().readonly() {
                return Err(VaultDiagnosticKind::ReadOnlyDirectory);
            }
            Err(kind)
        }
    }
}

/// Returns available free bytes for `path` (or its nearest existing ancestor) via Win32 `GetDiskFreeSpaceExW`.
pub fn get_disk_free_space_bytes(path: &Path) -> io::Result<u64> {
    let mut cursor = Some(path);
    let mut target = None;
    while let Some(curr) = cursor {
        if curr.exists() {
            target = Some(curr.to_path_buf());
            break;
        }
        cursor = curr.parent();
    }
    let resolved = target.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("No existing ancestor found for {}", path.display()),
        )
    })?;

    #[cfg(windows)]
    {
        let dir_w: Vec<u16> = resolved.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut free_avail: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                dir_w.as_ptr(),
                &mut free_avail,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if ok != 0 {
            Ok(free_avail)
        } else {
            Err(io::Error::last_os_error())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = resolved;
        Ok(u64::MAX)
    }
}

/// Detects unhydrated Windows cloud-storage / OneDrive placeholder attributes that would fail offline copy.
pub fn is_onedrive_offline_placeholder(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
        const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
        const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
        let attrs = meta.file_attributes();
        (attrs & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

/// Returns true when `path` is a symlink or Windows NTFS directory junction without following targets.
pub fn is_symlink_or_junction(path: &Path) -> io::Result<bool> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Ok(true);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
            && !is_onedrive_offline_placeholder(&meta)
        {
            // Hydrated OneDrive folders may carry reparse points while still presenting readable dirs,
            // whereas junctions/symlinks fail or have symlink file_type; catch non-directory reparse files or junction-like reparse points carefully.
            if meta.is_dir() {
                // In Rust Windows std, junctions report `file_type().is_symlink() == true`.
                return Ok(false);
            }
        }
    }
    Ok(false)
}

/// Renames a directory with bounded retry backoff to tolerate transient AV / Windows Search Indexer locks.
pub fn rename_dir_with_retries(src: &Path, dst: &Path) -> io::Result<()> {
    let backoffs_ms = [50u64, 100, 150, 250, 400, 400];
    let mut last_err: Option<io::Error> = None;

    for attempt in 0..=backoffs_ms.len() {
        match fs::rename(src, dst) {
            Ok(()) => return Ok(()),
            Err(err) => {
                let transient = err.kind() == io::ErrorKind::PermissionDenied
                    || matches!(err.raw_os_error(), Some(5 | 32));
                if !transient || attempt == backoffs_ms.len() {
                    return Err(err);
                }
                last_err = Some(err);
                std::thread::sleep(std::time::Duration::from_millis(backoffs_ms[attempt]));
            }
        }
    }

    Err(last_err.unwrap_or_else(|| io::Error::other("Directory rename retry exhausted")))
}

/// Displays a native Win32 modal error dialog before WebView2 initializes.
pub fn show_native_error_dialog(title: &str, message: &str) {
    #[cfg(windows)]
    {
        let title_w: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let msg_w: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let _ = MessageBoxW(0, msg_w.as_ptr(), title_w.as_ptr(), MB_OK_ICONERROR);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("[notebox] {}: {}", title, message);
    }
}
