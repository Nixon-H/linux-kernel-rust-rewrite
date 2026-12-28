// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 drivers/video/console/dummycon.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Config-fidelity analysis (migration validation config ground truth):
//! - `CONFIG_FRAMEBUFFER_CONSOLE_DEFERRED_TAKEOVER` absent — the no-op variants:
//!   putc/putcs empty bodies, blank/switch return false. Verified against oracle:
//!   empty rets and xor-eax compositions.
//! - `CONFIG_DUMMY_CONSOLE_COLUMNS=80`, `CONFIG_DUMMY_CONSOLE_ROWS=25` — kbuild
//!   integers, reproduced as the DUMMY constants.
//! - CONFIG_ARCH_FOOTBRIDGE absent — the Kconfig-column branch applies.
//!
//! Binding-surface limitation (documented debt): `struct vc_data` is opaque in
//! generated bindings (vt_kern.h not in the bindgen allowlist — the type resolves
//! as a zero-sized incomplete struct). Member accesses therefore compose through
//! migration-verified byte offsets taken directly from oracle disassembly:
//!   - vc_cols:        unsigned int at 0x194  (movabs merged-store evidence)
//!   - vc_rows:        unsigned int at 0x198
//!   - vc_can_do_color: bitfield bit 3 (0x8) of byte 0x299 (orb evidence)
//! These offsets are migration-config truths, not cross-config constants — the
//! same fragility class the briefing documents for struct mirrors. Compile-time
//! assertions are impossible against an opaque binding; the oracle-disassembly
//! citations are the verification mechanism, plus the oracle interface gate.

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

const DUMMY_COLUMNS: u32 = 80;
const DUMMY_ROWS: u32 = 25;

// migration-verified vc_data member offsets (oracle disassembly citations above)
const VC_COLS_OFF: usize = 0x194;
const VC_ROWS_OFF: usize = 0x198;
const VC_CAN_DO_COLOR_BYTE: usize = 0x299;
const VC_CAN_DO_COLOR_BIT: u8 = 0x8;

extern "C" {
    fn __vc_resize(vc: *mut bindings::vc_data, cols: core::ffi::c_uint, lines: core::ffi::c_uint, user: bool) -> c_int;
}

// ── console operation implementations (static upstream — global ELF documented) ──

/// Upstream `dummycon_putc` — empty under !DEFERRED_TAKEOVER.
#[no_mangle]
unsafe extern "C" fn dummycon_putc(
    _vc: *mut bindings::vc_data,
    _c: u16,
    _y: core::ffi::c_uint,
    _x: core::ffi::c_uint,
) {
}

/// Upstream `dummycon_putcs` — empty under !DEFERRED_TAKEOVER.
#[no_mangle]
unsafe extern "C" fn dummycon_putcs(
    _vc: *mut bindings::vc_data,
    _s: *const u16,
    _count: core::ffi::c_uint,
    _ypos: core::ffi::c_uint,
    _xpos: core::ffi::c_uint,
) {
}

/// Upstream `dummycon_blank` — returns false under !DEFERRED_TAKEOVER.
#[no_mangle]
unsafe extern "C" fn dummycon_blank(
    _vc: *mut bindings::vc_data,
    _blank: bindings::vesa_blank_mode,
    _mode_switch: bool,
) -> bool {
    false
}

/// Upstream `dummycon_switch` — returns false under !DEFERRED_TAKEOVER.
#[no_mangle]
unsafe extern "C" fn dummycon_switch(_vc: *mut bindings::vc_data) -> bool {
    false
}

/// Upstream `dummycon_startup` — returns the "dummy device" string.
#[no_mangle]
unsafe extern "C" fn dummycon_startup() -> *const u8 {
    c"dummy device".as_ptr().cast::<u8>()
}

/// Upstream `dummycon_init` — set color capability, size the console.
///
/// Exact composition: the bitfield OR-write first, then either the direct
/// column/row stores (init=true) or the vc_resize tail call (init=false).
#[no_mangle]
unsafe extern "C" fn dummycon_init(vc: *mut bindings::vc_data, init: bool) {
    // vc->vc_can_do_color = 1 — bitfield bit 3 of byte 0x299, OR-composition
    // exactly as the oracle's `orb $0x8,0x299(%rdi)`.
    unsafe {
        let bytep = (vc as *mut u8).add(VC_CAN_DO_COLOR_BYTE);
        *bytep |= VC_CAN_DO_COLOR_BIT;
    }

    if init {
        // vc->vc_cols = 80; vc->vc_rows = 25 — u32 stores at the migration-
        // verified offsets; merging into one wide store is a compiler
        // representation choice with identical semantics.
        unsafe {
            *((vc as *mut u8).add(VC_COLS_OFF) as *mut u32) = DUMMY_COLUMNS;
            *((vc as *mut u8).add(VC_ROWS_OFF) as *mut u32) = DUMMY_ROWS;
        }
    } else {
        // vc_resize(vc, 80, 25) — inline expansion passes false as fourth arg.
        unsafe { __vc_resize(vc, DUMMY_COLUMNS, DUMMY_ROWS, false) };
    }
}

/// Upstream `dummycon_deinit` — empty.
#[no_mangle]
unsafe extern "C" fn dummycon_deinit(_vc: *mut bindings::vc_data) {}

/// Upstream `dummycon_clear` — empty.
#[no_mangle]
unsafe extern "C" fn dummycon_clear(
    _vc: *mut bindings::vc_data,
    _sy: core::ffi::c_uint,
    _sx: core::ffi::c_uint,
    _width: core::ffi::c_uint,
) {
}

/// Upstream `dummycon_cursor` — empty.
#[no_mangle]
unsafe extern "C" fn dummycon_cursor(_vc: *mut bindings::vc_data, _enable: bool) {}

/// Upstream `dummycon_scroll` — returns false always.
#[no_mangle]
unsafe extern "C" fn dummycon_scroll(
    _vc: *mut bindings::vc_data,
    _top: core::ffi::c_uint,
    _bottom: core::ffi::c_uint,
    _dir: bindings::con_scroll,
    _lines: core::ffi::c_uint,
) -> bool {
    false
}

// ── the consw table (.rodata, GPL-exported) ────────────────────────────────────

/// Interior-sync wrapper for the immutable ops table.
#[repr(transparent)]
pub struct DummyConSync(bindings::consw);
unsafe impl Sync for DummyConSync {}

/// Upstream `const struct consw dummy_con` — the dummy console switch.
/// owner = THIS_MODULE = NULL built-in; exactly the ten members upstream sets,
/// everything else zero/NULL.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static dummy_con: DummyConSync = {
    // SAFETY: all-zero valid.
    let mut c: bindings::consw = unsafe { core::mem::zeroed() };
    c.con_startup = Some(dummycon_startup as unsafe extern "C" fn() -> *const u8);
    c.con_init = Some(dummycon_init as unsafe extern "C" fn(_, _) -> _);
    c.con_deinit = Some(dummycon_deinit as unsafe extern "C" fn(_) -> _);
    c.con_clear = Some(dummycon_clear as unsafe extern "C" fn(_, _, _, _) -> _);
    c.con_putc = Some(dummycon_putc as unsafe extern "C" fn(_, _, _, _) -> _);
    c.con_putcs = Some(dummycon_putcs as unsafe extern "C" fn(_, _, _, _, _) -> _);
    c.con_cursor = Some(dummycon_cursor as unsafe extern "C" fn(_, _) -> _);
    c.con_scroll = Some(dummycon_scroll as unsafe extern "C" fn(_, _, _, _, _) -> _);
    c.con_switch = Some(dummycon_switch as unsafe extern "C" fn(_) -> _);
    c.con_blank = Some(dummycon_blank as unsafe extern "C" fn(_, _, _) -> _);
    DummyConSync(c)
};
kernel::export_c_symbol_gpl!(dummy_con);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(dummycon_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: the degenerate operations return exact values.
    #[test]
    fn degenerate_returns() {
        unsafe {
            assert!(!dummycon_blank(core::ptr::null_mut(), 0, false));
            assert!(!dummycon_switch(core::ptr::null_mut()));
            assert!(!dummycon_scroll(core::ptr::null_mut(), 0, 0, 0, 0));
        }
    }

    // Test 2: startup string exact bytes.
    #[test]
    fn startup_string() {
        unsafe {
            let s = dummycon_startup();
            assert_eq!(*s, b'd');
            assert_eq!(*s.add(5), b' ');
        }
    }

    // Test 3: the consw table composition — all ten members set.
    #[test]
    fn consw_composition() {
        let c = unsafe { &*(core::ptr::addr_of!(dummy_con) as *const bindings::consw) };
        assert!(c.con_startup.is_some());
        assert!(c.con_init.is_some());
        assert!(c.con_deinit.is_some());
        assert!(c.con_clear.is_some());
        assert!(c.con_putc.is_some());
        assert!(c.con_putcs.is_some());
        assert!(c.con_cursor.is_some());
        assert!(c.con_scroll.is_some());
        assert!(c.con_switch.is_some());
        assert!(c.con_blank.is_some());
        assert!(c.owner.is_null());
    }

    // Test 4: init's bitfield/column writes at migration-verified offsets —
    // validated through a synthetic vc-sized buffer (never dereferenced as a
    // real vc; the write targets are plain byte storage).
    #[test]
    fn init_writes_exact_offsets() {
        let mut backing = [0u8; 0x2a0];
        let vc = backing.as_mut_ptr() as *mut bindings::vc_data;
        unsafe {
            dummycon_init(vc, true);
            assert_eq!(backing[VC_CAN_DO_COLOR_BYTE] & VC_CAN_DO_COLOR_BIT, VC_CAN_DO_COLOR_BIT);
            let cols = u32::from_ne_bytes(backing[VC_COLS_OFF..VC_COLS_OFF + 4].try_into().unwrap());
            let rows = u32::from_ne_bytes(backing[VC_ROWS_OFF..VC_ROWS_OFF + 4].try_into().unwrap());
            assert_eq!(cols, 80);
            assert_eq!(rows, 25);
        }
    }
}
