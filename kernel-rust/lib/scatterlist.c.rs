// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/scatterlist.c`.
//!
//! Active-configuration composition facts verified against the pristine
//! x86-64 oracle object:
//!
//! * `CONFIG_NEED_SG_DMA_LENGTH=y`; `struct scatterlist` is 32 bytes and
//!   `dma_length` is the byte-24 word.  `CONFIG_NEED_SG_DMA_FLAGS` is absent.
//! * `CONFIG_DEBUG_SG`, `CONFIG_DEBUG_VIRTUAL`, `CONFIG_DEBUG_KMEMLEAK`,
//!   `CONFIG_ARCH_NO_SG_CHAIN`, `CONFIG_ZONE_DEVICE`, `CONFIG_HUGETLB_PAGE`,
//!   and `CONFIG_HIGHMEM` are inactive.  Their validation, kmemleak,
//!   zone-device, hugetlb, and highmem branches compile away exactly as in
//!   the oracle.  `CONFIG_SG_SPLIT` is inactive, so `sg_split` is not part
//!   of this translation unit's active object interface.
//! * `CONFIG_BUG` is unset.  x86 `BUG_ON` is still the bare `ud2` trap, but
//!   `WARN_ON*` is only its condition value and emits no warning machinery.
//! * `CONFIG_NUMA` is unset, so `alloc_pages(gfp, order)` is the exact
//!   `alloc_pages_node_noprof(0, gfp, order)` composition visible in the
//!   oracle.  `CONFIG_PREEMPT_RCU` is unset, so the xarray read-side critical
//!   section is the current-CPU preempt-count increment/decrement sequence.
//! * On this non-highmem x86-64 build, `kmap()`/`kmap_local_page()` are the
//!   direct-map page address and their unmaps are empty.  `kmap_atomic()` is
//!   preempt-disable + pagefault-disable + direct-map address, reversed by
//!   `kunmap_atomic()`.  `flush_dcache_page()` is empty on x86.
//!
//! Unsigned C arithmetic is written explicitly as wrapping arithmetic because
//! kernel rustc is invoked with overflow checks.  Variable divisions use the
//! x86 `div` composition so a violated upstream nonzero-divisor contract
//! raises the same hardware division exception rather than entering a Rust
//! panic routine.  Copies and zero fills at the upstream memset/memcpy sites
//! use the same direction-flag-clear `rep movsb`/`rep stosb` machine engine.
//!
//! Oracle-local upstream-static symbols (`sg_next`, `sg_assign_page`,
//! `sg_kmalloc`, `sg_kfree`, `pages_are_mergeable`, and
//! `sg_miter_get_next_page`) are emitted under their exact names and are
//! localized by the oracle-driven objcopy pass.  Compiler-generated dead
//! `.discard.addressable` metadata in the C oracle is intentionally not
//! reproduced.  Export metadata itself is emitted explicitly in upstream
//! order at the end of this file.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_ulonglong, c_void};
use kernel::prelude::*;

// ---------------------------------------------------------------------------
// Exact active-layout facts.  These are not approximations: the assertions
// pin the bindgen representation consumed by this translation unit.
// ---------------------------------------------------------------------------

const _: () = assert!(core::mem::size_of::<bindings::scatterlist>() == 32);
const _: () = assert!(core::mem::align_of::<bindings::scatterlist>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, page_link) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, offset) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, length) == 12);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, dma_address) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, dma_length) == 24);

const _: () = assert!(core::mem::size_of::<bindings::sg_table>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::sg_table, sgl) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::sg_table, nents) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::sg_table, orig_nents) == 12);
const _: () = assert!(core::mem::size_of::<bindings::sg_append_table>() == 32);
const _: () = assert!(core::mem::offset_of!(bindings::sg_append_table, sgt) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::sg_append_table, prv) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::sg_append_table, total_nents) == 24);

const _: () = assert!(core::mem::size_of::<bindings::sg_page_iter>() == 24);
const _: () = assert!(core::mem::offset_of!(bindings::sg_page_iter, sg) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::sg_page_iter, sg_pgoffset) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::sg_page_iter, __nents) == 12);
const _: () = assert!(core::mem::offset_of!(bindings::sg_page_iter, __pg_advance) == 16);
const _: () = assert!(core::mem::size_of::<bindings::sg_dma_page_iter>() == 24);

const _: () = assert!(core::mem::size_of::<bindings::sg_mapping_iter>() == 72);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, page) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, addr) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, length) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, consumed) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, piter) == 32);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, __offset) == 56);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, __remaining) == 60);
const _: () = assert!(core::mem::offset_of!(bindings::sg_mapping_iter, __flags) == 64);

const _: () = assert!(core::mem::size_of::<bindings::page>() == 64);
const _: () = assert!(core::mem::size_of::<bindings::bio_vec>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::bio_vec, bv_page) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::bio_vec, bv_len) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::bio_vec, bv_offset) == 12);
const _: () = assert!(core::mem::size_of::<bindings::kvec>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::kvec, iov_base) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::kvec, iov_len) == 8);

const _: () = assert!(core::mem::size_of::<bindings::iov_iter>() == 40);
const _: () = assert!(core::mem::offset_of!(bindings::iov_iter, iter_type) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::iov_iter, iov_offset) == 8);
const _: () = assert!(core::mem::size_of::<bindings::xarray>() == 16);
const _: () = assert!(core::mem::size_of::<bindings::xa_state>() == 56);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_index) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_shift) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_sibs) == 17);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_offset) == 18);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_pad) == 19);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_node) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_alloc) == 32);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_update) == 40);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_lru) == 48);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, slots) == 40);
const _: () = assert!(core::mem::size_of::<bindings::folio_batch>() == 256);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, folios) == 8);

const _: () = assert!(core::mem::size_of::<c_uint>() == 4);
const _: () = assert!(core::mem::size_of::<c_int>() == 4);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);
const _: () = assert!(core::mem::size_of::<c_long>() == 8);
const _: () = assert!(core::mem::size_of::<usize>() == 8);

// ---------------------------------------------------------------------------
// Constants of the active upstream configuration.
// ---------------------------------------------------------------------------

const PAGE_SHIFT: u32 = 12;
const PAGE_SIZE: usize = 4096;
const PAGE_MASK: usize = !0xfffusize;
const PAGE_OFFSET_MASK: usize = 0xfff;
const SIZEOF_STRUCT_PAGE: usize = 64;
const START_KERNEL_MAP: usize = 0xffffffff_80000000;
const SG_CHAIN: c_ulong = 0x01;
const SG_END: c_ulong = 0x02;
const SG_PAGE_LINK_MASK: c_ulong = SG_CHAIN | SG_END;
const SG_MAX_SINGLE_ALLOC: c_uint = (PAGE_SIZE / core::mem::size_of::<bindings::scatterlist>()) as c_uint;
const GFP_DMA_BIT: bindings::gfp_t = 1;
const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const EIO: c_int = 5;
const INT_MAX_C: c_int = 0x7fffffff;
const ITER_UBUF: c_uint = 0;
const ITER_IOVEC: c_uint = 1;
const ITER_BVEC: c_uint = 2;
const ITER_KVEC: c_uint = 3;
const ITER_FOLIOQ: c_uint = 4;
const ITER_XARRAY: c_uint = 5;
const FOLIO_BATCH_SIZE: c_uint = 31;
const PG_HEAD_BIT: c_ulong = 1 << 6;
const XA_CHUNK_MASK: usize = 63;
const XAS_RESTART: usize = 3;
const XA_RETRY_ENTRY: usize = (256usize << 2) | 2;
const XA_ZERO_ENTRY: usize = (257usize << 2) | 2;
const MAX_ERRNO_UNSIGNED: usize = (-4095i64) as usize;

const _: () = assert!(SG_MAX_SINGLE_ALLOC == 128);

// ---------------------------------------------------------------------------
// Exact folio_queue representation.  Bindgen treats the type as opaque, but
// upstream's layout is fixed by folio_batch(31).  The padding before next
/// is repr(C)'s one-byte alignment padding after orders[31].
// ---------------------------------------------------------------------------

#[repr(C)]
struct FolioQueueExact {
    vec: bindings::folio_batch,
    orders: [u8; 31],
    next: *mut bindings::folio_queue,
    prev: *mut bindings::folio_queue,
    marks: c_ulong,
    marks2: c_ulong,
    rreq_id: c_uint,
    debug_id: c_uint,
}

const _: () = assert!(core::mem::size_of::<FolioQueueExact>() == 328);
const _: () = assert!(core::mem::align_of::<FolioQueueExact>() == 8);
const _: () = assert!(core::mem::offset_of!(FolioQueueExact, vec) == 0);
const _: () = assert!(core::mem::offset_of!(FolioQueueExact, orders) == 256);
const _: () = assert!(core::mem::offset_of!(FolioQueueExact, next) == 288);
const _: () = assert!(core::mem::offset_of!(FolioQueueExact, prev) == 296);
const _: () = assert!(core::mem::offset_of!(FolioQueueExact, marks) == 304);

// ---------------------------------------------------------------------------
// Machine primitives used by the upstream static-inline composition.
// ---------------------------------------------------------------------------

/// x86-64 unsigned 64-bit division with upstream C trap behavior.
///
/// Rust's division operator can emit a panic path for a variable divisor.
/// The C object has no such path: a zero divisor raises the hardware #DE
/// exception.  This composition preserves exactly that interface.
#[inline(always)]
fn udiv64(dividend: usize, divisor: usize) -> usize {
    let quotient: usize;
    // SAFETY: `div` consumes RDX:RAX.  RDX is zero because the C operation is
    // 64-bit unsigned division.  The divisor contract is upstream's contract;
    // violation raises the same hardware exception as the oracle.
    unsafe {
        core::arch::asm!(
            "div {divisor}",
            inout("rax") dividend => quotient,
            inout("rdx") 0u64 => _,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    quotient
}

/// `DIV_ROUND_UP(n, d)` in unsigned size_t arithmetic.
#[inline(always)]
fn div_round_up(n: usize, d: usize) -> usize {
    udiv64(n.wrapping_add(d).wrapping_sub(1), d)
}

/// Forward byte copy with the kernel ABI's direction flag clear.
///
/// # Safety
///
/// Upstream memcpy contract: both ranges are valid for `n` bytes and do not
/// overlap.  A zero count performs no access.
#[inline(always)]
unsafe fn rep_movsb(dst: *mut u8, src: *const u8, n: usize) {
    // SAFETY: caller upholds the upstream copy contract.  This is the same
    // copy instruction emitted by the oracle for these memcpys.
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rdi") dst => _,
            inout("rsi") src => _,
            inout("rcx") n => _,
            options(att_syntax, nostack),
        );
    }
}

/// Forward byte store with the kernel ABI's direction flag clear.
///
/// # Safety
///
/// `dst` must be writable for `n` bytes.  A zero count performs no access.
#[inline(always)]
unsafe fn rep_stosb(dst: *mut u8, byte: u8, n: usize) {
    // SAFETY: caller upholds the upstream memset contract.  AL is the fill
    // byte exactly as in the oracle's inlined memset sites.
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rdi") dst => _,
            inout("rcx") n => _,
            inout("rax") byte as usize => _,
            options(att_syntax, nostack),
        );
    }
}

/// Compiler barrier with no machine instruction, upstream `barrier()`.
#[inline(always)]
fn compiler_barrier() {
    // SAFETY: empty asm is the upstream compiler-only barrier composition.
    unsafe {
        core::arch::asm!("", options(nostack));
    }
}

/// x86 `BUG()` in the active no-CONFIG_BUG composition: bare `ud2`.
#[inline(always)]
unsafe fn bug_trap() -> ! {
    // SAFETY: this is the exact trap emitted by the oracle for a violated
    // impossible-branch contract.
    unsafe {
        core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
    }
}

#[inline(always)]
fn bug_on(cond: bool) {
    if cond {
        // SAFETY: the upstream contract was violated; BUG does not return.
        unsafe { bug_trap() }
    }
}

/// In this !CONFIG_BUG composition WARN_ON evaluates to its condition only.
#[inline(always)]
fn warn_on(cond: bool) -> bool {
    cond
}

/// In this !CONFIG_BUG composition WARN_ON_ONCE is exactly WARN_ON.
#[inline(always)]
fn warn_on_once(cond: bool) -> bool {
    warn_on(cond)
}

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: valid only in kernel context where %gs is the current per-cpu
    // area; this is the exact addressing mode in the oracle.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// Active-config preempt_disable(): current-CPU count increment plus compiler
/// ordering.  Preempt-dynamic and debug-preempt are both inactive.
#[inline(always)]
unsafe fn preempt_disable() {
    // SAFETY: valid in kernel context; the per-cpu preempt count is a qword
    // in the separate preempt/resched-bits configuration.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
    compiler_barrier();
}

/// Active-config preempt_enable(): compiler ordering, decrement, and a direct
/// conditional call to preempt_schedule_thunk when the count reaches zero.
#[inline(always)]
unsafe fn preempt_enable() {
    compiler_barrier();
    // SAFETY: same per-cpu composition as the oracle.  The inline control
    // flow either returns directly or after the thunk call; the C ABI clobber
    // set models the potential call exactly.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(nostack, att_syntax),
            clobber_abi("C"),
        );
    }
}

/// Non-PREEMPT_RCU rcu_read_lock(): preempt_disable().
#[inline(always)]
unsafe fn rcu_read_lock_exact() {
    unsafe { preempt_disable() }
}

/// Non-PREEMPT_RCU rcu_read_unlock(): preempt_enable(); strict grace-period
/// support is inactive.
#[inline(always)]
unsafe fn rcu_read_unlock_exact() {
    unsafe { preempt_enable() }
}

/// pagefault_disable(): increment current->pagefault_disabled then barrier.
#[inline(always)]
unsafe fn pagefault_disable() {
    // SAFETY: current is valid task storage in kernel context.  The wrapping
    // operation avoids introducing a Rust panic path absent from C.
    unsafe {
        let current = get_current();
        let slot = core::ptr::addr_of_mut!((*current).pagefault_disabled);
        core::ptr::write(slot, core::ptr::read(slot).wrapping_add(1));
    }
    compiler_barrier();
}

/// pagefault_enable(): barrier then decrement current->pagefault_disabled.
#[inline(always)]
unsafe fn pagefault_enable() {
    compiler_barrier();
    // SAFETY: same storage and wrapping-machine composition as disable.
    unsafe {
        let current = get_current();
        let slot = core::ptr::addr_of_mut!((*current).pagefault_disabled);
        core::ptr::write(slot, core::ptr::read(slot).wrapping_sub(1));
    }
}

/// pagefault_disabled(): current->pagefault_disabled != 0.
#[inline(always)]
unsafe fn pagefault_disabled() -> bool {
    // SAFETY: current is valid kernel task storage.
    unsafe { (*get_current()).pagefault_disabled != 0 }
}

/// x86 `__phys_addr_nodebug` carry-trick composition.
#[inline(always)]
unsafe fn virt_to_phys(addr: usize) -> usize {
    let y = addr.wrapping_sub(START_KERNEL_MAP);
    // SAFETY: these are initialized kernel memory-model variables read as
    // ordinary storage exactly as upstream does.
    let (phys_base, page_offset_base) = unsafe { (bindings::phys_base, bindings::page_offset_base) };
    let base = if addr > y {
        phys_base
    } else {
        START_KERNEL_MAP.wrapping_sub(page_offset_base)
    };
    y.wrapping_add(base)
}

/// x86 vmemmap `virt_to_page` composition.
#[inline(always)]
unsafe fn virt_to_page(addr: *const c_void) -> *mut bindings::page {
    // SAFETY: caller supplies an address for which upstream virt_to_page is
    // valid; vmemmap_base is initialized kernel memory-model storage.
    unsafe {
        let phys = virt_to_phys(addr as usize);
        let pfn = phys >> PAGE_SHIFT;
        (bindings::vmemmap_base as usize)
            .wrapping_add(pfn.wrapping_mul(SIZEOF_STRUCT_PAGE)) as *mut bindings::page
    }
}

/// x86 vmemmap `page_to_pfn` composition using the 64-byte struct-page stride.
#[inline(always)]
unsafe fn page_to_pfn(page: *mut bindings::page) -> usize {
    // SAFETY: vmemmap_base is initialized kernel memory-model storage.
    unsafe {
        let diff = (page as usize).wrapping_sub(bindings::vmemmap_base as usize);
        ((diff as isize) >> 6) as usize
    }
}

/// x86 vmemmap `pfn_to_page` composition.
#[inline(always)]
unsafe fn pfn_to_page(pfn: usize) -> *mut bindings::page {
    // SAFETY: vmemmap_base is initialized kernel memory-model storage.
    unsafe {
        (bindings::vmemmap_base as usize)
            .wrapping_add(pfn.wrapping_mul(SIZEOF_STRUCT_PAGE)) as *mut bindings::page
    }
}

/// Physical address of the start of a page in this memory model.
#[inline(always)]
unsafe fn page_to_phys(page: *mut bindings::page) -> usize {
    unsafe { page_to_pfn(page).wrapping_shl(PAGE_SHIFT) }
}

/// Direct-map address of a page, `page_address()` with debug/virtual off.
#[inline(always)]
unsafe fn page_address(page: *mut bindings::page) -> *mut c_void {
    // SAFETY: page_offset_base is initialized kernel memory-model storage.
    unsafe {
        page_to_phys(page)
            .wrapping_add(bindings::page_offset_base as usize) as *mut c_void
    }
}

/// offset_in_page(): low twelve address bits.
#[inline(always)]
fn offset_in_page(addr: *const c_void) -> c_uint {
    ((addr as usize) & PAGE_OFFSET_MASK) as c_uint
}

/// Non-highmem kmap(): direct-map page address; might_sleep is object-empty
/// in this configuration.
#[inline(always)]
unsafe fn kmap(page: *mut bindings::page) -> *mut c_void {
    unsafe { page_address(page) }
}

/// Non-highmem kunmap(): empty.
#[inline(always)]
unsafe fn kunmap(_page: *mut bindings::page) {}

/// Non-highmem kmap_local_page(): direct-map page address.
#[inline(always)]
unsafe fn kmap_local_page(page: *mut bindings::page) -> *mut c_void {
    unsafe { page_address(page) }
}

/// Non-highmem kunmap_local(): empty.
#[inline(always)]
unsafe fn kunmap_local(_addr: *mut c_void) {}

/// Non-highmem kmap_atomic(): preempt-disable, pagefault-disable, direct map.
#[inline(always)]
unsafe fn kmap_atomic(page: *mut bindings::page) -> *mut c_void {
    unsafe {
        preempt_disable();
        pagefault_disable();
        page_address(page)
    }
}

/// Reverse of kmap_atomic() in the active non-highmem composition.
#[inline(always)]
unsafe fn kunmap_atomic(_addr: *mut c_void) {
    unsafe {
        pagefault_enable();
        preempt_enable();
    }
}

/// x86 flush_dcache_page(): empty in this configuration.
#[inline(always)]
unsafe fn flush_dcache_page(_page: *mut bindings::page) {}

/// Error-pointer encoding used by upstream err.h.
#[inline(always)]
fn err_ptr(err: c_long) -> *mut c_void {
    err as usize as *mut c_void
}

/// Error-pointer decoding used by upstream err.h.
#[inline(always)]
fn ptr_err(ptr: *const c_void) -> c_long {
    ptr as usize as c_long
}

/// IS_ERR(ptr): unsigned comparison against -MAX_ERRNO.
#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= MAX_ERRNO_UNSIGNED
}

// ---------------------------------------------------------------------------
// Scatterlist inline primitives.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn __sg_flags(sg: *mut bindings::scatterlist) -> c_ulong {
    // SAFETY: caller supplies a valid scatterlist entry.
    unsafe { (*sg).page_link & SG_PAGE_LINK_MASK }
}

#[inline(always)]
unsafe fn sg_is_chain(sg: *mut bindings::scatterlist) -> bool {
    // SAFETY: caller supplies a valid scatterlist entry.
    unsafe { (__sg_flags(sg) & SG_CHAIN) != 0 }
}

#[inline(always)]
unsafe fn sg_is_last(sg: *mut bindings::scatterlist) -> bool {
    // SAFETY: caller supplies a valid scatterlist entry.
    unsafe { (__sg_flags(sg) & SG_END) != 0 }
}

#[inline(always)]
unsafe fn sg_chain_ptr(sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    // SAFETY: caller supplies a valid chain entry.
    unsafe { ((*sg).page_link & !SG_PAGE_LINK_MASK) as *mut bindings::scatterlist }
}

/// Oracle-local upstream-static `sg_next`.
#[inline(never)]
#[export_name = "sg_next"]
unsafe extern "C" fn sg_next(mut sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    // SAFETY: caller supplies a valid scatterlist entry.
    unsafe {
        if sg_is_last(sg) {
            return core::ptr::null_mut();
        }
        sg = sg.add(1);
        if sg_is_chain(sg) {
            sg = sg_chain_ptr(sg);
        }
        sg
    }
}

/// Oracle-local upstream-static `sg_assign_page`.
#[inline(never)]
#[export_name = "sg_assign_page"]
unsafe extern "C" fn sg_assign_page(sg: *mut bindings::scatterlist, page: *mut bindings::page) {
    // SAFETY: caller supplies writable entry storage and an aligned page.
    unsafe {
        let page_link = (*sg).page_link & SG_PAGE_LINK_MASK;
        bug_on(((page as c_ulong) & SG_PAGE_LINK_MASK) != 0);
        // CONFIG_DEBUG_SG is off: no chain validation branch.
        (*sg).page_link = page_link | (page as c_ulong);
    }
}

/// Upstream sg_set_page with the CONFIG_DEBUG_VM validation compiled away.
#[inline(always)]
unsafe fn sg_set_page(
    sg: *mut bindings::scatterlist,
    page: *mut bindings::page,
    len: c_uint,
    offset: c_uint,
) {
    // SAFETY: caller upholds the upstream page/length/offset contract.
    unsafe {
        sg_assign_page(sg, page);
        (*sg).offset = offset;
        (*sg).length = len;
    }
}

/// Upstream sg_page with CONFIG_DEBUG_SG validation compiled away.
#[inline(always)]
unsafe fn sg_page(sg: *mut bindings::scatterlist) -> *mut bindings::page {
    // SAFETY: caller supplies a valid non-chain entry.
    unsafe { ((*sg).page_link & !SG_PAGE_LINK_MASK) as *mut bindings::page }
}

/// Current page of a page iterator: sg_page(sg) + sg_pgoffset.
#[inline(always)]
unsafe fn sg_page_iter_page(piter: *mut bindings::sg_page_iter) -> *mut bindings::page {
    // SAFETY: caller supplies a positioned iterator; struct-page pointer
    // arithmetic uses the exact 64-byte active stride through bindgen.
    unsafe { sg_page((*piter).sg).add((*piter).sg_pgoffset as usize) }
}

/// Upstream sg_mark_end: set END and clear CHAIN.
#[inline(always)]
unsafe fn sg_mark_end(sg: *mut bindings::scatterlist) {
    // SAFETY: caller supplies writable entry storage.
    unsafe {
        (*sg).page_link |= SG_END;
        (*sg).page_link &= !SG_CHAIN;
    }
}

/// Upstream sg_init_marker.  `nents - 1` is unsigned arithmetic exactly as C;
/// zero-length calls are outside the upstream use contract.
#[inline(always)]
unsafe fn sg_init_marker(sgl: *mut bindings::scatterlist, nents: c_uint) {
    // SAFETY: caller upholds the upstream nents contract.
    unsafe {
        sg_mark_end(sgl.add(nents.wrapping_sub(1) as usize));
    }
}

/// Upstream sg_set_buf with CONFIG_DEBUG_SG validation compiled away.
#[inline(always)]
unsafe fn sg_set_buf(sg: *mut bindings::scatterlist, buf: *const c_void, buflen: c_uint) {
    // SAFETY: caller supplies a kernel address valid for upstream sg_set_buf.
    unsafe {
        sg_set_page(sg, virt_to_page(buf), buflen, offset_in_page(buf));
    }
}

/// Upstream sg_phys(): page physical address plus entry offset.
#[inline(always)]
unsafe fn sg_phys(sg: *mut bindings::scatterlist) -> usize {
    // SAFETY: caller supplies a valid non-chain entry.
    unsafe { page_to_phys(sg_page(sg)).wrapping_add((*sg).offset as usize) }
}

/// Upstream __sg_chain().
#[inline(always)]
unsafe fn __sg_chain(chain_sg: *mut bindings::scatterlist, sgl: *mut bindings::scatterlist) {
    // SAFETY: caller supplies writable chain-entry storage.
    unsafe {
        (*chain_sg).offset = 0;
        (*chain_sg).length = 0;
        (*chain_sg).page_link = ((sgl as c_ulong) | SG_CHAIN) & !SG_END;
    }
}

/// Upstream sg_chain().
#[inline(always)]
unsafe fn sg_chain(prv: *mut bindings::scatterlist, prv_nents: c_uint, sgl: *mut bindings::scatterlist) {
    // SAFETY: caller supplies at least prv_nents entries.
    unsafe {
        __sg_chain(prv.add(prv_nents.wrapping_sub(1) as usize), sgl);
    }
}

// ---------------------------------------------------------------------------
// Basic scatterlist API.
// ---------------------------------------------------------------------------

/// Return total count of entries in a scatterlist, following chains.
///
/// # Safety
///
/// `sg` must be null or a valid chain terminated by an end-marked entry.
#[export]
pub unsafe extern "C" fn sg_nents(mut sg: *mut bindings::scatterlist) -> c_int {
    let mut nents: c_int = 0;
    while !sg.is_null() {
        nents = nents.wrapping_add(1);
        // SAFETY: non-null cursor is a valid entry under the caller contract.
        sg = unsafe { sg_next(sg) };
    }
    nents
}

/// Return count of entries needed to satisfy `len`, or `-EINVAL`.
///
/// # Safety
///
/// `sg` must be null or a valid scatterlist chain.
#[export]
pub unsafe extern "C" fn sg_nents_for_len(mut sg: *mut bindings::scatterlist, len: u64) -> c_int {
    if len == 0 {
        return 0;
    }
    let mut nents: c_int = 0;
    let mut total: u64 = 0;
    while !sg.is_null() {
        nents = nents.wrapping_add(1);
        // SAFETY: non-null cursor is valid under the caller contract.
        unsafe {
            total = total.wrapping_add((*sg).length as u64);
        }
        if total >= len {
            return nents;
        }
        // SAFETY: non-null cursor is valid under the caller contract.
        sg = unsafe { sg_next(sg) };
    }
    -EINVAL
}

/// Return count of DMA-capable entries for a maximum DMA block length.
///
/// # Safety
///
/// `sgl` must satisfy the upstream `for_each_sg` contract for `sglen` entries.
/// As upstream, `len == 0` raises the hardware division exception.
#[export]
pub unsafe extern "C" fn sg_nents_for_dma(
    sgl: *mut bindings::scatterlist,
    sglen: c_uint,
    len: usize,
) -> c_int {
    let mut sg = sgl;
    let mut nents: c_int = 0;
    let mut i: c_uint = 0;
    while i < sglen {
        // SAFETY: cursor is valid in each upstream iteration.
        unsafe {
            let dma_len = (*sg).dma_length as usize;
            nents = nents.wrapping_add(div_round_up(dma_len, len) as c_int);
            i = i.wrapping_add(1);
            sg = sg_next(sg);
        }
    }
    nents
}

/// Return the last entry reached by scanning `nents` entries.
///
/// # Safety
///
/// `sgl` must satisfy the upstream iteration contract for `nents` entries.
#[export]
pub unsafe extern "C" fn sg_last(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
) -> *mut bindings::scatterlist {
    let mut sg = sgl;
    let mut ret: *mut bindings::scatterlist = core::ptr::null_mut();
    let mut i: c_uint = 0;
    while i < nents {
        ret = sg;
        i = i.wrapping_add(1);
        // SAFETY: cursor is valid in each upstream iteration.
        sg = unsafe { sg_next(sg) };
    }
    // SAFETY: ret is the final visited entry when the upstream contract holds.
    unsafe {
        bug_on(!sg_is_last(ret));
    }
    ret
}

/// Initialize `nents` scatterlist entries and mark the final entry as end.
///
/// # Safety
///
/// `sgl` must be writable for `nents` entries under the upstream contract.
#[export]
pub unsafe extern "C" fn sg_init_table(sgl: *mut bindings::scatterlist, nents: c_uint) {
    // SAFETY: caller supplies the writable table storage.
    unsafe {
        rep_stosb(
            sgl.cast::<u8>(),
            0,
            (nents as usize).wrapping_mul(core::mem::size_of::<bindings::scatterlist>()),
        );
        sg_init_marker(sgl, nents);
    }
}

/// Initialize a single-entry scatterlist for a kernel virtual buffer.
///
/// # Safety
///
/// `sg` is writable and `buf` satisfies the upstream sg_set_buf contract.
#[export]
pub unsafe extern "C" fn sg_init_one(
    sg: *mut bindings::scatterlist,
    buf: *const c_void,
    buflen: c_uint,
) {
    // SAFETY: caller supplies valid output storage and buffer.
    unsafe {
        sg_init_table(sg, 1);
        sg_set_buf(sg, buf, buflen);
    }
}

// ---------------------------------------------------------------------------
// Table allocation/freeing.
// ---------------------------------------------------------------------------

/// Oracle-local upstream-static `sg_kmalloc`.
#[inline(never)]
#[export_name = "sg_kmalloc"]
unsafe extern "C" fn sg_kmalloc(nents: c_uint, gfp_mask: bindings::gfp_t) -> *mut bindings::scatterlist {
    if nents == SG_MAX_SINGLE_ALLOC {
        // CONFIG_DEBUG_KMEMLEAK is off, so kmemleak_alloc is object-empty.
        unsafe { bindings::get_free_pages_noprof(gfp_mask, 0) as *mut bindings::scatterlist }
    } else {
        // size_mul(32, nents) cannot overflow size_t for a u32 count.
        unsafe {
            bindings::__kmalloc_noprof(
                (nents as usize).wrapping_mul(core::mem::size_of::<bindings::scatterlist>()),
                gfp_mask,
            ) as *mut bindings::scatterlist
        }
    }
}

/// Oracle-local upstream-static `sg_kfree`.
#[inline(never)]
#[export_name = "sg_kfree"]
unsafe extern "C" fn sg_kfree(sg: *mut bindings::scatterlist, nents: c_uint) {
    if nents == SG_MAX_SINGLE_ALLOC {
        // CONFIG_DEBUG_KMEMLEAK is off, so kmemleak_free is object-empty.
        unsafe { bindings::free_pages(sg as c_ulong, 0) }
    } else {
        unsafe { bindings::kfree(sg.cast::<c_void>()) }
    }
}

/// Free a scatterlist table allocated in the upstream chunked layout.
///
/// # Safety
///
/// `table` must be valid and, when nonempty, must describe allocations that
/// `free_fn` can release with the same sizing parameters used at allocation.
#[export]
pub unsafe extern "C" fn __sg_free_table(
    table: *mut bindings::sg_table,
    max_ents: c_uint,
    nents_first_chunk: c_uint,
    free_fn: bindings::sg_free_fn,
    mut num_ents: c_uint,
) {
    let mut curr_max_ents = if nents_first_chunk != 0 { nents_first_chunk } else { max_ents };
    // SAFETY: caller supplies valid table storage.
    unsafe {
        if (*table).sgl.is_null() {
            return;
        }

        let mut sgl = (*table).sgl;
        let mut first_chunk_left = nents_first_chunk;
        while num_ents != 0 {
            let mut alloc_size = num_ents;
            let sg_size: c_uint;
            let next: *mut bindings::scatterlist;

            if alloc_size > curr_max_ents {
                next = sg_chain_ptr(sgl.add(curr_max_ents.wrapping_sub(1) as usize));
                alloc_size = curr_max_ents;
                sg_size = alloc_size.wrapping_sub(1);
            } else {
                sg_size = alloc_size;
                next = core::ptr::null_mut();
            }

            num_ents = num_ents.wrapping_sub(sg_size);
            if first_chunk_left != 0 {
                first_chunk_left = 0;
            } else {
                // A null function pointer is outside the upstream contract;
                // unwrap_unchecked is the exact no-added-error-path equivalent.
                let free = free_fn.unwrap_unchecked();
                free(sgl, alloc_size);
            }
            sgl = next;
            curr_max_ents = max_ents;
        }
        (*table).sgl = core::ptr::null_mut();
    }
}

/// Free a previously allocated append sg table.
///
/// # Safety
///
/// `table` must be a valid append table using the upstream allocation layout.
#[export]
pub unsafe extern "C" fn sg_free_append_table(table: *mut bindings::sg_append_table) {
    // SAFETY: caller supplies a valid append table.
    unsafe {
        __sg_free_table(
            core::ptr::addr_of_mut!((*table).sgt),
            SG_MAX_SINGLE_ALLOC,
            0,
            Some(sg_kfree),
            (*table).total_nents,
        );
    }
}

/// Free a previously allocated sg table.
///
/// # Safety
///
/// `table` must be a valid table using the upstream allocation layout.
#[export]
pub unsafe extern "C" fn sg_free_table(table: *mut bindings::sg_table) {
    // SAFETY: caller supplies a valid table.
    unsafe {
        let orig_nents = (*table).orig_nents;
        __sg_free_table(table, SG_MAX_SINGLE_ALLOC, 0, Some(sg_kfree), orig_nents);
    }
}

/// Allocate and initialize an sg table with a caller-supplied allocator.
///
/// # Safety
///
/// `table` is writable.  `first_chunk` and `alloc_fn` obey the upstream
/// preallocated-chunk and allocator contracts.
#[export]
pub unsafe extern "C" fn __sg_alloc_table(
    table: *mut bindings::sg_table,
    nents: c_uint,
    max_ents: c_uint,
    mut first_chunk: *mut bindings::scatterlist,
    nents_first_chunk: c_uint,
    gfp_mask: bindings::gfp_t,
    alloc_fn: bindings::sg_alloc_fn,
) -> c_int {
    // SAFETY: caller supplies writable table storage.
    unsafe {
        rep_stosb(table.cast::<u8>(), 0, core::mem::size_of::<bindings::sg_table>());

        if nents == 0 {
            return -EINVAL;
        }
        // CONFIG_ARCH_NO_SG_CHAIN is inactive.

        let mut left = nents;
        let mut prv: *mut bindings::scatterlist = core::ptr::null_mut();
        let mut curr_max_ents = if nents_first_chunk != 0 { nents_first_chunk } else { max_ents };
        let mut prv_max_ents: c_uint = 0;

        loop {
            let alloc_size: c_uint;
            let sg_size: c_uint;
            if left > curr_max_ents {
                alloc_size = curr_max_ents;
                sg_size = alloc_size.wrapping_sub(1);
            } else {
                alloc_size = left;
                sg_size = alloc_size;
            }
            left = left.wrapping_sub(sg_size);

            let sg = if !first_chunk.is_null() {
                let s = first_chunk;
                first_chunk = core::ptr::null_mut();
                s
            } else {
                // A null allocator is outside the upstream contract; no Rust
                // error path is introduced.
                let alloc = alloc_fn.unwrap_unchecked();
                alloc(alloc_size, gfp_mask)
            };

            if sg.is_null() {
                if !prv.is_null() {
                    (*table).orig_nents = (*table).orig_nents.wrapping_add(1);
                    (*table).nents = (*table).orig_nents;
                }
                return -ENOMEM;
            }

            sg_init_table(sg, alloc_size);
            (*table).orig_nents = (*table).orig_nents.wrapping_add(sg_size);
            (*table).nents = (*table).orig_nents;

            if !prv.is_null() {
                sg_chain(prv, prv_max_ents, sg);
            } else {
                (*table).sgl = sg;
            }

            if left == 0 {
                sg_mark_end(sg.add(sg_size.wrapping_sub(1) as usize));
            }

            prv = sg;
            prv_max_ents = curr_max_ents;
            curr_max_ents = max_ents;
            if left == 0 {
                break;
            }
        }
        0
    }
}

/// Allocate and initialize an sg table with the default allocator.
///
/// # Safety
///
/// `table` is writable for one sg_table.
#[export]
pub unsafe extern "C" fn sg_alloc_table(
    table: *mut bindings::sg_table,
    nents: c_uint,
    gfp_mask: bindings::gfp_t,
) -> c_int {
    // SAFETY: caller supplies writable table storage.
    let ret = unsafe {
        __sg_alloc_table(
            table,
            nents,
            SG_MAX_SINGLE_ALLOC,
            core::ptr::null_mut(),
            0,
            gfp_mask,
            Some(sg_kmalloc),
        )
    };
    if ret != 0 {
        // SAFETY: failure cleanup contract from upstream.
        unsafe { sg_free_table(table) };
    }
    ret
}

/// Internal append-table chunk advancement/allocation helper.
unsafe fn get_next_sg(
    table: *mut bindings::sg_append_table,
    cur: *mut bindings::scatterlist,
    needed_sges: c_ulong,
    gfp_mask: bindings::gfp_t,
) -> *mut bindings::scatterlist {
    // SAFETY: caller obeys the append-table cursor contract.
    unsafe {
        if !cur.is_null() {
            let next_sg = sg_next(cur);
            // Check if last entry should be kept for chaining.
            if !sg_is_last(next_sg) || needed_sges == 1 {
                return next_sg;
            }
        }

        let alloc_size = core::cmp::min(needed_sges, SG_MAX_SINGLE_ALLOC as c_ulong) as c_uint;
        let new_sg = sg_kmalloc(alloc_size, gfp_mask);
        if new_sg.is_null() {
            return err_ptr(-(ENOMEM as c_long)) as *mut bindings::scatterlist;
        }
        sg_init_table(new_sg, alloc_size);
        if !cur.is_null() {
            let next_sg = sg_next(cur);
            (*table).total_nents = (*table).total_nents.wrapping_add(alloc_size.wrapping_sub(1));
            __sg_chain(next_sg, new_sg);
        } else {
            (*table).sgt.sgl = new_sg;
            (*table).total_nents = alloc_size;
        }
        new_sg
    }
}

/// Oracle-local upstream-static `pages_are_mergeable`.
///
/// CONFIG_ZONE_DEVICE is inactive, so zone_device_pages_have_same_pgmap()
/// is constant true and only the pfn adjacency test remains.
#[inline(never)]
#[export_name = "pages_are_mergeable"]
unsafe extern "C" fn pages_are_mergeable(a: *mut bindings::page, b: *mut bindings::page) -> bool {
    // SAFETY: caller supplies valid page pointers.
    unsafe { page_to_pfn(a) == page_to_pfn(b).wrapping_add(1) }
}

/// Allocate/extend an append sg table from a page array.
///
/// # Safety
///
/// `sgt_append` and `pages` satisfy the upstream append-table contract.
#[export]
pub unsafe extern "C" fn sg_alloc_append_table_from_pages(
    sgt_append: *mut bindings::sg_append_table,
    pages: *mut *mut bindings::page,
    n_pages: c_uint,
    offset: c_uint,
    mut size: c_ulong,
    max_segment_in: c_uint,
    left_pages: c_uint,
    gfp_mask: bindings::gfp_t,
) -> c_int {
    // SAFETY: caller supplies valid table/page-array storage.
    unsafe {
        let mut s = (*sgt_append).prv;
        let mut prv_len: c_uint = 0;
        let mut added_nents: c_uint = 0;
        let max_segment = max_segment_in & !((PAGE_SIZE as c_uint) - 1);
        if warn_on(max_segment < PAGE_SIZE as c_uint) {
            return -EINVAL;
        }
        // CONFIG_ARCH_NO_SG_CHAIN is inactive.

        let mut pages_ptr = pages;
        let mut n_pages_left = n_pages;

        if !(*sgt_append).prv.is_null() {
            if warn_on(offset != 0) {
                return -EINVAL;
            }

            prv_len = (*(*sgt_append).prv).length;
            let next_pfn = sg_phys((*sgt_append).prv)
                .wrapping_add(prv_len as usize) >> PAGE_SHIFT;
            if page_to_pfn(*pages_ptr) == next_pfn {
                let mut last_pg = pfn_to_page(next_pfn.wrapping_sub(1));
                while n_pages_left != 0 && pages_are_mergeable(*pages_ptr, last_pg) {
                    if ((*(*sgt_append).prv).length as usize).wrapping_add(PAGE_SIZE)
                        > max_segment as usize
                    {
                        break;
                    }
                    (*(*sgt_append).prv).length =
                        (*(*sgt_append).prv).length.wrapping_add(PAGE_SIZE as c_uint);
                    last_pg = *pages_ptr;
                    pages_ptr = pages_ptr.add(1);
                    n_pages_left = n_pages_left.wrapping_sub(1);
                }
                if n_pages_left == 0 {
                    if left_pages == 0 {
                        sg_mark_end(s);
                    }
                    return 0;
                }
            }
        }

        // Compute the number of contiguous chunks.
        let mut chunks: c_uint = 1;
        let mut seg_len: c_uint = 0;
        let mut i: c_uint = 1;
        while i < n_pages_left {
            seg_len = seg_len.wrapping_add(PAGE_SIZE as c_uint);
            let p_cur = *pages_ptr.add(i as usize);
            let p_prev = *pages_ptr.add(i.wrapping_sub(1) as usize);
            if seg_len >= max_segment || !pages_are_mergeable(p_cur, p_prev) {
                chunks = chunks.wrapping_add(1);
                seg_len = 0;
            }
            i = i.wrapping_add(1);
        }

        // Merge chunks into the scatterlist.
        let mut cur_page: c_uint = 0;
        let mut chunk_idx: c_uint = 0;
        let mut cur_offset = offset;
        while chunk_idx < chunks {
            let mut j = cur_page.wrapping_add(1);
            seg_len = 0;
            while j < n_pages_left {
                seg_len = seg_len.wrapping_add(PAGE_SIZE as c_uint);
                let p_j = *pages_ptr.add(j as usize);
                let p_jm1 = *pages_ptr.add(j.wrapping_sub(1) as usize);
                if seg_len >= max_segment || !pages_are_mergeable(p_j, p_jm1) {
                    break;
                }
                j = j.wrapping_add(1);
            }

            s = get_next_sg(
                sgt_append,
                s,
                chunks.wrapping_sub(chunk_idx).wrapping_add(left_pages) as c_ulong,
                gfp_mask,
            );
            if is_err(s.cast::<c_void>()) {
                if !(*sgt_append).prv.is_null() {
                    (*(*sgt_append).prv).length = prv_len;
                }
                return ptr_err(s.cast::<c_void>()) as c_int;
            }

            // chunk_size is upstream unsigned-int arithmetic: the shift and
            // subtraction are both 32-bit wrapping operations.
            let chunk_size = j
                .wrapping_sub(cur_page)
                .wrapping_shl(PAGE_SHIFT)
                .wrapping_sub(cur_offset);
            let this_len = core::cmp::min(size, chunk_size as c_ulong) as c_uint;
            sg_set_page(s, *pages_ptr.add(cur_page as usize), this_len, cur_offset);
            added_nents = added_nents.wrapping_add(1);
            size = size.wrapping_sub(chunk_size as c_ulong);
            cur_offset = 0;
            cur_page = j;
            chunk_idx = chunk_idx.wrapping_add(1);
        }

        (*sgt_append).sgt.nents = (*sgt_append).sgt.nents.wrapping_add(added_nents);
        (*sgt_append).sgt.orig_nents = (*sgt_append).sgt.nents;
        (*sgt_append).prv = s;
        if left_pages == 0 {
            sg_mark_end(s);
        }
        0
    }
}

/// Allocate an sg table from pages using append-table machinery.
///
/// # Safety
///
/// `sgt` is writable and `pages` satisfies the upstream page-array contract.
#[export]
pub unsafe extern "C" fn sg_alloc_table_from_pages_segment(
    sgt: *mut bindings::sg_table,
    pages: *mut *mut bindings::page,
    n_pages: c_uint,
    offset: c_uint,
    size: c_ulong,
    max_segment: c_uint,
    gfp_mask: bindings::gfp_t,
) -> c_int {
    // SAFETY: caller supplies valid output/page-array storage.
    unsafe {
        let mut append = core::mem::MaybeUninit::<bindings::sg_append_table>::uninit();
        rep_stosb(
            append.as_mut_ptr().cast::<u8>(),
            0,
            core::mem::size_of::<bindings::sg_append_table>(),
        );
        let append_ptr = append.as_mut_ptr();
        let err = sg_alloc_append_table_from_pages(
            append_ptr, pages, n_pages, offset, size, max_segment, 0, gfp_mask,
        );
        if err != 0 {
            sg_free_append_table(append_ptr);
            return err;
        }
        rep_movsb(
            sgt.cast::<u8>(),
            core::ptr::addr_of!((*append_ptr).sgt).cast::<u8>(),
            core::mem::size_of::<bindings::sg_table>(),
        );
        let _ = warn_on((*append_ptr).total_nents != (*sgt).orig_nents);
        0
    }
}

// ---------------------------------------------------------------------------
// CONFIG_SGL_ALLOC allocation family.
// ---------------------------------------------------------------------------

/// Allocate a scatterlist and its pages, with a nonzero allocation order.
///
/// # Safety
///
/// `nent_p`, when non-null, is writable.  The returned list must be released
/// with the matching sgl free function.
#[export]
pub unsafe extern "C" fn sgl_alloc_order(
    length: c_ulonglong,
    order: c_uint,
    chainable: bool,
    gfp: bindings::gfp_t,
    nent_p: *mut c_uint,
) -> *mut bindings::scatterlist {
    let length64 = length as u64;
    let shift = PAGE_SHIFT.wrapping_add(order);
    let unit = (PAGE_SIZE as u64).wrapping_shl(order);
    // round_up(length, PAGE_SIZE << order): the upstream bit-or form in
    // wrapping unsigned-long-long arithmetic, then truncation to unsigned int.
    let rounded = (length64.wrapping_sub(1) | unit.wrapping_sub(1)).wrapping_add(1);
    let nent = rounded.wrapping_shr(shift) as c_uint;

    // The capacity check is performed in unsigned-int width before being
    // zero-extended for the u64 comparison, exactly as the oracle emits it.
    let capacity = nent.wrapping_shl(shift) as u64;
    if length64 > capacity {
        return core::ptr::null_mut();
    }

    let mut nalloc = nent;
    if chainable {
        if nalloc.wrapping_add(1) < nalloc {
            return core::ptr::null_mut();
        }
        nalloc = nalloc.wrapping_add(1);
    }

    // GFP_DMA is bit zero in the active encoding.
    let sgl = unsafe {
        bindings::__kmalloc_noprof(
            (nalloc as usize).wrapping_mul(core::mem::size_of::<bindings::scatterlist>()),
            gfp & !GFP_DMA_BIT,
        ) as *mut bindings::scatterlist
    };
    if sgl.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: sgl names nalloc entries just allocated above.
    unsafe { sg_init_table(sgl, nalloc) };
    let mut sg_cur = sgl;
    let mut rem = length64;
    while rem != 0 {
        let elem_len = core::cmp::min(rem, unit) as c_uint;
        // CONFIG_NUMA is off: alloc_pages is alloc_pages_node_noprof(0, ...).
        let page = unsafe { bindings::alloc_pages_node_noprof(0, gfp, order) };
        if page.is_null() {
            // SAFETY: partially built list uses this order.
            unsafe { sgl_free_order(sgl, order as c_int) };
            return core::ptr::null_mut();
        }
        // SAFETY: sg_cur is within the allocated list under upstream sizing.
        unsafe {
            sg_set_page(sg_cur, page, elem_len, 0);
            sg_cur = sg_next(sg_cur);
        }
        rem = rem.wrapping_sub(elem_len as u64);
    }

    // WARN_ONCE(length, ...) is object-empty in the active !CONFIG_BUG build.
    if !nent_p.is_null() {
        // SAFETY: non-null output pointer is writable by contract.
        unsafe { *nent_p = nent };
    }
    sgl
}

/// Allocate a scatterlist and order-zero pages for `length` bytes.
///
/// # Safety
///
/// See `sgl_alloc_order`.
#[export]
pub unsafe extern "C" fn sgl_alloc(
    length: c_ulonglong,
    gfp: bindings::gfp_t,
    nent_p: *mut c_uint,
) -> *mut bindings::scatterlist {
    // SAFETY: exact upstream delegation.
    unsafe { sgl_alloc_order(length, 0, false, gfp, nent_p) }
}

/// Free a scatterlist and up to `nents` referenced pages.
///
/// # Safety
///
/// `sgl` and its page references follow the upstream sgl allocation contract.
#[export]
pub unsafe extern "C" fn sgl_free_n_order(
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    order: c_int,
) {
    let mut sg = sgl;
    let mut i: c_int = 0;
    while i < nents {
        if sg.is_null() {
            break;
        }
        // SAFETY: cursor is valid for each upstream iteration.
        unsafe {
            let page = sg_page(sg);
            if !page.is_null() {
                bindings::__free_pages(page, order as c_uint);
            }
            i = i.wrapping_add(1);
            sg = sg_next(sg);
        }
    }
    // SAFETY: sgl was allocated by the upstream kmalloc path.
    unsafe { bindings::kfree(sgl.cast::<c_void>()) }
}

/// Free a scatterlist and all referenced pages of the given order.
///
/// # Safety
///
/// See `sgl_free_n_order`.
#[export]
pub unsafe extern "C" fn sgl_free_order(sgl: *mut bindings::scatterlist, order: c_int) {
    // SAFETY: exact upstream delegation.
    unsafe { sgl_free_n_order(sgl, INT_MAX_C, order) }
}

/// Free a scatterlist and all referenced order-zero pages.
///
/// # Safety
///
/// See `sgl_free_n_order`.
#[export]
pub unsafe extern "C" fn sgl_free(sgl: *mut bindings::scatterlist) {
    // SAFETY: exact upstream delegation.
    unsafe { sgl_free_order(sgl, 0) }
}

// ---------------------------------------------------------------------------
// Page iteration.
// ---------------------------------------------------------------------------

/// Start a page iterator over a scatterlist.
///
/// # Safety
///
/// `piter` is writable and `sglist` satisfies the upstream iteration contract.
#[export]
pub unsafe extern "C" fn __sg_page_iter_start(
    piter: *mut bindings::sg_page_iter,
    sglist: *mut bindings::scatterlist,
    nents: c_uint,
    pgoffset: c_ulong,
) {
    // SAFETY: caller supplies writable iterator storage.
    unsafe {
        (*piter).__pg_advance = 0;
        (*piter).__nents = nents;
        (*piter).sg = sglist;
        (*piter).sg_pgoffset = pgoffset as c_uint;
    }
}

/// PAGE_ALIGN(offset + length) >> PAGE_SHIFT for one entry.
#[inline(always)]
unsafe fn sg_page_count(sg: *mut bindings::scatterlist) -> c_int {
    // SAFETY: caller supplies a valid entry.  The field addition is unsigned
    // int wrapping throughout the PAGE_ALIGN composition.
    unsafe {
        let sum = (*sg).offset.wrapping_add((*sg).length);
        (sum.wrapping_add((PAGE_SIZE - 1) as c_uint) & !((PAGE_SIZE - 1) as c_uint))
            .wrapping_shr(PAGE_SHIFT) as c_int
    }
}

/// Advance a scatterlist page iterator.
///
/// # Safety
///
/// `piter` must be initialized by `__sg_page_iter_start` and remain valid.
#[export]
pub unsafe extern "C" fn __sg_page_iter_next(piter: *mut bindings::sg_page_iter) -> bool {
    // SAFETY: caller supplies valid iterator storage.
    unsafe {
        if (*piter).__nents == 0 || (*piter).sg.is_null() {
            return false;
        }

        (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_add((*piter).__pg_advance as c_uint);
        (*piter).__pg_advance = 1;

        while (*piter).sg_pgoffset >= sg_page_count((*piter).sg) as c_uint {
            let count = sg_page_count((*piter).sg) as c_uint;
            (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_sub(count);
            (*piter).sg = sg_next((*piter).sg);
            (*piter).__nents = (*piter).__nents.wrapping_sub(1);
            if (*piter).__nents == 0 || (*piter).sg.is_null() {
                return false;
            }
        }
        true
    }
}

/// PAGE_ALIGN(offset + dma_length) >> PAGE_SHIFT for one entry.
#[inline(always)]
unsafe fn sg_dma_page_count(sg: *mut bindings::scatterlist) -> c_int {
    // SAFETY: caller supplies a valid entry; same width composition as
    // sg_page_count with the active dma_length field.
    unsafe {
        let sum = (*sg).offset.wrapping_add((*sg).dma_length);
        (sum.wrapping_add((PAGE_SIZE - 1) as c_uint) & !((PAGE_SIZE - 1) as c_uint))
            .wrapping_shr(PAGE_SHIFT) as c_int
    }
}

/// Advance a DMA page iterator.
///
/// # Safety
///
/// `dma_iter` must be initialized and valid as upstream requires.
#[export]
pub unsafe extern "C" fn __sg_page_iter_dma_next(
    dma_iter: *mut bindings::sg_dma_page_iter,
) -> bool {
    // SAFETY: sg_dma_page_iter is exactly the base page iterator in active layout.
    // SAFETY: caller supplies valid iterator storage.
    unsafe {
        let piter = core::ptr::addr_of_mut!((*dma_iter).base);
        if (*piter).__nents == 0 || (*piter).sg.is_null() {
            return false;
        }

        (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_add((*piter).__pg_advance as c_uint);
        (*piter).__pg_advance = 1;

        while (*piter).sg_pgoffset >= sg_dma_page_count((*piter).sg) as c_uint {
            let count = sg_dma_page_count((*piter).sg) as c_uint;
            (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_sub(count);
            (*piter).sg = sg_next((*piter).sg);
            (*piter).__nents = (*piter).__nents.wrapping_sub(1);
            if (*piter).__nents == 0 || (*piter).sg.is_null() {
                return false;
            }
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Mapping iterator.
// ---------------------------------------------------------------------------

/// Start a mapping iterator over a scatterlist.
///
/// # Safety
///
/// `miter` is writable and `sgl` satisfies the upstream iteration contract.
#[export]
pub unsafe extern "C" fn sg_miter_start(
    miter: *mut bindings::sg_mapping_iter,
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    flags: c_uint,
) {
    // SAFETY: caller supplies writable iterator storage.
    unsafe {
        rep_stosb(
            miter.cast::<u8>(),
            0,
            core::mem::size_of::<bindings::sg_mapping_iter>(),
        );
        __sg_page_iter_start(core::ptr::addr_of_mut!((*miter).piter), sgl, nents, 0);
        let _ = warn_on((flags & (bindings::SG_MITER_TO_SG | bindings::SG_MITER_FROM_SG)) == 0);
        (*miter).__flags = flags;
    }
}

/// Oracle-local upstream-static `sg_miter_get_next_page`.
#[inline(never)]
#[export_name = "sg_miter_get_next_page"]
unsafe extern "C" fn sg_miter_get_next_page(miter: *mut bindings::sg_mapping_iter) -> bool {
    // SAFETY: caller supplies valid started iterator storage.
    unsafe {
        if (*miter).__remaining == 0 {
            if !__sg_page_iter_next(core::ptr::addr_of_mut!((*miter).piter)) {
                return false;
            }

            let sg = (*miter).piter.sg;
            (*miter).__offset = if (*miter).piter.sg_pgoffset != 0 { 0 } else { (*sg).offset };
            (*miter).piter.sg_pgoffset = (*miter)
                .piter
                .sg_pgoffset
                .wrapping_add((*miter).__offset >> PAGE_SHIFT);
            (*miter).__offset &= PAGE_OFFSET_MASK as c_uint;

            // offset/length arithmetic is upstream unsigned-int arithmetic.
            let pgoffset_bytes = (*miter).piter.sg_pgoffset.wrapping_shl(PAGE_SHIFT);
            let remaining32 = (*sg)
                .offset
                .wrapping_add((*sg).length)
                .wrapping_sub(pgoffset_bytes)
                .wrapping_sub((*miter).__offset);
            let page_space = (PAGE_SIZE as c_ulong).wrapping_sub((*miter).__offset as c_ulong);
            (*miter).__remaining = if (remaining32 as c_ulong) > page_space {
                page_space as c_uint
            } else {
                remaining32
            };
        }
        true
    }
}

/// Reposition a mapping iterator forward by `offset` bytes.
///
/// # Safety
///
/// `miter` must be valid started iterator storage.
#[export]
pub unsafe extern "C" fn sg_miter_skip(
    miter: *mut bindings::sg_mapping_iter,
    offset: bindings::off_t,
) -> bool {
    // SAFETY: caller supplies valid iterator storage.
    unsafe {
        sg_miter_stop(miter);
        let mut remaining_offset = offset;
        while remaining_offset != 0 {
            if !sg_miter_get_next_page(miter) {
                return false;
            }
            let avail = (*miter).__remaining as bindings::off_t;
            let consumed = if remaining_offset < avail { remaining_offset } else { avail };
            (*miter).__offset = (*miter).__offset.wrapping_add(consumed as c_uint);
            (*miter).__remaining = (*miter).__remaining.wrapping_sub(consumed as c_uint);
            remaining_offset = remaining_offset.wrapping_sub(consumed);
        }
        true
    }
}

/// Advance a mapping iterator to the next mapping.
///
/// # Safety
///
/// `miter` must be valid started iterator storage and the caller must obey
/// the context rules of the selected mapping mode.
#[export]
pub unsafe extern "C" fn sg_miter_next(miter: *mut bindings::sg_mapping_iter) -> bool {
    // SAFETY: caller supplies valid iterator storage.
    unsafe {
        sg_miter_stop(miter);
        if !sg_miter_get_next_page(miter) {
            return false;
        }

        (*miter).page = sg_page_iter_page(core::ptr::addr_of_mut!((*miter).piter));
        (*miter).consumed = (*miter).__remaining as usize;
        (*miter).length = (*miter).__remaining as usize;

        let base = if ((*miter).__flags & bindings::SG_MITER_ATOMIC) != 0 {
            kmap_atomic((*miter).page)
        } else if ((*miter).__flags & bindings::SG_MITER_LOCAL) != 0 {
            kmap_local_page((*miter).page)
        } else {
            kmap((*miter).page)
        };
        (*miter).addr = base.cast::<u8>().wrapping_add((*miter).__offset as usize).cast::<c_void>();
        true
    }
}

/// Stop a mapping iteration and release the active mapping resource.
///
/// # Safety
///
/// `miter` must be valid started iterator storage.
#[export]
pub unsafe extern "C" fn sg_miter_stop(miter: *mut bindings::sg_mapping_iter) {
    // SAFETY: caller supplies valid iterator storage.
    unsafe {
        let _ = warn_on((*miter).consumed > (*miter).length);
        if !(*miter).addr.is_null() {
            (*miter).__offset = (*miter).__offset.wrapping_add((*miter).consumed as c_uint);
            (*miter).__remaining = (*miter).__remaining.wrapping_sub((*miter).consumed as c_uint);

            if ((*miter).__flags & bindings::SG_MITER_TO_SG) != 0 {
                flush_dcache_page((*miter).page);
            }

            if ((*miter).__flags & bindings::SG_MITER_ATOMIC) != 0 {
                let _ = warn_on_once(!pagefault_disabled());
                kunmap_atomic((*miter).addr);
            } else if ((*miter).__flags & bindings::SG_MITER_LOCAL) != 0 {
                kunmap_local((*miter).addr);
            } else {
                kunmap((*miter).page);
            }

            (*miter).page = core::ptr::null_mut();
            (*miter).addr = core::ptr::null_mut();
            (*miter).length = 0;
            (*miter).consumed = 0;
        }
    }
}

/// Copy between a linear buffer and a scatterlist.
///
/// # Safety
///
/// The scatterlist and buffer must be valid for the upstream copy contract.
#[export]
pub unsafe extern "C" fn sg_copy_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *mut c_void,
    buflen: usize,
    skip: bindings::off_t,
    to_buffer: bool,
) -> usize {
    // SAFETY: caller supplies valid copy source/destination storage.
    unsafe {
        let mut offset: c_uint = 0;
        let mut miter = core::mem::MaybeUninit::<bindings::sg_mapping_iter>::uninit();
        let miter_ptr = miter.as_mut_ptr();
        let mut sg_flags = bindings::SG_MITER_LOCAL;
        if to_buffer {
            sg_flags |= bindings::SG_MITER_FROM_SG;
        } else {
            sg_flags |= bindings::SG_MITER_TO_SG;
        }

        sg_miter_start(miter_ptr, sgl, nents, sg_flags);
        if !sg_miter_skip(miter_ptr, skip) {
            return 0;
        }

        while (offset as usize) < buflen && sg_miter_next(miter_ptr) {
            let len = core::cmp::min((*miter_ptr).length, buflen.wrapping_sub(offset as usize)) as c_uint;
            let buf_at = buf.cast::<u8>().wrapping_add(offset as usize);
            if to_buffer {
                rep_movsb(buf_at, (*miter_ptr).addr.cast::<u8>(), len as usize);
            } else {
                rep_movsb((*miter_ptr).addr.cast::<u8>(), buf_at, len as usize);
            }
            offset = offset.wrapping_add(len);
        }

        sg_miter_stop(miter_ptr);
        offset as usize
    }
}

/// Copy from a linear buffer to a scatterlist.
///
/// # Safety
///
/// See `sg_copy_buffer`.
#[export]
pub unsafe extern "C" fn sg_copy_from_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *const c_void,
    buflen: usize,
) -> usize {
    // SAFETY: exact upstream delegation.
    unsafe { sg_copy_buffer(sgl, nents, buf as *mut c_void, buflen, 0, false) }
}

/// Copy from a scatterlist to a linear buffer.
///
/// # Safety
///
/// See `sg_copy_buffer`.
#[export]
pub unsafe extern "C" fn sg_copy_to_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *mut c_void,
    buflen: usize,
) -> usize {
    // SAFETY: exact upstream delegation.
    unsafe { sg_copy_buffer(sgl, nents, buf, buflen, 0, true) }
}

/// Copy from a linear buffer to a scatterlist after skipping bytes.
///
/// # Safety
///
/// See `sg_copy_buffer`.
#[export]
pub unsafe extern "C" fn sg_pcopy_from_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *const c_void,
    buflen: usize,
    skip: bindings::off_t,
) -> usize {
    // SAFETY: exact upstream delegation.
    unsafe { sg_copy_buffer(sgl, nents, buf as *mut c_void, buflen, skip, false) }
}

/// Copy from a scatterlist to a linear buffer after skipping bytes.
///
/// # Safety
///
/// See `sg_copy_buffer`.
#[export]
pub unsafe extern "C" fn sg_pcopy_to_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *mut c_void,
    buflen: usize,
    skip: bindings::off_t,
) -> usize {
    // SAFETY: exact upstream delegation.
    unsafe { sg_copy_buffer(sgl, nents, buf, buflen, skip, true) }
}

/// Zero a portion of a scatterlist after skipping bytes.
///
/// # Safety
///
/// The scatterlist must be writable for the requested upstream range.
#[export]
pub unsafe extern "C" fn sg_zero_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buflen: usize,
    skip: bindings::off_t,
) -> usize {
    // SAFETY: caller supplies valid writable scatterlist storage.
    unsafe {
        let mut offset: c_uint = 0;
        let mut miter = core::mem::MaybeUninit::<bindings::sg_mapping_iter>::uninit();
        let miter_ptr = miter.as_mut_ptr();
        sg_miter_start(
            miter_ptr,
            sgl,
            nents,
            bindings::SG_MITER_LOCAL | bindings::SG_MITER_TO_SG,
        );
        if !sg_miter_skip(miter_ptr, skip) {
            return 0;
        }

        while (offset as usize) < buflen && sg_miter_next(miter_ptr) {
            let len = core::cmp::min((*miter_ptr).length, buflen.wrapping_sub(offset as usize)) as c_uint;
            rep_stosb((*miter_ptr).addr.cast::<u8>(), 0, len as usize);
            offset = offset.wrapping_add(len);
        }

        sg_miter_stop(miter_ptr);
        offset as usize
    }
}

// ---------------------------------------------------------------------------
// iov_iter extraction support.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn iter_count(iter: *mut bindings::iov_iter) -> usize {
    // SAFETY: valid iterator storage under caller contract.
    unsafe { (*iter).__bindgen_anon_1.__bindgen_anon_1.as_ref().count }
}

#[inline(always)]
unsafe fn set_iter_count(iter: *mut bindings::iov_iter, count: usize) {
    // SAFETY: valid writable iterator storage under caller contract.
    unsafe {
        (*iter).__bindgen_anon_1.__bindgen_anon_1.as_mut().count = count;
    }
}

#[inline(always)]
unsafe fn iter_bvec(iter: *mut bindings::iov_iter) -> *const bindings::bio_vec {
    // SAFETY: caller only uses this for ITER_BVEC storage.
    unsafe { (*iter).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.bvec }
}

#[inline(always)]
unsafe fn iter_kvec(iter: *mut bindings::iov_iter) -> *const bindings::kvec {
    // SAFETY: caller only uses this for ITER_KVEC storage.
    unsafe { (*iter).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.kvec }
}

#[inline(always)]
unsafe fn iter_folioq(iter: *mut bindings::iov_iter) -> *const bindings::folio_queue {
    // SAFETY: caller only uses this for ITER_FOLIOQ storage.
    unsafe { (*iter).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.folioq }
}

#[inline(always)]
unsafe fn set_iter_folioq(iter: *mut bindings::iov_iter, folioq: *const bindings::folio_queue) {
    // SAFETY: caller only stores this for ITER_FOLIOQ storage.
    unsafe {
        (*iter).__bindgen_anon_1.__bindgen_anon_1.as_mut().__bindgen_anon_1.folioq = folioq;
    }
}

#[inline(always)]
unsafe fn iter_xarray(iter: *mut bindings::iov_iter) -> *mut bindings::xarray {
    // SAFETY: caller only uses this for ITER_XARRAY storage.
    unsafe { (*iter).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.xarray }
}

#[inline(always)]
unsafe fn folioq_exact(folioq: *const bindings::folio_queue) -> *const FolioQueueExact {
    folioq.cast::<FolioQueueExact>()
}

#[inline(always)]
unsafe fn folioq_folio(folioq: *const bindings::folio_queue, slot: c_uint) -> *mut bindings::folio {
    // SAFETY: slot obeys the upstream queue-slot contract.
    unsafe { (*folioq_exact(folioq)).vec.folios[slot as usize] }
}

#[inline(always)]
unsafe fn folioq_order(folioq: *const bindings::folio_queue, slot: c_uint) -> c_uint {
    // SAFETY: slot obeys the upstream queue-slot contract.
    unsafe { (*folioq_exact(folioq)).orders[slot as usize] as c_uint }
}

#[inline(always)]
unsafe fn folioq_folio_size(folioq: *const bindings::folio_queue, slot: c_uint) -> usize {
    // SAFETY: slot obeys the upstream queue-slot contract.
    unsafe { PAGE_SIZE.wrapping_shl(folioq_order(folioq, slot)) }
}

#[inline(always)]
unsafe fn folioq_next(folioq: *const bindings::folio_queue) -> *const bindings::folio_queue {
    // SAFETY: folioq is valid queue storage under the caller contract.
    unsafe { (*folioq_exact(folioq)).next }
}

#[inline(always)]
unsafe fn folio_page(folio: *mut bindings::folio, n: usize) -> *mut bindings::page {
    // folio_page(folio, n) is &(folio)->page + n; the page is at offset zero.
    // SAFETY: n is inside the folio under the upstream caller contract.
    unsafe { (folio as *mut bindings::page).add(n) }
}

#[inline(always)]
unsafe fn folio_test_large(folio: *const bindings::folio) -> bool {
    // SAFETY: valid folio storage; the head bit is bit six of the first flags word.
    unsafe { ((*folio).__bindgen_anon_1.page.flags.f & PG_HEAD_BIT) != 0 }
}

#[inline(always)]
unsafe fn folio_order(folio: *const bindings::folio) -> c_uint {
    // SAFETY: valid folio storage.  _flags_1 is the first word of the second
    // page-sized union member; without NR_PAGES_IN_LARGE_FOLIO the order byte
    // alone determines the large-folio page count.
    unsafe {
        if !folio_test_large(folio) {
            0
        } else {
            ((*folio).__bindgen_anon_2.__bindgen_anon_1._flags_1 & 0xff) as c_uint
        }
    }
}

#[inline(always)]
unsafe fn folio_size(folio: *const bindings::folio) -> usize {
    // SAFETY: valid folio storage.
    unsafe { PAGE_SIZE.wrapping_shl(folio_order(folio)) }
}

#[inline(always)]
fn folio_test_hugetlb(_folio: *const bindings::folio) -> bool {
    // CONFIG_HUGETLB_PAGE is inactive; upstream FOLIO_TEST_FLAG_FALSE.
    false
}

#[inline(always)]
unsafe fn offset_in_folio(folio: *const bindings::folio, pos: i64) -> usize {
    // SAFETY: valid folio storage.
    unsafe { (pos as usize) & folio_size(folio).wrapping_sub(1) }
}

// XArray encoding primitives used by the xas_for_each inline expansion.
#[inline(always)]
fn xa_is_internal(entry: usize) -> bool {
    entry & 3 == 2
}

#[inline(always)]
fn xa_is_value(entry: usize) -> bool {
    entry & 1 != 0
}

#[inline(always)]
fn xas_not_node(node: usize) -> bool {
    (node & 3 != 0) || node == 0
}

#[inline(always)]
unsafe fn xas_reset(xas: *mut bindings::xa_state) {
    // SAFETY: caller supplies valid xa_state storage.
    unsafe { (*xas).xa_node = XAS_RESTART as *mut bindings::xa_node }
}

#[inline(always)]
unsafe fn xas_retry(xas: *mut bindings::xa_state, entry: usize) -> bool {
    if entry == XA_ZERO_ENTRY {
        return true;
    }
    if entry != XA_RETRY_ENTRY {
        return false;
    }
    // SAFETY: caller supplies valid xa_state storage.
    unsafe { xas_reset(xas) };
    true
}

/// RCU single-copy load of one xarray node slot.
#[inline(always)]
unsafe fn xa_entry(node: *mut bindings::xa_node, offset: c_uint) -> usize {
    // SAFETY: the upstream walker only calls this for offsets below 64.  A
    // volatile single-copy load is the active x86 rcu_dereference composition.
    unsafe {
        let slot = core::ptr::addr_of_mut!((*node).slots)
            .cast::<*mut c_void>()
            .add(offset as usize);
        core::ptr::read_volatile(slot) as usize
    }
}

/// Exact header-inline `xas_next_entry` expansion, including hard-case
/// fallbacks to the out-of-line xas_find interface.
#[inline(always)]
unsafe fn xas_next_entry(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void {
    // SAFETY: caller supplies a valid advanced xarray state under RCU lock.
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node as usize)
            || (*node).shift != 0
            || (*xas).xa_offset as usize != ((*xas).xa_index as usize & XA_CHUNK_MASK)
        {
            return bindings::xas_find(xas, max);
        }

        loop {
            if (*xas).xa_index >= max {
                return bindings::xas_find(xas, max);
            }
            if (*xas).xa_offset as usize == XA_CHUNK_MASK {
                return bindings::xas_find(xas, max);
            }
            let entry = xa_entry(node, (*xas).xa_offset as c_uint + 1);
            if xa_is_internal(entry) {
                return bindings::xas_find(xas, max);
            }
            (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
            if entry != 0 {
                return entry as *mut c_void;
            }
        }
    }
}

/// Extract/pin pages from UBUF/IOVEC iterators into the scatterlist.
unsafe fn extract_user_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller supplies valid iterator/table storage and sufficient sg
    // tail storage for sg_max entries plus the decanted page-pointer array.
    unsafe {
        let mut sg = (*sgtable).sgl.add((*sgtable).nents as usize);
        let array_bytes = (sg_max as usize).wrapping_mul(core::mem::size_of::<bindings::scatterlist>());
        let mut pages = (sg as *mut u8).wrapping_add(array_bytes) as *mut *mut bindings::page;
        pages = pages.wrapping_sub(sg_max as usize);
        let mut off: usize = 0;
        let mut ret: isize = 0;

        loop {
            let res = bindings::iov_iter_extract_pages(
                iter,
                core::ptr::addr_of_mut!(pages),
                maxsize as usize,
                sg_max,
                extraction_flags,
                core::ptr::addr_of_mut!(off),
            );
            if res <= 0 {
                while (*sgtable).nents > (*sgtable).orig_nents {
                    (*sgtable).nents = (*sgtable).nents.wrapping_sub(1);
                    let page = sg_page((*sgtable).sgl.add((*sgtable).nents as usize));
                    bindings::unpin_user_page(page);
                }
                return res;
            }

            let mut len = res as usize;
            maxsize = maxsize.wrapping_sub(len as isize);
            ret = ret.wrapping_add(len as isize);
            let mut npages = div_round_up(off.wrapping_add(len), PAGE_SIZE) as c_uint;
            sg_max = sg_max.wrapping_sub(npages);

            while npages > 0 {
                let page = *pages;
                let seg = core::cmp::min(PAGE_SIZE.wrapping_sub(off), len);
                *pages = core::ptr::null_mut();
                pages = pages.add(1);
                sg_set_page(sg, page, seg as c_uint, off as c_uint);
                (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
                sg = sg.add(1);
                len = len.wrapping_sub(seg);
                off = 0;
                npages = npages.wrapping_sub(1);
            }

            if !(maxsize > 0 && sg_max > 0) {
                break;
            }
        }
        ret
    }
}

/// Extract pages from a BVEC iterator without pinning them.
unsafe fn extract_bvec_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller supplies an ITER_BVEC iterator and valid table storage.
    unsafe {
        let bv = iter_bvec(iter);
        let mut sg = (*sgtable).sgl.add((*sgtable).nents as usize);
        let mut start = (*iter).iov_offset;
        let nr_segs = (*iter).__bindgen_anon_2.nr_segs as usize;
        let mut i: c_uint = 0;
        let mut ret: isize = 0;

        while (i as usize) < nr_segs {
            let bvec = bv.add(i as usize);
            let mut len = (*bvec).bv_len as usize;
            if start >= len {
                start = start.wrapping_sub(len);
                i = i.wrapping_add(1);
                continue;
            }

            len = core::cmp::min(maxsize as usize, len.wrapping_sub(start));
            let off = ((*bvec).bv_offset as usize).wrapping_add(start);
            sg_set_page(sg, (*bvec).bv_page, len as c_uint, off as c_uint);
            (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
            sg = sg.add(1);
            sg_max = sg_max.wrapping_sub(1);
            ret = ret.wrapping_add(len as isize);
            maxsize = maxsize.wrapping_sub(len as isize);
            if maxsize <= 0 || sg_max == 0 {
                break;
            }
            start = 0;
            i = i.wrapping_add(1);
        }

        if ret > 0 {
            bindings::iov_iter_advance(iter, ret as usize);
        }
        ret
    }
}

/// Extract pages from a KVEC iterator without pinning them.
unsafe fn extract_kvec_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller supplies an ITER_KVEC iterator and valid table storage.
    unsafe {
        let kv = iter_kvec(iter);
        let mut sg = (*sgtable).sgl.add((*sgtable).nents as usize);
        let mut start = (*iter).iov_offset;
        let nr_segs = (*iter).__bindgen_anon_2.nr_segs as usize;
        let mut i: c_uint = 0;
        let mut ret: isize = 0;

        while (i as usize) < nr_segs {
            let kvec = kv.add(i as usize);
            let mut len = (*kvec).iov_len;
            if start >= len {
                start = start.wrapping_sub(len);
                i = i.wrapping_add(1);
                continue;
            }

            let mut kaddr = ((*kvec).iov_base as usize).wrapping_add(start);
            let mut off = kaddr & !PAGE_MASK;
            len = core::cmp::min(maxsize as usize, len.wrapping_sub(start));
            kaddr &= PAGE_MASK;
            maxsize = maxsize.wrapping_sub(len as isize);
            ret = ret.wrapping_add(len as isize);

            loop {
                let seg = core::cmp::min(len, PAGE_SIZE.wrapping_sub(off));
                let page = if bindings::is_vmalloc_or_module_addr(kaddr as *const c_void) != 0 {
                    bindings::vmalloc_to_page(kaddr as *const c_void)
                } else {
                    virt_to_page(kaddr as *const c_void)
                };
                sg_set_page(sg, page, seg as c_uint, off as c_uint);
                (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
                sg = sg.add(1);
                sg_max = sg_max.wrapping_sub(1);
                len = len.wrapping_sub(seg);
                kaddr = kaddr.wrapping_add(PAGE_SIZE);
                off = 0;
                if !(len > 0 && sg_max > 0) {
                    break;
                }
            }
            ret = ret.wrapping_sub(len as isize);

            if maxsize <= 0 || sg_max == 0 {
                break;
            }
            start = 0;
            i = i.wrapping_add(1);
        }

        if ret > 0 {
            bindings::iov_iter_advance(iter, ret as usize);
        }
        ret
    }
}

/// Extract folio pages from an ITER_FOLIOQ iterator without pinning them.
unsafe fn extract_folioq_to_sg(
    iter: *mut bindings::iov_iter,
    maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller supplies an ITER_FOLIOQ iterator and valid table storage.
    unsafe {
        let mut folioq = iter_folioq(iter);
        let mut sg = (*sgtable).sgl.add((*sgtable).nents as usize);
        let mut slot = (*iter).__bindgen_anon_2.folioq_slot as c_uint;
        let mut ret: isize = 0;
        let mut offset = (*iter).iov_offset;

        bug_on(folioq.is_null());
        if slot >= FOLIO_BATCH_SIZE {
            folioq = folioq_next(folioq);
            if warn_on_once(folioq.is_null()) {
                return 0;
            }
            slot = 0;
        }

        loop {
            let folio = folioq_folio(folioq, slot);
            let fsize = folioq_folio_size(folioq, slot);
            if offset < fsize {
                let part = core::cmp::min(
                    maxsize.wrapping_sub(ret) as usize,
                    fsize.wrapping_sub(offset),
                );
                sg_set_page(sg, folio_page(folio, 0), part as c_uint, offset as c_uint);
                (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
                sg = sg.add(1);
                sg_max = sg_max.wrapping_sub(1);
                offset = offset.wrapping_add(part);
                ret = ret.wrapping_add(part as isize);
            }

            if offset >= fsize {
                offset = 0;
                slot = slot.wrapping_add(1);
                if slot >= FOLIO_BATCH_SIZE {
                    if folioq_next(folioq).is_null() {
                        let _ = warn_on_once((ret as usize) < iter_count(iter));
                        break;
                    }
                    folioq = folioq_next(folioq);
                    slot = 0;
                }
            }

            if !(sg_max > 0 && ret < maxsize) {
                break;
            }
        }

        set_iter_folioq(iter, folioq);
        (*iter).__bindgen_anon_2.folioq_slot = slot as u8;
        (*iter).iov_offset = offset;
        set_iter_count(iter, iter_count(iter).wrapping_sub(ret as usize));
        ret
    }
}

/// Extract folio pages from an ITER_XARRAY iterator without pinning them.
unsafe fn extract_xarray_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller supplies an ITER_XARRAY iterator and valid table storage.
    unsafe {
        let mut sg = (*sgtable).sgl.add((*sgtable).nents as usize);
        let xa = iter_xarray(iter);
        let mut start = ((*iter).__bindgen_anon_2.xarray_start as i64)
            .wrapping_add((*iter).iov_offset as i64);
        // C performs this division in unsigned long because PAGE_SIZE is
        // unsigned long; power-of-two division is the shift composition.
        let index = ((start as u64) >> PAGE_SHIFT) as c_ulong;
        let mut ret: isize = 0;

        let mut xas = core::mem::MaybeUninit::<bindings::xa_state>::uninit();
        let xas_ptr = xas.as_mut_ptr();
        rep_stosb(xas_ptr.cast::<u8>(), 0, core::mem::size_of::<bindings::xa_state>());
        (*xas_ptr).xa = xa;
        (*xas_ptr).xa_index = index;
        (*xas_ptr).xa_node = XAS_RESTART as *mut bindings::xa_node;

        rcu_read_lock_exact();
        let mut entry = bindings::xas_find(xas_ptr, c_ulong::MAX);
        while !entry.is_null() {
            if xas_retry(xas_ptr, entry as usize) {
                entry = xas_next_entry(xas_ptr, c_ulong::MAX);
                continue;
            }
            if warn_on(xa_is_value(entry as usize)) {
                break;
            }
            let folio = entry as *mut bindings::folio;
            if warn_on(folio_test_hugetlb(folio)) {
                break;
            }

            let offset = offset_in_folio(folio, start);
            let len = core::cmp::min(
                maxsize as usize,
                folio_size(folio).wrapping_sub(offset),
            );
            sg_set_page(sg, folio_page(folio, 0), len as c_uint, offset as c_uint);
            (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
            sg = sg.add(1);
            sg_max = sg_max.wrapping_sub(1);

            maxsize = maxsize.wrapping_sub(len as isize);
            start = start.wrapping_add(len as i64);
            ret = ret.wrapping_add(len as isize);
            if maxsize <= 0 || sg_max == 0 {
                break;
            }
            entry = xas_next_entry(xas_ptr, c_ulong::MAX);
        }
        rcu_read_unlock_exact();

        if ret > 0 {
            bindings::iov_iter_advance(iter, ret as usize);
        }
        ret
    }
}

#[export_name = "__func__.0"]
static FUNC_EXTRACT_ITER_TO_SG: [u8; 19] = *b"extract_iter_to_sg\0";

/// Extract pages from an iterator and add them to a scatterlist table.
///
/// # Safety
///
/// `iter`, `sgtable`, and the sg tail storage satisfy the upstream extraction
/// contract for the iterator type and `sg_max` entries.
#[export]
pub unsafe extern "C" fn extract_iter_to_sg(
    iter: *mut bindings::iov_iter,
    maxsize: usize,
    sgtable: *mut bindings::sg_table,
    sg_max: c_uint,
    extraction_flags: bindings::iov_iter_extraction_t,
) -> isize {
    if maxsize == 0 || sg_max == 0 {
        return 0;
    }

    // SAFETY: caller supplies valid iterator/table storage.
    unsafe {
        let iter_type = (*iter).iter_type as c_uint;
        if iter_type == ITER_UBUF || iter_type == ITER_IOVEC {
            return extract_user_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == ITER_BVEC {
            return extract_bvec_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == ITER_KVEC {
            return extract_kvec_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == ITER_FOLIOQ {
            return extract_folioq_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == ITER_XARRAY {
            return extract_xarray_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }

        // pr_err("%s(%u) unsupported\n", __func__, iov_iter_type(iter));
        // The leading \x01\x33 is KERNEL_SOH + KERN_ERR in the active printk
        // encoding, exactly the oracle's rodata string.
        let _ = bindings::_printk(
            c"\x013%s(%u) unsupported\n".as_ptr().cast(),
            FUNC_EXTRACT_ITER_TO_SG.as_ptr().cast::<c_char>(),
            iter_type,
        );
        let _ = warn_on_once(true);
    }
    -(EIO as isize)
}

// Upstream export order is significant and is emitted as one assembly item:
// separate global_asm! items are not a reliable ordering mechanism in LLVM
// integrated-assembler output.  extract_iter_to_sg is EXPORT_SYMBOL_GPL; all
// preceding records are plain EXPORT_SYMBOL.  This is link metadata, not
// translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_sg_nents:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_nents",
    "__export_symbol_sg_nents_for_len:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_nents_for_len",
    "__export_symbol_sg_nents_for_dma:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_nents_for_dma",
    "__export_symbol_sg_last:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_last",
    "__export_symbol_sg_init_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_init_table",
    "__export_symbol_sg_init_one:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_init_one",
    "__export_symbol___sg_free_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __sg_free_table",
    "__export_symbol_sg_free_append_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_free_append_table",
    "__export_symbol_sg_free_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_free_table",
    "__export_symbol___sg_alloc_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __sg_alloc_table",
    "__export_symbol_sg_alloc_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_alloc_table",
    "__export_symbol_sg_alloc_append_table_from_pages:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_alloc_append_table_from_pages",
    "__export_symbol_sg_alloc_table_from_pages_segment:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_alloc_table_from_pages_segment",
    "__export_symbol_sgl_alloc_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sgl_alloc_order",
    "__export_symbol_sgl_alloc:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sgl_alloc",
    "__export_symbol_sgl_free_n_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sgl_free_n_order",
    "__export_symbol_sgl_free_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sgl_free_order",
    "__export_symbol_sgl_free:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sgl_free",
    "__export_symbol___sg_page_iter_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __sg_page_iter_start",
    "__export_symbol___sg_page_iter_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __sg_page_iter_next",
    "__export_symbol___sg_page_iter_dma_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __sg_page_iter_dma_next",
    "__export_symbol_sg_miter_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_miter_start",
    "__export_symbol_sg_miter_skip:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_miter_skip",
    "__export_symbol_sg_miter_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_miter_next",
    "__export_symbol_sg_miter_stop:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_miter_stop",
    "__export_symbol_sg_copy_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_copy_buffer",
    "__export_symbol_sg_copy_from_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_copy_from_buffer",
    "__export_symbol_sg_copy_to_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_copy_to_buffer",
    "__export_symbol_sg_pcopy_from_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_pcopy_from_buffer",
    "__export_symbol_sg_pcopy_to_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_pcopy_to_buffer",
    "__export_symbol_sg_zero_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sg_zero_buffer",
    "__export_symbol_extract_iter_to_sg:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad extract_iter_to_sg",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_sg_nents:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_nents",
    "__export_symbol_sg_nents_for_len:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_nents_for_len",
    "__export_symbol_sg_nents_for_dma:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_nents_for_dma",
    "__export_symbol_sg_last:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_last",
    "__export_symbol_sg_init_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_init_table",
    "__export_symbol_sg_init_one:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_init_one",
    "__export_symbol___sg_free_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __sg_free_table",
    "__export_symbol_sg_free_append_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_free_append_table",
    "__export_symbol_sg_free_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_free_table",
    "__export_symbol___sg_alloc_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __sg_alloc_table",
    "__export_symbol_sg_alloc_table:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_alloc_table",
    "__export_symbol_sg_alloc_append_table_from_pages:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_alloc_append_table_from_pages",
    "__export_symbol_sg_alloc_table_from_pages_segment:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_alloc_table_from_pages_segment",
    "__export_symbol_sgl_alloc_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sgl_alloc_order",
    "__export_symbol_sgl_alloc:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sgl_alloc",
    "__export_symbol_sgl_free_n_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sgl_free_n_order",
    "__export_symbol_sgl_free_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sgl_free_order",
    "__export_symbol_sgl_free:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sgl_free",
    "__export_symbol___sg_page_iter_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __sg_page_iter_start",
    "__export_symbol___sg_page_iter_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __sg_page_iter_next",
    "__export_symbol___sg_page_iter_dma_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __sg_page_iter_dma_next",
    "__export_symbol_sg_miter_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_miter_start",
    "__export_symbol_sg_miter_skip:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_miter_skip",
    "__export_symbol_sg_miter_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_miter_next",
    "__export_symbol_sg_miter_stop:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_miter_stop",
    "__export_symbol_sg_copy_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_copy_buffer",
    "__export_symbol_sg_copy_from_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_copy_from_buffer",
    "__export_symbol_sg_copy_to_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_copy_to_buffer",
    "__export_symbol_sg_pcopy_from_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_pcopy_from_buffer",
    "__export_symbol_sg_pcopy_to_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_pcopy_to_buffer",
    "__export_symbol_sg_zero_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sg_zero_buffer",
    "__export_symbol_extract_iter_to_sg:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long extract_iter_to_sg",
    ".previous",
);
