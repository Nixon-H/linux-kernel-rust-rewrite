// SPDX-License-Identifier: GPL-2.0-only OR BSD-2-Clause

//! Rust implementation of the kernel fixed-point CORDIC helper.

use kernel::bindings;
use kernel::prelude::*;

const ANGLE_GEN: i32 = 39797;
const PRECISION_SHIFT: i32 = 16;
const NUM_ITER: usize = (PRECISION_SHIFT + 2) as usize;
const ARCTAN_TABLE: [i32; NUM_ITER] = [
    2949120, 1740967, 919879, 466945, 234379, 117304, 58666, 29335, 14668, 7334, 3667, 1833, 917,
    458, 229, 115, 57, 29,
];

#[inline]
fn fixed(x: i32) -> i32 {
    x.wrapping_shl(PRECISION_SHIFT as u32)
}

#[inline]
fn float_fixed(x: i32) -> i32 {
    if x >= 0 {
        ((x >> (PRECISION_SHIFT - 1)) + 1) >> 1
    } else {
        -(((x.wrapping_neg()) >> (PRECISION_SHIFT - 1)) + 1 >> 1)
    }
}

#[inline]
fn c_rem(x: i32, y: i32) -> i32 {
    x - (x / y) * y
}

fn calc_iq(mut theta: i32) -> bindings::cordic_iq {
    let mut coord = bindings::cordic_iq { i: ANGLE_GEN, q: 0 };
    let mut angle = 0i32;
    let mut signx = 1i32;

    theta = fixed(theta);
    let signtheta = if theta < 0 { -1 } else { 1 };
    theta = c_rem(
        theta.wrapping_add(fixed(180).wrapping_mul(signtheta)),
        fixed(360),
    )
    .wrapping_sub(fixed(180).wrapping_mul(signtheta));

    if float_fixed(theta) > 90 {
        theta = theta.wrapping_sub(fixed(180));
        signx = -1;
    } else if float_fixed(theta) < -90 {
        theta = theta.wrapping_add(fixed(180));
        signx = -1;
    }

    for (iter, arctan) in ARCTAN_TABLE.iter().enumerate() {
        let valtmp;
        if theta > angle {
            valtmp = coord.i.wrapping_sub(coord.q >> iter);
            coord.q = coord.q.wrapping_add(coord.i >> iter);
            angle = angle.wrapping_add(*arctan);
        } else {
            valtmp = coord.i.wrapping_add(coord.q >> iter);
            coord.q = coord.q.wrapping_sub(coord.i >> iter);
            angle = angle.wrapping_sub(*arctan);
        }
        coord.i = valtmp;
    }

    coord.i = coord.i.wrapping_mul(signx);
    coord.q = coord.q.wrapping_mul(signx);
    coord
}

/// Calculate the fixed-point i/q coordinate for an angle in degrees.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[export]
pub unsafe extern "C" fn cordic_calc_iq(theta: i32) -> bindings::cordic_iq {
    calc_iq(theta)
}

kernel::export_c_symbol!(cordic_calc_iq);

struct CordicModule;

impl kernel::Module for CordicModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: CordicModule,
    name: "cordic",
    authors: ["Broadcom Corporation", "Linux Rust migration contributors"],
    description: "Fixed-point CORDIC algorithm implemented in Rust",
    license: "Dual BSD/GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(cordic_rust)]
mod tests {
    use super::*;

    #[test]
    fn reference_angles_match_cordic_vectors() {
        let cases = [
            (0, 65541, 0),
            (45, 46342, 46341),
            (90, 3, 65536),
            (135, -46342, 46342),
            (180, -65541, 0),
        ];
        for (theta, i, q) in cases {
            let coord = calc_iq(theta);
            assert_eq!((coord.i, coord.q), (i, q));
        }
    }

    #[test]
    fn wrapped_angles_match_cordic_vectors() {
        let cases = [
            (-360, 65541, 0),
            (-270, 3, 65536),
            (-135, -46342, -46341),
            (-90, 0, -65538),
            (-45, 46342, -46342),
            (270, 0, -65538),
            (360, 65541, 0),
        ];
        for (theta, i, q) in cases {
            let coord = calc_iq(theta);
            assert_eq!((coord.i, coord.q), (i, q));
        }
    }

    #[test]
    fn small_angles_match_cordic_vectors() {
        let cases = [(-1, 65528, -1147), (1, 65524, 1148), (30, 56759, 32769)];
        for (theta, i, q) in cases {
            let coord = calc_iq(theta);
            assert_eq!((coord.i, coord.q), (i, q));
        }
    }
}
