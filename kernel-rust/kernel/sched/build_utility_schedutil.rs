// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/cpufreq_schedutil.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! The schedutil cpufreq governor: frequency selection from scheduler CPU
//! utilization data.
//!
//! Validated active-config composition:
//! - CONFIG_NO_HZ_COMMON unset — sugov_hold_freq is the constant-false
//!   inline and struct sugov_cpu has no saved_idle_calls member.
//! - SCHED_CLASS_EXT unset — scx_switched_all() is the constant false and
//!   scx_cpuperf_target() the constant zero.
//! - ENERGY_MODEL unset — em_rebuild_sched_domains() is an empty inline.
//! - CONFIG_SYSFS unset — sysfs_emit returns zero inline; the attribute/
//!   kobject registration machinery still compiles through the kobject core.
//! - arch_scale_freq_ref is the zero-returning inline on x86 in this
//!   configuration; arch_scale_freq_invariant is the extern static-key test.
//!
//! Memory-ordering preservation:
//! - `sugov_should_update_freq` preserves the limits_changed read/clear and
//!   the explicit smp_mb() pairing with the smp_wmb() in sugov_limits()
//!   exactly as upstream documents.
//! - `sugov_deferred_update`/irq_work/kthread_work chaining preserves the
//!   exact update_lock irqsave composition including the sugov_work
//!   work_in_progress publication protocol.
//! - The hook publication in sugov_start happens only after all per-CPU data
//!   initialization, exactly upstream.
//!
//! Struct-layout note: sugov_policy/sugov_cpu/sugov_tunables are file-local
//! upstream types; their layout is crate-internal but every container_of
//! composition is done in Rust with compiler-verified offsets, so the layout
//! is self-consistent exactly as upstream's is.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use super::build_utility_abi as abi;

unsafe extern "C" {
    fn cpufreq_driver_resolve_freq(policy: *mut bindings::cpufreq_policy, target: c_uint) -> c_uint;
    fn cpufreq_driver_fast_switch(policy: *mut bindings::cpufreq_policy, target: c_uint) -> c_int;
    fn cpufreq_driver_adjust_perf(
        policy: *mut bindings::cpufreq_policy,
        min: c_ulong,
        target: c_ulong,
        max: c_ulong,
        capacity: c_ulong,
    );
    fn cpufreq_driver_test_flags(flags: c_uint) -> bool;
    fn cpufreq_driver_has_adjust_perf() -> bool;
    fn __cpufreq_driver_target(
        policy: *mut bindings::cpufreq_policy,
        target: c_uint,
        relation: c_uint,
    ) -> c_int;
    fn cpufreq_enable_fast_switch(policy: *mut bindings::cpufreq_policy);
    fn cpufreq_disable_fast_switch(policy: *mut bindings::cpufreq_policy);
    fn cpufreq_policy_transition_delay_us(policy: *mut bindings::cpufreq_policy) -> c_uint;
    fn cpufreq_register_governor(governor: *mut bindings::cpufreq_governor) -> c_int;
    fn arch_scale_cpu_capacity(cpu: c_int) -> c_ulong;
    static arch_scale_freq_key: c_int;
    fn effective_cpu_util(
        cpu: c_int,
        util: c_ulong,
        min: *mut c_ulong,
        max: *mut c_ulong,
    ) -> c_ulong;
    fn cpu_util_cfs_boost(cpu: c_int) -> c_ulong;
    fn irq_work_queue(work: *mut bindings::irq_work);
    fn irq_work_sync(work: *mut bindings::irq_work);
    fn kthread_queue_work(worker: *mut bindings::kthread_worker, work: *mut bindings::kthread_work);
    fn kthread_cancel_work_sync(work: *mut bindings::kthread_work);
    fn __kthread_init_worker(worker: *mut bindings::kthread_worker, namefmt: *const u8, ...);
    fn kthread_flush_worker(worker: *mut bindings::kthread_worker);
    fn kthread_worker_fn(data: *mut c_void) -> c_int;
    fn kthread_create_on_node(
        threadfn: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        data: *mut c_void,
        node: c_int,
        namefmt: *const u8,
        ...
    ) -> *mut bindings::task_struct;
    fn kthread_stop(task: *mut bindings::task_struct) -> c_int;
    fn kthread_bind_mask(task: *mut bindings::task_struct, mask: *const bindings::cpumask);
    fn wake_up_process(task: *mut bindings::task_struct) -> c_int;
    fn set_cpus_allowed_ptr(task: *mut bindings::task_struct, mask: *const bindings::cpumask) -> c_int;
    fn sched_setattr_nocheck(task: *mut bindings::task_struct, attr: *const c_void) -> c_int;
    fn mutex_lock(lock: *mut bindings::mutex);
    fn mutex_unlock(lock: *mut bindings::mutex);
    fn mutex_init_generic(lock: *mut bindings::mutex, name: *const u8, key: *mut c_void);
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn synchronize_rcu();
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    static system_percpu_wq: *mut c_void;
    fn queue_work_on(cpu: c_int, wq: *mut c_void, work: *mut c_void) -> bool;
    fn kfree(ptr: *const c_void);
    fn kstrtouint(s: *const u8, base: c_uint, res: *mut c_uint) -> c_int;
    fn kobject_init_and_add(
        kobj: *mut bindings::kobject,
        ktype: *mut bindings::kobj_type,
        parent: *mut bindings::kobject,
        fmt: *const u8,
        ...
    ) -> c_int;
    fn kobject_put(kobj: *mut bindings::kobject);
    fn gov_attr_set_init(attr_set: *mut GovAttrSet, hook: *mut bindings::list_head);
    fn gov_attr_set_get(attr_set: *mut GovAttrSet, hook: *mut bindings::list_head);
    fn gov_attr_set_put(attr_set: *mut GovAttrSet, hook: *mut bindings::list_head) -> c_uint;
    fn get_governor_parent_kobj(policy: *mut bindings::cpufreq_policy) -> *mut bindings::kobject;
    fn have_governor_per_policy() -> bool;
    static governor_sysfs_ops: c_void;
    fn _printk(fmt: *const u8, ...) -> c_int;
}

const IOWAIT_BOOST_MIN: c_uint = (abi::SCHED_CAPACITY_SCALE / 8) as c_uint;
const SCHED_CAPACITY_SHIFT: u32 = 10;
const CPUFREQ_NEED_UPDATE_LIMITS: c_uint = 1;
const CPUFREQ_GOV_DYNAMIC_SWITCHING: c_uint = 1;
const CPUFREQ_RELATION_L: c_uint = 0;
const CPUFREQ_RELATION_HE: c_uint = 5;
const CPUFREQ_RELATION_LE: c_uint = 4;
const GFP_KERNEL: c_uint = 3264;
const SCHED_DEADLINE: c_uint = 6;
const SCHED_FLAG_SUGOV: u64 = 0x1000_0000;
const NSEC_PER_MSEC: u64 = 1_000_000;
const NUMA_NO_NODE: c_int = -1;
const _: () = assert!(abi::TICK_NSEC == 4_000_000);

/* cpufreq_policy offsets (probe-verified round 2) */
const CPOL_CPUS: usize = 0;
const CPOL_RELATED_CPUS: usize = 8;
const CPOL_CPU: usize = 28;
const CPOL_CPUINFO_MAX_FREQ: usize = 40;
const CPOL_MIN: usize = 52;
const CPOL_MAX: usize = 56;
const CPOL_CUR: usize = 60;
const CPOL_GOVERNOR: usize = 80;
const CPOL_GOVERNOR_DATA: usize = 88;
const CPOL_FAST_SWITCH_ENABLED: usize = 633;
const CPOL_DVFS_POSSIBLE: usize = 640;

/* ------------------------------------------------------------------------ *
 * File-local struct mirrors (crate-internal layout, see module header).
 * ------------------------------------------------------------------------ */

/// struct gov_attr_set — probe-verified layout (112 bytes); only the
/// positions used through extern interfaces matter.
#[repr(C)]
pub(crate) struct GovAttrSet {
    pub(crate) kobj: bindings::kobject,
    pub(crate) policy_list: bindings::list_head,
    pub(crate) update_lock: bindings::mutex,
    pub(crate) _pad: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<GovAttrSet>() == 112);
const _: () = assert!(core::mem::size_of::<bindings::kobject>() == 64);
const _: () = assert!(core::mem::offset_of!(GovAttrSet, policy_list) == 64);
const _: () = assert!(core::mem::offset_of!(GovAttrSet, update_lock) == 80);
const _: () = assert!(core::mem::offset_of!(GovAttrSet, kobj) == 0);

/// Upstream `struct sugov_tunables`.
#[repr(C)]
struct SugovTunables {
    attr_set: GovAttrSet,
    rate_limit_us: c_uint,
    _pad: c_uint,
}

/// Upstream `struct sugov_policy`.
#[repr(C)]
struct SugovPolicy {
    policy: *mut bindings::cpufreq_policy,
    tunables: *mut SugovTunables,
    tunables_hook: bindings::list_head,
    update_lock: bindings::raw_spinlock_t,
    _pad0: c_int,
    last_freq_update_time: u64,
    freq_update_delay_ns: i64,
    next_freq: c_uint,
    cached_raw_freq: c_uint,
    irq_work: bindings::irq_work,
    work: bindings::kthread_work,
    work_lock: bindings::mutex,
    worker: bindings::kthread_worker,
    thread: *mut bindings::task_struct,
    work_in_progress: bool,
    limits_changed: bool,
    need_freq_update: bool,
    _pad1: [u8; 5],
}

/// Upstream `struct sugov_cpu` — NO_HZ_COMMON unset layout (no
/// saved_idle_calls).
#[repr(C)]
struct SugovCpu {
    update_util: bindings::update_util_data,
    sg_policy: *mut SugovPolicy,
    cpu: c_uint,
    iowait_boost_pending: bool,
    _pad0: [u8; 2],
    iowait_boost: c_uint,
    last_update: u64,
    util: c_ulong,
    bw_min: c_ulong,
    bw_max: c_ulong,
}

/// The per-CPU sugov_cpu array.
#[repr(C)]
struct PerCpuSugov {
    data: SugovCpu,
}

unsafe impl Sync for PerCpuSugov {}

#[link_section = ".data..percpu"]
#[export_name = "sugov_cpu"]
static mut SUGOV_CPU: PerCpuSugov = PerCpuSugov {
    data: SugovCpu {
        update_util: bindings::update_util_data { func: None },
        sg_policy: core::ptr::null_mut(),
        cpu: 0,
        iowait_boost_pending: false,
        _pad0: [0; 2],
        iowait_boost: 0,
        last_update: 0,
        util: 0,
        bw_min: 0,
        bw_max: 0,
    },
};

/// `&per_cpu(sugov_cpu, cpu)` composition.
///
/// # Safety
///
/// `cpu` must be a possible CPU.
#[inline(always)]
unsafe fn per_cpu_sugov(cpu: c_int) -> *mut SugovCpu {
    // SAFETY: cpu validity is the caller contract.
    unsafe {
        let off = abi::per_cpu_offset_read(cpu);
        let base = core::ptr::addr_of_mut!(SUGOV_CPU) as usize;
        base.wrapping_add(off as usize) as *mut SugovCpu
    }
}

/// this-CPU sugov_cpu pointer — %gs:this_cpu_off composition.
#[inline(always)]
fn this_sugov() -> *mut SugovCpu {
    let off = abi::this_cpu_off_read();
    let base = core::ptr::addr_of_mut!(SUGOV_CPU) as usize;
    base.wrapping_add(off as usize) as *mut SugovCpu
}

/* ------------------------------------------------------------------------ *
 * cpufreq_policy field access helpers (probe-verified offsets).
 * ------------------------------------------------------------------------ */

/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn pol_bool(policy: *const bindings::cpufreq_policy, off: usize) -> bool {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((policy as *const u8).add(off).cast::<bool>()) }
}

/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn pol_u32(policy: *const bindings::cpufreq_policy, off: usize) -> c_uint {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((policy as *const u8).add(off).cast::<c_uint>()) }
}

/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn pol_ptr(policy: *const bindings::cpufreq_policy, off: usize) -> *mut c_void {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((policy as *const u8).add(off).cast::<*mut c_void>()) }
}

/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn pol_ptr_write(policy: *mut bindings::cpufreq_policy, off: usize, val: *mut c_void) {
    // SAFETY: caller contract.
    unsafe { core::ptr::write_volatile((policy as *mut u8).add(off).cast::<*mut c_void>(), val) };
}

/// cpumask word of policy->cpus (first member).
///
/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn pol_cpus_word(policy: *const bindings::cpufreq_policy) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((policy as *const u8).add(CPOL_CPUS).cast::<c_ulong>()) }
}

/// cpumask word of policy->related_cpus.
///
/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn pol_related_cpus_word(policy: *const bindings::cpufreq_policy) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile((policy as *const u8).add(CPOL_RELATED_CPUS).cast::<c_ulong>()) }
}

/// cpumask_nth(n, mask) — the n-th set bit index or nr_cpumask_bits when
/// absent.  Single-word cpumask composition.
///
/// # Safety
///
/// Valid mask storage.
#[inline(always)]
unsafe fn cpumask_nth(n: c_uint, mask: *const bindings::cpumask) -> c_uint {
    // SAFETY: caller contract.
    unsafe {
        let w = core::ptr::read_volatile(mask.cast::<c_ulong>());
        let mut seen = 0u32;
        let nr_cpumask_bits = abi::nr_cpu_ids_read() as c_uint;
        for bit in 0..64u32 {
            if bit >= nr_cpumask_bits {
                break;
            }
            if (w >> bit) & 1 != 0 {
                if seen == n {
                    return bit;
                }
                seen += 1;
            }
        }
        nr_cpumask_bits
    }
}

/// policy_is_shared inline.
///
/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn policy_is_shared(policy: *mut bindings::cpufreq_policy) -> bool {
    // SAFETY: caller contract.
    unsafe { cpumask_nth(1, (policy as *const u8).add(CPOL_CPUS).cast()) < abi::nr_cpu_ids_read() as c_uint }
}

/// Upstream `arch_scale_freq_invariant` — extern static-key count test.
#[inline(always)]
fn arch_scale_freq_invariant() -> bool {
    // SAFETY: valid kernel-lifetime key storage.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(arch_scale_freq_key)) > 0 }
}

/// cpu_bw_dl inline — (rq->dl.running_bw * 1024) >> BW_SHIFT.
///
/// # Safety
///
/// Valid runqueue storage.
#[inline(always)]
unsafe fn cpu_bw_dl(rq: *mut abi::RunqueueMirror) -> c_ulong {
    // SAFETY: caller contract.
    unsafe {
        let bw = core::ptr::read_volatile(core::ptr::addr_of!((*rq).dl.running_bw)) as u64;
        (bw.wrapping_mul(abi::SCHED_CAPACITY_SCALE as u64) >> 20) as c_ulong
    }
}



/* ------------------------------------------------------------------------ *
 * Governor internals.
 * ------------------------------------------------------------------------ */

/// Upstream `sugov_update_rate_limit_us`.
///
/// # Safety
///
/// Valid sg_policy storage.
unsafe fn sugov_update_rate_limit_us(sg_policy: *mut SugovPolicy) {
    // SAFETY: caller contract; forced 64-bit multiplication exactly upstream.
    unsafe {
        let tunables = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).tunables));
        let rate = core::ptr::read_volatile(core::ptr::addr_of!((*tunables).rate_limit_us));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_policy).freq_update_delay_ns),
            (rate as i64).wrapping_mul(abi::NSEC_PER_USEC as i64),
        );
    }
}

/// Upstream `sugov_update_rate_limit_us_sync` — mutex-serialized variant.
///
/// # Safety
///
/// Valid sg_policy storage.
unsafe fn sugov_update_rate_limit_us_sync(sg_policy: *mut SugovPolicy) {
    // SAFETY: caller contract.
    unsafe {
        let tunables = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).tunables));
        mutex_lock(core::ptr::addr_of_mut!((*tunables).attr_set.update_lock));
        sugov_update_rate_limit_us(sg_policy);
        mutex_unlock(core::ptr::addr_of_mut!((*tunables).attr_set.update_lock));
    }
}

/// Upstream `cpufreq_this_cpu_can_update` call wrapper — the cross-module
/// composition through the cpufreq unit.
///
/// # Safety
///
/// Valid policy storage.
#[inline(always)]
unsafe fn this_cpu_can_update(policy: *mut bindings::cpufreq_policy) -> bool {
    // SAFETY: upstream contract.
    unsafe { super::build_utility_cpufreq::cpufreq_this_cpu_can_update(policy) }
}

/// Upstream `sugov_should_update_freq` — see module header for the memory
/// barrier pairing analysis.
///
/// # Safety
///
/// Valid sg_policy storage, rq lock serialization per upstream.
#[inline(never)]
#[export_name = "sugov_should_update_freq"]
unsafe extern "C" fn sugov_should_update_freq_impl(sg_policy: *mut SugovPolicy, time: u64) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
        if !this_cpu_can_update(policy) {
            return false;
        }

        if core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).limits_changed)) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).limits_changed), false);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).need_freq_update), true);

            // The limits_changed update must occur before the policy-limit
            // reads in cpufreq_driver_resolve_freq — the smp_mb pairs with
            // the smp_wmb in sugov_limits().
            abi::smp_mb();

            return true;
        } else if core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).need_freq_update)) {
            return true;
        }

        let delta_ns = time.wrapping_sub(core::ptr::read_volatile(core::ptr::addr_of!(
            (*sg_policy).last_freq_update_time
        ))) as i64;

        delta_ns >= core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).freq_update_delay_ns))
    }
}

/// Upstream `sugov_update_next_freq`.
///
/// # Safety
///
/// Valid sg_policy storage.
unsafe fn sugov_update_next_freq(sg_policy: *mut SugovPolicy, time: u64, next_freq: c_uint) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).need_freq_update)) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).need_freq_update), false);
            if core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).next_freq)) == next_freq
                && !cpufreq_driver_test_flags(CPUFREQ_NEED_UPDATE_LIMITS)
            {
                return false;
            }
        } else if core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).next_freq)) == next_freq
        {
            return false;
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).next_freq), next_freq);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).last_freq_update_time), time);

        true
    }
}

/// Upstream `sugov_deferred_update`.
///
/// # Safety
///
/// Valid sg_policy storage; update_lock held by caller where upstream holds.
unsafe fn sugov_deferred_update(sg_policy: *mut SugovPolicy) {
    // SAFETY: upstream contract.
    unsafe {
        if !core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).work_in_progress)) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).work_in_progress), true);
            irq_work_queue(core::ptr::addr_of_mut!((*sg_policy).irq_work));
        }
    }
}

/// Upstream `get_capacity_ref_freq` — the zero-ref composition of this
/// configuration (arch_scale_freq_ref is the zero inline).
///
/// # Safety
///
/// Valid policy storage.
unsafe fn get_capacity_ref_freq(policy: *mut bindings::cpufreq_policy) -> c_ulong {
    // SAFETY: upstream contract.
    unsafe {
        // arch_scale_freq_ref() == 0 always in this configuration.
        if arch_scale_freq_invariant() {
            return pol_u32(policy, CPOL_CPUINFO_MAX_FREQ) as c_ulong;
        }
        let cur = pol_u32(policy, CPOL_CUR) as c_ulong;
        cur + (cur >> 2)
    }
}

/// Upstream `map_util_freq` — freq * util / cap with exact integer division.
#[inline(always)]
fn map_util_freq(util: c_ulong, freq: c_ulong, cap: c_ulong) -> c_ulong {
    freq.wrapping_mul(util) / cap
}

/// Upstream `map_util_perf` — util + util/4 headroom.
#[inline(always)]
fn map_util_perf(util: c_ulong) -> c_ulong {
    util + (util >> 2)
}

/// Upstream `get_next_freq`.
///
/// # Safety
///
/// Valid sg_policy storage.
unsafe fn get_next_freq(sg_policy: *mut SugovPolicy, util: c_ulong, max: c_ulong) -> c_uint {
    // SAFETY: upstream contract.
    unsafe {
        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
        let mut freq = get_capacity_ref_freq(policy);
        freq = map_util_freq(util, freq, max);

        if freq as c_uint == core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).cached_raw_freq))
            && !core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).need_freq_update))
        {
            return core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).next_freq));
        }

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_policy).cached_raw_freq),
            freq as c_uint,
        );
        cpufreq_driver_resolve_freq(policy, freq as c_uint)
    }
}

/// Upstream `sugov_effective_cpu_perf` — the exported non-static governor
/// arithmetic entry.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sugov_effective_cpu_perf"]
pub(crate) unsafe extern "C" fn sugov_effective_cpu_perf_impl(
    _cpu: c_int,
    actual: c_ulong,
    min: c_ulong,
    max: c_ulong,
) -> c_ulong {
    // Add dvfs headroom to actual utilization.
    let actual = map_util_perf(actual);
    // We don't need to target max performance.
    let max = if actual < max { actual } else { max };
    // Ensure at least minimum performance.
    if min > max {
        min
    } else {
        max
    }
}

/// Upstream `sugov_get_util` — scx/uclamp-inactive composition.
///
/// # Safety
///
/// Valid sg_cpu storage.
#[inline(never)]
#[export_name = "sugov_get_util"]
unsafe extern "C" fn sugov_get_util_impl(sg_cpu: *mut SugovCpu, boost: c_ulong) {
    // SAFETY: upstream contract.  scx_cpuperf_target() is the constant zero
    // and scx_switched_all() constant false in this configuration, so util
    // starts at zero before the cfs boost add.
    unsafe {
        let cpu = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).cpu)) as c_int;
        let mut util: c_ulong = 0;
        util = util.wrapping_add(cpu_util_cfs_boost(cpu));
        let mut min: c_ulong = 0;
        let mut max: c_ulong = 0;
        util = effective_cpu_util(cpu, util, &mut min, &mut max);
        if boost > util {
            util = boost;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).bw_min), min);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).bw_max), max);
        let eff = sugov_effective_cpu_perf_impl(cpu, util, min, max);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).util), eff);
    }
}

/// Upstream `sugov_iowait_reset`.
///
/// # Safety
///
/// Valid sg_cpu storage.
unsafe fn sugov_iowait_reset(sg_cpu: *mut SugovCpu, time: u64, set_iowait_boost: bool) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        let delta_ns = time.wrapping_sub(core::ptr::read_volatile(core::ptr::addr_of!(
            (*sg_cpu).last_update
        ))) as i64;

        if delta_ns <= abi::TICK_NSEC as i64 {
            return false;
        }

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_cpu).iowait_boost),
            if set_iowait_boost { IOWAIT_BOOST_MIN } else { 0 },
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_cpu).iowait_boost_pending),
            set_iowait_boost,
        );

        true
    }
}

/// Upstream `sugov_iowait_boost` — the exact doubling state machine.
///
/// # Safety
///
/// Valid sg_cpu storage.
#[inline(never)]
#[export_name = "sugov_iowait_boost"]
unsafe extern "C" fn sugov_iowait_boost_impl(sg_cpu: *mut SugovCpu, time: u64, flags: c_uint) {
    // SAFETY: upstream contract.
    unsafe {
        let set_iowait_boost = flags & (abi::SCHED_CPUFREQ_IOWAIT as c_uint) != 0;

        if core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).iowait_boost)) != 0
            && sugov_iowait_reset(sg_cpu, time, set_iowait_boost)
        {
            return;
        }

        if !set_iowait_boost {
            return;
        }

        if core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).iowait_boost_pending)) {
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).iowait_boost_pending), true);

        let boost = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).iowait_boost));
        if boost != 0 {
            let doubled = boost << 1;
            let capped = if doubled < abi::SCHED_CAPACITY_SCALE as c_uint {
                doubled
            } else {
                abi::SCHED_CAPACITY_SCALE as c_uint
            };
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).iowait_boost), capped);
            return;
        }

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_cpu).iowait_boost),
            IOWAIT_BOOST_MIN,
        );
    }
}

/// Upstream `sugov_iowait_apply` — the exact decay composition.
///
/// # Safety
///
/// Valid sg_cpu storage.
unsafe fn sugov_iowait_apply(sg_cpu: *mut SugovCpu, time: u64, max_cap: c_ulong) -> c_ulong {
    // SAFETY: upstream contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).iowait_boost)) == 0 {
            return 0;
        }

        if sugov_iowait_reset(sg_cpu, time, false) {
            return 0;
        }

        if !core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).iowait_boost_pending)) {
            // No boost pending; reduce the boost value.
            let cur = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).iowait_boost));
            let reduced = cur >> 1;
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).iowait_boost), reduced);
            if reduced < IOWAIT_BOOST_MIN {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).iowait_boost), 0);
                return 0;
            }
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).iowait_boost_pending), false);

        // Convert iowait_boost into the capacity scale for comparison.
        (core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).iowait_boost)) as c_ulong * max_cap)
            >> SCHED_CAPACITY_SHIFT
    }
}

/// Upstream `sugov_hold_freq` — constant false in this !NO_HZ_COMMON config.
#[inline(always)]
fn sugov_hold_freq(_sg_cpu: *mut SugovCpu) -> bool {
    false
}

/// Upstream `ignore_dl_rate_limit`.
///
/// # Safety
///
/// Valid sg_cpu storage.
unsafe fn ignore_dl_rate_limit(sg_cpu: *mut SugovCpu) {
    // SAFETY: upstream contract.
    unsafe {
        let cpu = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).cpu)) as c_int;
        let rq = abi::cpu_rq(cpu);
        let bw = cpu_bw_dl(rq);
        if bw > core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).bw_min)) {
            let sg_policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).sg_policy));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).need_freq_update), true);
        }
    }
}

/// Upstream `sugov_update_single_common`.
///
/// # Safety
///
/// Valid sg_cpu storage.
#[inline(never)]
#[export_name = "sugov_update_single_common"]
unsafe extern "C" fn sugov_update_single_common_impl(
    sg_cpu: *mut SugovCpu,
    time: u64,
    max_cap: c_ulong,
    flags: c_uint,
) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        sugov_iowait_boost_impl(sg_cpu, time, flags);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).last_update), time);

        ignore_dl_rate_limit(sg_cpu);

        let sg_policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).sg_policy));
        if !sugov_should_update_freq_impl(sg_policy, time) {
            return false;
        }

        let boost = sugov_iowait_apply(sg_cpu, time, max_cap);
        sugov_get_util_impl(sg_cpu, boost);

        true
    }
}

/// Upstream `sugov_update_single_freq`.
///
/// # Safety
///
/// Upstream update-util hook ABI.
#[inline(never)]
#[export_name = "sugov_update_single_freq"]
unsafe extern "C" fn sugov_update_single_freq_impl(
    hook: *mut bindings::update_util_data,
    time: u64,
    flags: c_uint,
) {
    // SAFETY: upstream contract; update_util is the first member of sugov_cpu
    // so the container_of is the identity.
    unsafe {
        let sg_cpu = hook as *mut SugovCpu;
        let sg_policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).sg_policy));
        let cached_freq = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).cached_raw_freq));

        let cpu = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).cpu)) as c_int;
        let max_cap = arch_scale_cpu_capacity(cpu);

        if !sugov_update_single_common_impl(sg_cpu, time, max_cap, flags) {
            return;
        }

        let util = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).util));
        let mut next_f = get_next_freq(sg_policy, util, max_cap);

        if sugov_hold_freq(sg_cpu)
            && next_f < core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).next_freq))
            && !core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).need_freq_update))
        {
            next_f = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).next_freq));
            // Restore cached freq as next_freq has changed.
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sg_policy).cached_raw_freq),
                cached_freq,
            );
        }

        if !sugov_update_next_freq(sg_policy, time, next_f) {
            return;
        }

        // rq->lock serialization means no lock is needed in the fast case.
        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
        if pol_bool(policy, CPOL_FAST_SWITCH_ENABLED) {
            cpufreq_driver_fast_switch(policy, next_f);
        } else {
            _raw_spin_lock(core::ptr::addr_of_mut!((*sg_policy).update_lock));
            sugov_deferred_update(sg_policy);
            _raw_spin_unlock(core::ptr::addr_of_mut!((*sg_policy).update_lock));
        }
    }
}

/// Upstream `sugov_update_single_perf`.
///
/// # Safety
///
/// Upstream update-util hook ABI.
#[inline(never)]
#[export_name = "sugov_update_single_perf"]
unsafe extern "C" fn sugov_update_single_perf_impl(
    hook: *mut bindings::update_util_data,
    time: u64,
    flags: c_uint,
) {
    // SAFETY: upstream contract.
    unsafe {
        let sg_cpu = hook as *mut SugovCpu;
        let sg_policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).sg_policy));
        let prev_util = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).util));

        if !arch_scale_freq_invariant() {
            sugov_update_single_freq_impl(hook, time, flags);
            return;
        }

        let cpu = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).cpu)) as c_int;
        let max_cap = arch_scale_cpu_capacity(cpu);

        if !sugov_update_single_common_impl(sg_cpu, time, max_cap, flags) {
            return;
        }

        if sugov_hold_freq(sg_cpu)
            && core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).util)) < prev_util
        {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).util), prev_util);
        }

        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
        let bw_min = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).bw_min));
        let util = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).util));
        let bw_max = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).bw_max));
        cpufreq_driver_adjust_perf(policy, bw_min, util, bw_max, max_cap);

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).need_freq_update), false);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).last_freq_update_time), time);
    }
}

/// Upstream `sugov_next_freq_shared`.
///
/// # Safety
///
/// Valid sg_cpu storage.
unsafe fn sugov_next_freq_shared(sg_cpu: *mut SugovCpu, time: u64) -> c_uint {
    // SAFETY: upstream contract.
    unsafe {
        let sg_policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).sg_policy));
        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
        let mut util: c_ulong = 0;

        let cpu = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).cpu)) as c_int;
        let max_cap = arch_scale_cpu_capacity(cpu);

        // for_each_cpu(j, policy->cpus) — single-word iteration.
        let cpus = pol_cpus_word(policy);
        let ncpus = abi::nr_cpu_ids_read();
        let mut j = 0usize;
        while j < ncpus {
            if (cpus >> j) & 1 != 0 {
                let j_sg_cpu = per_cpu_sugov(j as c_int);
                let boost = sugov_iowait_apply(j_sg_cpu, time, max_cap);
                sugov_get_util_impl(j_sg_cpu, boost);
                let ju = core::ptr::read_volatile(core::ptr::addr_of!((*j_sg_cpu).util));
                if ju > util {
                    util = ju;
                }
            }
            j += 1;
        }

        get_next_freq(sg_policy, util, max_cap)
    }
}

/// Upstream `sugov_update_shared`.
///
/// # Safety
///
/// Upstream update-util hook ABI.
#[inline(never)]
#[export_name = "sugov_update_shared"]
unsafe extern "C" fn sugov_update_shared_impl(
    hook: *mut bindings::update_util_data,
    time: u64,
    flags: c_uint,
) {
    // SAFETY: upstream contract.
    unsafe {
        let sg_cpu = hook as *mut SugovCpu;
        let sg_policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_cpu).sg_policy));

        _raw_spin_lock(core::ptr::addr_of_mut!((*sg_policy).update_lock));

        sugov_iowait_boost_impl(sg_cpu, time, flags);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).last_update), time);

        ignore_dl_rate_limit(sg_cpu);

        if sugov_should_update_freq_impl(sg_policy, time) {
            let next_f = sugov_next_freq_shared(sg_cpu, time);

            if sugov_update_next_freq(sg_policy, time, next_f) {
                let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
                if pol_bool(policy, CPOL_FAST_SWITCH_ENABLED) {
                    cpufreq_driver_fast_switch(policy, next_f);
                } else {
                    sugov_deferred_update(sg_policy);
                }
            }
        }
        _raw_spin_unlock(core::ptr::addr_of_mut!((*sg_policy).update_lock));
    }
}

/// Upstream `sugov_work` — see module header for the locking protocol.
///
/// # Safety
///
/// Upstream kthread work callback ABI.
#[inline(never)]
#[export_name = "sugov_work"]
unsafe extern "C" fn sugov_work_impl(work: *mut bindings::kthread_work) {
    // SAFETY: upstream contract.  container_of(work, sugov_policy, work):
    // compute from the mirror offset.
    unsafe {
        let off = core::mem::offset_of!(SugovPolicy, work);
        let sg_policy = (work as *mut u8).sub(off) as *mut SugovPolicy;

        let flags = _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*sg_policy).update_lock));
        let freq = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).next_freq));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_policy).work_in_progress),
            false,
        );
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*sg_policy).update_lock), flags);

        mutex_lock(core::ptr::addr_of_mut!((*sg_policy).work_lock));
        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
        __cpufreq_driver_target(policy, freq, CPUFREQ_RELATION_L);
        mutex_unlock(core::ptr::addr_of_mut!((*sg_policy).work_lock));
    }
}

/// Upstream `sugov_irq_work`.
///
/// # Safety
///
/// Upstream irq work callback ABI.
#[inline(never)]
#[export_name = "sugov_irq_work"]
unsafe extern "C" fn sugov_irq_work_impl(irq_work: *mut bindings::irq_work) {
    // SAFETY: upstream contract.
    unsafe {
        let off = core::mem::offset_of!(SugovPolicy, irq_work);
        let sg_policy = (irq_work as *mut u8).sub(off) as *mut SugovPolicy;
        kthread_queue_work(
            core::ptr::addr_of_mut!((*sg_policy).worker),
            core::ptr::addr_of_mut!((*sg_policy).work),
        );
    }
}

/* ------------------------------------------------------------------------ *
 * sysfs interface (CONFIG_SYSFS-unset composition: sysfs_emit returns zero).
 * ------------------------------------------------------------------------ */

/// Upstream `global_tunables` static.
#[export_name = "global_tunables"]
static mut GLOBAL_TUNABLES: *mut SugovTunables = core::ptr::null_mut();

/// Upstream `DEFINE_MUTEX(global_tunables_lock)` — zero-initialized mutex.
/// Layout probe-verified 24 bytes: atomic_long owner + wait_lock + wait_list.
#[repr(C)]
struct MutexMirror {
    owner: i64,
    wait_lock: u32,
    osq: u32,
    first_waiter: *mut c_void,
}

unsafe impl Sync for MutexMirror {}

const _: () = assert!(core::mem::size_of::<MutexMirror>() == 24);
const _: () = assert!(core::mem::size_of::<bindings::mutex>() == 24);
const _: () = assert!(core::mem::offset_of!(MutexMirror, wait_lock) == 8);
const _: () = assert!(core::mem::offset_of!(MutexMirror, first_waiter) == 16);

/// # Safety
///
/// Valid mutex storage not concurrently accessed.
#[inline(always)]
unsafe fn mutex_init_inline(lock: *mut bindings::mutex) {
    // SAFETY: initialization ownership is the caller contract.  mutex_init
    // in the active non-debug composition is owner 0, wait_lock 0, osq 0,
    // first_waiter NULL — the probed 24-byte zero initialization.
    unsafe {
        core::ptr::write_bytes(lock as *mut u8, 0, 24);
    }
    // (inner unsafe retained: write_bytes is an unsafe intrinsic)
}

#[export_name = "global_tunables_lock"]
static mut GLOBAL_TUNABLES_LOCK: MutexMirror = MutexMirror {
    owner: 0,
    wait_lock: 0,
    osq: 0,
    first_waiter: core::ptr::null_mut(),
};

/// Upstream `to_sugov_tunables` — attr_set is the first member, so the
/// container_of is the identity.
#[inline(always)]
fn to_sugov_tunables(attr_set: *mut GovAttrSet) -> *mut SugovTunables {
    attr_set as *mut SugovTunables
}

/// Upstream `rate_limit_us_show` — sysfs_emit returns zero in this
/// !CONFIG_SYSFS configuration.
///
/// # Safety
///
/// Upstream show callback ABI.
#[inline(never)]
#[export_name = "rate_limit_us_show"]
unsafe extern "C" fn rate_limit_us_show_impl(
    attr_set: *mut GovAttrSet,
    buf: *mut core::ffi::c_char,
) -> c_long {
    // sysfs_emit() is the zero-returning inline with SYSFS unset.
    let _tunables = to_sugov_tunables(attr_set);
    let _ = buf;
    0
}

/// Upstream `rate_limit_us_store`.
///
/// # Safety
///
/// Upstream store callback ABI.
#[inline(never)]
#[export_name = "rate_limit_us_store"]
unsafe extern "C" fn rate_limit_us_store_impl(
    attr_set: *mut GovAttrSet,
    buf: *const core::ffi::c_char,
    count: usize,
) -> c_long {
    // SAFETY: upstream contract.
    unsafe {
        let tunables = to_sugov_tunables(attr_set);
        let mut rate_limit_us: c_uint = 0;

        if kstrtouint(buf as *const u8, 10, &mut rate_limit_us) != 0 {
            return -(abi::EINVAL as c_long);
        }

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*tunables).rate_limit_us),
            rate_limit_us,
        );

        // list_for_each_entry(sg_policy, &attr_set->policy_list, tunables_hook)
        let head = core::ptr::addr_of_mut!((*attr_set).policy_list);
        let hook_off = core::mem::offset_of!(SugovPolicy, tunables_hook);
        let mut node = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        while node != head {
            let sg_policy = (node as *mut u8).sub(hook_off) as *mut SugovPolicy;
            sugov_update_rate_limit_us(sg_policy);
            node = core::ptr::read_volatile(core::ptr::addr_of!((*node).next));
        }

        count as c_long
    }
}

/* sysfs attribute data structures.  Bindgen types carry unions that static
 * initialization cannot express in Rust, so exact-layout mirrors are used;
 * the extern consumers (kobject core, cpufreq core) only read memory at the
 * probe-verified offsets below, making the composition byte-equivalent. */

/// `struct attribute` — 16 bytes: name@0, mode@8 (umode_t u16).
#[repr(C)]
struct AttributeMirror {
    name: *const core::ffi::c_char,
    mode: u16,
    _pad: [u8; 6],
}

/// `struct governor_attr` — 32 bytes: attr@0, show@16, store@24.
#[repr(C)]
struct GovernorAttrMirror {
    attr: AttributeMirror,
    show: *const c_void,
    store: *const c_void,
}

/// `struct attribute_group` — 48 bytes: name@0, is_visible@8,
/// is_bin_visible@16, bin_size@24, attrs@32, bin_attrs@40.
#[repr(C)]
struct AttributeGroupMirror {
    name: *const core::ffi::c_char,
    is_visible: *const c_void,
    is_bin_visible: *const c_void,
    bin_size: *const c_void,
    attrs: *const *const AttributeMirror,
    bin_attrs: *const c_void,
}

/// `struct kobj_type` — 48 bytes: release@0, sysfs_ops@8, default_groups@16.
#[repr(C)]
struct KobjTypeMirror {
    release: *const c_void,
    sysfs_ops: *const c_void,
    default_groups: *const *const AttributeGroupMirror,
    child_ns_type: *const c_void,
    namespace: *const c_void,
    get_ownership: *const c_void,
}

/// `struct cpufreq_governor` — 104 bytes: name@0, init@16, exit@24,
/// start@32, stop@40, limits@48, owner@88, flags@96.
#[repr(C)]
struct CpufreqGovernorMirror {
    name: *const core::ffi::c_char,
    _pad0: u64,
    init: *const c_void,
    exit: *const c_void,
    start: *const c_void,
    stop: *const c_void,
    limits: *const c_void,
    _pad1: [u64; 4],
    owner: *const c_void,
    flags: c_uint,
    _pad2: c_uint,
}

const _: () = assert!(core::mem::size_of::<AttributeMirror>() == 16);
const _: () = assert!(core::mem::size_of::<GovernorAttrMirror>() == 32);
const _: () = assert!(core::mem::size_of::<AttributeGroupMirror>() == 48);
const _: () = assert!(core::mem::size_of::<KobjTypeMirror>() == 48);
const _: () = assert!(core::mem::size_of::<CpufreqGovernorMirror>() == 104);
const _: () = assert!(core::mem::offset_of!(CpufreqGovernorMirror, init) == 16);
const _: () = assert!(core::mem::offset_of!(CpufreqGovernorMirror, limits) == 48);
const _: () = assert!(core::mem::offset_of!(CpufreqGovernorMirror, owner) == 88);
const _: () = assert!(core::mem::offset_of!(CpufreqGovernorMirror, flags) == 96);
const _: () = assert!(core::mem::offset_of!(AttributeGroupMirror, attrs) == 32);

unsafe impl Sync for AttributeMirror {}
unsafe impl Sync for GovernorAttrMirror {}
unsafe impl Sync for AttributeGroupMirror {}
unsafe impl Sync for KobjTypeMirror {}
unsafe impl Sync for CpufreqGovernorMirror {}

/// Upstream `static struct governor_attr rate_limit_us = __ATTR_RW(...)`.
#[link_section = ".data"]
#[export_name = "rate_limit_us"]
static RATE_LIMIT_US_ATTR: GovernorAttrMirror = GovernorAttrMirror {
    attr: AttributeMirror {
        name: b"rate_limit_us\0".as_ptr() as *const core::ffi::c_char,
        mode: 0o644,
        _pad: [0; 6],
    },
    show: rate_limit_us_show_impl as *const c_void,
    store: rate_limit_us_store_impl as *const c_void,
};

/// Sync cell for pointer-bearing static arrays.
struct SyncCell<T>(T);
unsafe impl<T> Sync for SyncCell<T> {}

/// Upstream `sugov_attrs[]` — the null-terminated attribute pointer array.
#[link_section = ".data"]
#[export_name = "sugov_attrs"]
static SUGOV_ATTRS: SyncCell<[*const AttributeMirror; 2]> = SyncCell([
    core::ptr::addr_of!(RATE_LIMIT_US_ATTR.attr),
    core::ptr::null(),
]);

/// Upstream `ATTRIBUTE_GROUPS(sugov)` — the group record.
#[link_section = ".rodata"]
#[export_name = "sugov_group"]
static SUGOV_GROUP: AttributeGroupMirror = AttributeGroupMirror {
    name: core::ptr::null(),
    is_visible: core::ptr::null(),
    is_bin_visible: core::ptr::null(),
    bin_size: core::ptr::null(),
    attrs: core::ptr::addr_of!(SUGOV_ATTRS.0) as *const *const AttributeMirror,
    bin_attrs: core::ptr::null(),
};

#[link_section = ".rodata"]
#[export_name = "sugov_groups"]
static SUGOV_GROUPS: SyncCell<[*const AttributeGroupMirror; 2]> = SyncCell([
    core::ptr::addr_of!(SUGOV_GROUP),
    core::ptr::null(),
]);

/// Upstream `sugov_tunables_free` — kobject release callback.
///
/// # Safety
///
/// Upstream release callback ABI.
#[inline(never)]
#[export_name = "sugov_tunables_free"]
unsafe extern "C" fn sugov_tunables_free_impl(kobj: *mut bindings::kobject) {
    // SAFETY: upstream contract.  to_gov_attr_set(kobj) — kobj is the first
    // member of gov_attr_set.
    unsafe {
        let attr_set = kobj as *mut GovAttrSet;
        kfree(to_sugov_tunables(attr_set) as *const c_void);
    }
}

/// Upstream `sugov_tunables_ktype` — const kobj_type in rodata.
#[link_section = ".rodata"]
#[export_name = "sugov_tunables_ktype"]
static SUGOV_TUNABLES_KTYPE: KobjTypeMirror = KobjTypeMirror {
    release: sugov_tunables_free_impl as *const c_void,
    sysfs_ops: core::ptr::addr_of!(governor_sysfs_ops) as *const c_void,
    default_groups: core::ptr::addr_of!(SUGOV_GROUPS.0) as *const *const AttributeGroupMirror,
    child_ns_type: core::ptr::null(),
    namespace: core::ptr::null(),
    get_ownership: core::ptr::null(),
};

/* ------------------------------------------------------------------------ *
 * cpufreq governor interface.
 * ------------------------------------------------------------------------ */

/// Upstream `sugov_policy_alloc`.
///
/// # Safety
///
/// Valid policy storage.
unsafe fn sugov_policy_alloc(policy: *mut bindings::cpufreq_policy) -> *mut SugovPolicy {
    // SAFETY: upstream contract.
    unsafe {
        let sg_policy = __kmalloc_noprof(core::mem::size_of::<SugovPolicy>(), GFP_KERNEL) as *mut SugovPolicy;
        if !sg_policy.is_null() {
            core::ptr::write_bytes(sg_policy as *mut u8, 0, core::mem::size_of::<SugovPolicy>());
        }
        if sg_policy.is_null() {
            return core::ptr::null_mut();
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).policy), policy);
        // raw_spin_lock_init — zero the 4-byte raw lock word exactly as the
        // active non-debug configuration does.
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_policy).update_lock).cast::<u32>(),
            0,
        );
        sg_policy
    }
}

/// Upstream `sugov_policy_free`.
///
/// # Safety
///
/// Owned allocation.
unsafe fn sugov_policy_free(sg_policy: *mut SugovPolicy) {
    // SAFETY: upstream contract.
    unsafe { kfree(sg_policy as *const c_void) };
}

/// Upstream `struct sched_attr` initializer composition — the uapi layout is
/// fixed: size@0, policy@4, flags@8, nice@16, priority@20, runtime@24,
/// deadline@32, period@40 (uapi sched_util fields trail at 48/52).
#[repr(C)]
struct SchedAttrMirror {
    size: u32,
    sched_policy: u32,
    sched_flags: u64,
    sched_nice: i32,
    sched_priority: u32,
    sched_runtime: u64,
    sched_deadline: u64,
    sched_period: u64,
    sched_util_min: u32,
    sched_util_max: u32,
}

const _: () = assert!(core::mem::size_of::<SchedAttrMirror>() == 56);

/// Upstream `sugov_kthread_create`.
///
/// # Safety
///
/// Valid sg_policy storage.
unsafe fn sugov_kthread_create(sg_policy: *mut SugovPolicy) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let attr = SchedAttrMirror {
            size: core::mem::size_of::<SchedAttrMirror>() as u32,
            sched_policy: SCHED_DEADLINE,
            sched_flags: SCHED_FLAG_SUGOV,
            sched_nice: 0,
            sched_priority: 0,
            // Fake (unused) bandwidth; workaround to "fix" priority
            // inheritance.
            sched_runtime: NSEC_PER_MSEC,
            sched_deadline: 10 * NSEC_PER_MSEC,
            sched_period: 10 * NSEC_PER_MSEC,
            sched_util_min: 0,
            sched_util_max: 0,
        };
        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));

        // kthread only required for slow path.
        if pol_bool(policy, CPOL_FAST_SWITCH_ENABLED) {
            return 0;
        }

        // kthread_init_work(&sg_policy->work, sugov_work) — zero the work
        // node word and store the function pointer, exactly upstream's
        // active non-debug composition.
        let work = core::ptr::addr_of_mut!((*sg_policy).work) as *mut c_void;
        core::ptr::write_bytes(work as *mut u8, 0, core::mem::size_of::<bindings::kthread_work>());
        core::ptr::write_volatile(
            (work as *mut u8).add(16).cast::<*const c_void>(),
            sugov_work_impl as *const c_void,
        );

        // kthread_init_worker(&sg_policy->worker)
        __kthread_init_worker(
            core::ptr::addr_of_mut!((*sg_policy).worker),
            b"kthread_worker\0".as_ptr(),
        );

        // cpumask_first(related_cpus) — first set bit of the single word.
        let related = pol_related_cpus_word(policy);
        let first_cpu = related.trailing_zeros() as c_int;

        let thread = kthread_create_on_node(
            Some(kthread_worker_fn),
            core::ptr::addr_of_mut!((*sg_policy).worker) as *mut c_void,
            NUMA_NO_NODE,
            b"sugov:%d\0".as_ptr(),
            first_cpu,
        );

        // IS_ERR composition — error pointers are the top 4K of address space.
        if (thread as usize) >= (usize::MAX - 4095) {
            _printk(
                b"failed to create sugov thread: %pe\n\0".as_ptr(),
                thread,
            );
            return (thread as isize) as c_int;
        }

        let ret = sched_setattr_nocheck(thread, core::ptr::addr_of!(attr) as *const c_void);
        if ret != 0 {
            kthread_stop(thread);
            _printk(b"%s: failed to set SCHED_DEADLINE\n\0".as_ptr(),
                    b"sugov_kthread_create\0".as_ptr());
            return ret;
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).thread), thread);
        if pol_bool(policy, CPOL_DVFS_POSSIBLE) {
            set_cpus_allowed_ptr(
                thread,
                (policy as *const u8).add(CPOL_RELATED_CPUS).cast(),
            );
        } else {
            kthread_bind_mask(
                thread,
                (policy as *const u8).add(CPOL_RELATED_CPUS).cast(),
            );
        }

        // init_irq_work(&sg_policy->irq_work, sugov_irq_work) — zero the
        // node word and store the function pointer; irq_work layout is
        // probe-verified 32 bytes with func trailing.
        let iw = core::ptr::addr_of_mut!((*sg_policy).irq_work) as *mut c_void;
        core::ptr::write_bytes(iw as *mut u8, 0, core::mem::size_of::<bindings::irq_work>());
        core::ptr::write_volatile(
            (iw as *mut u8).add(16).cast::<*const c_void>(),
            sugov_irq_work_impl as *const c_void,
        );

        mutex_init_inline(core::ptr::addr_of_mut!((*sg_policy).work_lock));

        wake_up_process(thread);

        0
    }
}

/// Upstream `sugov_kthread_stop`.
///
/// # Safety
///
/// Valid sg_policy storage.
unsafe fn sugov_kthread_stop(sg_policy: *mut SugovPolicy) {
    // SAFETY: upstream contract.
    unsafe {
        let policy = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).policy));
        if pol_bool(policy, CPOL_FAST_SWITCH_ENABLED) {
            return;
        }
        kthread_flush_worker(core::ptr::addr_of_mut!((*sg_policy).worker));
        kthread_stop(core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).thread)));
        // mutex_destroy is an empty inline in the active non-debug config.
    }
}

/// Upstream `sugov_tunables_alloc`.
///
/// # Safety
///
/// Valid sg_policy storage.
unsafe fn sugov_tunables_alloc(sg_policy: *mut SugovPolicy) -> *mut SugovTunables {
    // SAFETY: upstream contract.
    unsafe {
        let tunables =
            __kmalloc_noprof(core::mem::size_of::<SugovTunables>(), GFP_KERNEL) as *mut SugovTunables;
        if !tunables.is_null() {
            core::ptr::write_bytes(tunables as *mut u8, 0, core::mem::size_of::<SugovTunables>());
            gov_attr_set_init(
                core::ptr::addr_of_mut!((*tunables).attr_set),
                core::ptr::addr_of_mut!((*sg_policy).tunables_hook),
            );
            if !have_governor_per_policy() {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!(GLOBAL_TUNABLES),
                    tunables,
                );
            }
        }
        tunables
    }
}

/// Upstream `sugov_clear_global_tunables`.
unsafe fn sugov_clear_global_tunables() {
    // SAFETY: single-threaded governor initialization context.
    unsafe {
        if !have_governor_per_policy() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(GLOBAL_TUNABLES),
                core::ptr::null_mut(),
            );
        }
    }
}

/// Upstream `sugov_init` — governor lifecycle initialization.  The upstream
/// goto-chain error composition is expressed with immediate-return branches;
/// every failure path performs exactly upstream's teardown in upstream order.
///
/// # Safety
///
/// Upstream governor callback ABI.
#[inline(never)]
#[export_name = "sugov_init"]
unsafe extern "C" fn sugov_init_impl(policy: *mut bindings::cpufreq_policy) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        // State should be equivalent to EXIT.
        if !pol_ptr(policy, CPOL_GOVERNOR_DATA).is_null() {
            return -(abi::EBUSY as c_int);
        }

        cpufreq_enable_fast_switch(policy);

        let sg_policy = sugov_policy_alloc(policy);
        if sg_policy.is_null() {
            let err = -(abi::ENOMEM as c_int);
            cpufreq_disable_fast_switch(policy);
            _printk(b"initialization failed (error %d)\n\0".as_ptr(), err);
            return err;
        }

        let ret = sugov_kthread_create(sg_policy);
        if ret != 0 {
            sugov_policy_free(sg_policy);
            cpufreq_disable_fast_switch(policy);
            _printk(b"initialization failed (error %d)\n\0".as_ptr(), ret);
            return ret;
        }

        mutex_lock(core::ptr::addr_of_mut!(GLOBAL_TUNABLES_LOCK) as *mut bindings::mutex);

        /// Inner teardown shared by the post-mutex failure paths —
        /// stop_kthread / free_sg_policy / disable_fast_switch ordering is
        /// exactly upstream's goto-chain composition.
        macro_rules! fail_after_mutex {
            ($err:expr) => {{
                let err = $err;
                mutex_unlock(core::ptr::addr_of_mut!(GLOBAL_TUNABLES_LOCK) as *mut bindings::mutex);
                sugov_kthread_stop(sg_policy);
                sugov_policy_free(sg_policy);
                cpufreq_disable_fast_switch(policy);
                _printk(b"initialization failed (error %d)\n\0".as_ptr(), err);
                return err;
            }};
        }

        let global = core::ptr::read_volatile(core::ptr::addr_of!(GLOBAL_TUNABLES));
        if !global.is_null() {
            // WARN_ON(have_governor_per_policy()) — CONFIG_BUG-unset
            // composition drops the warning emission; the error path remains.
            if have_governor_per_policy() {
                fail_after_mutex!(-(abi::EINVAL as c_int));
            }
            pol_ptr_write(policy, CPOL_GOVERNOR_DATA, sg_policy as *mut c_void);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sg_policy).tunables),
                global,
            );

            gov_attr_set_get(
                core::ptr::addr_of_mut!((*global).attr_set),
                core::ptr::addr_of_mut!((*sg_policy).tunables_hook),
            );
        } else {
            let tunables = sugov_tunables_alloc(sg_policy);
            if tunables.is_null() {
                fail_after_mutex!(-(abi::ENOMEM as c_int));
            }

            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*tunables).rate_limit_us),
                cpufreq_policy_transition_delay_us(policy),
            );

            pol_ptr_write(policy, CPOL_GOVERNOR_DATA, sg_policy as *mut c_void);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sg_policy).tunables),
                tunables,
            );

            let ret = kobject_init_and_add(
                core::ptr::addr_of_mut!((*tunables).attr_set.kobj),
                core::ptr::addr_of!(SUGOV_TUNABLES_KTYPE) as *mut bindings::kobj_type,
                get_governor_parent_kobj(policy),
                b"%s\0".as_ptr(),
                core::ptr::addr_of!(SCHEDUTIL_GOV.name),
            );
            if ret != 0 {
                // Upstream `fail:` — kobject_put, governor_data NULL,
                // clear-global, then the shared stop_kthread chain.
                kobject_put(core::ptr::addr_of_mut!((*tunables).attr_set.kobj));
                pol_ptr_write(policy, CPOL_GOVERNOR_DATA, core::ptr::null_mut());
                sugov_clear_global_tunables();
                fail_after_mutex!(ret);
            }
        }

        // em_rebuild_sched_domains() is the empty inline with ENERGY_MODEL
        // unset.
        mutex_unlock(core::ptr::addr_of_mut!(GLOBAL_TUNABLES_LOCK) as *mut bindings::mutex);
        0
    }
}

/// Upstream `sugov_exit`.
///
/// # Safety
///
/// Upstream governor callback ABI.
#[inline(never)]
#[export_name = "sugov_exit"]
unsafe extern "C" fn sugov_exit_impl(policy: *mut bindings::cpufreq_policy) {
    // SAFETY: upstream contract.
    unsafe {
        let sg_policy = pol_ptr(policy, CPOL_GOVERNOR_DATA) as *mut SugovPolicy;
        let tunables = core::ptr::read_volatile(core::ptr::addr_of!((*sg_policy).tunables));

        mutex_lock(core::ptr::addr_of_mut!(GLOBAL_TUNABLES_LOCK) as *mut bindings::mutex);

        let count = gov_attr_set_put(
            core::ptr::addr_of_mut!((*tunables).attr_set),
            core::ptr::addr_of_mut!((*sg_policy).tunables_hook),
        );
        pol_ptr_write(policy, CPOL_GOVERNOR_DATA, core::ptr::null_mut());
        if count == 0 {
            sugov_clear_global_tunables();
        }

        mutex_unlock(core::ptr::addr_of_mut!(GLOBAL_TUNABLES_LOCK) as *mut bindings::mutex);

        sugov_kthread_stop(sg_policy);
        sugov_policy_free(sg_policy);
        cpufreq_disable_fast_switch(policy);

        // em_rebuild_sched_domains() — empty inline.
    }
}

/// Upstream `sugov_start` — hook publication after full per-CPU init.
///
/// # Safety
///
/// Upstream governor callback ABI.
#[inline(never)]
#[export_name = "sugov_start"]
unsafe extern "C" fn sugov_start_impl(policy: *mut bindings::cpufreq_policy) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let sg_policy = pol_ptr(policy, CPOL_GOVERNOR_DATA) as *mut SugovPolicy;

        sugov_update_rate_limit_us_sync(sg_policy);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).last_freq_update_time), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).next_freq), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).work_in_progress), false);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).limits_changed), false);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_policy).cached_raw_freq), 0);

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_policy).need_freq_update),
            cpufreq_driver_test_flags(CPUFREQ_NEED_UPDATE_LIMITS),
        );

        let uu: unsafe extern "C" fn(*mut bindings::update_util_data, u64, c_uint) =
            if policy_is_shared(policy) {
                sugov_update_shared_impl
            } else if pol_bool(policy, CPOL_FAST_SWITCH_ENABLED) && cpufreq_driver_has_adjust_perf() {
                sugov_update_single_perf_impl
            } else {
                sugov_update_single_freq_impl
            };

        // First pass — zero and initialize all per-CPU sugov_cpu records.
        let cpus = pol_cpus_word(policy);
        let ncpus = abi::nr_cpu_ids_read();
        let mut cpu = 0usize;
        while cpu < ncpus {
            if (cpus >> cpu) & 1 != 0 {
                let sg_cpu = per_cpu_sugov(cpu as c_int);
                core::ptr::write_bytes(sg_cpu as *mut u8, 0, core::mem::size_of::<SugovCpu>());
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).cpu), cpu as c_uint);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*sg_cpu).sg_policy), sg_policy);
            }
            cpu += 1;
        }

        // Publish the hooks only after all per-CPU data is initialized, so a
        // shared policy's sugov_update_shared() never reads an uninitialized
        // sibling sugov_cpu.
        let mut cpu = 0usize;
        while cpu < ncpus {
            if (cpus >> cpu) & 1 != 0 {
                let sg_cpu = per_cpu_sugov(cpu as c_int);
                super::build_utility_cpufreq::cpufreq_add_update_util_hook(
                    cpu as c_int,
                    core::ptr::addr_of_mut!((*sg_cpu).update_util),
                    Some(uu),
                );
            }
            cpu += 1;
        }

        0
    }
}

/// Upstream `sugov_stop`.
///
/// # Safety
///
/// Upstream governor callback ABI.
#[inline(never)]
#[export_name = "sugov_stop"]
unsafe extern "C" fn sugov_stop_impl(policy: *mut bindings::cpufreq_policy) {
    // SAFETY: upstream contract.
    unsafe {
        let sg_policy = pol_ptr(policy, CPOL_GOVERNOR_DATA) as *mut SugovPolicy;

        let cpus = pol_cpus_word(policy);
        let ncpus = abi::nr_cpu_ids_read();
        let mut cpu = 0usize;
        while cpu < ncpus {
            if (cpus >> cpu) & 1 != 0 {
                super::build_utility_cpufreq::cpufreq_remove_update_util_hook(cpu as c_int);
            }
            cpu += 1;
        }

        synchronize_rcu();

        if !pol_bool(policy, CPOL_FAST_SWITCH_ENABLED) {
            irq_work_sync(core::ptr::addr_of_mut!((*sg_policy).irq_work));
            kthread_cancel_work_sync(core::ptr::addr_of_mut!((*sg_policy).work));
        }
    }
}

/// Upstream `cpufreq_policy_apply_limits` — the inline expansion.
///
/// # Safety
///
/// Valid policy storage.
unsafe fn cpufreq_policy_apply_limits(policy: *mut bindings::cpufreq_policy) {
    // SAFETY: upstream contract.
    unsafe {
        let max = pol_u32(policy, CPOL_MAX);
        let cur = pol_u32(policy, CPOL_CUR);
        let min = pol_u32(policy, CPOL_MIN);
        if max < cur {
            __cpufreq_driver_target(policy, max, CPUFREQ_RELATION_HE);
        } else if min > cur {
            __cpufreq_driver_target(policy, min, CPUFREQ_RELATION_LE);
        }
    }
}

/// Upstream `sugov_limits` — see module header for the smp_wmb pairing.
///
/// # Safety
///
/// Upstream governor callback ABI.
#[inline(never)]
#[export_name = "sugov_limits"]
unsafe extern "C" fn sugov_limits_impl(policy: *mut bindings::cpufreq_policy) {
    // SAFETY: upstream contract.
    unsafe {
        let sg_policy = pol_ptr(policy, CPOL_GOVERNOR_DATA) as *mut SugovPolicy;

        if !pol_bool(policy, CPOL_FAST_SWITCH_ENABLED) {
            mutex_lock(core::ptr::addr_of_mut!((*sg_policy).work_lock));
            cpufreq_policy_apply_limits(policy);
            mutex_unlock(core::ptr::addr_of_mut!((*sg_policy).work_lock));
        }

        // The limits_changed update below must take place before the updates
        // of policy limits in cpufreq_set_policy() or a policy limits update
        // might be missed, so use a memory barrier to ensure it.
        //
        // This pairs with the memory barrier in sugov_should_update_freq().
        abi::smp_wmb();

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*sg_policy).limits_changed),
            true,
        );
    }
}

/// Upstream `static struct cpufreq_governor schedutil_gov` — the exported
/// governor record.  THIS_MODULE is null in the built-in composition.
#[link_section = ".data"]
#[export_name = "schedutil_gov"]
static SCHEDUTIL_GOV: CpufreqGovernorMirror = CpufreqGovernorMirror {
    name: b"schedutil\0".as_ptr() as *const core::ffi::c_char,
    _pad0: 0,
    init: sugov_init_impl as *const c_void,
    exit: sugov_exit_impl as *const c_void,
    start: sugov_start_impl as *const c_void,
    stop: sugov_stop_impl as *const c_void,
    limits: sugov_limits_impl as *const c_void,
    _pad1: [0; 4],
    owner: core::ptr::null(),
    flags: CPUFREQ_GOV_DYNAMIC_SWITCHING,
    _pad2: 0,
};

/// Upstream `cpufreq_default_governor` — CPU_FREQ_DEFAULT_GOV_SCHEDUTIL
/// active.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "cpufreq_default_governor"]
pub(crate) unsafe extern "C" fn cpufreq_default_governor_impl(
) -> *mut bindings::cpufreq_governor {
    core::ptr::addr_of!(SCHEDUTIL_GOV) as *mut bindings::cpufreq_governor
}

/// Upstream `sugov_is_governor`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "sugov_is_governor"]
pub(crate) unsafe extern "C" fn sugov_is_governor_impl(
    policy: *mut bindings::cpufreq_policy,
) -> bool {
    // SAFETY: valid policy storage per upstream contract.
    unsafe {
        core::ptr::read_volatile((policy as *const u8).add(CPOL_GOVERNOR).cast::<*const c_void>())
            == core::ptr::addr_of!(SCHEDUTIL_GOV) as *const c_void
    }
}

/// Upstream `cpufreq_governor_init(schedutil_gov)` — the core_initcall
/// registration function.
///
/// # Safety
///
/// Initcall context.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "schedutil_gov_init"]
unsafe extern "C" fn schedutil_gov_init_impl() -> c_int {
    // SAFETY: initcall context.
    unsafe {
        cpufreq_register_governor(
            core::ptr::addr_of!(SCHEDUTIL_GOV) as *mut bindings::cpufreq_governor,
        )
    }
}

// core_initcall(schedutil_gov_init) — level-1 initcall record.  The exact
// kmod-mangled symbol name matches upstream's __initcall_kmod composition
// for the textual build_utility.o object; the relocation targets the real
// Rust init function rather than any fixed transcription offset.
core::arch::global_asm!(
    ".pushsection .initcall1.init,\"a\",@progbits",
    "__initcall__kmod_build_utility__575_975_schedutil_gov_init1:",
    ".long schedutil_gov_init - .",
    ".popsection",
);
