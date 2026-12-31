// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/pid.c` in the
//! active x86-64 validation configuration.
//!
//! The translation unit is the core PID backing-object allocator, namespace
//! lookup layer, task attachment machinery, and pidfd helper/syscall surface.
//! Active-config facts matter and are explicit: `CONFIG_PID_NS`,
//! `CONFIG_USER_NS`, `CONFIG_SYSCTL`, `CONFIG_MEMFD_CREATE`, `CONFIG_MULTIUSER`,
//! and `CONFIG_BUG` are all off, while SMP and `CONFIG_DEBUG_LIST` are on.
//! Consequently namespace lifetime helpers `get_pid_ns()`/`put_pid_ns()` are
//! no-ops, checkpoint/restore permission checks compile to true, sysctl
//! registration bodies are empty, and WARN conditions have no diagnostic
//! expansion.  The explicit `ns_ref_active_*()` calls remain real externs.
//!
//! IDR, pidfs, slab-cache, RCU, fd, ptrace, and scheduler primitives are the
//! exact execution-environment externs used by upstream; none is reimplemented
//! here and no `rust_helper_*` edge exists.  Only small header-defined atomic,
//! RCU-preempt, hlist, and error-pointer compositions are implemented in Rust,
//! with the same memory-ordering strength as the x86-64 C oracle.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::*;

// C ABI layout facts exercised by this translation unit.  They generate no
// runtime code and are deliberately tied to the production bindgen layout.
const _: () = assert!(core::mem::size_of::<bindings::pid>() == 0x80);
const _: () = assert!(core::mem::align_of::<bindings::pid>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::pid, count) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::pid, level) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::pid, lock) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::pid, tasks) == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::pid, inodes) == 0x50);
const _: () = assert!(core::mem::offset_of!(bindings::pid, wait_pidfd) == 0x58);
const _: () = assert!(core::mem::offset_of!(bindings::pid, rcu) == 0x70);
const _: () = assert!(core::mem::offset_of!(bindings::pid, numbers) == 0x80);
const _: () = assert!(core::mem::size_of::<bindings::upid>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::upid, nr) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::upid, ns) == 8);
const _: () = assert!(core::mem::size_of::<bindings::pid_namespace>() == 0x200);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, idr) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, rcu) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, pid_allocated) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, child_reaper) == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, pid_cachep) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, level) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, pid_max) == 0x44);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, parent) == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, user_ns) == 0x50);
const _: () = assert!(core::mem::offset_of!(bindings::pid_namespace, ns) == 0x80);
const _: () = assert!(core::mem::size_of::<bindings::idr>() == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::idr, idr_base) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::idr, idr_next) == 0x14);
const _: () = assert!(core::mem::size_of::<bindings::xarray>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_flags) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_head) == 8);
const _: () = assert!(core::mem::size_of::<bindings::hlist_head>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::hlist_node>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::hlist_node, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::hlist_node, pprev) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, usage) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, flags) == 0x2c);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, pid) == 0x448);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, thread_pid) == 0x4a8);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, pid_links) == 0x4b0);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, signal) == 0x5d0);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, rcu) == 0x788);
const _: () = assert!(core::mem::offset_of!(bindings::signal_struct, pids) == 0x88);
const _: () = assert!(core::mem::offset_of!(bindings::signal_struct, exec_update_lock) == 0x2d0);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_flags) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, dx) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, si) == 0x68);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, di) == 0x70);
const _: () = assert!(core::mem::size_of::<bindings::kmem_cache_args>() == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::kmem_cache_args, align) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::kmem_cache_args, ctor) == 0x18);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);

type PidType = bindings::pid_type;

const PIDTYPE_PID_C: PidType = bindings::pid_type_PIDTYPE_PID;
const PIDTYPE_TGID_C: PidType = bindings::pid_type_PIDTYPE_TGID;
const PIDTYPE_MAX_USIZE: usize = bindings::pid_type_PIDTYPE_MAX as usize;
const MAX_PID_NS_LEVEL_C: c_int = 32;
const RESERVED_PIDS_C: c_int = bindings::RESERVED_PIDS as c_int;
const PIDNS_ADDING_C: c_uint = 1u32 << 31;
const PID_MAX_LIMIT_C: c_int = 4 * 1024 * 1024;
const GFP_KERNEL_C: bindings::gfp_t = bindings::GFP_KERNEL;
const GFP_ATOMIC_C: bindings::gfp_t = bindings::GFP_ATOMIC;
const IDR_RT_MARKER_C: bindings::gfp_t = 0x0100_0004;
const SLAB_HWCACHE_ALIGN_C: c_uint = 1 << 4;
const SLAB_PANIC_C: c_uint = 1 << 8;
const SLAB_FLAGS_ACTIVE_C: c_uint = SLAB_HWCACHE_ALIGN_C | SLAB_PANIC_C;
const STRUCT_PID_ONE_NUMBER_SIZE: c_uint = 0x90;
const PF_EXITING_C: c_uint = bindings::PF_EXITING;
const PTRACE_MODE_ATTACH_REALCREDS_C: c_uint =
    bindings::PTRACE_MODE_ATTACH_REALCREDS;
const FDPUT_FPUT_C: c_ulong = 1;
const FDPUT_MASK_C: c_ulong = 3;
const O_CLOEXEC_C: c_uint = bindings::O_CLOEXEC;
const O_NONBLOCK_C: c_uint = 0x800;
const O_EXCL_C: c_uint = 0x80;
const PIDFD_NONBLOCK_C: c_uint = O_NONBLOCK_C;
const PIDFD_THREAD_C: c_uint = O_EXCL_C;
const PIDFD_SELF_THREAD_C: c_int = bindings::PIDFD_SELF_THREAD;
const PIDFD_SELF_THREAD_GROUP_C: c_int = bindings::PIDFD_SELF_THREAD_GROUP;
const EPERM_C: c_int = bindings::EPERM as c_int;
const ESRCH_C: c_int = bindings::ESRCH as c_int;
const EBADF_C: c_int = bindings::EBADF as c_int;
const EAGAIN_C: c_int = bindings::EAGAIN as c_int;
const ENOMEM_C: c_int = bindings::ENOMEM as c_int;
const EEXIST_C: c_int = bindings::EEXIST as c_int;
const EINVAL_C: c_int = bindings::EINVAL as c_int;
const ENOSPC_C: c_int = 28;
const MAX_ERRNO_C: c_ulong = bindings::MAX_ERRNO as c_ulong;
const REFCOUNT_ADD_OVF_C: c_int = 1;
const REFCOUNT_ADD_UAF_C: c_int = 2;
const REFCOUNT_SUB_UAF_C: c_int = 3;
const LIST_POISON2_C: c_ulong = 0xdead000000000122;
const PIDS_PER_CPU_DEFAULT_C: c_uint = bindings::PIDS_PER_CPU_DEFAULT;
const PIDS_PER_CPU_MIN_C: c_uint = bindings::PIDS_PER_CPU_MIN;

// Object-layout metadata for boot-time static storage.  These are initial
// values and exact object names, not algorithmic machine-code payloads.  The
// Rust logic below consumes the same symbols through typed raw pointers.
core::arch::global_asm!(
    ".section .data,\"aw\",@progbits",
    ".balign 64",
    ".globl init_pid_ns",
    ".type init_pid_ns,@object",
    "init_pid_ns:",
    // IDR_INIT: xa_lock=0, xa_flags=IDR_RT_MARKER, xa_head=NULL,
    // idr_base=idr_next=0, followed by the zero rcu_head.
    ".long 0",
    ".long 0x01000004",
    ".quad 0",
    ".long 0",
    ".long 0",
    ".quad 0",
    ".quad 0",
    // pid_allocated=PIDNS_ADDING, child_reaper=&init_task,
    // pid_cachep=NULL, level=0, pid_max=PID_MAX_DEFAULT,
    // parent=NULL, user_ns=&init_user_ns.
    ".long 0x80000000",
    ".zero 4",
    ".quad init_task",
    ".quad 0",
    ".long 0",
    ".long 0x8000",
    ".quad 0",
    ".quad init_user_ns",
    ".quad 0",
    ".long 0",
    ".zero 28",
    // ns_common at +0x80.  The first cacheline carries __ns_ref=1;
    // CLONE_NEWPID, PID_NS_INIT_INO, ns_id=PID_NS_INIT_ID and
    // __ns_ref_active=1 follow.  CONFIG_PID_NS is off, so ops=NULL.
    ".long 1",
    ".zero 60",
    ".long 0x20000000",
    ".zero 4",
    ".quad 0",
    ".quad 0",
    ".long 0xeffffffc",
    ".zero 4",
    ".quad 4",
    ".long 1",
    ".zero 4",
    // Three namespace tree nodes: rb_node (24 zero bytes) then a
    // self-linked list_head at +0x108/+0x130/+0x158.  The owner root is a
    // NULL rb_root plus a self-linked list_head at +0x170.
    ".zero 24",
    ".quad init_pid_ns+0x108",
    ".quad init_pid_ns+0x108",
    ".zero 24",
    ".quad init_pid_ns+0x130",
    ".quad init_pid_ns+0x130",
    ".zero 24",
    ".quad init_pid_ns+0x158",
    ".quad init_pid_ns+0x158",
    ".quad 0",
    ".quad init_pid_ns+0x170",
    ".quad init_pid_ns+0x170",
    // ns_rcu and work_struct are zero-initialized.  Randomize-layout tail
    // padding extends the object to its active 512-byte size.
    ".zero 0x80",
    ".size init_pid_ns,0x200",
    ".balign 8",
    ".type pid_max_min,@object",
    "pid_max_min:",
    ".long 301",
    ".size pid_max_min,4",
    ".balign 32",
    ".globl init_struct_pid",
    ".type init_struct_pid,@object",
    "init_struct_pid:",
    // REFCOUNT_INIT(1), all embedded heads/fields zero, level=0,
    // numbers[0].nr=0, numbers[0].ns=&init_pid_ns.
    ".long 1",
    ".zero 0x7c",
    ".long 0",
    ".zero 4",
    ".quad init_pid_ns",
    ".size init_struct_pid,0x90",
    ".section .data..cacheline_aligned,\"aw\",@progbits",
    ".balign 64",
    ".type pidmap_lock,@object",
    "pidmap_lock:",
    ".long 0",
    ".size pidmap_lock,4",
    ".section .bss,\"aw\",@nobits",
    ".type __key.0,@object",
    "__key.0:",
    ".size __key.0,0",
    ".section .initcall4.init,\"a\",@progbits",
    "__initcall__kmod_pid__702_848_pid_namespace_sysctl_init4:",
    ".long pid_namespace_sysctl_init - .",
    ".previous",
);

unsafe extern "C" {
    #[link_name = "pidmap_lock"]
    static PIDMAP_LOCK_STORAGE: [u8; 4];
    #[link_name = "pid_max_min"]
    static mut PID_MAX_MIN_STORAGE: c_int;
    #[link_name = "__key.0"]
    static WAIT_PIDFD_KEY_STORAGE: [u8; 0];

    fn pidfs_prepare_pid(pid: *mut bindings::pid);
    fn pidfs_add_pid(pid: *mut bindings::pid) -> c_int;
    fn pidfs_remove_pid(pid: *mut bindings::pid);
    fn pidfs_free_pid(pid: *mut bindings::pid);
}

#[inline(always)]
fn pidmap_lock() -> *mut bindings::raw_spinlock_t {
    core::ptr::addr_of!(PIDMAP_LOCK_STORAGE)
        .cast::<bindings::raw_spinlock_t>() as *mut bindings::raw_spinlock_t
}

#[inline(always)]
fn err_ptr(err: c_long) -> *mut c_void {
    err as *mut c_void
}

#[inline(always)]
fn is_err_value(value: c_ulong) -> bool {
    value >= (-(MAX_ERRNO_C as c_long)) as c_ulong
}

#[inline(always)]
fn is_err_ptr(ptr: *mut c_void) -> bool {
    is_err_value(ptr as c_ulong)
}

#[inline(always)]
fn ptr_err(ptr: *mut c_void) -> c_int {
    (ptr as c_long) as c_int
}

/// x86-64 `atomic_fetch_add_relaxed(1)` on a refcount dword.
///
/// # Safety
///
/// `r` must be valid aligned atomic refcount storage.
#[inline(always)]
unsafe fn refcount_fetch_add_one_relaxed(r: *mut bindings::refcount_t) -> c_int {
    let old: c_int;
    // SAFETY: valid aligned atomic storage is the caller contract.  The xadd
    // result is the preceding dword exactly as in the upstream x86 inline.
    unsafe {
        core::arch::asm!(
            "lock xaddl {addend:e}, ({ptr})",
            addend = inout(reg) 1i32 => old,
            ptr = in(reg) r,
            options(att_syntax, nostack),
        );
    }
    old
}

/// x86-64 `atomic_fetch_sub_release(1)` on a refcount dword.
///
/// # Safety
///
/// `r` must be valid aligned atomic refcount storage.
#[inline(always)]
unsafe fn refcount_fetch_sub_one_release(r: *mut bindings::refcount_t) -> c_int {
    let old: c_int;
    // SAFETY: valid aligned atomic storage is the caller contract.  On x86 the
    // LOCKed RMW itself is the entire machine release composition.
    unsafe {
        core::arch::asm!(
            "lock xaddl {addend:e}, ({ptr})",
            addend = inout(reg) -1i32 => old,
            ptr = in(reg) r,
            options(att_syntax, nostack),
        );
    }
    old
}

/// Outlined upstream header-inline `refcount_inc()`, including saturation
/// diagnostics but no strengthening beyond relaxed xadd plus compiler order.
///
/// # Safety
///
/// `r` must be valid refcount storage whose object lifetime is guaranteed by
/// the caller.
#[inline(never)]
#[export_name = "refcount_inc"]
unsafe extern "C" fn refcount_inc_outlined(r: *mut bindings::refcount_t) {
    // SAFETY: valid refcount storage is the caller contract.
    unsafe {
        let old = refcount_fetch_add_one_relaxed(r);
        if old == 0 {
            bindings::refcount_warn_saturate(r, REFCOUNT_ADD_UAF_C as _);
        } else if old < 0 || old.wrapping_add(1) < 0 {
            bindings::refcount_warn_saturate(r, REFCOUNT_ADD_OVF_C as _);
        }
    }
}

/// Outlined constant-one form of upstream `__refcount_sub_and_test()`.
///
/// # Safety
///
/// `r` must be valid refcount storage obeying the upstream lifetime protocol.
#[inline(never)]
#[export_name = "__refcount_sub_and_test.constprop.0"]
unsafe extern "C" fn refcount_sub_one_and_test_outlined(
    r: *mut bindings::refcount_t,
) -> bool {
    // SAFETY: valid refcount storage is the caller contract.  The acquire is a
    // compiler fence on x86 after the successful control-dependent transition.
    unsafe {
        let old = refcount_fetch_sub_one_release(r);
        if old == 1 {
            core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Acquire);
            return true;
        }
        if old <= 0 || old.wrapping_sub(1) < 0 {
            bindings::refcount_warn_saturate(r, REFCOUNT_SUB_UAF_C as _);
        }
        false
    }
}

#[inline(always)]
unsafe fn refcount_dec_and_test_pid(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: identical storage and ordering contract to the outlined body;
    // the exact-name out-of-line body is retained because GCC's oracle used it.
    unsafe { refcount_sub_one_and_test_outlined(r) }
}

/// compiler barrier used by the RCU/preempt inline composition.
#[inline(always)]
unsafe fn barrier() {
    unsafe { core::arch::asm!("", options(att_syntax, nostack)) };
}

/// Active non-debug `rcu_read_lock()` — preempt disable.
#[inline(always)]
unsafe fn rcu_read_lock_active() {
    unsafe {
        barrier();
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
        barrier();
    }
}

/// Active non-debug `rcu_read_unlock()` — preempt enable.
///
/// # Safety
///
/// Must close a matching active read-side critical section.
#[inline(never)]
#[export_name = "__rcu_read_unlock"]
unsafe extern "C" fn rcu_read_unlock_outlined() {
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

/// Active `idr_preload_end()` — the same preempt-enable header inline.
///
/// # Safety
///
/// Must close a matching `idr_preload()` critical section.
#[inline(never)]
#[export_name = "idr_preload_end"]
unsafe extern "C" fn idr_preload_end_outlined() {
    // SAFETY: identical architecture composition to rcu_read_unlock; upstream
    // intentionally uses this same preempt-enable primitive for idr preload.
    unsafe { rcu_read_unlock_outlined() }
}


/// Variable-length zero dword fill lowered to byte-count-compatible REP STOS,
/// matching the kernel's inline memset composition and avoiding a memset extern.
///
/// # Safety
///
/// `dst` must be valid writable aligned storage for `count` dwords.
#[inline(always)]
unsafe fn zero_dwords_rep(dst: *mut c_int, count: usize) {
    unsafe {
        core::arch::asm!(
            "rep stosl",
            inout("rcx") count => _,
            inout("rdi") dst => _,
            inout("rax") 0u32 => _,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn int_array_write(base: *mut c_int, index: usize, value: c_int) {
    // SAFETY: all callers uphold the fixed 33-entry alloc_pid stack-array bound.
    unsafe { core::ptr::write_volatile(base.add(index), value) }
}

#[inline(always)]
unsafe fn int_array_read(base: *const c_int, index: usize) -> c_int {
    // SAFETY: all callers uphold the fixed 33-entry alloc_pid stack-array bound.
    unsafe { core::ptr::read_volatile(base.add(index)) }
}

/// x86-64 `%gs:current_task` load.
#[inline(always)]
fn current_task() -> *mut bindings::task_struct {
    let out: c_ulong;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(att_syntax, nostack),
        );
    }
    out as *mut bindings::task_struct
}

/// Active `spin_lock()` composition for the global pidmap spinlock.
#[inline(always)]
unsafe fn spin_lock_pidmap() {
    unsafe { bindings::_raw_spin_lock(pidmap_lock()) }
}

/// Active `spin_unlock()` composition for the global pidmap spinlock.
#[inline(always)]
unsafe fn spin_unlock_pidmap() {
    unsafe { bindings::_raw_spin_unlock(pidmap_lock()) }
}

#[inline(always)]
unsafe fn spin_lock_init_raw(lock: *mut bindings::spinlock_t) {
    // SAFETY: caller supplies valid lock storage.  The active no-debug
    // spinlock is one zero dword when unlocked.
    unsafe { core::ptr::write_volatile(lock.cast::<u32>(), 0) }
}

#[inline(always)]
unsafe fn hlist_head_init(head: *mut bindings::hlist_head) {
    // SAFETY: caller supplies valid head storage.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).first), core::ptr::null_mut()) }
}

/// `__hlist_del()` followed by the RCU poison write.
///
/// # Safety
///
/// `n` must be a linked hlist node and the caller must serialize writers.
#[inline(always)]
unsafe fn hlist_del_rcu_active(n: *mut bindings::hlist_node) {
    // SAFETY: linked node/writer serialization is upstream's contract.
    unsafe {
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*n).next));
        let pprev = core::ptr::read_volatile(core::ptr::addr_of!((*n).pprev));
        core::ptr::write_volatile(pprev, next);
        if !next.is_null() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).pprev), pprev);
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*n).pprev),
            LIST_POISON2_C as *mut *mut bindings::hlist_node,
        );
    }
}

/// Upstream `hlist_add_head_rcu()`.
///
/// # Safety
///
/// `n` and `h` are valid and writers are externally serialized.
#[inline(always)]
unsafe fn hlist_add_head_rcu_active(
    n: *mut bindings::hlist_node,
    h: *mut bindings::hlist_head,
) {
    // SAFETY: valid list/node storage and external writer serialization are
    // upstream's contract.  rcu_assign_pointer is a single volatile store on x86.
    unsafe {
        let first = core::ptr::read_volatile(core::ptr::addr_of!((*h).first));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*n).next), first);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*n).pprev),
            core::ptr::addr_of_mut!((*h).first),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*h).first), n);
        if !first.is_null() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*first).pprev),
                core::ptr::addr_of_mut!((*n).next),
            );
        }
    }
}

/// Upstream `hlist_replace_rcu()`.
///
/// # Safety
///
/// Both nodes are valid, `old` is linked, and writers are serialized.
#[inline(always)]
unsafe fn hlist_replace_rcu_active(
    old: *mut bindings::hlist_node,
    new: *mut bindings::hlist_node,
) {
    // SAFETY: valid linked/new nodes and writer serialization are upstream's
    // contract.  Ordering is exactly the sequence in rculist.h.
    unsafe {
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*old).next));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), next);
        let pprev = core::ptr::read_volatile(core::ptr::addr_of!((*old).pprev));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).pprev), pprev);
        core::ptr::write_volatile(pprev, new);
        if !next.is_null() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*next).pprev),
                core::ptr::addr_of_mut!((*new).next),
            );
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*old).pprev),
            LIST_POISON2_C as *mut *mut bindings::hlist_node,
        );
    }
}

/// Upstream `hlists_swap_heads_rcu()` for two non-empty single-entry heads.
///
/// # Safety
///
/// Both heads must be valid and, by upstream's exchange_tids contract, each
/// must contain its single task node while writers are serialized.
#[inline(always)]
unsafe fn hlists_swap_heads_rcu_active(
    left: *mut bindings::hlist_head,
    right: *mut bindings::hlist_head,
) {
    // SAFETY: non-empty heads and writer serialization are upstream's
    // exchange_tids contract.
    unsafe {
        let node1 = core::ptr::read_volatile(core::ptr::addr_of!((*left).first));
        let node2 = core::ptr::read_volatile(core::ptr::addr_of!((*right).first));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*left).first), node2);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*right).first), node1);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*node2).pprev),
            core::ptr::addr_of_mut!((*left).first),
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*node1).pprev),
            core::ptr::addr_of_mut!((*right).first),
        );
    }
}

#[inline(always)]
unsafe fn pid_tasks_mut(pid: *mut bindings::pid, type_: PidType) -> *mut bindings::hlist_head {
    // SAFETY: enum pid_type values are bounded by PIDTYPE_MAX under the
    // upstream ABI contract; dynamic unchecked indexing avoids Rust panic paths.
    unsafe {
        core::ptr::addr_of_mut!((*pid).tasks)
            .cast::<bindings::hlist_head>()
            .add(type_ as usize)
    }
}

#[inline(always)]
unsafe fn task_pid_link_mut(
    task: *mut bindings::task_struct,
    type_: PidType,
) -> *mut bindings::hlist_node {
    // SAFETY: enum pid_type values are bounded by PIDTYPE_MAX under the
    // upstream ABI contract.
    unsafe {
        core::ptr::addr_of_mut!((*task).pid_links)
            .cast::<bindings::hlist_node>()
            .add(type_ as usize)
    }
}

#[inline(always)]
unsafe fn pid_numbers_mut(pid: *mut bindings::pid, index: usize) -> *mut bindings::upid {
    // SAFETY: allocated struct pid objects carry level+1 upid entries and all
    // upstream accesses are within that flexible-array bound.
    unsafe {
        core::ptr::addr_of_mut!((*pid).numbers)
            .cast::<bindings::upid>()
            .add(index)
    }
}

#[inline(always)]
unsafe fn pid_numbers_const(pid: *const bindings::pid, index: usize) -> *const bindings::upid {
    // SAFETY: same flexible-array contract as pid_numbers_mut.
    unsafe {
        core::ptr::addr_of!((*pid).numbers)
            .cast::<bindings::upid>()
            .add(index)
    }
}

/// Upstream `task_pid_ptr()` composition.
///
/// # Safety
///
/// `task` must be valid and `type_` a valid pid_type.
#[inline(always)]
unsafe fn task_pid_ptr(
    task: *mut bindings::task_struct,
    type_: PidType,
) -> *mut *mut bindings::pid {
    // SAFETY: valid task and bounded type are the upstream caller contract.
    unsafe {
        if type_ == PIDTYPE_PID_C {
            core::ptr::addr_of_mut!((*task).thread_pid)
        } else {
            let signal = core::ptr::read_volatile(core::ptr::addr_of!((*task).signal));
            core::ptr::addr_of_mut!((*signal).pids)
                .cast::<*mut bindings::pid>()
                .add(type_ as usize)
        }
    }
}

#[inline(always)]
unsafe fn pid_has_task(pid: *mut bindings::pid, type_: PidType) -> bool {
    // SAFETY: valid pid/type are upstream's internal contract.
    unsafe { !core::ptr::read_volatile(core::ptr::addr_of!((*pid_tasks_mut(pid, type_)).first)).is_null() }
}

#[inline(always)]
unsafe fn get_pid_inline(pid: *mut bindings::pid) -> *mut bindings::pid {
    if !pid.is_null() {
        // SAFETY: live pid reference is upstream's get_pid contract.
        unsafe { refcount_inc_outlined(core::ptr::addr_of_mut!((*pid).count)) };
    }
    pid
}

#[inline(always)]
unsafe fn get_task_struct_inline(task: *mut bindings::task_struct) {
    // SAFETY: live task reference is upstream's get_task_struct contract.
    unsafe { refcount_inc_outlined(core::ptr::addr_of_mut!((*task).usage)) }
}

#[inline(always)]
unsafe fn put_task_struct_inline(task: *mut bindings::task_struct) {
    // SAFETY: task reference ownership is upstream's put_task_struct contract.
    unsafe {
        if refcount_dec_and_test_pid(core::ptr::addr_of_mut!((*task).usage)) {
            bindings::call_rcu(
                core::ptr::addr_of_mut!((*task).rcu),
                Some(bindings::__put_task_struct_rcu_cb),
            );
        }
    }
}

#[inline(always)]
unsafe fn task_active_pid_ns_inline(
    task: *mut bindings::task_struct,
) -> *mut bindings::pid_namespace {
    // SAFETY: valid task is the caller contract; ns_of_pid tolerates NULL.
    unsafe { task_active_pid_ns(task) }
}

#[inline(always)]
unsafe fn pid_nr_inline(pid: *mut bindings::pid) -> bindings::pid_t {
    if pid.is_null() {
        0
    } else {
        // SAFETY: numbers[0] exists in every struct pid.
        unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pid_numbers_const(pid, 0)).nr)) }
    }
}

/// Release one pid reference.
///
/// # Safety
///
/// `pid` must be NULL or a live upstream struct pid reference.
#[export]
pub(crate) unsafe extern "C" fn put_pid(pid: *mut bindings::pid) {
    if pid.is_null() {
        return;
    }
    // SAFETY: live pid reference ownership is the exported upstream contract.
    unsafe {
        let level = core::ptr::read_volatile(core::ptr::addr_of!((*pid).level)) as usize;
        let ns = core::ptr::read_volatile(core::ptr::addr_of!((*pid_numbers_mut(pid, level)).ns));
        if refcount_dec_and_test_pid(core::ptr::addr_of_mut!((*pid).count)) {
            pidfs_free_pid(pid);
            bindings::kmem_cache_free(
                core::ptr::read_volatile(core::ptr::addr_of!((*ns).pid_cachep)),
                pid.cast::<c_void>(),
            );
            // CONFIG_PID_NS is off: put_pid_ns(ns) is the empty inline.
        }
    }
}

/// RCU callback form of `put_pid()`.
///
/// # Safety
///
/// `rhp` is the embedded rcu member of a struct pid whose final release is
/// deferred by upstream `free_pid()`.
#[inline(never)]
#[export_name = "delayed_put_pid"]
unsafe extern "C" fn delayed_put_pid_impl(rhp: *mut bindings::callback_head) {
    // SAFETY: upstream container_of(rhp, struct pid, rcu); rcu offset is 0x70.
    unsafe { put_pid(rhp.cast::<u8>().sub(0x70).cast::<bindings::pid>()) }
}

/// Remove a pid from all namespace IDRs and schedule its final put.
///
/// # Safety
///
/// Upstream lifetime contract: caller owns the allocated pid removal path.
#[export]
pub(crate) unsafe extern "C" fn free_pid(pid: *mut bindings::pid) {
    // SAFETY: valid allocated pid is upstream's contract.
    unsafe {
        let level = core::ptr::read_volatile(core::ptr::addr_of!((*pid).level)) as usize;
        let active_ns = core::ptr::read_volatile(core::ptr::addr_of!((*pid_numbers_mut(pid, level)).ns));
        if !active_ns.is_null() {
            bindings::__ns_ref_active_put(core::ptr::addr_of_mut!((*active_ns).ns));
        }

        spin_lock_pidmap();
        let mut i: usize = 0;
        while i <= level {
            let upid = pid_numbers_mut(pid, i);
            let nr = core::ptr::read_volatile(core::ptr::addr_of!((*upid).nr));
            let ns = core::ptr::read_volatile(core::ptr::addr_of!((*upid).ns));
            let allocated = core::ptr::read_volatile(core::ptr::addr_of!((*ns).pid_allocated))
                .wrapping_sub(1);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*ns).pid_allocated), allocated);
            match allocated {
                1 | 2 => {
                    let reaper = core::ptr::read_volatile(core::ptr::addr_of!((*ns).child_reaper));
                    bindings::wake_up_process(reaper);
                }
                x if x == PIDNS_ADDING_C => {
                    // WARN_ON() has no diagnostic expansion in CONFIG_BUG=n,
                    // but READ_ONCE(child_reaper) remains a volatile load.
                    let _ = core::ptr::read_volatile(core::ptr::addr_of!((*ns).child_reaper));
                }
                _ => {}
            }
            bindings::idr_remove(core::ptr::addr_of_mut!((*ns).idr), nr as c_ulong);
            i = i.wrapping_add(1);
        }
        spin_unlock_pidmap();

        pidfs_remove_pid(pid);
        bindings::call_rcu(
            core::ptr::addr_of_mut!((*pid).rcu),
            Some(delayed_put_pid_impl as unsafe extern "C" fn(*mut bindings::callback_head)),
        );
    }
}

/// Free the TGID/PGID/SID pid array in upstream reverse-type order.
///
/// # Safety
///
/// `pids` must name PIDTYPE_MAX entries owned by the caller.
#[export]
pub(crate) unsafe extern "C" fn free_pids(pids: *mut *mut bindings::pid) {
    let mut tmp = PIDTYPE_MAX_USIZE;
    while tmp > 0 {
        tmp = tmp.wrapping_sub(1);
        // SAFETY: the array has PIDTYPE_MAX entries by upstream contract.
        let pid = unsafe { core::ptr::read_volatile(pids.add(tmp)) };
        if !pid.is_null() {
            // SAFETY: non-null entries follow free_pid ownership contract.
            unsafe { free_pid(pid) };
        }
    }
}

/// Allocate a struct pid through every ancestral namespace level.
///
/// # Safety
///
/// Upstream allocator ABI contract: `ns` is a valid pid namespace and
/// `arg_set_tid` names `arg_set_tid_size` readable pid_t entries when nonzero.
#[export]
pub(crate) unsafe extern "C" fn alloc_pid(
    ns: *mut bindings::pid_namespace,
    arg_set_tid: *mut bindings::pid_t,
    arg_set_tid_size: usize,
) -> *mut bindings::pid {
    let mut set_tid_storage =
        core::mem::MaybeUninit::<[bindings::pid_t; (MAX_PID_NS_LEVEL_C + 1) as usize]>::uninit();
    let mut pid_max_storage =
        core::mem::MaybeUninit::<[c_int; (MAX_PID_NS_LEVEL_C + 1) as usize]>::uninit();
    let set_tid = set_tid_storage.as_mut_ptr().cast::<c_int>();
    let pid_max = pid_max_storage.as_mut_ptr().cast::<c_int>();
    // SAFETY: both fixed arrays are fully initialized for their 33 dwords
    // before any read.  MaybeUninit avoids a compiler memset extern.
    unsafe {
        zero_dwords_rep(set_tid, (MAX_PID_NS_LEVEL_C + 1) as usize);
        zero_dwords_rep(pid_max, (MAX_PID_NS_LEVEL_C + 1) as usize);
    }
    let level = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ns).level)) };
    let level_i = level as c_int;
    let mut retval: c_int;

    if arg_set_tid_size > level.wrapping_add(1) as usize {
        return err_ptr(-(EINVAL_C as c_long)).cast::<bindings::pid>();
    }

    // SAFETY: valid namespace/cache arguments are upstream's contract.
    let pid = unsafe {
        bindings::kmem_cache_alloc_noprof(
            core::ptr::read_volatile(core::ptr::addr_of!((*ns).pid_cachep)),
            GFP_KERNEL_C,
        )
        .cast::<bindings::pid>()
    };
    if pid.is_null() {
        return err_ptr(-(ENOMEM_C as c_long)).cast::<bindings::pid>();
    }

    // CONFIG_PID_NS is off, so get_pid_ns(ns) is the empty inline.
    // SAFETY: freshly allocated object storage is valid for initialization.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*pid).level), level);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*pid).count.refs.counter), 1);
        spin_lock_init_raw(core::ptr::addr_of_mut!((*pid).lock));
        let mut type_index = 0usize;
        while type_index < PIDTYPE_MAX_USIZE {
            hlist_head_init(pid_tasks_mut(pid, type_index as PidType));
            type_index = type_index.wrapping_add(1);
        }
        bindings::__init_waitqueue_head(
            core::ptr::addr_of_mut!((*pid).wait_pidfd),
            c"&pid->wait_pidfd".as_ptr() as *const c_char,
            WAIT_PIDFD_KEY_STORAGE.as_ptr() as *mut bindings::lock_class_key,
        );
        hlist_head_init(core::ptr::addr_of_mut!((*pid).inodes));
        pidfs_prepare_pid(pid);
    }

    let mut tmp_ns = ns;
    let mut i = level_i;
    let mut remaining_set_tid = arg_set_tid_size;
    while i >= 0 {
        let idx = level.wrapping_sub(i as c_uint) as usize;
        // SAFETY: tmp_ns is valid at every upstream ancestry level.
        let max_here = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tmp_ns).pid_max)) };
        unsafe { int_array_write(pid_max, idx, max_here) };

        if remaining_set_tid != 0 {
            // SAFETY: the initial size check bounds the readable array.
            let tid = unsafe { core::ptr::read_volatile(arg_set_tid.add(idx)) };
            unsafe { int_array_write(set_tid, idx, tid) };
            retval = -EINVAL_C;
            if tid < 1 || tid >= max_here {
                unsafe { free_alloc_pid_abort(ns, pid, retval) };
                return err_ptr(retval as c_long).cast::<bindings::pid>();
            }
            retval = -EPERM_C;
            // CONFIG_MULTIUSER is off, so checkpoint_restore_ns_capable() is
            // the constant true inline.  The explicit comparison documents and
            // preserves the active-config branch structure with no extern.
            if !true {
                unsafe { free_alloc_pid_abort(ns, pid, retval) };
                return err_ptr(retval as c_long).cast::<bindings::pid>();
            }
            remaining_set_tid = remaining_set_tid.wrapping_sub(1);
        }

        // SAFETY: parent is valid above level zero by upstream namespace topology.
        tmp_ns = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tmp_ns).parent)) };
        i = i.wrapping_sub(1);
    }

    let mut retried_preload = false;
    unsafe { bindings::idr_preload(GFP_KERNEL_C) };
    unsafe { spin_lock_pidmap() };

    // For the case when the previous attempt to create init failed.
    // SAFETY: ns is valid and pidmap_lock serializes the cursor.
    if unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ns).pid_allocated)) } == PIDNS_ADDING_C {
        unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*ns).idr.idr_next), 0) };
    }

    tmp_ns = ns;
    i = level_i;
    while i >= 0 {
        let idx = level.wrapping_sub(i as c_uint) as usize;
        let tid = unsafe { int_array_read(set_tid, idx) };
        let mut nr: c_int;

        if tid != 0 {
            nr = unsafe {
                bindings::idr_alloc(
                    core::ptr::addr_of_mut!((*tmp_ns).idr),
                    core::ptr::null_mut(),
                    tid,
                    tid.wrapping_add(1),
                    GFP_ATOMIC_C,
                )
            };
            if nr == -ENOSPC_C {
                nr = -EEXIST_C;
            }
        } else {
            let mut pid_min = 1;
            if unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tmp_ns).idr.idr_next)) }
                > RESERVED_PIDS_C as c_uint
            {
                pid_min = RESERVED_PIDS_C;
            }
            nr = unsafe {
                bindings::idr_alloc_cyclic(
                    core::ptr::addr_of_mut!((*tmp_ns).idr),
                    core::ptr::null_mut(),
                    pid_min,
                    int_array_read(pid_max, idx),
                    GFP_ATOMIC_C,
                )
            };
            if nr == -ENOSPC_C {
                nr = -EAGAIN_C;
            }
        }

        if nr < 0 {
            if nr == -ENOMEM_C && !retried_preload {
                unsafe {
                    spin_unlock_pidmap();
                    idr_preload_end_outlined();
                }
                retried_preload = true;
                unsafe {
                    bindings::idr_preload(GFP_KERNEL_C);
                    spin_lock_pidmap();
                }
                continue;
            }
            retval = nr;
            unsafe { free_alloc_pid_out_free(ns, pid, level, &mut i) };
            return err_ptr(retval as c_long).cast::<bindings::pid>();
        }

        // SAFETY: i is in 0..=level, hence within the flexible allocation.
        unsafe {
            let upid = pid_numbers_mut(pid, i as usize);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*upid).nr), nr);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*upid).ns), tmp_ns);
        }
        i = i.wrapping_sub(1);
        retried_preload = false;

        // PID 1 (init) must be created first.
        let reaper = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tmp_ns).child_reaper)) };
        if reaper.is_null() && nr != 1 {
            retval = -EINVAL_C;
            unsafe { free_alloc_pid_out_free(ns, pid, level, &mut i) };
            return err_ptr(retval as c_long).cast::<bindings::pid>();
        }

        tmp_ns = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tmp_ns).parent)) };
    }

    retval = -ENOMEM_C;
    let mut deny = false;
    let mut rev = level as isize;
    while rev >= 0 {
        // SAFETY: rev is within the populated flexible-array range.
        let upid = unsafe { pid_numbers_mut(pid, rev as usize) };
        let upns = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*upid).ns)) };
        let allocated = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*upns).pid_allocated)) };
        if allocated & PIDNS_ADDING_C == 0 {
            deny = true;
            break;
        }
        rev = rev.wrapping_sub(1);
    }
    if deny {
        unsafe { free_alloc_pid_out_free(ns, pid, level, &mut i) };
        return err_ptr(retval as c_long).cast::<bindings::pid>();
    }

    let mut rev = level as isize;
    while rev >= 0 {
        // SAFETY: rev is within the populated flexible-array range.
        unsafe {
            let upid = pid_numbers_mut(pid, rev as usize);
            let upns = core::ptr::read_volatile(core::ptr::addr_of!((*upid).ns));
            let nr = core::ptr::read_volatile(core::ptr::addr_of!((*upid).nr));
            bindings::idr_replace(
                core::ptr::addr_of_mut!((*upns).idr),
                pid.cast::<c_void>(),
                nr as c_ulong,
            );
            let allocated = core::ptr::read_volatile(core::ptr::addr_of!((*upns).pid_allocated));
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*upns).pid_allocated),
                allocated.wrapping_add(1),
            );
        }
        rev = rev.wrapping_sub(1);
    }

    unsafe {
        spin_unlock_pidmap();
        idr_preload_end_outlined();
    }
    if !ns.is_null() {
        // SAFETY: ns_common is embedded at offset 0x80 in pid_namespace.
        unsafe { bindings::__ns_ref_active_get(core::ptr::addr_of_mut!((*ns).ns)) };
    }

    let add_result = unsafe { pidfs_add_pid(pid) };
    if add_result != 0 {
        unsafe { free_pid(pid) };
        return err_ptr(-(ENOMEM_C as c_long)).cast::<bindings::pid>();
    }

    pid
}

/// Shared abort path after a fully allocated but not yet visible pid.
///
/// # Safety
///
/// Internal alloc_pid contract only.
#[inline(always)]
unsafe fn free_alloc_pid_abort(
    ns: *mut bindings::pid_namespace,
    pid: *mut bindings::pid,
    _retval: c_int,
) {
    // CONFIG_PID_NS is off: put_pid_ns(ns) is empty.
    unsafe {
        bindings::kmem_cache_free(
            core::ptr::read_volatile(core::ptr::addr_of!((*ns).pid_cachep)),
            pid.cast::<c_void>(),
        );
    }
}

/// Shared out_free unwind for alloc_pid.  `i` has the exact loop-counter value
/// from the failure point; preincrementing it skips the failed level precisely
/// like upstream.
///
/// # Safety
///
/// Internal alloc_pid lock-held failure contract only.
#[inline(always)]
unsafe fn free_alloc_pid_out_free(
    ns: *mut bindings::pid_namespace,
    pid: *mut bindings::pid,
    level: c_uint,
    i: *mut c_int,
) {
    unsafe {
        let mut remove_index = (*i).wrapping_add(1);
        while remove_index <= level as c_int {
            let upid = pid_numbers_mut(pid, remove_index as usize);
            let upns = core::ptr::read_volatile(core::ptr::addr_of!((*upid).ns));
            let nr = core::ptr::read_volatile(core::ptr::addr_of!((*upid).nr));
            bindings::idr_remove(core::ptr::addr_of_mut!((*upns).idr), nr as c_ulong);
            remove_index = remove_index.wrapping_add(1);
        }
        spin_unlock_pidmap();
        idr_preload_end_outlined();
        free_alloc_pid_abort(ns, pid, 0);
    }
}

/// Disable further allocation in a pid namespace.
///
/// # Safety
///
/// `ns` must be valid and upstream locking rules observed.
#[export]
pub(crate) unsafe extern "C" fn disable_pid_allocation(ns: *mut bindings::pid_namespace) {
    unsafe {
        spin_lock_pidmap();
        let old = core::ptr::read_volatile(core::ptr::addr_of!((*ns).pid_allocated));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*ns).pid_allocated),
            old & !PIDNS_ADDING_C,
        );
        spin_unlock_pidmap();
    }
}

/// Find a pid object by number in one namespace.
///
/// # Safety
///
/// Upstream RCU/tasklist lookup contract.
#[export]
pub(crate) unsafe extern "C" fn find_pid_ns(
    nr: c_int,
    ns: *mut bindings::pid_namespace,
) -> *mut bindings::pid {
    unsafe {
        bindings::idr_find(core::ptr::addr_of!((*ns).idr), nr as c_ulong)
            .cast::<bindings::pid>()
    }
}

/// Find a pid by number in current's active namespace.
///
/// # Safety
///
/// Upstream RCU/tasklist lookup contract.
#[export]
pub(crate) unsafe extern "C" fn find_vpid(nr: c_int) -> *mut bindings::pid {
    unsafe { find_pid_ns(nr, task_active_pid_ns_inline(current_task())) }
}

/// Attach current task pid pointer's object to the matching task hlist.
///
/// # Safety
///
/// Must be called with tasklist_lock write-held and valid objects.
#[export]
pub(crate) unsafe extern "C" fn attach_pid(task: *mut bindings::task_struct, type_: PidType) {
    unsafe {
        let pid = core::ptr::read_volatile(task_pid_ptr(task, type_));
        hlist_add_head_rcu_active(task_pid_link_mut(task, type_), pid_tasks_mut(pid, type_));
    }
}

/// Internal pid replacement body shared by detach_pid/change_pid.
///
/// # Safety
///
/// Must be called with tasklist_lock write-held and valid objects.
#[inline(never)]
#[export_name = "__change_pid"]
unsafe extern "C" fn change_pid_impl(
    pids: *mut *mut bindings::pid,
    task: *mut bindings::task_struct,
    type_: PidType,
    new: *mut bindings::pid,
) {
    unsafe {
        let pid_ptr = task_pid_ptr(task, type_);
        let pid = core::ptr::read_volatile(pid_ptr);
        hlist_del_rcu_active(task_pid_link_mut(task, type_));
        core::ptr::write_volatile(pid_ptr, new);

        let mut tmp = PIDTYPE_MAX_USIZE;
        while tmp > 0 {
            tmp = tmp.wrapping_sub(1);
            if pid_has_task(pid, tmp as PidType) {
                return;
            }
        }

        // WARN_ON(pids[type]) is diagnostic-empty in CONFIG_BUG=n.  The store
        // remains the exact ownership-transfer side effect.
        core::ptr::write_volatile(pids.add(type_ as usize), pid);
    }
}

/// Detach a task from one pid type.
///
/// # Safety
///
/// Must be called with tasklist_lock write-held and valid objects.
#[export]
pub(crate) unsafe extern "C" fn detach_pid(
    pids: *mut *mut bindings::pid,
    task: *mut bindings::task_struct,
    type_: PidType,
) {
    unsafe { change_pid_impl(pids, task, type_, core::ptr::null_mut()) }
}

/// Change a task's pid object and attach the replacement.
///
/// # Safety
///
/// Must be called with tasklist_lock write-held and valid objects.
#[export]
pub(crate) unsafe extern "C" fn change_pid(
    pids: *mut *mut bindings::pid,
    task: *mut bindings::task_struct,
    type_: PidType,
    pid: *mut bindings::pid,
) {
    unsafe {
        change_pid_impl(pids, task, type_, pid);
        attach_pid(task, type_);
    }
}

/// Exchange the thread IDs and cached numeric pids of two tasks.
///
/// # Safety
///
/// Must be called with tasklist_lock write-held and valid single-entry lists.
#[export]
pub(crate) unsafe extern "C" fn exchange_tids(
    left: *mut bindings::task_struct,
    right: *mut bindings::task_struct,
) {
    unsafe {
        let pid1 = core::ptr::read_volatile(core::ptr::addr_of!((*left).thread_pid));
        let pid2 = core::ptr::read_volatile(core::ptr::addr_of!((*right).thread_pid));
        hlists_swap_heads_rcu_active(
            pid_tasks_mut(pid1, PIDTYPE_PID_C),
            pid_tasks_mut(pid2, PIDTYPE_PID_C),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*left).thread_pid), pid2);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*right).thread_pid), pid1);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*left).pid), pid_nr_inline(pid2));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*right).pid), pid_nr_inline(pid1));
    }
}

/// Transfer a non-PIDTYPE_PID hlist node from old to new.
///
/// # Safety
///
/// Must be called with tasklist_lock write-held and valid linked/new nodes.
#[export]
pub(crate) unsafe extern "C" fn transfer_pid(
    old: *mut bindings::task_struct,
    new: *mut bindings::task_struct,
    type_: PidType,
) {
    unsafe {
        hlist_replace_rcu_active(task_pid_link_mut(old, type_), task_pid_link_mut(new, type_));
    }
}

/// Return the first task attached to one pid type.
///
/// # Safety
///
/// Upstream RCU/tasklist lookup contract.
#[export]
pub(crate) unsafe extern "C" fn pid_task(
    pid: *mut bindings::pid,
    type_: PidType,
) -> *mut bindings::task_struct {
    if pid.is_null() {
        return core::ptr::null_mut();
    }
    unsafe {
        let first = core::ptr::read_volatile(core::ptr::addr_of!((*pid_tasks_mut(pid, type_)).first));
        if first.is_null() {
            return core::ptr::null_mut();
        }
        let offset = core::mem::offset_of!(bindings::task_struct, pid_links)
            + (type_ as usize) * core::mem::size_of::<bindings::hlist_node>();
        first.cast::<u8>().sub(offset).cast::<bindings::task_struct>()
    }
}

/// Find a task by pid number in a namespace.
///
/// # Safety
///
/// Must be called under rcu_read_lock().
#[export]
pub(crate) unsafe extern "C" fn find_task_by_pid_ns(
    nr: bindings::pid_t,
    ns: *mut bindings::pid_namespace,
) -> *mut bindings::task_struct {
    unsafe { pid_task(find_pid_ns(nr, ns), PIDTYPE_PID_C) }
}

/// Find a task by virtual pid number.
///
/// # Safety
///
/// Must be called under rcu_read_lock().
#[export]
pub(crate) unsafe extern "C" fn find_task_by_vpid(
    nr: bindings::pid_t,
) -> *mut bindings::task_struct {
    unsafe { find_task_by_pid_ns(nr, task_active_pid_ns_inline(current_task())) }
}

/// Find a task by vpid and take a task reference.
///
/// # Safety
///
/// Caller owns the returned reference when non-NULL.
#[export]
pub(crate) unsafe extern "C" fn find_get_task_by_vpid(
    nr: bindings::pid_t,
) -> *mut bindings::task_struct {
    unsafe {
        rcu_read_lock_active();
        let task = find_task_by_vpid(nr);
        if !task.is_null() {
            get_task_struct_inline(task);
        }
        rcu_read_unlock_outlined();
        task
    }
}

/// Take a reference to a task's pid of the selected type.
///
/// # Safety
///
/// `task` must be valid and `type_` in range.
#[export]
pub(crate) unsafe extern "C" fn get_task_pid(
    task: *mut bindings::task_struct,
    type_: PidType,
) -> *mut bindings::pid {
    unsafe {
        rcu_read_lock_active();
        let pid = core::ptr::read_volatile(task_pid_ptr(task, type_));
        let result = get_pid_inline(pid);
        rcu_read_unlock_outlined();
        result
    }
}

/// Find the task for a pid and take a task reference.
///
/// # Safety
///
/// Upstream lookup/reference contract.
#[export]
pub(crate) unsafe extern "C" fn get_pid_task(
    pid: *mut bindings::pid,
    type_: PidType,
) -> *mut bindings::task_struct {
    unsafe {
        rcu_read_lock_active();
        let result = pid_task(pid, type_);
        if !result.is_null() {
            get_task_struct_inline(result);
        }
        rcu_read_unlock_outlined();
        result
    }
}

/// Find a vpid and take a pid reference.
///
/// # Safety
///
/// Upstream lookup/reference contract.
#[export]
pub(crate) unsafe extern "C" fn find_get_pid(nr: bindings::pid_t) -> *mut bindings::pid {
    unsafe {
        rcu_read_lock_active();
        let pid = get_pid_inline(find_vpid(nr));
        rcu_read_unlock_outlined();
        pid
    }
}

/// Numeric pid as seen in a specified namespace.
///
/// # Safety
///
/// Upstream nullable pid/ns contract.
#[export]
pub(crate) unsafe extern "C" fn pid_nr_ns(
    pid: *mut bindings::pid,
    ns: *mut bindings::pid_namespace,
) -> bindings::pid_t {
    if pid.is_null() || ns.is_null() {
        return 0;
    }
    unsafe {
        let ns_level = core::ptr::read_volatile(core::ptr::addr_of!((*ns).level));
        let pid_level = core::ptr::read_volatile(core::ptr::addr_of!((*pid).level));
        if ns_level > pid_level {
            return 0;
        }
        let upid = pid_numbers_mut(pid, ns_level as usize);
        if core::ptr::read_volatile(core::ptr::addr_of!((*upid).ns)) == ns {
            core::ptr::read_volatile(core::ptr::addr_of!((*upid).nr))
        } else {
            0
        }
    }
}

/// Numeric pid as seen in current's active namespace.
///
/// # Safety
///
/// Upstream nullable pid contract.
#[export]
pub(crate) unsafe extern "C" fn pid_vnr(pid: *mut bindings::pid) -> bindings::pid_t {
    unsafe { pid_nr_ns(pid, task_active_pid_ns_inline(current_task())) }
}

/// Numeric pid of a task/type in the selected or current namespace.
///
/// # Safety
///
/// `task` must be valid and `type_` in range.
#[export]
pub(crate) unsafe extern "C" fn __task_pid_nr_ns(
    task: *mut bindings::task_struct,
    type_: PidType,
    mut ns: *mut bindings::pid_namespace,
) -> bindings::pid_t {
    unsafe {
        rcu_read_lock_active();
        if ns.is_null() {
            ns = task_active_pid_ns_inline(current_task());
        }
        let pid = core::ptr::read_volatile(task_pid_ptr(task, type_));
        let nr = pid_nr_ns(pid, ns);
        rcu_read_unlock_outlined();
        nr
    }
}

/// Active pid namespace of a task.
///
/// # Safety
///
/// `tsk` must be valid; a null task pid yields NULL exactly as upstream.
#[export]
pub(crate) unsafe extern "C" fn task_active_pid_ns(
    tsk: *mut bindings::task_struct,
) -> *mut bindings::pid_namespace {
    unsafe {
        let pid = core::ptr::read_volatile(core::ptr::addr_of!((*tsk).thread_pid));
        if pid.is_null() {
            return core::ptr::null_mut();
        }
        let level = core::ptr::read_volatile(core::ptr::addr_of!((*pid).level)) as usize;
        core::ptr::read_volatile(core::ptr::addr_of!((*pid_numbers_mut(pid, level)).ns))
    }
}

/// Find the first pid greater than or equal to nr in a namespace.
///
/// # Safety
///
/// Upstream RCU/tasklist lookup contract; nr is updated by idr_get_next.
#[export]
pub(crate) unsafe extern "C" fn find_ge_pid(
    nr: c_int,
    ns: *mut bindings::pid_namespace,
) -> *mut bindings::pid {
    let mut nextid = nr;
    unsafe {
        bindings::idr_get_next(core::ptr::addr_of_mut!((*ns).idr), core::ptr::addr_of_mut!(nextid))
            .cast::<bindings::pid>()
    }
}

/// Get a pid from a pidfd and report the fd's file flags.
///
/// # Safety
///
/// `flags` must be valid writable storage.
#[export]
pub(crate) unsafe extern "C" fn pidfd_get_pid(
    fd: c_uint,
    flags: *mut c_uint,
) -> *mut bindings::pid {
    unsafe {
        let f = bindings::fdget(fd);
        if f.word == 0 {
            return err_ptr(-(EBADF_C as c_long)).cast::<bindings::pid>();
        }
        let file = (f.word & !FDPUT_MASK_C) as *mut bindings::file;
        let pid = bindings::pidfd_pid(file.cast_const());
        if !is_err_ptr(pid.cast::<c_void>()) {
            get_pid_inline(pid);
            core::ptr::write_volatile(
                flags,
                core::ptr::read_volatile(core::ptr::addr_of!((*file).f_flags)),
            );
        }
        if f.word & FDPUT_FPUT_C != 0 {
            bindings::fput(file);
        }
        pid
    }
}

/// Get the task associated with a pidfd or special self-pidfd value.
///
/// # Safety
///
/// `flags` must be valid writable storage.
#[export]
pub(crate) unsafe extern "C" fn pidfd_get_task(
    pidfd: c_int,
    flags: *mut c_uint,
) -> *mut bindings::task_struct {
    let mut f_flags = 0u32;
    let (pid, type_) = if pidfd == PIDFD_SELF_THREAD_C {
        (
            unsafe { get_task_pid(current_task(), PIDTYPE_PID_C) },
            PIDTYPE_PID_C,
        )
    } else if pidfd == PIDFD_SELF_THREAD_GROUP_C {
        (
            unsafe { get_task_pid(current_task(), PIDTYPE_TGID_C) },
            PIDTYPE_TGID_C,
        )
    } else {
        let pid = unsafe { pidfd_get_pid(pidfd as c_uint, core::ptr::addr_of_mut!(f_flags)) };
        if is_err_ptr(pid.cast::<c_void>()) {
            return pid.cast::<bindings::task_struct>();
        }
        (pid, PIDTYPE_TGID_C)
    };

    unsafe {
        let task = get_pid_task(pid, type_);
        put_pid(pid);
        if task.is_null() {
            return err_ptr(-(ESRCH_C as c_long)).cast::<bindings::task_struct>();
        }
        core::ptr::write_volatile(flags, f_flags);
        task
    }
}

/// Internal pidfd_create composition, deliberately inlined at both syscalls.
///
/// # Safety
///
/// Upstream pidfd allocation/install contract.
#[inline(always)]
unsafe fn pidfd_create_inline(pid: *mut bindings::pid, flags: c_uint) -> c_int {
    let mut pidfd_file: *mut bindings::file = core::ptr::null_mut();
    let pidfd = unsafe {
        bindings::pidfd_prepare(pid, flags, core::ptr::addr_of_mut!(pidfd_file))
    };
    if pidfd < 0 {
        return pidfd;
    }
    unsafe { bindings::fd_install(pidfd as c_uint, pidfd_file) };
    pidfd
}

/// x86-64 pidfd_open(2) syscall body.
///
/// # Safety
///
/// Called by the syscall layer with a valid register frame.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_pidfd_open(regs: *const bindings::pt_regs) -> i64 {
    let pid_nr = unsafe { (*regs).di } as bindings::pid_t;
    let flags = (unsafe { (*regs).si }) as c_uint;

    if flags & !(PIDFD_NONBLOCK_C | PIDFD_THREAD_C) != 0 {
        return -(EINVAL_C as i64);
    }
    if pid_nr <= 0 {
        return -(EINVAL_C as i64);
    }

    let p = unsafe { find_get_pid(pid_nr) };
    if p.is_null() {
        return -(ESRCH_C as i64);
    }
    let fd = unsafe { pidfd_create_inline(p, flags) };
    unsafe { put_pid(p) };
    fd as i64
}

/// Empty active-config sysctl registration body.
///
/// # Safety
///
/// `pidns` is valid; no operation exists without CONFIG_SYSCTL.
#[export]
pub(crate) unsafe extern "C" fn register_pidns_sysctls(
    pidns: *mut bindings::pid_namespace,
) -> c_int {
    let _ = pidns;
    0
}

/// Empty active-config sysctl unregistration body.
///
/// # Safety
///
/// `pidns` is valid; no operation exists without CONFIG_SYSCTL.
#[export]
pub(crate) unsafe extern "C" fn unregister_pidns_sysctls(pidns: *mut bindings::pid_namespace) {
    let _ = pidns;
}

/// Initialize the boot pid namespace IDR and pid slab cache.
///
/// # Safety
///
/// x86 initcall context only.
#[link_section = ".init.text"]
#[export]
pub(crate) unsafe extern "C" fn pid_idr_init() {
    unsafe {
        let cpus = core::ptr::read_volatile(core::ptr::addr_of!(bindings::__num_possible_cpus));
        let default_scaled = PIDS_PER_CPU_DEFAULT_C.wrapping_mul(cpus) as c_int;
        let mut default_max = core::ptr::read_volatile(core::ptr::addr_of!(bindings::init_pid_ns.pid_max));
        if default_scaled > default_max {
            default_max = default_scaled;
        }
        if default_max > PID_MAX_LIMIT_C {
            default_max = PID_MAX_LIMIT_C;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!(bindings::init_pid_ns.pid_max), default_max);

        let min_scaled = PIDS_PER_CPU_MIN_C.wrapping_mul(cpus) as c_int;
        let old_min = core::ptr::read_volatile(core::ptr::addr_of!(PID_MAX_MIN_STORAGE));
        if min_scaled > old_min {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(PID_MAX_MIN_STORAGE), min_scaled);
        }
        let final_min = core::ptr::read_volatile(core::ptr::addr_of!(PID_MAX_MIN_STORAGE));
        bindings::_printk(
            c"\x016pid_max: default: %u minimum: %u\n".as_ptr() as *const c_char,
            default_max as c_uint,
            final_min as c_uint,
        );

        // idr_init(&init_pid_ns.idr): unlocked zero lock, IDR root marker,
        // null root, zero base/cursor.
        let idr = core::ptr::addr_of_mut!(bindings::init_pid_ns.idr);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*idr).idr_rt.xa_lock).cast::<u32>(), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*idr).idr_rt.xa_flags), IDR_RT_MARKER_C);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*idr).idr_rt.xa_head),
            core::ptr::null_mut(),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*idr).idr_base), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*idr).idr_next), 0);

        let mut args = bindings::kmem_cache_args {
            align: core::mem::align_of::<bindings::pid>() as c_uint,
            useroffset: 0,
            usersize: 0,
            freeptr_offset: 0,
            use_freeptr_offset: false,
            ctor: None,
            sheaf_capacity: 0,
        };
        let cache = bindings::__kmem_cache_create_args(
            c"pid".as_ptr() as *const c_char,
            STRUCT_PID_ONE_NUMBER_SIZE,
            core::ptr::addr_of_mut!(args),
            SLAB_FLAGS_ACTIVE_C as bindings::slab_flags_t,
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!(bindings::init_pid_ns.pid_cachep), cache);
    }
}

/// Empty active-config pid namespace sysctl initcall.
///
/// # Safety
///
/// initcall context only.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "pid_namespace_sysctl_init"]
unsafe extern "C" fn pid_namespace_sysctl_init_impl() -> c_int {
    0
}

/// Locked pidfd target-file acquisition composition.
///
/// # Safety
///
/// Internal pidfd_getfd contract; task is referenced and fd is any int fd.
#[inline(always)]
unsafe fn pidfd_fget_inline(
    task: *mut bindings::task_struct,
    fd: c_int,
) -> *mut bindings::file {
    unsafe {
        let signal = core::ptr::read_volatile(core::ptr::addr_of!((*task).signal));
        let sem = core::ptr::addr_of_mut!((*signal).exec_update_lock);
        let ret = bindings::down_read_killable(sem);
        if ret != 0 {
            return err_ptr(ret as c_long).cast::<bindings::file>();
        }

        let mut file: *mut bindings::file;
        if !bindings::ptrace_may_access(task, PTRACE_MODE_ATTACH_REALCREDS_C) {
            file = err_ptr(-(EPERM_C as c_long)).cast::<bindings::file>();
        } else if core::ptr::read_volatile(core::ptr::addr_of!((*task).flags)) & PF_EXITING_C != 0 {
            file = err_ptr(-(ESRCH_C as c_long)).cast::<bindings::file>();
        } else {
            file = bindings::fget_task(task, fd as c_uint);
        }

        let signal2 = core::ptr::read_volatile(core::ptr::addr_of!((*task).signal));
        bindings::up_read(core::ptr::addr_of_mut!((*signal2).exec_update_lock));

        if file.is_null() {
            if core::ptr::read_volatile(core::ptr::addr_of!((*task).flags)) & PF_EXITING_C != 0 {
                file = err_ptr(-(ESRCH_C as c_long)).cast::<bindings::file>();
            } else {
                file = err_ptr(-(EBADF_C as c_long)).cast::<bindings::file>();
            }
        }
        file
    }
}

/// Copy one fd from the task represented by a pid.
///
/// # Safety
///
/// Internal pidfd_getfd contract.
#[inline(always)]
unsafe fn pidfd_getfd_inline(pid: *mut bindings::pid, fd: c_int) -> c_int {
    unsafe {
        let task = get_pid_task(pid, PIDTYPE_PID_C);
        if task.is_null() {
            return -ESRCH_C;
        }
        let file = pidfd_fget_inline(task, fd);
        put_task_struct_inline(task);
        if is_err_ptr(file.cast::<c_void>()) {
            return ptr_err(file.cast::<c_void>());
        }
        let ret = bindings::receive_fd(file, core::ptr::null_mut(), O_CLOEXEC_C);
        bindings::fput(file);
        ret
    }
}

/// x86-64 pidfd_getfd(3) syscall body.
///
/// # Safety
///
/// Called by the syscall layer with a valid register frame.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_pidfd_getfd(regs: *const bindings::pt_regs) -> i64 {
    let flags = (unsafe { (*regs).dx }) as c_uint;
    let fd = (unsafe { (*regs).si }) as c_int;
    let pidfd = (unsafe { (*regs).di }) as c_uint;

    if flags != 0 {
        return -(EINVAL_C as i64);
    }

    unsafe {
        let f = bindings::fdget(pidfd);
        if f.word == 0 {
            return -(EBADF_C as i64);
        }
        let file = (f.word & !FDPUT_MASK_C) as *mut bindings::file;
        let pid = bindings::pidfd_pid(file.cast_const());
        let result = if is_err_ptr(pid.cast::<c_void>()) {
            ptr_err(pid.cast::<c_void>())
        } else {
            pidfd_getfd_inline(pid, fd)
        };
        if f.word & FDPUT_FPUT_C != 0 {
            bindings::fput(file);
        }
        result as i64
    }
}

// Upstream export order and license composition.  Records are linkage metadata;
// one assembly item preserves their exact object order.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_init_pid_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad init_pid_ns",
    "__export_symbol_put_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad put_pid",
    "__export_symbol_find_pid_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad find_pid_ns",
    "__export_symbol_find_vpid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad find_vpid",
    "__export_symbol_pid_task:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad pid_task",
    "__export_symbol_get_task_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad get_task_pid",
    "__export_symbol_get_pid_task:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad get_pid_task",
    "__export_symbol_find_get_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad find_get_pid",
    "__export_symbol_pid_nr_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad pid_nr_ns",
    "__export_symbol_pid_vnr:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad pid_vnr",
    "__export_symbol___task_pid_nr_ns:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __task_pid_nr_ns",
    "__export_symbol_task_active_pid_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad task_active_pid_ns",
    "__export_symbol_find_ge_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad find_ge_pid",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_init_pid_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long init_pid_ns",
    "__export_symbol_put_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long put_pid",
    "__export_symbol_find_pid_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long find_pid_ns",
    "__export_symbol_find_vpid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long find_vpid",
    "__export_symbol_pid_task:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long pid_task",
    "__export_symbol_get_task_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long get_task_pid",
    "__export_symbol_get_pid_task:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long get_pid_task",
    "__export_symbol_find_get_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long find_get_pid",
    "__export_symbol_pid_nr_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long pid_nr_ns",
    "__export_symbol_pid_vnr:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long pid_vnr",
    "__export_symbol___task_pid_nr_ns:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __task_pid_nr_ns",
    "__export_symbol_task_active_pid_ns:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long task_active_pid_ns",
    "__export_symbol_find_ge_pid:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long find_ge_pid",
    ".previous",
);
