//! Exact transcription of `kernel/irq/kexec.c` — kexec interrupt masking —
//! for x86-64 Linux 7.3.7.
//!
//! Composition notes (all config-verified against the validation tree):
//! - CONFIG_GENERIC_IRQ_KEXEC_CLEAR_VM_FORWARD is unset in this config: the
//!   __irq_set_irqchip_state branch is compile-time dead exactly as upstream
//!   (pristine object has no reference to it — verified). The branch is
//!   transcribed behind a false const so dead-branch elimination matches.
//! - for_each_irq_desc is the irqnr.h double-loop macro: irq_get_nr_irqs()
//!   is evaluated once in the outer init (also __pure), the inner loop
//!   re-fetches desc = irq_to_desc(irq) per iteration and skips null descs.
//! - irqd accessors read data->common->state_use_accessors; IRQD bit values
//!   transcribed exactly from include/linux/irq.h (INPROGRESS=BIT(18),
//!   STARTED=BIT(22) — verified against pristine bt $0x12/$0x16).
//! - irq_desc_get_chip is the irqdesc.h inline returning desc->irq_data.chip.

#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types

use kernel::bindings;

use core::ffi::c_uint;

// IRQD state bits — include/linux/irq.h enum, exact values
const IRQD_IRQ_INPROGRESS: c_uint = 1 << 18;
const IRQD_IRQ_STARTED: c_uint = 1 << 22;

// CONFIG_GENERIC_IRQ_KEXEC_CLEAR_VM_FORWARD is not set in this config
const GENERIC_IRQ_KEXEC_CLEAR_VM_FORWARD: bool = false;

unsafe extern "C" {
    fn irq_get_nr_irqs() -> c_uint;
    fn irq_to_desc(irq: c_uint) -> *mut bindings::irq_desc;
    fn irq_shutdown(desc: *mut bindings::irq_desc);
    fn __irq_set_irqchip_state(
        desc: *mut bindings::irq_desc,
        which: bindings::irqchip_irq_state,
        val: bool,
    ) -> core::ffi::c_int;
}

/// __irqd_to_state — ACCESS_PRIVATE((d)->common, state_use_accessors).
#[inline]
unsafe fn irqd_state(data: *mut bindings::irq_data) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*(*data).common).state_use_accessors) }
}

/// irqd_is_started — exact inline.
#[inline]
unsafe fn irqd_is_started(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_IRQ_STARTED) != 0 }
}

/// irqd_irq_inprogress — exact inline.
#[inline]
unsafe fn irqd_irq_inprogress(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_IRQ_INPROGRESS) != 0 }
}

/// irq_desc_get_chip — exact inline: return desc->irq_data.chip.
#[inline]
unsafe fn irq_desc_get_chip(desc: *mut bindings::irq_desc) -> *mut bindings::irq_chip {
    unsafe { (*desc).irq_data.chip }
}

/// machine_kexec_mask_interrupts — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn machine_kexec_mask_interrupts() {
    unsafe {
        // for_each_irq_desc(i, desc) — exact macro composition:
        // outer loop evaluates irq_get_nr_irqs() once; inner loop iterates
        // irq = 0..nr_irqs re-fetching desc and skipping nulls.
        let mut nr_irqs = irq_get_nr_irqs();
        while nr_irqs != 0 {
            let mut i: c_uint = 0;
            let mut desc = irq_to_desc(i);
            while i < nr_irqs {
                if !desc.is_null() {
                    let chip = irq_desc_get_chip(desc);
                    let mut check_eoi: core::ffi::c_int = 1;

                    if chip.is_null()
                        || !irqd_is_started(core::ptr::addr_of_mut!((*desc).irq_data))
                    {
                        i = i.wrapping_add(1);
                        desc = irq_to_desc(i);
                        continue;
                    }

                    if GENERIC_IRQ_KEXEC_CLEAR_VM_FORWARD {
                        // First try to remove the active state from an
                        // interrupt which is forwarded to a VM. If the
                        // interrupt is not forwarded, try to EOI the
                        // interrupt.
                        check_eoi = __irq_set_irqchip_state(
                            desc,
                            bindings::irqchip_irq_state_IRQCHIP_STATE_ACTIVE,
                            false,
                        );
                    }

                    if check_eoi != 0
                        && (*chip).irq_eoi.is_some()
                        && irqd_irq_inprogress(core::ptr::addr_of_mut!((*desc).irq_data))
                    {
                        if let Some(eoi) = (*chip).irq_eoi {
                            eoi(core::ptr::addr_of_mut!((*desc).irq_data));
                        }
                    }

                    irq_shutdown(desc);
                }
                i = i.wrapping_add(1);
                desc = irq_to_desc(i);
            }
            nr_irqs = 0;
        }
    }
}
