// SPDX-License-Identifier: GPL-2.0
//! Pool-workqueue lifetime, concurrency accounting, worker-pool allocation,
//! and unbound affinity application for the Linux 7.3.7 workqueue port.

use kernel::bindings;
use kernel::prelude::export;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

use crate::workqueue_abi::*;
use crate::workqueue_api::{cancel_work_sync, unbound_pwq, unbound_pwq_slot};
use crate::workqueue_pool::{
    alloc_worker_exact, create_worker, detach_dying_workers, first_idle_worker,
    format_worker_id_exact, idle_cull_fn, idle_worker_timeout, kick_pool, mayday_cursor_func,
    move_linked_works_exact, pool_mayday_timeout, reap_dying_workers_exact,
    rescuer_thread_entry, set_worker_dying_exact,
};

#[inline(always)]
unsafe fn zero_init_lock(lock: *mut bindings::raw_spinlock_t) {
    // SAFETY: valid lock storage during object initialization.  In this config
    // raw_spin_lock_init() is the all-zero qspinlock state.
    unsafe {
        core::ptr::write_bytes(lock.cast::<u8>(), 0, core::mem::size_of::<bindings::raw_spinlock_t>());
    }
}

#[inline(always)]
unsafe fn xa_init_flags_exact(xa: *mut bindings::xarray, flags: bindings::gfp_t) {
    // SAFETY: valid xarray storage during object initialization.
    unsafe {
        zero_init_lock(core::ptr::addr_of_mut!((*xa).xa_lock).cast::<bindings::raw_spinlock_t>());
        (*xa).xa_flags = flags;
        (*xa).xa_head = core::ptr::null_mut();
    }
}

#[inline(always)]
pub(crate) unsafe fn ida_init_exact(ida: *mut bindings::ida) {
    // SAFETY: valid ida storage during object initialization.  XA_FLAGS_ALLOC
    // plus XA_LOCK_IRQ is exactly IDA_INIT_FLAGS in this config.
    unsafe {
        xa_init_flags_exact(core::ptr::addr_of_mut!((*ida).xa), bindings::XA_FLAGS_ALLOC | 1);
    }
}

#[inline(always)]
pub(crate) unsafe fn idr_init_exact(idr: *mut bindings::idr) {
    // SAFETY: valid idr storage during object initialization.  IDR_RT_MARKER is
    // ROOT_IS_IDR|ROOT_TAG(0), numerically XA_FLAGS_ALLOC in this config.
    unsafe {
        xa_init_flags_exact(core::ptr::addr_of_mut!((*idr).idr_rt), bindings::XA_FLAGS_ALLOC);
        (*idr).idr_base = 0;
        (*idr).idr_next = 0;
    }
}

#[inline(never)]
#[export_name = "worker_pool_assign_id"]
pub(crate) unsafe extern "C" fn worker_pool_assign_id_exact(pool: *mut WorkerPool) -> c_int {
    // SAFETY: caller holds wq_pool_mutex and pool is valid initialized storage.
    unsafe {
        let ret = bindings::idr_alloc(
            core::ptr::addr_of_mut!(WORKER_POOL_IDR),
            pool.cast::<c_void>(),
            0,
            WORK_OFFQ_POOL_NONE as c_int,
            GFP_KERNEL,
        );
        if ret >= 0 {
            (*pool).id = ret;
            0
        } else {
            ret
        }
    }
}

pub(crate) unsafe fn worker_pool_assign_id(pool: *mut WorkerPool) -> c_int {
    // SAFETY: exact helper call contract.
    unsafe { worker_pool_assign_id_exact(pool) }
}

#[inline(never)]
#[export_name = "wq_node_nr_active"]
pub(crate) unsafe extern "C" fn wq_node_nr_active(wq: *mut WorkqueueStruct, node: c_int) -> *mut WqNodeNrActive {
    // SAFETY: wq is unbound with the fixed active-config two-entry node array.
    unsafe {
        bug_on_exact(((*wq).flags & WQ_UNBOUND) == 0);
        let idx = if node == NUMA_NO_NODE { 1usize } else { node as usize };
        array_read_exact(core::ptr::addr_of!((*wq).node_nr_active).cast::<*mut WqNodeNrActive>(), idx)
    }
}

#[inline(never)]
#[export_name = "wq_update_node_max_active"]
pub(crate) unsafe extern "C" fn wq_update_node_max_active(wq: *mut WorkqueueStruct, off_cpu: c_int) {
    // SAFETY: caller holds wq->mutex and wq is initialized/unbound.  The active
    // config has one NUMA node plus the NUMA_NO_NODE fallback entry.
    unsafe {
        if !read_once(core::ptr::addr_of!(WQ_TOPO_INITIALIZED)) {
            return;
        }
        let mut off_cpu = off_cpu;
        let effective = core::ptr::addr_of_mut!((*(*(*unbound_pwq(wq, -1)).pool).attrs).__pod_cpumask).cast::<bindings::cpumask>();
        let min_active = read_once(core::ptr::addr_of!((*wq).min_active));
        let max_active = read_once(core::ptr::addr_of!((*wq).max_active));

        if off_cpu >= 0 && !cpumask_test_cpu_exact(off_cpu, effective) {
            off_cpu = -1;
        }
        let mut total_cpus = cpumask_weight_and_exact(effective, cpu_online_mask_ptr());
        if off_cpu >= 0 {
            total_cpus = total_cpus.wrapping_sub(1);
        }
        if total_cpus == 0 {
            (*wq_node_nr_active(wq, 0)).max = min_active;
            (*wq_node_nr_active(wq, NUMA_NO_NODE)).max = max_active;
            return;
        }

        let mut node_cpus = cpumask_weight_and_exact(effective, cpumask_of_node_exact(0));
        if off_cpu >= 0 && cpu_to_node_exact(off_cpu) == 0 {
            node_cpus = node_cpus.wrapping_sub(1);
        }
        let scaled = max_active.wrapping_mul(node_cpus).wrapping_add(total_cpus).wrapping_sub(1).wrapping_div(total_cpus);
        (*wq_node_nr_active(wq, 0)).max = clamp_int(scaled, min_active, max_active);
        (*wq_node_nr_active(wq, NUMA_NO_NODE)).max = max_active;
    }
}

pub(crate) unsafe fn get_pwq(pwq: *mut PoolWorkqueue) {
    // SAFETY: caller guarantees positive refcnt and matching pool lock.
    unsafe {
        (*pwq).refcnt = (*pwq).refcnt.wrapping_add(1);
    }
}

pub(crate) unsafe fn put_pwq(pwq: *mut PoolWorkqueue) {
    // SAFETY: caller holds matching pool lock; release is deferred exactly as
    // upstream when the final reference is dropped.
    unsafe {
        (*pwq).refcnt = (*pwq).refcnt.wrapping_sub(1);
        if (*pwq).refcnt != 0 {
            return;
        }
        bindings::kthread_queue_work(
            read_once(core::ptr::addr_of!(PWQ_RELEASE_WORKER)),
            core::ptr::addr_of_mut!((*pwq).release_work),
        );
    }
}

#[inline(never)]
#[export_name = "put_pwq_unlocked"]
pub(crate) unsafe extern "C" fn put_pwq_unlocked_impl(pwq: *mut PoolWorkqueue) {
    // SAFETY: pwq may be NULL exactly as upstream; RCU lifetime makes the lock
    // acquisition safe for non-NULL pwqs.
    unsafe {
        if !pwq.is_null() {
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*(*pwq).pool).lock));
            put_pwq(pwq);
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*(*pwq).pool).lock));
        }
    }
}

#[inline(never)]
#[export_name = "tryinc_node_nr_active"]
pub(crate) unsafe extern "C" fn tryinc_node_nr_active(nna: *mut WqNodeNrActive) -> bool {
    // SAFETY: valid node active counter.  This is upstream's relaxed cmpxchg
    // acquisition loop without extra ordering.
    unsafe {
        let max = read_once(core::ptr::addr_of!((*nna).max));
        let mut old = atomic_read_exact(core::ptr::addr_of!((*nna).nr));
        loop {
            if old >= max {
                return false;
            }
            if atomic_try_cmpxchg_relaxed_exact(core::ptr::addr_of_mut!((*nna).nr), core::ptr::addr_of_mut!(old), old.wrapping_add(1)) {
                return true;
            }
        }
    }
}

#[inline(never)]
#[export_name = "pwq_tryinc_nr_active"]
pub(crate) unsafe extern "C" fn pwq_tryinc_nr_active_impl(pwq: *mut PoolWorkqueue, fill: bool) -> bool {
    // SAFETY: caller holds pwq->pool->lock.  Pending-list manipulation follows
    // upstream lock nesting and smp_mb pairing exactly.
    unsafe {
        let wq = (*pwq).wq;
        let pool = (*pwq).pool;
        let mut obtained: bool;

        if (*pool).cpu >= 0 {
            obtained = (*pwq).nr_active < read_once(core::ptr::addr_of!((*wq).max_active));
        } else {
            if (*pwq).plugged {
                return false;
            }
            let nna = wq_node_nr_active(wq, (*pool).node);
            if !list_empty(core::ptr::addr_of!((*pwq).pending_node)) && !fill {
                return false;
            }
            obtained = tryinc_node_nr_active(nna);
            if !obtained {
                bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*nna).lock));
                if list_empty(core::ptr::addr_of!((*pwq).pending_node)) {
                    list_add_tail(core::ptr::addr_of_mut!((*pwq).pending_node), core::ptr::addr_of_mut!((*nna).pending_pwqs));
                } else if !fill {
                    bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*nna).lock));
                    return false;
                }
                smp_mb_exact();
                obtained = tryinc_node_nr_active(nna);
                if obtained && !fill {
                    list_del_init(core::ptr::addr_of_mut!((*pwq).pending_node));
                }
                bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*nna).lock));
            }
        }
        if obtained {
            (*pwq).nr_active = (*pwq).nr_active.wrapping_add(1);
        }
        obtained
    }
}

#[inline(never)]
#[export_name = "__pwq_activate_work"]
pub(crate) unsafe extern "C" fn __pwq_activate_work(pwq: *mut PoolWorkqueue, work: *mut bindings::work_struct) {
    // SAFETY: caller holds pool lock and work is inactive on this pwq.
    unsafe {
        let wdb = work_data_bits(work);
        if list_empty(core::ptr::addr_of!((*(*pwq).pool).worklist)) {
            (*(*pwq).pool).last_progress_ts = jiffies_read();
        }
        move_linked_works_exact(work, core::ptr::addr_of_mut!((*(*pwq).pool).worklist), core::ptr::null_mut());
        bit_clear_nonatomic(WORK_STRUCT_INACTIVE_BIT, wdb);
    }
}

#[inline(never)]
#[export_name = "pwq_activate_first_inactive"]
pub(crate) unsafe extern "C" fn pwq_activate_first_inactive(pwq: *mut PoolWorkqueue, fill: bool) -> bool {
    // SAFETY: caller holds pool lock.
    unsafe {
        let head = core::ptr::addr_of_mut!((*pwq).inactive_works);
        let node = read_once(core::ptr::addr_of!((*pwq).inactive_works.next));
        if node != head && pwq_tryinc_nr_active_impl(pwq, fill) {
            let work = container_of!(node, bindings::work_struct, entry);
            __pwq_activate_work(pwq, work);
            true
        } else {
            false
        }
    }
}

pub(crate) unsafe fn unplug_oldest_pwq(wq: *mut WorkqueueStruct) {
    // SAFETY: caller holds wq->mutex and pwqs is non-empty at upstream call sites.
    unsafe {
        let head = core::ptr::addr_of_mut!((*wq).pwqs);
        let node = read_once(core::ptr::addr_of!((*wq).pwqs.next));
        // list_first_entry_or_null() yields NULL on an empty list and upstream
        // then dereferences it unconditionally: a nonempty pwqs list is part
        // of this function's caller contract.  Keep the same shape rather than
        // adding a Rust-only successful early return.
        let pwq = if node == head { core::ptr::null_mut() } else { container_of!(node, PoolWorkqueue, pwqs_node) };
        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*(*pwq).pool).lock));
        if (*pwq).plugged {
            (*pwq).plugged = false;
            if pwq_activate_first_inactive(pwq, true) {
                let _ = pwq_activate_first_inactive(pwq, false);
                let _ = kick_pool((*pwq).pool);
            }
        }
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*(*pwq).pool).lock));
    }
}

pub(crate) unsafe fn node_activate_pending_pwq(nna: *mut WqNodeNrActive, caller_pool: *mut WorkerPool) {
    // SAFETY: caller_pool lock is held with IRQs disabled.  This reproduces the
    // upstream cross-pool trylock/relock protocol exactly.
    unsafe {
        let mut locked_pool = caller_pool;
        bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*nna).lock));
        'retry: loop {
            let head = core::ptr::addr_of_mut!((*nna).pending_pwqs);
            let node = read_once(core::ptr::addr_of!((*nna).pending_pwqs.next));
            if node == head {
                break 'retry;
            }
            let pwq = container_of!(node, PoolWorkqueue, pending_node);

            if (*pwq).pool != locked_pool {
                bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*locked_pool).lock));
                locked_pool = (*pwq).pool;
                if bindings::_raw_spin_trylock(core::ptr::addr_of_mut!((*locked_pool).lock)) == 0 {
                    bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*nna).lock));
                    bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*locked_pool).lock));
                    bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*nna).lock));
                    continue 'retry;
                }
            }

            let ihead = core::ptr::addr_of_mut!((*pwq).inactive_works);
            let inode = read_once(core::ptr::addr_of!((*pwq).inactive_works.next));
            if inode == ihead {
                list_del_init(core::ptr::addr_of_mut!((*pwq).pending_node));
                continue 'retry;
            }
            let work = container_of!(inode, bindings::work_struct, entry);

            if tryinc_node_nr_active(nna) {
                (*pwq).nr_active = (*pwq).nr_active.wrapping_add(1);
                __pwq_activate_work(pwq, work);
                if list_empty(core::ptr::addr_of!((*pwq).inactive_works)) {
                    list_del_init(core::ptr::addr_of_mut!((*pwq).pending_node));
                } else {
                    list_move_tail(core::ptr::addr_of_mut!((*pwq).pending_node), core::ptr::addr_of_mut!((*nna).pending_pwqs));
                }
                if (*pwq).pool != caller_pool {
                    let _ = kick_pool((*pwq).pool);
                }
            }
            break 'retry;
        }
        bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*nna).lock));
        if locked_pool != caller_pool {
            bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*locked_pool).lock));
            bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*caller_pool).lock));
        }
    }
}

pub(crate) unsafe fn pwq_dec_nr_active(pwq: *mut PoolWorkqueue) {
    // SAFETY: caller holds pwq->pool->lock.  Unbound activation may drop and
    // reacquire that lock through node_activate_pending_pwq().
    unsafe {
        let pool = (*pwq).pool;
        (*pwq).nr_active = (*pwq).nr_active.wrapping_sub(1);
        if (*pool).cpu >= 0 {
            let _ = pwq_activate_first_inactive(pwq, false);
            return;
        }
        let nna = wq_node_nr_active((*pwq).wq, (*pool).node);
        if atomic_dec_return_exact(core::ptr::addr_of_mut!((*nna).nr)) >= read_once(core::ptr::addr_of!((*nna).max)) {
            return;
        }
        if !list_empty(core::ptr::addr_of!((*nna).pending_pwqs)) {
            node_activate_pending_pwq(nna, pool);
        }
    }
}

#[inline(never)]
#[export_name = "pwq_dec_nr_in_flight"]
pub(crate) unsafe extern "C" fn pwq_dec_nr_in_flight_impl(pwq: *mut PoolWorkqueue, work_data: c_ulong) {
    // SAFETY: caller holds pwq->pool->lock; this is the exact flush-tip and
    // reference-drop protocol of upstream.
    unsafe {
        let color = get_work_color(work_data);
        if work_data & WORK_STRUCT_INACTIVE == 0 {
            pwq_dec_nr_active(pwq);
        }
        let inflight = array_ptr_exact(core::ptr::addr_of_mut!((*pwq).nr_in_flight).cast::<c_int>(), color as usize);
        *inflight = (*inflight).wrapping_sub(1);

        if (*pwq).flush_color != color || array_read_exact(core::ptr::addr_of!((*pwq).nr_in_flight).cast::<c_int>(), color as usize) != 0 {
            put_pwq(pwq);
            return;
        }
        (*pwq).flush_color = -1;
        if atomic_dec_and_test_exact(core::ptr::addr_of_mut!((*(*pwq).wq).nr_pwqs_to_flush)) {
            bindings::complete(core::ptr::addr_of_mut!((*(*(*pwq).wq).first_flusher).done));
        }
        put_pwq(pwq);
    }
}

#[inline(always)]
pub(crate) unsafe fn pwq_dec_nr_in_flight(pwq: *mut PoolWorkqueue, work_data: c_ulong) {
    // SAFETY: exact helper call contract.
    unsafe { pwq_dec_nr_in_flight_impl(pwq, work_data) }
}

// ---- Workqueue attributes and worker-pool lifetime ----------------------------

/// Free a workqueue_attrs allocation.
#[export]
pub(crate) unsafe extern "C" fn free_workqueue_attrs(attrs: *mut bindings::workqueue_attrs) {
    // SAFETY: attrs is either NULL or owned alloc_workqueue_attrs storage.  In
    // this config cpumask_var_t is inline storage and free_cpumask_var() is a
    // no-op, so only the object itself is freed.
    unsafe {
        if !attrs.is_null() {
            bindings::kfree(attrs.cast::<c_void>());
        }
    }
}

/// Allocate default workqueue attributes.
#[export]
pub(crate) unsafe extern "C" fn alloc_workqueue_attrs_noprof() -> *mut bindings::workqueue_attrs {
    // SAFETY: fixed-size kernel allocation; failure and initialization exactly
    // match upstream alloc_workqueue_attrs().
    unsafe {
        let attrs = kzalloc_node_const(core::mem::size_of::<bindings::workqueue_attrs>(), GFP_KERNEL, NUMA_NO_NODE)
            .cast::<bindings::workqueue_attrs>();
        if attrs.is_null() {
            return core::ptr::null_mut();
        }
        cpumask_copy_exact(
            core::ptr::addr_of_mut!((*attrs).cpumask).cast::<bindings::cpumask>(),
            cpu_possible_mask_ptr(),
        );
        (*attrs).affn_scope = WQ_AFFN_DFL;
        attrs
    }
}

pub(crate) unsafe fn copy_workqueue_attrs(to: *mut bindings::workqueue_attrs, from: *const bindings::workqueue_attrs) {
    // SAFETY: valid allocated attrs storage at both ends.
    unsafe {
        (*to).nice = (*from).nice;
        cpumask_copy_exact(
            core::ptr::addr_of_mut!((*to).cpumask).cast::<bindings::cpumask>(),
            core::ptr::addr_of!((*from).cpumask).cast::<bindings::cpumask>(),
        );
        cpumask_copy_exact(
            core::ptr::addr_of_mut!((*to).__pod_cpumask).cast::<bindings::cpumask>(),
            core::ptr::addr_of!((*from).__pod_cpumask).cast::<bindings::cpumask>(),
        );
        (*to).affn_strict = (*from).affn_strict;
        (*to).affn_scope = (*from).affn_scope;
        (*to).ordered = (*from).ordered;
    }
}

pub(crate) unsafe fn wqattrs_clear_for_pool(attrs: *mut bindings::workqueue_attrs) {
    // SAFETY: valid attrs storage.
    unsafe {
        (*attrs).affn_scope = WQ_AFFN_NR_TYPES;
        (*attrs).ordered = false;
        if (*attrs).affn_strict {
            cpumask_copy_exact(
                core::ptr::addr_of_mut!((*attrs).cpumask).cast::<bindings::cpumask>(),
                cpu_possible_mask_ptr(),
            );
        }
    }
}

pub(crate) unsafe fn wqattrs_hash(attrs: *const bindings::workqueue_attrs) -> u32 {
    // SAFETY: valid attrs storage.  cpumask backing storage is one word in the
    // active NR_CPUS=2 config, exactly as the oracle's folded jhash length.
    unsafe {
        let mut hash = 0u32;
        hash = jhash_1word_exact((*attrs).nice as u32, hash);
        hash = jhash_1word_exact((*attrs).affn_strict as u32, hash);
        hash = jhash_exact(
            core::ptr::addr_of!((*attrs).__pod_cpumask).cast::<c_void>(),
            core::mem::size_of::<c_ulong>() as u32,
            hash,
        );
        if !(*attrs).affn_strict {
            hash = jhash_exact(
                core::ptr::addr_of!((*attrs).cpumask).cast::<c_void>(),
                core::mem::size_of::<c_ulong>() as u32,
                hash,
            );
        }
        hash
    }
}

#[inline(never)]
#[export_name = "wqattrs_equal"]
pub(crate) unsafe extern "C" fn wqattrs_equal(a: *const bindings::workqueue_attrs, b: *const bindings::workqueue_attrs) -> bool {
    // SAFETY: valid attrs storage at both ends.
    unsafe {
        if (*a).nice != (*b).nice || (*a).affn_strict != (*b).affn_strict {
            return false;
        }
        if !cpumask_equal_exact(
            core::ptr::addr_of!((*a).__pod_cpumask).cast::<bindings::cpumask>(),
            core::ptr::addr_of!((*b).__pod_cpumask).cast::<bindings::cpumask>(),
        ) {
            return false;
        }
        if !(*a).affn_strict
            && !cpumask_equal_exact(
                core::ptr::addr_of!((*a).cpumask).cast::<bindings::cpumask>(),
                core::ptr::addr_of!((*b).cpumask).cast::<bindings::cpumask>(),
            )
        {
            return false;
        }
        true
    }
}

pub(crate) unsafe fn wqattrs_actualize_cpumask(attrs: *mut bindings::workqueue_attrs, unbound_cpumask: *const bindings::cpumask) {
    // SAFETY: valid attrs and mask storage.
    unsafe {
        let mask = core::ptr::addr_of_mut!((*attrs).cpumask).cast::<bindings::cpumask>();
        cpumask_and_exact(mask, mask, unbound_cpumask);
        if cpumask_empty_exact(mask) {
            cpumask_copy_exact(mask, unbound_cpumask);
        }
    }
}

#[inline(never)]
pub(crate) unsafe fn wqattrs_pod_type(attrs: *const bindings::workqueue_attrs) -> *const WqPodType {
    // SAFETY: caller serializes with wq_pool_mutex as upstream.
    unsafe {
        let scope = if (*attrs).affn_scope == WQ_AFFN_DFL {
            read_once(core::ptr::addr_of!(WQ_AFFN_DFL_VALUE))
        } else {
            (*attrs).affn_scope
        };
        let pt = core::ptr::addr_of!(WQ_POD_TYPES).cast::<WqPodType>().add(scope as usize);
        if scope != WQ_AFFN_NR_TYPES && (*pt).nr_pods != 0 {
            pt
        } else {
            let system = core::ptr::addr_of!(WQ_POD_TYPES).cast::<WqPodType>().add(WQ_AFFN_SYSTEM as usize);
            bug_on_exact((*system).nr_pods == 0);
            system
        }
    }
}

#[inline(never)]
#[export_name = "init_worker_pool"]
pub(crate) unsafe extern "C" fn init_worker_pool_exact(pool: *mut WorkerPool) -> c_int {
    // SAFETY: newly zero-allocated pool storage.  All initialization happens in
    // upstream order and failure remains put_unbound_pool()-safe.
    unsafe {
        zero_init_lock(core::ptr::addr_of_mut!((*pool).lock));
        (*pool).id = -1;
        (*pool).cpu = -1;
        (*pool).node = NUMA_NO_NODE;
        (*pool).flags |= POOL_DISASSOCIATED;
        (*pool).last_progress_ts = jiffies_read();
        init_list_head(core::ptr::addr_of_mut!((*pool).worklist));
        init_list_head(core::ptr::addr_of_mut!((*pool).idle_list));
        for i in 0..BUSY_WORKER_HASH_SIZE {
            write_once(core::ptr::addr_of_mut!((*array_ptr_exact(core::ptr::addr_of_mut!((*pool).busy_hash).cast::<bindings::hlist_head>(), i)).first), core::ptr::null_mut());
        }
        init_timer_exact(core::ptr::addr_of_mut!((*pool).idle_timer), Some(idle_worker_timeout), TIMER_DEFERRABLE);
        init_work_exact(core::ptr::addr_of_mut!((*pool).idle_cull_work), Some(idle_cull_fn));
        init_timer_exact(core::ptr::addr_of_mut!((*pool).mayday_timer), Some(pool_mayday_timeout), 0);
        init_list_head(core::ptr::addr_of_mut!((*pool).workers));
        ida_init_exact(core::ptr::addr_of_mut!((*pool).worker_ida));
        init_hlist_node(core::ptr::addr_of_mut!((*pool).hash_node));
        (*pool).refcnt = 1;

        (*pool).attrs = alloc_workqueue_attrs_noprof();
        if (*pool).attrs.is_null() {
            return -ENOMEM;
        }
        wqattrs_clear_for_pool((*pool).attrs);
        0
    }
}

pub(crate) unsafe fn init_worker_pool(pool: *mut WorkerPool) -> c_int {
    // SAFETY: exact helper call contract.
    unsafe { init_worker_pool_exact(pool) }
}

pub(crate) unsafe fn init_node_nr_active(nna: *mut WqNodeNrActive) {
    // SAFETY: valid newly allocated node active object.
    unsafe {
        (*nna).max = WQ_DFL_MIN_ACTIVE;
        atomic_set_exact(core::ptr::addr_of_mut!((*nna).nr), 0);
        zero_init_lock(core::ptr::addr_of_mut!((*nna).lock));
        init_list_head(core::ptr::addr_of_mut!((*nna).pending_pwqs));
    }
}

#[inline(never)]
#[export_name = "free_node_nr_active"]
pub(crate) unsafe extern "C" fn free_node_nr_active(nna_ar: *mut [*mut WqNodeNrActive; 2]) {
    // SAFETY: array belongs to a workqueue being RCU-freed.
    unsafe {
        for i in 0..2usize {
            let p = array_read_exact(nna_ar.cast::<*mut WqNodeNrActive>(), i);
            if !p.is_null() {
                bindings::kfree(p.cast::<c_void>());
                array_write_exact(nna_ar.cast::<*mut WqNodeNrActive>(), i, core::ptr::null_mut());
            }
        }
    }
}

pub(crate) unsafe fn alloc_node_nr_active(nna_ar: *mut [*mut WqNodeNrActive; 2]) -> c_int {
    // SAFETY: array is zero-initialized storage in a newly allocated unbound wq.
    unsafe {
        for node in 0..2usize {
            let alloc_node = if node == 0 { 0 } else { NUMA_NO_NODE };
            let nna = kzalloc_node_const(core::mem::size_of::<WqNodeNrActive>(), GFP_KERNEL, alloc_node).cast::<WqNodeNrActive>();
            if nna.is_null() {
                free_node_nr_active(nna_ar);
                return -ENOMEM;
            }
            init_node_nr_active(nna);
            array_write_exact(nna_ar.cast::<*mut WqNodeNrActive>(), node, nna);
        }
        0
    }
}

#[inline(never)]
#[export_name = "rcu_free_wq"]
pub(crate) unsafe extern "C" fn rcu_free_wq(rcu: *mut bindings::callback_head) {
    // SAFETY: callback head is embedded in a dead workqueue owned by RCU.
    unsafe {
        let wq = container_of!(rcu, WorkqueueStruct, rcu);
        if ((*wq).flags & WQ_UNBOUND) != 0 {
            free_node_nr_active(core::ptr::addr_of_mut!((*wq).node_nr_active));
        }
        bindings::free_percpu((*wq).cpu_pwq.cast::<c_void>());
        free_workqueue_attrs((*wq).attrs);
        bindings::kfree(wq.cast::<c_void>());
    }
}

#[inline(never)]
#[export_name = "rcu_free_pool"]
pub(crate) unsafe extern "C" fn rcu_free_pool(rcu: *mut bindings::callback_head) {
    // SAFETY: callback head is embedded in a dead worker pool owned by RCU.
    unsafe {
        let pool = container_of!(rcu, WorkerPool, rcu);
        bindings::ida_destroy(core::ptr::addr_of_mut!((*pool).worker_ida));
        free_workqueue_attrs((*pool).attrs);
        bindings::kfree(pool.cast::<c_void>());
    }
}

#[inline(always)]
unsafe fn prepare_to_rcuwait_exact(w: *mut bindings::rcuwait) {
    // SAFETY: upstream inline rcuwait preparation; write is a release-style
    // rcu_assign_pointer, which is a compiler barrier plus WRITE_ONCE on x86.
    unsafe {
        compiler_barrier();
        write_once(core::ptr::addr_of_mut!((*w).task), current_exact());
    }
}

#[inline(never)]
#[export_name = "put_unbound_pool"]
pub(crate) unsafe extern "C" fn put_unbound_pool(pool: *mut WorkerPool) {
    // SAFETY: caller holds wq_pool_mutex; destruction follows upstream's
    // manager exclusion, cull, timer shutdown, and RCU-free sequence exactly.
    unsafe {
        (*pool).refcnt = (*pool).refcnt.wrapping_sub(1);
        if (*pool).refcnt != 0 {
            return;
        }
        if (*pool).cpu >= 0 || !list_empty(core::ptr::addr_of!((*pool).worklist)) {
            return;
        }

        if (*pool).id >= 0 {
            bindings::idr_remove(core::ptr::addr_of_mut!(WORKER_POOL_IDR), (*pool).id as c_ulong);
        }
        hlist_del_init(core::ptr::addr_of_mut!((*pool).hash_node));

        let mut cull_list: bindings::list_head = zeroed_c_storage!();
        init_list_head(core::ptr::addr_of_mut!(cull_list));

        loop {
            prepare_to_rcuwait_exact(core::ptr::addr_of_mut!(MANAGER_WAIT));
            loop {
                set_current_state_exact(TASK_UNINTERRUPTIBLE);
                if ((*pool).flags & POOL_MANAGER_ACTIVE) == 0 {
                    break;
                }
                bindings::schedule();
            }
            bindings::finish_rcuwait(core::ptr::addr_of_mut!(MANAGER_WAIT));

            bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
            if ((*pool).flags & POOL_MANAGER_ACTIVE) == 0 {
                (*pool).flags |= POOL_MANAGER_ACTIVE;
                break;
            }
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
            bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        }

        loop {
            let worker = first_idle_worker(pool);
            if worker.is_null() {
                break;
            }
            set_worker_dying_exact(worker, core::ptr::addr_of_mut!(cull_list));
        }
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));

        detach_dying_workers(core::ptr::addr_of_mut!(cull_list));
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        reap_dying_workers_exact(core::ptr::addr_of_mut!(cull_list));

        bindings::timer_delete_sync(core::ptr::addr_of_mut!((*pool).idle_timer));
        cancel_work_sync(core::ptr::addr_of_mut!((*pool).idle_cull_work));
        bindings::timer_delete_sync(core::ptr::addr_of_mut!((*pool).mayday_timer));

        bindings::call_rcu(core::ptr::addr_of_mut!((*pool).rcu), Some(rcu_free_pool));
    }
}

// ---- Unbound pool lookup, pwq release, and affinity application ----------------

#[inline(always)]
fn hash32_exact(val: u32, bits: u32) -> u32 {
    val.wrapping_mul(0x61c8_8647) >> (32 - bits)
}

pub(crate) unsafe fn get_unbound_pool(attrs: *const bindings::workqueue_attrs) -> *mut WorkerPool {
    // SAFETY: caller holds wq_pool_mutex; hash and attrs lifetime follow
    // upstream's pool-sharing protocol exactly.
    unsafe {
        let pt = core::ptr::addr_of!(WQ_POD_TYPES).cast::<WqPodType>().add(WQ_AFFN_NUMA as usize);
        let hash = wqattrs_hash(attrs);
        let bucket = hash32_exact(hash, UNBOUND_POOL_HASH_ORDER) as usize;
        let mut node = read_once(core::ptr::addr_of!((*array_ptr_exact(core::ptr::addr_of_mut!(UNBOUND_POOL_HASH).cast::<bindings::hlist_head>(), bucket)).first));
        while !node.is_null() {
            let pool = container_of!(node, WorkerPool, hash_node);
            if wqattrs_equal((*pool).attrs, attrs) {
                (*pool).refcnt = (*pool).refcnt.wrapping_add(1);
                return pool;
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }

        let mut node_id = NUMA_NO_NODE;
        for pod in 0..(*pt).nr_pods {
            let pod_mask = (*pt).pod_cpus.add(pod as usize).cast::<bindings::cpumask>();
            if cpumask_subset_exact(
                core::ptr::addr_of!((*attrs).__pod_cpumask).cast::<bindings::cpumask>(),
                pod_mask,
            ) {
                node_id = *(*pt).pod_node.add(pod as usize);
                break;
            }
        }

        let pool = kzalloc_node_const(core::mem::size_of::<WorkerPool>(), GFP_KERNEL, node_id).cast::<WorkerPool>();
        if pool.is_null() || init_worker_pool(pool) < 0 {
            if !pool.is_null() {
                put_unbound_pool(pool);
            }
            return core::ptr::null_mut();
        }
        (*pool).node = node_id;
        copy_workqueue_attrs((*pool).attrs, attrs);
        wqattrs_clear_for_pool((*pool).attrs);
        if worker_pool_assign_id(pool) < 0 {
            put_unbound_pool(pool);
            return core::ptr::null_mut();
        }
        if read_once(core::ptr::addr_of!(WQ_ONLINE)) && create_worker(pool).is_null() {
            put_unbound_pool(pool);
            return core::ptr::null_mut();
        }
        hlist_add_head(core::ptr::addr_of_mut!((*pool).hash_node), array_ptr_exact(core::ptr::addr_of_mut!(UNBOUND_POOL_HASH).cast::<bindings::hlist_head>(), bucket));
        pool
    }
}

#[inline(never)]
#[export_name = "pwq_release_workfn"]
pub(crate) unsafe extern "C" fn pwq_release_workfn(work: *mut bindings::kthread_work) {
    // SAFETY: kthread work is embedded in a zero-refcount pwq owned by the
    // release worker.  RCU freeing and last-pwq workqueue freeing match upstream.
    unsafe {
        let pwq = container_of!(work, PoolWorkqueue, release_work);
        let wq = (*pwq).wq;
        let pool = (*pwq).pool;
        let mut is_last = false;

        if !list_empty(core::ptr::addr_of!((*pwq).pwqs_node)) {
            bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
            list_del_rcu(core::ptr::addr_of_mut!((*pwq).pwqs_node));
            is_last = list_empty(core::ptr::addr_of!((*wq).pwqs));
            if !is_last && ((*wq).flags & __WQ_ORDERED) != 0 {
                unplug_oldest_pwq(wq);
            }
            bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
        }

        if !list_empty(core::ptr::addr_of!((*pwq).pending_node)) {
            let nna = wq_node_nr_active((*pwq).wq, (*pool).node);
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*nna).lock));
            list_del_init(core::ptr::addr_of_mut!((*pwq).pending_node));
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*nna).lock));
        }

        if (*pool).cpu < 0 {
            bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
            put_unbound_pool(pool);
            bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        }

        if !pwq.is_null() {
            bindings::kvfree_call_rcu(
                core::ptr::addr_of_mut!((*pwq).rcu).cast::<bindings::kvfree_rcu_head>(),
                pwq.cast::<c_void>(),
            );
        }

        if is_last {
            bindings::call_rcu(core::ptr::addr_of_mut!((*wq).rcu), Some(rcu_free_wq));
        }
    }
}

#[inline(never)]
#[export_name = "init_pwq"]
pub(crate) unsafe extern "C" fn init_pwq(pwq: *mut PoolWorkqueue, wq: *mut WorkqueueStruct, pool: *mut WorkerPool) {
    // SAFETY: pwq is newly allocated 256-byte-aligned cache storage and wq/pool
    // are valid.  Full zero initialization precedes field publication exactly.
    unsafe {
        bug_on_exact((pwq as c_ulong & !WORK_STRUCT_PWQ_MASK) != 0);
        zero_qwords_exact(pwq.cast::<c_void>(), core::mem::size_of::<PoolWorkqueue>());
        (*pwq).pool = pool;
        (*pwq).wq = wq;
        (*pwq).flush_color = -1;
        (*pwq).refcnt = 1;
        init_list_head(core::ptr::addr_of_mut!((*pwq).inactive_works));
        init_list_head(core::ptr::addr_of_mut!((*pwq).pending_node));
        init_list_head(core::ptr::addr_of_mut!((*pwq).pwqs_node));
        init_list_head(core::ptr::addr_of_mut!((*pwq).mayday_node));
        init_kthread_work_exact(core::ptr::addr_of_mut!((*pwq).release_work), Some(pwq_release_workfn));
        init_work_exact(core::ptr::addr_of_mut!((*pwq).mayday_cursor), Some(mayday_cursor_func));
        atomic_long_set_exact(
            core::ptr::addr_of_mut!((*pwq).mayday_cursor.data),
            (pwq as c_ulong) | WORK_STRUCT_PENDING | WORK_STRUCT_PWQ | WORK_STRUCT_INACTIVE,
        );
    }
}

pub(crate) unsafe fn link_pwq(pwq: *mut PoolWorkqueue) {
    // SAFETY: caller holds pwq->wq->mutex.
    unsafe {
        let wq = (*pwq).wq;
        if !list_empty(core::ptr::addr_of!((*pwq).pwqs_node)) {
            return;
        }
        (*pwq).work_color = (*wq).work_color;
        list_add_tail_rcu(core::ptr::addr_of_mut!((*pwq).pwqs_node), core::ptr::addr_of_mut!((*wq).pwqs));
    }
}

pub(crate) unsafe fn get_percpu_pool(wq: *mut WorkqueueStruct, cpu: c_int) -> *mut WorkerPool {
    // SAFETY: valid initialized workqueue flags and possible CPU.
    unsafe {
        let highpri = ((*wq).flags & WQ_HIGHPRI) != 0;
        let base = if ((*wq).flags & WQ_BH) != 0 {
            bh_worker_pools_base()
        } else {
            cpu_worker_pools_base()
        };
        per_cpu_ptr_exact(base, cpu).add(highpri as usize)
    }
}

#[inline(never)]
#[export_name = "alloc_pwq"]
pub(crate) unsafe extern "C" fn alloc_pwq(wq: *mut WorkqueueStruct, attrs: *const bindings::workqueue_attrs) -> *mut PoolWorkqueue {
    // SAFETY: caller holds wq_pool_mutex; allocation and pool reference cleanup
    // exactly match upstream alloc_pwq().
    unsafe {
        let pool = get_unbound_pool(attrs);
        if pool.is_null() {
            return core::ptr::null_mut();
        }
        let pwq = bindings::kmem_cache_alloc_node_noprof(
            read_once(core::ptr::addr_of!(PWQ_CACHE)),
            GFP_KERNEL,
            (*pool).node,
        ).cast::<PoolWorkqueue>();
        if pwq.is_null() {
            put_unbound_pool(pool);
            return core::ptr::null_mut();
        }
        init_pwq(pwq, wq, pool);
        pwq
    }
}

#[inline(never)]
#[export_name = "wq_calc_pod_cpumask"]
pub(crate) unsafe extern "C" fn wq_calc_pod_cpumask(attrs: *mut bindings::workqueue_attrs, cpu: c_int) {
    // SAFETY: valid attrs and possible CPU; caller ensures pod stability.
    unsafe {
        let pt = wqattrs_pod_type(attrs);
        let pod = *(*pt).cpu_pod.add(cpu as usize);
        let pod_cpus = (*pt).pod_cpus.add(pod as usize).cast::<bindings::cpumask>();
        let out = core::ptr::addr_of_mut!((*attrs).__pod_cpumask).cast::<bindings::cpumask>();
        cpumask_and_exact(out, pod_cpus, core::ptr::addr_of!((*attrs).cpumask).cast::<bindings::cpumask>());
        if !cpumask_intersects_exact(out, cpumask_var_const_ptr(core::ptr::addr_of!(WQ_ONLINE_CPUMASK))) {
            cpumask_copy_exact(out, core::ptr::addr_of!((*attrs).cpumask).cast::<bindings::cpumask>());
        }
    }
}

#[inline(never)]
#[export_name = "install_unbound_pwq"]
pub(crate) unsafe extern "C" fn install_unbound_pwq(
    wq: *mut WorkqueueStruct,
    cpu: c_int,
    pwq: *mut PoolWorkqueue,
) -> *mut PoolWorkqueue {
    // SAFETY: caller holds both wq_pool_mutex and wq->mutex.  x86 release
    // assignment is WRITE_ONCE plus compiler barrier exactly as rcu_assign.
    unsafe {
        let slot = unbound_pwq_slot(wq, cpu);
        link_pwq(pwq);
        let old = read_once(slot.cast_const());
        compiler_barrier();
        write_once(slot, pwq);
        old
    }
}

#[inline(never)]
#[export_name = "apply_wqattrs_cleanup"]
pub(crate) unsafe extern "C" fn apply_wqattrs_cleanup(ctx: *mut ApplyWqattrsCtx) {
    // SAFETY: ctx is either NULL or an apply transaction allocation.  pwq slots
    // hold either new pwqs before commit or old pwqs after commit.
    unsafe {
        if ctx.is_null() {
            return;
        }
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                put_pwq_unlocked_impl(array_read_exact(core::ptr::addr_of_mut!((*ctx).pwq_tbl).cast::<*mut PoolWorkqueue>(), cpu as usize));
            }
        }
        put_pwq_unlocked_impl((*ctx).dfl_pwq);
        free_workqueue_attrs((*ctx).attrs);
        bindings::kfree(ctx.cast::<c_void>());
    }
}

#[inline(never)]
#[export_name = "apply_wqattrs_prepare"]
pub(crate) unsafe extern "C" fn apply_wqattrs_prepare(
    wq: *mut WorkqueueStruct,
    attrs: *const bindings::workqueue_attrs,
    unbound_cpumask: *const bindings::cpumask,
) -> *mut ApplyWqattrsCtx {
    // SAFETY: caller holds wq_pool_mutex.  The fixed active-config ctx layout
    // has space for all possible CPUs because nr_cpu_ids cannot exceed 2.
    unsafe {
        if (*attrs).affn_scope >= WQ_AFFN_NR_TYPES {
            return err_ptr(-EINVAL).cast::<ApplyWqattrsCtx>();
        }
        // kzalloc_flex(*ctx, pwq_tbl, nr_cpu_ids) uses the runtime ID width.
        // The Rust mirror materializes NR_CPUS slots for type layout, but the
        // allocation size must remain dynamic for exact small-machine behavior.
        let bytes = core::mem::offset_of!(ApplyWqattrsCtx, pwq_tbl)
            .wrapping_add((nr_cpu_ids_read() as usize).wrapping_mul(core::mem::size_of::<*mut PoolWorkqueue>()));
        let ctx = kzalloc_noprof_variable(bytes, GFP_KERNEL).cast::<ApplyWqattrsCtx>();
        let new_attrs = alloc_workqueue_attrs_noprof();
        if ctx.is_null() || new_attrs.is_null() {
            free_workqueue_attrs(new_attrs);
            apply_wqattrs_cleanup(ctx);
            return err_ptr(-ENOMEM).cast::<ApplyWqattrsCtx>();
        }

        copy_workqueue_attrs(new_attrs, attrs);
        wqattrs_actualize_cpumask(new_attrs, unbound_cpumask);
        cpumask_copy_exact(
            core::ptr::addr_of_mut!((*new_attrs).__pod_cpumask).cast::<bindings::cpumask>(),
            core::ptr::addr_of!((*new_attrs).cpumask).cast::<bindings::cpumask>(),
        );
        (*ctx).dfl_pwq = alloc_pwq(wq, new_attrs);
        if (*ctx).dfl_pwq.is_null() {
            free_workqueue_attrs(new_attrs);
            apply_wqattrs_cleanup(ctx);
            return err_ptr(-ENOMEM).cast::<ApplyWqattrsCtx>();
        }

        for cpu in 0..NR_CPUS as c_int {
            if !cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                continue;
            }
            if (*new_attrs).ordered {
                (*(*ctx).dfl_pwq).refcnt = (*(*ctx).dfl_pwq).refcnt.wrapping_add(1);
                array_write_exact(core::ptr::addr_of_mut!((*ctx).pwq_tbl).cast::<*mut PoolWorkqueue>(), cpu as usize, (*ctx).dfl_pwq);
            } else {
                wq_calc_pod_cpumask(new_attrs, cpu);
                array_write_exact(core::ptr::addr_of_mut!((*ctx).pwq_tbl).cast::<*mut PoolWorkqueue>(), cpu as usize, alloc_pwq(wq, new_attrs));
                if array_read_exact(core::ptr::addr_of_mut!((*ctx).pwq_tbl).cast::<*mut PoolWorkqueue>(), cpu as usize).is_null() {
                    free_workqueue_attrs(new_attrs);
                    apply_wqattrs_cleanup(ctx);
                    return err_ptr(-ENOMEM).cast::<ApplyWqattrsCtx>();
                }
            }
        }

        copy_workqueue_attrs(new_attrs, attrs);
        let cpumask = core::ptr::addr_of_mut!((*new_attrs).cpumask).cast::<bindings::cpumask>();
        cpumask_and_exact(cpumask, cpumask, cpu_possible_mask_ptr());
        cpumask_copy_exact(
            core::ptr::addr_of_mut!((*new_attrs).__pod_cpumask).cast::<bindings::cpumask>(),
            cpumask,
        );
        (*ctx).attrs = new_attrs;

        if ((*wq).flags & __WQ_ORDERED) != 0 && !list_empty(core::ptr::addr_of!((*wq).pwqs)) {
            (*(*ctx).dfl_pwq).plugged = true;
        }
        (*ctx).wq = wq;
        ctx
    }
}

#[inline(never)]
#[export_name = "apply_wqattrs_commit"]
pub(crate) unsafe extern "C" fn apply_wqattrs_commit(ctx: *mut ApplyWqattrsCtx) {
    // SAFETY: prepared ctx and caller holds wq_pool_mutex.  On return ctx owns
    // the replaced old pwqs, exactly upstream.
    unsafe {
        let wq = (*ctx).wq;
        bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
        copy_workqueue_attrs((*wq).attrs, (*ctx).attrs);
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                let new_slot = install_unbound_pwq(wq, cpu, array_read_exact(core::ptr::addr_of_mut!((*ctx).pwq_tbl).cast::<*mut PoolWorkqueue>(), cpu as usize));
                array_write_exact(core::ptr::addr_of_mut!((*ctx).pwq_tbl).cast::<*mut PoolWorkqueue>(), cpu as usize, new_slot);
            }
        }
        (*ctx).dfl_pwq = install_unbound_pwq(wq, -1, (*ctx).dfl_pwq);
        if ((*wq).flags & WQ_UNBOUND) != 0 {
            wq_update_node_max_active(wq, -1);
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
    }
}

#[inline(never)]
#[export_name = "apply_workqueue_attrs_locked"]
pub(crate) unsafe extern "C" fn apply_workqueue_attrs_locked(
    wq: *mut WorkqueueStruct,
    attrs: *const bindings::workqueue_attrs,
) -> c_int {
    // SAFETY: caller holds wq_pool_mutex.
    unsafe {
        if ((*wq).flags & WQ_UNBOUND) == 0 {
            return -EINVAL;
        }
        let ctx = apply_wqattrs_prepare(wq, attrs, cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK)));
        if is_err(ctx.cast::<c_void>()) {
            return ptr_err(ctx.cast::<c_void>());
        }
        apply_wqattrs_commit(ctx);
        apply_wqattrs_cleanup(ctx);
        0
    }
}

/// Apply new attributes to an unbound workqueue.
#[export]
pub(crate) unsafe extern "C" fn apply_workqueue_attrs(
    wq: *mut bindings::workqueue_struct,
    attrs: *const bindings::workqueue_attrs,
) -> c_int {
    // SAFETY: valid workqueue and attrs by upstream public API contract.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        let ret = apply_workqueue_attrs_locked(wq.cast::<WorkqueueStruct>(), attrs);
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        ret
    }
}

#[inline(never)]
#[export_name = "unbound_wq_update_pwq"]
pub(crate) unsafe extern "C" fn unbound_wq_update_pwq(wq: *mut WorkqueueStruct, cpu: c_int) {
    // SAFETY: caller holds wq_pool_mutex and CPU hotplug exclusion.  The shared
    // attrs buffer and dfl-pwq fallback are exactly upstream.
    unsafe {
        if ((*wq).flags & WQ_UNBOUND) == 0 || (*(*wq).attrs).ordered {
            return;
        }
        let target_attrs = read_once(core::ptr::addr_of!(UNBOUND_WQ_UPDATE_PWQ_ATTRS_BUF));
        copy_workqueue_attrs(target_attrs, (*wq).attrs);
        wqattrs_actualize_cpumask(target_attrs, cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK)));
        wq_calc_pod_cpumask(target_attrs, cpu);
        let current = unbound_pwq(wq, cpu);
        if wqattrs_equal(target_attrs, (*(*current).pool).attrs) {
            return;
        }

        let old_pwq: *mut PoolWorkqueue;
        let pwq = alloc_pwq(wq, target_attrs);
        if !pwq.is_null() {
            bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
            old_pwq = install_unbound_pwq(wq, cpu, pwq);
        } else {
            // Upstream reports the allocation failure before entering
            // wq->mutex, then takes the default-pwq fallback path.
            bindings::_printk(
                b"\x014workqueue: allocation failed while updating CPU pod affinity of \"%s\"\n\0".as_ptr().cast(),
                core::ptr::addr_of!((*wq).name).cast::<c_char>(),
            );
            bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
            let dfl = unbound_pwq(wq, -1);
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*(*dfl).pool).lock));
            get_pwq(dfl);
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*(*dfl).pool).lock));
            old_pwq = install_unbound_pwq(wq, cpu, dfl);
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
        put_pwq_unlocked_impl(old_pwq);
    }
}

// ---- Per-CPU pwq installation and rescuer creation -----------------------------

pub(crate) unsafe fn alloc_and_link_percpu_pwqs(wq: *mut WorkqueueStruct) -> c_int {
    // SAFETY: wq is unpublished during upstream creation; per-cpu slots are
    // installed with rcu assignment in possible-CPU order exactly as upstream.
    unsafe {
        for cpu in 0..NR_CPUS as c_int {
            if !cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                continue;
            }
            let pool = get_percpu_pool(wq, cpu);
            let pwq = bindings::kmem_cache_alloc_node_noprof(
                read_once(core::ptr::addr_of!(PWQ_CACHE)),
                GFP_KERNEL,
                (*pool).node,
            ).cast::<PoolWorkqueue>();
            if pwq.is_null() {
                return -ENOMEM;
            }
            init_pwq(pwq, wq, pool);
            bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
            link_pwq(pwq);
            bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
            let slot = per_cpu_ptr_exact((*wq).cpu_pwq, cpu);
            compiler_barrier();
            write_once(slot, pwq);
        }
        0
    }
}

pub(crate) unsafe fn alloc_and_link_pwqs(wq: *mut WorkqueueStruct) -> c_int {
    // SAFETY: caller holds wq_pool_mutex; wq is being created and failure
    // cleanup exactly follows upstream alloc_and_link_pwqs().
    unsafe {
        let highpri = ((*wq).flags & WQ_HIGHPRI) != 0;
        (*wq).cpu_pwq = bindings::pcpu_alloc_noprof(
            core::mem::size_of::<*mut PoolWorkqueue>(),
            core::mem::align_of::<*mut PoolWorkqueue>(),
            false,
            GFP_KERNEL,
        ).cast::<*mut PoolWorkqueue>();
        if (*wq).cpu_pwq.is_null() {
            return -ENOMEM;
        }

        let mut ret = if ((*wq).flags & WQ_UNBOUND) == 0 {
            alloc_and_link_percpu_pwqs(wq)
        } else if ((*wq).flags & __WQ_ORDERED) != 0 {
            let attrs = array_read_exact(core::ptr::addr_of!(ORDERED_WQ_ATTRS).cast::<*mut bindings::workqueue_attrs>(), highpri as usize);
            // The upstream postcondition test is WARN-only.  With CONFIG_BUG=n
            // it has no control-flow effect; the single-pwq invariant is
            // maintained by apply_workqueue_attrs_locked().
            apply_workqueue_attrs_locked(wq, attrs)
        } else {
            let attrs = array_read_exact(core::ptr::addr_of!(UNBOUND_STD_WQ_ATTRS).cast::<*mut bindings::workqueue_attrs>(), highpri as usize);
            apply_workqueue_attrs_locked(wq, attrs)
        };

        if ret == 0 {
            return 0;
        }
        ret = -ENOMEM;

        for cpu in 0..NR_CPUS as c_int {
            if !cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                continue;
            }
            let slot = per_cpu_ptr_exact((*wq).cpu_pwq, cpu);
            let pwq = read_once(slot.cast_const());
            if !pwq.is_null() {
                if !list_empty(core::ptr::addr_of!((*pwq).pwqs_node)) {
                    list_del_rcu(core::ptr::addr_of_mut!((*pwq).pwqs_node));
                }
                bindings::kmem_cache_free(read_once(core::ptr::addr_of!(PWQ_CACHE)), pwq.cast::<c_void>());
            }
        }
        bindings::free_percpu((*wq).cpu_pwq.cast::<c_void>());
        (*wq).cpu_pwq = core::ptr::null_mut();
        ret
    }
}

pub(crate) unsafe fn wq_clamp_max_active(max_active: c_int, _flags: c_uint, name: *const c_char) -> c_int {
    // SAFETY: name is a NUL-terminated workqueue name at upstream call sites.
    unsafe {
        if max_active < 1 || max_active > WQ_MAX_ACTIVE {
            bindings::_printk(
                b"\x014workqueue: max_active %d requested for %s is out of range, clamping between %d and %d\n\0".as_ptr().cast(),
                max_active,
                name,
                1,
                WQ_MAX_ACTIVE,
            );
        }
        clamp_int(max_active, 1, WQ_MAX_ACTIVE)
    }
}

#[inline(never)]
#[export_name = "init_rescuer"]
pub(crate) unsafe extern "C" fn init_rescuer(wq: *mut WorkqueueStruct) -> c_int {
    // SAFETY: caller holds wq_pool_mutex.  Rescuer allocation, naming, binding,
    // and wake ordering exactly match upstream init_rescuer().
    unsafe {
        if ((*wq).flags & WQ_MEM_RECLAIM) == 0 {
            return 0;
        }
        let rescuer = alloc_worker_exact(NUMA_NO_NODE);
        if rescuer.is_null() {
            bindings::_printk(
                b"\x013workqueue: Failed to allocate a rescuer for wq \"%s\"\n\0".as_ptr().cast(),
                core::ptr::addr_of!((*wq).name).cast::<c_char>(),
            );
            return -ENOMEM;
        }
        (*rescuer).rescue_wq = wq;
        let mut id_buf: [c_char; WORKER_ID_LEN] = [0; WORKER_ID_LEN];
        format_worker_id_exact(id_buf.as_mut_ptr(), id_buf.len(), rescuer, core::ptr::null_mut());
        (*rescuer).task = bindings::kthread_create_on_node(
            Some(rescuer_thread_entry),
            rescuer.cast::<c_void>(),
            NUMA_NO_NODE,
            b"%s\0".as_ptr().cast(),
            id_buf.as_ptr(),
        );
        if is_err((*rescuer).task.cast::<c_void>()) {
            let ret = ptr_err((*rescuer).task.cast::<c_void>());
            bindings::_printk(
                b"\x013workqueue: Failed to create a rescuer kthread for wq \"%s\": %pe\0".as_ptr().cast(),
                core::ptr::addr_of!((*wq).name).cast::<c_char>(),
                err_ptr(ret),
            );
            bindings::kfree(rescuer.cast::<c_void>());
            return ret;
        }
        (*wq).rescuer = rescuer;
        if cpumask_intersects_exact(
            cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK)),
            cpu_active_mask_ptr(),
        ) {
            bindings::kthread_bind_mask(
                (*rescuer).task,
                cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK)),
            );
        } else {
            bindings::kthread_bind_mask((*rescuer).task, cpu_possible_mask_ptr());
        }
        bindings::wake_up_process((*rescuer).task);
        0
    }
}
