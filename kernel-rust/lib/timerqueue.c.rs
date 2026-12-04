// SPDX-License-Identifier: GPL-2.0-or-later

//! Rust implementation of the generic timerqueue ordered-timer container.
//!
//! Timerqueue is built on Linux intrusive red-black trees. Raw pointers are unavoidable at the
//! intrusive container boundary, but ordering, cached-leftmost maintenance, linked-node insertion,
//! and removal logic are implemented in Rust. No C fallback or export shim is used.

use kernel::bindings;
use kernel::prelude::*;

type RbNode = *mut bindings::rb_node;

extern "C" {
    fn rb_insert_color(node: RbNode, root: *mut bindings::rb_root);
    fn rb_erase(node: RbNode, root: *mut bindings::rb_root);
    fn rb_next(node: *const bindings::rb_node) -> RbNode;
}

#[inline]
fn rb_empty_node(node: RbNode) -> bool {
    // SAFETY: callers provide a valid timerqueue node under the upstream container contract.
    unsafe { (*node).__rb_parent_color as usize == node as usize }
}

#[inline]
fn rb_clear_node(node: RbNode) {
    // SAFETY: callers provide a valid node; marking empty follows the upstream representation.
    unsafe { (*node).__rb_parent_color = node as kernel::ffi::c_ulong }
}

#[inline]
fn tq_from_rb(node: RbNode) -> *mut bindings::timerqueue_node {
    // SAFETY: timerqueue stores only timerqueue_node objects in this tree.
    unsafe { kernel::container_of!(node, bindings::timerqueue_node, node) }
}

#[inline]
fn tq_linked_from_rb(node: RbNode) -> *mut bindings::timerqueue_linked_node {
    // SAFETY: the linked timerqueue tree stores only timerqueue_linked_node objects.
    let linked = unsafe { kernel::container_of!(node, bindings::rb_node_linked, node) };
    unsafe { kernel::container_of!(linked, bindings::timerqueue_linked_node, node) }
}

#[inline]
fn expires_less(a: RbNode, b: RbNode) -> bool {
    // SAFETY: both nodes are valid timerqueue entries under the tree invariant.
    unsafe { (*tq_from_rb(a)).expires < (*tq_from_rb(b)).expires }
}

#[inline]
fn linked_expires_less(a: RbNode, b: RbNode) -> bool {
    // SAFETY: both nodes are valid linked timerqueue entries under the tree invariant.
    unsafe { (*tq_linked_from_rb(a)).expires < (*tq_linked_from_rb(b)).expires }
}

/// Add a timer to a timerqueue.
///
/// # Safety
///
/// `head` and `node` must be valid timerqueue objects, externally serialized as documented by
/// the upstream API. `node` must not already be queued.
#[export]
pub unsafe extern "C" fn timerqueue_add(
    head: *mut bindings::timerqueue_head,
    node: *mut bindings::timerqueue_node,
) -> bool {
    let rb_node = unsafe { core::ptr::addr_of_mut!((*node).node) };
    if kernel::warn_on!(!rb_empty_node(rb_node)) {
        return false;
    }

    // SAFETY: head/node are valid and externally serialized by the caller.
    unsafe {
        let root = core::ptr::addr_of_mut!((*head).rb_root);
        let mut link = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut parent: RbNode = core::ptr::null_mut();
        let mut leftmost = true;

        loop {
            let current = *link;
            if current.is_null() {
                break;
            }
            parent = current;
            if expires_less(rb_node, current) {
                link = core::ptr::addr_of_mut!((*current).rb_left);
            } else {
                link = core::ptr::addr_of_mut!((*current).rb_right);
                leftmost = false;
            }
        }

        (*rb_node).__rb_parent_color = parent as kernel::ffi::c_ulong;
        (*rb_node).rb_left = core::ptr::null_mut();
        (*rb_node).rb_right = core::ptr::null_mut();
        *link = rb_node;
        if leftmost {
            (*root).rb_leftmost = rb_node;
        }
        rb_insert_color(rb_node, core::ptr::addr_of_mut!((*root).rb_root));
        leftmost
    }
}

/// Remove a timer from a timerqueue.
///
/// # Safety
///
/// `head` and `node` must be valid and externally serialized; `node` must currently be queued.
#[export]
pub unsafe extern "C" fn timerqueue_del(
    head: *mut bindings::timerqueue_head,
    node: *mut bindings::timerqueue_node,
) -> bool {
    let rb_node = unsafe { core::ptr::addr_of_mut!((*node).node) };
    if kernel::warn_on!(rb_empty_node(rb_node)) {
        // SAFETY: head is valid even when node input is invalid; inspect the cached root only.
        return unsafe { !(*head).rb_root.rb_root.rb_node.is_null() };
    }

    // SAFETY: head/node satisfy the upstream removal contract.
    unsafe {
        let root = core::ptr::addr_of_mut!((*head).rb_root);
        if (*root).rb_leftmost == rb_node {
            (*root).rb_leftmost = rb_next(rb_node);
        }
        rb_erase(rb_node, core::ptr::addr_of_mut!((*root).rb_root));
        rb_clear_node(rb_node);
        !(*root).rb_root.rb_node.is_null()
    }
}

/// Return the timer after the supplied timer.
///
/// # Safety
///
/// `node` must be a valid timerqueue node. Iteration must not race structural modification unless
/// the caller independently satisfies the upstream synchronization requirements.
#[export]
pub unsafe extern "C" fn timerqueue_iterate_next(
    node: *mut bindings::timerqueue_node,
) -> *mut bindings::timerqueue_node {
    if node.is_null() {
        return core::ptr::null_mut();
    }
    let rb_node = unsafe { core::ptr::addr_of_mut!((*node).node) };
    let next = unsafe { rb_next(rb_node) };
    if next.is_null() {
        core::ptr::null_mut()
    } else {
        tq_from_rb(next)
    }
}

/// Add a timer to a leftmost-linked timerqueue.
///
/// # Safety
///
/// `head` and `node` must be valid linked timerqueue objects, externally serialized as documented
/// upstream. `node` must not already be queued.
#[export]
pub unsafe extern "C" fn timerqueue_linked_add(
    head: *mut bindings::timerqueue_linked_head,
    node: *mut bindings::timerqueue_linked_node,
) -> bool {
    // SAFETY: head/node satisfy the upstream valid-object and serialization contract.
    unsafe {
        let linked_node = core::ptr::addr_of_mut!((*node).node);
        let rb_node = core::ptr::addr_of_mut!((*linked_node).node);
        let root = core::ptr::addr_of_mut!((*head).rb_root);
        let mut link = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut parent: RbNode = core::ptr::null_mut();
        let mut inserted_left = false;

        loop {
            let current = *link;
            if current.is_null() {
                break;
            }
            parent = current;
            if linked_expires_less(rb_node, current) {
                link = core::ptr::addr_of_mut!((*current).rb_left);
                inserted_left = true;
            } else {
                link = core::ptr::addr_of_mut!((*current).rb_right);
                inserted_left = false;
            }
        }

        if !parent.is_null() {
            let nnew = linked_node;
            let npar = kernel::container_of!(parent, bindings::rb_node_linked, node);
            if inserted_left {
                (*nnew).prev = (*npar).prev;
                (*nnew).next = npar;
                (*npar).prev = nnew;
                if !(*nnew).prev.is_null() {
                    (*(*nnew).prev).next = nnew;
                }
            } else {
                (*nnew).next = (*npar).next;
                (*nnew).prev = npar;
                (*npar).next = nnew;
                if !(*nnew).next.is_null() {
                    (*(*nnew).next).prev = nnew;
                }
            }
        }

        (*rb_node).__rb_parent_color = parent as kernel::ffi::c_ulong;
        (*rb_node).rb_left = core::ptr::null_mut();
        (*rb_node).rb_right = core::ptr::null_mut();
        *link = rb_node;
        rb_insert_color(rb_node, core::ptr::addr_of_mut!((*root).rb_root));

        let is_leftmost = (*linked_node).prev.is_null();
        if is_leftmost {
            (*root).rb_leftmost = linked_node;
        }
        is_leftmost
    }
}

kernel::export_c_symbol_gpl!(timerqueue_add);
kernel::export_c_symbol_gpl!(timerqueue_del);
kernel::export_c_symbol_gpl!(timerqueue_iterate_next);
kernel::export_c_symbol_gpl!(timerqueue_linked_add);

struct TimerqueueModule;

impl kernel::Module for TimerqueueModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: TimerqueueModule,
    name: "timerqueue",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Generic ordered timer queue implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(timerqueue_rust)]
mod tests {
    use super::*;

    fn init_node(node: &mut bindings::timerqueue_node, expires: i64) {
        node.expires = expires;
        rb_clear_node(core::ptr::addr_of_mut!(node.node));
    }

    fn init_head(head: &mut bindings::timerqueue_head) {
        head.rb_root.rb_root.rb_node = core::ptr::null_mut();
        head.rb_root.rb_leftmost = core::ptr::null_mut();
    }

    #[test]
    fn add_orders_and_iterates() {
        let mut head = bindings::timerqueue_head {
            rb_root: bindings::rb_root_cached {
                rb_root: bindings::rb_root {
                    rb_node: core::ptr::null_mut(),
                },
                rb_leftmost: core::ptr::null_mut(),
            },
        };
        let mut ten = bindings::timerqueue_node {
            node: bindings::rb_node {
                __rb_parent_color: 0,
                rb_right: core::ptr::null_mut(),
                rb_left: core::ptr::null_mut(),
            },
            expires: 10,
        };
        let mut five = bindings::timerqueue_node {
            node: bindings::rb_node {
                __rb_parent_color: 0,
                rb_right: core::ptr::null_mut(),
                rb_left: core::ptr::null_mut(),
            },
            expires: 5,
        };
        let mut twenty = bindings::timerqueue_node {
            node: bindings::rb_node {
                __rb_parent_color: 0,
                rb_right: core::ptr::null_mut(),
                rb_left: core::ptr::null_mut(),
            },
            expires: 20,
        };
        init_head(&mut head);
        init_node(&mut ten, 10);
        init_node(&mut five, 5);
        init_node(&mut twenty, 20);
        let hp = core::ptr::addr_of_mut!(head);
        assert!(unsafe { timerqueue_add(hp, core::ptr::addr_of_mut!(ten)) });
        assert!(unsafe { timerqueue_add(hp, core::ptr::addr_of_mut!(five)) });
        assert!(!unsafe { timerqueue_add(hp, core::ptr::addr_of_mut!(twenty)) });
        let first = head.rb_root.rb_leftmost;
        assert_eq!(first, core::ptr::addr_of_mut!(five.node));
        let next = unsafe { timerqueue_iterate_next(core::ptr::addr_of_mut!(five)) };
        assert_eq!(next, core::ptr::addr_of_mut!(ten));
    }

    #[test]
    fn delete_updates_leftmost() {
        let mut head = bindings::timerqueue_head {
            rb_root: bindings::rb_root_cached {
                rb_root: bindings::rb_root {
                    rb_node: core::ptr::null_mut(),
                },
                rb_leftmost: core::ptr::null_mut(),
            },
        };
        let mut ten = bindings::timerqueue_node {
            node: bindings::rb_node {
                __rb_parent_color: 0,
                rb_right: core::ptr::null_mut(),
                rb_left: core::ptr::null_mut(),
            },
            expires: 10,
        };
        let mut five = bindings::timerqueue_node {
            node: bindings::rb_node {
                __rb_parent_color: 0,
                rb_right: core::ptr::null_mut(),
                rb_left: core::ptr::null_mut(),
            },
            expires: 5,
        };
        init_head(&mut head);
        init_node(&mut ten, 10);
        init_node(&mut five, 5);
        let hp = core::ptr::addr_of_mut!(head);
        unsafe { timerqueue_add(hp, core::ptr::addr_of_mut!(ten)) };
        unsafe { timerqueue_add(hp, core::ptr::addr_of_mut!(five)) };
        assert!(unsafe { timerqueue_del(hp, core::ptr::addr_of_mut!(five)) });
        assert_eq!(head.rb_root.rb_leftmost, core::ptr::addr_of_mut!(ten.node));
        assert!(!unsafe { timerqueue_del(hp, core::ptr::addr_of_mut!(ten)) });
    }
}
