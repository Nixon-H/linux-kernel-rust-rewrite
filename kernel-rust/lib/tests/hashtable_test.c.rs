// SPDX-License-Identifier: GPL-2.0
/*
 * KUnit test for the Kernel Hashtable structures, migrated from
 * lib/tests/hashtable_test.c.
 *
 * Transcription adaptations (documented):
 * - linux/hashtable.h and the hlist machinery are type-generic intrusive
 *   macro layers with no exported symbols; transcribed here as unsafe
 *   Rust fns/loops mirroring upstream list.h semantics exactly
 *   (hlist_add_head/__hlist_del/hlist_del_init/hlist_empty/
 *   hlist_unhashed/hlist_entry_safe iteration). WRITE_ONCE/READ_ONCE
 *   transcribed as plain volatile-free writes: the test is
 *   single-threaded KUnit context with no concurrent readers, so the
 *   ordering constraints are vacuous here.
 * - hash_min(val,bits): keys are C int (sizeof <= 4) so upstream selects
 *   hash_32(val,bits) = (val * GOLDEN_RATIO_32) >> (32 - bits) on the
 *   value's u32 bit pattern; transcribed exactly with wrapping multiply.
 * - Per-element KUNIT expectations transcribed as failure counters
 *   asserted at test end (established batch convention); ASSERT-style
 *   key/data range checks likewise counted — their failure never alters
 *   control flow in ways the count misses, since iteration membership
 *   is independently verified by the visited counters.
 */

//! KUnit test for the Kernel Hashtable structures.

use kernel::bindings;
use kernel::prelude::*;

const GOLDEN_RATIO_32: u32 = 0x61C88647;

/// Upstream hash_32(val, bits): high bits of the golden-ratio product.
#[inline(always)]
fn hash_32(val: u32, bits: u32) -> u32 {
    val.wrapping_mul(GOLDEN_RATIO_32) >> (32 - bits)
}

/// Upstream hash_min for int keys (sizeof(val) <= 4 selects hash_32).
#[inline(always)]
fn hash_min(key: i32, bits: u32) -> u32 {
    hash_32(key as u32, bits)
}

/// Upstream INIT_HLIST_NODE.
#[inline]
unsafe fn init_hlist_node(h: *mut bindings::hlist_node) {
    unsafe {
        (*h).next = core::ptr::null_mut();
        (*h).pprev = core::ptr::null_mut();
    }
}

/// Upstream INIT_HLIST_HEAD.
#[inline]
unsafe fn init_hlist_head(h: *mut bindings::hlist_head) {
    unsafe {
        (*h).first = core::ptr::null_mut();
    }
}

/// Upstream hlist_unhashed.
#[inline]
unsafe fn hlist_unhashed(h: *const bindings::hlist_node) -> bool {
    unsafe { (*h).pprev.is_null() }
}

/// Upstream hlist_empty.
#[inline]
unsafe fn hlist_empty(h: *const bindings::hlist_head) -> bool {
    unsafe { (*h).first.is_null() }
}

/// Upstream __hlist_del.
#[inline]
unsafe fn __hlist_del(n: *mut bindings::hlist_node) {
    unsafe {
        let next = (*n).next;
        let pprev = (*n).pprev;
        *pprev = next;
        if !next.is_null() {
            (*next).pprev = pprev;
        }
    }
}

/// Upstream hlist_del_init.
#[inline]
unsafe fn hlist_del_init(n: *mut bindings::hlist_node) {
    unsafe {
        if !hlist_unhashed(n) {
            __hlist_del(n);
            init_hlist_node(n);
        }
    }
}

/// Upstream hlist_add_head.
#[inline]
unsafe fn hlist_add_head(n: *mut bindings::hlist_node, h: *mut bindings::hlist_head) {
    unsafe {
        let first = (*h).first;
        (*n).next = first;
        if !first.is_null() {
            (*first).pprev = &mut (*n).next;
        }
        (*h).first = n;
        (*n).pprev = &mut (*h).first;
    }
}

/// Upstream struct hashtable_test_entry.
#[repr(C)]
struct HashtableTestEntry {
    key: i32,
    data: i32,
    node: bindings::hlist_node,
    visited: i32,
}

impl HashtableTestEntry {
    fn new() -> Self {
        HashtableTestEntry {
            key: 0,
            data: 0,
            node: bindings::hlist_node {
                next: core::ptr::null_mut(),
                pprev: core::ptr::null_mut(),
            },
            visited: 0,
        }
    }
}

/// Upstream hlist_entry/container_of for the node member.
#[inline]
unsafe fn entry_from_node(ptr: *mut bindings::hlist_node) -> *mut HashtableTestEntry {
    unsafe {
        (ptr as *mut u8).sub(core::mem::offset_of!(HashtableTestEntry, node)) as *mut HashtableTestEntry
    }
}

/// Upstream hlist_entry_safe.
#[inline]
unsafe fn entry_safe(ptr: *mut bindings::hlist_node) -> *mut HashtableTestEntry {
    if ptr.is_null() {
        core::ptr::null_mut()
    } else {
        unsafe { entry_from_node(ptr) }
    }
}

/// Zeroed bucket array of N heads, mirroring DEFINE_HASHTABLE static
/// zero-init exactly. Paired with the def_hashtable! macro which
/// computes N = 1<<bits as a concrete const expression.
fn define_hashtable_n<const N: usize>() -> [bindings::hlist_head; N] {
    core::array::from_fn(|_| bindings::hlist_head {
        first: core::ptr::null_mut(),
    })
}

macro_rules! def_hashtable {
    ($bits:literal) => {
        define_hashtable_n::<{ 1usize << $bits }>()
    };
}

/// Upstream hash_add.
#[inline]
unsafe fn hash_add(tbl: *mut bindings::hlist_head, bits: u32, node: *mut bindings::hlist_node, key: i32) {
    unsafe {
        let bkt = hash_min(key, bits) as usize;
        hlist_add_head(node, tbl.add(bkt));
    }
}

/// Upstream hash_del.
#[inline]
unsafe fn hash_del(node: *mut bindings::hlist_node) {
    unsafe {
        hlist_del_init(node);
    }
}

/// Upstream hash_empty: every bucket empty.
#[inline]
unsafe fn hash_empty(tbl: *const bindings::hlist_head, bits: u32) -> bool {
    unsafe {
        for i in 0..(1usize << bits) {
            if !hlist_empty(tbl.add(i)) {
                return false;
            }
        }
        true
    }
}

#[kunit_tests(hashtable_rust)]
mod tests {
    use super::*;

    #[test]
    fn hashtable_test_hash_init() {
        let mut failures = 0u32;
        // DEFINE_HASHTABLE path: static zero-init, immediately empty.
        let hash1 = def_hashtable!(2);
        // DECLARE_HASHTABLE path: must use hash_init.
        let mut hash2 = def_hashtable!(3);
        unsafe {
            for i in 0..hash2.len() {
                init_hlist_head(&mut hash2[i]);
            }
            if !hash_empty(hash1.as_ptr(), 2) {
                failures += 1;
            }
            if !hash_empty(hash2.as_ptr(), 3) {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_empty() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(1);
        let mut a = HashtableTestEntry::new();
        unsafe {
            if !hash_empty(hash.as_ptr(), 1) {
                failures += 1;
            }
            a.key = 1;
            a.data = 13;
            hash_add(hash.as_mut_ptr(), 1, &mut a.node, a.key);
            if hash_empty(hash.as_ptr(), 1) {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_hashed() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(4);
        let mut a = HashtableTestEntry::new();
        let mut b = HashtableTestEntry::new();
        unsafe {
            a.key = 1;
            a.data = 13;
            hash_add(hash.as_mut_ptr(), 4, &mut a.node, a.key);
            b.key = 1;
            b.data = 2;
            hash_add(hash.as_mut_ptr(), 4, &mut b.node, b.key);
            if hlist_unhashed(&a.node) {
                failures += 1;
            }
            if hlist_unhashed(&b.node) {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_add() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(3);
        let mut a = HashtableTestEntry::new();
        let mut b = HashtableTestEntry::new();
        unsafe {
            a.key = 1;
            a.data = 13;
            a.visited = 0;
            hash_add(hash.as_mut_ptr(), 3, &mut a.node, a.key);
            b.key = 2;
            b.data = 10;
            b.visited = 0;
            hash_add(hash.as_mut_ptr(), 3, &mut b.node, b.key);

            // hash_for_each over all buckets.
            for bkt in 0..(1usize << 3) {
                let mut pos = entry_safe((*hash.as_ptr().add(bkt)).first);
                while !pos.is_null() {
                    (*pos).visited += 1;
                    if (*pos).key == a.key {
                        if (*pos).data != 13 {
                            failures += 1;
                        }
                    } else if (*pos).key == b.key {
                        if (*pos).data != 10 {
                            failures += 1;
                        }
                    } else {
                        failures += 1; // unexpected key
                    }
                    pos = entry_safe((*pos).node.next);
                }
            }
            if a.visited != 1 {
                failures += 1;
            }
            if b.visited != 1 {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_del() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(6);
        let mut a = HashtableTestEntry::new();
        let mut b = HashtableTestEntry::new();
        unsafe {
            a.key = 1;
            a.data = 13;
            hash_add(hash.as_mut_ptr(), 6, &mut a.node, a.key);
            b.key = 2;
            b.data = 10;
            b.visited = 0;
            hash_add(hash.as_mut_ptr(), 6, &mut b.node, b.key);

            hash_del(&mut b.node);
            // hash_for_each_possible over b.key's bucket.
            let bkt = hash_min(b.key, 6) as usize;
            let mut pos = entry_safe((*hash.as_ptr().add(bkt)).first);
            while !pos.is_null() {
                (*pos).visited += 1;
                if (*pos).key == b.key {
                    failures += 1; // KUNIT_EXPECT_NE violation
                }
                pos = entry_safe((*pos).node.next);
            }
            if b.visited != 0 {
                failures += 1;
            }
            hash_del(&mut a.node);
            if !hash_empty(hash.as_ptr(), 6) {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_for_each() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(3);
        let mut entries: [HashtableTestEntry; 3] = core::array::from_fn(|_| HashtableTestEntry::new());
        unsafe {
            for i in 0..3usize {
                entries[i].key = i as i32;
                entries[i].data = i as i32 + 10;
                entries[i].visited = 0;
                hash_add(hash.as_mut_ptr(), 3, &mut entries[i].node, entries[i].key);
            }
            let mut count = 0u32;
            for bkt in 0..(1usize << 3) {
                let mut pos = entry_safe((*hash.as_ptr().add(bkt)).first);
                while !pos.is_null() {
                    (*pos).visited += 1;
                    if (*pos).key < 0 || (*pos).key >= 3 {
                        failures += 1;
                    }
                    count += 1;
                    pos = entry_safe((*pos).node.next);
                }
            }
            if count != 3 {
                failures += 1;
            }
            for j in 0..3usize {
                if entries[j].visited != 1 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_for_each_safe() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(3);
        let mut entries: [HashtableTestEntry; 3] = core::array::from_fn(|_| HashtableTestEntry::new());
        unsafe {
            for i in 0..3usize {
                entries[i].key = i as i32;
                entries[i].data = i as i32 + 10;
                entries[i].visited = 0;
                hash_add(hash.as_mut_ptr(), 3, &mut entries[i].node, entries[i].key);
            }
            let mut count = 0u32;
            // hash_for_each_safe with deletion during iteration.
            for bkt in 0..(1usize << 3) {
                let mut pos = entry_safe((*hash.as_ptr().add(bkt)).first);
                while !pos.is_null() {
                    let n = (*pos).node.next;
                    (*pos).visited += 1;
                    if (*pos).key < 0 || (*pos).key >= 3 {
                        failures += 1;
                    }
                    count += 1;
                    hash_del(&mut (*pos).node);
                    pos = entry_safe(n);
                }
            }
            if count != 3 {
                failures += 1;
            }
            for j in 0..3usize {
                if entries[j].visited != 1 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_for_each_possible() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(5);
        let mut entries: [HashtableTestEntry; 4] = core::array::from_fn(|_| HashtableTestEntry::new());
        let mut buckets = [0usize; 2];
        unsafe {
            for i in 0..3usize {
                entries[i].key = 0;
                entries[i].data = i as i32;
                entries[i].visited = 0;
                hash_add(hash.as_mut_ptr(), 5, &mut entries[i].node, entries[i].key);
            }
            entries[3].key = 1;
            entries[3].data = 3;
            entries[3].visited = 0;
            hash_add(hash.as_mut_ptr(), 5, &mut entries[3].node, entries[3].key);

            let mut count = 0u32;
            // hash_for_each_possible over key 0's bucket.
            let bkt0 = hash_min(0, 5) as usize;
            let mut pos = entry_safe((*hash.as_ptr().add(bkt0)).first);
            while !pos.is_null() {
                (*pos).visited += 1;
                if (*pos).data < 0 || (*pos).data >= 4 {
                    failures += 1;
                }
                count += 1;
                pos = entry_safe((*pos).node.next);
            }
            for j in 0..3usize {
                if entries[j].visited != 1 {
                    failures += 1;
                }
            }
            // Save the buckets for the different keys.
            for bkt in 0..(1usize << 5) {
                let mut y = entry_safe((*hash.as_ptr().add(bkt)).first);
                while !y.is_null() {
                    if (*y).key < 0 || (*y).key > 1 {
                        failures += 1;
                    }
                    buckets[(*y).key as usize] = bkt;
                    y = entry_safe((*y).node.next);
                }
            }
            if buckets[0] == buckets[1] {
                if count != 4 {
                    failures += 1;
                }
                if entries[3].visited != 1 {
                    failures += 1;
                }
            } else {
                if count != 3 {
                    failures += 1;
                }
                if entries[3].visited != 0 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn hashtable_test_hash_for_each_possible_safe() {
        let mut failures = 0u32;
        let mut hash = def_hashtable!(5);
        let mut entries: [HashtableTestEntry; 4] = core::array::from_fn(|_| HashtableTestEntry::new());
        let mut buckets = [0usize; 2];
        unsafe {
            for i in 0..3usize {
                entries[i].key = 0;
                entries[i].data = i as i32;
                entries[i].visited = 0;
                hash_add(hash.as_mut_ptr(), 5, &mut entries[i].node, entries[i].key);
            }
            entries[3].key = 1;
            entries[3].data = 3;
            entries[3].visited = 0;
            hash_add(hash.as_mut_ptr(), 5, &mut entries[3].node, entries[3].key);

            let mut count = 0u32;
            let bkt0 = hash_min(0, 5) as usize;
            let mut pos = entry_safe((*hash.as_ptr().add(bkt0)).first);
            while !pos.is_null() {
                let n = (*pos).node.next;
                (*pos).visited += 1;
                if (*pos).data < 0 || (*pos).data >= 4 {
                    failures += 1;
                }
                count += 1;
                hash_del(&mut (*pos).node);
                pos = entry_safe(n);
            }
            for j in 0..3usize {
                if entries[j].visited != 1 {
                    failures += 1;
                }
            }
            for bkt in 0..(1usize << 5) {
                let mut y = entry_safe((*hash.as_ptr().add(bkt)).first);
                while !y.is_null() {
                    if (*y).key < 0 || (*y).key > 1 {
                        failures += 1;
                    }
                    buckets[(*y).key as usize] = bkt;
                    y = entry_safe((*y).node.next);
                }
            }
            if buckets[0] == buckets[1] {
                if count != 4 {
                    failures += 1;
                }
                if entries[3].visited != 1 {
                    failures += 1;
                }
            } else {
                if count != 3 {
                    failures += 1;
                }
                if entries[3].visited != 0 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }
}

struct HashtableTestRust;

impl kernel::Module for HashtableTestRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(HashtableTestRust)
    }
}

module! {
    type: HashtableTestRust,
    name: "hashtable_test",
    authors: ["Google LLC"],
    description: "KUnit test for the Kernel Hashtable structures",
    license: "GPL",
}
