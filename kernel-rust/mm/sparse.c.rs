// SPDX-License-Identifier: GPL-2.0
//! mm/sparse.c — exact Rust transcription.
//!
//! Config-verified compositions (CONFIG_SPARSEMEM_EXTREME=y,
//! CONFIG_SPARSEMEM_VMEMMAP=y, CONFIG_NUMA off, CONFIG_MEMORY_HOTPLUG off,
//! CONFIG_ZONE_DEVICE off, CONFIG_PGTABLE_LEVELS=5):
//! - mem_section is a `struct mem_section **` pointer; sizeof(mem_section)=16,
//!   SECTIONS_PER_ROOT=256, SECTION_NR_TO_ROOT shift 8, root mask 0xff.
//! - MAX_PHYSMEM_BITS is the runtime pgtable_l5_enabled() ternary
//!   (cpu_feature_enabled(X86_FEATURE_LA57=528)): NR_SECTION_ROOTS is
//!   0x20000 vs 0x800, memblocks_present size 0x100000 vs 0x4000, and
//!   max_sparsemem_pfn 1<<40 vs 1<<34.  Each use site is the exact x86
//!   alternative composition: oldinstr `jmp 6f` into .altinstr_aux, ALWAYS
//!   (117) replacement `jmp t_no`, LA57 (528) empty replacement, and the
//!   testb $1, boot_cpu_data+0x6d aux probe.
//! - CONFIG_BUG is off: WARN_ON_ONCE/VM_WARN_ON_ONCE vanish entirely, but
//!   x86 BUG() is the unconditional bare ud2, so the BUG_ON in
//!   sparse_init_early_section survives as a lone ud2 guard.
//! - panic() strings have no KERN_SOH prefix (direct panic, not printk).
//! - mem_section_usage_size()=0x28, memmap boot pages per section=0x200,
//!   kzalloc_node(0x1000) resolves to the 4K kmalloc cache at
//!   kmalloc_caches+0x60 with GFP 0xdc0.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::ffi::{c_int, c_ulong, c_void};

unsafe extern "C" {
    fn slab_is_available() -> bool;
    fn __kmalloc_cache_node_noprof(
        s: *mut c_void,
        gfpflags: c_ulong,
        node: c_int,
        size: c_ulong,
    ) -> *mut c_void;
    fn memblock_alloc_try_nid(
        size: c_ulong,
        align: c_ulong,
        min_addr: c_ulong,
        max_addr: c_ulong,
        nid: c_int,
    ) -> *mut c_void;
    fn __memblock_alloc_or_panic(
        size: c_ulong,
        align: c_ulong,
        func: *const u8,
    ) -> *mut c_void;
    fn panic(fmt: *const u8, ...) -> !;
    fn __next_mem_pfn_range(
        idx: *mut c_int,
        nid: c_int,
        out_start_pfn: *mut c_ulong,
        out_end_pfn: *mut c_ulong,
        out_nid: *mut c_int,
    );
    fn memmap_boot_pages_add(pages: c_ulong);
    fn __populate_section_memmap(
        pfn: c_ulong,
        nr_pages: c_ulong,
        nid: c_int,
        altmap: *mut c_void,
        pgmap: *mut c_void,
    ) -> *mut c_void;
    fn sparse_init_subsection_map();

    #[link_name = "mem_section"]
    static mut mem_section_storage: c_ulong;
    #[link_name = "__highest_present_section_nr"]
    static mut highest_present_section_nr_storage: c_ulong;
    #[link_name = "sparse_usagebuf"]
    static mut sparse_usagebuf_storage: *mut c_void;
    #[link_name = "sparse_usagebuf_end"]
    static mut sparse_usagebuf_end_storage: *mut c_void;
    #[link_name = "__func__.0"]
    static func_memblocks_present: u8;
    #[link_name = "__func__.1"]
    static func_sparse_index_alloc: u8;
    #[link_name = "fmt_sparse_index_alloc"]
    static fmt_index_alloc: u8;
    #[link_name = "fmt_sparse_usemap"]
    static fmt_usemap: u8;
    #[link_name = "fmt_sparse_memmap"]
    static fmt_memmap: u8;
}

const ENOMEM: c_int = 12;
const GFP_KERNEL_ZERO: c_ulong = 0xdc0;
const SMP_CACHE_BYTES: c_ulong = 0x40;
const SECTION_ARRAY_SIZE: c_ulong = 0x1000;
const MEM_SECTION_USAGE_SIZE: c_ulong = 0x28;
const PAGES_PER_SECTION: c_ulong = 0x8000;
const PFN_SECTION_SHIFT: c_ulong = 15;
const PAGE_SECTION_MASK: c_ulong = 0xffffffffffff8000;
const SECTION_MARKED_PRESENT: c_ulong = 0x1;
const SECTION_HAS_MEM_MAP: c_ulong = 0x2;
const SECTION_IS_ONLINE: c_ulong = 0x4;
const SECTION_IS_EARLY: c_ulong = 0x8;
const SECTION_NID_SHIFT: c_ulong = 4;
const SECTION_MAP_MASK: c_ulong = !0xf;
const MEMBLOCK_BOOT_PAGES_PER_SECTION: c_ulong = 0x200;

/// cpu_feature_enabled(X86_FEATURE_LA57) — exact x86 alternative
/// composition.  The oldinstr `jmp 6f` enters .altinstr_aux where
/// `testb $1, boot_cpu_data+0x6d` probes the capability byte; the ALWAYS
/// replacement is `jmp t_no` and the LA57 replacement is empty, matching
/// upstream byte for byte in .altinstructions/.altinstr_replacement/
/// .altinstr_aux/.discard.annotate_data.  The boolean result is
/// materialized inside the composition because Rust has no asm-goto label
/// escaping into structured control flow with the upstream layout.
#[inline(always)]
unsafe fn pgtable_l5_enabled() -> bool {
    let out: u64;
    unsafe {
    core::arch::asm!(
        // Main text: oldinstr.
        "771:",
        "jmp 6f",
        "772:",
        "# ALT: padding",
        ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90",
        "773:",
        // Entry 1: X86_FEATURE_ALWAYS (117), replacement `jmp t_no`.
        ".pushsection .altinstructions, \"aM\", @progbits, 14",
        ".long 771b - .",
        ".long 774f - .",
        ".4byte 117",
        ".byte 773b-771b",
        ".byte 775f-774f",
        ".popsection",
        ".pushsection .altinstr_replacement, \"ax\"",
        "912:",
        ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
        ".long 912b - ., 1",
        ".popsection",
        "# ALT: replacement",
        "774:",
        "jmp 81f",
        "775:",
        ".popsection",
        // Entry 2: X86_FEATURE_LA57 (528), empty replacement.
        ".pushsection .altinstructions, \"aM\", @progbits, 14",
        ".long 771b - .",
        ".long 774f - .",
        ".4byte 528",
        ".byte 773b-771b",
        ".byte 775f-774f",
        ".popsection",
        ".pushsection .altinstr_replacement, \"ax\"",
        "912:",
        ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
        ".long 912b - ., 1",
        ".popsection",
        "# ALT: replacement",
        "774:",
        "775:",
        ".popsection",
        // Aux probe.
        ".pushsection .altinstr_aux,\"ax\"",
        "6:",
        "912:",
        ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
        ".long 912b - ., 1",
        ".popsection",
        "testb $1, boot_cpu_data+0x72(%rip)",
        "jnz 80f",
        "jmp 81f",
        ".popsection",
        // Main text results: yes at the fallthrough position.
        "80:",
        "mov $1, %eax",
        "jmp 82f",
        "81:",
        "xor %eax, %eax",
        "82:",
        out("rax") out,
        options(nostack, att_syntax),
    );
    }
    out != 0
}

/// __nr_to_section — outlined in .text.unlikely exactly like upstream.
#[inline(never)]
#[link_section = ".text.unlikely"]
#[inline(never)]
#[no_mangle]
unsafe fn __nr_to_section(nr: c_ulong) -> *mut c_ulong {
    let root = nr >> 8;
    let nr_roots: c_ulong = if unsafe { pgtable_l5_enabled() } {
        0x20000
    } else {
        0x800
    };
    if root >= nr_roots {
        return core::ptr::null_mut();
    }
    let base = unsafe { mem_section_storage } as *mut c_ulong;
    if base.is_null() {
        return core::ptr::null_mut();
    }
    let inner = unsafe { *base.wrapping_add(root as usize) };
    if inner == 0 {
        return core::ptr::null_mut();
    }
    // &mem_section[root][nr & SECTION_ROOT_MASK]: index scales by 16 bytes.
    inner.wrapping_add((nr & 0xff).wrapping_mul(16) as usize) as *mut c_ulong
}

/// present_section test on the first quad.
#[inline(always)]
unsafe fn present_section(section: *const c_ulong) -> bool {
    !section.is_null() && (unsafe { *section } & SECTION_MARKED_PRESENT) != 0
}

/// next_present_section_nr — outlined in .text.unlikely like upstream.
#[inline(never)]
#[link_section = ".text.unlikely"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn next_present_section_nr(mut section_nr: c_ulong) -> c_ulong {
    loop {
        section_nr = section_nr.wrapping_add(1);
        if !(section_nr <= unsafe { highest_present_section_nr_storage }) {
            break;
        }
        if unsafe { present_section(__nr_to_section(section_nr)) } {
            return section_nr;
        }
    }
    c_ulong::MAX
}

#[inline(always)]
unsafe fn first_present_section_nr() -> c_ulong {
    unsafe { next_present_section_nr(c_ulong::MAX) }
}

/// sparse_index_alloc — noinline __ref composition.
#[inline(never)]
#[link_section = ".ref.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn sparse_index_alloc(nid: c_int) -> *mut c_void {
    if unsafe { slab_is_available() } {
        let cache = unsafe {
            let base = &kmalloc_caches_base as *const u8;
            (base.wrapping_add(0x60)) as *const c_ulong
        };
        let cache_ptr = unsafe { *cache } as *mut c_void;
        return unsafe {
            __kmalloc_cache_node_noprof(cache_ptr, GFP_KERNEL_ZERO, nid, SECTION_ARRAY_SIZE)
        };
    }
    let section = unsafe { memblock_alloc_try_nid(SECTION_ARRAY_SIZE, SMP_CACHE_BYTES, 0, 0, nid) };
    if section.is_null() {
        unsafe {
            panic(
                &fmt_index_alloc as *const u8,
                &func_sparse_index_alloc as *const u8,
                SECTION_ARRAY_SIZE,
                nid,
            )
        };
    }
    section
}

unsafe extern "C" {
    #[link_name = "kmalloc_caches"]
    static kmalloc_caches_base: u8;
}

/// int __meminit sparse_index_init(unsigned long section_nr, int nid)
///
/// # Safety
///
/// Early-init memory model setup, exact upstream semantics.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn sparse_index_init(section_nr: c_ulong, nid: c_int) -> c_int {
    let root = section_nr >> 8;
    let base = unsafe { mem_section_storage } as *mut c_ulong;
    if unsafe { *base.wrapping_add(root as usize) } != 0 {
        return 0;
    }
    let section = unsafe { sparse_index_alloc(nid) };
    if section.is_null() {
        return -ENOMEM;
    }
    let base2 = unsafe { mem_section_storage } as *mut c_ulong;
    unsafe { *base2.wrapping_add(root as usize) = section as c_ulong };
    0
}

/// unsigned long __init section_map_size(void) — VMEMMAP variant constant.
///
/// # Safety
///
/// No memory access.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn section_map_size() -> c_ulong {
    0x200000
}

#[inline(always)]
unsafe fn sparse_encode_early_nid(nid: c_int) -> c_ulong {
    (((nid as i64) as u64) << (SECTION_NID_SHIFT as u64)) as c_ulong
}

#[inline(always)]
unsafe fn sparse_early_nid(section: *const c_ulong) -> c_int {
    (unsafe { *section } >> (SECTION_NID_SHIFT as c_ulong)) as c_int
}

/// __section_mark_present — highest-nr update then present-bit or.
#[inline(always)]
unsafe fn __section_mark_present(ms: *mut c_ulong, section_nr: c_ulong) {
    if section_nr > unsafe { highest_present_section_nr_storage } {
        unsafe { highest_present_section_nr_storage = section_nr };
    }
    unsafe { *ms |= SECTION_MARKED_PRESENT };
}

/// mminit_validate_memmodel_limits — clamping survives, WARN_ON_ONCE(1)
/// is object-empty with CONFIG_BUG off; mminit_dprintk is empty
/// (CONFIG_DEBUG_MEMORY_INIT off).
#[inline(always)]
unsafe fn mminit_validate_memmodel_limits(start_pfn: *mut c_ulong, end_pfn: *mut c_ulong) {
    let max_sparsemem_pfn: c_ulong = if unsafe { pgtable_l5_enabled() } {
        1 << 40
    } else {
        0x400000000
    };
    if unsafe { *start_pfn } > max_sparsemem_pfn {
        unsafe {
            *start_pfn = max_sparsemem_pfn;
            *end_pfn = max_sparsemem_pfn;
        }
    } else if unsafe { *end_pfn } > max_sparsemem_pfn {
        unsafe { *end_pfn = max_sparsemem_pfn };
    }
}

/// memory_present — inlined into memblocks_present exactly.
#[inline(always)]
unsafe fn memory_present(nid: c_int, start: c_ulong, end: c_ulong) {
    let mut start = start;
    let mut end = end;
    start &= PAGE_SECTION_MASK;
    unsafe { mminit_validate_memmodel_limits(&mut start, &mut end) };
    let mut pfn = start;
    while pfn < end {
        let section_nr = pfn >> PFN_SECTION_SHIFT;
        unsafe { sparse_index_init(section_nr, nid) };
        // set_section_nid is empty (node ids live in page flags here).
        let ms = unsafe { __nr_to_section(section_nr) };
        if unsafe { *ms } == 0 {
            unsafe {
                *ms = sparse_encode_early_nid(nid) | SECTION_IS_ONLINE;
                __section_mark_present(ms, section_nr);
            }
        }
        pfn = pfn.wrapping_add(PAGES_PER_SECTION);
    }
}

/// memblocks_present — inlined into sparse_init exactly.
#[inline(always)]
unsafe fn memblocks_present() {
    // CONFIG_SPARSEMEM_EXTREME root-table allocation.
    let size: c_ulong = if unsafe { pgtable_l5_enabled() } {
        0x100000
    } else {
        0x4000
    };
    let p = unsafe {
        __memblock_alloc_or_panic(size, SMP_CACHE_BYTES, &func_memblocks_present as *const u8)
    };
    unsafe { mem_section_storage = p as c_ulong };

    let mut i: c_int = -1;
    let mut start: c_ulong = 0;
    let mut end: c_ulong = 0;
    let mut nid: c_int = 0;
    unsafe {
        __next_mem_pfn_range(&mut i, 1, &mut start, &mut end, &mut nid);
    }
    while i >= 0 {
        unsafe { memory_present(nid, start, end) };
        unsafe {
            __next_mem_pfn_range(&mut i, 1, &mut start, &mut end, &mut nid);
        }
    }
}

/// sparse_init_one_section — exact upstream bit composition.
#[inline(always)]
unsafe fn sparse_init_one_section(
    ms: *mut c_ulong,
    pnum: c_ulong,
    mem_map: *mut c_void,
    usage: *mut c_void,
    flags: c_ulong,
) {
    // coded_mem_map = mem_map - section_nr_to_pfn(pnum), in struct page
    // units of 64 bytes: the pfn contribution shifts by 15+6 = 21.
    let coded = (mem_map as c_ulong).wrapping_sub(pnum << 21);
    unsafe {
        *ms &= !SECTION_MAP_MASK;
        *ms |= coded;
        *ms |= flags | SECTION_HAS_MEM_MAP;
        *ms.wrapping_add(1) = usage as c_ulong;
    }
}

/// void __init sparse_init_early_section(...) — exported init entry point.
///
/// # Safety
///
/// Early-init section setup, exact upstream semantics including the bare
/// x86 ud2 BUG_ON guard.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn sparse_init_early_section(
    _nid: c_int,
    map: *mut c_void,
    pnum: c_ulong,
    flags: c_ulong,
) {
    let usagebuf = unsafe { sparse_usagebuf_storage };
    let usagebuf_end = unsafe { sparse_usagebuf_end_storage };
    // BUG_ON(!sparse_usagebuf || sparse_usagebuf >= sparse_usagebuf_end):
    // x86 BUG() is the unconditional bare ud2 even with CONFIG_BUG off.
    if usagebuf.is_null() || usagebuf as c_ulong >= usagebuf_end as c_ulong {
        unsafe {
            core::arch::asm!("ud2", options(nostack, att_syntax));
            core::hint::unreachable_unchecked();
        }
    }
    unsafe {
        sparse_init_one_section(
            __nr_to_section(pnum),
            pnum,
            map,
            usagebuf,
            SECTION_IS_EARLY | flags,
        );
    }
    unsafe {
        sparse_usagebuf_storage = (usagebuf as *mut u8).wrapping_add(MEM_SECTION_USAGE_SIZE as usize)
            as *mut c_void;
    }
}

/// sparse_usage_init — inlined into sparse_init_nid.
#[inline(always)]
unsafe fn sparse_usage_init(nid: c_int, map_count: c_ulong) -> c_int {
    let size = MEM_SECTION_USAGE_SIZE.wrapping_mul(map_count);
    let buf = unsafe { memblock_alloc_try_nid(size, SMP_CACHE_BYTES, 0, 0, nid) };
    unsafe { sparse_usagebuf_storage = buf };
    if buf.is_null() {
        unsafe { sparse_usagebuf_end_storage = core::ptr::null_mut() };
        return -ENOMEM;
    }
    unsafe {
        sparse_usagebuf_end_storage = (buf as *mut u8).wrapping_add(size as usize) as *mut c_void
    };
    0
}

/// sparse_usage_fini — inlined into sparse_init_nid.
#[inline(always)]
unsafe fn sparse_usage_fini() {
    unsafe {
        sparse_usagebuf_storage = core::ptr::null_mut();
        sparse_usagebuf_end_storage = core::ptr::null_mut();
    }
}

/// sparse_init_nid — outlined static exactly like upstream.
#[inline(never)]
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn sparse_init_nid(nid: c_int, pnum_begin: c_ulong, pnum_end: c_ulong, map_count: c_ulong) {
    if unsafe { sparse_usage_init(nid, map_count) } != 0 {
        unsafe { panic(&fmt_usemap as *const u8, nid) };
    }
    // sparse_vmemmap_init_nid_early is empty (no VMEMMAP_PREINIT).

    let mut pnum = unsafe { next_present_section_nr(pnum_begin.wrapping_sub(1)) };
    while pnum != c_ulong::MAX {
        if pnum >= pnum_end {
            break;
        }
        let pfn = pnum << PFN_SECTION_SHIFT;
        let ms = unsafe { __nr_to_section(pnum) };
        let _ = ms;
        // preinited_vmemmap_section is compile-time false; the upstream
        // object still issues the __nr_to_section call above.
        let map = unsafe {
            __populate_section_memmap(
                pfn,
                PAGES_PER_SECTION,
                nid,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
            )
        };
        if map.is_null() {
            unsafe { panic(&fmt_memmap as *const u8, pnum) };
        }
        unsafe { memmap_boot_pages_add(MEMBLOCK_BOOT_PAGES_PER_SECTION) };
        unsafe { sparse_init_early_section(nid, map, pnum, 0) };
        pnum = unsafe { next_present_section_nr(pnum) };
    }
    unsafe { sparse_usage_fini() };
}

/// void __init sparse_init(void) — exported init entry point.
///
/// # Safety
///
/// Early-init sparsemem setup, exact upstream semantics.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn sparse_init() {
    unsafe { memblocks_present() };
    // compound_info_has_mask() is compile-time false here and
    // VM_WARN_ON_ONCE is object-empty; nothing survives.

    let mut map_count: c_ulong = 1;
    let mut pnum_begin = unsafe { first_present_section_nr() };
    let mut nid_begin = unsafe { sparse_early_nid(__nr_to_section(pnum_begin)) };

    let mut pnum_end = unsafe { next_present_section_nr(pnum_begin) };
    loop {
        if pnum_end == c_ulong::MAX {
            break;
        }
        let nid = unsafe { sparse_early_nid(__nr_to_section(pnum_end)) };
        if nid == nid_begin {
            map_count = map_count.wrapping_add(1);
        } else {
            unsafe { sparse_init_nid(nid_begin, pnum_begin, pnum_end, map_count) };
            nid_begin = nid;
            pnum_begin = pnum_end;
            map_count = 1;
        }
        pnum_end = unsafe { next_present_section_nr(pnum_end) };
    }
    unsafe { sparse_init_nid(nid_begin, pnum_begin, pnum_end, map_count) };
    unsafe { sparse_init_subsection_map() };
    unsafe { vmemmap_populate_print_last() };
}

unsafe extern "C" {
    fn vmemmap_populate_print_last();
}

// ---- Exact data emission ----
core::arch::global_asm!(
    // BSS layout: __highest_present_section_nr at +0, mem_section at +8.
    ".section .bss,\"aw\",@nobits",
    ".balign 8",
    ".globl __highest_present_section_nr",
    ".type __highest_present_section_nr,@object",
    "__highest_present_section_nr:",
    ".zero 8",
    ".size __highest_present_section_nr, 8",
    ".globl mem_section",
    ".type mem_section,@object",
    "mem_section:",
    ".zero 8",
    ".size mem_section, 8",
    ".previous",
    // .init.data: sparse_usagebuf_end at +0, sparse_usagebuf at +8.
    ".section .init.data,\"aw\"",
    ".balign 8",
    "sparse_usagebuf_end:",
    ".quad 0",
    "sparse_usagebuf:",
    ".quad 0",
    ".previous",
    // Exact __func__ objects in .rodata.
    ".section .rodata,\"a\"",
    ".balign 16",
    "__func__.0:",
    ".asciz \"memblocks_present\"",
    ".balign 32",
    "__func__.1:",
    ".asciz \"sparse_index_alloc\"",
    ".previous",
    // Exact panic format strings (no KERN_SOH prefix — direct panic).
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "fmt_sparse_index_alloc:",
    ".asciz \"%s: Failed to allocate %lu bytes nid=%d\\n\"",
    "fmt_sparse_usemap:",
    ".asciz \"Failed to allocate usemap for node %d\\n\"",
    "fmt_sparse_memmap:",
    ".asciz \"Failed to allocate memmap for section %lu\\n\"",
    ".previous",
    // __weak vmemmap_populate_print_last — trivial empty body emitted in
    // assembly to preserve weak-symbol interposition exactly.
    ".section .init.text,\"ax\"",
    ".balign 16",
    ".weak vmemmap_populate_print_last",
    ".type vmemmap_populate_print_last,@function",
    "vmemmap_populate_print_last:",
    "endbr64",
    "ret",
    ".size vmemmap_populate_print_last, .-vmemmap_populate_print_last",
    ".previous",
    // Export metadata: one plain (non-GPL) export; addressable entry keeps
    // the pristine unique id.
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_mem_section:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mem_section",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_mem_section_472:",
    ".quad mem_section",
    ".previous",
);
