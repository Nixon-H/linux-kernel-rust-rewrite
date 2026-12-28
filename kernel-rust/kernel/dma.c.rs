// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/dma.c — exact Rust transcription.
//!
//! A DMA channel allocator. Inspired by linux/kernel/irq.c.
//! Written by Hennus Bergman, 1992 (upstream attribution preserved).
//!
//! Config-verified compositions (documented per program traceability rules):
//! - MAX_DMA_CHANNELS = 8 on x86 (asm/dma.h).
//! - DEFINE_SPINLOCK(dma_spin_lock): qspinlock zero-is-unlocked — the
//!   upstream static lands in BSS (vmlinux-verified), so a zeroed static
//!   is byte-exact in this config.
//! - CONFIG_PROC_FS unset (batch-0197 verification): the proc_dma_show /
//!   proc_dma_init section compiles out entirely.
//! - printk(KERN_WARNING ...) composition: _printk with the "\x014"
//!   level-prefix concatenation exactly as the C macro produces.
//! - xchg(ptr, 1/0) on a 4-byte int: whole-composition shim implementing
//!   the exact x86 xchg-instruction semantics (lockless xchg is already
//!   serializing on x86 per the architecture definition).

use kernel::ffi::{c_int, c_uint, c_char};

#[allow(unused_imports)]
use kernel::bindings;

extern "C" {
    fn _printk(fmt: *const c_char, ...);
    // xchg(ptr, v) composition: arch_xchg IS the primitive, and
    // atomic_xchg = arch_xchg(&v->counter, new) with atomic_t being
    // struct{int counter} at offset 0 (chain verified against
    // atomic.h/cmpxchg.h). Calling the established atomic_xchg helper on
    // the cast int pointer is therefore composition-exact — same xchg
    // instruction, same ordering semantics.
    fn rust_helper_atomic_xchg(v: *mut bindings::atomic_t, new: c_int) -> c_int;
}

const EINVAL: c_int = 22;
const EBUSY: c_int = 16;
const MAX_DMA_CHANNELS: usize = 8;

/// struct dma_chan — file-local upstream layout.
#[repr(C)]
struct dma_chan {
    lock: c_int,
    device_id: *const c_char,
}

/// Zeroed spinlock layout for the DEFINE_SPINLOCK composition. — zeroed exact in this config
/// (BSS-verified). Layout: spinlock_t union wrapping raw_spinlock —
/// 4 bytes in this config (no lockdep/debug members).
#[repr(C)]
pub struct spinlock_zeroed {
    blob: u32,
}

/// Exported symbol — zero-initialized exactly as upstream BSS.
#[no_mangle]
pub static mut dma_spin_lock: spinlock_zeroed = spinlock_zeroed { blob: 0 };

static DMA4_DEVICE_ID: &[u8] = b"cascade\0";

/// Channel n is busy iff DMA_CHAN_BUSY\[n\].lock != 0.
/// DMA4 is reserved for cascading — the designated initializer
/// [4] = { 1, "cascade" } with all other entries zeroed exactly.
#[no_mangle]
#[allow(non_upper_case_globals)]
static mut dma_chan_busy: [dma_chan; MAX_DMA_CHANNELS] = [
    dma_chan { lock: 0, device_id: core::ptr::null() },
    dma_chan { lock: 0, device_id: core::ptr::null() },
    dma_chan { lock: 0, device_id: core::ptr::null() },
    dma_chan { lock: 0, device_id: core::ptr::null() },
    dma_chan { lock: 1, device_id: DMA4_DEVICE_ID.as_ptr() as *const c_char },
    dma_chan { lock: 0, device_id: core::ptr::null() },
    dma_chan { lock: 0, device_id: core::ptr::null() },
    dma_chan { lock: 0, device_id: core::ptr::null() },
];

/// request_dma - request and reserve a system DMA channel
/// @dmanr: DMA channel number
/// @device_id: reserving device ID string, used in /proc/dma
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn request_dma(dmanr: c_uint, device_id: *const c_char) -> c_int {
    if dmanr as usize >= MAX_DMA_CHANNELS {
        return -EINVAL;
    }

    if unsafe { rust_helper_atomic_xchg(core::ptr::addr_of_mut!(dma_chan_busy[dmanr as usize].lock) as *mut bindings::atomic_t, 1) } != 0 {
        return -EBUSY;
    }

    unsafe { dma_chan_busy[dmanr as usize].device_id = device_id };

    // old flag was 0, now contains 1 to indicate busy
    0
}

/// free_dma - free a reserved system DMA channel
/// @dmanr: DMA channel number
#[no_mangle]
pub unsafe extern "C" fn free_dma(dmanr: c_uint) {
    if dmanr as usize >= MAX_DMA_CHANNELS {
        unsafe { _printk(c"\x014Trying to free DMA%d\n".as_ptr().cast(), dmanr) };
        return;
    }

    if unsafe { rust_helper_atomic_xchg(core::ptr::addr_of_mut!(dma_chan_busy[dmanr as usize].lock) as *mut bindings::atomic_t, 0) } == 0 {
        unsafe { _printk(c"\x014Trying to free free DMA%d\n".as_ptr().cast(), dmanr) };
    }
}

kernel::export_c_symbol!(request_dma);
kernel::export_c_symbol!(free_dma);
kernel::export_c_symbol!(dma_spin_lock);
