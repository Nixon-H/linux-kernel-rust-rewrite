// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/vsyscall.c`.
//!
//! Configuration: x86-64, `CONFIG_GENERIC_VDSO_OVERFLOW_PROTECT=y`,
//! `CONFIG_POSIX_AUX_CLOCKS` absent, `CONFIG_HIGH_RES_TIMERS=n` (so
//! `hrtimer_resolution` is the constant 4,000,000).  The x86 architecture
//! hooks `__arch_update_vdso_clock()` and `__arch_sync_vdso_time_data()` are
//! empty in this configuration.  Timekeeper/clocksource/vvar offsets below are
//! object-verified against pristine `kernel/time/vsyscall.o`.

#![allow(dead_code)]
#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

const NSEC_PER_SEC: u64 = 1_000_000_000;
const HRTIMER_RES_LOW_RES: u32 = 4_000_000;
const VDSO_BASES: usize = 12;
const CS_HRES_COARSE: usize = 0;
const CS_RAW: usize = 1;
const MAX_AUX_CLOCKS: usize = 8;
const CLOCK_REALTIME: usize = 0;
const CLOCK_MONOTONIC: usize = 1;
const CLOCK_MONOTONIC_RAW: usize = 4;
const CLOCK_REALTIME_COARSE: usize = 5;
const CLOCK_MONOTONIC_COARSE: usize = 6;
const CLOCK_BOOTTIME: usize = 7;
const CLOCK_TAI: usize = 11;
const VDSO_CLOCKMODE_NONE: c_int = 0;
const TIMEKEEPER_AUX_FIRST: c_uint = 1;
const VDSO_BASE_AUX: usize = 0;

/// Exact prefix of `struct clocksource` used by this translation unit.
#[repr(C)]
pub struct Clocksource {
    read: usize,
    mask: u64,
    mult: u32,
    shift: u32,
    max_idle_ns: u64,
    maxadj: u32,
    max_cycles: u64,
    max_raw_delta: u64,
    name: usize,
    list: [usize; 2],
    freq_khz: u32,
    rating: c_int,
    id: c_uint,
    vdso_clock_mode: c_int,
}

const _: () = assert!(core::mem::offset_of!(Clocksource, max_cycles) == 0x28);
const _: () = assert!(core::mem::offset_of!(Clocksource, vdso_clock_mode) == 0x5c);

/// Exact `struct tk_read_base` layout (56 bytes).
#[repr(C)]
pub struct TkReadBase {
    clock: *mut Clocksource,
    mask: u64,
    cycle_last: u64,
    mult: u32,
    shift: u32,
    xtime_nsec: u64,
    base: i64,
    base_real: u64,
}

const _: () = assert!(core::mem::offset_of!(TkReadBase, xtime_nsec) == 0x20);
const _: () = assert!(core::mem::size_of::<TkReadBase>() == 0x38);

#[repr(C)]
pub struct Timespec64 {
    tv_sec: i64,
    tv_nsec: c_long,
}

/// Exact `struct timekeeper` layout for the members consumed here.
#[repr(C)]
pub struct Timekeeper {
    tkr_mono: TkReadBase,
    xtime_sec: u64,
    ktime_sec: c_ulong,
    wall_to_monotonic: Timespec64,
    offs_real: i64,
    offs_boot: i64,
    offs_tai_or_aux: i64,
    coarse_nsec: u32,
    id: c_uint,
    tkr_raw: TkReadBase,
    raw_sec: u64,
    cs_id: c_uint,
    cs_ns_to_cyc_mult: u32,
    cs_ns_to_cyc_shift: u32,
    cs_ns_to_cyc_maxns: u64,
    clock_was_set_seq: u32,
    cs_was_changed_seq: u8,
    clock_valid: u8,
    monotonic_to_boot_or_aux: Timespec64,
    cycle_interval: u64,
    xtime_interval: u64,
    raw_interval: u64,
    next_leap_ktime: i64,
    ntp_tick: u64,
    ntp_error: i64,
    ntp_error_shift: u32,
    ntp_err_mult: u32,
    cs_tick_adj: i64,
    skip_second_overflow: u32,
    skew_delta: i64,
    tai_offset: i32,
}

const _: () = assert!(core::mem::offset_of!(Timekeeper, xtime_sec) == 0x38);
const _: () = assert!(core::mem::offset_of!(Timekeeper, wall_to_monotonic) == 0x48);
const _: () = assert!(core::mem::offset_of!(Timekeeper, coarse_nsec) == 0x70);
const _: () = assert!(core::mem::offset_of!(Timekeeper, tkr_raw) == 0x78);
const _: () = assert!(core::mem::offset_of!(Timekeeper, raw_sec) == 0xb0);
const _: () = assert!(core::mem::offset_of!(Timekeeper, monotonic_to_boot_or_aux) == 0xd8);
const _: () = assert!(core::mem::offset_of!(Timekeeper, tai_offset) == 0x138);

#[repr(C)]
pub struct VdsoTimestamp {
    sec: u64,
    nsec: u64,
}

/// Exact `struct vdso_clock` layout with overflow protection enabled.
#[repr(C)]
pub struct VdsoClock {
    seq: u32,
    clock_mode: c_int,
    cycle_last: u64,
    max_cycles: u64,
    mask: u64,
    mult: u32,
    shift: u32,
    basetime: [VdsoTimestamp; VDSO_BASES],
}

const _: () = assert!(core::mem::offset_of!(VdsoClock, cycle_last) == 0x08);
const _: () = assert!(core::mem::offset_of!(VdsoClock, max_cycles) == 0x10);
const _: () = assert!(core::mem::offset_of!(VdsoClock, basetime) == 0x28);
const _: () = assert!(core::mem::size_of::<VdsoClock>() == 0xe8);

/// Exact `struct vdso_time_data` layout; x86 has an empty arch prefix.
#[repr(C, align(64))]
pub struct VdsoTimeData {
    clock_data: [VdsoClock; 2],
    aux_clock_data: [VdsoClock; MAX_AUX_CLOCKS],
    tz_minuteswest: c_int,
    tz_dsttime: c_int,
    hrtimer_res: u32,
    unused: u32,
}

const _: () = assert!(core::mem::offset_of!(VdsoTimeData, clock_data) == 0);
const _: () = assert!(core::mem::offset_of!(VdsoTimeData, aux_clock_data) == 0x1d0);
const _: () = assert!(core::mem::offset_of!(VdsoTimeData, tz_minuteswest) == 0x910);
const _: () = assert!(core::mem::offset_of!(VdsoTimeData, hrtimer_res) == 0x918);

unsafe extern "C" {
    static vdso_k_time_data: *mut VdsoTimeData;
    static sys_tz: bindings::timezone;
    fn timekeeper_lock_irqsave() -> c_ulong;
    fn timekeeper_unlock_irqrestore(flags: c_ulong);
}

#[inline(always)]
unsafe fn compiler_barrier() {
    unsafe {
        core::arch::asm!("", options(nostack, att_syntax));
    }
}

/// `vdso_write_seq_begin` — WRITE_ONCE(seq, seq + 1), with C unsigned wrap.
#[inline(always)]
unsafe fn vdso_write_seq_begin(vc: *mut VdsoClock) {
    unsafe {
        let seqp = core::ptr::addr_of_mut!((*vc).seq);
        let seq = core::ptr::read_volatile(seqp).wrapping_add(1);
        core::ptr::write_volatile(seqp, seq);
    }
}

#[inline(always)]
unsafe fn vdso_write_seq_end(vc: *mut VdsoClock) {
    unsafe { vdso_write_seq_begin(vc) };
}

#[inline(always)]
unsafe fn vdso_write_begin(vdata: *mut VdsoTimeData) {
    unsafe {
        let vc = core::ptr::addr_of_mut!((*vdata).clock_data) as *mut VdsoClock;
        vdso_write_seq_begin(vc.add(CS_HRES_COARSE));
        vdso_write_seq_begin(vc.add(CS_RAW));
        compiler_barrier();
    }
}

#[inline(always)]
unsafe fn vdso_write_end(vdata: *mut VdsoTimeData) {
    unsafe {
        let vc = core::ptr::addr_of_mut!((*vdata).clock_data) as *mut VdsoClock;
        compiler_barrier();
        vdso_write_seq_end(vc.add(CS_HRES_COARSE));
        vdso_write_seq_end(vc.add(CS_RAW));
    }
}

#[inline(always)]
unsafe fn vdso_write_begin_clock(vc: *mut VdsoClock) {
    unsafe {
        vdso_write_seq_begin(vc);
        compiler_barrier();
    }
}

#[inline(always)]
unsafe fn vdso_write_end_clock(vc: *mut VdsoClock) {
    unsafe {
        compiler_barrier();
        vdso_write_seq_end(vc);
    }
}

/// `__iter_div_u64_rem` — the upstream iterative divider, never hardware div.
#[inline(always)]
unsafe fn iter_div_u64_rem(mut dividend: u64, divisor: u32, remainder: *mut u64) -> u32 {
    let mut ret = 0u32;
    while dividend >= divisor as u64 {
        // OPTIMIZER_HIDE_VAR(dividend): keep the iterative upstream loop.
        unsafe {
            core::arch::asm!("/* {0} */", inout(reg) dividend, options(nostack, att_syntax));
        }
        dividend = dividend.wrapping_sub(divisor as u64);
        ret = ret.wrapping_add(1);
    }
    unsafe { core::ptr::write(remainder, dividend) };
    ret
}

/// `__iter_div64_u64_rem` — same iterative composition with a 64-bit divisor.
#[inline(always)]
unsafe fn iter_div64_u64_rem(mut dividend: u64, divisor: u64, remainder: *mut u64) -> u32 {
    let mut ret = 0u32;
    while dividend >= divisor {
        unsafe {
            core::arch::asm!("/* {0} */", inout(reg) dividend, options(nostack, att_syntax));
        }
        dividend = dividend.wrapping_sub(divisor);
        ret = ret.wrapping_add(1);
    }
    unsafe { core::ptr::write(remainder, dividend) };
    ret
}

#[inline(always)]
unsafe fn fill_clock_configuration(vc: *mut VdsoClock, base: *const TkReadBase) {
    unsafe {
        (*vc).cycle_last = (*base).cycle_last;
        (*vc).max_cycles = (*(*base).clock).max_cycles;
        (*vc).mask = (*base).mask;
        (*vc).mult = (*base).mult;
        (*vc).shift = (*base).shift;
    }
}

#[inline(always)]
unsafe fn basetime(vc: *mut VdsoClock, clock: usize) -> *mut VdsoTimestamp {
    unsafe { core::ptr::addr_of_mut!((*vc).basetime).cast::<VdsoTimestamp>().add(clock) }
}

#[inline(always)]
unsafe fn monotonic_coarse(ts: *mut VdsoTimestamp, tk: *const Timekeeper) {
    unsafe {
        let mut nsec = (*tk).coarse_nsec as u64;
        nsec = nsec.wrapping_add((*tk).wall_to_monotonic.tv_nsec as u64);
        let remp = core::ptr::addr_of_mut!((*ts).nsec);
        let add = iter_div_u64_rem(nsec, NSEC_PER_SEC as u32, remp);
        (*ts).sec = (*ts).sec.wrapping_add(add as u64);
    }
}

/// `update_vdso_time_data` — high-resolution vvar time data update.
#[inline(always)]
unsafe fn update_vdso_time_data(vdata: *mut VdsoTimeData, tk: *const Timekeeper) {
    unsafe {
        let clocks = core::ptr::addr_of_mut!((*vdata).clock_data) as *mut VdsoClock;
        let vc_hres = clocks.add(CS_HRES_COARSE);
        let vc_raw = clocks.add(CS_RAW);

        fill_clock_configuration(vc_hres, core::ptr::addr_of!((*tk).tkr_mono));
        fill_clock_configuration(vc_raw, core::ptr::addr_of!((*tk).tkr_raw));

        /* CLOCK_MONOTONIC */
        let mut vdso_ts = basetime(vc_hres, CLOCK_MONOTONIC);
        (*vdso_ts).sec = (*tk).xtime_sec.wrapping_add((*tk).wall_to_monotonic.tv_sec as u64);

        let shift = (*tk).tkr_mono.shift;
        let mut nsec = (*tk).tkr_mono.xtime_nsec;
        nsec = nsec.wrapping_add(((*tk).wall_to_monotonic.tv_nsec as u64).wrapping_shl(shift));
        let divisor = NSEC_PER_SEC.wrapping_shl(shift);
        let add = iter_div64_u64_rem(nsec, divisor, core::ptr::addr_of_mut!((*vdso_ts).nsec));
        (*vdso_ts).sec = (*vdso_ts).sec.wrapping_add(add as u64);

        /* Copy MONOTONIC time for BOOTTIME and add the boot offset. */
        let mut sec = (*vdso_ts).sec;
        let mut nsec = (*vdso_ts).nsec;
        sec = sec.wrapping_add((*tk).monotonic_to_boot_or_aux.tv_sec as u64);
        nsec = nsec.wrapping_add(((*tk).monotonic_to_boot_or_aux.tv_nsec as u64).wrapping_shl(shift));

        /* CLOCK_BOOTTIME */
        vdso_ts = basetime(vc_hres, CLOCK_BOOTTIME);
        (*vdso_ts).sec = sec;
        let add = iter_div64_u64_rem(nsec, divisor, core::ptr::addr_of_mut!((*vdso_ts).nsec));
        (*vdso_ts).sec = (*vdso_ts).sec.wrapping_add(add as u64);

        /* CLOCK_MONOTONIC_RAW */
        vdso_ts = basetime(vc_raw, CLOCK_MONOTONIC_RAW);
        (*vdso_ts).sec = (*tk).raw_sec;
        (*vdso_ts).nsec = (*tk).tkr_raw.xtime_nsec;

        /* CLOCK_TAI */
        vdso_ts = basetime(vc_hres, CLOCK_TAI);
        (*vdso_ts).sec = (*tk).xtime_sec.wrapping_add((*tk).tai_offset as i64 as u64);
        (*vdso_ts).nsec = (*tk).tkr_mono.xtime_nsec;
    }
}

/// `update_vsyscall` — copy timekeeper data into the kernel vvar page.
///
/// # Safety
///
/// `tk` must be the current valid timekeeper snapshot and callers must hold
/// the upstream timekeeping serialization exactly as in C.
#[no_mangle]
pub unsafe extern "C" fn update_vsyscall(tk: *mut Timekeeper) {
    unsafe {
        let vdata = core::ptr::read_volatile(core::ptr::addr_of!(vdso_k_time_data));
        let clocks = core::ptr::addr_of_mut!((*vdata).clock_data) as *mut VdsoClock;
        let vc_hres = clocks.add(CS_HRES_COARSE);
        let vc_raw = clocks.add(CS_RAW);

        vdso_write_begin(vdata);

        let clock_mode = (*(*tk).tkr_mono.clock).vdso_clock_mode;
        (*vc_hres).clock_mode = clock_mode;
        (*vc_raw).clock_mode = clock_mode;

        /* CLOCK_REALTIME also required for time() */
        let mut vdso_ts = basetime(vc_hres, CLOCK_REALTIME);
        (*vdso_ts).sec = (*tk).xtime_sec;
        (*vdso_ts).nsec = (*tk).tkr_mono.xtime_nsec;

        /* CLOCK_REALTIME_COARSE */
        vdso_ts = basetime(vc_hres, CLOCK_REALTIME_COARSE);
        (*vdso_ts).sec = (*tk).xtime_sec;
        (*vdso_ts).nsec = (*tk).coarse_nsec as u64;

        /* CLOCK_MONOTONIC_COARSE */
        vdso_ts = basetime(vc_hres, CLOCK_MONOTONIC_COARSE);
        (*vdso_ts).sec = (*tk).xtime_sec.wrapping_add((*tk).wall_to_monotonic.tv_sec as u64);
        monotonic_coarse(vdso_ts, tk);

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*vdata).hrtimer_res), HRTIMER_RES_LOW_RES);

        if clock_mode != VDSO_CLOCKMODE_NONE {
            update_vdso_time_data(vdata, tk);
        }

        vdso_write_end(vdata);
    }
}

/// `update_vsyscall_tz` — copy the sys_tz pair into the vvar page.
///
/// # Safety
///
/// Uses the upstream vvar pointer exactly as the C implementation.
#[no_mangle]
pub unsafe extern "C" fn update_vsyscall_tz() {
    unsafe {
        let vdata = core::ptr::read_volatile(core::ptr::addr_of!(vdso_k_time_data));
        // The two adjacent timezone ints are one naturally mergeable qword on
        // x86; preserving the merged access reproduces the upstream object.
        let pair = core::ptr::read_unaligned(core::ptr::addr_of!(sys_tz) as *const u64);
        core::ptr::write_unaligned(core::ptr::addr_of_mut!((*vdata).tz_minuteswest) as *mut u64, pair);
    }
}

/// Config-disabled `vdso_time_update_aux`, transcribed as private dead code.
unsafe fn vdso_time_update_aux(tk: *mut Timekeeper) {
    unsafe {
        let vdata = core::ptr::read_volatile(core::ptr::addr_of!(vdso_k_time_data));
        let aux = core::ptr::addr_of_mut!((*vdata).aux_clock_data) as *mut VdsoClock;
        let vc = aux.add(((*tk).id).wrapping_sub(TIMEKEEPER_AUX_FIRST) as usize);
        let vdso_ts = basetime(vc, VDSO_BASE_AUX);
        let mut clock_mode = (*(*tk).tkr_mono.clock).vdso_clock_mode;
        if (*tk).clock_valid == 0 {
            clock_mode = VDSO_CLOCKMODE_NONE;
        }

        vdso_write_begin_clock(vc);
        (*vc).clock_mode = clock_mode;

        if clock_mode != VDSO_CLOCKMODE_NONE {
            fill_clock_configuration(vc, core::ptr::addr_of!((*tk).tkr_mono));
            (*vdso_ts).sec = (*tk).xtime_sec.wrapping_add((*tk).monotonic_to_boot_or_aux.tv_sec as u64);

            let shift = (*tk).tkr_mono.shift;
            let mut nsec = (*tk).tkr_mono.xtime_nsec;
            nsec = nsec.wrapping_add(((*tk).monotonic_to_boot_or_aux.tv_nsec as u64).wrapping_shl(shift));
            let divisor = NSEC_PER_SEC.wrapping_shl(shift);
            let add = iter_div64_u64_rem(nsec, divisor, core::ptr::addr_of_mut!((*vdso_ts).nsec));
            (*vdso_ts).sec = (*vdso_ts).sec.wrapping_add(add as u64);
        }

        vdso_write_end_clock(vc);
    }
}

/// `vdso_update_begin` — lock timekeeping and invalidate the vvar sequence.
///
/// # Safety
///
/// Must be paired with `vdso_update_end` exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn vdso_update_begin() -> c_ulong {
    unsafe {
        let vdata = core::ptr::read_volatile(core::ptr::addr_of!(vdso_k_time_data));
        let flags = timekeeper_lock_irqsave();
        vdso_write_begin(vdata);
        flags
    }
}

/// `vdso_update_end` — validate vvar data and unlock timekeeping.
///
/// # Safety
///
/// `flags` must be the value returned by the paired `vdso_update_begin`.
#[no_mangle]
pub unsafe extern "C" fn vdso_update_end(flags: c_ulong) {
    unsafe {
        let vdata = core::ptr::read_volatile(core::ptr::addr_of!(vdso_k_time_data));
        vdso_write_end(vdata);
        timekeeper_unlock_irqrestore(flags);
    }
}
