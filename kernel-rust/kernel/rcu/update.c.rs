// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `kernel/rcu/update.c` including
//! its in-TU expansion of `kernel/rcu/tasks.h` (Tasks RCU implementation).
//!
//! Copyright IBM Corporation, 2001.  Authors: Dipankar Sarma, Manfred Spraul,
//! Paul E. McKenney and others (upstream attribution preserved).
//!
//! Config-verified compositions in this build (decoded against pristine update.o):
//! - CONFIG_TINY_RCU unset, CONFIG_TREE_RCU=y, CONFIG_TASKS_RCU_GENERIC=y,
//!   CONFIG_TASKS_RCU=y; TASKS_RUDE/TASKS_TRACE/PROVE_RCU/
//!   DEBUG_OBJECTS_RCU_HEAD/RCU_LAZY/TORTURE_TEST/DEBUG_LOCK_ALLOC unset.
//!   The rude and trace flavors, self tests, torture hooks and debugobjects
//!   evaporate.  rcu_test_sync_prims()/rcu_early_boot_tests() are empty;
//!   rcu_async_hurry()/rcu_async_relax() are bare endbr64+ret stubs.
//! - All rcu_segcblist operations are extern (compiled in rcu_segcblist_rust).
//! - CONFIG_NR_CPUS=2, HZ=250: DIV_ROUND_UP(HZ,4)=63, order_base_2(2)=1.
//! - CONFIG_PREEMPT_RT unset: schedule_timeout_idle() backoff composition.
//! - CONFIG_DEBUG_LIST=y: list insertion/removal validate through
//!   __list_add_valid_or_report/__list_del_entry_valid_or_report.
//!
//! Object-verified layouts:
//! - struct mutex here is the 0x18-byte first_waiter design (owner@0,
//!   wait_lock@8, osq@0xc, first_waiter@0x10) with all-zero static init.
//! - struct rcu_tasks (0x130): cbs_wait@0(8), cbs_gbl_lock@8(4),
//!   tasks_gp_mutex@0x10(0x18), gp_state@0x28, gp_sleep@0x2c, init_fract@0x30,
//!   gp_jiffies@0x38, gp_start@0x40, tasks_gp_seq@0x48, n_ipis@0x50,
//!   kthread_ptr@0x58, lazy_jiffies@0x60, gp_func@0x68, pregp_func@0x70,
//!   pertask_func@0x78, postscan_func@0x80, holdouts_func@0x88,
//!   postgp_func@0x90, call_func@0x98, wait_state@0xa0(u32), rtpcpu@0xa8,
//!   rtpcp_array@0xb0, percpu_enqueue_shift@0xb8, percpu_enqueue_lim@0xbc,
//!   percpu_dequeue_lim@0xc0, percpu_dequeue_gpseq@0xc8,
//!   barrier_q_mutex@0xd0(0x18), barrier_q_count@0xe8(4),
//!   barrier_q_completion@0xf0(0x20), barrier_q_seq@0x110,
//!   barrier_q_start@0x118, name@0x120, kname@0x128.
//! - struct rcu_tasks_percpu (0x160): cblist@0(0x78), lock@0x98,
//!   rtp_jiffies@0xa0, rtp_n_lock_retries@0xa8, lazy_timer@0xb0(0x28),
//!   urgent_gp@0xd8(u32), rtp_work@0xe0, rtp_irq_work@0x100,
//!   barrier_q_head@0x120, rtp_blkd_tasks@0x130, rtp_exit_list@0x140,
//!   cpu@0x150, index@0x154, rtpp@0x158.
//! - task_struct: task_cpu@0x14(i32), usage@0x28, idle bit 0x2 of byte@0x2c,
//!   on_rq byte@0x35, rcu_tasks_nvcsw@0x340, rcu_tasks_holdout byte@0x348,
//!   rcu_tasks_holdout_list@0x350, rcu_tasks_exit_cpu@0x360,
//!   rcu_tasks_exit_list@0x368, nvcsw@0x550.
//! - rcuwait: task@0.  completion: done@0(u32), swait lock@8, task_list@0x10.
//! - current is this_cpu_read(const_current_task); preempt count and
//!   cpu_number are banked per-cpu reads requiring the %gs: prefix.

#![allow(dead_code)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(static_mut_refs)]

use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

type GpFuncT = unsafe extern "C" fn(*mut c_void);
type SimpleFuncT = unsafe extern "C" fn(*mut c_void);
type PreTaskFuncT = unsafe extern "C" fn(*mut c_void, *mut c_void);
type HoldoutsFuncT = unsafe extern "C" fn(*mut c_void, bool, *mut bool);

unsafe extern "C" {
    // spinlocks / list validation
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> u64;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: u64);
    fn _raw_spin_trylock(lock: *mut c_void) -> c_int;
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;

    // scheduler / task
    fn schedule();
    fn schedule_timeout_idle(timeout: i64) -> i64;
    fn wake_up_process(p: *mut c_void) -> c_int;
    fn sched_show_task(t: *mut c_void);
    fn idle_task(cpu: c_int) -> *mut c_void;
    fn rcu_cpu_online(cpu: c_int) -> bool;
    fn rcu_cpu_beenfullyonline(cpu: c_int) -> bool;
    fn rcu_request_urgent_qs_task(t: *mut c_void);
    fn refcount_warn_saturate(refcnt: *mut c_void, kind: c_int);
    fn __put_task_struct_rcu_cb(t: *mut c_void);

    // completion / swait / rcuwait
    fn __init_swait_queue_head(q: *mut c_void, name: *mut c_void, key: *mut c_void);
    fn wait_for_completion(x: *mut c_void);
    fn wait_for_completion_state(x: *mut c_void, state: c_uint);
    fn complete(x: *mut c_void);
    fn rcuwait_wake_up(w: *mut c_void) -> c_int;

    // timers
    fn add_timer(timer: *mut c_void);
    fn mod_timer(timer: *mut c_void, expires: u64) -> c_int;
    fn timer_delete_sync(timer: *mut c_void) -> c_int;
    fn timer_init_key(timer: *mut c_void, func: *mut c_void, flags: c_uint, name: *mut c_void, key: *mut c_void);
    fn __msecs_to_jiffies(m: c_uint) -> u64;

    // workqueues / irq_work
    fn queue_work_on(cpu: c_int, wq: *mut c_void, work: *mut c_void) -> bool;
    fn irq_work_queue(work: *mut c_void) -> bool;

    // rcu core / segcblist
    fn synchronize_rcu();
    fn call_rcu(rhp: *mut c_void, func: unsafe extern "C" fn(*mut c_void));
    fn get_state_synchronize_rcu() -> u64;
    fn poll_state_synchronize_rcu(s: u64) -> bool;
    fn rcu_cblist_dequeue(rclp: *mut c_void) -> *mut c_void;
    fn rcu_segcblist_init(rsclp: *mut c_void);
    fn rcu_segcblist_enqueue(rsclp: *mut c_void, rhp: *mut c_void) -> bool;
    fn rcu_segcblist_entrain(rsclp: *mut c_void, rhp: *mut c_void) -> bool;
    fn rcu_segcblist_extract_done_cbs(rsclp: *mut c_void, rclp: *mut c_void);
    fn rcu_segcblist_add_len(rsclp: *mut c_void, len: i64);
    fn rcu_segcblist_pend_cbs(rsclp: *mut c_void) -> bool;
    fn rcu_segcblist_ready_cbs(rsclp: *mut c_void) -> bool;
    fn srcu_segcblist_accelerate(rsclp: *mut c_void, seq: u64) -> bool;
    fn srcu_segcblist_advance(rsclp: *mut c_void, seq: u64);

    // misc kernel services
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn _printk(fmt: *const u8, ...);
    fn kthread_create_on_node(threadfn: *mut c_void, data: *mut c_void, node: c_int, namefmt: *const u8, ...) -> *mut c_void;
    fn housekeeping_affine(task: *mut c_void, type_: c_int);
    fn kfree_rcu_scheduler_running();
    fn __kmalloc_noprof(size: u64, flags: c_uint) -> *mut c_void;
    fn kmem_dump_obj(obj: *mut c_void);
    fn __local_bh_enable_ip(ip: c_ulong, cnt: c_uint);
    fn preempt_schedule_thunk();

    #[link_name = "jiffies"]
    static JIFFIES_V: u64;
    #[link_name = "rcu_scheduler_active"]
    static RCU_SCHEDULER_ACTIVE: c_int;
    #[link_name = "rcu_normal"]
    static RCU_NORMAL: c_int;
    #[link_name = "rcu_expedited"]
    static RCU_EXPEDITED: c_int;
    #[link_name = "__cpu_possible_mask"]
    static CPU_POSSIBLE_MASK: c_ulong;
    #[link_name = "nr_cpu_ids"]
    static NR_CPU_IDS: c_uint;
    #[link_name = "__num_possible_cpus"]
    static NUM_POSSIBLE_CPUS: c_int;
    #[link_name = "__num_online_cpus"]
    static NUM_ONLINE_CPUS: c_int;
    #[link_name = "system_percpu_wq"]
    static SYSTEM_PERCPU_WQ: *mut c_void;
    #[link_name = "init_task"]
    static INIT_TASK: c_void;
    #[link_name = "__per_cpu_offset"]
    static PER_CPU_OFFSET_BASE: u64;

    // String/data labels materialized by the global_asm emission below.
    // (timer_list-rust pattern: extern statics satisfied by same-TU asm labels.)
    static fmts_gp_kthread: u8;         // "%s: %s(%d) since %lu ..."
    static fmt_alert_gp: u8;            // "%s%s Tasks%s RCU g%ld gp_start ..."
    static fmt_shift_lim: u8;           // "\tEnqueue shift %d limit %d ..."
    static fmt_cb_counts: u8;           // "\tCallback counts:"
    static fmt_cb_one: u8;              // " %d:%ld"
    static fmt_cb_dot: u8;              // ".\n"
    static fmt_cb_none: u8;             // " (none).\n"
    static fmt_barrier_seq: u8;         // "\tBarrier seq %lu start %lu count %d holdout CPUs "
    static fmt_pbl: u8;                 // " %*pbl.\n"
    static fmt_none_nobrace: u8;        // "(none).\n"
    static fmt_exit_stall: u8;          // "%s: %s grace period number %lu ... gp_state: %s ..."
    static fmt_exit_stuck: u8;          // "Please check any exiting tasks stuck ..."
    static fmt_stall_tasks: u8;         // "INFO: rcu_tasks detected stalls on tasks:\n"
    static fmt_holdout_detail: u8;      // "%p: %c%c nvcsw: %lu/%lu holdout: %d idle_cpu: %d/%d\n"
    static fmt_pre_stall: u8;           // "%s: %s grace period number %lu (since boot) is %lu jiffies old.\n"
    static fmt_andxwait: u8;            // "&x->wait"
    static fmt_start_switch: u8;        // "Starting switch %s to CPU-0 callback queuing.\n"
    static fmt_complete_switch: u8;     // "Completing switch %s to CPU-0 callback queuing.\n"
    static fmt_percpu_switch: u8;       // "Switching %s to per-CPU callback queuing.\n"
    static fmt_setting_shift: u8;       // "%s: Setting shift to %d and lim to %d ...\n"
    static fmt_no_exp_normal: u8;       // "\tNo expedited grace period (rcu_normal).\n"
    static fmt_no_exp_nab: u8;          // "\tNo expedited grace period (rcu_normal_after_boot).\n"
    static fmt_all_exp: u8;             // "\tAll grace periods are expedited (rcu_expedited).\n"
    static fmt_stall_supp: u8;          // "\tRCU CPU stall warnings suppressed ...\n"
    static fmt_stall_timeout: u8;       // "\tRCU CPU stall warnings timeout set to %d ...\n"
    static fmt_task_stall_timeout: u8;  // "\tTasks-RCU CPU stall warnings timeout set to %d ...\n"
    static fmt_info_mult_clamped: u8;   // "\tTasks-RCU CPU stall info multiplier clamped to %d ...\n"
    static fmt_trampoline_enabled: u8;  // "\tTrampoline variant of Tasks RCU enabled.\n"
    static fmt_sync_too_soon: u8;       // "synchronize_%s() called too soon"
    static fmt_kthread_name: u8;        // "%s_kthread"
    static fmt_could_not_start: u8;     // hmm placeholder — resolved in emission
    static str_qqq: u8;                 // "???"
    static str_dotk: u8;                // ".k"
    static str_dotC: u8;                // ".C"
    static str_dotu: u8;                // ".u"
    static str_dotU: u8;                // ".U"
    static str_dotP: u8;                // ".P"
    static str_dotI: u8;                // ".I"
    static funcname_wait_gp: u8;        // "rcu_tasks_wait_gp" (in .rodata)
    static funcname_exit_stall: u8;     // "tasks_rcu_exit_stall" (in .rodata)

    // data-section variables materialized by the global_asm emission below.
    static rcu_tasks: c_void;           // struct rcu_tasks in .data
    static rcu_tasks_lazy_ms: c_int;    // .data+0
    static tasks_rcu_exit_stall_timer: c_void; // timer in .data
    static rcu_expedited_nesting: c_int; // .data+0x188
    static rcu_tasks__percpu: c_void;   // percpu base (use per_cpu_offset)
    static rcu_task_lazy_lim: c_int;
    static rcu_task_collapse_lim: c_int;
    static rcu_task_contend_lim: c_int;
    static rcu_task_enqueue_lim: c_int;
    static rcu_task_stall_info_mult: c_int;
    static rcu_task_stall_info: c_int;
    static rcu_task_stall_timeout: c_int;
    static rcu_cpu_stall_timeout: c_int;
    static rcu_exp_cpu_stall_timeout: c_int;
    static rcu_cpu_stall_cputime: c_int;
    static rcu_cpu_stall_ftrace_dump: c_int;
    static rcu_exp_stall_task_details: bool;
    static rcu_boot_ended: bool;
    static rcu_normal_after_boot: c_int;
    static rcu_task_cb_adjust: bool;
    static rcu_task_cpu_ids: c_int;
}

// exported variables live in .data..read_mostly, emitted by asm with .globl.
// (rcu_cpu_stall_notifiers, rcu_cpu_stall_suppress, rcu_cpu_stall_suppress_at_boot)
unsafe extern "C" {
    #[link_name = "rcu_cpu_stall_notifiers"]
    static RCU_CPU_STALL_NOTIFIERS: c_int;
    #[link_name = "rcu_cpu_stall_suppress"]
    static RCU_CPU_STALL_SUPPRESS: c_int;
    #[link_name = "rcu_cpu_stall_suppress_at_boot"]
    static RCU_CPU_STALL_SUPPRESS_AT_BOOT: c_int;
}

// ---------------------------------------------------------------------------
// per-cpu and primitive compositions (rstat/mutex established patterns)
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
unsafe fn preempt_enable() {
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

#[inline(always)]
unsafe fn read_this_cpu_off() -> u64 {
    let v: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {0}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v
}

#[inline(always)]
unsafe fn smp_processor_id_c() -> c_int {
    let v: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {0:e}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v as c_int
}

#[inline(always)]
unsafe fn current_task() -> *mut c_void {
    let v: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {0}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v as *mut c_void
}

#[inline(always)]
unsafe fn local_irq_save() -> u64 {
    let flags: u64;
    unsafe {
        core::arch::asm!(
            "pushfq",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(nostack),
        );
    }
    flags
}

#[inline(always)]
unsafe fn local_irq_restore(flags: u64) {
    unsafe {
        core::arch::asm!(
            "push {0}",
            "popfq",
            in(reg) flags,
            options(nostack),
        );
    }
}

#[inline(always)]
unsafe fn local_irq_disable() {
    unsafe {
        core::arch::asm!("cli", options(att_syntax, nostack));
    }
}

#[inline(always)]
unsafe fn local_irq_enable() {
    unsafe {
        core::arch::asm!("sti", options(att_syntax, nostack));
    }
}

#[inline(always)]
fn smp_mb() {
    unsafe {
        core::arch::asm!("lock addq $0, -4(%rsp)", options(att_syntax, nostack, preserves_flags));
    }
}

#[inline(always)]
unsafe fn jiffies() -> u64 {
    (&JIFFIES_V as *const u64).read_volatile()
}

#[inline(always)]
unsafe fn read_u64(p: *const c_void) -> u64 {
    (p as *const u64).read_volatile()
}

#[inline(always)]
unsafe fn write_u64(p: *mut c_void, v: u64) {
    (p as *mut u64).write_volatile(v)
}

#[inline(always)]
unsafe fn read_i32(p: *const c_void) -> i32 {
    (p as *const i32).read_volatile()
}

#[inline(always)]
unsafe fn write_i32(p: *mut c_void, v: i32) {
    (p as *mut i32).write_volatile(v)
}

#[inline(always)]
unsafe fn read_u32(p: *const c_void) -> u32 {
    (p as *const u32).read_volatile()
}

#[inline(always)]
unsafe fn write_u32(p: *mut c_void, v: u32) {
    (p as *mut u32).write_volatile(v)
}

#[inline(always)]
unsafe fn read_u8(p: *const c_void) -> u8 {
    (p as *const u8).read_volatile()
}

#[inline(always)]
unsafe fn write_u8(p: *mut c_void, v: u8) {
    (p as *mut u8).write_volatile(v)
}

#[inline(always)]
unsafe fn read_ptr(p: *const c_void) -> *mut c_void {
    (p as *const *mut c_void).read_volatile()
}

#[inline(always)]
unsafe fn write_ptr(p: *mut c_void, v: *mut c_void) {
    (p as *mut *mut c_void).write_volatile(v)
}

#[inline(always)]
fn smp_load_acquire_ptr(p: *const c_void) -> *mut c_void {
    unsafe { (p as *const *mut c_void).read_volatile() }
}

#[inline(always)]
unsafe fn smp_store_release_ptr(p: *mut c_void, v: *mut c_void) {
    (p as *mut *mut c_void).write_volatile(v);
    core::hint::black_box(());
}

#[inline(always)]
unsafe fn smp_load_acquire_i32(p: *const c_void) -> i32 {
    (p as *const i32).read_volatile()
}

#[inline(always)]
unsafe fn smp_store_release_i32(p: *mut c_void, v: i32) {
    (p as *mut i32).write_volatile(v);
    core::hint::black_box(());
}

/// smp_load_acquire (u64) — plain mov on x86 with compiler barrier.
#[inline(always)]
unsafe fn smp_load_acquire_u64(p: *const c_void) -> u64 {
    let v = (p as *const u64).read_volatile();
    core::hint::black_box(v)
}

#[inline(always)]
unsafe fn smp_store_release_u64(p: *mut c_void, v: u64) {
    (p as *mut u64).write_volatile(v);
    core::hint::black_box(());
}

// rcu_seq compositions (kernel/rcu/rcu.h lines 103-170, RCU_SEQ_CTR_SHIFT=2,
// RCU_SEQ_STATE_MASK=3): counter snapshots in upper bits, state in low 2 bits.
const RCU_SEQ_CTR_SHIFT: u64 = 2;
const RCU_SEQ_STATE_MASK: u64 = (1 << RCU_SEQ_CTR_SHIFT) - 1;

#[inline(always)]
unsafe fn rcu_seq_start(sp: *mut c_void) {
    let cur = read_u64(sp).wrapping_add(1);
    write_u64(sp, cur);
    smp_mb();
    // warn-if state!=1 composition evaporates without lockdep in pristine.
}

#[inline(always)]
unsafe fn rcu_seq_endval(sp: *mut c_void) -> u64 {
    (read_u64(sp) | RCU_SEQ_STATE_MASK).wrapping_add(1)
}

#[inline(always)]
unsafe fn rcu_seq_end(sp: *mut c_void) {
    smp_mb();
    let endv = rcu_seq_endval(sp);
    write_u64(sp, endv);
}

#[inline(always)]
unsafe fn rcu_seq_snap(sp: *mut c_void) -> u64 {
    let v = read_u64(sp)
        .wrapping_add(2 * RCU_SEQ_STATE_MASK + 1)
        & !RCU_SEQ_STATE_MASK;
    smp_mb();
    v
}

#[inline(always)]
unsafe fn rcu_seq_current(sp: *mut c_void) -> u64 {
    read_u64(sp)
}

#[inline(always)]
unsafe fn rcu_seq_done(sp: *mut c_void, s: u64) -> bool {
    // ULONG_CMP_GE(READ_ONCE(*sp), s): signed-wraparound (long)(*sp - s) >= 0.
    (read_u64(sp).wrapping_sub(s) as i64) >= 0
}

// exact kernel: rcu_seq_done uses `(s - rcu_seq_ctr) >= 0` in unsigned long
// wraparound semantics — reconstructed below in the gp wait paths.

/// atomic_t read.
#[inline(always)]
unsafe fn atomic_read(p: *const c_void) -> i32 {
    (p as *const i32).read_volatile()
}

/// atomic_inc — lock incl composition.
#[inline(always)]
unsafe fn atomic_inc(p: *mut c_void) {
    unsafe {
        core::arch::asm!(
            "lock incl ({0})",
            in(reg) p,
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
unsafe fn atomic_dec(p: *mut c_void) {
    unsafe {
        core::arch::asm!(
            "lock decl ({0})",
            in(reg) p,
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
unsafe fn atomic_inc_return(p: *mut c_void) -> i32 {
    let v: i32;
    unsafe {
        core::arch::asm!(
            "movl $1, {v:e}",
            "lock xaddl {v:e}, ({p})",
            "incl {v:e}",
            p = in(reg) p,
            v = out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v
}

#[inline(always)]
unsafe fn atomic_dec_and_test(p: *mut c_void) -> bool {
    let c: u8;
    unsafe {
        core::arch::asm!(
            "lock decl ({p})",
            "sete {c}",
            p = in(reg) p,
            c = out(reg_byte) c,
            options(att_syntax, nostack),
        );
    }
    c != 0
}

#[inline(always)]
unsafe fn atomic_sub_and_test(n: i32, p: *mut c_void) -> bool {
    let c: u8;
    unsafe {
        core::arch::asm!(
            "lock subl {n:e}, ({p})",
            "sete {c}",
            p = in(reg) p,
            n = in(reg) n,
            c = out(reg_byte) c,
            options(att_syntax, nostack),
        );
    }
    c != 0
}

#[inline(always)]
unsafe fn atomic_set(p: *mut c_void, v: i32) {
    (p as *mut i32).write_volatile(v)
}

/// set_current_state() — xchg composition on task+0x18.
#[inline(always)]
unsafe fn set_current_state(state: u64) {
    let cur = current_task();
    core::arch::asm!(
        "xchgq {s}, 0x18({t})",
        s = inout(reg) state => _,
        t = in(reg) cur,
        options(att_syntax, nostack),
    );
}

/// __set_current_state() — plain store composition.
#[inline(always)]
unsafe fn __set_current_state(state: u64) {
    let cur = current_task();
    write_u64(cur.add(0x18), state);
}

const TASK_UNINTERRUPTIBLE: u64 = 2;
const TASK_IDLE: u64 = 0x402;
const TASK_RUNNING: u64 = 0;

/// time_after(a,b) — signed wraparound: (long)((b)-(a)) < 0.
#[inline(always)]
fn time_after(a: u64, b: u64) -> bool {
    (b.wrapping_sub(a) as i64) < 0
}

#[inline(always)]
fn time_before(a: u64, b: u64) -> bool {
    (a.wrapping_sub(b) as i64) < 0
}

// ---------------------------------------------------------------------------
// Data emission.  Every contractual data section is emitted here in exact
// pristine byte order; rust code references the labels through the extern
// statics above.  Local-function pointers funnel through .text/.init.text
// trampoline thunks so the data relocations keep the pristine
// section+offset form against local symbols.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    r#"
// ---- trampoline thunks (local symbols -> section+offset data relocs) -------
    .pushsection .text, "ax", @progbits
    .type rcu_tasks_wait_gp_thunk, @function
rcu_tasks_wait_gp_thunk:
    endbr64
    jmp rcu_tasks_wait_gp_impl
    .size rcu_tasks_wait_gp_thunk, . - rcu_tasks_wait_gp_thunk

    .type call_rcu_tasks_iw_wakeup_thunk, @function
call_rcu_tasks_iw_wakeup_thunk:
    endbr64
    jmp call_rcu_tasks_iw_wakeup_impl
    .size call_rcu_tasks_iw_wakeup_thunk, . - call_rcu_tasks_iw_wakeup_thunk

    .type tasks_rcu_exit_stall_thunk, @function
tasks_rcu_exit_stall_thunk:
    endbr64
    jmp tasks_rcu_exit_stall_impl
    .size tasks_rcu_exit_stall_thunk, . - tasks_rcu_exit_stall_thunk
    .popsection

    .pushsection .init.text, "ax", @progbits
    .type rcu_set_runtime_mode_thunk, @function
rcu_set_runtime_mode_thunk:
    endbr64
    jmp rcu_set_runtime_mode_impl
    .size rcu_set_runtime_mode_thunk, . - rcu_set_runtime_mode_thunk

    .type rcu_init_tasks_generic_thunk, @function
rcu_init_tasks_generic_thunk:
    endbr64
    jmp rcu_init_tasks_generic_impl
    .size rcu_init_tasks_generic_thunk, . - rcu_init_tasks_generic_thunk
    .popsection

// ---- .rodata.str1.1: exact pristine string order ----------------------------
    .pushsection .rodata.str1.1, "aMS", @progbits, 1
str_qqq:
    .asciz "???"
fmts_gp_kthread:
    .byte 1
    .asciz "6%s: %s(%d) since %lu g:%lu i:%lu %c%c%c%c%c l:%lu %s\n"
    .byte 0
str_dotP:
    .asciz ".P"
str_dotu:
    .asciz ".u"
str_dotU:
    .asciz ".U"
str_dotC:
    .asciz ".C"
str_dotk:
    .asciz ".k"
fmt_alert_gp:
    .byte 1
    .asciz "1%s%s Tasks%s RCU g%ld gp_start %lu gp_jiffies %lu gp_state %d (%s).\n"
fmt_shift_lim:
    .byte 1
    .asciz "1\tEnqueue shift %d limit %d Dequeue limit %d gpseq %lu.\n"
fmt_cb_counts:
    .byte 1
    .asciz "1\tCallback counts:"
fmt_cb_one:
    .byte 1
    .asciz "c %d:%ld"
fmt_cb_dot:
    .byte 1
    .asciz "c.\n"
fmt_cb_none:
    .byte 1
    .asciz "c (none).\n"
fmt_barrier_seq:
    .byte 1
    .asciz "1\tBarrier seq %lu start %lu count %d holdout CPUs "
fmt_pbl:
    .byte 1
    .asciz "c %*pbl.\n"
fmt_none_nobrace:
    .byte 1
    .asciz "c(none).\n"
fmt_exit_stall:
    .byte 1
    .asciz "6%s: %s grace period number %lu (since boot) gp_state: %s is %lu jiffies old.\n"
fmt_exit_stuck:
    .byte 1
    .asciz "6Please check any exiting tasks stuck between calls to exit_tasks_rcu_start() and exit_tasks_rcu_finish()\n"
fmt_stall_tasks:
    .byte 1
    .asciz "3INFO: rcu_tasks detected stalls on tasks:\n"
fmt_holdout_detail:
    .byte 1
    .asciz "1%p: %c%c nvcsw: %lu/%lu holdout: %d idle_cpu: %d/%d\n"
str_dotI:
    .asciz ".I"
fmt_kthread_name:
    .asciz "%s_kthread"
fmt_pre_stall:
    .byte 1
    .asciz "6%s: %s grace period number %lu (since boot) is %lu jiffies old.\n"
fmt_andxwait:
    .asciz "&x->wait"
fmt_start_switch:
    .byte 1
    .asciz "6Starting switch %s to CPU-0 callback queuing.\n"
fmt_complete_switch:
    .byte 1
    .asciz "6Completing switch %s to CPU-0 callback queuing.\n"
fmt_percpu_switch:
    .byte 1
    .asciz "6Switching %s to per-CPU callback queuing.\n"
fmt_setting_shift:
    .byte 1
    .asciz "6%s: Setting shift to %d and lim to %d rcu_task_cb_adjust=%d rcu_task_cpu_ids=%d.\n"
fmt_no_exp_normal:
    .byte 1
    .asciz "6\tNo expedited grace period (rcu_normal).\n"
fmt_no_exp_nab:
    .byte 1
    .asciz "6\tNo expedited grace period (rcu_normal_after_boot).\n"
fmt_all_exp:
    .byte 1
    .asciz "6\tAll grace periods are expedited (rcu_expedited).\n"
fmt_stall_supp:
    .byte 1
    .asciz "6\tRCU CPU stall warnings suppressed (rcu_cpu_stall_suppress).\n"
fmt_stall_timeout:
    .byte 1
    .asciz "6\tRCU CPU stall warnings timeout set to %d (rcu_cpu_stall_timeout).\n"
fmt_task_stall_timeout:
    .byte 1
    .asciz "6\tTasks-RCU CPU stall warnings timeout set to %d (rcu_task_stall_timeout).\n"
fmt_info_mult_clamped:
    .byte 1
    .asciz "6\tTasks-RCU CPU stall info multiplier clamped to %d (rcu_task_stall_info_mult).\n"
fmt_trampoline_enabled:
    .byte 1
    .asciz "6\tTrampoline variant of Tasks RCU enabled.\n"
str_rcu_tasks_name:
    .asciz "RCU Tasks"
str_rcu_tasks_kname:
    .asciz "rcu_tasks"
str_rtgs_init:
    .asciz "RTGS_INIT"
str_rtgs_wait_wait_cbs:
    .asciz "RTGS_WAIT_WAIT_CBS"
str_rtgs_wait_gp:
    .asciz "RTGS_WAIT_GP"
str_rtgs_pre_wait_gp:
    .asciz "RTGS_PRE_WAIT_GP"
str_rtgs_scan_tasklist:
    .asciz "RTGS_SCAN_TASKLIST"
str_rtgs_post_scan_tasklist:
    .asciz "RTGS_POST_SCAN_TASKLIST"
str_rtgs_wait_scan_holdouts:
    .asciz "RTGS_WAIT_SCAN_HOLDOUTS"
str_rtgs_scan_holdouts:
    .asciz "RTGS_SCAN_HOLDOUTS"
str_rtgs_post_gp:
    .asciz "RTGS_POST_GP"
str_rtgs_wait_readers:
    .asciz "RTGS_WAIT_READERS"
str_rtgs_invoke_cbs:
    .asciz "RTGS_INVOKE_CBS"
str_rtgs_wait_cbs:
    .asciz "RTGS_WAIT_CBS"
    .popsection
"#
);


core::arch::global_asm!(
    r#"// ---- .rodata: __func__ names, param strings, state-name array ---------------
    .pushsection .rodata, "a", @progbits
funcname_exit_stall:
    .asciz "tasks_rcu_exit_stall"
    .zero 11
funcname_wait_gp:
    .asciz "rcu_tasks_wait_gp"
    .zero 14
pstr_lazy_ms:
    .asciz "rcupdate.rcu_tasks_lazy_ms"
    .zero 5
    # rcu_tasks_gp_state_names[12]
state_names_array_anchor:
    .quad str_rtgs_init
    .quad str_rtgs_wait_wait_cbs
    .quad str_rtgs_wait_gp
    .quad str_rtgs_pre_wait_gp
    .quad str_rtgs_scan_tasklist
    .quad str_rtgs_post_scan_tasklist
    .quad str_rtgs_wait_scan_holdouts
    .quad str_rtgs_scan_holdouts
    .quad str_rtgs_post_gp
    .quad str_rtgs_wait_readers
    .quad str_rtgs_invoke_cbs
    .quad str_rtgs_wait_cbs
pstr_lazy_lim:
    .asciz "rcupdate.rcu_task_lazy_lim"
    .zero 5
pstr_collapse_lim:
    .asciz "rcupdate.rcu_task_collapse_lim"
    .zero 1
pstr_contend_lim:
    .asciz "rcupdate.rcu_task_contend_lim"
    .zero 2
pstr_enqueue_lim:
    .asciz "rcupdate.rcu_task_enqueue_lim"
    .zero 2
pstr_info_mult:
    .asciz "rcupdate.rcu_task_stall_info_mult"
    .zero 14
pstr_info:
    .asciz "rcupdate.rcu_task_stall_info"
    .zero 19
pstr_stall_timeout:
    .asciz "rcupdate.rcu_task_stall_timeout"
pstr_suppress_at_boot:
    .asciz "rcupdate.rcu_cpu_stall_suppress_at_boot"
    .zero 24
pstr_exp_stall_task_details:
    .asciz "rcupdate.rcu_exp_stall_task_details"
    .zero 12
pstr_cputime:
    .asciz "rcupdate.rcu_cpu_stall_cputime"
    .zero 17
pstr_exp_timeout:
    .asciz "rcupdate.rcu_exp_cpu_stall_timeout"
    .zero 13
pstr_timeout:
    .asciz "rcupdate.rcu_cpu_stall_timeout"
    .zero 17
pstr_suppress:
    .asciz "rcupdate.rcu_cpu_stall_suppress"
pstr_ftrace:
    .asciz "rcupdate.rcu_cpu_stall_ftrace_dump"
    .zero 13
pstr_normal_after_boot:
    .asciz "rcupdate.rcu_normal_after_boot"
    .zero 1
pstr_normal:
    .asciz "rcupdate.rcu_normal"
    .zero 12
pstr_expedited:
    .asciz "rcupdate.rcu_expedited"
    .popsection

// ---- __param: 18 x 0x28 kernel_param records --------------------------------
    .pushsection __param, "a", @progbits
    .balign 8
    .quad pstr_lazy_ms
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_tasks_lazy_ms
    .quad pstr_lazy_lim
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_task_lazy_lim
    .quad pstr_collapse_lim
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_task_collapse_lim
    .quad pstr_contend_lim
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_task_contend_lim
    .quad pstr_enqueue_lim
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_task_enqueue_lim
    .quad pstr_info_mult
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_task_stall_info_mult
    .quad pstr_info
    .quad 0
    .quad param_ops_int
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_task_stall_info
    .quad pstr_stall_timeout
    .quad 0
    .quad param_ops_int
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_task_stall_timeout
    .quad pstr_suppress_at_boot
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_cpu_stall_suppress_at_boot
    .quad pstr_exp_stall_task_details
    .quad 0
    .quad param_ops_bool
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_exp_stall_task_details
    .quad pstr_cputime
    .quad 0
    .quad param_ops_int
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_cpu_stall_cputime
    .quad pstr_exp_timeout
    .quad 0
    .quad param_ops_int
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_exp_cpu_stall_timeout
    .quad pstr_timeout
    .quad 0
    .quad param_ops_int
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_cpu_stall_timeout
    .quad pstr_suppress
    .quad 0
    .quad param_ops_int
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_cpu_stall_suppress
    .quad pstr_ftrace
    .quad 0
    .quad param_ops_int
    .short 420
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_cpu_stall_ftrace_dump
    .quad pstr_normal_after_boot
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_normal_after_boot
    .quad pstr_normal
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_normal
    .quad pstr_expedited
    .quad 0
    .quad param_ops_int
    .short 292
    .byte 255
    .byte 0
    .zero 4
    .quad rcu_expedited
    .popsection// ---- .data: lazy_ms, rcu_tasks, exit-stall timer, expedited_nesting ---------
    .pushsection .data, "aw", @progbits
    .balign 32
rcu_tasks_lazy_ms:
    .long -1
    .zero 28
rcu_tasks:
    .zero 0x60                    // cbs_wait..n_ipis
    .quad 63                      // +0x60 lazy_jiffies = DIV_ROUND_UP(250,4)
    .quad rcu_tasks_wait_gp_thunk // +0x68 gp_func
    .zero 0x28                    // +0x70..+0x97 pregp..postgp (runtime-set)
    .quad call_rcu_tasks          // +0x98 call_func
    .long 2                       // +0xa0 wait_state = TASK_UNINTERRUPTIBLE
    .zero 4
    .quad rcu_tasks__percpu       // +0xa8 rtpcpu
    .quad 0                       // +0xb0 rtpcp_array
    .long 1                       // +0xb8 percpu_enqueue_shift = order_base_2(2)
    .long 1                       // +0xbc percpu_enqueue_lim
    .long 1                       // +0xc0 percpu_dequeue_lim
    .zero 4
    .quad 0                       // +0xc8 percpu_dequeue_gpseq
    .zero 0x18                    // +0xd0 barrier_q_mutex
    .long 0                       // +0xe8 barrier_q_count
    .zero 4
    .zero 0x20                    // +0xf0 barrier_q_completion
    .quad -200                    // +0x110 barrier_q_seq = (0-50)<<2
    .quad 0                       // +0x118 barrier_q_start
    .quad str_rcu_tasks_name      // +0x120 name = "RCU Tasks"
    .quad str_rcu_tasks_kname     // +0x128 kname = "rcu_tasks"
    .balign 32
tasks_rcu_exit_stall_timer:
    .quad 0xdead000000000300      // +0x160 entry static-init pattern
    .zero 0x10
    .quad tasks_rcu_exit_stall_thunk // +0x178 function
    .zero 8
rcu_expedited_nesting:
    .long 1                       // +0x188
    .popsection

// ---- .bss -------------------------------------------------------------------
    .pushsection .bss, "aw", @nobits
    .balign 4
rcu_task_cpu_ids:
    .zero 4                       // +0
rcu_task_cb_adjust:
    .zero 1                       // +4
    .zero 3
rcu_normal_after_boot:
    .zero 4                       // +8
    .popsection

// ---- .data..percpu ------------------------------------------------------------
    .pushsection .data..percpu, "aw", @progbits
    .balign 32
rcu_tasks__percpu:
    .zero 0x108
    .quad 8                       // +0x108 irq_work static-init word
    .quad call_rcu_tasks_iw_wakeup_thunk // +0x110 irq func
    .zero 0x48                    // to +0x160
    .popsection

// ---- .data..read_mostly -------------------------------------------------------
    .pushsection .data..read_mostly, "aw", @progbits
    .balign 4
rcu_task_lazy_lim:
    .long 32                      // +0x0
rcu_task_collapse_lim:
    .long 10                      // +0x4
rcu_task_contend_lim:
    .long 100                     // +0x8
rcu_task_enqueue_lim:
    .long -1                      // +0xc
rcu_task_stall_info_mult:
    .long 3                       // +0x10
rcu_task_stall_info:
    .long 2500                    // +0x14 = HZ*10
rcu_task_stall_timeout:
    .long 150000                  // +0x18 = HZ*600
    .globl rcu_cpu_stall_notifiers
rcu_cpu_stall_notifiers:
    .long 0                       // +0x1c
    .globl rcu_cpu_stall_suppress_at_boot
rcu_cpu_stall_suppress_at_boot:
    .long 0                       // +0x20
    .globl rcu_cpu_stall_cputime
rcu_cpu_stall_cputime:
    .long 0                       // +0x24
    .globl rcu_cpu_stall_timeout
rcu_cpu_stall_timeout:
    .long 21                      // +0x28 = CONFIG_RCU_CPU_STALL_TIMEOUT
    .globl rcu_exp_cpu_stall_timeout
rcu_exp_cpu_stall_timeout:
    .long 0                       // +0x2c
    .globl rcu_cpu_stall_suppress
rcu_cpu_stall_suppress:
    .long 0                       // +0x30
    .globl rcu_cpu_stall_ftrace_dump
rcu_cpu_stall_ftrace_dump:
    .long 0                       // +0x34
rcu_boot_ended:
    .byte 0                       // +0x38
    .globl rcu_exp_stall_task_details
rcu_exp_stall_task_details:
    .byte 0                       // +0x39
    .popsection// ---- .modinfo -----------------------------------------------------------------
    .pushsection .modinfo, "a", @progbits
    .asciz "update.parmtype=rcu_tasks_lazy_ms:int"
    .asciz "update.parmtype=rcu_task_lazy_lim:int"
    .asciz "update.parmtype=rcu_task_collapse_lim:int"
    .asciz "update.parmtype=rcu_task_contend_lim:int"
    .asciz "update.parmtype=rcu_task_enqueue_lim:int"
    .asciz "update.parmtype=rcu_task_stall_info_mult:int"
    .asciz "update.parmtype=rcu_task_stall_info:int"
    .asciz "update.parmtype=rcu_task_stall_timeout:int"
    .asciz "update.parmtype=rcu_cpu_stall_suppress_at_boot:int"
    .asciz "update.parmtype=rcu_exp_stall_task_details:bool"
    .asciz "update.parmtype=rcu_cpu_stall_cputime:int"
    .asciz "update.parmtype=rcu_exp_cpu_stall_timeout:int"
    .asciz "update.parmtype=rcu_cpu_stall_timeout:int"
    .asciz "update.parmtype=rcu_cpu_stall_suppress:int"
    .asciz "update.parmtype=rcu_cpu_stall_ftrace_dump:int"
    .asciz "update.parmtype=rcu_normal_after_boot:int"
    .asciz "update.parmtype=rcu_normal:int"
    .asciz "update.parmtype=rcu_expedited:int"
    .popsection

// ---- .export_symbol: 23 GPL records in pristine order -------------------------
    .pushsection .export_symbol, "a", @progbits
    .balign 8
    __export_symbol_rcu_gp_is_normal:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_gp_is_normal
    __export_symbol_rcu_async_should_hurry:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_async_should_hurry
    __export_symbol_rcu_async_hurry:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_async_hurry
    __export_symbol_rcu_async_relax:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_async_relax
    __export_symbol_rcu_gp_is_expedited:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_gp_is_expedited
    __export_symbol_rcu_expedite_gp:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_expedite_gp
    __export_symbol_rcu_unexpedite_gp:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_unexpedite_gp
    __export_symbol_rcu_inkernel_boot_has_ended:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_inkernel_boot_has_ended
    __export_symbol_wakeme_after_rcu:
    .ascii "GPL\0"
    .zero 4
    .quad wakeme_after_rcu
    __export_symbol___wait_rcu_gp:
    .ascii "GPL\0"
    .zero 4
    .quad __wait_rcu_gp
    __export_symbol_finish_rcuwait:
    .ascii "GPL\0"
    .zero 4
    .quad finish_rcuwait
    __export_symbol_do_trace_rcu_torture_read:
    .ascii "GPL\0"
    .zero 4
    .quad do_trace_rcu_torture_read
    __export_symbol_rcu_cpu_stall_notifiers:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_cpu_stall_notifiers
    __export_symbol_rcu_cpu_stall_suppress:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_cpu_stall_suppress
    __export_symbol_rcu_cpu_stall_suppress_at_boot:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_cpu_stall_suppress_at_boot
    __export_symbol_get_completed_synchronize_rcu:
    .ascii "GPL\0"
    .zero 4
    .quad get_completed_synchronize_rcu
    __export_symbol_call_rcu_tasks:
    .ascii "GPL\0"
    .zero 4
    .quad call_rcu_tasks
    __export_symbol_synchronize_rcu_tasks:
    .ascii "GPL\0"
    .zero 4
    .quad synchronize_rcu_tasks
    __export_symbol_rcu_barrier_tasks:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_barrier_tasks
    __export_symbol_show_rcu_tasks_classic_gp_kthread:
    .ascii "GPL\0"
    .zero 4
    .quad show_rcu_tasks_classic_gp_kthread
    __export_symbol_rcu_tasks_torture_stats_print:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_tasks_torture_stats_print
    __export_symbol_get_rcu_tasks_gp_kthread:
    .ascii "GPL\0"
    .zero 4
    .quad get_rcu_tasks_gp_kthread
    __export_symbol_rcu_tasks_get_gp_data:
    .ascii "GPL\0"
    .zero 4
    .quad rcu_tasks_get_gp_data
    .popsection

// ---- .discard.addressable: 25 reverse-order entries ---------------------------
    .pushsection .discard.addressable, "a", @progbits
    .balign 8
    .quad rcu_init_tasks_generic_thunk
    .quad rcu_tasks_get_gp_data
    .quad get_rcu_tasks_gp_kthread
    .quad rcu_tasks_torture_stats_print
    .quad show_rcu_tasks_classic_gp_kthread
    .quad rcu_barrier_tasks
    .quad synchronize_rcu_tasks
    .quad call_rcu_tasks
    .quad get_completed_synchronize_rcu
    .quad rcu_cpu_stall_suppress_at_boot
    .quad rcu_cpu_stall_suppress
    .quad rcu_cpu_stall_notifiers
    .quad do_trace_rcu_torture_read
    .quad finish_rcuwait
    .quad __wait_rcu_gp
    .quad wakeme_after_rcu
    .quad rcu_set_runtime_mode_thunk
    .quad rcu_inkernel_boot_has_ended
    .quad rcu_unexpedite_gp
    .quad rcu_expedite_gp
    .quad rcu_gp_is_expedited
    .quad rcu_async_relax
    .quad rcu_async_hurry
    .quad rcu_async_should_hurry
    .quad rcu_gp_is_normal
    .popsection

// ---- .initcall1.init: two PC32-relative initcall entries ----------------------
    .pushsection .initcall1.init, "a", @progbits
    .long rcu_set_runtime_mode_thunk - .
    .long rcu_init_tasks_generic_thunk - .
    .popsection
"#
);

// ---------------------------------------------------------------------------
// rcu_tasks field offsets and rcu_tasks_percpu offsets.
// ---------------------------------------------------------------------------

const RTP_TASKS_GP_MUTEX: usize = 0x10;
const RTP_GP_STATE: usize = 0x28;
const RTP_GP_SLEEP: usize = 0x2c;
const RTP_INIT_FRACT: usize = 0x30;
const RTP_GP_JIFFIES: usize = 0x38;
const RTP_GP_START: usize = 0x40;
const RTP_TASKS_GP_SEQ: usize = 0x48;
const RTP_N_IPIS: usize = 0x50;
const RTP_KTHREAD_PTR: usize = 0x58;
const RTP_LAZY_JIFFIES: usize = 0x60;
const RTP_GP_FUNC: usize = 0x68;
const RTP_PREGP_FUNC: usize = 0x70;
const RTP_PERTASK_FUNC: usize = 0x78;
const RTP_POSTSCAN_FUNC: usize = 0x80;
const RTP_HOLDOUTS_FUNC: usize = 0x88;
const RTP_POSTGP_FUNC: usize = 0x90;
const RTP_CALL_FUNC: usize = 0x98;
const RTP_WAIT_STATE: usize = 0xa0;
const RTP_RTPCPU: usize = 0xa8;
const RTP_RTPCP_ARRAY: usize = 0xb0;
const RTP_ENQUEUE_SHIFT: usize = 0xb8;
const RTP_ENQUEUE_LIM: usize = 0xbc;
const RTP_DEQUEUE_LIM: usize = 0xc0;
const RTP_DEQUEUE_GPSEQ: usize = 0xc8;
const RTP_BARRIER_Q_MUTEX: usize = 0xd0;
const RTP_BARRIER_Q_COUNT: usize = 0xe8;
const RTP_BARRIER_Q_COMPLETION: usize = 0xf0;
const RTP_BARRIER_Q_SEQ: usize = 0x110;
const RTP_BARRIER_Q_START: usize = 0x118;
const RTP_NAME: usize = 0x120;
const RTP_KNAME: usize = 0x128;

const PCPU_CBLIST: usize = 0x0;
const PCPU_LOCK: usize = 0x98;
const PCPU_RTP_JIFFIES: usize = 0xa0;
const PCPU_N_LOCK_RETRIES: usize = 0xa8;
const PCPU_LAZY_TIMER: usize = 0xb0;
const PCPU_URGENT_GP: usize = 0xd8;
const PCPU_RTP_WORK: usize = 0xe0;
const PCPU_RTP_IRQ_WORK: usize = 0x100;
const PCPU_BARRIER_Q_HEAD: usize = 0x120;
const PCPU_BLKD_TASKS: usize = 0x130;
const PCPU_EXIT_LIST: usize = 0x140;
const PCPU_CPU: usize = 0x150;
const PCPU_INDEX: usize = 0x154;
const PCPU_RTPP: usize = 0x158;

// rcu_segcblist inline-access offsets
const CBL_HEAD: usize = 0x0;
const CBL_LEN: usize = 0x68;
const CBL_FLAGS: usize = 0x90;
const SEGCBLIST_ENABLED: u8 = 1;

// task_struct offsets
const TASK_TASK_CPU: usize = 0x14;
const TASK_STATE_OFF: usize = 0x18;
const TASK_USAGE: usize = 0x28;
const TASK_IDLEFLAG_BYTE: usize = 0x2c;
const TASK_ON_RQ: usize = 0x35;
const TASK_RCU_TASKS_NVCSW: usize = 0x340;
const TASK_RCU_TASKS_HOLDOUT: usize = 0x348;
const TASK_RCU_TASKS_HOLDOUT_LIST: usize = 0x350;
const TASK_RCU_TASKS_EXIT_CPU: usize = 0x360;
const TASK_RCU_TASKS_EXIT_LIST: usize = 0x368;
const TASK_NVCSW: usize = 0x550;

const RCU_SCHEDULER_INACTIVE: i32 = 0;
const RCU_SCHEDULER_INIT: i32 = 1;
const RCU_SCHEDULER_RUNNING: i32 = 2;

// grace-period state numbers
const RTGS_INIT: i32 = 0;
const RTGS_WAIT_WAIT_CBS: i32 = 1;
const RTGS_WAIT_GP: i32 = 2;
const RTGS_PRE_WAIT_GP: i32 = 3;
const RTGS_SCAN_TASKLIST: i32 = 4;
const RTGS_POST_SCAN_TASKLIST: i32 = 5;
const RTGS_WAIT_SCAN_HOLDOUTS: i32 = 6;
const RTGS_SCAN_HOLDOUTS: i32 = 7;
const RTGS_POST_GP: i32 = 8;
const RTGS_WAIT_READERS: i32 = 9;
const RTGS_INVOKE_CBS: i32 = 10;
const RTGS_WAIT_CBS: i32 = 11;

const HZ: u64 = 250;
const WORK_CPU_UNBOUND: i32 = 2; // NR_CPUS=2: unbound marker in this build

#[inline(always)]
unsafe fn rtp() -> *mut c_void {
    &rcu_tasks as *const c_void as *mut c_void
}

#[inline(always)]
unsafe fn rtpcp_of(rtp: *mut c_void, cpu: i32) -> *mut c_void {
    // per_cpu_ptr(rtp->rtpcpu, cpu): static percpu base + __per_cpu_offset[cpu]
    let base = read_ptr(rtp.add(RTP_RTPCPU));
    let off = (&PER_CPU_OFFSET_BASE as *const u64).add(cpu as usize).read();
    base.wrapping_add(off as usize)
}

#[inline(always)]
unsafe fn this_rtpcp(rtp: *mut c_void) -> *mut c_void {
    let base = read_ptr(rtp.add(RTP_RTPCPU));
    base.wrapping_add(read_this_cpu_off() as usize)
}

// ---------------------------------------------------------------------------
// update.c-proper: small exported accessors.
// ---------------------------------------------------------------------------

/// Should expedited grace-period primitives always fall back to normal?
#[no_mangle]
pub unsafe extern "C" fn rcu_gp_is_normal() -> bool {
    read_i32(&RCU_NORMAL as *const c_int as *const c_void) != 0
        && read_i32(&RCU_SCHEDULER_ACTIVE as *const c_int as *const c_void) != RCU_SCHEDULER_INIT
}

/// Should call_rcu() callbacks be processed with urgency?  !RCU_LAZY -> true.
#[no_mangle]
pub unsafe extern "C" fn rcu_async_should_hurry() -> bool {
    true
}

/// rcu_async_hurry — RCU_LAZY unset: empty endbr64+ret composition.
#[no_mangle]
pub unsafe extern "C" fn rcu_async_hurry() {}

/// rcu_async_relax — RCU_LAZY unset: empty endbr64+ret composition.
#[no_mangle]
pub unsafe extern "C" fn rcu_async_relax() {}

/// Should normal grace-period primitives be expedited?
#[no_mangle]
pub unsafe extern "C" fn rcu_gp_is_expedited() -> bool {
    read_i32(&RCU_EXPEDITED as *const c_int as *const c_void) != 0
        || atomic_read(&rcu_expedited_nesting as *const c_int as *const c_void) != 0
}

/// Expedite future RCU grace periods.
#[no_mangle]
pub unsafe extern "C" fn rcu_expedite_gp() {
    atomic_inc(&rcu_expedited_nesting as *const c_int as *mut c_void);
}

/// Cancel prior rcu_expedite_gp() invocation.
#[no_mangle]
pub unsafe extern "C" fn rcu_unexpedite_gp() {
    atomic_dec(&rcu_expedited_nesting as *const c_int as *mut c_void);
}

/// Inform RCU of the end of the in-kernel boot sequence.
#[no_mangle]
pub unsafe extern "C" fn rcu_end_inkernel_boot() {
    rcu_unexpedite_gp();
    rcu_async_relax();
    if read_i32(&rcu_normal_after_boot as *const c_int as *const c_void) != 0 {
        write_i32(&RCU_NORMAL as *const c_int as *mut c_void, 1);
    }
    write_u8(&rcu_boot_ended as *const bool as *mut c_void, 1);
}

/// Let rcutorture know when it is OK to turn it up to eleven.
#[no_mangle]
pub unsafe extern "C" fn rcu_inkernel_boot_has_ended() -> bool {
    read_u8(&rcu_boot_ended as *const bool as *const c_void) != 0
}

/// Test each non-SRCU synchronous grace-period wait API — PROVE_RCU unset:
/// empty composition.
#[no_mangle]
pub unsafe extern "C" fn rcu_test_sync_prims() {}

/// PROVE_RCU unset: empty composition.
#[no_mangle]
pub unsafe extern "C" fn rcu_early_boot_tests() {}

/// Switch to run-time mode once RCU has fully initialized.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn rcu_set_runtime_mode_impl() {
    rcu_test_sync_prims();
    write_i32(&RCU_SCHEDULER_ACTIVE as *const c_int as *mut c_void, RCU_SCHEDULER_RUNNING);
    kfree_rcu_scheduler_running();
    rcu_test_sync_prims();
}

/// Awaken the corresponding task now that a grace period has elapsed.
/// rcu_synchronize: rcu_head@0, completion@0x10 (head is 0x10).
#[no_mangle]
pub unsafe extern "C" fn wakeme_after_rcu(head: *mut c_void) {
    complete(head.add(0x10));
}

/// Poll/wait machinery shared by synchronize_rcu() and friends.
/// rs_array layout: head@0(0x10), completion@0x10.
#[no_mangle]
pub unsafe extern "C" fn __wait_rcu_gp(
    checktiny: bool,
    state: c_uint,
    n: c_int,
    crcu_array: *mut c_void,
    rs_array: *mut c_void,
) {
    let stride = 0x40usize; // sizeof(struct rcu_synchronize) in this build
    let call_rcu_addr = call_rcu as *mut c_void;
    // Initialize and register callbacks for each crcu_array element.
    let mut i: i32 = 0;
    while i < n {
        let fp = read_ptr(crcu_array.add((i as usize).wrapping_mul(8)));
        if checktiny && fp == call_rcu_addr {
            // might_sleep() evaporates in this build.
            i = i.wrapping_add(1);
            continue;
        }
        let mut dup = false;
        let mut j: i32 = 0;
        while j < i {
            if read_ptr(crcu_array.add(j as usize * 8)) == fp {
                dup = true;
                break;
            }
            j = j.wrapping_add(1);
        }
        if !dup {
            // init_rcu_head_on_stack evaporates; init_completion() re-inits
            // the swait queue head (done zeroed, queue re-initialized).
            let rs = (rs_array).add((i as usize).wrapping_mul(stride));
            init_completion_c((rs).add(0x10));
            let cb: unsafe extern "C" fn(*mut c_void, unsafe extern "C" fn(*mut c_void)) =
                core::mem::transmute(fp);
            cb(rs, wakeme_after_rcu);
        }
        i = i.wrapping_add(1);
    }
    // Wait for all callbacks to be invoked.
    let mut i: i32 = 0;
    while i < n {
        let fp = read_ptr(crcu_array.add((i as usize).wrapping_mul(8)));
        if checktiny && fp == call_rcu_addr {
            i = i.wrapping_add(1);
            continue;
        }
        let mut dup = false;
        let mut j: i32 = 0;
        while j < i {
            if read_ptr(crcu_array.add(j as usize * 8)) == fp {
                dup = true;
                break;
            }
            j = j.wrapping_add(1);
        }
        if !dup {
            let rs = (rs_array).add((i as usize).wrapping_mul(stride));
            wait_for_completion_state(rs.add(0x10), state);
        }
        i = i.wrapping_add(1);
    }
}

/// init_completion() — reinitialize the completion's swait queue head.
/// completion: done@0(u32), wait.lock@8, wait.task_list@0x10.
#[inline(always)]
unsafe fn init_completion_c(x: *mut c_void) {
    write_u32(x, 0);
    __init_swait_queue_head(x.add(8), fmt_andxwait_ptr(), core::ptr::null_mut());
}

#[inline(always)]
fn fmt_andxwait_ptr() -> *mut c_void {
    unsafe { &fmt_andxwait as *const u8 as *mut c_void }
}

/// finish_rcuwait() — null out the rcuwait task and restore state.
#[no_mangle]
pub unsafe extern "C" fn finish_rcuwait(w: *mut c_void) {
    // rcu_assign_pointer: smp_store_release
    smp_store_release_ptr(w, core::ptr::null_mut());
    __set_current_state(TASK_RUNNING);
}

/// do_trace_rcu_torture_read — tracepoints absent in this build; empty.
#[no_mangle]
pub unsafe extern "C" fn do_trace_rcu_torture_read(
    _name: *const u8,
    _rhp: *mut c_void,
    _secs: c_ulong,
    _c_old: c_ulong,
    _c: c_ulong,
) {
}

/// Return a pre-completed polled state cookie: RCU_GET_STATE_COMPLETED = 0x1.
#[no_mangle]
pub unsafe extern "C" fn get_completed_synchronize_rcu() -> u64 {
    1
}

// ---------------------------------------------------------------------------
// tasks.h generic machinery.
// ---------------------------------------------------------------------------

/// Record grace-period phase and time.
#[inline(always)]
unsafe fn set_tasks_gp_state(rtp: *mut c_void, newstate: i32) {
    write_i32(rtp.add(RTP_GP_STATE), newstate);
    let j = jiffies();
    write_u64(rtp.add(RTP_GP_JIFFIES), j);
}

/// Return state name — tasks_gp_state_getname.constprop composition:
/// index clamped to the 12-entry table, "???" fallback.
unsafe fn tasks_gp_state_getname(rtp: *mut c_void) -> *const u8 {
    let i = read_i32(rtp.add(RTP_GP_STATE));
    let j = read_i32(rtp.add(RTP_GP_STATE)); // data_race/READ_ONCE twice composition
    let _ = i;
    if j < 0 || j >= 12 {
        return &str_qqq as *const u8;
    }
    let base = rodata_state_names_base();
    read_ptr(base.add((j as usize).wrapping_mul(8)) as *const c_void) as *const u8
}

#[inline(always)]
fn rodata_state_names_base() -> *mut u8 {
    // the state-names array is emitted in .rodata right after the 5-byte pad
    // following pstr_lazy_ms; its first entry is the str_rtgs_init quad.
    // We anchor it with a dedicated extern resolved by the linker.
    unsafe { &state_names_array_anchor as *const u8 as *mut u8 }
}

unsafe extern "C" {
    static state_names_array_anchor: u8;
}

/// per-cpu bit iteration over cpu_possible_mask (small-NR_CPUS composition).
#[inline(always)]
unsafe fn cpu_possible(cpu: c_int) -> bool {
    let mask = read_u64(&CPU_POSSIBLE_MASK as *const c_ulong as *const c_void);
    cpu >= 0 && cpu < 64 && mask.wrapping_shr(cpu as u32) & 1 != 0
}

/// cpumask_next composition over the single-word possible mask.
#[inline(always)]
unsafe fn cpumask_next(n: c_int) -> c_int {
    let mask = read_u64(&CPU_POSSIBLE_MASK as *const c_ulong as *const c_void);
    let nr = read_u32(&NR_CPU_IDS as *const c_uint as *const c_void) as c_int;
    let mut cpu = n.wrapping_add(1);
    while cpu < nr {
        if mask.wrapping_shr(cpu as u32) & 1 != 0 {
            return cpu;
        }
        cpu = cpu.wrapping_add(1);
    }
    nr
}

#[inline(always)]
unsafe fn num_possible_cpus() -> c_int {
    read_i32(&NUM_POSSIBLE_CPUS as *const c_int as *const c_void)
}


/// ilog2 inline composition: 31 - clz, zero input yields garbage in C too
/// (constant folding normally); here use wrapping semantics.
#[inline(always)]
fn ilog2_c(n: u32) -> u32 {
    if n == 0 {
        0
    } else {
        31u32.wrapping_sub(n.leading_zeros())
    }
}

/// order_base_2 inline composition: 0 for n<=1 else ilog2(n-1)+1.
#[inline(always)]
fn order_base_2(n: u32) -> u32 {
    if n <= 1 {
        0
    } else {
        32u32.wrapping_sub((n.wrapping_sub(1)).leading_zeros())
    }
}

/// rcu_segcblist_empty — !READ_ONCE(rsclp->head).
#[inline(always)]
unsafe fn segcblist_empty(rsclp: *mut c_void) -> bool {
    read_ptr(rsclp.add(CBL_HEAD)).is_null()
}

/// rcu_segcblist_n_cbs — READ_ONCE(len) (NOCB unset).
#[inline(always)]
unsafe fn segcblist_n_cbs(rsclp: *mut c_void) -> i64 {
    read_u64(rsclp.add(CBL_LEN)) as i64
}

/// rcu_segcblist_is_enabled — test SEGCBLIST_ENABLED in flags byte.
#[inline(always)]
unsafe fn segcblist_is_enabled(rsclp: *mut c_void) -> bool {
    read_u8(rsclp.add(CBL_FLAGS)) & SEGCBLIST_ENABLED != 0
}

/// INIT_WORK composition with lockdep off: data constant, entry self-init,
/// function pointer.
#[inline(always)]
unsafe fn init_work_c(work: *mut c_void, func: *mut c_void) {
    write_u64(work, 0xfffffffe00000);
    write_ptr(work.add(8), work.add(8));
    write_ptr(work.add(0x10), work.add(8));
    write_ptr(work.add(0x18), func);
}

/// INIT_LIST_HEAD composition: both pointers reference the head itself.
#[inline(always)]
unsafe fn init_list_head(head: *mut c_void) {
    write_ptr(head, head);
    write_ptr(head.add(8), head);
}

/// local_bh_disable composition: preempt_count += SOFTIRQ_DISABLE_OFFSET.
#[inline(always)]
unsafe fn local_bh_disable() {
    core::arch::asm!(
        "addq $0x200, %gs:{off}",
        off = const 0,
        options(att_syntax, nostack)
    );
}

/// local_bh_enable composition: __local_bh_enable_ip(dead_ip, 0x200).
#[inline(always)]
unsafe fn local_bh_enable() {
    __local_bh_enable_ip(0usize, 0x200);
}

/// cond_resched compiles to nothing in this non-preemptible build
/// (no __cond_resched reference exists in pristine); retained as an
/// explicit no-op for transcription fidelity.
#[inline(always)]
unsafe fn cond_resched_c() {
    core::hint::black_box(());
}

/// Initialize per-CPU callback lists for the specified flavor of Tasks RCU.
/// Transcribed from cblist_init_generic().
#[link_section = ".init.text"]
unsafe fn cblist_init_generic(rtp: *mut c_void) {
    let mut index: c_int = 0;
    let mut maxcpu: c_int = 0;

    if read_i32(&rcu_task_enqueue_lim as *const c_int as *const c_void) < 0 {
        write_i32(&rcu_task_enqueue_lim as *const c_int as *mut c_void, 1);
        write_u8(&rcu_task_cb_adjust as *const bool as *mut c_void, 1);
    } else if read_i32(&rcu_task_enqueue_lim as *const c_int as *const c_void) == 0 {
        write_i32(&rcu_task_enqueue_lim as *const c_int as *mut c_void, 1);
    }
    let mut lim = read_i32(&rcu_task_enqueue_lim as *const c_int as *const c_void);

    // kzalloc_objs(struct rcu_tasks_percpu *, num_possible_cpus())
    let n = num_possible_cpus();
    let arr = __kmalloc_noprof((n as u64).wrapping_mul(8), 0xdc0);
    write_ptr(rtp.add(RTP_RTPCP_ARRAY), arr);
    if arr.is_null() {
        // BUG_ON composition — ud2 trap exactly as pristine.
        core::arch::asm!("ud2", options(att_syntax, nostack, noreturn));
    }

    let mut cpu: c_int = -1;
    loop {
        cpu = cpumask_next(cpu);
        if cpu >= read_u32(&NR_CPU_IDS as *const c_uint as *const c_void) as c_int {
            break;
        }
        let rtpcp = rtpcp_of(rtp, cpu);
        // WARN_ON_ONCE(!rtpcp) evaporates.
        if cpu != 0 {
            write_u32(rtpcp.add(PCPU_LOCK), 0); // raw_spin_lock_init composition
        }
        if segcblist_empty(rtpcp.add(PCPU_CBLIST)) {
            rcu_segcblist_init(rtpcp.add(PCPU_CBLIST));
        }
        // INIT_WORK(&rtpcp->rtp_work, rcu_tasks_invoke_cbs_wq)
        init_work_c(rtpcp.add(PCPU_RTP_WORK), rcu_tasks_invoke_cbs_wq_impl as *mut c_void);
        write_i32(rtpcp.add(PCPU_CPU), cpu);
        write_ptr(rtpcp.add(PCPU_RTPP), rtp);
        write_i32(rtpcp.add(PCPU_INDEX), index);
        write_ptr(arr.add((index as usize).wrapping_mul(8)), rtpcp);
        index = index.wrapping_add(1);
        if read_ptr(rtpcp.add(PCPU_BLKD_TASKS)).is_null() {
            init_list_head(rtpcp.add(PCPU_BLKD_TASKS));
        }
        if read_ptr(rtpcp.add(PCPU_EXIT_LIST)).is_null() {
            init_list_head(rtpcp.add(PCPU_EXIT_LIST));
        }
        // barrier_q_head.next = &rtpcp->barrier_q_head
        write_ptr(rtpcp.add(PCPU_BARRIER_Q_HEAD), rtpcp.add(PCPU_BARRIER_Q_HEAD));
        maxcpu = cpu;
    }

    write_i32(&rcu_task_cpu_ids as *const c_int as *mut c_void, maxcpu.wrapping_add(1));
    let cpu_ids = maxcpu.wrapping_add(1);
    if lim > cpu_ids {
        lim = cpu_ids;
    }
    let mut shift = ilog2_c((cpu_ids as u32 / lim.max(1) as u32) as u32) as c_int;
    if (cpu_ids.wrapping_sub(1) >> shift) >= lim {
        shift = shift.wrapping_add(1);
    }
    write_i32(rtp.add(RTP_ENQUEUE_SHIFT), shift);
    write_i32(rtp.add(RTP_DEQUEUE_LIM), lim);
    write_i32(rtp.add(RTP_ENQUEUE_LIM), lim);

    _printk(
        &fmt_setting_shift as *const u8,
        read_ptr(rtp.add(RTP_NAME)),
        read_i32(rtp.add(RTP_ENQUEUE_SHIFT)) as i64,
        read_i32(rtp.add(RTP_ENQUEUE_LIM)) as i64,
        read_u8(&rcu_task_cb_adjust as *const bool as *const c_void) as i64,
        cpu_ids as i64,
    );
}

// Compute wakeup time for lazy callback timer.
#[inline(always)]
unsafe fn rcu_tasks_lazy_time(rtp: *mut c_void) -> u64 {
    jiffies().wrapping_add(read_u64(rtp.add(RTP_LAZY_JIFFIES)))
}

/// Timer handler that unlazifies lazy callbacks.
/// rtpcp = container_of(tlp, lazy_timer@0xb0); lock at rtpcp+0x98.
unsafe extern "C" fn call_rcu_tasks_generic_timer(tlp: *mut c_void) {
    let rtpcp = (tlp).sub(PCPU_LAZY_TIMER);
    let rtp = read_ptr(rtpcp.add(PCPU_RTPP));
    let mut needwake = false;
    let flags = _raw_spin_lock_irqsave(rtpcp.add(PCPU_LOCK));
    if !segcblist_empty(rtpcp.add(PCPU_CBLIST)) && read_u64(rtp.add(RTP_LAZY_JIFFIES)) != 0 {
        if read_u32(rtpcp.add(PCPU_URGENT_GP)) == 0 {
            write_u32(rtpcp.add(PCPU_URGENT_GP), 1);
        }
        needwake = true;
        mod_timer(rtpcp.add(PCPU_LAZY_TIMER), rcu_tasks_lazy_time(rtp));
    }
    _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
    if needwake {
        rcuwait_wake_up(rtp);
    }
}

/// IRQ-work handler that does deferred wakeup for call_rcu_tasks_generic().
#[no_mangle]
pub unsafe extern "C" fn call_rcu_tasks_iw_wakeup_impl(iwp: *mut c_void) {
    let rtpcp = (iwp).sub(PCPU_RTP_IRQ_WORK);
    let rtp = read_ptr(rtpcp.add(PCPU_RTPP));
    rcuwait_wake_up(rtp);
}

/// Enqueue a callback for the specified flavor of Tasks RCU.
unsafe fn call_rcu_tasks_generic(
    rhp: *mut c_void,
    func: unsafe extern "C" fn(*mut c_void),
    rtp: *mut c_void,
) {
    let havekthread = !smp_load_acquire_ptr(rtp.add(RTP_KTHREAD_PTR)).is_null();
    let mut needadjust = false;

    write_ptr(rhp, core::ptr::null_mut()); // rhp->next = NULL
    write_ptr(rhp.add(8), func as *mut c_void); // rhp->func = func
    let mut flags = local_irq_save();
    preempt_disable(); // rcu_read_lock composition
    let ideal_cpu = (smp_processor_id_c() as u32).wrapping_shr(read_i32(rtp.add(RTP_ENQUEUE_SHIFT)) as u32) as c_int;
    let chosen_cpu = cpumask_next(ideal_cpu.wrapping_sub(1));
    // WARN_ON_ONCE(chosen_cpu >= rcu_task_cpu_ids) evaporates.
    let rtpcp = rtpcp_of(rtp, chosen_cpu);
    if _raw_spin_trylock(rtpcp.add(PCPU_LOCK)) == 0 {
        _raw_spin_lock(rtpcp.add(PCPU_LOCK));
        let j = jiffies();
        if read_u64(rtpcp.add(PCPU_RTP_JIFFIES)) != j {
            write_u64(rtpcp.add(PCPU_RTP_JIFFIES), j);
            write_u64(rtpcp.add(PCPU_N_LOCK_RETRIES), 0);
        }
        if read_u8(&rcu_task_cb_adjust as *const bool as *const c_void) != 0 {
            let retries = read_u64(rtpcp.add(PCPU_N_LOCK_RETRIES)).wrapping_add(1);
            write_u64(rtpcp.add(PCPU_N_LOCK_RETRIES), retries);
            if retries as i64 > read_i32(&rcu_task_contend_lim as *const c_int as *const c_void) as i64
                && read_i32(rtp.add(RTP_ENQUEUE_LIM))
                    != read_i32(&rcu_task_cpu_ids as *const c_int as *const c_void)
            {
                needadjust = true;
            }
        }
    }
    // Queuing callbacks before initialization not yet supported; the
    // WARN compiled to its bare condition retains the recovery init.
    if !segcblist_is_enabled(rtpcp.add(PCPU_CBLIST)) {
        rcu_segcblist_init(rtpcp.add(PCPU_CBLIST));
    }
    let mut needwake = (!havekthread && segcblist_empty(rtpcp.add(PCPU_CBLIST)))
        || (func as *mut c_void == wakeme_after_rcu as *mut c_void)
        || (segcblist_n_cbs(rtpcp.add(PCPU_CBLIST))
            == read_i32(&rcu_task_lazy_lim as *const c_int as *const c_void) as i64);
    if havekthread && !needwake && !timer_pending(rtpcp.add(PCPU_LAZY_TIMER)) {
        if read_u64(rtp.add(RTP_LAZY_JIFFIES)) != 0 {
            mod_timer(rtpcp.add(PCPU_LAZY_TIMER), rcu_tasks_lazy_time(rtp));
        } else {
            needwake = segcblist_empty(rtpcp.add(PCPU_CBLIST));
        }
    }
    if needwake {
        write_u32(rtpcp.add(PCPU_URGENT_GP), 3);
    }
    rcu_segcblist_enqueue(rtpcp.add(PCPU_CBLIST), rhp);
    _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
    if needadjust {
        flags = _raw_spin_lock_irqsave(rtp.add(8)); // cbs_gbl_lock
        if read_i32(rtp.add(RTP_ENQUEUE_LIM)) != read_i32(&rcu_task_cpu_ids as *const c_int as *const c_void) {
            write_i32(rtp.add(RTP_ENQUEUE_SHIFT), 0);
            write_i32(rtp.add(RTP_DEQUEUE_LIM), read_i32(&rcu_task_cpu_ids as *const c_int as *const c_void));
            smp_store_release_i32(
                rtp.add(RTP_ENQUEUE_LIM),
                read_i32(&rcu_task_cpu_ids as *const c_int as *const c_void),
            );
            _printk(&fmt_percpu_switch as *const u8, read_ptr(rtp.add(RTP_NAME)));
        }
        _raw_spin_unlock_irqrestore(rtp.add(8), flags);
    }
    preempt_enable(); // rcu_read_unlock composition
    // Deferred irq_work wakeup to avoid scheduler-lock deadlocks.
    if needwake && !read_ptr(rtp.add(RTP_KTHREAD_PTR)).is_null() {
        irq_work_queue(rtpcp.add(PCPU_RTP_IRQ_WORK));
    }
}

/// timer_pending — timer entry nonzero composition (entry.next != NULL... in
/// this kernel: the timer's pending state bit in the entry word).
#[inline(always)]
unsafe fn timer_pending(timer: *mut c_void) -> bool {
    !read_ptr(timer).is_null()
}

/// RCU callback function for rcu_barrier_tasks_generic().
unsafe extern "C" fn rcu_barrier_tasks_generic_cb(rhp: *mut c_void) {
    write_ptr(rhp, rhp); // rhp->next = rhp: mark as invoked
    let rtpcp = (rhp).sub(PCPU_BARRIER_Q_HEAD);
    let rtp = read_ptr(rtpcp.add(PCPU_RTPP));
    if atomic_dec_and_test(rtp.add(RTP_BARRIER_Q_COUNT)) {
        complete(rtp.add(RTP_BARRIER_Q_COMPLETION));
    }
}

/// rcu_barrier_cb_is_done — rhp->next == rhp.
#[inline(always)]
unsafe fn barrier_cb_is_done(rhp: *mut c_void) -> bool {
    read_ptr(rhp) == rhp
}

/// Wait for all in-flight callbacks for the specified RCU Tasks flavor.
unsafe fn rcu_barrier_tasks_generic(rtp: *mut c_void) {
    let mut s = rcu_seq_snap(rtp.add(RTP_BARRIER_Q_SEQ));

    mutex_lock(rtp.add(RTP_BARRIER_Q_MUTEX));
    if rcu_seq_done(rtp.add(RTP_BARRIER_Q_SEQ), s) {
        smp_mb();
        mutex_unlock(rtp.add(RTP_BARRIER_Q_MUTEX));
        return;
    }
    let j = jiffies();
    write_u64(rtp.add(RTP_BARRIER_Q_START), j);
    rcu_seq_start(rtp.add(RTP_BARRIER_Q_SEQ));
    init_completion_c(rtp.add(RTP_BARRIER_Q_COMPLETION));
    atomic_set(rtp.add(RTP_BARRIER_Q_COUNT), 2);
    let mut cpu: c_int = -1;
    loop {
        cpu = cpumask_next(cpu);
        if cpu >= read_u32(&NR_CPU_IDS as *const c_uint as *const c_void) as c_int {
            break;
        }
        if cpu >= smp_load_acquire_i32(rtp.add(RTP_DEQUEUE_LIM)) {
            break;
        }
        let rtpcp = rtpcp_of(rtp, cpu);
        write_ptr(
            rtpcp.add(PCPU_BARRIER_Q_HEAD + 8),
            rcu_barrier_tasks_generic_cb as *mut c_void,
        );
        let flags = _raw_spin_lock_irqsave(rtpcp.add(PCPU_LOCK));
        if rcu_segcblist_entrain(rtpcp.add(PCPU_CBLIST), rtpcp.add(PCPU_BARRIER_Q_HEAD)) {
            atomic_inc(rtp.add(RTP_BARRIER_Q_COUNT));
        }
        _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
    }
    if atomic_sub_and_test(2, rtp.add(RTP_BARRIER_Q_COUNT)) {
        complete(rtp.add(RTP_BARRIER_Q_COMPLETION));
    }
    wait_for_completion(rtp.add(RTP_BARRIER_Q_COMPLETION));
    rcu_seq_end(rtp.add(RTP_BARRIER_Q_SEQ));
    mutex_unlock(rtp.add(RTP_BARRIER_Q_MUTEX));
    let _ = &mut s;
}

/// Advance callbacks and indicate whether either a grace period or
/// callback invocation is needed.  Transcribed from rcu_tasks_need_gpcb().
unsafe fn rcu_tasks_need_gpcb(rtp: *mut c_void) -> c_int {
    let mut needgpcb: c_int = 0;
    let mut ncbs: i64 = 0;
    let mut ncbsnz: i64 = 0;
    let mut gpdone = poll_state_synchronize_rcu(read_u64(rtp.add(RTP_DEQUEUE_GPSEQ)));

    let dequeue_limit = smp_load_acquire_i32(rtp.add(RTP_DEQUEUE_LIM));
    let mut cpu: c_int = 0;
    while cpu < dequeue_limit {
        if cpu_possible(cpu) {
            let rtpcp = rtpcp_of(rtp, cpu);
            // Advance and accelerate any new callbacks.
            if segcblist_n_cbs(rtpcp.add(PCPU_CBLIST)) != 0 {
                let flags = _raw_spin_lock_irqsave(rtpcp.add(PCPU_LOCK));
                // Should we shrink down to a single callback queue?
                let n = segcblist_n_cbs(rtpcp.add(PCPU_CBLIST));
                if n != 0 {
                    ncbs = ncbs.wrapping_add(n);
                    if cpu > 0 {
                        ncbsnz = ncbsnz.wrapping_add(n);
                    }
                }
                srcu_segcblist_advance(rtpcp.add(PCPU_CBLIST), rcu_seq_current(rtp.add(RTP_TASKS_GP_SEQ)));
                srcu_segcblist_accelerate(rtpcp.add(PCPU_CBLIST), rcu_seq_snap(rtp.add(RTP_TASKS_GP_SEQ)));
                if read_u32(rtpcp.add(PCPU_URGENT_GP)) > 0 && rcu_segcblist_pend_cbs(rtpcp.add(PCPU_CBLIST)) {
                    if read_u64(rtp.add(RTP_LAZY_JIFFIES)) != 0 {
                        write_u32(rtpcp.add(PCPU_URGENT_GP), read_u32(rtpcp.add(PCPU_URGENT_GP)).wrapping_sub(1));
                    }
                    needgpcb |= 0x3;
                } else if segcblist_empty(rtpcp.add(PCPU_CBLIST)) {
                    write_u32(rtpcp.add(PCPU_URGENT_GP), 0);
                }
                if rcu_segcblist_ready_cbs(rtpcp.add(PCPU_CBLIST)) {
                    needgpcb |= 0x1;
                }
                _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
            }
        }
        cpu = cpu.wrapping_add(1);
    }

    // Shrink down to a single callback queue if appropriate.
    if read_u8(&rcu_task_cb_adjust as *const bool as *const c_void) != 0
        && ncbs <= read_i32(&rcu_task_collapse_lim as *const c_int as *const c_void) as i64
    {
        let flags = _raw_spin_lock_irqsave(rtp.add(8));
        if read_i32(rtp.add(RTP_ENQUEUE_LIM)) > 1 {
            write_i32(rtp.add(RTP_ENQUEUE_SHIFT), order_base_2(read_u32(&rcu_task_cpu_ids as *const c_int as *const c_void) as u32) as c_int);
            smp_store_release_i32(rtp.add(RTP_ENQUEUE_LIM), 1);
            write_u64(rtp.add(RTP_DEQUEUE_GPSEQ), get_state_synchronize_rcu());
            gpdone = false;
            _printk(&fmt_start_switch as *const u8, read_ptr(rtp.add(RTP_NAME)));
        }
        _raw_spin_unlock_irqrestore(rtp.add(8), flags);
    }
    if read_u8(&rcu_task_cb_adjust as *const bool as *const c_void) != 0 && ncbsnz == 0 && gpdone {
        let flags = _raw_spin_lock_irqsave(rtp.add(8));
        if read_i32(rtp.add(RTP_ENQUEUE_LIM)) < read_i32(rtp.add(RTP_DEQUEUE_LIM)) {
            write_i32(rtp.add(RTP_DEQUEUE_LIM), 1);
            _printk(&fmt_complete_switch as *const u8, read_ptr(rtp.add(RTP_NAME)));
        }
        if read_i32(rtp.add(RTP_DEQUEUE_LIM)) == 1 {
            let mut cpu2 = read_i32(rtp.add(RTP_DEQUEUE_LIM));
            while cpu2 < read_i32(&rcu_task_cpu_ids as *const c_int as *const c_void) {
                if cpu_possible(cpu2) {
                    let rtpcp2 = rtpcp_of(rtp, cpu2);
                    // WARN_ON_ONCE(rcu_segcblist_n_cbs()) — condition has no
                    // surviving side effect in this build; evaporates.
                    let _ = segcblist_n_cbs(rtpcp2.add(PCPU_CBLIST));
                }
                cpu2 = cpu2.wrapping_add(1);
            }
        }
        _raw_spin_unlock_irqrestore(rtp.add(8), flags);
    }

    needgpcb
}

// Advance callbacks and invoke any that are ready.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rcu_tasks_invoke_cbs(rtp: *mut c_void, rtpcp: *mut c_void) {
    // RCU_CBLIST_INITIALIZER composition: head@0=NULL, tail@8=&head, len@0x10=0
    let mut rcl = [0u64; 4];
    rcl[1] = rcl.as_mut_ptr() as u64; // tail = &head

    // Work-queue flood: queue the next two invoke workers ahead of the
    // current position so callback invocation keeps up with enqueueing.
    let mut index = read_i32(rtpcp.add(PCPU_INDEX)).wrapping_mul(2).wrapping_add(1);
    if index < num_possible_cpus() as c_int {
        let rtpcp_next = read_ptr(read_ptr(rtp.add(RTP_RTPCP_ARRAY)).add((index as u64 as usize).wrapping_mul(8)));
        if read_i32(rtpcp_next.add(PCPU_CPU)) < smp_load_acquire_i32(rtp.add(RTP_DEQUEUE_LIM)) {
            let cpuwq = if rcu_cpu_beenfullyonline(read_i32(rtpcp_next.add(PCPU_CPU))) {
                read_i32(rtpcp_next.add(PCPU_CPU))
            } else {
                WORK_CPU_UNBOUND
            };
            queue_work_on(cpuwq, SYSTEM_PERCPU_WQ, rtpcp_next.add(PCPU_RTP_WORK));
            index = index.wrapping_add(1);
            if index < num_possible_cpus() as c_int {
                let rtpcp_next2 = read_ptr(read_ptr(rtp.add(RTP_RTPCP_ARRAY)).add((index as u64 as usize).wrapping_mul(8)));
                if read_i32(rtpcp_next2.add(PCPU_CPU)) < smp_load_acquire_i32(rtp.add(RTP_DEQUEUE_LIM)) {
                    let cpuwq2 = if rcu_cpu_beenfullyonline(read_i32(rtpcp_next2.add(PCPU_CPU))) {
                        read_i32(rtpcp_next2.add(PCPU_CPU))
                    } else {
                        WORK_CPU_UNBOUND
                    };
                    queue_work_on(cpuwq2, SYSTEM_PERCPU_WQ, rtpcp_next2.add(PCPU_RTP_WORK));
                }
            }
        }
    }

    if segcblist_empty(rtpcp.add(PCPU_CBLIST)) {
        return;
    }
    let mut flags = _raw_spin_lock_irqsave(rtpcp.add(PCPU_LOCK));
    srcu_segcblist_advance(rtpcp.add(PCPU_CBLIST), rcu_seq_current(rtp.add(RTP_TASKS_GP_SEQ)));
    rcu_segcblist_extract_done_cbs(rtpcp.add(PCPU_CBLIST), rcl.as_mut_ptr() as *mut c_void);
    _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
    let len = rcl[2] as i64 as i32; // int len — truncation per source

    loop {
        let rhp = rcu_cblist_dequeue(rcl.as_mut_ptr() as *mut c_void);
        if rhp.is_null() {
            break;
        }
        // debug_rcu_head_callback: this build retains the null-func
        // kmem_dump_obj probe but no debugobjects machinery.
        if read_ptr(rhp.add(8)).is_null() {
            kmem_dump_obj(rhp);
        }
        local_bh_disable();
        let f: unsafe extern "C" fn(*mut c_void) = core::mem::transmute(read_ptr(rhp.add(8)));
        f(rhp);
        local_bh_enable();
        cond_resched_c();
    }

    flags = _raw_spin_lock_irqsave(rtpcp.add(PCPU_LOCK));
    rcu_segcblist_add_len(rtpcp.add(PCPU_CBLIST), (len as i64).wrapping_neg());
    srcu_segcblist_accelerate(rtpcp.add(PCPU_CBLIST), rcu_seq_snap(rtp.add(RTP_TASKS_GP_SEQ)));
    _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
}

// Workqueue flood to advance callbacks and invoke any that are ready.
unsafe extern "C" fn rcu_tasks_invoke_cbs_wq_impl(wp: *mut c_void) {
    let rtpcp = (wp).sub(PCPU_RTP_WORK);
    let rtp = read_ptr(rtpcp.add(PCPU_RTPP));
    rcu_tasks_invoke_cbs(rtp, rtpcp as *mut c_void);
}

/// Wait for one grace period.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rcu_tasks_one_gp(rtp: *mut c_void, midboot: bool) {
    let mut needgpcb: c_int;

    mutex_lock(rtp.add(RTP_TASKS_GP_MUTEX));

    // If there were none, wait a bit and start over.
    if midboot {
        needgpcb = 0x2;
    } else {
        mutex_unlock(rtp.add(RTP_TASKS_GP_MUTEX));
        set_tasks_gp_state(rtp, RTGS_WAIT_CBS);
        // rcuwait_wait_event composition — see rcuwait.h:
        // prepare_to_rcuwait, loop set_current_state/check/schedule,
        // finish_rcuwait.
        prepare_to_rcuwait(rtp);
        loop {
            set_current_state(TASK_IDLE);
            needgpcb = rcu_tasks_need_gpcb(rtp);
            if needgpcb != 0 {
                break;
            }
            // signal_pending_state(TASK_IDLE) is always false — evaporates.
            schedule();
        }
        finish_rcuwait(rtp);
        mutex_lock(rtp.add(RTP_TASKS_GP_MUTEX));
    }

    if needgpcb & 0x2 != 0 {
        // Wait for one grace period.
        set_tasks_gp_state(rtp, RTGS_WAIT_GP);
        let j = jiffies();
        write_u64(rtp.add(RTP_GP_START), j);
        rcu_seq_start(rtp.add(RTP_TASKS_GP_SEQ));
        let f: GpFuncT = core::mem::transmute(read_ptr(rtp.add(RTP_GP_FUNC)));
        f(rtp);
        rcu_seq_end(rtp.add(RTP_TASKS_GP_SEQ));
    }

    // Invoke callbacks.
    set_tasks_gp_state(rtp, RTGS_INVOKE_CBS);
    rcu_tasks_invoke_cbs(rtp, rtpcp_of(rtp, 0));
    mutex_unlock(rtp.add(RTP_TASKS_GP_MUTEX));
}

/// prepare_to_rcuwait — rcu_assign_pointer(w->task, current).
#[inline(always)]
unsafe fn prepare_to_rcuwait(w: *mut c_void) {
    smp_store_release_ptr(w, current_task());
}

/// RCU-tasks kthread that detects grace periods and invokes callbacks.
unsafe extern "C" fn rcu_tasks_kthread_impl(arg: *mut c_void) -> c_int {
    let rtp = arg;

    let mut cpu: c_int = -1;
    loop {
        cpu = cpumask_next(cpu);
        if cpu >= read_u32(&NR_CPU_IDS as *const c_uint as *const c_void) as c_int {
            break;
        }
        let rtpcp = rtpcp_of(rtp, cpu);
        // timer_setup(&rtpcp->lazy_timer, call_rcu_tasks_generic_timer, 0)
        timer_init_key(
            rtpcp.add(PCPU_LAZY_TIMER),
            call_rcu_tasks_generic_timer as *mut c_void,
            0,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
        );
        write_u32(rtpcp.add(PCPU_URGENT_GP), 1);
    }

    // Run on housekeeping CPUs by default.
    housekeeping_affine(current_task(), 3); // HK_TYPE_RCU
    smp_store_release_ptr(rtp.add(RTP_KTHREAD_PTR), current_task());

    loop {
        rcu_tasks_one_gp(rtp, false);
        schedule_timeout_idle(read_i32(rtp.add(RTP_GP_SLEEP)) as i64);
    }
}

/// Wait for a grace period for the specified flavor of Tasks RCU.
unsafe fn synchronize_rcu_tasks_generic(rtp: *mut c_void) {
    // Complain if the scheduler has not started — warn evaporates,
    // the early-return condition remains.
    if read_i32(&RCU_SCHEDULER_ACTIVE as *const c_int as *const c_void) == RCU_SCHEDULER_INACTIVE {
        return;
    }
    // If the grace-period kthread is running, use it.
    if !read_ptr(rtp.add(RTP_KTHREAD_PTR)).is_null() {
        // wait_rcu_gp_state(rtp->wait_state, rtp->call_func)
        let state = read_u32(rtp.add(RTP_WAIT_STATE));
        let cf = read_ptr(rtp.add(RTP_CALL_FUNC));
        let mut cbuf = [cf];
        let mut rsbuf = [0u64; 8]; // one 0x40-byte rcu_synchronize
        __wait_rcu_gp(false, state, 1, cbuf.as_mut_ptr() as *mut c_void, rsbuf.as_mut_ptr() as *mut c_void);
        return;
    }
    rcu_tasks_one_gp(rtp, true);
}

/// Spawn RCU-tasks grace-period kthread.
#[link_section = ".init.text"]
unsafe fn rcu_spawn_tasks_kthread_generic(rtp: *mut c_void) {
    let kname = read_ptr(rtp.add(RTP_KNAME));
    let t = kthread_create_on_node(
        rcu_tasks_kthread_impl as *mut c_void,
        rtp,
        -1,
        &fmt_kthread_name as *const u8,
        kname,
    );
    // kthread_run composition: wake the kthread unless creation failed;
    // the WARN_ONCE(IS_ERR()) print evaporates, the error branch remains.
    if (t as u64) <= 0xfffffffffffff000 {
        wake_up_process(t);
    }
}

// ---------------------------------------------------------------------------
// tasks.h tasklist-scanning machinery (the simple Tasks RCU flavor).
// ---------------------------------------------------------------------------

/// Pre-grace-period preparation — synchronize_rcu() for on_rq/nvcsw ordering.
unsafe extern "C" fn rcu_tasks_pregp_step(_hop: *mut c_void) {
    synchronize_rcu();
}

/// Check for quiescent states since the pregp's synchronize_rcu().
/// Composition decoded from pristine: on_rq byte@0x35 nonzero test;
/// is_idle_task as bit 0x2 of the flags byte at +0x2c; task_cpu i32@0x14.
unsafe extern "C" fn rcu_tasks_is_holdout(t: *mut c_void) -> bool {
    // Has the task been seen voluntarily sleeping?
    if read_u8(t.add(TASK_ON_RQ)) == 0 {
        return false;
    }
    // Idle tasks within the idle loop are quiescent states.
    if read_u8(t.add(TASK_IDLEFLAG_BYTE)) & 0x2 != 0 {
        return false;
    }
    let cpu = read_i32(t.add(TASK_TASK_CPU));
    // Idle tasks on offline CPUs are quiescent states.
    if idle_task(cpu) == t && !rcu_cpu_online(cpu) {
        return false;
    }
    true
}

/// get_task_struct composition: refcount_inc on usage@0x28 with the
/// lock-xadd saturation-check sequence from the pristine.
#[inline(always)]
unsafe fn get_task_struct(t: *mut c_void) {
    let mut old: i32 = 1;
    core::arch::asm!(
        "lock xaddl {o:e}, 0x28({t})",
        o = inout(reg) old,
        t = in(reg) t,
        options(att_syntax, nostack),
    );
    // refcount saturation check composition
    if old != 0 {
        let or = old.wrapping_add(1) | old;
        if or >= 0 {
            return;
        }
    }
    refcount_warn_saturate(t.add(TASK_USAGE), if old == 0 { 2 } else { 1 });
}

/// put_task_struct composition: decrement with saturation check; on zero
/// hand off to __put_task_struct_rcu_cb.
#[inline(always)]
unsafe fn put_task_struct(t: *mut c_void) {
    let mut old: i32 = -1;
    core::arch::asm!(
        "lock xaddl {o:e}, 0x28({t})",
        o = inout(reg) old,
        t = in(reg) t,
        options(att_syntax, nostack),
    );
    // xadd returns the pre-decrement value; old==1 means the count reached
    // zero: hand the task to the RCU callback freeing path (rcu@task+0x788).
    if old == 1 {
        call_rcu(t.add(0x788), __put_task_struct_rcu_cb);
    } else if old <= 0 {
        refcount_warn_saturate(t.add(TASK_USAGE), 3);
    }
}

/// Per-task initial processing.
unsafe extern "C" fn rcu_tasks_pertask(t: *mut c_void, hop: *mut c_void) {
    if t != current_task() && rcu_tasks_is_holdout(t) {
        get_task_struct(t);
        let nvcsw = read_u64(t.add(TASK_NVCSW));
        write_u64(t.add(TASK_RCU_TASKS_NVCSW), nvcsw);
        write_u8(t.add(TASK_RCU_TASKS_HOLDOUT), 1);
        list_add_c(t.add(TASK_RCU_TASKS_HOLDOUT_LIST), hop);
    }
}

/// list_add composition with __list_add_valid_or_report.
#[inline(always)]
unsafe fn list_add_c(new: *mut c_void, head: *mut c_void) {
    let next = read_ptr(head);
    if !__list_add_valid_or_report(new, head, next) {
        return;
    }
    write_ptr(next.add(8), new);
    write_ptr(new, next);
    write_ptr(new.add(8), head);
    write_ptr(head, new);
}

/// __list_del_entry composition with validation (used by list_del_init etc).
#[inline(always)]
unsafe fn list_del_entry_c(entry: *mut c_void) {
    if !__list_del_entry_valid_or_report(entry) {
        return;
    }
    let next = read_ptr(entry);
    let prev = read_ptr(entry.add(8));
    write_ptr(prev, next);
    write_ptr(next.add(8), prev);
}

/// list_del_init — validated removal then re-initialization.
#[inline(always)]
unsafe fn list_del_init_c(entry: *mut c_void) {
    list_del_entry_c(entry);
    write_ptr(entry, entry);
    write_ptr(entry.add(8), entry);
}

/// list_empty — head.next == head.
#[inline(always)]
unsafe fn list_empty_c(head: *mut c_void) -> bool {
    read_ptr(head) == head
}

/// Processing between scanning tasklist and draining the holdout list.
/// Exact list_for_each_entry_safe composition: t1 is the prefetched next
/// element; the pause path re-derives it after relocking through the tmp
/// placeholder node.
unsafe extern "C" fn rcu_tasks_postscan(hop: *mut c_void) {
    let rtsi = read_i32(&rcu_task_stall_info as *const c_int as *const c_void);

    // !TINY: arm the exit-stall timer.
    let expires = jiffies().wrapping_add(rtsi as i64 as u64);
    write_u64((&tasks_rcu_exit_stall_timer as *const c_void as *mut c_void).add(0x10), expires);
    add_timer(&tasks_rcu_exit_stall_timer as *const c_void as *mut c_void);

    let rcu_tasks_rtp = rtp();
    let mut cpu: c_int = -1;
    loop {
        cpu = cpumask_next(cpu);
        if cpu >= read_u32(&NR_CPU_IDS as *const c_uint as *const c_void) as c_int {
            break;
        }
        let mut j = jiffies().wrapping_add(1);
        let rtpcp = rtpcp_of(rcu_tasks_rtp, cpu);
        let mut tmp = [0u64; 2];
        let tmpp = tmp.as_mut_ptr() as *mut c_void;

        _raw_spin_lock_irq(rtpcp.add(PCPU_LOCK));
        let head = rtpcp.add(PCPU_EXIT_LIST);
        // pos/t1pos are raw list-node pointers (task+0x368 embedded member).
        let mut pos = read_ptr(head);
        let mut t1pos = read_ptr(pos);
        while pos != head {
            let t = (pos).sub(TASK_RCU_TASKS_EXIT_LIST);
            if list_empty_c(t.add(TASK_RCU_TASKS_HOLDOUT_LIST)) {
                rcu_tasks_pertask(t, hop);
            }
            // pause at least once per pair of jiffies (RT off)
            if !time_before(jiffies(), j) {
                // Keep our place in the list while pausing: insert tmp right
                // after t's own node, drop the lock, resched, relock.
                list_add_c(tmpp, t.add(TASK_RCU_TASKS_EXIT_LIST));
                _raw_spin_unlock_irq(rtpcp.add(PCPU_LOCK));
                cond_resched_c();
                _raw_spin_lock_irq(rtpcp.add(PCPU_LOCK));
                // t1 = list_entry(tmp.next, task, rcu_tasks_exit_list)
                t1pos = read_ptr(tmpp);
                list_del_entry_c(tmpp);
                j = jiffies().wrapping_add(1);
            }
            // loop-end advance: t = t1, t1 = next(t1)
            pos = t1pos;
            t1pos = read_ptr(pos);
        }
        _raw_spin_unlock_irq(rtpcp.add(PCPU_LOCK));
        let _ = &mut tmp;
    }

    timer_delete_sync(&tasks_rcu_exit_stall_timer as *const c_void as *mut c_void);
}

/// See if tasks are still holding out, complain if so.
unsafe fn check_holdout_task(t: *mut c_void, needreport: bool, firstreport: *mut bool) {
    if read_u8(t.add(TASK_RCU_TASKS_HOLDOUT)) == 0
        || read_u64(t.add(TASK_RCU_TASKS_NVCSW)) != read_u64(t.add(TASK_NVCSW))
        || !rcu_tasks_is_holdout(t)
    {
        write_u8(t.add(TASK_RCU_TASKS_HOLDOUT), 0);
        list_del_init_c(t.add(TASK_RCU_TASKS_HOLDOUT_LIST));
        put_task_struct(t);
        return;
    }
    rcu_request_urgent_qs_task(t);
    if !needreport {
        return;
    }
    if *firstreport {
        _printk(&fmt_stall_tasks as *const u8);
        *firstreport = false;
    }
    let cpu = read_i32(t.add(TASK_TASK_CPU));
    let idle_c = (read_u8(t.add(TASK_IDLEFLAG_BYTE)) & 0x2 != 0) as usize;
    _printk(
        &fmt_holdout_detail as *const u8,
        t,
        (*(&str_dotI as *const u8).add(idle_c)) as c_int,
        0x2e as c_int,
        read_u64(t.add(TASK_RCU_TASKS_NVCSW)),
        read_u64(t.add(TASK_NVCSW)),
        read_u8(t.add(TASK_RCU_TASKS_HOLDOUT)) as c_int,
        read_i32(t.add(TASK_RCU_TASKS_IDLE_CPU)),
        cpu,
    );
    sched_show_task(t);
}

const TASK_RCU_TASKS_IDLE_CPU: usize = 0x34c;

#[inline(always)]
unsafe fn tick_nohz_full_cpu(_cpu: c_int) -> bool {
    // CONFIG_NO_HZ_FULL unset: always false.
    false
}

/// Scan the holdout lists for tasks no longer holding out.
unsafe extern "C" fn check_all_holdout_tasks(hop: *mut c_void, needreport: bool, firstreport: *mut bool) {
    // list_for_each_entry_safe(t, t1, hop, rcu_tasks_holdout_list@0x350)
    let mut pos = read_ptr(hop);
    if pos == hop {
        return;
    }
    let mut t = (pos).sub(TASK_RCU_TASKS_HOLDOUT_LIST);
    loop {
        let nextpos = read_ptr(pos);
        let _t1 = (nextpos).sub(TASK_RCU_TASKS_HOLDOUT_LIST);
        check_holdout_task(t, needreport, firstreport);
        cond_resched_c();
        pos = nextpos;
        if pos == hop {
            break;
        }
        t = (pos).sub(TASK_RCU_TASKS_HOLDOUT_LIST);
    }
}

/// Finish off the Tasks-RCU grace period.
unsafe extern "C" fn rcu_tasks_postgp(_rtp: *mut c_void) {
    synchronize_rcu();
}

/// tasks_rcu_exit_stall — timer callback reporting stalled exit scans.
#[no_mangle]
pub unsafe extern "C" fn tasks_rcu_exit_stall_impl(_unused: *mut c_void) {
    let rtsi = read_i32(&rcu_task_stall_info as *const c_int as *const c_void);
    let rt = rtp();
    _printk(
        &fmt_exit_stall as *const u8,
        &funcname_exit_stall as *const u8,
        read_ptr(rt.add(RTP_KNAME)),
        read_u64(rt.add(RTP_TASKS_GP_SEQ)),
        tasks_gp_state_getname(rt),
        jiffies().wrapping_sub(read_u64(rt.add(RTP_GP_JIFFIES))),
    );
    _printk(&fmt_exit_stuck as *const u8);
    let expires = jiffies().wrapping_add(rtsi as i64 as u64);
    write_u64((&tasks_rcu_exit_stall_timer as *const c_void as *mut c_void).add(0x10), expires);
    add_timer(&tasks_rcu_exit_stall_timer as *const c_void as *mut c_void);
}

/// Wait for one RCU-tasks grace period — the core scan engine.
#[no_mangle]
pub unsafe extern "C" fn rcu_tasks_wait_gp_impl(rtp: *mut c_void) {
    // LIST_HEAD(holdouts) on stack
    let mut holdouts = [0u64; 2];
    let hop = holdouts.as_mut_ptr() as *mut c_void;
    write_ptr(hop, hop);
    write_ptr(hop.add(8), hop);

    set_tasks_gp_state(rtp, RTGS_PRE_WAIT_GP);
    let pregp: SimpleFuncT = core::mem::transmute(read_ptr(rtp.add(RTP_PREGP_FUNC)));
    pregp(hop);

    // Scan the task list for tasks not already voluntarily blocked.
    set_tasks_gp_state(rtp, RTGS_SCAN_TASKLIST);
    let pertask = read_ptr(rtp.add(RTP_PERTASK_FUNC));
    if !pertask.is_null() {
        preempt_disable(); // rcu_read_lock
        // for_each_process_thread composition:
        // tasks list at task+0x378; init_task anchor; thread scan through
        // signal@task+0x5d0, signal->thread_head@+0x10, thread_node@task+0x4f0.
        let init = &INIT_TASK as *const c_void as *mut c_void;
        let mut glist = read_ptr(init.add(0x378)); // init_task.tasks.next
        while glist != init.add(0x378) {
            let g = (glist).sub(0x378);
            // thread iteration
            let signal = read_ptr(g.add(0x5d0));
            let thead = signal.add(0x10); // &signal->thread_head
            let mut tlist = read_ptr(thead);
            while tlist != thead {
                let t = (tlist).sub(0x4f0);
                let pf: PreTaskFuncT = core::mem::transmute(pertask);
                pf(t as *mut c_void, hop);
                tlist = read_ptr(tlist);
            }
            glist = read_ptr(glist);
        }
        preempt_enable(); // rcu_read_unlock
    }

    set_tasks_gp_state(rtp, RTGS_POST_SCAN_TASKLIST);
    let postscan: SimpleFuncT = core::mem::transmute(read_ptr(rtp.add(RTP_POSTSCAN_FUNC)));
    postscan(hop);

    // Scan the holdout list until empty.
    let mut lastreport = jiffies();
    let mut lastinfo = lastreport;
    let mut rtsi = read_i32(&rcu_task_stall_info as *const c_int as *const c_void);
    let mut reported = false;

    // Start off with initial wait and slowly back off to 1 HZ wait.
    let mut fract = read_i32(rtp.add(RTP_INIT_FRACT));

    while !list_empty_c(hop) {
        // Slowly back off waiting for holdouts
        set_tasks_gp_state(rtp, RTGS_WAIT_SCAN_HOLDOUTS);
        schedule_timeout_idle(fract as i64);

        if fract < HZ as i32 {
            fract = fract.wrapping_add(1);
        }

        let rtst = read_i32(&rcu_task_stall_timeout as *const c_int as *const c_void);
        let needreport = rtst > 0 && time_after(jiffies(), lastreport.wrapping_add(rtst as i64 as u64));
        if needreport {
            lastreport = jiffies();
            reported = true;
        }
        let mut firstreport = true;
        // WARN_ON(signal_pending(current)) evaporates.
        set_tasks_gp_state(rtp, RTGS_SCAN_HOLDOUTS);
        let hf: HoldoutsFuncT = core::mem::transmute(read_ptr(rtp.add(RTP_HOLDOUTS_FUNC)));
        hf(hop, needreport, &mut firstreport);

        // Print pre-stall informational messages if needed.
        let j = jiffies();
        if rtsi > 0 && !reported && time_after(j, lastinfo.wrapping_add(rtsi as i64 as u64)) {
            lastinfo = j;
            rtsi = rtsi.wrapping_mul(read_i32(&rcu_task_stall_info_mult as *const c_int as *const c_void));
            _printk(
                &fmt_pre_stall as *const u8,
                &funcname_wait_gp as *const u8,
                read_ptr(rtp.add(RTP_KNAME)),
                read_u64(rtp.add(RTP_TASKS_GP_SEQ)),
                j.wrapping_sub(read_u64(rtp.add(RTP_GP_START))),
            );
        }
    }

    set_tasks_gp_state(rtp, RTGS_POST_GP);
    let postgp: SimpleFuncT = core::mem::transmute(read_ptr(rtp.add(RTP_POSTGP_FUNC)));
    postgp(rtp);
}

// ---------------------------------------------------------------------------
// Exported Tasks RCU flavor entry points.
// ---------------------------------------------------------------------------

/// call_rcu_tasks() — queue an RCU task-based grace-period callback.
#[no_mangle]
pub unsafe extern "C" fn call_rcu_tasks(rhp: *mut c_void, func: unsafe extern "C" fn(*mut c_void)) {
    call_rcu_tasks_generic(rhp, func, rtp());
}

/// synchronize_rcu_tasks — wait until an rcu-tasks grace period has elapsed.
#[no_mangle]
pub unsafe extern "C" fn synchronize_rcu_tasks() {
    synchronize_rcu_tasks_generic(rtp());
}

/// rcu_barrier_tasks — wait for in-flight call_rcu_tasks() callbacks.
#[no_mangle]
pub unsafe extern "C" fn rcu_barrier_tasks() {
    rcu_barrier_tasks_generic(rtp());
}

/// rcu_spawn_tasks_kthread — populate the flavor ops and spawn the kthread.
#[link_section = ".init.text"]
unsafe fn rcu_spawn_tasks_kthread() {
    let rt = rtp();
    write_i32(rt.add(RTP_GP_SLEEP), (HZ / 10) as i32);
    write_i32(rt.add(RTP_INIT_FRACT), (HZ / 10) as i32);
    if read_i32(&rcu_tasks_lazy_ms as *const c_int as *const c_void) >= 0 {
        let ms = read_i32(&rcu_tasks_lazy_ms as *const c_int as *const c_void) as c_uint;
        let j = __msecs_to_jiffies(ms);
        write_u64(rt.add(RTP_LAZY_JIFFIES), j);
    }
    write_ptr(rt.add(RTP_PREGP_FUNC), rcu_tasks_pregp_step as *mut c_void);
    write_ptr(rt.add(RTP_PERTASK_FUNC), rcu_tasks_pertask as *mut c_void);
    write_ptr(rt.add(RTP_POSTSCAN_FUNC), rcu_tasks_postscan as *mut c_void);
    write_ptr(rt.add(RTP_HOLDOUTS_FUNC), check_all_holdout_tasks as *mut c_void);
    write_ptr(rt.add(RTP_POSTGP_FUNC), rcu_tasks_postgp as *mut c_void);
    write_u32(rt.add(RTP_WAIT_STATE), TASK_IDLE as u32);
    rcu_spawn_tasks_kthread_generic(rt);
}

// ---------------------------------------------------------------------------
// Bootup oddness announcement.
// ---------------------------------------------------------------------------

/// Print any non-default Tasks RCU settings (inlined into the announcer).
#[link_section = ".init.text"]
unsafe fn rcu_tasks_bootup_oddness() {
    if read_i32(&rcu_task_stall_timeout as *const c_int as *const c_void) != (HZ * 60 * 10) as i32 {
        _printk(
            &fmt_task_stall_timeout as *const u8,
            read_i32(&rcu_task_stall_timeout as *const c_int as *const c_void),
        );
    }
    // clamp(rcu_task_stall_info_mult, 1, 10)
    let mult = read_i32(&rcu_task_stall_info_mult as *const c_int as *const c_void);
    let rtsimc = if mult < 1 {
        1
    } else if mult > 10 {
        10
    } else {
        mult
    };
    if rtsimc != mult {
        _printk(&fmt_info_mult_clamped as *const u8, rtsimc);
        write_i32(&rcu_task_stall_info_mult as *const c_int as *mut c_void, rtsimc);
    }
    _printk(&fmt_trampoline_enabled as *const u8);
}

/// Print any significant non-default boot-time settings.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn rcupdate_announce_bootup_oddness() {
    if read_i32(&RCU_NORMAL as *const c_int as *const c_void) != 0 {
        _printk(&fmt_no_exp_normal as *const u8);
    } else if read_i32(&rcu_normal_after_boot as *const c_int as *const c_void) != 0 {
        _printk(&fmt_no_exp_nab as *const u8);
    } else if read_i32(&RCU_EXPEDITED as *const c_int as *const c_void) != 0 {
        _printk(&fmt_all_exp as *const u8);
    }
    if read_i32(&RCU_CPU_STALL_SUPPRESS as *const c_int as *const c_void) != 0 {
        _printk(&fmt_stall_supp as *const u8);
    }
    if read_i32(&rcu_cpu_stall_timeout as *const c_int as *const c_void) != 21 {
        _printk(
            &fmt_stall_timeout as *const u8,
            read_i32(&rcu_cpu_stall_timeout as *const c_int as *const c_void),
        );
    }
    rcu_tasks_bootup_oddness();
}

// ---------------------------------------------------------------------------
// Torture-state printers.
// ---------------------------------------------------------------------------

/// Dump out rcutorture-relevant state common to all RCU-tasks flavors.
unsafe fn show_rcu_tasks_generic_gp_kthread(rtp: *mut c_void, s: *const u8) {
    let mut havecbs = false;
    let mut haveurgent = false;
    let mut haveurgentcbs = false;
    let mut havependtimer = false;

    let mut cpu: c_int = -1;
    loop {
        cpu = cpumask_next(cpu);
        if cpu >= read_u32(&NR_CPU_IDS as *const c_uint as *const c_void) as c_int {
            break;
        }
        let rtpcp = rtpcp_of(rtp, cpu);
        if !segcblist_empty(rtpcp.add(PCPU_CBLIST)) {
            havecbs = true;
        }
        if read_u32(rtpcp.add(PCPU_URGENT_GP)) != 0 {
            haveurgent = true;
        }
        if !segcblist_empty(rtpcp.add(PCPU_CBLIST)) && read_u32(rtpcp.add(PCPU_URGENT_GP)) != 0 {
            haveurgentcbs = true;
        }
        if timer_pending(rtpcp.add(PCPU_LAZY_TIMER)) {
            havependtimer = true;
        }
        if havecbs && haveurgent && haveurgentcbs && havependtimer {
            break;
        }
    }
    _printk(
        &fmts_gp_kthread as *const u8,
        read_ptr(rtp.add(RTP_KNAME)),
        tasks_gp_state_getname(rtp),
        read_i32(rtp.add(RTP_GP_STATE)),
        jiffies().wrapping_sub(read_u64(rtp.add(RTP_GP_JIFFIES))),
        rcu_seq_current(rtp.add(RTP_TASKS_GP_SEQ)),
        read_u64(rtp.add(RTP_N_IPIS)),
        (*(&str_dotk as *const u8).add((!read_ptr(rtp.add(RTP_KTHREAD_PTR)).is_null()) as usize)) as c_int,
        (*(&str_dotC as *const u8).add(havecbs as usize)) as c_int,
        (*(&str_dotu as *const u8).add(haveurgent as usize)) as c_int,
        (*(&str_dotU as *const u8).add(haveurgentcbs as usize)) as c_int,
        (*(&str_dotP as *const u8).add(havependtimer as usize)) as c_int,
        read_u64(rtp.add(RTP_LAZY_JIFFIES)),
        s,
    );
}

/// Classic-flavor wrapper.
#[no_mangle]
pub unsafe extern "C" fn show_rcu_tasks_classic_gp_kthread() {
    show_rcu_tasks_generic_gp_kthread(rtp(), &str_qqq as *const u8 as *const u8 /* replaced by empty */);
}

/// All-flavors wrapper — RUDE absent, so classic only.
#[no_mangle]
pub unsafe extern "C" fn show_rcu_tasks_gp_kthreads() {
    show_rcu_tasks_classic_gp_kthread();
}

/// Dump out more rcutorture-relevant state common to all RCU-tasks flavors.
unsafe fn rcu_tasks_torture_stats_print_generic(
    rtp: *mut c_void,
    tt: *const u8,
    tf: *const u8,
    tst: *const u8,
) {
    let j = jiffies();
    // cpumask_var_t cm — one u64 word on stack for NR_CPUS=2
    let mut cm: u64 = 0;
    let mut gotcb = false;

    _printk(
        &fmt_alert_gp as *const u8,
        tt,
        tf,
        tst,
        read_u64(rtp.add(RTP_TASKS_GP_SEQ)) as i64,
        j.wrapping_sub(read_u64(rtp.add(RTP_GP_START))),
        j.wrapping_sub(read_u64(rtp.add(RTP_GP_JIFFIES))),
        read_i32(rtp.add(RTP_GP_STATE)),
        tasks_gp_state_getname(rtp),
    );
    _printk(
        &fmt_shift_lim as *const u8,
        read_i32(rtp.add(RTP_ENQUEUE_SHIFT)),
        read_i32(rtp.add(RTP_ENQUEUE_LIM)),
        read_i32(rtp.add(RTP_DEQUEUE_LIM)),
        read_u64(rtp.add(RTP_DEQUEUE_GPSEQ)),
    );
    // zalloc_cpumask_var always succeeds composition-wise (GFP_KERNEL small
    // alloc); the mask is a single word here.
    let _ = &mut cm;
    _printk(&fmt_cb_counts as *const u8);
    let mut cpu: c_int = -1;
    loop {
        cpu = cpumask_next(cpu);
        if cpu >= read_u32(&NR_CPU_IDS as *const c_uint as *const c_void) as c_int {
            break;
        }
        let rtpcp = rtpcp_of(rtp, cpu);
        // cpumask_available(cm) is true (stack mask); collect holdout cpus.
        if !barrier_cb_is_done(rtpcp.add(PCPU_BARRIER_Q_HEAD)) {
            cm |= 1u64.wrapping_shl(cpu as u32);
        }
        let n = segcblist_n_cbs(rtpcp.add(PCPU_CBLIST));
        if n == 0 {
            continue;
        }
        _printk(&fmt_cb_one as *const u8, cpu, n);
        gotcb = true;
    }
    if gotcb {
        _printk(&fmt_cb_dot as *const u8);
    } else {
        _printk(&fmt_cb_none as *const u8);
    }
    _printk(
        &fmt_barrier_seq as *const u8,
        read_u64(rtp.add(RTP_BARRIER_Q_SEQ)),
        j.wrapping_sub(read_u64(rtp.add(RTP_BARRIER_Q_START))),
        atomic_read(rtp.add(RTP_BARRIER_Q_COUNT)),
    );
    if cm != 0 {
        _printk(&fmt_pbl as *const u8, 64 as c_int, &cm as *const u64);
    } else {
        _printk(&fmt_none_nobrace as *const u8);
    }
    // free_cpumask_var evaporates (stack mask).
}

/// Torture entry point.
#[no_mangle]
pub unsafe extern "C" fn rcu_tasks_torture_stats_print(tt: *const u8, tf: *const u8) {
    rcu_tasks_torture_stats_print_generic(rtp(), tt, tf, &str_qqq as *const u8);
}

/// get the tasks gp kthread.
#[no_mangle]
pub unsafe extern "C" fn get_rcu_tasks_gp_kthread() -> *mut c_void {
    read_ptr(rtp().add(RTP_KTHREAD_PTR))
}

/// gp data accessor.
#[no_mangle]
pub unsafe extern "C" fn rcu_tasks_get_gp_data(flags: *mut c_int, gp_seq: *mut u64) {
    write_i32(flags as *mut c_void, 0);
    let s = rcu_seq_current(rtp().add(RTP_TASKS_GP_SEQ));
    write_u64(gp_seq as *mut c_void, s);
}

// ---------------------------------------------------------------------------
// Exit path hooks.
// ---------------------------------------------------------------------------

/// Protect against tasklist scan blind spot while the task is exiting.
#[no_mangle]
pub unsafe extern "C" fn exit_tasks_rcu_start() {
    let t = current_task();
    // WARN_ON_ONCE(!list_empty(&t->rcu_tasks_exit_list)) evaporates.
    preempt_disable();
    let rtpcp = this_rtpcp(rtp());
    write_i32(t.add(TASK_RCU_TASKS_EXIT_CPU), smp_processor_id_c());
    let flags = _raw_spin_lock_irqsave(rtpcp.add(PCPU_LOCK));
    // WARN_ON_ONCE(!rtpcp->rtp_exit_list.next) evaporates.
    list_add_c(t.add(TASK_RCU_TASKS_EXIT_LIST), rtpcp.add(PCPU_EXIT_LIST));
    _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
    preempt_enable();
}

/// Remove the task from the exit list once do_exit() is non-preemptible.
#[no_mangle]
pub unsafe extern "C" fn exit_tasks_rcu_finish() {
    let t = current_task();
    // WARN_ON_ONCE(list_empty(...)) evaporates.
    let cpu = read_i32(t.add(TASK_RCU_TASKS_EXIT_CPU));
    let rtpcp = rtpcp_of(rtp(), cpu);
    let flags = _raw_spin_lock_irqsave(rtpcp.add(PCPU_LOCK));
    list_del_init_c(t.add(TASK_RCU_TASKS_EXIT_LIST));
    _raw_spin_unlock_irqrestore(rtpcp.add(PCPU_LOCK), flags);
}

// ---------------------------------------------------------------------------
// Initialization.
// ---------------------------------------------------------------------------

/// tasks_cblist_init_generic — early per-cpu callback list setup.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn tasks_cblist_init_generic() {
    // lockdep_assert_irqs_disabled and WARN_ON(num_online_cpus() > 1)
    // evaporate; only the flavor init remains.
    let _ = read_i32(&NUM_ONLINE_CPUS as *const c_int as *const c_void);
    cblist_init_generic(rtp());
}

/// rcu_init_tasks_generic — core_initcall composition.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn rcu_init_tasks_generic_impl() {
    rcu_spawn_tasks_kthread();
    // rcu_tasks_initiate_self_tests evaporates (PROVE_RCU unset).
}
