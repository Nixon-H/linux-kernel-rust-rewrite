// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/api.c — exact Rust transcription (batch 0226).
//!
//! The cryptographic core API: algorithm registry (crypto_alg_list +
//! crypto_alg_sem + crypto_chain), larval lifecycle with completion-based
//! waiting, tfm allocation/create/destroy, refcounted module/alg references.
//!
//! Composition resolutions (object-verified against pristine api.o):
//! - crypto_alg full layout cross-verified: cra_flags@0x20 cra_ctxsize@0x28
//!   cra_alignmask@0x2c cra_refcnt@0x38 cra_type@0x140 cra_init@0x168
//!   cra_exit@0x170 cra_destroy@0x178 cra_module@0x180 (mod_get/alloc_tfm/
//!   create_tfm_node disassembly).
//! - crypto_tfm: crt_flags@0 node@4 fb@8 exit@0x10 __crt_alg@0x18, sizeof 0x20.
//! - crypto_type offsets identical to family mirrors (tfmsize@0x44 verified).
//! - CONFIG_MODULE_UNLOAD unset: try_module_get = !module || state != GOING
//!   (cmpl $0x2 at module+0 object-verified); module_put = zero-code.
//! - refcount_inc inline composition: lock xaddl + zero/overflow saturation
//!   checks calling refcount_warn_saturate extern (REFCOUNT_FULL unset).
//! - CONFIG_JUMP_LABEL unset: static key = 4-byte atomic enabled count;
//!   static_branch_likely = plain load, enable = plain store.
//! - fatal_signal_pending composition object-verified: current_task load,
//!   testq $0x2 at +0 (thread_info TIF_SIGPENDING), testb $0x1 at +0x609.
//! - list_add composition: __list_add_valid_or_report extern + inline stores
//!   (DEBUG_LIST discipline per batch 0213).
//! - LIST_HEAD self-referential statics: addr_of_mut const-init (batch 0206).
//! - HZ=250: killable timeout 60*HZ = 15000.
//! - kzalloc_obj = kzalloc(sizeof(P), GFP_KERNEL) direct-size composition.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors.

#[repr(C)]
pub struct crypto_tfm {
    crt_flags: u32,
    node: c_int,
    fb: *mut crypto_tfm,
    exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    __crt_alg: *mut crypto_alg,
    // __crt_ctx flexible tail follows at 0x20.
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct cipher_alg {
    cia_min_keysize: c_uint,
    cia_max_keysize: c_uint,
    cia_setkey: unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int,
    cia_encrypt: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8),
    cia_decrypt: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8),
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union cra_u {
    pub cipher: cipher_alg,
}

/// include/linux/crypto.h — struct crypto_alg, exact full layout.
#[repr(C)]
pub struct crypto_alg {
    cra_list: bindings::list_head,
    cra_users: bindings::list_head,
    cra_flags: u32,
    cra_blocksize: c_uint,
    cra_ctxsize: c_uint,
    cra_alignmask: c_uint,
    cra_reqsize: c_uint,
    cra_priority: c_int,
    cra_refcnt: bindings::refcount_t,
    cra_name: [core::ffi::c_char; 128],
    cra_driver_name: [core::ffi::c_char; 128],
    cra_type: *const crypto_type,
    cra_u: cra_u,
    cra_init: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    cra_exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    cra_destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    cra_module: *mut c_void,
}

#[repr(C)]
pub struct crypto_type {
    ctxsize: Option<unsafe extern "C" fn(*mut crypto_alg, u32, u32) -> c_uint>,
    extsize: Option<unsafe extern "C" fn(*mut crypto_alg) -> c_uint>,
    init_tfm: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    show: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg)>,
    report: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg) -> c_int>,
    free: Option<unsafe extern "C" fn(*mut crypto_instance)>,
    destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    type_: c_uint,
    maskclear: c_uint,
    maskset: c_uint,
    tfmsize: c_uint,
    algsize: c_uint,
}

#[repr(C)]
pub struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut c_void,
}

/// include/linux/completion.h — exact (banked batch 0223).
#[repr(C)]
pub struct completion {
    done: c_uint,
    wait: bindings::swait_queue_head,
}

/// crypto/internal.h — struct crypto_larval.
#[repr(C)]
pub struct crypto_larval {
    alg: crypto_alg,
    adult: *mut crypto_alg,
    completion: completion,
    mask: u32,
    test_started: bool,
}

/// include/linux/crypto.h — struct crypto_wait.
#[repr(C)]
pub struct crypto_wait {
    completion: completion,
    err: c_int,
}

/// include/linux/crypto.h — struct crypto_async_request.
#[repr(C)]
pub struct crypto_async_request {
    list: bindings::list_head,
    complete: Option<unsafe extern "C" fn(*mut crypto_async_request, c_int)>,
    data: *mut c_void,
    tfm: *mut crypto_tfm,
    flags: u32,
}

// ---------------------------------------------------------------------------

pub const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
pub const CRYPTO_ALG_TYPE_CIPHER: u32 = 0x00000001;
pub const CRYPTO_ALG_LARVAL: u32 = 0x00000010;
pub const CRYPTO_ALG_DEAD: u32 = 0x00000020;
pub const CRYPTO_ALG_DYING: u32 = 0x00000040;
pub const CRYPTO_ALG_NEED_FALLBACK: u32 = 0x00000100;
pub const CRYPTO_ALG_TESTED: u32 = 0x00000400;
pub const CRYPTO_TFM_REQ_ON_STACK: u32 = 0x00000800;
pub const CRYPTO_ALG_INTERNAL: u32 = 0x00002000;
pub const CRYPTO_NOLOAD: u32 = 0x00008000;
pub const CRYPTO_ALG_FIPS_INTERNAL: u32 = 0x00020000;

const NOTIFY_DONE: c_int = 0x0000;
const NOTIFY_STOP: c_int = 0x8000; // NOTIFY_OK|NOTIFY_STOP_MASK
const CRYPTO_MSG_ALG_REQUEST: c_ulong = 0;
const CRYPTO_MSG_ALG_REGISTER: c_ulong = 1;

const GFP_KERNEL: c_uint = 0xdc0;
const REFCOUNT_ADD_UAF: c_int = 2;
const REFCOUNT_ADD_OVF: c_int = 1;
const REFCOUNT_SUB_UAF: c_int = 3;
const REFCOUNT_DEC_LEAK: c_int = 4;

#[allow(improper_ctypes)]
extern "C" {
    fn blocking_notifier_call_chain(nh: *mut c_void, val: c_ulong, v: *mut c_void) -> c_int;
    fn complete(x: *mut completion);
    fn complete_all(x: *mut completion);
    fn down_read(sem: *mut c_void);
    fn down_write(sem: *mut c_void);
    fn up_read(sem: *mut c_void);
    fn up_write(sem: *mut c_void);
    fn __init_swait_queue_head(q: *mut c_void, name: *const core::ffi::c_char, key: *mut c_void);
    fn kfree(p: *const c_void);
    fn kfree_sensitive(p: *const c_void);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn __kmalloc_node_noprof(size: usize, flags: c_uint, node: c_int) -> *mut c_void;
    fn kmemdup_noprof(src: *const c_void, len: usize, gfp: c_uint) -> *mut c_void;
    fn __list_add_valid_or_report(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn refcount_warn_saturate(r: *mut bindings::refcount_t, t: c_int);
    fn __request_module(wait: bool, fmt: *const core::ffi::c_char, ...) -> c_int;
    fn sized_strscpy(dst: *mut core::ffi::c_char, src: *const core::ffi::c_char, count: usize) -> usize;
    fn rust_helper_kzalloc_crypto_larval() -> *mut c_void;
    fn strcmp(s1: *const core::ffi::c_char, s2: *const core::ffi::c_char) -> c_int;
    fn wait_for_completion_killable_timeout(x: *mut completion, timeout: c_long) -> c_long;
    static current_task: *mut c_void;
}

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

/// crypto_is_larval/moribund/dead — exact flag compositions.
#[inline]
unsafe fn crypto_is_larval(alg: *mut crypto_alg) -> bool {
    (unsafe { (*alg).cra_flags }) & CRYPTO_ALG_LARVAL != 0
}

#[inline]
unsafe fn crypto_is_moribund(alg: *mut crypto_alg) -> bool {
    (unsafe { (*alg).cra_flags }) & (CRYPTO_ALG_DEAD | CRYPTO_ALG_DYING) != 0
}

#[inline]
unsafe fn crypto_is_test_larval(larval: *mut crypto_larval) -> bool {
    (unsafe { (*larval).alg.cra_driver_name[0] }) != 0
}

/// refcount_inc — exact inline composition: lock xaddl + saturation edges.
/// Object-verified shape in pristine crypto_mod_get.
#[inline]
unsafe fn refcount_inc(r: *mut bindings::refcount_t) {
    let refs = unsafe { &*(r as *mut core::sync::atomic::AtomicI32) };
    let old = refs.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    if old == 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_ADD_UAF) };
    } else if old < 0 || old.wrapping_add(1) < 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_ADD_OVF) };
    }
}

/// refcount_dec_and_test — exact inline composition.
#[inline]
unsafe fn refcount_dec_and_test(r: *mut bindings::refcount_t) -> bool {
    let refs = unsafe { &*(r as *mut core::sync::atomic::AtomicI32) };
    let old = refs.fetch_sub(1, core::sync::atomic::Ordering::Relaxed);
    if old == 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_SUB_UAF) };
    } else if old < 0 || old.wrapping_sub(1) < 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_SUB_UAF) };
    }
    old == 1
}

/// refcount_set — exact: plain store.
#[inline]
unsafe fn refcount_set(r: *mut bindings::refcount_t, n: c_int) {
    let refs = unsafe { &*(r as *mut core::sync::atomic::AtomicI32) };
    refs.store(n, core::sync::atomic::Ordering::Relaxed);
}

/// crypto_alg_get/put — exact.
#[inline]
unsafe fn crypto_alg_get(alg: *mut crypto_alg) -> *mut crypto_alg {
    unsafe { refcount_inc(&mut (*alg).cra_refcnt) };
    alg
}

#[inline]
unsafe fn crypto_alg_put(alg: *mut crypto_alg) {
    if unsafe { refcount_dec_and_test(&mut (*alg).cra_refcnt) } {
        unsafe { crypto_destroy_alg(alg) };
    }
}

/// try_module_get — exact: MODULE_UNLOAD unset composition.
/// module->state @ offset 0, MODULE_STATE_GOING = 2.
#[inline]
unsafe fn try_module_get(module: *mut c_void) -> bool {
    module.is_null() || (unsafe { *(module as *mut c_int) }) != 2
}

/// module_put — exact: zero-code with MODULE_UNLOAD unset.
#[inline]
unsafe fn module_put(_module: *mut c_void) {}

/// crypto_mod_get/put-adjacent compositions.

/// fatal_signal_pending — exact object-verified composition:
/// current_task; testq $0x2 at task+0 (TIF_SIGPENDING);
/// testb $0x1 at task+0x609 (__fatal_signal_pending SIGKILL mask).
#[inline]
unsafe fn fatal_signal_pending() -> bool {
    let task = unsafe { current_task };
    if task.is_null() {
        return false;
    }
    if (unsafe { *(task as *const usize) }) & 0x2 == 0 {
        return false;
    }
    (unsafe { *((task as *const u8).add(0x609)) }) & 0x1 != 0
}

/// init_swait_queue_head lockdep key — exact composition: the macro
/// declares a function-scope static lock_class_key (1-byte bss object)
/// and passes its address — object-verified in pristine api/akcipher/
/// test_objpool (LOCAL bss `init_completion.__key` + real pointer arg).
static mut INIT_COMPLETION_KEY: [u8; 1] = [0; 1];

/// init_completion — exact.
#[inline]
unsafe fn init_completion(x: *mut completion) {
    unsafe { (*x).done = 0 };
    const WAIT_NAME: &[u8] = b"&x->wait\0";
    unsafe {
        __init_swait_queue_head(
            &mut (*x).wait as *mut bindings::swait_queue_head as *mut c_void,
            WAIT_NAME.as_ptr() as *const core::ffi::c_char,
            core::ptr::addr_of_mut!(INIT_COMPLETION_KEY) as *mut c_void,
        )
    };
}

/// list_add — exact DEBUG_LIST composition: validate extern + inline stores.
#[inline]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    let prev = head;
    let next = unsafe { (*head).next };
    if unsafe { __list_add_valid_or_report(new, prev, next) } {
        unsafe {
            (*next).prev = new;
            (*new).next = next;
            (*new).prev = prev;
            (*prev).next = new;
        }
    }
}

/// list_del_init — exact DEBUG_LIST composition.
#[inline]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    if unsafe { __list_del_entry_valid_or_report(entry) } {
        let next = unsafe { (*entry).next };
        let prev = unsafe { (*entry).prev };
        unsafe {
            (*next).prev = prev;
            (*prev).next = next;
            (*entry).next = entry;
            (*entry).prev = entry;
        }
    }
}

/// list_empty — exact.
#[inline]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    (unsafe { (*head).next }) as *const bindings::list_head == head
}

/// IS_ERR / ERR_PTR / ERR_CAST / PTR_ERR compositions.
#[inline]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= (-4095isize) as usize
}

#[inline]
fn err_ptr(err: c_long) -> *mut c_void {
    err as usize as *mut c_void
}

#[inline]
fn is_err_or_null(ptr: *const c_void) -> bool {
    ptr.is_null() || is_err(ptr)
}

#[inline]
fn ptr_err(ptr: *const c_void) -> c_long {
    ptr as usize as c_long
}

// ---------------------------------------------------------------------------
// statics — exact upstream emission.

/// LIST_HEAD(crypto_alg_list) — self-referential const-init (batch 0206).
#[no_mangle]
pub static mut crypto_alg_list: bindings::list_head = bindings::list_head {
    next: core::ptr::addr_of_mut!(crypto_alg_list),
    prev: core::ptr::addr_of_mut!(crypto_alg_list),
};
kernel::export_c_symbol_gpl!(crypto_alg_list);

/// DECLARE_RWSEM(crypto_alg_sem) — all-zero static init exact.
#[no_mangle]
pub static mut crypto_alg_sem: bindings::rw_semaphore = unsafe { core::mem::zeroed() };
kernel::export_c_symbol_gpl!(crypto_alg_sem);

/// BLOCKING_NOTIFIER_HEAD(crypto_chain) — all-zero static init exact.
#[no_mangle]
pub static mut crypto_chain: bindings::blocking_notifier_head = unsafe { core::mem::zeroed() };
kernel::export_c_symbol_gpl!(crypto_chain);

/// DEFINE_STATIC_KEY_FALSE(__crypto_boot_test_finished) — JUMP_LABEL unset:
/// 4-byte atomic enabled count, zero-init. Not exported.
#[no_mangle]
static mut __crypto_boot_test_finished: c_int = 0;

// ---------------------------------------------------------------------------
// module/get put + larval machinery.

/// crypto_mod_get — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_mod_get(alg: *mut crypto_alg) -> *mut crypto_alg {
    if unsafe { try_module_get((*alg).cra_module) } {
        unsafe { crypto_alg_get(alg) }
    } else {
        core::ptr::null_mut()
    }
}
kernel::export_c_symbol_gpl!(crypto_mod_get);

/// crypto_mod_put — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_mod_put(alg: *mut crypto_alg) {
    let module = unsafe { (*alg).cra_module };
    unsafe { crypto_alg_put(alg) };
    unsafe { module_put(module) };
}
kernel::export_c_symbol_gpl!(crypto_mod_put);

/// __crypto_alg_lookup — exact; upstream-static, must-hold-shared.
unsafe fn __crypto_alg_lookup(name: *const core::ffi::c_char, type_: u32, mask: u32) -> *mut crypto_alg {
    let mut alg: *mut crypto_alg = core::ptr::null_mut();
    let mut best: c_int = -2;

    // list_for_each_entry(q, &crypto_alg_list, cra_list) — cra_list @ 0.
    let head = core::ptr::addr_of_mut!(crypto_alg_list);
    let mut pos = unsafe { (*head).next };
    while pos != head {
        let q = pos as *mut crypto_alg;

        if unsafe { crypto_is_moribund(q) } {
            pos = unsafe { (*pos).next };
            continue;
        }
        if (unsafe { (*q).cra_flags } ^ type_) & mask != 0 {
            pos = unsafe { (*pos).next };
            continue;
        }

        let exact = (unsafe { strcmp((*q).cra_driver_name.as_ptr(), name) }) == 0;
        let fuzzy = (unsafe { strcmp((*q).cra_name.as_ptr(), name) }) == 0;
        if !exact && !(fuzzy && unsafe { (*q).cra_priority } > best) {
            pos = unsafe { (*pos).next };
            continue;
        }
        if unsafe { crypto_mod_get(q) }.is_null() {
            pos = unsafe { (*pos).next };
            continue;
        }
        best = unsafe { (*q).cra_priority };
        if !alg.is_null() {
            unsafe { crypto_mod_put(alg) };
        }
        alg = q;
        if exact {
            break;
        }
        pos = unsafe { (*pos).next };
    }

    alg
}

/// crypto_larval_destroy — exact; upstream-static.
unsafe extern "C" fn crypto_larval_destroy(alg: *mut crypto_alg) {
    let larval = alg as *mut crypto_larval;

    if !unsafe { crypto_is_larval(alg) } {
        // BUG_ON — ud2 composition.
        unsafe { core::arch::asm!("ud2", options(noreturn)) };
    }
    let adult = unsafe { (*larval).adult };
    if !is_err_or_null(adult as *const c_void) {
        unsafe { crypto_mod_put(adult) };
    }
    unsafe { kfree(larval as *const c_void) };
}

/// crypto_larval_alloc — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_larval_alloc(
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_larval {
    // kzalloc_obj(*larval) — constant-size kmem_buckets cache composition
    // via rust/helpers/crypto_api.c shim (precedent: async batch).
    let larval = (unsafe { rust_helper_kzalloc_crypto_larval() }) as *mut crypto_larval;
    if larval.is_null() {
        return err_ptr(-12) as *mut crypto_larval;
    }
    let mut type_ = type_;
    type_ &= !CRYPTO_ALG_TYPE_MASK | if mask != 0 { mask } else { CRYPTO_ALG_TYPE_MASK };
    unsafe { (*larval).mask = mask };
    unsafe {
        (*larval).alg.cra_flags = CRYPTO_ALG_LARVAL | type_;
        (*larval).alg.cra_priority = -1;
        (*larval).alg.cra_destroy = Some(crypto_larval_destroy);
        sized_strscpy((*larval).alg.cra_name.as_mut_ptr(), name, 128);
        init_completion(&mut (*larval).completion);
    }
    larval
}
kernel::export_c_symbol_gpl!(crypto_larval_alloc);

/// crypto_larval_add — exact; upstream-static.
unsafe fn crypto_larval_add(name: *const core::ffi::c_char, type_: u32, mask: u32) -> *mut crypto_alg {
    let larval = unsafe { crypto_larval_alloc(name, type_, mask) };
    if is_err(larval as *const c_void) {
        return larval as *mut crypto_alg;
    }
    unsafe { refcount_set(&mut (*larval).alg.cra_refcnt, 2) };
    let sem = core::ptr::addr_of_mut!(crypto_alg_sem) as *mut c_void;
    unsafe { down_write(sem) };
    let mut alg = unsafe { __crypto_alg_lookup(name, type_, mask) };
    if alg.is_null() {
        alg = unsafe { &mut (*larval).alg as *mut crypto_alg };
        unsafe { list_add(&mut (*alg).cra_list, core::ptr::addr_of_mut!(crypto_alg_list)) };
    }
    unsafe { up_write(sem) };

    if alg != unsafe { &mut (*larval).alg as *mut crypto_alg } {
        unsafe { kfree(larval as *const c_void) };
        if unsafe { crypto_is_larval(alg) } {
            alg = unsafe { crypto_larval_wait(alg, type_, mask) };
        }
    }

    alg
}

/// crypto_larval_kill — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_larval_kill(larval: *mut crypto_larval) {
    let sem = core::ptr::addr_of_mut!(crypto_alg_sem) as *mut c_void;
    unsafe { down_write(sem) };
    let unlinked = unsafe { list_empty(&(*larval).alg.cra_list) };
    if !unlinked {
        unsafe { list_del_init(&mut (*larval).alg.cra_list) };
    }
    unsafe { up_write(sem) };

    if unlinked {
        return;
    }
    unsafe { complete_all(&mut (*larval).completion) };
    unsafe { crypto_alg_put(&mut (*larval).alg) };
}

/// crypto_schedule_test — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_schedule_test(larval: *mut crypto_larval) {
    let err = unsafe { crypto_probing_notify(CRYPTO_MSG_ALG_REGISTER, (*larval).adult as *mut c_void) };
    // WARN_ON_ONCE(err != NOTIFY_STOP) — zero-code pure condition in this
    // config (CONFIG_BUG unset warn class per notifier batch).
    let _ = err;
}
kernel::export_c_symbol_gpl!(crypto_schedule_test);

/// crypto_start_test — exact; upstream-static.
unsafe fn crypto_start_test(larval: *mut crypto_larval) {
    if !unsafe { crypto_is_test_larval(larval) } {
        return;
    }
    if unsafe { (*larval).test_started } {
        return;
    }

    let sem = core::ptr::addr_of_mut!(crypto_alg_sem) as *mut c_void;
    unsafe { down_write(sem) };
    if unsafe { (*larval).test_started } {
        unsafe { up_write(sem) };
        return;
    }
    unsafe { (*larval).test_started = true };
    unsafe { up_write(sem) };

    unsafe { crypto_schedule_test(larval) };
}

/// crypto_boot_test_finished — JUMP_LABEL unset: plain load composition.
#[inline]
unsafe fn crypto_boot_test_finished() -> bool {
    (unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__crypto_boot_test_finished)) }) != 0
}

/// crypto_larval_wait — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_larval_wait(alg: *mut crypto_alg, type_: u32, mask: u32) -> *mut crypto_alg {
    let mut alg = alg;
    loop {
        let larval = alg as *mut crypto_larval; // container_of: alg @ 0
        if !unsafe { crypto_boot_test_finished() } {
            unsafe { crypto_start_test(larval) };
        }

        let time_left = unsafe { wait_for_completion_killable_timeout(&mut (*larval).completion, 60 * 250) };
        alg = unsafe { (*larval).adult };
        if time_left < 0 {
            alg = err_ptr(-4) as *mut crypto_alg; // -EINTR
        } else if time_left == 0 {
            if unsafe { crypto_is_test_larval(larval) } {
                unsafe { crypto_larval_kill(larval) };
            }
            alg = err_ptr(-110) as *mut crypto_alg; // -ETIMEDOUT
        } else if alg.is_null() || ptr_err(alg as *const c_void) == -17 {
            // !alg || PTR_ERR(alg) == -EEXIST
            let err: c_long = if !alg.is_null() { -17 } else { -11 }; // -EEXIST / -EAGAIN
            alg = unsafe { &mut (*larval).alg as *mut crypto_alg };
            alg = {
                let r = unsafe { crypto_alg_lookup((*alg).cra_name.as_ptr(), type_, mask) };
                if r.is_null() {
                    err_ptr(err) as *mut crypto_alg
                } else {
                    r
                }
            };
        } else if is_err(alg as *const c_void) {
            // fallthrough — keep alg
        } else if unsafe { crypto_is_test_larval(larval) }
            && (unsafe { (*alg).cra_flags }) & CRYPTO_ALG_TESTED == 0
        {
            alg = err_ptr(-11) as *mut crypto_alg; // -EAGAIN
        } else if (unsafe { (*alg).cra_flags }) & CRYPTO_ALG_FIPS_INTERNAL != 0 {
            alg = err_ptr(-11) as *mut crypto_alg; // -EAGAIN
        } else if unsafe { crypto_mod_get(alg) }.is_null() {
            alg = err_ptr(-11) as *mut crypto_alg; // -EAGAIN
        }

        unsafe { crypto_mod_put(&mut (*larval).alg) };
        if !is_err(alg as *const c_void) && unsafe { crypto_is_larval(alg) } {
            continue; // goto again
        }
        return alg;
    }
}

/// crypto_alg_lookup — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_alg_lookup(name: *const core::ffi::c_char, type_: u32, mask: u32) -> *mut crypto_alg {
    let fips: u32 = CRYPTO_ALG_FIPS_INTERNAL;
    let mut mask = mask;
    let mut test: u32 = 0;

    if (type_ | mask) & CRYPTO_ALG_TESTED == 0 {
        test |= CRYPTO_ALG_TESTED;
    }

    let sem = core::ptr::addr_of_mut!(crypto_alg_sem) as *mut c_void;
    unsafe { down_read(sem) };
    let mut alg = unsafe { __crypto_alg_lookup(name, (type_ | test) & !fips, (mask | test) & !fips) };
    if !alg.is_null() {
        if ((type_ | mask) ^ fips) & fips != 0 {
            mask |= fips;
        }
        mask &= fips;
        if !(unsafe { crypto_is_larval(alg) }) && (type_ ^ unsafe { (*alg).cra_flags }) & mask != 0 {
            // Algorithm is disallowed in FIPS mode.
            unsafe { crypto_mod_put(alg) };
            alg = err_ptr(-2) as *mut crypto_alg; // -ENOENT
        }
    } else if test != 0 {
        alg = unsafe { __crypto_alg_lookup(name, type_, mask) };
        if !alg.is_null() && !unsafe { crypto_is_larval(alg) } {
            // Test failed.
            unsafe { crypto_mod_put(alg) };
            alg = err_ptr(-74) as *mut crypto_alg; // -ELIBBAD
        }
    }
    unsafe { up_read(sem) };
    alg
}

/// crypto_larval_lookup — exact; upstream-static.
unsafe fn crypto_larval_lookup(name: *const core::ffi::c_char, type_: u32, mask: u32) -> *mut crypto_alg {
    if name.is_null() {
        return err_ptr(-2) as *mut crypto_alg; // -ENOENT
    }

    let mut type_ = type_;
    let mut mask = mask;
    type_ &= !(CRYPTO_ALG_LARVAL | CRYPTO_ALG_DEAD);
    mask &= !(CRYPTO_ALG_LARVAL | CRYPTO_ALG_DEAD);

    let mut alg = unsafe { crypto_alg_lookup(name, type_, mask) };
    if alg.is_null() && mask & CRYPTO_NOLOAD == 0 {
        unsafe { __request_module(true, b"crypto-%s\0".as_ptr() as *const core::ffi::c_char, name) };
        if (type_ ^ CRYPTO_ALG_NEED_FALLBACK) & mask & CRYPTO_ALG_NEED_FALLBACK == 0 {
            unsafe { __request_module(true, b"crypto-%s-all\0".as_ptr() as *const core::ffi::c_char, name) };
        }
        alg = unsafe { crypto_alg_lookup(name, type_, mask) };
    }

    if !is_err_or_null(alg as *const c_void) && unsafe { crypto_is_larval(alg) } {
        alg = unsafe { crypto_larval_wait(alg, type_, mask) };
    } else if !alg.is_null() {
        // fallthrough — keep alg
    } else if mask & CRYPTO_ALG_TESTED == 0 {
        alg = unsafe { crypto_larval_add(name, type_, mask) };
    } else {
        alg = err_ptr(-2) as *mut crypto_alg; // -ENOENT
    }

    alg
}

/// crypto_probing_notify — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_probing_notify(val: c_ulong, v: *mut c_void) -> c_int {
    let chain = core::ptr::addr_of_mut!(crypto_chain) as *mut c_void;
    let mut ok = unsafe { blocking_notifier_call_chain(chain, val, v) };
    if ok == NOTIFY_DONE {
        unsafe { __request_module(true, b"cryptomgr\0".as_ptr() as *const core::ffi::c_char) };
        ok = unsafe { blocking_notifier_call_chain(chain, val, v) };
    }
    ok
}
kernel::export_c_symbol_gpl!(crypto_probing_notify);

/// crypto_alg_mod_lookup — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alg_mod_lookup(
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_alg {
    let mut mask = mask;
    if (type_ | mask) & CRYPTO_ALG_INTERNAL == 0 {
        mask |= CRYPTO_ALG_INTERNAL;
    }

    let larval = unsafe { crypto_larval_lookup(name, type_, mask) };
    if is_err(larval as *const c_void) || !unsafe { crypto_is_larval(larval) } {
        return larval;
    }

    let ok = unsafe { crypto_probing_notify(CRYPTO_MSG_ALG_REQUEST, larval as *mut c_void) };
    let alg: *mut crypto_alg;
    if ok == NOTIFY_STOP {
        alg = unsafe { crypto_larval_wait(larval, type_, mask) };
    } else {
        unsafe { crypto_mod_put(larval) };
        alg = err_ptr(-2) as *mut crypto_alg; // -ENOENT
    }
    unsafe { crypto_larval_kill(larval as *mut crypto_larval) }; // container_of: alg @ 0
    alg
}
kernel::export_c_symbol_gpl!(crypto_alg_mod_lookup);

/// crypto_exit_ops — exact; upstream-static.
unsafe fn crypto_exit_ops(tfm: *mut crypto_tfm) {
    let type_ = unsafe { (*(*tfm).__crt_alg).cra_type };
    if !type_.is_null() {
        if let Some(exit) = unsafe { (*tfm).exit } {
            unsafe { exit(tfm) };
        }
    }
}

/// crypto_ctxsize — exact; upstream-static. Composition object-verified:
/// alignmask & ~7 (crypto_tfm_ctx_alignment = 8); type ctxsize indirect
/// call; cipher case cra_ctxsize; BUG() ud2 default.
unsafe fn crypto_ctxsize(alg: *mut crypto_alg, type_: u32, mask: u32) -> c_uint {
    let type_obj = unsafe { (*alg).cra_type };
    let mut len = (unsafe { (*alg).cra_alignmask }) & !7u32;

    if !type_obj.is_null() {
        let f: unsafe extern "C" fn(*mut crypto_alg, u32, u32) -> c_uint =
            unsafe { core::mem::transmute((*type_obj).ctxsize) };
        return len.wrapping_add(unsafe { f(alg, type_, mask) });
    }

    match (unsafe { (*alg).cra_flags }) & CRYPTO_ALG_TYPE_MASK {
        CRYPTO_ALG_TYPE_CIPHER => {
            len = len.wrapping_add(unsafe { (*alg).cra_ctxsize });
        }
        _ => {
            unsafe { core::arch::asm!("ud2", options(noreturn)) };
        }
    }

    len
}

/// crypto_shoot_alg — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_shoot_alg(alg: *mut crypto_alg) {
    let sem = core::ptr::addr_of_mut!(crypto_alg_sem) as *mut c_void;
    unsafe { down_write(sem) };
    unsafe { (*alg).cra_flags |= CRYPTO_ALG_DYING };
    unsafe { up_write(sem) };
}
kernel::export_c_symbol_gpl!(crypto_shoot_alg);

/// __crypto_alloc_tfm — exact.
#[no_mangle]
pub unsafe extern "C" fn __crypto_alloc_tfm(alg: *mut crypto_alg, type_: u32, mask: u32) -> *mut crypto_tfm {
    let mut err: c_int = -12; // -ENOMEM
    let tfm_size = (core::mem::size_of::<crypto_tfm>() as c_uint)
        .wrapping_add(unsafe { crypto_ctxsize(alg, type_, mask) });
    // kzalloc dynamic-size — direct __kmalloc_noprof composition with
    // GFP_KERNEL|__GFP_ZERO = 0xdc0 (object-verified).
    let tfm = (unsafe { __kmalloc_noprof(tfm_size as usize, 0xdc0) }) as *mut crypto_tfm;

    if !tfm.is_null() {
        unsafe { (*tfm).__crt_alg = alg };
        let mut init_failed = false;
        if unsafe { (*tfm).exit }.is_none() {
            if let Some(cra_init) = unsafe { (*alg).cra_init } {
                err = unsafe { cra_init(tfm) };
                if err != 0 {
                    init_failed = true;
                }
            }
        }
        if !init_failed {
            // goto out — success path.
            return tfm;
        }
        // cra_init_failed:
        unsafe { crypto_exit_ops(tfm) };
        if err == -11 {
            unsafe { crypto_shoot_alg(alg) };
        }
        unsafe { kfree(tfm as *const c_void) };
    }

    // out_err / out composition.
    err_ptr(err as c_long) as *mut crypto_tfm
}
kernel::export_c_symbol_gpl!(__crypto_alloc_tfm);

/// crypto_alloc_base — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_base(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_tfm {
    let mut err: c_int;
    loop {
        let alg = unsafe { crypto_alg_mod_lookup(alg_name, type_, mask) };
        if is_err(alg as *const c_void) {
            err = ptr_err(alg as *const c_void) as c_int;
        } else {
            let tfm = unsafe { __crypto_alloc_tfm(alg, type_, mask) };
            if !is_err(tfm as *const c_void) {
                return tfm;
            }
            unsafe { crypto_mod_put(alg) };
            err = ptr_err(tfm as *const c_void) as c_int;
        }
        // err: label composition.
        if err != -11 {
            break;
        }
        if unsafe { fatal_signal_pending() } {
            err = -4; // -EINTR
            break;
        }
    }
    err_ptr(err as c_long) as *mut crypto_tfm
}
kernel::export_c_symbol_gpl!(crypto_alloc_base);

/// crypto_create_tfm_node — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_create_tfm_node(
    alg: *mut crypto_alg,
    frontend: *const crypto_type,
    node: c_int,
) -> *mut c_void {
    let size = (unsafe { (*frontend).tfmsize } as usize)
        .wrapping_add(core::mem::size_of::<crypto_tfm>())
        .wrapping_add({
            let f: unsafe extern "C" fn(*mut crypto_alg) -> c_uint =
                unsafe { core::mem::transmute((*frontend).extsize) };
            (unsafe { f(alg) }) as usize
        });
    // kzalloc_node dynamic — direct __kmalloc_node_noprof, 0xdc0.
    let mem = (unsafe { __kmalloc_node_noprof(size, 0xdc0, node) }) as *mut u8;
    if mem.is_null() {
        return err_ptr(-12);
    }

    let tfm = (unsafe { mem.add((*frontend).tfmsize as usize) }) as *mut crypto_tfm;
    unsafe {
        (*tfm).__crt_alg = alg;
        (*tfm).node = node;
        (*tfm).fb = tfm;
    }

    let init_tfm: unsafe extern "C" fn(*mut crypto_tfm) -> c_int =
        unsafe { core::mem::transmute((*frontend).init_tfm) };
    let mut err = unsafe { init_tfm(tfm) };
    if err == 0 {
        if unsafe { (*tfm).exit }.is_none() {
            if let Some(cra_init) = unsafe { (*alg).cra_init } {
                err = unsafe { cra_init(tfm) };
                if err != 0 {
                    unsafe { crypto_exit_ops(tfm) };
                    // falls to out_free_tfm
                    if err == -11 {
                        unsafe { crypto_shoot_alg(alg) };
                    }
                    unsafe { kfree(mem as *const c_void) };
                    return err_ptr(err as c_long);
                }
            }
        }
        return mem as *mut c_void;
    }

    // out_free_tfm for the init_tfm-failed path.
    if err == -11 {
        unsafe { crypto_shoot_alg(alg) };
    }
    unsafe { kfree(mem as *const c_void) };
    err_ptr(err as c_long)
}
kernel::export_c_symbol_gpl!(crypto_create_tfm_node);

/// crypto_find_alg — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_find_alg(
    alg_name: *const core::ffi::c_char,
    frontend: *const crypto_type,
    type_: u32,
    mask: u32,
) -> *mut crypto_alg {
    let mut type_ = type_;
    let mut mask = mask;
    if !frontend.is_null() {
        type_ &= unsafe { (*frontend).maskclear };
        mask &= unsafe { (*frontend).maskclear };
        type_ |= unsafe { (*frontend).type_ };
        mask |= unsafe { (*frontend).maskset };
    }

    unsafe { crypto_alg_mod_lookup(alg_name, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_find_alg);

/// crypto_alloc_tfm_node — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_tfm_node(
    alg_name: *const core::ffi::c_char,
    frontend: *const crypto_type,
    type_: u32,
    mask: u32,
    node: c_int,
) -> *mut c_void {
    let mut err: c_int;
    loop {
        let alg = unsafe { crypto_find_alg(alg_name, frontend, type_, mask) };
        if is_err(alg as *const c_void) {
            err = ptr_err(alg as *const c_void) as c_int;
        } else {
            let tfm = unsafe { crypto_create_tfm_node(alg, frontend, node) };
            if !is_err(tfm as *const c_void) {
                return tfm;
            }
            unsafe { crypto_mod_put(alg) };
            err = ptr_err(tfm as *const c_void) as c_int;
        }
        if err != -11 {
            break;
        }
        if unsafe { fatal_signal_pending() } {
            err = -4; // -EINTR
            break;
        }
    }
    err_ptr(err as c_long)
}
kernel::export_c_symbol_gpl!(crypto_alloc_tfm_node);

/// crypto_destroy_tfm — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut crypto_tfm) {
    if is_err_or_null(mem as *const c_void) {
        return;
    }

    let alg = unsafe { (*tfm).__crt_alg };
    if unsafe { (*tfm).exit }.is_none() {
        if let Some(cra_exit) = unsafe { (*alg).cra_exit } {
            unsafe { cra_exit(tfm) };
        }
    }
    unsafe { crypto_exit_ops(tfm) };
    unsafe { crypto_mod_put(alg) };
    unsafe { kfree_sensitive(mem as *const c_void) };
}
kernel::export_c_symbol_gpl!(crypto_destroy_tfm);

/// crypto_has_alg — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_has_alg(
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    let mut ret = 0;
    let alg = unsafe { crypto_alg_mod_lookup(name, type_, mask) };
    if !is_err(alg as *const c_void) {
        unsafe { crypto_mod_put(alg) };
        ret = 1;
    }
    ret
}
kernel::export_c_symbol_gpl!(crypto_has_alg);

/// crypto_req_done — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_req_done(data: *mut c_void, err: c_int) {
    let wait = data as *mut crypto_wait;

    if err == -115 {
        return; // -EINPROGRESS
    }
    unsafe { (*wait).err = err };
    unsafe { complete(&mut (*wait).completion) };
}
kernel::export_c_symbol_gpl!(crypto_req_done);

/// crypto_destroy_alg — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_destroy_alg(alg: *mut crypto_alg) {
    let type_ = unsafe { (*alg).cra_type };
    if !type_.is_null() {
        if let Some(destroy) = unsafe { (*type_).destroy } {
            unsafe { destroy(alg) };
        }
    }
    if let Some(cra_destroy) = unsafe { (*alg).cra_destroy } {
        unsafe { cra_destroy(alg) };
    }
}
kernel::export_c_symbol_gpl!(crypto_destroy_alg);

/// crypto_request_clone — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_request_clone(
    req: *mut crypto_async_request,
    total: usize,
    gfp: c_uint,
) -> *mut crypto_async_request {
    let tfm = unsafe { (*req).tfm };
    let nreq = (unsafe { kmemdup_noprof(req as *const c_void, total, gfp) }) as *mut crypto_async_request;
    if nreq.is_null() {
        unsafe { (*req).tfm = (*tfm).fb };
        return req;
    }
    unsafe { (*nreq).flags &= !CRYPTO_TFM_REQ_ON_STACK };
    nreq
}
kernel::export_c_symbol_gpl!(crypto_request_clone);

// ---------------------------------------------------------------------------
// MODULE_LICENSE("GPL") / MODULE_DESCRIPTION — exact .modinfo emission.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"api.file=crypto/api\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"api.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 39] = *b"api.description=Cryptographic core API\0";
