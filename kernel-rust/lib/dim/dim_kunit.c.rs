// SPDX-License-Identifier: GPL-2.0

//! lib/dim/dim_kunit.c — DIM KUnit tests, exact object-level Rust port.
//!
//! The validation configuration has CONFIG_KUNIT=y and the test object is a
//! built-in translation unit. Object-verified layout: struct kunit has
//! params_array at 0x10 (params=0x10, get_description=0x18, num_params=0x20,
//! elem_size=0x28), param_value=0x70, last_seen.line=0x198, and
//! last_seen.file=0x1a0. struct dim_calc_stats_case is 0x30 bytes; the seven
//! immutable cases occupy .rodata+0xe0..0x230. struct kunit_suite is 0x250
//! bytes at .data+0 and the three-entry kunit_case table is at .data+0x260.
//! The registration array is one pointer in .kunit_test_suites. The pristine
//! object has no exported symbols and no init/exit module hooks.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};

const DIM_NEVENTS: u16 = 64;
const NSEC_PER_USEC: u64 = 1000;
const NSEC_PER_SEC: i64 = 1_000_000_000;
const KUNIT_PARAM_DESC_LEN: usize = 128;
const DIM_CASE_SIZE: usize = 0x30;
const DIM_CASE_COUNT: usize = 7;

const LOC_EPMS: usize = 0x00;
const TEXT_EPMS: usize = 0x10;
const LOC_CPMS: usize = 0x30;
const TEXT_CPMS: usize = 0x40;
const LOC_BPMS: usize = 0x60;
const TEXT_BPMS: usize = 0x70;
const LOC_PPMS: usize = 0x90;
const TEXT_PPMS: usize = 0xa0;
const LOC_ASSERT_DIM: usize = 0xc0;
const LOC_NO_TIME: usize = 0xd0;
const DIM_CASES: usize = 0xe0;

unsafe extern "C" {
    static dimkunit_str_file: c_char;
    static dimkunit_str_cond_no_time: c_char;
    static dimkunit_str_cond_stats: c_char;
    static dimkunit_str_op_eq: c_char;
    static dimkunit_str_stats_epms: c_char;
    static dimkunit_str_epms_rhs: c_char;
    static dimkunit_str_stats_cpms: c_char;
    static dimkunit_str_t_cpms: c_char;
    static dimkunit_str_stats_bpms: c_char;
    static dimkunit_str_t_bpms: c_char;
    static dimkunit_str_stats_ppms: c_char;
    static dimkunit_str_t_ppms: c_char;
    static dimkunit_str_small: c_char;
    static dimkunit_str_round_up: c_char;
    static dimkunit_str_counter_wrap: c_char;
    static dimkunit_str_many_bytes: c_char;
    static dimkunit_str_bytes_32bit_limit: c_char;
    static dimkunit_str_gigabit: c_char;
    static dimkunit_str_many_packets: c_char;
}

macro_rules! strc {
    ($sym:ident) => {
        core::ptr::addr_of!($sym)
    };
}

/// File-local parameter type, byte-identical to the C definition.
#[repr(C)]
#[derive(Copy, Clone)]
struct DimCalcStatsCase {
    name: *const c_char,
    delta_us: u32,
    start_pkts: u32,
    end_pkts: u32,
    start_bytes: u32,
    end_bytes: u32,
    start_comps: u32,
    end_comps: u32,
    ppms: c_int,
    bpms: c_int,
    cpms: c_int,
}

const _: () = assert!(core::mem::size_of::<DimCalcStatsCase>() == DIM_CASE_SIZE);
const _: () = assert!(core::mem::offset_of!(DimCalcStatsCase, ppms) == 0x24);

/// Exact immutable KUnit location/assertion-text/case-data layout. The first
/// four 0x30-byte blocks each contain a kunit_loc followed by the matching
/// kunit_binary_assert_text and tail padding. They are in descending source
/// line order because that is how GCC emitted the nested static objects.
#[repr(C)]
struct DimRodata {
    epms_loc: bindings::kunit_loc,
    epms_text: bindings::kunit_binary_assert_text,
    pad_epms: [u8; 8],
    cpms_loc: bindings::kunit_loc,
    cpms_text: bindings::kunit_binary_assert_text,
    pad_cpms: [u8; 8],
    bpms_loc: bindings::kunit_loc,
    bpms_text: bindings::kunit_binary_assert_text,
    pad_bpms: [u8; 8],
    ppms_loc: bindings::kunit_loc,
    ppms_text: bindings::kunit_binary_assert_text,
    pad_ppms: [u8; 8],
    assert_dim_loc: bindings::kunit_loc,
    no_time_loc: bindings::kunit_loc,
    cases: [DimCalcStatsCase; DIM_CASE_COUNT],
}

const _: () = assert!(core::mem::size_of::<DimRodata>() == 0x230);
const _: () = assert!(core::mem::offset_of!(DimRodata, cases) == DIM_CASES);

/// Sync wrapper for immutable C data containing raw pointers.
#[repr(transparent)]
struct SyncDimRodata(DimRodata);

unsafe impl Sync for SyncDimRodata {}

static DIM_RODATA: SyncDimRodata = SyncDimRodata(DimRodata {
    epms_loc: bindings::kunit_loc {
        line: 98,
        file: strc!(dimkunit_str_file),
    },
    epms_text: bindings::kunit_binary_assert_text {
        operation: strc!(dimkunit_str_op_eq),
        left_text: strc!(dimkunit_str_stats_epms),
        right_text: strc!(dimkunit_str_epms_rhs),
    },
    pad_epms: [0; 8],
    cpms_loc: bindings::kunit_loc {
        line: 97,
        file: strc!(dimkunit_str_file),
    },
    cpms_text: bindings::kunit_binary_assert_text {
        operation: strc!(dimkunit_str_op_eq),
        left_text: strc!(dimkunit_str_stats_cpms),
        right_text: strc!(dimkunit_str_t_cpms),
    },
    pad_cpms: [0; 8],
    bpms_loc: bindings::kunit_loc {
        line: 96,
        file: strc!(dimkunit_str_file),
    },
    bpms_text: bindings::kunit_binary_assert_text {
        operation: strc!(dimkunit_str_op_eq),
        left_text: strc!(dimkunit_str_stats_bpms),
        right_text: strc!(dimkunit_str_t_bpms),
    },
    pad_bpms: [0; 8],
    ppms_loc: bindings::kunit_loc {
        line: 95,
        file: strc!(dimkunit_str_file),
    },
    ppms_text: bindings::kunit_binary_assert_text {
        operation: strc!(dimkunit_str_op_eq),
        left_text: strc!(dimkunit_str_stats_ppms),
        right_text: strc!(dimkunit_str_t_ppms),
    },
    pad_ppms: [0; 8],
    assert_dim_loc: bindings::kunit_loc {
        line: 94,
        file: strc!(dimkunit_str_file),
    },
    no_time_loc: bindings::kunit_loc {
        line: 109,
        file: strc!(dimkunit_str_file),
    },
    cases: [
        DimCalcStatsCase {
            name: strc!(dimkunit_str_small),
            delta_us: 1000,
            start_pkts: 0,
            end_pkts: 640,
            start_bytes: 0,
            end_bytes: 640 * 1500,
            start_comps: 0,
            end_comps: 64,
            ppms: 640,
            bpms: 960000,
            cpms: 64,
        },
        DimCalcStatsCase {
            name: strc!(dimkunit_str_round_up),
            delta_us: 3000,
            start_pkts: 0,
            end_pkts: 10,
            start_bytes: 0,
            end_bytes: 10,
            start_comps: 0,
            end_comps: 1,
            ppms: 4,
            bpms: 4,
            cpms: 1,
        },
        DimCalcStatsCase {
            name: strc!(dimkunit_str_counter_wrap),
            delta_us: 1000,
            start_pkts: 0xffffff00,
            end_pkts: 0x100,
            start_bytes: 0xfffff000,
            end_bytes: 0x1000,
            start_comps: 0xfffffff0,
            end_comps: 0x10,
            ppms: 0x200,
            bpms: 0x2000,
            cpms: 0x20,
        },
        DimCalcStatsCase {
            name: strc!(dimkunit_str_many_bytes),
            delta_us: 10000,
            start_pkts: 0,
            end_pkts: 20000,
            start_bytes: 0,
            end_bytes: 30000000,
            start_comps: 0,
            end_comps: 64,
            ppms: 2000,
            bpms: 3000000,
            cpms: 7,
        },
        DimCalcStatsCase {
            name: strc!(dimkunit_str_bytes_32bit_limit),
            delta_us: 16000,
            start_pkts: 0,
            end_pkts: 2900,
            start_bytes: 0,
            end_bytes: 4300000,
            start_comps: 0,
            end_comps: 64,
            ppms: 182,
            bpms: 268750,
            cpms: 4,
        },
        DimCalcStatsCase {
            name: strc!(dimkunit_str_gigabit),
            delta_us: 40000,
            start_pkts: 0,
            end_pkts: 3300,
            start_bytes: 0,
            end_bytes: 5000000,
            start_comps: 0,
            end_comps: 64,
            ppms: 83,
            bpms: 125000,
            cpms: 2,
        },
        DimCalcStatsCase {
            name: strc!(dimkunit_str_many_packets),
            delta_us: 2000000,
            start_pkts: 0,
            end_pkts: 5000000,
            start_bytes: 0,
            end_bytes: 5000000,
            start_comps: 0,
            end_comps: 5000000,
            ppms: 2500,
            bpms: 2500,
            cpms: 2500,
        },
    ],
});

#[inline(always)]
fn rodata_ptr(off: usize) -> *const c_void {
    (core::ptr::addr_of!(DIM_RODATA) as *const u8)
        .wrapping_add(off)
        .cast::<c_void>()
}

#[inline(always)]
fn cases_base() -> *const DimCalcStatsCase {
    (core::ptr::addr_of!(DIM_RODATA) as *const u8)
        .wrapping_add(DIM_CASES)
        .cast::<DimCalcStatsCase>()
}

/// Write KUNIT_CURRENT_LOC exactly as _KUNIT_SAVE_LOC does: file first, then line.
#[inline(always)]
unsafe fn kunit_save_loc(test: *mut bindings::kunit, line: c_int) {
    // SAFETY: caller supplies a live test object. These are the two upstream
    // WRITE_ONCE stores, in upstream order.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*test).last_seen.file),
            strc!(dimkunit_str_file),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*test).last_seen.line), line);
    }
}

/// Construct and report a failed unary KUnit check.
#[inline(always)]
unsafe fn kunit_failed_unary(
    test: *mut bindings::kunit,
    loc_off: usize,
    condition: *const c_char,
    expected_true: bool,
    assert_type: bindings::kunit_assert_type,
) {
    // kunit_unary_assert is a zero-sized base object, a pointer at byte 0,
    // and a bool at byte 8. Use aligned storage rather than relying on Rust
    // padding so all 16 bytes passed to the variadic formatter are exactly the
    // bytes produced by the C aggregate initializer.
    let mut assertion_storage = [0u64; 2];
    // SAFETY: the storage is aligned and at least as large as both fields;
    // the writes target byte offsets 0 and 8 respectively.
    unsafe {
        core::ptr::write(
            assertion_storage.as_mut_ptr().cast::<*const c_char>(),
            condition,
        );
        core::ptr::write(
            assertion_storage
                .as_mut_ptr()
                .cast::<u8>()
                .add(8),
            u8::from(expected_true),
        );
    }

    // SAFETY: the assertion object is live for the call, the location object
    // is immutable static data, and fmt is the upstream NULL argument.
    unsafe {
        bindings::__kunit_do_failed_assertion(
            test,
            rodata_ptr(loc_off).cast::<bindings::kunit_loc>(),
            assert_type,
            assertion_storage
                .as_ptr()
                .cast::<bindings::kunit_assert>(),
            Some(bindings::kunit_unary_assert_format),
            core::ptr::null(),
        );
    }
}

/// KUNIT_EXPECT_EQ for signed int operands after both operands were evaluated.
#[inline(always)]
unsafe fn kunit_expect_eq_int(
    test: *mut bindings::kunit,
    line: c_int,
    loc_off: usize,
    text_off: usize,
    left: c_int,
    right: c_int,
) {
    // SAFETY: caller supplies a live test object. The upstream macro saves the
    // location after evaluating both operands but before comparing them.
    unsafe { kunit_save_loc(test, line) };
    if left == right {
        return;
    }

    let assertion = bindings::kunit_binary_assert {
        assert: bindings::kunit_assert {},
        text: rodata_ptr(text_off).cast::<bindings::kunit_binary_assert_text>(),
        left_value: i64::from(left),
        right_value: i64::from(right),
    };

    // SAFETY: same upstream failed-expectation contract as in the C macro.
    unsafe {
        bindings::__kunit_do_failed_assertion(
            test,
            rodata_ptr(loc_off).cast::<bindings::kunit_loc>(),
            bindings::kunit_assert_type_KUNIT_EXPECTATION,
            core::ptr::addr_of!(assertion.assert),
            Some(bindings::kunit_binary_assert_format),
            core::ptr::null(),
        );
    }
}

/// Inline form of dim_update_sample_with_comps() from linux/dim.h.
#[inline(always)]
unsafe fn dim_update_sample_with_comps(
    event_ctr: u16,
    packets: u64,
    bytes: u64,
    comps: u64,
    sample: &mut bindings::dim_sample,
) {
    // SAFETY: the extern function has no aliasing requirements; the sample
    // reference is live and writable. Truncating integer casts are the exact C
    // conversions into the u32/u16 sample fields.
    unsafe {
        sample.time = bindings::ktime_get();
    }
    sample.pkt_ctr = packets as u32;
    sample.byte_ctr = bytes as u32;
    sample.event_ctr = event_ctr;
    sample.comp_ctr = comps as u32;
}

/// Signed DIV_ROUND_UP(DIM_NEVENTS * USEC_PER_MSEC, delta_us), emitted with a
/// hardware idiv rather than Rust checked division so the object contains no
/// panic division helper or metadata. Valid upstream parameters are positive.
#[inline(always)]
fn epms_expected(delta_us: u32) -> c_int {
    let numerator = 64_000i64
        .wrapping_add(i64::from(delta_us))
        .wrapping_sub(1);
    let divisor = i64::from(delta_us);
    let quotient: i64;

    // SAFETY: this is the same x86-64 signed division emitted by GCC for the
    // upstream macro. The assembly only uses integer registers and has no
    // memory or stack references.
    unsafe {
        core::arch::asm!(
            "cqto; idiv {den}",
            den = in(reg) divisor,
            inout("rax") numerator => quotient,
            out("rdx") _,
            options(nomem, nostack, att_syntax),
        );
    }
    quotient as c_int
}

/// KUNIT_ARRAY_PARAM(dim_calc_stats) generator.
///
/// The function is intentionally private, matching the upstream static
/// generator; the case table stores its local text address.
#[export_name = ".Ldim_calc_stats_gen_params_impl"]
unsafe extern "C" fn dim_calc_stats_gen_params(
    test: *mut bindings::kunit,
    prev: *const c_void,
    desc: *mut c_char,
) -> *const c_void {
    let base = cases_base();
    let next = if prev.is_null() {
        base
    } else {
        // SAFETY: KUnit passes either NULL or a live element previously
        // returned by this generator, so one element forward is in bounds or
        // exactly the terminating one-past-the-end pointer.
        unsafe { prev.cast::<DimCalcStatsCase>().add(1) }
    };

    if prev.is_null() {
        // SAFETY: KUnit supplies the live test object. These are the four
        // ordinary stores performed by kunit_register_params_array(..., NULL).
        unsafe {
            (*test).params_array.params = base.cast::<c_void>();
            (*test).params_array.num_params = DIM_CASE_COUNT;
            (*test).params_array.elem_size = DIM_CASE_SIZE;
            (*test).params_array.get_description = None;
        }
    }

    let diff = (next as usize).wrapping_sub(base as usize);
    if diff <= (DIM_CASE_COUNT - 1) * DIM_CASE_SIZE {
        // SAFETY: next is inside the immutable case array and desc is KUnit's
        // KUNIT_PARAM_DESC_SIZE-byte output buffer.
        unsafe {
            bindings::sized_strscpy(desc, (*next).name, KUNIT_PARAM_DESC_LEN);
        }
        return next.cast::<c_void>();
    }
    core::ptr::null()
}

/// Static upstream parameterized dim_calc_stats test.
#[export_name = ".Ldim_calc_stats_test_impl"]
unsafe extern "C" fn dim_calc_stats_test(test: *mut bindings::kunit) {
    // SAFETY: KUnit parameterization guarantees a non-NULL pointer to one of
    // the immutable DimCalcStatsCase entries for this test.
    let case = unsafe { &*(*test).param_value.cast::<DimCalcStatsCase>() };

    // SAFETY: both structs consist solely of integer fields, so an all-zero
    // bit pattern is valid and matches C empty initializer braces including
    // padding.
    let mut start: bindings::dim_sample = unsafe { core::mem::zeroed() };
    // SAFETY: same all-zero integer representation argument as above.
    let mut end: bindings::dim_sample = unsafe { core::mem::zeroed() };
    // SAFETY: same all-zero integer representation argument as above.
    let mut stats: bindings::dim_stats = unsafe { core::mem::zeroed() };

    // SAFETY: the local sample object is live for the full inline update.
    unsafe {
        dim_update_sample_with_comps(
            0,
            u64::from(case.start_pkts),
            u64::from(case.start_bytes),
            u64::from(case.start_comps),
            &mut start,
        );
        dim_update_sample_with_comps(
            DIM_NEVENTS,
            u64::from(case.end_pkts),
            u64::from(case.end_bytes),
            u64::from(case.end_comps),
            &mut end,
        );
    }

    start.time = 1000i64.wrapping_mul(NSEC_PER_SEC);
    end.time = (start.time as u64)
        .wrapping_add(u64::from(case.delta_us).wrapping_mul(NSEC_PER_USEC))
        as i64;

    // KUNIT_ASSERT_TRUE saves its location before evaluating the call.
    // SAFETY: caller supplies the live test.
    unsafe { kunit_save_loc(test, 94) };
    // SAFETY: all three local objects are live for the extern call.
    let ok = unsafe { bindings::dim_calc_stats(&start, &end, &mut stats) };
    if !ok {
        // SAFETY: the location and condition string match the upstream macro.
        unsafe {
            kunit_failed_unary(
                test,
                LOC_ASSERT_DIM,
                strc!(dimkunit_str_cond_stats),
                true,
                bindings::kunit_assert_type_KUNIT_ASSERTION,
            );
            bindings::__kunit_abort(test);
        }
    }

    let left = stats.ppms;
    let right = case.ppms;
    // SAFETY: upstream expectation contract.
    unsafe { kunit_expect_eq_int(test, 95, LOC_PPMS, TEXT_PPMS, left, right) };

    let left = stats.bpms;
    let right = case.bpms;
    // SAFETY: upstream expectation contract.
    unsafe { kunit_expect_eq_int(test, 96, LOC_BPMS, TEXT_BPMS, left, right) };

    let left = stats.cpms;
    let right = case.cpms;
    // SAFETY: upstream expectation contract.
    unsafe { kunit_expect_eq_int(test, 97, LOC_CPMS, TEXT_CPMS, left, right) };

    let left = stats.epms;
    let right = epms_expected(case.delta_us);
    // SAFETY: upstream expectation contract.
    unsafe { kunit_expect_eq_int(test, 98, LOC_EPMS, TEXT_EPMS, left, right) };
}

/// Static upstream same-timestamp negative test.
#[export_name = ".Ldim_calc_stats_no_time_test_impl"]
unsafe extern "C" fn dim_calc_stats_no_time_test(test: *mut bindings::kunit) {
    // SAFETY: integer-only structs have valid all-zero representations.
    let mut sample: bindings::dim_sample = unsafe { core::mem::zeroed() };
    // SAFETY: integer-only structs have valid all-zero representations.
    let mut stats: bindings::dim_stats = unsafe { core::mem::zeroed() };

    // SAFETY: the local sample object is live for the full inline update.
    unsafe { dim_update_sample_with_comps(0, 100, 1000, 10, &mut sample) };

    // KUNIT_EXPECT_FALSE saves its location before evaluating the call.
    // SAFETY: caller supplies the live test.
    unsafe { kunit_save_loc(test, 109) };
    // SAFETY: all three local objects are live for the extern call.
    let ok = unsafe { bindings::dim_calc_stats(&sample, &sample, &mut stats) };
    if ok {
        // SAFETY: the location and condition string match the upstream macro;
        // expectations do not abort after reporting failure.
        unsafe {
            kunit_failed_unary(
                test,
                LOC_NO_TIME,
                strc!(dimkunit_str_cond_no_time),
                false,
                bindings::kunit_assert_type_KUNIT_EXPECTATION,
            );
        }
    }
}

// Static registration/data/string emission. Keeping these objects in assembly
// is load-bearing: it fixes the exact section order, object offsets, local
// relocation targets, and mergeable-string flags that the upstream C object
// exposes. The Rust functions above use assembler-local .L implementation
// labels; the upstream names below are local aliases to those labels, so even
// the function symbols retain static-object binding exactly like the C file.
core::arch::global_asm!(
    // Match the section alignment facts of the GCC object without adding any
    // bytes at the start of either section.
    ".section .rodata,\"a\"",
    ".p2align 5",
    ".section .text,\"ax\"",
    ".p2align 4",

    // Exact concatenated .rodata.str1.1 contents. The labels are local in the
    // object and are used both by Rust code/statics and by the data records.
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "dimkunit_str_file:",
    ".asciz \"lib/dim/dim_kunit.c\"",
    "dimkunit_str_cond_no_time:",
    ".asciz \"dim_calc_stats(&sample, &sample, &stats)\"",
    "dimkunit_str_cond_stats:",
    ".asciz \"dim_calc_stats(&start, &end, &stats)\"",
    "dimkunit_str_op_eq:",
    ".asciz \"==\"",
    "dimkunit_str_stats_epms:",
    ".asciz \"stats.epms\"",
    "dimkunit_str_epms_rhs:",
    ".asciz \"(int)(((64 * 1000L) + (t->delta_us) - 1) / (t->delta_us))\"",
    "dimkunit_str_stats_cpms:",
    ".asciz \"stats.cpms\"",
    "dimkunit_str_t_cpms:",
    ".asciz \"t->cpms\"",
    "dimkunit_str_stats_bpms:",
    ".asciz \"stats.bpms\"",
    "dimkunit_str_t_bpms:",
    ".asciz \"t->bpms\"",
    "dimkunit_str_stats_ppms:",
    ".asciz \"stats.ppms\"",
    "dimkunit_str_t_ppms:",
    ".asciz \"t->ppms\"",
    "dimkunit_str_stats_test_name:",
    ".asciz \"dim_calc_stats_test\"",
    "dimkunit_str_module_name:",
    ".asciz \"dim_kunit\"",
    "dimkunit_str_no_time_test_name:",
    ".asciz \"dim_calc_stats_no_time_test\"",
    "dimkunit_str_small:",
    ".asciz \"small\"",
    "dimkunit_str_round_up:",
    ".asciz \"round_up\"",
    "dimkunit_str_counter_wrap:",
    ".asciz \"counter_wrap\"",
    "dimkunit_str_many_bytes:",
    ".asciz \"many_bytes\"",
    "dimkunit_str_bytes_32bit_limit:",
    ".asciz \"bytes_32bit_limit\"",
    "dimkunit_str_gigabit:",
    ".asciz \"gigabit\"",
    "dimkunit_str_many_packets:",
    ".asciz \"many_packets\"",

    // Exact mutable suite/case registration data. struct kunit_suite is
    // 0x250 bytes; it is followed by 0x10 bytes of alignment padding and the
    // three 0x48-byte kunit_case entries.
    ".section .data,\"aw\"",
    ".p2align 5",
    ".type dim_test_suite,@object",
    "dim_test_suite:",
    ".ascii \"dim\"",
    ".zero 253",
    ".zero 32",
    ".quad dim_test_cases",
    ".zero 296",
    ".size dim_test_suite, 0x250",
    ".zero 16",
    ".type dim_test_cases,@object",
    "dim_test_cases:",
    ".set dim_calc_stats_test, .Ldim_calc_stats_test_impl",
    ".set dim_calc_stats_gen_params, .Ldim_calc_stats_gen_params_impl",
    ".set dim_calc_stats_no_time_test, .Ldim_calc_stats_no_time_test_impl",
    ".quad dim_calc_stats_test",
    ".quad dimkunit_str_stats_test_name",
    ".quad dim_calc_stats_gen_params",
    ".zero 8",
    ".zero 8",
    ".zero 8",
    ".zero 8",
    ".quad dimkunit_str_module_name",
    ".zero 8",
    ".quad dim_calc_stats_no_time_test",
    ".quad dimkunit_str_no_time_test_name",
    ".zero 8",
    ".zero 8",
    ".zero 8",
    ".zero 8",
    ".zero 8",
    ".quad dimkunit_str_module_name",
    ".zero 8",
    ".zero 72",
    ".size dim_test_cases, 0xd8",

    // Upstream __UNIQUE_ID(array_230), one writable pointer in the KUnit
    // suite-registration linker section.
    ".section .kunit_test_suites,\"aw\"",
    ".p2align 3",
    ".type __UNIQUE_ID_array_230,@object",
    "__UNIQUE_ID_array_230:",
    ".quad dim_test_suite",
    ".size __UNIQUE_ID_array_230, 8",

    // GCC emits license, file, then description for this translation unit.
    ".section \".modinfo\", \"a\"",
    ".type __UNIQUE_ID_modinfo_233,@object",
    "__UNIQUE_ID_modinfo_233:",
    ".asciz \"dim_kunit.license=GPL\"",
    ".size __UNIQUE_ID_modinfo_233, .-__UNIQUE_ID_modinfo_233",
    ".type __UNIQUE_ID_modinfo_232,@object",
    "__UNIQUE_ID_modinfo_232:",
    ".asciz \"dim_kunit.file=lib/dim/dim_kunit\"",
    ".size __UNIQUE_ID_modinfo_232, .-__UNIQUE_ID_modinfo_232",
    ".type __UNIQUE_ID_modinfo_231,@object",
    "__UNIQUE_ID_modinfo_231:",
    ".asciz \"dim_kunit.description=KUnit tests for the DIM library\"",
    ".size __UNIQUE_ID_modinfo_231, .-__UNIQUE_ID_modinfo_231",
    ".previous",
);
