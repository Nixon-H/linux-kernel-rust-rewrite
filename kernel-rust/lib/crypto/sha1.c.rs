// SPDX-License-Identifier: GPL-2.0
//! SHA-1 and HMAC-SHA1 library functions.
//!
//! Pure-Rust migration of `lib/crypto/sha1.c`.

use kernel::prelude::*;

const SHA1_DIGEST_SIZE: usize = 20;
const SHA1_BLOCK_SIZE: usize = 64;
const SHA1_WORKSPACE_WORDS: usize = 16;

const SHA1_H0: u32 = 0x6745_2301;
const SHA1_H1: u32 = 0xEFCD_AB89;
const SHA1_H2: u32 = 0x98BA_DCFE;
const SHA1_H3: u32 = 0x1032_5476;
const SHA1_H4: u32 = 0xC3D2_E1F0;

const HMAC_IPAD_VALUE: u8 = 0x36;
const HMAC_OPAD_VALUE: u8 = 0x5c;

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Sha1BlockState {
    h: [u32; 5],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Sha1Ctx {
    state: Sha1BlockState,
    bytecount: u64,
    buf: [u8; SHA1_BLOCK_SIZE],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha1Key {
    istate: Sha1BlockState,
    ostate: Sha1BlockState,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha1Ctx {
    sha_ctx: Sha1Ctx,
    ostate: Sha1BlockState,
}

const fn sha1_iv() -> Sha1BlockState {
    Sha1BlockState {
        h: [SHA1_H0, SHA1_H1, SHA1_H2, SHA1_H3, SHA1_H4],
    }
}

#[inline(always)]
fn memzero_explicit_bytes(ptr: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `ptr` is valid for writes of `len` bytes.
    unsafe {
        let mut i: usize = 0;
        while i < len {
            core::ptr::write_volatile(ptr.add(i), 0);
            i += 1;
        }
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

#[inline(always)]
fn memzero_explicit_u32(buf: &mut [u32; SHA1_WORKSPACE_WORDS]) {
    for v in buf.iter_mut() {
        // SAFETY: `v` is a valid aligned pointer to a `u32` in `buf`.
        unsafe {
            core::ptr::write_volatile(v as *mut u32, 0);
        }
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

#[inline(always)]
unsafe fn get_unaligned_be32(ptr: *const u8) -> u32 {
    // SAFETY: Caller guarantees `ptr` is valid for reads of 4 bytes.
    unsafe {
        let mut b = [0u8; 4];
        core::ptr::copy_nonoverlapping(ptr, b.as_mut_ptr(), 4);
        u32::from_be_bytes(b)
    }
}

#[inline(always)]
unsafe fn put_unaligned_be32(val: u32, ptr: *mut u8) {
    // SAFETY: Caller guarantees `ptr` is valid for writes of 4 bytes.
    unsafe {
        let b = val.to_be_bytes();
        core::ptr::copy_nonoverlapping(b.as_ptr(), ptr, 4);
    }
}

#[inline(always)]
unsafe fn sha_src(data: *const u8, t: usize) -> u32 {
    // SAFETY: Caller guarantees `data` is valid for the indexed 4-byte read.
    unsafe { get_unaligned_be32(data.add(t * 4)) }
}

#[inline(always)]
fn sha_mix(workspace: &mut [u32; SHA1_WORKSPACE_WORDS], t: usize) -> u32 {
    let v = workspace[(t + 13) & 15]
        ^ workspace[(t + 8) & 15]
        ^ workspace[(t + 2) & 15]
        ^ workspace[t & 15];
    v.rotate_left(1)
}

macro_rules! sha_round {
    ($workspace:expr, $t:expr, $input:expr, $f:expr, $k:expr,
     $a:expr, $b:expr, $c:expr, $d:expr, $e:expr) => {{
        let temp_input: u32 = $input;
        $workspace[($t) & 15] = temp_input;
        $e = $e
            .wrapping_add(temp_input)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add($f)
            .wrapping_add($k);
        $b = $b.rotate_right(2);
        let tmp = $e;
        $e = $d;
        $d = $c;
        $c = $b;
        $b = $a;
        $a = tmp;
    }};
}

unsafe fn sha1_block_generic(
    state: &mut Sha1BlockState,
    data: *const u8,
    workspace: &mut [u32; SHA1_WORKSPACE_WORDS],
) {
    let mut a: u32 = state.h[0];
    let mut b: u32 = state.h[1];
    let mut c: u32 = state.h[2];
    let mut d: u32 = state.h[3];
    let mut e: u32 = state.h[4];
    let mut i: usize = 0;

    // Round 1 - iterations 0-16 take their input from 'data'
    while i < 16 {
        // SAFETY: Caller guarantees `data` points to a SHA1 block.
        let input = unsafe { sha_src(data, i) };
        let f = ((c ^ d) & b) ^ d;
        sha_round!(workspace, i, input, f, 0x5a82_7999u32, a, b, c, d, e);
        i += 1;
    }

    // Round 1 - tail. Input from 512-bit mixing array
    while i < 20 {
        let input = sha_mix(workspace, i);
        let f = ((c ^ d) & b) ^ d;
        sha_round!(workspace, i, input, f, 0x5a82_7999u32, a, b, c, d, e);
        i += 1;
    }

    // Round 2
    while i < 40 {
        let input = sha_mix(workspace, i);
        let f = b ^ c ^ d;
        sha_round!(workspace, i, input, f, 0x6ed9_eba1u32, a, b, c, d, e);
        i += 1;
    }

    // Round 3
    while i < 60 {
        let input = sha_mix(workspace, i);
        let f = (b & c).wrapping_add(d & (b ^ c));
        sha_round!(workspace, i, input, f, 0x8f1b_bcdcu32, a, b, c, d, e);
        i += 1;
    }

    // Round 4
    while i < 80 {
        let input = sha_mix(workspace, i);
        let f = b ^ c ^ d;
        sha_round!(workspace, i, input, f, 0xca62_c1d6u32, a, b, c, d, e);
        i += 1;
    }

    state.h[0] = state.h[0].wrapping_add(a);
    state.h[1] = state.h[1].wrapping_add(b);
    state.h[2] = state.h[2].wrapping_add(c);
    state.h[3] = state.h[3].wrapping_add(d);
    state.h[4] = state.h[4].wrapping_add(e);
}

unsafe fn sha1_blocks_generic(state: &mut Sha1BlockState, mut data: *const u8, mut nblocks: usize) {
    if nblocks == 0 {
        return;
    }
    let mut workspace = [0u32; SHA1_WORKSPACE_WORDS];

    loop {
        // SAFETY: Caller guarantees `data` points to `nblocks` contiguous SHA1 blocks.
        unsafe {
            sha1_block_generic(state, data, &mut workspace);
            data = data.add(SHA1_BLOCK_SIZE);
        }
        nblocks -= 1;
        if nblocks == 0 {
            break;
        }
    }

    memzero_explicit_u32(&mut workspace);
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn sha1_init(ctx: *mut Sha1Ctx) {
    // SAFETY: Caller guarantees `ctx` is a valid writable pointer.
    unsafe {
        let ctx = &mut *ctx;
        ctx.state = sha1_iv();
        ctx.bytecount = 0;
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn sha1_update(ctx: *mut Sha1Ctx, data: *const u8, len: usize) {
    // SAFETY: Caller guarantees `ctx` is valid; `data` is valid for `len` bytes when read.
    unsafe {
        let ctx = &mut *ctx;
        let mut data = data;
        let mut len = len;
        let mut partial = (ctx.bytecount % SHA1_BLOCK_SIZE as u64) as usize;

        ctx.bytecount = ctx.bytecount.wrapping_add(len as u64);

        if partial + len >= SHA1_BLOCK_SIZE {
            if partial != 0 {
                let l = SHA1_BLOCK_SIZE - partial;
                core::ptr::copy_nonoverlapping(data, ctx.buf.as_mut_ptr().add(partial), l);
                data = data.add(l);
                len -= l;
                sha1_blocks_generic(&mut ctx.state, ctx.buf.as_ptr(), 1);
            }

            let nblocks = len / SHA1_BLOCK_SIZE;
            len %= SHA1_BLOCK_SIZE;

            if nblocks != 0 {
                sha1_blocks_generic(&mut ctx.state, data, nblocks);
                data = data.add(nblocks * SHA1_BLOCK_SIZE);
            }
            partial = 0;
        }

        if len != 0 {
            core::ptr::copy_nonoverlapping(data, ctx.buf.as_mut_ptr().add(partial), len);
        }
    }
}

unsafe fn __sha1_final(ctx: &mut Sha1Ctx, out: *mut u8) {
    let bitcount: u64 = ctx.bytecount << 3;
    let mut partial = (ctx.bytecount % SHA1_BLOCK_SIZE as u64) as usize;

    ctx.buf[partial] = 0x80;
    partial += 1;

    if partial > SHA1_BLOCK_SIZE - 8 {
        let mut i = partial;
        while i < SHA1_BLOCK_SIZE {
            ctx.buf[i] = 0;
            i += 1;
        }
        // SAFETY: `ctx.buf` is a valid SHA1 block.
        unsafe {
            sha1_blocks_generic(&mut ctx.state, ctx.buf.as_ptr(), 1);
        }
        partial = 0;
    }

    let mut i = partial;
    while i < SHA1_BLOCK_SIZE - 8 {
        ctx.buf[i] = 0;
        i += 1;
    }

    let bitcount_be = bitcount.to_be_bytes();
    ctx.buf[SHA1_BLOCK_SIZE - 8..SHA1_BLOCK_SIZE].copy_from_slice(&bitcount_be);

    // SAFETY: `ctx.buf` is a valid SHA1 block.
    unsafe {
        sha1_blocks_generic(&mut ctx.state, ctx.buf.as_ptr(), 1);
    }

    let mut j: usize = 0;
    while j < SHA1_DIGEST_SIZE {
        // SAFETY: Caller guarantees `out` is valid for `SHA1_DIGEST_SIZE` bytes.
        unsafe {
            put_unaligned_be32(ctx.state.h[j / 4], out.add(j));
        }
        j += 4;
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn sha1_final(ctx: *mut Sha1Ctx, out: *mut u8) {
    // SAFETY: Caller guarantees `ctx` and `out` are valid pointers.
    unsafe {
        let ctx = &mut *ctx;
        __sha1_final(ctx, out);
        memzero_explicit_bytes(ctx as *mut Sha1Ctx as *mut u8, core::mem::size_of::<Sha1Ctx>());
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn sha1(data: *const u8, len: usize, out: *mut u8) {
    // SAFETY: Caller guarantees pointers are valid for the stated lengths.
    unsafe {
        let mut ctx = Sha1Ctx {
            state: sha1_iv(),
            bytecount: 0,
            buf: [0u8; SHA1_BLOCK_SIZE],
        };
        sha1_init(&mut ctx as *mut Sha1Ctx);
        sha1_update(&mut ctx as *mut Sha1Ctx, data, len);
        sha1_final(&mut ctx as *mut Sha1Ctx, out);
    }
}

unsafe fn __hmac_sha1_preparekey(
    istate: &mut Sha1BlockState,
    ostate: &mut Sha1BlockState,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    let mut derived_key = [0u8; SHA1_BLOCK_SIZE];

    if raw_key_len > SHA1_BLOCK_SIZE {
        // SAFETY: Caller guarantees `raw_key` is valid for `raw_key_len` bytes.
        unsafe {
            sha1(raw_key, raw_key_len, derived_key.as_mut_ptr());
        }
    } else if raw_key_len != 0 {
        // SAFETY: Caller guarantees `raw_key` is valid for `raw_key_len` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(raw_key, derived_key.as_mut_ptr(), raw_key_len);
        }
    }

    let mut i: usize = 0;
    while i < SHA1_BLOCK_SIZE {
        derived_key[i] ^= HMAC_IPAD_VALUE;
        i += 1;
    }
    *istate = sha1_iv();
    // SAFETY: `derived_key` is a valid SHA1 block.
    unsafe {
        sha1_blocks_generic(istate, derived_key.as_ptr(), 1);
    }

    let mut j: usize = 0;
    while j < SHA1_BLOCK_SIZE {
        derived_key[j] ^= HMAC_OPAD_VALUE ^ HMAC_IPAD_VALUE;
        j += 1;
    }
    *ostate = sha1_iv();
    // SAFETY: `derived_key` is a valid SHA1 block.
    unsafe {
        sha1_blocks_generic(ostate, derived_key.as_ptr(), 1);
    }

    memzero_explicit_bytes(derived_key.as_mut_ptr(), derived_key.len());
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn hmac_sha1_preparekey(
    key: *mut HmacSha1Key,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: Caller guarantees `key` and `raw_key` are valid pointers.
    unsafe {
        let key = &mut *key;
        __hmac_sha1_preparekey(&mut key.istate, &mut key.ostate, raw_key, raw_key_len);
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn hmac_sha1_init(ctx: *mut HmacSha1Ctx, key: *const HmacSha1Key) {
    // SAFETY: Caller guarantees `ctx` and `key` are valid pointers.
    unsafe {
        let ctx = &mut *ctx;
        let key = &*key;
        ctx.sha_ctx.state = key.istate;
        ctx.sha_ctx.bytecount = SHA1_BLOCK_SIZE as u64;
        ctx.ostate = key.ostate;
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn hmac_sha1_init_usingrawkey(
    ctx: *mut HmacSha1Ctx,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: Caller guarantees `ctx` and `raw_key` are valid pointers.
    unsafe {
        let ctx = &mut *ctx;
        __hmac_sha1_preparekey(&mut ctx.sha_ctx.state, &mut ctx.ostate, raw_key, raw_key_len);
        ctx.sha_ctx.bytecount = SHA1_BLOCK_SIZE as u64;
    }
}

#[inline]
unsafe fn hmac_sha1_update(ctx: *mut HmacSha1Ctx, data: *const u8, len: usize) {
    // SAFETY: Caller guarantees `ctx` and `data` are valid pointers.
    unsafe {
        let ctx = &mut *ctx;
        sha1_update(&mut ctx.sha_ctx as *mut Sha1Ctx, data, len);
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn hmac_sha1_final(ctx: *mut HmacSha1Ctx, out: *mut u8) {
    // SAFETY: Caller guarantees `ctx` and `out` are valid pointers.
    unsafe {
        let ctx = &mut *ctx;

        // Generate the padded input for the outer hash in ctx->sha_ctx.buf.
        let buf_ptr = ctx.sha_ctx.buf.as_mut_ptr();
        __sha1_final(&mut ctx.sha_ctx, buf_ptr);

        let mut i = SHA1_DIGEST_SIZE;
        while i < SHA1_BLOCK_SIZE {
            ctx.sha_ctx.buf[i] = 0;
            i += 1;
        }
        ctx.sha_ctx.buf[SHA1_DIGEST_SIZE] = 0x80;

        let tail: u32 = (8u32) * ((SHA1_BLOCK_SIZE as u32) + (SHA1_DIGEST_SIZE as u32));
        let tail_be = tail.to_be_bytes();
        ctx.sha_ctx.buf[SHA1_BLOCK_SIZE - 4..SHA1_BLOCK_SIZE].copy_from_slice(&tail_be);

        // Compute the outer hash, which gives the HMAC value.
        sha1_blocks_generic(&mut ctx.ostate, ctx.sha_ctx.buf.as_ptr(), 1);

        let mut j: usize = 0;
        while j < SHA1_DIGEST_SIZE {
            put_unaligned_be32(ctx.ostate.h[j / 4], out.add(j));
            j += 4;
        }

        memzero_explicit_bytes(
            ctx as *mut HmacSha1Ctx as *mut u8,
            core::mem::size_of::<HmacSha1Ctx>(),
        );
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn hmac_sha1(
    key: *const HmacSha1Key,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    // SAFETY: Caller guarantees all pointers are valid for the stated lengths.
    unsafe {
        let mut ctx = HmacSha1Ctx {
            sha_ctx: Sha1Ctx {
                state: sha1_iv(),
                bytecount: 0,
                buf: [0u8; SHA1_BLOCK_SIZE],
            },
            ostate: sha1_iv(),
        };
        hmac_sha1_init(&mut ctx as *mut HmacSha1Ctx, key);
        hmac_sha1_update(&mut ctx as *mut HmacSha1Ctx, data, data_len);
        hmac_sha1_final(&mut ctx as *mut HmacSha1Ctx, out);
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha1.h`.
pub unsafe extern "C" fn hmac_sha1_usingrawkey(
    raw_key: *const u8,
    raw_key_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    // SAFETY: Caller guarantees all pointers are valid for the stated lengths.
    unsafe {
        let mut ctx = HmacSha1Ctx {
            sha_ctx: Sha1Ctx {
                state: sha1_iv(),
                bytecount: 0,
                buf: [0u8; SHA1_BLOCK_SIZE],
            },
            ostate: sha1_iv(),
        };
        hmac_sha1_init_usingrawkey(&mut ctx as *mut HmacSha1Ctx, raw_key, raw_key_len);
        hmac_sha1_update(&mut ctx as *mut HmacSha1Ctx, data, data_len);
        hmac_sha1_final(&mut ctx as *mut HmacSha1Ctx, out);
    }
}

kernel::export_c_symbol_gpl!(sha1_init);
kernel::export_c_symbol_gpl!(sha1_update);
kernel::export_c_symbol_gpl!(sha1_final);
kernel::export_c_symbol_gpl!(sha1);
kernel::export_c_symbol_gpl!(hmac_sha1_preparekey);
kernel::export_c_symbol_gpl!(hmac_sha1_init);
kernel::export_c_symbol_gpl!(hmac_sha1_init_usingrawkey);
kernel::export_c_symbol_gpl!(hmac_sha1_final);
kernel::export_c_symbol_gpl!(hmac_sha1);
kernel::export_c_symbol_gpl!(hmac_sha1_usingrawkey);




#[kunit_tests(rust_sha1)]
mod tests {
    use super::*;

    #[test]
    fn sha1_empty() {
        let mut out = [0u8; SHA1_DIGEST_SIZE];
        let data: [u8; 0] = [];
        // SAFETY: `data` is valid for 0 bytes and `out` is valid for digest size.
        unsafe {
            sha1(data.as_ptr(), 0, out.as_mut_ptr());
        }
        let expected: [u8; SHA1_DIGEST_SIZE] = [
            0xda, 0x39, 0xa3, 0xee, 0x5e, 0x6b, 0x4b, 0x0d, 0x32, 0x55, 0xbf, 0xef, 0x95, 0x60,
            0x18, 0x90, 0xaf, 0xd8, 0x07, 0x09,
        ];
        assert_eq!(out, expected);
    }

    #[test]
    fn sha1_abc() {
        let mut out = [0u8; SHA1_DIGEST_SIZE];
        let data = b"abc";
        // SAFETY: `data` and `out` are valid for the stated lengths.
        unsafe {
            sha1(data.as_ptr(), data.len(), out.as_mut_ptr());
        }
        let expected: [u8; SHA1_DIGEST_SIZE] = [
            0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78, 0x50,
            0xc2, 0x6c, 0x9c, 0xd0, 0xd8, 0x9d,
        ];
        assert_eq!(out, expected);
    }

    #[test]
    fn sha1_multi_block() {
        let mut out = [0u8; SHA1_DIGEST_SIZE];
        let data = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        // SAFETY: `data` and `out` are valid for the stated lengths.
        unsafe {
            sha1(data.as_ptr(), data.len(), out.as_mut_ptr());
        }
        let expected: [u8; SHA1_DIGEST_SIZE] = [
            0x84, 0x98, 0x3e, 0x44, 0x1c, 0x3b, 0xd2, 0x6e, 0xba, 0xae, 0x4a, 0xa1, 0xf9, 0x51,
            0x29, 0xe5, 0xe5, 0x46, 0x70, 0xf1,
        ];
        assert_eq!(out, expected);
    }

    #[test]
    fn sha1_incremental_equals_oneshot() {
        let data = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let mut oneshot = [0u8; SHA1_DIGEST_SIZE];
        // SAFETY: `data` and `oneshot` are valid for the stated lengths.
        unsafe {
            sha1(data.as_ptr(), data.len(), oneshot.as_mut_ptr());
        }

        let mut ctx = Sha1Ctx {
            state: sha1_iv(),
            bytecount: 0,
            buf: [0u8; SHA1_BLOCK_SIZE],
        };
        let mut incremental = [0u8; SHA1_DIGEST_SIZE];
        // SAFETY: pointers are valid and offsets stay within `data`.
        unsafe {
            sha1_init(&mut ctx as *mut Sha1Ctx);
            sha1_update(&mut ctx as *mut Sha1Ctx, data.as_ptr(), 1);
            sha1_update(&mut ctx as *mut Sha1Ctx, data.as_ptr().add(1), 2);
            sha1_update(&mut ctx as *mut Sha1Ctx, data.as_ptr().add(3), 10);
            sha1_update(
                &mut ctx as *mut Sha1Ctx,
                data.as_ptr().add(13),
                data.len() - 13,
            );
            sha1_final(&mut ctx as *mut Sha1Ctx, incremental.as_mut_ptr());
        }
        assert_eq!(incremental, oneshot);
    }

    #[test]
    fn hmac_sha1_rfc2202() {
        let key = [0x0bu8; 20];
        let msg = b"Hi There";
        let mut out = [0u8; SHA1_DIGEST_SIZE];
        // SAFETY: key/message/output buffers are valid for the stated lengths.
        unsafe {
            hmac_sha1_usingrawkey(
                key.as_ptr(),
                key.len(),
                msg.as_ptr(),
                msg.len(),
                out.as_mut_ptr(),
            );
        }
        let expected: [u8; SHA1_DIGEST_SIZE] = [
            0xb6, 0x17, 0x31, 0x86, 0x55, 0x05, 0x72, 0x64, 0xe2, 0x8b, 0xc0, 0xb6, 0xfb, 0x37,
            0x8c, 0x8e, 0xf1, 0x46, 0xbe, 0x00,
        ];
        assert_eq!(out, expected);
    }
}
