// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of `kernel/sched/cpudeadline.c`.
//!
//! This is the exact max-heap-of-latest-deadlines implementation used by
//! deadline push/pull migration.  Element movement and idx backpatching are
//! transcribed statement-for-statement; locking remains the externally owned
//! qspinlock implementation.  With NR_CPUS=2 and CPUMASK_OFFSTACK unset the
//! free-CPU mask is the inline single word embedded in struct cpudl.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

use super::build_policy_abi as abi;
use super::build_policy_sched as sched;

const IDX_INVALID: c_int = -1;
const GFP_ZERO_BIT: c_uint = 1 << 8;

unsafe extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree(ptr: *const c_void);
}

#[inline(always)]
fn parent(i: c_int) -> c_int {
    i.wrapping_sub(1) >> 1
}

#[inline(always)]
fn left_child(i: c_int) -> c_int {
    i.wrapping_shl(1).wrapping_add(1)
}

#[inline(always)]
fn right_child(i: c_int) -> c_int {
    i.wrapping_shl(1).wrapping_add(2)
}

/// Upstream `dl_time_before(a,b)` — signed wrapping subtraction.
#[inline(always)]
fn dl_time_before(a: u64, b: u64) -> bool {
    (a.wrapping_sub(b) as i64) < 0
}

#[inline(always)]
unsafe fn elements(cp: *mut abi::CpudlMirror) -> *mut abi::CpudlItem {
    (*cp).elements.cast::<abi::CpudlItem>()
}

unsafe fn cpudl_heapify_down(cp: *mut abi::CpudlMirror, mut idx: c_int) {
    let elems = elements(cp);
    let orig_cpu = (*elems.add(idx as usize)).cpu;
    let orig_dl = (*elems.add(idx as usize)).dl;

    if left_child(idx) >= (*cp).size {
        return;
    }

    loop {
        let l = left_child(idx);
        let r = right_child(idx);
        let mut largest = idx;
        let mut largest_dl = orig_dl;

        if l < (*cp).size && dl_time_before(orig_dl, (*elems.add(l as usize)).dl) {
            largest = l;
            largest_dl = (*elems.add(l as usize)).dl;
        }
        if r < (*cp).size && dl_time_before(largest_dl, (*elems.add(r as usize)).dl) {
            largest = r;
        }

        if largest == idx {
            break;
        }

        (*elems.add(idx as usize)).cpu = (*elems.add(largest as usize)).cpu;
        (*elems.add(idx as usize)).dl = (*elems.add(largest as usize)).dl;
        let backpatch_cpu = (*elems.add(idx as usize)).cpu;
        (*elems.add(backpatch_cpu as usize)).idx = idx;
        idx = largest;
    }

    (*elems.add(idx as usize)).cpu = orig_cpu;
    (*elems.add(idx as usize)).dl = orig_dl;
    let backpatch_cpu = (*elems.add(idx as usize)).cpu;
    (*elems.add(backpatch_cpu as usize)).idx = idx;
}

#[export_name = "cpudl_heapify_up"]
unsafe extern "C" fn cpudl_heapify_up_impl(cp: *mut abi::CpudlMirror, mut idx: c_int) {
    let elems = elements(cp);
    let orig_cpu = (*elems.add(idx as usize)).cpu;
    let orig_dl = (*elems.add(idx as usize)).dl;

    if idx == 0 {
        return;
    }

    loop {
        let p = parent(idx);
        if dl_time_before(orig_dl, (*elems.add(p as usize)).dl) {
            break;
        }
        (*elems.add(idx as usize)).cpu = (*elems.add(p as usize)).cpu;
        (*elems.add(idx as usize)).dl = (*elems.add(p as usize)).dl;
        let backpatch_cpu = (*elems.add(idx as usize)).cpu;
        (*elems.add(backpatch_cpu as usize)).idx = idx;
        idx = p;
        if idx == 0 {
            break;
        }
    }

    (*elems.add(idx as usize)).cpu = orig_cpu;
    (*elems.add(idx as usize)).dl = orig_dl;
    let backpatch_cpu = (*elems.add(idx as usize)).cpu;
    (*elems.add(backpatch_cpu as usize)).idx = idx;
}

#[export_name = "cpudl_heapify"]
unsafe extern "C" fn cpudl_heapify_impl(cp: *mut abi::CpudlMirror, idx: c_int) {
    let elems = elements(cp);
    if idx > 0 && dl_time_before((*elems.add(parent(idx) as usize)).dl, (*elems.add(idx as usize)).dl) {
        cpudl_heapify_up_impl(cp, idx);
    } else {
        cpudl_heapify_down(cp, idx);
    }
}

#[inline(always)]
unsafe fn cpudl_maximum(cp: *mut abi::CpudlMirror) -> c_int {
    (*elements(cp)).cpu
}

/// Find a CPU whose currently earliest deadline is later than @p's deadline.
///
/// # Safety
///
/// Upstream requires a valid root-domain cpudl object, task, and optional
/// writable later_mask.  The caller serializes heap operations through rq
/// locking as in deadline.c.
#[export_name = "cpudl_find"]
pub(crate) unsafe extern "C" fn cpudl_find_impl(
    cp: *mut abi::CpudlMirror,
    p: *mut bindings::task_struct,
    later_mask: *mut bindings::cpumask,
) -> c_int {
    let dl_se = core::ptr::addr_of_mut!((*p).dl);
    let free_cpus = core::ptr::addr_of_mut!((*cp).free_cpus);

    if !later_mask.is_null()
        && abi::cpumask_and(later_mask, free_cpus, core::ptr::addr_of_mut!((*p).cpus_mask))
    {
        let mut max_cap = 0u64;
        let mut max_cpu = -1;

        if !sched::sched_asym_cpucap_active() {
            return 1;
        }

        let mut cpu = 0;
        loop {
            cpu = abi::find_next_bit_small(abi::cpumask_word(later_mask), cpu);
            if cpu >= abi::small_cpumask_bits() {
                break;
            }
            if !sched::dl_task_fits_capacity(p, cpu) {
                // This mask update is outside the cpudl lock and upstream uses
                // the atomic cpumask_clear_cpu/cpumask_set_cpu operations.
                sched::cpumask_clear_cpu(cpu, later_mask);
                let cap = sched::arch_scale_cpu_capacity(cpu) as u64;
                if cap > max_cap || (cpu == abi::task_cpu(p) && cap == max_cap) {
                    max_cap = cap;
                    max_cpu = cpu;
                }
            }
            cpu = cpu.wrapping_add(1);
        }

        if abi::cpumask_empty(later_mask) {
            // Upstream deliberately performs this unconditional fallback
            // store; the capacity loop leaves a valid max_cpu on every
            // reachable empty-mask path.
            sched::cpumask_set_cpu(max_cpu, later_mask);
        }
        return 1;
    }

    let elems = elements(cp);
    let best_cpu = (*elems).cpu;
    let _ = sched::warn_on(best_cpu != -1 && !abi::cpu_present(best_cpu));

    if abi::cpumask_test_cpu(best_cpu, core::ptr::addr_of_mut!((*p).cpus_mask))
        && dl_time_before((*dl_se).deadline, (*elems).dl)
    {
        if !later_mask.is_null() {
            sched::cpumask_set_cpu(best_cpu, later_mask);
        }
        return 1;
    }
    0
}

/// Remove @cpu from the cpudl max-heap.
#[export_name = "cpudl_clear"]
pub(crate) unsafe extern "C" fn cpudl_clear_impl(cp: *mut abi::CpudlMirror, cpu: c_int, online: bool) {
    let _ = sched::warn_on(!abi::cpu_present(cpu));

    let lock = core::ptr::addr_of_mut!((*cp).lock).cast::<bindings::raw_spinlock_t>();
    let flags = abi::raw_spin_lock_irqsave(lock);
    let elems = elements(cp);

    let old_idx = (*elems.add(cpu as usize)).idx;
    if old_idx != IDX_INVALID {
        let last = (*cp).size.wrapping_sub(1) as usize;
        let new_cpu = (*elems.add(last)).cpu;
        (*elems.add(old_idx as usize)).dl = (*elems.add(last)).dl;
        (*elems.add(old_idx as usize)).cpu = new_cpu;
        (*cp).size = (*cp).size.wrapping_sub(1);
        (*elems.add(new_cpu as usize)).idx = old_idx;
        (*elems.add(cpu as usize)).idx = IDX_INVALID;
        cpudl_heapify_impl(cp, old_idx);
    }

    if online {
        sched::__cpumask_set_cpu(cpu, core::ptr::addr_of_mut!((*cp).free_cpus));
    } else {
        sched::__cpumask_clear_cpu(cpu, core::ptr::addr_of_mut!((*cp).free_cpus));
    }

    abi::raw_spin_unlock_irqrestore(lock, flags);
}

/// Update the max-heap with @cpu's new earliest deadline.
#[export_name = "cpudl_set"]
pub(crate) unsafe extern "C" fn cpudl_set_impl(cp: *mut abi::CpudlMirror, cpu: c_int, dl: u64) {
    let _ = sched::warn_on(!abi::cpu_present(cpu));

    let lock = core::ptr::addr_of_mut!((*cp).lock).cast::<bindings::raw_spinlock_t>();
    let flags = abi::raw_spin_lock_irqsave(lock);
    let elems = elements(cp);

    let old_idx = (*elems.add(cpu as usize)).idx;
    if old_idx == IDX_INVALID {
        let new_idx = (*cp).size;
        (*cp).size = (*cp).size.wrapping_add(1);
        (*elems.add(new_idx as usize)).dl = dl;
        (*elems.add(new_idx as usize)).cpu = cpu;
        (*elems.add(cpu as usize)).idx = new_idx;
        cpudl_heapify_up_impl(cp, new_idx);
        sched::__cpumask_clear_cpu(cpu, core::ptr::addr_of_mut!((*cp).free_cpus));
    } else {
        (*elems.add(old_idx as usize)).dl = dl;
        cpudl_heapify_impl(cp, old_idx);
    }

    abi::raw_spin_unlock_irqrestore(lock, flags);
}

/// Initialize a cpudl object.  The free mask is inline in this configuration;
/// only the nr_cpu_ids-sized item array is heap allocated.
#[export_name = "cpudl_init"]
pub(crate) unsafe extern "C" fn cpudl_init_impl(cp: *mut abi::CpudlMirror) -> c_int {
    (*cp).lock.0 = 0;
    (*cp).size = 0;

    let bytes = (abi::nr_cpu_ids_read()).wrapping_mul(core::mem::size_of::<abi::CpudlItem>());
    let mem = __kmalloc_noprof(bytes, abi::GFP_KERNEL | GFP_ZERO_BIT);
    if mem.is_null() {
        return -abi::ENOMEM;
    }
    (*cp).elements = mem;

    // zalloc_cpumask_var() is inline-mask initialization in the active config.
    abi::cpumask_clear(core::ptr::addr_of_mut!((*cp).free_cpus));

    // for_each_possible_cpu(): walk the possible bitstring up to the
    // compile-time NR_CPUS bound, not the runtime nr_cpu_ids count.
    let possible = abi::cpumask_possible_word() as u64;
    for i in 0..abi::NR_CPUS {
        if (possible >> i) & 1 != 0 {
            (*(mem.cast::<abi::CpudlItem>()).add(i)).idx = IDX_INVALID;
        }
    }
    0
}

/// Free the cpudl item array; free_cpumask_var is a no-op for inline masks.
#[export_name = "cpudl_cleanup"]
pub(crate) unsafe extern "C" fn cpudl_cleanup_impl(cp: *mut abi::CpudlMirror) {
    kfree((*cp).elements.cast_const());
}
