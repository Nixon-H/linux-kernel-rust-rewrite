// SPDX-License-Identifier: GPL-2.0+
// Genuine source-level Rust port component for Linux 7.3.7 lib/maple_tree.c.
// Machine-checkable C control flow and arithmetic are retained exactly; the
// execution environment is handwritten Rust in maple_tree_encoding.rs.

use crate::maple_tree_encoding::*;
use crate::maple_tree_core::*;
use crate::maple_tree_write::*;

#[inline(always)]
pub(crate) unsafe extern "C" fn mas_rewalk(mut mas: *mut ma_state, mut index: core::ffi::c_ulong) {
    loop {
        mas_set(mas, index);
        mas_state_walk(mas);
        if !mas_is_start(mas) {
            break;
        }
    };
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_rewalk_if_dead(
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
pub(crate) unsafe extern "C" fn mas_prev_node(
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
pub(crate) unsafe extern "C" fn mas_prev_slot(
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
pub(crate) unsafe extern "C" fn mas_next_node(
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
pub(crate) unsafe extern "C" fn mas_next_slot(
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
pub(crate) unsafe extern "C" fn mas_rev_awalk(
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
pub(crate) unsafe extern "C" fn mas_anode_descend(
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
pub(crate) unsafe extern "C" fn mas_walk(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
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
pub(crate) unsafe extern "C" fn mas_rewind_node(mut mas: *mut ma_state) -> bool {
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
pub(crate) unsafe extern "C" fn mas_skip_node(mut mas: *mut ma_state) -> bool {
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
pub(crate) unsafe extern "C" fn mas_awalk(mut mas: *mut ma_state, mut size: core::ffi::c_ulong) {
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
pub(crate) unsafe extern "C" fn mas_sparse_area(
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
pub(crate) unsafe extern "C" fn mas_empty_area(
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
pub(crate) unsafe extern "C" fn mas_empty_area_rev(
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
