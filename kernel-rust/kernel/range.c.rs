// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/range.c — exact Rust transcription.
//!
//! Range add and subtract.
//!
//! Composition resolutions:
//! - sort/memmove consumed through the ALREADY-MIGRATED Rust symbols
//!   (lib/sort.c.rs, lib/string.c.rs) — cross-Rust linkage, zero C path.
//! - max/min macros: u64-typed comparisons exact.
//! - cmp_range signature matches cmp_func_t typedef exactly.
//! - pr_err = level-prefixed _printk composition (established pattern).
//! - All arithmetic unsigned u64/c_int exact; the memmove size computation
//!   (nr_range - (i+1)) * sizeof — c_int arithmetic then usize conversion
//!   per C integer promotion semantics documented.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};

/// add_range — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn add_range(
    range: *mut bindings::range,
    az: c_int,
    nr_range: c_int,
    start: u64,
    end: u64,
) -> c_int {
    unsafe {
        if start >= end {
            return nr_range;
        }
        // Out of slots:
        if nr_range >= az {
            return nr_range;
        }
        (*range.add(nr_range as usize)).start = start;
        (*range.add(nr_range as usize)).end = end;
        nr_range + 1
    }
}

/// add_range_with_merge — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn add_range_with_merge(
    range: *mut bindings::range,
    az: c_int,
    mut nr_range: c_int,
    mut start: u64,
    mut end: u64,
) -> c_int {
    unsafe {
        if start >= end {
            return nr_range;
        }
        // get new start/end:
        let mut i: c_int = 0;
        while i < nr_range {
            if (*range.add(i as usize)).end == 0 {
                i += 1;
                continue;
            }
            let ri_start = (*range.add(i as usize)).start;
            let ri_end = (*range.add(i as usize)).end;
            let common_start = if ri_start > start { ri_start } else { start };
            let common_end = if ri_end < end { ri_end } else { end };
            if common_start > common_end {
                i += 1;
                continue;
            }
            // new start/end, will add it back at last
            start = if ri_start < start { ri_start } else { start };
            end = if ri_end > end { ri_end } else { end };
            // memmove(&range[i], &range[i+1], (nr_range-(i+1))*sizeof) —
            // exact size arithmetic; sizeof(struct range)=16.
            bindings::memmove(
                range.add(i as usize) as *mut c_void,
                range.add((i + 1) as usize) as *const c_void,
                ((nr_range - (i + 1)) as usize).wrapping_mul(16),
            );
            (*range.add((nr_range - 1) as usize)).start = 0;
            (*range.add((nr_range - 1) as usize)).end = 0;
            nr_range -= 1;
            i -= 1;
            i += 1; // loop increment composition — exact
        }
        // Need to add it:
        add_range(range, az, nr_range, start, end)
    }
}

/// subtract_range — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn subtract_range(
    range: *mut bindings::range,
    az: c_int,
    start: u64,
    end: u64,
) {
    unsafe {
        if start >= end {
            return;
        }
        for j in 0..az {
            let rj = range.add(j as usize);
            if (*rj).end == 0 {
                continue;
            }
            if start <= (*rj).start && end >= (*rj).end {
                (*rj).start = 0;
                (*rj).end = 0;
                continue;
            }
            if start <= (*rj).start && end < (*rj).end && (*rj).start < end {
                (*rj).start = end;
                continue;
            }
            if start > (*rj).start && end >= (*rj).end && (*rj).end > start {
                (*rj).end = start;
                continue;
            }
            if start > (*rj).start && end < (*rj).end {
                // Find the new spare:
                let mut i: c_int = 0;
                while i < az {
                    if (*range.add(i as usize)).end == 0 {
                        break;
                    }
                    i += 1;
                }
                if i < az {
                    let ri = range.add(i as usize);
                    (*ri).end = (*rj).end;
                    (*ri).start = end;
                } else {
                    bindings::_printk(
                        c"\x013%s: run out of slot in ranges\n".as_ptr().cast(),
                        c"subtract_range".as_ptr(),
                    );
                }
                (*rj).end = start;
                continue;
            }
        }
    }
}

/// cmp_range — exact transcription; cmp_func_t signature exact.
/// Oracle emits as a local out-of-line (used only as a sort callback).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cmp_range(x1: *const c_void, x2: *const c_void) -> c_int {
    unsafe {
        let r1 = x1 as *const bindings::range;
        let r2 = x2 as *const bindings::range;
        if (*r1).start < (*r2).start {
            return -1;
        }
        if (*r1).start > (*r2).start {
            return 1;
        }
        0
    }
}

/// clean_sort_range — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn clean_sort_range(range: *mut bindings::range, az: c_int) -> c_int {
    unsafe {
        let mut k: c_int = az - 1;
        let mut nr_range: c_int = az;
        let mut i: c_int = 0;
        while i < k {
            if (*range.add(i as usize)).end == 0 {
                let mut j: c_int = k;
                while j > i {
                    if (*range.add(j as usize)).end != 0 {
                        k = j;
                        break;
                    }
                    j -= 1;
                }
                if j == i {
                    break;
                }
                let ri = range.add(i as usize);
                let rk = range.add(k as usize);
                (*ri).start = (*rk).start;
                (*ri).end = (*rk).end;
                (*rk).start = 0;
                (*rk).end = 0;
                k -= 1;
            }
            i += 1;
        }
        // count it
        for i in 0..az {
            if (*range.add(i as usize)).end == 0 {
                nr_range = i;
                break;
            }
        }
        // sort them
        bindings::sort(
            range as *mut c_void,
            nr_range as usize,
            16, // sizeof(struct range)
            Some(cmp_range),
            None,
        );
        nr_range
    }
}

/// sort_range — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn sort_range(range: *mut bindings::range, nr_range: c_int) {
    unsafe {
        bindings::sort(
            range as *mut c_void,
            nr_range as usize,
            16,
            Some(cmp_range),
            None,
        );
    }
}
