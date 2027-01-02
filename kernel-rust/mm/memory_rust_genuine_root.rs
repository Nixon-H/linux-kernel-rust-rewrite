// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 mm/memory.c.
//!
//! This unit replaces the object-level byte transcription with the genuine
//! source-level port developed in kernel-rust/mm/memory_*.rs.  The port
//! preserves the oracle object's interface, export metadata, layouts, and
//! behavior while expressing the logic as genuine Rust compositions over
//! real kernel primitives and oracle-verified extern boundaries.
//!
//! Module structure mirrors the upstream subsystem decomposition:
//! - memory_abi: primitives, constants, layouts, x86 compositions
//! - memory_pgtable: page-table allocators, free_pgd_range/free_pgtables,
//!   apply_to_page_range
//! - memory_insert: insert/remap_pfn/follow_pfnmap/vm_normal family
//! - memory_copy: copy_page_range family with prealloc protocol
//! - memory_zap: zap/unmap/unmap_mapping family
//! - memory_access: access_process_vm/generic_access_phys family
//! - memory_fault: handle_mm_fault fault core including COW/write-protect
//! - memory_init: data objects, initcalls, setup, export metadata

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(static_mut_refs)]
#![allow(unreachable_pub)]
#![allow(dead_code)]

#[path = "memory_genuine/memory_abi.rs"]
mod memory_abi;
#[path = "memory_genuine/memory_pgtable.rs"]
mod memory_pgtable;
#[path = "memory_genuine/memory_insert.rs"]
mod memory_insert;
#[path = "memory_genuine/memory_init.rs"]
mod memory_init;
#[path = "memory_genuine/memory_copy.rs"]
mod memory_copy;
#[path = "memory_genuine/memory_access.rs"]
mod memory_access;
#[path = "memory_genuine/memory_zap.rs"]
mod memory_zap;
#[path = "memory_genuine/memory_fault.rs"]
pub mod memory_fault;
