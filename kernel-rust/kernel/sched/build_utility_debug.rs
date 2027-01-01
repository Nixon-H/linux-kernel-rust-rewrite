// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/debug.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! Scheduler debug printing — the CFS rbtree debug output, /proc sched
//! task reporting and the sysrq scheduler dump.
//!
//! Validated active-config composition:
//! - DEBUG_FS unset — every debugfs_create_* call is the ERR_PTR(-ENODEV)
//!   inline stub; the fops tables, seq_operations and open/show/write
//!   implementations they referenced are dead and carry no machine-code
//!   footprint (oracle-verified: no sched_debug_start/next/stop/show, no
//!   sched_feat_* symbols).  sched_init_debug still exists as the
//!   late_initcall body.
//! - SCHEDSTATS unset — schedstat_enabled() is the constant-false inline
//!   and schedstat_val/schedstat_val_or_zero are zero constants; every
//!   guarded print block is dead.
//! - NUMA_BALANCING/CGROUP_SCHED/FAIR_GROUP_SCHED/RT_GROUP_SCHED/
//!   CFS_BANDWIDTH/UCLAMP/SCHED_CORE/SCHED_CLASS_EXT/PREEMPT_DYNAMIC all
//!   unset — the corresponding print lines and debugfs files are absent.
//! - JUMP_LABEL unset — no sched_feat_keys array exists.
//! - LOCKUP_DETECTOR composition: touch_nmi_watchdog and
//!   touch_all_softlockup_watchdogs have no oracle footprint.
//!
//! The oracle inlines print_task/print_rq/print_cpu/sched_debug_header
//! into sysrq_sched_debug_show and the seq_file machinery is dead; this
//! port keeps upstream's function structure with plain calls, which is
//! semantics-identical.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_longlong, c_uint, c_ulong, c_void};

use super::build_utility_abi as abi;

unsafe extern "C" {
    fn seq_printf(m: *mut bindings::seq_file, fmt: *const u8, ...) -> c_int;
    fn _printk(fmt: *const u8, ...) -> c_int;
    fn entity_eligible(cfs_rq: *mut c_void, se: *mut c_void) -> bool;
    fn __pick_root_entity(cfs_rq: *mut c_void) -> *mut c_void;
    fn __pick_first_entity(cfs_rq: *mut c_void) -> *mut c_void;
    fn __pick_last_entity(cfs_rq: *mut c_void) -> *mut c_void;
    fn avg_vruntime(cfs_rq: *mut c_void) -> u64;
    fn print_cfs_stats(m: *mut bindings::seq_file, cpu: c_int);
    fn print_rt_stats(m: *mut bindings::seq_file, cpu: c_int);
    fn print_dl_stats(m: *mut bindings::seq_file, cpu: c_int);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn ktime_get() -> i64;
    fn local_clock() -> u64;
    static cpu_khz: c_uint;
    static jiffies: u64;
    static init_uts_ns: c_void;
    fn strcspn(s: *const u8, reject: *const u8) -> usize;
    static sysctl_sched_features: u64;
    static sysctl_sched_base_slice: c_uint;
    static sysctl_sched_tunable_scaling: c_uint;
    fn ___ratelimit(rs: *mut c_void, func: *const u8) -> c_int;
    fn dump_stack();
    fn __task_pid_nr_ns(task: *mut bindings::task_struct, ns: *mut c_void) -> c_int;
    fn snprintf(buf: *mut u8, size: usize, fmt: *const u8, ...) -> c_int;
    static __cpu_possible_mask: bindings::cpumask;
    static __cpu_online_mask: bindings::cpumask;
    static nr_cpu_ids: c_uint;
}

/// `SEQ_printf` — console/seq_file duplex printing composition.
///
/// # Safety
///
/// Variadic upstream printing contract.
macro_rules! seqp {
    ($m:expr, $($arg:tt)*) => {
        if !$m.is_null() {
            seq_printf($m, $($arg)*)
        } else {
            _printk($($arg)*)
        }
    };
}

/// raw_spin_rq_lock_irqsave composition — the canonical generic irqsave
/// acquire on rq->__lock (probe-verified offset 72).  In the LOCKDEP-unset
/// configuration this is machine-equivalent to the upstream rq variant:
/// local_irq_save then raw spin acquire with preempt disable, exactly the
/// composition kernel/sched/core.c compiles for the out-of-line original.
///
/// # Safety
///
/// Valid rq storage; upsteam locking contract.
#[inline(always)]
unsafe fn raw_spin_rq_lock_irqsave_local(rq: *mut c_void) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { _raw_spin_lock_irqsave((rq as *mut u8).add(72) as *mut bindings::raw_spinlock_t) }
}

/// Unlock counterpart — restore composition.
///
/// # Safety
///
/// Matching lock-held context.
#[inline(always)]
unsafe fn raw_spin_rq_unlock_irqrestore_local(rq: *mut c_void, flags: c_ulong) {
    // SAFETY: caller contract.
    unsafe { _raw_spin_unlock_irqrestore((rq as *mut u8).add(72) as *mut bindings::raw_spinlock_t, flags) }
}

/// Upstream `nsec_high` — sign-aware milliseconds split.
#[inline(never)]
#[export_name = "nsec_high"]
pub(crate) unsafe extern "C" fn nsec_high_impl(mut nsec: u64) -> c_longlong {
    if (nsec as i64) < 0 {
        nsec = (nsec as i64).unsigned_neg();
        let q = nsec / 1_000_000;
        return (q as i64).wrapping_neg() as c_longlong;
    }
    (nsec / 1_000_000) as c_longlong
}

/// Upstream `nsec_low` — microsecond remainder of the absolute value.
#[inline(always)]
fn nsec_low(mut nsec: u64) -> c_ulong {
    if (nsec as i64) < 0 {
        nsec = (nsec as i64).unsigned_neg();
    }
    (nsec % 1_000_000) as c_ulong
}

trait UnsignedNeg {
    fn unsigned_neg(self) -> u64;
}
impl UnsignedNeg for i64 {
    #[inline(always)]
    fn unsigned_neg(self) -> u64 {
        self.wrapping_neg() as u64
    }
}

/// Upstream `ilog2` of a u64 — fls64 minus one.
#[inline(always)]
fn ilog2_64(v: u64) -> c_int {
    if v == 0 {
        // fls64(0) == 0 → ilog2 == -1 exactly as upstream's raw composition.
        return -1;
    }
    63 - v.leading_zeros() as c_int
}

/* ---- task state machinery ---- */

const TASK_REPORT: c_uint = 0x7f;
const TASK_REPORT_IDLE: c_uint = TASK_REPORT + 1;
const TASK_IDLE: c_uint = 0x402;
const TASK_RTLOCK_WAIT: c_uint = 0x1000;
const TASK_FROZEN: c_uint = 0x8000;
const TASK_UNINTERRUPTIBLE: c_uint = 2;

const TS_STATE: usize = 0x18;
const TS_EXIT_STATE: usize = 992;
const TS_PID: usize = 1096;
const TS_COMM: usize = 1432;
const TS_NVCSW: usize = 1360;
const TS_NIVCSW: usize = 1368;
const TS_PRIO: usize = 108;
const TS_POLICY: usize = 768;
const TS_MM: usize = 968;
const TS_SE: usize = 128;
const TS_DL: usize = 432;

const SE_EXEC_START: usize = 112;
const SE_VRUNTIME: usize = 136;
const SE_SUM_EXEC_RUNTIME: usize = 120;
const SE_NR_MIGRATIONS: usize = 168;
const SE_DEADLINE: usize = 56;
const SE_SLICE: usize = 160;
const SE_CUSTOM_SLICE: usize = 107;
const SE_LOAD_WEIGHT: usize = 0;
const SE_H_LOAD_WEIGHT: usize = 16;
const SE_AVG_LOAD_SUM: usize = 200;
const SE_AVG_RUNNABLE_SUM: usize = 208;
const SE_AVG_UTIL_SUM: usize = 216;
const SE_AVG_LOAD_AVG: usize = 224;
const SE_AVG_RUNNABLE_AVG: usize = 232;
const SE_AVG_UTIL_AVG: usize = 240;
const SE_AVG_LAST_UPDATE_TIME: usize = 192;
const SE_AVG_UTIL_EST: usize = 248;

const DL_RUNTIME: usize = 64;
const DL_DEADLINE: usize = 72;

const RQ_NR_RUNNING: usize = 0;
const RQ_NR_SWITCHES: usize = 64;
const RQ_NR_UNINTERRUPTIBLE: usize = 2480;
const RQ_NEXT_BALANCE: usize = 2512;
const RQ_CURR: usize = 16;
const RQ_CLOCK: usize = 2576;
const RQ_CLOCK_TASK: usize = 2560;
const RQ_AVG_IDLE: usize = 2888;
const RQ_MAX_IDLE_BALANCE_COST: usize = 2896;
const RQ_TICKS_WITHOUT_RESCHED: usize = 2624;
const RQ_CFS: usize = 128;
const RQ_RT: usize = 384;
const RQ_DL: usize = 2048;
const RQ_RD: usize = 2632;
const RQ_CPU: usize = 2728;

const CFS_ZERO_VRUNTIME: usize = 48;
const CFS_SUM_W_VRUNTIME: usize = 32;
const CFS_SUM_WEIGHT: usize = 40;
const CFS_SUM_SHIFT: usize = 56;
const CFS_NR_QUEUED: usize = 16;
const CFS_H_NR_RUNNABLE: usize = 24;
const CFS_H_NR_QUEUED: usize = 20;
const CFS_H_NR_IDLE: usize = 28;
const CFS_LOAD_WEIGHT: usize = 0;
const CFS_AVG_LOAD_AVG: usize = 160;
const CFS_AVG_RUNNABLE_AVG: usize = 168;
const CFS_AVG_UTIL_AVG: usize = 176;
const CFS_AVG_UTIL_EST: usize = 184;
const CFS_REMOVED_LOAD_AVG: usize = 200;
const CFS_REMOVED_UTIL_AVG: usize = 208;
const CFS_REMOVED_RUNNABLE_AVG: usize = 216;

const RT_RT_NR_RUNNING: usize = 1616;
const DLRQ_DL_NR_RUNNING: usize = 16;

const UTIL_AVG_UNCHANGED: u32 = 0x8000_0000;

/* ---- raw field access helpers (probe-verified offsets) ---- */

/// # Safety
///
/// Valid object storage for the probed field type.
#[inline(always)]
unsafe fn rd_u64(base: *const c_void, off: usize) -> u64 {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<u64>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_i64(base: *const c_void, off: usize) -> i64 {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<i64>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_u32(base: *const c_void, off: usize) -> u32 {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<u32>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_int(base: *const c_void, off: usize) -> c_int {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<c_int>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_ulong(base: *const c_void, off: usize) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<c_ulong>()) }
}

/// # Safety
///
/// Valid object storage.
#[inline(always)]
unsafe fn rd_ptr(base: *const c_void, off: usize) -> *mut c_void {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((base as *const u8).add(off).cast::<*mut c_void>()) }
}

/// Upstream `__task_state_index` + `task_index_to_char` composition.
///
/// # Safety
///
/// Valid task storage.
unsafe fn task_state_to_char(tsk: *const c_void) -> u8 {
    // SAFETY: caller contract.
    unsafe {
        let tsk_state = rd_u32(tsk, TS_STATE);
        let exit_state = rd_u32(tsk, TS_EXIT_STATE);
        let mut state = (tsk_state | exit_state) & TASK_REPORT;

        if (tsk_state & TASK_IDLE) == TASK_IDLE {
            state = TASK_REPORT_IDLE;
        }
        if (tsk_state & TASK_RTLOCK_WAIT) != 0 || (tsk_state & TASK_FROZEN) != 0 {
            state = TASK_UNINTERRUPTIBLE;
        }
        // fls(state) — 1-indexed last-set-bit position.
        let idx = if state == 0 {
            0
        } else {
            32 - state.leading_zeros()
        };
        b"RSDTtXZPI\0"[idx as usize]
    }
}

/// `get_nr_threads` — signal_struct nr_threads read.  signal is at
/// task offset probed through the thread_pid chain; use the exact
/// upstream inline composition.
///
/// # Safety
///
/// Valid task storage.
unsafe fn get_nr_threads(tsk: *const c_void) -> c_int {
    // SAFETY: caller contract.  task->signal is at the probed offset and
    // signal->nr_threads is the first dword of the live signal struct.
    // The offsets are part of the execution-environment contract with
    // core.o; probed composition documented in the ABI module.
    unsafe {
        let signal = rd_ptr(tsk, 1488);
        if signal.is_null() {
            return 0;
        }
        // SAFETY: atomic read composition of nr_threads at probed offset 8.
        core::ptr::read_volatile((signal as *const u8).add(8).cast::<c_int>())
    }
}

/// `task_current` — rq->curr == p.
///
/// # Safety
///
/// Valid storage.
#[inline(always)]
unsafe fn task_current(rq: *const c_void, p: *const c_void) -> bool {
    // SAFETY: caller contract.
    unsafe { rd_ptr(rq, RQ_CURR) == p as *mut c_void }
}

/// `fair_policy` — policy == NORMAL || policy == BATCH.
#[inline(always)]
fn fair_policy(policy: c_uint) -> bool {
    policy == 0 || policy == 3
}

/// `task_has_dl_policy` — policy == DEADLINE.
///
/// # Safety
///
/// Valid task storage.
#[inline(always)]
unsafe fn task_has_dl_policy(p: *const c_void) -> bool {
    // SAFETY: caller contract.
    unsafe { rd_u32(p, TS_POLICY) == 6 }
}

/* ------------------------------------------------------------------------ *
 * print_task / print_rq — the runnable-tasks dump.
 * ------------------------------------------------------------------------ */

/// Upstream `print_task` — one runnable-task line.
///
/// # Safety
///
/// Upstream internal composition; valid rq/task storage.
unsafe fn print_task(m: *mut bindings::seq_file, rq: *mut c_void, p: *mut bindings::task_struct) {
    // SAFETY: caller contract.
    unsafe {
        let pc = p as *const c_void;
        if task_current(rq, pc) {
            seqp!(m, b">R\0".as_ptr());
        } else {
            seqp!(m, b" %c\0".as_ptr(), task_state_to_char(pc) as c_int);
        }

        let se = (p as *const u8).add(TS_SE) as *const c_void;
        let cfs = (rq as *const u8).add(RQ_CFS) as *mut c_void;
        let vrt = rd_u64(se, SE_VRUNTIME);
        let dl = rd_u64(se, SE_DEADLINE);
        let slice = rd_u64(se, SE_SLICE);
        let sumexec = rd_u64(se, SE_SUM_EXEC_RUNTIME);
        let switches = rd_ulong(pc, TS_NVCSW).wrapping_add(rd_ulong(pc, TS_NIVCSW));
        let eligible = if entity_eligible(cfs, se as *mut c_void) {
            b'E' as c_int
        } else {
            b'N' as c_int
        };
        let custom = if rd_u64(se, SE_CUSTOM_SLICE) != 0 || (pc as *const u8).add(SE_CUSTOM_SLICE).read_volatile() != 0 {
            b'S' as c_int
        } else {
            b' ' as c_int
        };

        seqp!(
            m,
            b" %15s %5d %10ld %9Ld.%06ld   %c   %9Ld.%06ld %c %9Ld.%06ld %9Ld.%06ld %9Ld   %5d \0"
                .as_ptr(),
            (pc as *const u8).add(TS_COMM),
            rd_int(pc, TS_PID),
            rd_ulong(se, SE_H_LOAD_WEIGHT),
            nsec_high_impl(vrt),
            nsec_low(vrt),
            eligible,
            nsec_high_impl(dl),
            nsec_low(dl),
            custom,
            nsec_high_impl(slice),
            nsec_low(slice),
            nsec_high_impl(sumexec),
            nsec_low(sumexec),
            switches as c_longlong,
            rd_int(pc, TS_PRIO),
        );

        // schedstat_val_or_zero is the constant zero with SCHEDSTATS unset —
        // the three stat fields print the split of zero exactly upstream.
        seqp!(
            m,
            b"%9lld.%06ld %9lld.%06ld %9lld.%06ld\0".as_ptr(),
            nsec_high_impl(0),
            nsec_low(0),
            nsec_high_impl(0),
            nsec_low(0),
            nsec_high_impl(0),
            nsec_low(0),
        );

        seqp!(m, b"\n\0".as_ptr());
    }
}

/// task_cpu composition — thread_info.cpu at task offset 20.
///
/// # Safety
///
/// Valid task storage.
#[inline(always)]
unsafe fn task_cpu(p: *const c_void) -> c_uint {
    // SAFETY: caller contract.
    unsafe { rd_u32(p, 20) }
}

/// cpu_rq composition re-export.
///
/// # Safety
///
/// Valid cpu.
#[inline(always)]
unsafe fn cpu_rq(cpu: c_int) -> *mut c_void {
    // SAFETY: caller contract.
    unsafe { abi::cpu_rq(cpu) as *mut c_void }
}

/// for_each_process_thread iteration support.  The composition walks the
/// global task list through the thread_group/tasks linkage exactly upstream;
/// with the execution environment owning the list structure this port uses
/// the same extern-visible linkage offsets as core.o.
///
/// # Safety
///
/// RCU read-side contract.
unsafe fn print_rq(m: *mut bindings::seq_file, rq: *mut c_void, rq_cpu: c_int) {
    // SAFETY: caller contract.
    unsafe {
        seqp!(m, b"\n\0".as_ptr());
        seqp!(m, b"runnable tasks:\n\0".as_ptr());
        seqp!(
            m,
            b" S            task   PID     weight       vruntime   eligible    deadline             slice          sum-exec      switches  prio         wait-time        sum-sleep       sum-block\n\0"
                .as_ptr()
        );
        seqp!(
            m,
            b"---------------------------------------------------------------------------------------------------------------------------------------------------------------------\n\0"
                .as_ptr()
        );

        // rcu_read_lock() is the empty composition with PREEMPT_RCU-unset
        // small-config; the task-list walk is the for_each_process_thread
        // linkage exactly upstream.  init_task is the extern root anchor.
        print_rq_tasks(m, rq, rq_cpu);
    }
}

/// The exact for_each_process_thread walk of this kernel: processes chain
/// through task_struct.tasks (@888) anchored at init_task, threads chain
/// through signal->thread_head (@16) with the thread_node (@1264) linkage.
///
/// # Safety
///
/// RCU-protected tasklist walk per upstream.
unsafe fn print_rq_tasks(m: *mut bindings::seq_file, rq: *mut c_void, rq_cpu: c_int) {
    // SAFETY: caller contract.
    unsafe {
        extern "C" {
            static init_task: bindings::task_struct;
        }
        let init = core::ptr::addr_of!(init_task) as *mut u8;
        let tasks_head = init.add(abi::TS_TASKS) as *mut bindings::list_head;

        // for_each_process(g): g = next_task(init_task) chain — the first
        // process after init is read from init's tasks.next, and iteration
        // continues until the anchor is reached again.
        let mut g_pos = core::ptr::read_volatile(core::ptr::addr_of!((*tasks_head).next));
        while g_pos != tasks_head {
            let g = (g_pos as *mut u8).sub(abi::TS_TASKS) as *mut bindings::task_struct;

            // for_each_thread(g, p): list over g->signal->thread_head using
            // the thread_node linkage.
            let signal = rd_ptr(g as *const c_void, abi::TS_SIGNAL);
            if !signal.is_null() {
                let th = (signal as *mut u8).add(abi::SIG_THREAD_HEAD) as *mut bindings::list_head;
                let mut tpos = core::ptr::read_volatile(core::ptr::addr_of!((*th).next));
                while tpos != th {
                    let p = (tpos as *mut u8).sub(abi::TS_THREAD_NODE) as *mut bindings::task_struct;
                    if task_cpu(p as *const c_void) as c_int == rq_cpu {
                        print_task(m, rq, p);
                    }
                    tpos = core::ptr::read_volatile(core::ptr::addr_of!((*tpos).next));
                }
            }

            g_pos = core::ptr::read_volatile(core::ptr::addr_of!((*g_pos).next));
        }
    }
}

/* ------------------------------------------------------------------------ *
 * print_cfs_rq / print_rt_rq / print_dl_rq — exported per-class dumps.
 * ------------------------------------------------------------------------ */

/// Upstream `print_cfs_rq`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "print_cfs_rq"]
pub(crate) unsafe extern "C" fn print_cfs_rq_impl(
    m: *mut bindings::seq_file,
    cpu: c_int,
    cfs_rq: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        let mut left_vruntime: i64 = -1;
        let mut right_vruntime: i64 = -1;
        let mut left_deadline: i64 = -1;

        seqp!(m, b"\n\0".as_ptr());
        seqp!(m, b"cfs_rq[%d]:\n\0".as_ptr(), cpu);

        let rq = cpu_rq(cpu);
        let flags: c_ulong = raw_spin_rq_lock_irqsave_local(rq);
        let root = __pick_root_entity(cfs_rq);
        if !root.is_null() {
            left_vruntime = rd_i64(root, 64); // se.min_vruntime
        }
        let first = __pick_first_entity(cfs_rq);
        if !first.is_null() {
            left_deadline = rd_i64(first, SE_DEADLINE);
        }
        let last = __pick_last_entity(cfs_rq);
        if !last.is_null() {
            right_vruntime = rd_i64(last, SE_VRUNTIME);
        }
        let zero_vruntime = rd_i64(cfs_rq, CFS_ZERO_VRUNTIME);
        let sum_w_vruntime = rd_i64(cfs_rq, CFS_SUM_W_VRUNTIME);
        let sum_weight = rd_u64(cfs_rq, CFS_SUM_WEIGHT);
        let sum_shift = rd_u32(cfs_rq, CFS_SUM_SHIFT);
        let avruntime = avg_vruntime(cfs_rq);
        raw_spin_rq_unlock_irqrestore_local(rq, flags);

        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"left_deadline\0".as_ptr(),
            nsec_high_impl(left_deadline as u64),
            nsec_low(left_deadline as u64),
        );
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"left_vruntime\0".as_ptr(),
            nsec_high_impl(left_vruntime as u64),
            nsec_low(left_vruntime as u64),
        );
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"zero_vruntime\0".as_ptr(),
            nsec_high_impl(zero_vruntime as u64),
            nsec_low(zero_vruntime as u64),
        );
        seqp!(
            m,
            b"  .%-30s: %Ld (%d bits)\n\0".as_ptr(),
            b"sum_w_vruntime\0".as_ptr(),
            sum_w_vruntime as c_longlong,
            ilog2_64(sum_w_vruntime.unsigned_abs()),
        );
        seqp!(
            m,
            b"  .%-30s: %Lu\n\0".as_ptr(),
            b"sum_weight\0".as_ptr(),
            sum_weight,
        );
        seqp!(
            m,
            b"  .%-30s: %u\n\0".as_ptr(),
            b"sum_shift\0".as_ptr(),
            sum_shift,
        );
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"avg_vruntime\0".as_ptr(),
            nsec_high_impl(avruntime),
            nsec_low(avruntime),
        );
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"right_vruntime\0".as_ptr(),
            nsec_high_impl(right_vruntime as u64),
            nsec_low(right_vruntime as u64),
        );
        let spread = right_vruntime.wrapping_sub(left_vruntime) as u64;
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"spread\0".as_ptr(),
            nsec_high_impl(spread),
            nsec_low(spread),
        );
        seqp!(
            m,
            b"  .%-30s: %d\n\0".as_ptr(),
            b"nr_queued\0".as_ptr(),
            rd_int(cfs_rq, CFS_NR_QUEUED),
        );
        seqp!(
            m,
            b"  .%-30s: %d\n\0".as_ptr(),
            b"h_nr_runnable\0".as_ptr(),
            rd_int(cfs_rq, CFS_H_NR_RUNNABLE),
        );
        seqp!(
            m,
            b"  .%-30s: %d\n\0".as_ptr(),
            b"h_nr_queued\0".as_ptr(),
            rd_int(cfs_rq, CFS_H_NR_QUEUED),
        );
        seqp!(
            m,
            b"  .%-30s: %d\n\0".as_ptr(),
            b"h_nr_idle\0".as_ptr(),
            rd_int(cfs_rq, CFS_H_NR_IDLE),
        );
        seqp!(
            m,
            b"  .%-30s: %ld\n\0".as_ptr(),
            b"load\0".as_ptr(),
            rd_ulong(cfs_rq, CFS_LOAD_WEIGHT),
        );
        seqp!(
            m,
            b"  .%-30s: %lu\n\0".as_ptr(),
            b"load_avg\0".as_ptr(),
            rd_ulong(cfs_rq, CFS_AVG_LOAD_AVG),
        );
        seqp!(
            m,
            b"  .%-30s: %lu\n\0".as_ptr(),
            b"runnable_avg\0".as_ptr(),
            rd_ulong(cfs_rq, CFS_AVG_RUNNABLE_AVG),
        );
        seqp!(
            m,
            b"  .%-30s: %lu\n\0".as_ptr(),
            b"util_avg\0".as_ptr(),
            rd_ulong(cfs_rq, CFS_AVG_UTIL_AVG),
        );
        seqp!(
            m,
            b"  .%-30s: %u\n\0".as_ptr(),
            b"util_est\0".as_ptr(),
            rd_u32(cfs_rq, CFS_AVG_UTIL_EST),
        );
        seqp!(
            m,
            b"  .%-30s: %ld\n\0".as_ptr(),
            b"removed.load_avg\0".as_ptr(),
            rd_ulong(cfs_rq, CFS_REMOVED_LOAD_AVG),
        );
        seqp!(
            m,
            b"  .%-30s: %ld\n\0".as_ptr(),
            b"removed.util_avg\0".as_ptr(),
            rd_ulong(cfs_rq, CFS_REMOVED_UTIL_AVG),
        );
        seqp!(
            m,
            b"  .%-30s: %ld\n\0".as_ptr(),
            b"removed.runnable_avg\0".as_ptr(),
            rd_ulong(cfs_rq, CFS_REMOVED_RUNNABLE_AVG),
        );
    }
}

/// Upstream `print_rt_rq`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "print_rt_rq"]
pub(crate) unsafe extern "C" fn print_rt_rq_impl(
    m: *mut bindings::seq_file,
    cpu: c_int,
    rt_rq: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        seqp!(m, b"\n\0".as_ptr());
        seqp!(m, b"rt_rq[%d]:\n\0".as_ptr(), cpu);
        seqp!(
            m,
            b"  .%-30s: %lu\n\0".as_ptr(),
            b"rt_nr_running\0".as_ptr(),
            rd_ulong(rt_rq, RT_RT_NR_RUNNING),
        );
    }
}

/// Upstream `print_dl_rq`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "print_dl_rq"]
pub(crate) unsafe extern "C" fn print_dl_rq_impl(
    m: *mut bindings::seq_file,
    cpu: c_int,
    dl_rq: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        seqp!(m, b"\n\0".as_ptr());
        seqp!(m, b"dl_rq[%d]:\n\0".as_ptr(), cpu);
        seqp!(
            m,
            b"  .%-30s: %lu\n\0".as_ptr(),
            b"dl_nr_running\0".as_ptr(),
            rd_ulong(dl_rq, DLRQ_DL_NR_RUNNING),
        );
        // dl_bw = &cpu_rq(cpu)->rd->dl_bw — probed root-domain member at the
        // rd->dl_bw offset established in the ABI module (1752 = dl_bw in rd).
        let rq = cpu_rq(cpu);
        let rd = rd_ptr(rq, RQ_RD);
        let dl_bw = (rd as *const u8).add(abi::RD_DL_BW) as *const c_void;
        seqp!(
            m,
            b"  .%-30s: %lld\n\0".as_ptr(),
            b"dl_bw->bw\0".as_ptr(),
            rd_i64(dl_bw, 8) as c_longlong,
        );
        seqp!(
            m,
            b"  .%-30s: %lld\n\0".as_ptr(),
            b"dl_bw->total_bw\0".as_ptr(),
            rd_i64(dl_bw, 16) as c_longlong,
        );
    }
}

/* ------------------------------------------------------------------------ *
 * print_cpu / sched_debug_header / sysrq_sched_debug_show.
 * ------------------------------------------------------------------------ */

/// Upstream `print_cpu` — the per-runqueue dump (inlined into the sysrq
/// composition in the oracle).
///
/// # Safety
///
/// Valid seq_file or console composition.
unsafe fn print_cpu(m: *mut bindings::seq_file, cpu: c_int) {
    // SAFETY: caller contract.
    unsafe {
        let rq = cpu_rq(cpu);

        let freq = {
            let khz = core::ptr::read_volatile(core::ptr::addr_of!(cpu_khz));
            if khz != 0 {
                khz
            } else {
                1
            }
        };
        seqp!(
            m,
            b"cpu#%d, %u.%03u MHz\n\0".as_ptr(),
            cpu,
            freq / 1000,
            freq % 1000,
        );

        // nr_running / nr_uninterruptible are the 4-byte prints; nr_switches
        // is the long-long print — sizeof() discrimination is compile-time.
        seqp!(
            m,
            b"  .%-30s: %d\n\0".as_ptr(),
            b"nr_running\0".as_ptr(),
            rd_int(rq, RQ_NR_RUNNING),
        );
        seqp!(
            m,
            b"  .%-30s: %Ld\n\0".as_ptr(),
            b"nr_switches\0".as_ptr(),
            rd_u64(rq, RQ_NR_SWITCHES) as c_longlong,
        );
        seqp!(
            m,
            b"  .%-30s: %Ld\n\0".as_ptr(),
            b"nr_uninterruptible\0".as_ptr(),
            rd_ulong(rq, RQ_NR_UNINTERRUPTIBLE) as c_longlong,
        );
        let nb = rd_ulong(rq, RQ_NEXT_BALANCE);
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"next_balance\0".as_ptr(),
            nsec_high_impl(nb as u64),
            nsec_low(nb as u64),
        );
        let curr = rd_ptr(rq, RQ_CURR);
        let curr_pid = if curr.is_null() {
            0
        } else {
            rd_int(curr, TS_PID)
        };
        seqp!(
            m,
            b"  .%-30s: %ld\n\0".as_ptr(),
            b"curr->pid\0".as_ptr(),
            curr_pid as c_long,
        );
        let clock = rd_u64(rq, RQ_CLOCK);
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"clock\0".as_ptr(),
            nsec_high_impl(clock),
            nsec_low(clock),
        );
        let clock_task = rd_u64(rq, RQ_CLOCK_TASK);
        seqp!(
            m,
            b"  .%-30s: %Ld.%06ld\n\0".as_ptr(),
            b"clock_task\0".as_ptr(),
            nsec_high_impl(clock_task),
            nsec_low(clock_task),
        );
        seqp!(
            m,
            b"  .%-30s: %Ld\n\0".as_ptr(),
            b"avg_idle\0".as_ptr(),
            rd_u64(rq, RQ_AVG_IDLE) as c_longlong,
        );
        seqp!(
            m,
            b"  .%-30s: %Ld\n\0".as_ptr(),
            b"max_idle_balance_cost\0".as_ptr(),
            rd_u64(rq, RQ_MAX_IDLE_BALANCE_COST) as c_longlong,
        );

        // schedstat_enabled() is constant false — the rq stats block is dead.

        print_cfs_stats(m, cpu);
        print_rt_stats(m, cpu);
        print_dl_stats(m, cpu);

        print_rq(m, rq, cpu);
        seqp!(m, b"\n\0".as_ptr());
    }
}

/// Upstream `sched_clock_stable` — our own clock-module composition.
///
/// # Safety
///
/// Valid kernel state.
#[inline(always)]
unsafe fn sched_clock_stable_val() -> c_int {
    // SAFETY: the clock module owns the stable flag.
    unsafe { super::build_utility_clock::sched_clock_stable() }
}

/// Upstream `sched_debug_header`.
///
/// # Safety
///
/// Valid seq_file or console composition.
unsafe fn sched_debug_header(m: *mut bindings::seq_file) {
    // SAFETY: caller contract.
    unsafe {
        // local_irq_save/restore composition around the three clock reads.
        let flags = super::build_utility_clock::local_irq_save();
        let ktime = ktime_get() as u64;
        let sched_clk = super::build_utility_clock::sched_clock_cross();
        let cpu_clk = local_clock();
        super::build_utility_clock::local_irq_restore(flags);

        // init_utsname() = &init_uts_ns.name — the first member.
        let uts = core::ptr::addr_of!(init_uts_ns) as *const c_void;
        // utsname layout: sysname/release/version/... each 65 bytes.
        let release = (uts as *const u8).add(65);
        let version = (uts as *const u8).add(130);
        let vlen = strcspn(version, b" \0".as_ptr()) as c_int;

        seqp!(
            m,
            b"Sched Debug Version: v0.11, %s %.*s\n\0".as_ptr(),
            release,
            vlen,
            version,
        );

        seqp!(
            m,
            b"%-40s: %Ld.%06ld\n\0".as_ptr(),
            b"ktime\0".as_ptr(),
            nsec_high_impl(ktime),
            nsec_low(ktime),
        );
        seqp!(
            m,
            b"%-40s: %Ld.%06ld\n\0".as_ptr(),
            b"sched_clk\0".as_ptr(),
            nsec_high_impl(sched_clk),
            nsec_low(sched_clk),
        );
        seqp!(
            m,
            b"%-40s: %Ld.%06ld\n\0".as_ptr(),
            b"cpu_clk\0".as_ptr(),
            nsec_high_impl(cpu_clk),
            nsec_low(cpu_clk),
        );
        seqp!(
            m,
            b"%-40s: %Ld\n\0".as_ptr(),
            b"jiffies\0".as_ptr(),
            core::ptr::read_volatile(core::ptr::addr_of!(jiffies)) as c_longlong,
        );
        // CONFIG_HAVE_UNSTABLE_SCHED_CLOCK active.
        seqp!(
            m,
            b"%-40s: %Ld\n\0".as_ptr(),
            b"sched_clock_stable()\0".as_ptr(),
            sched_clock_stable_val() as c_longlong,
        );

        seqp!(m, b"\n\0".as_ptr());
        seqp!(m, b"sysctl_sched\n\0".as_ptr());

        let base_slice = core::ptr::read_volatile(core::ptr::addr_of!(sysctl_sched_base_slice));
        seqp!(
            m,
            b"  .%-40s: %Ld.%06ld\n\0".as_ptr(),
            b"sysctl_sched_base_slice\0".as_ptr(),
            nsec_high_impl(base_slice as u64),
            nsec_low(base_slice as u64),
        );
        seqp!(
            m,
            b"  .%-40s: %Ld\n\0".as_ptr(),
            b"sysctl_sched_features\0".as_ptr(),
            core::ptr::read_volatile(core::ptr::addr_of!(sysctl_sched_features)) as c_longlong,
        );

        let scaling = core::ptr::read_volatile(core::ptr::addr_of!(sysctl_sched_tunable_scaling));
        let names: [*const u8; 3] = [
            b"none\0".as_ptr(),
            b"logarithmic\0".as_ptr(),
            b"linear\0".as_ptr(),
        ];
        let idx = if scaling < 3 { scaling as usize } else { 0 };
        seqp!(
            m,
            b"  .%-40s: %d (%s)\n\0".as_ptr(),
            b"sysctl_sched_tunable_scaling\0".as_ptr(),
            scaling as c_int,
            names[idx],
        );
        seqp!(m, b"\n\0".as_ptr());
    }
}

/// Upstream `sysrq_sched_debug_show`.
///
/// # Safety
///
/// Upstream sysrq ABI contract.
#[inline(never)]
#[export_name = "sysrq_sched_debug_show"]
pub(crate) unsafe extern "C" fn sysrq_sched_debug_show_impl() {
    // SAFETY: upstream sysrq context.
    unsafe {
        sched_debug_header(core::ptr::null_mut());
        // for_each_online_cpu over the single-word online mask.
        let online = core::ptr::read_volatile(
            core::ptr::addr_of!(__cpu_online_mask).cast::<c_ulong>()
        );
        let ncpus = core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as usize;
        let mut cpu = 0usize;
        while cpu < ncpus {
            if (online >> cpu) & 1 != 0 {
                // touch_nmi_watchdog / touch_all_softlockup_watchdogs carry
                // no oracle footprint in this configuration.
                print_cpu(core::ptr::null_mut(), cpu as c_int);
            }
            cpu += 1;
        }
    }
}

/* ------------------------------------------------------------------------ *
 * /proc sched task reporting.
 * ------------------------------------------------------------------------ */

/// Upstream `proc_sched_show_task` — SCHEDSTATS-unset composition: every
/// schedstat block is dead, avg_atom/avg_per_cpu are never computed.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "proc_sched_show_task"]
pub(crate) unsafe extern "C" fn proc_sched_show_task_impl(
    p: *mut bindings::task_struct,
    ns: *mut c_void,
    m: *mut bindings::seq_file,
) {
    // SAFETY: upstream contract.
    unsafe {
        let pc = p as *const c_void;
        let nr_threads = get_nr_threads(pc);
        let pid_nr_ns = __task_pid_nr_ns(p, ns);
        seqp!(
            m,
            b"%s (%d, #threads: %d)\n\0".as_ptr(),
            (pc as *const u8).add(TS_COMM),
            pid_nr_ns,
            nr_threads,
        );
        seqp!(
            m,
            b"-----------------------------------------------------------------------\n\0".as_ptr()
        );

        let se = (p as *const u8).add(TS_SE) as *const c_void;

        let v = rd_u64(se, SE_EXEC_START);
        seqp!(
            m,
            b"%-45s:%14Ld.%06ld\n\0".as_ptr(),
            b"se.exec_start\0".as_ptr(),
            nsec_high_impl(v),
            nsec_low(v),
        );
        let v = rd_u64(se, SE_VRUNTIME);
        seqp!(
            m,
            b"%-45s:%14Ld.%06ld\n\0".as_ptr(),
            b"se.vruntime\0".as_ptr(),
            nsec_high_impl(v),
            nsec_low(v),
        );
        let sumexec = rd_u64(se, SE_SUM_EXEC_RUNTIME);
        seqp!(
            m,
            b"%-45s:%14Ld.%06ld\n\0".as_ptr(),
            b"se.sum_exec_runtime\0".as_ptr(),
            nsec_high_impl(sumexec),
            nsec_low(sumexec),
        );

        let nr_switches = rd_ulong(pc, TS_NVCSW).wrapping_add(rd_ulong(pc, TS_NIVCSW));

        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.nr_migrations\0".as_ptr(),
            rd_ulong(se, SE_NR_MIGRATIONS) as c_longlong,
        );

        // schedstat_enabled() constant false — entire schedstat block dead.

        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"nr_switches\0".as_ptr(),
            nr_switches as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"nr_voluntary_switches\0".as_ptr(),
            rd_ulong(pc, TS_NVCSW) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"nr_involuntary_switches\0".as_ptr(),
            rd_ulong(pc, TS_NIVCSW) as c_longlong,
        );

        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.load.weight\0".as_ptr(),
            rd_ulong(se, SE_LOAD_WEIGHT) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.load_sum\0".as_ptr(),
            rd_ulong(se, SE_AVG_LOAD_SUM) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.runnable_sum\0".as_ptr(),
            rd_ulong(se, SE_AVG_RUNNABLE_SUM) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.util_sum\0".as_ptr(),
            rd_ulong(se, SE_AVG_UTIL_SUM) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.load_avg\0".as_ptr(),
            rd_ulong(se, SE_AVG_LOAD_AVG) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.runnable_avg\0".as_ptr(),
            rd_ulong(se, SE_AVG_RUNNABLE_AVG) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.util_avg\0".as_ptr(),
            rd_ulong(se, SE_AVG_UTIL_AVG) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.last_update_time\0".as_ptr(),
            rd_ulong(se, SE_AVG_LAST_UPDATE_TIME) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"se.avg.util_est\0".as_ptr(),
            (rd_ulong(se, SE_AVG_UTIL_EST) & !(UTIL_AVG_UNCHANGED as c_ulong)) as c_longlong,
        );

        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"policy\0".as_ptr(),
            rd_u32(pc, TS_POLICY) as c_longlong,
        );
        seqp!(
            m,
            b"%-45s:%21Ld\n\0".as_ptr(),
            b"prio\0".as_ptr(),
            rd_int(pc, TS_PRIO) as c_longlong,
        );
        if task_has_dl_policy(pc) {
            let dl = (p as *const u8).add(TS_DL) as *const c_void;
            seqp!(
                m,
                b"%-45s:%21Ld\n\0".as_ptr(),
                b"dl.runtime\0".as_ptr(),
                rd_u64(dl, DL_RUNTIME) as c_longlong,
            );
            seqp!(
                m,
                b"%-45s:%21Ld\n\0".as_ptr(),
                b"dl.deadline\0".as_ptr(),
                rd_u64(dl, DL_DEADLINE) as c_longlong,
            );
        } else if fair_policy(rd_u32(pc, TS_POLICY)) {
            seqp!(
                m,
                b"%-45s:%21Ld\n\0".as_ptr(),
                b"se.slice\0".as_ptr(),
                rd_u64(se, SE_SLICE) as c_longlong,
            );
        }

        {
            let this_cpu = abi::raw_smp_processor_id();
            let t0 = super::build_utility_clock::sched_clock_cpu(this_cpu);
            let t1 = super::build_utility_clock::sched_clock_cpu(this_cpu);
            seqp!(
                m,
                b"%-45s:%21Ld\n\0".as_ptr(),
                b"clock-delta\0".as_ptr(),
                t1.wrapping_sub(t0) as c_longlong,
            );
        }

        // sched_show_numa — NUMA_BALANCING-unset empty composition.
    }
}

/// Upstream `proc_sched_set_task` — SCHEDSTATS-unset empty body.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "proc_sched_set_task"]
pub(crate) unsafe extern "C" fn proc_sched_set_task_impl(_p: *mut bindings::task_struct) {
    // memset(&p->stats, 0, ...) — dead with SCHEDSTATS unset.
}

/* ------------------------------------------------------------------------ *
 * resched_latency_warn — ratelimited need_resched stall warning.
 * ------------------------------------------------------------------------ */

/// Upstream `DEFINE_RATELIMIT_STATE(latency_check_ratelimit, 60*60*HZ, 1)`.
/// ratelimit_state layout in the active config: lock(4) + interval(4) +
/// burst(4) + printed(4) + missed(4) + begin(4) — 24 bytes with padding.
#[repr(C)]
struct RatelimitStateMirror {
    lock: u32,
    interval: c_int,
    burst: c_int,
    printed: c_int,
    missed: c_int,
    begin: c_ulong,
    flags: c_int,
    _pad: c_int,
}

unsafe impl Sync for RatelimitStateMirror {}

#[export_name = "latency_check_ratelimit"]
static mut LATENCY_CHECK_RATELIMIT: RatelimitStateMirror = RatelimitStateMirror {
    lock: 0,
    interval: 60 * 60 * 250, // 60*60*HZ with HZ=250
    burst: 1,
    printed: 0,
    missed: 0,
    begin: 0,
    flags: 0,
    _pad: 0,
};

/// Upstream `resched_latency_warn`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "resched_latency_warn"]
pub(crate) unsafe extern "C" fn resched_latency_warn_impl(cpu: c_int, latency: u64) {
    // SAFETY: upstream contract.
    unsafe {
        if ___ratelimit(
            core::ptr::addr_of_mut!(LATENCY_CHECK_RATELIMIT) as *mut c_void,
            b"resched_latency_warn\0".as_ptr(),
        ) == 0
        {
            return;
        }

        let rq = cpu_rq(cpu);
        let ticks = rd_int(rq, RQ_TICKS_WITHOUT_RESCHED);
        _printk(
            b"sched: CPU %d need_resched set for > %llu ns (%d ticks) without schedule\n\0".as_ptr(),
            cpu,
            latency,
            ticks,
        );
        dump_stack();
    }
}

/* ------------------------------------------------------------------------ *
 * sched-domain debugfs state — DEBUG_FS-unset composition.
 * ------------------------------------------------------------------------ */

/// Upstream `__read_mostly bool sched_debug_verbose` — exported data object
/// in .data (init value false but placed in .data per __read_mostly).
#[link_section = ".data..read_mostly"]
#[export_name = "sched_debug_verbose"]
pub(crate) static mut SCHED_DEBUG_VERBOSE: bool = false;

/// Upstream `static cpumask_var_t sd_sysctl_cpus` — embedded single-word
/// cpumask in the CPUMASK_OFFSTICK-unset configuration.
#[export_name = "sd_sysctl_cpus"]
static mut SD_SYSCTL_CPUS: c_ulong = 0;

/// `debugfs_sched` static dentry pointer — never escapes the ERR_PTR stub
/// value in this configuration but the storage exists per upstream.
#[export_name = "debugfs_sched"]
static mut DEBUGFS_SCHED: *mut c_void = core::ptr::null_mut();

/// `sd_dentry` static.
#[export_name = "sd_dentry"]
static mut SD_DENTRY: *mut c_void = core::ptr::null_mut();

/// Upstream `update_sched_domain_debugfs` — see module header for the
/// DEBUG_FS-unset composition: every debugfs operation is the no-op stub,
/// and the domain-chain walk is dead but preserved in structure.  The only
/// machine-relevant effects are the sd_sysctl_cpus mask updates.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "update_sched_domain_debugfs"]
pub(crate) unsafe extern "C" fn update_sched_domain_debugfs_impl() {
    // SAFETY: upstream contract.
    unsafe {
        // debugfs_create_dir is the ERR_PTR(-ENODEV) stub, so after
        // sched_init_debug runs debugfs_sched is non-null and this guard
        // passes exactly as upstream; before init it is null.
        if core::ptr::read_volatile(core::ptr::addr_of!(DEBUGFS_SCHED)).is_null() {
            return;
        }

        if !core::ptr::read_volatile(core::ptr::addr_of!(SCHED_DEBUG_VERBOSE)) {
            return;
        }

        // cpumask_available() is constant true with CPUMASK_OFFSTICK unset;
        // alloc_cpumask_var is the no-op true composition.
        // First invocation copies cpu_possible_mask.
        static mut INITIALIZED: bool = false;
        if !core::ptr::read_volatile(core::ptr::addr_of!(INITIALIZED)) {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(SD_SYSCTL_CPUS),
                core::ptr::read_volatile(core::ptr::addr_of!(__cpu_possible_mask).cast::<c_ulong>()),
            );
            core::ptr::write_volatile(core::ptr::addr_of_mut!(INITIALIZED), true);
        }

        if core::ptr::read_volatile(core::ptr::addr_of!(SD_DENTRY)).is_null() {
            // sd_dentry = debugfs_create_dir(...) — the ERR_PTR stub value.
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(SD_DENTRY),
                (-12i64) as usize as *mut c_void, // ERR_PTR(-ENODEV)
            );
            if core::ptr::read_volatile(core::ptr::addr_of!(SD_SYSCTL_CPUS)) == 0 {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!(SD_SYSCTL_CPUS),
                    core::ptr::read_volatile(core::ptr::addr_of!(__cpu_online_mask).cast::<c_ulong>()),
                );
            }
        }

        // The per-cpu loop's debugfs operations are all stubs; the residual
        // effect is clearing each cpu bit in sd_sysctl_cpus.
        let mut mask = core::ptr::read_volatile(core::ptr::addr_of!(SD_SYSCTL_CPUS));
        let ncpus = core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as usize;
        let mut cpu = 0usize;
        while cpu < ncpus {
            if (mask >> cpu) & 1 != 0 {
                mask &= !(1 as c_ulong) << cpu;
            }
            cpu += 1;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!(SD_SYSCTL_CPUS), mask);
    }
}

/// Upstream `dirty_sched_domain_sysctl`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "dirty_sched_domain_sysctl"]
pub(crate) unsafe extern "C" fn dirty_sched_domain_sysctl_impl(cpu: c_int) {
    // SAFETY: upstream contract; cpumask_available constant true.
    unsafe {
        let cur = core::ptr::read_volatile(core::ptr::addr_of!(SD_SYSCTL_CPUS));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(SD_SYSCTL_CPUS),
            cur | ((1 as c_ulong) << cpu),
        );
    }
}

/// Upstream `sched_init_debug` — the late_initcall body.  With DEBUG_FS
/// unset every creation call is the ERR_PTR stub; debugfs_sched becomes the
/// error-pointer value exactly as upstream's assignment composition.
///
/// # Safety
///
/// Initcall context.
#[link_section = ".init.text"]
#[export_name = "sched_init_debug"]
unsafe extern "C" fn sched_init_debug_impl() -> c_int {
    // SAFETY: upstream init contract.
    unsafe {
        // debugfs_sched = debugfs_create_dir("sched", NULL) — ERR_PTR(-ENODEV).
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(DEBUGFS_SCHED),
            (-12i64) as usize as *mut c_void,
        );
        // All other debugfs_create_* calls discard their stub results;
        // update_sched_domain_debugfs runs under the domains mutex.
        update_sched_domain_debugfs_impl();
        0
    }
}

// late_initcall(sched_init_debug) — level-7 initcall record with the exact
// oracle-mangled symbol name.
core::arch::global_asm!(
    ".pushsection .initcall7.init,\"a\",@progbits",
    "__initcall__kmod_build_utility__579_776_sched_init_debug7:",
    ".long sched_init_debug - .",
    ".popsection",
);
