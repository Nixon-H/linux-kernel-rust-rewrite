// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/win_minmax.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MinMaxSample {
    t: u32,
    v: u32,
}

#[repr(C)]
pub struct MinMax {
    s: [MinMaxSample; 3],
}

unsafe fn minmax_reset(m: *mut MinMax, t: u32, meas: u32) -> u32 {
    let val = MinMaxSample { t, v: meas };
    (*m).s[2] = val;
    (*m).s[1] = val;
    (*m).s[0] = val;
    (*m).s[0].v
}

unsafe fn minmax_subwin_update(m: *mut MinMax, win: u32, val: MinMaxSample) -> u32 {
    let dt = val.t.wrapping_sub((*m).s[0].t);
    if dt > win {
        (*m).s[0] = (*m).s[1];
        (*m).s[1] = (*m).s[2];
        (*m).s[2] = val;
        if val.t.wrapping_sub((*m).s[0].t) > win {
            (*m).s[0] = (*m).s[1];
            (*m).s[1] = (*m).s[2];
            (*m).s[2] = val;
        }
    } else if (*m).s[1].t == (*m).s[0].t && dt > (win >> 2) {
        (*m).s[1] = val;
        (*m).s[2] = val;
    } else if (*m).s[2].t == (*m).s[1].t && dt > (win >> 1) {
        (*m).s[2] = val;
    }
    (*m).s[0].v
}

#[no_mangle]
pub unsafe extern "C" fn minmax_running_max(m: *mut MinMax, win: u32, t: u32, meas: u32) -> u32 {
    let val = MinMaxSample { t, v: meas };
    if val.v >= (*m).s[0].v || val.t.wrapping_sub((*m).s[2].t) > win {
        return minmax_reset(m, t, meas);
    }
    if val.v >= (*m).s[1].v {
        (*m).s[1] = val;
        (*m).s[2] = val;
    } else if val.v >= (*m).s[2].v {
        (*m).s[2] = val;
    }
    minmax_subwin_update(m, win, val)
}

#[no_mangle]
pub unsafe extern "C" fn minmax_running_min(m: *mut MinMax, win: u32, t: u32, meas: u32) -> u32 {
    let val = MinMaxSample { t, v: meas };
    if val.v <= (*m).s[0].v || val.t.wrapping_sub((*m).s[2].t) > win {
        return minmax_reset(m, t, meas);
    }
    if val.v <= (*m).s[1].v {
        (*m).s[1] = val;
        (*m).s[2] = val;
    } else if val.v <= (*m).s[2].v {
        (*m).s[2] = val;
    }
    minmax_subwin_update(m, win, val)
}

kernel::export_c_symbol_gpl!(minmax_running_max);
kernel::export_c_symbol_gpl!(minmax_running_min);
