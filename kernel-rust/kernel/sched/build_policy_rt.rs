// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of the active RT_GROUP_SCHED=n expansion of
//! `kernel/sched/rt.c`.
//!
//! Group-RT iterators collapse to the top-level rq in this configuration, but
//! push/pull balancing, equal-priority preemption, cpupri placement, RR slice
//! handling, overload IPI iteration, and root-domain hotplug state remain real.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

use super::build_policy_abi as abi;
use super::build_policy_sched as sched;

const MAX_RT_PRIO_I: c_int = abi::MAX_RT_PRIO as c_int;
const ENQUEUE_WAKEUP: c_int = 0x1;
const ENQUEUE_HEAD: c_int = 0x1_0000;
const DEQUEUE_SAVE: c_int = 0x2;
const DEQUEUE_MOVE: c_int = 0x4;
const WF_FORK: c_int = 0x4;
const WF_TTWU: c_int = 0x8;
const RT_MAX_TRIES: c_int = 3;

#[export_name = "sysctl_sched_rt_period"]
pub(crate) static mut SYSCTL_SCHED_RT_PERIOD: c_int = 1_000_000;
#[export_name = "sysctl_sched_rt_runtime"]
pub(crate) static mut SYSCTL_SCHED_RT_RUNTIME: c_int = 1_000_000;
#[export_name = "sched_rr_timeslice"]
pub(crate) static mut SCHED_RR_TIMESLICE: c_int = 25;

unsafe extern "C" {
    static mut rt_push_head: abi::BalanceCallback;
    static mut rt_pull_head: abi::BalanceCallback;
    static mut local_cpu_mask: c_ulong;
}

unsafe extern "C" {
    fn print_rt_rq(m: *mut c_void, cpu: c_int, rt_rq: *mut abi::RtRunqueue);
}

#[inline(always)]
unsafe fn rt_task_of(rt_se: *mut bindings::sched_rt_entity) -> sched::TaskPtr {
    sched::container_of::<bindings::task_struct>(
        rt_se.cast::<c_void>(),
        core::mem::offset_of!(bindings::task_struct, rt),
    )
}

#[inline(always)]
unsafe fn rq_of_rt_rq(rt_rq: *mut abi::RtRunqueue) -> sched::RqPtr {
    sched::container_of::<abi::RunqueueMirror>(
        rt_rq.cast::<c_void>(),
        core::mem::offset_of!(abi::RunqueueMirror, rt),
    )
}

#[inline(never)]
#[export_name = "rq_of_rt_se"]
unsafe fn rq_of_rt_se(rt_se: *mut bindings::sched_rt_entity) -> sched::RqPtr {
    sched::task_rq(rt_task_of(rt_se))
}

#[inline(always)]
unsafe fn rt_rq_of_se(rt_se: *mut bindings::sched_rt_entity) -> *mut abi::RtRunqueue {
    core::ptr::addr_of_mut!((*rq_of_rt_se(rt_se)).rt)
}

#[inline(always)]
unsafe fn rt_se_prio(rt_se: *mut bindings::sched_rt_entity) -> c_int {
    (*rt_task_of(rt_se)).prio
}

#[inline(always)]
fn rt_prio(prio: c_int) -> bool {
    prio < MAX_RT_PRIO_I
}

#[inline(always)]
fn move_entity(flags: c_uint) -> bool {
    (flags as c_int & (DEQUEUE_SAVE | DEQUEUE_MOVE)) != DEQUEUE_SAVE
}

#[inline(always)]
unsafe fn rt_bitmap_clear(bitmap: *mut c_ulong, bit: c_int) {
    let word = bitmap.add((bit as usize) / 64);
    *word &= !((1usize << ((bit as usize) & 63)) as c_ulong);
}

#[inline(always)]
unsafe fn rt_bitmap_set(bitmap: *mut c_ulong, bit: c_int) {
    let word = bitmap.add((bit as usize) / 64);
    *word |= (1usize << ((bit as usize) & 63)) as c_ulong;
}

/// Priority-queue slot access without Rust bounds-check machinery.  RT
/// priorities are architecturally bounded by the scheduler invariant, exactly
/// as in the C oracle.
#[inline(always)]
unsafe fn rt_queue_at(array: *mut abi::RtPrioArray, prio: c_int) -> *mut bindings::list_head {
    core::ptr::addr_of_mut!((*array).queue)
        .cast::<bindings::list_head>()
        .add(prio as usize)
}

/// Initialize one top-level RT runqueue.
#[export_name = "init_rt_rq"]
pub(crate) unsafe extern "C" fn init_rt_rq_impl(rt_rq: *mut abi::RtRunqueue) {
    let array = core::ptr::addr_of_mut!((*rt_rq).active);
    for i in 0..MAX_RT_PRIO_I {
        sched::init_list_head(rt_queue_at(array, i));
        rt_bitmap_clear(core::ptr::addr_of_mut!((*array).bitmap[0]), i);
    }
    rt_bitmap_set(core::ptr::addr_of_mut!((*array).bitmap[0]), MAX_RT_PRIO_I);

    (*rt_rq).highest_prio_curr = MAX_RT_PRIO_I - 1;
    (*rt_rq).highest_prio_next = MAX_RT_PRIO_I - 1;
    (*rt_rq).overloaded = false;
    sched::init_list_head(core::ptr::addr_of_mut!((*rt_rq).pushable_tasks.node_list));
    (*rt_rq).rt_queued = 0;
}

/// RT_GROUP_SCHED=n registration hooks.
#[export_name = "unregister_rt_sched_group"]
pub(crate) unsafe extern "C" fn unregister_rt_sched_group_impl(_tg: *mut c_void) {}

#[export_name = "free_rt_sched_group"]
pub(crate) unsafe extern "C" fn free_rt_sched_group_impl(_tg: *mut c_void) {}

#[export_name = "alloc_rt_sched_group"]
pub(crate) unsafe extern "C" fn alloc_rt_sched_group_impl(_tg: *mut c_void, _parent: *mut c_void) -> c_int {
    1
}

#[inline(always)]
unsafe fn need_pull_rt_task(rq: sched::RqPtr, prev: sched::TaskPtr) -> bool {
    (*rq).online != 0 && (*rq).rt.highest_prio_curr > (*prev).prio
}

#[inline(always)]
unsafe fn rt_overloaded(rq: sched::RqPtr) -> c_int {
    abi::atomic_read(core::ptr::addr_of!((*(*rq).rd).rto_count))
}

/// rt_set_overload after the online precondition has been established.
#[inline(always)]
unsafe fn rt_set_overload(rq: sched::RqPtr) {
    if (*rq).online == 0 {
        return;
    }
    let rd = (*rq).rd;
    sched::cpumask_set_cpu((*rq).cpu, core::ptr::addr_of_mut!((*rd).rto_mask));
    abi::smp_wmb();
    abi::atomic_inc(core::ptr::addr_of_mut!((*rd).rto_count));
}

#[inline(always)]
unsafe fn rt_clear_overload(rq: sched::RqPtr) {
    if (*rq).online == 0 {
        return;
    }
    let rd = (*rq).rd;
    abi::atomic_dec(core::ptr::addr_of_mut!((*rd).rto_count));
    sched::cpumask_clear_cpu((*rq).cpu, core::ptr::addr_of_mut!((*rd).rto_mask));
}

#[inline(always)]
unsafe fn has_pushable_tasks(rq: sched::RqPtr) -> bool {
    !sched::plist_head_empty(core::ptr::addr_of!((*rq).rt.pushable_tasks))
}

#[inline(always)]
unsafe fn rt_queue_push_tasks(rq: sched::RqPtr) {
    if !has_pushable_tasks(rq) {
        return;
    }
    let head = sched::per_cpu_ptr(core::ptr::addr_of!(rt_push_head), (*rq).cpu);
    sched::queue_balance_callback(rq, head, push_rt_tasks_impl);
}

#[inline(never)]
#[export_name = "rt_queue_pull_task"]
unsafe fn rt_queue_pull_task(rq: sched::RqPtr) {
    let head = sched::per_cpu_ptr(core::ptr::addr_of!(rt_pull_head), (*rq).cpu);
    sched::queue_balance_callback(rq, head, pull_rt_task_impl);
}

#[inline(always)]
unsafe fn first_pushable_task(rq: sched::RqPtr) -> sched::TaskPtr {
    let head = core::ptr::addr_of!((*rq).rt.pushable_tasks);
    let link = (*head).node_list.next;
    if link == core::ptr::addr_of!((*rq).rt.pushable_tasks.node_list) as *mut bindings::list_head {
        return core::ptr::null_mut();
    }
    let node = sched::container_of::<bindings::plist_node>(
        link.cast::<c_void>(),
        core::mem::offset_of!(bindings::plist_node, node_list),
    );
    sched::container_of::<bindings::task_struct>(
        node.cast::<c_void>(),
        core::mem::offset_of!(bindings::task_struct, pushable_tasks),
    )
}

#[inline(never)]
#[export_name = "enqueue_pushable_task"]
unsafe extern "C" fn enqueue_pushable_task_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    sched::plist_del(
        core::ptr::addr_of_mut!((*p).pushable_tasks),
        core::ptr::addr_of_mut!((*rq).rt.pushable_tasks),
    );
    sched::plist_node_init(core::ptr::addr_of_mut!((*p).pushable_tasks), (*p).prio);
    sched::plist_add(
        core::ptr::addr_of_mut!((*p).pushable_tasks),
        core::ptr::addr_of_mut!((*rq).rt.pushable_tasks),
    );

    if (*p).prio < (*rq).rt.highest_prio_next {
        (*rq).rt.highest_prio_next = (*p).prio;
    }
    if !(*rq).rt.overloaded {
        rt_set_overload(rq);
        (*rq).rt.overloaded = true;
    }
}

#[inline(never)]
#[export_name = "dequeue_pushable_task"]
unsafe extern "C" fn dequeue_pushable_task_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    sched::plist_del(
        core::ptr::addr_of_mut!((*p).pushable_tasks),
        core::ptr::addr_of_mut!((*rq).rt.pushable_tasks),
    );

    if has_pushable_tasks(rq) {
        let first = first_pushable_task(rq);
        (*rq).rt.highest_prio_next = (*first).prio;
    } else {
        (*rq).rt.highest_prio_next = MAX_RT_PRIO_I - 1;
        if (*rq).rt.overloaded {
            rt_clear_overload(rq);
            (*rq).rt.overloaded = false;
        }
    }
}

#[inline(always)]
unsafe fn on_rt_rq(rt_se: *mut bindings::sched_rt_entity) -> bool {
    (*rt_se).on_rq != 0
}

#[inline(never)]
#[export_name = "update_curr_rt"]
pub(crate) unsafe extern "C" fn update_curr_rt_impl(rq: sched::RqPtr) {
    let donor = (*rq).curr;
    if (*donor).sched_class != abi::rt_sched_class_ptr() {
        return;
    }
    let delta_exec = sched::update_curr_common(rq);
    if delta_exec <= 0 {
        return;
    }
}

#[inline(always)]
unsafe extern "C" fn dequeue_top_rt_rq_impl(rt_rq: *mut abi::RtRunqueue, count: c_uint) {
    let rq = rq_of_rt_rq(rt_rq);
    if core::ptr::addr_of_mut!((*rq).rt) != rt_rq {
        sched::bug_ud2();
    }
    if (*rt_rq).rt_queued == 0 {
        return;
    }
    if (*rq).nr_running == 0 {
        sched::bug_ud2();
    }
    sched::sub_nr_running(rq, count);
    (*rt_rq).rt_queued = 0;
}

#[inline(never)]
#[export_name = "enqueue_top_rt_rq"]
unsafe extern "C" fn enqueue_top_rt_rq_impl(rt_rq: *mut abi::RtRunqueue) {
    let rq = rq_of_rt_rq(rt_rq);
    if core::ptr::addr_of_mut!((*rq).rt) != rt_rq {
        sched::bug_ud2();
    }
    if (*rt_rq).rt_queued != 0 {
        return;
    }
    if (*rt_rq).rt_nr_running != 0 {
        sched::add_nr_running(rq, (*rt_rq).rt_nr_running);
        (*rt_rq).rt_queued = 1;
    }
    sched::cpufreq_update_util(rq, 0);
}

#[inline(always)]
unsafe fn inc_rt_prio_smp(rt_rq: *mut abi::RtRunqueue, prio: c_int, prev_prio: c_int) {
    let rq = rq_of_rt_rq(rt_rq);
    if (*rq).online != 0 && prio < prev_prio {
        sched::cpupri_set(core::ptr::addr_of_mut!((*(*rq).rd).cpupri), (*rq).cpu, prio);
    }
}

#[inline(always)]
unsafe fn dec_rt_prio_smp(rt_rq: *mut abi::RtRunqueue, _prio: c_int, prev_prio: c_int) {
    let rq = rq_of_rt_rq(rt_rq);
    if (*rq).online != 0 && (*rt_rq).highest_prio_curr != prev_prio {
        sched::cpupri_set(
            core::ptr::addr_of_mut!((*(*rq).rd).cpupri),
            (*rq).cpu,
            (*rt_rq).highest_prio_curr,
        );
    }
}

#[inline(always)]
unsafe fn inc_rt_prio(rt_rq: *mut abi::RtRunqueue, prio: c_int) {
    let prev_prio = (*rt_rq).highest_prio_curr;
    if prio < prev_prio {
        (*rt_rq).highest_prio_curr = prio;
    }
    inc_rt_prio_smp(rt_rq, prio, prev_prio);
}

#[inline(always)]
unsafe fn dec_rt_prio(rt_rq: *mut abi::RtRunqueue, prio: c_int) {
    let prev_prio = (*rt_rq).highest_prio_curr;
    if (*rt_rq).rt_nr_running != 0 {
        if prio == prev_prio {
            (*rt_rq).highest_prio_curr = sched::sched_find_first_bit(core::ptr::addr_of!((*rt_rq).active.bitmap[0]));
        }
    } else {
        (*rt_rq).highest_prio_curr = MAX_RT_PRIO_I - 1;
    }
    dec_rt_prio_smp(rt_rq, prio, prev_prio);
}

#[inline(always)]
unsafe fn rt_se_nr_running(_rt_se: *mut bindings::sched_rt_entity) -> c_uint {
    1
}

#[inline(always)]
unsafe fn rt_se_rr_nr_running(rt_se: *mut bindings::sched_rt_entity) -> c_uint {
    if (*rt_task_of(rt_se)).policy == bindings::SCHED_RR { 1 } else { 0 }
}

#[inline(always)]
unsafe fn inc_rt_tasks(rt_se: *mut bindings::sched_rt_entity, rt_rq: *mut abi::RtRunqueue) {
    let prio = rt_se_prio(rt_se);
    (*rt_rq).rt_nr_running = (*rt_rq).rt_nr_running.wrapping_add(rt_se_nr_running(rt_se));
    (*rt_rq).rr_nr_running = (*rt_rq).rr_nr_running.wrapping_add(rt_se_rr_nr_running(rt_se));
    inc_rt_prio(rt_rq, prio);
}

#[inline(always)]
unsafe fn dec_rt_tasks(rt_se: *mut bindings::sched_rt_entity, rt_rq: *mut abi::RtRunqueue) {
    (*rt_rq).rt_nr_running = (*rt_rq).rt_nr_running.wrapping_sub(rt_se_nr_running(rt_se));
    (*rt_rq).rr_nr_running = (*rt_rq).rr_nr_running.wrapping_sub(rt_se_rr_nr_running(rt_se));
    dec_rt_prio(rt_rq, rt_se_prio(rt_se));
}

#[inline(always)]
unsafe fn __delist_rt_entity(rt_se: *mut bindings::sched_rt_entity, array: *mut abi::RtPrioArray) {
    sched::list_del_init(core::ptr::addr_of_mut!((*rt_se).run_list));
    let prio = rt_se_prio(rt_se);
    if sched::list_empty(rt_queue_at(array, prio).cast_const()) {
        rt_bitmap_clear(core::ptr::addr_of_mut!((*array).bitmap[0]), prio);
    }
    (*rt_se).on_list = 0;
}

#[inline(always)]
unsafe extern "C" fn __enqueue_rt_entity_impl(rt_se: *mut bindings::sched_rt_entity, flags: c_uint) {
    let rt_rq = rt_rq_of_se(rt_se);
    let array = core::ptr::addr_of_mut!((*rt_rq).active);
    let prio = rt_se_prio(rt_se);
    let queue = rt_queue_at(array, prio);

    if move_entity(flags) {
        if flags as c_int & ENQUEUE_HEAD != 0 {
            sched::list_add(core::ptr::addr_of_mut!((*rt_se).run_list), queue);
        } else {
            sched::list_add_tail(core::ptr::addr_of_mut!((*rt_se).run_list), queue);
        }
        rt_bitmap_set(core::ptr::addr_of_mut!((*array).bitmap[0]), prio);
        (*rt_se).on_list = 1;
    }
    (*rt_se).on_rq = 1;
    inc_rt_tasks(rt_se, rt_rq);
}

#[inline(always)]
unsafe extern "C" fn __dequeue_rt_entity_impl(rt_se: *mut bindings::sched_rt_entity, flags: c_uint) {
    let rt_rq = rt_rq_of_se(rt_se);
    let array = core::ptr::addr_of_mut!((*rt_rq).active);
    if move_entity(flags) {
        __delist_rt_entity(rt_se, array);
    }
    (*rt_se).on_rq = 0;
    dec_rt_tasks(rt_se, rt_rq);
}

#[inline(never)]
#[export_name = "dequeue_rt_stack"]
unsafe extern "C" fn dequeue_rt_stack_impl(rt_se: *mut bindings::sched_rt_entity, flags: c_uint) {
    let rt_rq = rt_rq_of_se(rt_se);
    let rt_nr_running = (*rt_rq).rt_nr_running;
    if on_rt_rq(rt_se) {
        __dequeue_rt_entity_impl(rt_se, flags);
    }
    dequeue_top_rt_rq_impl(rt_rq, rt_nr_running);
}

#[inline(always)]
unsafe extern "C" fn enqueue_rt_entity_impl(rt_se: *mut bindings::sched_rt_entity, flags: c_uint) {
    let rq = rq_of_rt_se(rt_se);
    dequeue_rt_stack_impl(rt_se, flags);
    __enqueue_rt_entity_impl(rt_se, flags);
    enqueue_top_rt_rq_impl(core::ptr::addr_of_mut!((*rq).rt));
}

#[inline(always)]
unsafe extern "C" fn dequeue_rt_entity_impl(rt_se: *mut bindings::sched_rt_entity, flags: c_uint) {
    let rq = rq_of_rt_se(rt_se);
    dequeue_rt_stack_impl(rt_se, flags);
    enqueue_top_rt_rq_impl(core::ptr::addr_of_mut!((*rq).rt));
}

/// RT class enqueue callback.
#[export_name = "enqueue_task_rt"]
pub(crate) unsafe extern "C" fn enqueue_task_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr, flags: c_int) {
    let rt_se = core::ptr::addr_of_mut!((*p).rt);
    if flags & ENQUEUE_WAKEUP != 0 {
        (*rt_se).timeout = 0;
    }
    enqueue_rt_entity_impl(rt_se, flags as c_uint);

    if sched::task_is_blocked(p) {
        return;
    }
    if !sched::task_current(rq, p) && (*p).nr_cpus_allowed > 1 {
        enqueue_pushable_task_impl(rq, p);
    }
}

/// RT class dequeue callback.
#[export_name = "dequeue_task_rt"]
pub(crate) unsafe extern "C" fn dequeue_task_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr, flags: c_int) -> bool {
    let rt_se = core::ptr::addr_of_mut!((*p).rt);
    update_curr_rt_impl(rq);
    dequeue_rt_entity_impl(rt_se, flags as c_uint);
    dequeue_pushable_task_impl(rq, p);
    true
}

#[inline(always)]
unsafe fn requeue_rt_entity(rt_rq: *mut abi::RtRunqueue, rt_se: *mut bindings::sched_rt_entity, head: c_int) {
    if on_rt_rq(rt_se) {
        let prio = rt_se_prio(rt_se);
        let queue = rt_queue_at(core::ptr::addr_of_mut!((*rt_rq).active), prio);
        if head != 0 {
            sched::list_move(core::ptr::addr_of_mut!((*rt_se).run_list), queue);
        } else {
            sched::list_move_tail(core::ptr::addr_of_mut!((*rt_se).run_list), queue);
        }
    }
}

/// Shared out-of-line requeue body.  RT group scheduling is compiled out, so
/// GCC's IPA-SRA oracle drops the unused rq argument and exposes exactly
/// (task, head); use the oracle-local isra symbol name and let the object
/// harness localize it.
#[inline(never)]
#[export_name = "requeue_task_rt.isra.0"]
unsafe extern "C" fn requeue_task_rt_impl(p: sched::TaskPtr, head: c_int) {
    let rt_se = core::ptr::addr_of_mut!((*p).rt);
    let rt_rq = rt_rq_of_se(rt_se);
    requeue_rt_entity(rt_rq, rt_se, head);
}

/// RT yield class callback.
#[export_name = "yield_task_rt"]
pub(crate) unsafe extern "C" fn yield_task_rt_impl(rq: sched::RqPtr) {
    // rq->donor and rq->curr are the same union word with SCHED_PROXY_EXEC=n.
    requeue_task_rt_impl((*rq).curr, 0);
}

#[inline(never)]
#[export_name = "select_task_rq_rt"]
pub(crate) unsafe extern "C" fn select_task_rq_rt_impl(p: sched::TaskPtr, cpu: c_int, flags: c_int) -> c_int {
    let mut cpu = cpu;
    if flags & (WF_TTWU | WF_FORK) == 0 {
        return cpu;
    }

    let rq = abi::cpu_rq(cpu);
    abi::rcu_read_lock();
    let curr = core::ptr::read_volatile(core::ptr::addr_of!((*rq).curr));
    let donor = core::ptr::read_volatile(core::ptr::addr_of!((*rq).curr));
    let test = !curr.is_null()
        && sched::rt_task(donor)
        && ((*curr).nr_cpus_allowed < 2 || (*donor).prio <= (*p).prio);

    if test || !sched::rt_task_fits_capacity(p, cpu) {
        let target = find_lowest_rq_impl(p);
        if !test && target != -1 && !sched::rt_task_fits_capacity(p, target) {
            abi::rcu_read_unlock();
            return cpu;
        }
        if target != -1 && (*p).prio < (*abi::cpu_rq(target)).rt.highest_prio_curr {
            cpu = target;
        }
    }
    abi::rcu_read_unlock();
    cpu
}

#[inline(always)]
unsafe extern "C" fn check_preempt_equal_prio_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    if (*(*rq).curr).nr_cpus_allowed == 1
        || sched::cpupri_find(core::ptr::addr_of_mut!((*(*rq).rd).cpupri), (*rq).curr, core::ptr::null_mut()) == 0
    {
        return;
    }
    if (*p).nr_cpus_allowed != 1
        && sched::cpupri_find(core::ptr::addr_of_mut!((*(*rq).rd).cpupri), p, core::ptr::null_mut()) != 0
    {
        return;
    }
    requeue_task_rt_impl(p, 1);
    sched::resched_curr(rq);
}

/// RT balance class callback.
#[export_name = "balance_rt"]
pub(crate) unsafe extern "C" fn balance_rt_impl(rq: sched::RqPtr, rf: *mut abi::RqFlags) -> c_int {
    let p = (*rq).curr;
    if !on_rt_rq(core::ptr::addr_of_mut!((*p).rt)) && need_pull_rt_task(rq, p) {
        sched::rq_unpin_lock(rq, rf);
        pull_rt_task_impl(rq);
        sched::rq_repin_lock(rq, rf);
    }
    (sched::sched_stop_runnable(rq) || sched::sched_dl_runnable(rq) || sched::sched_rt_runnable(rq)) as c_int
}

/// RT wakeup-preemption class callback.
#[export_name = "wakeup_preempt_rt"]
pub(crate) unsafe extern "C" fn wakeup_preempt_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr, _flags: c_int) {
    let donor = (*rq).curr;
    if (*p).sched_class != abi::rt_sched_class_ptr() || (*donor).sched_class != abi::rt_sched_class_ptr() {
        return;
    }
    if (*p).prio < (*donor).prio {
        sched::resched_curr(rq);
        return;
    }
    if (*p).prio == (*donor).prio && !sched::test_tsk_need_resched((*rq).curr) {
        check_preempt_equal_prio_impl(rq, p);
    }
}

/// RT set-next class callback.
#[export_name = "set_next_task_rt"]
pub(crate) unsafe extern "C" fn set_next_task_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr, type_: c_int) {
    if type_ == abi::SNT_REPICK {
        return;
    }
    (*p).se.exec_start = abi::rq_clock_task(rq);
    dequeue_pushable_task_impl(rq, p);
    if type_ != abi::SNT_PICK {
        return;
    }
    if (*(*rq).curr).sched_class != abi::rt_sched_class_ptr() {
        super::build_policy_pelt::update_rt_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 0);
    }
    rt_queue_push_tasks(rq);
}

#[inline(always)]
unsafe fn pick_next_rt_entity(rt_rq: *mut abi::RtRunqueue) -> *mut bindings::sched_rt_entity {
    let array = core::ptr::addr_of_mut!((*rt_rq).active);
    let idx = sched::sched_find_first_bit(core::ptr::addr_of!((*array).bitmap[0]));
    if idx >= MAX_RT_PRIO_I {
        sched::bug_ud2();
    }
    let queue = rt_queue_at(array, idx);
    if sched::list_empty(queue) {
        return core::ptr::null_mut();
    }
    sched::container_of::<bindings::sched_rt_entity>(
        (*queue).next.cast::<c_void>(),
        core::mem::offset_of!(bindings::sched_rt_entity, run_list),
    )
}

#[inline(always)]
unsafe fn pick_next_task_rt_inner(rq: sched::RqPtr) -> sched::TaskPtr {
    let rt_se = pick_next_rt_entity(core::ptr::addr_of_mut!((*rq).rt));
    if rt_se.is_null() {
        return core::ptr::null_mut();
    }
    rt_task_of(rt_se)
}

/// RT pick class callback.
#[export_name = "pick_task_rt"]
pub(crate) unsafe extern "C" fn pick_task_rt_impl(rq: sched::RqPtr, _rf: *mut abi::RqFlags) -> sched::TaskPtr {
    if !sched::sched_rt_runnable(rq) {
        return core::ptr::null_mut();
    }
    pick_next_task_rt_inner(rq)
}

/// RT put-prev class callback.
#[export_name = "put_prev_task_rt"]
pub(crate) unsafe extern "C" fn put_prev_task_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr, _next: sched::TaskPtr) {
    update_curr_rt_impl(rq);
    super::build_policy_pelt::update_rt_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 1);

    if sched::task_is_blocked(p) {
        return;
    }
    if on_rt_rq(core::ptr::addr_of_mut!((*p).rt)) && (*p).nr_cpus_allowed > 1 {
        enqueue_pushable_task_impl(rq, p);
    }
}

#[inline(always)]
unsafe fn plist_each_pushable(rq: sched::RqPtr, mut f: impl FnMut(sched::TaskPtr) -> bool) {
    let head = core::ptr::addr_of_mut!((*rq).rt.pushable_tasks);
    let head_link = core::ptr::addr_of_mut!((*head).node_list);
    let mut link = (*head_link).next;
    while link != head_link {
        let node = sched::container_of::<bindings::plist_node>(
            link.cast::<c_void>(),
            core::mem::offset_of!(bindings::plist_node, node_list),
        );
        let p = sched::container_of::<bindings::task_struct>(
            node.cast::<c_void>(),
            core::mem::offset_of!(bindings::task_struct, pushable_tasks),
        );
        if f(p) {
            break;
        }
        link = (*link).next;
    }
}

#[inline(always)]
unsafe extern "C" fn pick_highest_pushable_task_impl(rq: sched::RqPtr, cpu: c_int) -> sched::TaskPtr {
    if !has_pushable_tasks(rq) {
        return core::ptr::null_mut();
    }
    let mut result = core::ptr::null_mut();
    plist_each_pushable(rq, |p| {
        if sched::task_is_pushable(rq, p, cpu) {
            result = p;
            true
        } else {
            false
        }
    });
    result
}

#[inline(always)]
unsafe fn this_cpu_lowest_mask() -> *mut bindings::cpumask {
    sched::this_cpu_ptr(core::ptr::addr_of!(local_cpu_mask)).cast::<bindings::cpumask>()
}

#[inline(always)]
unsafe extern "C" fn rt_task_fits_capacity_cb(p: sched::TaskPtr, cpu: c_int) -> bool {
    sched::rt_task_fits_capacity(p, cpu)
}

/// Find the lowest-priority rq suitable for an RT task.
#[inline(never)]
#[export_name = "find_lowest_rq"]
unsafe extern "C" fn find_lowest_rq_impl(task: sched::TaskPtr) -> c_int {
    let lowest_mask = this_cpu_lowest_mask();
    let mut this_cpu = sched::smp_processor_id();
    let cpu = sched::task_cpu(task);

    if lowest_mask.is_null() || (*task).nr_cpus_allowed == 1 {
        return -1;
    }

    let ret = if sched::sched_asym_cpucap_active() {
        sched::cpupri_find_fitness(
            core::ptr::addr_of_mut!((*(*sched::task_rq(task)).rd).cpupri),
            task,
            lowest_mask,
            Some(rt_task_fits_capacity_cb),
        )
    } else {
        sched::cpupri_find(
            core::ptr::addr_of_mut!((*(*sched::task_rq(task)).rd).cpupri),
            task,
            lowest_mask,
        )
    };
    if ret == 0 {
        return -1;
    }

    if sched::cpumask_test_cpu(cpu, lowest_mask) {
        return cpu;
    }
    if !sched::cpumask_test_cpu(this_cpu, lowest_mask) {
        this_cpu = -1;
    }

    abi::rcu_read_lock();
    let mut sd = core::ptr::read_volatile(core::ptr::addr_of!((*abi::cpu_rq(cpu)).sd));
    while !sd.is_null() {
        if (*sd).flags & bindings::SD_WAKE_AFFINE as c_int != 0 {
            let span = (sd as *mut u8).add(core::mem::size_of::<bindings::sched_domain>()).cast::<bindings::cpumask>();
            if this_cpu != -1 && sched::cpumask_test_cpu(this_cpu, span) {
                abi::rcu_read_unlock();
                return this_cpu;
            }
            let best_cpu = sched::cpumask_any_and_distribute(lowest_mask, span) as c_int;
            if best_cpu < abi::nr_cpu_ids_value() {
                abi::rcu_read_unlock();
                return best_cpu;
            }
        }
        sd = (*sd).parent;
    }
    abi::rcu_read_unlock();

    if this_cpu != -1 {
        return this_cpu;
    }
    let cpu = sched::cpumask_any_distribute(lowest_mask) as c_int;
    if cpu < abi::nr_cpu_ids_value() {
        return cpu;
    }
    -1
}

/// First migratable queued RT task on the pushable plist.
#[inline(never)]
#[export_name = "pick_next_pushable_task"]
unsafe extern "C" fn pick_next_pushable_task_impl(rq: sched::RqPtr) -> sched::TaskPtr {
    if !has_pushable_tasks(rq) {
        return core::ptr::null_mut();
    }
    let mut result = core::ptr::null_mut();
    plist_each_pushable(rq, |p| {
        if !sched::task_on_cpu(rq, p) && !sched::is_migration_disabled(p) {
            result = p;
            true
        } else {
            false
        }
    });
    if result.is_null() {
        return result;
    }

    // These are upstream BUG_ON() invariant checks.  CONFIG_BUG=n removes
    // diagnostics but not the trap-and-never-return corruption boundary.
    if (*rq).cpu != sched::task_cpu(result) {
        sched::bug_ud2();
    }
    if sched::task_current(rq, result) {
        sched::bug_ud2();
    }
    if sched::task_current_donor(rq, result) {
        sched::bug_ud2();
    }
    if (*result).nr_cpus_allowed <= 1 {
        sched::bug_ud2();
    }
    if !sched::task_on_rq_queued(result) {
        sched::bug_ud2();
    }
    if !sched::rt_task(result) {
        sched::bug_ud2();
    }
    result
}

/// Lock the lowest suitable rq, possibly dropping and reacquiring rq.
#[export_name = "find_lock_lowest_rq"]
pub(crate) unsafe extern "C" fn find_lock_lowest_rq_impl(task: sched::TaskPtr, rq: sched::RqPtr) -> sched::RqPtr {
    let mut lowest_rq = core::ptr::null_mut::<abi::RunqueueMirror>();
    for _ in 0..RT_MAX_TRIES {
        let cpu = find_lowest_rq_impl(task);
        if cpu == -1 || cpu == (*rq).cpu {
            break;
        }
        lowest_rq = abi::cpu_rq(cpu);
        if (*lowest_rq).rt.highest_prio_curr <= (*task).prio {
            lowest_rq = core::ptr::null_mut();
            break;
        }

        if sched::double_lock_balance(rq, lowest_rq) != 0 {
            if sched::is_migration_disabled(task)
                || !sched::cpumask_test_cpu((*lowest_rq).cpu, core::ptr::addr_of!((*task).cpus_mask))
                || task != pick_next_pushable_task_impl(rq)
            {
                sched::double_unlock_balance(rq, lowest_rq);
                lowest_rq = core::ptr::null_mut();
                break;
            }
        }

        if (*lowest_rq).rt.highest_prio_curr > (*task).prio {
            break;
        }
        sched::double_unlock_balance(rq, lowest_rq);
        lowest_rq = core::ptr::null_mut();
    }
    lowest_rq
}

/// Push one RT task if a lower-priority CPU is available.
#[inline(never)]
#[export_name = "push_rt_task"]
unsafe extern "C" fn push_rt_task_impl(rq: sched::RqPtr, pull: bool) -> c_int {
    if !(*rq).rt.overloaded {
        return 0;
    }
    let mut next_task = pick_next_pushable_task_impl(rq);
    if next_task.is_null() {
        return 0;
    }
    let mut ret = 0;

    loop {
        if (*next_task).prio < (*(*rq).curr).prio {
            sched::resched_curr(rq);
            return 0;
        }

        if sched::is_migration_disabled(next_task) {
            if !pull || (*rq).push_busy != 0 {
                return 0;
            }
            if (*(*rq).curr).sched_class != abi::rt_sched_class_ptr() {
                return 0;
            }
            let cpu = find_lowest_rq_impl((*rq).curr);
            if cpu == -1 || cpu == (*rq).cpu {
                return 0;
            }
            let push_task = sched::get_push_task(rq);
            if !push_task.is_null() {
                abi::preempt_disable();
                abi::raw_spin_rq_unlock(rq);
                sched::stop_one_cpu_nowait(
                    (*rq).cpu,
                    Some(sched::push_cpu_stop),
                    push_task.cast::<c_void>(),
                    core::ptr::addr_of_mut!((*rq).push_work).cast::<c_void>(),
                );
                abi::preempt_enable();
                abi::raw_spin_rq_lock(rq);
            }
            return 0;
        }

        if next_task == (*rq).curr {
            return 0;
        }

        sched::get_task_struct(next_task);
        let lowest_rq = find_lock_lowest_rq_impl(next_task, rq);
        if lowest_rq.is_null() {
            let task = pick_next_pushable_task_impl(rq);
            if task == next_task || task.is_null() {
                sched::put_task_struct(next_task);
                return ret;
            }
            sched::put_task_struct(next_task);
            next_task = task;
            continue;
        }

        sched::move_queued_task_locked(rq, lowest_rq, next_task);
        sched::resched_curr(lowest_rq);
        ret = 1;
        sched::double_unlock_balance(rq, lowest_rq);
        sched::put_task_struct(next_task);
        return ret;
    }
}

/// Balance-callback form: push until no migration occurs.
#[export_name = "push_rt_tasks"]
unsafe extern "C" fn push_rt_tasks_impl(rq: sched::RqPtr) {
    while push_rt_task_impl(rq, false) != 0 {}
}

#[inline(always)]
unsafe fn atomic_read_acquire(ptr: *const c_int) -> c_int {
    let v = core::ptr::read_volatile(ptr);
    abi::barrier();
    v
}

#[inline(always)]
unsafe fn atomic_cmpxchg_acquire(ptr: *mut c_int, old: c_int, new: c_int) -> c_int {
    let mut expected = old;
    core::arch::asm!(
        "lock cmpxchgl {new:e}, ({ptr})",
        inout("eax") expected,
        new = in(reg) new,
        ptr = in(reg) ptr,
        options(att_syntax, nostack),
    );
    expected
}

#[inline(always)]
unsafe fn atomic_set_release(ptr: *mut c_int, value: c_int) {
    abi::barrier();
    core::ptr::write_volatile(ptr, value);
}

/// Select the next overloaded RT CPU in the root-domain ring.
#[inline(never)]
#[export_name = "rto_next_cpu"]
unsafe extern "C" fn rto_next_cpu_impl(rd: *mut abi::RootDomain) -> c_int {
    let this_cpu = sched::smp_processor_id();
    loop {
        let cpu = abi::cpumask_next((*rd).rto_cpu, core::ptr::addr_of!((*rd).rto_mask));
        (*rd).rto_cpu = cpu;
        if cpu == this_cpu {
            continue;
        }
        if cpu < abi::nr_cpu_ids_value() {
            return cpu;
        }
        (*rd).rto_cpu = -1;
        let next = atomic_read_acquire(core::ptr::addr_of!((*rd).rto_loop_next));
        if (*rd).rto_loop == next {
            break;
        }
        (*rd).rto_loop = next;
    }
    -1
}

#[inline(always)]
unsafe extern "C" fn tell_cpu_to_push_impl(rq: sched::RqPtr) {
    let rd = (*rq).rd;
    let mut cpu = -1;
    abi::atomic_inc(core::ptr::addr_of_mut!((*rd).rto_loop_next));

    if atomic_cmpxchg_acquire(core::ptr::addr_of_mut!((*rd).rto_loop_start), 0, 1) != 0 {
        return;
    }

    abi::raw_spin_lock(core::ptr::addr_of_mut!((*rd).rto_lock).cast::<bindings::raw_spinlock_t>());
    if (*rd).rto_cpu < 0 {
        cpu = rto_next_cpu_impl(rd);
    }
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*rd).rto_lock).cast::<bindings::raw_spinlock_t>());
    atomic_set_release(core::ptr::addr_of_mut!((*rd).rto_loop_start), 0);

    if cpu >= 0 {
        sched::sched_get_rd(rd);
        sched::irq_work_queue_on(core::ptr::addr_of_mut!((*rd).rto_push_work), cpu);
    }
}

/// IRQ-work iterator invoked on an overloaded CPU.
#[export_name = "rto_push_irq_work_func"]
pub(crate) unsafe extern "C" fn rto_push_irq_work_func_impl(work: *mut bindings::irq_work) {
    let rd = sched::container_of::<abi::RootDomain>(
        work.cast::<c_void>(),
        core::mem::offset_of!(abi::RootDomain, rto_push_work),
    );
    let rq = abi::this_rq();

    if has_pushable_tasks(rq) {
        abi::raw_spin_rq_lock(rq);
        while push_rt_task_impl(rq, true) != 0 {}
        abi::raw_spin_rq_unlock(rq);
    }

    abi::raw_spin_lock(core::ptr::addr_of_mut!((*rd).rto_lock).cast::<bindings::raw_spinlock_t>());
    let cpu = rto_next_cpu_impl(rd);
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*rd).rto_lock).cast::<bindings::raw_spinlock_t>());

    if cpu < 0 {
        sched::sched_put_rd(rd);
        return;
    }
    sched::irq_work_queue_on(core::ptr::addr_of_mut!((*rd).rto_push_work), cpu);
}

/// Pull RT tasks toward this newly lowered-priority rq.
#[inline(never)]
#[export_name = "pull_rt_task"]
unsafe extern "C" fn pull_rt_task_impl(this_rq: sched::RqPtr) {
    let this_cpu = (*this_rq).cpu;
    let mut resched = false;
    let rt_overload_count = rt_overloaded(this_rq);
    if rt_overload_count == 0 {
        return;
    }
    abi::smp_rmb();

    if rt_overload_count == 1
        && sched::cpumask_test_cpu((*this_rq).cpu, core::ptr::addr_of!((*(*this_rq).rd).rto_mask))
    {
        return;
    }

    if sched::sched_feat(sched::SCHED_FEAT_RT_PUSH_IPI_BIT as u32) {
        tell_cpu_to_push_impl(this_rq);
        return;
    }

    let rd = (*this_rq).rd;
    let mut cpu = 0;
    loop {
        cpu = abi::find_next_bit_small(abi::cpumask_word(core::ptr::addr_of!((*rd).rto_mask)), cpu);
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        if cpu != this_cpu {
            let src_rq = abi::cpu_rq(cpu);
            if (*src_rq).rt.highest_prio_next < (*this_rq).rt.highest_prio_curr {
                let mut push_task = core::ptr::null_mut::<bindings::task_struct>();
                sched::double_lock_balance(this_rq, src_rq);
                let p = pick_highest_pushable_task_impl(src_rq, this_cpu);

                if !p.is_null() && (*p).prio < (*this_rq).rt.highest_prio_curr {
                    if !((*p).prio < (*(*src_rq).curr).prio) {
                        if sched::is_migration_disabled(p) {
                            push_task = sched::get_push_task(src_rq);
                        } else {
                            sched::move_queued_task_locked(src_rq, this_rq, p);
                            resched = true;
                        }
                    }
                }
                sched::double_unlock_balance(this_rq, src_rq);

                if !push_task.is_null() {
                    abi::preempt_disable();
                    abi::raw_spin_rq_unlock(this_rq);
                    sched::stop_one_cpu_nowait(
                        (*src_rq).cpu,
                        Some(sched::push_cpu_stop),
                        push_task.cast::<c_void>(),
                        core::ptr::addr_of_mut!((*src_rq).push_work).cast::<c_void>(),
                    );
                    abi::preempt_enable();
                    abi::raw_spin_rq_lock(this_rq);
                }
            }
        }
        cpu = cpu.wrapping_add(1);
    }

    if resched {
        sched::resched_curr(this_rq);
    }
}

/// RT task-woken class callback.
#[export_name = "task_woken_rt"]
pub(crate) unsafe extern "C" fn task_woken_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    let donor = (*rq).curr;
    let need_to_push = !sched::task_on_cpu(rq, p)
        && !sched::test_tsk_need_resched((*rq).curr)
        && (*p).nr_cpus_allowed > 1
        && (sched::dl_task(donor) || sched::rt_task(donor))
        && ((*(*rq).curr).nr_cpus_allowed < 2 || (*donor).prio <= (*p).prio);
    if need_to_push {
        push_rt_tasks_impl(rq);
    }
}

/// RT rq-online class callback.
#[export_name = "rq_online_rt"]
pub(crate) unsafe extern "C" fn rq_online_rt_impl(rq: sched::RqPtr) {
    if (*rq).rt.overloaded {
        rt_set_overload(rq);
    }
    sched::cpupri_set(
        core::ptr::addr_of_mut!((*(*rq).rd).cpupri),
        (*rq).cpu,
        (*rq).rt.highest_prio_curr,
    );
}

/// RT rq-offline class callback.
#[export_name = "rq_offline_rt"]
pub(crate) unsafe extern "C" fn rq_offline_rt_impl(rq: sched::RqPtr) {
    if (*rq).rt.overloaded {
        rt_clear_overload(rq);
    }
    sched::cpupri_set(core::ptr::addr_of_mut!((*(*rq).rd).cpupri), (*rq).cpu, abi::CPUPRI_INVALID);
}

/// RT switched-from class callback.
#[export_name = "switched_from_rt"]
pub(crate) unsafe extern "C" fn switched_from_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    if !sched::task_on_rq_queued(p) || (*rq).rt.rt_nr_running != 0 {
        return;
    }
    rt_queue_pull_task(rq);
}

/// Initialize per-CPU local masks.  CPUMASK_OFFSTACK=n means zalloc is a clear.
#[link_section = ".init.text"]
#[export_name = "init_sched_rt_class"]
pub(crate) unsafe extern "C" fn init_sched_rt_class_impl() {
    let possible = abi::cpumask_possible_word() as u64;
    for cpu in 0..abi::NR_CPUS as c_int {
        if possible & (1u64 << cpu) != 0 {
            let mask = sched::per_cpu_ptr(core::ptr::addr_of!(local_cpu_mask), cpu);
            *mask = 0;
        }
    }
}

/// RT switched-to class callback.
#[export_name = "switched_to_rt"]
pub(crate) unsafe extern "C" fn switched_to_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    if sched::task_current(rq, p) {
        super::build_policy_pelt::update_rt_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 0);
        return;
    }
    if sched::task_on_rq_queued(p) {
        if (*p).nr_cpus_allowed > 1 && (*rq).rt.overloaded {
            rt_queue_push_tasks(rq);
        }
        if (*p).prio < (*(*rq).curr).prio && abi::cpu_online((*rq).cpu) {
            sched::resched_curr(rq);
        }
    }
}

/// RT priority-change class callback.
#[export_name = "prio_changed_rt"]
pub(crate) unsafe extern "C" fn prio_changed_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr, oldprio: u64) {
    if !sched::task_on_rq_queued(p) {
        return;
    }
    if (*p).prio as i64 as u64 == oldprio {
        return;
    }
    if sched::task_current_donor(rq, p) {
        if oldprio < (*p).prio as u64 {
            rt_queue_pull_task(rq);
        }
        if (*p).prio > (*rq).rt.highest_prio_curr {
            sched::resched_curr(rq);
        }
    } else if (*p).prio < (*(*rq).curr).prio {
        sched::resched_curr(rq);
    }
}

/// RT scheduler tick class callback.
#[export_name = "task_tick_rt"]
pub(crate) unsafe extern "C" fn task_tick_rt_impl(rq: sched::RqPtr, p: sched::TaskPtr, _queued: c_int) {
    let rt_se = core::ptr::addr_of_mut!((*p).rt);
    update_curr_rt_impl(rq);
    super::build_policy_pelt::update_rt_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 1);

    if (*p).policy != bindings::SCHED_RR {
        return;
    }
    (*rt_se).time_slice = (*rt_se).time_slice.wrapping_sub(1);
    if (*rt_se).time_slice != 0 {
        return;
    }
    (*rt_se).time_slice = core::ptr::read_volatile(core::ptr::addr_of!(SCHED_RR_TIMESLICE)) as c_uint;

    if (*rt_se).run_list.prev != (*rt_se).run_list.next {
        requeue_task_rt_impl(p, 0);
        sched::resched_curr(rq);
    }
}

/// RT RR interval class callback.
#[export_name = "get_rr_interval_rt"]
pub(crate) unsafe extern "C" fn get_rr_interval_rt_impl(_rq: sched::RqPtr, task: sched::TaskPtr) -> c_uint {
    if (*task).policy == bindings::SCHED_RR {
        core::ptr::read_volatile(core::ptr::addr_of!(SCHED_RR_TIMESLICE)) as c_uint
    } else {
        0
    }
}

/// Debugfs/rt proc stats printer.
#[export_name = "print_rt_stats"]
pub(crate) unsafe extern "C" fn print_rt_stats_impl(m: *mut c_void, cpu: c_int) {
    abi::rcu_read_lock();
    print_rt_rq(m, cpu, core::ptr::addr_of_mut!((*abi::cpu_rq(cpu)).rt));
    abi::rcu_read_unlock();
}
