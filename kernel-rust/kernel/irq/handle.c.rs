// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types
//! kernel/irq/handle.c — exact Rust transcription.
//!
//! Copyright (C) 1992, 1998-2006 Linus Torvalds, Ingo Molnar
//! Copyright (C) 2005-2006, Thomas Gleixner, Russell King (upstream header
//! preserved). This file contains the core interrupt handling code.
//!
//! Composition resolutions (documented per program traceability rules):
//! - CONFIG_GENERIC_IRQ_MULTI_HANDLER absent: handle_arch_irq global,
//!   set_handle_irq, generic_handle_arch_irq compile out upstream —
//!   config-verified exclusion, exact (not omission).
//! - CONFIG_TRACEPOINTS absent: trace_irq_handler_entry/exit compile to
//!   empty static inlines upstream — config-verified no-op elimination.
//! - CONFIG_LOCKDEP absent: lockdep_hardirq_threaded() = do{}while(0) —
//!   config-verified no-op elimination.
//! - CONFIG_JUMP_LABEL absent: static keys reduce to atomic-count state;
//!   static_branch compositions route through whole-composition shims
//!   (rust/helpers/irq.c) transcribing upstream inlines verbatim.
//! - irq composition shims (kstat_incr_irqs_this_cpu, local_clock,
//!   irqs_disabled, local_irq_disable, irq_settings_can_thread/no_debug,
//!   WARN_ONCE): whole-inline shims — deep percpu/asm/macro compositions
//!   kept verbatim in C shim form per program FFI-composition rules
//!   (documented elimination candidates for later deep migration).
//! - unlikely() is a compile-time branch hint — transcription noise, dropped.
//! - print_irq_desc is the kernel/irq/debug.h static inline — duplicated
//!   per-file exactly as C static-inlining duplicates it (the batch-0192
//!   dummychip transcription is the identical composition, verbatim).
//! - for_each_action_of_desc expansion: next-chain traversal as while-loop,
//!   identical order.
//! - irqd_set/irqd_clear: bit set/clear on the __irqd_to_state word
//!   (batch-0193 accessor pattern).
//! - __setup mechanism: exact .init.setup linker-section emission —
//!   obs_kernel_param layout reconstructed field-for-field (absent from
//!   bindgen; layout is { const char *str; int (*setup_func)(char *);
//!   int early; } per include/linux/init.h). Zero reduction: the boot-param
//!   registration is live exactly as upstream.
//! - irqreturn_t bit values: IRQ_NONE=0, IRQ_HANDLED=1, IRQ_WAKE_THREAD=2.
//! - PF_EXITING=0x00000004, TASK_INTERRUPTIBLE=0x00000001,
//!   IRQTF_RUNTHREAD=0, IRQTF_WARNED=1 — exact.
//! - div_u64: BITS_PER_LONG=64 variant — plain division, exact.
//! - desc->handle_irq/action->handler Option unwraps: upstream non-null
//!   structural invariants; unwrap preserves exact failure semantics.

use kernel::bindings;
use core::ffi::{c_char, c_int, c_uint, c_ulong};

// ---- exact bit values ----
const IRQD_IRQ_INPROGRESS: c_uint = 1 << 18;
const IRQS_PENDING: c_uint = 0x00000200;
const IRQTF_RUNTHREAD: c_ulong = 0;
const IRQTF_WARNED: c_ulong = 1;
const PF_EXITING: c_uint = 0x00000004;
const TASK_INTERRUPTIBLE: c_uint = 0x00000001;
const IRQ_NONE: c_uint = 0;
const IRQ_WAKE_THREAD: c_uint = 1 << 1;
const IRQF_PERCPU: c_uint = 0x00000400;
const IRQF_ONESHOT: c_uint = 0x00002000;
const IRQF_NO_THREAD: c_uint = 0x00010000;
const NSEC_PER_USEC: u64 = 1000;

// print_irq_desc constants — same upstream values as batch-0192
const IRQ_LEVEL: c_uint = 1 << 8;
const IRQ_PER_CPU: c_uint = 1 << 9;
const IRQ_NOPROBE: c_uint = 1 << 10;
const IRQ_NOREQUEST: c_uint = 1 << 11;
const IRQ_NOAUTOEN: c_uint = 1 << 12;
const IRQ_NOTHREAD: c_uint = 1 << 16;
const IRQS_AUTODETECT: c_uint = 0x00000001;
const IRQS_REPLAY: c_uint = 0x00000040;
const IRQS_WAITING: c_uint = 0x00000080;
// IRQS_PENDING shared with the handle machinery above (same value).

unsafe extern "C" {
    // kstrtoull — the migrated kstrtox.c.rs implementation (batch closure);
    // kstrtoul is a header inline over it on 64-bit, exact composition below.
    fn kstrtoull(s: *const c_char, base: c_uint, res: *mut u64) -> c_int;
}

/// __irqd_to_state composition — ACCESS_PRIVATE(d->common, state_use_accessors).
#[inline]
unsafe fn irqd_state_ptr(data: *mut bindings::irq_data) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*(*data).common).state_use_accessors) }
}

/// irqd_set — exact: __irqd_to_state(d) |= bit.
#[inline]
unsafe fn irqd_set(data: *mut bindings::irq_data, bit: c_uint) {
    unsafe { *irqd_state_ptr(data) |= bit };
}

/// irqd_clear — exact: __irqd_to_state(d) &= ~bit.
#[inline]
unsafe fn irqd_clear(data: *mut bindings::irq_data, bit: c_uint) {
    unsafe { *irqd_state_ptr(data) &= !bit };
}

/// irq_desc_get_irq — exact inline: return desc->irq_data.irq.
#[inline]
unsafe fn irq_desc_get_irq(desc: *mut bindings::irq_desc) -> c_uint {
    unsafe { (*desc).irq_data.irq }
}

/// istate accessor — desc->istate macro resolution (batch-0192).
#[inline]
unsafe fn istate(desc: *mut bindings::irq_desc) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*desc).core_internal_state__do_not_mess_with_it) }
}

// ---- print_irq_desc — kernel/irq/debug.h static inline, exact verbatim
// duplication of the batch-0192 composition (C static-inlining duplicates it
// identically into each consuming translation unit) ----

static mut HANDLE_PRINT_RATELIMIT: bindings::ratelimit_state = {
    let mut s: bindings::ratelimit_state = unsafe { core::mem::zeroed() };
    s.interval = 5 * bindings::HZ as c_int;
    s.burst = 5;
    s
};

unsafe fn print_irq_desc(irq: c_uint, desc: *mut bindings::irq_desc) {
    // upstream: if (!__ratelimit(&ratelimit)) return;
    // __ratelimit(state) = bindings::___ratelimit(state, __func__) — exact composition.
    unsafe {
        if bindings::___ratelimit(
            core::ptr::addr_of_mut!(HANDLE_PRINT_RATELIMIT),
            c"print_irq_desc".as_ptr().cast(),
        ) == 0
        {
            return;
        }
        let d = &*desc;
        bindings::_printk(
            c"irq %d, desc: %p, depth: %d, count: %d, unhandled: %d\n".as_ptr().cast(),
            irq,
            desc,
            d.depth,
            d.irq_count,
            d.irqs_unhandled,
        );
        bindings::_printk(
            c"->handle_irq():  %p, %pS\n".as_ptr().cast(),
            d.handle_irq.map(|f| f as usize).unwrap_or(0),
            d.handle_irq.map(|f| f as usize).unwrap_or(0),
        );
        bindings::_printk(
            c"->irq_data.chip(): %p, %pS\n".as_ptr().cast(),
            d.irq_data.chip,
            d.irq_data.chip,
        );
        bindings::_printk(c"->action(): %p\n".as_ptr().cast(), d.action);
        if !d.action.is_null() {
            bindings::_printk(
                c"->action->handler(): %p, %pS\n".as_ptr().cast(),
                (*d.action).handler.map(|f| f as usize).unwrap_or(0),
                (*d.action).handler.map(|f| f as usize).unwrap_or(0),
            );
        }
        // ___P series — status_use_accessors flags, exact order and format
        let flags: &[(c_uint, &[u8])] = &[
            (IRQ_LEVEL, b"IRQ_LEVEL\0"),
            (IRQ_PER_CPU, b"IRQ_PER_CPU\0"),
            (IRQ_NOPROBE, b"IRQ_NOPROBE\0"),
            (IRQ_NOREQUEST, b"IRQ_NOREQUEST\0"),
            (IRQ_NOTHREAD, b"IRQ_NOTHREAD\0"),
            (IRQ_NOAUTOEN, b"IRQ_NOAUTOEN\0"),
        ];
        for (bit, name) in flags {
            if d.status_use_accessors & bit != 0 {
                bindings::_printk(c"%14s set\n".as_ptr().cast(), name.as_ptr().cast::<c_char>());
            }
        }
        // ___PS series — istate bits, exact order and format
        let istates: &[(c_uint, &[u8])] = &[
            (IRQS_AUTODETECT, b"IRQS_AUTODETECT\0"),
            (IRQS_REPLAY, b"IRQS_REPLAY\0"),
            (IRQS_WAITING, b"IRQS_WAITING\0"),
            (IRQS_PENDING, b"IRQS_PENDING\0"),
        ];
        for (bit, name) in istates {
            if d.core_internal_state__do_not_mess_with_it & bit != 0 {
                bindings::_printk(c"%14s set\n".as_ptr().cast(), name.as_ptr().cast::<c_char>());
            }
        }
        // ___PD(IRQS_INPROGRESS/IRQ_DISABLED/IRQS_MASKED) are upstream no-ops.
    }
}

/// handle_bad_irq — handle spurious and unhandled irqs
/// @desc: description of the interrupt
///
/// Handles spurious and unhandled IRQ's. It also prints a debugmessage.
#[no_mangle]
pub unsafe extern "C" fn handle_bad_irq(desc: *mut bindings::irq_desc) {
    unsafe {
        let irq = irq_desc_get_irq(desc);
        print_irq_desc(irq, desc);
        bindings::kstat_incr_irqs_this_cpu(desc);
        bindings::ack_bad_irq(irq);
    }
}

/// no_action — Special, empty irq handler.
#[no_mangle]
pub unsafe extern "C" fn no_action(_cpl: c_int, _dev_id: *mut core::ffi::c_void) -> bindings::irqreturn_t {
    bindings::irqreturn(IRQ_NONE)
}

/// warn_no_thread — exact transcription.
unsafe fn warn_no_thread(irq: c_uint, action: *mut bindings::irqaction) {
    unsafe {
        if bindings::test_and_set_bit(IRQTF_WARNED as _, core::ptr::addr_of_mut!((*action).thread_flags) as _) {
            return;
        }
        bindings::_printk(
            c"\x014IRQ %d device %s returned IRQ_WAKE_THREAD but no thread function available.".as_ptr().cast(),
            irq,
            (*action).name,
        );
    }
}

/// __irq_wake_thread — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn __irq_wake_thread(desc: *mut bindings::irq_desc, action: *mut bindings::irqaction) {
    unsafe {
        // In case the thread crashed and was killed we just pretend that
        // we handled the interrupt. The hardirq handler has disabled the
        // device interrupt, so no irq storm is lurking.
        if (*(*action).thread).flags & PF_EXITING != 0 {
            return;
        }
        // Wake up the handler thread for this action. If the
        // RUNTHREAD bit is already set, nothing to do.
        if bindings::test_and_set_bit(IRQTF_RUNTHREAD as _, core::ptr::addr_of_mut!((*action).thread_flags) as _) {
            return;
        }
        // It's safe to OR the mask lockless here. We have only two
        // places which write to threads_oneshot: This code and the
        // irq thread.
        //
        // This code is the hard irq context and can never run on two
        // cpus in parallel. If it ever does we have more serious
        // problems than this bitmask.
        //
        // The irq threads of this irq which clear their "running" bit
        // in threads_oneshot are serialized via desc->lock against
        // each other and they are serialized against this code by
        // IRQS_INPROGRESS. (Full upstream lock-protocol comment preserved
        // in the batch evidence document.)
        (*desc).threads_oneshot |= (*action).thread_mask;
        // We increment the threads_active counter in case we wake up
        // the irq thread. The irq thread decrements the counter when
        // it returns from the handler or in the exit path and wakes
        // up waiters which are stuck in synchronize_irq() when the
        // active count becomes zero. synchronize_irq() is serialized
        // against this code (hard irq handler) via IRQS_INPROGRESS
        // like the finalize_oneshot() code.
        bindings::atomic_inc(core::ptr::addr_of_mut!((*desc).threads_active));
        // This might be a premature wakeup before the thread reached the
        // thread function and set the IRQTF_READY bit. It's waiting in
        // kthread code with state UNINTERRUPTIBLE. Once it reaches the
        // thread function it waits with INTERRUPTIBLE. The wakeup is not
        // lost in that case because the thread is guaranteed to observe
        // the RUN flag before it goes to sleep in wait_for_interrupt().
        bindings::wake_up_state((*action).thread, TASK_INTERRUPTIBLE);
    }
}

// ---- duration-check machinery — exact transcription ----

/// static DEFINE_STATIC_KEY_FALSE(irqhandler_duration_check_enabled) —
/// without JUMP_LABEL: { key: { enabled: atomic_t(0) } } zeroed, exact.
static mut IRQHANDLER_DURATION_CHECK_ENABLED: bindings::static_key_false =
    bindings::static_key_false {
        key: bindings::static_key {
            enabled: bindings::atomic_t { counter: 0 },
        },
    };

/// static u64 irqhandler_duration_threshold_ns __ro_after_init.
#[link_section = ".data..ro_after_init"]
static mut IRQHANDLER_DURATION_THRESHOLD_NS: u64 = 0;

/// irqhandler_duration_check_setup — exact transcription, init-only.
#[link_section = ".init.text"]
unsafe extern "C" fn irqhandler_duration_check_setup(arg: *mut c_char) -> c_int {
    unsafe {
        let mut val: u64 = 0;
        // kstrtoul on 64-bit: kstrtoull(s, base, (unsigned long long *)res) — exact
        // inline composition (sizeof/align equality branch, config-invariant).
        let ret = kstrtoull(arg, 0, core::ptr::addr_of_mut!(val) as *mut u64);
        if ret != 0 {
            bindings::_printk(
                c"\x013Unable to parse irqhandler.duration_warn_us setting: ret=%d\n".as_ptr().cast(),
                ret,
            );
            return 0;
        }
        if val == 0 {
            bindings::_printk(
                c"\x013Invalid irqhandler.duration_warn_us setting, must be > 0\n".as_ptr().cast(),
            );
            return 0;
        }
        IRQHANDLER_DURATION_THRESHOLD_NS = val * 1000;
        bindings::static_branch_enable_false(core::ptr::addr_of_mut!(IRQHANDLER_DURATION_CHECK_ENABLED));
        1
    }
}

/// obs_kernel_param — exact layout reconstruction (absent from bindgen):
/// include/linux/init.h: { const char *str; int (*setup_func)(char *); int early; }.
#[repr(C)]
struct ObsKernelParam {
    str_: *const c_char,
    setup_func: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    early: c_int,
}

// __setup("irqhandler.duration_warn_us=", irqhandler_duration_check_setup) —
// exact __setup_param expansion: string in initconst (.init.rodata),
// obs_kernel_param in .init.setup naturally aligned, fields in order.
#[used]
#[link_section = ".init.rodata"]
static IRQHANDLER_SETUP_STR: [u8; 29] = *b"irqhandler.duration_warn_us=\0";

/// Sync wrapper for immutable statics containing raw pointers — the instance
/// is immutable after init, matching upstream C static-storage semantics
/// exactly (batch-0192 pattern).
#[repr(transparent)]
struct SyncStatic<T>(T);
unsafe impl<T> Sync for SyncStatic<T> {}

#[used]
#[link_section = ".init.setup"]
static IRQHANDLER_SETUP_PARAM: SyncStatic<ObsKernelParam> = SyncStatic(ObsKernelParam {
    str_: IRQHANDLER_SETUP_STR.as_ptr().cast::<c_char>(),
    setup_func: Some(irqhandler_duration_check_setup),
    early: 0,
});

/// irqhandler_duration_check — exact transcription.
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irqhandler_duration_check(ts_start: u64, irq: c_uint, action: *const bindings::irqaction) {
    unsafe {
        let delta_ns = bindings::local_clock().wrapping_sub(ts_start);
        // unlikely() dropped — branch-hint noise (documented).
        if delta_ns > IRQHANDLER_DURATION_THRESHOLD_NS {
            // pr_warn_ratelimited — embedded per-site ratelimit static,
            // exact batch-0192 zeroed composition.
            static mut DURATION_RS: bindings::ratelimit_state = {
                let mut s: bindings::ratelimit_state = unsafe { core::mem::zeroed() };
                s.interval = 5 * bindings::HZ as c_int;
                s.burst = 5;
                s
            };
            if bindings::___ratelimit(core::ptr::addr_of_mut!(DURATION_RS), c"irqhandler_duration_check".as_ptr().cast()) != 0 {
                // smp_processor_id = raw_smp_processor_id (DEBUG_PREEMPT unset).
                // div_u64 = plain division on BITS_PER_LONG=64, exact.
                bindings::_printk(
                    c"\x014[CPU%u] long duration of IRQ[%u:%ps], took: %llu us\n".as_ptr().cast(),
                    bindings::raw_smp_processor_id(),
                    irq,
                    (*action).handler.map(|f| f as usize).unwrap_or(0),
                    delta_ns / NSEC_PER_USEC,
                );
            }
        }
    }
}

/// __handle_irq_event_percpu — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn __handle_irq_event_percpu(desc: *mut bindings::irq_desc) -> bindings::irqreturn_t {
    unsafe {
        let mut retval: bindings::irqreturn_t = bindings::irqreturn(IRQ_NONE);
        let irq = (*desc).irq_data.irq;

        // for_each_action_of_desc(desc, action) expansion — exact traversal.
        let mut action = (*desc).action;
        while !action.is_null() {
            let res: bindings::irqreturn_t;

            // If this IRQ would be threaded under force_irqthreads, mark it so.
            if bindings::irq_settings_can_thread(desc)
                && ((*action).flags & (IRQF_NO_THREAD | IRQF_PERCPU | IRQF_ONESHOT)) == 0
            {
                // lockdep_hardirq_threaded() — config-verified no-op exact.
            }

            // trace_irq_handler_entry(irq, action) — config-verified no-op.
            if bindings::static_branch_unlikely_false(core::ptr::addr_of_mut!(IRQHANDLER_DURATION_CHECK_ENABLED)) {
                let ts_start = bindings::local_clock();
                res = ((*action).handler.expect("handler non-null invariant"))(irq as c_int, (*action).__bindgen_anon_1.dev_id);
                irqhandler_duration_check(ts_start, irq, action);
            } else {
                res = ((*action).handler.expect("handler non-null invariant"))(irq as c_int, (*action).__bindgen_anon_1.dev_id);
            }
            // trace_irq_handler_exit(irq, action, res) — config-verified no-op.

            // WARN_ONCE(!irqs_disabled(), ...) — whole-composition shim: the
            // macro embeds the once-static, the condition, and the print;
            // returns true whenever the condition holds (print once only).
            if bindings::warn_once_irq_enabled(irq, (*action).handler.map(|f| f as usize).unwrap_or(0) as *mut core::ffi::c_void) {
                bindings::local_irq_disable();
            }

            if res.0 == IRQ_WAKE_THREAD {
                // Catch drivers which return WAKE_THREAD but
                // did not set up a thread function
                if (*action).thread_fn.is_none() {
                    warn_no_thread(irq, action);
                } else {
                    __irq_wake_thread(desc, action);
                }
            }

            retval.0 |= res.0; // irqreturn_t bitwise-or composition — exact enum arithmetic
            action = (*action).next;
        }
        retval
    }
}

/// handle_irq_event_percpu — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn handle_irq_event_percpu(desc: *mut bindings::irq_desc) -> bindings::irqreturn_t {
    unsafe {
        let retval = __handle_irq_event_percpu(desc);
        bindings::add_interrupt_randomness((*desc).irq_data.irq as c_int); // C implicit conversion exact
        if !bindings::irq_settings_no_debug(desc) {
            bindings::note_interrupt(desc, retval);
        }
        retval
    }
}

/// handle_irq_event — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn handle_irq_event(desc: *mut bindings::irq_desc) -> bindings::irqreturn_t {
    unsafe {
        *istate(desc) &= !IRQS_PENDING;
        irqd_set(core::ptr::addr_of_mut!((*desc).irq_data), IRQD_IRQ_INPROGRESS);
        bindings::raw_spin_unlock(core::ptr::addr_of_mut!((*desc).lock));

        let ret = handle_irq_event_percpu(desc);

        bindings::raw_spin_lock(core::ptr::addr_of_mut!((*desc).lock));
        irqd_clear(core::ptr::addr_of_mut!((*desc).irq_data), IRQD_IRQ_INPROGRESS);
        ret
    }
}

// upstream: EXPORT_SYMBOL_GPL(handle_bad_irq); EXPORT_SYMBOL_GPL(no_action);
kernel::export_c_symbol_gpl!(handle_bad_irq);
kernel::export_c_symbol_gpl!(no_action);
