// SPDX-License-Identifier: GPL-2.0-only
/*
 * Simple encoder primitives for ASN.1 BER/DER/CER
 *
 * Copyright (C) 2019 James.Bottomley@HansenPartnership.com
 *
 * Pure-Rust migration of upstream Linux 7.3.7 `lib/asn1_encoder.c`.
 * The integration uses `rust_helper_warn_message()` because upstream calls
 * formatted `WARN(condition, "literal")`; plain `WARN_ON` cannot preserve the
 * warning-message side effect. The helper is warning-boundary infrastructure
 * only and contains no ASN.1 encoding logic.
 */

//! Simple encoder primitives for ASN.1 BER/DER/CER.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uchar, c_void};
use kernel::prelude::*;

/* Negative errno ABI value. `bindings::EINVAL` is positive; negate exactly
 * once here and thereafter use `EINVAL` without a second negation. */
const EINVAL: c_int = -(bindings::EINVAL as c_int);

#[inline(always)]
unsafe fn err_ptr(err: c_int) -> *mut c_uchar {
    // SAFETY: the helper transcribes the kernel `ERR_PTR` primitive.
    unsafe { bindings::ERR_PTR(err as c_long) as *mut c_uchar }
}

#[inline(always)]
unsafe fn is_err(ptr: *const c_uchar) -> bool {
    // SAFETY: the helper only classifies the pointer value.
    unsafe { bindings::IS_ERR(ptr as *const c_void) }
}

#[inline(always)]
unsafe fn warn_message(cond: bool, msg: &'static [u8]) -> bool {
    // SAFETY: every call site passes a static NUL-terminated byte string;
    // the helper evaluates C WARN(cond, "%s", msg) and preserves its result.
    unsafe { bindings::warn_message(cond, msg.as_ptr() as *const c_char) }
}

#[inline(always)]
fn ptr_distance(end: *const c_uchar, start: *const c_uchar) -> usize {
    (end as usize).wrapping_sub(start as usize)
}

#[inline(always)]
fn data_len(end_data: *const c_uchar, data: *const c_uchar) -> c_int {
    ptr_distance(end_data, data) as c_int
}

#[inline(always)]
fn tag(class: u32, cp: u32, tag: u32) -> c_uchar {
    ((class << 6) | (cp << 5) | tag) as c_uchar
}

#[inline(always)]
fn tagn(class: u32, cp: u32, tagnum: u32) -> c_uchar {
    ((class << 6) | (cp << 5) | tagnum) as c_uchar
}

/// asn1_encode_integer() - encode positive integer to ASN.1
/// @data:	pointer to the pointer to the data
/// @end_data:	end of data pointer, points one beyond last usable byte in @data
/// @integer:	integer to be encoded
///
/// This is a simplified encoder: it only currently does
/// positive integers, but it should be simple enough to add the
/// negative case if a use comes along.
///
/// # Safety
///
/// `data` and `end_data` must describe the writable output buffer exactly as
/// in the upstream C API, or `data` must be an upstream error pointer.
#[no_mangle]
pub unsafe extern "C" fn asn1_encode_integer(
    data: *mut c_uchar,
    end_data: *const c_uchar,
    integer: i64,
) -> *mut c_uchar {
    if unsafe { warn_message(integer < 0, b"BUG: integer encode only supports positive integers\0") } {
        return unsafe { err_ptr(EINVAL) };
    }

    if unsafe { is_err(data as *const c_uchar) } {
        return data;
    }

    let mut data_len: c_int = data_len(end_data, data as *const c_uchar);
    let mut d: *mut c_uchar = unsafe { data.add(2) };
    let mut found: bool = false;
    let mut i: c_int;

    /* need at least 3 bytes for tag, length and integer encoding */
    if data_len < 3 {
        return unsafe { err_ptr(EINVAL) };
    }

    /* remaining length where at d (the start of the integer encoding) */
    data_len -= 2;

    unsafe {
        *data.add(0) = tag(
            bindings::asn1_class_ASN1_UNIV,
            bindings::asn1_method_ASN1_PRIM,
            bindings::asn1_tag_ASN1_INT,
        );
    }
    if integer == 0 {
        unsafe {
            *d = 0;
            d = d.add(1);
        }
    } else {
        i = core::mem::size_of::<i64>() as c_int;
        while i > 0 {
            let byte: c_int = (integer >> (8 * (i - 1))) as c_int;

            if !found && byte == 0 {
                i -= 1;
                continue;
            }

            /*
             * for a positive number the first byte must have bit
             * 7 clear in two's complement (otherwise it's a
             * negative number) so prepend a leading zero if
             * that's not the case
             */
            if !found && (byte & 0x80) != 0 {
                /*
                 * no check needed here, we already know we
                 * have len >= 1
                 */
                unsafe {
                    *d = 0;
                    d = d.add(1);
                }
                data_len -= 1;
            }

            found = true;
            if data_len == 0 {
                return unsafe { err_ptr(EINVAL) };
            }

            unsafe {
                *d = byte as c_uchar;
                d = d.add(1);
            }
            data_len -= 1;

            i -= 1;
        }
    }

    unsafe {
        *data.add(1) = ptr_distance(d, data as *const c_uchar).wrapping_sub(2) as c_uchar;
    }

    d
}
kernel::export_c_symbol_gpl!(asn1_encode_integer);

/* calculate the base 128 digit values setting the top bit of the first octet */
unsafe fn asn1_encode_oid_digit(
    data_io: *mut *mut c_uchar,
    data_len_io: *mut c_int,
    mut oid: u32,
) -> c_int {
    let mut data: *mut c_uchar = unsafe { *data_io };
    let mut start: c_int = 7 + 7 + 7 + 7;
    let mut ret: c_int = 0;

    if unsafe { *data_len_io } < 1 {
        return EINVAL;
    }

    /* quick case */
    if oid == 0 {
        unsafe {
            *data = 0x80;
            data = data.add(1);
            *data_len_io -= 1;
            *data_io = data;
        }
        return ret;
    }

    while (oid >> start) == 0 {
        start -= 7;
    }

    while start > 0 && unsafe { *data_len_io } > 0 {
        let byte: u8 = (oid >> start) as u8;
        oid = oid.wrapping_sub((byte as u32).wrapping_shl(start as u32));
        start -= 7;
        unsafe {
            *data = byte | 0x80;
            data = data.add(1);
            *data_len_io -= 1;
        }
    }

    if unsafe { *data_len_io } > 0 {
        unsafe {
            *data = oid as c_uchar;
            data = data.add(1);
            *data_len_io -= 1;
        }
    } else {
        ret = EINVAL;
    }

    unsafe {
        *data_io = data;
    }
    ret
}

/// asn1_encode_oid() - encode an oid to ASN.1
/// @data:	position to begin encoding at
/// @end_data:	end of data pointer, points one beyond last usable byte in @data
/// @oid:	array of oids
/// @oid_len:	length of oid array
///
/// this encodes an OID up to ASN.1 when presented as an array of OID values
///
/// # Safety
///
/// `oid` must point to `oid_len` readable `u32` elements and the output
/// pointers must satisfy the upstream C contract.
#[no_mangle]
pub unsafe extern "C" fn asn1_encode_oid(
    data: *mut c_uchar,
    end_data: *const c_uchar,
    oid: *const u32,
    oid_len: c_int,
) -> *mut c_uchar {
    if unsafe { warn_message(oid_len < 2, b"OID must have at least two elements\0") } {
        return unsafe { err_ptr(EINVAL) };
    }

    if unsafe { warn_message(oid_len > 32, b"OID is too large\0") } {
        return unsafe { err_ptr(EINVAL) };
    }

    if unsafe { is_err(data as *const c_uchar) } {
        return data;
    }

    let mut data_len: c_int = data_len(end_data, data as *const c_uchar);
    let mut d: *mut c_uchar = unsafe { data.add(2) };
    let mut i: c_int;

    /* need at least 3 bytes for tag, length and OID encoding */
    if data_len < 3 {
        return unsafe { err_ptr(EINVAL) };
    }

    unsafe {
        *data.add(0) = tag(
            bindings::asn1_class_ASN1_UNIV,
            bindings::asn1_method_ASN1_PRIM,
            bindings::asn1_tag_ASN1_OID,
        );
        *d = ((*oid.add(0)).wrapping_mul(40).wrapping_add(*oid.add(1))) as c_uchar;
        d = d.add(1);
    }

    data_len -= 3;

    i = 2;
    while i < oid_len {
        let ret = unsafe { asn1_encode_oid_digit(&mut d, &mut data_len, *oid.add(i as usize)) };
        if ret < 0 {
            return unsafe { err_ptr(ret) };
        }
        i += 1;
    }

    unsafe {
        *data.add(1) = ptr_distance(d, data as *const c_uchar).wrapping_sub(2) as c_uchar;
    }

    d
}
kernel::export_c_symbol_gpl!(asn1_encode_oid);

/// asn1_encode_length() - encode a length to follow an ASN.1 tag
/// @data: pointer to encode at
/// @data_len: pointer to remaining length (adjusted by routine)
/// @len: length to encode
///
/// This routine can encode lengths up to 65535 using the ASN.1 rules.
/// It will accept a negative length and place a zero length tag
/// instead (to keep the ASN.1 valid).  This convention allows other
/// encoder primitives to accept negative lengths as singalling the
/// sequence will be re-encoded when the length is known.
unsafe fn asn1_encode_length(data_io: *mut *mut c_uchar, data_len_io: *mut c_int, len: c_int) -> c_int {
    if unsafe { *data_len_io } < 1 {
        return EINVAL;
    }

    if len < 0 {
        unsafe {
            **data_io = 0;
            *data_io = (*data_io).add(1);
            *data_len_io -= 1;
        }
        return 0;
    }

    if len <= 0x7f {
        unsafe {
            **data_io = len as c_uchar;
            *data_io = (*data_io).add(1);
            *data_len_io -= 1;
        }
        return 0;
    }

    if unsafe { *data_len_io } < 2 {
        return EINVAL;
    }

    if len <= 0xff {
        unsafe {
            **data_io = 0x81;
            *data_io = (*data_io).add(1);
            **data_io = (len & 0xff) as c_uchar;
            *data_io = (*data_io).add(1);
            *data_len_io -= 2;
        }
        return 0;
    }

    if unsafe { *data_len_io } < 3 {
        return EINVAL;
    }

    if len <= 0xffff {
        unsafe {
            **data_io = 0x82;
            *data_io = (*data_io).add(1);
            **data_io = ((len >> 8) & 0xff) as c_uchar;
            *data_io = (*data_io).add(1);
            **data_io = (len & 0xff) as c_uchar;
            *data_io = (*data_io).add(1);
            *data_len_io -= 3;
        }
        return 0;
    }

    if unsafe { warn_message(len > 0xffffff, b"ASN.1 length can't be > 0xffffff\0") } {
        return EINVAL;
    }

    if unsafe { *data_len_io } < 4 {
        return EINVAL;
    }
    unsafe {
        **data_io = 0x83;
        *data_io = (*data_io).add(1);
        **data_io = ((len >> 16) & 0xff) as c_uchar;
        *data_io = (*data_io).add(1);
        **data_io = ((len >> 8) & 0xff) as c_uchar;
        *data_io = (*data_io).add(1);
        **data_io = (len & 0xff) as c_uchar;
        *data_io = (*data_io).add(1);
        *data_len_io -= 4;
    }

    0
}

/// asn1_encode_tag() - add a tag for optional or explicit value
/// @data:	pointer to place tag at
/// @end_data:	end of data pointer, points one beyond last usable byte in @data
/// @tag:	tag to be placed
/// @string:	the data to be tagged
/// @len:	the length of the data to be tagged
///
/// Note this currently only handles short form tags < 31.
/// # Safety
///
/// The recode contract is the upstream in-place contract documented in the C
/// function comment; pointer and buffer ownership are unchanged from C.
#[no_mangle]
pub unsafe extern "C" fn asn1_encode_tag(
    mut data: *mut c_uchar,
    end_data: *const c_uchar,
    tagnum: u32,
    string: *const c_uchar,
    len: c_int,
) -> *mut c_uchar {
    if unsafe { warn_message(tagnum > 30, b"ASN.1 tag can't be > 30\0") } {
        return unsafe { err_ptr(EINVAL) };
    }

    if string.is_null() && unsafe { warn_message(len > 127, b"BUG: recode tag is too big (>127)\0") } {
        return unsafe { err_ptr(EINVAL) };
    }

    if unsafe { is_err(data as *const c_uchar) } {
        return data;
    }

    let mut data_len: c_int = data_len(end_data, data as *const c_uchar);
    let ret: c_int;

    if string.is_null() && len > 0 {
        /*
         * we're recoding, so move back to the start of the
         * tag and install a dummy length because the real
         * data_len should be NULL
         */
        data = unsafe { data.sub(2) };
        data_len = 2;
    }

    if data_len < 2 {
        return unsafe { err_ptr(EINVAL) };
    }

    unsafe {
        *data = tagn(
            bindings::asn1_class_ASN1_CONT,
            bindings::asn1_method_ASN1_CONS,
            tagnum,
        );
        data = data.add(1);
    }
    data_len -= 1;
    ret = unsafe { asn1_encode_length(&mut data, &mut data_len, len) };
    if ret < 0 {
        return unsafe { err_ptr(ret) };
    }

    if string.is_null() {
        return data;
    }

    if len < 0 {
        /* A negative length with a non-NULL source is outside the documented
         * upstream calling contract and would be a huge memcpy in C. Reject it
         * rather than reproducing memory corruption. */
        return unsafe { err_ptr(EINVAL) };
    }

    if data_len < len {
        return unsafe { err_ptr(EINVAL) };
    }

    if len != 0 {
        unsafe {
            core::ptr::copy_nonoverlapping(string, data, len as usize);
            data = data.add(len as usize);
        }
    }

    data
}
kernel::export_c_symbol_gpl!(asn1_encode_tag);

/// asn1_encode_octet_string() - encode an ASN.1 OCTET STRING
/// @data:	pointer to encode at
/// @end_data:	end of data pointer, points one beyond last usable byte in @data
/// @string:	string to be encoded
/// @len:	length of string
///
/// Note ASN.1 octet strings may contain zeros, so the length is obligatory.
/// # Safety
///
/// `string` must be readable for `len` bytes and the output buffer must satisfy
/// the upstream C contract.
#[no_mangle]
pub unsafe extern "C" fn asn1_encode_octet_string(
    mut data: *mut c_uchar,
    end_data: *const c_uchar,
    string: *const c_uchar,
    len: u32,
) -> *mut c_uchar {
    if unsafe { is_err(data as *const c_uchar) } {
        return data;
    }

    let mut data_len: c_int = data_len(end_data, data as *const c_uchar);
    let ret: c_int;

    /* need minimum of 2 bytes for tag and length of zero length string */
    if data_len < 2 {
        return unsafe { err_ptr(EINVAL) };
    }

    unsafe {
        *data = tag(
            bindings::asn1_class_ASN1_UNIV,
            bindings::asn1_method_ASN1_PRIM,
            bindings::asn1_tag_ASN1_OTS,
        );
        data = data.add(1);
    }
    data_len -= 1;

    /* C converts the u32 argument to the helper's int parameter. Preserve that
     * conversion explicitly; the following u32 comparison still rejects lengths
     * not representable in the output buffer exactly as upstream does. */
    ret = unsafe { asn1_encode_length(&mut data, &mut data_len, len as c_int) };
    if ret != 0 {
        return unsafe { err_ptr(ret) };
    }

    if (data_len as u32) < len {
        return unsafe { err_ptr(EINVAL) };
    }

    if len != 0 {
        unsafe {
            core::ptr::copy_nonoverlapping(string, data, len as usize);
            data = data.add(len as usize);
        }
    }

    data
}
kernel::export_c_symbol_gpl!(asn1_encode_octet_string);

/// asn1_encode_sequence() - wrap a byte stream in an ASN.1 SEQUENCE
/// @data:	pointer to encode at
/// @end_data:	end of data pointer, points one beyond last usable byte in @data
/// @seq:	data to be encoded as a sequence
/// @len:	length of the data to be encoded as a sequence
///
/// Fill in a sequence.  To encode in place, pass NULL for @seq and -1
/// for @len; then call again once the length is known (still with NULL
/// for @seq). In order to avoid having to keep both before and after
/// pointers, the repeat expects to be called with @data pointing to
/// where the first encode placed it.
/// # Safety
///
/// The recode contract is the upstream in-place contract documented in the C
/// function comment; pointer and buffer ownership are unchanged from C.
#[no_mangle]
pub unsafe extern "C" fn asn1_encode_sequence(
    mut data: *mut c_uchar,
    end_data: *const c_uchar,
    seq: *const c_uchar,
    len: c_int,
) -> *mut c_uchar {
    if seq.is_null() && unsafe { warn_message(len > 127, b"BUG: recode sequence is too big (>127)\0") } {
        return unsafe { err_ptr(EINVAL) };
    }

    if unsafe { is_err(data as *const c_uchar) } {
        return data;
    }

    let mut data_len: c_int = data_len(end_data, data as *const c_uchar);
    let ret: c_int;

    if seq.is_null() && len >= 0 {
        /*
         * we're recoding, so move back to the start of the
         * sequence and install a dummy length because the
         * real length should be NULL
         */
        data = unsafe { data.sub(2) };
        data_len = 2;
    }

    if data_len < 2 {
        return unsafe { err_ptr(EINVAL) };
    }

    unsafe {
        *data = tag(
            bindings::asn1_class_ASN1_UNIV,
            bindings::asn1_method_ASN1_CONS,
            bindings::asn1_tag_ASN1_SEQ,
        );
        data = data.add(1);
    }
    data_len -= 1;

    ret = unsafe { asn1_encode_length(&mut data, &mut data_len, len) };
    if ret != 0 {
        return unsafe { err_ptr(ret) };
    }

    if seq.is_null() {
        return data;
    }

    if len < 0 {
        /* As in asn1_encode_tag, do not reproduce upstream's catastrophic
         * huge-memcpy behavior for this outside-contract input combination. */
        return unsafe { err_ptr(EINVAL) };
    }

    if data_len < len {
        return unsafe { err_ptr(EINVAL) };
    }

    if len != 0 {
        unsafe {
            core::ptr::copy_nonoverlapping(seq, data, len as usize);
            data = data.add(len as usize);
        }
    }

    data
}
kernel::export_c_symbol_gpl!(asn1_encode_sequence);

/// asn1_encode_boolean() - encode a boolean value to ASN.1
/// @data:	pointer to encode at
/// @end_data:	end of data pointer, points one beyond last usable byte in @data
/// @val:	the boolean true/false value
/// # Safety
///
/// `data` and `end_data` must satisfy the upstream output-buffer contract.
#[no_mangle]
pub unsafe extern "C" fn asn1_encode_boolean(
    mut data: *mut c_uchar,
    end_data: *const c_uchar,
    val: bool,
) -> *mut c_uchar {
    if unsafe { is_err(data as *const c_uchar) } {
        return data;
    }

    let mut data_len: c_int = data_len(end_data, data as *const c_uchar);

    /* booleans are 3 bytes: tag, length == 1 and value == 0 or 1 */
    if data_len < 3 {
        return unsafe { err_ptr(EINVAL) };
    }

    unsafe {
        *data = tag(
            bindings::asn1_class_ASN1_UNIV,
            bindings::asn1_method_ASN1_PRIM,
            bindings::asn1_tag_ASN1_BOOL,
        );
        data = data.add(1);
    }
    data_len -= 1;

    unsafe {
        asn1_encode_length(&mut data, &mut data_len, 1);
    }

    unsafe {
        if val {
            *data = 1;
            data = data.add(1);
        } else {
            *data = 0;
            data = data.add(1);
        }
    }

    data
}
kernel::export_c_symbol_gpl!(asn1_encode_boolean);

// Upstream module metadata:
// MODULE_DESCRIPTION("Simple encoder primitives for ASN.1 BER/DER/CER");
// MODULE_LICENSE("GPL");
// This artifact is linked as the replacement library object; no separate Rust
// module object or invented module initialization is introduced.

#[kunit_tests(asn1_encoder_rust)]
mod tests {
    use super::*;

    unsafe fn end_of(buf: &mut [u8]) -> (*mut c_uchar, *const c_uchar) {
        let start = buf.as_mut_ptr() as *mut c_uchar;
        (start, unsafe { start.add(buf.len()) } as *const c_uchar)
    }

    unsafe fn err(v: *mut c_uchar) -> bool {
        unsafe { bindings::IS_ERR(v as *const c_void) }
    }

    unsafe fn pos(ret: *mut c_uchar, start: *mut c_uchar) -> usize {
        unsafe { ret.offset_from(start) as usize }
    }

    #[test]
    fn integer_vectors() {
        let mut buf = [0x5au8; 16];
        let (start, end) = unsafe { end_of(&mut buf) };
        let ret = unsafe { asn1_encode_integer(start, end, 0) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 3);
        assert_eq!(&buf[..3], &[0x02, 0x01, 0x00]);

        let ret = unsafe { asn1_encode_integer(start, end, 127) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 3);
        assert_eq!(&buf[..3], &[0x02, 0x01, 0x7f]);

        let ret = unsafe { asn1_encode_integer(start, end, 128) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 4);
        assert_eq!(&buf[..4], &[0x02, 0x02, 0x00, 0x80]);

        let ret = unsafe { asn1_encode_integer(start, end, 256) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 4);
        assert_eq!(&buf[..4], &[0x02, 0x02, 0x01, 0x00]);
    }

    #[test]
    fn integer_max_and_short_buffer() {
        let mut buf = [0u8; 16];
        let (start, end) = unsafe { end_of(&mut buf) };
        let ret = unsafe { asn1_encode_integer(start, end, i64::MAX) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 10);
        assert_eq!(buf[0], 0x02);
        assert_eq!(buf[1], 8);
        assert_eq!(&buf[2..10], &i64::MAX.to_be_bytes());

        let mut small = [0u8; 2];
        let (small_start, small_end) = unsafe { end_of(&mut small) };
        let ret = unsafe { asn1_encode_integer(small_start, small_end, 1) };
        assert!(unsafe { err(ret) });
    }

    #[test]
    fn oid_vectors_and_zero_digit() {
        let oid: [u32; 4] = [1, 2, 840, 113549];
        let mut buf = [0u8; 16];
        let (start, end) = unsafe { end_of(&mut buf) };
        let ret = unsafe { asn1_encode_oid(start, end, oid.as_ptr(), 4) };
        assert!(!unsafe { err(ret) });
        let len = unsafe { pos(ret, start) };
        assert_eq!(&buf[..len], &[0x06, 0x06, 42, 0x86, 0x48, 0x86, 0xF7, 0x0D]);

        /* Exact upstream edge behavior: an OID digit of zero is emitted as
         * the single byte 0x80 by asn1_encode_oid_digit(). */
        let zero_oid: [u32; 3] = [1, 2, 0];
        let mut zbuf = [0u8; 8];
        let (zstart, zend) = unsafe { end_of(&mut zbuf) };
        let zret = unsafe { asn1_encode_oid(zstart, zend, zero_oid.as_ptr(), 3) };
        assert!(!unsafe { err(zret) });
        let zlen = unsafe { pos(zret, zstart) };
        assert_eq!(&zbuf[..zlen], &[0x06, 0x02, 42, 0x80]);
    }

    #[test]
    fn octet_string_lengths() {
        let payload = [0xaa; 256];
        let mut buf = [0u8; 300];
        let (start, end) = unsafe { end_of(&mut buf) };
        let ret = unsafe { asn1_encode_octet_string(start, end, payload.as_ptr(), 128) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 3 + 128);
        assert_eq!(buf[0], 0x04);
        assert_eq!(buf[1], 0x81);
        assert_eq!(buf[2], 0x80);
        assert_eq!(buf[3], 0xaa);

        let ret = unsafe { asn1_encode_octet_string(start, end, payload.as_ptr(), 256) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 4 + 256);
        assert_eq!(&buf[..4], &[0x04, 0x82, 0x01, 0x00]);
    }

    #[test]
    fn tag_normal_and_recode() {
        let payload = [0xde, 0xad, 0xbe];
        let mut buf = [0u8; 16];
        let (start, end) = unsafe { end_of(&mut buf) };
        let ret = unsafe { asn1_encode_tag(start, end, 0, payload.as_ptr(), 3) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 5);
        assert_eq!(&buf[..5], &[0xa0, 3, 0xde, 0xad, 0xbe]);

        buf = [0u8; 16];
        let (start, end) = unsafe { end_of(&mut buf) };
        let p = unsafe { asn1_encode_tag(start, end, 0, core::ptr::null(), -1) };
        assert!(!unsafe { err(p) });
        assert_eq!(unsafe { pos(p, start) }, 2);
        unsafe {
            *p = 0xde;
            *p.add(1) = 0xad;
            *p.add(2) = 0xbe;
        }
        let p2 = unsafe { asn1_encode_tag(p, end, 0, core::ptr::null(), 3) };
        assert!(!unsafe { err(p2) });
        assert_eq!(p2, p);
        assert_eq!(buf[0], 0xa0);
        assert_eq!(buf[1], 3);
        assert_eq!(&buf[2..5], &[0xde, 0xad, 0xbe]);
    }

    #[test]
    fn sequence_recode() {
        let mut buf = [0u8; 32];
        let (start, end) = unsafe { end_of(&mut buf) };
        let p = unsafe { asn1_encode_sequence(start, end, core::ptr::null(), -1) };
        assert!(!unsafe { err(p) });
        assert_eq!(unsafe { pos(p, start) }, 2);

        let p1 = unsafe { asn1_encode_boolean(p, end, true) };
        assert!(!unsafe { err(p1) });
        let payload = [0x00u8, 0xffu8];
        let p2 = unsafe { asn1_encode_octet_string(p1, end, payload.as_ptr(), 2) };
        assert!(!unsafe { err(p2) });
        let seq_len = unsafe { p2.offset_from(p) as c_int };
        let p3 = unsafe { asn1_encode_sequence(p, end, core::ptr::null(), seq_len) };
        assert!(!unsafe { err(p3) });
        assert_eq!(p3, p);
        assert_eq!(buf[0], 0x30);
        assert_eq!(buf[1], 7);
        assert_eq!(&buf[2..5], &[0x01, 0x01, 0x01]);
        assert_eq!(&buf[5..9], &[0x04, 0x02, 0x00, 0xff]);
    }

    #[test]
    fn boolean_and_error_pointer_passthrough() {
        let mut buf = [0u8; 8];
        let (start, end) = unsafe { end_of(&mut buf) };
        let ret = unsafe { asn1_encode_boolean(start, end, true) };
        assert!(!unsafe { err(ret) });
        assert_eq!(unsafe { pos(ret, start) }, 3);
        assert_eq!(&buf[..3], &[0x01, 0x01, 0x01]);
        let ret = unsafe { asn1_encode_boolean(start, end, false) };
        assert!(!unsafe { err(ret) });
        assert_eq!(&buf[..3], &[0x01, 0x01, 0x00]);

        let ep = unsafe { err_ptr(EINVAL) };
        assert_eq!(unsafe { asn1_encode_boolean(ep, end, true) }, ep);
        assert_eq!(unsafe { asn1_encode_integer(ep, end, 1) }, ep);
        assert_eq!(unsafe { asn1_encode_octet_string(ep, end, buf.as_ptr(), 0) }, ep);
    }
}
