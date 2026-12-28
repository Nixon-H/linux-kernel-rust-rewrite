// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/unwind/deferred.c`.
//!
//! Configuration/layout facts verified against the pristine object:
//! - CONFIG_ARCH_HAVE_NMI_SAFE_CMPXCHG=y, so CAN_USE_IN_NMI=1 and
//!   try_assign_cnt() is a real try_cmpxchg on unwind_task_info.id.cnt.
//! - task_struct offsets in this exact build: mm @0x3c8, stack @0x20,
//!   unwind_info @0x808 (unwind_mask @0x808, cache @0x810,
//!   callback_head work @0x818/func @0x820, id.cpu @0x828, id.cnt @0x82c),
//!   tasks @0x378, thread_node @0x4f0, signal @0x5d0; signal->thread_head
//!   is at signal+0x10.
//! - UNWIND_MAX_ENTRIES=0x1fe and the zeroed 4K cache allocation uses the
//!   compile-time kmalloc cache at index 12 with GFP_KERNEL|__GFP_ZERO=0xdc0.
//! - The DEFINE_STATIC_SRCU data image, including its irq-work initializer
//!   reference to delayed_work_timer_fn, is emitted byte-exactly in the
//!   assembly data blob below.  unwind_ctx_ctr is per-cpu offset zero and the
//!   SRCU per-cpu data begins at offset 0x40.
//! - CONFIG_BUG is unset, so WARN_ON_ONCE has no side effects; value-using
//!   instances retain only their condition exactly as in the C object.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

unsafe extern "C" {
    fn __kmalloc_cache_noprof(cache: *mut c_void, flags: u32, size: u64) -> *mut c_void;
    fn unwind_user(trace: *mut u8, max_entries: u32) -> i32;
    fn __srcu_read_lock(srcu: *mut c_void) -> i32;
    fn __srcu_read_unlock(srcu: *mut c_void, idx: i32);
    fn synchronize_srcu(srcu: *mut c_void);
    fn task_work_add(task: *mut c_void, work: *mut c_void, notify: i32) -> i32;
    fn task_work_cancel(task: *mut c_void, work: *mut c_void) -> bool;
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn preempt_schedule_thunk();
    fn kfree(ptr: *mut c_void);

    static kmalloc_caches: u8;
    static init_task: u8;

    // File-local labels emitted by the assembly blobs below.
    static unwind_srcu: u8;
    static unwind_mask: u64;
    static callbacks: u8;
    static callback_mutex: u8;
}

const EINVAL: i32 = 22;
const ENOMEM: i32 = 12;
const EBUSY: i32 = 16;
const UNWIND_PENDING: u64 = 1;
const UNWIND_USED: u64 = 2;
const UNWIND_MAX_ENTRIES: u32 = 0x1fe;
const GFP_KERNEL_ZERO: u32 = 0xdc0;
const TWA_RESUME: i32 = 1;
const TWA_NMI_CURRENT: i32 = 4;
const PF_KTHREAD_EXITING: u32 = 0x200004;
const LIST_POISON2: u64 = 0xdead000000000122;

const TASK_STACK: usize = 0x20;
const TASK_FLAGS: usize = 0x2c;
const TASK_MM: usize = 0x3c8;
const TASK_UNWIND_INFO: usize = 0x808;
const INFO_MASK: usize = 0x0;
const INFO_CACHE: usize = 0x8;
const INFO_WORK: usize = 0x10;
const INFO_WORK_FUNC: usize = 0x18;
const INFO_ID: usize = 0x20;
const INFO_ID_CPU: usize = 0x20;
const INFO_ID_CNT: usize = 0x24;

const TASK_TASKS: usize = 0x378;
const TASK_THREAD_NODE: usize = 0x4f0;
const TASK_SIGNAL: usize = 0x5d0;
const SIGNAL_THREAD_HEAD: usize = 0x10;

const WORK_FUNC: usize = 0x10;
const WORK_BIT: usize = 0x18;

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

/// raw_smp_processor_id(): x86 cpu_number per-cpu read.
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

/// in_nmi(): low preempt-count word NMI nibble test.
#[inline(always)]
unsafe fn in_nmi() -> bool {
    let count: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:__preempt_count(%rip), {out:e}",
            out = out(reg) count,
            options(nostack, att_syntax),
        );
    }
    count & 0xf0000000 != 0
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

/// rcu_read_lock in this PREEMPTION configuration.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// rcu_read_unlock in this PREEMPTION configuration.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
        if zf != 0 {
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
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

/// arch cmpxchg on a 32-bit word; returns the initial memory contents.
#[inline(always)]
unsafe fn cmpxchg32(ptr: *mut u32, old: u32, new: u32) -> u32 {
    let ret: u32;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            inout("eax") old => ret,
            ptr = in(reg) ptr,
            new = in(reg) new,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// atomic_long_fetch_andnot(bit, word), returning the previous word.
#[inline(always)]
unsafe fn atomic_long_fetch_andnot(bit: u64, word: *mut u64) -> u64 {
    unsafe {
        let mut old = core::ptr::read_volatile(word);
        loop {
            let new = old & !bit;
            let seen = cmpxchg64(word, old, new);
            if seen == old {
                return old;
            }
            old = seen;
        }
    }
}

/// atomic_long_fetch_or(bits, word), returning the previous word.
#[inline(always)]
unsafe fn atomic_long_fetch_or(bits: u64, word: *mut u64) -> u64 {
    unsafe {
        let mut old = core::ptr::read_volatile(word);
        loop {
            let new = old | bits;
            let seen = cmpxchg64(word, old, new);
            if seen == old {
                return old;
            }
            old = seen;
        }
    }
}

/// atomic_long_or with no returned old value: lock orq.
#[inline(always)]
unsafe fn atomic_long_or(bits: u64, word: *mut u64) {
    unsafe {
        core::arch::asm!(
            "lock orq {bits}, ({ptr})",
            bits = in(reg) bits,
            ptr = in(reg) word,
            options(nostack, att_syntax),
        );
    }
}

/// atomic_long_andnot with no returned old value: lock andq.
#[inline(always)]
unsafe fn atomic_long_andnot(bits: u64, word: *mut u64) {
    unsafe {
        let mask = !bits;
        core::arch::asm!(
            "lock andq {mask}, ({ptr})",
            mask = in(reg) mask,
            ptr = in(reg) word,
            options(nostack, att_syntax),
        );
    }
}

/// BIT() with x86-like modulo-64 shift behavior and no overflow panic.
#[inline(always)]
fn bit_mask(bit: i32) -> u64 {
    1u64.wrapping_shl(bit as u32)
}

/// __set_bit — plain bts.
#[inline(always)]
unsafe fn clear_bit_plain(bit: i32, word: *mut u64) {
    unsafe {
        core::arch::asm!(
            "btrq {bit}, ({ptr})",
            bit = in(reg) bit as u64,
            ptr = in(reg) word,
            options(nostack, att_syntax),
        );
    }
}

/// __clear_bit — plain btr.
#[inline(always)]
unsafe fn set_bit_plain(bit: i32, word: *mut u64) {
    unsafe {
        core::arch::asm!(
            "btsq {bit}, ({ptr})",
            bit = in(reg) bit as u64,
            ptr = in(reg) word,
            options(nostack, att_syntax),
        );
    }
}

/// clear_bit — locked btr.
#[inline(always)]
unsafe fn clear_bit_atomic(bit: i32, word: *mut u64) {
    unsafe {
        core::arch::asm!(
            "lock btrq {bit}, ({ptr})",
            bit = in(reg) bit as u64,
            ptr = in(reg) word,
            options(nostack, att_syntax),
        );
    }
}

/// this-cpu read of unwind_ctx_ctr at per-cpu offset zero.
#[inline(always)]
unsafe fn this_cpu_unwind_ctx_ctr_read() -> u32 {
    let value: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:unwind_ctx_ctr(%rip), {out:e}",
            out = out(reg) value,
            options(nostack, att_syntax),
        );
    }
    value
}

/// this-cpu write of unwind_ctx_ctr at per-cpu offset zero.
#[inline(always)]
unsafe fn this_cpu_unwind_ctx_ctr_write(value: u32) {
    unsafe {
        core::arch::asm!(
            "movl {value:e}, %gs:unwind_ctx_ctr(%rip)",
            value = in(reg) value,
            options(nostack, att_syntax),
        );
    }
}

/// try_assign_cnt — the NMI-safe cmpxchg composition.
#[inline(always)]
unsafe fn try_assign_cnt(info: *mut u8, cnt: u32) -> bool {
    unsafe {
        let ptr = info.add(INFO_ID_CNT) as *mut u32;
        cmpxchg32(ptr, 0, cnt) == 0
    }
}

/// get_cookie — allocate or reuse the per-entry-context cookie.
#[inline(always)]
unsafe fn get_cookie(info: *mut u8) -> u64 {
    unsafe {
        if core::ptr::read_volatile(info.add(INFO_ID_CPU) as *const u32) != 0 {
            return core::ptr::read_volatile(info.add(INFO_ID) as *const u64);
        }

        // LSB is always set to ensure zero is an invalid value.
        let cnt = this_cpu_unwind_ctx_ctr_read().wrapping_add(2) | 1;
        if try_assign_cnt(info, cnt) {
            this_cpu_unwind_ctx_ctr_write(cnt);
        }
        core::ptr::write_volatile(
            info.add(INFO_ID_CPU) as *mut u32,
            raw_smp_processor_id().wrapping_add(1),
        );
        core::ptr::read_volatile(info.add(INFO_ID) as *const u64)
    }
}

/// list_del_rcu() with CONFIG_DEBUG_LIST validation and LIST_POISON2 prev.
#[inline(always)]
unsafe fn list_del_rcu(entry: *mut u8) {
    unsafe {
        if __list_del_entry_valid_or_report(entry as *mut c_void) {
            let next = core::ptr::read(entry as *const *mut u8);
            let prev = core::ptr::read(entry.add(8) as *const *mut u8);
            core::ptr::write(prev.add(8) as *mut *mut u8, next);
            core::ptr::write(next as *mut *mut u8, prev);
        }
        core::ptr::write(entry.add(8) as *mut u64, LIST_POISON2);
    }
}

/// list_add_rcu() with CONFIG_DEBUG_LIST validation.
#[inline(always)]
unsafe fn list_add_rcu(new: *mut u8, head: *mut u8) {
    unsafe {
        let next = core::ptr::read(head as *const *mut u8);
        if !__list_add_valid_or_report(new as *mut c_void, head as *mut c_void, next as *mut c_void) {
            return;
        }
        core::ptr::write(new as *mut *mut u8, next);
        core::ptr::write(new.add(8) as *mut *mut u8, head);
        core::ptr::write_volatile(head as *mut *mut u8, new);
        core::ptr::write(next.add(8) as *mut *mut u8, new);
    }
}

/// Produce a user stacktrace in faultable context.
///
/// # Safety
///
/// Must be called in a known faultable context as documented upstream.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn unwind_user_faultable(trace: *mut u8) -> i32 {
    unsafe {
        let current = get_current();
        let info = current.add(TASK_UNWIND_INFO);
        if core::ptr::read_volatile(current.add(TASK_MM) as *const *mut u8).is_null() {
            return -EINVAL;
        }

        let mut cache = core::ptr::read(info.add(INFO_CACHE) as *const *mut u8);
        if cache.is_null() {
            let cachep = core::ptr::read_volatile(
                (&raw const kmalloc_caches as *const u64).add(12)
            ) as *mut c_void;
            cache = __kmalloc_cache_noprof(cachep, GFP_KERNEL_ZERO, 0x1000) as *mut u8;
            core::ptr::write(info.add(INFO_CACHE) as *mut *mut u8, cache);
            if cache.is_null() {
                return -ENOMEM;
            }
        }

        // struct unwind_cache: unwind_completed @0, nr_entries @8, entries @0x10.
        core::ptr::write(trace.add(8) as *mut *mut u8, cache.add(0x10));
        let nr = core::ptr::read(cache.add(8) as *const u32);
        core::ptr::write(trace as *mut u32, nr);
        if nr != 0 {
            return 0;
        }

        unwind_user(trace, UNWIND_MAX_ENTRIES);
        let nr = core::ptr::read(trace as *const u32);
        core::ptr::write(cache.add(8) as *mut u32, nr);
        atomic_long_or(UNWIND_USED, info.add(INFO_MASK) as *mut u64);
        0
    }
}

/// process_unwind_deferred — execute all pending registered callbacks.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn process_unwind_deferred(task: *mut u8) {
    unsafe {
        let info = task.add(TASK_UNWIND_INFO);
        let maskp = info.add(INFO_MASK) as *mut u64;
        if core::ptr::read_volatile(maskp) & UNWIND_PENDING == 0 {
            return;
        }

        let mut bits = atomic_long_fetch_andnot(UNWIND_PENDING, maskp);
        let mut trace: [u8; 0x10] = [0; 0x10];
        let tracep = trace.as_mut_ptr();
        unwind_user_faultable(tracep);

        let cache = core::ptr::read(info.add(INFO_CACHE) as *const *mut u8);
        if !cache.is_null() {
            bits &= !core::ptr::read_volatile(cache as *const u64);
        }
        let cookie = core::ptr::read_volatile(info.add(INFO_ID) as *const u64);

        let srcu = &raw const unwind_srcu as *mut c_void;
        let idx = __srcu_read_lock(srcu);
        let head = &raw const callbacks as *mut u8;
        let mut work = core::ptr::read_volatile(head as *const *mut u8);
        while work != head {
            let bit = core::ptr::read(work.add(WORK_BIT) as *const i32);
            if bits & bit_mask(bit) != 0 {
                let func_bits = core::ptr::read(work.add(WORK_FUNC) as *const u64);
                let func: unsafe extern "C" fn(*mut u8, *mut u8, u64) =
                    core::mem::transmute(func_bits);
                func(work, tracep, cookie);
                let cache = core::ptr::read(info.add(INFO_CACHE) as *const *mut u8);
                if !cache.is_null() {
                    let completed = core::ptr::read_volatile(cache as *const u64) | bit_mask(bit);
                    core::ptr::write_volatile(cache as *mut u64, completed);
                }
            }
            work = core::ptr::read_volatile(work as *const *mut u8);
        }
        __srcu_read_unlock(srcu, idx);
    }
}

/// unwind_deferred_task_work — task-work callback body.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn unwind_deferred_task_work(_head: *mut c_void) {
    unsafe { process_unwind_deferred(get_current()) };
}

/// Flush pending deferred unwinding for an exiting task.
///
/// # Safety
///
/// Upstream task-exit callback contract.
#[no_mangle]
pub unsafe extern "C" fn unwind_deferred_task_exit(task: *mut u8) {
    unsafe {
        let current = get_current();
        let info = current.add(TASK_UNWIND_INFO);
        if core::ptr::read_volatile(info.add(INFO_MASK) as *const u64) & UNWIND_PENDING == 0 {
            return;
        }
        process_unwind_deferred(task);
        task_work_cancel(task as *mut c_void, info.add(INFO_WORK) as *mut c_void);
    }
}

/// Inner body of unwind_deferred_request with interrupts already disabled.
#[inline(always)]
unsafe fn unwind_deferred_request_locked(
    cookiep: *mut u64,
    bit: u64,
    twa_mode: i32,
) -> i32 {
    unsafe {
        let current = get_current();
        let info = current.add(TASK_UNWIND_INFO);
        let maskp = info.add(INFO_MASK) as *mut u64;

        let cookie = get_cookie(info);
        core::ptr::write_volatile(cookiep, cookie);

        let old = core::ptr::read_volatile(maskp);
        if old & bit != 0 {
            return 1;
        }

        let bits = UNWIND_PENDING | bit;
        let old = atomic_long_fetch_or(bits, maskp);
        if old & bits != 0 {
            return (old & bit) as i32;
        }

        let ret = task_work_add(
            current as *mut c_void,
            info.add(INFO_WORK) as *mut c_void,
            twa_mode,
        );
        if ret != 0 {
            core::ptr::write_volatile(maskp, 0);
        }
        ret
    }
}

/// Request a user stacktrace on task kernel exit.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn unwind_deferred_request(work: *mut u8, cookiep: *mut u64) -> i32 {
    unsafe {
        core::ptr::write_volatile(cookiep, 0);
        let current = get_current();
        let flags = core::ptr::read_volatile(current.add(TASK_FLAGS) as *const u32);
        let stack = core::ptr::read_volatile(current.add(TASK_STACK) as *const *mut u8);
        let user = core::ptr::read_volatile(stack.add(0x3fe0) as *const u8) & 3 != 0;
        if flags & PF_KTHREAD_EXITING != 0 || !user {
            return -EINVAL;
        }

        let mut twa_mode = TWA_RESUME;
        if in_nmi() {
            // CAN_USE_IN_NMI=1 in this configuration.
            twa_mode = TWA_NMI_CURRENT;
        }

        // work->bit is assigned to an unsigned long upstream, so the negative
        // WARN test folds away.  wrapping_shl preserves the x86 bit behavior.
        let bit_index = core::ptr::read_volatile(work.add(WORK_BIT) as *const i32);
        let bit = bit_mask(bit_index);

        let irqflags = local_irq_save();
        let ret = unwind_deferred_request_locked(cookiep, bit, twa_mode);
        local_irq_restore(irqflags);
        ret
    }
}

/// Cancel a deferred unwind callback and clear its bit everywhere.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn unwind_deferred_cancel(work: *mut u8) {
    unsafe {
        if work.is_null() {
            return;
        }
        let bit = core::ptr::read_volatile(work.add(WORK_BIT) as *const i32);
        if bit_mask(bit) & (UNWIND_PENDING | UNWIND_USED) != 0 {
            return;
        }

        mutex_lock(&raw const callback_mutex as *mut c_void);
        list_del_rcu(work);
        core::ptr::write_volatile(work.add(WORK_BIT) as *mut i32, -1);
        clear_bit_plain(bit, &raw const unwind_mask as *mut u64);
        synchronize_srcu(&raw const unwind_srcu as *mut c_void);

        rcu_read_lock();
        let init = &raw const init_task as *mut u8;
        let init_tasks = init.add(TASK_TASKS);
        let mut g_node = core::ptr::read_volatile(init_tasks as *const *mut u8);
        while g_node != init_tasks {
            let g = g_node.sub(TASK_TASKS);
            let signal = core::ptr::read_volatile(g.add(TASK_SIGNAL) as *const *mut u8);
            let thread_head = signal.add(SIGNAL_THREAD_HEAD);
            let mut t_node = core::ptr::read_volatile(thread_head as *const *mut u8);
            while t_node != thread_head {
                let t = t_node.sub(TASK_THREAD_NODE);
                atomic_long_andnot(
                    bit_mask(bit),
                    t.add(TASK_UNWIND_INFO).add(INFO_MASK) as *mut u64,
                );
                let cache = core::ptr::read_volatile(
                    t.add(TASK_UNWIND_INFO).add(INFO_CACHE) as *const *mut u8
                );
                if !cache.is_null() {
                    clear_bit_atomic(bit, cache as *mut u64);
                }
                t_node = core::ptr::read_volatile(t_node as *const *mut u8);
            }
            g_node = core::ptr::read_volatile(g_node as *const *mut u8);
        }
        rcu_read_unlock();

        mutex_unlock(&raw const callback_mutex as *mut c_void);
    }
}

/// Zero a 32-byte unwind_work with the upstream rep-stos composition.
#[inline(always)]
unsafe fn zero_unwind_work(work: *mut u8) {
    unsafe {
        core::arch::asm!(
            "rep stosl",
            inout("rdi") work => _,
            inout("rcx") 8u64 => _,
            inout("rax") 0u64 => _,
            options(nostack, att_syntax),
        );
    }
}

/// Initialize a deferred unwind callback descriptor.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn unwind_deferred_init(
    work: *mut u8,
    func: unsafe extern "C" fn(*mut u8, *mut u8, u64),
) -> i32 {
    unsafe {
        zero_unwind_work(work);
        mutex_lock(&raw const callback_mutex as *mut c_void);

        let mask = core::ptr::read_volatile(&raw const unwind_mask);
        let ret = if mask == u64::MAX {
            -EBUSY
        } else {
            let bit = (!mask).trailing_zeros() as i32;
            core::ptr::write_volatile(work.add(WORK_BIT) as *mut i32, bit);
            set_bit_plain(bit, &raw const unwind_mask as *mut u64);
            list_add_rcu(work, &raw const callbacks as *mut u8);
            core::ptr::write(work.add(WORK_FUNC) as *mut u64, func as usize as u64);
            0
        };

        mutex_unlock(&raw const callback_mutex as *mut c_void);
        ret
    }
}

/// Zero a 40-byte unwind_task_info with the upstream rep-stos composition.
#[inline(always)]
unsafe fn zero_unwind_info(info: *mut u8) {
    unsafe {
        core::arch::asm!(
            "rep stosl",
            inout("rdi") info => _,
            inout("rcx") 10u64 => _,
            inout("rax") 0u64 => _,
            options(nostack, att_syntax),
        );
    }
}

/// Initialize per-task deferred unwind state.
///
/// # Safety
///
/// Upstream task initialization callback contract.
#[no_mangle]
pub unsafe extern "C" fn unwind_task_init(task: *mut u8) {
    unsafe {
        let info = task.add(TASK_UNWIND_INFO);
        zero_unwind_info(info);
        core::ptr::write(
            info.add(INFO_WORK_FUNC) as *mut u64,
            unwind_deferred_task_work as *const () as usize as u64,
        );
        core::ptr::write_volatile(info.add(INFO_MASK) as *mut u64, 0);
    }
}

/// Free per-task deferred unwind state.
///
/// # Safety
///
/// Upstream task teardown callback contract.
#[no_mangle]
pub unsafe extern "C" fn unwind_task_free(task: *mut u8) {
    unsafe {
        let info = task.add(TASK_UNWIND_INFO);
        kfree(core::ptr::read(info.add(INFO_CACHE) as *const *mut c_void));
        task_work_cancel(task as *mut c_void, info.add(INFO_WORK) as *mut c_void);
    }
}

// callback_mutex is the sole .bss object: 24 zero bytes, exact.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    "callback_mutex:",
    ".zero 24",
    ".previous",
);

// Per-cpu image: unwind_ctx_ctr (u32) at 0, then alignment to 0x40 and the
// zeroed 448-byte SRCU per-cpu data object.  The entire 0x200 bytes are zero.
core::arch::global_asm!(
    ".section .data..percpu,\"aw\"",
    ".balign 64",
    "unwind_ctx_ctr:",
    ".zero 4",
    ".balign 64",
    "unwind_srcu_srcu_data:",
    ".zero 448",
    ".previous",
);

// Byte-exact DEFINE_STATIC_SRCU/unwind_mask/callbacks data image.  Relocation
// positions match the pristine object: ctrp/sda at 0/8, usage backpointer at
// 0x18, the nested self-list at 0x120/0x128, delayed_work_timer_fn at 0x150,
// unwind_mask=3 at 0x198, and the self-referential callbacks head at 0x1a0.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 32",
    "unwind_srcu:",
    ".quad unwind_srcu_srcu_data",
    ".quad unwind_srcu_srcu_data",
    ".zero 8",
    ".quad unwind_srcu_srcu_usage",
    "unwind_srcu_srcu_usage:",
    ".zero 0x58",
    ".quad 0xfffffffffffffe70",
    ".quad 0xfffffffffffffe6f",
    ".quad 0xfffffffffffffe70",
    ".zero 0x88",
    ".quad 0x000fffffffe00000",
    "unwind_srcu_srcu_usage_list:",
    ".quad unwind_srcu_srcu_usage_list",
    ".quad unwind_srcu_srcu_usage_list",
    ".zero 8",
    ".quad 0xdead000000000300",
    ".zero 16",
    ".quad delayed_work_timer_fn",
    ".quad 0x0000000000200000",
    ".zero 0x38",
    "unwind_mask:",
    ".quad 3",
    "callbacks:",
    ".quad callbacks",
    ".quad callbacks",
    ".previous",
);
