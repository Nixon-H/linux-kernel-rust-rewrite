// SPDX-License-Identifier: GPL-2.0-or-later
//! Pure-Rust migration of Linux 7.3.7 net/core/netevent.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! Generic network-event notifier chain. The unit is deliberately thin: all
//! chain semantics live in the upstream notifier core, and the three public
//! functions below call the same three extern notifier-core entry points as
//! the C compilation unit. They are not inlined or reimplemented here.
//!
//! `netevent_notif_chain` is the upstream file-local static
//! `ATOMIC_NOTIFIER_HEAD`. On the x86-64 validation configuration
//! (`CONFIG_DEBUG_SPINLOCK` and `CONFIG_DEBUG_LOCK_ALLOC` unset, non-RT),
//! `__SPIN_LOCK_UNLOCKED` is the zeroed queued-spinlock representation, so the
//! correct static initializer is the all-zero `atomic_notifier_head`: lock
//! unlocked and head NULL. This is the same object-verified composition used
//! by the notifier-core port.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

/// Upstream `static ATOMIC_NOTIFIER_HEAD(netevent_notif_chain)`.
///
/// The object itself is genuine Rust static storage with internal linkage.
/// Rust's v0-mangled name cannot satisfy the object-level symbol contract of
/// the C file-local object, so the assembly alias below gives that storage
/// the upstream ELF name without moving its bytes or initializer into
/// assembly.
#[allow(non_upper_case_globals)]
static mut netevent_notif_chain: bindings::atomic_notifier_head = unsafe { core::mem::zeroed() };

// File-local ELF alias for the upstream static object. `.set` creates a local
// alias to the genuine Rust static while preserving its section, size, and
// object type; no data is emitted here. This is linkage metadata only,
// required because Rust has no way to spell a lowercase C-style internal
// symbol name directly.
core::arch::global_asm!(
    ".set netevent_notif_chain, {chain}",
    chain = sym netevent_notif_chain,
);

/// Register a netevent notifier block.
///
/// # Safety
///
/// Upstream contract: `nb` must be a valid notifier block and must remain
/// allocated until it is unregistered.
#[no_mangle]
pub unsafe extern "C" fn register_netevent_notifier(nb: *mut bindings::notifier_block) -> c_int {
    // SAFETY: the static chain is validly initialized storage; `nb` is an
    // upstream-provided notifier block. The callee is the exact extern used
    // by the C unit and owns all chain locking/RCU semantics.
    unsafe {
        bindings::atomic_notifier_chain_register(core::ptr::addr_of_mut!(netevent_notif_chain), nb)
    }
}
kernel::export_c_symbol_gpl!(register_netevent_notifier);

/// Unregister a netevent notifier block.
///
/// # Safety
///
/// Upstream contract: `nb` must be a valid notifier block previously
/// registered on this chain when a successful unregistration is expected.
#[no_mangle]
pub unsafe extern "C" fn unregister_netevent_notifier(nb: *mut bindings::notifier_block) -> c_int {
    // SAFETY: as above; the notifier core performs the removal and the
    // required synchronize_rcu() before returning.
    unsafe {
        bindings::atomic_notifier_chain_unregister(
            core::ptr::addr_of_mut!(netevent_notif_chain),
            nb,
        )
    }
}
kernel::export_c_symbol_gpl!(unregister_netevent_notifier);

/// Call all netevent notifier blocks.
///
/// # Safety
///
/// Upstream contract: `val` and `v` are passed unmodified to every callback;
/// callers and callbacks must agree on their meaning. Callable in atomic
/// context, but callbacks must not sleep.
#[no_mangle]
pub unsafe extern "C" fn call_netevent_notifiers(val: c_ulong, v: *mut c_void) -> c_int {
    // SAFETY: the static chain is validly initialized storage; argument
    // validity is the upstream caller/callback contract.
    unsafe {
        bindings::atomic_notifier_call_chain(
            core::ptr::addr_of_mut!(netevent_notif_chain),
            val,
            v,
        )
    }
}
kernel::export_c_symbol_gpl!(call_netevent_notifiers);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(netevent_rust)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering};

    const NOTIFY_DONE: c_int = 0;
    const NOTIFY_OK: c_int = 1;
    const EEXIST: c_int = 17;
    const ENOENT: c_int = 2;

    // Outside every upstream enum netevent_notif_type value. In-tree netevent
    // consumers switch on the small enum values and ignore this probe event,
    // so the test can exercise the live global chain without feeding a fake
    // neighbour/route object to a real consumer.
    const TEST_EVENT: c_ulong = c_ulong::MAX;

    struct ProbeState {
        ticket: AtomicUsize,
        action: AtomicUsize,
        data: AtomicUsize,
    }

    impl ProbeState {
        fn reset(&self) {
            self.ticket.store(0, Ordering::SeqCst);
            self.action.store(0, Ordering::SeqCst);
            self.data.store(0, Ordering::SeqCst);
        }

        fn record(&self, action: c_ulong, data: *mut c_void) -> bool {
            if data as usize != EXPECTED_TOKEN.load(Ordering::SeqCst) {
                return false;
            }
            let ticket = TEST_SEQUENCE.fetch_add(1, Ordering::SeqCst);
            self.ticket.store(ticket, Ordering::SeqCst);
            self.action.store(action as usize, Ordering::SeqCst);
            self.data.store(data as usize, Ordering::SeqCst);
            true
        }
    }

    static EXPECTED_TOKEN: AtomicUsize = AtomicUsize::new(0);
    static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(1);
    static HIGH_PROBE: ProbeState = ProbeState {
        ticket: AtomicUsize::new(0),
        action: AtomicUsize::new(0),
        data: AtomicUsize::new(0),
    };
    static LOW_PROBE: ProbeState = ProbeState {
        ticket: AtomicUsize::new(0),
        action: AtomicUsize::new(0),
        data: AtomicUsize::new(0),
    };

    unsafe extern "C" fn high_priority_probe(
        _nb: *mut bindings::notifier_block,
        action: c_ulong,
        data: *mut c_void,
    ) -> c_int {
        HIGH_PROBE.record(action, data);
        NOTIFY_DONE
    }

    unsafe extern "C" fn low_priority_probe(
        _nb: *mut bindings::notifier_block,
        action: c_ulong,
        data: *mut c_void,
    ) -> c_int {
        if LOW_PROBE.record(action, data) {
            NOTIFY_OK
        } else {
            NOTIFY_DONE
        }
    }

    unsafe extern "C" fn registration_noop(
        _nb: *mut bindings::notifier_block,
        _action: c_ulong,
        _data: *mut c_void,
    ) -> c_int {
        NOTIFY_DONE
    }

    fn reset_probes() {
        HIGH_PROBE.reset();
        LOW_PROBE.reset();
        TEST_SEQUENCE.store(1, Ordering::SeqCst);
    }

    #[test]
    fn register_unregister_pass_through_status_exact() {
        unsafe {
            let mut nb = bindings::notifier_block {
                notifier_call: Some(registration_noop),
                next: core::ptr::null_mut(),
                priority: 0x3210,
            };
            let nb_ptr = core::ptr::addr_of_mut!(nb);

            let first_register = register_netevent_notifier(nb_ptr);
            let registered = first_register == 0;
            let duplicate_register = if registered {
                register_netevent_notifier(nb_ptr)
            } else {
                0
            };
            let first_unregister = if registered {
                unregister_netevent_notifier(nb_ptr)
            } else {
                0
            };
            let second_unregister = if first_unregister == 0 {
                unregister_netevent_notifier(nb_ptr)
            } else {
                0
            };

            assert_eq!(first_register, 0);
            assert_eq!(duplicate_register, -EEXIST);
            assert_eq!(first_unregister, 0);
            assert_eq!(second_unregister, -ENOENT);
        }
    }

    #[test]
    fn calls_callbacks_in_priority_order_and_forwards_arguments() {
        unsafe {
            let mut token = 0x5a5a_a5a5usize;
            let token_ptr = core::ptr::addr_of_mut!(token).cast::<c_void>();
            EXPECTED_TOKEN.store(token_ptr as usize, Ordering::SeqCst);
            reset_probes();

            // Valid fixtures: a notifier block's function pointer is its only
            // mandatory field. Both blocks stay on this live test stack until
            // after unregister_netevent_notifier(), whose synchronize_rcu()
            // rules out an in-flight callback touching them afterwards.
            let mut low = bindings::notifier_block {
                notifier_call: Some(low_priority_probe),
                next: core::ptr::null_mut(),
                priority: c_int::MIN,
            };
            let mut high = bindings::notifier_block {
                notifier_call: Some(high_priority_probe),
                next: core::ptr::null_mut(),
                priority: 0x4000_0000,
            };
            let low_ptr = core::ptr::addr_of_mut!(low);
            let high_ptr = core::ptr::addr_of_mut!(high);

            // Register low first so priority-ordered insertion, not accident
            // of registration order, determines callback order.
            let low_register = register_netevent_notifier(low_ptr);
            let high_register = register_netevent_notifier(high_ptr);
            let both_registered = low_register == 0 && high_register == 0;

            let call_result = if both_registered {
                call_netevent_notifiers(TEST_EVENT, token_ptr)
            } else {
                -1
            };
            let high_ticket_after_call = HIGH_PROBE.ticket.load(Ordering::SeqCst);
            let low_ticket_after_call = LOW_PROBE.ticket.load(Ordering::SeqCst);
            let high_action = HIGH_PROBE.action.load(Ordering::SeqCst);
            let low_action = LOW_PROBE.action.load(Ordering::SeqCst);
            let high_data = HIGH_PROBE.data.load(Ordering::SeqCst);
            let low_data = LOW_PROBE.data.load(Ordering::SeqCst);

            let high_unregister = if high_register == 0 {
                unregister_netevent_notifier(high_ptr)
            } else {
                0
            };
            let low_unregister = if low_register == 0 {
                unregister_netevent_notifier(low_ptr)
            } else {
                0
            };

            // Keep the token expected across one final call: if either block
            // remained linked after a reportably successful unregister, its
            // callback would still match and record a nonzero ticket.
            reset_probes();
            let post_unregister_call = call_netevent_notifiers(TEST_EVENT, token_ptr);
            let high_ticket_after_unregister = HIGH_PROBE.ticket.load(Ordering::SeqCst);
            let low_ticket_after_unregister = LOW_PROBE.ticket.load(Ordering::SeqCst);
            EXPECTED_TOKEN.store(0, Ordering::SeqCst);

            assert_eq!(low_register, 0);
            assert_eq!(high_register, 0);
            assert_eq!(high_ticket_after_call, 1);
            assert_eq!(low_ticket_after_call, 2);
            assert_eq!(high_action, TEST_EVENT as usize);
            assert_eq!(low_action, TEST_EVENT as usize);
            assert_eq!(high_data, token_ptr as usize);
            assert_eq!(low_data, token_ptr as usize);
            assert_eq!(call_result, NOTIFY_OK);
            assert_eq!(high_unregister, 0);
            assert_eq!(low_unregister, 0);
            assert_eq!(high_ticket_after_unregister, 0);
            assert_eq!(low_ticket_after_unregister, 0);
            // The post-unregister return belongs to foreign subscribers (or is
            // NOTIFY_DONE on an empty chain), so there is no fixed value to
            // assert. Consume it explicitly to keep the call deliberate.
            let _ = post_unregister_call;
        }
    }
}
