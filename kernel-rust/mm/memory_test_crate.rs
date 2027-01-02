// SPDX-License-Identifier: GPL-2.0-only
#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(static_mut_refs)]
#[path = "/home/nixon/linux-kernel-rust-rewrite/kernel-rust/mm/memory_abi.rs"]
mod memory_abi;
#[path = "/home/nixon/linux-kernel-rust-rewrite/kernel-rust/mm/memory_pgtable.rs"]
mod memory_pgtable;
#[path = "/home/nixon/linux-kernel-rust-rewrite/kernel-rust/mm/memory_insert.rs"]
mod memory_insert;
#[path = "/home/nixon/linux-kernel-rust-rewrite/kernel-rust/mm/memory_init.rs"]
mod memory_init;
#[path = "/home/nixon/linux-kernel-rust-rewrite/kernel-rust/mm/memory_copy.rs"]
mod memory_copy;
#[path = "/home/nixon/linux-kernel-rust-rewrite/kernel-rust/mm/memory_access.rs"]
mod memory_access;

#[path = "/home/nixon/linux-kernel-rust-rewrite/kernel-rust/mm/memory_zap.rs"]
mod memory_zap;
pub mod memory_fault;
