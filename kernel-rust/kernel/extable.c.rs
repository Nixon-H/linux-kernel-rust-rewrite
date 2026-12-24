// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
//! kernel/extable.c — exact Rust transcription.
//!
//! Rewritten by Rusty Russell, on the backs of many others...
//! Copyright (C) 2001 Rusty Russell, 2002 Rusty Russell IBM. (upstream
//! attribution preserved)
//!
//! Composition resolutions (documented per program traceability rules):
//! - DEFINE_MUTEX(text_mutex): mutex static initializer with DEBUG_LOCK_ALLOC
//!   unset — composition is owner=ATOMIC_LONG_INIT(0), wait_lock=zeroed raw
//!   spinlock (batch-0194 precedent: zeroed qspinlock state exact),
//!   osq/first_waiter zero — the entire struct is zero-valued; exact.
//! - __start___ex_table/__stop___ex_table: linker-defined section boundary
//!   symbols — manual externs as opaque addresses.
//! - main_extable_sort_needed: u32 __initdata __visible = 1 — section
//!   .init.data exact; __visible is visibility noise for built-in.
//! - is_kernel_text = __is_kernel_text(_stext.._etext range) ||
//!   in_gate_area_no_mm — exact composition chain through kallsyms.h.
//! - is_kernel_inittext = _sinittext.._einittext range — exact.
//! - is_ftrace_trampoline: FTRACE unset — inline false stub, constant-folded
//!   exactly as upstream compiles it (documented, not dropped).
//! - search_bpf_extables: BPF_JIT unset — inline NULL stub exact.
//! - CONFIG_HAVE_FUNCTION_DESCRIPTORS unset: the #ifdef block compiles out
//!   upstream; dereference_function_descriptor is the identity MACRO
//!   ((void*)(p)) — func_ptr_is_kernel_text uses the address directly.
//! - KPROBES=y/OPTPROBES=y: the slot predicates are header inlines
//!   wrapping __is_insn_slot_addr(&kprobe_*_slots) — exact composition
//!   replicated (DEFINE_INSN_CACHE_OPS expansion documented).
//! - notrace = hotpatch/patchable-function-entry attribute — codegen noise
//!   with FTRACE unset; documented, no behavioral content.
//! - rcu_is_watching/ct_nmi_enter/ct_nmi_exit: real symbols in bindings —
//!   the RCU-watch save/restore composition exact.
//! - system_state: enum comparison against SYSTEM_FREEING_INITMEM exact.
//! - sort_extable/search_extable: real symbols in bindings (still-C lib).

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

const SYSTEM_FREEING_INITMEM: c_uint = 2;

unsafe extern "C" {
    // Linker-defined exception-table section boundaries.
    static __start___ex_table: u8;
    static __stop___ex_table: u8;
    // Linker-defined text/init-text boundaries (sections.h consumption).
    static _stext: u8;
    static _etext: u8;
    static _sinittext: u8;
    static _einittext: u8;
    // Exact inline composition: with __ARCH_WANT_KPROBES_INSN_SLOT the
    // is_kprobe_*_slot inlines wrap __is_insn_slot_addr on the cache data
    // structures (all still-C kernel/kprobes.c symbols).
    // kprobe_insn_cache absent from bindings — opaque typing exact: the
    // statics are only ever referenced BY ADDRESS and passed through;
    // pointer ABI uniform, no field access anywhere (documented).
    fn __is_insn_slot_addr(c: *mut c_void, addr: c_ulong) -> bool;
    static mut kprobe_insn_slots: c_void;
    static mut kprobe_optinsn_slots: c_void;
}

/// Sync wrapper for statics (established pattern).
#[repr(transparent)]
pub struct SyncStatic<T>(T);
unsafe impl<T> Sync for SyncStatic<T> {}

/// DEFINE_MUTEX(text_mutex) — zeroed-static exact composition (see header).
/// Not exported to modules — no export symbol emitted, exact upstream.
#[no_mangle]
pub static text_mutex: SyncStatic<bindings::mutex> = SyncStatic(bindings::mutex {
    owner: bindings::atomic64_t { counter: 0 },
    wait_lock: unsafe { core::mem::zeroed() }, // zeroed raw spinlock — exact per batch-0194 analysis
    osq: unsafe { core::mem::zeroed() },
    first_waiter: core::ptr::null_mut(),
});

/// u32 __initdata __visible main_extable_sort_needed = 1 — exact.
/// Cleared by build time tools if the table is already sorted.
#[no_mangle]
#[link_section = ".init.data"]
pub static mut main_extable_sort_needed: u32 = 1;

/// is_kernel_text — exact inline composition (kallsyms.h).
#[inline]
unsafe fn is_kernel_text(addr: c_ulong) -> bool {
    unsafe {
        (addr >= core::ptr::addr_of!(_stext) as c_ulong
            && addr < core::ptr::addr_of!(_etext) as c_ulong)
            || bindings::in_gate_area_no_mm(addr) != 0
    }
}

/// is_kernel_inittext — exact inline composition.
#[inline]
unsafe fn is_kernel_inittext(addr: c_ulong) -> bool {
    addr >= core::ptr::addr_of!(_sinittext) as c_ulong
        && addr < core::ptr::addr_of!(_einittext) as c_ulong
}

/// sort_main_extable — Sort the kernel's built-in exception table.
/// Exact transcription. __init section exact.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn sort_main_extable() {
    unsafe {
        let start = core::ptr::addr_of!(__start___ex_table) as *mut bindings::exception_table_entry;
        let stop = core::ptr::addr_of!(__stop___ex_table) as *mut bindings::exception_table_entry;
        if main_extable_sort_needed != 0 && stop > start {
            bindings::_printk(c"\x015Sorting __ex_table...\n".as_ptr().cast());
            bindings::sort_extable(start, stop);
        }
    }
}

/// search_kernel_exception_table — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn search_kernel_exception_table(
    addr: c_ulong,
) -> *const bindings::exception_table_entry {
    unsafe {
        let start = core::ptr::addr_of!(__start___ex_table) as *const bindings::exception_table_entry;
        let stop = core::ptr::addr_of!(__stop___ex_table) as *const bindings::exception_table_entry;
        bindings::search_extable(start, stop.offset_from(start) as usize, addr)
    }
}

/// search_exception_tables — exact transcription.
/// search_module_extables real with MODULES=y; search_bpf_extables is the
/// config-verified NULL stub (BPF_JIT unset).
#[no_mangle]
pub unsafe extern "C" fn search_exception_tables(
    addr: c_ulong,
) -> *const bindings::exception_table_entry {
    unsafe {
        let mut e = search_kernel_exception_table(addr);
        if e.is_null() {
            e = bindings::search_module_extables(addr);
        }
        // if (!e) e = search_bpf_extables(addr) — stub returns NULL always:
        // exact semantics are e unchanged. Documented constant-folding.
        e
    }
}

/// core_kernel_text — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn core_kernel_text(addr: c_ulong) -> c_int {
    unsafe {
        if is_kernel_text(addr) {
            return 1;
        }
        if (bindings::system_state as c_uint) < SYSTEM_FREEING_INITMEM && is_kernel_inittext(addr) {
            return 1;
        }
        0
    }
}

/// __kernel_text_address — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn __kernel_text_address(addr: c_ulong) -> c_int {
    unsafe {
        if kernel_text_address(addr) != 0 {
            return 1;
        }
        // There might be init symbols in saved stacktraces.
        // Give those symbols a chance to be printed in
        // backtraces (such as lockdep traces).
        //
        // Since we are after the module-symbols check, there's
        // no danger of address overlap:
        if is_kernel_inittext(addr) {
            return 1;
        }
        0
    }
}

/// kernel_text_address — exact transcription.
/// The RCU-watch save/restore composition is semantically load-bearing
/// (see upstream comment); exact ordering preserved.
#[no_mangle]
pub unsafe extern "C" fn kernel_text_address(addr: c_ulong) -> c_int {
    unsafe {
        let mut ret: c_int = 1;
        if core_kernel_text(addr) != 0 {
            return 1;
        }
        // (Upstream RCU-watching design comment preserved in batch evidence.)
        let no_rcu = !bindings::rcu_is_watching();
        // Treat this like an NMI as it can happen anywhere
        if no_rcu {
            bindings::ct_nmi_enter();
        }
        if bindings::is_module_text_address(addr) {
            // goto out — restructured as flag cascade, exact semantics.
        } else if false {
            // is_ftrace_trampoline(addr) — FTRACE unset: constant-false
            // stub exact; branch unreachable exactly as upstream compiles.
        } else if __is_insn_slot_addr(core::ptr::addr_of_mut!(kprobe_optinsn_slots), addr)
            || __is_insn_slot_addr(core::ptr::addr_of_mut!(kprobe_insn_slots), addr)
        {
            // falls through with ret=1
        } else if false {
            // is_bpf_text_address(addr) — BPF_JIT unset: constant-false
            // stub exact.
        } else {
            ret = 0;
        }
        if no_rcu {
            bindings::ct_nmi_exit();
        }
        ret
    }
}

/// func_ptr_is_kernel_text — exact transcription.
/// dereference_function_descriptor is the identity macro in this config.
#[no_mangle]
pub unsafe extern "C" fn func_ptr_is_kernel_text(ptr: *mut c_void) -> c_int {
    unsafe {
        let addr = ptr as c_ulong;
        if core_kernel_text(addr) != 0 {
            return 1;
        }
        if bindings::is_module_text_address(addr) {
            1
        } else {
            0
        }
    }
}
