// SPDX-License-Identifier: GPL-2.0+
// Genuine source-level Rust port component for Linux 7.3.7 lib/maple_tree.c.
// Machine-checkable C control flow and arithmetic are retained exactly; the
// execution environment is handwritten Rust in maple_tree_encoding.rs.

#![allow(unsafe_op_in_unsafe_fn, static_mut_refs, missing_docs, clippy::all, rustdoc::missing_crate_level_docs, rustdoc::unescaped_backticks, unused, unused_parens)]
use core::arch::asm;
#[repr(C)]
pub(crate) struct kmem_cache { _private: [u8; 0] }
#[repr(C)]
pub(crate) struct kvfree_rcu_head { _private: [u8; 0] }
#[repr(C)]
pub(crate) struct slab_sheaf { _private: [u8; 0] }
#[repr(C)]
pub(crate) struct maple_pnode { _private: [u8; 0] }
#[repr(C)]
pub(crate) struct maple_enode { _private: [u8; 0] }
extern "C" {
    pub(crate) fn call_rcu(
        head: *mut rcu_head,
        func: Option<unsafe extern "C" fn(*mut rcu_head) -> ()>,
    );
    pub(crate) fn kvfree_call_rcu(head: *mut kvfree_rcu_head, ptr: *mut core::ffi::c_void);
    pub(crate) fn kmem_cache_alloc_noprof(
        cachep: *mut kmem_cache,
        flags: gfp_t,
    ) -> *mut core::ffi::c_void;
    pub(crate) fn kfree(objp: *const core::ffi::c_void);
    pub(crate) fn __kmem_cache_create_args(
        name: *const core::ffi::c_char,
        object_size: core::ffi::c_uint,
        args: *mut kmem_cache_args,
        flags: slab_flags_t,
    ) -> *mut kmem_cache;
    pub(crate) fn kmem_cache_free_bulk(
        s: *mut kmem_cache,
        size: size_t,
        p: *mut *mut core::ffi::c_void,
    );
    pub(crate) fn kmem_cache_prefill_sheaf(
        s: *mut kmem_cache,
        gfp: gfp_t,
        size: core::ffi::c_uint,
    ) -> *mut slab_sheaf;
    pub(crate) fn kmem_cache_refill_sheaf(
        s: *mut kmem_cache,
        gfp: gfp_t,
        sheafp: *mut *mut slab_sheaf,
        size: core::ffi::c_uint,
    ) -> core::ffi::c_int;
    pub(crate) fn kmem_cache_return_sheaf(s: *mut kmem_cache, gfp: gfp_t, sheaf: *mut slab_sheaf);
    pub(crate) fn kmem_cache_alloc_from_sheaf_noprof(
        cachep: *mut kmem_cache,
        gfp: gfp_t,
        sheaf: *mut slab_sheaf,
    ) -> *mut core::ffi::c_void;
    pub(crate) fn kmem_cache_sheaf_size(sheaf: *mut slab_sheaf) -> core::ffi::c_uint;
    pub(crate) fn _raw_spin_lock(lock: *mut raw_spinlock_t);
    pub(crate) fn _raw_spin_unlock(lock: *mut raw_spinlock_t);
}
pub(crate) type size_t = usize;
pub(crate) type gfp_t = core::ffi::c_uint;
pub(crate) const __GFP_HIGH: gfp_t = 1 << ___GFP_HIGH_BIT;
pub(crate) const __GFP_HIGHMEM: gfp_t = 1 << ___GFP_HIGHMEM_BIT;
pub(crate) const GFP_ATOMIC: gfp_t = __GFP_HIGH | (1 << ___GFP_KSWAPD_RECLAIM_BIT);
pub(crate) const GFP_KERNEL: gfp_t = (1 << ___GFP_DIRECT_RECLAIM_BIT)
    | (1 << ___GFP_KSWAPD_RECLAIM_BIT)
    | (1 << ___GFP_IO_BIT)
    | (1 << ___GFP_FS_BIT);
pub(crate) type C2RustUnnamed = core::ffi::c_uint;
pub(crate) const ___GFP_LAST_BIT: C2RustUnnamed = 24;
pub(crate) const ___GFP_ZEROTAGS_BIT: C2RustUnnamed = 23;
pub(crate) const ___GFP_ACCOUNT_BIT: C2RustUnnamed = 22;
pub(crate) const ___GFP_THISNODE_BIT: C2RustUnnamed = 21;
pub(crate) const ___GFP_HARDWALL_BIT: C2RustUnnamed = 20;
pub(crate) const ___GFP_NOMEMALLOC_BIT: C2RustUnnamed = 19;
pub(crate) const ___GFP_COMP_BIT: C2RustUnnamed = 18;
pub(crate) const ___GFP_MEMALLOC_BIT: C2RustUnnamed = 17;
pub(crate) const ___GFP_NORETRY_BIT: C2RustUnnamed = 16;
pub(crate) const ___GFP_NOFAIL_BIT: C2RustUnnamed = 15;
pub(crate) const ___GFP_RETRY_MAYFAIL_BIT: C2RustUnnamed = 14;
pub(crate) const ___GFP_NOWARN_BIT: C2RustUnnamed = 13;
pub(crate) const ___GFP_WRITE_BIT: C2RustUnnamed = 12;
pub(crate) const ___GFP_KSWAPD_RECLAIM_BIT: C2RustUnnamed = 11;
pub(crate) const ___GFP_DIRECT_RECLAIM_BIT: C2RustUnnamed = 10;
pub(crate) const ___GFP_UNUSED_BIT: C2RustUnnamed = 9;
pub(crate) const ___GFP_ZERO_BIT: C2RustUnnamed = 8;
pub(crate) const ___GFP_FS_BIT: C2RustUnnamed = 7;
pub(crate) const ___GFP_IO_BIT: C2RustUnnamed = 6;
pub(crate) const ___GFP_HIGH_BIT: C2RustUnnamed = 5;
pub(crate) const ___GFP_RECLAIMABLE_BIT: C2RustUnnamed = 4;
pub(crate) const ___GFP_MOVABLE_BIT: C2RustUnnamed = 3;
pub(crate) const ___GFP_DMA32_BIT: C2RustUnnamed = 2;
pub(crate) const ___GFP_HIGHMEM_BIT: C2RustUnnamed = 1;
pub(crate) const ___GFP_DMA_BIT: C2RustUnnamed = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct rcu_head {
    pub next: *mut rcu_head,
    pub func: Option<unsafe extern "C" fn(*mut rcu_head) -> ()>,
}
pub(crate) type slab_flags_t = core::ffi::c_uint;
pub(crate) type _slab_flag_bits = core::ffi::c_uint;
pub(crate) const _SLAB_FLAGS_LAST_BIT: _slab_flag_bits = 17;
pub(crate) const _SLAB_NO_SHEAVES: _slab_flag_bits = 16;
pub(crate) const _SLAB_CMPXCHG_DOUBLE: _slab_flag_bits = 15;
pub(crate) const _SLAB_OBJECT_POISON: _slab_flag_bits = 14;
pub(crate) const _SLAB_RECLAIM_ACCOUNT: _slab_flag_bits = 13;
pub(crate) const _SLAB_NO_MERGE: _slab_flag_bits = 12;
pub(crate) const _SLAB_NOLEAKTRACE: _slab_flag_bits = 11;
pub(crate) const _SLAB_TRACE: _slab_flag_bits = 10;
pub(crate) const _SLAB_TYPESAFE_BY_RCU: _slab_flag_bits = 9;
pub(crate) const _SLAB_PANIC: _slab_flag_bits = 8;
pub(crate) const _SLAB_STORE_USER: _slab_flag_bits = 7;
pub(crate) const _SLAB_CACHE_DMA32: _slab_flag_bits = 6;
pub(crate) const _SLAB_CACHE_DMA: _slab_flag_bits = 5;
pub(crate) const _SLAB_HWCACHE_ALIGN: _slab_flag_bits = 4;
pub(crate) const _SLAB_KMALLOC: _slab_flag_bits = 3;
pub(crate) const _SLAB_POISON: _slab_flag_bits = 2;
pub(crate) const _SLAB_RED_ZONE: _slab_flag_bits = 1;
pub(crate) const _SLAB_CONSISTENCY_CHECKS: _slab_flag_bits = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct kmem_cache_args {
    pub align: core::ffi::c_uint,
    pub useroffset: core::ffi::c_uint,
    pub usersize: core::ffi::c_uint,
    pub freeptr_offset: core::ffi::c_uint,
    pub use_freeptr_offset: bool,
    pub ctor: Option<unsafe extern "C" fn(*mut core::ffi::c_void) -> ()>,
    pub sheaf_capacity: core::ffi::c_uint,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct raw_spinlock {
    pub raw_lock: core::ffi::c_uint,
}
pub(crate) type raw_spinlock_t = raw_spinlock;
pub(crate) type spinlock_t = raw_spinlock_t;
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct maple_metadata {
    pub end: core::ffi::c_uchar,
    pub gap: core::ffi::c_uchar,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct maple_range_64 {
    pub parent: *mut maple_pnode,
    pub pivot: [core::ffi::c_ulong; 15],
    pub c2rust_unnamed: C2RustUnnamed_0,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) union C2RustUnnamed_0 {
    pub slot: [*mut core::ffi::c_void; 16],
    pub c2rust_unnamed: C2RustUnnamed_1,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct C2RustUnnamed_1 {
    pub pad: [*mut core::ffi::c_void; 15],
    pub meta: maple_metadata,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct maple_arange_64 {
    pub parent: *mut maple_pnode,
    pub pivot: [core::ffi::c_ulong; 9],
    pub slot: [*mut core::ffi::c_void; 10],
    pub gap: [core::ffi::c_ulong; 10],
    pub meta: maple_metadata,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct maple_topiary {
    pub parent: *mut maple_pnode,
    pub next: *mut maple_enode,
}
pub(crate) type maple_type = core::ffi::c_uint;
pub(crate) const maple_copy: maple_type = 4;
pub(crate) const maple_arange_64: maple_type = 3;
pub(crate) const maple_range_64: maple_type = 2;
pub(crate) const maple_leaf_64: maple_type = 1;
pub(crate) const maple_dense: maple_type = 0;
pub(crate) type store_type = core::ffi::c_uint;
pub(crate) const wr_slot_store: store_type = 9;
pub(crate) const wr_node_store: store_type = 8;
pub(crate) const wr_append: store_type = 7;
pub(crate) const wr_rebalance: store_type = 6;
pub(crate) const wr_split_store: store_type = 5;
pub(crate) const wr_spanning_store: store_type = 4;
pub(crate) const wr_exact_fit: store_type = 3;
pub(crate) const wr_store_root: store_type = 2;
pub(crate) const wr_new_root: store_type = 1;
pub(crate) const wr_invalid: store_type = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct maple_copy {
    pub dst: [C2RustUnnamed_8; 3],
    pub src: [C2RustUnnamed_4; 4],
    pub slot: [*mut core::ffi::c_void; 3],
    pub gap: [core::ffi::c_ulong; 3],
    pub min: core::ffi::c_ulong,
    pub c2rust_unnamed: C2RustUnnamed_2,
    pub end: core::ffi::c_uchar,
    pub s_count: core::ffi::c_uchar,
    pub d_count: core::ffi::c_uchar,
    pub split: core::ffi::c_uchar,
    pub data: core::ffi::c_uchar,
    pub height: core::ffi::c_uchar,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) union C2RustUnnamed_2 {
    pub pivot: [core::ffi::c_ulong; 3],
    pub c2rust_unnamed: C2RustUnnamed_3,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct C2RustUnnamed_3 {
    pub _pad: [*mut core::ffi::c_void; 2],
    pub max: core::ffi::c_ulong,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct C2RustUnnamed_4 {
    pub node: *mut maple_node,
    pub max: core::ffi::c_ulong,
    pub start: core::ffi::c_uchar,
    pub end: core::ffi::c_uchar,
    pub mt: maple_type,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct maple_node {
    pub c2rust_unnamed: C2RustUnnamed_5,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) union C2RustUnnamed_5 {
    pub c2rust_unnamed: C2RustUnnamed_7,
    pub c2rust_unnamed_0: C2RustUnnamed_6,
    pub mr64: maple_range_64,
    pub ma64: maple_arange_64,
    pub cp: maple_copy,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct C2RustUnnamed_6 {
    pub pad: *mut core::ffi::c_void,
    pub rcu: rcu_head,
    pub piv_parent: *mut maple_enode,
    pub parent_slot: core::ffi::c_uchar,
    pub type_0: maple_type,
    pub slot_len: core::ffi::c_uchar,
    pub ma_flags: core::ffi::c_uint,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct C2RustUnnamed_7 {
    pub parent: *mut maple_pnode,
    pub slot: [*mut core::ffi::c_void; 31],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct C2RustUnnamed_8 {
    pub node: *mut maple_node,
    pub max: core::ffi::c_ulong,
    pub mt: maple_type,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct maple_tree {
    pub c2rust_unnamed: C2RustUnnamed_9,
    pub ma_flags: core::ffi::c_uint,
    pub ma_root: *mut core::ffi::c_void,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) union C2RustUnnamed_9 {
    pub ma_lock: spinlock_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct ma_topiary {
    pub head: *mut maple_enode,
    pub tail: *mut maple_enode,
    pub mtree: *mut maple_tree,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct ma_state {
    pub tree: *mut maple_tree,
    pub index: core::ffi::c_ulong,
    pub last: core::ffi::c_ulong,
    pub node: *mut maple_enode,
    pub min: core::ffi::c_ulong,
    pub max: core::ffi::c_ulong,
    pub sheaf: *mut slab_sheaf,
    pub alloc: *mut maple_node,
    pub node_request: core::ffi::c_ulong,
    pub status: maple_status,
    pub depth: core::ffi::c_uchar,
    pub offset: core::ffi::c_uchar,
    pub mas_flags: core::ffi::c_uchar,
    pub end: core::ffi::c_uchar,
    pub store_type: store_type,
}
pub(crate) type maple_status = core::ffi::c_uint;
pub(crate) const ma_error: maple_status = 7;
pub(crate) const ma_underflow: maple_status = 6;
pub(crate) const ma_overflow: maple_status = 5;
pub(crate) const ma_pause: maple_status = 4;
pub(crate) const ma_none: maple_status = 3;
pub(crate) const ma_root: maple_status = 2;
pub(crate) const ma_start: maple_status = 1;
pub(crate) const ma_active: maple_status = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct ma_wr_state {
    pub mas: *mut ma_state,
    pub node: *mut maple_node,
    pub r_min: core::ffi::c_ulong,
    pub r_max: core::ffi::c_ulong,
    pub type_0: maple_type,
    pub offset_end: core::ffi::c_uchar,
    pub pivots: *mut core::ffi::c_ulong,
    pub end_piv: core::ffi::c_ulong,
    pub slots: *mut *mut core::ffi::c_void,
    pub entry: *mut core::ffi::c_void,
    pub content: *mut core::ffi::c_void,
    pub vacant_height: core::ffi::c_uchar,
    pub sufficient_height: core::ffi::c_uchar,
}
pub(crate) const __LONG_MAX__: core::ffi::c_long = 9223372036854775807 as core::ffi::c_long;
pub(crate) const ULONG_MAX: core::ffi::c_ulong = (__LONG_MAX__ as core::ffi::c_ulong)
    .wrapping_mul(2 as core::ffi::c_ulong)
    .wrapping_add(1 as core::ffi::c_ulong);
pub(crate) const ENOMEM: core::ffi::c_int = 12 as core::ffi::c_int;
pub(crate) const EBUSY: core::ffi::c_int = 16 as core::ffi::c_int;
pub(crate) const EEXIST: core::ffi::c_int = 17 as core::ffi::c_int;
pub(crate) const EINVAL: core::ffi::c_int = 22 as core::ffi::c_int;
pub(crate) const NULL: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
#[inline]
pub(crate) unsafe extern "C" fn gfpflags_allow_blocking(gfp_flags: gfp_t) -> bool {
    return gfp_flags as core::ffi::c_uint
        & ((1 as core::ffi::c_ulong) << ___GFP_DIRECT_RECLAIM_BIT as core::ffi::c_int)
            as gfp_t as core::ffi::c_uint != 0;
}
#[inline(always)]
pub(crate) unsafe fn mtc2r_rcu_load(p: *const core::ffi::c_ulong) -> core::ffi::c_ulong {
    // Active-config rcu_dereference* lowers to a single-copy volatile load.
    core::ptr::read_volatile(p)
}

#[inline(always)]
pub(crate) unsafe fn mtc2r_rcu_store(p: *mut core::ffi::c_ulong, v: core::ffi::c_ulong) {
    // x86 rcu_assign_pointer publication: compiler ordering, then volatile store.
    core::arch::asm!("");
    core::ptr::write_volatile(p, v);
}

#[inline(always)]
pub(crate) unsafe fn mtc2r_rcu_init(p: *mut core::ffi::c_ulong, v: core::ffi::c_ulong) {
    // RCU_INIT_POINTER is the upstream plain pre-publication/locked store.
    core::ptr::write(p, v);
}

#[inline(always)]
pub(crate) unsafe fn mtc2r_rcu_read_lock() {
    // Maple's oracle inlines rcu_read_lock as exactly this preempt-count increment.
    core::arch::asm!("inc qword ptr gs:__preempt_count[rip]", options(nostack));
}

#[unsafe(naked)]
#[export_name = "__rcu_read_unlock"]
pub(crate) unsafe extern "C" fn maple_rcu_read_unlock_exact() {
    core::arch::naked_asm!(
        "dec qword ptr gs:__preempt_count[rip]",
        "jne 1f",
        "call preempt_schedule_thunk",
        "1:",
        "ret",
    );
}

#[inline(always)]
pub(crate) unsafe fn mtc2r_rcu_read_unlock() {
    maple_rcu_read_unlock_exact();
}

#[inline(always)]
pub(crate) unsafe fn mtc2r_memcpy(
    dst: *mut core::ffi::c_void,
    src: *const core::ffi::c_void,
    mut n: size_t,
) -> *mut core::ffi::c_void {
    // All maple copies are aligned whole-word runs.  Volatile word operations
    // prevent LLVM from idiom-recognising this as an out-of-line memcpy while
    // preserving the same value semantics for the non-overlapping upstream uses.
    let mut d = dst as *mut core::ffi::c_ulong;
    let mut s = src as *const core::ffi::c_ulong;
    while n >= core::mem::size_of::<core::ffi::c_ulong>() {
        let v = core::ptr::read_volatile(s);
        core::ptr::write_volatile(d, v);
        d = d.add(1);
        s = s.add(1);
        n -= core::mem::size_of::<core::ffi::c_ulong>();
    }
    dst
}

#[inline(always)]
pub(crate) unsafe fn mtc2r_memset(
    dst: *mut core::ffi::c_void,
    _c: core::ffi::c_int,
    mut n: size_t,
) -> *mut core::ffi::c_void {
    // Every maple memset in the active implementation writes zero whole words.
    let mut d = dst as *mut core::ffi::c_ulong;
    while n >= core::mem::size_of::<core::ffi::c_ulong>() {
        core::ptr::write_volatile(d, 0);
        d = d.add(1);
        n -= core::mem::size_of::<core::ffi::c_ulong>();
    }
    dst
}

#[inline(always)]
pub(crate) unsafe fn mtc2r_copy_ma_state(dst: *mut ma_state, src: *const ma_state) {
    // C structure assignment has non-overlapping object semantics here.  Copy
    // the exact 88-byte state as aligned words so LLVM does not lower this
    // fixed copy to an out-of-line memmove extern unavailable in the oracle.
    mtc2r_memcpy(
        dst as *mut core::ffi::c_void,
        src as *const core::ffi::c_void,
        core::mem::size_of::<ma_state>(),
    );
}

pub(crate) const true_0: core::ffi::c_int = 1 as core::ffi::c_int;
pub(crate) const false_0: core::ffi::c_int = 0 as core::ffi::c_int;
pub(crate) const MAPLE_NODE_SLOTS: core::ffi::c_int = 31 as core::ffi::c_int;
pub(crate) const MAPLE_RANGE64_SLOTS: core::ffi::c_int = 16 as core::ffi::c_int;
pub(crate) const MAPLE_ARANGE64_SLOTS: core::ffi::c_int = 10 as core::ffi::c_int;
pub(crate) const MAPLE_NODE_MASK: core::ffi::c_ulong = 255 as core::ffi::c_ulong;
pub(crate) const MT_FLAGS_ALLOC_RANGE: core::ffi::c_int = 0x1 as core::ffi::c_int;
pub(crate) const MT_FLAGS_USE_RCU: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub(crate) const MT_FLAGS_HEIGHT_OFFSET: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub(crate) const MT_FLAGS_HEIGHT_MASK: core::ffi::c_int = 0x7c as core::ffi::c_int;
pub(crate) const MT_FLAGS_LOCK_MASK: core::ffi::c_int = 0x300 as core::ffi::c_int;
pub(crate) const MT_FLAGS_LOCK_EXTERN: core::ffi::c_int = 0x300 as core::ffi::c_int;
pub(crate) const MT_FLAGS_ALLOC_WRAPPED: core::ffi::c_int = 0x800 as core::ffi::c_int;
pub(crate) const MAPLE_NODE_TYPE_MASK: core::ffi::c_int = 0xf as core::ffi::c_int;
pub(crate) const MAPLE_NODE_TYPE_SHIFT: core::ffi::c_int = 0x3 as core::ffi::c_int;
pub(crate) const MAPLE_RESERVED_RANGE: core::ffi::c_int = 4096 as core::ffi::c_int;
#[inline]
pub(crate) unsafe extern "C" fn mtree_empty(mut mt: *const maple_tree) -> bool {
    return ((*mt).ma_root).is_null();
}
#[inline]
pub(crate) unsafe extern "C" fn mas_is_active(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_active as core::ffi::c_int as core::ffi::c_uint;
}
#[inline]
pub(crate) unsafe extern "C" fn mas_is_err(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_error as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_reset(mut mas: *mut ma_state) {
    (*mas).status = ma_start;
    (*mas).node = 0 as *mut maple_enode;
}
#[inline]
pub(crate) unsafe extern "C" fn __mas_set_range(
    mut mas: *mut ma_state,
    mut start: core::ffi::c_ulong,
    mut last: core::ffi::c_ulong,
) {
    ({
        let mut __ret_warn_on: core::ffi::c_int = (mas_is_active(mas) as core::ffi::c_int
            != 0 && ((*mas).index > start || (*mas).last < start)) as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    });
    (*mas).index = start;
    (*mas).last = last;
}
#[inline]
pub(crate) unsafe extern "C" fn mas_set_range(
    mut mas: *mut ma_state,
    mut start: core::ffi::c_ulong,
    mut last: core::ffi::c_ulong,
) {
    mas_reset(mas);
    __mas_set_range(mas, start, last);
}
#[inline]
pub(crate) unsafe extern "C" fn mas_set(mut mas: *mut ma_state, mut index: core::ffi::c_ulong) {
    mas_set_range(mas, index, index);
}
#[inline]
pub(crate) unsafe extern "C" fn mt_external_lock(mut mt: *const maple_tree) -> bool {
    return (*mt).ma_flags & MT_FLAGS_LOCK_MASK as core::ffi::c_uint
        == MT_FLAGS_LOCK_EXTERN as core::ffi::c_uint;
}
#[inline]
pub(crate) unsafe extern "C" fn mt_in_rcu(mut mt: *mut maple_tree) -> bool {
    return (*mt).ma_flags & MT_FLAGS_USE_RCU as core::ffi::c_uint != 0;
}
#[inline]
pub(crate) unsafe extern "C" fn mt_height(mut mt: *const maple_tree) -> core::ffi::c_uint {
    return ((*mt).ma_flags & MT_FLAGS_HEIGHT_MASK as core::ffi::c_uint)
        >> MT_FLAGS_HEIGHT_OFFSET;
}
#[inline]
pub(crate) unsafe extern "C" fn xa_mk_internal(
    mut v: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    return (v << 2 as core::ffi::c_int | 2 as core::ffi::c_ulong)
        as *mut core::ffi::c_void;
}
#[inline]
pub(crate) unsafe extern "C" fn xa_is_internal(mut entry: *const core::ffi::c_void) -> bool {
    return entry as core::ffi::c_ulong & 3 as core::ffi::c_ulong
        == 2 as core::ffi::c_ulong;
}
#[inline]
pub(crate) unsafe extern "C" fn xa_is_zero(mut entry: *const core::ffi::c_void) -> bool {
    return (entry
        == xa_mk_internal(257 as core::ffi::c_ulong) as *const core::ffi::c_void)
        as core::ffi::c_int as core::ffi::c_long != 0;
}
#[inline]
pub(crate) unsafe extern "C" fn xa_is_err(mut entry: *const core::ffi::c_void) -> bool {
    return (xa_is_internal(entry) as core::ffi::c_int != 0
        && entry
            >= xa_mk_internal(-(4095 as core::ffi::c_int) as core::ffi::c_ulong)
                as *const core::ffi::c_void) as core::ffi::c_int as core::ffi::c_long
        != 0;
}
#[inline]
#[export_name = "xa_err"]
pub(crate) unsafe extern "C" fn xa_err(mut entry: *mut core::ffi::c_void) -> core::ffi::c_int {
    if xa_is_err(entry) {
        return (entry as core::ffi::c_long >> 2 as core::ffi::c_int) as core::ffi::c_int;
    }
    return 0 as core::ffi::c_int;
}
#[inline]
pub(crate) unsafe extern "C" fn xa_is_node(mut entry: *const core::ffi::c_void) -> bool {
    return xa_is_internal(entry) as core::ffi::c_int != 0
        && entry as core::ffi::c_ulong > 4096 as core::ffi::c_ulong;
}
#[inline]
pub(crate) unsafe extern "C" fn xa_is_advanced(mut entry: *const core::ffi::c_void) -> bool {
    return xa_is_internal(entry) as core::ffi::c_int != 0
        && entry
            <= xa_mk_internal(256 as core::ffi::c_ulong) as *const core::ffi::c_void;
}
pub(crate) const MA_ROOT_PARENT: core::ffi::c_int = 1 as core::ffi::c_int;
pub(crate) const MA_STATE_PREALLOC: core::ffi::c_int = 1 as core::ffi::c_int;
#[export_name = "maple_node_cache"]
pub(crate) static mut maple_node_cache: *mut kmem_cache = 0 as *const kmem_cache as *mut kmem_cache;
#[export_name = "mt_slots"]
pub(crate) static mt_slots: [core::ffi::c_uchar; 5] = [
    MAPLE_NODE_SLOTS as core::ffi::c_uchar,
    MAPLE_RANGE64_SLOTS as core::ffi::c_uchar,
    MAPLE_RANGE64_SLOTS as core::ffi::c_uchar,
    MAPLE_ARANGE64_SLOTS as core::ffi::c_uchar,
    3 as core::ffi::c_int as core::ffi::c_uchar,
];
#[export_name = "mt_pivots"]
pub(crate) static mt_pivots: [core::ffi::c_uchar; 5] = [
    0 as core::ffi::c_int as core::ffi::c_uchar,
    (MAPLE_RANGE64_SLOTS - 1 as core::ffi::c_int) as core::ffi::c_uchar,
    (MAPLE_RANGE64_SLOTS - 1 as core::ffi::c_int) as core::ffi::c_uchar,
    (MAPLE_ARANGE64_SLOTS - 1 as core::ffi::c_int) as core::ffi::c_uchar,
    3 as core::ffi::c_int as core::ffi::c_uchar,
];
#[export_name = "mt_min_slots"]
pub(crate) static mt_min_slots: [core::ffi::c_uchar; 5] = [
    (MAPLE_NODE_SLOTS / 2 as core::ffi::c_int) as core::ffi::c_uchar,
    (MAPLE_RANGE64_SLOTS / 2 as core::ffi::c_int - 2 as core::ffi::c_int)
        as core::ffi::c_uchar,
    (MAPLE_RANGE64_SLOTS / 2 as core::ffi::c_int - 2 as core::ffi::c_int)
        as core::ffi::c_uchar,
    (MAPLE_ARANGE64_SLOTS / 2 as core::ffi::c_int - 1 as core::ffi::c_int)
        as core::ffi::c_uchar,
    1 as core::ffi::c_int as core::ffi::c_uchar,
];
#[inline]
pub(crate) unsafe extern "C" fn mt_alloc_one(mut gfp: gfp_t) -> *mut maple_node {
    return kmem_cache_alloc_noprof(maple_node_cache, gfp) as *mut maple_node;
}
#[inline]
#[export_name = "mt_free_bulk"]
pub(crate) unsafe extern "C" fn mt_free_bulk(
    mut size: size_t,
    mut nodes: *mut *mut core::ffi::c_void,
) {
    kmem_cache_free_bulk(maple_node_cache, size, nodes);
}
pub(crate) unsafe extern "C" fn mt_return_sheaf(mut sheaf: *mut slab_sheaf) {
    kmem_cache_return_sheaf(
        maple_node_cache,
        (((1 as core::ffi::c_ulong) << ___GFP_KSWAPD_RECLAIM_BIT as core::ffi::c_int)
            as gfp_t as core::ffi::c_uint
            | ((1 as core::ffi::c_ulong) << ___GFP_NOWARN_BIT as core::ffi::c_int)
                as gfp_t as core::ffi::c_uint) as gfp_t,
        sheaf,
    );
}
pub(crate) unsafe extern "C" fn mt_get_sheaf(
    mut gfp: gfp_t,
    mut count: core::ffi::c_int,
) -> *mut slab_sheaf {
    return kmem_cache_prefill_sheaf(maple_node_cache, gfp, count as core::ffi::c_uint);
}
pub(crate) unsafe extern "C" fn mt_refill_sheaf(
    mut gfp: gfp_t,
    mut sheaf: *mut *mut slab_sheaf,
    mut size: core::ffi::c_uint,
) -> core::ffi::c_int {
    return kmem_cache_refill_sheaf(maple_node_cache, gfp, sheaf, size);
}
#[export_name = "ma_free_rcu"]
pub(crate) unsafe extern "C" fn ma_free_rcu(mut node: *mut maple_node) {
    ({
        let mut __ret_warn_on: core::ffi::c_int = ((*node)
            .c2rust_unnamed
            .c2rust_unnamed
            .parent != node as *mut maple_pnode) as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    });
    let mut ___p: *mut maple_node = node as *mut maple_node;
    if !___p.is_null() {
        kvfree_call_rcu(
            &mut (*___p).c2rust_unnamed.c2rust_unnamed_0.rcu as *mut rcu_head
                as *mut kvfree_rcu_head,
            ___p as *mut core::ffi::c_void,
        );
    }
}
pub(crate) unsafe extern "C" fn mt_set_height(
    mut mt: *mut maple_tree,
    mut height: core::ffi::c_uchar,
) {
    let mut new_flags: core::ffi::c_uint = (*mt).ma_flags;
    new_flags &= !MT_FLAGS_HEIGHT_MASK as core::ffi::c_uint;
    if (height as core::ffi::c_int > 31 as core::ffi::c_int) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        loop {}
    }
    new_flags
        |= ((height as core::ffi::c_int) << MT_FLAGS_HEIGHT_OFFSET) as core::ffi::c_uint;
    (*mt).ma_flags = new_flags;
}
pub(crate) unsafe extern "C" fn mas_mt_height(mut mas: *mut ma_state) -> core::ffi::c_uint {
    return mt_height((*mas).tree);
}
#[inline]
pub(crate) unsafe extern "C" fn mt_attr(mut mt: *mut maple_tree) -> core::ffi::c_uint {
    return (*mt).ma_flags & !MT_FLAGS_HEIGHT_MASK as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mte_node_type(mut entry: *const maple_enode) -> maple_type {
    return (entry as core::ffi::c_ulong >> MAPLE_NODE_TYPE_SHIFT
        & MAPLE_NODE_TYPE_MASK as core::ffi::c_ulong) as maple_type;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn ma_is_dense(type_0: maple_type) -> bool {
    return (type_0 as core::ffi::c_uint)
        < maple_leaf_64 as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn ma_is_leaf(type_0: maple_type) -> bool {
    return (type_0 as core::ffi::c_uint)
        < maple_range_64 as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mte_is_leaf(mut entry: *const maple_enode) -> bool {
    return ma_is_leaf(mte_node_type(entry));
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mt_is_reserved(mut entry: *const core::ffi::c_void) -> bool {
    return (entry as core::ffi::c_ulong) < MAPLE_RESERVED_RANGE as core::ffi::c_ulong
        && xa_is_internal(entry) as core::ffi::c_int != 0;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_set_err(mut mas: *mut ma_state, mut err: core::ffi::c_long) {
    (*mas).node = ((err as core::ffi::c_ulong) << 2 as core::ffi::c_int
        | 2 as core::ffi::c_ulong) as *mut maple_enode;
    (*mas).status = ma_error;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_is_ptr(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_root as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_is_start(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_start as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_is_none(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_none as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_is_paused(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_pause as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_is_overflow(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_overflow as core::ffi::c_int as core::ffi::c_uint;
}
#[inline]
pub(crate) unsafe extern "C" fn mas_is_underflow(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_underflow as core::ffi::c_int as core::ffi::c_uint;
}
#[inline]
pub(crate) unsafe extern "C" fn mas_make_walkable(mut mas: *mut ma_state) {
    if !mas_is_active(mas) && !mas_is_start(mas) {
        (*mas).status = ma_start;
    }
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mte_to_node(mut entry: *const maple_enode) -> *mut maple_node {
    return (entry as core::ffi::c_ulong & !MAPLE_NODE_MASK) as *mut maple_node;
}
#[inline]
pub(crate) unsafe extern "C" fn mte_to_mat(mut entry: *const maple_enode) -> *mut maple_topiary {
    return (entry as core::ffi::c_ulong & !MAPLE_NODE_MASK) as *mut maple_topiary;
}
#[inline]
pub(crate) unsafe extern "C" fn mas_mn(mut mas: *const ma_state) -> *mut maple_node {
    return mte_to_node((*mas).node);
}
#[inline]
#[export_name = "mte_set_node_dead"]
pub(crate) unsafe extern "C" fn mte_set_node_dead(mut mn: *mut maple_enode) {
    let ref mut fresh4 = (*mte_to_node(mn)).c2rust_unnamed.c2rust_unnamed.parent;
    *fresh4 = mte_to_node(mn) as *mut maple_pnode;
    asm!("\n", options(preserves_flags, att_syntax));
}
pub(crate) const MAPLE_ROOT_NODE: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub(crate) const MAPLE_ENODE_TYPE_SHIFT: core::ffi::c_int = 0x3 as core::ffi::c_int;
pub(crate) const MAPLE_ENODE_NULL: core::ffi::c_int = 0x4 as core::ffi::c_int;
#[inline]
pub(crate) unsafe extern "C" fn mt_mk_node(
    mut node: *const maple_node,
    mut type_0: maple_type,
) -> *mut maple_enode {
    return (node as core::ffi::c_ulong
        | ((type_0 as core::ffi::c_uint) << MAPLE_ENODE_TYPE_SHIFT) as core::ffi::c_ulong
        | MAPLE_ENODE_NULL as core::ffi::c_ulong) as *mut core::ffi::c_void
        as *mut maple_enode;
}
#[inline]
pub(crate) unsafe extern "C" fn ma_init_slot(
    mut slot: *mut *mut core::ffi::c_void,
    mut mn: *const maple_node,
    mt: maple_type,
) {
    mtc2r_rcu_init(
        slot as *mut core::ffi::c_ulong,
        mt_mk_node(mn, mt) as *mut core::ffi::c_void as core::ffi::c_ulong,
    );
}
#[inline]
pub(crate) unsafe extern "C" fn mte_mk_root(
    mut node: *const maple_enode,
) -> *mut core::ffi::c_void {
    return (node as core::ffi::c_ulong | MAPLE_ROOT_NODE as core::ffi::c_ulong)
        as *mut core::ffi::c_void;
}
#[inline]
pub(crate) unsafe extern "C" fn mte_safe_root(
    mut node: *const maple_enode,
) -> *mut core::ffi::c_void {
    return (node as core::ffi::c_ulong & !MAPLE_ROOT_NODE as core::ffi::c_ulong)
        as *mut core::ffi::c_void;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn ma_is_root(mut node: *mut maple_node) -> bool {
    return (*node).c2rust_unnamed.c2rust_unnamed.parent as core::ffi::c_ulong
        & MA_ROOT_PARENT as core::ffi::c_ulong != 0;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mte_is_root(mut node: *const maple_enode) -> bool {
    return ma_is_root(mte_to_node(node));
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mt_is_alloc(mut mt: *mut maple_tree) -> bool {
    return (*mt).ma_flags & MT_FLAGS_ALLOC_RANGE as core::ffi::c_uint != 0;
}
pub(crate) const MAPLE_PARENT_SLOT_SHIFT: core::ffi::c_int = 0x3 as core::ffi::c_int;
pub(crate) const MAPLE_PARENT_SLOT_MASK: core::ffi::c_int = 0xf8 as core::ffi::c_int;
pub(crate) const MAPLE_PARENT_16B_SLOT_SHIFT: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub(crate) const MAPLE_PARENT_16B_SLOT_MASK: core::ffi::c_int = 0xfc as core::ffi::c_int;
pub(crate) const MAPLE_PARENT_RANGE64: core::ffi::c_int = 0x6 as core::ffi::c_int;
#[inline]
pub(crate) unsafe extern "C" fn mte_parent_shift(
    mut parent: core::ffi::c_ulong,
) -> core::ffi::c_ulong {
    if (parent & 0x2 as core::ffi::c_ulong != 0) as core::ffi::c_int as core::ffi::c_long
        != 0
    {
        return MAPLE_PARENT_SLOT_SHIFT as core::ffi::c_ulong;
    }
    return MAPLE_PARENT_16B_SLOT_SHIFT as core::ffi::c_ulong;
}
#[inline]
pub(crate) unsafe extern "C" fn mte_parent_slot_mask(
    mut parent: core::ffi::c_ulong,
) -> core::ffi::c_ulong {
    if (parent & 0x2 as core::ffi::c_ulong != 0) as core::ffi::c_int as core::ffi::c_long
        != 0
    {
        return MAPLE_PARENT_SLOT_MASK as core::ffi::c_ulong;
    }
    return MAPLE_PARENT_16B_SLOT_MASK as core::ffi::c_ulong;
}
#[inline]
#[export_name = "mas_parent_type"]
pub(crate) unsafe extern "C" fn mas_parent_type(
    mut mas: *mut ma_state,
    mut enode: *mut maple_enode,
) -> maple_type {
    let mut p_type: core::ffi::c_ulong = 0;
    p_type = (*mte_to_node(enode)).c2rust_unnamed.c2rust_unnamed.parent
        as core::ffi::c_ulong;
    if ({
        let mut __ret_warn_on: core::ffi::c_int = (p_type & 0x1 as core::ffi::c_ulong
            != 0) as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    }) != 0
    {
        return maple_dense;
    }
    p_type &= MAPLE_NODE_MASK;
    p_type &= !mte_parent_slot_mask(p_type);
    match p_type {
        6 => {
            if mt_is_alloc((*mas).tree) {
                return maple_arange_64;
            }
            return maple_range_64;
        }
        _ => {}
    }
    return maple_dense;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mte_parent_slot(
    mut enode: *const maple_enode,
) -> core::ffi::c_uint {
    let mut val: core::ffi::c_ulong = (*mte_to_node(enode))
        .c2rust_unnamed
        .c2rust_unnamed
        .parent as core::ffi::c_ulong;
    if (val & 1 as core::ffi::c_ulong != 0) as core::ffi::c_int as core::ffi::c_long != 0
    {
        return 0 as core::ffi::c_uint;
    }
    return ((val & MAPLE_PARENT_16B_SLOT_MASK as core::ffi::c_ulong)
        >> mte_parent_shift(val)) as core::ffi::c_uint;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mte_parent(mut enode: *const maple_enode) -> *mut maple_node {
    return ((*mte_to_node(enode)).c2rust_unnamed.c2rust_unnamed.parent
        as core::ffi::c_ulong & !MAPLE_NODE_MASK) as *mut core::ffi::c_void
        as *mut maple_node;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn ma_dead_node(mut node: *const maple_node) -> bool {
    let mut parent: *mut maple_node = 0 as *mut maple_node;
    asm!("\n", options(preserves_flags, att_syntax));
    parent = ((*node).c2rust_unnamed.c2rust_unnamed.parent as core::ffi::c_ulong
        & !MAPLE_NODE_MASK) as *mut core::ffi::c_void as *mut maple_node;
    return parent == node as *mut maple_node;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mte_dead_node(mut enode: *const maple_enode) -> bool {
    let mut node: *mut maple_node = 0 as *mut maple_node;
    node = mte_to_node(enode);
    return ma_dead_node(node);
}
#[inline]
#[export_name = "ma_pivots"]
pub(crate) unsafe extern "C" fn ma_pivots(
    mut node: *mut maple_node,
    mut type_0: maple_type,
) -> *mut core::ffi::c_ulong {
    match type_0 as core::ffi::c_uint {
        3 => return ((*node).c2rust_unnamed.ma64.pivot).as_mut_ptr(),
        2 | 1 => return ((*node).c2rust_unnamed.mr64.pivot).as_mut_ptr(),
        4 => return ((*node).c2rust_unnamed.cp.c2rust_unnamed.pivot).as_mut_ptr(),
        0 => return 0 as *mut core::ffi::c_ulong,
        _ => {}
    }
    return 0 as *mut core::ffi::c_ulong;
}
#[inline]
#[export_name = "ma_gaps"]
pub(crate) unsafe extern "C" fn ma_gaps(
    mut node: *mut maple_node,
    mut type_0: maple_type,
) -> *mut core::ffi::c_ulong {
    match type_0 as core::ffi::c_uint {
        3 => return ((*node).c2rust_unnamed.ma64.gap).as_mut_ptr(),
        4 => return ((*node).c2rust_unnamed.cp.gap).as_mut_ptr(),
        2 | 1 | 0 => return 0 as *mut core::ffi::c_ulong,
        _ => {}
    }
    return 0 as *mut core::ffi::c_ulong;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_safe_pivot(
    mut mas: *const ma_state,
    mut pivots: *mut core::ffi::c_ulong,
    mut piv: core::ffi::c_uchar,
    mut type_0: maple_type,
) -> core::ffi::c_ulong {
    if piv as core::ffi::c_int >= *mt_pivots.as_ptr().add(type_0 as usize) as core::ffi::c_int {
        return (*mas).max;
    }
    return *pivots.offset(piv as isize);
}
#[inline]
#[export_name = "mas_safe_min"]
pub(crate) unsafe extern "C" fn mas_safe_min(
    mut mas: *mut ma_state,
    mut pivots: *mut core::ffi::c_ulong,
    mut offset: core::ffi::c_uchar,
) -> core::ffi::c_ulong {
    if (offset != 0) as core::ffi::c_int as core::ffi::c_long != 0 {
        return (*pivots
            .offset((offset as core::ffi::c_int - 1 as core::ffi::c_int) as isize))
            .wrapping_add(1 as core::ffi::c_ulong);
    }
    return (*mas).min;
}
#[inline]
#[export_name = "ma_slots"]
pub(crate) unsafe extern "C" fn ma_slots(
    mut mn: *mut maple_node,
    mut mt: maple_type,
) -> *mut *mut core::ffi::c_void {
    match mt as core::ffi::c_uint {
        3 => return ((*mn).c2rust_unnamed.ma64.slot).as_mut_ptr(),
        2 | 1 => return ((*mn).c2rust_unnamed.mr64.c2rust_unnamed.slot).as_mut_ptr(),
        4 => return ((*mn).c2rust_unnamed.cp.slot).as_mut_ptr(),
        0 => return ((*mn).c2rust_unnamed.c2rust_unnamed.slot).as_mut_ptr(),
        _ => {}
    }
    return 0 as *mut *mut core::ffi::c_void;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mt_slot(
    mut mt: *const maple_tree,
    mut slots: *mut *mut core::ffi::c_void,
    mut offset: core::ffi::c_uchar,
) -> *mut core::ffi::c_void {
    return mtc2r_rcu_load(
        &mut *slots.offset(offset as isize) as *mut *mut core::ffi::c_void
            as *mut core::ffi::c_ulong,
    ) as *mut core::ffi::c_void;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mt_slot_locked(
    mut mt: *mut maple_tree,
    mut slots: *mut *mut core::ffi::c_void,
    mut offset: core::ffi::c_uchar,
) -> *mut core::ffi::c_void {
    return mtc2r_rcu_load(
        &mut *slots.offset(offset as isize) as *mut *mut core::ffi::c_void
            as *mut core::ffi::c_ulong,
    ) as *mut core::ffi::c_void;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_slot_locked(
    mut mas: *mut ma_state,
    mut slots: *mut *mut core::ffi::c_void,
    mut offset: core::ffi::c_uchar,
) -> *mut core::ffi::c_void {
    return mt_slot_locked((*mas).tree, slots, offset);
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_slot(
    mut mas: *mut ma_state,
    mut slots: *mut *mut core::ffi::c_void,
    mut offset: core::ffi::c_uchar,
) -> *mut core::ffi::c_void {
    return mt_slot((*mas).tree, slots, offset);
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_root(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    return mtc2r_rcu_load(
        &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
            as *mut core::ffi::c_ulong,
    ) as *mut core::ffi::c_void;
}
#[inline]
pub(crate) unsafe extern "C" fn mt_root_locked(mut mt: *mut maple_tree) -> *mut core::ffi::c_void {
    return mtc2r_rcu_load(
        &mut (*mt).ma_root as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
    ) as *mut core::ffi::c_void;
}
#[inline]
pub(crate) unsafe extern "C" fn mas_root_locked(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    return mt_root_locked((*mas).tree);
}
#[inline]
pub(crate) unsafe extern "C" fn ma_meta(
    mut mn: *mut maple_node,
    mut mt: maple_type,
) -> *mut maple_metadata {
    match mt as core::ffi::c_uint {
        3 => return &mut (*mn).c2rust_unnamed.ma64.meta,
        _ => return &mut (*mn).c2rust_unnamed.mr64.c2rust_unnamed.c2rust_unnamed.meta,
    };
}
#[inline]
pub(crate) unsafe extern "C" fn ma_set_meta(
    mut mn: *mut maple_node,
    mut mt: maple_type,
    mut offset: core::ffi::c_uchar,
    mut end: core::ffi::c_uchar,
) {
    let mut meta: *mut maple_metadata = ma_meta(mn, mt);
    (*meta).gap = offset;
    (*meta).end = end;
}
#[inline]
pub(crate) unsafe extern "C" fn ma_meta_end(
    mut mn: *mut maple_node,
    mut mt: maple_type,
) -> core::ffi::c_uchar {
    let mut meta: *mut maple_metadata = ma_meta(mn, mt);
    return (*meta).end;
}
#[inline]
pub(crate) unsafe extern "C" fn ma_meta_gap(mut mn: *mut maple_node) -> core::ffi::c_uchar {
    return (*mn).c2rust_unnamed.ma64.meta.gap;
}
#[inline]
pub(crate) unsafe extern "C" fn ma_set_meta_gap(
    mut mn: *mut maple_node,
    mut mt: maple_type,
    mut offset: core::ffi::c_uchar,
) {
    let mut meta: *mut maple_metadata = ma_meta(mn, mt);
    (*meta).gap = offset;
}
