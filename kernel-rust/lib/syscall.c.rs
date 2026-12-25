// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `lib/syscall.c` (batch C).
//!
//! Verified x86-64 configuration: `CONFIG_HAVE_ARCH_TRACEHOOK=y`,
//! `CONFIG_THREAD_INFO_IN_TASK=y`, `CONFIG_USE_X86_SEG_SUPPORT=y`,
//! `CONFIG_IA32_EMULATION` unset, `CONFIG_X86_FRED` unset.  Consequently
//! `THREAD_SIZE=0x4000`, `TOP_OF_KERNEL_STACK_PADDING=0`, `sizeof(pt_regs)=0xa8`,
//! and syscall argument extraction is the native di/si/dx/r10/r8/r9 form.

use core::sync::atomic::{AtomicI32, Ordering};

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

const EAGAIN: c_int = 11;
const THREAD_SIZE: usize = 0x4000;
const TOP_OF_KERNEL_STACK_PADDING: usize = 0;

/// Read the current task through the x86 `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: this is the exact non-volatile per-cpu current-task read composition used by x86
    // when CONFIG_USE_X86_SEG_SUPPORT=y.  It only reads the current CPU's immutable-for-this-task
    // current pointer and does not mutate state.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// Increment a refcount unless it is zero, with upstream relaxed cmpxchg and saturation warning.
#[inline(always)]
unsafe fn refcount_inc_not_zero(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: caller guarantees `r` names a live refcount object.  `refcount_t` begins with
    // `atomic_t`, whose only member is the i32 counter; the atomic reference is used only for
    // the same atomic load/cmpxchg operations as upstream.
    let atomic = unsafe {
        let counter = core::ptr::addr_of_mut!((*r).refs.counter);
        &*counter.cast::<AtomicI32>()
    };
    let mut old = atomic.load(Ordering::Relaxed);

    loop {
        if old == 0 {
            break;
        }
        let new = old.wrapping_add(1);
        match atomic.compare_exchange(old, new, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(actual) => old = actual,
        }
    }

    if old < 0 || old.wrapping_add(1) < 0 {
        // SAFETY: `r` is live as established above; this is the upstream saturation diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_NOT_ZERO_OVF,
            );
        }
    }
    old != 0
}

/// Try to pin a task stack, returning the stack pointer on success.
#[inline(always)]
unsafe fn try_get_task_stack(tsk: *mut bindings::task_struct) -> *mut c_void {
    // SAFETY: caller supplies a valid task pointer.  The refcount address is only formed, not
    // dereferenced, here; `refcount_inc_not_zero` performs the atomic access.
    let incremented = unsafe {
        refcount_inc_not_zero(core::ptr::addr_of_mut!((*tsk).stack_refcount))
    };
    if incremented {
        // SAFETY: the successful refcount pin keeps the task stack memory alive for the caller.
        unsafe { (*tsk).stack }
    } else {
        core::ptr::null_mut()
    }
}

/// Compute the x86-64 `task_pt_regs()` address with wrapping pointer arithmetic.
#[inline(always)]
unsafe fn task_pt_regs(task: *mut bindings::task_struct) -> *mut bindings::pt_regs {
    // SAFETY: caller guarantees `task` is valid; this reads only its pinned stack pointer.
    let stack = unsafe { (*task).stack } as usize;
    let top = stack.wrapping_add(THREAD_SIZE.wrapping_sub(TOP_OF_KERNEL_STACK_PADDING));
    top.wrapping_sub(core::mem::size_of::<bindings::pt_regs>()) as *mut bindings::pt_regs
}

/// Extract the native x86-64 syscall argument registers in upstream order.
#[inline(always)]
unsafe fn syscall_get_arguments(
    _task: *mut bindings::task_struct,
    regs: *const bindings::pt_regs,
    args: *mut c_ulong,
) {
    // SAFETY: caller guarantees `regs` and six `args` slots are valid.  CONFIG_IA32_EMULATION
    // is unset, so only the native upstream branch exists in this object.
    unsafe {
        *args = (*regs).di;
        *args.add(1) = (*regs).si;
        *args.add(2) = (*regs).dx;
        *args.add(3) = (*regs).r10;
        *args.add(4) = (*regs).r8;
        *args.add(5) = (*regs).r9;
    }
}

#[inline(never)]
unsafe fn collect_syscall(
    target: *mut bindings::task_struct,
    info: *mut bindings::syscall_info,
) -> c_int {
    let mut args: [c_ulong; 6] = [0; 6];

    // SAFETY: caller upholds the upstream task/info pointer contract.
    if unsafe { try_get_task_stack(target) }.is_null() {
        // SAFETY: `info` is valid for the complete upstream syscall_info object.  The C
        // `sizeof(*info)` memset covers exactly the same bytes as these fields: on x86-64
        // syscall_info is 0x48 bytes with no interior or trailing padding.
        unsafe {
            (*info).sp = 0;
            (*info).data.nr = 0;
            (*info).data.arch = 0;
            (*info).data.instruction_pointer = 0;
            (*info).data.args = [0; 6];
            (*info).data.nr = -1;
        }
        return 0;
    }

    // SAFETY: the stack is pinned and `target` remains a valid task object.
    let regs = unsafe { task_pt_regs(target) };
    if regs.is_null() {
        // SAFETY: dropping the pin acquired above; `target` is the same valid task object.
        unsafe { bindings::put_task_stack(target) };
        return -EAGAIN;
    }

    // SAFETY: `regs` lies inside the pinned task stack.  `info` and `args` are valid for all
    // upstream writes; `put_task_stack` balances the pin before returning.
    unsafe {
        (*info).sp = (*regs).sp as bindings::__u64;
        (*info).data.instruction_pointer = (*regs).ip as bindings::__u64;

        let nr = (*regs).orig_ax as c_int;
        (*info).data.nr = nr;
        if nr != -1 {
            syscall_get_arguments(target, regs, args.as_mut_ptr());
        }

        (*info).data.args[0] = args[0] as bindings::__u64;
        (*info).data.args[1] = args[1] as bindings::__u64;
        (*info).data.args[2] = args[2] as bindings::__u64;
        (*info).data.args[3] = args[3] as bindings::__u64;
        (*info).data.args[4] = args[4] as bindings::__u64;
        (*info).data.args[5] = args[5] as bindings::__u64;

        bindings::put_task_stack(target);
    }
    0
}

/// Discover what a blocked task is doing, exactly as upstream `task_current_syscall`.
///
/// # Safety
///
/// `target` must be a valid task and `info` must be valid for a complete `struct syscall_info`.
/// The caller must uphold the upstream lifetime and synchronization contract for inspecting a
/// potentially concurrent task.
#[no_mangle]
pub unsafe extern "C" fn task_current_syscall(
    target: *mut bindings::task_struct,
    info: *mut bindings::syscall_info,
) -> c_int {
    // SAFETY: both pointers follow the upstream caller contract described above.
    unsafe {
        if target == get_current() {
            return collect_syscall(target, info);
        }

        let state: c_uint = core::ptr::read_volatile(core::ptr::addr_of!((*target).__state));
        if state == 0 {
            return -EAGAIN;
        }

        let ncsw: c_ulong = bindings::wait_task_inactive(target, state);
        if ncsw == 0 {
            return -EAGAIN;
        }
        if collect_syscall(target, info) != 0 {
            return -EAGAIN;
        }
        if bindings::wait_task_inactive(target, state) != ncsw {
            return -EAGAIN;
        }
    }
    0
}
