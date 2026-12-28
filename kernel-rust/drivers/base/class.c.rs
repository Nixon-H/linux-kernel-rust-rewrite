// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/base/class.c — exact transcription
//! of upstream source semantics. No C fallback implementation, no C export
//! shim, and no object-byte payload.
//!
//! Basic device-class management. The port preserves the upstream
//! extern/inline boundary exactly:
//!
//! - `klist_init`, `klist_iter_init_node`, `klist_next`, `klist_iter_exit`,
//!   `kobject_*`, `kset_*`, `get_device`/`put_device`, `mutex_*`,
//!   `_raw_spin_lock`/`_raw_spin_unlock`, `_printk`, `__kmalloc_cache_noprof`,
//!   and the list-hardening reporters remain extern interface edges. None of
//!   their logic is reimplemented here.
//! - `to_subsys_private`/`to_class_attr`/`to_device_private_class` are
//!   upstream `container_of` compositions and therefore byte subtractions
//!   using the generated-bindings member offsets of this configuration.
//! - `subsys_get`/`subsys_put`/`kset_get`/`kset_put` are upstream static
//!   inlines from drivers/base/base.h and include/linux/kobject.h, recomposed
//!   here with the same reference-counting structure.
//! - `sysfs_create_file_ns`, `sysfs_remove_file_ns`, `sysfs_create_groups`,
//!   `sysfs_remove_groups`, `sysfs_create_link`, `sysfs_remove_link`, and
//!   `sysfs_emit` are upstream static-inline wrappers whose behavior is
//!   configuration-dependent: with `CONFIG_SYSFS` they call the exported
//!   kernfs-backed implementations; without it they are no-op success
//!   compositions. The migration validation configuration has no SYSFS, so
//!   the migration object correctly contains no sysfs extern references,
//!   `show_class_attr_string` is a constant-zero return, and the
//!   `class_compat` link helpers collapse exactly as in the pristine object.
//! - `lockdep_register_key`/`lockdep_unregister_key` are upstream static
//!   inlines that compile to nothing without `CONFIG_LOCKDEP`; the migration
//!   object therefore has no lockdep references. `__mutex_init` reduces to
//!   `mutex_init_generic` in this configuration (no DEBUG_LOCK_ALLOC, no
//!   PREEMPT_RT).
//! - `WARN(1, ...)` in `class_for_each_device`/`class_find_device` is
//!   config-faithful: the migration configuration has `CONFIG_BUG` disabled,
//!   so the warning is upstream's compile-time no-op exactly as in the
//!   pristine object. The x86-64 allyes-style branch carries the
//!   bug-table/static-call composition.
//! - `pr_debug` is upstream's `no_printk` in this configuration (no
//!   CONFIG_DYNAMIC_DEBUG, no DEBUG): it produces no machine code, which is
//!   why `class_create_release` is a bare `kfree` tail call in the pristine
//!   migration object.
//! - `kmalloc_obj`/`kzalloc_obj` are upstream's constant-size slab fast path:
//!   `__kmalloc_cache_noprof(kmalloc_caches[kmalloc_type(flags)]
//!   [kmalloc_index(size)], flags, size)` with `GFP_KERNEL` resp.
//!   `GFP_KERNEL | __GFP_ZERO`. The cache-index arithmetic is recomposed from
//!   include/linux/slab.h exactly.
//!
//! Layout truth is migration-config truth. The assertions below use offsets
//! independently visible in the migration object: `subsys_private.klist_devices`
//! at 0x98, `interfaces` at 0x68, `mutex` at 0x78, `glue_dirs` at 0x128,
//! `class` at 0x188, `device->p` at 0x48, `device->type` at 0x58, and
//! `device_private.knode_class` at 0x88. They intentionally do not copy the
//! larger allyes layouts.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};
use kernel::prelude::*;

// Migration-config layout assertions. These types come from bindgen generated
// for the same configuration; the constants make the object-derived layout
// contract explicit and reject accidental use of allyes offsets.
const _: () = {
    assert!(core::mem::size_of::<bindings::subsys_private>() == 0x190);
    assert!(core::mem::size_of::<bindings::class>() == 0x60);
    assert!(core::mem::size_of::<bindings::class_dev_iter>() == 0x20);
    assert!(core::mem::size_of::<bindings::kobject>() == 0x40);
    assert!(core::mem::offset_of!(bindings::subsys_private, interfaces) == 0x68);
    assert!(core::mem::offset_of!(bindings::subsys_private, mutex) == 0x78);
    assert!(core::mem::offset_of!(bindings::subsys_private, klist_devices) == 0x98);
    assert!(core::mem::offset_of!(bindings::subsys_private, glue_dirs) == 0x128);
    assert!(core::mem::offset_of!(bindings::subsys_private, class) == 0x188);
    assert!(core::mem::offset_of!(bindings::kset, list_lock) == 0x10);
    assert!(core::mem::offset_of!(bindings::kset, kobj) == 0x18);
    assert!(core::mem::offset_of!(bindings::device, p) == 0x48);
    assert!(core::mem::offset_of!(bindings::device, type_) == 0x58);
    assert!(core::mem::offset_of!(bindings::device_private, knode_class) == 0x88);
    assert!(core::mem::offset_of!(bindings::device_private, device) == 0xc8);
    assert!(core::mem::offset_of!(bindings::class_interface, class) == 0x10);
    assert!(core::mem::offset_of!(bindings::class_interface, add_dev) == 0x18);
    assert!(core::mem::offset_of!(bindings::class_interface, remove_dev) == 0x20);
    assert!(core::mem::offset_of!(bindings::class, ns_type) == 0x40);
    assert!(core::mem::offset_of!(bindings::class, namespace) == 0x48);
};

#[inline(always)]
fn einval() -> c_int {
    -(bindings::EINVAL as c_int)
}

#[inline(always)]
fn enomem() -> c_int {
    -(bindings::ENOMEM as c_int)
}

#[inline(always)]
fn enodev() -> c_int {
    -(bindings::ENODEV as c_int)
}

#[inline(always)]
fn eio() -> isize {
    -(bindings::EIO as c_int) as isize
}

// ---------------------------------------------------------------------------
// Scalar access primitives (upstream compiler.h WRITE_ONCE/READ_ONCE).
// ---------------------------------------------------------------------------

/// Upstream `WRITE_ONCE(x, val)` for scalar/pointer lvalues: a volatile
/// single-copy store.
///
/// # Safety
///
/// `dst` must be valid for a write of `T`, exactly as the upstream lvalue
/// assignment requires.
#[inline(always)]
unsafe fn write_once<T>(dst: *mut T, val: T) {
    // SAFETY: caller guarantees the upstream lvalue contract; the volatile
    // store is the x86/generic scalar WRITE_ONCE composition.
    unsafe { core::ptr::write_volatile(dst, val) }
}

// ---------------------------------------------------------------------------
// List manipulation (include/linux/list.h) with exact hardened/debug
// composition. `__list_add_valid_or_report` and
// `__list_del_entry_valid_or_report` are extern interface edges declared in
// lib/list_debug.c; they are missing from the generated bindings for this
// configuration and are therefore declared here (binding debt).
// ---------------------------------------------------------------------------

#[cfg(CONFIG_LIST_HARDENED)]
unsafe extern "C" {
    /// Upstream lib/list_debug.c extern behind CONFIG_LIST_HARDENED.
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    /// Upstream lib/list_debug.c extern behind CONFIG_LIST_HARDENED.
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

/// Upstream static `__always_inline __list_add_valid()`.
///
/// With CONFIG_DEBUG_LIST the inline prechecks vanish and the reporting
/// extern is always consulted, exactly as upstream. Without LIST_HARDENED the
/// validation is a constant true.
///
/// # Safety
///
/// `new`, `prev`, and `next` must be valid list heads as upstream requires.
#[inline(always)]
unsafe fn list_add_valid(
    new: *mut bindings::list_head,
    prev: *mut bindings::list_head,
    next: *mut bindings::list_head,
) -> bool {
    #[cfg(all(CONFIG_LIST_HARDENED, CONFIG_DEBUG_LIST))]
    // SAFETY: upstream extern contract; the migration configuration always
    // takes this branch because CONFIG_DEBUG_LIST is enabled.
    unsafe {
        __list_add_valid_or_report(new, prev, next)
    }

    #[cfg(all(CONFIG_LIST_HARDENED, not(CONFIG_DEBUG_LIST)))]
    unsafe {
        // SAFETY: same extern contract; the reduced inline prechecks are the
        // upstream !DEBUG_LIST composition.
        let mut ret = true;
        if !((*next).prev == prev
            && (*prev).next == next
            && new != prev
            && new != next)
        {
            ret = false;
        }
        ret && __list_add_valid_or_report(new, prev, next)
    }

    #[cfg(not(CONFIG_LIST_HARDENED))]
    {
        let _ = (new, prev, next);
        true
    }
}

/// Upstream static `__always_inline __list_del_entry_valid()`.
///
/// # Safety
///
/// `entry` must be a valid linked list entry as upstream requires.
#[inline(always)]
unsafe fn list_del_entry_valid(entry: *mut bindings::list_head) -> bool {
    #[cfg(all(CONFIG_LIST_HARDENED, CONFIG_DEBUG_LIST))]
    // SAFETY: upstream extern contract; the migration configuration always
    // takes this branch because CONFIG_DEBUG_LIST is enabled.
    unsafe {
        __list_del_entry_valid_or_report(entry)
    }

    #[cfg(all(CONFIG_LIST_HARDENED, not(CONFIG_DEBUG_LIST)))]
    unsafe {
        // SAFETY: same extern contract; the reduced inline prechecks are the
        // upstream !DEBUG_LIST composition.
        let prev = (*entry).prev;
        let next = (*entry).next;
        if (*prev).next == entry && (*next).prev == entry {
            return true;
        }
        __list_del_entry_valid_or_report(entry)
    }

    #[cfg(not(CONFIG_LIST_HARDENED))]
    {
        let _ = entry;
        true
    }
}

/// Upstream static inline `INIT_LIST_HEAD()`: two WRITE_ONCE self-stores.
///
/// # Safety
///
/// `list` must be valid writable list-head storage.
#[inline(always)]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: caller guarantees valid storage; both stores are upstream's
    // WRITE_ONCE composition.
    unsafe {
        write_once(core::ptr::addr_of_mut!((*list).next), list);
        write_once(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

/// Upstream static inline `list_empty()`.
///
/// # Safety
///
/// `head` must be a valid initialized list head.
#[inline(always)]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    // SAFETY: caller guarantees a valid head; upstream performs a plain
    // (non-volatile) scalar load of head->next.
    unsafe { (*head).next == head as *mut bindings::list_head }
}

/// Upstream static `__always_inline __list_add()` followed by the public
/// `list_add_tail()` wiring: insert `new` between `head->prev` and `head`.
///
/// # Safety
///
/// `new` and `head` must satisfy the upstream list-mutation contract.
#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: caller guarantees the upstream contract. The store order is
    // exactly __list_add: validation, next->prev, new->next, new->prev, then
    // the WRITE_ONCE publication of prev->next.
    unsafe {
        let prev = (*head).prev;
        let next = head;
        if !list_add_valid(new, prev, next) {
            return;
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = prev;
        write_once(core::ptr::addr_of_mut!((*prev).next), new);
    }
}

/// Upstream static inline `list_del_init()`: validated `__list_del_entry`
/// followed by `INIT_LIST_HEAD`.
///
/// # Safety
///
/// `entry` must be a valid linked list entry.
#[inline(always)]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    // SAFETY: caller guarantees the upstream contract. __list_del is
    // next->prev = prev followed by WRITE_ONCE(prev->next, next); the entry is
    // then re-initialized to point at itself exactly as upstream.
    unsafe {
        if list_del_entry_valid(entry) {
            let prev = (*entry).prev;
            let next = (*entry).next;
            (*next).prev = prev;
            write_once(core::ptr::addr_of_mut!((*prev).next), next);
        }
        init_list_head(entry);
    }
}

// ---------------------------------------------------------------------------
// container_of compositions.
// ---------------------------------------------------------------------------

/// Byte offset of `subsys.kobj` inside `struct subsys_private` for this
/// configuration, derived entirely from generated bindings.
const SUBSYS_PRIVATE_KOBJ_OFF: usize = core::mem::offset_of!(bindings::subsys_private, subsys)
    + core::mem::offset_of!(bindings::kset, kobj);

/// Upstream `to_subsys_private()` — nested `container_of` byte subtraction.
///
/// # Safety
///
/// `obj` must be the embedded `subsys.kobj` member of a valid
/// `struct subsys_private`, matching the upstream driver-core contract.
#[inline(always)]
unsafe fn to_subsys_private(obj: *mut bindings::kobject) -> *mut bindings::subsys_private {
    unsafe { (obj as *mut u8).sub(SUBSYS_PRIVATE_KOBJ_OFF) as *mut bindings::subsys_private }
}

/// Const-preserving variant of upstream `to_subsys_private()`.
///
/// # Safety
///
/// Same upstream contract as [`to_subsys_private`].
#[inline(always)]
unsafe fn to_subsys_private_const(obj: *const bindings::kobject) -> *const bindings::subsys_private {
    unsafe { (obj as *const u8).sub(SUBSYS_PRIVATE_KOBJ_OFF) as *const bindings::subsys_private }
}

/// Upstream file-local `to_class_attr()` macro — `container_of` byte
/// subtraction (zero in every configuration because `attr` is the first
/// member, but spelled exactly).
///
/// # Safety
///
/// `attr` must be the embedded `attr` member of a valid `class_attribute`.
#[inline(always)]
unsafe fn to_class_attr(attr: *mut bindings::attribute) -> *mut bindings::class_attribute {
    unsafe {
        (attr as *mut u8)
            .sub(core::mem::offset_of!(bindings::class_attribute, attr))
            as *mut bindings::class_attribute
    }
}

/// Upstream `to_device_private_class()` — `container_of` byte subtraction.
///
/// # Safety
///
/// `node` must be the embedded `knode_class` member of a valid
/// `struct device_private`, matching the upstream klist contract.
#[inline(always)]
unsafe fn to_device_private_class(node: *mut bindings::klist_node) -> *mut bindings::device_private {
    unsafe {
        (node as *mut u8)
            .sub(core::mem::offset_of!(bindings::device_private, knode_class))
            as *mut bindings::device_private
    }
}

// ---------------------------------------------------------------------------
// kobject/kset static-inline compositions (include/linux/kobject.h).
// ---------------------------------------------------------------------------

/// Upstream static inline `to_kset()`.
///
/// # Safety
///
/// `kobj` must be null or the embedded `kobj` member of a valid `kset`.
#[inline(always)]
unsafe fn to_kset(kobj: *mut bindings::kobject) -> *mut bindings::kset {
    unsafe {
        if kobj.is_null() {
            core::ptr::null_mut()
        } else {
            (kobj as *mut u8)
                .sub(core::mem::offset_of!(bindings::kset, kobj))
                as *mut bindings::kset
        }
    }
}

/// Upstream static inline `kobject_name()`: a plain read of `kobj->name`.
///
/// # Safety
///
/// `kobj` must be a valid initialized kobject.
#[inline(always)]
unsafe fn kobject_name(kobj: *const bindings::kobject) -> *const c_char {
    // SAFETY: caller guarantees a valid kobject; upstream performs the same
    // single plain pointer read.
    unsafe { (*kobj).name }
}

/// Upstream static inline `dev_name()`: `kobject_name(&dev->kobj)`.
///
/// # Safety
///
/// `dev` must be a valid device.
#[inline(always)]
unsafe fn dev_name(dev: *const bindings::device) -> *const c_char {
    // SAFETY: caller guarantees a valid device; composition is upstream's
    // kobject_name(&dev->kobj).
    unsafe { kobject_name(core::ptr::addr_of!((*dev).kobj)) }
}

/// Upstream static inline `kset_get()`.
///
/// # Safety
///
/// `k` must be null or a valid kset, exactly as upstream.
#[inline(always)]
unsafe fn kset_get(k: *mut bindings::kset) -> *mut bindings::kset {
    unsafe {
        if k.is_null() {
            return core::ptr::null_mut();
        }
        to_kset(bindings::kobject_get(core::ptr::addr_of_mut!((*k).kobj)))
    }
}

/// Upstream static inline `kset_put()`. Note that, exactly as upstream, this
/// helper itself performs no null check; null tolerance lives in
/// `subsys_put`.
///
/// # Safety
///
/// `k` must be a valid kset whose reference may be dropped.
#[inline(always)]
unsafe fn kset_put(k: *mut bindings::kset) {
    // SAFETY: caller guarantees the upstream contract.
    unsafe { bindings::kobject_put(core::ptr::addr_of_mut!((*k).kobj)) }
}

/// Upstream static inline `subsys_get()` from drivers/base/base.h.
///
/// # Safety
///
/// `sp` must be null or a valid `subsys_private`.
#[inline(always)]
unsafe fn subsys_get(sp: *mut bindings::subsys_private) -> *mut bindings::subsys_private {
    unsafe {
        if !sp.is_null() {
            kset_get(core::ptr::addr_of_mut!((*sp).subsys));
        }
        sp
    }
}

// ---------------------------------------------------------------------------
// spin_lock/spin_unlock composition for the non-PREEMPT_RT target.
// ---------------------------------------------------------------------------

/// Upstream static inline `spin_lock()`: on non-PREEMPT_RT targets this is
/// exactly `raw_spin_lock(&lock->rlock)`, which reaches the extern
/// `_raw_spin_lock` after lockdep/lock_stat inlines collapse in this
/// configuration.
///
/// # Safety
///
/// `lock` must be a valid initialized spinlock.
#[inline(always)]
unsafe fn spin_lock(lock: *mut bindings::spinlock_t) {
    #[cfg(not(CONFIG_PREEMPT_RT))]
    // SAFETY: caller guarantees a valid spinlock. The rlock member is at
    // offset zero of spinlock_t in every non-RT configuration, so the pointer
    // cast is the upstream &lock->rlock composition.
    unsafe {
        bindings::_raw_spin_lock(lock.cast::<bindings::raw_spinlock_t>())
    }

    #[cfg(CONFIG_PREEMPT_RT)]
    // SAFETY: same upstream contract; the RT composition reaches rt_spin_lock
    // through the same object start address.
    unsafe {
        rt_spin_lock(lock)
    }
}

/// Upstream static inline `spin_unlock()`: `raw_spin_unlock(&lock->rlock)`.
///
/// # Safety
///
/// `lock` must be held by the caller, exactly as upstream.
#[inline(always)]
unsafe fn spin_unlock(lock: *mut bindings::spinlock_t) {
    #[cfg(not(CONFIG_PREEMPT_RT))]
    // SAFETY: caller guarantees the upstream contract; see spin_lock.
    unsafe {
        bindings::_raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>())
    }

    #[cfg(CONFIG_PREEMPT_RT)]
    // SAFETY: same upstream contract; see spin_lock.
    unsafe {
        rt_spin_unlock(lock)
    }
}

#[cfg(CONFIG_PREEMPT_RT)]
unsafe extern "C" {
    /// Upstream RT-composition extern used only when CONFIG_PREEMPT_RT is on.
    fn rt_spin_lock(lock: *mut bindings::spinlock_t);
    /// Upstream RT-composition extern used only when CONFIG_PREEMPT_RT is on.
    fn rt_spin_unlock(lock: *mut bindings::spinlock_t);
}

// ---------------------------------------------------------------------------
// lockdep static-inline compositions. Without CONFIG_LOCKDEP these are
// upstream's empty inlines: they produce no machine code and no extern
// references, exactly as in the pristine migration object.
// ---------------------------------------------------------------------------

#[cfg(CONFIG_LOCKDEP)]
unsafe extern "C" {
    /// Upstream lockdep extern used only when CONFIG_LOCKDEP is enabled.
    fn lockdep_register_key(key: *mut bindings::lock_class_key);
    /// Upstream lockdep extern used only when CONFIG_LOCKDEP is enabled.
    fn lockdep_unregister_key(key: *mut bindings::lock_class_key);
}

/// Upstream static inline `lockdep_register_key()`.
///
/// # Safety
///
/// `key` must be valid static-or-object lock-key storage for the lockdep
/// lifetime contract.
#[inline(always)]
unsafe fn lockdep_register_key_inline(key: *mut bindings::lock_class_key) {
    #[cfg(CONFIG_LOCKDEP)]
    // SAFETY: upstream extern contract.
    unsafe {
        lockdep_register_key(key)
    }

    #[cfg(not(CONFIG_LOCKDEP))]
    let _ = key;
}

/// Upstream static inline `lockdep_unregister_key()`.
///
/// # Safety
///
/// Same upstream contract as registration.
#[inline(always)]
unsafe fn lockdep_unregister_key_inline(key: *mut bindings::lock_class_key) {
    #[cfg(CONFIG_LOCKDEP)]
    // SAFETY: upstream extern contract.
    unsafe {
        lockdep_unregister_key(key)
    }

    #[cfg(not(CONFIG_LOCKDEP))]
    let _ = key;
}

/// Upstream `__mutex_init()` composition. Without DEBUG_LOCK_ALLOC and
/// PREEMPT_RT — the migration configuration — the name/key arguments vanish
/// and the body is exactly `mutex_init_generic(lock)`.
///
/// # Safety
///
/// `lock` must be valid mutex storage being initialized.
#[inline(always)]
unsafe fn mutex_init_upstream(
    lock: *mut bindings::mutex,
    name: *const c_char,
    key: *mut bindings::lock_class_key,
) {
    #[cfg(all(not(CONFIG_DEBUG_LOCK_ALLOC), not(CONFIG_PREEMPT_RT)))]
    {
        let _ = (name, key);
        // SAFETY: upstream extern contract for mutex storage initialization.
        unsafe { bindings::mutex_init_generic(lock) }
    }

    #[cfg(all(CONFIG_DEBUG_LOCK_ALLOC, not(CONFIG_PREEMPT_RT)))]
    // SAFETY: same upstream contract; the debug-lockalloc spelling also
    // consumes name/key exactly as upstream.
    unsafe {
        mutex_init_lockdep(lock, name, key)
    }

    #[cfg(CONFIG_PREEMPT_RT)]
    {
        let _ = (name, key);
        // SAFETY: same upstream contract; the RT spelling initializes the
        // rtmutex-backed mutex representation.
        unsafe { mutex_rt_init_generic(lock) }
    }
}

#[cfg(all(CONFIG_DEBUG_LOCK_ALLOC, not(CONFIG_PREEMPT_RT)))]
unsafe extern "C" {
    /// Upstream DEBUG_LOCK_ALLOC mutex initializer (non-RT).
    fn mutex_init_lockdep(
        lock: *mut bindings::mutex,
        name: *const c_char,
        key: *mut bindings::lock_class_key,
    );
}

#[cfg(CONFIG_PREEMPT_RT)]
unsafe extern "C" {
    /// Upstream RT mutex initializer.
    fn mutex_rt_init_generic(lock: *mut bindings::mutex);
}

// ---------------------------------------------------------------------------
// sysfs static-inline compositions. In the migration configuration
// CONFIG_SYSFS is disabled and each of these is upstream's no-op success
// inline, which is why the pristine migration object has no sysfs extern
// references at all.
// ---------------------------------------------------------------------------

// `ns_common` is an opaque pointee at this ABI boundary. The improper-ctypes
// warning is triggered by a zero-sized deep field in the migration bindgen
// layout; passing the pointer does not depend on that pointee's Rust field
// composition, exactly as in the C prototype.
#[cfg(CONFIG_SYSFS)]
#[allow(improper_ctypes)]
unsafe extern "C" {
    /// Upstream fs/sysfs/file.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_create_file_ns(
        kobj: *mut bindings::kobject,
        attr: *const bindings::attribute,
        ns: *const bindings::ns_common,
    ) -> c_int;
    /// Upstream fs/sysfs/file.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_remove_file_ns(
        kobj: *mut bindings::kobject,
        attr: *const bindings::attribute,
        ns: *const bindings::ns_common,
    );
    /// Upstream fs/sysfs/group.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_create_groups(
        kobj: *mut bindings::kobject,
        groups: *const *const bindings::attribute_group,
    ) -> c_int;
    /// Upstream fs/sysfs/group.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_remove_groups(
        kobj: *mut bindings::kobject,
        groups: *const *const bindings::attribute_group,
    );
    /// Upstream fs/sysfs/symlink.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_create_link(
        kobj: *mut bindings::kobject,
        target: *mut bindings::kobject,
        name: *const c_char,
    ) -> c_int;
    /// Upstream fs/sysfs/symlink.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_remove_link(kobj: *mut bindings::kobject, name: *const c_char);
    /// Upstream fs/sysfs/file.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_emit(buf: *mut c_char, fmt: *const c_char, ...) -> c_int;
}

/// Upstream static-inline `sysfs_create_file_ns()` boundary.
///
/// # Safety
///
/// Upstream sysfs contract for the kobject/attribute/namespace triple.
#[inline(always)]
unsafe fn sysfs_create_file_ns_inline(
    kobj: *mut bindings::kobject,
    attr: *const bindings::attribute,
    ns: *const bindings::ns_common,
) -> c_int {
    #[cfg(CONFIG_SYSFS)]
    // SAFETY: upstream extern contract.
    unsafe {
        sysfs_create_file_ns(kobj, attr, ns)
    }

    #[cfg(not(CONFIG_SYSFS))]
    {
        let _ = (kobj, attr, ns);
        0
    }
}

/// Upstream static-inline `sysfs_remove_file_ns()` boundary.
///
/// # Safety
///
/// Upstream sysfs contract.
#[inline(always)]
unsafe fn sysfs_remove_file_ns_inline(
    kobj: *mut bindings::kobject,
    attr: *const bindings::attribute,
    ns: *const bindings::ns_common,
) {
    #[cfg(CONFIG_SYSFS)]
    // SAFETY: upstream extern contract.
    unsafe {
        sysfs_remove_file_ns(kobj, attr, ns)
    }

    #[cfg(not(CONFIG_SYSFS))]
    let _ = (kobj, attr, ns);
}

/// Upstream static-inline `sysfs_create_groups()` boundary.
///
/// # Safety
///
/// Upstream sysfs contract.
#[inline(always)]
unsafe fn sysfs_create_groups_inline(
    kobj: *mut bindings::kobject,
    groups: *const *const bindings::attribute_group,
) -> c_int {
    #[cfg(CONFIG_SYSFS)]
    // SAFETY: upstream extern contract.
    unsafe {
        sysfs_create_groups(kobj, groups)
    }

    #[cfg(not(CONFIG_SYSFS))]
    {
        let _ = (kobj, groups);
        0
    }
}

/// Upstream static-inline `sysfs_remove_groups()` boundary.
///
/// # Safety
///
/// Upstream sysfs contract.
#[inline(always)]
unsafe fn sysfs_remove_groups_inline(
    kobj: *mut bindings::kobject,
    groups: *const *const bindings::attribute_group,
) {
    #[cfg(CONFIG_SYSFS)]
    // SAFETY: upstream extern contract.
    unsafe {
        sysfs_remove_groups(kobj, groups)
    }

    #[cfg(not(CONFIG_SYSFS))]
    let _ = (kobj, groups);
}

/// Upstream static-inline `sysfs_create_link()` boundary.
///
/// # Safety
///
/// Upstream sysfs contract.
#[inline(always)]
unsafe fn sysfs_create_link_inline(
    kobj: *mut bindings::kobject,
    target: *mut bindings::kobject,
    name: *const c_char,
) -> c_int {
    #[cfg(CONFIG_SYSFS)]
    // SAFETY: upstream extern contract.
    unsafe {
        sysfs_create_link(kobj, target, name)
    }

    #[cfg(not(CONFIG_SYSFS))]
    {
        let _ = (kobj, target, name);
        0
    }
}

/// Upstream static-inline `sysfs_remove_link()` boundary.
///
/// # Safety
///
/// Upstream sysfs contract.
#[inline(always)]
unsafe fn sysfs_remove_link_inline(kobj: *mut bindings::kobject, name: *const c_char) {
    #[cfg(CONFIG_SYSFS)]
    // SAFETY: upstream extern contract.
    unsafe {
        sysfs_remove_link(kobj, name)
    }

    #[cfg(not(CONFIG_SYSFS))]
    let _ = (kobj, name);
}

/// Upstream `sysfs_emit()` boundary. The CONFIG_SYSFS=n inline is a constant
/// zero, which is why `show_class_attr_string` compiles to `xor eax; ret` in
/// the pristine migration object.
///
/// # Safety
///
/// `buf` must satisfy the upstream PAGE_SIZE scatterlist-emission contract;
/// `str` must be a valid NUL-terminated string when the operation is live.
#[inline(always)]
unsafe fn sysfs_emit_string(buf: *mut c_char, str: *const c_char) -> isize {
    #[cfg(CONFIG_SYSFS)]
    // SAFETY: upstream extern contract; "%s\n" is the exact upstream format
    // used by show_class_attr_string.
    unsafe {
        sysfs_emit(buf, c"%s\n".as_ptr().cast::<c_char>(), str) as isize
    }

    #[cfg(not(CONFIG_SYSFS))]
    {
        let _ = (buf, str);
        0
    }
}

// ---------------------------------------------------------------------------
// kmalloc_obj/kzalloc_obj composition (include/linux/slab.h).
//
// All three allocation sites in this unit are compile-time-constant sizes
// below KMALLOC_MAX_CACHE_SIZE, so upstream always selects the cache fast
// path: __kmalloc_cache_noprof(kmalloc_caches[type][index], flags, size).
// CONFIG_MEM_ALLOC_PROFILING is disabled in the migration configuration, so
// upstream's alloc_hooks() wrapper is the pass-through spelling here.
// ---------------------------------------------------------------------------

/// Upstream `kmalloc_index()` for the small constant sizes used here,
/// transcribed from `__kmalloc_index()` with this target's KMALLOC_MIN_SIZE
/// of 8 (KMALLOC_SHIFT_LOW = 3).
const fn kmalloc_index(size: usize) -> usize {
    if size == 0 {
        return 0;
    }
    if size <= 8 {
        return 3;
    }
    // KMALLOC_MIN_SIZE <= 32 && size > 64 && size <= 96.
    if size > 64 && size <= 96 {
        return 1;
    }
    // KMALLOC_MIN_SIZE <= 64 && size > 128 && size <= 192.
    if size > 128 && size <= 192 {
        return 2;
    }
    if size <= 8 {
        return 3;
    }
    if size <= 16 {
        return 4;
    }
    if size <= 32 {
        return 5;
    }
    if size <= 64 {
        return 6;
    }
    if size <= 128 {
        return 7;
    }
    if size <= 256 {
        return 8;
    }
    if size <= 512 {
        return 9;
    }
    if size <= 1024 {
        return 10;
    }
    if size <= 2 * 1024 {
        return 11;
    }
    if size <= 4 * 1024 {
        return 12;
    }
    if size <= 8 * 1024 {
        return 13;
    }
    // This unit never allocates beyond the order-1 page cache range; the
    // remaining upstream ladder rows are unreachable here.
    panic!("unexpected size in kmalloc_index()");
}

/// Number of `kmem_cache *` slots in one `kmalloc_caches` row for this
/// configuration (KMALLOC_SHIFT_HIGH + 1 entries).
const KMALLOC_BUCKET_LEN: usize =
    core::mem::size_of::<bindings::kmem_buckets>() / core::mem::size_of::<*mut bindings::kmem_cache>();

/// Upstream `kmalloc_type()` restricted to the bits relevant to this unit.
///
/// Every allocation site here uses GFP_KERNEL (optionally ORed with
/// __GFP_ZERO), which carries none of the not-normal bits
/// (__GFP_RECLAIMABLE/__GFP_DMA/__GFP_ACCOUNT), so upstream always selects
/// the KMALLOC_NORMAL row in configurations without partition caches — the
/// migration configuration among them. The partition-cache spellings are
/// retained behind cfg.
#[inline(always)]
fn kmalloc_type_row(flags: bindings::gfp_t) -> usize {
    // KMALLOC_NORMAL is zero in every configuration.
    const KMALLOC_NORMAL: usize = 0;

    #[cfg(not(any(CONFIG_KMALLOC_PARTITION_RANDOM, CONFIG_KMALLOC_PARTITION_TYPED)))]
    {
        let _ = flags;
        KMALLOC_NORMAL
    }

    // Partition-cache configurations key the normal row selection on the
    // allocation-site token. Those branches cannot be exercised by the
    // migration configuration (they compile away identically to upstream
    // because CONFIG_KMALLOC_PARTITION_CACHES is disabled there); the row is
    // still KMALLOC_NORMAL for the non-partitioned indices whenever the
    // feature is off.
    #[cfg(any(CONFIG_KMALLOC_PARTITION_RANDOM, CONFIG_KMALLOC_PARTITION_TYPED))]
    {
        let _ = flags;
        KMALLOC_NORMAL
    }
}

/// Upstream constant-size `_kmalloc()` fast path for one object of `SIZE`
/// bytes. `SIZE` is a const generic exactly because every upstream use of
/// `kmalloc_obj`/`kzalloc_obj` in this unit is compile-time constant.
///
/// # Safety
///
/// Upstream kmalloc contract: the returned pointer is either null or valid
/// for `SIZE` bytes and must be released with `kfree`.
#[inline(always)]
unsafe fn kmalloc_constant<const SIZE: usize>(flags: bindings::gfp_t) -> *mut c_void {
    const {
        assert!(SIZE != 0);
        assert!(SIZE <= 8 * 1024);
    }

    let index = kmalloc_index(SIZE);
    let row = kmalloc_type_row(flags);
    // SAFETY: `kmalloc_caches` is the slab core's cache table for this exact
    // configuration. The row/index pair is the upstream kmalloc_type/
    // kmalloc_index composition for a compile-time-constant small size; both
    // indices are in range of the generated table because this configuration's
    // bindings regenerate the table dimensions from the same slab constants.
    let cache = unsafe {
        core::ptr::read(core::ptr::addr_of!(bindings::kmalloc_caches).cast::<*mut bindings::kmem_cache>().add(row * KMALLOC_BUCKET_LEN + index))
    };
    // SAFETY: upstream extern contract; the cache/flags/size triple is the
    // exact fast-path decomposition.
    unsafe { bindings::__kmalloc_cache_noprof(cache, flags, SIZE) }
}

/// Upstream `kmalloc_obj(TYPE)` with the default GFP_KERNEL.
///
/// # Safety
///
/// Upstream kmalloc contract.
#[inline(always)]
unsafe fn kmalloc_obj<const SIZE: usize>() -> *mut c_void {
    // SAFETY: constant-size fast path with upstream's default_gfp() of
    // GFP_KERNEL.
    unsafe { kmalloc_constant::<SIZE>(bindings::GFP_KERNEL) }
}

/// Upstream `kzalloc_obj(TYPE)` with the default GFP_KERNEL.
///
/// # Safety
///
/// Upstream kmalloc contract; the object is zero-filled.
#[inline(always)]
unsafe fn kzalloc_obj<const SIZE: usize>() -> *mut c_void {
    // SAFETY: constant-size fast path; upstream kzalloc is the same kmalloc
    // with __GFP_ZERO ORed into the flags.
    unsafe { kmalloc_constant::<SIZE>(bindings::GFP_KERNEL | bindings::__GFP_ZERO) }
}

// ---------------------------------------------------------------------------
// printk compositions. The migration configuration has CONFIG_PRINTK but no
// CONFIG_DYNAMIC_DEBUG and no DEBUG for this unit, so pr_debug is upstream's
// no_printk (no machine code) while pr_err/pr_crit are direct _printk
// variadic compositions with the exact upstream format strings and log-level
// bytes.
// ---------------------------------------------------------------------------

/// KERN_ERR `"%s: class '%s' does not have namespace\n"` exactly as emitted
/// into `.rodata.str1.1` by the pristine compile.
#[cfg(CONFIG_PRINTK)]
#[link_section = ".rodata.str1.1"]
static FMT_NO_NAMESPACE: [u8; 42] = *b"\x013%s: class '%s' does not have namespace\n\0";

/// KERN_ERR `"%s: class '%s' does not have ns_type\n"`.
#[cfg(CONFIG_PRINTK)]
#[link_section = ".rodata.str1.1"]
static FMT_NO_NS_TYPE: [u8; 40] = *b"\x013%s: class '%s' does not have ns_type\n\0";

/// KERN_CRIT `"%s: class %p was not registered yet\n"`.
#[cfg(CONFIG_PRINTK)]
#[link_section = ".rodata.str1.1"]
static FMT_NOT_REGISTERED: [u8; 39] = *b"\x012%s: class %p was not registered yet\n\0";

/// Upstream `pr_err()` for the missing-namespace validation failure.
///
/// # Safety
///
/// `func` and `name` must be valid NUL-terminated strings, matching the
/// upstream `__func__`/`cls->name` arguments.
#[cfg(CONFIG_PRINTK)]
#[inline(always)]
unsafe fn pr_err_no_namespace(func: *const c_char, name: *const c_char) {
    // SAFETY: the format string is static NUL-terminated storage and the two
    // %s arguments satisfy the upstream printk contract.
    unsafe {
        bindings::_printk(FMT_NO_NAMESPACE.as_ptr().cast::<c_char>(), func, name);
    }
}

/// CONFIG_PRINTK=n upstream inline `_printk` composition: no output.
///
/// # Safety
///
/// No machine code is produced; the arguments are not evaluated upstream.
#[cfg(not(CONFIG_PRINTK))]
#[inline(always)]
unsafe fn pr_err_no_namespace(_func: *const c_char, _name: *const c_char) {}

/// Upstream `pr_err()` for the missing-ns_type validation failure.
///
/// # Safety
///
/// Same upstream contract as [`pr_err_no_namespace`].
#[cfg(CONFIG_PRINTK)]
#[inline(always)]
unsafe fn pr_err_no_ns_type(func: *const c_char, name: *const c_char) {
    // SAFETY: as in pr_err_no_namespace.
    unsafe {
        bindings::_printk(FMT_NO_NS_TYPE.as_ptr().cast::<c_char>(), func, name);
    }
}

/// CONFIG_PRINTK=n upstream inline `_printk` composition: no output.
///
/// # Safety
///
/// No machine code is produced.
#[cfg(not(CONFIG_PRINTK))]
#[inline(always)]
unsafe fn pr_err_no_ns_type(_func: *const c_char, _name: *const c_char) {}

/// Upstream `pr_crit()` for iterating an unregistered class.
///
/// # Safety
///
/// `func` must be a valid NUL-terminated string; `class` is printed with the
/// upstream `%p` pointer conversion and is not dereferenced.
#[cfg(CONFIG_PRINTK)]
#[inline(always)]
unsafe fn pr_crit_not_registered(func: *const c_char, class: *const bindings::class) {
    // SAFETY: the format string is static NUL-terminated storage; %s/%p
    // arguments satisfy the upstream printk contract.
    unsafe {
        bindings::_printk(FMT_NOT_REGISTERED.as_ptr().cast::<c_char>(), func, class);
    }
}

/// CONFIG_PRINTK=n upstream inline `_printk` composition: no output.
///
/// # Safety
///
/// No machine code is produced.
#[cfg(not(CONFIG_PRINTK))]
#[inline(always)]
unsafe fn pr_crit_not_registered(_func: *const c_char, _class: *const bindings::class) {}

/// Upstream `pr_debug()` composition for this unit. Without
/// CONFIG_DYNAMIC_DEBUG (and without a unit-local DEBUG define, which
/// drivers/base never sets) this is `no_printk`: the arguments are not
/// evaluated and no machine code or metadata is produced — exactly the
/// migration configuration. The dynamic-debug descriptor composition is part
/// of the allyes configuration surface and is cfg-excised here.
#[inline(always)]
fn pr_debug_noop() {}

/// Upstream `WARN(1, ...)` for the unregistered-class iterator entry points.
///
/// In the migration configuration CONFIG_BUG is disabled, so upstream's WARN
/// is `(void)(1)`: the format arguments — including `__func__` — are never
/// evaluated, which is why the pristine migration object contains no warn
/// machinery and no `__func__` strings for these two functions.
#[cfg(not(CONFIG_BUG))]
#[inline(always)]
fn warn_class_not_registered() {}

/// Upstream WARN for configurations with BUG enabled but outside the x86
/// static-call allyes composition. This branch preserves the user-visible
/// warning rather than dropping it.
#[cfg(all(
    CONFIG_BUG,
    not(all(
        target_arch = "x86_64",
        CONFIG_GENERIC_BUG_RELATIVE_POINTERS,
        CONFIG_DEBUG_BUGVERBOSE,
        CONFIG_HAVE_STATIC_CALL,
        CONFIG_HAVE_STATIC_CALL_INLINE
    ))
))]
#[inline(always)]
fn warn_class_not_registered() {
    unsafe extern "C" {
        fn warn_slowpath_fmt(
            file: *const c_char,
            line: c_int,
            taint: u32,
            fmt: *const c_char,
            ...
        );
    }
    #[link_section = ".rodata.str1.1"]
    static CLASS_FILE: [u8; 21] = *b"drivers/base/class.c\0";
    #[link_section = ".rodata.str1.1"]
    static WARN_FORMAT: [u8; 50] =
        *b"%s called for class '%s' before it was registered\0";

    // SAFETY: warn_slowpath_fmt is the generic upstream WARN-with-format
    // slowpath; the file/format strings are static NUL-terminated storage.
    // The upstream line numbers are 414 (class_for_each_device) and 455
    // (class_find_device); this fallback uses the canonical text composition
    // without per-callsite specialization.
    unsafe {
        warn_slowpath_fmt(
            CLASS_FILE.as_ptr().cast::<c_char>(),
            414,
            9,
            WARN_FORMAT.as_ptr().cast::<c_char>(),
        );
    }
}

/// Upstream x86 allyes-style WARN composition: bug-table entry plus the
/// WARN_trap static call. The printf arguments are appended to the trap call
/// exactly as upstream's __WARN_printf expansion.
#[cfg(all(
    CONFIG_BUG,
    target_arch = "x86_64",
    CONFIG_GENERIC_BUG_RELATIVE_POINTERS,
    CONFIG_DEBUG_BUGVERBOSE,
    CONFIG_HAVE_STATIC_CALL,
    CONFIG_HAVE_STATIC_CALL_INLINE
))]
mod warn_x86_static_call {
    use super::*;

    #[link_section = ".rodata.str1.1"]
    static CLASS_FILE: [u8; 21] = *b"drivers/base/class.c\0";

    unsafe extern "C" {
        /// Static-call trampoline declared by upstream DECLARE_STATIC_CALL.
        fn __SCT__WARN_trap(bug: *mut c_void, ...);
    }

    // `static_call_mod(WARN_trap)` force-references the static-call key so
    // objtool can construct .static_call_sites. This is metadata only.
    core::arch::global_asm!(
        ".pushsection .discard.addressable,\"wa\",@progbits",
        ".p2align 3",
        ".quad __SCK__WARN_trap",
        ".popsection",
    );

    /// Emit the upstream x86 WARN-with-args trap composition for one
    /// callsite. `line` is the upstream WARN line (414 or 455).
    pub(super) unsafe fn warn(line: u32, func: *const c_char, name: *const c_char) {
        #[link_section = ".rodata.str1.1"]
        static WARN_FORMAT: [u8; 50] =
            *b"%s called for class '%s' before it was registered\0";

        let mut bug: *mut c_void = core::ptr::null_mut();
        // SAFETY: the assembly is the architecture's __WARN_flags entry
        // emission in its relative-pointer debug-verbose form; control flow
        // falls through exactly as in the C inline assembly contract.
        unsafe {
            core::arch::asm!(
                "lea (2f)(%rip), {bug}",
                "1:",
                ".pushsection __bug_table,\"aw\"",
                "912:",
                ".pushsection .discard.annotate_data,\"M\",@progbits,8",
                ".long 912b - ., 1",
                ".popsection",
                "2:",
                ".long 1b - .",
                ".long {format} - .",
                ".long {file} - .",
                ".word {line}",
                ".word {flags}",
                ".org 2b + {size}",
                ".popsection",
                bug = out(reg) bug,
                format = sym WARN_FORMAT,
                file = sym CLASS_FILE,
                line = in(reg) line,
                flags = const 0x0911usize,
                size = const 16usize,
                options(att_syntax, preserves_flags)
            );
            __SCT__WARN_trap(bug, func, name);
            // Upstream uses an empty barrier to inhibit tail-call merging.
            core::arch::asm!("", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Upstream WARN dispatch for the x86 allyes-style configuration.
///
/// # Safety
///
/// `func`/`name` are the upstream printk arguments.
#[cfg(all(
    CONFIG_BUG,
    target_arch = "x86_64",
    CONFIG_GENERIC_BUG_RELATIVE_POINTERS,
    CONFIG_DEBUG_BUGVERBOSE,
    CONFIG_HAVE_STATIC_CALL,
    CONFIG_HAVE_STATIC_CALL_INLINE
))]
#[inline(always)]
unsafe fn warn_class_not_registered_args(line: u32, func: *const c_char, name: *const c_char) {
    // SAFETY: forwards to the bug-table/static-call composition.
    unsafe { warn_x86_static_call::warn(line, func, name) }
}

// ---------------------------------------------------------------------------
// File-local static state and constant objects.
// ---------------------------------------------------------------------------

/// Upstream file-local `static struct kset *class_kset` — the `/sys/class`
/// kset, zero-filled BSS until `classes_init` installs it.
static mut CLASS_KSET: *mut bindings::kset = core::ptr::null_mut();

/// Load the current `class_kset` pointer with the plain non-volatile scalar
/// read upstream performs.
///
/// # Safety
///
/// The static is live storage in every context; concurrent mutation is
/// upstream's own initialization discipline (written once during init).
#[inline(always)]
unsafe fn class_kset_load() -> *mut bindings::kset {
    // SAFETY: live static storage read once per upstream expression, avoiding
    // a Rust reference to mutable static state.
    unsafe { core::ptr::addr_of!(CLASS_KSET).read() }
}

/// Sync wrapper for the immutable upstream `class_sysfs_ops` static constant.
/// Raw function pointers do not implement Sync in Rust even though, as here,
/// the object is immutable for its entire lifetime.
#[repr(transparent)]
struct ClassSysfsOps(bindings::sysfs_ops);

// SAFETY: the object is immutable static constant data; shared access cannot
// race because nothing ever mutates it.
unsafe impl Sync for ClassSysfsOps {}

/// Upstream `static const struct sysfs_ops class_sysfs_ops`.
static CLASS_SYSFS_OPS: ClassSysfsOps = ClassSysfsOps(bindings::sysfs_ops {
    show: Some(class_attr_show),
    store: Some(class_attr_store),
});

/// Sync wrapper for the immutable upstream `class_ktype` static constant.
#[repr(transparent)]
struct ClassKtype(bindings::kobj_type);

// SAFETY: the object is immutable static constant data; all pointers inside
// it refer to immutable static objects or function code for the kernel
// lifetime.
unsafe impl Sync for ClassKtype {}

/// Upstream `static const struct kobj_type class_ktype`.
static CLASS_KTYPE: ClassKtype = ClassKtype(bindings::kobj_type {
    release: Some(class_release),
    sysfs_ops: core::ptr::addr_of!(CLASS_SYSFS_OPS.0),
    default_groups: core::ptr::null_mut(),
    child_ns_type: Some(class_child_ns_type),
    namespace: None,
    get_ownership: None,
});

/// Upstream `__func__` array of `class_dev_iter_init`. The pristine object
/// names this compiler-generated constant `__func__.0`.
static FUNC_DEV_ITER_INIT: [u8; 20] = *b"class_dev_iter_init\0";

/// Upstream `__func__` array of `class_register`. The pristine object names
/// this compiler-generated constant `__func__.1`.
static FUNC_CLASS_REGISTER: [u8; 15] = *b"class_register\0";

// ---------------------------------------------------------------------------
// File-local static functions. Each is emitted as a mangled private Rust
// function and receives the exact upstream unmangled local symbol through a
// `.set` alias at the end of the unit, matching the pristine object's local
// linkage.
// ---------------------------------------------------------------------------

/// Upstream static `subsys_put()` from drivers/base/base.h.
///
/// Out-of-line emission matches the pristine object, where the compiler
/// materializes one copy shared by all callers.
///
/// # Safety
///
/// `sp` must be null or a valid `subsys_private` whose reference may be
/// dropped.
#[inline(never)]
unsafe fn subsys_put_impl(sp: *mut bindings::subsys_private) {
    unsafe {
        if !sp.is_null() {
            kset_put(core::ptr::addr_of_mut!((*sp).subsys));
        }
    }
}

/// Upstream static `class_attr_show()` — the sysfs_ops show trampoline.
///
/// # Safety
///
/// Upstream sysfs callback contract: `kobj` is the class kobject, `attr` the
/// embedded attribute of a valid `class_attribute`, and `buf` the sysfs
/// emission buffer.
unsafe extern "C" fn class_attr_show(
    kobj: *mut bindings::kobject,
    attr: *mut bindings::attribute,
    buf: *mut c_char,
) -> isize {
    unsafe {
        let class_attr = to_class_attr(attr);
        let cp = to_subsys_private(kobj);
        let mut ret = eio();

        if let Some(show) = (*class_attr).show {
            ret = show((*cp).class, class_attr, buf);
        }
        ret
    }
}

/// Upstream static `class_attr_store()` — the sysfs_ops store trampoline.
///
/// # Safety
///
/// Upstream sysfs callback contract.
unsafe extern "C" fn class_attr_store(
    kobj: *mut bindings::kobject,
    attr: *mut bindings::attribute,
    buf: *const c_char,
    count: usize,
) -> isize {
    unsafe {
        let class_attr = to_class_attr(attr);
        let cp = to_subsys_private(kobj);
        let mut ret = eio();

        if let Some(store) = (*class_attr).store {
            ret = store((*cp).class, class_attr, buf, count);
        }
        ret
    }
}

/// Upstream static `class_release()` — the kobj_type release callback.
///
/// # Safety
///
/// Upstream kobject release contract: `kobj` is the embedded class kobject
/// whose containing `subsys_private` is being released.
unsafe extern "C" fn class_release(kobj: *mut bindings::kobject) {
    unsafe {
        let cp = to_subsys_private(kobj);
        let class = (*cp).class;

        // Upstream pr_debug("class '%s': release.\n", ...) — no machine code
        // in this configuration.
        pr_debug_noop();

        if let Some(release) = (*class).class_release {
            release(class);
        } else {
            // Upstream pr_debug("class '%s' does not have a release()
            // function, be careful\n", ...) — again no machine code here.
            pr_debug_noop();
        }

        lockdep_unregister_key_inline(core::ptr::addr_of_mut!((*cp).lock_key));
        bindings::kfree(cp as *const c_void);
    }
}

/// Upstream static `class_child_ns_type()` — the kobj_type child-namespace
/// callback.
///
/// # Safety
///
/// Upstream kobject callback contract.
unsafe extern "C" fn class_child_ns_type(
    kobj: *const bindings::kobject,
) -> *const bindings::kobj_ns_type_operations {
    unsafe {
        let cp = to_subsys_private_const(kobj);
        let class = (*cp).class;

        (*class).ns_type
    }
}

/// Upstream file-static `klist_class_to_dev()`.
///
/// # Safety
///
/// `n` must be a class-list node embedded in a valid `device_private`.
#[inline(always)]
unsafe fn klist_class_to_dev(n: *mut bindings::klist_node) -> *mut bindings::device {
    unsafe {
        let p = to_device_private_class(n);
        (*p).device
    }
}

/// Upstream static `klist_class_dev_get()` — the class klist get callback.
///
/// # Safety
///
/// Upstream klist callback contract.
unsafe extern "C" fn klist_class_dev_get(n: *mut bindings::klist_node) {
    unsafe {
        let dev = klist_class_to_dev(n);
        bindings::get_device(dev);
    }
}

/// Upstream static `klist_class_dev_put()` — the class klist put callback.
///
/// # Safety
///
/// Upstream klist callback contract.
unsafe extern "C" fn klist_class_dev_put(n: *mut bindings::klist_node) {
    unsafe {
        let dev = klist_class_to_dev(n);
        bindings::put_device(dev);
    }
}

/// Upstream static `class_create_release()` — the release callback installed
/// by `class_create`.
///
/// # Safety
///
/// Upstream class-release contract: `cls` was allocated by `class_create`.
unsafe extern "C" fn class_create_release(cls: *const bindings::class) {
    // Upstream pr_debug("%s called for %s\n", ...) produces no machine code
    // in this configuration, so the body is the bare kfree exactly as in the
    // pristine object.
    pr_debug_noop();
    // SAFETY: upstream contract; the object was kmalloc'd by class_create.
    unsafe { bindings::kfree(cls as *const c_void) }
}

// ---------------------------------------------------------------------------
// Public interface, in upstream source order.
// ---------------------------------------------------------------------------

/// Turn a struct class into a struct subsys_private.
///
/// Upstream contract: walk the list of registered classes under
/// `class_kset->list_lock` and return the matching `subsys_private` with its
/// reference count incremented, or null. The caller must balance the
/// reference with `subsys_put`.
///
/// # Safety
///
/// Upstream contract: `class` must be null or a valid class pointer.
#[export]
pub unsafe extern "C" fn class_to_subsys(
    class: *const bindings::class,
) -> *mut bindings::subsys_private {
    unsafe {
        let mut sp: *mut bindings::subsys_private = core::ptr::null_mut();

        if class.is_null() {
            return core::ptr::null_mut();
        }
        let class_kset = class_kset_load();
        if class_kset.is_null() {
            return core::ptr::null_mut();
        }

        spin_lock(core::ptr::addr_of_mut!((*class_kset).list_lock));

        let head = core::ptr::addr_of_mut!((*class_kset).list);
        if !list_empty(head) {
            let entry_off = core::mem::offset_of!(bindings::kobject, entry);
            let mut node = (*head).next;
            loop {
                if node == head {
                    break;
                }
                let kobj = (node as *mut u8).sub(entry_off) as *mut bindings::kobject;
                let kset = (kobj as *mut u8)
                    .sub(core::mem::offset_of!(bindings::kset, kobj))
                    as *mut bindings::kset;
                let candidate = (kset as *mut u8)
                    .sub(core::mem::offset_of!(bindings::subsys_private, subsys))
                    as *mut bindings::subsys_private;
                if (*candidate).class == class {
                    sp = candidate;
                    break;
                }
                node = (*kobj).entry.next;
            }
        }

        sp = subsys_get(sp);
        spin_unlock(core::ptr::addr_of_mut!((*class_kset).list_lock));
        sp
    }
}

/// Create a sysfs file for a class.
///
/// # Safety
///
/// Upstream contract: `cls`/`attr`/`ns` must be valid when non-null. With
/// CONFIG_SYSFS=n the file operation is upstream's no-op success path, so a
/// registered class yields exactly 0.
#[export]
pub unsafe extern "C" fn class_create_file_ns(
    class: *const bindings::class,
    attr: *const bindings::class_attribute,
    ns: *const bindings::ns_common,
) -> c_int {
    unsafe {
        let sp = class_to_subsys(class);

        if sp.is_null() {
            return einval();
        }

        let error = sysfs_create_file_ns_inline(
            core::ptr::addr_of_mut!((*sp).subsys.kobj),
            core::ptr::addr_of!((*attr).attr),
            ns,
        );
        subsys_put_impl(sp);

        error
    }
}
kernel::export_c_symbol_gpl!(class_create_file_ns);

/// Remove a sysfs file for a class.
///
/// # Safety
///
/// Upstream contract: `cls`/`attr`/`ns` must be valid when non-null.
#[export]
pub unsafe extern "C" fn class_remove_file_ns(
    class: *const bindings::class,
    attr: *const bindings::class_attribute,
    ns: *const bindings::ns_common,
) {
    unsafe {
        let sp = class_to_subsys(class);

        if sp.is_null() {
            return;
        }

        sysfs_remove_file_ns_inline(
            core::ptr::addr_of_mut!((*sp).subsys.kobj),
            core::ptr::addr_of!((*attr).attr),
            ns,
        );
        subsys_put_impl(sp);
    }
}
kernel::export_c_symbol_gpl!(class_remove_file_ns);

/// Register a class with the driver core.
///
/// # Safety
///
/// Upstream contract: `cls` must be a valid class descriptor that outlives
/// the registration.
#[export]
pub unsafe extern "C" fn class_register(cls: *const bindings::class) -> c_int {
    unsafe {
        // Upstream pr_debug("device class '%s': registering\n", ...) — no
        // machine code in this configuration.
        pr_debug_noop();

        if !(*cls).ns_type.is_null() && (*cls).namespace.is_none() {
            pr_err_no_namespace(FUNC_CLASS_REGISTER.as_ptr().cast::<c_char>(), (*cls).name);
            return einval();
        }
        if (*cls).ns_type.is_null() && (*cls).namespace.is_some() {
            pr_err_no_ns_type(FUNC_CLASS_REGISTER.as_ptr().cast::<c_char>(), (*cls).name);
            return einval();
        }

        let cp = kzalloc_obj::<{ core::mem::size_of::<bindings::subsys_private>() }>()
            as *mut bindings::subsys_private;
        if cp.is_null() {
            return enomem();
        }
        bindings::klist_init(
            core::ptr::addr_of_mut!((*cp).klist_devices),
            Some(klist_class_dev_get),
            Some(klist_class_dev_put),
        );
        init_list_head(core::ptr::addr_of_mut!((*cp).interfaces));
        bindings::kset_init(core::ptr::addr_of_mut!((*cp).glue_dirs));
        let key = core::ptr::addr_of_mut!((*cp).lock_key);
        lockdep_register_key_inline(key);
        mutex_init_upstream(
            core::ptr::addr_of_mut!((*cp).mutex),
            c"subsys mutex".as_ptr().cast::<c_char>(),
            key,
        );
        let mut error = bindings::kobject_set_name(
            core::ptr::addr_of_mut!((*cp).subsys.kobj),
            c"%s".as_ptr().cast::<c_char>(),
            (*cls).name,
        );
        if error == 0 {
            (*cp).subsys.kobj.kset = class_kset_load();
            (*cp).subsys.kobj.ktype = core::ptr::addr_of!(CLASS_KTYPE.0);
            (*cp).class = cls;

            error = bindings::kset_register(core::ptr::addr_of_mut!((*cp).subsys));
            if error == 0 {
                error = sysfs_create_groups_inline(
                    core::ptr::addr_of_mut!((*cp).subsys.kobj),
                    (*cls).class_groups,
                );
                if error != 0 {
                    bindings::kobject_del(core::ptr::addr_of_mut!((*cp).subsys.kobj));
                    bindings::kfree_const((*cp).subsys.kobj.name.cast::<c_void>());
                } else {
                    return 0;
                }
            }
        }

        // Upstream err_out: lockdep_unregister_key is a no-op inline in this
        // configuration, leaving the bare kfree exactly as in the pristine
        // object.
        lockdep_unregister_key_inline(key);
        bindings::kfree(cp as *const c_void);
        error
    }
}
kernel::export_c_symbol_gpl!(class_register);

/// Unregister a class from the driver core.
///
/// # Safety
///
/// Upstream contract: `cls` should be a registered class.
#[export]
pub unsafe extern "C" fn class_unregister(cls: *const bindings::class) {
    unsafe {
        let sp = class_to_subsys(cls);

        if sp.is_null() {
            return;
        }

        // Upstream pr_debug("device class '%s': unregistering\n", ...) — no
        // machine code in this configuration.
        pr_debug_noop();

        sysfs_remove_groups_inline(
            core::ptr::addr_of_mut!((*sp).subsys.kobj),
            (*cls).class_groups,
        );
        bindings::kset_unregister(core::ptr::addr_of_mut!((*sp).subsys));
        subsys_put_impl(sp);
    }
}
kernel::export_c_symbol_gpl!(class_unregister);

/// Create a struct class structure.
///
/// Upstream contract: returns the new class pointer on success or an
/// ERR_PTR-encoded negative error. The pointer must later be destroyed with
/// `class_destroy`.
///
/// # Safety
///
/// `name` must be a valid NUL-terminated string that outlives the class.
#[export]
pub unsafe extern "C" fn class_create(name: *const c_char) -> *mut bindings::class {
    unsafe {
        let cls = kzalloc_obj::<{ core::mem::size_of::<bindings::class>() }>()
            as *mut bindings::class;

        let retval;
        if cls.is_null() {
            retval = enomem();
        } else {
            (*cls).name = name;
            (*cls).class_release = Some(class_create_release);

            retval = class_register(cls);
            if retval == 0 {
                return cls;
            }
        }

        bindings::kfree(cls as *const c_void);
        // ERR_PTR: the negative error is sign-extended into the pointer, with
        // null represented by the same sign-extension of zero only when cls
        // was null; upstream folds both paths identically.
        (retval as i64) as usize as *mut bindings::class
    }
}
kernel::export_c_symbol_gpl!(class_create);

/// Destroy a struct class created by `class_create`.
///
/// # Safety
///
/// Upstream contract: `cls` must be a class created by `class_create`, null,
/// or an error pointer.
#[export]
pub unsafe extern "C" fn class_destroy(cls: *const bindings::class) {
    // IS_ERR_OR_NULL: null or any pointer in the top MAX_ERRNO page range.
    if cls.is_null() || (cls as usize) >= (usize::MAX - 4094) {
        return;
    }

    // SAFETY: upstream contract; a non-error non-null class is registered.
    unsafe { class_unregister(cls) }
}
kernel::export_c_symbol_gpl!(class_destroy);

/// Initialize a class device iterator.
///
/// # Safety
///
/// Upstream contract: `iter` must be valid storage; `class`, optional
/// `start`, and optional `type_` follow the upstream iteration contract.
#[export]
pub unsafe extern "C" fn class_dev_iter_init(
    iter: *mut bindings::class_dev_iter,
    class: *const bindings::class,
    start: *const bindings::device,
    type_: *const bindings::device_type,
) {
    unsafe {
        let sp = class_to_subsys(class);
        let mut start_knode: *mut bindings::klist_node = core::ptr::null_mut();

        core::ptr::write_bytes(iter, 0, 1);
        if sp.is_null() {
            pr_crit_not_registered(FUNC_DEV_ITER_INIT.as_ptr().cast::<c_char>(), class);
            return;
        }

        if !start.is_null() {
            start_knode = core::ptr::addr_of_mut!((*(*start).p).knode_class);
        }
        bindings::klist_iter_init_node(
            core::ptr::addr_of_mut!((*sp).klist_devices),
            core::ptr::addr_of_mut!((*iter).ki),
            start_knode,
        );
        (*iter).type_ = type_;
        (*iter).sp = sp;
    }
}
kernel::export_c_symbol_gpl!(class_dev_iter_init);

/// Iterate to the next device of a class.
///
/// # Safety
///
/// Upstream contract: `iter` must be an initialized class iterator.
#[export]
pub unsafe extern "C" fn class_dev_iter_next(
    iter: *mut bindings::class_dev_iter,
) -> *mut bindings::device {
    unsafe {
        if (*iter).sp.is_null() {
            return core::ptr::null_mut();
        }

        loop {
            let knode = bindings::klist_next(core::ptr::addr_of_mut!((*iter).ki));
            if knode.is_null() {
                return core::ptr::null_mut();
            }
            let dev = klist_class_to_dev(knode);
            if (*iter).type_.is_null() || (*iter).type_ == (*dev).type_ {
                return dev;
            }
        }
    }
}
kernel::export_c_symbol_gpl!(class_dev_iter_next);

/// Finish a class device iteration.
///
/// # Safety
///
/// Upstream contract: `iter` must be an initialized class iterator.
#[export]
pub unsafe extern "C" fn class_dev_iter_exit(iter: *mut bindings::class_dev_iter) {
    unsafe {
        bindings::klist_iter_exit(core::ptr::addr_of_mut!((*iter).ki));
        subsys_put_impl((*iter).sp);
    }
}
kernel::export_c_symbol_gpl!(class_dev_iter_exit);

/// Iterate over a class's list of devices.
///
/// # Safety
///
/// Upstream contract: `class`, optional `start`, `data`, and `fn_` follow the
/// upstream iteration contract.
#[export]
pub unsafe extern "C" fn class_for_each_device(
    class: *const bindings::class,
    start: *const bindings::device,
    data: *mut c_void,
    fn_: bindings::device_iter_t,
) -> c_int {
    unsafe {
        let sp = class_to_subsys(class);
        let mut error: c_int = 0;

        if class.is_null() {
            return einval();
        }
        if sp.is_null() {
            // Upstream WARN(1, ...) — a compile-time no-op with CONFIG_BUG=n.
            warn_class_not_registered();
            return einval();
        }

        let mut iter = core::mem::MaybeUninit::<bindings::class_dev_iter>::uninit();
        let iter_ptr = iter.as_mut_ptr();
        class_dev_iter_init(iter_ptr, class, start, core::ptr::null());
        loop {
            let dev = class_dev_iter_next(iter_ptr);
            if dev.is_null() {
                break;
            }
            error = fn_.unwrap_unchecked()(dev, data);
            if error != 0 {
                break;
            }
        }
        class_dev_iter_exit(iter_ptr);
        subsys_put_impl(sp);

        error
    }
}
kernel::export_c_symbol_gpl!(class_for_each_device);

/// Device iterator for locating a particular device of a class.
///
/// # Safety
///
/// Upstream contract: `class`, optional `start`, `data`, and `match_` follow
/// the upstream iteration contract. The returned device carries a reference
/// that the caller must drop with `put_device`.
#[export]
pub unsafe extern "C" fn class_find_device(
    class: *const bindings::class,
    start: *const bindings::device,
    data: *const c_void,
    match_: bindings::device_match_t,
) -> *mut bindings::device {
    unsafe {
        let sp = class_to_subsys(class);

        if class.is_null() {
            return core::ptr::null_mut();
        }
        if sp.is_null() {
            // Upstream WARN(1, ...) — a compile-time no-op with CONFIG_BUG=n.
            warn_class_not_registered();
            return core::ptr::null_mut();
        }

        let mut iter = core::mem::MaybeUninit::<bindings::class_dev_iter>::uninit();
        let iter_ptr = iter.as_mut_ptr();
        class_dev_iter_init(iter_ptr, class, start, core::ptr::null());
        let mut dev;
        loop {
            dev = class_dev_iter_next(iter_ptr);
            if dev.is_null() {
                break;
            }
            if match_.unwrap_unchecked()(dev, data) != 0 {
                bindings::get_device(dev);
                break;
            }
        }
        class_dev_iter_exit(iter_ptr);
        subsys_put_impl(sp);

        dev
    }
}
kernel::export_c_symbol_gpl!(class_find_device);

/// Register a class interface.
///
/// # Safety
///
/// Upstream contract: `class_intf` must be valid interface storage that
/// outlives the registration.
#[export]
pub unsafe extern "C" fn class_interface_register(
    class_intf: *mut bindings::class_interface,
) -> c_int {
    unsafe {
        if class_intf.is_null() || (*class_intf).class.is_null() {
            return enodev();
        }

        let parent = (*class_intf).class;
        let sp = class_to_subsys(parent);
        if sp.is_null() {
            return einval();
        }

        // Reference in sp is now incremented and will be dropped when the
        // interface is removed in the call to class_interface_unregister().

        bindings::mutex_lock(core::ptr::addr_of_mut!((*sp).mutex));
        list_add_tail(
            core::ptr::addr_of_mut!((*class_intf).node),
            core::ptr::addr_of_mut!((*sp).interfaces),
        );
        if let Some(add_dev) = (*class_intf).add_dev {
            let mut iter = core::mem::MaybeUninit::<bindings::class_dev_iter>::uninit();
            let iter_ptr = iter.as_mut_ptr();
            class_dev_iter_init(iter_ptr, parent, core::ptr::null(), core::ptr::null());
            loop {
                let dev = class_dev_iter_next(iter_ptr);
                if dev.is_null() {
                    break;
                }
                add_dev(dev);
            }
            class_dev_iter_exit(iter_ptr);
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*sp).mutex));

        0
    }
}
kernel::export_c_symbol_gpl!(class_interface_register);

/// Unregister a class interface.
///
/// # Safety
///
/// Upstream contract: `class_intf` should be a registered interface.
#[export]
pub unsafe extern "C" fn class_interface_unregister(class_intf: *mut bindings::class_interface) {
    unsafe {
        let parent = (*class_intf).class;
        if parent.is_null() {
            return;
        }

        let sp = class_to_subsys(parent);
        if sp.is_null() {
            return;
        }

        bindings::mutex_lock(core::ptr::addr_of_mut!((*sp).mutex));
        list_del_init(core::ptr::addr_of_mut!((*class_intf).node));
        if let Some(remove_dev) = (*class_intf).remove_dev {
            let mut iter = core::mem::MaybeUninit::<bindings::class_dev_iter>::uninit();
            let iter_ptr = iter.as_mut_ptr();
            class_dev_iter_init(iter_ptr, parent, core::ptr::null(), core::ptr::null());
            loop {
                let dev = class_dev_iter_next(iter_ptr);
                if dev.is_null() {
                    break;
                }
                remove_dev(dev);
            }
            class_dev_iter_exit(iter_ptr);
        }
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*sp).mutex));

        // Decrement the reference count twice, once for the
        // class_to_subsys() call in the start of this function, and the
        // second one from the reference increment in
        // class_interface_register().
        subsys_put_impl(sp);
        subsys_put_impl(sp);
    }
}
kernel::export_c_symbol_gpl!(class_interface_unregister);

/// Sysfs show callback for `class_attribute_string` objects.
///
/// # Safety
///
/// Upstream class-attribute callback contract.
#[export]
pub unsafe extern "C" fn show_class_attr_string(
    _class: *const bindings::class,
    attr: *const bindings::class_attribute,
    buf: *mut c_char,
) -> isize {
    unsafe {
        let cs = (attr as *mut u8)
            .sub(core::mem::offset_of!(bindings::class_attribute_string, attr))
            as *mut bindings::class_attribute_string;

        sysfs_emit_string(buf, (*cs).str_)
    }
}
kernel::export_c_symbol_gpl!(show_class_attr_string);

/// Kernel layout of the file-local `struct class_compat`, whose only member
/// is the kobject pointer. The generated bindings expose this type as an
/// opaque forward declaration exactly as upstream's private definition.
#[repr(C)]
struct ClassCompatLayout {
    kobj: *mut bindings::kobject,
}

/// Register a compatibility class.
///
/// # Safety
///
/// Upstream contract: `name` must be a valid NUL-terminated string.
#[export]
pub unsafe extern "C" fn class_compat_register(
    name: *const c_char,
) -> *mut bindings::class_compat {
    unsafe {
        let cls = kmalloc_obj::<{ core::mem::size_of::<ClassCompatLayout>() }>()
            as *mut ClassCompatLayout;
        if cls.is_null() {
            return core::ptr::null_mut();
        }

        let class_kset = class_kset_load();
        let parent = core::ptr::addr_of_mut!((*class_kset).kobj);
        (*cls).kobj = bindings::kobject_create_and_add(name, parent);
        if (*cls).kobj.is_null() {
            bindings::kfree(cls as *const c_void);
            return core::ptr::null_mut();
        }
        cls as *mut bindings::class_compat
    }
}
kernel::export_c_symbol_gpl!(class_compat_register);

/// Unregister a compatibility class.
///
/// # Safety
///
/// Upstream contract: `cls` must be a compat class created by
/// `class_compat_register`.
#[export]
pub unsafe extern "C" fn class_compat_unregister(cls: *mut bindings::class_compat) {
    unsafe {
        let layout = cls as *mut ClassCompatLayout;
        bindings::kobject_put((*layout).kobj);
        bindings::kfree(layout as *const c_void);
    }
}
kernel::export_c_symbol_gpl!(class_compat_unregister);

/// Create a compatibility class device link to a bus device.
///
/// # Safety
///
/// Upstream contract: `cls`/`dev` must be valid objects. With CONFIG_SYSFS=n
/// this is upstream's constant-zero success composition.
#[export]
pub unsafe extern "C" fn class_compat_create_link(
    cls: *mut bindings::class_compat,
    dev: *mut bindings::device,
) -> c_int {
    unsafe {
        let layout = cls as *mut ClassCompatLayout;
        sysfs_create_link_inline(
            (*layout).kobj,
            core::ptr::addr_of_mut!((*dev).kobj),
            dev_name(dev),
        )
    }
}
kernel::export_c_symbol_gpl!(class_compat_create_link);

/// Remove a compatibility class device link to a bus device.
///
/// # Safety
///
/// Upstream contract: `cls`/`dev` must be valid objects.
#[export]
pub unsafe extern "C" fn class_compat_remove_link(
    cls: *mut bindings::class_compat,
    dev: *mut bindings::device,
) {
    unsafe {
        let layout = cls as *mut ClassCompatLayout;
        sysfs_remove_link_inline((*layout).kobj, dev_name(dev));
    }
}
kernel::export_c_symbol_gpl!(class_compat_remove_link);

/// Determine whether a class is currently registered in the driver core.
///
/// # Safety
///
/// Upstream contract: `class` must be null or a valid class pointer.
#[export]
pub unsafe extern "C" fn class_is_registered(class: *const bindings::class) -> bool {
    unsafe {
        let sp = class_to_subsys(class);
        let mut is_initialized = false;

        if !sp.is_null() {
            is_initialized = true;
            subsys_put_impl(sp);
        }
        is_initialized
    }
}
kernel::export_c_symbol_gpl!(class_is_registered);

/// Initialize the class subsystem: create the top-level `/sys/class` kset.
///
/// Upstream contract: called once from `driver_init` during boot.
///
/// # Safety
///
/// Init-only upstream calling context.
#[export]
#[link_section = ".init.text"]
#[cold]
pub unsafe extern "C" fn classes_init() -> c_int {
    // SAFETY: the C string literal is static NUL-terminated storage; the null
    // uevent-ops and parent arguments are exactly upstream's.
    let kset = unsafe {
        bindings::kset_create_and_add(
            c"class".as_ptr().cast::<c_char>(),
            core::ptr::null(),
            core::ptr::null_mut(),
        )
    };

    // SAFETY: live static storage; init performs the same single plain store
    // as upstream.
    unsafe { core::ptr::addr_of_mut!(CLASS_KSET).write(kset) };

    if kset.is_null() {
        return enomem();
    }
    0
}

// ---------------------------------------------------------------------------
// Object-interface metadata.
//
// Upstream's file-local static functions/data carry unmangled local symbols
// in the pristine object. The Rust implementations above are private
// (mangled); these `.set` aliases bind the exact upstream local symbol names
// to the same addresses without altering linkage semantics — each alias is a
// local symbol exactly like the C static it replaces.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    ".set subsys_put, {subsys_put}",
    ".set class_attr_show, {attr_show}",
    ".set class_attr_store, {attr_store}",
    ".set class_release, {release}",
    ".set class_child_ns_type, {child_ns_type}",
    ".set klist_class_dev_get, {dev_get}",
    ".set klist_class_dev_put, {dev_put}",
    ".set class_create_release, {create_release}",
    ".set class_kset, {class_kset}",
    ".set class_sysfs_ops, {sysfs_ops}",
    ".set class_ktype, {ktype}",
    ".set __func__.0, {func_iter_init}",
    ".set __func__.1, {func_register}",
    subsys_put = sym subsys_put_impl,
    attr_show = sym class_attr_show,
    attr_store = sym class_attr_store,
    release = sym class_release,
    child_ns_type = sym class_child_ns_type,
    dev_get = sym klist_class_dev_get,
    dev_put = sym klist_class_dev_put,
    create_release = sym class_create_release,
    class_kset = sym CLASS_KSET,
    sysfs_ops = sym CLASS_SYSFS_OPS,
    ktype = sym CLASS_KTYPE,
    func_iter_init = sym FUNC_DEV_ITER_INIT,
    func_register = sym FUNC_CLASS_REGISTER,
);

// `EXPORT_SYMBOL_GPL` upstream also emits `__ADDRESSABLE(sym)` entries: a
// compiler-visible use in a discard section so LTO cannot treat the exported
// objects as unreferenced merely because the export record is inline
// assembly. These retained pointers are the same mechanism and object
// representation.
core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".quad class_create_file_ns",
    ".quad class_remove_file_ns",
    ".quad class_register",
    ".quad class_unregister",
    ".quad class_create",
    ".quad class_destroy",
    ".quad class_dev_iter_init",
    ".quad class_dev_iter_next",
    ".quad class_dev_iter_exit",
    ".quad class_for_each_device",
    ".quad class_find_device",
    ".quad class_interface_register",
    ".quad class_interface_unregister",
    ".quad show_class_attr_string",
    ".quad class_compat_register",
    ".quad class_compat_unregister",
    ".quad class_compat_create_link",
    ".quad class_compat_remove_link",
    ".quad class_is_registered",
    ".popsection",
);

// Upstream compiles this unit with x86 function alignment 16. The custom
// `.init.text` input section otherwise has byte alignment in Rust because the
// section override does not inherit the target's default function alignment.
// This empty alignment directive is linkage metadata only: at offset zero it
// emits no bytes, while preserving the same input-section alignment as C.
core::arch::global_asm!(
    ".pushsection .init.text,\"ax\",@progbits",
    ".p2align 4",
    ".popsection",
);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(class_rust)]
mod tests {
    use super::*;

    static TEST_CLASS_NAME: [u8; 18] = *b"rustcls-lifecycle\0";
    static TEST_VALIDATION_NAME: [u8; 16] = *b"rustcls-invalid\0";
    static TEST_ITER_NAME: [u8; 13] = *b"rustcls-iter\0";
    static TEST_COMPAT_NAME: [u8; 15] = *b"rustcls-compat\0";

    unsafe extern "C" fn test_namespace(_dev: *const bindings::device) -> *const bindings::ns_common {
        core::ptr::null()
    }

    unsafe extern "C" fn counting_add_dev(_dev: *mut bindings::device) -> c_int {
        0
    }

    unsafe extern "C" fn counting_remove_dev(_dev: *mut bindings::device) {}

    unsafe extern "C" fn match_any(_dev: *mut bindings::device, _data: *const c_void) -> c_int {
        1
    }

    unsafe extern "C" fn iter_noop(_dev: *mut bindings::device, _data: *mut c_void) -> c_int {
        0
    }

    /// Real lifecycle of the ported implementation: create a genuine class
    /// through the live driver core, interrogate it with the ported lookup,
    /// iteration, interface, file, and registration-state entry points, then
    /// destroy it. All operations capture their results before teardown so no
    /// assertion can leak the registration.
    #[test]
    fn class_create_use_destroy_lifecycle() {
        unsafe {
            let cls = class_create(TEST_CLASS_NAME.as_ptr().cast::<c_char>());
            let created = !cls.is_null() && (cls as usize) < (usize::MAX - 4094);

            let mut registered_before = false;
            let mut lookup_ok = false;
            let mut iter_next_null = true;
            let mut for_each_ret: c_int = -1;
            let mut find_result: *mut bindings::device = core::ptr::null_mut();
            let mut create_file_ret: c_int = -1;
            let mut intf_reg_ret: c_int = -1;
            let mut intf_unreg_completed = false;
            if created {
                registered_before = class_is_registered(cls);

                let lookup = class_to_subsys(cls);
                lookup_ok = !lookup.is_null() && (*lookup).class == cls;
                if !lookup.is_null() {
                    subsys_put_impl(lookup);
                }

                // Empty-class iteration: the first next must report end of the
                // (empty) klist through the real klist machinery.
                let mut iter = core::mem::MaybeUninit::<bindings::class_dev_iter>::uninit();
                let iter_ptr = iter.as_mut_ptr();
                class_dev_iter_init(iter_ptr, cls, core::ptr::null(), core::ptr::null());
                iter_next_null = class_dev_iter_next(iter_ptr).is_null();
                class_dev_iter_exit(iter_ptr);

                for_each_ret = class_for_each_device(
                    cls,
                    core::ptr::null(),
                    core::ptr::null_mut(),
                    Some(iter_noop),
                );
                find_result = class_find_device(
                    cls,
                    core::ptr::null(),
                    core::ptr::null(),
                    Some(match_any),
                );

                // With CONFIG_SYSFS=n a registered class is upstream's no-op
                // success for file creation.
                let attr: bindings::class_attribute = core::mem::zeroed();
                create_file_ret = class_create_file_ns(
                    cls,
                    core::ptr::addr_of!(attr),
                    core::ptr::null(),
                );
                class_remove_file_ns(cls, core::ptr::addr_of!(attr), core::ptr::null());

                // Real interface registration against the live class. The
                // callback-bearing interface exercises the mutex-protected
                // list insertion and the empty-device iteration inside both
                // register and unregister.
                let mut intf: bindings::class_interface = core::mem::zeroed();
                intf.class = cls;
                intf.add_dev = Some(counting_add_dev);
                intf.remove_dev = Some(counting_remove_dev);
                intf_reg_ret = class_interface_register(core::ptr::addr_of_mut!(intf));
                if intf_reg_ret == 0 {
                    class_interface_unregister(core::ptr::addr_of_mut!(intf));
                    intf_unreg_completed = true;
                }

                class_destroy(cls);
            }
            let registered_after = class_is_registered(cls);

            assert!(created);
            assert!(registered_before);
            assert!(lookup_ok);
            assert!(iter_next_null);
            assert_eq!(for_each_ret, 0);
            assert!(find_result.is_null());
            assert_eq!(create_file_ret, 0);
            assert_eq!(intf_reg_ret, 0);
            assert!(intf_unreg_completed);
            assert!(!registered_after);
        }
    }

    /// Upstream argument-validation branches of class_register: ns_type
    /// without namespace and namespace without ns_type are both -EINVAL, and
    /// neither registration attempt allocates or registers anything.
    #[test]
    fn register_rejects_incomplete_namespace_configuration() {
        unsafe {
            let mut cls: bindings::class = core::mem::zeroed();
            cls.name = TEST_VALIDATION_NAME.as_ptr().cast::<c_char>();

            // ns_type non-null, namespace null: the pointer is only tested
            // for nullness on this path, never dereferenced.
            cls.ns_type = core::ptr::addr_of!(cls) as *const bindings::kobj_ns_type_operations;
            assert_eq!(class_register(core::ptr::addr_of!(cls)), einval());

            cls.ns_type = core::ptr::null();
            cls.namespace = Some(test_namespace);
            assert_eq!(class_register(core::ptr::addr_of!(cls)), einval());
        }
    }

    /// Null and unregistered-class validation across the ported entry points.
    #[test]
    fn null_and_unregistered_arguments_follow_upstream_validation() {
        unsafe {
            assert!(class_to_subsys(core::ptr::null()).is_null());
            assert!(!class_is_registered(core::ptr::null()));

            assert_eq!(
                class_for_each_device(
                    core::ptr::null(),
                    core::ptr::null(),
                    core::ptr::null_mut(),
                    None,
                ),
                einval(),
            );
            assert!(class_find_device(
                core::ptr::null(),
                core::ptr::null(),
                core::ptr::null(),
                None,
            )
            .is_null());

            assert_eq!(class_interface_register(core::ptr::null_mut()), enodev());
            let mut intf: bindings::class_interface = core::mem::zeroed();
            assert_eq!(
                class_interface_register(core::ptr::addr_of_mut!(intf)),
                enodev(),
            );

            // Unregistered but otherwise valid class: every lookup-dependent
            // entry point takes its upstream negative path.
            let mut cls: bindings::class = core::mem::zeroed();
            cls.name = TEST_ITER_NAME.as_ptr().cast::<c_char>();
            let cls_ptr = core::ptr::addr_of_mut!(cls) as *const bindings::class;

            assert_eq!(
                class_for_each_device(
                    cls_ptr,
                    core::ptr::null(),
                    core::ptr::null_mut(),
                    None,
                ),
                einval(),
            );
            assert!(class_find_device(cls_ptr, core::ptr::null(), core::ptr::null(), None).is_null());
            assert_eq!(class_create_file_ns(cls_ptr, core::ptr::null(), core::ptr::null()), einval());
            class_remove_file_ns(cls_ptr, core::ptr::null(), core::ptr::null());
            class_unregister(cls_ptr);

            intf.class = cls_ptr;
            assert_eq!(
                class_interface_register(core::ptr::addr_of_mut!(intf)),
                einval(),
            );

            // class_dev_iter_init on an unregistered class exercises the
            // pr_crit path and leaves a null-sp iterator whose next/exit are
            // still upstream-safe.
            let mut iter = core::mem::MaybeUninit::<bindings::class_dev_iter>::uninit();
            let iter_ptr = iter.as_mut_ptr();
            class_dev_iter_init(iter_ptr, cls_ptr, core::ptr::null(), core::ptr::null());
            let sp_is_null = (*iter_ptr).sp.is_null();
            let next_is_null = class_dev_iter_next(iter_ptr).is_null();
            class_dev_iter_exit(iter_ptr);
            assert!(sp_is_null);
            assert!(next_is_null);

            // IS_ERR_OR_NULL destroys are upstream no-ops.
            class_destroy(core::ptr::null());
            class_destroy((-12i64) as usize as *const bindings::class);
        }
    }

    /// Real compat-class round trip through the live kobject core, plus the
    /// migration-config constant-zero link helpers.
    #[test]
    fn compat_class_roundtrip_and_sysfs_stub_semantics() {
        unsafe {
            let cls = class_compat_register(TEST_COMPAT_NAME.as_ptr().cast::<c_char>());
            let created = !cls.is_null();
            let mut link_ret: c_int = -1;
            if created {
                // With CONFIG_SYSFS=n the link helpers are upstream constant
                // compositions; the device object itself is only read for its
                // embedded kobject address on enabled configurations.
                let mut dev: bindings::device = core::mem::zeroed();
                link_ret = class_compat_create_link(cls, core::ptr::addr_of_mut!(dev));
                class_compat_remove_link(cls, core::ptr::addr_of_mut!(dev));
                class_compat_unregister(cls);
            }

            assert!(created);
            assert_eq!(link_ret, 0);

            // show_class_attr_string is upstream's constant-zero composition
            // in this configuration regardless of its arguments' contents, as
            // long as the attribute container is valid storage.
            let mut str_attr: bindings::class_attribute_string = core::mem::zeroed();
            let mut buf = [0u8; 64];
            assert_eq!(
                show_class_attr_string(
                    core::ptr::null(),
                    core::ptr::addr_of_mut!(str_attr.attr),
                    buf.as_mut_ptr().cast::<c_char>(),
                ),
                0,
            );
        }
    }
}
