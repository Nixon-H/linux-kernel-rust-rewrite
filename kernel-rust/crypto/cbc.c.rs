// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of crypto/cbc.c.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_uint};

use kernel::bindings;

const CRYPTO_LSKCIPHER_FLAG_FINAL: u32 = 0x00000002;
const MAX_CIPHER_BLOCKSIZE: usize = 16;

#[inline(always)]
fn is_power_of_2(n: c_uint) -> bool {
    n != 0 && (n & n.wrapping_sub(1)) == 0
}

#[inline(always)]
fn is_err<T>(p: *mut T) -> bool {
    (p as usize) >= usize::MAX - 4094
}

#[inline(always)]
fn ptr_err<T>(p: *mut T) -> c_int {
    p as isize as c_int
}

#[inline(always)]
unsafe fn crypto_lskcipher_blocksize(tfm: *mut bindings::crypto_lskcipher) -> c_uint {
    (*(*tfm).base.__crt_alg).cra_blocksize
}

#[inline(always)]
unsafe fn crypto_lskcipher_ctx(tfm: *mut bindings::crypto_lskcipher) -> *mut c_void {
    core::ptr::addr_of_mut!((*tfm).base.__crt_ctx) as *mut c_void
}

use core::ffi::c_void;

#[inline(always)]
unsafe fn crypto_lskcipher_encrypt(
    tfm: *mut bindings::crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
) -> c_int {
    bindings::crypto_lskcipher_encrypt(tfm, src, dst, len, core::ptr::null_mut())
}

#[inline(always)]
unsafe fn crypto_lskcipher_decrypt(
    tfm: *mut bindings::crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
) -> c_int {
    bindings::crypto_lskcipher_decrypt(tfm, src, dst, len, core::ptr::null_mut())
}

#[inline(always)]
unsafe fn crypto_xor(dst: *mut u8, src: *const u8, size: c_uint) {
    bindings::__crypto_xor(dst, dst, src, size);
}

#[inline(always)]
unsafe fn crypto_memcpy(dst: *mut u8, src: *const u8, size: c_uint) {
    bindings::memcpy(dst as *mut c_void, src as *const c_void, size as usize);
}

unsafe extern "C" fn crypto_cbc_encrypt_segment(
    tfm: *mut bindings::crypto_lskcipher,
    mut src: *const u8,
    mut dst: *mut u8,
    mut nbytes: c_uint,
    iv: *mut u8,
) -> c_int {
    let bsize = crypto_lskcipher_blocksize(tfm);

    while nbytes >= bsize {
        crypto_xor(iv, src, bsize);
        crypto_lskcipher_encrypt(tfm, iv, dst, bsize);
        crypto_memcpy(iv, dst, bsize);
        src = src.add(bsize as usize);
        dst = dst.add(bsize as usize);
        nbytes = nbytes.wrapping_sub(bsize);
    }

    nbytes as c_int
}

unsafe extern "C" fn crypto_cbc_encrypt_inplace(
    tfm: *mut bindings::crypto_lskcipher,
    mut src: *mut u8,
    mut nbytes: c_uint,
    oiv: *mut u8,
) -> c_int {
    let bsize = crypto_lskcipher_blocksize(tfm);
    let mut iv = oiv;

    if nbytes < bsize {
        return nbytes as c_int;
    }

    loop {
        crypto_xor(src, iv, bsize);
        crypto_lskcipher_encrypt(tfm, src, src, bsize);
        iv = src;
        src = src.add(bsize as usize);
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
    }

    crypto_memcpy(oiv, iv, bsize);
    nbytes as c_int
}

#[no_mangle]
unsafe extern "C" fn crypto_cbc_encrypt(
    tfm: *mut bindings::crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
    flags: u32,
) -> c_int {
    let ctx = crypto_lskcipher_ctx(tfm) as *mut *mut bindings::crypto_lskcipher;
    let final_ = (flags & CRYPTO_LSKCIPHER_FLAG_FINAL) != 0;
    let cipher = *ctx;
    let rem = if src == dst as *const u8 {
        crypto_cbc_encrypt_inplace(cipher, dst, len, iv)
    } else {
        crypto_cbc_encrypt_segment(cipher, src, dst, len, iv)
    };

    if rem != 0 && final_ {
        -(bindings::EINVAL as c_int)
    } else {
        rem
    }
}

unsafe extern "C" fn crypto_cbc_decrypt_segment(
    tfm: *mut bindings::crypto_lskcipher,
    mut src: *const u8,
    mut dst: *mut u8,
    mut nbytes: c_uint,
    oiv: *mut u8,
) -> c_int {
    let bsize = crypto_lskcipher_blocksize(tfm);
    let mut iv = oiv as *const u8;

    if nbytes < bsize {
        return nbytes as c_int;
    }

    loop {
        crypto_lskcipher_decrypt(tfm, src, dst, bsize);
        crypto_xor(dst, iv, bsize);
        iv = src;
        src = src.add(bsize as usize);
        dst = dst.add(bsize as usize);
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
    }

    crypto_memcpy(oiv, iv, bsize);
    nbytes as c_int
}

unsafe extern "C" fn crypto_cbc_decrypt_inplace(
    tfm: *mut bindings::crypto_lskcipher,
    mut src: *mut u8,
    mut nbytes: c_uint,
    iv: *mut u8,
) -> c_int {
    let bsize = crypto_lskcipher_blocksize(tfm);
    let mut last_iv = [0u8; MAX_CIPHER_BLOCKSIZE];

    if nbytes < bsize {
        return nbytes as c_int;
    }

    let offset = nbytes
        .wrapping_sub(nbytes & bsize.wrapping_sub(1))
        .wrapping_sub(bsize);
    src = src.add(offset as usize);
    crypto_memcpy(last_iv.as_mut_ptr(), src, bsize);

    loop {
        crypto_lskcipher_decrypt(tfm, src, src, bsize);
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
        crypto_xor(src, src.sub(bsize as usize), bsize);
        src = src.sub(bsize as usize);
    }

    crypto_xor(src, iv, bsize);
    crypto_memcpy(iv, last_iv.as_ptr(), bsize);
    nbytes as c_int
}

#[no_mangle]
unsafe extern "C" fn crypto_cbc_decrypt(
    tfm: *mut bindings::crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
    flags: u32,
) -> c_int {
    let ctx = crypto_lskcipher_ctx(tfm) as *mut *mut bindings::crypto_lskcipher;
    let final_ = (flags & CRYPTO_LSKCIPHER_FLAG_FINAL) != 0;
    let cipher = *ctx;
    let rem = if src == dst as *const u8 {
        crypto_cbc_decrypt_inplace(cipher, dst, len, iv)
    } else {
        crypto_cbc_decrypt_segment(cipher, src, dst, len, iv)
    };

    if rem != 0 && final_ {
        -(bindings::EINVAL as c_int)
    } else {
        rem
    }
}

#[no_mangle]
unsafe extern "C" fn crypto_cbc_create(
    tmpl: *mut bindings::crypto_template,
    tb: *mut *mut bindings::rtattr,
) -> c_int {
    let inst = bindings::lskcipher_alloc_instance_simple(tmpl, tb);
    if is_err(inst) {
        return ptr_err(inst);
    }

    let alg = (*inst).__bindgen_anon_1.alg.as_mut();
    let mut err = -(bindings::EINVAL as c_int);

    if !is_power_of_2(alg.co.base.cra_blocksize) {
        (*inst).free.unwrap_unchecked()(inst);
        return err;
    }

    if alg.co.statesize != 0 {
        (*inst).free.unwrap_unchecked()(inst);
        return err;
    }

    alg.encrypt = Some(crypto_cbc_encrypt);
    alg.decrypt = Some(crypto_cbc_decrypt);

    err = bindings::lskcipher_register_instance(tmpl, inst);
    if err != 0 {
        (*inst).free.unwrap_unchecked()(inst);
    }
    err
}

const fn make_crypto_cbc_tmpl() -> bindings::crypto_template {
    let mut tmpl: bindings::crypto_template = unsafe { core::mem::zeroed() };
    tmpl.create = Some(crypto_cbc_create);
    let name = b"cbc\0";
    let mut i = 0;
    while i < name.len() {
        tmpl.name[i] = name[i];
        i += 1;
    }
    tmpl
}

#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut crypto_cbc_tmpl: bindings::crypto_template = make_crypto_cbc_tmpl();

#[no_mangle]
#[link_section = ".init.text"]
unsafe extern "C" fn crypto_cbc_module_init() -> c_int {
    bindings::crypto_register_template(core::ptr::addr_of_mut!(crypto_cbc_tmpl))
}

#[no_mangle]
#[link_section = ".exit.text"]
unsafe extern "C" fn crypto_cbc_module_exit() {
    bindings::crypto_unregister_template(core::ptr::addr_of_mut!(crypto_cbc_tmpl));
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    "__initcall__kmod_cbc__219_182_crypto_cbc_module_init6:",
    ".long crypto_cbc_module_init - .",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_crypto_cbc_module_init_220,@object",
    "__UNIQUE_ID_addressable_crypto_cbc_module_init_220:",
    ".size __UNIQUE_ID_addressable_crypto_cbc_module_init_220,0x8",
    ".quad crypto_cbc_module_init",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".type __UNIQUE_ID_modinfo_221,@object",
    "__UNIQUE_ID_modinfo_221:",
    ".size __UNIQUE_ID_modinfo_221,0x14",
    ".asciz \"cbc.file=crypto/cbc\"",
    ".type __UNIQUE_ID_modinfo_222,@object",
    "__UNIQUE_ID_modinfo_222:",
    ".size __UNIQUE_ID_modinfo_222,0x10",
    ".asciz \"cbc.license=GPL\"",
    ".type __UNIQUE_ID_modinfo_223,@object",
    "__UNIQUE_ID_modinfo_223:",
    ".size __UNIQUE_ID_modinfo_223,0x33",
    ".asciz \"cbc.description=CBC block cipher mode of operation\"",
    ".type __UNIQUE_ID_modinfo_224,@object",
    "__UNIQUE_ID_modinfo_224:",
    ".size __UNIQUE_ID_modinfo_224,0xe",
    ".asciz \"cbc.alias=cbc\"",
    ".type __UNIQUE_ID_modinfo_225,@object",
    "__UNIQUE_ID_modinfo_225:",
    ".size __UNIQUE_ID_modinfo_225,0x15",
    ".asciz \"cbc.alias=crypto-cbc\"",
    ".popsection",
);
