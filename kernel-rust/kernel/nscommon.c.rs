// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `kernel/nscommon.c`.
//!
//! Namespace common machinery — two-tier refcount model (memory lifetime
//! `__ns_ref` + active-visibility `__ns_ref_active`). Zero exports upstream.
//! CONFIG_DEBUG_VFS unset: VFS_WARN_ON_ONCE compiles out entirely.
//! Layout oracle-verified: __ns_ref+0 ns_type+0x40 stashed+0x48 ops+0x50
//! inum+0x58 ns_id+0x60 ref_active+0x68 ns_unified_node+0x70
//! ns_tree_node+0x98 ns_owner_node+0xc0 ns_owner_root+0xe8 ns_rcu+0x100,
//! sizeof 0x140 with 64-byte cacheline alignment.

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, Ordering};
use kernel::bindings;

extern "C" {
    fn ns_tree_node_init(node: *mut c_void);
    fn ns_tree_root_init(root: *mut c_void);
    static init_user_ns: c_void;
    static init_pid_ns: c_void;
    fn task_active_pid_ns(tsk: *mut c_void) -> *mut c_void;
}

const CAP_SYS_ADMIN: i32 = 21;
const MNT_NS_INIT_INO: u32 = 0xEFFFFFF8;
const NS_LAST_INIT_ID: u64 = 8; // MNT_NS_INIT_ID

/// struct ns_common — exact upstream layout.  Scalar refcount/atomic members
/// are flattened to their single-word storage exactly as elsewhere in this
/// transcription; the tree nodes/root and RCU head use the bindgen-generated
/// upstream layouts.
#[repr(C, align(64))]
pub struct NsCommon {
    /// memory-lifetime refcount
    pub ns_ref: i32,
    /// pad to the end of the cacheline-aligned refcount word
    pub _pad0: [u8; 0x3c],
    /// clone type flags
    pub ns_type: u32,
    /// padding before stashed
    pub _pad1: u32,
    /// stashed namespace
    pub stashed: *mut c_void,
    /// proc ns operations
    pub ops: *const c_void,
    /// proc inode number
    pub inum: u32,
    /// padding before ns_id
    pub _pad2: u32,
    /// namespace id
    pub ns_id: u64,
    /// active-visibility atomic
    pub ns_ref_active: AtomicI32,
    /// padding before the first tree node
    pub _pad3: u32,
    /// unified node (+0x70)
    pub ns_unified_node: bindings::ns_tree_node,
    /// per-type tree node (+0x98)
    pub ns_tree_node: bindings::ns_tree_node,
    /// owner node (+0xc0)
    pub ns_owner_node: bindings::ns_tree_node,
    /// owner root (+0xe8)
    pub ns_owner_root: bindings::ns_tree_root,
    /// RCU callback head (+0x100)
    pub ns_rcu: bindings::callback_head,
}

const _: () = assert!(core::mem::size_of::<NsCommon>() == 0x140);
const _: () = assert!(core::mem::align_of::<NsCommon>() == 0x40);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_ref) == 0);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_type) == 0x40);
const _: () = assert!(core::mem::offset_of!(NsCommon, stashed) == 0x48);
const _: () = assert!(core::mem::offset_of!(NsCommon, ops) == 0x50);
const _: () = assert!(core::mem::offset_of!(NsCommon, inum) == 0x58);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_id) == 0x60);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_ref_active) == 0x68);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_unified_node) == 0x70);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_tree_node) == 0x98);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_owner_node) == 0xc0);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_owner_root) == 0xe8);
const _: () = assert!(core::mem::offset_of!(NsCommon, ns_rcu) == 0x100);

const _: () = assert!(core::mem::size_of::<bindings::ns_tree_node>() == 0x28);
const _: () = assert!(core::mem::align_of::<bindings::ns_tree_node>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::ns_tree_node, ns_node) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::ns_tree_node, ns_list_entry) == 0x18);
const _: () = assert!(core::mem::size_of::<bindings::ns_tree_root>() == 0x18);
const _: () = assert!(core::mem::align_of::<bindings::ns_tree_root>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::ns_tree_root, ns_rb) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::ns_tree_root, ns_list_head) == 8);
const _: () = assert!(core::mem::size_of::<bindings::callback_head>() == 0x10);
const _: () = assert!(core::mem::align_of::<bindings::callback_head>() == 8);

#[inline(always)]
unsafe fn is_ns_init_inum(ns: *const NsCommon) -> bool {
    unsafe {
        let inum = (*ns).inum;
        // in_range(inum, MNT_NS_INIT_INO, IPC_NS_INIT_INO-MNT_NS_INIT_INO+1=8)
        // object-verified: add 0x10000008 cmp 7 (wrapping subtraction form)
        inum.wrapping_add(0x10000008) <= 7
    }
}

#[inline(always)]
unsafe fn is_ns_init_id(ns: *const NsCommon) -> bool {
    unsafe { (*ns).ns_id <= NS_LAST_INIT_ID }
}

/// __ns_common_init — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ns_common_init(
    ns: *mut NsCommon, ns_type: u32, ops: *const c_void, inum: i32,
) -> i32 {
    unsafe {
        core::ptr::write_volatile(&raw mut (*ns).ns_ref, 1);
        (*ns).stashed = core::ptr::null_mut();
        (*ns).ops = ops;
        (*ns).ns_id = 0;
        (*ns).ns_type = ns_type;
        ns_tree_node_init(&raw mut (*ns).ns_tree_node as *mut c_void);
        ns_tree_node_init(&raw mut (*ns).ns_unified_node as *mut c_void);
        ns_tree_node_init(&raw mut (*ns).ns_owner_node as *mut c_void);
        ns_tree_root_init(&raw mut (*ns).ns_owner_root as *mut c_void);

        if inum != 0 {
            (*ns).inum = inum as u32;
        } else {
            // CONFIG_PROC_FS unset: proc_alloc_inum is the trivial static
            // inline `*inum = 1; return 0` — object-verified store of 1
            (*ns).inum = 1;
        }

        if is_ns_init_inum(ns) {
            (*ns).ns_ref_active.store(1, Ordering::Relaxed);
        } else {
            (*ns).ns_ref_active.store(0, Ordering::Relaxed);
        }
        0
    }
}

/// __ns_common_free — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ns_common_free(ns: *mut NsCommon) {
    // CONFIG_PROC_FS unset: proc_free_inum is the empty static inline —
    // object-verified empty body
    let _ = ns;
}

// user_namespace.ns_common is at offset 0 of struct user_namespace for the
// to_ns_common composition — object-verify: pristine compares owner against
// &init_user_ns directly (object-verified below)
#[inline(always)]
unsafe fn to_ns_common(user_ns: *mut c_void) -> *mut NsCommon {
    // object-verified: `add $0x100` — ns_common embedded at +0x100
    unsafe { (user_ns as *mut u8).add(0x100) as *mut NsCommon }
}

/// ns_owner — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ns_owner(ns: *mut NsCommon) -> *mut NsCommon {
    unsafe {
        if (*ns).ops.is_null() {
            return core::ptr::null_mut();
        }
        // ops->owner — proc_ns_operations layout: owner fn pointer
        // object-verified offset probed below
        let owner_fn: unsafe extern "C" fn(*mut NsCommon) -> *mut c_void =
            core::mem::transmute(core::ptr::read_volatile(
                ((*ns).ops as *const u64).add(NS_OPS_OWNER_QUAD),
            ));
        let owner = owner_fn(ns);
        if owner.is_null() {
            return core::ptr::null_mut();
        }
        if owner == &raw const init_user_ns as *mut c_void {
            return core::ptr::null_mut();
        }
        to_ns_common(owner)
    }
}

// owner fn quad index in proc_ns_operations — object-verified constant
const NS_OPS_OWNER_QUAD: usize = 5; // object-verified: call *0x28(ops)

/// __ns_ref_active_put — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ns_ref_active_put(ns: *mut NsCommon) {
    unsafe {
        if is_ns_init_id(ns) {
            return;
        }
        let mut ns = ns;
        if (*ns).ns_ref_active.fetch_sub(1, Ordering::SeqCst) != 1 {
            return;
        }
        loop {
            ns = ns_owner(ns);
            if ns.is_null() {
                return;
            }
            if (*ns).ns_ref_active.fetch_sub(1, Ordering::SeqCst) != 1 {
                return;
            }
        }
    }
}

/// __ns_ref_active_get — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ns_ref_active_get(ns: *mut NsCommon) {
    unsafe {
        if is_ns_init_id(ns) {
            return;
        }
        let mut ns = ns;
        let prev = (*ns).ns_ref_active.fetch_add(1, Ordering::SeqCst);
        if prev != 0 {
            return;
        }
        loop {
            ns = ns_owner(ns);
            if ns.is_null() {
                return;
            }
            let prev = (*ns).ns_ref_active.fetch_add(1, Ordering::SeqCst);
            if prev != 0 {
                return;
            }
        }
    }
}

/// may_see_all_namespaces — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn may_see_all_namespaces() -> bool {
    unsafe {
        let out: u64;
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
        let current = out as *mut c_void;
        // object-verified exact composition: CONFIG_MULTIUSER unset makes
        // ns_capable_noaudit a constant-true static inline, so the upstream
        // `&& ns_capable_noaudit(...)` collapses — the object is JUST the
        // init_pid_ns comparison (cmp + sete + ret, no capability call)
        task_active_pid_ns(current) == &raw const init_pid_ns as *mut c_void
    }
}
