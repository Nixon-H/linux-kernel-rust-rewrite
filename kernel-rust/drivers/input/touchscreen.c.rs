// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/input/touchscreen.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::{c_char, c_int, c_uint, c_ulong};
use core::ptr;
use kernel::bindings;

#[repr(C)]
pub struct TouchscreenProperties {
    max_x: c_uint,
    max_y: c_uint,
    invert_x: bool,
    invert_y: bool,
    swap_x_y: bool,
}

#[repr(C)]
pub struct InputMtPos {
    x: i16,
    y: i16,
}

const PROP_MIN_X: &[u8] = b"touchscreen-min-x\0";
const PROP_SIZE_X: &[u8] = b"touchscreen-size-x\0";
const PROP_FUZZ_X: &[u8] = b"touchscreen-fuzz-x\0";
const PROP_MIN_Y: &[u8] = b"touchscreen-min-y\0";
const PROP_SIZE_Y: &[u8] = b"touchscreen-size-y\0";
const PROP_FUZZ_Y: &[u8] = b"touchscreen-fuzz-y\0";
const PROP_MAX_PRESSURE: &[u8] = b"touchscreen-max-pressure\0";
const PROP_FUZZ_PRESSURE: &[u8] = b"touchscreen-fuzz-pressure\0";
const PROP_INVERT_X: &[u8] = b"touchscreen-inverted-x\0";
const PROP_INVERT_Y: &[u8] = b"touchscreen-inverted-y\0";
const PROP_SWAP_X_Y: &[u8] = b"touchscreen-swapped-x-y\0";

const WARN_FMT: &[u8] =
    b"Parameters are specified but the axis %lu is not set up\n\0";

#[inline(always)]
unsafe fn prop_error_read_u32(
    dev: *const bindings::device,
    property: &[u8],
    default_value: c_uint,
    value: *mut c_uint,
) -> bool {
    let mut val: u32 = 0;
    let error = bindings::device_property_read_u32_array(
        dev,
        property.as_ptr() as *const c_char,
        &mut val,
        1,
    );
    if error != 0 {
        *value = default_value;
        return false;
    }
    *value = val;
    true
}

#[inline(always)]
unsafe fn test_bit(axis: c_uint, bitmap: *const c_ulong) -> bool {
    let word = (axis / (c_ulong::BITS as c_uint)) as usize;
    let bit = axis % (c_ulong::BITS as c_uint);
    ((*bitmap.add(word) >> bit) & 1) != 0
}

#[inline(always)]
unsafe fn abs_min(input: *mut bindings::input_dev, axis: c_uint) -> c_uint {
    (*(*input).absinfo.add(axis as usize)).minimum as c_uint
}

#[inline(always)]
unsafe fn abs_max(input: *mut bindings::input_dev, axis: c_uint) -> c_uint {
    (*(*input).absinfo.add(axis as usize)).maximum as c_uint
}

#[inline(always)]
unsafe fn abs_fuzz(input: *mut bindings::input_dev, axis: c_uint) -> c_uint {
    (*(*input).absinfo.add(axis as usize)).fuzz as c_uint
}

unsafe fn touchscreen_set_params(
    dev: *mut bindings::input_dev,
    axis: c_ulong,
    min: c_int,
    max: c_int,
    fuzz: c_int,
) {
    if !test_bit(axis as c_uint, (*dev).absbit.as_ptr()) {
        bindings::_dev_warn(
            &(*dev).dev,
            WARN_FMT.as_ptr() as *const c_char,
            axis as c_ulong,
        );
        return;
    }

    let absinfo = (*dev).absinfo.add(axis as usize);
    (*absinfo).minimum = min;
    (*absinfo).maximum = max;
    (*absinfo).fuzz = fuzz;
}

#[no_mangle]
pub unsafe extern "C" fn touchscreen_parse_properties(
    input: *mut bindings::input_dev,
    multitouch: bool,
    prop: *mut TouchscreenProperties,
) {
    let dev = (*input).dev.parent;
    bindings::input_alloc_absinfo(input);
    if (*input).absinfo.is_null() {
        return;
    }

    let axis_x: c_uint = if multitouch {
        bindings::ABS_MT_POSITION_X
    } else {
        bindings::ABS_X
    };
    let axis_y: c_uint = if multitouch {
        bindings::ABS_MT_POSITION_Y
    } else {
        bindings::ABS_Y
    };

    let mut minimum: c_uint = 0;
    let mut maximum: c_uint = 0;
    let mut fuzz: c_uint = 0;

    let mut data_present = prop_error_read_u32(
        dev,
        PROP_MIN_X,
        abs_min(input, axis_x),
        &mut minimum,
    );
    data_present |= prop_error_read_u32(
        dev,
        PROP_SIZE_X,
        abs_max(input, axis_x).wrapping_add(1),
        &mut maximum,
    );
    data_present |= prop_error_read_u32(
        dev,
        PROP_FUZZ_X,
        abs_fuzz(input, axis_x),
        &mut fuzz,
    );
    if data_present {
        touchscreen_set_params(
            input,
            axis_x as c_ulong,
            minimum as c_int,
            maximum.wrapping_sub(1) as c_int,
            fuzz as c_int,
        );
    }

    data_present = prop_error_read_u32(
        dev,
        PROP_MIN_Y,
        abs_min(input, axis_y),
        &mut minimum,
    );
    data_present |= prop_error_read_u32(
        dev,
        PROP_SIZE_Y,
        abs_max(input, axis_y).wrapping_add(1),
        &mut maximum,
    );
    data_present |= prop_error_read_u32(
        dev,
        PROP_FUZZ_Y,
        abs_fuzz(input, axis_y),
        &mut fuzz,
    );
    if data_present {
        touchscreen_set_params(
            input,
            axis_y as c_ulong,
            minimum as c_int,
            maximum.wrapping_sub(1) as c_int,
            fuzz as c_int,
        );
    }

    let axis = if multitouch {
        bindings::ABS_MT_PRESSURE
    } else {
        bindings::ABS_PRESSURE
    };
    data_present = prop_error_read_u32(
        dev,
        PROP_MAX_PRESSURE,
        abs_max(input, axis),
        &mut maximum,
    );
    data_present |= prop_error_read_u32(
        dev,
        PROP_FUZZ_PRESSURE,
        abs_fuzz(input, axis),
        &mut fuzz,
    );
    if data_present {
        touchscreen_set_params(
            input,
            axis as c_ulong,
            0,
            maximum as c_int,
            fuzz as c_int,
        );
    }

    if prop.is_null() {
        return;
    }

    (*prop).max_x = abs_max(input, axis_x);
    (*prop).max_y = abs_max(input, axis_y);

    (*prop).invert_x =
        bindings::device_property_read_bool(dev, PROP_INVERT_X.as_ptr() as *const c_char);
    if (*prop).invert_x {
        let absinfo = (*input).absinfo.add(axis_x as usize);
        (*absinfo).maximum = (*absinfo).maximum.wrapping_sub((*absinfo).minimum);
        (*absinfo).minimum = 0;
    }

    (*prop).invert_y =
        bindings::device_property_read_bool(dev, PROP_INVERT_Y.as_ptr() as *const c_char);
    if (*prop).invert_y {
        let absinfo = (*input).absinfo.add(axis_y as usize);
        (*absinfo).maximum = (*absinfo).maximum.wrapping_sub((*absinfo).minimum);
        (*absinfo).minimum = 0;
    }

    (*prop).swap_x_y =
        bindings::device_property_read_bool(dev, PROP_SWAP_X_Y.as_ptr() as *const c_char);
    if (*prop).swap_x_y {
        let ax = (*input).absinfo.add(axis_x as usize);
        let ay = (*input).absinfo.add(axis_y as usize);
        ptr::swap(ax, ay);
    }
}

unsafe fn touchscreen_apply_prop_to_x_y(
    prop: *const TouchscreenProperties,
    x: *mut c_uint,
    y: *mut c_uint,
) {
    if (*prop).invert_x {
        *x = (*prop).max_x.wrapping_sub(*x);
    }
    if (*prop).invert_y {
        *y = (*prop).max_y.wrapping_sub(*y);
    }
    if (*prop).swap_x_y {
        ptr::swap(x, y);
    }
}

#[no_mangle]
pub unsafe extern "C" fn touchscreen_set_mt_pos(
    pos: *mut InputMtPos,
    prop: *const TouchscreenProperties,
    x: c_uint,
    y: c_uint,
) {
    let mut x = x;
    let mut y = y;
    touchscreen_apply_prop_to_x_y(prop, &mut x, &mut y);
    (*pos).x = x as i16;
    (*pos).y = y as i16;
}

#[no_mangle]
pub unsafe extern "C" fn touchscreen_report_pos(
    input: *mut bindings::input_dev,
    prop: *const TouchscreenProperties,
    x: c_uint,
    y: c_uint,
    multitouch: bool,
) {
    let mut x = x;
    let mut y = y;
    touchscreen_apply_prop_to_x_y(prop, &mut x, &mut y);
    bindings::input_event(
        input,
        bindings::EV_ABS,
        if multitouch {
            bindings::ABS_MT_POSITION_X
        } else {
            bindings::ABS_X
        },
        x as c_int,
    );
    bindings::input_event(
        input,
        bindings::EV_ABS,
        if multitouch {
            bindings::ABS_MT_POSITION_Y
        } else {
            bindings::ABS_Y
        },
        y as c_int,
    );
}

kernel::export_c_symbol_gpl!(touchscreen_parse_properties);
kernel::export_c_symbol_gpl!(touchscreen_set_mt_pos);
kernel::export_c_symbol_gpl!(touchscreen_report_pos);
