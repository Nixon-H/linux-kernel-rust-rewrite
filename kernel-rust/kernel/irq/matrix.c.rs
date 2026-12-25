//! Exact transcription of `kernel/irq/matrix.c` — the irq matrix allocator —
//! for x86-64 Linux 7.3.7.
//!
//! Composition notes (all config-verified against the validation tree):
//! - CONFIG_GENERIC_IRQ_DEBUGFS is unset: irq_matrix_debug_show is
//!   preprocessed out of the translation unit entirely upstream, so it is
//!   absent here exactly (pristine object has no trace of it — verified).
//! - CONFIG_TRACEPOINTS/TRACING unset: the CREATE_TRACE_POINTS machinery and
//!   every trace_irq_matrix_*() call compile to nothing — pristine object
//!   verified (no tracepoint undefineds, empty .data/.bss).
//! - CONFIG_BUG unset: BUG_ON(cond) is `if (cond) { asm volatile("ud2");
//!   __builtin_unreachable(); }` — plain ud2 with no bug-table entry;
//!   transcribed with asm!("ud2") + unreachable_unchecked exactly.
//! - WARN_ON_ONCE in this config carries no machinery; the condition still
//!   evaluates and drives control flow exactly (pristine verified).
//! - NR_CPUS=2 <= BITS_PER_LONG: small_cpumask_bits is the constant 2, so
//!   for_each_cpu/for_each_possible_cpu compile to the small_const_nbits
//!   inline scan: val = *addr & GENMASK(1, offset) = *addr & ((-1 << off)
//!   & 3), val ? tzcnt(val) : 2 — transcribed arithmetically exact; the
//!   pristine tzcnt/and $3 idioms verify it. No nr_cpu_ids extern exists.
//! - cpumask_empty = (*addr & 3) == 0; get_cpu_mask(cpu) =
//!   cpu_bit_bitmap[1 + cpu % 64] - cpu / 64 — the pristine inc/lea (,rax,8)
//!   composition verified.
//! - struct layouts are file-local: cpumap size 0x20 (managed_map@0x18,
//!   alloc_map flex@0x20), irq_matrix size 0x38 (maps@0x28, system_map@0x30,
//!   scratch_map flex@0x38) — all pristine-offset-verified.
//! - x86 bitops transcribed instruction-exact: set_bit/clear_bit/
//!   test_and_set_bit/test_and_clear_bit are the locked forms (lock btsq/
//!   btrq with setc carry capture); bitmap_set's single-bit case is the
//!   non-atomic arch___set_bit btsq — pristine lock-prefix presence/absence
//!   verified per call site.
//! - kzalloc_flex composition: struct_size saturation arithmetic provably
//!   inert for u32-derived counts (LLVM eliminates identically upstream),
//!   plain __kmalloc_noprof(size, 0xdc0); __set_flex_counter is a no-op for
//!   the unannotated scratch_map. __alloc_percpu = pcpu_alloc_noprof(size,
//!   align=8, reserved=false, gfp=0xcc0) — pristine argument registers
//!   verified.
//! - BITS_TO_LONGS(matrix_bits) is size_t arithmetic: (bits + 63) / 64 in
//!   64-bit exactly as upstream's BITS_PER_TYPE size_t promotion (the
//!   pristine 64-bit add/shr verified — no 32-bit wrap exists upstream).
//! - this_cpu_ptr reads %gs:this_cpu_off once per use; per_cpu_ptr indexes
//!   __per_cpu_offset[cpu] — both pristine-verified compositions.

#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types

use kernel::bindings;

use core::ffi::{c_int, c_uint, c_ulong};

const GFP_KERNEL: c_uint = 0xcc0;
const __GFP_ZERO: c_uint = 0x100;
const ENOSPC: c_int = 28;
const EINVAL: c_int = 22;
const UINT_MAX: c_uint = u32::MAX;

unsafe extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut core::ffi::c_void;
    fn kfree(ptr: *const core::ffi::c_void);
    fn pcpu_alloc_noprof(
        size: usize,
        align: usize,
        reserved: bool,
        gfp: c_uint,
    ) -> *mut core::ffi::c_void;
    fn __bitmap_or(dst: *mut c_ulong, src1: *const c_ulong, src2: *const c_ulong, nbits: c_uint);
    fn __bitmap_andnot(
        dst: *mut c_ulong,
        src1: *const c_ulong,
        src2: *const c_ulong,
        nbits: c_uint,
    );
    fn bitmap_find_next_zero_area_off(
        map: *const c_ulong,
        size: c_uint,
        start: c_uint,
        nr: c_uint,
        align_mask: c_uint,
        off: c_uint,
    ) -> c_uint;
    fn _find_first_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong;
    fn _printk(fmt: *const core::ffi::c_char, ...);
}

// ---------------------------------------------------------------------------
// file-local struct layouts — pristine-object-verified offsets
// ---------------------------------------------------------------------------

/// struct cpumap — exact layout, size 0x20.
#[repr(C)]
pub struct cpumap {
    available: c_uint,          // 0x00
    allocated: c_uint,          // 0x04
    managed: c_uint,            // 0x08
    managed_allocated: c_uint,  // 0x0c
    initialized: bool,          // 0x10
    online: bool,               // 0x11
    managed_map: *mut c_ulong,  // 0x18
    alloc_map: [c_ulong; 0],    // 0x20 flexible
}

/// struct irq_matrix — exact layout, size 0x38.
#[repr(C)]
pub struct irq_matrix {
    matrix_bits: c_uint,        // 0x00
    alloc_start: c_uint,        // 0x04
    alloc_end: c_uint,          // 0x08
    alloc_size: c_uint,         // 0x0c
    global_available: c_uint,   // 0x10
    global_reserved: c_uint,    // 0x14
    systembits_inalloc: c_uint, // 0x18
    total_allocated: c_uint,    // 0x1c
    online_maps: c_uint,        // 0x20
    maps: *mut cpumap,          // 0x28
    system_map: *mut c_ulong,   // 0x30
    scratch_map: [c_ulong; 0],  // 0x38 flexible
}

// ---------------------------------------------------------------------------
// exact x86 primitive compositions
// ---------------------------------------------------------------------------

/// BUG — exact x86 !CONFIG_GENERIC_BUG composition:
/// asm volatile("ud2") + __builtin_unreachable().
#[inline(always)]
unsafe fn bug() -> ! {
    unsafe {
        core::arch::asm!("ud2", options(att_syntax));
    }
    // SAFETY: matches upstream __builtin_unreachable after ud2 exactly —
    // ud2 never returns, so this point is never reached.
    unsafe { core::hint::unreachable_unchecked() }
}

/// arch_set_bit — exact: lock btsq variable-index atomic bit set.
#[inline(always)]
unsafe fn set_bit(nr: u64, addr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            nr = in(reg) nr,
            addr = in(reg) addr,
            options(att_syntax),
        );
    }
}

/// arch_clear_bit — exact: lock btrq variable-index atomic bit clear.
#[inline(always)]
unsafe fn clear_bit(nr: u64, addr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            nr = in(reg) nr,
            addr = in(reg) addr,
            options(att_syntax),
        );
    }
}

/// arch_test_and_set_bit — exact: lock btsq, carry is the old bit.
#[inline(always)]
unsafe fn test_and_set_bit(nr: u64, addr: *mut c_ulong) -> bool {
    let old: u8;
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(att_syntax),
        );
    }
    old != 0
}

/// arch_test_and_clear_bit — exact: lock btrq, carry is the old bit.
#[inline(always)]
unsafe fn test_and_clear_bit(nr: u64, addr: *mut c_ulong) -> bool {
    let old: u8;
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(att_syntax),
        );
    }
    old != 0
}

/// arch___set_bit — exact: non-atomic plain btsq.
#[allow(non_snake_case)]
#[inline(always)]
unsafe fn arch___set_bit(nr: u64, addr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "btsq {nr}, ({addr})",
            nr = in(reg) nr,
            addr = in(reg) addr,
            options(att_syntax),
        );
    }
}

/// this_cpu_ptr — exact: base + %gs:this_cpu_off.
#[inline(always)]
unsafe fn this_cpu_ptr(base: *mut cpumap) -> *mut cpumap {
    let off: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(nostack, att_syntax),
        );
    }
    (base as u64).wrapping_add(off) as *mut cpumap
}

/// this_cpu_off read for inline address computation — same composition.
#[inline(always)]
unsafe fn this_cpu_off() -> u64 {
    let off: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(nostack, att_syntax),
        );
    }
    off
}

/// per_cpu_ptr — exact: base + __per_cpu_offset[cpu].
/// Upstream indexes the array unconditionally — no bounds check exists in C;
/// the access is transcribed as a raw pointer load exactly.
#[inline(always)]
unsafe fn per_cpu_ptr(base: *mut cpumap, cpu: c_uint) -> *mut cpumap {
    unsafe {
        let off = (core::ptr::addr_of!(bindings::__per_cpu_offset) as *const c_ulong)
            .add(cpu as usize)
            .read();
        (base as u64).wrapping_add(off) as *mut cpumap
    }
}

/// find_first_bit small_const_nbits form with size constant 2:
/// val = *addr & GENMASK(1, 0); val ? tzcnt(val) : 2.
#[inline(always)]
unsafe fn find_first_bit2(addr: *const c_ulong) -> u64 {
    unsafe {
        let val = *addr & 3;
        if val != 0 { val.trailing_zeros() as u64 } else { 2 }
    }
}

/// find_next_bit small_const_nbits form with size constant 2:
/// offset >= 2 → 2; val = *addr & GENMASK(1, offset) where
/// GENMASK(1, offset) = (~0 << offset) & 3; val ? tzcnt(val) : 2.
#[inline(always)]
unsafe fn find_next_bit2(addr: *const c_ulong, offset: u64) -> u64 {
    unsafe {
        if offset >= 2 {
            return 2;
        }
        let val = *addr & ((!0u64).wrapping_shl(offset as u32) & 3);
        if val != 0 { val.trailing_zeros() as u64 } else { 2 }
    }
}

/// cpumask_empty — small_const form: (*bits & 3) == 0.
/// The word read is a raw pointer load exactly as upstream's bits[0] — no
/// bounds-check machinery exists in the C composition.
#[inline(always)]
unsafe fn cpumask_empty(msk: *const bindings::cpumask) -> bool {
    unsafe { (msk as *const c_ulong).read() & 3 == 0 }
}

// ---------------------------------------------------------------------------
// matrix allocator — exact transcriptions
// ---------------------------------------------------------------------------

/// irq_alloc_matrix — exact transcription (__init → .init.text).
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn irq_alloc_matrix(
    matrix_bits: c_uint,
    alloc_start: c_uint,
    alloc_end: c_uint,
) -> *mut irq_matrix {
    unsafe {
        // matrix_size = BITS_TO_LONGS(matrix_bits) — size_t arithmetic
        // (BITS_PER_TYPE is size_t): (bits + 63) / 64 in 64-bit exactly.
        let matrix_size = ((matrix_bits as u64).wrapping_add(63) / 64) as c_uint;

        // kzalloc_flex(*m, scratch_map, matrix_size * 2):
        // struct_size saturation is provably inert (u32-derived count);
        // gfp = GFP_KERNEL | __GFP_ZERO = 0xdc0.
        let count = matrix_size.wrapping_mul(2) as u64;
        let size = count
            .saturating_mul(core::mem::size_of::<c_ulong>() as u64)
            .saturating_add(core::mem::size_of::<irq_matrix>() as u64);
        let m = __kmalloc_noprof(size as usize, GFP_KERNEL | __GFP_ZERO) as *mut irq_matrix;
        if m.is_null() {
            return core::ptr::null_mut();
        }

        // m->system_map = &m->scratch_map[matrix_size]
        (*m).system_map = (core::ptr::addr_of_mut!((*m).scratch_map) as *mut c_ulong)
            .add(matrix_size as usize);

        (*m).matrix_bits = matrix_bits;
        (*m).alloc_start = alloc_start;
        (*m).alloc_end = alloc_end;
        (*m).alloc_size = alloc_end.wrapping_sub(alloc_start);

        // __alloc_percpu(struct_size(m->maps, alloc_map, matrix_size * 2),
        //                __alignof__(*m->maps))
        let pc_size = count
            .saturating_mul(core::mem::size_of::<c_ulong>() as u64)
            .saturating_add(core::mem::size_of::<cpumap>() as u64);
        let maps = pcpu_alloc_noprof(pc_size as usize, 8, false, GFP_KERNEL) as *mut cpumap;
        (*m).maps = maps;
        if maps.is_null() {
            kfree(m as *const core::ffi::c_void);
            return core::ptr::null_mut();
        }

        // for_each_possible_cpu(cpu) — small_const scan over
        // __cpu_possible_mask bits with size 2.
        let mask: *const c_ulong = core::ptr::addr_of!(bindings::__cpu_possible_mask) as *const c_ulong;
        let mut cpu = find_first_bit2(mask);
        while cpu < 2 {
            let cm = per_cpu_ptr((*m).maps, cpu as c_uint);
            (*cm).managed_map = (core::ptr::addr_of_mut!((*cm).alloc_map) as *mut c_ulong)
                .add(matrix_size as usize);
            cpu = find_next_bit2(mask, cpu.wrapping_add(1));
        }

        m
    }
}

/// irq_matrix_online — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_online(m: *mut irq_matrix) {
    unsafe {
        let cm = this_cpu_ptr((*m).maps);

        // BUG_ON(cm->online)
        if (*cm).online {
            bug();
        }

        if !(*cm).initialized {
            (*cm).available = (*m).alloc_size;
            (*cm).available = (*cm)
                .available
                .wrapping_sub((*cm).managed.wrapping_add((*m).systembits_inalloc));
            (*cm).initialized = true;
        }
        (*m).global_available = (*m).global_available.wrapping_add((*cm).available);
        (*cm).online = true;
        (*m).online_maps = (*m).online_maps.wrapping_add(1);
        // trace_irq_matrix_online compiled out in this config
    }
}

/// irq_matrix_offline — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_offline(m: *mut irq_matrix) {
    unsafe {
        let cm = this_cpu_ptr((*m).maps);

        // Update the global available size
        (*m).global_available = (*m).global_available.wrapping_sub((*cm).available);
        (*cm).online = false;
        (*m).online_maps = (*m).online_maps.wrapping_sub(1);
        // trace_irq_matrix_offline compiled out in this config
    }
}

/// matrix_alloc_area — exact transcription (static upstream).
unsafe fn matrix_alloc_area(
    m: *mut irq_matrix,
    cm: *mut cpumap,
    num: c_uint,
    managed: bool,
) -> c_uint {
    unsafe {
        let start = (*m).alloc_start;
        let end = (*m).alloc_end;

        let scratch = core::ptr::addr_of_mut!((*m).scratch_map) as *mut c_ulong;
        let alloc_map = core::ptr::addr_of_mut!((*cm).alloc_map) as *mut c_ulong;
        __bitmap_or(scratch, (*cm).managed_map, (*m).system_map, end);
        __bitmap_or(scratch, scratch, alloc_map, end);
        let area = bitmap_find_next_zero_area_off(scratch, end, start, num, 0, 0);
        if area >= end {
            return area;
        }
        // bitmap_set(map, area, num) — bit-by-bit __set_bit composition
        // (upstream header loop over the range, non-atomic bts each).
        let dst = if managed { (*cm).managed_map } else { alloc_map };
        let mut i = 0u32;
        while i < num {
            arch___set_bit((area.wrapping_add(i)) as u64, dst);
            i = i.wrapping_add(1);
        }
        area
    }
}

/// matrix_find_best_cpu — exact transcription (static upstream).
unsafe fn matrix_find_best_cpu(m: *mut irq_matrix, msk: *const bindings::cpumask) -> c_uint {
    unsafe {
        let mut best_cpu: c_uint = UINT_MAX;
        let mut maxavl: c_uint = 0;

        let mask = msk as *const c_ulong;
        let mut cpu = find_first_bit2(mask);
        while cpu < 2 {
            let cm = per_cpu_ptr((*m).maps, cpu as c_uint);
            if (*cm).online && (*cm).available > maxavl {
                best_cpu = cpu as c_uint;
                maxavl = (*cm).available;
            }
            cpu = find_next_bit2(mask, cpu.wrapping_add(1));
        }
        best_cpu
    }
}

/// matrix_find_best_cpu_managed — exact transcription (static upstream).
unsafe fn matrix_find_best_cpu_managed(m: *mut irq_matrix, msk: *const bindings::cpumask) -> c_uint {
    unsafe {
        let mut best_cpu: c_uint = UINT_MAX;
        let mut allocated: c_uint = UINT_MAX;

        let mask = msk as *const c_ulong;
        let mut cpu = find_first_bit2(mask);
        while cpu < 2 {
            let cm = per_cpu_ptr((*m).maps, cpu as c_uint);
            if (*cm).online && (*cm).managed_allocated <= allocated {
                best_cpu = cpu as c_uint;
                allocated = (*cm).managed_allocated;
            }
            cpu = find_next_bit2(mask, cpu.wrapping_add(1));
        }
        best_cpu
    }
}

/// irq_matrix_assign_system — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_assign_system(
    m: *mut irq_matrix,
    bit: c_uint,
    replace: bool,
) {
    unsafe {
        let cm = this_cpu_ptr((*m).maps);

        // BUG_ON(bit > m->matrix_bits)
        if bit > (*m).matrix_bits {
            bug();
        }
        // BUG_ON(m->online_maps > 1 || (m->online_maps && !replace))
        if (*m).online_maps > 1 || ((*m).online_maps != 0 && !replace) {
            bug();
        }

        set_bit(bit as u64, (*m).system_map);
        if replace {
            let alloc_map = core::ptr::addr_of_mut!((*cm).alloc_map) as *mut c_ulong;
            // BUG_ON(!test_and_clear_bit(bit, cm->alloc_map))
            if !test_and_clear_bit(bit as u64, alloc_map) {
                bug();
            }
            (*cm).allocated = (*cm).allocated.wrapping_sub(1);
            (*m).total_allocated = (*m).total_allocated.wrapping_sub(1);
        }
        if bit >= (*m).alloc_start && bit < (*m).alloc_end {
            (*m).systembits_inalloc = (*m).systembits_inalloc.wrapping_add(1);
        }
        // trace_irq_matrix_assign_system compiled out in this config
    }
}

/// irq_matrix_reserve_managed — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_reserve_managed(
    m: *mut irq_matrix,
    msk: *const bindings::cpumask,
) -> c_int {
    unsafe {
        let mask = msk as *const c_ulong;
        let mut failed_cpu: c_uint = 0;

        let mut cpu = find_first_bit2(mask);
        let mut failed = false;
        while cpu < 2 {
            let cm = per_cpu_ptr((*m).maps, cpu as c_uint);
            let bit = matrix_alloc_area(m, cm, 1, true);
            if bit >= (*m).alloc_end {
                failed_cpu = cpu as c_uint;
                failed = true;
                break;
            }
            (*cm).managed = (*cm).managed.wrapping_add(1);
            if (*cm).online {
                (*cm).available = (*cm).available.wrapping_sub(1);
                (*m).global_available = (*m).global_available.wrapping_sub(1);
            }
            cpu = find_next_bit2(mask, cpu.wrapping_add(1));
        }
        if !failed {
            return 0;
        }

        // cleanup: remove the managed reservations on the earlier CPUs
        let mut cpu = find_first_bit2(mask);
        while cpu < 2 {
            if cpu as c_uint == failed_cpu {
                break;
            }
            irq_matrix_remove_managed(m, cpumask_of(cpu as c_uint));
            cpu = find_next_bit2(mask, cpu.wrapping_add(1));
        }
        -ENOSPC
    }
}

/// cpumask_of — exact get_cpu_mask composition:
/// cpu_bit_bitmap[1 + cpu % 64] - cpu / 64 (in units of unsigned long).
#[inline(always)]
unsafe fn cpumask_of(cpu: c_uint) -> *const bindings::cpumask {
    unsafe {
        let row = 1usize.wrapping_add((cpu as usize) % 64);
        let p = (core::ptr::addr_of!(bindings::cpu_bit_bitmap) as *const c_ulong)
            .add(row * 1) // each row is BITS_TO_LONGS(NR_CPUS)=1 longs
            .sub((cpu as usize) / 64);
        p as *const bindings::cpumask
    }
}

/// irq_matrix_remove_managed — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_remove_managed(
    m: *mut irq_matrix,
    msk: *const bindings::cpumask,
) {
    unsafe {
        let mask = msk as *const c_ulong;
        let mut cpu = find_first_bit2(mask);
        while cpu < 2 {
            let cm = per_cpu_ptr((*m).maps, cpu as c_uint);
            let end = (*m).alloc_end;

            // if (WARN_ON_ONCE(!cm->managed)) continue;
            if (*cm).managed == 0 {
                cpu = find_next_bit2(mask, cpu.wrapping_add(1));
                continue;
            }

            // Get managed bit which are not allocated
            let scratch = core::ptr::addr_of_mut!((*m).scratch_map) as *mut c_ulong;
            let alloc_map = core::ptr::addr_of_mut!((*cm).alloc_map) as *mut c_ulong;
            __bitmap_andnot(scratch, (*cm).managed_map, alloc_map, end);

            let bit = _find_first_bit(scratch, end as c_ulong) as c_uint;
            // if (WARN_ON_ONCE(bit >= end)) continue;
            if bit >= end {
                cpu = find_next_bit2(mask, cpu.wrapping_add(1));
                continue;
            }

            clear_bit(bit as u64, (*cm).managed_map);

            (*cm).managed = (*cm).managed.wrapping_sub(1);
            if (*cm).online {
                (*cm).available = (*cm).available.wrapping_add(1);
                (*m).global_available = (*m).global_available.wrapping_add(1);
            }
            cpu = find_next_bit2(mask, cpu.wrapping_add(1));
        }
    }
}

/// irq_matrix_alloc_managed — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_alloc_managed(
    m: *mut irq_matrix,
    msk: *const bindings::cpumask,
    mapped_cpu: *mut c_uint,
) -> c_int {
    unsafe {
        if cpumask_empty(msk) {
            return -EINVAL;
        }

        let cpu = matrix_find_best_cpu_managed(m, msk);
        if cpu == UINT_MAX {
            return -ENOSPC;
        }

        let cm = per_cpu_ptr((*m).maps, cpu);
        let end = (*m).alloc_end;
        // Get managed bit which are not allocated
        let scratch = core::ptr::addr_of_mut!((*m).scratch_map) as *mut c_ulong;
        let alloc_map = core::ptr::addr_of_mut!((*cm).alloc_map) as *mut c_ulong;
        __bitmap_andnot(scratch, (*cm).managed_map, alloc_map, end);
        let bit = _find_first_bit(scratch, end as c_ulong) as c_uint;
        if bit >= end {
            return -ENOSPC;
        }
        set_bit(bit as u64, alloc_map);
        (*cm).allocated = (*cm).allocated.wrapping_add(1);
        (*cm).managed_allocated = (*cm).managed_allocated.wrapping_add(1);
        (*m).total_allocated = (*m).total_allocated.wrapping_add(1);
        *mapped_cpu = cpu;
        // trace_irq_matrix_alloc_managed compiled out in this config
        bit as c_int
    }
}

/// irq_matrix_assign — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_assign(m: *mut irq_matrix, bit: c_uint) {
    unsafe {
        let cm = this_cpu_ptr((*m).maps);

        // if (WARN_ON_ONCE(bit < m->alloc_start || bit >= m->alloc_end)) return;
        if bit < (*m).alloc_start || bit >= (*m).alloc_end {
            return;
        }
        let alloc_map = core::ptr::addr_of_mut!((*cm).alloc_map) as *mut c_ulong;
        // if (WARN_ON_ONCE(test_and_set_bit(bit, cm->alloc_map))) return;
        if test_and_set_bit(bit as u64, alloc_map) {
            return;
        }
        (*cm).allocated = (*cm).allocated.wrapping_add(1);
        (*m).total_allocated = (*m).total_allocated.wrapping_add(1);
        (*cm).available = (*cm).available.wrapping_sub(1);
        (*m).global_available = (*m).global_available.wrapping_sub(1);
        // trace_irq_matrix_assign compiled out in this config
    }
}

/// irq_matrix_reserve — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_reserve(m: *mut irq_matrix) {
    unsafe {
        if (*m).global_reserved == (*m).global_available {
            // pr_warn — format is KERN_SOH "4" + message exactly.
            _printk(c"\x014Interrupt reservation exceeds available resources\n".as_ptr());
        }

        (*m).global_reserved = (*m).global_reserved.wrapping_add(1);
        // trace_irq_matrix_reserve compiled out in this config
    }
}

/// irq_matrix_remove_reserved — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_remove_reserved(m: *mut irq_matrix) {
    unsafe {
        (*m).global_reserved = (*m).global_reserved.wrapping_sub(1);
        // trace_irq_matrix_remove_reserved compiled out in this config
    }
}

/// irq_matrix_alloc — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_alloc(
    m: *mut irq_matrix,
    msk: *const bindings::cpumask,
    reserved: bool,
    mapped_cpu: *mut c_uint,
) -> c_int {
    unsafe {
        // Not required in theory, but matrix_find_best_cpu() uses
        // for_each_cpu() which ignores the cpumask on UP.
        if cpumask_empty(msk) {
            return -EINVAL;
        }

        let cpu = matrix_find_best_cpu(m, msk);
        if cpu == UINT_MAX {
            return -ENOSPC;
        }

        let cm = per_cpu_ptr((*m).maps, cpu);
        let bit = matrix_alloc_area(m, cm, 1, false);
        if bit >= (*m).alloc_end {
            return -ENOSPC;
        }
        (*cm).allocated = (*cm).allocated.wrapping_add(1);
        (*cm).available = (*cm).available.wrapping_sub(1);
        (*m).total_allocated = (*m).total_allocated.wrapping_add(1);
        (*m).global_available = (*m).global_available.wrapping_sub(1);
        if reserved {
            (*m).global_reserved = (*m).global_reserved.wrapping_sub(1);
        }
        *mapped_cpu = cpu;
        // trace_irq_matrix_alloc compiled out in this config
        bit as c_int
    }
}

/// irq_matrix_free — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_free(
    m: *mut irq_matrix,
    cpu: c_uint,
    bit: c_uint,
    managed: bool,
) {
    unsafe {
        let cm = per_cpu_ptr((*m).maps, cpu);

        // if (WARN_ON_ONCE(bit < m->alloc_start || bit >= m->alloc_end)) return;
        if bit < (*m).alloc_start || bit >= (*m).alloc_end {
            return;
        }

        let alloc_map = core::ptr::addr_of_mut!((*cm).alloc_map) as *mut c_ulong;
        // if (WARN_ON_ONCE(!test_and_clear_bit(bit, cm->alloc_map))) return;
        if !test_and_clear_bit(bit as u64, alloc_map) {
            return;
        }

        (*cm).allocated = (*cm).allocated.wrapping_sub(1);
        if managed {
            (*cm).managed_allocated = (*cm).managed_allocated.wrapping_sub(1);
        }

        if (*cm).online {
            (*m).total_allocated = (*m).total_allocated.wrapping_sub(1);
        }

        if !managed {
            (*cm).available = (*cm).available.wrapping_add(1);
            if (*cm).online {
                (*m).global_available = (*m).global_available.wrapping_add(1);
            }
        }
        // trace_irq_matrix_free compiled out in this config
    }
}

/// irq_matrix_available — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_available(m: *mut irq_matrix, cpudown: bool) -> c_uint {
    unsafe {
        if !cpudown {
            return (*m).global_available;
        }
        // m->global_available - cm->available with cm = this_cpu_ptr — the
        // offset composition inline exactly as upstream.
        let cm = ((*m).maps as u64).wrapping_add(this_cpu_off()) as *mut cpumap;
        (*m).global_available.wrapping_sub((*cm).available)
    }
}

/// irq_matrix_reserved — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_reserved(m: *mut irq_matrix) -> c_uint {
    unsafe { (*m).global_reserved }
}

/// irq_matrix_allocated — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_matrix_allocated(m: *mut irq_matrix) -> c_uint {
    unsafe {
        let cm = this_cpu_ptr((*m).maps);
        (*cm).allocated.wrapping_sub((*cm).managed_allocated)
    }
}
