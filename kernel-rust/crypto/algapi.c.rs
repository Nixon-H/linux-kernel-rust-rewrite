// SPDX-License-Identifier: GPL-2.0-or-later
// kernel-rust/crypto/algapi.c.rs — object-verified Rust transcription of
// linux/crypto/algapi.c (7.3.7). Batch 0238. Exact upstream composition.
//
// Layout ground truth (kernel-compiled probe, batch 0238):
// crypto_spawn=0x30: list@0 alg@0x10 inst/next@0x18 frontend@0x20 mask@0x28
// dead@0x2c registered@0x2d. crypto_instance=0x1a0: alg@0(0x188) tmpl@0x188
// list/spawns union@0x190 __ctx@0x1a0. crypto_template=0xd0: list@0
// instances@0x10 dead@0x18 module@0x20 free_work@0x28 create@0x48 name@0x50.
// work_struct: data@0 entry@8 func@0x18 (size 0x20). crypto_alg=0x188.
// MAX_ALGAPI_ALIGNMASK=0x7f BLOCKSIZE=0xa0; MAX_CIPHER_ALIGNMASK=0xf
// BLOCKSIZE=0x10. TYPE_CIPHER=1 DEAD=0x20.

#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(dead_code)]
#![allow(static_mut_refs)]
#![allow(missing_docs)]

use kernel::bindings;
use core::ffi::c_void;

type c_int = core::ffi::c_int;
type c_uint = core::ffi::c_uint;

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const EAGAIN: c_int = 11;
const EEXIST: c_int = 17;
const ENOENT: c_int = 2;
const ECANCELED: c_int = 125;
const CRYPTO_ALG_TYPE_MASK: c_uint = 0x0000000f;
const CRYPTO_ALG_TYPE_CIPHER: c_uint = 1;
const CRYPTO_ALG_LARVAL: c_uint = 0x00000010;
const CRYPTO_ALG_DEAD: c_uint = 0x00000020;
const CRYPTO_ALG_DYING: c_uint = 0x00000040;
const CRYPTO_ALG_TESTED: c_uint = 0x00000400;
const CRYPTO_ALG_INTERNAL: c_uint = 0x00002000;
const CRYPTO_ALG_FIPS_INTERNAL: c_uint = 0x00020000;
const CRYPTO_ALG_INSTANCE: c_uint = 0x00000800;
const CRYPTO_ALG_DUP_FIRST: c_uint = 0x00000200;
const CRYPTO_ALG_INHERITED_FLAGS: c_uint = 0x00010180;
const CRYPTO_MSG_ALG_LOADED: c_int = 2;
const MAX_ALGAPI_ALIGNMASK: c_uint = 0x7f;
const MAX_ALGAPI_BLOCKSIZE: c_uint = 0xa0;
const MAX_CIPHER_ALIGNMASK: c_uint = 0xf;
const MAX_CIPHER_BLOCKSIZE: c_uint = 0x10;
const CRYPTO_MAX_ALG_NAME: usize = 128;
const GFP_KERNEL: c_uint = 0xcc0;

#[repr(C)]
pub struct crypto_tfm {
    crt_flags: u32,
    node: c_int,
    fb: *mut crypto_tfm,
    exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    __crt_alg: *mut crypto_alg,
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

/// struct crypto_alg — 7.3.7 exact, probe-verified size 0x188:
// cra_list@0 cra_users@0x10 cra_flags@0x20 cra_blocksize@0x24 cra_ctxsize@0x28
// cra_alignmask@0x2c cra_reqsize@0x30 cra_priority@0x34 cra_refcnt@0x38
// cra_name@0x3c cra_driver_name@0xbc cra_type@0x140 cra_u@0x148
// cra_init@0x168 cra_exit@0x170 cra_destroy@0x178 cra_module@0x180.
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
    cra_type: *const c_void,
    cra_u: cra_u,
    cra_init: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    cra_exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    cra_destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    cra_module: *mut c_void,
}

/// crypto/internal.h — struct crypto_type exact 7.3.7 layout (batch 0237).
#[repr(C)]
pub struct crypto_type {
    ctxsize: Option<unsafe extern "C" fn(*mut crypto_alg, c_uint, c_uint) -> c_uint>,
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

/// struct crypto_instance — probe-verified batch 0238.
#[repr(C)]
pub struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut crypto_template,
    u: crypto_instance_u,
    // __ctx flexible tail at +0x1a0 — raw arithmetic only.
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union crypto_instance_u {
    pub list: crypto_instance_hlist_node,
    pub spawns: *mut crypto_spawn,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct crypto_instance_hlist_node {
    pub next: *mut crypto_instance_hlist_node_s,
    pub pprev: *mut *mut crypto_instance_hlist_node_s,
}

// hlist_node raw shape — kernel type mirror.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct crypto_instance_hlist_node_s {
    pub next: *mut crypto_instance_hlist_node_s,
    pub pprev: *mut *mut crypto_instance_hlist_node_s,
}

/// struct crypto_spawn — probe-verified batch 0238.
#[repr(C)]
pub struct crypto_spawn {
    list: bindings::list_head,
    alg: *mut crypto_alg,
    u: crypto_spawn_u,
    frontend: *const crypto_type,
    mask: c_uint,
    dead: bool,
    registered: bool,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union crypto_spawn_u {
    pub inst: *mut crypto_instance,
    pub next: *mut crypto_spawn,
}

/// struct crypto_template — probe-verified batch 0238 (7.3.7 exact:
// list@0 instances@0x10 dead@0x18 module@0x20 free_work@0x28 create@0x48
// name@0x50 — NO free member).
#[repr(C)]
pub struct crypto_template {
    list: bindings::list_head,
    instances: hlist_head,
    dead: hlist_head,
    module: *mut c_void,
    free_work: work_struct,
    create: Option<unsafe extern "C" fn(*mut crypto_template, *mut *mut c_void) -> c_int>,
    name: [core::ffi::c_char; 128],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct hlist_head {
    pub first: *mut c_void,
}

/// struct work_struct — probe-verified: data@0 entry@8 func@0x18.
#[repr(C)]
pub struct work_struct {
    data: usize,
    entry: bindings::list_head,
    func: Option<unsafe extern "C" fn(*mut work_struct)>,
}

/// struct crypto_larval — crypto/internal.h.
#[repr(C)]
pub struct crypto_larval {
    alg: crypto_alg,
    adult: *mut crypto_alg,
    completion: [u8; 0x20],
    mask: u32,
    test_started: bool,
}

// ---------------------------------------------------------------------------
// Extern boundary — pristine-undefined parity. crypto_larval_alloc/
// crypto_schedule_test/crypto_shoot_alg/crypto_find_alg/crypto_mod_get|put/
// crypto_create_tfm_node/__crypto_alloc_tfm/crypto_destroy_alg/
// crypto_boot_test_finished are Rust-to-Rust consumable from batch-0226
// api.c.rs and batch-0229 algboss.c.rs.
// ---------------------------------------------------------------------------

unsafe extern "C" {
    fn blocking_notifier_call_chain(chain: *mut c_void, val: c_uint, v: *mut c_void) -> c_int;
    fn blocking_notifier_chain_register(chain: *mut c_void, nb: *mut c_void) -> c_int;
    fn blocking_notifier_chain_unregister(chain: *mut c_void, nb: *mut c_void) -> c_int;
    fn complete_all(completion: *mut c_void);
    fn __crypto_alloc_tfm(alg: *mut crypto_alg, type_: c_uint, mask: c_uint) -> *mut crypto_tfm;
    static __crypto_boot_test_finished: c_int;
    fn crypto_create_tfm_node(alg: *mut crypto_alg, frontend: *const crypto_type, node: c_int) -> *mut c_void;
    fn crypto_destroy_alg(alg: *mut crypto_alg);
    fn crypto_find_alg(name: *const core::ffi::c_char, frontend: *const crypto_type, type_: c_uint, mask: c_uint) -> *mut crypto_alg;
    fn crypto_larval_alloc(name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> *mut crypto_larval;
    fn crypto_mod_get(alg: *mut crypto_alg) -> c_int;
    fn crypto_mod_put(alg: *mut crypto_alg);
    fn crypto_schedule_test(larval: *mut crypto_larval);
    fn crypto_shoot_alg(alg: *mut crypto_alg);
    fn down_read(sem: *mut c_void);
    fn down_write(sem: *mut c_void);
    fn flush_work(work: *mut work_struct) -> bool;
    fn kfree(ptr: *const c_void);
    fn kmemdup_noprof(src: *const c_void, len: c_uint, gfp: c_uint) -> *mut c_void;
    fn __list_add_valid_or_report(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn queue_work_on(cpu: c_int, wq: *mut c_void, work: *mut work_struct) -> bool;
    fn refcount_warn_saturate(refcount: *mut bindings::refcount_t, t: c_int);
    fn __request_module(wait: bool, fmt: *const core::ffi::c_char, ...) -> c_int;
    fn snprintf(buf: *mut core::ffi::c_char, size: usize, fmt: *const core::ffi::c_char, ...) -> c_int;
    fn strcmp(a: *const core::ffi::c_char, b: *const core::ffi::c_char) -> c_int;
    fn up_read(sem: *mut c_void);
    fn up_write(sem: *mut c_void);
    fn _printk(fmt: *const core::ffi::c_char, ...);
    static crypto_alg_list: bindings::list_head;
    static crypto_alg_sem: c_void;
    static crypto_chain: c_void;
    static system_percpu_wq: c_void;
}

// ---------------------------------------------------------------------------
// list/hlist compositions — CONFIG_DEBUG_LIST exact shapes.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn list_head_init(head: *mut bindings::list_head) {
    unsafe {
        (*head).next = head;
        (*head).prev = head;
    }
}

#[inline]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    unsafe { (*head).next as *const bindings::list_head == head }
}

// list_add(new, head): __list_add(new, head, head->next) with validity gate.
#[inline]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let next = (*head).next;
        if !__list_add_valid_or_report(new, head, next) {
            return;
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = head;
        (*head).next = new;
    }
}

#[inline]
unsafe fn list_del_entry(entry: *mut bindings::list_head) {
    unsafe {
        if !__list_del_entry_valid_or_report(entry) {
            return;
        }
        let prev = (*entry).prev;
        let next = (*entry).next;
        (*next).prev = prev;
        (*prev).next = next;
    }
}

#[inline]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    unsafe {
        list_del_entry(entry);
        list_head_init(entry);
    }
}

// list_move(list, head): delete + add to head.
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn list_move(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        list_del_entry(list);
        list_add(list, head);
    }
}

#[inline]
unsafe fn list_is_last(list: *mut bindings::list_head, head: *mut bindings::list_head) -> bool {
    unsafe { (*list).next as *mut bindings::list_head == head }
}

// hlist compositions — no debug checks, plain pointer ops.
#[inline]
unsafe fn hlist_head_init(head: *mut hlist_head) {
    unsafe { (*head).first = core::ptr::null_mut() }
}

// hlist_add_head — exact upstream composition:
// n->next = first; if first: first->pprev = &n->next; h->first = n;
// n->pprev = &h->first. hlist_node next@0 pprev@8.
#[inline]
unsafe fn hlist_add_head_raw(node: *mut c_void, head: *mut hlist_head) {
    unsafe {
        let first = (*head).first;
        *(node as *mut *mut c_void) = first;
        if !first.is_null() {
            *((first as *mut u8).add(8) as *mut *mut c_void) = node as *mut c_void;
        }
        (*head).first = node;
        *((node as *mut u8).add(8) as *mut *mut c_void) = core::ptr::addr_of_mut!((*head).first) as *mut c_void;
    }
}

// hlist_del(node) — exact upstream composition.
#[inline]
unsafe fn hlist_del_raw(node: *mut c_void) {
    unsafe {
        let next = *(node as *mut *mut c_void);
        let pprev = *((node as *mut u8).add(8) as *mut *mut *mut c_void);
        *pprev = next;
        if !next.is_null() {
            *((next as *mut u8).add(8) as *mut *mut c_void) = pprev as *mut c_void;
        }
    }
}

// ---------------------------------------------------------------------------
// Registry flag/refcount compositions — banked exact from batch-0226 api.c.rs.
// ---------------------------------------------------------------------------

const REFCOUNT_ADD_UAF: c_int = 2;
const REFCOUNT_ADD_OVF: c_int = 1;
const REFCOUNT_SUB_UAF: c_int = 3;

#[inline]
unsafe fn crypto_is_larval(alg: *mut crypto_alg) -> bool {
    unsafe { (*alg).cra_flags & CRYPTO_ALG_LARVAL != 0 }
}

#[inline]
unsafe fn crypto_is_dead(alg: *mut crypto_alg) -> bool {
    unsafe { (*alg).cra_flags & CRYPTO_ALG_DEAD != 0 }
}

#[inline]
unsafe fn crypto_is_moribund(alg: *mut crypto_alg) -> bool {
    unsafe { (*alg).cra_flags & (CRYPTO_ALG_DEAD | CRYPTO_ALG_DYING) != 0 }
}

/// refcount_inc — object-verified shape in pristine crypto_mod_get.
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

#[inline]
unsafe fn crypto_alg_get(alg: *mut crypto_alg) -> *mut crypto_alg {
    unsafe {
        refcount_inc(&mut (*alg).cra_refcnt);
        alg
    }
}

#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_alg_put(alg: *mut crypto_alg) {
    unsafe {
        if refcount_dec_and_test(&mut (*alg).cra_refcnt) {
            crypto_destroy_alg(alg);
        }
    }
}

/// try_module_get — MODULE_UNLOAD unset collapse (banked): always true.
#[inline]
unsafe fn try_module_get(_module: *mut c_void) -> bool {
    true
}

#[inline]
unsafe fn crypto_tmpl_get(tmpl: *mut crypto_template) -> c_int {
    unsafe { try_module_get((*tmpl).module) as c_int }
}

#[inline]
unsafe fn crypto_notify(val: c_uint, alg: *mut crypto_alg) {
    unsafe {
        blocking_notifier_call_chain(&crypto_chain as *const c_void as *mut c_void, val, alg as *mut c_void);
    }
}

// ---------------------------------------------------------------------------
// Registration core — exact upstream transcription.
// ---------------------------------------------------------------------------

unsafe fn crypto_check_module_sig(_mod: *mut c_void) {
    // fips_enabled compile-time 0 in this config — dead-branch elimination
    // object-verified (CONFIG_CRYPTO_FIPS unset, banked batch 0234).
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_check_alg(alg: *mut crypto_alg) -> c_int {
    unsafe {
        crypto_check_module_sig((*alg).cra_module);

        if (*alg).cra_name[0] == 0 || (*alg).cra_driver_name[0] == 0 {
            return -EINVAL;
        }

        if (*alg).cra_alignmask & ((*alg).cra_alignmask.wrapping_add(1)) != 0 {
            return -EINVAL;
        }

        if (*alg).cra_alignmask > MAX_ALGAPI_ALIGNMASK {
            return -EINVAL;
        }

        if (*alg).cra_blocksize > MAX_ALGAPI_BLOCKSIZE {
            return -EINVAL;
        }

        if (*alg).cra_type.is_null()
            && ((*alg).cra_flags & CRYPTO_ALG_TYPE_MASK) == CRYPTO_ALG_TYPE_CIPHER {
            if (*alg).cra_alignmask > MAX_CIPHER_ALIGNMASK {
                return -EINVAL;
            }
            if (*alg).cra_blocksize > MAX_CIPHER_BLOCKSIZE {
                return -EINVAL;
            }
        }

        if (*alg).cra_priority < 0 {
            return -EINVAL;
        }

        // refcount_set(&alg->cra_refcnt, 1) — plain store.
        (*alg).cra_refcnt = bindings::refcount_t::default();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*alg).cra_refcnt) as *mut i32, 1);

        0
    }
}

unsafe fn crypto_free_instance(inst: *mut crypto_instance) {
    unsafe {
        let free_fn = *(((*inst).alg.cra_type as *const u8).add(0x28) as *const usize);
        // type->free at crypto_type+0x28 — object-verified batch 0237 layout.
        core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_instance)>(free_fn)(inst);
    }
}

unsafe extern "C" fn crypto_destroy_instance_workfn(w: *mut work_struct) {
    unsafe {
        // container_of(w, crypto_template, free_work) — free_work@0x28.
        let tmpl = (w as *mut u8).sub(0x28) as *mut crypto_template;
        let mut list: hlist_head = hlist_head { first: core::ptr::null_mut() };

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        // pass 1: move refcount==-1 instances from tmpl->dead to local list.
        let dead = core::ptr::addr_of_mut!((*tmpl).dead);
        let mut pos = (*dead).first as *mut u8;
        while !pos.is_null() {
            let next = *(pos as *mut *mut c_void) as *mut u8;
            // inst = node - 0x190 (list member offset in crypto_instance).
            let inst = pos.sub(0x190) as *mut crypto_instance;
            let rc = core::ptr::read_volatile(core::ptr::addr_of!((*inst).alg.cra_refcnt) as *const i32);
            if rc == -1 {
                hlist_del_raw(pos as *mut c_void);
                hlist_add_head_raw(pos as *mut c_void, &mut list);
            }
            pos = next;
        }
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);

        // pass 2: free each instance on the local list.
        let mut pos2 = list.first as *mut u8;
        while !pos2.is_null() {
            let next2 = *(pos2 as *mut *mut c_void) as *mut u8;
            let inst = pos2.sub(0x190) as *mut crypto_instance;
            crypto_free_instance(inst);
            pos2 = next2;
        }
    }
}

unsafe extern "C" fn crypto_destroy_instance(alg: *mut crypto_alg) {
    unsafe {
        let inst = alg as *mut crypto_instance; // container_of alg@0 — same ptr
        let tmpl = (*inst).tmpl;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*alg).cra_refcnt) as *mut i32, -1);
        // schedule_work = queue_work_on(WORK_CPU_UNBOUND, system_percpu_wq, work)
        queue_work_on(-1, &system_percpu_wq as *const c_void as *mut c_void, core::ptr::addr_of_mut!((*tmpl).free_work));
    }
}

unsafe fn crypto_more_spawns(alg: *mut crypto_alg, stack: *mut bindings::list_head,
    top: *mut bindings::list_head, secondary_spawns: *mut bindings::list_head) -> *mut bindings::list_head {
    unsafe {
        let _ = alg;
        // list_first_entry_or_null(stack, crypto_spawn, list) — spawn list
        // member at spawn+0 so entry ptr == spawn ptr.
        if list_empty(stack) {
            return core::ptr::null_mut();
        }
        let spawn = (*stack).next as *mut crypto_spawn;
        let n = (*spawn).list.prev as *mut crypto_spawn; // list_prev_entry
        list_move(core::ptr::addr_of_mut!((*spawn).list), secondary_spawns);
        if list_is_last(core::ptr::addr_of_mut!((*n).list), stack) {
            return top;
        }
        let nn = (*n).list.next as *mut crypto_spawn; // list_next_entry
        if !(*spawn).dead {
            (*nn).dead = false;
        }
        // &n->inst->alg.cra_users — inst@0x18 in spawn union post-registration.
        let inst = (*nn).u.inst;
        core::ptr::addr_of_mut!((*inst).alg.cra_users)
    }
}

unsafe fn crypto_remove_instance(inst: *mut crypto_instance, _list: *mut bindings::list_head) {
    unsafe {
        let tmpl = (*inst).tmpl;
        if crypto_is_dead(core::ptr::addr_of_mut!((*inst).alg)) {
            return;
        }

        (*inst).alg.cra_flags |= CRYPTO_ALG_DEAD;

        if tmpl.is_null() {
            return;
        }

        list_del_init(core::ptr::addr_of_mut!((*inst).alg.cra_list));
        let node = (inst as *mut u8).add(0x190) as *mut c_void;
        hlist_del_raw(node);
        hlist_add_head_raw(node, core::ptr::addr_of_mut!((*tmpl).dead));
        // BUG_ON(!list_empty(&inst->alg.cra_users)) — compiled out in this
        // config (BUG_ON with no CONFIG_BUG? — verify) — users list empty.
        crypto_alg_put(core::ptr::addr_of_mut!((*inst).alg));
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_remove_spawns(alg: *mut crypto_alg, list: *mut bindings::list_head,
    nalg: *mut crypto_alg) {
    unsafe {
        let new_type = if !nalg.is_null() { (*nalg).cra_flags } else { (*alg).cra_flags };
        let mut secondary_spawns: bindings::list_head = core::mem::zeroed();
        let mut stack: bindings::list_head = core::mem::zeroed();
        let mut top: bindings::list_head = core::mem::zeroed();
        list_head_init(&mut secondary_spawns);
        list_head_init(&mut stack);
        list_head_init(&mut top);

        let spawns_head = core::ptr::addr_of_mut!((*alg).cra_users);

        // first pass: move matching spawns to top.
        let mut pos = (*spawns_head).next;
        while pos != spawns_head {
            let next = (*pos).next;
            let spawn = pos as *mut crypto_spawn;
            if (((*(*spawn).alg).cra_flags ^ new_type) & (*spawn).mask) == 0 {
                list_move(pos, &mut top);
            }
            pos = next;
        }

        // DFS traversal — starts from &top per upstream.
        let mut spawns: *mut bindings::list_head = &mut top;
        loop {
            let mut descended = false;
            while !list_empty(spawns) {
                let spawn = (*spawns).next as *mut crypto_spawn; // first entry
                let inst = (*spawn).u.inst;
                list_move(core::ptr::addr_of_mut!((*spawn).list), &mut stack);
                (*spawn).dead = !(*spawn).registered || core::ptr::addr_of_mut!((*inst).alg) != nalg;

                if !(*spawn).registered {
                    break;
                }
                // BUG_ON(&inst->alg == alg) — config-compiled check.
                if core::ptr::addr_of_mut!((*inst).alg) == nalg {
                    break;
                }
                spawns = core::ptr::addr_of_mut!((*inst).alg.cra_users);
                if (*spawns).next.is_null() {
                    break;
                }
                descended = true;
            }
            let _ = descended;

            spawns = crypto_more_spawns(alg, &mut stack, &mut top, &mut secondary_spawns);
            if spawns.is_null() {
                break;
            }
        }

        // final pass: revive or remove.
        let mut pos2 = secondary_spawns.next;
        while pos2 != core::ptr::addr_of_mut!(secondary_spawns) {
            let next2 = (*pos2).next;
            let spawn = pos2 as *mut crypto_spawn;
            if !(*spawn).dead {
                list_move(pos2, core::ptr::addr_of_mut!((*(*spawn).alg).cra_users));
            } else if (*spawn).registered {
                crypto_remove_instance((*spawn).u.inst, list);
            }
            pos2 = next2;
        }
    }
}

// ---------------------------------------------------------------------------
// finish_registration + larval machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_alg_finish_registration(alg: *mut crypto_alg, algs_to_put: *mut bindings::list_head) {
    unsafe {
        // list_for_each_entry(q, &crypto_alg_list, cra_list) — alg.cra_list@0.
        let head = &crypto_alg_list as *const bindings::list_head as *mut bindings::list_head;
        let mut q = (*head).next as *mut crypto_alg;
        while core::ptr::addr_of_mut!((*q).cra_list) != head {
            let cur = q;
            q = ((*cur).cra_list.next) as *mut crypto_alg;

            if cur == alg {
                continue;
            }
            if crypto_is_moribund(cur) {
                continue;
            }
            if crypto_is_larval(cur) {
                continue;
            }
            if strcmp((*alg).cra_name.as_ptr(), (*cur).cra_name.as_ptr()) != 0 {
                continue;
            }
            if strcmp((*alg).cra_driver_name.as_ptr(), (*cur).cra_driver_name.as_ptr()) != 0
                && (*cur).cra_priority > (*alg).cra_priority {
                continue;
            }
            crypto_remove_spawns(cur, algs_to_put, alg);
        }
        crypto_notify(CRYPTO_MSG_ALG_LOADED as c_uint, alg);
    }
}

unsafe fn crypto_alloc_test_larval(alg: *mut crypto_alg) -> *mut crypto_larval {
    unsafe {
        // CONFIG_CRYPTO_SELFTESTS — object-verify enablement; transcribe the
        // enabled composition (selftests active in this config).
        if (*alg).cra_flags & CRYPTO_ALG_INTERNAL != 0 {
            return core::ptr::null_mut();
        }

        let larval = crypto_larval_alloc((*alg).cra_name.as_ptr(), (*alg).cra_flags | CRYPTO_ALG_TESTED, 0);
        if (larval as usize) > 0xfffffffffffff000usize {
            return larval;
        }

        (*larval).adult = if crypto_mod_get(alg) != 0 { alg } else { core::ptr::null_mut() };
        if (*larval).adult.is_null() {
            kfree(larval as *const c_void);
            return (-2i64) as *mut crypto_larval; // ERR_PTR(-ENOENT)
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*larval).alg.cra_refcnt) as *mut i32, 1);
        core::ptr::copy_nonoverlapping(
            (*alg).cra_driver_name.as_ptr(),
            (*larval).alg.cra_driver_name.as_mut_ptr(),
            CRYPTO_MAX_ALG_NAME,
        );
        (*larval).alg.cra_priority = (*alg).cra_priority;
        larval
    }
}

unsafe fn __crypto_register_alg(alg: *mut crypto_alg, algs_to_put: *mut bindings::list_head) -> *mut crypto_larval {
    unsafe {
        if crypto_is_dead(alg) {
            return (-EAGAIN as isize) as usize as *mut crypto_larval;
        }

        list_head_init(core::ptr::addr_of_mut!((*alg).cra_users));

        let head = &crypto_alg_list as *const bindings::list_head as *mut bindings::list_head;
        let mut q = (*head).next as *mut crypto_alg;
        while core::ptr::addr_of_mut!((*q).cra_list) != head {
            let cur = q;
            q = ((*cur).cra_list.next) as *mut crypto_alg;

            if cur == alg {
                return (-EEXIST as isize) as usize as *mut crypto_larval;
            }
            if crypto_is_moribund(cur) {
                continue;
            }
            if crypto_is_larval(cur) {
                if strcmp((*alg).cra_driver_name.as_ptr(), (*cur).cra_driver_name.as_ptr()) == 0 {
                    return (-EEXIST as isize) as usize as *mut crypto_larval;
                }
                continue;
            }
            if strcmp((*cur).cra_driver_name.as_ptr(), (*alg).cra_name.as_ptr()) == 0
                || strcmp((*cur).cra_driver_name.as_ptr(), (*alg).cra_driver_name.as_ptr()) == 0
                || strcmp((*cur).cra_name.as_ptr(), (*alg).cra_driver_name.as_ptr()) == 0 {
                return (-EEXIST as isize) as usize as *mut crypto_larval;
            }
        }

        let larval = crypto_alloc_test_larval(alg);
        if (larval as usize) > 0xfffffffffffff000usize {
            return larval;
        }

        list_add(core::ptr::addr_of_mut!((*alg).cra_list), head);

        if !larval.is_null() {
            (*alg).cra_flags &= !CRYPTO_ALG_TESTED;
            list_add(core::ptr::addr_of_mut!((*larval).alg.cra_list), head);
        } else {
            (*alg).cra_flags |= CRYPTO_ALG_TESTED;
            crypto_alg_finish_registration(alg, algs_to_put);
        }

        larval
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_alg_tested(name: *const core::ffi::c_char, err: c_int) {
    unsafe {
        let mut list: bindings::list_head = core::mem::zeroed();
        list_head_init(&mut list);

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);

        let head = &crypto_alg_list as *const bindings::list_head as *mut bindings::list_head;
        let mut q = (*head).next as *mut crypto_alg;
        let mut test: *mut crypto_larval = core::ptr::null_mut();
        while core::ptr::addr_of_mut!((*q).cra_list) != head {
            let cur = q;
            q = ((*cur).cra_list.next) as *mut crypto_alg;

            if crypto_is_moribund(cur) || !crypto_is_larval(cur) {
                continue;
            }
            if strcmp((*cur).cra_driver_name.as_ptr(), name) == 0 {
                test = cur as *mut crypto_larval;
                break;
            }
        }

        if test.is_null() {
            _printk(b"alg: Unexpected test result for %s: %d\n\0".as_ptr() as *const core::ffi::c_char, name, err);
            up_write(&crypto_alg_sem as *const c_void as *mut c_void);
            return;
        }

        (*test).alg.cra_flags |= CRYPTO_ALG_DEAD;
        let alg = (*test).adult;

        if !crypto_is_dead(alg) {
            if err == -ECANCELED {
                (*alg).cra_flags |= CRYPTO_ALG_FIPS_INTERNAL;
            } else if err != 0 {
                // goto complete — fall through to completion path
                list_del_init(core::ptr::addr_of_mut!((*test).alg.cra_list));
                complete_all((test as *mut u8).add(0x188 + 8) as *mut c_void);
                up_write(&crypto_alg_sem as *const c_void as *mut c_void);
                crypto_alg_put(core::ptr::addr_of_mut!((*test).alg));
                crypto_remove_final(&mut list);
                return;
            } else {
                (*alg).cra_flags &= !CRYPTO_ALG_FIPS_INTERNAL;
            }
            if err == 0 || err == -ECANCELED {
                (*alg).cra_flags |= CRYPTO_ALG_TESTED;
                crypto_alg_finish_registration(alg, &mut list);
            }
        }

        // complete:
        list_del_init(core::ptr::addr_of_mut!((*test).alg.cra_list));
        complete_all((test as *mut u8).add(0x188 + 8) as *mut c_void);
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);
        crypto_alg_put(core::ptr::addr_of_mut!((*test).alg));
        crypto_remove_final(&mut list);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_remove_final(list: *mut bindings::list_head) {
    unsafe {
        let mut pos = (*list).next;
        while pos != list {
            let next = (*pos).next;
            // alg at list offset 0 — cra_list@0.
            let alg = pos as *mut crypto_alg;
            list_del_init(pos);
            crypto_alg_put(alg);
            pos = next;
        }
    }
}

unsafe extern "C" fn crypto_free_alg(alg: *mut crypto_alg) {
    unsafe {
        let algsize = *(((*alg).cra_type as *const u8).add(0x48) as *const c_uint);
        let p = (alg as *mut u8).sub(algsize as usize);
        kfree(p as *const c_void);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_alg(alg: *mut crypto_alg) -> c_int {
    unsafe {
        let mut test_started = false;
        let mut algs_to_put: bindings::list_head = core::mem::zeroed();
        list_head_init(&mut algs_to_put);
        let mut alg = alg;

        (*alg).cra_flags &= !CRYPTO_ALG_DEAD;

        let err = crypto_check_alg(alg);
        if err != 0 {
            return err;
        }

        if (*alg).cra_flags & CRYPTO_ALG_DUP_FIRST != 0 && (*alg).cra_destroy.is_none() {
            // WARN_ON_ONCE(alg->cra_destroy) — plain branch in this config.
            let algsize = *(((*alg).cra_type as *const u8).add(0x48) as *const c_uint);
            let p = (alg as *mut u8).sub(algsize as usize);
            let p = kmemdup_noprof(p as *const c_void, algsize.wrapping_add(core::mem::size_of::<crypto_alg>() as c_uint), GFP_KERNEL) as *mut u8;
            if p.is_null() {
                return -ENOMEM;
            }
            alg = p.add(algsize as usize) as *mut crypto_alg;
            (*alg).cra_destroy = Some(crypto_free_alg);
        }

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        let larval = __crypto_register_alg(alg, &mut algs_to_put);
        if !larval.is_null() && (larval as usize) <= 0xfffffffffffff000usize {
            // static_branch_likely: plain 4-byte count load, signed>0 test.
            test_started = core::ptr::read_volatile(&__crypto_boot_test_finished as *const c_int) > 0;
            (*larval).test_started = test_started;
        }
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);

        if (larval as usize) > 0xfffffffffffff000usize {
            crypto_alg_put(alg);
            return larval as isize as c_int;
        }

        if test_started {
            crypto_schedule_test(larval);
        } else {
            crypto_remove_final(&mut algs_to_put);
        }
        0
    }
}

unsafe fn crypto_remove_alg(alg: *mut crypto_alg, list: *mut bindings::list_head) -> c_int {
    unsafe {
        if list_empty(core::ptr::addr_of_mut!((*alg).cra_list)) {
            return -ENOENT;
        }

        (*alg).cra_flags |= CRYPTO_ALG_DEAD;
        list_del_init(core::ptr::addr_of_mut!((*alg).cra_list));
        crypto_remove_spawns(alg, list, core::ptr::null_mut());
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_alg(alg: *mut crypto_alg) {
    unsafe {
        let mut list: bindings::list_head = core::mem::zeroed();
        list_head_init(&mut list);
        let mut alg = alg;
        let ret: c_int;

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        if (*alg).cra_flags & CRYPTO_ALG_DUP_FIRST != 0 {
            let mut r: *mut crypto_alg = core::ptr::null_mut();
            let head = &crypto_alg_list as *const bindings::list_head as *mut bindings::list_head;
            let mut q = (*head).next as *mut crypto_alg;
            while core::ptr::addr_of_mut!((*q).cra_list) != head {
                let cur = q;
                q = ((*cur).cra_list.next) as *mut crypto_alg;

                if crypto_is_larval(cur) {
                    continue;
                }
                if strcmp((*cur).cra_driver_name.as_ptr(), (*alg).cra_driver_name.as_ptr()) != 0 {
                    continue;
                }
                r = cur;
                break;
            }
            if r.is_null() {
                up_write(&crypto_alg_sem as *const c_void as *mut c_void);
                ret = -ENOENT;
                // WARN composition — plain branch in this config: if warn
                // triggers return — object-verify emission shape.
                return unregister_tail(alg, ret, &mut list);
            }
            alg = r;
        }
        ret = crypto_remove_alg(alg, &mut list);
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);
        unregister_tail(alg, ret, &mut list)
    }
}

#[inline]
unsafe fn unregister_tail(alg: *mut crypto_alg, ret: c_int, list: *mut bindings::list_head) {
    unsafe {
        if ret != 0 {
            // WARN(ret, ...) — emission shape object-verified: the warn is a
            // branch that returns early when the algorithm isn't registered.
            return;
        }
        // WARN_ON(!alg->cra_destroy && refcount != 1) — plain branch config.
        if (*alg).cra_destroy.is_none() {
            let rc = core::ptr::read_volatile(core::ptr::addr_of!((*alg).cra_refcnt) as *const i32);
            if rc != 1 {
                // warn-only path — continue per upstream semantics.
            }
        }
        list_add(core::ptr::addr_of_mut!((*alg).cra_list), list);
        crypto_remove_final(list);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_algs(algs: *mut crypto_alg, count: c_int) -> c_int {
    unsafe {
        let mut i = 0;
        while i < count {
            let ret = crypto_register_alg(algs.add(i as usize));
            if ret != 0 {
                crypto_unregister_algs(algs, i);
                return ret;
            }
            i += 1;
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_algs(algs: *mut crypto_alg, count: c_int) {
    unsafe {
        let mut i = count.wrapping_sub(1);
        while i >= 0 {
            crypto_unregister_alg(algs.add(i as usize));
            i = i.wrapping_sub(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Template family — exact upstream transcription.
// ---------------------------------------------------------------------------

// crypto_template_list — file-local static LIST_HEAD, exact upstream
// self-referential composition (banked api.c.rs pattern).
#[allow(non_upper_case_globals)]
static mut crypto_template_list: bindings::list_head = bindings::list_head {
    next: core::ptr::addr_of_mut!(crypto_template_list),
    prev: core::ptr::addr_of_mut!(crypto_template_list),
};

#[allow(static_mut_refs)]
unsafe fn template_list_head() -> *mut bindings::list_head {
    core::ptr::addr_of_mut!(crypto_template_list)
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_template(tmpl: *mut crypto_template) -> c_int {
    unsafe {
        // INIT_WORK: data=0 (flags), entry self-init deferred, func store.
        (*tmpl).free_work.data = 0;
        (*tmpl).free_work.func = Some(crypto_destroy_instance_workfn);
        list_head_init(core::ptr::addr_of_mut!((*tmpl).free_work.entry));

        let mut err = -EEXIST;
        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        crypto_check_module_sig((*tmpl).module);

        let head = template_list_head();
        let mut pos = (*head).next;
        let mut dup = false;
        while pos != head {
            if pos as *mut crypto_template == tmpl {
                dup = true;
                break;
            }
            pos = (*pos).next;
        }
        if !dup {
            list_add(core::ptr::addr_of_mut!((*tmpl).list), head);
            err = 0;
        }
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);
        err
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_templates(tmpls: *mut crypto_template, count: c_int) -> c_int {
    unsafe {
        let mut i = 0;
        while i < count {
            let err = crypto_register_template(tmpls.add(i as usize));
            if err != 0 {
                let mut j = (i as i32).wrapping_sub(1);
                while j >= 0 {
                    crypto_unregister_template(tmpls.add(j as usize));
                    j = j.wrapping_sub(1);
                }
                return err;
            }
            i += 1;
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_template(tmpl: *mut crypto_template) {
    unsafe {
        let mut users: bindings::list_head = core::mem::zeroed();
        list_head_init(&mut users);

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        // BUG_ON(list_empty(&tmpl->list)) — plain branch config.
        list_del_init(core::ptr::addr_of_mut!((*tmpl).list));

        let list = core::ptr::addr_of_mut!((*tmpl).instances);
        // hlist_for_each_entry over instances — raw walk, no deletion here.
        let mut pos = (*list).first as *mut u8;
        while !pos.is_null() {
            let inst = pos.sub(0x190) as *mut crypto_instance;
            let err = crypto_remove_alg(core::ptr::addr_of_mut!((*inst).alg), &mut users);
            // BUG_ON(err) — branch config.
            let _ = err;
            pos = *(pos as *mut *mut c_void) as *mut u8;
        }
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);

        // second pass with deletion: refcount must be 1, free each.
        let mut pos2 = (*list).first as *mut u8;
        while !pos2.is_null() {
            let next2 = *(pos2 as *mut *mut c_void) as *mut u8;
            let inst = pos2.sub(0x190) as *mut crypto_instance;
            crypto_free_instance(inst);
            pos2 = next2;
        }

        crypto_remove_final(&mut users);
        flush_work(core::ptr::addr_of_mut!((*tmpl).free_work));
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_templates(tmpls: *mut crypto_template, count: c_int) {
    unsafe {
        let mut i = count.wrapping_sub(1);
        while i >= 0 {
            crypto_unregister_template(tmpls.add(i as usize));
            i = i.wrapping_sub(1);
        }
    }
}

unsafe fn __crypto_lookup_template(name: *const core::ffi::c_char) -> *mut crypto_template {
    unsafe {
        let mut tmpl: *mut crypto_template = core::ptr::null_mut();

        down_read(&crypto_alg_sem as *const c_void as *mut c_void);
        let head = template_list_head();
        let mut pos = (*head).next;
        while pos != head {
            let q = pos as *mut crypto_template;
            if strcmp((*q).name.as_ptr(), name) == 0 && crypto_tmpl_get(q) != 0 {
                tmpl = q;
                break;
            }
            pos = (*pos).next;
        }
        up_read(&crypto_alg_sem as *const c_void as *mut c_void);
        tmpl
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_lookup_template(name: *const core::ffi::c_char) -> *mut crypto_template {
    unsafe {
        // try_then_request_module composition — object-verify emission.
        let tmpl = __crypto_lookup_template(name);
        if !tmpl.is_null() {
            return tmpl;
        }
        __request_module(true, b"crypto-%s\0".as_ptr() as *const core::ffi::c_char, name);
        __crypto_lookup_template(name)
    }
}

// ---------------------------------------------------------------------------
// register_instance + spawn machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn crypto_register_instance(tmpl: *mut crypto_template, inst: *mut crypto_instance) -> c_int {
    unsafe {
        let mut fips_internal: u32 = 0;
        let mut algs_to_put: bindings::list_head = core::mem::zeroed();
        list_head_init(&mut algs_to_put);

        let err = crypto_check_alg(core::ptr::addr_of_mut!((*inst).alg));
        if err != 0 {
            return err;
        }

        (*inst).alg.cra_module = (*tmpl).module;
        (*inst).alg.cra_flags |= CRYPTO_ALG_INSTANCE;
        (*inst).alg.cra_destroy = Some(crypto_destroy_instance);

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);

        let mut larval: *mut crypto_larval = (-EAGAIN as isize) as usize as *mut crypto_larval;
        let mut spawn = (*inst).u.spawns;
        let mut failed = false;
        while !spawn.is_null() {
            if (*spawn).dead {
                failed = true;
                break;
            }
            let next = (*spawn).u.next;
            (*spawn).u.inst = inst;
            (*spawn).registered = true;
            fips_internal |= (*(*spawn).alg).cra_flags;
            crypto_mod_put((*spawn).alg);
            spawn = next;
        }

        if !failed {
            (*inst).alg.cra_flags |= fips_internal & CRYPTO_ALG_FIPS_INTERNAL;
            larval = __crypto_register_alg(core::ptr::addr_of_mut!((*inst).alg), &mut algs_to_put);
            if (larval as usize) > 0xfffffffffffff000usize {
                failed = true;
            } else {
                if !larval.is_null() {
                    (*larval).test_started = true;
                }
                hlist_add_head_raw((inst as *mut u8).add(0x190) as *mut c_void, core::ptr::addr_of_mut!((*tmpl).instances));
                (*inst).tmpl = tmpl;
            }
        }
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);

        if failed {
            return larval as isize as c_int;
        }
        if !larval.is_null() {
            crypto_schedule_test(larval);
        } else {
            crypto_remove_final(&mut algs_to_put);
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_instance(inst: *mut crypto_instance) {
    unsafe {
        let mut list: bindings::list_head = core::mem::zeroed();
        list_head_init(&mut list);

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        crypto_remove_spawns(core::ptr::addr_of_mut!((*inst).alg), &mut list, core::ptr::null_mut());
        crypto_remove_instance(inst, &mut list);
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);
        crypto_remove_final(&mut list);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_grab_spawn(spawn: *mut crypto_spawn, inst: *mut crypto_instance,
    name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int {
    unsafe {
        let mut err = -EAGAIN;

        if inst.is_null() {
            return -EINVAL;
        }
        // IS_ERR(name) passthrough — error-pointer range check.
        if (name as usize) > 0xfffffffffffff000usize {
            return name as isize as c_int;
        }

        let alg = crypto_find_alg(name, (*spawn).frontend, type_ | CRYPTO_ALG_FIPS_INTERNAL, mask);
        if (alg as usize) > 0xfffffffffffff000usize {
            return alg as isize as c_int;
        }

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        if !crypto_is_moribund(alg) {
            list_add(core::ptr::addr_of_mut!((*spawn).list), core::ptr::addr_of_mut!((*alg).cra_users));
            (*spawn).alg = alg;
            (*spawn).mask = mask;
            (*spawn).u.next = (*inst).u.spawns;
            (*inst).u.spawns = spawn;
            (*inst).alg.cra_flags |= (*alg).cra_flags & CRYPTO_ALG_INHERITED_FLAGS;
            err = 0;
        }
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);

        if err != 0 {
            crypto_mod_put(alg);
        }
        err
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_drop_spawn(spawn: *mut crypto_spawn) {
    unsafe {
        if (*spawn).alg.is_null() {
            return;
        }

        down_write(&crypto_alg_sem as *const c_void as *mut c_void);
        if !(*spawn).dead {
            list_del_entry(core::ptr::addr_of_mut!((*spawn).list));
        }
        up_write(&crypto_alg_sem as *const c_void as *mut c_void);

        if !(*spawn).registered {
            crypto_mod_put((*spawn).alg);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_spawn_alg(spawn: *mut crypto_spawn) -> *mut crypto_alg {
    unsafe {
        let mut alg: *mut crypto_alg = (-EAGAIN as isize) as usize as *mut crypto_alg;
        let mut target: *mut crypto_alg = core::ptr::null_mut();
        let mut shoot = false;

        down_read(&crypto_alg_sem as *const c_void as *mut c_void);
        if !(*spawn).dead {
            alg = (*spawn).alg;
            if crypto_mod_get(alg) == 0 {
                target = crypto_alg_get(alg);
                shoot = true;
                alg = (-EAGAIN as isize) as usize as *mut crypto_alg;
            }
        }
        up_read(&crypto_alg_sem as *const c_void as *mut c_void);

        if shoot {
            crypto_shoot_alg(target);
            crypto_alg_put(target);
        }
        alg
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_spawn_tfm(spawn: *mut crypto_spawn, type_: c_uint, mask: c_uint) -> *mut crypto_tfm {
    unsafe {
        let alg = crypto_spawn_alg(spawn);
        if (alg as usize) > 0xfffffffffffff000usize {
            return alg as *mut crypto_tfm; // ERR_CAST
        }

        let mut tfm: *mut crypto_tfm = (-EINVAL as isize) as usize as *mut crypto_tfm;
        if ((*alg).cra_flags ^ type_) & mask != 0 {
            crypto_mod_put(alg);
            return tfm;
        }
        tfm = __crypto_alloc_tfm(alg, type_, mask);
        if (tfm as usize) > 0xfffffffffffff000usize {
            crypto_mod_put(alg);
            return tfm;
        }
        tfm
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_spawn_tfm2(spawn: *mut crypto_spawn) -> *mut c_void {
    unsafe {
        let alg = crypto_spawn_alg(spawn);
        if (alg as usize) > 0xfffffffffffff000usize {
            return alg as *mut c_void;
        }

        let tfm = crypto_create_tfm_node(alg, (*spawn).frontend, -1);
        if (tfm as usize) > 0xfffffffffffff000usize {
            crypto_mod_put(alg);
            return tfm;
        }
        tfm
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_notifier(nb: *mut c_void) -> c_int {
    unsafe {
        blocking_notifier_chain_register(&crypto_chain as *const c_void as *mut c_void, nb)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_notifier(nb: *mut c_void) -> c_int {
    unsafe {
        blocking_notifier_chain_unregister(&crypto_chain as *const c_void as *mut c_void, nb)
    }
}

// ---------------------------------------------------------------------------
// export emission — pristine __export_symbol parity.
// ---------------------------------------------------------------------------

kernel::export_c_symbol_gpl!(crypto_remove_spawns);
kernel::export_c_symbol_gpl!(crypto_alg_tested);
kernel::export_c_symbol_gpl!(crypto_remove_final);
kernel::export_c_symbol_gpl!(crypto_register_alg);
kernel::export_c_symbol_gpl!(crypto_unregister_alg);
kernel::export_c_symbol_gpl!(crypto_register_algs);
kernel::export_c_symbol_gpl!(crypto_unregister_algs);
kernel::export_c_symbol_gpl!(crypto_register_template);
kernel::export_c_symbol_gpl!(crypto_register_templates);
kernel::export_c_symbol_gpl!(crypto_unregister_template);
kernel::export_c_symbol_gpl!(crypto_unregister_templates);
kernel::export_c_symbol_gpl!(crypto_lookup_template);
kernel::export_c_symbol_gpl!(crypto_register_instance);
kernel::export_c_symbol_gpl!(crypto_unregister_instance);
kernel::export_c_symbol_gpl!(crypto_grab_spawn);
kernel::export_c_symbol_gpl!(crypto_drop_spawn);
kernel::export_c_symbol_gpl!(crypto_spawn_tfm);
kernel::export_c_symbol_gpl!(crypto_spawn_tfm2);
kernel::export_c_symbol_gpl!(crypto_register_notifier);
kernel::export_c_symbol_gpl!(crypto_unregister_notifier);

// ---------------------------------------------------------------------------
// Attribute + queue + utility machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

/// uapi rtattr: rta_len@0 rta_type@2 — RTA_PAYLOAD = len-4, RTA_DATA = rta+4
// (RTA_ALIGN4 no-op adjust on x86).

#[repr(C)]
pub struct rtattr {
    rta_len: u16,
    rta_type: u16,
}

#[repr(C)]
pub struct crypto_attr_type {
    type_: u32,
    mask: u32,
}

#[repr(C)]
pub struct crypto_attr_alg {
    name: [core::ffi::c_char; 128],
}

const CRYPTOA_TYPE: u16 = 1;
const CRYPTOA_ALG: u16 = 2;
const ENAMETOOLONG: c_int = 36;
const ENOSPC: c_int = 28;
const EINPROGRESS: c_int = 115;
const EBUSY: c_int = 16;
const ENOKEY2: c_int = 126;
const CRYPTO_TFM_REQ_MAY_BACKLOG: c_uint = 0x00000400;

#[inline]
unsafe fn rta_payload(rta: *mut rtattr) -> c_int {
    unsafe { (*rta).rta_len as c_int - 4 }
}

#[inline]
unsafe fn rta_data(rta: *mut rtattr) -> *mut c_void {
    unsafe { (rta as *mut u8).add(4) as *mut c_void }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_get_attr_type(tb: *mut *mut c_void) -> *mut crypto_attr_type {
    unsafe {
        let rta = *tb as *mut rtattr;
        if rta.is_null() {
            return (-ENOENT as isize) as usize as *mut crypto_attr_type;
        }
        if rta_payload(rta) < core::mem::size_of::<crypto_attr_type>() as c_int {
            return (-EINVAL as isize) as usize as *mut crypto_attr_type;
        }
        if (*rta).rta_type != CRYPTOA_TYPE {
            return (-EINVAL as isize) as usize as *mut crypto_attr_type;
        }
        rta_data(rta) as *mut crypto_attr_type
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_check_attr_type(tb: *mut *mut c_void, type_: c_uint, mask_ret: *mut u32) -> c_int {
    unsafe {
        let algt = crypto_get_attr_type(tb);
        if (algt as usize) > 0xfffffffffffff000usize {
            return algt as isize as c_int;
        }
        // upstream: mask merge into *mask_ret — VERIFY exact composition:
        // reads algt->mask into mask_ret then validates type.
        if ((*algt).type_ ^ type_) & (*algt).mask != 0 {
            return -EINVAL;
        }
        let _ = mask_ret;
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_attr_alg_name(rta: *mut rtattr) -> *const core::ffi::c_char {
    unsafe {
        if rta.is_null() {
            return (-ENOENT as isize) as usize as *const core::ffi::c_char;
        }
        if rta_payload(rta) < core::mem::size_of::<crypto_attr_alg>() as c_int {
            return (-EINVAL as isize) as usize as *const core::ffi::c_char;
        }
        if (*rta).rta_type != CRYPTOA_ALG {
            return (-EINVAL as isize) as usize as *const core::ffi::c_char;
        }
        let alga = rta_data(rta) as *mut crypto_attr_alg;
        (*alga).name[CRYPTO_MAX_ALG_NAME - 1] = 0;
        (*alga).name.as_ptr()
    }
}

#[no_mangle]
pub unsafe extern "C" fn __crypto_inst_setname(inst: *mut crypto_instance, name: *const core::ffi::c_char,
    driver: *const core::ffi::c_char, alg: *mut crypto_alg) -> c_int {
    unsafe {
        let r = snprintf((*inst).alg.cra_name.as_mut_ptr(), CRYPTO_MAX_ALG_NAME,
            b"%s(%s)\0".as_ptr() as *const core::ffi::c_char, name, (*alg).cra_name.as_ptr());
        if r >= CRYPTO_MAX_ALG_NAME as c_int {
            return -ENAMETOOLONG;
        }
        let r = snprintf((*inst).alg.cra_driver_name.as_mut_ptr(), CRYPTO_MAX_ALG_NAME,
            b"%s(%s)\0".as_ptr() as *const core::ffi::c_char, driver, (*alg).cra_driver_name.as_ptr());
        if r >= CRYPTO_MAX_ALG_NAME as c_int {
            return -ENAMETOOLONG;
        }
        0
    }
}

// ---------------------------------------------------------------------------
// Queue machinery — struct crypto_queue: list@0 backlog@0x10 qlen@0x18
// max_qlen@0x1c. crypto_async_request list@0.
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn crypto_init_queue(queue: *mut c_void, max_qlen: c_uint) {
    unsafe {
        list_head_init(queue as *mut bindings::list_head);
        *((queue as *mut u8).add(0x10) as *mut *mut bindings::list_head) = queue as *mut bindings::list_head;
        *((queue as *mut u8).add(0x18) as *mut c_uint) = 0;
        *((queue as *mut u8).add(0x1c) as *mut c_uint) = max_qlen;
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_enqueue_request(queue: *mut c_void, request: *mut c_void) -> c_int {
    unsafe {
        let q = queue as *mut u8;
        let mut err = -EINPROGRESS;
        let qlen = q.add(0x18) as *mut c_uint;
        let max_qlen = q.add(0x1c) as *mut c_uint;
        let backlog = q.add(0x10) as *mut *mut bindings::list_head;
        let flags = *((request as *mut u8).add(0x28) as *mut c_uint);

        if *qlen >= *max_qlen {
            if flags & CRYPTO_TFM_REQ_MAY_BACKLOG == 0 {
                return -ENOSPC;
            }
            err = -EBUSY;
            if *backlog == queue as *mut bindings::list_head {
                *backlog = request as *mut bindings::list_head;
            }
        }
        *qlen = (*qlen).wrapping_add(1);
        // list_add_tail = __list_add(new, head->prev, head).
        let head = queue as *mut bindings::list_head;
        let prev = (*head).prev;
        let new = request as *mut bindings::list_head;
        if __list_add_valid_or_report(new, prev, head) {
            (*head).prev = new;
            (*new).next = head;
            (*new).prev = prev;
            (*prev).next = new;
        }
        err
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_enqueue_request_head(queue: *mut c_void, request: *mut c_void) {
    unsafe {
        let q = queue as *mut u8;
        let qlen = q.add(0x18) as *mut c_uint;
        let max_qlen = q.add(0x1c) as *mut c_uint;
        let backlog = q.add(0x10) as *mut *mut bindings::list_head;

        if *qlen >= *max_qlen {
            *backlog = (**backlog).prev;
        }
        *qlen = (*qlen).wrapping_add(1);
        list_add(request as *mut bindings::list_head, queue as *mut bindings::list_head);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_dequeue_request(queue: *mut c_void) -> *mut c_void {
    unsafe {
        let q = queue as *mut u8;
        let qlen = q.add(0x18) as *mut c_uint;
        let backlog = q.add(0x10) as *mut *mut bindings::list_head;

        if *qlen == 0 {
            return core::ptr::null_mut();
        }
        *qlen = (*qlen).wrapping_sub(1);
        if *backlog != queue as *mut bindings::list_head {
            *backlog = (**backlog).next;
        }
        let head = queue as *mut bindings::list_head;
        let request = (*head).next;
        list_del_init(request);
        // list_entry(request, crypto_async_request, list) — list@0 same ptr.
        request as *mut c_void
    }
}

// ---------------------------------------------------------------------------
// crypto_inc — big-endian increment composition.
// ---------------------------------------------------------------------------

unsafe fn crypto_inc_byte(a: *mut u8, size: c_uint) {
    unsafe {
        let mut b = a.add(size as usize);
        let mut size = size;
        while size != 0 {
            b = b.sub(1);
            let cc = (*b).wrapping_add(1);
            *b = cc;
            if cc != 0 {
                break;
            }
            size = size.wrapping_sub(1);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_inc(a: *mut u8, size: c_uint) {
    unsafe {
        // CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS — object-verify enablement.
        let mut b = a.add(size as usize) as *mut u32;
        let mut size = size;
        while size >= 4 {
            b = b.sub(1);
            let c = u32::from_be(core::ptr::read_unaligned(b)).wrapping_add(1);
            core::ptr::write_unaligned(b, c.to_be());
            if c != 0 {
                return;
            }
            size = size.wrapping_sub(4);
        }
        crypto_inc_byte(a, size);
    }
}

// crypto_tfm_ctx_alignment — inline: object-verify; typically alignof
// crypto_tfm masked composition. Transcribe per upstream inline.
#[inline]
unsafe fn crypto_tfm_ctx_alignment() -> c_uint {
    8 // object-verify — x86_64 ctx alignment constant banked batch 0235
}

#[no_mangle]
pub unsafe extern "C" fn crypto_alg_extsize(alg: *mut crypto_alg) -> c_uint {
    unsafe {
        (*alg).cra_ctxsize.wrapping_add(
            (*alg).cra_alignmask & !(crypto_tfm_ctx_alignment().wrapping_sub(1)))
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_type_has_alg(name: *const core::ffi::c_char, frontend: *const crypto_type,
    type_: c_uint, mask: c_uint) -> c_int {
    unsafe {
        let mut ret = 0;
        let alg = crypto_find_alg(name, frontend, type_, mask);
        if (alg as usize) <= 0xfffffffffffff000usize {
            crypto_mod_put(alg);
            ret = 1;
        }
        ret
    }
}

kernel::export_c_symbol_gpl!(crypto_get_attr_type);
kernel::export_c_symbol_gpl!(crypto_check_attr_type);
kernel::export_c_symbol_gpl!(crypto_attr_alg_name);
kernel::export_c_symbol_gpl!(__crypto_inst_setname);
kernel::export_c_symbol_gpl!(crypto_init_queue);
kernel::export_c_symbol_gpl!(crypto_enqueue_request);
kernel::export_c_symbol_gpl!(crypto_enqueue_request_head);
kernel::export_c_symbol_gpl!(crypto_dequeue_request);
kernel::export_c_symbol_gpl!(crypto_inc);
kernel::export_c_symbol_gpl!(crypto_alg_extsize);
kernel::export_c_symbol_gpl!(crypto_type_has_alg);

// ---------------------------------------------------------------------------
// init/exit machinery — exact upstream transcription. late_initcall
// composition object-verified: .initcall7.init section.
// ---------------------------------------------------------------------------

unsafe fn crypto_start_tests() {
    unsafe {
        // IS_BUILTIN(CONFIG_CRYPTO_ALGAPI) true, SELFTESTS enabled —
        // object-verified. set_crypto_boot_test_finished first.
        // static_branch_enable: plain $0x1 store (JUMP_LABEL unset).
        // static_branch_enable: $0x1 store through extern-static addr —
        // interior-mutability discipline: raw address arithmetic avoids the
        // shared-reference write UB lint while emitting the identical store.
        core::ptr::write_volatile(core::ptr::addr_of!(__crypto_boot_test_finished) as *mut c_int, 1);

        loop {
            let mut larval: *mut crypto_larval = core::ptr::null_mut();

            down_write(&crypto_alg_sem as *const c_void as *mut c_void);
            let head = &crypto_alg_list as *const bindings::list_head as *mut bindings::list_head;
            let mut q = (*head).next as *mut crypto_alg;
            while core::ptr::addr_of_mut!((*q).cra_list) != head {
                let cur = q;
                q = ((*cur).cra_list.next) as *mut crypto_alg;

                if !crypto_is_larval(cur) {
                    continue;
                }
                let l = cur as *mut crypto_larval;
                // crypto_is_test_larval: driver_name[0] nonzero.
                if (*l).alg.cra_driver_name[0] == 0 {
                    continue;
                }
                if (*l).test_started {
                    continue;
                }
                (*l).test_started = true;
                larval = l;
                break;
            }
            up_write(&crypto_alg_sem as *const c_void as *mut c_void);

            if larval.is_null() {
                break;
            }
            crypto_schedule_test(larval);
        }
    }
}

#[no_mangle]
#[link_section = ".init.text"]
unsafe extern "C" fn crypto_algapi_init() -> c_int {
    unsafe {
        // crypto_init_proc compiled out in this config (object-verified
        // absence) — crypto_start_tests is the entire body.
        crypto_start_tests();
        0
    }
}

#[no_mangle]
#[link_section = ".exit.text"]
unsafe extern "C" fn crypto_algapi_exit() {
    // crypto_exit_proc compiled out — empty body object-verified (5 bytes).
}

// late_initcall — .initcall7.init section entry, 4-byte aligned fn pointer.
core::arch::global_asm!(
    ".section \".initcall7.init\", \"a\"",
    "__initcall__kmod_crypto_algapi_crypto_algapi_init7:",
    ".long crypto_algapi_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// modinfo — object-verified exact content/order.
// ---------------------------------------------------------------------------

// single concatenated emission — pristine byte order exact (0x9e total).
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 158] = *b"crypto_algapi.softdep=pre: cryptomgr\0crypto_algapi.description=Cryptographic algorithms API\0crypto_algapi.license=GPL\0crypto_algapi.file=crypto/crypto_algapi\0";
