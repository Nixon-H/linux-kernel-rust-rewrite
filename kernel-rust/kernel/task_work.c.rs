// SPDX-License-Identifier: GPL-2.0
//! Exact Rust transcription of kernel/task_work.c (Linux 7.3.7).
//!
//! Composition resolutions (all upstream-verified):
//! - try_cmpxchg on the pointer-width task_works chain: the instrumented
//!   wrappers collapse (KCSAN/KASAN absent) to raw_try_cmpxchg — consumed
//!   through rust_helper_try_cmpxchg_ptr, the same 8-byte cmpxchg the C
//!   compiler emits, over the byte-identical pointer object.
//! - READ_ONCE: volatile reads, exact.
//! - cond_resched(): CONFIG_PREEMPTION=y without PREEMPT_DYNAMIC makes
//!   _cond_resched() a constant-0 static inline; DEBUG_ATOMIC_SLEEP unset
//!   makes __might_resched empty — the macro transcribes to zero code.
//! - kasan_record_aux_stack: KASAN unset — empty inline, zero code.
//! - WARN_ON_ONCE: CONFIG_BUG unset — evaluates and yields the condition
//!   with no side effects; the value-using form transcribes as the plain
//!   condition, the discarded form (WARN_ON_ONCE(1)) as no code.
//! - set_tsk_thread_flag chain: set_bit on &task->thread_info.flags through
//!   the banked rust_helper bitops (x86 out-of-line composition exact).
//! - IS_ENABLED(CONFIG_IRQ_WORK): constant true — the TWA_NMI_CURRENT
//!   branch is live exactly as upstream.
//! - irq_work_NMI_resume: exact IRQ_WORK_INIT_HARD static composition —
//!   node.u_flags = IRQ_WORK_HARD_IRQ (0x08), func set, irqwait zeroed,
//!   everything else zero — in .data..percpu exactly.
//! - this_cpu_ptr: consumed through the C shim so the identical percpu
//!   composition is emitted.
//! - PI-lock ordering, the cancel cmpxchg race window, and the run loop's
//!   work_exited publication protocol transcribed statement-exact.

#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_void};

const EINVAL: c_int = 22;
const ESRCH: c_int = 3;

extern "C" {
    fn rust_helper_try_cmpxchg_ptr(ptr: *mut *mut c_void, old: *mut *mut c_void,
                                   new: *mut c_void) -> bool;
    fn rust_helper_this_cpu_ptr_irq_work_nmi_resume() -> *mut bindings::irq_work;
    fn rust_helper_set_bit(nr: usize, addr: *mut usize);
    fn rust_helper_test_and_set_bit(nr: isize, addr: *mut usize) -> bool;
    fn wake_up_state(p: *mut bindings::task_struct, state: c_uint) -> c_int;
    fn kick_process(p: *mut bindings::task_struct);
    fn irq_work_queue(work: *mut bindings::irq_work) -> bool;
    #[link_name = "_raw_spin_lock_irqsave"]
    fn raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> usize;
    #[link_name = "_raw_spin_unlock_irqrestore"]
    fn raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: usize);
    #[link_name = "_raw_spin_lock_irq"]
    fn raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    #[link_name = "_raw_spin_unlock_irq"]
    fn raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
}

use kernel::ffi::c_uint;

const IRQ_WORK_HARD_IRQ: c_uint = 0x08;

/// work_exited — the exit sentinel; only ->next == NULL matters, exact.
static mut WORK_EXITED: bindings::callback_head = bindings::callback_head {
    next: core::ptr::null_mut(),
    func: None,
};

/// task_work_set_notify_irq — the no-op IPI body, exact.
unsafe extern "C" fn task_work_set_notify_irq(_entry: *mut bindings::irq_work) {
    // No-op exactly as upstream: the interrupt only tickles the
    // return-to-user path.
}

/// irq_work_NMI_resume per-cpu — exact IRQ_WORK_INIT_HARD composition:
/// .node = { .u_flags = IRQ_WORK_HARD_IRQ }, .func = the no-op,
/// .irqwait = zeroed rcuwait; every other byte zero exactly as C emits.
#[no_mangle]
#[link_section = ".data..percpu"]
pub static mut irq_work_NMI_resume: bindings::irq_work = bindings::irq_work {
    node: bindings::__call_single_node {
        llist: bindings::llist_node { next: core::ptr::null_mut() },
        __bindgen_anon_1: bindings::__call_single_node__bindgen_ty_1 { u_flags: IRQ_WORK_HARD_IRQ },
        src: 0,
        dst: 0,
    },
    func: Some(task_work_set_notify_irq),
    irqwait: bindings::rcuwait { task: core::ptr::null_mut() },
};

/// READ_ONCE(task->task_works) — volatile, exact.
#[inline]
unsafe fn read_task_works(task: *mut bindings::task_struct) -> *mut bindings::callback_head {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*task).task_works)) }
}

/// try_cmpxchg(&task->task_works, &head, work) — exact pointer-width
/// composition through the shim; old/head updated in place on failure.
#[inline]
unsafe fn try_cmpxchg_works(task: *mut bindings::task_struct,
                            head: *mut *mut bindings::callback_head,
                            work: *mut bindings::callback_head) -> bool {
    unsafe {
        rust_helper_try_cmpxchg_ptr(
            core::ptr::addr_of_mut!((*task).task_works) as *mut *mut c_void,
            head as *mut *mut c_void,
            work as *mut c_void)
    }
}

/// set_tsk_thread_flag(task, flag) — exact chain to set_bit on ti flags.
#[inline]
unsafe fn set_tsk_thread_flag(task: *mut bindings::task_struct, flag: usize) {
    unsafe {
        rust_helper_set_bit(flag, core::ptr::addr_of_mut!((*task).thread_info.flags) as *mut usize)
    };
}

/// test_and_set_tsk_thread_flag — exact chain.
#[inline]
unsafe fn test_and_set_tsk_thread_flag(task: *mut bindings::task_struct, flag: isize) -> bool {
    unsafe {
        rust_helper_test_and_set_bit(flag, core::ptr::addr_of_mut!((*task).thread_info.flags) as *mut usize)
    }
}

/// set_notify_resume — exact inline composition.
#[inline]
unsafe fn set_notify_resume(task: *mut bindings::task_struct) {
    unsafe { set_tsk_thread_flag(task, bindings::TIF_NOTIFY_RESUME as usize) };
}

/// __set_notify_signal — exact inline composition.
#[inline]
unsafe fn set_notify_signal_inner(task: *mut bindings::task_struct) -> bool {
    unsafe {
        !test_and_set_tsk_thread_flag(task, bindings::TIF_NOTIFY_SIGNAL as isize)
            && wake_up_state(task, bindings::TASK_INTERRUPTIBLE) == 0
    }
}

/// task_work_add — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn task_work_add(task: *mut bindings::task_struct,
                                       work: *mut bindings::callback_head,
                                       notify: bindings::task_work_notify_mode) -> c_int {
    unsafe {
        if notify == bindings::task_work_notify_mode_TWA_NMI_CURRENT {
            // WARN_ON_ONCE yields its condition exactly (CONFIG_BUG unset).
            if task != bindings::get_current() {
                return -EINVAL;
            }
            // IS_ENABLED(CONFIG_IRQ_WORK) is constant true here.
        }
        // kasan_record_aux_stack: zero code (KASAN unset).

        let mut head = read_task_works(task);
        loop {
            if head == core::ptr::addr_of_mut!(WORK_EXITED) {
                return -ESRCH;
            }
            (*work).next = head;
            if try_cmpxchg_works(task, core::ptr::addr_of_mut!(head), work) {
                break;
            }
        }

        match notify {
            x if x == bindings::task_work_notify_mode_TWA_NONE => {}
            x if x == bindings::task_work_notify_mode_TWA_RESUME => {
                set_notify_resume(task);
            }
            x if x == bindings::task_work_notify_mode_TWA_SIGNAL => {
                if set_notify_signal_inner(task) {
                    kick_process(task);
                }
            }
            x if x == bindings::task_work_notify_mode_TWA_SIGNAL_NO_IPI => {
                set_notify_signal_inner(task);
            }
            x if x == bindings::task_work_notify_mode_TWA_NMI_CURRENT => {
                set_tsk_thread_flag(bindings::get_current(), bindings::TIF_NOTIFY_RESUME as usize);
                irq_work_queue(rust_helper_this_cpu_ptr_irq_work_nmi_resume());
            }
            _ => {
                // WARN_ON_ONCE(1) transcribes to no code exactly.
            }
        }
    }
    0
}

/// task_work_cancel_match — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn task_work_cancel_match(
    task: *mut bindings::task_struct,
    match_fn: Option<unsafe extern "C" fn(*mut bindings::callback_head, *mut c_void) -> bool>,
    data: *mut c_void) -> *mut bindings::callback_head {
    unsafe {
        let mut pprev: *mut *mut bindings::callback_head = core::ptr::addr_of_mut!((*task).task_works);
        let match_fn = match_fn.expect("match callback is never NULL upstream");

        // task_work_pending: READ_ONCE(task->task_works), exact.
        if read_task_works(task).is_null() {
            return core::ptr::null_mut();
        }

        let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*task).pi_lock));
        let mut work = core::ptr::read_volatile(pprev);
        while !work.is_null() {
            if !match_fn(work, data) {
                pprev = core::ptr::addr_of_mut!((*work).next);
                work = core::ptr::read_volatile(pprev);
            } else {
                // try_cmpxchg(pprev, &work, work->next): the same pointer-width
                // composition on the chain link itself.
                let next = (*work).next;
                let mut old = work;
                if rust_helper_try_cmpxchg_ptr(pprev as *mut *mut c_void,
                                               core::ptr::addr_of_mut!(old) as *mut *mut c_void,
                                               next as *mut c_void) {
                    break;
                }
                work = old;
                if work.is_null() {
                    break;
                }
            }
        }
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*task).pi_lock), flags);
        work
    }
}

/// task_work_func_match — cb->func == data compared as pointer bits, exact.
unsafe extern "C" fn task_work_func_match(cb: *mut bindings::callback_head, data: *mut c_void) -> bool {
    unsafe { core::mem::transmute::<bindings::task_work_func_t, usize>((*cb).func) == data as usize }
}

/// task_work_cancel_func — exact.
#[no_mangle]
pub unsafe extern "C" fn task_work_cancel_func(
    task: *mut bindings::task_struct,
    func: bindings::task_work_func_t) -> *mut bindings::callback_head {
    unsafe {
        task_work_cancel_match(task, Some(task_work_func_match),
                               core::mem::transmute::<bindings::task_work_func_t, usize>(func) as *mut c_void)
    }
}

/// task_work_match — exact.
unsafe extern "C" fn task_work_match(cb: *mut bindings::callback_head, data: *mut c_void) -> bool {
    cb as *mut c_void == data
}

/// task_work_cancel — exact.
#[no_mangle]
pub unsafe extern "C" fn task_work_cancel(task: *mut bindings::task_struct,
                                          cb: *mut bindings::callback_head) -> bool {
    unsafe {
        let ret = task_work_cancel_match(task, Some(task_work_match), cb as *mut c_void);
        ret == cb
    }
}

/// task_work_run — exact transcription of the flush loop.
#[no_mangle]
pub unsafe extern "C" fn task_work_run() {
    unsafe {
        let task = bindings::get_current();

        loop {
            // work->func() can re-add; publish work_exited only when empty.
            let mut work = read_task_works(task);
            loop {
                let mut head: *mut bindings::callback_head = core::ptr::null_mut();
                if work.is_null() {
                    if (*task).flags & bindings::PF_EXITING != 0 {
                        head = core::ptr::addr_of_mut!(WORK_EXITED);
                    } else {
                        break;
                    }
                }
                if try_cmpxchg_works(task, core::ptr::addr_of_mut!(work), head) {
                    break;
                }
            }

            if work.is_null() {
                break;
            }

            // Serialize with cancel_match: it cannot remove the first entry
            // but can remove from ->next; the lock pairing is exact.
            raw_spin_lock_irq(core::ptr::addr_of_mut!((*task).pi_lock));
            raw_spin_unlock_irq(core::ptr::addr_of_mut!((*task).pi_lock));

            let mut cur = work;
            loop {
                if cur.is_null() {
                    break;
                }
                let next = (*cur).next;
                (*cur).func.expect("work->func is never NULL upstream")(cur);
                cur = next;
                // cond_resched(): zero code in this config, exact.
            }
        }
    }
}

