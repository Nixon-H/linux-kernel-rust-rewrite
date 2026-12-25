// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/static_stub.c — KUnit static function stubbing — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y. Object-verified layout: kunit lock=0x7c,
//! resources=0x88, kunit_resource { data=0x0, free=0x10, refcount=0x18,
//! node=0x20, should_kfree=0x30, size=0x38 }, stub ctx size=0x10. Assertion
//! lines are 64, 73, 94, and 115; kmalloc cache indices are 4 and 6. The
//! pristine object has no .modinfo and no .data/.bss payload.

use core::sync::atomic::{AtomicI32, Ordering};

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

const STUB_CTX_KMALLOC_INDEX: usize = 4;
const KUNIT_RESOURCE_KMALLOC_INDEX: usize = 6;
const KUNIT_RESOURCE_SIZE: usize = core::mem::size_of::<bindings::kunit_resource>();
const STUB_CTX_SIZE: usize = core::mem::size_of::<KunitStaticStubCtx>();
const RESOURCE_NODE_OFFSET: usize = core::mem::offset_of!(bindings::kunit_resource, node);
const IS_ERR_OR_NULL_CUTOFF: usize = 0xfffffffffffff000;

/// Context for a static stub, stored in the resource data pointer.
#[repr(C)]
struct KunitStaticStubCtx {
    real_fn_addr: *mut c_void,
    replacement_addr: *mut c_void,
}

// String symbols are emitted as local labels in .rodata.str1.1 by the ordered
// global_asm block at the end of this file. Taking their addresses yields the
// same section-relative relocations as C string literals. The assertion operand
// literals are referenced only from that assembly because the assertion text
// objects are emitted there too.
#[allow(dead_code)]
unsafe extern "C" {
    static STATIC_STUB_FILE_STR: u8;
    static STATIC_STUB_DEACTIVATE_NULL_MSG: u8;
    static STATIC_STUB_NONEXISTENT_MSG: u8;
    static STATIC_STUB_ACTIVATE_NULL_MSG: u8;
    static STATIC_STUB_CTX_TEXT: u8;
    static STATIC_STUB_NE_OP: u8;
    static STATIC_STUB_REAL_FN_TEXT: u8;
    static STATIC_STUB_NULL_TEXT: u8;
    static STATIC_STUB_RES_TEXT: u8;
}

unsafe extern "C" {
    static STATIC_STUB_CTX_LOC: bindings::kunit_loc;
    static STATIC_STUB_ACTIVATE_LOC: bindings::kunit_loc;
    static STATIC_STUB_ACTIVATE_TEXT: bindings::kunit_binary_assert_text;
    static STATIC_STUB_RESOURCE_LOC: bindings::kunit_loc;
    static STATIC_STUB_RESOURCE_TEXT: bindings::kunit_binary_assert_text;
    static STATIC_STUB_DEACTIVATE_LOC: bindings::kunit_loc;
    static STATIC_STUB_DEACTIVATE_TEXT: bindings::kunit_binary_assert_text;
}

// Map the pristine string offsets to their exact local literal symbols.
macro_rules! stroff {
    (0) => { core::ptr::addr_of!(STATIC_STUB_FILE_STR) };
    (0x18) => { core::ptr::addr_of!(STATIC_STUB_DEACTIVATE_NULL_MSG) };
    (0x39) => { core::ptr::addr_of!(STATIC_STUB_NONEXISTENT_MSG) };
    (0x61) => { core::ptr::addr_of!(STATIC_STUB_ACTIVATE_NULL_MSG) };
    (0x8c) => { core::ptr::addr_of!(STATIC_STUB_CTX_TEXT) };
    (0x90) => { core::ptr::addr_of!(STATIC_STUB_NE_OP) };
    (0x93) => { core::ptr::addr_of!(STATIC_STUB_REAL_FN_TEXT) };
    (0xa0) => { core::ptr::addr_of!(STATIC_STUB_NULL_TEXT) };
    (0xac) => { core::ptr::addr_of!(STATIC_STUB_RES_TEXT) };
}

#[inline(always)]
unsafe fn atomic_fetch_add_relaxed(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout- and
    // operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_add(i, Ordering::Relaxed)
}

#[inline(always)]
unsafe fn atomic_fetch_sub_release(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout- and
    // operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_sub(i, Ordering::Release)
}

#[inline(always)]
unsafe fn refcount_inc(r: *mut bindings::refcount_t) {
    // SAFETY: caller guarantees `r` is valid; `refs` is its upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_add_relaxed(1, refs) };

    if old == 0 {
        // SAFETY: `r` is valid and this is the upstream UAF saturation diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_UAF,
            )
        };
    } else if old < 0 || old.wrapping_add(1) < 0 {
        // SAFETY: `r` is valid and this is the upstream overflow diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_OVF,
            )
        };
    }
}

#[inline(always)]
unsafe fn refcount_dec_and_test(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: caller guarantees `r` is valid; `refs` is its upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_sub_release(1, refs) };

    if old > 0 && old == 1 {
        // x86 smp_acquire__after_ctrl_dep() is a compiler barrier; it has no
        // instruction emission but is part of the exact memory ordering.
        core::sync::atomic::compiler_fence(Ordering::Acquire);
        return true;
    }

    if old <= 0 || old.wrapping_sub(1) < 0 {
        // SAFETY: `r` is valid and this is the upstream underflow diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_SUB_UAF,
            )
        };
    }

    false
}

#[inline(always)]
unsafe fn spin_lock_irqsave(lock: *mut bindings::spinlock_t) -> c_ulong {
    // SAFETY: caller supplies a valid initialized spinlock. spinlock_t begins
    // with the raw spinlock representation in this configuration.
    unsafe { bindings::_raw_spin_lock_irqsave(lock as *mut bindings::raw_spinlock_t) }
}

#[inline(always)]
unsafe fn spin_unlock_irqrestore(lock: *mut bindings::spinlock_t, flags: c_ulong) {
    // SAFETY: caller owns the lock and supplies the flags returned by the
    // matching irqsave acquisition.
    unsafe { bindings::_raw_spin_unlock_irqrestore(lock as *mut bindings::raw_spinlock_t, flags) }
}

/// kunit_get_resource/kref_get composition — exact.
#[inline(always)]
unsafe fn kunit_get_resource(res: *mut bindings::kunit_resource) {
    // SAFETY: caller guarantees `res` is a live resource under the test lock.
    unsafe { refcount_inc(core::ptr::addr_of_mut!((*res).refcount.refcount)) }
}

/// kunit_put_resource/kref_put composition — exact.
#[inline(always)]
unsafe fn kunit_put_resource(res: *mut bindings::kunit_resource) {
    // SAFETY: caller owns one live resource reference. On the zero transition,
    // release follows the upstream order: optional resource free hook, then the
    // conditional kfree of resources allocated by KUnit.
    unsafe {
        if !refcount_dec_and_test(core::ptr::addr_of_mut!((*res).refcount.refcount)) {
            return;
        }

        if let Some(free) = (*res).free {
            free(res);
        }
        if (*res).should_kfree {
            bindings::kfree(res as *mut c_void);
        }
    }
}

/// The static-stub resource free hook — exact.
unsafe extern "C" fn static_stub_resource_free(res: *mut bindings::kunit_resource) {
    // SAFETY: KUnit invokes this with a live static-stub resource.
    unsafe { bindings::kfree((*res).data) }
}

/// The static-stub resource match callback — exact.
#[inline(always)]
unsafe extern "C" fn static_stub_resource_match(
    _test: *mut bindings::kunit,
    res: *mut bindings::kunit_resource,
    match_real_fn_addr: *mut c_void,
) -> bool {
    // SAFETY: caller supplies a candidate resource while holding the test lock.
    unsafe {
        let ctx = (*res).data as *mut KunitStaticStubCtx;
        let free_addr = (*res).free.map(|f| f as usize);
        if free_addr != Some(static_stub_resource_free as *const () as usize) {
            return false;
        }
        (*ctx).real_fn_addr == match_real_fn_addr
    }
}

/// kunit_find_resource — exact reverse-order test-resource lookup.
#[inline(always)]
unsafe fn kunit_find_resource(
    test: *mut bindings::kunit,
    match_fn: unsafe extern "C" fn(
        *mut bindings::kunit,
        *mut bindings::kunit_resource,
        *mut c_void,
    ) -> bool,
    match_data: *mut c_void,
) -> *mut bindings::kunit_resource {
    // SAFETY: caller supplies a live test. The resource list is traversed in
    // reverse under test->lock exactly as upstream list_for_each_entry_reverse.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*test).lock);
        let flags = spin_lock_irqsave(lock);
        let head = core::ptr::addr_of_mut!((*test).resources);
        let mut node = (*head).prev;
        let mut found = core::ptr::null_mut::<bindings::kunit_resource>();

        while node != head {
            let res = (node as *mut u8).wrapping_sub(RESOURCE_NODE_OFFSET)
                as *mut bindings::kunit_resource;
            if match_fn(test, res, match_data) {
                kunit_get_resource(res);
                found = res;
                break;
            }
            node = (*node).prev;
        }

        spin_unlock_irqrestore(lock, flags);
        found
    }
}

/// Find the static-stub resource for a real function address.
#[inline(always)]
unsafe fn find_static_stub_resource(
    test: *mut bindings::kunit,
    real_fn_addr: *mut c_void,
) -> *mut bindings::kunit_resource {
    // SAFETY: forwarded lookup contract.
    unsafe { kunit_find_resource(test, static_stub_resource_match, real_fn_addr) }
}

/// Constant-size kmalloc fast path through the normal cache row — exact.
#[inline(always)]
unsafe fn kmalloc_const_size(
    cache_index: usize,
    size: usize,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    // SAFETY: `kmalloc_caches` is the upstream cache table. Callers use only
    // compile-time-valid normal-row indexes decoded from the pristine object.
    unsafe {
        let table =
            core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut bindings::kmem_cache;
        let cache = core::ptr::read(table.add(cache_index));
        bindings::__kmalloc_cache_noprof(cache, gfp, size)
    }
}

/// kunit_alloc_resource — exact inline composition.
#[inline(always)]
unsafe fn kunit_alloc_resource(
    test: *mut bindings::kunit,
    init: bindings::kunit_resource_init_t,
    free: bindings::kunit_resource_free_t,
    internal_gfp: bindings::gfp_t,
    context: *mut c_void,
) -> *mut c_void {
    // SAFETY: all callback/resource contracts are forwarded from the upstream
    // static-inline helper. Allocation size and cache index are object-verified.
    unsafe {
        let res = kmalloc_const_size(
            KUNIT_RESOURCE_KMALLOC_INDEX,
            KUNIT_RESOURCE_SIZE,
            internal_gfp | bindings::__GFP_ZERO,
        ) as *mut bindings::kunit_resource;
        if res.is_null() {
            return core::ptr::null_mut();
        }

        (*res).should_kfree = true;
        if bindings::__kunit_add_resource(test, init, free, res, context) == 0 {
            return (*res).data;
        }
        core::ptr::null_mut()
    }
}

/// Write KUNIT_CURRENT_LOC exactly as _KUNIT_SAVE_LOC does.
#[inline(always)]
unsafe fn kunit_save_loc(test: *mut bindings::kunit, line: c_int) {
    // SAFETY: caller supplies a live test. These are the upstream WRITE_ONCE
    // stores to last_seen.file then last_seen.line.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*test).last_seen.file),
            stroff!(0),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*test).last_seen.line), line);
    }
}

/// Failed binary pointer assertion path, including unconditional abort.
#[inline(always)]
unsafe fn failed_binary_ptr_assertion(
    test: *mut bindings::kunit,
    loc: *const bindings::kunit_loc,
    text: *const bindings::kunit_binary_assert_text,
    left: *mut c_void,
    fmt: *const u8,
) -> ! {
    // SAFETY: all assertion data objects and strings are valid. The empty base
    // kunit_assert object is at the same address as the enclosing zero-sized
    // first field, exactly as in the C macro expansion.
    unsafe {
        let assertion = bindings::kunit_binary_ptr_assert {
            assert: bindings::kunit_assert {},
            text,
            left_value: left as *const c_void,
            right_value: core::ptr::null(),
        };
        bindings::__kunit_do_failed_assertion(
            test,
            loc,
            bindings::kunit_assert_type_KUNIT_ASSERTION,
            core::ptr::addr_of!(assertion) as *const bindings::kunit_assert,
            Some(bindings::kunit_binary_ptr_assert_format),
            fmt,
        );
        bindings::__kunit_abort(test);
    }
}

/// KUNIT_ASSERT_PTR_NE_MSG(test, left, NULL, fmt) for this file's NULL comparisons.
#[inline(always)]
unsafe fn assert_ptr_ne_null(
    test: *mut bindings::kunit,
    left: *mut c_void,
    loc: *const bindings::kunit_loc,
    text: *const bindings::kunit_binary_assert_text,
    line: c_int,
    fmt: *const u8,
) {
    // SAFETY: forwarded assertion contract. Location save is unconditional and
    // precedes the comparison exactly as the upstream macro requires.
    unsafe {
        kunit_save_loc(test, line);
        if !left.is_null() {
            return;
        }
        failed_binary_ptr_assertion(test, loc, text, left, fmt);
    }
}

/// KUNIT_ASSERT_NOT_ERR_OR_NULL(test, ctx) — exact.
#[inline(always)]
unsafe fn assert_ctx_not_err_or_null(
    test: *mut bindings::kunit,
    ctx: *mut KunitStaticStubCtx,
) {
    // SAFETY: forwarded assertion contract. The location save is unconditional.
    unsafe {
        kunit_save_loc(test, 115);
        if !ctx.is_null() && (ctx as usize) <= IS_ERR_OR_NULL_CUTOFF {
            return;
        }

        let assertion = bindings::kunit_ptr_not_err_assert {
            assert: bindings::kunit_assert {},
            text: stroff!(0x8c),
            value: ctx as *const c_void,
        };
        bindings::__kunit_do_failed_assertion(
            test,
            core::ptr::addr_of!(STATIC_STUB_CTX_LOC) as *const bindings::kunit_loc,
            bindings::kunit_assert_type_KUNIT_ASSERTION,
            core::ptr::addr_of!(assertion) as *const bindings::kunit_assert,
            Some(bindings::kunit_ptr_not_err_assert_format),
            core::ptr::null(),
        );
        bindings::__kunit_abort(test);
    }
}

/// Hook returning the replacement address for a static stub.
///
/// # Safety
///
/// `test` must be live and `real_fn_addr` must use the upstream hook contract.
#[no_mangle]
pub unsafe extern "C" fn __kunit_get_static_stub_address_impl(
    test: *mut bindings::kunit,
    real_fn_addr: *mut c_void,
) -> *mut c_void {
    // SAFETY: forwarded upstream hook contract. The resource reference obtained
    // by the lookup is dropped after copying the replacement pointer.
    unsafe {
        let res = find_static_stub_resource(test, real_fn_addr);
        if res.is_null() {
            return core::ptr::null_mut();
        }

        let ctx = (*res).data as *mut KunitStaticStubCtx;
        let replacement_addr = (*ctx).replacement_addr;
        kunit_put_resource(res);
        replacement_addr
    }
}

/// Deactivate a static function stub.
///
/// # Safety
///
/// `test` must be live and `real_fn_addr` must identify a registered stub.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn kunit_deactivate_static_stub(
    test: *mut bindings::kunit,
    real_fn_addr: *mut c_void,
) {
    // SAFETY: forwarded upstream API contract. Assertions abort on failure, so
    // the resource pointer is non-null when removal is reached.
    unsafe {
        assert_ptr_ne_null(
            test,
            real_fn_addr,
            core::ptr::addr_of!(STATIC_STUB_DEACTIVATE_LOC)
                as *const bindings::kunit_loc,
            core::ptr::addr_of!(STATIC_STUB_DEACTIVATE_TEXT)
                as *const bindings::kunit_binary_assert_text,
            64,
            stroff!(0x18),
        );

        let res = find_static_stub_resource(test, real_fn_addr);
        assert_ptr_ne_null(
            test,
            res as *mut c_void,
            core::ptr::addr_of!(STATIC_STUB_RESOURCE_LOC)
                as *const bindings::kunit_loc,
            core::ptr::addr_of!(STATIC_STUB_RESOURCE_TEXT)
                as *const bindings::kunit_binary_assert_text,
            73,
            stroff!(0x39),
        );

        bindings::kunit_remove_resource(test, res);
        kunit_put_resource(res);
    }
}

/// Activate or replace a static function stub.
///
/// # Safety
///
/// All pointers must satisfy the upstream KUnit static-stubbing API contract.
#[no_mangle]
pub unsafe extern "C" fn __kunit_activate_static_stub(
    test: *mut bindings::kunit,
    real_fn_addr: *mut c_void,
    replacement_addr: *mut c_void,
) {
    // SAFETY: forwarded upstream API contract. Resource ownership and assertion
    // behavior are exactly those of the C helper.
    unsafe {
        assert_ptr_ne_null(
            test,
            real_fn_addr,
            core::ptr::addr_of!(STATIC_STUB_ACTIVATE_LOC)
                as *const bindings::kunit_loc,
            core::ptr::addr_of!(STATIC_STUB_ACTIVATE_TEXT)
                as *const bindings::kunit_binary_assert_text,
            94,
            stroff!(0x61),
        );

        if replacement_addr.is_null() {
            kunit_deactivate_static_stub(test, real_fn_addr);
            return;
        }

        let res = find_static_stub_resource(test, real_fn_addr);
        if !res.is_null() {
            let ctx = (*res).data as *mut KunitStaticStubCtx;
            (*ctx).replacement_addr = replacement_addr;
            kunit_put_resource(res);
        } else {
            let ctx = kmalloc_const_size(
                STUB_CTX_KMALLOC_INDEX,
                STUB_CTX_SIZE,
                bindings::GFP_KERNEL,
            ) as *mut KunitStaticStubCtx;
            assert_ctx_not_err_or_null(test, ctx);
            (*ctx).real_fn_addr = real_fn_addr;
            (*ctx).replacement_addr = replacement_addr;
            let _ = kunit_alloc_resource(
                test,
                None,
                Some(static_stub_resource_free),
                bindings::GFP_KERNEL,
                ctx as *mut c_void,
            );
        }
    }
}

// One ordered emission is required: independent global_asm blocks do not have
// a guaranteed relative order in rustc, while upstream export order is part of
// the object ABI shape.
core::arch::global_asm!(
    // Exact ordered C string literals; local labels are reduced by the
    // assembler to section-relative relocations, just like upstream.
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "STATIC_STUB_FILE_STR:",
    ".asciz \"lib/kunit/static_stub.c\"",
    "STATIC_STUB_DEACTIVATE_NULL_MSG:",
    ".asciz \"Tried to deactivate a NULL stub.\"",
    "STATIC_STUB_NONEXISTENT_MSG:",
    ".asciz \"Tried to deactivate a nonexistent stub.\"",
    "STATIC_STUB_ACTIVATE_NULL_MSG:",
    ".asciz \"Tried to activate a stub for function NULL\"",
    "STATIC_STUB_CTX_TEXT:",
    ".asciz \"ctx\"",
    "STATIC_STUB_NE_OP:",
    ".asciz \"!=\"",
    "STATIC_STUB_REAL_FN_TEXT:",
    ".asciz \"real_fn_addr\"",
    "STATIC_STUB_NULL_TEXT:",
    ".asciz \"((void *)0)\"",
    "STATIC_STUB_RES_TEXT:",
    ".asciz \"res\"",
    ".previous",
    // Exact .rodata objects in pristine order and spacing.
    ".section \".rodata\", \"a\"",
    ".balign 16",
    "STATIC_STUB_CTX_LOC:",
    ".long 115",
    ".zero 4",
    ".quad STATIC_STUB_FILE_STR",
    "STATIC_STUB_ACTIVATE_LOC:",
    ".long 94",
    ".zero 4",
    ".quad STATIC_STUB_FILE_STR",
    "STATIC_STUB_ACTIVATE_TEXT:",
    ".quad STATIC_STUB_NE_OP",
    ".quad STATIC_STUB_REAL_FN_TEXT",
    ".quad STATIC_STUB_NULL_TEXT",
    ".zero 8",
    "STATIC_STUB_RESOURCE_LOC:",
    ".long 73",
    ".zero 4",
    ".quad STATIC_STUB_FILE_STR",
    "STATIC_STUB_RESOURCE_TEXT:",
    ".quad STATIC_STUB_NE_OP",
    ".quad STATIC_STUB_RES_TEXT",
    ".quad STATIC_STUB_NULL_TEXT",
    ".zero 8",
    "STATIC_STUB_DEACTIVATE_LOC:",
    ".long 64",
    ".zero 4",
    ".quad STATIC_STUB_FILE_STR",
    "STATIC_STUB_DEACTIVATE_TEXT:",
    ".quad STATIC_STUB_NE_OP",
    ".quad STATIC_STUB_REAL_FN_TEXT",
    ".quad STATIC_STUB_NULL_TEXT",
    ".previous",
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_deactivate_static_stub:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_deactivate_static_stub",
    "__export_symbol___kunit_activate_static_stub:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __kunit_activate_static_stub",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    // __ADDRESSABLE entries appear in reverse export order in the pristine
    // object because GCC lays out these static pointer objects that way.
    ".type __UNIQUE_ID_addressable___kunit_activate_static_stub_227, @object",
    "__UNIQUE_ID_addressable___kunit_activate_static_stub_227:",
    ".quad __kunit_activate_static_stub",
    ".size __UNIQUE_ID_addressable___kunit_activate_static_stub_227, 8",
    ".type __UNIQUE_ID_addressable_kunit_deactivate_static_stub_222, @object",
    "__UNIQUE_ID_addressable_kunit_deactivate_static_stub_222:",
    ".quad kunit_deactivate_static_stub",
    ".size __UNIQUE_ID_addressable_kunit_deactivate_static_stub_222, 8",
    ".previous",
);
