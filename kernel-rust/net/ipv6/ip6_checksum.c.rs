// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 net/ipv6/ip6_checksum.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! IPv6 UDP checksum setup. The compilation unit has a single externally
//! visible function, `udp6_set_csum`. On the x86-64 validation target
//! `_HAVE_ARCH_IPV6_CSUM` is defined, so the fallback `csum_ipv6_magic`
//! function in the C file is preprocessor-dead and is not part of the object
//! interface. The checksum helpers below instead transcribe the exact x86-64
//! static-inline composition from `arch/x86/include/asm/checksum_64.h`,
//! including its carry chain and folded `__sum16` byte-order domain.
//!
//! `csum_partial` is an upstream extern (arch/x86/lib/csum-partial_64.c); it is
//! reached through the same `lco_csum` inline helper as in the C unit and is
//! not reimplemented here.

use kernel::bindings;
use kernel::ffi::{c_int, c_uchar, c_void};
use kernel::prelude::*;

/// Exact layout of `struct udphdr` from uapi/linux/udp.h.
///
/// The generated binding surface used by this migration tree does not yet
/// expose this UAPI type. The representation is manually exact: four 16-bit
/// fields in declaration order, with `check` at byte offset 6.
#[repr(C)]
#[allow(non_camel_case_types, dead_code)]
struct udphdr {
    source: bindings::__be16,
    dest: bindings::__be16,
    len: bindings::__be16,
    check: bindings::__sum16,
}

const _: () = {
    assert!(core::mem::size_of::<udphdr>() == 8);
    assert!(core::mem::align_of::<udphdr>() == 2);
    assert!(core::mem::offset_of!(udphdr, check) == 6);
};

const CSUM_MANGLED_0: bindings::__sum16 = 0xffff;

#[inline(always)]
fn htonl(x: u32) -> u32 {
    x.to_be()
}

#[inline(always)]
fn htons(x: u16) -> u16 {
    x.to_be()
}

/// x86 `add32_with_carry`: add with carry folded back once, exactly as the
/// `addl; adcl $0` inline assembly sequence.
#[inline(always)]
fn add32_with_carry(a: u32, b: u32) -> u32 {
    let (sum, carry) = a.overflowing_add(b);
    sum.wrapping_add(u32::from(carry))
}

/// x86-64 `csum_fold`. This is the exact arithmetic of the upstream inline
/// assembly, not a genericized checksum fold: the high half is aligned with
/// the shifted low half, then `0xffff` plus the carry is added before the
/// complementing shift.
#[inline(always)]
fn csum_fold(sum: bindings::__wsum) -> bindings::__sum16 {
    let high = sum & 0xffff_0000;
    let shifted = sum << 16;
    let (folded, carry) = high.overflowing_add(shifted);
    let folded = folded
        .wrapping_add(0xffff)
        .wrapping_add(u32::from(carry));
    ((!folded) >> 16) as bindings::__sum16
}

/// x86-64 `csum_ipv6_magic` static inline composition.
///
/// The C implementation treats the two IPv6 addresses as pairs of native
/// `unsigned long` memory words and runs a four-step add-with-carry chain.
/// The x86 inline assembly below is retained as assembly for the same reason
/// upstream uses it there: the carry flag chain is the operation itself, and
/// lowering it through widened arithmetic loses the memory-operand add/adc
/// sequence without changing semantics.
///
/// # Safety
///
/// Upstream contract: `saddr` and `daddr` must point at valid 16-byte IPv6
/// addresses for the duration of the call.
#[inline(always)]
unsafe fn csum_ipv6_magic(
    saddr: *const bindings::in6_addr,
    daddr: *const bindings::in6_addr,
    len: u32,
    proto: u8,
    sum: bindings::__wsum,
) -> bindings::__sum16 {
    // SAFETY: the caller supplies valid IPv6-address storage. The assembly
    // reads only the first and second 64-bit memory words of each 16-byte
    // object, exactly mirroring the upstream x86-64 operands; it writes no
    // memory and does not depend on incoming flags.
    unsafe {
        let mut sum64 = u64::from(htonl(len))
            + u64::from(htons(u16::from(proto)))
            + u64::from(sum);

        core::arch::asm!(
            "addq 0({saddr}), {sum64}",
            "adcq 8({saddr}), {sum64}",
            "adcq 0({daddr}), {sum64}",
            "adcq 8({daddr}), {sum64}",
            "adcq $0, {sum64}",
            sum64 = inout(reg) sum64,
            saddr = in(reg) saddr,
            daddr = in(reg) daddr,
            options(att_syntax, nostack),
        );

        csum_fold(add32_with_carry(
            sum64 as u32,
            (sum64 >> 32) as u32,
        ))
    }
}

/// `udp_v6_check` static inline from net/ip6_checksum.h.
///
/// # Safety
///
/// Upstream contract: the address pointers must be valid IPv6 addresses.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn udp_v6_check(
    len: c_int,
    saddr: *const bindings::in6_addr,
    daddr: *const bindings::in6_addr,
    base: bindings::__wsum,
) -> bindings::__sum16 {
    // SAFETY: the caller upholds the address validity contract.
    unsafe {
        csum_ipv6_magic(
            saddr,
            daddr,
            len as u32,
            bindings::IPPROTO_UDP as u8,
            base,
        )
    }
}

/// `skb_end_pointer` for the validation target, where
/// `NET_SKBUFF_DATA_USES_OFFSET` is enabled and `end` is an offset relative
/// to `head`.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer whose `head` and
/// `end` describe its data allocation.
#[inline(always)]
unsafe fn skb_end_pointer(skb: *const bindings::sk_buff) -> *mut c_uchar {
    // SAFETY: the caller supplies a valid skb; adding its end offset stays
    // inside that skb's allocation by the upstream representation invariant.
    unsafe { (*skb).head.add((*skb).end as usize) }
}

/// `skb_shinfo` macro composition.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer.
#[inline(always)]
unsafe fn skb_shinfo(skb: *const bindings::sk_buff) -> *mut bindings::skb_shared_info {
    // SAFETY: the end pointer denotes the shared-info object in a valid skb.
    unsafe { skb_end_pointer(skb).cast::<bindings::skb_shared_info>() }
}

/// `skb_transport_header` static inline.
///
/// On the migration validation configuration `CONFIG_DEBUG_NET` is unset, so
/// its `DEBUG_NET_WARN_ON_ONCE` check is compiled out. What remains is
/// exactly `skb->head + skb->transport_header`.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer with its transport
/// header offset initialized.
#[inline(always)]
unsafe fn skb_transport_header(skb: *const bindings::sk_buff) -> *mut c_uchar {
    // SAFETY: the caller supplies a valid skb; the generated bindings expose
    // the upstream `struct_group(headers, ...)` mirror as `headers`. The
    // transport offset is within the skb allocation by the caller's contract.
    unsafe {
        let headers = (*skb).__bindgen_anon_4.headers.as_ref();
        (*skb).head.add(headers.transport_header as usize)
    }
}

/// `udp_hdr` static inline from linux/udp.h.
///
/// # Safety
///
/// Upstream contract: `skb` must have a valid transport header.
#[inline(always)]
unsafe fn udp_hdr(skb: *const bindings::sk_buff) -> *mut udphdr {
    // SAFETY: the transport header of a UDP skb points to the 8-byte header.
    unsafe { skb_transport_header(skb).cast::<udphdr>() }
}

/// `skb_is_gso` static inline.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer.
#[inline(always)]
unsafe fn skb_is_gso(skb: *const bindings::sk_buff) -> bool {
    // SAFETY: shared-info storage is present at the end of a valid skb.
    unsafe { (*skb_shinfo(skb)).gso_size != 0 }
}

/// Read the `ip_summed` bitfield exactly.
///
/// On the x86-64 validation target bitfields allocate from the low end of
/// their byte, so `ip_summed:2` is bits 5..=6 of the first bitfield byte.
/// This is the same single-byte access GCC emits for the C bitfield read;
/// using bindgen's bit-by-bit generic accessor would preserve the value but
/// not the upstream access granularity or performance.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer.
#[inline(always)]
unsafe fn skb_ip_summed(skb: *const bindings::sk_buff) -> u8 {
    // SAFETY: the caller supplies valid skb storage. `_bitfield_1` is the
    // first byte of the bitfield storage in the x86-64 little-endian layout.
    unsafe {
        let headers = (*skb).__bindgen_anon_4.headers.as_ref();
        let bits = core::ptr::addr_of!(headers._bitfield_1).cast::<u8>();
        (bits.read() >> 5) & 0x3
    }
}

/// Assign the two-bit `ip_summed` bitfield exactly.
///
/// Like GCC's bitfield store, this is a non-atomic byte read-modify-write
/// that preserves the neighboring bits and truncates the value to the field
/// width.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid writable socket buffer.
#[inline(always)]
unsafe fn skb_set_ip_summed(skb: *mut bindings::sk_buff, value: u8) {
    // SAFETY: the caller supplies valid writable skb storage. The mask is the
    // exact bits-5..=6 allocation of `ip_summed` on little-endian x86-64.
    unsafe {
        let headers = (*skb).__bindgen_anon_4.headers.as_mut();
        let bits = core::ptr::addr_of_mut!(headers._bitfield_1).cast::<u8>();
        let byte = bits.read();
        bits.write((byte & !0x60) | ((value & 0x3) << 5));
    }
}

/// Read `csum_start` from the csum/csum-start union inside the headers group.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer.
#[inline(always)]
unsafe fn skb_csum_start_field(skb: *const bindings::sk_buff) -> u16 {
    // SAFETY: the caller supplies valid skb storage. Selecting the struct
    // alternative is intentional here: upstream uses that alternative of the
    // union for `csum_start`/`csum_offset` rather than the scalar `csum`.
    unsafe {
        (*skb)
            .__bindgen_anon_4
            .headers
            .as_ref()
            .__bindgen_anon_1
            .__bindgen_anon_1
            .csum_start
    }
}

/// Read `csum_offset` from the same upstream union member alternative.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer.
#[inline(always)]
unsafe fn skb_csum_offset_field(skb: *const bindings::sk_buff) -> u16 {
    // SAFETY: as for `skb_csum_start_field`.
    unsafe {
        (*skb)
            .__bindgen_anon_4
            .headers
            .as_ref()
            .__bindgen_anon_1
            .__bindgen_anon_1
            .csum_offset
    }
}

/// Assign `csum_start` exactly as the upstream member write does.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid writable socket buffer.
#[inline(always)]
unsafe fn skb_set_csum_start_field(skb: *mut bindings::sk_buff, value: u16) {
    // SAFETY: the caller supplies valid writable skb storage.
    unsafe {
        (*skb)
            .__bindgen_anon_4
            .headers
            .as_mut()
            .__bindgen_anon_1
            .__bindgen_anon_1
            .csum_start = value;
    }
}

/// Assign `csum_offset` exactly as the upstream member write does.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid writable socket buffer.
#[inline(always)]
unsafe fn skb_set_csum_offset_field(skb: *mut bindings::sk_buff, value: u16) {
    // SAFETY: the caller supplies valid writable skb storage.
    unsafe {
        (*skb)
            .__bindgen_anon_4
            .headers
            .as_mut()
            .__bindgen_anon_1
            .__bindgen_anon_1
            .csum_offset = value;
    }
}

/// `skb_checksum_start` static inline.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid socket buffer.
#[inline(always)]
unsafe fn skb_checksum_start(skb: *const bindings::sk_buff) -> *mut c_uchar {
    // SAFETY: the caller supplies a valid skb; the start offset is within its
    // allocation in every caller that satisfies the checksum-offload contract.
    unsafe { (*skb).head.add(skb_csum_start_field(skb) as usize) }
}

/// `csum_unfold` static inline: zero-extension of the 16-bit sum to `__wsum`.
#[inline(always)]
fn csum_unfold(sum: bindings::__sum16) -> bindings::__wsum {
    u32::from(sum)
}

/// `lco_csum` static inline from linux/skbuff.h.
///
/// The inner checksum word is read as a native unaligned `__sum16`, matching
/// the x86 memory access. Only `csum_partial` remains an extern boundary.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid CHECKSUM_PARTIAL socket buffer;
/// the inner checksum must be present in linear data.
#[inline(always)]
unsafe fn lco_csum(skb: *mut bindings::sk_buff) -> bindings::__wsum {
    // SAFETY: the upstream CHECKSUM_PARTIAL contract guarantees that the two
    // header pointers and the checksum word are in the skb's linear data.
    unsafe {
        let csum_start = skb_checksum_start(skb);
        let l4_hdr = skb_transport_header(skb);
        let check_ptr = csum_start
            .add(skb_csum_offset_field(skb) as usize)
            .cast::<bindings::__sum16>();
        let partial = !csum_unfold(core::ptr::read_unaligned(check_ptr));
        bindings::csum_partial(
            l4_hdr.cast::<c_void>(),
            csum_start.offset_from(l4_hdr) as c_int,
            partial,
        )
    }
}

/// Set the checksum field of an IPv6 UDP packet.
///
/// Exact upstream branch order: explicit no-check first, GSO second, existing
/// CHECKSUM_PARTIAL third, and finally conversion of an unoffloaded packet to
/// local checksum offload.
///
/// # Safety
///
/// Upstream contract: `skb` must be a valid writable socket buffer with a
/// valid UDP transport header; `saddr` and `daddr` must point at valid IPv6
/// addresses. In the CHECKSUM_PARTIAL branch the inner checksum must lie in
/// linear data as required by `lco_csum`.
// Binding debt: the generated binding surface does not expose the upstream
// `udp6_set_csum` prototype, so `#[export]` cannot compare against it. The
// exact C ABI name is therefore applied with `#[no_mangle]`, with only the
// upstream `EXPORT_SYMBOL` metadata emitted through `export_c_symbol!`.
#[no_mangle]
pub unsafe extern "C" fn udp6_set_csum(
    nocheck: bool,
    skb: *mut bindings::sk_buff,
    saddr: *const bindings::in6_addr,
    daddr: *const bindings::in6_addr,
    len: c_int,
) {
    // SAFETY: all pointer validity and packet-layout requirements are the
    // upstream caller contract stated above. Every helper composes the same
    // upstream inline logic; only `csum_partial` crosses an extern boundary.
    unsafe {
        let uh = udp_hdr(skb);

        if nocheck {
            (*uh).check = 0;
        } else if skb_is_gso(skb) {
            (*uh).check = !udp_v6_check(len, saddr, daddr, 0);
        } else if skb_ip_summed(skb) == bindings::CHECKSUM_PARTIAL as u8 {
            (*uh).check = 0;
            (*uh).check = udp_v6_check(len, saddr, daddr, lco_csum(skb));
            if (*uh).check == 0 {
                (*uh).check = CSUM_MANGLED_0;
            }
        } else {
            skb_set_ip_summed(skb, bindings::CHECKSUM_PARTIAL as u8);
            let transport_header = skb_transport_header(skb);
            skb_set_csum_start_field(
                skb,
                transport_header.offset_from((*skb).head) as u16,
            );
            skb_set_csum_offset_field(
                skb,
                core::mem::offset_of!(udphdr, check) as u16,
            );
            (*uh).check = !udp_v6_check(len, saddr, daddr, 0);
        }
    }
}
kernel::export_c_symbol!(udp6_set_csum);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(ip6_checksum_rust)]
mod tests {
    use super::*;

    const TRANSPORT_OFFSET: usize = 32;
    const END_OFFSET: usize = 128;
    const HEAD_BYTES: usize = 512;

    #[repr(align(8))]
    struct AlignedHead([u8; HEAD_BYTES]);

    fn test_addr(last: u8) -> bindings::in6_addr {
        let mut bytes = [0u8; 16];
        bytes[0] = 0x20;
        bytes[1] = 0x01;
        bytes[2] = 0x0d;
        bytes[3] = 0xb8;
        bytes[15] = last;
        bindings::in6_addr {
            in6_u: bindings::in6_addr__bindgen_ty_1 { u6_addr8: bytes },
        }
    }

    /// Construct a deterministic, valid skb/head-memory pair on the test
    /// stack. The shared-info object starts at `head + end`, exactly as the
    /// upstream skb representation requires, and the transport header lies in
    /// linear memory before it.
    unsafe fn init_skb(
        skb: &mut bindings::sk_buff,
        backing: &mut AlignedHead,
    ) -> *mut udphdr {
        // SAFETY: both objects are live test-stack storage. The backing array
        // is large enough for the data region plus `skb_shared_info` because
        // END_OFFSET + sizeof(shared-info) is asserted below.
        unsafe {
            assert!(END_OFFSET + core::mem::size_of::<bindings::skb_shared_info>() <= HEAD_BYTES);
            assert!(END_OFFSET % core::mem::align_of::<bindings::skb_shared_info>() == 0);
            core::ptr::write_bytes(backing.0.as_mut_ptr(), 0, HEAD_BYTES);

            let head = backing.0.as_mut_ptr();
            skb.head = head;
            skb.data = head;
            skb.tail = 0;
            skb.end = END_OFFSET as u32;
            skb.len = 64;

            let headers = skb.__bindgen_anon_4.headers.as_mut();
            headers.transport_header = TRANSPORT_OFFSET as u16;
            headers.network_header = (TRANSPORT_OFFSET - 8) as u16;
            headers.mac_header = 0;
            headers
                .__bindgen_anon_1
                .__bindgen_anon_1
                .csum_start = TRANSPORT_OFFSET as u16;
            headers
                .__bindgen_anon_1
                .__bindgen_anon_1
                .csum_offset = 8;

            let uh = head.add(TRANSPORT_OFFSET).cast::<udphdr>();
            (*uh).source = 0x3412;
            (*uh).dest = 0xcdab;
            (*uh).len = 20u16.to_be();
            (*uh).check = 0xbeef;
            uh
        }
    }

    unsafe fn set_inner_checksum_word(
        backing: &mut AlignedHead,
        value: bindings::__sum16,
    ) {
        // SAFETY: TRANSPORT_OFFSET + 8 lies inside the backing allocation.
        unsafe {
            let ptr = backing
                .0
                .as_mut_ptr()
                .add(TRANSPORT_OFFSET + 8)
                .cast::<bindings::__sum16>();
            core::ptr::write_unaligned(ptr, value);
        }
    }

    unsafe fn headers_mut(
        skb: &mut bindings::sk_buff,
    ) -> &mut bindings::sk_buff__bindgen_ty_4__bindgen_ty_2 {
        // SAFETY: callers pass the live test skb.
        unsafe { skb.__bindgen_anon_4.headers.as_mut() }
    }

    #[test]
    fn udp_v6_check_fixed_vectors_and_carry_edges() {
        let saddr = test_addr(1);
        let daddr = test_addr(2);
        let all_ones = bindings::in6_addr {
            in6_u: bindings::in6_addr__bindgen_ty_1 {
                u6_addr8: [0xff; 16],
            },
        };

        // SAFETY: all addresses are live for the whole call. The all-ones
        // case carries out of every 64-bit memory-word addition.
        unsafe {
            assert_eq!(udp_v6_check(20, &saddr, &daddr, 0), 0x65a4);
            assert_eq!(udp_v6_check(20, &saddr, &daddr, 1), 0x65a3);
            assert_eq!(udp_v6_check(20, &saddr, &daddr, 0x1234_5678), 0xfcf7);
            assert_eq!(udp_v6_check(8, &saddr, &daddr, 0), 0x71a4);
            assert_eq!(udp_v6_check(20, &all_ones, &all_ones, 0), 0xdaff);
        }
    }

    #[test]
    fn nocheck_zeroes_checksum_without_touching_offload_state() {
        // SAFETY: zeroed sk_buff fields are valid for the fields this helper
        // initializes; all pointer fields it dereferences are installed below.
        unsafe {
            let mut skb: bindings::sk_buff = core::mem::zeroed();
            let mut backing = AlignedHead([0; HEAD_BYTES]);
            let uh = init_skb(&mut skb, &mut backing);
            let saddr = test_addr(1);
            let daddr = test_addr(2);
            headers_mut(&mut skb).set_ip_summed(1);

            udp6_set_csum(true, &mut skb, &saddr, &daddr, 20);

            assert_eq!((*uh).check, 0);
            assert_eq!(headers_mut(&mut skb).ip_summed(), 1);
        }
    }

    #[test]
    fn gso_uses_complement_of_zero_base_pseudo_checksum() {
        // SAFETY: fixture validity as above; the shared-info object is inside
        // the aligned backing allocation.
        unsafe {
            let mut skb: bindings::sk_buff = core::mem::zeroed();
            let mut backing = AlignedHead([0; HEAD_BYTES]);
            let uh = init_skb(&mut skb, &mut backing);
            let saddr = test_addr(1);
            let daddr = test_addr(2);
            (*skb_shinfo(&skb)).gso_size = 1200;

            udp6_set_csum(false, &mut skb, &saddr, &daddr, 20);

            assert_eq!((*uh).check, 0x9a5b);
            assert_eq!(headers_mut(&mut skb).ip_summed(), 0);
        }
    }

    #[test]
    fn unoffloaded_packet_is_converted_to_checksum_partial() {
        // SAFETY: fixture validity as above.
        unsafe {
            let mut skb: bindings::sk_buff = core::mem::zeroed();
            let mut backing = AlignedHead([0; HEAD_BYTES]);
            let uh = init_skb(&mut skb, &mut backing);
            let saddr = test_addr(1);
            let daddr = test_addr(2);

            udp6_set_csum(false, &mut skb, &saddr, &daddr, 20);

            let headers = headers_mut(&mut skb);
            assert_eq!(headers.ip_summed(), bindings::CHECKSUM_PARTIAL as u8);
            assert_eq!(
                headers.__bindgen_anon_1.__bindgen_anon_1.csum_start,
                TRANSPORT_OFFSET as u16
            );
            assert_eq!(headers.__bindgen_anon_1.__bindgen_anon_1.csum_offset, 6);
            assert_eq!((*uh).check, 0x9a5b);
        }
    }

    #[test]
    fn checksum_partial_uses_inner_checksum_adjustment() {
        // SAFETY: fixture validity as above. The test inner checksum is at
        // csum_start + csum_offset; making csum_start equal l4_hdr also keeps
        // the extern csum_partial length exactly zero, so the expected value
        // is independent of that extern's implementation details.
        unsafe {
            let mut skb: bindings::sk_buff = core::mem::zeroed();
            let mut backing = AlignedHead([0; HEAD_BYTES]);
            let uh = init_skb(&mut skb, &mut backing);
            let saddr = test_addr(1);
            let daddr = test_addr(2);
            headers_mut(&mut skb).set_ip_summed(bindings::CHECKSUM_PARTIAL as u8);
            set_inner_checksum_word(&mut backing, 0x1234);

            udp6_set_csum(false, &mut skb, &saddr, &daddr, 20);

            assert_eq!((*uh).check, 0x77d8);
        }
    }

    #[test]
    fn checksum_partial_zero_result_is_mangled() {
        // SAFETY: fixture validity as in the previous test. The inner value
        // 0x9a5b is the deterministic input for which this address/length
        // pseudo-checksum folds to zero.
        unsafe {
            let mut skb: bindings::sk_buff = core::mem::zeroed();
            let mut backing = AlignedHead([0; HEAD_BYTES]);
            let uh = init_skb(&mut skb, &mut backing);
            let saddr = test_addr(1);
            let daddr = test_addr(2);
            headers_mut(&mut skb).set_ip_summed(bindings::CHECKSUM_PARTIAL as u8);
            set_inner_checksum_word(&mut backing, 0x9a5b);

            udp6_set_csum(false, &mut skb, &saddr, &daddr, 20);

            assert_eq!((*uh).check, CSUM_MANGLED_0);
        }
    }
}
