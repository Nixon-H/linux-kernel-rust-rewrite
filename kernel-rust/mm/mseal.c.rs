// SPDX-License-Identifier: GPL-2.0
//! mm/mseal.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - x86-64 native syscall wrapper only (`CONFIG_IA32_EMULATION` and syscall
//!   metadata are off); `untagged_addr` is the identity composition here.
//! - `vma_flags_t` is one 64-bit word (`NUM_VMA_FLAG_BITS <= 64`);
//!   `VMA_SEALED_BIT` is bit 42.
//! - `mmap_write_lock_killable`/unlock include the exact mm lock seqcount
//!   begin/end composition; tracing/lockdep/KCSAN machinery is config-empty.
//! - `WARN_ON_ONCE` emits no object machinery in this config, while its
//!   controlling expression is still evaluated.
//! - pr_warn_ratelimited uses a 32-byte ratelimit_state static initialized to
//!   interval 1250 (5 * HZ at HZ=250), burst 10.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong};
use core::sync::atomic::{compiler_fence, Ordering};

unsafe extern "C" {
    fn vma_modify_flags(
        vmi: *mut bindings::vma_iterator,
        prev: *mut bindings::vm_area_struct,
        vma: *mut bindings::vm_area_struct,
        start: c_ulong,
        end: c_ulong,
        vma_flags: *mut bindings::vma_flags_t,
    ) -> *mut bindings::vm_area_struct;
}

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const PAGE_SIZE_C: c_ulong = 0x1000;
const PAGE_MASK_LOW: c_ulong = 0xfff;
const VMA_SEALED_BIT: c_ulong = 42;
const TASK_UNINTERRUPTIBLE: c_int = 2;
const MMAP_PAGE_ZERO: u32 = 0x10;
const ERR_PTR_BASE: usize = 0xfffffffffffff000usize;

// The upstream static is named `_rs`; the C file-local name is not link
// surface.  Its object bytes are the verification surface.
#[export_name = "_rs.1"]
static mut RS: bindings::ratelimit_state = {
    let mut rs: bindings::ratelimit_state = unsafe { core::mem::zeroed() };
    rs.interval = 1250;
    rs.burst = 10;
    rs
};

#[link_section = ".rodata"]
#[export_name = "__func__.0"]
static FUNC_MSEAL_MMAP_PAGE_ZERO: [u8; 21] = *b"mseal_mmap_page_zero\0";

#[link_section = ".rodata.str1.1"]
static FMT_SEAL_ZERO: [u8; 44] = *b"\x014pid=%d, couldn't seal address 0, ret=%d.\n\0";

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

#[inline(always)]
unsafe fn vm_start(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start }
}

#[inline(always)]
unsafe fn vm_end(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end }
}

#[inline(always)]
unsafe fn vma_flags_word(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_2.vm_flags }
}

#[inline(always)]
unsafe fn set_vma_flags_word(vma: *mut bindings::vm_area_struct, value: c_ulong) {
    unsafe { (*vma).__bindgen_anon_2.vm_flags = value };
}

/// VMA_ITERATOR(vmi, mm, addr): tree/index/status initialization with all
/// other ma_state fields zero.
#[inline(always)]
unsafe fn vma_iterator_init(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> bindings::vma_iterator {
    let mut vmi: bindings::vma_iterator = unsafe { core::mem::zeroed() };
    vmi.mas.tree = unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_mt) };
    vmi.mas.index = addr;
    vmi.mas.status = bindings::maple_status_ma_start;
    vmi
}

#[inline(always)]
unsafe fn vma_iter_load(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe { bindings::mas_walk(core::ptr::addr_of_mut!((*vmi).mas)) as *mut bindings::vm_area_struct }
}

#[inline(always)]
unsafe fn vma_prev(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe { bindings::mas_prev(core::ptr::addr_of_mut!((*vmi).mas), 0) as *mut bindings::vm_area_struct }
}

#[inline(always)]
unsafe fn vma_find(vmi: *mut bindings::vma_iterator, max: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_find(
            core::ptr::addr_of_mut!((*vmi).mas),
            max.wrapping_sub(1),
        ) as *mut bindings::vm_area_struct
    }
}

/// range_contains_unmapped(), transcribed exactly; inlined by upstream into
/// mseal_range in this build.
#[inline]
unsafe fn range_contains_unmapped(start: c_ulong, end: c_ulong) -> bool {
    let mm = unsafe { (*get_current()).mm };
    let mut vmi = unsafe { vma_iterator_init(mm, start) };
    let mut prev_end = start;

    loop {
        let vma = unsafe { vma_find(core::ptr::addr_of_mut!(vmi), end) };
        if vma.is_null() {
            break;
        }
        if unsafe { vm_start(vma) } > prev_end {
            return true;
        }
        prev_end = unsafe { vm_end(vma) };
    }

    prev_end < end
}

/// vma_start_write(): skip the slow call when the VMA seqcount already equals
/// the mm seqcount; otherwise TASK_UNINTERRUPTIBLE (2).
#[inline(always)]
unsafe fn vma_start_write(vma: *mut bindings::vm_area_struct) {
    let mm = unsafe { (*vma).vm_mm };
    let mm_seq = unsafe { (*mm).__bindgen_anon_1.mm_lock_seq.sequence };
    if unsafe { (*vma).vm_lock_seq } != mm_seq {
        unsafe { bindings::__vma_start_write(vma, TASK_UNINTERRUPTIBLE) };
    }
}

/// __mseal_range(), exact control-flow transcription.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn __mseal_range(start: c_ulong, end: c_ulong) -> c_int {
    let mm = unsafe { (*get_current()).mm };
    let mut vmi = unsafe { vma_iterator_init(mm, start) };

    // There are no gaps, so the initial load is non-NULL by upstream contract.
    let mut vma = unsafe { vma_iter_load(core::ptr::addr_of_mut!(vmi)) };
    let mut prev = unsafe { vma_prev(core::ptr::addr_of_mut!(vmi)) };
    if start > unsafe { vm_start(vma) } {
        prev = vma;
    }

    loop {
        vma = unsafe { vma_find(core::ptr::addr_of_mut!(vmi), end) };
        if vma.is_null() {
            break;
        }

        let curr_start = core::cmp::max(unsafe { vm_start(vma) }, start);
        let curr_end = core::cmp::min(unsafe { vm_end(vma) }, end);

        if (unsafe { vma_flags_word(vma) } & (1usize << VMA_SEALED_BIT) as c_ulong) == 0 {
            let mut flags = bindings::vma_flags_t {
                __vma_flags: [unsafe { vma_flags_word(vma) }],
            };
            flags.__vma_flags[0] |= (1usize << VMA_SEALED_BIT) as c_ulong;

            vma = unsafe {
                vma_modify_flags(
                    core::ptr::addr_of_mut!(vmi),
                    prev,
                    vma,
                    curr_start,
                    curr_end,
                    core::ptr::addr_of_mut!(flags),
                )
            };
            if vma as usize > ERR_PTR_BASE {
                return vma as c_int;
            }
            unsafe { vma_start_write(vma) };
            let word = unsafe { vma_flags_word(vma) } | (1usize << VMA_SEALED_BIT) as c_ulong;
            unsafe { set_vma_flags_word(vma, word) };
        }

        prev = vma;
    }

    0
}

/// do_raw_write_seqcount_begin(): increment, then the x86 compiler barrier
/// portion of smp_wmb (no machine fence on x86-64).
#[inline(always)]
unsafe fn mm_lock_seqcount_begin(mm: *mut bindings::mm_struct) {
    let seq = unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_lock_seq.sequence) };
    unsafe {
        *seq = (*seq).wrapping_add(1);
    }
    compiler_fence(Ordering::Release);
}

/// do_raw_write_seqcount_end(): x86 compiler barrier, then increment.
#[inline(always)]
unsafe fn mm_lock_seqcount_end(mm: *mut bindings::mm_struct) {
    compiler_fence(Ordering::Release);
    let seq = unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_lock_seq.sequence) };
    unsafe {
        *seq = (*seq).wrapping_add(1);
    }
}

#[inline(always)]
unsafe fn mmap_write_lock_killable(mm: *mut bindings::mm_struct) -> c_int {
    let ret = unsafe {
        bindings::down_write_killable(core::ptr::addr_of_mut!(
            (*mm).__bindgen_anon_1.mmap_lock
        ))
    };
    if ret == 0 {
        unsafe { mm_lock_seqcount_begin(mm) };
    }
    ret
}

#[inline(always)]
unsafe fn mmap_write_unlock(mm: *mut bindings::mm_struct) {
    unsafe { mm_lock_seqcount_end(mm) };
    if unsafe { (*mm).__bindgen_anon_1.mm_lock_seq.sequence } == 0 {
        unsafe { bindings::__mm_reset_vma_seqcounts(mm) };
    }
    unsafe {
        bindings::up_write(core::ptr::addr_of_mut!(
            (*mm).__bindgen_anon_1.mmap_lock
        ))
    };
}

#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn mseal_range(start: c_ulong, end: c_ulong) -> c_int {
    let mm = unsafe { (*get_current()).mm };
    let mut err = unsafe { mmap_write_lock_killable(mm) };
    if err != 0 {
        return err;
    }

    if unsafe { range_contains_unmapped(start, end) } {
        err = -ENOMEM;
    } else {
        err = unsafe { __mseal_range(start, end) };
    }
    unsafe { mmap_write_unlock((*get_current()).mm) };
    err
}

/// Seal the zero page when the MMAP_PAGE_ZERO personality is active.
///
/// # Safety
///
/// Kernel-internal boot/personality entry point, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn mseal_mmap_page_zero() {
    let current = unsafe { get_current() };
    // WARN_ON_ONCE is object-empty in this config; the tested personality
    // expression remains control-flow live exactly as upstream.
    if unsafe { (*current).personality } & MMAP_PAGE_ZERO == 0 {
        return;
    }

    let err = unsafe { mseal_range(0, PAGE_SIZE_C) };
    if err != 0 {
        let rate = unsafe {
            bindings::___ratelimit(
                core::ptr::addr_of_mut!(RS),
                FUNC_MSEAL_MMAP_PAGE_ZERO.as_ptr().cast(),
            )
        };
        if rate != 0 {
            unsafe {
                bindings::_printk(
                    FMT_SEAL_ZERO.as_ptr().cast(),
                    (*get_current()).pid,
                    err,
                )
            };
        }
    }
}

/// Native x86-64 mseal syscall entry.
///
/// # Safety
///
/// `regs` must be the syscall register frame supplied by the x86 entry path.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_mseal(regs: *const bindings::pt_regs) -> c_long {
    let mut start = unsafe { (*regs).di };
    let len = unsafe { (*regs).si };
    let flags = unsafe { (*regs).dx };

    if flags != 0 {
        return -(EINVAL as c_long);
    }

    // untagged_addr() is identity in this configuration.
    if start & PAGE_MASK_LOW != 0 {
        return -(EINVAL as c_long);
    }
    start = start & !PAGE_MASK_LOW;

    let len_aligned = len.wrapping_add(PAGE_MASK_LOW) & !PAGE_MASK_LOW;
    if len != 0 && len_aligned == 0 {
        return -(EINVAL as c_long);
    }

    let end = start.wrapping_add(len_aligned);
    if end < start {
        return -(EINVAL as c_long);
    }
    if end == start {
        return 0;
    }

    unsafe { mseal_range(start, end) as c_long }
}
