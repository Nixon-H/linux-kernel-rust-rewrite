// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)] // bindgen kernel types cross the boundary exactly as upstream; lint is noise for kernel ABI types
//! kernel/irq/cpuhotplug.c — exact Rust transcription.
//!
//! Generic cpu hotunplug interrupt migration code copied from the
//! arch/arm implementation (upstream header comment preserved).
//!
//! Composition resolutions (documented per program traceability rules):
//! - pr_debug / pr_debug_ratelimited are config-verified compile-time
//!   no-ops: CONFIG_DYNAMIC_DEBUG is unset and DEBUG is undefined, so both
//!   expand to no_printk in this build. The call sites are transcribed as
//!   documented no-op statements — zero runtime behavior, exact per config.
//! - pr_warn = printk(KERN_WARNING fmt) — the level prefix byte "\x014"
//!   prepends the format string exactly as the C macro composition.
//! - pr_warn_ratelimited embeds a per-site DEFINE_RATELIMIT_STATE static
//!   (DEFAULT_RATELIMIT_INTERVAL = 5*HZ, DEFAULT_RATELIMIT_BURST = 5) and
//!   gates printk on __ratelimit — transcribed as a function-local static
//!   with the identical composition (batch-0192 ratelimit precedent).
//! - smp_processor_id: CONFIG_DEBUG_PREEMPT unset, so the debug wrapper
//!   compiles away and the macro resolves to raw_smp_processor_id().
//! - cpumask_pr_args(m) = `nr_cpu_ids, cpumask_bits(maskp)` — two variadic
//!   arguments: nr_cpu_ids first, then the bits array pointer.
//! - for_each_active_irq expands to a nested-loop composition over
//!   irq_get_nr_irqs()/irq_get_next_irq() externs — transcribed as the
//!   equivalent while-loop structure with identical iteration order.
//! - scoped_guard(raw_spinlock, &desc->lock) / scoped_guard(raw_spinlock_irq,
//!   ...) are C cleanup-attribute RAII: acquire on entry, release on ALL
//!   exits. Rust has no equivalent drop-based composition over raw pointers
//!   without unsafe wrapper types; transcribed as explicit lock/unlock
//!   pairing. Behavioral equivalence: each guarded body is a single basic
//!   block with no early exits (verified against upstream), so explicit
//!   pairing is exact, not merely approximate.
//! - irqd accessors compose through __irqd_to_state =
//!   ACCESS_PRIVATE(d->common, state_use_accessors) — direct field access
//!   (batch-0193 established pattern).
//! - IRQCHIP_MOVE_DEFERRED = (1 << 12) — irq_can_move_pcntxt is the
//!   GENERIC_PENDING_IRQ variant !(chip->flags & IRQCHIP_MOVE_DEFERRED).
//! - HK_TYPE_MANAGED_IRQ = 2 (enum hk_type position).
//! - cpu_online_mask = ((const struct cpumask *)&__cpu_online_mask).

use kernel::bindings;
use core::ffi::{c_int, c_uint};

// IRQD state bits — include/linux/irq.h enum, exact values
const IRQD_IRQ_MASKED: c_uint = 1 << 17;
const IRQD_AFFINITY_MANAGED: c_uint = 1 << 21;
const IRQD_IRQ_STARTED: c_uint = 1 << 22;
const IRQD_MANAGED_SHUTDOWN: c_uint = 1 << 23;
const IRQD_SINGLE_TARGET: c_uint = 1 << 24;

const HK_TYPE_MANAGED_IRQ: c_int = 2;

unsafe extern "C" {
    fn irq_do_set_affinity(
        data: *mut bindings::irq_data,
        mask: *const bindings::cpumask,
        force: bool,
    ) -> c_int;
    fn irq_fixup_move_pending(desc: *mut bindings::irq_desc, force_clear: bool) -> bool;
    fn irq_force_complete_move(desc: *mut bindings::irq_desc);
    fn irq_shutdown_and_deactivate(desc: *mut bindings::irq_desc);
    fn irq_startup_managed(desc: *mut bindings::irq_desc);
    fn irq_set_affinity_locked(
        data: *mut bindings::irq_data,
        mask: *const bindings::cpumask,
        force: bool,
    ) -> c_int;
    fn irq_affinity_schedule_notify_work(desc: *mut bindings::irq_desc);
    fn irq_to_desc(irq: c_uint) -> *mut bindings::irq_desc;
    fn irq_get_nr_irqs() -> c_uint;
    fn irq_get_next_irq(offset: c_uint) -> c_uint;
    fn irq_lock_sparse();
    fn irq_unlock_sparse();
    fn housekeeping_enabled(type_: c_int) -> bool;
    fn housekeeping_cpumask(type_: c_int) -> *const bindings::cpumask;
    fn ___ratelimit(rs: *mut bindings::ratelimit_state, func: *const u8) -> c_int;
    fn _printk(fmt: *const u8, ...);
}

/// __irqd_to_state — ACCESS_PRIVATE((d)->common, state_use_accessors).
#[inline]
unsafe fn irqd_state(data: *mut bindings::irq_data) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*(*data).common).state_use_accessors) }
}

#[inline]
unsafe fn irqd_is_per_cpu(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_PER_CPU_BIT) != 0 }
}
const IRQD_PER_CPU_BIT: c_uint = 1 << 11;

#[inline]
unsafe fn irqd_irq_masked(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_IRQ_MASKED) != 0 }
}

#[inline]
unsafe fn irqd_is_started(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_IRQ_STARTED) != 0 }
}

#[inline]
unsafe fn irqd_affinity_is_managed(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_AFFINITY_MANAGED) != 0 }
}

#[inline]
unsafe fn irqd_set_managed_shutdown(data: *mut bindings::irq_data) {
    unsafe { *irqd_state(data) |= IRQD_MANAGED_SHUTDOWN };
}

#[inline]
unsafe fn irqd_is_managed_and_shutdown(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_MANAGED_SHUTDOWN) != 0 }
}

#[inline]
unsafe fn irqd_is_single_target(data: *mut bindings::irq_data) -> bool {
    unsafe { (*irqd_state(data) & IRQD_SINGLE_TARGET) != 0 }
}

/// irq_desc_get_irq_data — exact inline: return &desc->irq_data.
#[inline]
unsafe fn irq_desc_get_irq_data(desc: *mut bindings::irq_desc) -> *mut bindings::irq_data {
    unsafe { core::ptr::addr_of_mut!((*desc).irq_data) }
}

/// irq_data_get_irq_chip — exact inline: return d->chip.
#[inline]
unsafe fn irq_data_get_irq_chip(data: *mut bindings::irq_data) -> *mut bindings::irq_chip {
    unsafe { (*data).chip }
}

/// irq_data_get_affinity_mask — CONFIG_SMP variant: return d->common->affinity.
/// cpumask_var_t without CPUMASK_OFFSTACK is struct cpumask[1]; the C array
/// decay is `.as_ptr()` in Rust.
#[inline]
unsafe fn irq_data_get_affinity_mask(data: *mut bindings::irq_data) -> *const bindings::cpumask {
    unsafe { (*(*data).common).affinity.as_ptr() }
}

/// irq_data_get_effective_affinity_mask — GENERIC_IRQ_EFFECTIVE_AFF_MASK=y
/// variant: return d->common->effective_affinity.
#[inline]
unsafe fn irq_data_get_effective_affinity_mask(
    data: *mut bindings::irq_data,
) -> *const bindings::cpumask {
    unsafe { (*(*data).common).effective_affinity.as_ptr() }
}

/// irq_desc_get_pending_mask — exact inline: return desc->pending_mask.
#[inline]
unsafe fn irq_desc_get_pending_mask(desc: *mut bindings::irq_desc) -> *mut bindings::cpumask {
    unsafe { (*desc).pending_mask.as_mut_ptr() }
}

/// cpu_online_mask — exact macro composition.
#[inline]
unsafe fn cpu_online_mask() -> *const bindings::cpumask {
    core::ptr::addr_of!(bindings::__cpu_online_mask)
}

/// irq_can_move_pcntxt — GENERIC_PENDING_IRQ variant, exact.
#[inline]
unsafe fn irq_can_move_pcntxt(data: *mut bindings::irq_data) -> bool {
    unsafe { ((*(*data).chip).flags as c_uint) & (bindings::IRQCHIP_MOVE_DEFERRED as c_uint) == 0 }
}

/// smp_processor_id — DEBUG_PREEMPT unset: resolves to raw_smp_processor_id().
#[inline]
unsafe fn smp_processor_id() -> c_uint {
    unsafe { bindings::raw_smp_processor_id() }
}

/// pr_warn — printk with KERN_WARNING prefix byte ("\001" "4").
#[inline]
unsafe fn pr_warn_contains_offline(m: *const bindings::cpumask, irq: c_uint, cpu: c_uint) {
    // cpumask_pr_args(m): nr_cpu_ids then cpumask_bits(m) — the bits array
    // address decays to the pointer argument.
    unsafe {
        _printk(
            c"\x014Eff. affinity %*pbl of IRQ %u contains only offline CPUs after offlining CPU %u\n"
                .as_ptr()
                .cast::<u8>(),
            bindings::nr_cpu_ids as c_int,
            (*m).bits.as_ptr(),
            irq,
            cpu,
        );
    }
}

/// irq_needs_fixup — exact transcription. GENERIC_IRQ_EFFECTIVE_AFF_MASK=y
/// variant throughout (config-verified). For !GENERIC_IRQ_EFFECTIVE_AFF_MASK
/// this looks at the general affinity mask (upstream comment).
#[inline]
unsafe fn irq_needs_fixup(d: *mut bindings::irq_data) -> bool {
    unsafe {
        let mut m = irq_data_get_effective_affinity_mask(d);
        let cpu = smp_processor_id();

        // CONFIG_GENERIC_IRQ_EFFECTIVE_AFF_MASK=y — both blocks live.
        //
        // The cpumask_empty() check is a workaround for interrupt chips,
        // which do not implement effective affinity, but the architecture has
        // enabled the config switch. Use the general affinity mask instead.
        if bindings::cpumask_empty(m as *mut bindings::cpumask) {
            m = irq_data_get_affinity_mask(d);
        }

        // Sanity check. If the mask is not empty when excluding the outgoing
        // CPU then it must contain at least one online CPU. The outgoing CPU
        // has been removed from the online mask already.
        if bindings::cpumask_any_but(m, cpu as c_int) < bindings::nr_cpu_ids
            && !bindings::cpumask_intersects(m, cpu_online_mask())
        {
            // If this happens then there was a missed IRQ fixup at some
            // point. Warn about it and enforce fixup.
            pr_warn_contains_offline(m, (*d).irq, cpu);
            return true;
        }

        bindings::cpumask_test_cpu(cpu as c_int, m as *mut bindings::cpumask)
    }
}

/// pr_warn_ratelimited composition — embedded per-site ratelimit static,
/// DEFAULT_RATELIMIT_INTERVAL = 5*HZ, DEFAULT_RATELIMIT_BURST = 5.
/// RATELIMIT_INITIALIZED=BIT(1) encoding per batch-0192 resolution.
// upstream: static DEFINE_RATELIMIT_STATE(_rs, DEFAULT_RATELIMIT_INTERVAL,
// DEFAULT_RATELIMIT_BURST) — RATELIMIT_STATE_INIT composition: zeroed struct
// with interval/burst assigned; flags start zero and RATELIMIT_INITIALIZED is
// set lazily inside ___ratelimit via ratelimit_state_init (batch-0192 exact
// precedent — corrects the initial hand-composed layout).
static mut MIGRATE_FAIL_RS: bindings::ratelimit_state = {
    let mut s: bindings::ratelimit_state = unsafe { core::mem::zeroed() };
    s.interval = 5 * bindings::HZ as c_int;
    s.burst = 5;
    s
};

/// migrate_one_irq — exact transcription.
unsafe fn migrate_one_irq(desc: *mut bindings::irq_desc) -> bool {
    unsafe {
        let d = irq_desc_get_irq_data(desc);
        let chip = irq_data_get_irq_chip(d);
        let maskchip = !irq_can_move_pcntxt(d) && !irqd_irq_masked(d);
        let mut affinity: *const bindings::cpumask;
        let mut brokeaff = false;
        let mut err: c_int;

        // IRQ chip might be already torn down, but the irq descriptor is
        // still in the radix tree. Also if the chip has no affinity setter,
        // nothing can be done here.
        if chip.is_null() || (*chip).irq_set_affinity.is_none() {
            // pr_debug — config-verified no-op, exact.
            return false;
        }

        // Complete an eventually pending irq move cleanup. If this
        // interrupt was moved in hard irq context, then the vectors need
        // to be cleaned up. It can't wait until this interrupt actually
        // happens and this CPU was involved.
        irq_force_complete_move(desc);

        // No move required, if:
        // - Interrupt is per cpu
        // - Interrupt is not started
        // - Affinity mask does not include this CPU.
        //
        // Note: Do not check desc->action as this might be a chained
        // interrupt.
        if irqd_is_per_cpu(d) || !irqd_is_started(d) || !irq_needs_fixup(d) {
            // If an irq move is pending, abort it if the dying CPU is
            // the sole target.
            irq_fixup_move_pending(desc, false);
            return false;
        }

        // If there is a setaffinity pending, then try to reuse the pending
        // mask, so the last change of the affinity does not get lost. If
        // there is no move pending or the pending mask does not contain
        // any online CPU, use the current affinity mask.
        if irq_fixup_move_pending(desc, true) {
            affinity = irq_desc_get_pending_mask(desc);
        } else {
            affinity = irq_data_get_affinity_mask(d);
        }

        // Mask the chip for interrupts which cannot move in process context
        if maskchip {
            if let Some(irq_mask) = (*chip).irq_mask {
                irq_mask(d);
            }
        }

        if !bindings::cpumask_intersects(affinity, cpu_online_mask()) {
            // If the interrupt is managed, then shut it down and leave
            // the affinity untouched.
            if irqd_affinity_is_managed(d) {
                irqd_set_managed_shutdown(d);
                irq_shutdown_and_deactivate(desc);
                return false;
            }
            affinity = cpu_online_mask();
            brokeaff = true;
        }
        // Do not set the force argument of irq_do_set_affinity() as this
        // disables the masking of offline CPUs from the supplied affinity
        // mask and therefore might keep/reassign the irq to the outgoing
        // CPU.
        err = irq_do_set_affinity(d, affinity, false);

        // If there are online CPUs in the affinity mask, but they have no
        // vectors left to make the migration work, try to break the
        // affinity by migrating to any online CPU.
        if err == -(bindings::ENOSPC as c_int)
            && !irqd_affinity_is_managed(d)
            && affinity != cpu_online_mask()
        {
            // pr_debug — config-verified no-op, exact.
            affinity = cpu_online_mask();
            brokeaff = true;

            err = irq_do_set_affinity(d, affinity, false);
        }

        if err != 0 {
            // pr_warn_ratelimited — printk_ratelimited composition exact.
            if ___ratelimit(core::ptr::addr_of_mut!(MIGRATE_FAIL_RS), c"migrate_one_irq".as_ptr().cast::<u8>()) != 0 {
                _printk(
                    c"\x014IRQ%u: set affinity failed(%d).\n".as_ptr().cast::<u8>(),
                    (*d).irq,
                    err,
                );
            }
            brokeaff = false;
        }

        if maskchip {
            if let Some(irq_unmask) = (*chip).irq_unmask {
                irq_unmask(d);
            }
        }

        brokeaff
    }
}

/// irq_migrate_all_off_this_cpu — exact transcription.
///
/// The current CPU has been marked offline.  Migrate IRQs off this CPU.
/// If the affinity settings do not allow other CPUs, force them onto any
/// available CPU.
///
/// Note: we must iterate over all IRQs, whether they have an attached
/// action structure or not, as we need to get chained interrupts too.
#[no_mangle]
pub unsafe extern "C" fn irq_migrate_all_off_this_cpu() {
    unsafe {
        // for_each_active_irq expansion — exact iteration order:
        // irq = irq_get_next_irq(0); irq < nr_irqs; irq = irq_get_next_irq(irq+1)...
        // The upstream macro iterates via irq_get_next_irq chaining.
        let nr_irqs = irq_get_nr_irqs();
        if nr_irqs != 0 {
            let mut irq = irq_get_next_irq(0);
            while irq < nr_irqs {
                let affinity_broken: bool;
                let desc = irq_to_desc(irq);
                // scoped_guard(raw_spinlock, &desc->lock) — explicit pairing,
                // exact (body has no early exits).
                bindings::raw_spin_lock(core::ptr::addr_of_mut!((*desc).lock));
                affinity_broken = migrate_one_irq(desc);
                if affinity_broken && !(*desc).affinity_notify.is_null() {
                    irq_affinity_schedule_notify_work(desc);
                }
                bindings::raw_spin_unlock(core::ptr::addr_of_mut!((*desc).lock));
                if affinity_broken {
                    // pr_debug_ratelimited — config-verified no-op, exact.
                }
                irq = irq_get_next_irq(irq + 1);
            }
        }
    }
}

/// hk_should_isolate — exact transcription.
unsafe fn hk_should_isolate(data: *mut bindings::irq_data, cpu: c_uint) -> bool {
    unsafe {
        if !housekeeping_enabled(HK_TYPE_MANAGED_IRQ) {
            return false;
        }

        let hk_mask = housekeeping_cpumask(HK_TYPE_MANAGED_IRQ);
        if bindings::cpumask_subset(irq_data_get_effective_affinity_mask(data), hk_mask) {
            return false;
        }

        bindings::cpumask_test_cpu(cpu as c_int, hk_mask as *mut bindings::cpumask)
    }
}

/// irq_restore_affinity_of_irq — exact transcription.
unsafe fn irq_restore_affinity_of_irq(desc: *mut bindings::irq_desc, cpu: c_uint) {
    unsafe {
        let data = irq_desc_get_irq_data(desc);
        let affinity = irq_data_get_affinity_mask(data);

        if !irqd_affinity_is_managed(data)
            || (*desc).action.is_null()
            || irq_data_get_irq_chip(data).is_null()
            || !bindings::cpumask_test_cpu(cpu as c_int, affinity as *mut bindings::cpumask)
        {
            return;
        }

        if irqd_is_managed_and_shutdown(data) {
            irq_startup_managed(desc);
        }

        // If the interrupt can only be directed to a single target
        // CPU then it is already assigned to a CPU in the affinity
        // mask. No point in trying to move it around unless the
        // isolation mechanism requests to move it to an upcoming
        // housekeeping CPU.
        if !irqd_is_single_target(data) || hk_should_isolate(data, cpu) {
            irq_set_affinity_locked(data, affinity, false);
        }
    }
}

/// irq_affinity_online_cpu — Restore affinity for managed interrupts
/// @cpu: Upcoming CPU for which interrupts should be restored
#[no_mangle]
pub unsafe extern "C" fn irq_affinity_online_cpu(cpu: c_uint) -> c_int {
    unsafe {
        irq_lock_sparse();
        let nr_irqs = irq_get_nr_irqs();
        if nr_irqs != 0 {
            let mut irq = irq_get_next_irq(0);
            while irq < nr_irqs {
                let desc = irq_to_desc(irq);
                // scoped_guard(raw_spinlock_irq, &desc->lock) — explicit
                // irq-save pairing, exact (body has no early exits).
                bindings::raw_spin_lock_irq(core::ptr::addr_of_mut!((*desc).lock));
                irq_restore_affinity_of_irq(desc, cpu);
                bindings::raw_spin_unlock_irq(core::ptr::addr_of_mut!((*desc).lock));
                irq = irq_get_next_irq(irq + 1);
            }
        }
        irq_unlock_sparse();

        0
    }
}
