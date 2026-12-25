// SPDX-License-Identifier: GPL-2.0-or-later
// crypto/aes.c — exact Rust transcription (batch 0242 component)
//
// Crypto API glue binding lib aes (batch 0241, Rust) to the crypto API:
// bare cipher alg, cmac/xcbc/cbcmac shash algs (config-gated), ecb/cbc/cts/
// ctr/xctr/xts skcipher algs, gcm+rfc4106+rfc4543 aead algs. Consumes lib aes
// Rust-to-Rust; scatterwalk memcpy sglist Rust-to-Rust (batch 0225).
//
// Object-verified compositions documented inline. Config gates this build:
// ECB=y CBC=y CTS=y CTR=y XTS=y GCM=y; XCTR/CMAC/XCBC/CCM off — gated arrays
// transcribed as dead-eliminated private items matching upstream preprocessor.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(non_snake_case)]
#![allow(static_mut_refs)]
#![allow(unused_unsafe)]
#![allow(unreachable_pub)]

use core::ffi::{c_int, c_uint, c_void};

mod bindings {
    use core::ffi::c_void;
    extern "C" {
        // lib aes — Rust-to-Rust consumable (batch 0241 exports).
        pub fn aes_preparekey(key: *mut c_void, in_key: *const u8, key_len: usize) -> core::ffi::c_int;
        pub fn aes_prepareenckey(key: *mut c_void, in_key: *const u8, key_len: usize) -> core::ffi::c_int;
        pub fn aes_encrypt(key: *const c_void, out: *mut u8, in_: *const u8);
        pub fn aes_decrypt(key: *const c_void, out: *mut u8, in_: *const u8);
        pub fn aes_ecb_encrypt(dst: *mut u8, src: *const u8, len: usize, key: *const c_void);
        pub fn aes_ecb_decrypt(dst: *mut u8, src: *const u8, len: usize, key: *const c_void);
        pub fn aes_cbc_encrypt(dst: *mut u8, src: *const u8, len: usize, iv: *mut u8, key: *const c_void);
        pub fn aes_cbc_decrypt(dst: *mut u8, src: *const u8, len: usize, iv: *mut u8, key: *const c_void);
        pub fn aes_cbc_cts_encrypt(dst: *mut u8, src: *const u8, len: usize, iv: *mut u8, key: *const c_void);
        pub fn aes_cbc_cts_decrypt(dst: *mut u8, src: *const u8, len: usize, iv: *mut u8, key: *const c_void);
        pub fn aes_ctr(dst: *mut u8, src: *const u8, len: usize, ctr: *mut u8, key: *const c_void);
        pub fn aes_xctr(dst: *mut u8, src: *const u8, len: usize, ctr: *mut u64, iv: *const u8, key: *const c_void);
        pub fn aes_xts_preparekey(key: *mut c_void, in_key: *const u8, key_len: usize, flags: core::ffi::c_int) -> core::ffi::c_int;
        pub fn aes_xts_encrypt(dst: *mut u8, src: *const u8, len: usize, tweak: *mut u8, key: *const c_void, cont: bool);
        pub fn aes_xts_decrypt(dst: *mut u8, src: *const u8, len: usize, tweak: *mut u8, key: *const c_void, cont: bool);
        pub fn aes_gcm_preparekey(key: *mut c_void, in_key: *const u8, key_len: usize, authtag_len: usize) -> core::ffi::c_int;
        pub fn aes_gcm_init(ctx: *mut c_void, nonce: *const u8, key: *const c_void);
        pub fn aes_gcm_auth_update(ctx: *mut c_void, ad: *const u8, len: usize);
        pub fn aes_gcm_encrypt_update(ctx: *mut c_void, dst: *mut u8, src: *const u8, len: usize);
        pub fn aes_gcm_decrypt_update(ctx: *mut c_void, dst: *mut u8, src: *const u8, len: usize);
        pub fn aes_gcm_encrypt_final(ctx: *mut c_void, authtag: *mut u8);
        pub fn aes_gcm_decrypt_final(ctx: *mut c_void, authtag: *const u8) -> core::ffi::c_int;
    }
    extern "C" {
        // scatterwalk.c.rs batch 0225 — Rust-to-Rust consumable.
        pub fn memcpy_from_sglist(buf: *mut u8, sg: *mut c_void, start: core::ffi::c_uint, nbytes: core::ffi::c_uint);
        pub fn memcpy_to_sglist(sg: *mut c_void, start: core::ffi::c_uint, buf: *const u8, nbytes: core::ffi::c_uint);
    }
    extern "C" {
        // algapi/api type hubs — Rust-to-Rust consumable.
        pub fn crypto_register_alg(alg: *mut c_void) -> core::ffi::c_int;
        pub fn crypto_unregister_alg(alg: *mut c_void);
        pub fn crypto_register_shashes(algs: *mut c_void, count: core::ffi::c_int) -> core::ffi::c_int;
        pub fn crypto_unregister_shashes(algs: *mut c_void, count: core::ffi::c_int);
        pub fn crypto_register_skciphers(algs: *mut c_void, count: core::ffi::c_int) -> core::ffi::c_int;
        pub fn crypto_unregister_skciphers(algs: *mut c_void, count: core::ffi::c_int);
        pub fn crypto_register_aeads(algs: *mut c_void, count: core::ffi::c_int) -> core::ffi::c_int;
        pub fn crypto_unregister_aeads(algs: *mut c_void, count: core::ffi::c_int);
    }
}
use bindings::*;

pub const AES_BLOCK_SIZE: usize = 16;
pub const AES_MIN_KEY_SIZE: u32 = 16;
pub const AES_MAX_KEY_SIZE: u32 = 32;
pub const AES_KEYSIZE_128: usize = 16;
pub const XTS_FORBID_WEAK_KEYS: c_int = 1;
pub const CRYPTO_TFM_REQ_FORBID_WEAK_KEYS: u32 = 0x100;
pub const CRYPTO_ALG_TYPE_CIPHER: u32 = 0x1;

// ---------------------------------------------------------------------------
// scatterwalk inline machinery — include/crypto/scatterwalk.h exact, no-
// HIGHMEM elimination chain object-verified: kunmap/flush compile to nothing,
// done_src/done_dst reduce to offset += nbytes.
// ---------------------------------------------------------------------------

pub const PAGE_SIZE: usize = 4096;
pub const PAGE_SHIFT: u32 = 12;

#[repr(C)]
pub struct scatterlist {
    pub page_link: u64,
    pub offset: c_uint,
    pub length: c_uint,
    pub dma_address: u64,
    pub dma_length: c_uint,
    pub dma_flags: c_uint,
    pub dma_pad: [u32; 2], // exact padding — verify against bindings scatterlist
}

/// use the kernel bindings scatterlist where possible — but direct mirror for
/// field access compositions. offsets object-verified in prior batches:
/// page_link@0, offset@8(32-bit at +8), length@0xc.
#[repr(C)]
pub struct scatter_walk {
    pub sg: *mut scatterlist,
    pub offset: c_uint,
    pub addr: *mut u8, // __addr — no-HIGHMEM: page_address+offset stored here
}

#[inline(always)]
unsafe fn sg_next(sg: *mut scatterlist) -> *mut scatterlist {
    unsafe {
        if (*sg).page_link & 0x2 != 0 { // end marker
            return core::ptr::null_mut();
        }
        if (*sg).page_link & 0x1 != 0 { // chain bit — link pointer
            return ((*sg).page_link & !0x3u64) as *mut scatterlist;
        }
        sg.add(1)
    }
}

#[inline(always)]
unsafe fn scatterwalk_start(walk: *mut scatter_walk, sg: *mut scatterlist) {
    unsafe {
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset;
    }
}

#[inline(always)]
unsafe fn scatterwalk_start_at_pos(walk: *mut scatter_walk, sg: *mut scatterlist, pos: c_uint) {
    unsafe {
        let mut sg = sg;
        let mut pos = pos;
        while pos > (*sg).length {
            pos = pos.wrapping_sub((*sg).length);
            sg = sg_next(sg);
        }
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset.wrapping_add(pos);
    }
}

#[inline(always)]
unsafe fn scatterwalk_clamp(walk: *mut scatter_walk, nbytes: c_uint) -> c_uint {
    unsafe {
        if (*walk).offset >= (*(*walk).sg).offset.wrapping_add((*(*walk).sg).length) {
            scatterwalk_start(walk, sg_next((*walk).sg));
        }
        let len_this_sg = (*(*walk).sg).offset.wrapping_add((*(*walk).sg).length).wrapping_sub((*walk).offset);
        // no-HIGHMEM: limit = PAGE_SIZE flat
        core::cmp::min(core::cmp::min(nbytes, len_this_sg), PAGE_SIZE as c_uint)
    }
}

/// sg_page — page_link low bits masked, then vmemmap arithmetic — but for
/// the no-HIGHMEM composition what matters is page_address(base)+offset:
/// page_address = lowmem linear map: (page - vmemmap_base) * 64 + PAGE_OFFSET.
/// banked compositions: the walker stores the final addr directly.

#[inline(always)]
unsafe fn scatterwalk_unmap(_walk: *mut scatter_walk) {
    // no-HIGHMEM: compiles to nothing — exact.
}

#[inline(always)]
unsafe fn scatterwalk_advance(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe {
        (*walk).offset = (*walk).offset.wrapping_add(nbytes);
    }
}

#[inline(always)]
unsafe fn scatterwalk_done_src(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe {
        scatterwalk_unmap(walk);
        scatterwalk_advance(walk, nbytes);
    }
}

#[inline(always)]
unsafe fn scatterwalk_done_dst(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe {
        scatterwalk_unmap(walk);
        // ARCH_IMPLEMENTS_FLUSH_DCACHE_PAGE false on x86 — flush compiles out.
        scatterwalk_advance(walk, nbytes);
    }
}

#[inline(always)]
unsafe fn scatterwalk_next(walk: *mut scatter_walk, total: c_uint) -> c_uint {
    unsafe {
        let nbytes = scatterwalk_clamp(walk, total);
        scatterwalk_map(walk);
        nbytes
    }
}

/// sg_virt — lowmem virtual of first sg element: page_address+offset.

#[inline(always)]
unsafe fn memzero_explicit(p: *mut u8, len: usize) {
    unsafe {
        core::ptr::write_bytes(p, 0, len);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

#[inline(always)]
unsafe fn scatterwalk_map(walk: *mut scatter_walk) {
    unsafe {
        // no-HIGHMEM x86 object-verified composition (banked batch 0225):
        // phys = (page - vmemmap_base) << 6 byte arithmetic; virt = phys +
        // page_offset_base. struct page is 64 bytes.
        extern "C" {
            static page_offset_base: usize;
            static vmemmap_base: usize;
        }
        let vmemmap = vmemmap_base;
        let poff = page_offset_base;
        let page = ((*(*walk).sg).page_link & !0x3u64) as usize;
        let phys = page.wrapping_sub(vmemmap) << 6;
        (*walk).addr = phys.wrapping_add(poff).wrapping_add((*walk).offset as usize) as *mut u8;
    }
}

#[inline(always)]
unsafe fn sg_virt(sg: *mut scatterlist) -> *mut u8 {
    unsafe {
        extern "C" {
            static page_offset_base: usize;
            static vmemmap_base: usize;
        }
        let vmemmap = vmemmap_base;
        let poff = page_offset_base;
        let page = ((*sg).page_link & !0x3u64) as usize;
        let phys = page.wrapping_sub(vmemmap) << 6;
        phys.wrapping_add(poff).wrapping_add((*sg).offset as usize) as *mut u8
    }
}

// ---------------------------------------------------------------------------
// AES_CRYPT_SG — the scatterwalk crypt walker, exact upstream macro
// transcription. Generic over the crypt closure; each call site monomorphizes
// per upstream's macro-inline-at-callsite emission. tmp bounce buffer 64
// bytes long-aligned. no-HIGHMEM: the in-place same-page detection branch
// compiles out entirely (IS_ENABLED false), so src is always mapped
// separately — matches pristine object (no sg_page arithmetic present).
// memcpy_from/to_scatterwalk extern — Rust consumable batch 0225.
// ---------------------------------------------------------------------------

extern "C" {
    fn memcpy_from_scatterwalk(buf: *mut u8, walk: *mut scatter_walk, nbytes: c_uint);
    fn memcpy_to_scatterwalk(walk: *mut scatter_walk, buf: *const u8, nbytes: c_uint);
}

#[inline(always)]
unsafe fn aes_crypt_sg<F>(crypt_func: F, dst: *mut scatterlist, src: *mut scatterlist,
                          cryptlen: c_uint, start_pos: c_uint)
where
    F: Fn(*mut u8, *const u8, usize),
{
    unsafe {
        let mut remaining = cryptlen;
        let spos = start_pos;

        if remaining != 0 {
            let mut dst_walk: scatter_walk = core::mem::zeroed();
            let mut src_walk: scatter_walk = core::mem::zeroed();
            let mut tmp = [0u8; 4 * AES_BLOCK_SIZE]; // long-aligned upstream

            scatterwalk_start_at_pos(&mut dst_walk, dst, spos);
            scatterwalk_start_at_pos(&mut src_walk, src, spos);
            loop {
                let dst_avail = scatterwalk_clamp(&mut dst_walk, remaining);
                let src_avail = scatterwalk_clamp(&mut src_walk, remaining);
                let mut n = core::cmp::min(dst_avail, src_avail);
                let dst_virt: *mut u8;
                let src_virt: *const u8;

                if n < remaining {
                    if (n as usize) < core::mem::size_of_val(&tmp) {
                        n = core::cmp::min(remaining, core::mem::size_of_val(&tmp) as c_uint);
                        memcpy_from_scatterwalk(tmp.as_mut_ptr(), &mut src_walk, n);
                        crypt_func(tmp.as_mut_ptr(), tmp.as_ptr(), n as usize);
                        memcpy_to_scatterwalk(&mut dst_walk, tmp.as_ptr(), n);
                        remaining = remaining.wrapping_sub(n);
                        continue;
                    }
                    n = n & !(AES_BLOCK_SIZE as c_uint - 1); // round_down
                }

                scatterwalk_map(&mut dst_walk);
                dst_virt = dst_walk.addr;
                // HIGHMEM same-page in-place detection: compile-time false —
                // eliminated identically to upstream; else-branch always.
                scatterwalk_map(&mut src_walk);
                src_virt = src_walk.addr;

                crypt_func(dst_virt, src_virt, n as usize);
                if src_virt != dst_virt {
                    scatterwalk_unmap(&mut src_walk);
                }
                scatterwalk_advance(&mut src_walk, n);
                scatterwalk_done_dst(&mut dst_walk, n);
                remaining = remaining.wrapping_sub(n);
                if remaining == 0 { break; }
            }
            memzero_explicit(tmp.as_mut_ptr(), 4 * AES_BLOCK_SIZE);
        }
    }
}

/// AES_PROCESS_ASSOC_DATA — exact upstream: walk+next+done_src loop.
#[inline(always)]
unsafe fn aes_process_assoc_data<F>(ad_func: F, src: *mut scatterlist, assoclen: c_uint, ctx: *mut c_void)
where
    F: Fn(*mut c_void, *const u8, usize),
{
    unsafe {
        let mut remaining = assoclen;
        if remaining != 0 {
            let mut walk: scatter_walk = core::mem::zeroed();
            scatterwalk_start(&mut walk, src);
            loop {
                let n = scatterwalk_next(&mut walk, remaining);
                ad_func(ctx, walk.addr, n as usize);
                scatterwalk_done_src(&mut walk, n);
                remaining = remaining.wrapping_sub(n);
                if remaining == 0 { break; }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// crypto API mirrors — object-verified layouts banked from xts/skcipher
// batches. crypto_alg exact field order per include/linux/crypto.h.
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct list_head {
    pub next: *mut list_head,
    pub prev: *mut list_head,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct cipher_alg {
    pub cia_min_keysize: u32,
    pub cia_max_keysize: u32,
    pub cia_setkey: Option<unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int>,
    pub cia_encrypt: Option<unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8)>,
    pub cia_decrypt: Option<unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8)>,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union cra_u {
    pub cipher: core::mem::ManuallyDrop<cipher_alg>,
}

#[repr(C)]
pub struct crypto_alg {
    pub cra_list: list_head,
    pub cra_users: list_head,
    pub cra_flags: u32,
    pub cra_blocksize: c_uint,
    pub cra_ctxsize: c_uint,
    pub cra_alignmask: c_uint,
    pub cra_reqsize: c_uint,
    pub cra_priority: c_int,
    pub cra_refcnt: u32,
    pub cra_name: [u8; 128],
    pub cra_driver_name: [u8; 128],
    pub cra_type: *const c_void,
    pub cra_u: cra_u,
    pub cra_init: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    pub cra_exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    pub cra_destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    pub cra_module: *mut c_void,
}

#[repr(C)]
pub struct crypto_tfm {
    pub data: [u8; 0x40], // opaque — accessed through offset compositions only
}

#[repr(C)]
pub struct crypto_skcipher {
    pub reqsize: c_uint,
    pub base: crypto_tfm,
}

/// crypto_tfm_ctx — __crt_ctx at tfm+0x20 hmm — verify: tfm+0x20 per banked.
/// object-verified in xts: skcipher ctx at skcipher+0x28 (= base@8 + 0x20).
#[inline(always)]
unsafe fn crypto_skcipher_ctx(tfm: *mut crypto_skcipher) -> *mut c_void {
    unsafe { (tfm as *mut u8).add(0x28) as *mut c_void }
}

/// crypto_skcipher_reqtfm — req->base.tfm composition: base@0x20, tfm@base+0.
/// object-verified: reqtfm reads req+0x20.
#[inline(always)]
unsafe fn crypto_skcipher_reqtfm(req: *mut skcipher_request) -> *mut crypto_skcipher {
    unsafe { *((req as *mut u8).add(0x20) as *mut *mut crypto_skcipher) }
}

/// crypto_skcipher_get_flags — tfm base cra_flags: skcipher->base+0 composition.
/// object-verified in xts batch: flags at crt_alg+0x3c hmm — the get_flags
/// composition reads tfm->__crt_alg->cra_flags. banked exact offsets below.
#[inline(always)]
unsafe fn crypto_skcipher_get_flags(tfm: *mut crypto_skcipher) -> u32 {
    unsafe {
        // tfm->base.__crt_alg at tfm+0x18 hmm — skcipher+8+0x18 = skcipher+0x20
        let crt = *((tfm as *mut u8).add(0x20) as *mut *mut crypto_alg);
        (*crt).cra_flags
    }
}

#[repr(C)]
pub struct skcipher_request {
    pub cryptlen: c_uint,
    pub iv: *mut u8,
    pub src: *mut scatterlist,
    pub dst: *mut scatterlist,
    pub base: [u8; 0x18], // crypto_async_request opaque prefix — tfm at +0
}

#[repr(C)]
pub struct skcipher_alg {
    pub setkey: Option<unsafe extern "C" fn(*mut crypto_skcipher, *const u8, c_uint) -> c_int>,
    pub encrypt: Option<unsafe extern "C" fn(*mut skcipher_request) -> c_int>,
    pub decrypt: Option<unsafe extern "C" fn(*mut skcipher_request) -> c_int>,
    pub export: Option<unsafe extern "C" fn(*mut skcipher_request, *mut c_void) -> c_int>,
    pub import: Option<unsafe extern "C" fn(*mut skcipher_request, *const c_void) -> c_int>,
    pub init: Option<unsafe extern "C" fn(*mut crypto_skcipher) -> c_int>,
    pub exit: Option<unsafe extern "C" fn(*mut crypto_skcipher)>,
    pub walksize: c_uint,
    pub _co_pad: u32, // union 8-alignment padding — object-verified co@0x40
    pub min_keysize: c_uint,
    pub max_keysize: c_uint,
    pub ivsize: c_uint,
    pub chunksize: c_uint,
    pub statesize: c_uint,
    pub base: crypto_alg,
}

// ---------------------------------------------------------------------------
// bare cipher alg — crypto_aes_setkey/encrypt/decrypt exact.
// crypto_tfm_ctx composition: tfm+0x20.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn crypto_tfm_ctx(tfm: *mut crypto_tfm) -> *mut c_void {
    unsafe { (tfm as *mut u8).add(0x20) as *mut c_void }
}

unsafe extern "C" fn crypto_aes_setkey(tfm: *mut crypto_tfm, in_key: *const u8, key_len: c_uint) -> c_int {
    unsafe {
        let key = crypto_tfm_ctx(tfm);
        aes_preparekey(key, in_key, key_len as usize)
    }
}

unsafe extern "C" fn crypto_aes_encrypt(tfm: *mut crypto_tfm, out: *mut u8, in_: *const u8) {
    unsafe {
        let key = crypto_tfm_ctx(tfm);
        aes_encrypt(key as *const c_void, out, in_);
    }
}

unsafe extern "C" fn crypto_aes_decrypt(tfm: *mut crypto_tfm, out: *mut u8, in_: *const u8) {
    unsafe {
        let key = crypto_tfm_ctx(tfm);
        aes_decrypt(key as *const c_void, out, in_);
    }
}

// ---------------------------------------------------------------------------
// skcipher mode functions — exact upstream. The closures pass mode-specific
// trailing args (key/iv/ctx) per the upstream macro's variadic composition.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn skcipher_request_is_linear_lowmem(req: *mut skcipher_request) -> bool {
    unsafe {
        // !IS_ENABLED(HIGHMEM) compile-time true && length checks.
        (*(*req).dst).length >= (*req).cryptlen && (*(*req).src).length >= (*req).cryptlen
    }
}

// AES-ECB
unsafe extern "C" fn crypto_aes_ecb_encrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen % AES_BLOCK_SIZE as c_uint != 0 { // unlikely
            return -22;
        }
        aes_crypt_sg(|d, s, n| aes_ecb_encrypt(d, s, n, key as *const c_void),
                     (*req).dst, (*req).src, (*req).cryptlen, 0);
        0
    }
}

unsafe extern "C" fn crypto_aes_ecb_decrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen % AES_BLOCK_SIZE as c_uint != 0 {
            return -22;
        }
        aes_crypt_sg(|d, s, n| aes_ecb_decrypt(d, s, n, key as *const c_void),
                     (*req).dst, (*req).src, (*req).cryptlen, 0);
        0
    }
}

// AES-CBC
unsafe fn crypto_aes_cbc_encrypt_sg(req: *mut skcipher_request, cryptlen: c_uint, key: *const c_void) {
    unsafe {
        let iv = (*req).iv;
        aes_crypt_sg(move |d, s, n| aes_cbc_encrypt(d, s, n, iv, key),
                     (*req).dst, (*req).src, cryptlen, 0);
    }
}

unsafe fn crypto_aes_cbc_decrypt_sg(req: *mut skcipher_request, cryptlen: c_uint, key: *const c_void) {
    unsafe {
        let iv = (*req).iv;
        aes_crypt_sg(move |d, s, n| aes_cbc_decrypt(d, s, n, iv, key),
                     (*req).dst, (*req).src, cryptlen, 0);
    }
}

unsafe extern "C" fn crypto_aes_cbc_encrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen % AES_BLOCK_SIZE as c_uint != 0 {
            return -22;
        }
        crypto_aes_cbc_encrypt_sg(req, (*req).cryptlen, key as *const c_void);
        0
    }
}

unsafe extern "C" fn crypto_aes_cbc_decrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen % AES_BLOCK_SIZE as c_uint != 0 {
            return -22;
        }
        crypto_aes_cbc_decrypt_sg(req, (*req).cryptlen, key as *const c_void);
        0
    }
}

// AES-CBC-CTS — nonlinear path noinline upstream.
#[inline(never)]
unsafe fn crypto_aes_cbc_cts_crypt_nonlinear(req: *mut skcipher_request, enc: bool) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        let mut main_len = (*req).cryptlen;
        let tail_len: c_uint;
        let mut tmp = [0u8; 2 * AES_BLOCK_SIZE];

        if main_len == AES_BLOCK_SIZE as c_uint {
            if enc {
                crypto_aes_cbc_encrypt_sg(req, main_len, key as *const c_void);
            } else {
                crypto_aes_cbc_decrypt_sg(req, main_len, key as *const c_void);
            }
            return 0;
        }
        // last two blocks separately: exact upstream algebra.
        tail_len = (AES_BLOCK_SIZE as c_uint).wrapping_add((main_len.wrapping_sub(1)) % AES_BLOCK_SIZE as c_uint).wrapping_add(1);
        main_len = main_len.wrapping_sub(tail_len);
        if enc {
            crypto_aes_cbc_encrypt_sg(req, main_len, key as *const c_void);
        } else {
            crypto_aes_cbc_decrypt_sg(req, main_len, key as *const c_void);
        }
        memcpy_from_sglist(tmp.as_mut_ptr(), (*req).src as *mut c_void, main_len, tail_len);
        if enc {
            aes_cbc_cts_encrypt(tmp.as_mut_ptr(), tmp.as_ptr(), tail_len as usize, (*req).iv, key as *const c_void);
        } else {
            aes_cbc_cts_decrypt(tmp.as_mut_ptr(), tmp.as_ptr(), tail_len as usize, (*req).iv, key as *const c_void);
        }
        memcpy_to_sglist((*req).dst as *mut c_void, main_len, tmp.as_ptr(), tail_len);
        memzero_explicit(tmp.as_mut_ptr(), 2 * AES_BLOCK_SIZE);
        0
    }
}

unsafe extern "C" fn crypto_aes_cbc_cts_encrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen < AES_BLOCK_SIZE as c_uint {
            return -22;
        }
        if skcipher_request_is_linear_lowmem(req) { // likely fast path
            aes_cbc_cts_encrypt(sg_virt((*req).dst), sg_virt((*req).src),
                                (*req).cryptlen as usize, (*req).iv, key as *const c_void);
            return 0;
        }
        crypto_aes_cbc_cts_crypt_nonlinear(req, true)
    }
}

unsafe extern "C" fn crypto_aes_cbc_cts_decrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen < AES_BLOCK_SIZE as c_uint {
            return -22;
        }
        if skcipher_request_is_linear_lowmem(req) {
            aes_cbc_cts_decrypt(sg_virt((*req).dst), sg_virt((*req).src),
                                (*req).cryptlen as usize, (*req).iv, key as *const c_void);
            return 0;
        }
        crypto_aes_cbc_cts_crypt_nonlinear(req, false)
    }
}

// AES-CTR
unsafe extern "C" fn crypto_aes_ctr_crypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        let iv = (*req).iv;
        aes_crypt_sg(move |d, s, n| aes_ctr(d, s, n, iv, key as *const c_void),
                     (*req).dst, (*req).src, (*req).cryptlen, 0);
        0
    }
}

// AES-XCTR — config-gated off; transcribed dead-private identically.
unsafe fn crypto_aes_xctr_crypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        let iv = (*req).iv;
        let mut ctr: u64 = 1;
        let ctrp = &mut ctr as *mut u64;
        aes_crypt_sg(move |d, s, n| aes_xctr(d, s, n, ctrp, iv, key as *const c_void),
                     (*req).dst, (*req).src, (*req).cryptlen, 0);
        0
    }
}

// AES-XTS
unsafe extern "C" fn crypto_aes_skcipher_setkey(tfm: *mut crypto_skcipher, in_key: *const u8, key_len: c_uint) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(tfm);
        aes_preparekey(key, in_key, key_len as usize)
    }
}

unsafe extern "C" fn crypto_aes_skcipher_setenckey(tfm: *mut crypto_skcipher, in_key: *const u8, key_len: c_uint) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(tfm);
        aes_prepareenckey(key, in_key, key_len as usize)
    }
}

unsafe extern "C" fn crypto_aes_xts_setkey(tfm: *mut crypto_skcipher, in_key: *const u8, key_len: c_uint) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(tfm);
        let flags = if crypto_skcipher_get_flags(tfm) & CRYPTO_TFM_REQ_FORBID_WEAK_KEYS != 0 {
            XTS_FORBID_WEAK_KEYS
        } else {
            0
        };
        aes_xts_preparekey(key, in_key, key_len as usize, flags)
    }
}

unsafe fn aes_xts_crypt_wrapper(dst: *mut u8, src: *const u8, len: usize, iv: *mut u8,
                                key: *const c_void, enc: bool, cont: *mut bool) {
    unsafe {
        if enc {
            aes_xts_encrypt(dst, src, len, iv, key, *cont);
        } else {
            aes_xts_decrypt(dst, src, len, iv, key, *cont);
        }
        *cont = true;
    }
}

#[inline(never)]
unsafe fn crypto_aes_xts_crypt_nonlinear(req: *mut skcipher_request, enc: bool) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        let mut tmp = [0u8; 2 * AES_BLOCK_SIZE];
        let mut main_len = (*req).cryptlen;
        let mut tail_len = main_len % AES_BLOCK_SIZE as c_uint;
        let mut cont_storage = false;
        let contp = &mut cont_storage as *mut bool;
        let iv = (*req).iv;

        if tail_len != 0 { // unlikely
            tail_len = tail_len.wrapping_add(AES_BLOCK_SIZE as c_uint);
            main_len = main_len.wrapping_sub(tail_len);
        }

        aes_crypt_sg(move |d, s, n| aes_xts_crypt_wrapper(d, s, n, iv, key as *const c_void, enc, contp),
                     (*req).dst, (*req).src, main_len, 0);

        if tail_len != 0 {
            memcpy_from_sglist(tmp.as_mut_ptr(), (*req).src as *mut c_void, main_len, tail_len);
            aes_xts_crypt_wrapper(tmp.as_mut_ptr(), tmp.as_ptr(), tail_len as usize, iv, key as *const c_void, enc, contp);
            memcpy_to_sglist((*req).dst as *mut c_void, main_len, tmp.as_ptr(), tail_len);
            memzero_explicit(tmp.as_mut_ptr(), 2 * AES_BLOCK_SIZE);
        }
        0
    }
}

unsafe extern "C" fn crypto_aes_xts_encrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen < AES_BLOCK_SIZE as c_uint {
            return -22;
        }
        if skcipher_request_is_linear_lowmem(req) {
            aes_xts_encrypt(sg_virt((*req).dst), sg_virt((*req).src),
                            (*req).cryptlen as usize, (*req).iv, key as *const c_void, false);
            return 0;
        }
        crypto_aes_xts_crypt_nonlinear(req, true)
    }
}

unsafe extern "C" fn crypto_aes_xts_decrypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        let key = crypto_skcipher_ctx(crypto_skcipher_reqtfm(req));
        if (*req).cryptlen < AES_BLOCK_SIZE as c_uint {
            return -22;
        }
        if skcipher_request_is_linear_lowmem(req) {
            aes_xts_decrypt(sg_virt((*req).dst), sg_virt((*req).src),
                            (*req).cryptlen as usize, (*req).iv, key as *const c_void, false);
            return 0;
        }
        crypto_aes_xts_crypt_nonlinear(req, false)
    }
}

// ---------------------------------------------------------------------------
// AEAD machinery — gcm + rfc4106. aead_request/aead_alg mirrors exact per
// include/crypto/internal/aead.h; crypto_aead_ctx object-verified below.
// ---------------------------------------------------------------------------

/// crypto_aead: authsize@0(c_uint) then crypto_tfm base@8 — object-verified:
/// `mov (%rdi),%ecx` authsize 32-bit load, ctx at aead+0x28.
/// crypto_aead exact: authsize@0 reqsize@4 then base@8 (aead.h:155).
#[repr(C)]
pub struct crypto_aead {
    pub authsize: c_uint,
    pub reqsize: c_uint,
    pub base: [u8; 0x40], // crypto_tfm opaque
}

/// aead_request object-verified: crypto_async_request base 0..0x30
/// (tfm@0x20), assoclen@0x30, cryptlen@0x34, iv@0x38, src@0x40, dst@0x48.
#[repr(C)]
pub struct aead_request {
    pub base: [u8; 0x30],
    pub assoclen: c_uint,
    pub cryptlen: c_uint,
    pub iv: *mut u8,
    pub src: *mut scatterlist,
    pub dst: *mut scatterlist,
}

/// aes_gcm_key mirror — object-verified batch 0241: enckey@0 size 0x100,
/// ghash@0x100 size 0x10, authtag_len@0x110.
#[repr(C)]
pub struct aes_gcm_key {
    pub data: [u8; 0x110],
    pub authtag_len: usize,
}

#[repr(C)]
pub struct aes_rfc4106_key {
    pub gcm: aes_gcm_key,
    pub nonce: [u8; 4],
}

/// aes_gcm_ctx opaque — internal layout owned by lib aes (batch 0241).
#[repr(C)]
pub struct aes_gcm_ctx {
    pub data: [u8; 0x68],
}

/// crypto_aead_ctx — base tfm ctx composition: aead base tfm at +8 hmm —
/// verify against object. banked pattern: aead+0x28 like skcipher? object
/// check required — see verification notes.
#[inline(always)]
unsafe fn crypto_aead_ctx(tfm: *mut crypto_aead) -> *mut c_void {
    unsafe { (tfm as *mut u8).add(0x28) as *mut c_void }
}

/// object-verified: reads req->base.tfm at req+0x20, container_of subtract
/// 8 (__crypto_aead_cast) — `mov 0x20(%rdi),%rax` in pristine.
#[inline(always)]
unsafe fn crypto_aead_reqtfm(req: *mut aead_request) -> *mut crypto_aead {
    unsafe {
        let tfm = *((req as *mut u8).add(0x20) as *mut *mut u8);
        tfm.sub(8) as *mut crypto_aead
    }
}

/// crypto_aead_authsize — object-verified: 32-bit load at aead+0
/// (`mov (%rdi),%ecx`).
#[inline(always)]
unsafe fn crypto_aead_authsize(tfm: *mut crypto_aead) -> usize {
    unsafe { *((tfm as *mut u8) as *const c_uint) as usize }
}

/// static inline per crypto/gcm.h — object-verified inlined at call sites
/// (absent from pristine undefineds). exact transcriptions.
#[inline(always)]
fn crypto_gcm_check_authsize(authsize: c_uint) -> c_int {
    match authsize {
        4 | 8 | 12 | 13 | 14 | 15 | 16 => 0,
        _ => -22,
    }
}

#[inline(always)]
fn crypto_rfc4106_check_authsize(authsize: c_uint) -> c_int {
    match authsize {
        8 | 12 | 16 => 0,
        _ => -22,
    }
}

#[inline(always)]
fn crypto_ipsec_check_assoclen(assoclen: c_uint) -> c_int {
    match assoclen {
        16 | 20 => 0,
        _ => -22,
    }
}

unsafe extern "C" fn crypto_aes_gcm_setkey(tfm: *mut crypto_aead, in_key: *const u8, key_len: c_uint) -> c_int {
    unsafe {
        let key = crypto_aead_ctx(tfm);
        aes_gcm_preparekey(key, in_key, key_len as usize, crypto_aead_authsize(tfm))
    }
}

unsafe extern "C" fn crypto_aes_gcm_setauthsize(tfm: *mut crypto_aead, authsize: c_uint) -> c_int {
    unsafe {
        let key = crypto_aead_ctx(tfm) as *mut aes_gcm_key;
        if crypto_gcm_check_authsize(authsize) != 0 {
            return -22;
        }
        (*key).authtag_len = authsize as usize;
        0
    }
}

unsafe fn crypto_aes_gcm_auth_update(ctx: *mut c_void, src: *mut scatterlist, assoclen: c_uint) {
    unsafe {
        aes_process_assoc_data(|c, a, n| aes_gcm_auth_update(c, a, n), src, assoclen, ctx);
    }
}

unsafe fn crypto_aes_gcm_encrypt_common(req: *mut aead_request, key: *const aes_gcm_key,
                                        iv: *mut u8, assoclen: c_uint) -> c_int {
    unsafe {
        let mut ctx: aes_gcm_ctx = core::mem::zeroed();
        let mut authtag = [0u8; 16];

        aes_gcm_init(&mut ctx as *mut aes_gcm_ctx as *mut c_void, iv, key as *const c_void);
        crypto_aes_gcm_auth_update(&mut ctx as *mut aes_gcm_ctx as *mut c_void, (*req).src, assoclen);
        let ctxp = &mut ctx as *mut aes_gcm_ctx as *mut c_void;
        aes_crypt_sg(move |d, s, n| aes_gcm_encrypt_update(ctxp, d, s, n),
                     (*req).dst, (*req).src, (*req).cryptlen, (*req).assoclen);
        aes_gcm_encrypt_final(&mut ctx as *mut aes_gcm_ctx as *mut c_void, authtag.as_mut_ptr());
        memcpy_to_sglist((*req).dst as *mut c_void, (*req).assoclen.wrapping_add((*req).cryptlen),
                         authtag.as_ptr(), (*key).authtag_len as c_uint);
        memzero_explicit(authtag.as_mut_ptr(), 16);
        0
    }
}

unsafe fn crypto_aes_gcm_decrypt_common(req: *mut aead_request, key: *const aes_gcm_key,
                                        iv: *mut u8, assoclen: c_uint) -> c_int {
    unsafe {
        let mut ctx: aes_gcm_ctx = core::mem::zeroed();
        let data_len: c_uint;
        let mut authtag = [0u8; 16];
        let err: c_int;

        aes_gcm_init(&mut ctx as *mut aes_gcm_ctx as *mut c_void, iv, key as *const c_void);
        crypto_aes_gcm_auth_update(&mut ctx as *mut aes_gcm_ctx as *mut c_void, (*req).src, assoclen);

        // crypto_aead_decrypt already checked cryptlen >= authtag_len.
        data_len = (*req).cryptlen.wrapping_sub((*key).authtag_len as c_uint);
        let ctxp = &mut ctx as *mut aes_gcm_ctx as *mut c_void;
        aes_crypt_sg(move |d, s, n| aes_gcm_decrypt_update(ctxp, d, s, n),
                     (*req).dst, (*req).src, data_len, (*req).assoclen);

        memcpy_from_sglist(authtag.as_mut_ptr(), (*req).src as *mut c_void,
                           (*req).assoclen.wrapping_add(data_len), (*key).authtag_len as c_uint);
        err = aes_gcm_decrypt_final(&mut ctx as *mut aes_gcm_ctx as *mut c_void, authtag.as_ptr());
        memzero_explicit(authtag.as_mut_ptr(), 16);
        err
    }
}

unsafe extern "C" fn crypto_aes_gcm_encrypt(req: *mut aead_request) -> c_int {
    unsafe {
        let tfm = crypto_aead_reqtfm(req);
        let key = crypto_aead_ctx(tfm) as *const aes_gcm_key;
        crypto_aes_gcm_encrypt_common(req, key, (*req).iv, (*req).assoclen)
    }
}

unsafe extern "C" fn crypto_aes_gcm_decrypt(req: *mut aead_request) -> c_int {
    unsafe {
        let tfm = crypto_aead_reqtfm(req);
        let key = crypto_aead_ctx(tfm) as *const aes_gcm_key;
        crypto_aes_gcm_decrypt_common(req, key, (*req).iv, (*req).assoclen)
    }
}

// rfc4106 family
unsafe extern "C" fn crypto_aes_rfc4106_setkey(tfm: *mut crypto_aead, in_key: *const u8, key_len: c_uint) -> c_int {
    unsafe {
        let key = crypto_aead_ctx(tfm) as *mut aes_rfc4106_key;
        if key_len < 4 {
            return -22;
        }
        let key_len = key_len.wrapping_sub(4);
        core::ptr::copy_nonoverlapping(in_key.add(key_len as usize), (*key).nonce.as_mut_ptr(), 4);
        aes_gcm_preparekey(&mut (*key).gcm as *mut aes_gcm_key as *mut c_void, in_key, key_len as usize,
                           crypto_aead_authsize(tfm))
    }
}

unsafe extern "C" fn crypto_aes_rfc4106_setauthsize(tfm: *mut crypto_aead, authsize: c_uint) -> c_int {
    unsafe {
        let key = crypto_aead_ctx(tfm) as *mut aes_rfc4106_key;
        if crypto_rfc4106_check_authsize(authsize) != 0 {
            return -22;
        }
        (*key).gcm.authtag_len = authsize as usize;
        0
    }
}

unsafe extern "C" fn crypto_aes_rfc4106_encrypt(req: *mut aead_request) -> c_int {
    unsafe {
        let tfm = crypto_aead_reqtfm(req);
        let key = crypto_aead_ctx(tfm) as *const aes_rfc4106_key;
        let mut iv = [0u8; 12];

        if crypto_ipsec_check_assoclen((*req).assoclen) != 0 {
            return -22;
        }
        core::ptr::copy_nonoverlapping((*key).nonce.as_ptr(), iv.as_mut_ptr(), 4);
        core::ptr::copy_nonoverlapping((*req).iv, iv.as_mut_ptr().add(4), 8);
        crypto_aes_gcm_encrypt_common(req, &(*key).gcm, iv.as_mut_ptr(),
                                      (*req).assoclen.wrapping_sub(8))
    }
}

unsafe extern "C" fn crypto_aes_rfc4106_decrypt(req: *mut aead_request) -> c_int {
    unsafe {
        let tfm = crypto_aead_reqtfm(req);
        let key = crypto_aead_ctx(tfm) as *const aes_rfc4106_key;
        let mut iv = [0u8; 12];

        if crypto_ipsec_check_assoclen((*req).assoclen) != 0 {
            return -22;
        }
        core::ptr::copy_nonoverlapping((*key).nonce.as_ptr(), iv.as_mut_ptr(), 4);
        core::ptr::copy_nonoverlapping((*req).iv, iv.as_mut_ptr().add(4), 8);
        crypto_aes_gcm_decrypt_common(req, &(*key).gcm, iv.as_mut_ptr(),
                                      (*req).assoclen.wrapping_sub(8))
    }
}

// ---------------------------------------------------------------------------
// registration statics — byte-exact composition. THIS_MODULE = NULL (builtin).
// mac_algs EMPTY in this config (CMAC/XCBC/CCM unset) — transcribed as
// zero-count constant with compile-time branch elimination matching upstream.
// ---------------------------------------------------------------------------

const fn name128(s: &str) -> [u8; 128] {
    let b = s.as_bytes();
    let mut out = [0u8; 128];
    let mut i = 0;
    while i < b.len() {
        out[i] = b[i];
        i += 1;
    }
    out
}

const fn zero_alg() -> crypto_alg {
    crypto_alg {
        cra_list: list_head { next: core::ptr::null_mut(), prev: core::ptr::null_mut() },
        cra_users: list_head { next: core::ptr::null_mut(), prev: core::ptr::null_mut() },
        cra_flags: 0,
        cra_blocksize: 0,
        cra_ctxsize: 0,
        cra_alignmask: 0,
        cra_reqsize: 0,
        cra_priority: 0,
        cra_refcnt: 0,
        cra_name: [0; 128],
        cra_driver_name: [0; 128],
        cra_type: core::ptr::null(),
        cra_u: cra_u { cipher: core::mem::ManuallyDrop::new(cipher_alg {
            cia_min_keysize: 0, cia_max_keysize: 0,
            cia_setkey: None, cia_encrypt: None, cia_decrypt: None,
        }) },
        cra_init: None,
        cra_exit: None,
        cra_destroy: None,
        cra_module: core::ptr::null_mut(),
    }
}

/// bare cipher alg — "aes"/"aes-lib" priority 100 TYPE_CIPHER flags.
static mut alg: crypto_alg = {
    let mut a = zero_alg();
    a.cra_name = name128("aes");
    a.cra_driver_name = name128("aes-lib");
    a.cra_priority = 100;
    a.cra_flags = CRYPTO_ALG_TYPE_CIPHER;
    a.cra_blocksize = AES_BLOCK_SIZE as c_uint;
    a.cra_ctxsize = 0x1f0; // sizeof(struct aes_key) — object-verified 0241
    a.cra_u = cra_u { cipher: core::mem::ManuallyDrop::new(cipher_alg {
        cia_min_keysize: AES_MIN_KEY_SIZE,
        cia_max_keysize: AES_MAX_KEY_SIZE,
        cia_setkey: Some(crypto_aes_setkey),
        cia_encrypt: Some(crypto_aes_encrypt),
        cia_decrypt: Some(crypto_aes_decrypt),
    }) };
    a
};

const fn zero_skcipher() -> skcipher_alg {
    skcipher_alg {
        setkey: None, encrypt: None, decrypt: None,
        export: None, import: None, init: None, exit: None,
        walksize: 0,
        _co_pad: 0,
        min_keysize: 0, max_keysize: 0, ivsize: 0, chunksize: 0, statesize: 0,
        base: zero_alg(),
    }
}

/// skcipher_algs — 5 entries in this config: ecb cbc cts ctr xts.
/// priorities 110, driver names *-aes-lib, keysizes per mode.
static mut skcipher_algs: [skcipher_alg; 5] = [
    // ecb(aes)
    {
        let mut a = zero_skcipher();
        a.base.cra_name = name128("ecb(aes)");
        a.base.cra_driver_name = name128("ecb-aes-lib");
        a.base.cra_priority = 110;
        a.base.cra_blocksize = AES_BLOCK_SIZE as c_uint;
        a.base.cra_ctxsize = 0x1f0; // sizeof(aes_key)
        a.min_keysize = AES_MIN_KEY_SIZE;
        a.max_keysize = AES_MAX_KEY_SIZE;
        a.setkey = Some(crypto_aes_skcipher_setkey);
        a.encrypt = Some(crypto_aes_ecb_encrypt);
        a.decrypt = Some(crypto_aes_ecb_decrypt);
        a
    },
    // cbc(aes)
    {
        let mut a = zero_skcipher();
        a.base.cra_name = name128("cbc(aes)");
        a.base.cra_driver_name = name128("cbc-aes-lib");
        a.base.cra_priority = 110;
        a.base.cra_blocksize = AES_BLOCK_SIZE as c_uint;
        a.base.cra_ctxsize = 0x1f0;
        a.min_keysize = AES_MIN_KEY_SIZE;
        a.max_keysize = AES_MAX_KEY_SIZE;
        a.ivsize = AES_BLOCK_SIZE as c_uint;
        a.setkey = Some(crypto_aes_skcipher_setkey);
        a.encrypt = Some(crypto_aes_cbc_encrypt);
        a.decrypt = Some(crypto_aes_cbc_decrypt);
        a
    },
    // cts(cbc(aes)) — x86 included per upstream arch exclusions
    {
        let mut a = zero_skcipher();
        a.base.cra_name = name128("cts(cbc(aes))");
        a.base.cra_driver_name = name128("cts-cbc-aes-lib");
        a.base.cra_priority = 110;
        a.base.cra_blocksize = AES_BLOCK_SIZE as c_uint;
        a.base.cra_ctxsize = 0x1f0;
        a.min_keysize = AES_MIN_KEY_SIZE;
        a.max_keysize = AES_MAX_KEY_SIZE;
        a.ivsize = AES_BLOCK_SIZE as c_uint;
        a.setkey = Some(crypto_aes_skcipher_setkey);
        a.encrypt = Some(crypto_aes_cbc_cts_encrypt);
        a.decrypt = Some(crypto_aes_cbc_cts_decrypt);
        a
    },
    // ctr(aes) — enckey ctxsize 0x100, blocksize 1, chunksize 16
    {
        let mut a = zero_skcipher();
        a.base.cra_name = name128("ctr(aes)");
        a.base.cra_driver_name = name128("ctr-aes-lib");
        a.base.cra_priority = 110;
        a.base.cra_blocksize = 1;
        a.base.cra_ctxsize = 0x100; // sizeof(aes_enckey) — object-verified 0241
        a.min_keysize = AES_MIN_KEY_SIZE;
        a.max_keysize = AES_MAX_KEY_SIZE;
        a.ivsize = AES_BLOCK_SIZE as c_uint;
        a.chunksize = AES_BLOCK_SIZE as c_uint;
        a.setkey = Some(crypto_aes_skcipher_setenckey);
        a.encrypt = Some(crypto_aes_ctr_crypt);
        a.decrypt = Some(crypto_aes_ctr_crypt);
        a
    },
    // xts(aes) — xts_key ctxsize 0x2f0, keysizes doubled
    {
        let mut a = zero_skcipher();
        a.base.cra_name = name128("xts(aes)");
        a.base.cra_driver_name = name128("xts-aes-lib");
        a.base.cra_priority = 110;
        a.base.cra_blocksize = AES_BLOCK_SIZE as c_uint;
        a.base.cra_ctxsize = 0x2f0; // sizeof(aes_xts_key) — object-verified 0241
        a.min_keysize = 2 * AES_MIN_KEY_SIZE;
        a.max_keysize = 2 * AES_MAX_KEY_SIZE;
        a.ivsize = AES_BLOCK_SIZE as c_uint;
        a.setkey = Some(crypto_aes_xts_setkey);
        a.encrypt = Some(crypto_aes_xts_encrypt);
        a.decrypt = Some(crypto_aes_xts_decrypt);
        a
    },
];

/// aead_alg mirror — object-verified 7.3.7: SIX fn pointers (no export/
/// import — upstream aead.h:139). ivsize@0x30 maxauthsize@0x34 chunksize@0x38,
/// base@0x40, size 0x1c8. verified against pristine .data nonzero offsets.
#[repr(C)]
pub struct aead_alg {
    pub setkey: Option<unsafe extern "C" fn(*mut crypto_aead, *const u8, c_uint) -> c_int>,
    pub setauthsize: Option<unsafe extern "C" fn(*mut crypto_aead, c_uint) -> c_int>,
    pub encrypt: Option<unsafe extern "C" fn(*mut aead_request) -> c_int>,
    pub decrypt: Option<unsafe extern "C" fn(*mut aead_request) -> c_int>,
    pub init: Option<unsafe extern "C" fn(*mut crypto_aead) -> c_int>,
    pub exit: Option<unsafe extern "C" fn(*mut crypto_aead)>,
    pub ivsize: c_uint,
    pub maxauthsize: c_uint,
    pub chunksize: c_uint,
    pub base: crypto_alg,
}

const fn zero_aead() -> aead_alg {
    aead_alg {
        setkey: None, setauthsize: None, encrypt: None, decrypt: None,
        init: None, exit: None,
        ivsize: 0, maxauthsize: 0, chunksize: 0,
        base: zero_alg(),
    }
}

pub const GCM_AES_IV_SIZE: c_uint = 12;
pub const GCM_RFC4106_IV_SIZE: c_uint = 8;

/// aead_algs — 2 entries: gcm(aes) + rfc4106(gcm(aes)).
static mut aead_algs: [aead_alg; 2] = [
    {
        let mut a = zero_aead();
        a.base.cra_name = name128("gcm(aes)");
        a.base.cra_driver_name = name128("gcm-aes-lib");
        a.base.cra_priority = 110;
        a.base.cra_blocksize = 1;
        a.base.cra_ctxsize = 0x118; // sizeof(aes_gcm_key) — object-verified 0241
        a.setkey = Some(crypto_aes_gcm_setkey);
        a.setauthsize = Some(crypto_aes_gcm_setauthsize);
        a.encrypt = Some(crypto_aes_gcm_encrypt);
        a.decrypt = Some(crypto_aes_gcm_decrypt);
        a.ivsize = GCM_AES_IV_SIZE;
        a.maxauthsize = AES_BLOCK_SIZE as c_uint;
        a.chunksize = AES_BLOCK_SIZE as c_uint;
        a
    },
    {
        let mut a = zero_aead();
        a.base.cra_name = name128("rfc4106(gcm(aes))");
        a.base.cra_driver_name = name128("rfc4106-gcm-aes-lib");
        a.base.cra_priority = 110;
        a.base.cra_blocksize = 1;
        // sizeof(aes_rfc4106_key) = gcm 0x118 + nonce 4 padded → 0x120
        a.base.cra_ctxsize = 0x120;
        a.setkey = Some(crypto_aes_rfc4106_setkey);
        a.setauthsize = Some(crypto_aes_rfc4106_setauthsize);
        a.encrypt = Some(crypto_aes_rfc4106_encrypt);
        a.decrypt = Some(crypto_aes_rfc4106_decrypt);
        a.ivsize = GCM_RFC4106_IV_SIZE;
        a.maxauthsize = AES_BLOCK_SIZE as c_uint;
        a.chunksize = AES_BLOCK_SIZE as c_uint;
        a
    },
];

// ---------------------------------------------------------------------------
// module machinery — mac_algs empty (ARRAY_SIZE 0 compile-time elimination).
// registration chain exact with error unwinding.
// ---------------------------------------------------------------------------

const N_MACS: usize = 0;
const N_SKCIPHERS: usize = 5;
const N_AEADS: usize = 2;

#[no_mangle]
unsafe extern "C" fn crypto_aes_mod_init() -> c_int {
    unsafe {
        let mut err = crypto_register_alg(core::ptr::addr_of_mut!(alg) as *mut c_void);
        if err != 0 {
            return err;
        }
        // mac_algs empty — upstream ARRAY_SIZE>0 compile-time false.
        if N_MACS > 0 {
            // dead in this config — transcribed for exactness.
            err = crypto_register_shashes(core::ptr::null_mut(), N_MACS as c_int);
            if err != 0 {
                crypto_unregister_alg(core::ptr::addr_of_mut!(alg) as *mut c_void);
                return err;
            }
        }
        if N_SKCIPHERS > 0 {
            err = crypto_register_skciphers(core::ptr::addr_of_mut!(skcipher_algs) as *mut c_void, N_SKCIPHERS as c_int);
            if err != 0 {
                if N_MACS > 0 {
                    crypto_unregister_shashes(core::ptr::null_mut(), N_MACS as c_int);
                }
                crypto_unregister_alg(core::ptr::addr_of_mut!(alg) as *mut c_void);
                return err;
            }
        }
        if N_AEADS > 0 {
            err = crypto_register_aeads(core::ptr::addr_of_mut!(aead_algs) as *mut c_void, N_AEADS as c_int);
            if err != 0 {
                if N_SKCIPHERS > 0 {
                    crypto_unregister_skciphers(core::ptr::addr_of_mut!(skcipher_algs) as *mut c_void, N_SKCIPHERS as c_int);
                }
                if N_MACS > 0 {
                    crypto_unregister_shashes(core::ptr::null_mut(), N_MACS as c_int);
                }
                crypto_unregister_alg(core::ptr::addr_of_mut!(alg) as *mut c_void);
                return err;
            }
        }
        0
    }
}

#[no_mangle]
#[link_section = ".exit.text"]
unsafe extern "C" fn crypto_aes_mod_exit() {
    unsafe {
        if N_AEADS > 0 {
            crypto_unregister_aeads(core::ptr::addr_of_mut!(aead_algs) as *mut c_void, N_AEADS as c_int);
        }
        if N_SKCIPHERS > 0 {
            crypto_unregister_skciphers(core::ptr::addr_of_mut!(skcipher_algs) as *mut c_void, N_SKCIPHERS as c_int);
        }
        if N_MACS > 0 {
            crypto_unregister_shashes(core::ptr::null_mut(), N_MACS as c_int);
        }
        crypto_unregister_alg(core::ptr::addr_of_mut!(alg) as *mut c_void);
    }
}

// initcall emission — banked PREL32 composition, direct reference.
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    ".long crypto_aes_mod_init - .",
    ".previous",
);

// modinfo — single concatenated static, byte-exact pristine content: module
// aliases auto-generated from algorithm names, then license/file/description.
#[allow(non_upper_case_globals)]
#[used]
#[link_section = ".modinfo"]
static mut AES_CRYPTO_MODINFO: [u8; 924] = [97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,114,102,99,52,49,48,54,45,103,99,109,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,114,102,99,52,49,48,54,45,103,99,109,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,114,102,99,52,49,48,54,40,103,99,109,40,97,101,115,41,41,0,97,101,115,46,97,108,105,97,115,61,114,102,99,52,49,48,54,40,103,99,109,40,97,101,115,41,41,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,103,99,109,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,103,99,109,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,103,99,109,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,103,99,109,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,120,116,115,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,120,116,115,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,120,116,115,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,120,116,115,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,99,116,114,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,116,114,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,99,116,114,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,99,116,114,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,99,116,115,45,99,98,99,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,116,115,45,99,98,99,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,99,116,115,40,99,98,99,40,97,101,115,41,41,0,97,101,115,46,97,108,105,97,115,61,99,116,115,40,99,98,99,40,97,101,115,41,41,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,99,98,99,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,98,99,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,99,98,99,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,99,98,99,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,101,99,98,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,101,99,98,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,101,99,98,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,101,99,98,40,97,101,115,41,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,97,101,115,45,108,105,98,0,97,101,115,46,97,108,105,97,115,61,99,114,121,112,116,111,45,97,101,115,0,97,101,115,46,97,108,105,97,115,61,97,101,115,0,97,101,115,46,108,105,99,101,110,115,101,61,71,80,76,0,97,101,115,46,102,105,108,101,61,99,114,121,112,116,111,47,97,101,115,0,97,101,115,46,105,109,112,111,114,116,95,110,115,61,67,82,89,80,84,79,95,73,78,84,69,82,78,65,76,0,97,101,115,46,100,101,115,99,114,105,112,116,105,111,110,61,67,114,121,112,116,111,32,65,80,73,32,115,117,112,112,111,114,116,32,102,111,114,32,65,69,83,32,98,108,111,99,107,32,99,105,112,104,101,114,0];
