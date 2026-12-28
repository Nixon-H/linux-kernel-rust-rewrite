// SPDX-License-Identifier: GPL-2.0+
//! Genuine Rust port of Linux 7.3.7 `kernel/time/timecounter.c`.
//!
//! Composition notes (object-verified against the migration oracle):
//! - struct cyclecounter layout: read+0x0, mask+0x8, mult+0x10, shift+0x14.
//! - struct timecounter layout: cc+0x0, cycle_last+0x8, nsec+0x10, mask+0x18,
//!   frac+0x20 — all u64-width slots, no padding surprises.
//! - cyclecounter_cyc2ns is a header inline: (cycles*mult + *frac), store low
//!   masked bits back to *frac, return shifted — pure arithmetic, replicates
//!   exactly in Rust.
//! - timecounter_read_delta is an upstream static — oracle inlines it fully
//!   into timecounter_read (no local emission in this oracle).
//! - exports use the standard GPL export machinery composition.


use core::ffi::c_void;

// ── struct mirrors (object-verified offsets) ────────────────────────────────

// cyclecounter: read+0x0, mask+0x8, mult+0x10, shift+0x14.
const CC_MASK: usize = 0x08;
const CC_MULT: usize = 0x10;
const CC_SHIFT: usize = 0x14;

// timecounter: cc+0x0, cycle_last+0x8, nsec+0x10, mask+0x18, frac+0x20.
const TC_CC: usize = 0x00;
const TC_CYCLE_LAST: usize = 0x08;
const TC_NSEC: usize = 0x10;
const TC_MASK: usize = 0x18;
const TC_FRAC: usize = 0x20;

type CcReadFn = unsafe extern "C" fn(*mut c_void) -> u64;

/// cyclecounter_cyc2ns — exact header-inline replication.
///
/// ns = cycles*mult + *frac; *frac = ns & mask; return ns >> shift.
#[inline(always)]
unsafe fn cyclecounter_cyc2ns(cc: *const u8, cycles: u64, mask: u64, frac: *mut u64) -> u64 {
    let mult = unsafe { core::ptr::read(cc.add(CC_MULT) as *const u32) } as u64;
    let shift = unsafe { core::ptr::read(cc.add(CC_SHIFT) as *const u32) };
    let mut ns = cycles;
    ns = ns.wrapping_mul(mult).wrapping_add(unsafe { core::ptr::read(frac) });
    unsafe { core::ptr::write(frac, ns & mask) };
    ns >> shift
}

/// timecounter_read_delta — upstream static, oracle-inline composition.
#[inline(always)]
unsafe fn timecounter_read_delta(tc: *mut u8) -> u64 {
    let cc = unsafe { core::ptr::read(tc.add(TC_CC) as *const *mut u8) };
    let read_fn: CcReadFn = unsafe { core::mem::transmute(core::ptr::read(cc as *const usize)) };
    let cycle_last = unsafe { core::ptr::read(tc.add(TC_CYCLE_LAST) as *const u64) };
    let mask = unsafe { core::ptr::read(cc.add(CC_MASK) as *const u64) };

    let cycle_now = unsafe { read_fn(cc as *mut c_void) };
    let cycle_delta = cycle_now.wrapping_sub(cycle_last) & mask;

    let frac = unsafe { tc.add(TC_FRAC) as *mut u64 };
    let tc_mask = unsafe { core::ptr::read(tc.add(TC_MASK) as *const u64) };
    let ns_offset = unsafe { cyclecounter_cyc2ns(cc, cycle_delta, tc_mask, frac) };

    unsafe { core::ptr::write(tc.add(TC_CYCLE_LAST) as *mut u64, cycle_now) };
    ns_offset
}

/// timecounter_init — exact transcription.
///
/// tc->cc = cc; tc->cycle_last = cc->read(cc); tc->nsec = start_tstamp;
/// tc->mask = (1ULL << cc->shift) - 1; tc->frac = 0;
#[no_mangle]
pub unsafe extern "C" fn timecounter_init(tc: *mut u8, cc: *mut u8, start_tstamp: u64) {
    unsafe {
        core::ptr::write(tc.add(TC_CC) as *mut *mut u8, cc);
        let read_fn: CcReadFn = core::mem::transmute(core::ptr::read(cc as *const usize));
        let cycle_last = read_fn(cc as *mut c_void);
        core::ptr::write(tc.add(TC_CYCLE_LAST) as *mut u64, cycle_last);
        core::ptr::write(tc.add(TC_NSEC) as *mut u64, start_tstamp);
        let shift = core::ptr::read(cc.add(CC_SHIFT) as *const u32);
        core::ptr::write(tc.add(TC_MASK) as *mut u64, (1u64 << shift).wrapping_sub(1));
        core::ptr::write(tc.add(TC_FRAC) as *mut u64, 0);
    }
}

/// timecounter_read — exact transcription.
///
/// nsec = timecounter_read_delta(tc); nsec += tc->nsec; tc->nsec = nsec;
/// return nsec.
#[no_mangle]
pub unsafe extern "C" fn timecounter_read(tc: *mut u8) -> u64 {
    unsafe {
        let mut nsec = timecounter_read_delta(tc);
        let cur = core::ptr::read(tc.add(TC_NSEC) as *const u64);
        nsec = nsec.wrapping_add(cur);
        core::ptr::write(tc.add(TC_NSEC) as *mut u64, nsec);
        nsec
    }
}

// ── Export machinery — GPL export composition, oracle-exact ─────────────────
//
// Upstream EXPORT_SYMBOL_GPL(timecounter_init) / (timecounter_read) emit
// __export_symbol_<name> structures in .rodata plus the .discard.addressable
// sentinel entries. Mirror the exact composition used by sibling timekeeping
// units: validated pattern from kernel/time/* genuine ports.
core::arch::global_asm!(
    // exact oracle composition: .export_symbol section, one 16-byte entry per
    // export — "GPL\0" padded to 8 bytes then the function pointer. The export
    // NAME is carried by the host symbol itself in this config (no namespaces).
    ".pushsection .export_symbol,\"a\",@progbits",
    ".balign 8",
    "__export_symbol_timecounter_init:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad timecounter_init",
    "__export_symbol_timecounter_read:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad timecounter_read",
    ".popsection",
    // .discard.addressable: one 8-byte entry per export struct, oracle order:
    // read entry first (oracle relocation order truth).
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    "__UNIQUE_ID_addressable_timecounter_read_1:",
    ".quad __export_symbol_timecounter_read",
    "__UNIQUE_ID_addressable_timecounter_init_0:",
    ".quad __export_symbol_timecounter_init",
    ".popsection",
);
