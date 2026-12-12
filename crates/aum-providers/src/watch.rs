//! Event-driven directory watcher (owner Q10.4): no polling.
//!
//! Watches a single directory (non-recursive) with `ReadDirectoryChangesW` and
//! reports which file names changed. Watching the parent directory catches both
//! in-place writes and replace-by-rename. A buffer overflow is reported as
//! [`DirEvent::Overflow`], after which the caller must re-read once (Astra P-007 note).
//! The blocking wait parks one idle thread; [`DirWatcher::stopper`] cancels it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirEvent {
    /// File names (relative to the watched directory) that changed, deduplicated.
    Changed(Vec<String>),
    /// Too many changes to report individually; re-read everything of interest.
    Overflow,
}

/// Returns true if `names` contains `target`, compared case-insensitively (NTFS).
pub fn touches(names: &[String], target: &str) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(target))
}

#[cfg(windows)]
pub use imp::{DirWatcher, Stopper};

#[cfg(windows)]
mod imp {
    use super::DirEvent;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_FILE_NAME,
        FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
    };
    use windows_sys::Win32::System::IO::CancelIoEx;

    const ERROR_OPERATION_ABORTED: u32 = 995;
    const ERROR_NOTIFY_ENUM_DIR: u32 = 1022;

    pub struct DirWatcher {
        handle: HANDLE,
        /// DWORD-aligned buffer required by ReadDirectoryChangesW.
        buf: Vec<u32>,
    }

    // The handle is owned exclusively; cancellation goes through `Stopper`.
    unsafe impl Send for DirWatcher {}

    /// Cancels a blocked [`DirWatcher::wait`] from another thread.
    #[derive(Clone, Copy)]
    pub struct Stopper(usize);

    impl Stopper {
        pub fn stop(self) {
            // SAFETY: CancelIoEx on a handle value; harmless if the handle has closed.
            unsafe { CancelIoEx(self.0 as HANDLE, std::ptr::null()) };
        }
    }

    impl DirWatcher {
        pub fn open(dir: &Path) -> std::io::Result<Self> {
            let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
            // SAFETY: valid NUL-terminated path; flags open a directory handle for listing.
            let handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    FILE_LIST_DIRECTORY,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS,
                    std::ptr::null_mut(),
                )
            };
            if handle == INVALID_HANDLE_VALUE {
                return Err(std::io::Error::last_os_error());
            }
            Ok(DirWatcher {
                handle,
                buf: vec![0u32; 16 * 1024],
            })
        }

        pub fn stopper(&self) -> Stopper {
            Stopper(self.handle as usize)
        }

        /// Blocks until changes occur. `Err(Interrupted)` after [`Stopper::stop`].
        pub fn wait(&mut self) -> std::io::Result<DirEvent> {
            let mut bytes: u32 = 0;
            let len = u32::try_from(self.buf.len() * 4).unwrap_or(u32::MAX);
            // SAFETY: buffer is DWORD-aligned and `len` bytes long; synchronous call.
            let ok = unsafe {
                ReadDirectoryChangesW(
                    self.handle,
                    self.buf.as_mut_ptr().cast(),
                    len,
                    0,
                    FILE_NOTIFY_CHANGE_LAST_WRITE
                        | FILE_NOTIFY_CHANGE_FILE_NAME
                        | FILE_NOTIFY_CHANGE_SIZE,
                    &mut bytes,
                    std::ptr::null_mut(),
                    None,
                )
            };
            if ok == 0 {
                // SAFETY: trivially safe.
                return match unsafe { GetLastError() } {
                    ERROR_OPERATION_ABORTED => Err(std::io::ErrorKind::Interrupted.into()),
                    ERROR_NOTIFY_ENUM_DIR => Ok(DirEvent::Overflow),
                    _ => Err(std::io::Error::last_os_error()),
                };
            }
            if bytes == 0 {
                return Ok(DirEvent::Overflow);
            }
            Ok(DirEvent::Changed(parse_records(&self.buf, bytes as usize)))
        }
    }

    impl Drop for DirWatcher {
        fn drop(&mut self) {
            // SAFETY: handle owned by this watcher.
            unsafe { CloseHandle(self.handle) };
        }
    }

    /// Walks the FILE_NOTIFY_INFORMATION chain with bounds checks.
    fn parse_records(buf: &[u32], valid: usize) -> Vec<String> {
        let base = buf.as_ptr().cast::<u8>();
        let total = valid.min(buf.len() * 4);
        let header = std::mem::offset_of!(FILE_NOTIFY_INFORMATION, FileName);
        let mut names: Vec<String> = Vec::new();
        let mut off = 0usize;
        while off + header <= total {
            // SAFETY: `off` is within the valid region and 4-byte aligned per the API contract.
            let info = unsafe { &*base.add(off).cast::<FILE_NOTIFY_INFORMATION>() };
            let name_len = info.FileNameLength as usize;
            if off + header + name_len > total {
                break;
            }
            // SAFETY: bounds checked above; UTF-16 code units.
            let units = unsafe {
                std::slice::from_raw_parts(base.add(off + header).cast::<u16>(), name_len / 2)
            };
            let name = String::from_utf16_lossy(units);
            if !names.contains(&name) {
                names.push(name);
            }
            let next = info.NextEntryOffset as usize;
            if next == 0 {
                break;
            }
            off += next;
        }
        names
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::Duration;

        #[test]
        fn reports_writes_renames_and_can_be_stopped() {
            let dir = std::env::temp_dir().join(format!("aum-watch-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let mut w = DirWatcher::open(&dir).unwrap();
            let stop = w.stopper();
            let d2 = dir.clone();
            let writer = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                std::fs::write(d2.join(".claude.json.tmp"), b"{}").unwrap();
                std::fs::rename(d2.join(".claude.json.tmp"), d2.join(".claude.json")).unwrap();
            });
            let mut seen = Vec::new();
            while !super::super::touches(&seen, ".claude.json") {
                match w.wait().unwrap() {
                    DirEvent::Changed(n) => seen.extend(n),
                    DirEvent::Overflow => break,
                }
            }
            writer.join().unwrap();
            assert!(super::super::touches(&seen, ".CLAUDE.JSON"));
            let t = std::thread::spawn(move || w.wait().map(|_| ()).unwrap_err().kind());
            std::thread::sleep(Duration::from_millis(100));
            stop.stop();
            assert_eq!(t.join().unwrap(), std::io::ErrorKind::Interrupted);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
