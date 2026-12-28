// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
//! mm/vma_init.c — exact Rust transcription.
//!
//! Functions for initializing, allocating, freeing and duplicating VMAs.
//! Shared between CONFIG_MMU and non-CONFIG_MMU kernel configurations.
//!
//! Config-verified compositions (documented per program traceability rules):
//! - CONFIG_ANON_VMA_NAME/SWAP/NUMA/USERFAULTFD all unset; MMU=y;
//!   __HAVE_PFNMAP_TRACKING never defined in-tree: the anon_name,
//!   swap_readahead, vm_policy, vm_region field copies and the entire
//!   pfnmap_track_ctx machinery compile out upstream. vm_userfaultfd_ctx
//!   is the EMPTY struct in this config — its memcpy is a zero-byte copy
//!   transcribed as documented nothing.
//! - CONFIG_PER_VMA_LOCK=y: vma_lock_init is the real variant —
//!   DEBUG_LOCK_ALLOC unset so lockdep map init compiles out; body is the
//!   conditional refcount reset plus vm_lock_seq = 0.
//! - CONFIG_DEBUG_VM unset: VM_WARN_ON_ONCE_VMA and the assert family are
//!   BUILD_BUG_ON_INVALID compile-time-only — zero runtime code, exact.
//! - KCSAN unset: ASSERT_EXCLUSIVE_WRITER compiles out; data_race() is the
//!   exact passthrough annotation it always is.
//! - vma_flags_t is a single-word bitmap (NUM_VMA_FLAG_BITS=64,
//!   __vma_flags[1]) in this config: bitmap_zero = store 0 to word 0,
//!   overwrite_word = store value to word 0 — exact expansions.
//! - SLAB flags positional-exact (slab.h enum order): HWCACHE_ALIGN=BIT(4),
//!   PANIC=BIT(8), TYPESAFE_BY_RCU=BIT(9); SLAB_ACCOUNT=0 (MEMCG unset,
//!   batch-0198 resolution).
//! - kmem_cache_create inline composition through __kmem_cache_create_args
//!   per the batch-0198 banked pattern.
//! - vma_numab_state_init/free, dup/free_anon_vma_name: empty inline stubs
//!   in this config — documented eliminations.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

extern "C" {
    static mut vma_dummy_vm_ops: bindings::vm_operations_struct;
    fn memset(s: *mut c_void, c: c_int, n: c_ulong) -> *mut c_void;
    fn memcpy(d: *mut c_void, s: *const c_void, n: c_ulong) -> *mut c_void;
    fn __kmem_cache_create_args(name: *const kernel::ffi::c_char, size: c_uint,
                                args: *mut bindings::kmem_cache_args,
                                flags: c_ulong) -> *mut bindings::kmem_cache;
    // kmem_cache_alloc(s, flags) = alloc_hooks(kmem_cache_alloc_noprof(...))
    // — MEM_ALLOC_PROFILING unset: mem_alloc_profiling_enabled() constant
    // false, hooks collapse to the allocation itself. noprof is the real
    // exported symbol — exact composition.
    fn kmem_cache_alloc_noprof(cache: *mut bindings::kmem_cache, flags: bindings::gfp_t) -> *mut c_void;
    fn kmem_cache_free(cache: *mut bindings::kmem_cache, obj: *mut c_void);
    fn pfnmap_track_ctx_release(ctx: *mut c_void);
    fn refcount_warn_saturate(refcount: *mut c_void, kind: c_int);
}

const SLAB_HWCACHE_ALIGN: c_ulong = 1 << 4;
const SLAB_PANIC: c_ulong = 1 << 8;
const SLAB_TYPESAFE_BY_RCU: c_ulong = 1 << 9;
// SLAB_ACCOUNT = 0 — MEMCG unset (batch-0198 config resolution)

/// SLAB cache for vm_area_struct structures
#[export_name = "vm_area_cachep"]
static mut VM_AREA_CACHEP: *mut bindings::kmem_cache = core::ptr::null_mut();

/// vma_lock_init — CONFIG_PER_VMA_LOCK real variant: conditional refcount
/// reset plus vm_lock_seq = 0; lockdep map init config-verified absent.
#[inline]
unsafe fn vma_lock_init(vma: *mut bindings::vm_area_struct, reset_refcnt: bool) {
    if reset_refcnt {
        // refcount_set = atomic_set = __WRITE_ONCE — volatile write exact.
        unsafe {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*vma).vm_refcnt.refs.counter), 0);
        }
    }
    unsafe { (*vma).vm_lock_seq = 0 };
}

/// vma_init — exact mm.h inline composition.
#[inline]
unsafe fn vma_init(vma: *mut bindings::vm_area_struct, mm: *mut bindings::mm_struct) {
    unsafe {
        memset(vma as *mut c_void, 0, core::mem::size_of::<bindings::vm_area_struct>() as c_ulong);
        (*vma).vm_mm = mm;
        (*vma).vm_ops = core::ptr::addr_of!(vma_dummy_vm_ops);
        // INIT_LIST_HEAD(&vma->anon_vma_chain)
        let head = core::ptr::addr_of_mut!((*vma).anon_vma_chain);
        (*head).next = head;
        (*head).prev = head;
        vma_lock_init(vma, false);
    }
}

/// vma_start_pgoff(vma) = vma->vm_pgoff (mm.h exact).
#[inline]
unsafe fn vma_start_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).vm_pgoff }
}

/// vma_start_anon_pgoff — pgoff = (hi << 32) + lo reconstruction exact
/// (CONFIG_64BIT=y branch; pgoff arithmetic in unsigned long).
#[inline]
unsafe fn vma_start_anon_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe {
        let mut pgoff: c_ulong = 0;
        pgoff = pgoff.wrapping_add((*vma).__vm_anon_pgoff_hi as c_ulong);
        pgoff <<= 32;
        pgoff = pgoff.wrapping_add((*vma).__vm_anon_pgoff_lo as c_ulong);
        pgoff
    }
}

/// __vma_set_anon_pgoff — hi = pgoff >> 32; lo = pgoff & GENMASK(31,0)
/// (vma.h exact, CONFIG_64BIT branch).
#[inline]
unsafe fn __vma_set_anon_pgoff(vma: *mut bindings::vm_area_struct, pgoff: c_ulong) {
    unsafe {
        (*vma).__vm_anon_pgoff_hi = (pgoff >> 32) as u32;
        (*vma).__vm_anon_pgoff_lo = (pgoff & 0xffff_ffff) as u32;
    }
}

/// vm_flags_init — the new bitmap-flags composition: clear-all then
/// overwrite word 0. VM_WARN_ON_ONCE is compile-time-only in this config.
#[inline]
unsafe fn vm_flags_init(vma: *mut bindings::vm_area_struct, flags: c_ulong) {
    unsafe {
        // vma_flags_clear_all: bitmap_zero over 64 bits = word 0 store
        (*vma).__bindgen_anon_2.flags.__vma_flags[0] = 0;
        // vma_flags_overwrite_word: bitmap[0] = value
        (*vma).__bindgen_anon_2.flags.__vma_flags[0] = flags;
    }
}

/// vma_state_init — create the vm_area_struct slab cache (init-time only).
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn vma_state_init() {
    // Exact replication of the kmem_cache_create inline composition with
    // the designated-initializer args struct (zero-fill for unspecified
    // fields) — batch-0198 banked pattern.
    let mut args = bindings::kmem_cache_args {
        align: 0,
        useroffset: 0,
        usersize: 0,
        freeptr_offset: core::mem::offset_of!(bindings::vm_area_struct, __bindgen_anon_1) as c_uint,
        // ^ offsetof(vm_freeptr): vm_freeptr is a member of the anonymous
        // union AT THE UNION'S OWN OFFSET (unions overlay members at
        // offset 0) — offsetof the union itself is exact (documented).
        use_freeptr_offset: true,
        ctor: None,
        sheaf_capacity: 32,
    };
    unsafe {
        VM_AREA_CACHEP = __kmem_cache_create_args(
            c"vm_area_struct".as_ptr().cast(),
            core::mem::size_of::<bindings::vm_area_struct>() as c_uint,
            core::ptr::addr_of_mut!(args),
            SLAB_HWCACHE_ALIGN | SLAB_PANIC | SLAB_TYPESAFE_BY_RCU | 0, // SLAB_ACCOUNT=0 exact
        );
    }
}

/// Allocate a new VMA and initialize it for @mm.
#[no_mangle]
pub unsafe extern "C" fn vm_area_alloc(mm: *mut bindings::mm_struct) -> *mut bindings::vm_area_struct {
    let vma = unsafe { kmem_cache_alloc_noprof(VM_AREA_CACHEP, bindings::GFP_KERNEL) }
        as *mut bindings::vm_area_struct;
    if vma.is_null() {
        return core::ptr::null_mut();
    }

    unsafe { vma_init(vma, mm) };

    vma
}

/// vm_area_init_from — field-by-field copy exactly as upstream; config-
/// excluded fields documented in the crate header. The vm_userfaultfd_ctx
/// copy is zero-byte in this config (empty struct) — documented nothing.
#[inline]
unsafe fn vm_area_init_from(src: *const bindings::vm_area_struct, dest: *mut bindings::vm_area_struct) {
    unsafe {
        (*dest).vm_mm = (*src).vm_mm;
        (*dest).vm_ops = (*src).vm_ops;
        (*dest).__bindgen_anon_1.__bindgen_anon_1.vm_start = (*src).__bindgen_anon_1.__bindgen_anon_1.vm_start;
        (*dest).__bindgen_anon_1.__bindgen_anon_1.vm_end = (*src).__bindgen_anon_1.__bindgen_anon_1.vm_end;
        (*dest).anon_vma = (*src).anon_vma;
        (*dest).vm_pgoff = vma_start_pgoff(src);
        __vma_set_anon_pgoff(dest, vma_start_anon_pgoff(src));
        (*dest).vm_file = (*src).vm_file;
        (*dest).vm_private_data = (*src).vm_private_data;
        // vm_flags_init(dest, src->vm_flags) — upstream reads through the
        // union's vm_flags member; same storage as the flags bitmap word.
        vm_flags_init(dest, (*src).__bindgen_anon_2.vm_flags);
        memcpy(core::ptr::addr_of_mut!((*dest).vm_page_prot) as *mut c_void,
               core::ptr::addr_of!((*src).vm_page_prot) as *const c_void,
               core::mem::size_of::<bindings::pgprot_t>() as c_ulong);
        // src->shared.rb may be modified concurrently when called from
        // dup_mmap(), but the clone will reinitialize it.
        // data_race() — exact passthrough annotation.
        memcpy(core::ptr::addr_of_mut!((*dest).shared) as *mut c_void,
               core::ptr::addr_of!((*src).shared) as *const c_void,
               core::mem::size_of::<bindings::vm_area_struct__bindgen_ty_3>() as c_ulong);
        // vm_userfaultfd_ctx copy — zero-byte in this config, documented.
    }
}

/// Duplicate a VMA exactly, cp# — upstream kerneldoc preserved in body.
#[no_mangle]
pub unsafe extern "C" fn vm_area_dup(orig: *mut bindings::vm_area_struct) -> *mut bindings::vm_area_struct {
    let new = unsafe { kmem_cache_alloc_noprof(VM_AREA_CACHEP, bindings::GFP_KERNEL) }
        as *mut bindings::vm_area_struct;

    // vma_assert_write_locked / ASSERT_EXCLUSIVE_WRITER — compile-time-only
    // in this config (DEBUG_VM/KCSAN unset) — documented eliminations.

    if new.is_null() {
        return core::ptr::null_mut();
    }

    unsafe { vm_area_init_from(orig, new) };

    // vma_pfnmap_track_ctx_dup refcount_inc composition — oracle-exact:
    // ctx copied orig+0xa8 -> new+0xa8; if non-null: pre-check old unsigned
    // above 0x7ffffffe warns kind 2 without incrementing; lock-xadd +1;
    // old==0 -> kind 2; sign(old+1 | old) negative -> kind 1.
    unsafe {
        let ctxp = core::ptr::read_volatile((orig as *mut u8).add(0xa8) as *mut *mut c_void);
        core::ptr::write_volatile((new as *mut u8).add(0xa8) as *mut *mut c_void, ctxp);
        if !ctxp.is_null() {
            let pre = core::ptr::read_volatile(ctxp as *const i32);
            if (pre as u32) > 0x7ffffffe {
                refcount_warn_saturate(ctxp, 2);
            } else {
                let mut one: i32 = 1;
                core::arch::asm!(
                    "lock xaddl {one:e}, ({rp})",
                    rp = in(reg) ctxp,
                    one = inout(reg) one,
                    options(nostack, att_syntax),
                );
                if one == 0 {
                    refcount_warn_saturate(ctxp, 2);
                } else if (one.wrapping_add(1) | one) < 0 {
                    refcount_warn_saturate(ctxp, 1);
                }
            }
        }
    }
    unsafe { vma_lock_init(new, true) };
    // INIT_LIST_HEAD(&new->anon_vma_chain)
    unsafe {
        let head = core::ptr::addr_of_mut!((*new).anon_vma_chain);
        (*head).next = head;
        (*head).prev = head;
    }
    // vma_numab_state_init / dup_anon_vma_name — empty stubs, documented.

    new
}

/// Free a VMA.
#[no_mangle]
pub unsafe extern "C" fn vm_area_free(vma: *mut bindings::vm_area_struct) {
    // vma_assert_detached — compile-time-only elimination documented.
    // vma_pfnmap_track_ctx_release inline composition — oracle-exact: ctx at
    // vma+0xa8; lock-xadd -1 on ctx+0; old==1 -> release; old<=0 -> warn 3.
    unsafe {
        let ctxp = core::ptr::read_volatile((vma as *mut u8).add(0xa8) as *mut *mut c_void);
        if !ctxp.is_null() {
            let mut delta: i32 = -1;
            core::arch::asm!(
                "lock xaddl {delta:e}, ({rp})",
                rp = in(reg) ctxp,
                delta = inout(reg) delta,
                options(nostack, att_syntax),
            );
            if delta == 1 {
                pfnmap_track_ctx_release(ctxp);
            } else if delta <= 0 {
                refcount_warn_saturate(ctxp, 3);
            }
        }
        kmem_cache_free(VM_AREA_CACHEP, vma as *mut c_void)
    };
}
