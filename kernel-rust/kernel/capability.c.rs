// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/capability.c`.
//!
//! `CONFIG_MULTIUSER` is unset: the in-header namespace capability checks are
//! constant-true and the entire `CONFIG_MULTIUSER` body (capget/capset and the
//! exported capable family) compiles out upstream. `vfsuid_has_mapping()` and
//! `vfsgid_has_mapping()` are likewise constant-true, but their argument-producing
//! `make_vfs*id()` calls remain live because they are extern calls. `CONFIG_BUG`
//! is unset: the `WARN_ON_ONCE` in `file_ns_capable` leaves only its condition.
//! Layout evidence: file.f_cred +0x30, inode uid/gid +8/+0xc, inode.i_sb +0x18,
//! super_block.s_user_ns +0x450, task.ptracer_cred +0x580.

#![allow(dead_code)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint};

unsafe extern "C" {
    fn cap_capable(
        cred: *const bindings::cred,
        ns: *mut bindings::user_namespace,
        cap: c_int,
        opts: c_uint,
    ) -> c_int;
    fn make_vfsuid(
        idmap: *mut bindings::mnt_idmap,
        fs_userns: *mut bindings::user_namespace,
        kuid: bindings::kuid_t,
    ) -> bindings::vfsuid_t;
    fn make_vfsgid(
        idmap: *mut bindings::mnt_idmap,
        fs_userns: *mut bindings::user_namespace,
        kgid: bindings::kgid_t,
    ) -> bindings::vfsgid_t;
    static init_user_ns: bindings::user_namespace;
}

const CAP_LAST_CAP: c_int = 40;
const CAP_SYS_PTRACE: c_int = 19;
const CAP_OPT_NONE: c_uint = 0;
const CAP_OPT_NOAUDIT: c_uint = 2;

/// `file_caps_enabled` — command-line-controllable legacy file capability switch.
#[no_mangle]
pub static mut file_caps_enabled: c_int = 1;

/// Compiler barrier used by the preempt-count compositions.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// `rcu_read_lock()` — preempt-disable composition in this configuration.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!("incq %gs:__preempt_count(%rip)", options(att_syntax, nostack));
        barrier();
    }
}

/// `rcu_read_unlock()` — preempt-enable composition in this configuration.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        barrier();
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

/// Disable file capabilities at boot (`no_file_caps`).
///
/// # Safety
///
/// This is the upstream `__setup` callback contract.
#[link_section = ".init.text"]
unsafe extern "C" fn file_caps_disable_impl(_str: *const u8) -> c_int {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!(file_caps_enabled), 0);
    }
    1
}

// File-local ELF alias carrying the exact upstream static setup-callback name.
core::arch::global_asm!(
    ".type file_caps_disable,@function",
    ".set file_caps_disable, {file_caps_disable_impl}",
    file_caps_disable_impl = sym file_caps_disable_impl,
);

/// Determine whether the opener of `file` had `cap` in `ns`.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn file_ns_capable(
    file: *const bindings::file,
    ns: *mut bindings::user_namespace,
    cap: c_int,
) -> bool {
    unsafe {
        // cap_valid() is the unsigned range check cap <= CAP_LAST_CAP. With
        // CONFIG_BUG unset, WARN_ON_ONCE contributes no side effect; a negative
        // cap is rejected by the same unsigned comparison as in C.
        if (cap as u32) > (CAP_LAST_CAP as u32) {
            return false;
        }
        cap_capable((*file).f_cred, ns, cap, CAP_OPT_NONE) == 0
    }
}

/// Determine whether inode uid/gid are representable in the namespace.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn privileged_wrt_inode_uidgid(
    ns: *mut bindings::user_namespace,
    idmap: *mut bindings::mnt_idmap,
    inode: *const bindings::inode,
) -> bool {
    unsafe {
        // The namespace input is optimized away inside this function because
        // MULTIUSER is unset, but upstream still materializes init_user_ns at
        // the capable_wrt_inode_uidgid call boundary. This zero-length opaque
        // asm input preserves that value flow without emitting instructions.
        core::arch::asm!("/* {0} */", in(reg) ns, options(att_syntax, nostack));
        let fs_userns = (*(*inode).i_sb).s_user_ns;
        // CONFIG_MULTIUSER-unset makes both has_mapping tests constant-true.
        // The conversion calls still happen exactly as upstream.
        make_vfsuid(idmap, fs_userns, (*inode).i_uid);
        make_vfsgid(idmap, fs_userns, (*inode).i_gid);
        true
    }
}

/// Check the current namespace capability and inode uid/gid mapping.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn capable_wrt_inode_uidgid(
    idmap: *mut bindings::mnt_idmap,
    inode: *const bindings::inode,
    cap: c_int,
) -> bool {
    unsafe {
        let _ = cap;
        // current_user_ns() is constant init_user_ns with MULTIUSER unset, and
        // ns_capable() is the constant-true static inline. What remains is the
        // privileged_wrt_inode_uidgid evaluation.
        privileged_wrt_inode_uidgid(
            &raw const init_user_ns as *mut bindings::user_namespace,
            idmap,
            inode,
        )
    }
}

/// Determine whether the ptracer holds `CAP_SYS_PTRACE` in `ns`.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ptracer_capable(
    tsk: *mut bindings::task_struct,
    ns: *mut bindings::user_namespace,
) -> bool {
    unsafe {
        let mut ret: c_int = 0;
        rcu_read_lock();
        let cred = core::ptr::read_volatile(core::ptr::addr_of!((*tsk).ptracer_cred));
        if !cred.is_null() {
            ret = cap_capable(cred, ns, CAP_SYS_PTRACE, CAP_OPT_NOAUDIT);
        }
        rcu_read_unlock();
        ret == 0
    }
}

// EXPORT_SYMBOL(file_ns_capable) then EXPORT_SYMBOL(capable_wrt_inode_uidgid):
// plain (non-GPL) 16-byte entries in declaration order.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_file_ns_capable:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad file_ns_capable",
    "__export_symbol_capable_wrt_inode_uidgid:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad capable_wrt_inode_uidgid",
    ".previous",
);

// __setup("no_file_caps", file_caps_disable): obs_kernel_param records the
// string and the section-local init function; the final qword (early flag) is zero.
core::arch::global_asm!(
    ".section .init.rodata,\"a\"",
    ".type __setup_str_file_caps_disable,@object",
    "__setup_str_file_caps_disable:",
    ".asciz \"no_file_caps\"",
    ".size __setup_str_file_caps_disable, .-__setup_str_file_caps_disable",
    ".previous",
    ".section .init.setup,\"aw\"",
    ".balign 8",
    ".type __setup_file_caps_disable,@object",
    "__setup_file_caps_disable:",
    ".quad __setup_str_file_caps_disable",
    ".quad file_caps_disable",
    ".quad 0",
    ".size __setup_file_caps_disable, .-__setup_file_caps_disable",
    ".previous",
);

// __ADDRESSABLE entries in reverse export order, object-verified.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_capable_wrt_inode_uidgid_454,@object",
    "__UNIQUE_ID_addressable_capable_wrt_inode_uidgid_454:",
    ".quad capable_wrt_inode_uidgid",
    ".size __UNIQUE_ID_addressable_capable_wrt_inode_uidgid_454,8",
    ".type __UNIQUE_ID_addressable_file_ns_capable_453,@object",
    "__UNIQUE_ID_addressable_file_ns_capable_453:",
    ".quad file_ns_capable",
    ".size __UNIQUE_ID_addressable_file_ns_capable_453,8",
    ".previous",
);
