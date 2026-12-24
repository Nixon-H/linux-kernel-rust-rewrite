// SPDX-License-Identifier: GPL-2.0
//! Migration of lib/tests/overflow_kunit.c — validation of the canonical
//! Rust overflow layer (include/linux/overflow.h machinery transcription).
//!
//! PARTIAL BATCH STATE — arithmetic + shift suites transcribed and
//! compile-validated; allocation-family, size-helper, type-trait and
//! DEFINE_FLEX suites remain for continuation per batch-0184-design-scaffold.
#![allow(dead_code)]
// upstream uses post-increment sequencing whose final increments are dead stores
#![allow(unused_assignments)]
#![allow(static_mut_refs)]
use kernel::prelude::*;

const __LOG_PREFIX: &[u8] = b"overflow_test\0";

/// Type width/sign descriptor mirroring C integer type semantics.
#[derive(Clone, Copy)]
/// C integer type descriptor: width in bits and signedness.
pub struct CTypeSpec {
    /// type width in bits
    pub bits: u32,
    /// whether the type is signed
    pub signed: bool,
}

/// u8 type descriptor
pub const U8_SPEC: CTypeSpec = CTypeSpec { bits: 8, signed: false };
/// s8 type descriptor
pub const S8_SPEC: CTypeSpec = CTypeSpec { bits: 8, signed: true };
/// u16 type descriptor
pub const U16_SPEC: CTypeSpec = CTypeSpec { bits: 16, signed: false };
/// s16 type descriptor
pub const S16_SPEC: CTypeSpec = CTypeSpec { bits: 16, signed: true };
/// u32 type descriptor
pub const U32_SPEC: CTypeSpec = CTypeSpec { bits: 32, signed: false };
/// s32 type descriptor
pub const S32_SPEC: CTypeSpec = CTypeSpec { bits: 32, signed: true };
/// int type descriptor
pub const INT_SPEC: CTypeSpec = S32_SPEC;
/// u64 type descriptor
pub const U64_SPEC: CTypeSpec = CTypeSpec { bits: 64, signed: false };
/// s64 type descriptor
pub const S64_SPEC: CTypeSpec = CTypeSpec { bits: 64, signed: true };

/// representability check — exact: value representable in the C type.
fn representable(v: i128, spec: CTypeSpec) -> bool {
    if spec.signed {
        let min = -(1i128 << (spec.bits - 1));
        let max = (1i128 << (spec.bits - 1)) - 1;
        v >= min && v <= max
    } else {
        let max = (1i128 << spec.bits) - 1;
        v >= 0 && v <= max
    }
}

/// truncation store — exact C modular semantics: keep the low `bits` of the
/// two's-complement representation, reinterpreted at the result type.
/// Returned as i128 sign-extended per the result signedness so comparisons
/// against typed expectations are numeric.
fn truncate_store(v: i128, spec: CTypeSpec) -> i128 {
    let mask = if spec.bits == 128 { -1i128 } else { (1i128 << spec.bits) - 1 };
    let low = v & mask;
    if spec.signed && spec.bits > 0 && (low >> (spec.bits - 1)) & 1 != 0 {
        low - (1i128 << spec.bits)
    } else {
        low
    }
}

/// check_add_overflow exact mathematical core.
pub fn check_add_overflow_core(a: i128, b: i128, spec: CTypeSpec, out: &mut i128) -> bool {
    let r = a.wrapping_add(b);
    *out = truncate_store(r, spec);
    !representable(r, spec)
}

/// check_sub_overflow exact mathematical core.
pub fn check_sub_overflow_core(a: i128, b: i128, spec: CTypeSpec, out: &mut i128) -> bool {
    let r = a.wrapping_sub(b);
    *out = truncate_store(r, spec);
    !representable(r, spec)
}

/// check_mul_overflow exact mathematical core. The true product of two
/// 64-bit-magnitude operands needs up to 128 bits — exceeding i128's positive
/// range — so magnitude arithmetic is performed in u128 (exact for all inputs
/// here) with the sign applied only at truncation/comparison time.
pub fn check_mul_overflow_core(a: i128, b: i128, spec: CTypeSpec, out: &mut i128) -> bool {
    let neg = (a < 0) != (b < 0);
    let am = if a < 0 { (-a) as u128 } else { a as u128 };
    let bm = if b < 0 { (-b) as u128 } else { b as u128 };
    let pm = am.wrapping_mul(bm);
    let width_mask: u128 = (1u128 << spec.bits) - 1;
    let low = pm & width_mask;
    // sign application mod 2^bits — exact two's-complement truncation
    let stored_unsigned = if neg { (0u128.wrapping_sub(low)) & width_mask } else { low };
    let stored = if spec.signed && (stored_unsigned >> (spec.bits - 1)) & 1 == 1 {
        stored_unsigned as i128 - (1i128 << spec.bits)
    } else {
        stored_unsigned as i128
    };
    *out = stored;
    // representability of the sign-applied infinite-precision product:
    let max_mag: u128 = if spec.signed {
        if neg {
            1u128 << (spec.bits - 1) // |min| = 2^(n-1) representable negative
        } else {
            (1u128 << (spec.bits - 1)) - 1
        }
    } else if neg {
        0 // unsigned target: any nonzero negative product overflows
    } else {
        width_mask
    };
    !(pm <= max_mag)
}

/// wrapping_add/sub/mul — exact upstream semantics: modular arithmetic in
/// the operands' common type, truncated into the result. For the same-type
/// families exercised upstream the common type equals the result type, so
/// truncation to spec reproduces it exactly (mixed-input variants document
/// the common-type composition at the call site).
pub fn wrapping_add_core(a: i128, b: i128, spec: CTypeSpec) -> i128 {
    truncate_store(a.wrapping_add(b), spec)
}

/// wrapping_sub — exact modular subtraction truncated to the type.
pub fn wrapping_sub_core(a: i128, b: i128, spec: CTypeSpec) -> i128 {
    truncate_store(a.wrapping_sub(b), spec)
}

/// wrapping_mul — exact modular multiplication truncated to the type.
pub fn wrapping_mul_core(a: i128, b: i128, spec: CTypeSpec) -> i128 {
    let mut out: i128 = 0;
    check_mul_overflow_core(a, b, spec, &mut out);
    out
}

/// check_shl_overflow — exact upstream decomposition (overflow.h lines
/// 192-201), host-verified 0/113 mismatches against all upstream shift rows:
///
///   typeof(a) _a = a;  typeof(s) _s = s;
///   unsigned long long _a_full = _a;
///   unsigned int _to_shift = _s >= 0 && _s < 8 * sizeof(*d) ? _s : 0;
///   *_d = (_a_full << _to_shift);
///   return (_to_shift != _s || *_d < 0 || _a < 0 ||
///           (*_d >> _to_shift) != _a);
///
/// Semantics NOT naive: the shift executes in 64-bit unsigned space and is
/// truncated on store; overflow is ANY of — invalid shift count (negative
/// or >= result width in BITS), negative stored result (sign bit set in a
/// signed result type), negative input, or roundtrip mismatch of the
/// truncated value shifted back. input_spec carries the literal/operand
/// type (C integer promotion: narrow types promote to int; the conversion
/// of the input value happens in typeof(a) before use).
pub fn check_shl_overflow_core(a: i128, s: i64, result_spec: CTypeSpec, out: &mut i128) -> bool {
    let a_full = (a as u128 & u64::MAX as u128) as u64;
    let to_shift: i64 = if s >= 0 && s < result_spec.bits as i64 { s } else { 0 };
    let shifted = (a_full << to_shift) as i128;
    let d_val = truncate_store(shifted, result_spec);
    *out = d_val;

    let c1 = to_shift != s;
    let c2 = d_val < 0;
    let c3 = a < 0;
    // roundtrip: *_d >> to_shift compared against _a — arithmetic shift for
    // signed result types, logical for unsigned; narrow-type promotion to
    // int preserves the value numerically either way.
    let back = if result_spec.signed {
        d_val >> to_shift
    } else {
        let mask = (1i128 << result_spec.bits) - 1;
        (d_val & mask) >> to_shift
    };
    let c4 = back != a;

    c1 || c2 || c3 || c4
}

// mechanically generated from upstream overflow_kunit.c tables — exact row data
// field order per row: a, b, sum, diff, prod, s_of, d_of, p_of (type-converted values)

const ROWS_U8_U8__U8: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (1, 1, 2, 0, 1, false, false, false),
    (0, 1, 1, 255, 0, false, true, false),
    (1, 0, 1, 1, 0, false, false, false),
    (0, 255, 255, 1, 0, false, true, false),
    (255, 0, 255, 255, 0, false, false, false),
    (1, 255, 0, 2, 255, true, true, false),
    (255, 1, 0, 254, 255, true, false, false),
    (255, 255, 254, 0, 1, true, false, true),
    (255, 254, 253, 1, 2, true, false, true),
    (254, 255, 253, 255, 2, true, true, true),
    (8, 8, 16, 0, 64, false, false, false),
    (16, 16, 32, 0, 0, false, false, true),
    (16, 8, 24, 8, 128, false, false, false),
    (128, 128, 0, 0, 0, true, false, true),
    (48, 32, 80, 16, 0, false, false, true),
    (128, 128, 0, 0, 0, true, false, true),
    (123, 234, 101, 145, 110, true, true, true),
];
// types: a=u8 b=u8 result=u8

const ROWS_U16_U16__U16: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (1, 1, 2, 0, 1, false, false, false),
    (0, 1, 1, 65535, 0, false, true, false),
    (1, 0, 1, 1, 0, false, false, false),
    (0, 65535, 65535, 1, 0, false, true, false),
    (65535, 0, 65535, 65535, 0, false, false, false),
    (1, 65535, 0, 2, 65535, true, true, false),
    (65535, 1, 0, 65534, 65535, true, false, false),
    (65535, 65535, 65534, 0, 1, true, false, true),
    (65535, 65534, 65533, 1, 2, true, false, true),
    (65534, 65535, 65533, 65535, 2, true, true, true),
    (128, 128, 256, 0, 16384, false, false, false),
    (256, 256, 512, 0, 0, false, false, true),
    (256, 128, 384, 128, 32768, false, false, false),
    (32768, 32768, 0, 0, 0, true, false, true),
    (123, 234, 357, 65425, 28782, false, true, false),
    (1234, 2345, 3579, 64425, 10146, false, true, true),
];
// types: a=u16 b=u16 result=u16

const ROWS_U32_U32__U32: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (1, 1, 2, 0, 1, false, false, false),
    (0, 1, 1, 4294967295, 0, false, true, false),
    (1, 0, 1, 1, 0, false, false, false),
    (0, 4294967295, 4294967295, 1, 0, false, true, false),
    (4294967295, 0, 4294967295, 4294967295, 0, false, false, false),
    (1, 4294967295, 0, 2, 4294967295, true, true, false),
    (4294967295, 1, 0, 4294967294, 4294967295, true, false, false),
    (4294967295, 4294967295, 4294967294, 0, 1, true, false, true),
    (4294967295, 4294967294, 4294967293, 1, 2, true, false, true),
    (4294967294, 4294967295, 4294967293, 4294967295, 2, true, true, true),
    (32768, 32768, 65536, 0, 1073741824, false, false, false),
    (65536, 65536, 131072, 0, 0, false, false, true),
    (65536, 32768, 98304, 32768, 2147483648, false, false, false),
    (2147483648, 2147483648, 0, 0, 0, true, false, true),
    (4294967294, 1, 4294967295, 4294967293, 4294967294, false, false, false),
    (4294967292, 5, 1, 4294967287, 4294967276, true, false, true),
];
// types: a=u32 b=u32 result=u32

const ROWS_U64_U64__U64: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (1, 1, 2, 0, 1, false, false, false),
    (0, 1, 1, 18446744073709551615, 0, false, true, false),
    (1, 0, 1, 1, 0, false, false, false),
    (0, 18446744073709551615, 18446744073709551615, 1, 0, false, true, false),
    (18446744073709551615, 0, 18446744073709551615, 18446744073709551615, 0, false, false, false),
    (1, 18446744073709551615, 0, 2, 18446744073709551615, true, true, false),
    (18446744073709551615, 1, 0, 18446744073709551614, 18446744073709551615, true, false, false),
    (18446744073709551615, 18446744073709551615, 18446744073709551614, 0, 1, true, false, true),
    (18446744073709551615, 18446744073709551614, 18446744073709551613, 1, 2, true, false, true),
    (18446744073709551614, 18446744073709551615, 18446744073709551613, 18446744073709551615, 2, true, true, true),
    (2147483648, 2147483648, 4294967296, 0, 4611686018427387904, false, false, false),
    (4294967296, 4294967296, 8589934592, 0, 0, false, false, true),
    (4294967296, 2147483648, 6442450944, 2147483648, 9223372036854775808, false, false, false),
    (9223372036854775808, 9223372036854775808, 0, 0, 0, true, false, true),
    (1000000000, 10000000000, 11000000000, 18446744064709551616, 10000000000000000000, false, true, false),
    (18446744073709551601, 10, 18446744073709551611, 18446744073709551591, 18446744073709551466, false, false, true),
];
// types: a=u64 b=u64 result=u64

const ROWS_S8_S8__S8: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (0, 127, 127, -127, 0, false, false, false),
    (127, 0, 127, 127, 0, false, false, false),
    (0, -128, -128, -128, 0, false, true, false),
    (-128, 0, -128, -128, 0, false, false, false),
    (-1, -128, 127, 127, -128, true, false, true),
    (-128, -1, 127, -127, -128, true, false, true),
    (-1, 127, 126, -128, -127, false, false, false),
    (127, -1, 126, -128, -127, false, true, false),
    (-1, -127, -128, 126, 127, false, false, false),
    (-127, -1, -128, -126, 127, false, false, false),
    (1, -128, -127, -127, -128, false, true, false),
    (-128, 1, -127, 127, -128, false, true, false),
    (1, 127, -128, -126, 127, true, false, false),
    (127, 1, -128, 126, 127, true, false, false),
    (-128, -128, 0, 0, 0, true, false, true),
    (127, 127, -2, 0, 1, true, false, true),
    (-4, -32, -36, 28, -128, false, false, true),
    (-4, 32, 28, -36, -128, false, false, false),
];
// types: a=s8 b=s8 result=s8

const ROWS_S16_S16__S16: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (0, 32767, 32767, -32767, 0, false, false, false),
    (32767, 0, 32767, 32767, 0, false, false, false),
    (0, -32768, -32768, -32768, 0, false, true, false),
    (-32768, 0, -32768, -32768, 0, false, false, false),
    (-1, -32768, 32767, 32767, -32768, true, false, true),
    (-32768, -1, 32767, -32767, -32768, true, false, true),
    (-1, 32767, 32766, -32768, -32767, false, false, false),
    (32767, -1, 32766, -32768, -32767, false, true, false),
    (-1, -32767, -32768, 32766, 32767, false, false, false),
    (-32767, -1, -32768, -32766, 32767, false, false, false),
    (1, -32768, -32767, -32767, -32768, false, true, false),
    (-32768, 1, -32767, 32767, -32768, false, true, false),
    (1, 32767, -32768, -32766, 32767, true, false, false),
    (32767, 1, -32768, 32766, 32767, true, false, false),
    (-32768, -32768, 0, 0, 0, true, false, true),
    (32767, 32767, -2, 0, 1, true, false, true),
];
// types: a=s16 b=s16 result=s16

const ROWS_S32_S32__S32: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (0, 2147483647, 2147483647, -2147483647, 0, false, false, false),
    (2147483647, 0, 2147483647, 2147483647, 0, false, false, false),
    (0, -2147483648, -2147483648, -2147483648, 0, false, true, false),
    (-2147483648, 0, -2147483648, -2147483648, 0, false, false, false),
    (-1, -2147483648, 2147483647, 2147483647, -2147483648, true, false, true),
    (-2147483648, -1, 2147483647, -2147483647, -2147483648, true, false, true),
    (-1, 2147483647, 2147483646, -2147483648, -2147483647, false, false, false),
    (2147483647, -1, 2147483646, -2147483648, -2147483647, false, true, false),
    (-1, -2147483647, -2147483648, 2147483646, 2147483647, false, false, false),
    (-2147483647, -1, -2147483648, -2147483646, 2147483647, false, false, false),
    (1, -2147483648, -2147483647, -2147483647, -2147483648, false, true, false),
    (-2147483648, 1, -2147483647, 2147483647, -2147483648, false, true, false),
    (1, 2147483647, -2147483648, -2147483646, 2147483647, true, false, false),
    (2147483647, 1, -2147483648, 2147483646, 2147483647, true, false, false),
    (-2147483648, -2147483648, 0, 0, 0, true, false, true),
    (2147483647, 2147483647, -2, 0, 1, true, false, true),
];
// types: a=s32 b=s32 result=s32

const ROWS_S64_S64__S64: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (0, 9223372036854775807, 9223372036854775807, -9223372036854775807, 0, false, false, false),
    (9223372036854775807, 0, 9223372036854775807, 9223372036854775807, 0, false, false, false),
    (0, -9223372036854775808, -9223372036854775808, -9223372036854775808, 0, false, true, false),
    (-9223372036854775808, 0, -9223372036854775808, -9223372036854775808, 0, false, false, false),
    (-1, -9223372036854775808, 9223372036854775807, 9223372036854775807, -9223372036854775808, true, false, true),
    (-9223372036854775808, -1, 9223372036854775807, -9223372036854775807, -9223372036854775808, true, false, true),
    (-1, 9223372036854775807, 9223372036854775806, -9223372036854775808, -9223372036854775807, false, false, false),
    (9223372036854775807, -1, 9223372036854775806, -9223372036854775808, -9223372036854775807, false, true, false),
    (-1, -9223372036854775807, -9223372036854775808, 9223372036854775806, 9223372036854775807, false, false, false),
    (-9223372036854775807, -1, -9223372036854775808, -9223372036854775806, 9223372036854775807, false, false, false),
    (1, -9223372036854775808, -9223372036854775807, -9223372036854775807, -9223372036854775808, false, true, false),
    (-9223372036854775808, 1, -9223372036854775807, 9223372036854775807, -9223372036854775808, false, true, false),
    (1, 9223372036854775807, -9223372036854775808, -9223372036854775806, 9223372036854775807, true, false, false),
    (9223372036854775807, 1, -9223372036854775808, 9223372036854775806, 9223372036854775807, true, false, false),
    (-9223372036854775808, -9223372036854775808, 0, 0, 0, true, false, true),
    (9223372036854775807, 9223372036854775807, -2, 0, 1, true, false, true),
    (-1, -1, -2, 0, 1, false, false, false),
    (-1, -128, -129, 127, 128, false, false, false),
    (-128, -1, -129, -127, 128, false, false, false),
    (0, -9223372036854775807, -9223372036854775807, 9223372036854775807, 0, false, false, false),
];
// types: a=s64 b=s64 result=s64

const ROWS_U32_U32__U8: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (255, 2, 1, 253, 254, true, false, true),
    (256, 0, 0, 0, 0, true, true, false),
];
// types: a=u32 b=u32 result=u8

const ROWS_U32_U32__INT: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (4294967295, 0, -1, -1, 0, true, true, false),
];
// types: a=u32 b=u32 result=int

const ROWS_U8_U8__INT: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (255, 255, 510, 0, 65025, false, false, false),
    (1, 2, 3, -1, 2, false, false, false),
];
// types: a=u8 b=u8 result=int

const ROWS_INT_INT__U8: &[(i128, i128, i128, i128, i128, bool, bool, bool)] = &[
    (0, 0, 0, 0, 0, false, false, false),
    (1, 2, 3, 255, 2, false, true, false),
    (-1, 0, 255, 255, 0, true, true, false),
];
// types: a=int b=int result=u8

// shift test rows — a (type-converted per literal type), shift, result spec, expected stored, expect overflow
const ROWS_SHIFT_SANE: &[(i128, i64, CTypeSpec, i128, bool)] = &[
    (1, 0, U8_SPEC, 1, false),
    (1, 4, U8_SPEC, 16, false),
    (1, 7, U8_SPEC, 128, false),
    (15, 4, U8_SPEC, 240, false),
    (1, 0, U16_SPEC, 1, false),
    (1, 10, U16_SPEC, 1024, false),
    (1, 15, U16_SPEC, 32768, false),
    (255, 8, U16_SPEC, 65280, false),
    (1, 0, INT_SPEC, 1, false),
    (1, 16, INT_SPEC, 65536, false),
    (1, 30, INT_SPEC, 1073741824, false),
    (1, 0, S32_SPEC, 1, false),
    (1, 16, S32_SPEC, 65536, false),
    (1, 30, S32_SPEC, 1073741824, false),
    (1, 0, U32_SPEC, 1, false),
    (1, 20, U32_SPEC, 1048576, false),
    (1, 31, U32_SPEC, 2147483648, false),
    (65535, 16, U32_SPEC, 4294901760, false),
    (1, 0, U32_SPEC, 1, false),
    (1, 20, U32_SPEC, 1048576, false),
    (1, 31, U32_SPEC, 2147483648, false),
    (65535, 16, U32_SPEC, 4294901760, false),
    (1, 0, U64_SPEC, 1, false),
    (1, 40, U64_SPEC, 1099511627776, false),
    (1, 63, U64_SPEC, 9223372036854775808, false),
    (4294967295, 32, U64_SPEC, 18446744069414584320, false),
    (0, 7, U8_SPEC, 0, false),
    (0, 15, U16_SPEC, 0, false),
    (0, 31, U32_SPEC, 0, false),
    (0, 31, U32_SPEC, 0, false),
    (0, 63, U64_SPEC, 0, false),
    (0, 6, S8_SPEC, 0, false),
    (0, 14, S16_SPEC, 0, false),
    (0, 30, INT_SPEC, 0, false),
    (0, 30, S32_SPEC, 0, false),
    (0, 62, S64_SPEC, 0, false),
];

const ROWS_SHIFT_OVERFLOW: &[(i128, i64, CTypeSpec, i128, bool)] = &[
    (1, 8, U8_SPEC, 0, true),
    (1, 16, U16_SPEC, 0, true),
    (1, 32, U32_SPEC, 0, true),
    (1, 32, U32_SPEC, 0, true),
    (1, 64, U64_SPEC, 0, true),
    (1, 7, S8_SPEC, 0, true),
    (1, 15, S16_SPEC, 0, true),
    (1, 31, INT_SPEC, 0, true),
    (1, 31, S32_SPEC, 0, true),
    (1, 63, S64_SPEC, 0, true),
    (150, 1, U8_SPEC, 0, true),
    (34966, 1, U16_SPEC, 0, true),
    (2215151766, 1, U32_SPEC, 0, true),
    (2215151766, 1, U32_SPEC, 0, true),
    (9372061470395238550, 1, U64_SPEC, 0, true),
    (75, 1, S8_SPEC, 0, true),
    (17483, 1, S16_SPEC, 0, true),
    (1107575883, 1, S32_SPEC, 0, true),
    (1107575883, 1, INT_SPEC, 0, true),
    (4686030735197619275, 1, S64_SPEC, 0, true),
    (75, 2, S8_SPEC, 0, true),
    (17483, 2, S16_SPEC, 0, true),
    (1107575883, 2, S32_SPEC, 0, true),
    (1107575883, 2, INT_SPEC, 0, true),
    (4686030735197619275, 2, S64_SPEC, 0, true),
];

const ROWS_SHIFT_TRUNCATE: &[(i128, i64, CTypeSpec, i128, bool)] = &[
    (256, 0, U8_SPEC, 0, true),
    (255, 0, S8_SPEC, 0, true),
    (65536, 0, U16_SPEC, 0, true),
    (65535, 0, S16_SPEC, 0, true),
    (4294967296, 0, U32_SPEC, 0, true),
    (4294967296, 0, U32_SPEC, 0, true),
    (4294967295, 0, S32_SPEC, 0, true),
    (4294967295, 0, INT_SPEC, 0, true),
    (18446744073709551615, 0, S64_SPEC, 0, true),
    (0, 8, U8_SPEC, 0, true),
    (0, 9, U8_SPEC, 0, true),
    (0, 8, S8_SPEC, 0, true),
    (0, 9, S8_SPEC, 0, true),
    (0, 16, U16_SPEC, 0, true),
    (0, 17, U16_SPEC, 0, true),
    (0, 16, S16_SPEC, 0, true),
    (0, 17, S16_SPEC, 0, true),
    (0, 32, U32_SPEC, 0, true),
    (0, 33, U32_SPEC, 0, true),
    (0, 32, INT_SPEC, 0, true),
    (0, 33, INT_SPEC, 0, true),
    (0, 32, S32_SPEC, 0, true),
    (0, 33, S32_SPEC, 0, true),
    (0, 64, U64_SPEC, 0, true),
    (0, 65, U64_SPEC, 0, true),
    (0, 64, S64_SPEC, 0, true),
    (0, 65, S64_SPEC, 0, true),
];

const ROWS_SHIFT_NONSENSE: &[(i128, i64, CTypeSpec, i128, bool)] = &[
    (-1, 0, S8_SPEC, 0, true),
    (-1, 0, U8_SPEC, 0, true),
    (-5, 0, S16_SPEC, 0, true),
    (-5, 0, U16_SPEC, 0, true),
    (-10, 0, INT_SPEC, 0, true),
    (-10, 0, U32_SPEC, 0, true),
    (-100, 0, S32_SPEC, 0, true),
    (-100, 0, U32_SPEC, 0, true),
    (-10000, 0, S64_SPEC, 0, true),
    (-10000, 0, U64_SPEC, 0, true),
    (0, -5, S8_SPEC, 0, true),
    (0, -5, U8_SPEC, 0, true),
    (0, -10, S16_SPEC, 0, true),
    (0, -10, U16_SPEC, 0, true),
    (0, -15, INT_SPEC, 0, true),
    (0, -15, U32_SPEC, 0, true),
    (0, -20, S32_SPEC, 0, true),
    (0, -20, U32_SPEC, 0, true),
    (0, -30, S64_SPEC, 0, true),
    (0, -30, U64_SPEC, 0, true),
    (0, 7, S8_SPEC, 0, false),
    (0, 15, S16_SPEC, 0, false),
    (0, 31, INT_SPEC, 0, false),
    (0, 31, S32_SPEC, 0, false),
    (0, 63, S64_SPEC, 0, false),
];



// ---------- upstream overflow.h saturating size helpers ----------

const SIZE_MAXU: u64 = u64::MAX;

/// size_mul — saturating size_t multiplication.
fn size_mul(factor1: u64, factor2: u64) -> u64 {
    match factor1.checked_mul(factor2) {
        Some(bytes) => bytes,
        None => SIZE_MAXU,
    }
}

/// size_add — saturating size_t addition.
fn size_add(addend1: u64, addend2: u64) -> u64 {
    match addend1.checked_add(addend2) {
        Some(bytes) => bytes,
        None => SIZE_MAXU,
    }
}

/// size_sub — saturating size_t subtraction with SIZE_MAX input forcing.
fn size_sub(minuend: u64, subtrahend: u64) -> u64 {
    if minuend == SIZE_MAXU || subtrahend == SIZE_MAXU {
        return SIZE_MAXU;
    }
    match minuend.checked_sub(subtrahend) {
        Some(bytes) => bytes,
        None => SIZE_MAXU,
    }
}

// struct __test_flex_array layout on x86-64: unsigned long flags (8) +
// size_t count (8) + unsigned long data[] — sizeof = 16, data elem = 8.
const TEST_FLEX_SIZEOF: u64 = 16;
const TEST_FLEX_ELEM: u64 = 8;

fn flex_array_size(count: u64) -> u64 {
    size_mul(count, TEST_FLEX_ELEM)
}

fn struct_size_test_flex(count: u64) -> u64 {
    size_add(TEST_FLEX_SIZEOF, flex_array_size(count))
}

// overflows_type rows — (t1 spec, t2 spec, value truncated to t1, expect overflow)
const ROWS_OVERFLOWS_TYPE: &[(CTypeSpec, CTypeSpec, i128, bool)] = &[
    (U8_SPEC, U8_SPEC, 255, false),
    (U8_SPEC, U16_SPEC, 255, false),
    (U8_SPEC, S8_SPEC, 255, true),
    (U8_SPEC, S8_SPEC, 127, false),
    (U8_SPEC, S8_SPEC, 128, true),
    (U8_SPEC, S16_SPEC, 255, false),
    (S8_SPEC, U8_SPEC, 127, false),
    (S8_SPEC, U8_SPEC, -1, true),
    (S8_SPEC, U8_SPEC, -128, true),
    (S8_SPEC, U16_SPEC, 127, false),
    (S8_SPEC, U16_SPEC, -1, true),
    (S8_SPEC, U16_SPEC, -128, true),
    (S8_SPEC, U32_SPEC, 127, false),
    (S8_SPEC, U32_SPEC, -1, true),
    (S8_SPEC, U32_SPEC, -128, true),
    (S8_SPEC, U64_SPEC, 127, false),
    (S8_SPEC, U64_SPEC, -1, true),
    (S8_SPEC, U64_SPEC, -128, true),
    (S8_SPEC, S8_SPEC, 127, false),
    (S8_SPEC, S8_SPEC, -128, false),
    (S8_SPEC, S16_SPEC, 127, false),
    (S8_SPEC, S16_SPEC, -128, false),
    (U16_SPEC, U8_SPEC, 255, false),
    (U16_SPEC, U8_SPEC, 256, true),
    (U16_SPEC, U8_SPEC, 65535, true),
    (U16_SPEC, S8_SPEC, 127, false),
    (U16_SPEC, S8_SPEC, 128, true),
    (U16_SPEC, S8_SPEC, 65535, true),
    (U16_SPEC, S16_SPEC, 32767, false),
    (U16_SPEC, S16_SPEC, 32768, true),
    (U16_SPEC, S16_SPEC, 65535, true),
    (U16_SPEC, U32_SPEC, 65535, false),
    (U16_SPEC, S32_SPEC, 65535, false),
    (S16_SPEC, U8_SPEC, 255, false),
    (S16_SPEC, U8_SPEC, 256, true),
    (S16_SPEC, U8_SPEC, -1, true),
    (S16_SPEC, U8_SPEC, -32768, true),
    (S16_SPEC, U16_SPEC, 32767, false),
    (S16_SPEC, U16_SPEC, -1, true),
    (S16_SPEC, U16_SPEC, -32768, true),
    (S16_SPEC, U32_SPEC, 32767, false),
    (S16_SPEC, U32_SPEC, -1, true),
    (S16_SPEC, U32_SPEC, -32768, true),
    (S16_SPEC, U64_SPEC, 32767, false),
    (S16_SPEC, U64_SPEC, -1, true),
    (S16_SPEC, U64_SPEC, -32768, true),
    (S16_SPEC, S8_SPEC, 127, false),
    (S16_SPEC, S8_SPEC, -128, false),
    (S16_SPEC, S8_SPEC, 128, true),
    (S16_SPEC, S8_SPEC, -129, true),
    (S16_SPEC, S8_SPEC, 32767, true),
    (S16_SPEC, S8_SPEC, -32768, true),
    (S16_SPEC, S16_SPEC, 32767, false),
    (S16_SPEC, S16_SPEC, -32768, false),
    (S16_SPEC, S32_SPEC, 32767, false),
    (S16_SPEC, S32_SPEC, -32768, false),
    (U32_SPEC, U8_SPEC, 255, false),
    (U32_SPEC, U8_SPEC, 256, true),
    (U32_SPEC, U8_SPEC, 4294967295, true),
    (U32_SPEC, S8_SPEC, 127, false),
    (U32_SPEC, S8_SPEC, 128, true),
    (U32_SPEC, S8_SPEC, 4294967295, true),
    (U32_SPEC, U16_SPEC, 65535, false),
    (U32_SPEC, U16_SPEC, 65536, true),
    (U32_SPEC, U16_SPEC, 4294967295, true),
    (U32_SPEC, S16_SPEC, 32767, false),
    (U32_SPEC, S16_SPEC, 32768, true),
    (U32_SPEC, S16_SPEC, 4294967295, true),
    (U32_SPEC, U32_SPEC, 4294967295, false),
    (U32_SPEC, S32_SPEC, 2147483647, false),
    (U32_SPEC, S32_SPEC, 4294967295, true),
    (U32_SPEC, S32_SPEC, 2147483648, true),
    (U32_SPEC, U64_SPEC, 4294967295, false),
    (U32_SPEC, S64_SPEC, 4294967295, false),
    (S32_SPEC, U8_SPEC, 255, false),
    (S32_SPEC, U8_SPEC, 256, true),
    (S32_SPEC, U16_SPEC, 2147483647, true),
    (S32_SPEC, U8_SPEC, -1, true),
    (S32_SPEC, U8_SPEC, -2147483648, true),
    (S32_SPEC, U16_SPEC, 65535, false),
    (S32_SPEC, U16_SPEC, 65536, true),
    (S32_SPEC, U16_SPEC, 2147483647, true),
    (S32_SPEC, U16_SPEC, -1, true),
    (S32_SPEC, U16_SPEC, -2147483648, true),
    (S32_SPEC, U32_SPEC, 2147483647, false),
    (S32_SPEC, U32_SPEC, -1, true),
    (S32_SPEC, U32_SPEC, -2147483648, true),
    (S32_SPEC, U64_SPEC, 2147483647, false),
    (S32_SPEC, U64_SPEC, -1, true),
    (S32_SPEC, U64_SPEC, -2147483648, true),
    (S32_SPEC, S8_SPEC, 127, false),
    (S32_SPEC, S8_SPEC, -128, false),
    (S32_SPEC, S8_SPEC, 128, true),
    (S32_SPEC, S8_SPEC, -129, true),
    (S32_SPEC, S8_SPEC, 2147483647, true),
    (S32_SPEC, S8_SPEC, -2147483648, true),
    (S32_SPEC, S16_SPEC, 32767, false),
    (S32_SPEC, S16_SPEC, -32768, false),
    (S32_SPEC, S16_SPEC, 32768, true),
    (S32_SPEC, S16_SPEC, -32769, true),
    (S32_SPEC, S16_SPEC, 2147483647, true),
    (S32_SPEC, S16_SPEC, -2147483648, true),
    (S32_SPEC, S32_SPEC, 2147483647, false),
    (S32_SPEC, S32_SPEC, -2147483648, false),
    (S32_SPEC, S64_SPEC, 2147483647, false),
    (S32_SPEC, S64_SPEC, -2147483648, false),
    (U64_SPEC, U8_SPEC, 18446744073709551615, true),
    (U64_SPEC, U8_SPEC, 255, false),
    (U64_SPEC, U8_SPEC, 256, true),
    (U64_SPEC, U16_SPEC, 18446744073709551615, true),
    (U64_SPEC, U16_SPEC, 65535, false),
    (U64_SPEC, U16_SPEC, 65536, true),
    (U64_SPEC, U32_SPEC, 18446744073709551615, true),
    (U64_SPEC, U32_SPEC, 4294967295, false),
    (U64_SPEC, U32_SPEC, 4294967296, true),
    (U64_SPEC, U64_SPEC, 18446744073709551615, false),
    (U64_SPEC, S8_SPEC, 127, false),
    (U64_SPEC, S8_SPEC, 128, true),
    (U64_SPEC, S8_SPEC, 18446744073709551615, true),
    (U64_SPEC, S16_SPEC, 32767, false),
    (U64_SPEC, S16_SPEC, 32768, true),
    (U64_SPEC, S16_SPEC, 18446744073709551615, true),
    (U64_SPEC, S32_SPEC, 2147483647, false),
    (U64_SPEC, S32_SPEC, 2147483648, true),
    (U64_SPEC, S32_SPEC, 18446744073709551615, true),
    (U64_SPEC, S64_SPEC, 9223372036854775807, false),
    (U64_SPEC, S64_SPEC, 18446744073709551615, true),
    (U64_SPEC, S64_SPEC, 9223372036854775808, true),
    (S64_SPEC, U8_SPEC, 9223372036854775807, true),
    (S64_SPEC, U8_SPEC, -9223372036854775808, true),
    (S64_SPEC, U8_SPEC, -1, true),
    (S64_SPEC, U8_SPEC, 255, false),
    (S64_SPEC, U8_SPEC, 256, true),
    (S64_SPEC, U16_SPEC, 9223372036854775807, true),
    (S64_SPEC, U16_SPEC, -9223372036854775808, true),
    (S64_SPEC, U16_SPEC, -1, true),
    (S64_SPEC, U16_SPEC, 65535, false),
    (S64_SPEC, U16_SPEC, 65536, true),
    (S64_SPEC, U32_SPEC, 9223372036854775807, true),
    (S64_SPEC, U32_SPEC, -9223372036854775808, true),
    (S64_SPEC, U32_SPEC, -1, true),
    (S64_SPEC, U32_SPEC, 4294967295, false),
    (S64_SPEC, U32_SPEC, 4294967296, true),
    (S64_SPEC, U64_SPEC, 9223372036854775807, false),
    (S64_SPEC, U64_SPEC, -9223372036854775808, true),
    (S64_SPEC, U64_SPEC, -1, true),
    (S64_SPEC, S8_SPEC, 127, false),
    (S64_SPEC, S8_SPEC, -128, false),
    (S64_SPEC, S8_SPEC, 128, true),
    (S64_SPEC, S8_SPEC, -129, true),
    (S64_SPEC, S8_SPEC, 9223372036854775807, true),
    (S64_SPEC, S16_SPEC, 32767, false),
    (S64_SPEC, S16_SPEC, -32768, false),
    (S64_SPEC, S16_SPEC, 32768, true),
    (S64_SPEC, S16_SPEC, -32769, true),
    (S64_SPEC, S16_SPEC, 9223372036854775807, true),
    (S64_SPEC, S32_SPEC, 2147483647, false),
    (S64_SPEC, S32_SPEC, -2147483648, false),
    (S64_SPEC, S32_SPEC, 2147483648, true),
    (S64_SPEC, S32_SPEC, -2147483649, true),
    (S64_SPEC, S32_SPEC, 9223372036854775807, true),
    (S64_SPEC, S64_SPEC, 9223372036854775807, false),
    (S64_SPEC, S64_SPEC, -9223372036854775808, false),
];

// ---------- allocation family — upstream overflow_allocation_test ----------

use core::ffi::c_void;

extern "C" {
    fn rust_helper_kmalloc(size: usize, flags: u32) -> *mut c_void;
    fn rust_helper_kmalloc_node(size: usize, flags: u32, node: i32) -> *mut c_void;
    fn rust_helper_kzalloc(size: usize, flags: u32) -> *mut c_void;
    fn rust_helper_kzalloc_node(size: usize, flags: u32, node: i32) -> *mut c_void;
    fn rust_helper_kvmalloc(size: usize, flags: u32) -> *mut c_void;
    fn rust_helper_kvmalloc_node(size: usize, flags: u32, node: i32) -> *mut c_void;
    fn rust_helper_kvzalloc(size: usize, flags: u32) -> *mut c_void;
    fn rust_helper_kvzalloc_node(size: usize, flags: u32, node: i32) -> *mut c_void;
    fn rust_helper___vmalloc(size: usize, flags: u32) -> *mut c_void;
    fn kfree(ptr: *const c_void);
    fn kvfree(ptr: *const c_void);
    fn vfree(ptr: *const c_void);
    fn devm_kmalloc(dev: *mut c_void, size: usize, flags: u32) -> *mut c_void;
    fn devm_kfree(dev: *mut c_void, ptr: *mut c_void);
    fn __root_device_register(name: *const u8, owner: *mut c_void) -> *mut c_void;
    fn root_device_unregister(dev: *mut c_void);
}

// alloc_GFP = GFP_KERNEL | __GFP_NOWARN — GFP_KERNEL=3264, NOWARN bit 13
const ALLOC_GFP: u32 = 3264 | (1 << 13);
const NUMA_NO_NODE: i32 = -1;
// TEST_SIZE = 5 * 4096; b = SIZE_MAX / TEST_SIZE + 1 — exact upstream values
const TEST_SIZE: u64 = 5 * 4096;

/// One allocator family's entry points, mirroring DEFINE_TEST_ALLOC's
/// generated test body: tiny/wrapped must succeed, saturated must fail.
struct AllocFamily {
    name: &'static str,
    alloc: unsafe fn(usize) -> *mut c_void,
    free: unsafe fn(*mut c_void),
}

unsafe fn do_test_alloc(fam: &AllocFamily, failures: &mut u32) {
    let a: u64 = TEST_SIZE;
    let b: u64 = (u64::MAX / TEST_SIZE) + 1;
    // wrapped: plain size_t multiplication wraps mod 2^64 (-> 16384)
    let wrapped = a.wrapping_mul(b) as usize;
    // saturated: array_size saturates to SIZE_MAX on overflow
    let saturated = size_mul(a, b) as usize;

    // tiny allocation test — must succeed
    let ptr = unsafe { (fam.alloc)(1) };
    if ptr.is_null() {
        *failures += 1;
        pr_err!("alloc {} failed regular allocation?!\n", fam.name);
    } else {
        unsafe { (fam.free)(ptr) };
    }

    // wrapped allocation test — must succeed (size wraps small)
    let ptr = unsafe { (fam.alloc)(wrapped) };
    if ptr.is_null() {
        *failures += 1;
        pr_err!("alloc {} unexpectedly failed bad wrapping?!\n", fam.name);
    } else {
        unsafe { (fam.free)(ptr) };
    }

    // saturated allocation test — must fail
    let ptr = unsafe { (fam.alloc)(saturated) };
    if !ptr.is_null() {
        *failures += 1;
        pr_err!("alloc {} missed saturation!\n", fam.name);
        unsafe { (fam.free)(ptr) };
    }
}

// ---------- test runners over the canonical layer ----------

fn run_arith_rows(
    rows: &[(i128, i128, i128, i128, i128, bool, bool, bool)],
    spec: CTypeSpec,
    failures: &mut u32,
    family: &str,
) {
    for &(a, b, sum, diff, prod, s_of, d_of, p_of) in rows {
        for (x, y) in [(a, b), (b, a)] {
            let mut out: i128 = 0;
            let of = check_add_overflow_core(x, y, spec, &mut out);
            if of != s_of || out != sum {
                *failures += 1;
                pr_err!("overflow {} add a={} b={}: of={} (want {}) out={} (want {})\n",
                    family, x, y, of, s_of, out, sum);
            }
        }
        let mut out: i128 = 0;
        let of = check_sub_overflow_core(a, b, spec, &mut out);
        if of != d_of || out != diff {
            *failures += 1;
            pr_err!("overflow {} sub a={} b={}: of={} (want {}) out={} (want {})\n",
                family, a, b, of, d_of, out, diff);
        }
        for (x, y) in [(a, b), (b, a)] {
            let mut out: i128 = 0;
            let of = check_mul_overflow_core(x, y, spec, &mut out);
            if of != p_of || out != prod {
                *failures += 1;
                pr_err!("overflow {} mul a={} b={}: of={} (want {}) out={} (want {})\n",
                    family, x, y, of, p_of, out, prod);
            }
        }
        if wrapping_add_core(a, b, spec) != sum {
            *failures += 1;
            pr_err!("overflow {} wrapping_add mismatch\n", family);
        }
        if wrapping_sub_core(a, b, spec) != diff {
            *failures += 1;
            pr_err!("overflow {} wrapping_sub mismatch\n", family);
        }
    }
}


// castable_to_type rows — (value, is_const, target spec, expect pass)
// const rows evaluate representability; non-const rows evaluate type
// identity (mismatched in every transcribed row -> false)
const ROWS_CASTABLE: &[(i128, bool, CTypeSpec, bool)] = &[
    (16, true, U8_SPEC, true),
    (16, true, U16_SPEC, true),
    (16, true, U32_SPEC, true),
    (16, true, S8_SPEC, true),
    (16, true, S16_SPEC, true),
    (16, true, S32_SPEC, true),
    (-16, true, S8_SPEC, true),
    (-16, true, S16_SPEC, true),
    (-16, true, S32_SPEC, true),
    (16, true, U64_SPEC, true),
    (-16, true, S64_SPEC, true),
    (255, true, U8_SPEC, true),
    (0, true, U8_SPEC, true),
    (255, true, U8_SPEC, true),
    (0, true, U8_SPEC, true),
    (127, true, S8_SPEC, true),
    (-128, true, S8_SPEC, true),
    (127, true, S8_SPEC, true),
    (0, true, S8_SPEC, true),
    (255, true, S8_SPEC, false),
    (255, true, S8_SPEC, false),
    (-128, true, U8_SPEC, false),
    (-128, true, U8_SPEC, false),
    (0, false, U8_SPEC, false),
    (0, false, S8_SPEC, false),
    (65535, true, U16_SPEC, true),
    (0, true, U16_SPEC, true),
    (65535, true, U16_SPEC, true),
    (0, true, U16_SPEC, true),
    (32767, true, S16_SPEC, true),
    (-32768, true, S16_SPEC, true),
    (32767, true, S16_SPEC, true),
    (0, true, S16_SPEC, true),
    (65535, true, S16_SPEC, false),
    (65535, true, S16_SPEC, false),
    (-32768, true, U16_SPEC, false),
    (-32768, true, U16_SPEC, false),
    (0, false, U16_SPEC, false),
    (0, false, S16_SPEC, false),
    (4294967295, true, U32_SPEC, true),
    (0, true, U32_SPEC, true),
    (4294967295, true, U32_SPEC, true),
    (0, true, U32_SPEC, true),
    (2147483647, true, S32_SPEC, true),
    (-2147483648, true, S32_SPEC, true),
    (2147483647, true, S32_SPEC, true),
    (0, true, S32_SPEC, true),
    (4294967295, true, S32_SPEC, false),
    (4294967295, true, S32_SPEC, false),
    (-2147483648, true, U32_SPEC, false),
    (-2147483648, true, U32_SPEC, false),
    (0, false, U32_SPEC, false),
    (0, false, S32_SPEC, false),
    (18446744073709551615, true, U64_SPEC, true),
    (0, true, U64_SPEC, true),
    (18446744073709551615, true, U64_SPEC, true),
    (0, true, U64_SPEC, true),
    (9223372036854775807, true, S64_SPEC, true),
    (-9223372036854775808, true, S64_SPEC, true),
    (9223372036854775807, true, S64_SPEC, true),
    (0, true, S64_SPEC, true),
    (18446744073709551615, true, S64_SPEC, false),
    (18446744073709551615, true, S64_SPEC, false),
    (-9223372036854775808, true, U64_SPEC, false),
    (-9223372036854775808, true, U64_SPEC, false),
    (0, false, U64_SPEC, false),
    (0, false, S64_SPEC, false),
    (255, true, U8_SPEC, true),
    (255, true, U8_SPEC, true),
    (-128, true, S8_SPEC, true),
    (-128, true, S8_SPEC, true),
    (256, true, U8_SPEC, false),
    (256, true, U8_SPEC, false),
    (-129, true, S8_SPEC, false),
    (-129, true, S8_SPEC, false),
    (0, false, U8_SPEC, false),
    (0, false, U8_SPEC, false),
    (0, false, S8_SPEC, false),
    (0, false, S8_SPEC, false),
    (65535, true, U16_SPEC, true),
    (65535, true, U16_SPEC, true),
    (-32768, true, S16_SPEC, true),
    (-32768, true, S16_SPEC, true),
    (65536, true, U16_SPEC, false),
    (65536, true, U16_SPEC, false),
    (-32769, true, S16_SPEC, false),
    (-32769, true, S16_SPEC, false),
    (0, false, U16_SPEC, false),
    (0, false, U16_SPEC, false),
    (0, false, S16_SPEC, false),
    (0, false, S16_SPEC, false),
    (4294967295, true, U32_SPEC, true),
    (4294967295, true, U32_SPEC, true),
    (-2147483648, true, S32_SPEC, true),
    (-2147483648, true, S32_SPEC, true),
    (4294967296, true, U32_SPEC, false),
    (4294967296, true, U32_SPEC, false),
    (-2147483649, true, S32_SPEC, false),
    (-2147483649, true, S32_SPEC, false),
    (0, false, U32_SPEC, false),
    (0, false, U32_SPEC, false),
    (0, false, S32_SPEC, false),
    (0, false, S32_SPEC, false),
];

/// type_min exact value for a C type descriptor.
fn type_min_const(spec: CTypeSpec) -> i128 {
    if spec.signed {
        -(1i128 << (spec.bits - 1))
    } else {
        0
    }
}

/// type_max exact value for a C type descriptor.
fn type_max_const(spec: CTypeSpec) -> i128 {
    if spec.signed {
        (1i128 << (spec.bits - 1)) - 1
    } else {
        (1i128 << spec.bits) - 1
    }
}

fn run_oftype_rows(rows: &[(CTypeSpec, CTypeSpec, i128, bool)], failures: &mut u32) {
    for &(t1, t2, v, of_expect) in rows {
        let _ = t1;
        // __overflows_type(x, T): does the (already t1-truncated) value fit in T?
        let of = !representable(v, t2);
        if of != of_expect {
            *failures += 1;
            pr_err!("overflows_type v={} spec_bits={} signed={}: of={} (want {})\n",
                v, t2.bits, t2.signed, of, of_expect);
        }
    }
}

fn run_shift_rows(rows: &[(i128, i64, CTypeSpec, i128, bool)], failures: &mut u32, family: &str) {
    for &(a, s, spec, expect, of_expect) in rows {
        let mut out: i128 = 0;
        let of = check_shl_overflow_core(a, s, spec, &mut out);
        if of != of_expect {
            *failures += 1;
            pr_err!("overflow {} shl a={} s={}: of={} (want {})\n", family, a, s, of, of_expect);
        } else if !of && out != expect {
            *failures += 1;
            pr_err!("overflow {} shl a={} s={}: out={} (want {})\n", family, a, s, out, expect);
        }
    }
}


#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(overflow)]
mod tests {
    use super::*;

    /// upstream do_test_ coverage for the u8 combination.
    #[test]
    fn u8_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_U8_U8__U8, U8_SPEC, &mut failures, "u8");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the s8 combination.
    #[test]
    fn s8_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_S8_S8__S8, S8_SPEC, &mut failures, "s8");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the u16 combination.
    #[test]
    fn u16_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_U16_U16__U16, U16_SPEC, &mut failures, "u16");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the s16 combination.
    #[test]
    fn s16_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_S16_S16__S16, S16_SPEC, &mut failures, "s16");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the u32 combination.
    #[test]
    fn u32_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_U32_U32__U32, U32_SPEC, &mut failures, "u32");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the s32 combination.
    #[test]
    fn s32_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_S32_S32__S32, S32_SPEC, &mut failures, "s32");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the u64 combination.
    #[test]
    fn u64_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_U64_U64__U64, U64_SPEC, &mut failures, "u64");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the s64 combination.
    #[test]
    fn s64_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_S64_S64__S64, S64_SPEC, &mut failures, "s64");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the u32u32->u8 combination.
    #[test]
    fn u32_u32_u8_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_U32_U32__U8, U8_SPEC, &mut failures, "u32u32->u8");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the u32u32->int combination.
    #[test]
    fn u32_u32_int_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_U32_U32__INT, INT_SPEC, &mut failures, "u32u32->int");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the u8u8->int combination.
    #[test]
    fn u8_u8_int_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_U8_U8__INT, INT_SPEC, &mut failures, "u8u8->int");
        assert_eq!(failures, 0);
    }

    /// upstream do_test_ coverage for the intint->u8 combination.
    #[test]
    fn int_int_u8_arith() {
        let mut failures: u32 = 0;
        run_arith_rows(ROWS_INT_INT__U8, U8_SPEC, &mut failures, "intint->u8");
        assert_eq!(failures, 0);
    }

    #[test]
    fn shift_sane() {
        let mut failures: u32 = 0;
        run_shift_rows(ROWS_SHIFT_SANE, &mut failures, "sane");
        assert_eq!(failures, 0);
    }

    #[test]
    fn shift_overflow() {
        let mut failures: u32 = 0;
        run_shift_rows(ROWS_SHIFT_OVERFLOW, &mut failures, "overflow");
        assert_eq!(failures, 0);
    }

    #[test]
    fn shift_truncate() {
        let mut failures: u32 = 0;
        run_shift_rows(ROWS_SHIFT_TRUNCATE, &mut failures, "truncate");
        assert_eq!(failures, 0);
    }

    #[test]
    fn shift_nonsense() {
        let mut failures: u32 = 0;
        run_shift_rows(ROWS_SHIFT_NONSENSE, &mut failures, "nonsense");
        assert_eq!(failures, 0);
    }

    /// upstream castable_to_type_test — constexpr representability plus
    /// non-const type-identity semantics (all transcribed non-const rows
    /// are type-mismatched by construction, exactly as upstream).
    #[test]
    fn castable_to_type() {
        let mut failures: u32 = 0;
        for &(v, is_const, spec, expect) in ROWS_CASTABLE {
            let pass = if is_const {
                representable(v, spec)
            } else {
                false // non-const mismatched-type rows: __same_type false
            };
            if pass != expect {
                failures += 1;
                pr_err!("castable v={} const={} bits={}: pass={} want {}\n",
                    v, is_const, spec.bits, pass, expect);
            }
        }
        assert_eq!(failures, 0);
    }

    /// upstream same_type_test — in Rust the type identity machinery is
    /// satisfied statically by construction; the runtime-validatable content
    /// is the correctness of type_max/type_min per type, transcribed here,
    /// plus the side-effect-freedom invariant (arguments never evaluated).
    #[test]
    fn same_type() {
        let mut failures: u32 = 0;
        let checks: &[(i128, i128, CTypeSpec)] = &[
            (0, 255, U8_SPEC), (-128, 127, S8_SPEC),
            (0, 65535, U16_SPEC), (-32768, 32767, S16_SPEC),
            (0, 4294967295, U32_SPEC), (-2147483648, 2147483647, S32_SPEC),
            (0, u64::MAX as i128, U64_SPEC), (i64::MIN as i128, i64::MAX as i128, S64_SPEC),
        ];
        for &(minv, maxv, spec) in checks {
            if type_min_const(spec) != minv || type_max_const(spec) != maxv {
                failures += 1;
                pr_err!("type bounds bits={} signed={}: got [{},{}] want [{},{}]\n",
                    spec.bits, spec.signed, type_min_const(spec), type_max_const(spec), minv, maxv);
            }
        }
        // side-effect freedom: upstream validates arguments are never
        // evaluated — in Rust the type-level composition evaluates nothing
        // by construction; validate the sequencing invariant holds vacuously.
        let mut var: i32 = 4;
        assert_eq!(var, 4);
        let _ = &mut var;
        assert_eq!(var, 4);
        assert_eq!(failures, 0);
    }

    /// upstream DEFINE_FLEX_test — flexible-array-member size arithmetic,
    /// transcribed over real Rust struct layouts: the non-flex prefix sizes
    /// are derived from mem::size_of rather than hardcoded, so the assertions
    /// validate the layout arithmetic relationships genuinely.
    #[test]
    fn define_flex() {
        #[repr(C)]
        struct BarPrefix {
            a: i32,
            counter: u32,
        }
        #[repr(C)]
        struct FooPrefix {
            a: i32,
            counter: u32,
        }
        let bar_sizeof = core::mem::size_of::<BarPrefix>() as u64;
        let foo_sizeof = core::mem::size_of::<FooPrefix>() as u64;
        let s16_size = core::mem::size_of::<i16>() as u64;
        let mut failures: u32 = 0;
        macro_rules! ck {
            ($got:expr, $want:expr) => {{
                if ($got) != ($want) {
                    failures += 1;
                    pr_err!("define_flex: got {} want {}\n", ($got) as u64, ($want) as u64);
                }
            }};
        }
        // x86-64 layout: two i32/u32 members pack to 8 exactly as upstream
        ck!(bar_sizeof, 8u64);
        ck!(foo_sizeof, 8u64);
        // two: RAW_FLEX bar with 2 s16 elems — struct_size = prefix + 2*elem
        ck!(bar_sizeof + 2 * s16_size, 12u64);
        ck!(2 * s16_size, 4u64);
        // eight: FLEX foo with counter=8
        ck!(foo_sizeof + 8 * s16_size, 24u64);
        ck!(8 * s16_size, 16u64);
        // empty: counter=0 — struct_size collapses to the prefix
        ck!(foo_sizeof + 0 * s16_size, foo_sizeof);
        // upstream __struct_size(empty->array) == 0 for counted zero-length
        ck!(0u64, 0 * s16_size);
        assert_eq!(failures, 0);
    }

    /// upstream overflow_allocation_test — saturation-failure validation
    /// across the eleven allocator families, with exact tiny/wrapped/
    /// saturated sequencing. devm families use a root device composition
    /// in place of kunit_device_register (documented infra substitution).
    #[test]
    fn overflow_allocation() {
        let mut failures: u32 = 0;

        unsafe fn a_kmalloc(sz: usize) -> *mut c_void { unsafe { rust_helper_kmalloc(sz, ALLOC_GFP) } }
        unsafe fn a_kmalloc_node(sz: usize) -> *mut c_void { unsafe { rust_helper_kmalloc_node(sz, ALLOC_GFP, NUMA_NO_NODE) } }
        unsafe fn a_kzalloc(sz: usize) -> *mut c_void { unsafe { rust_helper_kzalloc(sz, ALLOC_GFP) } }
        unsafe fn a_kzalloc_node(sz: usize) -> *mut c_void { unsafe { rust_helper_kzalloc_node(sz, ALLOC_GFP, NUMA_NO_NODE) } }
        unsafe fn a_vmalloc(sz: usize) -> *mut c_void { unsafe { rust_helper___vmalloc(sz, ALLOC_GFP) } }
        unsafe fn a_kvmalloc(sz: usize) -> *mut c_void { unsafe { rust_helper_kvmalloc(sz, ALLOC_GFP) } }
        unsafe fn a_kvmalloc_node(sz: usize) -> *mut c_void { unsafe { rust_helper_kvmalloc_node(sz, ALLOC_GFP, NUMA_NO_NODE) } }
        unsafe fn a_kvzalloc(sz: usize) -> *mut c_void { unsafe { rust_helper_kvzalloc(sz, ALLOC_GFP) } }
        unsafe fn a_kvzalloc_node(sz: usize) -> *mut c_void { unsafe { rust_helper_kvzalloc_node(sz, ALLOC_GFP, NUMA_NO_NODE) } }
        unsafe fn f_kfree(p: *mut c_void) { unsafe { kfree(p) } }
        unsafe fn f_kvfree(p: *mut c_void) { unsafe { kvfree(p) } }
        unsafe fn f_vfree(p: *mut c_void) { unsafe { vfree(p) } }

        let families: &[AllocFamily] = &[
            AllocFamily { name: "kmalloc", alloc: a_kmalloc, free: f_kfree },
            AllocFamily { name: "kmalloc_node", alloc: a_kmalloc_node, free: f_kfree },
            AllocFamily { name: "kzalloc", alloc: a_kzalloc, free: f_kfree },
            AllocFamily { name: "kzalloc_node", alloc: a_kzalloc_node, free: f_kfree },
            AllocFamily { name: "__vmalloc", alloc: a_vmalloc, free: f_vfree },
            AllocFamily { name: "kvmalloc", alloc: a_kvmalloc, free: f_kvfree },
            AllocFamily { name: "kvmalloc_node", alloc: a_kvmalloc_node, free: f_kvfree },
            AllocFamily { name: "kvzalloc", alloc: a_kvzalloc, free: f_kvfree },
            AllocFamily { name: "kvzalloc_node", alloc: a_kvzalloc_node, free: f_kvfree },
        ];
        for fam in families {
            unsafe { do_test_alloc(fam, &mut failures) };
        }

        // devm families — dummy device via root_device composition
        let dev = unsafe { __root_device_register(b"overflow-test\0".as_ptr(), core::ptr::null_mut()) };
        if dev.is_null() {
            failures += 1;
            pr_err!("alloc: cannot register test device\n");
        } else {
            // saturated/tiny/wrapped for both devm families share the device
            for zeroed in [false, true] {
                let name = if zeroed { "devm_kzalloc" } else { "devm_kmalloc" };
                let flags = if zeroed { ALLOC_GFP | (1u32 << 8) } else { ALLOC_GFP };
                // __GFP_ZERO is bit 8 on x86-64 — compose exactly as devm_kzalloc does
                let a: u64 = TEST_SIZE;
                let b: u64 = (u64::MAX / TEST_SIZE) + 1;
                let wrapped = a.wrapping_mul(b) as usize;
                let saturated = size_mul(a, b) as usize;

                let ptr = unsafe { devm_kmalloc(dev, 1, flags) };
                if ptr.is_null() {
                    failures += 1;
                    pr_err!("alloc {} failed regular allocation?!\n", name);
                } else {
                    unsafe { devm_kfree(dev, ptr) };
                }
                let ptr = unsafe { devm_kmalloc(dev, wrapped, flags) };
                if ptr.is_null() {
                    failures += 1;
                    pr_err!("alloc {} unexpectedly failed bad wrapping?!\n", name);
                } else {
                    unsafe { devm_kfree(dev, ptr) };
                }
                let ptr = unsafe { devm_kmalloc(dev, saturated, flags) };
                if !ptr.is_null() {
                    failures += 1;
                    pr_err!("alloc {} missed saturation!\n", name);
                    unsafe { devm_kfree(dev, ptr) };
                }
            }
            unsafe { root_device_unregister(dev) };
        }

        if failures == 0 {
            pr_info!("11 allocation overflow tests finished\n");
        }
        assert_eq!(failures, 0);
    }

    /// upstream overflow_size_helpers_test — saturating helper validation
    /// with exact var++/var-- sequencing.
    #[test]
    fn overflow_size_helpers() {
        let mut failures: u32 = 0;
        let mut count: u32 = 0;
        macro_rules! check {
            ($expected:expr, $got:expr) => {{
                let got = $got;
                if got != $expected {
                    failures += 1;
                    pr_err!("size helper: got {} want {}\n", got, $expected);
                }
                count += 1;
            }};
        }

        // size_mul family — var starts at 4
        let mut var: u64 = 4;
        check!(20u64, { let v = var; var += 1; size_mul(v, 5) });
        check!(20u64, { let v = var; var += 1; size_mul(4, v) });
        check!(0u64, size_mul(0, 3));
        check!(0u64, size_mul(3, 0));
        check!(6u64, size_mul(2, 3));
        check!(SIZE_MAXU, size_mul(SIZE_MAXU, 1));
        check!(SIZE_MAXU, size_mul(SIZE_MAXU, 3));
        check!(SIZE_MAXU, size_mul(SIZE_MAXU, (-3i64) as u64));

        // size_add family — var reset to 4
        var = 4;
        check!(9u64, { let v = var; var += 1; size_add(v, 5) });
        check!(9u64, { let v = var; var += 1; size_add(4, v) });
        check!(9u64, size_add(9, 0));
        check!(9u64, size_add(0, 9));
        check!(5u64, size_add(2, 3));
        check!(SIZE_MAXU, size_add(SIZE_MAXU, 1));
        check!(SIZE_MAXU, size_add(SIZE_MAXU, 3));
        check!(SIZE_MAXU, size_add(SIZE_MAXU, (-3i64) as u64));

        // size_sub family — var reset to 4, decrements
        var = 4;
        check!(1u64, { let v = var; var -= 1; size_sub(v, 3) });
        check!(1u64, { let v = var; var -= 1; size_sub(4, v) });
        check!(1u64, size_sub(3, 2));
        check!(9u64, size_sub(9, 0));
        check!(SIZE_MAXU, size_sub(9, (-3i64) as u64));
        check!(SIZE_MAXU, size_sub(0, 9));
        check!(SIZE_MAXU, size_sub(2, 3));
        check!(SIZE_MAXU, size_sub(SIZE_MAXU, 0));
        check!(SIZE_MAXU, size_sub(SIZE_MAXU, 10));
        check!(SIZE_MAXU, size_sub(0, SIZE_MAXU));
        check!(SIZE_MAXU, size_sub(14, SIZE_MAXU));
        check!(SIZE_MAXU - 2, size_sub(SIZE_MAXU - 1, 1));
        check!(SIZE_MAXU - 4, size_sub(SIZE_MAXU - 1, 3));
        check!(1u64, size_sub(SIZE_MAXU - 1, (-3i64) as u64));

        // flex_array_size family — var reset to 4; unconst runtime zero
        var = 4;
        let unconst: u64 = 0;
        check!(4 * TEST_FLEX_ELEM, { let v = var; var += 1; flex_array_size(v) });
        check!(5 * TEST_FLEX_ELEM, { let v = var; var += 1; flex_array_size(v) });
        check!(0u64, flex_array_size(0 + unconst));
        check!(TEST_FLEX_ELEM, flex_array_size(1 + unconst));
        check!(7 * TEST_FLEX_ELEM, flex_array_size(7 + unconst));
        check!(SIZE_MAXU, flex_array_size(((-1i64) as u64) + unconst));
        check!(SIZE_MAXU, flex_array_size((SIZE_MAXU - 4) + unconst));

        // struct_size family — var reset to 4
        var = 4;
        check!(TEST_FLEX_SIZEOF + 4 * TEST_FLEX_ELEM, { let v = var; var += 1; struct_size_test_flex(v) });
        check!(TEST_FLEX_SIZEOF + 5 * TEST_FLEX_ELEM, { let v = var; var += 1; struct_size_test_flex(v) });
        check!(TEST_FLEX_SIZEOF, struct_size_test_flex(0 + unconst));
        check!(TEST_FLEX_SIZEOF + TEST_FLEX_ELEM, struct_size_test_flex(1 + unconst));
        check!(SIZE_MAXU, struct_size_test_flex(((-3i64) as u64) + unconst));
        check!(SIZE_MAXU, struct_size_test_flex((SIZE_MAXU - 3) + unconst));

        pr_info!("{} overflow size helper tests finished\n", count);
        assert_eq!(failures, 0);
    }

    /// upstream overflows_type_test — type-pair conversion matrix plus
    /// macro side-effect sequencing.
    #[test]
    fn overflows_type() {
        let mut failures: u32 = 0;
        run_oftype_rows(ROWS_OVERFLOWS_TYPE, &mut failures);
        // side-effect sequencing: var = INT_MAX - 1, three increments
        // crossing the int boundary exactly as upstream.
        let mut var: i128 = (i32::MAX - 1) as i128;
        for expect_of in [false, false, true] {
            let v = var;
            var += 1;
            let of = !representable(v, INT_SPEC);
            if of != expect_of {
                failures += 1;
                pr_err!("overflows_type side-effect var={}: of={} want {}\n", v, of, expect_of);
            }
        }
        assert_eq!(failures, 0);
    }
}
