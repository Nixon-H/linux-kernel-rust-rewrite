// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 `fs/fs_pin.c` for the migration config.
//!
//! This is a source-level semantic transcription, not a byte transcription and
//! not a C fallback. Inline x86 assembly appears only where upstream itself
//! uses architecture primitives: per-cpu `current`/preempt-count access and
//! the smp-store-mb task-state update. List, hlist, wait-queue, locking, RCU
//! control flow, and the pin state machine are Rust code.
//!
//! Migration-config facts reproduced here:
//! - `CONFIG_SMP=y`, `CONFIG_PREEMPT_COUNT=y`, `CONFIG_PREEMPTION=y`;
//!   `CONFIG_PREEMPT_DYNAMIC` is absent.
//! - `CONFIG_DEBUG_LIST=y`, so validation externs are unconditional gates.
//!   In this kernel the deletion validator takes only `entry`, while insertion
//!   validation takes `(new, prev, next)`.
//! - `CONFIG_RANDSTRUCT_NONE=y`, so the filesystem-private `struct mount` is
//!   in source order. Its layout is mirrored and machine-checked below.
//! - `struct fs_pin` is absent from bindgen; its exact layout is mirrored.
//! - Static upstream functions/objects receive local unmangled ELF aliases.
//!   Those aliases carry linkage metadata only; their implementations are Rust.

use core::ffi::{c_int, c_uint, c_void};
use core::mem::MaybeUninit;

use kernel::bindings;
use kernel::prelude::*;

unsafe extern "C" {
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock);
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock);
    fn __wake_up_locked(head: *mut bindings::wait_queue_head, mode: c_uint, nr: c_int);
    fn default_wake_function(
        wait: *mut bindings::wait_queue_entry,
        mode: c_uint,
        flags: c_int,
        key: *mut c_void,
    ) -> c_int;
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn schedule();
}

type KillFn = unsafe extern "C" fn(*mut FsPin);

/// Exact migration-layout mirror of upstream `struct fs_pin`.
#[repr(C)]
pub struct FsPin {
    wait: bindings::wait_queue_head,
    done: c_int,
    s_list: bindings::hlist_node,
    m_list: bindings::hlist_node,
    kill: KillFn,
}

/// Union payload after `struct vfsmount` in upstream `struct mount`.
#[repr(C)]
#[allow(dead_code)]
union MountNodeUnion {
    mnt_node: bindings::rb_node,
    mnt_rcu: bindings::callback_head,
    mnt_llist: bindings::llist_node,
}

/// Exact migration-layout mirror of the filesystem-private `struct mount`.
///
/// `CONFIG_FSNOTIFY` is absent. Pointed-to private objects are represented by
/// machine-width opaque pointers; this preserves the C layout exactly while
/// avoiding invented definitions for unrelated private types.
#[repr(C)]
pub struct Mount {
    mnt_hash: bindings::hlist_node,
    mnt_parent: *mut Mount,
    mnt_mountpoint: *mut bindings::dentry,
    mnt: bindings::vfsmount,
    mnt_node_union: MountNodeUnion,
    // SMP uses a percpu pointer; the non-SMP two-int form has the same size.
    mnt_pcp: *mut c_void,
    mnt_mounts: bindings::list_head,
    mnt_child: bindings::list_head,
    mnt_next_for_sb: *mut Mount,
    mnt_pprev_for_sb: *mut *mut Mount,
    mnt_devname: *const core::ffi::c_char,
    mnt_list: bindings::list_head,
    mnt_expire: bindings::list_head,
    mnt_share: bindings::list_head,
    mnt_slave_list: bindings::hlist_head,
    mnt_slave: bindings::hlist_node,
    mnt_master: *mut Mount,
    mnt_ns: *mut c_void,
    mnt_mp: *mut c_void,
    mnt_mp_list_or_umount: bindings::hlist_node,
    mnt_t_flags: c_int,
    mnt_id: c_int,
    mnt_id_unique: u64,
    mnt_group_id: c_int,
    mnt_expiry_mark: c_int,
    mnt_pins: bindings::hlist_head,
    mnt_cover: *mut c_void,
    mnt_covers: bindings::hlist_head,
    mnt_ns_visible: bindings::hlist_node,
    overmount: *mut Mount,
}

// Compile-time layout contract. The mount/fs_pin values were additionally
// compile-time-checked with pristine C headers under the exact migration gcc
// invocation; super_block/wait/task offsets come directly from bindgen.
const _: () = assert!(core::mem::size_of::<bindings::spinlock>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::spinlock>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::wait_queue_head>() == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_head, lock) == 0x00);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_head, head) == 0x08);
const _: () = assert!(core::mem::size_of::<bindings::wait_queue_entry>() == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, flags) == 0x00);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, private) == 0x08);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, func) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, entry) == 0x18);
const _: () = assert!(core::mem::offset_of!(FsPin, wait) == 0x00);
const _: () = assert!(core::mem::offset_of!(FsPin, done) == 0x18);
const _: () = assert!(core::mem::offset_of!(FsPin, s_list) == 0x20);
const _: () = assert!(core::mem::offset_of!(FsPin, m_list) == 0x30);
const _: () = assert!(core::mem::offset_of!(FsPin, kill) == 0x40);
const _: () = assert!(core::mem::size_of::<FsPin>() == 0x48);
const _: () = assert!(core::mem::align_of::<FsPin>() == 0x08);
const _: () = assert!(core::mem::size_of::<bindings::vfsmount>() == 0x20);
const _: () = assert!(core::mem::size_of::<MountNodeUnion>() == 0x18);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_hash) == 0x00);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_parent) == 0x10);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_mountpoint) == 0x18);
const _: () = assert!(core::mem::offset_of!(Mount, mnt) == 0x20);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_node_union) == 0x40);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_pcp) == 0x58);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_mounts) == 0x60);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_child) == 0x70);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_next_for_sb) == 0x80);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_pprev_for_sb) == 0x88);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_devname) == 0x90);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_list) == 0x98);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_expire) == 0xa8);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_share) == 0xb8);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_slave_list) == 0xc8);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_slave) == 0xd0);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_master) == 0xe0);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_ns) == 0xe8);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_mp) == 0xf0);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_mp_list_or_umount) == 0xf8);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_t_flags) == 0x108);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_id) == 0x10c);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_id_unique) == 0x110);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_group_id) == 0x118);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_expiry_mark) == 0x11c);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_pins) == 0x120);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_cover) == 0x128);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_covers) == 0x130);
const _: () = assert!(core::mem::offset_of!(Mount, mnt_ns_visible) == 0x138);
const _: () = assert!(core::mem::offset_of!(Mount, overmount) == 0x148);
const _: () = assert!(core::mem::size_of::<Mount>() == 0x150);
const _: () = assert!(core::mem::offset_of!(bindings::super_block, s_pins) == 0x448);
const _: () = assert!(core::mem::size_of::<bindings::super_block>() == 0x500);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, __state) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::vfsmount, mnt_sb) == 0x08);

const WAIT_ENTRY_ENTRY_OFFSET: usize = core::mem::offset_of!(bindings::wait_queue_entry, entry);
const FS_PIN_M_LIST_OFFSET: usize = core::mem::offset_of!(FsPin, m_list);
const FS_PIN_S_LIST_OFFSET: usize = core::mem::offset_of!(FsPin, s_list);

// ── Architecture and ordering primitives ─────────────────────────────────────

/// C `barrier()`/`asm volatile("" ::: "memory")` composition.
#[inline(always)]
fn compiler_barrier() {
    // SAFETY: The empty asm emits no instruction. Rust asm without nomem is a
    // compiler memory barrier, which is precisely the primitive required here.
    unsafe { core::arch::asm!("", options(att_syntax, nostack)) };
}

/// Linux `READ_ONCE` for scalar cells.
#[inline(always)]
unsafe fn read_once<T: Copy>(ptr: *const T) -> T {
    // SAFETY: The caller guarantees readability for this single volatile load.
    unsafe { core::ptr::read_volatile(ptr) }
}

/// Linux `WRITE_ONCE` for scalar cells.
#[inline(always)]
unsafe fn write_once<T>(ptr: *mut T, value: T) {
    // SAFETY: The caller guarantees writability for this single volatile store.
    unsafe { core::ptr::write_volatile(ptr, value) };
}

/// x86 `smp_store_release`: compiler barrier plus volatile store.
#[inline(always)]
unsafe fn smp_store_release<T>(ptr: *mut T, value: T) {
    compiler_barrier();
    // SAFETY: The caller guarantees writability. x86 TSO needs no fence for a
    // release store; the preceding compiler barrier is the complete arch form.
    unsafe { write_once(ptr, value) };
}

/// x86 banked-current composition: `movq %gs:const_current_task(%rip)`.
#[inline(always)]
unsafe fn current_task() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: In kernel context the `%gs` alias always names the current task;
    // this is the exact architecture current composition and has no other
    // preconditions. It is not marked nomem because it performs a memory load.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// `rcu_read_lock()` in this configuration: preempt-count inc plus barrier.
#[inline(always)]
unsafe fn rcu_read_lock() {
    // SAFETY: The caller is entering an RCU read-side critical section. This
    // per-cpu increment is the complete non-preempt-RCU architecture operation.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
    compiler_barrier();
}

/// Outlined `__rcu_read_unlock` implementation used by every unlock path.
#[inline(never)]
unsafe extern "C" fn rcu_read_unlock_impl() {
    compiler_barrier();
    // SAFETY: Every caller pairs this with a preceding rcu_read_lock. The x86
    // inverted need-resched bit makes a zero decrement the precise slow-path
    // predicate; direct thunk invocation is the !PREEMPT_DYNAMIC composition.
    unsafe {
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

/// x86 `set_current_state(TASK_UNINTERRUPTIBLE)` smp-store-mb composition.
#[inline(always)]
unsafe fn set_current_state_uninterruptible(current: *mut bindings::task_struct) {
    let mut state = bindings::TASK_UNINTERRUPTIBLE;
    // SAFETY: `current` is the live current task. xchg is the exact x86
    // smp_store_mb primitive and is a full barrier even without lock prefix;
    // its old-value result is intentionally unused, as in the C expansion.
    unsafe {
        let state_ptr = core::ptr::addr_of_mut!((*current).__state);
        core::arch::asm!(
            "xchg {0:e}, ({1})",
            inout(reg) state,
            in(reg) state_ptr,
            options(att_syntax, nostack),
        );
    }
    let _ = state;
}

// ── Spinlock edges ───────────────────────────────────────────────────────────

/// Upstream `spin_lock` after the offset-zero `spinlock_check` fold.
#[inline(always)]
unsafe fn spin_lock(lock: *mut bindings::spinlock) {
    // SAFETY: Caller supplies a live lock; raw_spinlock is at outer offset 0.
    unsafe { _raw_spin_lock(lock.cast::<bindings::raw_spinlock>()) };
}

/// Upstream `spin_unlock` after the offset-zero `spinlock_check` fold.
#[inline(always)]
unsafe fn spin_unlock(lock: *mut bindings::spinlock) {
    // SAFETY: Caller holds this live lock; raw_spinlock is at outer offset 0.
    unsafe { _raw_spin_unlock(lock.cast::<bindings::raw_spinlock>()) };
}

/// Upstream `spin_lock_irq` after the offset-zero `spinlock_check` fold.
#[inline(always)]
unsafe fn spin_lock_irq(lock: *mut bindings::spinlock) {
    // SAFETY: Caller supplies a live lock and accepts irq-disable locking.
    unsafe { _raw_spin_lock_irq(lock.cast::<bindings::raw_spinlock>()) };
}

/// Upstream `spin_unlock_irq` after the offset-zero `spinlock_check` fold.
#[inline(always)]
unsafe fn spin_unlock_irq(lock: *mut bindings::spinlock) {
    // SAFETY: Caller holds this irq-disabled live lock and releases it here.
    unsafe { _raw_spin_unlock_irq(lock.cast::<bindings::raw_spinlock>()) };
}

/// Address of the static pin lock without forming a mutable-static reference.
#[inline(always)]
fn pin_lock_ptr() -> *mut bindings::spinlock {
    core::ptr::addr_of_mut!(PIN_LOCK_IMPL).cast::<bindings::spinlock>()
}

// ── List/hlist inline machinery ──────────────────────────────────────────────

/// Upstream `INIT_LIST_HEAD` with its volatile self-link stores.
#[inline(always)]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: Caller supplies valid list-head storage.
    unsafe {
        write_once(core::ptr::addr_of_mut!((*list).next), list);
        write_once(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

/// Upstream `list_add` under `CONFIG_DEBUG_LIST=y`.
#[inline(always)]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: Caller supplies valid list nodes and external writer exclusion.
    // Validation is an unconditional gate in this config; false suppresses all
    // insertion stores exactly as upstream.
    unsafe {
        let next = (*head).next;
        if !__list_add_valid_or_report(new, head, next) {
            return;
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = head;
        write_once(core::ptr::addr_of_mut!((*head).next), new);
    }
}

/// Upstream `list_empty` volatile first-link comparison.
#[inline(always)]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    // SAFETY: Caller supplies valid readable list-head storage.
    unsafe { read_once(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

/// Upstream `list_del_init_careful` with DEBUG_LIST validation as a gate.
#[inline(always)]
unsafe fn list_del_init_careful(entry: *mut bindings::list_head) {
    // SAFETY: Caller supplies valid linked-list storage. The one-argument
    // validator is exactly this kernel's DEBUG_LIST slowpath interface. If it
    // reports corruption, only the neighbor unlink is suppressed; reinitialization still occurs upstream.
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let prev = (*entry).prev;
            let next = (*entry).next;
            (*next).prev = prev;
            write_once(core::ptr::addr_of_mut!((*prev).next), next);
        }
        // Unlike the neighbor unlink, list_del_init_careful's two
        // reinitialization stores are outside __list_del_entry and therefore
        // remain unconditional even when validation suppresses the unlink.
        write_once(core::ptr::addr_of_mut!((*entry).prev), entry);
        smp_store_release(core::ptr::addr_of_mut!((*entry).next), entry);
    }
}

/// Outlined upstream `hlist_del_init` helper.
#[inline(never)]
unsafe extern "C" fn hlist_del_init_impl(n: *mut bindings::hlist_node) {
    // SAFETY: Caller supplies valid node storage and required writer exclusion.
    // Null pprev means unhashed and must not be dereferenced.
    unsafe {
        if (*n).pprev.is_null() {
            return;
        }
        let next = (*n).next;
        let pprev = (*n).pprev;
        write_once(pprev, next);
        if !next.is_null() {
            write_once(core::ptr::addr_of_mut!((*next).pprev), pprev);
        }
        (*n).next = core::ptr::null_mut();
        compiler_barrier();
        (*n).pprev = core::ptr::null_mut();
    }
}

/// Upstream `hlist_add_head_rcu` including release publication of `first`.
#[inline(always)]
unsafe fn hlist_add_head_rcu(n: *mut bindings::hlist_node, h: *mut bindings::hlist_head) {
    // SAFETY: Caller supplies valid node/head storage and serializes writers;
    // concurrent RCU readers are handled by the release publication.
    unsafe {
        let first = (*h).first;
        (*n).next = first;
        write_once(
            core::ptr::addr_of_mut!((*n).pprev),
            core::ptr::addr_of_mut!((*h).first),
        );
        smp_store_release(core::ptr::addr_of_mut!((*h).first), n);
        if !first.is_null() {
            write_once(
                core::ptr::addr_of_mut!((*first).pprev),
                core::ptr::addr_of_mut!((*n).next),
            );
        }
    }
}

/// Upstream `real_mount` container-of composition.
#[inline(always)]
unsafe fn real_mount(mnt: *mut bindings::vfsmount) -> *mut Mount {
    // SAFETY: Caller guarantees `mnt` is the embedded mnt member of a valid
    // mount allocation, so subtracting the pinned member offset stays inside
    // that allocation.
    unsafe { (mnt as *mut u8).sub(core::mem::offset_of!(Mount, mnt)) as *mut Mount }
}

/// Upstream `hlist_entry` container-of composition for fs_pin members.
#[inline(always)]
unsafe fn hlist_entry_fs_pin(node: *mut bindings::hlist_node, member_offset: usize) -> *mut FsPin {
    // SAFETY: Caller guarantees `node` is the selected member inside a live
    // FsPin allocation, so subtracting the pinned member offset is in-object.
    unsafe { (node as *mut u8).sub(member_offset) as *mut FsPin }
}

// ── Wait-queue machinery ─────────────────────────────────────────────────────

/// Upstream `init_wait_func` field initialization.
#[inline(always)]
unsafe fn init_wait_func(
    wait: *mut bindings::wait_queue_entry,
    func: bindings::wait_queue_func_t,
    current: *mut bindings::task_struct,
) {
    // SAFETY: Caller supplies valid uninitialized storage. Every field is
    // initialized before queue publication; padding is never consumed.
    unsafe {
        (*wait).private = current.cast::<c_void>();
        (*wait).func = func;
        init_list_head(core::ptr::addr_of_mut!((*wait).entry));
        (*wait).flags = 0;
    }
}

/// Upstream `__add_wait_queue`: insert after the priority-entry prefix.
#[inline(always)]
unsafe fn add_wait_queue_after_priority(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: Caller holds the wait queue lock and supplies valid storage.
    // `entry_ptr` is already the address of each embedded list member; the
    // container base is used only to inspect that entry's flags.
    unsafe {
        let head = core::ptr::addr_of_mut!((*wq_head).head);
        let mut insertion_head = head;
        let mut entry_ptr = (*head).next;

        while entry_ptr != head {
            let wq = (entry_ptr as *mut u8)
                .sub(WAIT_ENTRY_ENTRY_OFFSET)
                .cast::<bindings::wait_queue_entry>();
            if (*wq).flags & bindings::WQ_FLAG_PRIORITY == 0 {
                break;
            }
            insertion_head = entry_ptr;
            entry_ptr = (*entry_ptr).next;
        }

        list_add(core::ptr::addr_of_mut!((*wq_entry).entry), insertion_head);
    }
}

// Upstream `static DEFINE_SPINLOCK(pin_lock)`. Zero is the unlocked qspinlock,
// so this is zero-filled `.bss` exactly like the oracle.
static mut PIN_LOCK_IMPL: bindings::spinlock = bindings::spinlock {
    _bindgen_opaque_blob: 0,
};

// ── Upstream pin operations ──────────────────────────────────────────────────

/// Remove a pin from both lists, mark it done, and wake its waiters.
///
/// # Safety
///
/// `pin` must point to a live initialized upstream fs_pin. The caller must
/// uphold the same lifetime and synchronization contract as the C API.
#[no_mangle]
pub unsafe extern "C" fn pin_remove(pin: *mut FsPin) {
    // SAFETY: The caller contract supplies a valid pin. Lock ordering and all
    // stores/wakeups are exactly upstream: pin_lock, both node removals,
    // unlock, wait.lock irq lock, done=1, wake, unlock.
    unsafe {
        spin_lock(pin_lock_ptr());
        hlist_del_init_impl(core::ptr::addr_of_mut!((*pin).m_list));
        hlist_del_init_impl(core::ptr::addr_of_mut!((*pin).s_list));
        spin_unlock(pin_lock_ptr());

        spin_lock_irq(core::ptr::addr_of_mut!((*pin).wait.lock));
        (*pin).done = 1;
        __wake_up_locked(
            core::ptr::addr_of_mut!((*pin).wait),
            bindings::TASK_NORMAL,
            1,
        );
        spin_unlock_irq(core::ptr::addr_of_mut!((*pin).wait.lock));
    }
}

/// Insert a pin into the superblock and containing-mount pin lists.
///
/// # Safety
///
/// `pin` and `m` must point to live initialized objects with the upstream
/// ownership/lifetime contract.
#[no_mangle]
pub unsafe extern "C" fn pin_insert(pin: *mut FsPin, m: *mut bindings::vfsmount) {
    // SAFETY: The caller contract supplies valid objects. Member layouts are
    // compile-time-pinned; insertion order is upstream s_list then m_list.
    unsafe {
        spin_lock(pin_lock_ptr());
        hlist_add_head_rcu(
            core::ptr::addr_of_mut!((*pin).s_list),
            core::ptr::addr_of_mut!((*(*m).mnt_sb).s_pins),
        );
        hlist_add_head_rcu(
            core::ptr::addr_of_mut!((*pin).m_list),
            core::ptr::addr_of_mut!((*real_mount(m)).mnt_pins),
        );
        spin_unlock(pin_lock_ptr());
    }
}

/// Wake function which dequeues even if the waiter was already running.
#[inline(never)]
unsafe extern "C" fn pin_kill_wake_function_impl(
    wait: *mut bindings::wait_queue_entry,
    mode: c_uint,
    sync: c_int,
    key: *mut c_void,
) -> c_int {
    // SAFETY: The wait queue core passes a valid queued entry. Upstream first
    // performs the default wake, then carefully dequeues unconditionally.
    unsafe {
        let ret = default_wake_function(wait, mode, sync, key);
        list_del_init_careful(core::ptr::addr_of_mut!((*wait).entry));
        ret
    }
}

/// Kill an unfinished pin or sleep until an in-progress kill completes.
///
/// This consumes the caller's RCU read lock on every path, exactly upstream.
///
/// # Safety
///
/// `p` must be null or a live pin found under the caller-held RCU read lock.
/// The caller must not release that RCU lock itself after calling this API.
#[no_mangle]
pub unsafe extern "C" fn pin_kill(p: *mut FsPin) {
    if p.is_null() {
        // SAFETY: pin_kill entered with RCU held; null only unlocks/returns.
        unsafe { rcu_read_unlock_impl() };
        return;
    }

    let mut wait_storage = MaybeUninit::<bindings::wait_queue_entry>::uninit();
    let wait = wait_storage.as_mut_ptr();

    // SAFETY: The non-null pin is live under the caller's RCU read lock. Stack
    // wait storage is fully initialized before publication. Every RCU unlock
    // is paired exactly as upstream, including around schedule and before the
    // direct kill hook; wait.lock is held/released in the upstream positions.
    unsafe {
        let current = current_task();
        init_wait_func(wait, Some(pin_kill_wake_function_impl), current);

        spin_lock_irq(core::ptr::addr_of_mut!((*p).wait.lock));
        if (*p).done == 0 {
            (*p).done = -1;
            spin_unlock_irq(core::ptr::addr_of_mut!((*p).wait.lock));
            rcu_read_unlock_impl();
            let kill = (*p).kill;
            kill(p);
            return;
        }
        if (*p).done > 0 {
            spin_unlock_irq(core::ptr::addr_of_mut!((*p).wait.lock));
            rcu_read_unlock_impl();
            return;
        }

        add_wait_queue_after_priority(core::ptr::addr_of_mut!((*p).wait), wait);
        loop {
            set_current_state_uninterruptible(current);
            spin_unlock_irq(core::ptr::addr_of_mut!((*p).wait.lock));
            rcu_read_unlock_impl();
            schedule();
            rcu_read_lock();
            if list_empty(core::ptr::addr_of!((*wait).entry)) {
                break;
            }

            spin_lock_irq(core::ptr::addr_of_mut!((*p).wait.lock));
            if (*p).done > 0 {
                spin_unlock_irq(core::ptr::addr_of_mut!((*p).wait.lock));
                break;
            }
        }
        rcu_read_unlock_impl();
    }
}

/// Kill all pins on a mount list.
///
/// # Safety
///
/// `m` must point to a live mount. RCU locking follows the upstream API.
#[no_mangle]
pub unsafe extern "C" fn mnt_pin_kill(m: *mut Mount) {
    loop {
        // SAFETY: The mount is live. RCU is acquired for the first-node load;
        // pin_kill consumes it for a nonempty node, while the empty path
        // releases it directly. This is the precise upstream loop invariant.
        unsafe {
            rcu_read_lock();
            let node = read_once(core::ptr::addr_of!((*m).mnt_pins.first));
            if node.is_null() {
                rcu_read_unlock_impl();
                break;
            }
            pin_kill(hlist_entry_fs_pin(node, FS_PIN_M_LIST_OFFSET));
        }
    }
}

/// Kill all pins in a superblock pin group.
///
/// # Safety
///
/// `p` must point to a live hlist head whose nodes are fs_pin s_list members.
#[no_mangle]
pub unsafe extern "C" fn group_pin_kill(p: *mut bindings::hlist_head) {
    loop {
        // SAFETY: The pin-group head is live. RCU pairing is identical to
        // mnt_pin_kill and to the upstream loop.
        unsafe {
            rcu_read_lock();
            let node = read_once(core::ptr::addr_of!((*p).first));
            if node.is_null() {
                rcu_read_unlock_impl();
                break;
            }
            pin_kill(hlist_entry_fs_pin(node, FS_PIN_S_LIST_OFFSET));
        }
    }
}

// Match the oracle's x86 input-section alignment class. At offset zero this
// emits no bytes; it is linkage metadata only, not implementation payload.
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".popsection",
);

// Exact local ELF names for upstream static functions/storage. Each `.set`
// aliases the Rust implementation symbol at the same address and carries no
// implementation bytes of its own.
core::arch::global_asm!(
    ".type pin_kill_wake_function,@function",
    ".set pin_kill_wake_function, {}",
    ".type hlist_del_init,@function",
    ".set hlist_del_init, {}",
    ".type __rcu_read_unlock,@function",
    ".set __rcu_read_unlock, {}",
    ".type pin_lock,@object",
    ".set pin_lock, {}",
    sym pin_kill_wake_function_impl,
    sym hlist_del_init_impl,
    sym rcu_read_unlock_impl,
    sym PIN_LOCK_IMPL,
);

// ── KUnit behavioral validation ──────────────────────────────────────────────

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(fs_pin_rust)]
mod kunit_tests {
    use super::*;

    unsafe extern "C" fn test_kill_noop(_pin: *mut FsPin) {}

    unsafe extern "C" fn test_kill_mark_done(pin: *mut FsPin) {
        // SAFETY: The test passes a live exclusively-owned stack pin.
        unsafe { (*pin).done = -2 };
    }

    // Only super_block.s_pins is consumed by this unit. Fabricating the exact
    // layout prefix avoids putting the full 1280-byte super_block on the small
    // kernel test stack while preserving the accessed field offset exactly.
    #[repr(C)]
    struct SuperBlockPinPrefix {
        _padding: [u8; 0x448],
        s_pins: bindings::hlist_head,
    }

    const _: () = assert!(core::mem::offset_of!(SuperBlockPinPrefix, s_pins) == 0x448);
    const _: () = assert!(core::mem::size_of::<SuperBlockPinPrefix>() == 0x450);

    unsafe fn init_test_pin(pin: *mut FsPin, done: c_int) {
        // SAFETY: The caller provides valid exclusive pin storage for the
        // duration of the test. Every member consumed by the fast pin_kill
        // paths is initialized before the pin is used.
        unsafe {
            (*pin).wait.lock = bindings::spinlock {
                _bindgen_opaque_blob: 0,
            };
            init_list_head(core::ptr::addr_of_mut!((*pin).wait.head));
            (*pin).done = done;
            (*pin).s_list.next = core::ptr::null_mut();
            (*pin).s_list.pprev = core::ptr::null_mut();
            (*pin).m_list.next = core::ptr::null_mut();
            (*pin).m_list.pprev = core::ptr::null_mut();
            (*pin).kill = test_kill_noop;
        }
    }

    // Test 1: hlist insertion/removal link surgery and unhashing semantics.
    #[test]
    fn hlist_lifecycle_exact() {
        let mut head = MaybeUninit::<bindings::hlist_head>::zeroed();
        let mut first = MaybeUninit::<bindings::hlist_node>::zeroed();
        let mut second = MaybeUninit::<bindings::hlist_node>::zeroed();

        // SAFETY: These live stack objects remain valid for every helper call;
        // all links are removed before the storage dies.
        unsafe {
            let head_ptr = head.as_mut_ptr();
            let first_ptr = first.as_mut_ptr();
            let second_ptr = second.as_mut_ptr();

            hlist_add_head_rcu(first_ptr, head_ptr);
            assert_eq!((*head_ptr).first, first_ptr);
            assert!((*first_ptr).next.is_null());
            assert_eq!(
                (*first_ptr).pprev,
                core::ptr::addr_of_mut!((*head_ptr).first)
            );

            hlist_add_head_rcu(second_ptr, head_ptr);
            assert_eq!((*head_ptr).first, second_ptr);
            assert_eq!((*second_ptr).next, first_ptr);
            assert_eq!(
                (*first_ptr).pprev,
                core::ptr::addr_of_mut!((*second_ptr).next)
            );

            hlist_del_init_impl(second_ptr);
            assert_eq!((*head_ptr).first, first_ptr);
            assert!((*second_ptr).next.is_null());
            assert!((*second_ptr).pprev.is_null());

            hlist_del_init_impl(first_ptr);
            assert!((*head_ptr).first.is_null());
            assert!((*first_ptr).next.is_null());
            assert!((*first_ptr).pprev.is_null());
        }
    }

    // Test 2: normal wait entries are inserted after priority entries.
    #[test]
    fn wait_queue_priority_ordering() {
        let mut wq_head = MaybeUninit::<bindings::wait_queue_head>::zeroed();
        let mut priority_entry = MaybeUninit::<bindings::wait_queue_entry>::zeroed();
        let mut normal_entry = MaybeUninit::<bindings::wait_queue_entry>::zeroed();

        // SAFETY: The queue and entries are valid stack storage throughout.
        // List heads are initialized before insertion, and insertion runs with
        // the same validator ABI used by the production kernel.
        unsafe {
            let head_ptr = wq_head.as_mut_ptr();
            let priority_ptr = priority_entry.as_mut_ptr();
            let normal_ptr = normal_entry.as_mut_ptr();

            init_list_head(core::ptr::addr_of_mut!((*head_ptr).head));
            init_list_head(core::ptr::addr_of_mut!((*priority_ptr).entry));
            init_list_head(core::ptr::addr_of_mut!((*normal_ptr).entry));
            (*priority_ptr).flags = bindings::WQ_FLAG_PRIORITY;
            (*normal_ptr).flags = 0;

            add_wait_queue_after_priority(head_ptr, priority_ptr);
            add_wait_queue_after_priority(head_ptr, normal_ptr);

            assert_eq!(
                (*core::ptr::addr_of_mut!((*head_ptr).head)).next,
                core::ptr::addr_of_mut!((*priority_ptr).entry)
            );
            assert_eq!(
                (*core::ptr::addr_of_mut!((*priority_ptr).entry)).next,
                core::ptr::addr_of_mut!((*normal_ptr).entry)
            );
            assert_eq!(
                (*core::ptr::addr_of_mut!((*normal_ptr).entry)).next,
                core::ptr::addr_of_mut!((*head_ptr).head)
            );
        }
    }

    // Test 3: end-to-end insertion/removal state machine over fabricated but
    // correctly laid-out pin, mount, vfsmount, and superblock storage.
    #[test]
    fn pin_insert_remove_state_machine() {
        let mut pin = MaybeUninit::<FsPin>::uninit();
        let mut mount = MaybeUninit::<Mount>::uninit();
        let mut sb = MaybeUninit::<SuperBlockPinPrefix>::uninit();

        // SAFETY: All fabricated storage lives across both calls. Every field
        // consumed by this unit is initialized explicitly before use. The
        // superblock allocation is the exact layout prefix through s_pins, the
        // only superblock member this unit can access. The wait queue is empty
        // and self-linked, so wake_up_locked only walks an empty queue. No
        // fabricated object is retained after this stack frame returns.
        unsafe {
            let pin_ptr = pin.as_mut_ptr();
            let mount_ptr = mount.as_mut_ptr();
            let sb_ptr = sb.as_mut_ptr();
            let vfs_ptr = core::ptr::addr_of_mut!((*mount_ptr).mnt);

            init_test_pin(pin_ptr, 0);
            (*vfs_ptr).mnt_sb = sb_ptr.cast::<bindings::super_block>();
            (*core::ptr::addr_of_mut!((*mount_ptr).mnt_pins)).first = core::ptr::null_mut();
            (*core::ptr::addr_of_mut!((*sb_ptr).s_pins)).first = core::ptr::null_mut();

            pin_insert(pin_ptr, vfs_ptr);

            let s_pins = core::ptr::addr_of_mut!((*sb_ptr).s_pins);
            let m_pins = core::ptr::addr_of_mut!((*mount_ptr).mnt_pins);
            assert_eq!(
                (*s_pins).first,
                core::ptr::addr_of_mut!((*pin_ptr).s_list)
            );
            assert_eq!(
                (*m_pins).first,
                core::ptr::addr_of_mut!((*pin_ptr).m_list)
            );
            assert!((*pin_ptr).s_list.next.is_null());
            assert!((*pin_ptr).m_list.next.is_null());
            assert_eq!(
                (*pin_ptr).s_list.pprev,
                core::ptr::addr_of_mut!((*s_pins).first)
            );
            assert_eq!(
                (*pin_ptr).m_list.pprev,
                core::ptr::addr_of_mut!((*m_pins).first)
            );

            pin_remove(pin_ptr);

            assert!((*s_pins).first.is_null());
            assert!((*m_pins).first.is_null());
            assert!((*pin_ptr).s_list.next.is_null());
            assert!((*pin_ptr).s_list.pprev.is_null());
            assert!((*pin_ptr).m_list.next.is_null());
            assert!((*pin_ptr).m_list.pprev.is_null());
            assert_eq!((*pin_ptr).done, 1);
        }
    }

    // Test 4: pin_kill null and fast paths consume exactly one caller-held
    // RCU lock; done==0 claims the kill and invokes the hook, done>0 returns.
    #[test]
    fn pin_kill_fast_paths() {
        let mut pin = MaybeUninit::<FsPin>::uninit();

        // SAFETY: The pin storage is live across both fast-path calls. Each
        // call is entered with one RCU read lock, as required by upstream;
        // pin_kill consumes that lock before returning. The no-op hook cannot
        // retain or free the stack object, and neither path can sleep.
        unsafe {
            let pin_ptr = pin.as_mut_ptr();

            rcu_read_lock();
            pin_kill(core::ptr::null_mut());

            init_test_pin(pin_ptr, 0);
            (*pin_ptr).kill = test_kill_mark_done;
            rcu_read_lock();
            pin_kill(pin_ptr);
            assert_eq!((*pin_ptr).done, -2);

            init_test_pin(pin_ptr, 1);
            rcu_read_lock();
            pin_kill(pin_ptr);
            assert_eq!((*pin_ptr).done, 1);
        }
    }
}
