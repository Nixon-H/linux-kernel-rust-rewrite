// SPDX-License-Identifier: MIT OR GPL-2.0
/*
 * Test cases for glob functions, migrated from lib/tests/glob_kunit.c.
 *
 * Transcription adaptations (documented):
 * - KUnit parameterized-case machinery collapsed into in-test iteration
 *   over the static case table (validated precedent); case coverage
 *   identical, per-case subtest attribution absent.
 */

//! KUnit tests for glob_match().

use kernel::bindings;
use kernel::prelude::*;

static CASES: &[(&core::ffi::CStr, &core::ffi::CStr, bool)] = &[
    (c"a", c"a", true),
    (c"a", c"b", false),
    (c"a", c"aa", false),
    (c"a", c"", false),
    (c"", c"", true),
    (c"", c"a", false),
    (c"[a]", c"a", true),
    (c"[a]", c"b", false),
    (c"[!a]", c"a", false),
    (c"[!a]", c"b", true),
    (c"[ab]", c"a", true),
    (c"[ab]", c"b", true),
    (c"[ab]", c"c", false),
    (c"[!ab]", c"c", true),
    (c"[a-c]", c"b", true),
    (c"[a-c]", c"d", false),
    (c"[a-c-e-g]", c"-", true),
    (c"[a-c-e-g]", c"d", false),
    (c"[a-c-e-g]", c"f", true),
    (c"[]a-ceg-ik[]", c"a", true),
    (c"[]a-ceg-ik[]", c"]", true),
    (c"[]a-ceg-ik[]", c"[", true),
    (c"[]a-ceg-ik[]", c"h", true),
    (c"[]a-ceg-ik[]", c"f", false),
    (c"[!]a-ceg-ik[]", c"h", false),
    (c"[!]a-ceg-ik[]", c"]", false),
    (c"[!]a-ceg-ik[]", c"f", true),
    (c"?", c"a", true),
    (c"?", c"aa", false),
    (c"??", c"a", false),
    (c"?x?", c"axb", true),
    (c"?x?", c"abx", false),
    (c"?x?", c"xab", false),
    (c"*??", c"a", false),
    (c"*??", c"ab", true),
    (c"*??", c"abc", true),
    (c"*??", c"abcd", true),
    (c"??*", c"a", false),
    (c"??*", c"ab", true),
    (c"??*", c"abc", true),
    (c"??*", c"abcd", true),
    (c"?*?", c"a", false),
    (c"?*?", c"ab", true),
    (c"?*?", c"abc", true),
    (c"?*?", c"abcd", true),
    (c"*b", c"b", true),
    (c"*b", c"ab", true),
    (c"*b", c"ba", false),
    (c"*b", c"bb", true),
    (c"*b", c"abb", true),
    (c"*b", c"bab", true),
    (c"*bc", c"abbc", true),
    (c"*bc", c"bc", true),
    (c"*bc", c"bbc", true),
    (c"*bc", c"bcbc", true),
    (c"*ac*", c"abacadaeafag", true),
    (c"*ac*ae*ag*", c"abacadaeafag", true),
    (c"*a*b*[bc]*[ef]*g*", c"abacadaeafag", true),
    (c"*a*b*[ef]*[cd]*g*", c"abacadaeafag", false),
    (c"*abcd*", c"abcabcabcabcdefg", true),
    (c"*ab*cd*", c"abcabcabcabcdefg", true),
    (c"*abcd*abcdef*", c"abcabcdabcdeabcdefg", true),
    (c"*abcd*", c"abcabcabcabcefg", false),
    (c"*ab*cd*", c"abcabcabcabcefg", false),
];

#[kunit_tests(glob_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn glob_test_match() {
        let mut failures = 0u32;
        for (pat, s, expected) in CASES {
            // SAFETY: both are valid NUL-terminated C strings for the
            // duration of the call.
            let got = unsafe { bindings::glob_match(pat.as_ptr() as *const u8, s.as_ptr() as *const u8) };
            if got != *expected {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }
}

struct GlobKunitRust;

impl kernel::Module for GlobKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(GlobKunitRust)
    }
}

module! {
    type: GlobKunitRust,
    name: "glob_kunit",
    authors: ["Linux kernel community"],
    description: "Test cases for glob functions",
    license: "Dual MIT/GPL",
}
