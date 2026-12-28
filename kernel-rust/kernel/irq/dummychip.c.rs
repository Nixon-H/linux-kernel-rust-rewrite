//! Exact transcription of `kernel/irq/dummychip.c` — the dummy interrupt chip
//! implementation — for x86-64 Linux 7.3.7.
//!
//! Composition notes (all config-verified against the validation tree):
//! - `print_irq_desc` is a static inline in kernel/irq/debug.h — transcribed
//!   here in full as part of `ack_bad`'s composition, including its static
//!   ratelimit state initialized exactly as DEFINE_RATELIMIT_STATE(ratelimit,
//!   5*HZ, 5) does: lock unlocked, interval=5*HZ, burst=5, flags=0, rest zero.
//! - `__ratelimit` is the two-underscore header inline passing __func__;
//!   composition calls the migrated exported ___ratelimit implementation with
//!   the literal function name, exactly as upstream.
//! - `irq_data_to_desc` is container_of(data->common, struct irq_desc,
//!   irq_common_data); irq_common_data is the FIRST field of irq_desc in the
//!   verified bindgen layout, so the container_of subtraction is a direct cast.
//! - IRQS_* istate bits are a kernel/irq/internals.h private enum absent from
//!   bindings — values transcribed exactly from the enum definition.
//! - `istate` upstream is a macro over the irq_desc field
//!   core_internal_state__do_not_mess_with_it.

use kernel::bindings;
use core::ffi::{c_char, c_int, c_uint};

// IRQS_* — kernel/irq/internals.h private enum, exact values
const IRQS_AUTODETECT: c_uint = 0x00000001;
const IRQS_REPLAY: c_uint = 0x00000040;
const IRQS_WAITING: c_uint = 0x00000080;
const IRQS_PENDING: c_uint = 0x00000200;

// IRQ status accessor bits — bindgen exposes the anonymous-enum constants;
// values verified against include/linux/irq.h: LEVEL=(1<<8) PER_CPU=(1<<9)
// NOPROBE=(1<<10) NOREQUEST=(1<<11) NOAUTOEN=(1<<12) NOTHREAD=(1<<16)
const IRQ_LEVEL: c_uint = 1 << 8;
const IRQ_PER_CPU: c_uint = 1 << 9;
const IRQ_NOPROBE: c_uint = 1 << 10;
const IRQ_NOREQUEST: c_uint = 1 << 11;
const IRQ_NOAUTOEN: c_uint = 1 << 12;
const IRQ_NOTHREAD: c_uint = 1 << 16;

unsafe extern "C" {
    fn ack_bad_irq(irq: c_uint);
    fn ___ratelimit(rs: *mut bindings::ratelimit_state, func: *const c_char) -> c_int;
}

/// Sync wrapper for static instances of bindgen types containing raw
/// pointers — the instances are immutable after init, matching the upstream
/// C static-storage semantics exactly.
#[repr(transparent)]
struct SyncStatic<T>(T);
unsafe impl<T> Sync for SyncStatic<T> {}

/// print_irq_desc — exact transcription of the kernel/irq/debug.h static
/// inline, including its embedded static ratelimit state.
///
/// upstream: static DEFINE_RATELIMIT_STATE(ratelimit, 5 * HZ, 5);
/// RATELIMIT_STATE_INIT = lock unlocked, interval/burst assigned, flags=0,
/// everything else zero — reproduced field-exact below.
#[no_mangle]
#[export_name = "print_irq_desc.ratelimit"]
static mut PRINT_RATELIMIT: bindings::ratelimit_state = {
    let mut s: bindings::ratelimit_state = unsafe { core::mem::zeroed() };
    s.interval = 5 * bindings::HZ as c_int;
    s.burst = 5;
    s
};

unsafe fn print_irq_desc(irq: c_uint, desc: *mut bindings::irq_desc) {
    // upstream: if (!__ratelimit(&ratelimit)) return;
    // __ratelimit(state) = ___ratelimit(state, __func__) — exact composition
    unsafe {
        if ___ratelimit(
            core::ptr::addr_of_mut!(PRINT_RATELIMIT),
            c"print_irq_desc".as_ptr().cast(),
        ) == 0
        {
            return;
        }
        let d = &*desc;
        bindings::_printk(
            c"irq %d, desc: %p, depth: %d, count: %d, unhandled: %d\n".as_ptr().cast(),
            irq,
            desc,
            d.depth,
            d.irq_count,
            d.irqs_unhandled,
        );
        bindings::_printk(
            c"->handle_irq():  %p, %pS\n".as_ptr().cast(),
            d.handle_irq.map(|f| f as usize).unwrap_or(0),
            d.handle_irq.map(|f| f as usize).unwrap_or(0),
        );
        bindings::_printk(
            c"->irq_data.chip(): %p, %pS\n".as_ptr().cast(),
            d.irq_data.chip,
            d.irq_data.chip,
        );
        bindings::_printk(c"->action(): %p\n".as_ptr().cast(), d.action);
        if !d.action.is_null() {
            bindings::_printk(
                c"->action->handler(): %p, %pS\n".as_ptr().cast(),
                (*d.action).handler.map(|f| f as usize).unwrap_or(0),
                (*d.action).handler.map(|f| f as usize).unwrap_or(0),
            );
        }
        // ___P series — status_use_accessors flags, exact order and format
        let flags: &[(c_uint, &[u8])] = &[
            (IRQ_LEVEL, b"IRQ_LEVEL\0"),
            (IRQ_PER_CPU, b"IRQ_PER_CPU\0"),
            (IRQ_NOPROBE, b"IRQ_NOPROBE\0"),
            (IRQ_NOREQUEST, b"IRQ_NOREQUEST\0"),
            (IRQ_NOTHREAD, b"IRQ_NOTHREAD\0"),
            (IRQ_NOAUTOEN, b"IRQ_NOAUTOEN\0"),
        ];
        for (bit, name) in flags {
            if d.status_use_accessors & bit != 0 {
                bindings::_printk(c"%14s set\n".as_ptr().cast(), name.as_ptr().cast::<c_char>());
            }
        }
        // ___PS series — istate bits (istate is a macro over
        // core_internal_state__do_not_mess_with_it), exact order and format
        let istates: &[(c_uint, &[u8])] = &[
            (IRQS_AUTODETECT, b"IRQS_AUTODETECT\0"),
            (IRQS_REPLAY, b"IRQS_REPLAY\0"),
            (IRQS_WAITING, b"IRQS_WAITING\0"),
            (IRQS_PENDING, b"IRQS_PENDING\0"),
        ];
        for (bit, name) in istates {
            if d.core_internal_state__do_not_mess_with_it & bit != 0 {
                bindings::_printk(c"%14s set\n".as_ptr().cast(), name.as_ptr().cast::<c_char>());
            }
        }
        // ___PD(IRQS_INPROGRESS/IRQ_DISABLED/IRQS_MASKED) are upstream no-ops
    }
}

/// ack_bad — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ack_bad(data: *mut bindings::irq_data) {
    unsafe {
        // irq_data_to_desc(data) = container_of(data->common, irq_desc,
        // irq_common_data); irq_common_data is the first field of irq_desc
        // (verified bindgen layout) so the offset subtraction is a direct cast.
        let desc = (*data).common as *mut bindings::irq_desc;
        print_irq_desc((*data).irq, desc);
        ack_bad_irq((*data).irq);
    }
}

/// noop — exact transcription (empty body).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn noop(_data: *mut bindings::irq_data) {}

/// noop_ret — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn noop_ret(_data: *mut bindings::irq_data) -> c_uint {
    0
}

type IrqChip = bindings::irq_chip;

/// Full-field irq_chip construction helper — C designated initializers
/// zero-fill unmentioned fields; the Rust equivalent is explicit None/zero
/// for every unassigned field. Field order and types follow the verified
/// bindgen layout exactly.
const fn empty_chip() -> IrqChip {
    IrqChip {
        name: core::ptr::null(),
        irq_startup: None,
        irq_shutdown: None,
        irq_enable: None,
        irq_disable: None,
        irq_ack: None,
        irq_mask: None,
        irq_mask_ack: None,
        irq_unmask: None,
        irq_eoi: None,
        irq_set_affinity: None,
        irq_pre_redirect: None,
        irq_retrigger: None,
        irq_set_type: None,
        irq_set_wake: None,
        irq_bus_lock: None,
        irq_bus_sync_unlock: None,
        irq_suspend: None,
        irq_resume: None,
        irq_pm_shutdown: None,
        irq_calc_mask: None,
        irq_print_chip: None,
        irq_request_resources: None,
        irq_release_resources: None,
        irq_compose_msi_msg: None,
        irq_write_msi_msg: None,
        irq_get_irqchip_state: None,
        irq_set_irqchip_state: None,
        irq_set_vcpu_affinity: None,
        ipi_send_single: None,
        ipi_send_mask: None,
        irq_nmi_setup: None,
        irq_nmi_teardown: None,
        irq_force_complete_move: None,
        flags: 0,
    }
}

/// struct irq_chip no_irq_chip — exact upstream field assignments;
/// everything else zero-filled exactly as C does.
#[no_mangle]
static no_irq_chip: SyncStatic<IrqChip> = SyncStatic({
    let mut c = empty_chip();
    c.name = c"none".as_ptr().cast();
    c.irq_startup = Some(noop_ret);
    c.irq_shutdown = Some(noop);
    c.irq_enable = Some(noop);
    c.irq_disable = Some(noop);
    c.irq_ack = Some(ack_bad);
    c.flags = bindings::IRQCHIP_SKIP_SET_WAKE as usize;
    c
});

/// struct irq_chip dummy_irq_chip — exact upstream field assignments.
#[no_mangle]
static dummy_irq_chip: SyncStatic<IrqChip> = SyncStatic({
    let mut c = empty_chip();
    c.name = c"dummy".as_ptr().cast();
    c.irq_startup = Some(noop_ret);
    c.irq_shutdown = Some(noop);
    c.irq_enable = Some(noop);
    c.irq_disable = Some(noop);
    c.irq_ack = Some(noop);
    c.irq_mask = Some(noop);
    c.irq_unmask = Some(noop);
    c.flags = bindings::IRQCHIP_SKIP_SET_WAKE as usize;
    c
});

// upstream: EXPORT_SYMBOL_GPL(dummy_irq_chip) only — no_irq_chip is not exported
kernel::export_c_symbol_gpl!(dummy_irq_chip);
