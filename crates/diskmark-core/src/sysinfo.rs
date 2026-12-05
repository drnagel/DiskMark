//! System details for reports.

use std::ffi::CString;
use std::os::raw::c_void;

fn sysctl_string(name: &str) -> Option<String> {
    let cname = CString::new(name).ok()?;
    let mut len: usize = 0;
    // SAFETY: first call asks for the size, second fills a buffer of that size.
    unsafe {
        if libc::sysctlbyname(
            cname.as_ptr(),
            std::ptr::null_mut(),
            &mut len,
            std::ptr::null_mut(),
            0,
        ) != 0
            || len == 0
        {
            return None;
        }
        let mut buf = vec![0u8; len];
        if libc::sysctlbyname(
            cname.as_ptr(),
            buf.as_mut_ptr() as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
        buf.truncate(len);
        let s = String::from_utf8_lossy(&buf)
            .trim_end_matches('\0')
            .trim()
            .to_string();
        (!s.is_empty()).then_some(s)
    }
}

/// "macOS 27.2 (27C123)".
pub fn os_version() -> String {
    let version = sysctl_string("kern.osproductversion").unwrap_or_else(|| "?".into());
    match sysctl_string("kern.osversion") {
        Some(build) => format!("macOS {version} ({build})"),
        None => format!("macOS {version}"),
    }
}

/// "Apple M4 Pro".
pub fn cpu_name() -> String {
    sysctl_string("machdep.cpu.brand_string").unwrap_or_else(|| "unknown CPU".into())
}

/// Mac model identifier, e.g. "Mac16,1".
pub fn model() -> Option<String> {
    sysctl_string("hw.model")
}

/// Local date and time "2026-12-05 14:03:21" for a Unix timestamp.
pub fn local_datetime(unix_secs: u64) -> String {
    let t = unix_secs as libc::time_t;
    // SAFETY: localtime_r fills the zeroed tm.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return unix_secs.to_string();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_system_info() {
        assert!(os_version().starts_with("macOS "));
        assert!(!cpu_name().is_empty());
        assert_eq!(local_datetime(0).len(), 19);
    }
}
