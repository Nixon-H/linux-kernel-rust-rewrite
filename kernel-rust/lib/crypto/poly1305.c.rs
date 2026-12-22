// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/poly1305.c`.
//!
//! This file is only the upstream block-buffering wrapper. The arithmetic
//! backend boundary is intentionally preserved: generic block operations call
//! the separately migrated `poly1305_core_setkey`, `poly1305_core_blocks`, and
//! `poly1305_core_emit` implementation rather than embedding a duplicate
//! backend here. Architecture acceleration is outside this generic scope.

use kernel::ffi::{c_uint, c_void};
use kernel::prelude::*;

const POLY1305_BLOCK_SIZE: usize = 16;
const POLY1305_KEY_SIZE: usize = 32;
const POLY1305_DIGEST_SIZE: usize = 16;

#[cfg(CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "1")]
const POLY1305_RSIZE: usize = 1;
#[cfg(CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "2")]
const POLY1305_RSIZE: usize = 2;
#[cfg(CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "9")]
const POLY1305_RSIZE: usize = 9;
#[cfg(CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "11")]
const POLY1305_RSIZE: usize = 11;
#[cfg(not(any(
    CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "1",
    CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "2",
    CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "9",
    CONFIG_CRYPTO_LIB_POLY1305_RSIZE = "11"
)))]
compile_error!("unsupported CONFIG_CRYPTO_LIB_POLY1305_RSIZE");

/// Union payload of C `struct poly1305_key`.
#[repr(C)]
#[derive(Copy, Clone)]
union Poly1305KeyFields {
    r: [u32; 5],
    r64: [u64; 3],
}

/// C `struct poly1305_key`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Poly1305Key {
    fields: Poly1305KeyFields,
}

/// C `struct poly1305_core_key`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Poly1305CoreKey {
    key: Poly1305Key,
    precomputed_s: Poly1305Key,
}

/// Union payload of C `struct poly1305_state`.
#[repr(C)]
#[derive(Copy, Clone)]
union Poly1305StateFields {
    h: [u32; 5],
    h64: [u64; 3],
}

/// C `struct poly1305_state`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Poly1305State {
    fields: Poly1305StateFields,
}

/// Key union inside C `struct poly1305_block_state`.
#[repr(C)]
#[derive(Copy, Clone)]
union Poly1305BlockKey {
    opaque_r: [Poly1305Key; POLY1305_RSIZE],
    core_r: Poly1305CoreKey,
}

/// C `struct poly1305_block_state`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Poly1305BlockState {
    h: Poly1305State,
    key: Poly1305BlockKey,
}

/// C `struct poly1305_desc_ctx`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Poly1305DescCtx {
    buf: [u8; POLY1305_BLOCK_SIZE],
    buflen: c_uint,
    s: [u32; 4],
    state: Poly1305BlockState,
}

const fn max(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

const fn round_up(n: usize, align: usize) -> usize {
    (n + align - 1) & !(align - 1)
}

const KEY_SIZE: usize = core::mem::size_of::<Poly1305Key>();
const KEY_ALIGN: usize = core::mem::align_of::<Poly1305Key>();
const BLOCK_KEY_SIZE: usize = max(KEY_SIZE * POLY1305_RSIZE, core::mem::size_of::<Poly1305CoreKey>());
const BLOCK_STATE_SIZE: usize = core::mem::size_of::<Poly1305State>() + BLOCK_KEY_SIZE;
const DESC_STATE_OFFSET: usize = round_up(16 + 4 + 16, KEY_ALIGN);
const DESC_SIZE: usize = DESC_STATE_OFFSET + BLOCK_STATE_SIZE;

const _: () = assert!(KEY_SIZE == round_up(24, KEY_ALIGN));
const _: () = assert!(core::mem::size_of::<Poly1305CoreKey>() == KEY_SIZE * 2);
const _: () = assert!(core::mem::size_of::<Poly1305State>() == KEY_SIZE);
const _: () = assert!(core::mem::align_of::<Poly1305State>() == KEY_ALIGN);
const _: () = assert!(core::mem::size_of::<Poly1305BlockKey>() == BLOCK_KEY_SIZE);
const _: () = assert!(core::mem::size_of::<Poly1305BlockState>() == BLOCK_STATE_SIZE);
const _: () = assert!(core::mem::offset_of!(Poly1305DescCtx, state) == DESC_STATE_OFFSET);
const _: () = assert!(core::mem::size_of::<Poly1305DescCtx>() == DESC_SIZE);

unsafe extern "C" {
    fn poly1305_core_setkey(key: *mut Poly1305CoreKey, raw_key: *const u8);
    fn poly1305_core_blocks(
        state: *mut Poly1305State,
        key: *const Poly1305CoreKey,
        src: *const c_void,
        nblocks: c_uint,
        hibit: u32,
    );
    fn poly1305_core_emit(state: *const Poly1305State, nonce: *const u32, dst: *mut c_void);
}

#[inline]
fn round_down(n: usize, d: usize) -> usize {
    n - (n % d)
}

#[inline(always)]
fn unlikely(b: bool) -> bool {
    b
}

#[inline(always)]
unsafe fn get_unaligned_le32(ptr: *const u8) -> u32 {
    let mut bytes = [0u8; 4];
    unsafe { core::ptr::copy_nonoverlapping(ptr, bytes.as_mut_ptr(), 4) };
    u32::from_le_bytes(bytes)
}

unsafe fn memzero_explicit_desc(desc: *mut Poly1305DescCtx) {
    unsafe {
        let ptr = desc.cast::<u8>();
        let len = core::mem::size_of::<Poly1305DescCtx>();
        let mut i = 0usize;
        while i < len {
            core::ptr::write_volatile(ptr.add(i), 0);
            i += 1;
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

/// Exact transcription of header-inline `poly1305_block_init_generic`.
unsafe fn poly1305_block_init_generic(desc: *mut Poly1305BlockState, key: *const u8) {
    unsafe {
        (*desc).h.fields.h64 = [0; 3];
        poly1305_core_setkey(core::ptr::addr_of_mut!((*desc).key.core_r), key);
    }
}

/// Exact transcription of header-inline `poly1305_blocks_generic`.
unsafe fn poly1305_blocks_generic(
    state: *mut Poly1305BlockState,
    src: *const u8,
    len: c_uint,
    padbit: u32,
) {
    unsafe {
        poly1305_core_blocks(
            core::ptr::addr_of_mut!((*state).h),
            core::ptr::addr_of!((*state).key.core_r),
            src.cast(),
            len / POLY1305_BLOCK_SIZE as c_uint,
            padbit,
        );
    }
}

/// Exact transcription of header-inline `poly1305_emit_generic`.
unsafe fn poly1305_emit_generic(state: *const Poly1305State, digest: *mut u8, nonce: *const u32) {
    unsafe { poly1305_core_emit(state, nonce, digest.cast()) };
}

/// Initialize a Poly1305 descriptor context with a 32-byte key exactly as upstream.
///
/// # Safety
/// `desc` must be valid for writes and `key` readable for 32 bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_init(desc: *mut Poly1305DescCtx, key: *const u8) {
    unsafe {
        (*desc).s[0] = get_unaligned_le32(key.add(16));
        (*desc).s[1] = get_unaligned_le32(key.add(20));
        (*desc).s[2] = get_unaligned_le32(key.add(24));
        (*desc).s[3] = get_unaligned_le32(key.add(28));
        (*desc).buflen = 0;
        poly1305_block_init_generic(core::ptr::addr_of_mut!((*desc).state), key);
    }
}
kernel::export_c_symbol!(poly1305_init);

/// Update Poly1305 with input bytes exactly as upstream.
///
/// # Safety
/// `desc` must be initialized and `src` readable for `nbytes` bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_update(
    desc: *mut Poly1305DescCtx,
    mut src: *const u8,
    mut nbytes: c_uint,
) {
    unsafe {
        if (*desc).buflen.wrapping_add(nbytes) >= POLY1305_BLOCK_SIZE as c_uint {
            if (*desc).buflen != 0 {
                let l = POLY1305_BLOCK_SIZE as c_uint - (*desc).buflen;
                let lu = l as usize;
                core::ptr::copy_nonoverlapping(
                    src,
                    (*desc).buf.as_mut_ptr().add((*desc).buflen as usize),
                    lu,
                );
                src = src.add(lu);
                nbytes -= l;

                poly1305_blocks_generic(
                    core::ptr::addr_of_mut!((*desc).state),
                    (*desc).buf.as_ptr(),
                    POLY1305_BLOCK_SIZE as c_uint,
                    1,
                );
                (*desc).buflen = 0;
            }

            let bulk_len = round_down(nbytes as usize, POLY1305_BLOCK_SIZE);
            nbytes %= POLY1305_BLOCK_SIZE as c_uint;

            if bulk_len != 0 {
                poly1305_blocks_generic(
                    core::ptr::addr_of_mut!((*desc).state),
                    src,
                    bulk_len as c_uint,
                    1,
                );
                src = src.add(bulk_len);
            }
        }

        if nbytes != 0 {
            core::ptr::copy_nonoverlapping(
                src,
                (*desc).buf.as_mut_ptr().add((*desc).buflen as usize),
                nbytes as usize,
            );
            (*desc).buflen += nbytes;
        }
    }
}
kernel::export_c_symbol!(poly1305_update);

/// Finalize Poly1305 and emit a 16-byte tag exactly as upstream.
///
/// # Safety
/// `desc` must be initialized and `dst` writable for 16 bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_final(desc: *mut Poly1305DescCtx, dst: *mut u8) {
    unsafe {
        if unlikely((*desc).buflen != 0) {
            (*desc).buf[(*desc).buflen as usize] = 1;
            (*desc).buflen += 1;
            core::ptr::write_bytes(
                (*desc).buf.as_mut_ptr().add((*desc).buflen as usize),
                0,
                POLY1305_BLOCK_SIZE - (*desc).buflen as usize,
            );
            poly1305_blocks_generic(
                core::ptr::addr_of_mut!((*desc).state),
                (*desc).buf.as_ptr(),
                POLY1305_BLOCK_SIZE as c_uint,
                0,
            );
        }

        poly1305_emit_generic(
            core::ptr::addr_of!((*desc).state.h),
            dst,
            (*desc).s.as_ptr(),
        );
        memzero_explicit_desc(desc);
    }
}
kernel::export_c_symbol!(poly1305_final);

#[kunit_tests(rust_poly1305)]
mod tests {
    use super::*;

    const KEY: [u8; POLY1305_KEY_SIZE] = [
        0x85, 0xd6, 0xbe, 0x78, 0x57, 0x55, 0x6d, 0x33,
        0x7f, 0x44, 0x52, 0xfe, 0x42, 0xd5, 0x06, 0xa8,
        0x01, 0x03, 0x80, 0x8a, 0xfb, 0x0d, 0xb2, 0xfd,
        0x4a, 0xbf, 0xf6, 0xaf, 0x41, 0x49, 0xf5, 0x1b,
    ];
    const MSG: [u8; 34] = *b"Cryptographic Forum Research Group";
    const RFC7539_TAG: [u8; POLY1305_DIGEST_SIZE] = [
        0xa8, 0x06, 0x1d, 0xc1, 0x30, 0x51, 0x36, 0xc6,
        0xc2, 0x2b, 0x8b, 0xaf, 0x0c, 0x01, 0x27, 0xa9,
    ];

    unsafe fn oneshot(msg: &[u8], out: &mut [u8; POLY1305_DIGEST_SIZE]) {
        unsafe {
            let mut desc: Poly1305DescCtx = core::mem::zeroed();
            poly1305_init(&mut desc, KEY.as_ptr());
            poly1305_update(&mut desc, msg.as_ptr(), msg.len() as c_uint);
            poly1305_final(&mut desc, out.as_mut_ptr());
        }
    }

    #[test]
    fn rfc7539_vector() {
        let mut tag = [0u8; POLY1305_DIGEST_SIZE];
        unsafe { oneshot(&MSG, &mut tag) };
        assert_eq!(tag, RFC7539_TAG);
    }

    #[test]
    fn empty_input_matches_rfc7539_model() {
        let mut tag = [0u8; POLY1305_DIGEST_SIZE];
        unsafe { oneshot(&[], &mut tag) };
        assert_eq!(
            tag,
            [
                0x01, 0x03, 0x80, 0x8a, 0xfb, 0x0d, 0xb2, 0xfd,
                0x4a, 0xbf, 0xf6, 0xaf, 0x41, 0x49, 0xf5, 0x1b,
            ]
        );
    }

    #[test]
    fn incremental_equals_oneshot() {
        let mut one = [0u8; POLY1305_DIGEST_SIZE];
        let mut inc = [0u8; POLY1305_DIGEST_SIZE];
        unsafe {
            oneshot(&MSG, &mut one);

            let mut desc: Poly1305DescCtx = core::mem::zeroed();
            poly1305_init(&mut desc, KEY.as_ptr());
            let mut i = 0usize;
            while i < MSG.len() {
                poly1305_update(&mut desc, MSG.as_ptr().add(i), 1);
                i += 1;
            }
            poly1305_final(&mut desc, inc.as_mut_ptr());
        }
        assert_eq!(inc, one);
        assert_eq!(inc, RFC7539_TAG);
    }

    #[test]
    fn uneven_chunks_equal_oneshot() {
        let mut one = [0u8; POLY1305_DIGEST_SIZE];
        let mut chunked = [0u8; POLY1305_DIGEST_SIZE];
        unsafe {
            oneshot(&MSG, &mut one);

            let mut desc: Poly1305DescCtx = core::mem::zeroed();
            poly1305_init(&mut desc, KEY.as_ptr());
            poly1305_update(&mut desc, MSG.as_ptr(), 5);
            poly1305_update(&mut desc, MSG.as_ptr().add(5), 7);
            poly1305_update(&mut desc, MSG.as_ptr().add(12), 16);
            poly1305_update(&mut desc, MSG.as_ptr().add(28), 6);
            poly1305_final(&mut desc, chunked.as_mut_ptr());
        }
        assert_eq!(chunked, one);
        assert_eq!(chunked, RFC7539_TAG);
    }

    #[test]
    fn exact_block_multiple_needs_no_final_padding_block() {
        let mut tag = [0u8; POLY1305_DIGEST_SIZE];
        unsafe { oneshot(&MSG[..32], &mut tag) };
        assert_eq!(
            tag,
            [
                0xdf, 0x33, 0xcb, 0xbe, 0xe5, 0xc2, 0x81, 0xca,
                0xf2, 0x3e, 0x2a, 0x60, 0x65, 0xf8, 0xa2, 0xf4,
            ]
        );
    }

    #[test]
    fn final_zeroizes_entire_descriptor() {
        let mut tag = [0u8; POLY1305_DIGEST_SIZE];
        unsafe {
            let mut desc: Poly1305DescCtx = core::mem::zeroed();
            poly1305_init(&mut desc, KEY.as_ptr());
            poly1305_update(&mut desc, MSG.as_ptr(), MSG.len() as c_uint);
            poly1305_final(&mut desc, tag.as_mut_ptr());

            let bytes = core::slice::from_raw_parts(
                core::ptr::addr_of!(desc).cast::<u8>(),
                core::mem::size_of::<Poly1305DescCtx>(),
            );
            assert!(bytes.iter().all(|b| *b == 0));
        }
        assert_eq!(tag, RFC7539_TAG);
    }

}
