// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/base/firmware.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-byte payload.
//!
//! The unit has no preprocessor conditional of its own and `drivers/base/Makefile`
//! links `firmware.o` into `obj-y` unconditionally. Its entire interface is
//! therefore present in both the migration configuration and allyesconfig:
//! the GPL-exported `firmware_kobj` pointer, the init-only `firmware_init`
//! function, and one extern call boundary to `kobject_create_and_add`.
//!
//! Upstream helper-boundary verification:
//!
//! - `kobject_create_and_add` is a non-inline extern function in lib/kobject.c
//!   (include/linux/kobject.h:103), so it remains an FFI call rather than being
//!   recomposed here.
//! - `__init` is materially `.init.text` plus a cold-function annotation in
//!   this target. Rust represents those as `#[link_section = ".init.text"]`
//!   and `#[cold]`. The GCC-only latent-entropy and no-kstack-erase spelling in
//!   the upstream macro is empty or inactive for this translation target.
//! - `EXPORT_SYMBOL_GPL(firmware_kobj)` is emitted with the kernel crate's GPL
//!   export-section macro. The accompanying upstream `__ADDRESSABLE` retention
//!   mechanism is represented by a compiler-retained pointer in
//!   `.discard.addressable`.
//!
//! The branch is deliberately small but exact: the creation result is stored in
//! `firmware_kobj` before the null test, and the return value is `-ENOMEM` only
//! for a null stored pointer. `firmware_init_result` is an always-inline Rust
//! decomposition of that scalar decision so KUnit can exercise both branches
//! without attempting to create a duplicate top-level firmware kobject.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};
use kernel::prelude::*;

/// Out-of-memory error number used by the upstream return statement.
const ENOMEM: c_int = bindings::ENOMEM as c_int;

/// Upstream global `struct kobject *firmware_kobj`.
///
/// The C definition has no initializer, so this is zero-filled BSS and starts
/// as a null pointer. It is populated once by `firmware_init` during driver-core
/// initialization and is exported GPL-only to the rest of the kernel.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut firmware_kobj: *mut bindings::kobject = core::ptr::null_mut();
kernel::export_c_symbol_gpl!(firmware_kobj);

// `EXPORT_SYMBOL_GPL` upstream also emits `__ADDRESSABLE(firmware_kobj)`: a
// compiler-visible use in a discard section so LTO cannot treat the exported
// object as unreferenced merely because the export record is inline assembly.
// Rust cannot reuse the C macro's `__COUNTER__`-based local symbol name, but
// this retained pointer is the same mechanism and object representation.
#[used(compiler)]
#[link_section = ".discard.addressable"]
static mut ADDRESSABLE_FIRMWARE_KOBJ: *mut c_void =
    core::ptr::addr_of_mut!(firmware_kobj).cast::<c_void>();

/// Exact scalar result of upstream's `if (!firmware_kobj)` statement.
///
/// This helper performs no dereference of `kobj`; it only tests nullness. It is
/// always inline, so it is a source-level decomposition of the branch rather
/// than an additional object-interface function.
#[inline(always)]
fn firmware_init_result(kobj: *mut bindings::kobject) -> c_int {
    if kobj.is_null() {
        -ENOMEM
    } else {
        0
    }
}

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

/// Create the top-level firmware kobject.
///
/// Upstream contract: called once during driver-core initialization. The newly
/// created pointer is assigned to `firmware_kobj` before the null test; failure
/// returns `-ENOMEM` and success returns zero.
///
/// # Safety
///
/// This is an FFI-visible init function with upstream's exact calling context:
/// it must run only in kernel initialization context and must not be invoked
/// again after the firmware kobject has been installed.
#[export]
#[link_section = ".init.text"]
#[cold]
pub unsafe extern "C" fn firmware_init() -> c_int {
    // SAFETY: the C string literal is NUL-terminated and statically lived;
    // the null parent pointer is exactly upstream's second argument.
    let kobj = unsafe {
        bindings::kobject_create_and_add(c"firmware".as_ptr().cast(), core::ptr::null_mut())
    };

    // SAFETY: `firmware_kobj` is live static storage. Init performs the same
    // single plain store as upstream; taking its raw address avoids creating a
    // Rust reference to mutable static state.
    unsafe { core::ptr::addr_of_mut!(firmware_kobj).write(kobj) };

    // SAFETY: the same live static storage is read with a plain non-volatile
    // load, matching upstream's `if (!firmware_kobj)` expression. There is no
    // intervening opaque operation between the init-time store and this load.
    let installed = unsafe { core::ptr::addr_of!(firmware_kobj).read() };
    firmware_init_result(installed)
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(firmware_rust)]
mod tests {
    use super::*;

    #[test]
    fn null_creation_result_is_enomem() {
        assert_eq!(firmware_init_result(core::ptr::null_mut()), -ENOMEM);
        assert_eq!(firmware_init_result(core::ptr::null_mut()), -12);
    }

    #[test]
    fn nonnull_creation_result_is_success() {
        // The helper contract is nullness-only and never dereferences its
        // argument, so a well-aligned dangling non-null pointer is a valid
        // deterministic fixture for this scalar branch.
        assert_eq!(
            firmware_init_result(core::ptr::dangling_mut::<bindings::kobject>()),
            0
        );
    }

    #[test]
    fn driver_init_installed_firmware_kobj() {
        // KUnit execution happens after driver_init(), whose upstream init
        // sequence calls firmware_init(). This checks the real boot-time
        // postcondition of the ported function without creating a duplicate
        // top-level kobject or disturbing the live global pointer.
        //
        // SAFETY: the global is live static storage; a single raw-pointer load
        // avoids constructing a reference to mutable static state.
        let installed = unsafe { core::ptr::addr_of!(firmware_kobj).read() };
        assert!(!installed.is_null());
    }
}
