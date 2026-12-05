// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's reference-counted klist infrastructure.
//!
//! The upstream tagged-node representation, deletion lifetime rules, iterator
//! reference accounting, waiter publication, locking order, ABI, and GPL
//! exports of `lib/klist.c` are preserved. Primitive-only helpers expose
//! kernel list/refcount/scheduler macro operations that bindgen cannot expand.
//! They implement none of the klist state machine, are not a C fallback
//! implementation, and are not an export shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};
use kernel::prelude::*;
use kernel::sync::atomic::{atomic_load, atomic_store, Acquire, Release};
use kernel::sync::barrier::{mb, Full};

const KNODE_DEAD: usize = 1;
const KNODE_KLIST_MASK: usize = !KNODE_DEAD;

// The validated configuration has neither CONFIG_DEBUG_SPINLOCK nor
// CONFIG_PREEMPT_RT, so spinlock_t is the architecture word whose zero value
// is the unlocked state. Other configurations intentionally expose their
// different bindgen layout and require a configuration-specific initializer.
#[cfg(not(any(CONFIG_DEBUG_SPINLOCK, CONFIG_PREEMPT_RT)))]
static mut KLIST_REMOVE_LOCK: bindings::spinlock_t = bindings::spinlock {
    _bindgen_opaque_blob: 0,
};

static mut KLIST_REMOVE_WAITERS: bindings::list_head = bindings::list_head {
    next: core::ptr::addr_of_mut!(KLIST_REMOVE_WAITERS),
    prev: core::ptr::addr_of_mut!(KLIST_REMOVE_WAITERS),
};

#[inline(always)]
fn remove_lock() -> *mut bindings::spinlock_t {
    core::ptr::addr_of_mut!(KLIST_REMOVE_LOCK)
}

#[inline(always)]
fn remove_waiters_head() -> *mut bindings::list_head {
    core::ptr::addr_of_mut!(KLIST_REMOVE_WAITERS)
}

#[inline(always)]
unsafe fn knode_klist(knode: *mut bindings::klist_node) -> *mut bindings::klist {
    // SAFETY: `knode` is valid by the caller contract; the low bit is the
    // upstream deletion tag and the remaining bits are the list pointer.
    (((unsafe { (*knode).n_klist }) as usize) & KNODE_KLIST_MASK) as *mut bindings::klist
}

#[inline(always)]
unsafe fn knode_dead(knode: *mut bindings::klist_node) -> bool {
    // SAFETY: `knode` is valid by the caller contract.
    ((unsafe { (*knode).n_klist }) as usize) & KNODE_DEAD != 0
}

#[inline(always)]
unsafe fn knode_set_klist(knode: *mut bindings::klist_node, klist: *mut bindings::klist) {
    // SAFETY: `knode` is valid by the caller contract.
    unsafe { (*knode).n_klist = klist.cast::<c_void>() };
    unsafe { bindings::WARN_ON(knode_dead(knode)) };
}

#[inline(always)]
unsafe fn knode_kill(knode: *mut bindings::klist_node) {
    // SAFETY: the caller holds the owning list lock, serializing the tagged
    // pointer update exactly as upstream.
    unsafe {
        bindings::WARN_ON(knode_dead(knode));
        let tagged = ((*knode).n_klist as usize) | KNODE_DEAD;
        (*knode).n_klist = tagged as *mut c_void;
    }
}

#[inline(always)]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::INIT_LIST_HEAD(list) };
}

#[inline(always)]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::list_add(new, head) };
}

#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::list_add_tail(new, head) };
}

#[inline(always)]
unsafe fn list_del(entry: *mut bindings::list_head) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::list_del(entry) };
}

#[inline(always)]
unsafe fn spin_init(lock: *mut bindings::spinlock_t) {
    // SAFETY: the object is valid uninitialized spinlock storage. The static
    // lock class is the Rust equivalent of the upstream macro callsite key.
    unsafe {
        bindings::__spin_lock_init(
            lock,
            b"klist_lock\0".as_ptr().cast(),
            kernel::static_lock_class!().as_ptr(),
        );
    }
}

#[inline(always)]
unsafe fn spin_lock(lock: *mut bindings::spinlock_t) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::spin_lock(lock) };
}

#[inline(always)]
unsafe fn spin_unlock(lock: *mut bindings::spinlock_t) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::spin_unlock(lock) };
}

#[inline(always)]
unsafe fn kref_init(kref: *mut bindings::kref) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::refcount_set(core::ptr::addr_of_mut!((*kref).refcount), 1) };
}

#[inline(always)]
unsafe fn kref_get(kref: *mut bindings::kref) {
    // SAFETY: primitive helper contract.
    unsafe { bindings::refcount_inc(core::ptr::addr_of_mut!((*kref).refcount)) };
}

#[inline(always)]
unsafe fn kref_get_unless_zero(kref: *mut bindings::kref) -> bool {
    // SAFETY: primitive helper contract.
    unsafe { bindings::refcount_inc_not_zero(core::ptr::addr_of_mut!((*kref).refcount)) }
}

#[inline(always)]
unsafe fn kref_dec_and_test(kref: *mut bindings::kref) -> bool {
    // SAFETY: primitive helper contract.
    unsafe { bindings::refcount_dec_and_test(core::ptr::addr_of_mut!((*kref).refcount)) }
}

/// Internal waiter object whose layout matches the upstream private object.
#[repr(C)]
struct KlistWaiter {
    list: bindings::list_head,
    node: *mut bindings::klist_node,
    process: *mut bindings::task_struct,
    woken: c_int,
}

unsafe fn klist_release(n: *mut bindings::klist_node) {
    unsafe {
        bindings::WARN_ON(!knode_dead(n));
        list_del(core::ptr::addr_of_mut!((*n).n_node));
        knode_set_klist(n, core::ptr::null_mut());

        spin_lock(remove_lock());
        let head = remove_waiters_head();
        let mut pos = (*head).next;
        while pos != head {
            let next = (*pos).next;
            let waiter = kernel::container_of!(pos, KlistWaiter, list);

            if (*waiter).node == n {
                let process = (*waiter).process;
                bindings::get_task_struct(process);
                list_del(pos);
                // Publish only after the final waiter and node accesses.
                atomic_store(core::ptr::addr_of_mut!((*waiter).woken), 1, Release);
                mb(Full);
                bindings::wake_up_process(process);
                bindings::put_task_struct(process);
            }
            pos = next;
        }
        spin_unlock(remove_lock());
    }
}

unsafe fn klist_dec_and_del(n: *mut bindings::klist_node) -> bool {
    // SAFETY: `n` is a live referenced node under the caller's lock contract.
    if unsafe { kref_dec_and_test(core::ptr::addr_of_mut!((*n).n_ref)) } {
        unsafe { klist_release(n) };
        true
    } else {
        false
    }
}

unsafe fn klist_put(n: *mut bindings::klist_node, kill: bool) {
    // SAFETY: upstream caller contract; the list remains live while `n` is.
    let k = unsafe { knode_klist(n) };
    let mut put = unsafe { (*k).put };

    unsafe {
        spin_lock(core::ptr::addr_of_mut!((*k).k_lock));
        if kill {
            knode_kill(n);
        }
        if !klist_dec_and_del(n) {
            put = None;
        }
        spin_unlock(core::ptr::addr_of_mut!((*k).k_lock));
    }

    if let Some(put_fn) = put {
        unsafe { put_fn(n) };
    }
}

/// Initialize a klist head and its optional embedding-object callbacks.
///
/// # Safety
///
/// `k` must designate valid uninitialized klist storage.
#[export]
pub unsafe extern "C" fn klist_init(
    k: *mut bindings::klist,
    get: Option<unsafe extern "C" fn(*mut bindings::klist_node)>,
    put: Option<unsafe extern "C" fn(*mut bindings::klist_node)>,
) {
    unsafe {
        init_list_head(core::ptr::addr_of_mut!((*k).k_list));
        spin_init(core::ptr::addr_of_mut!((*k).k_lock));
        (*k).get = get;
        (*k).put = put;
    }
}

unsafe fn add_head(k: *mut bindings::klist, n: *mut bindings::klist_node) {
    unsafe {
        spin_lock(core::ptr::addr_of_mut!((*k).k_lock));
        list_add(
            core::ptr::addr_of_mut!((*n).n_node),
            core::ptr::addr_of_mut!((*k).k_list),
        );
        spin_unlock(core::ptr::addr_of_mut!((*k).k_lock));
    }
}

unsafe fn add_tail(k: *mut bindings::klist, n: *mut bindings::klist_node) {
    unsafe {
        spin_lock(core::ptr::addr_of_mut!((*k).k_lock));
        list_add_tail(
            core::ptr::addr_of_mut!((*n).n_node),
            core::ptr::addr_of_mut!((*k).k_list),
        );
        spin_unlock(core::ptr::addr_of_mut!((*k).k_lock));
    }
}

unsafe fn klist_node_init(k: *mut bindings::klist, n: *mut bindings::klist_node) {
    unsafe {
        init_list_head(core::ptr::addr_of_mut!((*n).n_node));
        kref_init(core::ptr::addr_of_mut!((*n).n_ref));
        knode_set_klist(n, k);
        if let Some(get) = (*k).get {
            get(n);
        }
    }
}

/// Initialize a node and add it to the front of a klist.
///
/// # Safety
///
/// `n` must be valid uninitialized node storage and `k` a valid initialized
/// klist. Upstream ownership and callback rules apply.
#[export]
pub unsafe extern "C" fn klist_add_head(
    n: *mut bindings::klist_node,
    k: *mut bindings::klist,
) {
    unsafe {
        klist_node_init(k, n);
        add_head(k, n);
    }
}

/// Initialize a node and add it to the tail of a klist.
///
/// # Safety
///
/// `n` must be valid uninitialized node storage and `k` a valid initialized
/// klist. Upstream ownership and callback rules apply.
#[export]
pub unsafe extern "C" fn klist_add_tail(
    n: *mut bindings::klist_node,
    k: *mut bindings::klist,
) {
    unsafe {
        klist_node_init(k, n);
        add_tail(k, n);
    }
}

/// Initialize a node and insert it after an existing node.
///
/// # Safety
///
/// Both nodes and their owning klist must satisfy the upstream ABI contract.
#[export]
pub unsafe extern "C" fn klist_add_behind(
    n: *mut bindings::klist_node,
    pos: *mut bindings::klist_node,
) {
    let k = unsafe { knode_klist(pos) };
    unsafe {
        klist_node_init(k, n);
        spin_lock(core::ptr::addr_of_mut!((*k).k_lock));
        list_add(
            core::ptr::addr_of_mut!((*n).n_node),
            core::ptr::addr_of_mut!((*pos).n_node),
        );
        spin_unlock(core::ptr::addr_of_mut!((*k).k_lock));
    }
}

/// Initialize a node and insert it before an existing node.
///
/// # Safety
///
/// Both nodes and their owning klist must satisfy the upstream ABI contract.
#[export]
pub unsafe extern "C" fn klist_add_before(
    n: *mut bindings::klist_node,
    pos: *mut bindings::klist_node,
) {
    let k = unsafe { knode_klist(pos) };
    unsafe {
        klist_node_init(k, n);
        spin_lock(core::ptr::addr_of_mut!((*k).k_lock));
        list_add_tail(
            core::ptr::addr_of_mut!((*n).n_node),
            core::ptr::addr_of_mut!((*pos).n_node),
        );
        spin_unlock(core::ptr::addr_of_mut!((*k).k_lock));
    }
}

/// Mark a node dead and drop the caller's reference without blocking.
///
/// # Safety
///
/// `n` must be a valid referenced klist node under upstream ownership rules.
#[export]
pub unsafe extern "C" fn klist_del(n: *mut bindings::klist_node) {
    unsafe { klist_put(n, true) };
}

/// Mark a node dead and wait until all iterator references are gone.
///
/// # Safety
///
/// `n` must be a valid referenced klist node. The caller must be a schedulable
/// task context and must satisfy upstream deadlock-avoidance rules.
#[export]
pub unsafe extern "C" fn klist_remove(n: *mut bindings::klist_node) {
    let mut waiter = core::pin::pin!(KlistWaiter {
        list: bindings::list_head::default(),
        node: n,
        process: unsafe { bindings::get_current() },
        woken: 0,
    });
    let waiter_ptr = unsafe { core::pin::Pin::get_unchecked_mut(waiter.as_mut()) }
        as *mut KlistWaiter;

    unsafe {
        spin_lock(remove_lock());
        list_add(
            core::ptr::addr_of_mut!((*waiter_ptr).list),
            remove_waiters_head(),
        );
        spin_unlock(remove_lock());
    }

    unsafe { klist_del(n) };

    loop {
        unsafe { bindings::set_current_state(bindings::TASK_UNINTERRUPTIBLE as c_int) };
        // Pairs with the release store in klist_release().
        if unsafe { atomic_load(core::ptr::addr_of_mut!((*waiter_ptr).woken), Acquire) } != 0 {
            break;
        }
        unsafe { bindings::schedule() };
    }
    unsafe { bindings::__set_current_state(bindings::TASK_RUNNING as c_int) };
}

/// Return whether a node is currently attached to a klist.
///
/// # Safety
///
/// `n` must be valid node storage.
#[export]
pub unsafe extern "C" fn klist_node_attached(n: *mut bindings::klist_node) -> c_int {
    (!unsafe { (*n).n_klist }.is_null()) as c_int
}

/// Initialize an iterator at a caller-selected node.
///
/// # Safety
///
/// `k`, `i`, and any non-null `n` must satisfy the upstream klist ABI.
#[export]
pub unsafe extern "C" fn klist_iter_init_node(
    k: *mut bindings::klist,
    i: *mut bindings::klist_iter,
    n: *mut bindings::klist_node,
) {
    unsafe {
        (*i).i_klist = k;
        (*i).i_cur = core::ptr::null_mut();
        if !n.is_null() && kref_get_unless_zero(core::ptr::addr_of_mut!((*n).n_ref)) {
            (*i).i_cur = n;
        }
    }
}

/// Initialize an iterator at the head of a klist.
///
/// # Safety
///
/// `k` and `i` must satisfy the upstream klist ABI.
#[export]
pub unsafe extern "C" fn klist_iter_init(
    k: *mut bindings::klist,
    i: *mut bindings::klist_iter,
) {
    unsafe { klist_iter_init_node(k, i, core::ptr::null_mut()) };
}

/// Finish an iteration and release its current node reference.
///
/// # Safety
///
/// `i` must be a valid initialized klist iterator.
#[export]
pub unsafe extern "C" fn klist_iter_exit(i: *mut bindings::klist_iter) {
    let cur = unsafe { (*i).i_cur };
    if !cur.is_null() {
        unsafe {
            klist_put(cur, false);
            (*i).i_cur = core::ptr::null_mut();
        }
    }
}

#[inline(always)]
unsafe fn to_klist_node(node: *mut bindings::list_head) -> *mut bindings::klist_node {
    // SAFETY: all nodes in a klist are embedded `n_node` members.
    unsafe { kernel::container_of!(node, bindings::klist_node, n_node) }
}

/// Move an iterator to the previous live node in its klist.
///
/// # Safety
///
/// `i` must be a valid initialized iterator. The returned node is referenced
/// until the next iterator operation or `klist_iter_exit`.
#[export]
pub unsafe extern "C" fn klist_prev(i: *mut bindings::klist_iter) -> *mut bindings::klist_node {
    let k = unsafe { (*i).i_klist };
    let head = unsafe { core::ptr::addr_of_mut!((*k).k_list) };
    let mut put = unsafe { (*k).put };
    let last = unsafe { (*i).i_cur };
    let mut prev;

    unsafe {
        let flags = bindings::spin_lock_irqsave(core::ptr::addr_of_mut!((*k).k_lock));

        if !last.is_null() {
            prev = to_klist_node((*last).n_node.prev);
            if !klist_dec_and_del(last) {
                put = None;
            }
        } else {
            prev = to_klist_node((*k).k_list.prev);
        }

        (*i).i_cur = core::ptr::null_mut();
        while prev != to_klist_node(head) {
            if !knode_dead(prev) {
                kref_get(core::ptr::addr_of_mut!((*prev).n_ref));
                (*i).i_cur = prev;
                break;
            }
            prev = to_klist_node((*prev).n_node.prev);
        }

        bindings::spin_unlock_irqrestore(core::ptr::addr_of_mut!((*k).k_lock), flags);
    }

    if let Some(put_fn) = put {
        if !last.is_null() {
            unsafe { put_fn(last) };
        }
    }
    unsafe { (*i).i_cur }
}

/// Move an iterator to the next live node in its klist.
///
/// # Safety
///
/// `i` must be a valid initialized iterator. The returned node is referenced
/// until the next iterator operation or `klist_iter_exit`.
#[export]
pub unsafe extern "C" fn klist_next(i: *mut bindings::klist_iter) -> *mut bindings::klist_node {
    let k = unsafe { (*i).i_klist };
    let head = unsafe { core::ptr::addr_of_mut!((*k).k_list) };
    let mut put = unsafe { (*k).put };
    let last = unsafe { (*i).i_cur };
    let mut next;

    unsafe {
        let flags = bindings::spin_lock_irqsave(core::ptr::addr_of_mut!((*k).k_lock));

        if !last.is_null() {
            next = to_klist_node((*last).n_node.next);
            if !klist_dec_and_del(last) {
                put = None;
            }
        } else {
            next = to_klist_node((*k).k_list.next);
        }

        (*i).i_cur = core::ptr::null_mut();
        while next != to_klist_node(head) {
            if !knode_dead(next) {
                kref_get(core::ptr::addr_of_mut!((*next).n_ref));
                (*i).i_cur = next;
                break;
            }
            next = to_klist_node((*next).n_node.next);
        }

        bindings::spin_unlock_irqrestore(core::ptr::addr_of_mut!((*k).k_lock), flags);
    }

    if let Some(put_fn) = put {
        if !last.is_null() {
            unsafe { put_fn(last) };
        }
    }
    unsafe { (*i).i_cur }
}

kernel::export_c_symbol_gpl!(klist_init);
kernel::export_c_symbol_gpl!(klist_add_head);
kernel::export_c_symbol_gpl!(klist_add_tail);
kernel::export_c_symbol_gpl!(klist_add_behind);
kernel::export_c_symbol_gpl!(klist_add_before);
kernel::export_c_symbol_gpl!(klist_del);
kernel::export_c_symbol_gpl!(klist_remove);
kernel::export_c_symbol_gpl!(klist_node_attached);
kernel::export_c_symbol_gpl!(klist_iter_init_node);
kernel::export_c_symbol_gpl!(klist_iter_init);
kernel::export_c_symbol_gpl!(klist_iter_exit);
kernel::export_c_symbol_gpl!(klist_prev);
kernel::export_c_symbol_gpl!(klist_next);

struct KlistModule;

impl kernel::Module for KlistModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: KlistModule,
    name: "klist",
    authors: ["Patrick Mochel", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Reference-counted klist implementation in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(klist_rust)]
mod tests {
    use super::*;

    static mut TEST_GETS: usize = 0;
    static mut TEST_PUTS: usize = 0;

    unsafe extern "C" fn test_get(_node: *mut bindings::klist_node) {
        unsafe { TEST_GETS += 1 };
    }

    unsafe extern "C" fn test_put(_node: *mut bindings::klist_node) {
        unsafe { TEST_PUTS += 1 };
    }

    fn new_list() -> bindings::klist {
        bindings::klist::default()
    }

    #[test]
    fn insertion_and_forward_reverse_iteration_preserve_order() {
        let mut list = new_list();
        unsafe { klist_init(&mut list, None, None) };
        let mut n0 = bindings::klist_node::default();
        let mut n1 = bindings::klist_node::default();
        let mut n2 = bindings::klist_node::default();
        let mut n3 = bindings::klist_node::default();

        unsafe {
            klist_add_tail(&mut n1, &mut list);
            klist_add_behind(&mut n2, &mut n1);
            klist_add_before(&mut n3, &mut n2);
            klist_add_head(&mut n0, &mut list);
        }

        let mut iter = bindings::klist_iter::default();
        unsafe { klist_iter_init(&mut list, &mut iter) };
        assert_eq!(unsafe { klist_next(&mut iter) }, &mut n0 as *mut _);
        assert_eq!(unsafe { klist_next(&mut iter) }, &mut n1 as *mut _);
        assert_eq!(unsafe { klist_next(&mut iter) }, &mut n3 as *mut _);
        assert_eq!(unsafe { klist_next(&mut iter) }, &mut n2 as *mut _);
        assert!(unsafe { klist_next(&mut iter) }.is_null());
        unsafe { klist_iter_exit(&mut iter) };

        unsafe { klist_iter_init(&mut list, &mut iter) };
        assert_eq!(unsafe { klist_prev(&mut iter) }, &mut n2 as *mut _);
        assert_eq!(unsafe { klist_prev(&mut iter) }, &mut n3 as *mut _);
        assert_eq!(unsafe { klist_prev(&mut iter) }, &mut n1 as *mut _);
        assert_eq!(unsafe { klist_prev(&mut iter) }, &mut n0 as *mut _);
        assert!(unsafe { klist_prev(&mut iter) }.is_null());
        unsafe { klist_iter_exit(&mut iter) };

        unsafe {
            klist_del(&mut n0);
            klist_del(&mut n1);
            klist_del(&mut n2);
            klist_del(&mut n3);
        }
        assert_eq!(unsafe { klist_node_attached(&mut n0) }, 0);
        assert_eq!(unsafe { klist_node_attached(&mut n1) }, 0);
        assert_eq!(unsafe { klist_node_attached(&mut n2) }, 0);
        assert_eq!(unsafe { klist_node_attached(&mut n3) }, 0);
    }

    #[test]
    fn iterator_reference_defers_release_and_put_callback() {
        unsafe {
            TEST_GETS = 0;
            TEST_PUTS = 0;
        }
        let mut list = new_list();
        unsafe { klist_init(&mut list, Some(test_get), Some(test_put)) };
        let mut node = bindings::klist_node::default();
        unsafe { klist_add_tail(&mut node, &mut list) };
        assert_eq!(unsafe { TEST_GETS }, 1);

        let mut iter = bindings::klist_iter::default();
        unsafe { klist_iter_init_node(&mut list, &mut iter, &mut node) };
        assert_eq!(iter.i_cur, &mut node as *mut _);

        unsafe { klist_del(&mut node) };
        assert_eq!(unsafe { TEST_PUTS }, 0);
        assert_eq!(unsafe { klist_node_attached(&mut node) }, 1);

        unsafe { klist_iter_exit(&mut iter) };
        assert_eq!(unsafe { TEST_PUTS }, 1);
        assert_eq!(unsafe { klist_node_attached(&mut node) }, 0);
    }

    #[test]
    fn iteration_skips_dead_nodes_until_final_reference_release() {
        let mut list = new_list();
        unsafe { klist_init(&mut list, None, None) };
        let mut n1 = bindings::klist_node::default();
        let mut n2 = bindings::klist_node::default();
        let mut n3 = bindings::klist_node::default();
        unsafe {
            klist_add_tail(&mut n1, &mut list);
            klist_add_tail(&mut n2, &mut list);
            klist_add_tail(&mut n3, &mut list);
        }

        let mut held = bindings::klist_iter::default();
        unsafe { klist_iter_init_node(&mut list, &mut held, &mut n2) };
        unsafe { klist_del(&mut n2) };
        assert_eq!(unsafe { klist_node_attached(&mut n2) }, 1);

        let mut iter = bindings::klist_iter::default();
        unsafe { klist_iter_init(&mut list, &mut iter) };
        assert_eq!(unsafe { klist_next(&mut iter) }, &mut n1 as *mut _);
        assert_eq!(unsafe { klist_next(&mut iter) }, &mut n3 as *mut _);
        assert!(unsafe { klist_next(&mut iter) }.is_null());
        unsafe { klist_iter_exit(&mut iter) };

        unsafe { klist_iter_exit(&mut held) };
        assert_eq!(unsafe { klist_node_attached(&mut n2) }, 0);
        unsafe {
            klist_del(&mut n1);
            klist_del(&mut n3);
        }
    }

    #[test]
    fn remove_waits_without_sleeping_when_no_iterator_reference_exists() {
        let mut list = new_list();
        unsafe { klist_init(&mut list, None, None) };
        let mut node = bindings::klist_node::default();
        unsafe { klist_add_tail(&mut node, &mut list) };
        assert_eq!(unsafe { klist_node_attached(&mut node) }, 1);
        unsafe { klist_remove(&mut node) };
        assert_eq!(unsafe { klist_node_attached(&mut node) }, 0);
    }

    #[repr(C)]
    struct RemoveTestContext {
        iter: *mut bindings::klist_iter,
        entered: c_int,
        done: c_int,
    }

    unsafe extern "C" fn release_iterator_after_remove_entry(data: *mut c_void) -> c_int {
        let ctx = data.cast::<RemoveTestContext>();
        while unsafe { atomic_load(core::ptr::addr_of_mut!((*ctx).entered), Acquire) } == 0 {
            if unsafe { bindings::kthread_should_stop() } {
                return 1;
            }
            unsafe { bindings::msleep(1) };
        }
        unsafe { bindings::msleep(5) };
        unsafe { klist_iter_exit((*ctx).iter) };
        unsafe { atomic_store(core::ptr::addr_of_mut!((*ctx).done), 1, Release) };
        0
    }

    #[test]
    fn remove_blocks_until_concurrent_iterator_exit_wakes_waiter() {
        let mut list = new_list();
        unsafe { klist_init(&mut list, None, None) };
        let mut node = bindings::klist_node::default();
        unsafe { klist_add_tail(&mut node, &mut list) };

        let mut iter = core::pin::pin!(bindings::klist_iter::default());
        let iter_ptr = unsafe { core::pin::Pin::get_unchecked_mut(iter.as_mut()) }
            as *mut bindings::klist_iter;
        unsafe { klist_iter_init_node(&mut list, iter_ptr, &mut node) };
        assert!(!unsafe { (*iter_ptr).i_cur }.is_null());

        let mut context = core::pin::pin!(RemoveTestContext {
            iter: iter_ptr,
            entered: 0,
            done: 0,
        });
        let context_ptr = unsafe { core::pin::Pin::get_unchecked_mut(context.as_mut()) }
            as *mut RemoveTestContext;
        let task = unsafe {
            bindings::kthread_create_on_cpu(
                Some(release_iterator_after_remove_entry),
                context_ptr.cast::<c_void>(),
                0,
                b"klist_remove_test\0".as_ptr().cast(),
            )
        };
        assert!(!unsafe { bindings::IS_ERR(task.cast()) });

        unsafe { atomic_store(core::ptr::addr_of_mut!((*context_ptr).entered), 1, Release) };
        unsafe { bindings::wake_up_process(task) };
        unsafe { klist_remove(&mut node) };
        unsafe { bindings::kthread_stop(task) };

        assert_eq!(unsafe { klist_node_attached(&mut node) }, 0);
        assert_eq!(unsafe { atomic_load(core::ptr::addr_of_mut!((*context_ptr).done), Acquire) }, 1);
    }

    #[test]
    fn iterator_init_node_rejects_zero_reference_and_exit_is_idempotent() {
        let mut list = new_list();
        unsafe { klist_init(&mut list, None, None) };
        let mut node = bindings::klist_node::default();
        let mut iter = bindings::klist_iter::default();
        unsafe { klist_iter_init_node(&mut list, &mut iter, &mut node) };
        assert!(iter.i_cur.is_null());
        unsafe { klist_iter_exit(&mut iter) };
        assert!(iter.i_cur.is_null());
    }
}
