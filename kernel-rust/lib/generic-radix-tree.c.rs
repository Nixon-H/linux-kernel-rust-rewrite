// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's generic radix tree core.
//!
//! This preserves the allocation, packed-root tagging, lookup, iterator,
//! preallocation, destruction, memory-ordering, ABI, and export behavior of
//! `lib/generic-radix-tree.c`. Primitive-only helpers expose kernel allocation
//! macros, volatile single-copy reads, release compare/exchange operations,
//! and exchange operations that bindgen/rustc cannot expand. They contain no
//! radix-tree algorithm, no C fallback implementation, and no C export shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};
use kernel::prelude::*;

/// Tagged root type used by the C ABI.
#[allow(non_camel_case_types)]
pub type genradix_root = bindings::genradix_root;

/// Node type used by the C ABI.
#[allow(non_camel_case_types)]
pub type genradix_node = bindings::genradix_node;

/// Generic radix-tree root storage, layout-compatible with upstream.
#[allow(non_camel_case_types)]
pub type __genradix = bindings::__genradix;

/// Generic radix-tree iterator state, layout-compatible with upstream.
#[allow(non_camel_case_types)]
pub type genradix_iter = bindings::genradix_iter;

const GENRADIX_NODE_SHIFT: usize = 9;
const GENRADIX_NODE_SIZE: usize = 1 << GENRADIX_NODE_SHIFT;
const BITS_PER_LONG: usize = usize::BITS as usize;
const GENRADIX_ARY: usize = GENRADIX_NODE_SIZE / core::mem::size_of::<usize>();

const fn const_ilog2_pow2(n: usize) -> usize {
    let mut bit = 0;
    while (1usize << bit) < n {
        bit += 1;
    }
    bit
}

const fn roundup_pow_of_two_const(n: usize) -> usize {
    let mut power = 1usize;
    while power < n {
        power <<= 1;
    }
    power
}

const GENRADIX_ARY_SHIFT: usize = const_ilog2_pow2(GENRADIX_ARY);
const GENRADIX_MAX_DEPTH: usize =
    (BITS_PER_LONG - GENRADIX_NODE_SHIFT + GENRADIX_ARY_SHIFT - 1) / GENRADIX_ARY_SHIFT;
const GENRADIX_DEPTH_MASK: usize = roundup_pow_of_two_const(GENRADIX_MAX_DEPTH + 1) - 1;

#[inline(always)]
fn genradix_depth_shift(depth: u32) -> i32 {
    (GENRADIX_NODE_SHIFT + GENRADIX_ARY_SHIFT * depth as usize) as i32
}

#[inline(always)]
fn genradix_depth_size(depth: u32) -> usize {
    // `wrapping_shl` is the kernel-machine behavior for the extreme depths at
    // which the upstream mathematical value cannot fit in an unsigned long.
    // Ordinary validated depths never reach that boundary.
    1usize.wrapping_shl(genradix_depth_shift(depth) as u32)
}

#[inline(always)]
fn genradix_root_to_depth(root: *mut genradix_root) -> u32 {
    (root as usize & GENRADIX_DEPTH_MASK) as u32
}

#[inline(always)]
fn genradix_root_to_node(root: *mut genradix_root) -> *mut genradix_node {
    (root as usize & !GENRADIX_DEPTH_MASK) as *mut genradix_node
}

#[inline(always)]
fn genradix_node_to_root(node: *mut genradix_node, depth: u32) -> *mut genradix_root {
    ((node as usize) | depth as usize) as *mut genradix_root
}

#[inline(always)]
fn ilog2_kernel(n: usize) -> i32 {
    if n == 0 {
        // This is the in-practice upstream nonconstant result needed for
        // offset zero: fls(0) - 1 evaluates to -1 on the supported targets.
        -1
    } else {
        (usize::BITS - 1 - n.leading_zeros()) as i32
    }
}

#[inline(always)]
unsafe fn children_base(node: *mut genradix_node) -> *mut *mut genradix_node {
    node.cast::<*mut genradix_node>()
}

#[inline(always)]
unsafe fn child_slot(node: *mut genradix_node, index: usize) -> *mut *mut genradix_node {
    // SAFETY: callers compute indices below GENRADIX_ARY for a valid node.
    unsafe { children_base(node).add(index) }
}

#[inline(always)]
unsafe fn read_child_plain(node: *mut genradix_node, index: usize) -> *mut genradix_node {
    // SAFETY: `index` is valid for a live node. This corresponds to a plain
    // upstream `n->children[i]` load, not a READ_ONCE load.
    unsafe { child_slot(node, index).read() }
}

#[inline(always)]
unsafe fn leaf_byte(node: *mut genradix_node, offset: usize) -> *mut c_void {
    // SAFETY: the radix algorithms constrain `offset` to the 512-byte leaf.
    unsafe { node.cast::<u8>().add(offset).cast::<c_void>() }
}

#[inline(always)]
unsafe fn alloc_node(gfp: bindings::gfp_t) -> *mut genradix_node {
    // SAFETY: allocation is a kernel primitive with no Rust aliasing contract.
    unsafe { bindings::genradix_alloc_node(GENRADIX_NODE_SIZE, gfp).cast::<genradix_node>() }
}

#[inline(always)]
unsafe fn free_node(node: *mut genradix_node) {
    // SAFETY: `node` is null or a live genradix allocation owned by the tree.
    unsafe { bindings::genradix_free_node(node.cast::<c_void>()) }
}

#[inline(always)]
unsafe fn read_root(radix: *mut __genradix) -> *mut genradix_root {
    // SAFETY: `radix` is valid by the caller ABI.
    unsafe { bindings::genradix_read_root(radix.cast::<c_void>()).cast::<genradix_root>() }
}

#[inline(always)]
unsafe fn cmpxchg_root_release(
    radix: *mut __genradix,
    old: *mut genradix_root,
    new: *mut genradix_root,
) -> *mut genradix_root {
    // SAFETY: all pointers obey the upstream helper contract.
    unsafe {
        bindings::genradix_cmpxchg_root_release(
            radix.cast::<c_void>(),
            old.cast::<c_void>(),
            new.cast::<c_void>(),
        )
        .cast::<genradix_root>()
    }
}

#[inline(always)]
unsafe fn cmpxchg_node_release(
    slot: *mut *mut genradix_node,
    old: *mut genradix_node,
    new: *mut genradix_node,
) -> *mut genradix_node {
    // SAFETY: all pointers obey the upstream helper contract.
    unsafe {
        bindings::genradix_cmpxchg_node_release(
            slot.cast::<c_void>(),
            old.cast::<c_void>(),
            new.cast::<c_void>(),
        )
        .cast::<genradix_node>()
    }
}

#[inline(always)]
unsafe fn read_node_once(slot: *mut *mut genradix_node) -> *mut genradix_node {
    // SAFETY: `slot` is valid by the caller contract.
    unsafe { bindings::genradix_read_node_once(slot.cast::<c_void>()).cast::<genradix_node>() }
}

/// Look up a byte offset in a generic radix tree without allocating.
///
/// # Safety
///
/// `radix` must be a valid initialized generic radix tree. The returned raw
/// pointer has the upstream lifetime and aliasing contract.
#[export]
pub unsafe extern "C" fn __genradix_ptr(
    radix: *mut __genradix,
    mut offset: usize,
) -> *mut c_void {
    let root = unsafe { read_root(radix) };
    let mut node = genradix_root_to_node(root);
    let level = genradix_root_to_depth(root);
    let mut shift = genradix_depth_shift(level);

    if ilog2_kernel(offset) >= shift {
        return core::ptr::null_mut();
    }

    while !node.is_null() && shift > GENRADIX_NODE_SHIFT as i32 {
        shift -= GENRADIX_ARY_SHIFT as i32;
        node = unsafe { read_child_plain(node, offset >> shift) };
        offset &= (1usize << shift) - 1;
    }

    if node.is_null() {
        core::ptr::null_mut()
    } else {
        unsafe { leaf_byte(node, offset) }
    }
}

/// Look up a byte offset in a generic radix tree, allocating nodes as needed.
///
/// # Safety
///
/// `radix` must be valid, `preallocated` must be null or point to the
/// upstream preallocation handoff slot, and `gfp` must be a valid allocation
/// mask. The caller must honor upstream concurrency and lifetime rules.
#[export]
pub unsafe extern "C" fn __genradix_ptr_alloc(
    radix: *mut __genradix,
    offset: usize,
    preallocated: *mut *mut genradix_node,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    let mut v = unsafe { read_root(radix) };
    let mut new_node: *mut genradix_node = core::ptr::null_mut();
    let mut node: *mut genradix_node;
    let mut level: u32;
    let mut offset = offset;

    if !preallocated.is_null() {
        // This is exactly upstream `swap(new_node, *preallocated)` with
        // `new_node` initially NULL.
        new_node = unsafe { preallocated.read() };
        unsafe { preallocated.write(core::ptr::null_mut()) };
    }

    loop {
        loop {
            let r = v;
            node = genradix_root_to_node(r);
            level = genradix_root_to_depth(r);

            if !node.is_null() && ilog2_kernel(offset) < genradix_depth_shift(level) {
                break;
            }

            if new_node.is_null() {
                new_node = unsafe { alloc_node(gfp) };
                if new_node.is_null() {
                    return core::ptr::null_mut();
                }
            }

            unsafe { child_slot(new_node, 0).write(node) };
            let new_depth = if node.is_null() { level } else { level + 1 };
            let new_root = genradix_node_to_root(new_node, new_depth);

            v = unsafe { cmpxchg_root_release(radix, r, new_root) };
            if v == r {
                v = new_root;
                new_node = core::ptr::null_mut();
            } else {
                unsafe { child_slot(new_node, 0).write(core::ptr::null_mut()) };
            }
        }

        while level != 0 {
            level = level.wrapping_sub(1);
            let shift = genradix_depth_shift(level);
            let slot = unsafe { child_slot(node, offset >> shift) };
            offset = offset.wrapping_sub(0) & genradix_depth_size(level).wrapping_sub(1);

            node = unsafe { read_node_once(slot) };
            if node.is_null() {
                if new_node.is_null() {
                    new_node = unsafe { alloc_node(gfp) };
                    if new_node.is_null() {
                        return core::ptr::null_mut();
                    }
                }

                let old = unsafe {
                    cmpxchg_node_release(slot, core::ptr::null_mut(), new_node)
                };
                if old.is_null() {
                    node = new_node;
                    new_node = core::ptr::null_mut();
                } else {
                    node = old;
                }
            }
        }

        // Upstream only reaches here after the first loop breaks. Recompute
        // nothing: `node`/`level` are the live search values from that break.
        break;
    }

    if !new_node.is_null() {
        unsafe { free_node(new_node) };
    }

    unsafe { leaf_byte(node, offset) }
}

/// Return the first allocated leaf byte at or after an iterator offset.
///
/// # Safety
///
/// `iter` and `radix` must be valid and follow the upstream iterator state
/// contract. `objs_per_page` must match the type-erased object layout.
#[export]
pub unsafe extern "C" fn __genradix_iter_peek(
    iter: *mut genradix_iter,
    radix: *mut __genradix,
    objs_per_page: usize,
) -> *mut c_void {
    if unsafe { (*iter).offset } == usize::MAX {
        return core::ptr::null_mut();
    }

    'restart: loop {
        let root = unsafe { read_root(radix) };
        if root.is_null() {
            return core::ptr::null_mut();
        }

        let mut node = genradix_root_to_node(root);
        let mut level = genradix_root_to_depth(root);
        if ilog2_kernel(unsafe { (*iter).offset }) >= genradix_depth_shift(level) {
            return core::ptr::null_mut();
        }

        while level != 0 {
            level = level.wrapping_sub(1);
            let shift = genradix_depth_shift(level);
            let mut i = ((unsafe { (*iter).offset } >> shift) & (GENRADIX_ARY - 1)) as usize;

            while unsafe { read_child_plain(node, i) }.is_null() {
                let objs_per_ptr = genradix_depth_size(level);
                let old_offset = unsafe { (*iter).offset };
                let advanced = old_offset.wrapping_add(objs_per_ptr);
                if advanced < old_offset {
                    unsafe {
                        (*iter).offset = usize::MAX;
                        (*iter).pos = usize::MAX;
                    }
                    return core::ptr::null_mut();
                }

                i = i.wrapping_add(1);
                let rounded = advanced & !(objs_per_ptr.wrapping_sub(1));
                unsafe {
                    (*iter).offset = rounded;
                    (*iter).pos = (rounded >> GENRADIX_NODE_SHIFT).wrapping_mul(objs_per_page);
                }
                if i == GENRADIX_ARY {
                    continue 'restart;
                }
            }

            node = unsafe { read_child_plain(node, i) };
        }

        return unsafe { leaf_byte(node, (*iter).offset & (GENRADIX_NODE_SIZE - 1)) };
    }
}

/// Return the first allocated leaf byte at or before an iterator offset.
///
/// # Safety
///
/// `iter` and `radix` must be valid and follow the upstream reverse-iterator
/// state contract. The two layout parameters must match the object type.
#[export]
pub unsafe extern "C" fn __genradix_iter_peek_prev(
    iter: *mut genradix_iter,
    radix: *mut __genradix,
    objs_per_page: usize,
    obj_size_plus_page_remainder: usize,
) -> *mut c_void {
    if unsafe { (*iter).offset } == usize::MAX {
        return core::ptr::null_mut();
    }

    'restart: loop {
        let root = unsafe { read_root(radix) };
        if root.is_null() {
            return core::ptr::null_mut();
        }

        let mut node = genradix_root_to_node(root);
        let mut level = genradix_root_to_depth(root);
        if ilog2_kernel(unsafe { (*iter).offset }) >= genradix_depth_shift(level) {
            let size = genradix_depth_size(level);
            unsafe {
                (*iter).offset = size;
                (*iter).pos = (size >> GENRADIX_NODE_SHIFT).wrapping_mul(objs_per_page);
                (*iter).offset = (*iter).offset.wrapping_sub(obj_size_plus_page_remainder);
                (*iter).pos = (*iter).pos.wrapping_sub(1);
            }
        }

        while level != 0 {
            level = level.wrapping_sub(1);
            let shift = genradix_depth_shift(level);
            let mut i = ((unsafe { (*iter).offset } >> shift) & (GENRADIX_ARY - 1)) as usize;

            while unsafe { read_child_plain(node, i) }.is_null() {
                let objs_per_ptr = genradix_depth_size(level);
                let rounded = unsafe { (*iter).offset } & !(objs_per_ptr.wrapping_sub(1));
                unsafe {
                    (*iter).offset = rounded;
                    (*iter).pos = (rounded >> GENRADIX_NODE_SHIFT).wrapping_mul(objs_per_page);
                }

                if rounded == 0 {
                    return core::ptr::null_mut();
                }

                unsafe {
                    (*iter).offset = (*iter).offset.wrapping_sub(obj_size_plus_page_remainder);
                    (*iter).pos = (*iter).pos.wrapping_sub(1);
                }

                if i == 0 {
                    continue 'restart;
                }
                i = i.wrapping_sub(1);
            }

            node = unsafe { read_child_plain(node, i) };
        }

        return unsafe { leaf_byte(node, (*iter).offset & (GENRADIX_NODE_SIZE - 1)) };
    }
}

unsafe fn genradix_free_recurse(node: *mut genradix_node, level: u32) {
    if level != 0 && !node.is_null() {
        for i in 0..GENRADIX_ARY {
            let child = unsafe { read_child_plain(node, i) };
            if !child.is_null() {
                unsafe { genradix_free_recurse(child, level - 1) };
            }
        }
    }
    unsafe { free_node(node) };
}

/// Preallocate all leaf nodes needed for byte offsets below `size`.
///
/// # Safety
///
/// `radix` must be a valid generic radix tree and `gfp` a valid allocation
/// mask. Concurrent users must follow upstream allocation rules.
#[export]
pub unsafe extern "C" fn __genradix_prealloc(
    radix: *mut __genradix,
    size: usize,
    gfp: bindings::gfp_t,
) -> c_int {
    let mut offset = 0usize;
    while offset < size {
        if unsafe { __genradix_ptr_alloc(radix, offset, core::ptr::null_mut(), gfp) }.is_null() {
            return -(bindings::ENOMEM as c_int);
        }
        offset = offset.wrapping_add(GENRADIX_NODE_SIZE);
    }
    0
}

/// Free all nodes owned by a generic radix tree and reset it to empty.
///
/// # Safety
///
/// `radix` must be valid and no concurrent accessor may use the tree while it
/// is being destroyed unless the caller provides the upstream synchronization.
#[export]
pub unsafe extern "C" fn __genradix_free(radix: *mut __genradix) {
    let root = unsafe {
        bindings::genradix_xchg_root(radix.cast::<c_void>(), core::ptr::null_mut())
            .cast::<genradix_root>()
    };
    unsafe {
        genradix_free_recurse(genradix_root_to_node(root), genradix_root_to_depth(root));
    }
}

kernel::export_c_symbol!(__genradix_ptr);
kernel::export_c_symbol!(__genradix_ptr_alloc);
kernel::export_c_symbol!(__genradix_iter_peek);
kernel::export_c_symbol!(__genradix_iter_peek_prev);
kernel::export_c_symbol!(__genradix_prealloc);
kernel::export_c_symbol!(__genradix_free);

struct GenradixModule;

impl kernel::Module for GenradixModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: GenradixModule,
    name: "generic_radix_tree",
    authors: ["Kent Overstreet", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Generic radix tree implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(generic_radix_tree_rust)]
mod tests {
    use super::*;

    fn empty_tree() -> __genradix {
        __genradix {
            root: core::ptr::null_mut(),
        }
    }

    unsafe fn alloc_at(radix: *mut __genradix, offset: usize) -> *mut u8 {
        unsafe {
            __genradix_ptr_alloc(
                radix,
                offset,
                core::ptr::null_mut(),
                bindings::GFP_KERNEL,
            )
            .cast::<u8>()
        }
    }

    #[test]
    fn lookup_allocation_and_growth_preserve_bytes() {
        let mut tree = empty_tree();
        assert!(unsafe { __genradix_ptr(&mut tree, 0) }.is_null());

        let first = unsafe { alloc_at(&mut tree, 0) };
        assert!(!first.is_null());
        unsafe { *first = 0x5a };
        assert_eq!(unsafe { *__genradix_ptr(&mut tree, 0).cast::<u8>() }, 0x5a);

        for offset in [1usize, 511, 512, 513, 4095, 4096, 512 * 64, 512 * 64 + 511] {
            let p = unsafe { alloc_at(&mut tree, offset) };
            assert!(!p.is_null());
            unsafe { *p = (offset & 0xff) as u8 };
        }

        for offset in [1usize, 511, 512, 513, 4095, 4096, 512 * 64, 512 * 64 + 511] {
            let p = unsafe { __genradix_ptr(&mut tree, offset).cast::<u8>() };
            assert!(!p.is_null());
            assert_eq!(unsafe { *p }, (offset & 0xff) as u8);
        }
        assert!(unsafe { __genradix_ptr(&mut tree, usize::MAX) }.is_null());

        unsafe { __genradix_free(&mut tree) };
        assert!(tree.root.is_null());
    }

    #[test]
    fn preallocated_node_handoff_and_zero_fill_match_contract() {
        let mut tree = empty_tree();
        let pre = unsafe { alloc_node(bindings::GFP_KERNEL) };
        assert!(!pre.is_null());
        let mut pre_slot = pre;
        let p = unsafe {
            __genradix_ptr_alloc(&mut tree, 600, &mut pre_slot, bindings::GFP_KERNEL)
        };
        assert!(!p.is_null());
        assert!(pre_slot.is_null());
        assert_eq!(unsafe { *p.cast::<u8>() }, 0);
        unsafe { __genradix_free(&mut tree) };
    }

    #[test]
    fn forward_iteration_skips_unallocated_sparse_pages() {
        let mut tree = empty_tree();
        let explicit = unsafe { alloc_at(&mut tree, 4097) };
        assert!(!explicit.is_null());
        unsafe { *explicit = 0xa7 };

        let mut iter = genradix_iter { offset: 513, pos: 513 };
        let p = unsafe { __genradix_iter_peek(&mut iter, &mut tree, GENRADIX_NODE_SIZE) };
        assert!(!p.is_null());
        assert_eq!(iter.offset, 4096);
        assert_eq!(unsafe { *p.cast::<u8>() }, 0);

        iter.offset = 4097;
        iter.pos = 4097;
        let p = unsafe { __genradix_iter_peek(&mut iter, &mut tree, GENRADIX_NODE_SIZE) };
        assert!(!p.is_null());
        assert_eq!(iter.offset, 4097);
        assert_eq!(unsafe { *p.cast::<u8>() }, 0xa7);
        unsafe { __genradix_free(&mut tree) };
    }

    #[test]
    fn reverse_iteration_and_prealloc_match_contracts() {
        let mut tree = empty_tree();
        assert_eq!(unsafe { __genradix_prealloc(&mut tree, 1024, bindings::GFP_KERNEL) }, 0);
        for offset in [0usize, 511, 512, 1023] {
            assert!(!unsafe { __genradix_ptr(&mut tree, offset) }.is_null());
        }

        let mut iter = genradix_iter { offset: 1023, pos: 1023 };
        let p = unsafe { __genradix_iter_peek_prev(&mut iter, &mut tree, GENRADIX_NODE_SIZE, 1) };
        assert!(!p.is_null());
        assert_eq!(iter.offset, 1023);

        iter.offset = 512;
        iter.pos = 512;
        let p = unsafe { __genradix_iter_peek_prev(&mut iter, &mut tree, GENRADIX_NODE_SIZE, 1) };
        assert!(!p.is_null());
        assert_eq!(iter.offset, 512);
        unsafe { __genradix_free(&mut tree) };
        assert!(tree.root.is_null());

        let mut sparse = empty_tree();
        assert!(!unsafe { alloc_at(&mut sparse, 4097) }.is_null());
        iter.offset = 5120;
        iter.pos = 5120;
        let p = unsafe { __genradix_iter_peek_prev(&mut iter, &mut sparse, GENRADIX_NODE_SIZE, 1) };
        assert!(!p.is_null());
        assert_eq!(iter.offset, 4607);
        unsafe { __genradix_free(&mut sparse) };
    }
}
