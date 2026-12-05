// SPDX-License-Identifier: GPL-2.0-or-later
//! Poly1305 authenticator algorithm, RFC7539.
//!
//! Pure-Rust migration of `lib/crypto/poly1305.c` (generic path only).
//! Arch-specific acceleration (`CONFIG_CRYPTO_LIB_POLY1305_ARCH`) is not
//! ported/faked; this file always uses the generic software implementation.

use kernel::prelude::*;

const POLY1305_BLOCK_SIZE: usize = 16;
const POLY1305_KEY_SIZE: usize = 32;
const POLY1305_DIGEST_SIZE: usize = 16;

/// Number of opaque key limbs in the C `struct poly1305_block_state` union.
/// Must match `CONFIG_CRYPTO_LIB_POLY1305_RSIZE` (11 in this tree).
const POLY1305_RSIZE: usize = 11;

/// C `union poly1305_key`: 5 x u32 or 3 x u64, 24 bytes, 8-byte aligned.
#[repr(C, align(8))]
#[derive(Copy, Clone)]
struct Poly1305Key {
    r: [u32; 5],
    _pad: u32,
}

/// C `struct poly1305_core_key`.
#[repr(C)]
#[derive(Copy, Clone)]
struct Poly1305CoreKey {
    key: Poly1305Key,
    precomputed_s: Poly1305Key,
}

/// C anonymous key union inside `struct poly1305_block_state`.
#[repr(C)]
#[derive(Copy, Clone)]
union Poly1305BlockKey {
    opaque_r: [Poly1305Key; POLY1305_RSIZE],
    core_r: Poly1305CoreKey,
}

/// C `union poly1305_state`: 5 x u32 or 3 x u64, 24 bytes, 8-byte aligned.
#[repr(C, align(8))]
#[derive(Copy, Clone)]
struct Poly1305StateH {
    h: [u32; 5],
    _pad: u32,
}

/// C `struct poly1305_block_state`.
#[repr(C)]
#[derive(Copy, Clone)]
struct Poly1305BlockState {
    h: Poly1305StateH,
    key: Poly1305BlockKey,
}

impl Poly1305BlockState {
    const fn new() -> Self {
        Self {
            h: Poly1305StateH {
                h: [0; 5],
                _pad: 0,
            },
            key: Poly1305BlockKey {
                core_r: Poly1305CoreKey {
                    key: Poly1305Key {
                        r: [0; 5],
                        _pad: 0,
                    },
                    precomputed_s: Poly1305Key {
                        r: [0; 5],
                        _pad: 0,
                    },
                },
            },
        }
    }
}

/// Poly1305 descriptor context, matching the C `struct poly1305_desc_ctx`:
/// `buf[16]`, `buflen`, `s[4]`, then `struct poly1305_block_state state`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Poly1305DescCtx {
    buf: [u8; POLY1305_BLOCK_SIZE],
    buflen: c_uint,
    s: [u32; 4],
    state: Poly1305BlockState,
}

impl Poly1305DescCtx {
    const fn new() -> Self {
        Self {
            buf: [0; POLY1305_BLOCK_SIZE],
            buflen: 0,
            s: [0; 4],
            state: Poly1305BlockState::new(),
        }
    }
}

const _: () = assert!(core::mem::size_of::<Poly1305DescCtx>() == 328);
const _: () = assert!(core::mem::offset_of!(Poly1305DescCtx, state) == 40);

#[inline]
fn round_down(n: usize, d: usize) -> usize {
    n - (n % d)
}

#[inline(always)]
fn unlikely(b: bool) -> bool {
    // Branch hint is not portably available here; branch semantics preserved.
    b
}

/// Read a little-endian u32 from a possibly unaligned pointer.
///
/// # Safety
///
/// `ptr` must be readable for 4 bytes.
#[inline]
unsafe fn get_unaligned_le32(ptr: *const u8) -> u32 {
    // SAFETY: Caller guarantees `ptr` is readable for 4 bytes.
    unsafe {
        let mut bytes = [0u8; 4];
        core::ptr::copy_nonoverlapping(ptr, bytes.as_mut_ptr(), 4);
        u32::from_le_bytes(bytes)
    }
}

/// Write a little-endian u32 to a possibly unaligned pointer.
///
/// # Safety
///
/// `ptr` must be writable for 4 bytes.
#[inline]
unsafe fn put_unaligned_le32(ptr: *mut u8, val: u32) {
    // SAFETY: Caller guarantees `ptr` is writable for 4 bytes.
    unsafe {
        let bytes = val.to_le_bytes();
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, 4);
    }
}

/// Zero a descriptor explicitly using volatile writes.
///
/// # Safety
///
/// `desc` must point to a valid writable `Poly1305DescCtx`.
unsafe fn memzero_explicit_desc(desc: *mut Poly1305DescCtx) {
    // SAFETY: Caller guarantees `desc` is valid for a full `Poly1305DescCtx` write.
    unsafe {
        let p = desc.cast::<u8>();
        let n = core::mem::size_of::<Poly1305DescCtx>();
        let mut i: usize = 0;
        while i < n {
            core::ptr::write_volatile(p.add(i), 0u8);
            i += 1;
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

/// Generic Poly1305 block initialization (radix-2^26).
///
/// # Safety
///
/// `key` must be readable for `POLY1305_KEY_SIZE` bytes.
unsafe fn poly1305_block_init_generic(state: &mut Poly1305BlockState, key: *const u8) {
    // SAFETY: Caller guarantees `key` is readable for POLY1305_KEY_SIZE bytes.
    unsafe {
        // r &= 0xffffffc0ffffffc0ffffffc0fffffff
        let t0 = get_unaligned_le32(key.add(0));
        let t1 = get_unaligned_le32(key.add(4));
        let t2 = get_unaligned_le32(key.add(8));
        let t3 = get_unaligned_le32(key.add(12));

        state.key.core_r.key.r[0] = t0 & 0x03ff_ffff;
        state.key.core_r.key.r[1] = ((t0 >> 26) | (t1 << 6)) & 0x03ff_ff03;
        state.key.core_r.key.r[2] = ((t1 >> 20) | (t2 << 12)) & 0x03ff_c0ff;
        state.key.core_r.key.r[3] = ((t2 >> 14) | (t3 << 18)) & 0x03f0_3fff;
        state.key.core_r.key.r[4] = (t3 >> 8) & 0x000f_ffff;

        state.h.h[0] = 0;
        state.h.h[1] = 0;
        state.h.h[2] = 0;
        state.h.h[3] = 0;
        state.h.h[4] = 0;
    }
}

/// Generic Poly1305 blocks processing (radix-2^26).
///
/// # Safety
///
/// `src` must be readable for `len` bytes (rounded down to block size usage).
unsafe fn poly1305_blocks_generic(
    state: &mut Poly1305BlockState,
    mut src: *const u8,
    mut len: c_uint,
    hibit: u32,
) {
    // SAFETY: Caller guarantees `src` is readable for the consumed bytes.
    unsafe {
        let r0 = state.key.core_r.key.r[0];
        let r1 = state.key.core_r.key.r[1];
        let r2 = state.key.core_r.key.r[2];
        let r3 = state.key.core_r.key.r[3];
        let r4 = state.key.core_r.key.r[4];

        let s1 = r1.wrapping_mul(5);
        let s2 = r2.wrapping_mul(5);
        let s3 = r3.wrapping_mul(5);
        let s4 = r4.wrapping_mul(5);

        let mut h0 = state.h.h[0];
        let mut h1 = state.h.h[1];
        let mut h2 = state.h.h[2];
        let mut h3 = state.h.h[3];
        let mut h4 = state.h.h[4];

        while len >= POLY1305_BLOCK_SIZE as c_uint {
            // h += m[i]
            let t0 = get_unaligned_le32(src.add(0));
            let t1 = get_unaligned_le32(src.add(4));
            let t2 = get_unaligned_le32(src.add(8));
            let t3 = get_unaligned_le32(src.add(12));

            h0 = h0.wrapping_add(t0 & 0x03ff_ffff);
            h1 = h1.wrapping_add(((t0 >> 26) | (t1 << 6)) & 0x03ff_ffff);
            h2 = h2.wrapping_add(((t1 >> 20) | (t2 << 12)) & 0x03ff_ffff);
            h3 = h3.wrapping_add(((t2 >> 14) | (t3 << 18)) & 0x03ff_ffff);
            h4 = h4.wrapping_add((t3 >> 8) | (hibit << 24));

            // h *= r
            let d0 = (h0 as u64) * (r0 as u64)
                + (h1 as u64) * (s4 as u64)
                + (h2 as u64) * (s3 as u64)
                + (h3 as u64) * (s2 as u64)
                + (h4 as u64) * (s1 as u64);
            let mut d1 = (h0 as u64) * (r1 as u64)
                + (h1 as u64) * (r0 as u64)
                + (h2 as u64) * (s4 as u64)
                + (h3 as u64) * (s3 as u64)
                + (h4 as u64) * (s2 as u64);
            let mut d2 = (h0 as u64) * (r2 as u64)
                + (h1 as u64) * (r1 as u64)
                + (h2 as u64) * (r0 as u64)
                + (h3 as u64) * (s4 as u64)
                + (h4 as u64) * (s3 as u64);
            let mut d3 = (h0 as u64) * (r3 as u64)
                + (h1 as u64) * (r2 as u64)
                + (h2 as u64) * (r1 as u64)
                + (h3 as u64) * (r0 as u64)
                + (h4 as u64) * (s4 as u64);
            let mut d4 = (h0 as u64) * (r4 as u64)
                + (h1 as u64) * (r3 as u64)
                + (h2 as u64) * (r2 as u64)
                + (h3 as u64) * (r1 as u64)
                + (h4 as u64) * (r0 as u64);

            // (partial) h %= p
            let mut c: u32 = (d0 >> 26) as u32;
            h0 = (d0 as u32) & 0x03ff_ffff;
            d1 += c as u64;
            c = (d1 >> 26) as u32;
            h1 = (d1 as u32) & 0x03ff_ffff;
            d2 += c as u64;
            c = (d2 >> 26) as u32;
            h2 = (d2 as u32) & 0x03ff_ffff;
            d3 += c as u64;
            c = (d3 >> 26) as u32;
            h3 = (d3 as u32) & 0x03ff_ffff;
            d4 += c as u64;
            c = (d4 >> 26) as u32;
            h4 = (d4 as u32) & 0x03ff_ffff;
            h0 = h0.wrapping_add(c.wrapping_mul(5));
            c = h0 >> 26;
            h0 &= 0x03ff_ffff;
            h1 = h1.wrapping_add(c);

            src = src.add(POLY1305_BLOCK_SIZE);
            len -= POLY1305_BLOCK_SIZE as c_uint;
        }

        state.h.h[0] = h0;
        state.h.h[1] = h1;
        state.h.h[2] = h2;
        state.h.h[3] = h3;
        state.h.h[4] = h4;
    }
}

/// Generic Poly1305 finalization/emit.
///
/// # Safety
///
/// `dst` must be writable for `POLY1305_DIGEST_SIZE` bytes.
unsafe fn poly1305_emit_generic(h: &[u32; 5], dst: *mut u8, s: &[u32; 4]) {
    // SAFETY: Caller guarantees `dst` is writable for POLY1305_DIGEST_SIZE bytes.
    unsafe {
        let mut h0 = h[0];
        let mut h1 = h[1];
        let mut h2 = h[2];
        let mut h3 = h[3];
        let mut h4 = h[4];

        // compare to modulus by computing h + -p
        let mut c: u32 = h1 >> 26;
        h1 &= 0x03ff_ffff;
        h2 = h2.wrapping_add(c);
        c = h2 >> 26;
        h2 &= 0x03ff_ffff;
        h3 = h3.wrapping_add(c);
        c = h3 >> 26;
        h3 &= 0x03ff_ffff;
        h4 = h4.wrapping_add(c);
        c = h4 >> 26;
        h4 &= 0x03ff_ffff;
        h0 = h0.wrapping_add(c.wrapping_mul(5));
        c = h0 >> 26;
        h0 &= 0x03ff_ffff;
        h1 = h1.wrapping_add(c);

        // compute h + -p
        let mut g0: u32 = h0.wrapping_add(5);
        c = g0 >> 26;
        g0 &= 0x03ff_ffff;
        let mut g1: u32 = h1.wrapping_add(c);
        c = g1 >> 26;
        g1 &= 0x03ff_ffff;
        let mut g2: u32 = h2.wrapping_add(c);
        c = g2 >> 26;
        g2 &= 0x03ff_ffff;
        let mut g3: u32 = h3.wrapping_add(c);
        c = g3 >> 26;
        g3 &= 0x03ff_ffff;
        let mut g4: u32 = h4.wrapping_add(c).wrapping_sub(1u32 << 26);

        // select h if h < p, or h + -p if h >= p
        let mut mask: u32 = (g4 >> 31).wrapping_sub(1);
        g0 &= mask;
        g1 &= mask;
        g2 &= mask;
        g3 &= mask;
        g4 &= mask;
        mask = !mask;
        h0 = (h0 & mask) | g0;
        h1 = (h1 & mask) | g1;
        h2 = (h2 & mask) | g2;
        h3 = (h3 & mask) | g3;
        h4 = (h4 & mask) | g4;

        // h = h % (2^128)
        let f0: u32 = h0 | (h1 << 26);
        let f1: u32 = (h1 >> 6) | (h2 << 20);
        let f2: u32 = (h2 >> 12) | (h3 << 14);
        let f3: u32 = (h3 >> 18) | (h4 << 8);

        // mac = (h + s) % (2^128)
        let mut f: u64 = (f0 as u64) + (s[0] as u64);
        let out0 = f as u32;
        f = (f1 as u64) + (s[1] as u64) + (f >> 32);
        let out1 = f as u32;
        f = (f2 as u64) + (s[2] as u64) + (f >> 32);
        let out2 = f as u32;
        f = (f3 as u64) + (s[3] as u64) + (f >> 32);
        let out3 = f as u32;

        put_unaligned_le32(dst.add(0), out0);
        put_unaligned_le32(dst.add(4), out1);
        put_unaligned_le32(dst.add(8), out2);
        put_unaligned_le32(dst.add(12), out3);
    }
}

/// Initialize a Poly1305 descriptor context with a 32-byte key.
///
/// # Safety
///
/// - `desc` must point to a valid writable `Poly1305DescCtx`.
/// - `key` must point to at least `POLY1305_KEY_SIZE` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_init(desc: *mut Poly1305DescCtx, key: *const u8) {
    // SAFETY: Caller guarantees valid pointers per C API contract.
    unsafe {
        let d = &mut *desc;
        d.s[0] = get_unaligned_le32(key.add(16));
        d.s[1] = get_unaligned_le32(key.add(20));
        d.s[2] = get_unaligned_le32(key.add(24));
        d.s[3] = get_unaligned_le32(key.add(28));
        d.buflen = 0;
        poly1305_block_init_generic(&mut d.state, key);
    }
}

/// Update Poly1305 with input bytes.
///
/// # Safety
///
/// - `desc` must point to a valid initialized writable `Poly1305DescCtx`.
/// - `src` must point to at least `nbytes` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_update(
    desc: *mut Poly1305DescCtx,
    mut src: *const u8,
    mut nbytes: c_uint,
) {
    // SAFETY: Caller guarantees valid pointers and lengths per C API contract.
    unsafe {
        let d = &mut *desc;
        let buflen = d.buflen as usize;
        let n = nbytes as usize;

        if buflen + n >= POLY1305_BLOCK_SIZE {
            if d.buflen != 0 {
                let l = (POLY1305_BLOCK_SIZE - buflen) as c_uint;
                let l_usize = l as usize;
                core::ptr::copy_nonoverlapping(src, d.buf.as_mut_ptr().add(buflen), l_usize);
                src = src.add(l_usize);
                nbytes -= l;

                poly1305_blocks_generic(
                    &mut d.state,
                    d.buf.as_ptr(),
                    POLY1305_BLOCK_SIZE as c_uint,
                    1,
                );
                d.buflen = 0;
            }

            let bulk_len = round_down(nbytes as usize, POLY1305_BLOCK_SIZE);
            nbytes = (nbytes as usize % POLY1305_BLOCK_SIZE) as c_uint;

            if bulk_len != 0 {
                poly1305_blocks_generic(&mut d.state, src, bulk_len as c_uint, 1);
                src = src.add(bulk_len);
            }
        }

        if nbytes != 0 {
            let bl = d.buflen as usize;
            let nb = nbytes as usize;
            core::ptr::copy_nonoverlapping(src, d.buf.as_mut_ptr().add(bl), nb);
            d.buflen += nbytes;
        }
    }
}

/// Finalize Poly1305 and emit a 16-byte tag.
///
/// # Safety
///
/// - `desc` must point to a valid initialized writable `Poly1305DescCtx`.
/// - `dst` must point to at least `POLY1305_DIGEST_SIZE` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_final(desc: *mut Poly1305DescCtx, dst: *mut u8) {
    // SAFETY: Caller guarantees valid pointers per C API contract.
    unsafe {
        let d = &mut *desc;
        if unlikely(d.buflen != 0) {
            let bl = d.buflen as usize;
            d.buf[bl] = 1;
            d.buflen += 1;
            let bl2 = d.buflen as usize;
            let mut j = bl2;
            while j < POLY1305_BLOCK_SIZE {
                d.buf[j] = 0;
                j += 1;
            }
            poly1305_blocks_generic(
                &mut d.state,
                d.buf.as_ptr(),
                POLY1305_BLOCK_SIZE as c_uint,
                0,
            );
        }

        poly1305_emit_generic(&d.state.h.h, dst, &d.s);
        memzero_explicit_desc(desc);
    }
}

kernel::export_c_symbol!(poly1305_init);
kernel::export_c_symbol!(poly1305_update);
kernel::export_c_symbol!(poly1305_final);

struct Poly1305Module;

impl kernel::Module for Poly1305Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Poly1305Module)
    }
}

module! {
    type: Poly1305Module,
    name: "libpoly1305",
    description: "Poly1305 authenticator algorithm, RFC7539",
    license: "GPL",
}

#[kunit_tests(poly1305_rust)]
mod tests {
    use super::*;

    #[test]
    fn rfc7539_vector() {
        let key: [u8; POLY1305_KEY_SIZE] = [
            0x85, 0xd6, 0xbe, 0x78, 0x57, 0x55, 0x6d, 0x33, 0x7f, 0x44, 0x52, 0xfe, 0x42, 0xd5,
            0x06, 0xa8, 0x01, 0x03, 0x80, 0x8a, 0xfb, 0x0d, 0xb2, 0xfd, 0x4a, 0xbf, 0xf6, 0xaf,
            0x41, 0x49, 0xf5, 0x1b,
        ];
        let msg: [u8; 34] = *b"Cryptographic Forum Research Group";
        let expected: [u8; POLY1305_DIGEST_SIZE] = [
            0xa8, 0x06, 0x1d, 0xc1, 0x30, 0x51, 0x36, 0xc6, 0xc2, 0x2b, 0x8b, 0xaf, 0x0c, 0x01,
            0x27, 0xa9,
        ];

        let mut desc = Poly1305DescCtx::new();
        let mut tag = [0u8; POLY1305_DIGEST_SIZE];

        // SAFETY: Pointers are valid and lengths match buffers.
        unsafe {
            poly1305_init(&mut desc as *mut Poly1305DescCtx, key.as_ptr());
            poly1305_update(
                &mut desc as *mut Poly1305DescCtx,
                msg.as_ptr(),
                msg.len() as c_uint,
            );
            poly1305_final(&mut desc as *mut Poly1305DescCtx, tag.as_mut_ptr());
        }

        assert_eq!(tag, expected);
    }

    #[test]
    fn incremental_equals_oneshot() {
        let key: [u8; POLY1305_KEY_SIZE] = [
            0x85, 0xd6, 0xbe, 0x78, 0x57, 0x55, 0x6d, 0x33, 0x7f, 0x44, 0x52, 0xfe, 0x42, 0xd5,
            0x06, 0xa8, 0x01, 0x03, 0x80, 0x8a, 0xfb, 0x0d, 0xb2, 0xfd, 0x4a, 0xbf, 0xf6, 0xaf,
            0x41, 0x49, 0xf5, 0x1b,
        ];
        let msg: [u8; 34] = *b"Cryptographic Forum Research Group";

        let mut tag_oneshot = [0u8; POLY1305_DIGEST_SIZE];
        let mut tag_incr = [0u8; POLY1305_DIGEST_SIZE];

        // SAFETY: Pointers are valid and lengths match buffers.
        unsafe {
            let mut desc = Poly1305DescCtx::new();
            poly1305_init(&mut desc as *mut Poly1305DescCtx, key.as_ptr());
            poly1305_update(
                &mut desc as *mut Poly1305DescCtx,
                msg.as_ptr(),
                msg.len() as c_uint,
            );
            poly1305_final(
                &mut desc as *mut Poly1305DescCtx,
                tag_oneshot.as_mut_ptr(),
            );
        }

        // SAFETY: Pointers are valid and lengths match buffers.
        unsafe {
            let mut desc = Poly1305DescCtx::new();
            poly1305_init(&mut desc as *mut Poly1305DescCtx, key.as_ptr());
            let mut i: usize = 0;
            while i < msg.len() {
                poly1305_update(&mut desc as *mut Poly1305DescCtx, msg.as_ptr().add(i), 1);
                i += 1;
            }
            poly1305_final(&mut desc as *mut Poly1305DescCtx, tag_incr.as_mut_ptr());
        }

        assert_eq!(tag_oneshot, tag_incr);
    }

    #[test]
    fn incremental_chunked_equals_oneshot() {
        let key: [u8; POLY1305_KEY_SIZE] = [1u8; POLY1305_KEY_SIZE];
        let mut msg = [0u8; 64];
        let mut i: usize = 0;
        while i < msg.len() {
            msg[i] = i as u8;
            i += 1;
        }

        let mut tag_oneshot = [0u8; POLY1305_DIGEST_SIZE];
        let mut tag_chunked = [0u8; POLY1305_DIGEST_SIZE];

        // SAFETY: Pointers are valid and lengths match buffers.
        unsafe {
            let mut desc = Poly1305DescCtx::new();
            poly1305_init(&mut desc as *mut Poly1305DescCtx, key.as_ptr());
            poly1305_update(
                &mut desc as *mut Poly1305DescCtx,
                msg.as_ptr(),
                msg.len() as c_uint,
            );
            poly1305_final(
                &mut desc as *mut Poly1305DescCtx,
                tag_oneshot.as_mut_ptr(),
            );
        }

        // SAFETY: Pointers are valid and lengths match buffers.
        unsafe {
            let mut desc = Poly1305DescCtx::new();
            poly1305_init(&mut desc as *mut Poly1305DescCtx, key.as_ptr());
            poly1305_update(&mut desc as *mut Poly1305DescCtx, msg.as_ptr(), 5);
            poly1305_update(&mut desc as *mut Poly1305DescCtx, msg.as_ptr().add(5), 7);
            poly1305_update(&mut desc as *mut Poly1305DescCtx, msg.as_ptr().add(12), 16);
            poly1305_update(&mut desc as *mut Poly1305DescCtx, msg.as_ptr().add(28), 36);
            poly1305_final(
                &mut desc as *mut Poly1305DescCtx,
                tag_chunked.as_mut_ptr(),
            );
        }

        assert_eq!(tag_oneshot, tag_chunked);
    }
}
