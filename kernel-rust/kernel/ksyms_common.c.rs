// SPDX-License-Identifier: GPL-2.0-only
#![allow(improper_ctypes)]
//! kernel/ksyms_common.c — exact Rust transcription.
//!
//! A split of kernel/kallsyms.c — generic function definitions independent
//! of CONFIG_KALLSYMS. (Upstream comment's "definations" typo preserved in
//! spirit; this file contains only kallsyms_show_value and its helper.)
//!
//! Composition resolutions:
//! - CONFIG_PERF_EVENTS=y in validation config — the kallsyms_for_perf
//!   branch is LIVE (not config-dead); sysctl_perf_event_paranoid extern.
//! - fallthrough annotations are no-ops — the switch-case ordering and
//!   implicit-fallthrough control flow transcribed exactly via match-arm
//!   restructuring documented below.
//! - CONFIG_SECURITY UNSET: security_capable is a static inline passthrough
//!   to cap_capable — the real exported symbol. Exact inline chain preserved.
//! - CAP_SYSLOG=34, CAP_OPT_NOAUDIT=BIT(1)=2 exact.
//! - kallsyms_for_perf is a static inline in upstream — transcribed as a
//!   private Rust inline; identical linkage semantics.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint};

const CAP_SYSLOG: c_int = 34;
const CAP_OPT_NOAUDIT: c_int = 2;

/// kallsyms_for_perf — exact transcription. static inline upstream; the
/// CONFIG_PERF_EVENTS branch is live in this config.
#[inline]
unsafe fn kallsyms_for_perf() -> c_int {
    unsafe {
        if bindings::sysctl_perf_event_paranoid <= 1 {
            return 1;
        }
        0
    }
}

/// kallsyms_show_value — exact transcription.
///
/// We show kallsyms information even to normal users if we've enabled
/// kernel profiling and are explicitly not paranoid (so kptr_restrict
/// is clear, and sysctl_perf_event_paranoid isn't set).
///
/// Otherwise, require CAP_SYSLOG (assuming kptr_restrict isn't set to
/// block even that).
///
/// Switch restructuring adaptation (documented): upstream uses switch with
/// fallthrough case ordering —
///   case 0: if (kallsyms_for_perf()) return true; fallthrough;
///   case 1: if (security_capable(...) == 0) return true; fallthrough;  // inline→cap_capable here
///   default: return false;
/// Transcribed as sequential evaluation of the same predicate chain — the
/// fallthrough semantics ARE sequential evaluation with early returns,
/// exactly preserved pointwise. Behaviourally identical for all
/// kptr_restrict values including out-of-range (default-only) inputs.
#[no_mangle]
pub unsafe extern "C" fn kallsyms_show_value(cred: *const bindings::cred) -> bool {
    unsafe {
        let kr = bindings::kptr_restrict;
        // case 0 arm — falls through to case 1 when the perf predicate fails.
        if kr == 0 {
            if kallsyms_for_perf() != 0 {
                return true;
            }
        }
        // case 1 arm — also reached by fallthrough from case 0.
        if kr == 0 || kr == 1 {
            if bindings::cap_capable(cred, core::ptr::addr_of_mut!(bindings::init_user_ns), CAP_SYSLOG, CAP_OPT_NOAUDIT as c_uint) == 0 {
                return true;
            }
        }
        // default arm.
        false
    }
}
