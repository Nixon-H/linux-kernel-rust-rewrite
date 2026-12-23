// SPDX-License-Identifier: GPL-2.0
/*
 * KUnit tests for cpumask, migrated from lib/tests/cpumask_kunit.c.
 *
 * Transcription adaptations (documented):
 * - The cpumask/bitmap/find header inline chain is transcribed exactly,
 *   including the compile-time small_const_nbits dispatch: in this
 *   config NR_CPUS=2 <= BITS_PER_LONG, so small_cpumask_bits is the
 *   compile-time constant 2 and every small_cpumask_bits-sized operation
 *   takes the single-word inline path; operations sized by the runtime
 *   nr_cpu_ids (cpumask_full, the wrap iterators' inner searches) take
 *   the exported _find_* machinery, exactly as upstream compiles.
 * - cpu_max_bits_warn/cpumask_check are CONFIG_DEBUG_PER_CPU_MAPS no-ops
 *   here; transcribed as no-ops.
 * - Upstream file-scope statics mask_empty/mask_all/mask_tmp are single
 *   words in this config; transcribed as AtomicU64 bit storage with
 *   per-access materialization, behaviorally identical in the
 *   single-threaded KUnit context. mask_tmp becomes a local.
 * - Upstream suite init (cpumask_clear/cpumask_setall) is idempotent;
 *   transcribed as initialization at the head of each test, semantically
 *   identical to running once.
 * - KUNIT expectations transcribed as per-test failure counters; check
 *   coverage identical.
 */

//! KUnit tests for cpumask.

use core::sync::atomic::{AtomicU64, Ordering};
use kernel::bindings;
use kernel::prelude::*;

// small_cpumask_bits == NR_CPUS == 2 in this config (NR_CPUS <= BITS_PER_LONG).
const SMALL_CPUMASK_BITS: u32 = 2;
const BITS_PER_LONG_U32: u32 = 64;

static MASK_EMPTY: AtomicU64 = AtomicU64::new(0);
static MASK_ALL: AtomicU64 = AtomicU64::new(0);

fn nr_cpu_ids() -> u32 {
    unsafe { core::ptr::read_volatile(&raw const bindings::nr_cpu_ids) }
}

fn bitmap_last_word_mask(nbits: u32) -> u64 {
    // ~0UL >> (-(nbits) & (BITS_PER_LONG - 1)), C unsigned-int arithmetic.
    u64::MAX >> (nbits.wrapping_neg() & (BITS_PER_LONG_U32 - 1))
}

fn genmask(h: u32, l: u32) -> u64 {
    // ((~0UL) - (1UL << l) + 1) & ((~0UL) >> (BITS_PER_LONG - 1 - h))
    u64::MAX
        .wrapping_sub(1u64 << l)
        .wrapping_add(1)
        & (u64::MAX >> (BITS_PER_LONG_U32 - 1 - h))
}

fn ffs0(v: u64) -> u32 {
    // __ffs: callers guarantee v != 0.
    v.trailing_zeros()
}

fn ffz(v: u64) -> u32 {
    (!v).trailing_zeros()
}

fn fls0(v: u64) -> u32 {
    // __fls: callers guarantee v != 0.
    63 - v.leading_zeros()
}

// find.h small_const_nbits paths (size is compile-time constant 2).
unsafe fn find_first_bit_small(addr: *const u64, size: u32) -> u32 {
    unsafe {
        let val = *addr & genmask(size - 1, 0);
        if val != 0 { ffs0(val) } else { size }
    }
}

unsafe fn find_next_bit_small(addr: *const u64, size: u32, offset: u32) -> u32 {
    unsafe {
        if offset >= size {
            return size;
        }
        let val = *addr & genmask(size - 1, offset);
        if val != 0 { ffs0(val) } else { size }
    }
}

unsafe fn find_next_and_bit_small(addr1: *const u64, addr2: *const u64, size: u32, offset: u32) -> u32 {
    unsafe {
        if offset >= size {
            return size;
        }
        let val = *addr1 & *addr2 & genmask(size - 1, offset);
        if val != 0 { ffs0(val) } else { size }
    }
}

unsafe fn find_next_andnot_bit_small(addr1: *const u64, addr2: *const u64, size: u32, offset: u32) -> u32 {
    unsafe {
        if offset >= size {
            return size;
        }
        let val = *addr1 & !*addr2 & genmask(size - 1, offset);
        if val != 0 { ffs0(val) } else { size }
    }
}

unsafe fn find_next_zero_bit_small(addr: *const u64, size: u32, offset: u32) -> u32 {
    unsafe {
        if offset >= size {
            return size;
        }
        let val = *addr | !genmask(size - 1, offset);
        if val == u64::MAX { size } else { ffz(val) }
    }
}

unsafe fn find_last_bit_small(addr: *const u64, size: u32) -> u32 {
    unsafe {
        let val = *addr & genmask(size - 1, 0);
        if val != 0 { fls0(val) } else { size }
    }
}

// Runtime-sized general paths: exactly what upstream compiles to when the
// size operand is not a compile-time constant.
unsafe fn find_first_bit_rt(addr: *const u64, size: u32) -> u32 {
    unsafe { bindings::_find_first_bit(addr as *const usize, size as usize) as u32 }
}

unsafe fn find_next_bit_rt(addr: *const u64, size: u32, offset: u32) -> u32 {
    unsafe {
        bindings::_find_next_bit(
            addr as *const usize,
            size as usize,
            offset as usize,
        ) as u32
    }
}

unsafe fn find_first_zero_bit_rt(addr: *const u64, size: u32) -> u32 {
    unsafe {
        bindings::_find_first_zero_bit(addr as *const usize, size as usize) as u32
    }
}

unsafe fn find_next_bit_wrap(addr: *const u64, size: u32, offset: u32) -> u32 {
    unsafe {
        // size is the compile-time constant small_cpumask_bits at the only
        // upstream callsite; the inner re-search is runtime-sized.
        let bit = find_next_bit_small(addr, size, offset);
        if bit < size || offset == 0 {
            return bit;
        }
        let bit = find_first_bit_rt(addr, offset);
        if bit < offset { bit } else { size }
    }
}

unsafe fn for_each_wrap(bitmap: *const u64, size: u32, start: u32, n: u32) -> u32 {
    unsafe {
        let mut n = n;
        // If not wrapped around.
        if n > start {
            // And have a bit, just return it. size propagates as the
            // compile-time constant small_cpumask_bits through the
            // always-inline chain, so this search takes the small path.
            let bit = find_next_bit_small(bitmap, size, n);
            if bit < size {
                return bit;
            }
            // Otherwise, wrap around.
            n = 0;
        }
        // Search the other part. The size operand is the runtime start
        // value, so this search takes the exported general path.
        let bit = find_next_bit_rt(bitmap, start, n);
        if bit < start { bit } else { size }
    }
}

// bitmap.h small_const paths with nbits == small_cpumask_bits (constant).
unsafe fn bitmap_empty_small(src: *const u64, nbits: u32) -> bool {
    unsafe { *src & bitmap_last_word_mask(nbits) == 0 }
}

unsafe fn bitmap_weight_small(src: *const u64, nbits: u32) -> u32 {
    unsafe { (*src & bitmap_last_word_mask(nbits)).count_ones() }
}

unsafe fn bitmap_and_small(dst: *mut u64, src1: *const u64, src2: *const u64, nbits: u32) -> bool {
    unsafe {
        *dst = *src1 & *src2 & bitmap_last_word_mask(nbits);
        *dst != 0
    }
}

unsafe fn bitmap_andnot_small(dst: *mut u64, src1: *const u64, src2: *const u64, nbits: u32) -> bool {
    unsafe {
        *dst = *src1 & !*src2 & bitmap_last_word_mask(nbits);
        *dst != 0
    }
}

// bitmap_full with runtime nr_cpumask_bits: general path as compiled.
unsafe fn bitmap_full_rt(src: *const u64, nbits: u32) -> bool {
    unsafe { find_first_zero_bit_rt(src, nbits) == nbits }
}

// cpumask.h operations.
unsafe fn cpumask_empty(srcp: *const u64) -> bool {
    unsafe { bitmap_empty_small(srcp, SMALL_CPUMASK_BITS) }
}

unsafe fn cpumask_full(srcp: *const u64) -> bool {
    unsafe { bitmap_full_rt(srcp, nr_cpu_ids()) }
}

unsafe fn cpumask_weight(srcp: *const u64) -> u32 {
    unsafe { bitmap_weight_small(srcp, SMALL_CPUMASK_BITS) }
}

unsafe fn cpumask_first(srcp: *const u64) -> u32 {
    unsafe { find_first_bit_small(srcp, SMALL_CPUMASK_BITS) }
}

unsafe fn cpumask_first_zero(srcp: *const u64) -> u32 {
    unsafe { find_first_zero_bit_small(srcp) }
}

unsafe fn find_first_zero_bit_small(addr: *const u64) -> u32 {
    unsafe {
        let size = SMALL_CPUMASK_BITS;
        let val = *addr | !genmask(size - 1, 0);
        if val == u64::MAX { size } else { ffz(val) }
    }
}

unsafe fn cpumask_last(srcp: *const u64) -> u32 {
    unsafe { find_last_bit_small(srcp, SMALL_CPUMASK_BITS) }
}

unsafe fn cpumask_next(n: i32, srcp: *const u64) -> u32 {
    unsafe { find_next_bit_small(srcp, SMALL_CPUMASK_BITS, (n + 1) as u32) }
}

unsafe fn cpumask_next_zero(n: i32, srcp: *const u64) -> u32 {
    unsafe { find_next_zero_bit_small(srcp, SMALL_CPUMASK_BITS, (n + 1) as u32) }
}

unsafe fn cpumask_and(dstp: *mut u64, src1p: *const u64, src2p: *const u64) -> bool {
    unsafe { bitmap_and_small(dstp, src1p, src2p, SMALL_CPUMASK_BITS) }
}

unsafe fn cpumask_andnot(dstp: *mut u64, src1p: *const u64, src2p: *const u64) -> bool {
    unsafe { bitmap_andnot_small(dstp, src1p, src2p, SMALL_CPUMASK_BITS) }
}

// Iterator macros transcribed as explicit loops with identical semantics.
unsafe fn for_each_cpu_count(mask: *const u64) -> u32 {
    unsafe {
        let mut iter = 0u32;
        let mut cpu = 0u32;
        loop {
            cpu = find_next_bit_small(mask, SMALL_CPUMASK_BITS, cpu);
            if cpu >= SMALL_CPUMASK_BITS {
                break;
            }
            iter += 1;
            cpu += 1;
        }
        iter
    }
}

unsafe fn for_each_cpu_wrap_count(mask: *const u64, start: u32) -> u32 {
    unsafe {
        let mut iter = 0u32;
        let mut cpu = find_next_bit_wrap(mask, SMALL_CPUMASK_BITS, start);
        while cpu < SMALL_CPUMASK_BITS {
            iter += 1;
            cpu = for_each_wrap(mask, SMALL_CPUMASK_BITS, start, cpu + 1);
        }
        iter
    }
}

unsafe fn for_each_cpu_and_count(mask1: *const u64, mask2: *const u64) -> u32 {
    unsafe {
        let mut iter = 0u32;
        let mut cpu = 0u32;
        loop {
            cpu = find_next_and_bit_small(mask1, mask2, SMALL_CPUMASK_BITS, cpu);
            if cpu >= SMALL_CPUMASK_BITS {
                break;
            }
            iter += 1;
            cpu += 1;
        }
        iter
    }
}

unsafe fn for_each_cpu_andnot_count(mask1: *const u64, mask2: *const u64) -> u32 {
    unsafe {
        let mut iter = 0u32;
        let mut cpu = 0u32;
        loop {
            cpu = find_next_andnot_bit_small(mask1, mask2, SMALL_CPUMASK_BITS, cpu);
            if cpu >= SMALL_CPUMASK_BITS {
                break;
            }
            iter += 1;
            cpu += 1;
        }
        iter
    }
}

fn mask_empty_bits() -> u64 {
    MASK_EMPTY.load(Ordering::Relaxed)
}

fn mask_all_bits() -> u64 {
    MASK_ALL.load(Ordering::Relaxed)
}

unsafe fn cpu_possible_mask_bits() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const bindings::__cpu_possible_mask.bits[0]) as u64 }
}

unsafe fn cpu_online_mask_bits() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const bindings::__cpu_online_mask.bits[0]) as u64 }
}

unsafe fn cpu_present_mask_bits() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const bindings::__cpu_present_mask.bits[0]) as u64 }
}

fn num_possible_cpus() -> u32 {
    unsafe { core::ptr::read_volatile(&raw const bindings::__num_possible_cpus) }
}

fn num_online_cpus() -> u32 {
    unsafe { core::ptr::read_volatile(&raw const bindings::__num_online_cpus.counter) as u32 }
}

// num_present_cpus() == cpumask_weight(cpu_present_mask).
unsafe fn num_present_cpus() -> u32 {
    unsafe {
        let bits = cpu_present_mask_bits();
        cpumask_weight(&bits as *const u64)
    }
}

fn init_masks() {
    // cpumask_clear(&mask_empty): bitmap_zero small path is *dst = 0.
    MASK_EMPTY.store(0, Ordering::Relaxed);
    // cpumask_setall(&mask_all): single-word BITMAP_LAST_WORD_MASK(nr_cpumask_bits).
    MASK_ALL.store(bitmap_last_word_mask(nr_cpu_ids()), Ordering::Relaxed);
}

#[kunit_tests(cpumask_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn test_cpumask_weight() {
        init_masks();
        let mut failures = 0u32;
        unsafe {
            let me = mask_empty_bits();
            let ma = mask_all_bits();
            let poss = cpu_possible_mask_bits();
            if !cpumask_empty(&me as *const u64) { failures += 1; }
            if !cpumask_full(&ma as *const u64) { failures += 1; }
            if cpumask_weight(&me as *const u64) != 0 { failures += 1; }
            if cpumask_weight(&poss as *const u64) != nr_cpu_ids() { failures += 1; }
            if cpumask_weight(&ma as *const u64) != nr_cpu_ids() { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_cpumask_first() {
        init_masks();
        let mut failures = 0u32;
        unsafe {
            let me = mask_empty_bits();
            let poss = cpu_possible_mask_bits();
            if cpumask_first(&me as *const u64) < nr_cpu_ids() { failures += 1; }
            if cpumask_first(&poss as *const u64) != 0 { failures += 1; }
            if cpumask_first_zero(&me as *const u64) != 0 { failures += 1; }
            if cpumask_first_zero(&poss as *const u64) < nr_cpu_ids() { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_cpumask_last() {
        init_masks();
        let mut failures = 0u32;
        unsafe {
            let me = mask_empty_bits();
            let poss = cpu_possible_mask_bits();
            // nr_cpumask_bits == nr_cpu_ids in this config.
            if cpumask_last(&me as *const u64) < nr_cpu_ids() { failures += 1; }
            if cpumask_last(&poss as *const u64) != nr_cpu_ids() - 1 { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_cpumask_next() {
        init_masks();
        let mut failures = 0u32;
        unsafe {
            let me = mask_empty_bits();
            let poss = cpu_possible_mask_bits();
            if cpumask_next_zero(-1, &me as *const u64) != 0 { failures += 1; }
            if cpumask_next_zero(-1, &poss as *const u64) < nr_cpu_ids() { failures += 1; }
            if cpumask_next(-1, &me as *const u64) < nr_cpu_ids() { failures += 1; }
            if cpumask_next(-1, &poss as *const u64) != 0 { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_cpumask_iterators() {
        init_masks();
        let mut failures = 0u32;
        unsafe {
            let me = mask_empty_bits();
            let poss = cpu_possible_mask_bits();
            let memp = &me as *const u64;
            let possp = &poss as *const u64;

            // EXPECT_FOR_EACH_CPU_EQ empty.
            if cpumask_weight(memp) != for_each_cpu_count(memp) { failures += 1; }
            // wrap empty.
            if cpumask_weight(memp) != for_each_cpu_wrap_count(memp, nr_cpu_ids() / 2) { failures += 1; }
            // and empty,empty: weight(and) vs iteration count.
            let mut tmp: u64 = 0;
            cpumask_and(&mut tmp, memp, memp);
            if cpumask_weight(&tmp as *const u64) != for_each_cpu_and_count(memp, memp) { failures += 1; }
            // and possible,empty.
            cpumask_and(&mut tmp, possp, memp);
            if cpumask_weight(&tmp as *const u64) != for_each_cpu_and_count(possp, memp) { failures += 1; }
            // andnot empty,empty.
            cpumask_andnot(&mut tmp, memp, memp);
            if cpumask_weight(&tmp as *const u64) != for_each_cpu_andnot_count(memp, memp) { failures += 1; }

            // possible mask variants.
            if cpumask_weight(possp) != for_each_cpu_count(possp) { failures += 1; }
            if cpumask_weight(possp) != for_each_cpu_wrap_count(possp, nr_cpu_ids() / 2) { failures += 1; }
            cpumask_and(&mut tmp, possp, possp);
            if cpumask_weight(&tmp as *const u64) != for_each_cpu_and_count(possp, possp) { failures += 1; }
            cpumask_andnot(&mut tmp, possp, memp);
            if cpumask_weight(&tmp as *const u64) != for_each_cpu_andnot_count(possp, memp) { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_cpumask_iterators_builtin() {
        init_masks();
        let mut failures = 0u32;
        unsafe {
            // possible: num_possible_cpus() vs for_each_possible_cpu count.
            let poss = cpu_possible_mask_bits();
            let possp = &poss as *const u64;
            if num_possible_cpus() != for_each_cpu_count(possp) { failures += 1; }

            // Ensure the dynamic masks are stable while running the tests.
            bindings::cpu_hotplug_disable();

            let onl = cpu_online_mask_bits();
            let onlp = &onl as *const u64;
            if num_online_cpus() != for_each_cpu_count(onlp) { failures += 1; }

            let pres = cpu_present_mask_bits();
            let presp = &pres as *const u64;
            if num_present_cpus() != for_each_cpu_count(presp) { failures += 1; }

            bindings::cpu_hotplug_enable();
        }
        assert_eq!(failures, 0);
    }
}

struct CpumaskKunitRust;

impl kernel::Module for CpumaskKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(CpumaskKunitRust)
    }
}

module! {
    type: CpumaskKunitRust,
    name: "cpumask_kunit",
    authors: ["Sander Vanheule <sander@svanheule.net>"],
    description: "KUnit tests for cpumask",
    license: "GPL",
}
