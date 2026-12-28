// SPDX-License-Identifier: GPL-2.0-only
//! kernel/nsproxy.c — exact Rust transcription.
//!
//! Object-verified configuration resolutions for Linux 7.3.7:
//! - CONFIG_MULTIUSER unset makes every capability test constant-true and
//!   CONFIG_NAMESPACES consequently absent. UTS/IPC/PID/NET/TIME namespace
//!   copy helpers are their compiled error-or-share inline forms; their put
//!   helpers evaporate. Only mount and cgroup namespaces have extern copy or
//!   teardown operations in this object.
//! - CONFIG_TIME_NS absent makes get_time_ns() return NULL and
//!   timens_on_fork()/timens_commit() empty. CONFIG_SYSVIPC and
//!   CONFIG_POSIX_MQUEUE are absent; only the CLONE_SYSVSEM flag rejection
//!   remains in copy_namespaces().
//! - CONFIG_BUG and CONFIG_DEBUG_VFS are unset, so WARN/VFS_WARN bodies
//!   evaporate while their surrounding control flow remains.
//! - current is the banked `%gs:const_current_task` composition;
//!   rcu_read_lock/unlock are the banked `%gs:__preempt_count` compositions.
//! - Layout immediates verified against the pristine object: nsproxy fields
//!   at 0x00..0x40 (size 0x48), task nsproxy 0x5c8, fs 0x5b8, real_cred
//!   0x588, cred 0x590, cred user_ns 0x60, task lock 0x640, user_namespace
//!   embedded ns_common 0x100, ns_common ns_id 0x60, inode i_private 0x1f0,
//!   proc_ns_operations install 0x20.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(non_snake_case)]
#![allow(dead_code)]

use core::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use kernel::bindings;

unsafe extern "C" {
    fn kmem_cache_alloc_noprof(cache: *mut c_void, flags: u32) -> *mut c_void;
    fn kmem_cache_free(cache: *mut c_void, ptr: *mut c_void);
    fn __kmem_cache_create_args(
        name: *const u8,
        object_size: u32,
        args: *const c_void,
        flags: u32,
    ) -> *mut c_void;
    fn copy_mnt_ns(
        flags: u64,
        ns: *mut c_void,
        user_ns: *mut c_void,
        new_fs: *mut c_void,
    ) -> *mut c_void;
    fn put_mnt_ns(ns: *mut c_void);
    fn copy_cgroup_ns(
        flags: u64,
        user_ns: *mut c_void,
        old_ns: *mut c_void,
    ) -> *mut c_void;
    fn free_cgroup_ns(ns: *mut c_void);
    fn free_fs_struct(fs: *mut c_void);
    fn copy_fs_struct(fs: *mut c_void) -> *mut c_void;
    fn nsproxy_ns_active_get(ns: *mut bindings::nsproxy);
    fn nsproxy_ns_active_put(ns: *mut bindings::nsproxy);
    fn __ns_ref_active_get(ns: *mut c_void);
    fn __ns_ref_active_put(ns: *mut c_void);
    fn refcount_warn_saturate(refcount: *mut i32, kind: i32);
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn __put_cred(cred: *mut c_void);
    fn prepare_creds() -> *mut bindings::cred;
    fn fdget(fd: c_int) -> u64;
    fn fput(file: *mut c_void);
    fn proc_ns_file(file: *mut c_void) -> bool;
    fn pidfd_pid(file: *mut c_void) -> *mut c_void;
    fn pid_task(pid: *mut c_void, type_: c_int) -> *mut bindings::task_struct;
    fn ptrace_may_access(task: *mut bindings::task_struct, mode: c_uint) -> bool;
    fn from_mnt_ns(ns: *mut c_void) -> *mut c_void;
    fn set_fs_root(fs: *mut c_void, path: *mut c_void);
    fn set_fs_pwd(fs: *mut c_void, path: *mut c_void);
    fn perf_event_namespaces(task: *mut bindings::task_struct);

    static init_user_ns: u8;

    // File-local storage/string labels emitted by the assembly blobs below.
    static nsproxy_cachep: u8;
    static nsproxy_cache_name: u8;
}

const GFP_KERNEL: u32 = 0xcc0;
const SLAB_PANIC_FLAGS: u32 = 0x100;
const NSPROXY_SIZE: u32 = 0x48;

const ENOMEM: c_long = 12;
const EPERM: c_long = 1;
const ESRCH: c_long = 3;
const EBADF: c_long = 9;
const EINVAL: c_long = 22;

const CLONE_NEWTIME: u64 = 0x0000_0080;
const CLONE_VM: u64 = 0x0000_0100;
const CLONE_NEWNS: u64 = 0x0002_0000;
const CLONE_SYSVSEM: u64 = 0x0004_0000;
const UNSHARE_EMPTY_MNTNS: u64 = 0x0010_0000;
const CLONE_NEWCGROUP: u64 = 0x0200_0000;
const CLONE_NEWUTS: u64 = 0x0400_0000;
const CLONE_NEWIPC: u64 = 0x0800_0000;
const CLONE_NEWUSER: u64 = 0x1000_0000;
const CLONE_NEWPID: u64 = 0x2000_0000;
const CLONE_NEWNET: u64 = 0x4000_0000;
const CLONE_EMPTY_MNTNS: u64 = 1_u64 << 37;
const CLONE_NS_ALL: u64 = CLONE_NEWNS
    | CLONE_NEWCGROUP
    | CLONE_NEWUTS
    | CLONE_NEWIPC
    | CLONE_NEWUSER
    | CLONE_NEWPID
    | CLONE_NEWNET
    | CLONE_NEWTIME;
const CLONE_NS_ALL_NOUSER: u64 = CLONE_NS_ALL & !CLONE_NEWUSER;
const CONFIG_DISABLED_NS_FLAGS: u64 = CLONE_NEWUTS
    | CLONE_NEWIPC
    | CLONE_NEWUSER
    | CLONE_NEWPID
    | CLONE_NEWNET
    | CLONE_NEWTIME;

const PIDTYPE_PID: c_int = 0;
const PTRACE_MODE_READ_REALCREDS: c_uint = 0x11;
const NS_LAST_INIT_ID: u64 = 8;
const NS_COMMON_ID_OFFSET: usize = 0x60;
const USER_NS_COMMON_OFFSET: usize = 0x100;
const FILE_INODE_OFFSET: usize = 0x20;
const INODE_PRIVATE_OFFSET: usize = 0x1f0;
const PROC_NS_OPS_INSTALL_OFFSET: usize = 0x20;

#[repr(C)]
struct Nsset {
    flags: c_uint,
    nsproxy: *mut bindings::nsproxy,
    fs: *mut c_void,
    cred: *const bindings::cred,
}

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// rcu_read_lock(): preempt-count increment in this configuration.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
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

/// refcount_dec_and_test composition. REFCOUNT_SUB_UAF is kind 3.
#[inline(always)]
unsafe fn refcount_dec_and_test(refc: *mut i32) -> bool {
    let mut old: i32 = -1;
    unsafe {
        core::arch::asm!(
            "lock xadd [{1}], {0:e}",
            inout(reg) old,
            in(reg) refc,
        );
    }
    if old == 1 {
        return true;
    }
    if old <= 0 || old.wrapping_sub(1) < 0 {
        unsafe { refcount_warn_saturate(refc, 3) };
    }
    false
}

/// put_cred's atomic_long_sub_and_test usage decrement.
#[inline(always)]
unsafe fn atomic_long_sub_and_test_one(ptr: *mut u64) -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "lock subq $1, ({ptr})",
            "setz {zf}",
            ptr = in(reg) ptr,
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

#[inline(always)]
fn err_ptr(err: c_long) -> *mut c_void {
    err as usize as *mut c_void
}

#[inline(always)]
fn is_err_ptr(ptr: *const c_void) -> bool {
    (ptr as usize) > 0xffff_ffff_ffff_f000usize
}

#[inline(always)]
fn ptr_err(ptr: *const c_void) -> c_long {
    ptr as usize as isize as c_long
}

/// CONFIG_UTS_NS-off copy_utsname inline form.
#[inline(always)]
fn copy_utsname_off(flags: u64, old_ns: *mut c_void) -> *mut c_void {
    if flags & CLONE_NEWUTS != 0 {
        err_ptr(-EINVAL)
    } else {
        old_ns
    }
}

/// CONFIG_IPC_NS-off copy_ipcs inline form.
#[inline(always)]
fn copy_ipcs_off(flags: u64, old_ns: *mut c_void) -> *mut c_void {
    if flags & CLONE_NEWIPC != 0 {
        err_ptr(-EINVAL)
    } else {
        old_ns
    }
}

/// CONFIG_PID_NS-off copy_pid_ns inline form.
#[inline(always)]
fn copy_pid_ns_off(flags: u64, old_ns: *mut c_void) -> *mut c_void {
    if flags & CLONE_NEWPID != 0 {
        err_ptr(-EINVAL)
    } else {
        old_ns
    }
}

/// CONFIG_NET_NS-off copy_net_ns inline form.
#[inline(always)]
fn copy_net_ns_off(flags: u64, old_ns: *mut c_void) -> *mut c_void {
    if flags & CLONE_NEWNET != 0 {
        err_ptr(-EINVAL)
    } else {
        old_ns
    }
}

/// CONFIG_TIME_NS-off copy_time_ns inline form.
#[inline(always)]
fn copy_time_ns_off(flags: u64, old_ns: *mut c_void) -> *mut c_void {
    if flags & CLONE_NEWTIME != 0 {
        err_ptr(-EINVAL)
    } else {
        old_ns
    }
}

/// put_cgroup_ns inline composition. Initial namespace IDs are never put;
/// otherwise this is a saturated namespace refcount decrement.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_cgroup_ns(ns: *mut c_void) {
    if ns.is_null() {
        return;
    }
    let ns_id = unsafe { core::ptr::read((ns as *const u8).add(NS_COMMON_ID_OFFSET) as *const u64) };
    if ns_id <= NS_LAST_INIT_ID {
        return;
    }
    if unsafe { refcount_dec_and_test(ns as *mut i32) } {
        unsafe { free_cgroup_ns(ns) };
    }
}

#[inline(always)]
unsafe fn get_nsproxy(ns: *mut bindings::nsproxy) {
    unsafe { refcount_inc_saturated(ns as *mut i32) };
}

#[inline(always)]
unsafe fn put_cred_inline(cred: *const bindings::cred) {
    if !cred.is_null() && unsafe { atomic_long_sub_and_test_one(cred as *mut u64) } {
        unsafe { __put_cred(cred as *mut c_void) };
    }
}

/// create_nsproxy — cache allocation plus refcount initialization.
#[inline(always)]
unsafe fn create_nsproxy() -> *mut bindings::nsproxy {
    let cache = unsafe { core::ptr::read(&raw const nsproxy_cachep as *const *mut c_void) };
    let ns = unsafe { kmem_cache_alloc_noprof(cache, GFP_KERNEL) as *mut bindings::nsproxy };
    if !ns.is_null() {
        unsafe { core::ptr::write(ns as *mut i32, 1) };
    }
    ns
}

/// nsproxy_free with all config-disabled namespace put helpers evaporated.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn nsproxy_free(ns: *mut bindings::nsproxy) {
    unsafe {
        put_mnt_ns((*ns).mnt_ns as *mut c_void);
        put_cgroup_ns((*ns).cgroup_ns as *mut c_void);
        let cache = core::ptr::read(&raw const nsproxy_cachep as *const *mut c_void);
        kmem_cache_free(cache, ns as *mut c_void);
    }
}

/// Deactivate then free an nsproxy.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn deactivate_nsproxy(ns: *mut bindings::nsproxy) {
    unsafe {
        nsproxy_ns_active_put(ns);
        nsproxy_free(ns);
    }
}

#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_nsproxy(ns: *mut bindings::nsproxy) {
    if unsafe { refcount_dec_and_test(ns as *mut i32) } {
        unsafe { deactivate_nsproxy(ns) };
    }
}

/// create_new_namespaces — exact config-resolved copy/error cascade.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn create_new_namespaces(
    flags: u64,
    tsk: *mut bindings::task_struct,
    user_ns: *mut c_void,
    new_fs: *mut c_void,
) -> *mut bindings::nsproxy {
    let new_nsp = unsafe { create_nsproxy() };
    if new_nsp.is_null() {
        return err_ptr(-ENOMEM) as *mut bindings::nsproxy;
    }

    let mut err: c_long = 0;
    let mut mnt_created = false;
    let mut cgroup_created = false;
    let mut failed = false;

    unsafe {
        let old_nsp = (*tsk).nsproxy;

        let mnt = copy_mnt_ns(
            flags,
            (*old_nsp).mnt_ns as *mut c_void,
            user_ns,
            new_fs,
        );
        (*new_nsp).mnt_ns = mnt as *mut bindings::mnt_namespace;
        if is_err_ptr(mnt) {
            err = ptr_err(mnt);
            failed = true;
        } else {
            mnt_created = true;
        }

        if !failed {
            let uts = copy_utsname_off(flags, (*old_nsp).uts_ns as *mut c_void);
            (*new_nsp).uts_ns = uts as *mut bindings::uts_namespace;
            if is_err_ptr(uts) {
                err = ptr_err(uts);
                failed = true;
            }
        }

        if !failed {
            let ipc = copy_ipcs_off(flags, (*old_nsp).ipc_ns as *mut c_void);
            (*new_nsp).ipc_ns = ipc as *mut bindings::ipc_namespace;
            if is_err_ptr(ipc) {
                err = ptr_err(ipc);
                failed = true;
            }
        }

        if !failed {
            let pid = copy_pid_ns_off(flags, (*old_nsp).pid_ns_for_children as *mut c_void);
            (*new_nsp).pid_ns_for_children = pid as *mut bindings::pid_namespace;
            if is_err_ptr(pid) {
                err = ptr_err(pid);
                failed = true;
            }
        }

        if !failed {
            let cg = copy_cgroup_ns(flags, user_ns, (*old_nsp).cgroup_ns as *mut c_void);
            (*new_nsp).cgroup_ns = cg as *mut bindings::cgroup_namespace;
            if is_err_ptr(cg) {
                err = ptr_err(cg);
                failed = true;
            } else {
                cgroup_created = true;
            }
        }

        if !failed {
            let net = copy_net_ns_off(flags, (*old_nsp).net_ns as *mut c_void);
            (*new_nsp).net_ns = net as *mut bindings::net;
            if is_err_ptr(net) {
                err = ptr_err(net);
                failed = true;
            }
        }

        if !failed {
            let time_child = copy_time_ns_off(flags, (*old_nsp).time_ns_for_children as *mut c_void);
            (*new_nsp).time_ns_for_children =
                time_child as *mut bindings::time_namespace;
            if is_err_ptr(time_child) {
                err = ptr_err(time_child);
                failed = true;
            } else {
                // CONFIG_TIME_NS-off get_time_ns() is the constant NULL.
                (*new_nsp).time_ns = core::ptr::null_mut();
            }
        }

        if !failed {
            return new_nsp;
        }

        if cgroup_created {
            put_cgroup_ns((*new_nsp).cgroup_ns as *mut c_void);
        }
        if mnt_created {
            put_mnt_ns((*new_nsp).mnt_ns as *mut c_void);
        }
        let cache = core::ptr::read(&raw const nsproxy_cachep as *const *mut c_void);
        kmem_cache_free(cache, new_nsp as *mut c_void);
    }

    err_ptr(err) as *mut bindings::nsproxy
}

/// copy_namespaces — clone-time namespace copy/share decision.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn copy_namespaces(
    flags: u64,
    tsk: *mut bindings::task_struct,
) -> c_int {
    unsafe {
        let old_ns = (*tsk).nsproxy;
        rcu_read_lock();
        let user_ns = (**(&raw const (*tsk).real_cred)).user_ns as *mut c_void;
        rcu_read_unlock();

        if flags & CLONE_NS_ALL_NOUSER == 0 {
            if flags & CLONE_VM != 0
                || (*old_ns).time_ns_for_children == (*old_ns).time_ns
            {
                get_nsproxy(old_ns);
                return 0;
            }
        }
        // ns_capable() is constant-true with CONFIG_MULTIUSER unset.

        if flags & (CLONE_NEWIPC | CLONE_SYSVSEM) == CLONE_NEWIPC | CLONE_SYSVSEM {
            return -EINVAL as c_int;
        }

        let new_ns = create_new_namespaces(flags, tsk, user_ns, (*tsk).fs as *mut c_void);
        if is_err_ptr(new_ns as *const c_void) {
            return ptr_err(new_ns as *const c_void) as c_int;
        }

        // timens_on_fork() evaporates with CONFIG_TIME_NS unset.
        nsproxy_ns_active_get(new_ns);
        (*tsk).nsproxy = new_ns;
        0
    }
}

/// unshare_nsproxy_namespaces — unshare-time create operation.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn unshare_nsproxy_namespaces(
    unshare_flags: c_ulong,
    new_nsp: *mut *mut bindings::nsproxy,
    new_cred: *mut bindings::cred,
    new_fs: *mut c_void,
) -> c_int {
    let mut flags = unshare_flags as u64;
    if flags & CLONE_NS_ALL_NOUSER == 0 {
        return 0;
    }

    unsafe {
        let user_ns = if new_cred.is_null() {
            &raw const init_user_ns as *mut c_void
        } else {
            (*new_cred).user_ns as *mut c_void
        };
        // ns_capable() is constant-true with CONFIG_MULTIUSER unset.

        if flags & UNSHARE_EMPTY_MNTNS != 0 {
            flags &= !UNSHARE_EMPTY_MNTNS;
            flags |= CLONE_EMPTY_MNTNS;
        }

        let me = get_current();
        let fs = if new_fs.is_null() {
            (*me).fs as *mut c_void
        } else {
            new_fs
        };
        let ns = create_new_namespaces(flags, me, user_ns, fs);
        *new_nsp = ns;
        if is_err_ptr(ns as *const c_void) {
            ptr_err(ns as *const c_void) as c_int
        } else {
            0
        }
    }
}

/// switch_task_namespaces — active-ref, locked pointer swap, old-ref drop.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn switch_task_namespaces(
    p: *mut bindings::task_struct,
    new: *mut bindings::nsproxy,
) {
    unsafe {
        // might_sleep() evaporates in this configuration.
        if !new.is_null() {
            nsproxy_ns_active_get(new);
        }

        let lock = core::ptr::addr_of_mut!((*p).alloc_lock) as *mut c_void;
        _raw_spin_lock(lock);
        let ns = (*p).nsproxy;
        (*p).nsproxy = new;
        _raw_spin_unlock(lock);

        if !ns.is_null() {
            put_nsproxy(ns);
        }
    }
}

/// exit_nsproxy_namespaces.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn exit_nsproxy_namespaces(p: *mut bindings::task_struct) {
    unsafe { switch_task_namespaces(p, core::ptr::null_mut()) };
}

/// switch_cred_namespaces — active refs for the embedded user namespaces.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn switch_cred_namespaces(
    old: *const bindings::cred,
    new: *const bindings::cred,
) {
    unsafe {
        let new_user_ns = (*new).user_ns as *mut u8;
        if !new_user_ns.is_null() {
            __ns_ref_active_get(new_user_ns.add(USER_NS_COMMON_OFFSET) as *mut c_void);
        }
        let old_user_ns = (*old).user_ns as *mut u8;
        if !old_user_ns.is_null() {
            __ns_ref_active_put(old_user_ns.add(USER_NS_COMMON_OFFSET) as *mut c_void);
        }
    }
}

/// get_cred_namespaces.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn get_cred_namespaces(tsk: *mut bindings::task_struct) {
    unsafe {
        let user_ns = (*(*tsk).real_cred).user_ns as *mut u8;
        if !user_ns.is_null() {
            __ns_ref_active_get(user_ns.add(USER_NS_COMMON_OFFSET) as *mut c_void);
        }
    }
}

/// exit_cred_namespaces.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn exit_cred_namespaces(tsk: *mut bindings::task_struct) {
    unsafe {
        let user_ns = (*(*tsk).real_cred).user_ns as *mut u8;
        if !user_ns.is_null() {
            __ns_ref_active_put(user_ns.add(USER_NS_COMMON_OFFSET) as *mut c_void);
        }
    }
}

/// exec_task_namespaces — adopt pending time namespace state when needed.
///
/// # Safety
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn exec_task_namespaces() -> c_int {
    unsafe {
        let tsk = get_current();
        let nsp = (*tsk).nsproxy;
        if (*nsp).time_ns_for_children == (*nsp).time_ns {
            return 0;
        }

        let new = create_new_namespaces(
            0,
            tsk,
            &raw const init_user_ns as *mut c_void,
            (*tsk).fs as *mut c_void,
        );
        if is_err_ptr(new as *const c_void) {
            return ptr_err(new as *const c_void) as c_int;
        }
        // timens_on_fork() evaporates with CONFIG_TIME_NS unset.
        switch_task_namespaces(tsk, new);
        0
    }
}

fn check_setns_flags(flags: c_ulong) -> c_int {
    if flags == 0 || flags & !(CLONE_NS_ALL as c_ulong) != 0 {
        return -EINVAL as c_int;
    }
    if flags & (CONFIG_DISABLED_NS_FLAGS as c_ulong) != 0 {
        return -EINVAL as c_int;
    }
    0
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_nsset(nsset: *mut Nsset) {
    unsafe {
        let flags = (*nsset).flags as u64;
        if flags & CLONE_NEWUSER != 0 {
            put_cred_inline((*nsset).cred);
        }
        let fs = (*nsset).fs;
        if !fs.is_null()
            && flags & CLONE_NEWNS != 0
            && flags & !CLONE_NEWNS != 0
        {
            free_fs_struct(fs);
        }
        if !(*nsset).nsproxy.is_null() {
            nsproxy_free((*nsset).nsproxy);
        }
    }
}

unsafe fn prepare_nsset(flags: c_uint, nsset: *mut Nsset) -> c_int {
    unsafe {
        let me = get_current();
        (*nsset).flags = flags;
        (*nsset).nsproxy = create_new_namespaces(
            0,
            me,
            &raw const init_user_ns as *mut c_void,
            (*me).fs as *mut c_void,
        );
        if is_err_ptr((*nsset).nsproxy as *const c_void) {
            return ptr_err((*nsset).nsproxy as *const c_void) as c_int;
        }

        if (flags as u64) & CLONE_NEWUSER != 0 {
            (*nsset).cred = prepare_creds();
        } else {
            (*nsset).cred = (*me).cred;
        }
        if (*nsset).cred.is_null() {
            put_nsset(nsset);
            return -ENOMEM as c_int;
        }

        if flags as u64 == CLONE_NEWNS {
            (*nsset).fs = (*me).fs as *mut c_void;
        } else if (flags as u64) & CLONE_NEWNS != 0 {
            (*nsset).fs = copy_fs_struct((*me).fs as *mut c_void);
            if (*nsset).fs.is_null() {
                put_nsset(nsset);
                return -ENOMEM as c_int;
            }
        }
        0
    }
}

type InstallFn = unsafe extern "C" fn(*mut Nsset, *mut c_void) -> c_int;

/// validate_ns — indirect proc-ns install operation.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn validate_ns(nsset: *mut Nsset, ns: *mut c_void) -> c_int {
    unsafe {
        let ops = core::ptr::read((ns as *const u8).add(0x50) as *const usize);
        let install = core::ptr::read((ops as *const u8).add(PROC_NS_OPS_INSTALL_OFFSET) as *const usize);
        let install: InstallFn = core::mem::transmute(install);
        install(nsset, ns)
    }
}

/// validate_nsset with USER/PID/UTS/IPC/NET/TIME branches compiled out.
unsafe fn validate_nsset(nsset: *mut Nsset, pid: *mut c_void) -> c_int {
    unsafe {
        rcu_read_lock();
        let tsk = pid_task(pid, PIDTYPE_PID);
        if tsk.is_null() {
            rcu_read_unlock();
            return -ESRCH as c_int;
        }
        if !ptrace_may_access(tsk, PTRACE_MODE_READ_REALCREDS) {
            rcu_read_unlock();
            return -EPERM as c_int;
        }

        let lock = core::ptr::addr_of_mut!((*tsk).alloc_lock) as *mut c_void;
        _raw_spin_lock(lock);
        let nsp = (*tsk).nsproxy;
        if !nsp.is_null() {
            get_nsproxy(nsp);
        }
        _raw_spin_unlock(lock);
        if nsp.is_null() {
            rcu_read_unlock();
            return -ESRCH as c_int;
        }
        rcu_read_unlock();

        let flags = (*nsset).flags as u64;
        let mut ret = 0;
        if flags & CLONE_NEWNS != 0 {
            let mnt_common = from_mnt_ns((*nsp).mnt_ns as *mut c_void);
            ret = validate_ns(nsset, mnt_common);
        }
        if ret == 0 && flags & CLONE_NEWCGROUP != 0 {
            ret = validate_ns(nsset, (*nsp).cgroup_ns as *mut c_void);
        }

        put_nsproxy(nsp);
        ret
    }
}

unsafe fn commit_nsset(nsset: *mut Nsset) {
    unsafe {
        let flags = (*nsset).flags as u64;
        let me = get_current();

        // The CONFIG_USER_NS commit_creds block and the CONFIG_IPC_NS /
        // CONFIG_TIME_NS commit hooks are compiled out in this object.
        if flags & CLONE_NEWNS != 0 && flags & !CLONE_NEWNS != 0 {
            set_fs_root(
                (*me).fs as *mut c_void,
                ((*nsset).fs as *mut u8).add(0x18) as *mut c_void,
            );
            set_fs_pwd(
                (*me).fs as *mut c_void,
                ((*nsset).fs as *mut u8).add(0x28) as *mut c_void,
            );
        }

        switch_task_namespaces(me, (*nsset).nsproxy);
        (*nsset).nsproxy = core::ptr::null_mut();
    }
}

/// x86-64 setns syscall wrapper produced by SYSCALL_DEFINE2.
///
/// # Safety
/// The syscall entry machinery supplies a valid pt_regs pointer.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_setns(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let fd = (*regs).di as c_int;
        let input_flags = (*regs).si as c_int;
        let f_word = fdget(fd);
        if f_word == 0 {
            return -EBADF;
        }

        let file = (f_word & !3u64) as *mut c_void;
        let mut ns: *mut c_void = core::ptr::null_mut();
        let mut flags = input_flags;
        let mut err: c_int = 0;
        let proc_ns = proc_ns_file(file);

        if proc_ns {
            let inode = core::ptr::read((file as *const u8).add(FILE_INODE_OFFSET) as *const *mut c_void);
            ns = core::ptr::read((inode as *const u8).add(INODE_PRIVATE_OFFSET) as *const *mut c_void);
            let ns_type = core::ptr::read((ns as *const u8).add(0x40) as *const u32);
            if flags != 0 && ns_type != flags as u32 {
                err = -EINVAL as c_int;
            }
            flags = ns_type as c_int;
        } else {
            let pid = pidfd_pid(file);
            if !is_err_ptr(pid) {
                err = check_setns_flags(flags as i64 as c_ulong);
            } else {
                err = -EINVAL as c_int;
            }
        }

        if err == 0 {
            let mut nsset = Nsset {
                flags: 0,
                nsproxy: core::ptr::null_mut(),
                fs: core::ptr::null_mut(),
                cred: core::ptr::null(),
            };
            err = prepare_nsset(flags as c_uint, core::ptr::addr_of_mut!(nsset));
            if err == 0 {
                if proc_ns {
                    err = validate_ns(core::ptr::addr_of_mut!(nsset), ns);
                } else {
                    let pid = pidfd_pid(file);
                    err = validate_nsset(core::ptr::addr_of_mut!(nsset), pid);
                }
                if err == 0 {
                    commit_nsset(core::ptr::addr_of_mut!(nsset));
                    perf_event_namespaces(get_current());
                }
                put_nsset(core::ptr::addr_of_mut!(nsset));
            }
        }

        if f_word & 1 != 0 {
            fput(file);
        }
        err as c_long
    }
}

/// nsproxy cache constructor (__init placement).
///
/// # Safety
/// initcall context contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn nsproxy_cache_init() -> c_int {
    unsafe {
        let mut args = [0u8; 0x28];
        core::ptr::write(args.as_mut_ptr() as *mut u32, 8);
        let cache = __kmem_cache_create_args(
            &raw const nsproxy_cache_name,
            NSPROXY_SIZE,
            args.as_ptr() as *const c_void,
            SLAB_PANIC_FLAGS,
        );
        core::ptr::write(&raw const nsproxy_cachep as *mut *mut c_void, cache);
        0
    }
}

// init_nsproxy exact .data image. Relocation positions are zero in the
// object bytes; the four extern quads carry the pristine .rela.data entries.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 32",
    ".globl init_nsproxy",
    ".type init_nsproxy,@object",
    "init_nsproxy:",
    ".long 1",
    ".long 0",
    ".quad init_uts_ns",
    ".quad 0",
    ".quad 0",
    ".quad init_pid_ns",
    ".quad init_net",
    ".quad 0",
    ".quad 0",
    ".quad init_cgroup_ns",
    ".size init_nsproxy, .-init_nsproxy",
    ".previous",
);

// nsproxy_cachep is the only .bss object, exactly eight bytes at offset zero.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 8",
    "nsproxy_cachep:",
    ".zero 8",
    ".previous",
);

// Exact .rodata.str1.1 bytes: the kmem-cache name.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "nsproxy_cache_name:",
    ".asciz \"nsproxy\"",
    ".previous",
);
