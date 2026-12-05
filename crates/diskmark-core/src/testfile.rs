//! The benchmark's test file: created uncached, preallocated and filled, then deleted.

use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::buffer::{AlignedBuf, Rng};
use crate::config::DataPattern;
use crate::error::Error;
use crate::units::MIB;

const FILL_CHUNK: usize = MIB as usize;

pub(crate) struct TestFile {
    dir: PathBuf,
    path: PathBuf,
    file: File,
    len: u64,
}

impl TestFile {
    /// Creates `<parent>/.diskmark-<pid>/diskmark.tmp` of `len` bytes (a multiple of 1 MiB),
    /// filled with `data`. The folder is hidden from Spotlight and Time Machine. Everything is
    /// removed when the value is dropped, including when creation fails half way.
    pub fn create(
        parent: &Path,
        len: u64,
        data: DataPattern,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Self, Error> {
        debug_assert!(len > 0 && len % MIB == 0);
        let dir = parent.join(format!(".diskmark-{}", std::process::id()));
        fs::create_dir(&dir).map_err(|e| Error::io_at("cannot create the test folder", &dir, e))?;
        let _ = File::create(dir.join(".metadata_never_index"));
        exclude_from_time_machine(&dir);

        let path = dir.join("diskmark.tmp");
        let file = match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(f) => f,
            Err(e) => {
                let _ = fs::remove_file(dir.join(".metadata_never_index"));
                let _ = fs::remove_dir(&dir);
                return Err(Error::io_at("cannot create the test file", &path, e));
            }
        };
        // From here on, Drop cleans up.
        let tf = TestFile {
            dir,
            path,
            file,
            len,
        };

        set_uncached(&tf.file)
            .map_err(|e| Error::io("cannot turn off caching for the test file", e))?;
        preallocate(&tf.file, len)
            .map_err(|e| Error::io("cannot reserve space for the test file", e))?;
        tf.file
            .set_len(len)
            .map_err(|e| Error::io("cannot set the test file size", e))?;

        let mut buf = AlignedBuf::new(FILL_CHUNK);
        let mut rng = Rng::seeded(0xF111);
        let mut written = 0u64;
        progress(0, len);
        while written < len {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            if data == DataPattern::Random {
                rng.fill(buf.as_mut_slice());
            }
            tf.file
                .write_all_at(buf.as_slice(), written)
                .map_err(|e| Error::io("cannot write the test file", e))?;
            written += FILL_CHUNK as u64;
            progress(written, len);
        }
        tf.full_sync()
            .map_err(|e| Error::io("cannot flush the test file", e))?;
        Ok(tf)
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    /// Flushes the file and asks the drive to write its volatile cache to permanent storage
    /// (`F_FULLFSYNC`; a plain `fsync` on macOS does not flush the drive's cache).
    pub fn full_sync(&self) -> io::Result<()> {
        // SAFETY: valid open descriptor; F_FULLFSYNC takes no argument.
        let r = unsafe { libc::fcntl(self.file.as_raw_fd(), libc::F_FULLFSYNC) };
        if r == -1 {
            // Some file systems (e.g. network shares) do not support it.
            return self.file.sync_all();
        }
        Ok(())
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.dir.join(".metadata_never_index"));
        let _ = fs::remove_dir(&self.dir);
    }
}

/// Bypasses the unified buffer cache (macOS's equivalent of `O_DIRECT`) and turns off
/// read-ahead, so reads and writes go to the drive.
fn set_uncached(file: &File) -> io::Result<()> {
    let fd = file.as_raw_fd();
    // SAFETY: valid descriptor; both commands take an int argument.
    unsafe {
        if libc::fcntl(fd, libc::F_NOCACHE, 1) == -1 {
            return Err(io::Error::last_os_error());
        }
        if libc::fcntl(fd, libc::F_RDAHEAD, 0) == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Reserves the file's space up front, contiguous if possible, so the file system does not
/// allocate (or run out of space) during the measurements.
fn preallocate(file: &File, len: u64) -> io::Result<()> {
    let fd = file.as_raw_fd();
    let mut store = libc::fstore_t {
        fst_flags: libc::F_ALLOCATECONTIG | libc::F_ALLOCATEALL,
        fst_posmode: libc::F_PEOFPOSMODE,
        fst_offset: 0,
        fst_length: len as libc::off_t,
        fst_bytesalloc: 0,
    };
    // SAFETY: valid descriptor and a properly initialized fstore_t.
    unsafe {
        if libc::fcntl(fd, libc::F_PREALLOCATE, &mut store) != -1 {
            return Ok(());
        }
        store.fst_flags = libc::F_ALLOCATEALL;
        if libc::fcntl(fd, libc::F_PREALLOCATE, &mut store) != -1 {
            return Ok(());
        }
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        // Not supported (e.g. some network or FAT volumes): writing the file allocates it.
        Some(libc::ENOTSUP) | Some(libc::EINVAL) => Ok(()),
        _ => Err(err),
    }
}

/// Marks the folder as excluded from Time Machine, the same way `tmutil addexclusion` does
/// for a sticky exclusion: the `com.apple.metadata:com_apple_backup_excludeItem` attribute
/// holding the binary property list string "com.apple.backupd". Failure is not important.
fn exclude_from_time_machine(dir: &Path) {
    let Ok(path) = CString::new(dir.as_os_str().as_bytes()) else {
        return;
    };
    let name = c"com.apple.metadata:com_apple_backup_excludeItem";
    let value = bplist_string("com.apple.backupd");
    // SAFETY: valid C strings and a buffer of the given length.
    unsafe {
        libc::setxattr(
            path.as_ptr(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        );
    }
}

/// Binary property list (`bplist00`) whose only object is an ASCII string of < 256 bytes.
fn bplist_string(s: &str) -> Vec<u8> {
    assert!(s.is_ascii() && s.len() < 256);
    let mut out = b"bplist00".to_vec();
    let object_offset = out.len() as u8;
    if s.len() < 15 {
        out.push(0x50 | s.len() as u8);
    } else {
        out.extend_from_slice(&[0x5F, 0x10, s.len() as u8]);
    }
    out.extend_from_slice(s.as_bytes());
    let table_offset = out.len() as u64;
    out.push(object_offset);
    // Trailer: 6 unused bytes, offset size, ref size, object count, top object, table offset.
    out.extend_from_slice(&[0; 6]);
    out.extend_from_slice(&[1, 1]);
    out.extend_from_slice(&1u64.to_be_bytes());
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&table_offset.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bplist_string_layout() {
        let b = bplist_string("com.apple.backupd");
        assert_eq!(&b[..8], b"bplist00");
        assert_eq!(&b[8..11], &[0x5F, 0x10, 17]);
        assert_eq!(&b[11..28], b"com.apple.backupd");
        assert_eq!(b[28], 8); // offset table: object at byte 8
        assert_eq!(b.len(), 29 + 32);
        assert_eq!(&b[b.len() - 8..], &28u64.to_be_bytes());
    }
}
