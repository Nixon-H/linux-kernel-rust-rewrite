// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/cgroup/freezer.c`.
//!
//! cgroup freezer — object-verified compositions for this build:
//! - Pure-text object: no .data/.bss/.rodata content, no exports, no
//!   tracepoint machinery (TRACE_CGROUP_PATH compiles out entirely),
//!   no lockdep, no WARN_ON_ONCE remnants (CONFIG_BUG unset).
//! - struct cgroup offsets: flags @0xf8 (CGRP_FREEZE bit 2, CGRP_FROZEN
//!   bit 3 — byte-narrowed lock orb/andb compositions), parent @0xb8,
//!   nr_descendants @0x108 (u32), events_file @0x170, self embedded
//!   at +0 (css->cgroup @+0, css->flags @0x4c, CSS_ONLINE bit 1).
//! - cgroup.freezer offsets: freeze @0x300 (u8), e_freeze @0x301 (u8),
//!   nr_frozen_descendants @0x304, nr_frozen_tasks @0x308,
//!   freeze_seq @0x30c (write_seqcount begin/end = plain incl),
//!   freeze_start_nsec @0x310, frozen_nsec @0x318.
//! - task_struct offsets: thread-info flags @+0 (TIF_SIGPENDING bit 1,
//!   lock orb $0x2 composition), flags @0x2c (PF_KTHREAD 0x200000),
//!   jobctl @0x3f0 (JOBCTL_TRAP_FREEZE 0x800000), frozen bitfield byte
//!   @0x400 bit 0x20, sighand @0x5d8 (siglock at +0), css_set @0x6b0
//!   with dfl_cgrp at css_set+0x18.
//! - current = movq %gs:const_current_task(%rip) composition.
//! - css_task_iter is a 0x68-byte opaque on-stack object.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

unsafe extern "C" {
    fn cgroup_file_notify(file: *mut c_void);
    fn __cgroup_task_count(cgrp: *mut c_void) -> i32;
    fn css_next_descendant_pre(pos: *mut c_void, root: *mut c_void) -> *mut c_void;
    fn css_rightmost_descendant(pos: *mut c_void) -> *mut c_void;
    fn css_task_iter_start(css: *mut c_void, flags: u32, it: *mut c_void);
    fn css_task_iter_next(it: *mut c_void) -> *mut c_void;
    fn css_task_iter_end(it: *mut c_void);
    fn ktime_get() -> u64;
    fn lock_task_sighand(task: *mut c_void, flags: *mut u64) -> *mut c_void;
    fn signal_wake_up_state(task: *mut c_void, state: u32);
    fn wake_up_process(task: *mut c_void);
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: u64);
    static css_set_lock: u8;
}

// struct cgroup offsets (object-verified)
const CGRP_PARENT_OFF: usize = 0xb8;
const CGRP_FLAGS_OFF: usize = 0xf8;
const CGRP_NR_DESCENDANTS_OFF: usize = 0x108;
const CGRP_EVENTS_FILE_OFF: usize = 0x170;
const CGRP_CSS_FLAGS_OFF: usize = 0x4c;

// cgroup.freezer offsets (object-verified)
const FREEZER_FREEZE_OFF: usize = 0x300;
const FREEZER_E_FREEZE_OFF: usize = 0x301;
const FREEZER_NR_FROZEN_DESC_OFF: usize = 0x304;
const FREEZER_NR_FROZEN_TASKS_OFF: usize = 0x308;
const FREEZER_FREEZE_SEQ_OFF: usize = 0x30c;
const FREEZER_FREEZE_START_OFF: usize = 0x310;
const FREEZER_FROZEN_NSEC_OFF: usize = 0x318;

// task_struct offsets (object-verified)
const TASK_TIF_FLAGS_OFF: usize = 0x0;
const TASK_FLAGS_OFF: usize = 0x2c;
const TASK_JOBCTL_OFF: usize = 0x3f0;
const TASK_FROZEN_OFF: usize = 0x400;
const TASK_SIGHAND_OFF: usize = 0x5d8;
const TASK_CSS_SET_OFF: usize = 0x6b0;
const CSS_SET_DFL_CGRP_OFF: usize = 0x18;

const PF_KTHREAD: u32 = 0x200000;
const JOBCTL_TRAP_FREEZE: u64 = 0x800000;
const CSS_ONLINE: u8 = 0x2;

/// current — movq %gs:const_current_task(%rip) composition.
#[inline(always)]
unsafe fn current_task() -> *mut u8 {
    let p: *mut u8;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {0}",
            out(reg) p,
            options(att_syntax, nostack, readonly),
        );
    }
    p
}

/// set_bit/clear_bit of cgroup flags — byte-narrowed lock orb/andb
/// compositions with the immediate baked in, exactly as the pristine
/// object emits them (`lock orb $0x8`, `lock andb $0xf7`, ...).
#[inline(always)]
unsafe fn cgrp_flags_orb(cgrp: *mut u8, imm: u8) {
    unsafe {
        if imm == 0x8 {
            core::arch::asm!(
                "lock orb $0x8, ({0})",
                in(reg) cgrp.add(CGRP_FLAGS_OFF),
                options(att_syntax),
            );
        } else {
            core::arch::asm!(
                "lock orb $0x4, ({0})",
                in(reg) cgrp.add(CGRP_FLAGS_OFF),
                options(att_syntax),
            );
        }
    }
}

#[inline(always)]
unsafe fn cgrp_flags_andb(cgrp: *mut u8, imm: u8) {
    unsafe {
        if imm == 0xf7 {
            core::arch::asm!(
                "lock andb $0xf7, ({0})",
                in(reg) cgrp.add(CGRP_FLAGS_OFF),
                options(att_syntax),
            );
        } else {
            core::arch::asm!(
                "lock andb $0xfb, ({0})",
                in(reg) cgrp.add(CGRP_FLAGS_OFF),
                options(att_syntax),
            );
        }
    }
}

/// test_bit of the cgroup flags byte — object-verified narrowing form.
#[inline(always)]
unsafe fn cgrp_flags_test(cgrp: *mut u8, bit: u8) -> bool {
    unsafe { (core::ptr::read(cgrp.add(CGRP_FLAGS_OFF)) & bit) != 0 }
}

/// task_dfl_cgroup — css_set @task+0x6b0, dfl_cgrp @css_set+0x18.
#[inline(always)]
unsafe fn task_dfl_cgroup(task: *mut u8) -> *mut u8 {
    unsafe {
        let css_set = core::ptr::read(task.add(TASK_CSS_SET_OFF) as *const *mut u8);
        core::ptr::read(css_set.add(CSS_SET_DFL_CGRP_OFF) as *const *mut u8)
    }
}

/// cgroup_parent — parent link @cgroup+0xb8.
#[inline(always)]
unsafe fn cgroup_parent(cgrp: *mut u8) -> *mut u8 {
    unsafe { core::ptr::read(cgrp.add(CGRP_PARENT_OFF) as *const *mut u8) }
}

/// cgroup_is_dead — !(self.flags & CSS_ONLINE), css flags @+0x4c.
#[inline(always)]
unsafe fn cgroup_is_dead(cgrp: *mut u8) -> bool {
    unsafe { (core::ptr::read(cgrp.add(CGRP_CSS_FLAGS_OFF)) & CSS_ONLINE) == 0 }
}

/// cgroup_inc_frozen_cnt — freezer.nr_frozen_tasks++.
#[inline(always)]
unsafe fn cgroup_inc_frozen_cnt(cgrp: *mut u8) {
    unsafe {
        let p = cgrp.add(FREEZER_NR_FROZEN_TASKS_OFF) as *mut i32;
        core::ptr::write(p, core::ptr::read(p).wrapping_add(1));
    }
}

/// cgroup_dec_frozen_cnt — freezer.nr_frozen_tasks-- (WARN compiles out).
#[inline(always)]
unsafe fn cgroup_dec_frozen_cnt(cgrp: *mut u8) {
    unsafe {
        let p = cgrp.add(FREEZER_NR_FROZEN_TASKS_OFF) as *mut i32;
        core::ptr::write(p, core::ptr::read(p).wrapping_sub(1));
    }
}

/// cgroup_update_frozen_flag — update CGRP_FROZEN of cgroup.flags.
/// Returns true if the flags were updated.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroup_update_frozen_flag(cgrp: *mut u8, frozen: bool) -> bool {
    unsafe {
        // test_bit(CGRP_FROZEN, &cgrp->flags) == frozen — object-verified
        // byte-narrowed shift/and extraction of bit 3.
        let flags = core::ptr::read(cgrp.add(CGRP_FLAGS_OFF) as *const u64);
        let is_frozen = ((flags >> 3) & 1) as u8;
        if is_frozen == frozen as u8 {
            return false;
        }
        if frozen {
            cgrp_flags_orb(cgrp, 0x8);
        } else {
            cgrp_flags_andb(cgrp, 0xf7);
        }
        cgroup_file_notify(cgrp.add(CGRP_EVENTS_FILE_OFF) as *mut c_void);
        // TRACE_CGROUP_PATH compiles out in this configuration.
        true
    }
}

/// cgroup_propagate_frozen — propagate the frozen state upwards.
#[inline(always)]
unsafe fn cgroup_propagate_frozen(mut cgrp: *mut u8, frozen: bool) {
    unsafe {
        let mut desc: i32 = 1;
        loop {
            cgrp = cgroup_parent(cgrp);
            if cgrp.is_null() {
                break;
            }
            if frozen {
                let p = cgrp.add(FREEZER_NR_FROZEN_DESC_OFF) as *mut i32;
                core::ptr::write(p, core::ptr::read(p).wrapping_add(desc));
                if !cgrp_flags_test(cgrp, 0x4)
                    || core::ptr::read(p)
                        != core::ptr::read(cgrp.add(CGRP_NR_DESCENDANTS_OFF) as *const i32)
                {
                    continue;
                }
            } else {
                let p = cgrp.add(FREEZER_NR_FROZEN_DESC_OFF) as *mut i32;
                core::ptr::write(p, core::ptr::read(p).wrapping_sub(desc));
            }
            if cgroup_update_frozen_flag(cgrp, frozen) {
                desc = desc.wrapping_add(1);
            }
        }
    }
}

/// cgroup_update_frozen — revisit the cgroup frozen state.
///
/// # Safety
///
/// Upstream kernel internal interface contract; css_set_lock held.
#[no_mangle]
pub unsafe extern "C" fn cgroup_update_frozen(cgrp: *mut u8) {
    unsafe {
        let mut frozen = false;
        if cgrp_flags_test(cgrp, 0x4) {
            let nr_frozen = core::ptr::read(cgrp.add(FREEZER_NR_FROZEN_TASKS_OFF) as *const i32);
            frozen = nr_frozen == __cgroup_task_count(cgrp as *mut c_void);
        }
        if cgroup_update_frozen_flag(cgrp, frozen) {
            cgroup_propagate_frozen(cgrp, frozen);
        }
    }
}

/// cgroup_enter_frozen — enter frozen/stopped state if not yet there.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn cgroup_enter_frozen() {
    unsafe {
        let current = current_task();
        if core::ptr::read(current.add(TASK_FROZEN_OFF)) & 0x20 != 0 {
            return;
        }
        let lock = &raw const css_set_lock as *mut c_void;
        _raw_spin_lock_irq(lock);
        core::ptr::write(
            current.add(TASK_FROZEN_OFF),
            core::ptr::read(current.add(TASK_FROZEN_OFF)) | 0x20,
        );
        let cgrp = task_dfl_cgroup(current);
        cgroup_inc_frozen_cnt(cgrp);
        cgroup_update_frozen(cgrp);
        _raw_spin_unlock_irq(lock);
    }
}

/// cgroup_leave_frozen — conditionally leave frozen/stopped state.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn cgroup_leave_frozen(always_leave: bool) {
    unsafe {
        let lock = &raw const css_set_lock as *mut c_void;
        _raw_spin_lock_irq(lock);
        let current = current_task();
        let cgrp = task_dfl_cgroup(current);
        if always_leave || !cgrp_flags_test(cgrp, 0x4) {
            cgroup_dec_frozen_cnt(cgrp);
            cgroup_update_frozen(cgrp);
            // WARN_ON_ONCE(!current->frozen) compiles out.
            core::ptr::write(
                current.add(TASK_FROZEN_OFF),
                core::ptr::read(current.add(TASK_FROZEN_OFF)) & 0xdf,
            );
        } else if (core::ptr::read(current.add(TASK_JOBCTL_OFF) as *const u64) & JOBCTL_TRAP_FREEZE)
            == 0
        {
            let sighand = core::ptr::read(current.add(TASK_SIGHAND_OFF) as *const *mut u8);
            _raw_spin_lock(sighand as *mut c_void);
            let jobctl = core::ptr::read(current.add(TASK_JOBCTL_OFF) as *const u64);
            core::ptr::write(
                current.add(TASK_JOBCTL_OFF) as *mut u64,
                jobctl | JOBCTL_TRAP_FREEZE,
            );
            // set_thread_flag(TIF_SIGPENDING) — lock orb $0x2 composition.
            core::arch::asm!(
                "lock orb $0x2, ({0})",
                in(reg) current.add(TASK_TIF_FLAGS_OFF),
                options(att_syntax),
            );
            _raw_spin_unlock(sighand as *mut c_void);
        }
        _raw_spin_unlock_irq(lock);
    }
}

/// cgroup_freeze_task — freeze or unfreeze the task via JOBCTL_TRAP_FREEZE.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroup_freeze_task(task: *mut u8, freeze: bool) {
    unsafe {
        let mut flags: u64 = 0;
        // If the task is about to die, don't bother freezing it.
        if lock_task_sighand(task as *mut c_void, &mut flags).is_null() {
            return;
        }
        if freeze {
            let jobctl = core::ptr::read(task.add(TASK_JOBCTL_OFF) as *const u64);
            core::ptr::write(
                task.add(TASK_JOBCTL_OFF) as *mut u64,
                jobctl | JOBCTL_TRAP_FREEZE,
            );
            signal_wake_up_state(task as *mut c_void, 0);
        } else {
            let jobctl = core::ptr::read(task.add(TASK_JOBCTL_OFF) as *const u64);
            core::ptr::write(
                task.add(TASK_JOBCTL_OFF) as *mut u64,
                jobctl & !JOBCTL_TRAP_FREEZE,
            );
            wake_up_process(task as *mut c_void);
        }
        // unlock_task_sighand: spin_unlock_irqrestore(&sighand->siglock).
        let sighand = core::ptr::read(task.add(TASK_SIGHAND_OFF) as *const *mut u8);
        _raw_spin_unlock_irqrestore(sighand as *mut c_void, flags);
    }
}

/// cgroup_do_freeze — freeze or unfreeze all tasks in the cgroup.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cgroup_do_freeze(cgrp: *mut u8, freeze: bool, ts_nsec: u64) {
    unsafe {
        let lock = &raw const css_set_lock as *mut c_void;
        // css_task_iter: opaque 0x68-byte on-stack object, filled by
        // css_task_iter_start — never initialized wholesale.
        let mut it = core::mem::MaybeUninit::<[u8; 0x68]>::uninit();

        _raw_spin_lock_irq(lock);
        // write_seqcount_begin(&cgrp->freezer.freeze_seq) — plain incl.
        let seq = cgrp.add(FREEZER_FREEZE_SEQ_OFF) as *mut i32;
        core::ptr::write(seq, core::ptr::read(seq).wrapping_add(1));
        if freeze {
            cgrp_flags_orb(cgrp, 0x4);
            core::ptr::write(cgrp.add(FREEZER_FREEZE_START_OFF) as *mut u64, ts_nsec);
        } else {
            cgrp_flags_andb(cgrp, 0xfb);
            let start = core::ptr::read(cgrp.add(FREEZER_FREEZE_START_OFF) as *const u64);
            let frozen_so_far = core::ptr::read(cgrp.add(FREEZER_FROZEN_NSEC_OFF) as *const u64);
            core::ptr::write(
                cgrp.add(FREEZER_FROZEN_NSEC_OFF) as *mut u64,
                frozen_so_far.wrapping_add(ts_nsec.wrapping_sub(start)),
            );
        }
        // write_seqcount_end — plain incl.
        core::ptr::write(seq, core::ptr::read(seq).wrapping_add(1));
        _raw_spin_unlock_irq(lock);

        // TRACE_CGROUP_PATH compiles out in this configuration.

        // &cgrp->self == cgrp: struct cgroup embeds self at offset 0.
        css_task_iter_start(cgrp as *mut c_void, 0, it.as_mut_ptr() as *mut c_void);
        loop {
            let task = css_task_iter_next(it.as_mut_ptr() as *mut c_void) as *mut u8;
            if task.is_null() {
                break;
            }
            // Ignore kernel threads.
            if core::ptr::read(task.add(TASK_FLAGS_OFF) as *const u32) & PF_KTHREAD != 0 {
                continue;
            }
            cgroup_freeze_task(task, freeze);
        }
        css_task_iter_end(it.as_mut_ptr() as *mut c_void);

        // Revisit the cgroup state to cover empty leaf cgroups.
        _raw_spin_lock_irq(lock);
        if core::ptr::read(cgrp.add(CGRP_NR_DESCENDANTS_OFF) as *const i32)
            == core::ptr::read(cgrp.add(FREEZER_NR_FROZEN_DESC_OFF) as *const i32)
        {
            cgroup_update_frozen(cgrp);
        }
        _raw_spin_unlock_irq(lock);
    }
}

/// cgroup_freezer_migrate_task — adjust task state and revisit src/dst.
///
/// # Safety
///
/// Upstream kernel internal interface contract; css_set_lock held.
#[no_mangle]
pub unsafe extern "C" fn cgroup_freezer_migrate_task(
    task: *mut u8,
    src: *mut u8,
    dst: *mut u8,
) {
    unsafe {
        // Kernel threads are not supposed to be frozen at all.
        if core::ptr::read(task.add(TASK_FLAGS_OFF) as *const u32) & PF_KTHREAD != 0 {
            return;
        }
        let frozen = core::ptr::read(task.add(TASK_FROZEN_OFF)) & 0x20 != 0;
        // Nothing to do if neither cgroup is freezing and task not frozen.
        if !cgrp_flags_test(src, 0x4) && !cgrp_flags_test(dst, 0x4) && !frozen {
            return;
        }
        if frozen {
            cgroup_inc_frozen_cnt(dst);
            cgroup_dec_frozen_cnt(src);
        }
        cgroup_update_frozen(dst);
        cgroup_update_frozen(src);
        // Force the task to the desired state.
        let freeze = cgrp_flags_test(dst, 0x4);
        cgroup_freeze_task(task, freeze);
    }
}

/// cgroup_freeze — freeze or unfreeze the cgroup tree.
///
/// # Safety
///
/// Upstream kernel internal interface contract; cgroup_mutex held.
#[no_mangle]
pub unsafe extern "C" fn cgroup_freeze(cgrp: *mut u8, freeze: bool) {
    unsafe {
        // Nothing changed? Just exit.
        if core::ptr::read(cgrp.add(FREEZER_FREEZE_OFF)) == freeze as u8 {
            return;
        }
        core::ptr::write(cgrp.add(FREEZER_FREEZE_OFF), freeze as u8);
        let ts_nsec = ktime_get();

        let mut applied = false;
        // css_for_each_descendant_pre(css, &cgrp->self) — self at +0.
        let mut css = css_next_descendant_pre(
            core::ptr::null_mut(),
            cgrp as *mut c_void,
        );
        while !css.is_null() {
            let dsct = core::ptr::read(css as *const *mut u8);
            if !cgroup_is_dead(dsct) {
                let old_e = core::ptr::read(dsct.add(FREEZER_E_FREEZE_OFF));
                let parent = cgroup_parent(dsct);
                let self_freeze = core::ptr::read(dsct.add(FREEZER_FREEZE_OFF));
                let parent_e = core::ptr::read(parent.add(FREEZER_E_FREEZE_OFF));
                let new_e: u8 = if self_freeze != 0 { 1 } else { parent_e };
                core::ptr::write(dsct.add(FREEZER_E_FREEZE_OFF), new_e);
                if new_e == old_e {
                    // No change — skip the whole subtree.
                    css = css_rightmost_descendant(css as *mut c_void);
                } else {
                    cgroup_do_freeze(dsct, freeze, ts_nsec);
                    applied = true;
                }
            }
            css = css_next_descendant_pre(css as *mut c_void, cgrp as *mut c_void);
        }

        if !applied {
            // TRACE compiles out; only the notification remains.
            cgroup_file_notify(cgrp.add(CGRP_EVENTS_FILE_OFF) as *mut c_void);
        }
    }
}

// Empty .data/.bss section parity with the pristine gcc object (gcc
// emits both even when this translation unit contributes nothing).
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".previous",
    ".section .bss,\"aw\",@nobits",
    ".previous",
);
