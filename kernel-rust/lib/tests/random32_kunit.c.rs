// SPDX-License-Identifier: GPL-2.0
/*
 * Test cases for random32 functions, migrated from
 * lib/tests/random32_kunit.c.
 *
 * Transcription adaptations (documented):
 * - prandom_state_test_seed is a test-local helper in upstream;
 *   transcribed identically with explicit wrapping arithmetic for the
 *   LCG multiply (C unsigned wraparound).
 * - MODULE_IMPORT_NS is module-linkage machinery; this object links
 *   built-in where namespaced exports require no import.
 * - Per-vector KUNIT expectations transcribed as a failure counter;
 *   coverage identical (4 boundary + 100 taus113 vectors).
 */

//! KUnit tests for prandom.

use kernel::bindings;
use kernel::prelude::*;

/* prandom_warmup() is static in upstream lib/random32.c, exposed for
 * testing only through the migrated implementation's namespaced export;
 * declared extern here exactly as the upstream test declares it. */
unsafe extern "C" {
    fn prandom_warmup(state: *mut bindings::rnd_state);
}

static TEST1: &[(u32, u32)] = &[
    (1, 3484351685),
    (2, 2623130059),
    (3, 3125133893),
    (4, 984847254),
];

static TEST2: &[(u32, u32, u32)] = &[
    (931557656, 959, 2975593782),
    (1339693295, 876, 3887776532),
    (1545556285, 961, 1615538833),
    (601730776, 723, 1776162651),
    (1027516047, 687, 511983079),
    (416526298, 700, 916156552),
    (1395522032, 652, 2222063676),
    (366221443, 617, 2992857763),
    (1539836965, 714, 3783265725),
    (556206671, 994, 799626459),
    (684907218, 799, 367789491),
    (2121230701, 931, 2115467001),
    (1668516451, 644, 3620590685),
    (768046066, 883, 2034077390),
    (1989159136, 833, 1195767305),
    (536585145, 996, 3577259204),
    (1008129373, 642, 1478080776),
    (1740775604, 939, 1264980372),
    (1967883163, 508, 10734624),
    (1923019697, 730, 3821419629),
    (442079932, 560, 3440032343),
    (1961302714, 845, 841962572),
    (2030205964, 962, 1325144227),
    (1160407529, 507, 240940858),
    (635482502, 779, 4200489746),
    (1252788931, 699, 867195434),
    (1961817131, 719, 668237657),
    (1071468216, 983, 917876630),
    (1281848367, 932, 1003100039),
    (582537119, 780, 1127273778),
    (1973672777, 853, 1071368872),
    (1896756996, 762, 1127851055),
    (847917054, 500, 1717499075),
    (1240520510, 951, 2849576657),
    (1685071682, 567, 1961810396),
    (1516232129, 557, 3173877),
    (1208118903, 612, 1613145022),
    (1817269927, 693, 4279122573),
    (1510091701, 717, 638191229),
    (365916850, 807, 600424314),
    (399324359, 702, 1803598116),
    (1318480274, 779, 2074237022),
    (697758115, 840, 1483639402),
    (1696507773, 840, 577415447),
    (2081979121, 981, 3041486449),
    (955646687, 742, 3846494357),
    (1250683506, 749, 836419859),
    (595003102, 534, 366794109),
    (47485338, 558, 3521120834),
    (619433479, 610, 3991783875),
    (704096520, 518, 4139493852),
    (1712224984, 606, 2393312003),
    (1318233152, 922, 3880361134),
    (855572992, 761, 1472974787),
    (64721421, 703, 683860550),
    (678931758, 840, 380616043),
    (692711973, 778, 1382361947),
    (677703619, 530, 2826914161),
    (92393223, 586, 1522128471),
    (1222592920, 743, 3466726667),
    (358288986, 695, 1091956998),
    (1935056945, 958, 514864477),
    (735675993, 990, 1294239989),
    (1560089402, 897, 2238551287),
    (70616361, 829, 22483098),
    (368234700, 731, 2913875084),
    (20221190, 879, 1564152970),
    (539444654, 682, 1835141259),
    (1314987297, 840, 1801114136),
    (2019295544, 645, 3286438930),
    (469023838, 716, 1637918202),
    (1843754496, 653, 2562092152),
    (400672036, 809, 4264212785),
    (404722249, 965, 2704116999),
    (600702209, 758, 584979986),
    (519953954, 667, 2574436237),
    (1658071126, 694, 2214569490),
    (420480037, 749, 3430010866),
    (690103647, 969, 3700758083),
    (1029424799, 937, 3787746841),
    (2012608669, 506, 3362628973),
    (1535432887, 998, 42610943),
    (1330635533, 857, 3040806504),
    (1223800550, 539, 3954229517),
    (1322411537, 680, 3223250324),
    (1877847898, 945, 2915147143),
    (1646356099, 874, 965988280),
    (805687536, 744, 4032277920),
    (1948093210, 633, 1346597684),
    (392609744, 783, 1636083295),
    (690241304, 770, 1201031298),
    (1360302965, 696, 1665394461),
    (1220090946, 780, 1316922812),
    (447092251, 500, 3438743375),
    (1613868791, 592, 828546883),
    (523430951, 548, 2552392304),
    (726692899, 810, 1656872867),
    (1364340021, 836, 3710513486),
    (1986257729, 931, 935013962),
    (407983964, 921, 728767059),
];

fn seed32(x: u32, m: u32) -> u32 {
    if x < m { x + m } else { x }
}

fn prandom_state_test_seed(state: &mut bindings::rnd_state, seed: u32) {
    let lcg = |x: u32| x.wrapping_mul(69069);
    state.s1 = seed32(lcg(seed), 2);
    state.s2 = seed32(lcg(state.s1), 8);
    state.s3 = seed32(lcg(state.s2), 16);
    state.s4 = seed32(lcg(state.s3), 128);
}

#[kunit_tests(random32_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn test_prandom_seed_boundary() {
        let mut failures = 0u32;
        for (seed, result) in TEST1 {
            let mut state = bindings::rnd_state {
                s1: 0,
                s2: 0,
                s3: 0,
                s4: 0,
            };
            prandom_state_test_seed(&mut state, *seed);
            // SAFETY: state is a live rnd_state for the call.
            unsafe { prandom_warmup(&mut state) };
            // SAFETY: same.
            let got = unsafe { bindings::prandom_u32_state(&mut state) };
            if got != *result {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_prandom_taus113() {
        let mut failures = 0u32;
        for (seed, iteration, result) in TEST2 {
            let mut state = bindings::rnd_state {
                s1: 0,
                s2: 0,
                s3: 0,
                s4: 0,
            };
            prandom_state_test_seed(&mut state, *seed);
            // SAFETY: state is a live rnd_state for the call.
            unsafe { prandom_warmup(&mut state) };
            for _ in 0..*iteration - 1 {
                // SAFETY: same.
                unsafe { bindings::prandom_u32_state(&mut state) };
            }
            // SAFETY: same.
            let got = unsafe { bindings::prandom_u32_state(&mut state) };
            if got != *result {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }
}

struct Random32KunitRust;

impl kernel::Module for Random32KunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Random32KunitRust)
    }
}

module! {
    type: Random32KunitRust,
    name: "random32_kunit",
    authors: ["Linux kernel community"],
    description: "KUnit test for prandom",
    license: "GPL",
}
