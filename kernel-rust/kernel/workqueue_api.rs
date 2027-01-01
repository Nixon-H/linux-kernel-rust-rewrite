// SPDX-License-Identifier: GPL-2.0
//! Queueing, cancellation, disable/enable, flushing, and public workqueue API
//! logic for the Linux 7.3.7 workqueue port.

use kernel::bindings;
use kernel::prelude::export;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

use crate::workqueue_abi::*;
use crate::workqueue_pwq::{pwq_dec_nr_in_flight, get_pwq};
use crate::workqueue_pool::{find_worker_executing_work_exact, move_linked_works_exact};

#[inline(always)]
unsafe fn raw_spin_lock_irq_pool(pool: *mut WorkerPool) {
    // SAFETY: valid pool storage and upstream locking contract.
    unsafe {
        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
    }
}

#[inline(always)]
unsafe fn raw_spin_unlock_irq_pool(pool: *mut WorkerPool) {
    // SAFETY: valid pool storage and upstream locking contract.
    unsafe {
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
    }
}

/// Non-PREEMPT_RCU upstream helper: identify the current workqueue worker.
#[inline(never)]
#[export_name = "current_wq_worker"]
pub(crate) unsafe extern "C" fn current_wq_worker_exact() -> *mut Worker {
    let current = current_exact();
    // SAFETY: current is always valid in kernel context. kthread_data() is only
    // called for PF_WQ_WORKER tasks exactly as upstream.
    unsafe {
        if in_task() && ((*current).flags & PF_WQ_WORKER) != 0 {
            bindings::kthread_data(current).cast::<Worker>()
        } else {
            core::ptr::null_mut()
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn current_wq_worker() -> *mut Worker {
    // SAFETY: exact helper call contract.
    unsafe { current_wq_worker_exact() }
}

#[inline(never)]
#[export_name = "get_work_pool"]
pub(crate) unsafe extern "C" fn get_work_pool_exact(work: *mut bindings::work_struct) -> *mut WorkerPool {
    // SAFETY: valid work storage.  RCU or wq_pool_mutex protection is the
    // upstream caller contract.
    unsafe {
        let data = atomic_long_read_exact(core::ptr::addr_of!((*work).data));
        if data & WORK_STRUCT_PWQ != 0 {
            return (*work_struct_pwq(data)).pool;
        }
        let pool_id = (data >> WORK_OFFQ_POOL_SHIFT) as u32;
        if pool_id == WORK_OFFQ_POOL_NONE as u32 {
            return core::ptr::null_mut();
        }
        bindings::idr_find(core::ptr::addr_of_mut!(WORKER_POOL_IDR), pool_id as c_ulong).cast::<WorkerPool>()
    }
}

#[inline(always)]
pub(crate) unsafe fn get_work_pool(work: *mut bindings::work_struct) -> *mut WorkerPool {
    // SAFETY: exact helper call contract.
    unsafe { get_work_pool_exact(work) }
}

pub(crate) unsafe fn unbound_pwq_slot(wq: *mut WorkqueueStruct, cpu: c_int) -> *mut *mut PoolWorkqueue {
    if cpu >= 0 {
        // SAFETY: cpu is valid in every upstream unbound-pwq query.
        unsafe { per_cpu_ptr_exact((*wq).cpu_pwq, cpu) }
    } else {
        core::ptr::addr_of_mut!((*wq).dfl_pwq)
    }
}

pub(crate) unsafe fn unbound_pwq(wq: *mut WorkqueueStruct, cpu: c_int) -> *mut PoolWorkqueue {
    // SAFETY: RCU or upstream write-side protection is supplied by the caller;
    // on x86 the dereference is a single-copy read.
    unsafe { read_once(unbound_pwq_slot(wq, cpu).cast_const()) }
}

pub(crate) unsafe fn unbound_effective_cpumask(wq: *mut WorkqueueStruct) -> *mut bindings::cpumask {
    // SAFETY: valid wq/pwq/attrs chain under upstream locking.
    unsafe {
        let attrs = (*(*unbound_pwq(wq, -1)).pool).attrs;
        core::ptr::addr_of_mut!((*attrs).__pod_cpumask).cast::<bindings::cpumask>()
    }
}

pub(crate) unsafe fn for_each_pwq_first(wq: *mut WorkqueueStruct) -> *mut bindings::list_head {
    // SAFETY: valid RCU list head under caller read/write synchronization.
    unsafe { read_once(core::ptr::addr_of!((*wq).pwqs.next)) }
}

pub(crate) unsafe fn pwq_from_pwqs_node(node: *mut bindings::list_head) -> *mut PoolWorkqueue {
    container_of!(node, PoolWorkqueue, pwqs_node)
}

pub(crate) unsafe fn pwq_is_empty(pwq: *mut PoolWorkqueue) -> bool {
    // SAFETY: valid pwq storage under pool lock or destruction serialization.
    unsafe {
        (*pwq).nr_active == 0 && list_empty(core::ptr::addr_of!((*pwq).inactive_works))
    }
}

#[inline(never)]
#[export_name = "insert_work"]
pub(crate) unsafe extern "C" fn insert_work_exact(
    pwq: *mut PoolWorkqueue,
    work: *mut bindings::work_struct,
    head: *mut bindings::list_head,
    extra_flags: c_uint,
) {
    // SAFETY: caller owns PENDING and holds pwq->pool->lock, exactly upstream.
    unsafe {
        set_work_pwq(work, pwq, extra_flags as c_ulong);
        list_add_tail(core::ptr::addr_of_mut!((*work).entry), head);
        get_pwq(pwq);
    }
}

#[inline(always)]
pub(crate) unsafe fn insert_work(
    pwq: *mut PoolWorkqueue,
    work: *mut bindings::work_struct,
    head: *mut bindings::list_head,
    extra_flags: c_uint,
) {
    // SAFETY: exact helper call contract.
    unsafe {
        insert_work_exact(pwq, work, head, extra_flags);
    }
}

#[inline(always)]
pub(crate) unsafe fn is_chained_work(wq: *mut WorkqueueStruct) -> bool {
    // SAFETY: current worker state is stable for the current worker itself.
    unsafe {
        let worker = current_wq_worker();
        !worker.is_null() && !(*worker).current_pwq.is_null() && (*(*worker).current_pwq).wq == wq
    }
}

pub(crate) unsafe fn wq_select_unbound_cpu(cpu: c_int) -> c_int {
    // SAFETY: all cpumasks are static valid storage.  This preserves the
    // upstream small-mask scan followed by the exact dynamic wrap fallback.
    unsafe {
        if !read_once(core::ptr::addr_of!(WQ_DEBUG_FORCE_RR_CPU)) {
            if cpumask_test_cpu_exact(cpu, cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK))) {
                return cpu;
            }
        } else if print_once_byte(core::ptr::addr_of_mut!(ALREADY_DONE_5)) {
            bindings::_printk(b"\x014workqueue: round-robin CPU selection forced, expect performance impact\n\0".as_ptr().cast());
        }

        let mut new_cpu = this_cpu_wq_rr_cpu_last_read();
        new_cpu = cpumask_next_and_wrap_exact(
            new_cpu,
            cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK)),
            cpu_online_mask_ptr(),
        ) as c_int;
        if (new_cpu as c_uint) < nr_cpu_ids_read() {
            this_cpu_wq_rr_cpu_last_write(new_cpu);
            new_cpu
        } else {
            cpu
        }
    }
}

/// Exact `clear_pending_if_disabled` local helper.
#[inline(never)]
#[export_name = "clear_pending_if_disabled"]
pub(crate) unsafe extern "C" fn clear_pending_if_disabled_exact(work: *mut bindings::work_struct) -> bool {
    // SAFETY: caller owns or is racing for PENDING in upstream's interrupt-off
    // queueing protocol.
    unsafe {
        let data = core::ptr::read(work_data_bits(work));
        if (data & WORK_STRUCT_PWQ) != 0 || (data & WORK_OFFQ_DISABLE_MASK) == 0 {
            return false;
        }
        let mut offqd = WorkOffqData::default();
        work_offqd_unpack(core::ptr::addr_of_mut!(offqd), data);
        set_work_pool_and_clear_pending(work, offqd.pool_id as c_int, work_offqd_pack_flags(core::ptr::addr_of!(offqd)));
        true
    }
}

#[inline(always)]
pub(crate) unsafe fn clear_pending_if_disabled(work: *mut bindings::work_struct) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { clear_pending_if_disabled_exact(work) }
}

/// Queue work after PENDING has already been claimed and IRQs are disabled.
#[inline(never)]
#[export_name = "__queue_work"]
pub(crate) unsafe extern "C" fn queue_work_core(cpu: c_int, wq: *mut WorkqueueStruct, work: *mut bindings::work_struct) {
    let mut cpu = cpu;
    let req_cpu = cpu;
    let mut wake_task: *mut bindings::task_struct = core::ptr::null_mut();

    // SAFETY: exact upstream `__queue_work` control/data flow.  The caller owns
    // PENDING with IRQs disabled; RCU protects pool/pwq lifetime and the pool
    // lock selected below is held across insertion.
    unsafe {
        if ((*wq).flags & __WQ_DEPRECATED) != 0 && print_once_byte(core::ptr::addr_of_mut!(ALREADY_DONE_6)) {
            bindings::_printk(b"\x014workqueue: work func %ps enqueued on deprecated workqueue. Use system_{percpu|dfl}_wq instead.\n\0".as_ptr().cast(), (*work).func);
        }

        if ((*wq).flags & (__WQ_DESTROYING | __WQ_DRAINING)) != 0 && !is_chained_work(wq) {
            let data = core::ptr::read(work_data_bits(work));
            let mut offqd = WorkOffqData::default();
            work_offqd_unpack(core::ptr::addr_of_mut!(offqd), data);
            set_work_pool_and_clear_pending(
                work,
                offqd.pool_id as c_int,
                work_offqd_pack_flags(core::ptr::addr_of!(offqd)),
            );
            return;
        }

        rcu_read_lock();
        let mut pwq: *mut PoolWorkqueue;
        let mut pool: *mut WorkerPool;
        loop {
            if req_cpu == WORK_CPU_UNBOUND {
                if ((*wq).flags & WQ_UNBOUND) != 0 {
                    cpu = wq_select_unbound_cpu(raw_smp_processor_id_exact());
                } else {
                    cpu = raw_smp_processor_id_exact();
                }
            }

            pwq = read_once(per_cpu_ptr_exact((*wq).cpu_pwq, cpu).cast_const());
            pool = (*pwq).pool;

            let last_pool = get_work_pool(work);
            if !last_pool.is_null() && last_pool != pool && ((*wq).flags & __WQ_ORDERED) == 0 {
                bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*last_pool).lock));
                let worker = find_worker_executing_work_exact(last_pool, work);
                if !worker.is_null() && (*(*worker).current_pwq).wq == wq {
                    pwq = (*worker).current_pwq;
                    pool = (*pwq).pool;
                    /* last_pool == pool and its lock remains held */
                } else {
                    bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*last_pool).lock));
                    bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*pool).lock));
                }
            } else {
                bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*pool).lock));
            }

            if (*pwq).refcnt == 0 {
                if ((*wq).flags & WQ_UNBOUND) != 0 {
                    bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*pool).lock));
                    cpu_relax_exact();
                    continue;
                }
                /* WARN_ONCE has no diagnostic surface with CONFIG_BUG=n. */
            }
            break;
        }

        if !list_empty(core::ptr::addr_of!((*work).entry)) {
            bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*pool).lock));
            if !wake_task.is_null() {
                bindings::wake_up_process(wake_task);
            }
            rcu_read_unlock();
            return;
        }

        let inflight = array_ptr_exact(core::ptr::addr_of_mut!((*pwq).nr_in_flight).cast::<c_int>(), (*pwq).work_color as usize);
        *inflight = (*inflight).wrapping_add(1);
        let mut work_flags = work_color_to_flags((*pwq).work_color);

        if list_empty(core::ptr::addr_of!((*pwq).inactive_works)) && pwq_tryinc_nr_active_impl(pwq, false) {
            if list_empty(core::ptr::addr_of!((*pool).worklist)) {
                (*pool).last_progress_ts = jiffies_read();
            }
            insert_work(pwq, work, core::ptr::addr_of_mut!((*pool).worklist), work_flags);
            let _ = kick_pool_pick_pub(pool, core::ptr::addr_of_mut!(wake_task));
        } else {
            work_flags |= WORK_STRUCT_INACTIVE as c_uint;
            insert_work(pwq, work, core::ptr::addr_of_mut!((*pwq).inactive_works), work_flags);
        }

        bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*pool).lock));
        if !wake_task.is_null() {
            bindings::wake_up_process(wake_task);
        }
        rcu_read_unlock();
    }
}

// These two are supplied by the pool module but used on the queueing hot path.
use crate::workqueue_pool::kick_pool_pick_pub;
use crate::workqueue_pwq::pwq_tryinc_nr_active_impl;

/// Queue work on a specific CPU.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn queue_work_on(
    cpu: c_int,
    wq: *mut bindings::workqueue_struct,
    work: *mut bindings::work_struct,
) -> bool {
    let wq = wq.cast::<WorkqueueStruct>();
    let mut ret = false;
    // SAFETY: exact upstream queueing protocol — IRQ-off PENDING claim followed
    // by queue insertion while the bit owner is stable.
    unsafe {
        let irq_flags = local_irq_save_exact();
        if !bit_test_and_set_locked(WORK_STRUCT_PENDING_BIT, work_data_bits(work))
            && !clear_pending_if_disabled(work)
        {
            queue_work_core(cpu, wq, work);
            ret = true;
        }
        local_irq_restore_exact(irq_flags);
    }
    ret
}

pub(crate) unsafe fn select_numa_node_cpu(node: c_int) -> c_int {
    if node < 0 || node >= MAX_NUMNODES || !node_online_exact(node) {
        return WORK_CPU_UNBOUND;
    }
    let cpu = raw_smp_processor_id_exact();
    if node == cpu_to_node_exact(cpu) {
        return cpu;
    }
    // SAFETY: node zero is the only active node in this configuration; its
    // cpumask is cpu_online_mask exactly as asm-generic topology defines it.
    unsafe {
        let cpu = cpumask_any_and_exact(cpumask_of_node_exact(node), cpu_online_mask_ptr());
        if cpu < nr_cpu_ids_read() { cpu as c_int } else { WORK_CPU_UNBOUND }
    }
}

/// Queue work on a CPU selected by NUMA node.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn queue_work_node(
    node: c_int,
    wq: *mut bindings::workqueue_struct,
    work: *mut bindings::work_struct,
) -> bool {
    let wq = wq.cast::<WorkqueueStruct>();
    let mut ret = false;
    // SAFETY: exact upstream IRQ-off PENDING claim and node CPU selection.
    unsafe {
        let irq_flags = local_irq_save_exact();
        if !bit_test_and_set_locked(WORK_STRUCT_PENDING_BIT, work_data_bits(work))
            && !clear_pending_if_disabled(work)
        {
            let cpu = select_numa_node_cpu(node);
            queue_work_core(cpu, wq, work);
            ret = true;
        }
        local_irq_restore_exact(irq_flags);
    }
    ret
}

/// Delayed-work timer callback.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn delayed_work_timer_fn(t: *mut bindings::timer_list) {
    // SAFETY: timer callback contract supplies the embedded timer of delayed_work.
    unsafe {
        let dwork = container_of!(t, bindings::delayed_work, timer);
        queue_work_core((*dwork).cpu as c_int, (*dwork).wq.cast::<WorkqueueStruct>(), core::ptr::addr_of_mut!((*dwork).work));
    }
}

#[inline(never)]
#[export_name = "__queue_delayed_work"]
pub(crate) unsafe extern "C" fn queue_delayed_work_core(
    cpu: c_int,
    wq: *mut WorkqueueStruct,
    dwork: *mut bindings::delayed_work,
    delay: c_ulong,
) {
    // SAFETY: caller owns PENDING and IRQs are disabled, exactly upstream.
    unsafe {
        let timer = core::ptr::addr_of_mut!((*dwork).timer);
        if delay == 0 {
            queue_work_core(cpu, wq, core::ptr::addr_of_mut!((*dwork).work));
            return;
        }
        (*dwork).wq = wq.cast::<bindings::workqueue_struct>();
        (*dwork).cpu = cpu;
        (*timer).expires = jiffies_read().wrapping_add(delay);
        if housekeeping_enabled(HK_TYPE_TIMER) {
            let mut cpu = smp_processor_id_exact();
            if !housekeeping_test_cpu(cpu, HK_TYPE_TIMER) {
                cpu = housekeeping_any_cpu(HK_TYPE_TIMER);
            }
            bindings::add_timer_on(timer, cpu);
        } else if cpu == WORK_CPU_UNBOUND {
            bindings::add_timer_global(timer);
        } else {
            bindings::add_timer_on(timer, cpu);
        }
    }
}

/// Queue delayed work on a specific CPU.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn queue_delayed_work_on(
    cpu: c_int,
    wq: *mut bindings::workqueue_struct,
    dwork: *mut bindings::delayed_work,
    delay: c_ulong,
) -> bool {
    let mut ret = false;
    // SAFETY: exact upstream IRQ-off delayed queueing protocol.
    unsafe {
        let work = core::ptr::addr_of_mut!((*dwork).work);
        let irq_flags = local_irq_save_exact();
        if !bit_test_and_set_locked(WORK_STRUCT_PENDING_BIT, work_data_bits(work))
            && !clear_pending_if_disabled(work)
        {
            queue_delayed_work_core(cpu, wq.cast::<WorkqueueStruct>(), dwork, delay);
            ret = true;
        }
        local_irq_restore_exact(irq_flags);
    }
    ret
}

/// Modify or queue delayed work.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn mod_delayed_work_on(
    cpu: c_int,
    wq: *mut bindings::workqueue_struct,
    dwork: *mut bindings::delayed_work,
    delay: c_ulong,
) -> bool {
    // SAFETY: exact upstream cancel/requeue composition; the returned bool is
    // whether the timer had been pending.
    unsafe {
        let work = core::ptr::addr_of_mut!((*dwork).work);
        let mut irq_flags: c_ulong = 0;
        let ret = work_grab_pending(work, WORK_CANCEL_DELAYED, core::ptr::addr_of_mut!(irq_flags));
        if !clear_pending_if_disabled(work) {
            queue_delayed_work_core(cpu, wq.cast::<WorkqueueStruct>(), dwork, delay);
        }
        local_irq_restore_exact(irq_flags);
        ret
    }
}

/// Queue work after an RCU grace period.
#[inline(never)]
#[export_name = "rcu_work_rcufn"]
pub(crate) unsafe extern "C" fn rcu_work_rcufn(rcu: *mut bindings::callback_head) {
    // SAFETY: callback head is embedded in rcu_work by upstream allocation contract.
    unsafe {
        let rwork = container_of!(rcu, bindings::rcu_work, rcu);
        local_irq_disable_exact();
        queue_work_core(WORK_CPU_UNBOUND, (*rwork).wq.cast::<WorkqueueStruct>(), core::ptr::addr_of_mut!((*rwork).work));
        local_irq_enable_exact();
    }
}

/// Queue RCU work.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn queue_rcu_work(wq: *mut bindings::workqueue_struct, rwork: *mut bindings::rcu_work) -> bool {
    // SAFETY: exact upstream PENDING claim followed by call_rcu_hurry (call_rcu
    // in this configuration's symbol interface).
    unsafe {
        let work = core::ptr::addr_of_mut!((*rwork).work);
        if !bit_test_and_set_locked(WORK_STRUCT_PENDING_BIT, work_data_bits(work))
            && !clear_pending_if_disabled(work)
        {
            (*rwork).wq = wq;
            bindings::call_rcu(core::ptr::addr_of_mut!((*rwork).rcu), Some(rcu_work_rcufn));
            return true;
        }
    }
    false
}

pub(crate) unsafe fn queue_work_inline(wq: *mut WorkqueueStruct, work: *mut bindings::work_struct) -> bool {
    // SAFETY: system workqueue objects are initialized upstream-compatible
    // objects and callers pass valid work storage.
    unsafe { queue_work_on(WORK_CPU_UNBOUND, wq.cast::<bindings::workqueue_struct>(), work) }
}

pub(crate) unsafe fn schedule_work_inline(work: *mut bindings::work_struct) -> bool {
    // SAFETY: system_dfl_wq/system_percpu_wq composition is initialized before use.
    unsafe {
        queue_work_inline(read_once(core::ptr::addr_of!(SYSTEM_PERCPU_WQ)), work)
    }
}

pub(crate) unsafe fn schedule_work_on_inline(cpu: c_int, work: *mut bindings::work_struct) -> bool {
    // SAFETY: system percpu workqueue composition is initialized before use.
    unsafe {
        queue_work_on(cpu, read_once(core::ptr::addr_of!(SYSTEM_PERCPU_WQ)).cast::<bindings::workqueue_struct>(), work)
    }
}

/// Allocate and initialize one work item on every online CPU, then flush each.
#[export]
pub(crate) unsafe extern "C" fn schedule_on_each_cpu(func: bindings::work_func_t) -> c_int {
    // SAFETY: alloc_percpu composition is pcpu_alloc_noprof(sizeof, align,
    // false, GFP_KERNEL) exactly as upstream.
    unsafe {
        let works = bindings::pcpu_alloc_noprof(
            core::mem::size_of::<bindings::work_struct>(),
            core::mem::align_of::<bindings::work_struct>(),
            false,
            GFP_KERNEL,
        ).cast::<bindings::work_struct>();
        if works.is_null() {
            return -(ENOMEM);
        }
        bindings::cpus_read_lock();
        // for_each_online_cpu() scans the compile-time small_cpumask_bits
        // width (NR_CPUS=2), not the runtime nr_cpu_ids value.
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, cpu_online_mask_ptr()) {
                let work = per_cpu_ptr_exact(works, cpu);
                init_work_exact(work, func);
                schedule_work_on_inline(cpu, work);
            }
        }
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, cpu_online_mask_ptr()) {
                flush_work(per_cpu_ptr_exact(works, cpu));
            }
        }
        bindings::cpus_read_unlock();
        bindings::free_percpu(works.cast::<c_void>());
    }
    0
}

/// Execute immediately in process context, or through the system workqueue in
/// interrupt context.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn execute_in_process_context(
    fn_: bindings::work_func_t,
    ew: *mut bindings::execute_work,
) -> c_int {
    // SAFETY: caller guarantees execute-work storage remains live until the
    // scheduled callback executes, exactly upstream.
    unsafe {
        if !in_interrupt() {
            match fn_ {
                Some(f) => f(core::ptr::addr_of_mut!((*ew).work)),
                // Upstream invokes the callback unconditionally in process
                // context; null is outside the execute-work caller contract.
                None => core::hint::unreachable_unchecked(),
            }
            return 0;
        }
        init_work_exact(core::ptr::addr_of_mut!((*ew).work), fn_);
        schedule_work_inline(core::ptr::addr_of_mut!((*ew).work));
    }
    1
}

// ---- Flush/barrier machinery ------------------------------------------------

#[inline(always)]
unsafe fn init_completion_values_exact(x: *mut bindings::completion) {
    // SAFETY: valid completion storage.  This is the exact static initializer
    // state used for on-stack completions when lockdep is inactive: done=0,
    // unlocked raw lock, and a self-linked swait task list.
    unsafe {
        (*x).done = 0;
        zero_qwords_exact(core::ptr::addr_of_mut!((*x).wait.lock).cast::<c_void>(), core::mem::size_of::<bindings::raw_spinlock_t>());
        init_list_head(core::ptr::addr_of_mut!((*x).wait.task_list));
    }
}

#[inline(never)]
#[export_name = "wq_barrier_func"]
pub(crate) unsafe extern "C" fn wq_barrier_func(work: *mut bindings::work_struct) {
    // SAFETY: work is embedded in wq_barrier by insert_wq_barrier.
    unsafe {
        let barr = container_of!(work, WqBarrier, work);
        bindings::complete(core::ptr::addr_of_mut!((*barr).done));
    }
}

pub(crate) unsafe fn insert_wq_barrier(
    pwq: *mut PoolWorkqueue,
    barr: *mut WqBarrier,
    target: *mut bindings::work_struct,
    worker: *mut Worker,
) {
    // SAFETY: caller holds pwq->pool->lock with IRQs disabled and barr is live
    // stack storage owned by the flushing task, exactly upstream.
    unsafe {
        init_work_exact(core::ptr::addr_of_mut!((*barr).work), Some(wq_barrier_func));
        bit_set_nonatomic(WORK_STRUCT_PENDING_BIT, work_data_bits(core::ptr::addr_of_mut!((*barr).work)));
        init_completion_exact(core::ptr::addr_of_mut!((*barr).done));
        (*barr).task = current_exact();

        let mut work_flags = WORK_STRUCT_INACTIVE as c_uint;
        let head: *mut bindings::list_head;
        let work_color: c_int;
        if !worker.is_null() {
            head = (*worker).scheduled.next;
            work_color = (*worker).current_color as c_int;
        } else {
            let bits = work_data_bits(target);
            head = (*target).entry.next;
            let target_data = core::ptr::read(bits);
            work_flags |= (target_data & WORK_STRUCT_LINKED) as c_uint;
            work_color = get_work_color(target_data);
            bit_set_nonatomic(WORK_STRUCT_LINKED_BIT, bits);
        }
        let inflight = array_ptr_exact(core::ptr::addr_of_mut!((*pwq).nr_in_flight).cast::<c_int>(), work_color as usize);
        *inflight = (*inflight).wrapping_add(1);
        work_flags |= work_color_to_flags(work_color);
        insert_work(pwq, core::ptr::addr_of_mut!((*barr).work), head, work_flags);
    }
}

#[inline(never)]
#[export_name = "flush_workqueue_prep_pwqs"]
pub(crate) unsafe extern "C" fn flush_workqueue_prep_pwqs_exact(
    wq: *mut WorkqueueStruct,
    flush_color: c_int,
    work_color: c_int,
) -> bool {
    let mut wait = false;
    let mut current_pool: *mut WorkerPool = core::ptr::null_mut();

    // SAFETY: caller holds wq->mutex.  The pool-lock batching follows upstream's
    // exact lock/unlock only-on-pool-change algorithm.
    unsafe {
        if flush_color >= 0 {
            atomic_set_exact(core::ptr::addr_of_mut!((*wq).nr_pwqs_to_flush), 1);
        }

        let head = core::ptr::addr_of_mut!((*wq).pwqs);
        let mut node = read_once(core::ptr::addr_of!((*wq).pwqs.next));
        while node != head {
            let pwq = pwq_from_pwqs_node(node);
            if current_pool != (*pwq).pool {
                if !current_pool.is_null() {
                    bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*current_pool).lock));
                }
                current_pool = (*pwq).pool;
                bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*current_pool).lock));
            }

            if flush_color >= 0 && array_read_exact(core::ptr::addr_of!((*pwq).nr_in_flight).cast::<c_int>(), flush_color as usize) != 0 {
                (*pwq).flush_color = flush_color;
                atomic_inc_exact(core::ptr::addr_of_mut!((*wq).nr_pwqs_to_flush));
                wait = true;
            }
            if work_color >= 0 {
                (*pwq).work_color = work_color;
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }

        if !current_pool.is_null() {
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*current_pool).lock));
        }

        if flush_color >= 0 && atomic_dec_and_test_exact(core::ptr::addr_of_mut!((*wq).nr_pwqs_to_flush)) {
            bindings::complete(core::ptr::addr_of_mut!((*(*wq).first_flusher).done));
        }
    }
    wait
}

#[inline(always)]
pub(crate) unsafe fn flush_workqueue_prep_pwqs(wq: *mut WorkqueueStruct, flush_color: c_int, work_color: c_int) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { flush_workqueue_prep_pwqs_exact(wq, flush_color, work_color) }
}

pub(crate) unsafe fn check_flush_dependency(
    _target_wq: *mut WorkqueueStruct,
    _target_work: *mut bindings::work_struct,
    _from_cancel: bool,
) {
    /* WARN_ONCE compiles to condition-only with CONFIG_BUG=n. */
}

/// Exact `__flush_workqueue` implementation.
#[expect(clippy::missing_safety_doc)]
#[export_name = "__flush_workqueue"]
pub(crate) unsafe extern "C" fn flush_workqueue_impl(wq_opaque: *mut bindings::workqueue_struct) {
    let wq = wq_opaque.cast::<WorkqueueStruct>();
    let mut this_flusher: WqFlusher = zeroed_c_storage!();

    // SAFETY: valid caller-supplied workqueue.  Stack flusher memory is fully
    // initialized before publication and remains live until wait completion.
    unsafe {
        init_list_head(core::ptr::addr_of_mut!(this_flusher.list));
        this_flusher.flush_color = -1;
        init_completion_values_exact(core::ptr::addr_of_mut!(this_flusher.done));

        if !read_once(core::ptr::addr_of!(WQ_ONLINE)) {
            return;
        }

        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));

        let next_color = work_next_color((*wq).work_color);
        if next_color != (*wq).flush_color {
            this_flusher.flush_color = (*wq).work_color;
            (*wq).work_color = next_color;

            if (*wq).first_flusher.is_null() {
                (*wq).first_flusher = core::ptr::addr_of_mut!(this_flusher);
                if !flush_workqueue_prep_pwqs(wq, (*wq).flush_color, (*wq).work_color) {
                    (*wq).flush_color = next_color;
                    (*wq).first_flusher = core::ptr::null_mut();
                    bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
                    return;
                }
            } else {
                list_add_tail(core::ptr::addr_of_mut!(this_flusher.list), core::ptr::addr_of_mut!((*wq).flusher_queue));
                flush_workqueue_prep_pwqs(wq, -1, (*wq).work_color);
            }
        } else {
            list_add_tail(core::ptr::addr_of_mut!(this_flusher.list), core::ptr::addr_of_mut!((*wq).flusher_overflow));
        }

        check_flush_dependency(wq, core::ptr::null_mut(), false);
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));

        bindings::wait_for_completion(core::ptr::addr_of_mut!(this_flusher.done));

        if read_once(core::ptr::addr_of!((*wq).first_flusher)) != core::ptr::addr_of_mut!(this_flusher) {
            return;
        }

        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        if (*wq).first_flusher != core::ptr::addr_of_mut!(this_flusher) {
            bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
            return;
        }
        write_once(core::ptr::addr_of_mut!((*wq).first_flusher), core::ptr::null_mut());

        loop {
            let mut matching: *mut WqFlusher = core::ptr::null_mut();
            let head = core::ptr::addr_of_mut!((*wq).flusher_queue);
            let mut node = read_once(core::ptr::addr_of!((*wq).flusher_queue.next));
            while node != head {
                let next_node = read_once(core::ptr::addr_of!((*node).next));
                let flusher = container_of!(node, WqFlusher, list);
                if (*flusher).flush_color != (*wq).flush_color {
                    matching = flusher;
                    break;
                }
                list_del_init(node);
                bindings::complete(core::ptr::addr_of_mut!((*flusher).done));
                node = next_node;
            }

            (*wq).flush_color = work_next_color((*wq).flush_color);

            if !list_empty(core::ptr::addr_of!((*wq).flusher_overflow)) {
                let overflow_head = core::ptr::addr_of_mut!((*wq).flusher_overflow);
                let mut onode = read_once(core::ptr::addr_of!((*wq).flusher_overflow.next));
                while onode != overflow_head {
                    let flusher = container_of!(onode, WqFlusher, list);
                    (*flusher).flush_color = (*wq).work_color;
                    onode = read_once(core::ptr::addr_of!((*onode).next));
                }
                (*wq).work_color = work_next_color((*wq).work_color);
                list_splice_tail_init(core::ptr::addr_of_mut!((*wq).flusher_overflow), core::ptr::addr_of_mut!((*wq).flusher_queue));
                flush_workqueue_prep_pwqs(wq, -1, (*wq).work_color);
            }

            if list_empty(core::ptr::addr_of!((*wq).flusher_queue)) {
                break;
            }

            if matching.is_null() {
                let first = read_once(core::ptr::addr_of!((*wq).flusher_queue.next));
                matching = container_of!(first, WqFlusher, list);
            }
            list_del_init(core::ptr::addr_of_mut!((*matching).list));
            (*wq).first_flusher = matching;

            if flush_workqueue_prep_pwqs(wq, (*wq).flush_color, -1) {
                break;
            }
            (*wq).first_flusher = core::ptr::null_mut();
        }

        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
    }
}

/// Drain a workqueue.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn drain_workqueue(wq_opaque: *mut bindings::workqueue_struct) {
    let wq = wq_opaque.cast::<WorkqueueStruct>();
    let mut flush_cnt: c_uint = 0;

    // SAFETY: valid initialized workqueue and upstream drain serialization.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        (*wq).nr_drainers = (*wq).nr_drainers.wrapping_add(1);
        if (*wq).nr_drainers == 1 {
            (*wq).flags |= __WQ_DRAINING;
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));

        loop {
            flush_workqueue_impl(wq_opaque);
            bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
            let mut all_drained = true;
            let head = core::ptr::addr_of_mut!((*wq).pwqs);
            let mut node = read_once(core::ptr::addr_of!((*wq).pwqs.next));
            while node != head {
                let pwq = pwq_from_pwqs_node(node);
                raw_spin_lock_irq_pool((*pwq).pool);
                let drained = pwq_is_empty(pwq);
                raw_spin_unlock_irq_pool((*pwq).pool);
                if !drained {
                    all_drained = false;
                    break;
                }
                node = read_once(core::ptr::addr_of!((*node).next));
            }
            if all_drained {
                break;
            }
            flush_cnt = flush_cnt.wrapping_add(1);
            if flush_cnt == 10 || (flush_cnt.wrapping_rem(100) == 0 && flush_cnt <= 1000) {
                bindings::_printk(
                    b"\x014workqueue %s: %s() isn't complete after %u tries\n\0".as_ptr().cast(),
                    core::ptr::addr_of!((*wq).name).cast::<kernel::ffi::c_char>(),
                    FUNC_DRAIN_WORKQUEUE.as_ptr(),
                    flush_cnt,
                );
            }
            bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
        }

        (*wq).nr_drainers = (*wq).nr_drainers.wrapping_sub(1);
        if (*wq).nr_drainers == 0 {
            (*wq).flags &= !__WQ_DRAINING;
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
    }
}

pub(crate) unsafe fn start_flush_work(
    work: *mut bindings::work_struct,
    barr: *mut WqBarrier,
    from_cancel: bool,
) -> bool {
    // SAFETY: upstream RCU pool lookup and pool-lock association protocol.
    unsafe {
        rcu_read_lock();
        let pool = get_work_pool(work);
        if pool.is_null() {
            rcu_read_unlock();
            return false;
        }
        raw_spin_lock_irq_pool(pool);
        let mut worker: *mut Worker = core::ptr::null_mut();
        let mut pwq = get_work_pwq(work);
        if !pwq.is_null() {
            if (*pwq).pool != pool {
                raw_spin_unlock_irq_pool(pool);
                rcu_read_unlock();
                return false;
            }
        } else {
            worker = find_worker_executing_work_exact(pool, work);
            if worker.is_null() {
                raw_spin_unlock_irq_pool(pool);
                rcu_read_unlock();
                return false;
            }
            pwq = (*worker).current_pwq;
        }

        let wq = (*pwq).wq;
        check_flush_dependency(wq, work, from_cancel);
        insert_wq_barrier(pwq, barr, work, worker);
        raw_spin_unlock_irq_pool(pool);
        rcu_read_unlock();
    }
    true
}

#[inline(never)]
#[export_name = "__flush_work"]
pub(crate) unsafe extern "C" fn flush_work_impl(work: *mut bindings::work_struct, from_cancel: bool) -> bool {
    let mut barr: WqBarrier = zeroed_c_storage!();

    // SAFETY: barr is fully initialized by insert_wq_barrier before it can be
    // observed, and remains live until completion is consumed.
    unsafe {
        if !read_once(core::ptr::addr_of!(WQ_ONLINE)) || (*work).func.is_none() {
            return false;
        }
        if !start_flush_work(work, core::ptr::addr_of_mut!(barr), from_cancel) {
            return false;
        }

        if from_cancel {
            let data = core::ptr::read(work_data_bits(work));
            if (data & WORK_STRUCT_PWQ) == 0 && (data & WORK_OFFQ_BH) != 0 {
                while !bindings::try_wait_for_completion(core::ptr::addr_of_mut!(barr.done)) {
                    cpu_relax_exact();
                }
                return true;
            }
        }
        bindings::wait_for_completion(core::ptr::addr_of_mut!(barr.done));
    }
    true
}

/// Flush a work item.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn flush_work(work: *mut bindings::work_struct) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { flush_work_impl(work, false) }
}

/// Flush a delayed work item after canceling its timer.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn flush_delayed_work(dwork: *mut bindings::delayed_work) -> bool {
    // SAFETY: exact upstream irq-off timer deletion and immediate requeue path.
    unsafe {
        local_irq_disable_exact();
        if bindings::timer_delete_sync(core::ptr::addr_of_mut!((*dwork).timer)) != 0 {
            queue_work_core((*dwork).cpu as c_int, (*dwork).wq.cast::<WorkqueueStruct>(), core::ptr::addr_of_mut!((*dwork).work));
        }
        local_irq_enable_exact();
        flush_work(core::ptr::addr_of_mut!((*dwork).work))
    }
}

/// Flush RCU work.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn flush_rcu_work(rwork: *mut bindings::rcu_work) -> bool {
    // SAFETY: exact upstream pending test and grace-period composition.
    unsafe {
        let work = core::ptr::addr_of_mut!((*rwork).work);
        if bit_test(WORK_STRUCT_PENDING_BIT, work_data_bits(work)) {
            bindings::rcu_barrier();
            flush_work(work);
            true
        } else {
            flush_work(work)
        }
    }
}

// ---- Cancel, disable, and enable ---------------------------------------------

pub(crate) unsafe fn work_offqd_disable(offqd: *mut WorkOffqData) {
    let max = (1u32 << WORK_OFFQ_DISABLE_BITS) - 1;
    // SAFETY: valid stack offq storage at every upstream call site.
    unsafe {
        if (*offqd).disable < max {
            (*offqd).disable = (*offqd).disable.wrapping_add(1);
        }
    }
}

pub(crate) unsafe fn work_offqd_enable(offqd: *mut WorkOffqData) {
    // SAFETY: valid stack offq storage at every upstream call site.
    unsafe {
        if (*offqd).disable > 0 {
            (*offqd).disable = (*offqd).disable.wrapping_sub(1);
        }
    }
}

pub(crate) unsafe fn try_to_grab_pending(
    work: *mut bindings::work_struct,
    cflags: u32,
    irq_flags: *mut c_ulong,
) -> c_int {
    // SAFETY: exact upstream steal-PENDING state machine.  IRQ state is stored
    // before the timer/PENDING attempts and restored only on -EAGAIN.
    unsafe {
        let flags = local_irq_save_exact();
        core::ptr::write(irq_flags, flags);

        if cflags & WORK_CANCEL_DELAYED != 0 {
            let dwork = container_of!(work, bindings::delayed_work, work);
            if bindings::timer_delete(core::ptr::addr_of_mut!((*dwork).timer)) != 0 {
                return 1;
            }
        }

        if !bit_test_and_set_locked(WORK_STRUCT_PENDING_BIT, work_data_bits(work)) {
            return 0;
        }

        rcu_read_lock();
        let pool = get_work_pool(work);
        if pool.is_null() {
            rcu_read_unlock();
            local_irq_restore_exact(flags);
            return -(EAGAIN);
        }

        bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*pool).lock));
        let pwq = get_work_pwq(work);
        if !pwq.is_null() && (*pwq).pool == pool {
            let work_data = core::ptr::read(work_data_bits(work));
            if work_data & WORK_STRUCT_INACTIVE != 0 {
                move_linked_works_exact(work, core::ptr::addr_of_mut!((*pool).worklist), core::ptr::null_mut());
            }
            list_del_init(core::ptr::addr_of_mut!((*work).entry));
            set_work_pool_and_keep_pending(work, (*pool).id, pool_offq_flags(pool));
            pwq_dec_nr_in_flight(pwq, work_data);
            bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*pool).lock));
            rcu_read_unlock();
            return 1;
        }
        bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*pool).lock));
        rcu_read_unlock();
        local_irq_restore_exact(flags);
        -(EAGAIN)
    }
}

#[inline(never)]
#[export_name = "work_grab_pending"]
pub(crate) unsafe extern "C" fn work_grab_pending_exact(
    work: *mut bindings::work_struct,
    cflags: u32,
    irq_flags: *mut c_ulong,
) -> bool {
    // SAFETY: exact upstream finite busy retry around try_to_grab_pending.
    unsafe {
        loop {
            let ret = try_to_grab_pending(work, cflags, irq_flags);
            if ret >= 0 {
                return ret != 0;
            }
            cpu_relax_exact();
        }
    }
}

pub(crate) unsafe fn work_grab_pending(
    work: *mut bindings::work_struct,
    cflags: u32,
    irq_flags: *mut c_ulong,
) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { work_grab_pending_exact(work, cflags, irq_flags) }
}

#[inline(never)]
#[export_name = "__cancel_work"]
pub(crate) unsafe extern "C" fn cancel_work_impl(work: *mut bindings::work_struct, cflags: u32) -> bool {
    let mut irq_flags: c_ulong = 0;
    let mut offqd = WorkOffqData::default();

    // SAFETY: exact upstream cancellation state transition: grab PENDING,
    // unpack/adjust off-queue state, then clear pending with the smp-wmb/mb pair.
    unsafe {
        let ret = work_grab_pending(work, cflags, core::ptr::addr_of_mut!(irq_flags));
        work_offqd_unpack(core::ptr::addr_of_mut!(offqd), core::ptr::read(work_data_bits(work)));
        if cflags & WORK_CANCEL_DISABLE != 0 {
            work_offqd_disable(core::ptr::addr_of_mut!(offqd));
        }
        set_work_pool_and_clear_pending(
            work,
            offqd.pool_id as c_int,
            work_offqd_pack_flags(core::ptr::addr_of!(offqd)),
        );
        local_irq_restore_exact(irq_flags);
        ret
    }
}

/// Enable a work item by decrementing its off-queue disable count.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn enable_work(work: *mut bindings::work_struct) -> bool {
    let mut irq_flags: c_ulong = 0;
    let mut offqd = WorkOffqData::default();

    // SAFETY: exact upstream enable state transition under PENDING ownership.
    unsafe {
        work_grab_pending(work, 0, core::ptr::addr_of_mut!(irq_flags));
        work_offqd_unpack(core::ptr::addr_of_mut!(offqd), core::ptr::read(work_data_bits(work)));
        work_offqd_enable(core::ptr::addr_of_mut!(offqd));
        set_work_pool_and_clear_pending(
            work,
            offqd.pool_id as c_int,
            work_offqd_pack_flags(core::ptr::addr_of!(offqd)),
        );
        local_irq_restore_exact(irq_flags);
        offqd.disable == 0
    }
}

#[inline(never)]
#[export_name = "__cancel_work_sync"]
pub(crate) unsafe extern "C" fn cancel_work_sync_impl(work: *mut bindings::work_struct, cflags: u32) -> bool {
    // SAFETY: exact upstream synchronous cancellation composition.
    unsafe {
        let ret = cancel_work_impl(work, cflags | WORK_CANCEL_DISABLE);
        if read_once(core::ptr::addr_of!(WQ_ONLINE)) {
            flush_work_impl(work, true);
        }
        if cflags & WORK_CANCEL_DISABLE == 0 {
            enable_work(work);
        }
        ret
    }
}

/// Cancel a work item without waiting for a currently running callback.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn cancel_work(work: *mut bindings::work_struct) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { cancel_work_impl(work, 0) }
}

/// Cancel a work item and wait for execution to finish.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn cancel_work_sync(work: *mut bindings::work_struct) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { cancel_work_sync_impl(work, 0) }
}

/// Cancel delayed work.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn cancel_delayed_work(dwork: *mut bindings::delayed_work) -> bool {
    // SAFETY: valid delayed work storage by upstream caller contract.
    unsafe { cancel_work_impl(core::ptr::addr_of_mut!((*dwork).work), WORK_CANCEL_DELAYED) }
}

/// Cancel delayed work and wait for execution to finish.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn cancel_delayed_work_sync(dwork: *mut bindings::delayed_work) -> bool {
    // SAFETY: valid delayed work storage by upstream caller contract.
    unsafe { cancel_work_sync_impl(core::ptr::addr_of_mut!((*dwork).work), WORK_CANCEL_DELAYED) }
}

/// Disable and cancel a work item.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn disable_work(work: *mut bindings::work_struct) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { cancel_work_impl(work, WORK_CANCEL_DISABLE) }
}

/// Disable, cancel, and drain a work item.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn disable_work_sync(work: *mut bindings::work_struct) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { cancel_work_sync_impl(work, WORK_CANCEL_DISABLE) }
}

/// Disable and cancel delayed work.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn disable_delayed_work(dwork: *mut bindings::delayed_work) -> bool {
    // SAFETY: valid delayed work storage by upstream caller contract.
    unsafe {
        cancel_work_impl(core::ptr::addr_of_mut!((*dwork).work), WORK_CANCEL_DELAYED | WORK_CANCEL_DISABLE)
    }
}

/// Disable, cancel, and drain delayed work.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn disable_delayed_work_sync(dwork: *mut bindings::delayed_work) -> bool {
    // SAFETY: valid delayed work storage by upstream caller contract.
    unsafe {
        cancel_work_sync_impl(core::ptr::addr_of_mut!((*dwork).work), WORK_CANCEL_DELAYED | WORK_CANCEL_DISABLE)
    }
}

/// Enable delayed work.
#[expect(clippy::missing_safety_doc)]
#[export]
pub(crate) unsafe extern "C" fn enable_delayed_work(dwork: *mut bindings::delayed_work) -> bool {
    // SAFETY: valid delayed work storage by upstream caller contract.
    unsafe { enable_work(core::ptr::addr_of_mut!((*dwork).work)) }
}
