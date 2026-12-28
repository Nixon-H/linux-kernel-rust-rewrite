// SPDX-License-Identifier: GPL-2.0
//! mm/execmem.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - CONFIG_ARCH_HAS_EXECMEM_ROX=y: the mutex-protected busy/free maple-tree
//!   cache, delayed pending-free path, direct-map restoration, and ROX cache
//!   allocation machinery are all present.
//! - CONFIG_LOCKDEP is off: MTREE_INIT_EXT collapses to MTREE_INIT.  Both
//!   maple trees are 16-byte objects whose ma_flags are 0x300
//!   (MT_FLAGS_LOCK_EXTERN) and whose embedded locks/roots are zero.
//! - CONFIG_KASAN and CONFIG_KMEMLEAK compositions are absent:
//!   VM_DEFER_KMEMLEAK is zero and kasan_alloc_module_shadow is the constant
//!   zero inline, so both runtime KASAN bits compile away exactly as upstream.
//! - CONFIG_BUG is off.  WARN_ON(in_interrupt()) in execmem_free is a pure
//!   unused test and consequently emits no machine code; side-effecting WARN
//!   conditions elsewhere would still be evaluated.
//! - struct execmem_range is 0x30 bytes and execmem_info contains five ranges
//!   (0xf0 bytes).  execmem_info storage is followed immediately by the
//!   execmem_info pointer at .data..ro_after_init+0xf0.
//! - vm_struct layout is pages@0x20, nr_pages@0x30, size@0x10, flags@0x18.
//!   VM_NO_GUARD is 0x40.  PMD_SIZE is 0x200000.
//! - PAGE_KERNEL is __default_kernel_pte_mask & 0x8000000000000163;
//!   PAGE_KERNEL_EXEC is (__default_kernel_pte_mask & 0x163) zero-extended.
//! - vmalloc end uses the LA57 static-feature alternatives composition:
//!   L4 size 32<<40 versus L5 size 12800<<40, with the ALWAYS/LA57
//!   .altinstructions entries, aux boot_cpu_data probe, and annotate data.
//! - The cache static .data object is exactly 0xe0 bytes: ratelimit state
//!   @0, delayed work@0x20, clean work@0x80, cache@0xa0.  Work static data
//!   is 0x000fffffffe00000 and TIMER_ENTRY_STATIC is dead000000000300.
//! - __builtin_return_address(0) cannot be represented reliably across a
//!   Rust prologue.  Tiny exact entry trampolines capture (%rsp) before any
//!   frame is built and tail-call the Rust implementations with the caller
//!   in the next argument register; this is the same class of frame-sensitive
//!   composition for which banked kernel transcriptions use assembly.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const GFP_KERNEL_C: u32 = 0xcc0;
const GFP_KERNEL_NORETRY_C: u32 = 0x10cc0;
const GFP_VMALLOC_C: u32 = 0x2cc0;
const NUMA_NO_NODE_C: c_int = -1;
const PAGE_SIZE_C: usize = 0x1000;
const PMD_SIZE_C: usize = 0x20_0000;
const PMD_MASK_LOW_C: usize = PMD_SIZE_C - 1;
const VM_ALLOC_C: usize = 0x2;
const VM_FLUSH_RESET_PERMS_C: usize = 0x100;
const VM_ALLOW_HUGE_VMAP_C: usize = 0x400;
const VM_NO_GUARD_C: usize = 0x40;
const PAGE_KERNEL_BASE_C: usize = 0x8000_0000_0000_0163;
const PAGE_KERNEL_EXEC_MASK_C: usize = 0x163;
const EXECMEM_KASAN_SHADOW_C: u32 = 1;
const EXECMEM_ROX_CACHE_C: u32 = 2;
const EXECMEM_MODULE_DATA_C: usize = 4;
const EXECMEM_TYPE_MAX_C: usize = 5;
const PENDING_FREE_MASK_C: usize = 1 << 11;
const FREE_DELAY_C: usize = 3;
const WORK_CPU_UNBOUND_C: c_int = 2;
const MT_FLAGS_LOCK_EXTERN_C: u32 = 0x300;
const TIMER_IRQSAFE_C: u32 = 0x20_0000;
const TIMER_ENTRY_STATIC_C: usize = 0xdead000000000300usize;
const WORK_DATA_STATIC_C: i64 = 0x000f_ffff_ffe0_0000u64 as i64;

#[repr(C)]
pub struct ExecmemRange {
    start: usize,
    end: usize,
    fallback_start: usize,
    fallback_end: usize,
    pgprot: bindings::pgprot_t,
    alignment: u32,
    flags: u32,
}

#[repr(C)]
pub struct ExecmemInfo {
    ranges: [ExecmemRange; EXECMEM_TYPE_MAX_C],
}

#[repr(C)]
pub struct VmStructMirror {
    next_or_llnode: usize,
    addr: *mut c_void,
    size: usize,
    flags: usize,
    pages: *mut *mut bindings::page,
    page_order: u32,
    _pad: u32,
    nr_pages: usize,
    phys_addr: usize,
    caller: *const c_void,
    requested_size: usize,
}

#[repr(C)]
struct ExecmemCache {
    mutex: bindings::mutex,
    busy_areas: bindings::maple_tree,
    free_areas: bindings::maple_tree,
    pending_free_cnt: u32,
    _pad: u32,
}

#[repr(C, align(32))]
struct ExecmemData {
    rs: bindings::ratelimit_state,
    free_work: bindings::delayed_work,
    _pad_after_free_work: [u8; 8],
    clean_work: bindings::work_struct,
    cache: ExecmemCache,
}

#[repr(C)]
struct ExecmemRoAfter {
    default_info: ExecmemInfo,
    execmem_info: *mut ExecmemInfo,
}

const _: () = assert!(core::mem::size_of::<ExecmemRange>() == 0x30);
const _: () = assert!(core::mem::size_of::<ExecmemInfo>() == 0xf0);
const _: () = assert!(core::mem::size_of::<VmStructMirror>() == 0x50);
const _: () = assert!(core::mem::size_of::<bindings::maple_tree>() == 0x10);
const _: () = assert!(core::mem::size_of::<bindings::mutex>() == 0x18);
const _: () = assert!(core::mem::size_of::<bindings::ratelimit_state>() == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::work_struct>() == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::delayed_work>() == 0x58);
const _: () = assert!(core::mem::size_of::<ExecmemCache>() == 0x40);
const _: () = assert!(core::mem::size_of::<ExecmemData>() == 0xe0);
const _: () = assert!(core::mem::size_of::<ExecmemRoAfter>() == 0xf8);
const _: () = assert!(core::mem::size_of::<bindings::ma_state>() == 0x58);
const _: () = assert!(core::mem::offset_of!(ExecmemData, free_work) == 0x20);
const _: () = assert!(core::mem::offset_of!(ExecmemData, clean_work) == 0x80);
const _: () = assert!(core::mem::offset_of!(ExecmemData, cache) == 0xa0);
const _: () = assert!(core::mem::offset_of!(ExecmemCache, busy_areas) == 0x18);
const _: () = assert!(core::mem::offset_of!(ExecmemCache, free_areas) == 0x28);
const _: () = assert!(core::mem::offset_of!(ExecmemCache, pending_free_cnt) == 0x38);
const _: () = assert!(core::mem::offset_of!(ExecmemRoAfter, execmem_info) == 0xf0);

unsafe extern "C" {
    #[link_name = "execmem_vmalloc"]
    fn execmem_vmalloc_trampoline(
        range: *mut ExecmemRange,
        size: usize,
        pgprot: bindings::pgprot_t,
        vm_flags: c_ulong,
    ) -> *mut c_void;
    fn execmem_arch_setup() -> *mut ExecmemInfo;

    fn __vmalloc_node_range_noprof(
        size: c_ulong,
        align: c_ulong,
        start: c_ulong,
        end: c_ulong,
        gfp_mask: bindings::gfp_t,
        prot: bindings::pgprot_t,
        vm_flags: c_ulong,
        node: c_int,
        caller: *const c_void,
    ) -> *mut c_void;
    fn __get_vm_area_node(
        size: c_ulong,
        align: c_ulong,
        shift: c_ulong,
        vm_flags: c_ulong,
        start: c_ulong,
        end: c_ulong,
        node: c_int,
        gfp_mask: bindings::gfp_t,
        caller: *const c_void,
    ) -> *mut VmStructMirror;
    fn find_vm_area(addr: *const c_void) -> *mut VmStructMirror;
    fn vfree(addr: *const c_void);
    fn get_vm_area_page_order(vm: *mut VmStructMirror) -> c_uint;
    fn set_direct_map_valid_noflush(
        page: *mut bindings::page,
        nr: c_uint,
        valid: bool,
    ) -> c_int;
    fn set_memory_nx(addr: c_ulong, numpages: c_int) -> c_int;
    fn set_memory_rw(addr: c_ulong, numpages: c_int) -> c_int;
    fn set_memory_rox(addr: c_ulong, numpages: c_int) -> c_int;
    fn execmem_fill_trapping_insns(ptr: *mut c_void, size: usize);
}

// The return-address capture trampolines and the weak architecture hook.
// execmem_vmalloc is local like upstream; execmem_vmap is globally exported.
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".type execmem_vmalloc,@function",
    "execmem_vmalloc:",
    "mov (%rsp),%r8",
    "jmp execmem_vmalloc_impl",
    ".size execmem_vmalloc,.-execmem_vmalloc",
    ".globl execmem_vmap",
    ".type execmem_vmap,@function",
    "execmem_vmap:",
    "endbr64",
    "mov (%rsp),%rsi",
    "jmp execmem_vmap_impl",
    ".size execmem_vmap,.-execmem_vmap",
    ".weak execmem_arch_setup",
    ".type execmem_arch_setup,@function",
    "execmem_arch_setup:",
    "endbr64",
    "xor %eax,%eax",
    "ret",
    ".size execmem_arch_setup,.-execmem_arch_setup",
    ".hidden execmem_vmalloc_impl",
    ".hidden execmem_vmap_impl",
    ".previous",
    // default_execmem_info (0xf0 bytes) followed by the execmem_info pointer.
    // Both are zero-initialized but must live in .data..ro_after_init rather
    // than .bss, exactly as upstream's __ro_after_init static objects do.
    ".section .data..ro_after_init,\"aw\"",
    ".balign 32",
    "execmem_ro_after_storage:",
    ".zero 0xf8",
    ".type execmem_ro_after_storage,@object",
    ".size execmem_ro_after_storage,0xf8",
    ".previous",
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "execmem_fmt_alloc_warn:",
    ".byte 1",
    ".asciz \"4execmem: unable to allocate memory\\n\"",
    "execmem_fmt_invalid_crit:",
    ".byte 1",
    ".asciz \"2execmem: Invalid parameters for execmem allocator, module loading will fail\"",
    ".previous",
    ".section .rodata,\"a\"",
    ".balign 16",
    "__func__.0:",
    ".asciz \"execmem_vmalloc\"",
    ".previous",
    options(att_syntax),
);

unsafe extern "C" {
    #[link_name = "execmem_fmt_alloc_warn"]
    static fmt_alloc_warn: u8;
    #[link_name = "execmem_fmt_invalid_crit"]
    static fmt_invalid_crit: u8;
    #[link_name = "__func__.0"]
    static func_execmem_vmalloc: u8;
    #[link_name = "execmem_ro_after_storage"]
    static mut ro_after_storage: u8;
}

/// Combined .data object.  The layout and initial bytes are the upstream
/// separate static objects packed in source order exactly.
#[link_section = ".data"]
static mut EXECMEM_DATA: ExecmemData = {
    let mut rs: bindings::ratelimit_state = unsafe { core::mem::zeroed() };
    rs.interval = 1250;
    rs.burst = 10;

    let mut free_work: bindings::delayed_work = unsafe { core::mem::zeroed() };
    free_work.work.data.counter = WORK_DATA_STATIC_C;
    free_work.work.entry.next = unsafe { core::ptr::addr_of_mut!(EXECMEM_DATA.free_work.work.entry) };
    free_work.work.entry.prev = unsafe { core::ptr::addr_of_mut!(EXECMEM_DATA.free_work.work.entry) };
    free_work.work.func = Some(execmem_cache_free_slow);
    free_work.timer.entry.next = TIMER_ENTRY_STATIC_C as *mut bindings::hlist_node;
    free_work.timer.function = Some(bindings::delayed_work_timer_fn);
    free_work.timer.flags = TIMER_IRQSAFE_C;

    let mut clean_work: bindings::work_struct = unsafe { core::mem::zeroed() };
    clean_work.data.counter = WORK_DATA_STATIC_C;
    clean_work.entry.next = unsafe { core::ptr::addr_of_mut!(EXECMEM_DATA.clean_work.entry) };
    clean_work.entry.prev = unsafe { core::ptr::addr_of_mut!(EXECMEM_DATA.clean_work.entry) };
    clean_work.func = Some(execmem_cache_clean);

    let mut cache: ExecmemCache = unsafe { core::mem::zeroed() };
    cache.busy_areas.ma_flags = MT_FLAGS_LOCK_EXTERN_C;
    cache.free_areas.ma_flags = MT_FLAGS_LOCK_EXTERN_C;

    ExecmemData { rs, free_work, _pad_after_free_work: [0; 8], clean_work, cache }
};

#[inline(always)]
unsafe fn data_ptr() -> *mut ExecmemData {
    core::ptr::addr_of_mut!(EXECMEM_DATA)
}

#[inline(always)]
unsafe fn ro_after_ptr() -> *mut ExecmemRoAfter {
    core::ptr::addr_of_mut!(ro_after_storage).cast::<ExecmemRoAfter>()
}

#[inline(always)]
unsafe fn cache_ptr() -> *mut ExecmemCache {
    unsafe { core::ptr::addr_of_mut!((*data_ptr()).cache) }
}

#[inline(always)]
unsafe fn cache_mutex() -> *mut bindings::mutex {
    unsafe { core::ptr::addr_of_mut!((*cache_ptr()).mutex) }
}

#[inline(always)]
unsafe fn busy_tree() -> *mut bindings::maple_tree {
    unsafe { core::ptr::addr_of_mut!((*cache_ptr()).busy_areas) }
}

#[inline(always)]
unsafe fn free_tree() -> *mut bindings::maple_tree {
    unsafe { core::ptr::addr_of_mut!((*cache_ptr()).free_areas) }
}

#[inline(always)]
unsafe fn pending_free_cnt_ptr() -> *mut u32 {
    unsafe { core::ptr::addr_of_mut!((*cache_ptr()).pending_free_cnt) }
}

#[inline(always)]
unsafe fn delayed_work_ptr() -> *mut bindings::delayed_work {
    unsafe { core::ptr::addr_of_mut!((*data_ptr()).free_work) }
}

#[inline(always)]
unsafe fn clean_work_ptr() -> *mut bindings::work_struct {
    unsafe { core::ptr::addr_of_mut!((*data_ptr()).clean_work) }
}

#[inline(always)]
unsafe fn ratelimit_ptr() -> *mut bindings::ratelimit_state {
    unsafe { core::ptr::addr_of_mut!((*data_ptr()).rs) }
}

#[inline(always)]
unsafe fn default_info_ptr() -> *mut ExecmemInfo {
    unsafe { core::ptr::addr_of_mut!((*ro_after_ptr()).default_info) }
}

#[inline(always)]
unsafe fn execmem_info_slot() -> *mut *mut ExecmemInfo {
    unsafe { core::ptr::addr_of_mut!((*ro_after_ptr()).execmem_info) }
}

#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn execmem_info() -> *mut ExecmemInfo {
    unsafe { core::ptr::read_volatile(execmem_info_slot()) }
}

#[inline(always)]
unsafe fn execmem_range(type_: c_uint) -> *mut ExecmemRange {
    unsafe {
        core::ptr::addr_of_mut!((*execmem_info()).ranges)
            .cast::<ExecmemRange>()
            .add(type_ as usize)
    }
}

/// MA_STATE zero-fill plus macro-designated fields.
#[inline(always)]
unsafe fn ma_state_new(
    tree: *mut bindings::maple_tree,
    index: c_ulong,
    last: c_ulong,
) -> bindings::ma_state {
    let mut mas: bindings::ma_state = unsafe { core::mem::zeroed() };
    mas.tree = tree;
    mas.index = index;
    mas.last = last;
    mas.max = c_ulong::MAX;
    mas.status = bindings::maple_status_ma_start;
    mas
}

#[inline(always)]
unsafe fn mas_range_len(mas: *const bindings::ma_state) -> usize {
    unsafe { (*mas).last.wrapping_sub((*mas).index).wrapping_add(1) as usize }
}

#[inline(always)]
unsafe fn mas_set_range(mas: *mut bindings::ma_state, start: c_ulong, last: c_ulong) {
    unsafe {
        (*mas).status = bindings::maple_status_ma_start;
        (*mas).node = core::ptr::null_mut();
        (*mas).index = start;
        (*mas).last = last;
    }
}

#[inline(always)]
fn page_align(size: usize) -> usize {
    size.wrapping_add(PAGE_SIZE_C - 1) & !(PAGE_SIZE_C - 1)
}

#[inline(always)]
unsafe fn page_kernel() -> bindings::pgprot_t {
    bindings::pgprot_t {
        pgprot: (unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::__default_kernel_pte_mask)) }
            & PAGE_KERNEL_BASE_C as c_ulong),
    }
}

#[inline(always)]
unsafe fn page_kernel_exec() -> bindings::pgprot_t {
    let mask = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::__default_kernel_pte_mask)) };
    bindings::pgprot_t {
        pgprot: ((mask as u32 as usize) & PAGE_KERNEL_EXEC_MASK_C) as c_ulong,
    }
}

#[inline(always)]
unsafe fn vm_size_without_guard(vm: *mut VmStructMirror) -> usize {
    unsafe {
        if ((*vm).flags & VM_NO_GUARD_C) != 0 {
            (*vm).size
        } else {
            (*vm).size.wrapping_sub(PAGE_SIZE_C)
        }
    }
}

/// execmem_cache_add_locked().
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn execmem_cache_add_locked(ptr: *mut c_void, size: usize, gfp_mask: u32) -> c_int {
    let addr = ptr as usize;
    let mut mas = unsafe {
        ma_state_new(
            free_tree(),
            addr.wrapping_sub(1) as c_ulong,
            addr.wrapping_add(1) as c_ulong,
        )
    };
    let mas_ptr = core::ptr::addr_of_mut!(mas);
    let mut lower = addr;
    let mut upper = addr.wrapping_add(size).wrapping_sub(1);

    let area = unsafe { bindings::mas_walk(mas_ptr) };
    if !area.is_null() && unsafe { (*mas_ptr).last as usize } == addr.wrapping_sub(1) {
        lower = unsafe { (*mas_ptr).index as usize };
    }

    let area = unsafe { bindings::mas_next(mas_ptr, c_ulong::MAX) };
    if !area.is_null() && unsafe { (*mas_ptr).index as usize } == addr.wrapping_add(size) {
        upper = unsafe { (*mas_ptr).last as usize };
    }

    unsafe { mas_set_range(mas_ptr, lower as c_ulong, upper as c_ulong) };
    unsafe { bindings::mas_store_gfp(mas_ptr, lower as *mut c_void, gfp_mask) }
}

/// execmem_set_direct_map_valid().
#[inline(never)]
unsafe fn execmem_set_direct_map_valid(vm: *mut VmStructMirror, valid: bool) -> c_int {
    let nr = 1u32.wrapping_shl(unsafe { get_vm_area_page_order(vm) });
    let mut updated = 0u32;
    let mut i = 0usize;
    let mut err;

    while i < unsafe { (*vm).nr_pages } {
        let page = unsafe { core::ptr::read_volatile((*vm).pages.add(i)) };
        err = unsafe { set_direct_map_valid_noflush(page, nr, valid) };
        if err != 0 {
            let mut j = 0u32;
            while j < updated {
                let restore_page = unsafe {
                    core::ptr::read_volatile((*vm).pages.add(j as usize))
                };
                unsafe { set_direct_map_valid_noflush(restore_page, nr, !valid) };
                j = j.wrapping_add(nr);
            }
            return err;
        }
        updated = updated.wrapping_add(nr);
        i = i.wrapping_add(nr as usize);
    }
    0
}

/// execmem_force_rw().
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn execmem_force_rw(ptr: *mut c_void, size: usize) -> c_int {
    let nr = (page_align(size) >> 12) as c_int;
    let addr = ptr as c_ulong;
    let ret = unsafe { set_memory_nx(addr, nr) };
    if ret != 0 {
        return ret;
    }
    unsafe { set_memory_rw(addr, nr) }
}

/// execmem_restore_rox().
///
/// # Safety
///
/// `ptr`/`size` must describe a live execmem allocation per upstream.
#[no_mangle]
pub unsafe extern "C" fn execmem_restore_rox(ptr: *mut c_void, size: usize) -> c_int {
    let nr = (page_align(size) >> 12) as c_int;
    unsafe { set_memory_rox(ptr as c_ulong, nr) }
}

unsafe extern "C" fn execmem_cache_clean(_work: *mut bindings::work_struct) {
    let mut mas = unsafe { ma_state_new(free_tree(), 0, c_ulong::MAX) };
    let mas_ptr = core::ptr::addr_of_mut!(mas);
    unsafe { bindings::mutex_lock(cache_mutex()) };

    loop {
        let area = unsafe { bindings::mas_find(mas_ptr, c_ulong::MAX) };
        if area.is_null() {
            break;
        }
        let vm = unsafe { find_vm_area(area) };
        if vm.is_null() {
            continue;
        }
        let vm_size = unsafe { vm_size_without_guard(vm) };
        let size = unsafe { mas_range_len(mas_ptr) };
        let index = unsafe { (*mas_ptr).index as usize };
        if vm_size == size
            && (size & PMD_MASK_LOW_C) == 0
            && (index & PMD_MASK_LOW_C) == 0
        {
            let vm = unsafe { find_vm_area(area) };
            unsafe { execmem_set_direct_map_valid(vm, true) };
            unsafe { bindings::mas_store_gfp(mas_ptr, core::ptr::null_mut(), GFP_KERNEL_C) };
            unsafe { vfree(area) };
        }
    }

    unsafe { bindings::mutex_unlock(cache_mutex()) };
}

#[inline(always)]
unsafe fn within_range(range: *mut ExecmemRange, mas: *const bindings::ma_state, size: usize) -> bool {
    let addr = unsafe { (*mas).index as usize };
    let end = addr.wrapping_add(size);
    unsafe {
        if addr >= (*range).start && end < (*range).end {
            return true;
        }
        (*range).fallback_start != 0
            && addr >= (*range).fallback_start
            && end < (*range).fallback_end
    }
}

/// execmem_cache_alloc_locked().
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn execmem_cache_alloc_locked(range: *mut ExecmemRange, size: usize) -> *mut c_void {
    let mut mas_free = unsafe { ma_state_new(free_tree(), 0, c_ulong::MAX) };
    let mut mas_busy = unsafe { ma_state_new(busy_tree(), 0, c_ulong::MAX) };
    let free_ptr = core::ptr::addr_of_mut!(mas_free);
    let busy_ptr = core::ptr::addr_of_mut!(mas_busy);
    let mut area_size = 0usize;

    loop {
        let area = unsafe { bindings::mas_find(free_ptr, c_ulong::MAX) };
        if area.is_null() {
            break;
        }
        area_size = unsafe { mas_range_len(free_ptr) };
        if area_size >= size && unsafe { within_range(range, free_ptr, size) } {
            break;
        }
    }

    if area_size < size {
        return core::ptr::null_mut();
    }

    let addr = unsafe { (*free_ptr).index as usize };
    let last = unsafe { (*free_ptr).last as usize };
    let alloc_end = addr.wrapping_add(size).wrapping_sub(1);
    unsafe { mas_set_range(busy_ptr, addr as c_ulong, alloc_end as c_ulong) };
    let err = unsafe { bindings::mas_store_gfp(busy_ptr, addr as *mut c_void, GFP_KERNEL_C) };
    if err != 0 {
        return core::ptr::null_mut();
    }

    unsafe { bindings::mas_store_gfp(free_ptr, core::ptr::null_mut(), GFP_KERNEL_C) };
    if area_size > size {
        let rest = addr.wrapping_add(size);
        unsafe { mas_set_range(free_ptr, rest as c_ulong, last as c_ulong) };
        let err = unsafe { bindings::mas_store_gfp(free_ptr, rest as *mut c_void, GFP_KERNEL_C) };
        if err != 0 {
            unsafe { bindings::mas_store_gfp(busy_ptr, core::ptr::null_mut(), GFP_KERNEL_C) };
            return core::ptr::null_mut();
        }
    }
    addr as *mut c_void
}

#[inline(always)]
unsafe fn __execmem_cache_alloc(range: *mut ExecmemRange, size: usize) -> *mut c_void {
    unsafe { bindings::mutex_lock(cache_mutex()) };
    let ptr = unsafe { execmem_cache_alloc_locked(range, size) };
    unsafe { bindings::mutex_unlock(cache_mutex()) };
    ptr
}

/// Rust implementation body for execmem_vmalloc; the caller address is
/// supplied by the frameless entry trampoline in r8.
#[no_mangle]
pub unsafe extern "C" fn execmem_vmalloc_impl(
    range: *mut ExecmemRange,
    size: usize,
    pgprot: bindings::pgprot_t,
    vm_flags: c_ulong,
    caller: *const c_void,
) -> *mut c_void {
    // EXECMEM_KASAN_SHADOW only affects VM_DEFER_KMEMLEAK/KASAN shadow in
    // configurations where those constructs exist.  Both are zero/empty here.
    let _kasan = unsafe { ((*range).flags & EXECMEM_KASAN_SHADOW_C) != 0 };
    let mut start = unsafe { (*range).start };
    let mut end = unsafe { (*range).end };
    let align = unsafe { (*range).alignment as c_ulong };

    let mut p = unsafe {
        __vmalloc_node_range_noprof(
            size as c_ulong,
            align,
            start as c_ulong,
            end as c_ulong,
            GFP_VMALLOC_C,
            pgprot,
            vm_flags,
            NUMA_NO_NODE_C,
            caller,
        )
    };
    if p.is_null() && unsafe { (*range).fallback_start } != 0 {
        start = unsafe { (*range).fallback_start };
        end = unsafe { (*range).fallback_end };
        p = unsafe {
            __vmalloc_node_range_noprof(
                size as c_ulong,
                align,
                start as c_ulong,
                end as c_ulong,
                GFP_VMALLOC_C,
                pgprot,
                vm_flags,
                NUMA_NO_NODE_C,
                caller,
            )
        };
    }

    if p.is_null() {
        if unsafe {
            bindings::___ratelimit(
                ratelimit_ptr(),
                core::ptr::addr_of!(func_execmem_vmalloc).cast::<c_char>(),
            ) != 0
        } {
            unsafe {
                bindings::_printk(core::ptr::addr_of!(fmt_alloc_warn).cast::<c_char>())
            };
        }
        return core::ptr::null_mut();
    }
    p
}

/// Rust implementation body for execmem_vmap; caller is supplied by the
/// frameless exported trampoline.
#[no_mangle]
pub unsafe extern "C" fn execmem_vmap_impl(size: usize, caller: *const c_void) -> *mut VmStructMirror {
    let range = unsafe { core::ptr::addr_of_mut!((*execmem_info()).ranges[EXECMEM_MODULE_DATA_C]) };
    let mut area = unsafe {
        __get_vm_area_node(
            size as c_ulong,
            (*range).alignment as c_ulong,
            12,
            VM_ALLOC_C as c_ulong,
            (*range).start as c_ulong,
            (*range).end as c_ulong,
            NUMA_NO_NODE_C,
            GFP_KERNEL_C,
            caller,
        )
    };
    if area.is_null() && unsafe { (*range).fallback_start } != 0 {
        area = unsafe {
            __get_vm_area_node(
                size as c_ulong,
                (*range).alignment as c_ulong,
                12,
                VM_ALLOC_C as c_ulong,
                (*range).fallback_start as c_ulong,
                (*range).fallback_end as c_ulong,
                NUMA_NO_NODE_C,
                GFP_KERNEL_C,
                caller,
            )
        };
    }
    area
}

#[inline(never)]
unsafe fn execmem_cache_populate_alloc(range: *mut ExecmemRange, size: usize) -> *mut c_void {
    let vm_flags = VM_ALLOW_HUGE_VMAP_C as c_ulong;
    let mut alloc_size = size.wrapping_add(PMD_SIZE_C - 1) & !(PMD_SIZE_C - 1);
    let pgprot = unsafe { page_kernel() };
    let mut p = unsafe { execmem_vmalloc_trampoline(range, alloc_size, pgprot, vm_flags) };
    if p.is_null() {
        alloc_size = size;
        p = unsafe { execmem_vmalloc_trampoline(range, alloc_size, pgprot, vm_flags) };
    }
    if p.is_null() {
        return core::ptr::null_mut();
    }

    let vm = unsafe { find_vm_area(p) };
    if vm.is_null() {
        unsafe { vfree(p) };
        return core::ptr::null_mut();
    }

    unsafe { execmem_fill_trapping_insns(p, alloc_size) };
    let err = unsafe { set_memory_rox(p as c_ulong, (*vm).nr_pages as c_int) };
    if err != 0 {
        unsafe { vfree(p) };
        return core::ptr::null_mut();
    }

    unsafe { bindings::mutex_lock(cache_mutex()) };
    let err = unsafe { execmem_cache_add_locked(p, alloc_size, GFP_KERNEL_C) };
    if err != 0 {
        unsafe { bindings::mutex_unlock(cache_mutex()) };
        unsafe { execmem_set_direct_map_valid(vm, true) };
        unsafe { vfree(p) };
        return core::ptr::null_mut();
    }

    let p = unsafe { execmem_cache_alloc_locked(range, size) };
    unsafe { bindings::mutex_unlock(cache_mutex()) };
    p
}

#[inline(always)]
unsafe fn execmem_cache_alloc(range: *mut ExecmemRange, size: usize) -> *mut c_void {
    let p = unsafe { __execmem_cache_alloc(range, size) };
    if !p.is_null() {
        return p;
    }
    unsafe { execmem_cache_populate_alloc(range, size) }
}

/// __execmem_cache_free().
#[inline(never)]
unsafe fn __execmem_cache_free_impl(
    mas: *mut bindings::ma_state,
    ptr: *mut c_void,
    gfp_mask: u32,
) -> c_int {
    let size = unsafe { mas_range_len(mas) };
    let err = unsafe { execmem_force_rw(ptr, size) };
    if err != 0 {
        return err;
    }
    unsafe { execmem_fill_trapping_insns(ptr, size) };
    unsafe { execmem_restore_rox(ptr, size) };
    let err = unsafe { execmem_cache_add_locked(ptr, size, gfp_mask) };
    if err != 0 {
        return err;
    }
    unsafe { bindings::mas_store_gfp(mas, core::ptr::null_mut(), gfp_mask) };
    0
}

unsafe extern "C" fn execmem_cache_free_slow(_work: *mut bindings::work_struct) {
    let mut mas = unsafe { ma_state_new(busy_tree(), 0, c_ulong::MAX) };
    let mas_ptr = core::ptr::addr_of_mut!(mas);
    unsafe { bindings::mutex_lock(cache_mutex()) };

    if unsafe { core::ptr::read_volatile(pending_free_cnt_ptr()) } == 0 {
        unsafe { bindings::mutex_unlock(cache_mutex()) };
        return;
    }

    loop {
        let area = unsafe { bindings::mas_find(mas_ptr, c_ulong::MAX) };
        if area.is_null() {
            break;
        }
        if (area as usize & PENDING_FREE_MASK_C) == 0 {
            continue;
        }
        let area = (area as usize & !PENDING_FREE_MASK_C) as *mut c_void;
        if unsafe { __execmem_cache_free_impl(mas_ptr, area, GFP_KERNEL_C) } != 0 {
            continue;
        }
        unsafe {
            *pending_free_cnt_ptr() = core::ptr::read_volatile(pending_free_cnt_ptr()).wrapping_sub(1)
        };
    }

    if unsafe { core::ptr::read_volatile(pending_free_cnt_ptr()) } != 0 {
        unsafe {
            bindings::queue_delayed_work_on(
                WORK_CPU_UNBOUND_C,
                core::ptr::read_volatile(core::ptr::addr_of!(bindings::system_percpu_wq)),
                delayed_work_ptr(),
                FREE_DELAY_C as c_ulong,
            )
        };
    } else {
        unsafe {
            bindings::queue_work_on(
                WORK_CPU_UNBOUND_C,
                core::ptr::read_volatile(core::ptr::addr_of!(bindings::system_percpu_wq)),
                clean_work_ptr(),
            )
        };
    }
    unsafe { bindings::mutex_unlock(cache_mutex()) };
}

/// execmem_cache_free().
#[inline(never)]
unsafe fn execmem_cache_free(ptr: *mut c_void) -> bool {
    let addr = ptr as usize;
    let mut mas = unsafe { ma_state_new(busy_tree(), addr as c_ulong, addr as c_ulong) };
    let mas_ptr = core::ptr::addr_of_mut!(mas);
    unsafe { bindings::mutex_lock(cache_mutex()) };

    let area = unsafe { bindings::mas_walk(mas_ptr) };
    if area.is_null() {
        unsafe { bindings::mutex_unlock(cache_mutex()) };
        return false;
    }

    let err = unsafe { __execmem_cache_free_impl(mas_ptr, area, GFP_KERNEL_NORETRY_C) };
    if err != 0 {
        let pending = (area as usize | PENDING_FREE_MASK_C) as *mut c_void;
        unsafe { bindings::mas_store_gfp(mas_ptr, pending, GFP_KERNEL_C) };
        unsafe {
            *pending_free_cnt_ptr() = core::ptr::read_volatile(pending_free_cnt_ptr()).wrapping_add(1)
        };
        unsafe {
            bindings::queue_delayed_work_on(
                WORK_CPU_UNBOUND_C,
                core::ptr::read_volatile(core::ptr::addr_of!(bindings::system_percpu_wq)),
                delayed_work_ptr(),
                FREE_DELAY_C as c_ulong,
            )
        };
        unsafe { bindings::mutex_unlock(cache_mutex()) };
        return true;
    }

    unsafe {
        bindings::queue_work_on(
            WORK_CPU_UNBOUND_C,
            core::ptr::read_volatile(core::ptr::addr_of!(bindings::system_percpu_wq)),
            clean_work_ptr(),
        )
    };
    unsafe { bindings::mutex_unlock(cache_mutex()) };
    true
}

/// execmem_alloc().
///
/// # Safety
///
/// Implements the upstream allocation contract.
#[no_mangle]
pub unsafe extern "C" fn execmem_alloc(type_: c_uint, size: usize) -> *mut c_void {
    let range = unsafe { execmem_range(type_) };
    let size = page_align(size);
    let p = if unsafe { ((*range).flags & EXECMEM_ROX_CACHE_C) != 0 } {
        unsafe { execmem_cache_alloc(range, size) }
    } else {
        unsafe {
            execmem_vmalloc_trampoline(
                range,
                size,
                (*range).pgprot,
                VM_FLUSH_RESET_PERMS_C as c_ulong,
            )
        }
    };
    p
}

/// execmem_alloc_rw().
///
/// # Safety
///
/// Implements the upstream allocation contract.
#[no_mangle]
pub unsafe extern "C" fn execmem_alloc_rw(type_: c_uint, size: usize) -> *mut c_void {
    let p = unsafe { execmem_alloc(type_, size) };
    if p.is_null() {
        return core::ptr::null_mut();
    }
    let err = unsafe { execmem_force_rw(p, size) };
    if err != 0 {
        unsafe { execmem_free(p) };
        return core::ptr::null_mut();
    }
    p
}

/// execmem_free().
///
/// # Safety
///
/// `ptr` must be an allocation owned by the caller.
#[no_mangle]
pub unsafe extern "C" fn execmem_free(ptr: *mut c_void) {
    if !unsafe { execmem_cache_free(ptr) } {
        unsafe { vfree(ptr) };
    }
}

/// execmem_is_rox().
///
/// # Safety
///
/// `type_` must be a valid upstream execmem type.
#[no_mangle]
pub unsafe extern "C" fn execmem_is_rox(type_: c_uint) -> bool {
    unsafe { ((*execmem_range(type_)).flags & EXECMEM_ROX_CACHE_C) != 0 }
}

unsafe fn execmem_validate(info: *mut ExecmemInfo) -> bool {
    let r = unsafe { core::ptr::addr_of_mut!((*info).ranges[0]) };
    unsafe {
        if (*r).alignment == 0
            || (*r).start == 0
            || (*r).end == 0
            || (*r).pgprot.pgprot == 0
        {
            bindings::_printk(core::ptr::addr_of!(fmt_invalid_crit).cast::<c_char>());
            return false;
        }
    }
    true
}

unsafe fn execmem_init_missing(info: *mut ExecmemInfo) {
    let default_range = unsafe { core::ptr::addr_of_mut!((*info).ranges[0]) };
    let mut i = 1usize;
    while i < EXECMEM_TYPE_MAX_C {
        let r = unsafe { core::ptr::addr_of_mut!((*info).ranges[i]) };
        unsafe {
            if (*r).start == 0 {
                (*r).pgprot = if i == EXECMEM_MODULE_DATA_C {
                    page_kernel()
                } else {
                    (*default_range).pgprot
                };
                (*r).alignment = (*default_range).alignment;
                (*r).start = (*default_range).start;
                (*r).end = (*default_range).end;
                (*r).flags = (*default_range).flags;
                (*r).fallback_start = (*default_range).fallback_start;
                (*r).fallback_end = (*default_range).fallback_end;
            }
        }
        i += 1;
    }
}

/// Return VMALLOC_SIZE_TB << 40 using the exact static-feature alternatives
/// composition.  L4 is 32<<40; L5 is 12800<<40.
#[inline(always)]
unsafe fn vmalloc_span_bytes() -> usize {
    let out: usize;
    unsafe {
        core::arch::asm!(
            "771:",
            "jmp 6f",
            "772:",
            "# ALT: padding",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90",
            "773:",
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 771b - .",
            ".long 774f - .",
            ".4byte 117",
            ".byte 773b-771b",
            ".byte 775f-774f",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "774:",
            "jmp 81f",
            "775:",
            ".popsection",
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 771b - .",
            ".long 774f - .",
            ".4byte 528",
            ".byte 773b-771b",
            ".byte 775f-774f",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "774:",
            "775:",
            ".popsection",
            ".pushsection .altinstr_aux,\"ax\"",
            "6:",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "testb $1, boot_cpu_data+0x72(%rip)",
            "jnz 80f",
            "jmp 81f",
            ".popsection",
            "80:",
            "mov $0x19, %eax",
            "shl $0x31, %rax",
            "jmp 82f",
            "81:",
            "mov $1, %eax",
            "shl $0x2d, %rax",
            "82:",
            out("rax") out,
            options(nostack, att_syntax),
        );
    }
    out
}

/// execmem_init() — early initialization entry in .init.text.
///
/// # Safety
///
/// Init-time upstream entry point.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn execmem_init() {
    let mut info = unsafe { execmem_arch_setup() };
    if info.is_null() {
        info = unsafe { default_info_ptr() };
        unsafe { core::ptr::write_volatile(execmem_info_slot(), info) };
        let start = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::vmalloc_base)) as usize };
        let end = start.wrapping_add(unsafe { vmalloc_span_bytes() }).wrapping_sub(1);
        unsafe {
            (*info).ranges[0].start = start;
            (*info).ranges[0].end = end;
            (*info).ranges[0].pgprot = page_kernel_exec();
            (*info).ranges[0].alignment = 1;
        }
    }

    if !unsafe { execmem_validate(info) } {
        return;
    }
    unsafe { execmem_init_missing(info) };
    unsafe { core::ptr::write_volatile(execmem_info_slot(), info) };
}
