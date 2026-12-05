// SPDX-License-Identifier: GPL-2.0

//! Pure-Rust implementation of Linux's linear-range mapping helpers.
//! Arithmetic deliberately uses wrapping 32-bit operations where upstream C
//! uses unsigned-int arithmetic. No C fallback implementation or export shim.

use kernel::bindings;
use kernel::prelude::*;

type Range = *const bindings::linear_range;

#[inline]
fn einval() -> i32 {
    -(bindings::EINVAL as i32)
}

#[inline]
fn max_value(r: bindings::linear_range) -> u32 {
    r.min.wrapping_add(r.max_sel.wrapping_sub(r.min_sel).wrapping_mul(r.step))
}

/// # Safety
/// `r` may be null only for this entry point, matching upstream behavior.
#[export]
pub unsafe extern "C" fn linear_range_values_in_range(r: Range) -> u32 {
    if r.is_null() {
        return 0;
    }
    unsafe { (*r).max_sel.wrapping_sub((*r).min_sel).wrapping_add(1) }
}
kernel::export_c_symbol_gpl!(linear_range_values_in_range);

/// # Safety
/// `r` must point to at least `ranges` contiguous ranges when ranges > 0.
#[export]
pub unsafe extern "C" fn linear_range_values_in_range_array(r: Range, ranges: i32) -> u32 {
    let mut values_in_range = 0i32;
    for i in 0..ranges {
        let values = unsafe { linear_range_values_in_range(r.add(i as usize)) } as i32;
        if values == 0 {
            return 0;
        }
        values_in_range = values_in_range.wrapping_add(values);
    }
    values_in_range as u32
}
kernel::export_c_symbol_gpl!(linear_range_values_in_range_array);

/// # Safety
/// `r` must be valid.
#[export]
pub unsafe extern "C" fn linear_range_get_max_value(r: Range) -> u32 {
    unsafe { max_value(*r) }
}
kernel::export_c_symbol_gpl!(linear_range_get_max_value);

/// # Safety
/// `r` and `val` must be valid.
#[export]
pub unsafe extern "C" fn linear_range_get_value(
    r: Range,
    selector: u32,
    val: *mut u32,
) -> i32 {
    unsafe {
        if (*r).min_sel > selector || (*r).max_sel < selector {
            return einval();
        }
        *val = (*r).min.wrapping_add(
            selector.wrapping_sub((*r).min_sel).wrapping_mul((*r).step),
        );
        0
    }
}
kernel::export_c_symbol_gpl!(linear_range_get_value);

/// # Safety
/// `r` must point to at least `ranges` contiguous ranges; `val` must be valid.
#[export]
pub unsafe extern "C" fn linear_range_get_value_array(
    r: Range,
    ranges: i32,
    selector: u32,
    val: *mut u32,
) -> i32 {
    for i in 0..ranges {
        unsafe {
            let cur = r.add(i as usize);
            if (*cur).min_sel <= selector && (*cur).max_sel >= selector {
                return linear_range_get_value(cur, selector, val);
            }
        }
    }
    einval()
}
kernel::export_c_symbol_gpl!(linear_range_get_value_array);

/// # Safety
/// All object pointers must be valid.
#[export]
pub unsafe extern "C" fn linear_range_get_selector_low(
    r: Range,
    val: u32,
    selector: *mut u32,
    found: *mut bool,
) -> i32 {
    unsafe {
        *found = false;
        if (*r).min > val {
            return einval();
        }
        if linear_range_get_max_value(r) < val {
            *selector = (*r).max_sel;
            return 0;
        }
        *found = true;
        *selector = if (*r).step == 0 {
            (*r).min_sel
        } else {
            (val.wrapping_sub((*r).min) / (*r).step).wrapping_add((*r).min_sel)
        };
        0
    }
}
kernel::export_c_symbol_gpl!(linear_range_get_selector_low);

/// # Safety
/// All object pointers must be valid; `r` must describe `ranges` entries.
#[export]
pub unsafe extern "C" fn linear_range_get_selector_low_array(
    r: Range,
    ranges: i32,
    val: u32,
    selector: *mut u32,
    found: *mut bool,
) -> i32 {
    let mut ret = einval();
    for i in 0..ranges {
        unsafe {
            let tmpret = linear_range_get_selector_low(r.add(i as usize), val, selector, found);
            if tmpret == 0 {
                ret = 0;
            }
            if *found {
                break;
            }
        }
    }
    ret
}
kernel::export_c_symbol_gpl!(linear_range_get_selector_low_array);

/// # Safety
/// All object pointers must be valid.
#[export]
pub unsafe extern "C" fn linear_range_get_selector_high(
    r: Range,
    val: u32,
    selector: *mut u32,
    found: *mut bool,
) -> i32 {
    unsafe {
        *found = false;
        if linear_range_get_max_value(r) < val {
            return einval();
        }
        if (*r).min > val {
            *selector = (*r).min_sel;
            return 0;
        }
        *found = true;
        *selector = if (*r).step == 0 {
            (*r).max_sel
        } else {
            // DIV_ROUND_UP(val - min, step) + min_sel with C unsigned wrap
            // in the numerator addition.
            (val.wrapping_sub((*r).min)
                .wrapping_add((*r).step.wrapping_sub(1))
                / (*r).step)
                .wrapping_add((*r).min_sel)
        };
        0
    }
}
kernel::export_c_symbol_gpl!(linear_range_get_selector_high);

/// # Safety
/// All object pointers must be valid; `r` must describe `ranges` entries.
#[export]
pub unsafe extern "C" fn linear_range_get_selector_high_array(
    r: Range,
    ranges: i32,
    val: u32,
    selector: *mut u32,
    found: *mut bool,
) -> i32 {
    for i in 0..ranges {
        unsafe {
            let ret = linear_range_get_selector_high(r.add(i as usize), val, selector, found);
            if ret == 0 {
                return 0;
            }
        }
    }
    einval()
}
kernel::export_c_symbol_gpl!(linear_range_get_selector_high_array);

/// # Safety
/// All object pointers must be valid.
#[export]
pub unsafe extern "C" fn linear_range_get_selector_within(
    r: Range,
    val: u32,
    selector: *mut u32,
) {
    unsafe {
        if (*r).min > val {
            *selector = (*r).min_sel;
            return;
        }
        if linear_range_get_max_value(r) < val {
            *selector = (*r).max_sel;
            return;
        }
        *selector = if (*r).step == 0 {
            (*r).min_sel
        } else {
            (val.wrapping_sub((*r).min) / (*r).step).wrapping_add((*r).min_sel)
        };
    }
}
kernel::export_c_symbol_gpl!(linear_range_get_selector_within);

struct LinearRangesModule;

impl kernel::Module for LinearRangesModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: LinearRangesModule,
    name: "linear_ranges",
    authors: ["ROHM Semiconductors", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "linear-ranges helper implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(linear_ranges_rust)]
mod tests {
    use super::*;

    fn range(min: u32, min_sel: u32, max_sel: u32, step: u32) -> bindings::linear_range {
        bindings::linear_range { min, min_sel, max_sel, step }
    }

    #[test]
    fn fixed_values_selectors_and_arrays() {
        let ranges = [range(100, 2, 6, 25), range(300, 10, 14, 50)];
        let mut val = 0u32;
        let mut sel = 0u32;
        let mut found = false;
        unsafe {
            assert_eq!(linear_range_values_in_range(&ranges[0]), 5);
            assert_eq!(linear_range_values_in_range_array(ranges.as_ptr(), 2), 10);
            assert_eq!(linear_range_get_max_value(&ranges[0]), 200);
            assert_eq!(linear_range_get_value(&ranges[0], 4, &mut val), 0);
            assert_eq!(val, 150);
            assert_eq!(linear_range_get_value_array(ranges.as_ptr(), 2, 12, &mut val), 0);
            assert_eq!(val, 400);
            assert_eq!(linear_range_get_selector_low(&ranges[0], 160, &mut sel, &mut found), 0);
            assert!(found);
            assert_eq!(sel, 4);
            assert_eq!(linear_range_get_selector_high(&ranges[0], 160, &mut sel, &mut found), 0);
            assert!(found);
            assert_eq!(sel, 5);
            linear_range_get_selector_within(&ranges[0], 999, &mut sel);
            assert_eq!(sel, 6);
        }
    }

    #[test]
    fn zero_step_null_negative_and_boundary_edges() {
        let r = range(70, 3, 7, 0);
        let mut sel = 123u32;
        let mut found = true;
        unsafe {
            assert_eq!(linear_range_values_in_range(core::ptr::null()), 0);
            assert_eq!(linear_range_values_in_range_array(&r, 0), 0);
            assert_eq!(linear_range_get_selector_low(&r, 70, &mut sel, &mut found), 0);
            assert!(found);
            assert_eq!(sel, 3);
            assert_eq!(linear_range_get_selector_high(&r, 70, &mut sel, &mut found), 0);
            assert!(found);
            assert_eq!(sel, 7);
            assert_eq!(linear_range_get_selector_low(&r, 69, &mut sel, &mut found), einval());
            assert!(!found);
        }
    }

    #[test]
    fn unsigned_wrapping_arithmetic_is_preserved() {
        let r = range(u32::MAX - 2, 0, 3, u32::MAX);
        let invalid = range(1, 10, 2, 1);
        let mut val = 0u32;
        unsafe {
            assert_eq!(linear_range_get_max_value(&r), (u32::MAX - 2).wrapping_add(3u32.wrapping_mul(u32::MAX)));
            assert_eq!(linear_range_get_value(&r, 3, &mut val), 0);
            assert_eq!(val, (u32::MAX - 2).wrapping_add(3u32.wrapping_mul(u32::MAX)));
            assert_eq!(linear_range_values_in_range(&invalid), 2u32.wrapping_sub(10).wrapping_add(1));
        }
    }
}
