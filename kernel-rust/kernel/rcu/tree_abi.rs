// SPDX-License-Identifier: GPL-2.0
//! ABI mirrors, machine primitives, static storage, linker tables, and exact
//! helper composition for the Linux 7.3.7 tree-RCU port.
//!
//! Active configuration facts: x86-64 SMP, NR_CPUS=2, HZ=250, TREE_RCU,
//! HOTPLUG_CPU, IRQ_WORK, context-tracking idle, no PREEMPT_RCU, no RCU_BOOST,
//! no RCU_NOCB_CPU, no NO_HZ, no strict GP, no lockdep/prove-RCU, no tracing,
//! no SYSCTL, no MAGIC_SYSRQ, and no debug objects.  Inactive preprocessor
//! surfaces are therefore represented only where the oracle still carries an
//! externally visible stub or compatibility hook.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

pub(crate) const HZ: c_ulong = 250;
pub(crate) const NR_CPUS: usize = 2;
pub(crate) const RCU_NUM_LVLS: usize = 1;
pub(crate) const NUM_RCU_NODES: usize = 1;
pub(crate) const RCU_SEQ_CTR_SHIFT: u32 = 2;
pub(crate) const RCU_SEQ_STATE_MASK: c_ulong = (1 << RCU_SEQ_CTR_SHIFT) - 1;
pub(crate) const RCU_SEQ_GP: c_ulong = RCU_SEQ_STATE_MASK + 1;
pub(crate) const RCU_JIFFIES_TILL_FORCE_QS: c_ulong = 1;
pub(crate) const RCU_JIFFIES_FQS_DIV: c_ulong = 256;
pub(crate) const RCU_FANOUT: c_int = 64;
pub(crate) const RCU_FANOUT_LEAF: c_int = 16;
pub(crate) const MSEC_PER_SEC: c_ulong = 1000;
pub(crate) const USEC_PER_SEC: c_ulong = 1000000;
pub(crate) const RCU_STALL_RAT_DELAY: c_ulong = 2;
pub(crate) const RCU_SR_NORMAL_LATCH_THR: c_long = 64;
pub(crate) const SR_MAX_USERS_WAKE_FROM_GP: usize = 5;
pub(crate) const SR_NORMAL_GP_WAIT_HEAD_MAX: usize = 5;
pub(crate) const RCU_WAIT_TAIL: usize = 3;
pub(crate) const RCU_DONE_TAIL: usize = 0;
pub(crate) const SEGCBLIST_ENABLED: u8 = 1;
pub(crate) const SEGCBLIST_OFFLOADED: u8 = 2;
pub(crate) const CT_RCU_WATCHING: i32 = 4;
pub(crate) const CT_RCU_WATCHING_MASK: i32 = !3; // GENMASK(31, 2) in the 32-bit atomic state word.
pub(crate) const CT_NESTING: usize = 8;
pub(crate) const CT_NMI_NESTING: usize = 0x10;
pub(crate) const CT_NESTING_IRQ_NONIDLE: i64 = 1i64 << 62;
pub(crate) const TASK_INTERRUPTIBLE: c_uint = 1;
pub(crate) const TASK_UNINTERRUPTIBLE: c_uint = 2;
pub(crate) const TASK_NOLOAD: c_uint = 0x400;
pub(crate) const TASK_IDLE: c_uint = TASK_UNINTERRUPTIBLE | TASK_NOLOAD;
pub(crate) const TASK_RUNNING: c_uint = 0;
pub(crate) const PREEMPT_NEED_RESCHED: c_ulong = 1 << (c_ulong::BITS - 1);
pub(crate) const SOFTIRQ_MASK: c_ulong = 0x0000_ff00;
pub(crate) const SOFTIRQ_OFFSET: c_ulong = 0x0000_0100;
pub(crate) const HARDIRQ_MASK: c_ulong = 0x0f00_0000;
pub(crate) const NMI_MASK: c_ulong = 0xf000_0000;
pub(crate) const ULONG_MAX: c_ulong = c_ulong::MAX;
pub(crate) const NSEC_PER_MSEC: c_long = 1_000_000;
pub(crate) const NSEC_PER_SEC: u64 = 1_000_000_000;
pub(crate) const RCU_STALL_NORMAL_DELTA: c_ulong = 0;
pub(crate) const RCU_CPU_STALL_TIMEOUT: c_int = 21;
pub(crate) const WORK_OFFQ_POOL_BITS: u32 = 31;
pub(crate) const WORK_OFFQ_POOL_SHIFT: u32 = 21;
pub(crate) const WORK_OFFQ_POOL_NONE: c_ulong = (1 << WORK_OFFQ_POOL_BITS) - 1;
pub(crate) const WORK_STRUCT_NO_POOL: c_ulong = WORK_OFFQ_POOL_NONE << WORK_OFFQ_POOL_SHIFT;
pub(crate) const WORK_STRUCT_STATIC: c_ulong = 0;
pub(crate) const RCU_GP_FLAG_INIT: i16 = 0x1;
pub(crate) const RCU_GP_FLAG_FQS: i16 = 0x2;
pub(crate) const RCU_GP_FLAG_OVLD: i16 = 0x4;
pub(crate) const RCU_GP_IDLE: i16 = 0;
pub(crate) const RCU_GP_WAIT_GPS: i16 = 1;
pub(crate) const RCU_GP_DONE_GPS: i16 = 2;
pub(crate) const RCU_GP_ONOFF: i16 = 3;
pub(crate) const RCU_GP_INIT: i16 = 4;
pub(crate) const RCU_GP_WAIT_FQS: i16 = 5;
pub(crate) const RCU_GP_DOING_FQS: i16 = 6;
pub(crate) const RCU_GP_CLEANUP: i16 = 7;
pub(crate) const RCU_GP_CLEANED: i16 = 8;
pub(crate) const RCU_KTHREAD_STOPPED: c_uint = 0;
pub(crate) const RCU_KTHREAD_RUNNING: c_uint = 1;
pub(crate) const RCU_KTHREAD_WAITING: c_uint = 2;
pub(crate) const RCU_KTHREAD_OFFCPU: c_uint = 3;
pub(crate) const RCU_KTHREAD_YIELDING: c_uint = 4;
pub(crate) const DEFER_QS_IDLE: c_int = 0;
pub(crate) const DEFER_QS_PENDING: c_int = 1;
pub(crate) const RCU_SOFTIRQ: c_int = 9;
pub(crate) const CPUTIME_SYSTEM: usize = 2;
pub(crate) const CPUTIME_SOFTIRQ: usize = 3;
pub(crate) const CPUTIME_IRQ: usize = 4;
pub(crate) const NR_SOFTIRQS: usize = 10;
pub(crate) const GFP_KERNEL: bindings::gfp_t = 0xcc0;
pub(crate) const NUMA_NO_NODE: c_int = -1;
pub(crate) const EPERM: c_int = 1;
pub(crate) const ENOENT: c_int = 2;
pub(crate) const EINTR: c_int = 4;
pub(crate) const ENOMEM: c_int = 12;
pub(crate) const EINVAL: c_int = 22;
pub(crate) const ERANGE: c_int = 34;
pub(crate) const NOTIFY_DONE: c_int = 0;
pub(crate) const NOTIFY_BAD: c_int = -2;
pub(crate) const CPUHP_RCUTREE_PREP: c_int = 36;
pub(crate) const PER_RCU_NODE_PERIOD: c_ulong = 3;
pub(crate) const DEFAULT_RCU_BLIMIT: c_long = 10;
pub(crate) const DEFAULT_RCU_QHIMARK: c_long = 10000;
pub(crate) const DEFAULT_RCU_QLOMARK: c_long = 100;
pub(crate) const DEFAULT_RCU_QOVLD: c_long = 2 * DEFAULT_RCU_QHIMARK;

macro_rules! zeroed_c_storage {
    () => {{
        // SAFETY: Every use is a C ABI storage object for which all-zero bytes
        // are the valid C zero-initialized state: integers, raw pointers,
        // locks, lists, atomics, function-pointer options, and nested objects
        // composed only of those representations.
        unsafe { core::mem::zeroed() }
    }};
}
pub(crate) use zeroed_c_storage;

macro_rules! container_of {
    ($ptr:expr, $type:ty, $member:ident) => {{
        ($ptr as *mut u8).wrapping_sub(core::mem::offset_of!($type, $member)) as *mut $type
    }};
}
pub(crate) use container_of;

/// Exact internal layout of `union rcu_noqs`.
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) union RcuNoqs {
    pub(crate) b: RcuNoqsBits,
    pub(crate) s: u16,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub(crate) struct RcuNoqsBits {
    pub(crate) norm: u8,
    pub(crate) exp: u8,
}

const _: () = assert!(core::mem::size_of::<RcuNoqs>() == 2);

/// Exact `struct rcu_snap_record` layout.
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct RcuSnapRecord {
    pub(crate) gp_seq: c_ulong,
    pub(crate) cputime_irq: u64,
    pub(crate) cputime_softirq: u64,
    pub(crate) cputime_system: u64,
    pub(crate) nr_hardirqs: c_ulong,
    pub(crate) nr_softirqs: c_uint,
    pub(crate) _pad0: u32,
    pub(crate) nr_csw: u64,
    pub(crate) jiffies: c_ulong,
}

const _: () = assert!(core::mem::size_of::<RcuSnapRecord>() == 0x40);
const _: () = assert!(core::mem::offset_of!(RcuSnapRecord, nr_csw) == 0x30);
const _: () = assert!(core::mem::offset_of!(RcuSnapRecord, jiffies) == 0x38);

/// Exact `struct rcu_exp_work` layout.
#[repr(C)]
pub(crate) struct RcuExpWork {
    pub(crate) rew_s: c_ulong,
    pub(crate) rew_work: bindings::kthread_work,
}

const _: () = assert!(core::mem::size_of::<RcuExpWork>() == 0x30);
const _: () = assert!(core::mem::offset_of!(RcuExpWork, rew_work) == 8);

/// Exact `struct rcu_node` layout in the active no-NOCB configuration.
#[repr(C, align(64))]
pub(crate) struct RcuNode {
    pub(crate) lock: bindings::raw_spinlock_t,
    pub(crate) _pad0: u32,
    pub(crate) gp_seq: c_ulong,
    pub(crate) gp_seq_needed: c_ulong,
    pub(crate) completedqs: c_ulong,
    pub(crate) qsmask: c_ulong,
    pub(crate) rcu_gp_init_mask: c_ulong,
    pub(crate) qsmaskinit: c_ulong,
    pub(crate) qsmaskinitnext: c_ulong,
    pub(crate) expmask: c_ulong,
    pub(crate) expmaskinit: c_ulong,
    pub(crate) expmaskinitnext: c_ulong,
    pub(crate) exp_kworker: *mut bindings::kthread_worker,
    pub(crate) cbovldmask: c_ulong,
    pub(crate) ffmask: c_ulong,
    pub(crate) grpmask: c_ulong,
    pub(crate) grplo: c_int,
    pub(crate) grphi: c_int,
    pub(crate) grpnum: u8,
    pub(crate) level: u8,
    pub(crate) wait_blkd_tasks: bool,
    pub(crate) _pad1: [u8; 5],
    pub(crate) parent: *mut RcuNode,
    pub(crate) blkd_tasks: bindings::list_head,
    pub(crate) gp_tasks: *mut bindings::list_head,
    pub(crate) exp_tasks: *mut bindings::list_head,
    pub(crate) boost_tasks: *mut bindings::list_head,
    pub(crate) boost_mtx: bindings::rt_mutex,
    pub(crate) boost_time: c_ulong,
    pub(crate) kthread_mutex: bindings::mutex,
    pub(crate) boost_kthread_task: *mut bindings::task_struct,
    pub(crate) boost_kthread_status: c_uint,
    pub(crate) _pad2: u32,
    pub(crate) n_boosts: c_ulong,
    pub(crate) _pad3: [u8; 0x30],
    pub(crate) fqslock: bindings::raw_spinlock_t,
    pub(crate) _pad4: [u8; 0x3c],
    pub(crate) exp_lock: bindings::spinlock_t,
    pub(crate) _pad5: u32,
    pub(crate) exp_seq_rq: c_ulong,
    pub(crate) exp_wq: [bindings::wait_queue_head; 4],
    pub(crate) rew: RcuExpWork,
    pub(crate) exp_need_flush: bool,
    pub(crate) _pad6: [u8; 3],
    pub(crate) exp_poll_lock: bindings::raw_spinlock_t,
    pub(crate) exp_seq_poll_rq: c_ulong,
    pub(crate) exp_poll_wq: bindings::work_struct,
    pub(crate) _pad7: [u8; 0x30],
}

const _: () = assert!(core::mem::size_of::<RcuNode>() == 0x280);
const _: () = assert!(core::mem::align_of::<RcuNode>() == 64);
const _: () = assert!(core::mem::offset_of!(RcuNode, lock) == 0x0);
const _: () = assert!(core::mem::offset_of!(RcuNode, gp_seq) == 0x8);
const _: () = assert!(core::mem::offset_of!(RcuNode, gp_seq_needed) == 0x10);
const _: () = assert!(core::mem::offset_of!(RcuNode, completedqs) == 0x18);
const _: () = assert!(core::mem::offset_of!(RcuNode, qsmask) == 0x20);
const _: () = assert!(core::mem::offset_of!(RcuNode, rcu_gp_init_mask) == 0x28);
const _: () = assert!(core::mem::offset_of!(RcuNode, qsmaskinit) == 0x30);
const _: () = assert!(core::mem::offset_of!(RcuNode, qsmaskinitnext) == 0x38);
const _: () = assert!(core::mem::offset_of!(RcuNode, expmask) == 0x40);
const _: () = assert!(core::mem::offset_of!(RcuNode, expmaskinit) == 0x48);
const _: () = assert!(core::mem::offset_of!(RcuNode, expmaskinitnext) == 0x50);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_kworker) == 0x58);
const _: () = assert!(core::mem::offset_of!(RcuNode, cbovldmask) == 0x60);
const _: () = assert!(core::mem::offset_of!(RcuNode, ffmask) == 0x68);
const _: () = assert!(core::mem::offset_of!(RcuNode, grpmask) == 0x70);
const _: () = assert!(core::mem::offset_of!(RcuNode, grplo) == 0x78);
const _: () = assert!(core::mem::offset_of!(RcuNode, grphi) == 0x7c);
const _: () = assert!(core::mem::offset_of!(RcuNode, grpnum) == 0x80);
const _: () = assert!(core::mem::offset_of!(RcuNode, level) == 0x81);
const _: () = assert!(core::mem::offset_of!(RcuNode, wait_blkd_tasks) == 0x82);
const _: () = assert!(core::mem::offset_of!(RcuNode, parent) == 0x88);
const _: () = assert!(core::mem::offset_of!(RcuNode, blkd_tasks) == 0x90);
const _: () = assert!(core::mem::offset_of!(RcuNode, gp_tasks) == 0xa0);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_tasks) == 0xa8);
const _: () = assert!(core::mem::offset_of!(RcuNode, boost_tasks) == 0xb0);
const _: () = assert!(core::mem::offset_of!(RcuNode, boost_mtx) == 0xb8);
const _: () = assert!(core::mem::offset_of!(RcuNode, boost_time) == 0xd8);
const _: () = assert!(core::mem::offset_of!(RcuNode, kthread_mutex) == 0xe0);
const _: () = assert!(core::mem::offset_of!(RcuNode, boost_kthread_task) == 0xf8);
const _: () = assert!(core::mem::offset_of!(RcuNode, boost_kthread_status) == 0x100);
const _: () = assert!(core::mem::offset_of!(RcuNode, n_boosts) == 0x108);
const _: () = assert!(core::mem::offset_of!(RcuNode, fqslock) == 0x140);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_lock) == 0x180);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_seq_rq) == 0x188);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_wq) == 0x190);
const _: () = assert!(core::mem::offset_of!(RcuNode, rew) == 0x1f0);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_need_flush) == 0x220);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_poll_lock) == 0x224);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_seq_poll_rq) == 0x228);
const _: () = assert!(core::mem::offset_of!(RcuNode, exp_poll_wq) == 0x230);

/// Exact active `struct rcu_data` layout (no NOCB fields).
#[repr(C)]
pub(crate) struct RcuData {
    pub(crate) gp_seq: c_ulong,
    pub(crate) gp_seq_needed: c_ulong,
    pub(crate) cpu_no_qs: RcuNoqs,
    pub(crate) core_needs_qs: bool,
    pub(crate) beenonline: bool,
    pub(crate) gpwrap: bool,
    pub(crate) _pad0: [u8; 3],
    pub(crate) gpwrap_count: c_uint,
    pub(crate) cpu_started: bool,
    pub(crate) _pad1: [u8; 3],
    pub(crate) mynode: *mut RcuNode,
    pub(crate) grpmask: c_ulong,
    pub(crate) ticks_this_gp: c_ulong,
    pub(crate) defer_qs_iw: bindings::irq_work,
    pub(crate) defer_qs_pending: c_int,
    pub(crate) _pad2: u32,
    pub(crate) strict_work: bindings::work_struct,
    pub(crate) cblist: bindings::rcu_segcblist,
    pub(crate) qlen_last_fqs_check: c_long,
    pub(crate) n_cbs_invoked: c_ulong,
    pub(crate) n_force_qs_snap: c_ulong,
    pub(crate) blimit: c_long,
    pub(crate) watching_snap: c_int,
    pub(crate) rcu_need_heavy_qs: bool,
    pub(crate) rcu_urgent_qs: bool,
    pub(crate) rcu_forced_tick: bool,
    pub(crate) rcu_forced_tick_exp: bool,
    pub(crate) barrier_seq_snap: c_ulong,
    pub(crate) barrier_head: bindings::callback_head,
    pub(crate) exp_watching_snap: c_int,
    pub(crate) _pad4: u32,
    pub(crate) rcu_cpu_kthread_task: *mut bindings::task_struct,
    pub(crate) rcu_cpu_kthread_status: c_uint,
    pub(crate) rcu_cpu_has_work: c_char,
    pub(crate) _pad5: [u8; 3],
    pub(crate) rcuc_activity: c_ulong,
    pub(crate) softirq_snap: c_uint,
    pub(crate) _pad6: u32,
    pub(crate) rcu_iw: bindings::irq_work,
    pub(crate) rcu_iw_pending: bool,
    pub(crate) _pad7: [u8; 7],
    pub(crate) rcu_iw_gp_seq: c_ulong,
    pub(crate) rcu_ofl_gp_seq: c_ulong,
    pub(crate) rcu_ofl_gp_state: i16,
    pub(crate) _pad8: [u8; 6],
    pub(crate) rcu_onl_gp_seq: c_ulong,
    pub(crate) rcu_onl_gp_state: i16,
    pub(crate) _pad9: [u8; 6],
    pub(crate) last_fqs_resched: c_ulong,
    pub(crate) last_sched_clock: c_ulong,
    pub(crate) snap_record: RcuSnapRecord,
    pub(crate) lazy_len: c_long,
    pub(crate) cpu: c_int,
    pub(crate) _pad10: u32,
}

const _: () = assert!(core::mem::size_of::<RcuData>() == 0x230);
const _: () = assert!(core::mem::offset_of!(RcuData, gp_seq) == 0x0);
const _: () = assert!(core::mem::offset_of!(RcuData, gp_seq_needed) == 0x8);
const _: () = assert!(core::mem::offset_of!(RcuData, cpu_no_qs) == 0x10);
const _: () = assert!(core::mem::offset_of!(RcuData, core_needs_qs) == 0x12);
const _: () = assert!(core::mem::offset_of!(RcuData, beenonline) == 0x13);
const _: () = assert!(core::mem::offset_of!(RcuData, gpwrap) == 0x14);
const _: () = assert!(core::mem::offset_of!(RcuData, gpwrap_count) == 0x18);
const _: () = assert!(core::mem::offset_of!(RcuData, cpu_started) == 0x1c);
const _: () = assert!(core::mem::offset_of!(RcuData, mynode) == 0x20);
const _: () = assert!(core::mem::offset_of!(RcuData, grpmask) == 0x28);
const _: () = assert!(core::mem::offset_of!(RcuData, ticks_this_gp) == 0x30);
const _: () = assert!(core::mem::offset_of!(RcuData, defer_qs_iw) == 0x38);
const _: () = assert!(core::mem::offset_of!(RcuData, defer_qs_pending) == 0x58);
const _: () = assert!(core::mem::offset_of!(RcuData, strict_work) == 0x60);
const _: () = assert!(core::mem::offset_of!(RcuData, cblist) == 0x80);
const _: () = assert!(core::mem::offset_of!(RcuData, qlen_last_fqs_check) == 0x118);
const _: () = assert!(core::mem::offset_of!(RcuData, n_cbs_invoked) == 0x120);
const _: () = assert!(core::mem::offset_of!(RcuData, n_force_qs_snap) == 0x128);
const _: () = assert!(core::mem::offset_of!(RcuData, blimit) == 0x130);
const _: () = assert!(core::mem::offset_of!(RcuData, watching_snap) == 0x138);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_need_heavy_qs) == 0x13c);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_urgent_qs) == 0x13d);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_forced_tick) == 0x13e);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_forced_tick_exp) == 0x13f);
const _: () = assert!(core::mem::offset_of!(RcuData, barrier_seq_snap) == 0x140);
const _: () = assert!(core::mem::offset_of!(RcuData, barrier_head) == 0x148);
const _: () = assert!(core::mem::offset_of!(RcuData, exp_watching_snap) == 0x158);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_cpu_kthread_task) == 0x160);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_cpu_kthread_status) == 0x168);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_cpu_has_work) == 0x16c);
const _: () = assert!(core::mem::offset_of!(RcuData, rcuc_activity) == 0x170);
const _: () = assert!(core::mem::offset_of!(RcuData, softirq_snap) == 0x178);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_iw) == 0x180);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_iw_pending) == 0x1a0);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_iw_gp_seq) == 0x1a8);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_ofl_gp_seq) == 0x1b0);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_ofl_gp_state) == 0x1b8);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_onl_gp_seq) == 0x1c0);
const _: () = assert!(core::mem::offset_of!(RcuData, rcu_onl_gp_state) == 0x1c8);
const _: () = assert!(core::mem::offset_of!(RcuData, last_fqs_resched) == 0x1d0);
const _: () = assert!(core::mem::offset_of!(RcuData, last_sched_clock) == 0x1d8);
const _: () = assert!(core::mem::offset_of!(RcuData, snap_record) == 0x1e0);
const _: () = assert!(core::mem::offset_of!(RcuData, lazy_len) == 0x220);
const _: () = assert!(core::mem::offset_of!(RcuData, cpu) == 0x228);

/// Exact `struct sr_wait_node` layout.
#[repr(C)]
pub(crate) struct SrWaitNode {
    pub(crate) inuse: bindings::atomic_t,
    pub(crate) _pad0: u32,
    pub(crate) node: bindings::llist_node,
}

const _: () = assert!(core::mem::size_of::<SrWaitNode>() == 0x10);
const _: () = assert!(core::mem::offset_of!(SrWaitNode, node) == 8);

/// Exact `struct rcu_synchronize` layout used by synchronize_rcu().
#[repr(C)]
pub(crate) struct RcuSynchronize {
    pub(crate) head: bindings::callback_head,
    pub(crate) completion: bindings::completion,
    pub(crate) oldstate: bindings::rcu_gp_seq,
}

const _: () = assert!(core::mem::size_of::<RcuSynchronize>() == 0x40);
const _: () = assert!(core::mem::offset_of!(RcuSynchronize, completion) == 0x10);
const _: () = assert!(core::mem::offset_of!(RcuSynchronize, oldstate) == 0x30);

/// Exact active `struct rcu_state` layout.
#[repr(C, align(64))]
pub(crate) struct RcuState {
    pub(crate) node: [RcuNode; NUM_RCU_NODES],
    pub(crate) level: [*mut RcuNode; RCU_NUM_LVLS + 1],
    pub(crate) ncpus: c_int,
    pub(crate) n_online_cpus: c_int,
    pub(crate) _pad0: [u8; 0x28],
    pub(crate) gp_seq: c_ulong,
    pub(crate) gp_max: c_ulong,
    pub(crate) gp_kthread: *mut bindings::task_struct,
    pub(crate) gp_wq: bindings::swait_queue_head,
    pub(crate) gp_flags: i16,
    pub(crate) gp_state: i16,
    pub(crate) _pad1: u32,
    pub(crate) gp_wake_time: c_ulong,
    pub(crate) gp_wake_seq: c_ulong,
    pub(crate) gp_seq_polled: c_ulong,
    pub(crate) gp_seq_polled_snap: c_ulong,
    pub(crate) gp_seq_polled_exp_snap: c_ulong,
    pub(crate) barrier_mutex: bindings::mutex,
    pub(crate) barrier_cpu_count: bindings::atomic_t,
    pub(crate) _pad2: u32,
    pub(crate) barrier_completion: bindings::completion,
    pub(crate) barrier_sequence: c_ulong,
    pub(crate) barrier_lock: bindings::raw_spinlock_t,
    pub(crate) _pad3: u32,
    pub(crate) exp_mutex: bindings::mutex,
    pub(crate) exp_wake_mutex: bindings::mutex,
    pub(crate) expedited_sequence: c_ulong,
    pub(crate) expedited_wq: bindings::swait_queue_head,
    pub(crate) ncpus_snap: c_int,
    pub(crate) cbovld: u8,
    pub(crate) cbovldnext: u8,
    pub(crate) _pad4: [u8; 2],
    pub(crate) jiffies_force_qs: c_ulong,
    pub(crate) jiffies_kick_kthreads: c_ulong,
    pub(crate) n_force_qs: c_ulong,
    pub(crate) gp_start: c_ulong,
    pub(crate) gp_end: c_ulong,
    pub(crate) gp_activity: c_ulong,
    pub(crate) gp_req_activity: c_ulong,
    pub(crate) jiffies_stall: c_ulong,
    pub(crate) nr_fqs_jiffies_stall: c_int,
    pub(crate) _pad5: u32,
    pub(crate) jiffies_resched: c_ulong,
    pub(crate) n_force_qs_gpstart: c_ulong,
    pub(crate) name: *const c_char,
    pub(crate) abbr: c_char,
    pub(crate) _pad6: [u8; 0x17],
    pub(crate) ofl_lock: bindings::arch_spinlock_t,
    pub(crate) _pad7: u32,
    pub(crate) srs_next: bindings::llist_head,
    pub(crate) srs_wait_tail: *mut bindings::llist_node,
    pub(crate) srs_done_tail: *mut bindings::llist_node,
    pub(crate) srs_wait_nodes: [SrWaitNode; SR_NORMAL_GP_WAIT_HEAD_MAX],
    pub(crate) srs_cleanup_work: bindings::work_struct,
    pub(crate) srs_cleanups_pending: bindings::atomic_t,
    pub(crate) _pad8: [u8; 0x2c],
}

const _: () = assert!(core::mem::size_of::<RcuState>() == 0x500);
const _: () = assert!(core::mem::align_of::<RcuState>() == 64);
const _: () = assert!(core::mem::offset_of!(RcuState, node) == 0x0);
const _: () = assert!(core::mem::offset_of!(RcuState, level) == 0x280);
const _: () = assert!(core::mem::offset_of!(RcuState, ncpus) == 0x290);
const _: () = assert!(core::mem::offset_of!(RcuState, n_online_cpus) == 0x294);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_seq) == 0x2c0);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_max) == 0x2c8);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_kthread) == 0x2d0);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_wq) == 0x2d8);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_flags) == 0x2f0);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_state) == 0x2f2);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_wake_time) == 0x2f8);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_wake_seq) == 0x300);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_seq_polled) == 0x308);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_seq_polled_snap) == 0x310);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_seq_polled_exp_snap) == 0x318);
const _: () = assert!(core::mem::offset_of!(RcuState, barrier_mutex) == 0x320);
const _: () = assert!(core::mem::offset_of!(RcuState, barrier_cpu_count) == 0x338);
const _: () = assert!(core::mem::offset_of!(RcuState, barrier_completion) == 0x340);
const _: () = assert!(core::mem::offset_of!(RcuState, barrier_sequence) == 0x360);
const _: () = assert!(core::mem::offset_of!(RcuState, barrier_lock) == 0x368);
const _: () = assert!(core::mem::offset_of!(RcuState, exp_mutex) == 0x370);
const _: () = assert!(core::mem::offset_of!(RcuState, exp_wake_mutex) == 0x388);
const _: () = assert!(core::mem::offset_of!(RcuState, expedited_sequence) == 0x3a0);
const _: () = assert!(core::mem::offset_of!(RcuState, expedited_wq) == 0x3a8);
const _: () = assert!(core::mem::offset_of!(RcuState, ncpus_snap) == 0x3c0);
const _: () = assert!(core::mem::offset_of!(RcuState, cbovld) == 0x3c4);
const _: () = assert!(core::mem::offset_of!(RcuState, cbovldnext) == 0x3c5);
const _: () = assert!(core::mem::offset_of!(RcuState, jiffies_force_qs) == 0x3c8);
const _: () = assert!(core::mem::offset_of!(RcuState, jiffies_kick_kthreads) == 0x3d0);
const _: () = assert!(core::mem::offset_of!(RcuState, n_force_qs) == 0x3d8);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_start) == 0x3e0);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_end) == 0x3e8);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_activity) == 0x3f0);
const _: () = assert!(core::mem::offset_of!(RcuState, gp_req_activity) == 0x3f8);
const _: () = assert!(core::mem::offset_of!(RcuState, jiffies_stall) == 0x400);
const _: () = assert!(core::mem::offset_of!(RcuState, nr_fqs_jiffies_stall) == 0x408);
const _: () = assert!(core::mem::offset_of!(RcuState, jiffies_resched) == 0x410);
const _: () = assert!(core::mem::offset_of!(RcuState, n_force_qs_gpstart) == 0x418);
const _: () = assert!(core::mem::offset_of!(RcuState, name) == 0x420);
const _: () = assert!(core::mem::offset_of!(RcuState, abbr) == 0x428);
const _: () = assert!(core::mem::offset_of!(RcuState, ofl_lock) == 0x440);
const _: () = assert!(core::mem::offset_of!(RcuState, srs_next) == 0x448);
const _: () = assert!(core::mem::offset_of!(RcuState, srs_wait_tail) == 0x450);
const _: () = assert!(core::mem::offset_of!(RcuState, srs_done_tail) == 0x458);
const _: () = assert!(core::mem::offset_of!(RcuState, srs_wait_nodes) == 0x460);
const _: () = assert!(core::mem::offset_of!(RcuState, srs_cleanup_work) == 0x4b0);
const _: () = assert!(core::mem::offset_of!(RcuState, srs_cleanups_pending) == 0x4d0);

/// Exact `struct smp_hotplug_thread` ABI used by smpboot.
#[repr(C)]
pub(crate) struct SmpHotplugThread {
    pub(crate) store: *mut *mut bindings::task_struct,
    pub(crate) list: bindings::list_head,
    pub(crate) thread_should_run: Option<unsafe extern "C" fn(cpu: c_uint) -> c_int>,
    pub(crate) thread_fn: Option<unsafe extern "C" fn(cpu: c_uint)>,
    pub(crate) create: Option<unsafe extern "C" fn(cpu: c_uint)>,
    pub(crate) setup: Option<unsafe extern "C" fn(cpu: c_uint)>,
    pub(crate) cleanup: Option<unsafe extern "C" fn(cpu: c_uint, online: bool)>,
    pub(crate) park: Option<unsafe extern "C" fn(cpu: c_uint)>,
    pub(crate) unpark: Option<unsafe extern "C" fn(cpu: c_uint)>,
    pub(crate) selfparking: bool,
    pub(crate) _pad0: [u8; 7],
    pub(crate) thread_comm: *const c_char,
}

const _: () = assert!(core::mem::size_of::<SmpHotplugThread>() == 0x60);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, list) == 8);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, thread_should_run) == 0x18);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, thread_fn) == 0x20);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, create) == 0x28);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, setup) == 0x30);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, cleanup) == 0x38);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, park) == 0x40);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, unpark) == 0x48);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, selfparking) == 0x50);
const _: () = assert!(core::mem::offset_of!(SmpHotplugThread, thread_comm) == 0x58);

// ---- Static and per-CPU state ---------------------------------------------

// Upstream per-cpu `rcu_data` template.  Assembly is used for the exact
// shared-aligned per-cpu section name, 64-byte object alignment, 0x230 byte
// object size, and single nonzero `.gpwrap = true` initializer byte.
core::arch::global_asm!(
    ".pushsection .data..percpu..shared_aligned,\"wa\",@progbits",
    ".p2align 6",
    ".type rcu_data,@object",
    "rcu_data:",
    ".zero 0x14",
    ".byte 1", /* gpwrap = true at offset 0x14 */
    ".zero 0x21b",
    ".size rcu_data,0x230",
    ".popsection",
);

unsafe extern "C" {
    #[link_name = "rcu_data"]
    pub(crate) static rcu_data_base: RcuData;
}

/// Upstream singleton `struct rcu_state rcu_state`.
#[export_name = "rcu_state"]
pub(crate) static mut rcu_state: RcuState = {
    let mut rsp: RcuState = zeroed_c_storage!();
    rsp.level[0] = unsafe { core::ptr::addr_of_mut!(rcu_state.node) as *mut RcuNode };
    rsp.gp_state = RCU_GP_IDLE;
    rsp.gp_seq = 0usize.wrapping_sub(300) << RCU_SEQ_CTR_SHIFT;
    rsp.name = b"rcu_sched\0".as_ptr().cast();
    rsp.abbr = b's' as c_char;
    rsp.srs_cleanup_work.data.counter = WORK_STRUCT_NO_POOL as i64;
    rsp.srs_cleanup_work.entry.next = unsafe {
        core::ptr::addr_of_mut!(rcu_state.srs_cleanup_work.entry)
    };
    rsp.srs_cleanup_work.entry.prev = unsafe {
        core::ptr::addr_of_mut!(rcu_state.srs_cleanup_work.entry)
    };
    rsp.srs_cleanup_work.func = Some(crate::tree_sync::rcu_sr_normal_gp_cleanup_work);
    rsp
};

#[export_name = "dump_tree"]
pub(crate) static mut dump_tree: bool = false;
#[export_name = "use_softirq"]
pub(crate) static mut use_softirq: bool = true;
#[export_name = "rcu_fanout_exact"]
pub(crate) static mut rcu_fanout_exact: bool = false;
#[export_name = "rcu_fanout_leaf"]
pub(crate) static mut rcu_fanout_leaf: c_int = 16;
#[export_name = "num_rcu_lvl"]
pub(crate) static mut num_rcu_lvl: [c_int; RCU_NUM_LVLS] = [1];
#[export_name = "rcu_num_lvls"]
#[link_section = ".data..read_mostly"]
pub(crate) static mut rcu_num_lvls: c_int = 1;
#[export_name = "rcu_num_nodes"]
#[link_section = ".data..read_mostly"]
pub(crate) static mut rcu_num_nodes: c_int = 1;
#[export_name = "rcu_scheduler_active"]
#[link_section = ".data..read_mostly"]
pub(crate) static mut rcu_scheduler_active: c_int = 0;
#[export_name = "rcu_scheduler_fully_active"]
#[link_section = ".data..read_mostly"]
pub(crate) static mut rcu_scheduler_fully_active: c_int = 0;

#[export_name = "kthread_prio"]
pub(crate) static mut kthread_prio: c_int = 0;
#[export_name = "gp_preinit_delay"]
pub(crate) static mut gp_preinit_delay: c_int = 0;
#[export_name = "gp_init_delay"]
pub(crate) static mut gp_init_delay: c_int = 0;
#[export_name = "gp_cleanup_delay"]
pub(crate) static mut gp_cleanup_delay: c_int = 0;
#[export_name = "nohz_full_patience_delay"]
pub(crate) static mut nohz_full_patience_delay: c_int = 0;
pub(crate) static mut nohz_full_patience_delay_jiffies: c_int = 0;

#[export_name = "blimit"]
pub(crate) static mut blimit: c_long = DEFAULT_RCU_BLIMIT;
#[export_name = "qhimark"]
pub(crate) static mut qhimark: c_long = DEFAULT_RCU_QHIMARK;
#[export_name = "qlowmark"]
pub(crate) static mut qlowmark: c_long = DEFAULT_RCU_QLOMARK;
#[export_name = "qovld"]
pub(crate) static mut qovld: c_long = DEFAULT_RCU_QOVLD;
#[export_name = "qovld_calc"]
pub(crate) static mut qovld_calc: c_long = -1;
#[export_name = "jiffies_till_first_fqs"]
pub(crate) static mut jiffies_till_first_fqs: c_ulong = ULONG_MAX;
#[export_name = "jiffies_till_next_fqs"]
pub(crate) static mut jiffies_till_next_fqs: c_ulong = ULONG_MAX;
#[export_name = "rcu_kick_kthreads"]
pub(crate) static mut rcu_kick_kthreads: bool = false;
#[export_name = "rcu_divisor"]
pub(crate) static mut rcu_divisor: c_int = 7;
#[export_name = "rcu_resched_ns"]
pub(crate) static mut rcu_resched_ns: c_long = 3 * NSEC_PER_MSEC;
#[export_name = "jiffies_till_sched_qs"]
pub(crate) static mut jiffies_till_sched_qs: c_ulong = ULONG_MAX;
#[export_name = "jiffies_to_sched_qs"]
pub(crate) static mut jiffies_to_sched_qs: c_ulong = 0;
#[export_name = "seq_gpwrap_lag"]
pub(crate) static mut seq_gpwrap_lag: c_ulong = ULONG_MAX / 4;

#[export_name = "rcu_normal_wake_from_gp"]
pub(crate) static mut rcu_normal_wake_from_gp: c_int = 1;
#[export_name = "sync_wq"]
pub(crate) static mut sync_wq: *mut bindings::workqueue_struct = core::ptr::null_mut();
#[export_name = "rcu_sr_normal_count"]
pub(crate) static mut rcu_sr_normal_count: bindings::atomic64_t = bindings::atomic64_t { counter: 0 };
#[export_name = "rcu_sr_normal_latched"]
pub(crate) static mut rcu_sr_normal_latched: c_int = 0;

#[export_name = "rcu_barrier_last_throttle"]
pub(crate) static mut rcu_barrier_last_throttle: c_ulong = 0;
#[export_name = "do_rcu_barrier"]
pub(crate) static mut do_rcu_barrier: bindings::atomic_t = bindings::atomic_t { counter: 0 };

#[export_name = "rcu_gp_wq"]
pub(crate) static mut rcu_gp_wq: *mut bindings::workqueue_struct = core::ptr::null_mut();
#[export_name = "rcu_exp_gp_kworker"]
pub(crate) static mut rcu_exp_gp_kworker: *mut bindings::kthread_worker = core::ptr::null_mut();
#[export_name = "rcu_stall_cpumask"]
pub(crate) static mut rcu_stall_cpumask: bindings::cpumask = zeroed_c_storage!();
#[export_name = "rcu_exp_stall_cpumask"]
pub(crate) static mut rcu_exp_stall_cpumask: bindings::cpumask = zeroed_c_storage!();

#[export_name = "rcu_gp_slow_suppress"]
pub(crate) static mut rcu_gp_slow_suppress: *mut bindings::atomic_t = core::ptr::null_mut();
#[export_name = "csd_lock_suppress_rcu_stall"]
pub(crate) static mut csd_lock_suppress_rcu_stall: bool = false;
#[export_name = "sysrq_rcu"]
pub(crate) static mut sysrq_rcu: bool = false;
#[export_name = "sysctl_panic_on_rcu_stall"]
#[link_section = ".data..read_mostly"]
pub(crate) static mut sysctl_panic_on_rcu_stall: c_int = 0;
#[export_name = "sysctl_max_rcu_stall_to_panic"]
#[link_section = ".data..read_mostly"]
pub(crate) static mut sysctl_max_rcu_stall_to_panic: c_int = 0;

// ---- External kernel ABI ---------------------------------------------------

unsafe extern "C" {
    pub(crate) static jiffies: c_ulong;
    pub(crate) static __per_cpu_offset: [c_ulong; 0];
    pub(crate) static nr_cpu_ids: c_uint;
    pub(crate) static __num_online_cpus: c_int;
    pub(crate) static __cpu_online_mask: bindings::cpumask;
    pub(crate) static __cpu_possible_mask: bindings::cpumask;
    #[link_name = "context_tracking"]
    pub(crate) static context_tracking_base: u8;
    pub(crate) static kernel_cpustat: bindings::kernel_cpustat;
    pub(crate) static kstat: bindings::kernel_stat;
    pub(crate) static mut panic_notifier_list: bindings::atomic_notifier_head;

    pub(crate) static param_ops_bool: bindings::kernel_param_ops;
    pub(crate) static param_ops_int: bindings::kernel_param_ops;
    pub(crate) static param_ops_long: bindings::kernel_param_ops;
    pub(crate) static param_ops_ulong: bindings::kernel_param_ops;

    pub(crate) fn alloc_workqueue_noprof(
        fmt: *const c_char,
        flags: c_uint,
        max_active: c_int,
        ...
    ) -> *mut bindings::workqueue_struct;
    pub(crate) fn atomic_notifier_chain_register(nh: *mut bindings::atomic_notifier_head, n: *mut bindings::notifier_block) -> c_int;
    pub(crate) fn complete(x: *mut bindings::completion);
    pub(crate) fn __const_udelay(xloops: c_ulong);
    pub(crate) fn dump_cpu_task(cpu: c_int);
    pub(crate) fn finish_swait(q: *mut bindings::swait_queue_head, wait: *mut bindings::swait_queue);
    pub(crate) fn finish_wait(wq_head: *mut bindings::wait_queue_head, wait: *mut bindings::wait_queue_entry);
    pub(crate) fn idle_cpu(cpu: c_int) -> bool;
    pub(crate) fn __init_swait_queue_head(q: *mut bindings::swait_queue_head, name: *const c_char, key: *mut bindings::lock_class_key);
    pub(crate) fn init_wait_entry(wait: *mut bindings::wait_queue_entry, flags: c_int);
    pub(crate) fn __init_waitqueue_head(wq_head: *mut bindings::wait_queue_head, name: *const c_char, key: *mut bindings::lock_class_key);
    pub(crate) fn irq_work_queue_on(work: *mut bindings::irq_work, cpu: c_int) -> bool;
    pub(crate) fn kmem_dump_obj(obj: *const c_void);
    pub(crate) fn kstrtobool(s: *const c_char, res: *mut bool) -> c_int;
    pub(crate) fn kstrtoul(s: *const c_char, base: c_uint, res: *mut c_ulong) -> c_int;
    pub(crate) fn kstrtoull(s: *const c_char, base: c_uint, res: *mut u64) -> c_int;
    pub(crate) fn kthread_affine_preferred(p: *mut bindings::task_struct, mask: *const bindings::cpumask) -> c_int;
    pub(crate) fn kthread_create_on_node(threadfn: Option<unsafe extern "C" fn(*mut c_void) -> c_int>, data: *mut c_void, node: c_int, namefmt: *const c_char, ...) -> *mut bindings::task_struct;
    pub(crate) fn kthread_create_worker_on_node(flags: c_uint, node: c_int, namefmt: *const c_char, ...) -> *mut bindings::kthread_worker;
    pub(crate) fn kthread_flush_work(work: *mut bindings::kthread_work);
    pub(crate) fn kthread_queue_work(worker: *mut bindings::kthread_worker, work: *mut bindings::kthread_work) -> bool;
    pub(crate) fn __local_bh_enable_ip(ip: c_ulong, cnt: c_uint);
    pub(crate) fn local_clock() -> u64;
    pub(crate) fn __msecs_to_jiffies(msecs: c_ulong) -> c_ulong;
    pub(crate) fn mutex_init_generic(lock: *mut bindings::mutex);
    pub(crate) fn mutex_lock(lock: *mut bindings::mutex);
    pub(crate) fn mutex_trylock(lock: *mut bindings::mutex) -> bool;
    pub(crate) fn mutex_unlock(lock: *mut bindings::mutex);
    pub(crate) fn nbcon_cpu_emergency_enter();
    pub(crate) fn nbcon_cpu_emergency_exit();
    pub(crate) fn nr_context_switches() -> u64;
    pub(crate) fn nr_context_switches_cpu(cpu: c_int) -> u64;
    pub(crate) fn open_softirq(nr: c_int, action: Option<unsafe extern "C" fn()>);
    pub(crate) fn _printk(fmt: *const c_char, ...);
    pub(crate) fn __printk_deferred_enter();
    pub(crate) fn __printk_deferred_exit();
    pub(crate) fn panic(fmt: *const c_char, ...) -> !;
    pub(crate) fn param_get_ulong(buffer: *mut c_char, kp: *const bindings::kernel_param) -> c_int;
    pub(crate) fn preempt_schedule_thunk();
    pub(crate) fn preempt_schedule_notrace_thunk();
    pub(crate) fn prepare_to_swait_event(q: *mut bindings::swait_queue_head, wait: *mut bindings::swait_queue, state: c_int) -> c_long;
    pub(crate) fn prepare_to_wait_event(wq_head: *mut bindings::wait_queue_head, wait: *mut bindings::wait_queue_entry, state: c_int) -> c_long;
    pub(crate) fn queue_work_on(cpu: c_int, wq: *mut bindings::workqueue_struct, work: *mut bindings::work_struct) -> bool;
    pub(crate) fn raise_softirq(nr: c_uint);
    pub(crate) fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    pub(crate) fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    pub(crate) fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    pub(crate) fn _raw_spin_trylock(lock: *mut bindings::raw_spinlock_t) -> bool;
    pub(crate) fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    pub(crate) fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
    pub(crate) fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    pub(crate) fn resched_cpu(cpu: c_int);
    pub(crate) fn rcu_cblist_dequeue(rclp: *mut bindings::rcu_cblist) -> *mut bindings::callback_head;
    pub(crate) static rcu_cpu_stall_suppress: c_int;
    pub(crate) static rcu_cpu_stall_suppress_at_boot: c_int;
    pub(crate) fn rcu_early_boot_tests();
    pub(crate) static rcu_exp_cpu_stall_timeout: c_int;
    pub(crate) static rcu_cpu_stall_timeout: c_int;
    pub(crate) fn rcu_gp_is_expedited() -> bool;
    pub(crate) fn rcu_gp_is_normal() -> bool;
    pub(crate) fn rcu_inkernel_boot_has_ended() -> bool;
    pub(crate) fn rcupdate_announce_bootup_oddness();
    pub(crate) fn rcu_segcblist_accelerate(rsclp: *mut bindings::rcu_segcblist, gsp: *mut bindings::rcu_gp_seq) -> bool;
    pub(crate) fn rcu_segcblist_add_len(rsclp: *mut bindings::rcu_segcblist, v: c_long);
    pub(crate) fn rcu_segcblist_advance(rsclp: *mut bindings::rcu_segcblist);
    pub(crate) fn rcu_segcblist_disable(rsclp: *mut bindings::rcu_segcblist);
    pub(crate) fn rcu_segcblist_enqueue(rsclp: *mut bindings::rcu_segcblist, rhp: *mut bindings::callback_head);
    pub(crate) fn rcu_segcblist_entrain(rsclp: *mut bindings::rcu_segcblist, rhp: *mut bindings::callback_head) -> bool;
    pub(crate) fn rcu_segcblist_extract_done_cbs(rsclp: *mut bindings::rcu_segcblist, rclp: *mut bindings::rcu_cblist);
    pub(crate) fn rcu_segcblist_first_pend_cb(rsclp: *mut bindings::rcu_segcblist) -> *mut bindings::callback_head;
    pub(crate) fn rcu_segcblist_get_seglen(rsclp: *mut bindings::rcu_segcblist, seg: c_int) -> c_long;
    pub(crate) fn rcu_segcblist_init(rsclp: *mut bindings::rcu_segcblist);
    pub(crate) fn rcu_segcblist_insert_done_cbs(rsclp: *mut bindings::rcu_segcblist, rclp: *mut bindings::rcu_cblist);
    pub(crate) fn rcu_segcblist_merge(dst: *mut bindings::rcu_segcblist, src: *mut bindings::rcu_segcblist);
    pub(crate) fn rcu_segcblist_nextgp(rsclp: *mut bindings::rcu_segcblist, gsp: *mut bindings::rcu_gp_seq) -> bool;
    pub(crate) fn rcu_segcblist_n_segment_cbs(rsclp: *mut bindings::rcu_segcblist) -> c_long;
    pub(crate) fn rcu_segcblist_pend_cbs(rsclp: *mut bindings::rcu_segcblist) -> bool;
    pub(crate) fn rcu_segcblist_ready_cbs(rsclp: *mut bindings::rcu_segcblist) -> bool;
    pub(crate) fn rcu_test_sync_prims();
    pub(crate) fn sched_setscheduler_nocheck(p: *mut bindings::task_struct, policy: c_int, param: *const bindings::sched_param) -> c_int;
    pub(crate) fn sched_show_task(p: *mut bindings::task_struct);
    pub(crate) fn schedule();
    pub(crate) fn schedule_timeout(timeout: c_long) -> c_long;
    pub(crate) fn schedule_timeout_idle(timeout: c_long) -> c_long;
    pub(crate) fn schedule_timeout_uninterruptible(timeout: c_long) -> c_long;
    pub(crate) fn show_rcu_tasks_gp_kthreads();
    pub(crate) fn smpboot_register_percpu_thread(plug_thread: *mut SmpHotplugThread) -> c_int;
    pub(crate) fn smp_call_function_single(cpu: c_int, func: Option<unsafe extern "C" fn(*mut c_void)>, info: *mut c_void, wait: bool) -> c_int;
    pub(crate) fn snprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ...) -> c_int;
    pub(crate) fn sprintf(buf: *mut c_char, fmt: *const c_char, ...) -> c_int;
    pub(crate) fn swake_up_one(q: *mut bindings::swait_queue_head);
    pub(crate) fn task_curr(p: *const bindings::task_struct) -> bool;
    pub(crate) fn tasks_cblist_init_generic();
    pub(crate) fn wait_for_completion(x: *mut bindings::completion);
    pub(crate) fn __wait_rcu_gp(checktiny: bool, state: c_uint, n: c_int, crcu_array: *mut bindings::call_rcu_func_t, rs_array: *mut c_void);
    pub(crate) fn __wake_up(wq_head: *mut bindings::wait_queue_head, mode: c_uint, nr_exclusive: c_int, key: *mut c_void);
    pub(crate) fn wake_up_process(p: *mut bindings::task_struct) -> bool;
    pub(crate) fn rcu_tasks_qs(p: *mut bindings::task_struct, user: bool);
    pub(crate) static rcu_cpu_stall_cputime: c_int;
    pub(crate) static rcu_cpu_stall_ftrace_dump: c_int;
}

// ---- Scalar, memory-ordering, and machine primitives -----------------------

#[inline(always)]
pub(crate) fn time_after(a: c_ulong, b: c_ulong) -> bool {
    (b.wrapping_sub(a) as i64) < 0
}
#[inline(always)]
pub(crate) fn time_before(a: c_ulong, b: c_ulong) -> bool {
    time_after(b, a)
}
#[inline(always)]
pub(crate) fn time_after_eq(a: c_ulong, b: c_ulong) -> bool {
    (a.wrapping_sub(b) as i64) >= 0
}
#[inline(always)]
pub(crate) fn time_before_eq(a: c_ulong, b: c_ulong) -> bool {
    time_after_eq(b, a)
}
#[inline(always)]
pub(crate) fn ulong_cmp_lt(a: c_ulong, b: c_ulong) -> bool {
    (a.wrapping_sub(b) as i64) < 0
}
#[inline(always)]
pub(crate) fn ulong_cmp_ge(a: c_ulong, b: c_ulong) -> bool {
    !ulong_cmp_lt(a, b)
}

#[inline(always)]
pub(crate) unsafe fn read_once<T: Copy>(p: *const T) -> T {
    // SAFETY: caller supplies valid scalar C storage; volatile single copy is
    // exactly upstream READ_ONCE semantics for machine-word or smaller objects.
    unsafe { core::ptr::read_volatile(p) }
}
#[inline(always)]
pub(crate) unsafe fn write_once<T: Copy>(p: *mut T, v: T) {
    // SAFETY: caller supplies valid scalar C storage; volatile single copy is
    // exactly upstream WRITE_ONCE semantics for machine-word or smaller objects.
    unsafe { core::ptr::write_volatile(p, v) }
}
#[inline(always)]
pub(crate) unsafe fn data_race<T: Copy>(p: *const T) -> T {
    // SAFETY: upstream data_race() marks an intentionally unsynchronized plain
    // access.  A scalar volatile read is the least-invented Rust composition;
    // it adds no machine fence or atomic RMW.
    unsafe { core::ptr::read_volatile(p) }
}

#[inline(always)]
pub(crate) fn compiler_barrier() {
    // SAFETY: empty asm with memory clobber is the exact compiler-only barrier.
    unsafe { core::arch::asm!("", options(att_syntax, nostack)) }
}
#[inline(always)]
pub(crate) fn barrier() {
    compiler_barrier();
}
#[inline(always)]
pub(crate) fn smp_rmb() {
    compiler_barrier();
}
#[inline(always)]
pub(crate) fn smp_wmb() {
    compiler_barrier();
}
#[inline(always)]
pub(crate) fn smp_mb() {
    // SAFETY: exact x86 SMP full-fence composition used by the C oracle.
    unsafe {
        core::arch::asm!(
            "lock addl $0,-4(%rsp)",
            options(att_syntax),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn smp_load_acquire<T: Copy>(p: *const T) -> T {
    // x86 acquire is a plain load plus compiler ordering.
    let v = unsafe { core::ptr::read_volatile(p) };
    compiler_barrier();
    v
}
#[inline(always)]
pub(crate) unsafe fn smp_store_release<T: Copy>(p: *mut T, v: T) {
    // x86 release is compiler ordering plus a plain store.
    compiler_barrier();
    unsafe { core::ptr::write_volatile(p, v) }
}
#[inline(always)]
pub(crate) fn smp_mb__after_unlock_lock() {
    // Only powerpc and riscv select ARCH_WEAK_RELEASE_ACQUIRE; on x86 the
    // unlock/lock chain already provides the required ordering and upstream
    // defines this barrier as a compile-time no-op.
}
#[inline(always)]
pub(crate) fn cpu_relax() {
    // SAFETY: architectural pause relaxation edge.
    unsafe { core::arch::asm!("pause", options(att_syntax, nostack)) }
}

#[inline(always)]
pub(crate) fn raw_smp_processor_id() -> c_int {
    let cpu: c_int;
    // SAFETY: x86 per-cpu `%gs` composition used by the C oracle.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) cpu,
            options(att_syntax, nostack, readonly),
        );
    }
    cpu
}
#[inline(always)]
pub(crate) fn smp_processor_id() -> c_int {
    raw_smp_processor_id()
}
#[inline(always)]
pub(crate) fn this_cpu_off_read() -> c_ulong {
    let off: c_ulong;
    // SAFETY: x86 per-cpu `%gs` composition used by the C oracle.
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(att_syntax, nostack, readonly),
        );
    }
    off
}
#[inline(always)]
pub(crate) fn current() -> *mut bindings::task_struct {
    let cur: *mut bindings::task_struct;
    // SAFETY: x86 per-cpu current-task composition used by upstream.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) cur,
            options(att_syntax, nostack, readonly),
        );
    }
    cur
}
pub(crate) const PREEMPT_DISABLE_OFFSET: c_int = 1;

#[inline(always)]
pub(crate) fn preempt_count_qword() -> c_ulong {
    let count: c_ulong;
    // SAFETY: per-cpu preempt count always exists in kernel context.
    unsafe {
        core::arch::asm!(
            "movq %gs:__preempt_count(%rip), {out}",
            out = out(reg) count,
            options(att_syntax, nostack, readonly),
        );
    }
    count
}
#[inline(always)]
pub(crate) fn preempt_count() -> c_int {
    (preempt_count_qword() & !PREEMPT_NEED_RESCHED) as u32 as c_int
}
#[inline(always)]
pub(crate) fn hardirq_count() -> c_ulong {
    (preempt_count_qword() & !PREEMPT_NEED_RESCHED) & HARDIRQ_MASK
}
#[inline(always)]
pub(crate) fn softirq_count() -> c_ulong {
    (preempt_count_qword() & !PREEMPT_NEED_RESCHED) & SOFTIRQ_MASK
}
#[inline(always)]
pub(crate) fn in_hardirq() -> bool {
    hardirq_count() != 0
}
#[inline(always)]
pub(crate) fn in_serving_softirq() -> bool {
    // SOFTIRQ_OFFSET (rather than any nonzero softirq_count) distinguishes
    // actual softirq servicing from merely having bottom halves disabled.
    softirq_count() & SOFTIRQ_OFFSET != 0
}
#[inline(always)]
pub(crate) fn in_interrupt() -> bool {
    ((preempt_count_qword() & !PREEMPT_NEED_RESCHED) & (NMI_MASK | HARDIRQ_MASK | SOFTIRQ_MASK)) != 0
}
#[inline(always)]
pub(crate) fn in_task() -> bool {
    ((preempt_count_qword() & !PREEMPT_NEED_RESCHED) & (NMI_MASK | HARDIRQ_MASK | SOFTIRQ_OFFSET)) == 0
}
#[inline(always)]
pub(crate) fn preemptible() -> bool {
    // Upstream includes the interrupt-enable half of the predicate.  This
    // matters even when preemption is disabled in the build because the
    // helper is a snapshot of exact upstream scheduler state.
    preempt_count() == 0 && !irqs_disabled()
}

#[inline(always)]
pub(crate) fn arch_local_save_flags() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: flag snapshot has no memory interaction or stack mutation.
    unsafe {
        core::arch::asm!(
            "pushfq",
            "popq {out}",
            out = out(reg) flags,
            options(att_syntax, nomem, nostack),
        );
    }
    flags
}
#[inline(always)]
pub(crate) fn irqs_disabled() -> bool {
    arch_local_save_flags() & (1usize << 9) == 0
}
#[inline(always)]
pub(crate) fn in_atomic_preempt_off() -> bool {
    preempt_count() != PREEMPT_DISABLE_OFFSET
}

#[inline(always)]
pub(crate) unsafe fn local_irq_save() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: pushf/pop flags followed by cli is the architectural composition.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(att_syntax),
        );
    }
    flags
}
#[inline(always)]
pub(crate) unsafe fn local_irq_restore(flags: c_ulong) {
    // SAFETY: re-enable interrupts only when IF was set in the saved sample.
    unsafe {
        core::arch::asm!(
            "bt $9, {fl:r}",
            "jae 1f",
            "sti",
            "1:",
            fl = in(reg) flags,
            options(att_syntax, nostack),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn local_irq_disable() {
    // SAFETY: architectural local IRQ disable.
    unsafe { core::arch::asm!("cli", options(att_syntax, nostack)) }
}
#[inline(always)]
pub(crate) unsafe fn local_irq_enable() {
    // SAFETY: architectural local IRQ enable.
    unsafe { core::arch::asm!("sti", options(att_syntax, nostack)) }
}
#[inline(always)]
pub(crate) unsafe fn preempt_disable() {
    // SAFETY: CPU-local non-LOCKed preempt-count increment.
    unsafe { core::arch::asm!("incq %gs:__preempt_count(%rip)", options(att_syntax, nostack)) }
}
#[inline(always)]
pub(crate) unsafe fn preempt_enable() {
    let zero: u8;
    // SAFETY: CPU-local decrement; invoke scheduler only on the zero edge.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "sete {zero}",
            zero = out(reg_byte) zero,
            options(att_syntax, nostack),
        );
    }
    if zero != 0 {
        unsafe { preempt_schedule_thunk() }
    }
}
#[inline(always)]
pub(crate) unsafe fn preempt_disable_notrace() {
    unsafe { preempt_disable() }
}
#[inline(always)]
pub(crate) unsafe fn preempt_enable_notrace() {
    let zero: u8;
    // SAFETY: CPU-local decrement; invoke notrace scheduler edge only on zero.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "sete {zero}",
            zero = out(reg_byte) zero,
            options(att_syntax, nostack),
        );
    }
    if zero != 0 {
        unsafe { preempt_schedule_notrace_thunk() }
    }
}
#[inline(always)]
pub(crate) unsafe fn local_bh_disable() {
    // CONFIG_TRACE_IRQFLAGS/PREEMPT_RT are off: add SOFTIRQ_DISABLE_OFFSET (0x200)
    // to the per-cpu count, followed by a compiler barrier.
    unsafe { core::arch::asm!("addq $0x200, %gs:__preempt_count(%rip)", options(att_syntax, nostack)) }
    compiler_barrier();
}
#[inline(always)]
pub(crate) unsafe fn local_bh_enable() {
    // The instruction pointer is consumed only by inactive lockdep/tracing in
    // this configuration.  Zero is therefore representationally inert here.
    unsafe { __local_bh_enable_ip(0, 0x200) }
}

#[inline(always)]
pub(crate) fn jiffies_read() -> c_ulong {
    // SAFETY: jiffies is valid for lifetime of kernel; single-copy volatile read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(jiffies)) }
}

#[inline(always)]
pub(crate) unsafe fn atomic_read(p: *const bindings::atomic_t) -> c_int {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).counter)) }
}
#[inline(always)]
pub(crate) unsafe fn atomic_set(p: *mut bindings::atomic_t, v: c_int) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).counter), v) }
}
#[inline(always)]
pub(crate) unsafe fn atomic_read_acquire(p: *const bindings::atomic_t) -> c_int {
    let v = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).counter)) };
    compiler_barrier();
    v
}
#[inline(always)]
pub(crate) unsafe fn atomic_set_release(p: *mut bindings::atomic_t, v: c_int) {
    compiler_barrier();
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).counter), v) }
}
#[inline(always)]
pub(crate) unsafe fn atomic_inc(p: *mut bindings::atomic_t) {
    // SAFETY: x86 LOCKed increment composition.
    unsafe { core::arch::asm!("lock incl ({p})", p = in(reg) p, options(att_syntax, nostack)) }
}
#[inline(always)]
pub(crate) unsafe fn atomic_dec(p: *mut bindings::atomic_t) {
    // SAFETY: x86 LOCKed decrement composition.
    unsafe { core::arch::asm!("lock decl ({p})", p = in(reg) p, options(att_syntax, nostack)) }
}
#[inline(always)]
pub(crate) unsafe fn atomic_inc_return(p: *mut bindings::atomic_t) -> c_int {
    let mut ret: c_int = 1;
    unsafe {
        core::arch::asm!(
            "lock xaddl {ret:e}, ({p})",
            ret = inout(reg) ret,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    ret.wrapping_add(1)
}
#[inline(always)]
pub(crate) unsafe fn atomic_dec_return(p: *mut bindings::atomic_t) -> c_int {
    let mut ret: c_int = -1;
    unsafe {
        core::arch::asm!(
            "lock xaddl {ret:e}, ({p})",
            ret = inout(reg) ret,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    ret.wrapping_sub(1)
}
#[inline(always)]
pub(crate) unsafe fn atomic_dec_return_release(p: *mut bindings::atomic_t) -> c_int {
    compiler_barrier();
    atomic_dec_return(p)
}
#[inline(always)]
pub(crate) unsafe fn atomic_cmpxchg_acquire(p: *mut bindings::atomic_t, old: c_int, new: c_int) -> c_int {
    let mut oldv = old;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({p})",
            inout("eax") oldv,
            new = in(reg) new,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    oldv
}
#[inline(always)]
pub(crate) unsafe fn cmpxchg_relaxed(p: *mut c_int, old: c_int, new: c_int) -> c_int {
    let mut oldv = old;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({p})",
            inout("eax") oldv,
            new = in(reg) new,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    oldv
}
#[inline(always)]
pub(crate) unsafe fn cmpxchg64_relaxed(p: *mut c_ulong, old: c_ulong, new: c_ulong) -> c_ulong {
    let mut oldv = old;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({p})",
            inout("rax") oldv,
            new = in(reg) new,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    oldv
}
#[inline(always)]
pub(crate) unsafe fn xchg32(p: *mut c_uint, new: c_uint) -> c_uint {
    let mut oldv = new;
    unsafe {
        // x86 xchg with a memory operand carries the required locking and
        // memory-barrier semantics without an explicit LOCK prefix, exactly
        // like arch_xchg() in the C oracle.
        core::arch::asm!(
            "xchgl {oldv:e}, ({p})",
            oldv = inout(reg) oldv,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    oldv
}
#[inline(always)]
pub(crate) unsafe fn xchg64(p: *mut c_ulong, new: c_ulong) -> c_ulong {
    let mut oldv = new;
    unsafe {
        core::arch::asm!(
            "lock xchgq {oldv}, ({p})",
            oldv = inout(reg) oldv,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    oldv
}
#[inline(always)]
pub(crate) unsafe fn atomic_long_read(p: *const bindings::atomic64_t) -> c_long {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).counter)) as c_long }
}
#[inline(always)]
pub(crate) unsafe fn atomic_long_set(p: *mut bindings::atomic64_t, v: c_long) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).counter), v as i64) }
}
#[inline(always)]
pub(crate) unsafe fn atomic_long_inc_return(p: *mut bindings::atomic64_t) -> c_long {
    let mut ret = 1i64;
    unsafe {
        core::arch::asm!(
            "lock xaddq {ret}, ({p})",
            ret = inout(reg) ret,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    ret.wrapping_add(1) as c_long
}
#[inline(always)]
pub(crate) unsafe fn atomic_long_dec_return(p: *mut bindings::atomic64_t) -> c_long {
    let mut ret = -1i64;
    unsafe {
        core::arch::asm!(
            "lock xaddq {ret}, ({p})",
            ret = inout(reg) ret,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    ret.wrapping_sub(1) as c_long
}
#[inline(always)]
pub(crate) unsafe fn atomic_long_add_return(p: *mut bindings::atomic64_t, v: c_long) -> c_long {
    let mut ret = v as i64;
    unsafe {
        core::arch::asm!(
            "lock xaddq {ret}, ({p})",
            ret = inout(reg) ret,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    ret.wrapping_add(v as i64) as c_long
}

#[inline(always)]
pub(crate) unsafe fn bit_test(nr: u32, addr: *const c_ulong) -> bool {
    (core::ptr::read_volatile(addr.add((nr / 64) as usize)) >> (nr & 63)) & 1 != 0
}
#[inline(always)]
pub(crate) unsafe fn bit_set_locked(nr: u32, addr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn bit_clear_locked(nr: u32, addr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn bit_test_and_set_locked(nr: u32, addr: *mut c_ulong) -> bool {
    let old: u8;
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(att_syntax, nostack),
        );
    }
    old != 0
}
#[inline(always)]
pub(crate) unsafe fn bit_test_and_clear_locked(nr: u32, addr: *mut c_ulong) -> bool {
    let old: u8;
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(att_syntax, nostack),
        );
    }
    old != 0
}

// ---- Per-CPU, context-tracking, and task helpers ---------------------------

#[inline(always)]
pub(crate) unsafe fn per_cpu_ptr<T>(base: *const T, cpu: c_int) -> *mut T {
    unsafe {
        let off = *__per_cpu_offset.as_ptr().add(cpu as usize);
        (base.cast_mut().cast::<u8>()).wrapping_add(off as usize).cast::<T>()
    }
}
#[inline(always)]
pub(crate) unsafe fn this_cpu_ptr<T>(base: *const T) -> *mut T {
    unsafe { (base.cast_mut().cast::<u8>()).wrapping_add(this_cpu_off_read() as usize).cast::<T>() }
}
#[inline(always)]
pub(crate) fn rcu_data_template_ptr() -> *mut RcuData {
    core::ptr::addr_of!(rcu_data_base).cast_mut()
}
#[inline(always)]
pub(crate) unsafe fn rcu_data_cpu(cpu: c_int) -> *mut RcuData {
    unsafe { per_cpu_ptr(rcu_data_template_ptr(), cpu) }
}
#[inline(always)]
pub(crate) unsafe fn rcu_data_this_cpu() -> *mut RcuData {
    unsafe { this_cpu_ptr(rcu_data_template_ptr()) }
}
#[inline(always)]
pub(crate) fn rcu_state_ptr() -> *mut RcuState {
    core::ptr::addr_of_mut!(rcu_state)
}
#[inline(always)]
pub(crate) fn rcu_get_root() -> *mut RcuNode {
    unsafe { core::ptr::addr_of_mut!(rcu_state.node).cast::<RcuNode>() }
}
#[inline(always)]
pub(crate) unsafe fn context_tracking_cpu(cpu: c_int) -> *mut u8 {
    unsafe { per_cpu_ptr(core::ptr::addr_of!(context_tracking_base).cast_mut(), cpu) }
}
#[inline(always)]
pub(crate) unsafe fn context_tracking_this_cpu() -> *mut u8 {
    unsafe { this_cpu_ptr(core::ptr::addr_of!(context_tracking_base).cast_mut()) }
}
#[inline(always)]
pub(crate) unsafe fn ct_rcu_watching() -> c_int {
    let ct = unsafe { context_tracking_this_cpu() };
    unsafe { core::ptr::read_volatile(ct.cast::<bindings::atomic_t>()) }.counter & CT_RCU_WATCHING_MASK
}
#[inline(always)]
pub(crate) unsafe fn ct_rcu_watching_cpu(cpu: c_int) -> c_int {
    let ct = unsafe { context_tracking_cpu(cpu) };
    unsafe { core::ptr::read_volatile(ct.cast::<bindings::atomic_t>()) }.counter & CT_RCU_WATCHING_MASK
}
#[inline(always)]
pub(crate) unsafe fn ct_rcu_watching_cpu_acquire(cpu: c_int) -> c_int {
    let v = unsafe { ct_rcu_watching_cpu(cpu) };
    compiler_barrier();
    v
}
#[inline(always)]
pub(crate) unsafe fn rcu_is_watching_curr_cpu() -> bool {
    unsafe { ct_rcu_watching() & CT_RCU_WATCHING != 0 }
}
#[inline(always)]
pub(crate) unsafe fn ct_state_inc(incby: i32) -> c_ulong {
    let mut ret = incby;
    let ct = unsafe { context_tracking_this_cpu() };
    // SAFETY: exact per-cpu `lock xaddl` composition of raw_atomic_add_return().
    unsafe {
        core::arch::asm!(
            "lock xaddl {ret:e}, ({ptr})",
            ret = inout(reg) ret,
            ptr = in(reg) ct,
            options(att_syntax, nostack),
        );
    }
    ret.wrapping_add(incby) as c_ulong
}
#[inline(always)]
pub(crate) unsafe fn ct_nesting() -> i64 {
    let ct = unsafe { context_tracking_this_cpu() };
    unsafe { core::ptr::read_volatile(ct.add(CT_NESTING).cast::<i64>()) }
}
#[inline(always)]
pub(crate) unsafe fn ct_nmi_nesting() -> i64 {
    let ct = unsafe { context_tracking_this_cpu() };
    unsafe { core::ptr::read_volatile(ct.add(CT_NMI_NESTING).cast::<i64>()) }
}
#[inline(always)]
pub(crate) unsafe fn rcu_tasks_qs_inline(t: *mut bindings::task_struct, preempt: bool) {
    if !preempt {
        let p = core::ptr::addr_of_mut!((*t).rcu_tasks_holdout);
        if unsafe { read_once(p) } != 0 {
            unsafe { write_once(p, 0) }
        }
    }
}
#[inline(always)]
pub(crate) unsafe fn task_cpu(t: *const bindings::task_struct) -> c_int {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*t).thread_info.cpu)) as c_int }
}
#[inline(always)]
pub(crate) unsafe fn is_idle_task(t: *const bindings::task_struct) -> bool {
    // PF_IDLE is 0x00000002 in the active task flags word.
    (unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*t).flags)) } & 0x2) != 0
}
#[inline(always)]
pub(crate) unsafe fn set_current_state(state: c_uint) {
    let cur = current();
    // x86 implements smp_store_mb() as an actual xchg, not as a compiler
    // barrier plus store.  Besides the store-barrier semantics, the locked
    // exchange is a full memory barrier for the wait/sleep state protocol.
    let _old = unsafe { xchg32(core::ptr::addr_of_mut!((*cur).__state), state) };
}
#[inline(always)]
pub(crate) unsafe fn set_current_state_running() {
    let cur = current();
    unsafe { write_once(core::ptr::addr_of_mut!((*cur).__state), TASK_RUNNING) }
}

// ---- C object helpers -------------------------------------------------------

#[inline(always)]
pub(crate) unsafe fn init_list_head(list: *mut bindings::list_head) {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).prev), list);
    }
}
#[inline(always)]
pub(crate) unsafe fn list_empty(list: *const bindings::list_head) -> bool {
    unsafe { read_once(core::ptr::addr_of!((*list).next)) == list as *mut bindings::list_head }
}
#[inline(always)]
pub(crate) unsafe fn mutex_init(lock: *mut bindings::mutex) {
    unsafe { mutex_init_generic(lock) }
}
#[inline(always)]
pub(crate) unsafe fn init_completion(x: *mut bindings::completion) {
    // Exact upstream composition: clear ->done and initialize the embedded
    // simple waitqueue through __init_swait_queue_head().  In particular, the
    // raw spinlock must be initialized as well as the task list.  Lockdep is
    // off, so the key is runtime-inert, but the macro-provided expression name
    // and a real key object are still passed to the extern initializer.
    static mut COMPLETION_WAIT_KEY: bindings::lock_class_key = bindings::lock_class_key {};
    unsafe {
        (*x).done = 0;
        __init_swait_queue_head(
            core::ptr::addr_of_mut!((*x).wait),
            b"&x->wait\0".as_ptr().cast(),
            core::ptr::addr_of_mut!(COMPLETION_WAIT_KEY),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn init_swait_queue_head(q: *mut bindings::swait_queue_head) {
    // Upstream invokes __init_swait_queue_head(q, #q, &key).  Lockdep is off,
    // so the key is representationally inert but retained as a real object.
    static mut SWAIT_KEY: bindings::lock_class_key = bindings::lock_class_key {};
    unsafe {
        __init_swait_queue_head(
            q,
            b"swait_queue\0".as_ptr().cast(),
            core::ptr::addr_of_mut!(SWAIT_KEY),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn init_waitqueue_head(q: *mut bindings::wait_queue_head) {
    static mut WAIT_KEY: bindings::lock_class_key = bindings::lock_class_key {};
    unsafe {
        __init_waitqueue_head(
            q,
            b"wait_queue\0".as_ptr().cast(),
            core::ptr::addr_of_mut!(WAIT_KEY),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn init_work(work: *mut bindings::work_struct, func: bindings::work_func_t) {
    // CONFIG_DEBUG_OBJECTS/LOCKDEP are off, so __init_work() is empty.
    unsafe {
        core::ptr::write_bytes(work, 0, 1);
        (*work).data.counter = WORK_STRUCT_NO_POOL as i64;
        init_list_head(core::ptr::addr_of_mut!((*work).entry));
        (*work).func = func;
    }
}
#[inline(always)]
pub(crate) unsafe fn init_irq_work(work: *mut bindings::irq_work, func: Option<unsafe extern "C" fn(*mut bindings::irq_work)>) {
    // IRQ_WORK_INIT(func): zero node flags, function, and empty rcuwait.
    unsafe {
        core::ptr::write_bytes(work, 0, 1);
        (*work).func = func;
    }
}
#[inline(always)]
pub(crate) unsafe fn kthread_init_work(work: *mut bindings::kthread_work, func: bindings::kthread_work_func_t) {
    unsafe {
        core::ptr::write_bytes(work, 0, 1);
        init_list_head(core::ptr::addr_of_mut!((*work).node));
        (*work).func = func;
    }
}
#[inline(always)]
pub(crate) unsafe fn wake_up_process_if_not_null(p: *mut bindings::task_struct) {
    if !p.is_null() {
        unsafe { wake_up_process(p) };
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_test_cpu(cpu: c_int, mask: *const bindings::cpumask) -> bool {
    let word = unsafe { read_once((*mask).bits.as_ptr()) };
    cpu >= 0 && (cpu as u32) < 64 && (word >> (cpu as u32)) & 1 != 0
}
#[inline(always)]
pub(crate) unsafe fn cpumask_set_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    // cpumask_set_cpu() is the atomic set_bit() composition, not a plain
    // read-modify-write; concurrent bit updates to other CPUs must not be lost.
    unsafe { bit_set_locked(cpu as u32, core::ptr::addr_of_mut!((*mask).bits) as *mut c_ulong) };
}
#[inline(always)]
pub(crate) unsafe fn cpumask_clear_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    // cpumask_clear_cpu() is likewise the atomic clear_bit() composition.
    unsafe { bit_clear_locked(cpu as u32, core::ptr::addr_of_mut!((*mask).bits) as *mut c_ulong) };
}
#[inline(always)]
pub(crate) unsafe fn cpumask_empty(mask: *const bindings::cpumask) -> bool {
    unsafe { read_once((*mask).bits.as_ptr()) == 0 }
}
#[inline(always)]
pub(crate) unsafe fn cpumask_available(mask: *const bindings::cpumask) -> bool {
    !mask.is_null()
}
#[inline(always)]
pub(crate) unsafe fn cpu_online(cpu: c_int) -> bool {
    unsafe { cpumask_test_cpu(cpu, core::ptr::addr_of!(__cpu_online_mask)) }
}
#[inline(always)]
pub(crate) unsafe fn cpu_possible(cpu: c_int) -> bool {
    unsafe { cpumask_test_cpu(cpu, core::ptr::addr_of!(__cpu_possible_mask)) }
}
#[inline(always)]
pub(crate) fn num_online_cpus() -> c_int {
    unsafe { read_once(core::ptr::addr_of!(__num_online_cpus)) }
}
#[inline(always)]
pub(crate) fn nr_cpu_ids_read() -> c_int {
    unsafe { read_once(core::ptr::addr_of!(nr_cpu_ids)) as c_int }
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
pub(crate) unsafe fn raw_spin_trylock(lock: *mut bindings::raw_spinlock_t) -> bool {
    unsafe { _raw_spin_trylock(lock) }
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
#[inline(always)]
pub(crate) unsafe fn spin_lock_irq(lock: *mut bindings::spinlock_t) {
    unsafe { raw_spin_lock_irq(lock.cast::<bindings::raw_spinlock_t>()) }
}
#[inline(always)]
pub(crate) unsafe fn spin_unlock_irq(lock: *mut bindings::spinlock_t) {
    unsafe { raw_spin_unlock_irq(lock.cast::<bindings::raw_spinlock_t>()) }
}
#[inline(always)]
pub(crate) unsafe fn spin_lock(lock: *mut bindings::spinlock_t) {
    unsafe { raw_spin_lock(lock.cast::<bindings::raw_spinlock_t>()) }
}
#[inline(always)]
pub(crate) unsafe fn spin_unlock(lock: *mut bindings::spinlock_t) {
    unsafe { raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>()) }
}
#[inline(always)]
pub(crate) unsafe fn spin_lock_irqsave(lock: *mut bindings::spinlock_t) -> c_ulong {
    unsafe { raw_spin_lock_irqsave(lock.cast::<bindings::raw_spinlock_t>()) }
}
#[inline(always)]
pub(crate) unsafe fn spin_unlock_irqrestore(lock: *mut bindings::spinlock_t, flags: c_ulong) {
    unsafe { raw_spin_unlock_irqrestore(lock.cast::<bindings::raw_spinlock_t>(), flags) }
}

// ---- Grace-period sequence helpers ------------------------------------------

#[inline(always)]
pub(crate) fn rcu_seq_ctr(s: c_ulong) -> c_ulong {
    s >> RCU_SEQ_CTR_SHIFT
}
#[inline(always)]
pub(crate) fn rcu_seq_state(s: c_ulong) -> c_int {
    (s & RCU_SEQ_STATE_MASK) as c_int
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_set_state(sp: *mut c_ulong, newstate: c_int) {
    let old = unsafe { read_once(sp) };
    unsafe { write_once(sp, (old & !RCU_SEQ_STATE_MASK).wrapping_add(newstate as c_ulong)) }
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_start(sp: *mut c_ulong) {
    let old = unsafe { read_once(sp) };
    unsafe { write_once(sp, old.wrapping_add(1)) };
    smp_mb();
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_endval(sp: *mut c_ulong) -> c_ulong {
    (unsafe { read_once(sp) } | RCU_SEQ_STATE_MASK).wrapping_add(1)
}
#[export_name = "rcu_seq_end"]
pub(crate) unsafe fn rcu_seq_end(sp: *mut c_ulong) {
    smp_mb();
    let end = unsafe { rcu_seq_endval(sp) };
    unsafe { write_once(sp, end) };
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_snap(sp: *mut c_ulong) -> c_ulong {
    let s = (unsafe { read_once(sp) }.wrapping_add(2 * RCU_SEQ_STATE_MASK + 1)) & !RCU_SEQ_STATE_MASK;
    smp_mb();
    s
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_current(sp: *mut c_ulong) -> c_ulong {
    unsafe { read_once(sp) }
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_started(sp: *mut c_ulong, s: c_ulong) -> bool {
    ulong_cmp_lt((s.wrapping_sub(1)) & !RCU_SEQ_STATE_MASK, unsafe { read_once(sp) })
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_done(sp: *mut c_ulong, s: c_ulong) -> bool {
    ulong_cmp_ge(unsafe { read_once(sp) }, s)
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_done_exact(sp: *mut c_ulong, s: c_ulong) -> bool {
    let cur = unsafe { read_once(sp) };
    ulong_cmp_ge(cur, s) || ulong_cmp_lt(cur, s.wrapping_sub(2 * RCU_SEQ_GP))
}
#[inline(always)]
pub(crate) fn rcu_seq_completed_gp(old: c_ulong, new: c_ulong) -> bool {
    ulong_cmp_lt(old, new & !RCU_SEQ_STATE_MASK)
}
#[inline(always)]
pub(crate) fn rcu_seq_new_gp(old: c_ulong, new: c_ulong) -> bool {
    ulong_cmp_lt((old.wrapping_add(RCU_SEQ_STATE_MASK)) & !RCU_SEQ_STATE_MASK, new)
}
#[inline(always)]
pub(crate) fn rcu_seq_diff(new: c_ulong, old: c_ulong) -> c_ulong {
    if old == new {
        return 0;
    }
    // Compute the number of grace periods (still shifted up), plus one if
    // either endpoint is inside a grace period rather than exactly at one.
    let mut rnd_diff = (new & !RCU_SEQ_STATE_MASK)
        .wrapping_sub((old.wrapping_add(RCU_SEQ_STATE_MASK)) & !RCU_SEQ_STATE_MASK);
    if rcu_seq_state(old) != 0 || rcu_seq_state(new) != 0 {
        rnd_diff = rnd_diff.wrapping_add(1);
    }
    if ulong_cmp_ge(RCU_SEQ_STATE_MASK, rnd_diff) {
        return 1; // Definitely no grace period has elapsed.
    }
    rnd_diff
        .wrapping_sub(RCU_SEQ_STATE_MASK)
        .wrapping_sub(1)
        .wrapping_shr(RCU_SEQ_CTR_SHIFT as u32)
        .wrapping_add(2)
}

#[inline(always)]
pub(crate) fn rcu_seq_gp_end(seq: c_ulong) -> bool {
    rcu_seq_state(seq) == 0
}
#[inline(always)]
pub(crate) fn rcu_seq_in_progress(seq: c_ulong) -> bool {
    rcu_seq_state(seq) != 0
}

// ---- Diagnostics ------------------------------------------------------------

#[inline(always)]
pub(crate) unsafe fn printk_once_if(cond: bool, fmt: *const c_char) {
    if cond {
        // Rate limiting is intentionally supplied by the conditional structure
        // at the call site; upstream uses printk_once()/WARN_ONCE composition.
        unsafe { _printk(fmt) };
    }
}
#[inline(always)]
pub(crate) unsafe fn warn_on_once(cond: bool, msg: *const c_char) {
    if cond {
        unsafe { _printk(b"\x016------------[ cut here ]------------\n\x01eWARNING: %ps at %pS %s\n\x01e%s\0".as_ptr().cast(), core::ptr::null::<c_void>(), core::ptr::null::<c_void>(), b"\0".as_ptr().cast::<c_char>(), msg) };
    }
}

// ---- Linker tables -----------------------------------------------------------
//
// Every record for each fixed-stride linker table belonging to this
// compilation unit is emitted in this one assembly block.  This avoids the
// mixed `#[link_section]`/assembly fragmentation defect: unrelated Rust data
// must never be inserted between records of `.export_symbol`, `__param`, or an
// initcall level.  Parameter operation records and name strings are placed in
// `.rodata` in this same block so their relocations stay stable.
core::arch::global_asm!(
    // Custom kernel_param_ops records.
    ".pushsection .rodata,\"a\",@progbits",
    ".p2align 3",
    ".type do_rcu_barrier_ops,@object",
    "do_rcu_barrier_ops:",
    ".long 0",
    ".long 0",
    ".quad param_set_do_rcu_barrier",
    ".quad param_get_do_rcu_barrier",
    ".quad 0",
    ".size do_rcu_barrier_ops,0x20",
    ".type next_fqs_jiffies_ops,@object",
    "next_fqs_jiffies_ops:",
    ".long 0",
    ".long 0",
    ".quad param_set_next_fqs_jiffies",
    ".quad param_get_ulong",
    ".quad 0",
    ".size next_fqs_jiffies_ops,0x20",
    ".type first_fqs_jiffies_ops,@object",
    "first_fqs_jiffies_ops:",
    ".long 0",
    ".long 0",
    ".quad param_set_first_fqs_jiffies",
    ".quad param_get_ulong",
    ".quad 0",
    ".size first_fqs_jiffies_ops,0x20",

    // Parameter-name strings, including the exact `rcutree.` prefix.
    ".type __param_str_sysrq_rcu,@object",
    "__param_str_sysrq_rcu:",
    ".asciz \"rcutree.sysrq_rcu\"",
    ".type __param_str_csd_lock_suppress_rcu_stall,@object",
    "__param_str_csd_lock_suppress_rcu_stall:",
    ".asciz \"rcutree.csd_lock_suppress_rcu_stall\"",
    ".type __param_str_do_rcu_barrier,@object",
    "__param_str_do_rcu_barrier:",
    ".asciz \"rcutree.do_rcu_barrier\"",
    ".type __param_str_rcu_normal_wake_from_gp,@object",
    "__param_str_rcu_normal_wake_from_gp:",
    ".asciz \"rcutree.rcu_normal_wake_from_gp\"",
    ".type __param_str_rcu_kick_kthreads,@object",
    "__param_str_rcu_kick_kthreads:",
    ".asciz \"rcutree.rcu_kick_kthreads\"",
    ".type __param_str_jiffies_till_next_fqs,@object",
    "__param_str_jiffies_till_next_fqs:",
    ".asciz \"rcutree.jiffies_till_next_fqs\"",
    ".type __param_str_jiffies_till_first_fqs,@object",
    "__param_str_jiffies_till_first_fqs:",
    ".asciz \"rcutree.jiffies_till_first_fqs\"",
    ".type __param_str_jiffies_to_sched_qs,@object",
    "__param_str_jiffies_to_sched_qs:",
    ".asciz \"rcutree.jiffies_to_sched_qs\"",
    ".type __param_str_jiffies_till_sched_qs,@object",
    "__param_str_jiffies_till_sched_qs:",
    ".asciz \"rcutree.jiffies_till_sched_qs\"",
    ".type __param_str_rcu_resched_ns,@object",
    "__param_str_rcu_resched_ns:",
    ".asciz \"rcutree.rcu_resched_ns\"",
    ".type __param_str_rcu_divisor,@object",
    "__param_str_rcu_divisor:",
    ".asciz \"rcutree.rcu_divisor\"",
    ".type __param_str_qovld,@object",
    "__param_str_qovld:",
    ".asciz \"rcutree.qovld\"",
    ".type __param_str_qlowmark,@object",
    "__param_str_qlowmark:",
    ".asciz \"rcutree.qlowmark\"",
    ".type __param_str_qhimark,@object",
    "__param_str_qhimark:",
    ".asciz \"rcutree.qhimark\"",
    ".type __param_str_blimit,@object",
    "__param_str_blimit:",
    ".asciz \"rcutree.blimit\"",
    ".type __param_str_nohz_full_patience_delay,@object",
    "__param_str_nohz_full_patience_delay:",
    ".asciz \"rcutree.nohz_full_patience_delay\"",
    ".type __param_str_gp_cleanup_delay,@object",
    "__param_str_gp_cleanup_delay:",
    ".asciz \"rcutree.gp_cleanup_delay\"",
    ".type __param_str_gp_init_delay,@object",
    "__param_str_gp_init_delay:",
    ".asciz \"rcutree.gp_init_delay\"",
    ".type __param_str_gp_preinit_delay,@object",
    "__param_str_gp_preinit_delay:",
    ".asciz \"rcutree.gp_preinit_delay\"",
    ".type __param_str_kthread_prio,@object",
    "__param_str_kthread_prio:",
    ".asciz \"rcutree.kthread_prio\"",
    ".type __param_str_rcu_fanout_leaf,@object",
    "__param_str_rcu_fanout_leaf:",
    ".asciz \"rcutree.rcu_fanout_leaf\"",
    ".type __param_str_rcu_fanout_exact,@object",
    "__param_str_rcu_fanout_exact:",
    ".asciz \"rcutree.rcu_fanout_exact\"",
    ".type __param_str_use_softirq,@object",
    "__param_str_use_softirq:",
    ".asciz \"rcutree.use_softirq\"",
    ".type __param_str_dump_tree,@object",
    "__param_str_dump_tree:",
    ".asciz \"rcutree.dump_tree\"",
    ".popsection",

    // 24 fixed-stride struct kernel_param records, oracle order.
    ".pushsection __param,\"a\",@progbits",
    ".p2align 3",
    "__param_sysrq_rcu:",
    ".quad __param_str_sysrq_rcu", ".quad 0", ".quad param_ops_bool", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad sysrq_rcu",
    "__param_csd_lock_suppress_rcu_stall:",
    ".quad __param_str_csd_lock_suppress_rcu_stall", ".quad 0", ".quad param_ops_bool", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad csd_lock_suppress_rcu_stall",
    "__param_do_rcu_barrier:",
    ".quad __param_str_do_rcu_barrier", ".quad 0", ".quad do_rcu_barrier_ops", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad do_rcu_barrier",
    "__param_rcu_normal_wake_from_gp:",
    ".quad __param_str_rcu_normal_wake_from_gp", ".quad 0", ".quad param_ops_int", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad rcu_normal_wake_from_gp",
    "__param_rcu_kick_kthreads:",
    ".quad __param_str_rcu_kick_kthreads", ".quad 0", ".quad param_ops_bool", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad rcu_kick_kthreads",
    "__param_jiffies_till_next_fqs:",
    ".quad __param_str_jiffies_till_next_fqs", ".quad 0", ".quad next_fqs_jiffies_ops", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad jiffies_till_next_fqs",
    "__param_jiffies_till_first_fqs:",
    ".quad __param_str_jiffies_till_first_fqs", ".quad 0", ".quad first_fqs_jiffies_ops", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad jiffies_till_first_fqs",
    "__param_jiffies_to_sched_qs:",
    ".quad __param_str_jiffies_to_sched_qs", ".quad 0", ".quad param_ops_ulong", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad jiffies_to_sched_qs",
    "__param_jiffies_till_sched_qs:",
    ".quad __param_str_jiffies_till_sched_qs", ".quad 0", ".quad param_ops_ulong", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad jiffies_till_sched_qs",
    "__param_rcu_resched_ns:",
    ".quad __param_str_rcu_resched_ns", ".quad 0", ".quad param_ops_long", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad rcu_resched_ns",
    "__param_rcu_divisor:",
    ".quad __param_str_rcu_divisor", ".quad 0", ".quad param_ops_int", ".short 420", ".byte 255", ".byte 0", ".zero 4", ".quad rcu_divisor",
    "__param_qovld:",
    ".quad __param_str_qovld", ".quad 0", ".quad param_ops_long", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad qovld",
    "__param_qlowmark:",
    ".quad __param_str_qlowmark", ".quad 0", ".quad param_ops_long", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad qlowmark",
    "__param_qhimark:",
    ".quad __param_str_qhimark", ".quad 0", ".quad param_ops_long", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad qhimark",
    "__param_blimit:",
    ".quad __param_str_blimit", ".quad 0", ".quad param_ops_long", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad blimit",
    "__param_nohz_full_patience_delay:",
    ".quad __param_str_nohz_full_patience_delay", ".quad 0", ".quad param_ops_int", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad nohz_full_patience_delay",
    "__param_gp_cleanup_delay:",
    ".quad __param_str_gp_cleanup_delay", ".quad 0", ".quad param_ops_int", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad gp_cleanup_delay",
    "__param_gp_init_delay:",
    ".quad __param_str_gp_init_delay", ".quad 0", ".quad param_ops_int", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad gp_init_delay",
    "__param_gp_preinit_delay:",
    ".quad __param_str_gp_preinit_delay", ".quad 0", ".quad param_ops_int", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad gp_preinit_delay",
    "__param_kthread_prio:",
    ".quad __param_str_kthread_prio", ".quad 0", ".quad param_ops_int", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad kthread_prio",
    "__param_rcu_fanout_leaf:",
    ".quad __param_str_rcu_fanout_leaf", ".quad 0", ".quad param_ops_int", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad rcu_fanout_leaf",
    "__param_rcu_fanout_exact:",
    ".quad __param_str_rcu_fanout_exact", ".quad 0", ".quad param_ops_bool", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad rcu_fanout_exact",
    "__param_use_softirq:",
    ".quad __param_str_use_softirq", ".quad 0", ".quad param_ops_bool", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad use_softirq",
    "__param_dump_tree:",
    ".quad __param_str_dump_tree", ".quad 0", ".quad param_ops_bool", ".short 292", ".byte 255", ".byte 0", ".zero 4", ".quad dump_tree",
    ".popsection",

    // Export records in exact oracle order.  The kernel export format stores
    // license byte string plus empty namespace in the first aligned 8 bytes,
    // then a single symbol pointer.
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    "__export_symbol_rcu_get_gpwrap_count:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_get_gpwrap_count",
    "__export_symbol_rcu_scheduler_active:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_scheduler_active",
    "__export_symbol_rcu_get_gp_kthreads_prio:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_get_gp_kthreads_prio",
    "__export_symbol_rcu_momentary_eqs:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_momentary_eqs",
    "__export_symbol_rcu_get_gp_seq:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_get_gp_seq",
    "__export_symbol_rcu_exp_batches_completed:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_exp_batches_completed",
    "__export_symbol_rcutorture_get_gp_data:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcutorture_get_gp_data",
    "__export_symbol_rcutorture_gather_gp_seqs:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcutorture_gather_gp_seqs",
    "__export_symbol_rcutorture_format_gp_seqs:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcutorture_format_gp_seqs",
    "__export_symbol_rcu_is_watching:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_is_watching",
    "__export_symbol_rcu_set_gpwrap_lag:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_set_gpwrap_lag",
    "__export_symbol_rcu_gp_slow_register:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_gp_slow_register",
    "__export_symbol_rcu_gp_slow_unregister:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_gp_slow_unregister",
    "__export_symbol_rcu_gp_set_torture_wait:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_gp_set_torture_wait",
    "__export_symbol_rcu_force_quiescent_state:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_force_quiescent_state",
    "__export_symbol_call_rcu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad call_rcu",
    "__export_symbol_synchronize_rcu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad synchronize_rcu",
    "__export_symbol_get_completed_synchronize_rcu_full:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad get_completed_synchronize_rcu_full",
    "__export_symbol_get_state_synchronize_rcu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad get_state_synchronize_rcu",
    "__export_symbol_get_state_synchronize_rcu_full:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad get_state_synchronize_rcu_full",
    "__export_symbol_start_poll_synchronize_rcu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad start_poll_synchronize_rcu",
    "__export_symbol_start_poll_synchronize_rcu_full:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad start_poll_synchronize_rcu_full",
    "__export_symbol_poll_state_synchronize_rcu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad poll_state_synchronize_rcu",
    "__export_symbol_poll_state_synchronize_rcu_full:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad poll_state_synchronize_rcu_full",
    "__export_symbol_cond_synchronize_rcu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad cond_synchronize_rcu",
    "__export_symbol_cond_synchronize_rcu_full:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad cond_synchronize_rcu_full",
    "__export_symbol_rcu_barrier:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_barrier",
    "__export_symbol_rcu_exp_jiffies_till_stall_check:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_exp_jiffies_till_stall_check",
    "__export_symbol_rcu_jiffies_till_stall_check:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_jiffies_till_stall_check",
    "__export_symbol_rcu_check_boost_fail:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_check_boost_fail",
    "__export_symbol_show_rcu_gp_kthreads:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad show_rcu_gp_kthreads",
    "__export_symbol_rcu_fwd_progress_check:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_fwd_progress_check",
    "__export_symbol_synchronize_rcu_expedited:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad synchronize_rcu_expedited",
    "__export_symbol_start_poll_synchronize_rcu_expedited:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad start_poll_synchronize_rcu_expedited",
    "__export_symbol_start_poll_synchronize_rcu_expedited_full:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad start_poll_synchronize_rcu_expedited_full",
    "__export_symbol_cond_synchronize_rcu_expedited:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad cond_synchronize_rcu_expedited",
    "__export_symbol_cond_synchronize_rcu_expedited_full:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad cond_synchronize_rcu_expedited_full",
    "__export_symbol_rcu_read_unlock_strict:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_read_unlock_strict",
    "__export_symbol_rcu_all_qs:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_all_qs",
    "__export_symbol_rcu_note_context_switch:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcu_note_context_switch",
    ".popsection",

    // Built-in initcall records in exact oracle order.
    ".pushsection .initcallearly.init,\"a\",@progbits",
    ".long rcu_spawn_gp_kthread - .",
    ".long check_cpu_stall_init - .",
    ".long rcu_sysrq_init - .",
    ".popsection",
    ".pushsection .initcall4.init,\"a\",@progbits",
    ".long init_rcu_stall_sysctl - .",
    ".popsection",

    // Exact active .modinfo stream.  Custom callback parameters intentionally
    // do not generate parmtype records.
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"tree.parmtype=sysrq_rcu:bool\"",
    ".asciz \"tree.parmtype=csd_lock_suppress_rcu_stall:bool\"",
    ".asciz \"tree.parmtype=rcu_normal_wake_from_gp:int\"",
    ".asciz \"tree.parmtype=rcu_kick_kthreads:bool\"",
    ".asciz \"tree.parmtype=jiffies_to_sched_qs:ulong\"",
    ".asciz \"tree.parmtype=jiffies_till_sched_qs:ulong\"",
    ".asciz \"tree.parmtype=rcu_resched_ns:long\"",
    ".asciz \"tree.parmtype=rcu_divisor:int\"",
    ".asciz \"tree.parmtype=qovld:long\"",
    ".asciz \"tree.parmtype=qlowmark:long\"",
    ".asciz \"tree.parmtype=qhimark:long\"",
    ".asciz \"tree.parmtype=blimit:long\"",
    ".asciz \"tree.parmtype=nohz_full_patience_delay:int\"",
    ".asciz \"tree.parmtype=gp_cleanup_delay:int\"",
    ".asciz \"tree.parmtype=gp_init_delay:int\"",
    ".asciz \"tree.parmtype=gp_preinit_delay:int\"",
    ".asciz \"tree.parmtype=kthread_prio:int\"",
    ".asciz \"tree.parmtype=rcu_fanout_leaf:int\"",
    ".asciz \"tree.parmtype=rcu_fanout_exact:bool\"",
    ".asciz \"tree.parmtype=use_softirq:bool\"",
    ".asciz \"tree.parmtype=dump_tree:bool\"",
    ".popsection",
);

#[inline(always)]
pub(crate) unsafe fn set_tsk_need_resched(tsk: *mut bindings::task_struct) {
    // TIF_NEED_RESCHED is bit 4 in thread_info.flags.
    unsafe { bit_test_and_set_locked(4, core::ptr::addr_of_mut!((*tsk).thread_info.flags)) };
}
#[inline(always)]
pub(crate) unsafe fn set_preempt_need_resched() {
    // PREEMPT_NEED_RESCHED is the inverted MSB: clearing it requests
    // rescheduling, which is why this is upstream's "set".  Upstream
    // clear_preempt_need_resched() instead ORs the MSB back in and is not
    // used anywhere in tree RCU.  CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS
    // selects the qword-wide raw_cpu_and_8 composition; the mask is
    // materialized in a register exactly as the oracle's movabs/and pair.
    unsafe {
        core::arch::asm!(
            "andq {mask}, %gs:__preempt_count(%rip)",
            mask = in(reg) 0x7fffffffffffffffu64,
            options(att_syntax, nostack),
        )
    }
}
#[inline(always)]
pub(crate) unsafe fn test_preempt_need_resched() -> bool {
    preempt_count_qword() & PREEMPT_NEED_RESCHED == 0
}
#[inline(always)]
pub(crate) unsafe fn set_need_resched_current() {
    unsafe { set_tsk_need_resched(current()) };
    unsafe { set_preempt_need_resched() };
}
#[inline(always)]
pub(crate) unsafe fn tif_need_resched() -> bool {
    // tif_need_resched() is constant_test_bit(TIF_NEED_RESCHED) on the
    // current thread_info flags word: a volatile qword load whose bit 4 is
    // then tested, exactly the mov/and $0x10 pair visible in the oracle.
    let cur = current();
    unsafe { bit_test(4, core::ptr::addr_of!((*cur).thread_info.flags)) }
}
#[inline(always)]
pub(crate) unsafe fn need_resched() -> bool {
    // Upstream need_resched() tests the TIF_NEED_RESCHED thread-info flag,
    // not the inverted preempt-count MSB.  The two bits are manipulated in
    // lockstep by the scheduler but are distinct pieces of state, and the
    // oracle reads the thread-info flags word at every need_resched() site.
    unsafe { tif_need_resched() }
}
#[inline(always)]
pub(crate) unsafe fn get_cpu() -> c_int {
    unsafe { preempt_disable() };
    smp_processor_id()
}
#[inline(always)]
pub(crate) unsafe fn put_cpu() {
    unsafe { preempt_enable() }
}

// ---- Segmented callback-list inline helpers --------------------------------

#[inline(always)]
pub(crate) unsafe fn rcu_segcblist_empty(rsclp: *const bindings::rcu_segcblist) -> bool {
    unsafe { read_once(core::ptr::addr_of!((*rsclp).head)) }.is_null()
}
#[inline(always)]
pub(crate) unsafe fn rcu_segcblist_n_cbs(rsclp: *const bindings::rcu_segcblist) -> c_long {
    unsafe { read_once(core::ptr::addr_of!((*rsclp).len)) }
}
#[inline(always)]
pub(crate) unsafe fn rcu_segcblist_is_enabled(rsclp: *const bindings::rcu_segcblist) -> bool {
    (unsafe { read_once(core::ptr::addr_of!((*rsclp).flags)) } & SEGCBLIST_ENABLED) != 0
}
#[inline(always)]
pub(crate) unsafe fn rcu_segcblist_restempty(rsclp: *const bindings::rcu_segcblist, seg: usize) -> bool {
    let tail = unsafe { read_once(core::ptr::addr_of!((*rsclp).tails[seg])) };
    unsafe { read_once(tail) }.is_null()
}
#[inline(always)]
pub(crate) unsafe fn rcu_cblist_init(rclp: *mut bindings::rcu_cblist) {
    unsafe {
        write_once(core::ptr::addr_of_mut!((*rclp).head), core::ptr::null_mut());
        write_once(core::ptr::addr_of_mut!((*rclp).tail), core::ptr::addr_of_mut!((*rclp).head));
        write_once(core::ptr::addr_of_mut!((*rclp).len), 0);
    }
}
#[inline(always)]
pub(crate) unsafe fn llist_add(new: *mut bindings::llist_node, head: *mut bindings::llist_head) -> bool {
    let firstp = core::ptr::addr_of_mut!((*head).first) as *mut c_ulong;
    let mut first = unsafe { read_once(core::ptr::addr_of!((*head).first)) };
    loop {
        unsafe { write_once(core::ptr::addr_of_mut!((*new).next), first) };
        let old = unsafe { cmpxchg64_relaxed(firstp, first as c_ulong, new as c_ulong) } as *mut bindings::llist_node;
        if old == first {
            return first.is_null();
        }
        first = old;
    }
}

// ---- arch spinlock (qspinlock) exact x86 composition ------------------------

/// Exact x86 queued_spin_lock() composition: single-word acquire cmpxchg
/// fast path falling back to the out-of-line slowpath.
#[inline(always)]
pub(crate) unsafe fn arch_spin_lock(lock: *mut bindings::arch_spinlock_t) {
    let val = unsafe {
        core::sync::atomic::AtomicU32::from_ptr(lock.cast::<u32>())
            .compare_exchange(0, 1, core::sync::atomic::Ordering::Acquire, core::sync::atomic::Ordering::Relaxed)
    };
    // SAFETY: compare_exchange on a raw shared machine word reproduces the
    // exact upstream lock cmpxchgl fast path; the acquire ordering edge is
    // free on x86 because the locked instruction is already a full fence.
    if let Err(observed) = val {
        if observed != 1 {
            unsafe { queued_spin_lock_slowpath(lock, observed) };
        } else {
            unsafe { queued_spin_lock_slowpath(lock, observed) };
        }
    }
}

/// Exact x86 queued_spin_unlock() composition: release byte-store of zero
/// to the locked byte.  On x86 this is a plain movb because stores are
/// already release-ordered.
#[inline(always)]
pub(crate) unsafe fn arch_spin_unlock(lock: *mut bindings::arch_spinlock_t) {
    // Release ordering must prevent critical-section writes from moving
    // after the unlocking byte store.  This is the same barrier-before-store
    // composition as x86 smp_store_release()/raw_spin_unlock().
    compiler_barrier();
    unsafe { core::ptr::write_volatile(lock.cast::<u8>(), 0) };
}

unsafe extern "C" {
    pub(crate) fn queued_spin_lock_slowpath(lock: *mut bindings::arch_spinlock_t, val: u32);
}

// ---- IRQ-work initialization --------------------------------------------------

/// IRQ_WORK_INIT_HARD() exact object composition.
pub(crate) unsafe fn irq_work_init_hard(work: *mut bindings::irq_work, func: unsafe extern "C" fn(*mut bindings::irq_work)) {
    unsafe {
        core::ptr::write_bytes(work.cast::<u8>(), 0, core::mem::size_of::<bindings::irq_work>());
        // .node.u_flags = IRQ_WORK_HARD_IRQ (0x08): the union overlays the
        // atomic a_flags word immediately after the llist next pointer.
        let flags_ptr = (work.cast::<u8>()).add(core::mem::size_of::<*mut c_void>()).cast::<u32>();
        core::ptr::write_volatile(flags_ptr, 0x08);
        write_once(
            core::ptr::addr_of_mut!((*work).func),
            Some(core::mem::transmute::<unsafe extern "C" fn(*mut bindings::irq_work), unsafe extern "C" fn(*mut bindings::irq_work)>(func)),
        );
    }
}

// ---- kthread convenience wrappers ------------------------------------------

/// kthread_create() wrapper: NUMA_NO_NODE placement, variadic name.
pub(crate) unsafe fn kthread_create(
    threadfn: unsafe extern "C" fn(*mut c_void) -> c_int,
    data: *mut c_void,
    name: *const c_char,
) -> *mut bindings::task_struct {
    unsafe { kthread_create_on_node(Some(threadfn), data, NUMA_NO_NODE, c"%s".as_ptr().cast::<c_char>(), name) }
}

/// kthread_create_worker() wrapper: NUMA_NO_NODE placement.
pub(crate) unsafe fn kthread_create_worker(flags: c_uint, namefmt: *const c_char, idx: c_int) -> *mut bindings::kthread_worker {
    unsafe { kthread_create_worker_on_node(flags, NUMA_NO_NODE, namefmt, idx) }
}

/// kthread_run_worker() exact composition: create then wake.
pub(crate) unsafe fn kthread_run_worker(flags: c_uint, name: *const c_char) -> *mut bindings::kthread_worker {
    let kworker = unsafe { kthread_create_worker_on_node(flags, NUMA_NO_NODE, name) };
    if !kworker.is_null() && !((kworker as c_long) >= -4095 && (kworker as c_long) < 0) {
        unsafe { wake_up_process((*kworker).task) };
    }
    kworker
}

/// IS_ERR() exact composition.
#[inline(always)]
pub(crate) fn is_err(p: *const c_void) -> bool {
    (p as c_ulong) >= (-4095i64) as c_ulong
}

/// IS_ERR_OR_NULL() exact composition.
#[inline(always)]
pub(crate) fn is_err_or_null(p: *const c_void) -> bool {
    p.is_null() || is_err(p)
}

// ---- CPU iteration ------------------------------------------------------------

/// for_each_possible_cpu() exact upstream iteration composition for the
/// active small-NR_CPUS configuration: simple increasing scan over the
/// possible mask.
pub(crate) unsafe fn for_each_possible_cpu(mut body: impl FnMut(c_int)) {
    let mut cpu: c_int = -1;
    loop {
        cpu = unsafe { cpumask_next(cpu, cpu_possible_mask_ptr()) };
        if cpu as c_uint >= unsafe { read_once(core::ptr::addr_of!(nr_cpu_ids)) } {
            break;
        }
        body(cpu);
    }
}

/// cpu_possible_mask exact address.
pub(crate) unsafe fn cpu_possible_mask_ptr() -> *const bindings::cpumask {
    unsafe { core::ptr::addr_of!(__cpu_possible_mask) }
}

/// find_next_bit over a single-word cpumask in the active small config.
pub(crate) unsafe fn cpumask_next(n: c_int, mask: *const bindings::cpumask) -> c_int {
    // cpumask_next: find_next_bit(mask bits, nr_cpumask_bits, n+1) with
    // nr_cpumask_bits == nr_cpu_ids smallconfig constant.  The active
    // configuration has a single u64 mask word.
    let bits = unsafe { read_once((*mask).bits.as_ptr()) };
    let nbits = unsafe { read_once(core::ptr::addr_of!(nr_cpu_ids)) } as c_int;
    let mut i = n.wrapping_add(1);
    while i < nbits {
        if i < 64 && bits.wrapping_shr(i as u32) & 1 != 0 {
            return i;
        }
        i = i.wrapping_add(1);
    }
    nbits
}

/// tick_nohz_full_cpu() is compile-time false without NO_HZ_FULL.
#[inline(always)]
pub(crate) fn tick_nohz_full_cpu(_cpu: c_int) -> bool {
    false
}

