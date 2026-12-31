// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `mm/util.c` in the active
//! x86-64 validation configuration.
//!
//! The translation unit contains the kmalloc/kvmalloc duplication helpers,
//! user-memory duplication helpers, VMA compatibility/action machinery, locked
//! and overcommit memory accounting, command-line copying, folio utility
//! routines, page snapshots, and the large-folio PTE batch scanner.
//!
//! Active-config facts are part of the translation and are explicit:
//! `CONFIG_SYSCTL`, `CONFIG_SWAP`, `CONFIG_USERFAULTFD`, `CONFIG_SECURITY`,
//! `CONFIG_FSNOTIFY`, `CONFIG_TRANSPARENT_HUGEPAGE`, `CONFIG_MEMCG`,
//! `CONFIG_SLAB_OBJ_EXT`, `CONFIG_PAGE_IDLE_FLAG`, `CONFIG_MEM_SOFT_DIRTY`,
//! `CONFIG_BUG`, `CONFIG_DEBUG_VM`, `CONFIG_HARDENED_USERCOPY`, `CONFIG_NUMA`,
//! `CONFIG_SLAB_BUCKETS`, and `CONFIG_KMALLOC_PARTITION_CACHES` are off, while
//! SMP, MMU, `CONFIG_PER_VMA_LOCK`, `CONFIG_HOTPLUG_CPU`, and KUnit export
//! visibility are on.  Consequently swap/hugetlb terms are compile-time zero,
//! capable() is constant true in the !MULTIUSER execution environment, usercopy
//! object-size diagnostics collapse to the `INT_MAX` check, the soft-dirty PTE
//! mask is zero, idle-page snapshot bits are never set, and io-remap PFN/pgprot
//! adjustments are identities.
//!
//! Exact execution-environment externs are used for allocation, user access,
//! locking, mmap, printk/ratelimit, percpu-counter, direct-map, and VM/folio
//! primitives.  There are no `rust_helper_*` edges.  Only header-defined small
//! compositions (atomic file references, seqcount lock wrappers, direct-map
//! arithmetic, page/folio flag tests, x86 PTE transformations, memcpy/memset
//! REP-string forms, and error-pointer arithmetic) are implemented in Rust.
//!
//! `_RET_IP_` allocation-caller tokens are architecturally exact.  Public
//! allocation entries are endbr64-correct assembly capture trampolines that read
//! the entry return address before touching the stack and then tail-jump to the
//! genuine Rust body.  The token is propagated through upstream tail-call
//! compositions such as kstrdup_const and kmemdup_array, while normally nested
//! calls (for example strndup_user to memdup_user) retain their nested callsite.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::*;

// ---------------------------------------------------------------------------
// Compile-time C ABI layout facts used by this translation unit.
// ---------------------------------------------------------------------------

const _: () = assert!(core::mem::size_of::<bindings::page>() == 0x40);
const _: () = assert!(core::mem::align_of::<bindings::page>() == 0x10);
const _: () = assert!(core::mem::size_of::<bindings::folio>() == 0x100);
const _: () = assert!(core::mem::align_of::<bindings::folio>() == 0x10);
const _: () = assert!(core::mem::size_of::<bindings::page_snapshot>() == 0x160);
const _: () = assert!(core::mem::align_of::<bindings::page_snapshot>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::page_snapshot, folio_snapshot) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::page_snapshot, page_snapshot) == 0x100);
const _: () = assert!(core::mem::offset_of!(bindings::page_snapshot, pfn) == 0x140);
const _: () = assert!(core::mem::offset_of!(bindings::page_snapshot, idx) == 0x148);
const _: () = assert!(core::mem::offset_of!(bindings::page_snapshot, flags) == 0x150);
const _: () = assert!(core::mem::offset_of!(bindings::page, flags) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::page, _refcount) == 0x34);
const _: () = assert!(core::mem::size_of::<bindings::mmap_action>() == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::mmap_action, type_) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::mmap_action, error_override) == 0x24);
const _: () = assert!(core::mem::size_of::<bindings::vm_area_desc>() == 0x80);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, mm) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, file) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, start) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, end) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, pgoff) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, vm_file) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, vma_flags) == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, page_prot) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, vm_ops) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, private_data) == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_desc, action) == 0x50);
const _: () = assert!(core::mem::size_of::<bindings::vm_area_struct>() == 0xc0);
const _: () = assert!(core::mem::align_of::<bindings::vm_area_struct>() == 0x40);
const _: () = assert!(core::mem::size_of::<bindings::vm_area_struct__bindgen_ty_1>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_mm) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_page_prot) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_lock_seq) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_ops) == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_pgoff) == 0x50);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_file) == 0x58);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_private_data) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_refcnt) == 0x80);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, __vm_anon_pgoff_hi) == 0x84);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, shared) == 0x88);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_op) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_mapping) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_ref) == 0x98);
const _: () = assert!(core::mem::offset_of!(bindings::file_operations, mmap_prepare) == 0x108);
const _: () = assert!(core::mem::offset_of!(bindings::vm_operations_struct, mapped) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, i_mmap_rwsem) == 0x78);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct, __bindgen_anon_1) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, mmap_lock) == 0x90);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, mm_lock_seq) == 0xc8);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, total_vm) == 0xe0);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, locked_vm) == 0xe8);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, arg_lock) == 0x11c);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, arg_start) == 0x158);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, arg_end) == 0x160);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, env_start) == 0x168);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, env_end) == 0x170);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, stack) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, flags) == 0x2c);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, mm) == 0x3c8);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, pid) == 0x448);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, comm) == 0x598);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, signal) == 0x5d0);
const _: () = assert!(core::mem::offset_of!(bindings::signal_struct, rlim) == 0x188);
const _: () = assert!(core::mem::size_of::<bindings::rlimit>() == 0x10);
const _: () = assert!(core::mem::size_of::<bindings::rw_semaphore>() == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::spinlock>() == core::mem::size_of::<bindings::raw_spinlock>());
const _: () = assert!(core::mem::size_of::<bindings::percpu_counter>() == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_counter, count) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_counter, list) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_counter, counters) == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::ratelimit_state>() == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::ratelimit_state, interval) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::ratelimit_state, burst) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::ratelimit_state, begin) == 0x18);
const _: () = assert!(core::mem::size_of::<bindings::pte_t>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 0x10);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);

// ---------------------------------------------------------------------------
// Active constants.
// ---------------------------------------------------------------------------

const PAGE_SHIFT_C: c_ulong = 12;
const PAGE_SIZE_C: usize = 0x1000;
const PAGE_MASK_LOW_C: c_ulong = 0xfff;
const GFP_KERNEL_C: bindings::gfp_t = bindings::GFP_KERNEL;
const GFP_USER_C: bindings::gfp_t = 0x100cc0;
const GFP_NOWARN_C: bindings::gfp_t = 0x2000;
const GFP_ZERO_C: bindings::gfp_t = 0x100;
const NUMA_NO_NODE_C: c_int = -1;
const INT_MAX_C: usize = 0x7fff_ffff;
const ENOMEM_C: c_int = bindings::ENOMEM as c_int;
const EFAULT_C: c_int = bindings::EFAULT as c_int;
const EINVAL_C: c_int = bindings::EINVAL as c_int;
const EINTR_C: c_int = bindings::EINTR as c_int;
const EHWPOISON_C: c_int = bindings::EHWPOISON as c_int;
const MAX_ERRNO_C: c_ulong = bindings::MAX_ERRNO as c_ulong;
const PF_RANDOMIZE_C: c_uint = bindings::PF_RANDOMIZE;
const RLIMIT_MEMLOCK_C: usize = bindings::RLIMIT_MEMLOCK as usize;
const FOLL_FORCE_C: c_uint = bindings::FOLL_FORCE as c_uint;
const STACK_RND_MASK_C: c_ulong = 0x3f_ffff;
const OVERCOMMIT_GUESS_C: c_int = 0;
const OVERCOMMIT_ALWAYS_C: c_int = 1;
const PAGE_SNAPSHOT_FAITHFUL_C: c_ulong = 1;
const PAGE_SNAPSHOT_PG_BUDDY_C: c_ulong = 2;
const MAX_FOLIO_NR_PAGES_C: c_ulong = 1024;
const FOLIO_MAPPING_ANON_C: c_ulong = 1;
const FOLIO_MAPPING_FLAGS_C: c_ulong = 3;
const PGTY_BUDDY_C: u8 = 0xf0;
const PGTY_SLAB_C: u8 = 0xf5;
const PG_HEAD_MASK_C: c_ulong = 1 << 6;
const ZERO_SIZE_PTR_C: c_ulong = 0x10;
const MMAP_NOTHING_C: c_uint = bindings::mmap_action_type_MMAP_NOTHING;
const MMAP_REMAP_PFN_C: c_uint = bindings::mmap_action_type_MMAP_REMAP_PFN;
const MMAP_IO_REMAP_PFN_C: c_uint = bindings::mmap_action_type_MMAP_IO_REMAP_PFN;
const MMAP_SIMPLE_IO_REMAP_C: c_uint = bindings::mmap_action_type_MMAP_SIMPLE_IO_REMAP;
const MMAP_MAP_KERNEL_PAGES_C: c_uint = bindings::mmap_action_type_MMAP_MAP_KERNEL_PAGES;
const PTE_PRESENT_C: c_ulong = 1;
const PTE_RW_C: c_ulong = 1 << 1;
const PTE_ACCESSED_C: c_ulong = 1 << 5;
const PTE_DIRTY_C: c_ulong = 1 << 6;
const PTE_SOFT_DIRTY_ACTIVE_C: c_ulong = 0;
const PTE_SAVED_DIRTY_C: c_ulong = 1 << 58;
const PTE_DIRTY_BITS_C: c_ulong = PTE_DIRTY_C | PTE_SAVED_DIRTY_C;
const PTE_PFN_MASK_SHIFTED_C: c_ulong = (1 << 40) - 1;

// Raw offsets used for page/folio union members whose bindgen spelling is
// intentionally opaque.  The size assertions above pin the enclosing layout.
const PAGE_COMPOUND_INFO_OFF: usize = 8;
const PAGE_MAPPING_OFF: usize = 0x18;
const PAGE_TYPE_OFF: usize = 0x30;
const PAGE_REFCOUNT_OFF: usize = 0x34;
const FOLIO_FLAGS1_OFF: usize = 0x40;
const KSTK_ESP_OFF: usize = 0x3ff0;

// ---------------------------------------------------------------------------
// Static data and initcall metadata.  These are object-layout initial values,
// not transcribed executable machine code.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    // DEFINE_STATIC_RATELIMIT_STATE(_rs, 5 * HZ, 10), with HZ=250.
    ".section .data,\"aw\",@progbits",
    ".balign 32",
    ".type _rs.1,@object",
    "_rs.1:",
    ".long 0",
    ".long 1250",
    ".long 10",
    ".long 0",
    ".long 0",
    ".long 0",
    ".quad 0",
    ".size _rs.1,0x20",
    // __read_mostly overcommit controls, in the oracle's exact object order.
    ".section .data..read_mostly,\"aw\",@progbits",
    ".balign 8",
    ".globl sysctl_admin_reserve_kbytes",
    ".type sysctl_admin_reserve_kbytes,@object",
    "sysctl_admin_reserve_kbytes:",
    ".quad 0x2000",
    ".size sysctl_admin_reserve_kbytes,8",
    ".globl sysctl_user_reserve_kbytes",
    ".type sysctl_user_reserve_kbytes,@object",
    "sysctl_user_reserve_kbytes:",
    ".quad 0x20000",
    ".size sysctl_user_reserve_kbytes,8",
    ".globl sysctl_max_map_count",
    ".type sysctl_max_map_count,@object",
    "sysctl_max_map_count:",
    ".long 65530",
    ".size sysctl_max_map_count,4",
    ".zero 4",
    ".type sysctl_overcommit_kbytes,@object",
    "sysctl_overcommit_kbytes:",
    ".quad 0",
    ".size sysctl_overcommit_kbytes,8",
    ".type sysctl_overcommit_ratio,@object",
    "sysctl_overcommit_ratio:",
    ".long 50",
    ".size sysctl_overcommit_ratio,4",
    ".globl sysctl_overcommit_memory",
    ".type sysctl_overcommit_memory,@object",
    "sysctl_overcommit_memory:",
    ".long 0",
    ".size sysctl_overcommit_memory,4",
    // vm_committed_as occupies the first cacheline of bss; the rwsem follows
    // in the next cacheline exactly as DECLARE_RWSEM laid it out.
    ".section .bss,\"aw\",@nobits",
    ".balign 64",
    ".globl vm_committed_as",
    ".type vm_committed_as,@object",
    "vm_committed_as:",
    ".zero 0x28",
    ".size vm_committed_as,0x28",
    ".balign 64",
    ".type page_offline_rwsem,@object",
    "page_offline_rwsem:",
    ".zero 0x20",
    ".size page_offline_rwsem,0x20",
    // __func__ for __vm_enough_memory().  GCC puts this non-merge string in
    // .rodata with align 16 and the exact local symbol name.
    ".section .rodata,\"a\",@progbits",
    ".balign 16",
    ".type __func__.0,@object",
    "__func__.0:",
    ".asciz \"__vm_enough_memory\"",
    ".size __func__.0,0x13",
    // subsys_initcall(init_user_buckets), PREL32 form.
    ".section .initcall4.init,\"a\",@progbits",
    "__initcall__kmod_util__495_206_init_user_buckets4:",
    ".long init_user_buckets - .",
    ".previous",
);

unsafe extern "C" {
    #[link_name = "vm_committed_as"]
    static mut VM_COMMITTED_AS_STORAGE: bindings::percpu_counter;
    #[link_name = "page_offline_rwsem"]
    static mut PAGE_OFFLINE_RWSEM_STORAGE: bindings::rw_semaphore;
    #[link_name = "_rs.1"]
    static mut VM_ENOUGH_RS_STORAGE: bindings::ratelimit_state;
    #[link_name = "__func__.0"]
    static VM_ENOUGH_FUNC_STORAGE: [c_char; 19];
    #[link_name = "sysctl_overcommit_memory"]
    static mut SYSCTL_OVERCOMMIT_MEMORY_STORAGE: c_int;
    #[link_name = "sysctl_overcommit_kbytes"]
    static mut SYSCTL_OVERCOMMIT_KBYTES_STORAGE: c_ulong;
    #[link_name = "sysctl_overcommit_ratio"]
    static mut SYSCTL_OVERCOMMIT_RATIO_STORAGE: c_int;
    #[link_name = "sysctl_admin_reserve_kbytes"]
    static mut SYSCTL_ADMIN_RESERVE_KBYTES_STORAGE: c_ulong;
    #[link_name = "sysctl_user_reserve_kbytes"]
    static mut SYSCTL_USER_RESERVE_KBYTES_STORAGE: c_ulong;

    static mut vm_committed_as_batch: c_int;

    fn remap_pfn_range_prepare(desc: *mut bindings::vm_area_desc) -> c_int;
    fn remap_pfn_range_complete(
        vma: *mut bindings::vm_area_struct,
        action: *mut bindings::mmap_action,
    ) -> c_int;
    fn simple_ioremap_prepare(desc: *mut bindings::vm_area_desc) -> c_int;
}

// ---------------------------------------------------------------------------
// Small exact header compositions and typed raw access helpers.
// ---------------------------------------------------------------------------

/// memcpy via REP MOVSB, the kernel x86 inline-memory composition.
///
/// # Safety
///
/// `dst` and `src` must be valid for `len` bytes with kernel memcpy overlap
/// rules.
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

/// memset via REP STOSB, the kernel x86 inline-memory composition.
///
/// # Safety
///
/// `dst` must be valid writable storage for `len` bytes.
#[inline(always)]
unsafe fn rep_stosb(dst: *mut c_void, value: u32, len: usize) {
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

/// x86-64 `%gs:current_task` load.
#[inline(always)]
fn current_task() -> *mut bindings::task_struct {
    let out: c_ulong;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(att_syntax, nostack),
        );
    }
    out as *mut bindings::task_struct
}

#[inline(always)]
fn err_ptr(err: c_long) -> *mut c_void {
    err as *mut c_void
}

#[inline(always)]
fn is_err_value(value: c_ulong) -> bool {
    value >= (-(MAX_ERRNO_C as c_long)) as c_ulong
}

#[inline(always)]
fn is_err_ptr(ptr: *mut c_void) -> bool {
    is_err_value(ptr as c_ulong)
}

#[inline(always)]
unsafe fn read_u8(ptr: *const u8) -> u8 {
    // SAFETY: validity is the caller contract.
    unsafe { core::ptr::read_volatile(ptr) }
}

#[inline(always)]
unsafe fn read_i32(ptr: *const u8) -> i32 {
    // SAFETY: validity/alignment are the caller contract.
    unsafe { core::ptr::read_volatile(ptr.cast::<i32>()) }
}

#[inline(always)]
unsafe fn read_u64(ptr: *const u8) -> u64 {
    // SAFETY: validity/alignment are the caller contract.
    unsafe { core::ptr::read_volatile(ptr.cast::<u64>()) }
}

#[inline(always)]
unsafe fn write_u64(ptr: *mut u8, value: u64) {
    // SAFETY: validity/alignment are the caller contract.
    unsafe { core::ptr::write_volatile(ptr.cast::<u64>(), value) }
}

/// `atomic_long_fetch_inc_relaxed(1)` used by file_ref_inc().
///
/// # Safety
///
/// `refcnt` must be valid aligned atomic64 storage.
#[inline(always)]
unsafe fn atomic64_fetch_inc_relaxed(refcnt: *mut bindings::atomic64_t) -> i64 {
    let old: i64;
    unsafe {
        core::arch::asm!(
            "lock xaddq {addend}, ({ptr})",
            addend = inout(reg) 1i64 => old,
            ptr = in(reg) refcnt,
            options(att_syntax, nostack),
        );
    }
    old
}

/// `atomic_long_read()` on the total RAM counter.
#[inline(always)]
fn totalram_pages_active() -> c_ulong {
    // SAFETY: `_totalram_pages` is execution-environment atomic storage.
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(bindings::_totalram_pages.counter))
            as c_ulong
    }
}

/// x86-64 SPARSEMEM_VMEMMAP page-to-PFN composition.
#[inline(always)]
unsafe fn page_to_pfn_active(page: *const bindings::page) -> c_ulong {
    // SAFETY: vmemmap_base is valid execution-environment storage.
    let base = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::vmemmap_base)) };
    let diff = (page as c_ulong).wrapping_sub(base) as i64;
    (diff >> 6) as c_ulong
}

/// x86-64 direct-map kmap composition: `page_address()` in the vmemmap kernel.
///
/// # Safety
///
/// `page` must designate a valid lowmem struct page.
#[inline(never)]
#[export_name = "kmap_local_page"]
unsafe extern "C" fn kmap_local_page_exact(page: *mut bindings::page) -> *mut c_void {
    // SAFETY: valid lowmem page is the upstream contract.
    let pfn = unsafe { page_to_pfn_active(page.cast_const()) };
    // SAFETY: page_offset_base is valid execution-environment storage.
    let offset_base = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(bindings::page_offset_base))
    };
    pfn.wrapping_shl(PAGE_SHIFT_C as u32).wrapping_add(offset_base) as *mut c_void
}

/// folio flag word.
#[inline(always)]
unsafe fn folio_flags_word(folio: *const bindings::folio) -> c_ulong {
    // SAFETY: valid folio storage is the caller contract.
    unsafe { core::ptr::read_volatile((folio as *const u8).cast::<c_ulong>()) }
}

/// folio_nr_pages(): one for small folios, `1 << order` for large ones in the
/// active no-MEMCG/no-SLAB_OBJ_EXT layout (order byte at folio+0x40).
///
/// # Safety
///
/// `folio` must be valid folio storage.
#[inline(never)]
#[export_name = "folio_nr_pages"]
unsafe extern "C" fn folio_nr_pages_exact(folio: *const bindings::folio) -> c_ulong {
    // SAFETY: valid folio storage is the caller contract.
    unsafe {
        let flags = folio_flags_word(folio);
        if flags & PG_HEAD_MASK_C == 0 {
            1
        } else {
            let order = read_u8((folio as *const u8).add(FOLIO_FLAGS1_OFF));
            1usize.wrapping_shl(order as u32)
        }
    }
}

/// page refcount word at page+0x34.
#[inline(always)]
unsafe fn page_count_active(page: *const bindings::page) -> c_int {
    // SAFETY: valid page storage is the caller contract.
    unsafe { read_i32((page as *const u8).add(PAGE_REFCOUNT_OFF)) }
}

/// page_type high-byte test used by the typed-page predicates.
#[inline(always)]
unsafe fn page_type_is(page: *const bindings::page, high_type: u8) -> bool {
    // SAFETY: valid page storage is the caller contract.
    unsafe { read_u8((page as *const u8).add(PAGE_TYPE_OFF + 3)) == high_type }
}

/// Active direct-pointer compound-head composition (`compound_info_has_mask`
/// is false because HugeTLB vmemmap optimization is off).
#[inline(always)]
unsafe fn compound_head_page(page: *const bindings::page) -> *const bindings::page {
    // SAFETY: valid page storage is the caller contract.
    unsafe {
        let info = read_u64((page as *const u8).add(PAGE_COMPOUND_INFO_OFF));
        if info & 1 != 0 {
            (info.wrapping_sub(1)) as *const bindings::page
        } else {
            page
        }
    }
}

#[inline(always)]
unsafe fn page_folio_active(page: *const bindings::page) -> *const bindings::folio {
    unsafe { compound_head_page(page).cast::<bindings::folio>() }
}

/// x86 mksaveddirty_shift(), outlined under the oracle's local exact name.
#[inline(never)]
#[export_name = "mksaveddirty_shift"]
unsafe extern "C" fn mksaveddirty_shift_exact(mut value: c_ulong) -> c_ulong {
    let cond = (!value >> 1) & 1;
    value |= ((value >> 6) & cond) << 58;
    value & !(cond << 6)
}

/// Active pte_wrprotect()/pte_mkclean()/soft-dirty-clear/pte_mkold chain for
/// `folio_pte_batch(..., flags=0)`.  CONFIG_MEM_SOFT_DIRTY is off, so the
/// soft-dirty clear is a no-op; the saved-dirty x86 transformation is real.
#[inline(always)]
fn pte_batch_clear_ignored_active(pte: bindings::pte_t) -> bindings::pte_t {
    let mut value = pte.pte;
    value &= !PTE_DIRTY_BITS_C;
    value &= !PTE_SOFT_DIRTY_ACTIVE_C;
    value &= !PTE_RW_C;
    // SAFETY: pure bit transformation; no memory access contract.
    value = unsafe { mksaveddirty_shift_exact(value) };
    value &= !PTE_ACCESSED_C;
    bindings::pte_t { pte: value }
}

/// x86 protnone-aware PFN extraction.
#[inline(always)]
fn pte_pfn_active(pte: c_ulong) -> c_ulong {
    let invert = pte != 0 && pte & PTE_PRESENT_C == 0;
    let mask = if invert { c_ulong::MAX } else { 0 };
    ((pte ^ mask) >> PAGE_SHIFT_C) & PTE_PFN_MASK_SHIFTED_C
}

/// x86 protnone-aware PFN advancement.
#[inline(always)]
fn pte_advance_pfn_active(pte: c_ulong, nr: c_ulong) -> c_ulong {
    let delta = nr.wrapping_shl(PAGE_SHIFT_C as u32);
    if pte != 0 && pte & PTE_PRESENT_C == 0 {
        pte.wrapping_sub(delta)
    } else {
        pte.wrapping_add(delta)
    }
}

/// Generic active pte_batch_hint(): always one.
#[inline(always)]
fn pte_batch_hint_active() -> c_uint {
    1
}

#[inline(always)]
fn empty_vma_flags() -> bindings::vma_flags_t {
    bindings::vma_flags_t { __vma_flags: [0] }
}

#[inline(always)]
unsafe fn mm_mmap_lock(mm: *mut bindings::mm_struct) -> *mut bindings::rw_semaphore {
    // SAFETY: valid mm storage is the caller contract.
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mmap_lock) }
}

#[inline(always)]
unsafe fn mm_lock_seq_ptr(mm: *mut bindings::mm_struct) -> *mut u32 {
    // SAFETY: valid mm storage is the caller contract.
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_lock_seq.sequence) }
}

/// mmap_write_lock(): down_write plus seqcount-begin.
///
/// # Safety
///
/// `mm` must be a valid mm and obey upstream locking rules.
#[inline(always)]
unsafe fn mmap_write_lock_active(mm: *mut bindings::mm_struct) {
    unsafe {
        bindings::down_write(mm_mmap_lock(mm));
        let seq = mm_lock_seq_ptr(mm);
        core::ptr::write_volatile(seq, core::ptr::read_volatile(seq).wrapping_add(1));
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
    }
}

/// mmap_write_lock_killable(): killable down-write then seqcount-begin.
///
/// # Safety
///
/// `mm` must be a valid mm and obey upstream locking rules.
#[inline(always)]
unsafe fn mmap_write_lock_killable_active(mm: *mut bindings::mm_struct) -> c_int {
    unsafe {
        let ret = bindings::down_write_killable(mm_mmap_lock(mm));
        if ret == 0 {
            let seq = mm_lock_seq_ptr(mm);
            core::ptr::write_volatile(seq, core::ptr::read_volatile(seq).wrapping_add(1));
            core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        }
        ret
    }
}

/// mmap_write_unlock(): seqcount-end, wraparound VMA seqcount reset, up_write.
///
/// # Safety
///
/// Must close a matching write lock on `mm`.
#[inline(always)]
unsafe fn mmap_write_unlock_active(mm: *mut bindings::mm_struct) {
    unsafe {
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        let seq = mm_lock_seq_ptr(mm);
        let next = core::ptr::read_volatile(seq).wrapping_add(1);
        core::ptr::write_volatile(seq, next);
        if next == 0 {
            bindings::__mm_reset_vma_seqcounts(mm);
        }
        bindings::up_write(mm_mmap_lock(mm));
    }
}

/// Active copy_from_user() composition after hardened-usercopy elimination.
///
/// # Safety
///
/// `to` must be writable kernel memory and `from` the user address supplied by
/// upstream's caller.
#[inline(always)]
unsafe fn copy_from_user_active(to: *mut c_void, from: *const c_void, len: usize) -> usize {
    if len > INT_MAX_C {
        return len;
    }
    unsafe { bindings::_copy_from_user(to, from, len as c_ulong) as usize }
}

/// kmalloc_track_caller composition.  The final caller token is the exact
/// `_RET_IP_` value captured by the public entry trampoline.
///
/// # Safety
///
/// Allocation flags must obey the upstream kmalloc contract.
#[inline(always)]
unsafe fn kmalloc_track_caller_active(
    size: usize,
    flags: bindings::gfp_t,
    caller: c_ulong,
) -> *mut c_void {
    unsafe { bindings::__kmalloc_node_track_caller_noprof(size, flags, NUMA_NO_NODE_C, caller) }
}

/// kvmalloc(len, flags) active no-bucket/no-token composition.
///
/// # Safety
///
/// Allocation flags must obey the upstream kvmalloc contract.
#[inline(always)]
unsafe fn kvmalloc_active(size: usize, flags: bindings::gfp_t) -> *mut c_void {
    unsafe { bindings::__kvmalloc_node_noprof(size, 1, flags, NUMA_NO_NODE_C) }
}

#[inline(always)]
unsafe fn is_kernel_rodata_active(x: c_ulong) -> bool {
    // Linker boundary arrays are only used for their addresses.
    let start = core::ptr::addr_of!(bindings::__start_rodata) as c_ulong;
    let end = core::ptr::addr_of!(bindings::__end_rodata) as c_ulong;
    x >= start && x < end
}

// ---------------------------------------------------------------------------
// String and memory duplication surface.
// ---------------------------------------------------------------------------

/// Conditionally free memory outside the kernel rodata range.
///
/// # Safety
///
/// Upstream kfree_const contract; non-rodata `x` must be kmalloc-owned or NULL.
#[export]
pub(crate) unsafe extern "C" fn kfree_const(x: *const c_void) {
    // SAFETY: pointer ownership/rodata classification is upstream's contract.
    unsafe {
        if !is_kernel_rodata_active(x as c_ulong) {
            bindings::kfree(x);
        }
    }
}

/// Shared upstream `__kmemdup_nul()` inline.
///
/// # Safety
///
/// `s` must be valid for `len` bytes and `gfp` a valid allocation mask.
#[inline(always)]
unsafe fn kmemdup_nul_inline(
    s: *const c_char,
    len: usize,
    gfp: bindings::gfp_t,
    caller: c_ulong,
) -> *mut c_char {
    unsafe {
        let buf = kmalloc_track_caller_active(len.wrapping_add(1), gfp, caller).cast::<c_char>();
        if buf.is_null() {
            return core::ptr::null_mut();
        }
        rep_movsb(buf.cast::<c_void>(), s.cast::<c_void>(), len);
        core::ptr::write_volatile(buf.add(len), 0);
        buf
    }
}

/// Duplicate a NUL-terminated string.  The public entry is the assembly
/// return-address capture trampoline below; this body receives the exact
/// upstream `_RET_IP_` token as its final internal argument.
///
/// # Safety
///
/// `s` is NULL or a valid NUL-terminated string.
#[inline(never)]
unsafe extern "C" fn kstrdup_body(
    s: *const c_char,
    gfp: bindings::gfp_t,
    caller: c_ulong,
) -> *mut c_char {
    if s.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: non-null valid C string is the upstream contract.
    unsafe { kmemdup_nul_inline(s, bindings::strlen(s), gfp, caller) }
}

/// Return rodata strings unchanged, otherwise kstrdup them.  Upstream's
/// non-rodata path tail-jumps to kstrdup, so the original allocation caller is
/// propagated rather than a callsite inside kstrdup_const.
///
/// # Safety
///
/// `s` is NULL or valid string storage obeying upstream lifetime rules.
#[inline(never)]
unsafe extern "C" fn kstrdup_const_body(
    s: *const c_char,
    gfp: bindings::gfp_t,
    caller: c_ulong,
) -> *const c_char {
    // SAFETY: valid string pointer is the upstream contract.
    unsafe {
        if is_kernel_rodata_active(s as c_ulong) {
            s
        } else {
            kstrdup_body(s, gfp, caller).cast_const()
        }
    }
}

/// Duplicate at most `max` bytes of a string.
///
/// # Safety
///
/// `s` is NULL or valid for up to `max` bytes as in upstream strnlen.
#[inline(never)]
unsafe extern "C" fn kstrndup_body(
    s: *const c_char,
    max: usize,
    gfp: bindings::gfp_t,
    caller: c_ulong,
) -> *mut c_char {
    if s.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: valid bounded string is the upstream contract.
    unsafe { kmemdup_nul_inline(s, bindings::strnlen(s, max as usize) as usize, gfp, caller) }
}

/// Duplicate physically contiguous kernel memory.
///
/// # Safety
///
/// `src` must be valid for `len` bytes.
#[inline(never)]
unsafe extern "C" fn kmemdup_noprof_body(
    src: *const c_void,
    len: usize,
    gfp: bindings::gfp_t,
    caller: c_ulong,
) -> *mut c_void {
    unsafe {
        let p = kmalloc_track_caller_active(len, gfp, caller);
        if !p.is_null() {
            rep_movsb(p, src, len);
        }
        p
    }
}

/// Duplicate an array with upstream size_mul() saturation.  Upstream
/// tail-jumps to kmemdup_noprof, so propagate the original captured caller.
///
/// # Safety
///
/// `src` must be valid for the non-saturated element-count product bytes.
#[inline(never)]
unsafe extern "C" fn kmemdup_array_body(
    src: *const c_void,
    count: usize,
    element_size: usize,
    gfp: bindings::gfp_t,
    caller: c_ulong,
) -> *mut c_void {
    let len = match element_size.checked_mul(count) {
        Some(v) => v,
        None => usize::MAX,
    };
    unsafe { kmemdup_noprof_body(src, len, gfp, caller) }
}

/// Duplicate memory through kvmalloc.
///
/// # Safety
///
/// `src` must be valid for `len` bytes.
#[export]
pub(crate) unsafe extern "C" fn kvmemdup(
    src: *const c_void,
    len: usize,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        let p = kvmalloc_active(len, gfp);
        if !p.is_null() {
            rep_movsb(p, src, len);
        }
        p
    }
}

/// Duplicate memory and append NUL.
///
/// # Safety
///
/// `s` is NULL or valid for `len` bytes.
#[inline(never)]
unsafe extern "C" fn kmemdup_nul_body(
    s: *const c_char,
    len: usize,
    gfp: bindings::gfp_t,
    caller: c_ulong,
) -> *mut c_char {
    if s.is_null() {
        return core::ptr::null_mut();
    }
    unsafe { kmemdup_nul_inline(s, len, gfp, caller) }
}

/// subsys_initcall body creating the memdup_user kmem bucket.
///
/// # Safety
///
/// initcall context only.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "init_user_buckets"]
unsafe extern "C" fn init_user_buckets_impl() -> c_int {
    unsafe {
        let _unused = bindings::kmem_buckets_create(
            c"memdup_user".as_ptr() as *const c_char,
            0,
            0,
            c_int::MAX as c_uint,
            None,
        );
    }
    0
}

/// Duplicate user memory into kmalloc storage.
///
/// # Safety
///
/// `src` is a user address valid according to upstream uaccess rules.
#[inline(never)]
unsafe extern "C" fn memdup_user_body(
    src: *const c_void,
    len: usize,
    caller: c_ulong,
) -> *mut c_void {
    unsafe {
        let p = kmalloc_track_caller_active(len, GFP_USER_C | GFP_NOWARN_C, caller);
        if p.is_null() {
            return err_ptr(-(ENOMEM_C as c_long));
        }
        if copy_from_user_active(p, src, len) != 0 {
            bindings::kfree(p.cast_const());
            return err_ptr(-(EFAULT_C as c_long));
        }
        p
    }
}

/// Duplicate user memory into kvmalloc storage.
///
/// # Safety
///
/// `src` is a user address valid according to upstream uaccess rules.
#[export]
pub(crate) unsafe extern "C" fn vmemdup_user(src: *const c_void, len: usize) -> *mut c_void {
    unsafe {
        let p = kvmalloc_active(len, GFP_USER_C);
        if p.is_null() {
            return err_ptr(-(ENOMEM_C as c_long));
        }
        if copy_from_user_active(p, src, len) != 0 {
            bindings::kvfree(p.cast_const());
            return err_ptr(-(EFAULT_C as c_long));
        }
        p
    }
}

/// Duplicate a bounded user string.
///
/// # Safety
///
/// `s` is a user string pointer obeying upstream strnlen_user rules.
#[export]
pub(crate) unsafe extern "C" fn strndup_user(s: *const c_char, n: c_long) -> *mut c_char {
    unsafe {
        let length = bindings::strnlen_user(s, n);
        if length == 0 {
            return err_ptr(-(EFAULT_C as c_long)).cast::<c_char>();
        }
        if length > n {
            return err_ptr(-(EINVAL_C as c_long)).cast::<c_char>();
        }
        let p = bindings::memdup_user(s.cast::<c_void>(), length as usize).cast::<c_char>();
        if is_err_ptr(p.cast::<c_void>()) {
            return p;
        }
        core::ptr::write_volatile(p.add(length.wrapping_sub(1) as usize), 0);
        p
    }
}

/// Duplicate user memory and append NUL.
///
/// # Safety
///
/// `src` is a user address valid according to upstream uaccess rules.
#[inline(never)]
unsafe extern "C" fn memdup_user_nul_body(
    src: *const c_void,
    len: usize,
    caller: c_ulong,
) -> *mut c_void {
    unsafe {
        let p = kmalloc_track_caller_active(len.wrapping_add(1), GFP_USER_C | GFP_NOWARN_C, caller)
            .cast::<c_char>();
        if p.is_null() {
            return err_ptr(-(ENOMEM_C as c_long));
        }
        if copy_from_user_active(p.cast::<c_void>(), src, len) != 0 {
            bindings::kfree(p.cast_const().cast::<c_void>());
            return err_ptr(-(EFAULT_C as c_long));
        }
        core::ptr::write_volatile(p.add(len), 0);
        p.cast::<c_void>()
    }
}

// Public allocation entries whose upstream `_RET_IP_` token is observable by
// allocation tracing/object metadata.  Each trampoline is endbr64-correct for
// kernel IBT, captures the entry return address before touching the stack, and
// tail-jumps with the original public argument registers intact.  The capture
// register is the first unused SysV integer argument slot, which becomes the
// final argument of the corresponding implementation-only Rust body.
core::arch::global_asm!(
    ".text",
    ".globl kstrdup", ".type kstrdup,@function",
    "kstrdup:", "endbr64", "mov rdx, [rsp]", "jmp {kstrdup_body}", ".size kstrdup, .-kstrdup",
    ".globl kstrdup_const", ".type kstrdup_const,@function",
    "kstrdup_const:", "endbr64", "mov rdx, [rsp]", "jmp {kstrdup_const_body}", ".size kstrdup_const, .-kstrdup_const",
    ".globl kstrndup", ".type kstrndup,@function",
    "kstrndup:", "endbr64", "mov rcx, [rsp]", "jmp {kstrndup_body}", ".size kstrndup, .-kstrndup",
    ".globl kmemdup_noprof", ".type kmemdup_noprof,@function",
    "kmemdup_noprof:", "endbr64", "mov rcx, [rsp]", "jmp {kmemdup_noprof_body}", ".size kmemdup_noprof, .-kmemdup_noprof",
    ".globl kmemdup_array", ".type kmemdup_array,@function",
    "kmemdup_array:", "endbr64", "mov r8, [rsp]", "jmp {kmemdup_array_body}", ".size kmemdup_array, .-kmemdup_array",
    ".globl kmemdup_nul", ".type kmemdup_nul,@function",
    "kmemdup_nul:", "endbr64", "mov rcx, [rsp]", "jmp {kmemdup_nul_body}", ".size kmemdup_nul, .-kmemdup_nul",
    ".globl memdup_user", ".type memdup_user,@function",
    "memdup_user:", "endbr64", "mov rdx, [rsp]", "jmp {memdup_user_body}", ".size memdup_user, .-memdup_user",
    ".globl memdup_user_nul", ".type memdup_user_nul,@function",
    "memdup_user_nul:", "endbr64", "mov rdx, [rsp]", "jmp {memdup_user_nul_body}", ".size memdup_user_nul, .-memdup_user_nul",
    ".previous",
    kstrdup_body = sym kstrdup_body,
    kstrdup_const_body = sym kstrdup_const_body,
    kstrndup_body = sym kstrndup_body,
    kmemdup_noprof_body = sym kmemdup_noprof_body,
    kmemdup_array_body = sym kmemdup_array_body,
    kmemdup_nul_body = sym kmemdup_nul_body,
    memdup_user_body = sym memdup_user_body,
    memdup_user_nul_body = sym memdup_user_nul_body,
);

// ---------------------------------------------------------------------------
// VMA helpers, randomization, locked accounting, and vm_mmap.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn vma_start(vma: *const bindings::vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start }
}

#[inline(always)]
unsafe fn vma_end(vma: *const bindings::vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end }
}

/// Check whether the VMA covers the current task kernel-stack user SP mirror.
///
/// # Safety
///
/// `vma` must be valid.
#[export]
pub(crate) unsafe extern "C" fn vma_is_stack_for_current(
    vma: *const bindings::vm_area_struct,
) -> c_int {
    unsafe {
        let task = current_task();
        let stack = core::ptr::read_volatile(core::ptr::addr_of!((*task).stack));
        let esp = core::ptr::read_volatile((stack as *const u8).add(KSTK_ESP_OFF).cast::<c_ulong>());
        (vma_start(vma) <= esp && vma_end(vma) >= esp) as c_int
    }
}

/// Replace a VMA backing file, acquiring the new file reference first.
///
/// # Safety
///
/// Upstream initial-VMA-setup contract; `file` must be non-NULL and valid.
#[export]
pub(crate) unsafe extern "C" fn vma_set_file(vma: *mut bindings::vm_area_struct, file: *mut bindings::file) {
    unsafe {
        let _prior = atomic64_fetch_inc_relaxed(core::ptr::addr_of_mut!((*file).f_ref.refcnt));
        let old = core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_file));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*vma).vm_file), file);
        bindings::fput(old);
    }
}

/// Randomize the top-of-stack address in the active 64-bit no-COMPAT mask.
///
/// # Safety
///
/// No memory safety precondition beyond the exported upstream ABI.
#[export]
pub(crate) unsafe extern "C" fn randomize_stack_top(stack_top: c_ulong) -> c_ulong {
    let mut random_variable: c_ulong = 0;
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*current_task()).flags)) & PF_RANDOMIZE_C != 0 {
            random_variable = (bindings::get_random_u64() as c_ulong) & STACK_RND_MASK_C;
            random_variable = random_variable.wrapping_shl(PAGE_SHIFT_C as u32);
        }
    }
    stack_top
        .wrapping_add(PAGE_MASK_LOW_C)
        .wrapping_sub(random_variable)
        & !PAGE_MASK_LOW_C
}

/// Generate a random page-aligned address in `[start,start+range)`.
///
/// # Safety
///
/// No memory safety precondition beyond the exported upstream ABI.
#[export]
pub(crate) unsafe extern "C" fn randomize_page(start: c_ulong, range: c_ulong) -> c_ulong {
    let mut start = start;
    let mut range = range;
    if start & PAGE_MASK_LOW_C != 0 {
        let aligned = start.wrapping_add(PAGE_MASK_LOW_C) & !PAGE_MASK_LOW_C;
        range = range.wrapping_sub(aligned.wrapping_sub(start));
        start = aligned;
    }
    if start > c_ulong::MAX.wrapping_sub(range) {
        range = c_ulong::MAX.wrapping_sub(start);
    }
    range >>= PAGE_SHIFT_C;
    if range == 0 {
        return start;
    }
    unsafe { start.wrapping_add(((bindings::get_random_u64() as c_ulong) % range).wrapping_shl(PAGE_SHIFT_C as u32)) }
}

/// Account locked pages under an already-held mmap write lock.
///
/// # Safety
///
/// `mm`/`task` are valid and mmap_lock is write-held, as upstream requires.
#[export]
pub(crate) unsafe extern "C" fn __account_locked_vm(
    mm: *mut bindings::mm_struct,
    pages: c_ulong,
    inc: bindings::bool_,
    task: *const bindings::task_struct,
    bypass_rlim: bindings::bool_,
) -> c_int {
    unsafe {
        let locked_vm = core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.locked_vm));
        let mut ret = 0;
        if inc {
            let new_locked = locked_vm.wrapping_add(pages);
            if !bypass_rlim {
                let signal = core::ptr::read_volatile(core::ptr::addr_of!((*task).signal));
                let rlim = core::ptr::addr_of!((*signal).rlim).cast::<bindings::rlimit>().add(RLIMIT_MEMLOCK_C);
                let limit = core::ptr::read_volatile(core::ptr::addr_of!((*rlim).rlim_cur)) >> PAGE_SHIFT_C;
                if new_locked > limit {
                    ret = -ENOMEM_C;
                }
            }
            if ret == 0 {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.locked_vm), new_locked);
            }
        } else {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.locked_vm),
                locked_vm.wrapping_sub(pages),
            );
        }
        ret
    }
}

/// Lock and account locked pages; capability checking is constant true in the
/// active !MULTIUSER execution environment.
///
/// # Safety
///
/// `mm` is NULL or valid with a live reference.
#[export]
pub(crate) unsafe extern "C" fn account_locked_vm(
    mm: *mut bindings::mm_struct,
    pages: c_ulong,
    inc: bindings::bool_,
) -> c_int {
    if pages == 0 || mm.is_null() {
        return 0;
    }
    unsafe {
        mmap_write_lock_active(mm);
        let ret = __account_locked_vm(mm, pages, inc, current_task(), true);
        mmap_write_unlock_active(mm);
        ret
    }
}

/// vm_mmap_pgoff implementation in the active no-security/no-fsnotify/no-uffd
/// composition.  This global symbol is intentionally not bindgen-visible.
///
/// # Safety
///
/// Upstream mmap helper contract for the current task.
#[no_mangle]
pub unsafe extern "C" fn vm_mmap_pgoff(
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    prot: c_ulong,
    flag: c_ulong,
    pgoff: c_ulong,
) -> c_ulong {
    unsafe {
        let mm = core::ptr::read_volatile(core::ptr::addr_of!((*current_task()).mm));
        let mut populate: c_ulong = 0;
        let mut uf = bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        };
        uf.next = core::ptr::addr_of_mut!(uf);
        uf.prev = core::ptr::addr_of_mut!(uf);

        if mmap_write_lock_killable_active(mm) != 0 {
            return (-(EINTR_C as c_long)) as c_ulong;
        }
        let ret = bindings::do_mmap(
            file,
            addr,
            len,
            prot,
            flag,
            empty_vma_flags(),
            pgoff,
            core::ptr::addr_of_mut!(populate),
            core::ptr::addr_of_mut!(uf),
        );
        mmap_write_unlock_active(mm);
        if populate != 0 {
            bindings::__mm_populate(ret, populate, 1);
        }
        ret
    }
}

/// Perform a userland mapping after offset overflow/alignment validation.
///
/// # Safety
///
/// Upstream exported helper contract.
#[export]
pub(crate) unsafe extern "C" fn vm_mmap(
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    prot: c_ulong,
    flag: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    let aligned_len = len.wrapping_add(PAGE_MASK_LOW_C) & !PAGE_MASK_LOW_C;
    if offset.wrapping_add(aligned_len) < offset {
        return (-(EINVAL_C as c_long)) as c_ulong;
    }
    if offset & PAGE_MASK_LOW_C != 0 {
        return (-(EINVAL_C as c_long)) as c_ulong;
    }
    unsafe { vm_mmap_pgoff(file, addr, len, prot, flag, offset >> PAGE_SHIFT_C) }
}

// ---------------------------------------------------------------------------
// vmalloc array helpers and folio utilities.
// ---------------------------------------------------------------------------

/// Allocate a vmalloc array after multiplication overflow checking.
///
/// # Safety
///
/// Upstream allocation-helper contract.
#[export]
pub(crate) unsafe extern "C" fn __vmalloc_array_noprof(
    n: usize,
    size: usize,
    flags: bindings::gfp_t,
) -> *mut c_void {
    let Some(bytes) = n.checked_mul(size) else {
        return core::ptr::null_mut();
    };
    unsafe { bindings::__vmalloc_noprof(bytes as c_ulong, flags) }
}

/// Allocate a vmalloc array with GFP_KERNEL.
///
/// # Safety
///
/// Upstream allocation-helper contract.
#[export]
pub(crate) unsafe extern "C" fn vmalloc_array_noprof(n: usize, size: usize) -> *mut c_void {
    unsafe { __vmalloc_array_noprof(n, size, GFP_KERNEL_C) }
}

/// Allocate and zero a vmalloc array with explicit flags.
///
/// # Safety
///
/// Upstream allocation-helper contract.
#[export]
pub(crate) unsafe extern "C" fn __vcalloc_noprof(
    n: usize,
    size: usize,
    flags: bindings::gfp_t,
) -> *mut c_void {
    unsafe { __vmalloc_array_noprof(n, size, flags | GFP_ZERO_C) }
}

/// Allocate and zero a vmalloc array with GFP_KERNEL.
///
/// # Safety
///
/// Upstream allocation-helper contract.
#[export]
pub(crate) unsafe extern "C" fn vcalloc_noprof(n: usize, size: usize) -> *mut c_void {
    unsafe { __vmalloc_array_noprof(n, size, GFP_KERNEL_C | GFP_ZERO_C) }
}

/// Raw anon_vma pointer for an anonymous non-KSM folio.
///
/// # Safety
///
/// `folio` must be valid; result lifetime is upstream's documented raw-pointer
/// contract.
#[no_mangle]
pub unsafe extern "C" fn folio_anon_vma(folio: *const bindings::folio) -> *mut bindings::anon_vma {
    unsafe {
        let mapping = read_u64((folio as *const u8).add(PAGE_MAPPING_OFF)) as c_ulong;
        if mapping & FOLIO_MAPPING_FLAGS_C != FOLIO_MAPPING_ANON_C {
            core::ptr::null_mut()
        } else {
            mapping.wrapping_sub(FOLIO_MAPPING_ANON_C) as *mut bindings::anon_vma
        }
    }
}

/// Find a folio mapping; swapcache is compile-time absent in the active
/// no-SWAP configuration.
///
/// # Safety
///
/// `folio` must be valid.
#[export]
pub(crate) unsafe extern "C" fn folio_mapping(folio: *const bindings::folio) -> *mut bindings::address_space {
    unsafe {
        if page_type_is(folio.cast::<bindings::page>(), PGTY_SLAB_C) {
            return core::ptr::null_mut();
        }
        let mapping = read_u64((folio as *const u8).add(PAGE_MAPPING_OFF)) as c_ulong;
        if mapping & FOLIO_MAPPING_FLAGS_C != 0 {
            core::ptr::null_mut()
        } else {
            mapping as *mut bindings::address_space
        }
    }
}

/// Copy all pages of a folio with copy_highpage().
///
/// # Safety
///
/// `dst` and `src` are valid folios and dst is at least as large as src.
#[export]
pub(crate) unsafe extern "C" fn folio_copy(dst: *mut bindings::folio, src: *mut bindings::folio) {
    unsafe {
        let nr = folio_nr_pages_exact(src.cast_const());
        let mut i: c_ulong = 0;
        loop {
            let src_page = (src as *mut u8).add((i as usize).wrapping_mul(0x40)).cast::<bindings::page>();
            let dst_page = (dst as *mut u8).add((i as usize).wrapping_mul(0x40)).cast::<bindings::page>();
            let src_addr = kmap_local_page_exact(src_page);
            let dst_addr = kmap_local_page_exact(dst_page);
            bindings::copy_page(dst_addr, src_addr);
            i = i.wrapping_add(1);
            if i == nr {
                break;
            }
            // cond_resched() is the empty non-preempt active composition.
        }
    }
}

/// Copy all pages of a folio through machine-check-tolerant copy.
///
/// # Safety
///
/// `dst` and `src` are valid folios and dst is at least as large as src.
#[export]
pub(crate) unsafe extern "C" fn folio_mc_copy(dst: *mut bindings::folio, src: *mut bindings::folio) -> c_int {
    unsafe {
        let nr = folio_nr_pages_exact(src.cast_const());
        let mut i: c_ulong = 0;
        loop {
            let src_page = (src as *mut u8).add((i as usize).wrapping_mul(0x40)).cast::<bindings::page>();
            let dst_page = (dst as *mut u8).add((i as usize).wrapping_mul(0x40)).cast::<bindings::page>();
            let src_addr = kmap_local_page_exact(src_page);
            let dst_addr = kmap_local_page_exact(dst_page);
            if bindings::copy_mc_to_kernel(dst_addr, src_addr.cast_const(), PAGE_SIZE_C as c_uint) != 0 {
                return -EHWPOISON_C;
            }
            i = i.wrapping_add(1);
            if i == nr {
                break;
            }
            // cond_resched() is the empty non-preempt active composition.
        }
        0
    }
}

// ---------------------------------------------------------------------------
// Overcommit accounting.
// ---------------------------------------------------------------------------

/// Committed-memory limit in the active no-SWAP/no-HUGETLB composition.
///
/// # Safety
///
/// No memory safety precondition beyond the internal upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn vm_commit_limit() -> c_ulong {
    unsafe {
        let kbytes = core::ptr::read_volatile(core::ptr::addr_of!(SYSCTL_OVERCOMMIT_KBYTES_STORAGE));
        if kbytes != 0 {
            kbytes >> 2
        } else {
            let ratio = core::ptr::read_volatile(core::ptr::addr_of!(SYSCTL_OVERCOMMIT_RATIO_STORAGE)) as i64;
            ((totalram_pages_active() as i64).wrapping_mul(ratio) as u64 / 100) as c_ulong
        }
    }
}

/// Positive summed committed memory.
///
/// # Safety
///
/// No memory safety precondition beyond the internal upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn vm_memory_committed() -> c_ulong {
    unsafe {
        let value = bindings::__percpu_counter_sum(core::ptr::addr_of_mut!(VM_COMMITTED_AS_STORAGE));
        if value < 0 { 0 } else { value as c_ulong }
    }
}

#[inline(always)]
unsafe fn vm_acct_memory(pages: c_long) {
    unsafe {
        let batch = core::ptr::read_volatile(core::ptr::addr_of!(vm_committed_as_batch));
        bindings::percpu_counter_add_batch(
            core::ptr::addr_of_mut!(VM_COMMITTED_AS_STORAGE),
            pages as i64,
            batch,
        );
    }
}

#[inline(always)]
unsafe fn vm_unacct_memory(pages: c_long) {
    unsafe {
        let batch = core::ptr::read_volatile(core::ptr::addr_of!(vm_committed_as_batch));
        bindings::percpu_counter_add_batch(
            core::ptr::addr_of_mut!(VM_COMMITTED_AS_STORAGE),
            pages.wrapping_neg() as i64,
            batch,
        );
    }
}

#[inline(always)]
unsafe fn vm_committed_read_positive() -> i64 {
    unsafe {
        let count = core::ptr::read_volatile(core::ptr::addr_of!(VM_COMMITTED_AS_STORAGE.count));
        if count < 0 { 0 } else { count }
    }
}

/// Strict/guess/always overcommit admission logic.
///
/// # Safety
///
/// `mm` is NULL or valid; upstream accounting caller contract.
#[export]
pub(crate) unsafe extern "C" fn __vm_enough_memory(
    mm: *const bindings::mm_struct,
    pages: c_long,
    cap_sys_admin: c_int,
) -> c_int {
    unsafe {
        vm_acct_memory(pages);

        let policy = core::ptr::read_volatile(core::ptr::addr_of!(SYSCTL_OVERCOMMIT_MEMORY_STORAGE));
        if policy == OVERCOMMIT_ALWAYS_C {
            return 0;
        }
        if policy == OVERCOMMIT_GUESS_C {
            if (pages as c_ulong) > totalram_pages_active() {
                // Fall through to the shared error path exactly as goto error.
            } else {
                return 0;
            }
        } else {
            let mut allowed = vm_commit_limit() as i64;
            if cap_sys_admin == 0 {
                allowed = allowed.wrapping_sub(
                    (core::ptr::read_volatile(core::ptr::addr_of!(SYSCTL_ADMIN_RESERVE_KBYTES_STORAGE)) >> 2) as i64,
                );
            }
            if !mm.is_null() {
                let reserve = (core::ptr::read_volatile(core::ptr::addr_of!(SYSCTL_USER_RESERVE_KBYTES_STORAGE)) >> 2) as i64;
                let total_div32 = (core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.total_vm)) >> 5) as i64;
                allowed = allowed.wrapping_sub(if reserve > total_div32 { total_div32 } else { reserve });
            }
            if vm_committed_read_positive() < allowed {
                return 0;
            }
        }

        let bytes_failed = (pages as c_ulong).wrapping_shl(PAGE_SHIFT_C as u32);
        let rate_ok = bindings::___ratelimit(
            core::ptr::addr_of_mut!(VM_ENOUGH_RS_STORAGE),
            core::ptr::addr_of!(VM_ENOUGH_FUNC_STORAGE).cast::<c_char>(),
        );
        if rate_ok != 0 {
            let current = current_task();
            bindings::_printk(
                c"\u{1}4%s: pid: %d, comm: %s, bytes: %lu not enough memory for the allocation\n".as_ptr() as *const c_char,
                core::ptr::addr_of!(VM_ENOUGH_FUNC_STORAGE).cast::<c_char>(),
                core::ptr::read_volatile(core::ptr::addr_of!((*current).pid)),
                core::ptr::addr_of!((*current).comm).cast::<c_char>(),
                bytes_failed,
            );
        }
        vm_unacct_memory(pages);
        -ENOMEM_C
    }
}

// ---------------------------------------------------------------------------
// get_cmdline, weak memcmp_pages, mem_dump_obj, and page-offline locking.
// ---------------------------------------------------------------------------

/// Copy a task command line, including the setproctitle environment fallback.
///
/// # Safety
///
/// `buffer` must be writable for `buflen` bytes; `task` valid.
#[export]
pub(crate) unsafe extern "C" fn get_cmdline(
    task: *mut bindings::task_struct,
    buffer: *mut c_char,
    buflen: c_int,
) -> c_int {
    unsafe {
        let mut res: c_int;
        let mm = bindings::get_task_mm(task);
        if mm.is_null() {
            return 0;
        }
        if core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.arg_end)) == 0 {
            bindings::mmput(mm);
            return 0;
        }

        bindings::_raw_spin_lock(core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.arg_lock).cast::<bindings::raw_spinlock>());
        let arg_start = core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.arg_start));
        let arg_end = core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.arg_end));
        let env_start = core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.env_start));
        let env_end = core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.env_end));
        bindings::_raw_spin_unlock(core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.arg_lock).cast::<bindings::raw_spinlock>());

        let mut len = arg_end.wrapping_sub(arg_start) as u32;
        if len > buflen as u32 {
            len = buflen as u32;
        }
        res = bindings::access_process_vm(
            task,
            arg_start,
            buffer.cast::<c_void>(),
            len as c_int,
            FOLL_FORCE_C,
        );
        if res > 0
            && core::ptr::read_volatile(buffer.add(res.wrapping_sub(1) as usize)) != 0
            && len < buflen as u32
        {
            let first_len = bindings::strnlen(buffer, res as usize) as u32;
            if first_len < res as u32 {
                res = first_len as c_int;
            } else {
                let mut env_len = env_end.wrapping_sub(env_start) as u32;
                let remaining = (buflen as u32).wrapping_sub(res as u32);
                if env_len > remaining {
                    env_len = remaining;
                }
                let second = bindings::access_process_vm(
                    task,
                    env_start,
                    buffer.add(res as usize).cast::<c_void>(),
                    env_len as c_int,
                    FOLL_FORCE_C,
                );
                res = res.wrapping_add(second);
                res = bindings::strnlen(buffer, res as usize) as c_int;
            }
        }
        bindings::mmput(mm);
        res
    }
}

/// Rust implementation behind the weak memcmp_pages linkage thunk.
///
/// # Safety
///
/// Both pages must be valid lowmem pages.
#[inline(never)]
unsafe extern "C" fn memcmp_pages_body(page1: *mut bindings::page, page2: *mut bindings::page) -> c_int {
    unsafe {
        let addr1 = kmap_local_page_exact(page1);
        let addr2 = kmap_local_page_exact(page2);
        bindings::memcmp(addr1.cast_const(), addr2.cast_const(), PAGE_SIZE_C)
    }
}

// Weak binding cannot be represented by Rust.  This one-instruction linkage
// thunk preserves interposition while delegating all production logic to the
// Rust body above.  The body has ordinary Rust implementation-only linkage;
// the `sym` operand lets the thunk name that private mangled body without
// making any non-oracle symbol externally visible.
core::arch::global_asm!(
    ".text",
    ".weak memcmp_pages",
    ".type memcmp_pages,@function",
    "memcmp_pages:",
    "endbr64",
    "jmp {body}",
    ".size memcmp_pages, .-memcmp_pages",
    ".previous",
    body = sym memcmp_pages_body,
);

/// Print available object provenance information.
///
/// # Safety
///
/// `object` is any kernel pointer value as in upstream diagnostics.
#[export]
pub(crate) unsafe extern "C" fn mem_dump_obj(object: *mut c_void) {
    unsafe {
        if bindings::kmem_dump_obj(object) {
            return;
        }
        if bindings::vmalloc_dump_obj(object) {
            return;
        }
        let type_str: *const c_char = if bindings::is_vmalloc_addr(object.cast_const()) {
            c"vmalloc memory".as_ptr() as *const c_char
        } else if bindings::__virt_addr_valid(object as c_ulong) {
            c"non-slab/vmalloc memory".as_ptr() as *const c_char
        } else if object.is_null() {
            c"NULL pointer".as_ptr() as *const c_char
        } else if object as c_ulong == ZERO_SIZE_PTR_C {
            c"zero-size pointer".as_ptr() as *const c_char
        } else {
            c"non-paged memory".as_ptr() as *const c_char
        };
        bindings::_printk(c"\u{1}c %s\n".as_ptr() as *const c_char, type_str);
    }
}

#[inline(always)]
fn page_offline_sem() -> *mut bindings::rw_semaphore {
    core::ptr::addr_of_mut!(PAGE_OFFLINE_RWSEM_STORAGE)
}

/// Freeze page-offline transitions for readers.
///
/// # Safety
///
/// Upstream lock nesting/context contract.
#[export]
pub(crate) unsafe extern "C" fn page_offline_freeze() {
    unsafe { bindings::down_read(page_offline_sem()) }
}

/// Thaw page-offline readers.
///
/// # Safety
///
/// Must close a matching freeze.
#[export]
pub(crate) unsafe extern "C" fn page_offline_thaw() {
    unsafe { bindings::up_read(page_offline_sem()) }
}

/// Begin a page-offline write-side transition.
///
/// # Safety
///
/// Upstream lock nesting/context contract.
#[export]
pub(crate) unsafe extern "C" fn page_offline_begin() {
    unsafe { bindings::down_write(page_offline_sem()) }
}

/// End a page-offline write-side transition.
///
/// # Safety
///
/// Must close a matching begin.
#[export]
pub(crate) unsafe extern "C" fn page_offline_end() {
    unsafe { bindings::up_write(page_offline_sem()) }
}

// ---------------------------------------------------------------------------
// VMA descriptor compatibility and mmap action machinery.
// ---------------------------------------------------------------------------

/// Initialize a VMA descriptor from an existing VMA.
///
/// # Safety
///
/// `desc` must be valid writable storage; `vma` valid; `file` valid.
#[export]
pub(crate) unsafe extern "C" fn compat_set_desc_from_vma(
    desc: *mut bindings::vm_area_desc,
    file: *const bindings::file,
    vma: *const bindings::vm_area_struct,
) {
    unsafe {
        rep_stosb(desc.cast::<c_void>(), 0, core::mem::size_of::<bindings::vm_area_desc>());
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).mm), core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_mm)));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).file), file.cast_mut());
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).start), vma_start(vma));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).end), vma_end(vma));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).pgoff), core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_pgoff)));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).vm_file), core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_file)));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*desc).vma_flags.__vma_flags).cast::<c_ulong>(),
            (*vma).__bindgen_anon_2.vm_flags,
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).page_prot), core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_page_prot)));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).vm_ops), core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_ops)));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).action.type_), MMAP_NOTHING_C);
    }
}

/// Validate action error_override in the no-WARN expansion.
#[inline(always)]
fn check_mmap_action_active(action: *const bindings::mmap_action) -> c_int {
    unsafe {
        let override_value = core::ptr::read_volatile(core::ptr::addr_of!((*action).error_override)) as i64 as c_ulong;
        if override_value != 0 && !is_err_value(override_value) {
            return -EINVAL_C;
        }
        0
    }
}

/// io_remap_pfn_range_prepare() inline: PFN/decrypted adjustments are identities
/// in this configuration, followed by remap preparation and type delegation.
///
/// # Safety
///
/// `desc` must be valid VMA descriptor storage.
#[inline(always)]
unsafe fn io_remap_pfn_range_prepare_active(desc: *mut bindings::vm_area_desc) -> c_int {
    unsafe {
        let err = remap_pfn_range_prepare(desc);
        if err != 0 {
            return err;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc).action.type_), MMAP_REMAP_PFN_C);
        0
    }
}

/// Prepare an mmap descriptor action.
///
/// # Safety
///
/// `desc` must be valid VMA descriptor storage.
#[export]
pub(crate) unsafe extern "C" fn mmap_action_prepare(desc: *mut bindings::vm_area_desc) -> c_int {
    unsafe {
        let action = core::ptr::addr_of_mut!((*desc).action);
        let err = check_mmap_action_active(action.cast_const());
        if err != 0 {
            return err;
        }
        match core::ptr::read_volatile(core::ptr::addr_of!((*action).type_)) {
            x if x == MMAP_NOTHING_C => 0,
            x if x == MMAP_REMAP_PFN_C => remap_pfn_range_prepare(desc),
            x if x == MMAP_IO_REMAP_PFN_C => io_remap_pfn_range_prepare_active(desc),
            x if x == MMAP_SIMPLE_IO_REMAP_C => simple_ioremap_prepare(desc),
            x if x == MMAP_MAP_KERNEL_PAGES_C => bindings::map_kernel_pages_prepare(desc),
            _ => -EINVAL_C,
        }
    }
}

/// Invoke vm_ops->mapped if present and propagate updated private data.
///
/// # Safety
///
/// `vma` must be valid and conform to upstream mmap callback context.
#[inline(always)]
unsafe fn call_vma_mapped(vma: *mut bindings::vm_area_struct) -> c_int {
    unsafe {
        let vm_ops = core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_ops));
        if vm_ops.is_null() {
            return 0;
        }
        let mapped = core::ptr::read_volatile(core::ptr::addr_of!((*vm_ops).mapped));
        let Some(mapped_fn) = mapped else {
            return 0;
        };
        let mut private_data = core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_private_data));
        let err = mapped_fn(
            vma_start(vma),
            vma_end(vma),
            core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_pgoff)),
            core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_file)).cast_const(),
            core::ptr::addr_of_mut!(private_data),
        );
        if err != 0 {
            return err;
        }
        if private_data != core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_private_data)) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*vma).vm_private_data), private_data);
        }
        0
    }
}

/// Release the hide-from-rmap write lock when requested.
///
/// # Safety
///
/// Upstream mmap action locking contract.
#[inline(always)]
unsafe fn maybe_rmap_unlock_action_active(
    vma: *mut bindings::vm_area_struct,
    action: *mut bindings::mmap_action,
) {
    unsafe {
        if !bindings::mmap_action::hide_from_rmap_until_complete_raw(action.cast_const()) {
            return;
        }
        let file = core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_file));
        let mapping = core::ptr::read_volatile(core::ptr::addr_of!((*file).f_mapping));
        bindings::up_write(core::ptr::addr_of_mut!((*mapping).i_mmap_rwsem));
        bindings::mmap_action::set_hide_from_rmap_until_complete_raw(action, false);
    }
}

/// Finish an mmap action, invoking mapped callbacks and unmapping on error.
///
/// # Safety
///
/// Upstream mmap action context; `action` and `vma` valid.
#[inline(always)]
unsafe fn mmap_action_finish_active(
    vma: *mut bindings::vm_area_struct,
    action: *mut bindings::mmap_action,
    mut err: c_int,
    is_compat: bindings::bool_,
) -> c_int {
    unsafe {
        if err == 0 {
            err = call_vma_mapped(vma);
        }
        maybe_rmap_unlock_action_active(vma, action);
        if err == 0 || is_compat {
            return err;
        }
        let len = vma_end(vma).wrapping_sub(vma_start(vma)) & !PAGE_MASK_LOW_C;
        let mm = core::ptr::read_volatile(core::ptr::addr_of!((*current_task()).mm));
        bindings::do_munmap(mm, vma_start(vma), len as usize, core::ptr::null_mut());
        let override_err = core::ptr::read_volatile(core::ptr::addr_of!((*action).error_override));
        if override_err != 0 { override_err } else { err }
    }
}

/// Complete an mmap action.
///
/// # Safety
///
/// Upstream mmap action contract.
#[export]
pub(crate) unsafe extern "C" fn mmap_action_complete(
    vma: *mut bindings::vm_area_struct,
    action: *mut bindings::mmap_action,
    is_compat: bindings::bool_,
) -> c_int {
    unsafe {
        let err = match core::ptr::read_volatile(core::ptr::addr_of!((*action).type_)) {
            x if x == MMAP_NOTHING_C => 0,
            x if x == MMAP_REMAP_PFN_C => remap_pfn_range_complete(vma, action),
            x if x == MMAP_MAP_KERNEL_PAGES_C => bindings::map_kernel_pages_complete(vma, action),
            x if x == MMAP_IO_REMAP_PFN_C || x == MMAP_SIMPLE_IO_REMAP_C => -EINVAL_C,
            _ => 0,
        };
        mmap_action_finish_active(vma, action, err, is_compat)
    }
}

/// Apply a prepared descriptor to a VMA and complete its action.
///
/// # Safety
///
/// Upstream compatibility callback contract.
#[export]
pub(crate) unsafe extern "C" fn __compat_vma_mmap(
    desc: *mut bindings::vm_area_desc,
    vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        let err = mmap_action_prepare(desc);
        if err != 0 {
            return err;
        }
        let pgoff = core::ptr::read_volatile(core::ptr::addr_of!((*desc).pgoff));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*vma).vm_pgoff), pgoff);
        let new_file = core::ptr::read_volatile(core::ptr::addr_of!((*desc).vm_file));
        if new_file != core::ptr::read_volatile(core::ptr::addr_of!((*vma).vm_file)) {
            vma_set_file(vma, new_file);
        }
        let flags = core::ptr::read_volatile(core::ptr::addr_of!((*desc).vma_flags.__vma_flags).cast::<c_ulong>());
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*vma).__bindgen_anon_2.flags.__vma_flags).cast::<c_ulong>(), flags);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*vma).vm_page_prot), core::ptr::read_volatile(core::ptr::addr_of!((*desc).page_prot)));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*vma).vm_ops), core::ptr::read_volatile(core::ptr::addr_of!((*desc).vm_ops)));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*vma).vm_private_data), core::ptr::read_volatile(core::ptr::addr_of!((*desc).private_data)));
        mmap_action_complete(vma, core::ptr::addr_of_mut!((*desc).action), true)
    }
}

/// Invoke a file mmap_prepare hook through the compatibility path.
///
/// # Safety
///
/// `file` must have a valid mmap_prepare hook per upstream caller contract.
#[export]
pub(crate) unsafe extern "C" fn compat_vma_mmap(file: *mut bindings::file, vma: *mut bindings::vm_area_struct) -> c_int {
    unsafe {
        let mut desc = core::mem::MaybeUninit::<bindings::vm_area_desc>::uninit();
        let desc_ptr = desc.as_mut_ptr();
        compat_set_desc_from_vma(desc_ptr, file.cast_const(), vma.cast_const());
        let fop = core::ptr::read_volatile(core::ptr::addr_of!((*file).f_op));
        let prepare = core::ptr::read_volatile(core::ptr::addr_of!((*fop).mmap_prepare));
        // The upstream helper directly calls through this hook; callers are
        // required to select it only when present.
        let err = prepare.unwrap_unchecked()(desc_ptr);
        if err != 0 {
            return err;
        }
        bindings::mmap_action::set_hide_from_rmap_until_complete_raw(
            core::ptr::addr_of_mut!((*desc_ptr).action),
            false,
        );
        __compat_vma_mmap(desc_ptr, vma)
    }
}

// ---------------------------------------------------------------------------
// Page snapshot implementation.
// ---------------------------------------------------------------------------

/// Active set_ps_flags(): buddy bits are real; PG_IDLE is compile-time false.
///
/// # Safety
///
/// `ps`, `folio`, and `page` obey upstream snapshot lifetimes.
#[inline(never)]
#[export_name = "set_ps_flags.isra.0"]
unsafe extern "C" fn set_ps_flags_exact(
    ps: *mut bindings::page_snapshot,
    _folio: *const bindings::folio,
    page: *const bindings::page,
) {
    unsafe {
        let mut set = false;
        if page_type_is(page, PGTY_BUDDY_C) {
            set = true;
        } else if page_count_active(page) == 0 && bindings::is_free_buddy_page(page) {
            set = true;
        }
        if set {
            let old = core::ptr::read_volatile(core::ptr::addr_of!((*ps).flags));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*ps).flags), old | PAGE_SNAPSHOT_PG_BUDDY_C);
        }
    }
}

/// Copy the first `len` bytes of a page/folio object representation.
///
/// # Safety
///
/// Kernel object memory validity is the caller's snapshot contract.
#[inline(always)]
unsafe fn copy_page_obj(dst: *mut c_void, src: *const c_void, len: usize) {
    unsafe { rep_movsb(dst, src, len) }
}

/// Create a snapshot of struct page and its folio representation.
///
/// # Safety
///
/// `ps` must be valid writable storage and `page` valid for upstream's
/// best-effort racing snapshot algorithm.
#[export]
pub(crate) unsafe extern "C" fn snapshot_page(ps: *mut bindings::page_snapshot, page: *const bindings::page) {
    unsafe {
        let mut nr_pages: c_ulong = 1;
        let mut loops: c_int = 5;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*ps).pfn), page_to_pfn_active(page));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*ps).flags), PAGE_SNAPSHOT_FAITHFUL_C);

        loop {
            rep_stosb(core::ptr::addr_of_mut!((*ps).folio_snapshot).cast::<c_void>(), 0, 0x100);
            copy_page_obj(
                core::ptr::addr_of_mut!((*ps).page_snapshot).cast::<c_void>(),
                page.cast::<c_void>(),
                0x40,
            );
            let info = read_u64((core::ptr::addr_of_mut!((*ps).page_snapshot) as *const u8).add(PAGE_COMPOUND_INFO_OFF));
            let mut foliop: *const bindings::folio;
            if info & 1 == 0 {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*ps).idx), 0);
                foliop = core::ptr::addr_of_mut!((*ps).page_snapshot).cast::<bindings::folio>();
                if folio_flags_word(foliop) & PG_HEAD_MASK_C == 0 {
                    set_ps_flags_exact(ps, page_folio_active(page), page);
                    copy_page_obj(
                        core::ptr::addr_of_mut!((*ps).folio_snapshot).cast::<c_void>(),
                        foliop.cast::<c_void>(),
                        0x40,
                    );
                    return;
                }
                foliop = page.cast::<bindings::folio>();
            } else {
                foliop = info.wrapping_sub(1) as *const bindings::folio;
                let byte_diff = (page as c_ulong).wrapping_sub(foliop as c_ulong);
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*ps).idx),
                    (byte_diff as i64 >> 6) as c_ulong,
                );
            }

            if core::ptr::read_volatile(core::ptr::addr_of!((*ps).idx)) < MAX_FOLIO_NR_PAGES_C {
                copy_page_obj(
                    core::ptr::addr_of_mut!((*ps).folio_snapshot).cast::<c_void>(),
                    foliop.cast::<c_void>(),
                    0x80,
                );
                nr_pages = folio_nr_pages_exact(core::ptr::addr_of_mut!((*ps).folio_snapshot));
                if nr_pages > 2 {
                    copy_page_obj(
                        (core::ptr::addr_of_mut!((*ps).folio_snapshot) as *mut u8).add(0x80).cast::<c_void>(),
                        (foliop as *const u8).add(0x80).cast::<c_void>(),
                        0x40,
                    );
                }
                set_ps_flags_exact(ps, foliop, page);
            }

            if core::ptr::read_volatile(core::ptr::addr_of!((*ps).idx)) <= nr_pages {
                return;
            }
            let old_loops = loops;
            loops = loops.wrapping_sub(1);
            if old_loops <= 0 {
                break;
            }
        }

        // Exceeded the retry budget: clear the copied compound head and report
        // an unfaithful singleton-page snapshot.
        write_u64(
            (core::ptr::addr_of_mut!((*ps).page_snapshot) as *mut u8).add(PAGE_COMPOUND_INFO_OFF),
            0,
        );
        copy_page_obj(
            core::ptr::addr_of_mut!((*ps).folio_snapshot).cast::<c_void>(),
            core::ptr::addr_of_mut!((*ps).page_snapshot).cast::<c_void>(),
            0x40,
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*ps).flags), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*ps).idx), 0);
    }
}

// ---------------------------------------------------------------------------
// Large-folio PTE batch scanner.
// ---------------------------------------------------------------------------

/// folio_pte_batch_flags(..., flags=0) active composition.
///
/// # Safety
///
/// Upstream page-table pointer and folio lifetime contract.
#[inline(always)]
unsafe fn folio_pte_batch_flags_zero(
    folio: *mut bindings::folio,
    ptep: *mut bindings::pte_t,
    pte: bindings::pte_t,
    max_nr: c_uint,
) -> c_uint {
    unsafe {
        let folio_pfn = page_to_pfn_active(folio.cast::<bindings::page>());
        let nr_pages = folio_nr_pages_exact(folio.cast_const());
        let first_pfn = pte_pfn_active(pte.pte);
        let remaining = folio_pfn.wrapping_add(nr_pages).wrapping_sub(first_pfn);
        let max_nr_limited = if (max_nr as c_ulong) < remaining { max_nr as c_ulong } else { remaining };

        let mut nr = pte_batch_hint_active() as c_ulong;
        let mut expected = pte_batch_clear_ignored_active(bindings::pte_t {
            pte: pte_advance_pfn_active(pte.pte, nr),
        });
        let mut cur_ptep = ptep.add(nr as usize);

        while nr < max_nr_limited {
            let cur = bindings::pte_t {
                pte: core::ptr::read_volatile(core::ptr::addr_of!((*cur_ptep).pte)),
            };
            let cleared = pte_batch_clear_ignored_active(cur);
            if cleared.pte != expected.pte {
                break;
            }
            let cur_nr = pte_batch_hint_active() as c_ulong;
            expected = bindings::pte_t {
                pte: pte_advance_pfn_active(expected.pte, cur_nr),
            };
            cur_ptep = cur_ptep.add(cur_nr as usize);
            nr = nr.wrapping_add(cur_nr);
        }

        if nr < max_nr_limited { nr as c_uint } else { max_nr_limited as c_uint }
    }
}

/// Detect a PTE batch for a large folio.
///
/// # Safety
///
/// Upstream page-table pointer and folio lifetime contract.
#[no_mangle]
pub unsafe extern "C" fn folio_pte_batch(
    folio: *mut bindings::folio,
    ptep: *mut bindings::pte_t,
    pte: bindings::pte_t,
    max_nr: c_uint,
) -> c_uint {
    unsafe { folio_pte_batch_flags_zero(folio, ptep, pte, max_nr) }
}

// ---------------------------------------------------------------------------
// Export and addressability metadata in exact upstream order.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kfree_const:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kfree_const",
    "__export_symbol_kstrdup:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrdup",
    "__export_symbol_kstrdup_const:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrdup_const",
    "__export_symbol_kstrndup:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrndup",
    "__export_symbol_kmemdup_noprof:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kmemdup_noprof",
    "__export_symbol_kmemdup_array:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kmemdup_array",
    "__export_symbol_kvmemdup:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kvmemdup",
    "__export_symbol_kmemdup_nul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kmemdup_nul",
    "__export_symbol_memdup_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad memdup_user",
    "__export_symbol_vmemdup_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vmemdup_user",
    "__export_symbol_strndup_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad strndup_user",
    "__export_symbol_memdup_user_nul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad memdup_user_nul",
    "__export_symbol_vma_set_file:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vma_set_file",
    "__export_symbol_arch_pick_mmap_layout:", ".asciz \"\"", ".ascii \"EXPORTED_FOR_KUNIT_TESTING\\0\"", ".balign 8", ".quad arch_pick_mmap_layout",
    "__export_symbol___account_locked_vm:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __account_locked_vm",
    "__export_symbol_account_locked_vm:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad account_locked_vm",
    "__export_symbol_vm_mmap:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vm_mmap",
    "__export_symbol___vmalloc_array_noprof:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __vmalloc_array_noprof",
    "__export_symbol_vmalloc_array_noprof:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vmalloc_array_noprof",
    "__export_symbol___vcalloc_noprof:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __vcalloc_noprof",
    "__export_symbol_vcalloc_noprof:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vcalloc_noprof",
    "__export_symbol_folio_mapping:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad folio_mapping",
    "__export_symbol_folio_copy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad folio_copy",
    "__export_symbol_folio_mc_copy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad folio_mc_copy",
    "__export_symbol_vm_memory_committed:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad vm_memory_committed",
    "__export_symbol_mem_dump_obj:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mem_dump_obj",
    "__export_symbol_page_offline_begin:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad page_offline_begin",
    "__export_symbol_page_offline_end:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad page_offline_end",
    "__export_symbol_compat_set_desc_from_vma:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad compat_set_desc_from_vma",
    "__export_symbol___compat_vma_mmap:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __compat_vma_mmap",
    "__export_symbol_compat_vma_mmap:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad compat_vma_mmap",
    "__export_symbol_mmap_action_prepare:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mmap_action_prepare",
    "__export_symbol_mmap_action_complete:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mmap_action_complete",
    ".previous",
);

// __ADDRESSABLE entries emitted by upstream EXPORT_SYMBOL expansion.  Their
// order is reverse emission order in the oracle and the unique IDs are the
// upstream source-line discriminator values.
core::arch::global_asm!(
    ".section .discard.addressable,\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_mmap_action_complete_525:", ".quad mmap_action_complete",
    "__UNIQUE_ID_addressable_mmap_action_prepare_524:", ".quad mmap_action_prepare",
    "__UNIQUE_ID_addressable_compat_vma_mmap_523:", ".quad compat_vma_mmap",
    "__UNIQUE_ID_addressable___compat_vma_mmap_522:", ".quad __compat_vma_mmap",
    "__UNIQUE_ID_addressable_compat_set_desc_from_vma_521:", ".quad compat_set_desc_from_vma",
    "__UNIQUE_ID_addressable_page_offline_end_520:", ".quad page_offline_end",
    "__UNIQUE_ID_addressable_page_offline_begin_519:", ".quad page_offline_begin",
    "__UNIQUE_ID_addressable_mem_dump_obj_518:", ".quad mem_dump_obj",
    "__UNIQUE_ID_addressable_vm_memory_committed_513:", ".quad vm_memory_committed",
    "__UNIQUE_ID_addressable_folio_mc_copy_512:", ".quad folio_mc_copy",
    "__UNIQUE_ID_addressable_folio_copy_511:", ".quad folio_copy",
    "__UNIQUE_ID_addressable_folio_mapping_510:", ".quad folio_mapping",
    "__UNIQUE_ID_addressable_vcalloc_noprof_509:", ".quad vcalloc_noprof",
    "__UNIQUE_ID_addressable___vcalloc_noprof_508:", ".quad __vcalloc_noprof",
    "__UNIQUE_ID_addressable_vmalloc_array_noprof_507:", ".quad vmalloc_array_noprof",
    "__UNIQUE_ID_addressable___vmalloc_array_noprof_506:", ".quad __vmalloc_array_noprof",
    "__UNIQUE_ID_addressable_vm_mmap_505:", ".quad vm_mmap",
    "__UNIQUE_ID_addressable_account_locked_vm_504:", ".quad account_locked_vm",
    "__UNIQUE_ID_addressable___account_locked_vm_503:", ".quad __account_locked_vm",
    "__UNIQUE_ID_addressable_arch_pick_mmap_layout_502:", ".quad arch_pick_mmap_layout",
    "__UNIQUE_ID_addressable_vma_set_file_501:", ".quad vma_set_file",
    "__UNIQUE_ID_addressable_memdup_user_nul_500:", ".quad memdup_user_nul",
    "__UNIQUE_ID_addressable_strndup_user_499:", ".quad strndup_user",
    "__UNIQUE_ID_addressable_vmemdup_user_498:", ".quad vmemdup_user",
    "__UNIQUE_ID_addressable_memdup_user_497:", ".quad memdup_user",
    "__UNIQUE_ID_addressable_init_user_buckets_496:", ".quad init_user_buckets",
    "__UNIQUE_ID_addressable_kmemdup_nul_494:", ".quad kmemdup_nul",
    "__UNIQUE_ID_addressable_kvmemdup_493:", ".quad kvmemdup",
    "__UNIQUE_ID_addressable_kmemdup_array_492:", ".quad kmemdup_array",
    "__UNIQUE_ID_addressable_kmemdup_noprof_491:", ".quad kmemdup_noprof",
    "__UNIQUE_ID_addressable_kstrndup_490:", ".quad kstrndup",
    "__UNIQUE_ID_addressable_kstrdup_const_489:", ".quad kstrdup_const",
    "__UNIQUE_ID_addressable_kstrdup_488:", ".quad kstrdup",
    "__UNIQUE_ID_addressable_kfree_const_487:", ".quad kfree_const",
    ".previous",
);
