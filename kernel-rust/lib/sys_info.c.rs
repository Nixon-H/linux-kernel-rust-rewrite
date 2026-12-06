// SPDX-License-Identifier: GPL-2.0-only
//
// Pure-Rust migration of lib/sys_info.c.
// No C fallback, shim, or delegation.
//
// Preserves the original behavior:
// - `sys_info_parse_param()` tokenizes a comma-separated string with strsep()
//   and matches names with match_string() semantics.
// - `sys_info()` uses the default mask when the argument is zero.
// - The per-flag report actions are the same, including the C preprocessor
//   stubs for config-disabled actions (LOCKDEP, TRACING).
// - With CONFIG_SYSCTL, the `kernel_sys_info` sysctl is registered at
//   subsys_initcall time. Rust has no subsys_initcall macro, so the initcall is
//   emitted directly into `.initcall4.init`, the same section the C macro uses.

//! System-wide diagnostic dump control (`sys_info()`).

use core::ffi::{c_int, c_uint, c_ulong};
use core::ptr;

use kernel::bindings;
use kernel::prelude::*;

const SYS_INFO_TASKS: c_ulong = 0x0000_0001;
const SYS_INFO_MEM: c_ulong = 0x0000_0002;
const SYS_INFO_TIMERS: c_ulong = 0x0000_0004;
const SYS_INFO_LOCKS: c_ulong = 0x0000_0008;
const SYS_INFO_FTRACE: c_ulong = 0x0000_0010;
const SYS_INFO_PANIC_CONSOLE_REPLAY: c_ulong = 0x0000_0020;
const SYS_INFO_ALL_BT: c_ulong = 0x0000_0040;
const SYS_INFO_BLOCKED_TASKS: c_ulong = 0x0000_0080;

// SYS_INFO_PANIC_CONSOLE_REPLAY has no sys_info() action; ties the value to
// the empty si_names[5] slot used by parse/format.
const _: () = assert!(SYS_INFO_PANIC_CONSOLE_REPLAY == (1usize << 5) as c_ulong);

// Indexed by ilog2(flag); index 5 is intentionally the empty name because
// SYS_INFO_PANIC_CONSOLE_REPLAY is handled only by the panic path.
const SYS_INFO_NAMES: [&[u8]; 8] = [
    b"tasks",
    b"mem",
    b"timers",
    b"locks",
    b"ftrace",
    b"",
    b"all_bt",
    b"blocked_tasks",
];

static mut KERNEL_SI_MASK: c_ulong = 0;

extern "C" {
    fn show_state_filter(state_filter: c_uint);
    fn cpumask_backtrace(mask: *const bindings::cpumask, exclude_cpu: c_int);
    #[cfg(CONFIG_LOCKDEP)]
    fn debug_show_all_locks();
    #[cfg(CONFIG_TRACING)]
    fn ftrace_dump(mode: bindings::ftrace_dump_mode);
    #[cfg(CONFIG_SYSCTL)]
    fn __register_sysctl_init(
        path: *const u8,
        table: *const bindings::ctl_table,
        table_name: *const u8,
        table_size: usize,
    );
}

unsafe fn c_str_eq(a: *const u8, expected: &[u8]) -> bool {
    let mut i = 0usize;
    loop {
        let byte = unsafe { *a.add(i) } as u8;
        let want = if i < expected.len() { expected[i] } else { 0 };
        if byte != want {
            return false;
        }
        if byte == 0 {
            return true;
        }
        i += 1;
    }
}

/// Parse a comma-separated sys_info flag string.
///
/// # Safety
///
/// `str_` must be a valid mutable NUL-terminated C string or NULL.
#[no_mangle]
pub unsafe extern "C" fn sys_info_parse_param(str_: *mut u8) -> c_ulong {
    let mut si_bits: c_ulong = 0;
    let mut cursor: *mut u8 = str_;

    loop {
        let name = unsafe { bindings::strsep(&mut cursor, b",\0".as_ptr()) };
        if name.is_null() || unsafe { *name } == 0 {
            break;
        }
        for (i, expected) in SYS_INFO_NAMES.iter().enumerate() {
            if unsafe { c_str_eq(name, expected) } {
                si_bits |= 1usize.wrapping_shl(i as u32) as c_ulong;
                break;
            }
        }
    }

    si_bits
}

unsafe fn __sys_info(si_mask: c_ulong) {
    if si_mask & SYS_INFO_TASKS != 0 {
        unsafe { show_state_filter(0) };
    }

    if si_mask & SYS_INFO_MEM != 0 {
        // show_mem() expands to __show_mem(0, NULL, MAX_NR_ZONES - 1).
        unsafe {
            bindings::__show_mem(0, ptr::null(), (bindings::MAX_NR_ZONES - 1) as c_int);
        }
    }

    if si_mask & SYS_INFO_TIMERS != 0 {
        unsafe { bindings::sysrq_timer_list_show() };
    }

    if si_mask & SYS_INFO_LOCKS != 0 {
        #[cfg(CONFIG_LOCKDEP)]
        unsafe {
            debug_show_all_locks();
        }
    }

    if si_mask & SYS_INFO_FTRACE != 0 {
        #[cfg(CONFIG_TRACING)]
        unsafe {
            ftrace_dump(bindings::ftrace_dump_mode_DUMP_ALL);
        }
    }

    if si_mask & SYS_INFO_ALL_BT != 0 {
        // trigger_all_cpu_backtrace() expands to
        // cpumask_backtrace(cpu_online_mask, -1).
        unsafe {
            cpumask_backtrace(ptr::addr_of!(bindings::__cpu_online_mask), -1);
        }
    }

    if si_mask & SYS_INFO_BLOCKED_TASKS != 0 {
        unsafe { show_state_filter(bindings::TASK_UNINTERRUPTIBLE) };
    }
}

/// Dump system information selected by `si_mask` (0 = kernel default mask).
///
/// # Safety
///
/// Callable from any context the C function allowed; the selected actions may
/// print diagnostics and must only be invoked where those actions are safe.
#[no_mangle]
pub unsafe extern "C" fn sys_info(si_mask: c_ulong) {
    let mask = if si_mask != 0 {
        si_mask
    } else {
        unsafe { KERNEL_SI_MASK }
    };
    unsafe { __sys_info(mask) };
}

#[cfg(CONFIG_SYSCTL)]
unsafe extern "C" fn sys_info_write_handler(
    table: *const bindings::ctl_table,
    buffer: *mut core::ffi::c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
    si_bits_global: *mut c_ulong,
) -> c_int {
    let ret = unsafe { bindings::proc_dostring(table, 1, buffer, lenp, ppos) };
    if ret != 0 {
        return ret;
    }

    let si_bits = unsafe { sys_info_parse_param((*table).data as *mut u8) };
    // C uses WRITE_ONCE(); a volatile store has the same single-access intent.
    unsafe { ptr::write_volatile(si_bits_global, si_bits) };
    0
}

#[cfg(CONFIG_SYSCTL)]
unsafe fn scnprintf_concat(data: *mut u8, maxlen: usize, len: usize, delim: &[u8], name: &[u8]) -> usize {
    if len >= maxlen {
        return 0;
    }
    let cap = maxlen - 1 - len;
    let mut written = 0usize;
    for &byte in Iterator::chain(delim.iter(), name.iter()) {
        if written >= cap {
            break;
        }
        unsafe { *data.add(len + written) = byte };
        written += 1;
    }
    unsafe { *data.add(len + written) = 0 };
    written
}

#[cfg(CONFIG_SYSCTL)]
unsafe extern "C" fn sys_info_read_handler(
    table: *const bindings::ctl_table,
    buffer: *mut core::ffi::c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
    si_bits_global: *mut c_ulong,
) -> c_int {
    // C uses READ_ONCE(); a volatile load has the same single-access intent.
    let si_bits = unsafe { ptr::read_volatile(si_bits_global) };
    let data = unsafe { (*table).data } as *mut u8;
    let maxlen = unsafe { (*table).maxlen } as usize;
    let mut len = 0usize;
    let mut delim: &[u8] = b"";

    for (i, name) in SYS_INFO_NAMES.iter().enumerate() {
        if si_bits & (1usize.wrapping_shl(i as u32) as c_ulong) == 0 || name.is_empty() {
            continue;
        }
        let written = unsafe { scnprintf_concat(data, maxlen, len, delim, name) };
        len += written;
        delim = b",";
    }

    unsafe { bindings::proc_dostring(table, 0, buffer, lenp, ppos) }
}

/// Sysctl handler backing `kernel/kernel_sys_info`.
///
/// # Safety
///
/// Follows the kernel proc_handler contract for `table`, `buffer`, `lenp` and
/// `ppos`.
#[cfg(CONFIG_SYSCTL)]
#[no_mangle]
pub unsafe extern "C" fn sysctl_sys_info_handler(
    ro_table: *const bindings::ctl_table,
    write: c_int,
    buffer: *mut core::ffi::c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    let mut maxlen = 0usize;
    for name in SYS_INFO_NAMES.iter() {
        maxlen += name.len() + 1;
    }

    let names = unsafe { bindings::__kmalloc_noprof(maxlen, bindings::GFP_KERNEL) } as *mut u8;
    if names.is_null() {
        return -12; // -ENOMEM
    }
    unsafe { ptr::write_bytes(names, 0, maxlen) };

    let mut table: bindings::ctl_table = unsafe { *ro_table };
    table.data = names.cast::<core::ffi::c_void>();
    table.maxlen = maxlen as c_int;

    let ret = if write != 0 {
        unsafe {
            sys_info_write_handler(
                &table,
                buffer,
                lenp,
                ppos,
                (*ro_table).data as *mut c_ulong,
            )
        }
    } else {
        unsafe {
            sys_info_read_handler(
                &table,
                buffer,
                lenp,
                ppos,
                (*ro_table).data as *mut c_ulong,
            )
        }
    };

    unsafe { bindings::kfree(names.cast::<core::ffi::c_void>()) };
    ret
}

#[cfg(CONFIG_SYSCTL)]
#[repr(transparent)]
struct SyncCtlTable(bindings::ctl_table);

// The table is immutable after init and only contains pointers to statics and
// to the sysctl handler; the C table has the same sharing contract.
#[cfg(CONFIG_SYSCTL)]
unsafe impl Sync for SyncCtlTable {}

#[cfg(CONFIG_SYSCTL)]
static SYS_INFO_SYSCTLS: SyncCtlTable = SyncCtlTable(bindings::ctl_table {
    procname: c"kernel_sys_info".as_ptr().cast::<u8>(),
    data: ptr::addr_of_mut!(KERNEL_SI_MASK).cast::<core::ffi::c_void>(),
    maxlen: core::mem::size_of::<c_ulong>() as c_int,
    mode: 0o644,
    proc_handler: Some(sysctl_sys_info_handler),
    poll: ptr::null_mut(),
    extra1: ptr::null_mut(),
    extra2: ptr::null_mut(),
});

#[cfg(CONFIG_SYSCTL)]
#[no_mangle]
#[link_section = ".init.text"]
unsafe extern "C" fn sys_info_sysctl_init() -> c_int {
    unsafe {
        __register_sysctl_init(
            c"kernel".as_ptr().cast::<u8>(),
            &SYS_INFO_SYSCTLS.0 as *const bindings::ctl_table,
            c"sys_info_sysctls".as_ptr().cast::<u8>(),
            1,
        );
    }
    0
}

// subsys_initcall() stores a 4-byte PC-relative entry (CONFIG_HAVE_ARCH_PREL32_RELOCATIONS),
// not an 8-byte function pointer; emit the same `.long sym - .` the C macro uses.
#[cfg(CONFIG_SYSCTL)]
core::arch::global_asm!(
    ".pushsection .initcall4.init, \"a\"",
    ".balign 4",
    ".long sys_info_sysctl_init - .",
    ".popsection",
);

#[kunit_tests(sys_info_rust)]
mod tests {
    use super::*;

    fn parse(text: &[u8]) -> c_ulong {
        let mut buf = [0u8; 64];
        assert!(text.len() < buf.len());
        buf[..text.len()].copy_from_slice(text);
        unsafe { sys_info_parse_param(buf.as_mut_ptr().cast::<u8>()) }
    }

    #[test]
    fn parse_all_public_flags() {
        let bits = parse(b"tasks,mem,timers,locks,ftrace,all_bt,blocked_tasks");
        assert_eq!(bits, 0xdf);
    }

    #[test]
    fn parse_stops_at_empty_or_unknown_tokens() {
        // strsep() returns an empty token for a doubled/leading comma, and the
        // C loop condition `&& *name` terminates at that point.
        assert_eq!(parse(b"mem,,tasks,"), 0x02);
        assert_eq!(parse(b",tasks"), 0);
        assert_eq!(parse(b"mem,tasks"), 0x03);
        // An unknown non-empty token does not stop the scan.
        assert_eq!(parse(b"unknown,tasks"), 0x01);
        assert_eq!(parse(b""), 0);
        assert_eq!(parse(b",,,"), 0);
    }

    #[test]
    fn parse_requires_exact_match() {
        assert_eq!(parse(b"task"), 0);
        assert_eq!(parse(b"tasksx"), 0);
        assert_eq!(parse(b"blocked_tasks"), 0x80);
    }

    #[test]
    fn default_mask_zero_is_noop() {
        // kernel_si_mask is 0 without a sysctl write, so this must not dump.
        unsafe { sys_info(0) };
    }

    #[cfg(CONFIG_LOCKDEP)]
    #[test]
    fn locks_action_runs() {
        // Compiles and executes debug_show_all_locks() in the LOCKDEP build.
        unsafe { sys_info(SYS_INFO_LOCKS) };
    }

    #[cfg(CONFIG_TRACING)]
    #[test]
    fn ftrace_action_runs() {
        // Compiles and executes ftrace_dump(DUMP_ALL) in the TRACING build.
        unsafe { sys_info(SYS_INFO_FTRACE) };
    }

    #[cfg(CONFIG_SYSCTL)]
    #[test]
    fn sysctl_round_trip() {
        let mut mask: c_ulong = 0;
        let table: bindings::ctl_table = bindings::ctl_table {
            procname: c"kernel_sys_info".as_ptr().cast::<u8>(),
            data: ptr::addr_of_mut!(mask).cast::<core::ffi::c_void>(),
            maxlen: core::mem::size_of::<c_ulong>() as c_int,
            mode: 0o644,
            proc_handler: Some(sysctl_sys_info_handler),
            poll: ptr::null_mut(),
            extra1: ptr::null_mut(),
            extra2: ptr::null_mut(),
        };

        let mut input = *b"tasks,mem\0";
        let mut len = 9usize;
        let mut pos: bindings::loff_t = 0;
        let ret = unsafe {
            sysctl_sys_info_handler(
                &table,
                1,
                input.as_mut_ptr().cast::<core::ffi::c_void>(),
                &mut len,
                &mut pos,
            )
        };
        assert_eq!(ret, 0);
        assert_eq!(mask, 0x03);

        let mut output = [0u8; 32];
        let mut out_len = output.len();
        let mut pos: bindings::loff_t = 0;
        let ret = unsafe {
            sysctl_sys_info_handler(
                &table,
                0,
                output.as_mut_ptr().cast::<core::ffi::c_void>(),
                &mut out_len,
                &mut pos,
            )
        };
        assert_eq!(ret, 0);
        assert_eq!(out_len, 10);
        assert_eq!(&output[..out_len], b"tasks,mem\n");
    }
}
