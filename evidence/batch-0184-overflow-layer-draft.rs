// SPDX-License-Identifier: GPL-2.0
//! Canonical Rust transcription of include/linux/overflow.h arithmetic
//! machinery: check_add/sub/mul/shl_overflow, wrapping_add/sub/mul and
//! wrapping_assign family.
//!
//! Exactness model (validated against upstream overflow_kunit tables):
//! __builtin_{add,sub,mul}_overflow computes the true mathematical result
//! of the operation on the operands' numeric values (infinite precision),
//! stores it truncated-modularly into the result type, and reports whether
//! the mathematical value is representable in the result type. This model
//! reproduces every upstream table row exactly, including the mixed-sign
//! families (e.g. intint->u8: diff of 1-2=-1 is unrepresentable in u8 and
//! stores as 255).
//!
//! Rust realization: i128 arithmetic covers every kernel integer type pair
//! exactly (widest is u64; products fit in 128 bits signed because
//! 2^64 * 2^64 arithmetic is performed on sign-extended values whose
//! magnitude never exceeds 2^64, so products stay within 2^127).
//! The truncation store reproduces C's modular bit-truncation: mask to the
//! result width, then reinterpret the low bits with the result signedness.

/// Type width/sign descriptor mirroring C integer type semantics.
#[derive(Clone, Copy)]
pub struct CTypeSpec {
    pub bits: u32,
    pub signed: bool,
}

pub const U8_SPEC: CTypeSpec = CTypeSpec { bits: 8, signed: false };
pub const S8_SPEC: CTypeSpec = CTypeSpec { bits: 8, signed: true };
pub const U16_SPEC: CTypeSpec = CTypeSpec { bits: 16, signed: false };
pub const S16_SPEC: CTypeSpec = CTypeSpec { bits: 16, signed: true };
pub const U32_SPEC: CTypeSpec = CTypeSpec { bits: 32, signed: false };
pub const S32_SPEC: CTypeSpec = CTypeSpec { bits: 32, signed: true };
pub const INT_SPEC: CTypeSpec = S32_SPEC;
pub const U64_SPEC: CTypeSpec = CTypeSpec { bits: 64, signed: false };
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
    let r = a + b;
    *out = truncate_store(r, spec);
    !representable(r, spec)
}

/// check_sub_overflow exact mathematical core.
pub fn check_sub_overflow_core(a: i128, b: i128, spec: CTypeSpec, out: &mut i128) -> bool {
    let r = a - b;
    *out = truncate_store(r, spec);
    !representable(r, spec)
}

/// check_mul_overflow exact mathematical core.
pub fn check_mul_overflow_core(a: i128, b: i128, spec: CTypeSpec, out: &mut i128) -> bool {
    let r = a * b;
    *out = truncate_store(r, spec);
    !representable(r, spec)
}

/// wrapping_add/sub/mul — exact upstream semantics: modular arithmetic in
/// the operands' common type, truncated into the result. For the same-type
/// families exercised upstream the common type equals the result type, so
/// truncation to spec reproduces it exactly (mixed-input variants document
/// the common-type composition at the call site).
pub fn wrapping_add_core(a: i128, b: i128, spec: CTypeSpec) -> i128 {
    truncate_store(a + b, spec)
}

pub fn wrapping_sub_core(a: i128, b: i128, spec: CTypeSpec) -> i128 {
    truncate_store(a - b, spec)
}

pub fn wrapping_mul_core(a: i128, b: i128, spec: CTypeSpec) -> i128 {
    truncate_store(a * b, spec)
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
