// SPDX-License-Identifier: GPL-2.0-or-later
//! Pure-Rust migration of Linux 7.3.7 lib/radix-tree.c — exact transcription.
//! No C fallback implementation, no C export shim.
//! radix_tree_node IS xa_node (shared slab cache created here; xarray externs it).

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

#[cfg(CONFIG_BASE_SMALL = "y")]
const RADIX_TREE_MAP_SHIFT: c_uint = 4; // XA_CHUNK_SHIFT
#[cfg(not(CONFIG_BASE_SMALL = "y"))]
const RADIX_TREE_MAP_SHIFT: c_uint = 6; // XA_CHUNK_SHIFT
const RADIX_TREE_MAP_SIZE: c_ulong = 1 << RADIX_TREE_MAP_SHIFT;
const RADIX_TREE_MAP_MASK: c_ulong = RADIX_TREE_MAP_SIZE - 1;
const RADIX_TREE_MAX_TAGS: c_uint = 3; // XA_MAX_MARKS
const RADIX_TREE_TAG_LONGS: usize =
    (RADIX_TREE_MAP_SIZE as usize + usize::BITS as usize - 1) / usize::BITS as usize; // BITS_TO_LONGS(XA_CHUNK_SIZE)
const RADIX_TREE_INTERNAL_NODE: c_ulong = 2;
const BITS_PER_LONG: c_ulong = usize::BITS as c_ulong;
const IDR_FREE: c_uint = 0;
const ROOT_TAG_SHIFT: u32 = bindings::___GFP_LAST_BIT;
const ROOT_IS_IDR: c_ulong = 4;
const RADIX_TREE_MAX_PATH: c_uint = (usize::BITS + RADIX_TREE_MAP_SHIFT - 1) / RADIX_TREE_MAP_SHIFT;
const IDR_INDEX_BITS: c_uint = 8 * 4 - 1;
const IDR_MAX_PATH: c_uint = (IDR_INDEX_BITS + RADIX_TREE_MAP_SHIFT - 1) / RADIX_TREE_MAP_SHIFT;
const IDR_PRELOAD_SIZE: c_uint = IDR_MAX_PATH * 2 - 1;
const RT_PRELOAD_SIZE: c_uint = RADIX_TREE_MAX_PATH * 2 - 1;

const GFP_ZONEMASK_VALUE: u32 = (1u32 << bindings::___GFP_DMA_BIT)
    | (1u32 << bindings::___GFP_HIGHMEM_BIT)
    | (1u32 << bindings::___GFP_DMA32_BIT)
    | (1u32 << bindings::___GFP_MOVABLE_BIT);
const _: () = assert!(RADIX_TREE_MAX_TAGS + bindings::___GFP_LAST_BIT <= 32);
const _: () = assert!((ROOT_IS_IDR as u32) & !GFP_ZONEMASK_VALUE == 0);
const _: () = assert!(RADIX_TREE_MAP_SIZE <= 255);

#[inline(always)]
unsafe fn entry_to_node(ptr: *mut c_void) -> *mut bindings::xa_node {
    ((ptr as c_ulong) & !RADIX_TREE_INTERNAL_NODE) as *mut bindings::xa_node
}

#[inline(always)]
unsafe fn node_to_entry(ptr: *mut c_void) -> *mut c_void {
    ((ptr as c_ulong) | RADIX_TREE_INTERNAL_NODE) as *mut c_void
}

#[inline(always)]
fn rt_is_internal(entry: *mut c_void) -> bool {
    (entry as c_ulong) & 3 == RADIX_TREE_INTERNAL_NODE
}

#[inline(always)]
fn xa_is_value_rt(entry: *mut c_void) -> bool {
    (entry as c_ulong) & 1 != 0
}

#[inline(always)]
fn xa_is_node_rt(entry: *mut c_void) -> bool {
    rt_is_internal(entry) && (entry as c_ulong) > 4096
}

#[inline(always)]
fn xa_retry_entry() -> *mut c_void {
    (((256usize) << 2) | 2) as *mut c_void // xa_mk_internal(256)
}

#[inline(always)]
unsafe fn get_slot_offset(
    parent: *const bindings::xa_node,
    slot: *const *mut c_void,
) -> c_ulong {
    unsafe {
        if parent.is_null() {
            0
        } else {
            slot.offset_from((*parent).slots.as_ptr()) as c_ulong
        }
    }
}

#[inline(always)]
unsafe fn rt_descend(
    parent: *const bindings::xa_node,
    nodep: *mut *mut c_void,
    index: c_ulong,
) -> c_uint {
    unsafe {
        let offset = ((index >> (*parent).shift as usize) & RADIX_TREE_MAP_MASK) as c_uint;
        let entry = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*parent).slots[offset as usize]));
        *nodep = entry;
        offset
    }
}


#[inline(always)]
unsafe fn rcu_assign_pointer_slot(slot: *mut *mut c_void, v: *mut c_void) {
    unsafe {
        bindings::xa_rcu_assign_pointer(slot, v);
    }
}

#[inline(always)]
unsafe fn root_gfp_mask(root: *const bindings::xarray) -> bindings::gfp_t {
    unsafe {
        let gfp_zone_mask: c_ulong = ((1u32 << bindings::___GFP_DMA_BIT) | (1u32 << bindings::___GFP_HIGHMEM_BIT) | (1u32 << bindings::___GFP_DMA32_BIT) | (1u32 << bindings::___GFP_MOVABLE_BIT)) as c_ulong;
        ((*root).xa_flags as c_ulong & ((((1u64 << bindings::___GFP_LAST_BIT) - 1) as u32) as c_ulong & !gfp_zone_mask)) as bindings::gfp_t
    }
}

#[inline(always)]
unsafe fn tag_set_bit(node: *mut bindings::xa_node, tag: c_uint, offset: c_uint) {
    unsafe {
        let arr = (*node).__bindgen_anon_2.tags[tag as usize].as_mut_ptr();
        let w = arr.add((offset / BITS_PER_LONG as u32) as usize);
        let old = core::ptr::read_volatile(w);
        core::ptr::write_volatile(w, old | (1usize << (offset % BITS_PER_LONG as u32) as usize));
    }
}

#[inline(always)]
unsafe fn tag_clear_bit(node: *mut bindings::xa_node, tag: c_uint, offset: c_uint) {
    unsafe {
        let arr = (*node).__bindgen_anon_2.tags[tag as usize].as_mut_ptr();
        let w = arr.add((offset / BITS_PER_LONG as u32) as usize);
        let old = core::ptr::read_volatile(w);
        core::ptr::write_volatile(w, old & !(1usize << (offset % BITS_PER_LONG as u32) as usize));
    }
}

#[inline(always)]
unsafe fn tag_get_bit(node: *const bindings::xa_node, tag: c_uint, offset: c_uint) -> bool {
    unsafe {
        let arr = (*node).__bindgen_anon_2.tags[tag as usize].as_ptr();
        (core::ptr::read_volatile(arr.add((offset / BITS_PER_LONG as u32) as usize)) >> (offset % BITS_PER_LONG as u32) as usize) & 1 != 0
    }
}

#[inline(always)]
unsafe fn root_tag_set_fn(root: *mut bindings::xarray, tag: c_uint) {
    unsafe { (*root).xa_flags |= (1u32 << (tag + ROOT_TAG_SHIFT)) as bindings::gfp_t }
}

#[inline(always)]
unsafe fn root_tag_clear_fn(root: *mut bindings::xarray, tag: c_uint) {
    unsafe { (*root).xa_flags &= !(1u32 << (tag + ROOT_TAG_SHIFT)) as bindings::gfp_t }
}

#[inline(always)]
unsafe fn root_tag_clear_all(root: *mut bindings::xarray) {
    unsafe { (*root).xa_flags &= ((1u32 << ROOT_TAG_SHIFT) - 1) as bindings::gfp_t }
}

#[inline(always)]
unsafe fn root_tag_get_fn(root: *const bindings::xarray, tag: c_uint) -> bool {
    unsafe { ((*root).xa_flags as u32) & (1u32 << (tag + ROOT_TAG_SHIFT)) != 0 }
}

#[inline(always)]
unsafe fn root_tags_get_fn(root: *const bindings::xarray) -> c_uint {
    unsafe { (*root).xa_flags as u32 >> ROOT_TAG_SHIFT }
}

#[inline(always)]
unsafe fn is_idr(root: *const bindings::xarray) -> bool {
    unsafe { ((*root).xa_flags as c_ulong) & ROOT_IS_IDR != 0 }
}

#[inline(always)]
unsafe fn any_tag_set(node: *const bindings::xa_node, tag: c_uint) -> bool {
    unsafe {
        let arr = (*node).__bindgen_anon_2.tags[tag as usize].as_ptr();
        let mut v = 0usize;
        for i in 0..RADIX_TREE_TAG_LONGS {
            v |= core::ptr::read_volatile(arr.add(i));
        }
        v != 0
    }
}

#[inline(always)]
unsafe fn all_tag_set(node: *mut bindings::xa_node, tag: c_uint) {
    unsafe {
        let arr = (*node).__bindgen_anon_2.tags[tag as usize].as_mut_ptr();
        for i in 0..RADIX_TREE_TAG_LONGS {
            let done = i as c_ulong * BITS_PER_LONG;
            let remaining = RADIX_TREE_MAP_SIZE - done;
            let value = if remaining >= BITS_PER_LONG {
                !0usize
            } else {
                (1usize << remaining as usize) - 1
            };
            core::ptr::write_volatile(arr.add(i), value);
        }
    }
}

#[inline(always)]
fn ffs(x: c_ulong) -> c_ulong {
    (x as usize).trailing_zeros() as c_ulong
}

#[inline(always)]
unsafe fn rt_find_next_bit(
    node: *const bindings::xa_node,
    tag: c_uint,
    offset: c_ulong,
) -> c_ulong {
    unsafe {
        if offset < RADIX_TREE_MAP_SIZE {
            let arr = (*node).__bindgen_anon_2.tags[tag as usize].as_ptr();
            let mut a = arr.add((offset / BITS_PER_LONG) as usize);
            let mut off = offset;
            let mut tmp = core::ptr::read_volatile(a) >> (off % BITS_PER_LONG) as usize;
            if tmp != 0 {
                return ffs(tmp) + off;
            }
            off = (off + BITS_PER_LONG) & !(BITS_PER_LONG - 1);
            while off < RADIX_TREE_MAP_SIZE {
                a = a.add(1);
                tmp = core::ptr::read_volatile(a);
                if tmp != 0 {
                    return ffs(tmp) + off;
                }
                off += BITS_PER_LONG;
            }
        }
        RADIX_TREE_MAP_SIZE
    }
}

#[inline(always)]
unsafe fn iter_offset(iter: *const bindings::radix_tree_iter) -> c_uint {
    unsafe { ((*iter).index & RADIX_TREE_MAP_MASK) as c_uint }
}

#[inline(always)]
fn shift_maxindex(shift: c_uint) -> c_ulong {
    (RADIX_TREE_MAP_SIZE << shift as usize).wrapping_sub(1)
}

#[inline(always)]
fn node_maxindex(node: *const bindings::xa_node) -> c_ulong {
    unsafe { shift_maxindex((*node).shift as c_uint) }
}

#[inline(always)]
unsafe fn next_index(index: c_ulong, node: *const bindings::xa_node, offset: c_ulong) -> c_ulong {
    unsafe { (index & !node_maxindex(node)).wrapping_add(offset << (*node).shift as usize) }
}


unsafe fn radix_tree_node_alloc(
    gfp_mask: bindings::gfp_t,
    parent: *mut bindings::xa_node,
    root: *mut bindings::xarray,
    shift: c_uint,
    offset: c_uint,
    count: c_uint,
    nr_values: c_uint,
) -> *mut bindings::xa_node {
    unsafe {
        let mut ret: *mut bindings::xa_node;

        if !bindings::xa_gfpflags_allow_blocking(gfp_mask) && !bindings::rt_in_interrupt() {
            // preload fast path
            ret = bindings::rt_kmem_cache_alloc_nowarn(gfp_mask) as *mut bindings::xa_node;
            if ret.is_null() {
                let rtp = bindings::rt_preload_this_cpu() as *mut bindings::radix_tree_preload;
                if (*rtp).nr != 0 {
                    ret = (*rtp).nodes;
                    (*rtp).nodes = (*ret).parent;
                    (*rtp).nr -= 1;
                }
                bindings::rt_kmemleak_update(ret as *mut c_void);
            }
        } else {
            ret = bindings::rt_kmem_cache_alloc(gfp_mask) as *mut bindings::xa_node;
        }

        if rt_is_internal(ret as *mut c_void) {
            bindings::rt_bug();
        }

        if !ret.is_null() {
            (*ret).shift = shift as u8;
            (*ret).offset = offset as u8;
            (*ret).count = count as u8;
            (*ret).nr_values = nr_values as u8;
            (*ret).parent = parent as *mut bindings::xa_node;
            (*ret).array = root;
        }
        ret
    }
}

/// # Safety
/// Upstream contract.
#[no_mangle]
pub unsafe extern "C" fn radix_tree_node_rcu_free(head: *mut bindings::callback_head) {
    unsafe {
        let node = bindings::rt_node_container_of_rcu(head) as *mut bindings::xa_node;
        core::ptr::write_bytes((*node).slots.as_mut_ptr() as *mut u8, 0, core::mem::size_of_val(&(*node).slots));
        core::ptr::write_bytes(
            (*node).__bindgen_anon_2.tags.as_mut_ptr() as *mut u8,
            0,
            core::mem::size_of_val(&(*node).__bindgen_anon_2.tags),
        );
        bindings::rt_init_list_head_private(node as *mut c_void);
        bindings::rt_kmem_cache_free(node as *mut c_void);
    }
}

#[inline(always)]
unsafe fn radix_tree_node_free(node: *mut bindings::xa_node) {
    unsafe {
        bindings::rt_call_rcu(
            &mut (*node).__bindgen_anon_1.callback_head as *mut bindings::callback_head,
            radix_tree_node_rcu_free as *mut c_void,
        );
    }
}

unsafe fn __radix_tree_preload(gfp_mask: bindings::gfp_t, nr: c_uint) -> c_int {
    unsafe {
        let mut ret: c_int = -(bindings::ENOMEM as c_int);
        let gfp_mask = gfp_mask & !((1u32 << bindings::___GFP_ACCOUNT_BIT) as bindings::gfp_t);

        bindings::rt_local_lock_preloads();
        let mut rtp = bindings::rt_preload_this_cpu() as *mut bindings::radix_tree_preload;
        while (*rtp).nr < nr {
            bindings::rt_local_unlock_preloads();
            let node = bindings::rt_kmem_cache_alloc(gfp_mask) as *mut bindings::xa_node;
            if node.is_null() {
                return ret;
            }
            bindings::rt_local_lock_preloads();
            rtp = bindings::rt_preload_this_cpu() as *mut bindings::radix_tree_preload;
            if (*rtp).nr < nr {
                (*node).parent = (*rtp).nodes as *mut bindings::xa_node;
                (*rtp).nodes = node;
                (*rtp).nr += 1;
            } else {
                bindings::rt_kmem_cache_free(node as *mut c_void);
            }
        }
        ret = 0;
        // out: lock still held on success path? upstream returns with lock held when ret==0? NO:
        // upstream: lock released only via preload_end by callers; __radix_tree_preload keeps lock held on success.
        ret
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_preload(gfp_mask: bindings::gfp_t) -> c_int {
    unsafe {
        if !bindings::xa_gfpflags_allow_blocking(gfp_mask) {
            bindings::rt_warn_on_once();
        }
        __radix_tree_preload(gfp_mask, RT_PRELOAD_SIZE)
    }
}
kernel::export_c_symbol!(radix_tree_preload);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_maybe_preload(gfp_mask: bindings::gfp_t) -> c_int {
    unsafe {
        if bindings::xa_gfpflags_allow_blocking(gfp_mask) {
            return __radix_tree_preload(gfp_mask, RT_PRELOAD_SIZE);
        }
        bindings::rt_local_lock_preloads();
        0
    }
}
kernel::export_c_symbol!(radix_tree_maybe_preload);

unsafe fn radix_tree_load_root(
    root: *const bindings::xarray,
    nodep: *mut *mut c_void,
    maxindex: *mut c_ulong,
) -> c_uint {
    unsafe {
        let node = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*root).xa_head));
        *nodep = node;

        if rt_is_internal(node) {
            let n = entry_to_node(node);
            *maxindex = node_maxindex(n);
            return (*n).shift as c_uint + RADIX_TREE_MAP_SHIFT;
        }

        *maxindex = 0;
        0
    }
}

unsafe fn radix_tree_extend(
    root: *mut bindings::xarray,
    gfp: bindings::gfp_t,
    index: c_ulong,
    shift: c_uint,
) -> c_int {
    unsafe {
        let mut entry: *mut c_void;
        let mut maxshift = shift;
        let mut shift = shift;

        while index > shift_maxindex(maxshift) {
            maxshift += RADIX_TREE_MAP_SHIFT;
        }

        entry = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*root).xa_head));
        if entry.is_null() && (!is_idr(root) || root_tag_get_fn(root, IDR_FREE)) {
            return (maxshift + RADIX_TREE_MAP_SHIFT) as c_int;
        }

        loop {
            let node = radix_tree_node_alloc(gfp, core::ptr::null_mut(), root, shift, 0, 1, 0);
            if node.is_null() {
                return -(bindings::ENOMEM as c_int);
            }

            if is_idr(root) {
                all_tag_set(node, IDR_FREE);
                if !root_tag_get_fn(root, IDR_FREE) {
                    tag_clear_bit(node, IDR_FREE, 0);
                    root_tag_set_fn(root, IDR_FREE);
                }
            } else {
                for tag in 0..RADIX_TREE_MAX_TAGS {
                    if root_tag_get_fn(root, tag) {
                        tag_set_bit(node, tag, 0);
                    }
                }
            }

            if shift > BITS_PER_LONG as c_uint {
                bindings::rt_bug();
            }

            if !entry.is_null() && rt_is_internal(entry) {
                (*(entry_to_node(entry))).parent = node;
            } else if !entry.is_null() && xa_is_value_rt(entry) {
                (*node).nr_values = 1;
            }

            (*node).slots[0] = entry;
            entry = node_to_entry(node as *mut c_void);
            rcu_assign_pointer_slot(core::ptr::addr_of_mut!((*root).xa_head), entry);
            shift += RADIX_TREE_MAP_SHIFT;
            if shift > maxshift {
                break;
            }
        }

        (maxshift + RADIX_TREE_MAP_SHIFT) as c_int
    }
}

unsafe fn radix_tree_shrink(root: *mut bindings::xarray) -> bool {
    unsafe {
        let mut shrunk = false;
        loop {
            let mut node = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*root).xa_head));
            if node.is_null() || !rt_is_internal(node) {
                break;
            }
            node = entry_to_node(node) as *mut c_void;
            let node = node as *mut bindings::xa_node;
            if (*node).count != 1 {
                break;
            }
            let child = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*node).slots[0]));
            if child.is_null() {
                break;
            }
            if (*node).shift == 0 && is_idr(root) {
                break;
            }
            if rt_is_internal(child) {
                (*(entry_to_node(child))).parent = core::ptr::null_mut();
            }
            (*root).xa_head = child;

            if is_idr(root) && !tag_get_bit(node, IDR_FREE, 0) {
                root_tag_clear_fn(root, IDR_FREE);
            }
            (*node).count = 0;
            if !rt_is_internal(child) {
                (*node).slots[0] = xa_retry_entry();
            }
            if bindings::rt_list_empty_private(node as *mut c_void) == 0 {
                bindings::rt_warn_on_once();
            }
            radix_tree_node_free(node);
            shrunk = true;
        }
        shrunk
    }
}

unsafe fn delete_node(root: *mut bindings::xarray, mut node: *mut bindings::xa_node) -> bool {
    unsafe {
        let mut deleted = false;
        while !node.is_null() {
            if (*node).count != 0 {
                if node_to_entry(node as *mut c_void) == bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*root).xa_head)) {
                    deleted = radix_tree_shrink(root) || deleted;
                }
                return deleted;
            }
            let parent = (*node).parent;
            if !parent.is_null() {
                (*parent).slots[(*node).offset as usize] = core::ptr::null_mut();
                (*parent).count = (*parent).count.wrapping_sub(1);
            } else {
                if !is_idr(root) {
                    root_tag_clear_all(root);
                }
                (*root).xa_head = core::ptr::null_mut();
            }
            if bindings::rt_list_empty_private(node as *mut c_void) == 0 {
                bindings::rt_warn_on_once();
            }
            radix_tree_node_free(node);
            deleted = true;
            node = parent;
        }
        deleted
    }
}

unsafe fn __radix_tree_create(
    root: *mut bindings::xarray,
    index: c_ulong,
    nodep: *mut *mut bindings::xa_node,
    slotp: *mut *mut *mut c_void,
) -> c_int {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut child: *mut c_void = core::ptr::null_mut();
        let mut slot: *mut *mut c_void = core::ptr::addr_of_mut!((*root).xa_head);
        let mut maxindex: c_ulong = 0;
        let mut offset: c_uint = 0;
        let max = index;
        let gfp = root_gfp_mask(root);

        let mut shift = radix_tree_load_root(root, &mut child, &mut maxindex);

        if max > maxindex {
            let error = radix_tree_extend(root, gfp, max, shift);
            if error < 0 {
                return error;
            }
            shift = error as c_uint;
            child = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*root).xa_head));
        }

        while shift > 0 {
            shift -= RADIX_TREE_MAP_SHIFT;
            if child.is_null() {
                let n = radix_tree_node_alloc(gfp, node, root, shift, offset, 0, 0);
                if n.is_null() {
                    return -(bindings::ENOMEM as c_int);
                }
                child = n as *mut c_void;
                rcu_assign_pointer_slot(slot, node_to_entry(child));
                if !node.is_null() {
                    (*node).count = (*node).count.wrapping_add(1);
                }
            } else if !rt_is_internal(child) {
                break;
            }
            node = entry_to_node(child);
            offset = rt_descend(node, &mut child, index);
            slot = core::ptr::addr_of_mut!((*node).slots[offset as usize]);
        }

        if !nodep.is_null() {
            *nodep = node;
        }
        if !slotp.is_null() {
            *slotp = slot;
        }
        0
    }
}

unsafe fn radix_tree_free_nodes(node: *mut bindings::xa_node) {
    unsafe {
        let mut offset: c_uint = 0;
        let mut child = entry_to_node(node as *mut c_void);

        loop {
            let entry = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*child).slots[offset as usize]));
            if xa_is_node_rt(entry) && (*child).shift != 0 {
                child = entry_to_node(entry);
                offset = 0;
                continue;
            }
            offset += 1;
            while offset as c_ulong == RADIX_TREE_MAP_SIZE {
                let old = child;
                offset = (*child).offset as c_uint + 1;
                child = (*child).parent;
                if bindings::rt_list_empty_private(old as *mut c_void) == 0 {
                    bindings::rt_warn_on_once();
                }
                radix_tree_node_free(old);
                if old == entry_to_node(node as *mut c_void) {
                    return;
                }
            }
        }
    }
}

#[inline(always)]
unsafe fn insert_entries(node: *mut bindings::xa_node, slot: *mut *mut c_void, item: *mut c_void) -> c_int {
    unsafe {
        if !(*slot).is_null() {
            return -(bindings::EEXIST as c_int);
        }
        rcu_assign_pointer_slot(slot, item);
        if !node.is_null() {
            (*node).count = (*node).count.wrapping_add(1);
            if xa_is_value_rt(item) {
                (*node).nr_values = (*node).nr_values.wrapping_add(1);
            }
        }
        1
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_insert(
    root: *mut bindings::xarray,
    index: c_ulong,
    item: *mut c_void,
) -> c_int {
    unsafe {
        if rt_is_internal(item) {
            bindings::rt_bug();
        }
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: *mut *mut c_void = core::ptr::null_mut();
        let error = __radix_tree_create(root, index, &mut node, &mut slot);
        if error != 0 {
            return error;
        }
        let error = insert_entries(node, slot, item);
        if error < 0 {
            return error;
        }
        if !node.is_null() {
            let offset = get_slot_offset(node, slot as *const *mut c_void) as c_uint;
            if tag_get_bit(node, 0, offset) || tag_get_bit(node, 1, offset) || tag_get_bit(node, 2, offset) {
                bindings::rt_bug();
            }
        } else if root_tags_get_fn(root) != 0 {
            bindings::rt_bug();
        }
        0
    }
}
kernel::export_c_symbol!(radix_tree_insert);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __radix_tree_lookup(
    root: *const bindings::xarray,
    index: c_ulong,
    nodep: *mut *mut bindings::xa_node,
    slotp: *mut *mut *mut c_void,
) -> *mut c_void {
    unsafe { __radix_tree_lookup_impl(root, index, nodep, slotp) }
}

unsafe fn __radix_tree_lookup_impl(
    root: *const bindings::xarray,
    index: c_ulong,
    nodep: *mut *mut bindings::xa_node,
    slotp: *mut *mut *mut c_void,
) -> *mut c_void {
    unsafe {
        let mut node: *mut c_void;
        let mut parent: *mut bindings::xa_node;
        let mut maxindex: c_ulong = 0;
        let mut slot: *mut *mut c_void;

        'restart: loop {
            parent = core::ptr::null_mut();
            slot = &mut (*(root as *mut bindings::xarray)).xa_head as *mut *mut c_void;
            node = core::ptr::null_mut();
            radix_tree_load_root(root, &mut node, &mut maxindex);
            if index > maxindex {
                return core::ptr::null_mut();
            }

            while rt_is_internal(node) {
                parent = entry_to_node(node);
                let offset = rt_descend(parent, &mut node, index);
                slot = (*parent).slots.as_mut_ptr().add(offset as usize);
                if node == xa_retry_entry() {
                    continue 'restart;
                }
                if (*parent).shift == 0 {
                    break;
                }
            }

            if !nodep.is_null() {
                *nodep = parent;
            }
            if !slotp.is_null() {
                *slotp = slot;
            }
            return node;
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_lookup_slot(
    root: *const bindings::xarray,
    index: c_ulong,
) -> *mut *mut c_void {
    unsafe {
        let mut slot: *mut *mut c_void = core::ptr::null_mut();
        if __radix_tree_lookup_impl(root, index, core::ptr::null_mut(), &mut slot).is_null() {
            return core::ptr::null_mut();
        }
        slot
    }
}
kernel::export_c_symbol!(radix_tree_lookup_slot);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_lookup(
    root: *const bindings::xarray,
    index: c_ulong,
) -> *mut c_void {
    unsafe { __radix_tree_lookup_impl(root, index, core::ptr::null_mut(), core::ptr::null_mut()) }
}
kernel::export_c_symbol!(radix_tree_lookup);

#[inline(always)]
unsafe fn replace_slot(
    slot: *mut *mut c_void,
    item: *mut c_void,
    node: *mut bindings::xa_node,
    count: c_int,
    values: c_int,
) {
    unsafe {
        if !node.is_null() && (count != 0 || values != 0) {
            (*node).count = ((*node).count as c_int + count) as u8;
            (*node).nr_values = ((*node).nr_values as c_int + values) as u8;
        }
        rcu_assign_pointer_slot(slot, item);
    }
}

#[inline(always)]
unsafe fn node_tag_get(
    root: *const bindings::xarray,
    node: *const bindings::xa_node,
    tag: c_uint,
    offset: c_uint,
) -> bool {
    unsafe {
        if !node.is_null() {
            return tag_get_bit(node, tag, offset);
        }
        root_tag_get_fn(root, tag)
    }
}

#[inline(always)]
unsafe fn calculate_count(
    root: *mut bindings::xarray,
    node: *mut bindings::xa_node,
    slot: *mut *mut c_void,
    item: *mut c_void,
    old: *mut c_void,
) -> c_int {
    unsafe {
        if is_idr(root) {
            let offset = get_slot_offset(node, slot as *const *mut c_void) as c_uint;
            let free = node_tag_get(root, node, IDR_FREE, offset);
            if !free {
                return 0;
            }
            if old.is_null() {
                return 1;
            }
        }
        (!item.is_null()) as c_int - (!old.is_null()) as c_int
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __radix_tree_replace(
    root: *mut bindings::xarray,
    node: *mut bindings::xa_node,
    slot: *mut *mut c_void,
    item: *mut c_void,
) {
    unsafe {
        let old = bindings::xa_rcu_dereference_raw(slot);
        let values = (xa_is_value_rt(item) as c_int) - (xa_is_value_rt(old) as c_int);
        let count = calculate_count(root, node, slot, item, old);

        if node.is_null() && slot != core::ptr::addr_of_mut!((*root).xa_head) && (count != 0 || values != 0) {
            bindings::rt_warn_on_once();
        }
        replace_slot(slot, item, node, count, values);

        if node.is_null() {
            return;
        }

        delete_node(root, node);
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_replace_slot(
    root: *mut bindings::xarray,
    slot: *mut *mut c_void,
    item: *mut c_void,
) {
    unsafe { __radix_tree_replace(root, core::ptr::null_mut(), slot, item) }
}
kernel::export_c_symbol!(radix_tree_replace_slot);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_iter_replace(
    root: *mut bindings::xarray,
    iter: *const bindings::radix_tree_iter,
    slot: *mut *mut c_void,
    item: *mut c_void,
) {
    unsafe { __radix_tree_replace(root, (*iter).node as *mut bindings::xa_node, slot, item) }
}

unsafe fn node_tag_set(
    root: *mut bindings::xarray,
    mut node: *mut bindings::xa_node,
    tag: c_uint,
    mut offset: c_uint,
) {
    unsafe {
        while !node.is_null() {
            if tag_get_bit(node, tag, offset) {
                return;
            }
            tag_set_bit(node, tag, offset);
            offset = (*node).offset as c_uint;
            node = (*node).parent;
        }

        if !root_tag_get_fn(root, tag) {
            root_tag_set_fn(root, tag);
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_tag_set(
    root: *mut bindings::xarray,
    index: c_ulong,
    tag: c_uint,
) -> *mut c_void {
    unsafe {
        let mut node: *mut c_void = core::ptr::null_mut();
        let mut maxindex: c_ulong = 0;

        radix_tree_load_root(root, &mut node, &mut maxindex);
        if index > maxindex {
            bindings::rt_bug();
        }

        while rt_is_internal(node) {
            let parent = entry_to_node(node);
            let offset = rt_descend(parent, &mut node, index);
            if node.is_null() {
                bindings::rt_bug();
            }
            if !tag_get_bit(parent, tag, offset) {
                tag_set_bit(parent, tag, offset);
            }
        }

        if !root_tag_get_fn(root, tag) {
            root_tag_set_fn(root, tag);
        }

        node
    }
}
kernel::export_c_symbol!(radix_tree_tag_set);

unsafe fn node_tag_clear(
    root: *mut bindings::xarray,
    mut node: *mut bindings::xa_node,
    tag: c_uint,
    mut offset: c_uint,
) {
    unsafe {
        while !node.is_null() {
            if !tag_get_bit(node, tag, offset) {
                return;
            }
            tag_clear_bit(node, tag, offset);
            if any_tag_set(node, tag) {
                return;
            }
            offset = (*node).offset as c_uint;
            node = (*node).parent;
        }

        if root_tag_get_fn(root, tag) {
            root_tag_clear_fn(root, tag);
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_tag_clear(
    root: *mut bindings::xarray,
    index: c_ulong,
    tag: c_uint,
) -> *mut c_void {
    unsafe {
        let mut node: *mut c_void = core::ptr::null_mut();
        let mut maxindex: c_ulong = 0;
        let mut offset: c_int = 0;

        radix_tree_load_root(root, &mut node, &mut maxindex);
        if index > maxindex {
            return core::ptr::null_mut();
        }
        let mut parent: *mut bindings::xa_node = core::ptr::null_mut();
        while rt_is_internal(node) {
            parent = entry_to_node(node);
            offset = rt_descend(parent, &mut node, index) as c_int;
        }
        if !node.is_null() {
            node_tag_clear(root, parent, tag, offset as c_uint);
        }
        node
    }
}
kernel::export_c_symbol!(radix_tree_tag_clear);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_iter_tag_clear(
    root: *mut bindings::xarray,
    iter: *const bindings::radix_tree_iter,
    tag: c_uint,
) {
    unsafe {
        node_tag_clear(root, (*iter).node as *mut bindings::xa_node, tag, iter_offset(iter));
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_tag_get(
    root: *const bindings::xarray,
    index: c_ulong,
    tag: c_uint,
) -> c_int {
    unsafe {
        if !root_tag_get_fn(root, tag) {
            return 0;
        }
        let mut node: *mut c_void = core::ptr::null_mut();
        let mut maxindex: c_ulong = 0;
        radix_tree_load_root(root, &mut node, &mut maxindex);
        if index > maxindex {
            return 0;
        }
        while rt_is_internal(node) {
            let parent = entry_to_node(node);
            let offset = rt_descend(parent, &mut node, index);
            if !tag_get_bit(parent, tag, offset) {
                return 0;
            }
            if node == xa_retry_entry() {
                break;
            }
        }
        1
    }
}
kernel::export_c_symbol!(radix_tree_tag_get);

const RADIX_TREE_ITER_TAG_MASK: c_uint = 0xff;
const RADIX_TREE_ITER_TAGGED: c_uint = 0x100;
const RADIX_TREE_ITER_CONTIG: c_uint = 0x200;

#[inline(always)]
unsafe fn radix_tree_iter_add(iter: *mut bindings::radix_tree_iter, slots: c_ulong) -> c_ulong {
    unsafe { (*iter).index.wrapping_add(slots) }
}

#[inline(always)]
unsafe fn rt_iter_retry(iter: *mut bindings::radix_tree_iter) -> *mut *mut c_void {
    unsafe {
        (*iter).next_index = (*iter).index;
        (*iter).tags = 0;
        core::ptr::null_mut()
    }
}

#[inline(always)]
unsafe fn radix_tree_iter_init(iter: *mut bindings::radix_tree_iter, start: c_ulong) -> *mut *mut c_void {
    unsafe {
        (*iter).index = 0;
        (*iter).next_index = start;
        core::ptr::null_mut()
    }
}

#[inline(always)]
unsafe fn radix_tree_chunk_size(iter: *const bindings::radix_tree_iter) -> c_long {
    unsafe { (*iter).next_index.wrapping_sub((*iter).index) as c_long }
}

#[inline(always)]
unsafe fn radix_tree_next_slot(
    mut slot: *mut *mut c_void,
    iter: *mut bindings::radix_tree_iter,
    flags: c_uint,
) -> *mut *mut c_void {
    unsafe {
        if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
            (*iter).tags >>= 1;
            if (*iter).tags == 0 {
                return core::ptr::null_mut();
            }
            if (*iter).tags & 1 != 0 {
                (*iter).index = radix_tree_iter_add(iter, 1);
                return slot.add(1);
            }
            if (flags & RADIX_TREE_ITER_CONTIG) == 0 {
                let mut offset = (*iter).tags.trailing_zeros() as c_ulong;
                (*iter).tags >>= offset;
                offset += 1;
                (*iter).index = radix_tree_iter_add(iter, offset);
                return slot.add(offset as usize);
            }
        } else {
            let mut count = radix_tree_chunk_size(iter);
            loop {
                count -= 1;
                if count <= 0 {
                    break;
                }
                slot = slot.add(1);
                (*iter).index = radix_tree_iter_add(iter, 1);
                if !(*slot).is_null() {
                    return slot;
                }
                if (flags & RADIX_TREE_ITER_CONTIG) != 0 {
                    (*iter).next_index = 0;
                    break;
                }
            }
        }
        core::ptr::null_mut()
    }
}

unsafe fn set_iter_tags(
    iter: *mut bindings::radix_tree_iter,
    node: *mut bindings::xa_node,
    offset: c_uint,
    tag: c_uint,
) {
    unsafe {
        let tag_long = (offset / BITS_PER_LONG as u32) as usize;
        let tag_bit = offset % BITS_PER_LONG as u32;

        if node.is_null() {
            (*iter).tags = 1;
            return;
        }
        (*iter).tags = ((*node).__bindgen_anon_2.tags[tag as usize][tag_long] >> tag_bit as usize) as c_ulong;
        if tag_long < RADIX_TREE_TAG_LONGS - 1 {
            if tag_bit != 0 {
                (*iter).tags |= ((*node).__bindgen_anon_2.tags[tag as usize][tag_long + 1] << (BITS_PER_LONG as u32 - tag_bit) as usize) as c_ulong;
            }
            (*iter).next_index = radix_tree_iter_add(iter, BITS_PER_LONG);
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_iter_resume(
    slot: *mut *mut c_void,
    iter: *mut bindings::radix_tree_iter,
) -> *mut *mut c_void {
    unsafe {
        let _ = slot;
        (*iter).index = radix_tree_iter_add(iter, 1);
        (*iter).next_index = (*iter).index;
        (*iter).tags = 0;
        core::ptr::null_mut()
    }
}
kernel::export_c_symbol!(radix_tree_iter_resume);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_next_chunk(
    root: *const bindings::xarray,
    iter: *mut bindings::radix_tree_iter,
    flags: c_uint,
) -> *mut *mut c_void {
    unsafe {
        let tag = flags & RADIX_TREE_ITER_TAG_MASK;
        let mut node: *mut bindings::xa_node;
        let mut child: *mut c_void = core::ptr::null_mut();
        let mut index: c_ulong;
        let mut maxindex: c_ulong = 0;

        if (flags & RADIX_TREE_ITER_TAGGED) != 0 && !root_tag_get_fn(root, tag) {
            return core::ptr::null_mut();
        }
        index = (*iter).next_index;
        if index == 0 && (*iter).index != 0 {
            return core::ptr::null_mut();
        }

        'restart: loop {
            radix_tree_load_root(root, &mut child, &mut maxindex);
            if index > maxindex {
                return core::ptr::null_mut();
            }
            if child.is_null() {
                return core::ptr::null_mut();
            }

            if !rt_is_internal(child) {
                (*iter).index = index;
                (*iter).next_index = maxindex.wrapping_add(1);
                (*iter).tags = 1;
                (*iter).node = core::ptr::null_mut();
                return core::ptr::addr_of_mut!((*(root as *mut bindings::xarray)).xa_head);
            }

            let mut offset: c_ulong;
            loop {
                node = entry_to_node(child);
                offset = rt_descend(node, &mut child, index) as c_ulong;
                let empty = if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
                    !tag_get_bit(node, tag, offset as c_uint)
                } else {
                    child.is_null()
                };
                if empty {
                    if (flags & RADIX_TREE_ITER_CONTIG) != 0 {
                        return core::ptr::null_mut();
                    }
                    if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
                        offset = rt_find_next_bit(node, tag, offset + 1);
                    } else {
                        loop {
                            offset += 1;
                            if offset >= RADIX_TREE_MAP_SIZE {
                                break;
                            }
                            let s = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*node).slots[offset as usize]));
                            if !s.is_null() {
                                break;
                            }
                        }
                    }
                    index &= !node_maxindex(node);
                    index = index.wrapping_add(offset << (*node).shift as usize);
                    if index == 0 {
                        return core::ptr::null_mut();
                    }
                    if offset == RADIX_TREE_MAP_SIZE {
                        continue 'restart;
                    }
                    child = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*node).slots[offset as usize]));
                }
                if child.is_null() {
                    continue 'restart;
                }
                if child == xa_retry_entry() {
                    break;
                }
                if !((*node).shift != 0 && rt_is_internal(child)) {
                    break;
                }
            }

            (*iter).index = (index & !node_maxindex(node)) | offset;
            (*iter).next_index = (index | node_maxindex(node)).wrapping_add(1);
            (*iter).node = node;
            if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
                set_iter_tags(iter, node, offset as c_uint, tag);
            }
            return (*node).slots.as_mut_ptr().add(offset as usize);
        }
    }
}

kernel::export_c_symbol!(radix_tree_next_chunk);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_gang_lookup(
    root: *const bindings::xarray,
    results: *mut *mut c_void,
    first_index: c_ulong,
    max_items: c_uint,
) -> c_uint {
    unsafe {
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let mut slot = radix_tree_iter_init(&mut iter, first_index);
        let mut ret: c_uint = 0;

        if max_items == 0 {
            return 0;
        }
        loop {
            if slot.is_null() {
                slot = radix_tree_next_chunk(root, &mut iter, 0);
                if slot.is_null() {
                    break;
                }
            }
            let entry = bindings::xa_rcu_dereference_raw(slot);
            *results.add(ret as usize) = entry;
            if !entry.is_null() {
                if rt_is_internal(entry) {
                    slot = rt_iter_retry(&mut iter);
                } else {
                    ret += 1;
                    if ret == max_items {
                        break;
                    }
                }
            }
            slot = radix_tree_next_slot(slot, &mut iter, 0);
        }
        ret
    }
}
kernel::export_c_symbol!(radix_tree_gang_lookup);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_gang_lookup_tag(
    root: *const bindings::xarray,
    results: *mut *mut c_void,
    first_index: c_ulong,
    max_items: c_uint,
    tag: c_uint,
) -> c_uint {
    unsafe {
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let mut slot = radix_tree_iter_init(&mut iter, first_index);
        let mut ret: c_uint = 0;
        let flags = RADIX_TREE_ITER_TAGGED | tag;

        if max_items == 0 {
            return 0;
        }
        loop {
            if slot.is_null() {
                slot = radix_tree_next_chunk(root, &mut iter, flags);
                if slot.is_null() {
                    break;
                }
            }
            let entry = bindings::xa_rcu_dereference_raw(slot);
            *results.add(ret as usize) = entry;
            if !entry.is_null() {
                if rt_is_internal(entry) {
                    slot = rt_iter_retry(&mut iter);
                } else {
                    ret += 1;
                    if ret == max_items {
                        break;
                    }
                }
            }
            slot = radix_tree_next_slot(slot, &mut iter, flags);
        }
        ret
    }
}
kernel::export_c_symbol!(radix_tree_gang_lookup_tag);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_gang_lookup_tag_slot(
    root: *const bindings::xarray,
    results: *mut *mut *mut c_void,
    first_index: c_ulong,
    max_items: c_uint,
    tag: c_uint,
) -> c_uint {
    unsafe {
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let mut slot = radix_tree_iter_init(&mut iter, first_index);
        let mut ret: c_uint = 0;
        let flags = RADIX_TREE_ITER_TAGGED | tag;

        if max_items == 0 {
            return 0;
        }
        loop {
            if slot.is_null() {
                slot = radix_tree_next_chunk(root, &mut iter, flags);
                if slot.is_null() {
                    break;
                }
            }
            *results.add(ret as usize) = slot;
            ret += 1;
            if ret == max_items {
                break;
            }
            slot = radix_tree_next_slot(slot, &mut iter, flags);
        }
        ret
    }
}
kernel::export_c_symbol!(radix_tree_gang_lookup_tag_slot);

unsafe fn __radix_tree_delete(
    root: *mut bindings::xarray,
    node: *mut bindings::xa_node,
    slot: *mut *mut c_void,
) -> bool {
    unsafe {
        let old = bindings::xa_rcu_dereference_raw(slot);
        let values: c_int = if xa_is_value_rt(old) { -1 } else { 0 };
        let offset = get_slot_offset(node, slot as *const *mut c_void) as c_uint;

        if is_idr(root) {
            node_tag_set(root, node, IDR_FREE, offset);
        } else {
            for tag in 0..RADIX_TREE_MAX_TAGS {
                node_tag_clear(root, node, tag, offset);
            }
        }
        replace_slot(slot, core::ptr::null_mut(), node, -1, values);
        !node.is_null() && delete_node(root, node)
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_iter_delete(
    root: *mut bindings::xarray,
    iter: *mut bindings::radix_tree_iter,
    slot: *mut *mut c_void,
) {
    unsafe {
        if __radix_tree_delete(root, (*iter).node as *mut bindings::xa_node, slot) {
            (*iter).index = (*iter).next_index;
        }
    }
}
kernel::export_c_symbol!(radix_tree_iter_delete);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_delete_item(
    root: *mut bindings::xarray,
    index: c_ulong,
    item: *mut c_void,
) -> *mut c_void {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: *mut *mut c_void = core::ptr::null_mut();
        let entry = __radix_tree_lookup_impl(root, index, &mut node, &mut slot);
        if slot.is_null() {
            return core::ptr::null_mut();
        }
        if entry.is_null()
            && (!is_idr(root)
                || node_tag_get(root, node, IDR_FREE, get_slot_offset(node, slot as *const *mut c_void) as c_uint))
        {
            return core::ptr::null_mut();
        }
        if !item.is_null() && entry != item {
            return core::ptr::null_mut();
        }
        __radix_tree_delete(root, node, slot);
        entry
    }
}
kernel::export_c_symbol!(radix_tree_delete_item);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_delete(root: *mut bindings::xarray, index: c_ulong) -> *mut c_void {
    unsafe { radix_tree_delete_item(root, index, core::ptr::null_mut()) }
}
kernel::export_c_symbol!(radix_tree_delete);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn radix_tree_tagged(root: *const bindings::xarray, tag: c_uint) -> c_int {
    unsafe { ((*root).xa_flags as u32 & (1u32 << (tag + ROOT_TAG_SHIFT))) as c_int }
}
kernel::export_c_symbol!(radix_tree_tagged);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_preload(gfp_mask: bindings::gfp_t) {
    unsafe {
        if __radix_tree_preload(gfp_mask, IDR_PRELOAD_SIZE) != 0 {
            bindings::rt_local_lock_preloads();
        }
    }
}
kernel::export_c_symbol!(idr_preload);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_get_free(
    root: *mut bindings::xarray,
    iter: *mut bindings::radix_tree_iter,
    gfp: bindings::gfp_t,
    max: c_ulong,
) -> *mut *mut c_void {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut child: *mut c_void = core::ptr::null_mut();
        let mut slot: *mut *mut c_void = core::ptr::addr_of_mut!((*root).xa_head);
        let mut maxindex: c_ulong = 0;
        let mut start: c_ulong = (*iter).next_index;
        let mut offset: c_uint = 0;

        'grow: loop {
            let mut shift = radix_tree_load_root(root, &mut child, &mut maxindex);
            if radix_tree_tagged(root, IDR_FREE) == 0 {
                start = if start > maxindex.wrapping_add(1) { start } else { maxindex.wrapping_add(1) };
            }
            if start > max {
                return (-(bindings::ENOSPC as i32) as c_long) as *mut *mut c_void;
            }
            if start > maxindex {
                let error = radix_tree_extend(root, gfp, start, shift);
                if error < 0 {
                    return (error as c_long) as *mut *mut c_void;
                }
                shift = error as c_uint;
                child = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*root).xa_head));
            }
            if start == 0 && shift == 0 {
                shift = RADIX_TREE_MAP_SHIFT;
            }
            while shift != 0 {
                shift -= RADIX_TREE_MAP_SHIFT;
                if child.is_null() {
                    let n = radix_tree_node_alloc(gfp, node, root, shift, offset, 0, 0);
                    if n.is_null() {
                        return (-(bindings::ENOMEM as i32) as c_long) as *mut *mut c_void;
                    }
                    child = n as *mut c_void;
                    all_tag_set(child as *mut bindings::xa_node, IDR_FREE);
                    rcu_assign_pointer_slot(slot, node_to_entry(child));
                    if !node.is_null() {
                        (*node).count = (*node).count.wrapping_add(1);
                    }
                } else if !rt_is_internal(child) {
                    break;
                }
                node = entry_to_node(child);
                offset = rt_descend(node, &mut child, start);
                if !tag_get_bit(node, IDR_FREE, offset) {
                    let mut off = rt_find_next_bit(node, IDR_FREE, offset as c_ulong + 1);
                    start = next_index(start, node, off);
                    if start > max || start == 0 {
                        return (-(bindings::ENOSPC as i32) as c_long) as *mut *mut c_void;
                    }
                    while off as c_ulong == RADIX_TREE_MAP_SIZE {
                        off = ((*node).offset as c_ulong) + 1;
                        node = (*node).parent;
                        if node.is_null() {
                            offset = off as c_uint;
                            continue 'grow;
                        }
                        shift = (*node).shift as c_uint;
                    }
                    offset = off as c_uint;
                    child = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*node).slots[offset as usize]));
                }
                slot = core::ptr::addr_of_mut!((*node).slots[offset as usize]);
            }

            (*iter).index = start;
            if !node.is_null() {
                let cap = start | node_maxindex(node);
                (*iter).next_index = 1 + if max < cap { max } else { cap };
            } else {
                (*iter).next_index = 1;
            }
            (*iter).node = node;
            set_iter_tags(iter, node, offset, IDR_FREE);
            return slot;
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_destroy(idr: *mut bindings::idr) {
    unsafe {
        let node = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*idr).idr_rt.xa_head));
        if !node.is_null() && rt_is_internal(node) {
            radix_tree_free_nodes(entry_to_node(node));
        }
        (*idr).idr_rt.xa_head = core::ptr::null_mut();
        root_tag_set_fn(&mut (*idr).idr_rt, IDR_FREE);
    }
}
kernel::export_c_symbol!(idr_destroy);

unsafe extern "C" fn radix_tree_node_ctor(arg: *mut c_void) {
    unsafe {
        let node = arg as *mut bindings::xa_node;
        core::ptr::write_bytes(node as *mut u8, 0, core::mem::size_of::<bindings::xa_node>());
        bindings::rt_init_list_head_private(node as *mut c_void);
    }
}

unsafe extern "C" fn radix_tree_cpu_dead(cpu: c_uint) -> c_int {
    unsafe {
        let rtp = bindings::rt_preload_per_cpu(cpu) as *mut bindings::radix_tree_preload;
        while (*rtp).nr != 0 {
            let node = (*rtp).nodes;
            (*rtp).nodes = (*node).parent;
            bindings::rt_kmem_cache_free(node as *mut c_void);
            (*rtp).nr -= 1;
        }
        0
    }
}

/// # Safety
/// Upstream contract: called once during kernel init.
#[no_mangle]
pub unsafe extern "C" fn radix_tree_init() {
    unsafe {
        bindings::rt_create_node_cachep(radix_tree_node_ctor as *mut c_void);
        let ret = bindings::rt_cpuhp_setup_state_nocalls(
            bindings::cpuhp_state_CPUHP_RADIX_DEAD as i32,
            c"lib/radix:dead".as_ptr() as *const u8,
            core::ptr::null_mut(),
            radix_tree_cpu_dead as *mut c_void,
        );
        if ret < 0 {
            bindings::rt_warn_on_once();
        }
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(radix_tree_rust)]
mod tests {
    use super::*;

    // radix-tree operations are caller-synchronized; xa_lock is never
    // touched by radix ops, so a zeroed root is the exact upstream
    // RADIX_TREE_INIT(, 0) state (xa_flags=0, xa_head=NULL).
    unsafe fn test_root() -> bindings::xarray {
        unsafe { core::mem::zeroed() }
    }

    #[test]
    fn insert_lookup_delete_exact() {
        unsafe {
            let mut root = test_root();
            let item = 0xdead000usize as *mut c_void;
            let r = radix_tree_insert(&mut root, 5, item);
            assert_eq!(r, 0);
            assert_eq!(radix_tree_lookup(&root, 5), item);
            assert!(radix_tree_lookup(&root, 6).is_null());
            let value_entry = 3usize as *mut c_void;
            assert_eq!(radix_tree_insert(&mut root, 7, value_entry), 0);
            assert_eq!(radix_tree_lookup(&root, 7), value_entry);
            assert_eq!(radix_tree_delete(&mut root, 7), value_entry);
            // duplicate insert: -EEXIST
            let r2 = radix_tree_insert(&mut root, 5, item);
            assert_eq!(r2, -(bindings::EEXIST as c_int));
            let old = radix_tree_delete(&mut root, 5);
            assert_eq!(old, item);
            assert!(radix_tree_lookup(&root, 5).is_null());
        }
    }

    #[test]
    fn multi_level_index_exact() {
        unsafe {
            let mut root = test_root();
            for i in [0usize, 1, 63, 64, 4096, 1 << 20] {
                let r = radix_tree_insert(&mut root, i as c_ulong, ((i + 1) << 3) as *mut c_void);
                assert_eq!(r, 0);
            }
            for i in [0usize, 1, 63, 64, 4096, 1 << 20] {
                assert_eq!(radix_tree_lookup(&root, i as c_ulong), ((i + 1) << 3) as *mut c_void);
            }
            for i in [0usize, 1, 63, 64, 4096, 1 << 20] {
                radix_tree_delete(&mut root, i as c_ulong);
            }
            assert!(radix_tree_lookup(&root, 64).is_null());
        }
    }

    #[test]
    fn tag_semantics_exact() {
        unsafe {
            let mut root = test_root();
            radix_tree_insert(&mut root, 3, 0x1000usize as *mut c_void);
            assert_eq!(radix_tree_tagged(&root, 1), 0);
            radix_tree_tag_set(&mut root, 3, 1);
            assert_ne!(radix_tree_tagged(&root, 1), 0);
            assert_eq!(radix_tree_tag_get(&root, 3, 1), 1);
            assert_eq!(radix_tree_tag_get(&root, 4, 1), 0);
            radix_tree_tag_clear(&mut root, 3, 1);
            assert_eq!(radix_tree_tagged(&root, 1), 0);
            radix_tree_delete(&mut root, 3);
        }
    }

    #[test]
    fn gang_lookup_order() {
        unsafe {
            let mut root = test_root();
            for i in [2usize, 5, 9] {
                radix_tree_insert(&mut root, i as c_ulong, ((i * 10) << 3) as *mut c_void);
            }
            let mut results: [*mut c_void; 4] = [core::ptr::null_mut(); 4];
            let n = radix_tree_gang_lookup(&root, results.as_mut_ptr(), 0, 4);
            assert_eq!(n, 3);
            assert_eq!(results[0], (20usize << 3) as *mut c_void);
            assert_eq!(results[1], (50usize << 3) as *mut c_void);
            assert_eq!(results[2], (90usize << 3) as *mut c_void);
        }
    }
}
