// SPDX-License-Identifier: GPL-2.0
//! Shared execution-environment ABI for the `kernel/sched/build_utility`
//! genuine source-level Rust port.
//!
//! This module is the binding struct-mirror precedent for the whole scheduler
//! quartet (core/fair/build_policy/build_utility).  Every mirrored offset in
//! this file was probed against the active migration configuration with the
//! GCC offsetof assembly probe archived as
//! `evidence/source-reupgrade-wave21b-20270101/layout-probe-results.txt`; the
//! probe program is `layout-probe.c` in the same directory.  The probe was
//! compiled with the exact kernel gcc 14.2.0 invocation used for the oracle
//! objects, so these layouts are the same layouts frozen into the sibling
//! transcription objects: their machine code is byte-identical to the C
//! oracle, and the C oracle is compiled against the same headers/config.
//!
//! Active-configuration facts that shape these mirrors (verified in the
//! probe): SMP=y, NR_CPUS=2, HZ=250, CPUMASK_OFFSTACK unset (cpumask_var_t is
//! an inline `struct cpumask[1]`, eight bytes), FAIR_GROUP_SCHED/RT_GROUP_SCHED/
//! CGROUP_SCHED unset, UCLAMP_TASK unset, NO_HZ_COMMON/HIGH_RES_TIMERS/
//! PREEMPT_DYNAMIC/SCHEDSTATS/SCHED_CORE/SCHED_CLASS_EXT/NUMA/NUMA_BALANCING/
//! CPU_IDLE/ENERGY_MODEL unset, SCHED_CACHE=y, SCHED_SMT=y, SCHED_MC=y,
//! SCHED_CLUSTER=y, HOTPLUG_CPU=y, IRQ_WORK=y (hence HAVE_RT_PUSH_IPI), and
//! HAVE_UNSTABLE_SCHED_CLOCK=y.
//!
//! Memory-ordering composition on x86-64 (arch/x86/include/asm/barrier.h):
//! `smp_mb()` is a LOCKed `addl $0,-4(%rsp)`; `smp_store_mb()` is a LOCKed
//! xchg; `smp_store_release` is a compiler fence plus plain store;
//! `smp_load_acquire` is a plain load plus compiler fence;
//! `smp_mb__before_atomic`/`smp_mb__after_atomic` are empty because x86
//! atomic RMWs are already fully ordered.  Nothing here strengthens or
//! weakens any of those orderings.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

/* ------------------------------------------------------------------------ *
 * Machine constants probed in the active configuration.
 * ------------------------------------------------------------------------ */

pub(crate) const HZ: c_ulong = 250;
pub(crate) const TICK_NSEC: u64 = 4_000_000;
pub(crate) const NSEC_PER_USEC: u64 = 1_000;
pub(crate) const NR_CPUS: usize = 2;

pub(crate) const TASK_RUNNING: c_uint = 0;
pub(crate) const TASK_INTERRUPTIBLE: c_uint = 1;
pub(crate) const TASK_UNINTERRUPTIBLE: c_uint = 2;
pub(crate) const TASK_KILLABLE: c_uint = 0x102;
pub(crate) const TASK_WAKEKILL: c_uint = 0x100;
pub(crate) const TASK_NORMAL: c_uint = 3;

pub(crate) const WQ_FLAG_EXCLUSIVE: c_uint = 0x01;
pub(crate) const WQ_FLAG_WOKEN: c_uint = 0x02;
#[allow(dead_code)]
pub(crate) const WQ_FLAG_CUSTOM: c_uint = 0x04;
#[allow(dead_code)]
pub(crate) const WQ_FLAG_DONE: c_uint = 0x08;
pub(crate) const WQ_FLAG_PRIORITY: c_uint = 0x10;

pub(crate) const WF_SYNC: c_int = 0x10;
pub(crate) const WF_CURRENT_CPU: c_int = 0x40;

pub(crate) const MAX_RT_PRIO: c_int = 100;
pub(crate) const SCHED_CAPACITY_SCALE: c_ulong = 1024;

/// Upstream `SCHED_CPUFREQ_IOWAIT` update-util flag.
pub(crate) const SCHED_CPUFREQ_IOWAIT: c_ulong = 1;

/// Probed `root_domain.dl_bw` offset.
pub(crate) const RD_DL_BW: usize = 64;
/// Probed `task_struct.tasks` list linkage offset.
pub(crate) const TS_TASKS: usize = 888;
/// Probed `task_struct.thread_node` linkage offset.
pub(crate) const TS_THREAD_NODE: usize = 1264;
/// Probed `signal_struct.thread_head` offset.
pub(crate) const SIG_THREAD_HEAD: usize = 16;
/// Probed `task_struct.signal` offset.
pub(crate) const TS_SIGNAL: usize = 1488;

pub(crate) const ERESTARTSYS: c_long = 512;
pub(crate) const EINTR: c_int = 4;
pub(crate) const EAGAIN: c_int = 11;
pub(crate) const ENOMEM: c_int = 12;
pub(crate) const EINVAL: c_int = 22;
pub(crate) const EBUSY: c_int = 16;
pub(crate) const EPERM: c_int = 1;

pub(crate) const INITIAL_JIFFIES: c_ulong = 4294892296;
pub(crate) const MAX_SCHEDULE_TIMEOUT: c_long = c_long::MAX;

pub(crate) const FSHIFT: u32 = 11;
pub(crate) const FIXED_1: c_ulong = 1 << FSHIFT;
pub(crate) const LOAD_FREQ: c_ulong = 5 * HZ + 1;
pub(crate) const EXP_1: c_ulong = 1884;
pub(crate) const EXP_5: c_ulong = 2014;
pub(crate) const EXP_15: c_ulong = 2037;

/* SD_* flags as single-bit values, probe-verified. */
pub(crate) const SD_BALANCE_NEWIDLE: c_int = 1;
pub(crate) const SD_BALANCE_EXEC: c_int = 2;
pub(crate) const SD_BALANCE_FORK: c_int = 4;
pub(crate) const SD_BALANCE_WAKE: c_int = 8;
pub(crate) const SD_WAKE_AFFINE: c_int = 16;
pub(crate) const SD_ASYM_CPUCAPACITY: c_int = 32;
pub(crate) const SD_ASYM_CPUCAPACITY_FULL: c_int = 64;
pub(crate) const SD_SHARE_CPUCAPACITY: c_int = 128;
pub(crate) const SD_CLUSTER: c_int = 256;
pub(crate) const SD_SHARE_LLC: c_int = 512;
pub(crate) const SD_SERIALIZE: c_int = 1024;
pub(crate) const SD_ASYM_PACKING: c_int = 2048;
pub(crate) const SD_PREFER_SIBLING: c_int = 4096;
#[allow(dead_code)]
pub(crate) const SD_NUMA: c_int = 8192;
pub(crate) const SD_FLAG_CNT: c_int = 14;
pub(crate) const SDF_SHARED_CHILD: c_uint = 1;
pub(crate) const SDF_SHARED_PARENT: c_uint = 2;
pub(crate) const SDF_NEEDS_GROUPS: c_uint = 4;

/* hk_type enumeration values (include/linux/sched/isolation.h). */
pub(crate) const HK_TYPE_DOMAIN_BOOT: c_int = 0;
pub(crate) const HK_TYPE_DOMAIN: c_int = 1;
#[allow(dead_code)]
pub(crate) const HK_TYPE_MANAGED_IRQ: c_int = 2;
pub(crate) const HK_TYPE_KERNEL_NOISE: c_int = 3;
pub(crate) const HK_TYPE_TIMER: c_int = 3;
pub(crate) const HK_TYPE_MAX: c_int = 4;

/* cpupri constants (kernel/sched/cpupri.h), probe-verified. */
pub(crate) const CPUPRI_NR_PRIORITIES: usize = 101;
pub(crate) const CPUPRI_INVALID: c_int = -1;
pub(crate) const CPUPRI_NORMAL: c_int = 0;
pub(crate) const CPUPRI_HIGHER: c_int = 100;

/* ------------------------------------------------------------------------ *
 * x86-64 barrier/fence primitives with the exact upstream composition.
 * ------------------------------------------------------------------------ */

/// Compiler-only fence: upstream `barrier()`.
#[inline(always)]
pub(crate) fn barrier() {
    // SAFETY: pure compiler fence, no machine instructions.
    unsafe { core::arch::asm!("", options(nomem, nostack, preserves_flags)) };
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// Upstream x86 `smp_mb()`: `lock addl $0,-4(%rsp)`.
#[inline(always)]
pub(crate) fn smp_mb() {
    // SAFETY: LOCKed stack-word RMW, the exact oracle machine form.  The
    // stack red zone is disabled in the kernel target so -4(%rsp) is valid
    // scratch stack memory owned by this frame.
    unsafe {
        core::arch::asm!(
            "lock addl $0, -4(%rsp)",
            options(att_syntax, nostack),
        );
    }
}

/// Upstream x86 `smp_rmb()`: compiler fence only (loads are not reordered
/// with other loads on x86).
#[inline(always)]
pub(crate) fn smp_rmb() {
    barrier();
}

/// Upstream x86 `smp_wmb()`: compiler fence only.
#[inline(always)]
pub(crate) fn smp_wmb() {
    barrier();
}

/// Upstream x86 `smp_mb__before_atomic()`/`smp_mb__after_atomic()`:
/// empty on x86 because LOCKed atomic RMWs are serializing.  No compiler
/// fence either — upstream literally compiles this away.
#[inline(always)]
#[allow(non_snake_case)]
pub(crate) fn smp_mb__before_atomic() {
    // Empty on x86: LOCKed atomic RMWs are serializing; upstream compiles
    // this barrier away entirely.
}

/// See [`smp_mb__before_atomic`].
#[inline(always)]
#[allow(non_snake_case)]
pub(crate) fn smp_mb__after_atomic() {
    // Empty on x86: LOCKed atomic RMWs are serializing; upstream compiles
    // this barrier away entirely.
}

/// xchgq — x86 LOCKed exchange used by `smp_store_mb` and the xchg primitive.
///
/// # Safety
///
/// `ptr` must reference valid writable machine-word storage.
#[inline(always)]
pub(crate) unsafe fn xchg_ulong(ptr: *mut c_ulong, value: c_ulong) -> c_ulong {
    let old: c_ulong;
    // SAFETY: caller guarantees valid storage.  xchg has an implicit LOCK on
    // x86; this is the exact upstream xchg() machine form.
    unsafe {
        core::arch::asm!(
            "xchgq {0}, ({1})",
            inout(reg) value => old,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    old
}

/// xchgl — the dword form of upstream xchg().
///
/// # Safety
///
/// `ptr` must reference valid writable dword storage.
#[inline(always)]
pub(crate) unsafe fn xchg_uint(ptr: *mut c_uint, value: c_uint) -> c_uint {
    let old: c_uint;
    // SAFETY: caller guarantees valid storage; implicit-LOCK xchg machine form.
    unsafe {
        core::arch::asm!(
            "xchgl {0:e}, ({1})",
            inout(reg) value => old,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    old
}

/// Upstream `smp_store_mb()` on a machine word: LOCKed xchg publication.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn smp_store_mb_word(ptr: *mut c_ulong, value: c_ulong) {
    // SAFETY: caller contract; xchg composition is upstream's exact form.
    unsafe { xchg_ulong(ptr, value) };
}

/// Upstream `smp_store_release()` on a machine word: compiler fence then a
/// plain single-copy store.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn smp_store_release_word(ptr: *mut c_ulong, value: c_ulong) {
    barrier();
    // SAFETY: caller contract; plain store is the exact x86 release store.
    unsafe { core::ptr::write_volatile(ptr, value) };
}

/// Upstream `smp_load_acquire()` on a machine word: plain single-copy load
/// then a compiler fence.
///
/// # Safety
///
/// `ptr` must reference valid readable storage.
#[inline(always)]
pub(crate) unsafe fn smp_load_acquire_word(ptr: *const c_ulong) -> c_ulong {
    // SAFETY: caller contract; plain load is the exact x86 acquire load.
    let v = unsafe { core::ptr::read_volatile(ptr) };
    barrier();
    v
}

/* ------------------------------------------------------------------------ *
 * Atomic word primitives (LOCKed x86 forms used by atomic_t/atomic_long_t).
 * ------------------------------------------------------------------------ */

/// `atomic_read` — plain volatile dword load.
///
/// # Safety
///
/// `ptr` must reference valid readable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_read(ptr: *const c_int) -> c_int {
    // SAFETY: caller contract; READ_ONCE composition.
    unsafe { core::ptr::read_volatile(ptr) }
}

/// `atomic_set` — plain volatile dword store.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_set(ptr: *mut c_int, value: c_int) {
    // SAFETY: caller contract; WRITE_ONCE composition.
    unsafe { core::ptr::write_volatile(ptr, value) };
}

/// `atomic_inc` — LOCKed incl.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_inc(ptr: *mut c_int) {
    // SAFETY: caller contract; exact LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "lock incl ({0})",
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// `atomic_dec` — LOCKed decl.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_dec(ptr: *mut c_int) {
    // SAFETY: caller contract; exact LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "lock decl ({0})",
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// `atomic_inc_return` — LOCKed incl with the new value.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_inc_return(ptr: *mut c_int) -> c_int {
    let mut v: c_int = 1;
    // SAFETY: caller contract; LOCKed xadd machine form.
    unsafe {
        core::arch::asm!(
            "lock xaddl {0:e}, ({1})",
            inout(reg) v,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    v + 1
}

/// `atomic_dec_and_test` — LOCKed decl with zero test.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_dec_and_test(ptr: *mut c_int) -> bool {
    let mut v: c_int = -1;
    // SAFETY: caller contract; LOCKed xadd machine form.
    unsafe {
        core::arch::asm!(
            "lock xaddl {0:e}, ({1})",
            inout(reg) v,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    v - 1 == 0
}

/// `atomic_long_read` — plain volatile qword load.
///
/// # Safety
///
/// `ptr` must reference valid readable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_long_read(ptr: *const c_long) -> c_long {
    // SAFETY: caller contract; READ_ONCE composition.
    unsafe { core::ptr::read_volatile(ptr) }
}

/// `atomic_long_set` — plain volatile qword store.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_long_set(ptr: *mut c_long, value: c_long) {
    // SAFETY: caller contract; WRITE_ONCE composition.
    unsafe { core::ptr::write_volatile(ptr, value) };
}

/// `atomic_long_add` — LOCKed addq.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_long_add(value: c_long, ptr: *mut c_long) {
    // SAFETY: caller contract; exact LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "lock addq {0}, ({1})",
            in(reg) value,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// `atomic_long_xchg` — LOCKed xchgq.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn atomic_long_xchg(ptr: *mut c_long, value: c_long) -> c_long {
    // SAFETY: caller contract; xchg machine form.
    unsafe { xchg_ulong(ptr as *mut c_ulong, value as c_ulong) as c_long }
}

/// LOCKed cmpxchgq — upstream `cmpxchg()`.
///
/// # Safety
///
/// `ptr` must reference valid writable storage.
#[inline(always)]
pub(crate) unsafe fn cmpxchg_ulong(ptr: *mut c_ulong, old: c_ulong, new: c_ulong) -> c_ulong {
    let prev;
    // SAFETY: caller contract; exact LOCKed cmpxchg machine form.  cmpxchg
    // uses %rax implicitly for the compare value, hence the explicit
    // register constraint.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            inout("rax") old => prev,
            ptr = in(reg) ptr,
            new = in(reg) new,
            options(att_syntax, nostack),
        );
    }
    prev
}

/// LOCKed cmpxchgl — upstream dword `cmpxchg()`.
///
/// # Safety
///
/// `ptr` must reference valid writable dword storage.
#[inline(always)]
pub(crate) unsafe fn cmpxchg_uint(ptr: *mut c_uint, old: c_uint, new: c_uint) -> c_uint {
    let prev;
    // SAFETY: caller contract; exact LOCKed cmpxchg machine form with %eax.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            inout("eax") old => prev,
            ptr = in(reg) ptr,
            new = in(reg) new,
            options(att_syntax, nostack),
        );
    }
    prev
}

/// Upstream `try_cmpxchg64()` on a u64: LOCKed cmpxchgq with the
/// success/failure boolean and the upstream old-value writeback.
///
/// # Safety
///
/// `ptr` must reference valid writable u64 storage; `old` must be readable.
#[inline(always)]
pub(crate) unsafe fn try_cmpxchg64(ptr: *mut u64, old: *mut u64, new: u64) -> bool {
    let expected = unsafe { core::ptr::read_volatile(old) };
    let prev = unsafe { cmpxchg_ulong(ptr as *mut c_ulong, expected as c_ulong, new as c_ulong) };
    if prev != expected as c_ulong {
        // SAFETY: caller contract; upstream writes the observed value back.
        unsafe { core::ptr::write_volatile(old, prev as u64) };
        return false;
    }
    true
}

/// Upstream `raw_try_cmpxchg64` — identical machine composition here.
///
/// # Safety
///
/// See [`try_cmpxchg64`].
#[inline(always)]
pub(crate) unsafe fn raw_try_cmpxchg64(ptr: *mut u64, old: *mut u64, new: u64) -> bool {
    // SAFETY: identical machine composition in the active configuration.
    unsafe { try_cmpxchg64(ptr, old, new) }
}

/* ------------------------------------------------------------------------ *
 * Bitstring operations (non-LOCKed x86 forms used by cpumask/bitops).
 * ------------------------------------------------------------------------ */

/// Upstream non-LOCKed `__set_bit` — plain `bts` without LOCK prefix.  This
/// is correct only under the caller's serialization, exactly as upstream.
///
/// # Safety
///
/// `addr` must reference a valid writable bitstring covering `bit`.
#[inline(always)]
pub(crate) unsafe fn arch_set_bit(bit: c_ulong, addr: *mut c_ulong) {
    // SAFETY: caller contract; exact non-LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "btsq {0}, ({1})",
            in(reg) bit,
            in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

/// Upstream non-LOCKed `__clear_bit` — plain `btr`.
///
/// # Safety
///
/// `addr` must reference a valid writable bitstring covering `bit`.
#[inline(always)]
pub(crate) unsafe fn arch_clear_bit(bit: c_ulong, addr: *mut c_ulong) {
    // SAFETY: caller contract; exact non-LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "btrq {0}, ({1})",
            in(reg) bit,
            in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

/// Upstream `test_bit` — volatile bitstring dword/qword test.
///
/// # Safety
///
/// `addr` must reference a valid readable bitstring covering `bit`.
#[inline(always)]
pub(crate) unsafe fn test_bit(bit: c_long, addr: *const c_ulong) -> bool {
    let word = unsafe {
        core::ptr::read_volatile(addr.add((bit as c_ulong / 64) as usize))
    };
    (word >> (bit as c_ulong % 64)) & 1 != 0
}

/// Upstream `test_and_set_bit` — LOCKed bts with the old bit value.
///
/// # Safety
///
/// `addr` must reference a valid writable bitstring covering `bit`.
#[inline(always)]
pub(crate) unsafe fn test_and_set_bit(bit: c_long, addr: *mut c_ulong) -> bool {
    let old: u8;
    // SAFETY: caller contract; exact LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "lock btsq {1}, ({2})",
            "setc {0}",
            out(reg_byte) old,
            in(reg) bit as c_ulong,
            in(reg) addr,
            options(att_syntax, nostack),
        );
    }
    old != 0
}

/* ------------------------------------------------------------------------ *
 * Current-CPU and current-task access (%gs composition).
 * ------------------------------------------------------------------------ */

/// x86-64 `%gs:cpu_number` load used by `raw_smp_processor_id()`.
#[inline(always)]
pub(crate) fn raw_smp_processor_id() -> c_int {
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

/// `smp_processor_id()` — identical to the raw form in this non-debug-preempt
/// configuration (the debug preprocessor check compiles to the same load).
#[inline(always)]
pub(crate) fn smp_processor_id() -> c_int {
    raw_smp_processor_id()
}

/// x86-64 `%gs:this_cpu_off` load.
#[inline(always)]
pub(crate) fn this_cpu_off_read() -> c_ulong {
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

/// x86-64 `%gs:const_current_task` per-CPU load — upstream's `current`.
#[inline(always)]
pub(crate) fn current_task() -> *mut bindings::task_struct {
    let task: *mut bindings::task_struct;
    // SAFETY: executes in kernel context where `%gs` names the current
    // per-CPU area; this is the exact oracle machine form.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) task,
            options(att_syntax, nostack, readonly),
        );
    }
    task
}

/* ------------------------------------------------------------------------ *
 * Task-state and signal composition (exact active-config expansion).
 * ------------------------------------------------------------------------ */

pub(crate) const TASK_KILLABLE_C: c_uint = TASK_KILLABLE;
pub(crate) const TASK_WAKEKILL_C: c_uint = TASK_WAKEKILL;
pub(crate) const TIF_SIGPENDING_BIT: c_ulong = 1 << 1;
pub(crate) const TIF_NOTIFY_SIGNAL_BIT: c_ulong = 1 << 2;
pub(crate) const SIGKILL: c_uint = 9;

const _: () = assert!(core::mem::offset_of!(bindings::task_struct, thread_info) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, __state) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, flags) == 0x2c);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, pending) == 0x5f8);
const _: () = assert!(core::mem::offset_of!(bindings::sigpending, signal) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::sigset_t, sig) == 0);

/// Upstream volatile thread-info flag word read.
///
/// # Safety
///
/// `task` must be valid task storage.
#[inline(always)]
pub(crate) unsafe fn thread_flags_read(task: *const bindings::task_struct) -> c_ulong {
    // SAFETY: thread_info.flags is the qword at offset zero under the layout
    // assertions; a volatile scalar qword read is the exact composition.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*task).thread_info.flags)) }
}

/// Upstream `READ_ONCE(p->flags)` dword read.
///
/// # Safety
///
/// `task` must be valid task storage.
#[inline(always)]
pub(crate) unsafe fn task_flags_read(task: *const bindings::task_struct) -> c_uint {
    // SAFETY: valid task storage is the caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*task).flags)) }
}

/// Whether SIGKILL is present in the task-private pending signal word.
///
/// # Safety
///
/// `task` must be valid task storage.
#[inline(always)]
pub(crate) unsafe fn fatal_signal_pending(task: *const bindings::task_struct) -> bool {
    // SAFETY: pending.signal.sig[0] is a valid unsigned-long sigset word
    // under the nested layout assertions.
    unsafe {
        let word = core::ptr::read_volatile(
            core::ptr::addr_of!((*task).pending.signal.sig).cast::<c_ulong>(),
        );
        ((word >> (SIGKILL - 1)) & 1) != 0
    }
}

/// Exact active-config expansion of `signal_pending_state()`.
///
/// # Safety
///
/// `task` must be valid task storage and `state` one of the upstream sleep
/// state encodings used by this translation unit.
#[inline(always)]
pub(crate) unsafe fn signal_pending_state(state: c_long, task: *const bindings::task_struct) -> bool {
    let state_bits = state as c_uint;
    if state_bits & (TASK_INTERRUPTIBLE | TASK_WAKEKILL_C) == 0 {
        return false;
    }

    // SAFETY: valid task storage is the function contract.
    unsafe {
        let tif = thread_flags_read(task);
        let notify = tif & TIF_NOTIFY_SIGNAL_BIT != 0
            && task_flags_read(task) & bindings::PF_NO_NOTIFY_SIGNAL == 0;
        let pending = notify || tif & TIF_SIGPENDING_BIT != 0;
        if !pending {
            return false;
        }
        state_bits & TASK_INTERRUPTIBLE != 0 || fatal_signal_pending(task)
    }
}

/// Exact active-config expansion of `signal_pending()`: the
/// TASK_INTERRUPTIBLE specialization of `signal_pending_state()`.
///
/// # Safety
///
/// `task` must be valid task storage.
#[inline(always)]
pub(crate) unsafe fn signal_pending(task: *const bindings::task_struct) -> bool {
    // SAFETY: same contract as signal_pending_state with fixed state bits.
    unsafe { signal_pending_state(TASK_INTERRUPTIBLE as c_long, task) }
}

/// Upstream `__set_current_state()`: a plain single-copy dword store.
///
/// # Safety
///
/// `task` must be the current valid task.
#[inline(always)]
pub(crate) unsafe fn __set_current_state(state: c_long) {
    let task = current_task();
    // SAFETY: current task validity is inherent; exactly upstream's unlocked
    // double-underscore state store in the sleep loop.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*task).__state),
            state as c_uint,
        );
    }
}

/// Upstream `set_current_state()`: `smp_store_mb(current->__state, state)`
/// — a LOCKed xchg publication, with tracepoints/debug inactive in this
/// configuration.
///
/// # Safety
///
/// Must run in task context.
#[inline(always)]
pub(crate) unsafe fn set_current_state(state: c_long) {
    let task = current_task();
    // SAFETY: current task validity is inherent; the LOCKed xchg is
    // upstream's exact smp_store_mb machine composition.
    unsafe {
        xchg_uint(
            core::ptr::addr_of_mut!((*task).__state) as *mut c_uint,
            state as c_uint,
        );
    }
}

/* ------------------------------------------------------------------------ *
 * struct mirror precedent — probe-verified layouts.
 *
 * These mirrors exist because the scheduler-private structs are defined in
 * kernel/sched/sched.h and are invisible to bindgen.  Every offset assertion
 * below is a probe-verified value; the cross-unit consistency argument is
 * that the sibling transcription objects are byte-identical reproductions of
 * objects compiled from the same headers with the same config, so these C
 * layouts are the exact layouts their machine code implements.
 * ------------------------------------------------------------------------ */

/// Exact active-layout stand-in for the qspinlock word inside
/// `raw_spinlock_t`.  Never interpreted by this unit.
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct RawSpinLockWord(pub(crate) u32);

const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);

/// `cpumask_var_t` in the active CONFIG_CPUMASK_OFFSTICK-unset configuration:
/// an inline one-element cpumask array (eight bytes for NR_CPUS=2).
pub(crate) type CpumaskVar = bindings::cpumask;

/// struct cpupri_vec — priority-class vector (cpupri.h).
#[repr(C)]
pub(crate) struct CpupriVec {
    pub(crate) count: c_int,
    pub(crate) _pad: c_int,
    pub(crate) mask: CpumaskVar,
}

/// struct cpupri — priority-indexed cpumask structure.
#[repr(C)]
pub(crate) struct Cpupri {
    pub(crate) pri_to_cpu: [CpupriVec; CPUPRI_NR_PRIORITIES],
    pub(crate) cpu_to_pri: *mut c_int,
}

const _: () = assert!(core::mem::size_of::<CpupriVec>() == 16);
const _: () = assert!(core::mem::offset_of!(CpupriVec, count) == 0);
const _: () = assert!(core::mem::offset_of!(CpupriVec, mask) == 8);
const _: () = assert!(core::mem::size_of::<Cpupri>() == 1624);
const _: () = assert!(core::mem::offset_of!(Cpupri, pri_to_cpu) == 0);
const _: () = assert!(core::mem::offset_of!(Cpupri, cpu_to_pri) == 1616);

/// struct cpudl — deadline cpumask structure (cpudeadline.h internal):
/// raw_spinlock lock + int size + cpumask free_cpus + elements pointer =
/// 24 bytes, probe-verified through root_domain geometry.  All operations
/// are extern; this unit never touches the internals.
#[repr(C)]
pub(crate) struct CpudlMirror {
    pub(crate) lock: RawSpinLockWord,
    pub(crate) size: c_int,
    pub(crate) free_cpus: CpumaskVar,
    pub(crate) elements: *mut c_void,
}

const _: () = assert!(core::mem::size_of::<CpudlMirror>() == 24);

/// struct dl_bw — deadline bandwidth control (sched.h internal):
/// raw_spinlock lock + u64 bw + u64 total_bw = 24 bytes, probe-verified
/// through root_domain geometry.  All operations are extern.
#[repr(C)]
pub(crate) struct DlBwMirror {
    pub(crate) lock: RawSpinLockWord,
    pub(crate) _pad: c_int,
    pub(crate) bw: u64,
    pub(crate) total_bw: u64,
}

const _: () = assert!(core::mem::size_of::<DlBwMirror>() == 24);

/// struct irq_work mirror validation — bindgen carries the real layout.
const _: () = assert!(core::mem::size_of::<bindings::irq_work>() == 32);

/// struct root_domain — probe-verified exact mirror.  Size 1816 bytes.
#[repr(C)]
pub(crate) struct RootDomain {
    pub(crate) refcount: c_int,
    pub(crate) rto_count: c_int,
    pub(crate) rcu: [c_ulong; 2],
    pub(crate) span: CpumaskVar,
    pub(crate) online: CpumaskVar,
    pub(crate) overloaded: bool,
    pub(crate) overutilized: bool,
    pub(crate) _pad0: [u8; 6],
    pub(crate) dlo_mask: CpumaskVar,
    pub(crate) dlo_count: c_int,
    pub(crate) _pad1: c_int,
    pub(crate) dl_bw: DlBwMirror,
    pub(crate) cpudl: CpudlMirror,
    pub(crate) visit_cookie: u64,
    pub(crate) rto_push_work: bindings::irq_work,
    pub(crate) rto_lock: RawSpinLockWord,
    pub(crate) rto_loop: c_int,
    pub(crate) rto_cpu: c_int,
    pub(crate) rto_loop_next: c_int,
    pub(crate) rto_loop_start: c_int,
    pub(crate) _pad2: c_int,
    pub(crate) rto_mask: CpumaskVar,
    pub(crate) cpupri: Cpupri,
    pub(crate) pd: *mut c_void,
}

const _: () = assert!(core::mem::size_of::<RootDomain>() == 1816);
const _: () = assert!(core::mem::offset_of!(RootDomain, refcount) == 0);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_count) == 4);
const _: () = assert!(core::mem::offset_of!(RootDomain, rcu) == 8);
const _: () = assert!(core::mem::offset_of!(RootDomain, span) == 24);
const _: () = assert!(core::mem::offset_of!(RootDomain, online) == 32);
const _: () = assert!(core::mem::offset_of!(RootDomain, overloaded) == 40);
const _: () = assert!(core::mem::offset_of!(RootDomain, overutilized) == 41);
const _: () = assert!(core::mem::offset_of!(RootDomain, dlo_mask) == 48);
const _: () = assert!(core::mem::offset_of!(RootDomain, dlo_count) == 56);
const _: () = assert!(core::mem::offset_of!(RootDomain, dl_bw) == 64);
const _: () = assert!(core::mem::offset_of!(RootDomain, cpudl) == 88);
const _: () = assert!(core::mem::offset_of!(RootDomain, visit_cookie) == 112);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_push_work) == 120);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_lock) == 152);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_loop) == 156);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_cpu) == 160);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_loop_next) == 164);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_loop_start) == 168);
const _: () = assert!(core::mem::offset_of!(RootDomain, rto_mask) == 176);
const _: () = assert!(core::mem::offset_of!(RootDomain, cpupri) == 184);
const _: () = assert!(core::mem::offset_of!(RootDomain, pd) == 1808);

/// struct cfs_rq — probe-verified exact mirror (256 bytes, group scheduling
/// inactive).
#[repr(C)]
pub(crate) struct CfsRunqueue {
    pub(crate) load: bindings::load_weight,
    pub(crate) nr_queued: c_uint,
    pub(crate) h_nr_queued: c_uint,
    pub(crate) h_nr_runnable: c_uint,
    pub(crate) h_nr_idle: c_uint,
    pub(crate) sum_w_vruntime: i64,
    pub(crate) sum_weight: u64,
    pub(crate) zero_vruntime: u64,
    pub(crate) sum_shift: c_uint,
    pub(crate) _pad0: c_uint,
    pub(crate) tasks_timeline: bindings::rb_root_cached,
    pub(crate) curr: *mut bindings::sched_entity,
    pub(crate) next: *mut bindings::sched_entity,
    pub(crate) h_curr: *mut bindings::sched_entity,
    pub(crate) _pad1: c_ulong,
    pub(crate) avg: bindings::sched_avg,
    pub(crate) removed: CfsRemoved,
}

/// The cacheline-aligned `removed` sub-structure of cfs_rq.  The inner lock
/// member is `____cacheline_aligned`, so the sub-structure itself carries
/// 64-byte alignment and its size rounds to 64 bytes; the outer struct places
/// it at offset 192 (cacheline boundary) and 192+64=256 completes cfs_rq.
#[repr(C, align(64))]
pub(crate) struct CfsRemoved {
    pub(crate) lock: RawSpinLockWord,
    pub(crate) nr: c_int,
    pub(crate) load_avg: c_ulong,
    pub(crate) util_avg: c_ulong,
    pub(crate) runnable_avg: c_ulong,
}

const _: () = assert!(core::mem::size_of::<CfsRunqueue>() == 256);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, load) == 0);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, nr_queued) == 16);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, h_nr_queued) == 20);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, h_nr_runnable) == 24);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, h_nr_idle) == 28);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, sum_w_vruntime) == 32);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, sum_weight) == 40);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, zero_vruntime) == 48);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, sum_shift) == 56);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, tasks_timeline) == 64);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, curr) == 80);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, next) == 88);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, h_curr) == 96);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, avg) == 128);
const _: () = assert!(core::mem::offset_of!(CfsRunqueue, removed) == 192);

/// struct rt_prio_array — bitmap plus 100 list heads (sched.h internal).
/// Layout probed indirectly through rt_rq geometry: rt_rq is 1664 bytes with
/// rt_nr_running at 1616, so struct rt_prio_array is exactly 1616 bytes.
#[repr(C)]
pub(crate) struct RtPrioArray {
    pub(crate) bitmap: [c_ulong; 2],
    pub(crate) queue: [bindings::list_head; 100],
}

/// struct rt_rq — probe-verified exact mirror (1664 bytes, no RT groups).
#[repr(C)]
pub(crate) struct RtRunqueue {
    pub(crate) active: RtPrioArray,
    pub(crate) rt_nr_running: c_uint,
    pub(crate) rr_nr_running: c_uint,
    pub(crate) highest_prio_curr: c_int,
    pub(crate) highest_prio_next: c_int,
    pub(crate) overloaded: bool,
    pub(crate) _pad0: [u8; 7],
    pub(crate) pushable_tasks: bindings::plist_head,
    pub(crate) rt_queued: c_int,
    pub(crate) _pad1: c_int,
}

const _: () = assert!(core::mem::size_of::<RtRunqueue>() == 1664);
const _: () = assert!(core::mem::offset_of!(RtRunqueue, active) == 0);
const _: () = assert!(core::mem::offset_of!(RtRunqueue, rt_nr_running) == 1616);
const _: () = assert!(core::mem::offset_of!(RtRunqueue, rr_nr_running) == 1620);
const _: () = assert!(core::mem::offset_of!(RtRunqueue, rt_queued) == 1656);

/// struct dl_rq — probe-verified exact mirror (112 bytes).
#[repr(C)]
pub(crate) struct DlRunqueue {
    pub(crate) root: bindings::rb_root_cached,
    pub(crate) dl_nr_running: c_uint,
    pub(crate) _pad0: c_uint,
    pub(crate) earliest_dl_curr: u64,
    pub(crate) earliest_dl_next: u64,
    pub(crate) overloaded: bool,
    pub(crate) _pad1: [u8; 7],
    pub(crate) curr: *mut c_void,
    pub(crate) pushable_dl_tasks_root: bindings::rb_root_cached,
    pub(crate) running_bw: u64,
    pub(crate) this_bw: u64,
    pub(crate) extra_bw: u64,
    pub(crate) max_bw: u64,
    pub(crate) bw_ratio: u64,
}

const _: () = assert!(core::mem::size_of::<DlRunqueue>() == 112);
const _: () = assert!(core::mem::offset_of!(DlRunqueue, root) == 0);
const _: () = assert!(core::mem::offset_of!(DlRunqueue, dl_nr_running) == 16);
const _: () = assert!(core::mem::offset_of!(DlRunqueue, running_bw) == 72);
const _: () = assert!(core::mem::offset_of!(DlRunqueue, this_bw) == 80);

/// cpu_stop_work — opaque 48-byte blob inferred from rq geometry (never
/// field-accessed by this unit).
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct CpuStopWorkBlob([u8; 48]);

/// rcuwait — eight bytes per rq geometry; accessed only by extern code.
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct RcuwaitBlob([u8; 8]);

/// Cacheline-aligned raw spinlock wrapper for cacheline-aligned members.
#[repr(C, align(64))]
#[derive(Copy, Clone)]
pub(crate) struct CachelineLock(pub(crate) RawSpinLockWord);

/// Cacheline-aligned u64 wrapper.
#[repr(C, align(64))]
#[derive(Copy, Clone)]
pub(crate) struct CachelineU64(pub(crate) u64);

/// struct rq — probe-verified exact mirror, 3008 bytes, 64-byte alignment.
/// This is the layout precedent for the entire scheduler quartet.
#[repr(C)]
pub(crate) struct RunqueueMirror {
    pub(crate) nr_running: c_uint,
    pub(crate) ttwu_pending: c_uint,
    pub(crate) cpu_capacity: c_ulong,
    pub(crate) curr: *mut bindings::task_struct,
    pub(crate) idle: *mut bindings::task_struct,
    pub(crate) _pad0: [u8; 32],
    pub(crate) nr_switches: u64, // cacheline-aligned at 64
    pub(crate) __lock: RawSpinLockWord,
    pub(crate) _pad1: [u8; 52],
    pub(crate) cfs: CfsRunqueue,       // at 128
    pub(crate) rt: RtRunqueue,         // at 384
    pub(crate) dl: DlRunqueue,         // at 2048, ends at 2160
    pub(crate) _pad1a: [u8; 16],       // cacheline-alignment gap to 2176
    pub(crate) cpu_epoch_lock: RawSpinLockWord,
    pub(crate) _pad1b: [u8; 4], // pad to 2184 after cacheline-aligned lock at 2176
    pub(crate) cpu_runtime: u64,       // at 2184
    pub(crate) cpu_epoch: c_ulong,     // at 2192
    pub(crate) cpu_epoch_next: c_ulong, // at 2200
    pub(crate) fair_server: bindings::sched_dl_entity, // at 2208
    pub(crate) nr_pref_llc_running: c_uint, // at 2472 (SCHED_CACHE)
    pub(crate) nr_llc_running: c_uint,      // at 2476
    pub(crate) nr_uninterruptible: c_ulong, // at 2480
    pub(crate) dl_server: *mut bindings::sched_dl_entity,
    pub(crate) stop: *mut bindings::task_struct,
    pub(crate) next_class: *const c_void,
    pub(crate) next_balance: c_ulong,
    pub(crate) prev_mm: *mut c_void,
    pub(crate) _pad2: [u8; 32],
    pub(crate) clock_task: u64,  // cacheline-aligned at 2560
    pub(crate) clock_pelt: u64,        // 2568
    pub(crate) clock: u64,             // 2576
    pub(crate) lost_idle_time: c_ulong, // 2584
    pub(crate) clock_update_flags: c_uint, // 2592
    pub(crate) _pad3: c_uint,
    pub(crate) clock_pelt_idle: u64,   // 2600
    pub(crate) clock_idle: u64,        // 2608
    pub(crate) last_seen_need_resched_ns: u64, // 2616
    pub(crate) ticks_without_resched: c_int,   // 2624
    pub(crate) _pad4: c_int,
    pub(crate) rd: *mut RootDomain,    // 2632
    pub(crate) sd: *mut bindings::sched_domain, // 2640
    pub(crate) balance_callback: *mut c_void,   // 2648
    pub(crate) nohz_idle_balance: u8,  // 2656
    pub(crate) idle_balance: u8,       // 2657
    pub(crate) _pad5: [u8; 6],
    pub(crate) misfit_task_load: c_ulong, // 2664
    pub(crate) active_balance: c_int,  // 2672
    pub(crate) push_cpu: c_int,        // 2676
    pub(crate) active_balance_work: CpuStopWorkBlob, // 2680..2728
    pub(crate) cpu: c_int,             // 2728
    pub(crate) online: c_int,          // 2732
    pub(crate) cfs_tasks: bindings::list_head, // 2736
    pub(crate) avg_rt: bindings::sched_avg,    // 2752
    pub(crate) avg_dl: bindings::sched_avg,    // 2816
    pub(crate) idle_stamp: u64,        // 2880
    pub(crate) avg_idle: u64,          // 2888
    pub(crate) max_idle_balance_cost: u64, // 2896
    pub(crate) hotplug_wait: RcuwaitBlob, // 2904
    pub(crate) calc_load_update: c_ulong, // 2912
    pub(crate) calc_load_active: c_long,  // 2920
    pub(crate) nr_pinned: c_uint,      // 2928
    pub(crate) push_busy: c_uint,      // 2932
    pub(crate) push_work: CpuStopWorkBlob, // 2936..2984
    pub(crate) scratch_mask: CpumaskVar,  // 2984
    pub(crate) nr_iowait: c_int,       // 2992
    pub(crate) _pad6: [u8; 12],
}

const _: () = assert!(core::mem::size_of::<RunqueueMirror>() == 3008);
const _: () = assert!(core::mem::align_of::<RunqueueMirror>() == 64);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nr_running) == 0);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, ttwu_pending) == 4);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cpu_capacity) == 8);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, curr) == 16);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, idle) == 24);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nr_switches) == 64);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, __lock) == 72);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cfs) == 128);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, rt) == 384);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, dl) == 2048);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cpu_epoch_lock) == 2176);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cpu_runtime) == 2184);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cpu_epoch) == 2192);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cpu_epoch_next) == 2200);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, fair_server) == 2208);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nr_pref_llc_running) == 2472);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nr_llc_running) == 2476);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nr_uninterruptible) == 2480);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, dl_server) == 2488);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, stop) == 2496);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, next_class) == 2504);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, next_balance) == 2512);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, prev_mm) == 2520);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, clock_task) == 2560);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, clock_pelt) == 2568);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, clock) == 2576);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, lost_idle_time) == 2584);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, clock_update_flags) == 2592);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, clock_pelt_idle) == 2600);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, clock_idle) == 2608);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, last_seen_need_resched_ns) == 2616);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, ticks_without_resched) == 2624);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, rd) == 2632);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, sd) == 2640);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, balance_callback) == 2648);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nohz_idle_balance) == 2656);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, idle_balance) == 2657);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, misfit_task_load) == 2664);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, active_balance) == 2672);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, push_cpu) == 2676);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cpu) == 2728);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, online) == 2732);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, cfs_tasks) == 2736);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, avg_rt) == 2752);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, avg_dl) == 2816);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, idle_stamp) == 2880);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, avg_idle) == 2888);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, max_idle_balance_cost) == 2896);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, hotplug_wait) == 2904);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, calc_load_update) == 2912);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, calc_load_active) == 2920);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nr_pinned) == 2928);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, push_busy) == 2932);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, scratch_mask) == 2984);
const _: () = assert!(core::mem::offset_of!(RunqueueMirror, nr_iowait) == 2992);

unsafe extern "C" {
    static __cpu_possible_mask: bindings::cpumask;
    static nr_cpu_ids: c_uint;
    static __per_cpu_offset: [c_ulong; NR_CPUS];
    /// Upstream `DECLARE_PER_CPU(struct rq, runqueues)` — owned by core.o,
    /// imported here as the execution-environment shared runqueue array.
    static runqueues: c_void;
}

/// Read the possible-mask word — NR_CPUS=2 single-word cpumask composition.
pub(crate) fn cpumask_possible_word() -> c_ulong {
    // SAFETY: valid kernel-lifetime mask storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__cpu_possible_mask).cast::<c_ulong>()) }
}

/// Read nr_cpu_ids.
pub(crate) fn nr_cpu_ids_read() -> usize {
    // SAFETY: valid kernel-lifetime storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as usize }
}

/// `__per_cpu_offset[cpu]` read — the per-CPU base offset table.
///
/// # Safety
///
/// `cpu` must be a possible CPU.
#[inline(always)]
pub(crate) unsafe fn per_cpu_offset_read(cpu: c_int) -> c_ulong {
    // SAFETY: cpu validity is the caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__per_cpu_offset[cpu as usize])) }
}

/// `cpu_rq(cpu)` — the per-CPU runqueue address composition:
/// runqueues percpu base plus __per_cpu_offset[cpu].
///
/// # Safety
///
/// `cpu` must be a possible CPU.
#[inline(always)]
pub(crate) unsafe fn cpu_rq(cpu: c_int) -> *mut RunqueueMirror {
    // SAFETY: cpu validity is the caller contract.
    unsafe {
        let off = per_cpu_offset_read(cpu);
        let base = core::ptr::addr_of!(runqueues) as usize;
        base.wrapping_add(off as usize) as *mut RunqueueMirror
    }
}

/// `this_rq()` — the current-CPU runqueue via %gs:this_cpu_off.
#[inline(always)]
pub(crate) fn this_rq() -> *mut RunqueueMirror {
    let off = this_cpu_off_read();
    let base = core::ptr::addr_of!(runqueues) as usize;
    base.wrapping_add(off as usize) as *mut RunqueueMirror
}
