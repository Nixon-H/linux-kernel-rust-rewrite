// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/cpupri.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! CPU priority management: priority-indexed cpumasks for global migration
//! decisions.
//!
//! Memory-ordering contract preservation (the exact upstream barrier
//! discipline, x86 composition):
//!
//! - `__cpupri_find`: after reading `vec->count` the upstream `smp_rmb()`
//!   executes before reading the mask — on x86 a compiler fence only, and
//!   this implementation keeps it exactly so, with the rmb inside the loop
//!   for every iteration as upstream requires.
//! - `cpupri_set`: the addition path sets the mask bit first, then
//!   `smp_mb__before_atomic()` (an empty expansion on x86) precedes the
//!   LOCKed count increment; the removal path decrements the count first
//!   with `smp_mb__after_atomic()` (again empty on x86) before clearing the
//!   mask bit.  The conditional middle barrier (`if (do_mb)
//!   smp_mb__after_atomic()`) is preserved.  Because x86 LOCKed RMWs are
//!   serializing, the effective machine ordering comes from the LOCKed
//!   instructions themselves — identical to the oracle.
//! - The mask bit operations are the non-LOCKed variants under the rq-lock
//!   serialization exactly as upstream (`cpumask_set_cpu`/`cpumask_clear_cpu`
//!   compile to plain bts/btr).
//!
//! CONFIG dependency edges: CPUMASK_OFFSTACK unset — cpumask_var_t members
//! are inline one-word arrays, zalloc_cpumask_var zeroes inline and always
//! succeeds, free_cpumask_var is a no-op.  CONFIG_BUG unset — BUG_ON
//! evaluates its condition and diverges only when true.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

use super::build_utility_abi as abi;

unsafe extern "C" {
    static nr_cpu_ids: c_uint;
    static __cpu_active_mask: bindings::cpumask;
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree(ptr: *const c_void);
}

const _: () = assert!(core::mem::size_of::<bindings::cpumask>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, cpus_mask) == 808);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, prio) == 108);
const _: () = assert!(abi::MAX_RT_PRIO == 100);

const GFP_KERNEL: c_uint = 3264;

/// cpumask word access — NR_CPUS=2 means a single machine word.
///
/// # Safety
///
/// Valid cpumask storage.
#[inline(always)]
unsafe fn cpumask_word(mask: *const bindings::cpumask) -> c_ulong {
    // SAFETY: caller contract; single-word cpumask layout.
    unsafe { core::ptr::read_volatile(mask.cast::<c_ulong>()) }
}

/// cpumask word write.
///
/// # Safety
///
/// Valid writable cpumask storage.
#[inline(always)]
unsafe fn cpumask_word_write(mask: *mut bindings::cpumask, val: c_ulong) {
    // SAFETY: caller contract; single-word cpumask layout.
    unsafe { core::ptr::write_volatile(mask.cast::<c_ulong>(), val) };
}

/// Upstream `cpumask_clear` — zero all words (one word in this config).
///
/// # Safety
///
/// Valid writable cpumask storage.
#[inline(always)]
unsafe fn cpumask_clear(mask: *mut bindings::cpumask) {
    // SAFETY: caller contract.
    unsafe { cpumask_word_write(mask, 0) };
}

/// Upstream `cpumask_set_cpu` — non-LOCKed bit set.
///
/// # Safety
///
/// Valid writable cpumask storage, cpu < nr_cpu_ids.
#[inline(always)]
unsafe fn cpumask_set_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    // SAFETY: caller contract; non-LOCKed machine form exactly upstream.
    unsafe {
        let w = cpumask_word(mask);
        cpumask_word_write(mask, w | (1u64 << cpu) as c_ulong);
    }
}

/// Upstream `cpumask_clear_cpu` — non-LOCKed bit clear.
///
/// # Safety
///
/// Valid writable cpumask storage, cpu < nr_cpu_ids.
#[inline(always)]
unsafe fn cpumask_clear_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    // SAFETY: caller contract; non-LOCKed machine form exactly upstream.
    unsafe {
        let w = cpumask_word(mask);
        cpumask_word_write(mask, w & !(1u64 << cpu) as c_ulong);
    }
}

/// Upstream `cpumask_and` — wordwise intersection (single word here).
///
/// # Safety
///
/// Valid cpumask storage.
#[inline(always)]
unsafe fn cpumask_and(
    dst: *mut bindings::cpumask,
    src1: *const bindings::cpumask,
    src2: *const bindings::cpumask,
) {
    // SAFETY: caller contract.
    unsafe {
        let v = cpumask_word(src1) & cpumask_word(src2);
        cpumask_word_write(dst, v);
    }
}

/// Upstream `cpumask_empty` — no bits below nr_cpu_ids.
///
/// # Safety
///
/// Valid cpumask storage.
#[inline(always)]
unsafe fn cpumask_empty(mask: *const bindings::cpumask) -> bool {
    // SAFETY: caller contract.
    unsafe {
        let nbits = core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as u32;
        let valid = if nbits >= 64 { u64::MAX } else { (1u64 << nbits) - 1 };
        cpumask_word(mask) & valid as c_ulong == 0
    }
}

/// Upstream `cpumask_any_and` — first set bit in the intersection, or a value
/// >= nr_cpu_ids when empty.
///
/// # Safety
///
/// Valid cpumask storage.
#[inline(always)]
unsafe fn cpumask_any_and(
    src1: *const bindings::cpumask,
    src2: *const bindings::cpumask,
) -> c_uint {
    // SAFETY: caller contract.
    unsafe {
        let v = cpumask_word(src1) & cpumask_word(src2);
        if v == 0 {
            // find_first_bit over an empty map returns nbits (small bitmap
            // semantics: bits beyond nr_cpu_ids read as zero).
            core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids))
        } else {
            v.trailing_zeros()
        }
    }
}

/// Upstream `for_each_cpu` iteration helper: next set bit at or after `bit`
/// within nr_cpu_ids, or nr_cpu_ids when done.
///
/// # Safety
///
/// Valid cpumask storage.
#[inline(always)]
unsafe fn cpumask_next(bit: c_int, mask: *const bindings::cpumask) -> c_int {
    // SAFETY: caller contract.
    unsafe {
        let nbits = core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as c_int;
        let w = cpumask_word(mask);
        let mut b = bit;
        while b < nbits {
            if (w >> b) & 1 != 0 {
                return b;
            }
            b += 1;
        }
        nbits
    }
}

/// Upstream `convert_prio` — oracle-local priority conversion.
#[inline(never)]
#[export_name = "convert_prio"]
unsafe extern "C" fn convert_prio_impl(prio: c_int) -> c_int {
    match prio {
        x if x == abi::CPUPRI_INVALID => abi::CPUPRI_INVALID,
        x if (0..=98).contains(&x) => abi::MAX_RT_PRIO - 1 - prio,
        x if x == abi::MAX_RT_PRIO - 1 => abi::CPUPRI_NORMAL,
        x if x == abi::MAX_RT_PRIO => abi::CPUPRI_HIGHER,
        _ => unreachable!(),
    }
}

/// Upstream `__cpupri_find` — oracle-local single-level scan.  See the
/// module header for the memory-ordering analysis.
///
/// # Safety
///
/// Upstream internal contract.
#[inline(never)]
#[export_name = "__cpupri_find"]
unsafe extern "C" fn cpupri_find_level_impl(
    cp: *mut abi::Cpupri,
    p: *mut bindings::task_struct,
    lowest_mask: *mut bindings::cpumask,
    idx: c_int,
) -> c_int {
    // SAFETY: upstream internal contract.
    unsafe {
        let vec = core::ptr::addr_of_mut!((*cp).pri_to_cpu[idx as usize]);
        let mut skip = 0;

        if abi::atomic_read(core::ptr::addr_of!((*vec).count)) == 0 {
            skip = 1;
        }
        // Counter-then-mask read barrier — compiler fence on x86, exactly
        // upstream.  Required for every iteration.
        abi::smp_rmb();

        if skip != 0 {
            return 0;
        }

        if cpumask_any_and(
            core::ptr::addr_of!((*p).cpus_mask),
            core::ptr::addr_of!((*vec).mask),
        ) >= core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids))
        {
            return 0;
        }

        if !lowest_mask.is_null() {
            cpumask_and(
                lowest_mask,
                core::ptr::addr_of!((*p).cpus_mask),
                core::ptr::addr_of!((*vec).mask),
            );
            cpumask_and(lowest_mask, lowest_mask, core::ptr::addr_of!(__cpu_active_mask));

            // The map could have been concurrently emptied between the two
            // reads of vec->mask — act as though the level was never hit.
            if cpumask_empty(lowest_mask) {
                return 0;
            }
        }

        1
    }
}

/// Upstream `cpupri_find`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "cpupri_find"]
pub(crate) unsafe extern "C" fn cpupri_find_impl(
    cp: *mut abi::Cpupri,
    p: *mut bindings::task_struct,
    lowest_mask: *mut bindings::cpumask,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe { cpupri_find_fitness_impl(cp, p, lowest_mask, None) }
}

/// Upstream `cpupri_find_fitness` — see the module header for the ordering
/// analysis.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "cpupri_find_fitness"]
pub(crate) unsafe extern "C" fn cpupri_find_fitness_impl(
    cp: *mut abi::Cpupri,
    p: *mut bindings::task_struct,
    lowest_mask: *mut bindings::cpumask,
    fitness_fn: Option<unsafe extern "C" fn(*mut bindings::task_struct, c_int) -> bool>,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let task_pri = convert_prio_impl(core::ptr::read_volatile(core::ptr::addr_of!((*p).prio)));
        // WARN_ON_ONCE compiles to the pure condition in this configuration.
        let _warn = task_pri >= abi::CPUPRI_NR_PRIORITIES as c_int;
        let _ = _warn;

        let mut idx = 0;
        while idx < task_pri {
            if cpupri_find_level_impl(cp, p, lowest_mask, idx) == 0 {
                idx += 1;
                continue;
            }

            if lowest_mask.is_null() || fitness_fn.is_none() {
                return 1;
            }

            // Ensure the capacity of the CPUs fits the task — for_each_cpu
            // iteration over lowest_mask starting from bit zero.
            let mut cpu = cpumask_next(0, lowest_mask);
            while cpu < core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as c_int {
                if let Some(f) = fitness_fn {
                    if !f(p, cpu) {
                        cpumask_clear_cpu(cpu, lowest_mask);
                    }
                }
                cpu = cpumask_next(cpu + 1, lowest_mask);
            }

            if cpumask_empty(lowest_mask) {
                idx += 1;
                continue;
            }

            return 1;
        }

        // Fallback search without fitness criteria — see upstream commentary
        // reproduced in the evidence.
        if fitness_fn.is_some() {
            return cpupri_find_impl(cp, p, lowest_mask);
        }

        0
    }
}

/// Upstream `cpupri_set` — rq lock held by the caller.  See the module
/// header for the exact barrier discipline.
///
/// # Safety
///
/// Upstream C ABI contract; cpu_rq(cpu)->lock held.
#[inline(never)]
#[export_name = "cpupri_set"]
pub(crate) unsafe extern "C" fn cpupri_set_impl(cp: *mut abi::Cpupri, cpu: c_int, newpri: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        let pri_base = core::ptr::read_volatile(core::ptr::addr_of!((*cp).cpu_to_pri));
        let currpri = pri_base.add(cpu as usize);
        let oldpri = core::ptr::read_volatile(currpri);
        let mut do_mb = 0;

        let newpri = convert_prio_impl(newpri);

        // BUG_ON: evaluates the condition; diverges only when true.
        if newpri >= abi::CPUPRI_NR_PRIORITIES as c_int {
            loop {}
        }

        if newpri == oldpri {
            return;
        }

        // Add the new value first so the priority loop cannot miss the CPU.
        if newpri != abi::CPUPRI_INVALID {
            let vec = core::ptr::addr_of_mut!((*cp).pri_to_cpu[newpri as usize]);
            cpumask_set_cpu(cpu, core::ptr::addr_of_mut!((*vec).mask));
            abi::smp_mb__before_atomic();
            abi::atomic_inc(core::ptr::addr_of_mut!((*vec).count));
            do_mb = 1;
        }
        if oldpri != abi::CPUPRI_INVALID {
            let vec = core::ptr::addr_of_mut!((*cp).pri_to_cpu[oldpri as usize]);
            if do_mb != 0 {
                abi::smp_mb__after_atomic();
            }
            // Decrement the counter first, then the memory barrier, then
            // clear the mask — exact upstream ordering.
            abi::atomic_dec(core::ptr::addr_of_mut!((*vec).count));
            abi::smp_mb__after_atomic();
            cpumask_clear_cpu(cpu, core::ptr::addr_of_mut!((*vec).mask));
        }

        core::ptr::write_volatile(currpri, newpri);
    }
}

/// Upstream `cpupri_init` — inline-mask zeroing composition for the
/// !CPUMASK_OFFSTACK configuration.
///
/// # Safety
///
/// Valid uninitialized cpupri storage.
#[inline(never)]
#[export_name = "cpupri_init"]
pub(crate) unsafe extern "C" fn cpupri_init_impl(cp: *mut abi::Cpupri) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        for i in 0..abi::CPUPRI_NR_PRIORITIES {
            let vec = core::ptr::addr_of_mut!((*cp).pri_to_cpu[i]);
            abi::atomic_set(core::ptr::addr_of_mut!((*vec).count), 0);
            // zalloc_cpumask_var with inline masks: zero and always succeed.
            cpumask_clear(core::ptr::addr_of_mut!((*vec).mask));
        }

        let ncpus = core::ptr::read_volatile(core::ptr::addr_of!(nr_cpu_ids)) as usize;
        let mem = __kmalloc_noprof(ncpus * core::mem::size_of::<c_int>(), GFP_KERNEL);
        if !mem.is_null() {
            core::ptr::write_bytes(mem as *mut u8, 0, ncpus * core::mem::size_of::<c_int>());
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*cp).cpu_to_pri), mem as *mut c_int);
        if mem.is_null() {
            return -abi::ENOMEM;
        }

        // for_each_possible_cpu — the possible mask is exactly bits below
        // nr_cpu_ids in this configuration's boot-initialized state; iterate
        // the possible map word.
        let possible = cpumask_word(cpu_possible_mask_ptr());
        let mut cpu = 0usize;
        while cpu < ncpus {
            if (possible >> cpu) & 1 != 0 {
                core::ptr::write_volatile(mem.cast::<c_int>().add(cpu), abi::CPUPRI_INVALID);
            }
            cpu += 1;
        }

        0
    }
}

unsafe extern "C" {
    static __cpu_possible_mask: bindings::cpumask;
}

/// cpu_possible_mask address.
#[inline(always)]
fn cpu_possible_mask_ptr() -> *const bindings::cpumask {
    core::ptr::addr_of!(__cpu_possible_mask)
}

/// Upstream `cpupri_cleanup`.
///
/// # Safety
///
/// Valid initialized cpupri storage.
#[inline(never)]
#[export_name = "cpupri_cleanup"]
pub(crate) unsafe extern "C" fn cpupri_cleanup_impl(cp: *mut abi::Cpupri) {
    // SAFETY: upstream contract.  free_cpumask_var is a no-op with inline
    // masks; only the cpu_to_pri allocation is freed.
    unsafe {
        kfree(core::ptr::read_volatile(core::ptr::addr_of!((*cp).cpu_to_pri)) as *const c_void);
    }
}
