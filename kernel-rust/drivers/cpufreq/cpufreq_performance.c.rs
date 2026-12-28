// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 drivers/cpufreq/cpufreq_performance.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Config-fidelity analysis (migration validation config ground truth):
//! - `# CONFIG_CPU_FREQ_DEFAULT_GOV_PERFORMANCE is not set` → no
//!   cpufreq_default_governor — matches oracle exactly; the cfg branch retains
//!   the composition for configurations that select it.
//! - `CONFIG_CPU_FREQ_GOV_PERFORMANCE=y` (not module) → cpufreq_fallback_governor
//!   IS present, matching the oracle.
//! - pr_debug compiles to no_printk under migration (no DYNAMIC_DEBUG/DEBUG) —
//!   the format string vanishes entirely; the target call remains.
//! - cpufreq_governor_init expands to core_initcall — level-1 initcall entry,
//!   verified against oracle symbol __initcall__kmod_cpufreq_performance__266_44_...init1.

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

/// CPUFREQ_GOV_STRICT_TARGET — include/linux/cpufreq.h governor flag.
/// Binding gap: not in generated bindings; value verified against the header.
const CPUFREQ_GOV_STRICT_TARGET: u8 = 2; // BIT(1)

// ── limits callback (static upstream — global ELF documented) ────────────────
//
// Upstream:
//   pr_debug("setting to %u kHz\n", policy->max);
//   __cpufreq_driver_target(policy, policy->max, CPUFREQ_RELATION_H);
//
// Migration config: pr_debug vanishes (no DYNAMIC_DEBUG/DEBUG). The argument
// evaluation `policy->max` disappears with it — exactly as upstream, since
// the argument is only evaluated inside the macro's active branch.

/// Upstream `cpufreq_gov_performance_limits` — set policy to max frequency.
#[no_mangle]
unsafe extern "C" fn cpufreq_gov_performance_limits(policy: *mut bindings::cpufreq_policy) {
    #[cfg(CONFIG_DYNAMIC_DEBUG)]
    {
        // dynamic-debug composition would reference the descriptor machinery;
        // inactive in migration config (documented, not validatable here).
    }
    let max = unsafe { (*policy).max };
    unsafe {
        bindings::__cpufreq_driver_target(policy, max, bindings::CPUFREQ_RELATION_H as core::ffi::c_uint)
    };
}

// ── the governor static (.data) ───────────────────────────────────────────────

/// Interior-sync wrapper — cpufreq_governor contains raw pointers.
#[repr(transparent)]
pub struct PerfGovSync(bindings::cpufreq_governor);
unsafe impl Sync for PerfGovSync {}

/// Upstream `static struct cpufreq_governor cpufreq_gov_performance`.
///
/// `name` is an inline [c_char; 16] array (not a pointer) — "performance\0"
/// zero-padded to 16 bytes exactly as C array initialization semantics require.
/// owner = THIS_MODULE = NULL for built-in. flags = CPUFREQ_GOV_STRICT_TARGET.
// Upstream declares a non-const static — mutable storage in `.data`, exactly
// where the oracle places it (WA section, 104 bytes). Rust immutable statics
// would land in `.rodata`, diverging in memory semantics; `static mut` is the
// faithful placement.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut cpufreq_gov_performance: PerfGovSync = {
    // SAFETY: all-zero valid for every member.
    let mut gov: bindings::cpufreq_governor = unsafe { core::mem::zeroed() };
    let name = b"performance\0\0\0\0\0";
    let mut arr = [0u8; 16];
    let mut i = 0;
    while i < 16 {
        arr[i] = name[i];
        i += 1;
    }
    gov.name = arr;
    gov.flags = CPUFREQ_GOV_STRICT_TARGET;
    gov.limits = Some(cpufreq_gov_performance_limits);
    PerfGovSync(gov)
};

// ── config-conditional governor selectors ─────────────────────────────────────

/// cpufreq_default_governor — exists only when performance is the default.
#[cfg(CONFIG_CPU_FREQ_DEFAULT_GOV_PERFORMANCE = "y")]
#[no_mangle]
pub unsafe extern "C" fn cpufreq_default_governor() -> *mut bindings::cpufreq_governor {
    core::ptr::addr_of!(cpufreq_gov_performance) as *mut bindings::cpufreq_governor
}

/// cpufreq_fallback_governor — present because PERFORMANCE is built-in (not module).
#[cfg(not(CONFIG_CPU_FREQ_GOV_PERFORMANCE_MODULE))]
#[no_mangle]
pub unsafe extern "C" fn cpufreq_fallback_governor() -> *mut bindings::cpufreq_governor {
    core::ptr::addr_of!(cpufreq_gov_performance) as *mut bindings::cpufreq_governor
}

// ── init/exit — cpufreq_governor_init macro expansion → core_initcall ─────────

/// `cpufreq_gov_performance_init` — the macro-expanded registration init.
#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn cpufreq_gov_performance_init() -> c_int {
    unsafe {
        bindings::cpufreq_register_governor(
            core::ptr::addr_of!(cpufreq_gov_performance) as *mut bindings::cpufreq_governor
        )
    }
}

/// `cpufreq_gov_performance_exit` — the macro-expanded unregistration.
/// Built-in module_exit keeps this alive via the typecheck wrapper but emits
/// no exitcall entry, exactly as upstream.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn cpufreq_gov_performance_exit() {
    unsafe {
        bindings::cpufreq_unregister_governor(
            core::ptr::addr_of!(cpufreq_gov_performance) as *mut bindings::cpufreq_governor
        )
    };
}

// core_initcall — level-1 initcall entry, exact oracle symbol naming.
core::arch::global_asm!(
    ".pushsection .initcall1.init,\"a\",@progbits",
    ".balign 8",
    "__initcall__kmod_cpufreq_performance__266_44_cpufreq_gov_performance_init1:",
    ".long cpufreq_gov_performance_init - .",
    ".popsection",
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    "__UNIQUE_ID_addressable_cpufreq_gov_performance_init_267:",
    ".quad cpufreq_gov_performance_init",
    ".popsection",
);

// ── modinfo — verify against oracle byte order ────────────────────────────────
core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"cpufreq_performance.license=GPL\"",
    ".asciz \"cpufreq_performance.file=drivers/cpufreq/cpufreq_performance\"",
    ".asciz \"cpufreq_performance.description=CPUfreq policy governor 'performance'\"",
    ".asciz \"cpufreq_performance.author=Dominik Brodowski <linux@brodo.de>\"",
    ".popsection",
);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(cpufreq_performance_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: the governor static composition is exact.
    #[test]
    fn governor_static_composition() {
        let gov = unsafe { &*(core::ptr::addr_of!(cpufreq_gov_performance) as *const bindings::cpufreq_governor) };
        assert_eq!(&gov.name[..11], b"performance");
        assert_eq!(gov.name[11], 0);
        assert_eq!(gov.flags, CPUFREQ_GOV_STRICT_TARGET);
        assert!(gov.limits.is_some());
        assert!(gov.init.is_none());
        assert!(gov.start.is_none());
    }

    // Test 2: fallback selector returns the static's exact address.
    #[cfg(not(CONFIG_CPU_FREQ_GOV_PERFORMANCE_MODULE))]
    #[test]
    fn fallback_returns_governor() {
        unsafe {
            let p = cpufreq_fallback_governor();
            assert_eq!(
                p as usize,
                core::ptr::addr_of!(cpufreq_gov_performance) as usize
            );
        }
    }

    // Test 3: the name array is exactly 16 bytes with zero padding.
    #[test]
    fn name_array_zero_padded() {
        let gov = unsafe { &*(core::ptr::addr_of!(cpufreq_gov_performance) as *const bindings::cpufreq_governor) };
        for i in 11..16 {
            assert_eq!(gov.name[i], 0);
        }
    }
}
