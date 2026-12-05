// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's out-of-line cpumask operations.
//!
//! The upstream allocation matrix, NUMA-aware spreading behavior, wrapped
//! distribution state, per-CPU storage, ABI, and export metadata of
//! `lib/cpumask.c` are preserved. Bit-scanning arithmetic is implemented here
//! on top of the already migrated Rust bit-search operations. Primitive-only
//! helpers expose per-CPU accessors, allocation/memblock operations, and exact
//! diagnostic macro behavior that bindgen cannot expand. They implement none
//! of the selection or wrapping algorithms and are not a C fallback or export
//! shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
#[cfg(CONFIG_CPUMASK_OFFSTACK)]
use kernel::ffi::c_void;
use kernel::prelude::*;

/// Previous CPU used for round-robin cpumask distribution.
///
/// This is C ABI per-CPU storage, not ordinary shared Rust static storage.
/// Rust code must not dereference the template directly; the primitive helper
/// accessors use the exact upstream `__this_cpu_read()`/`__this_cpu_write()`
/// operations. The object is zero-initialized on every CPU, matching upstream
/// `DEFINE_PER_CPU(int, distribute_cpu_mask_prev)`.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[cfg_attr(CONFIG_SMP, link_section = ".data..percpu")]
#[cfg_attr(not(CONFIG_SMP), link_section = ".data")]
pub static mut distribute_cpu_mask_prev: c_int = 0;

#[inline(always)]
fn nr_cpu_ids() -> c_uint {
    kernel::cpu::nr_cpu_ids()
}

#[inline(always)]
fn small_cpumask_bits() -> c_ulong {
    if bindings::NR_CPUS <= bindings::BITS_PER_LONG {
        bindings::NR_CPUS as c_ulong
    } else {
        nr_cpu_ids() as c_ulong
    }
}

#[cfg(CONFIG_CPUMASK_OFFSTACK)]
#[inline(always)]
fn large_cpumask_bits() -> c_ulong {
    if bindings::NR_CPUS <= bindings::BITS_PER_LONG
        || bindings::NR_CPUS <= 4 * bindings::BITS_PER_LONG
    {
        bindings::NR_CPUS as c_ulong
    } else {
        nr_cpu_ids() as c_ulong
    }
}

#[cfg(CONFIG_CPUMASK_OFFSTACK)]
#[inline(always)]
fn cpumask_size() -> c_uint {
    // Exact `bitmap_size(large_cpumask_bits)` arithmetic:
    // ALIGN(nbits, BITS_PER_LONG) / BITS_PER_BYTE.
    let bits_per_byte = 8;
    large_cpumask_bits().div_ceil(bindings::BITS_PER_LONG as c_ulong) as c_uint
        * (bindings::BITS_PER_LONG / bits_per_byte)
}

#[inline(always)]
unsafe fn cpumask_check(cpu: c_uint) -> c_uint {
    #[cfg(CONFIG_DEBUG_PER_CPU_MAPS)]
    unsafe {
        bindings::warn_on_once(cpu >= small_cpumask_bits() as c_uint);
    }
    cpu
}

#[inline(always)]
unsafe fn cpumask_bits(mask: *const bindings::cpumask) -> *const c_ulong {
    // SAFETY: `mask` is valid by the caller contract; `bits` is the first and
    // only object storage used by the upstream bitmap representation.
    unsafe { (*mask).bits.as_ptr() }
}

#[inline(always)]
unsafe fn find_next_bit_wrap(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: bit-array pointers are valid for `size` bits under the caller contract.
    let bit = unsafe { bindings::_find_next_bit(addr, size, offset) };
    if bit < size || offset == 0 {
        return bit;
    }

    // SAFETY: the first-word scan is bounded by `offset`, exactly as upstream.
    let bit = unsafe { bindings::_find_first_bit(addr, offset) };
    if bit < offset { bit } else { size }
}

#[inline(always)]
unsafe fn find_next_and_bit_wrap(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: bit-array pointers are valid for `size` bits under the caller contract.
    let bit = unsafe { bindings::_find_next_and_bit(addr1, addr2, size, offset) };
    if bit < size || offset == 0 {
        return bit;
    }

    // SAFETY: the first-word scan is bounded by `offset`, exactly as upstream.
    let bit = unsafe { bindings::_find_first_and_bit(addr1, addr2, offset) };
    if bit < offset { bit } else { size }
}

#[inline(always)]
unsafe fn cpumask_next_wrap(n: c_int, src: *const bindings::cpumask) -> c_uint {
    if n != -1 {
        unsafe { cpumask_check(n as c_uint) };
    }
    unsafe {
        find_next_bit_wrap(
            cpumask_bits(src),
            small_cpumask_bits(),
            n.wrapping_add(1) as c_ulong,
        ) as c_uint
    }
}

#[inline(always)]
unsafe fn cpumask_next_and_wrap(
    n: c_int,
    src1: *const bindings::cpumask,
    src2: *const bindings::cpumask,
) -> c_uint {
    if n != -1 {
        unsafe { cpumask_check(n as c_uint) };
    }
    unsafe {
        find_next_and_bit_wrap(
            cpumask_bits(src1),
            cpumask_bits(src2),
            small_cpumask_bits(),
            n.wrapping_add(1) as c_ulong,
        ) as c_uint
    }
}

#[inline(always)]
unsafe fn cpumask_nth_and(
    cpu: c_uint,
    src1: *const bindings::cpumask,
    src2: *const bindings::cpumask,
) -> c_uint {
    unsafe {
        bindings::__find_nth_and_bit(
            cpumask_bits(src1),
            cpumask_bits(src2),
            small_cpumask_bits(),
            cpumask_check(cpu) as c_ulong,
        ) as c_uint
    }
}

#[inline(always)]
unsafe fn num_online_cpus() -> c_uint {
    // SAFETY: `__num_online_cpus` is valid kernel storage; the helper is the
    // exact upstream `raw_atomic_read` primitive used by `num_online_cpus()`.
    unsafe {
        bindings::cpumask_raw_atomic_read(core::ptr::addr_of_mut!(bindings::__num_online_cpus))
            as c_uint
    }
}

#[inline(always)]
unsafe fn distribute_prev_read() -> c_int {
    // SAFETY: primitive helper contract; accesses the current CPU instance.
    unsafe { bindings::cpumask_distribute_prev_read() }
}

#[inline(always)]
unsafe fn distribute_prev_write(value: c_int) {
    // SAFETY: primitive helper contract; accesses the current CPU instance.
    unsafe { bindings::cpumask_distribute_prev_write(value) };
}

/// Select the i'th online CPU according to the upstream NUMA-aware policy.
///
/// # Safety
///
/// This function has the same calling contract as upstream. The system must
/// have at least one online CPU, as upstream's modulo operation requires.
#[export]
pub unsafe extern "C" fn cpumask_local_spread(i: c_uint, node: c_int) -> c_uint {
    // Wrap: upstream always wants a CPU.
    let i = i % unsafe { num_online_cpus() };

    #[cfg(CONFIG_NUMA)]
    let cpu = unsafe {
        bindings::sched_numa_find_nth_cpu(
            core::ptr::addr_of_mut!(bindings::__cpu_online_mask),
            i as c_int,
            node,
        ) as c_uint
    };

    #[cfg(not(CONFIG_NUMA))]
    let _ = node;

    #[cfg(not(CONFIG_NUMA))]
    let cpu = unsafe {
        cpumask_nth_and(
            i,
            core::ptr::addr_of_mut!(bindings::__cpu_online_mask),
            core::ptr::addr_of_mut!(bindings::__cpu_online_mask),
        )
    };

    unsafe {
        bindings::WARN_ON(cpu >= nr_cpu_ids());
    }
    cpu
}

/// Return a round-robin CPU from the intersection of two cpumasks.
///
/// # Safety
///
/// Both masks must be valid readable cpumasks. The caller must execute in a
/// context where the upstream `__this_cpu_*` operations are valid.
#[export]
pub unsafe extern "C" fn cpumask_any_and_distribute(
    src1p: *const bindings::cpumask,
    src2p: *const bindings::cpumask,
) -> c_uint {
    // NOTE: upstream's first selection skips CPU 0 when the per-CPU state is zero.
    let prev = unsafe { distribute_prev_read() };
    let next = unsafe { cpumask_next_and_wrap(prev, src1p, src2p) };
    if next < nr_cpu_ids() {
        unsafe { distribute_prev_write(next as c_int) };
    }
    next
}

/// Return a round-robin CPU from a cpumask.
///
/// # Safety
///
/// The mask must be a valid readable cpumask. The caller must execute in a
/// context where the upstream `__this_cpu_*` operations are valid.
#[export]
pub unsafe extern "C" fn cpumask_any_distribute(srcp: *const bindings::cpumask) -> c_uint {
    // NOTE: upstream's first selection skips CPU 0 when the per-CPU state is zero.
    let prev = unsafe { distribute_prev_read() };
    let next = unsafe { cpumask_next_wrap(prev, srcp) };
    if next < nr_cpu_ids() {
        unsafe { distribute_prev_write(next as c_int) };
    }
    next
}

/// Allocate a cpumask on a memory node when `CONFIG_CPUMASK_OFFSTACK` is enabled.
///
/// # Safety
///
/// `mask` must be valid writable storage for the upstream `cpumask_var_t` ABI.
#[cfg(CONFIG_CPUMASK_OFFSTACK)]
#[export]
pub unsafe extern "C" fn alloc_cpumask_var_node(
    mask: *mut bindings::cpumask_var_t,
    flags: bindings::gfp_t,
    node: c_int,
) -> bool {
    let ptr = unsafe { bindings::cpumask_kmalloc_node(cpumask_size() as usize, flags, node) };
    // SAFETY: in the offstack configuration `cpumask_var_t` is a cpumask
    // pointer, so `mask` is a pointer to that pointer under the C ABI.
    unsafe { *(mask.cast::<*mut bindings::cpumask>()) = ptr.cast::<bindings::cpumask>() };

    #[cfg(CONFIG_DEBUG_PER_CPU_MAPS)]
    if ptr.is_null() {
        // SAFETY: exact fixed-format primitive binding.
        unsafe { bindings::cpumask_alloc_failed() };
    }

    !ptr.is_null()
}

/// Allocate a bootmem cpumask or panic when `CONFIG_CPUMASK_OFFSTACK` is enabled.
///
/// # Safety
///
/// `mask` must be valid writable storage and the function is init-only, exactly
/// as upstream.
#[cfg(CONFIG_CPUMASK_OFFSTACK)]
#[export]
#[link_section = ".init.text"]
pub unsafe extern "C" fn alloc_bootmem_cpumask_var(mask: *mut bindings::cpumask_var_t) {
    let ptr = unsafe {
        bindings::cpumask_memblock_alloc_or_panic(
            cpumask_size() as usize,
            bindings::SMP_CACHE_BYTES as usize,
        )
    };
    // SAFETY: same offstack `cpumask_var_t` representation as allocation above.
    unsafe { *(mask.cast::<*mut bindings::cpumask>()) = ptr.cast::<bindings::cpumask>() };
}

/// Free a cpumask allocated by `alloc_cpumask_var_node` in offstack configurations.
///
/// # Safety
///
/// `mask` must be null or a live allocation owned by the caller under the
/// upstream kfree contract.
#[cfg(CONFIG_CPUMASK_OFFSTACK)]
#[export]
pub unsafe extern "C" fn free_cpumask_var(mask: bindings::cpumask_var_t) {
    // SAFETY: upstream permits NULL and otherwise requires a live allocation.
    unsafe { bindings::kfree(mask as *const c_void) };
}

/// Free a bootmem cpumask in offstack configurations.
///
/// # Safety
///
/// `mask` must satisfy the upstream memblock-free ownership contract.
#[cfg(CONFIG_CPUMASK_OFFSTACK)]
#[export]
pub unsafe extern "C" fn free_bootmem_cpumask_var(mask: bindings::cpumask_var_t) {
    // SAFETY: exact primitive binding and upstream ownership contract.
    unsafe { bindings::cpumask_memblock_free(mask as *mut c_void, cpumask_size() as usize) };
}

kernel::export_c_symbol!(cpumask_local_spread);
kernel::export_c_symbol!(cpumask_any_and_distribute);
kernel::export_c_symbol!(cpumask_any_distribute);

#[cfg(CONFIG_CPUMASK_OFFSTACK)]
kernel::export_c_symbol!(alloc_cpumask_var_node);
#[cfg(CONFIG_CPUMASK_OFFSTACK)]
kernel::export_c_symbol!(free_cpumask_var);

struct CpumaskModule;

impl kernel::Module for CpumaskModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: CpumaskModule,
    name: "cpumask",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Out-of-line cpumask operations implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(cpumask_rust)]
mod tests {
    use super::*;

    unsafe fn clear_mask(mask: *mut bindings::cpumask) {
        unsafe { (*mask).bits.fill(0) };
    }

    unsafe fn set_cpu(mask: *mut bindings::cpumask, cpu: c_uint) {
        unsafe { bindings::cpumask_set_cpu(cpu, mask) };
    }

    unsafe fn test_cpu(mask: *const bindings::cpumask, cpu: c_uint) -> bool {
        unsafe { bindings::cpumask_test_cpu(cpu as c_int, mask as *mut bindings::cpumask) }
    }

    fn nth_online_oracle(n: c_uint) -> c_uint {
        let mut seen = 0;
        for cpu in 0..nr_cpu_ids() {
            if unsafe { test_cpu(core::ptr::addr_of_mut!(bindings::__cpu_online_mask), cpu) } {
                if seen == n {
                    return cpu;
                }
                seen += 1;
            }
        }
        nr_cpu_ids()
    }

    #[test]
    fn any_distribute_wraps_and_remembers_previous_cpu() {
        let nr = nr_cpu_ids();
        let mut mask = bindings::cpumask::default();
        unsafe { clear_mask(&mut mask) };
        for cpu in 0..nr {
            unsafe { set_cpu(&mut mask, cpu) };
        }

        let first = unsafe { cpumask_any_distribute(&mask) };
        let second = unsafe { cpumask_any_distribute(&mask) };
        let third = unsafe { cpumask_any_distribute(&mask) };
        let fourth = unsafe { cpumask_any_distribute(&mask) };

        assert!(first < nr);
        assert!(second < nr);
        if nr > 1 {
            assert_ne!(first, second);
            assert_eq!(first, third);
            assert_eq!(second, fourth);
        } else {
            assert_eq!(first, 0);
            assert_eq!(second, 0);
            assert_eq!(third, 0);
            assert_eq!(fourth, 0);
        }
    }

    #[test]
    fn intersection_distribution_and_empty_intersection_match_upstream_contract() {
        let nr = nr_cpu_ids();
        let mut mask1 = bindings::cpumask::default();
        let mut mask2 = bindings::cpumask::default();
        let mut empty = bindings::cpumask::default();
        unsafe {
            clear_mask(&mut mask1);
            clear_mask(&mut mask2);
            clear_mask(&mut empty);
        }
        for cpu in 0..nr {
            unsafe { set_cpu(&mut mask1, cpu) };
        }
        unsafe { set_cpu(&mut mask2, nr - 1) };

        assert_eq!(unsafe { cpumask_any_and_distribute(&mask1, &mask2) }, nr - 1);
        assert_eq!(unsafe { cpumask_any_and_distribute(&mask1, &mask2) }, nr - 1);
        assert!(unsafe { cpumask_any_and_distribute(&mask1, &empty) } >= nr);
    }

    #[cfg(not(CONFIG_NUMA))]
    #[test]
    fn local_spread_is_nth_online_cpu_and_wraps_without_numa() {
        let online = unsafe { num_online_cpus() };
        assert!(online > 0);
        let limit = online.saturating_mul(2).min(16);
        for i in 0..limit {
            let expected = nth_online_oracle(i % online);
            assert_eq!(unsafe { cpumask_local_spread(i, 0) }, expected);
        }
    }
}
