// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/trace/rethook.c`.
//!
//! Configuration-specific resolutions verified against the pristine object:
//! - CONFIG_FTRACE_VALIDATE_RCU_IS_WATCHING and CONFIG_KPROBE_EVENTS_ON_NOTRACE
//!   are unset, so rethook_try_get() has no rcu_is_watching() check.
//! - CONFIG_BUG is unset, so WARN_ON_ONCE has no output side effects; the two
//!   value-using instances retain exactly their conditions.
//! - struct rethook layout in this config: data @0x0, handler @0x8,
//!   objpool_head pool @0x10 (size 0x38), rcu @0x48, sizeof 0x58.  The
//!   compile-time 88-byte allocation uses kmalloc cache index 1 (the 96-byte
//!   cache) with GFP_KERNEL|__GFP_ZERO = 0xdc0.
//! - struct rethook_node layout: rcu @0x0, llist @0x10, rethook @0x18,
//!   ret_addr @0x20, frame @0x28, sizeof 0x30.  task_struct rethooks is at
//!   offset 0x7f0, task_struct state at 0x18, and pt_regs ip at 0x80.
//! - The file-local callback helpers and the weak arch_rethook_fixup_return()
//!   fallback are assembly-emitted below so their local/weak linkage, exact
//!   names, sizes, tail calls, and section-relative address relocations match
//!   the pristine object.  The six NOKPROBE entries are emitted in the exact
//!   `_kprobe_blacklist` order.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

/// Return-hook callback type: node, data, correct return address, registers.
type RethookHandler = unsafe extern "C" fn(*mut c_void, *mut c_void, u64, *mut c_void);

unsafe extern "C" {
    fn objpool_init(
        pool: *mut c_void,
        num: i32,
        size: i32,
        gfp: u32,
        context: *mut c_void,
        objinit: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32,
        release: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32,
    ) -> i32;
    fn objpool_fini(pool: *mut c_void);
    fn objpool_drop(node: *mut c_void, pool: *mut c_void);
    fn objpool_pop(pool: *mut c_void) -> *mut c_void;
    fn objpool_push(node: *mut c_void, pool: *mut c_void);
    fn arch_rethook_prepare(node: *mut c_void, regs: *mut c_void, mcount: bool);
    fn call_rcu(head: *mut c_void, cb: unsafe extern "C" fn(*mut c_void));
    fn kfree(ptr: *mut c_void);
    fn __kmalloc_cache_noprof(cache: *mut c_void, flags: u32, size: u64) -> *mut c_void;
    fn preempt_schedule_thunk();
    fn preempt_schedule_notrace_thunk();
    fn arch_rethook_fixup_return(regs: *mut c_void, correct_ret_addr: u64);

    // These file-local functions are defined by the assembly blob below.  The
    // declarations deliberately do not make them global Rust symbols.
    fn rethook_init_node(node: *mut c_void, context: *mut c_void) -> i32;
    fn rethook_fini_pool(head: *mut c_void, context: *mut c_void) -> i32;
    fn rethook_free_rcu(head: *mut c_void);
    fn free_rethook_node_rcu(head: *mut c_void);
    fn __rethook_find_ret_addr(tsk: *mut c_void, cur: *mut *mut u8) -> u64;

    static kmalloc_caches: u8;
}

const EINVAL: isize = 22;
const ENOMEM: isize = 12;
const GFP_KERNEL: u32 = 0xcc0;
const GFP_KERNEL_ZERO: u32 = 0xdc0;

const RETHOOK_DATA: usize = 0x00;
const RETHOOK_HANDLER: usize = 0x08;
const RETHOOK_POOL: usize = 0x10;
const RETHOOK_RCU: usize = 0x48;
const RETHOOK_SIZE: u64 = 0x58;

const NODE_LLIST: usize = 0x10;
const NODE_RETHOOK: usize = 0x18;
const NODE_RET_ADDR: usize = 0x20;
const NODE_FRAME: usize = 0x28;
const NODE_SIZE: i32 = 0x30;

const TASK_STATE: usize = 0x18;
const TASK_RETHOOKS: usize = 0x7f0;
const PT_REGS_IP: usize = 0x80;

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut u8 {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut u8
}

/// preempt_disable(): increment the per-cpu preempt count.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// preempt_enable(): decrement and reschedule only when the count hits zero.
#[inline(always)]
unsafe fn preempt_enable() {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
        if zf != 0 {
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
}

/// preempt_disable_notrace(): identical counter increment, notrace interface.
#[inline(always)]
unsafe fn preempt_disable_notrace() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// preempt_enable_notrace(): decrement and use the notrace scheduler thunk.
#[inline(always)]
unsafe fn preempt_enable_notrace() {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
        if zf != 0 {
            core::arch::asm!("call preempt_schedule_notrace_thunk", options(att_syntax));
        }
    }
}

/// Plain pointer-sized volatile read at `base + offset`.
#[inline(always)]
unsafe fn read_u64(base: *mut u8, offset: usize) -> u64 {
    unsafe { core::ptr::read_volatile(base.add(offset) as *const u64) }
}

/// Plain pointer-sized volatile write at `base + offset`.
#[inline(always)]
unsafe fn write_u64(base: *mut u8, offset: usize, value: u64) {
    unsafe { core::ptr::write_volatile(base.add(offset) as *mut u64, value) };
}

/// rethook_get_handler(): the rcu_dereference_check composition is a plain
/// handler load in this configuration.
#[inline(always)]
unsafe fn rethook_get_handler(rh: *mut u8) -> u64 {
    unsafe { read_u64(rh, RETHOOK_HANDLER) }
}

/// Stop using a rethook.
///
/// # Safety
///
/// `rh` must be a valid struct rethook.  This is the upstream kernel internal
/// interface contract.
#[no_mangle]
pub unsafe extern "C" fn rethook_stop(rh: *mut c_void) {
    unsafe { write_u64(rh as *mut u8, RETHOOK_HANDLER, 0) };
}

/// Free struct rethook after all rethook nodes have been released.
///
/// # Safety
///
/// `rh` must be a valid struct rethook whose data has been cleaned as needed;
/// the caller must not touch it after this call, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn rethook_free(rh: *mut c_void) {
    unsafe {
        let rhu = rh as *mut u8;
        write_u64(rhu, RETHOOK_HANDLER, 0);
        call_rcu(rhu.add(RETHOOK_RCU) as *mut c_void, rethook_free_rcu);
    }
}

/// Return a node to its rethook pool, or queue it for RCU freeing when the
/// rethook is already being destroyed.
///
/// # Safety
///
/// `node` must be a valid struct rethook_node no longer installed on the
/// current return-hook shadow stack, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn rethook_recycle(node: *mut c_void) {
    unsafe {
        let nodeu = node as *mut u8;
        let rh = read_u64(nodeu, NODE_RETHOOK) as *mut u8;
        let handler = rethook_get_handler(rh);
        if handler != 0 {
            objpool_push(node, rh.add(RETHOOK_POOL) as *mut c_void);
        } else {
            call_rcu(node, free_rethook_node_rcu);
        }
    }
}

/// Get an unused rethook node from the pool.
///
/// # Safety
///
/// `rh` must be a valid struct rethook.  The upstream contract requires the
/// caller to have disabled preemption.
#[no_mangle]
pub unsafe extern "C" fn rethook_try_get(rh: *mut c_void) -> *mut c_void {
    unsafe {
        let rhu = rh as *mut u8;
        if rethook_get_handler(rhu) == 0 {
            return core::ptr::null_mut();
        }
        objpool_pop(rhu.add(RETHOOK_POOL) as *mut c_void)
    }
}

/// Hook the current function return.
///
/// # Safety
///
/// `node` must be a valid rethook node and `regs` must describe the function
/// entry register state, exactly as required by upstream and the architecture
/// back end.
#[no_mangle]
pub unsafe extern "C" fn rethook_hook(node: *mut c_void, regs: *mut c_void, mcount: bool) {
    unsafe {
        let nodeu = node as *mut u8;
        arch_rethook_prepare(node, regs, mcount);
        let llist = nodeu.add(NODE_LLIST);
        let current = get_current();
        let first = read_u64(current, TASK_RETHOOKS);
        write_u64(llist, 0, first);
        write_u64(current, TASK_RETHOOKS, llist as u64);
    }
}

/// Find the correct return address modified by a rethook.
///
/// # Safety
///
/// `tsk` must be current or not running; `cur` must be valid cursor storage
/// whose pointed-to cursor is initially null, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn rethook_find_ret_addr(
    tsk: *mut c_void,
    frame: u64,
    cur: *mut *mut u8,
) -> u64 {
    unsafe {
        if cur.is_null() {
            return 0;
        }
        let tsku = tsk as *mut u8;
        if tsku != get_current()
            && core::ptr::read_volatile(tsku.add(TASK_STATE) as *const i32) == 0
        {
            return 0;
        }

        loop {
            let ret = __rethook_find_ret_addr(tsk, cur);
            if ret == 0 {
                return 0;
            }
            let node = core::ptr::read_volatile(cur);
            let rhn_frame = read_u64(node.sub(NODE_LLIST), NODE_FRAME);
            if rhn_frame == frame {
                return ret;
            }
        }
    }
}

/// Recycle all rethook nodes left on a dead task.
///
/// # Safety
///
/// Called from delayed_put_task_struct() for a dead task `tk`, under the
/// upstream task lifetime contract.
#[no_mangle]
pub unsafe extern "C" fn rethook_flush_task(tk: *mut c_void) {
    unsafe {
        let tsku = tk as *mut u8;
        let mut node = read_u64(tsku, TASK_RETHOOKS) as *mut u8;
        write_u64(tsku, TASK_RETHOOKS, 0);
        while !node.is_null() {
            let rhn = node.sub(NODE_LLIST) as *mut c_void;
            let next = read_u64(node, 0) as *mut u8;
            preempt_disable();
            rethook_recycle(rhn);
            preempt_enable();
            node = next;
        }
    }
}

/// Allocate and initialize a new rethook.
///
/// # Safety
///
/// Upstream kernel internal allocation interface.  `handler` must be nonzero;
/// `size` is the node allocation size and `num` the number of preallocated
/// nodes.  The return value is a rethook pointer or a kernel ERR_PTR value.
#[no_mangle]
pub unsafe extern "C" fn rethook_alloc(
    data: *mut c_void,
    handler: usize,
    size: i32,
    num: i32,
) -> *mut c_void {
    unsafe {
        if handler == 0 || num <= 0 || size < NODE_SIZE {
            return (-EINVAL) as usize as *mut c_void;
        }

        let cachep = core::ptr::read_volatile((&raw const kmalloc_caches as *const u64).add(1))
            as *mut c_void;
        let rh = __kmalloc_cache_noprof(cachep, GFP_KERNEL_ZERO, RETHOOK_SIZE) as *mut u8;
        if rh.is_null() {
            return (-ENOMEM) as usize as *mut c_void;
        }

        write_u64(rh, RETHOOK_DATA, data as u64);
        write_u64(rh, RETHOOK_HANDLER, handler as u64);

        if objpool_init(
            rh.add(RETHOOK_POOL) as *mut c_void,
            num,
            size,
            GFP_KERNEL,
            rh as *mut c_void,
            rethook_init_node,
            rethook_fini_pool,
        ) != 0
        {
            kfree(rh as *mut c_void);
            return (-ENOMEM) as usize as *mut c_void;
        }
        rh as *mut c_void
    }
}

/// Common return-trampoline handler called by each architecture trampoline.
///
/// # Safety
///
/// Called only from the architecture rethook trampoline with the entry
/// register frame and frame-pointer token established by that trampoline.
#[no_mangle]
pub unsafe extern "C" fn rethook_trampoline_handler(
    regs: *mut c_void,
    frame: u64,
) -> u64 {
    unsafe {
        let mut node: *mut u8 = core::ptr::null_mut();
        let correct_ret_addr = __rethook_find_ret_addr(get_current() as *mut c_void, &mut node);
        if correct_ret_addr == 0 {
            // pr_err(...) followed by BUG_ON(1).  The string label is an
            // assembler-local `.L` label so the symtab stays identical to the
            // pristine compiler object; AL is zero for the variadic printk.
            core::arch::asm!(
                "mov $.Lrethook_err_fmt, %rdi",
                "xor %eax, %eax",
                "call _printk",
                "ud2",
                options(noreturn, att_syntax),
            );
        }

        let regsu = regs as *mut u8;
        write_u64(regsu, PT_REGS_IP, correct_ret_addr);

        preempt_disable_notrace();

        let current = get_current();
        let mut first = read_u64(current, TASK_RETHOOKS) as *mut u8;
        while !first.is_null() {
            let rhn = first.sub(NODE_LLIST);
            if read_u64(rhn, NODE_FRAME) != frame {
                break;
            }
            let rh = read_u64(rhn, NODE_RETHOOK) as *mut u8;
            let handler = rethook_get_handler(rh);
            if handler != 0 {
                let data = read_u64(rh, RETHOOK_DATA) as *mut c_void;
                let func: RethookHandler = core::mem::transmute(handler as usize);
                func(
                    rhn as *mut c_void,
                    data,
                    correct_ret_addr,
                    regs,
                );
            }

            if first == node {
                break;
            }
            first = read_u64(first, 0) as *mut u8;
        }

        arch_rethook_fixup_return(regs, correct_ret_addr);

        first = read_u64(current, TASK_RETHOOKS) as *mut u8;
        let after_node = read_u64(node, 0);
        write_u64(current, TASK_RETHOOKS, after_node);
        write_u64(node, 0, 0);

        while !first.is_null() {
            let rhn = first.sub(NODE_LLIST) as *mut c_void;
            first = read_u64(first, 0) as *mut u8;
            rethook_recycle(rhn);
        }
        preempt_enable_notrace();

        correct_ret_addr
    }
}

// Exact file-local helper functions.  Keeping these as assembly preserves
// their local linkage and exact callback addresses/relocations.  In
// particular, `.quad __rethook_find_ret_addr` in the blacklist below resolves
// to the section-relative `.text + 0x10` form just as in the pristine object
// when this helper is placed first at the same offsets; even when rustc orders
// Rust functions differently, the relocation remains local rather than a
// spurious global undefined.
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".p2align 4",
    ".type rethook_init_node,@function",
    "rethook_init_node:",
    "endbr64",
    "mov %rsi,0x18(%rdi)",
    "xor %eax,%eax",
    "ret",
    ".size rethook_init_node, .-rethook_init_node",
    ".p2align 4",
    ".type __rethook_find_ret_addr,@function",
    "__rethook_find_ret_addr:",
    "endbr64",
    "mov (%rsi),%rax",
    "test %rax,%rax",
    "jne 1f",
    "mov 0x7f0(%rdi),%rax",
    "jmp 2f",
    "1:",
    "mov (%rax),%rax",
    "2:",
    "test %rax,%rax",
    "je 3f",
    "cmpq $arch_rethook_trampoline,0x10(%rax)",
    "je 1b",
    "mov %rax,(%rsi)",
    "mov 0x10(%rax),%rax",
    "ret",
    "3:",
    "ret",
    ".size __rethook_find_ret_addr, .-__rethook_find_ret_addr",
    ".p2align 4",
    ".type rethook_free_rcu,@function",
    "rethook_free_rcu:",
    "endbr64",
    "sub $0x38,%rdi",
    "jmp objpool_fini",
    ".size rethook_free_rcu, .-rethook_free_rcu",
    ".p2align 4",
    ".type rethook_fini_pool,@function",
    "rethook_fini_pool:",
    "endbr64",
    "mov %rsi,%rdi",
    "call kfree",
    "xor %eax,%eax",
    "ret",
    ".size rethook_fini_pool, .-rethook_fini_pool",
    ".p2align 4",
    ".type free_rethook_node_rcu,@function",
    "free_rethook_node_rcu:",
    "endbr64",
    "mov 0x18(%rdi),%rax",
    "lea 0x10(%rax),%rsi",
    "jmp objpool_drop",
    ".size free_rethook_node_rcu, .-free_rethook_node_rcu",
    ".p2align 4",
    ".weak arch_rethook_fixup_return",
    ".type arch_rethook_fixup_return,@function",
    "arch_rethook_fixup_return:",
    "endbr64",
    "ret",
    ".size arch_rethook_fixup_return, .-arch_rethook_fixup_return",
    ".previous",
    options(att_syntax),
);

// Byte-exact printk string: KERN_ERR byte 0x01 followed by ASCII '3', the
// pr_fmt prefix, the explicit message (which itself begins with "rethook:"),
// newline, and NUL.  Total length is exactly 82 bytes.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    ".Lrethook_err_fmt:",
    ".byte 1",
    ".ascii \"3rethook: rethook: Return address not found! Maybe there is a bug in the kernel\\n\"",
    ".byte 0",
    ".previous",
);

// NOKPROBE_SYMBOL records in exact pristine order.  The section is writable
// and aligned to eight bytes exactly like the compiler-emitted object.  Each
// file-local label is an eight-byte object symbol in the same order and with
// the same names as the pristine object.
core::arch::global_asm!(
    ".section \"_kprobe_blacklist\",\"aw\"",
    ".balign 8",
    ".type _kbl_addr_rethook_trampoline_handler,@object",
    "_kbl_addr_rethook_trampoline_handler:",
    ".quad rethook_trampoline_handler",
    ".size _kbl_addr_rethook_trampoline_handler, 8",
    ".type _kbl_addr_rethook_find_ret_addr,@object",
    "_kbl_addr_rethook_find_ret_addr:",
    ".quad rethook_find_ret_addr",
    ".size _kbl_addr_rethook_find_ret_addr, 8",
    ".type _kbl_addr___rethook_find_ret_addr,@object",
    "_kbl_addr___rethook_find_ret_addr:",
    ".quad __rethook_find_ret_addr",
    ".size _kbl_addr___rethook_find_ret_addr, 8",
    ".type _kbl_addr_rethook_hook,@object",
    "_kbl_addr_rethook_hook:",
    ".quad rethook_hook",
    ".size _kbl_addr_rethook_hook, 8",
    ".type _kbl_addr_rethook_try_get,@object",
    "_kbl_addr_rethook_try_get:",
    ".quad rethook_try_get",
    ".size _kbl_addr_rethook_try_get, 8",
    ".type _kbl_addr_rethook_recycle,@object",
    "_kbl_addr_rethook_recycle:",
    ".quad rethook_recycle",
    ".size _kbl_addr_rethook_recycle, 8",
    ".previous",
);

// The pristine compiler object carries empty .data and .bss section headers.
// Reference both sections without emitting bytes so the same empty sections
// exist here too.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".previous",
    ".section .bss,\"aw\",@nobits",
    ".previous",
);
