// SPDX-License-Identifier: GPL-2.0+
//! Source-level Rust implementation of lib/cmpxchg-emu.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::sync::atomic::{AtomicU32, Ordering};

#[repr(C)]
union U8_32 {
    b: [u8; 4],
    w: u32,
}

#[no_mangle]
pub unsafe extern "C" fn cmpxchg_emu_u8(p: *mut u8, old: usize, new: usize) -> usize {
    let addr = p as usize;
    let p32 = (addr & !0x3) as *mut u32;
    let i = addr & 0x3;
    let mut ret = core::ptr::read_volatile(p32);

    loop {
        let old32 = U8_32 { w: ret };
        let old_byte = *old32.b.get_unchecked(i);
        if old_byte != old as u8 {
            return old_byte as usize;
        }
        let mut new32 = U8_32 { w: old32.w };
        *new32.b.get_unchecked_mut(i) = new as u8;
        let atom = &*(p32 as *const AtomicU32);
        match atom.compare_exchange(old32.w, new32.w, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return old,
            Err(actual) => ret = actual,
        }
    }
}

kernel::export_c_symbol_gpl!(cmpxchg_emu_u8);
