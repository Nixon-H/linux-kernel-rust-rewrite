// SPDX-License-Identifier: GPL-2.0-only
//! kernel/module/tree_lookup.c — exact Rust transcription.
//!
//! Object-verified configuration resolutions for Linux 7.3.7:
//! - CONFIG_MODULES_TREE_LOOKUP=y and CONFIG_ARCH_WANTS_MODULES_DATA_IN_VMALLOC
//!   unset. MOD_MEM_NUM_TYPES is seven, struct module_memory is 0x48 bytes,
//!   module.mem[0].mtn starts at module+0x150, and the array ends at +0x348.
//! - module_memory layout: base +0x00, is_rox +0x08, size +0x0c, mtn +0x10.
//!   mod_tree_node layout: mod +0x00, latch node +0x08. Each rb_node is three
//!   words: parent/color +0x00, right +0x08, left +0x10.
//! - latch_tree_root layout: sequence word +0x00, tree[0].rb_node +0x08,
//!   tree[1].rb_node +0x10.
//! - x86 smp_wmb/smp_rmb are compiler barriers. write_seqcount_latch_begin()
//!   and write_seqcount_latch() are the two real sequence increments;
//!   write_seqcount_latch_end() evaporates. The pristine increments are plain
//!   non-locking `incl mod_tree(%rip)` operations.
//! - rb_link_node_rcu publishes the link with an x86 release store, which is
//!   a compiler fence plus one ordinary aligned store, not an XCHG.

#![allow(missing_docs)]
#![allow(dead_code)]

use core::ffi::c_void;
use core::sync::atomic::{compiler_fence, Ordering};

unsafe extern "C" {
    fn rb_insert_color(node: *mut c_void, root: *mut c_void);
    fn rb_erase(node: *mut c_void, root: *mut c_void);
}

const MOD_MEM_MTN0_OFFSET: usize = 0x150;
const MOD_MEM_MTN_END_OFFSET: usize = 0x348;
const MODULE_MEMORY_SIZE: usize = 0x48;
const MOD_MEM_NUM_TYPES: u32 = 7;
const MOD_INIT_TEXT: u32 = 4;

const MTN_SIZE_FIELD_BACK: usize = 4;
const MTN_BASE_FIELD_BACK: usize = 0x10;
const LATCH_NODE_OFFSET: usize = 8;
const RB_NODE_SIZE: usize = 0x18;
const RB_RIGHT_OFFSET: usize = 8;
const RB_LEFT_OFFSET: usize = 0x10;
const LATCH_TREE0_OFFSET: usize = 8;
const LATCH_ROOT_SIZE: usize = 8;

#[inline(always)]
fn wrapping_add_ptr(ptr: *mut c_void, off: usize) -> *mut c_void {
    (ptr as usize).wrapping_add(off) as *mut c_void
}

#[inline(always)]
fn wrapping_sub_ptr(ptr: *mut c_void, off: usize) -> *mut c_void {
    (ptr as usize).wrapping_sub(off) as *mut c_void
}

/// base field of the module_memory containing this mod_tree_node.
#[inline(always)]
unsafe fn mod_tree_val(mtn: *mut c_void) -> usize {
    unsafe { core::ptr::read_volatile(wrapping_sub_ptr(mtn, MTN_BASE_FIELD_BACK) as *const usize) }
}

/// size field of the module_memory containing this mod_tree_node.
#[inline(always)]
unsafe fn mod_tree_size(mtn: *mut c_void) -> usize {
    unsafe {
        core::ptr::read_volatile(wrapping_sub_ptr(mtn, MTN_SIZE_FIELD_BACK) as *const u32)
            as usize
    }
}

/// mod_tree_less(): order strictly by module-memory base address.
#[inline(always)]
unsafe fn mod_tree_less(a: *mut c_void, b: *mut c_void) -> bool {
    unsafe { mod_tree_val(a) < mod_tree_val(b) }
}

/// mod_tree_comp(): key below/inside/above [base, base+size).
#[inline(always)]
unsafe fn mod_tree_comp(key: usize, mtn: *mut c_void) -> i32 {
    unsafe {
        let start = mod_tree_val(mtn);
        if key < start {
            return -1;
        }
        let end = start.wrapping_add(mod_tree_size(mtn));
        if key >= end {
            1
        } else {
            0
        }
    }
}

#[inline(always)]
fn latch_node_offset(idx: u32) -> usize {
    LATCH_NODE_OFFSET.wrapping_add((idx as usize).wrapping_mul(RB_NODE_SIZE))
}

#[inline(always)]
fn latch_tree_root_offset(idx: u32) -> usize {
    LATCH_TREE0_OFFSET.wrapping_add((idx as usize).wrapping_mul(LATCH_ROOT_SIZE))
}

#[inline(always)]
fn rb_node_from_ltn(ltn: *mut c_void, idx: u32) -> *mut c_void {
    wrapping_add_ptr(ltn, latch_node_offset(idx))
}

#[inline(always)]
fn ltn_from_rb_node(node: *mut c_void, idx: u32) -> *mut c_void {
    wrapping_sub_ptr(node, latch_node_offset(idx))
}

#[inline(always)]
fn latch_tree_root(tree: *mut c_void, idx: u32) -> *mut c_void {
    wrapping_add_ptr(tree, latch_tree_root_offset(idx))
}

/// The plain sequence increment in raw_write_seqcount_latch(). x86 needs no
/// machine fence; the compiler fences supply the ordering half of smp_wmb().
#[inline(always)]
unsafe fn raw_write_mod_tree_seqcount_latch() {
    compiler_fence(Ordering::SeqCst);
    unsafe {
        core::arch::asm!(
            "incl mod_tree(%rip)",
            options(nostack, att_syntax),
        );
    }
    compiler_fence(Ordering::SeqCst);
}

/// rb_link_node_rcu(): initialize the node then publish *link with release
/// ordering. On x86 the release store is a compiler fence plus a plain store.
#[inline(always)]
unsafe fn rb_link_node_rcu(
    node: *mut c_void,
    parent: *mut c_void,
    rb_link: *mut *mut c_void,
) {
    unsafe {
        core::ptr::write_volatile(node as *mut usize, parent as usize);
        core::ptr::write_volatile(
            wrapping_add_ptr(node, RB_RIGHT_OFFSET) as *mut *mut c_void,
            core::ptr::null_mut(),
        );
        core::ptr::write_volatile(
            wrapping_add_ptr(node, RB_LEFT_OFFSET) as *mut *mut c_void,
            core::ptr::null_mut(),
        );
        compiler_fence(Ordering::Release);
        core::ptr::write_volatile(rb_link, node);
    }
}

/// __lt_insert() specialized to mod_tree_less().
#[inline(always)]
unsafe fn lt_insert_mod(ltn: *mut c_void, tree: *mut c_void, idx: u32) {
    unsafe {
        let root = latch_tree_root(tree, idx);
        let mut link = root as *mut *mut c_void;
        let mut parent: *mut c_void = core::ptr::null_mut();
        let node = rb_node_from_ltn(ltn, idx);

        loop {
            let cur = core::ptr::read_volatile(link);
            if cur.is_null() {
                break;
            }
            parent = cur;
            let ltp = ltn_from_rb_node(cur, idx);
            if mod_tree_less(ltn, ltp) {
                link = wrapping_add_ptr(cur, RB_LEFT_OFFSET) as *mut *mut c_void;
            } else {
                link = wrapping_add_ptr(cur, RB_RIGHT_OFFSET) as *mut *mut c_void;
            }
        }

        rb_link_node_rcu(node, parent, link);
        rb_insert_color(node, root);
    }
}

/// __mod_tree_insert(): update copy zero, redirect readers, then copy one.
#[inline(never)]
unsafe fn __mod_tree_insert(mtn: *mut c_void) {
    unsafe {
        let tree = &raw const mod_tree as *mut c_void;
        raw_write_mod_tree_seqcount_latch();
        lt_insert_mod(mtn, tree, 0);
        raw_write_mod_tree_seqcount_latch();
        lt_insert_mod(mtn, tree, 1);
        // write_seqcount_latch_end() is only the KCSAN end marker here.
    }
}

/// __mod_tree_remove(): erase copy zero, redirect readers, then copy one.
unsafe fn __mod_tree_remove(mtn: *mut c_void) {
    unsafe {
        let tree = &raw const mod_tree as *mut c_void;
        raw_write_mod_tree_seqcount_latch();
        rb_erase(rb_node_from_ltn(mtn, 0), latch_tree_root(tree, 0));
        raw_write_mod_tree_seqcount_latch();
        rb_erase(rb_node_from_ltn(mtn, 1), latch_tree_root(tree, 1));
        // write_seqcount_latch_end() is empty in this configuration.
    }
}

#[inline(always)]
fn mem_mtn_at(module: *mut c_void, type_index: u32) -> *mut c_void {
    wrapping_add_ptr(
        module,
        MOD_MEM_MTN0_OFFSET.wrapping_add((type_index as usize).wrapping_mul(MODULE_MEMORY_SIZE)),
    )
}

#[inline(always)]
unsafe fn mem_size_from_mtn(mtn: *mut c_void) -> u32 {
    unsafe { core::ptr::read_volatile(wrapping_sub_ptr(mtn, MTN_SIZE_FIELD_BACK) as *const u32) }
}

/// Insert every nonzero module memory range into both latched trees.
///
/// # Safety
/// Upstream module loader serialization contract.
#[no_mangle]
pub unsafe extern "C" fn mod_tree_insert(module: *mut c_void) {
    unsafe {
        let mut type_index = 0u32;
        while type_index < MOD_MEM_NUM_TYPES {
            let mtn = mem_mtn_at(module, type_index);
            core::ptr::write_volatile(mtn as *mut *mut c_void, module);
            if mem_size_from_mtn(mtn) != 0 {
                __mod_tree_insert(mtn);
            }
            type_index = type_index.wrapping_add(1);
        }
    }
}

/// Remove only the init memory ranges during successful module initialization.
///
/// # Safety
/// Upstream module loader serialization contract.
#[no_mangle]
pub unsafe extern "C" fn mod_tree_remove_init(module: *mut c_void) {
    unsafe {
        let mut type_index = MOD_INIT_TEXT;
        while type_index < MOD_MEM_NUM_TYPES {
            let mtn = mem_mtn_at(module, type_index);
            if mem_size_from_mtn(mtn) != 0 {
                __mod_tree_remove(mtn);
            }
            type_index = type_index.wrapping_add(1);
        }
    }
}

/// Remove every nonzero module memory range.
///
/// # Safety
/// Upstream module loader serialization contract.
#[no_mangle]
pub unsafe extern "C" fn mod_tree_remove(module: *mut c_void) {
    unsafe {
        let mut type_index = 0u32;
        while type_index < MOD_MEM_NUM_TYPES {
            let mtn = mem_mtn_at(module, type_index);
            if mem_size_from_mtn(mtn) != 0 {
                __mod_tree_remove(mtn);
            }
            type_index = type_index.wrapping_add(1);
        }
    }
}

#[inline(always)]
unsafe fn read_rb_link(node: *mut c_void, offset: usize) -> *mut c_void {
    unsafe { core::ptr::read_volatile(wrapping_add_ptr(node, offset) as *const *mut c_void) }
}

/// __lt_find() specialized to mod_tree_comp(). All link and sequence reads are
/// volatile lockless-reader reads; x86 dependent-load ordering needs no fence.
unsafe fn lt_find_mod(key: usize, tree: *mut c_void, idx: u32) -> *mut c_void {
    unsafe {
        let root = latch_tree_root(tree, idx);
        let mut node = core::ptr::read_volatile(root as *const *mut c_void);
        let mut found: *mut c_void = core::ptr::null_mut();

        while !node.is_null() {
            let ltn = ltn_from_rb_node(node, idx);
            let c = mod_tree_comp(key, ltn);
            if c < 0 {
                node = read_rb_link(node, RB_LEFT_OFFSET);
            } else if c > 0 {
                node = read_rb_link(node, RB_RIGHT_OFFSET);
            } else {
                found = ltn;
                break;
            }
        }
        found
    }
}

/// Find the module containing @addr using the latch-selected stable tree.
///
/// # Safety
/// Caller holds the appropriate RCU read-side protection, as upstream.
#[no_mangle]
pub unsafe extern "C" fn mod_find(addr: usize, tree: *mut c_void) -> *mut c_void {
    unsafe {
        loop {
            let seq = core::ptr::read_volatile(tree as *const u32);
            let idx = seq & 1;
            let ltn = lt_find_mod(addr, tree, idx);
            compiler_fence(Ordering::SeqCst);
            let retry_seq = core::ptr::read_volatile(tree as *const u32);
            if retry_seq == seq {
                if ltn.is_null() {
                    return core::ptr::null_mut();
                }
                return core::ptr::read_volatile(ltn as *const *mut c_void);
            }
        }
    }
}

// The root object itself belongs to kernel/module/main.o. Inline assembly is
// used for the two non-atomic sequence increments so the generated undefined
// reference and RIP-relative `incl` composition match the C object exactly.
unsafe extern "C" {
    static mod_tree: u8;
}
