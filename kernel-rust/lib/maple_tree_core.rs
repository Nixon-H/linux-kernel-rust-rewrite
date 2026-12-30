// SPDX-License-Identifier: GPL-2.0+
// Genuine source-level Rust port component for Linux 7.3.7 lib/maple_tree.c.
// Machine-checkable C control flow and arithmetic are retained exactly; the
// execution environment is handwritten Rust in maple_tree_encoding.rs.

use crate::maple_tree_encoding::*;

#[inline]
pub(crate) unsafe extern "C" fn mas_set_parent_slots(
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
pub(crate) unsafe extern "C" fn mat_add(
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
pub(crate) unsafe extern "C" fn mas_mat_destroy(mut mas: *mut ma_state, mut mat: *mut ma_topiary) {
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
pub(crate) unsafe extern "C" fn mas_descend(mut mas: *mut ma_state) {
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
pub(crate) unsafe extern "C" fn mas_ascend(mut mas: *mut ma_state) -> core::ffi::c_int {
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
pub(crate) unsafe extern "C" fn mas_pop_node(mut mas: *mut ma_state) -> *mut maple_node {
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
pub(crate) unsafe extern "C" fn mas_alloc_nodes(mut mas: *mut ma_state, mut gfp: gfp_t) {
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
pub(crate) unsafe extern "C" fn mas_empty_nodes(mut mas: *mut ma_state) {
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
pub(crate) unsafe extern "C" fn mas_free(mut mas: *mut ma_state, mut used: *mut maple_enode) {
    ma_free_rcu(mte_to_node(used));
}
pub(crate) unsafe extern "C" fn mas_lock_check(mut mas: *mut ma_state) {}
pub(crate) unsafe extern "C" fn mas_init_lock_check(mut mas: *mut ma_state) {}
pub(crate) unsafe extern "C" fn mas_may_init_lock_check(mut mas: *mut ma_state) {}
#[inline]
#[export_name = "mas_start"]
pub(crate) unsafe extern "C" fn mas_start(mut mas: *mut ma_state) -> *mut maple_enode {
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
pub(crate) unsafe extern "C" fn ma_data_end(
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
pub(crate) unsafe extern "C" fn mas_data_end(mut mas: *mut ma_state) -> core::ffi::c_uchar {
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
pub(crate) unsafe extern "C" fn mte_dead_leaves(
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
pub(crate) unsafe extern "C" fn mte_dead_walk(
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
pub(crate) unsafe extern "C" fn mt_free_walk(mut head: *mut rcu_head) {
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
pub(crate) unsafe extern "C" fn mte_destroy_descend(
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
pub(crate) unsafe extern "C" fn mt_destroy_walk(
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
pub(crate) unsafe extern "C" fn mte_destroy_walk(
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
