// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/is_single_threaded.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::arch::asm;

const TASK_MM: usize = 0x3c8;
const TASK_SIGNAL: usize = 0x5d0;
const TASK_FLAGS: usize = 0x2e;
const TASK_TASKS: usize = 0x378;
const TASK_GROUP_LEADER: usize = 0x480;
const TASK_THREAD_NODE: usize = 0x4f0;
const SIGNAL_LIVE: usize = 0x4;
const SIGNAL_THREAD_HEAD: usize = 0x10;
const MM_USERS: usize = 0x70;
const PF_KTHREAD: u8 = 0x20;

extern "C" {
    static init_task: [u8; 0];
    fn preempt_schedule_thunk();
}

#[inline(always)]
unsafe fn current_task() -> *mut u8 {
    let p: *mut u8;
    asm!(
        "mov {p}, qword ptr gs:[rip + current_task]",
        p = out(reg) p,
        options(nomem, nostack, preserves_flags),
    );
    p
}

#[inline(always)]
unsafe fn preempt_count_inc() {
    asm!(
        "inc qword ptr gs:[rip + __preempt_count]",
        options(nomem, nostack, preserves_flags),
    );
}

#[inline(always)]
unsafe fn preempt_count_dec() -> bool {
    let zero: u8;
    asm!(
        "dec qword ptr gs:[rip + __preempt_count]",
        "sete {z}",
        z = out(reg_byte) zero,
        options(nomem, nostack, preserves_flags),
    );
    zero != 0
}

#[inline(always)]
unsafe fn rcu_read_lock() {
    preempt_count_inc();
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    if preempt_count_dec() {
        preempt_schedule_thunk();
    }
}

#[no_mangle]
pub unsafe extern "C" fn current_is_single_threaded() -> bool {
    let task = current_task();
    let mm = *(task.add(TASK_MM) as *const *mut u8);
    let signal = *(task.add(TASK_SIGNAL) as *const *mut u8);
    let live = *(signal.add(SIGNAL_LIVE) as *const i32);
    if live != 1 {
        return false;
    }
    let mm_users = *(mm.add(MM_USERS) as *const i32);
    if mm_users == 1 {
        return true;
    }

    rcu_read_lock();
    let init = core::ptr::addr_of!(init_task) as *mut u8;
    let mut p = (*(init.add(TASK_TASKS) as *const *mut u8)).sub(TASK_TASKS);
    while p != init {
        if (*(p.add(TASK_FLAGS)) & PF_KTHREAD) != 0 {
            p = (*(p.add(TASK_TASKS) as *const *mut u8)).sub(TASK_TASKS);
            continue;
        }
        let group_leader = *(task.add(TASK_GROUP_LEADER) as *const *mut u8);
        if p == group_leader {
            p = (*(p.add(TASK_TASKS) as *const *mut u8)).sub(TASK_TASKS);
            continue;
        }

        let psignal = *(p.add(TASK_SIGNAL) as *const *mut u8);
        let head = psignal.add(SIGNAL_THREAD_HEAD);
        let mut node = *(head as *const *mut u8);
        loop {
            if node == head {
                break;
            }
            let t = node.sub(TASK_THREAD_NODE);
            if *(t.add(TASK_MM) as *const *mut u8) == mm {
                rcu_read_unlock();
                return false;
            }
            if !(*(t.add(TASK_MM) as *const *mut u8)).is_null() {
                break;
            }
            node = *(node as *const *mut u8);
        }
        p = (*(p.add(TASK_TASKS) as *const *mut u8)).sub(TASK_TASKS);
    }
    rcu_read_unlock();
    true
}

kernel::export_c_symbol!(current_is_single_threaded);
