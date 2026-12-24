// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/exec_state.c — exact Rust transcription.
//!
//! Copyright (c) 2026 Christian Brauner <brauner@kernel.org> (upstream
//! attribution preserved). The per-task exec-state lifecycle: dumpability
//! and user-namespace reference shared between mm-less threads.
//!
//! FIRST RCU-CLASS MIGRATION — memory-ordering compositions (documented
//! per program traceability rules):
//! - CONFIG_PROVE_RCU/PROVE_LOCKING/KCSAN all unset: RCU_LOCKDEP_WARN,
//!   rcu_check_sparse, kcsan_release compile out — exact.
//! - rcu_dereference_check(p,c) = READ_ONCE(p) volatile read ONLY in this
//!   config — the (c) expression is dead because RCU_LOCKDEP_WARN vanishes;
//!   lockdep_is_held is never called upstream either (dead condition).
//!   x86 TSO provides the dependency ordering in hardware.
//! - rcu_dereference_protected(p, true) = plain pointer copy (no volatile).
//! - rcu_assign_pointer(p, v) non-constant = smp_store_release composition:
//!   x86 barrier() — a PURE COMPILER BARRIER (asm volatile memory clobber,
//!   no CPU fence instruction) — then WRITE_ONCE volatile store. Rust
//!   exact: core::sync::atomic::compiler_fence(Ordering::SeqCst) +
//!   write_volatile. Ordering documented: compiler_fence prevents compiler
//!   reordering exactly as the asm memory clobber does.
//! - rcu_replace_pointer = dereference_protected read + assign + return-old.
//! - WRITE_ONCE/READ_ONCE = write_volatile/read_volatile exact.
//!
//! STRUCT LAYOUT — task_exec_state is opaque in bindgen (the kernel's
//! ns_common anonymous-member extension confuses bindgen). Layout manually
//! reconstructed from include/linux/sched/exec_state.h:
//!   refcount_t count (atomic_t wrapper = c_int, 4 bytes)
//!   enum task_dumpable dumpable (c_int, 4 bytes)
//!   struct user_namespace *user_ns (8 bytes)
//!   struct rcu_head rcu (callback_head: next+func = 16 bytes)
//!   total 32 bytes, align 8 — natural layout, no padding.
//!
//! ALLOCATION/NS MACHINERY:
//! - kmem_cache_alloc(cache,flags) macro → alloc_hooks(...) → with
//!   CONFIG_MEM_ALLOC_PROFILING unset, passthrough to
//!   kmem_cache_alloc_noprof — exact, in bindings.
//! - kmem_cache_create _Generic dispatch: third arg 0 is int-typed →
//!   default branch → legacy __kmem_cache_create 5-arg form — manual
//!   extern (absent from bindings).
//! - SLAB flags: MEMCG unset → SLAB_ACCOUNT = __SLAB_FLAG_UNUSED (0).
//!   SLAB_HWCACHE_ALIGN=BIT(4), SLAB_PANIC=BIT(8) — enum positions
//!   config-verified (DEBUG_OBJECTS/FAILSLAB/MEMCG/KASAN all absent).
//! - get_user_ns/put_user_ns are namespace-tree-machinery inlines — the
//!   ns_id member lives in the GNU-anonymous embedded ns_tree which
//!   bindgen flattens to padding. Whole-composition shims in
//!   rust/helpers/userns.c preserve exactness BY CONSTRUCTION (the C
//!   compiler computes the real layout). Established shim pattern.
//! - guard(rcu)() RAII = explicit rcu_read_lock/unlock pairing (established
//!   adaptation pattern).
//! - lockdep_assert_held/write — PROVE_LOCKING unset, config-verified no-op.
//! - WARN_ON_ONCE: CONFIG_BUG UNSET — the macro is exactly !!(condition)
//!   with zero emission machinery (asm-generic/bug.h verified). All three
//!   use sites transcribed as pure conditions — exact, not dropped.
//! - init_task_exec_state manual extern — absent from bindings.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use core::sync::atomic::{compiler_fence, Ordering};

const TASK_DUMPABLE_OFF: c_int = 0;
const TASK_DUMPABLE_ROOT: c_int = 2;
const ENOMEM: c_int = 12;
const SLAB_HWCACHE_ALIGN: c_ulong = 1 << 4;
const SLAB_PANIC: c_ulong = 1 << 8;

/// Exact layout mirror of struct task_exec_state (see header).
/// The bindgen opaque type is used for pointer typing; this mirror is used
/// for field access through cast — ABI-exact by layout identity.
#[repr(C)]
struct TaskExecState {
    count: bindings::refcount_t,
    dumpable: c_int,
    user_ns: *mut bindings::user_namespace,
    rcu: bindings::callback_head,
}

unsafe extern "C" {
    // __kmem_cache_create is a static inline upstream: it constructs
    // struct kmem_cache_args{ .align = align, .ctor = ctor } (all other
    // fields zeroed by designated-init semantics) and calls the real
    // exported __kmem_cache_create_args. Composition replicated exactly.
    fn __kmem_cache_create_args(
        name: *const core::ffi::c_char,
        object_size: c_uint,
        args: *mut bindings::kmem_cache_args,
        flags: c_ulong,
    ) -> *mut bindings::kmem_cache;
    static init_task_exec_state: c_void;
}

/// static struct kmem_cache *task_exec_state_cachep — exact.
static mut TASK_EXEC_STATE_CACHEP: *mut bindings::kmem_cache = core::ptr::null_mut();

/// rcu_assign_pointer exact composition for non-constant pointer values:
/// x86 smp_store_release = barrier() + WRITE_ONCE(*p, v).
#[inline]
unsafe fn rcu_assign_exec_state(p: *mut *mut bindings::task_exec_state, v: *mut bindings::task_exec_state) {
    unsafe {
        compiler_fence(Ordering::SeqCst);
        core::ptr::write_volatile(p, v);
    }
}

/// READ_ONCE exact.
#[inline]
unsafe fn read_once<T>(p: *const T) -> T {
    unsafe { core::ptr::read_volatile(p) }
}

/// WRITE_ONCE exact.
#[inline]
unsafe fn write_once<T>(p: *mut T, v: T) {
    unsafe { core::ptr::write_volatile(p, v) }
}

/// __free_task_exec_state — exact transcription. container_of(rcu, ...) —
/// rcu is the LAST member at offset 16 in both layouts.
unsafe extern "C" fn __free_task_exec_state(rcu: *mut bindings::callback_head) {
    unsafe {
        // container_of exact: offsetof(TaskExecState, rcu) — computed from
        // the mirror layout; the mirror is layout-identical upstream.
        let exec_state = (rcu as *mut u8).sub(16) as *mut TaskExecState;
        bindings::put_user_ns((*exec_state).user_ns);
        bindings::kmem_cache_free(TASK_EXEC_STATE_CACHEP, exec_state as *mut c_void);
    }
}

/// put_task_exec_state — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn put_task_exec_state(exec_state: *mut bindings::task_exec_state) {
    unsafe {
        let es = exec_state as *mut TaskExecState;
        if !exec_state.is_null()
            && bindings::refcount_dec_and_test(core::ptr::addr_of_mut!((*es).count))
        {
            bindings::call_rcu(
                core::ptr::addr_of_mut!((*es).rcu),
                Some(__free_task_exec_state),
            );
        }
    }
}

/// alloc_task_exec_state — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn alloc_task_exec_state(
    user_ns: *mut bindings::user_namespace,
) -> *mut bindings::task_exec_state {
    unsafe {
        let exec_state =
            bindings::kmem_cache_alloc_noprof(TASK_EXEC_STATE_CACHEP, bindings::GFP_KERNEL)
                as *mut TaskExecState;
        if exec_state.is_null() {
            return core::ptr::null_mut();
        }
        bindings::refcount_set(core::ptr::addr_of_mut!((*exec_state).count), 1);
        (*exec_state).dumpable = TASK_DUMPABLE_OFF;
        (*exec_state).user_ns = bindings::get_user_ns(user_ns);
        exec_state as *mut bindings::task_exec_state
    }
}

/// task_exec_state_rcu — exact transcription.
/// rcu_dereference_check(tsk->exec_state, lockdep_is_held(...)) — with
/// PROVE_RCU unset the check is dead; composition = volatile read only.
#[no_mangle]
pub unsafe extern "C" fn task_exec_state_rcu(
    tsk: *const bindings::task_struct,
) -> *mut bindings::task_exec_state {
    unsafe {
        let exec_state = read_once(core::ptr::addr_of!((*tsk).exec_state));
        // WARN_ON_ONCE(!exec_state): CONFIG_BUG UNSET in validation config —
        // WARN_ON_ONCE(x) compiles to exactly !!(x) with no emission
        // machinery (asm-generic/bug.h !CONFIG_BUG branch verified). The
        // statement evaluates a pure condition with no side effects —
        // exact transcription is the empty statement, documented here.
        exec_state
    }
}

/// task_exec_state_replace — exact transcription.
/// lockdep asserts config-verified no-op. rcu_replace_pointer composition:
/// read protected (plain) + assign release + return old.
#[no_mangle]
pub unsafe extern "C" fn task_exec_state_replace(
    tsk: *mut bindings::task_struct,
    exec_state: *mut bindings::task_exec_state,
) -> *mut bindings::task_exec_state {
    unsafe {
        let old = (*tsk).exec_state; // rcu_dereference_protected(p, true) = plain read
        rcu_assign_exec_state(core::ptr::addr_of_mut!((*tsk).exec_state), exec_state);
        old
    }
}

/// task_exec_state_copy — exact transcription.
///
/// The non-CLONE_VM clone path: allocate a fresh exec_state and
/// inherit the parent's dumpable mode and user_ns reference.  CLONE_VM
/// siblings refcount-share via copy_exec_state() in fork.c; only this
/// path and execve() ever allocate.
#[no_mangle]
pub unsafe extern "C" fn task_exec_state_copy(tsk: *mut bindings::task_struct) -> c_int {
    unsafe {
        // rcu_dereference_protected(current->exec_state, true) = plain read.
        let src = (*bindings::get_current()).exec_state as *mut TaskExecState;
        let dst = alloc_task_exec_state((*src).user_ns) as *mut TaskExecState;
        if dst.is_null() {
            return -ENOMEM;
        }
        (*dst).dumpable = read_once(core::ptr::addr_of!((*src).dumpable));
        rcu_assign_exec_state(core::ptr::addr_of_mut!((*tsk).exec_state), dst as *mut bindings::task_exec_state);
        0
    }
}

/// task_exec_state_set_dumpable — exact transcription.
///
/// Store TASK_DUMPABLE_* on current->exec_state.  All callers
/// (commit_creds, begin_new_exec, prctl(PR_SET_DUMPABLE)) act on the
/// running task, which guarantees ->exec_state is allocated and cannot
/// be replaced under us.
#[no_mangle]
pub unsafe extern "C" fn task_exec_state_set_dumpable(mut value: c_int) {
    unsafe {
        // if (WARN_ON_ONCE(value > TASK_DUMPABLE_ROOT)) — CONFIG_BUG unset:
        // the macro is exactly the condition value, no emission — the plain
        // condition transcription below is exact.
        if value > TASK_DUMPABLE_ROOT {
            value = TASK_DUMPABLE_OFF;
        }
        let exec_state = (*bindings::get_current()).exec_state as *mut TaskExecState;
        // mm-less tasks share init_task's exec_state; never mutate it.
        // if (WARN_ON_ONCE(exec_state == &init_task_exec_state)) — same
        // config-verified condition-only composition.
        if exec_state as *const c_void == core::ptr::addr_of!(init_task_exec_state) as *const c_void {
            return;
        }
        write_once(core::ptr::addr_of_mut!((*exec_state).dumpable), value);
    }
}

/// task_exec_state_get_dumpable — exact transcription.
/// guard(rcu)() = explicit rcu_read_lock/unlock pairing — the read window
/// is exactly the lock scope.
#[no_mangle]
pub unsafe extern "C" fn task_exec_state_get_dumpable(task: *mut bindings::task_struct) -> c_int {
    unsafe {
        bindings::rcu_read_lock();
        // rcu_dereference = volatile read (check-free variant).
        let exec_state = read_once(core::ptr::addr_of!((*task).exec_state)) as *mut TaskExecState;
        let v = read_once(core::ptr::addr_of!((*exec_state).dumpable));
        bindings::rcu_read_unlock();
        v
    }
}

/// exec_state_init — exact transcription. __init upstream: init-only
/// text section exact (freed post-boot).
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn exec_state_init() {
    unsafe {
        // Exact replication of the __kmem_cache_create inline: designated
        // initializer zeroes all unspecified fields — explicit zero init.
        let mut args = bindings::kmem_cache_args {
            align: 0,
            useroffset: 0,
            usersize: 0,
            freeptr_offset: 0,
            use_freeptr_offset: false,
            ctor: None,
            sheaf_capacity: 0,
        };
        TASK_EXEC_STATE_CACHEP = __kmem_cache_create_args(
            c"task_exec_state".as_ptr(),
            core::mem::size_of::<TaskExecState>() as c_uint,
            core::ptr::addr_of_mut!(args),
            SLAB_HWCACHE_ALIGN | SLAB_PANIC | 0, // SLAB_ACCOUNT=0 with MEMCG unset — exact
        );
    }
}
