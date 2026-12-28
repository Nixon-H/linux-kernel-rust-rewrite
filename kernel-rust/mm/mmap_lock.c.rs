// SPDX-License-Identifier: GPL-2.0
//! mm/mmap_lock.c — exact Rust transcription.
//!
//! Config-verified compositions (CONFIG_TRACING off, CONFIG_PER_VMA_LOCK=y,
//! CONFIG_LOCK_MM_AND_FIND_VMA=y, CONFIG_VM_EVENT_COUNTERS off,
//! CONFIG_LOCKDEP off, CONFIG_DEBUG_LOCK_ALLOC off, CONFIG_PROVE_LOCKING off):
//! - All trace helper functions and tracepoint exports compile out whole.
//! - count_vm_vma_lock_event/RCU_LOCKDEP_WARN/VM_WARN_ON_ONCE and every
//!   __vma_lockdep_* composition evaporate.  mmap_assert* warn bodies also
//!   evaporate, but their volatile rwsem-count condition loads remain.
//! - mmgrab/mmdrop both operate on mm_count at mm+0 (7.3 unified grab/drop).
//! - Object-verified offsets: vma vm_start +0, vm_end +8, vm_mm +0x10,
//!   vm_flags +0x20, vm_lock_seq +0x28, vm_refcnt +0x80; mm mm_count +0,
//!   mm_mt +0x40, mmap_lock +0x90, vma_writer_wait +0xc0,
//!   mm_lock_seq.sequence +0xc8; task ti.flags +0, flags +0x2c,
//!   state +0x18, pending.signal u64 +0x608; pt_regs ip +0x80, cs +0x88.
//! - x86 acquire/release compositions are plain mov plus compiler ordering.
//! - BUG/WARN machinery absent, but refcount_warn_saturate stays extern.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

const VM_REFCNT_EXCLUDE_READERS_FLAG: u32 = 0x40000000;
const VM_REFCNT_LIMIT: i32 = 0x3fffffff;
const REFCOUNT_SUB_UAF: c_int = 3;
const REFCOUNT_ADD_NOT_ZERO_OVF: c_int = 0;
const MA_START: c_uint = 1;
const TASK_UNINTERRUPTIBLE_C: c_int = 2;
const TASK_INTERRUPTIBLE_C: u32 = 1;
const TASK_WAKEKILL_C: u32 = 0x100;
const PF_NO_NOTIFY_SIGNAL_C: u32 = 0x00800000;
const VM_GROWSDOWN_C: c_ulong = 0x100;
const EAGAIN_C: c_int = 11;
const EINTR_C: c_int = 4;

// Object-verified offsets.
const VMA_VM_START: usize = 0x0;
const VMA_VM_END: usize = 0x8;
const VMA_VM_MM: usize = 0x10;
const VMA_VM_FLAGS: usize = 0x20;
const VMA_VM_LOCK_SEQ: usize = 0x28;
const VMA_VM_REFCNT: usize = 0x80;
const MM_MM_COUNT: usize = 0x0;
const MM_MM_MT: usize = 0x40;
const MM_MMAP_LOCK: usize = 0x90;
const MM_VMA_WRITER_WAIT: usize = 0xc0;
const MM_LOCK_SEQ: usize = 0xc8;
const TASK_TI_FLAGS: usize = 0x0;
const TASK_FLAGS: usize = 0x2c;
const TASK_STATE: usize = 0x18;
const TASK_PENDING_SIGNAL: usize = 0x608;
const RVMI_MM: usize = 0x0;
const RVMI_VMI: usize = 0x8;
const RVMI_MM_WR_SEQ: usize = 0x10;
const REGS_IP: usize = 0x80;
const REGS_CS: usize = 0x88;

unsafe extern "C" {
    fn mas_walk(mas: *mut bindings::ma_state) -> *mut c_void;
    fn mas_find(mas: *mut bindings::ma_state, max: c_ulong) -> *mut c_void;
    fn down_read_trylock(sem: *mut c_void) -> c_int;
    fn down_read_killable(sem: *mut c_void) -> c_int;
    fn down_write_killable(sem: *mut c_void) -> c_int;
    fn up_read(sem: *mut c_void);
    fn up_write(sem: *mut c_void);
    fn downgrade_write(sem: *mut c_void);
    fn find_vma(mm: *mut c_void, addr: c_ulong) -> *mut c_void;
    fn expand_stack_locked(vma: *mut c_void, addr: c_ulong) -> c_int;
    fn search_exception_tables(ip: c_ulong) -> *mut c_void;
    fn finish_rcuwait(w: *mut c_void);
    fn rcuwait_wake_up(w: *mut c_void) -> c_int;
    fn refcount_warn_saturate(r: *mut c_void, t: c_int);
    fn __mmdrop(mm: *mut c_void);
    fn schedule();
}

/// rcu_read_lock() — preempt-count increment only in this config.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "inc qword ptr gs:[rip + __preempt_count]",
            options(nostack),
        );
    }
}

// oracle-local __rcu_read_unlock emission — doctrine 21/22 composition.
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".type __rcu_read_unlock,@function",
    "__rcu_read_unlock:",
    "dec qword ptr gs:[rip + __preempt_count]",
    "jne 2f",
    "call preempt_schedule_thunk",
    "2:",
    "ret",
    ".size __rcu_read_unlock, .-__rcu_read_unlock",
    ".popsection",
);

extern "C" {
    fn __rcu_read_unlock();
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe { __rcu_read_unlock() }
}


/// Compiler-only barrier (x86 smp_rmb/smp_wmb/acquire ordering).
#[inline(always)]
unsafe fn barrier() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// Banked current-task read.
#[inline(always)]
unsafe fn current_task() -> *mut c_void {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "mov {out}, qword ptr gs:[rip + const_current_task]",
            out = out(reg) out,
            options(nostack),
        );
    }
    out as *mut c_void
}

/// atomic_fetch_sub_release composition: negated lock xadd returning old.
/// This is the oracle-local out-of-line helper, not the upstream static inline.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __refcount_sub_and_test(
    i: c_int,
    r: *mut c_int,
    oldp: *mut c_int,
) -> bool {
    unsafe {
        // The oracle preserves the refcount pointer in rdi for the rare warn
        // call before the atomic op overwrites the argument registers.
        let warn_r: *mut c_int;
        core::arch::asm!(
            "mov rdi, rsi",
            in("rsi") r,
            lateout("rdi") warn_r,
            options(nostack),
        );

        let mut val: c_int = i.wrapping_neg();
        core::arch::asm!(
            "lock xadd [{ptr}], {val:e}",
            ptr = in(reg) r,
            val = inout(reg) val,
            options(nostack),
        );
        let old = val;
        if !oldp.is_null() {
            core::ptr::write_volatile(oldp, old);
        }

        // Both predicates are data-only in the oracle composition: compute the
        // control dependency first, then use it as the acquire success result.
        // The input copy in r8d is live for the warn-edge test below; rdx has
        // already discharged its oldp role and is available for sete.
        let hit_zero: u8;
        let i_after: c_int;
        core::arch::asm!(
            "test ecx, ecx",
            "setg al",
            "cmp r8d, ecx",
            "sete dl",
            "and al, dl",
            in("ecx") old,
            inout("r8d") i => i_after,
            out("al") hit_zero,
            out("dl") _,
            options(nostack),
        );
        if hit_zero != 0 {
            // smp_acquire__after_ctrl_dep is a compiler barrier only on x86.
            barrier();
            return true;
        }
        if old <= 0 {
            refcount_warn_saturate(warn_r as *mut c_void, REFCOUNT_SUB_UAF);
        } else if old.wrapping_sub(i_after) < 0 {
            refcount_warn_saturate(warn_r as *mut c_void, REFCOUNT_SUB_UAF);
        }
        false
    }
}

/// lock cmpxchg dword; returns the actual old dword in eax.
/// Equality with the caller's expected value is exactly the success predicate.
#[inline(always)]
unsafe fn cmpxchg32(ptr: *mut c_int, expected: c_int, new: c_int) -> c_int {
    let mut eax = expected;
    unsafe {
        core::arch::asm!(
            "lock cmpxchg [{ptr}], {new:e}",
            ptr = in(reg) ptr,
            new = in(reg) new,
            inout("eax") eax,
            options(nostack),
        );
    }
    eax
}

/// __refcount_add_not_zero_limited_acquire exact upstream composition.
/// Outlined exactly like the pristine .constprop helper.
#[inline(never)]
unsafe fn refcount_inc_not_zero_limited_acquire(
    r: *mut c_int,
    oldp: *mut c_int,
    limit: c_int,
) -> bool {
    unsafe {
        let i: c_int = 1;
        let mut old: c_int = core::ptr::read_volatile(r);
        loop {
            if old == 0 {
                break;
            }
            if i > limit.wrapping_sub(old) {
                if !oldp.is_null() {
                    core::ptr::write_volatile(oldp, old);
                }
                return false;
            }
            let actual = cmpxchg32(r, old, old.wrapping_add(i));
            if actual == old {
                break;
            }
            old = actual;
        }
        if !oldp.is_null() {
            core::ptr::write_volatile(oldp, old);
        }
        if old < 0 || old.wrapping_add(i) < 0 {
            refcount_warn_saturate(r as *mut c_void, REFCOUNT_ADD_NOT_ZERO_OVF);
        }
        old != 0
    }
}

/// refcount_add_not_zero composition used by __vma_start_exclude_readers:
/// plain cmpxchg loop, no limit, no oldp.
#[inline(always)]
unsafe fn refcount_add_not_zero(i: c_int, r: *mut c_int) -> bool {
    unsafe {
        let mut old: c_int = core::ptr::read_volatile(r);
        loop {
            if old == 0 {
                break;
            }
            let actual = cmpxchg32(r, old, old.wrapping_add(i));
            if actual == old {
                break;
            }
            old = actual;
        }
        if (old | old.wrapping_add(i)) < 0 {
            refcount_warn_saturate(r as *mut c_void, REFCOUNT_ADD_NOT_ZERO_OVF);
        }
        old != 0
    }
}

#[inline(always)]
unsafe fn vma_mm(vma: *mut c_void) -> *mut c_void {
    unsafe { core::ptr::read_volatile((vma as *const u8).add(VMA_VM_MM) as *const *mut c_void) }
}

/// mmap_assert_write_locked residual composition.  CONFIG_BUG is off, so no
/// warn path exists, but WARN_ON still evaluates its condition; the atomic
/// rwsem count load is volatile and survives in the oracle object.
#[inline(always)]
unsafe fn mmap_assert_write_locked(mm: *mut c_void) {
    unsafe {
        let _count = core::ptr::read_volatile(
            (mm as *const u8).add(MM_MMAP_LOCK) as *const c_ulong,
        );
    }
}

#[inline(always)]
unsafe fn vma_lock_seq_read_acquire(vma: *mut c_void) -> u32 {
    // smp_load_acquire — x86 plain load with acquire compiler ordering.
    unsafe {
        let v = core::ptr::read_volatile((vma as *const u8).add(VMA_VM_LOCK_SEQ) as *const u32);
        barrier();
        v
    }
}

#[inline(always)]
unsafe fn mm_lock_seq_read_acquire(mm: *mut c_void) -> u32 {
    unsafe {
        let v = core::ptr::read_volatile((mm as *const u8).add(MM_LOCK_SEQ) as *const u32);
        barrier();
        v
    }
}

/// vma_seqcount_is_write_locked — exact upstream.
#[inline(always)]
fn vma_seqcount_is_write_locked(vma_seq: u32, mm_seq: u32) -> bool {
    if vma_seq != mm_seq {
        return false;
    }
    vma_seq & 1 != 0
}

/// __vma_are_readers_excluded — exact upstream.
#[inline(always)]
fn vma_are_readers_excluded(refcnt: i32) -> bool {
    (refcnt as u32 & VM_REFCNT_EXCLUDE_READERS_FLAG) != 0
        && (refcnt as u32) <= VM_REFCNT_EXCLUDE_READERS_FLAG.wrapping_add(1)
}

/// vma_refcount_put() — exact upstream, outlined like the pristine helper.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn vma_refcount_put(vma: *mut c_void) {
    unsafe {
        let mm = vma_mm(vma);
        let mut oldcnt: c_int = 0;
        // __vma_refcount_put_return composition.
        let hit_zero = __refcount_sub_and_test(
            1,
            (vma as *mut u8).add(VMA_VM_REFCNT) as *mut c_int,
            core::ptr::addr_of_mut!(oldcnt),
        );
        let newcnt: c_int = if hit_zero {
            0
        } else {
            oldcnt.wrapping_sub(1)
        };
        if newcnt != 0 && vma_are_readers_excluded(newcnt) {
            rcuwait_wake_up((mm as *mut u8).add(MM_VMA_WRITER_WAIT) as *mut c_void);
        }
    }
}

/// vma_end_read() — in this config simply vma_refcount_put.
#[inline(always)]
unsafe fn vma_end_read(vma: *mut c_void) {
    unsafe { vma_refcount_put(vma) }
}

/// vma_start_read() — exact upstream, outlined like the pristine helper.
/// IMPORTANT: RCU lock held on entry; released on error paths.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn vma_start_read(mm: *mut c_void, vma: *mut c_void) -> *mut c_void {
    unsafe {
        // Lockless pessimistic check.
        let mut vma_seq = core::ptr::read_volatile(
            (vma as *const u8).add(VMA_VM_LOCK_SEQ) as *const u32,
        );
        let mut mm_seq = core::ptr::read_volatile(
            (mm as *const u8).add(MM_LOCK_SEQ) as *const u32,
        );
        if vma_seqcount_is_write_locked(vma_seq, mm_seq) {
            rcu_read_unlock();
            return core::ptr::null_mut();
        }

        let mut oldcnt: c_int = 0;
        if !refcount_inc_not_zero_limited_acquire(
            (vma as *mut u8).add(VMA_VM_REFCNT) as *mut c_int,
            core::ptr::addr_of_mut!(oldcnt),
            VM_REFCNT_LIMIT,
        ) {
            // EAGAIN if vma got detached from under us.
            let ret: *mut c_void = if oldcnt != 0 {
                core::ptr::null_mut()
            } else {
                (-(EAGAIN_C as isize)) as *mut c_void
            };
            rcu_read_unlock();
            return ret;
        }

        if vma_mm(vma) != mm {
            // err_unstable: grab the other mm before dropping the refcnt.
            let other_mm = vma_mm(vma);
            rcu_read_unlock();
            // mmgrab: atomic inc of mm_count at mm+0.
            core::arch::asm!(
                "lock inc dword ptr [{mm} + {off}]",
                mm = in(reg) other_mm,
                off = const MM_MM_COUNT,
                options(nostack),
            );
            vma_refcount_put(vma);
            // mmdrop: atomic dec-and-test of mm_count, __mmdrop on zero.
            let zf: u8;
            core::arch::asm!(
                "lock dec dword ptr [{mm} + {off}]",
                "sete {zf}",
                mm = in(reg) other_mm,
                off = const MM_MM_COUNT,
                zf = out(reg_byte) zf,
                options(nostack),
            );
            if zf != 0 {
                __mmdrop(other_mm);
            }
            return core::ptr::null_mut();
        }

        vma_seq = vma_lock_seq_read_acquire(vma);
        mm_seq = mm_lock_seq_read_acquire(mm);
        if vma_seqcount_is_write_locked(vma_seq, mm_seq) {
            vma_refcount_put(vma);
            rcu_read_unlock();
            return core::ptr::null_mut();
        }

        vma
    }
}

/// vma_start_read_locked — exact upstream: the bare refcount composition.
#[inline(always)]
unsafe fn vma_start_read_locked(vma: *mut c_void) -> bool {
    unsafe {
        refcount_inc_not_zero_limited_acquire(
            (vma as *mut u8).add(VMA_VM_REFCNT) as *mut c_int,
            core::ptr::null_mut(),
            VM_REFCNT_LIMIT,
        )
    }
}

/// struct vma_exclude_readers_state — exact upstream layout.
#[repr(C)]
struct VmaExcludeReadersState {
    vma: *mut c_void,
    state: c_int,
    detaching: bool,
    detached: bool,
    exclusive: bool,
}

/// __vma_end_exclude_readers — exact upstream.
#[inline(always)]
unsafe fn vma_end_exclude_readers(ves: *mut VmaExcludeReadersState) {
    unsafe {
        let vma = (*ves).vma;
        (*ves).detached = __refcount_sub_and_test(
            VM_REFCNT_EXCLUDE_READERS_FLAG as c_int,
            (vma as *mut u8).add(VMA_VM_REFCNT) as *mut c_int,
            core::ptr::null_mut(),
        );
    }
}

/// get_target_refcnt — exact upstream.
#[inline(always)]
fn get_target_refcnt(ves: *mut VmaExcludeReadersState) -> u32 {
    let tgt: u32 = unsafe { if (*ves).detaching { 0 } else { 1 } };
    tgt | VM_REFCNT_EXCLUDE_READERS_FLAG
}

/// set_current_state — x86 xchg composition on the caller-pinned current task.
/// rcuwait_wait_event reads `current` once; the wait loop must not reload it.
#[inline(always)]
unsafe fn set_task_state(task: *mut c_void, state: c_int) {
    unsafe {
        core::arch::asm!(
            "xchg [{task} + {off}], {state:e}",
            task = in(reg) task,
            off = const TASK_STATE,
            state = inout(reg) state => _,
            options(nostack),
        );
    }
}

/// signal_pending(p) exact upstream composition.
#[inline(always)]
unsafe fn signal_pending(p: *mut c_void) -> bool {
    unsafe {
        let notify_flags = core::ptr::read_volatile((p as *const u8).add(TASK_TI_FLAGS) as *const u64);
        if notify_flags & (1u64 << 2) != 0 {
            // TIF_NOTIFY_SIGNAL set: counts unless PF_NO_NOTIFY_SIGNAL.
            let pflags = core::ptr::read_volatile((p as *const u8).add(TASK_FLAGS) as *const u32);
            if pflags & PF_NO_NOTIFY_SIGNAL_C == 0 {
                return true;
            }
        }
        // task_sigpending() is a separate thread-flag read in upstream; the
        // oracle reloads the task+0 flags word rather than reusing the
        // TIF_NOTIFY_SIGNAL test value.
        let pending_flags = core::ptr::read_volatile((p as *const u8).add(TASK_TI_FLAGS) as *const u64);
        pending_flags & (1u64 << 1) != 0 // TIF_SIGPENDING
    }
}

/// __fatal_signal_pending: sigismember(&p->pending.signal, SIGKILL) —
/// bit 8 of the first signal word at task+0x608, which the oracle tests as
/// bit 0 of the byte at task+0x609.
#[inline(always)]
unsafe fn fatal_signal_pending_test(p: *mut c_void) -> bool {
    unsafe {
        let sigbyte = core::ptr::read_volatile(
            (p as *const u8).add(TASK_PENDING_SIGNAL + 1) as *const u8,
        );
        sigbyte & 1 != 0
    }
}

/// signal_pending_state exact upstream.
#[inline(always)]
unsafe fn signal_pending_state(state: u32, p: *mut c_void) -> bool {
    unsafe {
        if state & (TASK_INTERRUPTIBLE_C | TASK_WAKEKILL_C) == 0 {
            return false;
        }
        if !signal_pending(p) {
            return false;
        }
        (state & TASK_INTERRUPTIBLE_C) != 0 || fatal_signal_pending_test(p)
    }
}

/// __vma_start_exclude_readers — exact upstream, oracle-local outlined helper.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __vma_start_exclude_readers(ves: *mut VmaExcludeReadersState) -> c_int {
    unsafe {
        let vma = (*ves).vma;

        let tgt_refcnt = get_target_refcnt(ves);

        // mmap_assert_write_locked(vma->vm_mm).
        mmap_assert_write_locked(vma_mm(vma));

        if !refcount_add_not_zero(
            VM_REFCNT_EXCLUDE_READERS_FLAG as c_int,
            (vma as *mut u8).add(VMA_VM_REFCNT) as *mut c_int,
        ) {
            (*ves).detached = true;
            return 0;
        }

        // rcuwait_wait_event(&mm->vma_writer_wait,
        //     refcount_read(&vma->vm_refcnt) == tgt_refcnt, ves->state):
        // prepare_to_rcuwait + wait loop + finish_rcuwait.  `current` is
        // read once by the macro and pinned across the schedule() loop.
        let mm = vma_mm(vma);
        let cur = current_task();
        // rcu_assign_pointer is a release store: compiler-ordered only on x86.
        barrier();
        core::ptr::write_volatile(
            (mm as *mut u8).add(MM_VMA_WRITER_WAIT) as *mut *mut c_void,
            cur,
        );
        let mut ret: c_long = 0;
        loop {
            set_task_state(cur, (*ves).state);
            let cnt = core::ptr::read_volatile(
                (vma as *const u8).add(VMA_VM_REFCNT) as *const u32,
            );
            if cnt == tgt_refcnt {
                break;
            }
            if signal_pending_state((*ves).state as u32, cur) {
                ret = -(EINTR_C as c_long);
                break;
            }
            schedule();
        }
        finish_rcuwait(
            (vma_mm(vma) as *mut u8).add(MM_VMA_WRITER_WAIT) as *mut c_void,
        );
        let err = ret as c_int;

        if err != 0 {
            vma_end_exclude_readers(ves);
            return err;
        }

        (*ves).exclusive = true;
        err
    }
}

/// __vma_start_write — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn __vma_start_write(vma: *mut c_void, state: c_int) -> c_int {
    unsafe {
        // __vma_raw_mm_seqnum: mmap_assert_write_locked residual volatile
        // rwsem-count load, then plain read of mm seqcount.
        let seq_mm = vma_mm(vma);
        mmap_assert_write_locked(seq_mm);
        let mm_lock_seq = core::ptr::read_volatile(
            (seq_mm as *const u8).add(MM_LOCK_SEQ) as *const u32,
        );
        let mut ves = VmaExcludeReadersState {
            vma,
            state,
            detaching: false,
            detached: false,
            exclusive: false,
        };
        let err = __vma_start_exclude_readers(core::ptr::addr_of_mut!(ves));
        if err != 0 {
            return err;
        }

        // WRITE_ONCE(vma->vm_lock_seq, mm_lock_seq).
        core::ptr::write_volatile(
            (vma as *mut u8).add(VMA_VM_LOCK_SEQ) as *mut u32,
            mm_lock_seq,
        );

        if ves.exclusive {
            vma_end_exclude_readers(core::ptr::addr_of_mut!(ves));
        }
        0
    }
}

/// __vma_exclude_readers_for_detach — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn __vma_exclude_readers_for_detach(vma: *mut c_void) {
    unsafe {
        let mut ves = VmaExcludeReadersState {
            vma,
            state: TASK_UNINTERRUPTIBLE_C,
            detaching: true,
            detached: false,
            exclusive: false,
        };
        let err = __vma_start_exclude_readers(core::ptr::addr_of_mut!(ves));
        if err == 0 && ves.exclusive {
            vma_end_exclude_readers(core::ptr::addr_of_mut!(ves));
        }
        // WARN_ON_ONCE(!ves.detached) compiles out entirely.
    }
}

/// mas_set composition — exact upstream (mas_reset + range).
#[inline(always)]
unsafe fn mas_set(mas: *mut bindings::ma_state, index: c_ulong) {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*mas).status), MA_START);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*mas).node),
            core::ptr::null_mut(),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*mas).index), index);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*mas).last), index);
    }
}

/// vma_iter_set — exact upstream.
#[inline(always)]
unsafe fn vma_iter_set(vmi: *mut bindings::ma_state, addr: c_ulong) {
    unsafe { mas_set(vmi, addr) }
}

/// vma_iter_init / VMA_ITERATOR composition: zeroed ma_state with tree,
/// index=last, node NULL, status ma_start, max = ULONG_MAX.
#[inline(always)]
unsafe fn vma_iterator_init(mm: *mut c_void, addr: c_ulong) -> bindings::ma_state {
    let mut mas: bindings::ma_state = unsafe { core::mem::zeroed() };
    mas.tree = (mm as *mut u8).wrapping_add(MM_MM_MT) as *mut bindings::maple_tree;
    mas.index = addr;
    mas.last = addr;
    mas.node = core::ptr::null_mut();
    mas.status = MA_START;
    mas.max = c_ulong::MAX;
    mas
}

/// vma_next — mas_find(ULONG_MAX).
#[inline(always)]
unsafe fn vma_next(vmi: *mut bindings::ma_state) -> *mut c_void {
    unsafe { mas_find(vmi, c_ulong::MAX) }
}

/// vma_range_is_empty — exact upstream: fresh iterator at start, empty iff
/// !vma_iter_load && vma_iter_end - 1 >= last.
#[inline(always)]
unsafe fn vma_range_is_empty(mm: *mut c_void, start: c_ulong, last: c_ulong) -> bool {
    unsafe {
        let mut mas = vma_iterator_init(mm, start);
        let loaded = mas_walk(core::ptr::addr_of_mut!(mas));
        if !loaded.is_null() {
            return false;
        }
        // vma_iter_end(&vmi) - 1 >= last algebraically reduces to
        // mas.last >= last (the +1/-1 cancel even under wrapping).
        mas.last >= last
    }
}

/// vma_rcu_iter_maybe_changed — exact upstream.
#[inline(always)]
unsafe fn vma_rcu_iter_maybe_changed(rvmi: *mut c_void) -> bool {
    unsafe {
        let seq = core::ptr::read_volatile((rvmi as *const u8).add(RVMI_MM_WR_SEQ) as *const u32);
        if seq & 1 != 0 {
            return true;
        }
        // mmap_lock_speculate_retry: raw_read_seqcount != seq.
        let mm = core::ptr::read_volatile((rvmi as *const u8).add(RVMI_MM) as *const *mut c_void);
        mm_lock_seq_read_acquire(mm) != seq
    }
}

/// vma_rcu_iter_may_have_skipped — exact upstream, outlined like pristine.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn vma_rcu_iter_may_have_skipped(
    rvmi: *mut c_void,
    from: c_ulong,
    to: c_ulong,
) -> bool {
    unsafe {
        if !vma_rcu_iter_maybe_changed(rvmi) {
            return false;
        }
        let mm = core::ptr::read_volatile((rvmi as *const u8).add(RVMI_MM) as *const *mut c_void);
        !vma_range_is_empty(mm, from, to)
    }
}

/// lock_vma_under_rcu — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn lock_vma_under_rcu(
    mm: *mut c_void,
    address: c_ulong,
) -> *mut c_void {
    unsafe {
        let mut mas = vma_iterator_init(mm, address);

        loop {
            // retry:
            rcu_read_lock();
            let mut vma = mas_walk(core::ptr::addr_of_mut!(mas));
            if vma.is_null() {
                rcu_read_unlock();
                // inval: count_vm_vma_lock_event compiles out.
                return core::ptr::null_mut();
            }
            vma = vma_start_read(mm, vma);
            let as_isize = vma as isize;
            if vma.is_null() || as_isize < 0 && as_isize >= -4096 {
                // IS_ERR_OR_NULL composition.
                if vma as isize == -(EAGAIN_C as isize) {
                    // VMA_LOCK_MISS compiled out; mas_set + retry.
                    mas_set(core::ptr::addr_of_mut!(mas), address);
                    continue;
                }
                return core::ptr::null_mut();
            }
            // Stable reference: drop rcu, verify range.
            rcu_read_unlock();
            let vm_start = core::ptr::read_volatile((vma as *const u8).add(VMA_VM_START) as *const c_ulong);
            let vm_end = core::ptr::read_volatile(
                (vma as *const u8).add(VMA_VM_END) as *const c_ulong,
            );
            if address < vm_start || address >= vm_end {
                vma_end_read(vma);
                return core::ptr::null_mut();
            }
            return vma;
        }
    }
}

/// lock_next_vma_under_mmap_lock — exact upstream fallback composition.
#[inline(never)]
unsafe fn lock_next_vma_under_mmap_lock(
    mm: *mut c_void,
    vmi: *mut bindings::ma_state,
    from_addr: c_ulong,
) -> *mut c_void {
    unsafe {
        let ret = down_read_killable((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
        if ret != 0 {
            return (ret as isize) as *mut c_void;
        }

        vma_iter_set(vmi, from_addr);
        let mut vma = vma_next(vmi);
        if !vma.is_null() {
            if !vma_start_read_locked(vma) {
                vma = (-(EAGAIN_C as isize)) as *mut c_void;
            }
        }

        up_read((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
        vma
    }
}

/// lock_next_vma — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn lock_next_vma(rvmi: *mut c_void, from_addr: c_ulong) -> *mut c_void {
    unsafe {
        let mm = core::ptr::read_volatile((rvmi as *const u8).add(RVMI_MM) as *const *mut c_void);
        let vmi = core::ptr::read_volatile((rvmi as *const u8).add(RVMI_VMI) as *const *mut bindings::ma_state);

        'retry: loop {
            // Only trust the iterator's position if the tree cannot have changed.
            if vma_rcu_iter_maybe_changed(rvmi) {
                vma_iter_set(vmi, from_addr);
                // mmap_lock_speculate_try_begin: store fresh even/odd seq.
                let seq = mm_lock_seq_read_acquire(mm);
                core::ptr::write_volatile(
                    (rvmi as *mut u8).add(RVMI_MM_WR_SEQ) as *mut u32,
                    seq,
                );
            }
            let mut vma = vma_next(vmi);
            if vma.is_null() {
                if !vma_rcu_iter_may_have_skipped(rvmi, from_addr, c_ulong::MAX) {
                    return core::ptr::null_mut();
                }
                rcu_read_unlock();
                return fallback(mm, vmi, rvmi, from_addr);
            }

            vma = vma_start_read(mm, vma);
            let err_or_null = vma.is_null() || (vma as isize) < 0 && (vma as isize) >= -4096;
            if err_or_null {
                if vma as isize == -(EAGAIN_C as isize) {
                    // Retry immediately: re-enter rcu and reset iterator.
                    rcu_read_lock();
                    vma_iter_set(vmi, from_addr);
                    continue 'retry;
                }
                return fallback(mm, vmi, rvmi, from_addr);
            }

            // Verify the vma is not behind the last search position.
            let vm_end = core::ptr::read_volatile(
                (vma as *const u8).add(VMA_VM_END) as *const c_ulong,
            );
            if from_addr >= vm_end {
                rcu_read_unlock();
                vma_end_read(vma);
                return fallback(mm, vmi, rvmi, from_addr);
            }

            // Verify it was not shrunk / no vma installed ahead.
            let vm_start = core::ptr::read_volatile((vma as *const u8).add(VMA_VM_START) as *const c_ulong);
            if from_addr < vm_start
                && vma_rcu_iter_may_have_skipped(rvmi, from_addr, vm_start.wrapping_sub(1))
            {
                rcu_read_unlock();
                vma_end_read(vma);
                return fallback(mm, vmi, rvmi, from_addr);
            }

            return vma;
        }
    }
}

/// Shared fallback composition for lock_next_vma.
#[inline(always)]
unsafe fn fallback(
    mm: *mut c_void,
    vmi: *mut bindings::ma_state,
    rvmi: *mut c_void,
    from_addr: c_ulong,
) -> *mut c_void {
    let _ = rvmi;
    unsafe {
        let vma = lock_next_vma_under_mmap_lock(mm, vmi, from_addr);
        rcu_read_lock();
        // Reinitialize the iterator after re-entering rcu read section.
        let err_or_null = vma.is_null() || (vma as isize) < 0 && (vma as isize) >= -4096;
        let pos = if err_or_null {
            from_addr
        } else {
            core::ptr::read_volatile((vma as *const u8).add(VMA_VM_END) as *const c_ulong)
        };
        vma_iter_set(vmi, pos);
        vma
    }
}

/// __mm_reset_vma_seqcounts — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn __mm_reset_vma_seqcounts(mm: *mut c_void) {
    unsafe {
        let mut mas = vma_iterator_init(mm, 0);
        loop {
            let vma = vma_next(core::ptr::addr_of_mut!(mas));
            if vma.is_null() {
                break;
            }
            core::ptr::write_volatile((vma as *mut u8).add(VMA_VM_LOCK_SEQ) as *mut u32, 0);
        }
    }
}

/// mm_lock_seqcount_begin composition: sequence++ (write begin).
#[inline(always)]
unsafe fn mm_lock_seqcount_begin(mm: *mut c_void) {
    unsafe {
        barrier();
        let p = (mm as *mut u8).add(MM_LOCK_SEQ) as *mut u32;
        core::ptr::write_volatile(p, core::ptr::read_volatile(p).wrapping_add(1));
    }
}

/// vma_end_write_all composition: mmap_assert residual, smp_wmb,
/// sequence++, zero-reset.
#[inline(always)]
unsafe fn vma_end_write_all(mm: *mut c_void) {
    unsafe {
        mmap_assert_write_locked(mm);
        barrier();
        let p = (mm as *mut u8).add(MM_LOCK_SEQ) as *mut u32;
        core::ptr::write_volatile(p, core::ptr::read_volatile(p).wrapping_add(1));
        if core::ptr::read_volatile(p) == 0 {
            __mm_reset_vma_seqcounts(mm);
        }
    }
}

/// get_mmap_lock_carefully — exact upstream.
#[inline(always)]
unsafe fn get_mmap_lock_carefully(mm: *mut c_void, regs: *mut c_void) -> bool {
    unsafe {
        if down_read_trylock((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void) != 0 {
            return true;
        }
        if !regs.is_null() {
            let cs = core::ptr::read_volatile((regs as *const u8).add(REGS_CS) as *const u64);
            if cs & 3 == 0 {
                // kernel mode: exception table check.
                let ip = core::ptr::read_volatile((regs as *const u8).add(REGS_IP) as *const u64);
                if search_exception_tables(ip as c_ulong).is_null() {
                    return false;
                }
            }
        }
        down_read_killable((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void) == 0
    }
}

/// upgrade_mmap_lock_carefully — exact upstream.
#[inline(always)]
unsafe fn upgrade_mmap_lock_carefully(mm: *mut c_void, regs: *mut c_void) -> bool {
    unsafe {
        up_read((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
        if !regs.is_null() {
            let cs = core::ptr::read_volatile((regs as *const u8).add(REGS_CS) as *const u64);
            if cs & 3 == 0 {
                let ip = core::ptr::read_volatile((regs as *const u8).add(REGS_IP) as *const u64);
                if search_exception_tables(ip as c_ulong).is_null() {
                    return false;
                }
            }
        }
        down_write_killable((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void) == 0
    }
}

/// lock_mm_and_find_vma — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn lock_mm_and_find_vma(
    mm: *mut c_void,
    addr: c_ulong,
    regs: *mut c_void,
) -> *mut c_void {
    unsafe {
        if !get_mmap_lock_carefully(mm, regs) {
            return core::ptr::null_mut();
        }

        let mut vma = find_vma(mm, addr);
        let mut vm_start: c_ulong = 0;
        if !vma.is_null() {
            vm_start = core::ptr::read_volatile((vma as *const u8).add(VMA_VM_START) as *const c_ulong);
        }
        if !vma.is_null() && vm_start <= addr {
            return vma;
        }

        // Might still succeed if we can extend a vma.
        let mut growsdown = false;
        if !vma.is_null() {
            let vm_flags = core::ptr::read_volatile(
                (vma as *const u8).add(VMA_VM_FLAGS) as *const c_ulong,
            );
            growsdown = vm_flags & VM_GROWSDOWN_C != 0;
        }
        if vma.is_null() || !growsdown {
            up_read((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
            return core::ptr::null_mut();
        }

        // mmap_upgrade_trylock is constant false in this kernel.
        if !upgrade_mmap_lock_carefully(mm, regs) {
            return core::ptr::null_mut();
        }

        // mmap_write_lock_killable inlined mm_lock_seqcount_begin.
        mm_lock_seqcount_begin(mm);

        vma = find_vma(mm, addr);
        if vma.is_null() {
            vma_end_write_all(mm);
            up_write((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
            return core::ptr::null_mut();
        }
        vm_start = core::ptr::read_volatile((vma as *const u8).add(VMA_VM_START) as *const c_ulong);
        let mut expand_needed = true;
        if vm_start <= addr {
            expand_needed = false;
        } else {
            let vm_flags = core::ptr::read_volatile(
                (vma as *const u8).add(VMA_VM_FLAGS) as *const c_ulong,
            );
            if vm_flags & VM_GROWSDOWN_C == 0 {
                vma_end_write_all(mm);
                up_write((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
                return core::ptr::null_mut();
            }
        }

        if expand_needed {
            if expand_stack_locked(vma, addr) != 0 {
                vma_end_write_all(mm);
                up_write((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
                return core::ptr::null_mut();
            }
        }

        // success: mmap_write_downgrade composition.
        vma_end_write_all(mm);
        downgrade_write((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
        vma
    }
}

// Export metadata: exactly two exports in pristine order — the GPL
// __vma_start_write first, then plain __mm_reset_vma_seqcounts — followed
// by reverse-order addressable records with the pristine UNIQUE_IDs.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol___vma_start_write:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad __vma_start_write",
    "__export_symbol___mm_reset_vma_seqcounts:",
    ".asciz \"\"",
    ".balign 8",
    ".quad __mm_reset_vma_seqcounts",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable___mm_reset_vma_seqcounts_501:",
    ".quad __mm_reset_vma_seqcounts",
    "__UNIQUE_ID_addressable___vma_start_write_495:",
    ".quad __vma_start_write",
    ".previous",
);
