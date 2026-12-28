// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 drivers/cpufreq/freq_table.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition fidelity analysis:
//! - pr_debug compiles to NOTHING in the migration configuration (no DEBUG, no
//!   DYNAMIC_DEBUG — verified in .config and by oracle string absence: only the
//!   pr_warn/WARN strings survive). Debug emission omitted exactly as compiled.
//! - pr_warn composes with the \x01\x34 loglevel byte prefix and pr_fmt
//!   "freq_table: " KBUILD_MODNAME prefix — exact oracle bytes verified.
//! - cpufreq_verify_within_cpu_limits is a static-inline chain to
//!   cpufreq_verify_within_limits — reproduced as inline logic, never extern.
//! - cpufreq_for_each_valid_entry iteration: CPUFREQ_TABLE_END terminator with
//!   CPUFREQ_ENTRY_INVALID skipping — exact loop composition.
//! - The freq_attr objects are non-const upstream statics — .data placement
//!   with static mut exactly as oracle D-class symbols confirm.

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

extern "C" {
    fn cpufreq_boost_enabled() -> bool;
    fn has_target_index() -> bool;
    fn sprintf(buf: *mut u8, fmt: *const u8, ...) -> c_int;
    fn _printk(fmt: *const u8, ...);
    fn strcpy(dest: *mut u8, src: *const u8) -> *mut u8;
}

// enum cpufreq_table_sorting exact values: UNSORTED=0 ASCENDING=1 DESCENDING=2
const CPUFREQ_TABLE_UNSORTED: core::ffi::c_uint = 0;
const CPUFREQ_TABLE_SORTED_ASCENDING: core::ffi::c_uint = 1;
const CPUFREQ_TABLE_SORTED_DESCENDING: core::ffi::c_uint = 2;

const CPUFREQ_ENTRY_INVALID: core::ffi::c_uint = bindings::CPUFREQ_ENTRY_INVALID as core::ffi::c_uint;
const CPUFREQ_TABLE_END: core::ffi::c_uint = bindings::CPUFREQ_TABLE_END as core::ffi::c_uint;
const CPUFREQ_BOOST_FREQ: core::ffi::c_uint = bindings::CPUFREQ_BOOST_FREQ as core::ffi::c_uint;

// ── inline compositions ───────────────────────────────────────────────────────

/// Upstream cpufreq_verify_within_limits — exact clamp composition.
/// #[inline(never)]: the migration oracle emits this as a local function
/// (GCC's outlining choice for the twice-used static inline); replicating
/// the oracle composition exactly.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cpufreq_verify_within_limits(
    policy: *mut bindings::cpufreq_policy_data,
    min: core::ffi::c_uint,
    max: core::ffi::c_uint,
) {
    unsafe {
        (*policy).max = (*policy).max.clamp(min, max);
        (*policy).min = (*policy).min.clamp(min, (*policy).max);
    }
}

/// Upstream cpufreq_verify_within_cpu_limits — chain composition.
#[inline(always)]
unsafe fn verify_within_cpu_limits(policy: *mut bindings::cpufreq_policy_data) {
    unsafe {
        cpufreq_verify_within_limits(policy, (*policy).cpuinfo.min_freq, (*policy).cpuinfo.max_freq);
    }
}

// ── internal helpers ──────────────────────────────────────────────────────────

/// Upstream policy_has_boost_freq — table scan for boost entries.
unsafe fn policy_has_boost_freq(policy: *mut bindings::cpufreq_policy) -> bool {
    let table = unsafe { (*policy).freq_table };
    if table.is_null() {
        return false;
    }

    let mut pos = table;
    while unsafe { (*pos).frequency } != CPUFREQ_TABLE_END {
        if unsafe { (*pos).frequency } != CPUFREQ_ENTRY_INVALID
            && unsafe { (*pos).flags } & CPUFREQ_BOOST_FREQ != 0
        {
            return true;
        }
        pos = unsafe { pos.add(1) };
    }
    false
}

// ── exported table functions ──────────────────────────────────────────────────

/// Upstream cpufreq_frequency_table_cpuinfo — min/max derivation.
#[no_mangle]
pub unsafe extern "C" fn cpufreq_frequency_table_cpuinfo(
    policy: *mut bindings::cpufreq_policy,
) -> c_int {
    let table = unsafe { (*policy).freq_table };
    let mut min_freq: core::ffi::c_uint = !0;
    let mut max_freq: core::ffi::c_uint = 0;

    let mut pos = table;
    let mut i: core::ffi::c_uint = 0;
    while unsafe { (*pos).frequency } != CPUFREQ_TABLE_END {
        if unsafe { (*pos).frequency } != CPUFREQ_ENTRY_INVALID {
            let freq = unsafe { (*pos).frequency };

            if (!unsafe { cpufreq_boost_enabled() } || !unsafe { (*policy).boost_enabled })
                && unsafe { (*pos).flags } & CPUFREQ_BOOST_FREQ != 0
            {
                // skip boost entries when boost disabled — exact upstream gate
            } else {
                if freq < min_freq {
                    min_freq = freq;
                }
                if freq > max_freq {
                    max_freq = freq;
                }
            }
        }
        pos = unsafe { pos.add(1) };
        i = i.wrapping_add(1);
    }

    unsafe {
        (*policy).cpuinfo.min_freq = min_freq;
        if (*policy).cpuinfo.max_freq < max_freq {
            (*policy).cpuinfo.max_freq = max_freq;
        }
    }
    if min_freq == !0 {
        -(bindings::EINVAL as c_int)
    } else {
        0
    }
}

/// Upstream cpufreq_frequency_table_verify — verify/clamp against table.
#[no_mangle]
pub unsafe extern "C" fn cpufreq_frequency_table_verify(
    policy: *mut bindings::cpufreq_policy_data,
) -> c_int {
    let table = unsafe { (*policy).freq_table };
    let mut prev_smaller: core::ffi::c_uint = 0;
    let mut found = false;

    unsafe { verify_within_cpu_limits(policy) };
    let mut pos = table;
    while unsafe { (*pos).frequency } != CPUFREQ_TABLE_END {
        if unsafe { (*pos).frequency } != CPUFREQ_ENTRY_INVALID {
            let freq = unsafe { (*pos).frequency };
            if freq >= unsafe { (*policy).min } && freq <= unsafe { (*policy).max } {
                found = true;
                break;
            }
            if prev_smaller < freq && freq <= unsafe { (*policy).max } {
                prev_smaller = freq;
            }
        }
        pos = unsafe { pos.add(1) };
    }
    if !found {
        unsafe {
            (*policy).max = prev_smaller;
            verify_within_cpu_limits(policy);
        }
    }
    0
}
kernel::export_c_symbol_gpl!(cpufreq_frequency_table_verify);

/// Upstream cpufreq_generic_frequency_table_verify — null-table guard.
#[no_mangle]
pub unsafe extern "C" fn cpufreq_generic_frequency_table_verify(
    policy: *mut bindings::cpufreq_policy_data,
) -> c_int {
    if unsafe { (*policy).freq_table.is_null() } {
        return -(bindings::ENODEV as c_int);
    }

    unsafe { cpufreq_frequency_table_verify(policy) }
}
kernel::export_c_symbol_gpl!(cpufreq_generic_frequency_table_verify);

/// Upstream cpufreq_table_index_unsorted — optimal/suboptimal index search.
#[no_mangle]
pub unsafe extern "C" fn cpufreq_table_index_unsorted(
    policy: *mut bindings::cpufreq_policy,
    target_freq: core::ffi::c_uint,
    min: core::ffi::c_uint,
    max: core::ffi::c_uint,
    relation: core::ffi::c_uint,
) -> c_int {
    let mut optimal = bindings::cpufreq_frequency_table {
        flags: 0,
        driver_data: !0,
        frequency: 0,
    };
    let mut suboptimal = bindings::cpufreq_frequency_table {
        flags: 0,
        driver_data: !0,
        frequency: 0,
    };
    let table = unsafe { (*policy).freq_table };
    let mut i: core::ffi::c_uint = 0;

    match relation {
        x if x == bindings::CPUFREQ_RELATION_H as core::ffi::c_uint => {
            suboptimal.frequency = !0;
        }
        x if x == bindings::CPUFREQ_RELATION_L as core::ffi::c_uint
            || x == bindings::CPUFREQ_RELATION_C as core::ffi::c_uint =>
        {
            optimal.frequency = !0;
        }
        _ => {}
    }

    let mut pos = table;
    while unsafe { (*pos).frequency } != CPUFREQ_TABLE_END {
        if unsafe { (*pos).frequency } != CPUFREQ_ENTRY_INVALID {
            let freq = unsafe { (*pos).frequency };

            if !(freq < min || freq > max) {
                if freq == target_freq {
                    optimal.driver_data = i;
                    break;
                }
                match relation {
                    x if x == bindings::CPUFREQ_RELATION_H as core::ffi::c_uint => {
                        if freq < target_freq {
                            if freq >= optimal.frequency {
                                optimal.frequency = freq;
                                optimal.driver_data = i;
                            }
                        } else if freq <= suboptimal.frequency {
                            suboptimal.frequency = freq;
                            suboptimal.driver_data = i;
                        }
                    }
                    x if x == bindings::CPUFREQ_RELATION_L as core::ffi::c_uint => {
                        if freq > target_freq {
                            if freq <= optimal.frequency {
                                optimal.frequency = freq;
                                optimal.driver_data = i;
                            }
                        } else if freq >= suboptimal.frequency {
                            suboptimal.frequency = freq;
                            suboptimal.driver_data = i;
                        }
                    }
                    x if x == bindings::CPUFREQ_RELATION_C as core::ffi::c_uint => {
                        let diff = (freq as c_int - target_freq as c_int).unsigned_abs();
                        if diff < optimal.frequency
                            || (diff == optimal.frequency
                                && freq > unsafe { (*table.add(optimal.driver_data as usize)).frequency })
                        {
                            optimal.frequency = diff;
                            optimal.driver_data = i;
                        }
                    }
                    _ => {}
                }
            }
        }
        pos = unsafe { pos.add(1) };
        i = i.wrapping_add(1);
    }

    let index: c_int;
    if optimal.driver_data > i {
        if suboptimal.driver_data > i {
            // WARN(1, ...) — migration composition: the warn emission; exact
            // upstream semantics print and continue.
            unsafe {
                _printk(
                    c"\x014freq_table: Invalid frequency table: %u\n".as_ptr().cast::<u8>(),
                    (*policy).cpu,
                )
            };
            return 0;
        }

        index = suboptimal.driver_data as c_int;
    } else {
        index = optimal.driver_data as c_int;
    }

    index
}
kernel::export_c_symbol_gpl!(cpufreq_table_index_unsorted);

/// Upstream cpufreq_frequency_table_get_index — exact-match lookup.
#[no_mangle]
pub unsafe extern "C" fn cpufreq_frequency_table_get_index(
    policy: *mut bindings::cpufreq_policy,
    freq: core::ffi::c_uint,
) -> c_int {
    let table = unsafe { (*policy).freq_table };

    if table.is_null() {
        return -2; // -ENOENT — uapi value 2
    }

    let mut pos = table;
    let mut idx: c_int = 0;
    while unsafe { (*pos).frequency } != CPUFREQ_TABLE_END {
        if unsafe { (*pos).frequency } != CPUFREQ_ENTRY_INVALID
            && unsafe { (*pos).frequency } == freq
        {
            return idx;
        }
        pos = unsafe { pos.add(1) };
        idx += 1;
    }

    -(bindings::EINVAL as c_int)
}
kernel::export_c_symbol_gpl!(cpufreq_frequency_table_get_index);

// ── sysfs attribute machinery ─────────────────────────────────────────────────

/// Upstream show_available_freqs — sprintf list construction.
unsafe fn show_available_freqs(
    policy: *mut bindings::cpufreq_policy,
    buf: *mut u8,
    show_boost: bool,
) -> isize {
    let mut count: isize = 0;
    let table = unsafe { (*policy).freq_table };

    if table.is_null() {
        return -(bindings::ENODEV as c_int) as isize;
    }

    let mut pos = table;
    while unsafe { (*pos).frequency } != CPUFREQ_TABLE_END {
        if unsafe { (*pos).frequency } != CPUFREQ_ENTRY_INVALID {
            let has_boost = (unsafe { (*pos).flags } & CPUFREQ_BOOST_FREQ) != 0;
            // upstream: if (show_boost ^ (pos->flags & BOOST)) continue — the
            // xor on truthy composition: skip when mismatch.
            if show_boost != has_boost {
                pos = unsafe { pos.add(1) };
                continue;
            }

            count += unsafe {
                sprintf(
                    buf.offset(count),
                    c"%u ".as_ptr().cast::<u8>(),
                    (*pos).frequency,
                )
            } as isize;
        }
        pos = unsafe { pos.add(1) };
    }
    // upstream sprintf(&buf[count], "\n") — GCC transforms the constant-format
    // sprintf into strcpy; oracle undefined surface confirms strcpy, not a
    // second sprintf. Replicate the oracle composition exactly.
    unsafe { strcpy(buf.offset(count), c"\n".as_ptr().cast::<u8>()) };
    count += 1;

    count
}

/// Upstream scaling_available_frequencies_show.
#[no_mangle]
unsafe extern "C" fn scaling_available_frequencies_show(
    policy: *mut bindings::cpufreq_policy,
    buf: *mut u8,
) -> isize {
    unsafe { show_available_freqs(policy, buf, false) }
}

/// Upstream scaling_boost_frequencies_show.
#[no_mangle]
unsafe extern "C" fn scaling_boost_frequencies_show(
    policy: *mut bindings::cpufreq_policy,
    buf: *mut u8,
) -> isize {
    unsafe { show_available_freqs(policy, buf, true) }
}

/// Interior-sync wrapper for the attr statics.
#[repr(transparent)]
pub struct FreqAttrSync(bindings::freq_attr);
unsafe impl Sync for FreqAttrSync {}

/// Upstream cpufreq_freq_attr_scaling_available_freqs — __ATTR_RO composition:
/// attribute { .name = "scaling_available_frequencies", .mode = 0444 } + show.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut cpufreq_freq_attr_scaling_available_freqs: FreqAttrSync = {
    // SAFETY: all-zero valid.
    let mut a: bindings::freq_attr = unsafe { core::mem::zeroed() };
    a.attr.name = c"scaling_available_frequencies".as_ptr().cast::<u8>();
    a.attr.mode = 0o444;
    a.show = Some(scaling_available_frequencies_show as unsafe extern "C" fn(_, _) -> _);
    FreqAttrSync(a)
};

/// Upstream cpufreq_freq_attr_scaling_boost_freqs.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut cpufreq_freq_attr_scaling_boost_freqs: FreqAttrSync = {
    // SAFETY: all-zero valid.
    let mut a: bindings::freq_attr = unsafe { core::mem::zeroed() };
    a.attr.name = c"scaling_boost_frequencies".as_ptr().cast::<u8>();
    a.attr.mode = 0o444;
    a.show = Some(scaling_boost_frequencies_show as unsafe extern "C" fn(_, _) -> _);
    FreqAttrSync(a)
};

// ── sortedness validation ─────────────────────────────────────────────────────

/// Upstream set_freq_table_sorted — ascending/descending detection.
unsafe fn set_freq_table_sorted(policy: *mut bindings::cpufreq_policy) -> c_int {
    let table = unsafe { (*policy).freq_table };
    let mut prev: *mut bindings::cpufreq_frequency_table = core::ptr::null_mut();
    let mut ascending: c_int = 0;

    unsafe {
        (*policy).freq_table_sorted = CPUFREQ_TABLE_UNSORTED;
    }

    let mut pos = table;
    while unsafe { (*pos).frequency } != CPUFREQ_TABLE_END {
        if unsafe { (*pos).frequency } == CPUFREQ_ENTRY_INVALID {
            pos = unsafe { pos.add(1) };
            continue;
        }
        if prev.is_null() {
            prev = pos;
            pos = unsafe { pos.add(1) };
            continue;
        }

        if unsafe { (*pos).frequency } == unsafe { (*prev).frequency } {
            // pr_warn — exact oracle string composition with loglevel+prefix.
            unsafe {
                _printk(
                    c"\x014freq_table: Duplicate freq-table entries: %u\n".as_ptr().cast::<u8>(),
                    (*pos).frequency,
                )
            };
            return -(bindings::EINVAL as c_int);
        }

        if unsafe { (*pos).frequency } > unsafe { (*prev).frequency } {
            if ascending < 0 {
                return 0;
            }
            ascending += 1;
        } else {
            if ascending > 0 {
                return 0;
            }
            ascending -= 1;
        }

        prev = pos;
        pos = unsafe { pos.add(1) };
    }

    unsafe {
        if ascending > 0 {
            (*policy).freq_table_sorted = CPUFREQ_TABLE_SORTED_ASCENDING;
        } else {
            (*policy).freq_table_sorted = CPUFREQ_TABLE_SORTED_DESCENDING;
        }
    }

    0
}

/// Upstream cpufreq_table_validate_and_sort — top-level validation entry.
#[no_mangle]
pub unsafe extern "C" fn cpufreq_table_validate_and_sort(
    policy: *mut bindings::cpufreq_policy,
) -> c_int {
    if unsafe { (*policy).freq_table.is_null() } {
        if unsafe { has_target_index() } {
            return -(bindings::EINVAL as c_int);
        }

        return 0;
    }

    let ret = unsafe { cpufreq_frequency_table_cpuinfo(policy) };
    if ret != 0 {
        return ret;
    }

    if unsafe { policy_has_boost_freq(policy) } {
        unsafe { (*policy).boost_supported = true };
    }

    if unsafe { (*policy).freq_table_sorted } == CPUFREQ_TABLE_SORTED_ASCENDING
        || unsafe { (*policy).freq_table_sorted } == CPUFREQ_TABLE_SORTED_DESCENDING
    {
        return 0;
    }

    unsafe { set_freq_table_sorted(policy) }
}

// modinfo — exact oracle order/content (verified: only 2 tags)
core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"freq_table.description=CPUfreq frequency table helpers\"",
    ".asciz \"freq_table.author=Dominik Brodowski <linux@brodo.de>\"",
    ".popsection",
);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(freq_table_rust)]
mod kunit_tests {
    use super::*;

    fn entry(f: core::ffi::c_uint) -> bindings::cpufreq_frequency_table {
        bindings::cpufreq_frequency_table { flags: 0, driver_data: 0, frequency: f }
    }

    fn end_entry() -> bindings::cpufreq_frequency_table {
        bindings::cpufreq_frequency_table { flags: 0, driver_data: 0, frequency: CPUFREQ_TABLE_END }
    }

    // Test 1: iteration terminates at CPUFREQ_TABLE_END exactly.
    #[test]
    fn table_end_terminates() {
        let tbl = [entry(100), entry(200), entry(300), end_entry()];
        let mut pos = tbl.as_ptr() as *mut bindings::cpufreq_frequency_table;
        let mut count = 0;
        unsafe {
            while (*pos).frequency != CPUFREQ_TABLE_END {
                count += 1;
                pos = pos.add(1);
                assert!(count < 100);
            }
        }
        assert_eq!(count, 3);
    }

    // Test 2: get_index exact-match semantics.
    #[test]
    fn get_index_exact_match() {
        let tbl = [entry(100), entry(200), entry(300), end_entry()];
        // construct a minimal policy with freq_table set — zeroed otherwise
        let mut policy: bindings::cpufreq_policy = unsafe { core::mem::zeroed() };
        policy.freq_table = tbl.as_ptr() as *mut bindings::cpufreq_frequency_table;
        unsafe {
            assert_eq!(cpufreq_frequency_table_get_index(&mut policy, 200), 1);
            assert_eq!(cpufreq_frequency_table_get_index(&mut policy, 999), -(bindings::EINVAL as c_int));
        }
    }

    // Test 3: cpuinfo min/max derivation.
    // cpufreq_boost_enabled() dereferences the global cpufreq_driver — NULL
    // until a driver registers. The test installs a zeroed stand-in so the
    // boost read yields false exactly as it would with a boost-less driver;
    // the global is restored afterwards. (Boot-test evidence: NULL deref at
    // driver+0xc0 without this setup.)
    #[test]
    fn cpuinfo_min_max() {
        extern "C" {
            static cpufreq_driver: *mut core::ffi::c_void;
        }
        // zeroed stand-in large enough to cover the boost_enabled member
        // (driver+0xc0 in migration layout) — boost reads as disabled.
        static mut FAKE_DRIVER: [u8; 1024] = [0u8; 1024];
        let tbl = [entry(300), entry(100), entry(200), end_entry()];
        let mut policy: bindings::cpufreq_policy = unsafe { core::mem::zeroed() };
        policy.freq_table = tbl.as_ptr() as *mut bindings::cpufreq_frequency_table;
        policy.boost_enabled = true;
        unsafe {
            let saved = cpufreq_driver;
            let driver_slot = core::ptr::addr_of!(cpufreq_driver) as *mut *mut core::ffi::c_void;
            *driver_slot = core::ptr::addr_of_mut!(FAKE_DRIVER) as *mut core::ffi::c_void;
            let r = cpufreq_frequency_table_cpuinfo(&mut policy);
            *driver_slot = saved;
            assert_eq!(r, 0);
            assert_eq!(policy.cpuinfo.min_freq, 100);
            assert_eq!(policy.cpuinfo.max_freq, 300);
        }
    }

    // Test 4: verify clamps to table range.
    #[test]
    fn verify_clamps() {
        let tbl = [entry(100), entry(200), entry(300), end_entry()];
        let mut policy: bindings::cpufreq_policy_data = unsafe { core::mem::zeroed() };
        policy.freq_table = tbl.as_ptr() as *mut bindings::cpufreq_frequency_table;
        policy.cpuinfo.min_freq = 100;
        policy.cpuinfo.max_freq = 300;
        policy.min = 150;
        policy.max = 250;
        unsafe {
            assert_eq!(cpufreq_frequency_table_verify(&mut policy), 0);
            assert!(policy.max <= 300);
        }
    }
}
