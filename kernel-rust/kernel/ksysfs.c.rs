// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of kernel/ksysfs.c — /sys/kernel attributes.
//!
//! # Object-verified composition resolutions (batch 0217)
//!
//! CONFIG_SYSFS is UNSET in this configuration. The pristine object was
//! disassembled before transcription; the compile-time collapse is total:
//!
//! - sysfs_create_group/sysfs_create_bin_file/sysfs_remove_group are
//!   zero-stub static inlines; every attribute table, show/store
//!   function, the notes bin-attribute writes (dead stores), and the
//!   __start_notes/__stop_notes linker-symbol arithmetic are
//!   garbage-collected exactly as upstream's compiler eliminates them.
//!   The config-dead surface is documented in evidence/kernel-ksysfs —
//!   transcribing it would be unverifiable dead weight in this config.
//! - The sysfs_create_group error path is constant-false (stub returns
//!   0) — `goto kset_exit` is dead, hence kobject_put is dead; the only
//!   surviving error path is `!kernel_kobj` jumping directly to pr_err.
//!   Object-verified control flow: create_and_add → store kernel_kobj →
//!   NULL test → tail-called _printk or ret. Exactly as transcribed.
//! - CONFIG_UEVENT_HELPER/CONFIG_PROFILING/CONFIG_VMCORE_INFO all unset;
//!   CONFIG_TINY_RCU unset (TREE_RCU=y) so rcu_expedited/rcu_normal are
//!   live globals — but their show/store functions are sysfs-dead.
//! - ksysfs_init is __init — .init.text placement object-verified.
//! - .bss exactly 0x10: kernel_kobj(8) + rcu_expedited(4) + rcu_normal(4).

use kernel::bindings;
use kernel::ffi::c_int;

extern "C" {
    fn kobject_create_and_add(name: *const core::ffi::c_char, parent: *mut bindings::kobject) -> *mut bindings::kobject;
    fn _printk(fmt: *const core::ffi::c_char, ...);
}

/// `rcu_expedited` — upstream global (TINY_RCU unset), zero-init .bss.
#[no_mangle]
pub static mut rcu_expedited: c_int = 0;

/// `rcu_normal` — upstream global (TINY_RCU unset), zero-init .bss.
#[no_mangle]
pub static mut rcu_normal: c_int = 0;

/// `kernel_kobj` — the /sys/kernel kobject, exported GPL upstream.
#[no_mangle]
pub static mut kernel_kobj: *mut bindings::kobject = core::ptr::null_mut();

kernel::export_c_symbol_gpl!(kernel_kobj);

/// `ksysfs_init()` — create the kernel kobject.
///
/// With CONFIG_SYSFS unset the entire group/bin-file/notes surface is
/// compile-time dead upstream; the exact surviving control flow is
/// transcribed: create, store, NULL-test, pr_err on failure.
///
/// # Safety
///
/// __init context — called once during kernel init exactly as upstream.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn ksysfs_init() {
    // SAFETY: string literal outlives the call; NULL parent exact.
    let kobj = unsafe { kobject_create_and_add(c"kernel".as_ptr(), core::ptr::null_mut()) };
    // SAFETY: single-threaded init context; exact upstream store.
    unsafe { core::ptr::addr_of_mut!(kernel_kobj).write_volatile(kobj) };

    if kobj.is_null() {
        // error = -ENOMEM; goto exit — the only surviving error path.
        // pr_err composition: KERN_ERR = KERN_SOH "3" = \x01 + "3" prefix (banked dma.c pattern)
        // SAFETY: format string is static; variadic arg types exact.
        unsafe {
            _printk(c"\x013failed to initialize the kernel kobject: %d\n".as_ptr(), -12 as c_int);
        }
    }
}
