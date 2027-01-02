// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/base/syscore.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_int, c_void};

const LIST_POISON1: usize = 0xdead_0000_0000_0100;
const LIST_POISON2: usize = 0xdead_0000_0000_0122;
const EBUSY: c_int = -16;

#[repr(C)]
pub struct ListHead {
    pub next: *mut ListHead,
    pub prev: *mut ListHead,
}

#[repr(C)]
pub struct SyscoreOps {
    pub suspend: Option<unsafe extern "C" fn() -> c_int>,
    pub resume: Option<unsafe extern "C" fn()>,
    pub shutdown: Option<unsafe extern "C" fn(*mut c_void)>,
}

#[repr(C)]
pub struct Syscore {
    pub node: ListHead,
    pub ops: *mut SyscoreOps,
    pub data: *mut c_void,
}

extern "C" {
    static mut syscore_list: ListHead;
    static mut syscore_lock: [u8; 0x18];
    static initcall_debug: u8;
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn _printk(fmt: *const u8, ...) -> c_int;

    #[cfg(CONFIG_PM_SLEEP)]
    fn pm_wakeup_pending() -> bool;
    #[cfg(CONFIG_PM_SLEEP)]
    fn irqs_disabled() -> bool;
    #[cfg(CONFIG_PM_SLEEP)]
    fn trace_suspend_resume(name: *const u8, state: c_int, start: bool);
    #[cfg(CONFIG_PM_SLEEP)]
    fn pm_pr_dbg(fmt: *const u8, ...);
}

#[inline(always)]
unsafe fn list_add_tail(new: *mut ListHead, head: *mut ListHead) {
    let prev = (*head).prev;
    (*new).next = head;
    (*new).prev = prev;
    (*prev).next = new;
    (*head).prev = new;
}

#[inline(always)]
unsafe fn list_del(entry: *mut ListHead) {
    let next = (*entry).next;
    let prev = (*entry).prev;
    (*next).prev = prev;
    (*prev).next = next;
    (*entry).next = LIST_POISON1 as *mut ListHead;
    (*entry).prev = LIST_POISON2 as *mut ListHead;
}

#[no_mangle]
pub unsafe extern "C" fn register_syscore(syscore: *mut Syscore) {
    mutex_lock(core::ptr::addr_of_mut!(syscore_lock) as *mut c_void);
    list_add_tail(core::ptr::addr_of_mut!((*syscore).node), core::ptr::addr_of_mut!(syscore_list));
    mutex_unlock(core::ptr::addr_of_mut!(syscore_lock) as *mut c_void);
}

#[no_mangle]
pub unsafe extern "C" fn unregister_syscore(syscore: *mut Syscore) {
    mutex_lock(core::ptr::addr_of_mut!(syscore_lock) as *mut c_void);
    list_del(core::ptr::addr_of_mut!((*syscore).node));
    mutex_unlock(core::ptr::addr_of_mut!(syscore_lock) as *mut c_void);
}

#[cfg(CONFIG_PM_SLEEP)]
#[no_mangle]
pub unsafe extern "C" fn syscore_suspend() -> c_int {
    let mut ret: c_int = 0;
    trace_suspend_resume(b"syscore_suspend\0".as_ptr(), 0, true);
    pm_pr_dbg(b"Checking wakeup interrupts\n\0".as_ptr());
    if pm_wakeup_pending() {
        return EBUSY;
    }
    let mut ptr = (*core::ptr::addr_of!(syscore_list)).prev;
    while ptr != core::ptr::addr_of!(syscore_list).cast_mut() {
        let syscore = ptr as *mut Syscore;
        if let Some(suspend) = (*(*syscore).ops).suspend {
            ret = suspend();
            if ret != 0 {
                break;
            }
        }
        ptr = (*ptr).prev;
    }
    trace_suspend_resume(b"syscore_suspend\0".as_ptr(), 0, false);
    if ret != 0 {
        _printk(b"PM: System core suspend callback %pS failed.\n\0".as_ptr());
        let mut ptr = (*core::ptr::addr_of!(syscore_list)).prev;
        while ptr != core::ptr::addr_of!(syscore_list).cast_mut() {
            let syscore = ptr as *mut Syscore;
            if let Some(resume) = (*(*syscore).ops).resume {
                resume();
            }
            ptr = (*ptr).prev;
        }
    }
    ret
}

#[cfg(CONFIG_PM_SLEEP)]
#[no_mangle]
pub unsafe extern "C" fn syscore_resume() {
    trace_suspend_resume(b"syscore_resume\0".as_ptr(), 0, true);
    let mut ptr = (*core::ptr::addr_of!(syscore_list)).prev;
    while ptr != core::ptr::addr_of!(syscore_list).cast_mut() {
        let syscore = ptr as *mut Syscore;
        if let Some(resume) = (*(*syscore).ops).resume {
            pm_pr_dbg(b"Calling %pS\n\0".as_ptr());
            resume();
        }
        ptr = (*ptr).prev;
    }
    trace_suspend_resume(b"syscore_resume\0".as_ptr(), 0, false);
}

#[no_mangle]
pub unsafe extern "C" fn syscore_shutdown() {
    mutex_lock(core::ptr::addr_of_mut!(syscore_lock) as *mut c_void);
    let head = core::ptr::addr_of_mut!(syscore_list);
    let mut ptr = (*head).prev;
    while ptr != head {
        let syscore = ptr as *mut Syscore;
        let ops = (*syscore).ops;
        let shutdown = (*ops).shutdown;
        if let Some(shutdown) = shutdown {
            if initcall_debug != 0 {
                _printk(b"\x016PM: Calling %pS\n\0".as_ptr());
            }
            shutdown((*syscore).data);
        }
        ptr = (*ptr).prev;
    }
    mutex_unlock(core::ptr::addr_of_mut!(syscore_lock) as *mut c_void);
}

core::arch::global_asm!(
    ".pushsection .bss,\"aw\",@nobits",
    ".p2align 3",
    ".local syscore_lock",
    ".type syscore_lock,@object",
    ".size syscore_lock,0x18",
    "syscore_lock:",
    ".zero 0x18",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data,\"aw\",@progbits",
    ".p2align 3",
    ".type syscore_list,@object",
    ".size syscore_list,0x10",
    "syscore_list:",
    ".quad syscore_list",
    ".quad syscore_list",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    ".type __export_symbol_register_syscore,@object",
    "__export_symbol_register_syscore:",
    ".size __export_symbol_register_syscore,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_unregister_syscore,@object",
    "__export_symbol_unregister_syscore:",
    ".size __export_symbol_unregister_syscore,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,register_syscore+0x0",
    ".reloc 0x18,R_X86_64_64,unregister_syscore+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_register_syscore_509,@object",
    "__UNIQUE_ID_addressable_register_syscore_509:",
    ".size __UNIQUE_ID_addressable_register_syscore_509,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_unregister_syscore_510,@object",
    "__UNIQUE_ID_addressable_unregister_syscore_510:",
    ".size __UNIQUE_ID_addressable_unregister_syscore_510,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,register_syscore+0x0",
    ".reloc 0x8,R_X86_64_64,unregister_syscore+0x0",
    ".popsection",
);
