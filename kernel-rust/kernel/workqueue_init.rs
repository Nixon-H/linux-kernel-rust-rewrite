// SPDX-License-Identifier: GPL-2.0
//! Three-stage workqueue initialization, affinity topology pods, module
//! parameter registration, and unbound-cpumask propagation.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use kernel::prelude::export;

use crate::workqueue_abi::*;
use crate::workqueue_pool::{
    bh_pool_kick_highpri, bh_pool_kick_normal, create_worker,
    unbind_worker_exact,
};
use crate::workqueue_pwq::{
    alloc_workqueue_attrs_noprof, apply_wqattrs_cleanup, apply_wqattrs_commit, apply_wqattrs_prepare,
    init_rescuer, unbound_wq_update_pwq,
};

// Upstream keeps wq_isolated_cpumask as a cpumask_var_t static.  With
// CONFIG_SYSFS=n nothing can read it, so the oracle compiler eliminates the
// storage and both write-only updates.  Keep the state transition explicit here
// using ordinary non-volatile accesses; LLVM then performs the same dead-write
// elimination instead of materializing a Rust-only object.
static mut WQ_ISOLATED_CPUMASK: bindings::cpumask_var_t = zeroed_c_storage!();

#[inline(always)]
unsafe fn update_wq_isolated_cpumask(hk: *const bindings::cpumask) {
    // SAFETY: valid cpumask inputs.  This intentionally mirrors the non-volatile
    // upstream cpumask_andnot() operation rather than using the volatile helper:
    // volatility would prevent the exact dead-write elimination present in the
    // CONFIG_SYSFS=n oracle object.
    unsafe {
        let dst = core::ptr::addr_of_mut!(WQ_ISOLATED_CPUMASK).cast::<bindings::cpumask>();
        cpumask_andnot_exact(dst, cpu_possible_mask_ptr(), hk);
    }
}

#[inline(always)]
unsafe fn boot_bug_on(condition: bool) {
    // x86 supplies HAVE_ARCH_BUG independently of CONFIG_BUG, so even boot
    // BUG_ON() invariants are the bare architectural ud2 trap.
    unsafe { bug_on_exact(condition) }
}

#[inline(always)]
unsafe fn for_each_possible_cpu(mut f: impl FnMut(c_int)) {
    unsafe {
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                f(cpu);
            }
        }
    }
}

#[inline(always)]
unsafe fn for_each_online_cpu(mut f: impl FnMut(c_int)) {
    unsafe {
        for cpu in 0..NR_CPUS as c_int {
            if cpumask_test_cpu_exact(cpu, cpu_online_mask_ptr()) {
                f(cpu);
            }
        }
    }
}

#[inline(always)]
unsafe fn cpumask_copy_exact(dst: *mut bindings::cpumask, src: *const bindings::cpumask) {
    // SAFETY: NR_CPUS=2 in this active small-mask configuration.  Upstream
    // bitmap_copy() is an ordinary word copy rather than a volatile access.
    unsafe {
        core::ptr::write(
            core::ptr::addr_of_mut!((*dst).bits[0]),
            core::ptr::read(core::ptr::addr_of!((*src).bits[0])),
        );
    }
}

#[inline(always)]
unsafe fn get_cpu_mask(cpu: c_int) -> *const bindings::cpumask {
    // SAFETY: exact cpu_bit_bitmap indexing composition.  In NR_CPUS=2 each
    // row is one unsigned long and cpu/BITS_PER_LONG is zero.
    unsafe {
        let row = 1usize.wrapping_add((cpu as usize).wrapping_rem(BITS_PER_LONG));
        core::ptr::addr_of!(cpu_bit_bitmap)
            .cast::<c_ulong>()
            .add(row)
            .cast::<bindings::cpumask>()
    }
}

#[inline(always)]
unsafe fn init_irq_work_exact(work: *mut bindings::irq_work, func: Option<unsafe extern "C" fn(*mut bindings::irq_work)>) {
    // SAFETY: upstream init_irq_work() zero-initializes the object and stores
    // its callback at offset 0x10 in this ABI layout.
    unsafe {
        core::ptr::write_bytes(work.cast::<u8>(), 0, core::mem::size_of::<bindings::irq_work>());
        write_once((work.cast::<u8>()).add(16).cast::<Option<unsafe extern "C" fn(*mut bindings::irq_work)>>(), func);
    }
}

/// Initialize one statically allocated per-cpu worker pool.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "init_cpu_worker_pool"]
pub(crate) unsafe extern "C" fn init_cpu_worker_pool_impl(pool: *mut WorkerPool, cpu: c_int, nice: c_int) {
    // SAFETY: early boot exclusive access to static per-cpu pool storage.
    unsafe {
        boot_bug_on(init_worker_pool(pool) != 0);
        (*pool).cpu = cpu;
        cpumask_copy_exact(
            core::ptr::addr_of_mut!((*(*pool).attrs).cpumask).cast::<bindings::cpumask>(),
            get_cpu_mask(cpu),
        );
        cpumask_copy_exact(
            core::ptr::addr_of_mut!((*(*pool).attrs).__pod_cpumask).cast::<bindings::cpumask>(),
            get_cpu_mask(cpu),
        );
        (*(*pool).attrs).nice = nice;
        (*(*pool).attrs).affn_strict = true;
        (*pool).node = cpu_to_node_exact(cpu);

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        boot_bug_on(worker_pool_assign_id(pool) != 0);
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
    }
}

use crate::workqueue_pwq::{init_worker_pool, worker_pool_assign_id};

const BITS_PER_LONG: usize = 64;



#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "restrict_unbound_cpumask"]
pub(crate) unsafe extern "C" fn restrict_unbound_cpumask_impl(name: *const c_char, mask: *const bindings::cpumask) {
    // SAFETY: boot-time cpumask globals are valid and exclusively accessed.
    unsafe {
        let unbound = cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_UNBOUND_CPUMASK));
        if !cpumask_intersects_exact(unbound, mask) {
            bindings::_printk(
                b"\x014workqueue: Restricting unbound_cpumask (%*pb) with %s (%*pb) leaves no CPU, ignoring\n\0".as_ptr().cast(),
                nr_cpu_ids_read() as c_int,
                unbound,
                name,
                nr_cpu_ids_read() as c_int,
                mask,
            );
            return;
        }
        cpumask_and_exact(unbound, unbound, mask);
    }
}

unsafe fn alloc_workqueue_noprof_cast(
    fmt: *const c_char,
    flags: c_uint,
    max_active: c_int,
) -> *mut WorkqueueStruct {
    // SAFETY: exact upstream fixed-format allocation call used for system workqueues.
    unsafe { alloc_workqueue_noprof(fmt, flags, max_active).cast::<WorkqueueStruct>() }
}

/// First stage of workqueue initialization.
#[link_section = ".init.text"]
#[export]
pub(crate) unsafe extern "C" fn workqueue_init_early() {
    // SAFETY: this is called once during early boot before concurrent users;
    // initialization ordering and allocation sizes mirror upstream exactly.
    unsafe {
        // workqueues and worker_pool_idr are statically initialized in .data
        // exactly as upstream's LIST_HEAD/DEFINE_IDR objects; there is no
        // upstream runtime reinitialization here.
        cpumask_copy_exact(
            cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_ONLINE_CPUMASK)),
            cpu_online_mask_ptr(),
        );
        cpumask_copy_exact(
            cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_UNBOUND_CPUMASK)),
            cpu_possible_mask_ptr(),
        );
        restrict_unbound_cpumask_impl(
            b"HK_TYPE_DOMAIN\0".as_ptr().cast(),
            housekeeping_cpumask(HK_TYPE_DOMAIN),
        );
        if !cpumask_empty_exact(core::ptr::addr_of!(WQ_CMDLINE_CPUMASK)) {
            restrict_unbound_cpumask_impl(
                b"workqueue.unbound_cpus\0".as_ptr().cast(),
                core::ptr::addr_of!(WQ_CMDLINE_CPUMASK),
            );
        }
        cpumask_copy_exact(
            cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_REQUESTED_UNBOUND_CPUMASK)),
            cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_UNBOUND_CPUMASK)),
        );
        update_wq_isolated_cpumask(housekeeping_cpumask(HK_TYPE_DOMAIN));

        let mut kmem_args: bindings::kmem_cache_args = zeroed_c_storage!();
        kmem_args.align = core::mem::align_of::<PoolWorkqueue>() as c_uint;
        PWQ_CACHE = bindings::__kmem_cache_create_args(
            b"pool_workqueue\0".as_ptr().cast(),
            core::mem::size_of::<PoolWorkqueue>() as c_uint,
            core::ptr::addr_of_mut!(kmem_args),
            1 << 8, /* SLAB_PANIC */
        );
        UNBOUND_WQ_UPDATE_PWQ_ATTRS_BUF = alloc_workqueue_attrs_noprof();
        boot_bug_on(UNBOUND_WQ_UPDATE_PWQ_ATTRS_BUF.is_null());

        if housekeeping_enabled(HK_TYPE_TICK) {
            write_once(core::ptr::addr_of_mut!(WQ_POWER_EFFICIENT_VALUE), true);
        }

        let pt = core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_SYSTEM as usize));
        let nr = nr_cpu_ids_read() as usize;
        (*pt).pod_cpus = kzalloc_noprof_variable(core::mem::size_of::<bindings::cpumask_var_t>(), GFP_KERNEL).cast::<bindings::cpumask_var_t>();
        (*pt).pod_node = kzalloc_noprof_variable(core::mem::size_of::<c_int>(), GFP_KERNEL).cast::<c_int>();
        (*pt).cpu_pod = kzalloc_noprof_variable(nr.wrapping_mul(core::mem::size_of::<c_int>()), GFP_KERNEL).cast::<c_int>();
        boot_bug_on((*pt).pod_cpus.is_null() || (*pt).pod_node.is_null() || (*pt).cpu_pod.is_null());
        (*pt).nr_pods = 1;
        cpumask_copy_exact((*pt).pod_cpus.cast::<bindings::cpumask>(), cpu_possible_mask_ptr());
        *(*pt).pod_node = NUMA_NO_NODE;
        *(*pt).cpu_pod = 0;

        for_each_possible_cpu(|cpu| {
            for i in 0..NR_STD_WORKER_POOLS {
                let pool = per_cpu_ptr_exact(bh_worker_pools_base(), cpu).add(i);
                init_cpu_worker_pool_impl(pool, cpu, if i == 0 { 0 } else { HIGHPRI_NICE_LEVEL });
                (*pool).flags |= POOL_BH;
                let irq_work = per_cpu_ptr_exact(core::ptr::addr_of_mut!(BH_POOL_IRQ_WORKS).cast::<bindings::irq_work>(), cpu).add(i);
                init_irq_work_exact(
                    irq_work,
                    if i == 0 { Some(bh_pool_kick_normal) } else { Some(bh_pool_kick_highpri) },
                );
            }
            for i in 0..NR_STD_WORKER_POOLS {
                let pool = per_cpu_ptr_exact(cpu_worker_pools_base(), cpu).add(i);
                init_cpu_worker_pool_impl(pool, cpu, if i == 0 { 0 } else { HIGHPRI_NICE_LEVEL });
            }
        });

        for i in 0..NR_STD_WORKER_POOLS {
            let attrs = alloc_workqueue_attrs_noprof();
            boot_bug_on(attrs.is_null());
            (*attrs).nice = if i == 0 { 0 } else { HIGHPRI_NICE_LEVEL };
            array_write_exact(core::ptr::addr_of_mut!(UNBOUND_STD_WQ_ATTRS).cast::<*mut bindings::workqueue_attrs>(), i, attrs);

            let attrs = alloc_workqueue_attrs_noprof();
            boot_bug_on(attrs.is_null());
            (*attrs).nice = if i == 0 { 0 } else { HIGHPRI_NICE_LEVEL };
            (*attrs).ordered = true;
            array_write_exact(core::ptr::addr_of_mut!(ORDERED_WQ_ATTRS).cast::<*mut bindings::workqueue_attrs>(), i, attrs);
        }

        SYSTEM_WQ = alloc_workqueue_noprof_cast(b"events\0".as_ptr().cast(), WQ_PERCPU | __WQ_DEPRECATED, 0);
        SYSTEM_PERCPU_WQ = alloc_workqueue_noprof_cast(b"events\0".as_ptr().cast(), WQ_PERCPU, 0);
        SYSTEM_HIGHPRI_WQ = alloc_workqueue_noprof_cast(b"events_highpri\0".as_ptr().cast(), WQ_HIGHPRI | WQ_PERCPU, 0);
        SYSTEM_LONG_WQ = alloc_workqueue_noprof_cast(b"events_long\0".as_ptr().cast(), WQ_PERCPU, 0);
        SYSTEM_UNBOUND_WQ = alloc_workqueue_noprof_cast(b"events_unbound\0".as_ptr().cast(), WQ_UNBOUND | __WQ_DEPRECATED, WQ_MAX_ACTIVE);
        SYSTEM_DFL_WQ = alloc_workqueue_noprof_cast(b"events_unbound\0".as_ptr().cast(), WQ_UNBOUND, WQ_MAX_ACTIVE);
        SYSTEM_FREEZABLE_WQ = alloc_workqueue_noprof_cast(b"events_freezable\0".as_ptr().cast(), WQ_FREEZABLE | WQ_PERCPU, 0);
        SYSTEM_POWER_EFFICIENT_WQ = alloc_workqueue_noprof_cast(b"events_power_efficient\0".as_ptr().cast(), WQ_POWER_EFFICIENT | WQ_PERCPU, 0);
        SYSTEM_FREEZABLE_POWER_EFFICIENT_WQ = alloc_workqueue_noprof_cast(b"events_freezable_pwr_efficient\0".as_ptr().cast(), WQ_FREEZABLE | WQ_POWER_EFFICIENT | WQ_PERCPU, 0);
        SYSTEM_BH_WQ = alloc_workqueue_noprof_cast(b"events_bh\0".as_ptr().cast(), WQ_BH | WQ_PERCPU, 0);
        SYSTEM_BH_HIGHPRI_WQ = alloc_workqueue_noprof_cast(b"events_bh_highpri\0".as_ptr().cast(), WQ_BH | WQ_HIGHPRI | WQ_PERCPU, 0);
        SYSTEM_DFL_LONG_WQ = alloc_workqueue_noprof_cast(b"events_dfl_long\0".as_ptr().cast(), WQ_UNBOUND, WQ_MAX_ACTIVE);

        boot_bug_on(
            SYSTEM_WQ.is_null() || SYSTEM_PERCPU_WQ.is_null() || SYSTEM_HIGHPRI_WQ.is_null()
                || SYSTEM_LONG_WQ.is_null() || SYSTEM_UNBOUND_WQ.is_null() || SYSTEM_FREEZABLE_WQ.is_null()
                || SYSTEM_DFL_WQ.is_null() || SYSTEM_POWER_EFFICIENT_WQ.is_null()
                || SYSTEM_FREEZABLE_POWER_EFFICIENT_WQ.is_null() || SYSTEM_BH_WQ.is_null()
                || SYSTEM_BH_HIGHPRI_WQ.is_null() || SYSTEM_DFL_LONG_WQ.is_null(),
        );
    }
}

use crate::workqueue_alloc::alloc_workqueue_noprof;

#[link_section = ".init.text"]
unsafe fn wq_cpu_intensive_thresh_init() {
    // SAFETY: second-stage boot initialization before worker creation.
    unsafe {
        let worker = bindings::kthread_create_worker_on_node(
            0,
            NUMA_NO_NODE,
            b"pool_workqueue_release\0".as_ptr().cast(),
        );
        let err = worker as isize;
        boot_bug_on(err < 0 && err >= -4095);
        write_once(core::ptr::addr_of_mut!(PWQ_RELEASE_WORKER), worker);
        bindings::wake_up_process((*worker).task);

        if read_once(core::ptr::addr_of!(WQ_CPU_INTENSIVE_THRESH_US)) != c_ulong::MAX {
            return;
        }
        let mut thresh: c_ulong = 10 * USEC_PER_MSEC as c_ulong;
        let bogo = core::cmp::max(
            (read_once(core::ptr::addr_of!(loops_per_jiffy)).wrapping_div(500000)).wrapping_mul(HZ as c_ulong),
            1,
        );
        if bogo < 4000 {
            thresh = core::cmp::min(thresh.wrapping_mul(4000).wrapping_div(bogo), USEC_PER_SEC as c_ulong);
        }
        write_once(core::ptr::addr_of_mut!(WQ_CPU_INTENSIVE_THRESH_US), thresh);
    }
}

/// Second stage: create workers and bring workqueues online.
#[link_section = ".init.text"]
#[export]
pub(crate) unsafe extern "C" fn workqueue_init() {
    // SAFETY: single-threaded boot initialization, with the exact upstream
    unsafe {
        wq_cpu_intensive_thresh_init();

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        for_each_possible_cpu(|cpu| {
            for i in 0..NR_STD_WORKER_POOLS {
                let pool = per_cpu_ptr_exact(bh_worker_pools_base(), cpu).add(i);
                (*pool).node = cpu_to_node_exact(cpu);
            }
            for i in 0..NR_STD_WORKER_POOLS {
                let pool = per_cpu_ptr_exact(cpu_worker_pools_base(), cpu).add(i);
                (*pool).node = cpu_to_node_exact(cpu);
            }
        });

        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            // WARN(init_rescuer(wq), ...) evaluates init_rescuer() but emits
            // no diagnostic with CONFIG_BUG=n.
            let _ = init_rescuer(wq);
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));

        for_each_possible_cpu(|cpu| {
            for i in 0..NR_STD_WORKER_POOLS {
                let pool = per_cpu_ptr_exact(bh_worker_pools_base(), cpu).add(i);
                boot_bug_on(create_worker(pool).is_null());
            }
        });
        for_each_online_cpu(|cpu| {
            for i in 0..NR_STD_WORKER_POOLS {
                let pool = per_cpu_ptr_exact(cpu_worker_pools_base(), cpu).add(i);
                (*pool).flags &= !POOL_DISASSOCIATED;
                boot_bug_on(create_worker(pool).is_null());
            }
        });

        for bucket in 0..UNBOUND_POOL_HASH_SIZE {
            let mut hnode = read_once(core::ptr::addr_of!((*array_ptr_exact(core::ptr::addr_of_mut!(UNBOUND_POOL_HASH).cast::<bindings::hlist_head>(), bucket)).first));
            while !hnode.is_null() {
                let pool = container_of!(hnode, WorkerPool, hash_node);
                boot_bug_on(create_worker(pool).is_null());
                hnode = read_once(core::ptr::addr_of!((*hnode).next));
            }
        }
        write_once(core::ptr::addr_of_mut!(WQ_ONLINE), true);
    }
}

// ---- CPU affinity topology pods ------------------------------------------------

#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "cpus_dont_share"]
pub(crate) unsafe extern "C" fn cpus_dont_share_impl(_cpu0: c_int, _cpu1: c_int) -> bool {
    false
}

#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "cpus_share_smt"]
pub(crate) unsafe extern "C" fn cpus_share_smt_impl(cpu0: c_int, cpu1: c_int) -> bool {
    // SAFETY: cpu indices are possible-CPU bounded during init topology.
    // cpu_sibling_map is a DEFINE_PER_CPU cpumask_var_t array; unlike ordinary
    // static storage, each CPU's entry is reached through __per_cpu_offset.
    unsafe {
        let smt = per_cpu_ptr_const_exact(core::ptr::addr_of!(cpu_sibling_map), cpu1)
            .cast::<bindings::cpumask>();
        cpumask_test_cpu_exact(cpu0, smt)
    }
}

#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "cpus_share_numa"]
pub(crate) unsafe extern "C" fn cpus_share_numa_impl(cpu0: c_int, cpu1: c_int) -> bool {
    cpu_to_node_exact(cpu0) == cpu_to_node_exact(cpu1)
}

#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "init_pod_type"]
pub(crate) unsafe extern "C" fn init_pod_type_impl(
    pt: *mut WqPodType,
    cpus_share_pod: Option<unsafe extern "C" fn(c_int, c_int) -> bool>,
) {
    // SAFETY: boot-time exclusive topology storage.  Allocation shapes exactly
    // match cpumask_var_t/int arrays in upstream.
    unsafe {
        let nr = nr_cpu_ids_read() as usize;
        (*pt).nr_pods = 0;
        (*pt).cpu_pod = kzalloc_noprof_variable(nr.wrapping_mul(core::mem::size_of::<c_int>()), GFP_KERNEL).cast::<c_int>();
        boot_bug_on((*pt).cpu_pod.is_null());
        let f = match cpus_share_pod {
            Some(f) => f,
            None => return,
        };

        for cur in 0..NR_CPUS as c_int {
            if !cpumask_test_cpu_exact(cur, cpu_possible_mask_ptr()) {
                continue;
            }
            for pre in 0..NR_CPUS as c_int {
                if !cpumask_test_cpu_exact(pre, cpu_possible_mask_ptr()) {
                    continue;
                }
                if pre >= cur {
                    *(*pt).cpu_pod.add(cur as usize) = (*pt).nr_pods;
                    (*pt).nr_pods = (*pt).nr_pods.wrapping_add(1);
                    break;
                }
                if f(cur, pre) {
                    *(*pt).cpu_pod.add(cur as usize) = *(*pt).cpu_pod.add(pre as usize);
                    break;
                }
            }
        }

        let pods = (*pt).nr_pods as usize;
        (*pt).pod_cpus = kzalloc_noprof_variable(pods.wrapping_mul(core::mem::size_of::<bindings::cpumask_var_t>()), GFP_KERNEL).cast::<bindings::cpumask_var_t>();
        (*pt).pod_node = kzalloc_noprof_variable(pods.wrapping_mul(core::mem::size_of::<c_int>()), GFP_KERNEL).cast::<c_int>();
        boot_bug_on((*pt).pod_cpus.is_null() || (*pt).pod_node.is_null());

        for cpu in 0..NR_CPUS as c_int {
            if !cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                continue;
            }
            let pod = *(*pt).cpu_pod.add(cpu as usize);
            cpumask_set_cpu_exact(cpu as c_uint, (*pt).pod_cpus.add(pod as usize).cast::<bindings::cpumask>());
            *(*pt).pod_node.add(pod as usize) = cpu_to_node_exact(cpu);
        }
    }
}

#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "cpus_share_cache_shard"]
pub(crate) unsafe extern "C" fn cpus_share_cache_shard_impl(cpu0: c_int, cpu1: c_int) -> bool {
    // SAFETY: exact upstream cache/shard predicate composition.
    unsafe {
        if !bindings::cpus_share_cache(cpu0, cpu1) {
            return false;
        }
        read_once(core::ptr::addr_of!(*array_ptr_exact(core::ptr::addr_of_mut!(CPU_SHARD_ID).cast::<c_int>(), cpu0 as usize))) == read_once(core::ptr::addr_of!(*array_ptr_exact(core::ptr::addr_of_mut!(CPU_SHARD_ID).cast::<c_int>(), cpu1 as usize)))
    }
}

#[link_section = ".init.text"]
unsafe fn llc_count_cores(pod_cpus: *const bindings::cpumask, smt_pods: *mut WqPodType) -> c_int {
    // SAFETY: valid boot topology pods.
    unsafe {
        let mut nr_cores: c_int = 0;
        // for_each_cpu() scans the compile-time small_cpumask_bits width
        // (NR_CPUS=2), not runtime nr_cpu_ids.
        for cpu in 0..NR_CPUS as c_int {
            if !cpumask_test_cpu_exact(cpu, pod_cpus) {
                continue;
            }
            let pod = *(*smt_pods).cpu_pod.add(cpu as usize);
            let siblings = (*smt_pods).pod_cpus.add(pod as usize).cast::<bindings::cpumask>();
            let first = cpumask_first_exact(siblings) as c_int;
            if first == cpu {
                nr_cores = nr_cores.wrapping_add(1);
            }
        }
        nr_cores
    }
}

#[inline(always)]
#[link_section = ".init.text"]
fn llc_shard_size(shard_id: c_int, cores_per_shard: c_int, nr_large_shards: c_int) -> c_int {
    if shard_id < nr_large_shards { cores_per_shard.wrapping_add(1) } else { cores_per_shard }
}

#[inline(always)]
#[link_section = ".init.text"]
fn llc_calc_shard_layout(nr_cores: c_int) -> (c_int, c_int, c_int) {
    // precompute_cache_shard_ids() normalizes a zero parameter to one before
    // this helper can run.  wq_cache_shard_size is unsigned int upstream, so
    // DIV_ROUND_CLOSEST performs u32 arithmetic even though nr_cores is int;
    // values above INT_MAX must not become negative here.
    let target = core::cmp::max(read_once_constish_cache_shard_size() as u32, 1);
    let nr_shards_u = core::cmp::max(
        1,
        (nr_cores as u32).wrapping_add(target.wrapping_div(2)).wrapping_div(target),
    );
    let nr_shards = nr_shards_u as c_int;
    (nr_shards, nr_cores.wrapping_div(nr_shards), nr_cores.wrapping_rem(nr_shards))
}

#[inline(always)]
fn read_once_constish_cache_shard_size() -> c_uint {
    // SAFETY: initialization-time scalar read.
    unsafe { read_once(core::ptr::addr_of!(WQ_CACHE_SHARD_SIZE)) }
}

#[link_section = ".init.text"]
unsafe fn llc_populate_cpu_shard_id(pod_cpus: *const bindings::cpumask, smt_pods: *mut WqPodType, nr_cores: c_int) {
    // SAFETY: valid boot topology pods and CPU_SHARD_ID static storage.
    unsafe {
        let (_nr_shards, cores_per_shard, nr_large_shards) = llc_calc_shard_layout(nr_cores);
        let mut cores_in_shard: c_int = 0;
        let mut shard_id: c_int = 0;
        // Upstream for_each_cpu() scans the compile-time small_cpumask_bits
        // width (NR_CPUS=2), not runtime nr_cpu_ids.  The runtime-width test
        // below remains only for the explicit upstream leader >= nr_cpu_ids
        // bounds guard.
        for cpu in 0..NR_CPUS as c_int {
            if !cpumask_test_cpu_exact(cpu, pod_cpus) {
                continue;
            }
            let pod = *(*smt_pods).cpu_pod.add(cpu as usize);
            let siblings = (*smt_pods).pod_cpus.add(pod as usize).cast::<bindings::cpumask>();
            let leader = cpumask_first_exact(siblings) as c_int;
            if leader == cpu {
                if cores_in_shard == llc_shard_size(shard_id, cores_per_shard, nr_large_shards) {
                    shard_id = shard_id.wrapping_add(1);
                    cores_in_shard = 0;
                }
                cores_in_shard = cores_in_shard.wrapping_add(1);
                array_write_exact(core::ptr::addr_of_mut!(CPU_SHARD_ID).cast::<c_int>(), cpu as usize, shard_id);
            } else if leader < nr_cpu_ids_read() as c_int {
                let leader_shard = array_read_exact(core::ptr::addr_of!(CPU_SHARD_ID).cast::<c_int>(), leader as usize);
                array_write_exact(core::ptr::addr_of_mut!(CPU_SHARD_ID).cast::<c_int>(), cpu as usize, leader_shard);
            }
        }
    }
}

#[link_section = ".init.text"]
unsafe fn precompute_cache_shard_ids() {
    // SAFETY: called after SMT/cache pod construction as upstream requires.
    unsafe {
        if read_once(core::ptr::addr_of!(WQ_CACHE_SHARD_SIZE)) == 0 {
            bindings::_printk(b"\x014workqueue: cache_shard_size must be > 0, setting to 1\n\0".as_ptr().cast());
            write_once(core::ptr::addr_of_mut!(WQ_CACHE_SHARD_SIZE), 1);
        }
        let llc = core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_CACHE as usize));
        let smt = core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_SMT as usize));
        for pod in 0..(*llc).nr_pods {
            let cpus = (*llc).pod_cpus.add(pod as usize).cast::<bindings::cpumask>();
            let nr_cores = llc_count_cores(cpus, smt);
            llc_populate_cpu_shard_id(cpus, smt, nr_cores);
        }
    }
}

/// Third stage: initialize affinity topology and re-map unbound workqueues.
#[link_section = ".init.text"]
#[export]
pub(crate) unsafe extern "C" fn workqueue_init_topology() {
    // SAFETY: single boot-time topology initialization followed by pool-mutex
    unsafe {
        init_pod_type_impl(
            core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_CPU as usize)),
            Some(cpus_dont_share_impl),
        );
        init_pod_type_impl(
            core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_SMT as usize)),
            Some(cpus_share_smt_impl),
        );
        init_pod_type_impl(
            core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_CACHE as usize)),
            Some(bindings::cpus_share_cache),
        );
        precompute_cache_shard_ids();
        init_pod_type_impl(
            core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_CACHE_SHARD as usize)),
            Some(cpus_share_cache_shard_impl),
        );
        init_pod_type_impl(
            core::ptr::addr_of_mut!(*array_ptr_exact(core::ptr::addr_of_mut!(WQ_POD_TYPES).cast::<WqPodType>(), WQ_AFFN_NUMA as usize)),
            Some(cpus_share_numa_impl),
        );
        write_once(core::ptr::addr_of_mut!(WQ_TOPO_INITIALIZED), true);

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            for_each_online_cpu(|cpu| {
                unbound_wq_update_pwq(wq, cpu);
            });
            if ((*wq).flags & WQ_UNBOUND) != 0 {
                bindings::mutex_lock(core::ptr::addr_of_mut!((*wq).mutex));
                crate::workqueue_pwq::wq_update_node_max_active(wq, -1);
                bindings::mutex_unlock(core::ptr::addr_of_mut!((*wq).mutex));
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
    }
}

// ---- Unbound cpumask propagation, parameters, and boot setup -------------------

unsafe fn workqueue_apply_unbound_cpumask(unbound_cpumask: *const bindings::cpumask) -> c_int {
    // SAFETY: caller holds wq_pool_mutex.  Context list mechanics and the
    // commit/cleanup split are upstream exact.
    unsafe {
        let mut ctxs: bindings::list_head = zeroed_c_storage!();
        init_list_head(core::ptr::addr_of_mut!(ctxs));
        let mut ret = 0;

        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            if ((*wq).flags & WQ_UNBOUND) != 0 && ((*wq).flags & __WQ_DESTROYING) == 0 {
                let ctx = apply_wqattrs_prepare(wq, (*wq).attrs, unbound_cpumask);
                if is_err(ctx.cast::<c_void>()) {
                    ret = ptr_err(ctx.cast::<c_void>());
                    break;
                }
                list_add_tail(core::ptr::addr_of_mut!((*ctx).list), core::ptr::addr_of_mut!(ctxs));
            }
            node = read_once(core::ptr::addr_of!((*node).next));
        }

        let mut cnode = read_once(core::ptr::addr_of!(ctxs.next));
        while cnode != core::ptr::addr_of_mut!(ctxs) {
            let ctx = container_of!(cnode, ApplyWqattrsCtx, list);
            let next = read_once(core::ptr::addr_of!((*cnode).next));
            if ret == 0 {
                apply_wqattrs_commit(ctx);
            }
            apply_wqattrs_cleanup(ctx);
            cnode = next;
        }

        if ret == 0 {
            bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
            cpumask_copy_exact(
                cpumask_var_ptr(core::ptr::addr_of_mut!(WQ_UNBOUND_CPUMASK)),
                unbound_cpumask,
            );
            node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
            while node != head {
                let wq = container_of!(node, WorkqueueStruct, list);
                if !(*wq).rescuer.is_null() && (*(*wq).rescuer).pool.is_null() {
                    unbind_worker_exact((*wq).rescuer);
                }
                node = read_once(core::ptr::addr_of!((*node).next));
            }
            for cpu in 0..NR_CPUS as c_int {
                if !cpumask_test_cpu_exact(cpu, cpu_possible_mask_ptr()) {
                    continue;
                }
                for i in 0..NR_STD_WORKER_POOLS {
                    let pool = per_cpu_ptr_exact(cpu_worker_pools_base(), cpu).add(i);
                    if ((*pool).flags & POOL_DISASSOCIATED) == 0 {
                        continue;
                    }
                    let whead = core::ptr::addr_of_mut!((*pool).workers);
                    let mut wnode = read_once(core::ptr::addr_of!((*pool).workers.next));
                    while wnode != whead {
                        let worker = container_of!(wnode, Worker, node);
                        unbind_worker_exact(worker);
                        wnode = read_once(core::ptr::addr_of!((*wnode).next));
                    }
                }
            }
            bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_ATTACH_MUTEX));
        }
        ret
    }
}

/// Propagate a housekeeping cpumask update.
#[export]
pub(crate) unsafe extern "C" fn workqueue_unbound_housekeeping_update(hk: *const bindings::cpumask) -> c_int {
    // SAFETY: housekeeping caller supplies a valid mask; cpumask_var_t is
    unsafe {
        let mut mask: bindings::cpumask_var_t = zeroed_c_storage!();
        let tmp = core::ptr::addr_of_mut!(mask).cast::<bindings::cpumask>();
        let mut ret = 0;

        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        if !cpumask_and_exact(
            tmp,
            cpumask_var_const_ptr(core::ptr::addr_of!(WQ_REQUESTED_UNBOUND_CPUMASK)),
            hk,
        ) {
            cpumask_copy_exact(tmp, cpumask_var_const_ptr(core::ptr::addr_of!(WQ_REQUESTED_UNBOUND_CPUMASK)));
        }
        if !cpumask_equal_exact(tmp, cpumask_var_const_ptr(core::ptr::addr_of!(WQ_UNBOUND_CPUMASK))) {
            ret = workqueue_apply_unbound_cpumask(tmp);
        }
        if ret == 0 {
            update_wq_isolated_cpumask(hk);
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        ret
    }
}

#[inline(never)]
#[export_name = "wq_affn_dfl_set"]
pub(crate) unsafe extern "C" fn wq_affn_dfl_set_impl(val: *const c_char, _kp: *const bindings::kernel_param) -> c_int {
    // SAFETY: kernel parameter core supplies NUL-terminated input.
    unsafe {
        let affn = bindings::__sysfs_match_string(
            core::ptr::addr_of!(WQ_AFFN_NAMES).cast::<*const c_char>(),
            WQ_AFFN_NR_TYPES as usize,
            val,
        );
        if affn < 0 {
            return affn;
        }
        if affn == WQ_AFFN_DFL as c_int {
            return -EINVAL;
        }
        bindings::cpus_read_lock();
        bindings::mutex_lock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        write_once(core::ptr::addr_of_mut!(WQ_AFFN_DFL_VALUE), affn as c_uint);
        let head = core::ptr::addr_of_mut!(WORKQUEUES);
        let mut node = read_once(core::ptr::addr_of!(WORKQUEUES.next));
        while node != head {
            let wq = container_of!(node, WorkqueueStruct, list);
            for_each_online_cpu(|cpu| {
                unbound_wq_update_pwq(wq, cpu);
            });
            node = read_once(core::ptr::addr_of!((*node).next));
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!(WQ_POOL_MUTEX));
        bindings::cpus_read_unlock();
        0
    }
}

#[inline(never)]
#[export_name = "wq_affn_dfl_get"]
pub(crate) unsafe extern "C" fn wq_affn_dfl_get_impl(buffer: *mut c_char, _kp: *const bindings::kernel_param) -> c_int {
    // SAFETY: kernel parameter core supplies PAGE_SIZE output storage.
    unsafe {
        let dfl = read_once(core::ptr::addr_of!(WQ_AFFN_DFL_VALUE)) as usize;
        bindings::scnprintf(
            buffer,
            PAGE_SIZE,
            b"%s\n\0".as_ptr().cast(),
            array_read_exact(core::ptr::addr_of!(WQ_AFFN_NAMES).cast::<*const c_char>(), dfl),
        )
    }
}

/// Flush-systemwide warning hook.
#[export]
pub(crate) unsafe extern "C" fn __warn_flushing_systemwide_wq() {
    // SAFETY: diagnostic-only upstream warning path.
    unsafe {
        bindings::_printk(b"\x014WARNING: Flushing system-wide workqueues will be prohibited in near future.\n\0".as_ptr().cast());
        bindings::dump_stack();
    }
}

/// Parse workqueue.unbound_cpus boot parameter.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "workqueue_unbound_cpus_setup"]
pub(crate) unsafe extern "C" fn workqueue_unbound_cpus_setup_impl(str_: *mut c_char) -> c_int {
    // SAFETY: boot parameter parser supplies mutable NUL-terminated text.
    unsafe {
        if bindings::bitmap_parselist(
            str_.cast_const(),
            core::ptr::addr_of_mut!(WQ_CMDLINE_CPUMASK.bits[0]),
            nr_cpu_ids_read() as c_int,
        ) < 0 {
            cpumask_clear_exact(core::ptr::addr_of_mut!(WQ_CMDLINE_CPUMASK));
            bindings::_printk(b"\x014workqueue.unbound_cpus: incorrect CPU range, using default\n\0".as_ptr().cast());
        }
        1
    }
}

// Affinity-name strings are supplied by the exact Rust static in workqueue_abi.

core::arch::global_asm!(
    ".section .modinfo,\"a\"",
    ".asciz \"workqueue.parmtype=debug_force_rr_cpu:bool\"",
    ".asciz \"workqueue.parmtype=cache_shard_size:uint\"",
    ".asciz \"workqueue.parmtype=power_efficient:bool\"",
    ".asciz \"workqueue.parmtype=cpu_intensive_thresh_us:ulong\"",
    ".previous",
);

// Parameter records.  Layout is struct kernel_param: name, module, ops,
// perm/level/flags, padding, union argument.  Permission 0644 and level -1
// are the built-in module_param values seen in the oracle object.
core::arch::global_asm!(
    ".section \"__param\",\"a\"",
    ".balign 8",
    ".globl __param_default_affinity_scope",
    "__param_default_affinity_scope:",
    ".quad __param_str_default_affinity_scope",
    ".quad 0",
    ".quad wq_affn_dfl_ops",
    ".short 420", ".byte 255", ".byte 0", ".balign 8",
    ".quad 0",

    ".globl __param_debug_force_rr_cpu",
    "__param_debug_force_rr_cpu:",
    ".quad __param_str_debug_force_rr_cpu",
    ".quad 0",
    ".quad param_ops_bool",
    ".short 420", ".byte 255", ".byte 0", ".balign 8",
    ".quad wq_debug_force_rr_cpu",

    ".globl __param_cache_shard_size",
    "__param_cache_shard_size:",
    ".quad __param_str_cache_shard_size",
    ".quad 0",
    ".quad param_ops_uint",
    ".short 292", ".byte 255", ".byte 0", ".balign 8",
    ".quad wq_cache_shard_size",

    ".globl __param_power_efficient",
    "__param_power_efficient:",
    ".quad __param_str_power_efficient",
    ".quad 0",
    ".quad param_ops_bool",
    ".short 292", ".byte 255", ".byte 0", ".balign 8",
    ".quad wq_power_efficient",

    ".globl __param_cpu_intensive_thresh_us",
    "__param_cpu_intensive_thresh_us:",
    ".quad __param_str_cpu_intensive_thresh_us",
    ".quad 0",
    ".quad param_ops_ulong",
    ".short 420", ".byte 255", ".byte 0", ".balign 8",
    ".quad wq_cpu_intensive_thresh_us",
    ".previous",
);

core::arch::global_asm!(
    ".section .init.rodata,\"a\"",
    ".globl __setup_str_workqueue_unbound_cpus_setup",
    "__setup_str_workqueue_unbound_cpus_setup:",
    ".asciz \"workqueue.unbound_cpus=\"",
    ".previous",
    ".section .init.setup,\"aw\"",
    ".balign 8",
    ".globl __setup_workqueue_unbound_cpus_setup",
    "__setup_workqueue_unbound_cpus_setup:",
    ".quad __setup_str_workqueue_unbound_cpus_setup",
    ".quad workqueue_unbound_cpus_setup",
    ".long 0", ".long 0",
    ".previous",
);
