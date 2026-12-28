// SPDX-License-Identifier: GPL-2.0+
//! Object-verified transcription of Linux 7.3.7 `kernel/time/jiffies.c`.
//!
//! Configuration: x86-64, `CONFIG_SYSCTL=n`, `CONFIG_CLOCKSOURCE_WATCHDOG=y`,
//! HZ=250 (`TICK_NSEC=4_000_000`, `JIFFIES_SHIFT=8`).  The weak default-clock
//! entry and the fixed linker-visible data plumbing are emitted by assembly
//! because Rust has no stable weak-definition or per-cpu/cacheline object
//! placement control; all arithmetic logic is transcribed in Rust below.

#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};

const HZ: i64 = 250;
const TICK_NSEC: u32 = 4_000_000;
const JIFFIES_SHIFT: u32 = 8;
const NSEC_PER_SEC: u64 = 1_000_000_000;
const ENOSYS: c_int = 38;
const CLOCKSOURCE_SIZE: usize = 0xd8;

/// Exact layout of `struct clocksource` in this configuration.
#[repr(C)]
struct Clocksource {
    read: Option<unsafe extern "C" fn(*mut Clocksource) -> u64>,
    mask: u64,
    mult: u32,
    shift: u32,
    max_idle_ns: u64,
    maxadj: u32,
    max_cycles: u64,
    max_raw_delta: u64,
    name: *const c_char,
    list: bindings::list_head,
    freq_khz: u32,
    rating: c_int,
    id: u32,
    vdso_clock_mode: u32,
    flags: c_ulong,
    base: *mut c_void,
    read_snapshot: *mut c_void,
    enable: *mut c_void,
    disable: *mut c_void,
    suspend: *mut c_void,
    resume: *mut c_void,
    mark_unstable: *mut c_void,
    tick_stable: *mut c_void,
    wd_list: bindings::list_head,
    cs_last: u64,
    wd_last: u64,
    wd_cpu: u32,
    owner: *mut c_void,
}

const CLOCKSOURCE_MULT_INIT: u32 = TICK_NSEC << JIFFIES_SHIFT;
const _: () = assert!(CLOCKSOURCE_MULT_INIT == 0x3d09_0000);
const _: () = assert!(core::mem::size_of::<Clocksource>() == CLOCKSOURCE_SIZE);
const _: () = assert!(core::mem::align_of::<Clocksource>() == 8);

unsafe extern "C" {
    static mut clocksource_jiffies: Clocksource;
    static mut refined_jiffies: Clocksource;
    static refined_jiffies_name: c_char;
    fn __clocksource_register_scale(cs: *mut Clocksource, scale: u32, freq: u32) -> c_int;
}

core::arch::global_asm!(
    r#"
    .section .text, "ax"
    .type jiffies_read, @function
jiffies_read:
    endbr64
    movq jiffies(%rip), %rax
    ret
    .size jiffies_read, .-jiffies_read

    /* struct clocksource clocksource_jiffies, size 0xd8. */
    .section .data, "aw"
    .balign 32
    .type clocksource_jiffies, @object
clocksource_jiffies:
    .quad jiffies_read              /* +0x00 read */
    .quad 0xffffffff                /* +0x08 mask */
    .long 0x3d090000                /* +0x10 mult: 4,000,000 << 8 */
    .long 8                         /* +0x14 shift */
    .quad 0                         /* +0x18 max_idle_ns */
    .long 0                         /* +0x20 maxadj */
    .long 0                         /* +0x24 padding */
    .quad 10                        /* +0x28 max_cycles */
    .quad 0                         /* +0x30 max_raw_delta */
    .quad jiffies_name              /* +0x38 name */
    .quad 0, 0                      /* +0x40 list */
    .long 0                         /* +0x50 freq_khz */
    .long 1                         /* +0x54 rating */
    .long 0                         /* +0x58 id */
    .long 0                         /* +0x5c vdso_clock_mode */
    .quad 0                         /* +0x60 flags */
    .quad 0                         /* +0x68 base */
    .quad 0, 0, 0, 0, 0, 0, 0       /* +0x70 method slots */
    .quad 0, 0                      /* +0xa8 wd_list */
    .quad 0                         /* +0xb8 cs_last */
    .quad 0                         /* +0xc0 wd_last */
    .quad 0                         /* +0xc8 wd_cpu + padding */
    .quad 0                         /* +0xd0 owner */
    .size clocksource_jiffies, .-clocksource_jiffies

    .section .rodata.str1.1, "aMS", @progbits, 1
refined_jiffies_name:
    .asciz "refined-jiffies"
    /* The first string is exactly 16 bytes including its NUL, so jiffies_name
     * is already at object offset 0x10 without raising section alignment. */
jiffies_name:
    .asciz "jiffies"

    /* static struct clocksource refined_jiffies; */
    .section .bss, "aw", @nobits
    .balign 32
    .type refined_jiffies, @object
refined_jiffies:
    .zero 0xd8
    .size refined_jiffies, .-refined_jiffies

    /* static bool cs_jiffies_registered __initdata; */
    .section .init.data, "aw"
    .type cs_jiffies_registered, @object
cs_jiffies_registered:
    .byte 0
    .size cs_jiffies_registered, 1

    /* seqcount then raw spinlock, in the object-verified upstream order. */
    .section .data..cacheline_aligned, "aw"
    .balign 64
    .globl jiffies_seq
    .type jiffies_seq, @object
jiffies_seq:
    .long 0
    .size jiffies_seq, 4
    .balign 64
    .globl jiffies_lock
    .type jiffies_lock, @object
jiffies_lock:
    .long 0
    .size jiffies_lock, 4

    /* Weak definitions cannot be represented by stable Rust linkage. */
    .section .init.text, "ax"
    .balign 16
    .weak clocksource_default_clock
    .type clocksource_default_clock, @function
clocksource_default_clock:
    endbr64
    cmpb $0, cs_jiffies_registered(%rip)
    jne 1f
    xorl %edx, %edx
    movl $1, %esi
    movq $clocksource_jiffies, %rdi
    call __clocksource_register_scale
    movb $1, cs_jiffies_registered(%rip)
1:
    movq $clocksource_jiffies, %rax
    ret
    .size clocksource_default_clock, .-clocksource_default_clock
    /* Keep the following init function on the upstream 16-byte boundary. */
    nop
"#,
    options(att_syntax)
);

/// x86-64 unsigned `do_div` division without Rust divide-by-zero panic
/// machinery.  The zero-divisor path intentionally executes the same hardware
/// division trap as the C object rather than branching to Rust panic code.
#[inline(always)]
fn do_div_u64(n: u64, base: u32) -> u64 {
    let quotient: u64;
    let remainder: u64;
    // SAFETY: exact x86-64 unsigned division composition for the kernel's
    // 64-bit do_div primitive.  A zero divisor raises the same hardware #DE
    // trap as the C object; no Rust panic branch exists.  The remainder is
    // produced in rdx exactly as upstream and is intentionally unused here.
    unsafe {
        core::arch::asm!(
            "divq {base}",
            base = in(reg) base as u64,
            inout("rax") n => quotient,
            inout("rdx") 0u64 => remainder,
            options(nostack, att_syntax),
        );
    }
    let _ = remainder;
    quotient
}

/// Copy the 216-byte clocksource object with the same `rep movsl` composition
/// used by the upstream x86-64 object (54 doublewords).
#[inline(always)]
unsafe fn copy_clocksource(dst: *mut Clocksource, src: *const Clocksource) {
    // SAFETY: caller supplies non-overlapping clocksource objects of the exact
    // upstream size.  The assembly copies precisely 54 doublewords (216 bytes),
    // including structure padding, just like the optimized C assignment.
    unsafe {
        core::arch::asm!(
            "rep movsl",
            inout("rdi") dst => _,
            inout("rsi") src => _,
            inout("rcx") (CLOCKSOURCE_SIZE / 4) as u64 => _,
            options(nostack, att_syntax),
        );
    }
}

/// `register_refined_jiffies` — exact arithmetic transcription.
///
/// # Safety
///
/// This is an init-only kernel entry point with the same calling contract as
/// the upstream function.  `cycles_per_second` must describe a valid clock.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn register_refined_jiffies(cycles_per_second: i64) {
    unsafe {
        let dst = core::ptr::addr_of_mut!(refined_jiffies);
        let src = core::ptr::addr_of!(clocksource_jiffies);
        copy_clocksource(dst, src);
        (*dst).name = core::ptr::addr_of!(refined_jiffies_name);
        (*dst).rating = (*dst).rating.wrapping_add(1);

        /* Calc cycles per tick.  HZ/2 is 125 for HZ=250. */
        let rounded = cycles_per_second.wrapping_add(HZ / 2);
        let cycles_per_tick: i64 = rounded / HZ;

        /* shift_hz stores hz<<8 for extra accuracy. */
        let mut shift_hz: u64 = (cycles_per_second as u64) << 8;
        shift_hz = shift_hz.wrapping_add((cycles_per_tick / 2) as u64);
        shift_hz = do_div_u64(shift_hz, cycles_per_tick as u32);

        /* Calculate nsec_per_tick using shift_hz. */
        let mut nsec_per_tick: u64 = NSEC_PER_SEC << 8;
        nsec_per_tick = nsec_per_tick.wrapping_add(((shift_hz as u32) / 2) as u64);
        nsec_per_tick = do_div_u64(nsec_per_tick, shift_hz as u32);

        (*dst).mult = (nsec_per_tick as u32) << JIFFIES_SHIFT;
        __clocksource_register_scale(dst, 1, 0);
    }
}

const fn enosys_int() -> c_int {
    -ENOSYS
}

/* The five CONFIG_SYSCTL=n conversion stubs are separate local functions in
 * the C object even though all return -ENOSYS.  Their addresses are passed to
 * proc_dointvec_conv/proc_doulongvec_conv, so identical-function merging is
 * part of the object surface here.  These zero-length, no-memory asm operands
 * only keep LLVM's mergefunc pass from folding the stubs; verified output is
 * just endbr64/mov $-ENOSYS/ret for each one. */
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_proc_int_conv_jiffies(
    _negp: *mut bool,
    _u_ptr: *mut c_ulong,
    _k_ptr: *mut c_int,
    _dir: c_int,
    _tbl: *const bindings::ctl_table,
) -> c_int {
    unsafe { core::arch::asm!("/* {0} */", in(reg) _negp, options(nostack, nomem, att_syntax)) };
    enosys_int()
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_proc_int_conv_userhz_jiffies(
    _negp: *mut bool,
    _u_ptr: *mut c_ulong,
    _k_ptr: *mut c_int,
    _dir: c_int,
    _tbl: *const bindings::ctl_table,
) -> c_int {
    unsafe { core::arch::asm!("/* {0} */", in(reg) _u_ptr, options(nostack, nomem, att_syntax)) };
    enosys_int()
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_proc_int_conv_ms_jiffies(
    _negp: *mut bool,
    _u_ptr: *mut c_ulong,
    _k_ptr: *mut c_int,
    _dir: c_int,
    _tbl: *const bindings::ctl_table,
) -> c_int {
    unsafe { core::arch::asm!("/* {0} */", in(reg) _k_ptr, options(nostack, nomem, att_syntax)) };
    enosys_int()
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_proc_int_conv_ms_jiffies_minmax(
    _negp: *mut bool,
    _u_ptr: *mut c_ulong,
    _k_ptr: *mut c_int,
    _dir: c_int,
    _tbl: *const bindings::ctl_table,
) -> c_int {
    unsafe { core::arch::asm!("/* {0:e} */", in(reg) _dir, options(nostack, nomem, att_syntax)) };
    enosys_int()
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_proc_ulong_conv_ms_jiffies_minmax(
    _negp: *mut bool,
    _u_ptr: *mut c_ulong,
    _k_ptr: *mut c_ulong,
    _dir: c_int,
    _tbl: *const bindings::ctl_table,
) -> c_int {
    unsafe { core::arch::asm!("/* {0} */", in(reg) _tbl, options(nostack, nomem, att_syntax)) };
    enosys_int()
}

/// `proc_dointvec_jiffies` — conversion callback wrapper, exact upstream ABI.
///
/// # Safety
///
/// Arguments are the sysctl table, direction, user buffer, length, and file
/// position pointers supplied by the sysctl core, exactly as in C.
#[no_mangle]
pub unsafe extern "C" fn proc_dointvec_jiffies(
    table: *const bindings::ctl_table,
    dir: c_int,
    buffer: *mut c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    unsafe { bindings::proc_dointvec_conv(table, dir, buffer, lenp, ppos, Some(do_proc_int_conv_jiffies)) }
}

/// `proc_dointvec_userhz_jiffies` — conversion callback wrapper.
///
/// # Safety
///
/// Pointer arguments must satisfy the upstream sysctl-core contract.
#[no_mangle]
pub unsafe extern "C" fn proc_dointvec_userhz_jiffies(
    table: *const bindings::ctl_table,
    dir: c_int,
    buffer: *mut c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    unsafe {
        bindings::proc_dointvec_conv(
            table,
            dir,
            buffer,
            lenp,
            ppos,
            Some(do_proc_int_conv_userhz_jiffies),
        )
    }
}

/// `proc_dointvec_ms_jiffies` — conversion callback wrapper.
///
/// # Safety
///
/// Pointer arguments must satisfy the upstream sysctl-core contract.
#[no_mangle]
pub unsafe extern "C" fn proc_dointvec_ms_jiffies(
    table: *const bindings::ctl_table,
    dir: c_int,
    buffer: *mut c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    unsafe {
        bindings::proc_dointvec_conv(
            table,
            dir,
            buffer,
            lenp,
            ppos,
            Some(do_proc_int_conv_ms_jiffies),
        )
    }
}

/// `proc_dointvec_ms_jiffies_minmax` — conversion callback wrapper.
///
/// # Safety
///
/// Pointer arguments must satisfy the upstream sysctl-core contract.
#[no_mangle]
pub unsafe extern "C" fn proc_dointvec_ms_jiffies_minmax(
    table: *const bindings::ctl_table,
    dir: c_int,
    buffer: *mut c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    unsafe {
        bindings::proc_dointvec_conv(
            table,
            dir,
            buffer,
            lenp,
            ppos,
            Some(do_proc_int_conv_ms_jiffies_minmax),
        )
    }
}

/// `proc_doulongvec_ms_jiffies_minmax` — conversion callback wrapper.
///
/// # Safety
///
/// Pointer arguments must satisfy the upstream sysctl-core contract.
#[no_mangle]
pub unsafe extern "C" fn proc_doulongvec_ms_jiffies_minmax(
    table: *const bindings::ctl_table,
    dir: c_int,
    buffer: *mut c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    unsafe {
        bindings::proc_doulongvec_conv(
            table,
            dir,
            buffer,
            lenp,
            ppos,
            Some(do_proc_ulong_conv_ms_jiffies_minmax),
        )
    }
}

/* Export entries in pristine order, all plain (non-GPL) exports, followed by
 * the addressable references in the pristine reverse emission order. */
core::arch::global_asm!(
    r#"
    .section ".export_symbol", "a"
__export_symbol_jiffies:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad jiffies
__export_symbol_proc_dointvec_jiffies:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad proc_dointvec_jiffies
__export_symbol_proc_dointvec_userhz_jiffies:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad proc_dointvec_userhz_jiffies
__export_symbol_proc_dointvec_ms_jiffies:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad proc_dointvec_ms_jiffies
__export_symbol_proc_doulongvec_ms_jiffies_minmax:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad proc_doulongvec_ms_jiffies_minmax
    .previous

    .section ".discard.addressable", "aw"
    .balign 8
__UNIQUE_ID_addressable_proc_doulongvec_ms_jiffies_minmax_223:
    .quad proc_doulongvec_ms_jiffies_minmax
__UNIQUE_ID_addressable_proc_dointvec_ms_jiffies_222:
    .quad proc_dointvec_ms_jiffies
__UNIQUE_ID_addressable_proc_dointvec_userhz_jiffies_221:
    .quad proc_dointvec_userhz_jiffies
__UNIQUE_ID_addressable_proc_dointvec_jiffies_220:
    .quad proc_dointvec_jiffies
__UNIQUE_ID_addressable_jiffies_219:
    .quad jiffies
    .previous
"#
);
