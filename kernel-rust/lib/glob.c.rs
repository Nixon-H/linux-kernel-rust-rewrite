// SPDX-License-Identifier: (GPL-2.0 OR MIT)
//! Genuine source-level Rust port of Linux 7.3.7 `lib/glob.c`.
//!
//! The object has no semantic undefined externs.  It preserves upstream's
//! iterative one-level `*` backtracking machine exactly, including unsigned
//! byte ordering in character-class ranges, literal treatment of malformed
//! classes, complementation by leading `!` only, no special `/` or leading-dot
//! rules, and length-bounded input in which the cursor may move beyond the
//! bounded end only as a never-dereferenced machine value.  Raw-pointer
//! wrapping arithmetic is used for that contract: the C object performs the
//! same cursor arithmetic, while every actual byte load remains governed by
//! the upstream NUL-string or length-bound contract.
//!
//! `.modinfo` is deliberate allocated object surface in this unit and is
//! emitted byte-exactly in upstream order.  Compiler-generated
//! `.discard.addressable` export metadata is dead link-discarded noise and is
//! intentionally not reproduced.

use kernel::ffi::c_char;
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bool>() == 1);

/// Read one byte from a pattern or input cursor.
///
/// # Safety
///
/// `p` must be readable under the caller's upstream NUL-terminated pattern /
/// bounded-string contract.
#[inline(always)]
unsafe fn read_byte(p: *const c_char) -> u8 {
    // SAFETY: the caller contract makes this byte readable.  Upstream reads
    // both pattern and input through unsigned-char temporaries in the matcher.
    unsafe { core::ptr::read(p.cast::<u8>()) }
}

/// Upstream internal iterative glob matcher.
///
/// # Safety
///
/// `pat` is a readable NUL-terminated pattern.  If `str_end` is null, `str` is
/// a readable NUL-terminated string.  Otherwise bytes of `str` are readable up
/// to, but not including, `str_end`; positions at or beyond that end compare
/// as NUL without being dereferenced.
#[inline(never)]
#[export_name = "glob_match_str"]
pub unsafe extern "C" fn glob_match_str(
    mut pat: *const c_char,
    mut str_: *const c_char,
    str_end: *const c_char,
) -> bool {
    let mut back_pat: *const c_char = core::ptr::null();
    let mut back_str: *const c_char = core::ptr::null();

    loop {
        let c = if !str_end.is_null() && str_ >= str_end {
            0
        } else {
            // SAFETY: the length gate is the exact upstream condition; when it
            // permits the load, the byte is readable under the caller contract.
            unsafe { read_byte(str_) }
        };
        let mut d = unsafe { read_byte(pat) };
        pat = pat.wrapping_add(1);
        str_ = str_.wrapping_add(1);

        let mut backtrack = false;
        match d {
            b'?' => {
                if c == 0 {
                    return false;
                }
            }
            b'*' => {
                // SAFETY: the byte after '*' is part of the NUL-terminated
                // pattern even when it is the terminator itself.
                if unsafe { read_byte(pat) } == 0 {
                    return true;
                }
                back_pat = pat;
                // `--str` both records the zero-length retry point and makes
                // the next outer iteration reconsider the current input byte.
                str_ = str_.wrapping_sub(1);
                back_str = str_;
            }
            b'[' => {
                if c == 0 {
                    return false;
                }

                let mut class_match = false;
                // SAFETY: `pat` is readable pattern storage.  As in upstream,
                // malformed classes are detected before this scan can pass the
                // pattern NUL.
                let inverted = unsafe { read_byte(pat) } == b'!';
                let mut class = if inverted {
                    pat.wrapping_add(1)
                } else {
                    pat
                };
                // SAFETY: same class-byte contract; malformed NUL is handled
                // as data before any beyond-NUL advancement is used.
                let mut a = unsafe { read_byte(class) };
                class = class.wrapping_add(1);
                let mut malformed = false;

                loop {
                    let mut b = a;
                    if a == 0 {
                        malformed = true;
                        break;
                    }

                    // SAFETY: the two-byte range probe remains inside pattern
                    // storage in every well-formed class; a NUL endpoint is
                    // handled as upstream malformed-class data.
                    if unsafe { read_byte(class) } == b'-'
                        && unsafe { read_byte(class.wrapping_add(1)) } != b']'
                    {
                        // SAFETY: same byte contract as the probe.
                        b = unsafe { read_byte(class.wrapping_add(1)) };
                        if b == 0 {
                            malformed = true;
                            break;
                        }
                        class = class.wrapping_add(2);
                    }
                    if a <= c && c <= b {
                        class_match = true;
                    }

                    // This is the exact post-increment loop-update shape of
                    // upstream `(a = *class++) != ']'`.
                    // SAFETY: iteration cannot pass the pattern NUL because
                    // NUL is the malformed-class sentinel handled above.
                    a = unsafe { read_byte(class) };
                    class = class.wrapping_add(1);
                    if a == b']' {
                        break;
                    }
                }

                if malformed {
                    // `d` is still '[': an unterminated/malformed class is a
                    // literal opening bracket, and `pat` remains just after it.
                    if c != d {
                        backtrack = true;
                    }
                } else if class_match == inverted {
                    backtrack = true;
                } else {
                    pat = class;
                }
            }
            b'\\' => {
                // SAFETY: the byte after a backslash is part of the pattern
                // storage even when it is the terminating NUL.
                d = unsafe { read_byte(pat) };
                pat = pat.wrapping_add(1);
                if c == d {
                    if d == 0 {
                        return true;
                    }
                } else {
                    backtrack = true;
                }
            }
            _ => {
                if c == d {
                    if d == 0 {
                        return true;
                    }
                } else {
                    backtrack = true;
                }
            }
        }

        if backtrack {
            if c == 0 || back_pat.is_null() {
                return false;
            }
            pat = back_pat;
            back_str = back_str.wrapping_add(1);
            str_ = back_str;
        }
    }
}

/// Shell-style glob match of an entire NUL-terminated string.
///
/// # Safety
///
/// Upstream C ABI contract: both pointers reference readable NUL-terminated
/// strings.
#[inline(never)]
#[export]
pub unsafe extern "C" fn glob_match(pat: *const c_char, str_: *const c_char) -> bool {
    // SAFETY: null end selects the upstream unbounded NUL-terminated form.
    unsafe { glob_match_str(pat, str_, core::ptr::null()) }
}

/// Shell-style glob match of a length-bounded string.
///
/// # Safety
///
/// Upstream C ABI contract: `pat` is NUL-terminated and `len` bytes beginning
/// at `str_` are readable.  A NUL within the bound still terminates the input.
#[inline(never)]
#[export]
pub unsafe extern "C" fn glob_match_len(
    pat: *const c_char,
    str_: *const c_char,
    len: usize,
) -> bool {
    // SAFETY: the end is the exact upstream cursor+len composition.  Matching
    // never dereferences at or beyond that end.
    unsafe { glob_match_str(pat, str_, str_.wrapping_add(len)) }
}

// Byte-exact upstream `.modinfo` contents in oracle order.  `MODULE_LICENSE`
// precedes kbuild's file record, which precedes `MODULE_DESCRIPTION` in the
// active GCC object.  This metadata is allocated module surface even though
// the active configuration links the object built-in; it is not compiler
// discard noise.  Assembly is used for the same reason as export metadata:
// a Rust `#[used]` static would introduce an extra global compiler symbol not
// present in the oracle's externally visible object interface.
core::arch::global_asm!(
    ".section \".modinfo\", \"a\"",
    ".asciz \"glob.license=Dual MIT/GPL\"",
    ".asciz \"glob.file=lib/glob\"",
    ".asciz \"glob.description=glob(7) matching\"",
    ".previous",
);

// Upstream export order: glob_match, glob_match_len.  Both are plain
// empty-license/namespace exports.  One assembly item preserves record order.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_glob_match:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad glob_match",
    "__export_symbol_glob_match_len:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad glob_match_len",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_glob_match:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long glob_match",
    "__export_symbol_glob_match_len:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long glob_match_len",
    ".previous",
);
