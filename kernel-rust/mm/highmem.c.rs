// SPDX-License-Identifier: GPL-2.0
//! mm/highmem.c — exact Rust transcription.
//!
//! Config-verified compositions for this build:
//! - CONFIG_HIGHMEM is unset on x86_64, so the entire `CONFIG_HIGHMEM` block
//!   (__nr_free_highpages, __totalhigh_pages, the pkmap count array, kmap_lock,
//!   pkmap_page_table, __kmap_to_page, kmap_high, kunmap_high, and
//!   zero_user_segments together with their exports) compiles to nothing.
//! - CONFIG_KMAP_LOCAL is unset (it is selected only on 32-bit highmem
//!   architectures in this tree), so the kmap_local machinery
//!   (__kmap_local_pfn_prot, __kmap_local_page_prot, kunmap_local_indexed,
//!   __kmap_local_sched_out, __kmap_local_sched_in, kmap_local_fork) compiles
//!   to nothing.
//! - HASHED_PAGE_VIRTUAL depends on CONFIG_HIGHMEM and is therefore absent, so
//!   page_address_htable, page_address, set_page_address, and
//!   page_address_init compile to nothing as well.
//!
//! The translation unit consequently produces a completely empty object: no
//! text, data, or bss contents and no symbols beyond the crate file symbol,
//! matching the pristine mm/highmem.o exactly.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
