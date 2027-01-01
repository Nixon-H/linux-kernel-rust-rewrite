// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/stop_task.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! The stop-task scheduling class: highest priority in the system, preempts
//! everything, never preempted.
//!
//! Exact composition notes:
//! - `DEFINE_SCHED_CLASS(stop)` emits `const struct sched_class
//!   stop_sched_class` into the `__stop_sched_class` section with natural
//!   alignment — reproduced here with link_section on a static carrying the
//!   probe-verified 28-slot function-pointer layout (224 bytes).
//! - `add_nr_running` in this configuration reduces to the nr_running update
//!   plus the `prev < 2 && new >= 2` root-domain overloaded publication:
//!   tracepoints compile out, sched_update_tick_dependency is an empty
//!   inline (NO_HZ_FULL unset).  `set_rd_overloaded` is the exact
//!   compare-then-WRITE_ONCE composition.
//! - `rq_clock_task` is a plain rq->clock_task read (lockdep/clock assertions
//!   compile out).
//! - `BUG()` in yield/switching/prio_changed composes as a divergent loop
//!   with CONFIG_BUG unset — no trap instruction, exactly upstream.
//! - `task_cpu` reads thread_info.cpu (task+20) with READ_ONCE composition.
//!
//! CONFIG dependency edges: NO_HZ_FULL unset, LOCKDEP/TRACE inactive,
//! CONFIG_BUG unset.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

use super::build_utility_abi as abi;

unsafe extern "C" {
    fn update_curr_common(rq: *mut abi::RunqueueMirror);
    fn set_cpus_allowed_common(p: *mut bindings::task_struct, ac: *mut c_void);
}

const _: () = assert!(core::mem::offset_of!(bindings::task_struct, thread_info) == 0);
const TI_CPU_OFFSET: usize = 20;
const TS_ON_RQ_OFFSET: usize = 53;
const TASK_ON_RQ_QUEUED: u8 = 1;
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, se) == 128);
const SE_EXEC_START_OFFSET_IN_SE: usize = 112;
const _: () = assert!(core::mem::offset_of!(bindings::sched_entity, exec_start) == 112);

/// Upstream `task_cpu` — READ_ONCE(thread_info.cpu).
///
/// # Safety
///
/// Valid task storage.
#[inline(always)]
unsafe fn task_cpu(p: *const bindings::task_struct) -> c_int {
    // SAFETY: caller contract; thread_info is at task offset zero and cpu is
    // the u32 at offset 20 within it (probe-verified).
    unsafe { core::ptr::read_volatile((p as *const u8).add(TI_CPU_OFFSET).cast::<c_int>()) }
}

/// Upstream `task_on_rq_queued` — READ_ONCE(p->on_rq) == TASK_ON_RQ_QUEUED.
///
/// # Safety
///
/// Valid task storage.
#[inline(always)]
unsafe fn task_on_rq_queued(p: *const bindings::task_struct) -> bool {
    // SAFETY: caller contract; probe-verified on_rq byte offset.
    unsafe { core::ptr::read_volatile((p as *const u8).add(TS_ON_RQ_OFFSET).cast::<u8>()) == TASK_ON_RQ_QUEUED }
}

/// Upstream `get_rd_overloaded` — READ_ONCE(rd->overloaded).
///
/// # Safety
///
/// Valid root domain storage.
#[inline(always)]
unsafe fn get_rd_overloaded(rd: *const abi::RootDomain) -> bool {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*rd).overloaded)) }
}

/// Upstream `set_rd_overloaded` — conditional WRITE_ONCE publication.
///
/// # Safety
///
/// Valid root domain storage.
#[inline(always)]
unsafe fn set_rd_overloaded(rd: *mut abi::RootDomain, status: bool) {
    // SAFETY: caller contract.
    unsafe {
        if get_rd_overloaded(rd) != status {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*rd).overloaded), status);
        }
    }
}

/// Upstream `add_nr_running` — exact active-config expansion documented in
/// the module header.
///
/// # Safety
///
/// rq lock held per upstream contract.
#[inline(always)]
unsafe fn add_nr_running(rq: *mut abi::RunqueueMirror, count: c_ulong) {
    // SAFETY: caller contract.
    unsafe {
        let prev_nr = core::ptr::read_volatile(core::ptr::addr_of!((*rq).nr_running));
        let new_nr = prev_nr.wrapping_add(count as u32);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*rq).nr_running), new_nr);
        if prev_nr < 2 && new_nr >= 2 {
            let rd = core::ptr::read_volatile(core::ptr::addr_of!((*rq).rd));
            set_rd_overloaded(rd, true);
        }
        // sched_update_tick_dependency: empty inline (NO_HZ_FULL unset).
    }
}

/// Upstream `sub_nr_running`.
///
/// # Safety
///
/// rq lock held per upstream contract.
#[inline(always)]
unsafe fn sub_nr_running(rq: *mut abi::RunqueueMirror, count: c_ulong) {
    // SAFETY: caller contract.
    unsafe {
        let cur = core::ptr::read_volatile(core::ptr::addr_of!((*rq).nr_running));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*rq).nr_running),
            cur.wrapping_sub(count as u32),
        );
        // sched_update_tick_dependency: empty inline.
    }
}

/// Upstream `rq_clock_task` — plain clock_task read in this configuration.
///
/// # Safety
///
/// rq lock held, clock updated per upstream contract.
#[inline(always)]
unsafe fn rq_clock_task(rq: *mut abi::RunqueueMirror) -> u64 {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*rq).clock_task)) }
}

/// Upstream `sched_stop_runnable` — rq->stop present and queued.
///
/// # Safety
///
/// Valid runqueue storage.
#[inline(always)]
unsafe fn sched_stop_runnable(rq: *mut abi::RunqueueMirror) -> bool {
    // SAFETY: caller contract.
    unsafe {
        let stop = core::ptr::read_volatile(core::ptr::addr_of!((*rq).stop));
        !stop.is_null() && task_on_rq_queued(stop)
    }
}

/// Upstream `select_task_rq_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "select_task_rq_stop"]
unsafe extern "C" fn select_task_rq_stop_impl(
    p: *mut bindings::task_struct,
    _cpu: c_int,
    _flags: c_int,
) -> c_int {
    // SAFETY: upstream contract; stop tasks never migrate.
    unsafe { task_cpu(p) }
}

/// Upstream `balance_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "balance_stop"]
unsafe extern "C" fn balance_stop_impl(rq: *mut abi::RunqueueMirror, _rf: *mut c_void) -> c_int {
    // SAFETY: upstream contract.
    unsafe { sched_stop_runnable(rq) as c_int }
}

/// Upstream `wakeup_preempt_stop` — never preempted, empty body.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "wakeup_preempt_stop"]
unsafe extern "C" fn wakeup_preempt_stop_impl(
    _rq: *mut abi::RunqueueMirror,
    _p: *mut bindings::task_struct,
    _flags: c_int,
) {
}

/// Upstream `set_next_task_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "set_next_task_stop"]
unsafe extern "C" fn set_next_task_stop_impl(
    rq: *mut abi::RunqueueMirror,
    stop: *mut bindings::task_struct,
    type_: c_int,
) {
    // SAFETY: upstream contract.  SNT_REPICK == 2 in the upstream enum;
    // the exact test is `type == SNT_REPICK` with no other use of the value.
    unsafe {
        const SNT_REPICK: c_int = 2;
        if type_ == SNT_REPICK {
            return;
        }
        let clock = rq_clock_task(rq);
        // stop->se.exec_start — probe-verified composite offset.
        let se_exec = (stop as *mut u8).add(128 + SE_EXEC_START_OFFSET_IN_SE) as *mut u64;
        core::ptr::write_volatile(se_exec, clock);
    }
}

/// Upstream `pick_task_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "pick_task_stop"]
unsafe extern "C" fn pick_task_stop_impl(
    rq: *mut abi::RunqueueMirror,
    _rf: *mut c_void,
) -> *mut bindings::task_struct {
    // SAFETY: upstream contract.
    unsafe {
        if !sched_stop_runnable(rq) {
            return core::ptr::null_mut();
        }
        core::ptr::read_volatile(core::ptr::addr_of!((*rq).stop))
    }
}

/// Upstream `enqueue_task_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "enqueue_task_stop"]
unsafe extern "C" fn enqueue_task_stop_impl(
    rq: *mut abi::RunqueueMirror,
    _p: *mut bindings::task_struct,
    _flags: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        add_nr_running(rq, 1);
    }
}

/// Upstream `dequeue_task_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "dequeue_task_stop"]
unsafe extern "C" fn dequeue_task_stop_impl(
    rq: *mut abi::RunqueueMirror,
    _p: *mut bindings::task_struct,
    _flags: c_int,
) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        sub_nr_running(rq, 1);
        true
    }
}

/// Upstream `yield_task_stop` — BUG() divergent loop composition.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "yield_task_stop"]
unsafe extern "C" fn yield_task_stop_impl(_rq: *mut abi::RunqueueMirror) {
    // CONFIG_BUG unset: BUG() is an infinite loop with no trap instruction.
    loop {}
}

/// Upstream `put_prev_task_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "put_prev_task_stop"]
unsafe extern "C" fn put_prev_task_stop_impl(
    rq: *mut abi::RunqueueMirror,
    _prev: *mut bindings::task_struct,
    _next: *mut bindings::task_struct,
) {
    // SAFETY: upstream contract.
    unsafe {
        update_curr_common(rq);
    }
}

/// Upstream `task_tick_stop` — empty body.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "task_tick_stop"]
unsafe extern "C" fn task_tick_stop_impl(
    _rq: *mut abi::RunqueueMirror,
    _curr: *mut bindings::task_struct,
    _queued: c_int,
) {
}

/// Upstream `switching_to_stop` — BUG() divergent loop composition.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "switching_to_stop"]
unsafe extern "C" fn switching_to_stop_impl(
    _rq: *mut abi::RunqueueMirror,
    _p: *mut bindings::task_struct,
) {
    loop {}
}

/// Upstream `prio_changed_stop`.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "prio_changed_stop"]
unsafe extern "C" fn prio_changed_stop_impl(
    _rq: *mut abi::RunqueueMirror,
    p: *mut bindings::task_struct,
    oldprio: u64,
) {
    // SAFETY: upstream contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*p).prio)) as u64 == oldprio {
            return;
        }
        loop {}
    }
}

/// Upstream `update_curr_stop` — empty body.
///
/// # Safety
///
/// Upstream class callback ABI.
#[inline(never)]
#[export_name = "update_curr_stop"]
unsafe extern "C" fn update_curr_stop_impl(_rq: *mut abi::RunqueueMirror) {
}

/// The sched_class function-pointer layout — probe-verified 28 slots, 224
/// bytes.  Fields are type-erased thin pointers because many upstream member
/// signatures reference scheduler-internal types; every populated slot in
/// this unit is initialized from an exact-signature function item.
#[repr(C)]
struct SchedClassMirror {
    enqueue_task: *mut c_void,          // 0
    dequeue_task: *mut c_void,          // 8
    yield_task: *mut c_void,            // 16
    yield_to_task: *mut c_void,         // 24
    wakeup_preempt: *mut c_void,        // 32
    balance: *mut c_void,               // 40
    pick_task: *mut c_void,             // 48
    put_prev_task: *mut c_void,         // 56
    set_next_task: *mut c_void,         // 64
    select_task_rq: *mut c_void,        // 72
    migrate_task_rq: *mut c_void,       // 80
    task_woken: *mut c_void,            // 88
    set_cpus_allowed: *mut c_void,      // 96
    rq_online: *mut c_void,             // 104
    rq_offline: *mut c_void,            // 112
    find_lock_rq: *mut c_void,          // 120
    task_tick: *mut c_void,             // 128
    task_fork: *mut c_void,             // 136
    task_dead: *mut c_void,             // 144
    switching_from: *mut c_void,        // 152
    switched_from: *mut c_void,         // 160
    switching_to: *mut c_void,          // 168
    switched_to: *mut c_void,           // 176
    get_prio: *mut c_void,              // 184
    prio_changed: *mut c_void,          // 192
    reweight_task: *mut c_void,         // 200
    get_rr_interval: *mut c_void,       // 208
    update_curr: *mut c_void,           // 216
}

const _: () = assert!(core::mem::size_of::<SchedClassMirror>() == 224);

unsafe impl Sync for SchedClassMirror {}

/// Upstream `DEFINE_SCHED_CLASS(stop)` — the section-placed class instance.
/// Populated slots exactly match the upstream designated initializer; all
/// others are null.
#[link_section = "__stop_sched_class"]
#[export_name = "stop_sched_class"]
static STOP_SCHED_CLASS: SchedClassMirror = SchedClassMirror {
    enqueue_task: enqueue_task_stop_impl as *mut c_void,
    dequeue_task: dequeue_task_stop_impl as *mut c_void,
    yield_task: yield_task_stop_impl as *mut c_void,
    yield_to_task: core::ptr::null_mut(),
    wakeup_preempt: wakeup_preempt_stop_impl as *mut c_void,
    balance: balance_stop_impl as *mut c_void,
    pick_task: pick_task_stop_impl as *mut c_void,
    put_prev_task: put_prev_task_stop_impl as *mut c_void,
    set_next_task: set_next_task_stop_impl as *mut c_void,
    select_task_rq: select_task_rq_stop_impl as *mut c_void,
    migrate_task_rq: core::ptr::null_mut(),
    task_woken: core::ptr::null_mut(),
    set_cpus_allowed: set_cpus_allowed_common as *mut c_void,
    rq_online: core::ptr::null_mut(),
    rq_offline: core::ptr::null_mut(),
    find_lock_rq: core::ptr::null_mut(),
    task_tick: task_tick_stop_impl as *mut c_void,
    task_fork: core::ptr::null_mut(),
    task_dead: core::ptr::null_mut(),
    switching_from: core::ptr::null_mut(),
    switched_from: core::ptr::null_mut(),
    switching_to: switching_to_stop_impl as *mut c_void,
    switched_to: core::ptr::null_mut(),
    get_prio: core::ptr::null_mut(),
    prio_changed: prio_changed_stop_impl as *mut c_void,
    reweight_task: core::ptr::null_mut(),
    get_rr_interval: core::ptr::null_mut(),
    update_curr: update_curr_stop_impl as *mut c_void,
};
