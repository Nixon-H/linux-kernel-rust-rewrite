// SPDX-License-Identifier: GPL-2.0
//! init/calibrate.c — exact Rust transcription.
//!
//! Banked configuration: GENERIC_CALIBRATE_DELAY=y, ARCH_HAS_DELAY_TIMER=y,
//! HZ=250 (therefore DELAY_CALIBRATION_TICKS=2), SMP=y.  The lpj boot-parameter
//! hook and the two weak architecture hooks are tiny ABI-sensitive routines and
//! are emitted exactly in assembly.  The direct timer calibration, converging
//! delay calibration, and top-level selection logic are handwritten unsafe Rust
//! using explicit wrapping arithmetic, matching C's unsigned-long semantics
//! while keeping the object free of Rust panic references.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use core::ffi::c_ulong;

const DELAY_CALIBRATION_TICKS: c_ulong = 2;
const MAX_DIRECT_CALIBRATION_RETRIES: usize = 5;
const LPS_PREC: u32 = 8;
const HZ: c_ulong = 250;

unsafe extern "C" {
    fn _printk(fmt: *const u8, ...);
    fn delay_read_timer(t: *mut c_ulong) -> bool;
    fn __delay(loops: c_ulong);
    fn calibrate_delay_is_known() -> c_ulong;
    fn calibration_delay_done();

    static mut jiffies: c_ulong;
    static mut loops_per_jiffy: c_ulong;
    static mut __per_cpu_offset: c_ulong;

    #[link_name = "preset_lpj"]
    static mut preset_lpj_storage: c_ulong;
    #[link_name = "lpj_fine"]
    static mut lpj_fine_storage: c_ulong;
    #[link_name = "printed.0"]
    static mut printed_storage: u8;
    #[link_name = "cpu_loops_per_jiffy"]
    static cpu_loops_per_jiffy_storage: c_ulong;

    #[link_name = "calibrate_fmt_already"]
    static fmt_already: u8;
    #[link_name = "calibrate_fmt_preset"]
    static fmt_preset: u8;
    #[link_name = "calibrate_fmt_timer_freq"]
    static fmt_timer_freq: u8;
    #[link_name = "calibrate_fmt_wrap"]
    static fmt_wrap: u8;
    #[link_name = "calibrate_fmt_drop_min"]
    static fmt_drop_min: u8;
    #[link_name = "calibrate_fmt_drop_max"]
    static fmt_drop_max: u8;
    #[link_name = "calibrate_fmt_failed"]
    static fmt_failed: u8;
    #[link_name = "calibrate_fmt_timer_specific"]
    static fmt_timer_specific: u8;
    #[link_name = "calibrate_fmt_loop"]
    static fmt_loop: u8;
    #[link_name = "calibrate_fmt_bogomips"]
    static fmt_bogomips: u8;
}

/// Linux time_before_eq for unsigned long jiffies values.
#[inline(always)]
fn time_before_eq(a: c_ulong, b: c_ulong) -> bool {
    (a.wrapping_sub(b) as i64) <= 0
}

/// smp_processor_id() in this banked configuration: this_cpu_read(cpu_number).
#[inline(always)]
unsafe fn smp_processor_id_banked() -> i32 {
    let cpu: i32;
    // SAFETY: Inline assembly only reads the immutable per-cpu cpu-number slot.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = lateout(reg) cpu,
            options(nostack, att_syntax),
        );
    }
    cpu
}

/// Return a measured_times element without a Rust bounds-check thunk.
///
/// # Safety
/// `index` must be in zero..5; all callers maintain the C loop invariant.
#[inline(always)]
unsafe fn measured_get(measured: *const c_ulong, index: i32) -> c_ulong {
    // SAFETY: The caller upholds the exact C array index invariant.
    unsafe { core::ptr::read(measured.add(index as usize)) }
}

/// Store a measured_times element without a Rust bounds-check thunk.
///
/// # Safety
/// `index` must be in zero..5; all callers maintain the C loop invariant.
#[inline(always)]
unsafe fn measured_set(measured: *mut c_ulong, index: i32, value: c_ulong) {
    // SAFETY: The caller upholds the exact C array index invariant.
    unsafe { core::ptr::write(measured.add(index as usize), value) }
}

/// calibrate_delay_direct() — direct delay-timer calibration.
///
/// # Safety
/// Uses the boot-time delay timer and printk exactly as the upstream init code.
unsafe fn calibrate_delay_direct_impl() -> c_ulong {
    let mut pre_start: c_ulong = 0;
    let mut start: c_ulong = 0;
    let mut post_start: c_ulong = 0;
    let mut pre_end: c_ulong;
    let mut end: c_ulong;
    let mut post_end: c_ulong = 0;
    let mut start_jiffies: c_ulong;
    let mut timer_rate_min: c_ulong;
    let mut timer_rate_max: c_ulong;
    let mut good_timer_sum: c_ulong = 0;
    let mut good_timer_count: c_ulong = 0;
    let mut measured_times: [c_ulong; MAX_DIRECT_CALIBRATION_RETRIES] = [0; 5];
    let mut max: i32 = -1;
    let mut min: i32 = -1;

    // SAFETY: pre_start is only consumed after delay_read_timer reports that a
    // timer exists; this exactly matches the upstream sentinel flow.
    unsafe {
        if !delay_read_timer(core::ptr::addr_of_mut!(pre_start)) {
            return 0;
        }
    }

    let mut i: usize = 0;
    while i < MAX_DIRECT_CALIBRATION_RETRIES {
        pre_start = 0;
        // SAFETY: start/post-start/end/post-end are valid writable locals.
        unsafe {
            delay_read_timer(core::ptr::addr_of_mut!(start));
            start_jiffies = core::ptr::read_volatile(&raw const jiffies);
        }
        while time_before_eq(
            // SAFETY: jiffies is the kernel's volatile 64-bit tick variable.
            unsafe { core::ptr::read_volatile(&raw const jiffies) },
            start_jiffies.wrapping_add(1),
        ) {
            pre_start = start;
            // SAFETY: start is a valid writable local.
            unsafe { delay_read_timer(core::ptr::addr_of_mut!(start)) };
        }
        // SAFETY: post_start is a valid writable local.
        unsafe { delay_read_timer(core::ptr::addr_of_mut!(post_start)) };

        pre_end = 0;
        end = post_start;
        while time_before_eq(
            // SAFETY: jiffies is the kernel's volatile tick variable.
            unsafe { core::ptr::read_volatile(&raw const jiffies) },
            start_jiffies
                .wrapping_add(1)
                .wrapping_add(DELAY_CALIBRATION_TICKS),
        ) {
            pre_end = end;
            // SAFETY: end is a valid writable local.
            unsafe { delay_read_timer(core::ptr::addr_of_mut!(end)) };
        }
        // SAFETY: post_end is a valid writable local.
        unsafe { delay_read_timer(core::ptr::addr_of_mut!(post_end)) };

        timer_rate_max = post_end.wrapping_sub(pre_start) / DELAY_CALIBRATION_TICKS;
        timer_rate_min = pre_end.wrapping_sub(post_start) / DELAY_CALIBRATION_TICKS;

        if start >= post_end {
            // SAFETY: format is the exact static KERN_NOTICE string and both
            // arguments are unsigned long in ABI position.
            unsafe {
                _printk(
                    &raw const fmt_wrap as *const u8,
                    start,
                    post_end,
                );
            }
        }
        if start < post_end
            && pre_start != 0
            && pre_end != 0
            && timer_rate_max.wrapping_sub(timer_rate_min) < (timer_rate_max >> 3)
        {
            good_timer_count = good_timer_count.wrapping_add(1);
            good_timer_sum = good_timer_sum.wrapping_add(timer_rate_max);
            measured_times[i] = timer_rate_max;
            if max < 0
                // SAFETY: a nonnegative max is an index written by this loop.
                || unsafe { timer_rate_max > measured_get(measured_times.as_ptr(), max) }
            {
                max = i as i32;
            }
            if min < 0
                // SAFETY: a nonnegative min is an index written by this loop.
                || unsafe { timer_rate_max < measured_get(measured_times.as_ptr(), min) }
            {
                min = i as i32;
            }
        } else {
            measured_times[i] = 0;
        }
        i = i.wrapping_add(1);
    }

    while good_timer_count > 1 {
        /* good_timer_count is greater than one here, so the division cannot
         * trap; the explicit form preserves that invariant for the optimizer. */
        let estimate = good_timer_sum / good_timer_count;
        let maxdiff = estimate >> 3;
        let measured_ptr = measured_times.as_mut_ptr();

        // SAFETY: max/min are either -1 or valid indices, and are valid here
        // because good_timer_count is greater than one.
        unsafe {
            if measured_get(measured_ptr, max).wrapping_sub(measured_get(measured_ptr, min))
                < maxdiff
            {
                return estimate;
            }
        }

        good_timer_sum = 0;
        good_timer_count = 0;
        // SAFETY: Same index invariant as above.
        unsafe {
            let measured_max = measured_get(measured_ptr, max);
            let measured_min = measured_get(measured_ptr, min);
            if measured_max.wrapping_sub(estimate) < estimate.wrapping_sub(measured_min) {
                _printk(
                    &raw const fmt_drop_min as *const u8,
                    min,
                    measured_min,
                );
                measured_set(measured_ptr, min, 0);
                min = max;
            } else {
                _printk(
                    &raw const fmt_drop_max as *const u8,
                    max,
                    measured_max,
                );
                measured_set(measured_ptr, max, 0);
                max = min;
            }
        }

        let mut j: i32 = 0;
        while j < MAX_DIRECT_CALIBRATION_RETRIES as i32 {
            // SAFETY: j is the induction variable bounded by the array length.
            unsafe {
                let value = measured_get(measured_ptr, j);
                if value != 0 {
                    good_timer_count = good_timer_count.wrapping_add(1);
                    good_timer_sum = good_timer_sum.wrapping_add(value);
                    if value < measured_get(measured_ptr, min) {
                        min = j;
                    }
                    if value > measured_get(measured_ptr, max) {
                        max = j;
                    }
                }
            }
            j = j.wrapping_add(1);
        }
    }

    // SAFETY: format is the exact static KERN_NOTICE failure string.
    unsafe { _printk(&raw const fmt_failed as *const u8) };
    0
}

/// calibrate_delay_converge() — binary convergent loop calibration.
///
/// # Safety
/// Uses jiffies and __delay in the upstream boot-time calibration protocol.
unsafe fn calibrate_delay_converge_impl() -> c_ulong {
    let mut lpj: c_ulong;
    let mut lpj_base: c_ulong;
    let mut ticks: c_ulong;
    let mut loopadd: c_ulong;
    let mut loopadd_base: c_ulong;
    let mut chop_limit: c_ulong;
    let mut trials: c_ulong = 0;
    let mut band: u32 = 0;
    let mut trial_in_band: u32 = 0;

    lpj = 1 << 12;

    // SAFETY: jiffies is volatile and read once per upstream iteration.
    unsafe {
        ticks = core::ptr::read_volatile(&raw const jiffies);
        while ticks == core::ptr::read_volatile(&raw const jiffies) {}
        ticks = core::ptr::read_volatile(&raw const jiffies);
    }

    loop {
        trial_in_band = trial_in_band.wrapping_add(1);
        if trial_in_band == 1u32.wrapping_shl(band) {
            band = band.wrapping_add(1);
            trial_in_band = 0;
        }
        // SAFETY: __delay consumes the same unsigned loop count as upstream.
        unsafe { __delay(lpj.wrapping_mul(band as c_ulong)) };
        trials = trials.wrapping_add(band as c_ulong);
        // SAFETY: jiffies is volatile and reread after the delay.
        if ticks != unsafe { core::ptr::read_volatile(&raw const jiffies) } {
            break;
        }
    }

    trials = trials.wrapping_sub(band as c_ulong);
    loopadd_base = lpj.wrapping_mul(band as c_ulong);
    lpj_base = lpj.wrapping_mul(trials);

    loop {
        lpj = lpj_base;
        loopadd = loopadd_base;
        chop_limit = lpj >> LPS_PREC;
        while loopadd > chop_limit {
            lpj = lpj.wrapping_add(loopadd);
            // SAFETY: jiffies volatile sequence exactly matches upstream.
            unsafe {
                ticks = core::ptr::read_volatile(&raw const jiffies);
                while ticks == core::ptr::read_volatile(&raw const jiffies) {}
                ticks = core::ptr::read_volatile(&raw const jiffies);
                __delay(lpj);
                if core::ptr::read_volatile(&raw const jiffies) != ticks {
                    lpj = lpj.wrapping_sub(loopadd);
                }
            }
            loopadd >>= 1;
        }

        if lpj.wrapping_add(loopadd.wrapping_mul(2))
            != lpj_base.wrapping_add(loopadd_base.wrapping_mul(2))
        {
            return lpj;
        }
        lpj_base = lpj;
        loopadd_base <<= 2;
    }
}

/// calibrate_delay — upstream global calibration selection routine.
///
/// # Safety
/// Boot/CPU calibration entry point; uses per-cpu memory and boot-time printk.
#[no_mangle]
pub unsafe extern "C" fn calibrate_delay() {
    let lpj: c_ulong;
    // SAFETY: reads only this CPU's immutable cpu-number slot.
    let this_cpu = unsafe { smp_processor_id_banked() };

    // SAFETY: this_cpu is the valid smp processor id and cpu_loops_per_jiffy
    // is the emitted per-cpu object.  Addition wraps identically to C pointer
    // arithmetic for valid in-range CPU numbers.
    let percpu_ptr = unsafe {
        let base = &raw const cpu_loops_per_jiffy_storage as *const c_ulong as usize;
        let offset = core::ptr::read_volatile(
            (&raw const __per_cpu_offset as *const c_ulong).add(this_cpu as usize),
        ) as usize;
        base.wrapping_add(offset) as *mut c_ulong
    };

    // SAFETY: percpu_ptr names this CPU's unsigned long calibration cell.
    let existing = unsafe { core::ptr::read_volatile(percpu_ptr) };
    if existing != 0 {
        lpj = existing;
        // SAFETY: printed.0 is the emitted static boolean byte.
        if unsafe { core::ptr::read_volatile(&raw const printed_storage) } == 0 {
            // SAFETY: exact static no-argument KERN_INFO string.
            unsafe { _printk(&raw const fmt_already as *const u8) };
        }
    } else {
        // SAFETY: preset_lpj is the emitted global calibration preset cell.
        let preset = unsafe { core::ptr::read_volatile(&raw const preset_lpj_storage) };
        if preset != 0 {
            lpj = preset;
            // SAFETY: printed.0 is the emitted static boolean byte.
            if unsafe { core::ptr::read_volatile(&raw const printed_storage) } == 0 {
                // SAFETY: exact static no-argument KERN_INFO string.
                unsafe { _printk(&raw const fmt_preset as *const u8) };
            }
        } else {
            // SAFETY: printed.0/lpj_fine are the emitted global cells.
            let fine = unsafe {
                if core::ptr::read_volatile(&raw const printed_storage) == 0 {
                    core::ptr::read_volatile(&raw const lpj_fine_storage)
                } else {
                    0
                }
            };
            if fine != 0 {
                lpj = fine;
                // SAFETY: exact static no-argument KERN_INFO string.
                unsafe { _printk(&raw const fmt_timer_freq as *const u8) };
            } else {
                // SAFETY: calls go through the weak externally visible symbol,
                // preserving architectural override semantics.
                let known = unsafe { calibrate_delay_is_known() };
                if known != 0 {
                    lpj = known;
                } else {
                    // SAFETY: direct calibration follows the upstream protocol.
                    let direct = unsafe { calibrate_delay_direct_impl() };
                    if direct != 0 {
                        lpj = direct;
                        // SAFETY: printed.0 is valid; format is static.
                        unsafe {
                            if core::ptr::read_volatile(&raw const printed_storage) == 0 {
                                _printk(&raw const fmt_timer_specific as *const u8);
                            }
                        }
                    } else {
                        // SAFETY: printed.0 is valid; format is static.
                        unsafe {
                            if core::ptr::read_volatile(&raw const printed_storage) == 0 {
                                _printk(&raw const fmt_loop as *const u8);
                            }
                        }
                        // SAFETY: converging calibration follows upstream.
                        lpj = unsafe { calibrate_delay_converge_impl() };
                    }
                }
            }
        }
    }

    // SAFETY: percpu_ptr is this CPU's valid calibration cell.
    unsafe { core::ptr::write_volatile(percpu_ptr, lpj) };

    // SAFETY: printed.0 is valid and format arguments exactly match %lu.%02lu/%lu.
    unsafe {
        if core::ptr::read_volatile(&raw const printed_storage) == 0 {
            _printk(
                &raw const fmt_bogomips as *const u8,
                lpj / (500000 / HZ),
                (lpj / (5000 / HZ)) % 100,
                lpj,
            );
        }
    }

    // SAFETY: loops_per_jiffy and printed.0 are valid writable globals.
    unsafe {
        core::ptr::write_volatile(&raw mut loops_per_jiffy, lpj);
        core::ptr::write_volatile(&raw mut printed_storage, 1);
    }
    // SAFETY: calls go through the weak externally visible completion hook.
    unsafe { calibration_delay_done() };
}

core::arch::global_asm!(
    r##"
    /* Weak architecture hooks, in the pristine object order and layout. */
    .section .text,"ax"
    .balign 16
    .weak calibrate_delay_is_known
    .type calibrate_delay_is_known,@function
calibrate_delay_is_known:
    endbr64
    xor %eax, %eax
    ret
    .size calibrate_delay_is_known, .-calibrate_delay_is_known
    .balign 16
    .weak calibration_delay_done
    .type calibration_delay_done,@function
calibration_delay_done:
    endbr64
    ret
    .size calibration_delay_done, .-calibration_delay_done

    /* lpj= boot parameter hook. */
    .section .init.text,"ax"
    .balign 16
    .type lpj_setup,@function
lpj_setup:
    endbr64
    xor %esi, %esi
    mov $preset_lpj, %rdx
    call kstrtoull
    test %eax, %eax
    sete %al
    movzbl %al, %eax
    ret
    .size lpj_setup, .-lpj_setup

    /* The upstream translation unit has an empty .data input section. */
    .section .data,"aw"

    /* unsigned long preset_lpj, lpj_fine; static bool printed. */
    .section .bss,"aw",@nobits
    .balign 8
    .globl preset_lpj
    .type preset_lpj,@object
preset_lpj:
    .zero 8
    .size preset_lpj,8
    .globl lpj_fine
    .type lpj_fine,@object
lpj_fine:
    .zero 8
    .size lpj_fine,8
    .type printed.0,@object
printed.0:
    .zero 1
    .size printed.0,1

    /* static DEFINE_PER_CPU(unsigned long, cpu_loops_per_jiffy). */
    .section .data..percpu,"aw"
    .balign 8
    .type cpu_loops_per_jiffy,@object
cpu_loops_per_jiffy:
    .quad 0
    .size cpu_loops_per_jiffy,8

    /* Exact printk string emission, including Linux priority bytes. */
    .section .rodata.str1.1,"aMS",@progbits,1
calibrate_fmt_already:
    .byte 1, 54
    .asciz "Calibrating delay loop (skipped) already calibrated this CPU"
calibrate_fmt_preset:
    .byte 1, 54
    .asciz "Calibrating delay loop (skipped) preset value.. "
calibrate_fmt_timer_freq:
    .byte 1, 54
    .asciz "Calibrating delay loop (skipped), value calculated using timer frequency.. "
calibrate_fmt_wrap:
    .byte 1, 53
    .asciz "calibrate_delay_direct() ignoring timer_rate as we had a TSC wrap around start=%lu >=post_end=%lu\n"
calibrate_fmt_drop_min:
    .byte 1, 53
    .asciz "calibrate_delay_direct() dropping min bogoMips estimate %d = %lu\n"
calibrate_fmt_drop_max:
    .byte 1, 53
    .asciz "calibrate_delay_direct() dropping max bogoMips estimate %d = %lu\n"
calibrate_fmt_failed:
    .byte 1, 53
    .asciz "calibrate_delay_direct() failed to get a good estimate for loops_per_jiffy.\nProbably due to long platform interrupts. Consider using \"lpj=\" boot option.\n"
calibrate_fmt_timer_specific:
    .byte 1, 54
    .asciz "Calibrating delay using timer specific routine.. "
calibrate_fmt_loop:
    .byte 1, 54
    .asciz "Calibrating delay loop... "
calibrate_fmt_bogomips:
    .byte 1, 99
    .asciz "%lu.%02lu BogoMIPS (lpj=%lu)\n"

    /* lpj= setup string and record. */
    .section .init.rodata,"a"
    .type __setup_str_lpj_setup,@object
__setup_str_lpj_setup:
    .asciz "lpj="
    .size __setup_str_lpj_setup, .-__setup_str_lpj_setup
    .section .init.setup,"aw"
    .balign 8
    .type __setup_lpj_setup,@object
__setup_lpj_setup:
    .quad __setup_str_lpj_setup
    .quad lpj_setup
    .quad 0
    .size __setup_lpj_setup, .-__setup_lpj_setup
    .previous
"##,
    options(att_syntax),
);
