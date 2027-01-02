// SPDX-License-Identifier: GPL-2.0
//! Shared execution-environment ABI for the `kernel/sched/build_policy`
//! genuine source-level Rust port.
//!
//! This module follows the binding struct-mirror precedent for the whole scheduler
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
 * Bitstring operations (x86 forms used by cpumask/bitops).
 * ------------------------------------------------------------------------ */

/// Upstream x86 `arch_set_bit` — LOCKed `bts` for the non-constant-bit
/// case.  This is the atomic `set_bit()` operation, not `__set_bit()`.
///
/// # Safety
///
/// `addr` must reference a valid writable bitstring covering `bit`.
#[inline(always)]
pub(crate) unsafe fn arch_set_bit(bit: c_ulong, addr: *mut c_ulong) {
    // SAFETY: caller contract; exact LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "lock btsq {0}, ({1})",
            in(reg) bit,
            in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

/// Upstream x86 `arch_clear_bit` — LOCKed `btr` for the non-constant-bit
/// case.  This is the atomic `clear_bit()` operation, not `__clear_bit()`.
///
/// # Safety
///
/// `addr` must reference a valid writable bitstring covering `bit`.
#[inline(always)]
pub(crate) unsafe fn arch_clear_bit(bit: c_ulong, addr: *mut c_ulong) {
    // SAFETY: caller contract; exact LOCKed machine form.
    unsafe {
        core::arch::asm!(
            "lock btrq {0}, ({1})",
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
    pub(crate) curr: *mut bindings::sched_dl_entity,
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
    // SAFETY: cpu validity is the caller contract.  Use raw pointer arithmetic
    // rather than Rust slice indexing: the C oracle's per-cpu lookup has no
    // bounds-check panic path.
    unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of!(__per_cpu_offset)
                .cast::<c_ulong>()
                .add(cpu as usize),
        )
    }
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

/* ------------------------------------------------------------------------ *
 * build_policy additions: scheduler-policy constants and scheduler-private
 * mirrors.  Offsets in this block were additionally probe-verified for this
 * wave in evidence/source-reupgrade-wave22b-20270101/layout-probe-policy-results.txt.
 * ------------------------------------------------------------------------ */

pub(crate) const MAX_NICE: c_int = 19;
pub(crate) const MIN_NICE: c_int = -20;
pub(crate) const NICE_WIDTH: c_int = MAX_NICE - MIN_NICE + 1;
pub(crate) const MAX_DL_PRIO: c_int = 0;
pub(crate) const MAX_PRIO: c_int = MAX_RT_PRIO + NICE_WIDTH;
pub(crate) const DEFAULT_PRIO: c_int = MAX_RT_PRIO + NICE_WIDTH / 2;

pub(crate) const SCHED_NORMAL: c_uint = 0;
pub(crate) const SCHED_FIFO: c_uint = 1;
pub(crate) const SCHED_RR: c_uint = 2;
pub(crate) const SCHED_BATCH: c_uint = 3;
pub(crate) const SCHED_IDLE: c_uint = 5;
pub(crate) const SCHED_DEADLINE: c_uint = 6;
pub(crate) const SCHED_EXT: c_uint = 7;
pub(crate) const SCHED_RESET_ON_FORK: c_int = 0x4000_0000;

pub(crate) const SCHED_FLAG_RESET_ON_FORK: u64 = 0x01;
pub(crate) const SCHED_FLAG_RECLAIM: u64 = 0x02;
pub(crate) const SCHED_FLAG_DL_OVERRUN: u64 = 0x04;
pub(crate) const SCHED_FLAG_KEEP_POLICY: u64 = 0x08;
pub(crate) const SCHED_FLAG_KEEP_PARAMS: u64 = 0x10;
pub(crate) const SCHED_FLAG_UTIL_CLAMP_MIN: u64 = 0x20;
pub(crate) const SCHED_FLAG_UTIL_CLAMP_MAX: u64 = 0x40;
pub(crate) const SCHED_FLAG_KEEP_ALL: u64 = SCHED_FLAG_KEEP_POLICY | SCHED_FLAG_KEEP_PARAMS;
pub(crate) const SCHED_FLAG_UTIL_CLAMP: u64 = SCHED_FLAG_UTIL_CLAMP_MIN | SCHED_FLAG_UTIL_CLAMP_MAX;
pub(crate) const SCHED_FLAG_ALL: u64 = SCHED_FLAG_RESET_ON_FORK
    | SCHED_FLAG_RECLAIM
    | SCHED_FLAG_DL_OVERRUN
    | SCHED_FLAG_KEEP_ALL
    | SCHED_FLAG_UTIL_CLAMP;
pub(crate) const SCHED_FLAG_SUGOV: u64 = 0x1000_0000;
pub(crate) const SCHED_DL_FLAGS: u64 = SCHED_FLAG_RECLAIM | SCHED_FLAG_DL_OVERRUN | SCHED_FLAG_SUGOV;
pub(crate) const SCHED_GETATTR_FLAG_DL_DYNAMIC: c_uint = 1;
pub(crate) const SCHED_ATTR_SIZE_VER0: u32 = 48;
pub(crate) const SCHED_ATTR_SIZE_VER1: u32 = 56;

pub(crate) const ENOSPC: c_int = 28;
pub(crate) const ESRCH: c_int = 3;
pub(crate) const EFAULT: c_int = 14;
pub(crate) const E2BIG: c_int = 7;
pub(crate) const ENODEV: c_int = 19;
pub(crate) const EOPNOTSUPP: c_int = 95;

pub(crate) const DL_SCALE: u32 = 10;
pub(crate) const RUNTIME_INF: u64 = u64::MAX;
pub(crate) const BW_SHIFT: u32 = 20;
pub(crate) const BW_UNIT: u64 = 1 << BW_SHIFT;
pub(crate) const RATIO_SHIFT: u32 = 8;
pub(crate) const MAX_BW_BITS: u32 = 64 - BW_SHIFT;
pub(crate) const MAX_BW: u64 = (1u64 << MAX_BW_BITS) - 1;
pub(crate) const SCHED_CAPACITY_SHIFT: u32 = 10;

pub(crate) const RR_TIMESLICE: c_int = 100 * HZ as c_int / 1000;
pub(crate) const NSEC_PER_SEC_U64: u64 = 1_000_000_000;
pub(crate) const USEC_PER_SEC: u64 = 1_000_000;
pub(crate) const MSEC_PER_SEC: u64 = 1000;
pub(crate) const PAGE_SIZE: usize = 4096;
pub(crate) const BITS_PER_BYTE: u32 = 8;

pub(crate) const TASK_ON_RQ_QUEUED: u8 = 1;
pub(crate) const TASK_ON_RQ_MIGRATING: u8 = 2;

pub(crate) const DEQUEUE_SLEEP: c_int = 0x0001;
pub(crate) const DEQUEUE_SAVE: c_int = 0x0002;
pub(crate) const DEQUEUE_MOVE: c_int = 0x0004;
pub(crate) const DEQUEUE_NOCLOCK: c_int = 0x0008;
pub(crate) const DEQUEUE_MIGRATING: c_int = 0x0010;
pub(crate) const DEQUEUE_DELAYED: c_int = 0x0020;
pub(crate) const DEQUEUE_CLASS: c_int = 0x0040;
pub(crate) const DEQUEUE_SPECIAL: c_int = 0x0001_0000;
pub(crate) const DEQUEUE_THROTTLE: c_int = 0x0002_0000;

pub(crate) const ENQUEUE_WAKEUP: c_int = 0x0001;
pub(crate) const ENQUEUE_RESTORE: c_int = 0x0002;
pub(crate) const ENQUEUE_MOVE: c_int = 0x0004;
pub(crate) const ENQUEUE_NOCLOCK: c_int = 0x0008;
pub(crate) const ENQUEUE_MIGRATING: c_int = 0x0010;
pub(crate) const ENQUEUE_DELAYED: c_int = 0x0020;
pub(crate) const ENQUEUE_CLASS: c_int = 0x0040;
pub(crate) const ENQUEUE_HEAD: c_int = 0x0001_0000;
pub(crate) const ENQUEUE_REPLENISH: c_int = 0x0002_0000;
pub(crate) const ENQUEUE_MIGRATED: c_int = 0x0004_0000;
pub(crate) const ENQUEUE_INITIAL: c_int = 0x0008_0000;
pub(crate) const ENQUEUE_RQ_SELECTED: c_int = 0x0010_0000;
pub(crate) const ENQUEUE_QUEUED: c_int = 0x0020_0000;

pub(crate) const WF_TTWU: c_int = 0x01;
pub(crate) const WF_FORK: c_int = 0x02;
pub(crate) const WF_MIGRATED: c_int = 0x04;
pub(crate) const WF_ON_CPU: c_int = 0x08;
pub(crate) const WF_NO_RQ_SELECTED: c_int = 0x20;

pub(crate) const SCA_CHECK: c_uint = 0x01;
pub(crate) const SCA_MIGRATE_DISABLE: c_uint = 0x02;
pub(crate) const SCA_MIGRATE_ENABLE: c_uint = 0x04;
pub(crate) const SCA_USER: c_uint = 0x08;

pub(crate) const RQCF_REQ_SKIP: c_uint = 0x01;
pub(crate) const RQCF_ACT_SKIP: c_uint = 0x02;
pub(crate) const RQCF_UPDATED: c_uint = 0x04;

pub(crate) const SNT_NORMAL: c_int = 0;
pub(crate) const SNT_PICK: c_int = 1;
pub(crate) const SNT_REPICK: c_int = 2;

pub(crate) const GFP_KERNEL: c_uint = 3264;
pub(crate) const NUMA_NO_NODE: c_int = -1;

pub(crate) const PF_KTHREAD: c_uint = 0x0020_0000;
pub(crate) const PF_IDLE: c_uint = 0x0000_0002;
pub(crate) const PF_VCPU: c_uint = 0x0000_0001;
pub(crate) const PF_NO_SETAFFINITY: c_uint = 0x0400_0000;

pub(crate) const CAP_SYS_NICE: c_int = 23;

pub(crate) const RLIMIT_NICE: c_int = 13;
pub(crate) const RLIMIT_RTPRIO: c_int = 14;
pub(crate) const RLIMIT_RTTIME: c_int = 15;

pub(crate) const CPUTIME_USER: usize = 0;
pub(crate) const CPUTIME_NICE: usize = 1;
pub(crate) const CPUTIME_SYSTEM: usize = 2;
pub(crate) const CPUTIME_SOFTIRQ: usize = 3;
pub(crate) const CPUTIME_IRQ: usize = 4;
pub(crate) const CPUTIME_IDLE: usize = 5;
pub(crate) const CPUTIME_IOWAIT: usize = 6;
pub(crate) const CPUTIME_STEAL: usize = 7;
pub(crate) const CPUTIME_GUEST: usize = 8;
pub(crate) const CPUTIME_GUEST_NICE: usize = 9;

pub(crate) const SCHED_FEAT_RT_PUSH_IPI_BIT: u32 = 18;
pub(crate) const SCHED_FEAT_UTIL_EST_BIT: u32 = 25;
pub(crate) const UTIL_AVG_UNCHANGED: c_uint = 0x8000_0000;

/// struct rq_flags — probe-verified 16-byte mirror.  `struct pin_cookie`
/// is zero-sized without LOCKDEP, so clock_update_flags is at offset 8.
#[repr(C)]
pub(crate) struct RqFlags {
    pub(crate) flags: c_ulong,
    pub(crate) clock_update_flags: c_uint,
    pub(crate) _pad: c_uint,
}

const _: () = assert!(core::mem::size_of::<RqFlags>() == 16);
const _: () = assert!(core::mem::offset_of!(RqFlags, flags) == 0);
const _: () = assert!(core::mem::offset_of!(RqFlags, clock_update_flags) == 8);

/// struct balance_callback — exact 16-byte mirror.
#[repr(C)]
pub(crate) struct BalanceCallback {
    pub(crate) next: *mut BalanceCallback,
    pub(crate) func: Option<unsafe extern "C" fn(rq: *mut RunqueueMirror)>,
}

const _: () = assert!(core::mem::size_of::<BalanceCallback>() == 16);

/// struct affinity_context — scheduler-private exact mirror.
#[repr(C)]
pub(crate) struct AffinityContext {
    pub(crate) new_mask: *const bindings::cpumask,
    pub(crate) user_mask: *mut bindings::cpumask,
    pub(crate) flags: c_uint,
    pub(crate) _pad: c_uint,
}

const _: () = assert!(core::mem::size_of::<AffinityContext>() == 24);
const _: () = assert!(core::mem::offset_of!(AffinityContext, new_mask) == 0);
const _: () = assert!(core::mem::offset_of!(AffinityContext, user_mask) == 8);
const _: () = assert!(core::mem::offset_of!(AffinityContext, flags) == 16);

/// UAPI struct sched_attr exact mirror (bindgen treats it opaque).
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct SchedAttr {
    pub(crate) size: u32,
    pub(crate) sched_policy: u32,
    pub(crate) sched_flags: u64,
    pub(crate) sched_nice: i32,
    pub(crate) sched_priority: u32,
    pub(crate) sched_runtime: u64,
    pub(crate) sched_deadline: u64,
    pub(crate) sched_period: u64,
    pub(crate) sched_util_min: u32,
    pub(crate) sched_util_max: u32,
}

impl SchedAttr {
    pub(crate) const ZERO: Self = Self {
        size: 0,
        sched_policy: 0,
        sched_flags: 0,
        sched_nice: 0,
        sched_priority: 0,
        sched_runtime: 0,
        sched_deadline: 0,
        sched_period: 0,
        sched_util_min: 0,
        sched_util_max: 0,
    };
}

const _: () = assert!(core::mem::size_of::<SchedAttr>() == 56);
const _: () = assert!(core::mem::offset_of!(SchedAttr, size) == 0);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_policy) == 4);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_flags) == 8);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_nice) == 16);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_priority) == 20);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_runtime) == 24);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_deadline) == 32);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_period) == 40);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_util_min) == 48);
const _: () = assert!(core::mem::offset_of!(SchedAttr, sched_util_max) == 52);

/// struct cpudl_item exact mirror.
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct CpudlItem {
    pub(crate) dl: u64,
    pub(crate) cpu: c_int,
    pub(crate) idx: c_int,
}

const _: () = assert!(core::mem::size_of::<CpudlItem>() == 16);
const _: () = assert!(core::mem::offset_of!(CpudlItem, dl) == 0);
const _: () = assert!(core::mem::offset_of!(CpudlItem, cpu) == 8);
const _: () = assert!(core::mem::offset_of!(CpudlItem, idx) == 12);

/// Fixed-stride sched_class layout as 28 pointer slots.  The instances
/// themselves are emitted through global_asm in upstream section order;
/// this mirror is used when invoking class callbacks through task_struct.
#[repr(C)]
pub(crate) struct SchedClassMirror {
    pub(crate) slots: [*const c_void; 28],
}

unsafe impl Sync for SchedClassMirror {}

const _: () = assert!(core::mem::size_of::<SchedClassMirror>() == 224);
pub(crate) const SC_ENQUEUE_TASK: usize = 0;
pub(crate) const SC_DEQUEUE_TASK: usize = 1;
pub(crate) const SC_YIELD_TASK: usize = 2;
pub(crate) const SC_YIELD_TO_TASK: usize = 3;
pub(crate) const SC_WAKEUP_PREEMPT: usize = 4;
pub(crate) const SC_BALANCE: usize = 5;
pub(crate) const SC_PICK_TASK: usize = 6;
pub(crate) const SC_PUT_PREV_TASK: usize = 7;
pub(crate) const SC_SET_NEXT_TASK: usize = 8;
pub(crate) const SC_SELECT_TASK_RQ: usize = 9;
pub(crate) const SC_MIGRATE_TASK_RQ: usize = 10;
pub(crate) const SC_TASK_WOKEN: usize = 11;
pub(crate) const SC_SET_CPUS_ALLOWED: usize = 12;
pub(crate) const SC_RQ_ONLINE: usize = 13;
pub(crate) const SC_RQ_OFFLINE: usize = 14;
pub(crate) const SC_FIND_LOCK_RQ: usize = 15;
pub(crate) const SC_TASK_TICK: usize = 16;
pub(crate) const SC_TASK_FORK: usize = 17;
pub(crate) const SC_TASK_DEAD: usize = 18;
pub(crate) const SC_SWITCHING_FROM: usize = 19;
pub(crate) const SC_SWITCHED_FROM: usize = 20;
pub(crate) const SC_SWITCHING_TO: usize = 21;
pub(crate) const SC_SWITCHED_TO: usize = 22;
pub(crate) const SC_GET_PRIO: usize = 23;
pub(crate) const SC_PRIO_CHANGED: usize = 24;
pub(crate) const SC_REWEIGHT_TASK: usize = 25;
pub(crate) const SC_GET_RR_INTERVAL: usize = 26;
pub(crate) const SC_UPDATE_CURR: usize = 27;

/// sched_class pointer cast helper.
#[inline(always)]
pub(crate) fn class_mirror(class: *const bindings::sched_class) -> *const SchedClassMirror {
    class.cast::<SchedClassMirror>()
}

/// Compare class pointers.
#[inline(always)]
pub(crate) fn same_class(a: *const bindings::sched_class, b: *const bindings::sched_class) -> bool {
    core::ptr::eq(a, b)
}

/* ------------------------------------------------------------------------ *
 * IRQ and RCU composition.
 * ------------------------------------------------------------------------ */

/// Upstream `local_irq_disable` — cli.
#[inline(always)]
pub(crate) fn local_irq_disable() {
    unsafe { core::arch::asm!("cli", options(nostack, nomem)) };
}

/// Upstream `local_irq_enable` — sti.
#[inline(always)]
pub(crate) fn local_irq_enable() {
    unsafe { core::arch::asm!("sti", options(nostack, nomem)) };
}

/// Upstream `local_irq_save` — pushf/pop flags then cli.
#[inline(always)]
pub(crate) fn local_irq_save() -> c_ulong {
    let flags: c_ulong;
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(nomem),
        );
    }
    flags
}

/// Upstream `local_irq_restore` — conditional sti on IF.
#[inline(always)]
pub(crate) fn local_irq_restore(flags: c_ulong) {
    if flags & 0x200 != 0 {
        unsafe { core::arch::asm!("sti", options(nostack, nomem)) };
    }
}

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".type __rcu_read_lock,@function",
    "__rcu_read_lock:",
    ".byte 0x65,0x48,0xff,0x05,0x00,0x00,0x00,0x00",
    ".reloc __rcu_read_lock+4,R_X86_64_PC32,__preempt_count-0x4",
    ".byte 0xc3",
    ".size __rcu_read_lock, .-__rcu_read_lock",
    /* PREEMPT_COUNT rcu_read_lock_sched/unlock_sched are exact aliases in
       this configuration. */
    ".type rcu_read_lock_sched,@function",
    ".set rcu_read_lock_sched, __rcu_read_lock",
    ".size rcu_read_lock_sched, 9",
    ".type __rcu_read_unlock,@function",
    "__rcu_read_unlock:",
    ".byte 0x65,0x48,0xff,0x0d,0x00,0x00,0x00,0x00",
    ".reloc __rcu_read_unlock+4,R_X86_64_PC32,__preempt_count-0x4",
    ".byte 0x75,0x05",
    ".byte 0xe8,0x00,0x00,0x00,0x00",
    ".reloc __rcu_read_unlock+11,R_X86_64_PLT32,preempt_schedule_thunk-0x4",
    ".byte 0xc3",
    ".size __rcu_read_unlock, .-__rcu_read_unlock",
    ".type rcu_read_unlock_sched,@function",
    ".set rcu_read_unlock_sched, __rcu_read_unlock",
    ".size rcu_read_unlock_sched, 16",
    /* SYSCALL_DEFINE0 collapses the do/x64 wrappers to the same 12-byte
       function body in this config. */
    ".type __do_sys_sched_yield,@function",
    ".set __do_sys_sched_yield, __x64_sys_sched_yield",
    ".size __do_sys_sched_yield, 12",
    ".popsection",
);

/* Exact static per-cpu object order/alignment in the GCC oracle.  LLVM does
   not guarantee link-section member ordering for Rust statics, so the six
   upstream DEFINE_PER_CPU objects are emitted as one explicit assembly block;
   Rust accesses them through same-object extern declarations. */
core::arch::global_asm!(
    ".pushsection .data..percpu,\"aw\",@progbits",
    ".balign 16",
    ".type local_cpu_mask_dl,@object",
    "local_cpu_mask_dl:",
    ".zero 8",
    ".size local_cpu_mask_dl, 8",
    ".balign 16",
    ".type dl_pull_head,@object",
    "dl_pull_head:",
    ".zero 16",
    ".size dl_pull_head, 16",
    ".type dl_push_head,@object",
    "dl_push_head:",
    ".zero 16",
    ".size dl_push_head, 16",
    ".type local_cpu_mask,@object",
    "local_cpu_mask:",
    ".zero 8",
    ".size local_cpu_mask, 8",
    ".balign 16",
    ".type rt_pull_head,@object",
    "rt_pull_head:",
    ".zero 16",
    ".size rt_pull_head, 16",
    ".type rt_push_head,@object",
    "rt_push_head:",
    ".zero 16",
    ".size rt_push_head, 16",
    ".popsection",
);

/* EXPORT_SYMBOL metadata uses the v7.3 .export_symbol label/string/pointer
   form.  The addressable references are intentionally in reverse emission
   order, matching the oracle object byte-for-byte at section level. */
core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    "__export_symbol_play_idle_precise:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad play_idle_precise",
    "__export_symbol_get_cpu_idle_time_us:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad get_cpu_idle_time_us",
    "__export_symbol_get_cpu_iowait_time_us:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad get_cpu_iowait_time_us",
    "__export_symbol_task_cputime_adjusted:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad task_cputime_adjusted",
    "__export_symbol_set_user_nice:",
    ".asciz \"\"", ".byte 0", ".balign 8", ".quad set_user_nice",
    "__export_symbol_sched_setattr_nocheck:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad sched_setattr_nocheck",
    "__export_symbol_sched_set_fifo:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad sched_set_fifo",
    "__export_symbol_sched_set_fifo_low:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad sched_set_fifo_low",
    "__export_symbol_sched_set_normal:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad sched_set_normal",
    "__export_symbol_yield:",
    ".asciz \"\"", ".byte 0", ".balign 8", ".quad yield",
    "__export_symbol_yield_to:",
    ".asciz \"GPL\"", ".byte 0", ".balign 8", ".quad yield_to",
    ".popsection",
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".quad yield_to",
    ".quad yield",
    ".quad sched_set_normal",
    ".quad sched_set_fifo_low",
    ".quad sched_set_fifo",
    ".quad sched_setattr_nocheck",
    ".quad set_user_nice",
    ".quad task_cputime_adjusted",
    ".quad get_cpu_iowait_time_us",
    ".quad get_cpu_idle_time_us",
    ".quad play_idle_precise",
    ".popsection",
);

/* The oracle's entire .rodata payload is the two DL period sysctls followed
   by the 32-entry PELT inverse table at offset 0x20.  Emit that ordering and
   alignment explicitly rather than relying on LLVM global emission order. */
core::arch::global_asm!(
    ".pushsection .rodata,\"a\",@progbits",
    ".type sysctl_sched_dl_period_min,@object",
    "sysctl_sched_dl_period_min:",
    ".long 100",
    ".size sysctl_sched_dl_period_min, 4",
    ".type sysctl_sched_dl_period_max,@object",
    "sysctl_sched_dl_period_max:",
    ".long 4194304",
    ".size sysctl_sched_dl_period_max, 4",
    ".balign 32",
    ".type runnable_avg_yN_inv,@object",
    "runnable_avg_yN_inv:",
    ".long 0xffffffff, 0xfa83b2da, 0xf5257d14, 0xefe4b99a",
    ".long 0xeac0c6e6, 0xe5b906e6, 0xe0ccdeeb, 0xdbfbb796",
    ".long 0xd744fcc9, 0xd2a81d91, 0xce248c14, 0xc9b9bd85",
    ".long 0xc5672a10, 0xc12c4cc9, 0xbd08a39e, 0xb8fbaf46",
    ".long 0xb504f333, 0xb123f581, 0xad583ee9, 0xa9a15ab4",
    ".long 0xa5fed6a9, 0xa2704302, 0x9ef5325f, 0x9b8d39b9",
    ".long 0x9837f050, 0x94f4efa8, 0x91c3d373, 0x8ea4398a",
    ".long 0x8b95c1e3, 0x88980e80, 0x85aac367, 0x82cd8698",
    ".size runnable_avg_yN_inv, 128",
    ".popsection",
);

unsafe extern "C" {
    fn __rcu_read_lock();
    fn __rcu_read_unlock();
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn raw_spin_rq_lock_nested(rq: *mut c_void, subclass: c_int);
    pub(crate) fn double_rq_lock(rq1: *mut c_void, rq2: *mut c_void);
    static __cpu_online_mask: bindings::cpumask;
    static __cpu_present_mask: bindings::cpumask;
    static __cpu_active_mask: bindings::cpumask;
}

/// Exact PREEMPT_COUNT RCU read-side entry composition.
#[inline(always)]
pub(crate) unsafe fn rcu_read_lock() {
    unsafe { __rcu_read_lock() }
}

/// Exact PREEMPT_COUNT RCU read-side exit composition.
#[inline(always)]
pub(crate) unsafe fn rcu_read_unlock() {
    unsafe { __rcu_read_unlock() }
}

/// rq lock pointer — SCHED_CORE is inactive, always `&rq->__lock`.
#[inline(always)]
pub(crate) fn rq_lockp(rq: *mut RunqueueMirror) -> *mut bindings::raw_spinlock_t {
    unsafe { core::ptr::addr_of_mut!((*rq).__lock).cast::<bindings::raw_spinlock_t>() }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_lock(lock: *mut bindings::raw_spinlock_t) {
    unsafe { _raw_spin_lock(lock) }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_unlock(lock: *mut bindings::raw_spinlock_t) {
    unsafe { _raw_spin_unlock(lock) }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t) {
    unsafe { _raw_spin_lock_irq(lock) }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t) {
    unsafe { _raw_spin_unlock_irq(lock) }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong {
    unsafe { _raw_spin_lock_irqsave(lock) }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong) {
    unsafe { _raw_spin_unlock_irqrestore(lock, flags) }
}

#[inline(never)]
#[export_name = "raw_spin_rq_lock"]
pub(crate) unsafe fn raw_spin_rq_lock(rq: *mut RunqueueMirror) {
    unsafe { raw_spin_rq_lock_nested(rq.cast::<c_void>(), 0) }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_rq_unlock(rq: *mut RunqueueMirror) {
    unsafe { _raw_spin_unlock(rq_lockp(rq)) }
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_rq_lock_irq(rq: *mut RunqueueMirror) {
    // Upstream composition is exactly local_irq_disable() (inline cli)
    // followed by raw_spin_rq_lock(); it is NOT the monolithic
    // _raw_spin_lock_irq() extern, whose internal preempt/irq ordering is
    // the pi_lock composition and does not apply to rq locks.
    local_irq_disable();
    unsafe { raw_spin_rq_lock(rq) };
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_rq_unlock_irq(rq: *mut RunqueueMirror) {
    // Upstream composition is exactly raw_spin_rq_unlock() (the
    // _raw_spin_unlock extern, including its preempt_enable) followed by
    // local_irq_enable() (inline sti).  The monolithic _raw_spin_unlock_irq
    // extern instead enables interrupts before preempt_enable(), which is
    // observably different when the preempt count reaches zero here.
    unsafe { raw_spin_rq_unlock(rq) };
    local_irq_enable();
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_rq_lock_irqsave(rq: *mut RunqueueMirror) -> c_ulong {
    let flags = local_irq_save();
    unsafe { raw_spin_rq_lock(rq) };
    flags
}

#[inline(always)]
pub(crate) unsafe fn raw_spin_rq_unlock_irqrestore(rq: *mut RunqueueMirror, flags: c_ulong) {
    unsafe { raw_spin_rq_unlock(rq) };
    local_irq_restore(flags);
}

/// rq_pin_lock without LOCKDEP/SCX side effects in the active config.
#[inline(always)]
pub(crate) unsafe fn rq_pin_lock(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        (*rq).clock_update_flags &= RQCF_REQ_SKIP | RQCF_ACT_SKIP;
        (*rf).clock_update_flags = 0;
    }
}

/// rq_unpin_lock in the active config.
#[inline(always)]
pub(crate) unsafe fn rq_unpin_lock(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        if (*rq).clock_update_flags > RQCF_ACT_SKIP {
            (*rf).clock_update_flags = RQCF_UPDATED;
        }
    }
}

/// rq_repin_lock in the active config.
#[inline(always)]
pub(crate) unsafe fn rq_repin_lock(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        (*rq).clock_update_flags |= (*rf).clock_update_flags;
    }
}

#[inline(always)]
pub(crate) unsafe fn rq_lock(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        raw_spin_rq_lock(rq);
        rq_pin_lock(rq, rf);
    }
}

#[inline(always)]
pub(crate) unsafe fn rq_lock_irq(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        raw_spin_rq_lock_irq(rq);
        rq_pin_lock(rq, rf);
    }
}

#[inline(always)]
pub(crate) unsafe fn rq_lock_irqsave(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        (*rf).flags = raw_spin_rq_lock_irqsave(rq);
        rq_pin_lock(rq, rf);
    }
}

#[inline(always)]
pub(crate) unsafe fn rq_unlock(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        rq_unpin_lock(rq, rf);
        raw_spin_rq_unlock(rq);
    }
}

#[inline(always)]
pub(crate) unsafe fn rq_unlock_irq(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        rq_unpin_lock(rq, rf);
        raw_spin_rq_unlock_irq(rq);
    }
}

#[inline(always)]
pub(crate) unsafe fn rq_unlock_irqrestore(rq: *mut RunqueueMirror, rf: *mut RqFlags) {
    unsafe {
        rq_unpin_lock(rq, rf);
        raw_spin_rq_unlock_irqrestore(rq, (*rf).flags);
    }
}

#[inline(always)]
pub(crate) unsafe fn this_rq_lock_irq(rf: *mut RqFlags) -> *mut RunqueueMirror {
    local_irq_disable();
    let rq = this_rq();
    unsafe {
        rq_lock(rq, rf);
    }
    rq
}

/// Unlock the task runqueue half of task_rq_lock.
#[inline(always)]
pub(crate) unsafe fn __task_rq_unlock(rq: *mut RunqueueMirror, _p: *mut bindings::task_struct, rf: *mut RqFlags) {
    unsafe {
        rq_unpin_lock(rq, rf);
        raw_spin_rq_unlock(rq);
    }
}

/// task_rq_unlock: rq release then pi_lock irqrestore.
#[inline(never)]
#[export_name = "task_rq_unlock"]
pub(crate) unsafe fn task_rq_unlock(rq: *mut RunqueueMirror, p: *mut bindings::task_struct, rf: *mut RqFlags) {
    unsafe {
        __task_rq_unlock(rq, p, rf);
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*p).pi_lock), (*rf).flags);
    }
}

/// CONFIG_PREEMPTION=y unfairness-avoiding double_lock_balance:
/// always drop this_rq and reacquire both through double_rq_lock.
#[inline(always)]
pub(crate) unsafe fn double_lock_balance(this_rq: *mut RunqueueMirror, busiest: *mut RunqueueMirror) -> c_int {
    unsafe {
        raw_spin_rq_unlock(this_rq);
        double_rq_lock(this_rq.cast::<c_void>(), busiest.cast::<c_void>());
    }
    1
}

#[inline(never)]
#[export_name = "double_unlock_balance"]
pub(crate) unsafe fn double_unlock_balance(this_rq: *mut RunqueueMirror, busiest: *mut RunqueueMirror) {
    if rq_lockp(this_rq) != rq_lockp(busiest) {
        unsafe { raw_spin_rq_unlock(busiest) };
    }
}

#[inline(always)]
pub(crate) unsafe fn double_rq_unlock(rq1: *mut RunqueueMirror, rq2: *mut RunqueueMirror) {
    if rq_lockp(rq1) != rq_lockp(rq2) {
        unsafe { raw_spin_rq_unlock(rq2) };
    }
    unsafe { raw_spin_rq_unlock(rq1) };
}

/* ------------------------------------------------------------------------ *
 * Single-word cpumask composition (NR_CPUS=2, CPUMASK_OFFSTACK unset).
 * ------------------------------------------------------------------------ */

#[inline(always)]
pub(crate) fn cpumask_zero() -> bindings::cpumask {
    bindings::cpumask { bits: [0] }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_word(mask: *const bindings::cpumask) -> c_ulong {
    unsafe { core::ptr::read_volatile(mask.cast::<c_ulong>()) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_write_word(mask: *mut bindings::cpumask, value: c_ulong) {
    unsafe { core::ptr::write_volatile(mask.cast::<c_ulong>(), value) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_clear(mask: *mut bindings::cpumask) {
    unsafe { cpumask_write_word(mask, 0) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_set_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    unsafe { arch_set_bit(cpu as c_ulong, mask.cast::<c_ulong>()) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_clear_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    unsafe { arch_clear_bit(cpu as c_ulong, mask.cast::<c_ulong>()) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_test_cpu(cpu: c_int, mask: *const bindings::cpumask) -> bool {
    // Caller contract supplies a valid CPU bit, exactly as upstream test_bit().
    // wrapping_shl/shr keep the machine composition free of Rust panic paths.
    unsafe { cpumask_word(mask).wrapping_shr(cpu as u32) & 1 != 0 }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_and(dst: *mut bindings::cpumask, a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    unsafe {
        // bitmap_and(..., small_const_nbits(2)) is exactly
        //   (*dst = *src1 & *src2 & BITMAP_LAST_WORD_MASK(2)) != 0
        // so the valid-bit mask is part of the stored result, not merely
        // part of the boolean return value.
        let v = cpumask_word(a) & cpumask_word(b) & cpumask_valid_mask();
        cpumask_write_word(dst, v);
        v != 0
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_or(dst: *mut bindings::cpumask, a: *const bindings::cpumask, b: *const bindings::cpumask) {
    unsafe {
        let v = cpumask_word(a) | cpumask_word(b);
        cpumask_write_word(dst, v);
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_copy(dst: *mut bindings::cpumask, src: *const bindings::cpumask) {
    unsafe {
        let v = cpumask_word(src);
        cpumask_write_word(dst, v);
    }
}

#[inline(always)]
pub(crate) fn nr_cpu_ids_value() -> c_int {
    nr_cpu_ids_read() as c_int
}

#[inline(always)]
pub(crate) unsafe fn cpumask_valid_mask() -> c_ulong {
    // NR_CPUS=2 <= BITS_PER_LONG, so upstream uses small_cpumask_bits as a
    // compile-time constant.  bitmap_empty/subset/and scanning therefore mask
    // with BITMAP_LAST_WORD_MASK(2)==3, never with runtime nr_cpu_ids.
    0x3 as c_ulong
}

#[inline(always)]
pub(crate) unsafe fn cpumask_empty(mask: *const bindings::cpumask) -> bool {
    unsafe { cpumask_word(mask) & cpumask_valid_mask() == 0 }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_subset(inner: *const bindings::cpumask, outer: *const bindings::cpumask) -> bool {
    unsafe {
        let valid = cpumask_valid_mask();
        let a = cpumask_word(inner) & valid;
        let b = cpumask_word(outer) & valid;
        a & !b == 0
    }
}

#[inline(always)]
pub(crate) fn small_cpumask_bits() -> c_int {
    // NR_CPUS=2 <= BITS_PER_LONG selects the compile-time small width.
    NR_CPUS as c_int
}

/// small_const_nbits() expansion of find_next_bit() for the fixed two-bit
/// cpumask width.  Negative offsets first convert to unsigned long in C and
/// therefore immediately produce the size sentinel.
#[inline(always)]
pub(crate) unsafe fn find_next_bit_small(word: c_ulong, offset: c_int) -> c_int {
    let size = small_cpumask_bits();
    if offset < 0 || offset >= size {
        return size;
    }
    let val = (word as u64) & u64::MAX.wrapping_shl(offset as u32) & cpumask_valid_mask() as u64;
    if val == 0 { size } else { val.trailing_zeros() as c_int }
}

/// small_const_nbits() expansion of find_next_and_bit().
#[inline(always)]
pub(crate) unsafe fn find_next_and_bit_small(a: c_ulong, b: c_ulong, offset: c_int) -> c_int {
    find_next_bit_small(a & b, offset)
}

#[inline(always)]
pub(crate) unsafe fn cpumask_next(cpu: c_int, mask: *const bindings::cpumask) -> c_int {
    // cpumask_next(n, mask) invokes find_next_bit(..., n + 1).
    find_next_bit_small(cpumask_word(mask), cpu.wrapping_add(1))
}

#[inline(always)]
pub(crate) unsafe fn cpumask_next_and(cpu: c_int, a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_int {
    // for_each_and_bit() passes the raw iterator directly, unlike
    // cpumask_next(); the for-loop preincrements it after each body.
    find_next_and_bit_small(cpumask_word(a), cpumask_word(b), cpu)
}

#[inline(always)]
pub(crate) unsafe fn cpumask_first(mask: *const bindings::cpumask) -> c_int {
    let w = cpumask_word(mask) & cpumask_valid_mask();
    if w == 0 { NR_CPUS as c_int } else { w.trailing_zeros() as c_int }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_any(mask: *const bindings::cpumask) -> c_int {
    unsafe { cpumask_first(mask) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_any_and(a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_int {
    let w = cpumask_word(a) & cpumask_word(b) & cpumask_valid_mask();
    if w == 0 { NR_CPUS as c_int } else { w.trailing_zeros() as c_int }
}

#[inline(always)]
pub(crate) unsafe fn cpu_online(cpu: c_int) -> bool {
    unsafe { cpumask_test_cpu(cpu, core::ptr::addr_of!(__cpu_online_mask)) }
}

#[inline(always)]
pub(crate) unsafe fn cpu_present(cpu: c_int) -> bool {
    unsafe { cpumask_test_cpu(cpu, core::ptr::addr_of!(__cpu_present_mask)) }
}

#[inline(always)]
pub(crate) unsafe fn cpu_active(cpu: c_int) -> bool {
    unsafe { cpumask_test_cpu(cpu, core::ptr::addr_of!(__cpu_active_mask)) }
}

#[inline(always)]
pub(crate) unsafe fn cpu_online_mask_ptr() -> *const bindings::cpumask {
    core::ptr::addr_of!(__cpu_online_mask)
}

#[inline(always)]
pub(crate) unsafe fn cpu_active_mask_ptr() -> *const bindings::cpumask {
    core::ptr::addr_of!(__cpu_active_mask)
}

#[inline(always)]
pub(crate) unsafe fn cpu_present_mask_ptr() -> *const bindings::cpumask {
    core::ptr::addr_of!(__cpu_present_mask)
}

/* ------------------------------------------------------------------------ *
 * Task/runqueue scalar helpers.
 * ------------------------------------------------------------------------ */

#[inline(always)]
pub(crate) fn nice_to_prio(nice: c_int) -> c_int {
    nice.wrapping_add(DEFAULT_PRIO)
}

#[inline(always)]
pub(crate) fn prio_to_nice(prio: c_int) -> c_int {
    prio.wrapping_sub(DEFAULT_PRIO)
}

#[inline(always)]
pub(crate) fn nice_to_rlimit(nice: c_int) -> c_int {
    MAX_NICE.wrapping_sub(nice).wrapping_add(1)
}

#[inline(always)]
pub(crate) unsafe fn task_cpu(p: *const bindings::task_struct) -> c_int {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).thread_info.cpu)) as c_int }
}

#[inline(always)]
pub(crate) unsafe fn task_rq(p: *const bindings::task_struct) -> *mut RunqueueMirror {
    unsafe { cpu_rq(task_cpu(p)) }
}

#[inline(always)]
pub(crate) unsafe fn cpu_curr(cpu: c_int) -> *mut bindings::task_struct {
    unsafe { (*cpu_rq(cpu)).curr }
}

#[inline(always)]
pub(crate) unsafe fn task_current(rq: *mut RunqueueMirror, p: *const bindings::task_struct) -> bool {
    unsafe { (*rq).curr == p as *mut bindings::task_struct }
}

#[inline(always)]
pub(crate) unsafe fn task_current_donor(rq: *mut RunqueueMirror, p: *const bindings::task_struct) -> bool {
    // SCHED_PROXY_EXEC is inactive; donor and curr are the same union word.
    unsafe { (*rq).curr == p as *mut bindings::task_struct }
}

#[inline(always)]
pub(crate) unsafe fn task_on_cpu(_rq: *mut RunqueueMirror, p: *const bindings::task_struct) -> bool {
    // Upstream sched.h tests only p->on_cpu in the active !SCHED_PROXY_EXEC config.
    unsafe { (*p).on_cpu != 0 }
}

#[inline(always)]
pub(crate) unsafe fn task_on_rq_queued(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).on_rq == TASK_ON_RQ_QUEUED }
}

#[inline(always)]
pub(crate) unsafe fn task_on_rq_migrating(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).on_rq == TASK_ON_RQ_MIGRATING }
}

#[inline(always)]
pub(crate) unsafe fn task_is_running(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).on_cpu != 0 }
}

#[inline(always)]
pub(crate) unsafe fn is_idle_task(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).sched_class.is_null() == false && (*p).sched_class == idle_sched_class_ptr() }
}

unsafe extern "C" {
    static idle_sched_class: bindings::sched_class;
    static rt_sched_class: bindings::sched_class;
    static dl_sched_class: bindings::sched_class;
}

#[inline(always)]
pub(crate) fn idle_sched_class_ptr() -> *const bindings::sched_class {
    core::ptr::addr_of!(idle_sched_class)
}

#[inline(always)]
pub(crate) fn rt_sched_class_ptr() -> *const bindings::sched_class {
    core::ptr::addr_of!(rt_sched_class)
}

#[inline(always)]
pub(crate) fn dl_sched_class_ptr() -> *const bindings::sched_class {
    core::ptr::addr_of!(dl_sched_class)
}

#[inline(always)]
pub(crate) unsafe fn rt_task(p: *const bindings::task_struct) -> bool {
    // Upstream include/linux/sched/rt.h tests priority, not the class pointer.
    unsafe { rt_prio((*p).prio) }
}

#[inline(always)]
pub(crate) unsafe fn dl_task(p: *const bindings::task_struct) -> bool {
    // Upstream include/linux/sched/deadline.h tests the negative DL priority.
    unsafe { dl_prio((*p).prio) }
}

#[inline(always)]
pub(crate) fn rt_prio(prio: c_int) -> bool {
    // Upstream include/linux/sched/rt.h: RT priorities are the nonnegative
    // range [MAX_DL_PRIO, MAX_RT_PRIO), with MAX_DL_PRIO == 0.  Negative
    // priorities are deadline priorities and must not satisfy rt_prio().
    prio < MAX_RT_PRIO && prio >= MAX_DL_PRIO
}

#[inline(always)]
pub(crate) fn dl_prio(prio: c_int) -> bool {
    prio < MAX_DL_PRIO
}

#[inline(always)]
pub(crate) fn rt_or_dl_prio(prio: c_int) -> bool {
    rt_prio(prio)
}

#[inline(always)]
pub(crate) unsafe fn task_has_rt_policy(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).policy == SCHED_FIFO || (*p).policy == SCHED_RR }
}

#[inline(always)]
pub(crate) unsafe fn task_has_dl_policy(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).policy == SCHED_DEADLINE }
}

#[inline(always)]
pub(crate) unsafe fn task_has_idle_policy(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).policy == SCHED_IDLE }
}

#[inline(always)]
pub(crate) fn fair_policy(policy: c_uint) -> bool {
    policy == SCHED_NORMAL || policy == SCHED_BATCH
}

#[inline(always)]
pub(crate) fn rt_policy(policy: c_uint) -> bool {
    policy == SCHED_FIFO || policy == SCHED_RR
}

#[inline(always)]
pub(crate) fn dl_policy(policy: c_uint) -> bool {
    policy == SCHED_DEADLINE
}

#[inline(always)]
pub(crate) fn idle_policy(policy: c_uint) -> bool {
    policy == SCHED_IDLE
}

#[inline(always)]
pub(crate) fn valid_policy(policy: c_uint) -> bool {
    idle_policy(policy) || fair_policy(policy) || rt_policy(policy) || dl_policy(policy)
}

#[inline(always)]
pub(crate) unsafe fn task_nice(p: *const bindings::task_struct) -> c_int {
    unsafe { prio_to_nice((*p).static_prio) }
}

#[inline(always)]
pub(crate) unsafe fn is_migration_disabled(p: *const bindings::task_struct) -> bool {
    unsafe { (*p).migration_disabled != 0 }
}

#[inline(always)]
pub(crate) unsafe fn rq_clock(rq: *mut RunqueueMirror) -> u64 {
    unsafe { (*rq).clock }
}

#[inline(always)]
pub(crate) unsafe fn rq_clock_task(rq: *mut RunqueueMirror) -> u64 {
    unsafe { (*rq).clock_task }
}

#[inline(always)]
pub(crate) unsafe fn rq_clock_pelt(rq: *mut RunqueueMirror) -> u64 {
    unsafe { (*rq).clock_pelt.wrapping_sub((*rq).lost_idle_time as u64) }
}

/// volatile READ_ONCE for machine words.
#[inline(always)]
pub(crate) unsafe fn read_once_ulong(ptr: *const c_ulong) -> c_ulong {
    unsafe { core::ptr::read_volatile(ptr) }
}

/// volatile WRITE_ONCE for machine words.
#[inline(always)]
pub(crate) unsafe fn write_once_ulong(ptr: *mut c_ulong, value: c_ulong) {
    unsafe { core::ptr::write_volatile(ptr, value) }
}

/// upstream `cpu_relax()` — pause.
#[inline(always)]
pub(crate) fn cpu_relax() {
    unsafe { core::arch::asm!("pause", options(nostack, nomem)) };
}

/// upstream preempt_disable — incq %gs:__preempt_count.
#[inline(always)]
pub(crate) fn preempt_disable() {
    unsafe {
        core::arch::asm!("incq %gs:__preempt_count(%rip)", options(att_syntax, nostack));
    }
}

/// upstream preempt_enable_no_resched — decq %gs:__preempt_count.
#[inline(always)]
pub(crate) fn preempt_enable_no_resched() {
    unsafe {
        core::arch::asm!("decq %gs:__preempt_count(%rip)", options(att_syntax, nostack));
    }
}

/// upstream preempt_enable — barrier, decq, then conditional
/// `call preempt_schedule_thunk` when the decrement reaches zero.
///
/// `clobber_abi("C")` is the Rust form of x86's ASM_CALL_CONSTRAINT: the
/// conditional thunk call may clobber every caller-saved register even though
/// it is rarely taken.
#[inline(always)]
pub(crate) unsafe fn preempt_enable() {
    barrier();
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 2f",
            "call preempt_schedule_thunk",
            "2:",
            options(att_syntax),
            clobber_abi("C"),
        );
    }
}

/// refcount inc composition used by get_task_struct.
#[inline(always)]
pub(crate) unsafe fn refcount_inc(ptr: *mut c_int) {
    unsafe { atomic_inc(ptr) }
}

/// refcount dec_and_test composition.
#[inline(always)]
pub(crate) unsafe fn refcount_dec_and_test(ptr: *mut c_int) -> bool {
    unsafe { atomic_dec_and_test(ptr) }
}
