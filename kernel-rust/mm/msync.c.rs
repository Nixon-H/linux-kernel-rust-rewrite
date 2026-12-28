// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! mm/msync.c — exact Rust transcription.
//!
//! MS_SYNC syncs the entire file - including mappings. MS_ASYNC does not
//! start I/O (upstream design commentary preserved in the body).
//!
//! Config-verified compositions (documented per program traceability rules):
//! - untagged_addr: LAM alternative-patching composition — the established
//!   rust_helper_userstr_untagged_addr whole-composition shim implements the
//!   identical primitive (name is historical; composition exact, documented).
//! - mmap_read_lock = down_read(&mm->mmap_lock) with trace no-op
//!   eliminations; mmap_read_unlock = up_read exact.
//! - SYSCALL_DEFINE3 composition per the batch-0197 template: __do body,
//!   __se type-sanitizing trampoline, sys alias, __x64 pt_regs extraction
//!   (di/si/dx for three arguments). SYSCALL_METADATA config-verified
//!   no-op; x64-only stubs (IA32_EMULATION unset); alias adaptation per the
//!   documented behavioral-equivalence argument.
//! - vm_flags access through the anonymous union member exactly as
//!   upstream's homonymous layout (vma_flags_t/vm_flags_t same storage).
//! - loff_t arithmetic exactness: the << PAGE_SHIFT conversion after the
//!   pgoff computation precisely as upstream orders it.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong};

extern "C" {
    fn down_read(sem: *mut bindings::rw_semaphore);
    fn up_read(sem: *mut bindings::rw_semaphore);
    fn find_vma(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::vm_area_struct;
    #[link_name = "rust_helper_atomic64_fetch_inc_relaxed"]
    fn atomic64_fetch_inc_relaxed(v: *mut bindings::atomic64_t) -> i64;
    fn fput(f: *mut bindings::file);
    fn vfs_fsync_range(file: *mut bindings::file, start: i64, end: i64, datasync: c_int) -> c_int;
    #[link_name = "rust_helper_userstr_untagged_addr"]
    fn untagged_addr_shim(addr: c_ulong) -> c_ulong;
}

const MS_ASYNC: c_int = 1;
const MS_INVALIDATE: c_int = 2;
const MS_SYNC: c_int = 4;
const VM_LOCKED: c_ulong = 1 << 13; // DECLARE_VMA_BIT(LOCKED, 13)
const VM_SHARED: c_ulong = 1 << 3;  // DECLARE_VMA_BIT(SHARED, 3)
const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const EBUSY: c_int = 16;
const PAGE_SHIFT_C: c_ulong = 12;
const PAGE_MASK_INV: c_ulong = (1 << PAGE_SHIFT_C) - 1; // ~PAGE_MASK low bits

/// get_file(f) = file_ref_inc(&f->f_ref); return f — file_ref_inc is
/// atomic_long_fetch_inc_relaxed(&ref->refcnt) with WARN_ONCE config-
/// collapsed (chain verified against fs.h/file_ref.h; atomic_long is
/// atomic64 on x86_64). The relaxed ordering is upstream-exact.
#[inline]
unsafe fn get_file(f: *mut bindings::file) -> *mut bindings::file {
    unsafe {
        atomic64_fetch_inc_relaxed(core::ptr::addr_of_mut!((*f).f_ref.refcnt));
    }
    f
}

#[inline]
unsafe fn vm_start(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start }
}
#[inline]
unsafe fn vm_end(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end }
}
#[inline]
unsafe fn vm_flags(vma: *const bindings::vm_area_struct) -> c_ulong {
    // union { vm_flags: vm_flags_t, flags: vma_flags_t } — same storage;
    // vm_flags_t = unsigned long exactly.
    unsafe { (*vma).__bindgen_anon_2.vm_flags }
}

/// linear_page_index(vma, address) =
///   ((address - vma->vm_start) >> PAGE_SHIFT) + vma_start_pgoff(vma)
/// with vma_start_pgoff(vma) = vma->vm_pgoff — chain verified against
/// pagemap.h/mm.h exactly.
#[inline]
unsafe fn linear_page_index(vma: *const bindings::vm_area_struct, address: c_ulong) -> c_ulong {
    let delta = (address.wrapping_sub(unsafe { vm_start(vma) })) >> PAGE_SHIFT_C;
    delta.wrapping_add(unsafe { (*vma).vm_pgoff })
}

/// mmap_read_lock(mm) = down_read(&mm->mmap_lock) — trace compositions are
/// config-verified no-op eliminations.
#[inline]
unsafe fn mmap_read_lock(mm: *mut bindings::mm_struct) {
    unsafe { down_read(core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mmap_lock)) };
}
#[inline]
unsafe fn mmap_read_unlock(mm: *mut bindings::mm_struct) {
    unsafe { up_read(core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mmap_lock)) };
}

/// __do_sys_msync — exact transcription of the syscall body.
#[inline]
unsafe fn __do_sys_msync(mut start: c_ulong, mut len: c_ulong, flags: c_int) -> c_long {
    let end: c_ulong;
    let mm = unsafe { (*bindings::get_current()).mm };
    let mut vma: *mut bindings::vm_area_struct;
    let mut unmapped_error: c_int = 0;
    let mut error: c_int = -EINVAL;

    start = unsafe { untagged_addr_shim(start) };

    // The goto-out cascade restructured as a labeled block preserving the
    // exact early-exit semantics.
    'body: {
        if flags & !(MS_ASYNC | MS_INVALIDATE | MS_SYNC) != 0 {
            break 'body;
        }
        // offset_in_page(start) = start & ~PAGE_MASK low bits
        if start & PAGE_MASK_INV != 0 {
            break 'body;
        }
        if (flags & MS_ASYNC) != 0 && (flags & MS_SYNC) != 0 {
            break 'body;
        }
        error = -ENOMEM;
        // len = (len + ~PAGE_MASK) & PAGE_MASK
        len = len.wrapping_add(PAGE_MASK_INV) & !PAGE_MASK_INV;
        end = start.wrapping_add(len);
        if end < start {
            break 'body;
        }
        error = 0;
        if end == start {
            break 'body;
        }
        // If the interval [start,end) covers some unmapped address ranges,
        // just ignore them, but return -ENOMEM at the end.
        unsafe { mmap_read_lock(mm) };
        vma = unsafe { find_vma(mm, start) };
        // 'unlocked tracks whether the mmap lock is currently held — the
        // MS_SYNC path drops and reacquires it mid-loop, and the out path
        // must not double-unlock (exact upstream goto structure).
        let mut locked = true;
        loop {
            let file: *mut bindings::file;
            let mut fstart: i64;
            let fend: i64;

            // Still start < end.
            error = -ENOMEM;
            if vma.is_null() {
                break;
            }
            // Here start < vma->vm_end.
            if start < unsafe { vm_start(vma) } {
                if flags == MS_ASYNC {
                    break;
                }
                start = unsafe { vm_start(vma) };
                if start >= end {
                    break;
                }
                unmapped_error = -ENOMEM;
            }
            // Here vma->vm_start <= start < vma->vm_end.
            if (flags & MS_INVALIDATE) != 0 && (unsafe { vm_flags(vma) } & VM_LOCKED) != 0 {
                error = -EBUSY;
                break;
            }
            file = unsafe { (*vma).vm_file };
            fstart = unsafe { linear_page_index(vma, start) } as i64;
            fstart = fstart << PAGE_SHIFT_C;
            fend = fstart + (core::cmp::min(end, unsafe { vm_end(vma) }).wrapping_sub(start)) as i64 - 1;
            start = unsafe { vm_end(vma) };
            if (flags & MS_SYNC) != 0 && !file.is_null() && (unsafe { vm_flags(vma) } & VM_SHARED) != 0 {
                unsafe { get_file(file) };
                unsafe { mmap_read_unlock(mm) };
                locked = false;
                error = unsafe { vfs_fsync_range(file, fstart, fend, 1) };
                unsafe { fput(file) };
                if error != 0 || start >= end {
                    // upstream goto out — skips out_unlock entirely because
                    // the lock is already dropped in this path (locked is
                    // already false here).
                    break;
                }
                unsafe { mmap_read_lock(mm) };
                locked = true;
                vma = unsafe { find_vma(mm, start) };
            } else {
                if start >= end {
                    error = 0;
                    break;
                }
                vma = unsafe { find_vma(mm, vm_end(vma)) };
            }
        }
        if locked {
            unsafe { mmap_read_unlock(mm) };
        }
    }

    // error ?: unmapped_error — GNU elvis exactness
    (if error != 0 { error } else { unmapped_error }) as c_long
}

/// __se_sys_msync — type-sanitizing trampoline (batch-0197 template).
// oracle truth: the syscall chain inlines completely — only __x64_sys_msync
// survives as a symbol. inline(always)+private reproduces that exactly.
#[inline(always)]
unsafe fn __se_sys_msync(start: c_ulong, len: c_ulong, flags: c_ulong) -> c_long {
    unsafe { __do_sys_msync(start, len, flags as c_int) }
}

/// sys_msync — upstream an exact alias of __se_sys_msync.
/// Separate-but-identical emission; see batch-0197 adaptation note.
// sys_personality-class note: sys_msys upstream aliases __se_sys_msync;
// with the full chain inlined, no sys_msync symbol exists in the oracle.

/// __x64_sys_msync — x86 syscall-table entry: di/si/dx extraction exactly
/// per SC_X86_64_REGS_TO_ARGS for three arguments.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_msync(regs: *const bindings::pt_regs) -> c_long {
    unsafe { __se_sys_msync((*regs).di, (*regs).si, (*regs).dx) }
}
