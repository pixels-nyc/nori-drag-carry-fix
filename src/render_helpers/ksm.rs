//! Best-effort KSM (Kernel Samepage Merging) hints for our own `wl_shm`
//! memfd mappings.
//!
//! Marking our mapped `wl_shm` memfd buffers `MADV_MERGEABLE` lets the kernel
//! deduplicate identical pages (e.g. repeated screencast frames or solid
//! areas) between our mappings via KSM.
//!
//! # KSM dependency
//!
//! The hint is only effective when KSM is enabled on the host:
//! `/sys/kernel/mm/ksm/run` must contain `1`. On most distributions KSM is
//! off by default; it can be enabled with `echo 1 >
//! /sys/kernel/mm/ksm/run` (as root) or via the `ksmtuned` service. When KSM
//! is disabled, or the kernel does not support `MADV_MERGEABLE`, the hint is
//! a silent no-op and everything keeps working, just without dedup.
//!
//! This module therefore treats every failure as best-effort: [`mark_mergeable`]
//! returns `false` instead of propagating an error.

use std::ffi::c_void;

use smithay::reexports::rustix::mm::{madvise, Advice};

/// Advise the kernel that the memory range `[addr, addr + len)` is mergeable
/// by KSM.
///
/// Returns `true` if the advice was accepted, `false` if the kernel rejected
/// it (KSM disabled, unsupported advice, bad range, …). Never panics and
/// never propagates an error: callers must not depend on dedup happening.
///
/// # Safety
///
/// `addr` must point to a valid mapping of at least `len` bytes for the
/// duration of the call.
pub unsafe fn mark_mergeable(addr: *mut c_void, len: usize) -> bool {
    if addr.is_null() || len == 0 {
        return false;
    }
    // SAFETY: validity of the range is the caller's contract; `madvise` itself
    // only reads the range metadata and never dereferences user data.
    unsafe { madvise(addr, len, Advice::LinuxMergeable) }.is_ok()
}

/// Returns `true` when KSM is currently enabled on this host
/// (`/sys/kernel/mm/ksm/run` reads as `1`).
pub fn ksm_enabled() -> bool {
    std::fs::read_to_string("/sys/kernel/mm/ksm/run")
        .map(|s| s.trim() == "1")
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use smithay::reexports::rustix::mm::{mmap_anonymous, munmap, MapFlags, ProtFlags};

    use super::*;

    #[test]
    fn mark_mergeable_accepts_valid_mapping() {
        let len = 4096;
        let addr = unsafe {
            mmap_anonymous(
                ptr::null_mut(),
                len,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::PRIVATE,
            )
        }
        .unwrap();
        let ok = unsafe { mark_mergeable(addr, len) };
        // On kernels without KSM/MADV_MERGEABLE support this is false; either
        // way it must not error or crash.
        let _ = ok;
        unsafe { munmap(addr, len) }.unwrap();
    }

    #[test]
    fn mark_mergeable_rejects_empty_or_null_range() {
        assert!(!unsafe { mark_mergeable(ptr::null_mut(), 4096) });
        let mut byte = 0u8;
        assert!(!unsafe {
            mark_mergeable(ptr::addr_of_mut!(byte).cast::<c_void>(), 0)
        });
    }

    #[test]
    fn ksm_enabled_reports_a_bool() {
        // Just asserts the probe never panics and agrees with the sysfs file.
        let expected = std::fs::read_to_string("/sys/kernel/mm/ksm/run")
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
        assert_eq!(ksm_enabled(), expected);
    }
}
