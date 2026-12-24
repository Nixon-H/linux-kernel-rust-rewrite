// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types
//! kernel/irq/resend.c — exact Rust transcription.
//!
//! Copyright (C) 1992, 1998-2006 Linus Torvalds, Ingo Molnar
//! Copyright (C) 2005-2006, Thomas Gleixner (upstream header preserved).
//!
//! This file contains the IRQ-resend code. If the interrupt is waiting to be
//! processed, we try to re-run it. We can't directly run it from here since
//! the caller might be in an interrupt-protected region. Not all irq
//! controller chips can retrigger interrupts at the hardware level, so in
//! those cases we allow the resending of IRQs via a tasklet.
//!
//! Composition resolutions (documented per program traceability rules):
//! - CONFIG_HARDIRQS_SW_RESEND=y — the full tasklet path is live
//!   (config-verified).
//! - CONFIG_GENERIC_IRQ_INJECTION is ABSENT — irq_inject_interrupt compiles
//!   out upstream in this config; the migration matches exactly (documented
//!   config-verified exclusion, not omission).
//! - CONFIG_IRQ_DOMAIN_HIERARCHY=y — try_retrigger falls back to
//!   irq_chip_retrigger_hierarchy exactly.
//! - guard(raw_spinlock_irq)/guard(raw_spinlock)/scoped_guard(...) are C
//!   cleanup-attribute RAII: acquire on entry, release on ALL exits.
//!   Transcribed as explicit lock/unlock pairing. Behavioral equivalence
//!   argument per site:
//!   * resend_irqs: acquire once at entry; the while loop drops and
//!     re-acquires the lock around each handle_irq call exactly as upstream;
//!     the loop structure has no early exits, so the final unlock after the
//!     loop is exactly the guard's scope-end release.
//!   * irq_sw_resend/clear_irq_resend: bodies are single basic blocks with
//!     no early exits — explicit pairing exact.
//! - DEFINE_RAW_SPINLOCK static composition: CONFIG_DEBUG_SPINLOCK and
//!   CONFIG_DEBUG_LOCK_ALLOC both absent (config-verified), so the struct is
//!   plain arch_spinlock_t and the static initializer is all-zero
//!   (__ARCH_SPIN_LOCK_UNLOCKED = {{.val = ATOMIC_INIT(0)}}).
//! - DECLARE_TASKLET(name, cb) = struct tasklet_struct with count
//!   ATOMIC_INIT(0), callback=cb, use_callback=true, everything else zero —
//!   reproduced field-exact, including the bindgen callback union variant.
//! - hlist machinery transcribed as the exact pointer compositions:
//!   hlist_empty = head.first == NULL; hlist_unhashed = node.pprev == NULL;
//!   hlist_entry = container_of — implemented with core::mem::offset_of!
//!   which is exactly the upstream offsetof-based subtraction.
//! - irqd_is_handle_enforce_irqctx tests IRQD_HANDLE_ENFORCE_IRQCTX=BIT(27)
//!   through __irqd_to_state (batch-0193 accessor pattern).
//! - irq_settings_is_nested_thread/is_level test status_use_accessors
//!   against _IRQ_NESTED_THREAD=IRQ_NESTED_THREAD=(1<<15) and
//!   _IRQ_LEVEL=IRQ_LEVEL=(1<<8) respectively.
//! - desc->istate is the macro for core_internal_state__do_not_mess_with_it
//!   (batch-0192 resolution); IRQS_PENDING=0x200, IRQS_REPLAY=0x40,
//!   IRQS exact values from kernel/irq/internals.h.
//! - desc->handle_irq(desc): upstream dereferences the irq_flow_handler_t
//!   without a null check — the non-null invariant is structural (resend
//!   candidates are activated interrupts with installed flow handlers).
//!   The Rust Option unwrap preserves the exact failure semantics (fatal on
//!   violation either way).

use kernel::bindings;
use core::ffi::{c_int, c_uint};
use core::mem::offset_of;

// internals.h istate bits — exact values
const IRQS_REPLAY: c_uint = 0x40;
const IRQS_PENDING: c_uint = 0x200;

// irq.h IRQD/status bits — exact values
const IRQD_HANDLE_ENFORCE_IRQCTX: c_uint = 1 << 27;
const IRQ_LEVEL: c_uint = 1 << 8;
const IRQ_NESTED_THREAD: c_uint = 1 << 15;

unsafe extern "C" {
    fn __tasklet_schedule(t: *mut bindings::tasklet_struct);
    fn irq_chip_retrigger_hierarchy(data: *mut bindings::irq_data) -> c_int;
    fn irq_to_desc(irq: c_uint) -> *mut bindings::irq_desc;
}

/// Sync wrapper for static instances of bindgen types — the upstream C
/// statics are shared mutable state accessed under the resend lock protocol;
/// the wrapper preserves exact C static-storage semantics.
#[repr(transparent)]
struct SyncStatic<T>(T);
unsafe impl<T> Sync for SyncStatic<T> {}

/// istate accessor — desc->istate is the macro for
/// core_internal_state__do_not_mess_with_it.
#[inline]
unsafe fn istate(desc: *mut bindings::irq_desc) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*desc).core_internal_state__do_not_mess_with_it) }
}

/// __irqd_to_state composition for the irq_data embedded in desc.
#[inline]
unsafe fn irqd_is_handle_enforce_irqctx(data: *mut bindings::irq_data) -> bool {
    unsafe { (*(*data).common).state_use_accessors & IRQD_HANDLE_ENFORCE_IRQCTX != 0 }
}

/// irq_settings_is_nested_thread — exact: status_use_accessors & _IRQ_NESTED_THREAD.
#[inline]
unsafe fn irq_settings_is_nested_thread(desc: *mut bindings::irq_desc) -> bool {
    unsafe { (*desc).status_use_accessors & IRQ_NESTED_THREAD != 0 }
}

/// irq_settings_is_level — exact: status_use_accessors & _IRQ_LEVEL.
#[inline]
unsafe fn irq_settings_is_level(desc: *mut bindings::irq_desc) -> bool {
    unsafe { (*desc).status_use_accessors & IRQ_LEVEL != 0 }
}

// ---- hlist machinery — exact inline compositions ----

/// hlist_empty — exact: !head->first (i.e. first == NULL).
#[inline]
unsafe fn hlist_empty(h: *const bindings::hlist_head) -> bool {
    unsafe { (*h).first.is_null() }
}

/// hlist_unhashed — exact: !n->pprev.
#[inline]
unsafe fn hlist_unhashed(n: *const bindings::hlist_node) -> bool {
    unsafe { (*n).pprev.is_null() }
}

/// INIT_HLIST_NODE — exact: n->next = NULL, n->pprev = NULL.
#[inline]
unsafe fn init_hlist_node(n: *mut bindings::hlist_node) {
    unsafe {
        (*n).next = core::ptr::null_mut();
        (*n).pprev = core::ptr::null_mut();
    }
}

/// hlist_entry — exact container_of(ptr, struct irq_desc, resend_node):
/// offsetof-based byte subtraction, implemented with core::mem::offset_of!
/// which is the identical computation.
#[inline]
unsafe fn hlist_entry_resend(ptr: *mut bindings::hlist_node) -> *mut bindings::irq_desc {
    unsafe { (ptr as *mut u8).sub(offset_of!(bindings::irq_desc, resend_node)) as *mut bindings::irq_desc }
}

/// hlist_add_head — exact transcription of the inline:
/// n->next = h->first; if (n->next) n->next->pprev = &n->next;
/// h->first = n; n->pprev = &h->first;
#[inline]
unsafe fn hlist_add_head(n: *mut bindings::hlist_node, h: *mut bindings::hlist_head) {
    // All four writes are WRITE_ONCE upstream — volatile exactness
    // (Stage-3 correction: plain writes are reorderable/coalesceable and
    // diverge from the upstream volatile semantics).
    unsafe {
        let first = (*h).first;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*n).next), first);
        if !first.is_null() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*first).pprev), core::ptr::addr_of_mut!((*n).next));
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*h).first), n);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*n).pprev), core::ptr::addr_of_mut!((*h).first));
    }
}

/// __hlist_del — exact transcription of the inline:
/// next = n->next; pprev = n->pprev; *pprev = next; if (next) next->pprev = pprev;
#[inline]
unsafe fn __hlist_del(n: *mut bindings::hlist_node) {
    // Both writes are WRITE_ONCE upstream — volatile exactness.
    unsafe {
        let next = (*n).next;
        let pprev = (*n).pprev;
        core::ptr::write_volatile(pprev, next);
        if !next.is_null() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).pprev), pprev);
        }
    }
}

/// hlist_del_init — exact: if (!hlist_unhashed(n)) { __hlist_del(n); INIT_HLIST_NODE(n); }
#[inline]
unsafe fn hlist_del_init(n: *mut bindings::hlist_node) {
    unsafe {
        if !hlist_unhashed(n) {
            __hlist_del(n);
            init_hlist_node(n);
        }
    }
}

// ---- statics — exact upstream composition ----

/// static HLIST_HEAD(irq_resend_list) — zeroed first pointer.
static IRQ_RESEND_LIST: SyncStatic<bindings::hlist_head> = SyncStatic(bindings::hlist_head {
    first: core::ptr::null_mut(),
});

/// static DEFINE_RAW_SPINLOCK(irq_resend_lock) — config-verified all-zero
/// initializer (no DEBUG_SPINLOCK/DEBUG_LOCK_ALLOC).
// arch_spinlock_t is the qspinlock union whose first variant is
// val: atomic_t — ATOMIC_INIT(0) makes the config-verified static
// initializer all-zero bytes (batch-0192 const-block precedent).
static IRQ_RESEND_LOCK: SyncStatic<bindings::raw_spinlock_t> =
    SyncStatic(unsafe { core::mem::zeroed() });

#[inline]
fn resend_list() -> *mut bindings::hlist_head {
    core::ptr::addr_of!(IRQ_RESEND_LIST.0) as *mut bindings::hlist_head
}

#[inline]
fn resend_lock() -> *mut bindings::raw_spinlock_t {
    core::ptr::addr_of!(IRQ_RESEND_LOCK.0) as *mut bindings::raw_spinlock_t
}

/// resend_irqs — Run software resends of IRQ's. Exact transcription.
///
/// guard(raw_spinlock_irq)(&irq_resend_lock) adapted to explicit pairing —
/// see the crate-level equivalence argument: the loop has no early exits and
/// the guard's release is the final unlock after the loop.
unsafe extern "C" fn resend_irqs(_unused: *mut bindings::tasklet_struct) {
    unsafe {
        bindings::raw_spin_lock_irq(resend_lock());
        while !hlist_empty(resend_list()) {
            let desc = hlist_entry_resend((*resend_list()).first);
            hlist_del_init(core::ptr::addr_of_mut!((*desc).resend_node));

            bindings::raw_spin_unlock(resend_lock());
            // upstream: desc->handle_irq(desc) — non-null invariant documented
            // in the crate header; unwrap preserves exact failure semantics.
            ((*desc).handle_irq.expect("handle_irq non-null invariant"))(desc);
            bindings::raw_spin_lock(resend_lock());
        }
        bindings::raw_spin_unlock_irq(resend_lock());
    }
}

/// static DECLARE_TASKLET(resend_tasklet, resend_irqs) — exact composition:
/// count = ATOMIC_INIT(0), callback = resend_irqs, use_callback = true,
/// everything else zero.
static RESEND_TASKLET: SyncStatic<bindings::tasklet_struct> =
    SyncStatic(bindings::tasklet_struct {
        next: core::ptr::null_mut(),
        state: 0,
        count: bindings::atomic_t { counter: 0 },
        use_callback: true,
        __bindgen_anon_1: bindings::tasklet_struct__bindgen_ty_1 {
            callback: Some(resend_irqs),
        },
        data: 0,
    });

#[inline]
fn resend_tasklet() -> *mut bindings::tasklet_struct {
    core::ptr::addr_of!(RESEND_TASKLET.0) as *mut bindings::tasklet_struct
}

/// tasklet_schedule — exact static-inline composition:
/// if (!test_and_set_bit(TASKLET_STATE_SCHED, &t->state)) __tasklet_schedule(t);
/// TASKLET_STATE_SCHED = 0 (first member of the anonymous interrupt.h enum).
#[inline]
unsafe fn tasklet_schedule(t: *mut bindings::tasklet_struct) {
    unsafe {
        if !bindings::test_and_set_bit(0, core::ptr::addr_of_mut!((*t).state)) {
            __tasklet_schedule(t);
        }
    }
}

/// irq_sw_resend — exact transcription.
unsafe fn irq_sw_resend(desc: *mut bindings::irq_desc) -> c_int {
    unsafe {
        let mut desc = desc;
        // Validate whether this interrupt can be safely injected from
        // non interrupt context
        if irqd_is_handle_enforce_irqctx(core::ptr::addr_of_mut!((*desc).irq_data)) {
            return -(bindings::EINVAL as c_int);
        }

        // If the interrupt is running in the thread context of the parent
        // irq we need to be careful, because we cannot trigger it
        // directly.
        if irq_settings_is_nested_thread(desc) {
            // If the parent_irq is valid, we retrigger the parent,
            // otherwise we do nothing.
            if (*desc).parent_irq == 0 {
                return -(bindings::EINVAL as c_int);
            }

            desc = irq_to_desc((*desc).parent_irq as c_uint);
            if desc.is_null() {
                return -(bindings::EINVAL as c_int);
            }
        }

        // Add to resend_list and activate the softirq:
        // scoped_guard(raw_spinlock, &irq_resend_lock) — explicit pairing,
        // exact (no early exits in the body).
        bindings::raw_spin_lock(resend_lock());
        if hlist_unhashed(core::ptr::addr_of!((*desc).resend_node)) {
            hlist_add_head(core::ptr::addr_of_mut!((*desc).resend_node), resend_list());
        }
        bindings::raw_spin_unlock(resend_lock());
        tasklet_schedule(resend_tasklet());
        0
    }
}

/// clear_irq_resend — exact transcription.
/// guard(raw_spinlock) adapted to explicit pairing (no early exits).
#[no_mangle]
pub unsafe extern "C" fn clear_irq_resend(desc: *mut bindings::irq_desc) {
    unsafe {
        bindings::raw_spin_lock(resend_lock());
        hlist_del_init(core::ptr::addr_of_mut!((*desc).resend_node));
        bindings::raw_spin_unlock(resend_lock());
    }
}

/// irq_resend_init — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_resend_init(desc: *mut bindings::irq_desc) {
    unsafe {
        init_hlist_node(core::ptr::addr_of_mut!((*desc).resend_node));
    }
}

/// try_retrigger — exact transcription.
/// CONFIG_IRQ_DOMAIN_HIERARCHY=y variant (config-verified).
unsafe fn try_retrigger(desc: *mut bindings::irq_desc) -> c_int {
    unsafe {
        if let Some(irq_retrigger) = (*(*desc).irq_data.chip).irq_retrigger {
            return irq_retrigger(core::ptr::addr_of_mut!((*desc).irq_data));
        }

        irq_chip_retrigger_hierarchy(core::ptr::addr_of_mut!((*desc).irq_data))
    }
}

/// check_irq_resend — IRQ resend. Exact transcription.
///
/// Is called with interrupts disabled and desc->lock held.
#[no_mangle]
pub unsafe extern "C" fn check_irq_resend(desc: *mut bindings::irq_desc, inject: bool) -> c_int {
    unsafe {
        let mut err: c_int = 0;

        // We do not resend level type interrupts. Level type interrupts
        // are resent by hardware when they are still active. Clear the
        // pending bit so suspend/resume does not get confused.
        if irq_settings_is_level(desc) {
            *istate(desc) &= !IRQS_PENDING;
            return -(bindings::EINVAL as c_int);
        }

        if *istate(desc) & IRQS_REPLAY != 0 {
            return -(bindings::EBUSY as c_int);
        }

        if *istate(desc) & IRQS_PENDING == 0 && !inject {
            return 0;
        }

        *istate(desc) &= !IRQS_PENDING;

        if try_retrigger(desc) == 0 {
            err = irq_sw_resend(desc);
        }

        // If the retrigger was successful, mark it with the REPLAY bit
        if err == 0 {
            *istate(desc) |= IRQS_REPLAY;
        }
        err
    }
}
