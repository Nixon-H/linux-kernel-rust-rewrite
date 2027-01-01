// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/cpufreq.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! Scheduler cpufreq update hooks: the per-CPU RCU-published update-util
//! callback pointers.
//!
//! Memory-ordering preservation:
//! - `rcu_assign_pointer` in `cpufreq_add_update_util_hook` composes as
//!   `smp_store_release` — on x86 a compiler fence plus plain store — exactly
//!   the upstream publication ordering against the lockless sched-side reads.
//! - `rcu_dereference_sched` in `cpufreq_this_cpu_can_update` is the plain
//!   volatile read (x86 loads carry the needed ordering) with no added fence.
//!
//! CONFIG dependency edges: CPUMASK_OFFSTACK unset; CONFIG_BUG unset (WARN_ON
//! evaluates conditions only); the !CONFIG_CPU_FREQ translation-unit
//! exclusion does not apply because CPU_FREQ=y.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};
use kernel::prelude::*;

use super::build_utility_abi as abi;

const _: () = assert!(core::mem::size_of::<bindings::cpufreq_policy>() == 768);
const _: () = assert!(core::mem::offset_of!(bindings::cpufreq_policy, cpus) == 0);
const CPOL_DVFS_POSSIBLE_OFFSET: usize = 640;

/// Upstream `DEFINE_PER_CPU(struct update_util_data __rcu *,
/// cpufreq_update_util_data)` — per-CPU pointer slots in `.data..percpu`.
#[repr(C)]
struct PerCpuUpdateUtil {
    slot: *mut bindings::update_util_data,
}

unsafe impl Sync for PerCpuUpdateUtil {}

#[link_section = ".data..percpu"]
#[export_name = "cpufreq_update_util_data"]
static mut CPUFREQ_UPDATE_UTIL_DATA: PerCpuUpdateUtil = PerCpuUpdateUtil {
    slot: core::ptr::null_mut(),
};

/// per-CPU slot address for `cpu` — `&per_cpu(var, cpu)` composition.
///
/// # Safety
///
/// `cpu` must be a possible CPU.
#[inline(always)]
unsafe fn per_cpu_update_util_slot(cpu: c_int) -> *mut *mut bindings::update_util_data {
    // SAFETY: cpu validity is the caller contract.
    unsafe {
        let off = abi::per_cpu_offset_read(cpu);
        let base = core::ptr::addr_of_mut!(CPUFREQ_UPDATE_UTIL_DATA) as usize;
        base.wrapping_add(off as usize) as *mut *mut bindings::update_util_data
    }
}

/// Upstream `cpufreq_add_update_util_hook` — see module header for the
/// publication ordering analysis.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn cpufreq_add_update_util_hook(
    cpu: c_int,
    data: *mut bindings::update_util_data,
    func: Option<unsafe extern "C" fn(*mut bindings::update_util_data, u64, u32)>,
) {
    // SAFETY: upstream contract.
    unsafe {
        // WARN_ON evaluates the conditions with no output in this config.
        if data.is_null() || func.is_none() {
            return;
        }

        let slot = per_cpu_update_util_slot(cpu);
        if !core::ptr::read_volatile(slot).is_null() {
            return;
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*data).func), func);
        // rcu_assign_pointer — release-store publication.
        abi::smp_store_release_word(slot as *mut c_ulong, data as c_ulong);
    }
}

/// Upstream `cpufreq_remove_update_util_hook`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn cpufreq_remove_update_util_hook(cpu: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        let slot = per_cpu_update_util_slot(cpu);
        abi::smp_store_release_word(slot as *mut c_ulong, 0);
    }
}

/// Upstream `cpufreq_this_cpu_can_update` — not exported, but visible in the
/// oracle object as a global function.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn cpufreq_this_cpu_can_update(
    policy: *mut bindings::cpufreq_policy,
) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        let cpu = abi::smp_processor_id();
        // cpumask_test_cpu(smp_processor_id(), policy->cpus): policy->cpus is
        // the first member — a direct single-word bit test.
        let cpus_word = core::ptr::read_volatile(core::ptr::addr_of!((*policy).cpus).cast::<c_ulong>());
        if cpu >= 0 && cpu < 64 && (cpus_word >> cpu) & 1 != 0 {
            return true;
        }

        let dvfs = core::ptr::read_volatile(
            (policy as *const u8).add(CPOL_DVFS_POSSIBLE_OFFSET).cast::<bool>(),
        );
        if !dvfs {
            return false;
        }

        // rcu_dereference_sched(*this_cpu_ptr(...)): plain volatile read of
        // the current CPU's slot — x86 acquire composition.
        let off = abi::this_cpu_off_read();
        let base = core::ptr::addr_of_mut!(CPUFREQ_UPDATE_UTIL_DATA) as usize;
        let slot = base.wrapping_add(off as usize) as *mut *mut bindings::update_util_data;
        !core::ptr::read_volatile(slot).is_null()
    }
}

/// update_util_data layout assertion — func is the first (only probed) member.
const _: () = assert!(core::mem::size_of::<bindings::update_util_data>() == 8);
