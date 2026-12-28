// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `lib/iomap.c`.
//!
//! Generic IO port/MMIO accessors. x86 compositions object-verified:
//! - IO_COND dispatch: cmp $0x3ffff/jbe (mmio when port >= 0x40000),
//!   cmp $0x10000/jbe bad (pio when port > 0x10000); the dx-register
//!   truncation implements PIO_MASK — no explicit and upstream.
//! - port io: in/out (%dx) forms; mmio: volatile mov loads/stores.
//! - bad_io_access: static count.0 = 10 decrement + pr_err composition.
//! - kmsan_check_memory compiles out entirely in this config.

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::c_void;

const PIO_OFFSET: u64 = 0x10000;
const PIO_RESERVED: u64 = 0x40000;

// bad_io_access static count.0 — .data long 10 (object-verified)
core::arch::global_asm!(
    ".section .data, \"aw\"",
    ".balign 4",
    "count.0:",
    ".long 10",
    ".previous",
);
extern "C" {
    #[link_name = "count.0"]
    static bad_io_access_count: i32;
}

#[inline(never)]
unsafe fn bad_io_access(_port: u64, _access: *const u8) {
    unsafe {
        let c = core::ptr::read_volatile(&raw const bad_io_access_count);
        if c != 0 {
            core::ptr::write_volatile((&raw const bad_io_access_count) as *mut i32, c.wrapping_sub(1));
            // WARN(1, ...) compiles out entirely — CONFIG_BUG is not set.
        }
    }
}

#[inline(always)]
unsafe fn inb(port: u64) -> u8 {
    let v: u8;
    unsafe {
        core::arch::asm!("in (%dx),%al", in("dx") port as u16, out("al") v, options(att_syntax, nostack));
    }
    v
}
#[inline(always)]
unsafe fn inw(port: u64) -> u16 {
    let v: u16;
    unsafe {
        core::arch::asm!("in (%dx),%ax", in("dx") port as u16, out("ax") v, options(att_syntax, nostack));
    }
    v
}
#[inline(always)]
unsafe fn inl(port: u64) -> u32 {
    let v: u32;
    unsafe {
        core::arch::asm!("in (%dx),%eax", in("dx") port as u16, out("eax") v, options(att_syntax, nostack));
    }
    v
}
#[inline(always)]
unsafe fn outb(v: u8, port: u64) {
    unsafe {
        core::arch::asm!("out %al,(%dx)", in("al") v, in("dx") port as u16, options(att_syntax, nostack));
    }
}
#[inline(always)]
unsafe fn outw(v: u16, port: u64) {
    unsafe {
        core::arch::asm!("out %ax,(%dx)", in("ax") v, in("dx") port as u16, options(att_syntax, nostack));
    }
}
#[inline(always)]
unsafe fn outl(v: u32, port: u64) {
    unsafe {
        core::arch::asm!("out %eax,(%dx)", in("eax") v, in("dx") port as u16, options(att_syntax, nostack));
    }
}
#[inline(always)]
unsafe fn readb(p: *const u8) -> u8 { unsafe { core::ptr::read_volatile(p) } }
#[inline(always)]
unsafe fn readw(p: *const u16) -> u16 { unsafe { core::ptr::read_volatile(p) } }
#[inline(always)]
unsafe fn readl(p: *const u32) -> u32 { unsafe { core::ptr::read_volatile(p) } }
#[inline(always)]
unsafe fn readq(p: *const u64) -> u64 { unsafe { core::ptr::read_volatile(p) } }
#[inline(always)]
unsafe fn writeb(v: u8, p: *mut u8) { unsafe { core::ptr::write_volatile(p, v) } }
#[inline(always)]
unsafe fn writew(v: u16, p: *mut u16) { unsafe { core::ptr::write_volatile(p, v) } }
#[inline(always)]
unsafe fn writel(v: u32, p: *mut u32) { unsafe { core::ptr::write_volatile(p, v) } }
#[inline(always)]
unsafe fn writeq(v: u64, p: *mut u64) { unsafe { core::ptr::write_volatile(p, v) } }

// — ioread family: IO_COND dispatch object-verified —————————————————————

/// ioread8 — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread8(addr: *const c_void) -> u32 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return readb(addr as *const u8) as u32;
        } else if port > PIO_OFFSET {
            return inb(port) as u32;
        } else {
            bad_io_access(port, c"inb".as_ptr() as *const u8);
        }
        0xff
    }
}

/// ioread16 — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread16(addr: *const c_void) -> u32 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return readw(addr as *const u16) as u32;
        } else if port > PIO_OFFSET {
            return inw(port) as u32;
        } else {
            bad_io_access(port, c"inw".as_ptr() as *const u8);
        }
        0xffff
    }
}

/// ioread16be — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread16be(addr: *const c_void) -> u32 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return (readw(addr as *const u16)).swap_bytes() as u32;
        } else if port > PIO_OFFSET {
            return (inw(port)).swap_bytes() as u32;
        } else {
            bad_io_access(port, c"pio_read16be".as_ptr() as *const u8);
        }
        0xffff
    }
}

/// ioread32 — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread32(addr: *const c_void) -> u32 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return readl(addr as *const u32);
        } else if port > PIO_OFFSET {
            return inl(port);
        } else {
            bad_io_access(port, c"inl".as_ptr() as *const u8);
        }
        0xffffffff
    }
}

/// ioread32be — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread32be(addr: *const c_void) -> u32 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return (readl(addr as *const u32)).swap_bytes();
        } else if port > PIO_OFFSET {
            return (inl(port)).swap_bytes();
        } else {
            bad_io_access(port, c"pio_read32be".as_ptr() as *const u8);
        }
        0xffffffff
    }
}

// — 64-bit lo_hi/hi_lo families ——————————————————————————————————————————

/// __ioread64_lo_hi — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ioread64_lo_hi(addr: *const c_void) -> u64 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return readq(addr as *const u64);
        } else if port > PIO_OFFSET {
            let lo = inl(port) as u64;
            let hi = inl(port + 4) as u64;
            return lo | (hi << 32);
        } else {
            bad_io_access(port, c"pio_read64_lo_hi".as_ptr() as *const u8);
        }
        0xffffffffffffffff
    }
}

/// __ioread64_hi_lo — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ioread64_hi_lo(addr: *const c_void) -> u64 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return readq(addr as *const u64);
        } else if port > PIO_OFFSET {
            let hi = inl(port + 4) as u64;
            let lo = inl(port) as u64;
            return lo | (hi << 32);
        } else {
            bad_io_access(port, c"pio_read64_hi_lo".as_ptr() as *const u8);
        }
        0xffffffffffffffff
    }
}

/// __ioread64be_lo_hi — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ioread64be_lo_hi(addr: *const c_void) -> u64 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return (readq(addr as *const u64)).swap_bytes();
        } else if port > PIO_OFFSET {
            let lo = (inl(port + 4)).swap_bytes() as u64;
            let hi = (inl(port)).swap_bytes() as u64;
            return lo | (hi << 32);
        } else {
            bad_io_access(port, c"pio_read64be_lo_hi".as_ptr() as *const u8);
        }
        0xffffffffffffffff
    }
}

/// __ioread64be_hi_lo — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __ioread64be_hi_lo(addr: *const c_void) -> u64 {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            return (readq(addr as *const u64)).swap_bytes();
        } else if port > PIO_OFFSET {
            let hi = (inl(port)).swap_bytes() as u64;
            let lo = (inl(port + 4)).swap_bytes() as u64;
            return lo | (hi << 32);
        } else {
            bad_io_access(port, c"pio_read64be_hi_lo".as_ptr() as *const u8);
        }
        0xffffffffffffffff
    }
}

// — iowrite family ———————————————————————————————————————————————————————

/// iowrite8 — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite8(val: u8, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writeb(val, addr as *mut u8);
        } else if port > PIO_OFFSET {
            outb(val, port);
        } else {
            bad_io_access(port, c"outb".as_ptr() as *const u8);
        }
    }
}

/// iowrite16 — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite16(val: u16, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writew(val, addr as *mut u16);
        } else if port > PIO_OFFSET {
            outw(val, port);
        } else {
            bad_io_access(port, c"outw".as_ptr() as *const u8);
        }
    }
}

/// iowrite16be — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite16be(val: u16, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writew(val.swap_bytes(), addr as *mut u16);
        } else if port > PIO_OFFSET {
            outw(val.swap_bytes(), port);
        } else {
            bad_io_access(port, c"pio_write16be".as_ptr() as *const u8);
        }
    }
}

/// iowrite32 — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite32(val: u32, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writel(val, addr as *mut u32);
        } else if port > PIO_OFFSET {
            outl(val, port);
        } else {
            bad_io_access(port, c"outl".as_ptr() as *const u8);
        }
    }
}

/// iowrite32be — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite32be(val: u32, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writel(val.swap_bytes(), addr as *mut u32);
        } else if port > PIO_OFFSET {
            outl(val.swap_bytes(), port);
        } else {
            bad_io_access(port, c"pio_write32be".as_ptr() as *const u8);
        }
    }
}

// — 64-bit writes ————————————————————————————————————————————————————————

/// __iowrite64_lo_hi — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __iowrite64_lo_hi(val: u64, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writeq(val, addr as *mut u64);
        } else if port > PIO_OFFSET {
            outl(val as u32, port);
            outl((val >> 32) as u32, port + 4);
        } else {
            bad_io_access(port, c"pio_write64_lo_hi".as_ptr() as *const u8);
        }
    }
}

/// __iowrite64_hi_lo — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __iowrite64_hi_lo(val: u64, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writeq(val, addr as *mut u64);
        } else if port > PIO_OFFSET {
            outl((val >> 32) as u32, port + 4);
            outl(val as u32, port);
        } else {
            bad_io_access(port, c"pio_write64_hi_lo".as_ptr() as *const u8);
        }
    }
}

/// __iowrite64be_lo_hi — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __iowrite64be_lo_hi(val: u64, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writeq(val.swap_bytes(), addr as *mut u64);
        } else if port > PIO_OFFSET {
            outl((val as u32).swap_bytes(), port + 4);
            outl(((val >> 32) as u32).swap_bytes(), port);
        } else {
            bad_io_access(port, c"pio_write64be_lo_hi".as_ptr() as *const u8);
        }
    }
}

/// __iowrite64be_hi_lo — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn __iowrite64be_hi_lo(val: u64, addr: *mut c_void) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            writeq(val.swap_bytes(), addr as *mut u64);
        } else if port > PIO_OFFSET {
            outl(((val >> 32) as u32).swap_bytes(), port);
            outl((val as u32).swap_bytes(), port + 4);
        } else {
            bad_io_access(port, c"pio_write64be_hi_lo".as_ptr() as *const u8);
        }
    }
}

// — rep (repeat) family: rep-string pio + loop mmio compositions object-verified —

#[inline(always)]
unsafe fn insb_rep(port: u64, dst: *mut u8, count: u64) {
    unsafe {
        core::arch::asm!(
            "rep insb (%dx),%es:(%rdi)",
            in("dx") port as u16,
            inout("rdi") dst => _,
            inout("rcx") count => _,
            options(att_syntax, nostack)
        );
    }
}
#[inline(always)]
unsafe fn insw_rep(port: u64, dst: *mut u16, count: u64) {
    unsafe {
        core::arch::asm!(
            "rep insw (%dx),%es:(%rdi)",
            in("dx") port as u16,
            inout("rdi") dst => _,
            inout("rcx") count => _,
            options(att_syntax, nostack)
        );
    }
}
#[inline(always)]
unsafe fn insl_rep(port: u64, dst: *mut u32, count: u64) {
    unsafe {
        core::arch::asm!(
            "rep insl (%dx),%es:(%rdi)",
            in("dx") port as u16,
            inout("rdi") dst => _,
            inout("rcx") count => _,
            options(att_syntax, nostack)
        );
    }
}
#[inline(always)]
unsafe fn outsb_rep(port: u64, src: *const u8, count: u64) {
    unsafe {
        core::arch::asm!(
            "rep outsb %es:(%rsi),(%dx)",
            in("dx") port as u16,
            inout("rsi") src => _,
            inout("rcx") count => _,
            options(att_syntax, nostack)
        );
    }
}
#[inline(always)]
unsafe fn outsw_rep(port: u64, src: *const u16, count: u64) {
    unsafe {
        core::arch::asm!(
            "rep outsw %es:(%rsi),(%dx)",
            in("dx") port as u16,
            inout("rsi") src => _,
            inout("rcx") count => _,
            options(att_syntax, nostack)
        );
    }
}
#[inline(always)]
unsafe fn outsl_rep(port: u64, src: *const u32, count: u64) {
    unsafe {
        core::arch::asm!(
            "rep outsl %es:(%rsi),(%dx)",
            in("dx") port as u16,
            inout("rsi") src => _,
            inout("rcx") count => _,
            options(att_syntax, nostack)
        );
    }
}

#[inline(always)]
unsafe fn mmio_insb(addr: *const u8, mut dst: *mut u8, count: i32) {
    unsafe {
        let mut count = count;
        loop {
            count = count.wrapping_sub(1);
            if count < 0 { break; }
            let data = core::ptr::read_volatile(addr);
            core::ptr::write_volatile(dst, data);
            dst = dst.add(1);
        }
    }
}
#[inline(always)]
unsafe fn mmio_insw(addr: *const u16, mut dst: *mut u16, count: i32) {
    unsafe {
        let mut count = count;
        loop {
            count = count.wrapping_sub(1);
            if count < 0 { break; }
            let data = core::ptr::read_volatile(addr);
            core::ptr::write_volatile(dst, data);
            dst = dst.add(1);
        }
    }
}
#[inline(always)]
unsafe fn mmio_insl(addr: *const u32, mut dst: *mut u32, count: i32) {
    unsafe {
        let mut count = count;
        loop {
            count = count.wrapping_sub(1);
            if count < 0 { break; }
            let data = core::ptr::read_volatile(addr);
            core::ptr::write_volatile(dst, data);
            dst = dst.add(1);
        }
    }
}
#[inline(always)]
unsafe fn mmio_outsb(addr: *mut u8, mut src: *const u8, count: i32) {
    unsafe {
        let mut count = count;
        loop {
            count = count.wrapping_sub(1);
            if count < 0 { break; }
            core::ptr::write_volatile(addr, core::ptr::read_volatile(src));
            src = src.add(1);
        }
    }
}
#[inline(always)]
unsafe fn mmio_outsw(addr: *mut u16, mut src: *const u16, count: i32) {
    unsafe {
        let mut count = count;
        loop {
            count = count.wrapping_sub(1);
            if count < 0 { break; }
            core::ptr::write_volatile(addr, core::ptr::read_volatile(src));
            src = src.add(1);
        }
    }
}
#[inline(always)]
unsafe fn mmio_outsl(addr: *mut u32, mut src: *const u32, count: i32) {
    unsafe {
        let mut count = count;
        loop {
            count = count.wrapping_sub(1);
            if count < 0 { break; }
            core::ptr::write_volatile(addr, core::ptr::read_volatile(src));
            src = src.add(1);
        }
    }
}

/// ioread8_rep — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread8_rep(addr: *const c_void, dst: *mut c_void, count: u64) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            mmio_insb(addr as *const u8, dst as *mut u8, count as i32);
        } else if port > PIO_OFFSET {
            insb_rep(port, dst as *mut u8, count);
        } else {
            bad_io_access(port, c"insb".as_ptr() as *const u8);
        }
    }
}

/// ioread16_rep — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread16_rep(addr: *const c_void, dst: *mut c_void, count: u64) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            mmio_insw(addr as *const u16, dst as *mut u16, count as i32);
        } else if port > PIO_OFFSET {
            insw_rep(port, dst as *mut u16, count);
        } else {
            bad_io_access(port, c"insw".as_ptr() as *const u8);
        }
    }
}

/// ioread32_rep — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioread32_rep(addr: *const c_void, dst: *mut c_void, count: u64) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            mmio_insl(addr as *const u32, dst as *mut u32, count as i32);
        } else if port > PIO_OFFSET {
            insl_rep(port, dst as *mut u32, count);
        } else {
            bad_io_access(port, c"insl".as_ptr() as *const u8);
        }
    }
}

/// iowrite8_rep — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite8_rep(addr: *mut c_void, src: *const c_void, count: u64) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            mmio_outsb(addr as *mut u8, src as *const u8, count as i32);
        } else if port > PIO_OFFSET {
            outsb_rep(port, src as *const u8, count);
        } else {
            bad_io_access(port, c"outsb".as_ptr() as *const u8);
        }
    }
}

/// iowrite16_rep — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite16_rep(addr: *mut c_void, src: *const c_void, count: u64) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            mmio_outsw(addr as *mut u16, src as *const u16, count as i32);
        } else if port > PIO_OFFSET {
            outsw_rep(port, src as *const u16, count);
        } else {
            bad_io_access(port, c"outsw".as_ptr() as *const u8);
        }
    }
}

/// iowrite32_rep — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn iowrite32_rep(addr: *mut c_void, src: *const c_void, count: u64) {
    unsafe {
        let port = addr as u64;
        if port >= PIO_RESERVED {
            mmio_outsl(addr as *mut u32, src as *const u32, count as i32);
        } else if port > PIO_OFFSET {
            outsl_rep(port, src as *const u32, count);
        } else {
            bad_io_access(port, c"outsl".as_ptr() as *const u8);
        }
    }
}

// — ioport_map/unmap: arithmetic-only cookies ————————————————————————————

/// ioport_map — object-verified transcription.
#[no_mangle]
pub unsafe extern "C" fn ioport_map(port: u64, _nr: u32) -> *mut c_void {
    if port > 0xffff {
        return core::ptr::null_mut();
    }
    (port + PIO_OFFSET) as *mut c_void
}

/// ioport_unmap — object-verified transcription (nothing to do).
#[no_mangle]
pub unsafe extern "C" fn ioport_unmap(_addr: *mut c_void) {}

// Export records + addressable anchors in one ordered global_asm block,
// replicating the byte-exact-verified emission shape (hooks precedent).
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_ioread8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread8",
    "__export_symbol_ioread16:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread16",
    "__export_symbol_ioread16be:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread16be",
    "__export_symbol_ioread32:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread32",
    "__export_symbol_ioread32be:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread32be",
    "__export_symbol___ioread64_lo_hi:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __ioread64_lo_hi",
    "__export_symbol___ioread64_hi_lo:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __ioread64_hi_lo",
    "__export_symbol___ioread64be_lo_hi:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __ioread64be_lo_hi",
    "__export_symbol___ioread64be_hi_lo:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __ioread64be_hi_lo",
    "__export_symbol_iowrite8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite8",
    "__export_symbol_iowrite16:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite16",
    "__export_symbol_iowrite16be:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite16be",
    "__export_symbol_iowrite32:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite32",
    "__export_symbol_iowrite32be:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite32be",
    "__export_symbol___iowrite64_lo_hi:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __iowrite64_lo_hi",
    "__export_symbol___iowrite64_hi_lo:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __iowrite64_hi_lo",
    "__export_symbol___iowrite64be_lo_hi:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __iowrite64be_lo_hi",
    "__export_symbol___iowrite64be_hi_lo:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __iowrite64be_hi_lo",
    "__export_symbol_ioread8_rep:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread8_rep",
    "__export_symbol_ioread16_rep:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread16_rep",
    "__export_symbol_ioread32_rep:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioread32_rep",
    "__export_symbol_iowrite8_rep:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite8_rep",
    "__export_symbol_iowrite16_rep:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite16_rep",
    "__export_symbol_iowrite32_rep:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad iowrite32_rep",
    "__export_symbol_ioport_map:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioport_map",
    "__export_symbol_ioport_unmap:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ioport_unmap",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_ioread8_100:",
    ".quad ioread8",
    "__UNIQUE_ID_addressable_ioread16_101:",
    ".quad ioread16",
    "__UNIQUE_ID_addressable_ioread16be_102:",
    ".quad ioread16be",
    "__UNIQUE_ID_addressable_ioread32_103:",
    ".quad ioread32",
    "__UNIQUE_ID_addressable_ioread32be_104:",
    ".quad ioread32be",
    "__UNIQUE_ID_addressable___ioread64_lo_hi_105:",
    ".quad __ioread64_lo_hi",
    "__UNIQUE_ID_addressable___ioread64_hi_lo_106:",
    ".quad __ioread64_hi_lo",
    "__UNIQUE_ID_addressable___ioread64be_lo_hi_107:",
    ".quad __ioread64be_lo_hi",
    "__UNIQUE_ID_addressable___ioread64be_hi_lo_108:",
    ".quad __ioread64be_hi_lo",
    "__UNIQUE_ID_addressable_iowrite8_109:",
    ".quad iowrite8",
    "__UNIQUE_ID_addressable_iowrite16_110:",
    ".quad iowrite16",
    "__UNIQUE_ID_addressable_iowrite16be_111:",
    ".quad iowrite16be",
    "__UNIQUE_ID_addressable_iowrite32_112:",
    ".quad iowrite32",
    "__UNIQUE_ID_addressable_iowrite32be_113:",
    ".quad iowrite32be",
    "__UNIQUE_ID_addressable___iowrite64_lo_hi_114:",
    ".quad __iowrite64_lo_hi",
    "__UNIQUE_ID_addressable___iowrite64_hi_lo_115:",
    ".quad __iowrite64_hi_lo",
    "__UNIQUE_ID_addressable___iowrite64be_lo_hi_116:",
    ".quad __iowrite64be_lo_hi",
    "__UNIQUE_ID_addressable___iowrite64be_hi_lo_117:",
    ".quad __iowrite64be_hi_lo",
    "__UNIQUE_ID_addressable_ioread8_rep_118:",
    ".quad ioread8_rep",
    "__UNIQUE_ID_addressable_ioread16_rep_119:",
    ".quad ioread16_rep",
    "__UNIQUE_ID_addressable_ioread32_rep_120:",
    ".quad ioread32_rep",
    "__UNIQUE_ID_addressable_iowrite8_rep_121:",
    ".quad iowrite8_rep",
    "__UNIQUE_ID_addressable_iowrite16_rep_122:",
    ".quad iowrite16_rep",
    "__UNIQUE_ID_addressable_iowrite32_rep_123:",
    ".quad iowrite32_rep",
    "__UNIQUE_ID_addressable_ioport_map_124:",
    ".quad ioport_map",
    "__UNIQUE_ID_addressable_ioport_unmap_125:",
    ".quad ioport_unmap",
    ".previous",
);
