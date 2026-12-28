// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/cgroup/namespace.c`.
//!
//! cgroup namespaces. Config-verified compositions for this build:
//! - CONFIG_MULTIUSER is unset: ns_capable() inlines to `true` — both
//!   capability checks compile out entirely (no -EPERM path anywhere).
//! - CONFIG_USER_NS is unset: get_user_ns() is the constant `&init_user_ns`
//!   and put_user_ns() is a no-op — no user-ns refcounting survives.
//! - CONFIG_BUG is unset: no bug table/printk machinery, but the BUG_ON u2
//!   trap itself remains as a bare `ud2` guard in copy_cgroup_ns.
//! - ns_common embedded at offset 0 of struct cgroup_namespace (size 0x180);
//!   user_ns @0x140, ucounts @0x148, root_cset @0x150, ns_rcu @0x100,
//!   ns_id @0x60 (u64, init-id cutoff 8), __ns_ref @0x0.
//! - kzalloc_obj(cgroup_namespace, GFP_KERNEL_ACCOUNT): const-size cache
//!   alloc — cache ptr loaded from kmalloc_caches+0x48, GFP 0x400dc0
//!   (KERNEL|ZERO|ACCOUNT), size 0x180 via __kmalloc_cache_noprof.
//! - task offsets (object-verified): cred-ptr @0x590, euid @0x18 of cred,
//!   nsproxy @0x5c8, alloc_lock @0x640, cgroups (css_set) @0x6b0.
//! - css_set refcount @+8; css_set_lock spinlock; nsproxy->cgroup_ns @0x40,
//!   nsset->nsproxy @0x8.
//! - current = movq %gs:const_current_task(%rip) composition.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

unsafe extern "C" {
    fn mutex_lock(lock: *mut c_void);
    fn refcount_dec_not_one(refcount: *mut i32) -> bool;
    fn refcount_warn_saturate(refcount: *mut i32, kind: i32);
    fn put_css_set_locked(cset: *mut c_void);
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> u64;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: u64);
    fn inc_ucount(ns: *mut c_void, uid: u32, kind: i32) -> *mut c_void;
    fn dec_ucount(ucounts: *mut c_void, kind: i32);
    fn __ns_tree_remove(ns: *mut c_void, tree: *mut c_void);
    fn __ns_tree_gen_id(ns: *mut c_void, id: u64) -> u64;
    fn __ns_tree_add_raw(ns: *mut c_void, tree: *mut c_void);
    fn __ns_common_init(ns: *mut c_void, ns_type: u32, ops: *const c_void, inum: i32) -> i32;
    fn __ns_common_free(ns: *mut c_void);
    fn kvfree_call_rcu(rhead: *mut c_void, ptr: *mut c_void);
    fn kfree(ptr: *mut c_void);
    fn __kmalloc_cache_noprof(cache: *mut c_void, flags: u32, size: u64) -> *mut c_void;
    static css_set_lock: u8;
    static cgroup_ns_tree: u8;
    static init_cgroup_ns: u8;
    static init_user_ns: u8;
    static kmalloc_caches: u8;
}

const CLONE_NEWCGROUP: u64 = 0x2000000;
const UCOUNT_CGROUP_NAMESPACES: i32 = 6;
const GFP_KERNEL_ACCOUNT_ZERO: u32 = 0x400dc0;
const CGROUP_NAMESPACE_SIZE: u64 = 0x180;
const CGROUP_NS_INIT_INO: i32 = 0xeffffffb_u32 as i32;
const CGROUP_NS_INIT_ID: u64 = 5;
const NS_LAST_INIT_ID: u64 = 8;
const ENOMEM: i64 = 12;
const ENOSPC: i64 = 28;
const ERR_PTR_MASK: u64 = 0xfffffffffffff000;

// struct cgroup_namespace offsets (object-verified)
const NS_ID_OFF: usize = 0x60;
const NS_RCU_OFF: usize = 0x100;
const CGN_USER_NS_OFF: usize = 0x140;
const CGN_UCOUNTS_OFF: usize = 0x148;
const CGN_ROOT_CSET_OFF: usize = 0x150;

// task_struct offsets (object-verified)
const TASK_CRED_PTR_OFF: usize = 0x590;
const CRED_EUID_OFF: usize = 0x18;
const TASK_NSPROXY_OFF: usize = 0x5c8;
const TASK_ALLOC_LOCK_OFF: usize = 0x640;
const TASK_CGROUPS_OFF: usize = 0x6b0;

// nsproxy / nsset offsets (object-verified)
const NSPROXY_CGROUP_NS_OFF: usize = 0x40;
const NSSET_NSPROXY_OFF: usize = 0x8;

/// struct proc_ns_operations — object-verified source-order layout.
#[repr(C)]
pub struct ProcNsOperations {
    /// namespace display name
    pub name: *const u8,
    /// real namespace name (NULL here)
    pub real_ns_name: *const u8,
    /// get callback
    pub get: Option<unsafe extern "C" fn(*mut c_void) -> *mut c_void>,
    /// put callback
    pub put: Option<unsafe extern "C" fn(*mut c_void)>,
    /// install callback
    pub install: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32>,
    /// owner callback
    pub owner: Option<unsafe extern "C" fn(*mut c_void) -> *mut c_void>,
    /// get_parent callback (NULL here)
    pub get_parent: Option<unsafe extern "C" fn(*mut c_void) -> *mut c_void>,
}

const _: () = assert!(core::mem::size_of::<ProcNsOperations>() == 0x38);

// kernel statics are shared by design; the table is never mutated after init.
unsafe impl Sync for ProcNsOperations {}

/// current — movq %gs:const_current_task(%rip) composition.
#[inline(always)]
unsafe fn current_task() -> *mut u8 {
    let p: *mut u8;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {0}",
            out(reg) p,
            options(att_syntax, nostack, readonly),
        );
    }
    p
}

/// refcount_inc saturated-add composition (object-verified xadd form).
#[inline(always)]
unsafe fn refcount_inc_saturated(refc: *mut i32) {
    let mut old: i32 = 1;
    unsafe {
        core::arch::asm!(
            "lock xadd [{1}], {0:e}",
            inout(reg) old,
            in(reg) refc,
        );
    }
    if old == 0 {
        unsafe { refcount_warn_saturate(refc, 2) };
    } else if (old.wrapping_add(1) | old) < 0 {
        unsafe { refcount_warn_saturate(refc, 1) };
    }
}

/// get_cgroup_ns — refcount inc unless NULL or initial-id namespace.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn get_cgroup_ns(ns: *mut u8) {
    unsafe {
        if ns.is_null() {
            return;
        }
        if core::ptr::read(ns.add(NS_ID_OFF) as *const u64) <= NS_LAST_INIT_ID {
            return;
        }
        refcount_inc_saturated(ns as *mut i32);
    }
}

/// put_cgroup_ns — refcount dec; free at zero, saturated-dec warning path.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_cgroup_ns(ns: *mut u8) {
    unsafe {
        if ns.is_null() {
            return;
        }
        if core::ptr::read(ns.add(NS_ID_OFF) as *const u64) <= NS_LAST_INIT_ID {
            return;
        }
        let mut old: i32 = -1;
        core::arch::asm!(
            "lock xadd [{1}], {0:e}",
            inout(reg) old,
            in(reg) ns,
        );
        if old == 1 {
            free_cgroup_ns(ns);
        } else if old <= 0 {
            refcount_warn_saturate(ns as *mut i32, 3);
        }
    }
}

/// put_css_set — drop a css_set reference, locked slow path at count one.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_css_set(cset: *mut u8) {
    unsafe {
        if refcount_dec_not_one(cset.add(8) as *mut i32) {
            return;
        }
        let flags = _raw_spin_lock_irqsave(&raw const css_set_lock as *mut c_void);
        put_css_set_locked(cset as *mut c_void);
        _raw_spin_unlock_irqrestore(&raw const css_set_lock as *mut c_void, flags);
    }
}

/// free_cgroup_ns — object-verified teardown ordering.
///
/// # Safety
///
/// `ns` must be a valid struct cgroup_namespace with no remaining references.
#[no_mangle]
pub unsafe extern "C" fn free_cgroup_ns(ns: *mut u8) {
    unsafe {
        __ns_tree_remove(ns as *mut c_void, &raw const cgroup_ns_tree as *mut c_void);
        put_css_set(core::ptr::read(ns.add(CGN_ROOT_CSET_OFF) as *const *mut u8));
        dec_ucount(core::ptr::read(ns.add(CGN_UCOUNTS_OFF) as *const *mut c_void), UCOUNT_CGROUP_NAMESPACES);
        // put_user_ns() is a no-op in this configuration.
        __ns_common_free(ns as *mut c_void);
        if !ns.is_null() {
            kvfree_call_rcu(ns.add(NS_RCU_OFF) as *mut c_void, ns as *mut c_void);
        }
    }
}

/// copy_cgroup_ns — copy or share the cgroup namespace at clone/unshare.
///
/// # Safety
///
/// Upstream clone/unshare internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn copy_cgroup_ns(
    flags: u64,
    user_ns: *mut u8,
    old_ns: *mut u8,
) -> *mut u8 {
    unsafe {
        // BUG_ON(!old_ns): bare ud2 trap in this configuration.
        if old_ns.is_null() {
            core::arch::asm!("ud2", options(noreturn));
        }

        if flags & CLONE_NEWCGROUP == 0 {
            get_cgroup_ns(old_ns);
            return old_ns;
        }

        // ns_capable() compiles out (always true) in this configuration.
        let current = current_task();
        let cred = core::ptr::read(current.add(TASK_CRED_PTR_OFF) as *const *mut u8);
        let euid = core::ptr::read(cred.add(CRED_EUID_OFF) as *const u32);
        let mut result: i64 = -ENOSPC;
        let ucounts = inc_ucount(user_ns as *mut c_void, euid, UCOUNT_CGROUP_NAMESPACES);
        if ucounts.is_null() {
            return result as *mut u8;
        }

        _raw_spin_lock_irq(&raw const css_set_lock as *mut c_void);
        let cset = core::ptr::read(current.add(TASK_CGROUPS_OFF) as *const *mut u8);
        refcount_inc_saturated(cset.add(8) as *mut i32);
        _raw_spin_unlock_irq(&raw const css_set_lock as *mut c_void);

        // alloc_cgroup_ns() inlined: const-size kzalloc_obj composition.
        let cache = core::ptr::read((&raw const kmalloc_caches as *const u8).add(0x48) as *const *mut c_void);
        let new_ns = __kmalloc_cache_noprof(cache, GFP_KERNEL_ACCOUNT_ZERO, CGROUP_NAMESPACE_SIZE) as *mut u8;
        if new_ns.is_null() {
            result = -ENOMEM;
        } else {
            let inum: i32 = if new_ns == &raw const init_cgroup_ns as *mut u8 {
                CGROUP_NS_INIT_INO
            } else {
                0
            };
            let ret = __ns_common_init(
                new_ns as *mut c_void,
                CLONE_NEWCGROUP as u32,
                &raw const cgroupns_operations as *const c_void,
                inum,
            );
            if ret != 0 {
                // __free(kfree): IS_ERR_OR_NULL guard before the kfree call.
                if (new_ns as u64) <= ERR_PTR_MASK {
                    kfree(new_ns as *mut c_void);
                }
                result = ret as i64;
            } else {
                result = new_ns as i64;
            }
        }

        let ns_result = result as u64 as *mut u8;
        if (ns_result as u64) <= ERR_PTR_MASK {
            // success path: fill in the namespace and link it into the tree
            core::ptr::write(
                new_ns.add(CGN_USER_NS_OFF) as *mut *const u8,
                &raw const init_user_ns as *const u8,
            );
            core::ptr::write(new_ns.add(CGN_UCOUNTS_OFF) as *mut *mut c_void, ucounts);
            core::ptr::write(new_ns.add(CGN_ROOT_CSET_OFF) as *mut *mut u8, cset);

            let id_hint: u64 = if new_ns == &raw const init_cgroup_ns as *mut u8 {
                CGROUP_NS_INIT_ID
            } else {
                0
            };
            __ns_tree_gen_id(new_ns as *mut c_void, id_hint);
            __ns_tree_add_raw(new_ns as *mut c_void, &raw const cgroup_ns_tree as *mut c_void);
            return new_ns;
        }

        put_css_set(cset);
        dec_ucount(ucounts, UCOUNT_CGROUP_NAMESPACES);
        ns_result
    }
}

/// cgroupns_install — proc_ns_operations install callback.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroupns_install(nsset: *mut c_void, ns: *mut c_void) -> i32 {
    unsafe {
        let nsproxy = core::ptr::read((nsset as *mut u8).add(NSSET_NSPROXY_OFF) as *const *mut u8);
        // ns_capable() checks compile out (always true) in this configuration.
        if core::ptr::read(nsproxy.add(NSPROXY_CGROUP_NS_OFF) as *const *mut c_void) == ns {
            return 0;
        }
        get_cgroup_ns(ns as *mut u8);
        put_cgroup_ns(core::ptr::read(nsproxy.add(NSPROXY_CGROUP_NS_OFF) as *const *mut u8));
        core::ptr::write(nsproxy.add(NSPROXY_CGROUP_NS_OFF) as *mut *mut c_void, ns);
        0
    }
}

/// cgroupns_get — proc_ns_operations get callback.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroupns_get(task: *mut c_void) -> *mut c_void {
    unsafe {
        let lock = (task as *mut u8).add(TASK_ALLOC_LOCK_OFF) as *mut c_void;
        _raw_spin_lock(lock);
        let mut ns: *mut c_void = core::ptr::null_mut();
        let nsproxy = core::ptr::read((task as *mut u8).add(TASK_NSPROXY_OFF) as *const *mut u8);
        if !nsproxy.is_null() {
            ns = core::ptr::read(nsproxy.add(NSPROXY_CGROUP_NS_OFF) as *const *mut c_void);
            get_cgroup_ns(ns as *mut u8);
        }
        _raw_spin_unlock(lock);
        // &ns->ns == ns: ns_common is embedded at offset 0.
        ns
    }
}

/// cgroupns_put — proc_ns_operations put callback.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroupns_put(ns: *mut c_void) {
    unsafe {
        put_cgroup_ns(ns as *mut u8);
    }
}

/// cgroupns_owner — proc_ns_operations owner callback.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroupns_owner(ns: *mut c_void) -> *mut c_void {
    unsafe { core::ptr::read((ns as *mut u8).add(CGN_USER_NS_OFF) as *const *mut c_void) }
}

/// cgroupns_operations — procfs namespace operations for cgroup namespaces.
#[no_mangle]
pub static cgroupns_operations: ProcNsOperations = ProcNsOperations {
    name: c"cgroup".as_ptr() as *const u8,
    real_ns_name: core::ptr::null(),
    get: Some(cgroupns_get),
    put: Some(cgroupns_put),
    install: Some(cgroupns_install),
    owner: Some(cgroupns_owner),
    get_parent: None,
};

// EXPORT_SYMBOL(free_cgroup_ns): 16-byte record, empty license/namespace,
// then the anti-elimination reference in .discard.addressable.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_free_cgroup_ns:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad free_cgroup_ns",
    ".previous",
);

core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad free_cgroup_ns",
    ".previous",
);
