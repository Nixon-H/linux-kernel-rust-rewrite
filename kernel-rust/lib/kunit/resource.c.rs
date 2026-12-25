// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/resource.c — KUnit test-managed resources and deferred actions —
//! exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y, CONFIG_DEBUG_LIST=y,
//! CONFIG_LIST_HARDENED=y, CONFIG_PREEMPTION=y. Object-verified layout:
//! kunit_resource data=0x0, name=0x8, free=0x10, refcount=0x18, node=0x20,
//! should_kfree=0x30, size=0x38; kunit_action_ctx res=0x0, func=0x38,
//! ctx=0x40, size=0x48. kunit lock=0x7c and resources=0x88. Allocation uses
//! GFP_KERNEL|__GFP_ZERO=0xdc0 and kmalloc cache index 1 for 0x48 bytes.
//! The assertion line is 99. The pristine object has no .modinfo or data/bss.

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicI32, Ordering};

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

const ENOMEM: c_int = 12;
const ACTION_CTX_KMALLOC_INDEX: usize = 1;
const ACTION_CTX_SIZE: usize = 0x48;
const RESOURCE_NODE_OFFSET: usize = 0x20;

unsafe extern "C" {
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

/// Deferred-action resource payload, exactly as in the C file.
#[repr(C)]
struct KunitActionCtx {
    res: bindings::kunit_resource,
    func: bindings::kunit_action_t,
    ctx: *mut c_void,
}

/// Uninitialized prefix form of KunitActionCtx used for match parameters.
/// Only func and ctx are initialized, exactly like the C stack object.
#[repr(C)]
struct KunitActionMatchCtx {
    uninit_prefix: MaybeUninit<[u8; 0x38]>,
    func: bindings::kunit_action_t,
    ctx: *mut c_void,
}

/// Exact concatenated contents of .rodata.str1.1 in the pristine object.
/// Offsets: file=0x0, message=0x15, "!="=0x36, "action"=0x39,
/// null-text=0x40; total size=0x4c.
#[link_section = ".rodata.str1.1"]
static RESOURCE_STRINGS: [u8; 0x4c] =
    *b"lib/kunit/resource.c\0Tried to action a NULL function!\0!=\0action\0((void *)0)\0";

macro_rules! stroff {
    ($off:expr) => {
        (core::ptr::addr_of!(RESOURCE_STRINGS) as *const u8).wrapping_add($off)
    };
}

/// Sync wrapper for the immutable C location object.
#[repr(transparent)]
struct SyncLoc(bindings::kunit_loc);

unsafe impl Sync for SyncLoc {}

/// Sync wrapper for the immutable binary assertion text object.
#[repr(transparent)]
struct SyncBinaryText(bindings::kunit_binary_assert_text);

unsafe impl Sync for SyncBinaryText {}

/// Static location and assertion-text objects in exact pristine .rodata order.
#[repr(C, align(8))]
struct ResourceRodata {
    loc: SyncLoc,
    text: SyncBinaryText,
}

static RESOURCE_RODATA: ResourceRodata = ResourceRodata {
    loc: SyncLoc(bindings::kunit_loc {
        line: 99,
        file: stroff!(0),
    }),
    text: SyncBinaryText(bindings::kunit_binary_assert_text {
        operation: stroff!(0x36),
        left_text: stroff!(0x39),
        right_text: stroff!(0x40),
    }),
};

#[inline(always)]
unsafe fn atomic_fetch_add_relaxed(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout-
    // and operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_add(i, Ordering::Relaxed)
}

#[inline(always)]
unsafe fn atomic_fetch_sub_release(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout-
    // and operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_sub(i, Ordering::Release)
}

#[inline(always)]
unsafe fn refcount_inc(r: *mut bindings::refcount_t) {
    // SAFETY: caller guarantees `r` is valid; `refs` is the upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_add_relaxed(1, refs) };

    if old == 0 {
        // SAFETY: `r` is valid and this is the upstream UAF diagnostic.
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
    // SAFETY: caller guarantees `r` is valid; `refs` is the upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_sub_release(1, refs) };

    if old > 0 && old == 1 {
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

#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: caller supplies live list nodes and serializes insertion with
    // the containing test lock.
    unsafe {
        let prev = (*head).prev;
        if !__list_add_valid_or_report(new, prev, head) {
            return;
        }
        (*new).next = head;
        (*new).prev = prev;
        (*head).prev = new;
        (*prev).next = new;
    }
}

#[inline(always)]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    // SAFETY: caller supplies a live list node and serializes removal with the
    // containing test lock. Validation failure still leaves the node empty,
    // exactly as list_del_init().
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            (*next).prev = prev;
            (*prev).next = next;
        }
        (*entry).next = entry;
        (*entry).prev = entry;
    }
}

#[inline(always)]
unsafe fn kref_init(kref: *mut bindings::kref) {
    // SAFETY: caller supplies valid storage for the reference counter.
    unsafe {
        (*kref).refcount.refs.counter = 1;
    }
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
    // release follows upstream order: optional free hook, then conditional
    // kfree of resources allocated by KUnit.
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

/// kunit_find_resource — exact reverse-order test-resource lookup.
#[inline(always)]
unsafe fn kunit_find_resource(
    test: *mut bindings::kunit,
    match_: bindings::kunit_resource_match_t,
    match_data: *mut c_void,
) -> *mut bindings::kunit_resource {
    // SAFETY: caller supplies a live test and a non-null upstream match
    // callback. The list is traversed in reverse under test->lock exactly as
    // upstream list_for_each_entry_reverse().
    unsafe {
        let lock = core::ptr::addr_of_mut!((*test).lock);
        let flags = spin_lock_irqsave(lock);
        let head = core::ptr::addr_of_mut!((*test).resources);
        let mut node = (*head).prev;
        let mut found = core::ptr::null_mut();

        while node != head {
            let res = (node as *mut u8).wrapping_sub(RESOURCE_NODE_OFFSET)
                as *mut bindings::kunit_resource;
            if match_.unwrap_unchecked()(test, res, match_data) {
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

#[inline(always)]
fn action_addr(action: bindings::kunit_action_t) -> usize {
    match action {
        Some(func) => func as *const () as usize,
        None => 0,
    }
}

#[inline(always)]
fn resource_free_addr(free: bindings::kunit_resource_free_t) -> usize {
    match free {
        Some(func) => func as *const () as usize,
        None => 0,
    }
}

unsafe extern "C" fn kunit_action_free(res: *mut bindings::kunit_resource) {
    // SAFETY: KUnit invokes this only for an action resource. Since res is the
    // first member of KunitActionCtx, the pointers are numerically identical.
    unsafe {
        let action_ctx = res as *mut KunitActionCtx;
        let func = (*action_ctx).func.unwrap_unchecked();
        func((*action_ctx).ctx);
    }
}

unsafe extern "C" fn kunit_action_match(
    _test: *mut bindings::kunit,
    res: *mut bindings::kunit_resource,
    match_data: *mut c_void,
) -> bool {
    // SAFETY: match_data points to a live match context whose func/ctx fields
    // are initialized. The free-hook identity check is performed before the
    // resource payload is interpreted as an action context, exactly as in C.
    unsafe {
        if resource_free_addr((*res).free) != kunit_action_free as *const () as usize {
            return false;
        }

        let match_ctx = match_data as *const KunitActionMatchCtx;
        let res_ctx = res as *const KunitActionCtx;
        action_addr((*match_ctx).func) == action_addr((*res_ctx).func)
            && (*match_ctx).ctx == (*res_ctx).ctx
    }
}

/// Write KUNIT_CURRENT_LOC exactly as _KUNIT_SAVE_LOC does.
#[inline(always)]
unsafe fn kunit_save_loc(test: *mut bindings::kunit) {
    // SAFETY: caller supplies a live test. These are the upstream WRITE_ONCE
    // stores to last_seen.file then last_seen.line.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*test).last_seen.file),
            stroff!(0) as *const kernel::ffi::c_char,
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*test).last_seen.line), 99);
    }
}

/// Failed binary pointer assertion path, including unconditional abort.
unsafe fn fail_null_action_assertion(
    test: *mut bindings::kunit,
    action: bindings::kunit_action_t,
) -> ! {
    let assertion = bindings::kunit_binary_ptr_assert {
        assert: bindings::kunit_assert {},
        text: core::ptr::addr_of!(RESOURCE_RODATA.text) as *const bindings::kunit_binary_assert_text,
        left_value: action_addr(action) as *const c_void,
        right_value: core::ptr::null(),
    };

    // SAFETY: all assertion data objects are live for the call, static text
    // and location objects use the upstream layout, and assertion failure ends
    // in the non-returning upstream abort primitive.
    unsafe {
        bindings::__kunit_do_failed_assertion(
            test,
            core::ptr::addr_of!(RESOURCE_RODATA.loc) as *const bindings::kunit_loc,
            bindings::kunit_assert_type_KUNIT_ASSERTION,
            core::ptr::addr_of!(assertion.assert),
            Some(bindings::kunit_binary_ptr_assert_format),
            stroff!(0x15) as *const kernel::ffi::c_char,
        );
        bindings::__kunit_abort(test)
    }
}

/// Constant-size zeroed allocation through the exact upstream kmalloc fast path.
#[inline(always)]
unsafe fn kzalloc_action_ctx() -> *mut KunitActionCtx {
    // SAFETY: `kmalloc_caches` is the upstream cache table. For a constant
    // 0x48-byte allocation with KMALLOC_MIN_SIZE <= 32, kmalloc_index() is 1;
    // the normal row is contiguous at the table base in this configuration.
    unsafe {
        let table = core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut bindings::kmem_cache;
        let cache = core::ptr::read(table.add(ACTION_CTX_KMALLOC_INDEX));
        bindings::__kmalloc_cache_noprof(
            cache,
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
            ACTION_CTX_SIZE,
        ) as *mut KunitActionCtx
    }
}

/// Internal helper to add a resource to a test.
///
/// # Safety
///
/// All pointers and callback contracts must satisfy the upstream C API.
#[no_mangle]
pub unsafe extern "C" fn __kunit_add_resource(
    test: *mut bindings::kunit,
    init: bindings::kunit_resource_init_t,
    free: bindings::kunit_resource_free_t,
    res: *mut bindings::kunit_resource,
    data: *mut c_void,
) -> c_int {
    // SAFETY: forwarded upstream API contract. Initialization failure prevents
    // list insertion; successful initialization is followed by the locked tail
    // insertion exactly as in C.
    unsafe {
        (*res).free = free;
        kref_init(core::ptr::addr_of_mut!((*res).refcount));

        let ret = if let Some(init_fn) = init {
            let ret = init_fn(res, data);
            if ret != 0 {
                return ret;
            }
            ret
        } else {
            (*res).data = data;
            0
        };

        let lock = core::ptr::addr_of_mut!((*test).lock);
        let flags = spin_lock_irqsave(lock);
        list_add_tail(
            core::ptr::addr_of_mut!((*res).node),
            core::ptr::addr_of_mut!((*test).resources),
        );
        spin_unlock_irqrestore(lock, flags);

        ret
    }
}

/// Remove a resource from its test's resource list.
///
/// # Safety
///
/// `test` and `res` must satisfy the upstream C API ownership contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_remove_resource(
    test: *mut bindings::kunit,
    res: *mut bindings::kunit_resource,
) {
    // SAFETY: forwarded upstream API contract. The linked state is sampled
    // before list_del_init(), and the reference is dropped after unlocking.
    unsafe {
        let node = core::ptr::addr_of_mut!((*res).node);
        let lock = core::ptr::addr_of_mut!((*test).lock);
        let flags = spin_lock_irqsave(lock);
        let was_linked = (*node).next != node;
        list_del_init(node);
        spin_unlock_irqrestore(lock, flags);

        if was_linked {
            kunit_put_resource(res);
        }
    }
}

/// Find and destroy a resource matching the supplied callback/data.
///
/// # Safety
///
/// All pointers and callback contracts must satisfy the upstream C API.
#[no_mangle]
pub unsafe extern "C" fn kunit_destroy_resource(
    test: *mut bindings::kunit,
    match_: bindings::kunit_resource_match_t,
    match_data: *mut c_void,
) -> c_int {
    // SAFETY: forwarded upstream API contract. Both the list reference and
    // the reference acquired by find are dropped on the success path.
    unsafe {
        let res = kunit_find_resource(test, match_, match_data);
        if res.is_null() {
            return -2;
        }

        kunit_remove_resource(test, res);
        kunit_put_resource(res);
        0
    }
}

/// Register a deferred action for a test.
///
/// # Safety
///
/// `test` must be live; `action` and `ctx` must satisfy the upstream callback
/// contract. A null action is an assertion failure exactly as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_add_action(
    test: *mut bindings::kunit,
    action: bindings::kunit_action_t,
    ctx: *mut c_void,
) -> c_int {
    // SAFETY: forwarded upstream API contract. The assertion location save is
    // unconditional; aborting assertions do not return.
    unsafe {
        kunit_save_loc(test);
        if action.is_none() {
            fail_null_action_assertion(test, action);
        }

        let action_ctx = kzalloc_action_ctx();
        if action_ctx.is_null() {
            return -ENOMEM;
        }

        (*action_ctx).func = action;
        (*action_ctx).ctx = ctx;
        (*action_ctx).res.should_kfree = true;
        __kunit_add_resource(
            test,
            None,
            Some(kunit_action_free),
            core::ptr::addr_of_mut!((*action_ctx).res),
            action_ctx as *mut c_void,
        );

        0
    }
}

/// Register a deferred action, invoking it immediately if registration fails.
///
/// # Safety
///
/// `test`, `action`, and `ctx` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_add_action_or_reset(
    test: *mut bindings::kunit,
    action: bindings::kunit_action_t,
    ctx: *mut c_void,
) -> c_int {
    // SAFETY: forwarded upstream API contract. A null action already asserted
    // and aborted inside kunit_add_action, so unwrapping here cannot produce
    // panic machinery and mirrors the C indirect call.
    unsafe {
        let res = kunit_add_action(test, action, ctx);
        if res != 0 {
            action.unwrap_unchecked()(ctx);
        }
        res
    }
}

/// Cancel a matching deferred action without invoking it.
///
/// # Safety
///
/// `test`, `action`, and `ctx` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_remove_action(
    test: *mut bindings::kunit,
    action: bindings::kunit_action_t,
    ctx: *mut c_void,
) {
    let mut match_ctx = KunitActionMatchCtx {
        uninit_prefix: MaybeUninit::uninit(),
        func: action,
        ctx,
    };

    // SAFETY: match_ctx lives for the entire lookup and its func/ctx fields
    // are initialized. Setting res->free to null before removal suppresses the
    // action exactly as upstream.
    unsafe {
        let res = kunit_find_resource(
            test,
            Some(kunit_action_match),
            core::ptr::addr_of_mut!(match_ctx) as *mut c_void,
        );
        if !res.is_null() {
            (*res).free = None;
            kunit_remove_resource(test, res);
            kunit_put_resource(res);
        }
    }
}

/// Release a matching deferred action so its cleanup runs now.
///
/// # Safety
///
/// `test`, `action`, and `ctx` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_release_action(
    test: *mut bindings::kunit,
    action: bindings::kunit_action_t,
    ctx: *mut c_void,
) {
    let mut match_ctx = KunitActionMatchCtx {
        uninit_prefix: MaybeUninit::uninit(),
        func: action,
        ctx,
    };

    // SAFETY: match_ctx lives for the entire lookup and its func/ctx fields
    // are initialized. The final put invokes the resource free hook exactly as
    // upstream when this is the last reference.
    unsafe {
        let res = kunit_find_resource(
            test,
            Some(kunit_action_match),
            core::ptr::addr_of_mut!(match_ctx) as *mut c_void,
        );
        if !res.is_null() {
            kunit_remove_resource(test, res);
            kunit_put_resource(res);
        }
    }
}

// Ordered pristine export emission. All seven exports are GPL-only; the
// addressable entries are in reverse export order exactly as GCC emits them.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___kunit_add_resource:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __kunit_add_resource",
    "__export_symbol_kunit_remove_resource:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_remove_resource",
    "__export_symbol_kunit_destroy_resource:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_destroy_resource",
    "__export_symbol_kunit_add_action:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_add_action",
    "__export_symbol_kunit_add_action_or_reset:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_add_action_or_reset",
    "__export_symbol_kunit_remove_action:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_remove_action",
    "__export_symbol_kunit_release_action:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_release_action",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_kunit_release_action_226:",
    ".quad kunit_release_action",
    "__UNIQUE_ID_addressable_kunit_remove_action_225:",
    ".quad kunit_remove_action",
    "__UNIQUE_ID_addressable_kunit_add_action_or_reset_224:",
    ".quad kunit_add_action_or_reset",
    "__UNIQUE_ID_addressable_kunit_add_action_223:",
    ".quad kunit_add_action",
    "__UNIQUE_ID_addressable_kunit_destroy_resource_220:",
    ".quad kunit_destroy_resource",
    "__UNIQUE_ID_addressable_kunit_remove_resource_219:",
    ".quad kunit_remove_resource",
    "__UNIQUE_ID_addressable___kunit_add_resource_218:",
    ".quad __kunit_add_resource",
    ".previous",
);
