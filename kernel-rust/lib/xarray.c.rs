// SPDX-License-Identifier: GPL-2.0+
#![allow(unreachable_pub)]
//! XArray implementation in Rust — crate root and integration candidate for
//! the pure-Rust migration of Linux 7.3.7 lib/xarray.c.
//!
//! Composition: this file is the kbuild crate root (compiled as
//! xarray_rust.o). The implementation is split into component modules:
//!   xarray_encoding.rs — entry/control-word bit encoding (pure)
//!   xarray_xas.rs      — xa_state machine, node lifecycle, advanced xas API
//!   xarray_api.rs      — public xa_* API surface
//!
//! Integration notes (see REPORT.md for the full list):
//!  - rust/helpers/xarray.c (draft: rust_helpers_xarray.c) must be wired into
//!    rust/helpers/helpers.c; linux/xarray.h must join bindings_helper.h.
//!  - lib/Makefile obj-y xarray.o → xarray_rust.o; lib/xarray.c removed only
//!    after the replacement builds.
//!
//! DRAFT — not build-validated; no runtime claims.

mod xarray_encoding;
mod xarray_api;
mod xarray_xas;

use kernel::prelude::*;

struct XarrayModule;

impl kernel::Module for XarrayModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        // xarray has no initcall upstream (node slab cache and cpuhp state
        // are owned by lib/radix-tree.c radix_tree_init); the module shell
        // exists only for KUnit registration and metadata.
        Ok(Self)
    }
}

module! {
    type: XarrayModule,
    name: "xarray",
    authors: ["Matthew Wilcox", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "XArray implementation in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(xarray_rust)]
mod tests {
    use kernel::bindings;
    use crate::xarray_encoding::*;
    use crate::xarray_api::*;
    use crate::xarray_xas::xas_store;

    // Thin smoke layer only — lib/test_xarray.c is the semantic oracle.

    #[test]
    fn value_encoding_roundtrips_exactly() {
        for v in [0usize, 1, 42, u32::MAX as usize, (1usize << 62)] {
            let entry = xa_mk_value(v);
            assert!(xa_is_value(entry));
            assert!(!xa_is_internal(entry));
            assert_eq!(xa_to_value(entry), v);
        }
    }

    #[test]
    fn internal_entry_classes_are_disjoint() {
        assert!(xa_is_internal(XA_ZERO_ENTRY));
        assert!(xa_is_zero(XA_ZERO_ENTRY));
        assert!(xa_is_retry(XA_RETRY_ENTRY));
        assert!(xa_is_advanced(XA_RETRY_ENTRY));
        // sibling encodings occupy 0..62
        assert!(xa_is_sibling_bits(xa_mk_sibling(0)));
        assert!(xa_is_sibling_bits(xa_mk_sibling(62)));
        assert!(!xa_is_sibling_bits(xa_mk_sibling(63)));
        assert!(!xa_is_sibling_bits(XA_RETRY_ENTRY));
        // error encoding: negative errno round-trips through sign extension
        let e = xa_error(-12) as usize;
        assert_eq!(xa_err(e), -12);
        assert!(xa_is_err(e));
    }

    #[test]
    fn control_words_match_upstream_values() {
        assert_eq!(XAS_BOUNDS, 1);
        assert_eq!(XAS_RESTART, 3);
        assert_eq!(xa_error(-12) & 3, 2);
        assert!(xas_top_node(XAS_RESTART));
        assert!(xas_top_node(XAS_BOUNDS));
        assert!(!xas_top_node(16));
        assert!(xas_frozen_node(XAS_RESTART));
        assert!(!xas_frozen_node(XAS_BOUNDS));
    }

    #[test]
    fn empty_xarray_loads_null_and_store_erase_roundtrip() {
        unsafe {
            // struct xarray layout comes from bindgen; allocate zeroed and
            // initialise the lock/flags exactly as xa_init_flags would.
            let size = core::mem::size_of::<bindings::xarray>();
            let xa = bindings::kmalloc_track_caller(size, bindings::GFP_KERNEL)
                as *mut bindings::xarray;
            assert!(!xa.is_null());
            core::ptr::write_bytes(xa as *mut u8, 0, size);
            bindings::xa_init_flags(xa, bindings::GFP_KERNEL);

            // empty load
            assert!(xa_load(xa, 0).is_null());
            assert!(xa_load(xa, 1000).is_null());

            // store + load roundtrip on a real pointer value
            let mut payload = 0x1234u64;
            let p = core::ptr::addr_of_mut!(payload) as *mut core::ffi::c_void;
            let old = xa_store(xa, 5, p, bindings::GFP_KERNEL);
            assert!(xa_err(old as usize) == 0);
            assert_eq!(xa_load(xa, 5), p);
            // different index stays empty
            assert!(xa_load(xa, 6).is_null());

            // erase returns the old entry
            let erased = xa_erase(xa, 5);
            assert_eq!(erased, p);
            assert!(xa_load(xa, 5).is_null());

            xa_destroy(xa);
            bindings::kfree(xa as *const core::ffi::c_void);
        }
    }

    #[test]
    fn multi_index_store_spans_sibling_slots() {
        // Only meaningful with CONFIG_XARRAY_MULTI; compiled unconditionally
        // but skips gracefully otherwise.
        if !cfg!(CONFIG_XARRAY_MULTI) {
            return;
        }
        unsafe {
            let size = core::mem::size_of::<bindings::xarray>();
            let xa = bindings::kmalloc_track_caller(size, bindings::GFP_KERNEL)
                as *mut bindings::xarray;
            assert!(!xa.is_null());
            core::ptr::write_bytes(xa as *mut u8, 0, size);
            bindings::xa_init_flags(xa, bindings::GFP_KERNEL);

            let mut payload = 0xbeefu64;
            let p = core::ptr::addr_of_mut!(payload) as *mut core::ffi::c_void;
            // store order-2 entry covering indices 8..12 via xas API
            let mut xas = xa_state_new(xa, 8);
            let xas = core::ptr::addr_of_mut!(xas);
            (*xas).xa_shift = 0;
            (*xas).xa_sibs = 3;
            let r = xas_store(xas, p);
            assert!(xa_err(r as usize) == 0);
            assert_eq!(xa_load(xa, 8), p);
            assert_eq!(xa_load(xa, 11), p);
            assert!(xa_load(xa, 12).is_null());

            xa_destroy(xa);
            bindings::kfree(xa as *const core::ffi::c_void);
        }
    }
}
