use crate::vault::win32::classify_io_error_kind;
use crate::vault::VaultDiagnosticKind;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;

/// Holds an OS-managed lock file handle for the lifetime of the running Notebox process.
#[derive(Debug)]
pub struct VaultLock {
    pub path: PathBuf,
    _file: File,
}

impl VaultLock {
    pub fn acquire(lock_dir: &Path) -> Result<Self, VaultDiagnosticKind> {
        fs::create_dir_all(lock_dir).map_err(|e| classify_io_error_kind(&e, lock_dir))?;
        let lock_path = lock_dir.join(".vault.lock");

        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create(true);
        #[cfg(windows)]
        {
            // Exclusive Win32 file handle automatically released by the OS on process exit/crash.
            opts.share_mode(0);
        }

        let file = opts.open(&lock_path).map_err(|e| classify_io_error_kind(&e, &lock_path))?;
        Ok(Self {
            path: lock_path,
            _file: file,
        })
    }
}
