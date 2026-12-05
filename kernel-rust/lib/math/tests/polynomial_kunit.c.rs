// SPDX-License-Identifier: GPL-2.0-only
/*
 * KUnit tests for math polynomial helpers.
 */

//! KUnit tests for the math polynomial helper.

use kernel::prelude::*;

#[repr(C)]
struct PolynomialTerm {
    pub deg: core::ffi::c_uint,
    pub coef: core::ffi::c_long,
    pub divider: core::ffi::c_long,
    pub divider_leftover: core::ffi::c_long,
}

#[repr(C)]
struct Polynomial {
    pub total_divider: core::ffi::c_long,
    pub _terms: [PolynomialTerm; 0],
}

unsafe extern "C" {
    fn polynomial_calc(poly: *const Polynomial, data: core::ffi::c_long) -> core::ffi::c_long;
}

#[repr(C)]
struct PolyConstant {
    base: Polynomial,
    terms: [PolynomialTerm; 1],
}

static POLY_CONSTANT: PolyConstant = PolyConstant {
    base: Polynomial {
        total_divider: 1,
        _terms: [],
    },
    terms: [PolynomialTerm {
        deg: 0,
        coef: 5,
        divider: 1,
        divider_leftover: 1,
    }],
};

#[repr(C)]
struct PolySimple {
    base: Polynomial,
    terms: [PolynomialTerm; 3],
}

static POLY_SIMPLE: PolySimple = PolySimple {
    base: Polynomial {
        total_divider: 1,
        _terms: [],
    },
    terms: [
        PolynomialTerm {
            deg: 2,
            coef: 2,
            divider: 1,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 1,
            coef: 3,
            divider: 1,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 0,
            coef: 5,
            divider: 1,
            divider_leftover: 1,
        },
    ],
};

#[repr(C)]
struct PolyNegativeCoef {
    base: Polynomial,
    terms: [PolynomialTerm; 2],
}

static POLY_NEGATIVE_COEF: PolyNegativeCoef = PolyNegativeCoef {
    base: Polynomial {
        total_divider: 1,
        _terms: [],
    },
    terms: [
        PolynomialTerm {
            deg: 1,
            coef: -5,
            divider: 1,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 0,
            coef: 100,
            divider: 1,
            divider_leftover: 1,
        },
    ],
};

#[repr(C)]
struct PolyTotalDivider {
    base: Polynomial,
    terms: [PolynomialTerm; 2],
}

static POLY_TOTAL_DIVIDER: PolyTotalDivider = PolyTotalDivider {
    base: Polynomial {
        total_divider: 10,
        _terms: [],
    },
    terms: [
        PolynomialTerm {
            deg: 1,
            coef: 150,
            divider: 1,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 0,
            coef: 50,
            divider: 1,
            divider_leftover: 1,
        },
    ],
};

#[repr(C)]
struct PolyStepDivider {
    base: Polynomial,
    terms: [PolynomialTerm; 2],
}

static POLY_STEP_DIVIDER: PolyStepDivider = PolyStepDivider {
    base: Polynomial {
        total_divider: 1,
        _terms: [],
    },
    terms: [
        PolynomialTerm {
            deg: 1,
            coef: 1,
            divider: 2,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 0,
            coef: 0,
            divider: 1,
            divider_leftover: 1,
        },
    ],
};

#[repr(C)]
struct PolyLeftover {
    base: Polynomial,
    terms: [PolynomialTerm; 2],
}

static POLY_LEFTOVER: PolyLeftover = PolyLeftover {
    base: Polynomial {
        total_divider: 1,
        _terms: [],
    },
    terms: [
        PolynomialTerm {
            deg: 2,
            coef: 100,
            divider: 10,
            divider_leftover: 5,
        },
        PolynomialTerm {
            deg: 0,
            coef: 0,
            divider: 1,
            divider_leftover: 1,
        },
    ],
};

#[repr(C)]
struct PolyCubic {
    base: Polynomial,
    terms: [PolynomialTerm; 2],
}

static POLY_CUBIC: PolyCubic = PolyCubic {
    base: Polynomial {
        total_divider: 1,
        _terms: [],
    },
    terms: [
        PolynomialTerm {
            deg: 3,
            coef: 2,
            divider: 1,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 0,
            coef: 0,
            divider: 1,
            divider_leftover: 1,
        },
    ],
};

#[repr(C)]
struct PolyZeroCoef {
    base: Polynomial,
    terms: [PolynomialTerm; 3],
}

static POLY_ZERO_COEF: PolyZeroCoef = PolyZeroCoef {
    base: Polynomial {
        total_divider: 1,
        _terms: [],
    },
    terms: [
        PolynomialTerm {
            deg: 2,
            coef: 0,
            divider: 1,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 1,
            coef: 4,
            divider: 1,
            divider_leftover: 1,
        },
        PolynomialTerm {
            deg: 0,
            coef: 1,
            divider: 1,
            divider_leftover: 1,
        },
    ],
};

#[repr(C)]
struct PolyZeroTotalDivider {
    base: Polynomial,
    terms: [PolynomialTerm; 1],
}

static POLY_ZERO_TOTAL_DIVIDER: PolyZeroTotalDivider = PolyZeroTotalDivider {
    base: Polynomial {
        total_divider: 0,
        _terms: [],
    },
    terms: [PolynomialTerm {
        deg: 0,
        coef: 9,
        divider: 1,
        divider_leftover: 1,
    }],
};

#[repr(C)]
struct PolynomialTestParam {
    poly: *const Polynomial,
    data: core::ffi::c_long,
    expected: core::ffi::c_long,
    name: *const core::ffi::c_char,
}

// SAFETY: every pointer refers to an immutable static polynomial or a `'static` C string
// literal in this file; the table is only read by the KUnit test.
unsafe impl Sync for PolynomialTestParam {}

static TEST_PARAMS: [PolynomialTestParam; 16] = [
    PolynomialTestParam {
        poly: &POLY_CONSTANT.base as *const Polynomial,
        data: 0,
        expected: 5,
        name: c"Constant polynomial at x=0".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_CONSTANT.base as *const Polynomial,
        data: 42,
        expected: 5,
        name: c"Constant polynomial is independent of input".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_SIMPLE.base as *const Polynomial,
        data: 0,
        expected: 5,
        name: c"Zero input yields constant term only".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_SIMPLE.base as *const Polynomial,
        data: 10,
        expected: 235,
        name: c"Simple quadratic at x=10".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_NEGATIVE_COEF.base as *const Polynomial,
        data: 10,
        expected: 50,
        name: c"Negative coefficient at x=10".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_NEGATIVE_COEF.base as *const Polynomial,
        data: 20,
        expected: 0,
        name: c"Negative coefficient result is zero".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_TOTAL_DIVIDER.base as *const Polynomial,
        data: 3,
        expected: 50,
        name: c"total_divider scales the final sum".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_STEP_DIVIDER.base as *const Polynomial,
        data: 100,
        expected: 50,
        name: c"Per-step divider halves input".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_LEFTOVER.base as *const Polynomial,
        data: 30,
        expected: 180,
        name: c"divider_leftover with quadratic term".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_SIMPLE.base as *const Polynomial,
        data: 1,
        expected: 10,
        name: c"Boundary: data=1 (unit input)".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_SIMPLE.base as *const Polynomial,
        data: -1,
        expected: 4,
        name: c"Boundary: data=-1 (negative unit input)".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_SIMPLE.base as *const Polynomial,
        data: -3,
        expected: 14,
        name: c"Boundary: negative data with quadratic".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_ZERO_TOTAL_DIVIDER.base as *const Polynomial,
        data: 42,
        expected: 9,
        name: c"Boundary: total_divider=0 defaults to 1".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_ZERO_COEF.base as *const Polynomial,
        data: 10,
        expected: 41,
        name: c"Boundary: zero-coefficient term is inert".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_CUBIC.base as *const Polynomial,
        data: 5,
        expected: 250,
        name: c"Boundary: single cubic term".as_ptr(),
    },
    PolynomialTestParam {
        poly: &POLY_CUBIC.base as *const Polynomial,
        data: -2,
        expected: -16,
        name: c"Boundary: single cubic term, negative data".as_ptr(),
    },
];

#[kunit_tests(polynomial_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn polynomial_calc_test() {
        for param in TEST_PARAMS.iter() {
            let _ = param.name;
            let got = unsafe { polynomial_calc(param.poly, param.data) };
            assert_eq!(got, param.expected);
        }
    }
}

struct PolynomialKunitRust;

impl kernel::Module for PolynomialKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(PolynomialKunitRust)
    }
}

module! {
    type: PolynomialKunitRust,
    name: "polynomial_kunit",
    description: "math.polynomial_calc KUnit test suite",
    license: "GPL",
}
