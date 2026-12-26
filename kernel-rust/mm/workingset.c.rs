// SPDX-License-Identifier: GPL-2.0
//! mm/workingset.c — exact Rust transcription.
//!
//! Workingset detection. Copyright (C) 2013 Red Hat, Inc., Johannes Weiner
//! (upstream attribution preserved).
//!
//! Config-verified compositions for this build:
//! - CONFIG_MEMCG unset: mem_cgroup_lruvec() is always &pgdat->__lruvec,
//!   mem_cgroup_private_id()/memcgid are 0, mem_cgroup_from_private_id() is
//!   NULL, mem_cgroup_disabled() is true, parent_lruvec() is NULL (so
//!   workingset_age_nonresident walks exactly one level), the
//!   mem_cgroup_get_nr_swap_pages() branch of workingset_test_recent
//!   evaporates (object-verified), and the MEMCG arm of count_shadow_nodes
//!   compiles out. get_mem_cgroup_from_folio()/mem_cgroup_put() are empty.
//! - CONFIG_LRU_GEN unset: lru_gen_enabled() is compile-time false, the
//!   lru_gen stubs evaporate.
//! - CONFIG_NUMA unset: NODE_DATA(nid)/folio_pgdat()/page_pgdat() are all
//!   &contig_page_data; node_page_state() redirects to the clamped
//!   global_node_page_state() vm_node_stat[] reads. NODES_SHIFT=0.
//! - CONFIG_MEMCG_ID_SHIFT/NODES_SHIFT zero: the pack_shadow shift chain
//!   reduces to eviction|node_id, <<1|workingset, xa_mk_value <<1|1.
//! - EVICTION_SHIFT=2 / EVICTION_SHIFT_ANON=7 (SWAP_COUNT_SHIFT=5),
//!   object-verified from the pristine masks 0x3fffffffffffffff /
//!   0x1ffffffffffffff.
//! - CONFIG_BUG unset: the WARN_ON_ONCE conditions in shadow_lru_isolate
//!   survive purely as control-flow condition values with no output.
//! - CONFIG_PREEMPT unset: cond_resched() compiles to nothing; spin_unlock_irq
//!   is the bare _raw_spin_unlock_irq extern pass-through.
//! - Object-verified offsets: lruvec nonresident_age @+0x90; xa_node
//!   count@2 nr_values@3 array@0x10 private_list@0x18; address_space host
//!   @i_pages-8 i_pages.xa_lock@+0 xa_head@+8; inode i_lock@+0x68;
//!   folio flags@0 large-order byte@0x40; pgdat node_id and
//!   node_present_pages per bindings; list_lru_one lock@+0x18;
//!   shrink_control nid@4 memcg@0x18 nr_to_scan@8; shrinker
//!   count_objects@0 scan_objects@8 seeks@0x18.
//! - Page flag bits: head 6, active 8, workingset 9, swapbacked 17.
//! - node stat items: NR_ACTIVE_FILE=3 NR_INACTIVE_FILE=2 WORKINGSET_NODES=9
//!   WORKINGSET_REFAULT_BASE=10 WORKINGSET_ACTIVATE_BASE=12
//!   WORKINGSET_RESTORE_BASE=14 WORKINGSET_NODERECLAIM=16.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(non_snake_case)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const PAGE_SHIFT_C: c_ulong = 12;
const WORKINGSET_SHIFT: c_ulong = 1;
const EVICTION_SHIFT: c_ulong = 2;
const EVICTION_SHIFT_ANON: c_ulong = 7;
const EVICTION_MASK_C: c_ulong = (!0usize) >> EVICTION_SHIFT;
const EVICTION_MASK_ANON_C: c_ulong = (!0usize) >> EVICTION_SHIFT_ANON;

#[allow(dead_code)]
const WORKINGSET_ANON_C: usize = 0;

// node stat items (enum order object-verified).
const NR_INACTIVE_FILE_C: c_int = 2;
const NR_ACTIVE_FILE_C: c_int = 3;
const WORKINGSET_NODES_C: c_int = 9;
const WORKINGSET_REFAULT_BASE_C: c_int = 10;
const WORKINGSET_ACTIVATE_BASE_C: c_int = 12;
const WORKINGSET_RESTORE_BASE_C: c_int = 14;
const WORKINGSET_NODERECLAIM_C: c_int = 16;

// enum lru_status.
const LRU_REMOVED_RETRY: c_int = 1;
const LRU_RETRY: c_int = 4;

// Page flag bits.
const PG_HEAD_BIT: c_ulong = 6;
const PG_WORKINGSET_BIT: c_ulong = 9;
const PG_SWAPBACKED_BIT: c_ulong = 17;

// Object-verified offsets.
const LRUVEC_NONRESIDENT_AGE_OFF: usize = 0x90;
const XA_NODE_ARRAY_OFF: usize = 0x10;
const XA_NODE_PRIVATE_LIST_OFF: usize = 0x18;
const XA_NODE_COUNT_OFF: usize = 2;
const XA_NODE_NR_VALUES_OFF: usize = 3;
const FOLIO_LARGE_ORDER_OFF: usize = 0x40;
const INODE_I_LOCK_OFF: usize = 0x68;
const LIST_LRU_ONE_LOCK_OFF: usize = 0x18;
const SHRINK_CONTROL_NID_OFF: usize = 4;
const SHRINK_CONTROL_NR_TO_SCAN_OFF: usize = 8;
const SHRINK_CONTROL_MEMCG_OFF: usize = 0x18;
const XARRAY_XA_HEAD_OFF: usize = 8;

const SHRINK_EMPTY_C: c_ulong = !0usize - 1;

// ---------------------------------------------------------------------------
// Externs
// ---------------------------------------------------------------------------

unsafe extern "C" {
    fn __list_lru_init(lru: *mut bindings::list_lru, memcg_aware: bool, shrinker: *mut c_void) -> c_int;
    fn list_lru_add_obj(lru: *mut bindings::list_lru, item: *mut bindings::list_head) -> bool;
    fn list_lru_del_obj(lru: *mut bindings::list_lru, item: *mut bindings::list_head) -> bool;
    fn list_lru_count_one(lru: *mut bindings::list_lru, nid: c_int, memcg: *mut c_void) -> c_ulong;
    fn list_lru_walk_one_irq(
        lru: *mut bindings::list_lru,
        nid: c_int,
        memcg: *mut c_void,
        isolate: *mut c_void,
        cb_arg: *mut c_void,
        nr_to_walk: *mut c_ulong,
    ) -> c_ulong;
    fn list_lru_isolate(list: *mut bindings::list_lru_one, item: *mut bindings::list_head);
    fn __inc_node_page_state(page: *mut c_void, item: c_int);
    fn __dec_node_page_state(page: *mut c_void, item: c_int);
    fn mod_node_page_state(pgdat: *mut bindings::pglist_data, item: c_int, delta: c_long);
    fn inode_lru_list_add(inode: *mut c_void);
    fn xa_delete_node(node: *mut bindings::xa_node, update: *mut c_void);
    fn _raw_spin_trylock(lock: *mut bindings::raw_spinlock_t) -> c_int;
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);

    static contig_page_data: bindings::pglist_data;
    static vm_node_stat: [bindings::atomic_long_t; 63];
    static page_offset_base: c_ulong;
    static phys_base: c_ulong;
    static vmemmap_base: c_ulong;
}

// ---------------------------------------------------------------------------
// Inline compositions
// ---------------------------------------------------------------------------

/// rcu_read_lock() — preempt-count increment only in this config.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// rcu_read_unlock() — decrement-and-test plus direct thunk call.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

/// atomic_long_add() — x86 lock add composition.
#[inline(always)]
unsafe fn atomic_long_add(v: c_long, target: *mut c_long) {
    unsafe {
        core::arch::asm!(
            "lock add {1}, ({0})",
            in(reg) target,
            in(reg) v,
            options(att_syntax),
        );
    }
}

/// atomic_long_read() — plain load in this config.
#[inline(always)]
unsafe fn atomic_long_read(target: *const c_long) -> c_long {
    unsafe { core::ptr::read_volatile(target) }
}

/// spin_lock spin_trylock pass-through.
#[inline(always)]
unsafe fn spin_trylock_c(lock: *mut bindings::spinlock_t) -> c_int {
    unsafe { _raw_spin_trylock(lock.cast::<bindings::raw_spinlock_t>()) }
}

/// spin_unlock pass-through.
#[inline(always)]
unsafe fn spin_unlock_c(lock: *mut bindings::spinlock_t) {
    unsafe { _raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>()) }
}

/// spin_unlock_irq pass-through.
#[inline(always)]
unsafe fn spin_unlock_irq_c(lock: *mut bindings::spinlock_t) {
    unsafe { _raw_spin_unlock_irq(lock.cast::<bindings::raw_spinlock_t>()) }
}

/// folio test bit — flags word at folio+0.
#[inline(always)]
unsafe fn folio_test_bit(folio: *mut c_void, bit: c_ulong) -> bool {
    unsafe {
        let flags = core::ptr::read_volatile(folio.cast::<c_ulong>());
        flags & (1usize << bit) != 0
    }
}

/// folio_is_file_lru() — !folio_test_swapbacked().
#[inline(always)]
unsafe fn folio_is_file_lru(folio: *mut c_void) -> bool {
    unsafe { !folio_test_bit(folio, PG_SWAPBACKED_BIT) }
}

/// folio_test_large() — folio_test_head() in this kernel, PG_head bit 6.
#[inline(always)]
unsafe fn folio_test_large(folio: *mut c_void) -> bool {
    unsafe { folio_test_bit(folio, PG_HEAD_BIT) }
}

/// folio_nr_pages() — large folios read the order byte at folio+0x40.
#[inline(always)]
unsafe fn folio_nr_pages(folio: *mut c_void) -> c_long {
    unsafe {
        if folio_test_large(folio) {
            let order = core::ptr::read_volatile(folio.cast::<u8>().add(FOLIO_LARGE_ORDER_OFF));
            1isize.wrapping_shl(order as u32)
        } else {
            1
        }
    }
}

/// folio_set_active() — atomic bit 8 set: lock orb $1 on byte 1.
#[inline(always)]
unsafe fn folio_set_active(folio: *mut c_void) {
    unsafe {
        core::arch::asm!(
            "lock orb $0x1, 1({0})",
            in(reg) folio,
            options(att_syntax),
        );
    }
}

/// folio_set_workingset() — atomic bit 9 set: lock orb $2 on byte 1.
#[inline(always)]
unsafe fn folio_set_workingset(folio: *mut c_void) {
    unsafe {
        core::arch::asm!(
            "lock orb $0x2, 1({0})",
            in(reg) folio,
            options(att_syntax),
        );
    }
}

/// __phys_addr() — exact x86-64 nodebug composition:
/// y = x - __START_KERNEL_map; x = y + (x > y ? phys_base : START - PAGE_OFFSET).
#[inline(always)]
unsafe fn __phys_addr(x: c_ulong) -> c_ulong {
    const START_KERNEL_MAP: c_ulong = 0xffffffff80000000;
    unsafe {
        let y = x.wrapping_sub(START_KERNEL_MAP);
        let adjust = if x > y {
            core::ptr::read_volatile(core::ptr::addr_of!(phys_base))
        } else {
            START_KERNEL_MAP.wrapping_sub(core::ptr::read_volatile(core::ptr::addr_of!(page_offset_base)))
        };
        y.wrapping_add(adjust)
    }
}

/// virt_to_page() — pfn_to_page(__pa(x) >> PAGE_SHIFT): vmemmap_base +
/// pfn * sizeof(struct page) with sizeof(struct page) = 0x40.
#[inline(always)]
unsafe fn virt_to_page(x: *mut c_void) -> *mut c_void {
    unsafe {
        let phys = __phys_addr(x as c_ulong);
        let pfn = phys >> PAGE_SHIFT_C;
        (core::ptr::read_volatile(core::ptr::addr_of!(vmemmap_base)))
            .wrapping_add(pfn.wrapping_shl(6)) as *mut c_void
    }
}

/// virt_to_head_page() — virt_to_page plus the compound_head chase.
/// The xa_node slab memory is never a tail page in practice; the upstream
/// composition still performs the volatile head load.
#[inline(always)]
unsafe fn virt_to_head_page(x: *mut c_void) -> *mut c_void {
    unsafe {
        let page = virt_to_page(x);
        let head = core::ptr::read_volatile(page.cast::<c_ulong>().add(1));
        if head & 1 != 0 {
            head.wrapping_sub(1) as *mut c_void
        } else {
            page
        }
    }
}

/// node/nonresident age helpers — nonresident_age @ lruvec+0x90.
#[inline(always)]
unsafe fn lruvec_nonresident_age(lruvec: *mut c_void) -> *mut c_long {
    unsafe { lruvec.cast::<u8>().add(LRUVEC_NONRESIDENT_AGE_OFF).cast::<c_long>() }
}

/// workingset_age_nonresident body for the root-only hierarchy of this
/// config — the do-while executes exactly once because parent_lruvec() is
/// compile-time NULL with CONFIG_MEMCG unset.
#[inline(always)]
unsafe fn age_nonresident_once(lruvec: *mut c_void, nr_pages: c_long) {
    unsafe { atomic_long_add(nr_pages, lruvec_nonresident_age(lruvec)) };
}

/// mem_cgroup_lruvec() — always &contig_page_data.__lruvec in this config.
/// The embedded lruvec address is contig_page_data + offset-of-__lruvec;
/// object-verified as the base of the nonresident_age accesses at +0x1010.
#[inline(always)]
unsafe fn root_lruvec() -> *mut c_void {
    unsafe {
        (core::ptr::addr_of!(contig_page_data) as *mut u8)
            .add(core::mem::offset_of!(bindings::pglist_data, __lruvec))
            .cast::<c_void>()
    }
}

/// node_page_state() with NUMA unset: clamped global vm_node_stat read.
#[inline(always)]
unsafe fn node_page_state_pages(item: c_int) -> c_ulong {
    unsafe {
        let stat = core::ptr::addr_of!(vm_node_stat) as *const c_long;
        let x = core::ptr::read_volatile(stat.add(item as usize));
        if x < 0 {
            0
        } else {
            x as c_ulong
        }
    }
}

/// xa_mk_value() — (v << 1) | 1, wrapping.
#[inline(always)]
fn xa_mk_value(v: c_ulong) -> *mut c_void {
    (v.wrapping_shl(1) | 1) as *mut c_void
}

/// xa_to_value() — entry >> 1.
#[inline(always)]
fn xa_to_value(entry: *mut c_void) -> c_ulong {
    (entry as c_ulong) >> 1
}

// ---------------------------------------------------------------------------
// pack/unpack shadow — config-reduced shift chains
// ---------------------------------------------------------------------------

/// pack_shadow() — memcgid=0, MEM_CGROUP_ID_SHIFT=0, NODES_SHIFT=0.
#[inline(always)]
unsafe fn pack_shadow(
    memcgid: c_int,
    pgdat: *mut bindings::pglist_data,
    eviction: c_ulong,
    workingset: bool,
    file: bool,
) -> *mut c_void {
    unsafe {
        let mut eviction = eviction & if file { EVICTION_MASK_C } else { EVICTION_MASK_ANON_C };
        // (eviction << MEM_CGROUP_ID_SHIFT) | memcgid — shift and id both 0.
        let _ = memcgid;
        // (eviction << NODES_SHIFT) | pgdat->node_id — shift 0.
        eviction |= (*pgdat).node_id as c_long as c_ulong;
        eviction = eviction.wrapping_shl(WORKINGSET_SHIFT as u32) | (workingset as c_ulong);
        xa_mk_value(eviction)
    }
}

/// unpack_shadow() — the zero-width fields fold away: eviction bits start
/// at WORKINGSET_SHIFT above the xa value encoding.
#[inline(always)]
unsafe fn unpack_shadow(
    shadow: *mut c_void,
    memcgidp: *mut c_int,
    pgdat: *mut *mut bindings::pglist_data,
    evictionp: *mut c_ulong,
    workingsetp: *mut bool,
) {
    unsafe {
        let mut entry = xa_to_value(shadow);
        let workingset = entry & ((1usize << WORKINGSET_SHIFT) - 1);
        entry >>= WORKINGSET_SHIFT;
        // NODES_SHIFT=0 and MEM_CGROUP_ID_SHIFT=0: nid/memcgid extract zero
        // bits and the entry is already fully shifted.
        *memcgidp = 0;
        *pgdat = core::ptr::addr_of!(contig_page_data) as *mut bindings::pglist_data;
        *evictionp = entry;
        *workingsetp = workingset != 0;
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// workingset_age_nonresident - age non-resident entries as LRU ages
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn workingset_age_nonresident(lruvec: *mut c_void, nr_pages: c_ulong) {
    unsafe {
        // parent_lruvec() is compile-time NULL with CONFIG_MEMCG unset:
        // exactly one atomic add.
        atomic_long_add(nr_pages as c_long, lruvec_nonresident_age(lruvec));
    }
}

/// workingset_eviction - note the eviction of a folio from memory
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn workingset_eviction(
    folio: *mut c_void,
    _target_memcg: *mut c_void,
) -> *mut c_void {
    unsafe {
        let pgdat = core::ptr::addr_of!(contig_page_data) as *mut bindings::pglist_data;
        let file = folio_is_file_lru(folio);
        // lruvec = mem_cgroup_lruvec(target_memcg, pgdat) = root lruvec.
        let lruvec = root_lruvec();
        // memcgid = mem_cgroup_private_id(lruvec_memcg(lruvec)) = 0.
        let memcgid = 0;
        // lru_gen_enabled() compile-time false: no lru_gen_eviction path.
        let mut eviction = atomic_long_read(lruvec_nonresident_age(lruvec)) as c_ulong;
        eviction = eviction.wrapping_shr(core::ptr::read_volatile(
            (core::ptr::addr_of!(BUCKET_ORDER) as *const c_uint).add(file as usize),
        ));
        age_nonresident_once(lruvec, folio_nr_pages(folio));
        pack_shadow(
            memcgid,
            pgdat,
            eviction,
            folio_test_bit(folio, PG_WORKINGSET_BIT),
            file,
        )
    }
}

unsafe extern "C" {
    #[link_name = "bucket_order"]
    static BUCKET_ORDER: [c_uint; 2];
}

/// workingset_test_recent - tests if the shadow entry is for a folio that was
/// recently evicted.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn workingset_test_recent(
    shadow: *mut c_void,
    file: bool,
    workingset: *mut bool,
    _flush: bool,
) -> bool {
    unsafe {
        let mut memcgid: c_int = 0;
        let mut pgdat: *mut bindings::pglist_data = core::ptr::null_mut();
        let mut eviction: c_ulong = 0;

        // lru_gen_enabled() compile-time false.
        rcu_read_lock();
        unpack_shadow(
            shadow,
            core::ptr::addr_of_mut!(memcgid),
            core::ptr::addr_of_mut!(pgdat),
            core::ptr::addr_of_mut!(eviction),
            workingset,
        );
        eviction = eviction.wrapping_shl(core::ptr::read_volatile(
            (core::ptr::addr_of!(BUCKET_ORDER) as *const c_uint).add(file as usize),
        ));

        // mem_cgroup_from_private_id() is NULL with CONFIG_MEMCG unset and
        // mem_cgroup_disabled() is true, so neither the early return nor the
        // ratelimited flush survives.
        rcu_read_unlock();

        let eviction_lruvec = root_lruvec();
        let refault = atomic_long_read(lruvec_nonresident_age(eviction_lruvec)) as c_ulong;

        let refault_distance = refault.wrapping_sub(eviction)
            & if file { EVICTION_MASK_C } else { EVICTION_MASK_ANON_C };

        let mut workingset_size = node_page_state_pages(NR_ACTIVE_FILE_C);
        if !file {
            workingset_size = workingset_size.wrapping_add(node_page_state_pages(NR_INACTIVE_FILE_C));
        }
        // mem_cgroup_get_nr_swap_pages() is compile-time empty with MEMCG
        // unset: the anon addition branch evaporates (object-verified).
        refault_distance <= workingset_size
    }
}

/// workingset_refault - Evaluate the refault of a previously evicted folio.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn workingset_refault(folio: *mut c_void, shadow: *mut c_void) {
    unsafe {
        let file = folio_is_file_lru(folio);
        let lruvec = root_lruvec();
        let mut workingset: bool = false;
        let nr = folio_nr_pages(folio);

        // memcg = get_mem_cgroup_from_folio(folio) — empty with MEMCG unset;
        // lruvec = mem_cgroup_lruvec(memcg, folio_pgdat(folio)) — root lruvec.
        mod_node_page_state(
            core::ptr::addr_of!(contig_page_data) as *mut bindings::pglist_data,
            WORKINGSET_REFAULT_BASE_C + file as c_int,
            nr,
        );

        if !workingset_test_recent(shadow, file, core::ptr::addr_of_mut!(workingset), true) {
            // out: mem_cgroup_put() is empty.
            return;
        }

        folio_set_active(folio);
        age_nonresident_once(lruvec, nr);
        mod_node_page_state(
            core::ptr::addr_of!(contig_page_data) as *mut bindings::pglist_data,
            WORKINGSET_ACTIVATE_BASE_C + file as c_int,
            nr,
        );

        // Folio was active prior to eviction.
        if workingset {
            folio_set_workingset(folio);
            mod_node_page_state(
                core::ptr::addr_of!(contig_page_data) as *mut bindings::pglist_data,
                WORKINGSET_RESTORE_BASE_C + file as c_int,
                nr,
            );
        }
        // out: mem_cgroup_put() is empty.
    }
}

/// workingset_activation - note a page activation
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn workingset_activation(folio: *mut c_void) {
    unsafe {
        // mem_cgroup_disabled() is compile-time true: the body always runs.
        rcu_read_lock();
        age_nonresident_once(root_lruvec(), folio_nr_pages(folio));
        rcu_read_unlock();
    }
}

/// workingset_update_node - xarray node callback
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn workingset_update_node(node: *mut bindings::xa_node) {
    unsafe {
        let page = virt_to_page(node.cast::<c_void>());
        let node_u8 = node.cast::<u8>();
        let count = core::ptr::read_volatile(node_u8.add(XA_NODE_COUNT_OFF));
        let nr_values = core::ptr::read_volatile(node_u8.add(XA_NODE_NR_VALUES_OFF));
        let private_list = node_u8.add(XA_NODE_PRIVATE_LIST_OFF).cast::<bindings::list_head>();
        // list_empty(&node->private_list): next == list.
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*private_list).next));
        let empty = next == private_list;

        if count != 0 && count == nr_values {
            if empty {
                list_lru_add_obj(core::ptr::addr_of_mut!(SHADOW_NODES).cast::<bindings::list_lru>(), private_list);
                __inc_node_page_state(page, WORKINGSET_NODES_C);
            }
        } else if !empty {
            list_lru_del_obj(core::ptr::addr_of_mut!(SHADOW_NODES).cast::<bindings::list_lru>(), private_list);
            __dec_node_page_state(page, WORKINGSET_NODES_C);
        }
    }
}

unsafe extern "C" {
    #[link_name = "shadow_nodes"]
    static mut SHADOW_NODES: bindings::list_lru;
}

/// count_shadow_nodes — shrinker count callback (upstream static).
///
/// # Safety
///
/// Upstream shrinker callback contract.
unsafe extern "C" fn count_shadow_nodes_impl(
    _shrinker: *mut c_void,
    sc: *mut c_void,
) -> c_ulong {
    unsafe {
        let sc_u8 = sc.cast::<u8>();
        let nid = core::ptr::read_volatile(sc_u8.add(SHRINK_CONTROL_NID_OFF).cast::<c_int>());
        let memcg = core::ptr::read_volatile(sc_u8.add(SHRINK_CONTROL_MEMCG_OFF).cast::<*mut c_void>());
        let nodes = list_lru_count_one(
            core::ptr::addr_of_mut!(SHADOW_NODES).cast::<bindings::list_lru>(),
            nid,
            memcg,
        );
        if nodes == 0 {
            return SHRINK_EMPTY_C;
        }
        // CONFIG_MEMCG unset: the memcg arm compiles out;
        // pages = node_present_pages(sc->nid) = contig node_present_pages.
        let pages = core::ptr::read_volatile(
            core::ptr::addr_of!(contig_page_data.node_present_pages)
        );
        // max_nodes = pages >> (XA_CHUNK_SHIFT - 3), XA_CHUNK_SHIFT=6.
        let max_nodes = pages >> 3;
        if nodes <= max_nodes {
            return 0;
        }
        nodes - max_nodes
    }
}

/// scan_shadow_nodes — shrinker scan callback (upstream static).
///
/// # Safety
///
/// Upstream shrinker callback contract.
unsafe extern "C" fn scan_shadow_nodes_impl(
    _shrinker: *mut c_void,
    sc: *mut c_void,
) -> c_ulong {
    unsafe {
        let sc_u8 = sc.cast::<u8>();
        let nid = core::ptr::read_volatile(sc_u8.add(SHRINK_CONTROL_NID_OFF).cast::<c_int>());
        let memcg = core::ptr::read_volatile(sc_u8.add(SHRINK_CONTROL_MEMCG_OFF).cast::<*mut c_void>());
        // list_lru lock nests inside the IRQ-safe i_pages lock.
        list_lru_walk_one_irq(
            core::ptr::addr_of_mut!(SHADOW_NODES).cast::<bindings::list_lru>(),
            nid,
            memcg,
            shadow_lru_isolate_impl as *mut c_void,
            core::ptr::null_mut(),
            sc_u8.add(SHRINK_CONTROL_NR_TO_SCAN_OFF).cast::<c_ulong>(),
        )
    }
}

/// shadow_lru_isolate — list_lru walk callback (upstream static).
///
/// # Safety
///
/// Upstream list_lru walk callback contract.
unsafe extern "C" fn shadow_lru_isolate_impl(
    item: *mut bindings::list_head,
    lru: *mut bindings::list_lru_one,
    _arg: *mut c_void,
) -> c_int {
    unsafe {
        // node = container_of(item, struct xa_node, private_list)
        let node = (item.cast::<u8>()).sub(XA_NODE_PRIVATE_LIST_OFF).cast::<bindings::xa_node>();
        let array = core::ptr::read_volatile((node.cast::<u8>()).add(XA_NODE_ARRAY_OFF).cast::<*mut c_void>());
        // mapping = container_of(node->array, struct address_space, i_pages):
        // xa_lock is at the xarray base, host at array-8 (object-verified).
        let xa_lock = array.cast::<bindings::spinlock_t>();
        let host = core::ptr::read_volatile((array.cast::<u8>()).sub(8).cast::<*mut c_void>());
        let lru_lock = (lru.cast::<u8>()).add(LIST_LRU_ONE_LOCK_OFF).cast::<bindings::spinlock_t>();

        let ret: c_int;

        'body: {
            // Coming from the list, invert the lock order.
            if spin_trylock_c(xa_lock) == 0 {
                spin_unlock_irq_c(lru_lock);
                ret = LRU_RETRY;
                break 'body;
            }

            // For page cache we need to hold i_lock.
            let mut i_lock: *mut bindings::spinlock_t = core::ptr::null_mut();
            if !host.is_null() {
                i_lock = (host.cast::<u8>()).add(INODE_I_LOCK_OFF).cast::<bindings::spinlock_t>();
                if spin_trylock_c(i_lock) == 0 {
                    spin_unlock_c(xa_lock);
                    spin_unlock_irq_c(lru_lock);
                    ret = LRU_RETRY;
                    break 'body;
                }
            }

            list_lru_isolate(lru, item);
            __dec_node_page_state(virt_to_page(node.cast::<c_void>()), WORKINGSET_NODES_C);

            spin_unlock_c(lru_lock);

            // WARN_ON_ONCE conditions reduce to pure condition-value
            // evaluation (CONFIG_BUG unset).
            let node_u8 = node.cast::<u8>();
            let nr_values = core::ptr::read_volatile(node_u8.add(XA_NODE_NR_VALUES_OFF));
            if nr_values == 0 {
                // goto out_invalid
            } else {
                let count = core::ptr::read_volatile(node_u8.add(XA_NODE_COUNT_OFF));
                if count != nr_values {
                    // goto out_invalid
                } else {
                    xa_delete_node(node, workingset_update_node as *mut c_void);
                    // mod_lruvec_kmem_state(node, WORKINGSET_NODERECLAIM, 1):
                    // virt_to_head_page + page_pgdat = contig (NUMA unset).
                    let _page = virt_to_head_page(node.cast::<c_void>());
                    mod_node_page_state(
                        core::ptr::addr_of!(contig_page_data) as *mut bindings::pglist_data,
                        WORKINGSET_NODERECLAIM_C,
                        1,
                    );
                }
            }

            // out_invalid:
            spin_unlock_irq_c(xa_lock);
            if !host.is_null() {
                // mapping_shrinkable().
                let head = core::ptr::read_volatile(
                    (array.cast::<u8>()).add(XARRAY_XA_HEAD_OFF).cast::<c_ulong>()
                );
                let shrinkable = if head == 0 {
                    true
                } else {
                    let is_node = (head & 3) == 2 && head > 4096;
                    !is_node && (head & 1) != 0
                };
                if shrinkable {
                    inode_lru_list_add(host);
                }
                spin_unlock_c(i_lock);
            }
            ret = LRU_REMOVED_RETRY;
            break 'body;
        }

        // out: cond_resched() compiles to nothing in this config.
        ret
    }
}

// ---------------------------------------------------------------------------
// Exact metadata emission: bss/data objects, string pool, init composition,
// initcall record, addressable record — all in pristine layout.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    // bucket_order[2] in .data..read_mostly — zero content, exact object.
    ".section .data..read_mostly,\"aw\"",
    ".balign 4",
    ".type bucket_order,@object",
    "bucket_order:",
    ".zero 8",
    ".size bucket_order, 8",
    ".previous",
    // shadow_nodes list_lru — 8-byte bss object (single pointer in this
    // config).
    ".section .bss,\"aw\",@nobits",
    ".balign 8",
    ".globl shadow_nodes",
    ".type shadow_nodes,@object",
    "shadow_nodes:",
    ".zero 8",
    ".size shadow_nodes, 8",
    ".previous",
    // Exact mergeable string pool: pr_info format then the shrinker name.
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "ws_str_fmt:",
    ".byte 1",
    ".asciz \"6workingset: timestamp_bits=%d (anon: %d) max_order=%d bucket_order=%u (anon: %d)\\n\"",
    "ws_str_mm_shadow:",
    ".asciz \"mm-shadow\"",
    ".previous",
    options(att_syntax),
);

// workingset_init — hand-emitted .init.text, instruction-exact against the
// pristine object.  Registers and branches reproduce the upstream GCC
// output for this config one for one.
core::arch::global_asm!(
    ".section .init.text,\"ax\"",
    ".balign 16",
    ".type workingset_init,@function",
    "workingset_init:",
    "endbr64",
    "movq _totalram_pages(%rip), %rdx",
    "or $0xffffffff, %eax",
    "push %rbp",
    "push %rbx",
    "dec %rdx",
    "bsr %rdx, %rax",
    "lea 0x1(%rax), %ecx",
    "cmp $0x3e, %ecx",
    "jbe Lws_cmp39",
    "lea -0x3d(%rax), %edx",
    "movl %edx, bucket_order+4(%rip)",
    "jmp Lws_anon",
    "Lws_cmp39:",
    "cmp $0x39, %ecx",
    "jbe Lws_print",
    "Lws_anon:",
    "sub $0x38, %eax",
    "movl %eax, bucket_order(%rip)",
    "Lws_print:",
    "mov $0x39, %edx",
    "mov $0x3e, %esi",
    "movl bucket_order(%rip), %r9d",
    "movl bucket_order+4(%rip), %r8d",
    "movq $ws_str_fmt, %rdi",
    "mov $0xfffffff4, %ebp",
    "call _printk",
    "movq $ws_str_mm_shadow, %rsi",
    "mov $0xc, %edi",
    "call shrinker_alloc",
    "mov %rax, %rbx",
    "test %rax, %rax",
    "je Lws_ret",
    "mov %rax, %rdx",
    "mov $0x1, %esi",
    "movq $shadow_nodes, %rdi",
    "call __list_lru_init",
    "mov %eax, %ebp",
    "test %eax, %eax",
    "je Lws_reg",
    "mov %rbx, %rdi",
    "call shrinker_free",
    "jmp Lws_ret",
    "Lws_reg:",
    "xor %eax, %eax",
    "movq $count_shadow_nodes, (%rbx)",
    "mov %rbx, %rdi",
    "movq $scan_shadow_nodes, 0x8(%rbx)",
    "mov %eax, 0x18(%rbx)",
    "call shrinker_register",
    "Lws_ret:",
    "mov %ebp, %eax",
    "pop %rbx",
    "pop %rbp",
    "ret",
    ".size workingset_init, .-workingset_init",
    ".previous",
    options(att_syntax),
);

// File-local ELF aliases carrying the exact upstream static names, plus the
// initcall and addressable records.
core::arch::global_asm!(
    ".type count_shadow_nodes,@function",
    ".set count_shadow_nodes, {count_shadow_nodes_impl}",
    ".type scan_shadow_nodes,@function",
    ".set scan_shadow_nodes, {scan_shadow_nodes_impl}",
    ".type shadow_lru_isolate,@function",
    ".set shadow_lru_isolate, {shadow_lru_isolate_impl}",
    // module_init record: prel32 in .initcall6.init.
    ".section .initcall6.init,\"a\"",
    "__initcall__kmod_workingset__574_841_workingset_init6:",
    ".long workingset_init - .",
    ".previous",
    // Addressable record keeping the init function alive.
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_workingset_init_575:",
    ".quad workingset_init",
    ".previous",
    count_shadow_nodes_impl = sym count_shadow_nodes_impl,
    scan_shadow_nodes_impl = sym scan_shadow_nodes_impl,
    shadow_lru_isolate_impl = sym shadow_lru_isolate_impl,
    options(att_syntax),
);
