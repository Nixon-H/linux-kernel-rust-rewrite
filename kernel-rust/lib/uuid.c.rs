// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/uuid.c`.
//!
//! The object has three semantic externs: the `_ctype` constant table
//! (shared with `lib/ctype.c`, an explicit migration boundary C file),
//! `get_random_bytes`, and `hex_to_bin` from the hexdump unit.  Composition
//! is upstream's exact call set: byte-index validation through the ctype
//! table, random generation followed by version/variant bit masking, and
//! table-driven parse through the exported hex digit conversion.
//!
//! `__uuid_parse()` is an oracle-local exact-name helper emitted here and
//! localized by the generated objcopy machinery; the parse digit-index table
//! `si.0` is the oracle-local compiler-generated static data name and is
//! likewise emitted exactly and localized.  `guid_index`/`uuid_index` are
//! upstream non-static const data: global but not exported, exactly as in
//! the oracle.  `guid_null`/`uuid_null` are exported const data.
//!
//! The parser's digit arithmetic is in the C int modulo domain and uses
//! explicit wrapping operations because kernel rustc is invoked with
//! overflow checks.  No panic paths, allocation, or runtime helpers are
//! introduced.  Compiler-generated `.discard.addressable` export metadata
//! in the C oracle is dead link-discarded data and is intentionally not
//! reproduced.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uchar};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bindings::guid_t>() == 16);
const _: () = assert!(core::mem::size_of::<bindings::uuid_t>() == 16);
const _: () = assert!(core::mem::size_of::<c_int>() == 4);
const _: () = assert!(core::mem::size_of::<bool>() == 1);

const EINVAL: c_int = 22;

/// Upstream `UUID_STRING_LEN`: digit/dash string length without the NUL.
const UUID_STRING_LEN: usize = 36;

/// Upstream `_D|_X` mask used by the `isxdigit()` composition.
const ISXDIGIT_MASK: u8 = 0x04 | 0x40;

/// Upstream `guid_null`: the all-zero GUID, exported const data.
#[export_name = "guid_null"]
static GUID_NULL: bindings::guid_t = bindings::guid_t { b: [0; 16] };

/// Upstream `uuid_null`: the all-zero UUID, exported const data.
#[export_name = "uuid_null"]
static UUID_NULL: bindings::uuid_t = bindings::uuid_t { b: [0; 16] };

/// Upstream `guid_index`: GUID byte permutation table.  Non-static const in
/// upstream, so the exact symbol remains global but is not exported.
#[export_name = "guid_index"]
static GUID_INDEX: [u8; 16] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];

/// Upstream `uuid_index`: identity byte permutation table.  Non-static const
/// in upstream, so the exact symbol remains global but is not exported.
#[export_name = "uuid_index"]
static UUID_INDEX: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Upstream `__uuid_parse`'s function-local static digit-position table.
///
/// GCC names this function-local static `si.0` in the oracle; the exact
/// dotted compiler-generated name is emitted here and localized by the
/// generated objcopy machinery, matching the oracle binding class.
#[export_name = "si.0"]
static SI: [u8; 16] = [0, 2, 4, 6, 9, 11, 14, 16, 19, 21, 24, 26, 28, 30, 32, 34];

extern "C" {
    /// Incomplete upstream ctype table declaration, indexed 0..=255.
    static _ctype: [u8; 0];
}

/// Upstream `__ismask()` read of the shared ctype table.
///
/// # Safety
///
/// `_ctype` is the kernel's canonical 256-entry table; a byte index is total.
#[inline(always)]
unsafe fn ctype_mask(c: u8) -> u8 {
    // SAFETY: `_ctype` is the kernel's 256-entry ctype table; indexing it by
    // an unsigned char value is exactly the upstream __ismask composition.
    unsafe { core::ptr::read((&raw const _ctype).cast::<u8>().add(c as usize)) }
}

/// Check whether a UUID string follows the canonical format.
///
/// # Safety
///
/// Upstream C ABI contract: `uuid` references at least `UUID_STRING_LEN`
/// readable bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn uuid_is_valid(uuid: *const c_char) -> bool {
    let mut i: usize = 0;
    while i < UUID_STRING_LEN {
        // SAFETY: the upstream counted-string contract covers 36 bytes.
        let c = unsafe { core::ptr::read(uuid.wrapping_add(i)) as u8 };
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if c != b'-' {
                return false;
            }
        } else {
            // isxdigit(): the ctype table mask test, exactly as upstream.
            // SAFETY: byte indexing into the 256-entry table is total.
            if unsafe { ctype_mask(c) } & ISXDIGIT_MASK == 0 {
                return false;
            }
        }
        i = i.wrapping_add(1);
    }
    true
}

/// Generate a random UUID in place.
///
/// # Safety
///
/// Upstream C ABI contract: `uuid` is writable for 16 bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn generate_random_uuid(uuid: *mut c_uchar) {
    // SAFETY: the upstream caller contract makes all 16 bytes writable.
    unsafe {
        bindings::get_random_bytes(uuid.cast::<kernel::ffi::c_void>(), 16);
        // Set UUID version to 4 — truly random generation.
        let b6 = core::ptr::read(uuid.wrapping_add(6));
        core::ptr::write(uuid.wrapping_add(6), (b6 & 0x0f) | 0x40);
        // Set the UUID variant to DCE.
        let b8 = core::ptr::read(uuid.wrapping_add(8));
        core::ptr::write(uuid.wrapping_add(8), (b8 & 0x3f) | 0x80);
    }
}

/// Generate a random GUID in place.
///
/// # Safety
///
/// Upstream C ABI contract: `guid` is writable for 16 bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn generate_random_guid(guid: *mut c_uchar) {
    // SAFETY: the upstream caller contract makes all 16 bytes writable.
    unsafe {
        bindings::get_random_bytes(guid.cast::<kernel::ffi::c_void>(), 16);
        // Set GUID version to 4 — truly random generation.
        let b7 = core::ptr::read(guid.wrapping_add(7));
        core::ptr::write(guid.wrapping_add(7), (b7 & 0x0f) | 0x40);
        // Set the GUID variant to DCE.
        let b8 = core::ptr::read(guid.wrapping_add(8));
        core::ptr::write(guid.wrapping_add(8), (b8 & 0x3f) | 0x80);
    }
}

/// Upstream `__uuid_gen_common`: random fill plus variant bits.
///
/// # Safety
///
/// `b` is writable for 16 bytes under the caller's contract.
#[inline(always)]
unsafe fn uuid_gen_common(b: *mut u8) {
    // SAFETY: the exported callers pass valid 16-byte storage.
    unsafe {
        bindings::get_random_bytes(b.cast::<kernel::ffi::c_void>(), 16);
        // revision 0b10
        let b8 = core::ptr::read(b.wrapping_add(8));
        core::ptr::write(b.wrapping_add(8), (b8 & 0x3f) | 0x80);
    }
}

/// Generate a random version-4 GUID.
///
/// # Safety
///
/// Upstream C ABI contract: `lu` references a valid writable guid_t.
#[inline(never)]
#[export]
pub unsafe extern "C" fn guid_gen(lu: *mut bindings::guid_t) {
    // SAFETY: the upstream caller contract makes the object writable.
    unsafe {
        uuid_gen_common((*lu).b.as_mut_ptr());
        // version 4: random generation.
        let b = (*lu).b.as_mut_ptr();
        let b7 = core::ptr::read(b.wrapping_add(7));
        core::ptr::write(b.wrapping_add(7), (b7 & 0x0f) | 0x40);
    }
}

/// Generate a random version-4 UUID.
///
/// # Safety
///
/// Upstream C ABI contract: `bu` references a valid writable uuid_t.
#[inline(never)]
#[export]
pub unsafe extern "C" fn uuid_gen(bu: *mut bindings::uuid_t) {
    // SAFETY: the upstream caller contract makes the object writable.
    unsafe {
        uuid_gen_common((*bu).b.as_mut_ptr());
        // version 4: random generation.
        let b = (*bu).b.as_mut_ptr();
        let b6 = core::ptr::read(b.wrapping_add(6));
        core::ptr::write(b.wrapping_add(6), (b6 & 0x0f) | 0x40);
    }
}

/// Upstream `__uuid_parse`: parse a validated UUID string through the digit
/// position and byte permutation tables.
///
/// This is an oracle-local helper emitted under its exact name and localized
/// by the generated objcopy machinery.  It deliberately performs no range
/// check on the hex digit results: upstream relies on the prior validation,
/// and the exact `(hi << 4) | lo` int arithmetic is preserved bit for bit.
///
/// # Safety
///
/// Upstream internal contract: `uuid` references a 36-byte canonical UUID
/// string and `b` is writable for 16 bytes.  `ei` references a valid 16-byte
/// permutation table.
#[inline(never)]
#[export_name = "__uuid_parse"]
unsafe extern "C" fn __uuid_parse(uuid: *const c_char, b: *mut u8, ei: *const u8) -> c_int {
    // SAFETY: the upstream string contract covers the validation reads.
    if !unsafe { uuid_is_valid(uuid) } {
        return -EINVAL;
    }

    let mut i: usize = 0;
    while i < 16 {
        // SAFETY: the string contract covers all digit positions in the
        // static table, and b/ei are valid 16-byte storage under the caller
        // contract.  hex_to_bin never yields a negative value here because
        // validation passed, exactly as upstream relies upon.
        unsafe {
            let si = core::ptr::read(SI.as_ptr().wrapping_add(i)) as usize;
            let hi = bindings::hex_to_bin(core::ptr::read(uuid.wrapping_add(si)) as u8);
            let lo = bindings::hex_to_bin(core::ptr::read(uuid.wrapping_add(si + 1)) as u8);
            let index = core::ptr::read(ei.wrapping_add(i)) as usize;
            core::ptr::write(b.wrapping_add(index), ((hi << 4) | lo) as u8);
        }
        i = i.wrapping_add(1);
    }
    0
}

/// Parse a UUID string into a GUID using the GUID byte permutation.
///
/// # Safety
///
/// Upstream C ABI contract: `uuid` references a 36-byte string and `u` a
/// valid writable guid_t.
#[inline(never)]
#[export]
pub unsafe extern "C" fn guid_parse(uuid: *const c_char, u: *mut bindings::guid_t) -> c_int {
    // SAFETY: the upstream contract covers both objects; GUID_INDEX is this
    // object's own exported-composition table.
    unsafe { __uuid_parse(uuid, (*u).b.as_mut_ptr(), GUID_INDEX.as_ptr()) }
}

/// Parse a UUID string into a UUID using the identity byte permutation.
///
/// # Safety
///
/// Upstream C ABI contract: `uuid` references a 36-byte string and `u` a
/// valid writable uuid_t.
#[inline(never)]
#[export]
pub unsafe extern "C" fn uuid_parse(uuid: *const c_char, u: *mut bindings::uuid_t) -> c_int {
    // SAFETY: the upstream contract covers both objects; UUID_INDEX is this
    // object's own exported-composition table.
    unsafe { __uuid_parse(uuid, (*u).b.as_mut_ptr(), UUID_INDEX.as_ptr()) }
}

// Upstream export order, emitted as one assembly item because separate
// global_asm! items are not an ordering mechanism in LLVM integrated-assembler
// output: guid_null, uuid_null, generate_random_uuid, generate_random_guid,
// guid_gen (GPL), uuid_gen (GPL), uuid_is_valid, guid_parse, uuid_parse.
// This is link metadata, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_guid_null:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad guid_null",
    "__export_symbol_uuid_null:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad uuid_null",
    "__export_symbol_generate_random_uuid:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad generate_random_uuid",
    "__export_symbol_generate_random_guid:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad generate_random_guid",
    "__export_symbol_guid_gen:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad guid_gen",
    "__export_symbol_uuid_gen:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad uuid_gen",
    "__export_symbol_uuid_is_valid:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad uuid_is_valid",
    "__export_symbol_guid_parse:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad guid_parse",
    "__export_symbol_uuid_parse:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad uuid_parse",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_guid_null:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long guid_null",
    "__export_symbol_uuid_null:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long uuid_null",
    "__export_symbol_generate_random_uuid:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long generate_random_uuid",
    "__export_symbol_generate_random_guid:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long generate_random_guid",
    "__export_symbol_guid_gen:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long guid_gen",
    "__export_symbol_uuid_gen:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long uuid_gen",
    "__export_symbol_uuid_is_valid:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long uuid_is_valid",
    "__export_symbol_guid_parse:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long guid_parse",
    "__export_symbol_uuid_parse:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long uuid_parse",
    ".previous",
);
