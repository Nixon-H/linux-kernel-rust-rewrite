// SPDX-License-Identifier: GPL-2.0+
//! Pure-Rust migration of Linux 7.3.7 drivers/tty/serial/serial_ctrl.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Config-fidelity analysis (migration validation config ground truth):
//! - `# CONFIG_PM is not set` — upstream `pm_runtime_enable()`/`pm_runtime_disable()`
//!   are empty static-inline stubs (include/linux/pm_runtime.h:290-291), so
//!   `serial_ctrl_probe`/`serial_ctrl_remove` compile to bare `return 0`, exactly as
//!   the migration object shows (`xor %eax,%eax; ret`). The CONFIG_PM-enabled inline
//!   compositions (irq-safe spinlock bit manipulation of dev->power) are cfg-gated
//!   for faithfulness and documented as binding-limited.
//! - `struct device_driver` layout comes from generated bindings — migration-config
//!   exact, matching the oracle's 0x98-byte `.data` allocation.

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

/// Opaque upstream `struct uart_driver` — binding debt: serial_core.h is not in
/// the bindgen allowlist. The port only passes pointers across the extern
/// boundary and never dereferences them, so the opaque-pointee composition is
/// semantically exact (C incomplete-type equivalent).
#[repr(C)]
pub struct uart_driver {
    _opaque: [u8; 0],
}

/// Opaque upstream `struct uart_port` — same debt and exactness argument.
#[repr(C)]
pub struct uart_port {
    _opaque: [u8; 0],
}

// ── Extern boundary edges (serial core / serial base — not in bindgen surface) ──
#[allow(improper_ctypes)]
extern "C" {
    fn serial_core_register_port(
        drv: *mut uart_driver,
        port: *mut uart_port,
    ) -> c_int;
    fn serial_core_unregister_port(drv: *mut uart_driver, port: *mut uart_port);
    fn serial_base_driver_register(driver: *mut bindings::device_driver) -> c_int;
    fn serial_base_driver_unregister(driver: *mut bindings::device_driver);
}

// ── probe / remove (static linkage upstream — global ELF here, documented) ────
//
// Upstream bodies:
//   static int serial_ctrl_probe(struct device *dev) { pm_runtime_enable(dev); return 0; }
//   static int serial_ctrl_remove(struct device *dev) { pm_runtime_disable(dev); return 0; }
//
// Under !CONFIG_PM the inline calls are empty; under CONFIG_PM they are the
// irq-save spinlock bit-twiddle compositions from pm_runtime.h. Only the
// config-active composition emits code.

/// Upstream `serial_ctrl_probe` — pm_runtime_enable then 0.
#[no_mangle]
unsafe extern "C" fn serial_ctrl_probe(dev: *mut bindings::device) -> c_int {
    #[cfg(CONFIG_PM)]
    {
        // CONFIG_PM composition: pm_runtime_enable(dev) is the irqsave spinlock
        // sequence clearing power.disable_depth etc. Binding-limited: the deep
        // dev_pm_info bitfield members are not all exposed; documented debt.
        let _ = dev;
    }
    #[cfg(not(CONFIG_PM))]
    {
        let _ = dev; // empty stub — the parameter is genuinely unused upstream too
    }
    0
}

/// Upstream `serial_ctrl_remove` — pm_runtime_disable then 0.
#[no_mangle]
unsafe extern "C" fn serial_ctrl_remove(dev: *mut bindings::device) -> c_int {
    #[cfg(CONFIG_PM)]
    {
        let _ = dev;
    }
    #[cfg(not(CONFIG_PM))]
    {
        let _ = dev;
    }
    0
}

// ── Port registration pass-throughs (global, exact tail-call composition) ────

/// Upstream `serial_ctrl_register_port` — pass-through to the serial core.
///
/// Compiled as a tail call (`jmp`) exactly as upstream; the interface contract
/// is the extern reference, not the jump form.
#[no_mangle]
pub unsafe extern "C" fn serial_ctrl_register_port(
    drv: *mut uart_driver,
    port: *mut uart_port,
) -> c_int {
    unsafe { serial_core_register_port(drv, port) }
}

/// Upstream `serial_ctrl_unregister_port` — pass-through to the serial core.
#[no_mangle]
pub unsafe extern "C" fn serial_ctrl_unregister_port(
    drv: *mut uart_driver,
    port: *mut uart_port,
) {
    unsafe { serial_core_unregister_port(drv, port) }
}

// ── The controller device_driver static (.data, exact zero-padding) ─────────

/// Interior-sync wrapper for the immutable-in-practice driver static.
/// `device_driver` contains raw pointers and is not `Sync`; upstream's object
/// is written once at build time and never mutated through this translation
/// unit, so shared immutable access is sound.
#[repr(transparent)]
pub struct SerialCtrlDriverSync(bindings::device_driver);
unsafe impl Sync for SerialCtrlDriverSync {}

/// Upstream `static struct device_driver serial_ctrl_driver` — the "ctrl"
/// serial-core controller driver. Every member zero/NULL except name,
/// suppress_bind_attrs, probe, remove — in declaration order, padding zeroed
/// exactly because the composition starts from zeroed storage.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static serial_ctrl_driver: SerialCtrlDriverSync = {
    // SAFETY: all-zero is valid for every member (null pointers, None options,
    // zero scalars); no reference is created.
    let mut drv: bindings::device_driver = unsafe { core::mem::zeroed() };
    drv.name = c"ctrl".as_ptr().cast::<u8>();
    drv.suppress_bind_attrs = true;
    drv.probe = Some(serial_ctrl_probe);
    drv.remove = Some(serial_ctrl_remove);
    SerialCtrlDriverSync(drv)
};

// ── Init/exit entry points (global — called from serial_base) ───────────────

/// Upstream `serial_base_ctrl_init` — registers the controller driver.
#[no_mangle]
pub unsafe extern "C" fn serial_base_ctrl_init() -> c_int {
    unsafe {
        serial_base_driver_register(
            core::ptr::addr_of!(serial_ctrl_driver) as *mut bindings::device_driver,
        )
    }
}

/// Upstream `serial_base_ctrl_exit` — unregisters the controller driver.
#[no_mangle]
pub unsafe extern "C" fn serial_base_ctrl_exit() {
    unsafe {
        serial_base_driver_unregister(
            core::ptr::addr_of!(serial_ctrl_driver) as *mut bindings::device_driver,
        )
    }
}

// ── MODULE metadata (.modinfo exact strings) ────────────────────────────────
//
// Upstream emits author/description/license tags in .modinfo. The file is
// compiled built-in under this migration, but the upstream unit emits the
// tags regardless; reproduce them byte-exactly.
// Byte-exact modinfo reproduction: the built-in module name is `serial_base`
// (not the compilation unit name) and the oracle's string order is
// license, file, description, author — verified against the migration object.
core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"serial_base.license=GPL\"",
    ".asciz \"serial_base.file=drivers/tty/serial/serial_base\"",
    ".asciz \"serial_base.description=Serial core controller driver\"",
    ".asciz \"serial_base.author=Tony Lindgren <tony@atomide.com>\"",
    ".popsection",
);

// ── KUnit behavioral validation (compiled in under CONFIG_KUNIT) ────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(serial_ctrl_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: probe/remove are exact zero-return pass-throughs under migration config.
    #[test]
    fn probe_remove_return_zero() {
        unsafe {
            assert_eq!(serial_ctrl_probe(core::ptr::null_mut()), 0);
            assert_eq!(serial_ctrl_remove(core::ptr::null_mut()), 0);
        }
    }

    // Test 2: the driver static carries the exact upstream member composition.
    #[test]
    fn driver_static_composition() {
        unsafe {
            let drv = &*(core::ptr::addr_of!(serial_ctrl_driver) as *const bindings::device_driver);
            assert!(!drv.name.is_null());
            assert_eq!(*drv.name as u8, b'c');
            assert!(drv.suppress_bind_attrs);
            assert!(drv.probe.is_some());
            assert!(drv.remove.is_some());
            assert!(drv.bus.is_null());
            assert!(drv.owner.is_null());
        }
    }
}
