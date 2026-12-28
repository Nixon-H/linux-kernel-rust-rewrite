// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/cred.c`.
//!
//! Configuration-specific resolutions verified against the pristine object:
//! - CONFIG_MULTIUSER is unset: all kuid/kgid equality tests fold to true and
//!   all less/greater tests fold away. Consequently cred_fscmp compares only
//!   group_info pointer identity and ngroups, and the per-gid loop evaporates.
//! - CONFIG_USER_NS is unset: get_user_ns/put_user_ns compile away; ucounts
//!   references are the rcuref composition at ucounts+0x30.
//! - CONFIG_KEYS and CONFIG_SECURITY are unset: every key_* and security_*
//!   hook compiles to zero code. CONFIG_PROC_FS unset removes the proc
//!   connectors.
//! - struct cred object layout in this config: usage @0x0, uid @0x8,
//!   suid @0x10, euid @0x18, fsuid @0x20, cap_permitted @0x38, user @0x58,
//!   user_ns @0x60, ucounts @0x68, group_info @0x70, non_rcu/rcu @0x78,
//!   sizeof 0x88. task_struct: real_cred @0x588, cred @0x590, mm @0x3c8,
//!   pdeath_signal @0x3ec.
//! - cred_init uses the KMEM_CACHE args composition: align=8 in the first
//!   argument dword and all other argument bytes zero; object size 0x88,
//!   flags 0x110, name "cred".

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

unsafe extern "C" {
    fn kmem_cache_alloc_noprof(cache: *mut c_void, flags: u32) -> *mut c_void;
    fn kmem_cache_free(cache: *mut c_void, ptr: *mut c_void);
    fn __kmem_cache_create_args(
        name: *const u8,
        object_size: u32,
        args: *const c_void,
        flags: u32,
    ) -> *mut c_void;
    fn refcount_warn_saturate(refcount: *mut i32, kind: i32);
    fn rcuref_get_slowpath(refcount: *mut i32) -> bool;
    fn panic(fmt: *const u8, ...) -> !;
    fn free_uid(user: *mut c_void);
    fn put_ucounts(ucounts: *mut c_void);
    fn call_rcu(head: *mut c_void, cb: unsafe extern "C" fn(*mut c_void));
    fn preempt_schedule_thunk();
    fn task_exec_state_set_dumpable(value: i32);
    fn inc_rlimit_ucounts(ucounts: *mut c_void, kind: i32, v: i64) -> i64;
    fn dec_rlimit_ucounts(ucounts: *mut c_void, kind: i32, v: i64) -> bool;
    fn switch_cred_namespaces(old: *const c_void, new: *const c_void);
    fn get_cred_namespaces(task: *mut c_void);
    fn alloc_ucounts(ns: *mut c_void, uid: u32) -> *mut c_void;

    static suid_dumpable: i32;
    static init_user_ns: u8;

    // File-local storage/string labels emitted by the assembly blobs below.
    static cred_jar: u8;
    static cred_panic_fmt: u8;
    static cred_cache_name: u8;
}

const CRED_USAGE: usize = 0x00;
const CRED_UID: usize = 0x08;
const CRED_SUID: usize = 0x10;
const CRED_SGID: usize = 0x14;
const CRED_EUID: usize = 0x18;
const CRED_EGID: usize = 0x1c;
const CRED_FSUID: usize = 0x20;
const CRED_FSGID: usize = 0x24;
const CRED_CAP_PERMITTED: usize = 0x38;
const CRED_USER: usize = 0x58;
const CRED_USER_NS: usize = 0x60;
const CRED_UCOUNTS: usize = 0x68;
const CRED_GROUP_INFO: usize = 0x70;
const CRED_NON_RCU: usize = 0x78;
const CRED_SIZE_DWORDS: usize = 0x22;

const TASK_PDEATH_SIGNAL: usize = 0x3ec;
const TASK_MM: usize = 0x3c8;
const TASK_REAL_CRED: usize = 0x588;
const TASK_CRED: usize = 0x590;

const GROUP_INFO_NGROUPS: usize = 4;
const UCOUNTS_NS: usize = 0x10;
const UCOUNTS_COUNT: usize = 0x30;
const USER_NS_PARENT: usize = 0xc0;

const GFP_KERNEL: u32 = 0xcc0;
const GFP_KERNEL_ZERO: u32 = 0xdc0;
const SLAB_HWCACHE_ALIGN_PANIC: u32 = 0x110;
const CLONE_THREAD_BIT: u32 = 16;
const CLONE_NEWUSER_BIT: u32 = 28;
const ENOMEM: i32 = 12;
const EINVAL: i32 = 22;
const EAGAIN: i32 = 11;
const UCOUNT_RLIMIT_NPROC: i32 = 0;

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut u8 {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut u8
}

/// preempt_disable underpinning rcu_read_lock in this PREEMPTION config.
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
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe { __rcu_read_unlock() }
}


/// x86 BUG_ON trap composition used even with CONFIG_BUG unset here.
#[inline(always)]
unsafe fn bug_on(cond: bool) {
    if cond {
        unsafe { core::arch::asm!("ud2", options(noreturn)) };
    }
}

// refcount_inc — oracle composition fully decoded from cred.o disassembly:
//   mov eax,1; lock xadd [rdi],eax; mov esi,2; test eax,eax; je warn;
//   lea edx,[rax+1]; or edx,eax; jns done; mov esi,1; warn: jmp
//   refcount_warn_saturate; done: ret
// Emitted local-out-of-line in MULTIPLE translation units kernel-wide (static
// inline from refcount.h) — no_mangle global emission collides at link
// (user.o/nsproxy.o emit it too — doctrine 21). global_asm local emission is
// the correct replication: exact instructions, LOCAL binding, no collision.
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".type refcount_inc,@function",
    "refcount_inc:",
    "mov eax, 1",
    "lock xadd [rdi], eax",
    "mov esi, 2",
    "test eax, eax",
    "je 1f",
    "lea edx, [rax+1]",
    "or edx, eax",
    "jns 2f",
    "mov esi, 1",
    "1:",
    "jmp refcount_warn_saturate",
    "2:",
    "ret",
    ".size refcount_inc, .-refcount_inc",
    ".popsection",
);

extern "C" {
    fn refcount_inc(refc: *mut i32);
}

/// refcount_dec_and_test composition.  REFCOUNT_SUB_UAF is kind 3.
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

/// atomic_long_add on cred->usage.
#[inline(always)]
unsafe fn atomic_long_add(ptr: *mut u8, n: i64) {
    unsafe {
        core::arch::asm!(
            "lock addq {n}, ({ptr})",
            n = in(reg) n,
            ptr = in(reg) ptr,
            options(nostack, att_syntax),
        );
    }
}

/// atomic_long_sub_and_test on cred->usage.
#[inline(always)]
unsafe fn atomic_long_sub_and_test(ptr: *mut u8, n: i64) -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "lock subq {n}, ({ptr})",
            "setz {zf}",
            n = in(reg) n,
            ptr = in(reg) ptr,
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

/// arch cmpxchg on a 64-bit word; returns the initial memory contents.
#[inline(always)]
unsafe fn cmpxchg64(ptr: *mut u64, old: u64, new: u64) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            inout("rax") old => ret,
            ptr = in(reg) ptr,
            new = in(reg) new,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// atomic_long_inc_not_zero(cred->usage).
#[inline(always)]
unsafe fn atomic_long_inc_not_zero(ptr: *mut u64) -> bool {
    unsafe {
        let mut old = core::ptr::read_volatile(ptr);
        loop {
            if old == 0 {
                return false;
            }
            let new = old.wrapping_add(1);
            let seen = cmpxchg64(ptr, old, new);
            if seen == old {
                return true;
            }
            old = seen;
        }
    }
}

/// atomic_add_negative_relaxed(1, refcnt): true when the result is negative.
#[inline(always)]
unsafe fn atomic_add_negative_relaxed_one(ptr: *mut i32) -> bool {
    let sf: u8;
    unsafe {
        core::arch::asm!(
            "lock addl $1, ({ptr})",
            "sets {sf}",
            ptr = in(reg) ptr,
            sf = out(reg_byte) sf,
            options(nostack, att_syntax),
        );
    }
    sf != 0
}

/// get_ucounts(): rcuref_get(&ucounts->count) at object offset +0x30.
#[inline(always)]
unsafe fn get_ucounts(ucounts: *mut u8) -> *mut u8 {
    unsafe {
        let refc = ucounts.add(UCOUNTS_COUNT) as *mut i32;
        if !atomic_add_negative_relaxed_one(refc) {
            return ucounts;
        }
        if rcuref_get_slowpath(refc) {
            ucounts
        } else {
            core::ptr::null_mut()
        }
    }
}

/// Copy one complete 0x88-byte cred object with the upstream rep-movs shape.
#[inline(always)]
unsafe fn copy_cred_object(dst: *mut u8, src: *const u8) {
    unsafe {
        core::arch::asm!(
            "rep movsl",
            inout("rdi") dst => _,
            inout("rsi") src => _,
            inout("rcx") CRED_SIZE_DWORDS as u64 => _,
            options(nostack, att_syntax),
        );
    }
}

/// get_cred_many() inline composition.
#[inline(always)]
unsafe fn get_cred_many(cred: *mut u8, nr: i32) -> *mut u8 {
    unsafe {
        if cred.is_null() {
            return cred;
        }
        core::ptr::write(cred.add(CRED_NON_RCU) as *mut i32, 0);
        atomic_long_add(cred, nr as i64);
        cred
    }
}

/// put_cred_many() inline composition (file-local helper in the object).
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_cred_many(cred: *mut u8, nr: i32) {
    unsafe {
        if !cred.is_null() && atomic_long_sub_and_test(cred, nr as i64) {
            __put_cred(cred);
        }
    }
}

/// put_cred() inline composition.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_cred(cred: *mut u8) {
    unsafe { put_cred_many(cred, 1) };
}

/// The RCU callback to actually dispose of a set of credentials.
///
/// # Safety
///
/// RCU callback context; `rcu` must be cred+0x78.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_cred_rcu(rcu: *mut c_void) {
    unsafe {
        let rcu_u = rcu as *mut u8;
        let cred = rcu_u.sub(CRED_NON_RCU);
        let usage = core::ptr::read_volatile(cred as *const i64);
        if usage != 0 {
            panic(
                &raw const cred_panic_fmt as *const u8,
                cred,
                usage,
            );
        }

        // CONFIG_SECURITY and CONFIG_KEYS hooks compile away.  With
        // CONFIG_MULTIUSER unset groups_free() is empty; only the refcount
        // decrement/saturation machine survives.
        let group_info = core::ptr::read(cred.add(CRED_GROUP_INFO) as *const *mut u8);
        if !group_info.is_null() {
            refcount_dec_and_test(group_info as *mut i32);
        }

        free_uid(core::ptr::read(cred.add(CRED_USER) as *const *mut c_void));

        let ucounts = core::ptr::read(cred.add(CRED_UCOUNTS) as *const *mut u8);
        if !ucounts.is_null() {
            put_ucounts(ucounts as *mut c_void);
        }

        // CONFIG_USER_NS unset: put_user_ns() is empty.
        let cache = core::ptr::read(&raw const cred_jar as *const *mut c_void);
        kmem_cache_free(cache, cred as *mut c_void);
    }
}

/// Destroy a set of credentials on which no references remain.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn __put_cred(cred: *mut u8) {
    unsafe {
        bug_on(core::ptr::read_volatile(cred as *const i64) != 0);
        let current = get_current();
        bug_on(cred == core::ptr::read_volatile(current.add(TASK_CRED) as *const *mut u8));
        bug_on(cred == core::ptr::read_volatile(current.add(TASK_REAL_CRED) as *const *mut u8));

        if core::ptr::read(cred.add(CRED_NON_RCU) as *const i32) != 0 {
            put_cred_rcu(cred.add(CRED_NON_RCU) as *mut c_void);
        } else {
            call_rcu(cred.add(CRED_NON_RCU) as *mut c_void, put_cred_rcu);
        }
    }
}

/// Clean up a task's credentials when it exits.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn exit_creds(tsk: *mut u8) {
    unsafe {
        let real_cred = core::ptr::read(tsk.add(TASK_REAL_CRED) as *const *mut u8);
        core::ptr::write(tsk.add(TASK_REAL_CRED) as *mut *mut u8, core::ptr::null_mut());
        let cred = core::ptr::read(tsk.add(TASK_CRED) as *const *mut u8);
        core::ptr::write(tsk.add(TASK_CRED) as *mut *mut u8, core::ptr::null_mut());

        if real_cred == cred {
            put_cred_many(cred, 2);
        } else {
            put_cred(real_cred);
            put_cred(cred);
        }
    }
}

/// Get another task's objective credentials.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn get_task_cred(task: *mut u8) -> *mut u8 {
    unsafe {
        rcu_read_lock();
        let cred;
        loop {
            let c = core::ptr::read_volatile(task.add(TASK_REAL_CRED) as *const *mut u8);
            bug_on(c.is_null());
            if atomic_long_inc_not_zero(c as *mut u64) {
                core::ptr::write(c.add(CRED_NON_RCU) as *mut i32, 0);
                cred = c;
                break;
            }
        }
        rcu_read_unlock();
        cred
    }
}

/// Allocate blank credentials.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn cred_alloc_blank() -> *mut u8 {
    unsafe {
        let cache = core::ptr::read(&raw const cred_jar as *const *mut c_void);
        let new = kmem_cache_alloc_noprof(cache, GFP_KERNEL_ZERO) as *mut u8;
        if !new.is_null() {
            core::ptr::write(new as *mut i64, 1);
        }
        new
    }
}

/// Prepare a new set of credentials for modification.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn prepare_creds() -> *mut u8 {
    unsafe {
        let cache = core::ptr::read(&raw const cred_jar as *const *mut c_void);
        let new = kmem_cache_alloc_noprof(cache, GFP_KERNEL) as *mut u8;
        if new.is_null() {
            return core::ptr::null_mut();
        }

        let task = get_current();
        let old = core::ptr::read(task.add(TASK_CRED) as *const *mut u8);
        copy_cred_object(new, old);

        core::ptr::write(new.add(CRED_NON_RCU) as *mut i32, 0);
        core::ptr::write(new as *mut i64, 1);

        refcount_inc(core::ptr::read(new.add(CRED_GROUP_INFO) as *const *mut i32));
        refcount_inc(core::ptr::read(new.add(CRED_USER) as *const *mut i32));

        let ucounts = core::ptr::read(new.add(CRED_UCOUNTS) as *const *mut u8);
        let ucounts = get_ucounts(ucounts);
        core::ptr::write(new.add(CRED_UCOUNTS) as *mut *mut u8, ucounts);
        if ucounts.is_null() {
            abort_creds(new);
            return core::ptr::null_mut();
        }

        new
    }
}

/// Prepare credentials for current to perform an execve().
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn prepare_exec_creds() -> *mut u8 {
    unsafe {
        let new = prepare_creds();
        if !new.is_null() {
            let euid = core::ptr::read(new.add(CRED_EUID) as *const u32);
            core::ptr::write(new.add(CRED_SUID) as *mut u32, euid);
            core::ptr::write(new.add(CRED_FSUID) as *mut u32, euid);
            let egid = core::ptr::read(new.add(CRED_EGID) as *const u32);
            core::ptr::write(new.add(CRED_SGID) as *mut u32, egid);
            core::ptr::write(new.add(CRED_FSGID) as *mut u32, egid);
        }
        new
    }
}

/// cred_cap_issubset with CONFIG_MULTIUSER comparisons folded away.
#[inline(always)]
unsafe fn cred_cap_issubset(set: *const u8, subset: *const u8) -> bool {
    unsafe {
        let set_ns = core::ptr::read(set.add(CRED_USER_NS) as *const *mut u8);
        let mut subset_ns = core::ptr::read(subset.add(CRED_USER_NS) as *const *mut u8);

        if set_ns == subset_ns {
            let set_cap = core::ptr::read(set.add(CRED_CAP_PERMITTED) as *const u64);
            let subset_cap = core::ptr::read(subset.add(CRED_CAP_PERMITTED) as *const u64);
            return subset_cap & !set_cap == 0;
        }

        while subset_ns != &raw const init_user_ns as *mut u8 {
            let parent = core::ptr::read(subset_ns.add(USER_NS_PARENT) as *const *mut u8);
            if set_ns == parent {
                // uid_eq(subset_ns->owner, set->euid) is constant true here.
                return true;
            }
            subset_ns = parent;
        }
        false
    }
}

/// Install new credentials upon the current task.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn commit_creds(new: *mut u8) -> i32 {
    unsafe {
        let task = get_current();
        let old = core::ptr::read(task.add(TASK_REAL_CRED) as *const *mut u8);

        bug_on(core::ptr::read(task.add(TASK_CRED) as *const *mut u8) != old);
        bug_on(core::ptr::read_volatile(new as *const i64) < 1);

        get_cred_many(new, 1);

        // uid/gid comparisons constant-fold away; only the capability and
        // namespace ancestry subset test remains in this configuration.
        if !cred_cap_issubset(old, new) {
            if !core::ptr::read(task.add(TASK_MM) as *const *mut u8).is_null() {
                task_exec_state_set_dumpable(core::ptr::read_volatile(&raw const suid_dumpable));
            }
            core::ptr::write(task.add(TASK_PDEATH_SIGNAL) as *mut u32, 0);
            // x86 smp_wmb() is a compiler barrier only in this composition.
            core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        }

        let new_user = core::ptr::read(new.add(CRED_USER) as *const *mut u8);
        let old_user = core::ptr::read(old.add(CRED_USER) as *const *mut u8);
        let new_ns = core::ptr::read(new.add(CRED_USER_NS) as *const *mut u8);
        let old_ns = core::ptr::read(old.add(CRED_USER_NS) as *const *mut u8);
        if new_user != old_user || new_ns != old_ns {
            inc_rlimit_ucounts(
                core::ptr::read(new.add(CRED_UCOUNTS) as *const *mut c_void),
                UCOUNT_RLIMIT_NPROC,
                1,
            );
        }

        core::ptr::write_volatile(task.add(TASK_REAL_CRED) as *mut *mut u8, new);
        core::ptr::write_volatile(task.add(TASK_CRED) as *mut *mut u8, new);

        if new_user != old_user || new_ns != old_ns {
            dec_rlimit_ucounts(
                core::ptr::read(old.add(CRED_UCOUNTS) as *const *mut c_void),
                UCOUNT_RLIMIT_NPROC,
                1,
            );
        }
        if new_ns != old_ns {
            switch_cred_namespaces(old as *const c_void, new as *const c_void);
        }

        put_cred_many(old, 2);
        0
    }
}

/// Discard a set of credentials that were under construction.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn abort_creds(new: *mut u8) {
    unsafe {
        bug_on(core::ptr::read_volatile(new as *const i64) < 1);
        put_cred(new);
    }
}

/// Compare two credentials with respect to filesystem access.
///
/// CONFIG_MULTIUSER unset folds every uid/gid comparison away; the object
/// compares only group_info pointer identity and ngroups.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn cred_fscmp(a: *const u8, b: *const u8) -> i32 {
    unsafe {
        if a == b {
            return 0;
        }
        let ga = core::ptr::read(a.add(CRED_GROUP_INFO) as *const *mut u8);
        let gb = core::ptr::read(b.add(CRED_GROUP_INFO) as *const *mut u8);
        if ga == gb {
            return 0;
        }
        if ga.is_null() {
            return -1;
        }
        if gb.is_null() {
            return 1;
        }
        let an = core::ptr::read(ga.add(GROUP_INFO_NGROUPS) as *const i32);
        let bn = core::ptr::read(gb.add(GROUP_INFO_NGROUPS) as *const i32);
        if an < bn {
            -1
        } else if an > bn {
            1
        } else {
            0
        }
    }
}

/// Copy credentials for the new process created by fork().
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn copy_creds(p: *mut u8, clone_flags: u64) -> i32 {
    unsafe {
        if (clone_flags as u32) & (1u32 << CLONE_THREAD_BIT) != 0 {
            let cred = core::ptr::read(p.add(TASK_CRED) as *const *mut u8);
            let cred = get_cred_many(cred, 2);
            core::ptr::write(p.add(TASK_REAL_CRED) as *mut *mut u8, cred);
        } else {
            let new = prepare_creds();
            if new.is_null() {
                return -ENOMEM;
            }
            if (clone_flags as u32) & (1u32 << CLONE_NEWUSER_BIT) != 0 {
                // CONFIG_USER_NS unset: create_user_ns() is the constant
                // -EINVAL and the object immediately unwinds through put_cred.
                put_cred(new);
                return -EINVAL;
            }
            get_cred_many(new, 1);
            core::ptr::write(p.add(TASK_CRED) as *mut *mut u8, new);
            core::ptr::write(p.add(TASK_REAL_CRED) as *mut *mut u8, new);
        }

        // inc_rlimit_ucounts(task_ucounts(p), UCOUNT_RLIMIT_NPROC, 1):
        // task_ucounts is the rcu_read_lock/real_cred/ucounts composition.
        rcu_read_lock();
        let cred = core::ptr::read_volatile(p.add(TASK_REAL_CRED) as *const *mut u8);
        let ucounts = core::ptr::read(cred.add(CRED_UCOUNTS) as *const *mut c_void);
        rcu_read_unlock();
        inc_rlimit_ucounts(ucounts, UCOUNT_RLIMIT_NPROC, 1);
        get_cred_namespaces(p as *mut c_void);
        0
    }
}

/// set_cred_ucounts — optimized ucounts replacement.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn set_cred_ucounts(new: *mut u8) -> i32 {
    unsafe {
        let old_ucounts = core::ptr::read(new.add(CRED_UCOUNTS) as *const *mut u8);
        let old_ns = core::ptr::read(old_ucounts.add(UCOUNTS_NS) as *const *mut u8);
        let new_ns = core::ptr::read(new.add(CRED_USER_NS) as *const *mut u8);
        if old_ns == new_ns {
            // uid_eq(old_ucounts->uid, new->uid) constant-folds true.
            return 0;
        }

        let uid = core::ptr::read(new.add(CRED_UID) as *const u32);
        let new_ucounts = alloc_ucounts(new_ns as *mut c_void, uid) as *mut u8;
        if new_ucounts.is_null() {
            return -EAGAIN;
        }
        core::ptr::write(new.add(CRED_UCOUNTS) as *mut *mut u8, new_ucounts);
        put_ucounts(old_ucounts as *mut c_void);
        0
    }
}

/// Initialise the credentials slab cache.
///
/// # Safety
///
/// init context only.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn cred_init() {
    unsafe {
        // struct kmem_cache_args is 0x28 bytes here. KMEM_CACHE supplies
        // .align = __alignof__(struct cred) = 8 and zeroes every other byte.
        let mut args: [u8; 0x28] = [0; 0x28];
        core::ptr::write(args.as_mut_ptr() as *mut u32, 8);
        let cache = __kmem_cache_create_args(
            &raw const cred_cache_name as *const u8,
            0x88,
            args.as_ptr() as *const c_void,
            SLAB_HWCACHE_ALIGN_PANIC,
        );
        core::ptr::write(&raw const cred_jar as *mut *mut c_void, cache);
    }
}

/// Prepare a set of credentials for a kernel service.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn prepare_kernel_cred(daemon: *mut u8) -> *mut u8 {
    unsafe {
        if daemon.is_null() {
            return core::ptr::null_mut();
        }
        let cache = core::ptr::read(&raw const cred_jar as *const *mut c_void);
        let new = kmem_cache_alloc_noprof(cache, GFP_KERNEL) as *mut u8;
        if new.is_null() {
            return core::ptr::null_mut();
        }

        let old = get_task_cred(daemon);
        copy_cred_object(new, old);
        core::ptr::write(new.add(CRED_NON_RCU) as *mut i32, 0);
        core::ptr::write(new as *mut i64, 1);

        refcount_inc(core::ptr::read(new.add(CRED_USER) as *const *mut i32));
        refcount_inc(core::ptr::read(new.add(CRED_GROUP_INFO) as *const *mut i32));

        let ucounts = core::ptr::read(new.add(CRED_UCOUNTS) as *const *mut u8);
        let ucounts = get_ucounts(ucounts);
        core::ptr::write(new.add(CRED_UCOUNTS) as *mut *mut u8, ucounts);
        if ucounts.is_null() {
            put_cred(new);
            put_cred(old);
            return core::ptr::null_mut();
        }

        put_cred(old);
        new
    }
}

/// Set the security ID in a set of credentials.  CONFIG_SECURITY unset makes
/// security_kernel_act_as() the constant success hook.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn set_security_override(_new: *mut u8, _secid: u32) -> i32 {
    0
}

/// Set the LSM file creation context in a set of credentials.  With
/// CONFIG_MULTIUSER unset the validity tests fold away; the security hook is
/// the constant success hook.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn set_create_files_as(new: *mut u8, inode: *const u8) -> i32 {
    unsafe {
        let uid = core::ptr::read(inode.add(8) as *const u32);
        core::ptr::write(new.add(CRED_FSUID) as *mut u32, uid);
        let gid = core::ptr::read(inode.add(0xc) as *const u32);
        core::ptr::write(new.add(CRED_FSGID) as *mut u32, gid);
        0
    }
}

// cred_jar is the only .bss object, exactly eight bytes at offset zero.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 8",
    "cred_jar:",
    ".zero 8",
    ".previous",
);

// Exact concatenated .rodata.str1.1 bytes: panic format, then the cache name.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "cred_panic_fmt:",
    ".asciz \"CRED: put_cred_rcu() sees %p with usage %ld\\n\"",
    "cred_cache_name:",
    ".asciz \"cred\"",
    ".previous",
);

// Nine plain EXPORT_SYMBOL records in exact source/object order.  Plain
// exports carry an empty license string, hence the eight zero prefix bytes.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol___put_cred:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __put_cred",
    "__export_symbol_get_task_cred:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad get_task_cred",
    "__export_symbol_prepare_creds:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad prepare_creds",
    "__export_symbol_commit_creds:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad commit_creds",
    "__export_symbol_abort_creds:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad abort_creds",
    "__export_symbol_cred_fscmp:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cred_fscmp",
    "__export_symbol_prepare_kernel_cred:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad prepare_kernel_cred",
    "__export_symbol_set_security_override:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad set_security_override",
    "__export_symbol_set_create_files_as:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad set_create_files_as",
    ".previous",
);

// __ADDRESSABLE anti-elimination references, exact reverse order and pristine
// UNIQUE_ID ordinal names.
core::arch::global_asm!(
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_set_create_files_as_484:",
    ".quad set_create_files_as",
    "__UNIQUE_ID_addressable_set_security_override_483:",
    ".quad set_security_override",
    "__UNIQUE_ID_addressable_prepare_kernel_cred_482:",
    ".quad prepare_kernel_cred",
    "__UNIQUE_ID_addressable_cred_fscmp_481:",
    ".quad cred_fscmp",
    "__UNIQUE_ID_addressable_abort_creds_480:",
    ".quad abort_creds",
    "__UNIQUE_ID_addressable_commit_creds_479:",
    ".quad commit_creds",
    "__UNIQUE_ID_addressable_prepare_creds_468:",
    ".quad prepare_creds",
    "__UNIQUE_ID_addressable_get_task_cred_467:",
    ".quad get_task_cred",
    "__UNIQUE_ID_addressable___put_cred_464:",
    ".quad __put_cred",
    ".previous",
);
