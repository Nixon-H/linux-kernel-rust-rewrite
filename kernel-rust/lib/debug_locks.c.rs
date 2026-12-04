// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's common lock-debugging control state.
//!
//! The two exported integers remain directly accessible C ABI data objects.
//! `debug_locks_off()` preserves the important upstream concurrency rule: after
//! a plain nonzero observation, exactly one contender can win the fully ordered
//! exchange that transitions `debug_locks` to zero. Rust's `AtomicI32::swap`
//! with `SeqCst` ordering is the pure-Rust encoding of that fully ordered
//! return-value RMW operation. Relaxed atomic loads encode the unordered plain
//! control-variable reads without introducing locks or extra serialization.
//!
//! There is no C fallback implementation and no C export shim.

use core::sync::atomic::{AtomicI32, Ordering};
use kernel::bindings;
use kernel::prelude::*;

const _: () = {
    assert!(core::mem::size_of::<AtomicI32>() == core::mem::size_of::<i32>());
    assert!(core::mem::align_of::<AtomicI32>() == core::mem::align_of::<i32>());
};

// `__read_mostly` is `.data..read_mostly` on these Rust-supported Linux
// architectures and empty on riscv/um. Keeping the section conditional avoids
// inventing the section on architectures whose upstream macro is empty.
// Attribute macros cannot themselves be produced by a declarative macro, so the
// identical conditional attribute is spelled out for each exported object.

/// Global lock-debugging enable flag.
///
/// C code may read and write this object directly, exactly as upstream. Rust
/// uses atomic operations internally so the one-shot disable exchange has the
/// required cross-CPU atomic behavior. The object is four bytes and has the
/// same alignment as C `int` on every Rust-supported kernel target.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[cfg_attr(
    any(
        target_arch = "arm",
        target_arch = "aarch64",
        target_arch = "loongarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "s390x",
        target_arch = "x86",
        target_arch = "x86_64",
    ),
    link_section = ".data..read_mostly"
)]
pub static debug_locks: AtomicI32 = AtomicI32::new(1);

/// Whether lock-debugging failures are intentionally silent.
///
/// This remains a directly writable exported C data object. A nonzero value
/// suppresses the `console_verbose()` side effect and the nonzero return from
/// [`debug_locks_off`], but does not suppress the one-shot atomic disable.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[cfg_attr(
    any(
        target_arch = "arm",
        target_arch = "aarch64",
        target_arch = "loongarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "s390x",
        target_arch = "x86",
        target_arch = "x86_64",
    ),
    link_section = ".data..read_mostly"
)]
pub static debug_locks_silent: AtomicI32 = AtomicI32::new(0);

/// Turn off all lock debugging.
///
/// Returns one only when this invocation wins the transition from enabled to
/// disabled and silent reporting is not active. The exchange is atomic and
/// fully ordered, so concurrent callers cannot all win the same transition.
#[export]
pub unsafe extern "C" fn debug_locks_off() -> i32 {
    if debug_locks.load(Ordering::Relaxed) == 0 {
        return 0;
    }

    // Upstream uses xchg(&debug_locks, 0). As a return-value RMW operation it
    // is fully ordered under the Linux atomic ordering rules. `SeqCst` swap is
    // the corresponding pure-Rust atomic exchange.
    if debug_locks.swap(0, Ordering::SeqCst) == 0 {
        return 0;
    }

    if debug_locks_silent.load(Ordering::Relaxed) == 0 {
        // SAFETY: `console_verbose` has no pointer arguments or caller-owned
        // state requirements. It is the same kernel service used by upstream.
        unsafe { bindings::console_verbose() };
        return 1;
    }

    0
}

kernel::export_c_symbol_gpl!(debug_locks);
kernel::export_c_symbol_gpl!(debug_locks_silent);
kernel::export_c_symbol_gpl!(debug_locks_off);

struct DebugLocksModule;

impl kernel::Module for DebugLocksModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: DebugLocksModule,
    name: "debug_locks",
    authors: ["Ingo Molnar", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Common lock-debugging control state implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(debug_locks_rust)]
mod tests {
    use super::*;

    struct SavedState {
        locks: i32,
        silent: i32,
        console_loglevel: i32,
    }

    unsafe fn console_loglevel_ptr() -> *mut i32 {
        // SAFETY: forming the address of the exported array does not create a
        // reference. The object is defined by printk as four ints; bindgen sees
        // the header's incomplete array type, so use the base address as an int
        // pointer rather than indexing the zero-length placeholder type.
        core::ptr::addr_of_mut!(bindings::console_printk).cast::<i32>()
    }

    unsafe fn save_state() -> SavedState {
        // SAFETY: the console printk object is valid for the lifetime of the
        // kernel. Element zero is console_loglevel by `include/linux/printk.h`.
        let console_loglevel = unsafe { console_loglevel_ptr().read() };
        SavedState {
            locks: debug_locks.load(Ordering::Relaxed),
            silent: debug_locks_silent.load(Ordering::Relaxed),
            console_loglevel,
        }
    }

    unsafe fn restore_state(saved: &SavedState) {
        debug_locks.store(saved.locks, Ordering::Relaxed);
        debug_locks_silent.store(saved.silent, Ordering::Relaxed);
        // SAFETY: the pointer designates console_printk[0], restored here to
        // bound the side effect of deliberately exercising console_verbose().
        unsafe { console_loglevel_ptr().write(saved.console_loglevel) };
    }

    #[test]
    fn silent_winner_disables_but_returns_zero() {
        // SAFETY: state is captured and restored around this intentionally
        // global-control-state test.
        let saved = unsafe { save_state() };
        debug_locks.store(1, Ordering::Relaxed);
        debug_locks_silent.store(1, Ordering::Relaxed);

        let first = unsafe { debug_locks_off() };
        let after_first = debug_locks.load(Ordering::Relaxed);
        let second = unsafe { debug_locks_off() };
        // SAFETY: restoration uses the values captured before the test.
        unsafe { restore_state(&saved) };

        assert_eq!(first, 0);
        assert_eq!(after_first, 0);
        assert_eq!(second, 0);
    }

    #[test]
    fn non_silent_winner_returns_one_once() {
        // SAFETY: as above; console_loglevel is restored even though this test
        // deliberately exercises the console_verbose() path.
        let saved = unsafe { save_state() };
        debug_locks.store(1, Ordering::Relaxed);
        debug_locks_silent.store(0, Ordering::Relaxed);

        let first = unsafe { debug_locks_off() };
        let after_first = debug_locks.load(Ordering::Relaxed);
        let second = unsafe { debug_locks_off() };
        // SAFETY: restoration uses the values captured before the test.
        unsafe { restore_state(&saved) };

        assert_eq!(first, 1);
        assert_eq!(after_first, 0);
        assert_eq!(second, 0);
    }

    #[test]
    fn already_disabled_does_not_win_a_transition() {
        // SAFETY: as above.
        let saved = unsafe { save_state() };
        debug_locks.store(0, Ordering::Relaxed);
        debug_locks_silent.store(0, Ordering::Relaxed);

        let result = unsafe { debug_locks_off() };
        let after = debug_locks.load(Ordering::Relaxed);
        // SAFETY: restoration uses the values captured before the test.
        unsafe { restore_state(&saved) };

        assert_eq!(result, 0);
        assert_eq!(after, 0);
    }

    #[test]
    fn exported_control_words_have_c_int_layout() {
        assert_eq!(core::mem::size_of_val(&debug_locks), 4);
        assert_eq!(core::mem::align_of_val(&debug_locks), 4);
        assert_eq!(core::mem::size_of_val(&debug_locks_silent), 4);
        assert_eq!(core::mem::align_of_val(&debug_locks_silent), 4);
    }
}
