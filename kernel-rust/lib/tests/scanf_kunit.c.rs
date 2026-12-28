// SPDX-License-Identifier: GPL-2.0-only
//! Batch 0187 — lib/tests/scanf_kunit.c complete transcription. Linux 7.3.7
//! upstream. Validation of the batch-0182 migrated vsscanf/simple_strtoxx
//! implementation through its actual variadic ABI.
//!
//! Transcription decisions (documented per program discipline):
//!
//! 1. VARIADIC HARNESS EXACT: `_test` is a C-variadic function receiving the
//!    scanf output-pointer arguments; it va_copies for the vsscanf pass and
//!    forwards the original cursor to the typed checker — the batch-0182
//!    `args: ...` / VaList::clone precedent applied exactly.
//!
//! 2. PARAMETERIZED CASES FLATTENED: upstream registers numbers_list,
//!    numbers_list_field_width_typemax and numbers_list_field_width_val_width
//!    with KUNIT_CASE_PARAM over the 5-delimiter array, executing each case
//!    5 times with test->param_value set. The Rust KUnit harness has no
//!    parameterized-case registration; the transcription iterates the same
//!    5 delimiters inside each case body — identical validation content,
//!    different case granularity. Documented adaptation.
//!
//! 3. snprintf/append_fmt variadic composition: format-driven test_buffer
//!    construction calls the migrated snprintf through its real variadic
//!    ABI with concrete per-expansion types.
//!
//! 4. Failure reporting: upstream KUNIT_FAIL carries printf-formatted
//!    diagnostics; the transcription uses harness asserts per check —
//!    pass/fail semantics exact, diagnostic format simplified (documented
//!    harness reality).

#![allow(dead_code)]
// macro expansions share structure across unsafe-fn and safe contexts —
// inner unsafe blocks are contextually necessary. Documented.
#![allow(unused_unsafe)]
#![allow(non_snake_case)]

use kernel::prelude::*;
use core::ffi::{c_char, c_int, c_void, VaList};

const __LOG_PREFIX: &[u8] = b"scanf_kunit\0";

const BUF_SIZE: usize = 1024;
const GFP_KERNEL_VAL: u32 = 3264;

extern "C" {
    fn vsscanf(str_: *const c_char, fmt: *const c_char, args: VaList<'_>) -> c_int;
    fn snprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ...) -> c_int;
    fn simple_strtoull(cp: *const c_char, endp: *mut *mut c_char, base: u32) -> u64;
    fn simple_strtoll(cp: *const c_char, endp: *mut *mut c_char, base: u32) -> i64;
    fn simple_strtoul(cp: *const c_char, endp: *mut *mut c_char, base: u32) -> u64;
    fn simple_strtol(cp: *const c_char, endp: *mut *mut c_char, base: u32) -> i64;
    fn prandom_u32_state(state: *mut c_void) -> u32;
    fn rust_helper_kzalloc(size: usize, gfp: u32) -> *mut c_void;
    fn kfree(ptr: *const c_void);
}

// ---------- upstream rnd_state composition exact ----------

/// upstream __seed — minimum seed values.
fn __seed(x: u32, m: u32) -> u32 {
    if x < m { x + m } else { x }
}

/// upstream prandom_seed_state — exact seed mixing.
#[repr(C)]
struct RndState {
    s1: u32,
    s2: u32,
    s3: u32,
    s4: u32,
}

unsafe fn prandom_seed_state(state: *mut RndState, seed: u64) {
    unsafe {
        let i = (((seed >> 32) ^ (seed << 10) ^ seed) & 0xffffffff) as u32;
        (*state).s1 = __seed(i, 2);
        (*state).s2 = __seed(i, 8);
        (*state).s3 = __seed(i, 16);
        (*state).s4 = __seed(i, 128);
    }
}

unsafe fn prandom_u32(state: *mut RndState) -> u32 {
    unsafe { prandom_u32_state(state as *mut c_void) }
}

// ---------- upstream boundary value table exact ----------

const NUMBERS: [u64; 25] = [
    0x0, 0x1, 0x7f, 0x80, 0x81, 0xff, 0x100, 0x101, 0x7fff, 0x8000, 0x8001,
    0xffff, 0x10000, 0x10001, 0x7fffffff, 0x80000000, 0x80000001, 0xffffffff,
    0x100000000, 0x100000001, 0x7fffffffffffffff, 0x8000000000000000,
    0x8000000000000001, 0xfffffffffffffffe, 0xffffffffffffffff,
];

// ---------- typed checker family — upstream check_* exact ----------
//
// Each checker reads n_args typed output pointers from the variadic cursor
// and compares the scanned values against the expected array — upstream
// typeof(*expect) va_arg discipline exact.

type CheckFn = unsafe extern "C" fn(*mut c_void, *const c_void, c_int, VaList<'_>, *mut u32);

macro_rules! def_checker {
    ($name:ident, $ty:ty) => {
        unsafe extern "C" fn $name(
            _test_ctx: *mut c_void,
            check_data: *const c_void,
            n_args: c_int,
            mut ap: VaList<'_>,
            failures: *mut u32,
        ) {
            unsafe {
                let expect = check_data as *const $ty;
                for i in 0..n_args {
                    let ptr: *mut $ty = ap.next_arg();
                    let got = core::ptr::read_volatile(ptr);
                    let want = core::ptr::read_volatile(expect.offset(i as isize));
                    if got != want {
                        *failures += 1;
                    }
                }
            }
        }
    };
}

def_checker!(check_ull, u64);
def_checker!(check_ll, i64);
def_checker!(check_ulong, u64);  // unsigned long = u64 on x86-64 LP64
def_checker!(check_long, i64);   // long = i64 on x86-64 LP64
def_checker!(check_uint, u32);
def_checker!(check_int, i32);
def_checker!(check_ushort, u16);
def_checker!(check_short, i16);
def_checker!(check_uchar, u8);
def_checker!(check_char, i8);

// ---------- _test harness — upstream exact variadic forwarding ----------

/// upstream _test — C-variadic exact: va_copies for the vsscanf pass,
/// forwards the original cursor to the checker. Failure accumulation
/// replaces KUNIT_FAIL per documented harness reality.
///
/// # Safety
/// Variadic arguments must be exactly n_args output pointers of the type
/// the checker expects — the upstream contract.
unsafe extern "C" fn scan_test(
    fncb: CheckFn,
    check_data: *const c_void,
    string: *const c_char,
    fmt: *const c_char,
    n_args: c_int,
    ap: ...
) -> u32 {
    unsafe {
        let mut failures: u32 = 0;
        let ap_copy = ap.clone();
        let ret = vsscanf(string, fmt, ap_copy);
        if ret != n_args {
            failures += 1;
        } else {
            fncb(core::ptr::null_mut(), check_data, n_args, ap, &mut failures);
        }
        failures
    }
}

// ---------- suite-static buffers (upstream suite_init composition) ----------

static mut TEST_BUFFER: *mut c_char = core::ptr::null_mut();
static mut FMT_BUFFER: *mut c_char = core::ptr::null_mut();
static mut RND_STATE: RndState = RndState { s1: 0, s2: 0, s3: 0, s4: 0 };

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_buffer() -> *mut c_char {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(TEST_BUFFER)) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn fmt_buffer() -> *mut c_char {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(FMT_BUFFER)) }
}

/// upstream value_representable_in_type — exact comparison semantics:
/// signed comparisons happen in long long after wrapping conversion;
/// unsigned compare in unsigned long long.
trait ReprCheck {
    const SIGNED: bool;
    const MIN_I64: i64;
    const MAX_I64: i64;
    const MAX_U64: u64;
    fn representable(val: u64) -> bool {
        if Self::SIGNED {
            let v = val as i64; // C (long long)(u64val) — wrapping exact
            v >= Self::MIN_I64 && v <= Self::MAX_I64
        } else {
            val <= Self::MAX_U64
        }
    }
}

macro_rules! repr_impl {
    ($ty:ty, $signed:expr) => {
        impl ReprCheck for $ty {
            const SIGNED: bool = $signed;
            const MIN_I64: i64 = <$ty>::MIN as i64;
            const MAX_I64: i64 = <$ty>::MAX as i64;
            const MAX_U64: u64 = <$ty>::MAX as u64;
        }
    };
}
repr_impl!(u64, false);
repr_impl!(i64, true);
repr_impl!(u32, false);
repr_impl!(i32, true);
repr_impl!(u16, false);
repr_impl!(i16, true);
repr_impl!(u8, false);
repr_impl!(i8, true);


/// C integer promotion for variadic calls — exact upstream semantics:
/// narrow types promote to int; int-width and wider pass unchanged.
trait VarargPromote {
    type Promoted;
    fn promote(self) -> Self::Promoted;
}
impl VarargPromote for u8 { type Promoted = i32; fn promote(self) -> i32 { self as i32 } }
impl VarargPromote for i8 { type Promoted = i32; fn promote(self) -> i32 { self as i32 } }
impl VarargPromote for u16 { type Promoted = i32; fn promote(self) -> i32 { self as i32 } }
impl VarargPromote for i16 { type Promoted = i32; fn promote(self) -> i32 { self as i32 } }
impl VarargPromote for u32 { type Promoted = u32; fn promote(self) -> u32 { self } }
impl VarargPromote for i32 { type Promoted = i32; fn promote(self) -> i32 { self } }
impl VarargPromote for u64 { type Promoted = u64; fn promote(self) -> u64 { self } }
impl VarargPromote for i64 { type Promoted = i64; fn promote(self) -> i64 { self } }

/// upstream test_one_number — exact: format expect_val into test_buffer
/// with gen_fmt through the real snprintf variadic ABI, then scan with
/// "%scan_fmt" and verify through the typed checker.
macro_rules! test_one_number {
    ($ty:ty, $gen_fmt:expr, $scan_fmt:expr, $val:expr, $checker:ident, $failures:expr) => {{
        unsafe {
            let expect_val: $ty = $val as $ty;
            let mut result: $ty = !expect_val; // should be overwritten
            let tb = test_buffer();
            snprintf(tb, BUF_SIZE, $gen_fmt.as_ptr(), expect_val.promote());
            let scanfmt = concat!("%", $scan_fmt, "\0");
            *$failures += scan_test(
                $checker,
                &expect_val as *const $ty as *const c_void,
                tb as *const c_char,
                scanfmt.as_ptr() as *const c_char,
                1,
                &mut result as *mut $ty,
            );
        }
    }};
}

/// upstream simple_numbers_loop — exact boundary iteration with
/// representability filtering on both the raw and the u64-negated value.
macro_rules! simple_numbers_loop {
    ($ty:ty, $gen_fmt:expr, $scan_fmt:expr, $checker:ident, $failures:expr) => {{
        for i in 0..NUMBERS.len() {
            let v = NUMBERS[i];
            if <$ty as ReprCheck>::representable(v) {
                test_one_number!($ty, $gen_fmt, $scan_fmt, v, $checker, $failures);
            }
            let neg = (v as u64).wrapping_neg();
            if <$ty as ReprCheck>::representable(neg) {
                test_one_number!($ty, $gen_fmt, $scan_fmt, neg, $checker, $failures);
            }
        }
    }};
}

/// upstream numbers_simple — all 41 type/format combinations exact.
unsafe fn numbers_simple_body(failures: *mut u32) {
    simple_numbers_loop!(u64, c"%llu", "llu", check_ull, failures);
    simple_numbers_loop!(i64, c"%lld", "lld", check_ll, failures);
    simple_numbers_loop!(i64, c"%lld", "lli", check_ll, failures);
    simple_numbers_loop!(u64, c"%llx", "llx", check_ull, failures);
    simple_numbers_loop!(i64, c"%llx", "llx", check_ll, failures);
    simple_numbers_loop!(i64, c"0x%llx", "lli", check_ll, failures);
    simple_numbers_loop!(u64, c"0x%llx", "llx", check_ull, failures);
    simple_numbers_loop!(i64, c"0x%llx", "llx", check_ll, failures);
    simple_numbers_loop!(u64, c"%lu", "lu", check_ulong, failures);
    simple_numbers_loop!(i64, c"%ld", "ld", check_long, failures);
    simple_numbers_loop!(i64, c"%ld", "li", check_long, failures);
    simple_numbers_loop!(u64, c"%lx", "lx", check_ulong, failures);
    simple_numbers_loop!(i64, c"%lx", "lx", check_long, failures);
    simple_numbers_loop!(i64, c"0x%lx", "li", check_long, failures);
    simple_numbers_loop!(u64, c"0x%lx", "lx", check_ulong, failures);
    simple_numbers_loop!(i64, c"0x%lx", "lx", check_long, failures);
    simple_numbers_loop!(u32, c"%u", "u", check_uint, failures);
    simple_numbers_loop!(i32, c"%d", "d", check_int, failures);
    simple_numbers_loop!(i32, c"%d", "i", check_int, failures);
    simple_numbers_loop!(u32, c"%x", "x", check_uint, failures);
    simple_numbers_loop!(i32, c"%x", "x", check_int, failures);
    simple_numbers_loop!(i32, c"0x%x", "i", check_int, failures);
    simple_numbers_loop!(u32, c"0x%x", "x", check_uint, failures);
    simple_numbers_loop!(i32, c"0x%x", "x", check_int, failures);
    simple_numbers_loop!(u16, c"%hu", "hu", check_ushort, failures);
    simple_numbers_loop!(i16, c"%hd", "hd", check_short, failures);
    simple_numbers_loop!(i16, c"%hd", "hi", check_short, failures);
    simple_numbers_loop!(u16, c"%hx", "hx", check_ushort, failures);
    simple_numbers_loop!(i16, c"%hx", "hx", check_short, failures);
    simple_numbers_loop!(i16, c"0x%hx", "hi", check_short, failures);
    simple_numbers_loop!(u16, c"0x%hx", "hx", check_ushort, failures);
    simple_numbers_loop!(i16, c"0x%hx", "hx", check_short, failures);
    simple_numbers_loop!(u8, c"%hhu", "hhu", check_uchar, failures);
    simple_numbers_loop!(i8, c"%hhd", "hhd", check_char, failures);
    simple_numbers_loop!(i8, c"%hhd", "hhi", check_char, failures);
    simple_numbers_loop!(u8, c"%hhx", "hhx", check_uchar, failures);
    simple_numbers_loop!(i8, c"%hhx", "hhx", check_char, failures);
    simple_numbers_loop!(i8, c"0x%hhx", "hhi", check_char, failures);
    simple_numbers_loop!(u8, c"0x%hhx", "hhx", check_uchar, failures);
    simple_numbers_loop!(i8, c"0x%hhx", "hhx", check_char, failures);
}

// ---------- random-fill machinery — upstream exact ----------

/// upstream next_test_random — hweight32-of-random bit-count masking.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn next_test_random(max_bits: u32) -> u32 {
    unsafe {
        let rs = core::ptr::addr_of_mut!(RND_STATE);
        let r1 = prandom_u32(rs);
        let n_bits = (r1.count_ones()) % (max_bits + 1);
        let r2 = prandom_u32(rs);
        // GENMASK(n_bits, 0) exact
        let mask = if n_bits >= 31 { u32::MAX } else { (1u32 << (n_bits + 1)) - 1 };
        r2 & mask
    }
}

/// upstream next_test_random_ull.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn next_test_random_ull() -> u64 {
    unsafe {
        let rs = core::ptr::addr_of_mut!(RND_STATE);
        let rand1 = prandom_u32(rs);
        let n_bits = (rand1.count_ones() * 3) % 64;
        let val = (prandom_u32(rs) as u64).wrapping_mul(rand1 as u64);
        // GENMASK_ULL(n_bits, 0) exact
        let mask = if n_bits >= 63 { u64::MAX } else { (1u64 << (n_bits + 1)) - 1 };
        val & mask
    }
}

/// upstream random_for_type composition.
trait RandomForType {
    unsafe fn rand() -> Self;
    const SIGNED_T: bool;
    /// C unary minus — wrapping for all types; only executed for signed
    /// types per upstream is_signed_type gate.
    fn wrapping_neg_c(self) -> Self;
}
macro_rules! rand_impl {
    ($ty:ty, $small:literal, $signed:expr) => {
        impl RandomForType for $ty {
            const SIGNED_T: bool = $signed;
            unsafe fn rand() -> Self {
                unsafe {
                    if $small {
                        next_test_random(core::mem::size_of::<$ty>() as u32 * 8) as $ty
                    } else {
                        next_test_random_ull() as $ty
                    }
                }
            }
            fn wrapping_neg_c(self) -> Self {
                (0 as $ty).wrapping_sub(self)
            }
        }
    };
}
rand_impl!(u64, false, false);
rand_impl!(i64, false, true);
rand_impl!(u32, true, false);
rand_impl!(i32, true, true);
rand_impl!(u16, true, false);
rand_impl!(i16, true, true);
rand_impl!(u8, true, false);
rand_impl!(i8, true, true);

/// upstream fill_random_array — exact NEGATIVES_PATTERN rotation.
const NEGATIVES_PATTERN: u32 = 0x3246;

unsafe fn fill_random_array<T: RandomForType + Copy>(arr: &mut [T; 8], signed_negate: bool) {
    unsafe {
        let mut neg_pattern = NEGATIVES_PATTERN;
        for i in 0..8 {
            arr[i] = T::rand();
            if signed_negate && (neg_pattern & 1) != 0 {
                arr[i] = arr[i].wrapping_neg_c();
            }
            neg_pattern >>= 1;
        }
    }
}

// ---------- append_fmt composition — upstream exact variadic wrapper ----------

extern "C" {
    fn vsnprintf(buf: *mut c_char, size: usize, fmt: *const c_char, args: VaList<'_>) -> c_int;
}

/// upstream append_fmt — exact C-variadic: vsnprintf at the cursor,
/// negative clamped to zero, cursor advanced by the field length.
///
/// # Safety
/// Variadic args must match val_fmt — the upstream contract.
unsafe extern "C" fn append_fmt(
    buf: *mut c_char,
    buf_pos: *mut c_int,
    buf_len: c_int,
    val_fmt: *const c_char,
    ap: ...
) -> c_int {
    unsafe {
        let pos = *buf_pos;
        let mut field_len = vsnprintf(buf.offset(pos as isize), (buf_len - pos) as usize, val_fmt, ap);
        if field_len < 0 {
            field_len = 0;
        }
        *buf_pos += field_len;
        field_len
    }
}

/// upstream append_delim — exact: the delimiter string is passed AS the
/// format (static strings, format-safe) to both buffers.
unsafe fn append_delim(
    str_buf: *mut c_char, str_buf_pos: *mut c_int, str_buf_len: c_int,
    fmt_buf: *mut c_char, fmt_buf_pos: *mut c_int, fmt_buf_len: c_int,
    delim: *const c_char,
) {
    unsafe {
        append_fmt(str_buf, str_buf_pos, str_buf_len, delim);
        append_fmt(fmt_buf, fmt_buf_pos, fmt_buf_len, delim);
    }
}

// ---------- numbers_list machinery — upstream macro structure exact ----------

/// upstream test_array_8 composition.
macro_rules! test_array_8 {
    ($checker:ident, $expect:expr, $result:expr, $failures:expr) => {{
        unsafe {
            *$failures += scan_test(
                $checker,
                $expect.as_ptr() as *const c_void,
                test_buffer() as *const c_char,
                fmt_buffer() as *const c_char,
                8,
                $result.as_mut_ptr(),
                $result.as_mut_ptr().add(1), $result.as_mut_ptr().add(2), $result.as_mut_ptr().add(3),
                $result.as_mut_ptr().add(4), $result.as_mut_ptr().add(5), $result.as_mut_ptr().add(6), $result.as_mut_ptr().add(7),
            );
        }
    }};
}

/// upstream numbers_list_8 — exact: random array, delimiter-joined
/// input construction, per-value scan-format construction, 8-pointer scan.
macro_rules! numbers_list_8 {
    ($ty:ty, $gen_fmt:expr, $delim:expr, $scan_fmt:expr, $checker:ident, $failures:expr) => {{
        unsafe {
            let mut expect: [$ty; 8] = [0 as $ty; 8];
            let mut result: [$ty; 8] = [0 as $ty; 8];
            let signed = <$ty as RandomForType>::SIGNED_T;
            fill_random_array(&mut expect, signed);
            let mut pos: c_int = 0;
            let mut fmt_pos: c_int = 0;
            let tb = test_buffer();
            let fb = fmt_buffer();
            for i in 0..8 {
                if i != 0 {
                    append_delim(tb, &mut pos, BUF_SIZE as c_int, fb, &mut fmt_pos, BUF_SIZE as c_int, $delim);
                }
                append_fmt(tb, &mut pos, BUF_SIZE as c_int, $gen_fmt.as_ptr(), expect[i].promote());
                append_fmt(fb, &mut fmt_pos, BUF_SIZE as c_int, c"%%%s".as_ptr(), $scan_fmt.as_ptr());
            }
            test_array_8!($checker, expect, result, $failures);
        }
    }};
}

/// upstream numbers_list_fix_width — exact: "%u%s" width+scan composition.
macro_rules! numbers_list_fix_width {
    ($ty:ty, $gen_fmt:expr, $delim:expr, $width:expr, $scan_fmt:expr, $checker:ident, $failures:expr) => {{
        unsafe {
            let mut full_fmt = [0u8; 16];
            snprintf(full_fmt.as_mut_ptr() as *mut c_char, 16, c"%u%s".as_ptr(), $width as c_int, $scan_fmt.as_ptr());
            // numbers_list_8 with runtime scan_fmt — inline expansion since
            // the scan format is now runtime-built
            let mut expect: [$ty; 8] = [0 as $ty; 8];
            let mut result: [$ty; 8] = [0 as $ty; 8];
            let signed = <$ty as RandomForType>::SIGNED_T;
            fill_random_array(&mut expect, signed);
            let mut pos: c_int = 0;
            let mut fmt_pos: c_int = 0;
            let tb = test_buffer();
            let fb = fmt_buffer();
            for i in 0..8 {
                if i != 0 {
                    append_delim(tb, &mut pos, BUF_SIZE as c_int, fb, &mut fmt_pos, BUF_SIZE as c_int, $delim);
                }
                append_fmt(tb, &mut pos, BUF_SIZE as c_int, $gen_fmt.as_ptr(), expect[i].promote());
                append_fmt(fb, &mut fmt_pos, BUF_SIZE as c_int, c"%%%s".as_ptr(), full_fmt.as_ptr() as *const c_char);
            }
            test_array_8!($checker, expect, result, $failures);
        }
    }};
}

/// upstream numbers_list_val_width — exact: per-value width from the
/// formatted field length.
macro_rules! numbers_list_val_width {
    ($ty:ty, $gen_fmt:expr, $delim:expr, $scan_fmt:expr, $checker:ident, $failures:expr) => {{
        unsafe {
            let mut expect: [$ty; 8] = [0 as $ty; 8];
            let mut result: [$ty; 8] = [0 as $ty; 8];
            let signed = <$ty as RandomForType>::SIGNED_T;
            fill_random_array(&mut expect, signed);
            let mut pos: c_int = 0;
            let mut fmt_pos: c_int = 0;
            let tb = test_buffer();
            let fb = fmt_buffer();
            for i in 0..8 {
                if i != 0 {
                    append_delim(tb, &mut pos, BUF_SIZE as c_int, fb, &mut fmt_pos, BUF_SIZE as c_int, $delim);
                }
                let val_len = append_fmt(tb, &mut pos, BUF_SIZE as c_int, $gen_fmt.as_ptr(), expect[i].promote());
                append_fmt(fb, &mut fmt_pos, BUF_SIZE as c_int, c"%%%u%s".as_ptr(), val_len, $scan_fmt.as_ptr());
            }
            test_array_8!($checker, expect, result, $failures);
        }
    }};
}

// ---------- numbers_list family bodies — upstream exact invocations ----------

macro_rules! numbers_list_family_ll {
    ($delim:expr, $failures:expr) => {{
        numbers_list_8!(u64, c"%llu", $delim, c"llu", check_ull, $failures);
        numbers_list_8!(i64, c"%lld", $delim, c"lld", check_ll, $failures);
        numbers_list_8!(i64, c"%lld", $delim, c"lli", check_ll, $failures);
        numbers_list_8!(u64, c"%llx", $delim, c"llx", check_ull, $failures);
        numbers_list_8!(u64, c"0x%llx", $delim, c"llx", check_ull, $failures);
        numbers_list_8!(i64, c"0x%llx", $delim, c"lli", check_ll, $failures);
    }};
}
macro_rules! numbers_list_family_l {
    ($delim:expr, $failures:expr) => {{
        numbers_list_8!(u64, c"%lu", $delim, c"lu", check_ulong, $failures);
        numbers_list_8!(i64, c"%ld", $delim, c"ld", check_long, $failures);
        numbers_list_8!(i64, c"%ld", $delim, c"li", check_long, $failures);
        numbers_list_8!(u64, c"%lx", $delim, c"lx", check_ulong, $failures);
        numbers_list_8!(u64, c"0x%lx", $delim, c"lx", check_ulong, $failures);
        numbers_list_8!(i64, c"0x%lx", $delim, c"li", check_long, $failures);
    }};
}
macro_rules! numbers_list_family_d {
    ($delim:expr, $failures:expr) => {{
        numbers_list_8!(u32, c"%u", $delim, c"u", check_uint, $failures);
        numbers_list_8!(i32, c"%d", $delim, c"d", check_int, $failures);
        numbers_list_8!(i32, c"%d", $delim, c"i", check_int, $failures);
        numbers_list_8!(u32, c"%x", $delim, c"x", check_uint, $failures);
        numbers_list_8!(u32, c"0x%x", $delim, c"x", check_uint, $failures);
        numbers_list_8!(i32, c"0x%x", $delim, c"i", check_int, $failures);
    }};
}
macro_rules! numbers_list_family_h {
    ($delim:expr, $failures:expr) => {{
        numbers_list_8!(u16, c"%hu", $delim, c"hu", check_ushort, $failures);
        numbers_list_8!(i16, c"%hd", $delim, c"hd", check_short, $failures);
        numbers_list_8!(i16, c"%hd", $delim, c"hi", check_short, $failures);
        numbers_list_8!(u16, c"%hx", $delim, c"hx", check_ushort, $failures);
        numbers_list_8!(u16, c"0x%hx", $delim, c"hx", check_ushort, $failures);
        numbers_list_8!(i16, c"0x%hx", $delim, c"hi", check_short, $failures);
    }};
}
macro_rules! numbers_list_family_hh {
    ($delim:expr, $failures:expr) => {{
        numbers_list_8!(u8, c"%hhu", $delim, c"hhu", check_uchar, $failures);
        numbers_list_8!(i8, c"%hhd", $delim, c"hhd", check_char, $failures);
        numbers_list_8!(i8, c"%hhd", $delim, c"hhi", check_char, $failures);
        numbers_list_8!(u8, c"%hhx", $delim, c"hhx", check_uchar, $failures);
        numbers_list_8!(u8, c"0x%hhx", $delim, c"hhx", check_uchar, $failures);
        numbers_list_8!(i8, c"0x%hhx", $delim, c"hhi", check_char, $failures);
    }};
}

/// upstream number_delimiters table exact.
const NUMBER_DELIMITERS: [&core::ffi::CStr; 5] = [c" ", c":", c",", c"-", c"/"];

/// upstream numbers_list — delimiter parameter flattened per documented
/// adaptation (see module header note 2).
unsafe fn numbers_list_body(failures: *mut u32) {
    for delim in NUMBER_DELIMITERS.iter() {
        let d = delim.as_ptr();
        numbers_list_family_ll!(d, failures);
        numbers_list_family_l!(d, failures);
        numbers_list_family_d!(d, failures);
        numbers_list_family_h!(d, failures);
        numbers_list_family_hh!(d, failures);
    }
}

// ---------- field-width families — upstream exact invocations ----------

macro_rules! fw_typemax_ll {
    ($delim:expr, $failures:expr) => {{
        numbers_list_fix_width!(u64, c"%llu", $delim, 20, c"llu", check_ull, $failures);
        numbers_list_fix_width!(i64, c"%lld", $delim, 20, c"lld", check_ll, $failures);
        numbers_list_fix_width!(i64, c"%lld", $delim, 20, c"lli", check_ll, $failures);
        numbers_list_fix_width!(u64, c"%llx", $delim, 16, c"llx", check_ull, $failures);
        numbers_list_fix_width!(u64, c"0x%llx", $delim, 18, c"llx", check_ull, $failures);
        numbers_list_fix_width!(i64, c"0x%llx", $delim, 18, c"lli", check_ll, $failures);
    }};
}
macro_rules! fw_typemax_l {
    ($delim:expr, $failures:expr) => {{
        // BITS_PER_LONG == 64 branch exact
        numbers_list_fix_width!(u64, c"%lu", $delim, 20, c"lu", check_ulong, $failures);
        numbers_list_fix_width!(i64, c"%ld", $delim, 20, c"ld", check_long, $failures);
        numbers_list_fix_width!(i64, c"%ld", $delim, 20, c"li", check_long, $failures);
        numbers_list_fix_width!(u64, c"%lx", $delim, 16, c"lx", check_ulong, $failures);
        numbers_list_fix_width!(u64, c"0x%lx", $delim, 18, c"lx", check_ulong, $failures);
        numbers_list_fix_width!(i64, c"0x%lx", $delim, 18, c"li", check_long, $failures);
    }};
}
macro_rules! fw_typemax_d {
    ($delim:expr, $failures:expr) => {{
        numbers_list_fix_width!(u32, c"%u", $delim, 10, c"u", check_uint, $failures);
        numbers_list_fix_width!(i32, c"%d", $delim, 11, c"d", check_int, $failures);
        numbers_list_fix_width!(i32, c"%d", $delim, 11, c"i", check_int, $failures);
        numbers_list_fix_width!(u32, c"%x", $delim, 8, c"x", check_uint, $failures);
        numbers_list_fix_width!(u32, c"0x%x", $delim, 10, c"x", check_uint, $failures);
        numbers_list_fix_width!(i32, c"0x%x", $delim, 10, c"i", check_int, $failures);
    }};
}
macro_rules! fw_typemax_h {
    ($delim:expr, $failures:expr) => {{
        numbers_list_fix_width!(u16, c"%hu", $delim, 5, c"hu", check_ushort, $failures);
        numbers_list_fix_width!(i16, c"%hd", $delim, 6, c"hd", check_short, $failures);
        numbers_list_fix_width!(i16, c"%hd", $delim, 6, c"hi", check_short, $failures);
        numbers_list_fix_width!(u16, c"%hx", $delim, 4, c"hx", check_ushort, $failures);
        numbers_list_fix_width!(u16, c"0x%hx", $delim, 6, c"hx", check_ushort, $failures);
        numbers_list_fix_width!(i16, c"0x%hx", $delim, 6, c"hi", check_short, $failures);
    }};
}
macro_rules! fw_typemax_hh {
    ($delim:expr, $failures:expr) => {{
        numbers_list_fix_width!(u8, c"%hhu", $delim, 3, c"hhu", check_uchar, $failures);
        numbers_list_fix_width!(i8, c"%hhd", $delim, 4, c"hhd", check_char, $failures);
        numbers_list_fix_width!(i8, c"%hhd", $delim, 4, c"hhi", check_char, $failures);
        numbers_list_fix_width!(u8, c"%hhx", $delim, 2, c"hhx", check_uchar, $failures);
        numbers_list_fix_width!(u8, c"0x%hhx", $delim, 4, c"hhx", check_uchar, $failures);
        numbers_list_fix_width!(i8, c"0x%hhx", $delim, 4, c"hhi", check_char, $failures);
    }};
}

/// upstream numbers_list_field_width_typemax — flattened delimiter loop.
unsafe fn numbers_list_field_width_typemax_body(failures: *mut u32) {
    for delim in NUMBER_DELIMITERS.iter() {
        let d = delim.as_ptr();
        fw_typemax_ll!(d, failures);
        fw_typemax_l!(d, failures);
        fw_typemax_d!(d, failures);
        fw_typemax_h!(d, failures);
        fw_typemax_hh!(d, failures);
    }
}

macro_rules! vw_ll {
    ($delim:expr, $failures:expr) => {{
        numbers_list_val_width!(u64, c"%llu", $delim, c"llu", check_ull, $failures);
        numbers_list_val_width!(i64, c"%lld", $delim, c"lld", check_ll, $failures);
        numbers_list_val_width!(i64, c"%lld", $delim, c"lli", check_ll, $failures);
        numbers_list_val_width!(u64, c"%llx", $delim, c"llx", check_ull, $failures);
        numbers_list_val_width!(u64, c"0x%llx", $delim, c"llx", check_ull, $failures);
        numbers_list_val_width!(i64, c"0x%llx", $delim, c"lli", check_ll, $failures);
    }};
}
macro_rules! vw_l {
    ($delim:expr, $failures:expr) => {{
        numbers_list_val_width!(u64, c"%lu", $delim, c"lu", check_ulong, $failures);
        numbers_list_val_width!(i64, c"%ld", $delim, c"ld", check_long, $failures);
        numbers_list_val_width!(i64, c"%ld", $delim, c"li", check_long, $failures);
        numbers_list_val_width!(u64, c"%lx", $delim, c"lx", check_ulong, $failures);
        numbers_list_val_width!(u64, c"0x%lx", $delim, c"lx", check_ulong, $failures);
        numbers_list_val_width!(i64, c"0x%lx", $delim, c"li", check_long, $failures);
    }};
}
macro_rules! vw_d {
    ($delim:expr, $failures:expr) => {{
        numbers_list_val_width!(u32, c"%u", $delim, c"u", check_uint, $failures);
        numbers_list_val_width!(i32, c"%d", $delim, c"d", check_int, $failures);
        numbers_list_val_width!(i32, c"%d", $delim, c"i", check_int, $failures);
        numbers_list_val_width!(u32, c"%x", $delim, c"x", check_uint, $failures);
        numbers_list_val_width!(u32, c"0x%x", $delim, c"x", check_uint, $failures);
        numbers_list_val_width!(i32, c"0x%x", $delim, c"i", check_int, $failures);
    }};
}
macro_rules! vw_h {
    ($delim:expr, $failures:expr) => {{
        numbers_list_val_width!(u16, c"%hu", $delim, c"hu", check_ushort, $failures);
        numbers_list_val_width!(i16, c"%hd", $delim, c"hd", check_short, $failures);
        numbers_list_val_width!(i16, c"%hd", $delim, c"hi", check_short, $failures);
        numbers_list_val_width!(u16, c"%hx", $delim, c"hx", check_ushort, $failures);
        numbers_list_val_width!(u16, c"0x%hx", $delim, c"hx", check_ushort, $failures);
        numbers_list_val_width!(i16, c"0x%hx", $delim, c"hi", check_short, $failures);
    }};
}
macro_rules! vw_hh {
    ($delim:expr, $failures:expr) => {{
        numbers_list_val_width!(u8, c"%hhu", $delim, c"hhu", check_uchar, $failures);
        numbers_list_val_width!(i8, c"%hhd", $delim, c"hhd", check_char, $failures);
        numbers_list_val_width!(i8, c"%hhd", $delim, c"hhi", check_char, $failures);
        numbers_list_val_width!(u8, c"%hhx", $delim, c"hhx", check_uchar, $failures);
        numbers_list_val_width!(u8, c"0x%hhx", $delim, c"hhx", check_uchar, $failures);
        numbers_list_val_width!(i8, c"0x%hhx", $delim, c"hhi", check_char, $failures);
    }};
}

/// upstream numbers_list_field_width_val_width — flattened delimiter loop.
unsafe fn numbers_list_field_width_val_width_body(failures: *mut u32) {
    for delim in NUMBER_DELIMITERS.iter() {
        let d = delim.as_ptr();
        vw_ll!(d, failures);
        vw_l!(d, failures);
        vw_d!(d, failures);
        vw_h!(d, failures);
        vw_hh!(d, failures);
    }
}

/// upstream numbers_slice — empty-delimiter continuous-digit slicing.
unsafe fn numbers_slice_body(failures: *mut u32) {
    let d = c"".as_ptr();
    vw_ll!(d, failures);
    vw_l!(d, failures);
    vw_d!(d, failures);
    vw_h!(d, failures);
    vw_hh!(d, failures);
}

// ---------- numbers_prefix_overflow — upstream exact ----------
//
// test_number_prefix(T, str, scan_fmt, expect0, expect1, n_args, fn):
// two output slots, direct input string, exact conversion-count checking.

macro_rules! test_number_prefix {
    ($ty:ty, $str:expr, $scan_fmt:expr, $expect0:expr, $expect1:expr, $n_args:expr, $checker:ident, $failures:expr) => {{
        unsafe {
            let expect: [$ty; 2] = [$expect0 as $ty, $expect1 as $ty];
            let mut result: [$ty; 2] = [!($expect0 as $ty), !($expect1 as $ty)];
            *$failures += scan_test(
                $checker,
                expect.as_ptr() as *const c_void,
                $str.as_ptr() as *const c_char,
                concat!($scan_fmt, "\0").as_ptr() as *const c_char,
                $n_args,
                result.as_mut_ptr(),
                result.as_mut_ptr().add(1),
            );
        }
    }};
}

/// upstream numbers_prefix_overflow — exact row transcription.
unsafe fn numbers_prefix_overflow_body(failures: *mut u32) {
    // Negative decimal with field width 1: scan quits, zero conversions.
    test_number_prefix!(i64, c"-1 1", "%1lld %lld", 0, 0, 0, check_ll, failures);
    test_number_prefix!(i64, c"-1 1", "%1ld %ld", 0, 0, 0, check_long, failures);
    test_number_prefix!(i32, c"-1 1", "%1d %d", 0, 0, 0, check_int, failures);
    test_number_prefix!(i16, c"-1 1", "%1hd %hd", 0, 0, 0, check_short, failures);
    test_number_prefix!(i8, c"-1 1", "%1hhd %hhd", 0, 0, 0, check_char, failures);

    test_number_prefix!(i64, c"-1 1", "%1lli %lli", 0, 0, 0, check_ll, failures);
    test_number_prefix!(i64, c"-1 1", "%1li %li", 0, 0, 0, check_long, failures);
    test_number_prefix!(i32, c"-1 1", "%1i %i", 0, 0, 0, check_int, failures);
    test_number_prefix!(i16, c"-1 1", "%1hi %hi", 0, 0, 0, check_short, failures);
    test_number_prefix!(i8, c"-1 1", "%1hhi %hhi", 0, 0, 0, check_char, failures);

    // 0x in width-1 field: converts 0, second scan quits at 'x'.
    test_number_prefix!(u64, c"0xA7", "%1llx%llx", 0, 0, 1, check_ull, failures);
    test_number_prefix!(u64, c"0xA7", "%1lx%lx", 0, 0, 1, check_ulong, failures);
    test_number_prefix!(u32, c"0xA7", "%1x%x", 0, 0, 1, check_uint, failures);
    test_number_prefix!(u16, c"0xA7", "%1hx%hx", 0, 0, 1, check_ushort, failures);
    test_number_prefix!(u8, c"0xA7", "%1hhx%hhx", 0, 0, 1, check_uchar, failures);
    test_number_prefix!(i64, c"0xA7", "%1lli%llx", 0, 0, 1, check_ll, failures);
    test_number_prefix!(i64, c"0xA7", "%1li%lx", 0, 0, 1, check_long, failures);
    test_number_prefix!(i32, c"0xA7", "%1i%x", 0, 0, 1, check_int, failures);
    test_number_prefix!(i16, c"0xA7", "%1hi%hx", 0, 0, 1, check_short, failures);
    test_number_prefix!(i8, c"0xA7", "%1hhi%hhx", 0, 0, 1, check_char, failures);

    // 0x in width-2 with %x: both fields convert.
    test_number_prefix!(u64, c"0xA7", "%2llx%llx", 0, 0xa7, 2, check_ull, failures);
    test_number_prefix!(u64, c"0xA7", "%2lx%lx", 0, 0xa7, 2, check_ulong, failures);
    test_number_prefix!(u32, c"0xA7", "%2x%x", 0, 0xa7, 2, check_uint, failures);
    test_number_prefix!(u16, c"0xA7", "%2hx%hx", 0, 0xa7, 2, check_ushort, failures);
    test_number_prefix!(u8, c"0xA7", "%2hhx%hhx", 0, 0xa7, 2, check_uchar, failures);

    // 0x in width-2 with %i: decimal suffix converts, hex fails.
    test_number_prefix!(i64, c"0x67", "%2lli%lli", 0, 67, 2, check_ll, failures);
    test_number_prefix!(i64, c"0x67", "%2li%li", 0, 67, 2, check_long, failures);
    test_number_prefix!(i32, c"0x67", "%2i%i", 0, 67, 2, check_int, failures);
    test_number_prefix!(i16, c"0x67", "%2hi%hi", 0, 67, 2, check_short, failures);
    test_number_prefix!(i8, c"0x67", "%2hhi%hhi", 0, 67, 2, check_char, failures);

    test_number_prefix!(i64, c"0xA7", "%2lli%lli", 0, 0, 1, check_ll, failures);
    test_number_prefix!(i64, c"0xA7", "%2li%li", 0, 0, 1, check_long, failures);
    test_number_prefix!(i32, c"0xA7", "%2i%i", 0, 0, 1, check_int, failures);
    test_number_prefix!(i16, c"0xA7", "%2hi%hi", 0, 0, 1, check_short, failures);
    test_number_prefix!(i8, c"0xA7", "%2hhi%hhi", 0, 0, 1, check_char, failures);
}

// ---------- simple_strtoxx validation — upstream exact ----------
//
// _test_simple_strtoxx: format expect into buffer, convert with the
// simple_strtoxx function, verify exact value AND exact endp position.

macro_rules! test_one_strtoxx {
    ($ty:ty, $fn:ident, $gen_fmt:expr, $expect:expr, $base:expr, $failures:expr) => {{
        unsafe {
            let expect_val: $ty = $expect as $ty;
            let tb = test_buffer();
            let len = snprintf(tb, BUF_SIZE, $gen_fmt.as_ptr(), expect_val.promote());
            let mut endp: *mut c_char = core::ptr::null_mut();
            let got = $fn(tb as *const c_char, &mut endp, $base) as $ty;
            if got != expect_val {
                *$failures += 1;
            } else if endp != tb.offset(len as isize) {
                *$failures += 1;
            }
        }
    }};
}

macro_rules! test_simple_strtoxx {
    ($ty:ty, $fn:ident, $gen_fmt:expr, $base:expr, $signed:expr, $failures:expr) => {{
        for i in 0..NUMBERS.len() {
            let v = NUMBERS[i];
            test_one_strtoxx!($ty, $fn, $gen_fmt, v, $base, $failures);
            if $signed {
                // upstream -(T)numbers[i] — cast to T first, negate in T exact
                let neg = ((v as $ty)).wrapping_neg();
                test_one_strtoxx!($ty, $fn, $gen_fmt, neg, $base, $failures);
            }
        }
    }};
}

unsafe fn test_simple_strtoull_body(failures: *mut u32) {
    test_simple_strtoxx!(u64, simple_strtoull, c"%llu", 10, false, failures);
    test_simple_strtoxx!(u64, simple_strtoull, c"%llu", 0, false, failures);
    test_simple_strtoxx!(u64, simple_strtoull, c"%llx", 16, false, failures);
    test_simple_strtoxx!(u64, simple_strtoull, c"0x%llx", 16, false, failures);
    test_simple_strtoxx!(u64, simple_strtoull, c"0x%llx", 0, false, failures);
}

unsafe fn test_simple_strtoll_body(failures: *mut u32) {
    test_simple_strtoxx!(i64, simple_strtoll, c"%lld", 10, true, failures);
    test_simple_strtoxx!(i64, simple_strtoll, c"%lld", 0, true, failures);
    test_simple_strtoxx!(i64, simple_strtoll, c"%llx", 16, true, failures);
    test_simple_strtoxx!(i64, simple_strtoll, c"0x%llx", 16, true, failures);
    test_simple_strtoxx!(i64, simple_strtoll, c"0x%llx", 0, true, failures);
}

unsafe fn test_simple_strtoul_body(failures: *mut u32) {
    test_simple_strtoxx!(u64, simple_strtoul, c"%lu", 10, false, failures);
    test_simple_strtoxx!(u64, simple_strtoul, c"%lu", 0, false, failures);
    test_simple_strtoxx!(u64, simple_strtoul, c"%lx", 16, false, failures);
    test_simple_strtoxx!(u64, simple_strtoul, c"0x%lx", 16, false, failures);
    test_simple_strtoxx!(u64, simple_strtoul, c"0x%lx", 0, false, failures);
}

unsafe fn test_simple_strtol_body(failures: *mut u32) {
    test_simple_strtoxx!(i64, simple_strtol, c"%ld", 10, true, failures);
    test_simple_strtoxx!(i64, simple_strtol, c"%ld", 0, true, failures);
    test_simple_strtoxx!(i64, simple_strtol, c"%lx", 16, true, failures);
    test_simple_strtoxx!(i64, simple_strtol, c"0x%lx", 16, true, failures);
    test_simple_strtoxx!(i64, simple_strtol, c"0x%lx", 0, true, failures);
}

// ---------- suite init composition — upstream scanf_suite_init exact ----------

unsafe fn suite_buffers_init() -> bool {
    unsafe {
        let tb = rust_helper_kzalloc(BUF_SIZE, GFP_KERNEL_VAL);
        if tb.is_null() {
            return false;
        }
        let fb = rust_helper_kzalloc(BUF_SIZE, GFP_KERNEL_VAL);
        if fb.is_null() {
            kfree(tb as *const c_void);
            return false;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!(TEST_BUFFER), tb as *mut c_char);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(FMT_BUFFER), fb as *mut c_char);
        let rs = core::ptr::addr_of_mut!(RND_STATE);
        prandom_seed_state(rs, 3141592653589793238);
        true
    }
}

// ---------- case registration — exact upstream case table ----------

/// scan-case body composition shared by the literal registrations.
fn run_case(body: unsafe fn(*mut u32)) {
    let mut failures: u32 = 0;
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(TEST_BUFFER)).is_null() {
            assert!(suite_buffers_init(), "scanf suite buffer allocation");
        }
        body(&mut failures);
    }
    assert_eq!(failures, 0);
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(scanf)]
mod tests {
    use super::run_case;
    use super::{
        numbers_simple_body, numbers_list_body, numbers_list_field_width_typemax_body,
        numbers_list_field_width_val_width_body, numbers_slice_body, numbers_prefix_overflow_body,
        test_simple_strtoull_body, test_simple_strtoll_body, test_simple_strtoul_body,
        test_simple_strtol_body,
    };

    /// upstream numbers_simple — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn numbers_simple() {
        run_case(numbers_simple_body);
    }

    /// upstream numbers_list — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn numbers_list() {
        run_case(numbers_list_body);
    }

    /// upstream numbers_list_field_width_typemax — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn numbers_list_field_width_typemax() {
        run_case(numbers_list_field_width_typemax_body);
    }

    /// upstream numbers_list_field_width_val_width — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn numbers_list_field_width_val_width() {
        run_case(numbers_list_field_width_val_width_body);
    }

    /// upstream numbers_slice — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn numbers_slice() {
        run_case(numbers_slice_body);
    }

    /// upstream numbers_prefix_overflow — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn numbers_prefix_overflow() {
        run_case(numbers_prefix_overflow_body);
    }

    /// upstream test_simple_strtoull — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn test_simple_strtoull() {
        run_case(test_simple_strtoull_body);
    }

    /// upstream test_simple_strtoll — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn test_simple_strtoll() {
        run_case(test_simple_strtoll_body);
    }

    /// upstream test_simple_strtoul — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn test_simple_strtoul() {
        run_case(test_simple_strtoul_body);
    }

    /// upstream test_simple_strtol — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn test_simple_strtol() {
        run_case(test_simple_strtol_body);
    }

}
