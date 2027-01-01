// SPDX-License-Identifier: GPL-2.0
//! ABI mirrors, machine primitives, static storage, and exact helper
//! composition for the Linux 7.3.7 workqueue port.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

pub(crate) const HZ: c_ulong = 250;
pub(crate) const NR_CPUS: usize = 2;
pub(crate) const NR_STD_WORKER_POOLS: usize = 2;
pub(crate) const UNBOUND_POOL_HASH_ORDER: u32 = 6;
pub(crate) const UNBOUND_POOL_HASH_SIZE: usize = 1 << UNBOUND_POOL_HASH_ORDER;
pub(crate) const BUSY_WORKER_HASH_ORDER: u32 = 6;
pub(crate) const BUSY_WORKER_HASH_SIZE: usize = 1 << BUSY_WORKER_HASH_ORDER;
pub(crate) const MAX_IDLE_WORKERS_RATIO: c_int = 4;
pub(crate) const IDLE_WORKER_TIMEOUT: c_ulong = 300 * HZ;
pub(crate) const MAYDAY_INITIAL_TIMEOUT: c_ulong = 2;
pub(crate) const MAYDAY_INTERVAL: c_ulong = HZ / 10;
pub(crate) const CREATE_COOLDOWN: c_ulong = HZ;
pub(crate) const RESCUER_BATCH: c_uint = 16;
pub(crate) const MIN_NICE: c_int = -20;
pub(crate) const RESCUER_NICE_LEVEL: c_int = MIN_NICE;
pub(crate) const HIGHPRI_NICE_LEVEL: c_int = MIN_NICE;
pub(crate) const WQ_NAME_LEN: usize = 32;
pub(crate) const WORKER_ID_LEN: usize = 10 + WQ_NAME_LEN;
pub(crate) const WORKER_DESC_LEN: usize = 32;
pub(crate) const BH_WORKER_JIFFIES: c_ulong = 1;
pub(crate) const BH_WORKER_RESTARTS: c_int = 10;
pub(crate) const TASKLET_SOFTIRQ: c_uint = 6;
pub(crate) const HI_SOFTIRQ: c_uint = 0;
pub(crate) const TICK_USEC: u64 = 4000;
pub(crate) const NSEC_PER_USEC: u64 = 1000;
pub(crate) const USEC_PER_MSEC: c_ulong = 1000;
pub(crate) const USEC_PER_SEC: c_ulong = 1_000_000;
pub(crate) const PAGE_SIZE: usize = 4096;
pub(crate) const NUMA_NO_NODE: c_int = -1;
pub(crate) const MAX_NUMNODES: c_int = 1;
pub(crate) const GFP_KERNEL: bindings::gfp_t = 0xcc0;
pub(crate) const __GFP_ZERO: bindings::gfp_t = 0x100;
pub(crate) const SLAB_PANIC: bindings::slab_flags_t = 1 << 8;
pub(crate) const PF_WQ_WORKER: c_uint = 0x20;
pub(crate) const PF_MEMALLOC: c_uint = 0x800;
pub(crate) const TASK_RUNNING: c_uint = 0;
pub(crate) const TASK_UNINTERRUPTIBLE: c_uint = 2;
pub(crate) const TASK_NOLOAD: c_uint = 0x400;
pub(crate) const TASK_IDLE: c_uint = TASK_UNINTERRUPTIBLE | TASK_NOLOAD;
pub(crate) const EINTR: c_int = 4;
pub(crate) const EAGAIN: c_int = 11;
pub(crate) const ENOMEM: c_int = 12;
pub(crate) const EINVAL: c_int = 22;
pub(crate) const INT_MAX: c_int = i32::MAX;
pub(crate) const UINT_MAX: c_uint = u32::MAX;

pub(crate) const WORK_STRUCT_PENDING_BIT: u32 = 0;
pub(crate) const WORK_STRUCT_INACTIVE_BIT: u32 = 1;
pub(crate) const WORK_STRUCT_PWQ_BIT: u32 = 2;
pub(crate) const WORK_STRUCT_LINKED_BIT: u32 = 3;
pub(crate) const WORK_STRUCT_FLAG_BITS: u32 = 4;
pub(crate) const WORK_STRUCT_COLOR_SHIFT: u32 = 4;
pub(crate) const WORK_STRUCT_COLOR_BITS: u32 = 4;
pub(crate) const WORK_STRUCT_PWQ_SHIFT: u32 = 8;
pub(crate) const WORK_OFFQ_FLAG_SHIFT: u32 = 4;
pub(crate) const WORK_OFFQ_BH_BIT: u32 = 4;
pub(crate) const WORK_OFFQ_FLAG_END: u32 = 5;
pub(crate) const WORK_OFFQ_FLAG_BITS: u32 = WORK_OFFQ_FLAG_END - WORK_OFFQ_FLAG_SHIFT;
pub(crate) const WORK_OFFQ_DISABLE_SHIFT: u32 = 5;
pub(crate) const WORK_OFFQ_DISABLE_BITS: u32 = 16;
pub(crate) const WORK_OFFQ_POOL_SHIFT: u32 = 21;
pub(crate) const WORK_OFFQ_POOL_BITS: u32 = 31;

pub(crate) const WORK_STRUCT_PENDING: c_ulong = 1 << WORK_STRUCT_PENDING_BIT;
pub(crate) const WORK_STRUCT_INACTIVE: c_ulong = 1 << WORK_STRUCT_INACTIVE_BIT;
pub(crate) const WORK_STRUCT_PWQ: c_ulong = 1 << WORK_STRUCT_PWQ_BIT;
pub(crate) const WORK_STRUCT_LINKED: c_ulong = 1 << WORK_STRUCT_LINKED_BIT;
pub(crate) const WORK_STRUCT_STATIC: c_ulong = 0;
pub(crate) const WORK_NR_COLORS: usize = 16;
pub(crate) const WORK_CPU_UNBOUND: c_int = NR_CPUS as c_int;
pub(crate) const WORK_BUSY_PENDING: c_uint = 1;
pub(crate) const WORK_BUSY_RUNNING: c_uint = 2;
pub(crate) const WORK_OFFQ_BH: c_ulong = 1 << WORK_OFFQ_BH_BIT;
pub(crate) const WORK_OFFQ_FLAG_MASK: c_ulong = ((1 << WORK_OFFQ_FLAG_BITS) - 1) << WORK_OFFQ_FLAG_SHIFT;
pub(crate) const WORK_OFFQ_DISABLE_MASK: c_ulong = ((1 << WORK_OFFQ_DISABLE_BITS) - 1) << WORK_OFFQ_DISABLE_SHIFT;
pub(crate) const WORK_OFFQ_POOL_NONE: c_ulong = (1 << WORK_OFFQ_POOL_BITS) - 1;
pub(crate) const WORK_STRUCT_NO_POOL: c_ulong = WORK_OFFQ_POOL_NONE << WORK_OFFQ_POOL_SHIFT;
pub(crate) const WORK_STRUCT_PWQ_MASK: c_ulong = !((1 << WORK_STRUCT_PWQ_SHIFT) - 1);

pub(crate) const WQ_BH: c_uint = 1 << 0;
pub(crate) const WQ_UNBOUND: c_uint = 1 << 1;
pub(crate) const WQ_FREEZABLE: c_uint = 1 << 2;
pub(crate) const WQ_MEM_RECLAIM: c_uint = 1 << 3;
pub(crate) const WQ_HIGHPRI: c_uint = 1 << 4;
pub(crate) const WQ_CPU_INTENSIVE: c_uint = 1 << 5;
pub(crate) const WQ_SYSFS: c_uint = 1 << 6;
pub(crate) const WQ_POWER_EFFICIENT: c_uint = 1 << 7;
pub(crate) const WQ_PERCPU: c_uint = 1 << 8;
pub(crate) const __WQ_DESTROYING: c_uint = 1 << 15;
pub(crate) const __WQ_DRAINING: c_uint = 1 << 16;
pub(crate) const __WQ_ORDERED: c_uint = 1 << 17;
pub(crate) const __WQ_LEGACY: c_uint = 1 << 18;
pub(crate) const __WQ_DEPRECATED: c_uint = 1 << 19;
pub(crate) const __WQ_BH_ALLOWS: c_uint = WQ_BH | WQ_HIGHPRI | WQ_PERCPU;
pub(crate) const WQ_MAX_ACTIVE: c_int = 2048;
pub(crate) const WQ_DFL_ACTIVE: c_int = WQ_MAX_ACTIVE / 2;
pub(crate) const WQ_DFL_MIN_ACTIVE: c_int = 8;

pub(crate) const WQ_AFFN_DFL: c_uint = 0;
pub(crate) const WQ_AFFN_CPU: c_uint = 1;
pub(crate) const WQ_AFFN_SMT: c_uint = 2;
pub(crate) const WQ_AFFN_CACHE: c_uint = 3;
pub(crate) const WQ_AFFN_CACHE_SHARD: c_uint = 4;
pub(crate) const WQ_AFFN_NUMA: c_uint = 5;
pub(crate) const WQ_AFFN_SYSTEM: c_uint = 6;
pub(crate) const WQ_AFFN_NR_TYPES: c_uint = 7;

pub(crate) const HK_TYPE_DOMAIN: c_int = 1;
pub(crate) const HK_TYPE_KERNEL_NOISE: c_int = 3;
pub(crate) const HK_TYPE_TICK: c_int = HK_TYPE_KERNEL_NOISE;
pub(crate) const HK_TYPE_TIMER: c_int = HK_TYPE_KERNEL_NOISE;

pub(crate) const POOL_BH: c_uint = 1 << 0;
pub(crate) const POOL_MANAGER_ACTIVE: c_uint = 1 << 1;
pub(crate) const POOL_DISASSOCIATED: c_uint = 1 << 2;
pub(crate) const POOL_BH_DRAINING: c_uint = 1 << 3;

pub(crate) const WORKER_DIE: c_uint = 1 << 1;
pub(crate) const WORKER_IDLE: c_uint = 1 << 2;
pub(crate) const WORKER_PREP: c_uint = 1 << 3;
pub(crate) const WORKER_CPU_INTENSIVE: c_uint = 1 << 6;
pub(crate) const WORKER_UNBOUND: c_uint = 1 << 7;
pub(crate) const WORKER_REBOUND: c_uint = 1 << 8;
pub(crate) const WORKER_NOT_RUNNING: c_uint =
    WORKER_PREP | WORKER_CPU_INTENSIVE | WORKER_UNBOUND | WORKER_REBOUND;

pub(crate) const WORK_CANCEL_DELAYED: u32 = 1;
pub(crate) const WORK_CANCEL_DISABLE: u32 = 2;

pub(crate) const TIMER_DEFERRABLE: c_uint = 0x0008_0000;
pub(crate) const TIMER_IRQSAFE: c_uint = 0x0020_0000;

pub(crate) const PREEMPT_NEED_RESCHED: c_ulong = 1 << (c_ulong::BITS - 1);
pub(crate) const SOFTIRQ_MASK: c_ulong = 0x0000_ff00;
pub(crate) const SOFTIRQ_OFFSET: c_ulong = 0x0000_0100;
pub(crate) const HARDIRQ_MASK: c_ulong = 0x0f00_0000;
pub(crate) const NMI_MASK: c_ulong = 0xf000_0000;
pub(crate) const X86_EFLAGS_IF: c_ulong = 1 << 9;

pub(crate) const LIST_POISON1_VALUE: usize = 0xdead_0000_0000_0100;
pub(crate) const LIST_POISON2_VALUE: usize = 0xdead_0000_0000_0122;

pub(crate) const GOLDEN_RATIO_64: u64 = 0x61c8_8646_80b5_83eb;
pub(crate) const JHASH_INITVAL: u32 = 0xdead_beef;

pub(crate) const WQ_CPU_INTENSIVE_THRESH_US_DEFAULT: c_ulong = c_ulong::MAX;

/// Exact `struct worker` first-word union.
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) union WorkerEntry {
    pub(crate) entry: bindings::list_head,
    pub(crate) hentry: bindings::hlist_node,
}

/// Exact active-layout mirror of `struct worker` from workqueue_internal.h.
#[repr(C)]
pub(crate) struct Worker {
    pub(crate) u: WorkerEntry,
    pub(crate) current_work: *mut bindings::work_struct,
    pub(crate) current_func: bindings::work_func_t,
    pub(crate) current_pwq: *mut PoolWorkqueue,
    pub(crate) current_at: u64,
    pub(crate) current_start: c_ulong,
    pub(crate) current_color: c_uint,
    pub(crate) sleeping: c_int,
    pub(crate) last_func: bindings::work_func_t,
    pub(crate) scheduled: bindings::list_head,
    pub(crate) task: *mut bindings::task_struct,
    pub(crate) pool: *mut WorkerPool,
    pub(crate) node: bindings::list_head,
    pub(crate) last_active: c_ulong,
    pub(crate) flags: c_uint,
    pub(crate) id: c_int,
    pub(crate) desc: [c_char; WORKER_DESC_LEN],
    pub(crate) rescue_wq: *mut WorkqueueStruct,
}

/// Exact active-layout mirror of `struct worker_pool`.
#[repr(C)]
pub(crate) struct WorkerPool {
    pub(crate) lock: bindings::raw_spinlock_t,
    pub(crate) cpu: c_int,
    pub(crate) node: c_int,
    pub(crate) id: c_int,
    pub(crate) flags: c_uint,
    pub(crate) last_progress_ts: c_ulong,
    pub(crate) cpu_stall: bool,
    pub(crate) nr_running: c_int,
    pub(crate) worklist: bindings::list_head,
    pub(crate) nr_workers: c_int,
    pub(crate) nr_idle: c_int,
    pub(crate) idle_list: bindings::list_head,
    pub(crate) idle_timer: bindings::timer_list,
    pub(crate) idle_cull_work: bindings::work_struct,
    pub(crate) mayday_timer: bindings::timer_list,
    pub(crate) busy_hash: [bindings::hlist_head; BUSY_WORKER_HASH_SIZE],
    pub(crate) manager: *mut Worker,
    pub(crate) last_woken_worker: *mut Worker,
    pub(crate) workers: bindings::list_head,
    pub(crate) worker_ida: bindings::ida,
    pub(crate) attrs: *mut bindings::workqueue_attrs,
    pub(crate) hash_node: bindings::hlist_node,
    pub(crate) refcnt: c_int,
    pub(crate) rcu: bindings::callback_head,
}

/// Exact 256-byte-aligned mirror of `struct pool_workqueue`.
#[repr(C, align(256))]
pub(crate) struct PoolWorkqueue {
    pub(crate) pool: *mut WorkerPool,
    pub(crate) wq: *mut WorkqueueStruct,
    pub(crate) work_color: c_int,
    pub(crate) flush_color: c_int,
    pub(crate) refcnt: c_int,
    pub(crate) nr_in_flight: [c_int; WORK_NR_COLORS],
    pub(crate) plugged: bool,
    pub(crate) nr_active: c_int,
    pub(crate) inactive_works: bindings::list_head,
    pub(crate) pending_node: bindings::list_head,
    pub(crate) pwqs_node: bindings::list_head,
    pub(crate) mayday_node: bindings::list_head,
    pub(crate) mayday_cursor: bindings::work_struct,
    pub(crate) stats: [u64; 8],
    pub(crate) release_work: bindings::kthread_work,
    pub(crate) rcu: bindings::callback_head,
}

/// Exact active-layout mirror of `struct wq_node_nr_active`.
#[repr(C)]
pub(crate) struct WqNodeNrActive {
    pub(crate) max: c_int,
    pub(crate) nr: bindings::atomic_t,
    pub(crate) lock: bindings::raw_spinlock_t,
    pub(crate) pending_pwqs: bindings::list_head,
}

/// Exact active-layout mirror of the visible workqueue object.  The flexible
/// node array is instantiated for `nr_node_ids + 1 == 2` entries.
#[repr(C, align(64))]
pub(crate) struct WorkqueueStruct {
    pub(crate) pwqs: bindings::list_head,
    pub(crate) list: bindings::list_head,
    pub(crate) mutex: bindings::mutex,
    pub(crate) work_color: c_int,
    pub(crate) flush_color: c_int,
    pub(crate) nr_pwqs_to_flush: bindings::atomic_t,
    pub(crate) first_flusher: *mut WqFlusher,
    pub(crate) flusher_queue: bindings::list_head,
    pub(crate) flusher_overflow: bindings::list_head,
    pub(crate) maydays: bindings::list_head,
    pub(crate) rescuer: *mut Worker,
    pub(crate) nr_drainers: c_int,
    pub(crate) max_active: c_int,
    pub(crate) min_active: c_int,
    pub(crate) saved_max_active: c_int,
    pub(crate) saved_min_active: c_int,
    pub(crate) attrs: *mut bindings::workqueue_attrs,
    pub(crate) dfl_pwq: *mut PoolWorkqueue,
    pub(crate) name: [c_char; WQ_NAME_LEN],
    pub(crate) rcu: bindings::callback_head,
    pub(crate) _hot_pad: [u8; 32],
    pub(crate) flags: c_uint,
    pub(crate) cpu_pwq: *mut *mut PoolWorkqueue,
    pub(crate) node_nr_active: [*mut WqNodeNrActive; 2],
}

/// Exact `struct wq_flusher` layout.
#[repr(C)]
pub(crate) struct WqFlusher {
    pub(crate) list: bindings::list_head,
    pub(crate) flush_color: c_int,
    pub(crate) done: bindings::completion,
}

/// Exact `struct wq_barrier` layout.
#[repr(C)]
pub(crate) struct WqBarrier {
    pub(crate) work: bindings::work_struct,
    pub(crate) done: bindings::completion,
    pub(crate) task: *mut bindings::task_struct,
}

/// Exact `struct wq_drain_dead_softirq_work` layout.
#[repr(C)]
pub(crate) struct WqDrainDeadSoftirqWork {
    pub(crate) work: bindings::work_struct,
    pub(crate) pool: *mut WorkerPool,
    pub(crate) done: bindings::completion,
}

/// Exact `struct apply_wqattrs_ctx` layout for NR_CPUS=2.
#[repr(C)]
pub(crate) struct ApplyWqattrsCtx {
    pub(crate) wq: *mut WorkqueueStruct,
    pub(crate) attrs: *mut bindings::workqueue_attrs,
    pub(crate) list: bindings::list_head,
    pub(crate) dfl_pwq: *mut PoolWorkqueue,
    pub(crate) pwq_tbl: [*mut PoolWorkqueue; NR_CPUS],
}

/// Exact `struct work_for_cpu` layout.
#[repr(C)]
pub(crate) struct WorkForCpu {
    pub(crate) work: bindings::work_struct,
    pub(crate) fn_: Option<unsafe extern "C" fn(*mut c_void) -> isize>,
    pub(crate) arg: *mut c_void,
    pub(crate) ret: isize,
}

/// Exact `struct wq_pod_type` layout.
#[repr(C)]
pub(crate) struct WqPodType {
    pub(crate) nr_pods: c_int,
    pub(crate) pod_cpus: *mut bindings::cpumask_var_t,
    pub(crate) pod_node: *mut c_int,
    pub(crate) cpu_pod: *mut c_int,
}

/// Exact `struct llc_shard_layout` layout.
#[repr(C)]
pub(crate) struct LlcShardLayout {
    pub(crate) nr_large_shards: c_int,
    pub(crate) cores_per_shard: c_int,
    pub(crate) nr_shards: c_int,
}

/// Exact `struct work_offq_data` layout.
#[repr(C)]
#[derive(Default)]
pub(crate) struct WorkOffqData {
    pub(crate) pool_id: u32,
    pub(crate) disable: u32,
    pub(crate) flags: u32,
}

// Compile-time layout probes independently extracted from the C oracle build.
const _: () = assert!(core::mem::size_of::<Worker>() == 176);
const _: () = assert!(core::mem::align_of::<Worker>() == 8);
const _: () = assert!(core::mem::offset_of!(Worker, u) == 0);
const _: () = assert!(core::mem::offset_of!(Worker, current_work) == 16);
const _: () = assert!(core::mem::offset_of!(Worker, current_func) == 24);
const _: () = assert!(core::mem::offset_of!(Worker, current_pwq) == 32);
const _: () = assert!(core::mem::offset_of!(Worker, current_at) == 40);
const _: () = assert!(core::mem::offset_of!(Worker, current_start) == 48);
const _: () = assert!(core::mem::offset_of!(Worker, current_color) == 56);
const _: () = assert!(core::mem::offset_of!(Worker, sleeping) == 60);
const _: () = assert!(core::mem::offset_of!(Worker, last_func) == 64);
const _: () = assert!(core::mem::offset_of!(Worker, scheduled) == 72);
const _: () = assert!(core::mem::offset_of!(Worker, task) == 88);
const _: () = assert!(core::mem::offset_of!(Worker, pool) == 96);
const _: () = assert!(core::mem::offset_of!(Worker, node) == 104);
const _: () = assert!(core::mem::offset_of!(Worker, last_active) == 120);
const _: () = assert!(core::mem::offset_of!(Worker, flags) == 128);
const _: () = assert!(core::mem::offset_of!(Worker, id) == 132);
const _: () = assert!(core::mem::offset_of!(Worker, desc) == 136);
const _: () = assert!(core::mem::offset_of!(Worker, rescue_wq) == 168);

const _: () = assert!(core::mem::size_of::<WorkerPool>() == 800);
const _: () = assert!(core::mem::align_of::<WorkerPool>() == 8);
const _: () = assert!(core::mem::offset_of!(WorkerPool, lock) == 0);
const _: () = assert!(core::mem::offset_of!(WorkerPool, cpu) == 4);
const _: () = assert!(core::mem::offset_of!(WorkerPool, node) == 8);
const _: () = assert!(core::mem::offset_of!(WorkerPool, id) == 12);
const _: () = assert!(core::mem::offset_of!(WorkerPool, flags) == 16);
const _: () = assert!(core::mem::offset_of!(WorkerPool, last_progress_ts) == 24);
const _: () = assert!(core::mem::offset_of!(WorkerPool, cpu_stall) == 32);
const _: () = assert!(core::mem::offset_of!(WorkerPool, nr_running) == 36);
const _: () = assert!(core::mem::offset_of!(WorkerPool, worklist) == 40);
const _: () = assert!(core::mem::offset_of!(WorkerPool, nr_workers) == 56);
const _: () = assert!(core::mem::offset_of!(WorkerPool, nr_idle) == 60);
const _: () = assert!(core::mem::offset_of!(WorkerPool, idle_list) == 64);
const _: () = assert!(core::mem::offset_of!(WorkerPool, idle_timer) == 80);
const _: () = assert!(core::mem::offset_of!(WorkerPool, idle_cull_work) == 120);
const _: () = assert!(core::mem::offset_of!(WorkerPool, mayday_timer) == 152);
const _: () = assert!(core::mem::offset_of!(WorkerPool, busy_hash) == 192);
const _: () = assert!(core::mem::offset_of!(WorkerPool, manager) == 704);
const _: () = assert!(core::mem::offset_of!(WorkerPool, last_woken_worker) == 712);
const _: () = assert!(core::mem::offset_of!(WorkerPool, workers) == 720);
const _: () = assert!(core::mem::offset_of!(WorkerPool, worker_ida) == 736);
const _: () = assert!(core::mem::offset_of!(WorkerPool, attrs) == 752);
const _: () = assert!(core::mem::offset_of!(WorkerPool, hash_node) == 760);
const _: () = assert!(core::mem::offset_of!(WorkerPool, refcnt) == 776);
const _: () = assert!(core::mem::offset_of!(WorkerPool, rcu) == 784);

const _: () = assert!(core::mem::size_of::<PoolWorkqueue>() == 512);
const _: () = assert!(core::mem::align_of::<PoolWorkqueue>() == 256);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, pool) == 0);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, wq) == 8);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, work_color) == 16);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, flush_color) == 20);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, refcnt) == 24);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, nr_in_flight) == 28);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, plugged) == 92);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, nr_active) == 96);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, inactive_works) == 104);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, pending_node) == 120);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, pwqs_node) == 136);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, mayday_node) == 152);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, mayday_cursor) == 168);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, stats) == 200);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, release_work) == 264);
const _: () = assert!(core::mem::offset_of!(PoolWorkqueue, rcu) == 304);

const _: () = assert!(core::mem::size_of::<WqNodeNrActive>() == 32);
const _: () = assert!(core::mem::offset_of!(WqNodeNrActive, max) == 0);
const _: () = assert!(core::mem::offset_of!(WqNodeNrActive, nr) == 4);
const _: () = assert!(core::mem::offset_of!(WqNodeNrActive, lock) == 8);
const _: () = assert!(core::mem::offset_of!(WqNodeNrActive, pending_pwqs) == 16);

const _: () = assert!(core::mem::size_of::<WorkqueueStruct>() == 320);
const _: () = assert!(core::mem::align_of::<WorkqueueStruct>() == 64);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, pwqs) == 0);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, list) == 16);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, mutex) == 32);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, work_color) == 56);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, flush_color) == 60);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, nr_pwqs_to_flush) == 64);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, first_flusher) == 72);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, flusher_queue) == 80);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, flusher_overflow) == 96);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, maydays) == 112);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, rescuer) == 128);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, nr_drainers) == 136);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, max_active) == 140);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, min_active) == 144);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, saved_max_active) == 148);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, saved_min_active) == 152);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, attrs) == 160);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, dfl_pwq) == 168);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, name) == 176);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, rcu) == 208);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, flags) == 256);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, cpu_pwq) == 264);
const _: () = assert!(core::mem::offset_of!(WorkqueueStruct, node_nr_active) == 272);

const _: () = assert!(core::mem::size_of::<WqFlusher>() == 56);
const _: () = assert!(core::mem::offset_of!(WqFlusher, list) == 0);
const _: () = assert!(core::mem::offset_of!(WqFlusher, flush_color) == 16);
const _: () = assert!(core::mem::offset_of!(WqFlusher, done) == 24);
const _: () = assert!(core::mem::size_of::<bindings::work_struct>() == 32);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, data) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, entry) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, func) == 24);
const _: () = assert!(core::mem::size_of::<bindings::workqueue_attrs>() == 40);
const _: () = assert!(core::mem::offset_of!(bindings::workqueue_attrs, nice) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::workqueue_attrs, cpumask) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::workqueue_attrs, __pod_cpumask) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::workqueue_attrs, affn_strict) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::workqueue_attrs, affn_scope) == 28);
const _: () = assert!(core::mem::offset_of!(bindings::workqueue_attrs, ordered) == 32);
const _: () = assert!(core::mem::size_of::<bindings::completion>() == 32);
const _: () = assert!(core::mem::size_of::<WqPodType>() == 32);
const _: () = assert!(core::mem::size_of::<LlcShardLayout>() == 12);

macro_rules! zeroed_c_storage {
    () => {{
        // SAFETY: Every use in this translation unit is a C ABI storage object
        // for which all-zero bytes are the valid zero-initialized state.  The
        // types contain raw pointers, integers, lists, locks, or nested kernel
        // structs with the same property; no Rust references or enum niches are
        // instantiated through this macro.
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

/// x86 `BUG()` in this configuration: even with `CONFIG_BUG` unset, the
/// architecture provides `HAVE_ARCH_BUG`, so the trap is a bare volatile
/// `ud2` — not the asm-generic infinite loop.  Rust/LLVM materializes its own
/// second `ud2` if a noreturn/unreachable intrinsic follows the asm, so this
/// deliberately models only the architectural trap.  Execution cannot fall
/// through it in the machine, regardless of LLVM's conservative control flow.
#[inline(always)]
pub(crate) unsafe fn bug_trap() {
    unsafe {
        core::arch::asm!("ud2", options(nostack));
    }
}

#[inline(always)]
pub(crate) unsafe fn bug_on_exact(condition: bool) {
    if condition {
        unsafe { bug_trap() }
    }
}

// ---- Exact static storage -------------------------------------------------

#[repr(C, align(64))]
pub(crate) struct PerCpuSharedAligned<T>(T);

const _: () = assert!(core::mem::size_of::<PerCpuSharedAligned<[WorkerPool; NR_STD_WORKER_POOLS]>>() == 1600);
const _: () = assert!(core::mem::size_of::<PerCpuSharedAligned<[bindings::irq_work; NR_STD_WORKER_POOLS]>>() == 64);
const _: () = assert!(core::mem::align_of::<PerCpuSharedAligned<[WorkerPool; NR_STD_WORKER_POOLS]>>() == 64);

// LLVM reorders independent Rust statics within a section even when their
// alignment is uniform.  These three objects have a load-bearing oracle
// per-cpu template layout (cpu_worker_pools@0, bh_worker_pools@0x640,
// bh_pool_irq_works@0xc80), so their zero-filled storage is emitted in one
// ordered assembly block and only declared to Rust here.
core::arch::global_asm!(
    ".pushsection .data..percpu..shared_aligned,\"wa\",@progbits",
    ".p2align 6",
    ".type cpu_worker_pools,@object",
    "cpu_worker_pools:",
    ".zero 0x640",
    ".size cpu_worker_pools,0x640",
    ".type bh_worker_pools,@object",
    "bh_worker_pools:",
    ".zero 0x640",
    ".size bh_worker_pools,0x640",
    ".type bh_pool_irq_works,@object",
    "bh_pool_irq_works:",
    ".zero 0x40",
    ".size bh_pool_irq_works,0x40",
    ".popsection",
);

unsafe extern "C" {
    #[link_name = "cpu_worker_pools"]
    pub(crate) static mut CPU_WORKER_POOLS: PerCpuSharedAligned<[WorkerPool; NR_STD_WORKER_POOLS]>;
    #[link_name = "bh_worker_pools"]
    pub(crate) static mut BH_WORKER_POOLS: PerCpuSharedAligned<[WorkerPool; NR_STD_WORKER_POOLS]>;
    #[link_name = "bh_pool_irq_works"]
    pub(crate) static mut BH_POOL_IRQ_WORKS: PerCpuSharedAligned<[bindings::irq_work; NR_STD_WORKER_POOLS]>;
}

#[export_name = "wq_rr_cpu_last"]
#[link_section = ".data..percpu"]
pub(crate) static mut WQ_RR_CPU_LAST: c_int = 0;

#[export_name = "wq_topo_initialized"]
#[link_section = ".data..read_mostly"]
pub(crate) static mut WQ_TOPO_INITIALIZED: bool = false;

// `.data` has only five non-zero scalar/list/idr objects upstream.  Their
// relative order is observable in the oracle object, while LLVM freely
// reorders Rust statics, so emit the complete ordered `.data` template here.
// worker_pool_idr is xarray { unlocked zero spinlock, IDR_RT_MARKER=0x01000004,
// NULL head } followed by zero idr_base/idr_next.  workqueues is the canonical
// self-linked LIST_HEAD.  The remaining initializers are WQ_AFFN_CACHE_SHARD,
// 8, and ULONG_MAX respectively.
core::arch::global_asm!(
    ".pushsection .data,\"wa\",@progbits",
    ".p2align 4",
    ".type worker_pool_idr,@object",
    "worker_pool_idr:",
    ".long 0",
    ".long 0x01000004",
    ".quad 0",
    ".long 0",
    ".long 0",
    ".size worker_pool_idr,0x18",
    ".p2align 4",
    ".type workqueues,@object",
    "workqueues:",
    ".quad workqueues",
    ".quad workqueues",
    ".size workqueues,0x10",
    ".type wq_affn_dfl,@object",
    "wq_affn_dfl:",
    ".long 4",
    ".size wq_affn_dfl,4",
    ".type wq_cache_shard_size,@object",
    "wq_cache_shard_size:",
    ".long 8",
    ".size wq_cache_shard_size,4",
    ".type wq_cpu_intensive_thresh_us,@object",
    "wq_cpu_intensive_thresh_us:",
    ".quad -1",
    ".size wq_cpu_intensive_thresh_us,8",
    ".popsection",
);

unsafe extern "C" {
    #[link_name = "worker_pool_idr"]
    pub(crate) static mut WORKER_POOL_IDR: bindings::idr;
    #[link_name = "workqueues"]
    pub(crate) static mut WORKQUEUES: bindings::list_head;
    #[link_name = "wq_affn_dfl"]
    pub(crate) static mut WQ_AFFN_DFL_VALUE: c_uint;
    #[link_name = "wq_cache_shard_size"]
    pub(crate) static mut WQ_CACHE_SHARD_SIZE: c_uint;
    #[link_name = "wq_cpu_intensive_thresh_us"]
    pub(crate) static mut WQ_CPU_INTENSIVE_THRESH_US: c_ulong;
}

// `.bss` is zero-filled, but its object order and padding are still visible
// in the oracle object (and in relocation addends such as the module-parameter
// storage).  GCC emits these statics in reverse declaration order with exact
// alignment holes; LLVM freely reorders independent Rust statics.  Emit the
// complete ordered zero-storage template explicitly and only declare it here.
core::arch::global_asm!(
    ".pushsection .bss,\"wa\",@nobits",
    ".p2align 5",
    ".globl system_bh_highpri_wq",
    ".type system_bh_highpri_wq,@object",
    "system_bh_highpri_wq:", ".zero 0x8",
    ".size system_bh_highpri_wq,0x8",
    ".globl system_bh_wq",
    ".type system_bh_wq,@object",
    "system_bh_wq:", ".zero 0x8",
    ".size system_bh_wq,0x8",
    ".org 0x10",
    ".type cpumask.0,@object",
    "cpumask.0:", ".zero 0x8",
    ".size cpumask.0,0x8",
    ".org 0x18",
    ".type __key.4,@object",
    "__key.4:",
    ".size __key.4,0",
    ".org 0x20",
    ".type ordered_wq_attrs,@object",
    "ordered_wq_attrs:", ".zero 0x10",
    ".size ordered_wq_attrs,0x10",
    ".type unbound_std_wq_attrs,@object",
    "unbound_std_wq_attrs:", ".zero 0x10",
    ".size unbound_std_wq_attrs,0x10",
    ".org 0x40",
    ".type unbound_pool_hash,@object",
    "unbound_pool_hash:", ".zero 0x200",
    ".size unbound_pool_hash,0x200",
    ".type wq_debug_force_rr_cpu,@object",
    "wq_debug_force_rr_cpu:", ".zero 1",
    ".size wq_debug_force_rr_cpu,1",
    ".org 0x248",
    ".type wq_requested_unbound_cpumask,@object",
    "wq_requested_unbound_cpumask:", ".zero 0x8",
    ".size wq_requested_unbound_cpumask,0x8",
    ".type wq_unbound_cpumask,@object",
    "wq_unbound_cpumask:", ".zero 0x8",
    ".size wq_unbound_cpumask,0x8",
    ".type wq_online_cpumask,@object",
    "wq_online_cpumask:", ".zero 0x8",
    ".size wq_online_cpumask,0x8",
    ".type manager_wait,@object",
    "manager_wait:", ".zero 0x8",
    ".size manager_wait,0x8",
    ".org 0x268",
    ".type wq_mayday_lock,@object",
    "wq_mayday_lock:", ".zero 0x4",
    ".size wq_mayday_lock,0x4",
    ".org 0x270",
    ".type wq_pool_attach_mutex,@object",
    "wq_pool_attach_mutex:", ".zero 0x18",
    ".size wq_pool_attach_mutex,0x18",
    ".org 0x290",
    ".type wq_pool_mutex,@object",
    "wq_pool_mutex:", ".zero 0x18",
    ".size wq_pool_mutex,0x18",
    ".type unbound_wq_update_pwq_attrs_buf,@object",
    "unbound_wq_update_pwq_attrs_buf:", ".zero 0x8",
    ".size unbound_wq_update_pwq_attrs_buf,0x8",
    ".org 0x2c0",
    ".type wq_pod_types,@object",
    "wq_pod_types:", ".zero 0xe0",
    ".size wq_pod_types,0xe0",
    ".type pwq_cache,@object",
    "pwq_cache:", ".zero 0x8",
    ".size pwq_cache,0x8",
    ".type wq_online,@object",
    "wq_online:", ".zero 1",
    ".size wq_online,1",
    ".type wq_power_efficient,@object",
    "wq_power_efficient:", ".zero 1",
    ".size wq_power_efficient,1",
    ".popsection",
);

unsafe extern "C" {
    #[link_name = "wq_power_efficient"]
    pub(crate) static mut WQ_POWER_EFFICIENT_VALUE: bool;
    #[link_name = "wq_debug_force_rr_cpu"]
    pub(crate) static mut WQ_DEBUG_FORCE_RR_CPU: bool;
    #[link_name = "wq_online"]
    pub(crate) static mut WQ_ONLINE: bool;
    #[link_name = "pwq_cache"]
    pub(crate) static mut PWQ_CACHE: *mut bindings::kmem_cache;
    #[link_name = "wq_pod_types"]
    pub(crate) static mut WQ_POD_TYPES: [WqPodType; WQ_AFFN_NR_TYPES as usize];
    #[link_name = "unbound_wq_update_pwq_attrs_buf"]
    pub(crate) static mut UNBOUND_WQ_UPDATE_PWQ_ATTRS_BUF: *mut bindings::workqueue_attrs;
    #[link_name = "wq_pool_mutex"]
    pub(crate) static mut WQ_POOL_MUTEX: bindings::mutex;
    #[link_name = "wq_pool_attach_mutex"]
    pub(crate) static mut WQ_POOL_ATTACH_MUTEX: bindings::mutex;
    #[link_name = "wq_mayday_lock"]
    pub(crate) static mut WQ_MAYDAY_LOCK: bindings::raw_spinlock_t;
    #[link_name = "manager_wait"]
    pub(crate) static mut MANAGER_WAIT: bindings::rcuwait;
    #[link_name = "wq_online_cpumask"]
    pub(crate) static mut WQ_ONLINE_CPUMASK: bindings::cpumask_var_t;
    #[link_name = "wq_unbound_cpumask"]
    pub(crate) static mut WQ_UNBOUND_CPUMASK: bindings::cpumask_var_t;
    #[link_name = "wq_requested_unbound_cpumask"]
    pub(crate) static mut WQ_REQUESTED_UNBOUND_CPUMASK: bindings::cpumask_var_t;
    #[link_name = "unbound_pool_hash"]
    pub(crate) static mut UNBOUND_POOL_HASH: [bindings::hlist_head; UNBOUND_POOL_HASH_SIZE];
    #[link_name = "unbound_std_wq_attrs"]
    pub(crate) static mut UNBOUND_STD_WQ_ATTRS: [*mut bindings::workqueue_attrs; NR_STD_WORKER_POOLS];
    #[link_name = "ordered_wq_attrs"]
    pub(crate) static mut ORDERED_WQ_ATTRS: [*mut bindings::workqueue_attrs; NR_STD_WORKER_POOLS];
    #[link_name = "system_bh_wq"]
    pub(crate) static mut SYSTEM_BH_WQ: *mut WorkqueueStruct;
    #[link_name = "system_bh_highpri_wq"]
    pub(crate) static mut SYSTEM_BH_HIGHPRI_WQ: *mut WorkqueueStruct;
    #[link_name = "cpumask.0"]
    pub(crate) static mut RESTORE_UNBOUND_CPUMASK: bindings::cpumask;
    #[link_name = "__key.4"]
    pub(crate) static COMPLETION_KEY_4: [u8; 0];
}

#[export_name = "wq_cmdline_cpumask"]
#[link_section = ".init.data"]
pub(crate) static mut WQ_CMDLINE_CPUMASK: bindings::cpumask = zeroed_c_storage!();

// The same reverse-declaration ordering constraint applies to the small
// ordered zero-object sections.  These templates make the exported workqueue
// pointer positions and the six once bytes oracle-exact rather than depending
// on LLVM's static emission order.
core::arch::global_asm!(
    ".pushsection .data..ro_after_init,\"wa\",@progbits",
    ".p2align 3",
    ".globl system_dfl_long_wq",
    ".type system_dfl_long_wq,@object",
    "system_dfl_long_wq:", ".zero 0x8",
    ".size system_dfl_long_wq,0x8",
    ".globl system_freezable_power_efficient_wq",
    ".type system_freezable_power_efficient_wq,@object",
    "system_freezable_power_efficient_wq:", ".zero 0x8",
    ".size system_freezable_power_efficient_wq,0x8",
    ".globl system_power_efficient_wq",
    ".type system_power_efficient_wq,@object",
    "system_power_efficient_wq:", ".zero 0x8",
    ".size system_power_efficient_wq,0x8",
    ".globl system_freezable_wq",
    ".type system_freezable_wq,@object",
    "system_freezable_wq:", ".zero 0x8",
    ".size system_freezable_wq,0x8",
    ".globl system_dfl_wq",
    ".type system_dfl_wq,@object",
    "system_dfl_wq:", ".zero 0x8",
    ".size system_dfl_wq,0x8",
    ".globl system_unbound_wq",
    ".type system_unbound_wq,@object",
    "system_unbound_wq:", ".zero 0x8",
    ".size system_unbound_wq,0x8",
    ".globl system_long_wq",
    ".type system_long_wq,@object",
    "system_long_wq:", ".zero 0x8",
    ".size system_long_wq,0x8",
    ".globl system_highpri_wq",
    ".type system_highpri_wq,@object",
    "system_highpri_wq:", ".zero 0x8",
    ".size system_highpri_wq,0x8",
    ".globl system_percpu_wq",
    ".type system_percpu_wq,@object",
    "system_percpu_wq:", ".zero 0x8",
    ".size system_percpu_wq,0x8",
    ".globl system_wq",
    ".type system_wq,@object",
    "system_wq:", ".zero 0x8",
    ".size system_wq,0x8",
    ".type pwq_release_worker,@object",
    "pwq_release_worker:", ".zero 0x8",
    ".size pwq_release_worker,0x8",
    ".popsection",
    ".pushsection .data..once,\"wa\",@progbits",
    ".type __already_done.5,@object",
    "__already_done.5:", ".zero 1",
    ".size __already_done.5,1",
    ".type __already_done.6,@object",
    "__already_done.6:", ".zero 1",
    ".size __already_done.6,1",
    ".type __already_done.7,@object",
    "__already_done.7:", ".zero 1",
    ".size __already_done.7,1",
    ".type __already_done.8,@object",
    "__already_done.8:", ".zero 1",
    ".size __already_done.8,1",
    ".type __already_done.9,@object",
    "__already_done.9:", ".zero 1",
    ".size __already_done.9,1",
    ".type __already_done.10,@object",
    "__already_done.10:", ".zero 1",
    ".size __already_done.10,1",
    ".popsection",
);

unsafe extern "C" {
    #[link_name = "pwq_release_worker"]
    pub(crate) static mut PWQ_RELEASE_WORKER: *mut bindings::kthread_worker;
    #[link_name = "system_wq"]
    pub(crate) static mut SYSTEM_WQ: *mut WorkqueueStruct;
    #[link_name = "system_percpu_wq"]
    pub(crate) static mut SYSTEM_PERCPU_WQ: *mut WorkqueueStruct;
    #[link_name = "system_highpri_wq"]
    pub(crate) static mut SYSTEM_HIGHPRI_WQ: *mut WorkqueueStruct;
    #[link_name = "system_long_wq"]
    pub(crate) static mut SYSTEM_LONG_WQ: *mut WorkqueueStruct;
    #[link_name = "system_unbound_wq"]
    pub(crate) static mut SYSTEM_UNBOUND_WQ: *mut WorkqueueStruct;
    #[link_name = "system_dfl_wq"]
    pub(crate) static mut SYSTEM_DFL_WQ: *mut WorkqueueStruct;
    #[link_name = "system_freezable_wq"]
    pub(crate) static mut SYSTEM_FREEZABLE_WQ: *mut WorkqueueStruct;
    #[link_name = "system_power_efficient_wq"]
    pub(crate) static mut SYSTEM_POWER_EFFICIENT_WQ: *mut WorkqueueStruct;
    #[link_name = "system_freezable_power_efficient_wq"]
    pub(crate) static mut SYSTEM_FREEZABLE_POWER_EFFICIENT_WQ: *mut WorkqueueStruct;
    #[link_name = "system_dfl_long_wq"]
    pub(crate) static mut SYSTEM_DFL_LONG_WQ: *mut WorkqueueStruct;
    #[link_name = "__already_done.5"]
    pub(crate) static mut ALREADY_DONE_5: u8;
    #[link_name = "__already_done.6"]
    pub(crate) static mut ALREADY_DONE_6: u8;
    #[link_name = "__already_done.7"]
    pub(crate) static mut ALREADY_DONE_7: u8;
    #[link_name = "__already_done.8"]
    pub(crate) static mut ALREADY_DONE_8: u8;
    #[link_name = "__already_done.9"]
    pub(crate) static mut ALREADY_DONE_9: u8;
    #[link_name = "__already_done.10"]
    pub(crate) static mut ALREADY_DONE_10: u8;
}

#[export_name = "cpu_shard_id"]
#[link_section = ".init.data"]
pub(crate) static mut CPU_SHARD_ID: [c_int; NR_CPUS] = [0; NR_CPUS];

// Oracle `.rodata` has a strict 32-byte-aligned object order: the two
// __func__ names, the kernel-parameter name strings, wq_affn_dfl_ops, and
// finally the wq_affn_names pointer vector.  LLVM neither preserves that
// order nor keeps immutable and accidentally-mutable objects in one section,
// so emit the complete ordered template explicitly.  The seven pointees are
// assembler-local mergeable strings referenced by the final vector.
core::arch::global_asm!(
    ".pushsection .rodata.str1.1,\"aMS\",@progbits,1",
    ".Lwq_affn_str_default:", ".asciz \"default\"",
    ".Lwq_affn_str_cpu:", ".asciz \"cpu\"",
    ".Lwq_affn_str_smt:", ".asciz \"smt\"",
    ".Lwq_affn_str_cache:", ".asciz \"cache\"",
    ".Lwq_affn_str_cache_shard:", ".asciz \"cache_shard\"",
    ".Lwq_affn_str_numa:", ".asciz \"numa\"",
    ".Lwq_affn_str_system:", ".asciz \"system\"",
    ".popsection",
    ".pushsection .rodata,\"a\",@progbits",
    ".p2align 5",
    ".type __func__.1,@object",
    "__func__.1:", ".asciz \"destroy_workqueue\"",
    ".size __func__.1,18",
    ".p2align 5",
    ".type __func__.3,@object",
    "__func__.3:", ".asciz \"drain_workqueue\"",
    ".size __func__.3,16",
    ".p2align 5",
    ".type __param_str_default_affinity_scope,@object",
    "__param_str_default_affinity_scope:", ".asciz \"workqueue.default_affinity_scope\"",
    ".size __param_str_default_affinity_scope,33",
    ".p2align 5",
    ".type wq_affn_dfl_ops,@object",
    "wq_affn_dfl_ops:",
    ".long 0", ".long 0",
    ".quad wq_affn_dfl_set",
    ".quad wq_affn_dfl_get",
    ".quad 0",
    ".size wq_affn_dfl_ops,32",
    ".type __param_str_debug_force_rr_cpu,@object",
    "__param_str_debug_force_rr_cpu:", ".asciz \"workqueue.debug_force_rr_cpu\"",
    ".size __param_str_debug_force_rr_cpu,29",
    ".p2align 5",
    ".type __param_str_cache_shard_size,@object",
    "__param_str_cache_shard_size:", ".asciz \"workqueue.cache_shard_size\"",
    ".size __param_str_cache_shard_size,27",
    ".p2align 5",
    ".type __param_str_power_efficient,@object",
    "__param_str_power_efficient:", ".asciz \"workqueue.power_efficient\"",
    ".size __param_str_power_efficient,26",
    ".p2align 5",
    ".type __param_str_cpu_intensive_thresh_us,@object",
    "__param_str_cpu_intensive_thresh_us:", ".asciz \"workqueue.cpu_intensive_thresh_us\"",
    ".size __param_str_cpu_intensive_thresh_us,34",
    ".p2align 5",
    ".type wq_affn_names,@object",
    "wq_affn_names:",
    ".quad .Lwq_affn_str_default",
    ".quad .Lwq_affn_str_cpu",
    ".quad .Lwq_affn_str_smt",
    ".quad .Lwq_affn_str_cache",
    ".quad .Lwq_affn_str_cache_shard",
    ".quad .Lwq_affn_str_numa",
    ".quad .Lwq_affn_str_system",
    ".size wq_affn_names,56",
    ".popsection",
);

unsafe extern "C" {
    #[link_name = "__func__.1"]
    pub(crate) static FUNC_DESTROY_WORKQUEUE: [c_char; 18];
    #[link_name = "__func__.3"]
    pub(crate) static FUNC_DRAIN_WORKQUEUE: [c_char; 16];
    #[link_name = "wq_affn_names"]
    pub(crate) static mut WQ_AFFN_NAMES: [*const c_char; 7];
}

core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_system_wq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_wq",
    "__export_symbol_system_percpu_wq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_percpu_wq",
    "__export_symbol_system_highpri_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_highpri_wq",
    "__export_symbol_system_long_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_long_wq",
    "__export_symbol_system_unbound_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_unbound_wq",
    "__export_symbol_system_dfl_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_dfl_wq",
    "__export_symbol_system_freezable_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_freezable_wq",
    "__export_symbol_system_power_efficient_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_power_efficient_wq",
    "__export_symbol_system_freezable_power_efficient_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_freezable_power_efficient_wq",
    "__export_symbol_system_bh_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_bh_wq",
    "__export_symbol_system_bh_highpri_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_bh_highpri_wq",
    "__export_symbol_system_dfl_long_wq:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad system_dfl_long_wq",
    "__export_symbol_queue_work_on:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad queue_work_on",
    "__export_symbol_queue_work_node:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad queue_work_node",
    "__export_symbol_delayed_work_timer_fn:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad delayed_work_timer_fn",
    "__export_symbol_queue_delayed_work_on:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad queue_delayed_work_on",
    "__export_symbol_mod_delayed_work_on:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mod_delayed_work_on",
    "__export_symbol_queue_rcu_work:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad queue_rcu_work",
    "__export_symbol___flush_workqueue:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __flush_workqueue",
    "__export_symbol_drain_workqueue:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad drain_workqueue",
    "__export_symbol_flush_work:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad flush_work",
    "__export_symbol_flush_delayed_work:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad flush_delayed_work",
    "__export_symbol_flush_rcu_work:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad flush_rcu_work",
    "__export_symbol_cancel_work:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cancel_work",
    "__export_symbol_cancel_work_sync:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cancel_work_sync",
    "__export_symbol_cancel_delayed_work:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cancel_delayed_work",
    "__export_symbol_cancel_delayed_work_sync:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cancel_delayed_work_sync",
    "__export_symbol_disable_work:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad disable_work",
    "__export_symbol_disable_work_sync:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad disable_work_sync",
    "__export_symbol_enable_work:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad enable_work",
    "__export_symbol_disable_delayed_work:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad disable_delayed_work",
    "__export_symbol_disable_delayed_work_sync:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad disable_delayed_work_sync",
    "__export_symbol_enable_delayed_work:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad enable_delayed_work",
    "__export_symbol_execute_in_process_context:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad execute_in_process_context",
    "__export_symbol_alloc_workqueue_noprof:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alloc_workqueue_noprof",
    "__export_symbol_devm_alloc_workqueue_noprof:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad devm_alloc_workqueue_noprof",
    "__export_symbol_destroy_workqueue:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad destroy_workqueue",
    "__export_symbol_workqueue_set_max_active:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad workqueue_set_max_active",
    "__export_symbol_current_work:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad current_work",
    "__export_symbol_current_is_workqueue_mem_reclaim:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad current_is_workqueue_mem_reclaim",
    "__export_symbol_workqueue_congested:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad workqueue_congested",
    "__export_symbol_work_busy:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad work_busy",
    "__export_symbol_set_worker_desc:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad set_worker_desc",
    "__export_symbol_work_on_cpu_key:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad work_on_cpu_key",
    "__export_symbol___warn_flushing_systemwide_wq:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __warn_flushing_systemwide_wq",
    ".previous",
);

// EXPORT_SYMBOL() also emits an __ADDRESSABLE() pointer for every export.
// GCC lays those static pointers out in reverse export order in the
// discardable addressable section.  They have no final-image bytes, but they
// are part of the relocatable object's export/LTO interface and are trivially
// representable exactly.
core::arch::global_asm!(
    ".section .discard.addressable,\"aw\"",
    ".balign 8",
    ".quad __warn_flushing_systemwide_wq",
    ".quad work_on_cpu_key",
    ".quad set_worker_desc",
    ".quad work_busy",
    ".quad workqueue_congested",
    ".quad current_is_workqueue_mem_reclaim",
    ".quad current_work",
    ".quad workqueue_set_max_active",
    ".quad destroy_workqueue",
    ".quad devm_alloc_workqueue_noprof",
    ".quad alloc_workqueue_noprof",
    ".quad execute_in_process_context",
    ".quad enable_delayed_work",
    ".quad disable_delayed_work_sync",
    ".quad disable_delayed_work",
    ".quad enable_work",
    ".quad disable_work_sync",
    ".quad disable_work",
    ".quad cancel_delayed_work_sync",
    ".quad cancel_delayed_work",
    ".quad cancel_work_sync",
    ".quad cancel_work",
    ".quad flush_rcu_work",
    ".quad flush_delayed_work",
    ".quad flush_work",
    ".quad drain_workqueue",
    ".quad __flush_workqueue",
    ".quad queue_rcu_work",
    ".quad mod_delayed_work_on",
    ".quad queue_delayed_work_on",
    ".quad delayed_work_timer_fn",
    ".quad queue_work_node",
    ".quad queue_work_on",
    ".quad system_dfl_long_wq",
    ".quad system_bh_highpri_wq",
    ".quad system_bh_wq",
    ".quad system_freezable_power_efficient_wq",
    ".quad system_power_efficient_wq",
    ".quad system_freezable_wq",
    ".quad system_dfl_wq",
    ".quad system_unbound_wq",
    ".quad system_long_wq",
    ".quad system_highpri_wq",
    ".quad system_percpu_wq",
    ".quad system_wq",
    ".previous",
);


// ---- External execution-environment interface -----------------------------

unsafe extern "C" {
    pub(crate) static jiffies: c_ulong;
    pub(crate) static __per_cpu_offset: [c_ulong; 0];
    pub(crate) static __cpu_possible_mask: bindings::cpumask;
    pub(crate) static __cpu_online_mask: bindings::cpumask;
    pub(crate) static __cpu_active_mask: bindings::cpumask;
    pub(crate) static nr_cpu_ids: c_uint;
    pub(crate) static cpu_bit_bitmap: [[c_ulong; 1]; 65];
    pub(crate) static cpu_sibling_map: [bindings::cpumask; 1];
    pub(crate) static loops_per_jiffy: c_ulong;

    pub(crate) fn housekeeping_cpumask(type_: c_int) -> *const bindings::cpumask;
    pub(crate) fn housekeeping_any_cpu(type_: c_int) -> c_int;
    pub(crate) fn housekeeping_enabled(type_: c_int) -> bool;
    pub(crate) fn housekeeping_test_cpu(cpu: c_int, type_: c_int) -> bool;
    pub(crate) fn _find_first_and_bit(addr1: *const c_ulong, addr2: *const c_ulong, size: c_ulong) -> c_ulong;
    pub(crate) fn __list_add_valid_or_report(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) -> bool;
    pub(crate) fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

// ---- Small machine/control primitives -------------------------------------

#[inline(always)]
pub(crate) fn jiffies_read() -> c_ulong {
    // SAFETY: `jiffies` is the kernel's volatile tick storage; this is the
    // single-copy read used by upstream.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(jiffies)) }
}

#[inline(always)]
pub(crate) fn nr_cpu_ids_read() -> c_uint {
    // SAFETY: `nr_cpu_ids` is stable initialized CPU topology storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) }
}

#[inline(always)]
pub(crate) fn raw_smp_processor_id_exact() -> c_int {
    let cpu: c_int;
    // SAFETY: kernel per-CPU `%gs` composition, exactly like the C oracle.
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
pub(crate) fn smp_processor_id_exact() -> c_int {
    raw_smp_processor_id_exact()
}

#[inline(always)]
pub(crate) fn this_cpu_off_read() -> c_ulong {
    let off: c_ulong;
    // SAFETY: kernel per-CPU `%gs` composition, exactly like the C oracle.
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
pub(crate) fn current_exact() -> *mut bindings::task_struct {
    let current: *mut bindings::task_struct;
    // SAFETY: kernel per-CPU current-task composition, exactly like upstream.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) current,
            options(att_syntax, nostack, readonly),
        );
    }
    current
}

#[inline(always)]
pub(crate) fn preempt_count_qword() -> c_ulong {
    let count: c_ulong;
    // SAFETY: current CPU preempt-count storage is always present in kernel context.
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
pub(crate) fn preempt_count_exact() -> c_int {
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
pub(crate) fn in_interrupt() -> bool {
    ((preempt_count_qword() & !PREEMPT_NEED_RESCHED) & (NMI_MASK | HARDIRQ_MASK | SOFTIRQ_MASK)) != 0
}

#[inline(always)]
pub(crate) fn in_task() -> bool {
    ((preempt_count_qword() & !PREEMPT_NEED_RESCHED) & (NMI_MASK | HARDIRQ_MASK | SOFTIRQ_OFFSET)) == 0
}

#[inline(always)]
pub(crate) fn cpu_relax_exact() {
    // SAFETY: pause is always valid; upstream uses the same relaxation edge.
    unsafe {
        core::arch::asm!("pause", options(att_syntax, nostack));
    }
}

#[inline(always)]
pub(crate) unsafe fn local_irq_save_exact() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: pushf/pop flags followed by cli is the x86 local_irq_save composition.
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
pub(crate) unsafe fn local_irq_restore_exact(flags: c_ulong) {
    // SAFETY: restore only re-enables interrupts when IF was set in the saved sample.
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
pub(crate) unsafe fn local_irq_disable_exact() {
    // SAFETY: cli is the architectural local IRQ disable primitive.
    unsafe {
        core::arch::asm!("cli", options(att_syntax, nostack));
    }
}

#[inline(always)]
pub(crate) unsafe fn local_irq_enable_exact() {
    // SAFETY: sti is the architectural local IRQ enable primitive.
    unsafe {
        core::arch::asm!("sti", options(att_syntax, nostack));
    }
}

#[inline(always)]
pub(crate) fn compiler_barrier() {
    // SAFETY: empty volatile asm is a compiler-only memory barrier with no machine instructions.
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

#[inline(always)]
pub(crate) fn smp_wmb_exact() {
    compiler_barrier();
}

#[inline(always)]
pub(crate) fn smp_mb_exact() {
    // SAFETY: exact x86 SMP full fence used by the C oracle.
    unsafe {
        core::arch::asm!(
            "lock addl $0,-4(%rsp)",
            options(att_syntax),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn preempt_disable_exact() {
    // SAFETY: current CPU-local preempt count increment; deliberately non-LOCKed.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn preempt_enable_exact() {
    let zero: u8;
    // SAFETY: current CPU-local preempt count decrement; call the scheduler
    // thunk only on the decrement-to-zero edge, matching upstream.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "sete {zero}",
            zero = out(reg_byte) zero,
            options(att_syntax, nostack),
        );
    }
    if zero != 0 {
        // SAFETY: upstream preemption-edge ABI.
        unsafe {
            bindings::preempt_schedule_thunk();
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn cond_resched_exact() {
    // The active configuration has CONFIG_PREEMPTION=y without
    // CONFIG_PREEMPT_DYNAMIC, so upstream _cond_resched() is the compile-time
    // constant zero.  CONFIG_DEBUG_ATOMIC_SLEEP is absent and might_resched()
    // is also empty without CONFIG_PREEMPT_DYNAMIC, leaving no runtime surface
    // for cond_resched() in this object.
}

#[inline(never)]
#[export_name = "__rcu_read_lock"]
pub(crate) unsafe extern "C" fn rcu_read_lock_exact() {
    // SAFETY: non-PREEMPT_RCU `rcu_read_lock()` is exactly preempt_disable().
    unsafe {
        preempt_disable_exact();
    }
}

#[inline(never)]
#[export_name = "__rcu_read_unlock"]
pub(crate) unsafe extern "C" fn rcu_read_unlock_exact() {
    // SAFETY: non-PREEMPT_RCU `rcu_read_unlock()` is exactly preempt_enable().
    unsafe {
        preempt_enable_exact();
    }
}

#[inline(always)]
pub(crate) unsafe fn rcu_read_lock() {
    // SAFETY: exact helper preserves both semantics and oracle local-symbol composition.
    unsafe {
        rcu_read_lock_exact();
    }
}

#[inline(always)]
pub(crate) unsafe fn rcu_read_unlock() {
    // SAFETY: exact helper preserves both semantics and oracle local-symbol composition.
    unsafe {
        rcu_read_unlock_exact();
    }
}

// ---- Atomic, bit, and single-copy primitives -------------------------------

#[inline(always)]
pub(crate) unsafe fn read_once<T: Copy>(p: *const T) -> T {
    // SAFETY: caller guarantees valid suitably aligned scalar storage.
    unsafe { core::ptr::read_volatile(p) }
}

#[inline(always)]
pub(crate) unsafe fn write_once<T: Copy>(p: *mut T, v: T) {
    // SAFETY: caller guarantees valid suitably aligned scalar storage.
    unsafe {
        core::ptr::write_volatile(p, v);
    }
}

#[inline(always)]
pub(crate) unsafe fn data_race_write<T: Copy>(p: *mut T, v: T) {
    // SAFETY: this is intentionally upstream's racy plain scalar write.
    unsafe {
        *p = v;
    }
}

#[inline(always)]
pub(crate) unsafe fn atomic_read_exact(p: *const bindings::atomic_t) -> c_int {
    // SAFETY: valid atomic word by caller contract; volatile single-copy read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).counter)) }
}

#[inline(always)]
pub(crate) unsafe fn atomic_set_exact(p: *mut bindings::atomic_t, v: c_int) {
    // SAFETY: valid atomic word by caller contract; volatile single-copy write.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).counter), v);
    }
}

#[inline(always)]
pub(crate) unsafe fn atomic_inc_exact(p: *mut bindings::atomic_t) {
    // SAFETY: x86 atomic increment is the LOCKed architectural RMW.
    unsafe {
        core::arch::asm!(
            "lock incl ({p})",
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn atomic_dec_return_exact(p: *mut bindings::atomic_t) -> c_int {
    let mut ret: c_int = -1;
    // SAFETY: x86 LOCK xadd composition returns the post-decrement value.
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
pub(crate) unsafe fn atomic_dec_and_test_exact(p: *mut bindings::atomic_t) -> bool {
    let zero: u8;
    // SAFETY: x86 LOCK decrement with ZF capture is the upstream composition.
    unsafe {
        core::arch::asm!(
            "lock decl ({p})",
            "sete {zero}",
            p = in(reg) p,
            zero = out(reg_byte) zero,
            options(att_syntax, nostack),
        );
    }
    zero != 0
}

#[inline(always)]
pub(crate) unsafe fn atomic_try_cmpxchg_relaxed_exact(
    p: *mut bindings::atomic_t,
    old: *mut c_int,
    new: c_int,
) -> bool {
    let expected = *old;
    let observed: c_int;
    // SAFETY: x86 LOCK cmpxchg is the architectural atomic compare exchange;
    // relaxed ordering imposes no additional compiler fence.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({p})",
            inout("eax") expected => observed,
            new = in(reg) new,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    *old = observed;
    observed == expected
}

#[inline(always)]
pub(crate) unsafe fn atomic_long_read_exact(p: *const bindings::atomic_long_t) -> c_ulong {
    // SAFETY: valid atomic word by caller contract; volatile single-copy read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).counter)) as c_ulong }
}

#[inline(always)]
pub(crate) unsafe fn atomic_long_set_exact(p: *mut bindings::atomic_long_t, v: c_ulong) {
    // SAFETY: valid atomic word by caller contract; volatile single-copy write.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).counter), v as i64);
    }
}

#[inline(always)]
pub(crate) unsafe fn bit_test_and_set_locked(nr: u32, addr: *mut c_ulong) -> bool {
    let carry: u8;
    // SAFETY: exact x86 LOCKed test-and-set-bit composition.
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            "setc {carry}",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            carry = out(reg_byte) carry,
            options(att_syntax, nostack),
        );
    }
    carry != 0
}

#[inline(always)]
pub(crate) unsafe fn bit_test(nr: u32, addr: *const c_ulong) -> bool {
    let carry: u8;
    // SAFETY: exact x86 bt test composition; caller supplies valid bitmap storage.
    unsafe {
        core::arch::asm!(
            "btq {nr}, ({addr})",
            "setc {carry}",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            carry = out(reg_byte) carry,
            options(att_syntax, nostack, readonly),
        );
    }
    carry != 0
}

#[inline(always)]
pub(crate) unsafe fn bit_set_nonatomic(nr: u32, addr: *mut c_ulong) {
    // SAFETY: upstream non-LOCKed bit set; synchronization is caller supplied.
    unsafe {
        core::arch::asm!(
            "btsq {nr}, ({addr})",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn bit_clear_nonatomic(nr: u32, addr: *mut c_ulong) {
    // SAFETY: upstream non-LOCKed bit clear; synchronization is caller supplied.
    unsafe {
        core::arch::asm!(
            "btrq {nr}, ({addr})",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn bit_set_locked(nr: u32, addr: *mut c_ulong) {
    // SAFETY: x86 LOCKed set_bit composition.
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
    // SAFETY: x86 LOCKed clear_bit composition.
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            nr = in(reg) nr as c_ulong,
            addr = in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

// ---- Unchecked C-style array access ------------------------------------------
// C indexing carries no bounds metadata.  Every index in this translation is
// either a compile-time lane/color or an upstream-validated cpu/node/bit index;
// use raw indexed loads and stores so the Rust object does not grow panic
// machinery that the C object does not have.

#[inline(always)]
pub(crate) unsafe fn array_read_exact<T>(base: *const T, idx: usize) -> T {
    // SAFETY: caller upholds the upstream C indexing contract for the array.
    unsafe { base.add(idx).read() }
}

#[inline(always)]
pub(crate) unsafe fn array_write_exact<T>(base: *mut T, idx: usize, value: T) {
    // SAFETY: caller upholds the upstream C indexing contract for the array.
    unsafe { base.add(idx).write(value) }
}

#[inline(always)]
pub(crate) unsafe fn array_ptr_exact<T>(base: *mut T, idx: usize) -> *mut T {
    // SAFETY: caller upholds the upstream C indexing contract for the array.
    unsafe { base.add(idx) }
}

// ---- Work data composition ---------------------------------------------------

#[inline(always)]
pub(crate) unsafe fn work_data_bits(work: *mut bindings::work_struct) -> *mut c_ulong {
    core::ptr::addr_of_mut!((*work).data).cast::<c_ulong>()
}

#[inline(always)]
pub(crate) unsafe fn work_pending(work: *mut bindings::work_struct) -> bool {
    // SAFETY: valid work data word by upstream caller contract.
    unsafe { bit_test(WORK_STRUCT_PENDING_BIT, work_data_bits(work)) }
}

#[inline(always)]
pub(crate) unsafe fn work_static(_work: *mut bindings::work_struct) -> c_ulong {
    WORK_STRUCT_STATIC
}

#[inline(never)]
#[export_name = "set_work_data"]
pub(crate) unsafe extern "C" fn set_work_data_exact(work: *mut bindings::work_struct, data: c_ulong) {
    // SAFETY: caller owns the work item's PENDING state exactly as upstream.
    unsafe {
        atomic_long_set_exact(core::ptr::addr_of_mut!((*work).data), data | work_static(work));
    }
}

#[inline(always)]
pub(crate) unsafe fn set_work_data(work: *mut bindings::work_struct, data: c_ulong) {
    // SAFETY: exact helper call contract.
    unsafe {
        set_work_data_exact(work, data);
    }
}

#[inline(always)]
pub(crate) unsafe fn set_work_pwq(
    work: *mut bindings::work_struct,
    pwq: *mut PoolWorkqueue,
    flags: c_ulong,
) {
    // SAFETY: caller owns PENDING and supplies a live aligned pwq.
    unsafe {
        set_work_data(work, pwq as c_ulong | WORK_STRUCT_PENDING | WORK_STRUCT_PWQ | flags);
    }
}

#[inline(always)]
pub(crate) unsafe fn set_work_pool_and_keep_pending(
    work: *mut bindings::work_struct,
    pool_id: c_int,
    flags: c_ulong,
) {
    // SAFETY: caller owns PENDING and supplies a valid pool id encoding.
    unsafe {
        set_work_data(
            work,
            ((pool_id as c_ulong) << WORK_OFFQ_POOL_SHIFT) | WORK_STRUCT_PENDING | flags,
        );
    }
}

#[inline(never)]
#[export_name = "set_work_pool_and_clear_pending"]
pub(crate) unsafe extern "C" fn set_work_pool_and_clear_pending_exact(
    work: *mut bindings::work_struct,
    pool_id: c_int,
    flags: c_ulong,
) {
    smp_wmb_exact();
    // SAFETY: caller owns PENDING and supplies a valid pool id encoding.
    unsafe {
        set_work_data(work, ((pool_id as c_ulong) << WORK_OFFQ_POOL_SHIFT) | flags);
    }
    smp_mb_exact();
}

#[inline(always)]
pub(crate) unsafe fn set_work_pool_and_clear_pending(
    work: *mut bindings::work_struct,
    pool_id: c_int,
    flags: c_ulong,
) {
    // SAFETY: exact helper call contract.
    unsafe {
        set_work_pool_and_clear_pending_exact(work, pool_id, flags);
    }
}

#[inline(always)]
pub(crate) fn work_struct_pwq(data: c_ulong) -> *mut PoolWorkqueue {
    (data & WORK_STRUCT_PWQ_MASK) as *mut PoolWorkqueue
}

#[inline(never)]
#[export_name = "get_work_pwq"]
pub(crate) unsafe extern "C" fn get_work_pwq_exact(work: *mut bindings::work_struct) -> *mut PoolWorkqueue {
    // SAFETY: valid work data word by caller contract.
    let data = unsafe { atomic_long_read_exact(core::ptr::addr_of!((*work).data)) };
    if data & WORK_STRUCT_PWQ != 0 {
        work_struct_pwq(data)
    } else {
        core::ptr::null_mut()
    }
}

#[inline(always)]
pub(crate) unsafe fn get_work_pwq(work: *mut bindings::work_struct) -> *mut PoolWorkqueue {
    // SAFETY: exact helper call contract.
    unsafe { get_work_pwq_exact(work) }
}

#[inline(always)]
pub(crate) fn work_color_to_flags(color: c_int) -> c_uint {
    (color as c_uint) << WORK_STRUCT_COLOR_SHIFT
}

#[inline(always)]
pub(crate) fn get_work_color(data: c_ulong) -> c_int {
    ((data >> WORK_STRUCT_COLOR_SHIFT) & ((1 << WORK_STRUCT_COLOR_BITS) - 1)) as c_int
}

#[inline(always)]
pub(crate) fn work_next_color(color: c_int) -> c_int {
    color.wrapping_add(1) % WORK_NR_COLORS as c_int
}

#[inline(always)]
pub(crate) unsafe fn pool_offq_flags(pool: *mut WorkerPool) -> c_ulong {
    // SAFETY: valid pool storage by caller contract.
    if unsafe { (*pool).flags } & POOL_BH != 0 {
        WORK_OFFQ_BH
    } else {
        0
    }
}

#[inline(always)]
pub(crate) fn shift_and_mask(v: c_ulong, shift: u32, bits: u32) -> u32 {
    ((v >> shift) & ((1usize << bits) - 1)) as u32
}

#[inline(always)]
pub(crate) fn work_offqd_unpack(offqd: *mut WorkOffqData, data: c_ulong) {
    // SAFETY: offqd is valid stack storage at every upstream call site.
    unsafe {
        (*offqd).pool_id = shift_and_mask(data, WORK_OFFQ_POOL_SHIFT, WORK_OFFQ_POOL_BITS);
        (*offqd).disable = shift_and_mask(data, WORK_OFFQ_DISABLE_SHIFT, WORK_OFFQ_DISABLE_BITS);
        (*offqd).flags = (data & WORK_OFFQ_FLAG_MASK) as u32;
    }
}

#[inline(always)]
pub(crate) fn work_offqd_pack_flags(offqd: *const WorkOffqData) -> c_ulong {
    // SAFETY: plain field reads from valid caller storage.
    unsafe { (((*offqd).disable as c_ulong) << WORK_OFFQ_DISABLE_SHIFT) | (*offqd).flags as c_ulong }
}

// ---- List and hlist composition ---------------------------------------------

#[inline(always)]
pub(crate) unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: valid list storage by caller contract; WRITE_ONCE composition.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    // SAFETY: valid list storage by caller contract; READ_ONCE(next).
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

#[inline(always)]
pub(crate) unsafe fn __list_add_exact(
    new: *mut bindings::list_head,
    prev: *mut bindings::list_head,
    next: *mut bindings::list_head,
) {
    // SAFETY: valid linked-list cells under caller synchronization.  DEBUG_LIST
    // keeps the exact out-of-line validation dependency.
    unsafe {
        if !__list_add_valid_or_report(new, prev, next) {
            return;
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = prev;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
    }
}

#[inline(never)]
#[export_name = "list_add_tail"]
pub(crate) unsafe extern "C" fn list_add_tail_exact(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: valid list storage by upstream caller contract.
    unsafe {
        __list_add_exact(new, (*head).prev, head);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: exact helper call contract.
    unsafe {
        list_add_tail_exact(new, head);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: valid list storage by upstream caller contract.
    unsafe {
        __list_add_exact(new, head, (*head).next);
    }
}

#[inline(never)]
#[export_name = "__list_del_entry"]
pub(crate) unsafe extern "C" fn list_del_entry_exact(entry: *mut bindings::list_head) {
    // SAFETY: valid linked-list cell under caller synchronization.  DEBUG_LIST
    // keeps the exact out-of-line validation dependency.
    unsafe {
        if !__list_del_entry_valid_or_report(entry) {
            return;
        }
        let prev = (*entry).prev;
        let next = (*entry).next;
        (*next).prev = prev;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
    }
}

#[inline(never)]
#[export_name = "list_del_init"]
pub(crate) unsafe extern "C" fn list_del_init_exact(entry: *mut bindings::list_head) {
    // SAFETY: valid entry by upstream caller contract.
    unsafe {
        list_del_entry_exact(entry);
        init_list_head(entry);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_del_init(entry: *mut bindings::list_head) {
    // SAFETY: exact helper call contract.
    unsafe {
        list_del_init_exact(entry);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_del(entry: *mut bindings::list_head) {
    // SAFETY: valid linked entry by upstream caller contract.
    unsafe {
        list_del_entry_exact(entry);
        (*entry).next = LIST_POISON1_VALUE as *mut bindings::list_head;
        (*entry).prev = LIST_POISON2_VALUE as *mut bindings::list_head;
    }
}

#[inline(always)]
pub(crate) unsafe fn list_move(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: valid linked entry/head under caller synchronization.
    unsafe {
        list_del_entry_exact(list);
        list_add(list, head);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_move_tail(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: valid linked entry/head under caller synchronization.
    unsafe {
        list_del_entry_exact(list);
        list_add_tail(list, head);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_splice_tail_init(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: valid list heads under caller synchronization.
    unsafe {
        if list_empty(list) {
            return;
        }
        let first = (*list).next;
        let last = (*list).prev;
        let prev = (*head).prev;
        (*first).prev = prev;
        (*prev).next = first;
        (*last).next = head;
        (*head).prev = last;
        init_list_head(list);
    }
}

#[inline(never)]
#[export_name = "list_add_tail_rcu"]
pub(crate) unsafe extern "C" fn list_add_tail_rcu_exact(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: valid RCU list cells under caller write-side synchronization.
    unsafe {
        let prev = (*head).prev;
        if !__list_add_valid_or_report(new, prev, head) {
            return;
        }
        (*new).next = head;
        (*new).prev = prev;
        compiler_barrier();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
        (*head).prev = new;
    }
}

#[inline(always)]
pub(crate) unsafe fn list_add_tail_rcu(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: exact helper call contract.
    unsafe {
        list_add_tail_rcu_exact(new, head);
    }
}

#[inline(always)]
pub(crate) unsafe fn list_del_rcu(entry: *mut bindings::list_head) {
    // SAFETY: valid linked RCU entry under caller write-side synchronization.
    unsafe {
        list_del_entry_exact(entry);
        (*entry).prev = LIST_POISON2_VALUE as *mut bindings::list_head;
    }
}

#[inline(always)]
pub(crate) unsafe fn init_hlist_node(node: *mut bindings::hlist_node) {
    // SAFETY: valid node storage by caller contract.
    unsafe {
        (*node).next = core::ptr::null_mut();
        (*node).pprev = core::ptr::null_mut();
    }
}

#[inline(always)]
pub(crate) unsafe fn hlist_unhashed(node: *const bindings::hlist_node) -> bool {
    // SAFETY: valid node storage by caller contract.
    unsafe { (*node).pprev.is_null() }
}

#[inline(always)]
pub(crate) unsafe fn hlist_unhashed_lockless(node: *const bindings::hlist_node) -> bool {
    // SAFETY: valid node storage; volatile READ_ONCE(pprev).
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*node).pprev)).is_null() }
}

#[inline(always)]
pub(crate) unsafe fn hlist_empty(head: *const bindings::hlist_head) -> bool {
    // SAFETY: valid head storage; volatile READ_ONCE(first).
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).first)).is_null() }
}

#[inline(always)]
pub(crate) unsafe fn __hlist_del(node: *mut bindings::hlist_node) {
    // SAFETY: linked hlist node under caller synchronization.
    unsafe {
        let next = (*node).next;
        let pprev = (*node).pprev;
        core::ptr::write_volatile(pprev, next);
        if !next.is_null() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).pprev), pprev);
        }
    }
}

#[inline(never)]
#[export_name = "hlist_del_init"]
pub(crate) unsafe extern "C" fn hlist_del_init_exact(node: *mut bindings::hlist_node) {
    // SAFETY: valid hlist node by upstream caller contract.
    unsafe {
        if !hlist_unhashed(node) {
            __hlist_del(node);
            init_hlist_node(node);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn hlist_del_init(node: *mut bindings::hlist_node) {
    // SAFETY: exact helper call contract.
    unsafe {
        hlist_del_init_exact(node);
    }
}

#[inline(always)]
pub(crate) unsafe fn hlist_del(node: *mut bindings::hlist_node) {
    // SAFETY: valid linked hlist node under caller synchronization.
    unsafe {
        __hlist_del(node);
        (*node).next = LIST_POISON1_VALUE as *mut bindings::hlist_node;
        (*node).pprev = LIST_POISON2_VALUE as *mut *mut bindings::hlist_node;
    }
}

#[inline(always)]
pub(crate) unsafe fn hlist_add_head(node: *mut bindings::hlist_node, head: *mut bindings::hlist_head) {
    // SAFETY: valid unlinked node/head under caller synchronization.
    unsafe {
        let first = (*head).first;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*node).next), first);
        if !first.is_null() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*first).pprev), core::ptr::addr_of_mut!((*node).next));
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).first), node);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*node).pprev),
            core::ptr::addr_of_mut!((*head).first),
        );
    }
}

#[inline(always)]
pub(crate) fn hash64_exact(val: u64, bits: u32) -> u32 {
    (val.wrapping_mul(GOLDEN_RATIO_64) >> (64 - bits)) as u32
}

#[inline(always)]
pub(crate) fn hash_long_exact(val: c_ulong, bits: u32) -> u32 {
    hash64_exact(val as u64, bits)
}

#[inline(always)]
fn rol32(v: u32, n: u32) -> u32 {
    v.rotate_left(n)
}

#[inline(never)]
#[export_name = "__jhash_nwords.constprop.0"]
pub(crate) unsafe extern "C" fn jhash_nwords_constprop(mut a: u32, mut b: u32, mut c: u32, initval: u32) -> u32 {
    a = a.wrapping_add(initval);
    b = b.wrapping_add(initval);
    c = c.wrapping_add(initval);

    c ^= b;
    c = c.wrapping_sub(rol32(b, 14));
    a ^= c;
    a = a.wrapping_sub(rol32(c, 11));
    b ^= a;
    b = b.wrapping_sub(rol32(a, 25));
    c ^= b;
    c = c.wrapping_sub(rol32(b, 16));
    a ^= c;
    a = a.wrapping_sub(rol32(c, 4));
    b ^= a;
    b = b.wrapping_sub(rol32(a, 14));
    c ^= b;
    c = c.wrapping_sub(rol32(b, 24));
    c
}

#[inline(always)]
pub(crate) fn jhash_1word_exact(a: u32, initval: u32) -> u32 {
    // SAFETY: pure arithmetic helper call with no memory preconditions.
    unsafe { jhash_nwords_constprop(a, 0, 0, initval.wrapping_add(JHASH_INITVAL).wrapping_add(1 << 2)) }
}

#[inline(never)]
#[export_name = "jhash"]
pub(crate) unsafe extern "C" fn jhash_exact(key: *const c_void, mut length: u32, initval: u32) -> u32 {
    let mut k = key.cast::<u8>();
    let mut a = JHASH_INITVAL.wrapping_add(length).wrapping_add(initval);
    let mut b = a;
    let mut c = a;

    while length > 12 {
        // SAFETY: upstream jhash callers pass at least length readable bytes.
        unsafe {
            a = a.wrapping_add(core::ptr::read_unaligned(k as *const u32));
            b = b.wrapping_add(core::ptr::read_unaligned(k.add(4) as *const u32));
            c = c.wrapping_add(core::ptr::read_unaligned(k.add(8) as *const u32));
        }
        a = a.wrapping_sub(c);
        a ^= rol32(c, 4);
        c = c.wrapping_add(b);
        b = b.wrapping_sub(a);
        b ^= rol32(a, 6);
        a = a.wrapping_add(c);
        c = c.wrapping_sub(b);
        c ^= rol32(b, 8);
        b = b.wrapping_add(a);
        a = a.wrapping_sub(c);
        a ^= rol32(c, 16);
        c = c.wrapping_add(b);
        b = b.wrapping_sub(a);
        b ^= rol32(a, 19);
        a = a.wrapping_add(c);
        c = c.wrapping_sub(b);
        c ^= rol32(b, 4);
        b = b.wrapping_add(a);
        length = length.wrapping_sub(12);
        k = k.wrapping_add(12);
    }

    // SAFETY: upstream jhash callers pass at least length readable bytes.
    unsafe {
        match length {
            12 => {
                c = c.wrapping_add((*k.add(11) as u32) << 24);
                c = c.wrapping_add((*k.add(10) as u32) << 16);
                c = c.wrapping_add((*k.add(9) as u32) << 8);
                c = c.wrapping_add(*k.add(8) as u32);
                b = b.wrapping_add((*k.add(7) as u32) << 24);
                b = b.wrapping_add((*k.add(6) as u32) << 16);
                b = b.wrapping_add((*k.add(5) as u32) << 8);
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            11 => {
                c = c.wrapping_add((*k.add(10) as u32) << 16);
                c = c.wrapping_add((*k.add(9) as u32) << 8);
                c = c.wrapping_add(*k.add(8) as u32);
                b = b.wrapping_add((*k.add(7) as u32) << 24);
                b = b.wrapping_add((*k.add(6) as u32) << 16);
                b = b.wrapping_add((*k.add(5) as u32) << 8);
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            10 => {
                c = c.wrapping_add((*k.add(9) as u32) << 8);
                c = c.wrapping_add(*k.add(8) as u32);
                b = b.wrapping_add((*k.add(7) as u32) << 24);
                b = b.wrapping_add((*k.add(6) as u32) << 16);
                b = b.wrapping_add((*k.add(5) as u32) << 8);
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            9 => {
                c = c.wrapping_add(*k.add(8) as u32);
                b = b.wrapping_add((*k.add(7) as u32) << 24);
                b = b.wrapping_add((*k.add(6) as u32) << 16);
                b = b.wrapping_add((*k.add(5) as u32) << 8);
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            8 => {
                b = b.wrapping_add((*k.add(7) as u32) << 24);
                b = b.wrapping_add((*k.add(6) as u32) << 16);
                b = b.wrapping_add((*k.add(5) as u32) << 8);
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            7 => {
                b = b.wrapping_add((*k.add(6) as u32) << 16);
                b = b.wrapping_add((*k.add(5) as u32) << 8);
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            6 => {
                b = b.wrapping_add((*k.add(5) as u32) << 8);
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            5 => {
                b = b.wrapping_add(*k.add(4) as u32);
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            4 => {
                a = a.wrapping_add((*k.add(3) as u32) << 24);
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            3 => {
                a = a.wrapping_add((*k.add(2) as u32) << 16);
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            2 => {
                a = a.wrapping_add((*k.add(1) as u32) << 8);
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            1 => {
                a = a.wrapping_add(*k as u32);
                c = jhash_nwords_constprop(a, b, c, 0);
            }
            _ => {}
        }
    }
    c
}

// ---- cpumask composition -----------------------------------------------------

#[inline(always)]
pub(crate) fn cpu_possible_mask_ptr() -> *const bindings::cpumask {
    core::ptr::addr_of!(__cpu_possible_mask)
}

#[inline(always)]
pub(crate) fn cpu_online_mask_ptr() -> *const bindings::cpumask {
    core::ptr::addr_of!(__cpu_online_mask)
}

#[inline(always)]
pub(crate) fn cpu_active_mask_ptr() -> *const bindings::cpumask {
    core::ptr::addr_of!(__cpu_active_mask)
}

#[inline(always)]
pub(crate) unsafe fn cpumask_word(mask: *const bindings::cpumask) -> c_ulong {
    // SAFETY: NR_CPUS=2 fits in the first cpumask word.  Upstream bitmap
    // helpers use ordinary rather than volatile accesses for these masks.
    unsafe { core::ptr::read(core::ptr::addr_of!((*mask).bits).cast::<c_ulong>()) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_word_mut(mask: *mut bindings::cpumask) -> *mut c_ulong {
    core::ptr::addr_of_mut!((*mask).bits).cast::<c_ulong>()
}

#[inline(always)]
pub(crate) unsafe fn cpumask_copy_exact(dst: *mut bindings::cpumask, src: *const bindings::cpumask) {
    // SAFETY: single-word active cpumask representation.
    unsafe {
        let v = cpumask_word(src);
        core::ptr::write(cpumask_word_mut(dst), v);
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_clear_exact(mask: *mut bindings::cpumask) {
    // SAFETY: valid mask storage.
    unsafe {
        core::ptr::write(cpumask_word_mut(mask), 0);
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_set_cpu_exact(cpu: c_uint, mask: *mut bindings::cpumask) {
    // SAFETY: active cpumask updates use the atomic bit operation just like upstream.
    unsafe {
        bit_set_locked(cpu, cpumask_word_mut(mask));
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_clear_cpu_exact(cpu: c_int, mask: *mut bindings::cpumask) {
    // SAFETY: active cpumask updates use the atomic bit operation just like upstream.
    unsafe {
        bit_clear_locked(cpu as u32, cpumask_word_mut(mask));
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_test_cpu_exact(cpu: c_int, mask: *const bindings::cpumask) -> bool {
    // SAFETY: valid cpumask word by caller contract.
    unsafe { bit_test(cpu as u32, core::ptr::addr_of!((*mask).bits).cast::<c_ulong>()) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_and_exact(dst: *mut bindings::cpumask, a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    // SAFETY: valid single-word masks.  bitmap_and() stores the word after
    // applying BITMAP_LAST_WORD_MASK(NR_CPUS); with NR_CPUS=2 that mask is 3.
    unsafe {
        let v = cpumask_word(a) & cpumask_word(b) & 0x3;
        core::ptr::write(cpumask_word_mut(dst), v);
        v != 0
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_andnot_exact(dst: *mut bindings::cpumask, a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    // SAFETY: valid single-word masks.  bitmap_andnot() also masks the stored
    // result to the two architecturally possible CPU bits.
    unsafe {
        let v = cpumask_word(a) & !cpumask_word(b) & 0x3;
        core::ptr::write(cpumask_word_mut(dst), v);
        v != 0
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_empty_exact(mask: *const bindings::cpumask) -> bool {
    // SAFETY: valid single-word mask.
    unsafe { (cpumask_word(mask) & 0x3) == 0 }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_equal_exact(a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    // SAFETY: valid single-word masks; bitmap_equal() compares only the two
    // small_cpumask_bits architecturally visible in this configuration.
    unsafe { ((cpumask_word(a) ^ cpumask_word(b)) & 0x3) == 0 }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_subset_exact(a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    // SAFETY: valid single-word masks; bitmap_subset() ignores bits outside
    // BITMAP_LAST_WORD_MASK(NR_CPUS).
    unsafe { (cpumask_word(a) & !cpumask_word(b) & 0x3) == 0 }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_intersects_exact(a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    // SAFETY: valid single-word masks; bitmap_intersects() ignores bits
    // outside BITMAP_LAST_WORD_MASK(NR_CPUS).
    unsafe { (cpumask_word(a) & cpumask_word(b) & 0x3) != 0 }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_first_exact(mask: *const bindings::cpumask) -> c_uint {
    // SAFETY: valid single-word mask.
    unsafe {
        let v = cpumask_word(mask) & 0x3;
        if v == 0 {
            2 // small_cpumask_bits is the compile-time constant NR_CPUS=2.
        } else {
            v.trailing_zeros()
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_next_exact(n: c_int, mask: *const bindings::cpumask) -> c_uint {
    // SAFETY: valid single-word mask.
    unsafe {
        let start = n.wrapping_add(1);
        if start < 0 || start as u32 >= 2 {
            return 2;
        }
        let v = cpumask_word(mask) & ((!0usize).wrapping_shl(start as u32)) & 0x3;
        if v == 0 { 2 } else { v.trailing_zeros() }
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_next_and_exact(n: c_int, a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_uint {
    // SAFETY: valid single-word masks.
    unsafe {
        let start = n.wrapping_add(1);
        if start < 0 || start as u32 >= 2 {
            return 2;
        }
        let v = cpumask_word(a) & cpumask_word(b) & ((!0usize).wrapping_shl(start as u32)) & 0x3;
        if v == 0 { 2 } else { v.trailing_zeros() }
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_next_and_wrap_exact(n: c_int, a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_uint {
    // SAFETY: valid masks; `_find_first_and_bit` is the exact fallback used by
    // upstream when the post-offset scan misses.
    unsafe {
        let bit = cpumask_next_and_exact(n, a, b);
        let offset = n.wrapping_add(1) as c_ulong;
        if bit < 2 || offset == 0 {
            return bit;
        }
        let first = _find_first_and_bit(
            core::ptr::addr_of!((*a).bits).cast::<c_ulong>(),
            core::ptr::addr_of!((*b).bits).cast::<c_ulong>(),
            offset,
        );
        if first < offset { first as c_uint } else { 2 }
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_any_and_exact(a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_uint {
    // SAFETY: valid single-word masks.
    unsafe {
        let v = cpumask_word(a) & cpumask_word(b) & 0x3;
        if v == 0 { 2 } else { v.trailing_zeros() }
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_weight_and_exact(a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_int {
    // SAFETY: valid single-word masks.  This is the x86 __arch_hweight64()
    // alternative exactly: a five-byte __sw_hweight64() call in the base
    // instruction stream, with a same-length POPCNT replacement described by
    // .altinstructions for the boot-time patching machinery.  The numeric
    // labels are assembler-local to each inline expansion.
    unsafe {
        let value = (cpumask_word(a) & cpumask_word(b) & 0x3) as u64;
        let result: u64;
        core::arch::asm!(
            "771:",
            "call __sw_hweight64",
            "772:",
            ".pushsection .altinstructions,\"aM\",@progbits,14",
            ".long 771b - .",
            ".long 774f - .",
            ".4byte 151", /* X86_FEATURE_POPCNT */
            ".byte 5",
            ".byte 5",
            ".popsection",
            ".pushsection .altinstr_replacement,\"ax\"",
            "912:",
            ".pushsection .discard.annotate_data,\"M\",@progbits,8",
            ".long 912b - ., 1", /* ANNOTYPE_DATA_SPECIAL */
            ".popsection",
            "774:",
            "popcntq %rdi, %rax",
            "775:",
            ".popsection",
            in("rdi") value,
            out("rax") result,
            clobber_abi("C"),
            options(att_syntax, nostack),
        );
        result as c_int
    }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_of_cpu(cpu: c_uint) -> *const bindings::cpumask {
    // SAFETY: cpu is a valid upstream CPU index; the oracle references
    // cpu_bit_bitmap through this exact composition.
    unsafe {
        let row = cpu_bit_bitmap.as_ptr().add(1 + (cpu as usize % 64));
        (row as *const c_ulong).sub(cpu as usize / 64) as *const bindings::cpumask
    }
}

#[inline(always)]
pub(crate) fn cpu_to_node_exact(_cpu: c_int) -> c_int {
    0
}

#[inline(always)]
pub(crate) fn cpumask_of_node_exact(_node: c_int) -> *const bindings::cpumask {
    cpu_online_mask_ptr()
}

#[inline(always)]
pub(crate) fn node_online_exact(node: c_int) -> bool {
    node == 0
}

#[inline(always)]
pub(crate) fn cpumask_var_ptr(mask: *mut bindings::cpumask_var_t) -> *mut bindings::cpumask {
    mask.cast::<bindings::cpumask>()
}

#[inline(always)]
pub(crate) fn cpumask_var_const_ptr(mask: *const bindings::cpumask_var_t) -> *const bindings::cpumask {
    mask.cast::<bindings::cpumask>()
}

#[inline(always)]
pub(crate) unsafe fn per_cpu_ptr_exact<T>(base: *mut T, cpu: c_int) -> *mut T {
    // SAFETY: caller supplies a per-CPU allocation base and valid CPU index.
    unsafe {
        let off = *__per_cpu_offset.as_ptr().add(cpu as usize);
        (base.cast::<u8>()).wrapping_add(off as usize).cast::<T>()
    }
}

#[inline(always)]
pub(crate) unsafe fn per_cpu_ptr_const_exact<T>(base: *const T, cpu: c_int) -> *const T {
    // SAFETY: caller supplies a per-CPU allocation base and valid CPU index.
    unsafe {
        let off = *__per_cpu_offset.as_ptr().add(cpu as usize);
        (base.cast::<u8>()).wrapping_add(off as usize).cast::<T>()
    }
}

#[inline(always)]
pub(crate) fn cpu_worker_pools_base() -> *mut WorkerPool {
    core::ptr::addr_of_mut!(CPU_WORKER_POOLS).cast::<WorkerPool>()
}

#[inline(always)]
pub(crate) fn bh_worker_pools_base() -> *mut WorkerPool {
    core::ptr::addr_of_mut!(BH_WORKER_POOLS).cast::<WorkerPool>()
}

#[inline(always)]
pub(crate) fn bh_pool_irq_works_base() -> *mut bindings::irq_work {
    core::ptr::addr_of_mut!(BH_POOL_IRQ_WORKS).cast::<bindings::irq_work>()
}

#[inline(always)]
pub(crate) fn this_cpu_wq_rr_cpu_last_read() -> c_int {
    let v: c_int;
    // SAFETY: direct %gs access to the wq_rr_cpu_last per-CPU template,
    // matching the oracle composition exactly.
    unsafe {
        core::arch::asm!(
            "movl %gs:{sym}(%rip), {v:e}",
            sym = sym WQ_RR_CPU_LAST,
            v = out(reg) v,
            options(att_syntax, nostack, readonly),
        );
    }
    v
}

#[inline(always)]
pub(crate) fn this_cpu_wq_rr_cpu_last_write(v: c_int) {
    // SAFETY: direct %gs access to the wq_rr_cpu_last per-CPU template,
    // matching the oracle composition exactly.
    unsafe {
        core::arch::asm!(
            "movl {v:e}, %gs:{sym}(%rip)",
            sym = sym WQ_RR_CPU_LAST,
            v = in(reg) v,
            options(att_syntax, nostack),
        );
    }
}

pub(crate) const PWQ_STAT_STARTED: usize = 0;
pub(crate) const PWQ_STAT_COMPLETED: usize = 1;
pub(crate) const PWQ_STAT_CPU_TIME: usize = 2;
pub(crate) const PWQ_STAT_CPU_INTENSIVE: usize = 3;
pub(crate) const PWQ_STAT_CM_WAKEUP: usize = 4;
pub(crate) const PWQ_STAT_REPATRIATED: usize = 5;
pub(crate) const PWQ_STAT_MAYDAY: usize = 6;
pub(crate) const PWQ_STAT_RESCUED: usize = 7;

// ---- Allocation composition ---------------------------------------------------

#[inline(always)]
pub(crate) fn kmalloc_index_const(size: usize) -> usize {
    if size == 0 {
        0
    } else if size <= 8 {
        3
    } else if size <= 16 {
        4
    } else if size <= 32 {
        5
    } else if size <= 64 {
        6
    } else if size <= 128 {
        7
    } else if size <= 192 {
        2
    } else if size <= 256 {
        8
    } else if size <= 512 {
        9
    } else if size <= 1024 {
        10
    } else if size <= 2048 {
        11
    } else if size <= 4096 {
        12
    } else {
        13
    }
}

#[inline(always)]
pub(crate) unsafe fn kzalloc_node_const(size: usize, flags: bindings::gfp_t, node: c_int) -> *mut c_void {
    let index = kmalloc_index_const(size);
    // SAFETY: exact kmalloc cache indexing composition.  Sizes used in this
    // unit are constant and within the cache-table range.
    unsafe {
        let cache = array_read_exact(
            core::ptr::addr_of!(bindings::kmalloc_caches).cast::<*mut bindings::kmem_cache>(),
            index,
        );
        bindings::__kmalloc_cache_node_noprof(cache, flags | __GFP_ZERO, node, size)
    }
}

#[inline(never)]
#[export_name = "_kzalloc_noprof.constprop.0"]
pub(crate) unsafe extern "C" fn kzalloc_noprof_variable_exact(size: usize, flags: bindings::gfp_t) -> *mut c_void {
    // SAFETY: upstream allocation ABI; variable-size composition intentionally
    // enters __kmalloc_noprof just like the oracle helper clone.
    unsafe { bindings::__kmalloc_noprof(size, flags | __GFP_ZERO) }
}

#[inline(always)]
pub(crate) unsafe fn kzalloc_noprof_variable(size: usize, flags: bindings::gfp_t) -> *mut c_void {
    // SAFETY: exact helper call contract.
    unsafe { kzalloc_noprof_variable_exact(size, flags) }
}

#[inline(always)]
pub(crate) unsafe fn zero_qwords_exact(p: *mut c_void, bytes: usize) {
    let mut q = p.cast::<u64>();
    let end = p.cast::<u8>().wrapping_add(bytes).cast::<u64>();
    while q < end {
        // SAFETY: caller supplies writable bytes with qword alignment and a
        // qword-multiple length.  Every use in this unit satisfies that layout.
        unsafe {
            core::ptr::write_volatile(q, 0);
        }
        q = q.wrapping_add(1);
    }
}

// ---- Miscellaneous exact inline helpers ---------------------------------------

#[inline(always)]
pub(crate) unsafe fn init_completion_exact(x: *mut bindings::completion) {
    // SAFETY: valid completion storage; static lock-class key is zero-sized in
    // the inactive-lockdep oracle and never dereferenced semantically.
    unsafe {
        (*x).done = 0;
        bindings::__init_swait_queue_head(
            core::ptr::addr_of_mut!((*x).wait),
            b"&x->wait\0".as_ptr().cast(),
            core::ptr::addr_of!(COMPLETION_KEY_4).cast::<u8>().cast_mut().cast::<bindings::lock_class_key>(),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn init_work_exact(work: *mut bindings::work_struct, func: bindings::work_func_t) {
    // SAFETY: valid work storage by upstream caller contract.
    unsafe {
        atomic_long_set_exact(core::ptr::addr_of_mut!((*work).data), WORK_STRUCT_NO_POOL);
        init_list_head(core::ptr::addr_of_mut!((*work).entry));
        (*work).func = func;
    }
}

#[inline(always)]
pub(crate) unsafe fn init_kthread_work_exact(work: *mut bindings::kthread_work, func: bindings::kthread_work_func_t) {
    // SAFETY: valid kthread-work storage by upstream caller contract.
    unsafe {
        zero_qwords_exact(work.cast::<c_void>(), core::mem::size_of::<bindings::kthread_work>());
        init_list_head(core::ptr::addr_of_mut!((*work).node));
        (*work).func = func;
    }
}

#[inline(always)]
pub(crate) unsafe fn init_timer_exact(
    timer: *mut bindings::timer_list,
    func: Option<unsafe extern "C" fn(*mut bindings::timer_list)>,
    flags: c_uint,
) {
    // SAFETY: upstream timer initialization ABI; lockdep is inactive so both
    // metadata pointers are NULL exactly as in the oracle expansion.
    unsafe {
        bindings::timer_init_key(timer, func, flags, core::ptr::null(), core::ptr::null_mut());
    }
}

#[inline(always)]
pub(crate) unsafe fn timer_pending_exact(timer: *mut bindings::timer_list) -> bool {
    // SAFETY: valid timer storage by caller contract.
    unsafe { !hlist_unhashed_lockless(core::ptr::addr_of!((*timer).entry)) }
}

#[inline(always)]
pub(crate) fn err_ptr(err: c_int) -> *mut c_void {
    (0usize.wrapping_sub(err as usize)) as *mut c_void
}

#[inline(always)]
pub(crate) fn ptr_err(p: *const c_void) -> c_int {
    (p as isize) as c_int
}

#[inline(always)]
pub(crate) fn is_err(p: *const c_void) -> bool {
    (p as usize) >= usize::MAX - 4094
}

#[inline(always)]
pub(crate) fn clamp_int(v: c_int, lo: c_int, hi: c_int) -> c_int {
    if v < lo { lo } else if v > hi { hi } else { v }
}

#[inline(always)]
pub(crate) fn time_before_exact(a: c_ulong, b: c_ulong) -> bool {
    // time_before(a,b) is time_after(b,a): (long)(a - b) < 0.
    (a.wrapping_sub(b) as i64) < 0
}

#[inline(always)]
pub(crate) fn jiffies_to_msecs_exact(j: c_ulong) -> u32 {
    // Active HZ=250 uses upstream's inline (MSEC_PER_SEC / HZ) * j form.
    // The C multiplication is unsigned-long arithmetic followed by return
    // truncation to unsigned int, which is exactly low-32-bit multiplication.
    (j as u32).wrapping_mul(1000 / HZ as u32)
}

#[inline(always)]
pub(crate) unsafe fn set_current_state_exact(state: c_uint) {
    let current = current_exact();
    let new = state;
    // SAFETY: current task state is valid scalar storage; xchg is the exact
    // smp_store_mb composition used by set_current_state().
    unsafe {
        core::arch::asm!(
            "xchgl {new:e}, ({p})",
            new = inout(reg) new => _,
            p = in(reg) core::ptr::addr_of_mut!((*current).__state),
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn __set_current_state_exact(state: c_uint) {
    let current = current_exact();
    // SAFETY: current task state is valid scalar storage; WRITE_ONCE only.
    unsafe {
        write_once(core::ptr::addr_of_mut!((*current).__state), state);
    }
}

#[inline(always)]
pub(crate) unsafe fn atomic_fetch_add_relaxed_exact(p: *mut bindings::atomic_t, i: c_int) -> c_int {
    let mut ret = i;
    // SAFETY: x86 LOCK xadd composition returns the pre-add value.
    unsafe {
        core::arch::asm!(
            "lock xaddl {ret:e}, ({p})",
            ret = inout(reg) ret,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    ret
}

#[inline(always)]
pub(crate) unsafe fn get_task_struct_exact(task: *mut bindings::task_struct) {
    // SAFETY: valid task refcount.  This is upstream refcount_inc(): fetch-add,
    // with the same saturation warning edges but no failure path.
    unsafe {
        let r = core::ptr::addr_of_mut!((*task).usage);
        let old = atomic_fetch_add_relaxed_exact(core::ptr::addr_of_mut!((*r).refs), 1);
        if old == 0 {
            bindings::refcount_warn_saturate(r, bindings::refcount_saturation_type_REFCOUNT_ADD_UAF);
        } else if old < 0 || old.wrapping_add(1) < 0 {
            bindings::refcount_warn_saturate(r, bindings::refcount_saturation_type_REFCOUNT_ADD_OVF);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn task_pid_nr_exact(task: *mut bindings::task_struct) -> c_int {
    // SAFETY: valid task storage by upstream caller contract.
    unsafe { (*task).pid }
}

#[inline(always)]
pub(crate) unsafe fn strscpy_exact(dst: *mut c_char, src: *const c_char, count: usize) -> isize {
    // SAFETY: upstream sized_strscpy ABI contract.
    unsafe { bindings::sized_strscpy(dst, src, count) }
}

#[inline(always)]
pub(crate) unsafe fn pr_cont0(fmt: *const c_char) {
    // SAFETY: static NUL-terminated format with no arguments.
    unsafe {
        bindings::_printk(fmt);
    }
}

#[inline(always)]
pub(crate) unsafe fn print_once_byte(byte: *mut u8) -> bool {
    // SAFETY: byte is one of the .data..once statics.  This is the non-jump-label
    // DO_ONCE_LITE composition: first zero observation wins the print edge.
    unsafe {
        if core::ptr::read_volatile(byte) == 0 {
            core::ptr::write_volatile(byte, 1);
            true
        } else {
            false
        }
    }
}
