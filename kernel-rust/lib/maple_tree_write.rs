// SPDX-License-Identifier: GPL-2.0+
// Genuine source-level Rust port component for Linux 7.3.7 lib/maple_tree.c.
// Machine-checkable C control flow and arithmetic are retained exactly; the
// execution environment is handwritten Rust in maple_tree_encoding.rs.

use crate::maple_tree_encoding::*;
use crate::maple_tree_core::*;

#[inline]
#[export_name = "wr_mas_setup"]
pub(crate) unsafe extern "C" fn wr_mas_setup(mut wr_mas: *mut ma_wr_state, mut mas: *mut ma_state) {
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
pub(crate) unsafe extern "C" fn wr_mas_ascend(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn ma_leaf_max_gap(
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
pub(crate) unsafe extern "C" fn mas_leaf_max_gap(mut mas: *mut ma_state) -> core::ffi::c_ulong {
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
pub(crate) unsafe extern "C" fn ma_max_gap(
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
pub(crate) unsafe extern "C" fn mas_max_gap(mut mas: *mut ma_state) -> core::ffi::c_ulong {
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
pub(crate) unsafe extern "C" fn mas_parent_gap(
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
pub(crate) unsafe extern "C" fn mas_update_gap_known(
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
pub(crate) unsafe extern "C" fn mas_update_gap(mut mas: *mut ma_state) {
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
pub(crate) unsafe extern "C" fn mas_adopt_children(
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
pub(crate) unsafe extern "C" fn mas_put_in_tree(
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
pub(crate) unsafe extern "C" fn mas_replace_node(
    mut mas: *mut ma_state,
    mut old_enode: *mut maple_enode,
    mut new_height: core::ffi::c_uchar,
) {
    mas_put_in_tree(mas, old_enode, new_height as core::ffi::c_char);
    mas_free(mas, old_enode);
}
#[inline]
#[export_name = "mas_find_child"]
pub(crate) unsafe extern "C" fn mas_find_child(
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
            mtc2r_copy_ma_state(child, mas);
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
pub(crate) unsafe extern "C" fn mas_leaf_set_meta(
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
pub(crate) unsafe extern "C" fn mas_wr_node_walk(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn rebalance_sib(mut parent: *mut ma_state, mut sib: *mut ma_state) {
    mtc2r_copy_ma_state(sib, parent);
    if ((*sib).offset as core::ffi::c_int) < (*sib).end as core::ffi::c_int {
        (*sib).offset = ((*sib).offset).wrapping_add(1);
    } else {
        (*sib).offset = ((*sib).offset).wrapping_sub(1);
    }
    mas_descend(sib);
    (*sib).end = mas_data_end(sib);
}
#[inline]
pub(crate) unsafe extern "C" fn spanning_sib(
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
pub(crate) unsafe extern "C" fn mas_topiary_node(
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
pub(crate) unsafe extern "C" fn mas_topiary_replace(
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
pub(crate) unsafe extern "C" fn node_copy(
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
pub(crate) unsafe extern "C" fn node_finalise(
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
pub(crate) unsafe extern "C" fn mtree_range_walk(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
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
pub(crate) unsafe extern "C" fn mas_wmb_replace(mut mas: *mut ma_state, mut cp: *mut maple_copy) {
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
pub(crate) unsafe extern "C" fn cp_leaf_init(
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
pub(crate) unsafe extern "C" fn cp_data_calc(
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
pub(crate) unsafe extern "C" fn data_fits(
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
pub(crate) unsafe extern "C" fn push_data_sib(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut sib: *mut ma_state,
    mut parent: *mut ma_state,
) {
    if !mte_is_root((*mas).node) {
        mtc2r_copy_ma_state(sib, parent);
        if (*sib).offset != 0 {
            (*sib).offset = ((*sib).offset).wrapping_sub(1);
            mas_descend(sib);
            (*sib).end = mas_data_end(sib);
            if data_fits(sib, mas, cp) {
                return;
            }
            mtc2r_copy_ma_state(sib, parent);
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
pub(crate) unsafe extern "C" fn rebalance_data(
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
pub(crate) unsafe extern "C" fn spanning_data(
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
pub(crate) unsafe extern "C" fn dst_setup(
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
pub(crate) unsafe extern "C" fn append_mas_cp(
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
pub(crate) unsafe extern "C" fn append_wr_mas_cp(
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
pub(crate) unsafe extern "C" fn init_cp_src(mut cp: *mut maple_copy) {
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).node = cp as *mut maple_node;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).mt = maple_copy;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).max = (*cp).c2rust_unnamed.c2rust_unnamed.max;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).start = 0 as core::ffi::c_uchar;
    (*cp).src.get_unchecked_mut((*cp).s_count as usize).end = (*cp).end;
    (*cp).s_count = ((*cp).s_count).wrapping_add(1);
}
#[inline]
#[export_name = "multi_src_setup"]
pub(crate) unsafe extern "C" fn multi_src_setup(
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
pub(crate) unsafe extern "C" fn cp_data_write(mut cp: *mut maple_copy, mut mas: *mut ma_state) {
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
pub(crate) unsafe extern "C" fn cp_dst_to_slots(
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
pub(crate) unsafe extern "C" fn cp_is_new_root(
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
pub(crate) unsafe extern "C" fn cp_converged(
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
pub(crate) unsafe extern "C" fn spanning_ascend(
    mut cp: *mut maple_copy,
    mut mas: *mut ma_state,
    mut l_wr_mas: *mut ma_wr_state,
    mut r_wr_mas: *mut ma_wr_state,
    mut sib: *mut ma_state,
) -> bool {
    if (*sib).end != 0 {
        if (*sib).max < (*(*l_wr_mas).mas).min {
            mtc2r_copy_ma_state((*l_wr_mas).mas, sib);
        } else {
            mtc2r_copy_ma_state((*r_wr_mas).mas, sib);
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
pub(crate) unsafe extern "C" fn copy_tree_location(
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
pub(crate) unsafe extern "C" fn rebalance_ascend(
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
pub(crate) unsafe extern "C" fn mas_root_expand(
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
pub(crate) unsafe extern "C" fn mas_store_root(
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
pub(crate) unsafe extern "C" fn mas_is_span_wr(mut wr_mas: *mut ma_wr_state) -> bool {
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
pub(crate) unsafe extern "C" fn mas_wr_walk_descend(mut wr_mas: *mut ma_wr_state) {
    (*wr_mas).type_0 = mte_node_type((*(*wr_mas).mas).node);
    mas_wr_node_walk(wr_mas);
    (*wr_mas).slots = ma_slots((*wr_mas).node, (*wr_mas).type_0);
}
#[inline]
pub(crate) unsafe extern "C" fn mas_wr_walk_traverse(mut wr_mas: *mut ma_wr_state) {
    (*(*wr_mas).mas).max = (*wr_mas).r_max;
    (*(*wr_mas).mas).min = (*wr_mas).r_min;
    (*(*wr_mas).mas).node = (*wr_mas).content as *mut maple_enode;
    (*(*wr_mas).mas).offset = 0 as core::ffi::c_uchar;
    (*(*wr_mas).mas).depth = ((*(*wr_mas).mas).depth).wrapping_add(1);
}
pub(crate) unsafe extern "C" fn mas_wr_walk(mut wr_mas: *mut ma_wr_state) -> bool {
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
pub(crate) unsafe extern "C" fn mas_wr_walk_index(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn mas_extend_spanning_null(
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
pub(crate) unsafe extern "C" fn mas_state_walk(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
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
pub(crate) unsafe extern "C" fn mtree_lookup_walk(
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
pub(crate) unsafe extern "C" fn mas_new_root(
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
pub(crate) unsafe extern "C" fn mas_wr_spanning_store(mut wr_mas: *mut ma_wr_state) {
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
    mtc2r_copy_ma_state(&mut r_mas, mas);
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
pub(crate) unsafe extern "C" fn mas_wr_node_store(mut wr_mas: *mut ma_wr_state) {
    let mut dst_offset: core::ffi::c_uchar = 0;
    let mut offset_end: core::ffi::c_uchar = 0;
    let mut copy_size: core::ffi::c_uchar = 0;
    let mut node_pivots: core::ffi::c_uchar = 0;
    let mut node_slots: core::ffi::c_uchar = 0;
    let mut reuse: core::mem::MaybeUninit<maple_node> = core::mem::MaybeUninit::uninit();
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
        newnode = reuse.as_mut_ptr();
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
pub(crate) unsafe extern "C" fn mas_wr_slot_store(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn mas_wr_extend_null(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn mas_wr_end_piv(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn mas_wr_new_end(mut wr_mas: *mut ma_wr_state) -> core::ffi::c_uchar {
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
pub(crate) unsafe extern "C" fn mas_wr_append(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn split_ascend(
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
pub(crate) unsafe extern "C" fn split_data(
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
pub(crate) unsafe extern "C" fn mas_wr_split(mut wr_mas: *mut ma_wr_state) {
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
    mtc2r_copy_ma_state(&mut parent, mas);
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
pub(crate) unsafe extern "C" fn mas_wr_rebalance(mut wr_mas: *mut ma_wr_state) {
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
    mtc2r_copy_ma_state(&mut parent, mas);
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
pub(crate) unsafe extern "C" fn mas_wr_store_entry(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn mas_wr_prealloc_setup(mut wr_mas: *mut ma_wr_state) {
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
pub(crate) unsafe extern "C" fn mas_prealloc_calc(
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
pub(crate) unsafe extern "C" fn mas_wr_store_type(mut wr_mas: *mut ma_wr_state) -> store_type {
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
pub(crate) unsafe extern "C" fn mas_wr_preallocate(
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
pub(crate) unsafe extern "C" fn mas_insert(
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
