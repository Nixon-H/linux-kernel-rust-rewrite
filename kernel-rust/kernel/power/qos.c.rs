// SPDX-License-Identifier: GPL-2.0-only
//! kernel/power/qos.c — exact Rust transcription.
//!
//! Power Management Quality of Service (PM QoS) support base.
//! Copyright (C) 2020 Intel Corporation (upstream attribution preserved).
//!
//! Config-verified compositions for this build:
//! - CONFIG_CPU_IDLE unset: the entire CPU latency QoS section compiles
//!   out; only the base constraint machinery and the frequency QoS part
//!   survive in the object (object-verified).
//! - CONFIG_PM_QOS_CPU_SYSTEM_WAKEUP irrelevant under the above.
//! - CONFIG_BUG unset: WARN/WARN_ON printf machinery evaporates, but
//!   WARN-if-control-flow conditions survive as pure branching
//!   (object-verified in freq_qos_add_request et al.).
//! - Tracepoints compile to nothing at all: trace_pm_qos_*() vanish
//!   (object-verified, no instructions emitted).
//! - CONFIG_DEBUG_LIST=y: list add/del validation is the direct extern
//!   __list_*_valid_or_report call with the operation skipped on false.
//! - CONFIG_LIST_HARDENED=y: list_del poisons with
//!   LIST_POISON1=0xdead000000000100 / LIST_POISON2=0xdead000000000122.
//! - enum pm_qos_type: UNINITIALIZED=0 MAX=1 MIN=2 (MAX precedes MIN in
//!   this kernel); object-verified against the head->prev/head->next
//!   selection in pm_qos_get_value.
//! - enum freq_qos_req_type: FREQ_QOS_MIN=1 FREQ_QOS_MAX=2.
//! - Object-verified offsets: pm_qos_constraints list@0 target@0x10
//!   default@0x14 no_constraint@0x18 type@0x1c notifiers@0x20;
//!   plist_node prio@0 prio_list@8 node_list@0x18; pm_qos_flags list@0
//!   effective_flags@0x10; pm_qos_flags_request node@0 flags@0x10;
//!   freq_constraints min_freq@0 min_freq_notifiers@0x28 max_freq@0x50
//!   max_freq_notifiers@0x78; blocking_notifier_head rwsem@0 head@0x20;
//!   freq_qos_request type@0 pnode@8 qos@0x30.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(non_snake_case)]

use kernel::bindings::{
    blocking_notifier_head, freq_constraints, freq_qos_request, list_head, notifier_block,
    plist_node, pm_qos_constraints, pm_qos_flags, pm_qos_flags_request, rw_semaphore, spinlock,
};
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

// enum pm_qos_req_action.
const PM_QOS_ADD_REQ: c_int = 0;
const PM_QOS_UPDATE_REQ: c_int = 1;
const PM_QOS_REMOVE_REQ: c_int = 2;

const PM_QOS_DEFAULT_VALUE: i32 = -1;
const PM_QOS_MAX: c_uint = 1;
const PM_QOS_MIN: c_uint = 2;

const FREQ_QOS_MIN: c_uint = 1;
const FREQ_QOS_MAX: c_uint = 2;
const FREQ_QOS_MIN_DEFAULT_VALUE: i32 = 0;
const FREQ_QOS_MAX_DEFAULT_VALUE: i32 = 0x7fffffff;

const EINVAL_C: c_int = 22;
const MAX_ERRNO_NEG: c_ulong = 0xfffffffffffff000;

const LIST_POISON1_C: c_ulong = 0xdead000000000100;
const LIST_POISON2_C: c_ulong = 0xdead000000000122;

unsafe extern "C" {
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: c_ulong);
    fn plist_add(node: *mut plist_node, head: *mut c_void);
    fn plist_del(node: *mut plist_node, head: *mut c_void);
    fn blocking_notifier_call_chain(nh: *mut blocking_notifier_head, val: c_long, v: *mut c_void) -> c_int;
    fn blocking_notifier_chain_register(nh: *mut blocking_notifier_head, n: *mut notifier_block) -> c_int;
    fn blocking_notifier_chain_unregister(nh: *mut blocking_notifier_head, n: *mut notifier_block) -> c_int;
    fn __init_rwsem(sem: *mut rw_semaphore, name: *const i8, key: *mut c_void);
    fn __list_add_valid_or_report(new: *mut list_head, prev: *mut list_head, next: *mut list_head) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut list_head) -> bool;
}

/// IS_ERR_OR_NULL().
#[inline(always)]
fn is_err_or_null(p: *mut c_void) -> bool {
    p.is_null() || (p as c_ulong) > MAX_ERRNO_NEG
}

/// plist_head_empty() — node_list.next == &node_list.
#[inline(always)]
unsafe fn plist_head_empty(head: *mut c_void) -> bool {
    unsafe {
        let next = core::ptr::read_volatile(head.cast::<*mut list_head>());
        next.cast::<c_void>() == head
    }
}

/// plist_node_init().
#[inline(always)]
unsafe fn plist_node_init(node: *mut plist_node, prio: c_int) {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*node).prio), prio);
        let pl = core::ptr::addr_of_mut!((*node).prio_list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*pl).next), pl);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*pl).prev), pl);
        let nl = core::ptr::addr_of_mut!((*node).node_list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*nl).next), nl);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*nl).prev), nl);
    }
}

/// plist_first() — container_of(head->next, plist_node, node_list).
#[inline(always)]
unsafe fn plist_first(head: *mut c_void) -> *mut plist_node {
    unsafe {
        let next = core::ptr::read_volatile(head.cast::<*mut list_head>());
        (next.cast::<u8>()).sub(0x18).cast::<plist_node>()
    }
}

/// plist_last() — container_of(head->prev, plist_node, node_list).
#[inline(always)]
unsafe fn plist_last(head: *mut c_void) -> *mut plist_node {
    unsafe {
        let prev = core::ptr::read_volatile((head.cast::<*mut list_head>()).add(1));
        (prev.cast::<u8>()).sub(0x18).cast::<plist_node>()
    }
}

/// list_add composition with the DEBUG_LIST validator: validate first,
/// skip the linkage when invalid.
#[inline(always)]
unsafe fn list_add_validated(new: *mut list_head, prev: *mut list_head, next: *mut list_head) {
    unsafe {
        if __list_add_valid_or_report(new, prev, next) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), new);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), next);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
        }
    }
}

/// list_add_tail().
#[inline(always)]
unsafe fn list_add_tail(new: *mut list_head, head: *mut list_head) {
    unsafe {
        let prev = core::ptr::read_volatile(core::ptr::addr_of!((*head).prev));
        list_add_validated(new, prev, head);
    }
}

/// list_del composition: validator-gated unlink plus LIST_HARDENED poison.
#[inline(always)]
unsafe fn list_del(entry: *mut list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*entry).next));
            let prev = core::ptr::read_volatile(core::ptr::addr_of!((*entry).prev));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*entry).next),
            LIST_POISON1_C as *mut list_head,
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*entry).prev),
            LIST_POISON2_C as *mut list_head,
        );
    }
}

/// INIT_LIST_HEAD().
#[inline(always)]
unsafe fn init_list_head(list: *mut list_head) {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

/// list_empty().
#[inline(always)]
unsafe fn list_empty(head: *mut list_head) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head }
}

/// spin_lock_irqsave/spin_unlock_irqrestore pass-throughs.
#[inline(always)]
unsafe fn spin_lock_irqsave_c(lock: *mut c_void, flags: *mut c_ulong) {
    unsafe {
        let f = _raw_spin_lock_irqsave(lock);
        core::ptr::write_volatile(flags, f);
    }
}

#[inline(always)]
unsafe fn spin_unlock_irqrestore_c(lock: *mut c_void, flags: c_ulong) {
    unsafe { _raw_spin_unlock_irqrestore(lock, flags) }
}

/// pm_qos_lock — the file-static spinlock in bss (zero content).
#[inline(always)]
fn pm_qos_lock() -> *mut c_void {
    unsafe extern "C" {
        #[link_name = "pm_qos_lock"]
        static PM_QOS_LOCK: spinlock;
    }
    core::ptr::addr_of!(PM_QOS_LOCK) as *mut c_void
}

/// pm_qos_read_value - Return the current effective constraint value.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn pm_qos_read_value(c: *mut pm_qos_constraints) -> i32 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*c).target_value)) }
}

/// pm_qos_get_value (upstream static).
unsafe fn pm_qos_get_value_impl(c: *mut pm_qos_constraints) -> i32 {
    unsafe {
        if plist_head_empty(core::ptr::addr_of_mut!((*c).list).cast::<c_void>()) {
            return core::ptr::read_volatile(core::ptr::addr_of!((*c).no_constraint_value));
        }
        let ty = core::ptr::read_volatile(core::ptr::addr_of!((*c).type_));
        match ty {
            x if x == PM_QOS_MIN => core::ptr::read_volatile(core::ptr::addr_of!(
                (*plist_first(core::ptr::addr_of_mut!((*c).list).cast::<c_void>())).prio
            )),
            x if x == PM_QOS_MAX => core::ptr::read_volatile(core::ptr::addr_of!(
                (*plist_last(core::ptr::addr_of_mut!((*c).list).cast::<c_void>())).prio
            )),
            _ => PM_QOS_DEFAULT_VALUE, // WARN machinery evaporates.
        }
    }
}

/// pm_qos_set_value — WRITE_ONCE of the aggregate.
#[inline(always)]
unsafe fn pm_qos_set_value(c: *mut pm_qos_constraints, value: i32) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).target_value), value) }
}

/// pm_qos_update_target - Update a list of PM QoS constraint requests.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn pm_qos_update_target(
    c: *mut pm_qos_constraints,
    node: *mut plist_node,
    action: c_int,
    value: c_int,
) -> c_int {
    unsafe {
        let mut flags: c_ulong = 0;
        let lock = pm_qos_lock();
        spin_lock_irqsave_c(lock, core::ptr::addr_of_mut!(flags));

        let prev_value = pm_qos_get_value_impl(c);
        let new_value = if value == PM_QOS_DEFAULT_VALUE as c_int {
            core::ptr::read_volatile(core::ptr::addr_of!((*c).default_value))
        } else {
            value
        };

        match action {
            x if x == PM_QOS_REMOVE_REQ => {
                plist_del(node, core::ptr::addr_of_mut!((*c).list).cast::<c_void>());
            }
            x if x == PM_QOS_UPDATE_REQ => {
                plist_del(node, core::ptr::addr_of_mut!((*c).list).cast::<c_void>());
                plist_node_init(node, new_value);
                plist_add(node, core::ptr::addr_of_mut!((*c).list).cast::<c_void>());
            }
            x if x == PM_QOS_ADD_REQ => {
                plist_node_init(node, new_value);
                plist_add(node, core::ptr::addr_of_mut!((*c).list).cast::<c_void>());
            }
            _ => {}
        }

        let curr_value = pm_qos_get_value_impl(c);
        pm_qos_set_value(c, curr_value);

        spin_unlock_irqrestore_c(lock, core::ptr::read_volatile(core::ptr::addr_of!(flags)));

        // trace_pm_qos_update_target() compiles to nothing.

        if prev_value == curr_value {
            return 0;
        }

        let notifiers = core::ptr::read_volatile(core::ptr::addr_of!((*c).notifiers));
        if !notifiers.is_null() {
            blocking_notifier_call_chain(notifiers, curr_value as c_long, core::ptr::null_mut());
        }
        1
    }
}

/// pm_qos_flags_remove_req (upstream static).
unsafe fn pm_qos_flags_remove_req_impl(pqf: *mut pm_qos_flags, req: *mut pm_qos_flags_request) {
    unsafe {
        let mut val: i32 = 0;
        list_del(core::ptr::addr_of_mut!((*req).node));
        // list_for_each_entry(req, &pqf->list, node) val |= req->flags.
        let head = core::ptr::addr_of_mut!((*pqf).list);
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        while pos != head {
            let entry = (pos.cast::<u8>()).cast::<pm_qos_flags_request>(); // node at offset 0
            val |= core::ptr::read_volatile(core::ptr::addr_of!((*entry).flags));
            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*pqf).effective_flags), val);
    }
}

/// pm_qos_update_flags - Update a set of PM QoS flags.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn pm_qos_update_flags(
    pqf: *mut pm_qos_flags,
    req: *mut pm_qos_flags_request,
    action: c_int,
    val: i32,
) -> bool {
    unsafe {
        let mut irqflags: c_ulong = 0;
        let lock = pm_qos_lock();
        spin_lock_irqsave_c(lock, core::ptr::addr_of_mut!(irqflags));

        let head = core::ptr::addr_of_mut!((*pqf).list);
        let prev_value = if list_empty(head) {
            0
        } else {
            core::ptr::read_volatile(core::ptr::addr_of!((*pqf).effective_flags))
        };

        match action {
            x if x == PM_QOS_REMOVE_REQ => {
                pm_qos_flags_remove_req_impl(pqf, req);
            }
            x if x == PM_QOS_UPDATE_REQ => {
                pm_qos_flags_remove_req_impl(pqf, req);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).flags), val);
                init_list_head(core::ptr::addr_of_mut!((*req).node));
                list_add_tail(core::ptr::addr_of_mut!((*req).node), head);
                let cur = core::ptr::read_volatile(core::ptr::addr_of!((*pqf).effective_flags));
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*pqf).effective_flags), cur | val);
            }
            x if x == PM_QOS_ADD_REQ => {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).flags), val);
                init_list_head(core::ptr::addr_of_mut!((*req).node));
                list_add_tail(core::ptr::addr_of_mut!((*req).node), head);
                let cur = core::ptr::read_volatile(core::ptr::addr_of!((*pqf).effective_flags));
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*pqf).effective_flags), cur | val);
            }
            _ => {}
        }

        let curr_value = if list_empty(head) {
            0
        } else {
            core::ptr::read_volatile(core::ptr::addr_of!((*pqf).effective_flags))
        };

        spin_unlock_irqrestore_c(lock, core::ptr::read_volatile(core::ptr::addr_of!(irqflags)));

        // trace_pm_qos_update_flags() compiles to nothing.

        prev_value != curr_value
    }
}

/* Definitions related to the frequency QoS. */

/// freq_qos_value_invalid().
#[inline(always)]
fn freq_qos_value_invalid(value: i32) -> bool {
    value < 0 && value != PM_QOS_DEFAULT_VALUE
}

/// freq_constraints_init - Initialize frequency QoS constraints.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_constraints_init(qos: *mut freq_constraints) {
    unsafe {
        let mut c = core::ptr::addr_of_mut!((*qos).min_freq);
        plist_head_init(c);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).target_value), FREQ_QOS_MIN_DEFAULT_VALUE);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).default_value), FREQ_QOS_MIN_DEFAULT_VALUE);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).no_constraint_value), FREQ_QOS_MIN_DEFAULT_VALUE);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).type_), PM_QOS_MAX);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*c).notifiers),
            core::ptr::addr_of_mut!((*qos).min_freq_notifiers),
        );
        blocking_init_notifier_head(core::ptr::read_volatile(core::ptr::addr_of!((*c).notifiers)));

        c = core::ptr::addr_of_mut!((*qos).max_freq);
        plist_head_init(c);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).target_value), FREQ_QOS_MAX_DEFAULT_VALUE);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).default_value), FREQ_QOS_MAX_DEFAULT_VALUE);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).no_constraint_value), FREQ_QOS_MAX_DEFAULT_VALUE);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*c).type_), PM_QOS_MIN);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*c).notifiers),
            core::ptr::addr_of_mut!((*qos).max_freq_notifiers),
        );
        blocking_init_notifier_head(core::ptr::read_volatile(core::ptr::addr_of!((*c).notifiers)));
    }
}

/// plist_head_init().
#[inline(always)]
unsafe fn plist_head_init(head: *mut pm_qos_constraints) {
    unsafe {
        let nl = head.cast::<list_head>();
        init_list_head(nl);
    }
}

/// BLOCKING_INIT_NOTIFIER_HEAD — __init_rwsem plus NULL head.  The key
/// pointer reproduces the zero-size bss lock class keys of the pristine
/// object.
#[inline(always)]
unsafe fn blocking_init_notifier_head(nh: *mut blocking_notifier_head) {
    unsafe extern "C" {
        #[link_name = "__qos_rwsem_name"]
        static RWSEM_NAME: i8;
        #[link_name = "__key.0"]
        static KEY0: i8;
    }
    unsafe {
        __init_rwsem(
            core::ptr::addr_of_mut!((*nh).rwsem),
            core::ptr::addr_of!(RWSEM_NAME),
            core::ptr::addr_of!(KEY0) as *mut c_void,
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*nh).head),
            core::ptr::null_mut(),
        );
    }
}

/// freq_qos_read_value - Get frequency QoS constraint for a given list.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_qos_read_value(qos: *mut freq_constraints, type_: c_uint) -> i32 {
    unsafe {
        match type_ {
            x if x == FREQ_QOS_MIN => {
                if is_err_or_null(qos.cast::<c_void>()) {
                    FREQ_QOS_MIN_DEFAULT_VALUE
                } else {
                    pm_qos_read_value(core::ptr::addr_of_mut!((*qos).min_freq))
                }
            }
            x if x == FREQ_QOS_MAX => {
                if is_err_or_null(qos.cast::<c_void>()) {
                    FREQ_QOS_MAX_DEFAULT_VALUE
                } else {
                    pm_qos_read_value(core::ptr::addr_of_mut!((*qos).max_freq))
                }
            }
            _ => 0, // WARN_ON(1) machinery evaporates.
        }
    }
}

/// freq_qos_apply - Add/modify/remove frequency QoS request.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_qos_apply(
    req: *mut freq_qos_request,
    action: c_int,
    value: i32,
) -> c_int {
    unsafe {
        let ty = core::ptr::read_volatile(core::ptr::addr_of!((*req).type_));
        let qos = core::ptr::read_volatile(core::ptr::addr_of!((*req).qos));
        match ty {
            x if x == FREQ_QOS_MIN => pm_qos_update_target(
                core::ptr::addr_of_mut!((*qos).min_freq),
                core::ptr::addr_of_mut!((*req).pnode),
                action,
                value,
            ),
            x if x == FREQ_QOS_MAX => pm_qos_update_target(
                core::ptr::addr_of_mut!((*qos).max_freq),
                core::ptr::addr_of_mut!((*req).pnode),
                action,
                value,
            ),
            _ => -(EINVAL_C),
        }
    }
}

/// freq_qos_request_active().
#[inline(always)]
unsafe fn freq_qos_request_active(req: *mut freq_qos_request) -> bool {
    unsafe {
        !is_err_or_null(core::ptr::read_volatile(core::ptr::addr_of!((*req).qos)).cast::<c_void>())
    }
}

/// freq_qos_add_request - Insert new frequency QoS request into a list.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_qos_add_request(
    qos: *mut freq_constraints,
    req: *mut freq_qos_request,
    type_: c_uint,
    value: i32,
) -> c_int {
    unsafe {
        if is_err_or_null(qos.cast::<c_void>()) || req.is_null() || freq_qos_value_invalid(value) {
            return -(EINVAL_C);
        }

        // WARN() printf machinery evaporates; the condition control flow
        // survives (object-verified).
        if freq_qos_request_active(req) {
            return -(EINVAL_C);
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).qos), qos);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).type_), type_);
        let ret = freq_qos_apply(req, PM_QOS_ADD_REQ, value);
        if ret < 0 {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).qos), core::ptr::null_mut());
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).type_), 0);
        }
        ret
    }
}

/// freq_qos_update_request - Modify existing frequency QoS request.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_qos_update_request(req: *mut freq_qos_request, new_value: i32) -> c_int {
    unsafe {
        if req.is_null() || freq_qos_value_invalid(new_value) {
            return -(EINVAL_C);
        }

        if !freq_qos_request_active(req) {
            return -(EINVAL_C);
        }

        if core::ptr::read_volatile(core::ptr::addr_of!((*req).pnode.prio)) == new_value {
            return 0;
        }

        freq_qos_apply(req, PM_QOS_UPDATE_REQ, new_value)
    }
}

/// freq_qos_remove_request - Remove frequency QoS request from its list.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_qos_remove_request(req: *mut freq_qos_request) -> c_int {
    unsafe {
        if req.is_null() {
            return -(EINVAL_C);
        }

        if !freq_qos_request_active(req) {
            return -(EINVAL_C);
        }

        let ret = freq_qos_apply(req, PM_QOS_REMOVE_REQ, PM_QOS_DEFAULT_VALUE);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).qos), core::ptr::null_mut());
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*req).type_), 0);
        ret
    }
}

/// freq_qos_add_notifier - Add frequency QoS change notifier.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_qos_add_notifier(
    qos: *mut freq_constraints,
    type_: c_uint,
    notifier: *mut notifier_block,
) -> c_int {
    unsafe {
        if is_err_or_null(qos.cast::<c_void>()) || notifier.is_null() {
            return -(EINVAL_C);
        }
        match type_ {
            x if x == FREQ_QOS_MIN => {
                let nh = core::ptr::read_volatile(core::ptr::addr_of!((*qos).min_freq.notifiers));
                blocking_notifier_chain_register(nh, notifier)
            }
            x if x == FREQ_QOS_MAX => {
                let nh = core::ptr::read_volatile(core::ptr::addr_of!((*qos).max_freq.notifiers));
                blocking_notifier_chain_register(nh, notifier)
            }
            _ => -(EINVAL_C), // WARN_ON(1) evaporates.
        }
    }
}

/// freq_qos_remove_notifier - Remove frequency QoS change notifier.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn freq_qos_remove_notifier(
    qos: *mut freq_constraints,
    type_: c_uint,
    notifier: *mut notifier_block,
) -> c_int {
    unsafe {
        if is_err_or_null(qos.cast::<c_void>()) || notifier.is_null() {
            return -(EINVAL_C);
        }
        match type_ {
            x if x == FREQ_QOS_MIN => {
                let nh = core::ptr::read_volatile(core::ptr::addr_of!((*qos).min_freq.notifiers));
                blocking_notifier_chain_unregister(nh, notifier)
            }
            x if x == FREQ_QOS_MAX => {
                let nh = core::ptr::read_volatile(core::ptr::addr_of!((*qos).max_freq.notifiers));
                blocking_notifier_chain_unregister(nh, notifier)
            }
            _ => -(EINVAL_C), // WARN_ON(1) evaporates.
        }
    }
}

// ---------------------------------------------------------------------------
// Exact metadata emission: pm_qos_lock bss object, rwsem name string, the
// zero-size lock class keys, the export section in source order, and the
// addressable records in reverse-unique-id order.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    // pm_qos_lock — DEFINE_SPINLOCK in bss, plus the two degenerate
    // zero-size lock class keys co-located at bss+0 exactly as in the
    // pristine object.
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    ".type pm_qos_lock,@object",
    "pm_qos_lock:",
    "__key.0:",
    "__key.1:",
    ".zero 4",
    ".size pm_qos_lock, 4",
    ".previous",
    // The rwsem lockdep name shared by both notifier head initializations.
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "__qos_rwsem_name:",
    ".asciz \"&(c->notifiers)->rwsem\"",
    ".previous",
    // Export records in source order.
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_freq_qos_add_request:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad freq_qos_add_request",
    "__export_symbol_freq_qos_update_request:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad freq_qos_update_request",
    "__export_symbol_freq_qos_remove_request:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad freq_qos_remove_request",
    "__export_symbol_freq_qos_add_notifier:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad freq_qos_add_notifier",
    "__export_symbol_freq_qos_remove_notifier:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad freq_qos_remove_notifier",
    ".previous",
    // Addressable records in reverse-unique-id order.
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_freq_qos_remove_notifier_490:",
    ".quad freq_qos_remove_notifier",
    "__UNIQUE_ID_addressable_freq_qos_add_notifier_489:",
    ".quad freq_qos_add_notifier",
    "__UNIQUE_ID_addressable_freq_qos_remove_request_488:",
    ".quad freq_qos_remove_request",
    "__UNIQUE_ID_addressable_freq_qos_update_request_487:",
    ".quad freq_qos_update_request",
    "__UNIQUE_ID_addressable_freq_qos_add_request_486:",
    ".quad freq_qos_add_request",
    ".previous",
    options(att_syntax),
);

// File-local ELF aliases carrying the exact upstream static names.
core::arch::global_asm!(
    ".type pm_qos_get_value,@function",
    ".set pm_qos_get_value, {get_value}",
    ".type pm_qos_flags_remove_req,@function",
    ".set pm_qos_flags_remove_req, {flags_remove}",
    get_value = sym pm_qos_get_value_impl,
    flags_remove = sym pm_qos_flags_remove_req_impl,
    options(att_syntax),
);
