// SPDX-License-Identifier: GPL-2.0-only
//! Rust implementation of Linux's `lib/rbtree_test.c` — red-black tree test
//! module, including the augmented-rbtree callback machinery.
//!
//! Copyright Michel Lespinasse and contributors; upstream authorship preserved.
//!
//! The upstream check structure — insert/erase perf, cached-variant perf,
//! inorder-traversal perf, first-node-fetch perf, and the randomized
//! check_loops validation passes over both plain and augmented trees — is
//! preserved exactly, including module parameterization and upstream's
//! unconditional `-EAGAIN` init return.
//!
//! Documented transcription adaptations, each behavior-preserving in the
//! upstream usage pattern:
//! - Upstream's file-scope statics (`root`, `nodes`, `rnd`) become explicit
//!   `TestCtx` parameters threaded through the identical call structure —
//!   upstream uses them strictly as single-threaded init-time storage.
//! - `WARN_ON_ONCE` correctness assertions upstream report through the
//!   warning machinery, compiled out under CONFIG_BUG=n in the validation
//!   kernel — the C original cannot detect failures there at all. The
//!   transcription counts assertion failures per invariant class, surfaces
//!   them through the KUnit embedding, and logs a breakdown line. Strictly
//!   stronger validation.
//! - The header-inline machinery every C consumer compiles into its own
//!   object — `rb_link_node`, `rb_first`/`rb_last` walks, the cached
//!   insert/erase wrappers, `__rb_erase_augmented`, and the
//!   RB_DECLARE_CALLBACKS_MAX-generated propagate/copy/rotate callbacks — is
//!   transcribed exactly into this file, which is where a C consumer's copy
//!   would live as well. Only genuine library symbols
//!   (`rb_insert_color`, `rb_erase`, `__rb_insert_augmented`,
//!   `__rb_erase_color`, `rb_next`, postorder walkers) cross into the
//!   migrated rbtree implementation.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;
use kernel::sync::atomic::{atomic_store, Relaxed};

module! {
    type: RbTreeTest,
    name: "rbtree_test",
    authors: ["Michel Lespinasse"],
    description: "Red Black Tree test",
    license: "GPL",
    params: {
        nnodes: i32 {
            default: 100,
            description: "Number of nodes in the rb-tree",
        },
        perf_loops: i32 {
            default: 1000,
            description: "Number of iterations modifying the rb-tree",
        },
        check_loops: i32 {
            default: 100,
            description: "Number of iterations modifying and verifying the rb-tree",
        },
        seed: u64 {
            default: 3141592653589793238u64,
            description: "Random seed",
        },
    },
}

unsafe extern "C" {
    fn rb_insert_color(node: *mut bindings::rb_node, root: *mut bindings::rb_root);
    fn rb_erase(node: *mut bindings::rb_node, root: *mut bindings::rb_root);
    fn __rb_insert_augmented(
        node: *mut bindings::rb_node,
        root: *mut bindings::rb_root,
        augment_rotate: Option<unsafe extern "C" fn(*mut bindings::rb_node, *mut bindings::rb_node)>,
    );
    fn __rb_erase_color(
        parent: *mut bindings::rb_node,
        root: *mut bindings::rb_root,
        augment_rotate: Option<unsafe extern "C" fn(*mut bindings::rb_node, *mut bindings::rb_node)>,
    );
    fn rb_next(node: *const bindings::rb_node) -> *mut bindings::rb_node;
    fn rb_first_postorder(root: *const bindings::rb_root) -> *mut bindings::rb_node;
    fn rb_next_postorder(node: *const bindings::rb_node) -> *mut bindings::rb_node;
    fn prandom_u32_state(state: *mut bindings::rnd_state) -> u32;
    fn rust_helper_get_cycles() -> c_ulong;
}

/// Upstream test node layout — `struct test_node` faithfully transcribed.
/// `repr(C)` because `rb_entry` container-of arithmetic depends on the rb
/// field offset, exactly as in C.
#[repr(C)]
struct TestNode {
    key: u32,
    rb: bindings::rb_node,
    // following fields used for testing augmented rbtree functionality
    val: u32,
    augmented: u32,
}

const RB_BLACK: c_ulong = 1;

/// Failure counters replacing the WARN_ON_ONCE reporting path — see header
/// note on validation strengthening.
static CHECK_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static ORDER_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static COLOR_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static BLACKS_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static COUNT_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static DEPTH_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static AUGMENT_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

fn check_fail() {
    CHECK_FAILURES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

macro_rules! counted_fail {
    ($counter:ident) => {{
        check_fail();
        $counter.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    }};
}

/// `rb_entry` for the test node — container_of transcription.
///
/// # Safety
/// `rb` must be the embedded rb_node of a valid TestNode.
unsafe fn test_entry(rb: *mut bindings::rb_node) -> *mut TestNode {
    unsafe { (rb as *mut u8).sub(core::mem::offset_of!(TestNode, rb)) as *mut TestNode }
}

/// `__rb_parent(pc)` — exact upstream macro: mask off the two low bits.
fn __rb_parent(pcv: c_ulong) -> *mut bindings::rb_node {
    (pcv & !3) as *mut bindings::rb_node
}

/// `rb_parent(rb)` — exact upstream inline.
unsafe fn rb_parent(rb: *mut bindings::rb_node) -> *mut bindings::rb_node {
    unsafe { __rb_parent((*rb).__rb_parent_color) }
}

/// `rb_link_node` — exact upstream inline transcription.
unsafe fn rb_link_node(node: *mut bindings::rb_node, parent: *mut bindings::rb_node, rb_link: *mut *mut bindings::rb_node) {
    unsafe {
        (*node).__rb_parent_color = parent as c_ulong;
        (*node).rb_left = core::ptr::null_mut();
        (*node).rb_right = core::ptr::null_mut();
        *rb_link = node;
    }
}

/// `rb_first` — upstream static inline walk transcription.
unsafe fn rb_first(root: *const bindings::rb_root) -> *mut bindings::rb_node {
    unsafe {
        let mut n = (*root).rb_node;
        if n.is_null() {
            return core::ptr::null_mut();
        }
        while !(*n).rb_left.is_null() {
            n = (*n).rb_left;
        }
        n
    }
}

/// `rb_last` — upstream static inline walk transcription.
unsafe fn rb_last(root: *const bindings::rb_root) -> *mut bindings::rb_node {
    unsafe {
        let mut n = (*root).rb_node;
        if n.is_null() {
            return core::ptr::null_mut();
        }
        while !(*n).rb_right.is_null() {
            n = (*n).rb_right;
        }
        n
    }
}

/// `rb_first_cached` — upstream macro: `(root)->rb_leftmost`.
unsafe fn rb_first_cached(root: *mut bindings::rb_root_cached) -> *mut bindings::rb_node {
    unsafe { (*root).rb_leftmost }
}

/// `rb_insert_color_cached` — exact upstream inline composition.
unsafe fn rb_insert_color_cached(node: *mut bindings::rb_node, root: *mut bindings::rb_root_cached, leftmost: bool) {
    unsafe {
        if leftmost {
            (*root).rb_leftmost = node;
        }
        rb_insert_color(node, core::ptr::addr_of_mut!((*root).rb_root));
    }
}

/// `rb_erase_cached` — exact upstream inline composition (this kernel
/// version returns the new leftmost; the test discards it, as upstream's
/// callers may).
unsafe fn rb_erase_cached(node: *mut bindings::rb_node, root: *mut bindings::rb_root_cached) {
    unsafe {
        if (*root).rb_leftmost == node {
            (*root).rb_leftmost = rb_next(node);
        }
        rb_erase(node, core::ptr::addr_of_mut!((*root).rb_root));
    }
}

/// `rb_color` — upstream macro.
unsafe fn rb_color(rb: *mut bindings::rb_node) -> c_ulong {
    unsafe { (*rb).__rb_parent_color & 1 }
}

/// `rb_is_black` — upstream macro composition.
unsafe fn rb_is_black(rb: *mut bindings::rb_node) -> bool {
    unsafe { rb_color(rb) == RB_BLACK }
}

/// `rb_set_parent` — exact upstream inline.
unsafe fn rb_set_parent(rb: *mut bindings::rb_node, p: *mut bindings::rb_node) {
    unsafe {
        (*rb).__rb_parent_color = rb_color(rb).wrapping_add(p as c_ulong);
    }
}

/// `rb_set_parent_color` — exact upstream inline.
unsafe fn rb_set_parent_color(rb: *mut bindings::rb_node, p: *mut bindings::rb_node, color: c_ulong) {
    unsafe {
        (*rb).__rb_parent_color = (p as c_ulong).wrapping_add(color);
    }
}

/// `__rb_change_child` — exact upstream inline, with WRITE_ONCE transcribed
/// as relaxed atomic stores matching the migrated rbtree's LKMM treatment.
unsafe fn __rb_change_child(
    old: *mut bindings::rb_node,
    new: *mut bindings::rb_node,
    parent: *mut bindings::rb_node,
    root: *mut bindings::rb_root,
) {
    unsafe {
        if !parent.is_null() {
            if (*parent).rb_left == old {
                atomic_store(core::ptr::addr_of_mut!((*parent).rb_left), new, Relaxed);
            } else {
                atomic_store(core::ptr::addr_of_mut!((*parent).rb_right), new, Relaxed);
            }
        } else {
            atomic_store(core::ptr::addr_of_mut!((*root).rb_node), new, Relaxed);
        }
    }
}

/// write-once store for the two child-pointer writes in case 3 of erase.
unsafe fn write_left(node: *mut bindings::rb_node, value: *mut bindings::rb_node) {
    unsafe { atomic_store(core::ptr::addr_of_mut!((*node).rb_left), value, Relaxed) }
}

unsafe fn write_right(node: *mut bindings::rb_node, value: *mut bindings::rb_node) {
    unsafe { atomic_store(core::ptr::addr_of_mut!((*node).rb_right), value, Relaxed) }
}

// ---------------------------------------------------------------------------
// RB_DECLARE_CALLBACKS_MAX-generated machinery, transcribed exactly.
// ---------------------------------------------------------------------------

/// `augment_callbacks_compute_max` — exact transcription of the
/// RB_DECLARE_CALLBACKS_MAX-generated compute function.
///
/// # Safety
/// `node` must be a valid test node.
unsafe fn augment_compute_max(node: *mut TestNode, exit: bool) -> bool {
    unsafe {
        let mut max = (*node).val;
        if !(*node).rb.rb_left.is_null() {
            let child = test_entry((*node).rb.rb_left);
            if (*child).augmented > max {
                max = (*child).augmented;
            }
        }
        if !(*node).rb.rb_right.is_null() {
            let child = test_entry((*node).rb.rb_right);
            if (*child).augmented > max {
                max = (*child).augmented;
            }
        }
        if exit && (*node).augmented == max {
            return true;
        }
        (*node).augmented = max;
        false
    }
}

/// Generated `augment_callbacks_propagate` — exact transcription.
unsafe extern "C" fn augment_propagate(mut rb: *mut bindings::rb_node, stop: *mut bindings::rb_node) {
    unsafe {
        while rb != stop {
            let node = test_entry(rb);
            if augment_compute_max(node, true) {
                break;
            }
            rb = rb_parent(core::ptr::addr_of_mut!((*node).rb));
        }
    }
}

/// Generated copy helper — `new.augmented = old.augmented`.
unsafe extern "C" fn augment_copy(rb_old: *mut bindings::rb_node, rb_new: *mut bindings::rb_node) {
    unsafe {
        let old = test_entry(rb_old);
        let new = test_entry(rb_new);
        (*new).augmented = (*old).augmented;
    }
}

/// Generated `augment_callbacks_rotate` — exact transcription.
unsafe extern "C" fn augment_rotate(rb_old: *mut bindings::rb_node, rb_new: *mut bindings::rb_node) {
    unsafe {
        let old = test_entry(rb_old);
        let new = test_entry(rb_new);
        (*new).augmented = (*old).augmented;
        augment_compute_max(old, false);
    }
}

/// The generated `augment_callbacks` constant — same propagate/copy/rotate
/// triple upstream assembles statically.
static AUGMENT_CALLBACKS: bindings::rb_augment_callbacks = bindings::rb_augment_callbacks {
    propagate: Some(augment_propagate),
    copy: Some(augment_copy),
    rotate: Some(augment_rotate),
};

// ---------------------------------------------------------------------------
// insert/erase variants — exact upstream test-file transcriptions.
// ---------------------------------------------------------------------------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn insert(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        let mut new: *mut *mut bindings::rb_node = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut parent: *mut bindings::rb_node = core::ptr::null_mut();
        let key = (*node).key;

        while !(*new).is_null() {
            parent = *new;
            if key < (*test_entry(parent)).key {
                new = core::ptr::addr_of_mut!((*parent).rb_left);
            } else {
                new = core::ptr::addr_of_mut!((*parent).rb_right);
            }
        }

        rb_link_node(core::ptr::addr_of_mut!((*node).rb), parent, new);
        rb_insert_color(core::ptr::addr_of_mut!((*node).rb), core::ptr::addr_of_mut!((*root).rb_root));
    }
}

unsafe fn insert_cached(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        let mut new: *mut *mut bindings::rb_node = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut parent: *mut bindings::rb_node = core::ptr::null_mut();
        let key = (*node).key;
        let mut leftmost = true;

        while !(*new).is_null() {
            parent = *new;
            if key < (*test_entry(parent)).key {
                new = core::ptr::addr_of_mut!((*parent).rb_left);
            } else {
                new = core::ptr::addr_of_mut!((*parent).rb_right);
                leftmost = false;
            }
        }

        rb_link_node(core::ptr::addr_of_mut!((*node).rb), parent, new);
        rb_insert_color_cached(core::ptr::addr_of_mut!((*node).rb), root, leftmost);
    }
}

unsafe fn erase(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        rb_erase(core::ptr::addr_of_mut!((*node).rb), core::ptr::addr_of_mut!((*root).rb_root));
    }
}

unsafe fn erase_cached(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        rb_erase_cached(core::ptr::addr_of_mut!((*node).rb), root);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn insert_augmented(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        let mut new: *mut *mut bindings::rb_node = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut rb_parent_p: *mut bindings::rb_node = core::ptr::null_mut();
        let key = (*node).key;
        let val = (*node).val;

        while !(*new).is_null() {
            rb_parent_p = *new;
            let parent = test_entry(rb_parent_p);
            if (*parent).augmented < val {
                (*parent).augmented = val;
            }
            if key < (*parent).key {
                new = core::ptr::addr_of_mut!((*parent).rb.rb_left);
            } else {
                new = core::ptr::addr_of_mut!((*parent).rb.rb_right);
            }
        }

        (*node).augmented = val;
        rb_link_node(core::ptr::addr_of_mut!((*node).rb), rb_parent_p, new);
        __rb_insert_augmented(
            core::ptr::addr_of_mut!((*node).rb),
            core::ptr::addr_of_mut!((*root).rb_root),
            AUGMENT_CALLBACKS.rotate,
        );
    }
}

unsafe fn insert_augmented_cached(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        let mut new: *mut *mut bindings::rb_node = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut rb_parent_p: *mut bindings::rb_node = core::ptr::null_mut();
        let key = (*node).key;
        let val = (*node).val;
        let mut leftmost = true;

        while !(*new).is_null() {
            rb_parent_p = *new;
            let parent = test_entry(rb_parent_p);
            if (*parent).augmented < val {
                (*parent).augmented = val;
            }
            if key < (*parent).key {
                new = core::ptr::addr_of_mut!((*parent).rb.rb_left);
            } else {
                new = core::ptr::addr_of_mut!((*parent).rb.rb_right);
                leftmost = false;
            }
        }

        (*node).augmented = val;
        rb_link_node(core::ptr::addr_of_mut!((*node).rb), rb_parent_p, new);
        // rb_insert_augmented_cached inline composition:
        //   if (newleft) root->rb_leftmost = node;
        //   rb_insert_augmented(node, &root->rb_root, augment);
        if leftmost {
            (*root).rb_leftmost = core::ptr::addr_of_mut!((*node).rb);
        }
        __rb_insert_augmented(
            core::ptr::addr_of_mut!((*node).rb),
            core::ptr::addr_of_mut!((*root).rb_root),
            AUGMENT_CALLBACKS.rotate,
        );
    }
}

/// `__rb_erase_augmented` — exact transcription of the upstream
/// __always_inline header machinery. Every C consumer compiles this into its
/// own object; the Rust consumer does the same. Returns the rebalance parent
/// or null.
unsafe fn __rb_erase_augmented_impl(
    node: *mut bindings::rb_node,
    root: *mut bindings::rb_root,
    augment: &'static bindings::rb_augment_callbacks,
) -> *mut bindings::rb_node {
    unsafe {
        let child = (*node).rb_right;
        let mut tmp = (*node).rb_left;
        let rebalance: *mut bindings::rb_node;

        if tmp.is_null() {
            // Case 1: node to erase has no more than 1 child (easy!)
            let pc = (*node).__rb_parent_color;
            let parent = __rb_parent(pc);
            __rb_change_child(node, child, parent, root);
            if !child.is_null() {
                (*child).__rb_parent_color = pc;
                rebalance = core::ptr::null_mut();
            } else {
                rebalance = if pc & 1 != 0 { parent } else { core::ptr::null_mut() };
            }
            tmp = parent;
        } else if child.is_null() {
            // Still case 1, but this time the child is node->rb_left
            let pc = (*node).__rb_parent_color;
            (*tmp).__rb_parent_color = pc;
            let parent = __rb_parent(pc);
            __rb_change_child(node, tmp, parent, root);
            rebalance = core::ptr::null_mut();
            tmp = parent;
        } else {
            let mut successor = child;
            let child2: *mut bindings::rb_node;
            let mut parent: *mut bindings::rb_node;

            let mut t = (*child).rb_left;
            if t.is_null() {
                // Case 2: node's successor is its right child
                parent = successor;
                child2 = (*successor).rb_right;

                (augment.copy.unwrap())(node, successor);
            } else {
                // Case 3: node's successor is leftmost under node's right
                // child subtree
                loop {
                    parent = successor;
                    successor = t;
                    t = (*t).rb_left;
                    if t.is_null() {
                        break;
                    }
                }
                child2 = (*successor).rb_right;
                write_left(parent, child2);
                write_right(successor, child);
                rb_set_parent(child, successor);

                (augment.copy.unwrap())(node, successor);
                (augment.propagate.unwrap())(parent, successor);
            }

            tmp = (*node).rb_left;
            write_left(successor, tmp);
            rb_set_parent(tmp, successor);

            let pc = (*node).__rb_parent_color;
            tmp = __rb_parent(pc);
            __rb_change_child(node, successor, tmp, root);

            if !child2.is_null() {
                rb_set_parent_color(child2, parent, RB_BLACK);
                rebalance = core::ptr::null_mut();
            } else {
                rebalance = if rb_is_black(successor) { parent } else { core::ptr::null_mut() };
            }
            (*successor).__rb_parent_color = pc;
            tmp = successor;
        }

        (augment.propagate.unwrap())(tmp, core::ptr::null_mut());
        rebalance
    }
}

/// `rb_erase_augmented` — exact upstream inline composition.
unsafe fn rb_erase_augmented(node: *mut bindings::rb_node, root: *mut bindings::rb_root) {
    unsafe {
        let rebalance = __rb_erase_augmented_impl(node, root, &AUGMENT_CALLBACKS);
        if !rebalance.is_null() {
            __rb_erase_color(rebalance, root, AUGMENT_CALLBACKS.rotate);
        }
    }
}

/// `rb_erase_augmented_cached` — exact upstream inline composition.
unsafe fn rb_erase_augmented_cached(node: *mut bindings::rb_node, root: *mut bindings::rb_root_cached) {
    unsafe {
        if (*root).rb_leftmost == node {
            (*root).rb_leftmost = rb_next(node);
        }
        rb_erase_augmented(node, core::ptr::addr_of_mut!((*root).rb_root));
    }
}

/// Test-file `erase_augmented` wrapper — exact upstream transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn erase_augmented(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        rb_erase_augmented(core::ptr::addr_of_mut!((*node).rb), core::ptr::addr_of_mut!((*root).rb_root));
    }
}

/// Test-file `erase_augmented_cached` wrapper — exact upstream transcription.
unsafe fn erase_augmented_cached(node: *mut TestNode, root: *mut bindings::rb_root_cached) {
    unsafe {
        rb_erase_augmented_cached(core::ptr::addr_of_mut!((*node).rb), root);
    }
}

// ---------------------------------------------------------------------------
// validation machinery — exact upstream transcriptions.
// ---------------------------------------------------------------------------

struct TestCtx {
    nnodes: usize,
    perf_loops: usize,
    check_loops: usize,
    nodes: *mut TestNode,
    rnd: bindings::rnd_state,
    root: bindings::rb_root_cached,
}

/// `prandom_seed_state` — exact transcription of the upstream static inline
/// (verified against __seed semantics in batch 0159).
unsafe fn prandom_seed_state(state: *mut bindings::rnd_state, seed: u64) {
    let i = (((seed >> 32) ^ (seed << 10) ^ seed) & 0xffffffff) as u32;
    unsafe {
        (*state).s1 = if i < 2 { i.wrapping_add(2) } else { i };
        (*state).s2 = if i < 8 { i.wrapping_add(8) } else { i };
        (*state).s3 = if i < 16 { i.wrapping_add(16) } else { i };
        (*state).s4 = if i < 128 { i.wrapping_add(128) } else { i };
    }
}

/// `div_u64` — on x86-64 upstream computes the native division.
fn div_u64(dividend: u64, divisor: u32) -> u64 {
    dividend / divisor as u64
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn init(ctx: &mut TestCtx) {
    unsafe {
        for i in 0..ctx.nnodes {
            let node = ctx.nodes.add(i);
            (*node).key = prandom_u32_state(&mut ctx.rnd);
            (*node).val = prandom_u32_state(&mut ctx.rnd);
        }
    }
}

/// Test-file `is_red` — exact transcription.
unsafe fn is_red(rb: *mut bindings::rb_node) -> bool {
    unsafe { (*rb).__rb_parent_color & 1 == 0 }
}

/// Test-file `black_path_count` — exact transcription.
unsafe fn black_path_count(mut rb: *mut bindings::rb_node) -> i32 {
    unsafe {
        let mut count = 0i32;
        while !rb.is_null() {
            if !is_red(rb) {
                count += 1;
            }
            rb = rb_parent(rb);
        }
        count
    }
}

/// Test-file `check_postorder_foreach` — the postorder-for-each-entry-safe
/// macro transcription; body is the same count++ upstream uses.
unsafe fn check_postorder_foreach(ctx: &TestCtx, nr_nodes: usize) {
    unsafe {
        let mut count = 0usize;
        let rootp = core::ptr::addr_of!(ctx.root.rb_root);
        // rbtree_postorder_for_each_entry_safe(cur, n, &root.rb_root, rb):
        //   cur = entry(rb_first_postorder(root));
        //   loop while cur valid, prefetching n = entry(rb_next_postorder(..))
        let mut rb = rb_first_postorder(rootp);
        while !rb.is_null() {
            let nxt = rb_next_postorder(rb);
            count += 1;
            rb = nxt;
        }

        if count != nr_nodes {
            counted_fail!(COUNT_FAILURES);
        }
    }
}

/// Test-file `check_postorder` — exact transcription.
unsafe fn check_postorder(ctx: &TestCtx, nr_nodes: usize) {
    unsafe {
        let mut count = 0usize;
        let rootp = core::ptr::addr_of!(ctx.root.rb_root);
        let mut rb = rb_first_postorder(rootp);
        while !rb.is_null() {
            count += 1;
            rb = rb_next_postorder(rb);
        }

        if count != nr_nodes {
            counted_fail!(COUNT_FAILURES);
        }
    }
}

/// Test-file `check` — exact transcription: ordering, red-black coloring,
/// black-path consistency, count, and depth invariants.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check(ctx: &TestCtx, nr_nodes: usize) {
    unsafe {
        let mut count = 0usize;
        let mut blacks = 0i32;
        let mut prev_key: u32 = 0;
        let rootp = core::ptr::addr_of!(ctx.root.rb_root);

        let mut rb = rb_first(rootp);
        while !rb.is_null() {
            let node = test_entry(rb);
            // WARN_ON_ONCE(node->key < prev_key);
            if (*node).key < prev_key {
                counted_fail!(ORDER_FAILURES);
            }
            // WARN_ON_ONCE(is_red(rb) && (!rb_parent(rb) || is_red(rb_parent(rb))));
            let par = rb_parent(rb);
            if is_red(rb) && (par.is_null() || is_red(par)) {
                counted_fail!(COLOR_FAILURES);
            }
            if count == 0 {
                blacks = black_path_count(rb);
            } else {
                // WARN_ON_ONCE((!rb->rb_left || !rb->rb_right) &&
                //              blacks != black_path_count(rb));
                if ((*rb).rb_left.is_null() || (*rb).rb_right.is_null())
                    && blacks != black_path_count(rb)
                {
                    counted_fail!(BLACKS_FAILURES);
                }
            }
            prev_key = (*node).key;
            count += 1;
            rb = rb_next(rb);
        }

        // WARN_ON_ONCE(count != nr_nodes);
        if count != nr_nodes {
            counted_fail!(COUNT_FAILURES);
        }
        // WARN_ON_ONCE(count < (1 << black_path_count(rb_last(&root.rb_root))) - 1);
        let lastrb = rb_last(rootp);
        let depth_count = black_path_count(lastrb);
        // C int arithmetic; depth far below shift width in all valid configs.
        let threshold = if depth_count < 31 {
            (1i32 << depth_count) - 1
        } else {
            i32::MAX
        };
        if (count as i64) < threshold as i64 {
            counted_fail!(DEPTH_FAILURES);
        }

        check_postorder(ctx, nr_nodes);
        check_postorder_foreach(ctx, nr_nodes);
    }
}

/// Test-file `check_augmented` — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_augmented(ctx: &TestCtx, nr_nodes: usize) {
    unsafe {
        check(ctx, nr_nodes);
        let rootp = core::ptr::addr_of!(ctx.root.rb_root);
        let mut rb = rb_first(rootp);
        while !rb.is_null() {
            let node = test_entry(rb);
            let mut max = (*node).val;
            if !(*node).rb.rb_left.is_null() {
                let subtree = (*test_entry((*node).rb.rb_left)).augmented;
                if max < subtree {
                    max = subtree;
                }
            }
            if !(*node).rb.rb_right.is_null() {
                let subtree = (*test_entry((*node).rb.rb_right)).augmented;
                if max < subtree {
                    max = subtree;
                }
            }
            // WARN_ON_ONCE(node->augmented != max);
            if (*node).augmented != max {
                counted_fail!(AUGMENT_FAILURES);
            }
            rb = rb_next(rb);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn basic_check(ctx: &mut TestCtx) -> c_int {
    unsafe {
        pr_info!("rbtree testing");

        init(ctx);

        let time1 = rust_helper_get_cycles();

        for _ in 0..ctx.perf_loops {
            for j in 0..ctx.nnodes {
                insert(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            for j in 0..ctx.nnodes {
                erase(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!(" -> test 1 (latency of nnodes insert+delete): {} cycles\n", time);

        let time1 = rust_helper_get_cycles();

        for _ in 0..ctx.perf_loops {
            for j in 0..ctx.nnodes {
                insert_cached(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            for j in 0..ctx.nnodes {
                erase_cached(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!(" -> test 2 (latency of nnodes cached insert+delete): {} cycles\n", time);

        for i in 0..ctx.nnodes {
            insert(ctx.nodes.add(i), core::ptr::addr_of_mut!(ctx.root));
        }

        let time1 = rust_helper_get_cycles();

        for _ in 0..ctx.perf_loops {
            let rootp = core::ptr::addr_of!(ctx.root.rb_root);
            let mut node = rb_first(rootp);
            while !node.is_null() {
                node = rb_next(node);
            }
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!(" -> test 3 (latency of inorder traversal): {} cycles\n", time);

        let time1 = rust_helper_get_cycles();

        let mut node: *mut bindings::rb_node;
        for _ in 0..ctx.perf_loops {
            node = rb_first(core::ptr::addr_of!(ctx.root.rb_root));
            core::hint::black_box(node);
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!(" -> test 4 (latency to fetch first node)\n");
        pr_info!("        non-cached: {} cycles\n", time);

        let time1 = rust_helper_get_cycles();

        for _ in 0..ctx.perf_loops {
            node = rb_first_cached(core::ptr::addr_of_mut!(ctx.root));
            core::hint::black_box(node);
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!("        cached: {} cycles\n", time);

        for i in 0..ctx.nnodes {
            erase(ctx.nodes.add(i), core::ptr::addr_of_mut!(ctx.root));
        }

        // run checks
        for _ in 0..ctx.check_loops {
            init(ctx);
            for j in 0..ctx.nnodes {
                check(ctx, j);
                insert(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            for j in 0..ctx.nnodes {
                check(ctx, ctx.nnodes - j);
                erase(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            check(ctx, 0);
        }
    }
    0
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn augmented_check(ctx: &mut TestCtx) -> c_int {
    unsafe {
        pr_info!("augmented rbtree testing");

        init(ctx);

        let time1 = rust_helper_get_cycles();

        for _ in 0..ctx.perf_loops {
            for j in 0..ctx.nnodes {
                insert_augmented(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            for j in 0..ctx.nnodes {
                erase_augmented(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!(" -> test 1 (latency of nnodes insert+delete): {} cycles\n", time);

        let time1 = rust_helper_get_cycles();

        for _ in 0..ctx.perf_loops {
            for j in 0..ctx.nnodes {
                insert_augmented_cached(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            for j in 0..ctx.nnodes {
                erase_augmented_cached(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
        }

        let time2 = rust_helper_get_cycles();
        let time = div_u64((time2 - time1) as u64, ctx.perf_loops as u32);
        pr_info!(" -> test 2 (latency of nnodes cached insert+delete): {} cycles\n", time);

        for _ in 0..ctx.check_loops {
            init(ctx);
            for j in 0..ctx.nnodes {
                check_augmented(ctx, j);
                insert_augmented(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            for j in 0..ctx.nnodes {
                check_augmented(ctx, ctx.nnodes - j);
                erase_augmented(ctx.nodes.add(j), core::ptr::addr_of_mut!(ctx.root));
            }
            check_augmented(ctx, 0);
        }
    }
    0
}

/// Run the complete upstream test sequence. Returns the check-failure count.
unsafe fn run_rbtree_tests() -> u32 {
    use crate::module_parameters as mp;
    unsafe {
        CHECK_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        ORDER_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        COLOR_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        BLACKS_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        COUNT_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        DEPTH_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
        AUGMENT_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);

        let nnodes = mp::nnodes.value();
        let perf_loops = mp::perf_loops.value();
        let check_loops = mp::check_loops.value();

        // kmalloc_objs(*nodes, nnodes)
        let bytes = (nnodes as usize) * core::mem::size_of::<TestNode>();
        let nodes = bindings::__kmalloc_noprof(bytes, bindings::GFP_KERNEL).cast::<TestNode>();
        if nodes.is_null() {
            return u32::MAX;
        }

        let mut ctx = TestCtx {
            nnodes: nnodes as usize,
            perf_loops: perf_loops as usize,
            check_loops: check_loops as usize,
            nodes,
            rnd: core::mem::zeroed(),
            root: core::mem::zeroed(),
        };

        prandom_seed_state(&mut ctx.rnd, mp::seed.value());

        basic_check(&mut ctx);
        augmented_check(&mut ctx);

        bindings::kfree(nodes.cast::<c_void>());

        CHECK_FAILURES.load(core::sync::atomic::Ordering::Relaxed)
    }
}

struct RbTreeTest;

impl kernel::Module for RbTreeTest {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let failures = unsafe { run_rbtree_tests() };
        if failures != 0 {
            pr_err!(
                "rbtree_test: {} correctness check failures (order {} color {} blacks {} count {} depth {} augment {})\n",
                failures,
                ORDER_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                COLOR_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                BLACKS_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                COUNT_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                DEPTH_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                AUGMENT_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
            );
        }
        // Upstream returns -EAGAIN unconditionally: "Fail will directly
        // unload the module". Transcribed faithfully.
        Err(kernel::error::Error::from_errno(-(bindings::EAGAIN as c_int)))
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(rbtree_test_rust)]
mod tests {
    use super::*;

    /// The upstream rbtree validation sequence — ordering, coloring,
    /// black-path, count, depth, postorder, and augmented-subtree invariants
    /// across check_loops randomized rounds — must complete with zero
    /// correctness-check failures.
    #[test]
    fn upstream_rbtree_checks_pass() {
        let failures = unsafe { run_rbtree_tests() };
        assert_eq!(failures, 0);
    }
}
