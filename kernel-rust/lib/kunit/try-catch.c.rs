// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/try-catch.c — KUnit try/catch thread runner — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y. Object-verified compositions:
//! `struct kunit_try_catch` offsets test=0x0, try_result=0x8, try=0x10,
//! catch=0x18, timeout=0x20, context=0x28; `struct kunit` name=0x30,
//! log=0x38, last_seen.line=0x198, last_seen.file=0x1a0; task usage=0x28,
//! vfork_done=0x500, rcu=0x788. errno immediates are -EINTR=-4,
//! -EFAULT=-14, -ETIMEDOUT=-110; NUMA_NO_NODE=-1 and MAX_ERRNO=4095.

use core::sync::atomic::{AtomicI32, Ordering};
use kernel::bindings;
use kernel::ffi::{c_int, c_void};

const EFAULT: c_int = 14;
const EINTR: c_int = 4;
const ETIMEDOUT: c_int = 110;
const MAX_ERRNO_RANGE_START: usize = 0xfffffffffffff000;

#[inline(always)]
unsafe fn atomic_fetch_add_relaxed(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: The caller supplies a valid atomic_t object. Linux atomic_t and
    // AtomicI32 have the same size, alignment, representation, and lock-free
    // fetch-add machine operation on x86_64.
    unsafe { &*(v as *const AtomicI32) }.fetch_add(i, Ordering::Relaxed)
}

#[inline(always)]
unsafe fn atomic_fetch_sub_release(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: The caller supplies a valid atomic_t object. Linux atomic_t and
    // AtomicI32 have the same size, alignment, representation, and lock-free
    // fetch-sub machine operation on x86_64.
    unsafe { &*(v as *const AtomicI32) }.fetch_sub(i, Ordering::Release)
}

#[inline(always)]
unsafe fn refcount_inc(r: *mut bindings::refcount_t) {
    // SAFETY: caller guarantees `r` is valid. `refs` is the first and only
    // counter member used by the upstream refcount implementation.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is a valid atomic counter as established above.
    let old = unsafe { atomic_fetch_add_relaxed(1, refs) };

    if old == 0 {
        // SAFETY: `r` is valid and the warning type is the upstream UAF type.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_UAF,
            )
        };
    } else if old < 0 || old.wrapping_add(1) < 0 {
        // SAFETY: `r` is valid and the warning type is the upstream overflow type.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_OVF,
            )
        };
    }
}

#[inline(always)]
unsafe fn refcount_dec_and_test(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: caller guarantees `r` is valid. `refs` is the upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is a valid atomic counter as established above.
    let old = unsafe { atomic_fetch_sub_release(1, refs) };

    if old > 0 && old == 1 {
        // x86 smp_acquire__after_ctrl_dep() is a compiler barrier; it has no
        // instruction emission but is part of the exact memory ordering.
        core::sync::atomic::compiler_fence(Ordering::Acquire);
        return true;
    }

    if old <= 0 || old.wrapping_sub(1) < 0 {
        // SAFETY: `r` is valid and the warning type is the upstream underflow type.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_SUB_UAF,
            )
        };
    }

    false
}

#[inline(always)]
unsafe fn get_task_struct(t: *mut bindings::task_struct) -> *mut bindings::task_struct {
    // SAFETY: caller guarantees `t` is a valid task; `usage` is its upstream
    // refcount member.
    unsafe { refcount_inc(core::ptr::addr_of_mut!((*t).usage)) };
    t
}

#[inline(always)]
unsafe fn put_task_struct(t: *mut bindings::task_struct) {
    // SAFETY: caller guarantees `t` is a valid task; `usage` is its upstream
    // refcount member.
    if !unsafe { refcount_dec_and_test(core::ptr::addr_of_mut!((*t).usage)) } {
        return;
    }

    // SAFETY: caller guarantees `t` is valid and the upstream contract permits
    // deferring final task destruction through its `rcu` callback head.
    unsafe {
        bindings::call_rcu(
            core::ptr::addr_of_mut!((*t).rcu),
            Some(bindings::__put_task_struct_rcu_cb),
        )
    };
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn kunit_generic_run_threadfn_adapter(data: *mut c_void) -> c_int {
    let try_catch = data as *mut bindings::kunit_try_catch;

    // SAFETY: kthread_create_on_node supplies the live try_catch object passed
    // by kunit_try_catch_run, so all object fields are valid. The upstream ABI
    // requires the function pointers to be non-null; unwrap_unchecked preserves
    // the C indirect-call behavior without panic machinery.
    unsafe {
        (*try_catch).try_result = -EINTR;
        let try_fn = (*try_catch).try_.unwrap_unchecked();
        try_fn((*try_catch).context);
        if (*try_catch).try_result == -EINTR {
            (*try_catch).try_result = 0;
        }
    }

    0
}

/// Throw out of the currently running KUnit try block.
///
/// # Safety
///
/// `try_catch` must be a valid live object and the caller must be executing in
/// the kernel thread created for it, exactly as required by the C API.
#[no_mangle]
pub unsafe extern "C" fn kunit_try_catch_throw(
    try_catch: *mut bindings::kunit_try_catch,
) -> ! {
    // SAFETY: forwarded caller contract; the object is valid for the result store.
    unsafe {
        (*try_catch).try_result = -EFAULT;
        bindings::do_exit(0)
    }
}

/// Run a KUnit try block in a separate kernel thread and invoke its catch handler.
///
/// # Safety
///
/// `try_catch` must be a valid live object initialized by the KUnit core, and
/// `context` must satisfy the upstream try/catch callback contracts.
#[no_mangle]
pub unsafe extern "C" fn kunit_try_catch_run(
    try_catch: *mut bindings::kunit_try_catch,
    context: *mut c_void,
) {
    // SAFETY: forwarded caller contract. All field accesses use the live C
    // object; extern calls are the exact upstream kernel primitives.
    unsafe {
        let test = (*try_catch).test;

        (*try_catch).context = context;
        (*try_catch).try_result = 0;
        let task_struct = bindings::kthread_create_on_node(
            Some(kunit_generic_run_threadfn_adapter),
            try_catch as *mut c_void,
            bindings::NUMA_NO_NODE,
            c"kunit_try_catch_thread".as_ptr().cast(),
        );
        if task_struct as usize > MAX_ERRNO_RANGE_START {
            (*try_catch).try_result = task_struct as isize as c_int;
            let catch_fn = (*try_catch).catch.unwrap_unchecked();
            catch_fn((*try_catch).context);
            return;
        }

        get_task_struct(task_struct);
        /*
         * As for a vfork(2), task_struct->vfork_done (pointing to the
         * underlying kthread->exited) can be used to wait for the end of a
         * kernel thread. It is set to NULL when the thread exits, so we
         * keep a copy here.
         */
        let task_done = (*task_struct).vfork_done;
        bindings::wake_up_process(task_struct);

        let time_remaining =
            bindings::wait_for_completion_timeout(task_done, (*try_catch).timeout) as c_int;
        if time_remaining == 0 {
            (*try_catch).try_result = -ETIMEDOUT;
            bindings::kthread_stop(task_struct);
        }

        put_task_struct(task_struct);
        let exit_code = (*try_catch).try_result;

        if exit_code == 0 {
            return;
        }

        if exit_code == -EFAULT {
            (*try_catch).try_result = 0;
        } else if exit_code == -EINTR {
            if !(*test).last_seen.file.is_null() {
                bindings::_printk(
                    c"\x013    # %s: try faulted: last line seen %s:%d\n".as_ptr().cast(),
                    (*test).name,
                    (*test).last_seen.file,
                    (*test).last_seen.line,
                );
                bindings::kunit_log_append(
                    (*test).log,
                    c"    # %s: try faulted: last line seen %s:%d\n".as_ptr().cast(),
                    (*test).name,
                    (*test).last_seen.file,
                    (*test).last_seen.line,
                );
            } else {
                bindings::_printk(
                    c"\x013    # %s: try faulted\n".as_ptr().cast(),
                    (*test).name,
                );
                bindings::kunit_log_append(
                    (*test).log,
                    c"    # %s: try faulted\n".as_ptr().cast(),
                    (*test).name,
                );
            }
        } else if exit_code == -ETIMEDOUT {
            bindings::_printk(
                c"\x013    # %s: try timed out\n".as_ptr().cast(),
                (*test).name,
            );
            bindings::kunit_log_append(
                (*test).log,
                c"    # %s: try timed out\n".as_ptr().cast(),
                (*test).name,
            );
        } else {
            bindings::_printk(
                c"\x013    # %s: Unknown error: %d\n".as_ptr().cast(),
                (*test).name,
                exit_code,
            );
            bindings::kunit_log_append(
                (*test).log,
                c"    # %s: Unknown error: %d\n".as_ptr().cast(),
                (*test).name,
                exit_code,
            );
        }

        let catch_fn = (*try_catch).catch.unwrap_unchecked();
        catch_fn((*try_catch).context);
    }
}

// Export records and __ADDRESSABLE entries are emitted in one ordered
// global_asm block matching the pristine object.
core::arch::global_asm!(
    // Emit export and addressable records in this one ordered block rather
    // than relying on the relative order of independent global_asm items.
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_try_catch_throw:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_try_catch_throw",
    "__export_symbol_kunit_try_catch_run:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_try_catch_run",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_kunit_try_catch_run_258, @object",
    "__UNIQUE_ID_addressable_kunit_try_catch_run_258:",
    ".quad kunit_try_catch_run",
    ".size __UNIQUE_ID_addressable_kunit_try_catch_run_258, 8",
    ".type __UNIQUE_ID_addressable_kunit_try_catch_throw_257, @object",
    "__UNIQUE_ID_addressable_kunit_try_catch_throw_257:",
    ".quad kunit_try_catch_throw",
    ".size __UNIQUE_ID_addressable_kunit_try_catch_throw_257, 8",
    ".previous",
);
