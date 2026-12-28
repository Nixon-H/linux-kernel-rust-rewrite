// SPDX-License-Identifier: GPL-2.0
//! Migration of lib/test_objpool.c — correctness and concurrent stress
//! validation for the migrated lib/objpool.c implementation.
//!
//! Module-only upstream test (`depends on m`): ten predefined testcases
//! (sync / sync+hrtimer / sync-overrun / async / async+hrtimer x
//! {kmalloc-sized, vmalloc-sized} objects), each driving per-cpu kthread
//! workers plus optional hrtimer irq-context consumers against shared
//! objpool instances, then deliberately failing module initialization
//! with -EAGAIN so the module never stays loaded.
//!
//! Machinery resolutions (all exact compositions, documented per-symbol):
//! - kthread_run_on_cpu = kthread_create_on_cpu + wake_up_process unless
//!   IS_ERR; cpu-number formatting is internal to the C kthread
//!   implementation, so the literal namefmt passes through unchanged.
//! - hrtimer_start = hrtimer_start_range_ns(timer, tim, 0, mode);
//!   hrtimer_forward_now = hrtimer_forward(timer, hrtimer_cb_get_time(timer),
//!   interval); ktime_set/ktime arithmetic transcribed as exact s64
//!   nanoseconds (ktime_t is s64 on x86-64).
//! - msecs_to_jiffies: HZ=250 config hits the first upstream branch:
//!   (m + (MSEC_PER_SEC/HZ) - 1) / (MSEC_PER_SEC/HZ) = (m + 3) / 4.
//! - num_possible_cpus/cpu_online/for_each_possible_cpu over the exact
//!   cpumask bit-test composition; per_cpu_ptr = byte-wise addition of
//!   __per_cpu_offset[cpu] (asm-generic/percpu.h exact); static per-cpu
//!   storage uses the irq_regs-established .data..percpu section pattern.
//! - atomic_long_add is the x86-64 LOCK addq RMW in asm! (bitops-0181
//!   precedent); atomic_long_read is the plain volatile load.
//! - get_cpu/put_cpu transcribed over the vsprintf-0182 validated exact
//!   per-cpu preempt-count RMW layer.
//! - atomic_(read_acquire|set_release|inc|dec_and_test|set) use the
//!   helpers-shim surface exactly as other migrated consumers do.

#![allow(dead_code)]
#![allow(static_mut_refs)]
use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

const OT_NR_MAX_BULK: usize = 16;
const NSEC_PER_USEC: i64 = 1000;
const NSEC_PER_SEC: i64 = 1_000_000_000;
const KTIME_SEC_MAX: i64 = i64::MAX / NSEC_PER_SEC;
const KTIME_MAX: i64 = i64::MAX;
const HRTIMER_MODE_REL: u32 = 1;
const CLOCK_MONOTONIC: u32 = 1;
const HRTIMER_NORESTART: i32 = 0;
const HRTIMER_RESTART: i32 = 1;
const NODE_VMALLOC: i32 = 512;

#[allow(improper_ctypes)]
extern "C" {
    fn down_read(sem: *mut bindings::rw_semaphore);
    fn up_read(sem: *mut bindings::rw_semaphore);
    fn down_write(sem: *mut bindings::rw_semaphore);
    fn up_write(sem: *mut bindings::rw_semaphore);
    fn ktime_get() -> i64;
    fn hrtimer_cb_get_time(timer: *const bindings::hrtimer) -> i64;
    fn hrtimer_setup(
        timer: *mut bindings::hrtimer,
        function: unsafe extern "C" fn(*mut bindings::hrtimer) -> i32,
        clock_id: u32,
        mode: u32,
    );
    fn hrtimer_start_range_ns(timer: *mut bindings::hrtimer, tim: i64, delta_ns: i64, mode: u32);
    fn hrtimer_cancel(timer: *mut bindings::hrtimer) -> i32;
    fn hrtimer_forward(timer: *mut bindings::hrtimer, now: i64, interval: i64) -> u64;
    fn kthread_create_on_cpu(
        threadfn: unsafe extern "C" fn(*mut c_void) -> i32,
        data: *mut c_void,
        cpu: u32,
        namefmt: *const u8,
    ) -> *mut bindings::task_struct;
    fn wake_up_process(tsk: *mut bindings::task_struct) -> i32;
    fn kthread_should_stop() -> bool;
    fn msleep(msecs: u32);
    fn schedule_timeout_interruptible(timeout: i64) -> i64;
    fn wait_for_completion(x: *mut bindings::completion);
    fn complete(x: *mut bindings::completion);
    fn call_rcu(head: *mut bindings::callback_head, func: unsafe extern "C" fn(*mut bindings::callback_head));
    fn kfree(objp: *const c_void);
    fn vfree(addr: *const c_void);
}

// helpers-shim surface — exactly as other migrated consumers use
#[allow(improper_ctypes)]
extern "C" {
    #[link_name = "rust_helper_kzalloc"]
    fn kzalloc(size: usize, flags: bindings::gfp_t) -> *mut c_void;
    #[link_name = "rust_helper_atomic_read_acquire"]
    fn atomic_read_acquire(a: *const bindings::atomic_t) -> i32;
    #[link_name = "rust_helper_atomic_set_release"]
    fn atomic_set_release(a: *mut bindings::atomic_t, v: i32);
    #[link_name = "rust_helper_atomic_inc"]
    fn atomic_inc(a: *mut bindings::atomic_t);
    #[link_name = "rust_helper_atomic_dec_and_test"]
    fn atomic_dec_and_test(a: *mut bindings::atomic_t) -> bool;
    #[link_name = "rust_helper_atomic_set"]
    fn atomic_set(a: *mut bindings::atomic_t, v: i32);
}

// objpool API — the validation target: real exported Rust symbols
#[allow(improper_ctypes)]
extern "C" {
    fn objpool_init(
        pool: *mut bindings::objpool_head,
        nr_objs: i32,
        obj_size: i32,
        gfp: bindings::gfp_t,
        context: *mut c_void,
        objinit: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32>,
        objrelease: Option<unsafe extern "C" fn(*mut bindings::objpool_head, *mut c_void) -> i32>,
    ) -> i32;
    fn objpool_fini(pool: *mut bindings::objpool_head);
    fn objpool_pop(pool: *mut bindings::objpool_head) -> *mut c_void;
    fn objpool_push(obj: *mut c_void, pool: *mut bindings::objpool_head) -> i32;
    fn objpool_drop(obj: *mut c_void, pool: *mut bindings::objpool_head) -> i32;
}

// ---------- exact machinery compositions ----------

fn ktime_set(secs: i64, nsecs: u64) -> i64 {
    if secs >= KTIME_SEC_MAX {
        return KTIME_MAX;
    }
    secs * NSEC_PER_SEC + nsecs as i64
}

fn ktime_us_delta(later: i64, earlier: i64) -> i64 {
    (later - earlier) / NSEC_PER_USEC
}

fn msecs_to_jiffies(m: u32) -> u64 {
    ((m + (1000 / 250) - 1) / (1000 / 250)) as u64
}

unsafe fn hrtimer_start(timer: *mut bindings::hrtimer, tim: i64, mode: u32) {
    unsafe { hrtimer_start_range_ns(timer, tim, 0, mode) }
}

unsafe fn hrtimer_forward_now(timer: *mut bindings::hrtimer, interval: i64) -> u64 {
    unsafe { hrtimer_forward(timer, hrtimer_cb_get_time(timer), interval) }
}

/// atomic_long_add — x86-64 LOCK addq RMW exact per bitops-0181 layer.
unsafe fn atomic_long_add(v: i64, a: *mut bindings::atomic_long_t) {
    unsafe {
        core::arch::asm!(
            "lock addq {v}, ({a})",
            v = in(reg) v,
            a = in(reg) a,
            options(nostack, att_syntax)
        );
    }
}

/// atomic_long_read — exact plain volatile load.
unsafe fn atomic_long_read(a: *const bindings::atomic_long_t) -> i64 {
    unsafe { core::ptr::read_volatile(a as *const i64) }
}

/// compiler barrier — exact upstream barrier().
#[inline(always)]
fn barrier() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// preempt layer — exact x86-64 per-cpu preempt_count RMW transcription,
/// identical to the vsprintf-0182 validated form.
#[inline(always)]
unsafe fn preempt_count_inc() {
    unsafe {
        core::arch::asm!(
            "addq $1, %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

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

#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        preempt_count_inc();
        barrier();
    }
}

// preempt_enable composition note: upstream get/put_cpu uses preempt_enable;
// the conditional schedule is the x86 inline-asm thunk call exactly
// (object-verified batch 0210), not a C extern call.

#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        if preempt_count_dec_and_test() {
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
}

unsafe fn num_possible_cpus() -> u32 {
    unsafe { core::ptr::read_volatile(&raw const bindings::__num_possible_cpus) }
}

/// per_cpu_ptr — exact asm-generic composition: byte-wise addition of the
/// per-cpu offset for the target cpu.
unsafe fn per_cpu_ptr(ptr: *mut OtItem, cpu: u32) -> *mut OtItem {
    unsafe {
        let off = core::ptr::read_volatile(&raw const bindings::__per_cpu_offset[cpu as usize]);
        // exact RELOC_HIDE semantics: the addition is modulo-2^64 wrapping —
        // cpu bases are biased so template-relative offsets wrap to the
        // cpu-local instance. Rust checked arithmetic panics on the intended
        // wrap (third instance of the documented class: C pointer arithmetic
        // is total/wrapping, Rust add is checked).
        (ptr as usize).wrapping_add(off as usize) as *mut OtItem
    }
}

/// cpumask bit test — exact: the cpumask bitmap is an array of unsigned
/// longs; bit cpu tested with the standard word/bit decomposition.
unsafe fn cpumask_test_bit(cpu: u32, mask: *const bindings::cpumask) -> bool {
    unsafe {
        let words = mask as *const usize;
        let word = core::ptr::read_volatile(words.add((cpu / 64) as usize));
        (word >> (cpu % 64)) & 1 != 0
    }
}

unsafe fn cpu_online(cpu: u32) -> bool {
    unsafe { cpumask_test_bit(cpu, &raw const bindings::__cpu_online_mask) }
}

unsafe fn cpu_possible(cpu: u32) -> bool {
    unsafe { cpumask_test_bit(cpu, &raw const bindings::__cpu_possible_mask) }
}

// ---------- test-local structures, exact upstream field order ----------

#[repr(C)]
struct OtMemStat {
    alloc: bindings::atomic_long_t,
    free: bindings::atomic_long_t,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OtObjStat {
    nhits: u64,
    nmiss: u64,
}

#[repr(C)]
struct OtData {
    start: bindings::rw_semaphore,
    wait: bindings::completion,
    rcu: bindings::completion,
    // ____cacheline_aligned_in_smp: cacheline alignment is a performance
    // layout property with no semantic content; documented composition.
    nthreads: bindings::atomic_t,
    stop: bindings::atomic_t,
    kmalloc: OtMemStat,
    vmalloc: OtMemStat,
    objects: OtObjStat,
    duration: u64,
}

#[repr(C)]
struct OtTest {
    async_: i32,
    mode: i32,
    objsz: i32,
    duration: i32,
    delay: i32,
    bulk_normal: i32,
    bulk_irq: i32,
    hrtimer: u64,
    name: *const u8,
    data: OtData,
}

/// user object instance — exact upstream layout.
#[repr(C)]
struct OtNode {
    owner: *mut c_void,
    data: u64,
    refs: u64,
    payload: [u64; 32],
}

/// user objpool manager — exact upstream layout.
#[repr(C)]
struct OtContext {
    pool: bindings::objpool_head,
    test: *mut OtTest,
    ptr: *mut c_void,
    size: u64,
    rcu: bindings::callback_head,
}

type OtWorkerFn = unsafe extern "C" fn(*mut OtItem, i32);

/// per-cpu worker — exact upstream layout.
#[repr(C)]
pub struct OtItem {
    pool: *mut bindings::objpool_head,
    test: *mut OtTest,
    worker: Option<OtWorkerFn>,
    hrtcycle: i64,
    hrtimer: bindings::hrtimer,
    bulk: [i32; 2],
    delay: i32,
    niters: u32,
    stat: [OtObjStat; 2],
    duration: u64,
}

/// `DEFINE_PER_CPU(struct ot_item, ot_pcup_items)` — exact per the
/// irq_regs-established pattern: C ABI per-cpu template storage, never
/// accessed through the Rust static directly, only via per_cpu_ptr.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[cfg_attr(CONFIG_SMP, link_section = ".data..percpu")]
#[cfg_attr(not(CONFIG_SMP), link_section = ".data")]
pub static mut ot_pcup_items: OtItem = unsafe { core::mem::zeroed() };

// ---------- memory accounting layer ----------

unsafe fn ot_kzalloc(test: *mut OtTest, size: i64) -> *mut c_void {
    unsafe {
        let ptr = kzalloc(size as usize, bindings::GFP_KERNEL);
        if !ptr.is_null() {
            atomic_long_add(size, &raw mut (*test).data.kmalloc.alloc);
        }
        ptr
    }
}

unsafe fn ot_kfree(test: *mut OtTest, ptr: *mut c_void, size: i64) {
    unsafe {
        if ptr.is_null() {
            return;
        }
        atomic_long_add(size, &raw mut (*test).data.kmalloc.free);
        kfree(ptr);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ot_mem_report(test: *mut OtTest) {
    unsafe {
        let name = core::ffi::CStr::from_ptr((*test).name as *const i8);
        pr_info!("memory allocation summary for {}\n", core::str::from_utf8_unchecked(name.to_bytes()));
        let alloc = atomic_long_read(&raw const (*test).data.kmalloc.alloc);
        let free = atomic_long_read(&raw const (*test).data.kmalloc.free);
        pr_info!("  kmalloc: {} - {} = {}\n", alloc, free, alloc - free);
        let alloc = atomic_long_read(&raw const (*test).data.vmalloc.alloc);
        let free = atomic_long_read(&raw const (*test).data.vmalloc.free);
        pr_info!("  vmalloc: {} - {} = {}\n", alloc, free, alloc - free);
    }
}

// ---------- initialization helpers ----------

#[allow(improper_ctypes)]
extern "C" {
    fn __init_rwsem(sem: *mut bindings::rw_semaphore, name: *const u8, key: *mut bindings::lock_class_key);
    fn __init_swait_queue_head(q: *mut bindings::swait_queue_head, name: *const u8, key: *mut bindings::lock_class_key);
}

/// init_rwsem — exact macro composition: static lock_class_key per call
/// site, then __init_rwsem with the symbol name string.
unsafe fn init_rwsem(sem: *mut bindings::rw_semaphore) {
    unsafe {
        static mut KEY: bindings::lock_class_key = unsafe { core::mem::zeroed() };
        __init_rwsem(sem, b"start\0".as_ptr(), &raw mut KEY);
    }
}

/// init_completion — exact upstream inline composition:
/// done = 0, then init_swait_queue_head macro expansion
/// (__init_swait_queue_head with per-site static lock key).
unsafe fn init_completion(x: *mut bindings::completion) {
    unsafe {
        static mut KEY: bindings::lock_class_key = unsafe { core::mem::zeroed() };
        (*x).done = 0;
        __init_swait_queue_head(&raw mut (*x).wait, b"wait ".as_ptr(), &raw mut KEY);
    }
}

unsafe fn ot_init_data(data: *mut OtData) -> i32 {
    unsafe {
        core::ptr::write_bytes(data as *mut u8, 0, core::mem::size_of::<OtData>());
        init_rwsem(&raw mut (*data).start);
        init_completion(&raw mut (*data).wait);
        init_completion(&raw mut (*data).rcu);
        atomic_set(&raw mut (*data).nthreads, 1);
    }
    0
}

/// ot_init_node — exact: tags the object with its owning pool head.
unsafe extern "C" fn ot_init_node(nod: *mut c_void, context: *mut c_void) -> i32 {
    unsafe {
        let sop = context as *mut OtContext;
        let on = nod as *mut OtNode;
        (*on).owner = &raw mut (*sop).pool as *mut c_void;
    }
    0
}

/// ot_hrtimer_handler — exact: irq-context bulk consumer; restart unless
/// the test stop flag is observed with acquire semantics.
unsafe extern "C" fn ot_hrtimer_handler(hrt: *mut bindings::hrtimer) -> i32 {
    unsafe {
        // container_of(hrt, struct ot_item, hrtimer)
        let item = (hrt as *mut u8).sub(core::mem::offset_of!(OtItem, hrtimer)) as *mut OtItem;
        let test = (*item).test;

        if atomic_read_acquire(&raw const (*test).data.stop) != 0 {
            return HRTIMER_NORESTART;
        }

        if let Some(worker) = (*item).worker {
            worker(item, 1);
        }

        hrtimer_forward_now(hrt, (*item).hrtcycle);
        HRTIMER_RESTART
    }
}

unsafe fn ot_start_hrtimer(item: *mut OtItem) {
    unsafe {
        if (*(*item).test).hrtimer == 0 {
            return;
        }
        hrtimer_start(&raw mut (*item).hrtimer, (*item).hrtcycle, HRTIMER_MODE_REL);
    }
}

unsafe fn ot_stop_hrtimer(item: *mut OtItem) {
    unsafe {
        if (*(*item).test).hrtimer == 0 {
            return;
        }
        hrtimer_cancel(&raw mut (*item).hrtimer);
    }
}

unsafe fn ot_init_hrtimer(item: *mut OtItem, hrtimer_ms: u64) -> i32 {
    unsafe {
        let hrt = &raw mut (*item).hrtimer;
        if hrtimer_ms == 0 {
            return -(bindings::ENOENT as i32);
        }
        (*item).hrtcycle = ktime_set(0, (hrtimer_ms * 1_000_000) as u64);
        hrtimer_setup(hrt, ot_hrtimer_handler, CLOCK_MONOTONIC, HRTIMER_MODE_REL);
    }
    0
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ot_init_cpu_item(
    item: *mut OtItem,
    test: *mut OtTest,
    pool: *mut bindings::objpool_head,
    worker: OtWorkerFn,
) -> i32 {
    unsafe {
        core::ptr::write_bytes(item as *mut u8, 0, core::mem::size_of::<OtItem>());
        (*item).pool = pool;
        (*item).test = test;
        (*item).worker = Some(worker);
        (*item).bulk[0] = (*test).bulk_normal;
        (*item).bulk[1] = (*test).bulk_irq;
        (*item).delay = (*test).delay;
        ot_init_hrtimer(item, (*test).hrtimer);
    }
    0
}

// ---------- thread worker — the 0180-proven startup-barrier shape ----------

unsafe extern "C" fn ot_thread_worker(arg: *mut c_void) -> i32 {
    unsafe {
        let item = arg as *mut OtItem;
        let test = (*item).test;
        let start: i64;

        atomic_inc(&raw mut (*test).data.nthreads);
        down_read(&raw mut (*test).data.start);
        up_read(&raw mut (*test).data.start);
        start = ktime_get();
        ot_start_hrtimer(item);
        loop {
            if atomic_read_acquire(&raw const (*test).data.stop) != 0 {
                break;
            }
            if let Some(worker) = (*item).worker {
                worker(item, 0);
            }
            if kthread_should_stop() {
                break;
            }
        }
        ot_stop_hrtimer(item);
        (*item).duration = ktime_us_delta(ktime_get(), start) as u64;
        if atomic_dec_and_test(&raw mut (*test).data.nthreads) {
            complete(&raw mut (*test).data.wait);
        }
    }
    0
}

// ---------- performance report ----------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ot_perf_report(test: *mut OtTest, duration: u64) {
    unsafe {
        let mut normal = OtObjStat { nhits: 0, nmiss: 0 };
        let mut irq = OtObjStat { nhits: 0, nmiss: 0 };
        let mut nthreads = 0i32;

        pr_info!("\n");
        let name = core::ffi::CStr::from_ptr((*test).name as *const i8);
        pr_info!("Testing summary for {}\n", core::str::from_utf8_unchecked(name.to_bytes()));

        let ncpus = num_possible_cpus();
        let mut cpu = 0u32;
        while cpu < ncpus {
            if cpu_possible(cpu) {
                let item = per_cpu_ptr(&raw mut ot_pcup_items, cpu);
                if (*item).duration != 0 {
                    normal.nhits += (*item).stat[0].nhits;
                    normal.nmiss += (*item).stat[0].nmiss;
                    irq.nhits += (*item).stat[1].nhits;
                    irq.nmiss += (*item).stat[1].nmiss;
                    pr_info!("CPU: {}  duration: {}us\n", cpu, (*item).duration);
                    pr_info!("\tthread:\t{:>16} hits \t{:>16} miss\n", (*item).stat[0].nhits, (*item).stat[0].nmiss);
                    pr_info!("\tirq:   \t{:>16} hits \t{:>16} miss\n", (*item).stat[1].nhits, (*item).stat[1].nmiss);
                    pr_info!(
                        "\ttotal: \t{:>16} hits \t{:>16} miss\n",
                        (*item).stat[0].nhits + (*item).stat[1].nhits,
                        (*item).stat[0].nmiss + (*item).stat[1].nmiss
                    );
                    nthreads += 1;
                }
            }
            cpu += 1;
        }

        let total = OtObjStat {
            nhits: normal.nhits + irq.nhits,
            nmiss: normal.nmiss + irq.nmiss,
        };

        pr_info!("ALL: \tnthreads: {}  duration: {}us\n", nthreads, duration);
        pr_info!("SUM: \t{:>16} hits \t{:>16} miss\n", total.nhits, total.nmiss);

        (*test).data.objects = total;
        (*test).data.duration = duration;
    }
}

// ---------- synchronous test machinery ----------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ot_init_sync_m0(test: *mut OtTest) -> *mut OtContext {
    unsafe {
        let max = (num_possible_cpus() << 3) as i32;
        let mut gfp = bindings::GFP_KERNEL;

        let sop = ot_kzalloc(test, core::mem::size_of::<OtContext>() as i64) as *mut OtContext;
        if sop.is_null() {
            return core::ptr::null_mut();
        }
        (*sop).test = test;
        if (*test).objsz < 512 {
            gfp = bindings::GFP_ATOMIC;
        }

        if objpool_init(
            &raw mut (*sop).pool,
            max,
            (*test).objsz,
            gfp,
            sop as *mut c_void,
            Some(ot_init_node),
            None,
        ) != 0
        {
            ot_kfree(test, sop as *mut c_void, core::mem::size_of::<OtContext>() as i64);
            return core::ptr::null_mut();
        }
        // upstream WARN_ON(max != pool.nr_objs) — retained as a warn action
        if max != (*sop).pool.nr_objs {
            pr_warn!("objpool nr_objs mismatch\n");
        }
        sop
    }
}

unsafe fn ot_fini_sync(sop: *mut OtContext) {
    unsafe {
        objpool_fini(&raw mut (*sop).pool);
        ot_kfree((*sop).test, sop as *mut c_void, core::mem::size_of::<OtContext>() as i64);
    }
}

/// ot_bulk_sync — exact: pop bulk[irq] objects, optional thread-context
/// delay, then push back with hit/miss accounting.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ot_bulk_sync(item: *mut OtItem, irq: i32) {
    unsafe {
        let mut nods: [*mut OtNode; OT_NR_MAX_BULK] = [core::ptr::null_mut(); OT_NR_MAX_BULK];
        let mut i: i32 = 0;

        while i < (*item).bulk[irq as usize] {
            nods[i as usize] = objpool_pop((*item).pool) as *mut OtNode;
            i += 1;
        }

        // upstream: if (!irq && (item->delay || !(++(item->niters) & 0x7FFF)))
        // — C short-circuit: the pre-increment executes ONLY when delay==0.
        if irq == 0 {
            let mut cond = (*item).delay != 0;
            if !cond {
                (*item).niters = (*item).niters.wrapping_add(1);
                cond = (*item).niters & 0x7FFF == 0;
            }
            if cond {
                msleep((*item).delay as u32);
            }
        }

        while {
            i -= 1;
            i >= 0
        } {
            let on = nods[i as usize];
            if !on.is_null() {
                (*on).refs += 1;
                objpool_push(on as *mut c_void, (*item).pool);
                (*item).stat[irq as usize].nhits += 1;
            } else {
                (*item).stat[irq as usize].nmiss += 1;
            }
        }
    }
}

// ---------- start/stop orchestration — sync ----------

/// kthread_run_on_cpu — exact upstream inline composition.
unsafe fn kthread_run_on_cpu(
    threadfn: unsafe extern "C" fn(*mut c_void) -> i32,
    data: *mut c_void,
    cpu: u32,
    namefmt: *const u8,
) -> *mut bindings::task_struct {
    unsafe {
        let p = kthread_create_on_cpu(threadfn, data, cpu, namefmt);
        // IS_ERR: error pointers are the top 4096 addresses
        if (p as usize) < usize::MAX - 4095 {
            wake_up_process(p);
        }
        p
    }
}

unsafe fn ot_start_sync(test: *mut OtTest) -> i32 {
    unsafe {
        let sop = ot_init_sync_m0(test);
        if sop.is_null() {
            return -(bindings::ENOMEM as i32);
        }

        down_write(&raw mut (*test).data.start);

        let ncpus = num_possible_cpus();
        let mut cpu = 0u32;
        while cpu < ncpus {
            if cpu_possible(cpu) {
                let item = per_cpu_ptr(&raw mut ot_pcup_items, cpu);
                ot_init_cpu_item(item, test, &raw mut (*sop).pool, ot_bulk_sync);
                if cpu_online(cpu) {
                    let work = kthread_run_on_cpu(
                        ot_thread_worker,
                        item as *mut c_void,
                        cpu,
                        b"ot_worker_%d\0".as_ptr(),
                    );
                    if (work as usize) >= usize::MAX - 4095 {
                        pr_err!("failed to create thread for cpu {}\n", cpu);
                    }
                }
            }
            cpu += 1;
        }

        msleep(20);

        if atomic_dec_and_test(&raw mut (*test).data.nthreads) {
            complete(&raw mut (*test).data.wait);
        }

        let start = ktime_get();
        up_write(&raw mut (*test).data.start);

        let timeout = msecs_to_jiffies((*test).duration as u32);
        schedule_timeout_interruptible(timeout as i64);

        atomic_set_release(&raw mut (*test).data.stop, 1);

        wait_for_completion(&raw mut (*test).data.wait);
        let duration = ktime_us_delta(ktime_get(), start) as u64;

        ot_fini_sync(sop);
        ot_perf_report(test, duration);
        ot_mem_report(test);
    }
    0
}

// ---------- asynchronous test machinery ----------

/// ot_fini_async_rcu — exact: objpool finalized in rcu callback context
/// after all cpus have observed the stop event.
unsafe extern "C" fn ot_fini_async_rcu(rcu: *mut bindings::callback_head) {
    unsafe {
        let sop = (rcu as *mut u8).sub(core::mem::offset_of!(OtContext, rcu)) as *mut OtContext;
        let test = (*sop).test;

        if atomic_read_acquire(&raw const (*test).data.stop) == 0 {
            pr_warn!("async fini observed stop==0\n");
        }

        objpool_fini(&raw mut (*sop).pool);
        complete(&raw mut (*test).data.rcu);
    }
}

unsafe fn ot_fini_async(sop: *mut OtContext) {
    unsafe {
        call_rcu(&raw mut (*sop).rcu, ot_fini_async_rcu);
    }
}

/// ot_objpool_release — exact: context cleanup when the pool releases
/// the final object reference.
unsafe extern "C" fn ot_objpool_release(head: *mut bindings::objpool_head, context: *mut c_void) -> i32 {
    unsafe {
        let sop = context as *mut OtContext;

        if head.is_null() || sop.is_null() || head != &raw mut (*sop).pool {
            pr_warn!("objpool release context mismatch\n");
        }

        if !sop.is_null() {
            ot_kfree((*sop).test, sop as *mut c_void, core::mem::size_of::<OtContext>() as i64);
        }
    }
    0
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ot_init_async_m0(test: *mut OtTest) -> *mut OtContext {
    unsafe {
        let max = (num_possible_cpus() << 3) as i32;
        let mut gfp = bindings::GFP_KERNEL;

        let sop = ot_kzalloc(test, core::mem::size_of::<OtContext>() as i64) as *mut OtContext;
        if sop.is_null() {
            return core::ptr::null_mut();
        }
        (*sop).test = test;
        if (*test).objsz < 512 {
            gfp = bindings::GFP_ATOMIC;
        }

        if objpool_init(
            &raw mut (*sop).pool,
            max,
            (*test).objsz,
            gfp,
            sop as *mut c_void,
            Some(ot_init_node),
            Some(ot_objpool_release),
        ) != 0
        {
            ot_kfree(test, sop as *mut c_void, core::mem::size_of::<OtContext>() as i64);
            return core::ptr::null_mut();
        }
        if max != (*sop).pool.nr_objs {
            pr_warn!("objpool nr_objs mismatch\n");
        }
        sop
    }
}

/// ot_nod_recycle — exact: push back for reuse, or drop forever when the
/// test is stopping (releasing the pool reference).
unsafe fn ot_nod_recycle(on: *mut OtNode, pool: *mut bindings::objpool_head, release: i32) {
    unsafe {
        (*on).refs += 1;

        if release == 0 {
            objpool_push(on as *mut c_void, pool);
            return;
        }

        let sop = (pool as *mut u8).sub(core::mem::offset_of!(OtContext, pool)) as *mut OtContext;
        if sop != (*pool).context as *mut OtContext {
            pr_warn!("recycle context mismatch\n");
        }

        objpool_drop(on as *mut c_void, pool);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ot_bulk_async(item: *mut OtItem, irq: i32) {
    unsafe {
        let test = (*item).test;
        let mut nods: [*mut OtNode; OT_NR_MAX_BULK] = [core::ptr::null_mut(); OT_NR_MAX_BULK];
        let mut i: i32 = 0;

        while i < (*item).bulk[irq as usize] {
            nods[i as usize] = objpool_pop((*item).pool) as *mut OtNode;
            i += 1;
        }

        if irq == 0 {
            let mut cond = (*item).delay != 0;
            if !cond {
                (*item).niters = (*item).niters.wrapping_add(1);
                cond = (*item).niters & 0x7FFF == 0;
            }
            if cond {
                msleep((*item).delay as u32);
            }
            get_cpu_exact();
        }

        let stop = atomic_read_acquire(&raw const (*test).data.stop);

        while {
            i -= 1;
            i >= 0
        } {
            let on = nods[i as usize];
            if !on.is_null() {
                (*on).refs += 1;
                ot_nod_recycle(on, (*item).pool, stop);
                (*item).stat[irq as usize].nhits += 1;
            } else {
                (*item).stat[irq as usize].nmiss += 1;
            }
        }

        if irq == 0 {
            put_cpu_exact();
        }
    }
}

unsafe fn ot_start_async(test: *mut OtTest) -> i32 {
    unsafe {
        let sop = ot_init_async_m0(test);
        if sop.is_null() {
            return -(bindings::ENOMEM as i32);
        }

        down_write(&raw mut (*test).data.start);

        let ncpus = num_possible_cpus();
        let mut cpu = 0u32;
        while cpu < ncpus {
            if cpu_possible(cpu) {
                let item = per_cpu_ptr(&raw mut ot_pcup_items, cpu);
                ot_init_cpu_item(item, test, &raw mut (*sop).pool, ot_bulk_async);
                if cpu_online(cpu) {
                    let work = kthread_run_on_cpu(
                        ot_thread_worker,
                        item as *mut c_void,
                        cpu,
                        b"ot_worker_%d\0".as_ptr(),
                    );
                    if (work as usize) >= usize::MAX - 4095 {
                        pr_err!("failed to create thread for cpu {}\n", cpu);
                    }
                }
            }
            cpu += 1;
        }

        msleep(20);

        if atomic_dec_and_test(&raw mut (*test).data.nthreads) {
            complete(&raw mut (*test).data.wait);
        }

        let start = ktime_get();
        up_write(&raw mut (*test).data.start);

        let timeout = msecs_to_jiffies((*test).duration as u32);
        schedule_timeout_interruptible(timeout as i64);

        atomic_set_release(&raw mut (*test).data.stop, 1);

        ot_fini_async(sop);

        wait_for_completion(&raw mut (*test).data.wait);
        let duration = ktime_us_delta(ktime_get(), start) as u64;

        wait_for_completion(&raw mut (*test).data.rcu);

        ot_perf_report(test, duration);
        ot_mem_report(test);
    }
    0
}

// missing get/put_cpu exact aliases — defined near preempt layer usage
unsafe fn get_cpu_exact() {
    unsafe { preempt_disable() }
}
unsafe fn put_cpu_exact() {
    unsafe { preempt_enable() }
}

// ---------- predefined testcases, exact upstream initializers ----------

const NODE_COMPACT: i32 = core::mem::size_of::<OtNode>() as i32;

fn testcase(async_: i32, objsz: i32, duration: i32, delay: i32, bulk_normal: i32, bulk_irq: i32, hrtimer: u64, name: &'static [u8]) -> OtTest {
    OtTest {
        async_,
        mode: 0,
        objsz,
        duration,
        delay,
        bulk_normal,
        bulk_irq,
        hrtimer,
        name: name.as_ptr(),
        data: unsafe { core::mem::zeroed() },
    }
}

fn testcases() -> [OtTest; 10] {
    [
        testcase(0, NODE_COMPACT, 1000, 0, 1, 0, 0, b"sync: percpu objpool\0"),
        testcase(0, NODE_VMALLOC, 1000, 0, 1, 0, 0, b"sync: percpu objpool from vmalloc\0"),
        testcase(0, NODE_COMPACT, 1000, 0, 1, 1, 4, b"sync & hrtimer: percpu objpool\0"),
        testcase(0, NODE_VMALLOC, 1000, 0, 1, 1, 4, b"sync & hrtimer: percpu objpool from vmalloc\0"),
        testcase(0, NODE_COMPACT, 1000, 0, 16, 0, 0, b"sync overrun: percpu objpool\0"),
        testcase(0, NODE_VMALLOC, 1000, 0, 16, 0, 0, b"sync overrun: percpu objpool from vmalloc\0"),
        testcase(1, NODE_COMPACT, 1000, 100, 1, 0, 0, b"async: percpu objpool\0"),
        testcase(1, NODE_VMALLOC, 1000, 100, 1, 0, 0, b"async: percpu objpool from vmalloc\0"),
        testcase(1, NODE_COMPACT, 1000, 0, 4, 4, 4, b"async & hrtimer: percpu objpool\0"),
        testcase(1, NODE_VMALLOC, 1000, 0, 4, 4, 4, b"async & hrtimer: percpu objpool from vmalloc\0"),
    ]
}

// ---------- module entry — exact: run all cases then fail with -EAGAIN ----------

struct TestObjpoolModule;

impl kernel::Module for TestObjpoolModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        unsafe {
            let mut cases = testcases();
            for i in 0..cases.len() {
                let t = &raw mut cases[i];
                ot_init_data(&raw mut (*t).data);
                if (*t).async_ != 0 {
                    ot_start_async(t);
                } else {
                    ot_start_sync(t);
                }
            }

            pr_info!("\n");
            pr_info!("Summary of testcases:\n");
            for i in 0..cases.len() {
                let t = &raw const cases[i];
                let name = core::ffi::CStr::from_ptr((*t).name as *const i8);
                pr_info!(
                    "    duration: {}us \thits: {:>10} \tmiss: {:>10} \t{}\n",
                    (*t).data.duration,
                    (*t).data.objects.nhits,
                    (*t).data.objects.nmiss,
                    core::str::from_utf8_unchecked(name.to_bytes())
                );
            }
        }

        // upstream returns -EAGAIN: the module deliberately fails to load
        // after running all tests so it never stays resident.
        Err(kernel::error::Error::from_errno(-(bindings::EAGAIN as i32)))
    }
}

module! {
    type: TestObjpoolModule,
    name: "test_objpool",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Test module for lockless object pool",
    license: "GPL",
}
