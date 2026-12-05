// SPDX-License-Identifier: GPL-2.0

//! Pure-Rust implementation of Linux's union-find disjoint-set operations.
//! The data structure is intrusive and shared with C callers, so raw-pointer
//! unsafe access is unavoidable. No C fallback implementation or export shim.

use kernel::bindings;
use kernel::prelude::*;

type UfNode = *mut bindings::uf_node;

/// Find the root of a node while performing upstream path compression.
///
/// # Safety
/// `node` must be a valid initialized union-find node and must remain valid
/// for the duration of the operation, matching the upstream contract.
#[export]
pub unsafe extern "C" fn uf_find(mut node: UfNode) -> UfNode {
    unsafe {
        while (*node).parent != node {
            let parent = (*node).parent;
            (*node).parent = (*parent).parent;
            node = parent;
        }
        node
    }
}

/// Merge two sets using upstream union-by-rank behavior.
///
/// # Safety
/// Both nodes must be valid initialized union-find nodes. Concurrent mutation
/// requires the same external synchronization as upstream.
#[export]
pub unsafe extern "C" fn uf_union(node1: UfNode, node2: UfNode) {
    unsafe {
        let root1 = uf_find(node1);
        let root2 = uf_find(node2);

        if root1 == root2 {
            return;
        }

        if (*root1).rank < (*root2).rank {
            (*root1).parent = root2;
        } else if (*root1).rank > (*root2).rank {
            (*root2).parent = root1;
        } else {
            (*root2).parent = root1;
            (*root1).rank = (*root1).rank.wrapping_add(1);
        }
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(union_find_rust)]
mod tests {
    use super::*;

    fn node() -> bindings::uf_node {
        bindings::uf_node {
            parent: core::ptr::null_mut(),
            rank: 0,
        }
    }

    unsafe fn init(node: &mut bindings::uf_node) {
        node.parent = core::ptr::addr_of_mut!(*node);
        node.rank = 0;
    }

    #[test]
    fn union_rank_and_path_compression_match_upstream() {
        let mut nodes: [bindings::uf_node; 8] = core::array::from_fn(|_| node());
        unsafe {
            for n in &mut nodes {
                init(n);
            }
            for n in &nodes {
                assert_eq!(uf_find(n as *const _ as *mut _), n as *const _ as *mut _);
            }

            uf_union(&mut nodes[0], &mut nodes[1]);
            uf_union(&mut nodes[2], &mut nodes[3]);
            uf_union(&mut nodes[0], &mut nodes[2]);
            uf_union(&mut nodes[4], &mut nodes[5]);
            uf_union(&mut nodes[6], &mut nodes[7]);
            uf_union(&mut nodes[4], &mut nodes[6]);
            uf_union(&mut nodes[0], &mut nodes[4]);

            let root = uf_find(&mut nodes[7]);
            for n in &nodes {
                assert_eq!(uf_find(n as *const _ as *mut _), root);
            }
            assert!(nodes.iter().any(|n| n.rank == 3));

            // Repeated unions are no-ops and repeated finds retain one root.
            let rank_sum_before: u32 = nodes.iter().map(|n| n.rank).sum();
            uf_union(&mut nodes[1], &mut nodes[6]);
            let rank_sum_after: u32 = nodes.iter().map(|n| n.rank).sum();
            assert_eq!(rank_sum_before, rank_sum_after);
            for n in &nodes {
                assert_eq!(uf_find(n as *const _ as *mut _), root);
            }
        }
    }
}
