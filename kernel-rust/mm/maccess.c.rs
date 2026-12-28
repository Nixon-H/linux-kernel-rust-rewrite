// SPDX-License-Identifier: GPL-2.0-only
//! mm/maccess.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - x86-64 `runtime_const_ptr(USER_PTR_MAX)` emits the placeholder mov and
//!   `runtime_ptr_USER_PTR_MAX` relocation section exactly as upstream.
//! - user copies use the exact STAC/CLAC SMAP alternatives (feature 308) and
//!   the inverse-FSRM rep-movs alternative (cpuid 580 plus ALT_FLAG_NOT),
//!   with EX_TYPE_UACCESS exception entries.
//! - kernel nofault accesses use the x86 asm-goto exception composition,
//!   transcribed as equivalent in-assembly fixup blocks targeted by exact
//!   EX_TYPE_UACCESS (3) entries.
//! - `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS` is on, so align is the
//!   compile-time constant zero and all width loops are unconditional.
//! - KMSAN/KASAN instrumentation is empty in this configuration.
//! - `WARN` in `__copy_overflow` is object-empty with `CONFIG_BUG` off.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use core::sync::atomic::{compiler_fence, Ordering};
use kernel::bindings;
use kernel::ffi::{c_long, c_ulong, c_void};

unsafe extern "C" {
    fn nmi_uaccess_okay() -> bool;
    fn copy_from_kernel_nofault_allowed(unsafe_src: *const c_void, size: c_ulong) -> bool;
    fn __access_ok(ptr: *const c_void, size: c_ulong) -> bool;
}

const EFAULT: c_long = 14;
const ERANGE: c_long = 34;

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// pagefault_disable(): increment then compiler barrier.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn pagefault_disable() {
    unsafe {
        // task_struct::pagefault_disabled is at 0x79c in this exact config;
        // use the same memory RMW instruction shape as the C object.
        core::arch::asm!(
            "incl 0x79c({cur})",
            cur = in(reg) get_current(),
            options(nostack, att_syntax),
        );
    }
    compiler_fence(Ordering::SeqCst);
}

/// pagefault_enable(): compiler barrier then decrement.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn pagefault_enable() {
    compiler_fence(Ordering::SeqCst);
    unsafe {
        core::arch::asm!(
            "decl 0x79c({cur})",
            cur = in(reg) get_current(),
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn stac() {
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 308\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "stac\n",
            "775:\n\t",
            ".popsection",
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn clac() {
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 308\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "clac\n",
            "775:\n\t",
            ".popsection",
            options(nostack, att_syntax),
        );
    }
}

/// copy_user_generic(): rep movsb with the inverse-FSRM alternative and
/// one EX_TYPE_UACCESS exception entry from the copy to label 2.
#[inline(always)]
unsafe fn copy_user_generic(to: *mut c_void, from: *const c_void, len: c_ulong) -> c_ulong {
    let mut len_inout = len;
    let to_inout = to as c_ulong;
    let from_inout = from as c_ulong;
    unsafe {
        core::arch::asm!(
            "1:\n\t",
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "rep movsb\n",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 66116\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "call rep_movs_alternative\n",
            "775:\n\t",
            ".popsection\n",
            "2:\n",
            ".pushsection __ex_table, \"aM\", @progbits, 12\n",
            ".balign 4\n",
            ".long (1b) - .\n",
            ".long (2b) - .\n",
            ".long 3\n",
            ".popsection",
            inout("rcx") len_inout,
            inout("rdi") to_inout => _,
            inout("rsi") from_inout => _,
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    len_inout
}

// Rust's concat!/asm template support does not provide a type-dependent second
// template expression cleanly, so the four small access helpers are written
// explicitly below.  Each one is still the same one-load/one-store primitive.

/// Protected u64 kernel read.
#[inline(always)]
unsafe fn kernel_get_u64(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "1: movq ({src}), %rax",
            "movq %rax, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Protected u32 kernel read.
#[inline(always)]
unsafe fn kernel_get_u32(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "1: movl ({src}), %eax",
            "movl %eax, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Protected u16 kernel read.
#[inline(always)]
unsafe fn kernel_get_u16(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "1: movw ({src}), %ax",
            "movw %ax, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Protected u8 kernel read.
#[inline(always)]
unsafe fn kernel_get_u8(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "1: movb ({src}), %al",
            "movb %al, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Protected u64 kernel write.
#[inline(always)]
unsafe fn kernel_put_u64(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "movq ({src}), %rax",
            "1: movq %rax, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Protected u32 kernel write.
#[inline(always)]
unsafe fn kernel_put_u32(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "movl ({src}), %eax",
            "1: movl %eax, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Protected u16 kernel write.
#[inline(always)]
unsafe fn kernel_put_u16(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "movw ({src}), %ax",
            "1: movw %ax, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Protected u8 kernel write.
#[inline(always)]
unsafe fn kernel_put_u8(dst: *mut u8, src: *const u8) -> bool {
    let mut fault: u8 = 0;
    unsafe {
        core::arch::asm!(
            "movb ({src}), %al",
            "1: movb %al, ({dst})",
            "jmp 3f",
            "2: movb $1, ({fault_ptr})",
            "3:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 3",
            ".popsection",
            src = in(reg) src,
            dst = in(reg) dst,
            fault_ptr = in(reg) core::ptr::addr_of_mut!(fault),
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    fault != 0
}

/// Width-descending kernel copy-from loop.  Returns true on first fault.
#[inline(always)]
unsafe fn copy_from_kernel_memory(mut dst: *mut u8, mut src: *const u8, mut size: c_ulong) -> bool {
    while size >= 8 {
        if unsafe { kernel_get_u64(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(8);
        src = src.wrapping_add(8);
        size -= 8;
    }
    while size >= 4 {
        if unsafe { kernel_get_u32(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(4);
        src = src.wrapping_add(4);
        size -= 4;
    }
    while size >= 2 {
        if unsafe { kernel_get_u16(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(2);
        src = src.wrapping_add(2);
        size -= 2;
    }
    while size >= 1 {
        if unsafe { kernel_get_u8(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(1);
        src = src.wrapping_add(1);
        size -= 1;
    }
    false
}

/// Width-descending kernel copy-to loop.  Returns true on first fault.
#[inline(always)]
unsafe fn copy_to_kernel_memory(mut dst: *mut u8, mut src: *const u8, mut size: c_ulong) -> bool {
    while size >= 8 {
        if unsafe { kernel_put_u64(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(8);
        src = src.wrapping_add(8);
        size -= 8;
    }
    while size >= 4 {
        if unsafe { kernel_put_u32(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(4);
        src = src.wrapping_add(4);
        size -= 4;
    }
    while size >= 2 {
        if unsafe { kernel_put_u16(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(2);
        src = src.wrapping_add(2);
        size -= 2;
    }
    while size >= 1 {
        if unsafe { kernel_put_u8(dst, src) } {
            return true;
        }
        dst = dst.wrapping_add(1);
        src = src.wrapping_add(1);
        size -= 1;
    }
    false
}

/// copy_from_kernel_nofault — exact upstream return and pagefault-disable
/// protocol.
///
/// # Safety
///
/// `dst` must be valid writable kernel memory for `size` bytes.  `src` may be
/// unsafe and is accessed through the protected primitive.
#[no_mangle]
pub unsafe extern "C" fn copy_from_kernel_nofault(
    dst: *mut c_void,
    src: *const c_void,
    size: c_ulong,
) -> c_long {
    if !unsafe { copy_from_kernel_nofault_allowed(src, size) } {
        return -ERANGE;
    }
    unsafe { pagefault_disable() };
    let fault = unsafe { copy_from_kernel_memory(dst as *mut u8, src as *const u8, size) };
    unsafe { pagefault_enable() };
    if fault {
        return -EFAULT;
    }
    0
}

/// copy_to_kernel_nofault — exact upstream return and pagefault-disable
/// protocol.
///
/// # Safety
///
/// `src` must be valid readable kernel memory for `size` bytes.  `dst` may be
/// unsafe and is accessed through the protected primitive.
#[no_mangle]
pub unsafe extern "C" fn copy_to_kernel_nofault(
    dst: *mut c_void,
    src: *const c_void,
    size: c_ulong,
) -> c_long {
    unsafe { pagefault_disable() };
    let fault = unsafe { copy_to_kernel_memory(dst as *mut u8, src as *const u8, size) };
    unsafe { pagefault_enable() };
    if fault {
        return -EFAULT;
    }
    0
}

/// strncpy_from_kernel_nofault — byte loop with exact post-increment and
/// fault-position NUL semantics.
///
/// # Safety
///
/// `dst` must be writable for `count` bytes; `unsafe_addr` may fault.
#[no_mangle]
pub unsafe extern "C" fn strncpy_from_kernel_nofault(
    dst: *mut i8,
    unsafe_addr: *const c_void,
    count: c_long,
) -> c_long {
    if count <= 0 {
        return 0;
    }
    if !unsafe { copy_from_kernel_nofault_allowed(unsafe_addr, count as c_ulong) } {
        return -ERANGE;
    }

    let mut d = dst as *mut u8;
    let base = unsafe_addr as c_ulong;
    let mut s = unsafe_addr as *const u8;
    unsafe { pagefault_disable() };
    loop {
        if unsafe { kernel_get_u8(d, s) } {
            unsafe { pagefault_enable() };
            unsafe { *d = 0 };
            return -EFAULT;
        }
        let copied = unsafe { *d };
        d = d.wrapping_add(1);
        s = s.wrapping_add(1);
        let copied_len = ((s as c_ulong).wrapping_sub(base)) as c_long;
        if copied == 0 || copied_len >= count {
            break;
        }
    }
    unsafe { pagefault_enable() };
    unsafe { *d.wrapping_sub(1) = 0 };
    ((s as c_ulong).wrapping_sub(base)) as c_long
}

/// copy_from_user_nofault — access_ok + nmi gate + protected user copy.
///
/// # Safety
///
/// `dst` must be valid writable kernel memory for `size` bytes; `src` is a
/// user pointer and may fault.
#[no_mangle]
pub unsafe extern "C" fn copy_from_user_nofault(
    dst: *mut c_void,
    src: *const c_void,
    size: c_ulong,
) -> c_long {
    if !unsafe { __access_ok(src, size) } {
        return -EFAULT;
    }
    if !unsafe { nmi_uaccess_okay() } {
        return -EFAULT;
    }
    unsafe { pagefault_disable() };
    unsafe { stac() };
    let ret = unsafe { copy_user_generic(dst, src, size) };
    unsafe { clac() };
    unsafe { pagefault_enable() };
    if ret != 0 {
        return -EFAULT;
    }
    0
}

/// copy_to_user_nofault — access_ok + protected user copy.
///
/// # Safety
///
/// `src` must be valid readable kernel memory for `size` bytes; `dst` is a
/// user pointer and may fault.
#[no_mangle]
pub unsafe extern "C" fn copy_to_user_nofault(
    dst: *mut c_void,
    src: *const c_void,
    size: c_ulong,
) -> c_long {
    let mut ret: c_ulong = 1;
    if unsafe { __access_ok(dst as *const c_void, size) } {
        unsafe { pagefault_disable() };
        unsafe { stac() };
        ret = unsafe { copy_user_generic(dst, src, size) };
        unsafe { clac() };
        unsafe { pagefault_enable() };
    }
    if ret != 0 {
        return -EFAULT;
    }
    0
}

/// strncpy_from_user_nofault — exact trailing-NUL/count postprocessing.
///
/// # Safety
///
/// `dst` must be writable for `count` bytes; `unsafe_addr` is a user pointer.
#[no_mangle]
pub unsafe extern "C" fn strncpy_from_user_nofault(
    dst: *mut i8,
    unsafe_addr: *const c_void,
    count: c_long,
) -> c_long {
    if count <= 0 {
        return 0;
    }
    unsafe { pagefault_disable() };
    let mut ret = unsafe {
        bindings::strncpy_from_user(dst as *mut u8, unsafe_addr as *const u8, count)
    };
    unsafe { pagefault_enable() };

    if ret >= count {
        ret = count;
        unsafe { *dst.wrapping_add((ret - 1) as usize) = 0 };
    } else if ret >= 0 {
        ret += 1;
    }
    ret
}

/// strnlen_user_nofault — int-width temporary exactly as upstream.
///
/// # Safety
///
/// `unsafe_addr` is a user pointer and may fault.
#[no_mangle]
pub unsafe extern "C" fn strnlen_user_nofault(
    unsafe_addr: *const c_void,
    count: c_long,
) -> c_long {
    unsafe { pagefault_disable() };
    let ret = unsafe { bindings::strnlen_user(unsafe_addr as *const u8, count) } as i32;
    unsafe { pagefault_enable() };
    ret as c_long
}

/// __copy_overflow — WARN is object-empty in this configuration.
///
/// # Safety
///
/// No runtime effect in this configuration.
#[no_mangle]
pub unsafe extern "C" fn __copy_overflow(_size: i32, _count: c_ulong) {}

// Define the static x86 __access_ok helper in assembly so the runtime-const
// mov exists exactly once, as in the pristine outlined helper.  The symbol is
// local (no .globl), matching upstream's static helper visibility.
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".type __access_ok,@function",
    "__access_ok:",
    "xor %eax,%eax",
    "add %rdi,%rsi",
    "setb %al",
    "movabs $0x0123456789abcdef,%rdx",
    "1:",
    ".pushsection runtime_ptr_USER_PTR_MAX,\"a\"",
    ".long 1b - 8 - .",
    ".popsection",
    "test %rax,%rax",
    "sete %al",
    "cmp %rsi,%rdx",
    "setae %dl",
    "and %edx,%eax",
    "ret",
    ".size __access_ok, .-__access_ok",
    ".previous",
    options(att_syntax),
);

// Define the trivial __weak architecture hook in assembly.  Keeping the body
// out of Rust IR preserves weak-symbol interposition exactly: local callers
// must call the weak symbol rather than constant-fold its fallback body.
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".weak copy_from_kernel_nofault_allowed",
    ".type copy_from_kernel_nofault_allowed,@function",
    "copy_from_kernel_nofault_allowed:",
    "endbr64",
    "mov $1,%al",
    "ret",
    ".size copy_from_kernel_nofault_allowed, .-copy_from_kernel_nofault_allowed",
    ".previous",
    options(att_syntax),
);

// Export metadata: three GPL exports in source order, then one plain export;
// addressable entries reverse that order and retain pristine unique ids.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_copy_from_kernel_nofault:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad copy_from_kernel_nofault",
    "__export_symbol_copy_from_user_nofault:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad copy_from_user_nofault",
    "__export_symbol_copy_to_user_nofault:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad copy_to_user_nofault",
    "__export_symbol___copy_overflow:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __copy_overflow",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable___copy_overflow_464:",
    ".quad __copy_overflow",
    "__UNIQUE_ID_addressable_copy_to_user_nofault_463:",
    ".quad copy_to_user_nofault",
    "__UNIQUE_ID_addressable_copy_from_user_nofault_462:",
    ".quad copy_from_user_nofault",
    "__UNIQUE_ID_addressable_copy_from_kernel_nofault_461:",
    ".quad copy_from_kernel_nofault",
    ".previous",
);
