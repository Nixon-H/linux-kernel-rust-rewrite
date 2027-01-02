// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of fs/fs_pin.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::arch::asm;
use core::mem::MaybeUninit;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

#[repr(C)]
pub struct FsPin {
    wait: bindings::wait_queue_head,
    done: c_int,
    s_list: bindings::hlist_node,
    m_list: bindings::hlist_node,
    kill: Option<unsafe extern "C" fn(*mut FsPin)>,
}

#[repr(C, align(4))]
struct RawSpin([u8; 4]);

static mut PIN_LOCK: RawSpin = RawSpin([0; 4]);

#[inline(always)]
unsafe fn lock_ptr(lock: *mut bindings::spinlock_t) -> *mut bindings::raw_spinlock_t {
    lock.cast()
}

#[inline(always)]
unsafe fn rcu_read_lock() {
    asm!("incl %gs:__preempt_count(%rip)", options(nostack, att_syntax));
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    let zero: u8;
    asm!(
        "decl %gs:__preempt_count(%rip)",
        "sete {zero}",
        zero = out(reg_byte) zero,
        options(nostack, att_syntax),
    );
    if zero != 0 {
        bindings::preempt_schedule_thunk();
    }
}

#[inline(always)]
unsafe fn current_task_ptr() -> *mut bindings::task_struct {
    let task: *mut bindings::task_struct;
    asm!("movq %gs:current_task(%rip), {}", out(reg) task, options(nostack, readonly, att_syntax, preserves_flags));
    task
}

#[inline(always)]
unsafe fn set_current_state(state: c_int) {
    let task = current_task_ptr();
    (*task).__state = state as _;
    asm!("", options(nostack, att_syntax, preserves_flags));
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

#[inline(always)]
unsafe fn hlist_del_init(n: *mut bindings::hlist_node) {
    let pprev = (*n).pprev;
    if !pprev.is_null() {
        let next = (*n).next;
        *pprev = next;
        if !next.is_null() {
            (*next).pprev = pprev;
        }
        (*n).next = ptr::null_mut();
        (*n).pprev = ptr::null_mut();
    }
}

#[inline(always)]
unsafe fn hlist_add_head_rcu(n: *mut bindings::hlist_node, h: *mut bindings::hlist_head) {
    let first = (*h).first;
    (*n).next = first;
    (*n).pprev = ptr::addr_of_mut!((*h).first);
    (*h).first = n;
    if !first.is_null() {
        (*first).pprev = ptr::addr_of_mut!((*n).next);
    }
}

#[inline(always)]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    let next = (*head).next;
    (*new).next = next;
    (*new).prev = head;
    (*next).prev = new;
    (*head).next = new;
}

#[inline(always)]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    let prev = (*entry).prev;
    let next = (*entry).next;
    (*next).prev = prev;
    (*prev).next = next;
    (*entry).prev = entry;
    let next_ptr = ptr::addr_of_mut!((*entry).next) as *mut *mut bindings::list_head;
    core::sync::atomic::AtomicPtr::from_ptr(next_ptr).store(entry, core::sync::atomic::Ordering::Release);
}

#[inline(always)]
unsafe fn list_empty(entry: *mut bindings::list_head) -> bool {
    (*entry).next == entry
}

#[no_mangle]
pub unsafe extern "C" fn pin_remove(pin: *mut FsPin) {
    let lock = ptr::addr_of_mut!(PIN_LOCK) as *mut bindings::spinlock_t;
    bindings::_raw_spin_lock(lock_ptr(lock));
    hlist_del_init(ptr::addr_of_mut!((*pin).m_list));
    hlist_del_init(ptr::addr_of_mut!((*pin).s_list));
    bindings::_raw_spin_unlock(lock_ptr(lock));
    bindings::_raw_spin_lock_irq(lock_ptr(ptr::addr_of_mut!((*pin).wait.lock)));
    (*pin).done = 1;
    bindings::__wake_up_locked(ptr::addr_of_mut!((*pin).wait), 3, 1);
    bindings::_raw_spin_unlock_irq(lock_ptr(ptr::addr_of_mut!((*pin).wait.lock)));
}

#[no_mangle]
pub unsafe extern "C" fn pin_insert(pin: *mut FsPin, m: *mut bindings::vfsmount) {
    let lock = ptr::addr_of_mut!(PIN_LOCK) as *mut bindings::spinlock_t;
    bindings::_raw_spin_lock(lock_ptr(lock));
    let sb = (*m).mnt_sb;
    hlist_add_head_rcu(
        ptr::addr_of_mut!((*pin).s_list),
        ptr::addr_of_mut!((*sb).s_pins),
    );
    let mount_pins = (m as *mut u8).add(0x100) as *mut bindings::hlist_head;
    hlist_add_head_rcu(ptr::addr_of_mut!((*pin).m_list), mount_pins);
    bindings::_raw_spin_unlock(lock_ptr(lock));
}

unsafe extern "C" fn pin_kill_wake_function(
    wait: *mut bindings::wait_queue_entry,
    mode: c_uint,
    sync: c_int,
    key: *mut c_void,
) -> c_int {
    let ret = bindings::default_wake_function(wait, mode, sync, key);
    list_del_init(ptr::addr_of_mut!((*wait).entry));
    ret
}

#[no_mangle]
pub unsafe extern "C" fn pin_kill(p: *mut FsPin) {
    if p.is_null() {
        rcu_read_unlock();
        return;
    }

    let mut wait_storage = MaybeUninit::<bindings::wait_queue_entry>::uninit();
    let wait = wait_storage.as_mut_ptr();
    (*wait).flags = 0;
    (*wait).private = current_task_ptr() as *mut c_void;
    (*wait).func = Some(pin_kill_wake_function);
    (*wait).entry.next = ptr::addr_of_mut!((*wait).entry);
    (*wait).entry.prev = ptr::addr_of_mut!((*wait).entry);

    let wait_lock = ptr::addr_of_mut!((*p).wait.lock);
    bindings::_raw_spin_lock_irq(lock_ptr(wait_lock));
    if (*p).done == 0 {
        (*p).done = -1;
        bindings::_raw_spin_unlock_irq(lock_ptr(wait_lock));
        rcu_read_unlock();
        if let Some(kill) = (*p).kill {
            kill(p);
        }
        return;
    }
    if (*p).done > 0 {
        bindings::_raw_spin_unlock_irq(lock_ptr(wait_lock));
        rcu_read_unlock();
        return;
    }

    list_add(
        ptr::addr_of_mut!((*wait).entry),
        ptr::addr_of_mut!((*p).wait.head),
    );
    loop {
        set_current_state(bindings::TASK_UNINTERRUPTIBLE as c_int);
        bindings::_raw_spin_unlock_irq(lock_ptr(wait_lock));
        rcu_read_unlock();
        bindings::schedule();
        rcu_read_lock();
        if list_empty(ptr::addr_of_mut!((*wait).entry)) {
            break;
        }
        bindings::_raw_spin_lock_irq(lock_ptr(wait_lock));
        if (*p).done > 0 {
            bindings::_raw_spin_unlock_irq(lock_ptr(wait_lock));
            break;
        }
    }
    rcu_read_unlock();
}

#[no_mangle]
pub unsafe extern "C" fn mnt_pin_kill(m: *mut bindings::mount) {
    loop {
        rcu_read_lock();
        let mount_pins = (m as *mut u8).add(0x120) as *mut bindings::hlist_head;
        let p = (*mount_pins).first;
        if p.is_null() {
            rcu_read_unlock();
            break;
        }
        pin_kill((p as *mut u8).sub(0x30) as *mut FsPin);
    }
}

#[no_mangle]
pub unsafe extern "C" fn group_pin_kill(p: *mut bindings::hlist_head) {
    loop {
        rcu_read_lock();
        let q = (*p).first;
        if q.is_null() {
            rcu_read_unlock();
            break;
        }
        pin_kill((q as *mut u8).sub(0x20) as *mut FsPin);
    }
}
