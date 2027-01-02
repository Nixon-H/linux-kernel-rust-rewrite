// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/simd.c.

#![allow(missing_docs)]

#[no_mangle]
#[link_section = ".data..percpu"]
static mut crypto_simd_disabled_for_test: bool = false;

kernel::export_c_symbol_gpl!(crypto_simd_disabled_for_test);
