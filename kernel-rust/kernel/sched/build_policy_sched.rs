// SPDX-License-Identifier: GPL-2.0-only
//! Shared scheduler-private helpers for the build_policy inclusion modules.
//!
//! These helpers are the Rust spelling of the small `sched.h` inlines that
//! upstream shares textually between idle/rt/deadline/syscalls.  Cross-object
//! operations (rq clocking, core migration, cpupri, hrtimer, rbtree, plist)
//! deliberately remain extern calls into their owning scheduler/library units;
//! they are not reimplemented here.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

use super::build_policy_abi as abi;

pub(crate) type TaskPtr = *mut bindings::task_struct;
pub(crate) type RqPtr = *mut abi::RunqueueMirror;

pub(crate) const TIF_NEED_RESCHED: c_ulong = 1 << 4;
pub(crate) const INT_MIN: c_int = c_int::MIN;
pub(crate) const REFCOUNT_SATURATED: c_int = c_int::MIN;
pub(crate) const LIST_POISON1: usize = 0x100;
pub(crate) const LIST_POISON2: usize = 0x200;

#[repr(C)]
pub(crate) struct UpdateUtilData {
    pub(crate) func: Option<unsafe extern "C" fn(data: *mut UpdateUtilData, time: u64, flags: c_uint)>,
}

unsafe extern "C" {
    pub(crate) static sysctl_sched_features: c_uint;
    pub(crate) static sched_asym_cpucapacity: bindings::static_key_false;
    pub(crate) static cpufreq_update_util_data: *mut UpdateUtilData;
    pub(crate) static jiffies: c_ulong;

    pub(crate) fn _task_rq_lock(p: TaskPtr, rf: *mut abi::RqFlags) -> RqPtr;
    pub(crate) fn update_curr_common(rq: RqPtr) -> i64;
    pub(crate) fn update_rq_clock(rq: RqPtr);
    pub(crate) fn resched_curr(rq: RqPtr);
    pub(crate) fn sched_change_begin(p: TaskPtr, flags: c_uint) -> *mut c_void;
    pub(crate) fn sched_change_end(ctx: *mut c_void);
    pub(crate) fn set_cpus_allowed_common(p: TaskPtr, ctx: *mut abi::AffinityContext);
    pub(crate) fn __set_cpus_allowed_ptr(p: TaskPtr, ctx: *mut abi::AffinityContext) -> c_int;
    pub(crate) fn __setscheduler_class(policy: c_int, prio: c_int) -> *const bindings::sched_class;
    pub(crate) fn set_load_weight(p: TaskPtr, update: bool);
    pub(crate) fn __setparam_fair(p: TaskPtr, attr: *const abi::SchedAttr);
    pub(crate) fn set_task_cpu(p: TaskPtr, cpu: c_uint);
    pub(crate) fn task_sched_runtime(p: TaskPtr) -> u64;
    pub(crate) fn wakeup_preempt(rq: RqPtr, p: TaskPtr, flags: c_int);
    pub(crate) fn activate_task(rq: RqPtr, p: TaskPtr, flags: c_int);
    pub(crate) fn deactivate_task(rq: RqPtr, p: TaskPtr, flags: c_int);
    pub(crate) fn schedule();
    pub(crate) fn schedule_idle();
    pub(crate) fn sched_get_rd(rd: *mut abi::RootDomain);
    pub(crate) fn sched_put_rd(rd: *mut abi::RootDomain);
    pub(crate) fn cpupri_set(cpupri: *mut abi::Cpupri, cpu: c_int, newpri: c_int);
    pub(crate) fn cpupri_find(cpupri: *mut abi::Cpupri, p: TaskPtr, lowest_mask: *mut bindings::cpumask) -> c_int;
    pub(crate) fn cpupri_find_fitness(
        cpupri: *mut abi::Cpupri,
        p: TaskPtr,
        lowest_mask: *mut bindings::cpumask,
        fitness_fn: Option<unsafe extern "C" fn(TaskPtr, c_int) -> bool>,
    ) -> c_int;
    pub(crate) fn cpumask_any_and_distribute(a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_uint;
    pub(crate) fn cpumask_any_distribute(mask: *const bindings::cpumask) -> c_uint;
    pub(crate) fn stop_one_cpu_nowait(
        cpu: c_int,
        fn_: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        arg: *mut c_void,
        work: *mut c_void,
    ) -> c_int;
    pub(crate) fn push_cpu_stop(arg: *mut c_void) -> c_int;
    pub(crate) fn splice_balance_callbacks(rq: RqPtr) -> *mut abi::BalanceCallback;
    pub(crate) fn irq_work_queue_on(work: *mut bindings::irq_work, cpu: c_int);
    pub(crate) fn hrtimer_setup(
        timer: *mut bindings::hrtimer,
        function: Option<unsafe extern "C" fn(*mut bindings::hrtimer) -> bindings::hrtimer_restart>,
        clock_id: bindings::clockid_t,
        mode: bindings::hrtimer_mode,
    );
    pub(crate) fn hrtimer_start_range_ns(
        timer: *mut bindings::hrtimer,
        tim: bindings::ktime_t,
        delta_ns: u64,
        mode: bindings::hrtimer_mode,
    );
    pub(crate) fn hrtimer_try_to_cancel(timer: *mut bindings::hrtimer) -> c_int;
    pub(crate) fn hrtimer_active(timer: *const bindings::hrtimer) -> c_int;
    pub(crate) fn hrtimer_cb_get_time(timer: *const bindings::hrtimer) -> bindings::ktime_t;
    pub(crate) fn hrtimer_forward(timer: *mut bindings::hrtimer, now: bindings::ktime_t, interval: bindings::ktime_t) -> u64;
    pub(crate) fn rb_insert_color(node: *mut bindings::rb_node, root: *mut bindings::rb_root);
    pub(crate) fn rb_erase(node: *mut bindings::rb_node, root: *mut bindings::rb_root);
    pub(crate) fn rb_next(node: *const bindings::rb_node) -> *mut bindings::rb_node;
    pub(crate) fn plist_add(node: *mut bindings::plist_node, head: *mut bindings::plist_head);
    pub(crate) fn plist_del(node: *mut bindings::plist_node, head: *mut bindings::plist_head);
    pub(crate) fn __list_add_valid_or_report(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) -> bool;
    pub(crate) fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    pub(crate) fn refcount_warn_saturate(r: *mut bindings::refcount_t, t: bindings::refcount_saturation_type);
    pub(crate) fn call_rcu(head: *mut bindings::callback_head, func: bindings::rcu_callback_t);
    pub(crate) fn __put_task_struct_rcu_cb(head: *mut bindings::callback_head);
    pub(crate) fn arch_scale_cpu_capacity(cpu: c_int) -> c_ulong;
    /// x86 per-cpu frequency scale storage read inline by
    /// arch_scale_freq_capacity(); it is not an extern function in the oracle.
    pub(crate) static arch_freq_scale: c_ulong;
    pub(crate) fn arch_scale_freq_ref(cpu: c_int) -> c_ulong;
    pub(crate) fn to_ratio(period: u64, runtime: u64) -> u64;
    pub(crate) fn nr_iowait_cpu(cpu: c_int) -> c_int;
    pub(crate) fn sched_smt_present() -> bool;
    pub(crate) fn __sw_hweight64(w: u64) -> c_int;
    pub(crate) fn __update_idle_core(rq: RqPtr) -> u64;
    pub(crate) fn update_rq_avg_idle(rq: RqPtr);
    pub(crate) fn inc_dl_tasks_cs(p: TaskPtr);
    pub(crate) fn dec_dl_tasks_cs(p: TaskPtr);
    pub(crate) fn dump_stack();
    pub(crate) fn _printk(fmt: *const core::ffi::c_char, ...);
    pub(crate) fn _printk_deferred(fmt: *const core::ffi::c_char, ...);
    pub(crate) fn sched_clock_tick();
    pub(crate) fn ktime_get() -> bindings::ktime_t;
    pub(crate) fn housekeeping_enabled(type_: c_int) -> bool;
    pub(crate) fn housekeeping_cpumask(type_: c_int) -> *const bindings::cpumask;
    pub(crate) fn cpuset_cpus_allowed_locked(p: TaskPtr, mask: *mut bindings::cpumask);
    pub(crate) fn print_dl_rq(m: *mut c_void, cpu: c_int, dl_rq: *mut abi::DlRunqueue);
    pub(crate) fn cap_task_setnice(p: TaskPtr, nice: c_int) -> c_int;
    pub(crate) fn cap_task_setscheduler(p: TaskPtr) -> c_int;
    pub(crate) fn find_task_by_vpid(pid: c_int) -> TaskPtr;
    pub(crate) fn cpuset_lock();
    pub(crate) fn cpuset_unlock();
    pub(crate) fn cpuset_cpus_allowed(p: TaskPtr, mask: *mut bindings::cpumask);
    pub(crate) fn balance_callbacks(rq: RqPtr, head: *mut abi::BalanceCallback);
    pub(crate) fn jiffies_to_timespec64(jiffies: c_ulong, value: *mut bindings::timespec64);
    pub(crate) fn put_timespec64(ts: *const bindings::timespec64, uaddr: *mut c_void) -> c_int;
    pub(crate) fn _copy_from_user(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong;
    pub(crate) fn _copy_to_user(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong;
    pub(crate) fn check_zeroed_user(from: *const c_void, size: c_ulong) -> c_int;
    pub(crate) fn __kmalloc_cache_node_noprof(cache: *mut c_void, flags: c_uint, node: c_int, size: c_ulong) -> *mut c_void;
    pub(crate) static kmalloc_caches: c_void;
    pub(crate) fn kfree(ptr: *const c_void);
}

/// Test TIF_NEED_RESCHED in task thread_info flags.
#[inline(never)]
#[export_name = "test_tsk_need_resched"]
pub(crate) unsafe fn test_tsk_need_resched(p: TaskPtr) -> bool {
    core::ptr::read_volatile(core::ptr::addr_of!((*p).thread_info.flags)) & TIF_NEED_RESCHED != 0
}

/// CONFIG_JUMP_LABEL unset sched_feat bit test in sysctl_sched_features.
#[inline(always)]
pub(crate) unsafe fn sched_feat(bit: u32) -> bool {
    core::ptr::read_volatile(core::ptr::addr_of!(sysctl_sched_features)) & (1u32 << bit) != 0
}

/// static_key_false count test in the !JUMP_LABEL composition.
#[inline(always)]
pub(crate) unsafe fn static_key_false_enabled(key: *const bindings::static_key_false) -> bool {
    abi::atomic_read(key.cast::<c_int>()) > 0
}

#[inline(always)]
pub(crate) unsafe fn sched_asym_cpucap_active() -> bool {
    static_key_false_enabled(core::ptr::addr_of!(sched_asym_cpucapacity))
}

/// Per-CPU object access: percpu virtual base plus __per_cpu_offset[cpu].
#[inline(always)]
pub(crate) unsafe fn per_cpu_ptr<T>(symbol: *const T, cpu: c_int) -> *mut T {
    let off = abi::per_cpu_offset_read(cpu);
    (symbol as usize).wrapping_add(off) as *mut T
}

/// Per-CPU object access for the current CPU.
#[inline(always)]
pub(crate) unsafe fn this_cpu_ptr<T>(symbol: *const T) -> *mut T {
    let off = abi::this_cpu_off_read();
    (symbol as usize).wrapping_add(off) as *mut T
}

/// x86 `arch_scale_freq_capacity(cpu)` — inline `per_cpu(arch_freq_scale, cpu)`.
#[inline(always)]
pub(crate) unsafe fn arch_scale_freq_capacity(cpu: c_int) -> c_ulong {
    core::ptr::read_volatile(per_cpu_ptr(core::ptr::addr_of!(arch_freq_scale), cpu))
}

#[inline(always)]
pub(crate) unsafe fn cpu_of(rq: RqPtr) -> c_int {
    (*rq).cpu
}

/// Upstream cpufreq_update_util inline.
#[inline(always)]
pub(crate) unsafe fn cpufreq_update_util(rq: RqPtr, flags: c_uint) {
    let slot = per_cpu_ptr(core::ptr::addr_of!(cpufreq_update_util_data), cpu_of(rq));
    let data = core::ptr::read_volatile(slot);
    abi::barrier();
    if !data.is_null() {
        if let Some(func) = (*data).func {
            func(data, abi::rq_clock(rq), flags);
        }
    }
}

/// add_nr_running/sub_nr_running — active no-trace, no-NO_HZ_FULL expansion.
/// They are ordinary rq-lock-serialized dword RMWs, not atomic instructions.
#[inline(never)]
#[export_name = "add_nr_running"]
pub(crate) unsafe fn add_nr_running(rq: RqPtr, count: c_uint) {
    let prev_nr = (*rq).nr_running;
    (*rq).nr_running = prev_nr.wrapping_add(count);
    if prev_nr < 2 && (*rq).nr_running >= 2 {
        let rd = (*rq).rd;
        if !(*rd).overloaded {
            (*rd).overloaded = true;
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn sub_nr_running(rq: RqPtr, count: c_uint) {
    (*rq).nr_running = (*rq).nr_running.wrapping_sub(count);
}

#[inline(always)]
pub(crate) unsafe fn sched_rt_runnable(rq: RqPtr) -> bool {
    (*rq).rt.rt_queued != 0
}

#[inline(always)]
pub(crate) unsafe fn sched_dl_runnable(rq: RqPtr) -> bool {
    (*rq).dl.dl_nr_running != 0
}

#[inline(always)]
pub(crate) unsafe fn sched_stop_runnable(rq: RqPtr) -> bool {
    !(*rq).stop.is_null() && task_on_rq_queued((*rq).stop)
}

#[inline(always)]
pub(crate) unsafe fn task_is_blocked(_p: TaskPtr) -> bool {
    // CONFIG_SCHED_PROXY_EXEC is inactive in this kernel.
    false
}

#[inline(always)]
pub(crate) unsafe fn task_rq_lock(p: TaskPtr, rf: *mut abi::RqFlags) -> RqPtr {
    _task_rq_lock(p, rf)
}

/// Exact x86-64 mulq/divq composition for mul_u64_u64_div_u64.
#[inline(always)]
pub(crate) unsafe fn mul_u64_u64_div_u64(a: u64, b: u64, d: u64) -> u64 {
    let lo = a;
    let _hi: u64;
    let out: u64;
    core::arch::asm!(
        "mulq {b}",
        "divq {d}",
        inout("rax") lo => out,
        out("rdx") _hi,
        b = in(reg) b,
        d = in(reg) d,
        options(att_syntax, nostack),
    );
    out
}

/// Exact x86-64 mul_u64_u32_div composition.
#[inline(always)]
pub(crate) unsafe fn mul_u64_u32_div(a: u64, mul: u32, div: u32) -> u64 {
    mul_u64_u64_div_u64(a, mul as u64, div as u64)
}

/// Exact x86-64 signed `cqto; idivq` composition for `div64_s64` on a
/// 64-bit kernel.  The oracle relies on the CPU division exception for invalid
/// divisors; there is no software panic branch to mirror.
#[inline(always)]
pub(crate) unsafe fn div64_s64_machine(a: i64, d: i64) -> i64 {
    let out: i64;
    let _rem: i64;
    core::arch::asm!(
        "cqto",
        "idivq {d}",
        inout("rax") a => out,
        out("rdx") _rem,
        d = in(reg) d,
        options(att_syntax, nostack),
    );
    out
}

/// Exact signed 32-bit `cdq; idivl` composition used by the root-domain
/// bandwidth split arithmetic.
#[inline(always)]
pub(crate) unsafe fn div_s32_machine(a: i32, d: i32) -> i32 {
    let out: i32;
    let _rem: i32;
    core::arch::asm!(
        "cdq",
        "idivl {d:e}",
        inout("rax") a => out,
        out("rdx") _rem,
        d = in(reg) d,
        options(att_syntax, nostack),
    );
    out
}

/* ---------------- list_head composition ---------------- */

#[inline(always)]
pub(crate) unsafe fn init_list_head(list: *mut bindings::list_head) {
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), list);
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).prev), list);
}

#[inline(always)]
pub(crate) unsafe fn __list_add(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) {
    if !__list_add_valid_or_report(new, prev, next) {
        return;
    }
    (*next).prev = new;
    (*new).next = next;
    (*new).prev = prev;
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
}

#[inline(always)]
pub(crate) unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    let next = (*head).next;
    __list_add(new, head, next);
}

#[inline(always)]
pub(crate) unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    let prev = (*head).prev;
    __list_add(new, prev, head);
}

#[inline(never)]
#[export_name = "__list_del_entry"]
pub(crate) unsafe fn __list_del_entry(entry: *mut bindings::list_head) {
    if !__list_del_entry_valid_or_report(entry) {
        return;
    }
    let prev = (*entry).prev;
    let next = (*entry).next;
    (*next).prev = prev;
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
}

#[inline(always)]
pub(crate) unsafe fn list_del_init(entry: *mut bindings::list_head) {
    __list_del_entry(entry);
    init_list_head(entry);
}

#[inline(always)]
pub(crate) unsafe fn list_move(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    __list_del_entry(list);
    list_add(list, head);
}

#[inline(always)]
pub(crate) unsafe fn list_move_tail(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    __list_del_entry(list);
    list_add_tail(list, head);
}

#[inline(always)]
pub(crate) unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head
}

/// container_of by byte offset.
#[inline(always)]
pub(crate) unsafe fn container_of<T>(ptr: *mut c_void, offset: usize) -> *mut T {
    (ptr as *mut u8).sub(offset) as *mut T
}

/* ---------------- rbtree cached helpers ---------------- */

#[inline(always)]
pub(crate) unsafe fn rb_first_cached(root: *const bindings::rb_root_cached) -> *mut bindings::rb_node {
    (*root).rb_leftmost
}

#[inline(always)]
pub(crate) unsafe fn rb_insert_color_cached(node: *mut bindings::rb_node, root: *mut bindings::rb_root_cached, leftmost: bool) {
    let mut newleftmost = core::ptr::null_mut();
    if leftmost {
        newleftmost = node;
    }
    rb_insert_color(node, core::ptr::addr_of_mut!((*root).rb_root));
    if !newleftmost.is_null() {
        (*root).rb_leftmost = newleftmost;
    }
}

#[inline(always)]
pub(crate) unsafe fn rb_erase_cached(node: *mut bindings::rb_node, root: *mut bindings::rb_root_cached) -> *mut bindings::rb_node {
    let mut leftmost = core::ptr::null_mut();
    if (*root).rb_leftmost == node {
        leftmost = rb_next(node);
        (*root).rb_leftmost = leftmost;
    }
    rb_erase(node, core::ptr::addr_of_mut!((*root).rb_root));
    leftmost
}

#[inline(always)]
pub(crate) unsafe fn rb_add_cached(node: *mut bindings::rb_node, tree: *mut bindings::rb_root_cached, less: unsafe fn(*mut bindings::rb_node, *const bindings::rb_node) -> bool) -> *mut bindings::rb_node {
    let mut link = core::ptr::addr_of_mut!((*tree).rb_root.rb_node);
    let mut parent = core::ptr::null_mut::<bindings::rb_node>();
    let mut leftmost = true;
    while !(*link).is_null() {
        parent = *link;
        if less(node, parent) {
            link = core::ptr::addr_of_mut!((*parent).rb_left);
        } else {
            link = core::ptr::addr_of_mut!((*parent).rb_right);
            leftmost = false;
        }
    }
    rb_link_node(node, parent, link);
    rb_insert_color_cached(node, tree, leftmost);
    if leftmost { node } else { core::ptr::null_mut() }
}

#[inline(always)]
pub(crate) unsafe fn rb_link_node(node: *mut bindings::rb_node, parent: *mut bindings::rb_node, link: *mut *mut bindings::rb_node) {
    (*node).__rb_parent_color = parent as c_ulong;
    (*node).rb_left = core::ptr::null_mut();
    (*node).rb_right = core::ptr::null_mut();
    *link = node;
}

/* ---------------- task reference counting ---------------- */

#[inline(always)]
pub(crate) unsafe fn atomic_fetch_add_relaxed(i: c_int, ptr: *mut c_int) -> c_int {
    let mut addend = i;
    core::arch::asm!(
        "lock xaddl {0:e}, ({1})",
        inout(reg) addend,
        in(reg) ptr,
        options(att_syntax, nostack),
    );
    addend
}

#[inline(always)]
pub(crate) unsafe fn atomic_fetch_sub_release(i: c_int, ptr: *mut c_int) -> c_int {
    // LOCKed xadd provides the required release semantics on x86.
    atomic_fetch_add_relaxed(-i, ptr)
}

#[inline(never)]
#[export_name = "refcount_inc"]
pub(crate) unsafe fn refcount_inc_exact(r: *mut bindings::refcount_t) {
    let refs = r.cast::<c_int>();
    let old = atomic_fetch_add_relaxed(1, refs);
    if old == 0 {
        refcount_warn_saturate(r, bindings::refcount_saturation_type_REFCOUNT_ADD_UAF);
    } else if old < 0 || old.wrapping_add(1) < 0 {
        refcount_warn_saturate(r, bindings::refcount_saturation_type_REFCOUNT_ADD_OVF);
    }
}

#[inline(always)]
pub(crate) unsafe fn refcount_dec_and_test_exact(r: *mut bindings::refcount_t) -> bool {
    let refs = r.cast::<c_int>();
    let old = atomic_fetch_sub_release(1, refs);
    if old == 1 {
        // x86 control-dependency acquire is a compiler barrier only here.
        abi::barrier();
        return true;
    }
    if old <= 0 {
        refcount_warn_saturate(r, bindings::refcount_saturation_type_REFCOUNT_SUB_UAF);
    }
    false
}

#[inline(always)]
pub(crate) unsafe fn get_task_struct(p: TaskPtr) {
    refcount_inc_exact(core::ptr::addr_of_mut!((*p).usage));
}

#[inline(never)]
#[export_name = "put_task_struct"]
pub(crate) unsafe fn put_task_struct(p: TaskPtr) {
    if refcount_dec_and_test_exact(core::ptr::addr_of_mut!((*p).usage)) {
        call_rcu(
            core::ptr::addr_of_mut!((*p).rcu),
            Some(__put_task_struct_rcu_cb),
        );
    }
}

/* ---------------- small utility inlines ---------------- */

#[inline(never)]
#[export_name = "get_push_task"]
pub(crate) unsafe fn get_push_task(rq: RqPtr) -> TaskPtr {
    let p = (*rq).curr;
    if (*rq).push_busy != 0 || (*p).nr_cpus_allowed == 1 || is_migration_disabled(p) {
        return core::ptr::null_mut();
    }
    (*rq).push_busy = 1;
    get_task_struct(p);
    p
}

#[inline(always)]
pub(crate) unsafe fn is_migration_disabled(p: TaskPtr) -> bool {
    (*p).migration_disabled != 0
}

#[inline(always)]
pub(crate) unsafe fn hweight64(w: u64) -> c_int {
    __sw_hweight64(w)
}

#[inline(always)]
pub(crate) unsafe fn cpumask_weight(mask: *const bindings::cpumask) -> c_int {
    hweight64((abi::cpumask_word(mask) as u64) & (abi::cpumask_valid_mask() as u64))
}

#[inline(always)]
pub(crate) fn clamp_i32(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo { lo } else if v > hi { hi } else { v }
}

#[inline(always)]
pub(crate) fn div_round_up_u64(v: u64, d: u64) -> u64 {
    v.wrapping_add(d - 1) / d
}

#[inline(always)]
pub(crate) unsafe fn warn_once_already(already: *mut u8) -> bool {
    if core::ptr::read_volatile(already) != 0 {
        return true;
    }
    core::ptr::write_volatile(already, 1);
    false
}

/// WARN_ON in the active CONFIG_BUG=n composition evaluates the condition
/// and returns it, but emits no diagnostic/trap edge.  Explicit BUG/BUG_ON
/// sites are different: x86 retains the UD2 machine form for those.
#[inline(always)]
pub(crate) unsafe fn warn_on(condition: bool) -> bool {
    condition
}

/// WARN_ON_ONCE has the same CONFIG_BUG=n expansion as WARN_ON.  In
/// particular it must not allocate a `.data..once` guard byte.
#[inline(always)]
pub(crate) unsafe fn warn_on_once(condition: bool, _once_cell: *mut u8) -> bool {
    warn_on(condition)
}

/// `rt_task_fits_capacity` with UCLAMP_TASK unset: always true.
#[inline(never)]
#[export_name = "rt_task_fits_capacity"]
pub(crate) unsafe fn rt_task_fits_capacity(_p: TaskPtr, _cpu: c_int) -> bool {
    true
}

/// `dl_task_fits_capacity` exact inline.
#[inline(always)]
pub(crate) unsafe fn dl_task_fits_capacity(p: TaskPtr, cpu: c_int) -> bool {
    let cap = arch_scale_cpu_capacity(cpu);
    cap >= ((*p).dl.dl_density >> (abi::BW_SHIFT - abi::SCHED_CAPACITY_SHIFT)) as c_ulong
}

/// to_ratio fallback semantics used by DL server bandwidth scaling.
#[inline(always)]
pub(crate) unsafe fn ratio_mul(v: u64, ratio: u64) -> u64 {
    (v.wrapping_mul(ratio)) >> abi::BW_SHIFT
}

/// sched_dl_entity bitfield access helpers.
#[inline(always)]
pub(crate) unsafe fn dlse_get_throttled(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_throttled_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_throttled(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_throttled_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_yielded(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_yielded_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_yielded(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_yielded_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_non_contending(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_non_contending_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_non_contending(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_non_contending_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_overrun(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_overrun_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_overrun(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_overrun_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_server(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_server_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_server(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_server_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_server_active(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_server_active_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_server_active(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_server_active_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_defer(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_defer_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_defer(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_defer_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_defer_armed(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_defer_armed_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_defer_armed(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_defer_armed_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_defer_running(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_defer_running_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_defer_running(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_defer_running_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_defer_idle(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_defer_idle_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_defer_idle(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_defer_idle_raw(dl_se, v as c_uint)
}
#[inline(always)]
pub(crate) unsafe fn dlse_get_bw_attached(dl_se: *mut bindings::sched_dl_entity) -> bool {
    bindings::sched_dl_entity::dl_bw_attached_raw(dl_se) != 0
}
#[inline(always)]
pub(crate) unsafe fn dlse_set_bw_attached(dl_se: *mut bindings::sched_dl_entity, v: bool) {
    bindings::sched_dl_entity::set_dl_bw_attached_raw(dl_se, v as c_uint)
}


/* ---------------- scheduler-shared task, cpumask, and lock helpers ---------------- */

#[inline(always)]
pub(crate) unsafe fn smp_processor_id() -> c_int {
    let cpu: u32;
    core::arch::asm!(
        "movl %gs:cpu_number(%rip), {out:e}",
        out = out(reg) cpu,
        options(att_syntax, nostack, readonly),
    );
    cpu as c_int
}


#[inline(always)]
pub(crate) unsafe fn task_cpu(p: TaskPtr) -> c_int {
    core::ptr::read_volatile(core::ptr::addr_of!((*p).thread_info.cpu)) as c_int
}

#[inline(always)]
pub(crate) unsafe fn task_rq(p: TaskPtr) -> RqPtr {
    abi::cpu_rq(task_cpu(p))
}

#[inline(always)]
pub(crate) unsafe fn task_current(rq: RqPtr, p: TaskPtr) -> bool {
    (*rq).curr == p
}

#[inline(always)]
pub(crate) unsafe fn task_current_donor(rq: RqPtr, p: TaskPtr) -> bool {
    (*rq).curr == p
}

#[inline(always)]
pub(crate) unsafe fn task_on_cpu(_rq: RqPtr, p: TaskPtr) -> bool {
    (*p).on_cpu != 0
}

#[inline(always)]
pub(crate) unsafe fn task_on_rq_queued(p: TaskPtr) -> bool {
    core::ptr::read_volatile(core::ptr::addr_of!((*p).on_rq)) == 1
}


#[inline(always)]
pub(crate) unsafe fn rt_task(p: TaskPtr) -> bool {
    (*p).prio < abi::MAX_RT_PRIO as c_int && (*p).prio >= 0
}

#[inline(always)]
pub(crate) unsafe fn dl_task(p: TaskPtr) -> bool {
    (*p).prio < 0
}

/// LOCKed bit-test-and-set, returning the old bit.
#[inline(always)]
pub(crate) unsafe fn lock_bts_qword(bit: c_ulong, word: *mut c_ulong) -> bool {
    let old: u8;
    core::arch::asm!(
        "lock btsq {2}, ({1})",
        "setc {0}",
        out(reg_byte) old,
        in(reg) word,
        in(reg) bit,
        options(att_syntax, nostack),
    );
    old != 0
}

/// LOCKed bit-test-and-reset, returning the old bit.
#[inline(always)]
pub(crate) unsafe fn lock_btr_qword(bit: c_ulong, word: *mut c_ulong) -> bool {
    let old: u8;
    core::arch::asm!(
        "lock btrq {2}, ({1})",
        "setc {0}",
        out(reg_byte) old,
        in(reg) word,
        in(reg) bit,
        options(att_syntax, nostack),
    );
    old != 0
}

#[inline(always)]
pub(crate) unsafe fn bit_test_qword(bit: c_ulong, word: *const c_ulong) -> bool {
    (core::ptr::read_volatile(word) & 1u64.wrapping_shl((bit & 63) as u32) as c_ulong) != 0
}

#[inline(always)]
pub(crate) unsafe fn __set_bit_qword(bit: c_ulong, word: *mut c_ulong) {
    *word |= 1u64.wrapping_shl((bit & 63) as u32) as c_ulong;
}

#[inline(always)]
pub(crate) unsafe fn __clear_bit_qword(bit: c_ulong, word: *mut c_ulong) {
    *word &= !(1u64.wrapping_shl((bit & 63) as u32) as c_ulong);
}

#[inline(always)]
pub(crate) unsafe fn cpumask_test_cpu(cpu: c_int, mask: *const bindings::cpumask) -> bool {
    cpu >= 0 && (abi::cpumask_word(mask) & 1u64.wrapping_shl(cpu as u32) as c_ulong) != 0
}

#[inline(always)]
pub(crate) unsafe fn cpumask_set_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    let _ = lock_bts_qword(cpu as c_ulong, mask.cast::<c_ulong>());
}

#[inline(always)]
pub(crate) unsafe fn cpumask_clear_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    let _ = lock_btr_qword(cpu as c_ulong, mask.cast::<c_ulong>());
}

#[inline(always)]
pub(crate) unsafe fn __cpumask_set_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    __set_bit_qword(cpu as c_ulong, mask.cast::<c_ulong>());
}

#[inline(always)]
pub(crate) unsafe fn __cpumask_clear_cpu(cpu: c_int, mask: *mut bindings::cpumask) {
    __clear_bit_qword(cpu as c_ulong, mask.cast::<c_ulong>());
}

#[inline(always)]
pub(crate) unsafe fn cpumask_empty(mask: *const bindings::cpumask) -> bool {
    abi::cpumask_word(mask) & abi::cpumask_valid_mask() == 0
}

#[inline(always)]
pub(crate) unsafe fn cpumask_and(dst: *mut bindings::cpumask, a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    let v = abi::cpumask_word(a) & abi::cpumask_word(b) & abi::cpumask_valid_mask();
    *dst.cast::<c_ulong>() = v;
    v != 0
}

/// NR_CPUS=2 inline cpumask iteration helper.  The callback style is avoided;
/// callers use next_cpumask_bit(mask, previous).
#[inline(always)]
pub(crate) unsafe fn cpumask_next(prev_plus_one_start: c_int, mask: *const bindings::cpumask) -> c_int {
    let valid = abi::cpumask_word(mask) & abi::cpumask_valid_mask();
    let mut cpu = prev_plus_one_start;
    while cpu < abi::NR_CPUS as c_int {
        if (valid & 1u64.wrapping_shl(cpu as u32) as c_ulong) != 0 {
            return cpu;
        }
        cpu = cpu.wrapping_add(1);
    }
    abi::NR_CPUS as c_int
}

#[inline(always)]
pub(crate) unsafe fn plist_head_empty(head: *const bindings::plist_head) -> bool {
    list_empty(core::ptr::addr_of!((*head).node_list))
}

#[inline(always)]
pub(crate) unsafe fn plist_node_init(node: *mut bindings::plist_node, prio: c_int) {
    (*node).prio = prio;
    init_list_head(core::ptr::addr_of_mut!((*node).prio_list));
    init_list_head(core::ptr::addr_of_mut!((*node).node_list));
}

#[inline(always)]
pub(crate) unsafe fn plist_first_entry_task(head: *const bindings::plist_head) -> TaskPtr {
    let node = container_of::<bindings::plist_node>(
        (*head).node_list.next.cast::<c_void>(),
        core::mem::offset_of!(bindings::plist_node, node_list),
    );
    container_of::<bindings::task_struct>(node.cast::<c_void>(), core::mem::offset_of!(bindings::task_struct, pushable_tasks))
}

#[inline(always)]
pub(crate) unsafe fn plist_next_task(pos: TaskPtr) -> TaskPtr {
    let node = core::ptr::addr_of_mut!((*pos).pushable_tasks);
    let next_link = (*node).node_list.next;
    let next_node = container_of::<bindings::plist_node>(next_link.cast::<c_void>(), core::mem::offset_of!(bindings::plist_node, node_list));
    container_of::<bindings::task_struct>(next_node.cast::<c_void>(), core::mem::offset_of!(bindings::task_struct, pushable_tasks))
}

#[inline(always)]
pub(crate) unsafe fn plist_entry_is_head(pos: TaskPtr, head: *const bindings::plist_head) -> bool {
    core::ptr::addr_of_mut!((*pos).pushable_tasks.node_list) as *mut bindings::list_head == core::ptr::addr_of!((*head).node_list) as *mut bindings::list_head
}


pub(crate) const SCHED_FEAT_RT_PUSH_IPI_BIT: c_ulong = 18;


/// queue_balance_callback — intrusive callback list under the rq lock.
#[inline(always)]
pub(crate) unsafe fn queue_balance_callback(
    rq: RqPtr,
    head: *mut abi::BalanceCallback,
    func: unsafe extern "C" fn(*mut abi::RunqueueMirror),
) {
    unsafe extern "C" {
        static balance_push_callback: c_void;
    }
    if !(*head).next.is_null()
        || (*rq).balance_callback == core::ptr::addr_of!(balance_push_callback) as *mut c_void
    {
        return;
    }
    (*head).func = Some(func);
    (*head).next = (*rq).balance_callback.cast::<abi::BalanceCallback>();
    (*rq).balance_callback = head.cast::<c_void>();
}

#[inline(always)]
pub(crate) unsafe fn double_rq_clock_clear_update(rq1: RqPtr, rq2: RqPtr) {
    (*rq1).clock_update_flags &= 0x1 | 0x2;
    (*rq2).clock_update_flags &= 0x1 | 0x2;
}

/// PREEMPTION=y fair double_lock_balance expansion: always drop/reacquire.
#[inline(always)]
pub(crate) unsafe fn double_lock_balance(this_rq: RqPtr, busiest: RqPtr) -> c_int {
    abi::double_lock_balance(this_rq, busiest)
}

#[inline(always)]
pub(crate) unsafe fn double_unlock_balance(this_rq: RqPtr, busiest: RqPtr) {
    abi::double_unlock_balance(this_rq, busiest);
}

#[inline(never)]
#[export_name = "move_queued_task_locked"]
pub(crate) unsafe fn move_queued_task_locked(src_rq: RqPtr, dst_rq: RqPtr, task: TaskPtr) {
    deactivate_task(src_rq, task, 0);
    set_task_cpu(task, cpu_of(dst_rq) as c_uint);
    activate_task(dst_rq, task, 0);
    wakeup_preempt(dst_rq, task, 0);
}

#[inline(always)]
pub(crate) unsafe fn task_is_pushable(rq: RqPtr, p: TaskPtr, cpu: c_int) -> bool {
    !task_on_cpu(rq, p) && cpumask_test_cpu(cpu, core::ptr::addr_of!((*p).cpus_mask))
}

#[inline(always)]
pub(crate) unsafe fn rq_unpin_lock(rq: RqPtr, rf: *mut abi::RqFlags) {
    if (*rq).clock_update_flags > 0x2 {
        (*rf).clock_update_flags = 0x4;
    }
}

#[inline(always)]
pub(crate) unsafe fn rq_repin_lock(rq: RqPtr, rf: *mut abi::RqFlags) {
    (*rq).clock_update_flags |= (*rf).clock_update_flags;
}

/// Exact sched_find_first_bit for the two-word, 100-bit RT bitmap.
#[inline(never)]
#[export_name = "sched_find_first_bit"]
pub(crate) unsafe fn sched_find_first_bit(bitmap: *const c_ulong) -> c_int {
    let w0 = core::ptr::read_volatile(bitmap) as u64;
    if w0 != 0 {
        return w0.trailing_zeros() as c_int;
    }
    let w1 = core::ptr::read_volatile(bitmap.add(1)) as u64;
    (w1.trailing_zeros() + 64) as c_int
}

#[inline(always)]
pub(crate) unsafe fn bug_ud2() -> ! {
    core::arch::asm!("ud2", options(noreturn, nostack));
}

/// Upstream `in_interrupt()` for the active x86 preempt-count layout.
///
/// HAS_SEPARATE_PREEMPT_RESCHED_BITS=y widens NMI_MASK to bits 28..31, so the
/// union of softirq, hardirq-disable, hardirq, and NMI bits is 0xff00ff00.
/// The load is the same sign-extending per-CPU dword load emitted by the C
/// oracle; only the low dword participates in the mask test.
#[inline(always)]
pub(crate) unsafe fn in_interrupt() -> bool {
    let pc: u64;
    core::arch::asm!(
        "movslq %gs:__preempt_count(%rip), {out}",
        out = out(reg) pc,
        options(att_syntax, nostack, readonly),
    );
    (pc as u32) & 0xff00_ff00 != 0
}


/* ---------------- deadline-oriented small helpers ---------------- */

pub(crate) const HK_TYPE_DOMAIN: c_int = 1;
pub(crate) const TASK_ON_RQ_MIGRATING_VAL: u8 = 2;
pub(crate) const SCHED_FLAG_SUGOV_VAL: u32 = 0x1000_0000;
pub(crate) const SCHED_DL_FLAGS_VAL: u32 = bindings::SCHED_FLAG_RECLAIM | bindings::SCHED_FLAG_DL_OVERRUN | SCHED_FLAG_SUGOV_VAL;
pub(crate) const RUNTIME_INF_VAL: u64 = u64::MAX;

#[inline(always)]
pub(crate) unsafe fn ktime_get_ns() -> u64 {
    ktime_get() as u64
}

#[inline(always)]
pub(crate) fn dl_time_before(a: u64, b: u64) -> bool {
    (a.wrapping_sub(b) as i64) < 0
}

#[inline(always)]
pub(crate) fn cap_scale(v: u64, s: c_ulong) -> u64 {
    (v.wrapping_mul(s as u64)) >> abi::SCHED_CAPACITY_SHIFT
}

#[inline(always)]
pub(crate) unsafe fn idle_rq(rq: RqPtr) -> bool {
    (*rq).curr == (*rq).idle && (*rq).nr_running == 0 && (*rq).ttwu_pending == 0
}

#[inline(always)]
pub(crate) unsafe fn task_on_rq_migrating(p: TaskPtr) -> bool {
    core::ptr::read_volatile(core::ptr::addr_of!((*p).on_rq)) == TASK_ON_RQ_MIGRATING_VAL
}

#[inline(always)]
pub(crate) unsafe fn task_has_dl_policy(p: TaskPtr) -> bool {
    (*p).policy == bindings::SCHED_DEADLINE
}

#[inline(always)]
pub(crate) fn dl_policy(policy: c_uint) -> bool {
    policy == bindings::SCHED_DEADLINE
}

#[inline(always)]
pub(crate) unsafe fn rb_empty_node(node: *const bindings::rb_node) -> bool {
    (*node).__rb_parent_color == node as c_ulong
}

#[inline(always)]
pub(crate) unsafe fn rb_clear_node(node: *mut bindings::rb_node) {
    (*node).__rb_parent_color = node as c_ulong;
}

#[inline(always)]
pub(crate) unsafe fn rb_empty_root(root: *const bindings::rb_root) -> bool {
    (*root).rb_node.is_null()
}

#[inline(always)]
pub(crate) unsafe fn hrtimer_is_queued(timer: *const bindings::hrtimer) -> bool {
    core::ptr::read_volatile(core::ptr::addr_of!((*timer).is_queued))
}

#[inline(always)]
pub(crate) unsafe fn hrtimer_start(timer: *mut bindings::hrtimer, tim: bindings::ktime_t, mode: bindings::hrtimer_mode) {
    hrtimer_start_range_ns(timer, tim, 0, mode);
}

#[inline(always)]
pub(crate) unsafe fn hrtimer_forward_now(timer: *mut bindings::hrtimer, interval: bindings::ktime_t) -> u64 {
    hrtimer_forward(timer, hrtimer_cb_get_time(timer), interval)
}

#[inline(always)]
pub(crate) unsafe fn cpumask_intersects(a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    abi::cpumask_word(a) & abi::cpumask_word(b) & abi::cpumask_valid_mask() != 0
}

#[inline(always)]
pub(crate) unsafe fn cpumask_weight_and(a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_int {
    // bitmap_weight_and(..., small_const_nbits(2)) lowers to
    // hweight_long(word1 & word2 & 3), whose 64-bit implementation is the
    // externally owned __sw_hweight64 in this kernel configuration.
    hweight64((abi::cpumask_word(a) & abi::cpumask_word(b) & abi::cpumask_valid_mask()) as u64)
}

#[inline(always)]
pub(crate) fn cpumask_weight_bits(w: c_ulong) -> c_int {
    unsafe { hweight64(w as u64) }
}

#[inline(always)]
pub(crate) unsafe fn cpumask_andnot(dst: *mut bindings::cpumask, a: *const bindings::cpumask, b: *const bindings::cpumask) {
    *dst.cast::<c_ulong>() = abi::cpumask_word(a) & !abi::cpumask_word(b) & abi::cpumask_valid_mask();
}

#[inline(always)]
pub(crate) unsafe fn cpumask_first_and(a: *const bindings::cpumask, b: *const bindings::cpumask) -> c_int {
    let w = abi::cpumask_word(a) & abi::cpumask_word(b) & abi::cpumask_valid_mask();
    if w == 0 { abi::NR_CPUS as c_int } else { (w as u64).trailing_zeros() as c_int }
}

#[inline(always)]
pub(crate) unsafe fn rq_clock_skip_update(rq: RqPtr) {
    (*rq).clock_update_flags |= 0x1;
}

#[inline(always)]
pub(crate) unsafe fn printk_deferred_once(msg: *const core::ffi::c_char) {
    // printk_once uses a .data..once guard upstream.  These diagnostics are
    // rare invariant notifications; centralized once-state is emitted by the
    // caller modules when exact object layout requires it.  With CONFIG_BUG=n
    // most WARN paths disappear, but these explicit messages remain.
    _printk_deferred(msg);
}

#[inline(always)]
pub(crate) unsafe fn sched_class_update_curr(rq: RqPtr) {
    let class = (*(*rq).curr).sched_class;
    let fptr = (*abi::class_mirror(class)).slots[abi::SC_UPDATE_CURR];
    let f: unsafe extern "C" fn(*mut abi::RunqueueMirror) = core::mem::transmute(fptr);
    f(rq);
}


/// Mirror of private struct sched_change_ctx in kernel/sched/core.c.
#[repr(C)]
pub(crate) struct SchedChangeCtxMirror {
    pub(crate) prio: u64,
    pub(crate) p: TaskPtr,
    pub(crate) class: *const bindings::sched_class,
    pub(crate) flags: c_int,
    pub(crate) queued: bool,
    pub(crate) running: bool,
    pub(crate) _pad: [u8; 2],
}
const _: () = assert!(core::mem::size_of::<SchedChangeCtxMirror>() == 32);

#[inline(always)]
pub(crate) unsafe fn task_nice(p: TaskPtr) -> c_int {
    (*p).static_prio.wrapping_sub(120)
}

#[inline(always)]
pub(crate) fn nice_to_prio(nice: c_int) -> c_int {
    nice.wrapping_add(120)
}

#[inline(always)]
pub(crate) unsafe fn task_rlimit(p: TaskPtr, limit: usize) -> c_ulong {
    core::ptr::read_volatile(core::ptr::addr_of!((*(*p).signal).rlim[limit].rlim_cur))
}

#[inline(always)]
pub(crate) unsafe fn sched_class_yield_to(class: *const bindings::sched_class, rq: RqPtr, p: TaskPtr) -> bool {
    let fptr = (*abi::class_mirror(class)).slots[abi::SC_YIELD_TO_TASK];
    if fptr.is_null() { return false; }
    // struct sched_class::yield_to_task is a bool callback.  Keeping the
    // callback type boolean is part of the ABI: the oracle consumes %al as a
    // strict 0/1 value rather than treating an arbitrary int in %eax as the
    // yield result.
    let f: unsafe extern "C" fn(RqPtr, TaskPtr) -> bool = core::mem::transmute(fptr);
    f(rq, p)
}

#[inline(always)]
pub(crate) unsafe fn sched_class_yield(class: *const bindings::sched_class, rq: RqPtr) {
    // Unlike yield_to_task/get_rr_interval, upstream do_sched_yield invokes
    // sched_class::yield_task unconditionally.  Do not add a Rust-only null
    // guard here: the idle class intentionally leaves this member clear and
    // the upstream machine interface preserves that faulting behavior.
    let fptr = (*abi::class_mirror(class)).slots[abi::SC_YIELD_TASK];
    let f: unsafe extern "C" fn(RqPtr) = core::mem::transmute(fptr);
    f(rq);
}

#[inline(always)]
pub(crate) unsafe fn sched_class_rr_interval(class: *const bindings::sched_class, rq: RqPtr, p: TaskPtr) -> c_uint {
    let fptr = (*abi::class_mirror(class)).slots[abi::SC_GET_RR_INTERVAL];
    if fptr.is_null() { return 0; }
    let f: unsafe extern "C" fn(RqPtr, TaskPtr) -> c_uint = core::mem::transmute(fptr);
    f(rq, p)
}


#[inline(always)]
pub(crate) unsafe fn task_sched_reset_on_fork(p: TaskPtr) -> bool {
    bindings::task_struct::sched_reset_on_fork_raw(p) != 0
}

#[inline(always)]
pub(crate) unsafe fn task_set_sched_reset_on_fork(p: TaskPtr, v: bool) {
    bindings::task_struct::set_sched_reset_on_fork_raw(p, v as c_uint)
}

#[inline(always)]
pub(crate) unsafe fn cpumask_size_bytes() -> c_uint {
    (abi::nr_cpu_ids_value() as c_uint)
        .wrapping_add(63)
        .wrapping_div(64)
        .wrapping_mul(8)
}
