// SPDX-License-Identifier: GPL-2.0-only
//! mm/dmapool.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - CONFIG_SLUB_DEBUG_ON is off, so DMAPOOL_DEBUG poison checking is absent;
//!   the non-debug free path only applies init_on_free zeroing.
//! - CONFIG_SYSFS is off.  sysfs_emit/sysfs_emit_at are empty stubs, so
//!   pools_show retains only the mutex-protected list walk and returns zero.
//! - CONFIG_DEBUG_LIST is enabled in the pristine object through the external
//!   __list_add_valid_or_report/__list_del_entry_valid_or_report validators.
//! - want_init_on_alloc/free are static-key signed-positive loads followed by
//!   the __GFP_ZERO fallback for allocation.
//! - dma_pool is 0x80 bytes (kmalloc index 7) and dma_page is 0x20 bytes
//!   (kmalloc index 5).  device.dma_pools is at 0x148.  LIST_POISON1/2 are
//!   dead000000000100/dead000000000122.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};

const PAGE_SIZE_C: usize = 0x1000;
const INT_MAX_C: usize = 0x7fff_ffff;
const GFP_KERNEL_C: u32 = 0xcc0;
const GFP_ZERO_BIT_C: u32 = 0x100;
const GFP_KERNEL_ZERO_C: u32 = 0xdc0;
const GFP_RECLAIMABLE_BIT_C: u32 = 4;
const GFP_NOWARN_C: u32 = 0x2000;
const DMA_ATTR_NO_WARN_C: c_ulong = 0x100;
const DMA_POOL_SIZE: usize = 0x80;
const DMA_PAGE_SIZE: usize = 0x20;
const KMALLOC_TYPE_STRIDE: usize = 14;
const KMALLOC_DMA_POOL_INDEX: usize = 7;
const KMALLOC_DMA_PAGE_INDEX: usize = 5;
const LIST_POISON1: usize = 0xdead000000000100usize;
const LIST_POISON2: usize = 0xdead000000000122usize;

#[repr(C)]
struct DmaBlock {
    next_block: *mut DmaBlock,
    dma: bindings::dma_addr_t,
}

#[repr(C)]
pub struct DmaPool {
    page_list: bindings::list_head,
    lock: bindings::spinlock_t,
    next_block: *mut DmaBlock,
    nr_blocks: usize,
    nr_active: usize,
    nr_pages: usize,
    dev: *mut bindings::device,
    size: u32,
    allocation: u32,
    boundary: u32,
    node: c_int,
    name: [u8; 32],
    pools: bindings::list_head,
}

#[repr(C)]
struct DmaPage {
    page_list: bindings::list_head,
    vaddr: *mut c_void,
    dma: bindings::dma_addr_t,
}

const _: () = assert!(core::mem::size_of::<DmaPool>() == 0x80);
const _: () = assert!(core::mem::size_of::<DmaPage>() == 0x20);
const _: () = assert!(core::mem::size_of::<DmaBlock>() == 0x10);
const _: () = assert!(core::mem::offset_of!(DmaPool, lock) == 0x10);
const _: () = assert!(core::mem::offset_of!(DmaPool, next_block) == 0x18);
const _: () = assert!(core::mem::offset_of!(DmaPool, nr_blocks) == 0x20);
const _: () = assert!(core::mem::offset_of!(DmaPool, nr_active) == 0x28);
const _: () = assert!(core::mem::offset_of!(DmaPool, nr_pages) == 0x30);
const _: () = assert!(core::mem::offset_of!(DmaPool, dev) == 0x38);
const _: () = assert!(core::mem::offset_of!(DmaPool, size) == 0x40);
const _: () = assert!(core::mem::offset_of!(DmaPool, allocation) == 0x44);
const _: () = assert!(core::mem::offset_of!(DmaPool, boundary) == 0x48);
const _: () = assert!(core::mem::offset_of!(DmaPool, node) == 0x4c);
const _: () = assert!(core::mem::offset_of!(DmaPool, name) == 0x50);
const _: () = assert!(core::mem::offset_of!(DmaPool, pools) == 0x70);
const _: () = assert!(core::mem::offset_of!(DmaPage, vaddr) == 0x10);
const _: () = assert!(core::mem::offset_of!(DmaPage, dma) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::device, dma_pools) == 0x148);
const _: () = assert!(core::mem::size_of::<bindings::mutex>() == 0x18);

unsafe extern "C" {
    #[link_name = "pools_reg_lock"]
    static mut pools_reg_lock_storage: bindings::mutex;
    #[link_name = "pools_lock"]
    static mut pools_lock_storage: bindings::mutex;
    #[link_name = "dev_attr_pools"]
    static dev_attr_pools_storage: u8;
    #[link_name = "__func__.0"]
    static func_dma_pool_destroy: u8;
    #[link_name = "dmapool_func_dmam_pool_release"]
    static func_dmam_pool_release: u8;
    #[link_name = "dmapool_fmt_busy"]
    static fmt_busy: u8;

    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn mutex_lock(lock: *mut bindings::mutex);
    fn mutex_unlock(lock: *mut bindings::mutex);
    fn device_create_file(
        dev: *mut bindings::device,
        attr: *const bindings::device_attribute,
    ) -> c_int;
    fn device_remove_file(dev: *mut bindings::device, attr: *const bindings::device_attribute);
    fn _dev_err(dev: *const bindings::device, fmt: *const c_char, ...);
}

// Static mutexes, device attribute, strings, and the CONFIG_SYSFS-disabled
// pools_show composition.  The labels are file-local exactly like upstream.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    "pools_reg_lock:",
    ".zero 24",
    ".balign 16",
    "pools_lock:",
    ".zero 24",
    ".previous",
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "dmapool_func_dmam_pool_release:",
    ".asciz \"dmam_pool_release\"",
    "dmapool_fmt_busy:",
    ".asciz \"%s %s busy\\n\"",
    "dmapool_str_pools:",
    ".asciz \"pools\"",
    ".previous",
    ".section .rodata,\"a\"",
    ".balign 16",
    "__func__.0:",
    ".asciz \"dma_pool_destroy\"",
    ".previous",
    ".section .text,\"ax\",@progbits",
    ".type pools_show,@function",
    "pools_show:",
    "endbr64",
    "push %rbx",
    "mov %rdi,%rbx",
    "mov $pools_lock,%rdi",
    "add $0x148,%rbx",
    "call mutex_lock",
    "mov (%rbx),%rax",
    "sub $0x70,%rax",
    "1:",
    "lea 0x70(%rax),%rdx",
    "cmp %rdx,%rbx",
    "je 2f",
    "mov 0x70(%rax),%rax",
    "sub $0x70,%rax",
    "jmp 1b",
    "2:",
    "mov $pools_lock,%rdi",
    "call mutex_unlock",
    "xor %eax,%eax",
    "pop %rbx",
    "ret",
    ".size pools_show,.-pools_show",
    ".previous",
    ".section .data,\"aw\"",
    ".balign 32",
    "dev_attr_pools:",
    ".quad .rodata.str1.1+0x1e",
    ".short 292",
    ".zero 6",
    ".quad pools_show",
    ".zero 8",
    ".previous",
    options(att_syntax),
);

#[inline(always)]
unsafe fn pools_reg_lock_ptr() -> *mut bindings::mutex {
    core::ptr::addr_of_mut!(pools_reg_lock_storage)
}

#[inline(always)]
unsafe fn pools_lock_ptr() -> *mut bindings::mutex {
    core::ptr::addr_of_mut!(pools_lock_storage)
}

/// Byte REP STOS fill, matching the inlined dynamic memset composition.
#[inline(always)]
unsafe fn memset_zero_rep(dst: *mut u8, len: usize) {
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rax") 0usize => _,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn init_list_head(head: *mut bindings::list_head) {
    unsafe {
        (*head).next = head;
        (*head).prev = head;
    }
}

#[inline(always)]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

#[inline(always)]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    let next = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) };
    if unsafe { __list_add_valid_or_report(new, head, next) } {
        unsafe {
            (*next).prev = new;
            (*new).next = next;
            (*new).prev = head;
            (*head).next = new;
        }
    }
}

#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __list_del_entry(entry: *mut bindings::list_head) {
    if unsafe { __list_del_entry_valid_or_report(entry) } {
        let next = unsafe { (*entry).next };
        let prev = unsafe { (*entry).prev };
        unsafe {
            (*next).prev = prev;
            (*prev).next = next;
        }
    }
    unsafe {
        (*entry).next = LIST_POISON1 as *mut bindings::list_head;
        (*entry).prev = LIST_POISON2 as *mut bindings::list_head;
    }
}

#[inline(always)]
unsafe fn kmalloc_cache(index: usize, flags: u32) -> *mut bindings::kmem_cache {
    let cache_type = ((flags >> GFP_RECLAIMABLE_BIT_C) & 1) as usize;
    let base = core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut bindings::kmem_cache;
    unsafe {
        core::ptr::read_volatile(
            base.add(cache_type.wrapping_mul(KMALLOC_TYPE_STRIDE).wrapping_add(index)),
        )
    }
}

#[inline(always)]
unsafe fn kzalloc_dma_pool(node: c_int) -> *mut DmaPool {
    let cache = unsafe { kmalloc_cache(KMALLOC_DMA_POOL_INDEX, GFP_KERNEL_ZERO_C) };
    unsafe {
        bindings::__kmalloc_cache_node_noprof(cache, GFP_KERNEL_ZERO_C, node, DMA_POOL_SIZE)
            .cast::<DmaPool>()
    }
}

#[inline(always)]
unsafe fn kmalloc_dma_page(flags: u32, node: c_int) -> *mut DmaPage {
    let cache = unsafe { kmalloc_cache(KMALLOC_DMA_PAGE_INDEX, flags) };
    unsafe {
        bindings::__kmalloc_cache_node_noprof(cache, flags, node, DMA_PAGE_SIZE).cast::<DmaPage>()
    }
}

#[inline(always)]
unsafe fn static_key_positive(key: *const bindings::static_key_false) -> bool {
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*key).key.enabled.counter)) > 0
    }
}

#[inline(always)]
unsafe fn want_init_on_alloc(flags: u32) -> bool {
    (unsafe { static_key_positive(core::ptr::addr_of!(bindings::init_on_alloc)) })
        || (flags & GFP_ZERO_BIT_C) != 0
}

#[inline(always)]
unsafe fn want_init_on_free() -> bool {
    unsafe { static_key_positive(core::ptr::addr_of!(bindings::init_on_free)) }
}

#[inline(always)]
unsafe fn pool_block_pop(pool: *mut DmaPool) -> *mut DmaBlock {
    let block = unsafe { (*pool).next_block };
    if !block.is_null() {
        unsafe {
            (*pool).next_block = (*block).next_block;
            (*pool).nr_active = (*pool).nr_active.wrapping_add(1);
        }
    }
    block
}

#[inline(always)]
unsafe fn pool_block_push(pool: *mut DmaPool, block: *mut DmaBlock, dma: bindings::dma_addr_t) {
    unsafe {
        (*block).dma = dma;
        (*block).next_block = (*pool).next_block;
        (*pool).next_block = block;
    }
}

/// dma_pool_create_node().
///
/// # Safety
///
/// Implements the upstream exported allocator contract.
#[no_mangle]
pub unsafe extern "C" fn dma_pool_create_node(
    name: *const c_char,
    dev: *mut bindings::device,
    mut size: usize,
    mut align: usize,
    mut boundary: usize,
    node: c_int,
) -> *mut DmaPool {
    if dev.is_null() {
        return core::ptr::null_mut();
    }

    if align == 0 {
        align = 1;
    } else if (align & align.wrapping_sub(1)) != 0 {
        return core::ptr::null_mut();
    }

    if size == 0 || size > INT_MAX_C {
        return core::ptr::null_mut();
    }
    if size < core::mem::size_of::<DmaBlock>() {
        size = core::mem::size_of::<DmaBlock>();
    }

    size = size.wrapping_add(align).wrapping_sub(1) & align.wrapping_neg();
    let allocation = if size > PAGE_SIZE_C { size } else { PAGE_SIZE_C };

    if boundary == 0 {
        boundary = allocation;
    } else if boundary < size || (boundary & boundary.wrapping_sub(1)) != 0 {
        return core::ptr::null_mut();
    }
    boundary = core::cmp::min(boundary, allocation);

    let pool = unsafe { kzalloc_dma_pool(node) };
    if pool.is_null() {
        return pool;
    }

    unsafe {
        bindings::sized_strscpy(
            core::ptr::addr_of_mut!((*pool).name).cast::<c_char>(),
            name,
            32,
        );
        (*pool).dev = dev;
        init_list_head(core::ptr::addr_of_mut!((*pool).page_list));
        core::ptr::write(core::ptr::addr_of_mut!((*pool).lock), core::mem::zeroed());
        (*pool).size = size as u32;
        (*pool).boundary = boundary as u32;
        (*pool).allocation = allocation as u32;
        (*pool).node = node;
        init_list_head(core::ptr::addr_of_mut!((*pool).pools));

        mutex_lock(pools_reg_lock_ptr());
        mutex_lock(pools_lock_ptr());
        let dev_pools = core::ptr::addr_of_mut!((*dev).dma_pools);
        let empty = list_empty(dev_pools);
        list_add(core::ptr::addr_of_mut!((*pool).pools), dev_pools);
        mutex_unlock(pools_lock_ptr());

        if empty {
            let err = device_create_file(
                dev,
                core::ptr::addr_of!(dev_attr_pools_storage).cast::<bindings::device_attribute>(),
            );
            if err != 0 {
                mutex_lock(pools_lock_ptr());
                __list_del_entry(core::ptr::addr_of_mut!((*pool).pools));
                mutex_unlock(pools_lock_ptr());
                mutex_unlock(pools_reg_lock_ptr());
                bindings::kfree(pool.cast::<c_void>());
                return core::ptr::null_mut();
            }
        }
        mutex_unlock(pools_reg_lock_ptr());
    }
    pool
}

#[inline(always)]
unsafe fn pool_initialise_page(pool: *mut DmaPool, page: *mut DmaPage) {
    let mut next_boundary = unsafe { (*pool).boundary };
    let mut offset = 0u32;
    let mut first: *mut DmaBlock = core::ptr::null_mut();
    let mut last: *mut DmaBlock = core::ptr::null_mut();

    while offset.wrapping_add(unsafe { (*pool).size }) <= unsafe { (*pool).allocation } {
        if offset.wrapping_add(unsafe { (*pool).size }) > next_boundary {
            offset = next_boundary;
            next_boundary = next_boundary.wrapping_add(unsafe { (*pool).boundary });
            continue;
        }

        let block = (unsafe { (*page).vaddr } as usize).wrapping_add(offset as usize) as *mut DmaBlock;
        unsafe {
            (*block).dma = (*page).dma.wrapping_add(offset as u64);
            (*block).next_block = core::ptr::null_mut();
            if !last.is_null() {
                (*last).next_block = block;
            } else {
                first = block;
            }
        }
        last = block;
        offset = offset.wrapping_add(unsafe { (*pool).size });
        unsafe { (*pool).nr_blocks = (*pool).nr_blocks.wrapping_add(1) };
    }

    unsafe {
        (*last).next_block = (*pool).next_block;
        (*pool).next_block = first;
        list_add(
            core::ptr::addr_of_mut!((*page).page_list),
            core::ptr::addr_of_mut!((*pool).page_list),
        );
        (*pool).nr_pages = (*pool).nr_pages.wrapping_add(1);
    }
}

#[inline(always)]
unsafe fn pool_alloc_page(pool: *mut DmaPool, mem_flags: u32) -> *mut DmaPage {
    let page = unsafe { kmalloc_dma_page(mem_flags, (*pool).node) };
    if page.is_null() {
        return core::ptr::null_mut();
    }

    let attrs = if (mem_flags & GFP_NOWARN_C) != 0 { DMA_ATTR_NO_WARN_C } else { 0 };
    let vaddr = unsafe {
        bindings::dma_alloc_attrs(
            (*pool).dev,
            (*pool).allocation as usize,
            core::ptr::addr_of_mut!((*page).dma),
            mem_flags,
            attrs,
        )
    };
    unsafe { (*page).vaddr = vaddr };
    if vaddr.is_null() {
        unsafe { bindings::kfree(page.cast::<c_void>()) };
        return core::ptr::null_mut();
    }
    page
}

/// dma_pool_destroy().
///
/// # Safety
///
/// `pool` must satisfy the upstream lifetime/quiescence contract or be NULL.
#[no_mangle]
pub unsafe extern "C" fn dma_pool_destroy(pool: *mut DmaPool) {
    if pool.is_null() {
        return;
    }

    unsafe {
        mutex_lock(pools_reg_lock_ptr());
        mutex_lock(pools_lock_ptr());
        __list_del_entry(core::ptr::addr_of_mut!((*pool).pools));
        let dev = (*pool).dev;
        let dev_pools = core::ptr::addr_of_mut!((*dev).dma_pools);
        let empty = list_empty(dev_pools);
        mutex_unlock(pools_lock_ptr());
        if empty {
            device_remove_file(
                dev,
                core::ptr::addr_of!(dev_attr_pools_storage).cast::<bindings::device_attribute>(),
            );
        }
        mutex_unlock(pools_reg_lock_ptr());

        let busy = (*pool).nr_active != 0;
        if busy {
            _dev_err(
                dev,
                core::ptr::addr_of!(fmt_busy).cast::<c_char>(),
                core::ptr::addr_of!(func_dma_pool_destroy).cast::<c_char>(),
                core::ptr::addr_of!((*pool).name).cast::<c_char>(),
            );
        }

        let head = core::ptr::addr_of_mut!((*pool).page_list);
        let mut entry = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        while entry != head {
            let next_entry = core::ptr::read_volatile(core::ptr::addr_of!((*entry).next));
            let page = entry.cast::<DmaPage>();
            if !busy {
                bindings::dma_free_attrs(
                    (*pool).dev,
                    (*pool).allocation as usize,
                    (*page).vaddr,
                    (*page).dma,
                    0,
                );
            }
            __list_del_entry(entry);
            bindings::kfree(page.cast::<c_void>());
            entry = next_entry;
        }

        bindings::kfree(pool.cast::<c_void>());
    }
}

/// dma_pool_alloc().
///
/// # Safety
///
/// Implements the upstream exported allocator contract.
#[no_mangle]
pub unsafe extern "C" fn dma_pool_alloc(
    pool: *mut DmaPool,
    mem_flags: u32,
    handle: *mut bindings::dma_addr_t,
) -> *mut c_void {
    unsafe {
        let lock = core::ptr::addr_of_mut!((*pool).lock).cast::<bindings::raw_spinlock_t>();
        let mut flags = bindings::_raw_spin_lock_irqsave(lock);
        let mut block = pool_block_pop(pool);
        if block.is_null() {
            bindings::_raw_spin_unlock_irqrestore(lock, flags);
            let page_flags = mem_flags & !GFP_ZERO_BIT_C;
            let page = pool_alloc_page(pool, page_flags);
            if page.is_null() {
                return core::ptr::null_mut();
            }
            flags = bindings::_raw_spin_lock_irqsave(lock);
            pool_initialise_page(pool, page);
            block = pool_block_pop(pool);
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);

        *handle = (*block).dma;
        if want_init_on_alloc(mem_flags) {
            memset_zero_rep(block.cast::<u8>(), (*pool).size as usize);
        }
        block.cast::<c_void>()
    }
}

/// dma_pool_free().
///
/// # Safety
///
/// `vaddr`/`dma` must name a live block from `pool` per the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn dma_pool_free(
    pool: *mut DmaPool,
    vaddr: *mut c_void,
    dma: bindings::dma_addr_t,
) {
    unsafe {
        let block = vaddr.cast::<DmaBlock>();
        let lock = core::ptr::addr_of_mut!((*pool).lock).cast::<bindings::raw_spinlock_t>();
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        if want_init_on_free() {
            memset_zero_rep(vaddr.cast::<u8>(), (*pool).size as usize);
        }
        pool_block_push(pool, block, dma);
        (*pool).nr_active = (*pool).nr_active.wrapping_sub(1);
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn dmam_pool_release(_dev: *mut bindings::device, res: *mut c_void) {
    let pool = unsafe { *(res.cast::<*mut DmaPool>()) };
    unsafe { dma_pool_destroy(pool) };
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn dmam_pool_match(
    _dev: *mut bindings::device,
    res: *mut c_void,
    match_data: *mut c_void,
) -> c_int {
    let pool = unsafe { *(res.cast::<*mut DmaPool>()) };
    (pool == match_data.cast::<DmaPool>()) as c_int
}

/// dmam_pool_create().
///
/// # Safety
///
/// Implements the upstream managed-pool contract.
#[no_mangle]
pub unsafe extern "C" fn dmam_pool_create(
    name: *const c_char,
    dev: *mut bindings::device,
    size: usize,
    align: usize,
    allocation: usize,
) -> *mut DmaPool {
    let ptr = unsafe {
        bindings::__devres_alloc_node(
            Some(dmam_pool_release),
            core::mem::size_of::<*mut DmaPool>(),
            GFP_KERNEL_C,
            -1,
            core::ptr::addr_of!(func_dmam_pool_release).cast::<c_char>(),
        )
        .cast::<*mut DmaPool>()
    };
    if ptr.is_null() {
        return core::ptr::null_mut();
    }

    let pool = unsafe { dma_pool_create_node(name, dev, size, align, allocation, -1) };
    unsafe { *ptr = pool };
    if !pool.is_null() {
        unsafe { bindings::devres_add(dev, ptr.cast::<c_void>()) };
    } else {
        unsafe { bindings::devres_free(ptr.cast::<c_void>()) };
    }
    pool
}

/// dmam_pool_destroy().
///
/// # Safety
///
/// `pool` must be a live managed pool.
#[no_mangle]
pub unsafe extern "C" fn dmam_pool_destroy(pool: *mut DmaPool) {
    unsafe {
        bindings::devres_release(
            (*pool).dev,
            Some(dmam_pool_release),
            Some(dmam_pool_match),
            pool.cast::<c_void>(),
        );
    }
}

// Six plain exports in pristine source order, then reverse-order addressable
// entries retaining the upstream unique-id numbers.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    ".balign 8",
    "__export_symbol_dma_pool_create_node:",
    ".zero 8",
    ".quad dma_pool_create_node",
    "__export_symbol_dma_pool_destroy:",
    ".zero 8",
    ".quad dma_pool_destroy",
    "__export_symbol_dma_pool_alloc:",
    ".zero 8",
    ".quad dma_pool_alloc",
    "__export_symbol_dma_pool_free:",
    ".zero 8",
    ".quad dma_pool_free",
    "__export_symbol_dmam_pool_create:",
    ".zero 8",
    ".quad dmam_pool_create",
    "__export_symbol_dmam_pool_destroy:",
    ".zero 8",
    ".quad dmam_pool_destroy",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_dmam_pool_destroy_361:",
    ".quad dmam_pool_destroy",
    "__UNIQUE_ID_addressable_dmam_pool_create_360:",
    ".quad dmam_pool_create",
    "__UNIQUE_ID_addressable_dma_pool_free_359:",
    ".quad dma_pool_free",
    "__UNIQUE_ID_addressable_dma_pool_alloc_358:",
    ".quad dma_pool_alloc",
    "__UNIQUE_ID_addressable_dma_pool_destroy_357:",
    ".quad dma_pool_destroy",
    "__UNIQUE_ID_addressable_dma_pool_create_node_356:",
    ".quad dma_pool_create_node",
    ".previous",
    options(att_syntax),
);
