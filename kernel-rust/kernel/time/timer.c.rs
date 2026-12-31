// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/time/timer.c`.
//!
//! Validated active configuration: x86-64 SMP, `CONFIG_NR_CPUS=2`, HZ=250,
//! periodic tick, `CONFIG_HOTPLUG_CPU=y`, `CONFIG_IRQ_WORK=y`, and
//! `CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS=y`.  `CONFIG_NO_HZ_COMMON`,
//! `CONFIG_HIGH_RES_TIMERS`, `CONFIG_POSIX_TIMERS`, `CONFIG_PREEMPT_RT`,
//! `CONFIG_LOCKDEP`, `CONFIG_DEBUG_OBJECTS_TIMERS`, tracing, jump labels, and
//! BUG/WARN diagnostics are inactive in the migration kernel.  Consequently
//! the deferrable/global timer bases, timer-migration hierarchy, NOHZ idle
//! machinery, debug-objects fixups, lockdep map operations, timer tracepoints,
//! RT expiry lock, sysctl timer-migration control, and POSIX-cputimer work
//! initialization are compile-time absent exactly as in the C oracle.  The
//! active unit is the single-base nine-level timer wheel, its softirq expiry
//! engine, hotplug migration, jiffy rounding API, timer state/delete/shutdown
//! API, process-tick integration, and per-CPU initialization.
//!
//! Machine-composition notes for the concurrency edge:
//!
//! - `timer_bases` is upstream's one-entry-per-CPU `struct timer_base` array in
//!   `.data..percpu`, cacheline aligned and exactly 4,736 bytes for HZ=250's
//!   576 buckets.  Cross-CPU selection uses `__per_cpu_offset`; current-CPU
//!   selection uses the x86 `%gs:this_cpu_off` composition.
//! - `jiffies` reads are volatile single-copy loads.  All circular jiffy
//!   comparisons use upstream's wrapping unsigned subtraction interpreted as a
//!   signed long; all arithmetic that can wrap is explicit `wrapping_*`.
//! - Wheel bucket set/clear uses the architectural non-LOCKed `bts`/`btr`
//!   forms exactly like x86 `__set_bit`/`__test_and_clear_bit`: correct only
//!   under the base lock, with no strengthening to an atomic RMW.
//! - `READ_ONCE`/`WRITE_ONCE` sites in upstream hlist, flags, running-timer,
//!   and next-expiry handling are volatile single-copy accesses here.  Plain C
//!   accesses remain plain Rust memory accesses.  No fence or LOCK is added.
//! - `lock_timer_base` implements upstream's exact timer-flags migration
//!   polling protocol, including the re-check after `_raw_spin_lock_irqsave`
//!   and `pause` relaxation.
//! - The preempt-count restoration in `call_timer_fn` is the x86 non-LOCKed
//!   per-CPU cmpxchg loop preserving the high `PREEMPT_NEED_RESCHED` bit.
//!   `get_cpu_ptr`/`put_cpu_ptr` in hotplug migration use the exact per-CPU
//!   increment/decrement composition and call `preempt_schedule_thunk` only on
//!   the decrement-to-zero edge.
//! - There is no `rust_helper_*` edge, kernel-C fallback, substitute wheel
//!   implementation, panic path, or object-level transcription payload.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong};
use kernel::prelude::*;

/// Active HZ selection (`CONFIG_HZ_250`).
const HZ: c_ulong = 250;
/// Clock divisor shift between adjacent wheel levels.
const LVL_CLK_SHIFT: u32 = 3;
/// Clock divisor between adjacent wheel levels.
const LVL_CLK_DIV: c_ulong = 1 << LVL_CLK_SHIFT;
/// Low clock bits deciding whether collection inspects the next level.
const LVL_CLK_MASK: c_ulong = LVL_CLK_DIV - 1;
/// Buckets in one level.
const LVL_BITS: u32 = 6;
/// Buckets in one level.
const LVL_SIZE: c_ulong = 1 << LVL_BITS;
/// Bucket-index mask inside one level.
const LVL_MASK: c_ulong = LVL_SIZE - 1;
/// Active wheel depth for HZ > 100.
const LVL_DEPTH: u32 = 9;
/// Total bucket count in the single active base.
const WHEEL_SIZE: usize = (LVL_SIZE * LVL_DEPTH as c_ulong) as usize;
/// First delta served by the last level before cutoff handling.
const WHEEL_TIMEOUT_CUTOFF: c_ulong = (LVL_SIZE - 1) << ((LVL_DEPTH - 1) * LVL_CLK_SHIFT);
/// Maximum forced expiry capacity of the wheel.
const WHEEL_TIMEOUT_MAX: c_ulong =
    WHEEL_TIMEOUT_CUTOFF - (1 << ((LVL_DEPTH - 1) * LVL_CLK_SHIFT));
/// Empty-wheel forward sentinel from upstream `include/linux/timer.h`.
const TIMER_NEXT_MAX_DELTA: c_ulong = (1 << 30) - 1;

const TIMER_CPUMASK: u32 = 0x0003_ffff;
const TIMER_MIGRATING: u32 = 0x0004_0000;
const TIMER_BASEMASK: u32 = TIMER_CPUMASK | TIMER_MIGRATING;
const TIMER_DEFERRABLE: u32 = 0x0008_0000;
const TIMER_PINNED: u32 = 0x0010_0000;
const TIMER_IRQSAFE: u32 = 0x0020_0000;
const TIMER_INIT_FLAGS: u32 = TIMER_DEFERRABLE | TIMER_PINNED | TIMER_IRQSAFE;
const TIMER_ARRAYSHIFT: u32 = 22;
const TIMER_ARRAYMASK: u32 = 0xffc0_0000;

const MOD_TIMER_PENDING_ONLY: c_uint = 0x01;
const MOD_TIMER_REDUCE: c_uint = 0x02;
const MOD_TIMER_NOTPENDING: c_uint = 0x04;

/// x86 illegal-pointer delta plus upstream `LIST_POISON2` low value.
const LIST_POISON2_VALUE: usize = 0xdead_0000_0000_0122;
/// `TIMER_SOFTIRQ` is the second softirq vector.
const TIMER_SOFTIRQ: c_int = 1;
/// Highest bit of the machine word, used as inverted need-resched storage.
const PREEMPT_NEED_RESCHED: c_ulong = 1 << (c_ulong::BITS - 1);
/// Bits 24..27 of the low preempt-count word are the hardirq count.
const HARDIRQ_MASK: u32 = 0x0f00_0000;
const _: () = assert!(HZ == 250);
const _: () = assert!(WHEEL_SIZE == 576);
const _: () = assert!(WHEEL_TIMEOUT_CUTOFF == 0x3f00_0000);
const _: () = assert!(WHEEL_TIMEOUT_MAX == 0x3e00_0000);
const _: () = assert!(core::mem::size_of::<bindings::timer_list>() == 0x28);
const _: () = assert!(core::mem::align_of::<bindings::timer_list>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::timer_list, entry) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::timer_list, expires) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::timer_list, function) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::timer_list, flags) == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::hlist_node>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::hlist_node, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::hlist_node, pprev) == 8);
const _: () = assert!(core::mem::size_of::<bindings::hlist_head>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(bindings::TIMER_CPUMASK == TIMER_CPUMASK);
const _: () = assert!(bindings::TIMER_MIGRATING == TIMER_MIGRATING);
const _: () = assert!(bindings::TIMER_BASEMASK == TIMER_BASEMASK);
const _: () = assert!(bindings::TIMER_DEFERRABLE == TIMER_DEFERRABLE);
const _: () = assert!(bindings::TIMER_PINNED == TIMER_PINNED);
const _: () = assert!(bindings::TIMER_IRQSAFE == TIMER_IRQSAFE);
const _: () = assert!(bindings::TIMER_INIT_FLAGS == TIMER_INIT_FLAGS);
const _: () = assert!(bindings::TIMER_ARRAYSHIFT == TIMER_ARRAYSHIFT);
const _: () = assert!(bindings::TIMER_ARRAYMASK == TIMER_ARRAYMASK);
const _: () = assert!(bindings::TIMER_NEXT_MAX_DELTA as c_ulong == TIMER_NEXT_MAX_DELTA);

/// Exact active-layout stand-in for the qspinlock word inside `raw_spinlock_t`.
///
/// The lock object is only operated on by the kernel's real exported spinlock
/// implementation; this unit never interprets its contents.  The representation
/// is the active four-byte qspinlock word and is asserted against bindgen above.
#[repr(C)]
#[derive(Copy, Clone)]
struct RawSpinLockWord(u32);

/// Exact active `struct timer_base` layout for one base per CPU.
///
/// Offsets are part of the internal ABI used by the translated wheel logic:
/// lock at 0, running timer at 8, clocks at 0x10/0x18, CPU at 0x20, state
/// bytes at 0x24..0x26, pending bitmap at 0x28, and 576 bucket heads at 0x70.
#[repr(C, align(64))]
struct TimerBase {
    lock: RawSpinLockWord,
    running_timer: *mut bindings::timer_list,
    clk: c_ulong,
    next_expiry: c_ulong,
    cpu: c_uint,
    next_expiry_recalc: bool,
    is_idle: bool,
    timers_pending: bool,
    pending_map: [c_ulong; 9],
    vectors: [bindings::hlist_head; WHEEL_SIZE],
}

const _: () = assert!(core::mem::size_of::<TimerBase>() == 0x1280);
const _: () = assert!(core::mem::align_of::<TimerBase>() == 0x40);
const _: () = assert!(core::mem::offset_of!(TimerBase, lock) == 0);
const _: () = assert!(core::mem::offset_of!(TimerBase, running_timer) == 0x8);
const _: () = assert!(core::mem::offset_of!(TimerBase, clk) == 0x10);
const _: () = assert!(core::mem::offset_of!(TimerBase, next_expiry) == 0x18);
const _: () = assert!(core::mem::offset_of!(TimerBase, cpu) == 0x20);
const _: () = assert!(core::mem::offset_of!(TimerBase, next_expiry_recalc) == 0x24);
const _: () = assert!(core::mem::offset_of!(TimerBase, is_idle) == 0x25);
const _: () = assert!(core::mem::offset_of!(TimerBase, timers_pending) == 0x26);
const _: () = assert!(core::mem::offset_of!(TimerBase, pending_map) == 0x28);
const _: () = assert!(core::mem::offset_of!(TimerBase, vectors) == 0x70);

const HLIST_HEAD_ZERO: bindings::hlist_head = bindings::hlist_head {
    first: core::ptr::null_mut(),
};

/// Upstream `static DEFINE_PER_CPU(struct timer_base, timer_bases[1])`.
///
/// In the migration object this is the per-CPU template.  The final kernel
/// replicates it per possible CPU and resolves the symbol as the zero-based
/// per-CPU offset in the usual upstream composition.  All mutation is through
/// raw pointers under the upstream locking/hotplug protocol.
#[no_mangle]
#[link_section = ".data..percpu"]
static mut timer_bases: TimerBase = TimerBase {
    lock: RawSpinLockWord(0),
    running_timer: core::ptr::null_mut(),
    clk: 0,
    next_expiry: 0,
    cpu: 0,
    next_expiry_recalc: false,
    is_idle: false,
    timers_pending: false,
    pending_map: [0; 9],
    vectors: [HLIST_HEAD_ZERO; WHEEL_SIZE],
};

// Upstream `__visible u64 jiffies_64 __cacheline_aligned_in_smp =
// INITIAL_JIFFIES`: eight initialized bytes in the cacheline-aligned data
// section.  Assembly is used solely for exact section/size/alignment metadata;
// Rust cannot make an eight-byte object whose type size is not padded to 64
// bytes while also imposing 64-byte object alignment.
core::arch::global_asm!(
    ".section \".data..cacheline_aligned\", \"aw\"",
    ".balign 64",
    ".globl jiffies_64",
    ".type jiffies_64,@object",
    "jiffies_64:",
    ".quad 0xfffedb08",
    ".size jiffies_64, 8",
    ".previous",
);

unsafe extern "C" {
    /// Low 32/64-bit volatile jiffies alias supplied at final link.
    static jiffies: c_ulong;
    /// Per-CPU displacement table.  Zero-length declaration: only the symbol
    /// address is needed, exactly as in the upstream array indexing idiom.
    static __per_cpu_offset: [c_ulong; 0];
    /// Possible-CPU bitmap base.
    static __cpu_possible_mask: [c_ulong; 0];
    /// Static-key count word (jump labels are disabled).
    static force_irqthreads_key: c_int;

    fn hrtimer_run_queues();
    fn irq_work_tick();
    fn open_softirq(nr: c_int, action: Option<unsafe extern "C" fn()>);
    fn preempt_schedule_thunk();
    fn raise_ktimers_thread(nr: c_uint);
    fn rcu_sched_clock_irq(user_tick: c_int);
    fn sched_tick();
    fn __raise_softirq_irqoff(nr: c_uint);
    fn _find_next_bit(addr: *const c_ulong, nbits: c_ulong, start: c_ulong) -> c_ulong;
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
}

/// Circular `time_after(a, b)`: true when `(long)(b - a) < 0`.
#[inline(always)]
fn time_after(a: c_ulong, b: c_ulong) -> bool {
    (b.wrapping_sub(a) as i64) < 0
}

/// Circular `time_before(a, b)`.
#[inline(always)]
fn time_before(a: c_ulong, b: c_ulong) -> bool {
    time_after(b, a)
}

/// Circular `time_after_eq(a, b)`: true when `(long)(a - b) >= 0`.
#[inline(always)]
fn time_after_eq(a: c_ulong, b: c_ulong) -> bool {
    (a.wrapping_sub(b) as i64) >= 0
}

/// Circular `time_before_eq(a, b)`.
#[inline(always)]
fn time_before_eq(a: c_ulong, b: c_ulong) -> bool {
    time_after_eq(b, a)
}

/// Volatile single-copy read of the jiffies alias.
#[inline(always)]
fn jiffies_read() -> c_ulong {
    // SAFETY: `jiffies` is the kernel's volatile monotonic tick storage.  A
    // volatile scalar load is the exact upstream single-copy read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(jiffies)) }
}

/// x86-64 `%gs:cpu_number` load used by `raw_smp_processor_id()`.
#[inline(always)]
fn raw_smp_processor_id_exact() -> c_int {
    let cpu: c_int;
    // SAFETY: executes in kernel context where `%gs` names current per-CPU
    // storage; this is the architectural form used by the C oracle.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) cpu,
            options(att_syntax, nostack, readonly),
        );
    }
    cpu
}

/// x86-64 `%gs:this_cpu_off` load.
#[inline(always)]
fn this_cpu_off_read() -> c_ulong {
    let off: c_ulong;
    // SAFETY: same current per-CPU contract as the oracle composition.
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(att_syntax, nostack, readonly),
        );
    }
    off
}

/// x86-64 `%gs:const_current_task` load used by upstream `current` here.
#[inline(always)]
fn current_exact() -> *mut bindings::task_struct {
    let current: *mut bindings::task_struct;
    // SAFETY: same current-task per-CPU contract as the oracle composition.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) current,
            options(att_syntax, nostack, readonly),
        );
    }
    current
}

/// x86-64 `%gs:__preempt_count` full-qword load.
#[inline(always)]
fn preempt_count_qword() -> c_ulong {
    let count: c_ulong;
    // SAFETY: same current per-CPU preempt-count contract as the oracle.
    unsafe {
        core::arch::asm!(
            "movq %gs:__preempt_count(%rip), {out}",
            out = out(reg) count,
            options(att_syntax, nostack, readonly),
        );
    }
    count
}

/// Upstream `preempt_count()`: low effective count bits as a signed int.
#[inline(always)]
fn preempt_count_exact() -> c_int {
    // The need-resched bit is bit 63 in the separate-bits configuration and
    // therefore cannot affect the low dword returned as int.
    (preempt_count_qword() & !PREEMPT_NEED_RESCHED) as u32 as c_int
}

/// x86 `cpu_relax()` — a pause instruction with compiler memory opacity.
#[inline(always)]
fn cpu_relax_exact() {
    // SAFETY: pause has no preconditions; the memory clobber is supplied by
    // the opaque asm composition just like the upstream relax primitive.
    unsafe {
        core::arch::asm!("pause", options(att_syntax, nostack));
    }
}

/// The zero-based template address of `timer_bases` in the per-CPU section.
#[inline(always)]
fn timer_bases_template_addr() -> usize {
    // SAFETY: taking the address of the static is not an access.  This is the
    // same zero-based per-CPU object identity used by C `per_cpu_ptr`.
    core::ptr::addr_of!(timer_bases) as usize
}

/// Read one entry from the per-CPU displacement table.
///
/// # Safety
///
/// `cpu` must name a possible CPU index for which upstream would index the
/// table.  Callers pass either the timer CPU mask or a hotplug API CPU.
#[inline(always)]
unsafe fn per_cpu_offset(cpu: u32) -> c_ulong {
    // SAFETY: the table is an extern unbounded C array.  The caller contract
    // above is upstream's contract; no Rust bounds check or panic edge exists.
    unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of!(__per_cpu_offset)
                .cast::<c_ulong>()
                .add(cpu as usize),
        )
    }
}

/// Upstream `per_cpu_ptr(&timer_bases[0], cpu)` for the single active base.
///
/// # Safety
///
/// `cpu` must be valid under the upstream caller's timer/hotplug contract.
#[inline(always)]
unsafe fn timer_base_for_cpu(cpu: u32) -> *mut TimerBase {
    // SAFETY: per-CPU displacement arithmetic wraps in the machine-word
    // domain exactly like x86 SHIFT_PERCPU_PTR composition.
    let off = unsafe { per_cpu_offset(cpu) } as usize;
    timer_bases_template_addr().wrapping_add(off) as *mut TimerBase
}

/// Upstream `this_cpu_ptr(&timer_bases[0])` for the single active base.
#[inline(always)]
fn timer_base_this_cpu() -> *mut TimerBase {
    timer_bases_template_addr().wrapping_add(this_cpu_off_read() as usize) as *mut TimerBase
}

/// Upstream active-config `get_timer_cpu_base()`.
///
/// # Safety
///
/// The CPU bits come from a valid timer word or a valid hotplug CPU.
#[inline(always)]
unsafe fn get_timer_cpu_base(cpu: u32) -> *mut TimerBase {
    // SAFETY: caller contract; with CONFIG_NO_HZ_COMMON inactive BASE_LOCAL,
    // BASE_GLOBAL, and BASE_DEF are all the single template base.
    unsafe { timer_base_for_cpu(cpu) }
}

/// Upstream active-config `get_timer_base()`: CPU is the low timer flag mask.
///
/// # Safety
///
/// The flags must come from initialized timer storage.
#[inline(always)]
unsafe fn get_timer_base(tflags: u32) -> *mut TimerBase {
    // SAFETY: the timer word contract supplies initialized CPU bits.
    unsafe { get_timer_cpu_base(tflags & TIMER_CPUMASK) }
}

/// Cast the opaque base lock word to the real raw-spinlock ABI object.
#[inline(always)]
fn base_lock(base: *mut TimerBase) -> *mut bindings::raw_spinlock_t {
    base.cast::<bindings::raw_spinlock_t>()
}

/// Non-LOCKed architectural `btsq` used by x86 `__set_bit`.
///
/// # Safety
///
/// `map` must be valid bitmap storage and synchronization must be supplied by
/// the containing timer-base lock.  This deliberately is not a LOCKed atomic.
#[inline(always)]
unsafe fn bit_set_nonatomic(nr: u32, map: *mut c_ulong) {
    // SAFETY: caller supplies valid locked bitmap storage.  The non-LOCKed
    // bit-string RMW is the exact upstream architectural composition.
    unsafe {
        core::arch::asm!(
            "btsq {nr}, ({addr})",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) map,
            options(att_syntax, nostack),
        );
    }
}

/// Non-LOCKed architectural `btrq` plus carry capture used by x86
/// `__test_and_clear_bit`.
///
/// # Safety
///
/// Same locked-bitmap contract as [`bit_set_nonatomic`].
#[inline(always)]
unsafe fn bit_test_and_clear_nonatomic(nr: u32, map: *mut c_ulong) -> bool {
    let carry: u8;
    // SAFETY: caller supplies valid locked bitmap storage.  The memory RMW is
    // intentionally non-LOCKed; only the carry flag is captured for the return.
    unsafe {
        core::arch::asm!(
            "btrq {nr}, ({addr})",
            "setc {carry}",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) map,
            carry = out(reg_byte) carry,
            options(att_syntax, nostack),
        );
    }
    carry != 0
}

/// Volatile `READ_ONCE` of `timer->flags`.
///
/// # Safety
///
/// `timer` must be valid timer storage under upstream lifetime rules.
#[inline(always)]
unsafe fn timer_flags_read_once(timer: *mut bindings::timer_list) -> u32 {
    // SAFETY: valid aligned machine-word storage by caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*timer).flags)) }
}

/// Volatile `WRITE_ONCE` of `timer->flags`.
///
/// # Safety
///
/// `timer` must be valid timer storage and the caller must hold the upstream
/// synchronization needed for this transition.
#[inline(always)]
unsafe fn timer_flags_write_once(timer: *mut bindings::timer_list, flags: u32) {
    // SAFETY: valid aligned machine-word storage by caller contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*timer).flags), flags);
    }
}

/// Upstream `timer_pending()` — lockless volatile `pprev` null test.
///
/// # Safety
///
/// `timer` must be valid initialized timer storage.
#[inline(always)]
unsafe fn timer_pending(timer: *mut bindings::timer_list) -> bool {
    // SAFETY: valid hlist node storage by caller contract; volatile access is
    // upstream `hlist_unhashed_lockless()`'s READ_ONCE composition.
    unsafe { !core::ptr::read_volatile(core::ptr::addr_of!((*timer).entry.pprev)).is_null() }
}

/// Upstream `timer_get_idx()`.
///
/// # Safety
///
/// `timer` must be valid timer storage.
#[inline(always)]
unsafe fn timer_get_idx(timer: *mut bindings::timer_list) -> u32 {
    // SAFETY: valid flags word by caller contract.  No mask is needed after
    // the shift because array bits are the top ten bits.
    unsafe { (*timer).flags >> TIMER_ARRAYSHIFT }
}

/// Upstream `timer_set_idx()`: preserve all non-array bits.
///
/// # Safety
///
/// Caller must own the timer-base lock protecting this timer.
#[inline(always)]
unsafe fn timer_set_idx(timer: *mut bindings::timer_list, idx: u32) {
    // SAFETY: valid timer storage by caller contract.
    unsafe {
        (*timer).flags = ((*timer).flags & !TIMER_ARRAYMASK) | (idx << TIMER_ARRAYSHIFT);
    }
}

/// Upstream `hlist_empty()` volatile first-element test.
///
/// # Safety
///
/// `head` must be valid hlist-head storage.
#[inline(always)]
unsafe fn hlist_empty(head: *const bindings::hlist_head) -> bool {
    // SAFETY: valid head storage by caller contract; volatile scalar load is
    // upstream READ_ONCE(first).
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).first)).is_null() }
}

/// Upstream `__hlist_del()` exact WRITE_ONCE unlink composition.
///
/// # Safety
///
/// `node` must currently be linked and protected by the containing base lock.
#[inline(always)]
unsafe fn hlist_del_exact(node: *mut bindings::hlist_node) {
    // SAFETY: linked hlist node by caller contract.
    let next = unsafe { (*node).next };
    // SAFETY: linked hlist node by caller contract.
    let pprev = unsafe { (*node).pprev };
    // SAFETY: `pprev` names the predecessor link cell in a linked node.
    unsafe {
        core::ptr::write_volatile(pprev, next);
    }
    if !next.is_null() {
        // SAFETY: `next` is a linked node whose pprev cell is writable.
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).pprev), pprev);
        }
    }
}

/// Upstream `hlist_add_head()` exact WRITE_ONCE insertion composition.
///
/// # Safety
///
/// `node` and `head` are valid hlist storage protected by the base lock, and
/// `node` is not already linked.
#[inline(always)]
unsafe fn hlist_add_head_exact(node: *mut bindings::hlist_node, head: *mut bindings::hlist_head) {
    // SAFETY: valid head storage by caller contract.
    let first = unsafe { (*head).first };
    // SAFETY: valid node storage by caller contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*node).next), first);
    }
    if !first.is_null() {
        // SAFETY: `first` is a linked node whose pprev cell is writable.
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*first).pprev), core::ptr::addr_of_mut!((*node).next));
        }
    }
    // SAFETY: valid head/node storage by caller contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).first), node);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*node).pprev),
            core::ptr::addr_of_mut!((*head).first),
        );
    }
}

/// Upstream `hlist_move_list()` exact move-and-reparent composition.
///
/// # Safety
///
/// Both heads are valid and protected by the appropriate lock; `new` is the
/// destination collection head owned by the caller.
#[inline(always)]
unsafe fn hlist_move_list_exact(old: *mut bindings::hlist_head, new: *mut bindings::hlist_head) {
    // SAFETY: valid list heads by caller contract.  These are the plain C
    // stores in hlist_move_list, not READ_ONCE/WRITE_ONCE pair sites.
    unsafe {
        (*new).first = (*old).first;
        if !(*new).first.is_null() {
            (*(*new).first).pprev = core::ptr::addr_of_mut!((*new).first);
        }
        (*old).first = core::ptr::null_mut();
    }
}

/// Upstream `hlist_is_singular_node()`.
///
/// # Safety
///
/// `node` and `head` are valid protected hlist storage.
#[inline(always)]
unsafe fn hlist_is_singular_node_exact(
    node: *mut bindings::hlist_node,
    head: *mut bindings::hlist_head,
) -> bool {
    // SAFETY: valid linked node/head storage by caller contract.
    unsafe { (*node).next.is_null() && (*node).pprev == core::ptr::addr_of_mut!((*head).first) }
}

/// Mutable base pointer to the first wheel bucket head, without a Rust bounds
/// check.  Valid indices are wheel-construction invariants exactly like C.
#[inline(always)]
fn timer_base_vectors(base: *mut TimerBase) -> *mut bindings::hlist_head {
    // SAFETY: pointer derivation only; TimerBase layout asserts put vectors at
    // byte 0x70 and all wheel indices are less than 576 by construction.
    unsafe { core::ptr::addr_of_mut!((*base).vectors).cast::<bindings::hlist_head>() }
}

/// Mutable pointer to the first pending-bitmap word.
#[inline(always)]
fn timer_base_pending_map(base: *mut TimerBase) -> *mut c_ulong {
    // SAFETY: pointer derivation only; layout assertion fixes the nine-word
    // bitmap at byte 0x28.
    unsafe { core::ptr::addr_of_mut!((*base).pending_map).cast::<c_ulong>() }
}

/// Upstream `round_jiffies_common()` exact state machine.
///
/// # Safety
///
/// This is a pure arithmetic helper; unsafe is used only because it is an
/// exact internal ABI function shared with the port's callers.
#[inline(never)]
#[export_name = "round_jiffies_common"]
unsafe extern "C" fn round_jiffies_common_impl(
    mut j: c_ulong,
    cpu: c_int,
    force_up: bool,
) -> c_ulong {
    let original = j;
    // C computes the multiplication in signed int then sign-extends the skew
    // into the unsigned-long addition.  CPU numbers are nonnegative here, but
    // the explicit machine-domain conversion preserves the exact composition.
    let skew = (cpu.wrapping_mul(3) as i64) as c_ulong;
    j = j.wrapping_add(skew);

    let rem = j % HZ;
    if rem < HZ / 4 && !force_up {
        j = j.wrapping_sub(rem);
    } else {
        j = j.wrapping_sub(rem).wrapping_add(HZ);
    }

    j = j.wrapping_sub(skew);
    if time_before(jiffies_read(), j) {
        j
    } else {
        original
    }
}

/// Round a relative timeout to a whole second on `cpu`.
///
/// # Safety
///
/// Upstream C ABI contract; pure arithmetic plus volatile jiffies reads.
#[export]
pub(crate) unsafe extern "C" fn __round_jiffies_relative(j: c_ulong, cpu: c_int) -> c_ulong {
    let j0 = jiffies_read();
    // SAFETY: exact internal helper contract; arithmetic wraps like C.
    unsafe { round_jiffies_common_impl(j.wrapping_add(j0), cpu, false) }.wrapping_sub(j0)
}

/// Round an absolute jiffy timeout to a whole second on this CPU.
///
/// # Safety
///
/// Upstream C ABI contract; pure arithmetic plus volatile jiffies reads.
#[export]
pub(crate) unsafe extern "C" fn round_jiffies(j: c_ulong) -> c_ulong {
    // SAFETY: exact internal helper contract.
    unsafe { round_jiffies_common_impl(j, raw_smp_processor_id_exact(), false) }
}

/// Round a relative timeout to a whole second on this CPU.
///
/// # Safety
///
/// Upstream C ABI contract; pure arithmetic plus volatile jiffies reads.
#[export]
pub(crate) unsafe extern "C" fn round_jiffies_relative(j: c_ulong) -> c_ulong {
    // SAFETY: exported ABI forwarding composition exactly like upstream.
    unsafe { __round_jiffies_relative(j, raw_smp_processor_id_exact()) }
}

/// Round a relative timeout upward to a whole second on `cpu`.
///
/// # Safety
///
/// Upstream C ABI contract; pure arithmetic plus volatile jiffies reads.
#[export]
pub(crate) unsafe extern "C" fn __round_jiffies_up_relative(j: c_ulong, cpu: c_int) -> c_ulong {
    let j0 = jiffies_read();
    // SAFETY: exact internal helper contract; arithmetic wraps like C.
    unsafe { round_jiffies_common_impl(j.wrapping_add(j0), cpu, true) }.wrapping_sub(j0)
}

/// Round an absolute jiffy timeout upward to a whole second on this CPU.
///
/// # Safety
///
/// Upstream C ABI contract; pure arithmetic plus volatile jiffies reads.
#[export]
pub(crate) unsafe extern "C" fn round_jiffies_up(j: c_ulong) -> c_ulong {
    // SAFETY: exact internal helper contract.
    unsafe { round_jiffies_common_impl(j, raw_smp_processor_id_exact(), true) }
}

/// Round a relative timeout upward to a whole second on this CPU.
///
/// # Safety
///
/// Upstream C ABI contract; pure arithmetic plus volatile jiffies reads.
#[export]
pub(crate) unsafe extern "C" fn round_jiffies_up_relative(j: c_ulong) -> c_ulong {
    // SAFETY: exported ABI forwarding composition exactly like upstream.
    unsafe { __round_jiffies_up_relative(j, raw_smp_processor_id_exact()) }
}

/// Calculate one level bucket and bucket expiry.
///
/// # Safety
///
/// `bucket_expiry` must be valid writable storage.
#[inline(always)]
unsafe fn calc_index(expires: c_ulong, lvl: u32, bucket_expiry: *mut c_ulong) -> c_uint {
    let shift = lvl.wrapping_mul(LVL_CLK_SHIFT);
    let rounded = expires.wrapping_shr(shift).wrapping_add(1);
    // SAFETY: caller supplies valid output storage.  This is the plain C
    // scalar store, not an atomically ordered publication.
    unsafe {
        *bucket_expiry = rounded.wrapping_shl(shift);
    }
    (lvl as c_ulong)
        .wrapping_mul(LVL_SIZE)
        .wrapping_add(rounded & LVL_MASK) as c_uint
}

/// Exact upstream `calc_wheel_index()` level-selection matrix.
///
/// # Safety
///
/// `bucket_expiry` must be valid writable storage.
#[inline(never)]
#[export_name = "calc_wheel_index"]
unsafe extern "C" fn calc_wheel_index_impl(
    mut expires: c_ulong,
    clk: c_ulong,
    bucket_expiry: *mut c_ulong,
) -> c_uint {
    let delta = expires.wrapping_sub(clk);
    let idx;

    if delta < lvl_start(1) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 0, bucket_expiry) };
    } else if delta < lvl_start(2) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 1, bucket_expiry) };
    } else if delta < lvl_start(3) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 2, bucket_expiry) };
    } else if delta < lvl_start(4) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 3, bucket_expiry) };
    } else if delta < lvl_start(5) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 4, bucket_expiry) };
    } else if delta < lvl_start(6) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 5, bucket_expiry) };
    } else if delta < lvl_start(7) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 6, bucket_expiry) };
    } else if delta < lvl_start(8) {
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, 7, bucket_expiry) };
    } else if (delta as i64) < 0 {
        idx = (clk & LVL_MASK) as c_uint;
        // SAFETY: output pointer contract of this internal ABI helper.
        unsafe {
            *bucket_expiry = clk;
        }
    } else {
        if delta >= WHEEL_TIMEOUT_CUTOFF {
            expires = clk.wrapping_add(WHEEL_TIMEOUT_MAX);
        }
        // SAFETY: output pointer contract of this internal ABI helper.
        idx = unsafe { calc_index(expires, LVL_DEPTH - 1, bucket_expiry) };
    }
    idx
}

/// `LVL_START(n)` exactly as upstream.
#[inline(always)]
const fn lvl_start(n: u32) -> c_ulong {
    (LVL_SIZE - 1) << ((n - 1) * LVL_CLK_SHIFT)
}

/// Exact upstream `forward_timer_base()` wrapper reading current jiffies.
///
/// # Safety
///
/// `base` must be a valid timer base protected by its lock.
#[inline(never)]
#[export_name = "forward_timer_base"]
unsafe extern "C" fn forward_timer_base_impl(base: *mut TimerBase) {
    let basej = jiffies_read();

    // SAFETY: valid base storage by caller contract.
    unsafe {
        if time_before_eq(basej, (*base).clk) {
            return;
        }

        if time_after((*base).next_expiry, basej) {
            (*base).clk = basej;
        } else {
            if time_before((*base).next_expiry, (*base).clk) {
                return;
            }
            (*base).clk = (*base).next_expiry;
        }
    }
}

/// Exact upstream migration-aware timer-base locking loop.
///
/// # Safety
///
/// `timer` must be valid initialized timer storage and `flags` valid output
/// storage.  The caller consumes the returned base while it remains locked.
#[inline(never)]
#[export_name = "lock_timer_base"]
unsafe extern "C" fn lock_timer_base_impl(
    timer: *mut bindings::timer_list,
    flags: *mut c_ulong,
) -> *mut TimerBase {
    loop {
        // SAFETY: valid timer storage by caller contract.
        let tf = unsafe { timer_flags_read_once(timer) };
        if tf & TIMER_MIGRATING == 0 {
            // SAFETY: timer CPU bits were initialized by timer_init_key or a
            // serialized migration write, as in upstream.
            let base = unsafe { get_timer_base(tf) };
            // SAFETY: valid base lock storage; the extern is Linux's real lock.
            let irqflags = unsafe { bindings::_raw_spin_lock_irqsave(base_lock(base)) };
            // SAFETY: caller supplies valid flags output storage.
            unsafe {
                *flags = irqflags;
            }
            // SAFETY: valid timer storage; upstream's post-lock plain re-read.
            if unsafe { (*timer).flags } == tf {
                return base;
            }
            // SAFETY: unlocks the same base lock with the irq state returned
            // by the matching lock primitive.
            unsafe {
                bindings::_raw_spin_unlock_irqrestore(base_lock(base), irqflags);
            }
        }
        cpu_relax_exact();
    }
}

/// Upstream internal `debug/timer trace deactivate` plus exact hlist detach.
///
/// # Safety
///
/// `timer` must be linked in a wheel bucket protected by the base lock.
#[inline(always)]
unsafe fn detach_timer(timer: *mut bindings::timer_list, clear_pending: bool) {
    // SAFETY: valid linked entry by caller contract.
    let entry = unsafe { core::ptr::addr_of_mut!((*timer).entry) };
    // SAFETY: linked node protected by base lock.
    unsafe {
        hlist_del_exact(entry);
    }
    if clear_pending {
        // SAFETY: valid node storage; upstream plain scalar store.
        unsafe {
            (*entry).pprev = core::ptr::null_mut();
        }
    }
    // SAFETY: valid node storage; poison value is upstream LIST_POISON2.
    unsafe {
        (*entry).next = LIST_POISON2_VALUE as *mut bindings::hlist_node;
    }
}

/// Exact upstream `detach_if_pending()` pending/singular discrimination.
///
/// # Safety
///
/// `timer`/`base` must obey the upstream lock and lifetime contract.
#[inline(never)]
#[export_name = "detach_if_pending"]
unsafe extern "C" fn detach_if_pending_impl(
    timer: *mut bindings::timer_list,
    base: *mut TimerBase,
    clear_pending: bool,
) -> c_int {
    // SAFETY: valid timer storage by caller contract.
    let idx = unsafe { timer_get_idx(timer) };

    // SAFETY: valid initialized timer by caller contract.
    if unsafe { !timer_pending(timer) } {
        return 0;
    }

    // SAFETY: the stored index is a wheel invariant; vector arithmetic is C
    // pointer arithmetic with no panic-generating bounds check.
    let vector = unsafe { timer_base_vectors(base).add(idx as usize) };
    // SAFETY: valid node/head under the base lock.
    if unsafe { hlist_is_singular_node_exact(core::ptr::addr_of_mut!((*timer).entry), vector) } {
        // SAFETY: locked pending bitmap storage; deliberately non-LOCKed bitop.
        unsafe {
            bit_test_and_clear_nonatomic(idx, timer_base_pending_map(base));
        }
        // SAFETY: valid base storage.
        unsafe {
            (*base).next_expiry_recalc = true;
        }
    }

    // SAFETY: linked timer under the base lock.
    unsafe {
        detach_timer(timer, clear_pending);
    }
    1
}

/// Exact upstream `enqueue_timer()` bucket insertion and next-expiry update.
///
/// # Safety
///
/// `base` is locked, `timer` is unlinked initialized timer storage, and `idx`
/// was calculated for this base clock.
#[inline(never)]
#[export_name = "enqueue_timer"]
unsafe extern "C" fn enqueue_timer_impl(
    base: *mut TimerBase,
    timer: *mut bindings::timer_list,
    idx: c_uint,
    bucket_expiry: c_ulong,
) {
    // SAFETY: valid wheel invariant index, no Rust bounds panic edge.
    let head = unsafe { timer_base_vectors(base).add(idx as usize) };
    // SAFETY: valid unlinked timer entry and bucket head under base lock.
    unsafe {
        hlist_add_head_exact(core::ptr::addr_of_mut!((*timer).entry), head);
        bit_set_nonatomic(idx, timer_base_pending_map(base));
        timer_set_idx(timer, idx);
    }

    // With CONFIG_NO_HZ_COMMON inactive trigger_dyntick_cpu() is a constant
    // no-op and timer tracing/debug activation compile out, exactly upstream.
    // SAFETY: valid base next-expiry storage under its lock.
    unsafe {
        if time_before(bucket_expiry, (*base).next_expiry) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*base).next_expiry), bucket_expiry);
            (*base).timers_pending = true;
            (*base).next_expiry_recalc = false;
        }
    }
}

/// Exact upstream `internal_add_timer()` composition.
///
/// # Safety
///
/// Same locked-base and initialized-timer contract as `enqueue_timer`.
#[inline(never)]
#[export_name = "internal_add_timer"]
unsafe extern "C" fn internal_add_timer_impl(base: *mut TimerBase, timer: *mut bindings::timer_list) {
    let mut bucket_expiry = 0;
    // SAFETY: valid timer/base storage; output points at local storage.
    let idx = unsafe {
        calc_wheel_index_impl((*timer).expires, (*base).clk, core::ptr::addr_of_mut!(bucket_expiry))
    };
    // SAFETY: exact wheel insertion contract.
    unsafe {
        enqueue_timer_impl(base, timer, idx, bucket_expiry);
    }
}

/// Initialize a timer object exactly as active-config `do_init_timer()`.
///
/// # Safety
///
/// `timer` must be valid writable timer storage.
#[inline(always)]
unsafe fn do_init_timer(
    timer: *mut bindings::timer_list,
    func: Option<unsafe extern "C" fn(*mut bindings::timer_list)>,
    flags: c_uint,
) {
    let mut filtered = flags;
    if filtered & !TIMER_INIT_FLAGS != 0 {
        filtered &= TIMER_INIT_FLAGS;
    }
    // SAFETY: valid timer storage by caller contract.  lockdep_init_map is
    // compile-time absent; entry.next intentionally is not initialized here.
    unsafe {
        (*timer).entry.pprev = core::ptr::null_mut();
        (*timer).function = func;
        (*timer).flags = filtered | raw_smp_processor_id_exact() as u32;
    }
}

/// Initialize a timer before any other timer API use.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is valid storage; `func` is callable with
/// that pointer at expiry.  `name` and `key` are unused because lockdep is
/// compile-time inactive, exactly like the oracle.
#[export]
pub(crate) unsafe extern "C" fn timer_init_key(
    timer: *mut bindings::timer_list,
    func: Option<unsafe extern "C" fn(*mut bindings::timer_list)>,
    flags: c_uint,
    _name: *const c_char,
    _key: *mut bindings::lock_class_key,
) {
    // SAFETY: caller supplies valid timer storage.
    unsafe {
        do_init_timer(timer, func, flags);
    }
}

/// Exact upstream `__mod_timer()` core, including same-bucket, reduce,
/// pending-only, shutdown, migration, and clock-forwarding semantics.
///
/// # Safety
///
/// `timer` must be initialized valid timer storage.  `expires` is an absolute
/// circular jiffies value and `options` is the upstream bitmask.
#[inline(never)]
#[export_name = "__mod_timer"]
unsafe extern "C" fn mod_timer_core_impl(
    timer: *mut bindings::timer_list,
    expires: c_ulong,
    options: c_uint,
) -> c_int {
    let mut clk = 0;
    let mut flags = 0;
    let mut bucket_expiry = 0;
    let mut idx = u32::MAX;
    let mut ret = 0;
    let base;

    // SAFETY: valid initialized timer by caller contract.
    if options & MOD_TIMER_NOTPENDING == 0 && unsafe { timer_pending(timer) } {
        // SAFETY: valid scalar fields by caller contract.
        let diff = unsafe { (*timer).expires }.wrapping_sub(expires) as i64;
        if diff == 0 {
            return 1;
        }
        if options & MOD_TIMER_REDUCE != 0 && diff <= 0 {
            return 1;
        }

        // SAFETY: upstream lock contract; flags points at live local storage.
        let locked = unsafe { lock_timer_base_impl(timer, core::ptr::addr_of_mut!(flags)) };
        base = locked;
        // SAFETY: valid timer storage under base lock.
        if unsafe { (*timer).function.is_none() } {
            // SAFETY: unlocks the base returned by the matching lock call.
            unsafe {
                bindings::_raw_spin_unlock_irqrestore(base_lock(base), flags);
            }
            return ret;
        }

        // SAFETY: locked valid base.
        unsafe {
            forward_timer_base_impl(base);
        }

        // SAFETY: valid timer storage under base lock.
        if unsafe { timer_pending(timer) }
            && options & MOD_TIMER_REDUCE != 0
            // SAFETY: valid expiry field under the same lock.
            && time_before_eq(unsafe { (*timer).expires }, expires)
        {
            ret = 1;
            // SAFETY: unlocks the matching base.
            unsafe {
                bindings::_raw_spin_unlock_irqrestore(base_lock(base), flags);
            }
            return ret;
        }

        // SAFETY: valid base storage.
        clk = unsafe { (*base).clk };
        // SAFETY: local bucket output storage.
        idx = unsafe { calc_wheel_index_impl(expires, clk, core::ptr::addr_of_mut!(bucket_expiry)) };

        // SAFETY: valid timer flags under base lock.
        if idx == unsafe { timer_get_idx(timer) } {
            if options & MOD_TIMER_REDUCE == 0 {
                // SAFETY: valid expiry field under base lock.
                unsafe {
                    (*timer).expires = expires;
                }
            // SAFETY: valid expiry field under base lock.
            } else if time_after(unsafe { (*timer).expires }, expires) {
                // SAFETY: valid expiry field under base lock.
                unsafe {
                    (*timer).expires = expires;
                }
            }
            ret = 1;
            // SAFETY: unlocks the matching base.
            unsafe {
                bindings::_raw_spin_unlock_irqrestore(base_lock(base), flags);
            }
            return ret;
        }
    } else {
        // SAFETY: upstream lock contract; flags points at live local storage.
        let locked = unsafe { lock_timer_base_impl(timer, core::ptr::addr_of_mut!(flags)) };
        base = locked;
        // SAFETY: valid timer storage under base lock.
        if unsafe { (*timer).function.is_none() } {
            // SAFETY: unlocks the matching base.
            unsafe {
                bindings::_raw_spin_unlock_irqrestore(base_lock(base), flags);
            }
            return ret;
        }
        // SAFETY: locked valid base.
        unsafe {
            forward_timer_base_impl(base);
        }
    }

    // SAFETY: valid locked timer/base pair.
    ret = unsafe { detach_if_pending_impl(timer, base, false) };
    if ret == 0 && options & MOD_TIMER_PENDING_ONLY != 0 {
        // SAFETY: unlocks the matching base.
        unsafe {
            bindings::_raw_spin_unlock_irqrestore(base_lock(base), flags);
        }
        return ret;
    }

    let new_base = timer_base_this_cpu();
    let mut effective_base = base;
    if effective_base != new_base {
        // SAFETY: valid base/timer fields under the old base lock.  A running
        // timer remains on the old base to preserve delete-sync detection.
        if unsafe { (*base).running_timer != timer } {
            // SAFETY: valid timer flags under old base lock.
            unsafe {
                (*timer).flags |= TIMER_MIGRATING;
                bindings::_raw_spin_unlock(base_lock(base));
                bindings::_raw_spin_lock(base_lock(new_base));
                let cpu = (*new_base).cpu;
                timer_flags_write_once(timer, ((*timer).flags & !TIMER_BASEMASK) | cpu);
                forward_timer_base_impl(new_base);
            }
            effective_base = new_base;
        }
    }

    // debug_timer_activate() is compile-time inactive in this configuration.
    // SAFETY: valid timer expiry field under the effective base lock.
    unsafe {
        (*timer).expires = expires;
    }
    if idx != u32::MAX && clk == unsafe { (*effective_base).clk } {
        // SAFETY: exact precomputed wheel insertion contract.
        unsafe {
            enqueue_timer_impl(effective_base, timer, idx, bucket_expiry);
        }
    } else {
        // SAFETY: exact wheel insertion contract.
        unsafe {
            internal_add_timer_impl(effective_base, timer);
        }
    }

    // SAFETY: unlocks whichever base the upstream migration state machine
    // selected, using the irq flags from lock_timer_base exactly like C.
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(base_lock(effective_base), flags);
    }
    ret
}

/// Modify only a pending timer.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn mod_timer_pending(
    timer: *mut bindings::timer_list,
    expires: c_ulong,
) -> c_int {
    // SAFETY: forwards to the exact upstream core.
    unsafe { mod_timer_core_impl(timer, expires, MOD_TIMER_PENDING_ONLY) }
}

/// Modify or start a timer.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn mod_timer(timer: *mut bindings::timer_list, expires: c_ulong) -> c_int {
    // SAFETY: forwards to the exact upstream core.
    unsafe { mod_timer_core_impl(timer, expires, 0) }
}

/// Reduce a timer timeout when the new expiry is earlier.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn timer_reduce(timer: *mut bindings::timer_list, expires: c_ulong) -> c_int {
    // SAFETY: forwards to the exact upstream core.
    unsafe { mod_timer_core_impl(timer, expires, MOD_TIMER_REDUCE) }
}

/// Start an inactive timer at its existing expiry.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn add_timer(timer: *mut bindings::timer_list) {
    // SAFETY: valid initialized timer by caller contract.
    if unsafe { timer_pending(timer) } {
        return;
    }
    // SAFETY: expiry field valid by caller contract.
    let expires = unsafe { (*timer).expires };
    // SAFETY: forwards to the exact upstream core.
    unsafe {
        mod_timer_core_impl(timer, expires, MOD_TIMER_NOTPENDING);
    }
}

/// Start an inactive timer pinned to the local CPU.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn add_timer_local(timer: *mut bindings::timer_list) {
    // SAFETY: valid initialized timer by caller contract.
    if unsafe { timer_pending(timer) } {
        return;
    }
    // SAFETY: valid flags/expiry fields by caller contract.
    unsafe {
        (*timer).flags |= TIMER_PINNED;
    }
    let expires = unsafe { (*timer).expires };
    // SAFETY: forwards to the exact upstream core.
    unsafe {
        mod_timer_core_impl(timer, expires, MOD_TIMER_NOTPENDING);
    }
}

/// Start an inactive timer with the pinned flag clear.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn add_timer_global(timer: *mut bindings::timer_list) {
    // SAFETY: valid initialized timer by caller contract.
    if unsafe { timer_pending(timer) } {
        return;
    }
    // SAFETY: valid flags/expiry fields by caller contract.
    unsafe {
        (*timer).flags &= !TIMER_PINNED;
    }
    let expires = unsafe { (*timer).expires };
    // SAFETY: forwards to the exact upstream core.
    unsafe {
        mod_timer_core_impl(timer, expires, MOD_TIMER_NOTPENDING);
    }
}

/// Start an inactive timer pinned to a specific CPU.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage and `cpu`
/// names a CPU accepted by the caller/platform contract.
#[export]
pub(crate) unsafe extern "C" fn add_timer_on(timer: *mut bindings::timer_list, cpu: c_int) {
    let mut flags = 0;
    // SAFETY: valid initialized timer by caller contract.
    if unsafe { timer_pending(timer) } {
        return;
    }

    // SAFETY: valid flags field; pinned composition precedes base selection.
    unsafe {
        (*timer).flags |= TIMER_PINNED;
    }
    // SAFETY: upstream passes the explicit CPU directly in active single-base
    // composition.  The u32 widening reproduces x86's zero-extended index use.
    let new_base = unsafe { timer_base_for_cpu(cpu as u32) };

    // SAFETY: upstream lock contract; local flags output is live.
    let old_base = unsafe { lock_timer_base_impl(timer, core::ptr::addr_of_mut!(flags)) };
    let mut effective_base = old_base;
    // SAFETY: valid shutdown-discrimination field under the lock.
    if unsafe { (*timer).function.is_some() } {
        if old_base != new_base {
            // SAFETY: exact migration sequence: mark migrating, drop old lock,
            // acquire new lock, then replace base bits and clear MIGRATING.
            unsafe {
                (*timer).flags |= TIMER_MIGRATING;
                bindings::_raw_spin_unlock(base_lock(old_base));
                bindings::_raw_spin_lock(base_lock(new_base));
                timer_flags_write_once(timer, ((*timer).flags & !TIMER_BASEMASK) | cpu as u32);
            }
            effective_base = new_base;
        }
        // SAFETY: effective base is locked.
        unsafe {
            forward_timer_base_impl(effective_base);
            internal_add_timer_impl(effective_base, timer);
        }
    }
    // SAFETY: unlocks the effective locked base with saved irq flags.
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(base_lock(effective_base), flags);
    }
}

/// Upstream internal deletion implementation.
///
/// # Safety
///
/// `timer` must be initialized valid timer storage.
#[inline(always)]
unsafe fn timer_delete_impl(timer: *mut bindings::timer_list, shutdown: bool) -> c_int {
    let mut ret = 0;
    // SAFETY: valid initialized timer by caller contract.
    if unsafe { timer_pending(timer) } || shutdown {
        let mut flags = 0;
        // SAFETY: upstream lock contract; local flags output is live.
        let base = unsafe { lock_timer_base_impl(timer, core::ptr::addr_of_mut!(flags)) };
        // SAFETY: valid locked timer/base pair.
        ret = unsafe { detach_if_pending_impl(timer, base, true) };
        if shutdown {
            // SAFETY: shutdown publication is exactly upstream's NULL under
            // the base lock, preventing later rearm before expiry requeue.
            unsafe {
                (*timer).function = None;
            }
        }
        // SAFETY: unlocks the matching base.
        unsafe {
            bindings::_raw_spin_unlock_irqrestore(base_lock(base), flags);
        }
    }
    ret
}

/// Deactivate a timer without waiting for a running callback.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn timer_delete(timer: *mut bindings::timer_list) -> c_int {
    // SAFETY: exact internal deletion composition.
    unsafe { timer_delete_impl(timer, false) }
}

/// Deactivate a timer and prevent subsequent rearming.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn timer_shutdown(timer: *mut bindings::timer_list) -> c_int {
    // SAFETY: exact internal deletion composition.
    unsafe { timer_delete_impl(timer, true) }
}

/// Exact upstream `__try_to_del_timer_sync()`.
///
/// # Safety
///
/// `timer` must be initialized valid timer storage.
#[inline(never)]
#[export_name = "__try_to_del_timer_sync"]
unsafe extern "C" fn try_to_del_timer_sync_impl(
    timer: *mut bindings::timer_list,
    shutdown: bool,
) -> c_int {
    let mut flags = 0;
    // SAFETY: upstream lock contract; local flags output is live.
    let base = unsafe { lock_timer_base_impl(timer, core::ptr::addr_of_mut!(flags)) };
    let mut ret = -1;

    // SAFETY: valid base running-timer field under lock.
    if unsafe { (*base).running_timer != timer } {
        // SAFETY: valid locked timer/base pair.
        ret = unsafe { detach_if_pending_impl(timer, base, true) };
        if shutdown {
            // SAFETY: same shutdown-under-lock publication as upstream.
            unsafe {
                (*timer).function = None;
            }
        }
    }

    // SAFETY: unlocks the matching base.
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(base_lock(base), flags);
    }
    ret
}

/// Try to delete a timer and report whether its callback is running.
///
/// # Safety
///
/// Upstream ABI contract: `timer` is initialized valid timer storage.
#[export]
pub(crate) unsafe extern "C" fn timer_delete_sync_try(timer: *mut bindings::timer_list) -> c_int {
    // SAFETY: exact internal sync-deletion composition.
    unsafe { try_to_del_timer_sync_impl(timer, false) }
}

/// Upstream internal synchronous deletion loop.
///
/// # Safety
///
/// `timer` must be initialized valid timer storage obeying the upstream
/// no-deadlock synchronization rules.
#[inline(always)]
unsafe fn timer_delete_sync_impl(timer: *mut bindings::timer_list, shutdown: bool) -> c_int {
    loop {
        // SAFETY: exact internal sync-deletion composition.
        let ret = unsafe { try_to_del_timer_sync_impl(timer, shutdown) };
        if ret >= 0 {
            return ret;
        }
        // del_timer_wait_running() is empty with PREEMPT_RT inactive.
        cpu_relax_exact();
    }
}

/// Delete a timer and wait for any running callback to finish.
///
/// # Safety
///
/// Upstream ABI contract and synchronization rules: no held lock may prevent
/// completion of the timer callback; non-irqsafe timers are not deleted from
/// hardirq context.
#[export]
pub(crate) unsafe extern "C" fn timer_delete_sync(timer: *mut bindings::timer_list) -> c_int {
    // SAFETY: exact internal sync-deletion loop.
    unsafe { timer_delete_sync_impl(timer, false) }
}

/// Shut down a timer and wait for any running callback to finish.
///
/// # Safety
///
/// Upstream ABI contract and synchronization rules identical to
/// `timer_delete_sync`; after return the timer cannot be rearmed.
#[export]
pub(crate) unsafe extern "C" fn timer_shutdown_sync(timer: *mut bindings::timer_list) -> c_int {
    // SAFETY: exact internal sync-deletion loop.
    unsafe { timer_delete_sync_impl(timer, true) }
}

/// Upstream x86 `preempt_count_set()` exact per-CPU cmpxchg restoration.
///
/// # Safety
///
/// Must execute on the CPU whose preempt count is being restored, with the
/// upstream callback contract that makes restoration the correct recovery.
#[inline(always)]
unsafe fn preempt_count_set_exact(pc: c_ulong) {
    let mut old = preempt_count_qword();
    loop {
        let new = (old & PREEMPT_NEED_RESCHED) | (pc & !PREEMPT_NEED_RESCHED);
        let observed: c_ulong;
        // SAFETY: `%gs:__preempt_count` is the current CPU's aligned preempt
        // count.  This is deliberately the non-LOCKed CPU-local cmpxchg form
        // used by x86 upstream, not a LOCKed atomic or fence strengthening.
        unsafe {
            core::arch::asm!(
                "cmpxchgq {new}, %gs:__preempt_count(%rip)",
                inout("rax") old => observed,
                new = in(reg) new,
                options(att_syntax, nostack),
            );
        }
        if observed == old {
            break;
        }
        old = observed;
    }
}

/// Upstream `call_timer_fn()` callback wrapper.
///
/// # Safety
///
/// `timer` is valid for the callback contract and `f` was the callback pointer
/// read under the base lock.  `_baseclk` is retained for upstream trace-composition
/// fidelity; tracing is compile-time inactive here.
#[inline(always)]
unsafe fn call_timer_fn_exact(
    timer: *mut bindings::timer_list,
    f: unsafe extern "C" fn(*mut bindings::timer_list),
    _baseclk: c_ulong,
) {
    let count = preempt_count_exact();
    // SAFETY: upstream timer callback ABI.  The callback pointer was copied
    // before dropping the base lock exactly as in the C implementation.
    unsafe {
        f(timer);
    }
    if count != preempt_count_exact() {
        // WARN_ONCE diagnostics are compile-time absent, but the recovery
        // preempt-count restoration remains live upstream logic.
        // SAFETY: restoration uses the signed-to-unsigned machine conversion
        // of the original int count exactly like upstream preempt_count_set.
        unsafe {
            preempt_count_set_exact(count as i64 as c_ulong);
        }
    }
}

/// Expire one collected bucket list exactly as upstream `expire_timers()`.
///
/// # Safety
///
/// `base` is locked and `head` is a detached collection head owned by the
/// expiry engine.
#[inline(always)]
unsafe fn expire_timers_exact(base: *mut TimerBase, head: *mut bindings::hlist_head) {
    // base->clk was incremented immediately before expiry; upstream uses the
    // old value only for inactive trace metadata.  Preserve the arithmetic.
    let baseclk = unsafe { (*base).clk }.wrapping_sub(1);

    // SAFETY: valid collection head owned by caller.
    while unsafe { !hlist_empty(head) } {
        // timer_list.entry is at offset zero, so container_of is identity.
        // SAFETY: non-empty head implies a linked timer node.
        let timer = unsafe { (*head).first.cast::<bindings::timer_list>() };

        // SAFETY: valid base/timer storage protected by base lock.
        unsafe {
            (*base).running_timer = timer;
            detach_timer(timer, true);
        }

        // SAFETY: valid timer function field after detach under the lock.
        let f = unsafe { (*timer).function };
        let Some(f) = f else {
            // Should never happen upstream; diagnostics compile out but the
            // running-pointer recovery branch remains exact active behavior.
            // SAFETY: valid base storage.
            unsafe {
                (*base).running_timer = core::ptr::null_mut();
            }
            continue;
        };

        // SAFETY: valid timer flags field.
        if unsafe { (*timer).flags } & TIMER_IRQSAFE != 0 {
            // SAFETY: exact irqsafe callback lock handoff: IRQ state remains
            // disabled across the callback because only raw unlock/lock is used.
            unsafe {
                bindings::_raw_spin_unlock(base_lock(base));
                call_timer_fn_exact(timer, f, baseclk);
                bindings::_raw_spin_lock(base_lock(base));
                (*base).running_timer = core::ptr::null_mut();
            }
        } else {
            // SAFETY: exact non-irqsafe callback lock handoff: unlock_irq and
            // lock_irq are the upstream interrupt-state composition.
            unsafe {
                bindings::_raw_spin_unlock_irq(base_lock(base));
                call_timer_fn_exact(timer, f, baseclk);
                bindings::_raw_spin_lock_irq(base_lock(base));
                (*base).running_timer = core::ptr::null_mut();
            }
            // timer_sync_wait_running() is compile-time empty without RT.
        }
    }
}

/// Collect expired buckets across levels exactly as upstream.
///
/// # Safety
///
/// `base` is locked and `heads` points to writable storage for LVL_DEPTH heads.
#[inline(always)]
unsafe fn collect_expired_timers_exact(
    base: *mut TimerBase,
    heads: *mut bindings::hlist_head,
) -> c_int {
    // SAFETY: valid base storage under lock.
    let mut clk = unsafe {
        (*base).clk = (*base).next_expiry;
        (*base).clk
    };
    let mut levels: c_int = 0;

    for i in 0..LVL_DEPTH {
        let idx = (clk & LVL_MASK)
            .wrapping_add((i as c_ulong).wrapping_mul(LVL_SIZE)) as u32;
        // SAFETY: locked pending bitmap and valid vector arithmetic.
        if unsafe { bit_test_and_clear_nonatomic(idx, timer_base_pending_map(base)) } {
            // SAFETY: idx is a wheel invariant below WHEEL_SIZE.
            let vec = unsafe { timer_base_vectors(base).add(idx as usize) };
            // SAFETY: heads has LVL_DEPTH writable elements and levels stays
            // below that because the loop depth is LVL_DEPTH.
            unsafe {
                hlist_move_list_exact(vec, heads.add(levels as usize));
            }
            levels = levels.wrapping_add(1);
        }
        if clk & LVL_CLK_MASK != 0 {
            break;
        }
        clk >>= LVL_CLK_SHIFT;
    }
    levels
}

/// Find the next pending bucket within one circular level.
///
/// # Safety
///
/// `base` is a valid locked timer base.
#[inline(always)]
unsafe fn next_pending_bucket_exact(base: *mut TimerBase, offset: c_uint, clk: c_uint) -> c_int {
    let start = offset.wrapping_add(clk) as c_ulong;
    let end = (offset as c_ulong).wrapping_add(LVL_SIZE);

    // SAFETY: pending_map points to the valid nine-word wheel bitmap.  The
    // end/start positions are upstream wheel invariants no greater than 576.
    let pos = unsafe { _find_next_bit(timer_base_pending_map(base).cast_const(), end, start) };
    if pos < end {
        return pos.wrapping_sub(start) as c_int;
    }

    // SAFETY: same valid bitmap contract.
    let pos = unsafe { _find_next_bit(timer_base_pending_map(base).cast_const(), start, offset as c_ulong) };
    if pos < start {
        pos.wrapping_add(LVL_SIZE).wrapping_sub(start) as c_int
    } else {
        -1
    }
}

/// Recalculate `base->next_expiry` exactly as upstream's multi-level scan.
///
/// # Safety
///
/// Caller must hold `base->lock`.
#[inline(always)]
unsafe fn timer_recalc_next_expiry_exact(base: *mut TimerBase) {
    // SAFETY: valid base clock fields under lock.
    let base_clk = unsafe { (*base).clk };
    let mut next = base_clk.wrapping_add(TIMER_NEXT_MAX_DELTA);
    let mut clk = base_clk;
    let mut offset = 0u32;

    for lvl in 0..LVL_DEPTH {
        // SAFETY: valid locked base.
        let pos = unsafe { next_pending_bucket_exact(base, offset, (clk & LVL_MASK) as u32) };
        let lvl_clk = clk & LVL_CLK_MASK;

        if pos >= 0 {
            let mut tmp = clk.wrapping_add(pos as c_ulong);
            tmp = tmp.wrapping_shl(lvl * LVL_CLK_SHIFT);
            if time_before(tmp, next) {
                next = tmp;
            }

            if pos as c_ulong <= (LVL_CLK_DIV.wrapping_sub(lvl_clk) & LVL_CLK_MASK) {
                break;
            }
        }

        let adj = if lvl_clk != 0 { 1 } else { 0 };
        clk >>= LVL_CLK_SHIFT;
        clk = clk.wrapping_add(adj);
        offset = offset.wrapping_add(LVL_SIZE as u32);
    }

    // SAFETY: valid base publication fields under lock.  next_expiry uses
    // WRITE_ONCE because lockless local tick readers pair with it upstream.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*base).next_expiry), next);
        (*base).next_expiry_recalc = false;
        (*base).timers_pending = next != (*base).clk.wrapping_add(TIMER_NEXT_MAX_DELTA);
    }
}

/// Run all expired timers on a locked base exactly as upstream.
///
/// # Safety
///
/// Caller must hold `base->lock` with upstream irq composition.
#[inline(always)]
unsafe fn run_timers_locked_exact(base: *mut TimerBase) {
    let mut heads = [HLIST_HEAD_ZERO; LVL_DEPTH as usize];

    // SAFETY: valid base running-timer field under lock.
    if unsafe { !(*base).running_timer.is_null() } {
        return;
    }

    // SAFETY: valid base fields under lock; jiffies is a volatile tick alias.
    while time_after_eq(jiffies_read(), unsafe { (*base).clk })
        && time_after_eq(jiffies_read(), unsafe { (*base).next_expiry })
    {
        // SAFETY: valid locked base and a nine-element local heads array.
        let mut levels = unsafe { collect_expired_timers_exact(base, heads.as_mut_ptr()) };
        // The no-diagnostics WARN_ON_ONCE empty-collection condition has no
        // externally visible side effect in this configuration.
        // SAFETY: valid base clk field under lock; wrapping is C arithmetic.
        unsafe {
            (*base).clk = (*base).clk.wrapping_add(1);
            timer_recalc_next_expiry_exact(base);
        }

        while levels != 0 {
            levels = levels.wrapping_sub(1);
            // SAFETY: levels is within the initialized prefix of the local
            // nine-head array, and expiry consumes heads in reverse order.
            unsafe {
                expire_timers_exact(base, heads.as_mut_ptr().add(levels as usize));
            }
        }
    }
}

/// Upstream `__run_timer_base()` lockless precheck plus irq lock handoff.
///
/// # Safety
///
/// `base` must be valid and callable in timer-softirq context.
#[inline(always)]
unsafe fn run_timer_base_exact(base: *mut TimerBase) {
    // SAFETY: valid base storage; volatile READ_ONCE pairs with remote
    // enqueue WRITE_ONCE publication documented in upstream comments.
    if time_before(jiffies_read(), unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*base).next_expiry))
    }) {
        return;
    }

    // timer_base_lock_expiry() is compile-time empty without PREEMPT_RT.
    // SAFETY: valid base lock; exact upstream irq lock/unlock composition.
    unsafe {
        bindings::_raw_spin_lock_irq(base_lock(base));
        run_timers_locked_exact(base);
        bindings::_raw_spin_unlock_irq(base_lock(base));
    }
}

/// Timer softirq entry for the single active base.
///
/// # Safety
///
/// Invoked by Linux softirq dispatch on the current CPU.
#[inline(never)]
#[export_name = "run_timer_softirq"]
unsafe extern "C" fn run_timer_softirq_impl() {
    // SAFETY: current-CPU base is valid after timers_init.
    unsafe {
        run_timer_base_exact(timer_base_this_cpu());
    }
}

/// Active-config `force_irqthreads()` plus timer-softirq raise composition.
#[inline(always)]
fn raise_timer_softirq_exact() {
    // SAFETY: static-key storage is valid for kernel lifetime.  With jump
    // labels disabled upstream tests the atomic count word for > 0.
    let forced = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(force_irqthreads_key)) } > 0;
    if forced {
        // SAFETY: upstream softirq-vector ABI.
        unsafe {
            raise_ktimers_thread(TIMER_SOFTIRQ as c_uint);
        }
    } else {
        // SAFETY: upstream softirq-vector ABI.
        unsafe {
            __raise_softirq_irqoff(TIMER_SOFTIRQ as c_uint);
        }
    }
}

/// Upstream `run_local_timers()` inlined composition.
///
/// # Safety
///
/// Called from the local timer interrupt with upstream context guarantees.
#[inline(always)]
unsafe fn run_local_timers_exact() {
    let base = timer_base_this_cpu();

    // SAFETY: upstream hrtimer tick composition precedes wheel inspection.
    unsafe {
        hrtimer_run_queues();
    }

    // With NR_BASES=1 and NO_HZ inactive, the loop is exactly one check of
    // BASE_LOCAL.  tmigr_requires_handle_remote() is compile-time absent.
    // SAFETY: valid current-CPU base next-expiry field; volatile lockless read
    // is upstream READ_ONCE because remote enqueue can publish under the lock.
    if time_after_eq(jiffies_read(), unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*base).next_expiry))
    }) {
        raise_timer_softirq_exact();
    }
}

/// Charge one timer tick to the current process and run local timer work.
///
/// # Safety
///
/// Upstream timer-interrupt ABI contract; called with interrupts disabled.
#[no_mangle]
pub(crate) unsafe extern "C" fn update_process_times(user_tick: c_int) {
    let current = current_exact();
    // SAFETY: current is the valid running task in timer interrupt context.
    unsafe {
        bindings::account_process_tick(current, user_tick);
        run_local_timers_exact();
        rcu_sched_clock_irq(user_tick);
    }

    if preempt_count_qword() as u32 & HARDIRQ_MASK != 0 {
        // SAFETY: upstream irq-work tick composition, invoked only in hardirq.
        unsafe {
            irq_work_tick();
        }
    }

    // POSIX timers are compile-time disabled.  This is a tail-call in the
    // oracle but the invocation ABI is identical.
    // SAFETY: upstream scheduler tick ABI.
    unsafe {
        sched_tick();
    }
}

/// Prepare a CPU's timer base during hotplug bring-up.
///
/// # Safety
///
/// Upstream CPU-hotplug ABI contract; `cpu` must be valid.
#[export]
pub(crate) unsafe extern "C" fn timers_prepare_cpu(cpu: c_uint) -> c_int {
    // SAFETY: upstream hotplug API supplies a valid CPU.
    let base = unsafe { timer_base_for_cpu(cpu) };
    let now = jiffies_read();
    // SAFETY: valid per-CPU base storage during hotplug serialization.
    unsafe {
        (*base).clk = now;
        (*base).next_expiry = now.wrapping_add(TIMER_NEXT_MAX_DELTA);
        (*base).next_expiry_recalc = false;
        (*base).timers_pending = false;
        (*base).is_idle = false;
    }
    0
}

/// Move one collected bucket list during CPU-dead migration.
///
/// # Safety
///
/// Both old and new base locks are held by the hotplug-serialized caller.
#[inline(always)]
unsafe fn migrate_timer_list_exact(new_base: *mut TimerBase, head: *mut bindings::hlist_head) {
    // SAFETY: valid new base CPU field initialized at boot/hotplug.
    let cpu = unsafe { (*new_base).cpu };

    // SAFETY: valid source bucket under both locks.
    while unsafe { !hlist_empty(head) } {
        // entry is at offset zero, so container_of is identity.
        // SAFETY: non-empty source head implies a valid linked timer.
        let timer = unsafe { (*head).first.cast::<bindings::timer_list>() };
        // SAFETY: exact migration detach leaves pprev intact for reinsertion;
        // internal_add_timer's hlist insertion overwrites it.
        unsafe {
            detach_timer(timer, false);
            (*timer).flags = ((*timer).flags & !TIMER_BASEMASK) | cpu;
            internal_add_timer_impl(new_base, timer);
        }
    }
}

/// Migrate all timers away from a dead CPU.
///
/// # Safety
///
/// Upstream CPU-hotplug ABI contract; globally serialized hotplug context and
/// valid `cpu` are required.
#[export]
pub(crate) unsafe extern "C" fn timers_dead_cpu(cpu: c_uint) -> c_int {
    // SAFETY: upstream hotplug API supplies a valid dead CPU.
    let old_base = unsafe { timer_base_for_cpu(cpu) };

    // get_cpu_ptr() composition: current-CPU preempt disable followed by the
    // this-cpu displacement calculation.
    // SAFETY: exact per-CPU preempt increment in kernel context.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
    let new_base = timer_base_this_cpu();

    // SAFETY: hotplug serialization makes this nested lock order deadlock-free
    // exactly as documented upstream.
    unsafe {
        bindings::_raw_spin_lock_irq(base_lock(new_base));
        bindings::_raw_spin_lock(base_lock(old_base));
        forward_timer_base_impl(new_base);

        (*old_base).running_timer = core::ptr::null_mut();
    }

    for i in 0..WHEEL_SIZE {
        // SAFETY: wheel index is bounded by construction and both locks held.
        unsafe {
            migrate_timer_list_exact(new_base, timer_base_vectors(old_base).add(i));
        }
    }

    // bitmap_zero(pending_map, WHEEL_SIZE): 576 bits = nine qwords.
    // SAFETY: valid old-base bitmap under its lock.
    unsafe {
        let map = timer_base_pending_map(old_base);
        for word in 0..9 {
            *map.add(word) = 0;
        }

        bindings::_raw_spin_unlock(base_lock(old_base));
        bindings::_raw_spin_unlock_irq(base_lock(new_base));
    }

    // put_cpu_ptr() composition: per-CPU preempt decrement and scheduler thunk
    // only when the machine-word result becomes exactly zero.
    let zero: u8;
    // SAFETY: exact per-CPU preempt decrement in kernel context.  No LOCK is
    // used because this is CPU-local state, matching upstream.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "sete {zero}",
            zero = out(reg_byte) zero,
            options(att_syntax, nostack),
        );
    }
    if zero != 0 {
        // SAFETY: upstream preemption edge ABI.
        unsafe {
            preempt_schedule_thunk();
        }
    }
    0
}

/// Initialize one possible CPU's base during boot.
///
/// # Safety
///
/// `cpu` is a possible CPU and the per-CPU template area exists.
#[inline(always)]
unsafe fn init_timer_cpu_exact(cpu: c_uint) {
    // SAFETY: possible CPU by caller contract.
    let base = unsafe { timer_base_for_cpu(cpu) };
    let now = jiffies_read();
    // SAFETY: valid per-CPU base storage in early single-threaded init.
    unsafe {
        (*base).cpu = cpu;
        core::ptr::write_volatile(base_lock(base).cast::<u32>(), 0);
        (*base).clk = now;
        (*base).next_expiry = now.wrapping_add(TIMER_NEXT_MAX_DELTA);
    }
}

/// Test one bit in the possible-CPU bitmap for NR_CPUS=2.
#[inline(always)]
fn cpu_possible_exact(cpu: c_uint) -> bool {
    // SAFETY: the mask is valid static bitmap storage for kernel lifetime;
    // cpu is below NR_CPUS=2 in the only caller.
    let mask = unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of!(__cpu_possible_mask)
                .cast::<c_ulong>()
                .add((cpu / c_ulong::BITS) as usize),
        )
    };
    mask & (1 as c_ulong) << (cpu % c_ulong::BITS) != 0
}

/// Initialize timer bases and open the timer softirq.
///
/// # Safety
///
/// Upstream early-init ABI contract.
#[export]
#[link_section = ".init.text"]
pub(crate) unsafe extern "C" fn timers_init() {
    for cpu in 0..2 {
        if cpu_possible_exact(cpu) {
            // SAFETY: cpu is possible and below NR_CPUS.
            unsafe {
                init_timer_cpu_exact(cpu);
            }
        }
    }

    // posix_cputimers_init_work() is compile-time inactive without POSIX timers.
    // SAFETY: upstream softirq registration ABI; run_timer_softirq_impl is the
    // exact local timer softirq entry.
    unsafe {
        open_softirq(TIMER_SOFTIRQ, Some(run_timer_softirq_impl));
    }
}

// Ordered export records exactly as upstream.  One assembly item preserves
// record order; these records are link metadata rather than translated logic.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_jiffies_64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad jiffies_64",
    "__export_symbol___round_jiffies_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __round_jiffies_relative",
    "__export_symbol_round_jiffies:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad round_jiffies",
    "__export_symbol_round_jiffies_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad round_jiffies_relative",
    "__export_symbol___round_jiffies_up_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __round_jiffies_up_relative",
    "__export_symbol_round_jiffies_up:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad round_jiffies_up",
    "__export_symbol_round_jiffies_up_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad round_jiffies_up_relative",
    "__export_symbol_timer_init_key:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad timer_init_key",
    "__export_symbol_mod_timer_pending:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mod_timer_pending",
    "__export_symbol_mod_timer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mod_timer",
    "__export_symbol_timer_reduce:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad timer_reduce",
    "__export_symbol_add_timer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad add_timer",
    "__export_symbol_add_timer_local:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad add_timer_local",
    "__export_symbol_add_timer_global:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad add_timer_global",
    "__export_symbol_add_timer_on:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad add_timer_on",
    "__export_symbol_timer_delete:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad timer_delete",
    "__export_symbol_timer_shutdown:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad timer_shutdown",
    "__export_symbol_timer_delete_sync_try:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad timer_delete_sync_try",
    "__export_symbol_timer_delete_sync:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad timer_delete_sync",
    "__export_symbol_timer_shutdown_sync:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad timer_shutdown_sync",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_jiffies_64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long jiffies_64",
    "__export_symbol___round_jiffies_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long __round_jiffies_relative",
    "__export_symbol_round_jiffies:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long round_jiffies",
    "__export_symbol_round_jiffies_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long round_jiffies_relative",
    "__export_symbol___round_jiffies_up_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long __round_jiffies_up_relative",
    "__export_symbol_round_jiffies_up:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long round_jiffies_up",
    "__export_symbol_round_jiffies_up_relative:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long round_jiffies_up_relative",
    "__export_symbol_timer_init_key:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long timer_init_key",
    "__export_symbol_mod_timer_pending:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long mod_timer_pending",
    "__export_symbol_mod_timer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long mod_timer",
    "__export_symbol_timer_reduce:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long timer_reduce",
    "__export_symbol_add_timer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long add_timer",
    "__export_symbol_add_timer_local:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long add_timer_local",
    "__export_symbol_add_timer_global:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long add_timer_global",
    "__export_symbol_add_timer_on:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long add_timer_on",
    "__export_symbol_timer_delete:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long timer_delete",
    "__export_symbol_timer_shutdown:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long timer_shutdown",
    "__export_symbol_timer_delete_sync_try:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long timer_delete_sync_try",
    "__export_symbol_timer_delete_sync:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long timer_delete_sync",
    "__export_symbol_timer_shutdown_sync:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long timer_shutdown_sync",
    ".previous",
);
