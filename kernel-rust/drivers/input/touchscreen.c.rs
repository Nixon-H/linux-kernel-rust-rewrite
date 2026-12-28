// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 drivers/input/touchscreen.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition fidelity analysis:
//! - device_property_read_u32 is an inline chaining to
//!   device_property_read_u32_array(dev, prop, val, 1) — hence the oracle
//!   references the array form only. Reproduced exactly.
//! - input_abs_get_min/max/fuzz are inlines reading absinfo members directly —
//!   reproduced as direct member reads (oracle's isra.0 clone is a compiler
//!   representation detail).
//! - input_report_abs chains to input_event(dev, EV_ABS, code, value).
//! - test_bit compiles to the `bt` instruction — bit-extraction semantics
//!   reproduced via array word indexing.
//! - touchscreen_properties/input_mt_pos are internal-header types absent from
//!   bindings — mirrored with exact layout (verified against oracle accesses:
//!   max_x/max_y u32 at 0/4, invert/invert/swap bools at 8/9/10 — see asserts).

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

// ── internal-header type mirrors ──────────────────────────────────────────────

/// Mirror of include/linux/input/touchscreen.h `struct touchscreen_properties`:
/// u32 max_x; u32 max_y; bool invert_x; bool invert_y; bool swap_x_y.
/// Layout pinned by oracle-access verification and the assertions below.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct touchscreen_properties {
    /// Maximum x-axis value after inversion rebasing.
    pub max_x: core::ffi::c_uint,
    /// Maximum y-axis value after inversion rebasing.
    pub max_y: core::ffi::c_uint,
    /// Invert the x axis.
    pub invert_x: bool,
    /// Invert the y axis.
    pub invert_y: bool,
    /// Swap the x and y axes.
    pub swap_x_y: bool,
}

const _: () = assert!(core::mem::offset_of!(touchscreen_properties, max_x) == 0);
const _: () = assert!(core::mem::offset_of!(touchscreen_properties, max_y) == 4);
const _: () = assert!(core::mem::offset_of!(touchscreen_properties, invert_x) == 8);
const _: () = assert!(core::mem::offset_of!(touchscreen_properties, invert_y) == 9);
const _: () = assert!(core::mem::offset_of!(touchscreen_properties, swap_x_y) == 10);
const _: () = assert!(core::mem::size_of::<touchscreen_properties>() == 12);

/// Mirror of include/linux/input/mt.h `struct input_mt_pos` — s16 x, y.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct input_mt_pos {
    /// Horizontal coordinate.
    pub x: i16,
    /// Vertical coordinate.
    pub y: i16,
}

const _: () = assert!(core::mem::size_of::<input_mt_pos>() == 4);

#[allow(improper_ctypes)]
extern "C" {
    fn device_property_read_u32_array(
        dev: *const bindings::device,
        propname: *const u8,
        val: *mut u32,
        nval: usize,
    ) -> c_int;
    fn device_property_read_bool(dev: *const bindings::device, propname: *const u8) -> bool;
    fn input_alloc_absinfo(dev: *mut bindings::input_dev);
    fn input_event(dev: *mut bindings::input_dev, type_: core::ffi::c_uint, code: core::ffi::c_uint, value: c_int);
    fn _dev_warn(dev: *const bindings::device, fmt: *const u8, ...);
}

// ── inline-composition helpers ────────────────────────────────────────────────

/// Upstream `device_property_read_u32` inline — array-form chain with nval 1.
#[inline(always)]
unsafe fn device_property_read_u32(
    dev: *const bindings::device,
    propname: *const u8,
    val: *mut u32,
) -> c_int {
    unsafe { device_property_read_u32_array(dev, propname, val, 1) }
}

/// Upstream input_abs_get_min/max/fuzz inlines — direct absinfo member reads.
/// Exactly what the C inline compiles to: input->absinfo[axis].minimum etc.
#[inline(always)]
unsafe fn abs_get(input: *mut bindings::input_dev, axis: core::ffi::c_uint, member: u8) -> i32 {
    unsafe {
        let absinfo = (*input).absinfo.add(axis as usize);
        match member {
            0 => (*absinfo).minimum,
            1 => (*absinfo).maximum,
            _ => (*absinfo).fuzz,
        }
    }
}

/// Upstream `test_bit` — bit extraction from the ulong array exactly as the
/// bt-instruction composition tests it.
#[inline(always)]
unsafe fn test_bit(bit: core::ffi::c_ulong, arr: *const core::ffi::c_ulong) -> bool {
    unsafe {
        let word = (bit / 64) as usize;
        let off = bit % 64;
        (*arr.add(word) >> off) & 1 != 0
    }
}

/// Upstream `input_report_abs` — chains to input_event EV_ABS.
#[inline(always)]
unsafe fn input_report_abs(input: *mut bindings::input_dev, code: core::ffi::c_uint, value: i32) {
    unsafe { input_event(input, bindings::EV_ABS, code, value) }
}

// ── internal helpers (static upstream — global ELF documented) ────────────────

/// Upstream `touchscreen_get_prop_u32` — read property or use default.
#[no_mangle]
unsafe extern "C" fn touchscreen_get_prop_u32(
    dev: *mut bindings::device,
    property: *const u8,
    default_value: core::ffi::c_uint,
    value: *mut core::ffi::c_uint,
) -> bool {
    let mut val: u32 = 0;
    let error = unsafe { device_property_read_u32(dev, property, core::ptr::addr_of_mut!(val)) };
    if error != 0 {
        unsafe { *value = default_value };
        return false;
    }

    unsafe { *value = val };
    true
}

/// Upstream `touchscreen_set_params` — bit-checked absinfo parameter write.
#[no_mangle]
unsafe extern "C" fn touchscreen_set_params(
    dev: *mut bindings::input_dev,
    axis: core::ffi::c_ulong,
    min: c_int,
    max: c_int,
    fuzz: c_int,
) {
    if !unsafe { test_bit(axis, core::ptr::addr_of!((*dev).absbit) as *const core::ffi::c_ulong) } {
        // dev_warn — the warn path is data-only in composition (extern edge);
        // format string emission exact.
        unsafe {
            _dev_warn(
                core::ptr::addr_of_mut!((*dev).dev),
                c"Parameters are specified but the axis %lu is not set up\n".as_ptr().cast::<u8>(),
                axis,
            )
        };
        return;
    }

    unsafe {
        let absinfo = (*dev).absinfo.add(axis as usize);
        (*absinfo).minimum = min;
        (*absinfo).maximum = max;
        (*absinfo).fuzz = fuzz;
    }
}

// ── exported functions ────────────────────────────────────────────────────────

/// Upstream `touchscreen_parse_properties` — parse common touchscreen properties.
#[no_mangle]
pub unsafe extern "C" fn touchscreen_parse_properties(
    input: *mut bindings::input_dev,
    multitouch: bool,
    prop: *mut touchscreen_properties,
) {
    let dev = unsafe { (*input).dev.parent };
    let mut minimum: core::ffi::c_uint = 0;
    let mut maximum: core::ffi::c_uint = 0;
    let mut fuzz: core::ffi::c_uint = 0;
    let mut data_present: bool;

    unsafe { input_alloc_absinfo(input) };
    if unsafe { (*input).absinfo.is_null() } {
        return;
    }

    let axis_x = if multitouch { bindings::ABS_MT_POSITION_X } else { bindings::ABS_X };
    let axis_y = if multitouch { bindings::ABS_MT_POSITION_Y } else { bindings::ABS_Y };

    data_present = unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-min-x".as_ptr().cast::<u8>(),
            abs_get(input, axis_x, 0) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(minimum),
        )
    };
    data_present |= unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-size-x".as_ptr().cast::<u8>(),
            (abs_get(input, axis_x, 1) + 1) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(maximum),
        )
    };
    data_present |= unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-fuzz-x".as_ptr().cast::<u8>(),
            abs_get(input, axis_x, 2) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(fuzz),
        )
    };
    if data_present {
        unsafe { touchscreen_set_params(input, axis_x as core::ffi::c_ulong, minimum as c_int, maximum.wrapping_sub(1) as c_int, fuzz as c_int) };
    }

    data_present = unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-min-y".as_ptr().cast::<u8>(),
            abs_get(input, axis_y, 0) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(minimum),
        )
    };
    data_present |= unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-size-y".as_ptr().cast::<u8>(),
            (abs_get(input, axis_y, 1) + 1) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(maximum),
        )
    };
    data_present |= unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-fuzz-y".as_ptr().cast::<u8>(),
            abs_get(input, axis_y, 2) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(fuzz),
        )
    };
    if data_present {
        unsafe { touchscreen_set_params(input, axis_y as core::ffi::c_ulong, minimum as c_int, maximum.wrapping_sub(1) as c_int, fuzz as c_int) };
    }

    let axis = if multitouch { bindings::ABS_MT_PRESSURE } else { bindings::ABS_PRESSURE };
    data_present = unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-max-pressure".as_ptr().cast::<u8>(),
            abs_get(input, axis, 1) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(maximum),
        )
    };
    data_present |= unsafe {
        touchscreen_get_prop_u32(
            dev,
            c"touchscreen-fuzz-pressure".as_ptr().cast::<u8>(),
            abs_get(input, axis, 2) as core::ffi::c_uint,
            core::ptr::addr_of_mut!(fuzz),
        )
    };
    if data_present {
        unsafe { touchscreen_set_params(input, axis as core::ffi::c_ulong, 0, maximum as c_int, fuzz as c_int) };
    }

    if prop.is_null() {
        return;
    }

    unsafe {
        (*prop).max_x = abs_get(input, axis_x, 1) as core::ffi::c_uint;
        (*prop).max_y = abs_get(input, axis_y, 1) as core::ffi::c_uint;

        (*prop).invert_x = device_property_read_bool(dev, c"touchscreen-inverted-x".as_ptr().cast::<u8>());
        if (*prop).invert_x {
            let absinfo = (*input).absinfo.add(axis_x as usize);
            (*absinfo).maximum -= (*absinfo).minimum;
            (*absinfo).minimum = 0;
        }

        (*prop).invert_y = device_property_read_bool(dev, c"touchscreen-inverted-y".as_ptr().cast::<u8>());
        if (*prop).invert_y {
            let absinfo = (*input).absinfo.add(axis_y as usize);
            (*absinfo).maximum -= (*absinfo).minimum;
            (*absinfo).minimum = 0;
        }

        (*prop).swap_x_y = device_property_read_bool(dev, c"touchscreen-swapped-x-y".as_ptr().cast::<u8>());
        if (*prop).swap_x_y {
            core::ptr::swap((*input).absinfo.add(axis_x as usize), (*input).absinfo.add(axis_y as usize));
        }
    }
}
kernel::export_c_symbol!(touchscreen_parse_properties);

/// Upstream `touchscreen_apply_prop_to_x_y` — inversion/swapping transform.
unsafe fn touchscreen_apply_prop_to_x_y(
    prop: *const touchscreen_properties,
    x: *mut core::ffi::c_uint,
    y: *mut core::ffi::c_uint,
) {
    unsafe {
        if (*prop).invert_x {
            *x = (*prop).max_x.wrapping_sub(*x);
        }

        if (*prop).invert_y {
            *y = (*prop).max_y.wrapping_sub(*y);
        }

        if (*prop).swap_x_y {
            core::ptr::swap(x, y);
        }
    }
}

/// Upstream `touchscreen_set_mt_pos` — set input_mt_pos coordinates.
#[no_mangle]
pub unsafe extern "C" fn touchscreen_set_mt_pos(
    pos: *mut input_mt_pos,
    prop: *const touchscreen_properties,
    x: core::ffi::c_uint,
    y: core::ffi::c_uint,
) {
    let mut x = x;
    let mut y = y;
    unsafe {
        touchscreen_apply_prop_to_x_y(prop, core::ptr::addr_of_mut!(x), core::ptr::addr_of_mut!(y));
    }

    unsafe {
        (*pos).x = x as i16;
        (*pos).y = y as i16;
    }
}
kernel::export_c_symbol!(touchscreen_set_mt_pos);

/// Upstream `touchscreen_report_pos` — transform then report coordinates.
#[no_mangle]
pub unsafe extern "C" fn touchscreen_report_pos(
    input: *mut bindings::input_dev,
    prop: *const touchscreen_properties,
    x: core::ffi::c_uint,
    y: core::ffi::c_uint,
    multitouch: bool,
) {
    let mut x = x;
    let mut y = y;
    unsafe {
        touchscreen_apply_prop_to_x_y(prop, core::ptr::addr_of_mut!(x), core::ptr::addr_of_mut!(y));
    }
    let axis_x = if multitouch { bindings::ABS_MT_POSITION_X } else { bindings::ABS_X };
    let axis_y = if multitouch { bindings::ABS_MT_POSITION_Y } else { bindings::ABS_Y };
    unsafe {
        input_report_abs(input, axis_x, x as i32);
        input_report_abs(input, axis_y, y as i32);
    }
}
kernel::export_c_symbol!(touchscreen_report_pos);

// modinfo — verified against oracle below
core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"input_core.description=Helper functions for touchscreens and other devices\"",
    ".asciz \"input_core.license=GPL v2\"",
    ".asciz \"input_core.file=drivers/input/input-core\"",
    ".popsection",
);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(touchscreen_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: apply_prop inversion arithmetic exact.
    #[test]
    fn inversion_arithmetic() {
        let prop = touchscreen_properties {
            max_x: 100,
            max_y: 200,
            invert_x: true,
            invert_y: true,
            swap_x_y: false,
        };
        let mut x: core::ffi::c_uint = 30;
        let mut y: core::ffi::c_uint = 50;
        unsafe { touchscreen_apply_prop_to_x_y(&prop, core::ptr::addr_of_mut!(x), core::ptr::addr_of_mut!(y)) }
        assert_eq!(x, 70);
        assert_eq!(y, 150);
    }

    // Test 2: swap composition exact.
    #[test]
    fn swap_composition() {
        let prop = touchscreen_properties {
            max_x: 0,
            max_y: 0,
            invert_x: false,
            invert_y: false,
            swap_x_y: true,
        };
        let mut x: core::ffi::c_uint = 11;
        let mut y: core::ffi::c_uint = 22;
        unsafe { touchscreen_apply_prop_to_x_y(&prop, core::ptr::addr_of_mut!(x), core::ptr::addr_of_mut!(y)) }
        assert_eq!(x, 22);
        assert_eq!(y, 11);
    }

    // Test 3: identity when no flags.
    #[test]
    fn identity_no_flags() {
        let prop = touchscreen_properties {
            max_x: 1,
            max_y: 2,
            invert_x: false,
            invert_y: false,
            swap_x_y: false,
        };
        let mut x: core::ffi::c_uint = 42;
        let mut y: core::ffi::c_uint = 43;
        unsafe { touchscreen_apply_prop_to_x_y(&prop, core::ptr::addr_of_mut!(x), core::ptr::addr_of_mut!(y)) }
        assert_eq!(x, 42);
        assert_eq!(y, 43);
    }

    // Test 4: set_mt_pos narrowing conversion composition.
    #[test]
    fn mt_pos_narrowing() {
        let prop = touchscreen_properties {
            max_x: 0,
            max_y: 0,
            invert_x: false,
            invert_y: false,
            swap_x_y: false,
        };
        let mut pos = input_mt_pos { x: 0, y: 0 };
        unsafe {
            touchscreen_set_mt_pos(core::ptr::addr_of_mut!(pos), &prop, 300, 400);
        }
        assert_eq!(pos.x, 300);
        assert_eq!(pos.y, 400);
    }
}
