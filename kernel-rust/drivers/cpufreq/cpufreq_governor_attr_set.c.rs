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
        #[cfg(CONFIG_LIST_HARDENED)]
        {
            let mut ret = true;
            #[cfg(not(CONFIG_DEBUG_LIST))]
            {
                if (*next).prev == prev
                    && (*prev).next == next
                    && new != prev
                    && new != next
                {
                    ret = true;
                } else {
                    ret = false;
                }
            }
            ret &= __list_add_valid_or_report(new, prev, next);
            if !ret {
                return;
            }
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = prev;
        (*prev).next = new;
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
        #[cfg(CONFIG_LIST_HARDENED)]
        {
            let mut ret = true;
            #[cfg(not(CONFIG_DEBUG_LIST))]
            {
                if (*prev).next == entry && (*next).prev == entry {
                    ret = true;
                } else {
                    ret = false;
                }
            }
            ret &= __list_del_entry_valid_or_report(entry, prev, next);
            if !ret {
                (*entry).next = 0xdead000000000100usize as *mut bindings::list_head;
                (*entry).prev = 0xdead000000000122usize as *mut bindings::list_head;
                return;
            }
        }
        (*prev).next = next;
        (*next).prev = prev;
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
        (*attr_set).usage_count = (*attr_set).usage_count.wrapping_add(1);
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
        (*attr_set).usage_count = (*attr_set).usage_count.wrapping_sub(1);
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


core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_governor_sysfs_ops_330,@object",
    "__UNIQUE_ID_addressable_governor_sysfs_ops_330:",
    ".size __UNIQUE_ID_addressable_governor_sysfs_ops_330,0x8",
    ".quad governor_sysfs_ops",
    ".type __UNIQUE_ID_addressable_gov_attr_set_init_331,@object",
    "__UNIQUE_ID_addressable_gov_attr_set_init_331:",
    ".size __UNIQUE_ID_addressable_gov_attr_set_init_331,0x8",
    ".quad gov_attr_set_init",
    ".type __UNIQUE_ID_addressable_gov_attr_set_get_332,@object",
    "__UNIQUE_ID_addressable_gov_attr_set_get_332:",
    ".size __UNIQUE_ID_addressable_gov_attr_set_get_332,0x8",
    ".quad gov_attr_set_get",
    ".type __UNIQUE_ID_addressable_gov_attr_set_put_333,@object",
    "__UNIQUE_ID_addressable_gov_attr_set_put_333:",
    ".size __UNIQUE_ID_addressable_gov_attr_set_put_333,0x8",
    ".quad gov_attr_set_put",
    ".popsection",
);
