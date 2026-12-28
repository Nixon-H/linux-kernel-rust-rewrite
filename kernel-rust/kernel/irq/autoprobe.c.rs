//! Exact transcription of `kernel/irq/autoprobe.c` — interrupt probing and
//! driver autodetect APIs — for x86-64 Linux 7.3.7.
//!
//! Composition notes (all config-verified against the validation tree):
//! - probing_active is DEFINE_MUTEX: in this config (no DEBUG_MUTEXES, no
//!   LOCKDEP, no PREEMPT_RT) the initializer is all-zero (owner=0, wait_lock
//!   unlocked=0, osq=0, first_waiter=NULL), so the object lands in .bss —
//!   exactly as the pristine object shows (b probing_active, .bss size 0x18
//!   matching owner8+wait_lock4+osq4+first_waiter8).
//! - guard(raw_spinlock_irq) is scope locking over each loop iteration body:
//!   transcribed as direct _raw_spin_lock_irq/_raw_spin_unlock_irq extern
//!   pairs at the exact iteration scope boundaries — object-verified against
//!   pristine relocations (the C inline chain reduces to these extern calls
//!   in this config, same resolution as notifier batch).
//! - irq_settings_can_probe = !(status_use_accessors & IRQ_NOPROBE),
//!   IRQ_NOPROBE=1<<10 — pristine testb $0x4,0x79 verified.
//! - istate is the internals.h macro over
//!   core_internal_state__do_not_mess_with_it (desc+0x7c verified).
//! - IRQS_* values transcribed exactly from the internals.h private enum.
//! - for_each_irq_desc / for_each_irq_desc_reverse are the irqnr.h macros:
//!   nr_irqs evaluated once at init; null descs skipped by the macro itself.
//!   reverse init is irq_get_nr_irqs()-1 in UNSIGNED arithmetic converted to
//!   int — transcribed with wrapping_sub + `as` exactly.
//! - mask |= 1 << i in probe_irq_on: 1<<i is C int, sign-extended into the
//!   unsigned long mask (pristine cltq verified) — transcribed through i32
//!   then sign-extension, not a direct u64 shift.

#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types

use kernel::bindings;

use core::ffi::{c_int, c_uint, c_ulong};

// IRQS_* — kernel/irq/internals.h private enum, exact values
const IRQS_AUTODETECT: c_uint = 0x00000001;
const IRQS_WAITING: c_uint = 0x00000080;
const IRQS_PENDING: c_uint = 0x00000200;

// include/linux/irq.h status bits, exact values
const IRQ_NOPROBE: c_uint = 1 << 10;
const IRQ_TYPE_PROBE: c_uint = 0x00000010;

unsafe extern "C" {
    fn async_synchronize_full();
    fn mutex_lock(lock: *mut bindings::mutex);
    fn mutex_unlock(lock: *mut bindings::mutex);
    fn msleep(msecs: c_uint);
    fn irq_get_nr_irqs() -> c_uint;
    fn irq_to_desc(irq: c_uint) -> *mut bindings::irq_desc;
    fn irq_activate_and_startup(desc: *mut bindings::irq_desc, resend: bool) -> c_int;
    fn irq_shutdown_and_deactivate(desc: *mut bindings::irq_desc);
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
}

/// static DEFINE_MUTEX(probing_active) — all-zero initializer in this
/// config, exactly as upstream; lands in .bss identically.
#[export_name = "probing_active"]
static mut PROBING_ACTIVE: bindings::mutex = unsafe { core::mem::zeroed() };

/// irq_settings_can_probe — exact settings.h inline:
/// !(desc->status_use_accessors & _IRQ_NOPROBE); _IRQ_NOPROBE = IRQ_NOPROBE.
#[inline]
unsafe fn irq_settings_can_probe(desc: *mut bindings::irq_desc) -> bool {
    unsafe { (*desc).status_use_accessors & IRQ_NOPROBE == 0 }
}

/// istate — internals.h macro over the irq_desc field.
#[inline]
unsafe fn istate(desc: *mut bindings::irq_desc) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*desc).core_internal_state__do_not_mess_with_it) }
}

/// probe_irq_on — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn probe_irq_on() -> c_ulong {
    unsafe {
        let mut mask: c_ulong = 0;

        // quiesce the kernel, or at least the asynchronous portion
        async_synchronize_full();
        mutex_lock(core::ptr::addr_of_mut!(PROBING_ACTIVE));

        // something may have generated an irq long ago and we want to
        // flush such a longstanding irq before considering it as spurious.
        // for_each_irq_desc_reverse(i, desc) — exact macro composition.
        let mut i: c_int = irq_get_nr_irqs().wrapping_sub(1) as c_int;
        let mut desc = irq_to_desc(i as c_uint);
        while i >= 0 {
            if !desc.is_null() {
                // guard(raw_spinlock_irq)(&desc->lock) — iteration scope
                _raw_spin_lock_irq(core::ptr::addr_of_mut!((*desc).lock));
                if (*desc).action.is_null() && irq_settings_can_probe(desc) {
                    // Some chips need to know about probing in progress:
                    if let Some(set_type) = (*(*desc).irq_data.chip).irq_set_type {
                        set_type(
                            core::ptr::addr_of_mut!((*desc).irq_data),
                            IRQ_TYPE_PROBE,
                        );
                    }
                    irq_activate_and_startup(desc, false); // IRQ_NORESEND
                }
                _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*desc).lock));
            }
            i = i.wrapping_sub(1);
            desc = irq_to_desc(i as c_uint);
        }

        // Wait for longstanding interrupts to trigger.
        msleep(20);

        // enable any unassigned irqs
        // (we must startup again here because if a longstanding irq
        // happened in the previous stage, it may have masked itself)
        let mut i: c_int = irq_get_nr_irqs().wrapping_sub(1) as c_int;
        let mut desc = irq_to_desc(i as c_uint);
        while i >= 0 {
            if !desc.is_null() {
                _raw_spin_lock_irq(core::ptr::addr_of_mut!((*desc).lock));
                if (*desc).action.is_null() && irq_settings_can_probe(desc) {
                    *istate(desc) |= IRQS_AUTODETECT | IRQS_WAITING;
                    if irq_activate_and_startup(desc, false) != 0 {
                        *istate(desc) |= IRQS_PENDING;
                    }
                }
                _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*desc).lock));
            }
            i = i.wrapping_sub(1);
            desc = irq_to_desc(i as c_uint);
        }

        // Wait for spurious interrupts to trigger
        msleep(100);

        // Now filter out any obviously spurious interrupts
        // for_each_irq_desc(i, desc) — exact macro composition.
        let mut nr_irqs = irq_get_nr_irqs();
        while nr_irqs != 0 {
            let mut i: c_int = 0;
            let mut desc = irq_to_desc(i as c_uint);
            while (i as c_uint) < nr_irqs {
                if !desc.is_null() {
                    _raw_spin_lock_irq(core::ptr::addr_of_mut!((*desc).lock));
                    if *istate(desc) & IRQS_AUTODETECT != 0 {
                        // It triggered already - consider it spurious.
                        if *istate(desc) & IRQS_WAITING == 0 {
                            *istate(desc) &= !IRQS_AUTODETECT;
                            irq_shutdown_and_deactivate(desc);
                        } else if i < 32 {
                            // C: mask |= 1 << i — the shift is int,
                            // sign-extended into the unsigned long mask.
                            mask |= ((1i32.wrapping_shl(i as u32)) as i64) as c_ulong;
                        }
                    }
                    _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*desc).lock));
                }
                i = i.wrapping_add(1);
                desc = irq_to_desc(i as c_uint);
            }
            nr_irqs = 0;
        }

        mask
    }
}

/// probe_irq_mask — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn probe_irq_mask(val: c_ulong) -> c_uint {
    unsafe {
        let mut mask: c_uint = 0;

        let mut nr_irqs = irq_get_nr_irqs();
        while nr_irqs != 0 {
            let mut i: c_int = 0;
            let mut desc = irq_to_desc(i as c_uint);
            while (i as c_uint) < nr_irqs {
                if !desc.is_null() {
                    _raw_spin_lock_irq(core::ptr::addr_of_mut!((*desc).lock));
                    if *istate(desc) & IRQS_AUTODETECT != 0 {
                        if i < 16 && *istate(desc) & IRQS_WAITING == 0 {
                            mask |= 1u32.wrapping_shl(i as u32);
                        }
                        *istate(desc) &= !IRQS_AUTODETECT;
                        irq_shutdown_and_deactivate(desc);
                    }
                    _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*desc).lock));
                }
                i = i.wrapping_add(1);
                desc = irq_to_desc(i as c_uint);
            }
            nr_irqs = 0;
        }
        mutex_unlock(core::ptr::addr_of_mut!(PROBING_ACTIVE));

        mask & val as c_uint
    }
}
kernel::export_c_symbol!(probe_irq_on);
kernel::export_c_symbol!(probe_irq_mask);

/// probe_irq_off — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn probe_irq_off(val: c_ulong) -> c_int {
    unsafe {
        let mut irq_found: c_int = 0;
        let mut nr_of_irqs: c_int = 0;

        let mut nr_irqs = irq_get_nr_irqs();
        while nr_irqs != 0 {
            let mut i: c_int = 0;
            let mut desc = irq_to_desc(i as c_uint);
            while (i as c_uint) < nr_irqs {
                if !desc.is_null() {
                    _raw_spin_lock_irq(core::ptr::addr_of_mut!((*desc).lock));
                    if *istate(desc) & IRQS_AUTODETECT != 0 {
                        if *istate(desc) & IRQS_WAITING == 0 {
                            if nr_of_irqs == 0 {
                                irq_found = i;
                            }
                            nr_of_irqs = nr_of_irqs.wrapping_add(1);
                        }
                        *istate(desc) &= !IRQS_AUTODETECT;
                        irq_shutdown_and_deactivate(desc);
                    }
                    _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*desc).lock));
                }
                i = i.wrapping_add(1);
                desc = irq_to_desc(i as c_uint);
            }
            nr_irqs = 0;
        }
        mutex_unlock(core::ptr::addr_of_mut!(PROBING_ACTIVE));

        if nr_of_irqs > 1 {
            irq_found = irq_found.wrapping_neg();
        }

        let _ = val;
        irq_found
    }
}
kernel::export_c_symbol!(probe_irq_off);

