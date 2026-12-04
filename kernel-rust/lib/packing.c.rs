// SPDX-License-Identifier: BSD-3-Clause OR GPL-2.0

//! Rust implementation of Linux's generic bitfield packing and unpacking library.
//!
//! This is a byte-level semantic port of `lib/packing.c`: the logical big-number bit layout,
//! `QUIRK_LITTLE_ENDIAN` byte ordering within 4-byte groups, `QUIRK_LSW32_IS_FIRST` group ordering,
//! and `QUIRK_MSB_ON_THE_RIGHT` per-byte bit reversal are all preserved exactly, including the
//! wrapping `size_t` arithmetic of `calculate_box_addr` and the upstream `WARN` truncation notice
//! (which retains the value after masking, exactly like upstream). Unsafe code is confined to the
//! type-erased buffer/structure C ABI. No C fallback implementation or export shim is used.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};
use kernel::prelude::*;

unsafe extern "C" {
    /// Upstream bit-reversal table exported by the migrated bitrev implementation. Runtime
    /// `bitrev8()` performs exactly this lookup.
    static byte_rev_table: [u8; 256];
}

const BITS_PER_BYTE: usize = 8;
const QUIRK_MSB_ON_THE_RIGHT: u8 = 1;
const QUIRK_LITTLE_ENDIAN: u8 = 2;
const QUIRK_LSW32_IS_FIRST: u8 = 4;

#[inline]
fn einval() -> c_int {
    -(bindings::EINVAL as c_int)
}

#[inline]
fn erange() -> c_int {
    -(bindings::ERANGE as c_int)
}

#[inline]
fn bitrev8(byte: u8) -> u8 {
    // SAFETY: the table is a static 256-entry export and every u8 is a valid index.
    unsafe { byte_rev_table[byte as usize] }
}

/// `GENMASK_ULL` for inputs already bounded below 64 bits, as all uses here are.
#[inline]
fn genmask_ull(high: usize, low: usize) -> u64 {
    (u64::MAX >> (63 - high)) & (u64::MAX << low)
}

/// `GENMASK` truncated to the byte width used by the box mask; inputs are below 8 here.
#[inline]
fn genmask_u8(high: usize, low: usize) -> u8 {
    ((u32::MAX >> (31 - high)) & (u32::MAX << low)) as u8
}

/// Determine the physical location of a logical byte in the buffer, exactly as upstream.
///
/// The arithmetic deliberately uses wrapping `usize` operations because upstream performs these
/// computations in unsigned `size_t` arithmetic, including for buffer lengths that are not
/// multiples of four.
#[inline]
fn calculate_box_addr(box_: usize, len: usize, quirks: u8) -> usize {
    let this_group = box_ / 4;

    let offset_of_group = if quirks & QUIRK_LSW32_IS_FIRST != 0 {
        this_group.wrapping_mul(4)
    } else {
        len.wrapping_sub(this_group.wrapping_add(1).wrapping_mul(4))
    };

    let group_size = core::cmp::min(4usize, len.wrapping_sub(offset_of_group));

    let offset_in_group = if quirks & QUIRK_LITTLE_ENDIAN != 0 {
        box_.wrapping_sub(this_group.wrapping_mul(4))
    } else {
        group_size
            .wrapping_sub(box_.wrapping_sub(this_group.wrapping_mul(4)))
            .wrapping_sub(1)
    };

    offset_of_group.wrapping_add(offset_in_group)
}

struct BoxProjection {
    box_end_bit: usize,
    proj_end_bit: usize,
    proj_mask: u64,
    box_mask: u8,
    box_addr: usize,
}

#[inline]
fn box_projection(
    box_: usize,
    startbit: usize,
    endbit: usize,
    plogical_first_u8: usize,
    plogical_last_u8: usize,
    pbuflen: usize,
    quirks: u8,
) -> BoxProjection {
    let box_start_bit = if box_ == plogical_first_u8 {
        startbit % BITS_PER_BYTE
    } else {
        7
    };
    let box_end_bit = if box_ == plogical_last_u8 {
        endbit % BITS_PER_BYTE
    } else {
        0
    };

    let proj_start_bit = box_
        .wrapping_mul(BITS_PER_BYTE)
        .wrapping_add(box_start_bit)
        .wrapping_sub(endbit);
    let proj_end_bit = box_
        .wrapping_mul(BITS_PER_BYTE)
        .wrapping_add(box_end_bit)
        .wrapping_sub(endbit);

    BoxProjection {
        box_end_bit,
        proj_end_bit,
        proj_mask: genmask_ull(proj_start_bit, proj_end_bit),
        box_mask: genmask_u8(box_start_bit, box_end_bit),
        box_addr: calculate_box_addr(box_, pbuflen, quirks),
    }
}

/// # Safety
///
/// `pbuf` must be writable for `pbuflen` bytes and the bit range must satisfy the upstream
/// validation contract.
unsafe fn pack_impl(
    pbuf: *mut c_void,
    uval: u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) {
    let plogical_first_u8 = startbit / BITS_PER_BYTE;
    let plogical_last_u8 = endbit / BITS_PER_BYTE;
    let value_width = startbit - endbit + 1;

    // Upstream WARN(): in configurations without CONFIG_BUG this produces no output, exactly like
    // the C macro. With CONFIG_BUG the warning splat is emitted; the runtime values are not part
    // of the Rust bug-table metadata, but the truncated-write behavior is identical either way.
    if value_width < 64 && uval >= (1u64 << value_width) {
        kernel::warn_flags!(
            "uval does not fit inside the packing bitfield - will truncate",
            0
        );
    }

    let mut box_ = plogical_first_u8;
    loop {
        let proj = box_projection(
            box_,
            startbit,
            endbit,
            plogical_first_u8,
            plogical_last_u8,
            pbuflen,
            quirks,
        );

        let mut pval = uval & proj.proj_mask;
        pval = pval.wrapping_shr(proj.proj_end_bit as u32);
        pval = pval.wrapping_shl(proj.box_end_bit as u32);

        let mut box_mask = proj.box_mask;
        if quirks & QUIRK_MSB_ON_THE_RIGHT != 0 {
            pval = bitrev8(pval as u8) as u64;
            box_mask = bitrev8(box_mask);
        }

        // SAFETY: `box_addr` lies within the writable buffer for all inputs satisfying the
        // upstream validation contract. The byte OR-assignment truncates the u64 projection to
        // u8 exactly like the C implicit conversion.
        unsafe {
            let byte = pbuf.cast::<u8>().add(proj.box_addr);
            *byte &= !box_mask;
            *byte |= pval as u8;
        }

        if box_ == plogical_last_u8 {
            break;
        }
        box_ -= 1;
    }
}

/// Pack a u64 number into a bitfield of a buffer.
///
/// # Safety
///
/// `pbuf` must be writable for `pbuflen` bytes.
#[export]
pub unsafe extern "C" fn pack(
    pbuf: *mut c_void,
    uval: u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) -> c_int {
    if startbit < endbit || startbit >= BITS_PER_BYTE * pbuflen {
        return einval();
    }
    if startbit - endbit >= 64 {
        return erange();
    }

    // SAFETY: the caller contract above is exactly the upstream one, and validation passed.
    unsafe { pack_impl(pbuf, uval, startbit, endbit, pbuflen, quirks) };
    0
}

kernel::export_c_symbol!(pack);

/// # Safety
///
/// `pbuf` must be readable for `pbuflen` bytes and `uval` must be valid for write.
unsafe fn unpack_impl(
    pbuf: *const c_void,
    uval: *mut u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) {
    let plogical_first_u8 = startbit / BITS_PER_BYTE;
    let plogical_last_u8 = endbit / BITS_PER_BYTE;

    // SAFETY: `uval` is valid for write under the caller contract.
    unsafe { *uval = 0 };

    let mut box_ = plogical_first_u8;
    loop {
        let proj = box_projection(
            box_,
            startbit,
            endbit,
            plogical_first_u8,
            plogical_last_u8,
            pbuflen,
            quirks,
        );

        // SAFETY: `box_addr` lies within the readable buffer for valid inputs.
        let mut pval = unsafe { pbuf.cast::<u8>().add(proj.box_addr).read() } as u64;

        if quirks & QUIRK_MSB_ON_THE_RIGHT != 0 {
            pval = bitrev8(pval as u8) as u64;
        }

        pval &= proj.box_mask as u64;
        pval = pval.wrapping_shr(proj.box_end_bit as u32);
        pval = pval.wrapping_shl(proj.proj_end_bit as u32);

        // SAFETY: `uval` remains valid for write.
        unsafe {
            *uval &= !proj.proj_mask;
            *uval |= pval;
        }

        if box_ == plogical_last_u8 {
            break;
        }
        box_ -= 1;
    }
}

/// Unpack a u64 number from a packed buffer.
///
/// # Safety
///
/// `pbuf` must be readable for `pbuflen` bytes and `uval` must be valid for write.
#[export]
pub unsafe extern "C" fn unpack(
    pbuf: *const c_void,
    uval: *mut u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) -> c_int {
    if startbit < endbit || startbit >= BITS_PER_BYTE * pbuflen {
        return einval();
    }
    let value_width = startbit - endbit + 1;
    if value_width > 64 {
        return erange();
    }

    // SAFETY: the caller contract above is exactly the upstream one, and validation passed.
    unsafe { unpack_impl(pbuf, uval, startbit, endbit, pbuflen, quirks) };
    0
}

kernel::export_c_symbol!(unpack);

/// Convert numbers between packed and unpacked format (deprecated upstream interface).
///
/// # Safety
///
/// Combines the `pack`/`unpack` caller contracts depending on `op`.
#[export]
pub unsafe extern "C" fn packing(
    pbuf: *mut c_void,
    uval: *mut u64,
    startbit: c_int,
    endbit: c_int,
    pbuflen: usize,
    op: bindings::packing_op,
    quirks: u8,
) -> c_int {
    if op == bindings::packing_op_PACK {
        // SAFETY: `uval` is valid for read under the caller contract, and `pack` receives the
        // exact upstream arguments.
        return unsafe {
            pack(
                pbuf,
                *uval,
                startbit as usize,
                endbit as usize,
                pbuflen,
                quirks,
            )
        };
    }

    // SAFETY: identical argument forwarding to upstream.
    unsafe {
        unpack(
            pbuf,
            uval,
            startbit as usize,
            endbit as usize,
            pbuflen,
            quirks,
        )
    }
}

kernel::export_c_symbol!(packing);

/// # Safety
///
/// `ustruct` must be readable for `field_offset + field_size` bytes.
#[inline]
unsafe fn ustruct_field_to_u64(ustruct: *const c_void, field_offset: usize, field_size: usize) -> u64 {
    // SAFETY: `read_unaligned` preserves the exact value bytes of upstream's possibly unaligned
    // typed loads while avoiding Rust alignment requirements on the type-erased ABI.
    unsafe {
        match field_size {
            1 => u64::from(ustruct.cast::<u8>().byte_add(field_offset).read_unaligned()),
            2 => u64::from(ustruct.cast::<u16>().byte_add(field_offset).read_unaligned()),
            4 => u64::from(ustruct.cast::<u32>().byte_add(field_offset).read_unaligned()),
            _ => ustruct.cast::<u64>().byte_add(field_offset).read_unaligned(),
        }
    }
}

/// # Safety
///
/// `ustruct` must be writable for `field_offset + field_size` bytes.
#[inline]
unsafe fn u64_to_ustruct_field(
    ustruct: *mut c_void,
    field_offset: usize,
    field_size: usize,
    uval: u64,
) {
    // SAFETY: same type-erased contract as upstream; the narrowing casts truncate exactly like
    // the C assignments.
    unsafe {
        match field_size {
            1 => ustruct
                .cast::<u8>()
                .byte_add(field_offset)
                .write_unaligned(uval as u8),
            2 => ustruct
                .cast::<u16>()
                .byte_add(field_offset)
                .write_unaligned(uval as u16),
            4 => ustruct
                .cast::<u32>()
                .byte_add(field_offset)
                .write_unaligned(uval as u32),
            _ => ustruct
                .cast::<u64>()
                .byte_add(field_offset)
                .write_unaligned(uval),
        }
    }
}

macro_rules! pack_fields_impl {
    ($name:ident, $field_ty:ty) => {
        /// Pack an array of fields, exactly as upstream.
        ///
        /// # Safety
///
        /// `pbuf` must be writable for `pbuflen` bytes, `ustruct` readable for the structure size,
        /// and `fields` readable for `num_fields` entries.
        #[export]
        pub unsafe extern "C" fn $name(
            pbuf: *mut c_void,
            pbuflen: usize,
            ustruct: *const c_void,
            fields: *const $field_ty,
            num_fields: usize,
            quirks: u8,
        ) {
            for index in 0..num_fields {
                // SAFETY: `index` is within the caller-provided array.
                let field = unsafe { fields.add(index).read() };
                // SAFETY: the caller guarantees the structure covers this field.
                let uval = unsafe {
                    ustruct_field_to_u64(ustruct, field.offset as usize, field.size as usize)
                };
                // SAFETY: same upstream contract; validation belongs to the compile-time macros
                // in the C header, not to this runtime entry point.
                unsafe {
                    pack_impl(
                        pbuf,
                        uval,
                        field.startbit as usize,
                        field.endbit as usize,
                        pbuflen,
                        quirks,
                    )
                };
            }
        }
    };
}

macro_rules! unpack_fields_impl {
    ($name:ident, $field_ty:ty) => {
        /// Unpack an array of fields, exactly as upstream.
        ///
        /// # Safety
///
        /// `pbuf` must be readable for `pbuflen` bytes, `ustruct` writable for the structure size,
        /// and `fields` readable for `num_fields` entries.
        #[export]
        pub unsafe extern "C" fn $name(
            pbuf: *const c_void,
            pbuflen: usize,
            ustruct: *mut c_void,
            fields: *const $field_ty,
            num_fields: usize,
            quirks: u8,
        ) {
            for index in 0..num_fields {
                // SAFETY: `index` is within the caller-provided array.
                let field = unsafe { fields.add(index).read() };
                let mut uval = 0u64;
                // SAFETY: same upstream contract as above.
                unsafe {
                    unpack_impl(
                        pbuf,
                        &mut uval,
                        field.startbit as usize,
                        field.endbit as usize,
                        pbuflen,
                        quirks,
                    );
                    u64_to_ustruct_field(ustruct, field.offset as usize, field.size as usize, uval);
                }
            }
        }
    };
}

pack_fields_impl!(pack_fields_u8, bindings::packed_field_u8);
pack_fields_impl!(pack_fields_u16, bindings::packed_field_u16);
unpack_fields_impl!(unpack_fields_u8, bindings::packed_field_u8);
unpack_fields_impl!(unpack_fields_u16, bindings::packed_field_u16);

kernel::export_c_symbol!(pack_fields_u8);
kernel::export_c_symbol!(pack_fields_u16);
kernel::export_c_symbol!(unpack_fields_u8);
kernel::export_c_symbol!(unpack_fields_u16);

struct PackingModule;

impl kernel::Module for PackingModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: PackingModule,
    name: "packing",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Generic bitfield packing and unpacking implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(packing_rust)]
mod tests {
    use super::*;

    struct Case {
        pbuf: &'static [u8],
        uval: u64,
        startbit: usize,
        endbit: usize,
        quirks: u8,
    }

    const MAGIC: u64 = 0xcafedeadbeefcafe;

    const CASES: &[Case] = &[
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0xca, 0xfe, 0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: 0,
        },
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0xbe, 0xef, 0xca, 0xfe, 0xca, 0xfe, 0xde, 0xad, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: QUIRK_LSW32_IS_FIRST,
        },
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0xad, 0xde, 0xfe, 0xca, 0xfe, 0xca, 0xef, 0xbe, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: QUIRK_LITTLE_ENDIAN,
        },
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0xfe, 0xca, 0xef, 0xbe, 0xad, 0xde, 0xfe, 0xca, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
        },
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0x53, 0x7f, 0x7b, 0xb5, 0x7d, 0xf7, 0x53, 0x7f, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: QUIRK_MSB_ON_THE_RIGHT,
        },
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0x7d, 0xf7, 0x53, 0x7f, 0x53, 0x7f, 0x7b, 0xb5, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST,
        },
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0xb5, 0x7b, 0x7f, 0x53, 0x7f, 0x53, 0xf7, 0x7d, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LITTLE_ENDIAN,
        },
        Case {
            pbuf: &[
                0x00, 0x00, 0x00, 0x00, 0x7f, 0x53, 0xf7, 0x7d, 0xb5, 0x7b, 0x7f, 0x53, 0x00,
                0x00, 0x00, 0x00,
            ],
            uval: MAGIC,
            startbit: 95,
            endbit: 32,
            quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
        },
    ];

    #[test]
    fn magic_value_round_trips_match_upstream_vectors() {
        for case in CASES {
            let mut buf = [0u8; 16];
            assert_eq!(
                unsafe {
                    pack(
                        buf.as_mut_ptr().cast(),
                        case.uval,
                        case.startbit,
                        case.endbit,
                        buf.len(),
                        case.quirks,
                    )
                },
                0
            );
            assert_eq!(&buf[..], case.pbuf);

            let mut uval = 0u64;
            assert_eq!(
                unsafe {
                    unpack(
                        buf.as_ptr().cast(),
                        &mut uval,
                        case.startbit,
                        case.endbit,
                        buf.len(),
                        case.quirks,
                    )
                },
                0
            );
            assert_eq!(uval, case.uval);
        }
    }

    #[test]
    fn validation_rejects_inverted_out_of_range_and_too_wide_fields() {
        let mut buf = [0u8; 8];
        assert_eq!(
            unsafe { pack(buf.as_mut_ptr().cast(), 0, 4, 5, buf.len(), 0) },
            einval()
        );
        assert_eq!(
            unsafe { pack(buf.as_mut_ptr().cast(), 0, 64, 0, buf.len(), 0) },
            einval()
        );
        let mut wide = [0u8; 16];
        assert_eq!(
            unsafe { pack(wide.as_mut_ptr().cast(), 0, 64, 0, wide.len(), 0) },
            erange()
        );
        assert_eq!(
            unsafe { pack(wide.as_mut_ptr().cast(), 0, 63, 0, wide.len(), 0) },
            0
        );
        let mut uval = 0u64;
        assert_eq!(
            unsafe { unpack(wide.as_ptr().cast(), &mut uval, 64, 0, wide.len(), 0) },
            erange()
        );
        assert_eq!(
            unsafe { unpack(buf.as_ptr().cast(), &mut uval, 63, 0, buf.len(), 0) },
            0
        );
    }

    #[test]
    fn narrow_fields_pack_and_unpack_exact_bits() {
        // Pack a 5-bit value 0b10110 at bits 6..=2 of a zeroed byte: bits 6-2 set as 10110.
        let mut buf = [0u8; 1];
        assert_eq!(
            unsafe { pack(buf.as_mut_ptr().cast(), 0b10110, 6, 2, 1, 0) },
            0
        );
        assert_eq!(buf[0], 0b01011000);

        let mut uval = 0u64;
        assert_eq!(unsafe { unpack(buf.as_ptr().cast(), &mut uval, 6, 2, 1, 0) }, 0);
        assert_eq!(uval, 0b10110);

        // Bits outside the field must remain untouched by pack.
        let mut buf2 = [0xffu8; 1];
        assert_eq!(
            unsafe { pack(buf2.as_mut_ptr().cast(), 0, 6, 2, 1, 0) },
            0
        );
        assert_eq!(buf2[0], 0b10000011);
    }

    #[test]
    fn deprecated_packing_wrapper_dispatches_like_upstream() {
        let mut buf = [0u8; 16];
        let mut uval = MAGIC;
        assert_eq!(
            unsafe {
                packing(
                    buf.as_mut_ptr().cast(),
                    &mut uval,
                    95,
                    32,
                    buf.len(),
                    bindings::packing_op_PACK,
                    0,
                )
            },
            0
        );
        assert_eq!(&buf[..], CASES[0].pbuf);

        uval = 0;
        assert_eq!(
            unsafe {
                packing(
                    buf.as_mut_ptr().cast(),
                    &mut uval,
                    95,
                    32,
                    buf.len(),
                    bindings::packing_op_UNPACK,
                    0,
                )
            },
            0
        );
        assert_eq!(uval, MAGIC);
    }

    #[test]
    fn pack_and_unpack_fields_round_trip_u8_and_u16() {
        // Two non-overlapping u8 fields in one byte: bits 7-4 and 3-0.
        let fields8 = [
            bindings::packed_field_u8 {
                startbit: 7,
                endbit: 4,
                offset: 0,
                size: 1,
            },
            bindings::packed_field_u8 {
                startbit: 3,
                endbit: 0,
                offset: 1,
                size: 1,
            },
        ];
        let mut unp = [0xau8, 0x5u8];
        let mut buf = [0u8; 1];
        unsafe {
            pack_fields_u8(
                buf.as_mut_ptr().cast(),
                buf.len(),
                unp.as_ptr().cast(),
                fields8.as_ptr(),
                fields8.len(),
                0,
            );
        }
        assert_eq!(buf[0], 0xa5);

        unp = [0, 0];
        unsafe {
            unpack_fields_u8(
                buf.as_ptr().cast(),
                buf.len(),
                unp.as_mut_ptr().cast(),
                fields8.as_ptr(),
                fields8.len(),
                0,
            );
        }
        assert_eq!(unp, [0xa, 0x5]);

        // u16 field table addressing a u16-wide unpacked structure.
        let fields16 = [bindings::packed_field_u16 {
            startbit: 15,
            endbit: 0,
            offset: 0,
            size: 2,
        }];
        let unp16 = [0xbeefu16];
        let mut buf16 = [0u8; 2];
        unsafe {
            pack_fields_u16(
                buf16.as_mut_ptr().cast(),
                buf16.len(),
                unp16.as_ptr().cast(),
                fields16.as_ptr(),
                fields16.len(),
                0,
            );
        }
        let mut out16 = [0u16];
        unsafe {
            unpack_fields_u16(
                buf16.as_ptr().cast(),
                buf16.len(),
                out16.as_mut_ptr().cast(),
                fields16.as_ptr(),
                fields16.len(),
                0,
            );
        }
        assert_eq!(out16[0], 0xbeef);
    }
}
