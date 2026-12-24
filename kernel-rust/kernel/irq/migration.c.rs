//! Exact transcription of `kernel/irq/migration.c` — SMP irq migration
//! fixup machinery — for x86-64 Linux 7.3.7.
//!
//! Composition notes (all config-verified against the validation tree):
//! - irqd_* accessors are bit operations on
//!   `(*(*data).common).state_use_accessors` — the __irqd_to_state expansion
//!   is ACCESS_PRIVATE((d)->common, state_use_accessors); irq_common_data is
//!   embedded (not a pointer target beyond the verified layout field).
//!   IRQD bit values transcribed exactly from include/linux/irq.h.
//! - cpumask_intersects/empty/clear/copy compose through the helper-shim
//!   layer exactly as upstream header inlines do; the underlying resolution
//!   is single-word in this config (NR_CPUS=2) but the shim composition is
//!   config-independent and exact in all configs.
//! - cpu_online_mask is the macro `((const struct cpumask *)&__cpu_online_mask)`
//!   — composition exact.
//! - irq_desc_get_irq_data returns `&desc->irq_data`; irq_data_to_desc is the
//!   container_of cast (irq_common_data first field — batch-0192 resolution).
//! - assert_raw_spin_locked is BUG_ON(!raw_spin_is_locked(x)) in SMP builds
//!   (spinlock_api_smp.h) — composition through the raw_spin_is_locked shim
//!   plus the BUG_ON helper; CONFIG_DEBUG_SPINLOCK irrelevant (the assertion
//!   is not debug-gated in this header).
//! - irq_do_set_affinity links against the still-C kernel/irq/manage.c.
//! - irq_can_move_pcntxt is the CONFIG_GENERIC_PENDING_IRQ=y variant (config
//!   verified): !(chip->flags & IRQCHIP_MOVE_DEFERRED).

#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types

use kernel::bindings;

use core::ffi::{c_int, c_uint};

// IRQD state bits — include/linux/irq.h enum, exact values
const IRQD_SETAFFINITY_PENDING: c_uint = 1 << 8;
const IRQD_PER_CPU: c_uint = 1 << 11;
const IRQD_IRQ_DISABLED: c_uint = 1 << 16;
const IRQD_IRQ_MASKED: c_uint = 1 << 17;

unsafe extern "C" {
    fn irq_do_set_affinity(
        data: *mut bindings::irq_data,
        mask: *const bindings::cpumask,
        force: bool,
    ) -> c_int;
}

/// __irqd_to_state — ACCESS_PRIVATE((d)->common, state_use_accessors):
/// the state word lives in the irq_common_data pointed to by data->common.
#[inline]
unsafe fn irqd_state(data: *mut bindings::irq_data) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*(*data).common).state_use_accessors) }
}

#[inline]
unsafe fn irqd_is_setaffinity_pending(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_SETAFFINITY_PENDING) != 0 }
}

#[inline]
unsafe fn irqd_is_per_cpu(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_PER_CPU) != 0 }
}

#[inline]
unsafe fn irqd_irq_disabled(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_IRQ_DISABLED) != 0 }
}

#[inline]
unsafe fn irqd_irq_masked(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_IRQ_MASKED) != 0 }
}

#[inline]
unsafe fn irqd_set_move_pending(data: *mut bindings::irq_data) {
    unsafe { *irqd_state(data) |= IRQD_SETAFFINITY_PENDING };
}

#[inline]
unsafe fn irqd_clr_move_pending(data: *mut bindings::irq_data) {
    unsafe { *irqd_state(data) &= !IRQD_SETAFFINITY_PENDING };
}

/// irqd_get_parent_data — exact: return d->parent_data.
#[inline]
unsafe fn irqd_get_parent_data(data: *mut bindings::irq_data) -> *mut bindings::irq_data {
    unsafe { (*data).parent_data }
}

/// irq_desc_get_irq_data — exact inline: return &desc->irq_data.
#[inline]
unsafe fn irq_desc_get_irq_data(desc: *mut bindings::irq_desc) -> *mut bindings::irq_data {
    unsafe { core::ptr::addr_of_mut!((*desc).irq_data) }
}

/// irq_data_to_desc — container_of(data->common, irq_desc, irq_common_data);
/// irq_common_data is the first field of irq_desc (verified bindgen layout),
/// so the subtraction resolves to a direct cast (batch-0192 resolution).
#[inline]
unsafe fn irq_data_to_desc(data: *mut bindings::irq_data) -> *mut bindings::irq_desc {
    unsafe { (*data).common as *mut bindings::irq_desc }
}

/// cpu_online_mask — exact macro composition.
#[inline]
unsafe fn cpu_online_mask() -> *const bindings::cpumask {
    core::ptr::addr_of!(bindings::__cpu_online_mask)
}

/// irq_can_move_pcntxt — CONFIG_GENERIC_PENDING_IRQ variant, exact.
#[inline]
unsafe fn irq_can_move_pcntxt(data: *mut bindings::irq_data) -> bool {
    unsafe { ((*(*data).chip).flags as c_uint) & (bindings::IRQCHIP_MOVE_DEFERRED as c_uint) == 0 }
}

/// irq_fixup_move_pending — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_fixup_move_pending(
    desc: *mut bindings::irq_desc,
    force_clear: bool,
) -> bool {
    unsafe {
        let data = irq_desc_get_irq_data(desc);
        if !irqd_is_setaffinity_pending(data) {
            return false;
        }
        // The outgoing CPU might be the last online target in a pending
        // interrupt move. If that's the case clear the pending move bit.
        if !bindings::cpumask_intersects(
            (*desc).pending_mask.as_ptr(),
            cpu_online_mask(),
        ) {
            irqd_clr_move_pending(data);
            return false;
        }
        if force_clear {
            irqd_clr_move_pending(data);
        }
        true
    }
}

/// irq_force_complete_move — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_force_complete_move(desc: *mut bindings::irq_desc) {
    unsafe {
        let mut d = irq_desc_get_irq_data(desc);
        while !d.is_null() {
            if !(*d).chip.is_null() && (*(*d).chip).irq_force_complete_move.is_some() {
                if let Some(f) = (*(*d).chip).irq_force_complete_move {
                    f(d);
                }
                return;
            }
            d = irqd_get_parent_data(d);
        }
    }
}

/// irq_move_masked_irq — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_move_masked_irq(idata: *mut bindings::irq_data) {
    unsafe {
        let desc = irq_data_to_desc(idata);
        let data = core::ptr::addr_of_mut!((*desc).irq_data);
        let chip = (*data).chip;
        if !irqd_is_setaffinity_pending(data) {
            return;
        }
        irqd_clr_move_pending(data);
        // Paranoia: cpu-local interrupts shouldn't be calling in here anyway.
        if irqd_is_per_cpu(data) {
            bindings::WARN_ON(true);
            return;
        }
        if bindings::cpumask_empty((*desc).pending_mask.as_mut_ptr()) {
            return;
        }
        if (*chip).irq_set_affinity.is_none() {
            return;
        }
        // assert_raw_spin_locked(&desc->lock) — SMP-active assertion:
        // BUG_ON(!raw_spin_is_locked(x))
        let locked = bindings::raw_spin_is_locked(core::ptr::addr_of_mut!((*desc).lock));
        bindings::BUG_ON(!locked);
        if bindings::cpumask_intersects((*desc).pending_mask.as_ptr(), cpu_online_mask()) {
            let ret = irq_do_set_affinity(data, (*desc).pending_mask.as_ptr(), false);
            // If there is a cleanup pending in the underlying vector
            // management, reschedule the move for the next interrupt.
            // Leave desc->pending_mask intact.
            if ret == -(bindings::EBUSY as c_int) {
                irqd_set_move_pending(data);
                return;
            }
        }
        bindings::cpumask_clear((*desc).pending_mask.as_mut_ptr());
    }
}

/// __irq_move_irq — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn __irq_move_irq(idata: *mut bindings::irq_data) {
    unsafe {
        // Get top level irq_data when CONFIG_IRQ_DOMAIN_HIERARCHY is enabled,
        // and it should be optimized away when it is disabled.
        let idata = irq_desc_get_irq_data(irq_data_to_desc(idata));
        if irqd_irq_disabled(idata) {
            return;
        }
        // Be careful vs. already masked interrupts. If this is a threaded
        // interrupt with ONESHOT set, we can end up with an interrupt storm.
        let masked = irqd_irq_masked(idata);
        if !masked {
            if let Some(mask_fn) = (*(*idata).chip).irq_mask {
                mask_fn(idata);
            }
        }
        irq_move_masked_irq(idata);
        if !masked {
            if let Some(unmask_fn) = (*(*idata).chip).irq_unmask {
                unmask_fn(idata);
            }
        }
    }
}

/// irq_can_move_in_process_context — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_can_move_in_process_context(data: *mut bindings::irq_data) -> bool {
    unsafe {
        // Get the top level irq_data in the hierarchy.
        let data = irq_desc_get_irq_data(irq_data_to_desc(data));
        irq_can_move_pcntxt(data)
    }
}
