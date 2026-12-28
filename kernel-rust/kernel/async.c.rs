// SPDX-License-Identifier: GPL-2.0-only
//! Exact Rust transcription of kernel/async.c (Linux 7.3.7) — the
//! asynchronous function-call machinery used for boot-time parallel
//! driver probing.
//!
//! Object-verified composition resolutions (ground truth: pristine
//! clang-23 object disassembly; full inventory in
//! evidence/kernel-async/EVIDENCE.md):
//! - spin_lock_irqsave/irqrestore: banked pass-through to the exported
//!   _raw_spin_* symbols embodying the full preempt/irq chain exactly.
//! - CONFIG_LOCKDEP-off: `__init_work` is an empty header inline — zero
//!   code; the exported symbol exists but is not called here (pristine
//!   reloc inventory confirmed). INIT_WORK = data/entry/func assignments.
//! - CONFIG_DEBUG_LIST=y: `__list_add_valid_or_report` /
//!   `__list_del_entry_valid_or_report` are live conditional guards on
//!   every list insertion/deletion — exact ordering transcribed.
//! - kzalloc(sizeof(async_entry), gfp): constant-size fast path through
//!   the kmem_buckets kmalloc chain — composition-exact C shim
//!   (rust/helpers/async.c) compiling the literal upstream expression,
//!   same-LLVM folding guaranteed (precedent: iov_iter kmalloc_objs).
//! - pr_debug = no_printk collapse: arguments dead — but
//!   `calltime = ktime_get()` is a real statement outside pr_debug and
//!   survives exactly; mirrored expression structure lets the identical
//!   LLVM elimination logic reproduce upstream's surviving-call count.
//! - wait_event: batch-0200 banked composition (pre-check fast path,
//!   prepare-first loop, TASK_UNINTERRUPTIBLE folding); state is c_int
//!   — object-verified (`movl $0x2, %edx` in the pristine object).
//! - wake_up: `__wake_up(wq, TASK_NORMAL=3, 1, NULL)` exact — object-
//!   verified immediate constants.
//! - current_wq_worker: in_task() && PF_WQ_WORKER ? kthread_data : NULL.
//! - dev_to_node: composition-exact C shim for the config-sensitive
//!   device layout.
//! - BUG_ON: zero-code collapse banked. Exports are EXPORT_SYMBOL_GPL
//!   exactly (SYS-EXPORT-GPL corrective — see REMAINING_ISSUES.md).

#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

extern "C" {
    #[link_name = "_raw_spin_lock_irqsave"]
    fn raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    #[link_name = "_raw_spin_unlock_irqrestore"]
    fn raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn __list_add_valid_or_report(new: *mut bindings::list_head,
                                  prev: *mut bindings::list_head,
                                  next: *mut bindings::list_head) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn rust_helper_kzalloc_async_entry(flags: c_uint) -> *mut c_void;
    fn kfree(ptr: *const c_void);
    fn rust_helper_atomic_read(v: *const bindings::atomic_t) -> c_int;
    fn rust_helper_atomic_inc(v: *mut bindings::atomic_t);
    fn rust_helper_atomic_dec(v: *mut bindings::atomic_t);
    fn queue_work_node(node: c_int, wq: *mut bindings::workqueue_struct,
                       work: *mut bindings::work_struct) -> bool;
    fn alloc_workqueue_noprof(fmt: *const u8, flags: c_uint, max_active: c_int, ...) -> *mut bindings::workqueue_struct;
    fn workqueue_set_min_active(wq: *mut bindings::workqueue_struct, max_active: c_int);
    fn ktime_get() -> i64;
    fn __wake_up(wq_head: *mut bindings::wait_queue_head, mode: c_uint, nr_exclusive: c_int,
                 key: *mut c_void);
    fn schedule();
    fn kthread_data(k: *mut bindings::task_struct) -> *mut c_void;
    fn rust_helper_dev_to_node(dev: *mut bindings::device) -> c_int;
    fn init_wait_entry(wq_entry: *mut bindings::wait_queue_entry, flags: c_int);
    fn prepare_to_wait_event(wq_head: *mut bindings::wait_queue_head,
                             wq_entry: *mut bindings::wait_queue_entry, state: c_int) -> c_int;
    fn finish_wait(wq_head: *mut bindings::wait_queue_head, wq_entry: *mut bindings::wait_queue_entry);
}

const GFP_KERNEL: c_uint = 0x0c0;
const GFP_ATOMIC: c_uint = 2080; // bindgen-verified exact value
const MAX_WORK: c_int = 32768;
const ASYNC_COOKIE_MAX: u64 = u64::MAX; // ULLONG_MAX exactly
const WQ_UNBOUND: c_uint = 1 << 1;
const WQ_DFL_ACTIVE: c_int = 1024; // WQ_MAX_ACTIVE/2 = 2048/2 exact
const PF_WQ_WORKER: c_uint = 32;   // bindgen-verified
const TASK_UNINTERRUPTIBLE_C: c_int = 0x0002;
const TASK_NORMAL: c_uint = 3; // object-verified immediate in wake_up tail call
const WORK_OFFQ_POOL_SHIFT: u64 = 21; // enum-chain exact: FLAG_BITS(4)+OFFQ_FLAG_BITS(1)+DISABLE_BITS(16)
const WORK_OFFQ_POOL_NONE: u64 = (1u64 << 31) - 1; // POOL_BITS = min(64-21,31) = 31
const WORK_STRUCT_NO_POOL: i64 = (WORK_OFFQ_POOL_NONE << WORK_OFFQ_POOL_SHIFT) as i64;
const NMI_HARDIRQ_SOFTIRQ_MASK: u32 = (0xf << 28) | (0xf << 24) | (1 << 8);

/// async_cookie_t is u64 upstream (typedef u64 — include/linux/async.h).
pub type AsyncCookie = u64;
/// async_func_t exact signature.
pub type AsyncFunc = Option<unsafe extern "C" fn(data: *mut c_void, cookie: AsyncCookie)>;

/// struct async_entry — exact layout reconstruction (bindgen-absent,
/// file-internal type). Field offsets object-verified against pristine
/// accesses: domain_list@0, global_list@16, work@32 (data@32, entry@40,
/// func@56), cookie@64, func@72, data@80, domain@88; sizeof = 96.
#[repr(C)]
pub struct AsyncEntry {
    /// Domain pending-list node.
    pub domain_list: bindings::list_head,
    /// Global pending-list node.
    pub global_list: bindings::list_head,
    /// The work item.
    pub work: bindings::work_struct,
    /// Sequence cookie.
    pub cookie: AsyncCookie,
    /// Callback.
    pub func: AsyncFunc,
    /// Callback data.
    pub data: *mut c_void,
    /// Owning domain.
    pub domain: *mut AsyncDomain,
}

/// struct async_domain — exact layout: pending list + bitfield word.
/// `unsigned registered:1` is bit 0 of the little-endian u32 at offset
/// 16; only ever read (never written) in this file.
#[repr(C)]
pub struct AsyncDomain {
    /// Pending entries.
    pub pending: bindings::list_head,
    /// Bitfield word; bit 0 = registered.
    pub bitfield: c_uint,
}

/// async_global_pending — LIST_HEAD static, exact self-referential
/// initializer composition (rustc acceptance established batch 0206).
static mut ASYNC_GLOBAL_PENDING: bindings::list_head = bindings::list_head {
    next: core::ptr::addr_of_mut!(ASYNC_GLOBAL_PENDING),
    prev: core::ptr::addr_of_mut!(ASYNC_GLOBAL_PENDING),
};

/// async_dfl_domain — exact ASYNC_DOMAIN composition: self-referential
/// pending head, registered = 1.
static mut ASYNC_DFL_DOMAIN: AsyncDomain = AsyncDomain {
    pending: bindings::list_head {
        next: unsafe { core::ptr::addr_of_mut!(ASYNC_DFL_DOMAIN.pending) },
        prev: unsafe { core::ptr::addr_of_mut!(ASYNC_DFL_DOMAIN.pending) },
    },
    bitfield: 1,
};

/// async_lock — DEFINE_SPINLOCK zero-init composition exact.
static mut ASYNC_LOCK: bindings::raw_spinlock_t = unsafe { core::mem::zeroed() };

/// async_wq — NULL initially.
static mut ASYNC_WQ: *mut bindings::workqueue_struct = core::ptr::null_mut();

/// async_done — DECLARE_WAIT_QUEUE_HEAD composition exact: zeroed
/// spinlock + self-referential head (batch-0200 banked shape).
static mut ASYNC_DONE: bindings::wait_queue_head = bindings::wait_queue_head {
    lock: unsafe { core::mem::zeroed() },
    head: bindings::list_head {
        next: unsafe { core::ptr::addr_of_mut!(ASYNC_DONE.head) },
        prev: unsafe { core::ptr::addr_of_mut!(ASYNC_DONE.head) },
    },
};

/// entry_count — zero-init atomic exactly.
static mut ENTRY_COUNT: bindings::atomic_t = bindings::atomic_t { counter: 0 };

/// next_cookie — starts at 1 exactly.
static mut NEXT_COOKIE: AsyncCookie = 1;

/// microseconds_since — exact: ktime_to_ns(ktime_sub(now, start)) >> 10,
/// wrapping s64 arithmetic (ktime arithmetic is plain s64 in this config).
unsafe fn microseconds_since(start: i64) -> i64 {
    unsafe {
        let now = ktime_get();
        now.wrapping_sub(start) >> 10
    }
}

/// list_empty — exact: READ_ONCE(head->next) == head.
#[inline]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

/// list_first_entry(&domain->pending, async_entry, domain_list) —
/// exact byte arithmetic; domain_list at offset 0.
#[inline]
unsafe fn list_first_entry_domain(domain: *mut AsyncDomain) -> *mut AsyncEntry {
    unsafe { (*domain).pending.next as *mut AsyncEntry }
}

/// list_first_entry(&async_global_pending, async_entry, global_list) —
/// exact: global_list at offset 16.
#[inline]
unsafe fn list_first_entry_global() -> *mut AsyncEntry {
    unsafe {
        (ASYNC_GLOBAL_PENDING.next as *mut u8).sub(16) as *mut AsyncEntry
    }
}

/// lowest_in_progress — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn lowest_in_progress(domain: *mut AsyncDomain) -> AsyncCookie {
    unsafe {
        let mut first: *mut AsyncEntry = core::ptr::null_mut();
        let mut ret = ASYNC_COOKIE_MAX;
        let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!(ASYNC_LOCK));

        if !domain.is_null() {
            if !list_empty(core::ptr::addr_of!((*domain).pending)) {
                first = list_first_entry_domain(domain);
            }
        } else if !list_empty(core::ptr::addr_of!(ASYNC_GLOBAL_PENDING)) {
            first = list_first_entry_global();
        }

        if !first.is_null() {
            ret = (*first).cookie;
        }

        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!(ASYNC_LOCK), flags);
        ret
    }
}

/// __list_del — exact ordering/volatility: next->prev = prev (plain),
/// then WRITE_ONCE(prev->next, next).
#[inline]
unsafe fn list_del_raw(prev: *mut bindings::list_head, next: *mut bindings::list_head) {
    unsafe {
        (*next).prev = prev;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
    }
}

/// INIT_LIST_HEAD — exact inline.
#[inline]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    unsafe {
        (*list).next = list;
        (*list).prev = list;
    }
}

/// list_del_init — exact with the live DEBUG_LIST guard. The validity
/// gate scopes ONLY the unlink (upstream's early return is inner to
/// __list_del_entry); INIT_LIST_HEAD executes unconditionally exactly —
/// object-verified control flow in the pristine async.o (the je skips
/// only the unlink block).
#[inline]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            list_del_raw((*entry).prev, (*entry).next);
        }
        init_list_head(entry);
    }
}

/// __list_add — exact ordering/volatility with the live DEBUG_LIST
/// guard: validity gate, then next->prev = new; new->next = next;
/// new->prev = prev; WRITE_ONCE(prev->next, new).
#[inline]
unsafe fn list_add_raw(new: *mut bindings::list_head, prev: *mut bindings::list_head,
                       next: *mut bindings::list_head) {
    unsafe {
        if !__list_add_valid_or_report(new, prev, next) {
            return;
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = prev;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
    }
}

/// list_add_tail — exact: __list_add(new, head->prev, head).
#[inline]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe { list_add_raw(new, (*head).prev, head) }
}

/// async_run_entry_fn — exact; container_of(work, async_entry, work)
/// with work at byte offset 32 (object-verified).
unsafe extern "C" fn async_run_entry_fn(work: *mut bindings::work_struct) {
    unsafe {
        let entry = (work as *mut u8).sub(32) as *mut AsyncEntry;

        // 1) run (and print duration). The leading pr_debug is dead
        // exactly; calltime = ktime_get() is a real surviving statement.
        let calltime = ktime_get();

        // Unconditional indirect call exactly as upstream (object-
        // verified: no NULL test on entry->func).
        let f: unsafe extern "C" fn(*mut c_void, AsyncCookie) =
            core::mem::transmute((*entry).func);
        f((*entry).data, (*entry).cookie);

        // Trailing pr_debug dead exactly: no_printk's argument context is
        // unreachable — upstream eliminates even the non-pure ktime_get
        // inside microseconds_since (object-verified: exactly one
        // surviving ktime_get in this function). Mirrored with an
        // unreachable context, same zero-code result.
        if false {
            let _ = microseconds_since(calltime);
        }

        // 2) remove self from the pending queues.
        let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!(ASYNC_LOCK));
        list_del_init(core::ptr::addr_of_mut!((*entry).domain_list));
        list_del_init(core::ptr::addr_of_mut!((*entry).global_list));

        // 3) free the entry.
        kfree(entry as *const c_void);
        rust_helper_atomic_dec(core::ptr::addr_of_mut!(ENTRY_COUNT));

        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!(ASYNC_LOCK), flags);

        // 4) wake up any waiters — __wake_up(wq, TASK_NORMAL, 1, NULL).
        __wake_up(core::ptr::addr_of_mut!(ASYNC_DONE), TASK_NORMAL, 1, core::ptr::null_mut());
    }
}

/// __async_schedule_node_domain — exact.
unsafe fn async_schedule_node_domain_internal(func: AsyncFunc, data: *mut c_void,
                                              node: c_int, domain: *mut AsyncDomain,
                                              entry: *mut AsyncEntry) -> AsyncCookie {
    unsafe {
        init_list_head(core::ptr::addr_of_mut!((*entry).domain_list));
        init_list_head(core::ptr::addr_of_mut!((*entry).global_list));
        // INIT_WORK, LOCKDEP-off exact: no __init_work call (empty
        // inline); data = WORK_DATA_INIT() direct assignment, then
        // INIT_LIST_HEAD(entry), then func assignment.
        (*entry).work.data = bindings::atomic_long_t { counter: WORK_STRUCT_NO_POOL };
        init_list_head(core::ptr::addr_of_mut!((*entry).work.entry));
        (*entry).work.func = Some(async_run_entry_fn);
        (*entry).func = func;
        (*entry).data = data;
        (*entry).domain = domain;

        let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!(ASYNC_LOCK));

        // Allocate cookie and queue — chained assignment exact:
        // newcookie = entry->cookie = next_cookie++.
        let v = NEXT_COOKIE;
        (*entry).cookie = v;
        let newcookie = v;
        NEXT_COOKIE = v.wrapping_add(1);

        list_add_tail(core::ptr::addr_of_mut!((*entry).domain_list),
                      core::ptr::addr_of_mut!((*domain).pending));
        if (*domain).bitfield & 1 != 0 {
            list_add_tail(core::ptr::addr_of_mut!((*entry).global_list),
                          core::ptr::addr_of_mut!(ASYNC_GLOBAL_PENDING));
        }

        rust_helper_atomic_inc(core::ptr::addr_of_mut!(ENTRY_COUNT));
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!(ASYNC_LOCK), flags);

        // Schedule for execution.
        queue_work_node(node, ASYNC_WQ, core::ptr::addr_of_mut!((*entry).work));

        newcookie
    }
}

/// async_schedule_node_domain — exact including the synchronous-fallback
/// ordering: kfree BEFORE the cookie allocation, unconditional func call.
#[no_mangle]
pub unsafe extern "C" fn async_schedule_node_domain(func: AsyncFunc, data: *mut c_void,
                                                    node: c_int, domain: *mut AsyncDomain) -> AsyncCookie {
    unsafe {
        // Allow irq-off callers — kzalloc_obj(struct async_entry,
        // GFP_ATOMIC) via the composition-exact shim.
        let entry = rust_helper_kzalloc_async_entry(GFP_ATOMIC) as *mut AsyncEntry;

        // Out of memory or too much work pending — execute synchronously.
        if entry.is_null() || rust_helper_atomic_read(core::ptr::addr_of!(ENTRY_COUNT)) > MAX_WORK {
            kfree(entry as *const c_void);
            let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!(ASYNC_LOCK));
            let v = NEXT_COOKIE;
            let newcookie = v;
            NEXT_COOKIE = v.wrapping_add(1);
            raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!(ASYNC_LOCK), flags);

            // Low on memory — run synchronously, unconditional call exact.
            let f: unsafe extern "C" fn(*mut c_void, AsyncCookie) = core::mem::transmute(func);
            f(data, newcookie);
            return newcookie;
        }

        async_schedule_node_domain_internal(func, data, node, domain, entry)
    }
}

kernel::export_c_symbol_gpl!(async_schedule_node_domain);

/// async_schedule_node — exact.
#[no_mangle]
pub unsafe extern "C" fn async_schedule_node(func: AsyncFunc, data: *mut c_void, node: c_int) -> AsyncCookie {
    unsafe { async_schedule_node_domain(func, data, node, core::ptr::addr_of_mut!(ASYNC_DFL_DOMAIN)) }
}

kernel::export_c_symbol_gpl!(async_schedule_node);

/// async_schedule_dev_nocall — exact; NOT exported upstream.
#[no_mangle]
pub unsafe extern "C" fn async_schedule_dev_nocall(func: AsyncFunc, dev: *mut bindings::device) -> bool {
    unsafe {
        // kzalloc_obj(struct async_entry) — default_gfp() composition is
        // GFP_KERNEL exactly.
        let entry = rust_helper_kzalloc_async_entry(GFP_KERNEL) as *mut AsyncEntry;

        // Give up if there is no memory or too much work.
        if entry.is_null() || rust_helper_atomic_read(core::ptr::addr_of!(ENTRY_COUNT)) > MAX_WORK {
            kfree(entry as *const c_void);
            return false;
        }

        async_schedule_node_domain_internal(func, dev as *mut c_void,
            rust_helper_dev_to_node(dev), core::ptr::addr_of_mut!(ASYNC_DFL_DOMAIN), entry);
    }
    true
}

/// async_synchronize_full — exact.
#[no_mangle]
pub unsafe extern "C" fn async_synchronize_full() {
    unsafe { async_synchronize_full_domain(core::ptr::null_mut()) };
}

kernel::export_c_symbol_gpl!(async_synchronize_full);

/// async_synchronize_full_domain — exact.
#[no_mangle]
pub unsafe extern "C" fn async_synchronize_full_domain(domain: *mut AsyncDomain) {
    unsafe { async_synchronize_cookie_domain(ASYNC_COOKIE_MAX, domain) };
}

kernel::export_c_symbol_gpl!(async_synchronize_full_domain);

/// async_synchronize_cookie_domain — exact with the banked wait_event
/// composition (pre-check fast path, prepare-first loop).
#[no_mangle]
pub unsafe extern "C" fn async_synchronize_cookie_domain(cookie: AsyncCookie, domain: *mut AsyncDomain) {
    unsafe {
        // Leading pr_debug dead exactly; starttime = ktime_get() survives.
        let starttime = ktime_get();

        // wait_event(async_done, lowest_in_progress(domain) >= cookie).
        let cond = |domain: *mut AsyncDomain| -> bool {
            lowest_in_progress(domain) >= cookie
        };
        if !cond(domain) {
            let mut wq_entry: bindings::wait_queue_entry = core::mem::zeroed();
            init_wait_entry(core::ptr::addr_of_mut!(wq_entry), 0);
            loop {
                prepare_to_wait_event(core::ptr::addr_of_mut!(ASYNC_DONE),
                                      core::ptr::addr_of_mut!(wq_entry),
                                      TASK_UNINTERRUPTIBLE_C);
                if cond(domain) {
                    break;
                }
                schedule();
                if cond(domain) {
                    break;
                }
            }
            finish_wait(core::ptr::addr_of_mut!(ASYNC_DONE),
                        core::ptr::addr_of_mut!(wq_entry));
        }

        // Trailing pr_debug dead exactly — unreachable-context mirror,
        // zero code as upstream (object-verified).
        if false {
            let _ = microseconds_since(starttime);
        }
    }
}

kernel::export_c_symbol_gpl!(async_synchronize_cookie_domain);

/// async_synchronize_cookie — exact.
#[no_mangle]
pub unsafe extern "C" fn async_synchronize_cookie(cookie: AsyncCookie) {
    unsafe { async_synchronize_cookie_domain(cookie, core::ptr::addr_of_mut!(ASYNC_DFL_DOMAIN)) };
}

kernel::export_c_symbol_gpl!(async_synchronize_cookie);

/// raw per-cpu u64 read — banked exact composition.
macro_rules! raw_cpu_read64 {
    ($sym:literal) => {{
        let val: u64;
        core::arch::asm!(
            concat!("movq %gs:", $sym, "(%rip), {out}"),
            out = out(reg) val,
            options(nostack, att_syntax),
        );
        val
    }};
}

const PREEMPT_NEED_RESCHED: u64 = !(u64::MAX >> 1);

/// preempt_count — banked exact composition.
#[inline(always)]
unsafe fn preempt_count() -> u32 {
    let raw = unsafe { raw_cpu_read64!("__preempt_count") };
    (raw & !PREEMPT_NEED_RESCHED) as u32
}

/// in_task — exact non-RT composition.
#[inline]
unsafe fn in_task() -> bool {
    unsafe { preempt_count() & NMI_HARDIRQ_SOFTIRQ_MASK == 0 }
}

/// current_is_async — exact.
#[no_mangle]
pub unsafe extern "C" fn current_is_async() -> bool {
    unsafe {
        // current_wq_worker composition exact: in_task() && PF_WQ_WORKER
        // ? kthread_data(current) : NULL.
        let current = bindings::get_current();
        let worker = if in_task() && (*current).flags & PF_WQ_WORKER != 0 {
            kthread_data(current) as *mut u8
        } else {
            core::ptr::null_mut()
        };
        if worker.is_null() {
            return false;
        }
        // worker->current_func — manual layout reconstruction of the
        // file-internal struct worker: offsets object-verified in the
        // batch-0212 evidence (union 16 + current_work 8 → 24).
        let current_func = *(worker.add(24) as *const AsyncFunc);
        core::mem::transmute::<AsyncFunc, usize>(current_func)
            == core::mem::transmute::<unsafe extern "C" fn(*mut bindings::work_struct), usize>(async_run_entry_fn)
    }
}

kernel::export_c_symbol_gpl!(current_is_async);

/// async_init — exact; called explicitly from main.c (not an initcall);
/// plain __init section placement. BUG_ON zero-code collapse exact.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn async_init() {
    unsafe {
        // alloc_workqueue("async", WQ_UNBOUND, 0) — alloc_hooks collapse
        // exact: direct noprof call.
        ASYNC_WQ = alloc_workqueue_noprof(b"async\0".as_ptr(), WQ_UNBOUND, 0);
        // BUG_ON(!async_wq): zero code exactly in this config.
        workqueue_set_min_active(ASYNC_WQ, WQ_DFL_ACTIVE);
    }
}
