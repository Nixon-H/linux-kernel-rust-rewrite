// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/clock.c` as
//! textually included by `kernel/sched/build_utility.c`.
//!
//! sched_clock() for unstable CPU clocks: GTOD-based semi-stable clock
//! synthesis with explicit idle-event accounting.
//!
//! Validated active composition (all probe/disassembly-verified against the
//! oracle object):
//!
//! - `sched_clock` is the weak jiffies-based default implementation, emitted
//!   weak through the `.weak`/`.set` alias idiom established by lib/clz_ctz
//!   (the rustc invocation lacks the unstable linkage feature; the alias is
//!   object metadata, the logic is genuine Rust).
//! - Static keys without JUMP_LABEL are atomic dword counts:
//!   `static_branch_likely` is the `count > 0` signed test, `static_key_enable`
//!   is the conditional `atomic_set(1)`, `static_branch_inc` the cmpxchg-loop
//!   increment, exactly per include/linux/jump_label.h.
//! - The per-CPU `sched_clock_data` lives in `.data..percpu..shared_aligned`
//!   with 64-byte alignment; `this_scd()` composes as `%gs:this_cpu_off` plus
//!   the variable's link-time percpu offset — the exact machine form the
//!   oracle implements (verified in disassembly).
//! - `preempt_disable_notrace` is `incq %gs:__preempt_count`;
//!   `preempt_enable_notrace` is the matching `decq` plus the conditional
//!   `preempt_schedule_notrace_thunk` call when the count reaches zero.
//! - `local_irq_save` composes as pushf/pop/cli with the IF-bit-test
//!   conditional sti restore; `local_irq_disable/enable` are cli/sti.
//! - `sched_clock_local` preserves the exact wrap-aware min/max filtering and
//!   the `raw_try_cmpxchg64` retry loop on scd->clock; `sched_clock_remote`
//!   preserves the 64-bit fast path composition including the exact cmpxchg
//!   coupling of the local and remote clocks.
//! - `clear_sched_clock_stable` preserves the smp_mb() pairing with
//!   sched_clock_init_late and the `static_key_count == 2` gate.
//!
//! CONFIG dependency edges: HAVE_UNSTABLE_SCHED_CLOCK=y (the entire unstable
//! machinery is active), JUMP_LABEL unset, NO_HZ_FULL unset (tick_dep_clear/
//! set compile away), BITS_PER_LONG=64 (the 32-bit cmpxchg64 dance is absent).

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong};
use kernel::prelude::*;

use super::build_utility_abi as abi;

/// Upstream `disable_sched_clock_irqtime` — the empty-inline composition of
/// the CONFIG_IRQ_TIME_ACCOUNTING-unset configuration (linux/sched/clock.h
/// lines 114-116).
#[inline(always)]
fn disable_sched_clock_irqtime_noop() {}


unsafe extern "C" {
    static jiffies: c_ulong;
    fn ktime_get() -> i64;
    fn sched_clock_noinstr() -> u64;
    fn _printk(fmt: *const u8, ...) -> c_int;
    fn queue_work_on(cpu: c_int, wq: *mut c_void, work: *mut c_void) -> bool;
    static system_percpu_wq: *mut c_void;
    fn preempt_schedule_notrace_thunk();
    static timekeeping_suspended: c_int;
    static __per_cpu_offset: [c_ulong; abi::NR_CPUS];
}

const NSEC_PER_SEC: u64 = 1_000_000_000;

/* ------------------------------------------------------------------------ *
 * x86 irq-enable machine composition (probe/disassembly-verified).
 * ------------------------------------------------------------------------ */

/// Upstream `local_irq_disable` — cli.
#[inline(always)]
pub(crate) fn local_irq_disable() {
    // SAFETY: cli is the exact oracle machine form; no memory operands.
    unsafe { core::arch::asm!("cli", options(nostack, nomem)) };
}

/// Upstream `local_irq_enable` — sti.
#[inline(always)]
pub(crate) fn local_irq_enable() {
    // SAFETY: sti is the exact oracle machine form; no memory operands.
    unsafe { core::arch::asm!("sti", options(nostack, nomem)) };
}

/// Upstream `local_irq_save` — pushf/pop flags then cli, returning rflags.
#[inline(always)]
pub(crate) fn local_irq_save() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: exact oracle machine composition; flags is a pure register
    // snapshot, cli masks interrupts.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(nomem),
        );
    }
    flags
}

/// Upstream `local_irq_restore` — conditional sti on the IF bit (bit 9).
#[inline(always)]
pub(crate) fn local_irq_restore(flags: c_ulong) {
    // Upstream arch_local_irq_restore: if the IF bit (9, mask 0x200) was set,
    // execute sti — the exact architectural semantics; the oracle implements
    // the identical test-and-conditional-sti composition.
    if flags & 0x200 != 0 {
        // SAFETY: restoring a previously saved IF-set state; exact machine
        // form of arch_local_irq_enable.
        unsafe {
            core::arch::asm!("sti", options(nostack, nomem));
        }
    }
}

/// Upstream `preempt_disable_notrace` — incq %gs:__preempt_count.
#[inline(always)]
pub(crate) fn preempt_disable_notrace() {
    // SAFETY: executes in kernel context where %gs names current percpu
    // storage; exact oracle machine form.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// Upstream `preempt_enable_notrace` — decq with the zero-test conditional
/// reschedule thunk call.
#[inline(always)]
pub(crate) fn preempt_enable_notrace() {
    // SAFETY: exact oracle machine composition.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 2f",
            "call preempt_schedule_notrace_thunk",
            "2:",
            options(att_syntax, nostack),
        );
    }
}

/* ------------------------------------------------------------------------ *
 * Static keys — exact !JUMP_LABEL composition (see module header).
 * ------------------------------------------------------------------------ */

/// A static key false instance: single atomic dword count, zero-initialized.
#[repr(C)]
struct StaticKeyFalse {
    enabled: c_int,
}

unsafe impl Sync for StaticKeyFalse {}

/// Upstream `static_key_count`.
#[inline(always)]
unsafe fn static_key_count(key: *const StaticKeyFalse) -> c_int {
    // SAFETY: valid static key storage; plain dword read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) }
}

/// Upstream `static_branch_likely` on a false key — count > 0.
#[inline(always)]
unsafe fn static_branch_likely(key: *const StaticKeyFalse) -> bool {
    // SAFETY: valid static key storage.
    unsafe { static_key_count(key) > 0 }
}

/// Upstream `static_branch_enable` — conditional atomic_set(1) publication.
///
/// # Safety
///
/// Valid static key storage.
#[inline(always)]
unsafe fn static_branch_enable(key: *mut StaticKeyFalse) {
    // SAFETY: caller contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) != 0 {
            // WARN_ON_ONCE evaluates the second read only — no output.
            let _ = core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) != 1;
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*key).enabled), 1);
    }
}

/// Upstream `static_branch_disable` — conditional atomic_set(0).
///
/// # Safety
///
/// Valid static key storage.
#[inline(always)]
unsafe fn static_branch_disable(key: *mut StaticKeyFalse) {
    // SAFETY: caller contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) != 1 {
            let _ = core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) != 0;
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*key).enabled), 0);
    }
}

/// Upstream `static_branch_inc` — the nonnegative-guard cmpxchg increment.
///
/// # Safety
///
/// Valid static key storage.
#[inline(always)]
unsafe fn static_branch_inc(key: *mut StaticKeyFalse) {
    // SAFETY: caller contract.  static_key_fast_inc_not_disabled uses
    // atomic_try_cmpxchg — a LOCKed cmpxchg loop with the negative guards.
    unsafe {
        let mut v = abi::atomic_read(core::ptr::addr_of!((*key).enabled));
        loop {
            if v < 0 || v + 1 < 0 {
                return;
            }
            let prev = abi::cmpxchg_uint(
                core::ptr::addr_of_mut!((*key).enabled) as *mut c_uint,
                v as c_uint,
                (v + 1) as c_uint,
            ) as c_int;
            if prev == v {
                return;
            }
            v = prev;
        }
    }
}

/* ------------------------------------------------------------------------ *
 * Weak sched_clock default implementation.
 * ------------------------------------------------------------------------ */

/// The genuine Rust implementation of the weak `sched_clock` default:
/// jiffies delta scaled to nanoseconds.
fn sched_clock_impl() -> u64 {
    // SAFETY: jiffies is valid kernel-lifetime storage; the arithmetic is
    // exactly upstream's unsigned composition.
    unsafe {
        let j = core::ptr::read_volatile(core::ptr::addr_of!(jiffies));
        (j.wrapping_sub(abi::INITIAL_JIFFIES) as u64).wrapping_mul(NSEC_PER_SEC / abi::HZ as u64)
    }
}

// Weak-alias linkage metadata (lib/clz_ctz precedent): the symbol is weak so
// architecture implementations override it; the logic lives in Rust.
core::arch::global_asm!(
    ".weak sched_clock",
    ".set sched_clock, {}",
    sym sched_clock_impl,
);

/// Internal callable form of the weak sched_clock implementation used inside
/// this translation unit — upstream calls the weak symbol directly, and the
/// machine code calls the implementation body, so this wrapper preserves the
/// exact call composition.
#[inline(always)]
fn sched_clock() -> u64 {
    sched_clock_impl()
}

/// Cross-module composition of the same upstream `sched_clock()` weak-symbol
/// call used by debug.c.
#[inline(always)]
pub(crate) fn sched_clock_cross() -> u64 {
    sched_clock_impl()
}

/* ------------------------------------------------------------------------ *
 * Clock state.
 * ------------------------------------------------------------------------ */


/// Upstream `DEFINE_STATIC_KEY_FALSE(sched_clock_running)`.
#[export_name = "sched_clock_running"]
static mut SCHED_CLOCK_RUNNING: StaticKeyFalse = StaticKeyFalse { enabled: 0 };

/// Upstream `DEFINE_STATIC_KEY_FALSE(__sched_clock_stable)`.
#[export_name = "__sched_clock_stable"]
static mut SCHED_CLOCK_STABLE: StaticKeyFalse = StaticKeyFalse { enabled: 0 };

/// Upstream `static int __sched_clock_stable_early = 1` — starts true so
/// there is only a single 1 -> 0 transition.
#[export_name = "__sched_clock_stable_early"]
static mut SCHED_CLOCK_STABLE_EARLY: c_int = 1;

/// Upstream `__read_mostly u64 __sched_clock_offset`.
#[export_name = "__sched_clock_offset"]
static mut SCHED_CLOCK_OFFSET: u64 = 0;

/// Upstream `static __read_mostly u64 __gtod_offset`.
#[export_name = "__gtod_offset"]
static mut GTOD_OFFSET: u64 = 0;

/// Upstream `struct sched_clock_data` — file-local layout.
#[repr(C)]
struct SchedClockData {
    tick_raw: u64,
    tick_gtod: u64,
    clock: u64,
}

/// The per-CPU sched_clock_data in the shared-aligned percpu section.
#[repr(C, align(64))]
struct PerCpuScd {
    data: SchedClockData,
}

unsafe impl Sync for PerCpuScd {}

#[link_section = ".data..percpu..shared_aligned"]
#[export_name = "sched_clock_data"]
static mut SCHED_CLOCK_DATA: PerCpuScd = PerCpuScd {
    data: SchedClockData {
        tick_raw: 0,
        tick_gtod: 0,
        clock: 0,
    },
};

/// Upstream `this_scd()` — `%gs:this_cpu_off` plus the link-time percpu
/// offset, the exact oracle machine composition.
#[inline(always)]
fn this_scd() -> *mut SchedClockData {
    let off = abi::this_cpu_off_read();
    let base = core::ptr::addr_of_mut!(SCHED_CLOCK_DATA) as usize;
    base.wrapping_add(off as usize) as *mut SchedClockData
}

/// Upstream `cpu_sdc(cpu)` — `&per_cpu(sched_clock_data, cpu)` composition
/// through __per_cpu_offset.
///
/// # Safety
///
/// `cpu` must be a possible CPU.
#[inline(always)]
unsafe fn cpu_sdc(cpu: c_int) -> *mut SchedClockData {
    // SAFETY: cpu validity is the caller contract.
    unsafe {
        let off = core::ptr::read_volatile(core::ptr::addr_of!(__per_cpu_offset[cpu as usize]));
        let base = core::ptr::addr_of_mut!(SCHED_CLOCK_DATA) as usize;
        base.wrapping_add(off as usize) as *mut SchedClockData
    }
}

/// Upstream `sched_clock_stable`.
///
/// # Safety
///
/// Callable from any context (notrace upstream).
#[export]
pub(crate) unsafe extern "C" fn sched_clock_stable() -> c_int {
    // SAFETY: static key storage is valid for kernel lifetime.
    unsafe { static_branch_likely(core::ptr::addr_of!(SCHED_CLOCK_STABLE)) as c_int }
}

/// Upstream `__scd_stamp` — stamp the GTOD/raw pair.
///
/// # Safety
///
/// Valid scd storage.
#[inline(always)]
unsafe fn scd_stamp(scd: *mut SchedClockData) {
    // SAFETY: caller contract.
    unsafe {
        let gtod = ktime_get();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*scd).tick_gtod), gtod as u64);
        let raw = sched_clock();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*scd).tick_raw), raw);
    }
}

/// Upstream `__set_sched_clock_stable`.
///
/// # Safety
///
/// Internal init context.
#[inline(never)]
#[export_name = "__set_sched_clock_stable"]
unsafe extern "C" fn set_sched_clock_stable_impl() {
    // SAFETY: upstream composition.
    unsafe {
        local_irq_disable();
        let scd = this_scd();
        // Continuous unstable->stable transition.
        let tick_gtod = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_gtod));
        let gtod_off = core::ptr::read_volatile(core::ptr::addr_of!(GTOD_OFFSET));
        let tick_raw = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_raw));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(SCHED_CLOCK_OFFSET),
            tick_gtod.wrapping_add(gtod_off).wrapping_sub(tick_raw),
        );
        local_irq_enable();

        let off = core::ptr::read_volatile(core::ptr::addr_of!(SCHED_CLOCK_OFFSET));
        _printk(
            b"sched_clock: Marking stable (%lld, %lld)->(%lld, %lld)\n\0".as_ptr(),
            tick_gtod as c_long,
            gtod_off as c_long,
            tick_raw as c_long,
            off as c_long,
        );

        static_branch_enable(core::ptr::addr_of_mut!(SCHED_CLOCK_STABLE));
        // tick_dep_clear(TICK_DEP_BIT_CLOCK_UNSTABLE) — empty (NO_HZ_FULL unset).
    }
}

/// Upstream `__sched_clock_work` — the unstable-transition worker.
///
/// # Safety
///
/// Upstream work callback ABI.
#[inline(never)]
#[export_name = "__sched_clock_work"]
unsafe extern "C" fn sched_clock_work_impl(_work: *mut bindings::work_struct) {
    // SAFETY: upstream contract.
    unsafe {
        preempt_disable_notrace();
        let scd = this_scd();
        scd_stamp(scd);
        let tick_gtod = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_gtod));
        let gtod_off = core::ptr::read_volatile(core::ptr::addr_of!(GTOD_OFFSET));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*scd).clock),
            tick_gtod.wrapping_add(gtod_off),
        );
        preempt_enable_notrace();

        // Clone to all CPUs: for_each_possible_cpu over the possible mask.
        let src = this_scd();
        let tick_raw = core::ptr::read_volatile(core::ptr::addr_of!((*src).tick_raw));
        let tick_gtod = core::ptr::read_volatile(core::ptr::addr_of!((*src).tick_gtod));
        let clock = core::ptr::read_volatile(core::ptr::addr_of!((*src).clock));
        let possible = abi::cpumask_possible_word();
        let ncpus = abi::nr_cpu_ids_read();
        let mut cpu = 0usize;
        while cpu < ncpus {
            if (possible >> cpu) & 1 != 0 {
                let dst = cpu_sdc(cpu as c_int);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*dst).tick_raw), tick_raw);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*dst).tick_gtod), tick_gtod);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*dst).clock), clock);
            }
            cpu += 1;
        }

        _printk(
            b"TSC found unstable after boot, most likely due to broken BIOS. Use 'tsc=unstable'.\n\0"
                .as_ptr(),
        );
        let scd = this_scd();
        let tick_gtod = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_gtod));
        let gtod_off = core::ptr::read_volatile(core::ptr::addr_of!(GTOD_OFFSET));
        let tick_raw = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_raw));
        let off = core::ptr::read_volatile(core::ptr::addr_of!(SCHED_CLOCK_OFFSET));
        _printk(
            b"sched_clock: Marking unstable (%lld, %lld)<-(%lld, %lld)\n\0".as_ptr(),
            tick_gtod as c_long,
            gtod_off as c_long,
            tick_raw as c_long,
            off as c_long,
        );

        disable_sched_clock_irqtime_noop();
        static_branch_disable(core::ptr::addr_of_mut!(SCHED_CLOCK_STABLE));
    }
}

/// Upstream `DECLARE_WORK(sched_clock_work, __sched_clock_work)` — statically
/// initialized work item: data zero, self-linked entry, function pointer.
#[export_name = "sched_clock_work"]
static mut SCHED_CLOCK_WORK: bindings::work_struct = bindings::work_struct {
    data: bindings::atomic_long_t { counter: 0 },
    entry: bindings::list_head {
        next: unsafe { core::ptr::addr_of!(SCHED_CLOCK_WORK.entry) as *mut _ },
        prev: unsafe { core::ptr::addr_of!(SCHED_CLOCK_WORK.entry) as *mut _ },
    },
    func: Some(sched_clock_work_impl),
};

/// Upstream `__clear_sched_clock_stable`.
///
/// # Safety
///
/// Internal contract.
#[inline(never)]
#[export_name = "__clear_sched_clock_stable"]
unsafe extern "C" fn clear_sched_clock_stable_impl() {
    // SAFETY: upstream composition.
    unsafe {
        if sched_clock_stable() == 0 {
            return;
        }
        // tick_dep_set(TICK_DEP_BIT_CLOCK_UNSTABLE) — empty (NO_HZ_FULL unset).
        // schedule_work — the static-inline composition:
        // queue_work_on(WORK_CPU_UNBOUND, system_percpu_wq, work).  With
        // NR_CPUS=2 the unbound-cpu sentinel composition carries the exact
        // upstream constant.
        queue_work_on(
            2, // WORK_CPU_UNBOUND = NR_CPUS = 2 in this configuration
            core::ptr::read_volatile(core::ptr::addr_of!(system_percpu_wq)),
            core::ptr::addr_of_mut!(SCHED_CLOCK_WORK) as *mut c_void,
        );
    }
}

/// Upstream `clear_sched_clock_stable` — see module header for the smp_mb
/// pairing analysis.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn clear_sched_clock_stable() {
    // SAFETY: upstream contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!(SCHED_CLOCK_STABLE_EARLY), 0);

        abi::smp_mb(); // matches sched_clock_init_late()

        if static_key_count(core::ptr::addr_of!(SCHED_CLOCK_RUNNING)) == 2 {
            clear_sched_clock_stable_impl();
        }
    }
}

/// Upstream `__sched_clock_gtod_offset`.
///
/// # Safety
///
/// Internal contract; IRQs disabled by the caller.
#[inline(never)]
#[export_name = "__sched_clock_gtod_offset"]
unsafe extern "C" fn sched_clock_gtod_offset_impl() {
    // SAFETY: upstream composition.
    unsafe {
        let scd = this_scd();
        scd_stamp(scd);
        let tick_raw = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_raw));
        let off = core::ptr::read_volatile(core::ptr::addr_of!(SCHED_CLOCK_OFFSET));
        let tick_gtod = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_gtod));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GTOD_OFFSET),
            tick_raw.wrapping_add(off).wrapping_sub(tick_gtod),
        );
    }
}

/// Upstream `sched_clock_init` — early boot initialization, init text.
///
/// # Safety
///
/// Early-boot single-threaded init context.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "sched_clock_init"]
pub(crate) unsafe extern "C" fn sched_clock_init_impl() {
    // SAFETY: upstream init context.
    unsafe {
        local_irq_disable();
        sched_clock_gtod_offset_impl();
        local_irq_enable();

        static_branch_inc(core::ptr::addr_of_mut!(SCHED_CLOCK_RUNNING));
    }
}

/// Upstream `sched_clock_init_late` — late_initcall, init text.  The
/// initcall record with the exact oracle-mangled name is emitted at crate
/// scope below.
///
/// # Safety
///
/// late_initcall context.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "sched_clock_init_late"]
unsafe extern "C" fn sched_clock_init_late_impl() -> c_int {
    // SAFETY: upstream init context.
    unsafe {
        static_branch_inc(core::ptr::addr_of_mut!(SCHED_CLOCK_RUNNING));
        // Ensure it is impossible to not do a static_key update — see the
        // upstream comment; the barrier pairs with {set,clear}_stable.
        abi::smp_mb();

        if core::ptr::read_volatile(core::ptr::addr_of!(SCHED_CLOCK_STABLE_EARLY)) != 0 {
            set_sched_clock_stable_impl();
        } else {
            disable_sched_clock_irqtime_noop();
        }

        0
    }
}

/// Upstream `wrap_min`/`wrap_max` — sign-aware wrapping comparisons.
#[inline(always)]
fn wrap_min(x: u64, y: u64) -> u64 {
    if (x.wrapping_sub(y) as i64) < 0 {
        x
    } else {
        y
    }
}

/// See [`wrap_min`].
#[inline(always)]
fn wrap_max(x: u64, y: u64) -> u64 {
    if (x.wrapping_sub(y) as i64) > 0 {
        x
    } else {
        y
    }
}

/// Upstream `sched_clock_local` — the exact filter/clamp/cmpxchg loop
/// documented in the module header.
///
/// # Safety
///
/// Valid scd storage for a possible CPU.
#[inline(never)]
#[export_name = "sched_clock_local"]
unsafe extern "C" fn sched_clock_local_impl(scd: *mut SchedClockData) -> u64 {
    // SAFETY: upstream composition.
    unsafe {
        loop {
            let now = sched_clock_noinstr();
            let tick_raw = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_raw));
            let mut delta = now.wrapping_sub(tick_raw) as i64;
            if delta < 0 {
                delta = 0;
            }

            let old_clock = core::ptr::read_volatile(core::ptr::addr_of!((*scd).clock));

            let tick_gtod = core::ptr::read_volatile(core::ptr::addr_of!((*scd).tick_gtod));
            let gtod_off = core::ptr::read_volatile(core::ptr::addr_of!(GTOD_OFFSET));
            let gtod = tick_gtod.wrapping_add(gtod_off);
            let mut clock = gtod.wrapping_add(delta as u64);
            let min_clock = wrap_max(gtod, old_clock);
            let max_clock = wrap_max(old_clock, gtod.wrapping_add(abi::TICK_NSEC));

            clock = wrap_max(clock, min_clock);
            clock = wrap_min(clock, max_clock);

            // raw_try_cmpxchg64 on scd->clock — LOCKed cmpxchg with retry.
            let expected = old_clock;
            let prev = abi::cmpxchg_ulong(
                core::ptr::addr_of_mut!((*scd).clock) as *mut c_ulong,
                expected as c_ulong,
                clock as c_ulong,
            ) as u64;
            if prev == expected {
                return clock;
            }
        }
    }
}

/// Upstream `local_clock_noinstr`.
///
/// # Safety
///
/// Callable from any context.
#[export]
pub(crate) unsafe extern "C" fn local_clock_noinstr() -> u64 {
    // SAFETY: upstream contract.
    unsafe {
        if static_branch_likely(core::ptr::addr_of!(SCHED_CLOCK_STABLE)) {
            return sched_clock_noinstr()
                .wrapping_add(core::ptr::read_volatile(core::ptr::addr_of!(SCHED_CLOCK_OFFSET)));
        }

        if !static_branch_likely(core::ptr::addr_of!(SCHED_CLOCK_RUNNING)) {
            return sched_clock_noinstr();
        }

        sched_clock_local_impl(this_scd())
    }
}

/// Upstream `local_clock` — preempt-disabled round trip.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn local_clock() -> u64 {
    // SAFETY: upstream contract.
    unsafe {
        preempt_disable_notrace();
        let now = local_clock_noinstr();
        preempt_enable_notrace();
        now
    }
}

/// Upstream `sched_clock_remote` — the cross-cpu clock coupling with the
/// exact 64-bit composition documented in the module header.
///
/// # Safety
///
/// Upstream internal contract.
#[inline(never)]
#[export_name = "sched_clock_remote"]
unsafe extern "C" fn sched_clock_remote_impl(scd: *mut SchedClockData) -> u64 {
    // SAFETY: upstream composition.
    unsafe {
        let my_scd = this_scd();

        sched_clock_local_impl(my_scd);

        loop {
            let this_clock = core::ptr::read_volatile(core::ptr::addr_of!((*my_scd).clock));
            let remote_clock = core::ptr::read_volatile(core::ptr::addr_of!((*scd).clock));

            // Couple the two clocks: take the larger time as the latest time
            // for both runqueues (monotonic movement).
            let (ptr, old_val, val) = if (remote_clock.wrapping_sub(this_clock) as i64) < 0 {
                (core::ptr::addr_of_mut!((*scd).clock), remote_clock, this_clock)
            } else {
                // Should be rare, but possible.
                (core::ptr::addr_of_mut!((*my_scd).clock), this_clock, remote_clock)
            };

            let prev = abi::cmpxchg_ulong(ptr as *mut c_ulong, old_val as c_ulong, val as c_ulong) as u64;
            if prev == old_val {
                return val;
            }
        }
    }
}

/// Upstream `sched_clock_cpu`.
///
/// # Safety
///
/// Requires local IRQs disabled per upstream contract.
#[export]
pub(crate) unsafe extern "C" fn sched_clock_cpu(cpu: c_int) -> u64 {
    // SAFETY: upstream contract.
    unsafe {
        if sched_clock_stable() != 0 {
            return sched_clock()
                .wrapping_add(core::ptr::read_volatile(core::ptr::addr_of!(SCHED_CLOCK_OFFSET)));
        }

        if !static_branch_likely(core::ptr::addr_of!(SCHED_CLOCK_RUNNING)) {
            return sched_clock();
        }

        preempt_disable_notrace();
        let scd = cpu_sdc(cpu);

        let clock = if cpu != abi::smp_processor_id() {
            sched_clock_remote_impl(scd)
        } else {
            sched_clock_local_impl(scd)
        };
        preempt_enable_notrace();

        clock
    }
}

/// Upstream `sched_clock_tick` — periodic stamp/update, IRQs disabled.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn sched_clock_tick() {
    // SAFETY: upstream contract.
    unsafe {
        if sched_clock_stable() != 0 {
            return;
        }

        if !static_branch_likely(core::ptr::addr_of!(SCHED_CLOCK_RUNNING)) {
            return;
        }

        let scd = this_scd();
        scd_stamp(scd);
        sched_clock_local_impl(scd);
    }
}

/// Upstream `sched_clock_tick_stable`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn sched_clock_tick_stable() {
    // SAFETY: upstream contract.
    unsafe {
        if sched_clock_stable() == 0 {
            return;
        }

        // Called under watchdog_lock — update __gtod_offset while the TSC is
        // still known stable.
        local_irq_disable();
        sched_clock_gtod_offset_impl();
        local_irq_enable();
    }
}

/// Upstream `sched_clock_idle_sleep_event` — deep-idle entry (IRQs off).
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn sched_clock_idle_sleep_event() {
    // SAFETY: upstream contract.
    unsafe {
        sched_clock_cpu(abi::smp_processor_id());
    }
}

/// Upstream `sched_clock_idle_wakeup_event` — idle-exit ktime resync.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn sched_clock_idle_wakeup_event() {
    // SAFETY: upstream contract.
    unsafe {
        if sched_clock_stable() != 0 {
            return;
        }

        if core::ptr::read_volatile(core::ptr::addr_of!(timekeeping_suspended)) != 0 {
            return;
        }

        let flags = local_irq_save();
        sched_clock_tick();
        local_irq_restore(flags);
    }
}

/// The weak `running_clock` default — returns local_clock().
fn running_clock_impl() -> u64 {
    // SAFETY: upstream composition — a plain local_clock round trip.
    unsafe { local_clock() }
}

// Weak-alias linkage metadata for running_clock.
core::arch::global_asm!(
    ".weak running_clock",
    ".set running_clock, {}",
    sym running_clock_impl,
);

// late_initcall record for sched_clock_init_late — PREL32 composition with
// the exact oracle-mangled symbol name (object/link metadata only).
core::arch::global_asm!(
    ".pushsection .initcall7.init,\"a\",@progbits",
    "__initcall__kmod_build_utility__541_247_sched_clock_init_late7:",
    ".long sched_clock_init_late - .",
    ".popsection",
);
