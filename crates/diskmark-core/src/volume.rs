//! Information about the volume that holds the test folder.

use std::ffi::{CStr, CString};
use std::io;
use std::os::raw::{c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeInfo {
    /// Volume name as shown in Finder, e.g. "Macintosh HD - Data" or "Samsung 2TB".
    pub name: String,
    /// Mount point, e.g. "/System/Volumes/Data".
    pub mount_point: String,
    /// Device, e.g. "/dev/disk3s1".
    pub device: String,
    /// File system, e.g. "apfs", "exfat", "smbfs".
    pub fs_type: String,
    pub total_bytes: u64,
    /// Space available to the user.
    pub free_bytes: u64,
}

impl VolumeInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }

    /// Percentage used, rounded down like CrystalDiskMark's drive list.
    pub fn used_percent(&self) -> u64 {
        if self.total_bytes == 0 {
            0
        } else {
            (self.used_bytes() as u128 * 100 / self.total_bytes as u128) as u64
        }
    }

    /// The BSD whole-disk name ("disk3" for "/dev/disk3s1"), when there is one.
    pub fn bsd_disk(&self) -> Option<String> {
        let name = self.device.strip_prefix("/dev/")?;
        if !name.starts_with("disk") {
            return None;
        }
        let rest = &name[4..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        (!digits.is_empty()).then(|| format!("disk{digits}"))
    }
}

/// Reads the volume information for any path on the volume.
pub fn volume_info(path: &Path) -> Result<VolumeInfo, Error> {
    let cpath = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| Error::InvalidTarget(path.to_path_buf()))?;
    // SAFETY: statfs fills the zeroed struct; the path is a valid C string.
    let mut st: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(cpath.as_ptr(), &mut st) } != 0 {
        return Err(Error::io_at(
            "cannot read the volume of",
            path,
            io::Error::last_os_error(),
        ));
    }
    Ok(from_statfs(&st))
}

fn from_statfs(st: &libc::statfs) -> VolumeInfo {
    let mount_point = c_chars(&st.f_mntonname);
    let block = st.f_bsize as u64;
    // The startup disk's user data lives on a separate "Data" volume; Finder shows it under
    // the system volume's name ("Macintosh HD"), so use that.
    let name_source = if mount_point == DATA_VOLUME {
        "/"
    } else {
        mount_point.as_str()
    };
    let name = volume_name(name_source).unwrap_or_else(|| {
        Path::new(&mount_point)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| mount_point.clone())
    });
    VolumeInfo {
        name,
        device: c_chars(&st.f_mntfromname),
        fs_type: c_chars(&st.f_fstypename),
        total_bytes: st.f_blocks.saturating_mul(block),
        free_bytes: st.f_bavail.saturating_mul(block),
        mount_point,
    }
}

const DATA_VOLUME: &str = "/System/Volumes/Data";
const MNT_RDONLY: u32 = 0x0000_0001;
const MNT_DONTBROWSE: u32 = 0x0010_0000;

/// A volume that can be tested, for the app's volume menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestableVolume {
    pub volume: VolumeInfo,
    /// Folder where the test file is created: the home folder for the startup disk (its
    /// root is read-only), the mount point for other volumes.
    pub target_dir: String,
    pub is_startup: bool,
    /// Whether the current user can create files in `target_dir`.
    pub writable: bool,
}

/// Lists the mounted volumes a user would want to test: the startup disk first, then the
/// others by name. System volumes (VM, Preboot, Recovery…), read-only and hidden volumes
/// are left out.
pub fn list_volumes() -> Result<Vec<TestableVolume>, Error> {
    // SAFETY: the first call returns the count; the second fills a buffer of that size.
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    if count < 0 {
        return Err(Error::io("cannot list volumes", io::Error::last_os_error()));
    }
    let mut buf: Vec<libc::statfs> = vec![unsafe { std::mem::zeroed() }; count as usize + 8];
    let size = (buf.len() * std::mem::size_of::<libc::statfs>()) as libc::c_int;
    let n = unsafe { libc::getfsstat(buf.as_mut_ptr(), size, libc::MNT_NOWAIT) };
    if n < 0 {
        return Err(Error::io("cannot list volumes", io::Error::last_os_error()));
    }
    buf.truncate(n as usize);

    let home = std::env::var("HOME").unwrap_or_default();
    let mut out = Vec::new();
    for st in &buf {
        let mount = c_chars(&st.f_mntonname);
        let fs = c_chars(&st.f_fstypename);
        let flags = st.f_flags;
        let is_data = mount == DATA_VOLUME;
        if !is_data
            && (mount == "/"
                || mount.starts_with("/System/Volumes/")
                || matches!(fs.as_str(), "devfs" | "autofs" | "nullfs" | "lifs")
                || flags & MNT_DONTBROWSE != 0
                || flags & MNT_RDONLY != 0)
        {
            continue;
        }
        let target_dir = if is_data && !home.is_empty() {
            home.clone()
        } else {
            mount.clone()
        };
        out.push(TestableVolume {
            volume: from_statfs(st),
            writable: is_writable(&target_dir),
            target_dir,
            is_startup: is_data,
        });
    }
    out.sort_by(|a, b| {
        b.is_startup.cmp(&a.is_startup).then_with(|| {
            a.volume
                .name
                .to_lowercase()
                .cmp(&b.volume.name.to_lowercase())
        })
    });
    Ok(out)
}

fn is_writable(dir: &str) -> bool {
    CString::new(dir)
        .map(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
        .unwrap_or(false)
}

fn c_chars(buf: &[c_char]) -> String {
    // SAFETY: statfs strings are NUL-terminated within their arrays.
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

#[repr(C)]
struct AttrList {
    bitmapcount: u16,
    reserved: u16,
    commonattr: u32,
    volattr: u32,
    dirattr: u32,
    fileattr: u32,
    forkattr: u32,
}

const ATTR_BIT_MAP_COUNT: u16 = 5;
const ATTR_VOL_INFO: u32 = 0x8000_0000;
const ATTR_VOL_NAME: u32 = 0x0000_2000;

extern "C" {
    fn getattrlist(
        path: *const c_char,
        attr_list: *mut c_void,
        attr_buf: *mut c_void,
        attr_buf_size: usize,
        options: u32,
    ) -> c_int;
}

/// The volume's display name, read with `getattrlist(ATTR_VOL_NAME)` on its mount point.
fn volume_name(mount_point: &str) -> Option<String> {
    let path = CString::new(mount_point).ok()?;
    let mut list = AttrList {
        bitmapcount: ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: ATTR_VOL_INFO | ATTR_VOL_NAME,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    // Layout: u32 total length, then attrreference_t { i32 offset, u32 length }, then data.
    let mut buf = [0u8; 4 + 8 + 1024];
    // SAFETY: valid path, attribute list and buffer of the stated size.
    let r = unsafe {
        getattrlist(
            path.as_ptr(),
            (&mut list as *mut AttrList).cast(),
            buf.as_mut_ptr().cast(),
            buf.len(),
            0,
        )
    };
    if r != 0 {
        return None;
    }
    let total = u32::from_ne_bytes(buf[0..4].try_into().ok()?) as usize;
    let offset = i32::from_ne_bytes(buf[4..8].try_into().ok()?);
    let length = u32::from_ne_bytes(buf[8..12].try_into().ok()?) as usize;
    let start = 4usize.checked_add_signed(offset as isize)?;
    let end = start.checked_add(length)?;
    if end > buf.len() || end > total.max(12) + 1024 {
        return None;
    }
    let raw = &buf[start..end];
    let raw = raw.split(|&b| b == 0).next()?;
    let name = String::from_utf8_lossy(raw).into_owned();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_root_volume() {
        let v = volume_info(Path::new("/")).unwrap();
        assert_eq!(v.mount_point, "/");
        assert!(v.total_bytes > 0);
        assert!(v.free_bytes <= v.total_bytes);
        assert!(!v.name.is_empty());
        let data = volume_info(Path::new("/System/Volumes/Data")).unwrap();
        assert_eq!(data.name, v.name);
    }

    #[test]
    fn lists_startup_volume_first() {
        let list = list_volumes().unwrap();
        let first = list.first().expect("at least the startup disk");
        assert!(first.is_startup);
        assert_eq!(first.volume.mount_point, DATA_VOLUME);
        assert!(first.writable);
        assert!(list
            .iter()
            .all(|v| !v.volume.mount_point.starts_with("/System/Volumes/VM")));
    }

    #[test]
    fn bsd_disk_name() {
        let mut v = volume_info(Path::new("/")).unwrap();
        v.device = "/dev/disk3s1s1".into();
        assert_eq!(v.bsd_disk().as_deref(), Some("disk3"));
        v.device = "//user@server/share".into();
        assert_eq!(v.bsd_disk(), None);
    }
}
