// SPDX-License-Identifier: GPL-2.0-only
//! kernel/smpboot.c — exact Rust transcription.
//!
//! Object-verified configuration resolutions for Linux 7.3.7:
//! - CONFIG_GENERIC_SMP_IDLE_THREAD=y; CONFIG_SMP=y; NR_CPUS=2; CONFIG_NUMA
//!   unset makes cpu_to_node() the constant zero.
//! - CONFIG_DEBUG_LIST=y: list insertion/deletion validation is the extern
//!   __list_*_valid_or_report composition.
//! - CONFIG_BUG unset evaporates WARN_ON but x86 HAVE_ARCH_BUG leaves the two
//!   BUG_ON CPU-consistency guards as bare UD2 instructions.
//! - current/cpu_number/preempt-count compositions are the banked x86 %gs
//!   forms. rcu-style preempt_enable is decrement + zero-test + thunk;
//!   preempt_enable_no_resched is the bare decrement.
//! - Layout immediates verified against pristine: smp_hotplug_thread store
//!   0x00, list 0x08, callbacks 0x18..0x48, selfparking 0x50, thread_comm
//!   0x58; smpboot_thread_data cpu 0, status 4, ht 8, size 0x10; task usage
//!   0x28 and __state 0x18.
//! - kmalloc(16, GFP_KERNEL|__GFP_ZERO, node 0) uses kmalloc_caches+0x20
//!   (displayed in .rela as kmalloc_caches+0x1c because of the PC32 addend).

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(dead_code)]

use core::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::bindings;

unsafe extern "C" {
    fn fork_idle(cpu: c_uint) -> *mut bindings::task_struct;
    fn _printk(fmt: *const u8, ...);
    fn kfree(ptr: *mut c_void);
    fn __kmalloc_cache_node_noprof(
        cache: *mut c_void,
        flags: u32,
        node: c_int,
        size: usize,
    ) -> *mut c_void;
    fn kthread_create_on_cpu(
        threadfn: unsafe extern "C" fn(*mut c_void) -> c_int,
        data: *mut c_void,
        cpu: c_uint,
        namefmt: *const u8,
    ) -> *mut bindings::task_struct;
    fn kthread_set_per_cpu(task: *mut bindings::task_struct, cpu: c_int);
    fn kthread_park(task: *mut bindings::task_struct);
    fn kthread_unpark(task: *mut bindings::task_struct);
    fn kthread_parkme();
    fn kthread_should_stop() -> bool;
    fn kthread_should_park() -> bool;
    fn kthread_stop_put(task: *mut bindings::task_struct) -> c_int;
    fn wait_task_inactive(task: *mut bindings::task_struct, match_state: c_uint) -> c_ulong;
    fn schedule();
    fn cpus_read_lock();
    fn cpus_read_unlock();
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn refcount_warn_saturate(refcount: *mut i32, kind: i32);

    static __per_cpu_offset: u64;
    static __cpu_possible_mask: u64;
    static __cpu_online_mask: u64;

    #[link_name = "kmalloc_caches"]
    static kmalloc_caches_base: u8;

    // File-local storage/string labels emitted by the assembly blobs below.
    static hotplug_threads: u8;
    static smpboot_threads_lock: u8;
    static idle_threads: u8;
    static smpboot_fork_idle_fmt: u8;
}

const GFP_KERNEL_ZERO: u32 = 0xdc0;
const ENOMEM: c_int = 12;
const TASK_INTERRUPTIBLE: u32 = 1;
const TASK_RUNNING: u32 = 0;
const TASK_PARKED: c_uint = 0x40;
const HP_THREAD_NONE: u32 = 0;
const HP_THREAD_ACTIVE: u32 = 1;
const HP_THREAD_PARKED: u32 = 2;
const NR_CPUS: u32 = 2;
const KMALLOC_CACHE_SIZE16_OFFSET: usize = 0x20;
const THREAD_DATA_SIZE: usize = 0x10;
const TASK_USAGE_OFFSET: usize = 0x28;
const CURRENT_STATE_OFFSET: usize = 0x18;
const LIST_POISON1: u64 = 0xdead_0000_0000_0100;
const LIST_POISON2: u64 = 0xdead_0000_0000_0122;

/// Manual exact layout of include/linux/smpboot.h's descriptor.
#[repr(C)]
pub struct SmpHotplugThread {
    store: *mut c_void,
    list: bindings::list_head,
    thread_should_run: usize,
    thread_fn: usize,
    create: usize,
    setup: usize,
    cleanup: usize,
    park: usize,
    unpark: usize,
    selfparking: u8,
    thread_comm: *const u8,
}

/// struct smpboot_thread_data exact 16-byte layout.
#[repr(C)]
struct SmpbootThreadData {
    cpu: c_uint,
    status: c_uint,
    ht: *mut SmpHotplugThread,
}

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// raw_smp_processor_id(): this-cpu cpu_number.
#[inline(always)]
unsafe fn smp_processor_id() -> u32 {
    let out: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out
}

/// preempt_disable composition.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// preempt_enable composition.
#[inline(always)]
unsafe fn preempt_enable() {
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

/// preempt_enable_no_resched composition.
#[inline(always)]
unsafe fn preempt_enable_no_resched() {
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// set_current_state(): smp_store_mb lowerable to xchg on x86.
#[inline(always)]
unsafe fn set_current_state(state: u32) {
    let cur = unsafe { get_current() } as *mut u8;
    let value = state;
    unsafe {
        core::arch::asm!(
            "xchgl {0:e}, 0x18({1})",
            inout(reg) value => _,
            in(reg) cur,
            options(nostack, att_syntax),
        );
    }
}

/// __set_current_state(): plain volatile state store.
#[inline(always)]
unsafe fn __set_current_state(state: u32) {
    let cur = unsafe { get_current() } as *mut u8;
    unsafe { core::ptr::write_volatile(cur.add(CURRENT_STATE_OFFSET) as *mut u32, state) };
}

/// x86 BUG(): bare UD2 with CONFIG_GENERIC_BUG off.
#[inline(always)]
unsafe fn bug_on(condition: bool) {
    if condition {
        unsafe { core::arch::asm!("ud2", options(noreturn)) };
    }
}

/// refcount_inc saturated-add composition used by get_task_struct().
#[inline(always)]
unsafe fn refcount_inc_saturated(refc: *mut i32) {
    let mut old: i32 = 1;
    unsafe {
        core::arch::asm!(
            "lock xadd [{1}], {0:e}",
            inout(reg) old,
            in(reg) refc,
        );
    }
    if old == 0 {
        unsafe { refcount_warn_saturate(refc, 2) };
    } else if (old.wrapping_add(1) | old) < 0 {
        unsafe { refcount_warn_saturate(refc, 1) };
    }
}

#[inline(always)]
fn is_err_ptr(ptr: *const c_void) -> bool {
    (ptr as usize) > 0xffff_ffff_ffff_f000usize
}

#[inline(always)]
fn ptr_err_i32(ptr: *const c_void) -> c_int {
    ptr as usize as isize as c_int
}

/// per_cpu_ptr(): static percpu base plus this CPU's offset.
#[inline(always)]
unsafe fn per_cpu_ptr(base: *mut c_void, cpu: u32) -> *mut c_void {
    let offsets = core::ptr::addr_of!(__per_cpu_offset) as *const u64;
    let off = unsafe { core::ptr::read_volatile(offsets.add(cpu as usize)) };
    (base as usize).wrapping_add(off as usize) as *mut c_void
}

/// cpu_possible(cpumask_test_cpu) for the two-CPU mask in this build.
#[inline(always)]
unsafe fn cpu_possible(cpu: u32) -> bool {
    let mask = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__cpu_possible_mask)) };
    mask.wrapping_shr(cpu) & 1 != 0
}

/// cpu_online(cpumask_test_cpu).
#[inline(always)]
unsafe fn cpu_online(cpu: u32) -> bool {
    let mask = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__cpu_online_mask)) };
    mask.wrapping_shr(cpu) & 1 != 0
}

#[inline(always)]
unsafe fn idle_thread_slot(cpu: u32) -> *mut *mut bindings::task_struct {
    unsafe {
        per_cpu_ptr(&raw const idle_threads as *mut c_void, cpu)
            as *mut *mut bindings::task_struct
    }
}

/// idle_thread_get — fetch the per-cpu idle task or ERR_PTR(-ENOMEM).
///
/// # Safety
/// Upstream CPU bringup internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn idle_thread_get(cpu: c_uint) -> *mut bindings::task_struct {
    unsafe {
        let tsk = core::ptr::read(idle_thread_slot(cpu));
        if tsk.is_null() {
            (-ENOMEM as isize as usize) as *mut bindings::task_struct
        } else {
            tsk
        }
    }
}

/// idle_thread_set_boot_cpu — store current as the boot CPU idle thread.
///
/// # Safety
/// Early CPU bringup init contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn idle_thread_set_boot_cpu() {
    unsafe {
        let cpu = smp_processor_id();
        core::ptr::write(idle_thread_slot(cpu), get_current());
    }
}

/// idle_init helper: create the idle thread when absent.
#[inline(always)]
unsafe fn idle_init(cpu: u32) {
    unsafe {
        let slot = idle_thread_slot(cpu);
        if core::ptr::read(slot).is_null() {
            let tsk = fork_idle(cpu);
            if is_err_ptr(tsk as *const c_void) {
                _printk(&raw const smpboot_fork_idle_fmt, cpu);
            } else {
                core::ptr::write(slot, tsk);
            }
        }
    }
}

/// idle_threads_init — create idle threads for every non-boot possible CPU.
///
/// # Safety
/// Early CPU bringup init contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn idle_threads_init() {
    unsafe {
        let boot_cpu = smp_processor_id();
        let mut cpu = 0u32;
        while cpu < NR_CPUS {
            if cpu_possible(cpu) && cpu != boot_cpu {
                idle_init(cpu);
            }
            cpu = cpu.wrapping_add(1);
        }
    }
}

type CpuShouldRunFn = unsafe extern "C" fn(c_uint) -> c_int;
type CpuVoidFn = unsafe extern "C" fn(c_uint);
type CpuCleanupFn = unsafe extern "C" fn(c_uint, bool);

/// smpboot_thread_fn — percpu hotplug thread loop.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn smpboot_thread_fn(data: *mut c_void) -> c_int {
    unsafe {
        let td = data as *mut SmpbootThreadData;
        let ht = (*td).ht;

        loop {
            set_current_state(TASK_INTERRUPTIBLE);
            preempt_disable();

            if kthread_should_stop() {
                __set_current_state(TASK_RUNNING);
                preempt_enable();
                let cleanup = (*ht).cleanup;
                if cleanup != 0 && (*td).status != HP_THREAD_NONE {
                    let cleanup: CpuCleanupFn = core::mem::transmute(cleanup);
                    cleanup((*td).cpu, cpu_online((*td).cpu));
                }
                kfree(td as *mut c_void);
                return 0;
            }

            if kthread_should_park() {
                __set_current_state(TASK_RUNNING);
                preempt_enable();
                let park = (*ht).park;
                if park != 0 && (*td).status == HP_THREAD_ACTIVE {
                    bug_on((*td).cpu != smp_processor_id());
                    let park: CpuVoidFn = core::mem::transmute(park);
                    park((*td).cpu);
                    (*td).status = HP_THREAD_PARKED;
                }
                kthread_parkme();
                continue;
            }

            bug_on((*td).cpu != smp_processor_id());

            match (*td).status {
                HP_THREAD_NONE => {
                    __set_current_state(TASK_RUNNING);
                    preempt_enable();
                    let setup = (*ht).setup;
                    if setup != 0 {
                        let setup: CpuVoidFn = core::mem::transmute(setup);
                        setup((*td).cpu);
                    }
                    (*td).status = HP_THREAD_ACTIVE;
                    continue;
                }
                HP_THREAD_PARKED => {
                    __set_current_state(TASK_RUNNING);
                    preempt_enable();
                    let unpark = (*ht).unpark;
                    if unpark != 0 {
                        let unpark: CpuVoidFn = core::mem::transmute(unpark);
                        unpark((*td).cpu);
                    }
                    (*td).status = HP_THREAD_ACTIVE;
                    continue;
                }
                _ => {}
            }

            let should_run: CpuShouldRunFn = core::mem::transmute((*ht).thread_should_run);
            if should_run((*td).cpu) == 0 {
                preempt_enable_no_resched();
                schedule();
            } else {
                __set_current_state(TASK_RUNNING);
                preempt_enable();
                let thread_fn: CpuVoidFn = core::mem::transmute((*ht).thread_fn);
                thread_fn((*td).cpu);
            }
        }
    }
}

/// __smpboot_create_thread — allocate/create/park/store one CPU thread.
#[inline(never)]
#[no_mangle]
unsafe fn __smpboot_create_thread(ht: *mut SmpHotplugThread, cpu: c_uint) -> c_int {
    unsafe {
        let slot = per_cpu_ptr((*ht).store, cpu) as *mut *mut bindings::task_struct;
        if !core::ptr::read(slot).is_null() {
            return 0;
        }

        let cache_base = &raw const kmalloc_caches_base as *const u8;
        let cache = core::ptr::read(
            cache_base.add(KMALLOC_CACHE_SIZE16_OFFSET) as *const *mut c_void,
        );
        let td = __kmalloc_cache_node_noprof(cache, GFP_KERNEL_ZERO, 0, THREAD_DATA_SIZE)
            as *mut SmpbootThreadData;
        if td.is_null() {
            return -ENOMEM;
        }
        (*td).cpu = cpu;
        (*td).ht = ht;

        let tsk = kthread_create_on_cpu(
            smpboot_thread_fn,
            td as *mut c_void,
            cpu,
            (*ht).thread_comm,
        );
        if is_err_ptr(tsk as *const c_void) {
            kfree(td as *mut c_void);
            return ptr_err_i32(tsk as *const c_void);
        }

        kthread_set_per_cpu(tsk, cpu as c_int);
        kthread_park(tsk);
        refcount_inc_saturated((tsk as *mut u8).add(TASK_USAGE_OFFSET) as *mut i32);
        core::ptr::write(slot, tsk);

        if (*ht).create != 0 {
            if wait_task_inactive(tsk, TASK_PARKED) != 0 {
                let create: CpuVoidFn = core::mem::transmute((*ht).create);
                create(cpu);
            }
            // WARN_ON(1) evaporates with CONFIG_BUG unset.
        }
        0
    }
}

/// smpboot_create_threads — hotplug-create all registered threads on a CPU.
///
/// # Safety
/// CPU hotplug core internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn smpboot_create_threads(cpu: c_uint) -> c_int {
    unsafe {
        let mut ret = 0;
        mutex_lock(&raw const smpboot_threads_lock as *mut c_void);
        let head = &raw const hotplug_threads as *mut bindings::list_head;
        let mut pos = core::ptr::read(head).next;
        while pos != head {
            let cur = (pos as *mut u8).sub(8) as *mut SmpHotplugThread;
            ret = __smpboot_create_thread(cur, cpu);
            if ret != 0 {
                break;
            }
            pos = core::ptr::read(core::ptr::addr_of_mut!((*pos).next));
        }
        mutex_unlock(&raw const smpboot_threads_lock as *mut c_void);
        ret
    }
}

/// smpboot_unpark_thread helper.
#[inline(always)]
unsafe fn smpboot_unpark_thread(ht: *mut SmpHotplugThread, cpu: c_uint) {
    unsafe {
        let tsk = core::ptr::read(
            per_cpu_ptr((*ht).store, cpu) as *const *mut bindings::task_struct,
        );
        if (*ht).selfparking == 0 {
            kthread_unpark(tsk);
        }
    }
}

/// smpboot_unpark_threads — unpark all registered threads for a CPU.
///
/// # Safety
/// CPU hotplug core internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn smpboot_unpark_threads(cpu: c_uint) -> c_int {
    unsafe {
        mutex_lock(&raw const smpboot_threads_lock as *mut c_void);
        let head = &raw const hotplug_threads as *mut bindings::list_head;
        let mut pos = core::ptr::read(head).next;
        while pos != head {
            let cur = (pos as *mut u8).sub(8) as *mut SmpHotplugThread;
            smpboot_unpark_thread(cur, cpu);
            pos = core::ptr::read(core::ptr::addr_of_mut!((*pos).next));
        }
        mutex_unlock(&raw const smpboot_threads_lock as *mut c_void);
        0
    }
}

/// smpboot_park_thread helper.
#[inline(always)]
unsafe fn smpboot_park_thread(ht: *mut SmpHotplugThread, cpu: c_uint) {
    unsafe {
        let tsk = core::ptr::read(
            per_cpu_ptr((*ht).store, cpu) as *const *mut bindings::task_struct,
        );
        if !tsk.is_null() && (*ht).selfparking == 0 {
            kthread_park(tsk);
        }
    }
}

/// smpboot_park_threads — reverse-order park all registered threads.
///
/// # Safety
/// CPU hotplug core internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn smpboot_park_threads(cpu: c_uint) -> c_int {
    unsafe {
        mutex_lock(&raw const smpboot_threads_lock as *mut c_void);
        let head = &raw const hotplug_threads as *mut bindings::list_head;
        let mut pos = core::ptr::read(head).prev;
        while pos != head {
            let cur = (pos as *mut u8).sub(8) as *mut SmpHotplugThread;
            smpboot_park_thread(cur, cpu);
            pos = core::ptr::read(core::ptr::addr_of_mut!((*pos).prev));
        }
        mutex_unlock(&raw const smpboot_threads_lock as *mut c_void);
        0
    }
}

/// smpboot_destroy_threads — stop and clear threads on every possible CPU.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn smpboot_destroy_threads(ht: *mut SmpHotplugThread) {
    unsafe {
        let mut cpu = 0u32;
        while cpu < NR_CPUS {
            if cpu_possible(cpu) {
                let slot = per_cpu_ptr((*ht).store, cpu) as *mut *mut bindings::task_struct;
                let tsk = core::ptr::read(slot);
                if !tsk.is_null() {
                    kthread_stop_put(tsk);
                    core::ptr::write(slot, core::ptr::null_mut());
                }
            }
            cpu = cpu.wrapping_add(1);
        }
    }
}

/// list_add(&plug_thread->list, &hotplug_threads), exact DEBUG_LIST form.
#[inline(always)]
unsafe fn hotplug_list_add(new: *mut bindings::list_head) {
    unsafe {
        let head = &raw const hotplug_threads as *mut bindings::list_head;
        let next = core::ptr::read(head).next;
        if __list_add_valid_or_report(new, head, next) {
            core::ptr::write(core::ptr::addr_of_mut!((*next).prev), new);
            core::ptr::write(core::ptr::addr_of_mut!((*new).next), next);
            core::ptr::write(core::ptr::addr_of_mut!((*new).prev), head);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), new);
        }
    }
}

/// list_del(&plug_thread->list), exact DEBUG_LIST/poison composition.
#[inline(always)]
unsafe fn hotplug_list_del(entry: *mut bindings::list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = core::ptr::read(entry).next;
            let prev = core::ptr::read(entry).prev;
            core::ptr::write(core::ptr::addr_of_mut!((*next).prev), prev);
            core::ptr::write(core::ptr::addr_of_mut!((*prev).next), next);
        }
        core::ptr::write(core::ptr::addr_of_mut!((*entry).next), LIST_POISON1 as *mut bindings::list_head);
        core::ptr::write(core::ptr::addr_of_mut!((*entry).prev), LIST_POISON2 as *mut bindings::list_head);
    }
}

/// Register a per-cpu hotplug thread descriptor.
///
/// # Safety
/// Upstream registration interface contract.
#[no_mangle]
pub unsafe extern "C" fn smpboot_register_percpu_thread(
    plug_thread: *mut SmpHotplugThread,
) -> c_int {
    unsafe {
        let mut ret = 0;
        cpus_read_lock();
        mutex_lock(&raw const smpboot_threads_lock as *mut c_void);

        let mut cpu = 0u32;
        let mut failed = false;
        while cpu < NR_CPUS {
            if cpu_online(cpu) {
                ret = __smpboot_create_thread(plug_thread, cpu);
                if ret != 0 {
                    smpboot_destroy_threads(plug_thread);
                    failed = true;
                    break;
                }
                smpboot_unpark_thread(plug_thread, cpu);
            }
            cpu = cpu.wrapping_add(1);
        }

        if !failed {
            hotplug_list_add(core::ptr::addr_of_mut!((*plug_thread).list));
        }

        mutex_unlock(&raw const smpboot_threads_lock as *mut c_void);
        cpus_read_unlock();
        ret
    }
}

/// Unregister a per-cpu hotplug thread descriptor.
///
/// # Safety
/// Upstream registration interface contract.
#[no_mangle]
pub unsafe extern "C" fn smpboot_unregister_percpu_thread(
    plug_thread: *mut SmpHotplugThread,
) {
    unsafe {
        cpus_read_lock();
        mutex_lock(&raw const smpboot_threads_lock as *mut c_void);
        hotplug_list_del(core::ptr::addr_of_mut!((*plug_thread).list));
        smpboot_destroy_threads(plug_thread);
        mutex_unlock(&raw const smpboot_threads_lock as *mut c_void);
        cpus_read_unlock();
    }
}

// LIST_HEAD(hotplug_threads): self-referential quad pair in .data.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 16",
    "hotplug_threads:",
    ".quad hotplug_threads",
    ".quad hotplug_threads",
    ".previous",
);

// DEFINE_MUTEX(smpboot_threads_lock): all-zero 24-byte mutex in this config.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    "smpboot_threads_lock:",
    ".zero 24",
    ".previous",
);

// DEFINE_PER_CPU(struct task_struct *, idle_threads): one zeroed pointer in
// the per-cpu template section.
core::arch::global_asm!(
    ".section .data..percpu,\"aw\"",
    ".balign 8",
    "idle_threads:",
    ".zero 8",
    ".previous",
);

// pr_err carries the exact KERN_SOH + KERN_ERR byte pair before the text.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "smpboot_fork_idle_fmt:",
    ".byte 1",
    ".byte 51",
    ".asciz \"SMP: fork_idle() failed for CPU %u\\n\"",
    ".previous",
);

// Two GPL exports in exact source order.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_smpboot_register_percpu_thread:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad smpboot_register_percpu_thread",
    "__export_symbol_smpboot_unregister_percpu_thread:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad smpboot_unregister_percpu_thread",
    ".previous",
);

// __ADDRESSABLE entries in exact reverse export order with pristine IDs.
core::arch::global_asm!(
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_smpboot_unregister_percpu_thread_278:",
    ".quad smpboot_unregister_percpu_thread",
    "__UNIQUE_ID_addressable_smpboot_register_percpu_thread_277:",
    ".quad smpboot_register_percpu_thread",
    ".previous",
);
