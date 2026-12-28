// SPDX-License-Identifier: GPL-2.0+ OR BSD-3-Clause
//! Object-verified transcription of Linux 7.3.7 `lib/zstd/common/error_private.c` (batch C).
//!
//! `ZSTD_STRIP_ERROR_STRINGS` is undefined in the verified build.  GCC compiles the upstream
//! switch to a 108-entry absolute-pointer lookup table (`.rodata`, 0x360 bytes) plus the ordered
//! mergeable string pool (`.rodata.str1.1`, 0x527 bytes).  rustc/LLVM instead compresses static
//! pointer tables into 32-bit self-relative entries, so the immutable table and string pool are
//! emitted with exact object-layout assembly here; the lookup logic itself is Rust.

use core::ffi::{c_char, c_int};

// Exact upstream string-pool order and exact 108-entry table relocation order.  Entries not
// associated with a stable error enum point at the "Unspecified error code" string at offset 0.
core::arch::global_asm!(r##"
.section .rodata.str1.1,"aMS",@progbits,1
.Lzstd_error_strings:
.asciz "Unspecified error code"
.asciz "No error detected"
.asciz "Error (generic)"
.asciz "Unknown frame descriptor"
.asciz "Version not supported"
.asciz "Unsupported frame parameter"
.asciz "Frame requires too much memory for decoding"
.asciz "Data corruption detected"
.asciz "Restored data doesn't match checksum"
.asciz "Header of Literals' block doesn't respect format specification"
.asciz "Dictionary is corrupted"
.asciz "Dictionary mismatch"
.asciz "Cannot create Dictionary from provided samples"
.asciz "Unsupported parameter"
.asciz "Unsupported combination of parameters"
.asciz "Parameter is out of bound"
.asciz "tableLog requires too much memory : unsupported"
.asciz "Unsupported max Symbol Value : too large"
.asciz "Specified maxSymbolValue is too small"
.asciz "This mode cannot generate an uncompressed block"
.asciz "pledged buffer stability condition is not respected"
.asciz "Operation not authorized at current processing stage"
.asciz "Context should be init first"
.asciz "Allocation error : not enough memory"
.asciz "workSpace buffer is not large enough"
.asciz "Destination buffer is too small"
.asciz "Src size is incorrect"
.asciz "Operation on NULL destination buffer"
.asciz "Operation made no progress over multiple calls, due to output buffer being full"
.asciz "Operation made no progress over multiple calls, due to input being empty"
.asciz "Frame index is too large"
.asciz "An I/O error occurred when reading/seeking"
.asciz "Destination buffer is wrong"
.asciz "Source buffer is wrong"
.asciz "Block-level external sequence producer returned an error code"
.asciz "External sequences are not valid"

.section .rodata,"a"
.balign 32
.Lzstd_error_table:
CSWTCH.1:
.quad .rodata.str1.1+0x17
.quad .rodata.str1.1+0x29
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x39
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x52
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x68
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x84
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0xb0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0xc9
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0xee
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x12d
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x145
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x159
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x188
.quad .rodata.str1.1+0x19e
.quad .rodata.str1.1+0x1c4
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x1de
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x20e
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x237
.quad .rodata.str1.1+0x25d
.quad .rodata.str1.1+0x28d
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x2c1
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x2f6
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x313
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x338
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x35d
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x37d
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x393
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x3b8
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x408
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x451
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x46a
.quad .rodata.str1.1+0x0
.quad .rodata.str1.1+0x495
.quad .rodata.str1.1+0x4b1
.quad .rodata.str1.1+0x4c8
.quad .rodata.str1.1+0x506
.previous
"##);

#[inline(always)]
unsafe fn error_string_base() -> *const c_char {
    let out: *const c_char;
    // SAFETY: this only materializes the address of immutable assembly-defined rodata in this object.
    unsafe {
        core::arch::asm!(
            "movq $.rodata.str1.1, {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out
}

#[inline(always)]
unsafe fn error_table_base() -> *const *const c_char {
    let out: *const *const c_char;
    // SAFETY: this only materializes the address of immutable assembly-defined rodata in this object.
    unsafe {
        core::arch::asm!(
            "movq $.rodata, {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out
}

/// Return the immutable error string for an upstream `ZSTD_ErrorCode` value.
///
/// This function has no caller-imposed safety requirements; out-of-range and negative values
/// return the same "Unspecified error code" string as upstream.
#[no_mangle]
pub unsafe extern "C" fn ERR_getErrorString(code: c_int) -> *const c_char {
    // SAFETY: the base address denotes immutable rodata with static lifetime in this object.
    let mut result = unsafe { error_string_base() };
    if (code as u32) <= 107 {
        // SAFETY: the unsigned conversion implements the upstream switch's compiled unsigned
        // range test.  Values 0 through 107 are exactly the 108 table entries, so the raw load
        // is in bounds; every entry points to a NUL-terminated immutable string.
        unsafe {
            result = *error_table_base().add(code as usize);
        }
    }
    result
}
