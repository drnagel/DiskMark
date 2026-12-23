//! Keeps macOS from slowing the benchmark's own I/O.
//!
//! When a process has low disk priority (App Nap, `taskpolicy`, background agents) and any
//! other process uses the same drive, macOS holds back each of its requests for tens of
//! milliseconds, so 1 MiB writes can drop from thousands of MB/s to about 40 MB/s.

// <sys/resource.h>; not in the `libc` crate.
const IOPOL_TYPE_DISK: libc::c_int = 0;
const IOPOL_SCOPE_PROCESS: libc::c_int = 0;
const IOPOL_SCOPE_THREAD: libc::c_int = 1;
const IOPOL_IMPORTANT: libc::c_int = 1;

extern "C" {
    fn setiopolicy_np(iotype: libc::c_int, scope: libc::c_int, policy: libc::c_int) -> libc::c_int;
    fn getiopolicy_np(iotype: libc::c_int, scope: libc::c_int) -> libc::c_int;
}

/// Normal disk priority for the process while the value lives; the earlier policy is put
/// back on drop.
pub(crate) struct NormalDiskPriority {
    before: libc::c_int,
}

impl NormalDiskPriority {
    pub fn begin() -> Self {
        // SAFETY: plain system calls with constant arguments. A failure is harmless: the
        // benchmark then runs with the priority it already had.
        unsafe {
            let before = getiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS);
            setiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS, IOPOL_IMPORTANT);
            NormalDiskPriority { before }
        }
    }
}

impl Drop for NormalDiskPriority {
    fn drop(&mut self) {
        if self.before >= 0 {
            // SAFETY: as in `begin`.
            unsafe {
                setiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS, self.before);
            }
        }
    }
}

/// Gives the calling I/O worker the scheduling class of work the user is waiting for, so the
/// app and the command measure alike whatever thread started them.
pub(crate) fn prepare_worker() {
    // SAFETY: both calls only change attributes of the calling thread.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INITIATED, 0);
        setiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_THREAD, IOPOL_IMPORTANT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifts_a_throttled_process_and_restores_it() {
        const IOPOL_THROTTLE: libc::c_int = 3;
        // SAFETY: reads and sets this test process's own disk policy.
        let get = || unsafe { getiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS) };
        let set = |p| unsafe { setiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS, p) };
        let original = get();
        assert_eq!(set(IOPOL_THROTTLE), 0);
        assert_eq!(get(), IOPOL_THROTTLE);

        let guard = NormalDiskPriority::begin();
        // macOS reports "important" as the default policy (0).
        assert!(get() <= IOPOL_IMPORTANT);
        drop(guard);
        assert_eq!(get(), IOPOL_THROTTLE);
        set(original);
    }
}
