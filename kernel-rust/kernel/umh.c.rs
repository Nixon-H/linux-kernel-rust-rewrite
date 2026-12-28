// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `kernel/umh.c`.
//!
//! Config-verified compositions: CONFIG_SYSCTL is absent, so the capability
//! sysctl table/initcall and all writable accesses to the two static capability
//! sets are absent. GCC consequently constant-folds both CAP_FULL_SET values;
//! the emitted lock-protected intersection is with the immediate
//! `0x1ffffffffff`. CONFIG_STATIC_USERMODEHELPER, CONFIG_FREEZER,
//! CONFIG_LOCKDEP, and CONFIG_MODULE_UNLOAD are absent. `try_to_freeze()` and
//! lockdep work/completion initialization therefore evaporate.
//! Object-verified subprocess_info layout: work +0, complete +0x20,
//! path/argv/envp +0x28/+0x30/+0x38, wait/retval +0x40/+0x44,
//! init/cleanup/data +0x48/+0x50/+0x58, size 0x60.

#![allow(dead_code)]
#![allow(improper_ctypes)]

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, Ordering};

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong};

unsafe extern "C" {
    fn up_read(sem: *mut c_void);
    fn down_read(sem: *mut c_void);
    fn up_write(sem: *mut c_void);
    fn down_write(sem: *mut c_void);
    fn prepare_to_wait(
        head: *mut c_void,
        entry: *mut bindings::wait_queue_entry,
        state: c_int,
    );
    fn prepare_to_wait_event(
        head: *mut c_void,
        entry: *mut bindings::wait_queue_entry,
        state: c_int,
    ) -> c_long;
    fn finish_wait(head: *mut c_void, entry: *mut bindings::wait_queue_entry);
    fn init_wait_entry(entry: *mut bindings::wait_queue_entry, flags: c_int);
    fn schedule();
    fn schedule_timeout(timeout: c_long) -> c_long;
    fn __wake_up(head: *mut c_void, mode: c_int, nr_exclusive: c_int, key: *mut c_void);
    fn autoremove_wake_function(
        entry: *mut bindings::wait_queue_entry,
        mode: c_uint,
        flags: c_int,
        key: *mut c_void,
    ) -> c_int;

    fn kfree(ptr: *mut c_void);
    fn complete(completion: *mut bindings::completion);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn flush_signal_handlers(task: *mut bindings::task_struct, force_default: c_int);
    fn set_user_nice(task: *mut bindings::task_struct, nice: c_long);
    fn prepare_kernel_cred(task: *mut bindings::task_struct) -> *mut bindings::cred;
    fn abort_creds(cred: *mut bindings::cred);
    fn commit_creds(cred: *mut bindings::cred) -> c_int;
    fn wait_for_initramfs();
    fn kernel_execve(
        path: *const c_char,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> c_int;
    fn do_exit(error_code: c_long) -> !;
    fn kernel_sigaction(sig: c_int, handler: usize);
    fn user_mode_thread(
        func: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        arg: *mut c_void,
        flags: c_ulong,
    ) -> c_int;
    fn kernel_wait(pid: c_int, stat: *mut c_int) -> c_int;

    fn __kmalloc_cache_noprof(
        cache: *mut bindings::kmem_cache,
        flags: c_uint,
        size: c_ulong,
    ) -> *mut c_void;
    fn queue_work_on(
        cpu: c_int,
        wq: *mut bindings::workqueue_struct,
        work: *mut bindings::work_struct,
    ) -> bool;
    fn wait_for_completion_state(completion: *mut bindings::completion, state: c_uint) -> c_int;

    #[link_name = "kmalloc_caches"]
    static kmalloc_caches: c_void;
    static system_dfl_wq: *mut bindings::workqueue_struct;

    // Defined in object-controlled .data/.bss blobs below.
    static usermodehelper_disabled_waitq: c_void;
    static running_helpers_waitq: c_void;
    static usermodehelper_disabled: c_int;
    static running_helpers: c_int;
    static umhelper_sem: c_void;
    static umh_sysctl_lock: c_void;
}

const UMH_NO_WAIT: c_int = 0;
const UMH_WAIT_PROC: c_int = 0x02;
const UMH_KILLABLE: c_int = 0x04;
const UMH_FREEZABLE: c_int = 0x08;
const UMH_ENABLED: c_int = 0;
const UMH_DISABLED: c_int = 2;

const TASK_INTERRUPTIBLE: c_int = 1;
const TASK_UNINTERRUPTIBLE: c_int = 2;
const TASK_KILLABLE: c_uint = 0x100;
const TASK_FREEZABLE: c_uint = 0x2000;
const SIGCHLD: c_int = 17;
const SIG_DFL: usize = 0;
const SIG_IGN: usize = 1;
const CLONE_PARENT: c_ulong = 0x8000;
const WORK_CPU_UNBOUND: c_int = 2;
const RUNNING_HELPERS_TIMEOUT: c_long = 1250; // 5 * HZ, HZ=250
const CAP_FULL_SET: u64 = 0x1ffffffffff;
const WORK_STRUCT_NO_POOL: i64 = 0xfffffffe00000;
const SUBPROCESS_INFO_SIZE: c_ulong = 0x60;
const ENOMEM: c_int = 12;
const EBUSY: c_int = 16;
const EINVAL: c_int = 22;
const EAGAIN: c_int = 11;

/// `current` — x86 this_cpu_read_stable(const_current_task).
#[inline(always)]
unsafe fn current_task() -> *mut bindings::task_struct {
    let task: *mut bindings::task_struct;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {0}",
            out(reg) task,
            options(nostack, att_syntax),
        );
    }
    task
}

#[inline(always)]
unsafe fn running_helpers_atomic() -> *mut AtomicI32 {
    (&raw const running_helpers).cast_mut().cast::<AtomicI32>()
}

#[inline(always)]
unsafe fn read_running_helpers() -> c_int {
    unsafe { (*running_helpers_atomic()).load(Ordering::Relaxed) }
}

/// helper_lock(): atomic_inc plus the memory-barrier composition.
#[inline(always)]
unsafe fn helper_lock() {
    unsafe {
        (*running_helpers_atomic()).fetch_add(1, Ordering::Relaxed);
        core::sync::atomic::compiler_fence(Ordering::SeqCst);
    }
}

/// helper_unlock(): atomic_dec_and_test, then wake the disable waiters.
#[inline(always)]
unsafe fn helper_unlock() {
    unsafe {
        if (*running_helpers_atomic()).fetch_sub(1, Ordering::Relaxed) == 1 {
            __wake_up(
                (&raw const running_helpers_waitq).cast_mut(),
                3,
                1,
                core::ptr::null_mut(),
            );
        }
    }
}

/// Initialize the exact DEFINE_WAIT(autoremove) stack object.
#[inline(always)]
unsafe fn init_define_wait(wait: *mut bindings::wait_queue_entry) {
    unsafe {
        (*wait).flags = 0;
        (*wait).private = current_task().cast::<c_void>();
        (*wait).func = Some(autoremove_wake_function);
        let entry = core::ptr::addr_of_mut!((*wait).entry);
        (*entry).next = entry;
        (*entry).prev = entry;
    }
}

/// Initialize DECLARE_COMPLETION_ONSTACK (LOCKDEP absent: static initializer form).
#[inline(always)]
unsafe fn init_completion(completion: *mut bindings::completion) {
    unsafe {
        (*completion).done = 0;
        let list = core::ptr::addr_of_mut!((*completion).wait.task_list);
        (*list).next = list;
        (*list).prev = list;
    }
}

/// `___wait_cond_timeout(condition)` exactly, including its timeout adjustment.
#[inline(always)]
fn wait_cond_timeout(condition: bool, ret: &mut c_long) -> bool {
    if condition && *ret == 0 {
        *ret = 1;
    }
    condition || *ret == 0
}

/// Free subprocess info after invoking its optional cleanup hook.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn call_usermodehelper_freeinfo(info: *mut bindings::subprocess_info) {
    unsafe {
        if let Some(cleanup) = (*info).cleanup {
            cleanup(info);
        }
        kfree(info.cast::<c_void>());
    }
}

/// Complete or take ownership of subprocess info exactly as `umh_complete`.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn umh_complete(sub_info: *mut bindings::subprocess_info) {
    unsafe {
        let slot = core::ptr::addr_of_mut!((*sub_info).complete).cast::<AtomicUsizeShim>();
        let comp = (*slot).swap(0) as *mut bindings::completion;
        if comp.is_null() {
            call_usermodehelper_freeinfo(sub_info);
        } else {
            complete(comp);
        }
    }
}

// Newtype-free atomic pointer shim: identical layout to usize, used only for xchg.
#[repr(transparent)]
struct AtomicUsizeShim(core::sync::atomic::AtomicUsize);
impl AtomicUsizeShim {
    #[inline(always)]
    fn swap(&self, value: usize) -> usize {
        self.0.swap(value, Ordering::Relaxed)
    }
}

/// Async worker that execs the usermode application.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn call_usermodehelper_exec_async(data: *mut c_void) -> c_int {
    unsafe {
        let sub_info = data.cast::<bindings::subprocess_info>();
        let current = current_task();
        let mut retval: c_int = -ENOMEM;

        let sighand = (*current).sighand;
        _raw_spin_lock_irq(core::ptr::addr_of_mut!((*sighand).siglock).cast::<c_void>());
        flush_signal_handlers(current, 1);
        let sighand = (*current).sighand;
        _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*sighand).siglock).cast::<c_void>());

        // fs_struct is opaque to bindgen in this configuration; umask is at +0xc.
        (*(*current).fs.cast::<u8>().add(0xc).cast::<c_int>()) = 0o22;
        set_user_nice(current, 0);

        let new = prepare_kernel_cred(current);
        if !new.is_null() {
            _raw_spin_lock((&raw const umh_sysctl_lock).cast_mut());
            // Both static sets are provably CAP_FULL_SET in the SYSCTL-off object.
            (*new).cap_bset.val &= CAP_FULL_SET;
            (*new).cap_inheritable.val &= CAP_FULL_SET;
            _raw_spin_unlock((&raw const umh_sysctl_lock).cast_mut());

            if let Some(init) = (*sub_info).init {
                retval = init(sub_info, new);
                if retval != 0 {
                    abort_creds(new);
                    return umh_exec_async_out(sub_info, retval);
                }
            }

            commit_creds(new);
            wait_for_initramfs();
            retval = kernel_execve(
                (*sub_info).path,
                (*sub_info).argv.cast::<*const c_char>(),
                (*sub_info).envp.cast::<*const c_char>(),
            );
        }

        umh_exec_async_out(sub_info, retval)
    }
}

#[inline(always)]
unsafe fn umh_exec_async_out(
    sub_info: *mut bindings::subprocess_info,
    retval: c_int,
) -> c_int {
    unsafe {
        (*sub_info).retval = retval;
        if (*sub_info).wait & UMH_WAIT_PROC == 0 {
            umh_complete(sub_info);
        }
        if retval == 0 {
            0
        } else {
            do_exit(0);
        }
    }
}

/// Handles UMH_WAIT_PROC.
unsafe fn call_usermodehelper_exec_sync(sub_info: *mut bindings::subprocess_info) {
    unsafe {
        kernel_sigaction(SIGCHLD, SIG_DFL);
        let pid = user_mode_thread(
            Some(call_usermodehelper_exec_async),
            sub_info.cast::<c_void>(),
            SIGCHLD as c_ulong,
        );
        if pid < 0 {
            (*sub_info).retval = pid;
        } else {
            kernel_wait(pid, core::ptr::addr_of_mut!((*sub_info).retval));
        }
        kernel_sigaction(SIGCHLD, SIG_IGN);
        umh_complete(sub_info);
    }
}

/// Workqueue body for usermode-helper execution.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn call_usermodehelper_exec_work(work: *mut bindings::work_struct) {
    unsafe {
        // struct work is the first subprocess_info member, so container_of is identity.
        let sub_info = work.cast::<bindings::subprocess_info>();
        if (*sub_info).wait & UMH_WAIT_PROC != 0 {
            call_usermodehelper_exec_sync(sub_info);
        } else {
            let pid = user_mode_thread(
                Some(call_usermodehelper_exec_async),
                sub_info.cast::<c_void>(),
                CLONE_PARENT | SIGCHLD as c_ulong,
            );
            if pid < 0 {
                (*sub_info).retval = pid;
                umh_complete(sub_info);
            }
        }
    }
}

/// Try to acquire the usermode-helper read lock.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn usermodehelper_read_trylock() -> c_int {
    unsafe {
        let mut wait: bindings::wait_queue_entry = core::mem::zeroed();
        init_define_wait(&mut wait);
        let mut ret: c_int = 0;

        down_read((&raw const umhelper_sem).cast_mut());
        loop {
            prepare_to_wait(
                (&raw const usermodehelper_disabled_waitq).cast_mut(),
                &mut wait,
                TASK_INTERRUPTIBLE,
            );
            let disabled = core::ptr::read_volatile(&raw const usermodehelper_disabled);
            if disabled == UMH_ENABLED {
                break;
            }
            if disabled == UMH_DISABLED {
                ret = -EAGAIN;
            }
            up_read((&raw const umhelper_sem).cast_mut());
            if ret != 0 {
                break;
            }
            schedule();
            // CONFIG_FREEZER unset: try_to_freeze() evaporates.
            down_read((&raw const umhelper_sem).cast_mut());
        }
        finish_wait(
            (&raw const usermodehelper_disabled_waitq).cast_mut(),
            &mut wait,
        );
        ret
    }
}

/// Acquire the usermode-helper read lock, waiting up to `timeout` jiffies.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn usermodehelper_read_lock_wait(timeout: c_long) -> c_long {
    unsafe {
        let mut wait: bindings::wait_queue_entry = core::mem::zeroed();
        init_define_wait(&mut wait);

        if timeout < 0 {
            return -EINVAL as c_long;
        }

        let mut timeout = timeout;
        down_read((&raw const umhelper_sem).cast_mut());
        loop {
            prepare_to_wait(
                (&raw const usermodehelper_disabled_waitq).cast_mut(),
                &mut wait,
                TASK_UNINTERRUPTIBLE,
            );
            if core::ptr::read_volatile(&raw const usermodehelper_disabled) == UMH_ENABLED {
                break;
            }
            up_read((&raw const umhelper_sem).cast_mut());
            timeout = schedule_timeout(timeout);
            if timeout == 0 {
                break;
            }
            down_read((&raw const umhelper_sem).cast_mut());
        }
        finish_wait(
            (&raw const usermodehelper_disabled_waitq).cast_mut(),
            &mut wait,
        );
        timeout
    }
}

/// Release the usermode-helper read lock.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn usermodehelper_read_unlock() {
    unsafe {
        up_read((&raw const umhelper_sem).cast_mut());
    }
}

/// Modify usermodehelper_disabled and wake waiters.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn __usermodehelper_set_disable_depth(depth: c_int) {
    unsafe {
        down_write((&raw const umhelper_sem).cast_mut());
        core::ptr::write_volatile(
            &raw const usermodehelper_disabled as *mut c_int,
            depth,
        );
        __wake_up(
            (&raw const usermodehelper_disabled_waitq).cast_mut(),
            3,
            1,
            core::ptr::null_mut(),
        );
        up_write((&raw const umhelper_sem).cast_mut());
    }
}

/// Disable new helpers and wait for running helpers to finish.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn __usermodehelper_disable(depth: c_int) -> c_int {
    unsafe {
        if depth == 0 {
            return -EINVAL;
        }

        down_write((&raw const umhelper_sem).cast_mut());
        core::ptr::write_volatile(
            &raw const usermodehelper_disabled as *mut c_int,
            depth,
        );
        up_write((&raw const umhelper_sem).cast_mut());

        // wait_event_timeout(running_helpers_waitq,
        //                    atomic_read(&running_helpers) == 0,
        //                    RUNNING_HELPERS_TIMEOUT)
        let mut ret: c_long = RUNNING_HELPERS_TIMEOUT;
        if !wait_cond_timeout(read_running_helpers() == 0, &mut ret) {
            let mut wait: bindings::wait_queue_entry = core::mem::zeroed();
            init_wait_entry(&mut wait, 0);
            loop {
                prepare_to_wait_event(
                    (&raw const running_helpers_waitq).cast_mut(),
                    &mut wait,
                    TASK_UNINTERRUPTIBLE,
                );
                if wait_cond_timeout(read_running_helpers() == 0, &mut ret) {
                    break;
                }
                ret = schedule_timeout(ret);
                if wait_cond_timeout(read_running_helpers() == 0, &mut ret) {
                    break;
                }
            }
            finish_wait(
                (&raw const running_helpers_waitq).cast_mut(),
                &mut wait,
            );
        }

        if ret != 0 {
            return 0;
        }
        __usermodehelper_set_disable_depth(UMH_ENABLED);
        -EAGAIN
    }
}

/// Initialize the embedded work item exactly as INIT_WORK.
#[inline(always)]
unsafe fn init_umh_work(
    work: *mut bindings::work_struct,
    func: unsafe extern "C" fn(*mut bindings::work_struct),
) {
    unsafe {
        (*work).data.counter = WORK_STRUCT_NO_POOL;
        let entry = core::ptr::addr_of_mut!((*work).entry);
        (*entry).next = entry;
        (*entry).prev = entry;
        (*work).func = Some(func);
    }
}

/// Prepare a usermode-helper subprocess.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn call_usermodehelper_setup(
    path: *const c_char,
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
    gfp_mask: c_uint,
    init: Option<unsafe extern "C" fn(*mut bindings::subprocess_info, *mut bindings::cred) -> c_int>,
    cleanup: Option<unsafe extern "C" fn(*mut bindings::subprocess_info)>,
    data: *mut c_void,
) -> *mut bindings::subprocess_info {
    unsafe {
        // sizeof subprocess_info is 96. Its special kmalloc index is 1; the
        // type row is bit 4 of the caller-supplied flags, row stride 0x70.
        let row = ((gfp_mask >> 4) & 1) as usize;
        let base = &raw const kmalloc_caches as *const u8;
        let cache = core::ptr::read(base.add(row * 0x70 + 8).cast::<*mut bindings::kmem_cache>());
        let sub_info = __kmalloc_cache_noprof(
            cache,
            gfp_mask | 0x100,
            SUBPROCESS_INFO_SIZE,
        )
        .cast::<bindings::subprocess_info>();
        if sub_info.is_null() {
            return sub_info;
        }

        init_umh_work(
            core::ptr::addr_of_mut!((*sub_info).work),
            call_usermodehelper_exec_work,
        );
        // CONFIG_STATIC_USERMODEHELPER unset: use the caller's path.
        (*sub_info).path = path;
        (*sub_info).argv = argv;
        (*sub_info).envp = envp;
        (*sub_info).cleanup = cleanup;
        (*sub_info).init = init;
        (*sub_info).data = data;
        sub_info
    }
}

/// Start a usermode application.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn call_usermodehelper_exec(
    sub_info: *mut bindings::subprocess_info,
    wait: c_int,
) -> c_int {
    unsafe {
        let mut state: c_uint = TASK_UNINTERRUPTIBLE as c_uint;
        let mut done: bindings::completion = core::mem::zeroed();
        init_completion(&mut done);
        let mut retval: c_int = 0;

        if (*sub_info).path.is_null() {
            call_usermodehelper_freeinfo(sub_info);
            return -EINVAL;
        }

        helper_lock();
        if core::ptr::read_volatile(&raw const usermodehelper_disabled) != UMH_ENABLED {
            retval = -EBUSY;
            call_usermodehelper_freeinfo(sub_info);
            helper_unlock();
            return retval;
        }

        // strlen(path)==0 is exactly a first-byte test.
        if *(*sub_info).path == 0 {
            call_usermodehelper_freeinfo(sub_info);
            helper_unlock();
            return 0;
        }

        (*sub_info).complete = if wait == UMH_NO_WAIT {
            core::ptr::null_mut()
        } else {
            &mut done
        };
        (*sub_info).wait = wait;

        queue_work_on(
            WORK_CPU_UNBOUND,
            core::ptr::read_volatile(&raw const system_dfl_wq),
            core::ptr::addr_of_mut!((*sub_info).work),
        );
        if wait == UMH_NO_WAIT {
            helper_unlock();
            return retval;
        }

        if wait & UMH_FREEZABLE != 0 {
            state |= TASK_FREEZABLE;
        }

        if wait & UMH_KILLABLE != 0 {
            retval = wait_for_completion_state(&mut done, state | TASK_KILLABLE);
            if retval != 0 {
                // If completion was already consumed, continue with the
                // uninterruptible wait; otherwise the caller owns sub_info.
                let slot = core::ptr::addr_of_mut!((*sub_info).complete).cast::<AtomicUsizeShim>();
                if (*slot).swap(0) != 0 {
                    helper_unlock();
                    return retval;
                }
            } else {
                retval = (*sub_info).retval;
                call_usermodehelper_freeinfo(sub_info);
                helper_unlock();
                return retval;
            }
        }

        wait_for_completion_state(&mut done, state);
        retval = (*sub_info).retval;
        call_usermodehelper_freeinfo(sub_info);
        helper_unlock();
        retval
    }
}

/// Prepare and start a usermode application.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn call_usermodehelper(
    path: *const c_char,
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
    wait: c_int,
) -> c_int {
    unsafe {
        let gfp_mask: c_uint = if wait == UMH_NO_WAIT { 0x820 } else { 0xcc0 };
        let info = call_usermodehelper_setup(
            path,
            argv,
            envp,
            gfp_mask,
            None,
            None,
            core::ptr::null_mut(),
        );
        if info.is_null() {
            -ENOMEM
        } else {
            call_usermodehelper_exec(info, wait)
        }
    }
}

// .data layout: two DECLARE_WAIT_QUEUE_HEAD objects at 0 and 0x20 with
// self-referential list pointers, followed by usermodehelper_disabled=2.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 16",
    "usermodehelper_disabled_waitq:",
    ".quad 0",
    ".quad usermodehelper_disabled_waitq + 8",
    ".quad usermodehelper_disabled_waitq + 8",
    ".balign 32",
    "running_helpers_waitq:",
    ".quad 0",
    ".quad running_helpers_waitq + 8",
    ".quad running_helpers_waitq + 8",
    "usermodehelper_disabled:",
    ".long 2",
    ".previous",
);

// .bss layout: running_helpers at 0, umhelper_sem at 0x20 (32 bytes), and
// umh_sysctl_lock at 0x40, total size 0x44.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 32",
    "running_helpers:",
    ".zero 4",
    ".balign 32",
    "umhelper_sem:",
    ".zero 32",
    "umh_sysctl_lock:",
    ".zero 4",
    ".previous",
);

// Exports in exact source order: three GPL read-lock symbols then three plain
// usermode-helper API symbols.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_usermodehelper_read_trylock:",
    ".asciz \"GPL\"", ".ascii \"\\0\\0\\0\\0\"", ".balign 8", ".quad usermodehelper_read_trylock",
    "__export_symbol_usermodehelper_read_lock_wait:",
    ".asciz \"GPL\"", ".ascii \"\\0\\0\\0\\0\"", ".balign 8", ".quad usermodehelper_read_lock_wait",
    "__export_symbol_usermodehelper_read_unlock:",
    ".asciz \"GPL\"", ".ascii \"\\0\\0\\0\\0\"", ".balign 8", ".quad usermodehelper_read_unlock",
    "__export_symbol_call_usermodehelper_setup:",
    ".asciz \"\"", ".ascii \"\\0\\0\\0\\0\\0\\0\\0\"", ".balign 8", ".quad call_usermodehelper_setup",
    "__export_symbol_call_usermodehelper_exec:",
    ".asciz \"\"", ".ascii \"\\0\\0\\0\\0\\0\\0\\0\"", ".balign 8", ".quad call_usermodehelper_exec",
    "__export_symbol_call_usermodehelper:",
    ".asciz \"\"", ".ascii \"\\0\\0\\0\\0\\0\\0\\0\"", ".balign 8", ".quad call_usermodehelper",
    ".previous",
);

// __ADDRESSABLE entries in reverse export order.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad call_usermodehelper",
    ".quad call_usermodehelper_exec",
    ".quad call_usermodehelper_setup",
    ".quad usermodehelper_read_unlock",
    ".quad usermodehelper_read_lock_wait",
    ".quad usermodehelper_read_trylock",
    ".previous",
);
