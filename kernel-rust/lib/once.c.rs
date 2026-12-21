// SPDX-License-Identifier: GPL-2.0-only

//! Pure-Rust implementation of Linux's one-time initialization helpers.
//!
//! The locking/state transitions, deferred-disable control flow, module
//! reference ordering, ABI, and exports of `lib/once.c` are implemented here.
//! Primitive-only helpers expose macro-only allocation/workqueue/static-key
//! operations. They implement none of the once state machine and are not a C
//! fallback or export shim.

use kernel::bindings;
use kernel::ffi::{c_ulong, c_void};
use kernel::prelude::*;

#[repr(C)]
struct OnceWork {
    work: bindings::work_struct,
    key: *mut bindings::static_key_true,
    module: *mut bindings::module,
}

// The validated configuration has neither CONFIG_DEBUG_SPINLOCK nor
// CONFIG_PREEMPT_RT; zero is the complete unlocked representation. The mutex
// representation is likewise owner=0, wait_lock=0, osq tail=0, first_waiter=NULL
// in this configuration. The union preserves size and alignment while keeping
// the storage in Rust. Other configurations require separate validation.
#[cfg(not(any(CONFIG_DEBUG_SPINLOCK, CONFIG_PREEMPT_RT)))]
static mut ONCE_LOCK: bindings::spinlock_t = bindings::spinlock { _bindgen_opaque_blob: 0 };

#[repr(C)]
union MutexZero {
    bytes: [u8; core::mem::size_of::<bindings::mutex>()],
    mutex: core::mem::ManuallyDrop<bindings::mutex>,
}

#[cfg(not(any(CONFIG_DEBUG_SPINLOCK, CONFIG_PREEMPT_RT)))]
static mut ONCE_MUTEX_ZERO: MutexZero = MutexZero {
    bytes: [0; core::mem::size_of::<bindings::mutex>()],
};

#[inline(always)]
fn once_lock() -> *mut bindings::spinlock_t {
    core::ptr::addr_of_mut!(ONCE_LOCK)
}

#[inline(always)]
fn once_mutex() -> *mut bindings::mutex {
    core::ptr::addr_of_mut!(ONCE_MUTEX_ZERO).cast::<bindings::mutex>()
}

unsafe fn once_disable_jump(key: *mut bindings::static_key_true, module: *mut bindings::module) {
    let w = unsafe { bindings::once_kmalloc_obj() }.cast::<OnceWork>();
    if w.is_null() {
        return;
    }
    unsafe {
        bindings::once_init_work(core::ptr::addr_of_mut!((*w).work), Some(once_deferred));
        (*w).key = key;
        (*w).module = module;
        bindings::once_module_get(module);
        bindings::once_schedule_work(core::ptr::addr_of_mut!((*w).work));
    }
}

/// Deferred work callback that disables the static key and releases references.
///
/// # Safety
///
/// Invoked by the kernel workqueue with the embedded first member of `OnceWork`.
unsafe extern "C" fn once_deferred(work: *mut bindings::work_struct) {
    // `work` is the first field, so the upstream container_of calculation is a
    // zero-offset cast for this private representation.
    let w = work.cast::<OnceWork>();
    unsafe {
        let key = (*w).key;
        bindings::once_bug_on_key_disabled(key);
        bindings::once_static_branch_disable(key);
        bindings::once_module_put((*w).module);
        bindings::kfree(w.cast::<c_void>());
    }
}

/// Start a hardirq-safe one-time operation.
///
/// # Safety
///
/// `done` and `flags` must be valid writable storage. When this returns true,
/// the caller must complete through `__do_once_done` on the same CPU/context.
#[export]
pub unsafe extern "C" fn __do_once_start(done: *mut bool, flags: *mut c_ulong) -> bool {
    let irq_flags = unsafe { bindings::spin_lock_irqsave(once_lock()) };
    unsafe { *flags = irq_flags };
    if unsafe { *done } {
        unsafe { bindings::spin_unlock_irqrestore(once_lock(), irq_flags) };
        return false;
    }
    true
}

/// Complete a hardirq-safe one-time operation.
///
/// # Safety
///
/// Must follow a true return from `__do_once_start` with the same objects.
#[export]
pub unsafe extern "C" fn __do_once_done(
    done: *mut bool,
    once_key: *mut bindings::static_key_true,
    flags: *mut c_ulong,
    module: *mut bindings::module,
) {
    unsafe { *done = true };
    let irq_flags = unsafe { *flags };
    unsafe { bindings::spin_unlock_irqrestore(once_lock(), irq_flags) };
    unsafe { once_disable_jump(once_key, module) };
}

/// Start a sleepable one-time operation.
///
/// # Safety
///
/// `done` must be valid writable storage. When true is returned, the caller
/// must complete through `__do_once_sleepable_done`.
#[export]
pub unsafe extern "C" fn __do_once_sleepable_start(done: *mut bool) -> bool {
    unsafe { bindings::mutex_lock(once_mutex()) };
    if unsafe { *done } {
        unsafe { bindings::mutex_unlock(once_mutex()) };
        return false;
    }
    true
}

/// Complete a sleepable one-time operation.
///
/// # Safety
///
/// Must follow a true return from `__do_once_sleepable_start`.
#[export]
pub unsafe extern "C" fn __do_once_sleepable_done(
    done: *mut bool,
    once_key: *mut bindings::static_key_true,
    module: *mut bindings::module,
) {
    unsafe { *done = true };
    unsafe { bindings::mutex_unlock(once_mutex()) };
    unsafe { once_disable_jump(once_key, module) };
}

kernel::export_c_symbol!(__do_once_start);
kernel::export_c_symbol!(__do_once_done);
kernel::export_c_symbol!(__do_once_sleepable_start);
kernel::export_c_symbol!(__do_once_sleepable_done);

struct OnceModule;
impl kernel::Module for OnceModule {
    fn init(_module: &'static ThisModule) -> Result<Self> { Ok(Self) }
}
module! {
    type: OnceModule,
    name: "once",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "One-time initialization helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(once_rust)]
mod tests {
    use super::*;

    fn true_key() -> bindings::static_key_true {
        bindings::static_key_true {
            key: bindings::static_key {
                enabled: bindings::atomic_t { counter: 1 },
            },
        }
    }

    unsafe fn wait_key_disabled(key: *mut bindings::static_key_true) -> bool {
        for _ in 0..100 {
            if !unsafe { bindings::once_static_key_enabled(key) } {
                return true;
            }
            unsafe { bindings::msleep(10) };
        }
        false
    }

    unsafe fn run_irq_once(done: *mut bool, key: *mut bindings::static_key_true) -> bool {
        let mut flags = 0;
        if unsafe { __do_once_start(done, &mut flags) } {
            unsafe { __do_once_done(done, key, &mut flags, core::ptr::null_mut()) };
            true
        } else {
            false
        }
    }

    #[test]
    fn irq_once_runs_once_and_defers_key_disable() {
        let mut done = false;
        let mut key = true_key();
        assert!(unsafe { run_irq_once(&mut done, &mut key) });
        assert!(!unsafe { run_irq_once(&mut done, &mut key) });
        assert!(unsafe { wait_key_disabled(&mut key) });
    }

    #[repr(C)]
    struct OnceContendContext {
        done: bool,
        key: bindings::static_key_true,
        winners: c_int,
    }

    unsafe extern "C" fn once_contender(data: *mut c_void) -> c_int {
        let ctx = data.cast::<OnceContendContext>();
        let mut flags = 0;
        if unsafe { __do_once_start(core::ptr::addr_of_mut!((*ctx).done), &mut flags) } {
            unsafe { (*ctx).winners += 1 };
            unsafe {
                __do_once_done(
                    core::ptr::addr_of_mut!((*ctx).done),
                    core::ptr::addr_of_mut!((*ctx).key),
                    &mut flags,
                    core::ptr::null_mut(),
                )
            };
        }
        0
    }

    #[test]
    fn concurrent_irq_once_admits_exactly_one_winner() {
        let mut context = core::pin::pin!(OnceContendContext {
            done: false,
            key: true_key(),
            winners: 0,
        });
        let ctx = unsafe { core::pin::Pin::get_unchecked_mut(context.as_mut()) } as *mut OnceContendContext;
        let mut tasks = [core::ptr::null_mut::<bindings::task_struct>(); 4];
        for task in &mut tasks {
            *task = unsafe {
                bindings::kthread_create_on_node(
                    Some(once_contender),
                    ctx.cast::<c_void>(),
                    -1,
                    b"once_contender\0".as_ptr().cast(),
                )
            };
            assert!(!unsafe { bindings::IS_ERR((*task).cast::<c_void>()) });
            unsafe { bindings::get_task_struct(*task) };
        }
        for task in tasks {
            unsafe { bindings::wake_up_process(task) };
        }
        for task in tasks {
            unsafe { bindings::kthread_stop_put(task) };
        }
        assert!(unsafe { wait_key_disabled(core::ptr::addr_of_mut!((*ctx).key)) });
        assert_eq!(unsafe { (*ctx).winners }, 1);
        assert!(unsafe { (*ctx).done });
        assert!(!unsafe { bindings::once_static_key_enabled(core::ptr::addr_of_mut!((*ctx).key)) });
    }

    #[test]
    fn sleepable_once_runs_once_and_defers_key_disable() {
        let mut done = false;
        let mut key = true_key();
        assert!(unsafe { __do_once_sleepable_start(&mut done) });
        unsafe { __do_once_sleepable_done(&mut done, &mut key, core::ptr::null_mut()) };
        assert!(!unsafe { __do_once_sleepable_start(&mut done) });
        assert!(unsafe { wait_key_disabled(&mut key) });
    }
}
