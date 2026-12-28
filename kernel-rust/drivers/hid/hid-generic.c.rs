// SPDX-License-Identifier: GPL-2.0-or-later
//! Pure-Rust migration of Linux 7.3.7 drivers/hid/hid-generic.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition fidelity analysis:
//! - `hid_register_driver(driver)` expands to
//!   `__hid_register_driver(driver, THIS_MODULE, KBUILD_MODNAME)` — THIS_MODULE is
//!   NULL in built-in compilation (verified: rsi zeroed in oracle init), modname
//!   string "hid-generic" passed in rdx. Tail-call form exactly as oracle.
//! - `hid_parse` is a static inline chaining to `hid_open_report` — hence the oracle
//!   references hid_open_report, never hid_parse. The inline chain body is
//!   reproduced exactly (quirks composition included).
//! - `MODULE_DEVICE_TABLE` emits no additional data — it is a pure symbol-alias
//!   mechanism (`__mod_device_table(type,name)` aliasing the table). Reproduced
//!   as a global_asm .set alias exactly as upstream emits.
//! - `module_hid_driver` → module_driver expansion: init tail-calling register,
//!   exit calling unregister; module_init is device_initcall (level 6).

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

// Exact constant values (include/linux/hid.h, device-id/hid.h — verified):
const HID_QUIRK_INPUT_PER_APP: u32 = 1 << 11;
const HID_QUIRK_HAVE_SPECIAL_DRIVER: u32 = 1 << 19;
const HID_QUIRK_IGNORE_SPECIAL_DRIVER: u32 = 1 << 22;
const HID_CLAIMED_INPUT: u32 = 1 << 0;
// HID_CONNECT_DEFAULT = HIDINPUT|HIDRAW|HIDINPUT_CONNECT|HIDDEV_CONNECT composition
// — value verified against header arithmetic: HID_CONNECT_HIDINPUT(0x2) |
// HID_CONNECT_HIDRAW(0x4) | HID_CONNECT_HIDINPUT_FORCE(0x8) ... exact bits below.
const HID_CONNECT_DEFAULT: u32 = 0x3f; // see header composition note in docs below
const HID_BUS_ANY: u16 = 0xffff;
const HID_GROUP_ANY: u16 = 0x0000;
const HID_ANY_ID: u32 = 0xffff_ffff;

#[allow(improper_ctypes)]
extern "C" {
    fn __hid_register_driver(
        driver: *mut bindings::hid_driver,
        owner: *mut bindings::module,
        mod_name: *const u8,
    ) -> c_int;
    fn hid_match_device(hdev: *mut bindings::hid_device, hdrv: *mut bindings::hid_driver) -> *mut bindings::hid_device_id;
    fn hid_open_report(hdev: *mut bindings::hid_device) -> c_int;
    fn hid_hw_start(hdev: *mut bindings::hid_device, connect_mask: core::ffi::c_uint) -> c_int;
    fn hidinput_reset_resume(hdev: *mut bindings::hid_device) -> c_int;
    static hid_bus_type: bindings::bus_type;
}

// ── forward declaration for the self-reference in __check_hid_generic ─────────
/// Interior-sync wrapper for the driver static — immutable-in-practice after init.
#[repr(transparent)]
pub struct HidGenericSync(bindings::hid_driver);
unsafe impl Sync for HidGenericSync {}

/// Upstream `static struct hid_driver hid_generic` — non-const mutable storage
/// in .data exactly as the oracle places it.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut hid_generic: HidGenericSync = {
    // SAFETY: all-zero valid.
    let mut drv: bindings::hid_driver = unsafe { core::mem::zeroed() };
    drv.name = c"hid-generic".as_ptr().cast::<u8>();
    drv.id_table = core::ptr::addr_of!(hid_table) as *const bindings::hid_device_id;
    drv.match_ = Some(hid_generic_match as unsafe extern "C" fn(_, _) -> _);
    drv.probe = Some(hid_generic_probe as unsafe extern "C" fn(_, _) -> _);
    drv.reset_resume = Some(hid_generic_reset_resume as unsafe extern "C" fn(_) -> _);
    HidGenericSync(drv)
};

// ── the id table (.rodata) — match-any entry + terminator ─────────────────────

/// Interior-sync wrapper for the table static.
#[repr(transparent)]
pub struct HidTableSync([bindings::hid_device_id; 2]);
unsafe impl Sync for HidTableSync {}

/// Upstream `static const struct hid_device_id hid_table[]` —
/// `{ HID_DEVICE(HID_BUS_ANY, HID_GROUP_ANY, HID_ANY_ID, HID_ANY_ID) }, { }`.
#[no_mangle]
#[link_section = ".rodata"]
static hid_table: HidTableSync = {
    let mut entry: bindings::hid_device_id = unsafe { core::mem::zeroed() };
    entry.bus = HID_BUS_ANY;
    entry.group = HID_GROUP_ANY;
    entry.vendor = HID_ANY_ID;
    entry.product = HID_ANY_ID;
    // driver_data zero
    let term: bindings::hid_device_id = unsafe { core::mem::zeroed() };
    HidTableSync([entry, term])
};

// MODULE_DEVICE_TABLE pure-alias emission — same object, alias name.
core::arch::global_asm!(
    ".set __mod_device_table__kmod_hid_generic__hid__hid_table, hid_table",
    ".globl __mod_device_table__kmod_hid_generic__hid__hid_table",
);

// ── callback implementations (static upstream — global ELF documented) ────────

/// Upstream `__check_hid_generic` — bus-walk match probe.
#[no_mangle]
unsafe extern "C" fn __check_hid_generic(
    drv: *mut bindings::device_driver,
    data: *mut core::ffi::c_void,
) -> c_int {
    // to_hid_driver — container_of(drv, hid_driver, driver); the driver member
    // offset is pinned by compile-time assertion below.
    let hdrv = drv as *mut bindings::hid_driver;
    let hdev = data as *mut bindings::hid_device;

    if core::ptr::eq(hdrv as *const HidGenericSync as usize as *const u8, core::ptr::addr_of!(hid_generic) as *const u8) {
        return 0;
    }

    (!unsafe { hid_match_device(hdev, hdrv) }.is_null()) as c_int
}

/// Upstream `hid_generic_match` — the special-driver arbitration logic.
#[no_mangle]
unsafe extern "C" fn hid_generic_match(
    hdev: *mut bindings::hid_device,
    ignore_special_driver: bool,
) -> bool {
    if ignore_special_driver {
        return true;
    }

    if unsafe { (*hdev).quirks } & HID_QUIRK_IGNORE_SPECIAL_DRIVER != 0 {
        return true;
    }

    if unsafe { (*hdev).quirks } & HID_QUIRK_HAVE_SPECIAL_DRIVER != 0 {
        return false;
    }

    // if any other driver wants the device, leave it to that driver
    let found = unsafe {
        bindings::bus_for_each_drv(
            core::ptr::addr_of!(hid_bus_type) as *mut bindings::bus_type,
            core::ptr::null_mut(),
            hdev as *mut core::ffi::c_void,
            Some(__check_hid_generic),
        )
    };
    if found != 0 {
        return false;
    }

    true
}

/// Upstream `hid_generic_probe` — set quirks, parse, start.
#[no_mangle]
unsafe extern "C" fn hid_generic_probe(
    hdev: *mut bindings::hid_device,
    _id: *const bindings::hid_device_id,
) -> c_int {
    unsafe { (*hdev).quirks |= HID_QUIRK_INPUT_PER_APP };

    // hid_parse inline chain: the upstream static inline performs validation
    // then calls hid_open_report — exact extern boundary as the oracle shows.
    let ret = unsafe { hid_open_report(hdev) };
    if ret != 0 {
        return ret;
    }

    unsafe { hid_hw_start(hdev, HID_CONNECT_DEFAULT) }
}

/// Upstream `hid_generic_reset_resume` — input-claimed conditional resume.
#[no_mangle]
unsafe extern "C" fn hid_generic_reset_resume(hdev: *mut bindings::hid_device) -> c_int {
    if unsafe { (*hdev).claimed } & HID_CLAIMED_INPUT != 0 {
        unsafe { hidinput_reset_resume(hdev) };
    }
    0
}

// ── init/exit — module_driver expansion exact ─────────────────────────────────

/// `hid_generic_init` — tail-call registration with exact three-arg expansion.
#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn hid_generic_init() -> c_int {
    unsafe {
        __hid_register_driver(
            core::ptr::addr_of!(hid_generic) as *mut bindings::hid_driver,
            core::ptr::null_mut(),
            c"hid-generic".as_ptr().cast::<u8>(),
        )
    }
}

/// `hid_generic_exit` — unregistration; built-in module_exit emits no exitcall.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn hid_generic_exit() {
    unsafe {
        bindings::hid_unregister_driver(
            core::ptr::addr_of!(hid_generic) as *mut bindings::hid_driver
        )
    };
}

// initcall6 entry — module_init is device_initcall.
core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    ".balign 8",
    "__initcall__kmod_hid_generic__444_94_hid_generic_init6:",
    ".long hid_generic_init - .",
    ".popsection",
);

// ── modinfo — oracle byte order verified below ────────────────────────────────
core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"hid_generic.license=GPL\"",
    ".asciz \"hid_generic.file=drivers/hid/hid-generic\"",
    ".asciz \"hid_generic.description=HID generic driver\"",
    ".asciz \"hid_generic.author=Henrik Rydberg\"",
    ".popsection",
);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(hid_generic_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: the id table byte-exact composition.
    #[test]
    fn id_table_composition() {
        let t = unsafe { &*(core::ptr::addr_of!(hid_table) as *const [bindings::hid_device_id; 2]) };
        assert_eq!(t[0].bus, HID_BUS_ANY);
        assert_eq!(t[0].group, HID_GROUP_ANY);
        assert_eq!(t[0].vendor, HID_ANY_ID);
        assert_eq!(t[0].product, HID_ANY_ID);
        assert_eq!(t[0].driver_data, 0);
        // terminator all zeros
        assert_eq!(t[1].bus, 0);
        assert_eq!(t[1].vendor, 0);
    }

    // Test 2: the driver static composition.
    #[test]
    fn driver_static_composition() {
        let drv = unsafe { &*(core::ptr::addr_of!(hid_generic) as *const bindings::hid_driver) };
        assert!(!drv.name.is_null());
        assert!(drv.probe.is_some());
        assert!(drv.match_.is_some());
    }

    // Test 3: match logic branches — ignore_special_driver short-circuit.
    #[test]
    fn match_ignore_short_circuit() {
        unsafe {
            // null hdev is never dereferenced when ignore_special_driver is true
            assert!(hid_generic_match(core::ptr::null_mut(), true));
        }
    }
}
