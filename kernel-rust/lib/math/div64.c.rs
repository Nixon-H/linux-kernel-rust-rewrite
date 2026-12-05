// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of `lib/math/div64.c`.
//!
//! This translation preserves the upstream C structure and semantics:
//! - 32-bit-only division helpers are emitted only for `cfg(not(CONFIG_64BIT))`.
//! - `iter_div_u64_rem` implements the upstream `__iter_div_u64_rem` loop directly.
//! - `mul_u64_add_u64_div_u64` preserves the native-128-bit and 32-bit-chunk paths,
//!   loop-count optimisation, quotient estimate, overflow handling, zero-divisor
//!   exception behavior, and `!0u64` overflow result.
//!
//! Limitations (no Rust equivalent; not faked):
//! - Upstream C uses `__weak` for `__div64_32` and `#ifndef` guards around several
//!   symbols to allow arch/header overrides. Rust has no weak-symbol or preprocessor
//!   override mechanism. This file emits the generic 32-bit implementations only;
//!   arch-override fidelity is not preserved. An architecture that provides its own
//!   `__div64_32`/`div64_*`/`iter_div_u64_rem`/`mul_u64_add_u64_div_u64` would
//!   conflict at link time.
//! - Upstream zero-divisor faults are hardware runtime exceptions (e.g. `~0UL / 0` in C).
//!   Rust integer division by zero panics/aborts instead; the fault is preserved but the
//!   trap mechanism differs.

use kernel::ffi::c_ulong;
#[cfg(not(CONFIG_64BIT))]
use kernel::ffi::c_int;
use kernel::prelude::*;

#[cfg(not(CONFIG_64BIT))]
fn do_div64_32(n: &mut u64, base: u32) -> u32 {
    // SAFETY: `n` is a valid, aligned, writable reference to a `u64`.
    // This calls the same `__div64_32` helper declared in this file, matching the
    // upstream 32-bit `div_u64_rem`/`div_u64` pattern: remainder is returned and the
    // quotient is left in `*n`.
    unsafe { __div64_32(n as *mut u64, base) }
}

#[cfg(not(CONFIG_64BIT))]
fn div_u64_rem_u32(dividend: u64, divisor: u32, remainder: &mut u32) -> u64 {
    let mut n = dividend;
    *remainder = do_div64_32(&mut n, divisor);
    n
}

#[cfg(not(CONFIG_64BIT))]
fn div_u64_u32(dividend: u64, divisor: u32) -> u64 {
    let mut n = dividend;
    let _ = do_div64_32(&mut n, divisor);
    n
}

#[cfg(not(CONFIG_64BIT))]
fn fls_u32(x: u32) -> c_int {
    if x == 0 {
        0
    } else {
        (32 - x.leading_zeros()) as c_int
    }
}

#[cfg(not(CONFIG_64BIT))]
fn abs_i32_to_u32(x: i32) -> u32 {
    if x < 0 {
        0u32.wrapping_sub(x as u32)
    } else {
        x as u32
    }
}

#[cfg(not(CONFIG_64BIT))]
fn abs_i64_to_u64(x: i64) -> u64 {
    if x < 0 {
        0u64.wrapping_sub(x as u64)
    } else {
        x as u64
    }
}

#[cfg(not(CONFIG_64BIT))]
fn div64_u64_rem_impl(dividend: u64, divisor: u64, remainder: &mut u64) -> u64 {
    let high = (divisor >> 32) as u32;
    if high == 0 {
        let mut rem32: u32 = 0;
        let quot = div_u64_rem_u32(dividend, divisor as u32, &mut rem32);
        *remainder = rem32 as u64;
        quot
    } else {
        let n = fls_u32(high) as u32;
        let mut quot = div_u64_u32(dividend >> n, (divisor >> n) as u32);

        if quot != 0 {
            quot = quot.wrapping_sub(1);
        }

        let mut rem = dividend.wrapping_sub(quot.wrapping_mul(divisor));
        if rem >= divisor {
            quot = quot.wrapping_add(1);
            rem = rem.wrapping_sub(divisor);
        }

        *remainder = rem;
        quot
    }
}

#[cfg(not(CONFIG_64BIT))]
fn div64_u64_impl(dividend: u64, divisor: u64) -> u64 {
    let high = (divisor >> 32) as u32;
    if high == 0 {
        div_u64_u32(dividend, divisor as u32)
    } else {
        let n = fls_u32(high) as u32;
        let mut quot = div_u64_u32(dividend >> n, (divisor >> n) as u32);

        if quot != 0 {
            quot = quot.wrapping_sub(1);
        }
        if dividend.wrapping_sub(quot.wrapping_mul(divisor)) >= divisor {
            quot = quot.wrapping_add(1);
        }

        quot
    }
}

/* Not needed on 64bit architectures */
#[cfg(not(CONFIG_64BIT))]
#[export]
pub unsafe extern "C" fn __div64_32(n: *mut u64, base: u32) -> u32 {
    // NOTE: Upstream C declares __div64_32 as `__weak` to allow arch-specific
    // assembly overrides (e.g. arch/powerpc/lib/div64.S). Rust has no weak-symbol
    // mechanism and no preprocessor `#ifndef __div64_32` guard. This emits a strong
    // symbol for the generic 32-bit build only; arch-override fidelity is not
    // preserved.
    //
    // SAFETY: The caller provides a valid pointer to a `u64` dividend, which this
    // function reads and updates with the quotient, matching the C ABI contract.
    let mut rem = unsafe { *n };
    let mut b = base as u64;
    let mut d: u64 = 1;
    let high = (rem >> 32) as u32;

    /* Reduce the thing a bit first */
    let mut res: u64 = 0;
    if high >= base {
        // 32-bit division only (no u64 `/`/`%` libcall on 32-bit targets).
        // If `base == 0`, this faults (Rust panic/abort), preserving upstream
        // zero-divisor fault behavior; the trap mechanism differs from C's hw trap.
        let high_div = high / base;
        res = (high_div as u64) << 32;
        rem = rem.wrapping_sub(((high_div.wrapping_mul(base)) as u64) << 32);
    }

    while (b as i64) > 0 && b < rem {
        b = b.wrapping_add(b);
        d = d.wrapping_add(d);
    }

    loop {
        if rem >= b {
            rem = rem.wrapping_sub(b);
            res = res.wrapping_add(d);
        }
        b >>= 1;
        d >>= 1;
        if d == 0 {
            break;
        }
    }

    // SAFETY: The caller provides a valid writable pointer to a `u64` for the quotient.
    unsafe {
        *n = res;
    }
    rem as u32
}
#[cfg(not(CONFIG_64BIT))]
kernel::export_c_symbol!(__div64_32);

#[cfg(not(CONFIG_64BIT))]
#[export]
pub unsafe extern "C" fn div_s64_rem(dividend: i64, divisor: i32, remainder: *mut i32) -> i64 {
    // NOTE: Upstream C guards this with `#ifndef div_s64_rem`; Rust cannot check C
    // preprocessor macros. Generic 32-bit build only.
    let mut rem_u32: u32 = 0;
    let quotient: u64;

    if dividend < 0 {
        let abs_dividend = (dividend as u64).wrapping_neg();
        let abs_divisor = abs_i32_to_u32(divisor);
        quotient = div_u64_rem_u32(abs_dividend, abs_divisor, &mut rem_u32);
        let signed_rem = (rem_u32 as i32).wrapping_neg();
        // SAFETY: The caller provides a valid writable `i32` pointer for the remainder.
        unsafe {
            *remainder = signed_rem;
        }
        if divisor > 0 {
            (quotient as i64).wrapping_neg()
        } else {
            quotient as i64
        }
    } else {
        let abs_divisor = abs_i32_to_u32(divisor);
        quotient = div_u64_rem_u32(dividend as u64, abs_divisor, &mut rem_u32);
        // SAFETY: The caller provides a valid writable `i32` pointer for the remainder.
        unsafe {
            *remainder = rem_u32 as i32;
        }
        if divisor < 0 {
            (quotient as i64).wrapping_neg()
        } else {
            quotient as i64
        }
    }
}
#[cfg(not(CONFIG_64BIT))]
kernel::export_c_symbol!(div_s64_rem);

/*
 * div64_u64_rem - unsigned 64bit divide with 64bit divisor and remainder
 * @dividend:	64bit dividend
 * @divisor:	64bit divisor
 * @remainder:  64bit remainder
 *
 * This implementation is a comparable to algorithm used by div64_u64.
 * But this operation, which includes math for calculating the remainder,
 * is kept distinct to avoid slowing down the div64_u64 operation on 32bit
 * systems.
 */
#[cfg(not(CONFIG_64BIT))]
#[export]
pub unsafe extern "C" fn div64_u64_rem(dividend: u64, divisor: u64, remainder: *mut u64) -> u64 {
    // NOTE: Upstream C guards this with `#ifndef div64_u64_rem`; Rust cannot check C
    // preprocessor macros. Generic 32-bit build only.
    let mut rem: u64 = 0;
    let quot = div64_u64_rem_impl(dividend, divisor, &mut rem);
    // SAFETY: The caller provides a valid writable `u64` pointer for the remainder.
    unsafe {
        *remainder = rem;
    }
    quot
}
#[cfg(not(CONFIG_64BIT))]
kernel::export_c_symbol!(div64_u64_rem);

/*
 * div64_u64 - unsigned 64bit divide with 64bit divisor
 * @dividend:	64bit dividend
 * @divisor:	64bit divisor
 *
 * This implementation is a modified version of the algorithm proposed
 * by the book 'Hacker's Delight'.  The original source and full proof
 * can be found here and is available for use without restriction.
 *
 * 'http://www.hackersdelight.org/hdcodetxt/divDouble.c.txt'
 */
#[cfg(not(CONFIG_64BIT))]
#[export]
pub unsafe extern "C" fn div64_u64(dividend: u64, divisor: u64) -> u64 {
    // NOTE: Upstream C guards this with `#ifndef div64_u64`; Rust cannot check C
    // preprocessor macros. Generic 32-bit build only.
    div64_u64_impl(dividend, divisor)
}
#[cfg(not(CONFIG_64BIT))]
kernel::export_c_symbol!(div64_u64);

#[cfg(not(CONFIG_64BIT))]
#[export]
pub unsafe extern "C" fn div64_s64_rem(dividend: i64, divisor: i64, remainder: *mut i64) -> i64 {
    // NOTE: Upstream C guards this with `#ifndef div64_s64_rem`; Rust cannot check C
    // preprocessor macros. Generic 32-bit build only.
    let mut rem_u64: u64 = 0;
    let quot = div64_u64_rem_impl(
        abs_i64_to_u64(dividend),
        abs_i64_to_u64(divisor),
        &mut rem_u64,
    );
    let t = dividend >> 63;
    let rem = ((rem_u64 as i64) ^ t).wrapping_sub(t);
    // SAFETY: The caller provides a valid writable `i64` pointer for the remainder.
    unsafe {
        *remainder = rem;
    }
    let t2 = (dividend ^ divisor) >> 63;
    ((quot as i64) ^ t2).wrapping_sub(t2)
}
#[cfg(not(CONFIG_64BIT))]
kernel::export_c_symbol!(div64_s64_rem);

#[cfg(not(CONFIG_64BIT))]
#[export]
pub unsafe extern "C" fn div64_s64(dividend: i64, divisor: i64) -> i64 {
    // NOTE: Upstream C guards this with `#ifndef div64_s64`; Rust cannot check C
    // preprocessor macros. Generic 32-bit build only.
    let quot = div64_u64_impl(abs_i64_to_u64(dividend), abs_i64_to_u64(divisor));
    let t = (dividend ^ divisor) >> 63;
    ((quot as i64) ^ t).wrapping_sub(t)
}
#[cfg(not(CONFIG_64BIT))]
kernel::export_c_symbol!(div64_s64);

/*
 * Iterative div/mod for use when dividend is not expected to be much
 * bigger than divisor.
 */
/// Divide a u64 by a u32, returning the quotient and storing the remainder.
#[export]
pub unsafe extern "C" fn iter_div_u64_rem(dividend: u64, divisor: u32, remainder: *mut u64) -> u32 {
    // NOTE: Upstream C guards this with `#ifndef iter_div_u64_rem`; Rust cannot check C
    // preprocessor macros. Generic build only.
    let mut dividend = dividend;
    let mut ret: u32 = 0;
    let d = divisor as u64;
    while dividend >= d {
        /* The following asm() prevents the compiler from
         * optimising this loop into a modulo operation.
         */
        dividend = core::hint::black_box(dividend);
        dividend = dividend.wrapping_sub(d);
        ret = ret.wrapping_add(1);
    }
    // SAFETY: The caller provides a valid writable `u64` pointer for the remainder.
    unsafe {
        *remainder = dividend;
    }
    ret
}
kernel::export_c_symbol!(iter_div_u64_rem);

#[cfg(CONFIG_64BIT)]
fn mul_u64_u64_add_u64(p_lo: &mut u64, a: u64, b: u64, c: u64) -> u64 {
    /* native 64x64=128 bits multiplication */
    let prod = (a as u128)
        .wrapping_mul(b as u128)
        .wrapping_add(c as u128);
    *p_lo = prod as u64;
    (prod >> 64) as u64
}

#[cfg(not(CONFIG_64BIT))]
fn mul_u32_u32(a: u32, b: u32) -> u64 {
    (a as u64).wrapping_mul(b as u64)
}

#[cfg(not(CONFIG_64BIT))]
fn add_u64_u32(a: u64, b: u32) -> u64 {
    a.wrapping_add(b as u64)
}

#[cfg(not(CONFIG_64BIT))]
fn mul_add(a: u32, b: u32, c: u32) -> u64 {
    add_u64_u32(mul_u32_u32(a, b), c)
}

#[cfg(not(CONFIG_64BIT))]
fn mul_u64_u64_add_u64(p_lo: &mut u64, a: u64, b: u64, c: u64) -> u64 {
    /* perform a 64x64=128 bits multiplication in 32bit chunks */
    let x = mul_add(a as u32, b as u32, c as u32);
    let mut y = mul_add(a as u32, (b >> 32) as u32, (c >> 32) as u32);
    y = add_u64_u32(y, (x >> 32) as u32);
    let z = mul_add((a >> 32) as u32, (b >> 32) as u32, (y >> 32) as u32);
    let y2 = mul_add((a >> 32) as u32, b as u32, y as u32);
    *p_lo = (y2 << 32).wrapping_add(x as u32 as u64);
    add_u64_u32(z, (y2 >> 32) as u32)
}

#[cfg(CONFIG_64BIT)]
const BITS_PER_ITER: u32 = 32;
#[cfg(not(CONFIG_64BIT))]
const BITS_PER_ITER: u32 = 16;

#[cfg(CONFIG_64BIT)]
fn mul_u64_long_add_u64(p_lo: &mut u64, a: u64, b: c_ulong, c: u64) -> c_ulong {
    mul_u64_u64_add_u64(p_lo, a, b as u64, c) as c_ulong
}

#[cfg(CONFIG_64BIT)]
fn add_u64_long(a: u64, b: c_ulong) -> u64 {
    a.wrapping_add(b as u64)
}

#[cfg(not(CONFIG_64BIT))]
fn mul_u64_long_add_u64(p_lo: &mut u64, a: u64, b: c_ulong, c: u64) -> c_ulong {
    let b32 = b as u32;
    let n_lo = mul_add(a as u32, b32, c as u32);
    let mut n_med = mul_add((a >> 32) as u32, b32, (c >> 32) as u32);
    n_med = add_u64_u32(n_med, (n_lo >> 32) as u32);
    *p_lo = (n_med << 32) | (n_lo as u32 as u64);
    ((n_med >> 32) as u32) as c_ulong
}

#[cfg(not(CONFIG_64BIT))]
fn add_u64_long(a: u64, b: c_ulong) -> u64 {
    add_u64_u32(a, b as u32)
}

fn div64_u64_local(dividend: u64, divisor: u64) -> u64 {
    if divisor == 0 {
        let zero: c_ulong = 0;
        let zero = core::hint::black_box(zero);
        // Intentional divide-by-zero to preserve upstream fault behavior.
        // NOTE: C triggers a hardware runtime exception via `~0UL / 0`; Rust performs
        // an integer division by zero, which panics/aborts. The trap mechanism differs,
        // but invalid-input faulting is preserved. The following return is unreachable.
        let _trap = (!0 as c_ulong) / zero;
        return !0u64;
    }
    #[cfg(not(CONFIG_64BIT))]
    {
        div64_u64_impl(dividend, divisor)
    }
    #[cfg(CONFIG_64BIT)]
    {
        dividend / divisor
    }
}

/// Multiply `a * b + c` and divide by `d`, saturating to `!0` on overflow.
#[no_mangle]
pub unsafe extern "C" fn mul_u64_add_u64_div_u64(a: u64, b: u64, c: u64, d: u64) -> u64 {
    // NOTE: Upstream C guards this with `#ifndef mul_u64_add_u64_div_u64`; Rust cannot
    // check C preprocessor macros. Generic build only.
    let mut n_lo: u64 = 0;
    let mut n_hi = mul_u64_u64_add_u64(&mut n_lo, a, b, c);

    if n_hi == 0 {
        return div64_u64_local(n_lo, d);
    }

    if n_hi >= d {
        /* trigger runtime exception if divisor is zero */
        if d == 0 {
            let zero: c_ulong = 0;
            let zero = core::hint::black_box(zero);
            // Intentional divide-by-zero to preserve upstream fault behavior.
            // NOTE: C triggers a hardware runtime exception via `~0UL / 0`; Rust
            // performs an integer division by zero, which panics/aborts. The trap
            // mechanism differs, but invalid-input faulting is preserved. The
            // following return is unreachable.
            let _trap = (!0 as c_ulong) / zero;
            return !0u64;
        }
        /* overflow: result is unrepresentable in a u64 */
        return !0u64;
    }

    /* Left align the divisor, shifting the dividend to match */
    let mut d_shifted = d;
    let d_z_hi = d_shifted.leading_zeros();
    if d_z_hi != 0 {
        d_shifted <<= d_z_hi;
        n_hi = (n_hi << d_z_hi) | (n_lo >> (64 - d_z_hi));
        n_lo <<= d_z_hi;
    }

    let mut reps: u32 = 64 / BITS_PER_ITER;
    /* Optimise loop count for small dividends */
    if ((n_hi >> 32) as u32) == 0 {
        reps -= 32 / BITS_PER_ITER;
        n_hi = (n_hi << 32) | (n_lo >> 32);
        n_lo <<= 32;
    }
    #[cfg(not(CONFIG_64BIT))]
    {
        if ((n_hi >> 48) as u32) == 0 {
            reps -= 1;
            n_hi = (n_hi << 16).wrapping_add(n_lo >> 48);
            n_lo <<= 16;
        }
    }

    /* Invert the dividend so we can use add instead of subtract. */
    n_lo = !n_lo;
    n_hi = !n_hi;

    /*
     * Get the most significant BITS_PER_ITER bits of the divisor.
     * This is used to get a low 'guestimate' of the quotient digit.
     */
    let d_msig: c_ulong = ((d_shifted >> (64 - BITS_PER_ITER)) as c_ulong).wrapping_add(1);

    /*
     * Now do a 'long division' with BITS_PER_ITER bit 'digits'.
     * The 'guess' quotient digit can be low and BITS_PER_ITER+1 bits.
     * The worst case is dividing ~0 by 0x8000 which requires two subtracts.
     */
    let mut quotient: u64 = 0;
    let mut reps_left = reps;
    while reps_left > 0 {
        reps_left -= 1;
        let mut q_digit: c_ulong =
            (((!n_hi) >> (64 - 2 * BITS_PER_ITER)) as c_ulong) / d_msig;
        /* Shift 'n' left to align with the product q_digit * d */
        let mut overflow: u32 = (n_hi >> (64 - BITS_PER_ITER)) as u32;
        n_hi = (n_hi << BITS_PER_ITER).wrapping_add(n_lo >> (64 - BITS_PER_ITER));
        n_lo <<= BITS_PER_ITER;
        /* Add product to negated divisor */
        let n_hi_old = n_hi;
        let add_overflow =
            mul_u64_long_add_u64(&mut n_hi, d_shifted, q_digit, n_hi_old);
        overflow = overflow.wrapping_add(add_overflow as u32);
        /* Adjust for the q_digit 'guestimate' being low */
        let limit = 0xffff_ffffu32 >> (32 - BITS_PER_ITER);
        while overflow < limit {
            q_digit = q_digit.wrapping_add(1);
            let new_n_hi = n_hi.wrapping_add(d_shifted);
            overflow = overflow.wrapping_add(if new_n_hi < d_shifted { 1 } else { 0 });
            n_hi = new_n_hi;
        }
        quotient = add_u64_long(quotient << BITS_PER_ITER, q_digit);
    }

    /*
     * The above only ensures the remainder doesn't overflow,
     * it can still be possible to add (aka subtract) another copy
     * of the divisor.
     */
    if n_hi.wrapping_add(d_shifted) > n_hi {
        quotient = quotient.wrapping_add(1);
    }
    quotient
}
kernel::export_c_symbol!(mul_u64_add_u64_div_u64);

#[kunit_tests(div64_rust)]
mod tests {
    use super::*;

    /// Reference 128/128 division using only shift/subtract; the kernel provides no
    /// `__udivti3` intrinsic. Test divisors are at most u64-sized, so `r << 1` cannot
    /// overflow here.
    fn div_u128_ref(n: u128, d: u128) -> u128 {
        let mut q = 0u128;
        let mut r = 0u128;
        let mut i = 128u32;
        while i > 0 {
            i -= 1;
            r = (r << 1) | ((n >> i) & 1);
            if r >= d {
                r -= d;
                q |= 1u128 << i;
            }
        }
        q
    }

    #[cfg(not(CONFIG_64BIT))]
    fn rem_u128_ref(n: u128, d: u128) -> u128 {
        n - div_u128_ref(n, d).wrapping_mul(d)
    }

    fn lcg_next(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005u64)
            .wrapping_add(1442695040888963407u64);
        *state
    }

    #[test]
    fn test_iter_div_u64_rem() {
        // Only run cases where expected quotient fits and is representable by the loop.
        // The case with divisor 1 and huge dividend would loop too long; skip it by design.
        let runnable: [(u64, u32, u32, u64); 11] = [
            (0, 1, 0, 0),
            (1, 1, 1, 0),
            (5, 2, 2, 1),
            (100, 7, 14, 2),
            (123456789u64, 1000u32, 123456u32, 789u64),
            (7, 3, 2, 1),
            (999, 10, 99, 9),
            (1024, 1024, 1, 0),
            (1023, 1024, 0, 1023),
            (u32::MAX as u64 + 1, 2, 2_147_483_648u32, 0),
            (65535, 3, 21845, 0),
        ];

        let mut i = 0usize;
        while i < runnable.len() {
            let (dividend, divisor, exp_q, exp_r) = runnable[i];
            let mut rem: u64 = 0;
            // SAFETY: `rem` is a valid writable local `u64`.
            let q = unsafe { iter_div_u64_rem(dividend, divisor, &mut rem as *mut u64) };
            assert_eq!(q, exp_q);
            assert_eq!(rem, exp_r);

            let d = divisor as u64;
            let ref_q = (dividend / d) as u32;
            let ref_r = dividend % d;
            assert_eq!(q, ref_q);
            assert_eq!(rem, ref_r);
            i += 1;
        }

        // Deterministic pseudo-random small-quotient cases.
        let mut state: u64 = 0x1234_5678_9abc_def0u64;
        let mut j = 0usize;
        while j < 64 {
            let r1 = lcg_next(&mut state);
            let divisor = ((r1 as u32) | 1).max(1);
            let small_q = ((r1 >> 32) as u32) % 1024u32;
            let rem_in = ((lcg_next(&mut state) as u32) % divisor) as u64;
            let dividend = (small_q as u64)
                .wrapping_mul(divisor as u64)
                .wrapping_add(rem_in);

            let mut rem: u64 = 0;
            // SAFETY: `rem` is a valid writable local `u64`.
            let q = unsafe { iter_div_u64_rem(dividend, divisor, &mut rem as *mut u64) };
            let d = divisor as u64;
            assert_eq!(q as u64, dividend / d);
            assert_eq!(rem, dividend % d);
            j += 1;
        }
    }

    #[test]
    fn test_mul_u64_add_u64_div_u64() {
        let cases: [(u64, u64, u64, u64, u64); 16] = [
            (0, 0, 0, 1, 0),
            (1, 2, 3, 4, 1),
            (10, 20, 5, 7, 29),
            (u64::MAX, 1, 0, 1, u64::MAX),
            (u64::MAX, 1, 0, u64::MAX, 1),
            (u64::MAX, 2, 0, 2, u64::MAX),
            (1u64 << 63, 2, 0, 2, 1u64 << 63),
            (0xffff_ffff_ffff_ffffu64, 0xffff_ffff_ffff_ffffu64, 0, 0xffff_ffff_ffff_ffffu64, 0xffff_ffff_ffff_ffffu64),
            (123456789u64, 987654321u64, 42u64, 1000000007u64, 121932630u64),
            (0, 0, 100, 10, 10),
            (5, 6, 7, 8, 4),
            (u64::MAX, u64::MAX, u64::MAX, u64::MAX, !0u64), // overflow
            (1, 1, 0, 2, 0),
            (0x8000_0000_0000_0000u64, 2, 0, 1, !0u64), // overflow
            (u64::MAX, u64::MAX, 0, 1, !0u64), // overflow
            (100, 200, 300, 7, 2900),
        ];

        let mut i = 0usize;
        while i < cases.len() {
            let (a, b, c, d, expected) = cases[i];
            // SAFETY: all arguments are plain scalar values; no pointers are dereferenced.
            let got = unsafe { mul_u64_add_u64_div_u64(a, b, c, d) };
            assert_eq!(got, expected);

            let n = (a as u128)
                .wrapping_mul(b as u128)
                .wrapping_add(c as u128);
            let ref_q = div_u128_ref(n, d as u128);
            let ref_u64 = if ref_q > (u64::MAX as u128) {
                !0u64
            } else {
                ref_q as u64
            };
            assert_eq!(got, ref_u64);
            i += 1;
        }

        // Deterministic pseudo-random cases, including small-dividend path.
        let mut state: u64 = 0xdead_beef_cafe_babeu64;
        let mut j = 0usize;
        while j < 128 {
            let a = lcg_next(&mut state);
            let b = lcg_next(&mut state);
            let c = lcg_next(&mut state);
            let mut d = lcg_next(&mut state);
            if d == 0 {
                d = 1;
            }

            // SAFETY: all arguments are plain scalar values; no pointers are dereferenced.
            let got = unsafe { mul_u64_add_u64_div_u64(a, b, c, d) };
            let n = (a as u128)
                .wrapping_mul(b as u128)
                .wrapping_add(c as u128);
            let ref_q = div_u128_ref(n, d as u128);
            let ref_u64 = if ref_q > (u64::MAX as u128) {
                !0u64
            } else {
                ref_q as u64
            };
            assert_eq!(got, ref_u64);
            j += 1;
        }

        // Small-dividend path (n_hi == 0) focused cases.
        let mut k = 0usize;
        while k < 64 {
            let a = (lcg_next(&mut state) & 0xffff_ffffu64) as u64;
            let b = (lcg_next(&mut state) & 0xffff_ffffu64) as u64;
            let c = lcg_next(&mut state) & 0xffff_ffffu64;
            let mut d = lcg_next(&mut state);
            if d == 0 {
                d = 1;
            }
            // SAFETY: all arguments are plain scalar values; no pointers are dereferenced.
            let got = unsafe { mul_u64_add_u64_div_u64(a, b, c, d) };
            let n = (a as u128)
                .wrapping_mul(b as u128)
                .wrapping_add(c as u128);
            let ref_q = div_u128_ref(n, d as u128);
            let ref_u64 = if ref_q > (u64::MAX as u128) {
                !0u64
            } else {
                ref_q as u64
            };
            assert_eq!(got, ref_u64);
            k += 1;
        }
    }

    #[cfg(not(CONFIG_64BIT))]
    #[test]
    fn test_div64_u64_32bit() {
        let cases: [(u64, u64, u64, u64); 12] = [
            (0, 1, 0, 0),
            (1, 1, 1, 0),
            (10, 3, 3, 1),
            (u64::MAX, 1, u64::MAX, 0),
            (u64::MAX, u64::MAX, 1, 0),
            (u64::MAX, 2, u64::MAX / 2, 1),
            (1u64 << 63, 2, 1u64 << 62, 0),
            (0x0123_4567_89ab_cdefu64, 0x1000_0000_1u64, 0x0123_4567u64, 0x89ab_cdefu64 - 0x0123_4567u64),
            (100, 7, 14, 2),
            (0xffff_ffff_0000_0000u64, 0x1_0000_0000u64, 0xffff_ffffu64, 0),
            (1234567890123456789u64, 987654321u64, 1249999988u64, 860082161u64),
            (5, 10, 0, 5),
        ];

        let mut i = 0usize;
        while i < cases.len() {
            let (dividend, divisor, exp_q, exp_r) = cases[i];
            let mut rem: u64 = 0;
            // SAFETY: `rem` is a valid writable local `u64`.
            let q = unsafe { div64_u64_rem(dividend, divisor, &mut rem as *mut u64) };
            assert_eq!(q, exp_q);
            assert_eq!(rem, exp_r);

            // SAFETY: no pointers are dereferenced by this call.
            let q2 = unsafe { div64_u64(dividend, divisor) };
            assert_eq!(q2, exp_q);

            let ref_q = div_u128_ref(dividend as u128, divisor as u128) as u64;
            let ref_r = rem_u128_ref(dividend as u128, divisor as u128) as u64;
            assert_eq!(q, ref_q);
            assert_eq!(rem, ref_r);
            assert_eq!(q2, ref_q);
            i += 1;
        }

        let mut state: u64 = 0x3141_5926_5358_9793u64;
        let mut j = 0usize;
        while j < 128 {
            let dividend = lcg_next(&mut state);
            let mut divisor = lcg_next(&mut state);
            if divisor == 0 {
                divisor = 1;
            }
            let mut rem: u64 = 0;
            // SAFETY: `rem` is a valid writable local `u64`.
            let q = unsafe { div64_u64_rem(dividend, divisor, &mut rem as *mut u64) };
            // SAFETY: no pointers are dereferenced by this call.
            let q2 = unsafe { div64_u64(dividend, divisor) };
            let ref_q = div_u128_ref(dividend as u128, divisor as u128) as u64;
            let ref_r = rem_u128_ref(dividend as u128, divisor as u128) as u64;
            assert_eq!(q, ref_q);
            assert_eq!(rem, ref_r);
            assert_eq!(q2, ref_q);
            j += 1;
        }
    }

    #[cfg(not(CONFIG_64BIT))]
    #[test]
    fn test_div64_s64_32bit() {
        let cases: [(i64, i64, i64, i64); 12] = [
            (0, 1, 0, 0),
            (10, 3, 3, 1),
            (-10, 3, -3, -1),
            (10, -3, -3, 1),
            (-10, -3, 3, -1),
            (i64::MAX, 1, i64::MAX, 0),
            (i64::MIN, 1, i64::MIN, 0),
            (i64::MIN, -1, i64::MIN, 0),
            (-1, 2, 0, -1),
            (1, -2, 0, 1),
            (1234567890123456789i64, -987654321i64, -1249999988i64, 860082161i64),
            (-1234567890123456789i64, 987654321i64, -1249999988i64, -860082161i64),
        ];

        let mut i = 0usize;
        while i < cases.len() {
            let (dividend, divisor, exp_q, exp_r) = cases[i];
            let mut rem: i64 = 0;
            // SAFETY: `rem` is a valid writable local `i64`.
            let q = unsafe { div64_s64_rem(dividend, divisor, &mut rem as *mut i64) };
            assert_eq!(q, exp_q);
            assert_eq!(rem, exp_r);

            // SAFETY: no pointers are dereferenced by this call.
            let q2 = unsafe { div64_s64(dividend, divisor) };
            assert_eq!(q2, exp_q);
            i += 1;
        }

        let mut state: u64 = 0x2718_2818_2845_9045u64;
        let mut j = 0usize;
        while j < 128 {
            let dividend = lcg_next(&mut state) as i64;
            let mut divisor = lcg_next(&mut state) as i64;
            if divisor == 0 {
                divisor = 1;
            }
            let mut rem: i64 = 0;
            // SAFETY: `rem` is a valid writable local `i64`.
            let q = unsafe { div64_s64_rem(dividend, divisor, &mut rem as *mut i64) };
            // SAFETY: no pointers are dereferenced by this call.
            let q2 = unsafe { div64_s64(dividend, divisor) };

            let abs_dividend = if dividend < 0 {
                (dividend as u64).wrapping_neg() as u128
            } else {
                (dividend as u64) as u128
            };
            let abs_divisor = if divisor < 0 {
                (divisor as u64).wrapping_neg() as u128
            } else {
                (divisor as u64) as u128
            };
            let uq = (abs_dividend / abs_divisor) as u64;
            let ur = (abs_dividend % abs_divisor) as u64;
            let mut rq = uq as i64;
            let mut rr = ur as i64;
            if dividend < 0 {
                rr = -rr;
            }
            if (dividend < 0) != (divisor < 0) {
                rq = -rq;
            }
            assert_eq!(q, rq);
            assert_eq!(rem, rr);
            assert_eq!(q2, rq);
            j += 1;
        }
    }

    #[cfg(not(CONFIG_64BIT))]
    #[test]
    fn test_div_s64_rem_32bit() {
        let cases: [(i64, i32, i64, i32); 10] = [
            (0, 1, 0, 0),
            (10, 3, 3, 1),
            (-10, 3, -3, -1),
            (10, -3, -3, 1),
            (-10, -3, 3, -1),
            (i64::MAX, 2, i64::MAX / 2, 1),
            (i64::MIN, 2, i64::MIN / 2, 0),
            (i64::MIN, -1, i64::MIN, 0),
            (1234567890123i64, 1000, 1234567890i64, 123),
            (-1234567890123i64, 1000, -1234567890i64, -123),
        ];

        let mut i = 0usize;
        while i < cases.len() {
            let (dividend, divisor, exp_q, exp_r) = cases[i];
            let mut rem: i32 = 0;
            // SAFETY: `rem` is a valid writable local `i32`.
            let q = unsafe { div_s64_rem(dividend, divisor, &mut rem as *mut i32) };
            assert_eq!(q, exp_q);
            assert_eq!(rem, exp_r);
            i += 1;
        }

        let mut state: u64 = 0x99aa_bbcc_ddee_ff00u64;
        let mut j = 0usize;
        while j < 128 {
            let dividend = lcg_next(&mut state) as i64;
            let mut divisor = (lcg_next(&mut state) as i32) | 1;
            if divisor == 0 {
                divisor = 1;
            }
            let mut rem: i32 = 0;
            // SAFETY: `rem` is a valid writable local `i32`.
            let q = unsafe { div_s64_rem(dividend, divisor, &mut rem as *mut i32) };

            let abs_dividend = if dividend < 0 {
                (dividend as u64).wrapping_neg()
            } else {
                dividend as u64
            };
            let abs_divisor = if divisor < 0 {
                (0u32).wrapping_sub(divisor as u32)
            } else {
                divisor as u32
            } as u64;
            let uq = abs_dividend / abs_divisor;
            let ur = (abs_dividend % abs_divisor) as u32;
            let mut rq = uq as i64;
            let mut rr = ur as i32;
            if dividend < 0 {
                rr = -rr;
            }
            if (dividend < 0) != (divisor < 0) {
                rq = -rq;
            }
            assert_eq!(q, rq);
            assert_eq!(rem, rr);
            j += 1;
        }
    }
}
