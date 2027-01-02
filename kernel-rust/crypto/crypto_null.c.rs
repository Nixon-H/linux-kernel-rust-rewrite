// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of crypto/crypto_null.c.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_uint};

use kernel::bindings;

const NULL_KEY_SIZE: c_uint = 0;
const NULL_BLOCK_SIZE: c_uint = 1;
const NULL_DIGEST_SIZE: c_uint = 0;
const NULL_IV_SIZE: c_uint = 0;

const fn copy_cstr<const N: usize>(dst: &mut [u8; N], s: &[u8]) {
    let mut i = 0;
    while i < s.len() && i < N {
        dst[i] = s[i];
        i += 1;
    }
}

#[no_mangle]
unsafe extern "C" fn null_init(_desc: *mut bindings::shash_desc) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn null_update(
    _desc: *mut bindings::shash_desc,
    _data: *const u8,
    _len: c_uint,
) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn null_final(_desc: *mut bindings::shash_desc, _out: *mut u8) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn null_digest(
    _desc: *mut bindings::shash_desc,
    _data: *const u8,
    _len: c_uint,
    _out: *mut u8,
) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn null_hash_setkey(
    _tfm: *mut bindings::crypto_shash,
    _key: *const u8,
    _keylen: c_uint,
) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn null_skcipher_setkey(
    _tfm: *mut bindings::crypto_skcipher,
    _key: *const u8,
    _keylen: c_uint,
) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn null_skcipher_crypt(req: *mut bindings::skcipher_request) -> c_int {
    if (*req).src != (*req).dst {
        bindings::memcpy_sglist((*req).dst, (*req).src, (*req).cryptlen);
    }
    0
}

const fn make_digest_null() -> bindings::shash_alg {
    let mut alg: bindings::shash_alg = unsafe { core::mem::zeroed() };
    let common = unsafe { &mut alg.__bindgen_anon_1.__bindgen_anon_1 };
    common.digestsize = NULL_DIGEST_SIZE;
    copy_cstr(&mut common.base.cra_name, b"digest_null\0");
    copy_cstr(&mut common.base.cra_driver_name, b"digest_null-generic\0");
    common.base.cra_blocksize = NULL_BLOCK_SIZE;
    alg.setkey = Some(null_hash_setkey);
    alg.init = Some(null_init);
    alg.update = Some(null_update);
    alg.finup = Some(null_digest);
    alg.digest = Some(null_digest);
    alg.final_ = Some(null_final);
    alg
}

#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut digest_null: bindings::shash_alg = make_digest_null();

const fn make_skcipher_null() -> bindings::skcipher_alg {
    let mut alg: bindings::skcipher_alg = unsafe { core::mem::zeroed() };
    let co = unsafe { &mut alg.__bindgen_anon_1.co };
    copy_cstr(&mut co.base.cra_name, b"ecb(cipher_null)\0");
    copy_cstr(&mut co.base.cra_driver_name, b"ecb-cipher_null\0");
    co.base.cra_priority = 100;
    co.base.cra_blocksize = NULL_BLOCK_SIZE;
    co.base.cra_ctxsize = 0;
    co.min_keysize = NULL_KEY_SIZE;
    co.max_keysize = NULL_KEY_SIZE;
    co.ivsize = NULL_IV_SIZE;
    alg.setkey = Some(null_skcipher_setkey);
    alg.encrypt = Some(null_skcipher_crypt);
    alg.decrypt = Some(null_skcipher_crypt);
    alg
}

#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut skcipher_null: bindings::skcipher_alg = make_skcipher_null();

#[no_mangle]
#[link_section = ".init.text"]
unsafe extern "C" fn crypto_null_mod_init() -> c_int {
    let mut ret = bindings::crypto_register_shash(core::ptr::addr_of_mut!(digest_null));
    if ret < 0 {
        return ret;
    }

    ret = bindings::crypto_register_skcipher(core::ptr::addr_of_mut!(skcipher_null));
    if ret < 0 {
        bindings::crypto_unregister_shash(core::ptr::addr_of_mut!(digest_null));
        return ret;
    }

    0
}

#[no_mangle]
#[link_section = ".exit.text"]
unsafe extern "C" fn crypto_null_mod_fini() {
    bindings::crypto_unregister_shash(core::ptr::addr_of_mut!(digest_null));
    bindings::crypto_unregister_skcipher(core::ptr::addr_of_mut!(skcipher_null));
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    "__initcall__kmod_crypto_null__390_120_crypto_null_mod_init6:",
    ".long crypto_null_mod_init - .",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_crypto_null_mod_init_391,@object",
    "__UNIQUE_ID_addressable_crypto_null_mod_init_391:",
    ".size __UNIQUE_ID_addressable_crypto_null_mod_init_391,0x8",
    ".quad crypto_null_mod_init",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".type __UNIQUE_ID_modinfo_386,@object",
    "__UNIQUE_ID_modinfo_386:",
    ".size __UNIQUE_ID_modinfo_386,0x1e",
    ".asciz \"crypto_null.alias=digest_null\"",
    ".type __UNIQUE_ID_modinfo_387,@object",
    "__UNIQUE_ID_modinfo_387:",
    ".size __UNIQUE_ID_modinfo_387,0x25",
    ".asciz \"crypto_null.alias=crypto-digest_null\"",
    ".type __UNIQUE_ID_modinfo_388,@object",
    "__UNIQUE_ID_modinfo_388:",
    ".size __UNIQUE_ID_modinfo_388,0x23",
    ".asciz \"crypto_null.alias=ecb(cipher_null)\"",
    ".type __UNIQUE_ID_modinfo_389,@object",
    "__UNIQUE_ID_modinfo_389:",
    ".size __UNIQUE_ID_modinfo_389,0x2a",
    ".asciz \"crypto_null.alias=crypto-ecb(cipher_null)\"",
    ".type __UNIQUE_ID_modinfo_392,@object",
    "__UNIQUE_ID_modinfo_392:",
    ".size __UNIQUE_ID_modinfo_392,0x24",
    ".asciz \"crypto_null.file=crypto/crypto_null\"",
    ".type __UNIQUE_ID_modinfo_393,@object",
    "__UNIQUE_ID_modinfo_393:",
    ".size __UNIQUE_ID_modinfo_393,0x18",
    ".asciz \"crypto_null.license=GPL\"",
    ".type __UNIQUE_ID_modinfo_394,@object",
    "__UNIQUE_ID_modinfo_394:",
    ".size __UNIQUE_ID_modinfo_394,0x36",
    ".asciz \"crypto_null.description=Null Cryptographic Algorithms\"",
    ".popsection",
);
