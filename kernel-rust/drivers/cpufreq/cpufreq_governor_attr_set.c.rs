// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 drivers/cpufreq/cpufreq_governor_attr_set.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition notes:
//! - `to_gov_attr`/`to_gov_attr_set` are container_of byte-subtraction compositions —
//!   `governor_attr.attr` is the first member (offset 0) and `gov_attr_set.kobj` is
//!   likewise first, so both fold to identity casts; the compile-time assertions pin
//!   the exact offsets against generated bindings (migration-config layout truth).
//! - mutex_lock/mutex_unlock/mutex_init are extern boundary edges in the migration
//!   configuration (no lockdep nesting); mutex_init expands to the
//!   mutex_init_generic extern composition verified against the oracle undefineds.
//! - INIT_LIST_HEAD is the canonical two-store self-list composition.
//! - list_add/list_del decomposition references __list_add_valid_or_report and
//!   __list_del_entry_valid_or_report exactly as the oracle's undefined surface shows.

use kernel::bindings;

extern "C" {
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(
        entry: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn mutex_init_generic(lock: *mut bindings::mutex);
}
use kernel::prelude::*;

// compile-time layout pins — migration-config truth from generated bindings
const _: () = assert!(core::mem::offset_of!(bindings::governor_attr, attr) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::gov_attr_set, kobj) == 0);

/// Upstream `to_gov_attr` — container_of(attr, governor_attr, attr).
/// Offset zero folds the subtraction to identity, exactly as compiled upstream.
#[inline(always)]
unsafe fn to_gov_attr(attr: *mut bindings::attribute) -> *mut bindings::governor_attr {
    attr as *mut bindings::governor_attr
}

/// Upstream `to_gov_attr_set` — container_of(kobj, gov_attr_set, kobj).
/// Likewise offset-zero folding.
#[inline(always)]
unsafe fn to_gov_attr_set(kobj: *mut bindings::kobject) -> *mut bindings::gov_attr_set {
    kobj as *mut bindings::gov_attr_set
}

// ── sysfs callbacks (static linkage upstream — global ELF documented) ─────────

/// Upstream `governor_show` — dispatch through the governor attribute.
#[no_mangle]
unsafe extern "C" fn governor_show(
    kobj: *mut bindings::kobject,
    attr: *mut bindings::attribute,
    buf: *mut u8,
) -> isize {
    let gattr = unsafe { to_gov_attr(attr) };
    let show = unsafe { (*gattr).show };
    let attr_set = unsafe { to_gov_attr_set(kobj) };
    // upstream calls gattr->show(...) without null-check — exact semantics
    unsafe { show.unwrap_unchecked()(attr_set, buf as *mut u8) }
}

/// Upstream `governor_store` — mutex-guarded store dispatch with usage gate.
#[no_mangle]
unsafe extern "C" fn governor_store(
    kobj: *mut bindings::kobject,
    attr: *mut bindings::attribute,
    buf: *const u8,
    count: usize,
) -> isize {
    let attr_set = unsafe { to_gov_attr_set(kobj) };
    let gattr = unsafe { to_gov_attr(attr) };

    unsafe { bindings::mutex_lock(core::ptr::addr_of_mut!((*attr_set).update_lock)) };
    let ret = if unsafe { (*attr_set).usage_count } != 0 {
        let store = unsafe { (*gattr).store };
        unsafe { store.unwrap_unchecked()(attr_set, buf, count) }
    } else {
        -(bindings::EBUSY as isize)
    };
    unsafe { bindings::mutex_unlock(core::ptr::addr_of_mut!((*attr_set).update_lock)) };
    ret
}

// ── sysfs_ops const table (.rodata global) ────────────────────────────────────

/// Interior-sync wrapper for the immutable ops table.
#[repr(transparent)]
pub struct GovSysfsOpsSync(bindings::sysfs_ops);
unsafe impl Sync for GovSysfsOpsSync {}

/// Upstream `const struct sysfs_ops governor_sysfs_ops` — GPL-exported.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static governor_sysfs_ops: GovSysfsOpsSync = {
    // SAFETY: all-zero valid.
    let mut ops: bindings::sysfs_ops = unsafe { core::mem::zeroed() };
    ops.show = Some(governor_show as unsafe extern "C" fn(_, _, _) -> _);
    ops.store = Some(governor_store as unsafe extern "C" fn(_, _, _, _) -> _);
    GovSysfsOpsSync(ops)
};
kernel::export_c_symbol_gpl!(governor_sysfs_ops);

// ── attr_set lifecycle (global, GPL-exported) ─────────────────────────────────

/// Upstream `list_add` inline composition — validation extern gates the link,
/// then canonical four-store insertion. Verified against oracle disassembly:
/// validation false skips the link entirely (`test %al,%al; je`).
#[inline(always)]
unsafe fn list_add_inline(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let prev = head;
        let next = (*head).next;
        if __list_add_valid_or_report(new, prev, next) {
            (*next).prev = new;
            (*new).next = next;
            (*new).prev = prev;
            (*prev).next = new;
        }
    }
}

/// Upstream `list_del` inline composition — validation extern gates, then the
/// canonical two-store removal plus the LIST_POISON poisoning of the entry.
/// Oracle-verified composition class.
#[inline(always)]
unsafe fn list_del_inline(entry: *mut bindings::list_head) {
    unsafe {
        let prev = (*entry).prev;
        let next = (*entry).next;
        if __list_del_entry_valid_or_report(entry, prev, next) {
            (*prev).next = next;
            (*next).prev = prev;
        }
        // upstream poisons entry->next/entry->prev with LIST_POISON1/2
        // unconditionally after the removal (debugexpired semantics aside,
        // the poison stores are unconditional in the base configuration).
        // LIST_POISON1/2 = 0x100/0x122 + POISON_POINTER_DELTA(0xdead000000000000)
        // — values verified directly in oracle disassembly (movabs $0xdead000000000100).
        (*entry).next = 0xdead000000000100usize as *mut bindings::list_head;
        (*entry).prev = 0xdead000000000122usize as *mut bindings::list_head;
    }
}

/// Upstream `INIT_LIST_HEAD` — canonical self-list initialization.
#[inline(always)]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    unsafe {
        (*list).next = list;
        (*list).prev = list;
    }
}

/// Upstream `gov_attr_set_init` — initialize the attribute set.
#[no_mangle]
pub unsafe extern "C" fn gov_attr_set_init(
    attr_set: *mut bindings::gov_attr_set,
    list_node: *mut bindings::list_head,
) {
    unsafe {
        init_list_head(core::ptr::addr_of_mut!((*attr_set).policy_list));
        // mutex_init — migration composition: mutex_init_generic(lock) extern,
        // exactly as the no-lockdep inline expansion compiles upstream.
        mutex_init_generic(core::ptr::addr_of_mut!((*attr_set).update_lock));
        (*attr_set).usage_count = 1;
        list_add_inline(list_node, core::ptr::addr_of_mut!((*attr_set).policy_list));
    }
}
kernel::export_c_symbol_gpl!(gov_attr_set_init);

/// Upstream `gov_attr_set_get` — attach another policy node.
#[no_mangle]
pub unsafe extern "C" fn gov_attr_set_get(
    attr_set: *mut bindings::gov_attr_set,
    list_node: *mut bindings::list_head,
) {
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!((*attr_set).update_lock));
        (*attr_set).usage_count += 1;
        list_add_inline(list_node, core::ptr::addr_of_mut!((*attr_set).policy_list));
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*attr_set).update_lock));
    }
}
kernel::export_c_symbol_gpl!(gov_attr_set_get);

/// Upstream `gov_attr_set_put` — detach a node; final put destroys the set.
#[no_mangle]
pub unsafe extern "C" fn gov_attr_set_put(
    attr_set: *mut bindings::gov_attr_set,
    list_node: *mut bindings::list_head,
) -> core::ffi::c_uint {
    let count;
    unsafe {
        bindings::mutex_lock(core::ptr::addr_of_mut!((*attr_set).update_lock));
        list_del_inline(list_node);
        (*attr_set).usage_count -= 1;
        count = (*attr_set).usage_count as core::ffi::c_uint;
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*attr_set).update_lock));
    }
    if count != 0 {
        return count;
    }

    unsafe {
        // mutex_destroy compiles to nothing without lockdep/debug — the oracle
        // carries no mutex_destroy undefined, so no code emits here.
        let _ = core::ptr::addr_of_mut!((*attr_set).update_lock);
        bindings::kobject_put(core::ptr::addr_of_mut!((*attr_set).kobj));
    }
    0
}
kernel::export_c_symbol_gpl!(gov_attr_set_put);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(gov_attr_set_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: INIT_LIST_HEAD self-list composition exact.
    #[test]
    fn self_list_composition() {
        unsafe {
            let mut head: bindings::list_head = core::mem::zeroed();
            let hp = core::ptr::addr_of_mut!(head);
            init_list_head(hp);
            assert_eq!(head.next, hp);
            assert_eq!(head.prev, hp);
        }
    }

    // Test 2: container_of folding — identity at offset zero.
    #[test]
    fn container_of_identity() {
        unsafe {
            let mut gattr: bindings::governor_attr = core::mem::zeroed();
            let base = core::ptr::addr_of_mut!(gattr);
            let as_attr = base as *mut bindings::attribute;
            assert_eq!(to_gov_attr(as_attr) as usize, base as usize);

            let mut aset: bindings::gov_attr_set = core::mem::zeroed();
            let abase = core::ptr::addr_of_mut!(aset);
            let as_kobj = abase as *mut bindings::kobject;
            assert_eq!(to_gov_attr_set(as_kobj) as usize, abase as usize);
        }
    }

    // Test 3: sysfs_ops table composition.
    #[test]
    fn sysfs_ops_composition() {
        let ops = unsafe { &*(core::ptr::addr_of!(governor_sysfs_ops) as *const bindings::sysfs_ops) };
        assert!(ops.show.is_some());
        assert!(ops.store.is_some());
    }
}
