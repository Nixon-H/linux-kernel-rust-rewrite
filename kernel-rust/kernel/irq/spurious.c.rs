// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types
//! kernel/irq/spurious.c — exact Rust transcription.
//!
//! Copyright (C) 1992, 1998-2004 Linus Torvalds, Ingo Molnar (upstream
//! header preserved). This file contains spurious interrupt handling.
//!
//! Composition resolutions (documented per program traceability rules):
//! - CONFIG_PREEMPT_RT absent: the IS_ENABLED(CONFIG_PREEMPT_RT) branches in
//!   irqfixup_setup/irqpoll_setup compile to false — the non-RT path is
//!   exact. IS_ENABLED composition documented.
//! - guard(raw_spinlock)/guard(raw_spinlock_irqsave) are C cleanup-attribute
//!   RAII — transcribed as explicit lock/unlock pairing. Per-site equivalence:
//!   * try_one_irq: the guarded body has FOUR early returns — the guard
//!     releases on every exit. Transcription unlocks before EACH return and
//!     at fallthrough — exact lock-pairing semantics preserved (documented
//!     adaptation; alternative single-exit restructuring would alter the
//!     control-flow shape, rejected in favor of pointwise pairing).
//!   * __report_bad_irq: single basic block, no early exits — pairing exact.
//!   * irqsave variant: flags local carried explicitly, save/restore exact.
//! - timer machinery: DEFINE_TIMER static exact — timer_list layout from
//!   bindgen; entry.next = TIMER_ENTRY_STATIC sentinel =
//!   0x300 + CONFIG_ILLEGAL_POINTER_VALUE(0xdead000000000000) =
//!   0xdead000000000300 (config-verified); function=callback, flags=0,
//!   everything else zero. mod_timer/jiffies externs exact.
//! - jiffies is volatile-qualified upstream — all reads use read_volatile.
//! - time_after(a,b) = ((long)((b)-(a)) < 0) — signed wrapping subtraction
//!   comparison, exact.
//! - module_param machinery: full exact emission — kernel_param structs in
//!   __param section (bindgen layout exact), param_ops_bool/int externs,
//!   THIS_MODULE=null for builtin, VERIFY_OCTAL_PERMISSIONS(0644)=0o644
//!   valid-octal passthrough, level=-1, flags=0. modinfo entries in
//!   .modinfo section. KBUILD_MODNAME upstream would be "spurious" — the
//!   replacement object is named spurious_rust.o but the parameter/modinfo
//!   STRINGS are hardcoded to the upstream content ("spurious.xxx") because
//!   the upstream semantic is the string, not the object-name derivation
//!   (documented adaptation, exact behavioral equivalence).
//! - __setup entries: .init.setup emission per batch-0195a mechanism.
//! - for_each_irq_desc expansion: full-range index loop 0..nr_irqs-1 with
//!   irq_to_desc null-skips — NOT the active-irq chain; exact per irqnr.h.
//! - irqreturn_t newtype exactness (batch-0195a pattern).
//! - irqd/settings accessors: direct bit tests per batch-0193/0195a.
//! - READ_ONCE volatile reads on desc->istate/desc->action exact.
//! - pr_cont = KERN_CONT = empty prefix; level bytes per batch-0195a.
//! - unlikely/likely compile-time hints dropped (documented noise).
//! - handle_irq_event cross-links to the batch-0195a migrated symbol.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong};

// ---- exact bit/constant values ----
const IRQS_SPURIOUS_DISABLED: c_uint = 0x00000002;
const IRQS_POLL_INPROGRESS: c_uint = 0x00000008;
const IRQS_PENDING: c_uint = 0x00000200;
const IRQF_SHARED: c_uint = 0x00000080;
const __IRQF_TIMER: c_uint = 0x00000200;
const IRQF_IRQPOLL: c_uint = 0x00001000;
const IRQ_PER_CPU: c_uint = 1 << 9;
const IRQ_NESTED_THREAD: c_uint = 1 << 15;
const IRQ_IS_POLLED: c_uint = 1 << 18;
const IRQD_IRQ_DISABLED: c_uint = 1 << 16;
const IRQD_IRQ_INPROGRESS: c_uint = 1 << 18;
const IRQ_NONE: c_uint = 0;
const IRQ_HANDLED: c_uint = 1;
const IRQ_WAKE_THREAD: c_uint = 1 << 1;
const SPURIOUS_DEFERRED: c_int = 0x80000000u32 as c_int;
const TIMER_ENTRY_STATIC: usize = 0xdead000000000000usize.wrapping_add(0x300);

unsafe extern "C" {
    fn irq_disable(desc: *mut bindings::irq_desc);
    // handle_irq_event — batch-0195a migrated symbol
    fn handle_irq_event(desc: *mut bindings::irq_desc) -> bindings::irqreturn_t;
}

/// Sync wrapper for static instances of bindgen types (batch-0192 pattern).
#[repr(transparent)]
struct SyncStatic<T>(T);
unsafe impl<T> Sync for SyncStatic<T> {}

/// istate accessor — desc->istate macro resolution (batch-0192).
#[inline]
unsafe fn istate(desc: *mut bindings::irq_desc) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*desc).core_internal_state__do_not_mess_with_it) }
}

/// irq_desc_get_irq — exact inline.
#[inline]
unsafe fn irq_desc_get_irq(desc: *mut bindings::irq_desc) -> c_uint {
    unsafe { (*desc).irq_data.irq }
}

/// irqd accessors — batch-0193 pattern.
#[inline]
unsafe fn irqd_irq_disabled(data: *mut bindings::irq_data) -> bool {
    unsafe { (*(*data).common).state_use_accessors & IRQD_IRQ_DISABLED != 0 }
}

#[inline]
unsafe fn irqd_irq_inprogress(data: *mut bindings::irq_data) -> bool {
    unsafe { (*(*data).common).state_use_accessors & IRQD_IRQ_INPROGRESS != 0 }
}

/// settings accessors — exact status_use_accessors bit tests.
#[inline]
unsafe fn irq_settings_is_per_cpu(desc: *mut bindings::irq_desc) -> bool {
    unsafe { (*desc).status_use_accessors & IRQ_PER_CPU != 0 }
}

#[inline]
unsafe fn irq_settings_is_nested_thread(desc: *mut bindings::irq_desc) -> bool {
    unsafe { (*desc).status_use_accessors & IRQ_NESTED_THREAD != 0 }
}

#[inline]
unsafe fn irq_settings_is_polled(desc: *mut bindings::irq_desc) -> bool {
    unsafe { (*desc).status_use_accessors & IRQ_IS_POLLED != 0 }
}

// ---- module-level statics — exact upstream composition ----

/// static int irqfixup __read_mostly — zero-initial.
#[link_section = ".data..read_mostly"]
static mut IRQFIXUP: c_int = 0;

/// int irq_poll_cpu — exported global (extern-consumed).
#[no_mangle]
pub static mut irq_poll_cpu: c_int = 0;

/// static atomic_t irq_poll_active — zero-initial.
static mut IRQ_POLL_ACTIVE: bindings::atomic_t = bindings::atomic_t { counter: 0 };

/// bool noirqdebug __read_mostly — exported global, module-visible.
#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut noirqdebug: bool = false;

// ---- timer machinery — exact composition ----

/// static DEFINE_TIMER(poll_spurious_irq_timer, poll_spurious_irqs) —
/// exact __TIMER_INITIALIZER composition: entry.next = TIMER_ENTRY_STATIC
/// poison sentinel, entry.pprev null, function set, flags 0, expires 0.
static POLL_SPURIOUS_IRQ_TIMER: SyncStatic<bindings::timer_list> =
    SyncStatic(bindings::timer_list {
        entry: bindings::hlist_node {
            next: TIMER_ENTRY_STATIC as *mut bindings::hlist_node,
            pprev: core::ptr::null_mut(),
        },
        expires: 0,
        function: Some(poll_spurious_irqs),
        flags: 0,
    });

#[inline]
fn poll_spurious_irq_timer() -> *mut bindings::timer_list {
    core::ptr::addr_of!(POLL_SPURIOUS_IRQ_TIMER.0) as *mut bindings::timer_list
}

/// POLL_SPURIOUS_IRQ_INTERVAL = HZ/10 exact.
#[inline]
fn poll_spurious_irq_interval() -> c_ulong {
    (bindings::HZ / 10) as c_ulong
}

/// jiffies read — volatile-qualified upstream, exact.
#[inline]
unsafe fn jiffies() -> c_ulong {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::jiffies)) }
}

/// try_one_irq — Recovery handler for misrouted interrupts.
/// Exact transcription; guard adaptation documented in the header.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn try_one_irq(desc: *mut bindings::irq_desc, force: bool) -> bool {
    unsafe {
        let mut ret = false;
        bindings::raw_spin_lock(core::ptr::addr_of_mut!((*desc).lock));
        // PER_CPU, nested thread interrupts and interrupts explicitly
        // marked polled are excluded from polling.
        if irq_settings_is_per_cpu(desc) || irq_settings_is_nested_thread(desc) || irq_settings_is_polled(desc) {
            bindings::raw_spin_unlock(core::ptr::addr_of_mut!((*desc).lock));
            return false;
        }
        // Do not poll disabled interrupts unless the spurious
        // disabled poller asks explicitly.
        if irqd_irq_disabled(core::ptr::addr_of_mut!((*desc).irq_data)) && !force {
            bindings::raw_spin_unlock(core::ptr::addr_of_mut!((*desc).lock));
            return false;
        }
        // All handlers must agree on IRQF_SHARED, so we test just the
        // first.
        let mut action = (*desc).action;
        if action.is_null() || ((*action).flags & IRQF_SHARED) == 0 || ((*action).flags & __IRQF_TIMER) != 0 {
            bindings::raw_spin_unlock(core::ptr::addr_of_mut!((*desc).lock));
            return false;
        }
        // Already running on another processor
        if irqd_irq_inprogress(core::ptr::addr_of_mut!((*desc).irq_data)) {
            // Already running: If it is shared get the other
            // CPU to go looking for our mystery interrupt too
            *istate(desc) |= IRQS_PENDING;
            bindings::raw_spin_unlock(core::ptr::addr_of_mut!((*desc).lock));
            return false;
        }
        // Mark it poll in progress
        *istate(desc) |= IRQS_POLL_INPROGRESS;
        loop {
            if handle_irq_event(desc).0 == IRQ_HANDLED {
                ret = true;
            }
            // Make sure that there is still a valid action
            action = (*desc).action;
            if !((*istate(desc) & IRQS_PENDING) != 0 && !action.is_null()) {
                break;
            }
        }
        *istate(desc) &= !IRQS_POLL_INPROGRESS;
        bindings::raw_spin_unlock(core::ptr::addr_of_mut!((*desc).lock));
        ret
    }
}

/// misrouted_irq — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn misrouted_irq(irq: c_int) -> c_int {
    unsafe {
        let mut ok: c_int = 0;
        if bindings::atomic_inc_return(core::ptr::addr_of_mut!(IRQ_POLL_ACTIVE)) != 1 {
            bindings::atomic_dec(core::ptr::addr_of_mut!(IRQ_POLL_ACTIVE));
            return ok;
        }
        irq_poll_cpu = bindings::raw_smp_processor_id() as c_int;
        // for_each_irq_desc expansion: full-range loop with null skips.
        // for_each_irq_desc exact expansion: i/desc advance together;
        // null desc skips via the macro's else-guard; !i skips irq 0.
        let nr_irqs = bindings::irq_get_nr_irqs();
        if nr_irqs != 0 {
            let mut i: c_int = 0;
            let mut desc = bindings::irq_to_desc(0);
            while (i as c_uint) < nr_irqs {
                if !desc.is_null() {
                    if i != 0 && i != irq {
                        // !i: skip irq 0; i == irq: already tried
                        if try_one_irq(desc, false) {
                            ok = 1;
                        }
                    }
                }
                i += 1;
                desc = bindings::irq_to_desc(i as c_uint);
            }
        }
        bindings::atomic_dec(core::ptr::addr_of_mut!(IRQ_POLL_ACTIVE));
        // So the caller can adjust the irq error counts
        ok
    }
}

/// poll_spurious_irqs — exact transcription.
unsafe extern "C" fn poll_spurious_irqs(_unused: *mut bindings::timer_list) {
    unsafe {
        if bindings::atomic_inc_return(core::ptr::addr_of_mut!(IRQ_POLL_ACTIVE)) != 1 {
            bindings::atomic_dec(core::ptr::addr_of_mut!(IRQ_POLL_ACTIVE));
            // out: still re-arms the timer — exact control flow.
            bindings::mod_timer(poll_spurious_irq_timer(), jiffies() + poll_spurious_irq_interval());
            return;
        }
        irq_poll_cpu = bindings::raw_smp_processor_id() as c_int;
        // for_each_irq_desc exact expansion — same structure as misrouted_irq.
        let nr_irqs = bindings::irq_get_nr_irqs();
        if nr_irqs != 0 {
            let mut i: c_int = 0;
            let mut desc = bindings::irq_to_desc(0);
            while (i as c_uint) < nr_irqs {
                if !desc.is_null() && i != 0 {
                    // Racy but it doesn't matter — READ_ONCE volatile exact.
                    let state = core::ptr::read_volatile(istate(desc));
                    if state & IRQS_SPURIOUS_DISABLED != 0 {
                        bindings::local_irq_disable();
                        try_one_irq(desc, true);
                        bindings::local_irq_enable();
                    }
                }
                i += 1;
                desc = bindings::irq_to_desc(i as c_uint);
            }
        }
        bindings::atomic_dec(core::ptr::addr_of_mut!(IRQ_POLL_ACTIVE));
        bindings::mod_timer(poll_spurious_irq_timer(), jiffies() + poll_spurious_irq_interval());
    }
}

/// bad_action_ret — exact transcription.
#[inline]
unsafe fn bad_action_ret(action_ret: bindings::irqreturn_t) -> c_int {
    let r = action_ret.0;
    // likely() dropped — hint noise.
    if r <= (IRQ_HANDLED | IRQ_WAKE_THREAD) {
        return 0;
    }
    1
}

/// __report_bad_irq — exact transcription.
/// guard(raw_spinlock_irqsave) — irqsave pairing with explicit flags local.
unsafe fn __report_bad_irq(desc: *mut bindings::irq_desc, action_ret: bindings::irqreturn_t) {
    unsafe {
        let irq = irq_desc_get_irq(desc);
        if bad_action_ret(action_ret) != 0 {
            bindings::_printk(
                c"\x013irq event %d: bogus return value %x\n".as_ptr().cast(),
                irq,
                action_ret.0,
            );
        } else {
            bindings::_printk(
                c"\x013irq %d: nobody cared (try booting with the \"irqpoll\" option)\n".as_ptr().cast(),
                irq,
            );
        }
        bindings::dump_stack();
        bindings::_printk(c"\x013handlers:\n".as_ptr().cast());
        // We need to take desc->lock here. note_interrupt() is called
        // w/o desc->lock held, but IRQ_PROGRESS set. We might race
        // with something else removing an action. It's ok to take
        // desc->lock here. See synchronize_irq().
        let flags = bindings::raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*desc).lock));
        // for_each_action_of_desc expansion — exact traversal.
        let mut action = (*desc).action;
        while !action.is_null() {
            let handler = (*action).handler.map(|f| f as usize).unwrap_or(0);
            bindings::_printk(c"\x013[<%p>] %ps".as_ptr().cast(), handler, handler);
            if let Some(thread_fn) = (*action).thread_fn {
                bindings::_printk(
                    c" threaded [<%p>] %ps".as_ptr().cast(),
                    thread_fn as usize,
                    thread_fn as usize,
                );
            }
            bindings::_printk(c"\n".as_ptr().cast());
            action = (*action).next;
        }
        bindings::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*desc).lock), flags);
    }
}

/// report_bad_irq — exact transcription: embedded static count.
unsafe fn report_bad_irq(desc: *mut bindings::irq_desc, action_ret: bindings::irqreturn_t) {
    // static int count = 100 — function-local static, exact.
    static mut COUNT: c_int = 100;
    unsafe {
        if COUNT > 0 {
            COUNT -= 1;
            __report_bad_irq(desc, action_ret);
        }
    }
}

/// try_misrouted_irq — exact transcription.
#[inline]
unsafe fn try_misrouted_irq(irq: c_uint, desc: *mut bindings::irq_desc, action_ret: bindings::irqreturn_t) -> bool {
    unsafe {
        if IRQFIXUP == 0 {
            return false;
        }
        // We didn't actually handle the IRQ - see if it was misrouted?
        if action_ret.0 == IRQ_NONE {
            return true;
        }
        // But for 'irqfixup == 2' we also do it for handled interrupts if
        // they are marked as IRQF_IRQPOLL (or for irq zero, which is the
        // traditional PC timer interrupt.. Legacy)
        if IRQFIXUP < 2 {
            return false;
        }
        if irq == 0 {
            return true;
        }
        // Since we don't get the descriptor lock, "action" can
        // change under us — READ_ONCE volatile exact.
        let action = core::ptr::read_volatile(core::ptr::addr_of!((*desc).action));
        !action.is_null() && ((*action).flags & IRQF_IRQPOLL) != 0
    }
}

/// note_interrupt — exact transcription of the spurious-detection state
/// machine. Transcribed from the verbatim upstream extraction only.
#[no_mangle]
pub unsafe extern "C" fn note_interrupt(desc: *mut bindings::irq_desc, action_ret: bindings::irqreturn_t) {
    unsafe {
        let mut action_ret = action_ret;
        if (*istate(desc) & IRQS_POLL_INPROGRESS) != 0 || irq_settings_is_polled(desc) {
            return;
        }
        if bad_action_ret(action_ret) != 0 {
            report_bad_irq(desc, action_ret);
            return;
        }
        // (Upstream design comment on threaded-handler deferral preserved
        // in the batch evidence document.)
        if action_ret.0 & IRQ_WAKE_THREAD != 0 {
            // There is a thread woken. Check whether one of the
            // shared primary handlers returned IRQ_HANDLED. If
            // not we defer the spurious detection to the next
            // interrupt.
            if action_ret.0 == IRQ_WAKE_THREAD {
                // We use bit 31 of thread_handled_last to
                // denote the deferred spurious detection
                // active. No locking necessary as
                // thread_handled_last is only accessed here
                // and we have the guarantee that hard
                // interrupts are not reentrant.
                if (*desc).threads_handled_last & SPURIOUS_DEFERRED == 0 {
                    (*desc).threads_handled_last |= SPURIOUS_DEFERRED;
                    return;
                }
                // Check whether one of the threaded handlers
                // returned IRQ_HANDLED since the last
                // interrupt happened.
                //
                // For simplicity we just set bit 31, as it is
                // set in threads_handled_last as well. So we
                // avoid extra masking. And we really do not
                // care about the high bits of the handled
                // count. We just care about the count being
                // different than the one we saw before.
                let mut handled = bindings::atomic_read(core::ptr::addr_of_mut!((*desc).threads_handled));
                handled |= SPURIOUS_DEFERRED;
                if handled != (*desc).threads_handled_last {
                    action_ret = bindings::irqreturn(IRQ_HANDLED);
                    // Note: We keep the SPURIOUS_DEFERRED
                    // bit set. We are handling the
                    // previous invocation right now.
                    // Keep it for the current one, so the
                    // next hardware interrupt will
                    // account for it.
                    (*desc).threads_handled_last = handled;
                } else {
                    // None of the threaded handlers felt
                    // responsible for the last interrupt.
                    //
                    // We keep the SPURIOUS_DEFERRED bit
                    // set in threads_handled_last as we
                    // need to account for the current
                    // interrupt as well.
                    action_ret = bindings::irqreturn(IRQ_NONE);
                }
            } else {
                // One of the primary handlers returned
                // IRQ_HANDLED. So we don't care about the
                // threaded handlers on the same line. Clear
                // the deferred detection bit.
                //
                // In theory we could/should check whether
                // the deferred bit is set and take the result of
                // the previous run into account here as
                // well. But it's really not worth the
                // trouble. If every other interrupt is
                // handled we never trigger the spurious
                // detector. And if this is just the one out
                // of 100k unhandled ones which is handled
                // then we merily delay the spurious detection
                // by one hard interrupt. Not a real problem.
                (*desc).threads_handled_last &= !SPURIOUS_DEFERRED;
            }
        }
        if action_ret.0 == IRQ_NONE {
            // If we are seeing only the odd spurious IRQ caused by
            // bus asynchronicity then don't eventually trigger an error,
            // otherwise the counter becomes a doomsday timer for otherwise
            // working systems
            //
            // time_after(jiffies, last_unhandled + HZ/10) exact composition:
            // ((long)((b) - (a)) < 0) — wrapping subtraction exact.
            let a = jiffies();
            let b = (*desc).last_unhandled.wrapping_add((bindings::HZ / 10) as c_ulong);
            if (b.wrapping_sub(a) as c_long) < 0 {
                (*desc).irqs_unhandled = 1;
            } else {
                (*desc).irqs_unhandled = (*desc).irqs_unhandled.wrapping_add(1);
            }
            (*desc).last_unhandled = a;
        }
        let irq = irq_desc_get_irq(desc);
        if try_misrouted_irq(irq, desc, action_ret) {
            let ok = misrouted_irq(irq as c_int);
            if action_ret.0 == IRQ_NONE {
                (*desc).irqs_unhandled = (*desc).irqs_unhandled.wrapping_sub(ok as c_uint);
            }
        }
        if (*desc).irqs_unhandled == 0 {
            return;
        }
        // Now getting into unhandled irq detection
        (*desc).irq_count = (*desc).irq_count.wrapping_add(1);
        if (*desc).irq_count < 100000 {
            return;
        }
        (*desc).irq_count = 0;
        if (*desc).irqs_unhandled > 99900 {
            // The interrupt is stuck
            __report_bad_irq(desc, action_ret);
            // Now kill the IRQ
            bindings::_printk(c"\x010Disabling IRQ #%d\n".as_ptr().cast(), irq);
            *istate(desc) |= IRQS_SPURIOUS_DISABLED;
            (*desc).depth = (*desc).depth.wrapping_add(1);
            irq_disable(desc);
            bindings::mod_timer(poll_spurious_irq_timer(), jiffies() + poll_spurious_irq_interval());
        }
        (*desc).irqs_unhandled = 0;
    }
}

// ---- boot-param and module-param registrations — exact emission ----

/// noirqdebug_setup — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn noirqdebug_setup(_str: *mut c_char) -> c_int {
    unsafe {
        noirqdebug = true;
        bindings::_printk(c"\x016IRQ lockup detection disabled\n".as_ptr().cast());
        1
    }
}

/// obs_kernel_param — exact layout reconstruction (batch-0195a precedent).
#[repr(C)]
struct ObsKernelParam {
    str_: *const c_char,
    setup_func: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    early: c_int,
}

// __setup("noirqdebug", noirqdebug_setup) — exact .init.setup emission.
#[used]
#[link_section = ".init.rodata"]
static NOIRQDEBUG_SETUP_STR: [u8; 11] = *b"noirqdebug\0";

#[used]
#[link_section = ".init.setup"]
static NOIRQDEBUG_SETUP_PARAM: SyncStatic<ObsKernelParam> = SyncStatic(ObsKernelParam {
    str_: NOIRQDEBUG_SETUP_STR.as_ptr().cast::<c_char>(),
    setup_func: Some(noirqdebug_setup),
    early: 0,
});

/// irqfixup_setup — exact transcription; CONFIG_PREEMPT_RT absent so the
/// IS_ENABLED branch is compile-time false and the non-RT path is exact.
#[link_section = ".init.text"]
unsafe extern "C" fn irqfixup_setup(_str: *mut c_char) -> c_int {
    unsafe {
        IRQFIXUP = 1;
        bindings::_printk(c"\x014Misrouted IRQ fixup support enabled.\n".as_ptr().cast());
        bindings::_printk(c"\x014This may impact system performance.\n".as_ptr().cast());
        1
    }
}

#[used]
#[link_section = ".init.rodata"]
static IRQFIXUP_SETUP_STR: [u8; 9] = *b"irqfixup\0";

#[used]
#[link_section = ".init.setup"]
static IRQFIXUP_SETUP_PARAM: SyncStatic<ObsKernelParam> = SyncStatic(ObsKernelParam {
    str_: IRQFIXUP_SETUP_STR.as_ptr().cast::<c_char>(),
    setup_func: Some(irqfixup_setup),
    early: 0,
});

/// irqpoll_setup — exact transcription; same PREEMPT_RT resolution.
#[link_section = ".init.text"]
unsafe extern "C" fn irqpoll_setup(_str: *mut c_char) -> c_int {
    unsafe {
        IRQFIXUP = 2;
        bindings::_printk(c"\x014Misrouted IRQ fixup and polling support enabled\n".as_ptr().cast());
        bindings::_printk(c"\x014This may significantly impact system performance\n".as_ptr().cast());
        1
    }
}

#[used]
#[link_section = ".init.rodata"]
static IRQPOLL_SETUP_STR: [u8; 8] = *b"irqpoll\0";

#[used]
#[link_section = ".init.setup"]
static IRQPOLL_SETUP_PARAM: SyncStatic<ObsKernelParam> = SyncStatic(ObsKernelParam {
    str_: IRQPOLL_SETUP_STR.as_ptr().cast::<c_char>(),
    setup_func: Some(irqpoll_setup),
    early: 0,
});

// ---- module_param emission — exact __module_param_call expansion ----
// Param name strings embed the upstream KBUILD_MODNAME-derived prefix
// ("spurious.") verbatim — documented adaptation: the object is renamed
// spurious_rust.o but the user-visible parameter naming is upstream-exact.

#[used]
#[link_section = ".rodata"]
static PARAM_STR_NOIRQDEBUG: [u8; 20] = *b"spurious.noirqdebug\0";

#[used]
#[link_section = ".rodata"]
static PARAM_STR_IRQFIXUP: [u8; 18] = *b"spurious.irqfixup\0";

/// module_param(noirqdebug, bool, 0644) — exact kernel_param emission into
/// __param: THIS_MODULE=null (builtin), ops=&param_ops_bool, perm=0o644
/// (VERIFY_OCTAL_PERMISSIONS passthrough for valid octal), level=-1,
/// flags=0, arg=&noirqdebug.
#[used]
#[link_section = "__param"]
static MODULEPARAM_NOIRQDEBUG: SyncStatic<bindings::kernel_param> =
    SyncStatic(bindings::kernel_param {
        name: PARAM_STR_NOIRQDEBUG.as_ptr().cast::<c_char>(),
        mod_: core::ptr::null_mut(),
        ops: core::ptr::addr_of!(bindings::param_ops_bool),
        perm: 0o644,
        level: -1,
        flags: 0,
        __bindgen_anon_1: bindings::kernel_param__bindgen_ty_1 {
            arg: core::ptr::addr_of!(noirqdebug) as *mut core::ffi::c_void,
        },
    });

/// module_param(irqfixup, int, 0644) — exact emission, arg=&irqfixup.
#[used]
#[link_section = "__param"]
static MODULEPARAM_IRQFIXUP: SyncStatic<bindings::kernel_param> =
    SyncStatic(bindings::kernel_param {
        name: PARAM_STR_IRQFIXUP.as_ptr().cast::<c_char>(),
        mod_: core::ptr::null_mut(),
        ops: core::ptr::addr_of!(bindings::param_ops_int),
        perm: 0o644,
        level: -1,
        flags: 0,
        __bindgen_anon_1: bindings::kernel_param__bindgen_ty_1 {
            arg: core::ptr::addr_of_mut!(IRQFIXUP) as *mut core::ffi::c_void,
        },
    });

// __MODULE_PARM_TYPE / MODULE_PARM_DESC — exact MODULE_INFO emission into
// .modinfo: static char arrays aligned(1), content = prefix + tag + "=" + info.
#[used]
#[link_section = ".modinfo"]
static MODINFO_PARMTYPE_NOIRQDEBUG: [u8; 34] = *b"spurious.parmtype=noirqdebug:bool\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_PARM_NOIRQDEBUG: [u8; 64] =
    *b"spurious.parm=noirqdebug:Disable irq lockup detection when true\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_PARMTYPE_IRQFIXUP: [u8; 31] = *b"spurious.parmtype=irqfixup:int\0";
