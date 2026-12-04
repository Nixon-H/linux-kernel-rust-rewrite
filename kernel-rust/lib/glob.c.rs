// SPDX-License-Identifier: (GPL-2.0 OR MIT)

//! Rust implementation of Linux's small glob(7)-style matcher.
//!
//! This preserves the upstream iterative single-level backtracking algorithm, including its
//! malformed-character-class behavior, exact `!` complement syntax, and length-bounded string
//! semantics. It does not treat `/` or leading `.` specially. No C fallback implementation or
//! export shim is used.

use kernel::ffi::c_char;
use kernel::prelude::*;

/// Read a pattern byte at `index`.
///
/// # Safety
///
/// The caller must guarantee that the NUL-terminated pattern remains readable through its
/// terminator. Reads before or at the terminator are therefore valid.
unsafe fn pattern_byte(pattern: *const u8, index: usize) -> u8 {
    // SAFETY: The caller upholds the C-string contract for `pattern`; the matching algorithm never
    // intentionally reads beyond its NUL terminator.
    unsafe { *pattern.add(index) }
}

/// Read a string byte at `index`, synthesizing NUL when the bounded end has been reached.
///
/// # Safety
///
/// For a bounded string the caller must guarantee that indexes below `len` are readable. For an
/// unbounded string the caller must guarantee that the NUL-terminated string remains readable
/// through its terminator.
unsafe fn string_byte(string: *const u8, index: usize, len: usize, bounded: bool) -> u8 {
    if bounded && index >= len {
        0
    } else {
        // SAFETY: The caller upholds the pointer/length or C-string contract. The algorithm does
        // not continue reading after a NUL character.
        unsafe { *string.add(index) }
    }
}

/// Backtrack to the most recent `*` and retry one string byte later.
fn backtrack(
    back_pat: Option<usize>,
    back_str: &mut usize,
    pat_index: &mut usize,
    str_index: &mut usize,
    c: u8,
) -> bool {
    if c == 0 {
        return false;
    }
    if let Some(saved_pat) = back_pat {
        *pat_index = saved_pat;
        *back_str += 1;
        *str_index = *back_str;
        true
    } else {
        false
    }
}

/// Match a pattern against a string using upstream's exact iterative algorithm.
///
/// # Safety
///
/// `pattern` must be a valid NUL-terminated string. If `bounded` is false, `string` must be a
/// valid NUL-terminated string. If `bounded` is true, `string` must be readable for `len` bytes and
/// a NUL within that range still terminates the string. Both must remain valid for the call.
unsafe fn glob_match_str_impl(
    pattern: *const u8,
    string: *const u8,
    len: usize,
    bounded: bool,
) -> bool {
    let mut back_pat: Option<usize> = None;
    let mut back_str = 0usize;
    let mut pat_index = 0usize;
    let mut str_index = 0usize;

    loop {
        // SAFETY: The caller guarantees the upstream pointer contracts for this iteration.
        let c = unsafe { string_byte(string, str_index, len, bounded) };
        // SAFETY: The pattern is NUL-terminated and remains valid for the call.
        let mut d = unsafe { pattern_byte(pattern, pat_index) };
        pat_index += 1;
        str_index += 1;

        let mut literal = false;
        let mut class_backtrack = false;

        match d {
            b'?' => {
                if c == 0 {
                    return false;
                }
                continue;
            }
            b'*' => {
                // SAFETY: Reading the next pattern byte is within the NUL-terminated pattern.
                if unsafe { pattern_byte(pattern, pat_index) } == 0 {
                    return true;
                }
                back_pat = Some(pat_index);
                back_str = str_index - 1;
                // Upstream decrements `str` after saving it, so the next iteration re-reads the
                // current character and initially gives `*` a zero-length match.
                str_index -= 1;
                continue;
            }
            b'[' => {
                if c == 0 {
                    return false;
                }

                // SAFETY: As in the C implementation, malformed classes may inspect bytes through
                // the pattern terminator but never beyond it; NUL terminates the scan.
                let inverted = unsafe { pattern_byte(pattern, pat_index) } == b'!';
                let mut class_index = pat_index + usize::from(inverted);
                // SAFETY: Initial class byte is within the NUL-terminated pattern.
                let mut a = unsafe { pattern_byte(pattern, class_index) };
                class_index += 1;
                let mut matched = false;
                let mut malformed = false;

                loop {
                    let mut b = a;
                    if a == 0 {
                        malformed = true;
                        break;
                    }

                    // SAFETY: Both bytes are within the pattern whenever the first is not NUL;
                    // the second comparison is ordered exactly as upstream.
                    if unsafe { pattern_byte(pattern, class_index) } == b'-'
                        && unsafe { pattern_byte(pattern, class_index + 1) } != b']'
                    {
                        // SAFETY: Same bounded pattern-string access as above.
                        b = unsafe { pattern_byte(pattern, class_index + 1) };
                        if b == 0 {
                            malformed = true;
                            break;
                        }
                        class_index += 2;
                    }
                    if a <= c && c <= b {
                        matched = true;
                    }

                    // SAFETY: Reading the next class byte stays within the NUL-terminated pattern.
                    a = unsafe { pattern_byte(pattern, class_index) };
                    class_index += 1;
                    if a == b']' {
                        break;
                    }
                }

                if malformed {
                    literal = true;
                    d = b'[';
                } else if matched == inverted {
                    class_backtrack = true;
                } else {
                    pat_index = class_index;
                    continue;
                }
            }
            b'\\' => {
                // SAFETY: A backslash before NUL reads the terminating byte, matching upstream;
                // the escaped NUL then terminates the match below.
                d = unsafe { pattern_byte(pattern, pat_index) };
                pat_index += 1;
                literal = true;
            }
            _ => literal = true,
        }

        if literal && c == d {
            if d == 0 {
                return true;
            }
            continue;
        }

        if literal || class_backtrack {
            if !backtrack(back_pat, &mut back_str, &mut pat_index, &mut str_index, c) {
                return false;
            }
        }
    }
}

/// Match a NUL-terminated string against a shell-style glob pattern.
///
/// # Safety
///
/// Both pointers must reference valid NUL-terminated strings that remain readable for the call.
/// This is the historical C ABI contract.
#[export]
pub unsafe extern "C" fn glob_match(pat: *const c_char, str_: *const c_char) -> bool {
    // SAFETY: The caller guarantees that both arguments are valid NUL-terminated strings.
    unsafe { glob_match_str_impl(pat.cast(), str_.cast(), 0, false) }
}

/// Match a length-bounded string against a shell-style glob pattern.
///
/// # Safety
///
/// `pat` must be a valid NUL-terminated string and `str_` must be readable for `len` bytes. A NUL
/// byte before `len` still terminates the string, exactly as upstream.
#[export]
pub unsafe extern "C" fn glob_match_len(
    pat: *const c_char,
    str_: *const c_char,
    len: usize,
) -> bool {
    // SAFETY: The caller guarantees the pattern C-string and bounded string pointer contracts.
    unsafe { glob_match_str_impl(pat.cast(), str_.cast(), len, true) }
}

kernel::export_c_symbol!(glob_match);
kernel::export_c_symbol!(glob_match_len);

struct GlobModule;

impl kernel::Module for GlobModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: GlobModule,
    name: "glob",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "glob(7) matching implemented in Rust",
    license: "Dual MIT/GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(glob_rust)]
mod tests {
    use super::*;

    unsafe fn matches(pat: &'static [u8], text: &'static str) -> bool {
        unsafe { glob_match(pat.as_ptr().cast(), text.as_ptr().cast()) }
    }

    #[test]
    fn literals_wildcards_and_backtracking_match_upstream_contract() {
        assert!(unsafe { matches(b"*.[ch]\0", "file.c\0") });
        assert!(unsafe { matches(b"*.[ch]\0", "file.h\0") });
        assert!(!unsafe { matches(b"*.[ch]\0", "file.rs\0") });
        assert!(unsafe { matches(b"*aaaaa\0", "aaaaaaaaaa\0") });
        assert!(unsafe { matches(b"a*c*e\0", "abcde\0") });
        assert!(!unsafe { matches(b"a*c*e\0", "abcdef\0") });
        assert!(unsafe { matches(b"?\0", "x\0") });
        assert!(!unsafe { matches(b"?\0", "\0") });
    }

    #[test]
    fn classes_ranges_inversion_and_escapes_match_upstream_contract() {
        assert!(unsafe { matches(b"[a-c]\0", "b\0") });
        assert!(!unsafe { matches(b"[a-c]\0", "d\0") });
        assert!(unsafe { matches(b"[!a-c]\0", "d\0") });
        assert!(!unsafe { matches(b"[!a-c]\0", "b\0") });
        assert!(unsafe { matches(b"[]a]\0", "]\0") });
        assert!(unsafe { matches(b"\\*\0", "*\0") });
        assert!(unsafe { matches(b"\\[\0", "[\0") });
        assert!(!unsafe { matches(b"[\\]]\0", "]\0") });
    }

    #[test]
    fn malformed_classes_are_literal_as_upstream() {
        assert!(unsafe { matches(b"[\0", "[\0") });
        assert!(unsafe { matches(b"[abc\0", "[abc\0") });
        assert!(!unsafe { matches(b"[abc\0", "a\0") });
        assert!(unsafe { matches(b"[a-\0", "[a-\0") });
    }

    #[test]
    fn length_bounded_strings_stop_at_len_but_nul_still_terminates() {
        let pat = b"abc\0";
        let text = b"abcXYZ";
        assert!(unsafe { glob_match_len(pat.as_ptr().cast(), text.as_ptr().cast(), 3) });
        assert!(!unsafe { glob_match_len(pat.as_ptr().cast(), text.as_ptr().cast(), 4) });
        let embedded_nul = b"ab\0tail";
        assert!(!unsafe { glob_match_len(pat.as_ptr().cast(), embedded_nul.as_ptr().cast(), 2) });
        let short_pat = b"ab\0";
        assert!(unsafe { glob_match_len(short_pat.as_ptr().cast(), embedded_nul.as_ptr().cast(), 2) });
    }
}
