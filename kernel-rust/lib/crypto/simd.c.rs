// SPDX-License-Identifier: GPL-2.0-or-later

//! Pure-Rust migration of `lib/crypto/simd.c`.
//!
//! Upstream contains no algorithmic implementation: it defines and GPL-exports the per-CPU
//! boolean used by the crypto self-test machinery to force accelerated implementations onto
//! their non-SIMD paths. The accessors remain the existing per-CPU operations in
//! `include/crypto/internal/simd.h`. This object preserves the storage object, initial false
//! value, section placement, symbol name/type/alignment, and export metadata without adding a
//! C fallback implementation or a C export shim.

use kernel::bindings;
use kernel::prelude::*;

/// Per-CPU SIMD-disable flag used by the crypto test manager.
///
/// This is C ABI per-CPU storage, not an ordinary globally shared Rust static. Rust code must
/// not access it through the Rust static directly: on SMP that names the per-CPU template rather
/// than the current-CPU instance. Consumers must continue to use the `__this_cpu_read()` and
/// `__this_cpu_write()` operations used by upstream. The object is zero-initialized on every CPU,
/// matching `DEFINE_PER_CPU(bool, crypto_simd_disabled_for_test)`.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[cfg_attr(CONFIG_SMP, link_section = ".data..percpu")]
#[cfg_attr(not(CONFIG_SMP), link_section = ".data")]
pub static mut crypto_simd_disabled_for_test: bool = false;

// `EXPORT_PER_CPU_SYMBOL_GPL()` is exactly a GPL export record for this symbol in non-sparse
// kernel builds. Emit that same record directly from Rust; this is not a C export shim.
kernel::export_c_symbol_gpl!(crypto_simd_disabled_for_test);

// Upstream defines no module init/exit function and emits no module metadata. As with the
// other object-only crypto-library migrations, no Rust `module!` scaffold is added here: adding
// one would create metadata and an empty initcall that do not exist in the upstream translation
// unit. The exported per-CPU object is the complete implementation surface.

#[cfg(CONFIG_SMP)]
#[inline]
unsafe fn per_cpu_ptr<T>(ptr: *mut T, cpu: u32) -> *mut T {
    let offsets = core::ptr::addr_of!(bindings::__per_cpu_offset).cast::<kernel::ffi::c_ulong>();
    // SAFETY: callers only supply the current online CPU. That CPU ID is below `nr_cpu_ids`
    // and hence below `NR_CPUS`, so this index is inside the kernel's
    // `__per_cpu_offset[NR_CPUS]` array.
    let offset = unsafe { offsets.add(cpu as usize).read() };
    (ptr as usize).wrapping_add(offset as usize) as *mut T
}

#[cfg(not(CONFIG_SMP))]
#[inline]
unsafe fn per_cpu_ptr<T>(ptr: *mut T, cpu: u32) -> *mut T {
    let _ = cpu;
    ptr
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(crypto_simd_rust)]
mod tests {
    use super::*;
    use kernel::ffi::c_ulong;

    #[test]
    fn per_cpu_storage_roundtrips_and_restores_original_value() {
        let flags: c_ulong;
        let original: bool;
        let after_true: bool;
        let after_false: bool;
        let final_value: bool;

        // `__this_cpu_*` operations require a context in which the current CPU cannot change.
        // Local IRQ masking is such a context and is already used by neighboring per-CPU tests.
        // Collect all observations before restoration so even a failing assertion cannot leave
        // the test-control slot changed.
        unsafe {
            flags = bindings::local_irq_save();
            let cpu = bindings::raw_smp_processor_id();
            let slot = per_cpu_ptr(core::ptr::addr_of_mut!(crypto_simd_disabled_for_test), cpu);

            original = slot.read_volatile();
            slot.write_volatile(true);
            after_true = slot.read_volatile();
            slot.write_volatile(false);
            after_false = slot.read_volatile();
            slot.write_volatile(original);
            final_value = slot.read_volatile();
            bindings::local_irq_restore(flags);
        }

        assert!(after_true);
        assert!(!after_false);
        assert_eq!(final_value, original);
    }
}
