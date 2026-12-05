//! Pure-Rust migration of lib/btree.c — exact upstream transcription.
//! Canonical source: kernel-rust/lib/btree.c.rs

use kernel::prelude::*;
use kernel::bindings;
use core::ffi::c_void;
use core::ffi::c_int;

module! {
    type: BtreeImpl,
    name: "btree_impl",
    authors: ["Joern Engel <joern@logfs.org>", "Johannes Berg <johannes@sipsolutions.net>"],
    description: "pure-Rust btree implementation",
    license: "GPL v2",
}

struct BtreeImpl;

impl kernel::Module for BtreeImpl {
    fn init(_module: &kernel::ThisModule) -> core::result::Result<Self, kernel::error::Error> {
        // upstream btree_module_init (module_init == initcall6, same level as module! init)
        unsafe {
            let cachep = bindings::btree_kmem_cache_create();
            core::ptr::addr_of_mut!(BTREE_CACHEP).write(cachep);
        }
        Ok(BtreeImpl)
    }
}

// NODESIZE = MAX(L1_CACHE_BYTES, 128) = MAX(64, 128) = 128 on x86-64
/// Node allocation size in bytes, matching upstream `NODESIZE`.
pub const BTREE_NODESIZE: usize = if bindings::L1_CACHE_BYTES as usize > 128 {
    bindings::L1_CACHE_BYTES as usize
} else {
    128
};
const LONG_PER_U64: usize = 64 / bindings::BITS_PER_LONG as usize;
// no_pairs / no_longs geometry — exact upstream integer arithmetic
const GEO32_PAIRS: c_int = (BTREE_NODESIZE / core::mem::size_of::<usize>() / 2) as c_int;
const GEO64_PAIRS: c_int = (BTREE_NODESIZE / core::mem::size_of::<usize>() / (1 + LONG_PER_U64)) as c_int;
const GEO128_PAIRS: c_int = (BTREE_NODESIZE / core::mem::size_of::<usize>() / (1 + 2 * LONG_PER_U64)) as c_int;
const MAX_KEYLEN: usize = 2 * LONG_PER_U64;

// struct btree_geo is defined in btree.c upstream (opaque in the header) —
// layout owned by this file; exact upstream field order/types.
#[repr(C)]
/// B-tree geometry parameters, with the exact upstream private layout.
pub struct BtreeGeo {
    /// Number of unsigned-long words in one key.
    pub keylen: c_int,
    /// Maximum number of key/value pairs per node.
    pub no_pairs: c_int,
    /// Number of unsigned-long words occupied by keys per node.
    pub no_longs: c_int,
}

#[no_mangle]
/// Upstream exported geometry object btree_geo32.
pub static mut btree_geo32: BtreeGeo = BtreeGeo {
    keylen: 1,
    no_pairs: GEO32_PAIRS,
    no_longs: GEO32_PAIRS,
};

#[no_mangle]
/// Upstream exported geometry object btree_geo64.
pub static mut btree_geo64: BtreeGeo = BtreeGeo {
    keylen: LONG_PER_U64 as c_int,
    no_pairs: GEO64_PAIRS,
    no_longs: LONG_PER_U64 as c_int * GEO64_PAIRS,
};

#[no_mangle]
/// Upstream exported geometry object btree_geo128.
pub static mut btree_geo128: BtreeGeo = BtreeGeo {
    keylen: (2 * LONG_PER_U64) as c_int,
    no_pairs: GEO128_PAIRS,
    no_longs: (2 * LONG_PER_U64) as c_int * GEO128_PAIRS,
};

kernel::export_c_symbol_gpl!(btree_geo32);
kernel::export_c_symbol_gpl!(btree_geo64);
kernel::export_c_symbol_gpl!(btree_geo128);

#[inline(always)]
unsafe fn longcmp(l1: *const usize, l2: *const usize, n: usize) -> c_int {
    unsafe {
        for i in 0..n {
            if *l1.add(i) < *l2.add(i) {
                return -1;
            }
            if *l1.add(i) > *l2.add(i) {
                return 1;
            }
        }
        0
    }
}

#[inline(always)]
unsafe fn longcpy(dest: *mut usize, src: *const usize, n: usize) -> *mut usize {
    unsafe {
        for i in 0..n {
            *dest.add(i) = *src.add(i);
        }
        dest
    }
}

#[inline(always)]
unsafe fn longset(s: *mut usize, c: usize, n: usize) -> *mut usize {
    unsafe {
        for i in 0..n {
            *s.add(i) = c;
        }
        s
    }
}

#[inline(always)]
unsafe fn dec_key(geo: *const BtreeGeo, key: *mut usize) {
    unsafe {
        let mut i = (*geo).keylen - 1;
        loop {
            if i < 0 {
                break;
            }
            let val = *key.offset(i as isize);
            *key.offset(i as isize) = val.wrapping_sub(1);
            if val != 0 {
                break;
            }
            i -= 1;
        }
    }
}

#[inline(always)]
unsafe fn bkey(geo: *const BtreeGeo, node: *mut usize, n: c_int) -> *mut usize {
    unsafe { node.add((n * (*geo).keylen) as usize) }
}

#[inline(always)]
unsafe fn bval(geo: *const BtreeGeo, node: *mut usize, n: c_int) -> *mut c_void {
    unsafe { *node.add(((*geo).no_longs + n) as usize) as *mut c_void }
}

#[inline(always)]
unsafe fn setkey(geo: *const BtreeGeo, node: *mut usize, n: c_int, key: *mut usize) {
    unsafe {
        longcpy(bkey(geo, node, n), key, (*geo).keylen as usize);
    }
}

#[inline(always)]
unsafe fn setval(geo: *const BtreeGeo, node: *mut usize, n: c_int, val: *mut c_void) {
    unsafe {
        *node.add(((*geo).no_longs + n) as usize) = val as usize;
    }
}

#[inline(always)]
unsafe fn clearpair(geo: *const BtreeGeo, node: *mut usize, n: c_int) {
    unsafe {
        longset(bkey(geo, node, n), 0, (*geo).keylen as usize);
        *node.add(((*geo).no_longs + n) as usize) = 0;
    }
}

// BTREE_CACHEP — created in the initcall; no_mangle like radix-tree's cachep
/// Upstream private btree node slab cache pointer.
static mut BTREE_CACHEP: *mut bindings::kmem_cache = core::ptr::null_mut();

#[inline(always)]
unsafe fn btree_node_alloc(head: *mut bindings::btree_head, gfp: bindings::gfp_t) -> *mut usize {
    unsafe {
        let node = bindings::btree_mempool_alloc((*head).mempool, gfp) as *mut usize;
        if !node.is_null() {
            core::ptr::write_bytes(node, 0, BTREE_NODESIZE / core::mem::size_of::<usize>());
        }
        node
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_alloc(gfp_mask: bindings::gfp_t, _pool_data: *mut c_void) -> *mut c_void {
    unsafe {
        let cachep = core::ptr::addr_of_mut!(BTREE_CACHEP).read();
        bindings::btree_kmem_cache_alloc(cachep, gfp_mask)
    }
}
kernel::export_c_symbol_gpl!(btree_alloc);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_free(element: *mut c_void, _pool_data: *mut c_void) {
    unsafe {
        let cachep = core::ptr::addr_of_mut!(BTREE_CACHEP).read();
        bindings::kmem_cache_free(cachep, element);
    }
}
kernel::export_c_symbol_gpl!(btree_free);

#[inline(always)]
unsafe fn btree_init_head(head: *mut bindings::btree_head) {
    unsafe {
        (*head).node = core::ptr::null_mut();
        (*head).height = 0;
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_init_mempool(head: *mut bindings::btree_head, mempool: *mut bindings::mempool) {
    unsafe {
        btree_init_head(head);
        (*head).mempool = mempool;
    }
}
kernel::export_c_symbol_gpl!(btree_init_mempool);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_init(head: *mut bindings::btree_head) -> c_int {
    unsafe {
        btree_init_head(head);
        (*head).mempool = bindings::btree_mempool_create(0);
        if (*head).mempool.is_null() {
            return -(bindings::ENOMEM as c_int);
        }
        0
    }
}
kernel::export_c_symbol_gpl!(btree_init);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_destroy(head: *mut bindings::btree_head) {
    unsafe {
        bindings::mempool_free((*head).node as *mut c_void, (*head).mempool);
        bindings::mempool_destroy((*head).mempool);
        (*head).mempool = core::ptr::null_mut();
    }
}
kernel::export_c_symbol_gpl!(btree_destroy);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_last(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, key: *mut usize) -> *mut c_void {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        let mut height = (*head).height;
        let mut node = (*head).node;
        if height == 0 {
            return core::ptr::null_mut();
        }
        while height > 1 {
            node = bval(geo, node, 0) as *mut usize;
            height -= 1;
        }
        longcpy(key, bkey(geo, node, 0), (*geo).keylen as usize);
        bval(geo, node, 0)
    }
}
kernel::export_c_symbol_gpl!(btree_last);

#[inline(always)]
unsafe fn keycmp(geo: *const BtreeGeo, node: *mut usize, pos: c_int, key: *mut usize) -> c_int {
    unsafe { longcmp(bkey(geo, node, pos), key, (*geo).keylen as usize) }
}

#[inline(always)]
unsafe fn keyzero(geo: *const BtreeGeo, key: *mut usize) -> c_int {
    unsafe {
        for i in 0..(*geo).keylen {
            if *key.offset(i as isize) != 0 {
                return 0;
            }
        }
        1
    }
}

unsafe fn btree_lookup_node(head: *mut bindings::btree_head, geo: *mut BtreeGeo, key: *mut usize) -> *mut usize {
    unsafe {
        let mut height = (*head).height;
        let mut node = (*head).node;
        if height == 0 {
            return core::ptr::null_mut();
        }
        while height > 1 {
            let mut i: c_int = 0;
            while i < (*geo).no_pairs {
                if keycmp(geo, node, i, key) <= 0 {
                    break;
                }
                i += 1;
            }
            if i == (*geo).no_pairs {
                return core::ptr::null_mut();
            }
            node = bval(geo, node, i) as *mut usize;
            if node.is_null() {
                return core::ptr::null_mut();
            }
            height -= 1;
        }
        node
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_lookup(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, key: *mut usize) -> *mut c_void {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        let node = btree_lookup_node(head, geo, key);
        if node.is_null() {
            return core::ptr::null_mut();
        }
        for i in 0..(*geo).no_pairs {
            if keycmp(geo, node, i, key) == 0 {
                return bval(geo, node, i);
            }
        }
        core::ptr::null_mut()
    }
}
kernel::export_c_symbol_gpl!(btree_lookup);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_update(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, key: *mut usize, val: *mut c_void) -> c_int {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        let node = btree_lookup_node(head, geo, key);
        if node.is_null() {
            return -(bindings::ENOENT as c_int);
        }
        for i in 0..(*geo).no_pairs {
            if keycmp(geo, node, i, key) == 0 {
                setval(geo, node, i, val);
                return 0;
            }
        }
        -(bindings::ENOENT as c_int)
    }
}
kernel::export_c_symbol_gpl!(btree_update);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_get_prev(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, key_out: *mut usize) -> *mut c_void {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        let mut key: [usize; MAX_KEYLEN] = [0; MAX_KEYLEN];
        if keyzero(geo, key_out) != 0 {
            return core::ptr::null_mut();
        }
        if (*head).height == 0 {
            return core::ptr::null_mut();
        }
        longcpy(key.as_mut_ptr(), key_out, (*geo).keylen as usize);
        // 'retry loop — exact upstream goto structure
        'retry: loop {
            dec_key(geo, key.as_mut_ptr());
            let mut retry_key: *mut usize = core::ptr::null_mut();
            let mut node = (*head).node;
            let mut miss = false;
            let mut height = (*head).height;
            while height > 1 {
                let mut i: c_int = 0;
                while i < (*geo).no_pairs {
                    if keycmp(geo, node, i, key.as_mut_ptr()) <= 0 {
                        break;
                    }
                    i += 1;
                }
                if i == (*geo).no_pairs {
                    miss = true;
                    break;
                }
                let oldnode = node;
                node = bval(geo, node, i) as *mut usize;
                if node.is_null() {
                    miss = true;
                    break;
                }
                retry_key = bkey(geo, oldnode, i);
                height -= 1;
            }
            if !miss {
                if node.is_null() {
                    miss = true;
                } else {
                    let mut done: *mut c_void = core::ptr::null_mut();
                    let mut have = false;
                    for i in 0..(*geo).no_pairs {
                        if keycmp(geo, node, i, key.as_mut_ptr()) <= 0 {
                            let v = bval(geo, node, i);
                            if !v.is_null() {
                                longcpy(key_out, bkey(geo, node, i), (*geo).keylen as usize);
                                done = v;
                                have = true;
                            }
                            break;
                        }
                    }
                    if have {
                        return done;
                    }
                    if !done.is_null() {
                        return done;
                    }
                    // hit first keycmp <= 0 with null val, or none matched: miss
                    miss = true;
                    // re-scan semantics: upstream only goes miss when the first
                    // keycmp<=0 slot has null val or no slot matched
                    // (the break above exits at the first <= 0)
                }
            }
            // miss:
            if miss {
                if !retry_key.is_null() {
                    longcpy(key.as_mut_ptr(), retry_key, (*geo).keylen as usize);
                    continue 'retry;
                }
                return core::ptr::null_mut();
            }
        }
    }
}
kernel::export_c_symbol_gpl!(btree_get_prev);

#[inline(always)]
unsafe fn getpos(geo: *const BtreeGeo, node: *mut usize, key: *mut usize) -> c_int {
    unsafe {
        let mut i: c_int = 0;
        while i < (*geo).no_pairs {
            if keycmp(geo, node, i, key) <= 0 {
                break;
            }
            i += 1;
        }
        i
    }
}

#[inline(always)]
unsafe fn getfill(geo: *const BtreeGeo, node: *mut usize, start: c_int) -> c_int {
    unsafe {
        let mut i = start;
        while i < (*geo).no_pairs {
            if bval(geo, node, i).is_null() {
                break;
            }
            i += 1;
        }
        i
    }
}

unsafe fn find_level(head: *mut bindings::btree_head, geo: *mut BtreeGeo, key: *mut usize, level: c_int) -> *mut usize {
    unsafe {
        let mut node = (*head).node;
        let mut height = (*head).height;
        while height > level {
            let mut i = getpos(geo, node, key);
            if i == (*geo).no_pairs || bval(geo, node, i).is_null() {
                i -= 1;
                setkey(geo, node, i, key);
            }
            bindings::btree_bug_on(i < 0);
            node = bval(geo, node, i) as *mut usize;
            height -= 1;
        }
        bindings::btree_bug_on(node.is_null());
        node
    }
}

unsafe fn btree_grow(head: *mut bindings::btree_head, geo: *mut BtreeGeo, gfp: bindings::gfp_t) -> c_int {
    unsafe {
        let node = btree_node_alloc(head, gfp);
        if node.is_null() {
            return -(bindings::ENOMEM as c_int);
        }
        if !(*head).node.is_null() {
            let fill = getfill(geo, (*head).node, 0);
            setkey(geo, node, 0, bkey(geo, (*head).node, fill - 1));
            setval(geo, node, 0, (*head).node as *mut c_void);
        }
        (*head).node = node;
        (*head).height += 1;
        0
    }
}

unsafe fn btree_shrink(head: *mut bindings::btree_head, geo: *mut BtreeGeo) {
    unsafe {
        if (*head).height <= 1 {
            return;
        }
        let node = (*head).node;
        let fill = getfill(geo, node, 0);
        bindings::btree_bug_on(fill > 1);
        (*head).node = bval(geo, node, 0) as *mut usize;
        (*head).height -= 1;
        bindings::mempool_free(node as *mut c_void, (*head).mempool);
    }
}

unsafe fn btree_insert_level(head: *mut bindings::btree_head, geo: *mut BtreeGeo, key: *mut usize, val: *mut c_void, level: c_int, gfp: bindings::gfp_t) -> c_int {
    unsafe {
        bindings::btree_bug_on(val.is_null());
        if (*head).height < level {
            let err = btree_grow(head, geo, gfp);
            if err != 0 {
                return err;
            }
        }
        // retry:
        loop {
            let node = find_level(head, geo, key, level);
            let pos = getpos(geo, node, key);
            let fill = getfill(geo, node, pos);
            bindings::btree_bug_on(pos < fill && keycmp(geo, node, pos, key) == 0);
            if fill == (*geo).no_pairs {
                let new_node = btree_node_alloc(head, gfp);
                if new_node.is_null() {
                    return -(bindings::ENOMEM as c_int);
                }
                let err = btree_insert_level(
                    head, geo,
                    bkey(geo, node, fill / 2 - 1),
                    new_node as *mut c_void,
                    level + 1,
                    gfp,
                );
                if err != 0 {
                    bindings::mempool_free(new_node as *mut c_void, (*head).mempool);
                    return err;
                }
                let mut i: c_int = 0;
                while i < fill / 2 {
                    setkey(geo, new_node, i, bkey(geo, node, i));
                    setval(geo, new_node, i, bval(geo, node, i));
                    setkey(geo, node, i, bkey(geo, node, i + fill / 2));
                    setval(geo, node, i, bval(geo, node, i + fill / 2));
                    clearpair(geo, node, i + fill / 2);
                    i += 1;
                }
                if fill & 1 != 0 {
                    setkey(geo, node, i, bkey(geo, node, fill - 1));
                    setval(geo, node, i, bval(geo, node, fill - 1));
                    clearpair(geo, node, fill - 1);
                }
                continue; // goto retry
            }
            bindings::btree_bug_on(fill >= (*geo).no_pairs);
            let mut i = fill;
            while i > pos {
                setkey(geo, node, i, bkey(geo, node, i - 1));
                setval(geo, node, i, bval(geo, node, i - 1));
                i -= 1;
            }
            setkey(geo, node, pos, key);
            setval(geo, node, pos, val);
            return 0;
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_insert(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, key: *mut usize, val: *mut c_void, gfp: bindings::gfp_t) -> c_int {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        bindings::btree_bug_on(val.is_null());
        btree_insert_level(head, geo, key, val, 1, gfp)
    }
}
kernel::export_c_symbol_gpl!(btree_insert);

unsafe fn merge_nodes(head: *mut bindings::btree_head, geo: *mut BtreeGeo, level: c_int, left: *mut usize, lfill: c_int, right: *mut usize, rfill: c_int, parent: *mut usize, lpos: c_int) {
    unsafe {
        for i in 0..rfill {
            setkey(geo, left, lfill + i, bkey(geo, right, i));
            setval(geo, left, lfill + i, bval(geo, right, i));
        }
        setval(geo, parent, lpos, right as *mut c_void);
        setval(geo, parent, lpos + 1, left as *mut c_void);
        btree_remove_level(head, geo, bkey(geo, parent, lpos), level + 1);
        bindings::mempool_free(right as *mut c_void, (*head).mempool);
    }
}

unsafe fn rebalance(head: *mut bindings::btree_head, geo: *mut BtreeGeo, key: *mut usize, level: c_int, child: *mut usize, fill: c_int) {
    unsafe {
        if fill == 0 {
            btree_remove_level(head, geo, key, level + 1);
            bindings::mempool_free(child as *mut c_void, (*head).mempool);
            return;
        }
        let parent = find_level(head, geo, key, level + 1);
        let i = getpos(geo, parent, key);
        bindings::btree_bug_on(bval(geo, parent, i) != child as *mut c_void);
        if i > 0 {
            let left = bval(geo, parent, i - 1) as *mut usize;
            let no_left = getfill(geo, left, 0);
            if fill + no_left <= (*geo).no_pairs {
                merge_nodes(head, geo, level, left, no_left, child, fill, parent, i - 1);
                return;
            }
        }
        if i + 1 < getfill(geo, parent, i) {
            let right = bval(geo, parent, i + 1) as *mut usize;
            let no_right = getfill(geo, right, 0);
            if fill + no_right <= (*geo).no_pairs {
                merge_nodes(head, geo, level, child, fill, right, no_right, parent, i);
                return;
            }
        }
    }
}

unsafe fn btree_remove_level(head: *mut bindings::btree_head, geo: *mut BtreeGeo, key: *mut usize, level: c_int) -> *mut c_void {
    unsafe {
        if level > (*head).height {
            (*head).height = 0;
            (*head).node = core::ptr::null_mut();
            return core::ptr::null_mut();
        }
        let node = find_level(head, geo, key, level);
        let pos = getpos(geo, node, key);
        let fill = getfill(geo, node, pos);
        if level == 1 && keycmp(geo, node, pos, key) != 0 {
            return core::ptr::null_mut();
        }
        let ret = bval(geo, node, pos);
        let mut i = pos;
        while i < fill - 1 {
            setkey(geo, node, i, bkey(geo, node, i + 1));
            setval(geo, node, i, bval(geo, node, i + 1));
            i += 1;
        }
        clearpair(geo, node, fill - 1);
        if fill - 1 < (*geo).no_pairs / 2 {
            if level < (*head).height {
                rebalance(head, geo, key, level, node, fill - 1);
            } else if fill - 1 == 1 {
                btree_shrink(head, geo);
            }
        }
        ret
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_remove(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, key: *mut usize) -> *mut c_void {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        if (*head).height == 0 {
            return core::ptr::null_mut();
        }
        btree_remove_level(head, geo, key, 1)
    }
}
kernel::export_c_symbol_gpl!(btree_remove);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_merge(target: *mut bindings::btree_head, victim: *mut bindings::btree_head, geo: *mut bindings::btree_geo, gfp: bindings::gfp_t) -> c_int {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        let mut key: [usize; MAX_KEYLEN] = [0; MAX_KEYLEN];
        let mut dup: [usize; MAX_KEYLEN] = [0; MAX_KEYLEN];
        bindings::btree_bug_on(target == victim);
        if (*target).node.is_null() {
            (*target).node = (*victim).node;
            (*target).height = (*victim).height;
            btree_init_head(victim);
            return 0;
        }
        loop {
            let val = btree_last(victim, geo as *mut bindings::btree_geo, key.as_mut_ptr());
            if val.is_null() {
                break;
            }
            let err = btree_insert(target, geo as *mut bindings::btree_geo, key.as_mut_ptr(), val, gfp);
            if err != 0 {
                return err;
            }
            longcpy(dup.as_mut_ptr(), key.as_ptr(), (*geo).keylen as usize);
            btree_remove(victim, geo as *mut bindings::btree_geo, dup.as_mut_ptr());
        }
        0
    }
}
kernel::export_c_symbol_gpl!(btree_merge);

type BtreeVisitorFn = unsafe extern "C" fn(*mut c_void, usize, *mut usize, usize, *mut c_void);
type BtreeVisitorOpt = Option<BtreeVisitorFn>;

unsafe fn btree_for_each_impl(head: *mut bindings::btree_head, geo: *mut BtreeGeo, node: *mut usize, opaque: usize, func: BtreeVisitorFn, func2: *mut c_void, reap: c_int, height: c_int, count: usize) -> usize {
    unsafe {
        let mut count = count;
        for i in 0..(*geo).no_pairs {
            let child = bval(geo, node, i);
            if child.is_null() {
                break;
            }
            if height > 1 {
                count = btree_for_each_impl(head, geo, child as *mut usize, opaque, func, func2, reap, height - 1, count);
            } else {
                func(child, opaque, bkey(geo, node, i), count, func2);
                count += 1;
            }
        }
        if reap != 0 {
            bindings::mempool_free(node as *mut c_void, (*head).mempool);
        }
        count
    }
}

unsafe extern "C" fn empty_fn(_elem: *mut c_void, _opaque: usize, _key: *mut usize, _index: usize, _func2: *mut c_void) {}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn visitorl(elem: *mut c_void, opaque: usize, key: *mut usize, index: usize, func: *mut c_void) {
    unsafe {
        let f: unsafe extern "C" fn(*mut c_void, usize, usize, usize) = core::mem::transmute(func);
        f(elem, opaque, *key, index);
    }
}
kernel::export_c_symbol_gpl!(visitorl);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn visitor32(elem: *mut c_void, opaque: usize, key: *mut usize, index: usize, func: *mut c_void) {
    unsafe {
        let f: unsafe extern "C" fn(*mut c_void, usize, u32, usize) = core::mem::transmute(func);
        f(elem, opaque, *(key as *mut u32), index);
    }
}
kernel::export_c_symbol_gpl!(visitor32);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn visitor64(elem: *mut c_void, opaque: usize, key: *mut usize, index: usize, func: *mut c_void) {
    unsafe {
        let f: unsafe extern "C" fn(*mut c_void, usize, u64, usize) = core::mem::transmute(func);
        f(elem, opaque, *(key as *mut u64), index);
    }
}
kernel::export_c_symbol_gpl!(visitor64);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn visitor128(elem: *mut c_void, opaque: usize, key: *mut usize, index: usize, func: *mut c_void) {
    unsafe {
        let f: unsafe extern "C" fn(*mut c_void, usize, u64, u64, usize) = core::mem::transmute(func);
        let k = key as *mut u64;
        f(elem, opaque, *k, *k.add(1), index);
    }
}
kernel::export_c_symbol_gpl!(visitor128);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_visitor(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, opaque: usize, func: BtreeVisitorOpt, func2: *mut c_void) -> usize {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        let f = if func2.is_null() { empty_fn as BtreeVisitorFn } else { func.unwrap() };
        let mut count = 0usize;
        if !(*head).node.is_null() {
            count = btree_for_each_impl(head, geo, (*head).node, opaque, f, func2, 0, (*head).height, 0);
        }
        count
    }
}
kernel::export_c_symbol_gpl!(btree_visitor);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn btree_grim_visitor(head: *mut bindings::btree_head, geo: *mut bindings::btree_geo, opaque: usize, func: BtreeVisitorOpt, func2: *mut c_void) -> usize {
    unsafe {
        let geo = geo as *mut BtreeGeo;
        let f = if func2.is_null() { empty_fn as BtreeVisitorFn } else { func.unwrap() };
        let mut count = 0usize;
        if !(*head).node.is_null() {
            count = btree_for_each_impl(head, geo, (*head).node, opaque, f, func2, 1, (*head).height, 0);
        }
        btree_init_head(head);
        count
    }
}
kernel::export_c_symbol_gpl!(btree_grim_visitor);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(btree_rust)]
mod tests {
    use super::*;

    // helper: geo32 static reference
    unsafe fn geo32() -> *mut bindings::btree_geo {
        core::ptr::addr_of!(btree_geo32) as *mut bindings::btree_geo
    }

    #[test]
    fn btree_insert_lookup_remove_exact() {
        unsafe {
            let mut head: bindings::btree_head = core::mem::zeroed();
            let rc = btree_init(&mut head);
            assert_eq!(rc, 0);
            let geo = geo32();
            for i in 1..500usize {
                let mut key: usize = i * 3;
                let r = btree_insert(&mut head, geo, &mut key, (i * 7) as *mut c_void, bindings::GFP_KERNEL);
                assert_eq!(r, 0);
            }
            for i in 1..500usize {
                let mut key: usize = i * 3;
                let v = btree_lookup(&mut head, geo, &mut key);
                assert_eq!(v as usize, i * 7);
            }
            // update
            let mut key: usize = 3;
            assert_eq!(btree_update(&mut head, geo, &mut key, 0xdead as *mut c_void), 0);
            assert_eq!(btree_lookup(&mut head, geo, &mut key) as usize, 0xdead);
            // remove half
            for i in 1..250usize {
                let mut key: usize = i * 3;
                let v = btree_remove(&mut head, geo, &mut key);
                assert!(!v.is_null());
            }
            for i in 1..250usize {
                let mut key: usize = i * 3;
                assert!(btree_lookup(&mut head, geo, &mut key).is_null());
            }
            for i in 250..500usize {
                let mut key: usize = i * 3;
                assert!(!btree_lookup(&mut head, geo, &mut key).is_null());
            }
            btree_destroy(&mut head);
        }
    }

    #[test]
    fn btree_last_get_prev_exact() {
        unsafe {
            let mut head: bindings::btree_head = core::mem::zeroed();
            assert_eq!(btree_init(&mut head), 0);
            let geo = geo32();
            for i in 1..200usize {
                let mut key: usize = i * 2;
                assert_eq!(btree_insert(&mut head, geo, &mut key, i as *mut c_void, bindings::GFP_KERNEL), 0);
            }
            let mut k: usize = 0;
            let last = btree_last(&mut head, geo, &mut k);
            assert_eq!(last as usize, 199);
            assert_eq!(k, 398);
            // prev of 398 should be 396
            let mut q: usize = 398;
            let prev = btree_get_prev(&mut head, geo, &mut q);
            assert_eq!(prev as usize, 198);
            assert_eq!(q, 396);
            btree_destroy(&mut head);
        }
    }

    #[test]
    fn btree_geo_layout_exact() {
        unsafe {
            assert_eq!(core::ptr::addr_of!(btree_geo32).read().keylen, 1);
            // NODESIZE=128, sizeof(long)=8: 128/8/2 = 8 pairs
            assert_eq!(core::ptr::addr_of!(btree_geo32).read().no_pairs, 8);
            // 64-bit: LONG_PER_U64=1 -> geo64 keylen 1, pairs = 16/(1+1) = 8
            assert_eq!(core::ptr::addr_of!(btree_geo64).read().no_pairs, 8);
            // geo128 keylen 2, pairs = 16/(1+2) = 5
            assert_eq!(core::ptr::addr_of!(btree_geo128).read().no_pairs, 5);
        }
    }
}
