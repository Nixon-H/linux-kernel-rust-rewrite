// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `lib/iomem_copy.c` (batch F).
//!
//! On x86 all three functions are arch-defined (`arch/x86/include/asm/io.h`
//! defines `memset_io`/`memcpy_fromio`/`memcpy_toio` as macros), so every
//! `#ifndef` body is compiled out and the pristine object is completely empty:
//! no symbols, no code, no data.  Per the migration program's config-gate rule
//! the logic is transcribed as private unreferenced functions, which rustc
//! dead-code eliminates identically — the object stays empty like pristine.

#![allow(dead_code)]

use kernel::ffi::{c_int, c_ulong};

/// Upstream `memset_io()` — compiled out on x86; transcribed logic only.
///
/// # Safety
///
/// `addr` must be a valid I/O-memory range of `count` bytes (never callable
/// in this configuration; the object contains no trace of this function).
unsafe fn memset_io(mut addr: *mut u8, val: c_int, mut count: usize) {
    // qc = (u8)val; qc *= ~0UL / 0xff — the 0x0101...01 byte-replication constant.
    let qc: c_ulong = (val as u8 as c_ulong).wrapping_mul(c_ulong::MAX / 0xff);

    while count != 0 && (addr as usize) % core::mem::size_of::<c_ulong>() != 0 {
        // SAFETY: per the upstream caller contract above (unreachable on x86).
        unsafe { core::ptr::write_volatile(addr, val as u8) };
        addr = addr.wrapping_add(1);
        count = count.wrapping_sub(1);
    }

    while count >= core::mem::size_of::<c_ulong>() {
        // CONFIG_64BIT is set — the quad-store variant, as upstream.
        // SAFETY: as above.
        unsafe { core::ptr::write_volatile(addr as *mut c_ulong, qc) };
        addr = addr.wrapping_add(core::mem::size_of::<c_ulong>());
        count = count.wrapping_sub(core::mem::size_of::<c_ulong>());
    }

    while count != 0 {
        // SAFETY: as above.
        unsafe { core::ptr::write_volatile(addr, val as u8) };
        addr = addr.wrapping_add(1);
        count = count.wrapping_sub(1);
    }
}

/// Upstream `memcpy_fromio()` — compiled out on x86; transcribed logic only.
///
/// # Safety
///
/// `src`/`dst` must satisfy the upstream copy contract (never callable here).
unsafe fn memcpy_fromio(mut dst: *mut u8, mut src: *const u8, mut count: usize) {
    while count != 0 && (src as usize) % core::mem::size_of::<c_ulong>() != 0 {
        // SAFETY: per the upstream caller contract (unreachable on x86).
        unsafe {
            *dst = core::ptr::read_volatile(src);
        }
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
        count = count.wrapping_sub(1);
    }

    while count >= core::mem::size_of::<c_ulong>() {
        // SAFETY: as above; the unaligned destination store is the upstream
        // plain x86 unaligned u64 store (no byte shuffle on LE).
        unsafe {
            let val = core::ptr::read_volatile(src as *const c_ulong);
            core::ptr::write_unaligned(dst as *mut c_ulong, val);
        }
        src = src.wrapping_add(core::mem::size_of::<c_ulong>());
        dst = dst.wrapping_add(core::mem::size_of::<c_ulong>());
        count = count.wrapping_sub(core::mem::size_of::<c_ulong>());
    }

    while count != 0 {
        // SAFETY: as above.
        unsafe {
            *dst = core::ptr::read_volatile(src);
        }
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
        count = count.wrapping_sub(1);
    }
}

/// Upstream `memcpy_toio()` — compiled out on x86; transcribed logic only.
///
/// # Safety
///
/// `dst`/`src` must satisfy the upstream copy contract (never callable here).
unsafe fn memcpy_toio(mut dst: *mut u8, mut src: *const u8, mut count: usize) {
    while count != 0 && (dst as usize) % core::mem::size_of::<c_ulong>() != 0 {
        // SAFETY: per the upstream caller contract (unreachable on x86).
        unsafe {
            core::ptr::write_volatile(dst, *src);
        }
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
        count = count.wrapping_sub(1);
    }

    while count >= core::mem::size_of::<c_ulong>() {
        // SAFETY: as above; the unaligned source load is the upstream plain
        // x86 unaligned u64 load.
        unsafe {
            let val = core::ptr::read_unaligned(src as *const c_ulong);
            core::ptr::write_volatile(dst as *mut c_ulong, val);
        }
        src = src.wrapping_add(core::mem::size_of::<c_ulong>());
        dst = dst.wrapping_add(core::mem::size_of::<c_ulong>());
        count = count.wrapping_sub(core::mem::size_of::<c_ulong>());
    }

    while count != 0 {
        // SAFETY: as above.
        unsafe {
            core::ptr::write_volatile(dst, *src);
        }
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
        count = count.wrapping_sub(1);
    }
}
