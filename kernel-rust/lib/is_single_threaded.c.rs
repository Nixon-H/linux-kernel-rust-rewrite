// SPDX-License-Identifier: GPL-2.0-or-later

//! Rust implementation of `current_is_single_threaded()`.
//!
//! This is a semantic port of `lib/is_single_threaded.c`. It preserves the upstream fast paths,
//! RCU-protected process/thread-list traversal, kernel-thread and current-thread-group exclusion,
//! the unusual early break on the first non-null nonmatching `mm`, and the read barrier used while
//! traversing threads whose `mm` is being cleared during exit. Raw-pointer unsafe code is required
//! because the API inspects the scheduler's intrusive RCU task lists and C-owned task/mm objects.
//! No C fallback implementation or export shim is used.

use kernel::bindings;
use kernel::prelude::*;
use kernel::sync::atomic::{atomic_load, Relaxed};
use kernel::sync::barrier::{smp_mb, Read};

#[inline]
unsafe fn read_list_next(node: *mut bindings::list_head) -> *mut bindings::list_head {
    // SAFETY: `node` is a valid RCU list node under the caller's traversal contract. A relaxed
    // atomic load is Rust-for-Linux's LKMM-compatible representation of the `READ_ONCE()` used by
    // `list_entry_rcu()`/`list_for_each_entry_rcu()`.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*node).next), Relaxed) }
}

#[inline]
unsafe fn next_task(p: *mut bindings::task_struct) -> *mut bindings::task_struct {
    // SAFETY: `p` is a valid task in the RCU-protected process list. The first operation is the
    // exact `READ_ONCE(p->tasks.next)` part of upstream `next_task()`.
    let node = unsafe { read_list_next(core::ptr::addr_of_mut!((*p).tasks)) };
    // SAFETY: in the kernel task list, every non-head node is the embedded `tasks` member of a
    // `task_struct`. For the process list the head is itself `init_task.tasks`, so converting even
    // the head yields a valid task object rather than a fabricated sentinel container.
    unsafe { kernel::container_of!(node, bindings::task_struct, tasks) }
}

#[inline]
unsafe fn task_flags(p: *mut bindings::task_struct) -> u32 {
    // SAFETY: `flags` is a naturally aligned word in a valid task. The upstream plain read has
    // single-copy behavior here; relaxed atomic access is the well-defined Rust/LKMM form.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*p).flags), Relaxed) }
}

#[inline]
unsafe fn task_mm(p: *mut bindings::task_struct) -> *mut bindings::mm_struct {
    // SAFETY: `mm` is a naturally aligned pointer in a valid task. The relaxed load models the
    // upstream single-copy plain read without introducing ordering.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*p).mm), Relaxed) }
}

#[inline]
unsafe fn task_group_leader(p: *mut bindings::task_struct) -> *mut bindings::task_struct {
    // SAFETY: `group_leader` is a naturally aligned pointer in a valid task. The relaxed load is
    // the well-defined Rust form of the upstream single-copy plain read.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*p).group_leader), Relaxed) }
}

#[inline]
unsafe fn signal_thread_head(p: *mut bindings::task_struct) -> *mut bindings::list_head {
    // SAFETY: a live task in the process list has a valid `signal` pointer for the duration of
    // the RCU read-side critical section. This only forms the member address.
    unsafe { core::ptr::addr_of_mut!((*(*p).signal).thread_head) }
}

#[inline]
unsafe fn scan_processes_for_mm(
    task: *mut bindings::task_struct,
    mm: *mut bindings::mm_struct,
    start: *mut bindings::task_struct,
) -> bool {
    let mut p = start;

    // This is `for_each_process(p)`, with `start` representing `&init_task`. The first
    // `next_task()` happens before the loop body in both implementations.
    loop {
        // SAFETY: `p` is in the RCU-protected circular process list.
        p = unsafe { next_task(p) };
        if p == start {
            break;
        }

        // SAFETY: `p` is a valid process-list task under RCU.
        if unsafe { task_flags(p) } & bindings::PF_KTHREAD != 0 {
            continue;
        }
        // SAFETY: `task` is the current valid task. The comparison is evaluated once per process,
        // as in the upstream loop body.
        if p == unsafe { task_group_leader(task) } {
            continue;
        }

        // SAFETY: `p`'s signal object is protected by the same RCU traversal contract.
        let head = unsafe { signal_thread_head(p) };
        // SAFETY: `head` is a valid RCU list head.
        let mut pos = unsafe { read_list_next(head) };

        // This is the observably equivalent form of `list_for_each_entry_rcu(..., thread_node)`.
        // Unlike a literal container-of-first translation, it never fabricates a `task_struct`
        // pointer for the separate `signal_struct::thread_head` sentinel when the list is empty.
        while pos != head {
            // SAFETY: `pos != head` in this intrusive list means `pos` is a real embedded
            // `thread_node` member of a task object protected by RCU.
            let t = unsafe { kernel::container_of!(pos, bindings::task_struct, thread_node) };

            // SAFETY: `t` is a valid task object under RCU.
            let t_mm = unsafe { task_mm(t) };
            if t_mm == mm {
                return false;
            }
            if !t_mm.is_null() {
                // Upstream intentionally stops scanning this thread group at the first non-null
                // nonmatching mm. It does not break the outer process loop.
                break;
            }

            // `t->mm == NULL`: preserve the exact read barrier before loading the next list link.
            smp_mb(Read);

            // SAFETY: `pos` remains a valid list node for the RCU reader.
            pos = unsafe { read_list_next(pos) };
        }
    }

    true
}

#[inline]
unsafe fn live_ptr(task: *mut bindings::task_struct) -> *const bindings::atomic_t {
    // SAFETY: `task` and its signal object are valid under the function contract.
    unsafe { core::ptr::addr_of!((*(*task).signal).live) }
}

#[inline]
unsafe fn mm_users_ptr(mm: *mut bindings::mm_struct) -> *const bindings::atomic_t {
    // SAFETY: `mm` is valid under the function contract. The nested anonymous structure path is
    // the bindgen representation of upstream `mm->mm_users`.
    unsafe { core::ptr::addr_of!((*mm).__bindgen_anon_1.mm_users) }
}

/// Determine whether the current task does not share its mm with another thread or process.
///
/// # Safety
///
/// This has the same implicit contract as upstream: it must be called in task context for a
/// current thread that has a valid `signal` and a non-null user `mm` (including an mm temporarily
/// installed by `kthread_use_mm()`). The result is a point-in-time answer; callers must provide any
/// higher-level exclusion needed for their subsequent operation.
#[export]
pub unsafe extern "C" fn current_is_single_threaded() -> bool {
    // SAFETY: obtaining the current task pointer is always valid in task context.
    let task = unsafe { bindings::get_current() };
    // Preserve the upstream read order: `current->mm` is read before either atomic fast path.
    // SAFETY: `task` is valid, and `current->mm` is stable while this thread executes.
    let mm = unsafe { (*task).mm };

    // SAFETY: valid current task/signal under the API contract; exact kernel atomic primitive.
    if unsafe { bindings::atomic_read(live_ptr(task)) } != 1 {
        return false;
    }

    // SAFETY: valid mm under the API contract; exact kernel atomic primitive.
    if unsafe { bindings::atomic_read(mm_users_ptr(mm)) } == 1 {
        return true;
    }

    let _rcu = kernel::sync::rcu::read_lock();
    // SAFETY: `init_task` is the permanent process-list anchor and the scan is protected by the
    // RCU guard acquired above. Returning false is the upstream `goto found` path; guard drop
    // performs the same RCU unlock on either exit.
    unsafe { scan_processes_for_mm(task, mm, core::ptr::addr_of_mut!(bindings::init_task)) }
}

struct IsSingleThreadedModule;

impl kernel::Module for IsSingleThreadedModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: IsSingleThreadedModule,
    name: "is_single_threaded",
    authors: ["David Howells", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "current_is_single_threaded implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(is_single_threaded_rust)]
mod tests {
    use super::*;

    #[test]
    fn singleton_mm_fast_path_returns_true_in_kthread_context() {
        // SAFETY: `mm_alloc()` creates a valid mm owned by the caller when non-null.
        let mm = unsafe { bindings::mm_alloc() };
        assert!(!mm.is_null());

        // SAFETY: the test is a kernel thread, so transiently using this privately owned mm is a
        // supported `kthread_use_mm()` scenario. The mm remains referenced by this test.
        unsafe { bindings::kthread_use_mm(mm) };
        // SAFETY: current now satisfies the non-null-mm API contract.
        let result = unsafe { current_is_single_threaded() };
        // SAFETY: reverse the use-mm scope before dropping the caller's mm reference.
        unsafe { bindings::kthread_unuse_mm(mm) };
        // SAFETY: release the reference returned by `mm_alloc()`.
        unsafe { bindings::mmput(mm) };

        assert!(result);
    }

    #[test]
    fn scan_path_returns_true_for_private_mm_with_extra_reference() {
        // SAFETY: as above, this allocates a privately owned mm.
        let mm = unsafe { bindings::mm_alloc() };
        assert!(!mm.is_null());

        // SAFETY: as above, install the private mm only for this scoped test.
        unsafe { bindings::kthread_use_mm(mm) };
        // Force execution beyond the mm_users == 1 fast path without creating a real sharer. The
        // increment is exactly undone before cleanup, so the mm reference accounting remains valid.
        // SAFETY: `mm` is valid and the test owns it.
        unsafe { bindings::atomic_inc(mm_users_ptr(mm).cast_mut()) };
        // SAFETY: current now satisfies the non-null-mm API contract.
        let result = unsafe { current_is_single_threaded() };
        // SAFETY: undo only the artificial increment above.
        unsafe { bindings::atomic_dec(mm_users_ptr(mm).cast_mut()) };
        // SAFETY: reverse the use-mm scope before releasing the allocation reference.
        unsafe { bindings::kthread_unuse_mm(mm) };
        // SAFETY: release the reference returned by `mm_alloc()`.
        unsafe { bindings::mmput(mm) };

        assert!(result);
    }
}
