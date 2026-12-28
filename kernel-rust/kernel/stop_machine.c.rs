// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/stop_machine.c`.
//!
//! Configuration/layout facts verified against the pristine object:
//! - NR_CPUS=2, so cpumask first/weight/test compositions mask to bits 0..1.
//!   cpumask_weight uses the x86 `__arch_hweight64` ALTERNATIVE: a call to
//!   __sw_hweight64 with a five-byte POPCNT replacement (feature 151).
//! - struct cpu_stopper is 0x60 bytes: thread @0, lock @8, enabled @0xc,
//!   works @0x10, embedded stop_work @0x20, caller @0x50, fn @0x58.
//! - struct cpu_stop_work slots are list @0, fn @0x10, caller @0x18,
//!   arg @0x20, done @0x28 (size 0x30). struct cpu_stop_done is 0x28 bytes:
//!   nr_todo @0, ret @4, completion @8, swait head @0x10.
//! - struct multi_stop_data is 0x28 bytes: fn @0, data @8, num_threads @0x10,
//!   active_cpus @0x18, state @0x20, thread_ack @0x24.
//! - CONFIG_BUG is unset, but x86 BUG_ON retains its ud2 trap composition;
//!   WARN/WARN_ON_ONCE side effects compile away. cond_resched() and
//!   hard_irq_disable() compile away in this configuration.
//! - The weak stop_machine_yield fallback is emitted in assembly to preserve
//!   weak-symbol interposition exactly.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;
use core::sync::atomic::{compiler_fence, Ordering};

type CpuStopFn = unsafe extern "C" fn(*mut c_void) -> i32;

unsafe extern "C" {
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> u64;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: u64);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn __init_swait_queue_head(q: *mut c_void, name: *const u8, key: *const c_void);
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn complete(completion: *mut c_void);
    fn completion_done(completion: *mut c_void) -> bool;
    fn wait_for_completion(completion: *mut c_void);
    fn wake_up_process(task: *mut c_void) -> i32;
    fn sched_set_stop_task(cpu: i32, stop: *mut c_void);
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn mutex_trylock(lock: *mut c_void) -> i32;
    fn lockdep_assert_cpus_held();
    fn cpus_read_lock();
    fn cpus_read_unlock();
    fn kthread_park(task: *mut c_void) -> i32;
    fn kthread_unpark(task: *mut c_void);
    fn smpboot_register_percpu_thread(thread: *mut c_void) -> i32;
    fn rcu_momentary_eqs();
    fn preempt_schedule_thunk();
    fn _printk(fmt: *const u8, ...);
    fn stop_machine_yield(cpumask: *const u8);

    static __per_cpu_offset: u8;
    static cpu_number: u8;
    static __cpu_online_mask: u64;
    static __cpu_active_mask: u64;
    static __cpu_possible_mask: u64;
    static cpu_bit_bitmap: u8;
    static cpu_sibling_map: u8;
    static __num_online_cpus: i32;

    // File-local labels emitted in the assembly blobs below.
    static cpu_stopper: u8;
    static stop_cpus_in_progress: u8;
    static stop_cpus_mutex: u8;
    static stop_machine_initialized: u8;
    static stop_lock_class_key: u8;
    static stop_wait_name: u8;
    static stop_info_fmt: u8;
    static cpu_stop_threads: u8;
}

const NR_CPUS: u32 = 2;
const ENOENT: i32 = 2;
const EDEADLK: i32 = 35;

const STOPPER_THREAD: usize = 0x0;
const STOPPER_LOCK: usize = 0x8;
const STOPPER_ENABLED: usize = 0xc;
const STOPPER_WORKS: usize = 0x10;
const STOPPER_STOP_WORK: usize = 0x20;
const STOPPER_CALLER: usize = 0x50;
const STOPPER_FN: usize = 0x58;

const WORK_FN: usize = 0x10;
const WORK_CALLER: usize = 0x18;
const WORK_ARG: usize = 0x20;
const WORK_DONE: usize = 0x28;

const DONE_NR_TODO: usize = 0x0;
const DONE_RET: usize = 0x4;
const DONE_COMPLETION: usize = 0x8;
const DONE_SWAIT: usize = 0x10;
const DONE_SIZE_DWORDS: usize = 10;
const WORK_SIZE_DWORDS: usize = 12;

const MULTI_STOP_NONE: i32 = 0;
const MULTI_STOP_PREPARE: i32 = 1;
const MULTI_STOP_DISABLE_IRQ: i32 = 2;
const MULTI_STOP_RUN: i32 = 3;
const MULTI_STOP_EXIT: i32 = 4;

/// multi_stop_data, exact upstream size/layout.
#[repr(C)]
struct MultiStopData {
    func: CpuStopFn,
    data: *mut c_void,
    num_threads: u32,
    _pad: u32,
    active_cpus: *const u8,
    state: i32,
    thread_ack: i32,
}

const _: () = assert!(core::mem::size_of::<MultiStopData>() == 0x28);

/// per_cpu_ptr() composition through __per_cpu_offset.
#[inline(always)]
unsafe fn per_cpu_ptr(base: *mut u8, cpu: u32) -> *mut u8 {
    unsafe {
        let table = &raw const __per_cpu_offset as *const u64;
        let off = core::ptr::read_volatile(table.add(cpu as usize));
        base.add(off as usize)
    }
}

/// Address of this CPU-numbered cpu_stopper.
#[inline(always)]
unsafe fn cpu_stopper_ptr(cpu: u32) -> *mut u8 {
    unsafe { per_cpu_ptr(&raw const cpu_stopper as *mut u8, cpu) }
}

/// raw_smp_processor_id(): the x86 cpu_number per-cpu read.
#[inline(always)]
unsafe fn raw_smp_processor_id() -> u32 {
    let cpu: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) cpu,
            options(nostack, att_syntax),
        );
    }
    cpu
}

/// preempt_count_inc() — a plain count increment, not preempt_disable().
#[inline(always)]
unsafe fn preempt_count_inc() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// preempt_count_dec() — a plain count decrement with no schedule check.
#[inline(always)]
unsafe fn preempt_count_dec() {
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// preempt_disable(), exact PREEMPTION composition.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        preempt_count_inc();
        compiler_fence(Ordering::SeqCst);
    }
}

/// preempt_count_dec_and_test(), exact x86 flag capture.
#[inline(always)]
unsafe fn preempt_count_dec_and_test() -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

/// preempt_enable(), exact CONFIG_PREEMPTION conditional thunk call.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        compiler_fence(Ordering::SeqCst);
        if preempt_count_dec_and_test() {
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
}

/// local_irq_save() — pushf; pop flags; cli.
#[inline(always)]
unsafe fn local_irq_save() -> u64 {
    let flags: u64;
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(att_syntax),
        );
    }
    flags
}

/// local_irq_restore() — sti only when IF (bit 9) was set.
#[inline(always)]
unsafe fn local_irq_restore(flags: u64) {
    unsafe {
        core::arch::asm!(
            "bt $9, {fl:r}",
            "jae 1f",
            "sti",
            "1:",
            fl = in(reg) flags,
            options(att_syntax, nostack),
        );
    }
}

/// local_irq_disable() — cli.
#[inline(always)]
unsafe fn local_irq_disable() {
    unsafe { core::arch::asm!("cli", options(att_syntax, nostack)) };
}

/// cpu_relax() — pause.
#[inline(always)]
unsafe fn cpu_relax() {
    unsafe { core::arch::asm!("rep; nop", options(att_syntax, nostack)) };
}

/// x86 BUG_ON trap composition.
#[inline(always)]
unsafe fn bug_on(cond: bool) {
    if cond {
        unsafe { core::arch::asm!("ud2", options(noreturn)) };
    }
}

/// atomic_dec_and_test() on a 32-bit atomic_t.
#[inline(always)]
unsafe fn atomic_dec_and_test(ptr: *mut i32) -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "lock decl ({ptr})",
            "setz {zf}",
            ptr = in(reg) ptr,
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

/// Zero a cpu_stop_done using the same rep-stos composition.
#[inline(always)]
unsafe fn zero_done(done: *mut u8) {
    unsafe {
        core::arch::asm!(
            "rep stosl",
            inout("rdi") done => _,
            inout("rcx") DONE_SIZE_DWORDS as u64 => _,
            inout("rax") 0u64 => _,
            options(nostack, att_syntax),
        );
    }
}

/// Zero a cpu_stop_work using the same rep-stos composition.
#[inline(always)]
unsafe fn zero_work(work: *mut u8) {
    unsafe {
        core::arch::asm!(
            "rep stosl",
            inout("rdi") work => _,
            inout("rcx") WORK_SIZE_DWORDS as u64 => _,
            inout("rax") 0u64 => _,
            options(nostack, att_syntax),
        );
    }
}

/// x86 `__arch_hweight64`, including the exact POPCNT alternative sections.
#[inline(always)]
unsafe fn arch_hweight64(w: u64) -> u64 {
    let res: u64;
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "call __sw_hweight64\n",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 151\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "popcntq %rdi, %rax\n",
            "775:\n\t",
            ".popsection",
            out("rax") res,
            in("rdi") w,
            options(nostack, att_syntax),
        );
    }
    res
}

/// Low cpumask bits in this NR_CPUS=2 build.
#[inline(always)]
unsafe fn cpumask_bits(mask: *const u8) -> u64 {
    unsafe { core::ptr::read_volatile(mask as *const u64) & 3 }
}

/// cpumask_weight() composition.
#[inline(always)]
unsafe fn cpumask_weight(mask: *const u8) -> u32 {
    unsafe { arch_hweight64(cpumask_bits(mask)) as u32 }
}

/// cpumask_first() in the small-NR_CPUS composition.
#[inline(always)]
unsafe fn cpumask_first(mask: *const u8) -> u32 {
    unsafe {
        let bits = cpumask_bits(mask);
        if bits == 0 {
            NR_CPUS
        } else {
            bits.trailing_zeros()
        }
    }
}

/// cpumask_test_cpu() using the exact bt composition.
#[inline(always)]
unsafe fn cpumask_test_cpu(cpu: u32, mask: *const u8) -> bool {
    let set: u8;
    unsafe {
        core::arch::asm!(
            "btq {cpu}, ({mask})",
            "setc {out}",
            cpu = in(reg) cpu as u64,
            mask = in(reg) mask,
            out = out(reg_byte) set,
            options(att_syntax),
        );
    }
    set != 0
}

/// cpu_active() test on __cpu_active_mask.
#[inline(always)]
unsafe fn cpu_active(cpu: u32) -> bool {
    unsafe { cpumask_test_cpu(cpu, &raw const __cpu_active_mask as *const u8) }
}

/// cpumask_of() through the cpu_bit_bitmap compressed table.
#[inline(always)]
unsafe fn cpumask_of(cpu: u32) -> *const u8 {
    unsafe {
        let cpu = cpu as u64;
        let row = 1u64.wrapping_add(cpu & 63).wrapping_sub(cpu >> 6);
        (&raw const cpu_bit_bitmap as *const u8).add((row as usize).wrapping_mul(8))
    }
}

/// cpu_smt_mask() — topology_sibling_cpumask(cpu), a per-cpu cpumask_var_t.
#[inline(always)]
unsafe fn cpu_smt_mask(cpu: u32) -> *const u8 {
    unsafe { per_cpu_ptr(&raw const cpu_sibling_map as *mut u8, cpu) as *const u8 }
}

/// init completion inside cpu_stop_init_done.
#[inline(always)]
unsafe fn init_completion(done: *mut u8) {
    unsafe {
        core::ptr::write(done.add(DONE_COMPLETION) as *mut u32, 0);
        __init_swait_queue_head(
            done.add(DONE_SWAIT) as *mut c_void,
            &raw const stop_wait_name as *const u8,
            &raw const stop_lock_class_key as *const c_void,
        );
    }
}

/// cpu_stop_init_done — zero, count, and initialize the completion.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cpu_stop_init_done(done: *mut u8, nr_todo: u32) {
    unsafe {
        zero_done(done);
        core::ptr::write(done.add(DONE_NR_TODO) as *mut u32, nr_todo);
        init_completion(done);
    }
}

/// signal completion unless done is NULL.
#[inline(always)]
unsafe fn cpu_stop_signal_done(done: *mut u8) {
    unsafe {
        if atomic_dec_and_test(done.add(DONE_NR_TODO) as *mut i32) {
            complete(done.add(DONE_COMPLETION) as *mut c_void);
        }
    }
}

/// list_add_tail() with the CONFIG_DEBUG_LIST validation call.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn list_add_tail(new: *mut u8, head: *mut u8) {
    unsafe {
        let prev = core::ptr::read(head.add(8) as *const *mut u8);
        if !__list_add_valid_or_report(new as *mut c_void, prev as *mut c_void, head as *mut c_void) {
            return;
        }
        core::ptr::write(new as *mut *mut u8, head);
        core::ptr::write(new.add(8) as *mut *mut u8, prev);
        core::ptr::write(head.add(8) as *mut *mut u8, new);
        core::ptr::write(prev as *mut *mut u8, new);
    }
}

/// list_del_init() with the CONFIG_DEBUG_LIST validation call.
#[inline(always)]
unsafe fn list_del_init(entry: *mut u8) {
    unsafe {
        if __list_del_entry_valid_or_report(entry as *mut c_void) {
            let next = core::ptr::read(entry as *const *mut u8);
            let prev = core::ptr::read(entry.add(8) as *const *mut u8);
            core::ptr::write(prev.add(8) as *mut *mut u8, next);
            core::ptr::write(next as *mut *mut u8, prev);
        }
        core::ptr::write(entry as *mut *mut u8, entry);
        core::ptr::write(entry.add(8) as *mut *mut u8, entry);
    }
}

/// list_empty() for a list head.
#[inline(always)]
unsafe fn list_empty(head: *const u8) -> bool {
    unsafe { core::ptr::read_volatile(head as *const *mut u8) as *const u8 == head }
}

/// cpu_stop_should_run callback for smpboot.
///
/// # Safety
///
/// smpboot callback contract.
unsafe extern "C" fn cpu_stop_should_run_impl(cpu: u32) -> i32 {
    unsafe {
        let stopper = cpu_stopper_ptr(cpu);
        let lock = stopper.add(STOPPER_LOCK) as *mut c_void;
        let flags = _raw_spin_lock_irqsave(lock);
        let run = !list_empty(stopper.add(STOPPER_WORKS)) as i32;
        _raw_spin_unlock_irqrestore(lock, flags);
        run
    }
}

/// cpu_stop_park callback; WARN_ON has no side effects in this config.
///
/// # Safety
///
/// smpboot callback contract.
unsafe extern "C" fn cpu_stop_park_impl(cpu: u32) {
    unsafe {
        let stopper = cpu_stopper_ptr(cpu);
        core::ptr::read_volatile(stopper.add(STOPPER_WORKS) as *const *mut u8);
    }
}

/// cpu_stop_queue_work — queue work or complete it immediately when offline.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn cpu_stop_queue_work(cpu: u32, work: *mut u8) -> bool {
    unsafe {
        let stopper = cpu_stopper_ptr(cpu);
        let lock = stopper.add(STOPPER_LOCK) as *mut c_void;
        preempt_disable();
        let flags = _raw_spin_lock_irqsave(lock);
        let enabled = core::ptr::read_volatile(stopper.add(STOPPER_ENABLED)) != 0;
        if enabled {
            list_add_tail(work, stopper.add(STOPPER_WORKS));
        } else {
            let done = core::ptr::read(work.add(WORK_DONE) as *const *mut u8);
            if !done.is_null() {
                cpu_stop_signal_done(done);
            }
        }
        _raw_spin_unlock_irqrestore(lock, flags);
        if enabled {
            wake_up_process(core::ptr::read(stopper.add(STOPPER_THREAD) as *const *mut c_void));
        }
        preempt_enable();
        enabled
    }
}

/// cpu_stop_create callback for smpboot.
///
/// # Safety
///
/// smpboot callback contract.
unsafe extern "C" fn cpu_stop_create_impl(cpu: u32) {
    unsafe {
        let stopper = cpu_stopper_ptr(cpu);
        sched_set_stop_task(
            cpu as i32,
            core::ptr::read(stopper.add(STOPPER_THREAD) as *const *mut c_void),
        );
    }
}

/// queue_stop_cpus_work — queue the per-cpu static work objects under one
/// preemption-disabled region.
#[inline(always)]
unsafe fn queue_stop_cpus_work(
    cpumask: *const u8,
    func: CpuStopFn,
    arg: *mut c_void,
    done: *mut u8,
) -> bool {
    unsafe {
        let mut queued = false;
        preempt_disable();
        core::ptr::write_volatile(&raw const stop_cpus_in_progress as *mut u8, 1);
        compiler_fence(Ordering::SeqCst);

        let mut cpu = 0u32;
        while cpu < NR_CPUS {
            if cpumask_test_cpu(cpu, cpumask) {
                let work = cpu_stopper_ptr(cpu).add(STOPPER_STOP_WORK);
                core::ptr::write(work.add(WORK_FN) as *mut u64, func as *const () as usize as u64);
                core::ptr::write(work.add(WORK_ARG) as *mut u64, arg as u64);
                core::ptr::write(work.add(WORK_DONE) as *mut u64, done as u64);
                // _RET_IP_ is diagnostic-only; the translation records a null
                // caller token rather than depending on rustc frame layout.
                core::ptr::write(work.add(WORK_CALLER) as *mut u64, 0);
                if cpu_stop_queue_work(cpu, work) {
                    queued = true;
                }
            }
            cpu = cpu.wrapping_add(1);
        }

        compiler_fence(Ordering::SeqCst);
        core::ptr::write_volatile(&raw const stop_cpus_in_progress as *mut u8, 0);
        preempt_enable();
        queued
    }
}

/// __stop_cpus — initialize, queue, wait, and collect the result.
#[inline(always)]
unsafe fn __stop_cpus(cpumask: *const u8, func: CpuStopFn, arg: *mut c_void) -> i32 {
    unsafe {
        let mut done: [u8; 0x28] = [0; 0x28];
        let donep = done.as_mut_ptr();
        cpu_stop_init_done(donep, cpumask_weight(cpumask));
        if !queue_stop_cpus_work(cpumask, func, arg, donep) {
            return -ENOENT;
        }
        wait_for_completion(donep.add(DONE_COMPLETION) as *mut c_void);
        core::ptr::read(donep.add(DONE_RET) as *const i32)
    }
}

/// stop_cpus serialization wrapper.
#[inline(never)]
unsafe fn stop_cpus(cpumask: *const u8, func: CpuStopFn, arg: *mut c_void) -> i32 {
    unsafe {
        mutex_lock(&raw const stop_cpus_mutex as *mut c_void);
        let ret = __stop_cpus(cpumask, func, arg);
        mutex_unlock(&raw const stop_cpus_mutex as *mut c_void);
        ret
    }
}

/// set_state — reset the acknowledgement counter, barrier, publish state.
#[inline(always)]
unsafe fn set_state(msdata: *mut MultiStopData, newstate: i32) {
    unsafe {
        (*msdata).thread_ack = (*msdata).num_threads as i32;
        compiler_fence(Ordering::SeqCst);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*msdata).state), newstate);
    }
}

/// Last one to acknowledge a state moves to the next state.
#[inline(always)]
unsafe fn ack_state(msdata: *mut MultiStopData) {
    unsafe {
        if atomic_dec_and_test(core::ptr::addr_of_mut!((*msdata).thread_ack)) {
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*msdata).state)).wrapping_add(1);
            set_state(msdata, next);
        }
    }
}

/// The cpu_stop function which stops the CPU.
///
/// # Safety
///
/// cpu_stop_work callback contract.
unsafe extern "C" fn multi_cpu_stop_impl(data: *mut c_void) -> i32 {
    unsafe {
        let msdata = data as *mut MultiStopData;
        let mut curstate = MULTI_STOP_NONE;
        let mut err = 0i32;
        let cpu = raw_smp_processor_id();
        let flags = local_irq_save();

        let active = (*msdata).active_cpus;
        let (cpumask, is_active) = if active.is_null() {
            let mask = &raw const __cpu_online_mask as *const u8;
            (mask, cpu == cpumask_first(mask))
        } else {
            (active, cpumask_test_cpu(cpu, active))
        };

        loop {
            stop_machine_yield(cpumask);
            let newstate = core::ptr::read_volatile(core::ptr::addr_of!((*msdata).state));
            if newstate != curstate {
                curstate = newstate;
                if curstate == MULTI_STOP_DISABLE_IRQ {
                    local_irq_disable();
                    // hard_irq_disable() compiles away here.
                } else if curstate == MULTI_STOP_RUN && is_active {
                    err = ((*msdata).func)((*msdata).data);
                }
                ack_state(msdata);
            } else if curstate > MULTI_STOP_PREPARE {
                // touch_nmi_watchdog() compiles away in this configuration.
                rcu_momentary_eqs();
            }
            if curstate == MULTI_STOP_EXIT {
                break;
            }
        }

        local_irq_restore(flags);
        err
    }
}

/// cpu_stop_queue_two_works, inlined by the C object into stop_two_cpus.
#[inline(always)]
unsafe fn cpu_stop_queue_two_works(
    cpu1: u32,
    work1: *mut u8,
    cpu2: u32,
    work2: *mut u8,
) -> i32 {
    unsafe {
        let stopper1 = cpu_stopper_ptr(cpu1);
        let stopper2 = cpu_stopper_ptr(cpu2);

        loop {
            preempt_disable();
            let lock1 = stopper1.add(STOPPER_LOCK) as *mut c_void;
            let lock2 = stopper2.add(STOPPER_LOCK) as *mut c_void;
            _raw_spin_lock_irq(lock1);
            _raw_spin_lock(lock2);

            let err;
            if core::ptr::read_volatile(stopper1.add(STOPPER_ENABLED)) == 0
                || core::ptr::read_volatile(stopper2.add(STOPPER_ENABLED)) == 0
            {
                err = -ENOENT;
            } else if core::ptr::read_volatile(&raw const stop_cpus_in_progress) != 0 {
                err = -EDEADLK;
            } else {
                list_add_tail(work1, stopper1.add(STOPPER_WORKS));
                list_add_tail(work2, stopper2.add(STOPPER_WORKS));
                err = 0;
            }

            _raw_spin_unlock(lock2);
            _raw_spin_unlock_irq(lock1);

            if err == -EDEADLK {
                preempt_enable();
                while core::ptr::read_volatile(&raw const stop_cpus_in_progress) != 0 {
                    cpu_relax();
                }
                continue;
            }

            if err == 0 {
                wake_up_process(core::ptr::read(stopper1.add(STOPPER_THREAD) as *const *mut c_void));
                wake_up_process(core::ptr::read(stopper2.add(STOPPER_THREAD) as *const *mut c_void));
            }
            preempt_enable();
            return err;
        }
    }
}

/// smpboot per-cpu thread body.
///
/// # Safety
///
/// smpboot callback contract.
unsafe extern "C" fn cpu_stopper_thread_impl(cpu: u32) {
    unsafe {
        let stopper = cpu_stopper_ptr(cpu);
        let lock = stopper.add(STOPPER_LOCK) as *mut c_void;

        loop {
            _raw_spin_lock_irq(lock);
            let mut work = core::ptr::null_mut::<u8>();
            if !list_empty(stopper.add(STOPPER_WORKS)) {
                work = core::ptr::read(stopper.add(STOPPER_WORKS) as *const *mut u8);
                list_del_init(work);
            }
            _raw_spin_unlock_irq(lock);

            if work.is_null() {
                return;
            }

            let fn_bits = core::ptr::read(work.add(WORK_FN) as *const u64);
            let func: CpuStopFn = core::mem::transmute(fn_bits);
            let arg = core::ptr::read(work.add(WORK_ARG) as *const *mut c_void);
            let done = core::ptr::read(work.add(WORK_DONE) as *const *mut u8);
            let caller = core::ptr::read(work.add(WORK_CALLER) as *const u64);

            core::ptr::write(stopper.add(STOPPER_CALLER) as *mut u64, caller);
            core::ptr::write(stopper.add(STOPPER_FN) as *mut u64, fn_bits);
            preempt_count_inc();
            let ret = func(arg);
            if !done.is_null() {
                if ret != 0 {
                    core::ptr::write(done.add(DONE_RET) as *mut i32, ret);
                }
                cpu_stop_signal_done(done);
            }
            preempt_count_dec();
            core::ptr::write(stopper.add(STOPPER_FN) as *mut u64, 0);
            core::ptr::write(stopper.add(STOPPER_CALLER) as *mut u64, 0);
        }
    }
}

/// Print diagnostic information for a stopper task.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn print_stop_info(log_lvl: *const u8, task: *mut u8) {
    unsafe {
        let cpu = core::ptr::read_volatile(task.add(0x14) as *const u32);
        let stopper = cpu_stopper_ptr(cpu);
        if task != core::ptr::read(stopper.add(STOPPER_THREAD) as *const *mut u8) {
            return;
        }
        let caller = core::ptr::read(stopper.add(STOPPER_CALLER) as *const u64);
        let func = core::ptr::read(stopper.add(STOPPER_FN) as *const u64);
        _printk(
            &raw const stop_info_fmt as *const u8,
            log_lvl,
            func,
            caller,
        );
    }
}

/// stop_one_cpu — execute fn(arg) on one CPU and wait for completion.
///
/// # Safety
///
/// Upstream kernel public interface contract.
#[no_mangle]
pub unsafe extern "C" fn stop_one_cpu(cpu: u32, func: CpuStopFn, arg: *mut c_void) -> i32 {
    unsafe {
        let mut done: [u8; 0x28] = [0; 0x28];
        let mut work: [u64; 6] = [0; 6];
        let workp = work.as_mut_ptr() as *mut u8;
        core::ptr::write(workp.add(WORK_FN) as *mut u64, func as *const () as usize as u64);
        core::ptr::write(workp.add(WORK_ARG) as *mut u64, arg as u64);
        core::ptr::write(workp.add(WORK_DONE) as *mut u64, done.as_mut_ptr() as u64);

        cpu_stop_init_done(done.as_mut_ptr(), 1);
        if !cpu_stop_queue_work(cpu, workp) {
            return -ENOENT;
        }
        // cond_resched() is zero code in this configuration.
        wait_for_completion(done.as_mut_ptr().add(DONE_COMPLETION) as *mut c_void);
        core::ptr::read(done.as_mut_ptr().add(DONE_RET) as *const i32)
    }
}

/// stop_two_cpus — stop two CPUs and run fn on the lower-numbered one.
///
/// # Safety
///
/// Upstream kernel public interface contract.
#[no_mangle]
pub unsafe extern "C" fn stop_two_cpus(
    mut cpu1: u32,
    mut cpu2: u32,
    func: CpuStopFn,
    arg: *mut c_void,
) -> i32 {
    unsafe {
        let mut msdata = MultiStopData {
            func,
            data: arg,
            num_threads: 2,
            _pad: 0,
            active_cpus: cpumask_of(cpu1),
            state: MULTI_STOP_NONE,
            thread_ack: 0,
        };
        let mut done: [u8; 0x28] = [0; 0x28];
        let mut work1: [u64; 6] = [0; 6];
        let mut work2: [u64; 6] = [0; 6];
        let msdatap = core::ptr::addr_of_mut!(msdata) as *mut c_void;

        let wp1 = work1.as_mut_ptr() as *mut u8;
        core::ptr::write(wp1.add(WORK_FN) as *mut u64, multi_cpu_stop_impl as *const () as usize as u64);
        core::ptr::write(wp1.add(WORK_ARG) as *mut u64, msdatap as u64);
        core::ptr::write(wp1.add(WORK_DONE) as *mut u64, done.as_mut_ptr() as u64);
        let wp2 = work2.as_mut_ptr() as *mut u8;
        core::ptr::write(wp2.add(WORK_FN) as *mut u64, multi_cpu_stop_impl as *const () as usize as u64);
        core::ptr::write(wp2.add(WORK_ARG) as *mut u64, msdatap as u64);
        core::ptr::write(wp2.add(WORK_DONE) as *mut u64, done.as_mut_ptr() as u64);

        cpu_stop_init_done(done.as_mut_ptr(), 2);
        set_state(core::ptr::addr_of_mut!(msdata), MULTI_STOP_PREPARE);

        if cpu1 > cpu2 {
            core::mem::swap(&mut cpu1, &mut cpu2);
        }
        if cpu_stop_queue_two_works(
            cpu1,
            work1.as_mut_ptr() as *mut u8,
            cpu2,
            work2.as_mut_ptr() as *mut u8,
        ) != 0
        {
            return -ENOENT;
        }
        wait_for_completion(done.as_mut_ptr().add(DONE_COMPLETION) as *mut c_void);
        core::ptr::read(done.as_mut_ptr().add(DONE_RET) as *const i32)
    }
}

/// stop_one_cpu_nowait — queue work without waiting for completion.
///
/// # Safety
///
/// Upstream kernel public interface contract.
#[no_mangle]
pub unsafe extern "C" fn stop_one_cpu_nowait(
    cpu: u32,
    func: CpuStopFn,
    arg: *mut c_void,
    work_buf: *mut u8,
) {
    unsafe {
        zero_work(work_buf);
        core::ptr::write(work_buf.add(WORK_FN) as *mut u64, func as *const () as usize as u64);
        core::ptr::write(work_buf.add(WORK_ARG) as *mut u64, arg as u64);
        core::ptr::write(work_buf.add(WORK_CALLER) as *mut u64, 0);
        cpu_stop_queue_work(cpu, work_buf);
    }
}

/// Park a CPU stopper thread.
///
/// # Safety
///
/// Upstream kernel public interface contract.
#[no_mangle]
pub unsafe extern "C" fn stop_machine_park(cpu: i32) {
    unsafe {
        let stopper = cpu_stopper_ptr(cpu as u32);
        core::ptr::write_volatile(stopper.add(STOPPER_ENABLED), 0);
        kthread_park(core::ptr::read(stopper.add(STOPPER_THREAD) as *const *mut c_void));
    }
}

/// Unpark a CPU stopper thread.
///
/// # Safety
///
/// Upstream kernel public interface contract.
#[no_mangle]
pub unsafe extern "C" fn stop_machine_unpark(cpu: i32) {
    unsafe {
        let stopper = cpu_stopper_ptr(cpu as u32);
        core::ptr::write_volatile(stopper.add(STOPPER_ENABLED), 1);
        kthread_unpark(core::ptr::read(stopper.add(STOPPER_THREAD) as *const *mut c_void));
    }
}

/// cpu_stop_init — initialize every possible CPU stopper and register the
/// per-cpu smpboot threads.
///
/// # Safety
///
/// initcall context only.
#[link_section = ".init.text"]
unsafe extern "C" fn cpu_stop_init_impl() -> i32 {
    unsafe {
        let possible = &raw const __cpu_possible_mask as *const u8;
        let mut cpu = 0u32;
        while cpu < NR_CPUS {
            if cpumask_test_cpu(cpu, possible) {
                let stopper = cpu_stopper_ptr(cpu);
                core::ptr::write(stopper.add(STOPPER_LOCK) as *mut u32, 0);
                let works = stopper.add(STOPPER_WORKS);
                core::ptr::write(works as *mut *mut u8, works);
                core::ptr::write(works.add(8) as *mut *mut u8, works);
            }
            cpu = cpu.wrapping_add(1);
        }

        let rc = smpboot_register_percpu_thread(&raw const cpu_stop_threads as *mut c_void);
        bug_on(rc != 0);
        stop_machine_unpark(raw_smp_processor_id() as i32);
        core::ptr::write_volatile(&raw const stop_machine_initialized as *mut u8, 1);
        0
    }
}

/// stop_machine_cpuslocked — stop all online CPUs and execute fn(data).
///
/// # Safety
///
/// Caller must hold the CPU hotplug read lock.
#[no_mangle]
pub unsafe extern "C" fn stop_machine_cpuslocked(
    func: CpuStopFn,
    data: *mut c_void,
    cpus: *const u8,
) -> i32 {
    unsafe {
        let mut msdata = MultiStopData {
            func,
            data,
            num_threads: core::ptr::read_volatile(&raw const __num_online_cpus) as u32,
            _pad: 0,
            active_cpus: cpus,
            state: MULTI_STOP_NONE,
            thread_ack: 0,
        };

        lockdep_assert_cpus_held();
        if core::ptr::read_volatile(&raw const stop_machine_initialized) == 0 {
            let flags = local_irq_save();
            let ret = func(data);
            local_irq_restore(flags);
            return ret;
        }

        set_state(core::ptr::addr_of_mut!(msdata), MULTI_STOP_PREPARE);
        stop_cpus(
            &raw const __cpu_online_mask as *const u8,
            multi_cpu_stop_impl,
            core::ptr::addr_of_mut!(msdata) as *mut c_void,
        )
    }
}

/// stop_machine — CPUs-hotplug serialization wrapper.
///
/// # Safety
///
/// Upstream kernel public interface contract.
#[no_mangle]
pub unsafe extern "C" fn stop_machine(
    func: CpuStopFn,
    data: *mut c_void,
    cpus: *const u8,
) -> i32 {
    unsafe {
        cpus_read_lock();
        let ret = stop_machine_cpuslocked(func, data, cpus);
        cpus_read_unlock();
        ret
    }
}

/// stop_core_cpuslocked — stop every sibling in the SMT core mask.
///
/// # Safety
///
/// Caller must hold the CPU hotplug read lock.
#[no_mangle]
pub unsafe extern "C" fn stop_core_cpuslocked(cpu: u32, func: CpuStopFn, data: *mut c_void) -> i32 {
    unsafe {
        let smt_mask = cpu_smt_mask(cpu);
        let mut msdata = MultiStopData {
            func,
            data,
            num_threads: cpumask_weight(smt_mask),
            _pad: 0,
            active_cpus: smt_mask,
            state: MULTI_STOP_NONE,
            thread_ack: 0,
        };
        lockdep_assert_cpus_held();
        set_state(core::ptr::addr_of_mut!(msdata), MULTI_STOP_PREPARE);
        stop_cpus(
            smt_mask,
            multi_cpu_stop_impl,
            core::ptr::addr_of_mut!(msdata) as *mut c_void,
        )
    }
}

/// stop_machine_from_inactive_cpu — busy-waiting variant used during hotplug.
///
/// # Safety
///
/// Only valid from the inactive hotplug CPU context described upstream.
#[no_mangle]
pub unsafe extern "C" fn stop_machine_from_inactive_cpu(
    func: CpuStopFn,
    data: *mut c_void,
    cpus: *const u8,
) -> i32 {
    unsafe {
        let mut msdata = MultiStopData {
            func,
            data,
            num_threads: 0,
            _pad: 0,
            active_cpus: cpus,
            state: MULTI_STOP_NONE,
            thread_ack: 0,
        };
        let active_mask = &raw const __cpu_active_mask as *const u8;

        bug_on(cpu_active(raw_smp_processor_id()));
        msdata.num_threads = cpumask_weight(active_mask).wrapping_add(1);

        while mutex_trylock(&raw const stop_cpus_mutex as *mut c_void) == 0 {
            cpu_relax();
        }

        set_state(core::ptr::addr_of_mut!(msdata), MULTI_STOP_PREPARE);
        let mut done: [u8; 0x28] = [0; 0x28];
        cpu_stop_init_done(done.as_mut_ptr(), cpumask_weight(active_mask));
        queue_stop_cpus_work(
            active_mask,
            multi_cpu_stop_impl,
            core::ptr::addr_of_mut!(msdata) as *mut c_void,
            done.as_mut_ptr(),
        );
        let ret = multi_cpu_stop_impl(core::ptr::addr_of_mut!(msdata) as *mut c_void);

        while !completion_done(done.as_mut_ptr().add(DONE_COMPLETION) as *mut c_void) {
            cpu_relax();
        }

        mutex_unlock(&raw const stop_cpus_mutex as *mut c_void);
        if ret != 0 {
            ret
        } else {
            core::ptr::read(done.as_mut_ptr().add(DONE_RET) as *const i32)
        }
    }
}

// The weak fallback body is assembly so interposition remains possible.
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".weak stop_machine_yield",
    ".type stop_machine_yield,@function",
    "stop_machine_yield:",
    "endbr64",
    "pause",
    "ret",
    ".size stop_machine_yield, .-stop_machine_yield",
    ".previous",
    options(att_syntax),
);

// .bss layout, exact: stop_cpus_in_progress @0 (overlapping the zero-sized
// lock class key), padding to the mutex at 0x10, then initialized flag @0x28.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    "stop_cpus_in_progress:",
    "__key.0:",
    "stop_lock_class_key:",
    ".zero 1",
    ".balign 16",
    "stop_cpus_mutex:",
    ".zero 24",
    "stop_machine_initialized:",
    ".zero 1",
    ".previous",
);

// Per-cpu cpu_stopper template: one zeroed 0x60-byte object.
core::arch::global_asm!(
    ".section .data..percpu,\"aw\"",
    ".balign 32",
    "cpu_stopper:",
    ".zero 0x60",
    ".previous",
);

// Exact concatenated .rodata.str1.1 bytes.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "stop_wait_name:",
    ".asciz \"&x->wait\"",
    "stop_info_fmt:",
    ".asciz \"%sStopper: %pS <- %pS\\n\"",
    "stop_thread_comm:",
    ".asciz \"migration/%u\"",
    ".previous",
);

// File-local aliases for the static callback functions.  The implementations
// are private Rust functions (and therefore local/mangled), while these ELF
// aliases carry the exact upstream static names and local binding.  As in the
// pristine object, data/init references consequently resolve section-relative
// rather than to global callback symbols.
core::arch::global_asm!(
    ".type cpu_stop_should_run,@function",
    ".set cpu_stop_should_run, {cpu_stop_should_run_impl}",
    ".type cpu_stopper_thread,@function",
    ".set cpu_stopper_thread, {cpu_stopper_thread_impl}",
    ".type cpu_stop_create,@function",
    ".set cpu_stop_create, {cpu_stop_create_impl}",
    ".type cpu_stop_park,@function",
    ".set cpu_stop_park, {cpu_stop_park_impl}",
    ".type cpu_stop_init,@function",
    ".set cpu_stop_init, {cpu_stop_init_impl}",
    ".type multi_cpu_stop,@function",
    ".set multi_cpu_stop, {multi_cpu_stop_impl}",
    cpu_stop_should_run_impl = sym cpu_stop_should_run_impl,
    cpu_stopper_thread_impl = sym cpu_stopper_thread_impl,
    cpu_stop_create_impl = sym cpu_stop_create_impl,
    cpu_stop_park_impl = sym cpu_stop_park_impl,
    cpu_stop_init_impl = sym cpu_stop_init_impl,
    multi_cpu_stop_impl = sym multi_cpu_stop_impl,
);

// cpu_stop_threads .data object, exact 0x60-byte smp_hotplug_thread layout.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 32",
    "cpu_stop_threads:",
    ".quad cpu_stopper",
    ".zero 16",
    ".quad cpu_stop_should_run",
    ".quad cpu_stopper_thread",
    ".quad cpu_stop_create",
    ".zero 8",
    ".zero 8",
    ".quad cpu_stop_park",
    ".zero 8",
    ".byte 1",
    ".zero 7",
    ".quad stop_thread_comm",
    ".previous",
);

// early_initcall(cpu_stop_init): PREL32 record in .initcallearly.init.
core::arch::global_asm!(
    ".section \".initcallearly.init\",\"a\"",
    "__initcall__kmod_stop_machine__356_583_cpu_stop_initearly:",
    ".long cpu_stop_init - .",
    ".previous",
);

// GPL exports in pristine order.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_stop_machine:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad stop_machine",
    "__export_symbol_stop_core_cpuslocked:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad stop_core_cpuslocked",
    ".previous",
);

// Addressable entries in exact pristine reverse order and ordinal naming.
core::arch::global_asm!(
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_stop_core_cpuslocked_359:",
    ".quad stop_core_cpuslocked",
    "__UNIQUE_ID_addressable_stop_machine_358:",
    ".quad stop_machine",
    "__UNIQUE_ID_addressable_cpu_stop_init_357:",
    ".quad cpu_stop_init",
    ".previous",
);
