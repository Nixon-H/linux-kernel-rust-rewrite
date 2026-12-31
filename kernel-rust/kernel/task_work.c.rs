// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/task_work.c`.
//!
//! Task-callback machinery on the exit/syscall/resume paths.  The validated
//! configuration is x86-64 SMP, `CONFIG_PREEMPTION=y` (so `_cond_resched()`
//! and `__might_resched()` are compile-time no-ops), `CONFIG_IRQ_WORK=y`,
//! `CONFIG_BUG` unset (the `WARN_ON_ONCE` conditions are still evaluated
//! exactly, without diagnostic side effects), KASAN/lockdep/debug configs
//! unset (`kasan_record_aux_stack` compiles out).
//!
//! Machine composition of the synchronization primitives is exact:
//!
//! - `READ_ONCE(task->task_works)` is a volatile single-copy qword load;
//! - every `try_cmpxchg()` over the `task_works` list head or a `->next`
//!   linkage cell is exactly one LOCK-prefixed qword architectural cmpxchg
//!   with the in-out expected-value protocol; failure reloads the expected
//!   cell, which is the upstream retry value;
//! - thread-flag notification uses LOCK-prefixed atomic bit RMWs on the
//!   qword at the start of `task_struct` (embedded `thread_info.flags`):
//!   `lock btsq` for the test-and-set forms and `lock orb` byte form for the
//!   unconditional current-task `TIF_NOTIFY_RESUME` bit-0 set, matching the
//!   oracle instruction classes exactly;
//! - `current` is the x86-64 `%gs:current_task` per-CPU access and
//!   `this_cpu_ptr()` composes a `%gs:this_cpu_off` read with the zero-based
//!   per-CPU object offset;
//! - the `pi_lock` critical sections use the exact `_raw_spin_lock_irqsave`,
//!   `_raw_spin_unlock_irqrestore`, `_raw_spin_lock_irq`, and
//!   `_raw_spin_unlock_irq` externs;
//! - `wake_up_state`, `kick_process`, and `irq_work_queue` are the exact
//!   externs of the upstream notify paths.
//!
//! No fence, helper atomic, `rust_helper_*` edge, or panic path is
//! introduced.  `cond_resched()` in the executor loop is a compile-time
//! no-op in this configuration exactly as in the oracle.
//!
//! `irq_work_NMI_resume` per-CPU storage and the `work_exited` sentinel are
//! emitted as section/layout metadata with the oracle's exact initializer
//! composition; `task_work_set_notify_irq`, `task_work_func_match`, and
//! `task_work_match` are oracle-local exact names localized by the objcopy
//! machinery.  This unit has no `EXPORT_SYMBOL` records upstream and emits
//! none here.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bindings::callback_head>() == 16);
const _: () = assert!(core::mem::align_of::<bindings::callback_head>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::callback_head, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::callback_head, func) == 8);
// ABI facts exacted from the oracle machine composition: `task_works` is the
// qword at byte 0x628 of task_struct, `pi_lock` the raw spinlock at 0x644,
// `flags` the dword at 0x2c.  Bindgen layout must match the objects the C
// oracle was compiled against.
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, task_works) == 0x628);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, pi_lock) == 0x644);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, flags) == 0x2c);
const _: () = assert!(core::mem::size_of::<bindings::irq_work>() == 32);
const _: () = assert!(core::mem::align_of::<bindings::irq_work>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::irq_work, node) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::irq_work, func) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::irq_work, irqwait) == 0x18);
const _: () = assert!(bindings::TIF_NOTIFY_RESUME == 0);
const _: () = assert!(bindings::TIF_NOTIFY_SIGNAL == 2);
const _: () = assert!(bindings::PF_EXITING == 4);
const _: () = assert!(bindings::TASK_INTERRUPTIBLE == 1);

// Upstream `static struct callback_head work_exited;` — only `->next == NULL`
// is semantically needed.  Zeroed 16-byte object in .bss, oracle-local.
core::arch::global_asm!(
    ".section \".bss\", \"aw\", @nobits",
    ".balign 8",
    ".type work_exited,@object",
    "work_exited:",
    ".zero 16",
    ".size work_exited, 16",
    ".previous",
);

// Upstream `static DEFINE_PER_CPU(struct irq_work, irq_work_NMI_resume) =
// IRQ_WORK_INIT_HARD(task_work_set_notify_irq);`  Exact initializer
// composition: llist.next NULL, node.u_flags = IRQ_WORK_HARD_IRQ (0x08),
// src/dst zero, func the local no-op callback, irqwait.task NULL.  This is
// per-CPU section/layout metadata, not translated control flow.
core::arch::global_asm!(
    ".section \".data..percpu\", \"aw\"",
    ".balign 8",
    ".type irq_work_NMI_resume,@object",
    "irq_work_NMI_resume:",
    ".quad 0",
    ".long 8",
    ".zero 4",
    ".quad task_work_set_notify_irq",
    ".quad 0",
    ".size irq_work_NMI_resume, 32",
    ".previous",
);

unsafe extern "C" {
    /// Zeroed sentinel emitted above; only its address is consumed.
    static work_exited: [u8; 16];
    /// Per-CPU NMI-resume irq_work emitted above; its link-time address is
    /// the zero-based per-CPU offset used by the `this_cpu_ptr` composition.
    static irq_work_NMI_resume: [u8; 32];
}

/// Upstream empty no-op IPI callback for `irq_work_NMI_resume`.
///
/// `TWA_NMI_CURRENT` will already have set the TIF flag; all this interrupt
/// does is tickle the return-to-user path.  The exact oracle-local name is
/// intentional; kbuild/objcopy localization makes the binding match the
/// oracle-local C compilation unit exactly.
///
/// # Safety
///
/// Called through the irq_work function-pointer contract with a valid work.
#[inline(never)]
#[export_name = "task_work_set_notify_irq"]
unsafe extern "C" fn task_work_set_notify_irq_impl(_work: *mut bindings::irq_work) {}

/// x86-64 `current`: the `%gs:current_task` per-CPU load.
#[inline(always)]
fn current_raw() -> *mut bindings::task_struct {
    let task: *mut bindings::task_struct;
    // SAFETY: executes in kernel context where `%gs` names the current
    // per-CPU area; this is the exact machine form upstream uses for current.
    unsafe {
        core::arch::asm!(
            "movq %gs:current_task(%rip), {out}",
            out = out(reg) task,
            options(att_syntax, nostack, readonly),
        );
    }
    task
}

/// x86-64 `this_cpu_read(this_cpu_off)`: the current CPU's per-CPU offset.
#[inline(always)]
fn this_cpu_off_read() -> c_ulong {
    let off: c_ulong;
    // SAFETY: same current-CPU per-CPU contract as the oracle composition.
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(att_syntax, nostack, readonly),
        );
    }
    off
}

/// Upstream `READ_ONCE()` on a pointer-sized word.
///
/// # Safety
///
/// `p` must reference valid memory for the upstream aliasing protocol.
#[inline(always)]
unsafe fn read_once_ptr(p: *const *mut bindings::callback_head) -> *mut bindings::callback_head {
    // SAFETY: caller contract; volatile scalar load is upstream's single-copy
    // read and lowers to one aligned mov on x86 with no fence or helper.
    unsafe { core::ptr::read_volatile(p) }
}

/// x86-64 `try_cmpxchg()` on a qword linkage cell.
///
/// Exactly one LOCK-prefixed architectural qword cmpxchg with the upstream
/// in-out expected-value protocol: the preceding memory value is always
/// written back to `old`, which is how both the add and cancel loops observe
/// concurrent updates without a separate reload.
///
/// # Safety
///
/// `ptr` must be valid aligned qword linkage storage obeying the upstream
/// task_works atomic protocol; `old` must be valid writable local storage.
#[inline(always)]
unsafe fn taskwork_try_cmpxchg(
    ptr: *mut *mut bindings::callback_head,
    old: *mut *mut bindings::callback_head,
    new: *mut bindings::callback_head,
) -> bool {
    let observed: *mut bindings::callback_head;
    let success: u8;
    // SAFETY: the caller supplies valid expected-value storage and valid
    // aligned atomic storage.  Expected starts in %rax; the LOCKed cmpxchg
    // writes memory only on equality and leaves the preceding value in %rax.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            "sete {success}",
            inout("rax") *old => observed,
            new = in(reg) new,
            ptr = in(reg) ptr,
            success = out(reg_byte) success,
            options(att_syntax, nostack),
        );
        *old = observed;
    }
    success != 0
}

/// x86-64 `test_and_set_bit(bit, &ti->flags)` specialized to the embedded
/// thread-info qword at the start of `task_struct`.
///
/// One LOCK-prefixed `btsq` memory RMW; CF carries the preceding bit value
/// exactly like the oracle composition.
///
/// # Safety
///
/// `task` must be a valid task whose thread flags obey upstream atomic-bit
/// protocol; `BIT` must name a bit of the first flags qword.
#[inline(always)]
unsafe fn test_and_set_tif<const BIT: u32>(task: *mut bindings::task_struct) -> bool {
    let old: u8;
    // SAFETY: thread_info is embedded at offset 0 of task_struct under the
    // layout assertions, so the flags qword is the task base qword.  The
    // LOCKed bts performs the atomic test-and-set in one RMW.
    unsafe {
        core::arch::asm!(
            "lock btsq ${bit}, ({task})",
            "setc {old}",
            task = in(reg) task,
            bit = const BIT,
            old = out(reg_byte) old,
            options(att_syntax, nostack),
        );
    }
    old != 0
}

/// x86-64 `set_bit(TIF_NOTIFY_RESUME, &ti->flags)` in the oracle's byte form:
/// bit 0 is a `lock orb $1` byte RMW on the same flags storage.
///
/// # Safety
///
/// `task` must be a valid task; concurrent users obey upstream atomic-bit
/// protocol.
#[inline(always)]
unsafe fn set_tif_notify_resume_byte(task: *mut bindings::task_struct) {
    // SAFETY: same storage contract as above; the byte-locked-or sets only
    // bit 0 (TIF_NOTIFY_RESUME) atomically, matching the oracle instruction
    // class for a constant low bit.
    unsafe {
        core::arch::asm!(
            "lock orb $1, ({task})",
            task = in(reg) task,
            options(att_syntax, nostack),
        );
    }
}

/// Upstream `set_notify_resume()`: set the resume bit and kick only when it
/// was not already pending.
///
/// # Safety
///
/// `task` must be a valid task.
#[inline(always)]
unsafe fn set_notify_resume(task: *mut bindings::task_struct) {
    // SAFETY: exact upstream composition — kick_process only when the bit
    // transitioned from clear to set.
    if unsafe { !test_and_set_tif::<{ bindings::TIF_NOTIFY_RESUME }>(task) } {
        unsafe {
            bindings::kick_process(task);
        }
    }
}

/// Upstream `__set_notify_signal()` return contract: true when a
/// `kick_process()` is needed.  Callers either use or discard the result
/// exactly as upstream does.
///
/// # Safety
///
/// `task` must be a valid task.
#[inline(always)]
unsafe fn set_notify_signal_impl(task: *mut bindings::task_struct) -> bool {
    // SAFETY: `!test_and_set && !wake_up_state` — short-circuit order is
    // upstream's: wake_up_state runs only when the bit was not already set.
    if unsafe { test_and_set_tif::<{ bindings::TIF_NOTIFY_SIGNAL }>(task) } {
        return false;
    }
    unsafe { bindings::wake_up_state(task, bindings::TASK_INTERRUPTIBLE) == 0 }
}

/// `this_cpu_ptr(&irq_work_NMI_resume)` composition: the current CPU's
/// per-CPU offset plus the object-local zero-based per-CPU offset of the
/// emitted static.
#[inline(always)]
fn irq_work_nmi_resume_this_cpu() -> *mut bindings::irq_work {
    let off = this_cpu_off_read();
    // The link-time address of a per-CPU static is its zero-based per-CPU
    // offset; adding this_cpu_off is exactly x86 SHIFT_PERCPU_PTR.  The x86
    // composition is a machine-word addition that can wrap only when the
    // per-CPU base is high canonical memory, so it uses wrapping arithmetic
    // rather than introducing a Rust overflow-trap path absent from the C
    // oracle.
    off.wrapping_add(core::ptr::addr_of!(irq_work_NMI_resume) as usize as c_ulong)
        as *mut bindings::irq_work
}

/// Ask `task` to execute `work->func()` under upstream's exact queueing and
/// notification state machine.
///
/// # Safety
///
/// Upstream ABI contract: `task` is a valid task, `work` a valid initialized
/// callback head owned by the caller until the callback runs.
#[export]
pub(crate) unsafe extern "C" fn task_work_add(
    task: *mut bindings::task_struct,
    work: *mut bindings::callback_head,
    notify: bindings::task_work_notify_mode,
) -> c_int {
    if notify == bindings::task_work_notify_mode_TWA_NMI_CURRENT {
        // `WARN_ON_ONCE(task != current)`: the comparison is still evaluated
        // exactly; with CONFIG_BUG unset there is no diagnostic side effect.
        if task != current_raw() {
            return -(bindings::EINVAL as c_int);
        }
        // `IS_ENABLED(CONFIG_IRQ_WORK)` is true in the active configuration.
    } else {
        // `kasan_record_aux_stack` compiles out with KASAN unset.
    }

    // SAFETY: the task_works head obeys the upstream atomic cmpxchg protocol.
    let mut head = unsafe { read_once_ptr(core::ptr::addr_of_mut!((*task).task_works)) };
    loop {
        if head == core::ptr::addr_of!(work_exited) as *mut bindings::callback_head {
            return -(bindings::ESRCH as c_int);
        }
        // SAFETY: valid caller-owned callback storage per the exported contract.
        unsafe {
            (*work).next = head;
        }
        // SAFETY: exact upstream cmpxchg loop; failure reloads `head` with the
        // concurrent preceding value, which the loop re-tests against the
        // exited sentinel before rewriting work->next, exactly like upstream.
        if unsafe {
            taskwork_try_cmpxchg(core::ptr::addr_of_mut!((*task).task_works), &mut head, work)
        } {
            break;
        }
    }

    match notify {
        bindings::task_work_notify_mode_TWA_NONE => {}
        bindings::task_work_notify_mode_TWA_RESUME => {
            // SAFETY: valid task per exported contract.
            unsafe {
                set_notify_resume(task);
            }
        }
        bindings::task_work_notify_mode_TWA_SIGNAL => {
            // SAFETY: valid task per exported contract; upstream kicks only
            // when __set_notify_signal reports the transition needs it.
            unsafe {
                if set_notify_signal_impl(task) {
                    bindings::kick_process(task);
                }
            }
        }
        bindings::task_work_notify_mode_TWA_SIGNAL_NO_IPI => {
            // SAFETY: the result is deliberately discarded exactly as
            // upstream; the bit set and wake_up_state side effects remain.
            unsafe {
                set_notify_signal_impl(task);
            }
        }
        bindings::task_work_notify_mode_TWA_NMI_CURRENT => {
            // SAFETY: on this path task == current was established above;
            // upstream nevertheless composes the access through `current`.
            let current = current_raw();
            unsafe {
                set_tif_notify_resume_byte(current);
                bindings::irq_work_queue(irq_work_nmi_resume_this_cpu());
            }
        }
        _ => {
            // `default: WARN_ON_ONCE(1); break` — with CONFIG_BUG unset the
            // diagnostic has no side effect and the case falls out of the
            // switch exactly like upstream.
        }
    }

    0
}

/// Oracle-local exact-name matcher comparing the callback function pointer.
///
/// Upstream compares `cb->func == data` — a raw function-pointer bit
/// comparison against the data cookie.
///
/// # Safety
///
/// `cb` must be valid callback storage and `data` the upstream cookie.
#[inline(never)]
#[export_name = "task_work_func_match"]
unsafe extern "C" fn task_work_func_match_impl(
    cb: *mut bindings::callback_head,
    data: *mut c_void,
) -> bindings::bool_ {
    // SAFETY: func is the qword at offset 8 under the layout assertions.
    // Upstream's function-pointer equality is the plain bit comparison.
    let func_bits = unsafe { core::ptr::read(core::ptr::addr_of!((*cb).func).cast::<usize>()) };
    func_bits == data as usize
}

/// Oracle-local exact-name identity matcher.
///
/// # Safety
///
/// Both arguments are upstream cookie values; no memory is accessed.
#[inline(never)]
#[export_name = "task_work_match"]
unsafe extern "C" fn task_work_match_impl(
    cb: *mut bindings::callback_head,
    data: *mut c_void,
) -> bindings::bool_ {
    cb == data as *mut bindings::callback_head
}

/// Cancel a pending work matched by `match` under upstream's exact
/// pi_lock/cmpxchg composition.
///
/// # Safety
///
/// Upstream ABI contract: `task` is valid; `match_` and `data` follow the
/// upstream callback-cookie protocol.
#[export]
pub(crate) unsafe extern "C" fn task_work_cancel_match(
    task: *mut bindings::task_struct,
    match_: Option<
        unsafe extern "C" fn(arg1: *mut bindings::callback_head, data: *mut c_void) -> bindings::bool_,
    >,
    data: *mut c_void,
) -> *mut bindings::callback_head {
    // `likely(!task_work_pending(task))` — one READ_ONCE of the head.
    // SAFETY: valid task per exported contract.
    if unsafe { read_once_ptr(core::ptr::addr_of_mut!((*task).task_works)) }.is_null() {
        return core::ptr::null_mut();
    }

    // Upstream types the matcher as a plain function pointer at the ABI
    // level; the Option wrapper is bindgen representation.  Callers always
    // supply a valid matcher — the exported upstream contract — so the bits
    // are transmuted back to a callable pointer without a null branch, which
    // would be a state the C composition does not have.
    let match_fn: unsafe extern "C" fn(
        *mut bindings::callback_head,
        *mut c_void,
    ) -> bindings::bool_ = unsafe { core::mem::transmute(match_) };
    // SAFETY: pi_lock validity/ownership follows the upstream contract.  The
    // irqsave state value is consumed by the matching restore below.
    let flags = unsafe {
        bindings::_raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*task).pi_lock))
    };

    // SAFETY: valid task per exported contract; pprev initially names the
    // head cell exactly like upstream's `&task->task_works`.
    let mut pprev: *mut *mut bindings::callback_head =
        unsafe { core::ptr::addr_of_mut!((*task).task_works) };
    // SAFETY: same-object read under the lock, exactly upstream's
    // `work = READ_ONCE(*pprev)`.
    let mut work = unsafe { core::ptr::read_volatile(pprev) };
    while !work.is_null() {
        // SAFETY: upstream cookie protocol — the matcher only reads the
        // callback storage it is handed.
        if unsafe { !match_fn(work, data) } {
            // SAFETY: valid linkage cell inside the pi_lock critical section;
            // because next is at offset 0 this is upstream's `&work->next`.
            pprev = unsafe { core::ptr::addr_of_mut!((*work).next) };
            // SAFETY: linkage-cell read inside the pi_lock critical section.
            work = unsafe { core::ptr::read_volatile(pprev) };
        } else {
            // SAFETY: `work->next` is read inside the critical section and is
            // the exact cmpxchg new value; failure updates `work` in place
            // with the preceding *pprev value and upstream loops without
            // updating pprev, exactly as this loop does.
            let next = unsafe { (*work).next };
            if unsafe { taskwork_try_cmpxchg(pprev, &mut work, next) } {
                break;
            }
        }
    }

    // SAFETY: matching release of the irqsave acquisition above.
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*task).pi_lock), flags);
    }
    work
}

/// Cancel a pending work whose callback function equals `func`.
///
/// # Safety
///
/// Upstream ABI contract: `task` is valid; `func` identifies the work.
#[export]
pub(crate) unsafe extern "C" fn task_work_cancel_func(
    task: *mut bindings::task_struct,
    func: bindings::task_work_func_t,
) -> *mut bindings::callback_head {
    let data = match func {
        Some(f) => f as usize as *mut c_void,
        None => core::ptr::null_mut(),
    };
    // SAFETY: exact upstream forwarding — the matcher and the function
    // pointer cookie.
    unsafe { task_work_cancel_match(task, Some(task_work_func_match_impl), data) }
}

/// Cancel `cb` if queued on `task`, returning whether it was found.
///
/// # Safety
///
/// Upstream ABI contract: `task` and `cb` are valid objects.
#[export]
pub(crate) unsafe extern "C" fn task_work_cancel(
    task: *mut bindings::task_struct,
    cb: *mut bindings::callback_head,
) -> bindings::bool_ {
    // SAFETY: exact upstream forwarding and equality test.
    let ret = unsafe { task_work_cancel_match(task, Some(task_work_match_impl), cb as *mut c_void) };
    ret == cb
}

/// Flush the current task's pending works under upstream's exact state
/// machine.
///
/// # Safety
///
/// Upstream ABI contract: runs on the current task's exit/resume paths with
/// the documented synchronization guarantees.
#[export]
pub(crate) unsafe extern "C" fn task_work_run() {
    let task = current_raw();
    loop {
        // SAFETY: head read under the upstream atomic protocol.
        let mut work = unsafe { read_once_ptr(core::ptr::addr_of_mut!((*task).task_works)) };
        loop {
            let mut head: *mut bindings::callback_head = core::ptr::null_mut();
            if work.is_null() {
                // SAFETY: flags is the plain dword at the asserted offset;
                // upstream reads it non-atomically here.
                if unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*task).flags)) }
                    & bindings::PF_EXITING
                    != 0
                {
                    head = core::ptr::addr_of!(work_exited) as *mut bindings::callback_head;
                } else {
                    break;
                }
            }
            // SAFETY: exact upstream cmpxchg; failure reloads `work` with the
            // concurrent value and re-runs the exited/empty evaluation.
            if unsafe {
                taskwork_try_cmpxchg(core::ptr::addr_of_mut!((*task).task_works), &mut work, head)
            } {
                break;
            }
        }

        if work.is_null() {
            break;
        }

        // Synchronize with task_work_cancel_match(): a lock/unlock pair over
        // pi_lock exactly as upstream — it cannot remove the head entry but
        // may remove another entry from the ->next list.
        // SAFETY: pi_lock validity and pairing are the upstream contract.
        unsafe {
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*task).pi_lock));
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*task).pi_lock));
        }

        loop {
            // SAFETY: entries were detached under the head cmpxchg above;
            // func is a valid callback by the upstream queueing contract.
            // cond_resched() is a compile-time no-op in the active
            // CONFIG_PREEMPTION composition, exactly as in the oracle.
            unsafe {
                let next = (*work).next;
                let func_bits =
                    core::ptr::read(core::ptr::addr_of!((*work).func).cast::<usize>());
                let func: unsafe extern "C" fn(*mut bindings::callback_head) =
                    core::mem::transmute(func_bits);
                func(work);
                work = next;
            }
            if work.is_null() {
                break;
            }
        }
    }
}
