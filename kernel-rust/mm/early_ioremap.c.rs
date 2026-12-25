// SPDX-License-Identifier: GPL-2.0
//! mm/early_ioremap.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - CONFIG_MMU=y, x86-64 fixmap layout: FIXADDR_TOP=0xffffffffff7ff000,
//!   FIX_BTMAP_BEGIN=1535, NR_FIX_BTMAPS=64, FIX_BTMAPS_SLOTS=8.
//! - CONFIG_BUG is off: WARN/WARN_ON warning machinery emits no object code,
//!   while the condition values used for control flow remain exact.
//! - x86 __late_set_fixmap/__late_clear_fixmap resolve to native_set_fixmap
//!   in this configuration; otherwise __early_set_fixmap is used.
//! - early_memremap_pgprot_adjust is the trivial __weak fallback and is
//!   emitted in assembly so callers preserve weak-symbol interposition.
//! - KMSAN/KASAN/instrumentation and memzero/poison compositions are absent.
//! - All initdata, setup, initcall, string, and addressable metadata are
//!   emitted in their upstream sections and order.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

unsafe extern "C" {
    #[link_name = "slot_virt"]
    static mut slot_virt_storage: [u64; 8];
    #[link_name = "prev_size"]
    static mut prev_size_storage: [u64; 8];
    #[link_name = "prev_map"]
    static mut prev_map_storage: [u64; 8];
    #[link_name = "after_paging_init"]
    static mut after_paging_init_storage: c_int;
    #[link_name = "early_ioremap_debug"]
    static mut early_ioremap_debug_storage: c_int;

    #[link_name = "__func__.0"]
    static func_early_ioremap: u8;
    #[link_name = "__func__.1"]
    static func_early_iounmap: u8;
    #[link_name = "fmt_early_ioremap_dbg"]
    static fmt_map_dbg: u8;
    #[link_name = "fmt_early_iounmap_dbg"]
    static fmt_unmap_dbg: u8;

    fn early_memremap_pgprot_adjust(
        phys_addr: u64,
        size: c_ulong,
        prot: bindings::pgprot_t,
    ) -> bindings::pgprot_t;
}

const ENOMEM: c_int = 12;
const PAGE_SHIFT_C: c_ulong = 12;
const PAGE_SIZE_C: u64 = 0x1000;
const PAGE_MASK_C: u64 = !0xfff;
const NR_FIX_BTMAPS: u32 = 64;
const FIX_BTMAPS_SLOTS: usize = 8;
const FIX_BTMAP_BEGIN: u32 = 1535;
const FIXADDR_TOP: u64 = 0xffffffffff7ff000;
const MAX_MAP_CHUNK: c_ulong = (NR_FIX_BTMAPS as c_ulong) << PAGE_SHIFT_C;
const FIXMAP_PAGE_NORMAL_VAL: u64 = 0x8000000000000163;
const FIXMAP_PAGE_IO_VAL: u64 = 0x8000000000000163;
const FIXMAP_PAGE_RO_VAL: u64 = 0x8000000000000121;

// Exact static initdata layout:
//   slot_virt[8] at +0x00, prev_size[8] at +0x40, prev_map[8] at +0x80,
//   after_paging_init at +0xc0, early_ioremap_debug at +0xc4.
core::arch::global_asm!(
    ".section .init.data,\"aw\"",
    ".balign 32",
    "slot_virt:",
    ".zero 64",
    "prev_size:",
    ".zero 64",
    "prev_map:",
    ".zero 64",
    "after_paging_init:",
    ".long 0",
    "early_ioremap_debug:",
    ".long 0",
    ".previous",
    // Exact __func__ objects in .rodata.
    ".section .rodata,\"a\"",
    ".balign 16",
    "__func__.0:",
    ".asciz \"__early_ioremap\"",
    "__func__.1:",
    ".asciz \"early_iounmap\"",
    ".previous",
    // Exact mergeable printk strings, each beginning with KERN_WARNING (01 '4').
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "fmt_early_ioremap_dbg:",
    ".byte 1",
    ".asciz \"4%s(%pa, %08lx) [%d] => %08lx + %08lx\\n\"",
    "fmt_early_iounmap_dbg:",
    ".byte 1",
    ".asciz \"4%s(%p, %08lx) [%d]\\n\"",
    ".previous",
    // early_param name string.
    ".section .init.rodata,\"a\"",
    "__setup_str_early_ioremap_debug_setup:",
    ".asciz \"early_ioremap_debug\"",
    ".previous",
    // Static setup hook and late-init leak checker.  Both are local symbols,
    // exactly like the upstream static functions.
    ".section .init.text,\"ax\"",
    ".balign 16",
    ".type early_ioremap_debug_setup,@function",
    "early_ioremap_debug_setup:",
    "endbr64",
    "movl $1,early_ioremap_debug(%rip)",
    "xor %eax,%eax",
    "ret",
    ".size early_ioremap_debug_setup, .-early_ioremap_debug_setup",
    ".type check_early_ioremap_leak,@function",
    "check_early_ioremap_leak:",
    "endbr64",
    "xor %eax,%eax",
    "xor %edx,%edx",
    "1:",
    "cmpq $0,prev_map(,%rax,8)",
    "je 2f",
    "inc %edx",
    "2:",
    "inc %rax",
    "cmp $8,%rax",
    "jne 1b",
    "xor %eax,%eax",
    "test %edx,%edx",
    "setne %al",
    "ret",
    ".size check_early_ioremap_leak, .-check_early_ioremap_leak",
    // Trivial weak pgprot adjustment hook: return the third argument.
    ".weak early_memremap_pgprot_adjust",
    ".type early_memremap_pgprot_adjust,@function",
    "early_memremap_pgprot_adjust:",
    "endbr64",
    "mov %rdx,%rax",
    "ret",
    ".size early_memremap_pgprot_adjust, .-early_memremap_pgprot_adjust",
    ".previous",
    // late_initcall prel32 record.
    ".section .initcall7.init,\"a\"",
    "__initcall__kmod_early_ioremap__471_109_check_early_ioremap_leak7:",
    ".long check_early_ioremap_leak - .",
    ".previous",
    // early_param record: string pointer, function pointer, early=1, pad.
    ".section .init.setup,\"aw\"",
    ".balign 8",
    "__setup_early_ioremap_debug_setup:",
    ".quad __setup_str_early_ioremap_debug_setup",
    ".quad early_ioremap_debug_setup",
    ".long 1",
    ".long 0",
    ".previous",
    // __ADDRESSABLE(check_early_ioremap_leak), unique id 472.
    ".section .discard.addressable,\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_check_early_ioremap_leak_472:",
    ".quad check_early_ioremap_leak",
    ".previous",
    options(att_syntax),
);

#[inline(always)]
fn pgprot(val: u64) -> bindings::pgprot_t {
    bindings::pgprot_t { pgprot: val as usize }
}

#[inline(always)]
unsafe fn slot_virt_ptr() -> *mut u64 {
    core::ptr::addr_of_mut!(slot_virt_storage) as *mut u64
}

#[inline(always)]
unsafe fn prev_size_ptr() -> *mut u64 {
    core::ptr::addr_of_mut!(prev_size_storage) as *mut u64
}

#[inline(always)]
unsafe fn prev_map_ptr() -> *mut u64 {
    core::ptr::addr_of_mut!(prev_map_storage) as *mut u64
}

#[inline(always)]
unsafe fn after_paging_init() -> c_int {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(after_paging_init_storage)) }
}

#[inline(always)]
unsafe fn early_debug_enabled() -> c_int {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(early_ioremap_debug_storage)) }
}

#[inline(always)]
unsafe fn default_kernel_pte_mask() -> u64 {
    unsafe { bindings::__default_kernel_pte_mask as u64 }
}

/// memcpy lowered to the exact non-temporal-free byte REP MOVS form chosen by
/// the pristine object for this variable-length copy.
#[inline(always)]
unsafe fn memcpy_rep(dst: *mut u8, src: *const u8, len: c_ulong) {
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rsi") src => _,
            options(nostack, att_syntax),
        );
    }
}

/// Static internal implementation shared by the early mapping entry points.
///
/// # Safety
///
/// Init-time upstream contract; the fixmap slots and static arrays are valid.
#[no_mangle]
#[inline(never)]
#[link_section = ".init.text"]
pub unsafe extern "C" fn __early_ioremap(
    phys_addr_in: u64,
    size_in: c_ulong,
    prot_val: u64,
) -> *mut c_void {
    // Make the exact internal name hidden rather than globally preemptible;
    // upstream's symbol is file-local.  This emits no instructions.
    unsafe { core::arch::asm!(".hidden __early_ioremap", options(nostack, nomem, att_syntax)) };

    let mut slot: i32 = -1;
    for i in 0..FIX_BTMAPS_SLOTS {
        if unsafe { *prev_map_ptr().add(i) } == 0 {
            slot = i as i32;
            break;
        }
    }
    if slot < 0 {
        return core::ptr::null_mut();
    }

    // Don't allow wraparound or zero size; all arithmetic is unsigned.
    let size0 = size_in as u64;
    let last_addr = phys_addr_in.wrapping_add(size0).wrapping_sub(1);
    if size_in == 0 || last_addr < phys_addr_in {
        return core::ptr::null_mut();
    }

    let slot_idx = slot as usize;
    unsafe { *prev_size_ptr().add(slot_idx) = size_in as u64 };

    // Mappings have to be page-aligned.
    let offset = phys_addr_in & 0xfff;
    let mut phys_addr = phys_addr_in & PAGE_MASK_C;
    let end_aligned = last_addr
        .wrapping_add(1)
        .wrapping_add(PAGE_SIZE_C - 1)
        & PAGE_MASK_C;
    let size = end_aligned.wrapping_sub(phys_addr);

    // Mappings have to fit in the FIX_BTMAP area.
    let mut nrpages = (size >> PAGE_SHIFT_C) as u32;
    if nrpages > NR_FIX_BTMAPS {
        return core::ptr::null_mut();
    }

    if unsafe { early_debug_enabled() } != 0 {
        let sv = unsafe { *slot_virt_ptr().add(slot_idx) };
        unsafe {
            bindings::_printk(
                core::ptr::addr_of!(fmt_map_dbg) as *const u8,
                core::ptr::addr_of!(func_early_ioremap) as *const u8,
                core::ptr::addr_of!(phys_addr),
                size as c_ulong,
                slot,
                sv,
                offset as c_ulong,
            );
            bindings::dump_stack();
        }
    }

    // Ok, go for it.
    let mut idx = (FIX_BTMAP_BEGIN as i32).wrapping_sub((NR_FIX_BTMAPS as i32).wrapping_mul(slot));
    while nrpages > 0 {
        if unsafe { after_paging_init() } != 0 {
            unsafe {
                bindings::native_set_fixmap(idx as u32, phys_addr, pgprot(prot_val));
            }
        } else {
            unsafe {
                bindings::__early_set_fixmap(idx as u32, phys_addr, pgprot(prot_val));
            }
        }
        phys_addr = phys_addr.wrapping_add(PAGE_SIZE_C);
        idx = idx.wrapping_sub(1);
        nrpages = nrpages.wrapping_sub(1);
    }

    let ret = offset.wrapping_add(unsafe { *slot_virt_ptr().add(slot_idx) });
    unsafe { *prev_map_ptr().add(slot_idx) = ret };
    ret as *mut c_void
}

/// early_ioremap_reset — mark that late/native fixmap writes must be used.
///
/// # Safety
///
/// Init-time architecture hook.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn early_ioremap_reset() {
    unsafe { after_paging_init_storage = 1 };
}

/// early_ioremap_setup — initialize the eight fixed slot virtual addresses.
///
/// # Safety
///
/// Init-time setup contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn early_ioremap_setup() {
    for i in 0..FIX_BTMAPS_SLOTS {
        // WARN_ON_ONCE(prev_map[i]) is object-empty in this configuration.
        let idx = FIX_BTMAP_BEGIN.wrapping_sub(NR_FIX_BTMAPS.wrapping_mul(i as u32));
        let virt = FIXADDR_TOP.wrapping_sub((idx as u64) << PAGE_SHIFT_C);
        unsafe { *slot_virt_ptr().add(i) = virt };
    }
}

/// early_iounmap — remove a slot mapping after exact slot/size validation.
///
/// # Safety
///
/// `addr`/`size` should describe a live early mapping; invalid inputs are
/// ignored exactly like upstream.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn early_iounmap(addr: *mut c_void, size: c_ulong) {
    let addr_u = addr as u64;
    let mut slot: i32 = -1;
    for i in 0..FIX_BTMAPS_SLOTS {
        if unsafe { *prev_map_ptr().add(i) } == addr_u {
            slot = i as i32;
            break;
        }
    }
    if slot < 0 {
        return;
    }
    let slot_idx = slot as usize;
    if unsafe { *prev_size_ptr().add(slot_idx) } != size as u64 {
        return;
    }

    if unsafe { early_debug_enabled() } != 0 {
        unsafe {
            bindings::_printk(
                core::ptr::addr_of!(fmt_unmap_dbg) as *const u8,
                core::ptr::addr_of!(func_early_iounmap) as *const u8,
                addr,
                size,
                slot,
            );
            bindings::dump_stack();
        }
    }

    let slot0_virt = FIXADDR_TOP.wrapping_sub((FIX_BTMAP_BEGIN as u64) << PAGE_SHIFT_C);
    if addr_u < slot0_virt {
        return;
    }

    let offset = addr_u & 0xfff;
    let mut nrpages = ((offset
        .wrapping_add(size as u64)
        .wrapping_add(PAGE_SIZE_C - 1)
        & PAGE_MASK_C)
        >> PAGE_SHIFT_C) as u32;
    let mut idx = (FIX_BTMAP_BEGIN as i32).wrapping_sub((NR_FIX_BTMAPS as i32).wrapping_mul(slot));
    while nrpages > 0 {
        if unsafe { after_paging_init() } != 0 {
            unsafe { bindings::native_set_fixmap(idx as u32, 0, pgprot(0)) };
        } else {
            unsafe { bindings::__early_set_fixmap(idx as u32, 0, pgprot(0)) };
        }
        idx = idx.wrapping_sub(1);
        nrpages = nrpages.wrapping_sub(1);
    }
    unsafe { *prev_map_ptr().add(slot_idx) = 0 };
}

/// Remap an IO device through the early fixmap area.
///
/// # Safety
///
/// Init-time mapping contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn early_ioremap(phys_addr: u64, size: c_ulong) -> *mut c_void {
    let prot = FIXMAP_PAGE_IO_VAL & unsafe { default_kernel_pte_mask() };
    unsafe { __early_ioremap(phys_addr, size, prot) }
}

/// Remap memory through early_memremap_pgprot_adjust.
///
/// # Safety
///
/// Init-time mapping contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn early_memremap(phys_addr: u64, size: c_ulong) -> *mut c_void {
    let initial = FIXMAP_PAGE_NORMAL_VAL & unsafe { default_kernel_pte_mask() };
    let prot = unsafe { early_memremap_pgprot_adjust(phys_addr, size, pgprot(initial)) };
    unsafe { __early_ioremap(phys_addr, size, prot.pgprot as u64) }
}

/// Read-only memory remapping variant.
///
/// # Safety
///
/// Init-time mapping contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn early_memremap_ro(phys_addr: u64, size: c_ulong) -> *mut c_void {
    let initial = FIXMAP_PAGE_RO_VAL & unsafe { default_kernel_pte_mask() };
    let prot = unsafe { early_memremap_pgprot_adjust(phys_addr, size, pgprot(initial)) };
    unsafe { __early_ioremap(phys_addr, size, prot.pgprot as u64) }
}

/// copy_from_early_mem — chunked copy using at most one full fixmap slot set.
///
/// # Safety
///
/// `dest` must be writable for `size` bytes.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn copy_from_early_mem(
    dest: *mut c_void,
    src: u64,
    size: c_ulong,
) -> c_int {
    let mut remaining = size;
    let mut src_pos = src;
    let mut dest_pos = dest as *mut u8;

    while remaining != 0 {
        let slop = src_pos & 0xfff;
        let mut clen = remaining;
        let chunk_limit = (MAX_MAP_CHUNK as u64).wrapping_sub(slop);
        if clen as u64 > chunk_limit {
            clen = chunk_limit as c_ulong;
        }
        let map_len = clen.wrapping_add(slop as c_ulong);
        let p = unsafe { early_memremap(src_pos & PAGE_MASK_C, map_len) };
        if p.is_null() {
            return -ENOMEM;
        }
        unsafe {
            memcpy_rep(
                dest_pos,
                (p as *mut u8).wrapping_add(slop as usize),
                clen,
            )
        };
        unsafe { early_memunmap(p, map_len) };
        dest_pos = dest_pos.wrapping_add(clen as usize);
        src_pos = src_pos.wrapping_add(clen as u64);
        remaining -= clen;
    }
    0
}

/// early_memunmap — exact early_iounmap forwarding wrapper.
///
/// # Safety
///
/// Same contract as early_iounmap.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn early_memunmap(addr: *mut c_void, size: c_ulong) {
    unsafe { early_iounmap(addr, size) };
}
