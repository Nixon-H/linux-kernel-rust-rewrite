// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/module/kmod.c`.
//!
//! kmod - the kernel module loader. Config-verified compositions:
//! - CONFIG_MODULE_DEBUG_AUTOLOAD_DUPS unset: kmod_dup_request_announce /
//!   kmod_dup_request_exists_wait are no-op/const-false inlines — no surface.
//! - CONFIG_SECURITY unset: security_kernel_module_request inlines to 0 —
//!   no call survives (object-verified).
//! - CONFIG_TRACEPOINTS unset: trace_module_request emits nothing.
//! - WARN_ON_ONCE(wait && current_is_async()): the WARN machinery compiles
//!   out entirely, but the condition still evaluates for side effects —
//!   current_is_async() is called (only when wait) and its result dropped.
//! - MAX_KMOD_CONCURRENT=50, MAX_KMOD_ALL_BUSY_TIMEOUT=5, HZ=250 →
//!   down_timeout timeout 1250 (0x4e2); ratelimit interval 1250 burst 10.
//! - MODULE_NAME_LEN=0x38; modprobe_path[KMOD_PATH_LEN=0x40]="/sbin/modprobe".
//! - .data/.rodata/.rodata.str1.1 layouts are emitted whole in global_asm
//!   for byte-exactness: envp quad-triple+NULL @0x0, ratelimit state @0x20,
//!   modprobe_path @0x40 (globl), pad to 0x140, semaphore @0x140
//!   (lock=0 count=50 first_waiter=NULL — 16-byte semaphore in this kernel).
//! - kmalloc(sizeof(char*[5])=0x28, GFP_KERNEL): cache ptr at
//!   kmalloc_caches+0x30, size 0x28, flags 0xcc0.
//! - call_usermodehelper_setup 7th arg (data=NULL) pushed on stack;
//!   cleanup = free_modprobe_argv; UMH_WAIT_EXEC=1 UMH_WAIT_PROC=2
//!   UMH_KILLABLE=4.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;
use core::ffi::VaList;

unsafe extern "C" {
    fn kfree(ptr: *mut c_void);
    fn kstrdup(s: *const u8, gfp: u32) -> *mut u8;
    fn vsnprintf(buf: *mut u8, size: u64, fmt: *const u8, args: VaList<'_>) -> i32;
    fn down_timeout(sem: *mut c_void, timeout: i64) -> i32;
    fn up(sem: *mut c_void);
    fn current_is_async() -> bool;
    fn ___ratelimit(rs: *mut c_void, func: *const u8) -> i32;
    fn _printk(fmt: *const u8, ...) -> i32;
    fn __kmalloc_cache_noprof(cache: *mut c_void, flags: u32, size: u64) -> *mut c_void;
    fn call_usermodehelper_setup(
        path: *mut u8,
        argv: *mut u8,
        envp: *mut u8,
        gfp: u32,
        init: Option<unsafe extern "C" fn() -> i32>,
        cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
        data: *mut c_void,
    ) -> *mut c_void;
    fn call_usermodehelper_exec(info: *mut c_void, wait: i32) -> i32;
    static kmalloc_caches: u8;
    static modprobe_path: u8;
    static kmod_concurrent_max: u8;
    static kmod_envp: u8;
    static kmod_ratelimit_rs: u8;
    static kmod_func_name: u8;
    static kmod_str_busy: u8;
    static kmod_str_q: u8;
    static kmod_str_dashdash: u8;
}

const ENOENT: i32 = 2;
const ENOMEM: i32 = 12;
const ENAMETOOLONG: i32 = 36;
const MODULE_NAME_LEN: usize = 0x38;
const GFP_KERNEL: u32 = 0xcc0;
const MAX_KMOD_CONCURRENT: i32 = 50;
const MAX_KMOD_ALL_BUSY_TIMEOUT: i32 = 5;

// .rodata.str1.1 — entire mergeable string pool in pristine order.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "kmod_str_busy:",
    ".byte 1",
    ".asciz \"4request_module: modprobe %s cannot be processed, kmod busy with %d threads for more than %d seconds now\"",
    "kmod_str_q:",
    ".asciz \"-q\"",
    "kmod_str_dashdash:",
    ".asciz \"--\"",
    "kmod_str_home:",
    ".asciz \"HOME=/\"",
    "kmod_str_term:",
    ".asciz \"TERM=linux\"",
    "kmod_str_path:",
    ".asciz \"PATH=/sbin:/usr/sbin:/bin:/usr/bin\"",
    ".previous",
);

// .rodata — the __func__ name string for ___ratelimit (non-mergeable upstream).
core::arch::global_asm!(
    ".section .rodata,\"a\"",
    "__func__.1:",
    "kmod_func_name:",
    ".asciz \"__request_module\"",
    ".previous",
);

// .data — exact pristine layout: envp @0, ratelimit state @0x20,
// modprobe_path @0x40, zero pad to 0x140, semaphore @0x140.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 32",
    "envp.0:",
    "kmod_envp:",
    ".quad kmod_str_home",
    ".quad kmod_str_term",
    ".quad kmod_str_path",
    ".quad 0",
    "_rs.2:",
    "kmod_ratelimit_rs:",
    ".long 0",
    ".long 1250",
    ".long 10",
    ".zero 20",
    ".globl modprobe_path",
    "modprobe_path:",
    ".asciz \"/sbin/modprobe\"",
    ".zero 49",
    ".zero 192",
    "kmod_concurrent_max:",
    ".long 0",
    ".long 50",
    ".quad 0",
    ".previous",
);

// EXPORT_SYMBOL(__request_module): 16-byte record plus addressable reference.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___request_module:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __request_module",
    ".previous",
);

core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad __request_module",
    ".previous",
);

/// free_modprobe_argv — subprocess cleanup: free argv[3] copy then argv.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn free_modprobe_argv(info: *mut c_void) {
    unsafe {
        let argv = core::ptr::read((info as *mut u8).add(0x30) as *const *mut u8);
        kfree(core::ptr::read(argv.add(0x18) as *const *mut u8) as *mut c_void);
        let argv2 = core::ptr::read((info as *mut u8).add(0x30) as *const *mut u8);
        kfree(argv2 as *mut c_void);
    }
}

/// __request_module - try to load a kernel module.
///
/// # Safety
///
/// `fmt` must be a valid NUL-terminated printf format string and the variadic
/// arguments must match it, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn __request_module(wait: bool, fmt: *const u8, args: ...) -> i32 {
    unsafe {
        // WARN_ON_ONCE(wait && current_is_async()): WARN machinery compiled
        // out; the condition still evaluates for side effects.
        if wait {
            current_is_async();
        }

        if core::ptr::read(&raw const modprobe_path) == 0 {
            return -ENOENT;
        }

        let mut module_name = [0u8; MODULE_NAME_LEN];
        let ret = vsnprintf(
            module_name.as_mut_ptr(),
            MODULE_NAME_LEN as u64,
            fmt,
            args,
        );
        if (ret as u32) >= MODULE_NAME_LEN as u32 {
            return -ENAMETOOLONG;
        }

        // security_kernel_module_request() inlines to 0 — no call survives.

        let mut ret = down_timeout(
            &raw const kmod_concurrent_max as *mut c_void,
            (MAX_KMOD_ALL_BUSY_TIMEOUT as i64).wrapping_mul(250),
        );
        if ret != 0 {
            if ___ratelimit(
                &raw const kmod_ratelimit_rs as *mut c_void,
                &raw const kmod_func_name as *const u8,
            ) != 0
            {
                _printk(
                    &raw const kmod_str_busy as *const u8,
                    module_name.as_ptr(),
                    MAX_KMOD_CONCURRENT,
                    MAX_KMOD_ALL_BUSY_TIMEOUT,
                );
            }
            return ret;
        }

        // trace_module_request() compiles out; the dup-request helpers are
        // no-ops in this configuration — straight into call_modprobe.

        // call_modprobe(module_name, wait ? UMH_WAIT_PROC : UMH_WAIT_EXEC) inlined.
        'out: {
            let cache = core::ptr::read((&raw const kmalloc_caches as *const u8).add(0x30) as *const *mut c_void);
            let argv = __kmalloc_cache_noprof(cache, GFP_KERNEL, 0x28) as *mut u8;
            if argv.is_null() {
                ret = -ENOMEM;
                break 'out;
            }

            let module_copy = kstrdup(module_name.as_ptr(), GFP_KERNEL);
            if module_copy.is_null() {
                kfree(argv as *mut c_void);
                ret = -ENOMEM;
                break 'out;
            }

            core::ptr::write(argv as *mut *const u8, &raw const modprobe_path as *const u8);
            core::ptr::write(argv.add(8) as *mut *const u8, &raw const kmod_str_q as *const u8);
            core::ptr::write(argv.add(0x10) as *mut *const u8, &raw const kmod_str_dashdash as *const u8);
            core::ptr::write(argv.add(0x18) as *mut *mut u8, module_copy);
            core::ptr::write(argv.add(0x20) as *mut *mut u8, core::ptr::null_mut());

            let info = call_usermodehelper_setup(
                &raw const modprobe_path as *mut u8,
                argv,
                &raw const kmod_envp as *mut u8,
                GFP_KERNEL,
                None,
                Some(free_modprobe_argv),
                core::ptr::null_mut(),
            );
            if info.is_null() {
                kfree(module_copy as *mut c_void);
                kfree(argv as *mut c_void);
                ret = -ENOMEM;
                break 'out;
            }

            let umh_wait: i32 = if wait { 2 } else { 1 };
            ret = call_usermodehelper_exec(info, umh_wait | 4);
        }

        up(&raw const kmod_concurrent_max as *mut c_void);
        ret
    }
}
