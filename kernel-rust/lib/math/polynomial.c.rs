// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel integer polynomial evaluator.

use kernel::bindings;
use kernel::prelude::*;

#[inline]
fn mult_frac(x: c_long, numer: c_long, denom: c_long) -> c_long {
    x.wrapping_mul(numer) / denom
}

/// Calculate a polynomial using integer arithmetic.
///
/// # Safety
///
/// `poly` must be a valid pointer to a `struct polynomial` whose flexible `terms` array is
/// terminated by a degree-zero term, as required by the upstream C API. The pointed-to memory must
/// remain valid for the duration of the call. The function does not mutate the descriptor.
#[export]
pub unsafe extern "C" fn polynomial_calc(
    poly: *const bindings::polynomial,
    data: c_long,
) -> c_long {
    if poly.is_null() {
        return 0;
    }

    // SAFETY: The caller guarantees that `poly` is valid for the duration of the call.
    let total_divider = unsafe { (*poly).total_divider };
    let total_divider = if total_divider == 0 { 1 } else { total_divider };
    // SAFETY: Same pointer validity guarantee. `terms` is a flexible array member whose final
    // degree-zero terminator is part of the upstream API contract.
    let mut term = unsafe { (*poly).terms.as_ptr() };
    let mut ret: c_long = 0;

    loop {
        // SAFETY: The terminator contract guarantees this pointer is valid until a degree-zero
        // term has been processed.
        let current = unsafe { *term };
        let mut tmp = current.coef;
        for _ in 0..current.deg {
            tmp = mult_frac(tmp, data, current.divider);
        }
        ret = ret.wrapping_add(tmp / current.divider_leftover);
        let done = current.deg == 0;
        // SAFETY: Advancing beyond the terminator never happens because `done` exits first.
        term = unsafe { term.add(1) };
        if done {
            break;
        }
    }

    ret / total_divider
}

kernel::export_c_symbol_gpl!(polynomial_calc);

struct PolynomialModule;

impl kernel::Module for PolynomialModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: PolynomialModule,
    name: "polynomial",
    authors: ["Maxim Kaurkin", "Serge Semin", "Linux Rust migration contributors"],
    description: "Integer polynomial calculation implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(polynomial_rust)]
mod tests {
    use super::*;

    #[repr(C)]
    struct Terms2 {
        total_divider: c_long,
        terms: [bindings::polynomial_term; 2],
    }

    #[repr(C)]
    struct Terms3 {
        total_divider: c_long,
        terms: [bindings::polynomial_term; 3],
    }

    unsafe fn calc2(poly: &Terms2, data: c_long) -> c_long {
        unsafe { polynomial_calc(poly as *const _ as *const bindings::polynomial, data) }
    }

    unsafe fn calc3(poly: &Terms3, data: c_long) -> c_long {
        unsafe { polynomial_calc(poly as *const _ as *const bindings::polynomial, data) }
    }

    #[test]
    fn constant_and_linear_polynomials() {
        let constant = Terms2 {
            total_divider: 1,
            terms: [
                bindings::polynomial_term {
                    deg: 0,
                    coef: 5,
                    divider: 1,
                    divider_leftover: 1,
                },
                bindings::polynomial_term {
                    deg: 0,
                    coef: 0,
                    divider: 1,
                    divider_leftover: 1,
                },
            ],
        };
        assert_eq!(unsafe { calc2(&constant, 42) }, 5);

        let linear = Terms3 {
            total_divider: 1,
            terms: [
                bindings::polynomial_term {
                    deg: 1,
                    coef: -5,
                    divider: 1,
                    divider_leftover: 1,
                },
                bindings::polynomial_term {
                    deg: 0,
                    coef: 100,
                    divider: 1,
                    divider_leftover: 1,
                },
                bindings::polynomial_term {
                    deg: 0,
                    coef: 0,
                    divider: 1,
                    divider_leftover: 1,
                },
            ],
        };
        assert_eq!(unsafe { calc3(&linear, 10) }, 50);
        assert_eq!(unsafe { calc3(&linear, 20) }, 0);
    }

    #[test]
    fn quadratic_and_dividers() {
        let simple = Terms3 {
            total_divider: 1,
            terms: [
                bindings::polynomial_term {
                    deg: 2,
                    coef: 2,
                    divider: 1,
                    divider_leftover: 1,
                },
                bindings::polynomial_term {
                    deg: 1,
                    coef: 3,
                    divider: 1,
                    divider_leftover: 1,
                },
                bindings::polynomial_term {
                    deg: 0,
                    coef: 5,
                    divider: 1,
                    divider_leftover: 1,
                },
            ],
        };
        assert_eq!(unsafe { calc3(&simple, 10) }, 235);
        assert_eq!(unsafe { calc3(&simple, -3) }, 14);

        let scaled = Terms3 {
            total_divider: 10,
            terms: [
                bindings::polynomial_term {
                    deg: 1,
                    coef: 150,
                    divider: 1,
                    divider_leftover: 1,
                },
                bindings::polynomial_term {
                    deg: 0,
                    coef: 50,
                    divider: 1,
                    divider_leftover: 1,
                },
                bindings::polynomial_term {
                    deg: 0,
                    coef: 0,
                    divider: 1,
                    divider_leftover: 1,
                },
            ],
        };
        assert_eq!(unsafe { calc3(&scaled, 3) }, 50);
    }

    #[test]
    fn null_pointer_is_deterministic_zero() {
        assert_eq!(unsafe { polynomial_calc(core::ptr::null(), 42) }, 0);
    }
}
