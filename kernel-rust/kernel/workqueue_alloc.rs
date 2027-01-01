// SPDX-License-Identifier: GPL-2.0
//! Workqueue allocation/destruction, concurrency limits, status queries,
//! CPU-hotplug state transitions, work-on-CPU, and diagnostic reporting.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::export;

use crate::workqueue_abi::*;
use crate::workqueue_api::{
    current_wq_worker, drain_workqueue, flush_work, schedule_work_on_inline,
    unbound_pwq, unbound_pwq_slot, wq_barrier_func,
};
use crate::workqueue_pool::{
    create_worker, find_worker_executing_work_exact, format_worker_id_exact, kick_pool,
    pool_allowed_cpus_exact, unbind_worker_exact,
};
use crate::workqueue_pwq::{
    alloc_node_nr_active, alloc_workqueue_attrs_noprof, alloc_and_link_pwqs,
    free_node_nr_active, free_workqueue_attrs, init_rescuer,
    put_pwq_unlocked_impl, pwq_activate_first_inactive,
    wq_update_node_max_active, wqattrs_pod_type,
};

#[inline(always)]
unsafe fn raw_lock_irqsave_pool(pool: *mut WorkerPool) -> c_ulong {
    // SAFETY: valid pool storage and upstream lock contract.
    unsafe { bindings::_raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*pool).lock)) }
}

#[inline(always)]
unsafe fn raw_unlock_irqrestore_pool(pool: *mut WorkerPool, flags: c_ulong) {
    // SAFETY: valid pool storage and upstream lock contract.
    unsafe { bindings::_raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*pool).lock), flags) }
}

#[inline(never)]
#[export_name = "wq_adjust_max_active"]
pub(crate) unsafe extern "C" fn wq_adjust_max_active_impl(wq: *mut WorkqueueStruct) {
    // SAFETY: caller holds wq->mutex.  CONFIG_FREEZER is inactive, so
    // workqueue_freezing is the compile-time false arm of upstream.
    unsafe {
        let new_max = (*wq).saved_max_active;
        let new_min = (*wq).saved_min_active;
        if (*wq).max_active == new_max && (*wq).min_active == new_min {
            return;
        }
        write_once(core::ptr::addr_of_mut!((*wq).max_active), new_max);
        write_once(core::ptr::addr_of_mut!((*wq).min_active), new_min);
        if ((*wq).flags & WQ_UNBOUND) != 0 {
            wq_update_node_max_active(wq, -1);
        }
        if new_max == 0 {
            return;
        }

        loop {
            let mut activated = false;
            let head = core::ptr::addr_of_mut!((*wq).pwqs);
            let mut node = read_once(core::ptr::addr_of!((*wq).pwqs.next));
            while node != head {
                let pwq = container_of!(node, PoolWorkqueue, pwqs_node);
                let flags = raw_lock_irqsave_pool((*pwq).pool);
                if pwq_activate_first_inactive(pwq, true) {
                    activated = true;
                    let _ = kick_pool((*pwq).pool);
                }
                raw_unlock_irqrestore_pool((*pwq).pool, flags);
                node = read_once(core::ptr::addr_of!((*node).next));
            }
            if !activated {
                break;
            }
        }
    }
}

pub(crate) unsafe fn wq_adjust_max_active(wq: *mut WorkqueueStruct) {
    // SAFETY: exact helper call contract.
    unsafe { wq_adjust_max_active_impl(wq) }
}

/// Exact `__alloc_workqueue` implementation.  The final argument is the
/// x86-64 va_list cookie passed through to vsnprintf.
#[inline(never)]
#[export_name = "__alloc_workqueue"]
pub(crate) unsafe extern "C" fn alloc_workqueue_impl(
    fmt: *const c_char,
    mut flags: c_uint,
    max_active: c_int,
    args: *mut bindings::__va_list_tag,
) -> *mut bindings::workqueue_struct {
    // SAFETY: fmt/args obey the upstream printf contract.  Every allocation is
    // zero-initialized and unpublished until fully linked, exactly upstream.
    unsafe {
        if (flags & WQ_BH) != 0 {
            if (flags & !__WQ_BH_ALLOWS) != 0 || max_active != 0 {
                return core::ptr::null_mut();
            }
        }
        if (flags & WQ_POWER_EFFICIENT) != 0 && read_once(core::ptr::addr_of!(WQ_POWER_EFFICIENT_VALUE)) {
            flags = (flags & !WQ_PERCPU) | WQ_UNBOUND;
        }

        // struct_size(wq, node_nr_active, nr_node_ids + 1) is the base
        // cacheline-rounded sizeof(struct workqueue_struct) plus one pointer
        // per entry; it intentionally does not re-absorb the flexible array
        // into the base padding.  With nr_node_ids=1 this is 0x150 for
        // unbound workqueues versus 0x140 for per-cpu ones.
        let wq_size = if (flags & WQ_UNBOUND) != 0 {
            core::mem::size_of::<WorkqueueStruct>().wrapping_add(2 * core::mem::size_of::<*mut WqNodeNrActive>())
        } else {
            core::mem::size_of::<WorkqueueStruct>()
        };
        let wq = kzalloc_noprof_variable(wq_size, GFP_KERNEL).cast::<WorkqueueStruct>();
        if wq.is_null() {
            return core::ptr::null_mut();
        }
        (*wq).attrs = alloc_workqueue_attrs_noprof();
        if (*wq).attrs.is_null() {
            bindings::kfree(wq.cast::<c_void>());
            return core::ptr::null_mut();
        }

        let name_len = bindings::vsnprintf(
            core::ptr::addr_of_mut!((*wq).name).cast::<c_char>(),
            WQ_NAME_LEN,
            fmt,
            args,
        );
        if name_len >= WQ_NAME_LEN as c_int && print_once_byte(core::ptr::addr_of_mut!(ALREADY_DONE_10)) {
            bindings::_printk(
                b"\x014workqueue: name exceeds WQ_NAME_LEN. Truncating to: %s\n\0".as_ptr().cast(),
                core::ptr::addr_of!((*wq).name).cast::<c_char>(),
            );
        }

        if (flags & (WQ_UNBOUND | WQ_PERCPU)) == 0 {
            flags |= WQ_PERCPU;
        } else if (flags & WQ_PERCPU) != 0 && (flags & WQ_UNBOUND) != 0 {
            flags &= !WQ_PERCPU;
        }

        let mut max_active = max_active;
        if (flags & WQ_BH) != 0 {
            max_active = INT_MAX;
        } else {
            if max_active == 0 {
                max_active = WQ_DFL_ACTIVE;
            }
            max_active = crate::workqueue_pwq::wq_clamp_max_active(
                max_active,
                flags,
                core::ptr::addr_of!((*wq).name).cast::<c_char>(),
            );
        }

        (*wq).flags = flags;
        (*wq).max_active = max_active;
        (*wq).min_active = if max_active < WQ_DFL_MIN_ACTIVE { max_active } else { WQ_DFL_MIN_ACTIVE };
        (*wq).saved_max_active = (*wq).max_active;
        (*wq).saved_min_active = (*wq).min_active;
        bindings::mutex_init_generic(core::ptr::addr_of_mut!((*wq).mutex));
        atomic_set_exact(core::ptr::addr_of_mut!((*wq).nr_pwqs_to_flush), 0);
        init_list_head(core::ptr::addr_of_mut!((*wq).pwqs));
        init_list_head(core::ptr::addr_of_mut!((*wq).flusher_queue));
        init_list_head(core::ptr::addr_of_mut!((*wq).flusher_overflow));
        init_list_head(core::ptr::addr_of_mut!((*wq).maydays));
        init_list_head(core::ptr::addr_of_mut!((*wq).list));

        if (flags & WQ_UNBOUND) != 0 && alloc_node_nr_active(core::ptr::addr_of_mut!((*wq).node_nr_active)) < 0 {
            free_workqueue_attrs((*wq).attrs);
            bindings::kfree(wq.cast::<c_void>());
            return core::ptr::null_mut();
        }

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        if alloc_and_link_pwqs(wq) < 0 {
            bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
            if (flags & WQ_UNBOUND) != 0 {
                bindings::kthread_flush_worker(read_once(core::ptr::addr_of!(PWQ_RELEASE_WORKER)));
                free_node_nr_active(core::ptr::addr_of_mut!((*wq).node_nr_active));
            }
            free_workqueue_attrs((*wq).attrs);
            bindings::kfree(wq.cast::<c_void>());
            return core::ptr::null_mut();
        }

        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        wq_adjust_max_active(wq);
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
        list_add_tail_rcu(core::ptr::addr_of_mut!((*wq).list), core::ptr::addr_of_mut!(WORKQUEUES));

        if read_once(core::ptr::addr_of!(WQ_ONLINE)) && init_rescuer(wq) < 0 {
            bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
            destroy_workqueue(wq.cast::<bindings::workqueue_struct>());
            return core::ptr::null_mut();
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        wq.cast::<bindings::workqueue_struct>()
    }
}

unsafe fn alloc_workqueue_va(
    fmt: *const c_char,
    flags: c_uint,
    max_active: c_int,
    args: *mut bindings::__va_list_tag,
) -> *mut bindings::workqueue_struct {
    // SAFETY: exact helper call contract.
    unsafe { alloc_workqueue_impl(fmt, flags, max_active, args) }
}

/// Allocate a workqueue.
#[export]
pub(crate) unsafe extern "C" fn alloc_workqueue_noprof(
    fmt: *const c_char,
    flags: c_uint,
    max_active: c_int,
    mut args: ...
) -> *mut bindings::workqueue_struct {
    // SAFETY: the variadic frame is live for the duration of the upstream
    // alloc_workqueue_va/vsnprintf composition.
    unsafe {
        alloc_workqueue_va(fmt, flags, max_active, core::ptr::addr_of_mut!(args).cast::<bindings::__va_list_tag>())
    }
}

#[inline(never)]
#[export_name = "devm_workqueue_release"]
pub(crate) unsafe extern "C" fn devm_workqueue_release(res: *mut c_void) {
    // SAFETY: devres owns a live allocated workqueue until release.
    unsafe {
        destroy_workqueue(res.cast::<bindings::workqueue_struct>());
    }
}

/// Allocate a device-managed workqueue.
#[export]
pub(crate) unsafe extern "C" fn devm_alloc_workqueue_noprof(
    dev: *mut bindings::device,
    fmt: *const c_char,
    flags: c_uint,
    max_active: c_int,
    mut args: ...
) -> *mut bindings::workqueue_struct {
    // SAFETY: exact upstream devm_add_action_or_reset composition.
    unsafe {
        let wq = alloc_workqueue_va(
            fmt,
            flags,
            max_active,
            core::ptr::addr_of_mut!(args).cast::<bindings::__va_list_tag>(),
        );
        if wq.is_null() {
            return core::ptr::null_mut();
        }
        let mut ret = bindings::__devm_add_action(
            dev,
            Some(devm_workqueue_release),
            wq.cast::<c_void>(),
            b"devm_workqueue_release\0".as_ptr().cast(),
        );
        if ret != 0 {
            devm_workqueue_release(wq.cast::<c_void>());
            return core::ptr::null_mut();
        }
        ret = 0;
        let _ = ret;
        wq
    }
}

pub(crate) unsafe fn pwq_busy(pwq: *mut PoolWorkqueue) -> bool {
    // SAFETY: caller holds pwq->pool->lock and wq mutexes as upstream.
    unsafe {
        for i in 0..WORK_NR_COLORS {
            if array_read_exact(core::ptr::addr_of!((*pwq).nr_in_flight).cast::<c_int>(), i) != 0 {
                return true;
            }
        }
        if pwq != read_once(core::ptr::addr_of!((*(*pwq).wq).dfl_pwq)) && (*pwq).refcnt > 1 {
            return true;
        }
        !((*pwq).nr_active == 0 && list_empty(core::ptr::addr_of!((*pwq).inactive_works)))
    }
}

/// Safely destroy a workqueue.
#[export]
pub(crate) unsafe extern "C" fn destroy_workqueue(wq_opaque: *mut bindings::workqueue_struct) {
    let wq = wq_opaque.cast::<WorkqueueStruct>();
    // SAFETY: valid allocated workqueue; upstream destruction serialization
    // and base-reference handoff to pwq release are preserved exactly.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        (*wq).flags |= __WQ_DESTROYING;
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));

        drain_workqueue(wq_opaque);

        if !(*wq).rescuer.is_null() {
            bindings::kthread_stop((*(*wq).rescuer).task);
            bindings::kfree((*wq).rescuer.cast::<c_void>());
            (*wq).rescuer = core::ptr::null_mut();
        }

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        let head = core::ptr::addr_of_mut!((*wq).pwqs);
        let mut node = read_once(core::ptr::addr_of!((*wq).pwqs.next));
        while node != head {
            let pwq = container_of!(node, PoolWorkqueue, pwqs_node);
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*(*pwq).pool).lock));
            if pwq_busy(pwq) {
                bindings::_printk(
                    b"\x014%s: %s has the following busy pwq\n\0".as_ptr().cast(),
                    FUNC_DESTROY_WORKQUEUE.as_ptr(),
                    core::ptr::addr_of!((*wq).name).cast::<c_char>(),
                );
                show_pwq_impl(pwq);
                bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*(*pwq).pool).lock));
                bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
                bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
                show_one_workqueue(wq_opaque);
                return;
            }
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*(*pwq).pool).lock));
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
        list_del_rcu(core::ptr::addr_of_mut!((*wq).list));
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));

        rcu_read_lock();
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                put_pwq_unlocked_impl(unbound_pwq(wq, cpu));
                write_once(unbound_pwq_slot(wq, cpu), core::ptr::null_mut());
            }
        }
        put_pwq_unlocked_impl(unbound_pwq(wq, -1));
        write_once(unbound_pwq_slot(wq, -1), core::ptr::null_mut());
        rcu_read_unlock();
    }
}

/// Set max_active on a workqueue.
#[export]
pub(crate) unsafe extern "C" fn workqueue_set_max_active(wq_opaque: *mut bindings::workqueue_struct, max_active: c_int) {
    let wq = wq_opaque.cast::<WorkqueueStruct>();
    // SAFETY: valid workqueue and sleepable upstream API context.
    unsafe {
        if ((*wq).flags & WQ_BH) != 0 || ((*wq).flags & __WQ_ORDERED) != 0 {
            return;
        }
        let max_active = crate::workqueue_pwq::wq_clamp_max_active(
            max_active,
            (*wq).flags,
            core::ptr::addr_of!((*wq).name).cast::<c_char>(),
        );
        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        (*wq).saved_max_active = max_active;
        if ((*wq).flags & WQ_UNBOUND) != 0 && (*wq).saved_min_active > max_active {
            (*wq).saved_min_active = max_active;
        }
        wq_adjust_max_active(wq);
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
    }
}

/// Set min_active on an unbound workqueue.
#[export]
pub(crate) unsafe extern "C" fn workqueue_set_min_active(wq_opaque: *mut bindings::workqueue_struct, min_active: c_int) {
    let wq = wq_opaque.cast::<WorkqueueStruct>();
    // SAFETY: valid workqueue and sleepable upstream API context.
    unsafe {
        if ((*wq).flags & (WQ_BH | WQ_UNBOUND | __WQ_ORDERED)) != WQ_UNBOUND {
            return;
        }
        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        (*wq).saved_min_active = clamp_int(min_active, 0, (*wq).saved_max_active);
        wq_adjust_max_active(wq);
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
    }
}

/// Return current's executing work item, if any.
#[export]
pub(crate) unsafe extern "C" fn current_work() -> *mut bindings::work_struct {
    // SAFETY: exact current worker query contract.
    unsafe {
        let worker = current_wq_worker();
        if worker.is_null() { core::ptr::null_mut() } else { (*worker).current_work }
    }
}

/// Whether current is a workqueue rescuer.
#[no_mangle]
pub(crate) unsafe extern "C" fn current_is_workqueue_rescuer() -> bool {
    // SAFETY: exact current worker query contract.
    unsafe {
        let worker = current_wq_worker();
        !worker.is_null() && !(*worker).rescue_wq.is_null()
    }
}

/// Whether current is executing on a WQ_MEM_RECLAIM workqueue.
#[export]
pub(crate) unsafe extern "C" fn current_is_workqueue_mem_reclaim() -> bool {
    // SAFETY: exact current worker query contract.
    unsafe {
        let worker = current_wq_worker();
        !worker.is_null()
            && !(*worker).current_pwq.is_null()
            && ((*(*(*worker).current_pwq).wq).flags & (WQ_MEM_RECLAIM | __WQ_LEGACY)) == WQ_MEM_RECLAIM
    }
}

/// Advisory congestion test for a workqueue CPU slot.
#[export]
pub(crate) unsafe extern "C" fn workqueue_congested(cpu: c_int, wq_opaque: *mut bindings::workqueue_struct) -> bool {
    let wq = wq_opaque.cast::<WorkqueueStruct>();
    // SAFETY: advisory lockless query exactly as upstream; preemption is
    // disabled while selecting and reading the per-cpu slot.
    unsafe {
        preempt_disable_exact();
        let cpu = if cpu == WORK_CPU_UNBOUND { smp_processor_id_exact() } else { cpu };
        let slot = per_cpu_ptr_exact((*wq).cpu_pwq, cpu);
        let pwq = read_once(slot.cast_const());
        // Upstream dereferences the slot unconditionally; a published
        // workqueue always has every possible-CPU pwq installed.
        let ret = !list_empty(core::ptr::addr_of!((*pwq).inactive_works));
        preempt_enable_exact();
        ret
    }
}

/// Advisory pending/running state query.
#[export]
pub(crate) unsafe extern "C" fn work_busy(work: *mut bindings::work_struct) -> c_uint {
    // SAFETY: advisory query with the same RCU/pool lock validation protocol
    // as upstream.
    unsafe {
        let mut ret = 0;
        if work_pending(work) {
            ret |= WORK_BUSY_PENDING;
        }
        rcu_read_lock();
        let pool = crate::workqueue_api::get_work_pool(work);
        if !pool.is_null() {
            let flags = raw_lock_irqsave_pool(pool);
            if !find_worker_executing_work_exact(pool, work).is_null() {
                ret |= WORK_BUSY_RUNNING;
            }
            raw_unlock_irqrestore_pool(pool, flags);
        }
        rcu_read_unlock();
        ret
    }
}

/// Set a diagnostic description for the currently executing work item.
#[export]
pub(crate) unsafe extern "C" fn set_worker_desc(fmt: *const c_char, mut args: ...) {
    // SAFETY: variadic printf contract; current_wq_worker() is stable for the
    // executing worker thread itself.
    unsafe {
        let worker = current_wq_worker();
        if !worker.is_null() {
            let _ = bindings::vsnprintf(
                (*worker).desc.as_mut_ptr(),
                WORKER_DESC_LEN,
                fmt,
                core::ptr::addr_of_mut!(args).cast::<bindings::__va_list_tag>(),
            );
        }
    }
}

/// Print best-effort worker workqueue information for a task.
#[export]
pub(crate) unsafe extern "C" fn print_worker_info(log_lvl: *const c_char, task: *mut bindings::task_struct) {
    // SAFETY: deliberately unsynchronized upstream diagnostic path.  All
    unsafe {
        if ((*task).flags & PF_WQ_WORKER) == 0 {
            return;
        }
        let worker = bindings::kthread_probe_data(task).cast::<Worker>();
        let mut fnval: bindings::work_func_t = None;
        let mut pwq: *mut PoolWorkqueue = core::ptr::null_mut();
        let mut wq: *mut WorkqueueStruct = core::ptr::null_mut();
        let mut name: [c_char; WQ_NAME_LEN] = [0; WQ_NAME_LEN];
        let mut desc: [c_char; WORKER_DESC_LEN] = [0; WORKER_DESC_LEN];

        let _ = bindings::copy_from_kernel_nofault(
            core::ptr::addr_of_mut!(fnval).cast::<c_void>(),
            core::ptr::addr_of!((*worker).current_func).cast::<c_void>(),
            core::mem::size_of::<bindings::work_func_t>(),
        );
        let _ = bindings::copy_from_kernel_nofault(
            core::ptr::addr_of_mut!(pwq).cast::<c_void>(),
            core::ptr::addr_of!((*worker).current_pwq).cast::<c_void>(),
            core::mem::size_of::<*mut PoolWorkqueue>(),
        );
        if !pwq.is_null() {
            let _ = bindings::copy_from_kernel_nofault(
                core::ptr::addr_of_mut!(wq).cast::<c_void>(),
                core::ptr::addr_of!((*pwq).wq).cast::<c_void>(),
                core::mem::size_of::<*mut WorkqueueStruct>(),
            );
        }
        if !wq.is_null() {
            let _ = bindings::copy_from_kernel_nofault(
                name.as_mut_ptr().cast::<c_void>(),
                core::ptr::addr_of!((*wq).name).cast::<c_void>(),
                WQ_NAME_LEN - 1,
            );
        }
        let _ = bindings::copy_from_kernel_nofault(
            desc.as_mut_ptr().cast::<c_void>(),
            core::ptr::addr_of!((*worker).desc).cast::<c_void>(),
            WORKER_DESC_LEN - 1,
        );

        if fnval.is_some() || array_read_exact(name.as_ptr(), 0) != 0 || array_read_exact(desc.as_ptr(), 0) != 0 {
            bindings::_printk(
                b"%sWorkqueue: %s %ps\0".as_ptr().cast(),
                log_lvl,
                name.as_ptr(),
                fnval,
            );
            if bindings::strcmp(name.as_ptr(), desc.as_ptr()) != 0 {
                bindings::_printk(b"\x01c (%s)\0".as_ptr().cast(), desc.as_ptr());
            }
            bindings::_printk(b"\x01c\n\0".as_ptr().cast());
        }
    }
}

// ---- Diagnostic workqueue/pool state printing ---------------------------------

#[inline(never)]
#[export_name = "pr_cont_pool_info"]
pub(crate) unsafe extern "C" fn pr_cont_pool_info_impl(pool: *mut WorkerPool) {
    // SAFETY: valid pool during upstream diagnostic traversal.
    unsafe {
        bindings::_printk(
            b"\x01c cpus=%*pbl\0".as_ptr().cast(),
            nr_cpu_ids_read() as c_int,
            core::ptr::addr_of!((*(*pool).attrs).cpumask).cast::<bindings::cpumask>(),
        );
        if (*pool).node != NUMA_NO_NODE {
            bindings::_printk(b"\x01c node=%d\0".as_ptr().cast(), (*pool).node);
        }
        bindings::_printk(b"\x01c flags=0x%x\0".as_ptr().cast(), (*pool).flags);
        if ((*pool).flags & POOL_BH) != 0 {
            bindings::_printk(
                b"\x01c bh%s\0".as_ptr().cast(),
                if (*(*pool).attrs).nice == HIGHPRI_NICE_LEVEL { b"-hi\0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
            );
        } else {
            bindings::_printk(b"\x01c nice=%d\0".as_ptr().cast(), (*(*pool).attrs).nice);
        }
    }
}

#[inline(never)]
#[export_name = "pr_cont_worker_id"]
pub(crate) unsafe extern "C" fn pr_cont_worker_id_impl(worker: *mut Worker) {
    // SAFETY: valid worker during upstream diagnostic traversal.
    unsafe {
        let pool = (*worker).pool;
        if (*pool).flags & POOL_BH != 0 {
            bindings::_printk(
                b"\x01cbh%s\0".as_ptr().cast(),
                if (*(*pool).attrs).nice == HIGHPRI_NICE_LEVEL { b"-hi\0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
            );
        } else {
            bindings::_printk(
                b"\x01c%d%s\0".as_ptr().cast(),
                task_pid_nr_exact((*worker).task),
                if (*worker).rescue_wq.is_null() { b"\0".as_ptr().cast::<c_char>() } else { b"(RESCUER)\0".as_ptr().cast::<c_char>() },
            );
        }
    }
}

#[repr(C)]
pub(crate) struct PrContWorkStruct {
    comma: bool,
    func: bindings::work_func_t,
    ctr: c_long,
}

#[inline(always)]
unsafe fn invalid_work_func() -> bindings::work_func_t {
    // SAFETY: upstream uses (work_func_t)-1 as a sentinel only for comparison
    // and never invokes it.  Option<fn> has a null niche, so all-nonzero bits
    unsafe { core::mem::transmute::<usize, bindings::work_func_t>(usize::MAX) }
}

#[inline(never)]
#[export_name = "pr_cont_work_flush"]
pub(crate) unsafe extern "C" fn pr_cont_work_flush_impl(
    comma: bool,
    func: bindings::work_func_t,
    pcwsp: *mut PrContWorkStruct,
) {
    // SAFETY: valid diagnostic aggregation storage.
    unsafe {
        let invalid = invalid_work_func();
        let func_is_invalid = match (func, invalid) {
            (Some(a), Some(b)) => a as usize == b as usize,
            _ => false,
        };
        if (*pcwsp).ctr == 0 {
            if func_is_invalid {
                return;
            }
            (*pcwsp).comma = comma;
            (*pcwsp).func = func;
            (*pcwsp).ctr = 1;
            return;
        }
        let same = match (func, (*pcwsp).func) {
            (Some(a), Some(b)) => a as usize == b as usize,
            (None, None) => true,
            _ => false,
        };
        if same {
            (*pcwsp).ctr = (*pcwsp).ctr.wrapping_add(1);
            return;
        }
        if (*pcwsp).ctr == 1 {
            bindings::_printk(
                b"\x01c%s %ps\0".as_ptr().cast(),
                if (*pcwsp).comma { b",\0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
                (*pcwsp).func,
            );
        } else {
            bindings::_printk(
                b"\x01c%s %ld*%ps\0".as_ptr().cast(),
                if (*pcwsp).comma { b",\0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
                (*pcwsp).ctr,
                (*pcwsp).func,
            );
        }
        (*pcwsp).ctr = 0;
        if func_is_invalid {
            return;
        }
        (*pcwsp).comma = comma;
        (*pcwsp).func = func;
        (*pcwsp).ctr = 1;
    }
}

#[inline(never)]
#[export_name = "pr_cont_work"]
pub(crate) unsafe extern "C" fn pr_cont_work_impl(
    comma: bool,
    work: *mut bindings::work_struct,
    pcwsp: *mut PrContWorkStruct,
) {
    // SAFETY: valid work entry during diagnostic traversal.
    unsafe {
        if (*work).func.map(|f| f as usize) == Some(wq_barrier_func as *const () as usize) {
            let barr = container_of!(work, WqBarrier, work);
            pr_cont_work_flush_impl(comma, invalid_work_func(), pcwsp);
            bindings::_printk(
                b"\x01c%s BAR(%d)\0".as_ptr().cast(),
                if comma { b",\0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
                task_pid_nr_exact((*barr).task),
            );
        } else {
            if !comma {
                pr_cont_work_flush_impl(comma, invalid_work_func(), pcwsp);
            }
            pr_cont_work_flush_impl(comma, (*work).func, pcwsp);
        }
    }
}

#[inline(never)]
#[export_name = "show_pwq"]
pub(crate) unsafe extern "C" fn show_pwq_impl(pwq: *mut PoolWorkqueue) {
    // SAFETY: caller holds the pool lock around the body in the upstream dump
    // traversal.  The list/hash scans are the exact upstream diagnostic walk.
    unsafe {
        let mut pcws = PrContWorkStruct { comma: false, func: None, ctr: 0 };
        let pool = (*pwq).pool;
        bindings::_printk(b"\x016  pwq %d:\0".as_ptr().cast(), (*pool).id);
        pr_cont_pool_info_impl(pool);
        bindings::_printk(
            b"\x01c active=%d refcnt=%d%s\n\0".as_ptr().cast(),
            (*pwq).nr_active,
            (*pwq).refcnt,
            if list_empty(core::ptr::addr_of!((*pwq).mayday_node)) { b"\0".as_ptr().cast::<c_char>() } else { b" MAYDAY\0".as_ptr().cast::<c_char>() },
        );

        let mut has_in_flight = false;
        'scan_busy: for bucket in 0..BUSY_WORKER_HASH_SIZE {
            let mut node = read_once(core::ptr::addr_of!((*array_ptr_exact(core::ptr::addr_of_mut!((*pool).busy_hash).cast::<bindings::hlist_head>(), bucket)).first));
            while !node.is_null() {
                let worker = node.cast::<Worker>();
                if (*worker).current_pwq == pwq {
                    has_in_flight = true;
                    break 'scan_busy;
                }
                node = read_once(core::ptr::addr_of!((*node).next));
            }
        }
        if has_in_flight {
            let mut comma = false;
            bindings::_printk(b"\x016    in-flight:\0".as_ptr().cast());
            for bucket in 0..BUSY_WORKER_HASH_SIZE {
                let mut node = read_once(core::ptr::addr_of!((*array_ptr_exact(core::ptr::addr_of_mut!((*pool).busy_hash).cast::<bindings::hlist_head>(), bucket)).first));
                while !node.is_null() {
                    let worker = node.cast::<Worker>();
                    if (*worker).current_pwq == pwq {
                        bindings::_printk(
                            b"\x01c %s\0".as_ptr().cast(),
                            if comma { b",\0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
                        );
                        pr_cont_worker_id_impl(worker);
                        bindings::_printk(b"\x01c:%ps\0".as_ptr().cast(), (*worker).current_func);
                        bindings::_printk(
                            b"\x01c for %us\0".as_ptr().cast(),
                            jiffies_to_msecs_exact(jiffies_read().wrapping_sub((*worker).current_start)) / 1000,
                        );
                        let shead = core::ptr::addr_of_mut!((*worker).scheduled);
                        let mut snode = read_once(core::ptr::addr_of!((*worker).scheduled.next));
                        while snode != shead {
                            let work = container_of!(snode, bindings::work_struct, entry);
                            pr_cont_work_impl(false, work, core::ptr::addr_of_mut!(pcws));
                            snode = read_once(core::ptr::addr_of!((*snode).next));
                        }
                        pr_cont_work_flush_impl(comma, invalid_work_func(), core::ptr::addr_of_mut!(pcws));
                        comma = true;
                    }
                    node = read_once(core::ptr::addr_of!((*node).next));
                }
            }
            bindings::_printk(b"\x01c\n\0".as_ptr().cast());
        }

        let whead = core::ptr::addr_of_mut!((*pool).worklist);
        let mut wnode = read_once(core::ptr::addr_of!((*pool).worklist.next));
        let mut has_pending = false;
        while wnode != whead {
            let work = container_of!(wnode, bindings::work_struct, entry);
            if crate::workqueue_abi::get_work_pwq(work) == pwq {
                has_pending = true;
                break;
            }
            wnode = read_once(core::ptr::addr_of!((*wnode).next));
        }
        if has_pending {
            let mut comma = false;
            bindings::_printk(b"\x016    pending:\0".as_ptr().cast());
            wnode = read_once(core::ptr::addr_of!((*pool).worklist.next));
            while wnode != whead {
                let work = container_of!(wnode, bindings::work_struct, entry);
                if crate::workqueue_abi::get_work_pwq(work) == pwq {
                    pr_cont_work_impl(comma, work, core::ptr::addr_of_mut!(pcws));
                    comma = core::ptr::read(work_data_bits(work)) & WORK_STRUCT_LINKED == 0;
                }
                wnode = read_once(core::ptr::addr_of!((*wnode).next));
            }
            pr_cont_work_flush_impl(comma, invalid_work_func(), core::ptr::addr_of_mut!(pcws));
            bindings::_printk(b"\x01c\n\0".as_ptr().cast());
        }

        if !list_empty(core::ptr::addr_of!((*pwq).inactive_works)) {
            let mut comma = false;
            bindings::_printk(b"\x016    inactive:\0".as_ptr().cast());
            let ihead = core::ptr::addr_of_mut!((*pwq).inactive_works);
            let mut inode = read_once(core::ptr::addr_of!((*pwq).inactive_works.next));
            while inode != ihead {
                let work = container_of!(inode, bindings::work_struct, entry);
                pr_cont_work_impl(comma, work, core::ptr::addr_of_mut!(pcws));
                comma = core::ptr::read(work_data_bits(work)) & WORK_STRUCT_LINKED == 0;
                inode = read_once(core::ptr::addr_of!((*inode).next));
            }
            pr_cont_work_flush_impl(comma, invalid_work_func(), core::ptr::addr_of_mut!(pcws));
            bindings::_printk(b"\x01c\n\0".as_ptr().cast());
        }
    }
}

/// Dump one workqueue if busy.
#[export]
pub(crate) unsafe extern "C" fn show_one_workqueue(wq_opaque: *mut bindings::workqueue_struct) {
    let wq = wq_opaque.cast::<WorkqueueStruct>();
    // SAFETY: upstream diagnostic traversal; printk deferral brackets the
    // locked pwq dump exactly as in the oracle.
    unsafe {
        let mut idle = true;
        let head = core::ptr::addr_of_mut!((*wq).pwqs);
        let mut node = read_once(core::ptr::addr_of!((*wq).pwqs.next));
        while node != head {
            let pwq = container_of!(node, PoolWorkqueue, pwqs_node);
            if (*pwq).nr_active != 0 || !list_empty(core::ptr::addr_of!((*pwq).inactive_works)) {
                idle = false;
                break;
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        if idle {
            return;
        }
        bindings::_printk(
            b"\x016workqueue %s: flags=0x%x\n\0".as_ptr().cast(),
            core::ptr::addr_of!((*wq).name).cast::<c_char>(),
            (*wq).flags,
        );
        node = read_once(core::ptr::addr_of!((*wq).pwqs.next));
        while node != head {
            let pwq = container_of!(node, PoolWorkqueue, pwqs_node);
            let flags = raw_lock_irqsave_pool((*pwq).pool);
            if (*pwq).nr_active != 0 || !list_empty(core::ptr::addr_of!((*pwq).inactive_works)) {
                bindings::__printk_deferred_enter();
                show_pwq_impl(pwq);
                bindings::__printk_deferred_exit();
            }
            raw_unlock_irqrestore_pool((*pwq).pool, flags);
            
            node = read_once(core::ptr::addr_of!((*node).next));
        }
    }
}

unsafe fn show_one_worker_pool(pool: *mut WorkerPool) {
    // SAFETY: upstream diagnostic pool walk under pool lock.
    unsafe {
        let flags = raw_lock_irqsave_pool(pool);
        if (*pool).nr_workers != (*pool).nr_idle {
            let mut hung = 0u64;
            if !list_empty(core::ptr::addr_of!((*pool).worklist)) {
                hung = (jiffies_to_msecs_exact(jiffies_read().wrapping_sub((*pool).last_progress_ts)) / 1000) as u64;
            }
            bindings::__printk_deferred_enter();
            bindings::_printk(b"\x016pool %d:\0".as_ptr().cast(), (*pool).id);
            pr_cont_pool_info_impl(pool);
            bindings::_printk(b"\x01c hung=%lus workers=%d\0".as_ptr().cast(), hung, (*pool).nr_workers);
            if !(*pool).manager.is_null() {
                bindings::_printk(b"\x01c manager: %d\0".as_ptr().cast(), task_pid_nr_exact((*(*pool).manager).task));
            }
            let head = core::ptr::addr_of_mut!((*pool).idle_list);
            let mut node = read_once(core::ptr::addr_of!((*pool).idle_list.next));
            let mut first = true;
            while node != head {
                let worker = node.cast::<Worker>();
                bindings::_printk(
                    b"\x01c %s\0".as_ptr().cast(),
                    if first { b"idle: \0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
                );
                pr_cont_worker_id_impl(worker);
                first = false;
                node = read_once(core::ptr::addr_of!((*node).next));
            }
            bindings::_printk(b"\x01c\n\0".as_ptr().cast());
            bindings::__printk_deferred_exit();
        }
        raw_unlock_irqrestore_pool(pool, flags);
        
    }
}

/// Dump all busy workqueues and pools.
#[export]
pub(crate) unsafe extern "C" fn show_all_workqueues() {
    // SAFETY: upstream RCU diagnostic traversal.
    unsafe {
        rcu_read_lock();
        bindings::_printk(b"\x016Showing busy workqueues and worker pools:\n\0".as_ptr().cast());
        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            show_one_workqueue(wq.cast::<bindings::workqueue_struct>());
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        let mut pi: c_int = 0;
        loop {
            let pool = bindings::idr_get_next(core::ptr::addr_of_mut!(WORKER_POOL_IDR), core::ptr::addr_of_mut!(pi)).cast::<WorkerPool>();
            if pool.is_null() {
                break;
            }
            show_one_worker_pool(pool);
            pi = pi.wrapping_add(1);
        }
        rcu_read_unlock();
    }
}

/// Dump busy freezable workqueues.
#[export]
pub(crate) unsafe extern "C" fn show_freezable_workqueues() {
    // SAFETY: upstream RCU diagnostic traversal.
    unsafe {
        rcu_read_lock();
        bindings::_printk(b"\x016Showing freezable workqueues that are still busy:\n\0".as_ptr().cast());
        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            if ((*wq).flags & WQ_FREEZABLE) != 0 {
                show_one_workqueue(wq.cast::<bindings::workqueue_struct>());
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        rcu_read_unlock();
    }
}

/// Format a worker task name for proc reporting.
#[export]
pub(crate) unsafe extern "C" fn wq_worker_comm(buf: *mut c_char, size: usize, task: *mut bindings::task_struct) {
    // SAFETY: exact upstream proc reporting serialization through
    // wq_pool_attach_mutex.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        if ((*task).flags & PF_WQ_WORKER) != 0 {
            let worker = bindings::kthread_data(task).cast::<Worker>();
            let pool = (*worker).pool;
            let off = format_worker_id_exact(buf, size, worker, pool);
            if !pool.is_null() {
                bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
                if array_read_exact(core::ptr::addr_of!((*worker).desc).cast::<c_char>(), 0) != 0 {
                    let plus = !(*worker).current_work.is_null();
                    bindings::scnprintf(
                        buf.add(off as usize),
                        size.saturating_sub(off as usize),
                        if plus { b"+%s\0".as_ptr().cast() } else { b"-%s\0".as_ptr().cast() },
                        (*worker).desc.as_ptr(),
                    );
                }
                bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
            }
        } else {
            let _ = strscpy_exact(buf, core::ptr::addr_of!((*task).comm).cast::<c_char>(), size);
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
    }
}

// ---- CPU hotplug and synchronous work-on-CPU -----------------------------------

unsafe fn unbind_workers(cpu: c_int) {
    // SAFETY: CPU-hotplug local-CPU callback context; attach mutex and pool
    // locking exactly match upstream.
    unsafe {
        for i in 0..NR_STD_WORKER_POOLS {
            let pool = per_cpu_ptr_exact(cpu_worker_pools_base(), cpu).add(i);
            bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));

            let whead = core::ptr::addr_of_mut!((*pool).workers);
            let mut wnode = read_once(core::ptr::addr_of!((*pool).workers.next));
            while wnode != whead {
                let worker = container_of!(wnode, Worker, node);
                (*worker).flags |= WORKER_UNBOUND;
                wnode = read_once(core::ptr::addr_of!((*wnode).next));
            }
            (*pool).flags |= POOL_DISASSOCIATED;
            (*pool).nr_running = 0;
            let _ = kick_pool(pool);
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));

            wnode = read_once(core::ptr::addr_of!((*pool).workers.next));
            while wnode != whead {
                let worker = container_of!(wnode, Worker, node);
                unbind_worker_exact(worker);
                wnode = read_once(core::ptr::addr_of!((*wnode).next));
            }
            bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        }
    }
}

unsafe fn rebind_workers(pool: *mut WorkerPool) {
    // SAFETY: caller holds wq_pool_attach_mutex during CPU online hotplug.
    unsafe {
        let head = core::ptr::addr_of_mut!((*pool).workers);
        let mut node = read_once(core::ptr::addr_of!((*pool).workers.next));
        while node != head {
            let worker = container_of!(node, Worker, node);
            bindings::kthread_set_per_cpu((*worker).task, (*pool).cpu);
            let _ = bindings::set_cpus_allowed_ptr((*worker).task, pool_allowed_cpus_exact(pool));
            node = read_once(core::ptr::addr_of!((*node).next));
        }

        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        (*pool).flags &= !POOL_DISASSOCIATED;
        node = read_once(core::ptr::addr_of!((*pool).workers.next));
        while node != head {
            let worker = container_of!(node, Worker, node);
            let mut worker_flags = (*worker).flags;
            worker_flags |= WORKER_REBOUND;
            worker_flags &= !WORKER_UNBOUND;
            write_once(core::ptr::addr_of_mut!((*worker).flags), worker_flags);
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
    }
}

unsafe fn restore_unbound_workers_cpumask(pool: *mut WorkerPool, cpu: c_int) {
    // SAFETY: caller holds wq_pool_attach_mutex; cpumask.0 is upstream's hotplug
    // static temporary and is serialized by CPU hotplug plus the mutex.
    unsafe {
        if !cpumask_test_cpu_exact(cpu, core::ptr::addr_of!((*(*pool).attrs).cpumask).cast::<bindings::cpumask>()) {
            return;
        }
        let tmp = core::ptr::addr_of_mut!(RESTORE_UNBOUND_CPUMASK);
        cpumask_and_exact(
            tmp,
            core::ptr::addr_of!((*(*pool).attrs).cpumask).cast::<bindings::cpumask>(),
            cpu_online_mask_ptr(),
        );
        let head = core::ptr::addr_of_mut!((*pool).workers);
        let mut node = read_once(core::ptr::addr_of!((*pool).workers.next));
        while node != head {
            let worker = container_of!(node, Worker, node);
            let _ = bindings::set_cpus_allowed_ptr((*worker).task, tmp);
            node = read_once(core::ptr::addr_of!((*node).next));
        }
    }
}

/// Prepare worker pools for a CPU.
#[export]
pub(crate) unsafe extern "C" fn workqueue_prepare_cpu(cpu: c_uint) -> c_int {
    // SAFETY: hotplug preparation callback; possible CPU pool storage is valid.
    unsafe {
        for i in 0..NR_STD_WORKER_POOLS {
            let pool = per_cpu_ptr_exact(cpu_worker_pools_base(), cpu as c_int).add(i);
            if (*pool).nr_workers != 0 {
                continue;
            }
            if create_worker(pool).is_null() {
                return -ENOMEM;
            }
        }
    }
    0
}

#[inline(always)]
unsafe fn for_each_cpu_in_mask(mask: *const bindings::cpumask, mut f: impl FnMut(c_int)) {
    // SAFETY: valid cpumask storage.  Upstream for_each_cpu() scans the
    // compile-time small_cpumask_bits width (NR_CPUS=2), not nr_cpu_ids.
    unsafe {
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, mask) {
                f(cpu);
            }
        }
    }
}

/// Bring workqueue state online for a CPU.
#[export]
pub(crate) unsafe extern "C" fn workqueue_online_cpu(cpu: c_uint) -> c_int {
    // SAFETY: hotplug online callback and upstream global pool mutex ordering.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        cpumask_set_cpu_exact(cpu, cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_ONLINE_CPUMASK)));

        let mut pi: c_int = 0;
        loop {
            let pool = bindings::idr_get_next(core::ptr::addr_of_mut!(WORKER_POOL_IDR), core::ptr::addr_of_mut!(pi)).cast::<WorkerPool>();
            if pool.is_null() {
                break;
            }
            pi = pi.wrapping_add(1);
            if ((*pool).flags & POOL_BH) != 0 {
                continue;
            }
            bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
            if (*pool).cpu == cpu as c_int {
                rebind_workers(pool);
            } else if (*pool).cpu < 0 {
                restore_unbound_workers_cpumask(pool, cpu as c_int);
            }
            bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        }

        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            if ((*wq).flags & WQ_UNBOUND) != 0 {
                let pt = wqattrs_pod_type((*wq).attrs);
                let pod = *(*pt).cpu_pod.add(cpu as usize);
                let mask = (*pt).pod_cpus.add(pod as usize).cast::<bindings::cpumask>();
                for_each_cpu_in_mask(mask, |tcpu| {
                    crate::workqueue_pwq::unbound_wq_update_pwq(wq, tcpu);
                });
                bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
                wq_update_node_max_active(wq, -1);
                bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
    }
    0
}

/// Take workqueue state offline for a CPU.
#[export]
pub(crate) unsafe extern "C" fn workqueue_offline_cpu(cpu: c_uint) -> c_int {
    // SAFETY: hotplug down callback executes on the outgoing CPU as upstream
    // requires; the smp-processor check has no diagnostic surface in this config.
    unsafe {
        if cpu as c_int != smp_processor_id_exact() {
            return -1;
        }
        unbind_workers(cpu as c_int);

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        cpumask_clear_cpu_exact(cpu as c_int, cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_ONLINE_CPUMASK)));
        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            if ((*wq).flags & WQ_UNBOUND) != 0 {
                let pt = wqattrs_pod_type((*wq).attrs);
                let pod = *(*pt).cpu_pod.add(cpu as usize);
                let mask = (*pt).pod_cpus.add(pod as usize).cast::<bindings::cpumask>();
                for_each_cpu_in_mask(mask, |tcpu| {
                    crate::workqueue_pwq::unbound_wq_update_pwq(wq, tcpu);
                });
                bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
                wq_update_node_max_active(wq, cpu as c_int);
                bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
    }
    0
}

#[inline(never)]
#[export_name = "work_for_cpu_fn"]
pub(crate) unsafe extern "C" fn work_for_cpu_fn(work: *mut bindings::work_struct) {
    // SAFETY: work is embedded in the caller's live WorkForCpu stack object.
    unsafe {
        let wfc = container_of!(work, WorkForCpu, work);
        match (*wfc).fn_ {
            Some(f) => (*wfc).ret = f((*wfc).arg),
            // Upstream calls the function pointer unconditionally; a null
            // pointer is outside the work_on_cpu_key() caller contract.
            None => core::hint::unreachable_unchecked(),
        }
    }
}

/// Run a function synchronously on a particular CPU.
#[export]
pub(crate) unsafe extern "C" fn work_on_cpu_key(
    cpu: c_int,
    fn_: Option<unsafe extern "C" fn(*mut c_void) -> c_long>,
    arg: *mut c_void,
    _key: *mut bindings::lock_class_key,
) -> c_long {
    // SAFETY: caller guarantees CPU lifetime; wfc remains live until flushed,
    unsafe {
        let mut wfc: WorkForCpu = zeroed_c_storage!();
        wfc.fn_ = fn_;
        wfc.arg = arg;
        init_work_exact(core::ptr::addr_of_mut!(wfc.work), Some(work_for_cpu_fn));
        schedule_work_on_inline(cpu, core::ptr::addr_of_mut!(wfc.work));
        flush_work(core::ptr::addr_of_mut!(wfc.work));
        wfc.ret
    }
}
