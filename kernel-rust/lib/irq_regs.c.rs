// SPDX-License-Identifier: GPL-2.0-or-later

//! Rust definition of the generic saved per-CPU IRQ register pointer.
//!
//! Upstream `lib/irq_regs.c` contains no algorithmic implementation: it only defines and exports
//! `__irq_regs` for architectures that use `include/asm-generic/irq_regs.h`. The accessors remain
//! the existing static-inline architecture header operations. This Rust object therefore preserves
//! the storage object, its initial null value, section placement, symbol name/type/alignment, and
//! export metadata without adding a C fallback implementation or a C export shim.
//!
//! MIPS and LoongArch define `ARCH_HAS_OWN_IRQ_REGS` and store the pointer in
//! `current_thread_info()->regs` instead. Exactly as upstream, this translation unit provides no
//! `__irq_regs` object on those architectures.

use kernel::bindings;
use kernel::prelude::*;

/// Per-CPU pointer to the most recently saved exception frame.
///
/// This is C ABI per-CPU storage, not an ordinary globally shared Rust static. Rust code must not
/// access this object directly through the Rust static reference/address: on SMP that would name
/// the per-CPU template rather than the current-CPU instance. All accesses must continue to use
/// the architecture header's `get_irq_regs()`/`set_irq_regs()` operations, which are based on the
/// exact `__this_cpu_read()`/`__this_cpu_write()` percpu ABI. The object is zero-initialized on
/// every CPU, matching `DEFINE_PER_CPU(struct pt_regs *, __irq_regs)`.
///
/// The `.data..percpu` input section is required for SMP so the linker script collects this object
/// into the kernel per-CPU template. On UP, `PER_CPU_BASE_SECTION` is `.data`, matching upstream.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[cfg(not(any(CONFIG_LOONGARCH, CONFIG_MIPS)))]
#[cfg_attr(CONFIG_SMP, link_section = ".data..percpu")]
#[cfg_attr(not(CONFIG_SMP), link_section = ".data")]
pub static mut __irq_regs: *mut bindings::pt_regs = core::ptr::null_mut();

// `EXPORT_PER_CPU_SYMBOL(__irq_regs)` is exactly `EXPORT_SYMBOL(__irq_regs)` for non-sparse kernel
// builds. Emit the same export record directly from Rust; this is not a C export shim.
#[cfg(not(any(CONFIG_LOONGARCH, CONFIG_MIPS)))]
kernel::export_c_symbol!(__irq_regs);

struct IrqRegsModule;

impl kernel::Module for IrqRegsModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: IrqRegsModule,
    name: "irq_regs",
    authors: ["David Howells", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Generic per-CPU IRQ register storage implemented in Rust",
    license: "GPL",
}

#[cfg(all(CONFIG_KUNIT = "y", not(any(CONFIG_LOONGARCH, CONFIG_MIPS))))]
#[kunit_tests(irq_regs_rust)]
mod tests {
    use super::*;
    use kernel::ffi::c_ulong;

    #[test]
    fn irq_regs_roundtrip_preserves_previous_value() {
        let mut regs = bindings::pt_regs::default();
        let regs_ptr = core::ptr::addr_of_mut!(regs);
        let flags: c_ulong;
        let original: *mut bindings::pt_regs;
        let first_old: *mut bindings::pt_regs;
        let first_read: *mut bindings::pt_regs;
        let second_old: *mut bindings::pt_regs;
        let final_read: *mut bindings::pt_regs;

        // `get_irq_regs()`/`set_irq_regs()` use `__this_cpu_*` operations and therefore require a
        // context in which the current CPU cannot change. Local IRQ masking is one such context
        // recognized by the upstream debug preemption check. All observations are collected before
        // restoration so even a failing assertion cannot leave the interrupt-register slot changed.
        unsafe {
            flags = bindings::local_irq_save();
            original = bindings::get_irq_regs();
            first_old = bindings::set_irq_regs(regs_ptr);
            first_read = bindings::get_irq_regs();
            second_old = bindings::set_irq_regs(original);
            final_read = bindings::get_irq_regs();
            bindings::local_irq_restore(flags);
        }

        assert_eq!(first_old, original);
        assert_eq!(first_read, regs_ptr);
        assert_eq!(second_old, regs_ptr);
        assert_eq!(final_read, original);
    }

    #[test]
    fn irq_regs_accepts_null_as_an_ordinary_saved_value() {
        let flags: c_ulong;
        let original: *mut bindings::pt_regs;
        let old_after_null: *mut bindings::pt_regs;
        let null_read: *mut bindings::pt_regs;
        let restored_old: *mut bindings::pt_regs;

        unsafe {
            flags = bindings::local_irq_save();
            original = bindings::get_irq_regs();
            old_after_null = bindings::set_irq_regs(core::ptr::null_mut());
            null_read = bindings::get_irq_regs();
            restored_old = bindings::set_irq_regs(original);
            bindings::local_irq_restore(flags);
        }

        assert_eq!(old_after_null, original);
        assert!(null_read.is_null());
        assert!(restored_old.is_null());
    }
}
