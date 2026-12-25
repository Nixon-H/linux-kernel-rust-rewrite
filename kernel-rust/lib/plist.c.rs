// SPDX-License-Identifier: GPL-2.0-or-later

//! Rust implementation of Linux's descending-priority-sorted double-linked list.
//!
//! The implementation preserves the upstream two-level intrusive-list design: one circular list of
//! distinct-priority representative nodes and one FIFO ordered list of all nodes. Raw-pointer unsafe
//! code is unavoidable because the data structure is intrusive and shared with existing C callers.
//! No C fallback implementation is used.

use kernel::bindings;
use kernel::prelude::*;

extern "C" {
    #[link_name = "__list_add_valid_or_report"]
    fn list_add_valid_or_report(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) -> bool;
    #[link_name = "__list_del_entry_valid_or_report"]
    fn list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

type List = *mut bindings::list_head;
type PNode = *mut bindings::plist_node;

#[inline]
fn next(list: List) -> List {
    // SAFETY: list is valid under the intrusive-list contract.
    unsafe { (*list).next }
}

#[inline]
fn prev(list: List) -> List {
    // SAFETY: list is valid under the intrusive-list contract.
    unsafe { (*list).prev }
}

#[inline]
fn set_next(list: List, value: List) {
    // SAFETY: caller owns structural modification under the upstream external synchronization rule.
    unsafe { (*list).next = value }
}

#[inline]
fn set_prev(list: List, value: List) {
    // SAFETY: same contract as set_next.
    unsafe { (*list).prev = value }
}

#[inline]
fn list_empty(head: List) -> bool {
    // READ_ONCE(head->next) == head — volatile read exactly.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head }
}

#[inline]
fn list_add(new: List, head: List) {
    // __list_add(new, head, head->next) exact composition,
    // CONFIG_DEBUG_LIST=y: live validity gate, then exact ordering —
    // next->prev = new; new->next = next; new->prev = prev;
    // WRITE_ONCE(prev->next, new) — the final store volatile exactly.
    let n = next(head);
    unsafe {
        if !list_add_valid_or_report(new, head, n) {
            return;
        }
        (*n).prev = new;
        (*new).next = n;
        (*new).prev = head;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), new);
    }
}

#[inline]
fn list_add_tail(new: List, head: List) {
    // __list_add(new, head->prev, head) exact composition — same
    // ordering/volatility/guard discipline as list_add.
    let p = prev(head);
    unsafe {
        if !list_add_valid_or_report(new, p, head) {
            return;
        }
        (*head).prev = new;
        (*new).next = head;
        (*new).prev = p;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).next), new);
    }
}

#[inline]
fn list_del_init(entry: List) {
    // list_del_init exact composition: the validity gate scopes ONLY the
    // unlink (upstream's early return is inner to __list_del_entry);
    // INIT_LIST_HEAD executes unconditionally exactly.
    unsafe {
        if list_del_entry_valid_or_report(entry) {
            let p = prev(entry);
            let n = next(entry);
            (*n).prev = p;
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).next), n);
        }
        (*entry).next = entry;
        (*entry).prev = entry;
    }
}

#[inline]
fn plist_entry(list: List) -> PNode {
    // SAFETY: plist node_list links belong to plist_node objects.
    unsafe { kernel::container_of!(list, bindings::plist_node, node_list) }
}

#[inline]
fn prio_entry(list: List) -> PNode {
    // SAFETY: plist prio_list links belong to plist_node objects.
    unsafe { kernel::container_of!(list, bindings::plist_node, prio_list) }
}

#[inline]
fn prio_list(node: PNode) -> List {
    // SAFETY: node is valid under the API contract.
    unsafe { core::ptr::addr_of_mut!((*node).prio_list) }
}

#[inline]
fn node_list(node: PNode) -> List {
    // SAFETY: node is valid under the API contract.
    unsafe { core::ptr::addr_of_mut!((*node).node_list) }
}

#[inline]
fn prio(node: PNode) -> i32 {
    // SAFETY: node is valid under the API contract.
    unsafe { (*node).prio }
}

#[inline]
fn plist_head_empty(head: *mut bindings::plist_head) -> bool {
    // SAFETY: head is valid under the API contract.
    list_empty(unsafe { core::ptr::addr_of_mut!((*head).node_list) })
}

#[inline]
fn plist_first(head: *mut bindings::plist_head) -> PNode {
    // SAFETY: caller only invokes this on a non-empty plist.
    plist_entry(next(unsafe { core::ptr::addr_of_mut!((*head).node_list) }))
}

#[inline]
fn plist_last(head: *mut bindings::plist_head) -> PNode {
    // SAFETY: caller only invokes this on a non-empty plist.
    plist_entry(prev(unsafe { core::ptr::addr_of_mut!((*head).node_list) }))
}

#[inline]
fn plist_next_node(node: PNode) -> PNode {
    plist_entry(next(node_list(node)))
}

/// Add a node to a priority-sorted plist.
///
/// # Safety
///
/// `node` and `head` must be valid plist objects. Structural modification is externally
/// synchronized by the caller; `node` must be initialized and not already queued.
#[export]
pub unsafe extern "C" fn plist_add(node: PNode, head: *mut bindings::plist_head) {
    let mut prev_node: PNode = core::ptr::null_mut();
    let head_list = unsafe { core::ptr::addr_of_mut!((*head).node_list) };
    let mut node_next = head_list;

    let invalid_node = kernel::warn_on!(next(node_list(node)) != node_list(node));
    let invalid_prio = kernel::warn_on!(!list_empty(prio_list(node)));
    if invalid_node || invalid_prio {
        return;
    }

    if plist_head_empty(head) {
        list_add_tail(node_list(node), node_next);
        return;
    }

    let first = plist_first(head);
    let mut iter = first;
    let last = prio_entry(prev(prio_list(first)));
    let mut reverse_iter = last;

    loop {
        if prio(node) < prio(iter) {
            node_next = node_list(iter);
            break;
        }
        if prio(node) >= prio(reverse_iter) {
            prev_node = reverse_iter;
            iter = prio_entry(next(prio_list(reverse_iter)));
            if reverse_iter != last {
                node_next = node_list(iter);
            }
            break;
        }

        prev_node = iter;
        iter = prio_entry(next(prio_list(iter)));
        reverse_iter = prio_entry(prev(prio_list(reverse_iter)));
        if iter == first {
            break;
        }
    }

    if prev_node.is_null() || prio(prev_node) != prio(node) {
        list_add_tail(prio_list(node), prio_list(iter));
    }
    list_add_tail(node_list(node), node_next);
}

/// Remove a node from a plist.
///
/// # Safety
///
/// `node` must currently belong to `head`, and structural modification must be externally
/// synchronized by the caller.
#[export]
pub unsafe extern "C" fn plist_del(node: PNode, head: *mut bindings::plist_head) {
    if !list_empty(prio_list(node)) {
        let head_list = unsafe { core::ptr::addr_of_mut!((*head).node_list) };
        if next(node_list(node)) != head_list {
            let next_node = plist_entry(next(node_list(node)));
            if list_empty(prio_list(next_node)) {
                list_add(prio_list(next_node), prio_list(node));
            }
        }
        list_del_init(prio_list(node));
    }
    list_del_init(node_list(node));
}

/// Requeue a node after all entries of the same priority.
///
/// # Safety
///
/// `node` must currently belong to `head`, and structural modification must be externally
/// synchronized by the caller.
#[export]
pub unsafe extern "C" fn plist_requeue(node: PNode, head: *mut bindings::plist_head) {
    let head_list = unsafe { core::ptr::addr_of_mut!((*head).node_list) };
    let mut node_next = head_list;

    if plist_head_empty(head) || next(node_list(node)) == node_list(node) {
        kernel::warn_on!(true);
        return;
    }
    if node == plist_last(head) {
        return;
    }

    let mut iter = plist_next_node(node);
    if prio(node) != prio(iter) {
        return;
    }

    unsafe { plist_del(node, head) };

    if !list_empty(prio_list(iter)) {
        let first = plist_first(head);
        if next(prio_list(iter)) != prio_list(first) {
            iter = prio_entry(next(prio_list(iter)));
            node_next = node_list(iter);
        }
        list_add_tail(node_list(node), node_next);
        return;
    }

    // Match list_for_each_entry_continue without fabricating a container pointer for the
    // list head: iterate raw list positions and convert only real entries.
    let mut pos = next(node_list(iter));
    while pos != head_list {
        let pos_node = plist_entry(pos);
        if prio(node) != prio(pos_node) {
            node_next = node_list(pos_node);
            break;
        }
        pos = next(pos);
    }
    list_add_tail(node_list(node), node_next);
}

struct PlistModule;

impl kernel::Module for PlistModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: PlistModule,
    name: "plist",
    authors: ["Inaky Perez-Gonzalez", "Daniel Walker", "Thomas Gleixner", "Linux Rust migration contributors"],
    description: "Priority-sorted double-linked list implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(plist_rust)]
mod tests {
    use super::*;

    fn init_list(list: List) {
        set_next(list, list);
        set_prev(list, list);
    }

    fn init_node(node: &mut bindings::plist_node, prio: i32) {
        node.prio = prio;
        init_list(core::ptr::addr_of_mut!(node.prio_list));
        init_list(core::ptr::addr_of_mut!(node.node_list));
    }

    fn init_head(head: &mut bindings::plist_head) {
        init_list(core::ptr::addr_of_mut!(head.node_list));
    }

    fn ordered_priorities(head: &bindings::plist_head) -> [i32; 5] {
        let mut out = [i32::MAX; 5];
        let head_list = core::ptr::addr_of!(head.node_list) as List;
        let mut pos = next(head_list);
        let mut i = 0;
        while pos != head_list && i < out.len() {
            out[i] = prio(plist_entry(pos));
            i += 1;
            pos = next(pos);
        }
        out
    }

    #[test]
    fn add_orders_priorities_and_fifo() {
        let mut head = bindings::plist_head {
            node_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
        };
        let mut nodes = [
            bindings::plist_node {
                prio: 0,
                prio_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
                node_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
            bindings::plist_node {
                prio: 0,
                prio_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
                node_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
            bindings::plist_node {
                prio: 0,
                prio_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
                node_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
            bindings::plist_node {
                prio: 0,
                prio_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
                node_list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
        ];
        init_head(&mut head);
        init_node(&mut nodes[0], 20);
        init_node(&mut nodes[1], 5);
        init_node(&mut nodes[2], 20);
        init_node(&mut nodes[3], -3);
        for node in &mut nodes {
            unsafe {
                plist_add(
                    core::ptr::addr_of_mut!(*node),
                    core::ptr::addr_of_mut!(head),
                )
            };
        }
        assert_eq!(ordered_priorities(&head)[..4], [-3, 5, 20, 20]);
    }

    fn node_index(nodes: &[bindings::plist_node; 64], ptr: PNode) -> usize {
        let base = nodes.as_ptr() as usize;
        let offset = (ptr as usize).wrapping_sub(base);
        let index = offset / core::mem::size_of::<bindings::plist_node>();
        assert!(index < nodes.len());
        index
    }

    fn validate_plist(
        head: &bindings::plist_head,
        nodes: &[bindings::plist_node; 64],
        active: &[bool; 64],
        serial: &[u32; 64],
        expected_count: usize,
    ) {
        let head_list = core::ptr::addr_of!(head.node_list) as List;
        let mut pos = next(head_list);
        let mut count = 0usize;
        let mut previous_prio = i32::MIN;
        let mut seen = [false; 32];
        let mut last_serial = [0u32; 32];
        let mut distinct = 0usize;
        let mut first_rep: PNode = core::ptr::null_mut();

        while pos != head_list {
            let node = plist_entry(pos);
            let index = node_index(nodes, node);
            let priority = prio(node);
            let prio_index = priority as usize;
            assert!(active[index]);
            assert!(priority >= previous_prio);
            previous_prio = priority;
            assert!(prio_index < 32);

            if seen[prio_index] {
                assert!(list_empty(prio_list(node)));
                assert!(serial[index] > last_serial[prio_index]);
            } else {
                // A sole representative has a self-linked (therefore empty) priority list,
                // so emptiness alone cannot distinguish representatives from duplicates.
                seen[prio_index] = true;
                distinct += 1;
                if first_rep.is_null() {
                    first_rep = node;
                }
            }
            last_serial[prio_index] = serial[index];
            count += 1;
            pos = next(pos);
        }
        assert_eq!(count, expected_count);

        if count == 0 {
            return;
        }

        let first_list = prio_list(first_rep);
        let mut rep_pos = next(first_list);
        let mut rep_count = 1usize;
        let mut previous_rep_prio = prio(first_rep);
        while rep_pos != first_list {
            let rep = prio_entry(rep_pos);
            let index = node_index(nodes, rep);
            let priority = prio(rep);
            assert!(active[index]);
            assert!(priority > previous_rep_prio);
            previous_rep_prio = priority;
            rep_count += 1;
            rep_pos = next(rep_pos);
        }
        assert_eq!(rep_count, distinct);
    }

    #[test]
    fn deterministic_randomized_invariants() {
        let proto = bindings::plist_node {
            prio: 0,
            prio_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
            node_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
        };
        let mut nodes = [proto; 64];
        let mut head = bindings::plist_head {
            node_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
        };
        let mut active = [false; 64];
        let mut serial = [0u32; 64];
        let mut next_serial = 1u32;
        let mut count = 0usize;
        let mut state = 0x9e37_79b9_7f4a_7c15u64;

        init_head(&mut head);
        for node in &mut nodes {
            init_node(node, 0);
        }

        for _step in 0..700u32 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let index = (state % 64) as usize;
            let hp = core::ptr::addr_of_mut!(head);
            let np = core::ptr::addr_of_mut!(nodes[index]);

            if active[index] {
                let head_list = core::ptr::addr_of_mut!(head.node_list);
                let following = next(node_list(np));
                let can_requeue = following != head_list
                    && prio(plist_entry(following)) == prio(np)
                    && (state & 1) != 0;
                if can_requeue {
                    unsafe { plist_requeue(np, hp) };
                    next_serial = next_serial.wrapping_add(1);
                    serial[index] = next_serial;
                } else if (state & 1) == 0 {
                    unsafe { plist_del(np, hp) };
                    active[index] = false;
                    count -= 1;
                }
            } else {
                let priority = ((state >> 16) % 32) as i32;
                nodes[index].prio = priority;
                unsafe { plist_add(np, hp) };
                active[index] = true;
                next_serial = next_serial.wrapping_add(1);
                serial[index] = next_serial;
                count += 1;
            }

            validate_plist(&head, &nodes, &active, &serial, count);
        }

        for index in 0..64 {
            if active[index] {
                unsafe {
                    plist_del(
                        core::ptr::addr_of_mut!(nodes[index]),
                        core::ptr::addr_of_mut!(head),
                    )
                };
                active[index] = false;
                count -= 1;
                validate_plist(&head, &nodes, &active, &serial, count);
            }
        }
        assert_eq!(count, 0);
    }

    #[test]
    fn delete_and_requeue_preserve_order() {
        let mut head = bindings::plist_head {
            node_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
        };
        let mut a = bindings::plist_node {
            prio: 0,
            prio_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
            node_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
        };
        let mut b = bindings::plist_node {
            prio: 0,
            prio_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
            node_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
        };
        let mut c = bindings::plist_node {
            prio: 0,
            prio_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
            node_list: bindings::list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
        };
        init_head(&mut head);
        init_node(&mut a, 10);
        init_node(&mut b, 10);
        init_node(&mut c, 20);
        let hp = core::ptr::addr_of_mut!(head);
        unsafe { plist_add(core::ptr::addr_of_mut!(a), hp) };
        unsafe { plist_add(core::ptr::addr_of_mut!(b), hp) };
        unsafe { plist_add(core::ptr::addr_of_mut!(c), hp) };
        unsafe { plist_requeue(core::ptr::addr_of_mut!(a), hp) };
        assert_eq!(plist_first(hp), core::ptr::addr_of_mut!(b));
        unsafe { plist_del(core::ptr::addr_of_mut!(b), hp) };
        assert_eq!(ordered_priorities(&head)[..2], [10, 20]);
    }
}
