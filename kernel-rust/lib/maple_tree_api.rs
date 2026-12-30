// SPDX-License-Identifier: GPL-2.0+
// Genuine source-level Rust port component for Linux 7.3.7 lib/maple_tree.c.
// Machine-checkable C control flow and arithmetic are retained exactly; the
// execution environment is handwritten Rust in maple_tree_encoding.rs.

use crate::maple_tree_encoding::*;
use crate::maple_tree_core::*;
use crate::maple_tree_write::*;
use crate::maple_tree_walk::*;

#[no_mangle]
pub(crate) unsafe extern "C" fn mas_alloc_cyclic(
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
#[no_mangle]
pub(crate) unsafe extern "C" fn mas_store(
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
pub(crate) unsafe extern "C" fn mas_store_gfp(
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
pub(crate) unsafe extern "C" fn mas_store_prealloc(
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
pub(crate) unsafe extern "C" fn mas_preallocate(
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
pub(crate) unsafe extern "C" fn mas_destroy(mut mas: *mut ma_state) {
    (*mas).mas_flags = ((*mas).mas_flags as core::ffi::c_int & !MA_STATE_PREALLOC)
        as core::ffi::c_uchar;
    mas_empty_nodes(mas);
}
#[export_name = "mas_may_activate"]
pub(crate) unsafe extern "C" fn mas_may_activate(mut mas: *mut ma_state) {
    if ((*mas).node).is_null() {
        (*mas).status = ma_start;
    } else if (*mas).index > (*mas).max || (*mas).index < (*mas).min {
        (*mas).status = ma_start;
    } else {
        (*mas).status = ma_active;
        mas_lock_check(mas);
    };
}
pub(crate) unsafe extern "C" fn mas_next_setup(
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
pub(crate) unsafe extern "C" fn mas_next(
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
pub(crate) unsafe extern "C" fn mas_next_range(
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
pub(crate) unsafe extern "C" fn mt_next(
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
pub(crate) unsafe extern "C" fn mas_prev_setup(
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
pub(crate) unsafe extern "C" fn mas_prev(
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
pub(crate) unsafe extern "C" fn mas_prev_range(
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
pub(crate) unsafe extern "C" fn mt_prev(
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
pub(crate) unsafe extern "C" fn mas_pause(mut mas: *mut ma_state) {
    mas_lock_check(mas);
    (*mas).status = ma_pause;
    (*mas).node = 0 as *mut maple_enode;
}
#[inline(always)]
pub(crate) unsafe extern "C" fn mas_find_setup(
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
pub(crate) unsafe extern "C" fn mas_find(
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
pub(crate) unsafe extern "C" fn mas_find_range(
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
pub(crate) unsafe extern "C" fn mas_find_rev_setup(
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
pub(crate) unsafe extern "C" fn mas_find_rev(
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
pub(crate) unsafe extern "C" fn mas_find_range_rev(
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
pub(crate) unsafe extern "C" fn mas_erase(mut mas: *mut ma_state) -> *mut core::ffi::c_void {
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
pub(crate) unsafe extern "C" fn mas_nomem(mut mas: *mut ma_state, mut gfp: gfp_t) -> bool {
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
pub(crate) unsafe extern "C" fn mas_nomem_nofail(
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
#[link_section = ".init.text"]
pub(crate) unsafe extern "C" fn maple_tree_init() {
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
pub(crate) unsafe extern "C" fn mtree_load(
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
pub(crate) unsafe extern "C" fn mtree_store_range(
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
pub(crate) unsafe extern "C" fn mtree_store(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    return mtree_store_range(mt, index, index, entry, gfp);
}
#[no_mangle]
pub(crate) unsafe extern "C" fn mtree_insert_range(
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
pub(crate) unsafe extern "C" fn mtree_insert(
    mut mt: *mut maple_tree,
    mut index: core::ffi::c_ulong,
    mut entry: *mut core::ffi::c_void,
    mut gfp: gfp_t,
) -> core::ffi::c_int {
    return mtree_insert_range(mt, index, index, entry, gfp);
}
#[no_mangle]
pub(crate) unsafe extern "C" fn mtree_alloc_range(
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
pub(crate) unsafe extern "C" fn mtree_alloc_cyclic(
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
pub(crate) unsafe extern "C" fn mtree_alloc_rrange(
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
pub(crate) unsafe extern "C" fn mtree_erase(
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
pub(crate) unsafe extern "C" fn mas_dup_free(mut mas: *mut ma_state) {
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
pub(crate) unsafe extern "C" fn mas_copy_node(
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
pub(crate) unsafe extern "C" fn mas_dup_alloc(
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
pub(crate) unsafe extern "C" fn mas_dup_build(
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
pub(crate) unsafe extern "C" fn __mt_dup(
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
pub(crate) unsafe extern "C" fn mtree_dup(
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
pub(crate) unsafe extern "C" fn __mt_destroy(mut mt: *mut maple_tree) {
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
pub(crate) unsafe extern "C" fn mtree_destroy(mut mt: *mut maple_tree) {
    _raw_spin_lock(&mut (*mt).c2rust_unnamed.ma_lock);
    __mt_destroy(mt);
    _raw_spin_unlock(&mut (*mt).c2rust_unnamed.ma_lock);
}
#[no_mangle]
pub(crate) unsafe extern "C" fn mt_find(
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
pub(crate) unsafe extern "C" fn mt_find_after(
    mut mt: *mut maple_tree,
    mut index: *mut core::ffi::c_ulong,
    mut max: core::ffi::c_ulong,
) -> *mut core::ffi::c_void {
    if *index == 0 {
        return NULL;
    }
    return mt_find(mt, index, max);
}
pub(crate) const __LONG_MAX__: core::ffi::c_long = 9223372036854775807 as core::ffi::c_long;
