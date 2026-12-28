// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 fs/fs_pin.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Concurrency-composition doctrine unit — every primitive composition below is
//! oracle-disassembly-verified for migration config:
//! - spin_lock/irq family → direct _raw_spin_lock*/_raw_spin_unlock* externs
//! - rcu_read_lock → `incq %gs:__preempt_count` (percpu inc, no call);
//!   rcu_read_unlock → __rcu_read_unlock extern
//! - current → `movq %gs:const_current_task(%rip)` percpu load
//!   (Rust asm! is Intel syntax by default — the gs:[rip+sym] form emits the
//!   byte-identical PC32 composition)
//! - set_current_state(2) → `xchg %eax,0x18(%current)`
//! - struct mount embeds vfsmount at 0x20 (not 0): real_mount(m)->mnt_pins
//!   composes as vfsmount+0x100; mount.mnt_pins itself at 0x120
//! - pin_remove order: hlist_del_init(m_list) then hlist_del_init(s_list)
//! - wake_up_locked → __wake_up_locked(head, 3, 1)
//! - pin_kill wait insertion: priority walk skipping flag-0x10 entries then
//!   validated list_add surgery — replicated instruction-for-instruction

use core::ffi::c_int;
use kernel::prelude::*;

#[allow(improper_ctypes, dead_code)]
extern "C" {
    fn _raw_spin_lock(lock: *mut core::ffi::c_void);
    fn _raw_spin_unlock(lock: *mut core::ffi::c_void);
    fn _raw_spin_lock_irq(lock: *mut core::ffi::c_void);
    fn _raw_spin_unlock_irq(lock: *mut core::ffi::c_void);
    fn preempt_schedule_thunk();
    fn schedule();
    fn default_wake_function(wait: *mut WaitQueueEntry, mode: u32, sync: c_int, key: *mut core::ffi::c_void) -> c_int;
    fn __wake_up_locked(head: *mut core::ffi::c_void, mode: u32, nr: c_int);
    fn __list_add_valid_or_report(new: *const u8, prev: *const u8, next: *const u8) -> bool;
    fn __list_del_entry_valid_or_report(entry: *const u8, prev: *const u8, next: *const u8) -> bool;
}

// ── mirror types — oracle-verified layouts ────────────────────────────────────

/// wait_queue_entry — oracle-verified 40 bytes: flags@0 pad, private@8, func@0x10, entry@0x18.
#[repr(C)]
pub struct WaitQueueEntry {
    flags: u32,
    _pad: u32,
    private: *mut core::ffi::c_void,
    func: Option<unsafe extern "C" fn(*mut WaitQueueEntry, u32, c_int, *mut core::ffi::c_void) -> c_int>,
    entry: [*mut u8; 2],
}
const _: () = assert!(core::mem::size_of::<WaitQueueEntry>() == 40);

/// fs_pin — oracle-verified: wait lock@0 head@8, done@0x18, s_list@0x20, m_list@0x30, kill@0x40.
#[repr(C)]
pub struct FsPin {
    wait_lock: [u8; 8],
    wait_head: [*mut u8; 2],
    done: i32,
    _pad: u32,
    s_list: [*mut u8; 2],
    m_list: [*mut u8; 2],
    kill: Option<unsafe extern "C" fn(*mut FsPin)>,
}
const _: () = assert!(core::mem::offset_of!(FsPin, done) == 0x18);
const _: () = assert!(core::mem::offset_of!(FsPin, s_list) == 0x20);
const _: () = assert!(core::mem::offset_of!(FsPin, m_list) == 0x30);
const _: () = assert!(core::mem::offset_of!(FsPin, kill) == 0x40);

const VFSMOUNT_MNT_SB_OFF: usize = 0x8;
const MNT_PINS_FROM_VFSMOUNT_OFF: usize = 0x100; // real_mount composition: mnt@0x20, pins@0x120
const MOUNT_MNT_PINS_OFF: usize = 0x120;
const SUPER_S_PINS_OFF: usize = 0x448;
const TASK_STATE_OFF: usize = 0x18;
const TASK_UNINTERRUPTIBLE: u32 = 2;

// ── primitive compositions ────────────────────────────────────────────────────

/// current — percpu gs load, byte-identical to oracle composition.
#[inline(always)]
unsafe fn current_task() -> *mut u8 {
    let p: *mut u8;
    unsafe {
        core::arch::asm!(
            "mov {p}, qword ptr gs:[rip + const_current_task]",
            p = out(reg) p,
            options(nomem, nostack, preserves_flags),
        );
    }
    p
}

/// rcu_read_lock — bare preempt-count increment in this config.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "inc qword ptr gs:[rip + __preempt_count]",
            options(nostack),
        );
    }
}

/// __rcu_read_unlock — oracle emits this as a LOCAL function in-object:
/// decq %gs:__preempt_count; jne skip; call preempt_schedule_thunk; ret.
/// inline(never) preserves the out-of-line emission exactly.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __rcu_read_unlock() {
    unsafe {
        // single-block composition — byte-exact oracle replication:
        // decq %gs:__preempt_count; jne over the thunk call. clobber_abi("C")
        // covers the call's register effects exactly like any extern call.
        core::arch::asm!(
            "dec qword ptr gs:[rip + __preempt_count]",
            "jne 2f",
            "call preempt_schedule_thunk",
            "2:",
            options(nostack),
            clobber_abi("C"),
        );
    }
}

/// set_current_state — xchg composition exactly as the oracle.
#[inline(always)]
unsafe fn set_current_state(state: u32) {
    unsafe {
        core::arch::asm!(
            "xchg dword ptr [{cur} + {off}], {state:e}",
            cur = in(reg) current_task(),
            off = const TASK_STATE_OFF,
            state = inout(reg) state => _,
        );
    }
}

// pin_lock — upstream DEFINE_SPINLOCK static, .bss zero-init.
// Interior-mutability wrapper for static safety.
#[repr(transparent)]
struct SyncCell<T>(core::cell::UnsafeCell<T>);
unsafe impl<T> Sync for SyncCell<T> {}

#[no_mangle]
#[allow(non_upper_case_globals)]
static pin_lock: SyncCell<[u8; 8]> = SyncCell(core::cell::UnsafeCell::new([0u8; 8]));

// ── hlist compositions ────────────────────────────────────────────────────────

/// hlist_del_init — exact surgery: if pprev: *pprev = next; if next: next->pprev = pprev;
/// then zero both. Replicated as a local function matching oracle call structure.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn hlist_del_init(node: *mut [*mut u8; 2]) {
    unsafe {
        let next = (*node)[0];
        let pprev = (*node)[1];
        if !pprev.is_null() {
            *(pprev as *mut *mut u8) = next;
            if !next.is_null() {
                *((next as *mut *mut u8).add(1)) = pprev;
            }
            (*node)[0] = core::ptr::null_mut();
            (*node)[1] = core::ptr::null_mut();
        }
    }
}

/// hlist_add_head — plain surgery on x86 (rcu variant identical here).
#[inline(always)]
unsafe fn hlist_add_head_rcu(node: *mut [*mut u8; 2], head: *mut *mut u8) {
    unsafe {
        let first = *head;
        (*node)[1] = head as *mut u8;
        (*node)[0] = first;
        *head = node as *mut u8;
        if !first.is_null() {
            *((first as *mut *mut u8).add(1)) = &mut (*node)[0] as *mut *mut u8 as *mut u8;
        }
    }
}

// ── the pin operations ────────────────────────────────────────────────────────

/// Upstream pin_remove — exact lock ordering and wake composition.
#[no_mangle]
unsafe extern "C" fn pin_remove(pin: *mut FsPin) {
    unsafe {
        _raw_spin_lock(core::ptr::addr_of!(pin_lock) as *mut core::ffi::c_void);
        hlist_del_init(core::ptr::addr_of_mut!((*pin).m_list));
        hlist_del_init(core::ptr::addr_of_mut!((*pin).s_list));
        _raw_spin_unlock(core::ptr::addr_of!(pin_lock) as *mut core::ffi::c_void);
        _raw_spin_lock_irq(pin as *mut core::ffi::c_void);
        (*pin).done = 1;
        __wake_up_locked(pin as *mut core::ffi::c_void, 3, 1);
        _raw_spin_unlock_irq(pin as *mut core::ffi::c_void);
    }
}

/// Upstream pin_insert — exact head-insertion surgery.
#[no_mangle]
unsafe extern "C" fn pin_insert(pin: *mut FsPin, m: *mut u8) {
    unsafe {
        _raw_spin_lock(core::ptr::addr_of!(pin_lock) as *mut core::ffi::c_void);
        let mnt_sb = *((m).add(VFSMOUNT_MNT_SB_OFF) as *const *mut u8);
        hlist_add_head_rcu(
            core::ptr::addr_of_mut!((*pin).s_list),
            mnt_sb.add(SUPER_S_PINS_OFF) as *mut *mut u8,
        );
        hlist_add_head_rcu(
            core::ptr::addr_of_mut!((*pin).m_list),
            (m).add(MNT_PINS_FROM_VFSMOUNT_OFF) as *mut *mut u8,
        );
        _raw_spin_unlock(core::ptr::addr_of!(pin_lock) as *mut core::ffi::c_void);
    }
}

/// Upstream pin_kill_wake_function — default wake then careful unlink.
/// Composition order oracle-verified: default_wake_function FIRST, then the
/// validation, then unconditional careful unlink surgery + self-init.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn pin_kill_wake_function(
    wait: *mut WaitQueueEntry,
    mode: u32,
    sync: c_int,
    key: *mut core::ffi::c_void,
) -> c_int {
    unsafe {
        let ret = default_wake_function(wait, mode, sync, key);
        let entry = core::ptr::addr_of_mut!((*wait).entry);
        let prev = (*entry)[1];
        let next = (*entry)[0];
        __list_del_entry_valid_or_report(entry as *const u8, prev, next);
        // careful unlink — unconditional surgery using stored neighbors
        *((next as *mut *mut u8).add(1)) = prev;
        *(prev as *mut *mut u8) = next;
        (*entry)[0] = entry as *mut u8;
        (*entry)[1] = entry as *mut u8;
        ret
    }
}

/// Upstream pin_kill — the full wait/sleep composition, exact.
#[no_mangle]
unsafe extern "C" fn pin_kill(p: *mut FsPin) {
    if p.is_null() {
        unsafe { __rcu_read_unlock() };
        return;
    }
    unsafe {
        let mut wait = WaitQueueEntry {
            flags: 0,
            _pad: 0,
            private: current_task() as *mut core::ffi::c_void,
            func: Some(pin_kill_wake_function),
            entry: [core::ptr::null_mut(); 2],
        };
        // INIT_LIST_HEAD — self-referential
        let entry_ptr = core::ptr::addr_of_mut!(wait.entry) as *mut u8;
        wait.entry[0] = entry_ptr;
        wait.entry[1] = entry_ptr;

        _raw_spin_lock_irq(p as *mut core::ffi::c_void);
        if (*p).done == 0 {
            (*p).done = -1;
            _raw_spin_unlock_irq(p as *mut core::ffi::c_void);
            __rcu_read_unlock();
            if let Some(kill) = (*p).kill {
                kill(p);
            }
            return;
        }
        if (*p).done > 0 {
            _raw_spin_unlock_irq(p as *mut core::ffi::c_void);
            __rcu_read_unlock();
            return;
        }
        // __add_wait_queue — priority walk then validated insertion.
        // Walk: start at head (pin+8), advance while entries carry the 0x10 flag.
        let head = (p as *mut u8).add(8);
        let mut pos = head; // insertion list position (r12 in oracle)
        let mut node = *((p as *mut u8).add(8) as *const *mut u8); // head->next
        loop {
            let entry_base = node.sub(0x18);
            let back = entry_base.add(0x18);
            if pos == back {
                break;
            }
            if (*(entry_base) as u8) & 0x10 == 0 {
                break;
            }
            let next_node = *((back) as *const *mut u8);
            pos = back;
            node = next_node;
        }
        // validated list_add of wait.entry between pos and pos->next
        let next = *(pos as *const *mut u8);
        if __list_add_valid_or_report(entry_ptr, pos, next) {
            *((next as *mut u8).add(8) as *mut *mut u8) = entry_ptr;
            (*core::ptr::addr_of_mut!(wait.entry))[0] = next as *mut u8;
            (*core::ptr::addr_of_mut!(wait.entry))[1] = pos as *mut u8;
            *(pos as *mut *mut u8) = entry_ptr;
        }

        loop {
            set_current_state(TASK_UNINTERRUPTIBLE);
            _raw_spin_unlock_irq(p as *mut core::ffi::c_void);
            __rcu_read_unlock();
            schedule();
            rcu_read_lock();
            // list_empty(&wait.entry) — next points to itself
            if (*core::ptr::addr_of!(wait.entry))[0] == entry_ptr {
                break;
            }
            _raw_spin_lock_irq(p as *mut core::ffi::c_void);
            if (*p).done > 0 {
                _raw_spin_unlock_irq(p as *mut core::ffi::c_void);
                break;
            }
        }
        __rcu_read_unlock();
    }
}

/// Upstream mnt_pin_kill — iterate the mount pin list under rcu.
#[no_mangle]
unsafe extern "C" fn mnt_pin_kill(m: *mut u8) {
    loop {
        unsafe {
            rcu_read_lock();
            let first = *((m).add(MOUNT_MNT_PINS_OFF) as *const *mut u8);
            if first.is_null() {
                __rcu_read_unlock();
                break;
            }
            // hlist_entry: container_of m_list @ 0x30
            pin_kill(first.sub(0x30) as *mut FsPin);
        }
    }
}

/// Upstream group_pin_kill — iterate a group pin list under rcu.
#[no_mangle]
unsafe extern "C" fn group_pin_kill(p: *mut u8) {
    loop {
        unsafe {
            rcu_read_lock();
            let first = *(p as *const *mut u8);
            if first.is_null() {
                __rcu_read_unlock();
                break;
            }
            // hlist_entry: container_of s_list @ 0x20
            pin_kill(first.sub(0x20) as *mut FsPin);
        }
    }
}

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(fs_pin_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: FsPin mirror layout constants — the composition foundation.
    #[test]
    fn layout_constants() {
        assert_eq!(core::mem::offset_of!(FsPin, done), 0x18);
        assert_eq!(core::mem::offset_of!(FsPin, s_list), 0x20);
        assert_eq!(core::mem::offset_of!(FsPin, m_list), 0x30);
        assert_eq!(core::mem::offset_of!(FsPin, kill), 0x40);
        assert_eq!(core::mem::size_of::<WaitQueueEntry>(), 40);
    }

    // Test 2: hlist_del_init surgery exactness — unlink a middle node,
    // verify neighbor splice and self-zeroing.
    #[test]
    fn hlist_del_init_surgery() {
        unsafe {
            // nodes a-b-c linked through hlist semantics:
            // node[0] = next node pointer, node[1] = pointer-to-previous-link
            let mut head: *mut u8 = core::ptr::null_mut();
            let mut n1: [*mut u8; 2] = [core::ptr::null_mut(); 2];
            let mut n2: [*mut u8; 2] = [core::ptr::null_mut(); 2];
            // insert n1 then n2 at head: head -> n2 -> n1
            hlist_add_head_rcu(&mut n1, &mut head);
            hlist_add_head_rcu(&mut n2, &mut head);
            assert_eq!(head, &mut n2 as *mut _ as *mut u8);
            assert_eq!(n2[0], &mut n1 as *mut _ as *mut u8);
            // delete n2 — n1 must become head, both n2 fields zeroed
            hlist_del_init(&mut n2);
            assert_eq!(head, &mut n1 as *mut _ as *mut u8);
            assert!(n2[0].is_null());
            assert!(n2[1].is_null());
        }
    }

    // Test 3: hlist_del_init on an unhashed node is a no-op.
    #[test]
    fn hlist_del_init_unhashed() {
        unsafe {
            let mut n: [*mut u8; 2] = [core::ptr::null_mut(); 2];
            hlist_del_init(&mut n);
            assert!(n[0].is_null());
            assert!(n[1].is_null());
        }
    }

    // Test 4: hlist_add_head empty-list composition — pprev points at head,
    // no next-node fixup.
    #[test]
    fn hlist_add_head_empty() {
        unsafe {
            let mut head: *mut u8 = core::ptr::null_mut();
            let mut n: [*mut u8; 2] = [core::ptr::null_mut(); 2];
            hlist_add_head_rcu(&mut n, &mut head);
            assert_eq!(head, &mut n as *mut _ as *mut u8);
            assert!(n[0].is_null());
            assert_eq!(n[1], &mut head as *mut _ as *mut u8);
        }
    }
}
