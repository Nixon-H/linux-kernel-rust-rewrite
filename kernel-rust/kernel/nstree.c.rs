// SPDX-License-Identifier: GPL-2.0-only
//! kernel/nstree.c — exact Rust transcription.
//!
//! Copyright (c) 2025 Christian Brauner <brauner@kernel.org>
//! (upstream attribution preserved).
//!
//! Config-verified compositions for this build:
//! - CONFIG_MULTIUSER unset / single-user: current_user_ns() folds to the
//!   &init_user_ns constant (object-verified: direct init_user_ns+0x100
//!   reference in the LISTNS_CURRENT_USER path).
//! - CONFIG_PROC_FS unset: nothing proc-related survives.
//! - struct ns_common layout (object-verified): __ns_ref@0 ns_type@0x40
//!   stashed@0x48 ops@0x50 inum@0x58 ns_id@0x60 __ns_ref_active@0x68
//!   ns_unified_node@0x70 (list@0x88) ns_tree_node@0x98 (list@0xb0)
//!   ns_owner_node@0xc0 (list@0xd8) ns_owner_root@0xe8 (list@0xf0);
//!   user_namespace embeds ns at +0x100.
//! - struct rb_node: parent_color@0 rb_right@8 rb_left@0x10;
//!   ns_tree_node: ns_node@0 ns_list_entry@0x18;
//!   ns_tree_root: ns_rb@0 ns_list_head@8, 16-aligned, size 0x18.
//! - seqlock: seqcount@0 spinlock@4 — write_seqlock is spin_lock+incl,
//!   write_sequnlock incl+spin_unlock, read_seqbegin/retries read +0,
//!   read_seqlock_excl is the bare spin_lock.
//! - refcount_inc_not_zero is the cmpxchg loop with the sign-check
//!   refcount_warn_saturate call; init-namespace ids (<=8) skip the
//!   refcount increment entirely (is_ns_init_id control flow).
//! - hweight32 is the alternative-patched popcnt call composition.
//! - get_user/put_user use the asm helpers' odd register conventions:
//!   __get_user_4 takes the pointer in %rax returning the value in %edx
//!   and error in %eax; __put_user_8 takes value %rax dest %rcx error %ecx.
//! - access_ok uses the runtime-constant USER_PTR_MAX movabs placeholder.
//! - copy_struct_from_user decomposition: exact-size fast path, otherwise
//!   check_zeroed_user of the tail plus -E2BIG.
//! - klistns layout: uns_ids@0 nr_ns_ids@8 last_ns_id@0x10 user_ns_id@0x18
//!   ns_type@0x20 user_ns@0x28 userns_capable@0x30.
//! - ns_id_req: size@0 spare@4 ns_id@8 ns_type@0x10 spare2@0x14
//!   user_ns_id@0x18, size 0x20.
//! - NS_ALL mask complement verified: ns_type & 0x81fdff7f must be zero.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(non_snake_case)]

use kernel::ffi::{c_int, c_long, c_ulong, c_void};

// CLONE_NEW* values.
const CLONE_NEWNS_C: c_ulong = 0x00020000;
const CLONE_NEWTIME_C: c_ulong = 0x00000080;
const CLONE_NEWCGROUP_C: c_ulong = 0x02000000;
const CLONE_NEWUTS_C: c_ulong = 0x04000000;
const CLONE_NEWIPC_C: c_ulong = 0x08000000;
const CLONE_NEWUSER_C: c_ulong = 0x10000000;
const CLONE_NEWPID_C: c_ulong = 0x20000000;
const CLONE_NEWNET_C: c_ulong = 0x40000000;

// NS_ALL for the user-facing mask check — object-verified complement.
const NS_ALL_INV_MASK_C: u32 = 0x81fdff7f;

const NS_LAST_INIT_ID_C: u64 = 8;
const LISTNS_CURRENT_USER_C: u64 = 0xffffffffffffffff;
const NS_ID_REQ_SIZE_VER0_C: usize = 32;
const PAGE_SIZE_C: usize = 0x1000;
const MAXCOUNT_C: usize = 1000000;

const EINVAL_C: c_long = 22;
const EFAULT_C: c_long = 14;
const E2BIG_C: c_long = 7;
const EOVERFLOW_C: c_long = 75;
const EOPNOTSUPP_C: c_long = 95;
const ENOENT_C: c_long = 2;

// ns_common offsets.
const NS_OPS_OFF: usize = 0x50;
const NS_TYPE_OFF: usize = 0x40;
const NS_ID_OFF: usize = 0x60;
const NS_REF_ACTIVE_OFF: usize = 0x68;
const NS_UNIFIED_NODE_OFF: usize = 0x70;
const NS_UNIFIED_LIST_OFF: usize = 0x88;
const NS_TREE_NODE_OFF: usize = 0x98;
const NS_TREE_LIST_OFF: usize = 0xb0;
const NS_OWNER_NODE_OFF: usize = 0xc0;
const NS_OWNER_LIST_OFF: usize = 0xd8;
const NS_OWNER_ROOT_OFF: usize = 0xe8;
const NS_OWNER_ROOT_LIST_OFF: usize = 0xf0;

// rb_node offsets.
const RB_RIGHT_OFF: usize = 0x8;
const RB_LEFT_OFF: usize = 0x10;

// proc_ns_operations offsets.
const OPS_PUT_OFF: usize = 0x18;
const OPS_OWNER_OFF: usize = 0x28;

// user_namespace embeds struct ns_common at +0x100.
const USER_NS_NS_OFF: usize = 0x100;

unsafe extern "C" {
    fn rb_insert_color(node: *mut c_void, root: *mut c_void);
    fn rb_erase(node: *mut c_void, root: *mut c_void);
    fn rb_prev(node: *mut c_void) -> *mut c_void;
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn refcount_warn_saturate(refcount: *mut c_void, kind: c_int);
    fn is_current_namespace(ns: *mut c_void) -> bool;
    fn may_see_all_namespaces() -> bool;
    fn __sw_hweight32(x: u32) -> u32;
    fn check_zeroed_user(from: *const c_void, size: usize) -> c_int;
    fn _copy_from_user(to: *mut c_void, from: *const c_void, n: usize) -> c_ulong;

    static init_user_ns: c_void;
}

// ---------------------------------------------------------------------------
// Inline compositions
// ---------------------------------------------------------------------------

/// rcu_read_lock().
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

// oracle emits __rcu_read_unlock as a LOCAL out-of-line function shared per-TU.
// global_asm emission without .globl — local binding, exact instruction sequence,
// no cross-object collision (composition doctrine 21).
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".type __rcu_read_unlock,@function",
    "__rcu_read_unlock:",
    "dec qword ptr gs:[rip + __preempt_count]",
    "jne 2f",
    "call preempt_schedule_thunk",
    "2:",
    "ret",
    ".size __rcu_read_unlock, .-__rcu_read_unlock",
    ".popsection",
);

extern "C" {
    fn __rcu_read_unlock();
    fn preempt_schedule_thunk();
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe { __rcu_read_unlock() }
}


/// seqlock pointers — seqcount@0, spinlock@4 of the cacheline-aligned
/// ns_tree_lock object.
#[inline(always)]
fn ns_tree_lock_seqcount() -> *mut c_void {
    unsafe extern "C" {
        #[link_name = "ns_tree_lock"]
        static NS_TREE_LOCK: c_void;
    }
    core::ptr::addr_of!(NS_TREE_LOCK) as *mut c_void
}

#[inline(always)]
fn ns_tree_lock_spinlock() -> *mut c_void {
    unsafe { (ns_tree_lock_seqcount().cast::<u8>()).add(4).cast::<c_void>() }
}

/// write_seqlock — spin_lock then seqcount increment.
#[inline(always)]
unsafe fn write_seqlock() {
    unsafe {
        _raw_spin_lock(ns_tree_lock_spinlock());
        let seq = ns_tree_lock_seqcount().cast::<u32>();
        let v = core::ptr::read_volatile(seq);
        core::ptr::write_volatile(seq, v.wrapping_add(1));
    }
}

/// write_sequnlock — seqcount increment then spin_unlock.
#[inline(always)]
unsafe fn write_sequnlock() {
    unsafe {
        let seq = ns_tree_lock_seqcount().cast::<u32>();
        let v = core::ptr::read_volatile(seq);
        core::ptr::write_volatile(seq, v.wrapping_add(1));
        _raw_spin_unlock(ns_tree_lock_spinlock());
    }
}

/// read_seqlock_excl — bare spin_lock of the seqlock spinlock.
#[inline(always)]
unsafe fn read_seqlock_excl() {
    unsafe { _raw_spin_lock(ns_tree_lock_spinlock()) }
}

/// read_sequnlock_excl.
#[inline(always)]
unsafe fn read_sequnlock_excl() {
    unsafe { _raw_spin_unlock(ns_tree_lock_spinlock()) }
}

/// read_seqbegin — spin on odd sequence with pause.
#[inline(always)]
unsafe fn read_seqbegin() -> u32 {
    unsafe {
        let seq = ns_tree_lock_seqcount().cast::<u32>();
        loop {
            let v = core::ptr::read_volatile(seq);
            if v & 1 == 0 {
                return v;
            }
            core::arch::asm!("pause", options(att_syntax, nostack));
        }
    }
}

/// read_seqretry — re-read and compare.
#[inline(always)]
unsafe fn read_seqretry(start: u32) -> bool {
    unsafe {
        let seq = ns_tree_lock_seqcount().cast::<u32>();
        core::ptr::read_volatile(seq) != start
    }
}

/// __get_user_4 — odd-convention asm helper: pointer in %rax, value out in
/// %edx, error out in %eax.
#[inline(always)]
unsafe fn get_user_4(ptr: *const c_void) -> (u32, c_int) {
    unsafe {
        let val: u64;
        let err: u64;
        core::arch::asm!(
            "call __get_user_4",
            inout("rax") ptr as u64 => err,
            out("rdx") val,
            out("rcx") _,
            out("r11") _,
            options(att_syntax),
            clobber_abi("C"),
        );
        (val as u32, err as c_int)
    }
}

/// __put_user_8 — odd-convention asm helper: value in %rax, destination in
/// %rcx, error out in %ecx.
#[inline(always)]
unsafe fn put_user_8(val: u64, ptr: *mut c_void) -> c_int {
    unsafe {
        let err: u64;
        core::arch::asm!(
            "call __put_user_8",
            inout("rax") val => _,
            inout("rcx") ptr as u64 => err,
            out("rdx") _,
            out("r11") _,
            options(att_syntax),
            clobber_abi("C"),
        );
        err as c_int
    }
}

/// access_ok — the exact upstream composition: the range computation and
/// the runtime-constant USER_PTR_MAX load with its section-pushed fixup
/// record.  runtime_const_ptr(sym) expands to the placeholder movabs plus
/// the ".long 1b - 8 - ." entry in runtime_ptr_USER_PTR_MAX.
#[inline(always)]
unsafe fn access_ok(ptr: *const c_void, len: usize) -> bool {
    unsafe {
        let mut end = len as u64;
        let overflow: u8;
        let base = ptr as u64;
        core::arch::asm!(
            "add {base}, {end}",
            "setb {ov}",
            base = in(reg) base,
            end = inout(reg) end,
            ov = out(reg_byte) overflow,
            options(att_syntax),
        );
        let user_ptr_max: u64;
        core::arch::asm!(
            "movabs $0x0123456789abcdef, {upm}",
            "1:",
            ".pushsection runtime_ptr_USER_PTR_MAX,\"a\"",
            ".long 1b - 8 - .",
            ".popsection",
            upm = out(reg) user_ptr_max,
            options(att_syntax, nostack),
        );
        !(user_ptr_max < end || overflow != 0)
    }
}

/// ns_id_cmp.
#[inline(always)]
fn ns_id_cmp(id_a: u64, id_b: u64) -> c_int {
    if id_a < id_b {
        -1
    } else if id_a > id_b {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Static comparison/lookup helpers
// ---------------------------------------------------------------------------

/// ns_cmp (upstream static) — compare by ns_tree_node id.
unsafe fn ns_cmp_impl(a: *mut c_void, b: *mut c_void) -> c_int {
    unsafe {
        // node_to_ns: rb_node - 0x98 when non-NULL.
        let conv = |n: *mut c_void| -> *mut c_void {
            if n.is_null() {
                n
            } else {
                (n.cast::<u8>()).sub(NS_TREE_NODE_OFF).cast::<c_void>()
            }
        };
        let na = conv(a);
        let nb = conv(b);
        let ida = core::ptr::read_volatile((na.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
        let idb = core::ptr::read_volatile((nb.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
        ns_id_cmp(ida, idb)
    }
}

/// ns_cmp_unified (upstream static).
unsafe fn ns_cmp_unified_impl(a: *mut c_void, b: *mut c_void) -> c_int {
    unsafe {
        let conv = |n: *mut c_void| -> *mut c_void {
            if n.is_null() {
                n
            } else {
                (n.cast::<u8>()).sub(NS_UNIFIED_NODE_OFF).cast::<c_void>()
            }
        };
        let na = conv(a);
        let nb = conv(b);
        let ida = core::ptr::read_volatile((na.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
        let idb = core::ptr::read_volatile((nb.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
        ns_id_cmp(ida, idb)
    }
}

/// ns_cmp_owner (upstream static).
unsafe fn ns_cmp_owner_impl(a: *mut c_void, b: *mut c_void) -> c_int {
    unsafe {
        let conv = |n: *mut c_void| -> *mut c_void {
            if n.is_null() {
                n
            } else {
                (n.cast::<u8>()).sub(NS_OWNER_NODE_OFF).cast::<c_void>()
            }
        };
        let na = conv(a);
        let nb = conv(b);
        let ida = core::ptr::read_volatile((na.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
        let idb = core::ptr::read_volatile((nb.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
        ns_id_cmp(ida, idb)
    }
}

/// ns_tree_from_type (upstream static).
unsafe fn ns_tree_from_type(ns_type: c_int) -> *mut c_void {
    unsafe extern "C" {
        static cgroup_ns_tree: c_void;
        static ipc_ns_tree: c_void;
        static mnt_ns_tree: c_void;
        static net_ns_tree: c_void;
        static pid_ns_tree: c_void;
        static time_ns_tree: c_void;
        static user_ns_tree: c_void;
        static uts_ns_tree: c_void;
    }
    match ns_type as c_ulong {
        x if x == CLONE_NEWCGROUP_C => core::ptr::addr_of!(cgroup_ns_tree) as *mut c_void,
        x if x == CLONE_NEWIPC_C => core::ptr::addr_of!(ipc_ns_tree) as *mut c_void,
        x if x == CLONE_NEWNS_C => core::ptr::addr_of!(mnt_ns_tree) as *mut c_void,
        x if x == CLONE_NEWNET_C => core::ptr::addr_of!(net_ns_tree) as *mut c_void,
        x if x == CLONE_NEWPID_C => core::ptr::addr_of!(pid_ns_tree) as *mut c_void,
        x if x == CLONE_NEWUSER_C => core::ptr::addr_of!(user_ns_tree) as *mut c_void,
        x if x == CLONE_NEWUTS_C => core::ptr::addr_of!(uts_ns_tree) as *mut c_void,
        x if x == CLONE_NEWTIME_C => core::ptr::addr_of!(time_ns_tree) as *mut c_void,
        _ => core::ptr::null_mut(),
    }
}

/// ns_unified_root address (file-static).
#[inline(always)]
fn ns_unified_root() -> *mut c_void {
    unsafe extern "C" {
        #[link_name = "ns_unified_root"]
        static NS_UNIFIED_ROOT: c_void;
    }
    core::ptr::addr_of!(NS_UNIFIED_ROOT) as *mut c_void
}

// ---------------------------------------------------------------------------
// Node/tree primitives
// ---------------------------------------------------------------------------

/// ns_tree_node_init - Initialize a namespace tree node.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ns_tree_node_init(node: *mut c_void) {
    unsafe {
        // RB_CLEAR_NODE: rb_parent(node) = node.
        core::ptr::write_volatile(node.cast::<*mut c_void>(), node);
        // INIT_LIST_HEAD(&node->ns_list_entry) at +0x18.
        let le = (node.cast::<u8>()).add(0x18).cast::<c_void>();
        core::ptr::write_volatile(le.cast::<*mut c_void>(), le);
        core::ptr::write_volatile((le.cast::<u8>()).add(8).cast::<*mut c_void>(), le);
    }
}

/// ns_tree_root_init - Initialize a namespace tree root.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ns_tree_root_init(root: *mut c_void) {
    unsafe {
        core::ptr::write_volatile(root.cast::<*mut c_void>(), core::ptr::null_mut());
        let lh = (root.cast::<u8>()).add(8).cast::<c_void>();
        core::ptr::write_volatile(lh.cast::<*mut c_void>(), lh);
        core::ptr::write_volatile((lh.cast::<u8>()).add(8).cast::<*mut c_void>(), lh);
    }
}

/// ns_tree_node_empty - Check if a namespace tree node is empty.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ns_tree_node_empty(node: *mut c_void) -> bool {
    unsafe { core::ptr::read_volatile(node.cast::<*mut c_void>()) == node }
}

/// list_add_rcu (upstream inline, object-visible) — validate then link in
/// the exact upstream store order.
unsafe fn list_add_rcu_impl(new: *mut c_void, head: *mut c_void) {
    unsafe {
        let next = core::ptr::read_volatile(head.cast::<*mut c_void>());
        if __list_add_valid_or_report(new, head, next) {
            core::ptr::write_volatile(new.cast::<*mut c_void>(), next);
            core::ptr::write_volatile((new.cast::<u8>()).add(8).cast::<*mut c_void>(), head);
            core::ptr::write_volatile(head.cast::<*mut c_void>(), new);
            core::ptr::write_volatile((next.cast::<u8>()).add(8).cast::<*mut c_void>(), new);
        }
    }
}

/// ns_tree_node_add - Add a node to a namespace tree.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ns_tree_node_add(
    node: *mut c_void,
    root: *mut c_void,
    cmp: *mut c_void,
) -> *mut c_void {
    unsafe {
        let cmp: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int =
            core::mem::transmute(cmp);
        // rb_find_add_rcu descent.
        let mut link = root; // &root->ns_rb.rb_node slot — rb_root is at +0.
        let mut parent: *mut c_void = core::ptr::null_mut();
        let mut cur = core::ptr::read_volatile(link.cast::<*mut c_void>());
        let mut duplicate: *mut c_void = core::ptr::null_mut();
        while !cur.is_null() {
            let c = cmp(node, cur);
            if c < 0 {
                link = (cur.cast::<u8>()).add(RB_LEFT_OFF).cast::<c_void>();
            } else if c == 0 {
                duplicate = cur;
                break;
            } else {
                link = (cur.cast::<u8>()).add(RB_RIGHT_OFF).cast::<c_void>();
            }
            parent = cur;
            cur = core::ptr::read_volatile(link.cast::<*mut c_void>());
        }

        let ret = duplicate;
        if duplicate.is_null() {
            // rb_link_node.
            core::ptr::write_volatile(node.cast::<*mut c_void>(), parent);
            core::ptr::write_volatile(
                (node.cast::<u8>()).add(RB_RIGHT_OFF).cast::<*mut c_void>(),
                core::ptr::null_mut(),
            );
            core::ptr::write_volatile(
                (node.cast::<u8>()).add(RB_LEFT_OFF).cast::<*mut c_void>(),
                core::ptr::null_mut(),
            );
            core::ptr::write_volatile(link.cast::<*mut c_void>(), node);
            rb_insert_color(node, root);
        }

        // Add to list in sorted order — unconditional in upstream source.
        let prev = rb_prev(node);
        let node_list = (node.cast::<u8>()).add(0x18).cast::<c_void>();
        if prev.is_null() {
            // No previous node, add at head.
            let head = (root.cast::<u8>()).add(8).cast::<c_void>();
            list_add_rcu_impl(node_list, head);
        } else {
            // Add after previous node — ns_node sits at ns_tree_node+0, so
            // the prev node's list entry is at prev+0x18.
            let prev_list = (prev.cast::<u8>()).add(0x18).cast::<c_void>();
            list_add_rcu_impl(node_list, prev_list);
        }

        ret
    }
}

/// ns_tree_node_del - Remove a node from a namespace tree.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ns_tree_node_del(node: *mut c_void, root: *mut c_void) {
    unsafe {
        rb_erase(node, root);
        // RB_CLEAR_NODE.
        core::ptr::write_volatile(node.cast::<*mut c_void>(), node);
        // list_bidir_del_rcu — validator-gated unlink, no poisoning.
        let entry = (node.cast::<u8>()).add(0x18).cast::<c_void>();
        if __list_del_entry_valid_or_report(entry) {
            let next = core::ptr::read_volatile(entry.cast::<*mut c_void>());
            let prev = core::ptr::read_volatile((entry.cast::<u8>()).add(8).cast::<*mut c_void>());
            core::ptr::write_volatile((next.cast::<u8>()).add(8).cast::<*mut c_void>(), prev);
            core::ptr::write_volatile(prev.cast::<*mut c_void>(), next);
        }
    }
}

// ---------------------------------------------------------------------------
// ns ref machinery
// ---------------------------------------------------------------------------

/// __refcount_add_not_zero (upstream refcount composition) — cmpxchg loop
/// with the saturation sign check.
unsafe fn refcount_inc_not_zero_ns(ns: *mut c_void) -> bool {
    unsafe {
        let refp = ns.cast::<u32>();
        let mut old = core::ptr::read_volatile(refp) as c_int;
        loop {
            if old == 0 {
                break;
            }
            let new = old.wrapping_add(1);
            let mut acc = old;
            let zf: u8;
            core::arch::asm!(
                "lock cmpxchg {new:e}, ({ptr})",
                "setz {zf}",
                new = in(reg) new,
                ptr = in(reg) refp,
                zf = out(reg_byte) zf,
                inout("eax") acc,
                options(att_syntax),
            );
            if zf != 0 {
                // success — saturation check; the pre-inc value decides the
                // return exactly as upstream.
                if (new | old) < 0 {
                    refcount_warn_saturate(ns, 0);
                }
                break;
            }
            old = acc;
        }
        old != 0
    }
}

/// __ns_ref_get — init ids skip the refcount increment.
#[inline(always)]
unsafe fn ns_ref_get(ns: *mut c_void) -> bool {
    unsafe {
        let id = core::ptr::read_volatile((ns.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
        if id <= NS_LAST_INIT_ID_C {
            return true;
        }
        refcount_inc_not_zero_ns(ns)
    }
}

/// ns_get_unless_inactive.
#[inline(always)]
unsafe fn ns_get_unless_inactive(ns: *mut c_void) -> *mut c_void {
    unsafe {
        let active = core::ptr::read_volatile((ns.cast::<u8>()).add(NS_REF_ACTIVE_OFF).cast::<c_int>());
        if active == 0 {
            return core::ptr::null_mut();
        }
        if !ns_ref_get(ns) {
            return core::ptr::null_mut();
        }
        ns
    }
}

/// ns_put (upstream static).
unsafe fn ns_put_impl(ns: *mut c_void) {
    unsafe {
        if ns.is_null() {
            return;
        }
        let ops = core::ptr::read_volatile((ns.cast::<u8>()).add(NS_OPS_OFF).cast::<*mut c_void>());
        if ops.is_null() {
            return;
        }
        let put = core::ptr::read_volatile((ops.cast::<u8>()).add(OPS_PUT_OFF).cast::<*mut c_void>());
        let f: unsafe extern "C" fn(*mut c_void) = core::mem::transmute(put);
        f(ns);
    }
}

// ---------------------------------------------------------------------------
// Tree add/remove
// ---------------------------------------------------------------------------

/// __ns_tree_add_raw.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __ns_tree_add_raw(ns: *mut c_void, ns_tree: *mut c_void) {
    unsafe {
        let ops = core::ptr::read_volatile((ns.cast::<u8>()).add(NS_OPS_OFF).cast::<*mut c_void>());

        write_seqlock();

        // Add to per-type tree and list.
        let node_tree = (ns.cast::<u8>()).add(NS_TREE_NODE_OFF).cast::<c_void>();
        ns_tree_node_add(node_tree, ns_tree, ns_cmp_impl as *mut c_void);

        // Add to unified tree and list.
        let node_unified = (ns.cast::<u8>()).add(NS_UNIFIED_NODE_OFF).cast::<c_void>();
        ns_tree_node_add(node_unified, ns_unified_root(), ns_cmp_unified_impl as *mut c_void);

        // Add to owner's tree if applicable.
        if !ops.is_null() {
            let owner_fn = core::ptr::read_volatile((ops.cast::<u8>()).add(OPS_OWNER_OFF).cast::<*mut c_void>());
            let f: unsafe extern "C" fn(*mut c_void) -> *mut c_void = core::mem::transmute(owner_fn);
            let user_ns = f(ns);
            if !user_ns.is_null() {
                // owner = &user_ns->ns at user_ns+0x100; owner root there.
                let owner_root = (user_ns.cast::<u8>()).add(USER_NS_NS_OFF + NS_OWNER_ROOT_OFF).cast::<c_void>();
                let node_owner = (ns.cast::<u8>()).add(NS_OWNER_NODE_OFF).cast::<c_void>();
                ns_tree_node_add(node_owner, owner_root, ns_cmp_owner_impl as *mut c_void);
            }
        }

        write_sequnlock();
    }
}

/// __ns_tree_remove.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __ns_tree_remove(ns: *mut c_void, ns_tree: *mut c_void) {
    unsafe {
        let ops = core::ptr::read_volatile((ns.cast::<u8>()).add(NS_OPS_OFF).cast::<*mut c_void>());

        write_seqlock();

        // Remove from per-type tree and list.
        let node_tree = (ns.cast::<u8>()).add(NS_TREE_NODE_OFF).cast::<c_void>();
        ns_tree_node_del(node_tree, ns_tree);

        // Remove from unified tree and list.
        let node_unified = (ns.cast::<u8>()).add(NS_UNIFIED_NODE_OFF).cast::<c_void>();
        ns_tree_node_del(node_unified, ns_unified_root());

        // Remove from owner's tree if applicable.
        if !ops.is_null() {
            let owner_fn = core::ptr::read_volatile((ops.cast::<u8>()).add(OPS_OWNER_OFF).cast::<*mut c_void>());
            let f: unsafe extern "C" fn(*mut c_void) -> *mut c_void = core::mem::transmute(owner_fn);
            let user_ns = f(ns);
            if !user_ns.is_null() {
                let owner_root = (user_ns.cast::<u8>()).add(USER_NS_NS_OFF + NS_OWNER_ROOT_OFF).cast::<c_void>();
                let node_owner = (ns.cast::<u8>()).add(NS_OWNER_NODE_OFF).cast::<c_void>();
                ns_tree_node_del(node_owner, owner_root);
            }
        }

        write_sequnlock();
    }
}

// ---------------------------------------------------------------------------
// Lookup machinery
// ---------------------------------------------------------------------------

/// ns_find unified descent comparison helper.
#[inline(always)]
unsafe fn rb_find_unified(root_node: *mut c_void, ns_id: u64) -> *mut c_void {
    unsafe {
        let mut node = root_node;
        while !node.is_null() {
            // ns_id at node - 0x70 + 0x60 = node - 0x10.
            let id = core::ptr::read_volatile((node.cast::<u8>()).sub(0x10).cast::<u64>());
            if ns_id < id {
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_LEFT_OFF).cast::<*mut c_void>());
            } else if ns_id > id {
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_RIGHT_OFF).cast::<*mut c_void>());
            } else {
                break;
            }
        }
        node
    }
}

/// ns_find typed descent comparison helper.
#[inline(always)]
unsafe fn rb_find_typed(root_node: *mut c_void, ns_id: u64) -> *mut c_void {
    unsafe {
        let mut node = root_node;
        while !node.is_null() {
            // ns_id at node - 0x98 + 0x60 = node - 0x38.
            let id = core::ptr::read_volatile((node.cast::<u8>()).sub(0x38).cast::<u64>());
            if ns_id < id {
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_LEFT_OFF).cast::<*mut c_void>());
            } else if ns_id > id {
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_RIGHT_OFF).cast::<*mut c_void>());
            } else {
                break;
            }
        }
        node
    }
}

/// __ns_unified_tree_lookup_rcu (upstream static).
unsafe fn ns_unified_tree_lookup_rcu(ns_id: u64) -> *mut c_void {
    unsafe {
        loop {
            let seq = read_seqbegin();
            let root = core::ptr::read_volatile(ns_unified_root().cast::<*mut c_void>());
            let node = rb_find_unified(root, ns_id);
            if !node.is_null() {
                return (node.cast::<u8>()).sub(NS_UNIFIED_NODE_OFF).cast::<c_void>();
            }
            if !read_seqretry(seq) {
                return core::ptr::null_mut();
            }
        }
    }
}

/// __ns_tree_lookup_rcu (upstream static) — oracle emits local out-of-line;
/// unique name tree-wide, no collision risk.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __ns_tree_lookup_rcu(ns_id: u64, ns_type: c_int) -> *mut c_void {
    unsafe {
        let ns_tree = ns_tree_from_type(ns_type);
        if ns_tree.is_null() {
            return core::ptr::null_mut();
        }
        loop {
            let seq = read_seqbegin();
            let root = core::ptr::read_volatile(ns_tree.cast::<*mut c_void>());
            let node = rb_find_typed(root, ns_id);
            if !node.is_null() {
                return (node.cast::<u8>()).sub(NS_TREE_NODE_OFF).cast::<c_void>();
            }
            if !read_seqretry(seq) {
                return core::ptr::null_mut();
            }
        }
    }
}

/// ns_tree_lookup_rcu.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ns_tree_lookup_rcu(ns_id: u64, ns_type: c_int) -> *mut c_void {
    unsafe {
        // RCU_LOCKDEP_WARN compiles out in this config.
        if ns_type != 0 {
            return __ns_tree_lookup_rcu(ns_id, ns_type);
        }
        ns_unified_tree_lookup_rcu(ns_id)
    }
}

/// __ns_tree_adjoined_rcu - find the next/previous namespace in the same tree.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __ns_tree_adjoined_rcu(
    ns: *mut c_void,
    ns_tree: *mut c_void,
    previous: bool,
) -> *mut c_void {
    unsafe {
        let entry = (ns.cast::<u8>()).add(NS_TREE_LIST_OFF).cast::<c_void>();
        let list = if previous {
            core::ptr::read_volatile((entry.cast::<u8>()).add(8).cast::<*mut c_void>())
        } else {
            core::ptr::read_volatile(entry.cast::<*mut c_void>())
        };
        // list_is_head against &ns_tree->ns_list_head at ns_tree+8.
        let head = (ns_tree.cast::<u8>()).add(8).cast::<c_void>();
        if list == head {
            return (-(ENOENT_C)) as *mut c_void;
        }
        (list.cast::<u8>()).sub(NS_TREE_LIST_OFF).cast::<c_void>()
    }
}

/// __ns_tree_gen_id - generate a new namespace id.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __ns_tree_gen_id(ns: *mut c_void, id: u64) -> u64 {
    unsafe extern "C" {
        #[link_name = "namespace_cookie.0"]
        static mut NAMESPACE_COOKIE: u64;
    }
    unsafe {
        let v = if id != 0 {
            id
        } else {
            // atomic64_inc_return — lock xadd composition.
            let mut one: u64 = 1;
            core::arch::asm!(
                "lock xadd {x}, ({p})",
                x = inout(reg) one,
                p = in(reg) core::ptr::addr_of_mut!(NAMESPACE_COOKIE),
                options(att_syntax),
            );
            one.wrapping_add(1)
        };
        core::ptr::write_volatile((ns.cast::<u8>()).add(NS_ID_OFF).cast::<u64>(), v);
        v
    }
}

// ---------------------------------------------------------------------------
// listns syscall machinery
// ---------------------------------------------------------------------------

/// klistns field offsets within the struct as upstream lays it out.
const KLS_UNS_IDS: usize = 0x00;
const KLS_NR_NS_IDS: usize = 0x08;
const KLS_LAST_NS_ID: usize = 0x10;
const KLS_USER_NS_ID: usize = 0x18;
const KLS_NS_TYPE: usize = 0x20;
const KLS_USER_NS: usize = 0x28;
const KLS_USERNS_CAPABLE: usize = 0x30;

#[inline(always)]
unsafe fn kls_w64(kls: *mut c_void, off: usize, v: u64) {
    unsafe { core::ptr::write_volatile((kls.cast::<u8>()).add(off).cast::<u64>(), v) }
}
#[inline(always)]
unsafe fn kls_w32(kls: *mut c_void, off: usize, v: u32) {
    unsafe { core::ptr::write_volatile((kls.cast::<u8>()).add(off).cast::<u32>(), v) }
}
#[inline(always)]
unsafe fn kls_w8(kls: *mut c_void, off: usize, v: u8) {
    unsafe { core::ptr::write_volatile((kls.cast::<u8>()).add(off), v) }
}
#[inline(always)]
unsafe fn kls_r64(kls: *mut c_void, off: usize) -> u64 {
    unsafe { core::ptr::read_volatile((kls.cast::<u8>()).add(off).cast::<u64>()) }
}
#[inline(always)]
unsafe fn kls_r32(kls: *mut c_void, off: usize) -> u32 {
    unsafe { core::ptr::read_volatile((kls.cast::<u8>()).add(off).cast::<u32>()) }
}
#[inline(always)]
unsafe fn kls_r8(kls: *mut c_void, off: usize) -> u8 {
    unsafe { core::ptr::read_volatile((kls.cast::<u8>()).add(off)) }
}

/// lookup_ns_owner_after (upstream static) — rb descent in the owner tree
/// under the locked-reader guard.
unsafe fn lookup_ns_owner_after(ns_id: u64, owner: *mut c_void) -> *mut c_void {
    unsafe {
        let mut ret: *mut c_void = core::ptr::null_mut();
        read_seqlock_excl();
        let mut node = core::ptr::read_volatile(
            (owner.cast::<u8>()).add(NS_OWNER_ROOT_OFF).cast::<*mut c_void>()
        );
        while !node.is_null() {
            // ns = node - 0xc0; its ns_id at node - 0x60.
            let id = core::ptr::read_volatile((node.cast::<u8>()).sub(0x60).cast::<u64>());
            if ns_id < id {
                ret = (node.cast::<u8>()).sub(NS_OWNER_NODE_OFF).cast::<c_void>();
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_LEFT_OFF).cast::<*mut c_void>());
            } else {
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_RIGHT_OFF).cast::<*mut c_void>());
            }
        }
        read_sequnlock_excl();
        ret
    }
}

/// lookup_ns_id (upstream static).
unsafe fn lookup_ns_id(ns_id: u64, ns_type: c_int) -> *mut c_void {
    unsafe {
        rcu_read_lock();
        let ns = ns_tree_lookup_rcu(ns_id, ns_type);
        if ns.is_null() {
            rcu_read_unlock();
            return core::ptr::null_mut();
        }
        let got = ns_get_unless_inactive(ns);
        rcu_read_unlock();
        if got.is_null() {
            return core::ptr::null_mut();
        }
        got
    }
}

/// ns_requested.
#[inline(always)]
unsafe fn ns_requested(kls: *mut c_void, ns: *mut c_void) -> bool {
    unsafe {
        let ktype = kls_r32(kls, KLS_NS_TYPE);
        ktype == 0 || (ktype & core::ptr::read_volatile((ns.cast::<u8>()).add(NS_TYPE_OFF).cast::<u32>())) != 0
    }
}

/// may_list_ns.
#[inline(always)]
unsafe fn may_list_ns(kls: *mut c_void, ns: *mut c_void) -> bool {
    unsafe {
        if kls_r64(kls, KLS_USER_NS) != 0 && kls_r8(kls, KLS_USERNS_CAPABLE) != 0 {
            return true;
        }
        if is_current_namespace(ns) {
            return true;
        }
        may_see_all_namespaces()
    }
}

/// legitimize_ns (upstream static, object-visible).
unsafe fn legitimize_ns_impl(kls: *mut c_void, candidate: *mut c_void) -> *mut c_void {
    unsafe {
        if !ns_requested(kls, candidate) {
            return core::ptr::null_mut();
        }
        if !may_list_ns(kls, candidate) {
            return core::ptr::null_mut();
        }
        ns_get_unless_inactive(candidate)
    }
}

/// do_listns_userns (upstream static).
unsafe fn do_listns_userns(kls: *mut c_void) -> c_long {
    unsafe {
        let ns_ids = kls_r64(kls, KLS_UNS_IDS) as *mut c_void;
        let mut nr_ns_ids = kls_r64(kls, KLS_NR_NS_IDS) & 0xffffffff;
        let user_ns_id = kls_r64(kls, KLS_USER_NS_ID);

        let mut ns: *mut c_void = core::ptr::null_mut();
        if user_ns_id == LISTNS_CURRENT_USER_C {
            ns = (core::ptr::addr_of!(init_user_ns) as *mut u8)
                .add(USER_NS_NS_OFF)
                .cast::<c_void>();
        } else if user_ns_id != 0 {
            ns = lookup_ns_id(user_ns_id, CLONE_NEWUSER_C as c_int);
        }
        if ns.is_null() {
            return -(EINVAL_C);
        }
        // kls->user_ns = to_user_ns(ns) = ns - 0x100.
        kls_w64(kls, KLS_USER_NS, (ns.cast::<u8>()).sub(USER_NS_NS_OFF) as u64);

        let mut ret: c_long = 0;
        // head = &to_ns_common(kls->user_ns)->ns_owner_root.ns_list_head — the
        // owner ns_common is ns itself.
        let head = (ns.cast::<u8>()).add(NS_OWNER_ROOT_LIST_OFF).cast::<c_void>();
        let capable = may_see_all_namespaces();
        kls_w8(kls, KLS_USERNS_CAPABLE, capable as u8);

        rcu_read_lock();

        let last_ns_id = kls_r64(kls, KLS_LAST_NS_ID);
        let first_ns: *mut c_void;
        if last_ns_id != 0 {
            first_ns = lookup_ns_owner_after(last_ns_id, ns);
            if first_ns.is_null() {
                rcu_read_unlock();
                return -(ENOENT_C);
            }
        } else {
            // list_entry_rcu(head->next, ..., ns_owner_node.ns_list_entry @ 0xd8).
            let first_entry = core::ptr::read_volatile(head.cast::<*mut c_void>());
            first_ns = (first_entry.cast::<u8>()).sub(NS_OWNER_LIST_OFF).cast::<c_void>();
        }

        let mut cur = first_ns;
        let mut prev: *mut c_void = core::ptr::null_mut();
        loop {
            // list head termination: &cur->ns_owner_node.ns_list_entry == head.
            let cur_entry = (cur.cast::<u8>()).add(NS_OWNER_LIST_OFF).cast::<c_void>();
            if cur_entry == head || nr_ns_ids == 0 {
                break;
            }

            let valid = legitimize_ns_impl(kls, cur);
            if valid.is_null() {
                // advance.
                let next_entry = core::ptr::read_volatile(
                    (cur.cast::<u8>()).add(NS_OWNER_LIST_OFF).cast::<*mut c_void>()
                );
                cur = (next_entry.cast::<u8>()).sub(NS_OWNER_LIST_OFF).cast::<c_void>();
                continue;
            }

            rcu_read_unlock();

            ns_put_impl(prev);
            prev = valid;

            let id = core::ptr::read_volatile((valid.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
            let dest = (ns_ids.cast::<u8>()).add((ret as usize).wrapping_mul(8));
            if put_user_8(id, dest.cast::<c_void>()) != 0 {
                ns_put_impl(prev);
                return -(EFAULT_C);
            }

            nr_ns_ids = nr_ns_ids.wrapping_sub(1);
            ret += 1;

            rcu_read_lock();

            let next_entry = core::ptr::read_volatile(
                (cur.cast::<u8>()).add(NS_OWNER_LIST_OFF).cast::<*mut c_void>()
            );
            cur = (next_entry.cast::<u8>()).sub(NS_OWNER_LIST_OFF).cast::<c_void>();
        }

        rcu_read_unlock();
        ns_put_impl(prev);
        ret
    }
}

/// lookup_ns_id_after (upstream static) — unified or typed rb descent.
unsafe fn lookup_ns_id_after(ns_id: u64, ns_type: c_int) -> *mut c_void {
    unsafe {
        let mut ret: *mut c_void = core::ptr::null_mut();
        let mut ns_tree: *mut c_void = core::ptr::null_mut();

        if ns_type != 0 {
            ns_tree = ns_tree_from_type(ns_type);
            if ns_tree.is_null() {
                return core::ptr::null_mut();
            }
        }

        read_seqlock_excl();

        let rootp = if !ns_tree.is_null() {
            ns_tree
        } else {
            ns_unified_root()
        };
        let mut node = core::ptr::read_volatile(rootp.cast::<*mut c_void>());

        while !node.is_null() {
            let (nsbase, idoff) = if ns_type != 0 {
                (NS_TREE_NODE_OFF, 0x38usize)
            } else {
                (NS_UNIFIED_NODE_OFF, 0x10usize)
            };
            let id = core::ptr::read_volatile((node.cast::<u8>()).sub(idoff).cast::<u64>());
            if ns_id < id {
                ret = (node.cast::<u8>()).sub(nsbase).cast::<c_void>();
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_LEFT_OFF).cast::<*mut c_void>());
            } else {
                node = core::ptr::read_volatile((node.cast::<u8>()).add(RB_RIGHT_OFF).cast::<*mut c_void>());
            }
        }

        read_sequnlock_excl();
        ret
    }
}

/// do_listns (upstream static).
unsafe fn do_listns(kls: *mut c_void) -> c_long {
    unsafe {
        let ns_ids = kls_r64(kls, KLS_UNS_IDS) as *mut c_void;
        let mut nr_ns_ids = kls_r64(kls, KLS_NR_NS_IDS) & 0xffffffff;

        let ktype = kls_r32(kls, KLS_NS_TYPE);
        let ns_type: c_int = if hweight32(ktype) == 1 { ktype as c_int } else { 0 };

        let mut ns_tree: *mut c_void = core::ptr::null_mut();
        if ns_type != 0 {
            ns_tree = ns_tree_from_type(ns_type);
            if ns_tree.is_null() {
                return -(EINVAL_C);
            }
        }

        let mut ret: c_long = 0;
        let head = if !ns_tree.is_null() {
            (ns_tree.cast::<u8>()).add(8).cast::<c_void>()
        } else {
            (ns_unified_root().cast::<u8>()).add(8).cast::<c_void>()
        };

        rcu_read_lock();

        let last_ns_id = kls_r64(kls, KLS_LAST_NS_ID);
        let list_off = if ns_type != 0 { NS_TREE_LIST_OFF } else { NS_UNIFIED_LIST_OFF };
        let mut cur: *mut c_void;
        if last_ns_id != 0 {
            cur = lookup_ns_id_after(last_ns_id, ns_type);
            if cur.is_null() {
                rcu_read_unlock();
                return -(ENOENT_C);
            }
        } else {
            let first_entry = core::ptr::read_volatile(head.cast::<*mut c_void>());
            cur = (first_entry.cast::<u8>()).sub(list_off).cast::<c_void>();
        }

        let mut prev: *mut c_void = core::ptr::null_mut();
        loop {
            let cur_entry = (cur.cast::<u8>()).add(list_off).cast::<c_void>();
            if cur_entry == head || nr_ns_ids == 0 {
                break;
            }

            let valid = legitimize_ns_impl(kls, cur);
            if valid.is_null() {
                let next_entry = core::ptr::read_volatile(
                    (cur.cast::<u8>()).add(list_off).cast::<*mut c_void>()
                );
                cur = (next_entry.cast::<u8>()).sub(list_off).cast::<c_void>();
                continue;
            }

            rcu_read_unlock();

            ns_put_impl(prev);
            prev = valid;

            let id = core::ptr::read_volatile((valid.cast::<u8>()).add(NS_ID_OFF).cast::<u64>());
            let dest = (ns_ids.cast::<u8>()).add((ret as usize).wrapping_mul(8));
            if put_user_8(id, dest.cast::<c_void>()) != 0 {
                ns_put_impl(prev);
                return -(EFAULT_C);
            }

            nr_ns_ids = nr_ns_ids.wrapping_sub(1);
            ret += 1;

            rcu_read_lock();

            let next_entry = core::ptr::read_volatile(
                (cur.cast::<u8>()).add(list_off).cast::<*mut c_void>()
            );
            cur = (next_entry.cast::<u8>()).sub(list_off).cast::<c_void>();
        }

        rcu_read_unlock();
        ns_put_impl(prev);
        ret
    }
}

/// hweight32 — the alternative-patched popcnt composition.  Calls route
/// through the controlled thunk that carries the altinstructions entry so
/// boot-time patching substitutes popcnt exactly as upstream.
#[inline(always)]
unsafe fn hweight32(x: u32) -> u32 {
    unsafe extern "C" {
        fn nstree_hweight32(x: u32) -> u32;
    }
    unsafe { nstree_hweight32(x) }
}

/// __x64_sys_listns — SYSCALL_DEFINE4(listns).  pt_regs argument offsets
/// object-verified: req@+0x70 ns_ids@+0x68 nr_ns_ids@+0x60 flags@+0x38.
///
/// # Safety
///
/// Syscall entry contract.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_listns(regs: *mut c_void) -> c_long {
    unsafe {
        let req = (regs.cast::<u8>()).add(0x70).cast::<c_void>() as *const c_void;
        let ns_ids = core::ptr::read_volatile((regs.cast::<u8>()).add(0x68).cast::<u64>()) as *mut c_void;
        let nr_ns_ids = core::ptr::read_volatile((regs.cast::<u8>()).add(0x60).cast::<u64>()) as usize;
        let flags = core::ptr::read_volatile((regs.cast::<u8>()).add(0x38).cast::<u32>());

        if flags != 0 {
            return -(EINVAL_C);
        }
        if nr_ns_ids > MAXCOUNT_C {
            return -(EOVERFLOW_C);
        }
        if !access_ok(ns_ids, nr_ns_ids.wrapping_mul(8)) {
            return -(EFAULT_C);
        }

        // copy_ns_id_req.
        let mut kreq = [0u8; 32];
        let kreqp = kreq.as_mut_ptr().cast::<c_void>();
        let (usize32, err) = get_user_4(req);
        if err != 0 {
            return -(EFAULT_C);
        }
        let usize = usize32 as usize;
        if usize > PAGE_SIZE_C {
            return -(E2BIG_C);
        }
        if usize < NS_ID_REQ_SIZE_VER0_C {
            return -(EINVAL_C);
        }
        // memset(kreq, 0, 32) — the array is already zeroed above.
        // copy_struct_from_user decomposition.
        if usize != NS_ID_REQ_SIZE_VER0_C {
            let excess = check_zeroed_user(
                (req.cast::<u8>()).add(0x20).cast::<c_void>(),
                usize.wrapping_sub(0x20),
            );
            if excess <= 0 {
                if excess < 0 {
                    return excess as c_long;
                }
                return -(E2BIG_C);
            }
        }
        let n = _copy_from_user(kreqp, req as *mut c_void, 0x20);
        if n != 0 {
            return -(EFAULT_C);
        }
        // kreq->spare @ +4 must be zero; ns_type mask check.
        let spare = core::ptr::read_volatile((kreqp.cast::<u8>()).add(4).cast::<u32>());
        if spare != 0 {
            return -(EINVAL_C);
        }
        let ns_type = core::ptr::read_volatile((kreqp.cast::<u8>()).add(0x10).cast::<u32>());
        if ns_type & NS_ALL_INV_MASK_C != 0 {
            return -(EOPNOTSUPP_C);
        }

        // prepare_klistns.
        let mut klsbuf = [0u8; 0x38];
        let kls = klsbuf.as_mut_ptr().cast::<c_void>();
        core::ptr::write_bytes(kls, 0, 0x38);
        let ns_id = core::ptr::read_volatile((kreqp.cast::<u8>()).add(8).cast::<u64>());
        let user_ns_id = core::ptr::read_volatile((kreqp.cast::<u8>()).add(0x18).cast::<u64>());
        kls_w64(kls, KLS_LAST_NS_ID, ns_id);
        kls_w64(kls, KLS_USER_NS_ID, user_ns_id);
        kls_w64(kls, KLS_NR_NS_IDS, nr_ns_ids as u64);
        kls_w32(kls, KLS_NS_TYPE, ns_type);
        kls_w64(kls, KLS_UNS_IDS, ns_ids as u64);

        if user_ns_id != 0 {
            do_listns_userns(kls)
        } else {
            do_listns(kls)
        }
    }
}

// ---------------------------------------------------------------------------
// Exact metadata emission: the tree root objects at stride 0x20 in the
// pristine order, namespace cookie, seqlock, exports, addressables, the
// runtime-constant pointer record, and the altinstructions entry.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    // ns_tree_lock — the cacheline-aligned seqlock, zero content.
    ".section .data..cacheline_aligned,\"aw\"",
    ".balign 64",
    ".type ns_tree_lock,@object",
    "ns_tree_lock:",
    ".zero 8",
    ".size ns_tree_lock, 8",
    ".previous",
    // .data layout — namespace_cookie then the roots in pristine order at
    // stride 0x20: time cgroup pid ipc user uts net mnt unified.
    ".section .data,\"aw\"",
    ".balign 8",
    ".type namespace_cookie.0,@object",
    "namespace_cookie.0:",
    ".quad 9",
    ".size namespace_cookie.0, 8",
    ".balign 16",
    ".globl time_ns_tree",
    ".type time_ns_tree,@object",
    "time_ns_tree:",
    ".quad 0",
    ".quad time_ns_tree+8",
    ".quad time_ns_tree+8",
    ".size time_ns_tree, 0x18",
    ".balign 16",
    ".globl cgroup_ns_tree",
    ".type cgroup_ns_tree,@object",
    "cgroup_ns_tree:",
    ".quad 0",
    ".quad cgroup_ns_tree+8",
    ".quad cgroup_ns_tree+8",
    ".size cgroup_ns_tree, 0x18",
    ".balign 16",
    ".globl pid_ns_tree",
    ".type pid_ns_tree,@object",
    "pid_ns_tree:",
    ".quad 0",
    ".quad pid_ns_tree+8",
    ".quad pid_ns_tree+8",
    ".size pid_ns_tree, 0x18",
    ".balign 16",
    ".globl ipc_ns_tree",
    ".type ipc_ns_tree,@object",
    "ipc_ns_tree:",
    ".quad 0",
    ".quad ipc_ns_tree+8",
    ".quad ipc_ns_tree+8",
    ".size ipc_ns_tree, 0x18",
    ".balign 16",
    ".globl user_ns_tree",
    ".type user_ns_tree,@object",
    "user_ns_tree:",
    ".quad 0",
    ".quad user_ns_tree+8",
    ".quad user_ns_tree+8",
    ".size user_ns_tree, 0x18",
    ".balign 16",
    ".globl uts_ns_tree",
    ".type uts_ns_tree,@object",
    "uts_ns_tree:",
    ".quad 0",
    ".quad uts_ns_tree+8",
    ".quad uts_ns_tree+8",
    ".size uts_ns_tree, 0x18",
    ".balign 16",
    ".globl net_ns_tree",
    ".type net_ns_tree,@object",
    "net_ns_tree:",
    ".quad 0",
    ".quad net_ns_tree+8",
    ".quad net_ns_tree+8",
    ".size net_ns_tree, 0x18",
    ".balign 16",
    ".globl mnt_ns_tree",
    ".type mnt_ns_tree,@object",
    "mnt_ns_tree:",
    ".quad 0",
    ".quad mnt_ns_tree+8",
    ".quad mnt_ns_tree+8",
    ".size mnt_ns_tree, 0x18",
    ".balign 16",
    ".type ns_unified_root,@object",
    "ns_unified_root:",
    ".quad 0",
    ".quad ns_unified_root+8",
    ".quad ns_unified_root+8",
    ".size ns_unified_root, 0x18",
    ".previous",
    // Export records in source order: net_ns_tree then __ns_tree_remove.
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_net_ns_tree:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad net_ns_tree",
    "__export_symbol___ns_tree_remove:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad __ns_tree_remove",
    ".previous",
    // Addressable records in reverse-unique-id order.
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable___ns_tree_remove_455:",
    ".quad __ns_tree_remove",
    "__UNIQUE_ID_addressable_net_ns_tree_453:",
    ".quad net_ns_tree",
    ".previous",
    options(att_syntax),
);

// Controlled hweight32 thunk carrying the exact alternative record:
// the 5-byte call instruction is the patch site, the 4-byte popcnt the
// replacement, feature/flags 0x97, lengths 5/4.
core::arch::global_asm!(
    ".text",
    ".type nstree_hweight32,@function",
    "nstree_hweight32:",
    "endbr64",
    "Lns_hw_orig:",
    "call __sw_hweight32",
    "ret",
    ".size nstree_hweight32, .-nstree_hweight32",
    ".previous",
    ".section .altinstructions,\"aM\",@progbits,14",
    ".long Lns_hw_orig - .",
    ".long Lns_hw_repl - .",
    ".4byte 0x97",
    ".byte 5",
    ".byte 4",
    ".previous",
    ".section .altinstr_replacement,\"ax\"",
    "Lns_hw_repl:",
    "popcnt %edi, %eax",
    ".previous",
    // The data-annotate record for the alternative replacement:
    // pc32 to the replacement label plus type 1, mergeable entsize 8.
    ".section .discard.annotate_data,\"M\",@progbits,8",
    ".long Lns_hw_repl - .",
    ".long 1",
    ".previous",
    options(att_syntax),
);

// File-local ELF aliases carrying the exact upstream static names.
core::arch::global_asm!(
    ".type ns_cmp,@function",
    ".set ns_cmp, {ns_cmp}",
    ".type ns_cmp_unified,@function",
    ".set ns_cmp_unified, {ns_cmp_unified}",
    ".type ns_cmp_owner,@function",
    ".set ns_cmp_owner, {ns_cmp_owner}",
    ".type ns_tree_from_type,@function",
    ".set ns_tree_from_type, {from_type}",
    ".type ns_put,@function",
    ".set ns_put, {ns_put}",
    ".type list_add_rcu,@function",
    ".set list_add_rcu, {list_add_rcu}",
    ".type legitimize_ns,@function",
    ".set legitimize_ns, {legitimize}",
    ns_cmp = sym ns_cmp_impl,
    ns_cmp_unified = sym ns_cmp_unified_impl,
    ns_cmp_owner = sym ns_cmp_owner_impl,
    from_type = sym ns_tree_from_type,
    ns_put = sym ns_put_impl,
    list_add_rcu = sym list_add_rcu_impl,
    legitimize = sym legitimize_ns_impl,
    options(att_syntax),
);
