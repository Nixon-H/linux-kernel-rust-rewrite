// SPDX-License-Identifier: GPL-2.0
//! mm/mempool.c — exact Rust transcription.
//!
//! Config-verified compositions (CONFIG_KASAN off, CONFIG_KMEMLEAK off,
//! CONFIG_HIGHMEM impossible on x86_64, CONFIG_FAULT_INJECTION off,
//! CONFIG_DEBUG_FS off, CONFIG_DEBUG_VM off, CONFIG_BUG off,
//! CONFIG_PREEMPT_NONE-ish preempt composition, HZ=250):
//! - kasan_enabled() is constant false, so the early return in
//!   poison_element/check_element evaporates and the poison/check bodies
//!   are unconditional under the static key.  The empty kasan inline
//!   argument evaluations survive exactly where C demands side effects:
//!   kasan_unpoison_element's slab branch still performs the dead
//!   kmem_cache_size() call; the kmalloc/pages branches leave nothing.
//! - kmemleak_update_trace is an empty inline with side-effect-free
//!   arguments — the alloc_from_pool trace loop vanishes entirely.
//! - should_fail_ex/pr_info fault-injection composition is compiled out
//!   whole: no fail paths, no strings; mempool_faul_inject_init is the
//!   constant -ENODEV return because fault_create_debugfs_attr is the
//!   ERR_PTR(-ENODEV) stub.
//! - HIGHMEM cannot exist on x86_64, so the page-backed poison/check paths
//!   use the direct vmemmap/page_offset_base page_address composition:
//!   (element - vmemmap_base) sar 6, shl 12, + page_offset_base.
//! - BUG_ON survives as the bare x86 ud2 guard; VM_WARN_ON_ONCE/VM_BUG_ON
//!   and might_sleep/might_alloc vanish entirely.
//! - struct mempool: lock +0, min_nr +4, curr_nr +8, elements +0x10,
//!   pool_data +0x18, alloc +0x20, free +0x28, wait +0x30 (list at +0x38),
//!   total size 0x48.
//! - mempool_debug_enabled is the 4-byte static-key counter at .bss+0;
//!   the zero-sized lockdep key __key.0 lands at the same address, which
//!   is exactly what init_waitqueue_head receives as its key argument.
//! - static_branch_unlikely is the simple signed-positive counter test.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

const GFP_KERNEL_C: u32 = 0xcc0;
const GFP_NOWAIT_C: u32 = 0x2800;
const GFP_ZERO_BIT: u32 = 0x100;
const GFP_NOMEMALLOC_NORETRY_NOWARN: u32 = 0x92000;
const GFP_DIRECT_RECLAIM_IO: u32 = 0x440;
const GFP_DIRECT_RECLAIM: u32 = 0x400;
const NUMA_NO_NODE_C: c_int = -1;
const ENOMEM_C: c_int = 12;
const POISON_FREE: u8 = 0x6b;
const POISON_END: u8 = 0xa5;
const POISON_INUSE: u8 = 0x5a;
const TASK_UNINTERRUPTIBLE_C: c_int = 2;
const TASK_NORMAL_C: c_uint = 3;
const HZ_TIMEOUT: c_long = 1250; // 5 * HZ, HZ = 250.

const _: () = assert!(core::mem::size_of::<bindings::mempool>() == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, lock) == 0x0);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, min_nr) == 0x4);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, curr_nr) == 0x8);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, elements) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, pool_data) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, alloc) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, free) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::mempool, wait) == 0x30);
const _: () = assert!(core::mem::size_of::<bindings::wait_queue_head>() == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_head, head) == 0x8);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, private) == 0x8);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, func) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, entry) == 0x18);

unsafe extern "C" {
    fn _printk(fmt: *const u8, ...) -> c_int;
    fn dump_stack();
    fn kmem_cache_size(s: *mut bindings::kmem_cache) -> c_uint;
    fn kmem_cache_alloc_noprof(
        cachep: *mut bindings::kmem_cache,
        flags: c_uint,
    ) -> *mut c_void;
    fn kmem_cache_free(s: *mut bindings::kmem_cache, objp: *mut c_void);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn __kmalloc_node_noprof(size: usize, flags: c_uint, node: c_int) -> *mut c_void;
    fn __kmalloc_cache_node_noprof(
        s: *mut bindings::kmem_cache,
        gfpflags: c_uint,
        node: c_int,
        size: usize,
    ) -> *mut c_void;
    fn kfree(objp: *const c_void);
    fn alloc_pages_node_noprof(
        nid: c_int,
        gfp_mask: c_uint,
        order: c_uint,
    ) -> *mut bindings::page;
    fn __free_pages(page: *mut bindings::page, order: c_uint);
    fn __init_waitqueue_head(
        wq_head: *mut bindings::wait_queue_head,
        name: *const u8,
        key: *mut c_void,
    );
    fn prepare_to_wait(
        wq_head: *mut bindings::wait_queue_head,
        wq_entry: *mut bindings::wait_queue_entry,
        state: c_int,
    );
    fn finish_wait(
        wq_head: *mut bindings::wait_queue_head,
        wq_entry: *mut bindings::wait_queue_entry,
    );
    fn io_schedule_timeout(timeout: c_long) -> c_long;
    fn __wake_up(
        wq_head: *mut bindings::wait_queue_head,
        mode: c_uint,
        nr: c_int,
        key: *mut c_void,
    ) -> c_int;
    fn autoremove_wake_function(
        wq_entry: *mut bindings::wait_queue_entry,
        mode: c_uint,
        sync: c_int,
        key: *mut c_void,
    ) -> c_int;
    #[link_name = "kmalloc_caches"]
    static kmalloc_caches_base: u8;
    static page_offset_base: c_ulong;
    static vmemmap_base: c_ulong;
    // Defined by the global_asm .bss emission below; local there, so the
    // references resolve section-relative exactly like the pristine object.
    static mempool_debug_enabled: c_int;
}

/// x86 BUG() — unconditional bare ud2.
#[inline(always)]
unsafe fn bug() -> ! {
    unsafe {
        core::arch::asm!("ud2", options(nostack, att_syntax));
        core::hint::unreachable_unchecked()
    }
}

/// memset via rep stosb, exactly the inline composition.
#[inline(always)]
unsafe fn rep_stosb(dst: *mut c_void, value: usize, len: usize) {
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rax") value => _,
            options(nostack, att_syntax),
        );
    }
}

/// memcpy via rep movsb, exactly the inline composition.
#[inline(always)]
unsafe fn rep_movsb(dst: *mut c_void, src: *const c_void, len: usize) {
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rsi") src => _,
            options(nostack, att_syntax),
        );
    }
}

/// smp_mb() — the x86 locked stack add.
#[inline(always)]
unsafe fn smp_mb() {
    unsafe {
        core::arch::asm!(
            "lock addl $0, -4(%rsp)",
            options(nostack, att_syntax),
        );
    }
}

/// Compiler-only barrier (x86 smp_rmb/smp_wmb composition).
#[inline(always)]
unsafe fn barrier() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// Banked current-task read.
#[inline(always)]
unsafe fn current_task() -> *mut c_void {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut c_void
}

/// static_branch_unlikely(&mempool_debug_enabled) — signed-positive
/// counter read of the 4-byte static key storage.
#[inline(always)]
unsafe fn mempool_debug() -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(mempool_debug_enabled)) > 0 }
}

/// page_address() for the non-HIGHMEM composition: vmemmap subtraction,
/// arithmetic shift right by 6 (64-byte struct page), shift left by 12,
/// then add page_offset_base.
#[inline(always)]
unsafe fn page_address(page: *mut c_void) -> *mut c_void {
    unsafe {
        let vm = core::ptr::read_volatile(core::ptr::addr_of!(vmemmap_base)) as u64;
        let pob = core::ptr::read_volatile(core::ptr::addr_of!(page_offset_base)) as u64;
        let diff = (page as u64).wrapping_sub(vm) as i64;
        let pfnish = diff >> 6;
        (pfnish.wrapping_shl(12) as u64).wrapping_add(pob) as *mut c_void
    }
}

/// Exact upstream: fill size-1 bytes with POISON_FREE then mark the final
/// byte with POISON_END.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn __poison_element(element: *mut c_void, size: usize) {
    unsafe {
        rep_stosb(element, POISON_FREE as usize, size.wrapping_sub(1));
        (element as *mut u8)
            .add(size.wrapping_sub(1))
            .write_volatile(POISON_END);
    }
}

/// poison_element(): kasan_enabled() constant-false early return compiled
/// out; the alloc-function dispatch is the exact upstream chain.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn poison_element(pool: *mut bindings::mempool, element: *mut c_void) {
    unsafe {
        let alloc = cb_addr((*pool).alloc);
        if alloc == mempool_kmalloc as *const () as usize {
            __poison_element(element, (*pool).pool_data as usize);
        } else if alloc == mempool_alloc_slab as *const () as usize {
            let size = kmem_cache_size((*pool).pool_data as *mut bindings::kmem_cache);
            __poison_element(element, size as usize);
        } else if alloc == mempool_alloc_pages as *const () as usize {
            let order = (*pool).pool_data as c_long as c_int;
            let addr = page_address(element);
            __poison_element(addr, (0x1000usize).wrapping_shl(order as u32));
        }
    }
}

/// poison_error() — exact upstream report composition.  Outlined matches
/// the pristine single inlined body inside __check_element; inline(always)
/// keeps it a single composition.
#[inline(always)]
unsafe fn poison_error(
    pool: *mut bindings::mempool,
    element: *mut c_void,
    size: usize,
    byte: usize,
) {
    unsafe {
        let nr = (*pool).curr_nr;
        // start = max_t(int, byte - 8, 0); end = min_t(int, byte + 8, size)
        let start = (byte as c_long).wrapping_sub(8).max(0) as c_int;
        let end = ((byte as c_long).wrapping_add(8).min(size as c_long)) as c_int;
        _printk(core::ptr::addr_of!(str_bug_poison));
        _printk(core::ptr::addr_of!(str_pool_size), pool, size);
        let dots: *const u8 = if start > 0 {
            core::ptr::addr_of!(str_dots_space)
        } else {
            core::ptr::addr_of!(str_empty)
        };
        _printk(core::ptr::addr_of!(str_nr_at), nr, element, dots);
        let mut i = start;
        while i < end {
            let b = (element as *const u8).offset(i as isize).read_volatile();
            _printk(core::ptr::addr_of!(str_cont_hex), b as c_uint);
            i = i.wrapping_add(1);
        }
        let tail: *const u8 = if (end as usize) < size {
            core::ptr::addr_of!(str_dots)
        } else {
            core::ptr::addr_of!(str_empty)
        };
        _printk(core::ptr::addr_of!(str_cont_nl), tail);
        dump_stack();
    }
}

/// __check_element(): byte-wise poison verification then the POISON_INUSE
/// fill.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn __check_element(pool: *mut bindings::mempool, element: *mut c_void, size: usize) {
    unsafe {
        let obj = element as *mut u8;
        let mut i: usize = 0;
        while i < size {
            let exp: u8 = if i < size.wrapping_sub(1) {
                POISON_FREE
            } else {
                POISON_END
            };
            if obj.add(i).read_volatile() != exp {
                poison_error(pool, element, size, i);
                return;
            }
            i = i.wrapping_add(1);
        }
        rep_stosb(element, POISON_INUSE as usize, size);
    }
}

/// check_element() dispatch — kasan_enabled() constant false, so no early
/// return; the free-function chain is exact.
#[inline(never)]
unsafe fn check_element(pool: *mut bindings::mempool, element: *mut c_void) {
    unsafe {
        let free = fcb_addr((*pool).free);
        if free == mempool_kfree as *const () as usize {
            __check_element(pool, element, (*pool).pool_data as usize);
        } else if free == mempool_free_slab as *const () as usize {
            let size = kmem_cache_size((*pool).pool_data as *mut bindings::kmem_cache);
            __check_element(pool, element, size as usize);
        } else if free == mempool_free_pages as *const () as usize {
            let order = (*pool).pool_data as c_long as c_int;
            let addr = page_address(element);
            __check_element(pool, addr, (0x1000usize).wrapping_shl(order as u32));
        }
    }
}

/// Raw address of a possibly-null mempool alloc/free callback.
#[inline(always)]
unsafe fn cb_addr(f: bindings::mempool_alloc_t) -> usize {
    match f {
        Some(g) => g as usize,
        None => 0,
    }
}

/// Raw address of a possibly-null mempool free callback.
#[inline(always)]
unsafe fn fcb_addr(f: bindings::mempool_free_t) -> usize {
    match f {
        Some(g) => g as usize,
        None => 0,
    }
}

/// kasan_poison_element(): every kasan inline is empty and constant-true
/// with KASAN off; no side-effect-bearing argument exists, so the whole
/// composition folds to `true` with nothing surviving.
#[inline(always)]
unsafe fn kasan_poison_element(
    _pool: *mut bindings::mempool,
    _element: *mut c_void,
) -> bool {
    true
}

/// kasan_unpoison_element(): the inlines are empty, but the slab branch's
/// kmem_cache_size() argument evaluation is an observable side effect and
/// survives exactly as the dead call in the pristine object.
#[inline(always)]
unsafe fn kasan_unpoison_element(pool: *mut bindings::mempool, _element: *mut c_void) {
    unsafe {
        let alloc = cb_addr((*pool).alloc);
        if alloc == mempool_kmalloc as *const () as usize {
            // kasan_mempool_unpoison_object(element, (size_t)pool_data):
            // empty inline, side-effect-free argument — nothing survives.
        } else if alloc == mempool_alloc_slab as *const () as usize {
            // The dead kmem_cache_size() argument evaluation.
            let _ = kmem_cache_size((*pool).pool_data as *mut bindings::kmem_cache);
        } else if alloc == mempool_alloc_pages as *const () as usize {
            // kasan_mempool_unpoison_pages: empty inline — nothing survives.
        }
    }
}

/// add_element() — the __always_inline upstream helper: BUG_ON guard,
/// static-key poison, unconditional kasan true, slot store.
#[inline(always)]
unsafe fn add_element(pool: *mut bindings::mempool, element: *mut c_void) {
    unsafe {
        if (*pool).min_nr != 0 && (*pool).curr_nr >= (*pool).min_nr {
            bug();
        }
        if mempool_debug() {
            poison_element(pool, element);
        }
        if kasan_poison_element(pool, element) {
            let curr = (*pool).curr_nr;
            *(*pool).elements.add(curr as usize) = element;
            (*pool).curr_nr = curr.wrapping_add(1);
        }
    }
}

/// remove_element() — exact upstream composition including the dead slab
/// kmem_cache_size evaluation.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn remove_element(pool: *mut bindings::mempool) -> *mut c_void {
    unsafe {
        (*pool).curr_nr = (*pool).curr_nr.wrapping_sub(1);
        let element = *(*pool).elements.add((*pool).curr_nr as usize);
        if (*pool).curr_nr < 0 {
            bug();
        }
        kasan_unpoison_element(pool, element);
        if mempool_debug() {
            check_element(pool, element);
        }
        element
    }
}

/// mempool_exit — drain the pool, free the element array.
#[no_mangle]
pub unsafe extern "C" fn mempool_exit(pool: *mut bindings::mempool) {
    unsafe {
        while (*pool).curr_nr != 0 {
            let element = remove_element(pool);
            if let Some(free_fn) = (*pool).free {
                free_fn(element, (*pool).pool_data);
            }
        }
        kfree((*pool).elements as *const c_void);
        (*pool).elements = core::ptr::null_mut();
    }
}

/// mempool_destroy — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn mempool_destroy(pool: *mut bindings::mempool) {
    unsafe {
        if pool.is_null() {
            return;
        }
        mempool_exit(pool);
        kfree(pool as *const c_void);
    }
}

/// mempool_init_node — exact upstream including the signed max(1, min_nr)
/// composition, the waitqueue init with the zero-sized bss key, and the
/// kmalloc_array_node size computation.
#[no_mangle]
pub unsafe extern "C" fn mempool_init_node(
    pool: *mut bindings::mempool,
    min_nr: c_int,
    alloc_fn: bindings::mempool_alloc_t,
    free_fn: bindings::mempool_free_t,
    pool_data: *mut c_void,
    gfp_mask: c_uint,
    node_id: c_int,
) -> c_int {
    unsafe {
        // spin_lock_init: raw lock zero-store.
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*pool).lock) as *mut c_int,
            0,
        );
        (*pool).min_nr = min_nr;
        (*pool).pool_data = pool_data;
        (*pool).alloc = alloc_fn;
        (*pool).free = free_fn;
        __init_waitqueue_head(
            core::ptr::addr_of_mut!((*pool).wait),
            core::ptr::addr_of!(str_pool_wait),
            core::ptr::addr_of!(mempool_debug_enabled) as *mut c_void,
        );
        let maxn: c_int = if min_nr > 1 { min_nr } else { 1 };
        let nbytes = (maxn as i64).wrapping_shl(3) as usize;
        let elements = __kmalloc_node_noprof(nbytes, gfp_mask, node_id) as *mut *mut c_void;
        (*pool).elements = elements;
        if elements.is_null() {
            return -ENOMEM_C;
        }
        loop {
            let cur_min = if (*pool).min_nr > 1 { (*pool).min_nr } else { 1 };
            if (*pool).curr_nr >= cur_min {
                break;
            }
            let element = match (*pool).alloc {
                Some(alloc_fn) => alloc_fn(gfp_mask, (*pool).pool_data),
                None => core::ptr::null_mut(),
            };
            if element.is_null() {
                mempool_exit(pool);
                return -ENOMEM_C;
            }
            add_element(pool, element);
        }
        0
    }
}

/// mempool_init_noprof — GFP_KERNEL / NUMA_NO_NODE tail composition.
#[no_mangle]
pub unsafe extern "C" fn mempool_init_noprof(
    pool: *mut bindings::mempool,
    min_nr: c_int,
    alloc_fn: bindings::mempool_alloc_t,
    free_fn: bindings::mempool_free_t,
    pool_data: *mut c_void,
) -> c_int {
    unsafe {
        mempool_init_node(
            pool,
            min_nr,
            alloc_fn,
            free_fn,
            pool_data,
            GFP_KERNEL_C,
            NUMA_NO_NODE_C,
        )
    }
}

/// mempool_create_node_noprof — exact constant-size kmalloc cache
/// dispatch: index bit = (gfp >> 4) & 1, cache table entry at
/// kmalloc_caches + 8 + idx*0x70, gfp|__GFP_ZERO, sizeof 0x48.
#[no_mangle]
pub unsafe extern "C" fn mempool_create_node_noprof(
    min_nr: c_int,
    alloc_fn: bindings::mempool_alloc_t,
    free_fn: bindings::mempool_free_t,
    pool_data: *mut c_void,
    gfp_mask: c_uint,
    node_id: c_int,
) -> *mut bindings::mempool {
    unsafe {
        let type_idx = ((gfp_mask >> 4) & 1) as usize;
        let table = core::ptr::addr_of!(kmalloc_caches_base) as *const u8;
        let cache = (table.add(8usize.wrapping_add(type_idx.wrapping_mul(0x70))) as *const *mut bindings::kmem_cache).read();
        let pool = __kmalloc_cache_node_noprof(
            cache,
            gfp_mask | GFP_ZERO_BIT,
            node_id,
            0x48,
        ) as *mut bindings::mempool;
        if pool.is_null() {
            return core::ptr::null_mut();
        }
        if mempool_init_node(pool, min_nr, alloc_fn, free_fn, pool_data, gfp_mask, node_id) != 0 {
            kfree(pool as *const c_void);
            return core::ptr::null_mut();
        }
        pool
    }
}

/// mempool_resize — exact upstream shrink/grow composition.
#[no_mangle]
pub unsafe extern "C" fn mempool_resize(
    pool: *mut bindings::mempool,
    new_min_nr: c_int,
) -> c_int {
    unsafe {
        if new_min_nr <= 0 {
            bug();
        }
        let lock = core::ptr::addr_of_mut!((*pool).lock) as *mut bindings::raw_spinlock_t;
        let mut flags = bindings::_raw_spin_lock_irqsave(lock);
        if new_min_nr <= (*pool).min_nr {
            while new_min_nr < (*pool).curr_nr {
                let element = remove_element(pool);
                bindings::_raw_spin_unlock_irqrestore(lock, flags);
                if let Some(free_fn) = (*pool).free {
                    free_fn(element, (*pool).pool_data);
                }
                flags = bindings::_raw_spin_lock_irqsave(lock);
            }
            (*pool).min_nr = new_min_nr;
            bindings::_raw_spin_unlock_irqrestore(lock, flags);
            return 0;
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);

        // Grow the pool: kmalloc_objs(*new_elements, new_min_nr) with
        // GFP_KERNEL — plain multiply, sign-extended like the pristine.
        let nbytes = (new_min_nr as i64).wrapping_shl(3) as usize;
        let new_elements = __kmalloc_noprof(nbytes, GFP_KERNEL_C) as *mut *mut c_void;
        if new_elements.is_null() {
            return -ENOMEM_C;
        }

        flags = bindings::_raw_spin_lock_irqsave(lock);
        if new_min_nr <= (*pool).min_nr {
            // Raced, other resize will do our work.
            bindings::_raw_spin_unlock_irqrestore(lock, flags);
            kfree(new_elements as *const c_void);
            return 0;
        }
        rep_movsb(
            new_elements as *mut c_void,
            (*pool).elements as *const c_void,
            ((*pool).curr_nr as i64 as u64).wrapping_mul(8) as usize,
        );
        kfree((*pool).elements as *const c_void);
        (*pool).elements = new_elements;
        (*pool).min_nr = new_min_nr;

        while (*pool).curr_nr < (*pool).min_nr {
            bindings::_raw_spin_unlock_irqrestore(lock, flags);
            let element = match (*pool).alloc {
                Some(alloc_fn) => alloc_fn(GFP_KERNEL_C, (*pool).pool_data),
                None => core::ptr::null_mut(),
            };
            if element.is_null() {
                return 0;
            }
            flags = bindings::_raw_spin_lock_irqsave(lock);
            if (*pool).curr_nr < (*pool).min_nr {
                add_element(pool, element);
            } else {
                bindings::_raw_spin_unlock_irqrestore(lock, flags);
                if let Some(free_fn) = (*pool).free {
                    free_fn(element, (*pool).pool_data);
                }
                return 0;
            }
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
        0
    }
}

/// mempool_alloc_from_pool — exact upstream composition including the
/// unsigned curr_nr < count - allocated test and the DEFINE_WAIT sleep
/// path.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mempool_alloc_from_pool(
    pool: *mut bindings::mempool,
    elems: *mut *mut c_void,
    count: c_uint,
    allocated: c_uint,
    gfp_mask: c_uint,
) -> c_uint {
    unsafe {
        let lock = core::ptr::addr_of_mut!((*pool).lock) as *mut bindings::raw_spinlock_t;
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        if ((*pool).curr_nr as u32) < count.wrapping_sub(allocated) {
            // fail path
            if gfp_mask & GFP_DIRECT_RECLAIM != 0 {
                let mut wait: bindings::wait_queue_entry = core::mem::zeroed();
                wait.private = current_task();
                wait.func = Some(autoremove_wake_function);
                let entry_ptr = core::ptr::addr_of_mut!(wait.entry);
                wait.entry.next = entry_ptr;
                wait.entry.prev = entry_ptr;
                prepare_to_wait(
                    core::ptr::addr_of_mut!((*pool).wait),
                    core::ptr::addr_of_mut!(wait),
                    TASK_UNINTERRUPTIBLE_C,
                );
                bindings::_raw_spin_unlock_irqrestore(lock, flags);
                io_schedule_timeout(HZ_TIMEOUT);
                finish_wait(
                    core::ptr::addr_of_mut!((*pool).wait),
                    core::ptr::addr_of_mut!(wait),
                );
            } else {
                bindings::_raw_spin_unlock_irqrestore(lock, flags);
            }
            return allocated;
        }
        let mut allocated = allocated;
        while allocated < count {
            let element = remove_element(pool);
            *elems.add(allocated as usize) = element;
            allocated = allocated.wrapping_add(1);
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
        // smp_wmb() — compiler-only barrier on x86.
        barrier();
        // kmemleak_update_trace loop compiles out entirely.
        allocated
    }
}

/// mempool_adjust_gfp composition helper — the exact upstream bit math.
#[inline(always)]
unsafe fn mempool_adjust_gfp(gfp_mask: *mut c_uint) -> c_uint {
    unsafe {
        *gfp_mask |= GFP_NOMEMALLOC_NORETRY_NOWARN;
        *gfp_mask & !GFP_DIRECT_RECLAIM_IO
    }
}

/// mempool_alloc_bulk_noprof — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn mempool_alloc_bulk_noprof(
    pool: *mut bindings::mempool,
    elems: *mut *mut c_void,
    count: c_uint,
) -> c_int {
    unsafe {
        let mut gfp_mask: c_uint = GFP_KERNEL_C;
        let mut gfp_temp = mempool_adjust_gfp(core::ptr::addr_of_mut!(gfp_mask));
        let mut allocated: c_uint = 0;

        // VM_WARN_ON_ONCE/might_alloc/should_fail compositions compile out.
        loop {
            while allocated < count {
                let element = match (*pool).alloc {
                    Some(alloc_fn) => alloc_fn(gfp_temp, (*pool).pool_data),
                    None => core::ptr::null_mut(),
                };
                *elems.add(allocated as usize) = element;
                if element.is_null() {
                    // use_pool
                    allocated = mempool_alloc_from_pool(pool, elems, count, allocated, gfp_temp);
                    gfp_temp = gfp_mask;
                    break;
                }
                allocated = allocated.wrapping_add(1);
            }
            if allocated >= count {
                return 0;
            }
        }
    }
}

/// mempool_alloc_noprof — exact upstream retry composition.
#[no_mangle]
pub unsafe extern "C" fn mempool_alloc_noprof(
    pool: *mut bindings::mempool,
    gfp_mask: c_uint,
) -> *mut c_void {
    unsafe {
        let mut gfp_mask = gfp_mask;
        let mut gfp_temp = mempool_adjust_gfp(core::ptr::addr_of_mut!(gfp_mask));
        let mut element: *mut c_void;

        // VM_WARN_ON_ONCE/might_alloc/should_fail compositions compile out.
        loop {
            element = match (*pool).alloc {
                Some(alloc_fn) => alloc_fn(gfp_temp, (*pool).pool_data),
                None => core::ptr::null_mut(),
            };
            if !element.is_null() {
                break;
            }
            if mempool_alloc_from_pool(pool, core::ptr::addr_of_mut!(element), 1, 0, gfp_temp)
                == 0
            {
                if gfp_temp != gfp_mask {
                    gfp_temp = gfp_mask;
                    continue;
                }
                if gfp_mask & GFP_DIRECT_RECLAIM != 0 {
                    continue;
                }
            }
            break;
        }
        element
    }
}

/// mempool_alloc_preallocated — exact upstream GFP_NOWAIT composition.
#[no_mangle]
pub unsafe extern "C" fn mempool_alloc_preallocated(
    pool: *mut bindings::mempool,
) -> *mut c_void {
    unsafe {
        let mut element: *mut c_void = core::ptr::null_mut();
        mempool_alloc_from_pool(pool, core::ptr::addr_of_mut!(element), 1, 0, GFP_NOWAIT_C);
        element
    }
}

/// mempool_free_bulk — exact upstream including the smp_rmb composition,
/// both refill branches, and the wq_has_sleeper wake path.
#[no_mangle]
pub unsafe extern "C" fn mempool_free_bulk(
    pool: *mut bindings::mempool,
    elems: *mut *mut c_void,
    count: c_uint,
) -> c_uint {
    unsafe {
        let mut freed: c_uint = 0;
        let mut added = false;

        // smp_rmb() — compiler-only barrier on x86.
        barrier();

        let lock = core::ptr::addr_of_mut!((*pool).lock) as *mut bindings::raw_spinlock_t;
        if (core::ptr::read_volatile(core::ptr::addr_of!((*pool).curr_nr))) < (*pool).min_nr {
            let flags = bindings::_raw_spin_lock_irqsave(lock);
            while (*pool).curr_nr < (*pool).min_nr && freed < count {
                let e = *elems.add(freed as usize);
                freed = freed.wrapping_add(1);
                add_element(pool, e);
                added = true;
            }
            bindings::_raw_spin_unlock_irqrestore(lock, flags);
        } else if (*pool).min_nr == 0
            && core::ptr::read_volatile(core::ptr::addr_of!((*pool).curr_nr)) == 0
        {
            // Handle the min_nr = 0 edge case.
            let flags = bindings::_raw_spin_lock_irqsave(lock);
            if (*pool).curr_nr == 0 {
                let e = *elems.add(freed as usize);
                freed = freed.wrapping_add(1);
                add_element(pool, e);
                added = true;
            }
            bindings::_raw_spin_unlock_irqrestore(lock, flags);
        }

        if added {
            // wq_has_sleeper: smp_mb then waitqueue_active.
            smp_mb();
            let head = core::ptr::addr_of_mut!((*pool).wait.head);
            let active = core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) != head;
            if active {
                __wake_up(
                    core::ptr::addr_of_mut!((*pool).wait),
                    TASK_NORMAL_C,
                    1,
                    core::ptr::null_mut(),
                );
            }
        }
        freed
    }
}

/// mempool_free — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn mempool_free(element: *mut c_void, pool: *mut bindings::mempool) {
    unsafe {
        let mut element = element;
        if !element.is_null()
            && mempool_free_bulk(pool, core::ptr::addr_of_mut!(element), 1) == 0
        {
            if let Some(free_fn) = (*pool).free {
                free_fn(element, (*pool).pool_data);
            }
        }
    }
}

/// mempool_alloc_slab — exact upstream tail composition.  VM_BUG_ON
/// compiles out.
#[no_mangle]
pub unsafe extern "C" fn mempool_alloc_slab(gfp_mask: c_uint, pool_data: *mut c_void) -> *mut c_void {
    unsafe { kmem_cache_alloc_noprof(pool_data as *mut bindings::kmem_cache, gfp_mask) }
}

/// mempool_free_slab — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn mempool_free_slab(element: *mut c_void, pool_data: *mut c_void) {
    unsafe { kmem_cache_free(pool_data as *mut bindings::kmem_cache, element) }
}

/// mempool_kmalloc — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn mempool_kmalloc(gfp_mask: c_uint, pool_data: *mut c_void) -> *mut c_void {
    unsafe { __kmalloc_noprof(pool_data as usize, gfp_mask) }
}

/// mempool_kfree — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn mempool_kfree(element: *mut c_void, _pool_data: *mut c_void) {
    unsafe { kfree(element) }
}

/// mempool_alloc_pages — exact upstream: alloc_pages_node_noprof with the
/// zero node id and order from pool_data.
#[no_mangle]
pub unsafe extern "C" fn mempool_alloc_pages(gfp_mask: c_uint, pool_data: *mut c_void) -> *mut c_void {
    unsafe {
        let order = pool_data as c_long as c_int;
        alloc_pages_node_noprof(0, gfp_mask, order as c_uint) as *mut c_void
    }
}

/// mempool_free_pages — exact upstream.
#[no_mangle]
pub unsafe extern "C" fn mempool_free_pages(element: *mut c_void, pool_data: *mut c_void) {
    unsafe {
        let order = pool_data as c_long as c_int;
        __free_pages(element as *mut bindings::page, order as c_uint)
    }
}

// String objects referenced from the Rust code above.  They are local
// labels inside the exact .rodata.str1.1 pool emitted below; the externs
// here resolve against them at assembly time.
unsafe extern "C" {
    static str_bug_poison: u8;
    static str_pool_size: u8;
    static str_nr_at: u8;
    static str_cont_hex: u8;
    static str_cont_nl: u8;
    static str_dots_space: u8;
    static str_dots: u8;
    static str_empty: u8;
    static str_pool_wait: u8;
}

// Exact metadata emission: static key storage, string pool, init
// composition, exports, and addressable records — all in pristine order.
core::arch::global_asm!(
    // 4-byte static-key counter plus the zero-sized lockdep key at the
    // same address, exactly like the pristine .bss.
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    "mempool_debug_enabled:",
    "__key.0:",
    ".zero 4",
    ".previous",
    // late_initcall record: prel32 to the first .init.text function.
    ".section .initcall7.init,\"a\"",
    "__initcall__kmod_mempool__431_55_mempool_faul_inject_init7:",
    ".long mempool_faul_inject_init - .",
    ".previous",
    // Export records in pristine order.  alloc_bulk/free_bulk are GPL,
    // everything else plain.
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_mempool_exit:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_exit",
    "__export_symbol_mempool_destroy:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_destroy",
    "__export_symbol_mempool_init_node:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_init_node",
    "__export_symbol_mempool_init_noprof:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_init_noprof",
    "__export_symbol_mempool_create_node_noprof:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_create_node_noprof",
    "__export_symbol_mempool_resize:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_resize",
    "__export_symbol_mempool_alloc_bulk_noprof:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad mempool_alloc_bulk_noprof",
    "__export_symbol_mempool_alloc_noprof:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_alloc_noprof",
    "__export_symbol_mempool_alloc_preallocated:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_alloc_preallocated",
    "__export_symbol_mempool_free_bulk:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad mempool_free_bulk",
    "__export_symbol_mempool_free:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_free",
    "__export_symbol_mempool_alloc_slab:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_alloc_slab",
    "__export_symbol_mempool_free_slab:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_free_slab",
    "__export_symbol_mempool_kmalloc:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_kmalloc",
    "__export_symbol_mempool_kfree:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_kfree",
    "__export_symbol_mempool_alloc_pages:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_alloc_pages",
    "__export_symbol_mempool_free_pages:",
    ".asciz \"\"",
    ".balign 8",
    ".quad mempool_free_pages",
    ".previous",
    // init.text: constant -ENODEV fault init and the exact static-key
    // debug setup hook composition.
    ".section .init.text,\"ax\"",
    ".balign 16",
    ".type mempool_faul_inject_init,@function",
    "mempool_faul_inject_init:",
    "endbr64",
    "mov $0xffffffed,%eax",
    "ret",
    ".size mempool_faul_inject_init, .-mempool_faul_inject_init",
    ".balign 16",
    ".type mempool_debug_setup,@function",
    "mempool_debug_setup:",
    "endbr64",
    "movl mempool_debug_enabled(%rip),%eax",
    "testl %eax,%eax",
    "je 1f",
    "movl mempool_debug_enabled(%rip),%eax",
    "jmp 2f",
    "1:",
    "movl $1,mempool_debug_enabled(%rip)",
    "2:",
    "movl $1,%eax",
    "ret",
    ".size mempool_debug_setup, .-mempool_debug_setup",
    ".previous",
    // Exact mergeable string pool.
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "str_dots_space:",
    ".asciz \"... \"",
    "str_empty:",
    ".asciz \"\"",
    "str_dots:",
    ".asciz \"...\"",
    "str_bug_poison:",
    ".byte 1",
    ".asciz \"3BUG: mempool element poison mismatch\\n\"",
    "str_pool_size:",
    ".byte 1",
    ".asciz \"3Mempool %p size %zu\\n\"",
    "str_nr_at:",
    ".byte 1",
    ".asciz \"3 nr=%d @ %p: %s0x\"",
    "str_cont_hex:",
    ".byte 1",
    ".asciz \"c%x \"",
    "str_cont_nl:",
    ".byte 1",
    ".asciz \"c%s\\n\"",
    "str_pool_wait:",
    ".asciz \"&pool->wait\"",
    ".previous",
    // Addressable records in pristine reverse-unique-id order.
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_mempool_free_pages_461:",
    ".quad mempool_free_pages",
    "__UNIQUE_ID_addressable_mempool_alloc_pages_460:",
    ".quad mempool_alloc_pages",
    "__UNIQUE_ID_addressable_mempool_kfree_459:",
    ".quad mempool_kfree",
    "__UNIQUE_ID_addressable_mempool_kmalloc_458:",
    ".quad mempool_kmalloc",
    "__UNIQUE_ID_addressable_mempool_free_slab_457:",
    ".quad mempool_free_slab",
    "__UNIQUE_ID_addressable_mempool_alloc_slab_456:",
    ".quad mempool_alloc_slab",
    "__UNIQUE_ID_addressable_mempool_free_455:",
    ".quad mempool_free",
    "__UNIQUE_ID_addressable_mempool_free_bulk_454:",
    ".quad mempool_free_bulk",
    "__UNIQUE_ID_addressable_mempool_alloc_preallocated_451:",
    ".quad mempool_alloc_preallocated",
    "__UNIQUE_ID_addressable_mempool_alloc_noprof_450:",
    ".quad mempool_alloc_noprof",
    "__UNIQUE_ID_addressable_mempool_alloc_bulk_noprof_449:",
    ".quad mempool_alloc_bulk_noprof",
    "__UNIQUE_ID_addressable_mempool_resize_448:",
    ".quad mempool_resize",
    "__UNIQUE_ID_addressable_mempool_create_node_noprof_447:",
    ".quad mempool_create_node_noprof",
    "__UNIQUE_ID_addressable_mempool_init_noprof_446:",
    ".quad mempool_init_noprof",
    "__UNIQUE_ID_addressable_mempool_init_node_445:",
    ".quad mempool_init_node",
    "__UNIQUE_ID_addressable_mempool_destroy_438:",
    ".quad mempool_destroy",
    "__UNIQUE_ID_addressable_mempool_exit_437:",
    ".quad mempool_exit",
    "__UNIQUE_ID_addressable_mempool_faul_inject_init_432:",
    ".quad mempool_faul_inject_init",
    ".previous",
    // __setup record: str pointer, fn pointer, zero tail.
    ".section .init.setup,\"aw\"",
    ".balign 8",
    "__setup_mempool_debug_setup:",
    ".quad __setup_str_mempool_debug_setup",
    ".quad mempool_debug_setup",
    ".long 0, 0",
    ".previous",
    // Setup parameter name.
    ".section .init.rodata,\"a\"",
    "__setup_str_mempool_debug_setup:",
    ".asciz \"mempool_debug\"",
    ".previous",
    options(att_syntax),
);
