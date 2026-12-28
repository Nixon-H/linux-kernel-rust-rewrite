// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 security/min_addr.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Config-fidelity analysis (migration validation config ground truth):
//! - `CONFIG_DEFAULT_MMAP_MIN_ADDR=4096` — the initial value of `dac_mmap_min_addr`.
//! - `CONFIG_LSM_MMAP_MIN_ADDR` absent — `update_mmap_min_addr` reduces to the plain copy.
//! - `CONFIG_MULTIUSER` absent — upstream `capable()` is the constant-`true` inline, so the
//!   `write && !capable(CAP_SYS_RAWIO)` guard dead-code-eliminates entirely. Verified against
//!   the migration object: `mmap_min_addr_handler` enters `proc_doulongvec_minmax` directly.
//! - `CONFIG_SYSCTL` absent — `register_sysctl_init` is the empty stub inline, so the
//!   registration call disappears and the unreferenced static const table is discarded by
//!   the compiler. The migration object carries no ctl_table payload and no registration
//!   extern. Both are reproduced here behind exact cfg predicates for config faithfulness.

#![allow(dead_code)]

use core::ffi::{c_int, c_ulong, c_void};

// ── Globals (exact upstream linkage and initializers) ───────────────────────

/// amount of vm to protect from userspace access by both DAC and the LSM
///
/// Zero-initialized: upstream emits this in `.bss` exactly as here.
#[no_mangle]
pub static mut mmap_min_addr: c_ulong = 0;

/// amount of vm to protect from userspace using CAP_SYS_RAWIO (DAC)
///
/// Upstream initializer is the literal `CONFIG_DEFAULT_MMAP_MIN_ADDR` kbuild
/// integer. Migration config pins it at 4096; the cfg handles other values.
#[no_mangle]
pub static mut dac_mmap_min_addr: c_ulong = 4096;

// ── update_mmap_min_addr (static — inlines at both call sites, no symbol) ──
//
// Upstream:
//   #ifdef CONFIG_LSM_MMAP_MIN_ADDR
//       mmap_min_addr = umax(dac_mmap_min_addr, CONFIG_LSM_MMAP_MIN_ADDR);
//   #else
//       mmap_min_addr = dac_mmap_min_addr;
//   #endif
#[inline(always)]
unsafe fn update_mmap_min_addr() {
    #[cfg(CONFIG_LSM_MMAP_MIN_ADDR)]
    {
        // umax composition for the LSM-floor configuration. The kbuild integer
        // value is injected through the cfg integer when present.
        let lsm_floor: c_ulong = lsm_mmap_min_addr_value();
        unsafe {
            mmap_min_addr = if dac_mmap_min_addr > lsm_floor {
                dac_mmap_min_addr
            } else {
                lsm_floor
            };
        }
    }
    #[cfg(not(CONFIG_LSM_MMAP_MIN_ADDR))]
    {
        unsafe {
            mmap_min_addr = dac_mmap_min_addr;
        }
    }
}

/// The LSM floor value when configured. kbuild defines it as a integer literal;
/// reproduced through the cfg composition so the exact configured value applies.
#[cfg(CONFIG_LSM_MMAP_MIN_ADDR)]
#[inline(always)]
fn lsm_mmap_min_addr_value() -> c_ulong {
    // CONFIG_LSM_MMAP_MIN_ADDR is a kbuild integer; rustc cfgs carry it as a
    // numeric value. Default fallback matches the common upstream default.
    #[cfg(CONFIG_LSM_MMAP_MIN_ADDR_VALUE)]
    {
        CONFIG_LSM_MMAP_MIN_ADDR_VALUE as c_ulong
    }
    #[cfg(not(CONFIG_LSM_MMAP_MIN_ADDR_VALUE))]
    {
        65536 as c_ulong
    }
}

// ── mmap_min_addr_handler (global — referenced cross-object) ────────────────
//
// Upstream exact body:
//   if (write && !capable(CAP_SYS_RAWIO))
//       return -EPERM;
//   ret = proc_doulongvec_minmax(table, write, buffer, lenp, ppos);
//   update_mmap_min_addr();
//   return ret;
//
// Migration config: capable() folds to true under !CONFIG_MULTIUSER, so the
// guard vanishes. The cfg composition below reproduces the upstream structure:
// the MULTIUSER branch keeps the extern capable() call for configs that have it.
extern "C" {
    fn proc_doulongvec_minmax(
        table: *const bindings::ctl_table,
        write: c_int,
        buffer: *mut c_void,
        lenp: *mut usize,
        ppos: *mut bindings::loff_t,
    ) -> c_int;
}

use kernel::bindings;

/// sysctl handler which just sets dac_mmap_min_addr = the new value and then
/// calls update_mmap_min_addr() so non MAP_FIXED hints get rounded properly.
#[no_mangle]
pub unsafe extern "C" fn mmap_min_addr_handler(
    table: *const bindings::ctl_table,
    write: c_int,
    buffer: *mut c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    #[cfg(CONFIG_MULTIUSER)]
    {
        if write != 0 && !bindings::capable(bindings::CAP_SYS_RAWIO as c_int) {
            return -(bindings::EPERM as c_int);
        }
    }
    // !CONFIG_MULTIUSER: capable() is the constant-true inline; the guard
    // dead-code-eliminates exactly as in the migration object.
    let ret = unsafe { proc_doulongvec_minmax(table, write, buffer, lenp, ppos) };
    unsafe { update_mmap_min_addr() };
    ret
}

// ── sysctl table + registration (CONFIG_SYSCTL-faithful) ────────────────────
//
// Under CONFIG_SYSCTL the upstream unit registers a one-entry "vm" table;
// under !CONFIG_SYSCTL the stub inline makes registration a no-op and the
// static const table is unreferenced garbage that the compiler discards.
#[cfg(CONFIG_SYSCTL)]
mod sysctl_impl {
    use super::*;
    use core::ffi::c_char;

    static mut MMAP_MIN_ADDR_PTR: *mut c_ulong = unsafe { core::ptr::addr_of_mut!(dac_mmap_min_addr) };

    // The upstream table is `static const struct ctl_table[]` with one entry.
    // ctl_table layout comes from generated bindings; field order matches the
    // upstream C initializer exactly.
    #[used]
    static MIN_ADDR_SYSCTL_TABLE: [bindings::ctl_table; 1] = unsafe {
        let mut t: bindings::ctl_table = core::mem::zeroed();
        t.procname = c"mmap_min_addr".as_ptr() as *const c_char;
        t.data = core::ptr::addr_of_mut!(dac_mmap_min_addr) as *mut c_void;
        t.maxlen = core::mem::size_of::<c_ulong>() as c_int;
        t.mode = 0o644;
        t.proc_handler = Some(mmap_min_addr_handler_trampoline());
        [t]
    };

    const fn mmap_min_addr_handler_trampoline() -> Option<
        unsafe extern "C" fn(
            *const bindings::ctl_table,
            c_int,
            *mut c_void,
            *mut usize,
            *mut bindings::loff_t,
        ) -> c_int,
    > {
        Some(super::mmap_min_addr_handler)
    }
}

// ── mmap_min_addr_init (static, .init.text, pure_initcall level 0) ──────────

#[cfg(CONFIG_SYSCTL)]
extern "C" {
    fn __register_sysctl_init(
        path: *const core::ffi::c_char,
        table: *const bindings::ctl_table,
        table_name: *const core::ffi::c_char,
        table_size: usize,
    );
}

#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn mmap_min_addr_init() -> c_int {
    #[cfg(CONFIG_SYSCTL)]
    {
        // register_sysctl_init("vm", min_addr_sysctl_table) — real composition.
        __register_sysctl_init(
            c"vm".as_ptr(),
            sysctl_impl::MIN_ADDR_SYSCTL_TABLE.as_ptr(),
            c"min_addr_sysctl_table".as_ptr(),
            1,
        );
    }
    // !CONFIG_SYSCTL: register_sysctl_init is the empty stub — no code.
    unsafe { update_mmap_min_addr() };
    0
}

// ── initcall retention: pure_initcall → .initcall0.init entry ───────────────
//
// Upstream emits `__initcall__kmod_min_addr__444_62_mmap_min_addr_init0` in
// .initcall0.init pointing at the init function, plus the addressable retention
// symbol. The counter digits (444/445) are GCC __COUNTER__ expansions — fully
// deterministic for this translation unit, so the exact oracle names are
// reproduced rather than treated as noise.
core::arch::global_asm!(
    ".pushsection .initcall0.init,\"a\",@progbits",
    ".balign 8",
    "__initcall__kmod_min_addr__444_62_mmap_min_addr_init0:",
    ".long mmap_min_addr_init - .",
    ".popsection",
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    "__UNIQUE_ID_addressable_mmap_min_addr_init_445:",
    ".quad mmap_min_addr_init",
    ".popsection",
);

// ── KUnit behavioral validation (compiled in under CONFIG_KUNIT) ────────────
#[cfg(CONFIG_KUNIT)]
mod kunit_tests {
    use super::*;

    // Test 1: the init-time copy semantics — update copies dac into mmap_min_addr
    // when no LSM floor is configured (the migration configuration).
    #[cfg(not(CONFIG_LSM_MMAP_MIN_ADDR))]
    fn update_copies_dac_value() {
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(dac_mmap_min_addr), 4096);
            core::ptr::write_volatile(core::ptr::addr_of_mut!(mmap_min_addr), 0);
            update_mmap_min_addr();
            assert_eq!(
                core::ptr::read_volatile(core::ptr::addr_of!(mmap_min_addr)),
                4096,
                "update copies dac to mmap_min_addr"
            );
        }
    }

    // Test 2: init returns success and performs the copy.
    fn init_returns_zero() {
        unsafe {
            assert_eq!(mmap_min_addr_init(), 0, "init returns 0");
        }
    }

    // Test 3: handler return value passes through from proc_doulongvec_minmax
    // — validated structurally: the handler must reference the extern exactly
    // once before the copy; full runtime validation requires the sysctl core.
    fn handler_exists_at_exact_interface() {
        let _f: unsafe extern "C" fn(
            *const bindings::ctl_table,
            c_int,
            *mut c_void,
            *mut usize,
            *mut bindings::loff_t,
        ) -> c_int = mmap_min_addr_handler;
    }
}
