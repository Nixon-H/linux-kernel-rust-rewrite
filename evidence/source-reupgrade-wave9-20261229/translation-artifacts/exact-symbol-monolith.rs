#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unused_assignments,
    unused_mut
)]
#![allow(unsafe_op_in_unsafe_fn, static_mut_refs, missing_docs, clippy::all, rustdoc::missing_crate_level_docs, rustdoc::unescaped_backticks, unused, unused_parens)]
use core::arch::asm;
#[repr(C)]
pub struct kmem_cache { _private: [u8; 0] }
#[repr(C)]
pub struct kvfree_rcu_head { _private: [u8; 0] }
#[repr(C)]
pub struct slab_sheaf { _private: [u8; 0] }
#[repr(C)]
pub struct maple_pnode { _private: [u8; 0] }
#[repr(C)]
pub struct maple_enode { _private: [u8; 0] }
extern "C" {
    fn call_rcu(
        head: *mut rcu_head,
        func: Option<unsafe extern "C" fn(*mut rcu_head) -> ()>,
    );
    fn kvfree_call_rcu(head: *mut kvfree_rcu_head, ptr: *mut core::ffi::c_void);
    fn kmem_cache_alloc_noprof(
        cachep: *mut kmem_cache,
        flags: gfp_t,
    ) -> *mut core::ffi::c_void;
    fn kfree(objp: *const core::ffi::c_void);
    fn __kmem_cache_create_args(
        name: *const core::ffi::c_char,
        object_size: core::ffi::c_uint,
        args: *mut kmem_cache_args,
        flags: slab_flags_t,
    ) -> *mut kmem_cache;
    fn kmem_cache_free_bulk(
        s: *mut kmem_cache,
        size: size_t,
        p: *mut *mut core::ffi::c_void,
    );
    fn kmem_cache_prefill_sheaf(
        s: *mut kmem_cache,
        gfp: gfp_t,
        size: core::ffi::c_uint,
    ) -> *mut slab_sheaf;
    fn kmem_cache_refill_sheaf(
        s: *mut kmem_cache,
        gfp: gfp_t,
        sheafp: *mut *mut slab_sheaf,
        size: core::ffi::c_uint,
    ) -> core::ffi::c_int;
    fn kmem_cache_return_sheaf(s: *mut kmem_cache, gfp: gfp_t, sheaf: *mut slab_sheaf);
    fn kmem_cache_alloc_from_sheaf_noprof(
        cachep: *mut kmem_cache,
        gfp: gfp_t,
        sheaf: *mut slab_sheaf,
    ) -> *mut core::ffi::c_void;
    fn kmem_cache_sheaf_size(sheaf: *mut slab_sheaf) -> core::ffi::c_uint;
    fn _raw_spin_lock(lock: *mut raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut raw_spinlock_t);
}
pub type size_t = usize;
pub type gfp_t = core::ffi::c_uint;
pub const __GFP_HIGH: gfp_t = 3;
pub const __GFP_HIGHMEM: gfp_t = 2;
pub const GFP_ATOMIC: gfp_t = 1;
pub const GFP_KERNEL: gfp_t = 0;
pub type C2RustUnnamed = core::ffi::c_uint;
pub const ___GFP_LAST_BIT: C2RustUnnamed = 24;
pub const ___GFP_ZEROTAGS_BIT: C2RustUnnamed = 23;
pub const ___GFP_ACCOUNT_BIT: C2RustUnnamed = 22;
pub const ___GFP_THISNODE_BIT: C2RustUnnamed = 21;
pub const ___GFP_HARDWALL_BIT: C2RustUnnamed = 20;
pub const ___GFP_NOMEMALLOC_BIT: C2RustUnnamed = 19;
pub const ___GFP_COMP_BIT: C2RustUnnamed = 18;
pub const ___GFP_MEMALLOC_BIT: C2RustUnnamed = 17;
pub const ___GFP_NORETRY_BIT: C2RustUnnamed = 16;
pub const ___GFP_NOFAIL_BIT: C2RustUnnamed = 15;
pub const ___GFP_RETRY_MAYFAIL_BIT: C2RustUnnamed = 14;
pub const ___GFP_NOWARN_BIT: C2RustUnnamed = 13;
pub const ___GFP_WRITE_BIT: C2RustUnnamed = 12;
pub const ___GFP_KSWAPD_RECLAIM_BIT: C2RustUnnamed = 11;
pub const ___GFP_DIRECT_RECLAIM_BIT: C2RustUnnamed = 10;
pub const ___GFP_UNUSED_BIT: C2RustUnnamed = 9;
pub const ___GFP_ZERO_BIT: C2RustUnnamed = 8;
pub const ___GFP_FS_BIT: C2RustUnnamed = 7;
pub const ___GFP_IO_BIT: C2RustUnnamed = 6;
pub const ___GFP_HIGH_BIT: C2RustUnnamed = 5;
pub const ___GFP_RECLAIMABLE_BIT: C2RustUnnamed = 4;
pub const ___GFP_MOVABLE_BIT: C2RustUnnamed = 3;
pub const ___GFP_DMA32_BIT: C2RustUnnamed = 2;
pub const ___GFP_HIGHMEM_BIT: C2RustUnnamed = 1;
pub const ___GFP_DMA_BIT: C2RustUnnamed = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct rcu_head {
    pub next: *mut rcu_head,
    pub func: Option<unsafe extern "C" fn(*mut rcu_head) -> ()>,
}
pub type slab_flags_t = core::ffi::c_uint;
pub type _slab_flag_bits = core::ffi::c_uint;
pub const _SLAB_FLAGS_LAST_BIT: _slab_flag_bits = 17;
pub const _SLAB_NO_SHEAVES: _slab_flag_bits = 16;
pub const _SLAB_CMPXCHG_DOUBLE: _slab_flag_bits = 15;
pub const _SLAB_OBJECT_POISON: _slab_flag_bits = 14;
pub const _SLAB_RECLAIM_ACCOUNT: _slab_flag_bits = 13;
pub const _SLAB_NO_MERGE: _slab_flag_bits = 12;
pub const _SLAB_NOLEAKTRACE: _slab_flag_bits = 11;
pub const _SLAB_TRACE: _slab_flag_bits = 10;
pub const _SLAB_TYPESAFE_BY_RCU: _slab_flag_bits = 9;
pub const _SLAB_PANIC: _slab_flag_bits = 8;
pub const _SLAB_STORE_USER: _slab_flag_bits = 7;
pub const _SLAB_CACHE_DMA32: _slab_flag_bits = 6;
pub const _SLAB_CACHE_DMA: _slab_flag_bits = 5;
pub const _SLAB_HWCACHE_ALIGN: _slab_flag_bits = 4;
pub const _SLAB_KMALLOC: _slab_flag_bits = 3;
pub const _SLAB_POISON: _slab_flag_bits = 2;
pub const _SLAB_RED_ZONE: _slab_flag_bits = 1;
pub const _SLAB_CONSISTENCY_CHECKS: _slab_flag_bits = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct kmem_cache_args {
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
pub struct raw_spinlock {
    pub raw_lock: core::ffi::c_uint,
}
pub type raw_spinlock_t = raw_spinlock;
pub type spinlock_t = raw_spinlock_t;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct maple_metadata {
    pub end: core::ffi::c_uchar,
    pub gap: core::ffi::c_uchar,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct maple_range_64 {
    pub parent: *mut maple_pnode,
    pub pivot: [core::ffi::c_ulong; 15],
    pub c2rust_unnamed: C2RustUnnamed_0,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_0 {
    pub slot: [*mut core::ffi::c_void; 16],
    pub c2rust_unnamed: C2RustUnnamed_1,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_1 {
    pub pad: [*mut core::ffi::c_void; 15],
    pub meta: maple_metadata,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct maple_arange_64 {
    pub parent: *mut maple_pnode,
    pub pivot: [core::ffi::c_ulong; 9],
    pub slot: [*mut core::ffi::c_void; 10],
    pub gap: [core::ffi::c_ulong; 10],
    pub meta: maple_metadata,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct maple_topiary {
    pub parent: *mut maple_pnode,
    pub next: *mut maple_enode,
}
pub type maple_type = core::ffi::c_uint;
pub const maple_copy: maple_type = 4;
pub const maple_arange_64: maple_type = 3;
pub const maple_range_64: maple_type = 2;
pub const maple_leaf_64: maple_type = 1;
pub const maple_dense: maple_type = 0;
pub type store_type = core::ffi::c_uint;
pub const wr_slot_store: store_type = 9;
pub const wr_node_store: store_type = 8;
pub const wr_append: store_type = 7;
pub const wr_rebalance: store_type = 6;
pub const wr_split_store: store_type = 5;
pub const wr_spanning_store: store_type = 4;
pub const wr_exact_fit: store_type = 3;
pub const wr_store_root: store_type = 2;
pub const wr_new_root: store_type = 1;
pub const wr_invalid: store_type = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct maple_copy {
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
pub union C2RustUnnamed_2 {
    pub pivot: [core::ffi::c_ulong; 3],
    pub c2rust_unnamed: C2RustUnnamed_3,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_3 {
    pub _pad: [*mut core::ffi::c_void; 2],
    pub max: core::ffi::c_ulong,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_4 {
    pub node: *mut maple_node,
    pub max: core::ffi::c_ulong,
    pub start: core::ffi::c_uchar,
    pub end: core::ffi::c_uchar,
    pub mt: maple_type,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct maple_node {
    pub c2rust_unnamed: C2RustUnnamed_5,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_5 {
    pub c2rust_unnamed: C2RustUnnamed_7,
    pub c2rust_unnamed_0: C2RustUnnamed_6,
    pub mr64: maple_range_64,
    pub ma64: maple_arange_64,
    pub cp: maple_copy,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_6 {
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
pub struct C2RustUnnamed_7 {
    pub parent: *mut maple_pnode,
    pub slot: [*mut core::ffi::c_void; 31],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_8 {
    pub node: *mut maple_node,
    pub max: core::ffi::c_ulong,
    pub mt: maple_type,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct maple_tree {
    pub c2rust_unnamed: C2RustUnnamed_9,
    pub ma_flags: core::ffi::c_uint,
    pub ma_root: *mut core::ffi::c_void,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_9 {
    pub ma_lock: spinlock_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct ma_topiary {
    pub head: *mut maple_enode,
    pub tail: *mut maple_enode,
    pub mtree: *mut maple_tree,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct ma_state {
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
pub type maple_status = core::ffi::c_uint;
pub const ma_error: maple_status = 7;
pub const ma_underflow: maple_status = 6;
pub const ma_overflow: maple_status = 5;
pub const ma_pause: maple_status = 4;
pub const ma_none: maple_status = 3;
pub const ma_root: maple_status = 2;
pub const ma_start: maple_status = 1;
pub const ma_active: maple_status = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct ma_wr_state {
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
pub const ULONG_MAX: core::ffi::c_ulong = (__LONG_MAX__ as core::ffi::c_ulong)
    .wrapping_mul(2 as core::ffi::c_ulong)
    .wrapping_add(1 as core::ffi::c_ulong);
pub const ENOMEM: core::ffi::c_int = 12 as core::ffi::c_int;
pub const EBUSY: core::ffi::c_int = 16 as core::ffi::c_int;
pub const EEXIST: core::ffi::c_int = 17 as core::ffi::c_int;
pub const EINVAL: core::ffi::c_int = 22 as core::ffi::c_int;
pub const NULL: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
#[inline]
unsafe extern "C" fn gfpflags_allow_blocking(gfp_flags: gfp_t) -> bool {
    return gfp_flags as core::ffi::c_uint
        & ((1 as core::ffi::c_ulong) << ___GFP_DIRECT_RECLAIM_BIT as core::ffi::c_int)
            as gfp_t as core::ffi::c_uint != 0;
}
#[inline(always)]
unsafe fn mtc2r_rcu_load(p: *const core::ffi::c_ulong) -> core::ffi::c_ulong {
    // Active-config rcu_dereference* lowers to a single-copy volatile load.
    core::ptr::read_volatile(p)
}

#[inline(always)]
unsafe fn mtc2r_rcu_store(p: *mut core::ffi::c_ulong, v: core::ffi::c_ulong) {
    // x86 rcu_assign_pointer publication: compiler ordering, then volatile store.
    core::arch::asm!("");
    core::ptr::write_volatile(p, v);
}

#[inline(always)]
unsafe fn mtc2r_rcu_init(p: *mut core::ffi::c_ulong, v: core::ffi::c_ulong) {
    // RCU_INIT_POINTER is the upstream plain pre-publication/locked store.
    core::ptr::write(p, v);
}

#[inline(always)]
unsafe fn mtc2r_rcu_read_lock() {
    // Maple's oracle inlines rcu_read_lock as exactly this preempt-count increment.
    core::arch::asm!("inc qword ptr gs:__preempt_count[rip]", options(nostack));
}

#[unsafe(naked)]
#[export_name = "__rcu_read_unlock"]
unsafe extern "C" fn maple_rcu_read_unlock_exact() {
    core::arch::naked_asm!(
        "dec qword ptr gs:__preempt_count[rip]",
        "jne 1f",
        "call preempt_schedule_thunk",
        "1:",
        "ret",
    );
}

#[inline(always)]
unsafe fn mtc2r_rcu_read_unlock() {
    maple_rcu_read_unlock_exact();
}

#[inline(always)]
unsafe fn mtc2r_memcpy(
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
unsafe fn mtc2r_memset(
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

pub const true_0: core::ffi::c_int = 1 as core::ffi::c_int;
pub const false_0: core::ffi::c_int = 0 as core::ffi::c_int;
pub const MAPLE_NODE_SLOTS: core::ffi::c_int = 31 as core::ffi::c_int;
pub const MAPLE_RANGE64_SLOTS: core::ffi::c_int = 16 as core::ffi::c_int;
pub const MAPLE_ARANGE64_SLOTS: core::ffi::c_int = 10 as core::ffi::c_int;
pub const MAPLE_NODE_MASK: core::ffi::c_ulong = 255 as core::ffi::c_ulong;
pub const MT_FLAGS_ALLOC_RANGE: core::ffi::c_int = 0x1 as core::ffi::c_int;
pub const MT_FLAGS_USE_RCU: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub const MT_FLAGS_HEIGHT_OFFSET: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub const MT_FLAGS_HEIGHT_MASK: core::ffi::c_int = 0x7c as core::ffi::c_int;
pub const MT_FLAGS_LOCK_MASK: core::ffi::c_int = 0x300 as core::ffi::c_int;
pub const MT_FLAGS_LOCK_EXTERN: core::ffi::c_int = 0x300 as core::ffi::c_int;
pub const MT_FLAGS_ALLOC_WRAPPED: core::ffi::c_int = 0x800 as core::ffi::c_int;
pub const MAPLE_NODE_TYPE_MASK: core::ffi::c_int = 0xf as core::ffi::c_int;
pub const MAPLE_NODE_TYPE_SHIFT: core::ffi::c_int = 0x3 as core::ffi::c_int;
pub const MAPLE_RESERVED_RANGE: core::ffi::c_int = 4096 as core::ffi::c_int;
#[inline]
unsafe extern "C" fn mtree_empty(mut mt: *const maple_tree) -> bool {
    return ((*mt).ma_root).is_null();
}
#[inline]
unsafe extern "C" fn mas_is_active(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_active as core::ffi::c_int as core::ffi::c_uint;
}
#[inline]
unsafe extern "C" fn mas_is_err(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_error as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn mas_reset(mut mas: *mut ma_state) {
    (*mas).status = ma_start;
    (*mas).node = 0 as *mut maple_enode;
}
#[inline]
unsafe extern "C" fn __mas_set_range(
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
unsafe extern "C" fn mas_set_range(
    mut mas: *mut ma_state,
    mut start: core::ffi::c_ulong,
    mut last: core::ffi::c_ulong,
) {
    mas_reset(mas);
    __mas_set_range(mas, start, last);
}
#[inline]
unsafe extern "C" fn mas_set(mut mas: *mut ma_state, mut index: core::ffi::c_ulong) {
    mas_set_range(mas, index, index);
}
#[inline]
unsafe extern "C" fn mt_external_lock(mut mt: *const maple_tree) -> bool {
    return (*mt).ma_flags & MT_FLAGS_LOCK_MASK as core::ffi::c_uint
        == MT_FLAGS_LOCK_EXTERN as core::ffi::c_uint;
}
#[inline]
unsafe extern "C" fn mt_in_rcu(mut mt: *mut maple_tree) -> bool {
    return (*mt).ma_flags & MT_FLAGS_USE_RCU as core::ffi::c_uint != 0;
}
#[inline]
unsafe extern "C" fn mt_height(mut mt: *const maple_tree) -> core::ffi::c_uint {
    return ((*mt).ma_flags & MT_FLAGS_HEIGHT_MASK as core::ffi::c_uint)
        >> MT_FLAGS_HEIGHT_OFFSET;
}
#[inline]
unsafe extern "C" fn xa_mk_internal(
    mut v: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    return (v << 2 as core::ffi::c_int | 2 as core::ffi::c_ulong)
        as *mut core::ffi::c_void;
}
#[inline]
unsafe extern "C" fn xa_is_internal(mut entry: *const core::ffi::c_void) -> bool {
    return entry as core::ffi::c_ulong & 3 as core::ffi::c_ulong
        == 2 as core::ffi::c_ulong;
}
#[inline]
unsafe extern "C" fn xa_is_zero(mut entry: *const core::ffi::c_void) -> bool {
    return (entry
        == xa_mk_internal(257 as core::ffi::c_ulong) as *const core::ffi::c_void)
        as core::ffi::c_int as core::ffi::c_long != 0;
}
#[inline]
unsafe extern "C" fn xa_is_err(mut entry: *const core::ffi::c_void) -> bool {
    return (xa_is_internal(entry) as core::ffi::c_int != 0
        && entry
            >= xa_mk_internal(-(4095 as core::ffi::c_int) as core::ffi::c_ulong)
                as *const core::ffi::c_void) as core::ffi::c_int as core::ffi::c_long
        != 0;
}
#[inline]
#[export_name = "xa_err"]
unsafe extern "C" fn xa_err(mut entry: *mut core::ffi::c_void) -> core::ffi::c_int {
    if xa_is_err(entry) {
        return (entry as core::ffi::c_long >> 2 as core::ffi::c_int) as core::ffi::c_int;
    }
    return 0 as core::ffi::c_int;
}
#[inline]
unsafe extern "C" fn xa_is_node(mut entry: *const core::ffi::c_void) -> bool {
    return xa_is_internal(entry) as core::ffi::c_int != 0
        && entry as core::ffi::c_ulong > 4096 as core::ffi::c_ulong;
}
#[inline]
unsafe extern "C" fn xa_is_advanced(mut entry: *const core::ffi::c_void) -> bool {
    return xa_is_internal(entry) as core::ffi::c_int != 0
        && entry
            <= xa_mk_internal(256 as core::ffi::c_ulong) as *const core::ffi::c_void;
}
pub const MA_ROOT_PARENT: core::ffi::c_int = 1 as core::ffi::c_int;
pub const MA_STATE_PREALLOC: core::ffi::c_int = 1 as core::ffi::c_int;
#[export_name = "maple_node_cache"]
static mut maple_node_cache: *mut kmem_cache = 0 as *const kmem_cache as *mut kmem_cache;
#[export_name = "mt_slots"]
static mut mt_slots: [core::ffi::c_uchar; 5] = [
    MAPLE_NODE_SLOTS as core::ffi::c_uchar,
    MAPLE_RANGE64_SLOTS as core::ffi::c_uchar,
    MAPLE_RANGE64_SLOTS as core::ffi::c_uchar,
    MAPLE_ARANGE64_SLOTS as core::ffi::c_uchar,
    3 as core::ffi::c_int as core::ffi::c_uchar,
];
#[export_name = "mt_pivots"]
static mut mt_pivots: [core::ffi::c_uchar; 5] = [
    0 as core::ffi::c_int as core::ffi::c_uchar,
    (MAPLE_RANGE64_SLOTS - 1 as core::ffi::c_int) as core::ffi::c_uchar,
    (MAPLE_RANGE64_SLOTS - 1 as core::ffi::c_int) as core::ffi::c_uchar,
    (MAPLE_ARANGE64_SLOTS - 1 as core::ffi::c_int) as core::ffi::c_uchar,
    3 as core::ffi::c_int as core::ffi::c_uchar,
];
#[export_name = "mt_min_slots"]
static mut mt_min_slots: [core::ffi::c_uchar; 5] = [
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
unsafe extern "C" fn mt_alloc_one(mut gfp: gfp_t) -> *mut maple_node {
    return kmem_cache_alloc_noprof(maple_node_cache, gfp) as *mut maple_node;
}
#[inline]
#[export_name = "mt_free_bulk"]
unsafe extern "C" fn mt_free_bulk(
    mut size: size_t,
    mut nodes: *mut *mut core::ffi::c_void,
) {
    kmem_cache_free_bulk(maple_node_cache, size, nodes);
}
unsafe extern "C" fn mt_return_sheaf(mut sheaf: *mut slab_sheaf) {
    kmem_cache_return_sheaf(
        maple_node_cache,
        (((1 as core::ffi::c_ulong) << ___GFP_KSWAPD_RECLAIM_BIT as core::ffi::c_int)
            as gfp_t as core::ffi::c_uint
            | ((1 as core::ffi::c_ulong) << ___GFP_NOWARN_BIT as core::ffi::c_int)
                as gfp_t as core::ffi::c_uint) as gfp_t,
        sheaf,
    );
}
unsafe extern "C" fn mt_get_sheaf(
    mut gfp: gfp_t,
    mut count: core::ffi::c_int,
) -> *mut slab_sheaf {
    return kmem_cache_prefill_sheaf(maple_node_cache, gfp, count as core::ffi::c_uint);
}
unsafe extern "C" fn mt_refill_sheaf(
    mut gfp: gfp_t,
    mut sheaf: *mut *mut slab_sheaf,
    mut size: core::ffi::c_uint,
) -> core::ffi::c_int {
    return kmem_cache_refill_sheaf(maple_node_cache, gfp, sheaf, size);
}
#[export_name = "ma_free_rcu"]
unsafe extern "C" fn ma_free_rcu(mut node: *mut maple_node) {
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
unsafe extern "C" fn mt_set_height(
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
unsafe extern "C" fn mas_mt_height(mut mas: *mut ma_state) -> core::ffi::c_uint {
    return mt_height((*mas).tree);
}
#[inline]
unsafe extern "C" fn mt_attr(mut mt: *mut maple_tree) -> core::ffi::c_uint {
    return (*mt).ma_flags & !MT_FLAGS_HEIGHT_MASK as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn mte_node_type(mut entry: *const maple_enode) -> maple_type {
    return (entry as core::ffi::c_ulong >> MAPLE_NODE_TYPE_SHIFT
        & MAPLE_NODE_TYPE_MASK as core::ffi::c_ulong) as maple_type;
}
#[inline(always)]
unsafe extern "C" fn ma_is_dense(type_0: maple_type) -> bool {
    return (type_0 as core::ffi::c_uint)
        < maple_leaf_64 as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn ma_is_leaf(type_0: maple_type) -> bool {
    return (type_0 as core::ffi::c_uint)
        < maple_range_64 as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn mte_is_leaf(mut entry: *const maple_enode) -> bool {
    return ma_is_leaf(mte_node_type(entry));
}
#[inline(always)]
unsafe extern "C" fn mt_is_reserved(mut entry: *const core::ffi::c_void) -> bool {
    return (entry as core::ffi::c_ulong) < MAPLE_RESERVED_RANGE as core::ffi::c_ulong
        && xa_is_internal(entry) as core::ffi::c_int != 0;
}
#[inline(always)]
unsafe extern "C" fn mas_set_err(mut mas: *mut ma_state, mut err: core::ffi::c_long) {
    (*mas).node = ((err as core::ffi::c_ulong) << 2 as core::ffi::c_int
        | 2 as core::ffi::c_ulong) as *mut maple_enode;
    (*mas).status = ma_error;
}
#[inline(always)]
unsafe extern "C" fn mas_is_ptr(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_root as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn mas_is_start(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_start as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn mas_is_none(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_none as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn mas_is_paused(mut mas: *const ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_pause as core::ffi::c_int as core::ffi::c_uint;
}
#[inline(always)]
unsafe extern "C" fn mas_is_overflow(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_overflow as core::ffi::c_int as core::ffi::c_uint;
}
#[inline]
unsafe extern "C" fn mas_is_underflow(mut mas: *mut ma_state) -> bool {
    return (*mas).status as core::ffi::c_uint
        == ma_underflow as core::ffi::c_int as core::ffi::c_uint;
}
#[inline]
unsafe extern "C" fn mas_make_walkable(mut mas: *mut ma_state) {
    if !mas_is_active(mas) && !mas_is_start(mas) {
        (*mas).status = ma_start;
    }
}
#[inline(always)]
unsafe extern "C" fn mte_to_node(mut entry: *const maple_enode) -> *mut maple_node {
    return (entry as core::ffi::c_ulong & !MAPLE_NODE_MASK) as *mut maple_node;
}
#[inline]
unsafe extern "C" fn mte_to_mat(mut entry: *const maple_enode) -> *mut maple_topiary {
    return (entry as core::ffi::c_ulong & !MAPLE_NODE_MASK) as *mut maple_topiary;
}
#[inline]
unsafe extern "C" fn mas_mn(mut mas: *const ma_state) -> *mut maple_node {
    return mte_to_node((*mas).node);
}
#[inline]
#[export_name = "mte_set_node_dead"]
unsafe extern "C" fn mte_set_node_dead(mut mn: *mut maple_enode) {
    let ref mut fresh4 = (*mte_to_node(mn)).c2rust_unnamed.c2rust_unnamed.parent;
    *fresh4 = mte_to_node(mn) as *mut maple_pnode;
    asm!("\n", options(preserves_flags, att_syntax));
}
pub const MAPLE_ROOT_NODE: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub const MAPLE_ENODE_TYPE_SHIFT: core::ffi::c_int = 0x3 as core::ffi::c_int;
pub const MAPLE_ENODE_NULL: core::ffi::c_int = 0x4 as core::ffi::c_int;
#[inline]
unsafe extern "C" fn mt_mk_node(
    mut node: *const maple_node,
    mut type_0: maple_type,
) -> *mut maple_enode {
    return (node as core::ffi::c_ulong
        | ((type_0 as core::ffi::c_uint) << MAPLE_ENODE_TYPE_SHIFT) as core::ffi::c_ulong
        | MAPLE_ENODE_NULL as core::ffi::c_ulong) as *mut core::ffi::c_void
        as *mut maple_enode;
}
#[inline]
unsafe extern "C" fn ma_init_slot(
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
unsafe extern "C" fn mte_mk_root(
    mut node: *const maple_enode,
) -> *mut core::ffi::c_void {
    return (node as core::ffi::c_ulong | MAPLE_ROOT_NODE as core::ffi::c_ulong)
        as *mut core::ffi::c_void;
}
#[inline]
unsafe extern "C" fn mte_safe_root(
    mut node: *const maple_enode,
) -> *mut core::ffi::c_void {
    return (node as core::ffi::c_ulong & !MAPLE_ROOT_NODE as core::ffi::c_ulong)
        as *mut core::ffi::c_void;
}
#[inline(always)]
unsafe extern "C" fn ma_is_root(mut node: *mut maple_node) -> bool {
    return (*node).c2rust_unnamed.c2rust_unnamed.parent as core::ffi::c_ulong
        & MA_ROOT_PARENT as core::ffi::c_ulong != 0;
}
#[inline(always)]
unsafe extern "C" fn mte_is_root(mut node: *const maple_enode) -> bool {
    return ma_is_root(mte_to_node(node));
}
#[inline(always)]
unsafe extern "C" fn mt_is_alloc(mut mt: *mut maple_tree) -> bool {
    return (*mt).ma_flags & MT_FLAGS_ALLOC_RANGE as core::ffi::c_uint != 0;
}
pub const MAPLE_PARENT_SLOT_SHIFT: core::ffi::c_int = 0x3 as core::ffi::c_int;
pub const MAPLE_PARENT_SLOT_MASK: core::ffi::c_int = 0xf8 as core::ffi::c_int;
pub const MAPLE_PARENT_16B_SLOT_SHIFT: core::ffi::c_int = 0x2 as core::ffi::c_int;
pub const MAPLE_PARENT_16B_SLOT_MASK: core::ffi::c_int = 0xfc as core::ffi::c_int;
pub const MAPLE_PARENT_RANGE64: core::ffi::c_int = 0x6 as core::ffi::c_int;
#[inline]
unsafe extern "C" fn mte_parent_shift(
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
unsafe extern "C" fn mte_parent_slot_mask(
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
unsafe extern "C" fn mas_parent_type(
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
unsafe extern "C" fn mte_parent_slot(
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
unsafe extern "C" fn mte_parent(mut enode: *const maple_enode) -> *mut maple_node {
    return ((*mte_to_node(enode)).c2rust_unnamed.c2rust_unnamed.parent
        as core::ffi::c_ulong & !MAPLE_NODE_MASK) as *mut core::ffi::c_void
        as *mut maple_node;
}
#[inline(always)]
unsafe extern "C" fn ma_dead_node(mut node: *const maple_node) -> bool {
    let mut parent: *mut maple_node = 0 as *mut maple_node;
    asm!("\n", options(preserves_flags, att_syntax));
    parent = ((*node).c2rust_unnamed.c2rust_unnamed.parent as core::ffi::c_ulong
        & !MAPLE_NODE_MASK) as *mut core::ffi::c_void as *mut maple_node;
    return parent == node as *mut maple_node;
}
#[inline(always)]
unsafe extern "C" fn mte_dead_node(mut enode: *const maple_enode) -> bool {
    let mut node: *mut maple_node = 0 as *mut maple_node;
    node = mte_to_node(enode);
    return ma_dead_node(node);
}
#[inline]
#[export_name = "ma_pivots"]
unsafe extern "C" fn ma_pivots(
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
unsafe extern "C" fn ma_gaps(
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
unsafe extern "C" fn mas_safe_pivot(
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
unsafe extern "C" fn mas_safe_min(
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
unsafe extern "C" fn ma_slots(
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
unsafe extern "C" fn mt_slot(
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
unsafe extern "C" fn mt_slot_locked(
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
unsafe extern "C" fn mas_slot_locked(
    mut mas: *mut ma_state,
    mut slots: *mut *mut core::ffi::c_void,
    mut offset: core::ffi::c_uchar,
) -> *mut core::ffi::c_void {
    return mt_slot_locked((*mas).tree, slots, offset);
}
#[inline(always)]
unsafe extern "C" fn mas_slot(
    mut mas: *mut ma_state,
    mut slots: *mut *mut core::ffi::c_void,
    mut offset: core::ffi::c_uchar,
) -> *mut core::ffi::c_void {
    return mt_slot((*mas).tree, slots, offset);
}
#[inline(always)]
unsafe extern "C" fn mas_root(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    return mtc2r_rcu_load(
        &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
            as *mut core::ffi::c_ulong,
    ) as *mut core::ffi::c_void;
}
#[inline]
unsafe extern "C" fn mt_root_locked(mut mt: *mut maple_tree) -> *mut core::ffi::c_void {
    return mtc2r_rcu_load(
        &mut (*mt).ma_root as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
    ) as *mut core::ffi::c_void;
}
#[inline]
unsafe extern "C" fn mas_root_locked(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    return mt_root_locked((*mas).tree);
}
#[inline]
unsafe extern "C" fn ma_meta(
    mut mn: *mut maple_node,
    mut mt: maple_type,
) -> *mut maple_metadata {
    match mt as core::ffi::c_uint {
        3 => return &mut (*mn).c2rust_unnamed.ma64.meta,
        _ => return &mut (*mn).c2rust_unnamed.mr64.c2rust_unnamed.c2rust_unnamed.meta,
    };
}
#[inline]
unsafe extern "C" fn ma_set_meta(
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
unsafe extern "C" fn ma_meta_end(
    mut mn: *mut maple_node,
    mut mt: maple_type,
) -> core::ffi::c_uchar {
    let mut meta: *mut maple_metadata = ma_meta(mn, mt);
    return (*meta).end;
}
#[inline]
unsafe extern "C" fn ma_meta_gap(mut mn: *mut maple_node) -> core::ffi::c_uchar {
    return (*mn).c2rust_unnamed.ma64.meta.gap;
}
#[inline]
unsafe extern "C" fn ma_set_meta_gap(
    mut mn: *mut maple_node,
    mut mt: maple_type,
    mut offset: core::ffi::c_uchar,
) {
    let mut meta: *mut maple_metadata = ma_meta(mn, mt);
    (*meta).gap = offset;
}
#[inline]
unsafe extern "C" fn mas_set_parent_slots(
    mut mas: *mut ma_state,
    mut parent: *mut maple_enode,
    mut slots: *mut *mut core::ffi::c_void,
    mut start_slot: core::ffi::c_uchar,
    mut count: core::ffi::c_uchar,
) {
    let mut val: core::ffi::c_ulong = 0;
    let mut shift: core::ffi::c_ulong = 0;
    let mut type_0: core::ffi::c_ulong = 0;
    let mut p_type: maple_type = mte_node_type(parent);
    let mut i: core::ffi::c_uchar = 0;
    if (p_type as core::ffi::c_uint
        != maple_range_64 as core::ffi::c_int as core::ffi::c_uint
        && p_type as core::ffi::c_uint
            != maple_arange_64 as core::ffi::c_int as core::ffi::c_uint)
        as core::ffi::c_int as core::ffi::c_long != 0
    {
        loop {}
    }
    shift = MAPLE_PARENT_SLOT_SHIFT as core::ffi::c_ulong;
    type_0 = MAPLE_PARENT_RANGE64 as core::ffi::c_ulong;
    val = parent as core::ffi::c_ulong;
    val &= !MAPLE_NODE_MASK;
    i = 0 as core::ffi::c_uchar;
    while (i as core::ffi::c_int) < count as core::ffi::c_int {
        let mut pval: core::ffi::c_ulong = val
            | ((start_slot as core::ffi::c_int + i as core::ffi::c_int) << shift)
                as core::ffi::c_ulong | type_0;
        let mut child: *mut maple_enode = 0 as *mut maple_enode;
        child = mt_slot_locked((*mas).tree, slots, i) as *mut maple_enode;
        let ref mut fresh10 = (*mte_to_node(child)).c2rust_unnamed.c2rust_unnamed.parent;
        *fresh10 = pval as *mut maple_pnode;
        i = i.wrapping_add(1);
    }
}
#[inline]
unsafe extern "C" fn mat_add(
    mut mat: *mut ma_topiary,
    mut dead_enode: *mut maple_enode,
) {
    mte_set_node_dead(dead_enode);
    let ref mut fresh8 = (*mte_to_mat(dead_enode)).next;
    *fresh8 = 0 as *mut maple_enode;
    if ((*mat).tail).is_null() {
        (*mat).head = dead_enode;
        (*mat).tail = (*mat).head;
        return;
    }
    let ref mut fresh9 = (*mte_to_mat((*mat).tail)).next;
    *fresh9 = dead_enode as *mut maple_enode;
    (*mat).tail = dead_enode;
}
unsafe extern "C" fn mas_mat_destroy(mut mas: *mut ma_state, mut mat: *mut ma_topiary) {
    let mut next: *mut maple_enode = 0 as *mut maple_enode;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut in_rcu: bool = mt_in_rcu((*mas).tree);
    while !((*mat).head).is_null() {
        next = (*mte_to_mat((*mat).head)).next as *mut maple_enode;
        node = mte_to_node((*mat).head);
        mt_destroy_walk((*mat).head, (*mas).tree, !in_rcu);
        if in_rcu {
            call_rcu(
                &mut (*node).c2rust_unnamed.c2rust_unnamed_0.rcu,
                Some(mt_free_walk as unsafe extern "C" fn(*mut rcu_head) -> ()),
            );
        }
        (*mat).head = next;
    }
}
#[inline]
#[export_name = "mas_descend"]
unsafe extern "C" fn mas_descend(mut mas: *mut ma_state) {
    let mut type_0: maple_type = maple_dense;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    node = mas_mn(mas);
    type_0 = mte_node_type((*mas).node);
    pivots = ma_pivots(node, type_0);
    slots = ma_slots(node, type_0);
    if (*mas).offset != 0 {
        (*mas).min = (*pivots
            .offset(
                ((*mas).offset as core::ffi::c_int - 1 as core::ffi::c_int) as isize,
            ))
            .wrapping_add(1 as core::ffi::c_ulong);
    }
    (*mas).max = mas_safe_pivot(mas, pivots, (*mas).offset, type_0);
    (*mas).node = mas_slot(mas, slots, (*mas).offset) as *mut maple_enode;
}
#[export_name = "mas_ascend"]
unsafe extern "C" fn mas_ascend(mut mas: *mut ma_state) -> core::ffi::c_int {
    let mut p_enode: *mut maple_enode = 0 as *mut maple_enode;
    let mut a_enode: *mut maple_enode = 0 as *mut maple_enode;
    let mut a_node: *mut maple_node = 0 as *mut maple_node;
    let mut p_node: *mut maple_node = 0 as *mut maple_node;
    let mut a_slot: core::ffi::c_uchar = 0;
    let mut a_type: maple_type = maple_dense;
    let mut min: core::ffi::c_ulong = 0;
    let mut max: core::ffi::c_ulong = 0;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut set_max: bool = false_0 != 0;
    let mut set_min: bool = false_0 != 0;
    a_node = mas_mn(mas);
    if ma_is_root(a_node) {
        (*mas).offset = 0 as core::ffi::c_uchar;
        return 0 as core::ffi::c_int;
    }
    p_node = mte_parent((*mas).node);
    if (a_node == p_node) as core::ffi::c_int as core::ffi::c_long != 0 {
        return 1 as core::ffi::c_int;
    }
    a_type = mas_parent_type(mas, (*mas).node);
    (*mas).offset = mte_parent_slot((*mas).node) as core::ffi::c_uchar;
    a_enode = mt_mk_node(p_node, a_type);
    if p_node != mte_parent((*mas).node) {
        return 1 as core::ffi::c_int;
    }
    (*mas).node = a_enode;
    if mte_is_root(a_enode) {
        (*mas).max = ULONG_MAX;
        (*mas).min = 0 as core::ffi::c_ulong;
        return 0 as core::ffi::c_int;
    }
    min = 0 as core::ffi::c_ulong;
    max = ULONG_MAX;
    if (*mas).offset == 0 {
        min = (*mas).min;
        set_min = true_0 != 0;
    }
    if (*mas).max == ULONG_MAX {
        set_max = true_0 != 0;
    }
    loop {
        p_enode = a_enode;
        a_type = mas_parent_type(mas, p_enode);
        a_node = mte_parent(p_enode);
        a_slot = mte_parent_slot(p_enode) as core::ffi::c_uchar;
        a_enode = mt_mk_node(a_node, a_type);
        pivots = ma_pivots(a_node, a_type);
        if ma_dead_node(a_node) as core::ffi::c_int as core::ffi::c_long != 0 {
            return 1 as core::ffi::c_int;
        }
        if !set_min && a_slot as core::ffi::c_int != 0 {
            set_min = true_0 != 0;
            min = (*pivots
                .offset((a_slot as core::ffi::c_int - 1 as core::ffi::c_int) as isize))
                .wrapping_add(1 as core::ffi::c_ulong);
        }
        if !set_max
            && (a_slot as core::ffi::c_int)
                < *mt_pivots.as_ptr().add(a_type as usize) as core::ffi::c_int
        {
            set_max = true_0 != 0;
            max = *pivots.offset(a_slot as isize);
        }
        if ma_dead_node(a_node) as core::ffi::c_int as core::ffi::c_long != 0 {
            return 1 as core::ffi::c_int;
        }
        if ma_is_root(a_node) as core::ffi::c_int as core::ffi::c_long != 0 {
            break;
        }
        if !(!set_min || !set_max) {
            break;
        }
    }
    (*mas).max = max;
    (*mas).min = min;
    return 0 as core::ffi::c_int;
}
#[inline(always)]
unsafe extern "C" fn mas_pop_node(mut mas: *mut ma_state) -> *mut maple_node {
    let mut ret: *mut maple_node = 0 as *mut maple_node;
    if !((*mas).alloc).is_null() {
        ret = (*mas).alloc;
        (*mas).alloc = 0 as *mut maple_node;
    } else {
        if ({
            let mut __ret_warn_on: core::ffi::c_int = ((*mas).sheaf).is_null()
                as core::ffi::c_int;
            (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
        }) != 0
        {
            return 0 as *mut maple_node;
        }
        ret = kmem_cache_alloc_from_sheaf_noprof(
            maple_node_cache,
            (((1 as core::ffi::c_ulong) << ___GFP_KSWAPD_RECLAIM_BIT as core::ffi::c_int)
                as gfp_t as core::ffi::c_uint
                | ((1 as core::ffi::c_ulong) << ___GFP_NOWARN_BIT as core::ffi::c_int)
                    as gfp_t as core::ffi::c_uint) as gfp_t,
            (*mas).sheaf,
        ) as *mut maple_node;
    }
    mtc2r_memset(
        ret as *mut core::ffi::c_void,
        0 as core::ffi::c_int,
        ::core::mem::size_of::<maple_node>() as size_t,
    );
    return ret;
}
#[inline]
#[export_name = "mas_alloc_nodes"]
unsafe extern "C" fn mas_alloc_nodes(mut mas: *mut ma_state, mut gfp: gfp_t) {
    let mut current_block: u64;
    if (*mas).node_request == 0 {
        return;
    }
    if (*mas).node_request == 1 as core::ffi::c_ulong {
        if !((*mas).sheaf).is_null() {
            current_block = 1659564837440608245;
        } else {
            if !((*mas).alloc).is_null() {
                return;
            }
            (*mas).alloc = mt_alloc_one(gfp);
            if ((*mas).alloc).is_null() {
                current_block = 11065470471331199170;
            } else {
                (*mas).node_request = 0 as core::ffi::c_ulong;
                return;
            }
        }
    } else {
        current_block = 1659564837440608245;
    }
    match current_block {
        1659564837440608245 => {
            if !((*mas).alloc).is_null() as core::ffi::c_int as core::ffi::c_long != 0 {
                kfree((*mas).alloc as *const core::ffi::c_void);
                (*mas).alloc = 0 as *mut maple_node;
            }
            if !((*mas).sheaf).is_null() {
                let mut refill: core::ffi::c_ulong = 0;
                refill = (*mas).node_request;
                if kmem_cache_sheaf_size((*mas).sheaf) as core::ffi::c_ulong >= refill {
                    (*mas).node_request = 0 as core::ffi::c_ulong;
                    return;
                }
                if !(mt_refill_sheaf(gfp, &mut (*mas).sheaf, refill as core::ffi::c_uint)
                    != 0)
                {
                    (*mas).node_request = 0 as core::ffi::c_ulong;
                    return;
                }
            } else {
                (*mas).sheaf = mt_get_sheaf(
                    gfp,
                    (*mas).node_request as core::ffi::c_int,
                );
                if !((*mas).sheaf).is_null() as core::ffi::c_int as core::ffi::c_long
                    != 0
                {
                    (*mas).node_request = 0 as core::ffi::c_ulong;
                    return;
                }
            }
        }
        _ => {}
    }
    mas_set_err(mas, -ENOMEM as core::ffi::c_long);
}
#[inline]
#[export_name = "mas_empty_nodes"]
unsafe extern "C" fn mas_empty_nodes(mut mas: *mut ma_state) {
    (*mas).node_request = 0 as core::ffi::c_ulong;
    if !((*mas).sheaf).is_null() {
        mt_return_sheaf((*mas).sheaf);
        (*mas).sheaf = 0 as *mut slab_sheaf;
    }
    if !((*mas).alloc).is_null() {
        kfree((*mas).alloc as *const core::ffi::c_void);
        (*mas).alloc = 0 as *mut maple_node;
    }
}
#[inline]
unsafe extern "C" fn mas_free(mut mas: *mut ma_state, mut used: *mut maple_enode) {
    ma_free_rcu(mte_to_node(used));
}
unsafe extern "C" fn mas_lock_check(mut mas: *mut ma_state) {}
unsafe extern "C" fn mas_init_lock_check(mut mas: *mut ma_state) {}
unsafe extern "C" fn mas_may_init_lock_check(mut mas: *mut ma_state) {}
#[inline]
#[export_name = "mas_start"]
unsafe extern "C" fn mas_start(mut mas: *mut ma_state) -> *mut maple_enode {
    if mas_is_start(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        let mut root: *mut maple_enode = 0 as *mut maple_enode;
        mas_init_lock_check(mas);
        (*mas).min = 0 as core::ffi::c_ulong;
        (*mas).max = ULONG_MAX;
        loop {
            (*mas).depth = 0 as core::ffi::c_uchar;
            root = mas_root(mas) as *mut maple_enode;
            if xa_is_node(root as *const core::ffi::c_void) as core::ffi::c_int
                as core::ffi::c_long != 0
            {
                (*mas).depth = 0 as core::ffi::c_uchar;
                (*mas).status = ma_active;
                (*mas).node = mte_safe_root(root) as *mut maple_enode;
                (*mas).offset = 0 as core::ffi::c_uchar;
                if mte_dead_node((*mas).node) {
                    continue;
                }
                return 0 as *mut maple_enode;
            } else {
                (*mas).node = 0 as *mut maple_enode;
                if root.is_null() as core::ffi::c_int as core::ffi::c_long != 0 {
                    (*mas).status = ma_none;
                    (*mas).offset = MAPLE_NODE_SLOTS as core::ffi::c_uchar;
                    return 0 as *mut maple_enode;
                }
                (*mas).status = ma_root;
                (*mas).offset = MAPLE_NODE_SLOTS as core::ffi::c_uchar;
                if (*mas).index > 0 as core::ffi::c_ulong {
                    return 0 as *mut maple_enode;
                }
                return root;
            }
        }
    }
    return 0 as *mut maple_enode;
}
#[inline(always)]
unsafe extern "C" fn ma_data_end(
    mut node: *mut maple_node,
    mut type_0: maple_type,
    mut pivots: *mut core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
) -> core::ffi::c_uchar {
    let mut offset: core::ffi::c_uchar = 0;
    if pivots.is_null() {
        return 0 as core::ffi::c_uchar;
    }
    if type_0 as core::ffi::c_uint
        == maple_arange_64 as core::ffi::c_int as core::ffi::c_uint
    {
        return ma_meta_end(node, type_0);
    }
    offset = (*mt_pivots.as_ptr().add(type_0 as usize) as core::ffi::c_int - 1 as core::ffi::c_int)
        as core::ffi::c_uchar;
    if (*pivots.offset(offset as isize) == 0) as core::ffi::c_int as core::ffi::c_long
        != 0
    {
        return ma_meta_end(node, type_0);
    }
    if (*pivots.offset(offset as isize) == max) as core::ffi::c_int as core::ffi::c_long
        != 0
    {
        return offset;
    }
    return *mt_pivots.as_ptr().add(type_0 as usize);
}
#[inline]
#[export_name = "mas_data_end"]
unsafe extern "C" fn mas_data_end(mut mas: *mut ma_state) -> core::ffi::c_uchar {
    let mut type_0: maple_type = maple_dense;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut offset: core::ffi::c_uchar = 0;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    type_0 = mte_node_type((*mas).node);
    node = mas_mn(mas);
    if type_0 as core::ffi::c_uint
        == maple_arange_64 as core::ffi::c_int as core::ffi::c_uint
    {
        return ma_meta_end(node, type_0);
    }
    pivots = ma_pivots(node, type_0);
    if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
        return 0 as core::ffi::c_uchar;
    }
    offset = (*mt_pivots.as_ptr().add(type_0 as usize) as core::ffi::c_int - 1 as core::ffi::c_int)
        as core::ffi::c_uchar;
    if (*pivots.offset(offset as isize) == 0) as core::ffi::c_int as core::ffi::c_long
        != 0
    {
        return ma_meta_end(node, type_0);
    }
    if (*pivots.offset(offset as isize) == (*mas).max) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return offset;
    }
    return *mt_pivots.as_ptr().add(type_0 as usize);
}
#[inline]
#[export_name = "wr_mas_setup"]
unsafe extern "C" fn wr_mas_setup(mut wr_mas: *mut ma_wr_state, mut mas: *mut ma_state) {
    (*wr_mas).node = mas_mn(mas);
    (*wr_mas).type_0 = mte_node_type((*mas).node);
    (*wr_mas).pivots = ma_pivots((*wr_mas).node, (*wr_mas).type_0);
    (*wr_mas).slots = ma_slots((*wr_mas).node, (*wr_mas).type_0);
    (*wr_mas).r_min = mas_safe_min(mas, (*wr_mas).pivots, (*mas).offset);
    (*wr_mas).r_max = mas_safe_pivot(
        mas,
        (*wr_mas).pivots,
        (*mas).offset,
        (*wr_mas).type_0,
    );
}
#[inline]
#[export_name = "wr_mas_ascend"]
unsafe extern "C" fn wr_mas_ascend(mut wr_mas: *mut ma_wr_state) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    mas_ascend(mas);
    wr_mas_setup(wr_mas, mas);
    (*mas).end = ma_data_end(
        (*wr_mas).node,
        (*wr_mas).type_0,
        (*wr_mas).pivots,
        (*mas).max,
    );
    (*wr_mas).end_piv = (*wr_mas).r_max;
    (*wr_mas).offset_end = (*mas).offset;
}
#[inline]
#[export_name = "ma_leaf_max_gap"]
unsafe extern "C" fn ma_leaf_max_gap(
    mut mn: *mut maple_node,
    mut mt: maple_type,
    mut min: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
    mut pivots: *mut core::ffi::c_ulong,
    mut slots: *mut *mut core::ffi::c_void,
) -> core::ffi::c_ulong {
    let mut pstart: core::ffi::c_ulong = 0;
    let mut gap: core::ffi::c_ulong = 0;
    let mut max_gap: core::ffi::c_ulong = 0;
    let mut i: core::ffi::c_uchar = 0;
    let mut max_piv: core::ffi::c_uchar = 0;
    max_gap = 0 as core::ffi::c_ulong;
    if ma_is_dense(mt) as core::ffi::c_int as core::ffi::c_long != 0 {
        gap = 0 as core::ffi::c_ulong;
        i = 0 as core::ffi::c_uchar;
        while (i as core::ffi::c_int) < *mt_slots.as_ptr().add(mt as usize) as core::ffi::c_int {
            if !(*slots.offset(i as isize)).is_null() {
                if gap > max_gap {
                    max_gap = gap;
                }
                gap = 0 as core::ffi::c_ulong;
            } else {
                gap = gap.wrapping_add(1);
            }
            i = i.wrapping_add(1);
        }
        if gap > max_gap {
            max_gap = gap;
        }
        return max_gap;
    }
    if (*slots.offset(0 as core::ffi::c_int as isize)).is_null() as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        max_gap = (*pivots.offset(0 as core::ffi::c_int as isize))
            .wrapping_sub(min)
            .wrapping_add(1 as core::ffi::c_ulong);
        i = 2 as core::ffi::c_uchar;
    } else {
        i = 1 as core::ffi::c_uchar;
    }
    max_piv = (ma_data_end(mn, mt, pivots, max) as core::ffi::c_int
        - 1 as core::ffi::c_int) as core::ffi::c_uchar;
    if (max
        == (9223372036854775807 as core::ffi::c_ulong)
            .wrapping_mul(2 as core::ffi::c_ulong)
            .wrapping_add(1 as core::ffi::c_ulong)) as core::ffi::c_int
        as core::ffi::c_long != 0
        && (*slots
            .offset((max_piv as core::ffi::c_int + 1 as core::ffi::c_int) as isize))
            .is_null()
    {
        gap = ULONG_MAX.wrapping_sub(*pivots.offset(max_piv as isize));
        if gap > max_gap {
            max_gap = gap;
        }
        if max_gap > (*pivots.offset(max_piv as isize)).wrapping_sub(min) {
            return max_gap;
        }
    }
    while i as core::ffi::c_int <= max_piv as core::ffi::c_int {
        if !(!(*slots.offset(i as isize)).is_null() as core::ffi::c_int
            as core::ffi::c_long != 0)
        {
            pstart = *pivots
                .offset((i as core::ffi::c_int - 1 as core::ffi::c_int) as isize);
            gap = (*pivots.offset(i as isize)).wrapping_sub(pstart);
            if gap > max_gap {
                max_gap = gap;
            }
            i = i.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }
    return max_gap;
}
#[inline]
unsafe extern "C" fn mas_leaf_max_gap(mut mas: *mut ma_state) -> core::ffi::c_ulong {
    let mut mt: maple_type = maple_dense;
    let mut mn: *mut maple_node = 0 as *mut maple_node;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    mn = mas_mn(mas);
    mt = mte_node_type((*mas).node);
    slots = ma_slots(mn, mt);
    pivots = ma_pivots(mn, mt);
    return ma_leaf_max_gap(mn, mt, (*mas).min, (*mas).max, pivots, slots);
}
#[inline]
unsafe extern "C" fn ma_max_gap(
    mut node: *mut maple_node,
    mut gaps: *mut core::ffi::c_ulong,
    mut mt: maple_type,
    mut off: *mut core::ffi::c_uchar,
) -> core::ffi::c_ulong {
    let mut offset: core::ffi::c_uchar = 0;
    let mut i: core::ffi::c_uchar = 0;
    let mut max_gap: core::ffi::c_ulong = 0 as core::ffi::c_ulong;
    offset = ma_meta_end(node, mt);
    i = offset;
    loop {
        if *gaps.offset(i as isize) > max_gap {
            max_gap = *gaps.offset(i as isize);
            offset = i;
        }
        let fresh5 = i;
        i = i.wrapping_sub(1);
        if !(fresh5 != 0) {
            break;
        }
    }
    *off = offset;
    return max_gap;
}
#[inline]
unsafe extern "C" fn mas_max_gap(mut mas: *mut ma_state) -> core::ffi::c_ulong {
    let mut gaps: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut offset: core::ffi::c_uchar = 0;
    let mut mt: maple_type = maple_dense;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    mt = mte_node_type((*mas).node);
    if ma_is_leaf(mt) {
        return mas_leaf_max_gap(mas);
    }
    node = mas_mn(mas);
    if (mt as core::ffi::c_uint
        != maple_arange_64 as core::ffi::c_int as core::ffi::c_uint) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        loop {}
    }
    offset = ma_meta_gap(node);
    gaps = ma_gaps(node, mt);
    return *gaps.offset(offset as isize);
}
#[inline]
#[export_name = "mas_parent_gap"]
unsafe extern "C" fn mas_parent_gap(
    mut mas: *mut ma_state,
    mut offset: core::ffi::c_uchar,
    mut new: core::ffi::c_ulong,
) {
    let mut meta_gap: core::ffi::c_ulong = 0 as core::ffi::c_ulong;
    let mut pnode: *mut maple_node = 0 as *mut maple_node;
    let mut penode: *mut maple_enode = 0 as *mut maple_enode;
    let mut pgaps: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut meta_offset: core::ffi::c_uchar = 0;
    let mut pmt: maple_type = maple_dense;
    pnode = mte_parent((*mas).node);
    pmt = mas_parent_type(mas, (*mas).node);
    penode = mt_mk_node(pnode, pmt);
    pgaps = ma_gaps(pnode, pmt);
    loop {
        if (pmt as core::ffi::c_uint
            != maple_arange_64 as core::ffi::c_int as core::ffi::c_uint)
            as core::ffi::c_int as core::ffi::c_long != 0
        {
            loop {}
        }
        meta_offset = ma_meta_gap(pnode);
        meta_gap = *pgaps.offset(meta_offset as isize);
        *pgaps.offset(offset as isize) = new;
        if meta_gap == new {
            return;
        }
        if offset as core::ffi::c_int != meta_offset as core::ffi::c_int {
            if meta_gap > new {
                return;
            }
            ma_set_meta_gap(pnode, pmt, offset);
        } else if new < meta_gap {
            new = ma_max_gap(pnode, pgaps, pmt, &mut meta_offset);
            ma_set_meta_gap(pnode, pmt, meta_offset);
        }
        if ma_is_root(pnode) {
            return;
        }
        pnode = mte_parent(penode);
        pmt = mas_parent_type(mas, penode);
        pgaps = ma_gaps(pnode, pmt);
        offset = mte_parent_slot(penode) as core::ffi::c_uchar;
        penode = mt_mk_node(pnode, pmt);
    };
}
#[inline(always)]
unsafe extern "C" fn mas_update_gap_known(
    mut mas: *mut ma_state,
    mut gap: core::ffi::c_ulong,
) {
    let mut pslot: core::ffi::c_uchar = 0;
    let mut p_gap: core::ffi::c_ulong = 0;
    pslot = mte_parent_slot((*mas).node) as core::ffi::c_uchar;
    p_gap = *(ma_gaps(mte_parent((*mas).node), mas_parent_type(mas, (*mas).node)))
        .offset(pslot as isize);
    if p_gap != gap {
        mas_parent_gap(mas, pslot, gap);
    }
}
#[inline]
#[export_name = "mas_update_gap"]
unsafe extern "C" fn mas_update_gap(mut mas: *mut ma_state) {
    let mut max_gap: core::ffi::c_ulong = 0;
    if !mt_is_alloc((*mas).tree) {
        return;
    }
    if mte_is_root((*mas).node) {
        return;
    }
    max_gap = mas_max_gap(mas);
    mas_update_gap_known(mas, max_gap);
}
#[inline]
unsafe extern "C" fn mas_adopt_children(
    mut mas: *mut ma_state,
    mut parent: *mut maple_enode,
) {
    let mut type_0: maple_type = mte_node_type(parent);
    let mut node: *mut maple_node = mte_to_node(parent);
    let mut slots: *mut *mut core::ffi::c_void = ma_slots(node, type_0);
    let mut pivots: *mut core::ffi::c_ulong = ma_pivots(node, type_0);
    let mut end: core::ffi::c_uchar = 0;
    end = ma_data_end(node, type_0, pivots, (*mas).max);
    mas_set_parent_slots(
        mas,
        parent,
        slots,
        0 as core::ffi::c_uchar,
        (end as core::ffi::c_int + 1 as core::ffi::c_int) as core::ffi::c_uchar,
    );
}
#[inline]
#[export_name = "mas_put_in_tree"]
unsafe extern "C" fn mas_put_in_tree(
    mut mas: *mut ma_state,
    mut old_enode: *mut maple_enode,
    mut new_height: core::ffi::c_char,
) {
    let mut offset: core::ffi::c_uchar = 0;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    if mte_is_root((*mas).node) {
        let ref mut fresh11 = (*mas_mn(mas)).c2rust_unnamed.c2rust_unnamed.parent;
        *fresh11 = ((*mas).tree as core::ffi::c_ulong | 1 as core::ffi::c_ulong)
            as *mut maple_pnode;
        mtc2r_rcu_store(
            &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            mte_mk_root((*mas).node) as core::ffi::c_ulong,
        );
        mt_set_height((*mas).tree, new_height as core::ffi::c_uchar);
    } else {
        offset = mte_parent_slot((*mas).node) as core::ffi::c_uchar;
        slots = ma_slots(mte_parent((*mas).node), mas_parent_type(mas, (*mas).node));
        mtc2r_rcu_store(
            &mut *slots.offset(offset as isize) as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            (*mas).node as core::ffi::c_ulong,
        );
    }
    mte_set_node_dead(old_enode);
}
#[inline]
unsafe extern "C" fn mas_replace_node(
    mut mas: *mut ma_state,
    mut old_enode: *mut maple_enode,
    mut new_height: core::ffi::c_uchar,
) {
    mas_put_in_tree(mas, old_enode, new_height as core::ffi::c_char);
    mas_free(mas, old_enode);
}
#[inline]
#[export_name = "mas_find_child"]
unsafe extern "C" fn mas_find_child(
    mut mas: *mut ma_state,
    mut child: *mut ma_state,
) -> bool {
    let mut mt: maple_type = maple_dense;
    let mut offset: core::ffi::c_uchar = 0;
    let mut end: core::ffi::c_uchar = 0;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut entry: *mut maple_enode = 0 as *mut maple_enode;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    mt = mte_node_type((*mas).node);
    node = mas_mn(mas);
    slots = ma_slots(node, mt);
    pivots = ma_pivots(node, mt);
    end = ma_data_end(node, mt, pivots, (*mas).max);
    offset = (*mas).offset;
    while offset as core::ffi::c_int <= end as core::ffi::c_int {
        entry = mas_slot_locked(mas, slots, offset) as *mut maple_enode;
        if mte_parent(entry) == node {
            *child = *mas;
            (*mas).offset = (offset as core::ffi::c_int + 1 as core::ffi::c_int)
                as core::ffi::c_uchar;
            (*child).offset = offset;
            mas_descend(child);
            (*child).offset = 0 as core::ffi::c_uchar;
            return true_0 != 0;
        }
        offset = offset.wrapping_add(1);
    }
    return false_0 != 0;
}
#[inline]
unsafe extern "C" fn mas_leaf_set_meta(
    mut node: *mut maple_node,
    mut mt: maple_type,
    mut end: core::ffi::c_uchar,
) {
    if (end as core::ffi::c_int)
        < *mt_slots.as_ptr().add(mt as usize) as core::ffi::c_int - 1 as core::ffi::c_int
    {
        ma_set_meta(node, mt, 0 as core::ffi::c_uchar, end);
    }
}
#[inline]
unsafe extern "C" fn mas_wr_node_walk(mut wr_mas: *mut ma_wr_state) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    let mut count: core::ffi::c_uchar = 0;
    let mut offset: core::ffi::c_uchar = 0;
    if ma_is_dense((*wr_mas).type_0) as core::ffi::c_int as core::ffi::c_long != 0 {
        (*wr_mas).r_min = (*mas).index;
        (*wr_mas).r_max = (*wr_mas).r_min;
        (*mas).index = (*mas).min;
        (*mas).offset = (*mas).index as core::ffi::c_uchar;
        return;
    }
    (*wr_mas).node = mas_mn((*wr_mas).mas);
    (*wr_mas).pivots = ma_pivots((*wr_mas).node, (*wr_mas).type_0);
    (*mas).end = ma_data_end(
        (*wr_mas).node,
        (*wr_mas).type_0,
        (*wr_mas).pivots,
        (*mas).max,
    );
    count = (*mas).end;
    offset = (*mas).offset;
    while (offset as core::ffi::c_int) < count as core::ffi::c_int
        && (*mas).index > *((*wr_mas).pivots).offset(offset as isize)
    {
        offset = offset.wrapping_add(1);
    }
    (*wr_mas).r_max = if (offset as core::ffi::c_int) < count as core::ffi::c_int {
        *((*wr_mas).pivots).offset(offset as isize)
    } else {
        (*mas).max
    };
    (*wr_mas).r_min = mas_safe_min(mas, (*wr_mas).pivots, offset);
    (*mas).offset = offset;
    (*wr_mas).offset_end = (*mas).offset;
}
#[inline]
unsafe extern "C" fn rebalance_sib(mut parent: *mut ma_state, mut sib: *mut ma_state) {
    *sib = *parent;
    if ((*sib).offset as core::ffi::c_int) < (*sib).end as core::ffi::c_int {
        (*sib).offset = ((*sib).offset).wrapping_add(1);
    } else {
        (*sib).offset = ((*sib).offset).wrapping_sub(1);
    }
    mas_descend(sib);
    (*sib).end = mas_data_end(sib);
}
#[inline]
unsafe extern "C" fn spanning_sib(
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
    mut nneighbour: *mut ma_state,
) {
    let mut l_tmp: ma_state = *(*l_wr_mas).mas;
    let mut r_tmp: ma_state = *(*r_wr_mas).mas;
    let mut depth: core::ffi::c_uchar = 0 as core::ffi::c_uchar;
    loop {
        mas_ascend(&mut r_tmp);
        mas_ascend(&mut l_tmp);
        depth = depth.wrapping_add(1);
        if (r_tmp.offset as core::ffi::c_int)
            < mas_data_end(&mut r_tmp) as core::ffi::c_int
        {
            r_tmp.offset = (r_tmp.offset).wrapping_add(1);
            mas_descend(&mut r_tmp);
            r_tmp.offset = 0 as core::ffi::c_uchar;
            loop {
                depth = depth.wrapping_sub(1);
                if !(depth != 0) {
                    break;
                }
                mas_descend(&mut r_tmp);
            }
            r_tmp.end = mas_data_end(&mut r_tmp);
            *nneighbour = r_tmp;
            return;
        } else if l_tmp.offset != 0 {
            l_tmp.offset = (l_tmp.offset).wrapping_sub(1);
            loop {
                mas_descend(&mut l_tmp);
                l_tmp.offset = mas_data_end(&mut l_tmp);
                depth = depth.wrapping_sub(1);
                if !(depth != 0) {
                    break;
                }
            }
            l_tmp.end = l_tmp.offset;
            *nneighbour = l_tmp;
            return;
        }
        if mte_is_root(r_tmp.node) {
            break;
        }
    }
    ({
        let mut __ret_warn_on: core::ffi::c_int = (1 as core::ffi::c_int != 0)
            as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    });
}
#[inline]
unsafe extern "C" fn mas_topiary_node(
    mut mas: *mut ma_state,
    mut tmp_mas: *mut ma_state,
    mut in_rcu: bool,
) {
    let mut tmp: *mut maple_node = 0 as *mut maple_node;
    let mut enode: *mut maple_enode = 0 as *mut maple_enode;
    if mas_is_none(tmp_mas) {
        return;
    }
    enode = (*tmp_mas).node;
    tmp = mte_to_node(enode);
    mte_set_node_dead(enode);
    ma_free_rcu(tmp);
}
#[inline]
#[export_name = "mas_topiary_replace"]
unsafe extern "C" fn mas_topiary_replace(
    mut mas: *mut ma_state,
    mut old_enode: *mut maple_enode,
    mut new_height: core::ffi::c_uchar,
) {
    let mut tmp: [ma_state; 3] = [ma_state {
        tree: 0 as *mut maple_tree,
        index: 0,
        last: 0,
        node: 0 as *mut maple_enode,
        min: 0,
        max: 0,
        sheaf: 0 as *mut slab_sheaf,
        alloc: 0 as *mut maple_node,
        node_request: 0,
        status: ma_active,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: wr_invalid,
    }; 3];
    let mut tmp_next: [ma_state; 3] = [ma_state {
        tree: 0 as *mut maple_tree,
        index: 0,
        last: 0,
        node: 0 as *mut maple_enode,
        min: 0,
        max: 0,
        sheaf: 0 as *mut slab_sheaf,
        alloc: 0 as *mut maple_node,
        node_request: 0,
        status: ma_active,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: wr_invalid,
    }; 3];
    let mut subtrees: ma_topiary = {
        let mut init = ma_topiary {
            head: 0 as *mut maple_enode,
            tail: 0 as *mut maple_enode,
            mtree: (*mas).tree,
        };
        init
    };
    let mut in_rcu: bool = false;
    let mut i: core::ffi::c_int = 0;
    let mut n: core::ffi::c_int = 0;
    mas_put_in_tree(mas, old_enode, new_height as core::ffi::c_char);
    *tmp.get_unchecked_mut(0 as core::ffi::c_int as usize) = *mas;
    tmp.get_unchecked_mut(0 as core::ffi::c_int as usize).offset = 0 as core::ffi::c_uchar;
    tmp.get_unchecked_mut(1 as core::ffi::c_int as usize).status = ma_none;
    tmp.get_unchecked_mut(2 as core::ffi::c_int as usize).status = ma_none;
    while !mte_is_leaf(tmp.get_unchecked_mut(0 as core::ffi::c_int as usize).node) {
        n = 0 as core::ffi::c_int;
        i = 0 as core::ffi::c_int;
        while i < 3 as core::ffi::c_int {
            if !mas_is_none(&mut *tmp.as_mut_ptr().offset(i as isize)) {
                while n < 3 as core::ffi::c_int {
                    if !mas_find_child(
                        &mut *tmp.as_mut_ptr().offset(i as isize),
                        &mut *tmp_next.as_mut_ptr().offset(n as isize),
                    ) {
                        break;
                    }
                    n = n.wrapping_add(1);
                }
                mas_adopt_children(
                    &mut *tmp.as_mut_ptr().offset(i as isize),
                    tmp.get_unchecked_mut(i as usize).node,
                );
            }
            i = i.wrapping_add(1);
        }
        if ({
            let mut __ret_warn_on: core::ffi::c_int = (n == 0 as core::ffi::c_int)
                as core::ffi::c_int;
            (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
        }) != 0
        {
            break;
        }
        while n < 3 as core::ffi::c_int {
            let fresh6 = n;
            n = n + 1;
            tmp_next.get_unchecked_mut(fresh6 as usize).status = ma_none;
        }
        i = 0 as core::ffi::c_int;
        while i < 3 as core::ffi::c_int {
            *tmp.get_unchecked_mut(i as usize) = *tmp_next.get_unchecked_mut(i as usize);
            i = i.wrapping_add(1);
        }
    }
    if mte_is_leaf(old_enode) {
        return mas_free(mas, old_enode);
    }
    *tmp.get_unchecked_mut(0 as core::ffi::c_int as usize) = *mas;
    tmp.get_unchecked_mut(0 as core::ffi::c_int as usize).offset = 0 as core::ffi::c_uchar;
    tmp.get_unchecked_mut(0 as core::ffi::c_int as usize).node = old_enode;
    tmp.get_unchecked_mut(1 as core::ffi::c_int as usize).status = ma_none;
    tmp.get_unchecked_mut(2 as core::ffi::c_int as usize).status = ma_none;
    in_rcu = mt_in_rcu((*mas).tree);
    loop {
        n = 0 as core::ffi::c_int;
        i = 0 as core::ffi::c_int;
        while i < 3 as core::ffi::c_int {
            if !mas_is_none(&mut *tmp.as_mut_ptr().offset(i as isize)) {
                while n < 3 as core::ffi::c_int {
                    if !mas_find_child(
                        &mut *tmp.as_mut_ptr().offset(i as isize),
                        &mut *tmp_next.as_mut_ptr().offset(n as isize),
                    ) {
                        break;
                    }
                    if tmp_next.get_unchecked_mut(n as usize).min >= (*tmp_next.as_mut_ptr()).index
                        && tmp_next.get_unchecked_mut(n as usize).max <= (*tmp_next.as_mut_ptr()).last
                    {
                        mat_add(&mut subtrees, tmp_next.get_unchecked_mut(n as usize).node);
                        tmp_next.get_unchecked_mut(n as usize).status = ma_none;
                    } else {
                        n = n.wrapping_add(1);
                    }
                }
            }
            i = i.wrapping_add(1);
        }
        if ({
            let mut __ret_warn_on: core::ffi::c_int = (n == 0 as core::ffi::c_int)
                as core::ffi::c_int;
            (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
        }) != 0
        {
            break;
        }
        while n < 3 as core::ffi::c_int {
            let fresh7 = n;
            n = n + 1;
            tmp_next.get_unchecked_mut(fresh7 as usize).status = ma_none;
        }
        i = 0 as core::ffi::c_int;
        while i < 3 as core::ffi::c_int {
            mas_topiary_node(mas, &mut *tmp.as_mut_ptr().offset(i as isize), in_rcu);
            *tmp.get_unchecked_mut(i as usize) = *tmp_next.get_unchecked_mut(i as usize);
            i = i.wrapping_add(1);
        }
        if mte_is_leaf(tmp.get_unchecked_mut(0 as core::ffi::c_int as usize).node) {
            break;
        }
    }
    i = 0 as core::ffi::c_int;
    while i < 3 as core::ffi::c_int {
        mas_topiary_node(mas, &mut *tmp.as_mut_ptr().offset(i as isize), in_rcu);
        i = i.wrapping_add(1);
    }
    mas_mat_destroy(mas, &mut subtrees);
}
#[inline]
unsafe extern "C" fn node_copy(
    mut mas: *mut ma_state,
    mut src: *mut maple_node,
    mut start: core::ffi::c_uchar,
    mut size: core::ffi::c_uchar,
    mut s_max: core::ffi::c_ulong,
    mut s_mt: maple_type,
    mut dst: *mut maple_node,
    mut d_start: core::ffi::c_uchar,
    mut d_mt: maple_type,
) -> core::ffi::c_ulong {
    let mut s_pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut d_pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut s_slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut d_slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut s_gaps: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut d_gaps: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut d_max: core::ffi::c_ulong = 0;
    d_slots = (ma_slots(dst, d_mt)).offset(d_start as core::ffi::c_int as isize);
    d_pivots = (ma_pivots(dst, d_mt)).offset(d_start as core::ffi::c_int as isize);
    s_slots = (ma_slots(src, s_mt)).offset(start as core::ffi::c_int as isize);
    s_pivots = (ma_pivots(src, s_mt)).offset(start as core::ffi::c_int as isize);
    mtc2r_memcpy(
        d_slots as *mut core::ffi::c_void,
        s_slots as *const core::ffi::c_void,
        (size as size_t)
            .wrapping_mul(::core::mem::size_of::<*mut core::ffi::c_void>() as size_t),
    );
    if !ma_is_leaf(d_mt)
        && s_mt as core::ffi::c_uint
            == maple_copy as core::ffi::c_int as core::ffi::c_uint
    {
        mas_set_parent_slots(mas, mt_mk_node(dst, d_mt), d_slots, d_start, size);
    }
    d_gaps = ma_gaps(dst, d_mt);
    if !d_gaps.is_null() {
        s_gaps = (ma_gaps(src, s_mt)).offset(start as core::ffi::c_int as isize);
        d_gaps = d_gaps.offset(d_start as core::ffi::c_int as isize);
        mtc2r_memcpy(
            d_gaps as *mut core::ffi::c_void,
            s_gaps as *const core::ffi::c_void,
            (size as size_t)
                .wrapping_mul(::core::mem::size_of::<core::ffi::c_ulong>() as size_t),
        );
    }
    if (start as core::ffi::c_int + size as core::ffi::c_int - 1 as core::ffi::c_int)
        < *mt_pivots.as_ptr().add(s_mt as usize) as core::ffi::c_int
    {
        d_max = *s_pivots
            .offset((size as core::ffi::c_int - 1 as core::ffi::c_int) as isize);
    } else {
        d_max = s_max;
    }
    if d_start as core::ffi::c_int + size as core::ffi::c_int
        <= *mt_pivots.as_ptr().add(d_mt as usize) as core::ffi::c_int
    {
        *d_pivots.offset((size as core::ffi::c_int - 1 as core::ffi::c_int) as isize) = d_max;
    }
    size = size.wrapping_sub(1);
    if size != 0 {
        mtc2r_memcpy(
            d_pivots as *mut core::ffi::c_void,
            s_pivots as *const core::ffi::c_void,
            (size as size_t)
                .wrapping_mul(::core::mem::size_of::<core::ffi::c_ulong>() as size_t),
        );
    }
    return d_max;
}
#[inline]
#[export_name = "node_finalise"]
unsafe extern "C" fn node_finalise(
    mut node: *mut maple_node,
    mut mt: maple_type,
    mut end: core::ffi::c_uchar,
) {
    let mut max_end: core::ffi::c_uchar = *mt_slots.as_ptr().add(mt as usize);
    let mut size: core::ffi::c_uchar = 0;
    let mut gaps: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut gap_slot: core::ffi::c_uchar = 0;
    gaps = ma_gaps(node, mt);
    if (end as core::ffi::c_int) < max_end as core::ffi::c_int - 1 as core::ffi::c_int {
        size = (max_end as core::ffi::c_int - end as core::ffi::c_int)
            as core::ffi::c_uchar;
        mtc2r_memset(
            (ma_slots(node, mt)).offset(end as core::ffi::c_int as isize)
                as *mut core::ffi::c_void,
            0 as core::ffi::c_int,
            (size as size_t)
                .wrapping_mul(::core::mem::size_of::<*mut core::ffi::c_void>() as size_t),
        );
        if !gaps.is_null() {
            mtc2r_memset(
                gaps.offset(end as core::ffi::c_int as isize) as *mut core::ffi::c_void,
                0 as core::ffi::c_int,
                (size as size_t)
                    .wrapping_mul(::core::mem::size_of::<core::ffi::c_ulong>() as size_t),
            );
        }
        size = size.wrapping_sub(1);
        if size != 0 {
            mtc2r_memset(
                (ma_pivots(node, mt)).offset(end as core::ffi::c_int as isize)
                    as *mut core::ffi::c_void,
                0 as core::ffi::c_int,
                (size as size_t)
                    .wrapping_mul(::core::mem::size_of::<core::ffi::c_ulong>() as size_t),
            );
        }
    }
    gap_slot = 0 as core::ffi::c_uchar;
    if !gaps.is_null() && !ma_is_leaf(mt) {
        let mut max_gap: core::ffi::c_ulong = 0;
        max_gap = 0 as core::ffi::c_ulong;
        let mut i: core::ffi::c_int = 0 as core::ffi::c_int;
        while i <= end as core::ffi::c_int {
            if *gaps.offset(i as isize) > max_gap {
                gap_slot = i as core::ffi::c_uchar;
                max_gap = *gaps.offset(i as isize);
            }
            i = i.wrapping_add(1);
        }
    }
    if mt as core::ffi::c_uint
        == maple_arange_64 as core::ffi::c_int as core::ffi::c_uint
    {
        ma_set_meta(
            node,
            mt,
            gap_slot,
            (end as core::ffi::c_int - 1 as core::ffi::c_int) as core::ffi::c_uchar,
        );
    } else if end as core::ffi::c_int
        <= max_end as core::ffi::c_int - 1 as core::ffi::c_int
    {
        ma_set_meta(
            node,
            mt,
            gap_slot,
            (end as core::ffi::c_int - 1 as core::ffi::c_int) as core::ffi::c_uchar,
        );
    }
}
#[inline]
#[export_name = "mtree_range_walk"]
unsafe extern "C" fn mtree_range_walk(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    let mut current_block: u64;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut offset: core::ffi::c_uchar = 0;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut next: *mut maple_enode = 0 as *mut maple_enode;
    let mut last: *mut maple_enode = 0 as *mut maple_enode;
    let mut type_0: maple_type = maple_dense;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut end: core::ffi::c_uchar = 0;
    let mut max: core::ffi::c_ulong = 0;
    let mut min: core::ffi::c_ulong = 0;
    let mut prev_max: core::ffi::c_ulong = 0;
    let mut prev_min: core::ffi::c_ulong = 0;
    next = (*mas).node;
    min = (*mas).min;
    max = (*mas).max;
    loop {
        last = next;
        node = mte_to_node(next);
        type_0 = mte_node_type(next);
        pivots = ma_pivots(node, type_0);
        end = ma_data_end(node, type_0, pivots, max);
        prev_min = min;
        prev_max = max;
        if *pivots.offset(0 as core::ffi::c_int as isize) >= (*mas).index {
            offset = 0 as core::ffi::c_uchar;
            max = *pivots.offset(0 as core::ffi::c_int as isize);
        } else {
            offset = 1 as core::ffi::c_uchar;
            while (offset as core::ffi::c_int) < end as core::ffi::c_int {
                if *pivots.offset(offset as isize) >= (*mas).index {
                    max = *pivots.offset(offset as isize);
                    break;
                } else {
                    offset = offset.wrapping_add(1);
                }
            }
            min = (*pivots
                .offset((offset as core::ffi::c_int - 1 as core::ffi::c_int) as isize))
                .wrapping_add(1 as core::ffi::c_ulong);
        }
        slots = ma_slots(node, type_0);
        next = mt_slot((*mas).tree, slots, offset) as *mut maple_enode;
        if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
            current_block = 312020528144390395;
            break;
        }
        if ma_is_leaf(type_0) {
            current_block = 5783071609795492627;
            break;
        }
    }
    match current_block {
        312020528144390395 => {
            mas_reset(mas);
            return NULL;
        }
        _ => {
            (*mas).end = end;
            (*mas).offset = offset;
            (*mas).index = min;
            (*mas).last = max;
            (*mas).min = prev_min;
            (*mas).max = prev_max;
            (*mas).node = last;
            return next as *mut core::ffi::c_void;
        }
    };
}
#[inline]
#[export_name = "mas_wmb_replace"]
unsafe extern "C" fn mas_wmb_replace(mut mas: *mut ma_state, mut cp: *mut maple_copy) {
    let mut old_enode: *mut maple_enode = 0 as *mut maple_enode;
    old_enode = (*mas).node;
    (*mas).node = mt_slot_locked(
        (*mas).tree,
        ((*cp).slot).as_mut_ptr(),
        0 as core::ffi::c_uchar,
    ) as *mut maple_enode;
    mas_topiary_replace(mas, old_enode, (*cp).height);
    if mt_is_alloc((*mas).tree) as core::ffi::c_int != 0 && !mte_is_root((*mas).node) {
        mas_update_gap_known(mas, *(*cp).gap.get_unchecked_mut(0 as core::ffi::c_int as usize));
    }
    mtree_range_walk(mas);
}
#[inline]
#[export_name = "cp_leaf_init"]
unsafe extern "C" fn cp_leaf_init(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
) {
    let mut end: core::ffi::c_uchar = 0 as core::ffi::c_uchar;
    (*cp).height = 1 as core::ffi::c_uchar;
    if (*l_wr_mas).r_min < (*mas).index {
        end = end.wrapping_add(1);
        mtc2r_rcu_init(
            &mut *((*cp).slot).as_mut_ptr().offset(0 as core::ffi::c_int as isize)
                as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
            (*l_wr_mas).content as core::ffi::c_ulong,
        );
        *(*cp).c2rust_unnamed.pivot.get_unchecked_mut(0 as core::ffi::c_int as usize) = ((*mas).index)
            .wrapping_sub(1 as core::ffi::c_ulong);
    }
    mtc2r_rcu_init(
        &mut *((*cp).slot).as_mut_ptr().offset(end as isize)
            as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
        (*l_wr_mas).entry as core::ffi::c_ulong,
    );
    *(*cp).c2rust_unnamed.pivot.get_unchecked_mut(end as usize) = (*mas).last;
    if (*r_wr_mas).end_piv > (*mas).last {
        end = end.wrapping_add(1);
        mtc2r_rcu_init(
            &mut *((*cp).slot).as_mut_ptr().offset(end as isize)
                as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
            *((*r_wr_mas).slots).offset((*r_wr_mas).offset_end as isize)
                as core::ffi::c_ulong,
        );
        *(*cp).c2rust_unnamed.pivot.get_unchecked_mut(end as usize) = (*r_wr_mas).end_piv;
    }
    (*cp).min = (*l_wr_mas).r_min;
    (*cp).c2rust_unnamed.c2rust_unnamed.max = *(*cp).c2rust_unnamed.pivot.get_unchecked_mut(end as usize);
    (*cp).end = end;
}
#[inline]
unsafe extern "C" fn cp_data_calc(
    mut cp: *mut maple_copy,
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
) {
    (*cp).data = (*(*l_wr_mas).mas).offset;
    (*cp).data = ((*cp).data as core::ffi::c_int
        + ((*cp).end as core::ffi::c_int + 1 as core::ffi::c_int)) as core::ffi::c_uchar;
    (*cp).data = ((*cp).data as core::ffi::c_int
        + ((*(*r_wr_mas).mas).end as core::ffi::c_int
            - (*r_wr_mas).offset_end as core::ffi::c_int)) as core::ffi::c_uchar;
}
unsafe extern "C" fn data_fits(
    mut sib: *mut ma_state,
    mut mas: *mut ma_state,
    mut cp: *mut maple_copy,
) -> bool {
    let mut new_data: core::ffi::c_uchar = 0;
    let mut type_0: maple_type = maple_dense;
    let mut space: core::ffi::c_uchar = 0;
    let mut end: core::ffi::c_uchar = 0;
    type_0 = mte_node_type((*mas).node);
    space = (2 as core::ffi::c_int * *mt_slots.as_ptr().add(type_0 as usize) as core::ffi::c_int)
        as core::ffi::c_uchar;
    end = (*sib).end;
    new_data = (end as core::ffi::c_int + 1 as core::ffi::c_int
        + (*cp).data as core::ffi::c_int) as core::ffi::c_uchar;
    if new_data as core::ffi::c_int > space as core::ffi::c_int {
        return false_0 != 0;
    }
    if (new_data as core::ffi::c_int) < space as core::ffi::c_int {
        return true_0 != 0;
    }
    return false_0 != 0;
}
#[inline]
#[export_name = "push_data_sib"]
unsafe extern "C" fn push_data_sib(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut sib: *mut ma_state,
    mut parent: *mut ma_state,
) {
    if !mte_is_root((*mas).node) {
        *sib = *parent;
        if (*sib).offset != 0 {
            (*sib).offset = ((*sib).offset).wrapping_sub(1);
            mas_descend(sib);
            (*sib).end = mas_data_end(sib);
            if data_fits(sib, mas, cp) {
                return;
            }
            *sib = *parent;
        }
        if !((*sib).offset as core::ffi::c_int >= (*sib).end as core::ffi::c_int) {
            (*sib).offset = ((*sib).offset).wrapping_add(1);
            mas_descend(sib);
            (*sib).end = mas_data_end(sib);
            if data_fits(sib, mas, cp) {
                return;
            }
        }
    }
    (*sib).end = 0 as core::ffi::c_uchar;
}
#[inline]
unsafe extern "C" fn rebalance_data(
    mut cp: *mut maple_copy,
    mut wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
    mut parent: *mut ma_state,
) {
    let mut current_block: u64;
    cp_data_calc(cp, wr_mas, wr_mas);
    (*sib).end = 0 as core::ffi::c_uchar;
    if (*cp).data as core::ffi::c_int
        > *mt_slots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
    {
        push_data_sib(cp, (*wr_mas).mas, sib, parent);
        if (*sib).end != 0 {
            current_block = 1519915534888145405;
        } else {
            current_block = 7815301370352969686;
        }
    } else if (*cp).data as core::ffi::c_int
        <= *mt_min_slots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
    {
        if (*(*wr_mas).mas).min != 0 as core::ffi::c_ulong
            || (*(*wr_mas).mas).max != ULONG_MAX
        {
            rebalance_sib(parent, sib);
            current_block = 1519915534888145405;
        } else {
            current_block = 7815301370352969686;
        }
    } else {
        current_block = 7815301370352969686;
    }
    match current_block {
        7815301370352969686 => return,
        _ => {
            (*cp).data = ((*cp).data as core::ffi::c_int
                + ((*sib).end as core::ffi::c_int + 1 as core::ffi::c_int))
                as core::ffi::c_uchar;
            return;
        }
    };
}
#[inline]
unsafe extern "C" fn spanning_data(
    mut cp: *mut maple_copy,
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
) {
    cp_data_calc(cp, l_wr_mas, r_wr_mas);
    if ((*(*l_wr_mas).mas).min != 0 as core::ffi::c_ulong
        || (*(*r_wr_mas).mas).max != ULONG_MAX)
        && (*cp).data as core::ffi::c_int
            <= *mt_min_slots.as_ptr().add((*l_wr_mas).type_0 as usize) as core::ffi::c_int
    {
        spanning_sib(l_wr_mas, r_wr_mas, sib);
        (*cp).data = ((*cp).data as core::ffi::c_int
            + ((*sib).end as core::ffi::c_int + 1 as core::ffi::c_int))
            as core::ffi::c_uchar;
    } else {
        (*sib).end = 0 as core::ffi::c_uchar;
    };
}
#[inline]
#[export_name = "dst_setup"]
unsafe extern "C" fn dst_setup(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut mt: maple_type,
) {
    let mut current_block: u64;
    if (*cp).data as core::ffi::c_int <= *mt_slots.as_ptr().add(mt as usize) as core::ffi::c_int {
        (*cp).split = ((*cp).data as core::ffi::c_int - 1 as core::ffi::c_int)
            as core::ffi::c_uchar;
        (*cp).d_count = 1 as core::ffi::c_uchar;
    } else {
        (*cp).split = (((*cp).data as core::ffi::c_int - 1 as core::ffi::c_int)
            / 2 as core::ffi::c_int) as core::ffi::c_uchar;
        (*cp).d_count = 2 as core::ffi::c_uchar;
        if !(((*cp).data as core::ffi::c_int)
            < *mt_slots.as_ptr().add(mt as usize) as core::ffi::c_int * 2 as core::ffi::c_int)
        {
            if (*cp).data as core::ffi::c_int
                == *mt_slots.as_ptr().add(mt as usize) as core::ffi::c_int * 2 as core::ffi::c_int
            {
                let mut off: core::ffi::c_uchar = 0;
                let mut s: core::ffi::c_uchar = 0;
                if !ma_is_leaf(mt) {
                    current_block = 13392584244972764774;
                } else {
                    off = (*cp).split;
                    s = 0 as core::ffi::c_uchar;
                    while (s as core::ffi::c_int) < (*cp).s_count as core::ffi::c_int {
                        let mut s_off: core::ffi::c_uchar = 0;
                        s_off = ((*cp).src.get_unchecked_mut(s as usize).end as core::ffi::c_int
                            - (*cp).src.get_unchecked_mut(s as usize).start as core::ffi::c_int)
                            as core::ffi::c_uchar;
                        if s_off as core::ffi::c_int >= off as core::ffi::c_int {
                            break;
                        }
                        s_off = s_off.wrapping_add(1);
                        off = (off as core::ffi::c_int - s_off as core::ffi::c_int)
                            as core::ffi::c_uchar;
                        s = s.wrapping_add(1);
                    }
                    off = (off as core::ffi::c_int
                        + (*cp).src.get_unchecked_mut(s as usize).start as core::ffi::c_int)
                        as core::ffi::c_uchar;
                    if !(*(ma_slots(
                        (*cp).src.get_unchecked_mut(s as usize).node,
                        (*cp).src.get_unchecked_mut(s as usize).mt,
                    ))
                        .offset(off as isize))
                        .is_null()
                    {
                        current_block = 13392584244972764774;
                    } else {
                        (*cp).split = ((*cp).split).wrapping_add(1);
                        if ((*cp).split as core::ffi::c_int)
                            < *mt_slots.as_ptr().add(mt as usize) as core::ffi::c_int
                        {
                            current_block = 13392584244972764774;
                        } else {
                            (*cp).split = ((*cp).split as core::ffi::c_int
                                - 2 as core::ffi::c_int) as core::ffi::c_uchar;
                            if ((*cp).data as core::ffi::c_int - 2 as core::ffi::c_int
                                - (*cp).split as core::ffi::c_int)
                                < *mt_slots.as_ptr().add(mt as usize) as core::ffi::c_int
                            {
                                current_block = 13392584244972764774;
                            } else {
                                current_block = 13242334135786603907;
                            }
                        }
                    }
                }
            } else {
                current_block = 13242334135786603907;
            }
            match current_block {
                13392584244972764774 => {}
                _ => {
                    (*cp).split = (((*cp).data as core::ffi::c_int
                        + 2 as core::ffi::c_int) / 3 as core::ffi::c_int)
                        as core::ffi::c_uchar;
                    (*cp).d_count = 3 as core::ffi::c_uchar;
                }
            }
        }
    }
    let mut i: core::ffi::c_int = 0 as core::ffi::c_int;
    while i < (*cp).d_count as core::ffi::c_int {
        (*cp).dst.get_unchecked_mut(i as usize).mt = mt;
        (*cp).dst.get_unchecked_mut(i as usize).node = mas_pop_node(mas) as *mut maple_node;
        i = i.wrapping_add(1);
    }
}
#[inline]
unsafe extern "C" fn append_mas_cp(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut start: core::ffi::c_uchar,
    mut end: core::ffi::c_uchar,
) {
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut mt: maple_type = maple_dense;
    let mut count: core::ffi::c_uchar = 0;
    count = (*cp).s_count;
    node = mas_mn(mas);
    mt = mte_node_type((*mas).node);
    (*cp).src.get_unchecked_mut(count as usize).node = node;
    (*cp).src.get_unchecked_mut(count as usize).mt = mt;
    if (*mas).end as core::ffi::c_int <= end as core::ffi::c_int {
        (*cp).src.get_unchecked_mut(count as usize).max = (*mas).max;
    } else {
        (*cp).src.get_unchecked_mut(count as usize).max = *(ma_pivots(node, mt)).offset(end as isize);
    }
    (*cp).src.get_unchecked_mut(count as usize).start = start;
    (*cp).src.get_unchecked_mut(count as usize).end = end;
    (*cp).s_count = ((*cp).s_count).wrapping_add(1);
}
#[inline]
#[export_name = "append_wr_mas_cp"]
unsafe extern "C" fn append_wr_mas_cp(
    mut cp: *mut maple_copy,
    mut wr_mas: *mut ma_wr_state,
    mut start: core::ffi::c_uchar,
    mut end: core::ffi::c_uchar,
) {
    let mut count: core::ffi::c_uchar = 0;
    count = (*cp).s_count;
    (*cp).src.get_unchecked_mut(count as usize).node = (*wr_mas).node;
    (*cp).src.get_unchecked_mut(count as usize).mt = (*wr_mas).type_0;
    if (*(*wr_mas).mas).end as core::ffi::c_int <= end as core::ffi::c_int {
        (*cp).src.get_unchecked_mut(count as usize).max = (*(*wr_mas).mas).max;
    } else {
        (*cp).src.get_unchecked_mut(count as usize).max = *((*wr_mas).pivots).offset(end as isize);
    }
    (*cp).src.get_unchecked_mut(count as usize).start = start;
    (*cp).src.get_unchecked_mut(count as usize).end = end;
    (*cp).s_count = ((*cp).s_count).wrapping_add(1);
}
#[inline]
unsafe extern "C" fn init_cp_src(mut cp: *mut maple_copy) {
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).node = cp as *mut maple_node;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).mt = maple_copy;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).max = (*cp).c2rust_unnamed.c2rust_unnamed.max;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).start = 0 as core::ffi::c_uchar;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).end = (*cp).end;
    (*cp).s_count = ((*cp).s_count).wrapping_add(1);
}
#[inline]
#[export_name = "multi_src_setup"]
unsafe extern "C" fn multi_src_setup(
    mut cp: *mut maple_copy,
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
) {
    (*cp).s_count = 0 as core::ffi::c_uchar;
    if (*sib).end as core::ffi::c_int != 0 && (*sib).max < (*(*l_wr_mas).mas).min {
        append_mas_cp(cp, sib, 0 as core::ffi::c_uchar, (*sib).end);
    }
    if (*(*l_wr_mas).mas).offset != 0 {
        let mut off: core::ffi::c_uchar = ((*(*l_wr_mas).mas).offset as core::ffi::c_int
            - 1 as core::ffi::c_int) as core::ffi::c_uchar;
        append_wr_mas_cp(cp, l_wr_mas, 0 as core::ffi::c_uchar, off);
        (*cp)
            .src.get_unchecked_mut(((*cp).s_count as core::ffi::c_int - 1 as core::ffi::c_int) as usize)
            .max = ((*cp).min).wrapping_sub(1 as core::ffi::c_ulong);
    }
    init_cp_src(cp);
    if (*(*r_wr_mas).mas).end as core::ffi::c_int
        != (*r_wr_mas).offset_end as core::ffi::c_int
    {
        append_wr_mas_cp(
            cp,
            r_wr_mas,
            ((*r_wr_mas).offset_end as core::ffi::c_int + 1 as core::ffi::c_int)
                as core::ffi::c_uchar,
            (*(*r_wr_mas).mas).end,
        );
    }
    if (*sib).end as core::ffi::c_int != 0 && (*sib).min > (*(*r_wr_mas).mas).max {
        append_mas_cp(cp, sib, 0 as core::ffi::c_uchar, (*sib).end);
    }
}
#[inline]
unsafe extern "C" fn cp_data_write(mut cp: *mut maple_copy, mut mas: *mut ma_state) {
    let mut dst: *mut maple_node = 0 as *mut maple_node;
    let mut src: *mut maple_node = 0 as *mut maple_node;
    let mut s: core::ffi::c_uchar = 0;
    let mut d: core::ffi::c_uchar = 0;
    let mut dst_offset: core::ffi::c_uchar = 0;
    let mut data_offset: core::ffi::c_uchar = 0;
    let mut src_end: core::ffi::c_uchar = 0;
    let mut s_offset: core::ffi::c_uchar = 0;
    let mut split: core::ffi::c_uchar = 0;
    let mut s_max: core::ffi::c_ulong = 0;
    let mut d_max: core::ffi::c_ulong = 0;
    let mut dst_size: core::ffi::c_uchar = 0;
    let mut s_mt: maple_type = maple_dense;
    let mut d_mt: maple_type = maple_dense;
    data_offset = 0 as core::ffi::c_uchar;
    d = 0 as core::ffi::c_uchar;
    s = d;
    src = (*cp).src.get_unchecked_mut(s as usize).node;
    dst = (*cp).dst.get_unchecked_mut(d as usize).node as *mut maple_node;
    s_offset = (*cp).src.get_unchecked_mut(s as usize).start;
    src_end = (*cp).src.get_unchecked_mut(s as usize).end;
    split = (*cp).split;
    s_max = (*cp).src.get_unchecked_mut(s as usize).max;
    s_mt = (*cp).src.get_unchecked_mut(s as usize).mt;
    d_mt = (*cp).dst.get_unchecked_mut(d as usize).mt;
    loop {
        dst_offset = 0 as core::ffi::c_uchar;
        d_max = 0 as core::ffi::c_ulong;
        dst = (*cp).dst.get_unchecked_mut(d as usize).node as *mut maple_node;
        d_mt = (*cp).dst.get_unchecked_mut(d as usize).mt;
        dst_size = (split as core::ffi::c_int + 1 as core::ffi::c_int)
            as core::ffi::c_uchar;
        while dst_size != 0 {
            let mut size: core::ffi::c_uchar = 0;
            if (src_end as core::ffi::c_int - s_offset as core::ffi::c_int
                + 1 as core::ffi::c_int) < dst_size as core::ffi::c_int
            {
                size = (src_end as core::ffi::c_int - s_offset as core::ffi::c_int
                    + 1 as core::ffi::c_int) as core::ffi::c_uchar;
            } else {
                size = dst_size;
            }
            d_max = node_copy(
                mas,
                src,
                s_offset,
                size,
                s_max,
                s_mt,
                dst,
                dst_offset,
                d_mt,
            );
            dst_offset = (dst_offset as core::ffi::c_int + size as core::ffi::c_int)
                as core::ffi::c_uchar;
            s_offset = (s_offset as core::ffi::c_int + size as core::ffi::c_int)
                as core::ffi::c_uchar;
            if s_offset as core::ffi::c_int > src_end as core::ffi::c_int {
                s = s.wrapping_add(1);
                if s as core::ffi::c_int >= (*cp).s_count as core::ffi::c_int {
                    (*cp).dst.get_unchecked_mut(d as usize).max = d_max;
                    node_finalise(dst, d_mt, dst_offset);
                    return;
                }
                src = (*cp).src.get_unchecked_mut(s as usize).node;
                s_offset = (*cp).src.get_unchecked_mut(s as usize).start;
                src_end = (*cp).src.get_unchecked_mut(s as usize).end;
                s_max = (*cp).src.get_unchecked_mut(s as usize).max;
                s_mt = (*cp).src.get_unchecked_mut(s as usize).mt;
            }
            dst_size = (dst_size as core::ffi::c_int - size as core::ffi::c_int)
                as core::ffi::c_uchar;
            data_offset = (data_offset as core::ffi::c_int + size as core::ffi::c_int)
                as core::ffi::c_uchar;
        }
        split = (*cp).split;
        (*cp).dst.get_unchecked_mut(d as usize).max = d_max;
        if (*cp).dst.get_unchecked_mut(d as usize).max != ULONG_MAX
            && (*(ma_slots(dst, d_mt))
                .offset(
                    (dst_offset as core::ffi::c_int - 1 as core::ffi::c_int) as isize,
                ))
                .is_null()
        {
            if s_offset as core::ffi::c_int
                == (*cp).src.get_unchecked_mut(s as usize).start as core::ffi::c_int
            {
                s = s.wrapping_sub(1);
                src = (*cp).src.get_unchecked_mut(s as usize).node;
                src_end = (*cp).src.get_unchecked_mut(s as usize).end;
                s_max = (*cp).src.get_unchecked_mut(s as usize).max;
                s_mt = (*cp).src.get_unchecked_mut(s as usize).mt;
                s_offset = src_end;
            } else {
                s_offset = s_offset.wrapping_sub(1);
            }
            split = split.wrapping_add(1);
            data_offset = data_offset.wrapping_sub(1);
            dst_offset = dst_offset.wrapping_sub(1);
            (*cp).dst.get_unchecked_mut(d as usize).max = *(ma_pivots(dst, d_mt))
                .offset(
                    (dst_offset as core::ffi::c_int - 1 as core::ffi::c_int) as isize,
                );
        }
        node_finalise(dst, d_mt, dst_offset);
        d = d.wrapping_add(1);
        if d as core::ffi::c_int
            == (*cp).d_count as core::ffi::c_int - 1 as core::ffi::c_int
        {
            split = ((*cp).data as core::ffi::c_int - data_offset as core::ffi::c_int)
                as core::ffi::c_uchar;
        }
        if d as core::ffi::c_int >= (*cp).d_count as core::ffi::c_int {
            ({
                let mut __ret_warn_on: core::ffi::c_int = ((data_offset
                    as core::ffi::c_int) < (*cp).data as core::ffi::c_int)
                    as core::ffi::c_int;
                (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
            });
            return;
        }
        if !(data_offset as core::ffi::c_int <= (*cp).data as core::ffi::c_int) {
            break;
        }
    };
}
#[inline]
#[export_name = "cp_dst_to_slots"]
unsafe extern "C" fn cp_dst_to_slots(
    mut cp: *mut maple_copy,
    mut min: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
    mut mas: *mut ma_state,
) {
    let mut d: core::ffi::c_uchar = 0;
    let mut slot_min: core::ffi::c_ulong = min;
    d = 0 as core::ffi::c_uchar;
    while (d as core::ffi::c_int) < (*cp).d_count as core::ffi::c_int {
        let mut mn: *mut maple_node = (*cp).dst.get_unchecked_mut(d as usize).node as *mut maple_node;
        let mut mt: maple_type = (*cp).dst.get_unchecked_mut(d as usize).mt;
        let mut slot_max: core::ffi::c_ulong = (*cp).dst.get_unchecked_mut(d as usize).max;
        ma_init_slot(&mut *((*cp).slot).as_mut_ptr().offset(d as isize), mn, mt);
        *(*cp).c2rust_unnamed.pivot.get_unchecked_mut(d as usize) = slot_max;
        if mt_is_alloc((*mas).tree) {
            if ma_is_leaf(mt) {
                *(*cp).gap.get_unchecked_mut(d as usize) = ma_leaf_max_gap(
                    mn,
                    mt,
                    slot_min,
                    slot_max,
                    ma_pivots(mn, mt),
                    ma_slots(mn, mt),
                );
            } else {
                let mut gaps: *mut core::ffi::c_ulong = ma_gaps(mn, mt);
                if !gaps.is_null() {
                    let mut gap_slot: core::ffi::c_uchar = 0;
                    gap_slot = ma_meta_gap(mn);
                    *(*cp).gap.get_unchecked_mut(d as usize) = *gaps.offset(gap_slot as isize);
                }
            }
        }
        slot_min = slot_max.wrapping_add(1 as core::ffi::c_ulong);
        d = d.wrapping_add(1);
    }
    (*cp).end = ((*cp).d_count as core::ffi::c_int - 1 as core::ffi::c_int)
        as core::ffi::c_uchar;
    (*cp).min = min;
    (*cp).c2rust_unnamed.c2rust_unnamed.max = max;
}
#[inline]
#[export_name = "cp_is_new_root"]
unsafe extern "C" fn cp_is_new_root(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
) -> bool {
    if (*cp).min != 0 || (*cp).c2rust_unnamed.c2rust_unnamed.max != ULONG_MAX {
        return false_0 != 0;
    }
    if (*cp).d_count as core::ffi::c_int != 1 as core::ffi::c_int {
        let mut mt: maple_type = maple_arange_64;
        if !mt_is_alloc((*mas).tree) {
            mt = maple_range_64;
        }
        (*cp).data = (*cp).d_count;
        (*cp).s_count = 0 as core::ffi::c_uchar;
        dst_setup(cp, mas, mt);
        init_cp_src(cp);
        node_copy(
            mas,
            (*cp).src.get_unchecked_mut(0 as core::ffi::c_int as usize).node,
            0 as core::ffi::c_uchar,
            (*cp).data,
            (*cp).c2rust_unnamed.c2rust_unnamed.max,
            maple_copy,
            (*cp).dst.get_unchecked_mut(0 as core::ffi::c_int as usize).node as *mut maple_node,
            0 as core::ffi::c_uchar,
            mt,
        );
        node_finalise(
            (*cp).dst.get_unchecked_mut(0 as core::ffi::c_int as usize).node as *mut maple_node,
            mt,
            ((*cp).end as core::ffi::c_int + 1 as core::ffi::c_int) as core::ffi::c_uchar,
        );
        ma_init_slot(
            &mut *((*cp).slot).as_mut_ptr().offset(0 as core::ffi::c_int as isize),
            (*cp).dst.get_unchecked_mut(0 as core::ffi::c_int as usize).node,
            mt,
        );
        (*cp).height = ((*cp).height).wrapping_add(1);
    }
    ({
        let mut __ret_warn_on: core::ffi::c_int = ((*cp)
            .dst.get_unchecked_mut(0 as core::ffi::c_int as usize)
            .node
            != mte_to_node(
                mt_slot_locked(
                    (*mas).tree,
                    ((*cp).slot).as_mut_ptr(),
                    0 as core::ffi::c_uchar,
                ) as *const maple_enode,
            )) as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    });
    (*(*cp).dst.get_unchecked_mut(0 as core::ffi::c_int as usize).node)
        .c2rust_unnamed
        .c2rust_unnamed
        .parent = ((*mas).tree as core::ffi::c_ulong | 1 as core::ffi::c_ulong)
        as *mut maple_pnode;
    (*mas).min = 0 as core::ffi::c_ulong;
    (*mas).max = ULONG_MAX;
    (*mas).depth = 0 as core::ffi::c_uchar;
    (*mas).node = mas_root_locked(mas) as *mut maple_enode;
    return true_0 != 0;
}
#[inline]
unsafe extern "C" fn cp_converged(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut sib: *mut ma_state,
) -> bool {
    if (*cp).d_count as core::ffi::c_int != 1 as core::ffi::c_int
        || (*sib).end as core::ffi::c_int != 0
    {
        return false_0 != 0;
    }
    (*(*cp).dst.get_unchecked_mut(0 as core::ffi::c_int as usize).node)
        .c2rust_unnamed
        .c2rust_unnamed
        .parent = (*mas_mn(mas)).c2rust_unnamed.c2rust_unnamed.parent;
    return true_0 != 0;
}
unsafe extern "C" fn spanning_ascend(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
) -> bool {
    if (*sib).end != 0 {
        if (*sib).max < (*(*l_wr_mas).mas).min {
            *(*l_wr_mas).mas = *sib;
        } else {
            *(*r_wr_mas).mas = *sib;
        }
    }
    cp_dst_to_slots(cp, (*(*l_wr_mas).mas).min, (*(*r_wr_mas).mas).max, mas);
    if cp_is_new_root(cp, mas) {
        return false_0 != 0;
    }
    if (*cp).d_count as core::ffi::c_int == 1 as core::ffi::c_int
        && (*(*l_wr_mas).mas).node == (*(*r_wr_mas).mas).node
    {
        (*(*cp).dst.get_unchecked_mut(0 as core::ffi::c_int as usize).node)
            .c2rust_unnamed
            .c2rust_unnamed
            .parent = (*mas_mn(mas)).c2rust_unnamed.c2rust_unnamed.parent;
        return false_0 != 0;
    }
    (*cp).height = ((*cp).height).wrapping_add(1);
    wr_mas_ascend(l_wr_mas);
    wr_mas_ascend(r_wr_mas);
    return true_0 != 0;
}
#[inline]
unsafe extern "C" fn copy_tree_location(
    mut src: *const ma_state,
    mut dst: *mut ma_state,
) {
    (*dst).node = (*src).node;
    (*dst).offset = (*src).offset;
    (*dst).min = (*src).min;
    (*dst).max = (*src).max;
    (*dst).end = (*src).end;
    (*dst).depth = (*src).depth;
}
#[inline]
unsafe extern "C" fn rebalance_ascend(
    mut cp: *mut maple_copy,
    mut wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
    mut parent: *mut ma_state,
) -> bool {
    let mut mas: *mut ma_state = 0 as *mut ma_state;
    let mut min: core::ffi::c_ulong = 0;
    let mut max: core::ffi::c_ulong = 0;
    mas = (*wr_mas).mas;
    if (*sib).end == 0 {
        min = (*mas).min;
        max = (*mas).max;
    } else if (*sib).min > (*mas).max {
        min = (*mas).min;
        max = (*sib).max;
        (*wr_mas).offset_end = ((*parent).offset as core::ffi::c_int
            + 1 as core::ffi::c_int) as core::ffi::c_uchar;
    } else {
        min = (*sib).min;
        max = (*mas).max;
        (*wr_mas).offset_end = (*parent).offset;
        (*parent).offset = ((*parent).offset).wrapping_sub(1);
    }
    cp_dst_to_slots(cp, min, max, mas);
    if cp_is_new_root(cp, mas) {
        return false_0 != 0;
    }
    if cp_converged(cp, mas, sib) {
        return false_0 != 0;
    }
    (*cp).height = ((*cp).height).wrapping_add(1);
    copy_tree_location(parent, mas);
    wr_mas_setup(wr_mas, mas);
    return true_0 != 0;
}
#[inline]
#[export_name = "mas_root_expand"]
unsafe extern "C" fn mas_root_expand(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
) {
    let mut contents: *mut core::ffi::c_void = mas_root_locked(mas);
    let mut type_0: maple_type = maple_leaf_64;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut slot: core::ffi::c_int = 0 as core::ffi::c_int;
    node = mas_pop_node(mas);
    pivots = ma_pivots(node, type_0);
    slots = ma_slots(node, type_0);
    (*node).c2rust_unnamed.c2rust_unnamed.parent = ((*mas).tree as core::ffi::c_ulong
        | 1 as core::ffi::c_ulong) as *mut maple_pnode;
    (*mas).node = mt_mk_node(node, type_0);
    (*mas).status = ma_active;
    if (*mas).index != 0 {
        if !contents.is_null() {
            mtc2r_rcu_store(
                &mut *slots.offset(slot as isize) as *mut *mut core::ffi::c_void
                    as *mut core::ffi::c_ulong,
                contents as core::ffi::c_ulong,
            );
            if ((*mas).index > 1 as core::ffi::c_ulong) as core::ffi::c_int
                as core::ffi::c_long != 0
            {
                slot = slot.wrapping_add(1);
            }
        }
        let fresh3 = slot;
        slot = slot + 1;
        *pivots.offset(fresh3 as isize) = ((*mas).index)
            .wrapping_sub(1 as core::ffi::c_ulong);
    }
    mtc2r_rcu_store(
        &mut *slots.offset(slot as isize) as *mut *mut core::ffi::c_void
            as *mut core::ffi::c_ulong,
        entry as core::ffi::c_ulong,
    );
    (*mas).offset = slot as core::ffi::c_uchar;
    *pivots.offset(slot as isize) = (*mas).last;
    if (*mas).last != ULONG_MAX {
        slot = slot.wrapping_add(1);
        *pivots.offset(slot as isize) = ULONG_MAX;
    }
    mt_set_height((*mas).tree, 1 as core::ffi::c_uchar);
    ma_set_meta(
        node,
        maple_leaf_64,
        0 as core::ffi::c_uchar,
        slot as core::ffi::c_uchar,
    );
    mtc2r_rcu_store(
        &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
            as *mut core::ffi::c_ulong,
        mte_mk_root((*mas).node) as core::ffi::c_ulong,
    );
}
#[inline]
unsafe extern "C" fn mas_store_root(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
) {
    if entry.is_null() {
        if (*mas).index == 0 {
            mtc2r_rcu_store(
                &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
                    as *mut core::ffi::c_ulong,
                0 as *mut core::ffi::c_void as core::ffi::c_ulong,
            );
        }
    } else if ((*mas).last != 0 as core::ffi::c_ulong
        || (*mas).index != 0 as core::ffi::c_ulong) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        mas_root_expand(mas, entry);
    } else if entry as core::ffi::c_ulong & 3 as core::ffi::c_ulong
        == 2 as core::ffi::c_ulong
    {
        mas_root_expand(mas, entry);
    } else {
        mtc2r_rcu_store(
            &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            entry as core::ffi::c_ulong,
        );
        (*mas).status = ma_start;
    };
}
unsafe extern "C" fn mas_is_span_wr(mut wr_mas: *mut ma_wr_state) -> bool {
    let mut max: core::ffi::c_ulong = (*wr_mas).r_max;
    let mut last: core::ffi::c_ulong = (*(*wr_mas).mas).last;
    let mut type_0: maple_type = (*wr_mas).type_0;
    let mut entry: *mut core::ffi::c_void = (*wr_mas).entry;
    if last < max {
        return false_0 != 0;
    }
    if ma_is_leaf(type_0) {
        max = (*(*wr_mas).mas).max;
        if last < max {
            return false_0 != 0;
        }
    }
    if last == max {
        if !entry.is_null() || last == ULONG_MAX {
            return false_0 != 0;
        }
    }
    return true_0 != 0;
}
#[inline]
#[export_name = "mas_wr_walk_descend"]
unsafe extern "C" fn mas_wr_walk_descend(mut wr_mas: *mut ma_wr_state) {
    (*wr_mas).type_0 = mte_node_type((*(*wr_mas).mas).node);
    mas_wr_node_walk(wr_mas);
    (*wr_mas).slots = ma_slots((*wr_mas).node, (*wr_mas).type_0);
}
#[inline]
unsafe extern "C" fn mas_wr_walk_traverse(mut wr_mas: *mut ma_wr_state) {
    (*(*wr_mas).mas).max = (*wr_mas).r_max;
    (*(*wr_mas).mas).min = (*wr_mas).r_min;
    (*(*wr_mas).mas).node = (*wr_mas).content as *mut maple_enode;
    (*(*wr_mas).mas).offset = 0 as core::ffi::c_uchar;
    (*(*wr_mas).mas).depth = ((*(*wr_mas).mas).depth).wrapping_add(1);
}
unsafe extern "C" fn mas_wr_walk(mut wr_mas: *mut ma_wr_state) -> bool {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    loop {
        mas_wr_walk_descend(wr_mas);
        if mas_is_span_wr(wr_mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            return false_0 != 0;
        }
        (*wr_mas).content = mas_slot_locked(mas, (*wr_mas).slots, (*mas).offset);
        if ma_is_leaf((*wr_mas).type_0) {
            return true_0 != 0;
        }
        if ((*mas).end as core::ffi::c_int)
            < *mt_slots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
                - 1 as core::ffi::c_int
        {
            (*wr_mas).vacant_height = ((*mas).depth as core::ffi::c_int
                + 1 as core::ffi::c_int) as core::ffi::c_uchar;
        }
        if ma_is_root(mas_mn(mas)) {
            if (*mas).end as core::ffi::c_int > 2 as core::ffi::c_int {
                (*wr_mas).sufficient_height = 1 as core::ffi::c_uchar;
            }
        } else if (*mas).end as core::ffi::c_int
            > *mt_min_slots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
                + 1 as core::ffi::c_int
        {
            (*wr_mas).sufficient_height = ((*mas).depth as core::ffi::c_int
                + 1 as core::ffi::c_int) as core::ffi::c_uchar;
        }
        mas_wr_walk_traverse(wr_mas);
    };
}
#[export_name = "mas_wr_walk_index"]
unsafe extern "C" fn mas_wr_walk_index(mut wr_mas: *mut ma_wr_state) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    loop {
        mas_wr_walk_descend(wr_mas);
        (*wr_mas).content = mas_slot_locked(mas, (*wr_mas).slots, (*mas).offset);
        if ma_is_leaf((*wr_mas).type_0) {
            return;
        }
        mas_wr_walk_traverse(wr_mas);
    };
}
#[inline]
unsafe extern "C" fn mas_extend_spanning_null(
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
) {
    let mut r_mas: *mut ma_state = (*r_wr_mas).mas;
    let mut l_mas: *mut ma_state = (*l_wr_mas).mas;
    let mut l_slot: core::ffi::c_uchar = 0;
    l_slot = (*l_mas).offset;
    if ((*l_wr_mas).content).is_null() {
        (*l_mas).index = (*l_wr_mas).r_min;
    }
    if (*l_mas).index == (*l_wr_mas).r_min
        && (l_slot as core::ffi::c_int != 0
            && (mas_slot_locked(
                l_mas,
                (*l_wr_mas).slots,
                (l_slot as core::ffi::c_int - 1 as core::ffi::c_int)
                    as core::ffi::c_uchar,
            ))
                .is_null())
    {
        if l_slot as core::ffi::c_int > 1 as core::ffi::c_int {
            (*l_mas).index = (*((*l_wr_mas).pivots)
                .offset((l_slot as core::ffi::c_int - 2 as core::ffi::c_int) as isize))
                .wrapping_add(1 as core::ffi::c_ulong);
        } else {
            (*l_mas).index = (*l_mas).min;
        }
        (*l_mas).offset = (l_slot as core::ffi::c_int - 1 as core::ffi::c_int)
            as core::ffi::c_uchar;
        (*l_wr_mas).r_min = (*l_mas).index;
    }
    if ((*r_wr_mas).content).is_null() {
        if (*r_mas).last < (*r_wr_mas).r_max {
            (*r_mas).last = (*r_wr_mas).r_max;
        }
        (*r_mas).offset = ((*r_mas).offset).wrapping_add(1);
    }
}
#[inline]
#[export_name = "mas_state_walk"]
unsafe extern "C" fn mas_state_walk(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    entry = mas_start(mas) as *mut core::ffi::c_void;
    if mas_is_none(mas) {
        return NULL;
    }
    if mas_is_ptr(mas) {
        return entry;
    }
    return mtree_range_walk(mas);
}
#[inline]
unsafe extern "C" fn mtree_lookup_walk(
    mut mas: *mut ma_state,
) -> *mut core::ffi::c_void {
    let mut current_block: u64;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut offset: core::ffi::c_uchar = 0;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut next: *mut maple_enode = 0 as *mut maple_enode;
    let mut type_0: maple_type = maple_dense;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut end: core::ffi::c_uchar = 0;
    next = (*mas).node;
    loop {
        node = mte_to_node(next);
        type_0 = mte_node_type(next);
        pivots = ma_pivots(node, type_0);
        end = *mt_pivots.as_ptr().add(type_0 as usize);
        offset = 0 as core::ffi::c_uchar;
        while !(*pivots.offset(offset as isize) >= (*mas).index) {
            offset = offset.wrapping_add(1);
            if !((offset as core::ffi::c_int) < end as core::ffi::c_int) {
                break;
            }
        }
        slots = ma_slots(node, type_0);
        next = mt_slot((*mas).tree, slots, offset) as *mut maple_enode;
        if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
            current_block = 15888610240120907021;
            break;
        }
        if ma_is_leaf(type_0) {
            current_block = 2979737022853876585;
            break;
        }
    }
    match current_block {
        2979737022853876585 => return next as *mut core::ffi::c_void,
        _ => {
            mas_reset(mas);
            return NULL;
        }
    };
}
#[inline]
#[export_name = "mas_new_root"]
unsafe extern "C" fn mas_new_root(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
) {
    let mut root: *mut maple_enode = mas_root_locked(mas) as *mut maple_enode;
    let mut type_0: maple_type = maple_leaf_64;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    ({
        let mut __ret_warn_on: core::ffi::c_int = ((*mas).index != 0
            || (*mas).last
                != (9223372036854775807 as core::ffi::c_ulong)
                    .wrapping_mul(2 as core::ffi::c_ulong)
                    .wrapping_add(1 as core::ffi::c_ulong)) as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    });
    if entry.is_null() {
        mt_set_height((*mas).tree, 0 as core::ffi::c_uchar);
        mtc2r_rcu_store(
            &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            entry as core::ffi::c_ulong,
        );
        (*mas).status = ma_start;
    } else {
        node = mas_pop_node(mas);
        pivots = ma_pivots(node, type_0);
        slots = ma_slots(node, type_0);
        (*node).c2rust_unnamed.c2rust_unnamed.parent = ((*mas).tree as core::ffi::c_ulong
            | 1 as core::ffi::c_ulong) as *mut maple_pnode;
        (*mas).node = mt_mk_node(node, type_0);
        (*mas).status = ma_active;
        mtc2r_rcu_store(
            &mut *slots.offset(0 as core::ffi::c_int as isize)
                as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
            entry as core::ffi::c_ulong,
        );
        *pivots.offset(0 as core::ffi::c_int as isize) = (*mas).last;
        mt_set_height((*mas).tree, 1 as core::ffi::c_uchar);
        mtc2r_rcu_store(
            &mut (*(*mas).tree).ma_root as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            mte_mk_root((*mas).node) as core::ffi::c_ulong,
        );
    }
    if xa_is_node(root as *const core::ffi::c_void) {
        mte_destroy_walk(root, (*mas).tree);
    }
}
#[export_name = "mas_wr_spanning_store"]
unsafe extern "C" fn mas_wr_spanning_store(mut wr_mas: *mut ma_wr_state) {
    let mut cp: maple_copy = maple_copy {
        dst: [C2RustUnnamed_8 {
            node: 0 as *mut maple_node,
            max: 0,
            mt: maple_dense,
        }; 3],
        src: [C2RustUnnamed_4 {
            node: 0 as *mut maple_node,
            max: 0,
            start: 0,
            end: 0,
            mt: maple_dense,
        }; 4],
        slot: [0 as *mut core::ffi::c_void; 3],
        gap: [0; 3],
        min: 0,
        c2rust_unnamed: C2RustUnnamed_2 { pivot: [0; 3] },
        end: 0,
        s_count: 0,
        d_count: 0,
        split: 0,
        data: 0,
        height: 0,
    };
    let mut mas: *mut ma_state = 0 as *mut ma_state;
    let mut sib: ma_state = ma_state {
        tree: 0 as *mut maple_tree,
        index: 0,
        last: 0,
        node: 0 as *mut maple_enode,
        min: 0,
        max: 0,
        sheaf: 0 as *mut slab_sheaf,
        alloc: 0 as *mut maple_node,
        node_request: 0,
        status: ma_active,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: wr_invalid,
    };
    let mut r_mas: ma_state = {
        let mut init = ma_state {
            tree: 0 as *mut maple_tree,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    let mut r_wr_mas: ma_wr_state = {
        let mut init = ma_wr_state {
            mas: &mut r_mas,
            node: 0 as *mut maple_node,
            r_min: 0,
            r_max: 0,
            type_0: maple_dense,
            offset_end: 0,
            pivots: 0 as *mut core::ffi::c_ulong,
            end_piv: 0,
            slots: 0 as *mut *mut core::ffi::c_void,
            entry: (*wr_mas).entry,
            content: NULL,
            vacant_height: 0 as core::ffi::c_uchar,
            sufficient_height: 0 as core::ffi::c_uchar,
        };
        init
    };
    mas = (*wr_mas).mas;
    if ((*mas).index == 0
        && (*mas).last
            == (9223372036854775807 as core::ffi::c_ulong)
                .wrapping_mul(2 as core::ffi::c_ulong)
                .wrapping_add(1 as core::ffi::c_ulong)) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return mas_new_root(mas, (*wr_mas).entry);
    }
    r_mas = *mas;
    if (r_mas.last).wrapping_add(1 as core::ffi::c_ulong) != 0 {
        r_mas.last = (r_mas.last).wrapping_add(1);
    }
    r_mas.index = r_mas.last;
    mas_wr_walk_index(&mut r_wr_mas);
    r_mas.index = (*mas).last;
    r_mas.last = r_mas.index;
    r_wr_mas.end_piv = r_wr_mas.r_max;
    mas_wr_walk_index(wr_mas);
    if ((*wr_mas).entry).is_null() {
        mas_extend_spanning_null(wr_mas, &mut r_wr_mas);
        (*mas).last = r_mas.last;
    }
    if (*mas).index == 0 && r_mas.last == ULONG_MAX {
        mas_set_range(mas, 0 as core::ffi::c_ulong, ULONG_MAX);
        return mas_new_root(mas, (*wr_mas).entry);
    }
    cp_leaf_init(&mut cp, mas, wr_mas, &mut r_wr_mas);
    loop {
        spanning_data(&mut cp, wr_mas, &mut r_wr_mas, &mut sib);
        multi_src_setup(&mut cp, wr_mas, &mut r_wr_mas, &mut sib);
        dst_setup(&mut cp, mas, (*wr_mas).type_0);
        cp_data_write(&mut cp, mas);
        if !spanning_ascend(&mut cp, mas, wr_mas, &mut r_wr_mas, &mut sib) {
            break;
        }
    }
    mas_wmb_replace(mas, &mut cp);
}
#[inline]
#[export_name = "mas_wr_node_store"]
unsafe extern "C" fn mas_wr_node_store(mut wr_mas: *mut ma_wr_state) {
    let mut dst_offset: core::ffi::c_uchar = 0;
    let mut offset_end: core::ffi::c_uchar = 0;
    let mut copy_size: core::ffi::c_uchar = 0;
    let mut node_pivots: core::ffi::c_uchar = 0;
    let mut node_slots: core::ffi::c_uchar = 0;
    let mut reuse: maple_node = maple_node {
        c2rust_unnamed: C2RustUnnamed_5 {
            c2rust_unnamed: C2RustUnnamed_7 {
                parent: 0 as *mut maple_pnode,
                slot: [0 as *mut core::ffi::c_void; 31],
            },
        },
    };
    let mut newnode: *mut maple_node = 0 as *mut maple_node;
    let mut dst_pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut dst_slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut new_end: core::ffi::c_uchar = 0;
    let mut mas: *mut ma_state = 0 as *mut ma_state;
    let mut in_rcu: bool = false;
    mas = (*wr_mas).mas;
    in_rcu = mt_in_rcu((*mas).tree);
    offset_end = (*wr_mas).offset_end;
    node_pivots = *mt_pivots.as_ptr().add((*wr_mas).type_0 as usize);
    node_slots = *mt_slots.as_ptr().add((*wr_mas).type_0 as usize);
    new_end = ((*mas).end as core::ffi::c_int + 1 as core::ffi::c_int
        - offset_end as core::ffi::c_int + (*mas).offset as core::ffi::c_int)
        as core::ffi::c_uchar;
    if (*mas).last == (*wr_mas).end_piv {
        offset_end = offset_end.wrapping_add(1);
        new_end = new_end.wrapping_sub(1);
    }
    if in_rcu {
        newnode = mas_pop_node(mas);
    } else {
        newnode = &mut reuse;
    }
    (*newnode).c2rust_unnamed.c2rust_unnamed.parent = (*mas_mn(mas))
        .c2rust_unnamed
        .c2rust_unnamed
        .parent;
    dst_pivots = ma_pivots(newnode, (*wr_mas).type_0);
    dst_slots = ma_slots(newnode, (*wr_mas).type_0);
    if (*mas).offset != 0 {
        mtc2r_memcpy(
            dst_pivots as *mut core::ffi::c_void,
            (*wr_mas).pivots as *const core::ffi::c_void,
            (::core::mem::size_of::<core::ffi::c_ulong>() as size_t)
                .wrapping_mul((*mas).offset as size_t),
        );
        mtc2r_memcpy(
            dst_slots as *mut core::ffi::c_void,
            (*wr_mas).slots as *const core::ffi::c_void,
            (::core::mem::size_of::<*mut core::ffi::c_void>() as size_t)
                .wrapping_mul((*mas).offset as size_t),
        );
    }
    if (*wr_mas).r_min < (*mas).index {
        mtc2r_rcu_store(
            &mut *dst_slots.offset((*mas).offset as isize) as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            (*wr_mas).content as core::ffi::c_ulong,
        );
        let fresh12 = (*mas).offset;
        (*mas).offset = ((*mas).offset).wrapping_add(1);
        *dst_pivots.offset(fresh12 as isize) = ((*mas).index)
            .wrapping_sub(1 as core::ffi::c_ulong);
        new_end = new_end.wrapping_add(1);
    }
    if ((*mas).offset as core::ffi::c_int) < node_pivots as core::ffi::c_int {
        *dst_pivots.offset((*mas).offset as isize) = (*mas).last;
    }
    mtc2r_rcu_store(
        &mut *dst_slots.offset((*mas).offset as isize) as *mut *mut core::ffi::c_void
            as *mut core::ffi::c_ulong,
        (*wr_mas).entry as core::ffi::c_ulong,
    );
    if !(offset_end as core::ffi::c_int > (*mas).end as core::ffi::c_int) {
        dst_offset = ((*mas).offset as core::ffi::c_int + 1 as core::ffi::c_int)
            as core::ffi::c_uchar;
        copy_size = ((*mas).end as core::ffi::c_int - offset_end as core::ffi::c_int
            + 1 as core::ffi::c_int) as core::ffi::c_uchar;
        mtc2r_memcpy(
            dst_slots.offset(dst_offset as core::ffi::c_int as isize)
                as *mut core::ffi::c_void,
            ((*wr_mas).slots).offset(offset_end as core::ffi::c_int as isize)
                as *const core::ffi::c_void,
            (::core::mem::size_of::<*mut core::ffi::c_void>() as size_t)
                .wrapping_mul(copy_size as size_t),
        );
        mtc2r_memcpy(
            dst_pivots.offset(dst_offset as core::ffi::c_int as isize)
                as *mut core::ffi::c_void,
            ((*wr_mas).pivots).offset(offset_end as core::ffi::c_int as isize)
                as *const core::ffi::c_void,
            (::core::mem::size_of::<core::ffi::c_ulong>() as size_t)
                .wrapping_mul(
                    (copy_size as core::ffi::c_int - 1 as core::ffi::c_int) as size_t,
                ),
        );
        if (new_end as core::ffi::c_int) < node_pivots as core::ffi::c_int {
            *dst_pivots.offset(new_end as isize) = (*mas).max;
        }
    }
    if !in_rcu
        && (new_end as core::ffi::c_int + 2 as core::ffi::c_int)
            < node_slots as core::ffi::c_int
    {
        let mut clear_from: core::ffi::c_uchar = (new_end as core::ffi::c_int
            + 1 as core::ffi::c_int) as core::ffi::c_uchar;
        mtc2r_memset(
            dst_slots.offset(clear_from as core::ffi::c_int as isize)
                as *mut core::ffi::c_void,
            0 as core::ffi::c_int,
            (::core::mem::size_of::<*mut core::ffi::c_void>() as size_t)
                .wrapping_mul(
                    (node_slots as core::ffi::c_int - clear_from as core::ffi::c_int)
                        as size_t,
                ),
        );
        if (clear_from as core::ffi::c_int) < node_pivots as core::ffi::c_int {
            mtc2r_memset(
                dst_pivots.offset(clear_from as core::ffi::c_int as isize)
                    as *mut core::ffi::c_void,
                0 as core::ffi::c_int,
                (::core::mem::size_of::<core::ffi::c_ulong>() as size_t)
                    .wrapping_mul(
                        (node_pivots as core::ffi::c_int
                            - clear_from as core::ffi::c_int) as size_t,
                    ),
            );
        }
    }
    mas_leaf_set_meta(newnode, (*wr_mas).type_0, new_end);
    if in_rcu {
        let mut old_enode: *mut maple_enode = (*mas).node;
        (*mas).node = mt_mk_node(newnode, (*wr_mas).type_0);
        mas_replace_node(mas, old_enode, mas_mt_height(mas) as core::ffi::c_uchar);
    } else {
        mtc2r_memcpy(
            (*wr_mas).node as *mut core::ffi::c_void,
            newnode as *const core::ffi::c_void,
            ::core::mem::size_of::<maple_node>() as size_t,
        );
    }
    mas_update_gap(mas);
    (*mas).end = new_end;
}
#[inline]
unsafe extern "C" fn mas_wr_slot_store(mut wr_mas: *mut ma_wr_state) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    let mut offset: core::ffi::c_uchar = (*mas).offset;
    let mut slots: *mut *mut core::ffi::c_void = (*wr_mas).slots;
    let mut gap: bool = false_0 != 0;
    gap = (gap as core::ffi::c_int | ((*wr_mas).content).is_null() as core::ffi::c_int)
        != 0;
    gap = (gap as core::ffi::c_int
        | (mt_slot_locked(
            (*mas).tree,
            slots,
            (offset as core::ffi::c_int + 1 as core::ffi::c_int) as core::ffi::c_uchar,
        ))
            .is_null() as core::ffi::c_int) != 0;
    if (*wr_mas).offset_end as core::ffi::c_int - offset as core::ffi::c_int
        == 1 as core::ffi::c_int
    {
        if (*mas).index == (*wr_mas).r_min {
            mtc2r_rcu_store(
                &mut *slots.offset(offset as isize) as *mut *mut core::ffi::c_void
                    as *mut core::ffi::c_ulong,
                (*wr_mas).entry as core::ffi::c_ulong,
            );
            *((*wr_mas).pivots).offset(offset as isize) = (*mas).last;
        } else {
            mtc2r_rcu_store(
                &mut *slots
                    .offset(
                        (offset as core::ffi::c_int + 1 as core::ffi::c_int) as isize,
                    ) as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
                (*wr_mas).entry as core::ffi::c_ulong,
            );
            *((*wr_mas).pivots).offset(offset as isize) = ((*mas).index)
                .wrapping_sub(1 as core::ffi::c_ulong);
            (*mas).offset = ((*mas).offset).wrapping_add(1);
        }
    } else {
        ({
            let mut __ret_warn_on: core::ffi::c_int = mt_in_rcu((*mas).tree)
                as core::ffi::c_int;
            (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
        });
        gap = (gap as core::ffi::c_int
            | (mt_slot_locked(
                (*mas).tree,
                slots,
                (offset as core::ffi::c_int + 2 as core::ffi::c_int)
                    as core::ffi::c_uchar,
            ))
                .is_null() as core::ffi::c_int) != 0;
        mtc2r_rcu_store(
            &mut *slots
                .offset((offset as core::ffi::c_int + 1 as core::ffi::c_int) as isize)
                as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
            (*wr_mas).entry as core::ffi::c_ulong,
        );
        *((*wr_mas).pivots).offset(offset as isize) = ((*mas).index)
            .wrapping_sub(1 as core::ffi::c_ulong);
        *((*wr_mas).pivots)
            .offset((offset as core::ffi::c_int + 1 as core::ffi::c_int) as isize) = (*mas)
            .last;
        (*mas).offset = ((*mas).offset).wrapping_add(1);
    }
    if ((*wr_mas).entry).is_null() || gap as core::ffi::c_int != 0 {
        mas_update_gap(mas);
    }
}
#[inline]
unsafe extern "C" fn mas_wr_extend_null(mut wr_mas: *mut ma_wr_state) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    if (*((*wr_mas).slots).offset((*wr_mas).offset_end as isize)).is_null() {
        (*mas).last = (*wr_mas).end_piv;
    } else if (*mas).last == (*wr_mas).end_piv
        && (*mas).end as core::ffi::c_int != (*wr_mas).offset_end as core::ffi::c_int
        && (*((*wr_mas).slots)
            .offset(
                ((*wr_mas).offset_end as core::ffi::c_int + 1 as core::ffi::c_int)
                    as isize,
            ))
            .is_null()
    {
        (*wr_mas).offset_end = ((*wr_mas).offset_end).wrapping_add(1);
        if (*wr_mas).offset_end as core::ffi::c_int == (*mas).end as core::ffi::c_int {
            (*mas).last = (*mas).max;
        } else {
            (*mas).last = *((*wr_mas).pivots).offset((*wr_mas).offset_end as isize);
        }
        (*wr_mas).end_piv = (*mas).last;
    }
    if ((*wr_mas).content).is_null() {
        (*mas).index = (*wr_mas).r_min;
    } else if (*mas).index == (*wr_mas).r_min && (*mas).offset as core::ffi::c_int != 0
        && (*((*wr_mas).slots)
            .offset(
                ((*mas).offset as core::ffi::c_int - 1 as core::ffi::c_int) as isize,
            ))
            .is_null()
    {
        (*mas).offset = ((*mas).offset).wrapping_sub(1);
        (*mas).index = mas_safe_min(mas, (*wr_mas).pivots, (*mas).offset);
        (*wr_mas).r_min = (*mas).index;
        (*wr_mas).r_max = *((*wr_mas).pivots).offset((*mas).offset as isize);
    }
}
#[inline]
#[export_name = "mas_wr_end_piv"]
unsafe extern "C" fn mas_wr_end_piv(mut wr_mas: *mut ma_wr_state) {
    while ((*wr_mas).offset_end as core::ffi::c_int)
        < (*(*wr_mas).mas).end as core::ffi::c_int
        && (*(*wr_mas).mas).last
            > *((*wr_mas).pivots).offset((*wr_mas).offset_end as isize)
    {
        (*wr_mas).offset_end = ((*wr_mas).offset_end).wrapping_add(1);
    }
    if ((*wr_mas).offset_end as core::ffi::c_int)
        < (*(*wr_mas).mas).end as core::ffi::c_int
    {
        (*wr_mas).end_piv = *((*wr_mas).pivots).offset((*wr_mas).offset_end as isize);
    } else {
        (*wr_mas).end_piv = (*(*wr_mas).mas).max;
    };
}
#[inline]
#[export_name = "mas_wr_new_end"]
unsafe extern "C" fn mas_wr_new_end(mut wr_mas: *mut ma_wr_state) -> core::ffi::c_uchar {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    let mut new_end: core::ffi::c_uchar = ((*mas).end as core::ffi::c_int
        + 2 as core::ffi::c_int) as core::ffi::c_uchar;
    new_end = (new_end as core::ffi::c_int
        - ((*wr_mas).offset_end as core::ffi::c_int - (*mas).offset as core::ffi::c_int))
        as core::ffi::c_uchar;
    if (*wr_mas).r_min == (*mas).index {
        new_end = new_end.wrapping_sub(1);
    }
    if (*wr_mas).end_piv == (*mas).last {
        new_end = new_end.wrapping_sub(1);
    }
    return new_end;
}
#[inline]
unsafe extern "C" fn mas_wr_append(mut wr_mas: *mut ma_wr_state) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut end: core::ffi::c_uchar = (*mas).end;
    let mut new_end: core::ffi::c_uchar = mas_wr_new_end(wr_mas);
    if (new_end as core::ffi::c_int)
        < *mt_pivots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
    {
        *((*wr_mas).pivots).offset(new_end as isize) = *((*wr_mas).pivots)
            .offset(end as isize);
        ma_set_meta((*wr_mas).node, (*wr_mas).type_0, 0 as core::ffi::c_uchar, new_end);
    }
    slots = (*wr_mas).slots;
    if new_end as core::ffi::c_int == end as core::ffi::c_int + 1 as core::ffi::c_int {
        if (*mas).last == (*wr_mas).r_max {
            mtc2r_rcu_store(
                &mut *slots.offset(new_end as isize) as *mut *mut core::ffi::c_void
                    as *mut core::ffi::c_ulong,
                (*wr_mas).entry as core::ffi::c_ulong,
            );
            *((*wr_mas).pivots).offset(end as isize) = ((*mas).index)
                .wrapping_sub(1 as core::ffi::c_ulong);
            (*mas).offset = new_end;
        } else {
            mtc2r_rcu_store(
                &mut *slots.offset(new_end as isize) as *mut *mut core::ffi::c_void
                    as *mut core::ffi::c_ulong,
                (*wr_mas).content as core::ffi::c_ulong,
            );
            *((*wr_mas).pivots).offset(end as isize) = (*mas).last;
            mtc2r_rcu_store(
                &mut *slots.offset(end as isize) as *mut *mut core::ffi::c_void
                    as *mut core::ffi::c_ulong,
                (*wr_mas).entry as core::ffi::c_ulong,
            );
        }
    } else {
        mtc2r_rcu_store(
            &mut *slots.offset(new_end as isize) as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            (*wr_mas).content as core::ffi::c_ulong,
        );
        *((*wr_mas).pivots)
            .offset((end as core::ffi::c_int + 1 as core::ffi::c_int) as isize) = (*mas)
            .last;
        mtc2r_rcu_store(
            &mut *slots
                .offset((end as core::ffi::c_int + 1 as core::ffi::c_int) as isize)
                as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
            (*wr_mas).entry as core::ffi::c_ulong,
        );
        *((*wr_mas).pivots).offset(end as isize) = ((*mas).index)
            .wrapping_sub(1 as core::ffi::c_ulong);
        (*mas).offset = (end as core::ffi::c_int + 1 as core::ffi::c_int)
            as core::ffi::c_uchar;
    }
    if ((*wr_mas).content).is_null() || ((*wr_mas).entry).is_null() {
        mas_update_gap(mas);
    }
    (*mas).end = new_end;
}
#[inline]
unsafe extern "C" fn split_ascend(
    mut cp: *mut maple_copy,
    mut wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
    mut parent: *mut ma_state,
) -> bool {
    let mut mas: *mut ma_state = 0 as *mut ma_state;
    let mut min: core::ffi::c_ulong = 0;
    let mut max: core::ffi::c_ulong = 0;
    mas = (*wr_mas).mas;
    min = (*mas).min;
    max = (*mas).max;
    (*wr_mas).offset_end = (*parent).offset;
    if (*sib).end != 0 {
        if (*sib).max < (*mas).min {
            min = (*sib).min;
            (*parent).offset = ((*parent).offset).wrapping_sub(1);
        } else {
            max = (*sib).max;
            (*wr_mas).offset_end = ((*wr_mas).offset_end).wrapping_add(1);
        }
    }
    cp_dst_to_slots(cp, min, max, mas);
    if cp_is_new_root(cp, mas) {
        return false_0 != 0;
    }
    if cp_converged(cp, mas, sib) {
        return false_0 != 0;
    }
    (*cp).height = ((*cp).height).wrapping_add(1);
    copy_tree_location(parent, mas);
    wr_mas_setup(wr_mas, mas);
    return true_0 != 0;
}
#[inline]
unsafe extern "C" fn split_data(
    mut cp: *mut maple_copy,
    mut wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
    mut parent: *mut ma_state,
) {
    cp_data_calc(cp, wr_mas, wr_mas);
    if (*cp).data as core::ffi::c_int
        <= *mt_slots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
    {
        (*sib).end = 0 as core::ffi::c_uchar;
        return;
    }
    push_data_sib(cp, (*wr_mas).mas, sib, parent);
    if (*sib).end != 0 {
        (*cp).data = ((*cp).data as core::ffi::c_int
            + ((*sib).end as core::ffi::c_int + 1 as core::ffi::c_int))
            as core::ffi::c_uchar;
    }
}
#[export_name = "mas_wr_split"]
unsafe extern "C" fn mas_wr_split(mut wr_mas: *mut ma_wr_state) {
    let mut parent: ma_state = ma_state {
        tree: 0 as *mut maple_tree,
        index: 0,
        last: 0,
        node: 0 as *mut maple_enode,
        min: 0,
        max: 0,
        sheaf: 0 as *mut slab_sheaf,
        alloc: 0 as *mut maple_node,
        node_request: 0,
        status: ma_active,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: wr_invalid,
    };
    let mut mas: *mut ma_state = 0 as *mut ma_state;
    let mut cp: maple_copy = maple_copy {
        dst: [C2RustUnnamed_8 {
            node: 0 as *mut maple_node,
            max: 0,
            mt: maple_dense,
        }; 3],
        src: [C2RustUnnamed_4 {
            node: 0 as *mut maple_node,
            max: 0,
            start: 0,
            end: 0,
            mt: maple_dense,
        }; 4],
        slot: [0 as *mut core::ffi::c_void; 3],
        gap: [0; 3],
        min: 0,
        c2rust_unnamed: C2RustUnnamed_2 { pivot: [0; 3] },
        end: 0,
        s_count: 0,
        d_count: 0,
        split: 0,
        data: 0,
        height: 0,
    };
    let mut sib: ma_state = ma_state {
        tree: 0 as *mut maple_tree,
        index: 0,
        last: 0,
        node: 0 as *mut maple_enode,
        min: 0,
        max: 0,
        sheaf: 0 as *mut slab_sheaf,
        alloc: 0 as *mut maple_node,
        node_request: 0,
        status: ma_active,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: wr_invalid,
    };
    mas = (*wr_mas).mas;
    parent = *mas;
    cp_leaf_init(&mut cp, mas, wr_mas, wr_mas);
    loop {
        if !mte_is_root(parent.node) {
            mas_ascend(&mut parent);
            parent.end = mas_data_end(&mut parent);
        }
        split_data(&mut cp, wr_mas, &mut sib, &mut parent);
        multi_src_setup(&mut cp, wr_mas, wr_mas, &mut sib);
        dst_setup(&mut cp, mas, (*wr_mas).type_0);
        cp_data_write(&mut cp, mas);
        if !split_ascend(&mut cp, wr_mas, &mut sib, &mut parent) {
            break;
        }
    }
    mas_wmb_replace(mas, &mut cp);
}
#[export_name = "mas_wr_rebalance"]
unsafe extern "C" fn mas_wr_rebalance(mut wr_mas: *mut ma_wr_state) {
    let mut parent: ma_state = ma_state {
        tree: 0 as *mut maple_tree,
        index: 0,
        last: 0,
        node: 0 as *mut maple_enode,
        min: 0,
        max: 0,
        sheaf: 0 as *mut slab_sheaf,
        alloc: 0 as *mut maple_node,
        node_request: 0,
        status: ma_active,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: wr_invalid,
    };
    let mut mas: *mut ma_state = 0 as *mut ma_state;
    let mut cp: maple_copy = maple_copy {
        dst: [C2RustUnnamed_8 {
            node: 0 as *mut maple_node,
            max: 0,
            mt: maple_dense,
        }; 3],
        src: [C2RustUnnamed_4 {
            node: 0 as *mut maple_node,
            max: 0,
            start: 0,
            end: 0,
            mt: maple_dense,
        }; 4],
        slot: [0 as *mut core::ffi::c_void; 3],
        gap: [0; 3],
        min: 0,
        c2rust_unnamed: C2RustUnnamed_2 { pivot: [0; 3] },
        end: 0,
        s_count: 0,
        d_count: 0,
        split: 0,
        data: 0,
        height: 0,
    };
    let mut sib: ma_state = ma_state {
        tree: 0 as *mut maple_tree,
        index: 0,
        last: 0,
        node: 0 as *mut maple_enode,
        min: 0,
        max: 0,
        sheaf: 0 as *mut slab_sheaf,
        alloc: 0 as *mut maple_node,
        node_request: 0,
        status: ma_active,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: wr_invalid,
    };
    mas = (*wr_mas).mas;
    parent = *mas;
    cp_leaf_init(&mut cp, mas, wr_mas, wr_mas);
    loop {
        if !mte_is_root(parent.node) {
            mas_ascend(&mut parent);
            parent.end = mas_data_end(&mut parent);
        }
        rebalance_data(&mut cp, wr_mas, &mut sib, &mut parent);
        multi_src_setup(&mut cp, wr_mas, wr_mas, &mut sib);
        dst_setup(&mut cp, mas, (*wr_mas).type_0);
        cp_data_write(&mut cp, mas);
        if !rebalance_ascend(&mut cp, wr_mas, &mut sib, &mut parent) {
            break;
        }
    }
    mas_wmb_replace(mas, &mut cp);
}
#[inline]
#[export_name = "mas_wr_store_entry"]
unsafe extern "C" fn mas_wr_store_entry(mut wr_mas: *mut ma_wr_state) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    match (*mas).store_type as core::ffi::c_uint {
        3 => {
            mtc2r_rcu_store(
                &mut *((*wr_mas).slots).offset((*mas).offset as isize)
                    as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
                (*wr_mas).entry as core::ffi::c_ulong,
            );
            if !((*wr_mas).entry).is_null() as core::ffi::c_int
                ^ !((*wr_mas).content).is_null() as core::ffi::c_int != 0
            {
                mas_update_gap(mas);
            }
        }
        7 => {
            mas_wr_append(wr_mas);
        }
        9 => {
            mas_wr_slot_store(wr_mas);
        }
        8 => {
            mas_wr_node_store(wr_mas);
        }
        4 => {
            mas_wr_spanning_store(wr_mas);
        }
        5 => {
            mas_wr_split(wr_mas);
        }
        6 => {
            mas_wr_rebalance(wr_mas);
        }
        1 => {
            mas_new_root(mas, (*wr_mas).entry);
        }
        2 => {
            mas_store_root(mas, (*wr_mas).entry);
        }
        0 => {
            if (1 as core::ffi::c_int != 0) as core::ffi::c_int as core::ffi::c_long != 0
            {
                loop {}
            }
        }
        _ => {}
    };
}
#[inline]
#[export_name = "mas_wr_prealloc_setup"]
unsafe extern "C" fn mas_wr_prealloc_setup(mut wr_mas: *mut ma_wr_state) {
    let mut current_block: u64;
    let mut mas: *mut ma_state = (*wr_mas).mas;
    if !mas_is_active(mas) {
        if mas_is_start(mas) {
            current_block = 17577856221792368939;
        } else if mas_is_paused(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            current_block = 18157169381301928848;
        } else if mas_is_none(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            current_block = 18157169381301928848;
        } else if mas_is_overflow(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            current_block = 18157169381301928848;
        } else if mas_is_underflow(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            current_block = 18157169381301928848;
        } else {
            current_block = 2473556513754201174;
        }
    } else {
        current_block = 2473556513754201174;
    }
    match current_block {
        2473556513754201174 => {
            if (*mas).last > (*mas).max {
                current_block = 18157169381301928848;
            } else if !((*wr_mas).entry).is_null() {
                current_block = 17577856221792368939;
            } else if mte_is_leaf((*mas).node) as core::ffi::c_int != 0
                && (*mas).last == (*mas).max
            {
                current_block = 18157169381301928848;
            } else {
                current_block = 17577856221792368939;
            }
        }
        _ => {}
    }
    match current_block {
        18157169381301928848 => {
            mas_reset(mas);
        }
        _ => {}
    }
    (*wr_mas).content = mas_start(mas) as *mut core::ffi::c_void;
}
#[inline]
#[export_name = "mas_prealloc_calc"]
unsafe extern "C" fn mas_prealloc_calc(
    mut wr_mas: *mut ma_wr_state,
    mut entry: *mut core::ffi::c_void,
) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    let mut height: core::ffi::c_uchar = mas_mt_height(mas) as core::ffi::c_uchar;
    let mut ret: core::ffi::c_int = height as core::ffi::c_int * 3 as core::ffi::c_int
        + 1 as core::ffi::c_int;
    let mut delta: core::ffi::c_uchar = (height as core::ffi::c_int
        - (*wr_mas).vacant_height as core::ffi::c_int) as core::ffi::c_uchar;
    match (*mas).store_type as core::ffi::c_uint {
        3 | 7 | 9 => {
            ret = 0 as core::ffi::c_int;
        }
        4 => {
            if ((*wr_mas).sufficient_height as core::ffi::c_int)
                < (*wr_mas).vacant_height as core::ffi::c_int
            {
                ret = (height as core::ffi::c_int
                    - (*wr_mas).sufficient_height as core::ffi::c_int)
                    * 3 as core::ffi::c_int + 1 as core::ffi::c_int;
            } else {
                ret = delta as core::ffi::c_int * 3 as core::ffi::c_int
                    + 1 as core::ffi::c_int;
            }
        }
        5 => {
            ret = delta as core::ffi::c_int * 2 as core::ffi::c_int
                + 1 as core::ffi::c_int;
        }
        6 => {
            if ((*wr_mas).sufficient_height as core::ffi::c_int)
                < (*wr_mas).vacant_height as core::ffi::c_int
            {
                ret = (height as core::ffi::c_int
                    - (*wr_mas).sufficient_height as core::ffi::c_int)
                    * 2 as core::ffi::c_int + 1 as core::ffi::c_int;
            } else {
                ret = delta as core::ffi::c_int * 2 as core::ffi::c_int
                    + 1 as core::ffi::c_int;
            }
        }
        8 => {
            ret = if mt_in_rcu((*mas).tree) as core::ffi::c_int != 0 {
                1 as core::ffi::c_int
            } else {
                0 as core::ffi::c_int
            };
        }
        1 => {
            ret = 1 as core::ffi::c_int;
        }
        2 => {
            if ((*mas).last != 0 as core::ffi::c_ulong
                || (*mas).index != 0 as core::ffi::c_ulong) as core::ffi::c_int
                as core::ffi::c_long != 0
            {
                ret = 1 as core::ffi::c_int;
            } else if entry as core::ffi::c_ulong & 3 as core::ffi::c_ulong
                == 2 as core::ffi::c_ulong
            {
                ret = 1 as core::ffi::c_int;
            } else {
                ret = 0 as core::ffi::c_int;
            }
        }
        0 => {
            ({
                let mut __ret_warn_on: core::ffi::c_int = (1 as core::ffi::c_int != 0)
                    as core::ffi::c_int;
                (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
            });
        }
        _ => {}
    }
    (*mas).node_request = ret as core::ffi::c_ulong;
}
#[inline]
#[export_name = "mas_wr_store_type"]
unsafe extern "C" fn mas_wr_store_type(mut wr_mas: *mut ma_wr_state) -> store_type {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    let mut new_end: core::ffi::c_uchar = 0;
    let mut appending: bool = false;
    let mut one_slot: bool = false;
    let mut in_rcu: bool = false;
    if (mas_is_none(mas) as core::ffi::c_int != 0
        || mas_is_ptr(mas) as core::ffi::c_int != 0) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return wr_store_root;
    }
    if !mas_wr_walk(wr_mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        return wr_spanning_store;
    }
    mas_wr_end_piv(wr_mas);
    if ((*wr_mas).entry).is_null() {
        mas_wr_extend_null(wr_mas);
    }
    if (*wr_mas).r_min == (*mas).index && (*wr_mas).r_max == (*mas).last {
        return wr_exact_fit;
    }
    if ((*mas).index == 0
        && (*mas).last
            == (9223372036854775807 as core::ffi::c_ulong)
                .wrapping_mul(2 as core::ffi::c_ulong)
                .wrapping_add(1 as core::ffi::c_ulong)) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return wr_new_root;
    }
    new_end = mas_wr_new_end(wr_mas);
    in_rcu = mt_in_rcu((*mas).tree);
    appending = (*mas).offset as core::ffi::c_int == (*mas).end as core::ffi::c_int;
    one_slot = (*wr_mas).offset_end as core::ffi::c_int
        - (*mas).offset as core::ffi::c_int == 1 as core::ffi::c_int;
    if (new_end as core::ffi::c_int)
        < *mt_min_slots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
    {
        if !mte_is_root((*mas).node) {
            return wr_rebalance;
        }
        if !in_rcu {
            if appending {
                return wr_append
            } else if (*mas).end as core::ffi::c_int == new_end as core::ffi::c_int
                && one_slot as core::ffi::c_int != 0
            {
                return wr_slot_store
            }
        }
        return wr_node_store;
    }
    if new_end as core::ffi::c_int
        >= *mt_slots.as_ptr().add((*wr_mas).type_0 as usize) as core::ffi::c_int
    {
        return wr_split_store;
    }
    if !in_rcu && appending as core::ffi::c_int != 0 {
        return wr_append;
    }
    if new_end as core::ffi::c_int == (*mas).end as core::ffi::c_int
        && (!in_rcu || one_slot as core::ffi::c_int != 0)
    {
        return wr_slot_store;
    }
    return wr_node_store;
}
#[inline]
#[export_name = "mas_wr_preallocate"]
unsafe extern "C" fn mas_wr_preallocate(
    mut wr_mas: *mut ma_wr_state,
    mut entry: *mut core::ffi::c_void,
) {
    let mut mas: *mut ma_state = (*wr_mas).mas;
    mas_wr_prealloc_setup(wr_mas);
    (*mas).store_type = mas_wr_store_type(wr_mas);
    mas_prealloc_calc(wr_mas, entry);
    if (*mas).node_request == 0 {
        return;
    }
    mas_alloc_nodes(
        mas,
        (((1 as core::ffi::c_ulong) << ___GFP_KSWAPD_RECLAIM_BIT as core::ffi::c_int)
            as gfp_t as core::ffi::c_uint
            | ((1 as core::ffi::c_ulong) << ___GFP_NOWARN_BIT as core::ffi::c_int)
                as gfp_t as core::ffi::c_uint) as gfp_t,
    );
}
#[inline]
unsafe extern "C" fn mas_insert(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
) -> *mut core::ffi::c_void {
    let mut current_block: u64;
    let mut wr_mas: ma_wr_state = {
        let mut init = ma_wr_state {
            mas: mas,
            node: 0 as *mut maple_node,
            r_min: 0,
            r_max: 0,
            type_0: maple_dense,
            offset_end: 0,
            pivots: 0 as *mut core::ffi::c_ulong,
            end_piv: 0,
            slots: 0 as *mut *mut core::ffi::c_void,
            entry: entry,
            content: NULL,
            vacant_height: 0 as core::ffi::c_uchar,
            sufficient_height: 0 as core::ffi::c_uchar,
        };
        init
    };
    wr_mas.content = mas_start(mas) as *mut core::ffi::c_void;
    if (wr_mas.content).is_null() {
        mas_wr_preallocate(&mut wr_mas, entry);
        if mas_is_err(mas) {
            return NULL;
        }
        if !((*mas).store_type as core::ffi::c_uint
            == wr_spanning_store as core::ffi::c_int as core::ffi::c_uint)
        {
            if (*mas).store_type as core::ffi::c_uint
                != wr_new_root as core::ffi::c_int as core::ffi::c_uint
                && (*mas).store_type as core::ffi::c_uint
                    != wr_store_root as core::ffi::c_int as core::ffi::c_uint
            {
                wr_mas.offset_end = (*mas).offset;
                wr_mas.end_piv = wr_mas.r_max;
                if !(wr_mas.content).is_null() || (*mas).last > wr_mas.r_max {
                    current_block = 12285443302172572919;
                } else {
                    current_block = 17216689946888361452;
                }
            } else {
                current_block = 17216689946888361452;
            }
            match current_block {
                12285443302172572919 => {}
                _ => {
                    mas_wr_store_entry(&mut wr_mas);
                    return wr_mas.content;
                }
            }
        }
    }
    mas_set_err(mas, -EEXIST as core::ffi::c_long);
    return wr_mas.content;
}
#[no_mangle]
pub unsafe extern "C" fn mas_alloc_cyclic(
    mut mas: *mut ma_state,
    mut startp: *mut core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut range_lo: core::ffi::c_ulong,
    mut range_hi: core::ffi::c_ulong,
    mut next: *mut core::ffi::c_ulong,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut current_block: u64;
    let mut ret: core::ffi::c_int = 0;
    let mut min: core::ffi::c_ulong = 0;
    min = range_lo;
    loop {
        range_lo = ({
            let mut _max1: core::ffi::c_ulong = min as core::ffi::c_ulong;
            let mut _max2: core::ffi::c_ulong = *next;
            &mut _max1 as *mut core::ffi::c_ulong;
            &mut _max2 as *mut core::ffi::c_ulong;
            if _max1 > _max2 {
                _max1 as core::ffi::c_ulong
            } else {
                _max2 as core::ffi::c_ulong
            }
        });
        ret = mas_empty_area(mas, range_lo, range_hi, 1 as core::ffi::c_ulong);
        if ret < 0 as core::ffi::c_int && range_lo > min {
            mas_reset(mas);
            ret = mas_empty_area(mas, min, range_hi, 1 as core::ffi::c_ulong);
            if ret == 0 as core::ffi::c_int {
                ret = 1 as core::ffi::c_int;
            }
        }
        if ret < 0 as core::ffi::c_int {
            current_block = 4240882990271923159;
            break;
        }
        mas_insert(mas, entry);
        if !mas_nomem(mas, gfp) {
            current_block = 1917311967535052937;
            break;
        }
    }
    match current_block {
        1917311967535052937 => {
            if mas_is_err(mas) {
                ret = xa_err((*mas).node as *mut core::ffi::c_void);
            } else {
                if (*(*mas).tree).ma_flags & MT_FLAGS_ALLOC_WRAPPED as core::ffi::c_uint
                    != 0 && ret == 0 as core::ffi::c_int
                {
                    (*(*mas).tree).ma_flags
                        &= !MT_FLAGS_ALLOC_WRAPPED as core::ffi::c_uint;
                    ret = 1 as core::ffi::c_int;
                }
                *startp = (*mas).index;
                *next = (*startp).wrapping_add(1 as core::ffi::c_ulong);
                if *next == 0 as core::ffi::c_ulong {
                    (*(*mas).tree).ma_flags
                        |= MT_FLAGS_ALLOC_WRAPPED as core::ffi::c_uint;
                }
            }
        }
        _ => {}
    }
    mas_destroy(mas);
    return ret;
}
#[inline(always)]
unsafe extern "C" fn mas_rewalk(mut mas: *mut ma_state, mut index: core::ffi::c_ulong) {
    loop {
        mas_set(mas, index);
        mas_state_walk(mas);
        if !mas_is_start(mas) {
            break;
        }
    };
}
#[inline(always)]
unsafe extern "C" fn mas_rewalk_if_dead(
    mut mas: *mut ma_state,
    mut node: *mut maple_node,
    index: core::ffi::c_ulong,
) -> bool {
    if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
        mas_rewalk(mas, index);
        return true_0 != 0;
    }
    return false_0 != 0;
}
unsafe extern "C" fn mas_prev_node(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
) -> core::ffi::c_int {
    let mut current_block: u64;
    let mut mt: maple_type = maple_dense;
    let mut offset: core::ffi::c_int = 0;
    let mut level: core::ffi::c_int = 0;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut max: core::ffi::c_ulong = 0;
    node = mas_mn(mas);
    if !((*mas).min == 0) {
        max = ((*mas).min).wrapping_sub(1 as core::ffi::c_ulong);
        if !(max < min) {
            level = 0 as core::ffi::c_int;
            loop {
                if ma_is_root(node) {
                    current_block = 13233108680439557047;
                    break;
                }
                if (mas_ascend(mas) != 0) as core::ffi::c_int as core::ffi::c_long != 0 {
                    return 1 as core::ffi::c_int;
                }
                offset = (*mas).offset as core::ffi::c_int;
                level = level.wrapping_add(1);
                node = mas_mn(mas);
                if !(offset == 0) {
                    current_block = 12209867499936983673;
                    break;
                }
            }
            match current_block {
                13233108680439557047 => {}
                _ => {
                    offset = offset.wrapping_sub(1);
                    mt = mte_node_type((*mas).node);
                    while level > 1 as core::ffi::c_int {
                        level = level.wrapping_sub(1);
                        slots = ma_slots(node, mt);
                        (*mas).node = mas_slot(mas, slots, offset as core::ffi::c_uchar)
                            as *mut maple_enode;
                        if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long
                            != 0
                        {
                            return 1 as core::ffi::c_int;
                        }
                        mt = mte_node_type((*mas).node);
                        node = mas_mn(mas);
                        pivots = ma_pivots(node, mt);
                        offset = ma_data_end(node, mt, pivots, max) as core::ffi::c_int;
                        if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long
                            != 0
                        {
                            return 1 as core::ffi::c_int;
                        }
                    }
                    slots = ma_slots(node, mt);
                    (*mas).node = mas_slot(mas, slots, offset as core::ffi::c_uchar)
                        as *mut maple_enode;
                    pivots = ma_pivots(node, mt);
                    if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
                        return 1 as core::ffi::c_int;
                    }
                    if (offset != 0) as core::ffi::c_int as core::ffi::c_long != 0 {
                        (*mas).min = (*pivots
                            .offset((offset - 1 as core::ffi::c_int) as isize))
                            .wrapping_add(1 as core::ffi::c_ulong);
                    }
                    (*mas).max = max;
                    (*mas).offset = mas_data_end(mas);
                    if mte_dead_node((*mas).node) as core::ffi::c_int
                        as core::ffi::c_long != 0
                    {
                        return 1 as core::ffi::c_int;
                    }
                    (*mas).end = (*mas).offset;
                    return 0 as core::ffi::c_int;
                }
            }
        }
    }
    if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
        return 1 as core::ffi::c_int;
    }
    (*mas).status = ma_underflow;
    return 0 as core::ffi::c_int;
}
#[export_name = "mas_prev_slot"]
unsafe extern "C" fn mas_prev_slot(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
    mut empty: bool,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut pivot: core::ffi::c_ulong = 0;
    let mut type_0: maple_type = maple_dense;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut save_point: core::ffi::c_ulong = (*mas).index;
    '_retry: loop {
        node = mas_mn(mas);
        type_0 = mte_node_type((*mas).node);
        pivots = ma_pivots(node, type_0);
        if mas_rewalk_if_dead(mas, node, save_point) as core::ffi::c_int
            as core::ffi::c_long != 0
        {
            continue;
        }
        if (*mas).min <= min {
            pivot = mas_safe_min(mas, pivots, (*mas).offset);
            if mas_rewalk_if_dead(mas, node, save_point) as core::ffi::c_int
                as core::ffi::c_long != 0
            {
                continue;
            }
            if pivot <= min {
                break;
            }
        }
        loop {
            if ((*mas).offset != 0) as core::ffi::c_int as core::ffi::c_long != 0 {
                (*mas).offset = ((*mas).offset).wrapping_sub(1);
                (*mas).last = ((*mas).index).wrapping_sub(1 as core::ffi::c_ulong);
                (*mas).index = mas_safe_min(mas, pivots, (*mas).offset);
            } else {
                if (*mas).index <= min {
                    break '_retry;
                }
                if mas_prev_node(mas, min) != 0 {
                    mas_rewalk(mas, save_point);
                    break;
                } else {
                    if ({
                        let mut __ret_warn_on: core::ffi::c_int = mas_is_underflow(mas)
                            as core::ffi::c_int;
                        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
                    }) != 0
                    {
                        return NULL;
                    }
                    (*mas).last = (*mas).max;
                    node = mas_mn(mas);
                    type_0 = mte_node_type((*mas).node);
                    pivots = ma_pivots(node, type_0);
                    (*mas).index = (*pivots
                        .offset(
                            ((*mas).offset as core::ffi::c_int - 1 as core::ffi::c_int)
                                as isize,
                        ))
                        .wrapping_add(1 as core::ffi::c_ulong);
                }
            }
            slots = ma_slots(node, type_0);
            entry = mas_slot(mas, slots, (*mas).offset);
            if mas_rewalk_if_dead(mas, node, save_point) as core::ffi::c_int
                as core::ffi::c_long != 0
            {
                break;
            }
            if !entry.is_null() as core::ffi::c_int as core::ffi::c_long != 0 {
                return entry;
            }
            if !empty {
                if (*mas).index <= min {
                    break '_retry;
                }
            } else {
                return entry
            }
        }
    }
    (*mas).status = ma_underflow;
    return NULL;
}
unsafe extern "C" fn mas_next_node(
    mut mas: *mut ma_state,
    mut node: *mut maple_node,
    mut max: core::ffi::c_ulong,
) -> core::ffi::c_int {
    let mut current_block: u64;
    let mut min: core::ffi::c_ulong = 0;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut enode: *mut maple_enode = 0 as *mut maple_enode;
    let mut tmp: *mut maple_node = 0 as *mut maple_node;
    let mut level: core::ffi::c_int = 0 as core::ffi::c_int;
    let mut node_end: core::ffi::c_uchar = 0;
    let mut mt: maple_type = maple_dense;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    if !((*mas).max >= max) {
        min = ((*mas).max).wrapping_add(1 as core::ffi::c_ulong);
        level = 0 as core::ffi::c_int;
        loop {
            if ma_is_root(node) {
                current_block = 3251287761652713298;
                break;
            }
            if (mas_ascend(mas) != 0) as core::ffi::c_int as core::ffi::c_long != 0 {
                return 1 as core::ffi::c_int;
            }
            level = level.wrapping_add(1);
            node = mas_mn(mas);
            mt = mte_node_type((*mas).node);
            pivots = ma_pivots(node, mt);
            node_end = ma_data_end(node, mt, pivots, (*mas).max);
            if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
                return 1 as core::ffi::c_int;
            }
            if !(((*mas).offset as core::ffi::c_int == node_end as core::ffi::c_int)
                as core::ffi::c_int as core::ffi::c_long != 0)
            {
                current_block = 10599921512955367680;
                break;
            }
        }
        match current_block {
            3251287761652713298 => {}
            _ => {
                slots = ma_slots(node, mt);
                (*mas).offset = ((*mas).offset).wrapping_add(1);
                enode = mas_slot(mas, slots, (*mas).offset) as *mut maple_enode;
                if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
                    return 1 as core::ffi::c_int;
                }
                if level > 1 as core::ffi::c_int {
                    (*mas).offset = 0 as core::ffi::c_uchar;
                }
                while (level > 1 as core::ffi::c_int) as core::ffi::c_int
                    as core::ffi::c_long != 0
                {
                    level = level.wrapping_sub(1);
                    (*mas).node = enode;
                    node = mas_mn(mas);
                    mt = mte_node_type((*mas).node);
                    slots = ma_slots(node, mt);
                    enode = mas_slot(mas, slots, 0 as core::ffi::c_uchar)
                        as *mut maple_enode;
                    if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
                        return 1 as core::ffi::c_int;
                    }
                }
                if (*mas).offset == 0 {
                    pivots = ma_pivots(node, mt);
                }
                (*mas).max = mas_safe_pivot(mas, pivots, (*mas).offset, mt);
                tmp = mte_to_node(enode);
                mt = mte_node_type(enode);
                pivots = ma_pivots(tmp, mt);
                (*mas).end = ma_data_end(tmp, mt, pivots, (*mas).max);
                if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
                    return 1 as core::ffi::c_int;
                }
                (*mas).node = enode;
                (*mas).min = min;
                return 0 as core::ffi::c_int;
            }
        }
    }
    if ma_dead_node(node) as core::ffi::c_int as core::ffi::c_long != 0 {
        return 1 as core::ffi::c_int;
    }
    (*mas).status = ma_overflow;
    return 0 as core::ffi::c_int;
}
#[export_name = "mas_next_slot"]
unsafe extern "C" fn mas_next_slot(
    mut mas: *mut ma_state,
    mut max: core::ffi::c_ulong,
    mut empty: bool,
) -> *mut core::ffi::c_void {
    let mut current_block: u64;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut pivot: core::ffi::c_ulong = 0;
    let mut type_0: maple_type = maple_dense;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut save_point: core::ffi::c_ulong = (*mas).last;
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    '_retry: loop {
        node = mas_mn(mas);
        type_0 = mte_node_type((*mas).node);
        pivots = ma_pivots(node, type_0);
        if mas_rewalk_if_dead(mas, node, save_point) as core::ffi::c_int
            as core::ffi::c_long != 0
        {
            continue;
        }
        if (*mas).max >= max {
            if (((*mas).offset as core::ffi::c_int) < (*mas).end as core::ffi::c_int)
                as core::ffi::c_int as core::ffi::c_long != 0
            {
                pivot = *pivots.offset((*mas).offset as isize);
            } else {
                pivot = (*mas).max;
            }
            if mas_rewalk_if_dead(mas, node, save_point) as core::ffi::c_int
                as core::ffi::c_long != 0
            {
                continue;
            }
            if pivot >= max {
                (*mas).status = ma_overflow;
                return NULL;
            }
        }
        if (((*mas).offset as core::ffi::c_int) < (*mas).end as core::ffi::c_int)
            as core::ffi::c_int as core::ffi::c_long != 0
        {
            (*mas).index = (*pivots.offset((*mas).offset as isize))
                .wrapping_add(1 as core::ffi::c_ulong);
            current_block = 542604919034967930;
        } else {
            if (*mas).last >= max {
                (*mas).status = ma_overflow;
                return NULL;
            }
            if mas_next_node(mas, node, max) != 0 {
                mas_rewalk(mas, save_point);
                continue;
            } else {
                if ({
                    let mut __ret_warn_on: core::ffi::c_int = mas_is_overflow(mas)
                        as core::ffi::c_int;
                    (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
                }) != 0
                {
                    return NULL;
                }
                (*mas).offset = 0 as core::ffi::c_uchar;
                (*mas).index = (*mas).min;
                node = mas_mn(mas);
                type_0 = mte_node_type((*mas).node);
                pivots = ma_pivots(node, type_0);
                (*mas).last = *pivots.offset(0 as core::ffi::c_int as isize);
            }
            current_block = 16924917904204750491;
        }
        loop {
            match current_block {
                16924917904204750491 => {
                    slots = ma_slots(node, type_0);
                    entry = mt_slot((*mas).tree, slots, (*mas).offset);
                    if mas_rewalk_if_dead(mas, node, save_point) as core::ffi::c_int
                        as core::ffi::c_long != 0
                    {
                        break;
                    }
                    if !entry.is_null() {
                        return entry;
                    }
                    if empty {
                        break '_retry;
                    }
                    if (*mas).last >= max {
                        (*mas).status = ma_overflow;
                        return NULL;
                    }
                    (*mas).index = ((*mas).last).wrapping_add(1 as core::ffi::c_ulong);
                    current_block = 542604919034967930;
                }
                _ => {
                    (*mas).offset = ((*mas).offset).wrapping_add(1);
                    if (((*mas).offset as core::ffi::c_int)
                        < (*mas).end as core::ffi::c_int) as core::ffi::c_int
                        as core::ffi::c_long != 0
                    {
                        (*mas).last = *pivots.offset((*mas).offset as isize);
                    } else {
                        (*mas).last = (*mas).max;
                    }
                    current_block = 16924917904204750491;
                }
            }
        }
    }
    return entry;
}
unsafe extern "C" fn mas_rev_awalk(
    mut mas: *mut ma_state,
    mut size: core::ffi::c_ulong,
    mut gap_min: *mut core::ffi::c_ulong,
    mut gap_max: *mut core::ffi::c_ulong,
) -> bool {
    let mut current_block: u64;
    let mut type_0: maple_type = mte_node_type((*mas).node);
    let mut node: *mut maple_node = mas_mn(mas);
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut gaps: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut gap: core::ffi::c_ulong = 0 as core::ffi::c_ulong;
    let mut max: core::ffi::c_ulong = 0;
    let mut min: core::ffi::c_ulong = 0;
    let mut offset: core::ffi::c_uchar = 0;
    if mas_is_err(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        return true_0 != 0;
    }
    if ma_is_dense(type_0) {
        (*mas).offset = ((*mas).index).wrapping_sub((*mas).min) as core::ffi::c_uchar;
        return true_0 != 0;
    }
    pivots = ma_pivots(node, type_0);
    slots = ma_slots(node, type_0);
    gaps = ma_gaps(node, type_0);
    offset = (*mas).offset;
    min = mas_safe_min(mas, pivots, offset);
    while (*mas).last < min {
        offset = offset.wrapping_sub(1);
        min = mas_safe_min(mas, pivots, offset);
    }
    max = mas_safe_pivot(mas, pivots, offset, type_0);
    loop {
        if !((*mas).index <= max) {
            current_block = 15125582407903384992;
            break;
        }
        gap = 0 as core::ffi::c_ulong;
        if !gaps.is_null() {
            gap = *gaps.offset(offset as isize);
        } else if (mas_slot(mas, slots, offset)).is_null() {
            gap = max.wrapping_sub(min).wrapping_add(1 as core::ffi::c_ulong);
        }
        if gap != 0 {
            if size <= gap
                && size
                    <= ((*mas).last)
                        .wrapping_sub(min)
                        .wrapping_add(1 as core::ffi::c_ulong)
            {
                current_block = 15125582407903384992;
                break;
            }
            if gaps.is_null() {
                if (offset as core::ffi::c_int) < 2 as core::ffi::c_int {
                    current_block = 864752196714402569;
                    break;
                }
                offset = (offset as core::ffi::c_int - 2 as core::ffi::c_int)
                    as core::ffi::c_uchar;
                max = *pivots.offset(offset as isize);
                min = mas_safe_min(mas, pivots, offset);
                continue;
            }
        }
        if offset == 0 {
            current_block = 864752196714402569;
            break;
        }
        offset = offset.wrapping_sub(1);
        max = min.wrapping_sub(1 as core::ffi::c_ulong);
        min = mas_safe_min(mas, pivots, offset);
    }
    match current_block {
        864752196714402569 => {
            if !mte_is_root((*mas).node) {
                return false_0 != 0;
            }
        }
        _ => {
            if !(((*mas).index > max
                || size.wrapping_sub(1 as core::ffi::c_ulong)
                    > max.wrapping_sub((*mas).index)) as core::ffi::c_int
                as core::ffi::c_long != 0)
            {
                if ma_is_leaf(type_0) as core::ffi::c_int as core::ffi::c_long != 0 {
                    (*mas).offset = offset;
                    *gap_min = min;
                    *gap_max = min
                        .wrapping_add(gap)
                        .wrapping_sub(1 as core::ffi::c_ulong);
                    return true_0 != 0;
                }
                (*mas).node = mas_slot(mas, slots, offset) as *mut maple_enode;
                (*mas).min = min;
                (*mas).max = max;
                (*mas).offset = mas_data_end(mas);
                return false_0 != 0;
            }
        }
    }
    mas_set_err(mas, -EBUSY as core::ffi::c_long);
    return false_0 != 0;
}
#[inline]
unsafe extern "C" fn mas_anode_descend(
    mut mas: *mut ma_state,
    mut size: core::ffi::c_ulong,
) -> bool {
    let mut current_block: u64;
    let mut type_0: maple_type = mte_node_type((*mas).node);
    let mut pivot: core::ffi::c_ulong = 0;
    let mut min: core::ffi::c_ulong = 0;
    let mut gap: core::ffi::c_ulong = 0 as core::ffi::c_ulong;
    let mut offset: core::ffi::c_uchar = 0;
    let mut data_end: core::ffi::c_uchar = 0;
    let mut gaps: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut found: bool = false_0 != 0;
    if ma_is_dense(type_0) {
        (*mas).offset = ((*mas).index).wrapping_sub((*mas).min) as core::ffi::c_uchar;
        return true_0 != 0;
    }
    node = mas_mn(mas);
    pivots = ma_pivots(node, type_0);
    slots = ma_slots(node, type_0);
    gaps = ma_gaps(node, type_0);
    offset = (*mas).offset;
    min = mas_safe_min(mas, pivots, offset);
    data_end = ma_data_end(node, type_0, pivots, (*mas).max);
    while offset as core::ffi::c_int <= data_end as core::ffi::c_int {
        pivot = mas_safe_pivot(mas, pivots, offset, type_0);
        if !((*mas).index > pivot) {
            if !gaps.is_null() {
                gap = *gaps.offset(offset as isize);
                current_block = 17407779659766490442;
            } else if (mas_slot(mas, slots, offset)).is_null() {
                gap = ({
                    let mut _min1: core::ffi::c_ulong = pivot as core::ffi::c_ulong;
                    let mut _min2: core::ffi::c_ulong = (*mas).last
                        as core::ffi::c_ulong;
                    &mut _min1 as *mut core::ffi::c_ulong;
                    &mut _min2 as *mut core::ffi::c_ulong;
                    (if _min1 < _min2 {
                        _min1 as core::ffi::c_ulong
                    } else {
                        _min2 as core::ffi::c_ulong
                    })
                })
                    .wrapping_sub(
                        ({
                            let mut _max1: core::ffi::c_ulong = (*mas).index
                                as core::ffi::c_ulong;
                            let mut _max2: core::ffi::c_ulong = min
                                as core::ffi::c_ulong;
                            &mut _max1 as *mut core::ffi::c_ulong;
                            &mut _max2 as *mut core::ffi::c_ulong;
                            (if _max1 > _max2 {
                                _max1 as core::ffi::c_ulong
                            } else {
                                _max2 as core::ffi::c_ulong
                            })
                        }),
                    )
                    .wrapping_add(1 as core::ffi::c_ulong);
                current_block = 17407779659766490442;
            } else {
                current_block = 13765799713256183801;
            }
            match current_block {
                13765799713256183801 => {}
                _ => {
                    if gap >= size {
                        if ma_is_leaf(type_0) {
                            found = true_0 != 0;
                            break;
                        } else {
                            (*mas).node = mas_slot(mas, slots, offset)
                                as *mut maple_enode;
                            (*mas).min = min;
                            (*mas).max = pivot;
                            offset = 0 as core::ffi::c_uchar;
                            break;
                        }
                    }
                }
            }
        }
        min = pivot.wrapping_add(1 as core::ffi::c_ulong);
        if (*mas).last <= pivot {
            mas_set_err(mas, -EBUSY as core::ffi::c_long);
            return true_0 != 0;
        }
        offset = offset.wrapping_add(1);
    }
    (*mas).offset = offset;
    return found;
}
#[no_mangle]
pub unsafe extern "C" fn mas_walk(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    mas_may_init_lock_check(mas);
    mas_make_walkable(mas);
    loop {
        entry = mas_state_walk(mas);
        if !mas_is_start(mas) {
            break;
        }
    }
    if mas_is_none(mas) {
        (*mas).index = 0 as core::ffi::c_ulong;
        (*mas).last = ULONG_MAX;
    } else if mas_is_ptr(mas) {
        if (*mas).index == 0 {
            (*mas).last = 0 as core::ffi::c_ulong;
            return entry;
        }
        (*mas).index = 1 as core::ffi::c_ulong;
        (*mas).last = ULONG_MAX;
        (*mas).status = ma_none;
        return NULL;
    }
    return entry;
}
#[inline]
#[export_name = "mas_rewind_node"]
unsafe extern "C" fn mas_rewind_node(mut mas: *mut ma_state) -> bool {
    let mut slot: core::ffi::c_uchar = 0;
    loop {
        if mte_is_root((*mas).node) {
            slot = (*mas).offset;
            if slot == 0 {
                return false_0 != 0;
            }
        } else {
            mas_ascend(mas);
            slot = (*mas).offset;
        }
        if !(slot == 0) {
            break;
        }
    }
    slot = slot.wrapping_sub(1);
    (*mas).offset = slot;
    return true_0 != 0;
}
#[inline]
#[export_name = "mas_skip_node"]
unsafe extern "C" fn mas_skip_node(mut mas: *mut ma_state) -> bool {
    if mas_is_err(mas) {
        return false_0 != 0;
    }
    loop {
        if mte_is_root((*mas).node) {
            if (*mas).offset as core::ffi::c_int >= mas_data_end(mas) as core::ffi::c_int
            {
                mas_set_err(mas, -EBUSY as core::ffi::c_long);
                return false_0 != 0;
            }
        } else {
            mas_ascend(mas);
        }
        if !((*mas).offset as core::ffi::c_int >= mas_data_end(mas) as core::ffi::c_int)
        {
            break;
        }
    }
    (*mas).offset = ((*mas).offset).wrapping_add(1);
    return true_0 != 0;
}
#[inline]
unsafe extern "C" fn mas_awalk(mut mas: *mut ma_state, mut size: core::ffi::c_ulong) {
    let mut last: *mut maple_enode = 0 as *mut maple_enode;
    while !mas_is_err(mas) && !mas_anode_descend(mas, size) {
        if last == (*mas).node {
            mas_skip_node(mas);
        } else {
            last = (*mas).node;
        }
    }
}
#[inline]
unsafe extern "C" fn mas_sparse_area(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
    mut size: core::ffi::c_ulong,
    mut fwd: bool,
) -> core::ffi::c_int {
    if mas_is_none(mas) as core::ffi::c_int as core::ffi::c_long == 0
        && min == 0 as core::ffi::c_ulong
    {
        min = min.wrapping_add(1);
        if min > max
            || max.wrapping_sub(min).wrapping_add(1 as core::ffi::c_ulong) < size
        {
            return -EBUSY;
        }
    }
    if fwd {
        (*mas).index = min;
        (*mas).last = min.wrapping_add(size).wrapping_sub(1 as core::ffi::c_ulong);
    } else {
        (*mas).last = max;
        (*mas).index = max.wrapping_sub(size).wrapping_add(1 as core::ffi::c_ulong);
    }
    return 0 as core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn mas_empty_area(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
    mut size: core::ffi::c_ulong,
) -> core::ffi::c_int {
    let mut offset: core::ffi::c_uchar = 0;
    let mut pivots: *mut core::ffi::c_ulong = 0 as *mut core::ffi::c_ulong;
    let mut mt: maple_type = maple_dense;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    if min > max {
        return -EINVAL;
    }
    if size == 0 as core::ffi::c_ulong
        || max.wrapping_sub(min) < size.wrapping_sub(1 as core::ffi::c_ulong)
    {
        return -EINVAL;
    }
    if mas_is_start(mas) {
        mas_start(mas);
    } else if (*mas).offset as core::ffi::c_int >= 2 as core::ffi::c_int {
        (*mas).offset = ((*mas).offset as core::ffi::c_int - 2 as core::ffi::c_int)
            as core::ffi::c_uchar;
    } else if !mas_skip_node(mas) {
        return -EBUSY
    }
    if mas_is_none(mas) as core::ffi::c_int != 0
        || mas_is_ptr(mas) as core::ffi::c_int != 0
    {
        return mas_sparse_area(mas, min, max, size, true_0 != 0);
    }
    (*mas).index = min;
    (*mas).last = max;
    mas_awalk(mas, size);
    if mas_is_err(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        return xa_err((*mas).node as *mut core::ffi::c_void);
    }
    offset = (*mas).offset;
    node = mas_mn(mas);
    mt = mte_node_type((*mas).node);
    pivots = ma_pivots(node, mt);
    min = mas_safe_min(mas, pivots, offset);
    if (*mas).index < min {
        (*mas).index = min;
    }
    (*mas).last = ((*mas).index)
        .wrapping_add(size)
        .wrapping_sub(1 as core::ffi::c_ulong);
    (*mas).end = ma_data_end(node, mt, pivots, (*mas).max);
    return 0 as core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn mas_empty_area_rev(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
    mut size: core::ffi::c_ulong,
) -> core::ffi::c_int {
    let mut last: *mut maple_enode = (*mas).node;
    if min > max {
        return -EINVAL;
    }
    if size == 0 as core::ffi::c_ulong
        || max.wrapping_sub(min) < size.wrapping_sub(1 as core::ffi::c_ulong)
    {
        return -EINVAL;
    }
    if mas_is_start(mas) {
        mas_start(mas);
    } else if ((*mas).offset as core::ffi::c_int) < 2 as core::ffi::c_int
        && !mas_rewind_node(mas)
    {
        return -EBUSY
    }
    if (mas_is_none(mas) as core::ffi::c_int != 0
        || mas_is_ptr(mas) as core::ffi::c_int != 0) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return mas_sparse_area(mas, min, max, size, false_0 != 0)
    } else if (*mas).offset as core::ffi::c_int >= 2 as core::ffi::c_int {
        (*mas).offset = ((*mas).offset as core::ffi::c_int - 2 as core::ffi::c_int)
            as core::ffi::c_uchar;
    } else {
        (*mas).offset = mas_data_end(mas);
    }
    (*mas).index = min;
    (*mas).last = max;
    while !mas_rev_awalk(mas, size, &mut min, &mut max) {
        if last == (*mas).node {
            if !mas_rewind_node(mas) {
                return -EBUSY;
            }
        } else {
            last = (*mas).node;
        }
    }
    if mas_is_err(mas) {
        return xa_err((*mas).node as *mut core::ffi::c_void);
    }
    if ((*mas).offset as core::ffi::c_int == 31 as core::ffi::c_int) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return -EBUSY;
    }
    if max < (*mas).last {
        (*mas).last = max;
    }
    (*mas).index = ((*mas).last)
        .wrapping_sub(size)
        .wrapping_add(1 as core::ffi::c_ulong);
    (*mas).end = mas_data_end(mas);
    return 0 as core::ffi::c_int;
}
#[inline]
unsafe extern "C" fn mte_dead_leaves(
    mut enode: *mut maple_enode,
    mut mt: *mut maple_tree,
    mut slots: *mut *mut core::ffi::c_void,
) -> core::ffi::c_uchar {
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut type_0: maple_type = maple_dense;
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    let mut offset: core::ffi::c_int = 0;
    offset = 0 as core::ffi::c_int;
    while offset < *mt_slots.as_ptr().add(mte_node_type(enode) as usize) as core::ffi::c_int {
        entry = mt_slot(mt, slots, offset as core::ffi::c_uchar);
        type_0 = mte_node_type(entry as *const maple_enode);
        node = mte_to_node(entry as *const maple_enode);
        if node.is_null() || type_0 as u64 == 0 {
            break;
        }
        mte_set_node_dead(entry as *mut maple_enode);
        (*node).c2rust_unnamed.c2rust_unnamed_0.type_0 = type_0;
        mtc2r_rcu_store(
            &mut *slots.offset(offset as isize) as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            node as core::ffi::c_ulong,
        );
        offset = offset.wrapping_add(1);
    }
    return offset as core::ffi::c_uchar;
}
unsafe extern "C" fn mte_dead_walk(
    mut enode: *mut *mut maple_enode,
    mut offset: core::ffi::c_uchar,
) -> *mut *mut core::ffi::c_void {
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut next: *mut maple_node = 0 as *mut maple_node;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    next = mte_to_node(*enode);
    loop {
        *enode = next as *mut maple_enode;
        node = mte_to_node(*enode);
        slots = ma_slots(node, (*node).c2rust_unnamed.c2rust_unnamed_0.type_0);
        next = mtc2r_rcu_load(
            &mut *slots.offset(offset as isize) as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
        ) as *mut core::ffi::c_void as *mut maple_node;
        offset = 0 as core::ffi::c_uchar;
        if ma_is_leaf((*next).c2rust_unnamed.c2rust_unnamed_0.type_0) {
            break;
        }
    }
    return slots;
}
#[export_name = "mt_free_walk"]
unsafe extern "C" fn mt_free_walk(mut head: *mut rcu_head) {
    let mut current_block: u64;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut start: *mut maple_node = 0 as *mut maple_node;
    let mut enode: *mut maple_enode = 0 as *mut maple_enode;
    let mut offset: core::ffi::c_uchar = 0;
    let mut type_0: maple_type = maple_dense;
    node = ({
        let mut __mptr: *const rcu_head = head;
        (__mptr as *mut core::ffi::c_char).offset(-(8 as core::ffi::c_ulong as isize))
            as *mut maple_node
    });
    if !ma_is_leaf((*node).c2rust_unnamed.c2rust_unnamed_0.type_0) {
        start = node;
        enode = mt_mk_node(node, (*node).c2rust_unnamed.c2rust_unnamed_0.type_0);
        slots = mte_dead_walk(&mut enode, 0 as core::ffi::c_uchar);
        node = mte_to_node(enode);
        loop {
            mt_free_bulk(
                (*node).c2rust_unnamed.c2rust_unnamed_0.slot_len as size_t,
                slots,
            );
            offset = ((*node).c2rust_unnamed.c2rust_unnamed_0.parent_slot
                as core::ffi::c_int + 1 as core::ffi::c_int) as core::ffi::c_uchar;
            enode = (*node).c2rust_unnamed.c2rust_unnamed_0.piv_parent;
            if mte_to_node(enode) == node {
                current_block = 13005702763900382821;
                break;
            }
            type_0 = mte_node_type(enode);
            slots = ma_slots(mte_to_node(enode), type_0);
            if (offset as core::ffi::c_int)
                < (*mte_to_node(enode)).c2rust_unnamed.c2rust_unnamed_0.slot_len
                    as core::ffi::c_int
            {
                slots = mte_dead_walk(&mut enode, offset);
            }
            node = mte_to_node(enode);
            if !(node != start
                || ((*node).c2rust_unnamed.c2rust_unnamed_0.slot_len as core::ffi::c_int)
                    < offset as core::ffi::c_int)
            {
                current_block = 10599921512955367680;
                break;
            }
        }
        match current_block {
            13005702763900382821 => {}
            _ => {
                slots = ma_slots(node, (*node).c2rust_unnamed.c2rust_unnamed_0.type_0);
                mt_free_bulk(
                    (*node).c2rust_unnamed.c2rust_unnamed_0.slot_len as size_t,
                    slots,
                );
            }
        }
    }
    kfree(node as *const core::ffi::c_void);
}
#[inline]
unsafe extern "C" fn mte_destroy_descend(
    mut enode: *mut *mut maple_enode,
    mut mt: *mut maple_tree,
    mut prev: *mut maple_enode,
    mut offset: core::ffi::c_uchar,
) -> *mut *mut core::ffi::c_void {
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut next: *mut maple_enode = *enode;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut type_0: maple_type = maple_dense;
    let mut next_offset: core::ffi::c_uchar = 0 as core::ffi::c_uchar;
    loop {
        *enode = next;
        node = mte_to_node(*enode);
        type_0 = mte_node_type(*enode);
        slots = ma_slots(node, type_0);
        next = mt_slot_locked(mt, slots, next_offset) as *mut maple_enode;
        if mte_dead_node(next) {
            next_offset = next_offset.wrapping_add(1);
            next = mt_slot_locked(mt, slots, next_offset) as *mut maple_enode;
        }
        mte_set_node_dead(*enode);
        (*node).c2rust_unnamed.c2rust_unnamed_0.type_0 = type_0;
        (*node).c2rust_unnamed.c2rust_unnamed_0.piv_parent = prev;
        (*node).c2rust_unnamed.c2rust_unnamed_0.parent_slot = offset;
        offset = next_offset;
        next_offset = 0 as core::ffi::c_uchar;
        prev = *enode;
        if mte_is_leaf(next) {
            break;
        }
    }
    return slots;
}
unsafe extern "C" fn mt_destroy_walk(
    mut enode: *mut maple_enode,
    mut mt: *mut maple_tree,
    mut free: bool,
) {
    let mut current_block: u64;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut node: *mut maple_node = mte_to_node(enode);
    let mut start: *mut maple_enode = 0 as *mut maple_enode;
    if mte_is_leaf(enode) {
        mte_set_node_dead(enode);
        (*node).c2rust_unnamed.c2rust_unnamed_0.type_0 = mte_node_type(enode);
    } else {
        start = enode;
        slots = mte_destroy_descend(&mut enode, mt, start, 0 as core::ffi::c_uchar);
        node = mte_to_node(enode);
        loop {
            let mut type_0: maple_type = maple_dense;
            let mut offset: core::ffi::c_uchar = 0;
            let mut parent: *mut maple_enode = 0 as *mut maple_enode;
            let mut tmp: *mut maple_enode = 0 as *mut maple_enode;
            (*node).c2rust_unnamed.c2rust_unnamed_0.slot_len = mte_dead_leaves(
                enode,
                mt,
                slots,
            );
            if free {
                mt_free_bulk(
                    (*node).c2rust_unnamed.c2rust_unnamed_0.slot_len as size_t,
                    slots,
                );
            }
            offset = ((*node).c2rust_unnamed.c2rust_unnamed_0.parent_slot
                as core::ffi::c_int + 1 as core::ffi::c_int) as core::ffi::c_uchar;
            enode = (*node).c2rust_unnamed.c2rust_unnamed_0.piv_parent;
            if mte_to_node(enode) == node {
                current_block = 17412926047725195353;
                break;
            }
            type_0 = mte_node_type(enode);
            slots = ma_slots(mte_to_node(enode), type_0);
            if !(offset as core::ffi::c_int
                >= *mt_slots.as_ptr().add(type_0 as usize) as core::ffi::c_int)
            {
                tmp = mt_slot_locked(mt, slots, offset) as *mut maple_enode;
                if mte_node_type(tmp) as core::ffi::c_uint != 0
                    && !(mte_to_node(tmp)).is_null()
                {
                    parent = enode;
                    enode = tmp;
                    slots = mte_destroy_descend(&mut enode, mt, parent, offset);
                }
            }
            node = mte_to_node(enode);
            if !(start != enode) {
                current_block = 13797916685926291137;
                break;
            }
        }
        match current_block {
            17412926047725195353 => {}
            _ => {
                node = mte_to_node(enode);
                (*node).c2rust_unnamed.c2rust_unnamed_0.slot_len = mte_dead_leaves(
                    enode,
                    mt,
                    slots,
                );
                if free {
                    mt_free_bulk(
                        (*node).c2rust_unnamed.c2rust_unnamed_0.slot_len as size_t,
                        slots,
                    );
                }
            }
        }
    }
    if free {
        kfree(node as *const core::ffi::c_void);
    }
}
#[inline]
unsafe extern "C" fn mte_destroy_walk(
    mut enode: *mut maple_enode,
    mut mt: *mut maple_tree,
) {
    let mut node: *mut maple_node = mte_to_node(enode);
    if mt_in_rcu(mt) {
        mt_destroy_walk(enode, mt, false_0 != 0);
        call_rcu(
            &mut (*node).c2rust_unnamed.c2rust_unnamed_0.rcu,
            Some(mt_free_walk as unsafe extern "C" fn(*mut rcu_head) -> ()),
        );
    } else {
        mt_destroy_walk(enode, mt, true_0 != 0);
    };
}
#[no_mangle]
pub unsafe extern "C" fn mas_store(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
) -> *mut core::ffi::c_void {
    let mut wr_mas: ma_wr_state = {
        let mut init = ma_wr_state {
            mas: mas,
            node: 0 as *mut maple_node,
            r_min: 0,
            r_max: 0,
            type_0: maple_dense,
            offset_end: 0,
            pivots: 0 as *mut core::ffi::c_ulong,
            end_piv: 0,
            slots: 0 as *mut *mut core::ffi::c_void,
            entry: entry,
            content: NULL,
            vacant_height: 0 as core::ffi::c_uchar,
            sufficient_height: 0 as core::ffi::c_uchar,
        };
        init
    };
    mas_may_init_lock_check(mas);
    mas_wr_prealloc_setup(&mut wr_mas);
    (*mas).store_type = mas_wr_store_type(&mut wr_mas);
    if (*mas).mas_flags as core::ffi::c_int & MA_STATE_PREALLOC != 0 {
        mas_wr_store_entry(&mut wr_mas);
        if mas_is_err(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            loop {}
        }
        return wr_mas.content;
    }
    mas_prealloc_calc(&mut wr_mas, entry);
    if !((*mas).node_request == 0) {
        mas_alloc_nodes(
            mas,
            (((1 as core::ffi::c_ulong) << ___GFP_KSWAPD_RECLAIM_BIT as core::ffi::c_int)
                as gfp_t as core::ffi::c_uint
                | ((1 as core::ffi::c_ulong) << ___GFP_NOWARN_BIT as core::ffi::c_int)
                    as gfp_t as core::ffi::c_uint) as gfp_t,
        );
        if mas_is_err(mas) {
            return NULL;
        }
    }
    mas_wr_store_entry(&mut wr_mas);
    mas_destroy(mas);
    return wr_mas.content;
}
#[no_mangle]
pub unsafe extern "C" fn mas_store_gfp(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut index: core::ffi::c_ulong = (*mas).index;
    let mut last: core::ffi::c_ulong = (*mas).last;
    let mut wr_mas: ma_wr_state = {
        let mut init = ma_wr_state {
            mas: mas,
            node: 0 as *mut maple_node,
            r_min: 0,
            r_max: 0,
            type_0: maple_dense,
            offset_end: 0,
            pivots: 0 as *mut core::ffi::c_ulong,
            end_piv: 0,
            slots: 0 as *mut *mut core::ffi::c_void,
            entry: entry,
            content: NULL,
            vacant_height: 0 as core::ffi::c_uchar,
            sufficient_height: 0 as core::ffi::c_uchar,
        };
        init
    };
    let mut ret: core::ffi::c_int = 0 as core::ffi::c_int;
    mas_may_init_lock_check(mas);
    loop {
        mas_wr_preallocate(&mut wr_mas, entry);
        if !(mas_nomem(mas, gfp) as core::ffi::c_int as core::ffi::c_long != 0) {
            break;
        }
        if entry.is_null() {
            __mas_set_range(mas, index, last);
        }
    }
    if mas_is_err(mas) {
        ret = xa_err((*mas).node as *mut core::ffi::c_void);
    } else {
        mas_wr_store_entry(&mut wr_mas);
    }
    mas_destroy(mas);
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn mas_store_prealloc(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
) {
    let mut wr_mas: ma_wr_state = {
        let mut init = ma_wr_state {
            mas: mas,
            node: 0 as *mut maple_node,
            r_min: 0,
            r_max: 0,
            type_0: maple_dense,
            offset_end: 0,
            pivots: 0 as *mut core::ffi::c_ulong,
            end_piv: 0,
            slots: 0 as *mut *mut core::ffi::c_void,
            entry: entry,
            content: NULL,
            vacant_height: 0 as core::ffi::c_uchar,
            sufficient_height: 0 as core::ffi::c_uchar,
        };
        init
    };
    mas_lock_check(mas);
    if (*mas).store_type as core::ffi::c_uint
        == wr_store_root as core::ffi::c_int as core::ffi::c_uint
    {
        mas_wr_prealloc_setup(&mut wr_mas);
    } else {
        mas_wr_walk_descend(&mut wr_mas);
        if (*mas).store_type as core::ffi::c_uint
            != wr_spanning_store as core::ffi::c_int as core::ffi::c_uint
        {
            wr_mas.content = mas_slot_locked(mas, wr_mas.slots, (*mas).offset);
            mas_wr_end_piv(&mut wr_mas);
        }
    }
    mas_wr_store_entry(&mut wr_mas);
    if mas_is_err(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        loop {}
    }
    mas_destroy(mas);
}
#[no_mangle]
pub unsafe extern "C" fn mas_preallocate(
    mut mas: *mut ma_state,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut wr_mas: ma_wr_state = {
        let mut init = ma_wr_state {
            mas: mas,
            node: 0 as *mut maple_node,
            r_min: 0,
            r_max: 0,
            type_0: maple_dense,
            offset_end: 0,
            pivots: 0 as *mut core::ffi::c_ulong,
            end_piv: 0,
            slots: 0 as *mut *mut core::ffi::c_void,
            entry: entry,
            content: NULL,
            vacant_height: 0 as core::ffi::c_uchar,
            sufficient_height: 0 as core::ffi::c_uchar,
        };
        init
    };
    mas_may_init_lock_check(mas);
    mas_wr_prealloc_setup(&mut wr_mas);
    (*mas).store_type = mas_wr_store_type(&mut wr_mas);
    mas_prealloc_calc(&mut wr_mas, entry);
    if !((*mas).node_request == 0) {
        (*mas).mas_flags = ((*mas).mas_flags as core::ffi::c_int & !MA_STATE_PREALLOC)
            as core::ffi::c_uchar;
        mas_alloc_nodes(mas, gfp);
        if mas_is_err(mas) {
            let mut ret: core::ffi::c_int = xa_err(
                (*mas).node as *mut core::ffi::c_void,
            );
            (*mas).node_request = 0 as core::ffi::c_ulong;
            mas_destroy(mas);
            mas_reset(mas);
            return ret;
        }
    }
    (*mas).mas_flags = ((*mas).mas_flags as core::ffi::c_int | MA_STATE_PREALLOC)
        as core::ffi::c_uchar;
    return 0 as core::ffi::c_int;
}
#[no_mangle]
pub unsafe extern "C" fn mas_destroy(mut mas: *mut ma_state) {
    (*mas).mas_flags = ((*mas).mas_flags as core::ffi::c_int & !MA_STATE_PREALLOC)
        as core::ffi::c_uchar;
    mas_empty_nodes(mas);
}
#[export_name = "mas_may_activate"]
unsafe extern "C" fn mas_may_activate(mut mas: *mut ma_state) {
    if ((*mas).node).is_null() {
        (*mas).status = ma_start;
    } else if (*mas).index > (*mas).max || (*mas).index < (*mas).min {
        (*mas).status = ma_start;
    } else {
        (*mas).status = ma_active;
        mas_lock_check(mas);
    };
}
unsafe extern "C" fn mas_next_setup(
    mut mas: *mut ma_state,
    mut max: core::ffi::c_ulong,
    mut entry: *mut *mut core::ffi::c_void,
) -> bool {
    let mut was_none: bool = mas_is_none(mas);
    if ((*mas).last >= max) as core::ffi::c_int as core::ffi::c_long != 0 {
        (*mas).status = ma_overflow;
        return true_0 != 0;
    }
    let mut current_block_14: u64;
    match (*mas).status as core::ffi::c_uint {
        0 => return false_0 != 0,
        3 | 4 => {
            (*mas).status = ma_start;
            current_block_14 = 630146290997677293;
        }
        1 => {
            current_block_14 = 630146290997677293;
        }
        5 => {
            mas_may_activate(mas);
            current_block_14 = 10048703153582371463;
        }
        6 => {
            mas_may_activate(mas);
            *entry = mas_walk(mas);
            if !(*entry).is_null() {
                return true_0 != 0;
            }
            current_block_14 = 10048703153582371463;
        }
        7 => return true_0 != 0,
        2 | _ => {
            current_block_14 = 10048703153582371463;
        }
    }
    match current_block_14 {
        630146290997677293 => {
            mas_walk(mas);
        }
        _ => {}
    }
    if mas_is_active(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        return false_0 != 0;
    }
    if mas_is_ptr(mas) {
        *entry = NULL;
        if was_none as core::ffi::c_int != 0 && (*mas).index == 0 as core::ffi::c_ulong {
            (*mas).last = 0 as core::ffi::c_ulong;
            (*mas).index = (*mas).last;
            return true_0 != 0;
        }
        (*mas).index = 1 as core::ffi::c_ulong;
        (*mas).last = ULONG_MAX;
        (*mas).status = ma_none;
        return true_0 != 0;
    }
    if mas_is_none(mas) {
        return true_0 != 0;
    }
    return false_0 != 0;
}
#[no_mangle]
pub unsafe extern "C" fn mas_next(
    mut mas: *mut ma_state,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_next_setup(mas, max, &mut entry) {
        return entry;
    }
    return mas_next_slot(mas, max, false_0 != 0);
}
#[no_mangle]
pub unsafe extern "C" fn mas_next_range(
    mut mas: *mut ma_state,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_next_setup(mas, max, &mut entry) {
        return entry;
    }
    return mas_next_slot(mas, max, true_0 != 0);
}
#[no_mangle]
pub unsafe extern "C" fn mt_next(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: index,
            last: index,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    mtc2r_rcu_read_lock();
    entry = mas_next(&mut mas, max);
    mtc2r_rcu_read_unlock();
    return entry;
}
unsafe extern "C" fn mas_prev_setup(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
    mut entry: *mut *mut core::ffi::c_void,
) -> bool {
    if ((*mas).index <= min) as core::ffi::c_int as core::ffi::c_long != 0 {
        (*mas).status = ma_underflow;
        return true_0 != 0;
    }
    match (*mas).status as core::ffi::c_uint {
        0 => return false_0 != 0,
        3 | 4 => {
            (*mas).status = ma_start;
        }
        6 => {
            mas_may_activate(mas);
        }
        5 => {
            mas_may_activate(mas);
            *entry = mas_walk(mas);
            if !(*entry).is_null() {
                return true_0 != 0;
            }
        }
        7 => return true_0 != 0,
        1 | 2 | _ => {}
    }
    if mas_is_start(mas) {
        mas_walk(mas);
    }
    if mas_is_ptr(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        if (*mas).index == 0 {
            (*mas).status = ma_none;
            return true_0 != 0;
        }
        (*mas).last = 0 as core::ffi::c_ulong;
        (*mas).index = (*mas).last;
        *entry = mas_root(mas);
        return true_0 != 0;
    }
    if mas_is_none(mas) {
        if (*mas).index != 0 {
            (*mas).last = 0 as core::ffi::c_ulong;
            (*mas).index = (*mas).last;
            (*mas).status = ma_root;
            *entry = mas_root(mas);
            return true_0 != 0;
        }
        return true_0 != 0;
    }
    return false_0 != 0;
}
#[no_mangle]
pub unsafe extern "C" fn mas_prev(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_prev_setup(mas, min, &mut entry) {
        return entry;
    }
    return mas_prev_slot(mas, min, false_0 != 0);
}
#[no_mangle]
pub unsafe extern "C" fn mas_prev_range(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_prev_setup(mas, min, &mut entry) {
        return entry;
    }
    return mas_prev_slot(mas, min, true_0 != 0);
}
#[no_mangle]
pub unsafe extern "C" fn mt_prev(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
    mut min: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: index,
            last: index,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    mtc2r_rcu_read_lock();
    entry = mas_prev(&mut mas, min);
    mtc2r_rcu_read_unlock();
    return entry;
}
#[no_mangle]
pub unsafe extern "C" fn mas_pause(mut mas: *mut ma_state) {
    mas_lock_check(mas);
    (*mas).status = ma_pause;
    (*mas).node = 0 as *mut maple_enode;
}
#[inline(always)]
unsafe extern "C" fn mas_find_setup(
    mut mas: *mut ma_state,
    mut max: core::ffi::c_ulong,
    mut entry: *mut *mut core::ffi::c_void,
) -> bool {
    match (*mas).status as core::ffi::c_uint {
        0 => {
            if (*mas).last < max {
                return false_0 != 0;
            }
            return true_0 != 0;
        }
        4 => {
            if ((*mas).last >= max) as core::ffi::c_int as core::ffi::c_long != 0 {
                return true_0 != 0;
            }
            (*mas).last = ((*mas).last).wrapping_add(1);
            (*mas).index = (*mas).last;
            (*mas).status = ma_start;
        }
        3 => {
            if ((*mas).last >= max) as core::ffi::c_int as core::ffi::c_long != 0 {
                return true_0 != 0;
            }
            (*mas).index = (*mas).last;
            (*mas).status = ma_start;
        }
        6 => {
            if ((*mas).index >= max) as core::ffi::c_int as core::ffi::c_long != 0 {
                (*mas).status = ma_overflow;
                return true_0 != 0;
            }
            mas_may_activate(mas);
            *entry = mas_walk(mas);
            if !(*entry).is_null() {
                return true_0 != 0;
            }
        }
        5 => {
            if ((*mas).last >= max) as core::ffi::c_int as core::ffi::c_long != 0 {
                return true_0 != 0;
            }
            mas_may_activate(mas);
            *entry = mas_walk(mas);
            if !(*entry).is_null() {
                return true_0 != 0;
            }
        }
        7 => return true_0 != 0,
        1 | 2 | _ => {}
    }
    if mas_is_start(mas) {
        if (*mas).index > max {
            return true_0 != 0;
        }
        *entry = mas_walk(mas);
        if !(*entry).is_null() {
            return true_0 != 0;
        }
    }
    if mas_is_ptr(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        (*mas).status = ma_none;
        (*mas).index = 1 as core::ffi::c_ulong;
        (*mas).last = ULONG_MAX;
        return true_0 != 0;
    } else {
        if mas_is_none(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            return true_0 != 0;
        }
        if (*mas).index == max {
            return true_0 != 0;
        }
        return false_0 != 0;
    };
}
#[no_mangle]
pub unsafe extern "C" fn mas_find(
    mut mas: *mut ma_state,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_find_setup(mas, max, &mut entry) {
        return entry;
    }
    entry = mas_next_slot(mas, max, false_0 != 0);
    (*mas).status = ma_active;
    return entry;
}
#[no_mangle]
pub unsafe extern "C" fn mas_find_range(
    mut mas: *mut ma_state,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_find_setup(mas, max, &mut entry) {
        return entry;
    }
    return mas_next_slot(mas, max, true_0 != 0);
}
unsafe extern "C" fn mas_find_rev_setup(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
    mut entry: *mut *mut core::ffi::c_void,
) -> bool {
    let mut current_block: u64;
    match (*mas).status as core::ffi::c_uint {
        0 => {
            current_block = 18346724942548136989;
        }
        4 => {
            if ((*mas).index <= min) as core::ffi::c_int as core::ffi::c_long != 0 {
                (*mas).status = ma_underflow;
                return true_0 != 0;
            }
            (*mas).index = ((*mas).index).wrapping_sub(1);
            (*mas).last = (*mas).index;
            (*mas).status = ma_start;
            current_block = 8457315219000651999;
        }
        3 => {
            if (*mas).index <= min {
                current_block = 9697376484089723457;
            } else {
                (*mas).last = (*mas).index;
                (*mas).status = ma_start;
                current_block = 8457315219000651999;
            }
        }
        5 => {
            if ((*mas).index <= min) as core::ffi::c_int as core::ffi::c_long != 0 {
                (*mas).status = ma_underflow;
                return true_0 != 0;
            }
            (*mas).status = ma_active;
            current_block = 8457315219000651999;
        }
        6 => {
            if ((*mas).index <= min) as core::ffi::c_int as core::ffi::c_long != 0 {
                return true_0 != 0;
            }
            (*mas).status = ma_active;
            current_block = 8457315219000651999;
        }
        7 => return true_0 != 0,
        1 | 2 | _ => {
            current_block = 8457315219000651999;
        }
    }
    match current_block {
        8457315219000651999 => {
            if mas_is_start(mas) {
                if (*mas).index < min {
                    return true_0 != 0;
                }
                *entry = mas_walk(mas);
                if !(*entry).is_null() {
                    return true_0 != 0;
                }
            }
            if mas_is_ptr(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
                current_block = 9697376484089723457;
            } else {
                if mas_is_none(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
                    (*mas).index = 0 as core::ffi::c_ulong;
                    (*mas).last = (*mas).index;
                    (*mas).status = ma_root;
                    *entry = mas_root(mas);
                    return true_0 != 0;
                }
                current_block = 18346724942548136989;
            }
        }
        _ => {}
    }
    match current_block {
        18346724942548136989 => {
            if (*mas).index < min {
                return true_0 != 0;
            }
            return false_0 != 0;
        }
        _ => {
            (*mas).status = ma_none;
            return true_0 != 0;
        }
    };
}
#[no_mangle]
pub unsafe extern "C" fn mas_find_rev(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_find_rev_setup(mas, min, &mut entry) {
        return entry;
    }
    return mas_prev_slot(mas, min, false_0 != 0);
}
#[no_mangle]
pub unsafe extern "C" fn mas_find_range_rev(
    mut mas: *mut ma_state,
    mut min: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    mas_may_init_lock_check(mas);
    if mas_find_rev_setup(mas, min, &mut entry) {
        return entry;
    }
    return mas_prev_slot(mas, min, true_0 != 0);
}
#[no_mangle]
pub unsafe extern "C" fn mas_erase(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    let mut index: core::ffi::c_ulong = (*mas).index;
    let mut wr_mas: ma_wr_state = {
        let mut init = ma_wr_state {
            mas: mas,
            node: 0 as *mut maple_node,
            r_min: 0,
            r_max: 0,
            type_0: maple_dense,
            offset_end: 0,
            pivots: 0 as *mut core::ffi::c_ulong,
            end_piv: 0,
            slots: 0 as *mut *mut core::ffi::c_void,
            entry: 0 as *mut core::ffi::c_void,
            content: NULL,
            vacant_height: 0 as core::ffi::c_uchar,
            sufficient_height: 0 as core::ffi::c_uchar,
        };
        init
    };
    mt_external_lock((*mas).tree);
    mas_make_walkable(mas);
    loop {
        entry = mas_state_walk(mas);
        if entry.is_null() {
            break;
        }
        mas_reset(mas);
        mas_wr_preallocate(&mut wr_mas, NULL);
        if mas_nomem_nofail(mas, index, index) {
            continue;
        }
        mas_wr_store_entry(&mut wr_mas);
        break;
    }
    mas_destroy(mas);
    return entry;
}
#[no_mangle]
pub unsafe extern "C" fn mas_nomem(mut mas: *mut ma_state, mut gfp: gfp_t) -> bool {
    if ((*mas).node
        != ((-(12 as core::ffi::c_int) as core::ffi::c_ulong) << 2 as core::ffi::c_int
            | 2 as core::ffi::c_ulong) as *mut maple_enode) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return false_0 != 0;
    }
    ({
        let mut __ret_warn_on: core::ffi::c_int = (!gfpflags_allow_blocking(gfp)
            && mt_external_lock((*mas).tree) as core::ffi::c_int != 0)
            as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    });
    if gfpflags_allow_blocking(gfp) as core::ffi::c_int != 0
        && !mt_external_lock((*mas).tree)
    {
        _raw_spin_unlock(&mut (*(*mas).tree).c2rust_unnamed.ma_lock);
        mas_alloc_nodes(mas, gfp);
        _raw_spin_lock(&mut (*(*mas).tree).c2rust_unnamed.ma_lock);
    } else {
        mas_alloc_nodes(mas, gfp);
    }
    if ((*mas).sheaf).is_null() && ((*mas).alloc).is_null() {
        return false_0 != 0;
    }
    mas_reset(mas);
    return true_0 != 0;
}
#[no_mangle]
pub unsafe extern "C" fn mas_nomem_nofail(
    mut mas: *mut ma_state,
    mut index: core::ffi::c_ulong,
    mut last: core::ffi::c_ulong,
) -> bool {
    let mut gfp: gfp_t = GFP_KERNEL;
    if ((*mas).node
        != ((-(12 as core::ffi::c_int) as core::ffi::c_ulong) << 2 as core::ffi::c_int
            | 2 as core::ffi::c_ulong) as *mut maple_enode) as core::ffi::c_int
        as core::ffi::c_long != 0
    {
        return false_0 != 0;
    }
    gfp = (((1 as core::ffi::c_ulong) << ___GFP_DIRECT_RECLAIM_BIT as core::ffi::c_int
        | (1 as core::ffi::c_ulong) << ___GFP_KSWAPD_RECLAIM_BIT as core::ffi::c_int)
        as gfp_t as core::ffi::c_uint
        | ((1 as core::ffi::c_ulong) << ___GFP_IO_BIT as core::ffi::c_int) as gfp_t
            as core::ffi::c_uint
        | ((1 as core::ffi::c_ulong) << ___GFP_FS_BIT as core::ffi::c_int) as gfp_t
            as core::ffi::c_uint
        | ((1 as core::ffi::c_ulong) << ___GFP_NOFAIL_BIT as core::ffi::c_int) as gfp_t
            as core::ffi::c_uint) as gfp_t;
    if !mt_external_lock((*mas).tree) {
        _raw_spin_unlock(&mut (*(*mas).tree).c2rust_unnamed.ma_lock);
        mas_alloc_nodes(mas, gfp);
        _raw_spin_lock(&mut (*(*mas).tree).c2rust_unnamed.ma_lock);
    } else {
        mas_alloc_nodes(mas, gfp);
    }
    mas_set_range(mas, index, last);
    return true_0 != 0;
}
#[no_mangle]
pub unsafe extern "C" fn maple_tree_init() {
    let mut args: kmem_cache_args = {
        let mut init = kmem_cache_args {
            align: ::core::mem::size_of::<maple_node>() as core::ffi::c_uint,
            useroffset: 0,
            usersize: 0,
            freeptr_offset: 0,
            use_freeptr_offset: false,
            ctor: None,
            sheaf_capacity: 32 as core::ffi::c_uint,
        };
        init
    };
    maple_node_cache = __kmem_cache_create_args(
        b"maple_node\0" as *const u8 as *const core::ffi::c_char,
        ::core::mem::size_of::<maple_node>() as core::ffi::c_uint,
        &mut args,
        (1 as slab_flags_t) << _SLAB_PANIC as core::ffi::c_int,
    );
}
#[no_mangle]
pub unsafe extern "C" fn mtree_load(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: index,
            last: index,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    mtc2r_rcu_read_lock();
    loop {
        entry = mas_start(&mut mas) as *mut core::ffi::c_void;
        if mas_is_none(&mut mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            break;
        }
        if mas_is_ptr(&mut mas) as core::ffi::c_int as core::ffi::c_long != 0 {
            if index != 0 {
                entry = NULL;
            }
            break;
        } else {
            entry = mtree_lookup_walk(&mut mas);
            if !(entry.is_null()
                && mas_is_start(&mut mas) as core::ffi::c_int as core::ffi::c_long != 0)
            {
                break;
            }
        }
    }
    mtc2r_rcu_read_unlock();
    if xa_is_zero(entry) {
        return NULL;
    }
    return entry;
}
#[no_mangle]
pub unsafe extern "C" fn mtree_store_range(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
    mut last: core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: index,
            last: last,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    let mut ret: core::ffi::c_int = 0 as core::ffi::c_int;
    if ({
        let mut __ret_warn_on: core::ffi::c_int = xa_is_advanced(entry)
            as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    }) != 0
    {
        return -EINVAL;
    }
    if index > last {
        return -EINVAL;
    }
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    ret = mas_store_gfp(&mut mas, entry, gfp);
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn mtree_store(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    return mtree_store_range(mt, index, index, entry, gfp);
}
#[no_mangle]
pub unsafe extern "C" fn mtree_insert_range(
    mut mt: *mut maple_tree,
    mut first: core::ffi::c_ulong,
    mut last: core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut ms: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: first,
            last: last,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    let mut ret: core::ffi::c_int = 0 as core::ffi::c_int;
    if ({
        let mut __ret_warn_on: core::ffi::c_int = xa_is_advanced(entry)
            as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    }) != 0
    {
        return -EINVAL;
    }
    if first > last {
        return -EINVAL;
    }
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    loop {
        mas_insert(&mut ms, entry);
        if !mas_nomem(&mut ms, gfp) {
            break;
        }
    }
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
    if mas_is_err(&mut ms) {
        ret = xa_err(ms.node as *mut core::ffi::c_void);
    }
    mas_destroy(&mut ms);
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn mtree_insert(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    return mtree_insert_range(mt, index, index, entry, gfp);
}
#[no_mangle]
pub unsafe extern "C" fn mtree_alloc_range(
    mut mt: *mut maple_tree,
    mut startp: *mut core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut size: core::ffi::c_ulong,
    mut min: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut ret: core::ffi::c_int = 0 as core::ffi::c_int;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    if !mt_is_alloc(mt) {
        return -EINVAL;
    }
    if ({
        let mut __ret_warn_on: core::ffi::c_int = mt_is_reserved(entry)
            as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    }) != 0
    {
        return -EINVAL;
    }
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    loop {
        ret = mas_empty_area(&mut mas, min, max, size);
        if ret != 0 {
            break;
        }
        mas_insert(&mut mas, entry);
        if mas_nomem(&mut mas, gfp) {
            continue;
        }
        if mas_is_err(&mut mas) {
            ret = xa_err(mas.node as *mut core::ffi::c_void);
        } else {
            *startp = mas.index;
        }
        break;
    }
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
    mas_destroy(&mut mas);
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn mtree_alloc_cyclic(
    mut mt: *mut maple_tree,
    mut startp: *mut core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut range_lo: core::ffi::c_ulong,
    mut range_hi: core::ffi::c_ulong,
    mut next: *mut core::ffi::c_ulong,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut ret: core::ffi::c_int = 0;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    if !mt_is_alloc(mt) {
        return -EINVAL;
    }
    if ({
        let mut __ret_warn_on: core::ffi::c_int = mt_is_reserved(entry)
            as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    }) != 0
    {
        return -EINVAL;
    }
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    ret = mas_alloc_cyclic(&mut mas, startp, entry, range_lo, range_hi, next, gfp);
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn mtree_alloc_rrange(
    mut mt: *mut maple_tree,
    mut startp: *mut core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut size: core::ffi::c_ulong,
    mut min: core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut ret: core::ffi::c_int = 0 as core::ffi::c_int;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    if !mt_is_alloc(mt) {
        return -EINVAL;
    }
    if ({
        let mut __ret_warn_on: core::ffi::c_int = mt_is_reserved(entry)
            as core::ffi::c_int;
        (__ret_warn_on != 0) as core::ffi::c_int as core::ffi::c_long
    }) != 0
    {
        return -EINVAL;
    }
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    loop {
        ret = mas_empty_area_rev(&mut mas, min, max, size);
        if ret != 0 {
            break;
        }
        mas_insert(&mut mas, entry);
        if mas_nomem(&mut mas, gfp) {
            continue;
        }
        if mas_is_err(&mut mas) {
            ret = xa_err(mas.node as *mut core::ffi::c_void);
        } else {
            *startp = mas.index;
        }
        break;
    }
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
    mas_destroy(&mut mas);
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn mtree_erase(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut entry: *mut core::ffi::c_void = NULL;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: index,
            last: index,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    entry = mas_erase(&mut mas);
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
    return entry;
}
#[export_name = "mas_dup_free"]
unsafe extern "C" fn mas_dup_free(mut mas: *mut ma_state) {
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut type_0: maple_type = maple_dense;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut count: core::ffi::c_uchar = 0;
    let mut i: core::ffi::c_uchar = 0;
    if mas_is_none(mas) {
        return;
    }
    while !mte_is_root((*mas).node) {
        mas_ascend(mas);
        if (*mas).offset != 0 {
            (*mas).offset = ((*mas).offset).wrapping_sub(1);
            loop {
                mas_descend(mas);
                (*mas).offset = mas_data_end(mas);
                if mte_is_leaf((*mas).node) {
                    break;
                }
            }
            mas_ascend(mas);
        }
        node = mte_to_node((*mas).node);
        type_0 = mte_node_type((*mas).node);
        slots = ma_slots(node, type_0);
        count = (mas_data_end(mas) as core::ffi::c_int + 1 as core::ffi::c_int)
            as core::ffi::c_uchar;
        i = 0 as core::ffi::c_uchar;
        while (i as core::ffi::c_int) < count as core::ffi::c_int {
            *(slots as *mut core::ffi::c_ulong).offset(i as isize) &= !MAPLE_NODE_MASK;
            i = i.wrapping_add(1);
        }
        mt_free_bulk(count as size_t, slots);
    }
    node = mte_to_node((*mas).node);
    kfree(node as *const core::ffi::c_void);
}
#[inline]
unsafe extern "C" fn mas_copy_node(
    mut mas: *mut ma_state,
    mut new_mas: *mut ma_state,
    mut parent: *mut maple_pnode,
) {
    let mut node: *mut maple_node = mte_to_node((*mas).node);
    let mut new_node: *mut maple_node = mte_to_node((*new_mas).node);
    let mut val: core::ffi::c_ulong = 0;
    mtc2r_memcpy(
        new_node as *mut core::ffi::c_void,
        node as *const core::ffi::c_void,
        ::core::mem::size_of::<maple_node>() as size_t,
    );
    val = (*node).c2rust_unnamed.c2rust_unnamed.parent as core::ffi::c_ulong
        & MAPLE_NODE_MASK;
    (*new_node).c2rust_unnamed.c2rust_unnamed.parent = (val
        | parent as core::ffi::c_ulong) as *mut maple_pnode;
}
#[inline]
unsafe extern "C" fn mas_dup_alloc(
    mut mas: *mut ma_state,
    mut new_mas: *mut ma_state,
    mut gfp: gfp_t,
) {
    let mut node: *mut maple_node = mte_to_node((*mas).node);
    let mut new_node: *mut maple_node = mte_to_node((*new_mas).node);
    let mut type_0: maple_type = maple_dense;
    let mut count: core::ffi::c_uchar = 0;
    let mut i: core::ffi::c_uchar = 0;
    let mut slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut new_slots: *mut *mut core::ffi::c_void = 0 as *mut *mut core::ffi::c_void;
    let mut val: core::ffi::c_ulong = 0;
    type_0 = mte_node_type((*mas).node);
    new_slots = ma_slots(new_node, type_0);
    (*mas).node_request = (mas_data_end(mas) as core::ffi::c_int + 1 as core::ffi::c_int)
        as core::ffi::c_ulong;
    count = (*mas).node_request as core::ffi::c_uchar;
    mas_alloc_nodes(mas, gfp);
    if mas_is_err(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        return;
    }
    slots = ma_slots(node, type_0);
    i = 0 as core::ffi::c_uchar;
    while (i as core::ffi::c_int) < count as core::ffi::c_int {
        val = mt_slot_locked((*mas).tree, slots, i) as core::ffi::c_ulong;
        val &= MAPLE_NODE_MASK;
        mtc2r_rcu_init(
            &mut *new_slots.offset(i as isize) as *mut *mut core::ffi::c_void
                as *mut core::ffi::c_ulong,
            (mas_pop_node(mas) as core::ffi::c_ulong | val) as *mut maple_node
                as core::ffi::c_ulong,
        );
        i = i.wrapping_add(1);
    }
}
#[inline]
unsafe extern "C" fn mas_dup_build(
    mut mas: *mut ma_state,
    mut new_mas: *mut ma_state,
    mut gfp: gfp_t,
) {
    let mut current_block: u64;
    let mut node: *mut maple_node = 0 as *mut maple_node;
    let mut parent: *mut maple_pnode = 0 as *mut maple_pnode;
    let mut root: *mut maple_enode = 0 as *mut maple_enode;
    let mut type_0: maple_type = maple_dense;
    if (mt_attr((*mas).tree) != mt_attr((*new_mas).tree)) as core::ffi::c_int
        as core::ffi::c_long != 0
        || !mtree_empty((*new_mas).tree) as core::ffi::c_int as core::ffi::c_long != 0
    {
        mas_set_err(mas, -EINVAL as core::ffi::c_long);
        return;
    }
    root = mas_start(mas);
    if mas_is_ptr(mas) as core::ffi::c_int != 0
        || mas_is_none(mas) as core::ffi::c_int != 0
    {
        current_block = 17964475251718696493;
    } else {
        node = mt_alloc_one(gfp);
        if node.is_null() {
            (*new_mas).status = ma_none;
            mas_set_err(mas, -ENOMEM as core::ffi::c_long);
            return;
        }
        type_0 = mte_node_type((*mas).node);
        root = mt_mk_node(node, type_0);
        (*new_mas).node = root;
        (*new_mas).min = 0 as core::ffi::c_ulong;
        (*new_mas).max = ULONG_MAX;
        root = mte_mk_root(root) as *mut maple_enode;
        loop {
            mas_copy_node(mas, new_mas, parent);
            if !mte_is_leaf((*mas).node) {
                mas_dup_alloc(mas, new_mas, gfp);
                if mas_is_err(mas) as core::ffi::c_int as core::ffi::c_long != 0 {
                    current_block = 12896558045783963107;
                    break;
                }
            } else {
                if (*mas).max == ULONG_MAX {
                    current_block = 2369064816345231020;
                    break;
                }
                loop {
                    mas_ascend(mas);
                    mas_ascend(new_mas);
                    if !((*mas).offset as core::ffi::c_int
                        == mas_data_end(mas) as core::ffi::c_int)
                    {
                        break;
                    }
                }
                (*mas).offset = ((*mas).offset).wrapping_add(1);
                (*new_mas).offset = ((*new_mas).offset).wrapping_add(1);
            }
            mas_descend(mas);
            parent = mte_to_node((*new_mas).node) as *mut maple_pnode;
            mas_descend(new_mas);
            (*mas).offset = 0 as core::ffi::c_uchar;
            (*new_mas).offset = 0 as core::ffi::c_uchar;
        }
        match current_block {
            12896558045783963107 => {}
            _ => {
                let ref mut fresh13 = (*mte_to_node(root))
                    .c2rust_unnamed
                    .c2rust_unnamed
                    .parent;
                *fresh13 = ((*new_mas).tree as core::ffi::c_ulong
                    | 1 as core::ffi::c_ulong) as *mut maple_pnode;
                current_block = 17964475251718696493;
            }
        }
    }
    match current_block {
        17964475251718696493 => {
            (*(*new_mas).tree).ma_flags = (*(*mas).tree).ma_flags;
            mtc2r_rcu_store(
                &mut (*(*new_mas).tree).ma_root as *mut *mut core::ffi::c_void
                    as *mut core::ffi::c_ulong,
                root as core::ffi::c_ulong,
            );
        }
        _ => {}
    }
    mas_empty_nodes(mas);
}
#[no_mangle]
pub unsafe extern "C" fn __mt_dup(
    mut mt: *mut maple_tree,
    mut new: *mut maple_tree,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut ret: core::ffi::c_int = 0 as core::ffi::c_int;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    let mut new_mas: ma_state = {
        let mut init = ma_state {
            tree: new,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    mas_dup_build(&mut mas, &mut new_mas, gfp);
    if mas_is_err(&mut mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        ret = xa_err(mas.node as *mut core::ffi::c_void);
        if ret == -ENOMEM {
            mas_dup_free(&mut new_mas);
        }
    }
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn mtree_dup(
    mut mt: *mut maple_tree,
    mut new: *mut maple_tree,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    let mut ret: core::ffi::c_int = 0 as core::ffi::c_int;
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    let mut new_mas: ma_state = {
        let mut init = ma_state {
            tree: new,
            index: 0 as core::ffi::c_ulong,
            last: 0 as core::ffi::c_ulong,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    _raw_spin_lock(&mut (*new_mas.tree).c2rust_unnamed.ma_lock);
    _raw_spin_lock(&mut (*mas.tree).c2rust_unnamed.ma_lock);
    mas_dup_build(&mut mas, &mut new_mas, gfp);
    _raw_spin_unlock(&mut (*mas.tree).c2rust_unnamed.ma_lock);
    if mas_is_err(&mut mas) as core::ffi::c_int as core::ffi::c_long != 0 {
        ret = xa_err(mas.node as *mut core::ffi::c_void);
        if ret == -ENOMEM {
            mas_dup_free(&mut new_mas);
        }
    }
    _raw_spin_unlock(&mut (*new_mas.tree).c2rust_unnamed.ma_lock);
    return ret;
}
#[no_mangle]
pub unsafe extern "C" fn __mt_destroy(mut mt: *mut maple_tree) {
    let mut root: *mut core::ffi::c_void = mt_root_locked(mt);
    mtc2r_rcu_store(
        &mut (*mt).ma_root as *mut *mut core::ffi::c_void as *mut core::ffi::c_ulong,
        0 as *mut core::ffi::c_void as core::ffi::c_ulong,
    );
    if xa_is_node(root) {
        mte_destroy_walk(root as *mut maple_enode, mt);
    }
    (*mt).ma_flags = mt_attr(mt);
}
#[no_mangle]
pub unsafe extern "C" fn mtree_destroy(mut mt: *mut maple_tree) {
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    __mt_destroy(mt);
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
}
#[no_mangle]
pub unsafe extern "C" fn mt_find(
    mut mt: *mut maple_tree,
    mut index: *mut core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    let mut mas: ma_state = {
        let mut init = ma_state {
            tree: mt,
            index: *index,
            last: *index,
            node: 0 as *mut maple_enode,
            min: 0 as core::ffi::c_ulong,
            max: ULONG_MAX,
            sheaf: 0 as *mut slab_sheaf,
            alloc: 0 as *mut maple_node,
            node_request: 0 as core::ffi::c_ulong,
            status: ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0 as core::ffi::c_uchar,
            end: 0,
            store_type: wr_invalid,
        };
        init
    };
    let mut entry: *mut core::ffi::c_void = 0 as *mut core::ffi::c_void;
    if *index > max {
        return NULL;
    }
    mtc2r_rcu_read_lock();
    loop {
        entry = mas_state_walk(&mut mas);
        if !mas_is_start(&mut mas) {
            break;
        }
    }
    if xa_is_zero(entry) as core::ffi::c_int as core::ffi::c_long != 0 {
        entry = NULL;
    }
    if entry.is_null() {
        while mas_is_active(&mut mas) as core::ffi::c_int != 0 && mas.last < max {
            entry = mas_next_slot(&mut mas, max, false_0 != 0);
            if (!entry.is_null() && !xa_is_zero(entry)) as core::ffi::c_int
                as core::ffi::c_long != 0
            {
                break;
            }
        }
        if xa_is_zero(entry) as core::ffi::c_int as core::ffi::c_long != 0 {
            entry = NULL;
        }
    }
    mtc2r_rcu_read_unlock();
    if !entry.is_null() as core::ffi::c_int as core::ffi::c_long != 0 {
        *index = (mas.last).wrapping_add(1 as core::ffi::c_ulong);
    }
    return entry;
}
#[no_mangle]
pub unsafe extern "C" fn mt_find_after(
    mut mt: *mut maple_tree,
    mut index: *mut core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    if *index == 0 {
        return NULL;
    }
    return mt_find(mt, index, max);
}
pub const __LONG_MAX__: core::ffi::c_long = 9223372036854775807 as core::ffi::c_long;

#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_mas_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_alloc_cyclic",
    "__export_symbol_mas_walk:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_walk",
    "__export_symbol_mas_empty_area:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_empty_area",
    "__export_symbol_mas_empty_area_rev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_empty_area_rev",
    "__export_symbol_mas_store:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_store",
    "__export_symbol_mas_store_gfp:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_store_gfp",
    "__export_symbol_mas_store_prealloc:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_store_prealloc",
    "__export_symbol_mas_preallocate:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_preallocate",
    "__export_symbol_mas_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_destroy",
    "__export_symbol_mas_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_next",
    "__export_symbol_mas_next_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_next_range",
    "__export_symbol_mt_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_next",
    "__export_symbol_mas_prev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_prev",
    "__export_symbol_mas_prev_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_prev_range",
    "__export_symbol_mt_prev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_prev",
    "__export_symbol_mas_pause:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_pause",
    "__export_symbol_mas_find:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find",
    "__export_symbol_mas_find_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find_range",
    "__export_symbol_mas_find_rev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find_rev",
    "__export_symbol_mas_find_range_rev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find_range_rev",
    "__export_symbol_mas_erase:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_erase",
    "__export_symbol_mtree_load:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_load",
    "__export_symbol_mtree_store_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_store_range",
    "__export_symbol_mtree_store:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_store",
    "__export_symbol_mtree_insert_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_insert_range",
    "__export_symbol_mtree_insert:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_insert",
    "__export_symbol_mtree_alloc_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_alloc_range",
    "__export_symbol_mtree_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_alloc_cyclic",
    "__export_symbol_mtree_alloc_rrange:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_alloc_rrange",
    "__export_symbol_mtree_erase:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_erase",
    "__export_symbol___mt_dup:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __mt_dup",
    "__export_symbol_mtree_dup:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_dup",
    "__export_symbol___mt_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __mt_destroy",
    "__export_symbol_mtree_destroy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_destroy",
    "__export_symbol_mt_find:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_find",
    "__export_symbol_mt_find_after:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_find_after",
    ".previous",
);
