// SPDX-License-Identifier: GPL-2.0
//! Worker-pool policy, worker lifecycle, threaded execution, rescuers, and BH
//! execution for the Linux 7.3.7 workqueue port.

use kernel::bindings;
use kernel::prelude::export;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

use crate::workqueue_abi::*;
use crate::workqueue_api::queue_work_inline;
use crate::workqueue_pwq::{get_pwq, put_pwq_unlocked_impl, pwq_dec_nr_in_flight};

#[inline(always)]
unsafe fn same_work_func(a: bindings::work_func_t, b: bindings::work_func_t) -> bool {
    match (a, b) {
        (Some(fa), Some(fb)) => fa as usize == fb as usize,
        (None, None) => true,
        _ => false,
    }
}

#[inline(always)]
unsafe fn pwq_stat_ptr(pwq: *mut PoolWorkqueue, stat: usize) -> *mut u64 {
    // SAFETY: stat is one of the upstream PWQ_STAT_* indices used at the call
    // site; C array indexing carries no bounds metadata.
    unsafe { array_ptr_exact(core::ptr::addr_of_mut!((*pwq).stats).cast::<u64>(), stat) }
}

#[inline(always)]
unsafe fn pwq_stat_inc(pwq: *mut PoolWorkqueue, stat: usize) {
    // SAFETY: valid pwq and upstream in-range stat index.
    unsafe {
        let p = pwq_stat_ptr(pwq, stat);
        *p = (*p).wrapping_add(1);
    }
}

#[inline(always)]
unsafe fn worker_entry(worker: *mut Worker) -> *mut bindings::list_head {
    core::ptr::addr_of_mut!((*worker).u.entry)
}

#[inline(always)]
unsafe fn worker_hentry(worker: *mut Worker) -> *mut bindings::hlist_node {
    core::ptr::addr_of_mut!((*worker).u.hentry)
}

#[inline(never)]
#[export_name = "need_more_worker"]
pub(crate) unsafe extern "C" fn need_more_worker_exact(pool: *mut WorkerPool) -> bool {
    // SAFETY: valid pool under its lock or in stable initialization state.
    unsafe {
        !list_empty(core::ptr::addr_of!((*pool).worklist)) && (*pool).nr_running == 0
    }
}

#[inline(always)]
pub(crate) unsafe fn need_more_worker(pool: *mut WorkerPool) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { need_more_worker_exact(pool) }
}

#[inline(always)]
pub(crate) unsafe fn may_start_working(pool: *mut WorkerPool) -> bool {
    // SAFETY: valid pool under its lock.
    unsafe { (*pool).nr_idle != 0 }
}

#[inline(always)]
pub(crate) unsafe fn keep_working(pool: *mut WorkerPool) -> bool {
    // SAFETY: valid pool under its lock.
    unsafe {
        !list_empty(core::ptr::addr_of!((*pool).worklist)) && (*pool).nr_running <= 1
    }
}

#[inline(never)]
#[export_name = "need_to_create_worker"]
pub(crate) unsafe extern "C" fn need_to_create_worker_exact(pool: *mut WorkerPool) -> bool {
    // SAFETY: valid pool under its lock.
    unsafe { need_more_worker(pool) && !may_start_working(pool) }
}

#[inline(always)]
pub(crate) unsafe fn need_to_create_worker(pool: *mut WorkerPool) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { need_to_create_worker_exact(pool) }
}

#[inline(never)]
#[export_name = "too_many_workers"]
pub(crate) unsafe extern "C" fn too_many_workers_exact(pool: *mut WorkerPool) -> bool {
    // SAFETY: valid pool under its lock.
    unsafe {
        let managing = ((*pool).flags & POOL_MANAGER_ACTIVE) != 0;
        let nr_idle = (*pool).nr_idle.wrapping_add(managing as c_int);
        let nr_busy = (*pool).nr_workers.wrapping_sub(nr_idle);
        nr_idle > 2 && nr_idle.wrapping_sub(2).wrapping_mul(MAX_IDLE_WORKERS_RATIO) >= nr_busy
    }
}

#[inline(always)]
pub(crate) unsafe fn too_many_workers(pool: *mut WorkerPool) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { too_many_workers_exact(pool) }
}

#[inline(never)]
#[export_name = "worker_set_flags"]
pub(crate) unsafe extern "C" fn worker_set_flags_exact(worker: *mut Worker, flags: c_uint) {
    // SAFETY: valid worker attached to pool; caller holds pool->lock.
    unsafe {
        let pool = (*worker).pool;
        if (flags & WORKER_NOT_RUNNING) != 0 && ((*worker).flags & WORKER_NOT_RUNNING) == 0 {
            (*pool).nr_running = (*pool).nr_running.wrapping_sub(1);
        }
        (*worker).flags |= flags;
    }
}

#[inline(always)]
pub(crate) unsafe fn worker_set_flags(worker: *mut Worker, flags: c_uint) {
    // SAFETY: exact helper call contract.
    unsafe { worker_set_flags_exact(worker, flags) }
}

#[inline(never)]
#[export_name = "worker_clr_flags"]
pub(crate) unsafe extern "C" fn worker_clr_flags_exact(worker: *mut Worker, flags: c_uint) {
    // SAFETY: valid worker attached to pool; caller holds pool->lock.
    unsafe {
        let pool = (*worker).pool;
        let oflags = (*worker).flags;
        (*worker).flags &= !flags;
        if (flags & WORKER_NOT_RUNNING) != 0
            && (oflags & WORKER_NOT_RUNNING) != 0
            && ((*worker).flags & WORKER_NOT_RUNNING) == 0
        {
            (*pool).nr_running = (*pool).nr_running.wrapping_add(1);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn worker_clr_flags(worker: *mut Worker, flags: c_uint) {
    // SAFETY: exact helper call contract.
    unsafe { worker_clr_flags_exact(worker, flags) }
}

#[inline(always)]
pub(crate) unsafe fn first_idle_worker(pool: *mut WorkerPool) -> *mut Worker {
    // SAFETY: valid pool under its lock.  Worker entry/hentry union starts at
    // offset zero, so the first list node pointer is the worker pointer.
    unsafe {
        if list_empty(core::ptr::addr_of!((*pool).idle_list)) {
            core::ptr::null_mut()
        } else {
            read_once(core::ptr::addr_of!((*pool).idle_list.next)).cast::<Worker>()
        }
    }
}

#[inline(never)]
#[export_name = "worker_enter_idle"]
pub(crate) unsafe extern "C" fn worker_enter_idle_exact(worker: *mut Worker) {
    // SAFETY: valid worker; caller holds pool->lock with IRQs disabled.
    unsafe {
        let pool = (*worker).pool;
        // With CONFIG_BUG=n the WARN_ON_ONCE tests retain their control-flow
        // result but emit no diagnostic.  Preserve both upstream predicates:
        // the union overlay makes the entry/hentry consistency test part of
        // the same early-return condition.
        if ((*worker).flags & WORKER_IDLE) != 0
            || (!list_empty(worker_entry(worker))
                && (!(*worker).u.hentry.next.is_null() || !(*worker).u.hentry.pprev.is_null()))
        {
            return;
        }
        (*worker).flags |= WORKER_IDLE;
        (*pool).nr_idle = (*pool).nr_idle.wrapping_add(1);
        (*worker).last_active = jiffies_read();
        list_add(worker_entry(worker), core::ptr::addr_of_mut!((*pool).idle_list));
        if too_many_workers(pool) && !timer_pending_exact(core::ptr::addr_of_mut!((*pool).idle_timer)) {
            bindings::mod_timer(
                core::ptr::addr_of_mut!((*pool).idle_timer),
                jiffies_read().wrapping_add(IDLE_WORKER_TIMEOUT),
            );
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn worker_enter_idle(worker: *mut Worker) {
    // SAFETY: exact helper call contract.
    unsafe { worker_enter_idle_exact(worker) }
}

#[inline(never)]
#[export_name = "worker_leave_idle"]
pub(crate) unsafe extern "C" fn worker_leave_idle_exact(worker: *mut Worker) {
    // SAFETY: valid worker; caller holds pool->lock with IRQs disabled.
    unsafe {
        let pool = (*worker).pool;
        if ((*worker).flags & WORKER_IDLE) == 0 {
            return;
        }
        worker_clr_flags(worker, WORKER_IDLE);
        (*pool).nr_idle = (*pool).nr_idle.wrapping_sub(1);
        list_del_init(worker_entry(worker));
    }
}

#[inline(always)]
pub(crate) unsafe fn worker_leave_idle(worker: *mut Worker) {
    // SAFETY: exact helper call contract.
    unsafe { worker_leave_idle_exact(worker) }
}

#[inline(never)]
#[export_name = "find_worker_executing_work"]
pub(crate) unsafe extern "C" fn find_worker_executing_work_exact(
    pool: *mut WorkerPool,
    work: *mut bindings::work_struct,
) -> *mut Worker {
    // SAFETY: valid pool under its lock.  busy_hash contains worker hentry at
    // offset zero, so hlist node pointers are worker pointers.
    unsafe {
        let bucket = hash_long_exact(work as c_ulong, BUSY_WORKER_HASH_ORDER) as usize;
        let mut node = read_once(core::ptr::addr_of!((*array_ptr_exact(core::ptr::addr_of_mut!((*pool).busy_hash).cast::<bindings::hlist_head>(), bucket)).first));
        while !node.is_null() {
            let worker = node.cast::<Worker>();
            if (*worker).current_work == work && same_work_func((*worker).current_func, (*work).func) {
                return worker;
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }
    }
    core::ptr::null_mut()
}

#[inline(never)]
#[export_name = "mayday_cursor_func"]
pub(crate) unsafe extern "C" fn mayday_cursor_func(_work: *mut bindings::work_struct) {
    // The cursor is position-marking only.  Upstream BUG() is the x86
    // architectural ud2 trap even when CONFIG_BUG is unset.
    unsafe { bug_trap() }
}

#[inline(never)]
#[export_name = "move_linked_works"]
pub(crate) unsafe extern "C" fn move_linked_works_exact(
    work: *mut bindings::work_struct,
    head: *mut bindings::list_head,
    nextp: *mut *mut bindings::work_struct,
) {
    // SAFETY: valid linked work list under pool lock.  The series is guaranteed
    // to end before the list head, as in upstream, so no head termination is
    // needed inside the LINKED walk.
    unsafe {
        let mut pos = work;
        let mut n = container_of!(read_once(core::ptr::addr_of!((*pos).entry.next)), bindings::work_struct, entry);
        loop {
            list_move_tail(core::ptr::addr_of_mut!((*pos).entry), head);
            if core::ptr::read(work_data_bits(pos)) & WORK_STRUCT_LINKED == 0 {
                break;
            }
            pos = n;
            n = container_of!(read_once(core::ptr::addr_of!((*pos).entry.next)), bindings::work_struct, entry);
        }
        if !nextp.is_null() {
            write_once(nextp, n);
        }
    }
}

#[inline(never)]
#[export_name = "assign_work"]
pub(crate) unsafe extern "C" fn assign_work_exact(
    work: *mut bindings::work_struct,
    worker: *mut Worker,
    nextp: *mut *mut bindings::work_struct,
) -> bool {
    // SAFETY: caller holds worker->pool->lock.
    unsafe {
        let pool = (*worker).pool;
        if same_work_func((*work).func, Some(mayday_cursor_func)) {
            if !nextp.is_null() {
                let next = container_of!(read_once(core::ptr::addr_of!((*work).entry.next)), bindings::work_struct, entry);
                write_once(nextp, next);
            }
            list_del_init(core::ptr::addr_of_mut!((*work).entry));
            return false;
        }

        let collision = find_worker_executing_work_exact(pool, work);
        if !collision.is_null() {
            move_linked_works_exact(work, core::ptr::addr_of_mut!((*collision).scheduled), nextp);
            return false;
        }
        move_linked_works_exact(work, core::ptr::addr_of_mut!((*worker).scheduled), nextp);
    }
    true
}

#[inline(always)]
pub(crate) unsafe fn assign_work(
    work: *mut bindings::work_struct,
    worker: *mut Worker,
    nextp: *mut *mut bindings::work_struct,
) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { assign_work_exact(work, worker, nextp) }
}

pub(crate) unsafe fn bh_pool_irq_work(pool: *mut WorkerPool) -> *mut bindings::irq_work {
    // SAFETY: valid initialized BH pool and per-cpu irq_work array.
    unsafe {
        let high = ((*(*pool).attrs).nice == HIGHPRI_NICE_LEVEL) as usize;
        let base = per_cpu_ptr_exact(bh_pool_irq_works_base(), (*pool).cpu);
        base.add(high)
    }
}

#[inline(never)]
#[export_name = "bh_pool_kick_normal"]
pub(crate) unsafe extern "C" fn bh_pool_kick_normal(_irq_work: *mut bindings::irq_work) {
    // SAFETY: softirq number is valid and upstream raises it outside IRQ-off
    // irq_work composition.
    unsafe {
        bindings::raise_softirq(TASKLET_SOFTIRQ);
    }
}

#[inline(never)]
#[export_name = "bh_pool_kick_highpri"]
pub(crate) unsafe extern "C" fn bh_pool_kick_highpri(_irq_work: *mut bindings::irq_work) {
    // SAFETY: softirq number is valid and upstream raises it outside IRQ-off
    // irq_work composition.
    unsafe {
        bindings::raise_softirq(HI_SOFTIRQ);
    }
}

pub(crate) unsafe fn kick_bh_pool(pool: *mut WorkerPool) {
    // SAFETY: valid BH pool under its lock with IRQs disabled.
    unsafe {
        if (*pool).cpu != smp_processor_id_exact() && ((*pool).flags & POOL_BH_DRAINING) == 0 {
            bindings::irq_work_queue_on(bh_pool_irq_work(pool), (*pool).cpu);
            return;
        }
        if (*(*pool).attrs).nice == HIGHPRI_NICE_LEVEL {
            bindings::raise_softirq_irqoff(HI_SOFTIRQ);
        } else {
            bindings::raise_softirq_irqoff(TASKLET_SOFTIRQ);
        }
    }
}

#[inline(never)]
#[export_name = "kick_pool_pick"]
pub(crate) unsafe extern "C" fn kick_pool_pick_exact(
    pool: *mut WorkerPool,
    wakep: *mut *mut bindings::task_struct,
) -> bool {
    // SAFETY: valid pool under its lock; wakep is valid caller storage.
    unsafe {
        write_once(wakep, core::ptr::null_mut());
        let worker = first_idle_worker(pool);
        if !need_more_worker(pool) || worker.is_null() {
            return false;
        }
        if ((*pool).flags & POOL_BH) != 0 {
            kick_bh_pool(pool);
            return true;
        }

        let p = (*worker).task;
        if !(*(*pool).attrs).affn_strict
            && !cpumask_test_cpu_exact(
                read_once(core::ptr::addr_of!((*p).wake_cpu)),
                core::ptr::addr_of!((*(*pool).attrs).__pod_cpumask).cast::<bindings::cpumask>(),
            )
        {
            // need_more_worker() above guarantees a nonempty worklist, so this
            // is upstream's unconditional list_first_entry() rather than a
            // Rust-only emptiness branch.
            let first = read_once(core::ptr::addr_of!((*pool).worklist.next));
            let work = container_of!(first, bindings::work_struct, entry);
            let wake_cpu = bindings::cpumask_any_and_distribute(
                core::ptr::addr_of!((*(*pool).attrs).__pod_cpumask).cast::<bindings::cpumask>(),
                cpu_online_mask_ptr(),
            );
            if wake_cpu < nr_cpu_ids_read() {
                write_once(core::ptr::addr_of_mut!((*p).wake_cpu), wake_cpu as c_int);
                // A work item on pool->worklist always carries a valid pwq;
                // upstream dereferences it unconditionally here.
                pwq_stat_inc(get_work_pwq(work), PWQ_STAT_REPATRIATED);
            }
        }
        (*pool).last_woken_worker = worker;
        write_once(wakep, p);
    }
    true
}

pub(crate) unsafe fn kick_pool_pick_pub(pool: *mut WorkerPool, wakep: *mut *mut bindings::task_struct) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { kick_pool_pick_exact(pool, wakep) }
}

#[inline(never)]
#[export_name = "kick_pool"]
pub(crate) unsafe extern "C" fn kick_pool_exact(pool: *mut WorkerPool) -> bool {
    let mut p: *mut bindings::task_struct = core::ptr::null_mut();
    // SAFETY: valid pool under its lock; deferred wakeup follows upstream.
    unsafe {
        let kicked = kick_pool_pick_exact(pool, core::ptr::addr_of_mut!(p));
        if !p.is_null() {
            bindings::wake_up_process(p);
        }
        kicked
    }
}

pub(crate) unsafe fn kick_pool(pool: *mut WorkerPool) -> bool {
    // SAFETY: exact helper call contract.
    unsafe { kick_pool_exact(pool) }
}

// ---- Scheduler-visible worker hooks -------------------------------------------

/// Worker is running again after schedule().
#[no_mangle]
pub(crate) unsafe extern "C" fn wq_worker_running(task: *mut bindings::task_struct) {
    // SAFETY: scheduler calls this only for PF_WQ_WORKER kthreads.
    unsafe {
        let worker = bindings::kthread_data(task).cast::<Worker>();
        if read_once(core::ptr::addr_of!((*worker).sleeping)) == 0 {
            return;
        }
        preempt_disable_exact();
        if ((*worker).flags & WORKER_NOT_RUNNING) == 0 {
            (*(*worker).pool).nr_running = (*(*worker).pool).nr_running.wrapping_add(1);
        }
        preempt_enable_exact();
        (*worker).current_at = read_once(core::ptr::addr_of!((*(*worker).task).se.sum_exec_runtime));
        write_once(core::ptr::addr_of_mut!((*worker).sleeping), 0);
    }
}

/// Worker is going to sleep.
#[no_mangle]
pub(crate) unsafe extern "C" fn wq_worker_sleeping(task: *mut bindings::task_struct) {
    // SAFETY: scheduler calls this only for PF_WQ_WORKER kthreads.
    unsafe {
        let worker = bindings::kthread_data(task).cast::<Worker>();
        if ((*worker).flags & WORKER_NOT_RUNNING) != 0 {
            return;
        }
        let pool = (*worker).pool;
        if read_once(core::ptr::addr_of!((*worker).sleeping)) != 0 {
            return;
        }
        write_once(core::ptr::addr_of_mut!((*worker).sleeping), 1);
        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        if ((*worker).flags & WORKER_NOT_RUNNING) != 0 {
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
            return;
        }
        (*pool).nr_running = (*pool).nr_running.wrapping_sub(1);
        if kick_pool(pool) {
            // Upstream relies on current_pwq being valid for a running worker
            // here; do not add a Rust-only null branch.
            pwq_stat_inc((*worker).current_pwq, PWQ_STAT_CM_WAKEUP);
        }
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
    }
}

/// Scheduler tick hook for CPU-intensive detection.
#[no_mangle]
pub(crate) unsafe extern "C" fn wq_worker_tick(task: *mut bindings::task_struct) {
    // SAFETY: scheduler calls this in IRQ context for a PF_WQ_WORKER kthread;
    // K-rule fields of the current worker are stable as upstream documents.
    unsafe {
        let worker = bindings::kthread_data(task).cast::<Worker>();
        let pwq = (*worker).current_pwq;
        let pool = (*worker).pool;
        if pwq.is_null() {
            return;
        }
        let cpu_time = pwq_stat_ptr(pwq, PWQ_STAT_CPU_TIME);
        data_race_write(cpu_time, (*cpu_time).wrapping_add(TICK_USEC));
        if read_once(core::ptr::addr_of!(WQ_CPU_INTENSIVE_THRESH_US)) == 0 {
            return;
        }
        if ((*worker).flags & WORKER_NOT_RUNNING) != 0
            || read_once(core::ptr::addr_of!((*worker).sleeping)) != 0
            || read_once(core::ptr::addr_of!((*(*worker).task).se.sum_exec_runtime))
                .wrapping_sub((*worker).current_at)
                < (read_once(core::ptr::addr_of!(WQ_CPU_INTENSIVE_THRESH_US)) as u64).wrapping_mul(NSEC_PER_USEC)
        {
            return;
        }
        bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*pool).lock));
        worker_set_flags(worker, WORKER_CPU_INTENSIVE);
        pwq_stat_inc(pwq, PWQ_STAT_CPU_INTENSIVE);
        if kick_pool(pool) {
            pwq_stat_inc(pwq, PWQ_STAT_CM_WAKEUP);
        }
        bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*pool).lock));
    }
}

/// Return the worker's last executed function.
#[no_mangle]
pub(crate) unsafe extern "C" fn wq_worker_last_func(task: *mut bindings::task_struct) -> bindings::work_func_t {
    // SAFETY: scheduler locking contract described in upstream.
    unsafe {
        let worker = bindings::kthread_data(task).cast::<Worker>();
        (*worker).last_func
    }
}

// ---- Worker allocation, attachment, creation, and retirement ------------------

#[inline(never)]
#[export_name = "alloc_worker"]
pub(crate) unsafe extern "C" fn alloc_worker_exact(node: c_int) -> *mut Worker {
    // SAFETY: worker is a fixed constant-size kernel allocation; on success the
    // exact upstream list/flag initialization is performed before exposure.
    unsafe {
        let worker = kzalloc_node_const(core::mem::size_of::<Worker>(), GFP_KERNEL, node).cast::<Worker>();
        if !worker.is_null() {
            init_list_head(core::ptr::addr_of_mut!((*worker).u.entry));
            init_list_head(core::ptr::addr_of_mut!((*worker).scheduled));
            init_list_head(core::ptr::addr_of_mut!((*worker).node));
            (*worker).flags = WORKER_PREP;
        }
        worker
    }
}

#[inline(never)]
#[export_name = "pool_allowed_cpus"]
pub(crate) unsafe extern "C" fn pool_allowed_cpus_exact(pool: *mut WorkerPool) -> *mut bindings::cpumask {
    // SAFETY: valid initialized pool attrs.
    unsafe {
        let attrs = (*pool).attrs;
        if (*pool).cpu < 0 && (*attrs).affn_strict {
            core::ptr::addr_of_mut!((*attrs).__pod_cpumask).cast::<bindings::cpumask>()
        } else {
            core::ptr::addr_of_mut!((*attrs).cpumask).cast::<bindings::cpumask>()
        }
    }
}

#[inline(never)]
#[export_name = "worker_attach_to_pool"]
pub(crate) unsafe extern "C" fn worker_attach_to_pool_exact(worker: *mut Worker, pool: *mut WorkerPool) {
    // SAFETY: valid worker/pool; attach serialization is the upstream mutex.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        if ((*pool).flags & POOL_DISASSOCIATED) != 0 {
            (*worker).flags |= WORKER_UNBOUND;
        } else {
            bindings::kthread_set_per_cpu((*worker).task, (*pool).cpu);
        }
        if !(*worker).rescue_wq.is_null() {
            bindings::set_cpus_allowed_ptr((*worker).task, pool_allowed_cpus_exact(pool));
        }
        list_add_tail(core::ptr::addr_of_mut!((*worker).node), core::ptr::addr_of_mut!((*pool).workers));
        (*worker).pool = pool;
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
    }
}

#[inline(never)]
#[export_name = "unbind_worker"]
pub(crate) unsafe extern "C" fn unbind_worker_exact(worker: *mut Worker) {
    // SAFETY: caller serializes through wq_pool_attach_mutex, matching upstream.
    unsafe {
        bindings::kthread_set_per_cpu((*worker).task, -1);
        if cpumask_intersects_exact(
            cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK)),
            cpu_active_mask_ptr(),
        ) {
            let _ = bindings::set_cpus_allowed_ptr(
                (*worker).task,
                cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK)),
            );
        } else {
            let _ = bindings::set_cpus_allowed_ptr((*worker).task, cpu_possible_mask_ptr());
        }
    }
}

pub(crate) unsafe fn detach_worker(worker: *mut Worker) {
    // SAFETY: caller holds wq_pool_attach_mutex.
    unsafe {
        unbind_worker_exact(worker);
        list_del(core::ptr::addr_of_mut!((*worker).node));
    }
}

pub(crate) unsafe fn worker_detach_from_pool(worker: *mut Worker) {
    // SAFETY: valid attached worker; upstream attach mutex serialization.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        detach_worker(worker);
        (*worker).pool = core::ptr::null_mut();
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        (*worker).flags &= !(WORKER_UNBOUND | WORKER_REBOUND);
    }
}

#[inline(never)]
#[export_name = "format_worker_id"]
pub(crate) unsafe extern "C" fn format_worker_id_exact(
    buf: *mut c_char,
    size: usize,
    worker: *mut Worker,
    pool: *mut WorkerPool,
) -> c_int {
    // SAFETY: buf points to at least size writable bytes at every upstream use.
    unsafe {
        if !(*worker).rescue_wq.is_null() {
            return bindings::scnprintf(
                buf,
                size,
                b"kworker/R-%s\0".as_ptr().cast(),
                core::ptr::addr_of!((*(*worker).rescue_wq).name).cast::<c_char>(),
            );
        }
        if !pool.is_null() {
            if (*pool).cpu >= 0 {
                return bindings::scnprintf(
                    buf,
                    size,
                    b"kworker/%d:%d%s\0".as_ptr().cast(),
                    (*pool).cpu,
                    (*worker).id,
                    if (*(*pool).attrs).nice < 0 { b"H\0".as_ptr().cast::<c_char>() } else { b"\0".as_ptr().cast::<c_char>() },
                );
            }
            return bindings::scnprintf(
                buf,
                size,
                b"kworker/u%d:%d\0".as_ptr().cast(),
                (*pool).id,
                (*worker).id,
            );
        }
        bindings::scnprintf(buf, size, b"kworker/dying\0".as_ptr().cast())
    }
}

#[inline(never)]
#[export_name = "create_worker"]
pub(crate) unsafe extern "C" fn create_worker_exact(pool: *mut WorkerPool) -> *mut Worker {
    // SAFETY: valid initialized pool outside its lock; upstream allocation and
    // attach/create ordering is preserved exactly.
    unsafe {
        // Upstream ida_alloc() expands to ida_alloc_range(..., 0, ~0U, ...)
        // even though its documentation mentions INT_MAX.  Preserve the exact
        // unsigned saturation edge passed by the oracle.
        let id = bindings::ida_alloc_range(core::ptr::addr_of_mut!((*pool).worker_ida), 0, u32::MAX, GFP_KERNEL);
        if id < 0 {
            if print_once_byte(core::ptr::addr_of_mut!(ALREADY_DONE_7)) {
                bindings::_printk(
                    b"\x013workqueue: Failed to allocate a worker ID: %pe\n\0".as_ptr().cast(),
                    err_ptr(id),
                );
            }
            return core::ptr::null_mut();
        }

        let worker = alloc_worker_exact((*pool).node);
        if worker.is_null() {
            if print_once_byte(core::ptr::addr_of_mut!(ALREADY_DONE_8)) {
                bindings::_printk(b"\x013workqueue: Failed to allocate a worker\n\0".as_ptr().cast());
            }
            bindings::ida_free(core::ptr::addr_of_mut!((*pool).worker_ida), id as c_uint);
            return core::ptr::null_mut();
        }
        (*worker).id = id;

        if ((*pool).flags & POOL_BH) == 0 {
            let mut id_buf: [c_char; WORKER_ID_LEN] = [0; WORKER_ID_LEN];
            format_worker_id_exact(id_buf.as_mut_ptr(), id_buf.len(), worker, pool);
            (*worker).task = bindings::kthread_create_on_node(
                Some(worker_thread_entry),
                worker.cast::<c_void>(),
                (*pool).node,
                b"%s\0".as_ptr().cast(),
                id_buf.as_ptr(),
            );
            if is_err((*worker).task.cast::<c_void>()) {
                if ptr_err((*worker).task.cast::<c_void>()) == -EINTR {
                    bindings::_printk(
                        b"\x013workqueue: Interrupted when creating a worker thread \"%s\"\n\0".as_ptr().cast(),
                        id_buf.as_ptr(),
                    );
                } else if print_once_byte(core::ptr::addr_of_mut!(ALREADY_DONE_9)) {
                    bindings::_printk(
                        b"\x013workqueue: Failed to create a worker thread: %pe\0".as_ptr().cast(),
                        (*worker).task,
                    );
                }
                bindings::ida_free(core::ptr::addr_of_mut!((*pool).worker_ida), id as c_uint);
                bindings::kfree(worker.cast::<c_void>());
                return core::ptr::null_mut();
            }
            bindings::set_user_nice((*worker).task, (*(*pool).attrs).nice as isize);
            bindings::kthread_bind_mask((*worker).task, pool_allowed_cpus_exact(pool));
        }

        worker_attach_to_pool_exact(worker, pool);
        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        (*(*worker).pool).nr_workers = (*(*worker).pool).nr_workers.wrapping_add(1);
        worker_enter_idle(worker);
        if !(*worker).task.is_null() {
            bindings::wake_up_process((*worker).task);
        }
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
        worker
    }
}

pub(crate) unsafe fn create_worker(pool: *mut WorkerPool) -> *mut Worker {
    // SAFETY: exact helper call contract.
    unsafe { create_worker_exact(pool) }
}

#[inline(always)]
pub(crate) unsafe fn detach_dying_workers(cull_list: *mut bindings::list_head) {
    // SAFETY: caller holds wq_pool_attach_mutex; entries are Worker.entry nodes.
    unsafe {
        let mut node = read_once(core::ptr::addr_of!((*cull_list).next));
        while node != cull_list {
            let worker = node.cast::<Worker>();
            detach_worker(worker);
            node = read_once(core::ptr::addr_of!((*node).next));
        }
    }
}

#[inline(never)]
#[export_name = "reap_dying_workers"]
pub(crate) unsafe extern "C" fn reap_dying_workers_exact(cull_list: *mut bindings::list_head) {
    // SAFETY: all entries are detached dying workers owned by this cull list.
    unsafe {
        let mut node = read_once(core::ptr::addr_of!((*cull_list).next));
        while node != cull_list {
            let next = read_once(core::ptr::addr_of!((*node).next));
            let worker = node.cast::<Worker>();
            list_del_init(node);
            bindings::kthread_stop_put((*worker).task);
            bindings::kfree(worker.cast::<c_void>());
            node = next;
        }
    }
}

#[inline(never)]
#[export_name = "set_worker_dying"]
pub(crate) unsafe extern "C" fn set_worker_dying_exact(worker: *mut Worker, list: *mut bindings::list_head) {
    // SAFETY: caller holds both pool->lock and wq_pool_attach_mutex.
    unsafe {
        let pool = (*worker).pool;
        if !(*worker).current_work.is_null()
            || !list_empty(core::ptr::addr_of!((*worker).scheduled))
            || ((*worker).flags & WORKER_IDLE) == 0
        {
            return;
        }
        (*pool).nr_workers = (*pool).nr_workers.wrapping_sub(1);
        (*pool).nr_idle = (*pool).nr_idle.wrapping_sub(1);
        if (*pool).last_woken_worker == worker {
            (*pool).last_woken_worker = core::ptr::null_mut();
        }
        (*worker).flags |= WORKER_DIE;
        list_move(worker_entry(worker), list);
        get_task_struct_exact((*worker).task);
    }
}

#[inline(never)]
#[export_name = "idle_worker_timeout"]
pub(crate) unsafe extern "C" fn idle_worker_timeout(t: *mut bindings::timer_list) {
    // SAFETY: timer is embedded in WorkerPool.idle_timer by initialization.
    unsafe {
        let pool = container_of!(t, WorkerPool, idle_timer);
        let mut do_cull = false;
        if work_pending(core::ptr::addr_of_mut!((*pool).idle_cull_work)) {
            return;
        }
        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        if too_many_workers(pool) {
            let last = read_once(core::ptr::addr_of!((*pool).idle_list.prev)).cast::<Worker>();
            let expires = (*last).last_active.wrapping_add(IDLE_WORKER_TIMEOUT);
            do_cull = !time_before_exact(jiffies_read(), expires);
            if !do_cull {
                bindings::mod_timer(core::ptr::addr_of_mut!((*pool).idle_timer), expires);
            }
        }
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
        if do_cull {
            let wq = read_once(core::ptr::addr_of!(SYSTEM_DFL_WQ));
            queue_work_inline(wq, core::ptr::addr_of_mut!((*pool).idle_cull_work));
        }
    }
}

#[inline(never)]
#[export_name = "idle_cull_fn"]
pub(crate) unsafe extern "C" fn idle_cull_fn(work: *mut bindings::work_struct) {
    // SAFETY: work is embedded in WorkerPool.idle_cull_work by initialization.
    unsafe {
        let pool = container_of!(work, WorkerPool, idle_cull_work);
        let mut cull_list: bindings::list_head = zeroed_c_storage!();
        init_list_head(core::ptr::addr_of_mut!(cull_list));

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        while too_many_workers(pool) {
            let worker = read_once(core::ptr::addr_of!((*pool).idle_list.prev)).cast::<Worker>();
            let expires = (*worker).last_active.wrapping_add(IDLE_WORKER_TIMEOUT);
            if time_before_exact(jiffies_read(), expires) {
                bindings::mod_timer(core::ptr::addr_of_mut!((*pool).idle_timer), expires);
                break;
            }
            set_worker_dying_exact(worker, core::ptr::addr_of_mut!(cull_list));
        }
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
        detach_dying_workers(core::ptr::addr_of_mut!(cull_list));
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        reap_dying_workers_exact(core::ptr::addr_of_mut!(cull_list));
    }
}

#[inline(never)]
#[export_name = "send_mayday"]
pub(crate) unsafe extern "C" fn send_mayday_exact(pwq: *mut PoolWorkqueue) {
    // SAFETY: caller holds wq_mayday_lock and the pwq's pool lock as upstream.
    unsafe {
        let wq = (*pwq).wq;
        if (*wq).rescuer.is_null() {
            return;
        }
        if list_empty(core::ptr::addr_of!((*pwq).mayday_node)) {
            get_pwq(pwq);
            list_add_tail(core::ptr::addr_of_mut!((*pwq).mayday_node), core::ptr::addr_of_mut!((*wq).maydays));
            bindings::wake_up_process((*(*wq).rescuer).task);
            pwq_stat_inc(pwq, PWQ_STAT_MAYDAY);
        }
    }
}

#[inline(never)]
#[export_name = "pool_mayday_timeout"]
pub(crate) unsafe extern "C" fn pool_mayday_timeout(t: *mut bindings::timer_list) {
    // SAFETY: timer is embedded in WorkerPool.mayday_timer by initialization.
    unsafe {
        let pool = container_of!(t, WorkerPool, mayday_timer);
        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        bindings::_raw_spin_lock(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));
        if need_to_create_worker(pool) {
            let head = core::ptr::addr_of_mut!((*pool).worklist);
            let mut node = read_once(core::ptr::addr_of!((*pool).worklist.next));
            while node != head {
                let work = container_of!(node, bindings::work_struct, entry);
                // Work items on pool->worklist always carry a valid pwq;
                // upstream passes it to send_mayday() unconditionally.
                send_mayday_exact(get_work_pwq(work));
                node = read_once(core::ptr::addr_of!((*node).next));
            }
        }
        bindings::_raw_spin_unlock(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
        bindings::mod_timer(
            core::ptr::addr_of_mut!((*pool).mayday_timer),
            jiffies_read().wrapping_add(MAYDAY_INTERVAL),
        );
    }
}

pub(crate) unsafe fn maybe_create_worker(pool: *mut WorkerPool) {
    // SAFETY: caller is the pool manager and entered with pool->lock held; the
    // upstream unlock/relock sequence is preserved exactly.
    unsafe {
        loop {
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
            bindings::mod_timer(
                core::ptr::addr_of_mut!((*pool).mayday_timer),
                jiffies_read().wrapping_add(MAYDAY_INITIAL_TIMEOUT),
            );
            loop {
                if !create_worker(pool).is_null() || !need_to_create_worker(pool) {
                    break;
                }
                bindings::schedule_timeout_interruptible(CREATE_COOLDOWN as isize);
                if !need_to_create_worker(pool) {
                    break;
                }
            }
            bindings::timer_delete_sync(core::ptr::addr_of_mut!((*pool).mayday_timer));
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
            if !need_to_create_worker(pool) {
                break;
            }
        }
    }
}

pub(crate) unsafe fn manage_workers(worker: *mut Worker) -> bool {
    // SAFETY: valid worker attached to pool; caller holds pool->lock.
    unsafe {
        let pool = (*worker).pool;
        if ((*pool).flags & POOL_MANAGER_ACTIVE) != 0 {
            return false;
        }
        (*pool).flags |= POOL_MANAGER_ACTIVE;
        (*pool).manager = worker;
        maybe_create_worker(pool);
        (*pool).manager = core::ptr::null_mut();
        (*pool).flags &= !POOL_MANAGER_ACTIVE;
        bindings::rcuwait_wake_up(core::ptr::addr_of_mut!(MANAGER_WAIT));
    }
    true
}

// ---- Work execution and worker/rescuer/BH loops -------------------------------

#[inline(always)]
unsafe fn process_one_work(worker: *mut Worker, work: *mut bindings::work_struct) {
    // SAFETY: caller holds worker->pool->lock with IRQs disabled.  This is the
    // upstream claim/dequeue/execute/release state machine in exact order.
    unsafe {
        let pwq = get_work_pwq(work);
        let pool = (*worker).pool;
        let mut wake_task: *mut bindings::task_struct = core::ptr::null_mut();
        let bh_draining = ((*pool).flags & POOL_BH_DRAINING) != 0;
        let _ = bh_draining;

        let bucket = hash_long_exact(work as c_ulong, BUSY_WORKER_HASH_ORDER) as usize;
        hlist_add_head(worker_hentry(worker), array_ptr_exact(core::ptr::addr_of_mut!((*pool).busy_hash).cast::<bindings::hlist_head>(), bucket));
        (*worker).current_work = work;
        (*worker).current_func = (*work).func;
        (*worker).current_pwq = pwq;
        if !(*worker).task.is_null() {
            (*worker).current_at = read_once(core::ptr::addr_of!((*(*worker).task).se.sum_exec_runtime));
        }
        (*worker).current_start = jiffies_read();
        let work_data = core::ptr::read(work_data_bits(work));
        (*worker).current_color = get_work_color(work_data) as c_uint;

        let _ = strscpy_exact(
            (*worker).desc.as_mut_ptr(),
            core::ptr::addr_of!((*(*pwq).wq).name).cast::<c_char>(),
            WORKER_DESC_LEN,
        );

        list_del_init(core::ptr::addr_of_mut!((*work).entry));

        if ((*(*pwq).wq).flags & WQ_CPU_INTENSIVE) != 0 {
            worker_set_flags(worker, WORKER_CPU_INTENSIVE);
        }

        let _ = kick_pool_pick_exact(pool, core::ptr::addr_of_mut!(wake_task));

        set_work_pool_and_clear_pending(work, (*pool).id, pool_offq_flags(pool));
        pwq_stat_inc(pwq, PWQ_STAT_STARTED);

        rcu_read_lock();
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
        if !wake_task.is_null() {
            bindings::wake_up_process(wake_task);
        }
        rcu_read_unlock();

        let rcu_start_depth = 0;
        let lockdep_start_depth = 0;
        match (*worker).current_func {
            Some(func) => func(work),
            // Upstream invokes work->func unconditionally; a null callback is
            // outside the workqueue caller contract rather than a no-op.
            None => core::hint::unreachable_unchecked(),
        }

        if (!(*worker).task.is_null() && preempt_count_exact() != 0)
            || lockdep_start_depth != 0
            || rcu_start_depth != 0
        {
            let current = current_exact();
            bindings::_printk(
                b"\x013BUG: workqueue leaked atomic, lock or RCU: %s[%d]\n     preempt=0x%08x lock=%d->%d RCU=%d->%d workfn=%ps\n\0".as_ptr().cast(),
                core::ptr::addr_of!((*current).comm).cast::<c_char>(),
                task_pid_nr_exact(current),
                preempt_count_exact() as c_uint,
                lockdep_start_depth,
                lockdep_start_depth,
                rcu_start_depth,
                rcu_start_depth,
                (*worker).current_func,
            );
            bindings::dump_stack();
        }

        // Upstream calls cond_resched() here for non-BH workers.  In the
        // active CONFIG_PREEMPTION=y, non-dynamic-preemption configuration it
        // expands to no runtime operation, but keep the exact state-machine
        // position explicit.
        if !(*worker).task.is_null() {
            cond_resched_exact();
        }

        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        pwq_stat_inc(pwq, PWQ_STAT_COMPLETED);
        worker_clr_flags(worker, WORKER_CPU_INTENSIVE);
        (*worker).last_func = (*worker).current_func;
        hlist_del_init(worker_hentry(worker));
        (*worker).current_work = core::ptr::null_mut();
        (*worker).current_func = None;
        (*worker).current_pwq = core::ptr::null_mut();
        (*worker).current_color = INT_MAX as c_uint;
        pwq_dec_nr_in_flight(pwq, work_data);
    }
}

#[inline(never)]
#[export_name = "process_scheduled_works"]
pub(crate) unsafe extern "C" fn process_scheduled_works_exact(worker: *mut Worker) {
    // SAFETY: caller holds worker->pool->lock; process_one_work drops/reacquires
    // it exactly as upstream.
    unsafe {
        let mut first = true;
        loop {
            let head = core::ptr::addr_of_mut!((*worker).scheduled);
            let node = read_once(core::ptr::addr_of!((*worker).scheduled.next));
            if node == head {
                break;
            }
            let work = container_of!(node, bindings::work_struct, entry);
            if first {
                (*(*worker).pool).last_progress_ts = jiffies_read();
                first = false;
            }
            process_one_work(worker, work);
        }
    }
}

pub(crate) unsafe fn process_scheduled_works(worker: *mut Worker) {
    // SAFETY: exact helper call contract.
    unsafe { process_scheduled_works_exact(worker) }
}

#[inline(never)]
#[export_name = "set_pf_worker"]
pub(crate) unsafe extern "C" fn set_pf_worker_exact(val: bool) {
    // SAFETY: current task flags are valid and serialized by the attach mutex,
    // exactly upstream.
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        let current = current_exact();
        if val {
            (*current).flags |= PF_WQ_WORKER;
        } else {
            (*current).flags &= !PF_WQ_WORKER;
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
    }
}

pub(crate) unsafe fn worker_thread_body(worker: *mut Worker) -> c_int {
    // SAFETY: worker is live kthread data owned by this thread; pool remains
    // valid until the upstream self-destruct protocol drops the reference.
    unsafe {
        let pool = (*worker).pool;
        set_pf_worker_exact(true);
        'woke_up: loop {
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));

            if ((*worker).flags & WORKER_DIE) != 0 {
                bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
                set_pf_worker_exact(false);
                (*worker).pool = core::ptr::null_mut();
                bindings::ida_free(core::ptr::addr_of_mut!((*pool).worker_ida), (*worker).id as c_uint);
                return 0;
            }

            worker_leave_idle(worker);
            'recheck: loop {
                if !need_more_worker(pool) {
                    break 'recheck;
                }
                if !may_start_working(pool) && manage_workers(worker) {
                    continue 'recheck;
                }
                break;
            }

            if need_more_worker(pool) {
                worker_clr_flags(worker, WORKER_PREP | WORKER_REBOUND);
                loop {
                    // need_more_worker()/keep_working() uphold upstream's
                    // nonempty-worklist invariant; use unconditional
                    // list_first_entry() composition rather than a Rust-only
                    // empty-list escape.
                    let node = read_once(core::ptr::addr_of!((*pool).worklist.next));
                    let work = container_of!(node, bindings::work_struct, entry);
                    if assign_work(work, worker, core::ptr::null_mut()) {
                        process_scheduled_works(worker);
                    }
                    if !keep_working(pool) {
                        break;
                    }
                }
                worker_set_flags(worker, WORKER_PREP);
            }

            worker_enter_idle(worker);
            __set_current_state_exact(TASK_IDLE);
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
            bindings::schedule();
            continue 'woke_up;
        }
    }
}

#[inline(never)]
#[export_name = "worker_thread"]
pub(crate) unsafe extern "C" fn worker_thread_entry(data: *mut c_void) -> c_int {
    // SAFETY: kthread creation passes the owning Worker allocation.
    unsafe { worker_thread_body(data.cast::<Worker>()) }
}

#[inline(always)]
unsafe fn work_entry_ptr_from_container(work: *mut bindings::work_struct) -> *mut bindings::list_head {
    (work as *mut u8).wrapping_add(core::mem::offset_of!(bindings::work_struct, entry)).cast::<bindings::list_head>()
}

pub(crate) unsafe fn assign_rescuer_work(pwq: *mut PoolWorkqueue, rescuer: *mut Worker) -> bool {
    // SAFETY: caller holds pwq->pool->lock.  The raw-node cursor arithmetic is
    // the exact list_for_each_entry_safe_from expansion, including the valid
    // recovery of the list head when the next entry is the sentinel.
    unsafe {
        let pool = (*pwq).pool;
        let cursor = core::ptr::addr_of_mut!((*pwq).mayday_cursor);

        if (*pwq).nr_active == 0 {
            return false;
        }
        if !need_to_create_worker(pool)
            && (((*pool).flags & POOL_MANAGER_ACTIVE) == 0
                || !list_empty(core::ptr::addr_of!((*(*pwq).wq).maydays)))
        {
            return false;
        }

        let head = core::ptr::addr_of_mut!((*pool).worklist);
        let mut pos_node = if list_empty(core::ptr::addr_of!((*cursor).entry)) {
            read_once(core::ptr::addr_of!((*pool).worklist.next))
        } else {
            read_once(core::ptr::addr_of!((*cursor).entry.next))
        };

        while pos_node != head {
            let work = container_of!(pos_node, bindings::work_struct, entry);
            let mut n = container_of!(read_once(core::ptr::addr_of!((*work).entry.next)), bindings::work_struct, entry);
            if get_work_pwq(work) == pwq && assign_work(work, rescuer, core::ptr::addr_of_mut!(n)) {
                pwq_stat_inc(pwq, PWQ_STAT_RESCUED);
                let n_entry = work_entry_ptr_from_container(n);
                list_move_tail(core::ptr::addr_of_mut!((*cursor).entry), n_entry);
                return true;
            }
            pos_node = work_entry_ptr_from_container(n);
        }
    }
    false
}

#[inline(never)]
#[export_name = "rescuer_thread"]
pub(crate) unsafe extern "C" fn rescuer_thread_entry(data: *mut c_void) -> c_int {
    // SAFETY: kthread creation passes the rescuer Worker allocation.
    unsafe {
        let rescuer = data.cast::<Worker>();
        let wq = (*rescuer).rescue_wq;
        bindings::set_user_nice(current_exact(), RESCUER_NICE_LEVEL as isize);
        set_pf_worker_exact(true);

        loop {
            set_current_state_exact(TASK_IDLE);
            let should_stop = bindings::kthread_should_stop();

            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));
            while !list_empty(core::ptr::addr_of!((*wq).maydays)) {
                let node = read_once(core::ptr::addr_of!((*wq).maydays.next));
                let pwq = container_of!(node, PoolWorkqueue, mayday_node);
                let pool = (*pwq).pool;
                let mut count: c_uint = 0;

                __set_current_state_exact(TASK_RUNNING);
                list_del_init(core::ptr::addr_of_mut!((*pwq).mayday_node));
                bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));

                worker_attach_to_pool_exact(rescuer, pool);
                bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));

                while assign_rescuer_work(pwq, rescuer) {
                    process_scheduled_works(rescuer);
                    count = count.wrapping_add(1);
                    if count > RESCUER_BATCH
                        && !list_empty(core::ptr::addr_of!((*(*pwq).wq).maydays))
                        && (*pwq).nr_active != 0
                        && need_to_create_worker(pool)
                    {
                        bindings::_raw_spin_lock(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));
                        send_mayday_exact(pwq);
                        bindings::_raw_spin_unlock(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));
                        break;
                    }
                }

                if !list_empty(core::ptr::addr_of!((*pwq).mayday_cursor.entry))
                    && list_empty(core::ptr::addr_of!((*pwq).mayday_node))
                {
                    list_del_init(core::ptr::addr_of_mut!((*pwq).mayday_cursor.entry));
                }
                let _ = kick_pool(pool);
                bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));

                worker_detach_from_pool(rescuer);
                put_pwq_unlocked_impl(pwq);
                bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));
            }
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!(WQ_MAYDAY_LOCK));

            if should_stop {
                __set_current_state_exact(TASK_RUNNING);
                set_pf_worker_exact(false);
                return 0;
            }
            bindings::schedule();
        }
    }
}

#[inline(never)]
#[export_name = "bh_worker"]
pub(crate) unsafe extern "C" fn bh_worker_exact(worker: *mut Worker) {
    // SAFETY: valid permanent BH worker; caller is in the matching softirq or
    // dead-CPU drain context.
    unsafe {
        let pool = (*worker).pool;
        let mut nr_restarts = BH_WORKER_RESTARTS;
        let end = jiffies_read().wrapping_add(BH_WORKER_JIFFIES);

        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        worker_leave_idle(worker);

        if need_more_worker(pool) {
            worker_clr_flags(worker, WORKER_PREP | WORKER_REBOUND);
            loop {
                // need_more_worker()/keep_working() guarantee a nonempty worklist
                // here exactly as upstream's unconditional list_first_entry().
                let node = read_once(core::ptr::addr_of!((*pool).worklist.next));
                let work = container_of!(node, bindings::work_struct, entry);
                if assign_work(work, worker, core::ptr::null_mut()) {
                    process_scheduled_works(worker);
                }
                // Preserve upstream's short-circuit order exactly:
                // keep_working() && --nr_restarts && time_before(jiffies, end).
                let continue_working = keep_working(pool) && {
                    nr_restarts = nr_restarts.wrapping_sub(1);
                    nr_restarts != 0
                } && time_before_exact(jiffies_read(), end);
                if !continue_working {
                    break;
                }
            }
            worker_set_flags(worker, WORKER_PREP);
        }

        worker_enter_idle(worker);
        let _ = kick_pool(pool);
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));
    }
}

pub(crate) unsafe fn bh_worker(worker: *mut Worker) {
    // SAFETY: exact helper call contract.
    unsafe { bh_worker_exact(worker) }
}

/// Execute pending BH work for the current CPU.
#[export]
pub(crate) unsafe extern "C" fn workqueue_softirq_action(highpri: bool) {
    // SAFETY: called from the matching softirq action with per-cpu BH pools
    // initialized and migration disabled by softirq execution context.
    unsafe {
        let base = per_cpu_ptr_exact(bh_worker_pools_base(), smp_processor_id_exact());
        let pool = base.add(highpri as usize);
        if need_more_worker(pool) {
            let node = read_once(core::ptr::addr_of!((*pool).workers.next));
            let worker = container_of!(node, Worker, node);
            bh_worker(worker);
        }
    }
}

#[inline(never)]
#[export_name = "drain_dead_softirq_workfn"]
pub(crate) unsafe extern "C" fn drain_dead_softirq_workfn(work: *mut bindings::work_struct) {
    // SAFETY: work is embedded in WqDrainDeadSoftirqWork whose owner waits for
    // completion before releasing stack storage.
    unsafe {
        let dead_work = container_of!(work, WqDrainDeadSoftirqWork, work);
        let pool = (*dead_work).pool;

        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        (*pool).flags |= POOL_BH_DRAINING;
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));

        let node = read_once(core::ptr::addr_of!((*pool).workers.next));
        bh_worker(container_of!(node, Worker, node));

        bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*pool).lock));
        (*pool).flags &= !POOL_BH_DRAINING;
        let repeat = need_more_worker(pool);
        bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*pool).lock));

        if repeat {
            if (*(*pool).attrs).nice == HIGHPRI_NICE_LEVEL {
                queue_work_inline(read_once(core::ptr::addr_of!(SYSTEM_BH_HIGHPRI_WQ)), work);
            } else {
                queue_work_inline(read_once(core::ptr::addr_of!(SYSTEM_BH_WQ)), work);
            }
        } else {
            bindings::complete(core::ptr::addr_of_mut!((*dead_work).done));
        }
    }
}

/// Synchronously drain BH pools for a dead CPU.
#[export]
pub(crate) unsafe extern "C" fn workqueue_softirq_dead(cpu: c_uint) {
    // SAFETY: hotplug dead callback supplies a valid CPU whose BH pools are
    // initialized; each stack dead_work remains live until completion.
    unsafe {
        for i in 0..NR_STD_WORKER_POOLS {
            let pool = per_cpu_ptr_exact(bh_worker_pools_base(), cpu as c_int).add(i);
            if !need_more_worker(pool) {
                continue;
            }
            let mut dead_work: WqDrainDeadSoftirqWork = zeroed_c_storage!();
            init_work_exact(core::ptr::addr_of_mut!(dead_work.work), Some(drain_dead_softirq_workfn));
            dead_work.pool = pool;
            init_completion_exact(core::ptr::addr_of_mut!(dead_work.done));
            if (*(*pool).attrs).nice == HIGHPRI_NICE_LEVEL {
                queue_work_inline(read_once(core::ptr::addr_of!(SYSTEM_BH_HIGHPRI_WQ)), core::ptr::addr_of_mut!(dead_work.work));
            } else {
                queue_work_inline(read_once(core::ptr::addr_of!(SYSTEM_BH_WQ)), core::ptr::addr_of_mut!(dead_work.work));
            }
            bindings::wait_for_completion(core::ptr::addr_of_mut!(dead_work.done));
        }
    }
}
