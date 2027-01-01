// SPDX-License-Identifier: GPL-2.0-only
//! Shared mm/x86 ABI, constants, primitive compositions, and small inline
//! helpers for the modular source-level `mm/mmap.c` conversion.  The VMA-flag,
//! maple-iterator, mmap-lock sequence-count, refcount, task/mm layout, and
//! x86 TASK_SIZE compositions deliberately mirror the adjacent genuine mm/vma
//! conversion because the two translation units expose the same execution
//! environment contracts.  Config-folded dependencies include CONFIG_SMP,
//! CONFIG_PER_VMA_LOCK, CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS,
//! CONFIG_ARCH_PKEY_BITS, CONFIG_PGTABLE_LEVELS, CONFIG_X86_5LEVEL,
//! CONFIG_HAVE_ARCH_MMAP_RND_BITS, CONFIG_COMPAT_BRK, CONFIG_MEMFD_CREATE,
//! CONFIG_HUGETLBFS, CONFIG_SHMEM, CONFIG_SWAP, CONFIG_SYSCTL,
//! CONFIG_MEMORY_HOTPLUG, CONFIG_TRANSPARENT_HUGEPAGE, CONFIG_USERFAULTFD,
//! CONFIG_NUMA, CONFIG_KSM, CONFIG_UPROBES, CONFIG_MULTIUSER, CONFIG_AUDIT,
//! CONFIG_PROC_FS, CONFIG_X86_USER_SHADOW_STACK, CONFIG_STACK_GROWSUP,
//! CONFIG_LOCKDEP, CONFIG_DEBUG_VM, CONFIG_BUG, CONFIG_MEM_SOFT_DIRTY.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(static_mut_refs)]
#![allow(dead_code)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{compiler_fence, Ordering};
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

/* errno values used by mm/mmap.c and its inlined header compositions. */
pub(crate) const EPERM: c_int = 1;
pub(crate) const ENOMEM: c_int = 12;
pub(crate) const EACCES: c_int = 13;
pub(crate) const EFAULT: c_int = 14;
pub(crate) const EBUSY: c_int = 16;
pub(crate) const EEXIST: c_int = 17;
pub(crate) const ENODEV: c_int = 19;
pub(crate) const EINVAL: c_int = 22;
pub(crate) const EAGAIN: c_int = 11;
pub(crate) const EINTR: c_int = 4;
pub(crate) const EBADF: c_int = 9;
pub(crate) const ETXTBSY: c_int = 26;
pub(crate) const EOVERFLOW: c_int = 75;
pub(crate) const EOPNOTSUPP: c_int = 95;

pub(crate) const PROT_READ: c_ulong = 1;
pub(crate) const PROT_WRITE: c_ulong = 2;
pub(crate) const PROT_EXEC: c_ulong = 4;
pub(crate) const MAP_SHARED_VALIDATE: c_ulong = 0x03;
pub(crate) const MAP_DROPPABLE: c_ulong = 0x08;
pub(crate) const MAP_SYNC: c_ulong = 0x080000;
pub(crate) const FOP_MMAP_SYNC: c_uint = 1 << 2;
pub(crate) const FOP_UNSIGNED_OFFSET: c_uint = 1 << 5;
pub(crate) const S_IFMT: u16 = 0o170000;
pub(crate) const S_IFREG: u16 = 0o100000;
pub(crate) const S_IFBLK: u16 = 0o060000;
pub(crate) const S_IFSOCK: u16 = 0o140000;
pub(crate) const S_APPEND: c_uint = 1 << 2;
pub(crate) const S_SWAPFILE: c_uint = 1 << 8;
pub(crate) const MAX_LFS_FILESIZE_U64: u64 = i64::MAX as u64;
pub(crate) const RLIMIT_DATA: usize = 2;
pub(crate) const RLIMIT_MEMLOCK: usize = 8;
pub(crate) const RLIMIT_AS: usize = 9;
pub(crate) const OVERCOMMIT_NEVER: c_int = 2;
pub(crate) const GFP_KERNEL: c_uint = 0xcc0;
pub(crate) const VM_FAULT_SIGBUS: c_uint = 2;
pub(crate) const TIF_ADDR32: c_ulong = 27;
pub(crate) const ADDR_LIMIT_3GB: c_uint = 0x0800_0000;
pub(crate) const MMF_OOM_SKIP: c_ulong = 21;
pub(crate) const MMF_UNSTABLE: c_ulong = 22;
pub(crate) const MT_FLAGS_USE_RCU: c_uint = 0x02;
pub(crate) const MT_FLAGS_LOCK_MASK: c_uint = 0x300;
pub(crate) const MT_FLAGS_LOCK_EXTERN: c_uint = 0x300;
pub(crate) const VM_UNMAPPED_AREA_TOPDOWN: c_ulong = 1;

pub(crate) const PAGE_SHIFT: c_ulong = 12;
pub(crate) const PAGE_SIZE: c_ulong = 1 << PAGE_SHIFT;
pub(crate) const PAGE_MASK: c_ulong = !(PAGE_SIZE - 1);
pub(crate) const PAGE_ALIGN_MASK: c_ulong = PAGE_SIZE - 1;

pub(crate) const TASK_UNINTERRUPTIBLE: c_int = 2;
pub(crate) const TIF_SIGPENDING: c_ulong = 1;
pub(crate) const TIF_NOTIFY_SIGNAL: c_ulong = 2;
pub(crate) const PF_NO_NOTIFY_SIGNAL: c_ulong = 0x0080_0000;
pub(crate) const PF_MEMALLOC: c_uint = 0x0000_0800;
pub(crate) const PF_OOM_ORIGIN: c_uint = 0x0000_0100;
pub(crate) const READ_IMPLIES_EXEC: c_ulong = 0x0040_0000;

pub(crate) const MAP_SHARED: c_ulong = 0x01;
pub(crate) const MAP_PRIVATE: c_ulong = 0x02;
pub(crate) const MAP_TYPE: c_ulong = 0x0f;
pub(crate) const MAP_FIXED: c_ulong = 0x10;
pub(crate) const MAP_ANONYMOUS: c_ulong = 0x20;
pub(crate) const MAP_GROWSDOWN: c_ulong = 0x0100;
pub(crate) const MAP_DENYWRITE: c_ulong = 0x0800;
pub(crate) const MAP_EXECUTABLE: c_ulong = 0x1000;
pub(crate) const MAP_LOCKED: c_ulong = 0x2000;
pub(crate) const MAP_NORESERVE: c_ulong = 0x4000;
pub(crate) const MAP_POPULATE: c_ulong = 0x8000;
pub(crate) const MAP_NONBLOCK: c_ulong = 0x10000;
pub(crate) const MAP_STACK: c_ulong = 0x20000;
pub(crate) const MAP_HUGETLB: c_ulong = 0x40000;
pub(crate) const MAP_FIXED_NOREPLACE: c_ulong = 0x100000;
pub(crate) const MAP_UNINITIALIZED: c_ulong = 0x4000000;
pub(crate) const LEGACY_MAP_MASK: c_ulong = MAP_SHARED
    | MAP_PRIVATE
    | MAP_FIXED
    | MAP_ANONYMOUS
    | MAP_DENYWRITE
    | MAP_EXECUTABLE
    | MAP_UNINITIALIZED
    | MAP_GROWSDOWN
    | MAP_LOCKED
    | MAP_NORESERVE
    | MAP_POPULATE
    | MAP_NONBLOCK
    | MAP_STACK
    | MAP_HUGETLB
    | MAP_FIXED_NOREPLACE;
pub(crate) const MREMAP_FIXED: c_ulong = 2;
pub(crate) const MREMAP_DONTUNMAP: c_ulong = 4;
pub(crate) const MREMAP_MAYMOVE: c_ulong = 1;
pub(crate) const MUNMAP_SPLIT_UP_TO_END: c_ulong = 1;
pub(crate) const MUNMAP_FIRST_REWIND: c_ulong = 2;
pub(crate) const MUNMAP_FIRST_EXACT: c_ulong = 4;

/* VM bit positions and masks from include/linux/mm.h. */
pub(crate) const VM_READ: c_ulong = 1 << 0;
pub(crate) const VM_WRITE: c_ulong = 1 << 1;
pub(crate) const VM_EXEC: c_ulong = 1 << 2;
pub(crate) const VM_SHARED: c_ulong = 1 << 3;
pub(crate) const VM_MAYREAD: c_ulong = 1 << 4;
pub(crate) const VM_MAYWRITE: c_ulong = 1 << 5;
pub(crate) const VM_MAYEXEC: c_ulong = 1 << 6;
pub(crate) const VM_MAYSHARE: c_ulong = 1 << 7;
pub(crate) const VM_GROWSDOWN: c_ulong = 1 << 8;
pub(crate) const VM_UFFD_MISSING: c_ulong = 1 << 9;
pub(crate) const VM_PFNMAP: c_ulong = 1 << 10;
pub(crate) const VM_MAYBE_GUARD: c_ulong = 1 << 11;
pub(crate) const VM_UFFD_WP: c_ulong = 1 << 12;
pub(crate) const VM_LOCKED: c_ulong = 1 << 13;
pub(crate) const VM_IO: c_ulong = 1 << 14;
pub(crate) const VM_SEQ_READ: c_ulong = 1 << 15;
pub(crate) const VM_RAND_READ: c_ulong = 1 << 16;
pub(crate) const VM_DONTCOPY: c_ulong = 1 << 17;
pub(crate) const VM_DONTEXPAND: c_ulong = 1 << 18;
pub(crate) const VM_LOCKONFAULT: c_ulong = 1 << 19;
pub(crate) const VM_ACCOUNT: c_ulong = 1 << 20;
pub(crate) const VM_NORESERVE: c_ulong = 1 << 21;
pub(crate) const VM_HUGETLB: c_ulong = 1 << 22;
pub(crate) const VM_SYNC: c_ulong = 1 << 23;
pub(crate) const VM_ARCH_1: c_ulong = 1 << 24;
pub(crate) const VM_WIPEONFORK: c_ulong = 1 << 25;
pub(crate) const VM_DONTDUMP: c_ulong = 1 << 26;
pub(crate) const VM_SOFTDIRTY: c_ulong = 0;
pub(crate) const VM_MIXEDMAP: c_ulong = 1 << 28;
pub(crate) const VM_HUGEPAGE: c_ulong = 1 << 29;
pub(crate) const VM_NOHUGEPAGE: c_ulong = 1 << 30;
pub(crate) const VM_MERGEABLE: c_ulong = 1 << 31;
pub(crate) const VM_DROPPABLE: c_ulong = 1 << 40;
pub(crate) const VM_GUARD: c_ulong = VM_MAYBE_GUARD;
pub(crate) const VM_SHADOW_STACK: c_ulong = 0;
pub(crate) const VM_GROWSUP: c_ulong = 0;
pub(crate) const VM_ARCH_CLEAR: c_ulong = 0;
/* CONFIG_ARCH_PKEY_BITS=4: x86 consumes HIGH_ARCH_0..3 (bits 32..35). */
pub(crate) const ARCH_VM_PKEY_FLAGS: c_ulong = 0x0000_000f_0000_0000;
pub(crate) const VM_STACK: c_ulong = VM_GROWSDOWN;
/* !CONFIG_STACK_GROWSUP: VM_STACK_EARLY is a config-folded zero on x86-64. */
pub(crate) const VM_STACK_EARLY: c_ulong = 0;
pub(crate) const VM_ACCESS_FLAGS: c_ulong = VM_READ | VM_WRITE | VM_EXEC;
pub(crate) const VM_SPECIAL: c_ulong = VM_IO | VM_DONTEXPAND | VM_PFNMAP | VM_MIXEDMAP;
pub(crate) const VM_NO_KHUGEPAGED: c_ulong = VM_SPECIAL | VM_HUGETLB;
pub(crate) const VM_INIT_DEF_MASK: c_ulong = VM_NOHUGEPAGE;
pub(crate) const VM_LOCKED_MASK: c_ulong = VM_LOCKED | VM_LOCKONFAULT;
pub(crate) const VM_FLAGS_CLEAR: c_ulong = ARCH_VM_PKEY_FLAGS | VM_ARCH_CLEAR;
pub(crate) const VMA_STICKY_FLAGS: c_ulong = VM_MAYBE_GUARD;
pub(crate) const VMA_IGNORE_MERGE_FLAGS: c_ulong = VMA_STICKY_FLAGS;
pub(crate) const VM_COPY_ON_FORK: c_ulong = VM_PFNMAP | VM_MIXEDMAP | VM_UFFD_WP | VM_MAYBE_GUARD;
pub(crate) const VM_STACK_INCOMPLETE_SETUP: c_ulong = VM_RAND_READ | VM_SEQ_READ | VM_STACK_EARLY;
pub(crate) const VM_DATA_FLAGS_NON_EXEC: c_ulong = VM_READ | VM_WRITE | VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC;
pub(crate) const VM_DATA_FLAGS_EXEC: c_ulong = VM_DATA_FLAGS_NON_EXEC | VM_EXEC;
pub(crate) const VM_ACCESS_INCL_MAY: c_ulong = VM_READ | VM_WRITE | VM_EXEC | VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC;
pub(crate) const VM_EXEC_ARCH: c_ulong = VM_EXEC | VM_MAYEXEC;
pub(crate) const VM_WRITE_MASK: c_ulong = VM_WRITE | VM_MAYWRITE;
pub(crate) const VM_SHARED_MASK: c_ulong = VM_SHARED | VM_MAYSHARE;
pub(crate) const VM_ACCOUNT_MASK: c_ulong = VM_ACCOUNT;
pub(crate) const VM_SEALED: c_ulong = 1 << 42;
pub(crate) const VM_STARTGAP_FLAGS: c_ulong = VM_GROWSDOWN | VM_SHADOW_STACK;
pub(crate) const FIRST_USER_ADDRESS: c_ulong = 0;
pub(crate) const USER_PGTABLES_CEILING: c_ulong = 0;
pub(crate) const MM_FILEPAGES: usize = 0;
pub(crate) const MM_ANONPAGES: usize = 1;
pub(crate) const MM_SHMEMPAGES: usize = 3;
pub(crate) const VMA_OP_SPLIT: c_int = 0;
pub(crate) const VMA_OP_MERGE_UNFAULTED: c_int = 1;
pub(crate) const VMA_OP_REMAP: c_int = 2;

pub(crate) const MMF_HAS_MDWE: c_ulong = 28;
pub(crate) const MMF_VM_MERGE_ANY: c_ulong = 30;
pub(crate) const MMF_TOPDOWN: c_ulong = 31;
pub(crate) const FMODE_WRITE: c_uint = 0x2;
pub(crate) const FMODE_LSEEK: c_uint = 0x4;
pub(crate) const FMODE_PREAD: c_uint = 0x8;
pub(crate) const FMODE_PWRITE: c_uint = 0x10;
pub(crate) const FMODE_EXEC: c_uint = 0x20;
pub(crate) const FMODE_NOCMTIME: c_uint = 0x800;
pub(crate) const FMODE_RANDOM: c_uint = 0x1000;
pub(crate) const FMODE_CAN_ODIRECT: c_uint = 1 << 22;
pub(crate) const S_IXUGO: u16 = 0o111;
pub(crate) const BDI_CAP_WRITEBACK: c_uint = 1 << 0;
pub(crate) const AS_MM_ALL_LOCKS: c_ulong = 2;
pub(crate) const RLIMIT_STACK: c_int = 3;
pub(crate) const GFP_NOFAIL: c_uint = 1 << 15;
pub(crate) const VM_MAYBE_GUARD_MASK: c_ulong = VM_GUARD;

/* x86-64 object-verified page-protection change masks. */
pub(crate) const PAGE_CHG_MASK: c_ulong = 0x040f_ffff_ffff_f2f8;
pub(crate) const NOT_PAGE_CHG_MASK: c_ulong = 0xfbf0_0000_0000_0d07;

/* anon_vma_clone() operation tags. */
pub(crate) const ANON_VMA_CLONE_EXCLUSIVE: c_int = 0;
pub(crate) const ANON_VMA_CLONE_SHARED: c_int = 1;

/* Exact mm/vma.h vma_merge_struct layout shared across the vma_exec FFI. */
#[repr(C)]
pub(crate) struct VmaMergeStruct {
    pub(crate) mm: *mut bindings::mm_struct,
    pub(crate) vmi: *mut bindings::vma_iterator,
    pub(crate) prev: *mut bindings::vm_area_struct,
    pub(crate) middle: *mut bindings::vm_area_struct,
    pub(crate) next: *mut bindings::vm_area_struct,
    pub(crate) target: *mut bindings::vm_area_struct,
    pub(crate) start: c_ulong,
    pub(crate) end: c_ulong,
    pub(crate) pgoff: c_ulong,
    pub(crate) anon_pgoff: c_ulong,
    pub(crate) vma_flags: c_ulong,
    pub(crate) file: *mut bindings::file,
    pub(crate) anon_vma: *mut bindings::anon_vma,
    pub(crate) policy: *mut c_void,
    pub(crate) anon_name: *mut c_void,
    pub(crate) state: u32,
    pub(crate) copied_from: *mut bindings::vm_area_struct,
    pub(crate) bool_bits: u8,
}

pub(crate) const VMG_JUST_EXPAND: u8 = 1 << 0;
pub(crate) const VMG_GIVE_UP_ON_OOM: u8 = 1 << 1;
pub(crate) const VMG_SKIP_VMA_UPROBE: u8 = 1 << 2;
pub(crate) const VMG_ADJUST_MIDDLE_START: u8 = 1 << 3;
pub(crate) const VMG_ADJUST_NEXT_START: u8 = 1 << 4;
pub(crate) const VMG_REMOVE_MIDDLE: u8 = 1 << 5;
pub(crate) const VMG_REMOVE_NEXT: u8 = 1 << 6;

pub(crate) const VMA_MERGE_START: u32 = 0;
pub(crate) const VMA_MERGE_ERROR_NOMEM: u32 = 1;
pub(crate) const VMA_MERGE_NOMERGE: u32 = 2;
pub(crate) const VMA_MERGE_SUCCESS: u32 = 3;

const _: () = {
    assert!(core::mem::size_of::<VmaMergeStruct>() == 0x90);
    assert!(core::mem::offset_of!(VmaMergeStruct, state) == 0x78);
    assert!(core::mem::offset_of!(VmaMergeStruct, copied_from) == 0x80);
    assert!(core::mem::offset_of!(VmaMergeStruct, bool_bits) == 0x88);
};

#[inline(always)]
pub(crate) fn vmg_flag(vmg: *const VmaMergeStruct, bit: u8) -> bool {
    unsafe { (*vmg).bool_bits & bit != 0 }
}

#[inline(always)]
pub(crate) fn vmg_set_flag(vmg: *mut VmaMergeStruct, bit: u8) {
    unsafe { (*vmg).bool_bits |= bit };
}

#[inline(always)]
pub(crate) fn vmg_clear_flag(vmg: *mut VmaMergeStruct, bit: u8) {
    unsafe { (*vmg).bool_bits &= !bit };
}

/// Exact layout of mm/vma.h vma_prepare.
#[repr(C)]
pub(crate) struct VmaPrepare {
    pub(crate) vma: *mut bindings::vm_area_struct,
    pub(crate) adj_next: *mut bindings::vm_area_struct,
    pub(crate) file: *mut bindings::file,
    pub(crate) mapping: *mut bindings::address_space,
    pub(crate) anon_vma: *mut bindings::anon_vma,
    pub(crate) insert: *mut bindings::vm_area_struct,
    pub(crate) remove: *mut bindings::vm_area_struct,
    pub(crate) remove2: *mut bindings::vm_area_struct,
    pub(crate) skip_vma_uprobe: bool,
}

impl VmaPrepare {
    pub(crate) fn zeroed() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

/// Exact layout of mm/vma.h vma_munmap_struct in this configuration.
#[repr(C)]
pub(crate) struct VmaMunmapStruct {
    pub(crate) vmi: *mut bindings::vma_iterator,
    pub(crate) vma: *mut bindings::vm_area_struct,
    pub(crate) prev: *mut bindings::vm_area_struct,
    pub(crate) next: *mut bindings::vm_area_struct,
    pub(crate) uf: *mut bindings::list_head,
    pub(crate) start: c_ulong,
    pub(crate) end: c_ulong,
    pub(crate) unmap_start: c_ulong,
    pub(crate) unmap_end: c_ulong,
    pub(crate) vma_count: c_int,
    pub(crate) unlock: bool,
    pub(crate) clear_ptes: bool,
    pub(crate) pad16: u16,
    pub(crate) nr_pages: c_ulong,
    pub(crate) locked_vm: c_ulong,
    pub(crate) nr_accounted: c_ulong,
    pub(crate) exec_vm: c_ulong,
    pub(crate) stack_vm: c_ulong,
    pub(crate) data_vm: c_ulong,
}

const _: () = {
    assert!(core::mem::size_of::<VmaMunmapStruct>() == 128);
    assert!(core::mem::offset_of!(VmaMunmapStruct, nr_pages) == 80);
};

/// Exact layout of mm/vma.h unmap_desc in this configuration.
#[repr(C)]
pub(crate) struct UnmapDesc {
    pub(crate) mas: *mut bindings::ma_state,
    pub(crate) first: *mut bindings::vm_area_struct,
    pub(crate) pg_start: c_ulong,
    pub(crate) pg_end: c_ulong,
    pub(crate) vma_start: c_ulong,
    pub(crate) vma_end: c_ulong,
    pub(crate) tree_end: c_ulong,
    pub(crate) tree_reset: c_ulong,
    pub(crate) mm_wr_locked: bool,
}

const _: () = {
    assert!(core::mem::size_of::<UnmapDesc>() == 72);
};

/// Exact layout of mm/vma.h unlink_vma_file_batch: 4 + pad + 8*8 = 72.
#[repr(C)]
pub(crate) struct UnlinkVmaFileBatch {
    pub(crate) count: c_int,
    pub(crate) pad: c_int,
    pub(crate) vmas: [*mut bindings::vm_area_struct; 8],
}

const _: () = {
    assert!(core::mem::size_of::<UnlinkVmaFileBatch>() == 72);
    assert!(core::mem::offset_of!(UnlinkVmaFileBatch, vmas) == 8);
};

/// mm/vma.c mmap_state in upstream field order.  This type is internal to
/// this translation unit, but preserving the layout keeps the conversion close
/// to the C control flow and makes the generated stack frame auditable.
#[repr(C)]
pub(crate) struct MmapState {
    pub(crate) mm: *mut bindings::mm_struct,
    pub(crate) vmi: *mut bindings::vma_iterator,
    pub(crate) addr: c_ulong,
    pub(crate) end: c_ulong,
    pub(crate) pgoff: c_ulong,
    pub(crate) anon_pgoff: c_ulong,
    pub(crate) pglen: c_ulong,
    pub(crate) vm_flags: c_ulong,
    pub(crate) file: *mut bindings::file,
    pub(crate) page_prot: bindings::pgprot_t,
    pub(crate) vm_ops: *const bindings::vm_operations_struct,
    pub(crate) vm_private_data: *mut c_void,
    pub(crate) charged: c_ulong,
    pub(crate) prev: *mut bindings::vm_area_struct,
    pub(crate) next: *mut bindings::vm_area_struct,
    pub(crate) vms: VmaMunmapStruct,
    pub(crate) mas_detach: bindings::ma_state,
    pub(crate) mt_detach: bindings::maple_tree,
    pub(crate) bool_bits: u8,
}

pub(crate) const MMAP_CHECK_KSM_EARLY: u8 = 1;
pub(crate) const MMAP_FILE_DOESNT_NEED_GET: u8 = 2;

/* Exact compact copies of the private rmap structures, whose real layout is
 * opaque outside mm/rmap.c but is required for batch tree operations. */
#[repr(C)]
pub(crate) struct VmaAnonVma {
    pub(crate) root: *mut VmaAnonVma,
    pub(crate) rwsem: bindings::rw_semaphore,
    pub(crate) refcount: bindings::atomic_t,
    pub(crate) num_children: c_ulong,
    pub(crate) num_active_vmas: c_ulong,
    pub(crate) parent: *mut VmaAnonVma,
    pub(crate) rb_root: bindings::rb_root_cached,
}

#[repr(C)]
pub(crate) struct VmaAnonVmaChain {
    pub(crate) vma: *mut bindings::vm_area_struct,
    pub(crate) anon_vma: *mut VmaAnonVma,
    pub(crate) same_vma: bindings::list_head,
    pub(crate) rb: bindings::rb_node,
    pub(crate) rb_subtree_last: c_ulong,
}

const _: () = {
    assert!(core::mem::offset_of!(VmaAnonVmaChain, same_vma) == 16);
    assert!(core::mem::size_of::<VmaAnonVmaChain>() == 64);
    assert!(core::mem::offset_of!(VmaAnonVma, rwsem) == 0x08);
    assert!(core::mem::offset_of!(VmaAnonVma, rb_root) == 0x48);
};

/* Explicit small-object constructors.  Field-wise initialization avoids a
 * compiler memset lowering in objects whose oracle interface has no memset
 * dependency. */
#[inline(always)]
pub(crate) fn empty_ma_state() -> bindings::ma_state {
    bindings::ma_state {
        tree: ptr::null_mut(),
        index: 0,
        last: 0,
        node: ptr::null_mut(),
        min: 0,
        max: 0,
        sheaf: ptr::null_mut(),
        alloc: ptr::null_mut(),
        node_request: 0,
        status: 0,
        depth: 0,
        offset: 0,
        mas_flags: 0,
        end: 0,
        store_type: 0,
    }
}

#[inline(always)]
pub(crate) fn empty_maple_tree() -> bindings::maple_tree {
    bindings::maple_tree {
        __bindgen_anon_1: bindings::maple_tree__bindgen_ty_1 {
            ma_lock: bindings::spinlock { _bindgen_opaque_blob: 0 },
        },
        ma_flags: 0,
        ma_root: ptr::null_mut(),
    }
}

#[inline(always)]
pub(crate) fn empty_vma_munmap_struct() -> VmaMunmapStruct {
    VmaMunmapStruct {
        vmi: ptr::null_mut(),
        vma: ptr::null_mut(),
        prev: ptr::null_mut(),
        next: ptr::null_mut(),
        start: 0,
        end: 0,
        unlock: false,
        pad16: 0,
        uf: ptr::null_mut(),
        vma_count: 0,
        nr_pages: 0,
        locked_vm: 0,
        nr_accounted: 0,
        exec_vm: 0,
        stack_vm: 0,
        data_vm: 0,
        unmap_start: 0,
        unmap_end: 0,
        clear_ptes: false,
    }
}

unsafe extern "C" {
    pub(crate) static mut vm_committed_as: bindings::percpu_counter;
    pub(crate) static vm_committed_as_batch: c_int;
    pub(crate) static sysctl_max_map_count: c_int;
    pub(crate) static mut sysctl_user_reserve_kbytes: c_ulong;
    pub(crate) static mut sysctl_admin_reserve_kbytes: c_ulong;
    pub(crate) static sysctl_overcommit_memory: c_int;
    pub(crate) static mmap_min_addr: c_ulong;
    pub(crate) static vm_zone_stat: [bindings::atomic_long_t; 0];
    pub(crate) static param_ops_bool: bindings::kernel_param_ops;

    pub(crate) fn anon_vma_fork(
        dst: *mut bindings::vm_area_struct,
        src: *mut bindings::vm_area_struct,
    ) -> c_int;
    pub(crate) fn copy_page_range(
        dst: *mut bindings::vm_area_struct,
        src: *mut bindings::vm_area_struct,
    ) -> c_int;
    pub(crate) fn do_brk_flags(
        vmi: *mut bindings::vma_iterator,
        vma: *mut bindings::vm_area_struct,
        addr: c_ulong,
        len: c_ulong,
        vma_flags: bindings::vma_flags_t,
    ) -> c_int;
    pub(crate) fn do_vmi_align_munmap(
        vmi: *mut bindings::vma_iterator,
        vma: *mut bindings::vm_area_struct,
        mm: *mut bindings::mm_struct,
        start: c_ulong,
        end: c_ulong,
        uf: *mut bindings::list_head,
        unlock: bool,
    ) -> c_int;
    pub(crate) fn do_vmi_munmap(
        vmi: *mut bindings::vma_iterator,
        mm: *mut bindings::mm_struct,
        start: c_ulong,
        len: c_ulong,
        uf: *mut bindings::list_head,
        unlock: bool,
    ) -> c_int;
    pub(crate) fn expand_downwards(vma: *mut bindings::vm_area_struct, address: c_ulong) -> c_int;
    pub(crate) fn mmap_region(
        file: *mut bindings::file,
        addr: c_ulong,
        len: c_ulong,
        vma_flags: bindings::vma_flags_t,
        pgoff: c_ulong,
        uf: *mut bindings::list_head,
    ) -> c_ulong;
    pub(crate) fn __vm_munmap(start: c_ulong, len: c_ulong, unlock: bool) -> c_int;
    pub(crate) fn vm_mmap_pgoff(
        file: *mut bindings::file,
        addr: c_ulong,
        len: c_ulong,
        prot: c_ulong,
        flags: c_ulong,
        pgoff: c_ulong,
    ) -> c_ulong;
    pub(crate) fn __mm_populate(addr: c_ulong, len: c_ulong, ignore_errors: c_int) -> c_int;
    pub(crate) fn populate_vma_page_range(
        vma: *mut bindings::vm_area_struct,
        start: c_ulong,
        end: c_ulong,
        locked: *mut c_int,
    ) -> c_long;
    pub(crate) fn unmapped_area(info: *mut bindings::vm_unmapped_area_info) -> c_ulong;
    pub(crate) fn unmapped_area_topdown(info: *mut bindings::vm_unmapped_area_info) -> c_ulong;
    pub(crate) fn arch_get_unmapped_area(
        filp: *mut bindings::file,
        addr: c_ulong,
        len: c_ulong,
        pgoff: c_ulong,
        flags: c_ulong,
        vm_flags: c_ulong,
    ) -> c_ulong;
    pub(crate) fn arch_get_unmapped_area_topdown(
        filp: *mut bindings::file,
        addr: c_ulong,
        len: c_ulong,
        pgoff: c_ulong,
        flags: c_ulong,
        vm_flags: c_ulong,
    ) -> c_ulong;
    pub(crate) fn shmem_get_unmapped_area(
        file: *mut bindings::file,
        addr: c_ulong,
        len: c_ulong,
        pgoff: c_ulong,
        flags: c_ulong,
    ) -> c_ulong;
    pub(crate) fn cap_mmap_addr(addr: c_ulong) -> c_int;
    pub(crate) fn cap_vm_enough_memory(mm: *mut bindings::mm_struct, pages: c_ulong) -> c_int;
    pub(crate) fn can_do_mlock() -> bool;
    pub(crate) fn path_noexec(path: *const bindings::path) -> c_int;
    pub(crate) fn fget(fd: c_uint) -> *mut bindings::file;
    pub(crate) fn fput(file: *mut bindings::file);
    pub(crate) fn __execute_only_pkey(mm: *mut bindings::mm_struct) -> c_int;

    pub(crate) fn remove_vma(vma: *mut bindings::vm_area_struct);
    pub(crate) fn unmap_region(unmap: *mut UnmapDesc);
    pub(crate) fn unmap_vmas(tlb: *mut bindings::mmu_gather, desc: *mut UnmapDesc);
    pub(crate) fn free_pgtables(tlb: *mut bindings::mmu_gather, desc: *mut UnmapDesc);
    pub(crate) fn tlb_gather_mmu_fullmm(tlb: *mut bindings::mmu_gather, mm: *mut bindings::mm_struct);
    pub(crate) fn tlb_finish_mmu(tlb: *mut bindings::mmu_gather);
    pub(crate) fn flush_tlb_mm_range(
        mm: *mut bindings::mm_struct,
        start: c_ulong,
        end: c_ulong,
        stride_shift: c_uint,
        freed_tables: bool,
    );
    pub(crate) fn dup_mm_exe_file(mm: *mut bindings::mm_struct, oldmm: *mut bindings::mm_struct);
    pub(crate) fn vm_area_dup(vma: *mut bindings::vm_area_struct) -> *mut bindings::vm_area_struct;
    pub(crate) fn vm_area_free(vma: *mut bindings::vm_area_struct);
    pub(crate) fn mapping_rmap_tree_insert_after(
        vma: *mut bindings::vm_area_struct,
        after: *mut bindings::vm_area_struct,
        mapping: *mut bindings::address_space,
    );
    pub(crate) fn __install_special_mapping(
        mm: *mut bindings::mm_struct,
        addr: c_ulong,
        len: c_ulong,
        vm_flags: c_ulong,
        priv_data: *mut c_void,
        ops: *const bindings::vm_operations_struct,
    ) -> *mut bindings::vm_area_struct;

    pub(crate) fn down_read(sem: *mut bindings::rw_semaphore);
    pub(crate) fn down_read_killable(sem: *mut bindings::rw_semaphore) -> c_int;
    pub(crate) fn down_write(sem: *mut bindings::rw_semaphore);
    pub(crate) fn down_write_killable(sem: *mut bindings::rw_semaphore) -> c_int;
    pub(crate) fn up_read(sem: *mut bindings::rw_semaphore);
    pub(crate) fn up_write(sem: *mut bindings::rw_semaphore);
    pub(crate) fn downgrade_write(sem: *mut bindings::rw_semaphore);
    pub(crate) fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    pub(crate) fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);

    pub(crate) fn mas_walk(mas: *mut bindings::ma_state) -> *mut c_void;
    pub(crate) fn mas_find(mas: *mut bindings::ma_state, max: c_ulong) -> *mut c_void;
    pub(crate) fn mas_prev(mas: *mut bindings::ma_state, min: c_ulong) -> *mut c_void;
    pub(crate) fn mas_store(mas: *mut bindings::ma_state, entry: *mut c_void) -> c_int;
    pub(crate) fn mas_store_gfp(
        mas: *mut bindings::ma_state,
        entry: *mut c_void,
        gfp: c_uint,
    ) -> c_int;
    pub(crate) fn mas_destroy(mas: *mut bindings::ma_state);
    pub(crate) fn mt_find(mt: *mut bindings::maple_tree, index: *mut c_ulong, max: c_ulong) -> *mut c_void;
    pub(crate) fn mtree_load(mt: *mut bindings::maple_tree, index: c_ulong) -> *mut c_void;
    pub(crate) fn __mt_dup(
        old: *mut bindings::maple_tree,
        new: *mut bindings::maple_tree,
        gfp: c_uint,
    ) -> c_int;
    pub(crate) fn __mt_destroy(tree: *mut bindings::maple_tree);

    pub(crate) fn vm_get_page_prot(vm_flags: c_ulong) -> bindings::pgprot_t;
    pub(crate) fn vma_wants_writenotify(
        vma: *mut bindings::vm_area_struct,
        vm_page_prot: bindings::pgprot_t,
    ) -> bool;
    pub(crate) fn __vm_enough_memory(mm: *mut bindings::mm_struct, pages: c_ulong, cap_sys_admin: c_int) -> c_int;
    pub(crate) fn percpu_counter_add_batch(fbc: *mut bindings::percpu_counter, amount: i64, batch: i32);
    pub(crate) fn __percpu_counter_init_many(
        fbc: *mut bindings::percpu_counter,
        amount: i64,
        gfp: c_uint,
        nr: c_ulong,
        key: *mut bindings::lock_class_key,
    ) -> c_int;
    pub(crate) fn vma_state_init();
    pub(crate) fn refcount_warn_saturate(r: *mut c_void, t: c_int);
    pub(crate) fn __vma_start_write(vma: *mut bindings::vm_area_struct, state: c_int) -> c_int;
    pub(crate) fn __vma_exclude_readers_for_detach(vma: *mut bindings::vm_area_struct);
    pub(crate) fn __mm_reset_vma_seqcounts(mm: *mut bindings::mm_struct);
    pub(crate) fn simple_strtoul(cp: *const kernel::ffi::c_char, endp: *mut *mut kernel::ffi::c_char, base: c_uint) -> c_ulong;

    /* Additional externs used by shared mm helper compositions copied from the
     * adjacent VMA translation unit.  Most are not on mm/mmap.c's oracle edge
     * set because mm/mmap.c itself does not reference them; unused declarations
     * produce no relocations. */
    pub(crate) fn anon_vma_clone(
        dst: *mut bindings::vm_area_struct,
        src: *mut bindings::vm_area_struct,
        operation: c_int,
    ) -> c_int;
    pub(crate) fn __anon_vma_prepare(vma: *mut bindings::vm_area_struct) -> c_int;
    pub(crate) fn unlink_anon_vmas(vma: *mut bindings::vm_area_struct);
    pub(crate) fn shmem_zero_setup(vma: *mut bindings::vm_area_struct) -> c_int;
    pub(crate) fn inode_to_bdi(inode: *mut bindings::inode) -> *mut bindings::backing_dev_info;
    pub(crate) fn mutex_lock(lock: *mut bindings::mutex);
    pub(crate) fn mutex_unlock(lock: *mut bindings::mutex);
    pub(crate) fn mutex_is_locked(lock: *mut bindings::mutex) -> bool;
    pub(crate) fn mapping_rmap_tree_insert(vma: *mut bindings::vm_area_struct, mapping: *mut bindings::address_space);
    pub(crate) fn mapping_rmap_tree_remove(vma: *mut bindings::vm_area_struct, mapping: *mut bindings::address_space);
    pub(crate) fn anon_rmap_tree_insert(avc: *mut bindings::anon_vma_chain, anon_vma: *mut bindings::anon_vma);
    pub(crate) fn anon_rmap_tree_remove(avc: *mut bindings::anon_vma_chain, anon_vma: *mut bindings::anon_vma);
    pub(crate) fn vm_area_alloc(mm: *mut bindings::mm_struct) -> *mut bindings::vm_area_struct;
    pub(crate) fn perf_event_mmap(vma: *mut bindings::vm_area_struct);
    pub(crate) fn tlb_gather_mmu(tlb: *mut bindings::mmu_gather, mm: *mut bindings::mm_struct);
    pub(crate) fn get_gate_vma(mm: *mut bindings::mm_struct) -> *mut bindings::vm_area_struct;
    pub(crate) static vma_dummy_vm_ops: bindings::vm_operations_struct;
}

/* Objects owned by mm/mmap.c.  Their exact sections are part of the unit's
 * interface composition: rnd bits are read-mostly/ro-after-init ints,
 * stack_guard_gap is ordinary mutable data, and ignore_rlimit_data is the
 * one-byte core_param backing object. */
#[no_mangle]
#[link_section = ".data..read_mostly"]
pub(crate) static mut mmap_rnd_bits: c_int = 28;

#[no_mangle]
#[link_section = ".data..ro_after_init"]
pub(crate) static mut mmap_rnd_bits_max: c_int = 32;

#[no_mangle]
#[link_section = ".rodata"]
pub(crate) static mmap_rnd_bits_min: c_int = 28;

#[no_mangle]
pub(crate) static mut stack_guard_gap: c_ulong = 256 << PAGE_SHIFT;

#[no_mangle]
pub(crate) static mut ignore_rlimit_data: bool = false;

#[inline(always)]
pub(crate) unsafe fn current_task() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

#[inline(always)]
pub(crate) unsafe fn barrier() {
    compiler_fence(Ordering::SeqCst);
}

#[inline(always)]
pub(crate) unsafe fn read_once<T: Copy>(p: *const T) -> T {
    unsafe { ptr::read_volatile(p) }
}

#[inline(always)]
pub(crate) unsafe fn write_once<T: Copy>(p: *mut T, v: T) {
    unsafe { ptr::write_volatile(p, v) };
}

#[inline(always)]
pub(crate) unsafe fn atomic_read_i32(p: *const c_int) -> c_int {
    unsafe { ptr::read_volatile(p) }
}

#[inline(always)]
pub(crate) unsafe fn atomic_read_i64(p: *const i64) -> i64 {
    unsafe { ptr::read_volatile(p) }
}

#[inline(always)]
pub(crate) unsafe fn atomic_xadd32(p: *mut c_int, v: c_int) -> c_int {
    let mut val = v;
    unsafe {
        core::arch::asm!(
            "lock xaddl {val:e}, ({ptr})",
            ptr = in(reg) p,
            val = inout(reg) val,
            options(nostack, att_syntax),
        );
    }
    val
}

#[inline(always)]
pub(crate) unsafe fn atomic_xadd64(p: *mut i64, v: i64) -> i64 {
    let mut val = v;
    unsafe {
        core::arch::asm!(
            "lock xaddq {val}, ({ptr})",
            ptr = in(reg) p,
            val = inout(reg) val,
            options(nostack, att_syntax),
        );
    }
    val
}

#[inline(always)]
pub(crate) unsafe fn atomic_inc_i32(p: *mut c_int) {
    let _ = unsafe { atomic_xadd32(p, 1) };
}

#[inline(always)]
pub(crate) unsafe fn atomic_dec_i32(p: *mut c_int) {
    let _ = unsafe { atomic_xadd32(p, -1) };
}

#[inline(always)]
pub(crate) unsafe fn atomic_inc_i64(p: *mut i64) {
    let _ = unsafe { atomic_xadd64(p, 1) };
}

#[inline(always)]
pub(crate) unsafe fn atomic64_inc_not_zero(p: *mut i64) -> bool {
    let mut old = unsafe { atomic_read_i64(p) };
    loop {
        if old == 0 {
            return false;
        }
        let mut expected = old;
        unsafe {
            core::arch::asm!(
                "lock cmpxchgq {newv}, ({ptr})",
                ptr = in(reg) p,
                newv = in(reg) old.wrapping_add(1),
                inout("rax") expected,
                options(nostack, att_syntax),
            );
        }
        if expected == old {
            return true;
        }
        old = expected;
    }
}

#[inline(always)]
pub(crate) unsafe fn atomic_cmpxchg32(p: *mut c_int, old: c_int, new: c_int) -> c_int {
    let mut expected = old;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {newv:e}, ({ptr})",
            ptr = in(reg) p,
            newv = in(reg) new,
            inout("eax") expected,
            options(nostack, att_syntax),
        );
    }
    expected
}

#[inline(always)]
pub(crate) unsafe fn atomic_cmpxchg64(p: *mut i64, old: i64, new: i64) -> i64 {
    let mut expected = old;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {newv}, ({ptr})",
            ptr = in(reg) p,
            newv = in(reg) new,
            inout("rax") expected,
            options(nostack, att_syntax),
        );
    }
    expected
}

#[inline(always)]
pub(crate) unsafe fn test_bit(nr: c_ulong, addr: *const c_ulong) -> bool {
    let old: u8;
    unsafe {
        core::arch::asm!(
            "btq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(nostack, att_syntax),
        );
    }
    old != 0
}

#[inline(always)]
pub(crate) unsafe fn test_and_set_bit(nr: c_ulong, addr: *mut c_ulong) -> bool {
    let old: u8;
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(nostack, att_syntax),
        );
    }
    old != 0
}

#[inline(always)]
pub(crate) unsafe fn test_and_clear_bit(nr: c_ulong, addr: *mut c_ulong) -> bool {
    let old: u8;
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(nostack, att_syntax),
        );
    }
    old != 0
}

#[inline(always)]
pub(crate) unsafe fn set_bit(nr: c_ulong, addr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            nr = in(reg) nr,
            addr = in(reg) addr,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn clear_bit(nr: c_ulong, addr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            nr = in(reg) nr,
            addr = in(reg) addr,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn get_file(f: *mut bindings::file) {
    let p = unsafe { core::ptr::addr_of_mut!((*f).f_ref.refcnt.counter) as *mut i64 };
    let _ = unsafe { atomic_xadd64(p, 1) };
}

#[inline(always)]
pub(crate) unsafe fn get_file_rcu(f: *mut bindings::file) -> bool {
    let p = unsafe { core::ptr::addr_of_mut!((*f).f_ref.refcnt.counter) as *mut i64 };
    unsafe { atomic64_inc_not_zero(p) }
}

#[inline(always)]
pub(crate) fn round_up_len(len: c_ulong) -> c_ulong {
    len.wrapping_add(PAGE_ALIGN_MASK) & PAGE_MASK
}

#[inline(always)]
pub(crate) fn round_down_addr(addr: c_ulong) -> c_ulong {
    addr & PAGE_MASK
}

#[inline(always)]
pub(crate) unsafe fn vm_start(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start }
}

#[inline(always)]
pub(crate) unsafe fn vm_end(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end }
}

#[inline(always)]
pub(crate) unsafe fn set_vm_start(vma: *mut bindings::vm_area_struct, value: c_ulong) {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start = value };
}

#[inline(always)]
pub(crate) unsafe fn set_vm_end(vma: *mut bindings::vm_area_struct, value: c_ulong) {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end = value };
}

#[inline(always)]
pub(crate) unsafe fn vma_data_default_flags_current() -> c_ulong {
    let task_exec = unsafe {
        if (*current_task()).personality as c_ulong & READ_IMPLIES_EXEC != 0 {
            VM_EXEC
        } else {
            VM_READ
        }
    };
    VM_READ | VM_WRITE | task_exec | VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC
}

#[inline(always)]
pub(crate) unsafe fn vma_flags_same_pair_words(a: c_ulong, b: c_ulong) -> bool {
    ((a ^ b) & !VM_MAYBE_GUARD) == 0
}

#[inline(always)]
pub(crate) unsafe fn vma_flags_raw(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_2.vm_flags }
}

#[inline(always)]
pub(crate) unsafe fn write_vma_flags_raw(vma: *mut bindings::vm_area_struct, flags: c_ulong) {
    unsafe { (*vma).__bindgen_anon_2.vm_flags = flags };
}

#[inline(always)]
pub(crate) unsafe fn mm_def_vma_flags_raw(mm: *const bindings::mm_struct) -> c_ulong {
    unsafe { (*mm).__bindgen_anon_1.__bindgen_anon_2.def_flags }
}

#[inline(always)]
pub(crate) unsafe fn mm_mt(mm: *mut bindings::mm_struct) -> *mut bindings::maple_tree {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_mt) }
}

#[inline(always)]
pub(crate) unsafe fn mm_map_count(mm: *mut bindings::mm_struct) -> *mut c_int {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.map_count) }
}

#[inline(always)]
pub(crate) unsafe fn mm_total_vm(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.total_vm) }
}

#[inline(always)]
pub(crate) unsafe fn mm_locked_vm(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.locked_vm) }
}

#[inline(always)]
pub(crate) unsafe fn mm_exec_vm(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.exec_vm) }
}

#[inline(always)]
pub(crate) unsafe fn mm_stack_vm(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.stack_vm) }
}

#[inline(always)]
pub(crate) unsafe fn mm_data_vm(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.data_vm) }
}

#[inline(always)]
pub(crate) unsafe fn mm_hiwater_vm(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.hiwater_vm) }
}

#[inline(always)]
pub(crate) unsafe fn mm_mm_lock_seq(mm: *mut bindings::mm_struct) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_lock_seq.sequence) }
}

#[inline(always)]
pub(crate) unsafe fn mm_write_protect_seq(mm: *mut bindings::mm_struct) -> *mut c_uint {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.write_protect_seq.sequence) }
}

#[inline(always)]
pub(crate) unsafe fn mm_flags(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.flags.__mm_flags[0]) }
}

#[inline(always)]
pub(crate) unsafe fn mm_mmap_lock(mm: *mut bindings::mm_struct) -> *mut bindings::rw_semaphore {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mmap_lock) }
}

#[inline(always)]
pub(crate) unsafe fn mm_mmap_lock_count(mm: *mut bindings::mm_struct) -> *mut i64 {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mmap_lock.count.counter) }
}

#[inline(always)]
pub(crate) unsafe fn vma_iterator_init(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> bindings::vma_iterator {
    /* VMA_ITERATOR(): only tree, index, node and status are designated; the
     * remaining ma_state fields are zero.  This is deliberately distinct from
     * mas_init()/vma_iter_init(), which set last=addr and max=ULONG_MAX. */
    bindings::vma_iterator {
        mas: bindings::ma_state {
            tree: unsafe { mm_mt(mm) },
            index: addr,
            last: 0,
            node: ptr::null_mut(),
            min: 0,
            max: 0,
            sheaf: ptr::null_mut(),
            alloc: ptr::null_mut(),
            node_request: 0,
            status: bindings::maple_status_ma_start,
            depth: 0,
            offset: 0,
            mas_flags: 0,
            end: 0,
            store_type: 0,
        },
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_init(
    vmi: *mut bindings::vma_iterator,
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) {
    unsafe { mas_init(core::ptr::addr_of_mut!((*vmi).mas), mm_mt(mm), addr) };
}

#[inline(always)]
pub(crate) unsafe fn mas_init(mas: *mut bindings::ma_state, tree: *mut bindings::maple_tree, addr: c_ulong) {
    unsafe {
        ptr::write_bytes(mas as *mut u8, 0, core::mem::size_of::<bindings::ma_state>());
        (*mas).tree = tree;
        (*mas).index = addr;
        (*mas).last = addr;
        (*mas).max = c_ulong::MAX;
        (*mas).status = bindings::maple_status_ma_start;
        (*mas).node = ptr::null_mut();
    }
}

#[inline(always)]
pub(crate) unsafe fn mas_reset(mas: *mut bindings::ma_state) {
    unsafe {
        (*mas).status = bindings::maple_status_ma_start;
        (*mas).node = ptr::null_mut();
    }
}

#[inline(always)]
pub(crate) unsafe fn mas_set(mas: *mut bindings::ma_state, index: c_ulong) {
    unsafe {
        (*mas).index = index;
        (*mas).last = index;
    }
    unsafe { mas_reset(mas) };
}

#[inline(always)]
pub(crate) unsafe fn mas_set_range(
    mas: *mut bindings::ma_state,
    start: c_ulong,
    last: c_ulong,
) {
    unsafe {
        (*mas).index = start;
        (*mas).last = last;
    }
    unsafe { mas_reset(mas) };
}

#[inline(always)]
pub(crate) unsafe fn vma_next(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_find(core::ptr::addr_of_mut!((*vmi).mas), c_ulong::MAX)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_prev(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_prev(core::ptr::addr_of_mut!((*vmi).mas), 0)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_find(vmi: *mut bindings::vma_iterator, max: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_find(core::ptr::addr_of_mut!((*vmi).mas), max.wrapping_sub(1))
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_load(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_walk(core::ptr::addr_of_mut!((*vmi).mas))
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_set(vmi: *mut bindings::vma_iterator, addr: c_ulong) {
    unsafe { mas_set(core::ptr::addr_of_mut!((*vmi).mas), addr) };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_config(
    vmi: *mut bindings::vma_iterator,
    index: c_ulong,
    last: c_ulong,
) {
    unsafe {
        (*vmi).mas.index = index;
        (*vmi).mas.last = last.wrapping_sub(1);
    };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_store(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        bindings::mas_store_prealloc(
            core::ptr::addr_of_mut!((*vmi).mas),
            vma as *mut c_void,
        )
    };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_clear(vmi: *mut bindings::vma_iterator) {
    unsafe {
        bindings::mas_store_prealloc(
            core::ptr::addr_of_mut!((*vmi).mas),
            ptr::null_mut(),
        )
    };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_prealloc(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        bindings::mas_preallocate(
            core::ptr::addr_of_mut!((*vmi).mas),
            vma as *mut c_void,
            bindings::GFP_KERNEL,
        )
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_free(vmi: *mut bindings::vma_iterator) {
    unsafe { bindings::mas_destroy(core::ptr::addr_of_mut!((*vmi).mas)) };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_invalidate(vmi: *mut bindings::vma_iterator) {
    unsafe { bindings::mas_pause(core::ptr::addr_of_mut!((*vmi).mas)) };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_clear_gfp(
    vmi: *mut bindings::vma_iterator,
    start: c_ulong,
    end: c_ulong,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        (*vmi).mas.index = start;
        (*vmi).mas.last = end.wrapping_sub(1);
        bindings::mas_store_gfp(
            core::ptr::addr_of_mut!((*vmi).mas),
            ptr::null_mut(),
            gfp,
        );
        if (*vmi).mas.status == bindings::maple_status_ma_error {
            -ENOMEM
        } else {
            0
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_next_range(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_next_range(core::ptr::addr_of_mut!((*vmi).mas), c_ulong::MAX)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_prev_range(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_prev_range(core::ptr::addr_of_mut!((*vmi).mas), 0)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_next_range_limit(vmi: *mut bindings::vma_iterator, max: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_next_range(core::ptr::addr_of_mut!((*vmi).mas), max)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_prev_range_limit(vmi: *mut bindings::vma_iterator, min: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_prev_range(core::ptr::addr_of_mut!((*vmi).mas), min)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_reset(vmi: *mut bindings::vma_iterator) {
    unsafe { mas_reset(core::ptr::addr_of_mut!((*vmi).mas)) };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_addr(vmi: *const bindings::vma_iterator) -> c_ulong {
    unsafe { (*vmi).mas.index }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_end(vmi: *const bindings::vma_iterator) -> c_ulong {
    unsafe { (*vmi).mas.last.wrapping_add(1) }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_store_overwrite_impl(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        /* vma_assert_attached(): the warning itself is compiled out with
         * CONFIG_BUG, but refcount_read() remains a volatile atomic read. */
        let _ = atomic_read_i32(vma_refcount_ptr(vma));
        if (*vmi).mas.status != bindings::maple_status_ma_start
            && ((*vmi).mas.index > vm_start(vma) || (*vmi).mas.last < vm_start(vma))
        {
            vma_iter_invalidate(vmi);
        }
        (*vmi).mas.index = vm_start(vma);
        (*vmi).mas.last = vm_end(vma).wrapping_sub(1);
        vma_iter_store(vmi, vma);
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_area_lowest(
    vmi: *mut bindings::vma_iterator,
    min: c_ulong,
    max: c_ulong,
    size: c_ulong,
) -> c_int {
    unsafe {
        bindings::mas_empty_area(
            core::ptr::addr_of_mut!((*vmi).mas),
            min,
            max.wrapping_sub(1),
            size,
        )
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_area_highest(
    vmi: *mut bindings::vma_iterator,
    min: c_ulong,
    max: c_ulong,
    size: c_ulong,
) -> c_int {
    unsafe {
        bindings::mas_empty_area_rev(
            core::ptr::addr_of_mut!((*vmi).mas),
            min,
            max.wrapping_sub(1),
            size,
        )
    }
}

#[inline(always)]
pub(crate) unsafe fn mt_init_flags_exact(tree: *mut bindings::maple_tree, flags: c_uint) {
    unsafe {
        (*tree).ma_flags = flags;
        (*tree).ma_root = ptr::null_mut();
        if flags & 0x300 != 0x300 {
            /* Embedded spinlock storage is zero-initialized in this config. */
            ptr::write_bytes(tree as *mut u8, 0, 8);
            (*tree).ma_flags = flags;
        }
    }
}

/// vma_start_anon_pgoff(): hi half shifted into the high word plus low half.
#[inline(always)]
pub(crate) unsafe fn vma_start_anon_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    let hi = unsafe { (*vma).__vm_anon_pgoff_hi } as c_ulong;
    let lo = unsafe { (*vma).__vm_anon_pgoff_lo } as c_ulong;
    (hi << 32).wrapping_add(lo)
}

#[inline(always)]
pub(crate) unsafe fn write_vma_start_anon_pgoff(vma: *mut bindings::vm_area_struct, pgoff: c_ulong) {
    unsafe {
        (*vma).__vm_anon_pgoff_hi = (pgoff >> 32) as c_uint;
        (*vma).__vm_anon_pgoff_lo = pgoff as c_uint;
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_end_anon_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    let start = unsafe { vma_start_anon_pgoff(vma) };
    start.wrapping_add((unsafe { vm_end(vma) }.wrapping_sub(unsafe { vm_start(vma) })) >> PAGE_SHIFT)
}

#[inline(always)]
pub(crate) unsafe fn vma_pgoff_addr(pgoff: c_ulong) -> c_ulong {
    pgoff << PAGE_SHIFT
}

#[inline(always)]
pub(crate) unsafe fn vma_pages(vma: *const bindings::vm_area_struct) -> c_ulong {
    (unsafe { vm_end(vma) }.wrapping_sub(unsafe { vm_start(vma) })) >> PAGE_SHIFT
}

#[inline(always)]
pub(crate) unsafe fn vmg_pages(vmg: *const VmaMergeStruct) -> c_ulong {
    (unsafe { (*vmg).end }.wrapping_sub(unsafe { (*vmg).start })) >> PAGE_SHIFT
}

#[inline(always)]
pub(crate) unsafe fn list_init(head: *mut bindings::list_head) {
    unsafe {
        (*head).next = head;
        (*head).prev = head;
    }
}

#[inline(always)]
pub(crate) unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    unsafe { read_once(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

#[inline(always)]
pub(crate) unsafe fn list_is_singular(head: *const bindings::list_head) -> bool {
    unsafe {
        !list_empty(head) && (*head).next == (*head).prev
    }
}

#[inline(always)]
pub(crate) unsafe fn avc_from_same_vma(pos: *mut bindings::list_head) -> *mut VmaAnonVmaChain {
    (pos as *mut u8).wrapping_sub(core::mem::offset_of!(VmaAnonVmaChain, same_vma)) as *mut VmaAnonVmaChain
}

#[inline(always)]
pub(crate) unsafe fn thread_flag_word(ti: *mut bindings::thread_info) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*ti).flags) }
}

#[inline(always)]
pub(crate) unsafe fn test_ti_thread_flag_impl(ti: *mut bindings::thread_info, flag: c_ulong) -> bool {
    unsafe { test_bit(flag, thread_flag_word(ti)) }
}

#[inline(always)]
pub(crate) unsafe fn signal_pending_impl(task: *mut bindings::task_struct) -> bool {
    let ti = unsafe { core::ptr::addr_of_mut!((*task).thread_info) };
    if unsafe { test_ti_thread_flag_impl(ti, TIF_NOTIFY_SIGNAL) }
        && unsafe { read_once(core::ptr::addr_of!((*task).flags)) as c_ulong & PF_NO_NOTIFY_SIGNAL == 0 }
    {
        return true;
    }
    unsafe { test_ti_thread_flag_impl(ti, TIF_SIGPENDING) }
}

#[inline(always)]
pub(crate) unsafe fn mmap_assert_write_locked(mm: *mut bindings::mm_struct) {
    /* rwsem_assert_held_write() folds to WARN_ON(!(count & WRITER_LOCKED)).
     * CONFIG_BUG is off, so no warning object is emitted, but the condition is
     * still evaluated and atomic_long_read() is a volatile read in the C memory
     * model.  Keep that read: besides matching the oracle, it participates in
     * the same compiler-ordering constraints as the inline upstream helper. */
    unsafe {
        let _ = atomic_read_i64(mm_mmap_lock_count(mm));
    }
}

#[inline(always)]
pub(crate) unsafe fn mmap_assert_locked(mm: *mut bindings::mm_struct) {
    /* rwsem_assert_held() has the same volatile count read when both
     * CONFIG_LOCKDEP and CONFIG_BUG are disabled. */
    unsafe {
        let _ = atomic_read_i64(mm_mmap_lock_count(mm));
    }
}

#[inline(always)]
pub(crate) unsafe fn mm_lock_seqcount_begin(mm: *mut bindings::mm_struct) {
    unsafe {
        let seq = mm_mm_lock_seq(mm);
        write_once(seq, read_once(seq).wrapping_add(1));
    }
    compiler_fence(Ordering::SeqCst);
}

#[inline(always)]
pub(crate) unsafe fn mm_lock_seqcount_end(mm: *mut bindings::mm_struct) {
    compiler_fence(Ordering::SeqCst);
    unsafe {
        let seq = mm_mm_lock_seq(mm);
        write_once(seq, read_once(seq).wrapping_add(1));
    }
}

#[inline(always)]
pub(crate) unsafe fn pgprot_modify(old: bindings::pgprot_t, new: bindings::pgprot_t) -> bindings::pgprot_t {
    bindings::pgprot_t {
        pgprot: (old.pgprot & PAGE_CHG_MASK) | (new.pgprot & NOT_PAGE_CHG_MASK),
    }
}

#[inline(always)]
pub(crate) unsafe fn is_mergeable_vm_userfaultfd_ctx(_a: *const bindings::vm_area_struct, _b: *const bindings::vm_area_struct) -> bool {
    true
}

#[inline(always)]
pub(crate) unsafe fn anon_vma_name_eq(_a: *mut c_void, _b: *mut c_void) -> bool {
    true
}

#[inline(always)]
pub(crate) unsafe fn anon_vma_name(_vma: *const bindings::vm_area_struct) -> *mut c_void {
    ptr::null_mut()
}

#[inline(always)]
pub(crate) unsafe fn vma_policy(_vma: *const bindings::vm_area_struct) -> *mut c_void {
    ptr::null_mut()
}

#[inline(always)]
pub(crate) unsafe fn mpol_equal(_a: *mut c_void, _b: *mut c_void) -> bool {
    true
}

#[inline(always)]
pub(crate) unsafe fn vma_dup_policy(_src: *mut bindings::vm_area_struct, _dst: *mut bindings::vm_area_struct) -> c_int {
    0
}

#[inline(always)]
pub(crate) unsafe fn mpol_put(_pol: *mut c_void) {}

#[inline(always)]
pub(crate) unsafe fn ksm_vma_flags(_mm: *mut bindings::mm_struct, _file: *mut bindings::file, flags: c_ulong) -> c_ulong {
    flags
}

#[inline(always)]
pub(crate) unsafe fn update_ksm_flags(_mm: *mut bindings::mm_struct, _file: *mut bindings::file, flags: c_ulong) -> c_ulong {
    flags
}

#[inline(always)]
pub(crate) unsafe fn khugepaged_enter_vma(_vma: *mut bindings::vm_area_struct, _vm_flags: c_ulong) {}

#[inline(always)]
pub(crate) unsafe fn vma_adjust_trans_huge(
    _vma: *mut bindings::vm_area_struct,
    _start: c_ulong,
    _end: c_ulong,
    _adjust_next: *mut bindings::vm_area_struct,
) {
}

#[inline(always)]
pub(crate) unsafe fn uprobe_munmap(_vma: *mut bindings::vm_area_struct, _start: c_ulong, _end: c_ulong) {}

#[inline(always)]
pub(crate) unsafe fn uprobe_mmap(_vma: *mut bindings::vm_area_struct) {}

#[inline(always)]
pub(crate) unsafe fn arch_validate_flags(flags: c_ulong) -> bool {
    let _ = flags;
    true
}

#[inline(always)]
pub(crate) unsafe fn stack_guard_gap_size() -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!(stack_guard_gap)) }
}


#[inline(always)]
pub(crate) unsafe fn atomic_inc_unless_negative(p: *mut c_int) -> bool {
    let mut old = unsafe { atomic_read_i32(p) };
    loop {
        if old < 0 {
            return false;
        }
        let actual = unsafe { atomic_cmpxchg32(p, old, old.wrapping_add(1)) };
        if actual == old {
            return true;
        }
        old = actual;
    }
}

#[inline(always)]
pub(crate) unsafe fn mapping_allow_writable(mapping: *mut bindings::address_space) {
    unsafe { atomic_inc_i32(core::ptr::addr_of_mut!((*mapping).i_mmap_writable.counter)) };
}

#[inline(always)]
pub(crate) unsafe fn mapping_unmap_writable(mapping: *mut bindings::address_space) {
    unsafe { atomic_dec_i32(core::ptr::addr_of_mut!((*mapping).i_mmap_writable.counter)) };
}

#[inline(always)]
pub(crate) unsafe fn mapping_map_writable(mapping: *mut bindings::address_space) -> c_int {
    if unsafe { atomic_inc_unless_negative(core::ptr::addr_of_mut!((*mapping).i_mmap_writable.counter)) } {
        0
    } else {
        -EPERM
    }
}

#[inline(always)]
pub(crate) unsafe fn mapping_can_writeback(mapping: *mut bindings::address_space) -> bool {
    unsafe {
        let bdi = inode_to_bdi((*mapping).host);
        (*bdi).capabilities & BDI_CAP_WRITEBACK != 0
    }
}

#[inline(always)]
pub(crate) unsafe fn i_mmap_lock_write(mapping: *mut bindings::address_space) {
    unsafe { down_write(core::ptr::addr_of_mut!((*mapping).i_mmap_rwsem)) };
}

#[inline(always)]
pub(crate) unsafe fn i_mmap_unlock_write(mapping: *mut bindings::address_space) {
    unsafe { up_write(core::ptr::addr_of_mut!((*mapping).i_mmap_rwsem)) };
}

#[inline(always)]
pub(crate) unsafe fn anon_vma_root(anon_vma: *mut bindings::anon_vma) -> *mut VmaAnonVma {
    unsafe { (*(anon_vma as *mut VmaAnonVma)).root }
}

#[inline(always)]
pub(crate) unsafe fn anon_vma_lock_write(anon_vma: *mut bindings::anon_vma) {
    let root = unsafe { anon_vma_root(anon_vma) };
    unsafe { down_write(core::ptr::addr_of_mut!((*root).rwsem)) };
}

#[inline(always)]
pub(crate) unsafe fn anon_vma_unlock_write(anon_vma: *mut bindings::anon_vma) {
    let root = unsafe { anon_vma_root(anon_vma) };
    unsafe { up_write(core::ptr::addr_of_mut!((*root).rwsem)) };
}

#[inline(always)]
pub(crate) unsafe fn flush_dcache_mmap_lock(_mapping: *mut bindings::address_space) {}

#[inline(always)]
pub(crate) unsafe fn flush_dcache_mmap_unlock(_mapping: *mut bindings::address_space) {}

#[inline(always)]
pub(crate) unsafe fn vma_test(vma: *const bindings::vm_area_struct, bit: c_ulong) -> bool {
    unsafe { vma_flags_raw(vma) & bit != 0 }
}

#[inline(always)]
pub(crate) unsafe fn vma_test_any(vma: *const bindings::vm_area_struct, mask: c_ulong) -> bool {
    unsafe { vma_flags_raw(vma) & mask != 0 }
}

#[inline(always)]
pub(crate) unsafe fn vma_test_all(vma: *const bindings::vm_area_struct, mask: c_ulong) -> bool {
    unsafe { vma_flags_raw(vma) & mask == mask }
}

#[inline(always)]
pub(crate) unsafe fn vma_set_flags_raw(vma: *mut bindings::vm_area_struct, flags: c_ulong) {
    unsafe { write_vma_flags_raw(vma, flags) };
}

#[inline(always)]
pub(crate) unsafe fn vma_set_flags_mask_vma(vma: *mut bindings::vm_area_struct, mask: c_ulong) {
    unsafe { write_vma_flags_raw(vma, vma_flags_raw(vma) | mask) };
}

#[inline(always)]
pub(crate) unsafe fn vma_clear_flags_mask_vma(vma: *mut bindings::vm_area_struct, mask: c_ulong) {
    unsafe { write_vma_flags_raw(vma, vma_flags_raw(vma) & !mask) };
}

#[inline(always)]
pub(crate) unsafe fn is_exec_mapping(flags: c_ulong) -> bool {
    flags & (VM_EXEC | VM_WRITE | VM_STACK) == VM_EXEC
}

#[inline(always)]
pub(crate) unsafe fn is_stack_mapping(flags: c_ulong) -> bool {
    flags & VM_STACK == VM_STACK || flags & VM_SHADOW_STACK != 0
}

#[inline(always)]
pub(crate) unsafe fn is_data_mapping(flags: c_ulong) -> bool {
    flags & (VM_WRITE | VM_SHARED | VM_STACK) == VM_WRITE
}

#[inline(always)]
pub(crate) unsafe fn vma_is_anonymous(vma: *const bindings::vm_area_struct) -> bool {
    unsafe { (*vma).vm_ops.is_null() }
}

#[inline(always)]
pub(crate) unsafe fn vma_set_anonymous(vma: *mut bindings::vm_area_struct) {
    unsafe { (*vma).vm_ops = core::ptr::null() };
}

#[inline(always)]
pub(crate) unsafe fn vma_is_accessible(vma: *const bindings::vm_area_struct) -> bool {
    unsafe { vma_flags_raw(vma) & VM_ACCESS_FLAGS != 0 }
}

#[inline(always)]
pub(crate) unsafe fn is_vm_hugetlb_page(_vma: *const bindings::vm_area_struct) -> bool {
    false
}

#[inline(always)]
pub(crate) unsafe fn is_file_hugepages(_file: *const bindings::file) -> bool {
    false
}

#[inline(always)]
pub(crate) unsafe fn hugetlb_split(_vma: *mut bindings::vm_area_struct, _addr: c_ulong) {}

#[inline(always)]
pub(crate) unsafe fn fixup_hugetlb_reservations(_vma: *mut bindings::vm_area_struct) {}

#[inline(always)]
pub(crate) unsafe fn vma_is_sealed(vma: *const bindings::vm_area_struct) -> bool {
    unsafe { vma_flags_raw(vma) & VM_SEALED != 0 }
}

#[inline(always)]
pub(crate) unsafe fn vma_has_uffd_without_event_remap(_vma: *const bindings::vm_area_struct) -> bool {
    false
}

#[inline(always)]
pub(crate) unsafe fn userfaultfd_unmap_prep(
    _vma: *mut bindings::vm_area_struct,
    _start: c_ulong,
    _end: c_ulong,
    _uf: *mut bindings::list_head,
) -> c_int {
    0
}

#[inline(always)]
pub(crate) unsafe fn userfaultfd_unmap_complete(_mm: *mut bindings::mm_struct, _uf: *mut bindings::list_head) {}

#[inline(always)]
pub(crate) unsafe fn userfaultfd_wp(_vma: *const bindings::vm_area_struct) -> bool {
    false
}

#[inline(always)]
pub(crate) unsafe fn vma_soft_dirty_enabled(_vma: *const bindings::vm_area_struct) -> bool {
    false
}

#[inline(always)]
pub(crate) unsafe fn pgtable_supports_soft_dirty() -> bool {
    false
}

#[inline(always)]
pub(crate) unsafe fn vma_is_dax(_vma: *const bindings::vm_area_struct) -> bool {
    false
}

#[inline(always)]
pub(crate) unsafe fn vma_supports_mlock(vma: *mut bindings::vm_area_struct) -> bool {
    if unsafe { vma_test_any(vma, VM_SPECIAL) } {
        return false;
    }
    if unsafe { vma_flags_raw(vma) & VM_DROPPABLE == VM_DROPPABLE } {
        return false;
    }
    if unsafe { vma_is_dax(vma) || is_vm_hugetlb_page(vma) } {
        return false;
    }
    /* mm/internal.h deliberately uses current->mm, not vma->vm_mm. */
    let current = unsafe { current_task() };
    unsafe { vma != get_gate_vma((*current).mm) }
}

#[inline(always)]
pub(crate) unsafe fn vma_flags_to_page_prot(flags: c_ulong) -> bindings::pgprot_t {
    unsafe { vm_get_page_prot(flags) }
}

#[inline(always)]
pub(crate) unsafe fn vma_pgprot_modify(old: bindings::pgprot_t, flags: c_ulong) -> bindings::pgprot_t {
    let prot = unsafe { vma_flags_to_page_prot(flags) };
    unsafe { pgprot_modify(old, prot) }
}

#[inline(always)]
pub(crate) unsafe fn vma_start_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).vm_pgoff }
}

#[inline(always)]
pub(crate) unsafe fn vma_end_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { vma_start_pgoff(vma).wrapping_add(vma_pages(vma)) }
}

#[inline(always)]
pub(crate) unsafe fn vma_assert_can_modify(vma: *mut bindings::vm_area_struct) {
    /* vma_assert_can_modify() begins with vma_is_attached(), whose
     * refcount_read() is volatile.  With CONFIG_DEBUG_VM off the subsequent
     * write-lock assertion is type-checked away, but the refcount read remains
     * in the oracle. */
    unsafe {
        let _ = atomic_read_i32(vma_refcount_ptr(vma));
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_set_pgoff(vma: *mut bindings::vm_area_struct, pgoff: c_ulong) {
    unsafe {
        vma_assert_can_modify(vma);
        (*vma).vm_pgoff = pgoff;
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_set_anon_pgoff(vma: *mut bindings::vm_area_struct, pgoff: c_ulong) {
    unsafe {
        vma_assert_can_modify(vma);
        write_vma_start_anon_pgoff(vma, pgoff);
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_add_pgoff_impl(vma: *mut bindings::vm_area_struct, delta: c_ulong) {
    unsafe {
        vma_assert_can_modify(vma);
        vma_set_pgoff(vma, vma_start_pgoff(vma).wrapping_add(delta));
        vma_set_anon_pgoff(vma, vma_start_anon_pgoff(vma).wrapping_add(delta));
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_sub_pgoff_impl(vma: *mut bindings::vm_area_struct, delta: c_ulong) {
    unsafe {
        vma_assert_can_modify(vma);
        vma_set_pgoff(vma, vma_start_pgoff(vma).wrapping_sub(delta));
        vma_set_anon_pgoff(vma, vma_start_anon_pgoff(vma).wrapping_sub(delta));
    }
}

#[inline(always)]
pub(crate) unsafe fn linear_page_index(vma: *const bindings::vm_area_struct, address: c_ulong) -> c_ulong {
    unsafe { vma_start_pgoff(vma).wrapping_add((address.wrapping_sub(vm_start(vma))) >> PAGE_SHIFT) }
}

#[inline(always)]
pub(crate) unsafe fn linear_page_delta(vma: *const bindings::vm_area_struct, address: c_ulong) -> c_ulong {
    unsafe { address.wrapping_sub(vm_start(vma)) >> PAGE_SHIFT }
}

#[inline(always)]
pub(crate) unsafe fn __vma_set_range(vma: *mut bindings::vm_area_struct, start: c_ulong, end: c_ulong) {
    unsafe {
        set_vm_start(vma, start);
        set_vm_end(vma, end);
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_set_range(
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    pgoff: c_ulong,
    anon_pgoff: c_ulong,
) {
    unsafe {
        __vma_set_range(vma, start, end);
        vma_set_pgoff(vma, pgoff);
        vma_set_anon_pgoff(vma, anon_pgoff);
    }
}

#[inline(always)]
pub(crate) unsafe fn vmg_start_pgoff(vmg: *const VmaMergeStruct) -> c_ulong {
    unsafe { (*vmg).pgoff }
}

#[inline(always)]
pub(crate) unsafe fn vmg_end_pgoff(vmg: *const VmaMergeStruct) -> c_ulong {
    unsafe { (*vmg).pgoff.wrapping_add(vmg_pages(vmg)) }
}

#[inline(always)]
pub(crate) unsafe fn vmg_start_anon_pgoff(vmg: *const VmaMergeStruct) -> c_ulong {
    unsafe { (*vmg).anon_pgoff }
}

#[inline(always)]
pub(crate) unsafe fn vmg_end_anon_pgoff(vmg: *const VmaMergeStruct) -> c_ulong {
    unsafe { (*vmg).anon_pgoff.wrapping_add(vmg_pages(vmg)) }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_store_overwrite_helper(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe { vma_iter_store_overwrite_impl(vmi, vma) };
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_store_new_impl(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        vma_mark_attached_impl(vma);
        vma_iter_store_overwrite_impl(vmi, vma);
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_iter_store_gfp_impl(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        if (*vmi).mas.status != bindings::maple_status_ma_start
            && ((*vmi).mas.index > vm_start(vma) || (*vmi).mas.last < vm_start(vma))
        {
            vma_iter_invalidate(vmi);
        }
        (*vmi).mas.index = vm_start(vma);
        (*vmi).mas.last = vm_end(vma).wrapping_sub(1);
        bindings::mas_store_gfp(core::ptr::addr_of_mut!((*vmi).mas), vma as *mut c_void, gfp);
        if (*vmi).mas.status == bindings::maple_status_ma_error {
            return -ENOMEM;
        }
        vma_mark_attached_impl(vma);
        0
    }
}

#[inline(always)]
pub(crate) unsafe fn refcount_set_release(p: *mut c_int, v: c_int) {
    compiler_fence(Ordering::SeqCst);
    unsafe { write_once(p, v) };
}

#[inline(always)]
pub(crate) unsafe fn vma_mark_attached_impl(vma: *mut bindings::vm_area_struct) {
    unsafe {
        /* vma_assert_detached(): retain the volatile refcount_read even though
         * WARN_ON_ONCE emits no diagnostic object in this CONFIG_BUG=n build. */
        let _ = atomic_read_i32(vma_refcount_ptr(vma));
        refcount_set_release(core::ptr::addr_of_mut!((*vma).vm_refcnt.refs.counter), 1);
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_refcount_ptr(vma: *mut bindings::vm_area_struct) -> *mut c_int {
    unsafe { core::ptr::addr_of_mut!((*vma).vm_refcnt.refs.counter) }
}

#[inline(always)]
pub(crate) unsafe fn vma_mark_detached_impl(vma: *mut bindings::vm_area_struct) {
    unsafe {
        let p = vma_refcount_ptr(vma);
        /* vma_assert_attached(): this additional volatile read is visible in
         * the oracle immediately before the fetch-suboperation. */
        let _ = atomic_read_i32(p);
        let old = atomic_xadd32(p, -1);
        if old == 1 {
            compiler_fence(Ordering::Acquire);
            return;
        }
        if old <= 0 {
            refcount_warn_saturate(p as *mut c_void, 3);
        }
        __vma_exclude_readers_for_detach(vma);
    }
}

#[inline(always)]
pub(crate) unsafe fn is_vma_write_locked(vma: *mut bindings::vm_area_struct) -> bool {
    unsafe {
        let mm = (*vma).vm_mm;
        let _rwsem_count = atomic_read_i64(mm_mmap_lock_count(mm));
        read_once(core::ptr::addr_of!((*vma).vm_lock_seq)) == read_once(mm_mm_lock_seq(mm))
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_start_write_impl(vma: *mut bindings::vm_area_struct) {
    if unsafe { is_vma_write_locked(vma) } {
        return;
    }
    unsafe { __vma_start_write(vma, TASK_UNINTERRUPTIBLE) };
}

#[inline(always)]
pub(crate) unsafe fn vma_end_write_all_impl(mm: *mut bindings::mm_struct) {
    unsafe {
        mmap_assert_write_locked(mm);
        mm_lock_seqcount_end(mm);
        if read_once(mm_mm_lock_seq(mm)) == 0 {
            __mm_reset_vma_seqcounts(mm);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn mmap_write_lock_killable_impl(mm: *mut bindings::mm_struct) -> c_int {
    let ret = unsafe { down_write_killable(mm_mmap_lock(mm)) };
    if ret == 0 {
        unsafe { mm_lock_seqcount_begin(mm) };
    }
    ret
}

#[inline(always)]
pub(crate) unsafe fn mmap_write_unlock_impl(mm: *mut bindings::mm_struct) {
    unsafe {
        vma_end_write_all_impl(mm);
        up_write(mm_mmap_lock(mm));
    }
}

#[inline(always)]
pub(crate) unsafe fn mmap_write_downgrade_impl(mm: *mut bindings::mm_struct) {
    unsafe {
        vma_end_write_all_impl(mm);
        downgrade_write(mm_mmap_lock(mm));
    }
}

#[inline(always)]
pub(crate) unsafe fn mmap_read_unlock_impl(mm: *mut bindings::mm_struct) {
    unsafe { up_read(mm_mmap_lock(mm)) };
}

#[inline(always)]
pub(crate) unsafe fn update_hiwater_vm(mm: *mut bindings::mm_struct) {
    unsafe {
        let total = read_once(mm_total_vm(mm));
        if total > read_once(mm_hiwater_vm(mm)) {
            write_once(mm_hiwater_vm(mm), total);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn update_hiwater_rss(mm: *mut bindings::mm_struct) {
    /* get_mm_rss() is MM_FILEPAGES + MM_ANONPAGES + MM_SHMEMPAGES.
     * MM_SWAPENTS (index 2) is deliberately not part of resident RSS. */
    unsafe {
        let rss = core::ptr::addr_of!((*mm).__bindgen_anon_1.rss_stat);
        let file = read_once(core::ptr::addr_of!((*rss)[MM_FILEPAGES].count));
        let anon = read_once(core::ptr::addr_of!((*rss)[MM_ANONPAGES].count));
        let shmem = read_once(core::ptr::addr_of!((*rss)[MM_SHMEMPAGES].count));
        let total = (if file > 0 { file } else { 0 })
            .wrapping_add(if anon > 0 { anon } else { 0 })
            .wrapping_add(if shmem > 0 { shmem } else { 0 });
        let hi = core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.hiwater_rss);
        if total as c_ulong > read_once(hi) {
            write_once(hi, total as c_ulong);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn task_rlimit(task: *mut bindings::task_struct, which: usize) -> c_ulong {
    unsafe {
        let sig = (*task).signal;
        read_once(core::ptr::addr_of!((*sig).rlim[which].rlim_cur)) as c_ulong
    }
}

#[inline(always)]
pub(crate) unsafe fn get_sysctl_max_map_count_impl() -> c_int {
    unsafe { read_once(core::ptr::addr_of!(sysctl_max_map_count)) }
}

/* vma_flags_t is a one-word bitmap in this configuration.  These helpers are
 * the direct bitmap compositions used by mm/mmap.c; keeping them explicit also
 * documents the transition points where the upstream API still accepts a
 * legacy vm_flags_t word. */
#[inline(always)]
pub(crate) fn empty_vma_flags() -> bindings::vma_flags_t {
    bindings::vma_flags_t { __vma_flags: [0] }
}

#[inline(always)]
pub(crate) fn legacy_to_vma_flags_impl(flags: c_ulong) -> bindings::vma_flags_t {
    bindings::vma_flags_t { __vma_flags: [flags] }
}

#[inline(always)]
pub(crate) fn mk_vma_flags_mask(mask: c_ulong) -> bindings::vma_flags_t {
    bindings::vma_flags_t { __vma_flags: [mask] }
}

#[inline(always)]
pub(crate) fn vf_raw(flags: *const bindings::vma_flags_t) -> c_ulong {
    unsafe { (*flags).__vma_flags[0] }
}

#[inline(always)]
pub(crate) fn vf_write(flags: *mut bindings::vma_flags_t, value: c_ulong) {
    unsafe { (*flags).__vma_flags[0] = value };
}

#[inline(always)]
pub(crate) fn vf_set_mask(flags: *mut bindings::vma_flags_t, mask: bindings::vma_flags_t) {
    unsafe { (*flags).__vma_flags[0] |= mask.__vma_flags[0] };
}

#[inline(always)]
pub(crate) fn vf_clear_mask(flags: *mut bindings::vma_flags_t, mask: c_ulong) {
    unsafe { (*flags).__vma_flags[0] &= !mask };
}

#[inline(always)]
pub(crate) fn vf_test(flags: *const bindings::vma_flags_t, bit: c_ulong) -> bool {
    unsafe { (*flags).__vma_flags[0] & bit != 0 }
}

#[inline(always)]
pub(crate) fn vf_test_any(flags: *const bindings::vma_flags_t, mask: c_ulong) -> bool {
    unsafe { (*flags).__vma_flags[0] & mask != 0 }
}

#[inline(always)]
pub(crate) fn vf_empty(flags: *const bindings::vma_flags_t) -> bool {
    unsafe { (*flags).__vma_flags[0] == 0 }
}

#[inline(always)]
pub(crate) fn vf_can_grow(flags: *const bindings::vma_flags_t) -> bool {
    vf_test_any(flags, VM_GROWSDOWN | VM_GROWSUP)
}

#[inline(always)]
pub(crate) fn vf_is_data_mapping(flags: *const bindings::vma_flags_t) -> bool {
    vf_test(flags, VM_WRITE) && !vf_test_any(flags, VM_SHARED | VM_STACK)
}

#[inline(always)]
pub(crate) fn calc_vm_prot_bits_impl(prot: c_ulong, pkey: c_ulong) -> c_ulong {
    let mut out = 0;
    if prot & PROT_READ != 0 { out |= VM_READ; }
    if prot & PROT_WRITE != 0 { out |= VM_WRITE; }
    if prot & PROT_EXEC != 0 { out |= VM_EXEC; }
    /* x86 arch_calc_vm_prot_bits(): low four pkey bits select HIGH_ARCH_0..3
     * (legacy bits 32..35) when CONFIG_ARCH_PKEY_BITS=4. */
    out | ((pkey & 0xf) << 32)
}

#[inline(always)]
pub(crate) fn calc_vm_flag_bits_impl(_file: *mut bindings::file, flags: c_ulong) -> c_ulong {
    let mut out = flags & (MAP_GROWSDOWN | MAP_LOCKED);
    if flags & MAP_SYNC != 0 {
        out |= VM_SYNC;
    }
    out
}

#[inline(always)]
pub(crate) unsafe fn mm_mmap_base(mm: *const bindings::mm_struct) -> c_ulong {
    unsafe { (*mm).__bindgen_anon_1.mmap_base }
}

#[inline(always)]
pub(crate) unsafe fn mm_start_data(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.start_data) }
}

#[inline(always)]
pub(crate) unsafe fn mm_end_data(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.end_data) }
}

#[inline(always)]
pub(crate) unsafe fn mm_start_brk(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.start_brk) }
}

#[inline(always)]
pub(crate) unsafe fn mm_brk(mm: *mut bindings::mm_struct) -> *mut c_ulong {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.brk) }
}

#[inline(always)]
pub(crate) unsafe fn mm_flags_test(mm: *const bindings::mm_struct, bit: c_ulong) -> bool {
    unsafe { read_once(core::ptr::addr_of!((*mm).__bindgen_anon_1.flags.__mm_flags[0])) & (1 << bit) != 0 }
}

#[inline(always)]
pub(crate) unsafe fn mm_flags_set(mm: *mut bindings::mm_struct, bit: c_ulong) {
    unsafe { set_bit(bit, mm_flags(mm)) };
}

#[inline(always)]
pub(crate) unsafe fn task_rlimit_max(task: *mut bindings::task_struct, which: usize) -> c_ulong {
    unsafe {
        let sig = (*task).signal;
        read_once(core::ptr::addr_of!((*sig).rlim[which].rlim_max)) as c_ulong
    }
}

#[inline(always)]
pub(crate) unsafe fn task_size_low_current() -> c_ulong {
    unsafe {
        let task = current_task();
        let ti = core::ptr::addr_of_mut!((*task).thread_info);
        if test_ti_thread_flag_impl(ti, TIF_ADDR32) {
            if (*task).personality & ADDR_LIMIT_3GB != 0 { 0xc000_0000 } else { 0xffff_e000 }
        } else {
            0x0000_7fff_ffff_f000
        }
    }
}

#[inline(always)]
pub(crate) fn page_align_len(len: c_ulong) -> c_ulong {
    len.wrapping_add(PAGE_ALIGN_MASK) & PAGE_MASK
}

#[inline(always)]
pub(crate) fn is_err_value(x: c_ulong) -> bool {
    x >= (0 as c_ulong).wrapping_sub(4095)
}

/* cpu_feature_enabled(X86_FEATURE_OSPKE), including the same two-way
 * alternatives protocol as the x86 header: before patching the old instruction
 * jumps into .altinstr_aux and tests boot_cpu_data byte 0x70 bit 0x10 (the
 * randomized-layout offset of x86_capability word 16 in this kernel); the
 * ALWAYS replacement selects the negative path, and the OSPKE replacement is
 * empty so control falls into the positive path.  The yes/no materialization is
 * represented in-register because Rust inline asm has no asm-goto edges. */
#[inline(always)]
pub(crate) unsafe fn cpu_feature_enabled_ospke() -> bool {
    let result: u8;
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr",
            "771:",
            "jmp 6f",
            "772:",
            "773:",
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 771b - .",
            ".long 774f - .",
            ".4byte 117",
            ".byte 5",
            ".byte 5",
            ".long 771b - .",
            ".long 784f - .",
            ".4byte 516",
            ".byte 5",
            ".byte 0",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "774:",
            "jmp 2f",
            "775:",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "784:",
            "785:",
            ".popsection",
            ".pushsection .altinstr_aux, \"ax\"",
            "6:",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "testb $0x10, boot_cpu_data+0x70(%rip)",
            "jnz 1f",
            "jmp 2f",
            ".popsection",
            "1:",
            "movb $1, {result}",
            "jmp 3f",
            "2:",
            "movb $0, {result}",
            "3:",
            result = out(reg_byte) result,
            options(nostack, att_syntax),
        );
    }
    result != 0
}

#[inline(always)]
pub(crate) unsafe fn execute_only_pkey_impl(mm: *mut bindings::mm_struct) -> c_int {
    if unsafe { !cpu_feature_enabled_ospke() } {
        0
    } else {
        unsafe { __execute_only_pkey(mm) }
    }
}

#[inline(always)]
pub(crate) unsafe fn mmap_read_lock_impl(mm: *mut bindings::mm_struct) {
    unsafe { down_read(mm_mmap_lock(mm)) };
}

#[inline(always)]
pub(crate) unsafe fn mmap_read_lock_killable_impl(mm: *mut bindings::mm_struct) -> c_int {
    unsafe { down_read_killable(mm_mmap_lock(mm)) }
}

#[inline(always)]
pub(crate) unsafe fn mmap_write_lock_impl(mm: *mut bindings::mm_struct) {
    unsafe {
        down_write(mm_mmap_lock(mm));
        mm_lock_seqcount_begin(mm);
    }
}

#[inline(always)]
pub(crate) unsafe fn file_inode(file: *mut bindings::file) -> *mut bindings::inode {
    unsafe { (*file).f_inode }
}

#[inline(always)]
pub(crate) unsafe fn file_mmap_size_max_impl(file: *mut bindings::file, inode: *mut bindings::inode) -> u64 {
    unsafe {
        let mode = (*inode).i_mode & S_IFMT;
        if mode == S_IFREG || mode == S_IFBLK || mode == S_IFSOCK {
            return MAX_LFS_FILESIZE_U64;
        }
        if (*(*file).f_op).fop_flags & FOP_UNSIGNED_OFFSET != 0 {
            return 0;
        }
        c_ulong::MAX as u64
    }
}

#[inline(always)]
pub(crate) unsafe fn file_mmap_ok_impl(
    file: *mut bindings::file,
    inode: *mut bindings::inode,
    pgoff: c_ulong,
    len: c_ulong,
) -> bool {
    let mut maxsize = unsafe { file_mmap_size_max_impl(file, inode) };
    if maxsize != 0 && len as u64 > maxsize {
        return false;
    }
    maxsize = maxsize.wrapping_sub(len as u64);
    pgoff as u64 <= maxsize >> PAGE_SHIFT
}

#[inline(always)]
pub(crate) unsafe fn untagged_addr_impl(addr: c_ulong) -> c_ulong {
    /* CONFIG_ADDRESS_MASKING is not enabled in this configuration. */
    addr
}

#[inline(always)]
pub(crate) unsafe fn page_folio_ptr(page: *mut bindings::page) -> *mut bindings::page {
    unsafe {
        let compound = read_once((page as *const u8).add(8) as *const c_ulong);
        if compound & 1 != 0 {
            (compound & !1) as *mut bindings::page
        } else {
            page
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn get_page_impl(page: *mut bindings::page) {
    unsafe {
        let folio = page_folio_ptr(page);
        /* page_type occupies the high byte of the u32 immediately before
         * _refcount; PGTY_large_kmalloc=0xf8 and PGTY_slab=0xf5 suppress the
         * refcount increment in get_page(). */
        let ty = *((folio as *const u8).add(0x33));
        if ty != 0xf8 && ty != 0xf5 {
            atomic_inc_i32((folio as *mut u8).add(0x34) as *mut c_int);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn err_ptr(err: c_long) -> *mut bindings::vm_area_struct {
    err as *mut bindings::vm_area_struct
}

#[inline(always)]
pub(crate) unsafe fn is_err_vma(p: *const bindings::vm_area_struct) -> bool {
    /* IS_ERR_VALUE(): unsigned comparison against (unsigned long)-MAX_ERRNO,
     * with MAX_ERRNO=4095.  The error range is therefore -4095..-1 inclusive;
     * unlike a signed negativity test this never depends on address-canonical
     * sign interpretation and does not include -4096. */
    (p as usize) >= usize::MAX - 4094
}

#[inline(always)]
pub(crate) unsafe fn ptr_err_vma(p: *const bindings::vm_area_struct) -> c_long {
    p as c_long
}

#[inline(always)]
pub(crate) unsafe fn vm_start_gap(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe {
        let flags = vma_flags_raw(vma);
        /* stack_guard_start_gap(): VM_GROWSDOWN wins before the shadow-stack
         * test.  VM_SHADOW_STACK folds to zero in this configuration, but keep
         * the upstream early-return precedence explicit. */
        let gap = if flags & VM_GROWSDOWN != 0 {
            stack_guard_gap_size()
        } else if flags & VM_SHADOW_STACK != 0 {
            PAGE_SIZE
        } else {
            0
        };
        let start = vm_start(vma).wrapping_sub(gap);
        if start > vm_start(vma) { 0 } else { start }
    }
}

#[inline(always)]
pub(crate) unsafe fn vm_end_gap(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe {
        let mut end = vm_end(vma);
        if vma_flags_raw(vma) & VM_GROWSUP != 0 {
            end = end.wrapping_add(stack_guard_gap_size());
            if end < vm_end(vma) {
                end = (0 as c_ulong).wrapping_sub(PAGE_SIZE);
            }
        }
        end
    }
}


#[inline(always)]
pub(crate) unsafe fn task_size_current() -> c_ulong {
    unsafe {
        let task = current_task();
        let ti = core::ptr::addr_of_mut!((*task).thread_info);
        if test_ti_thread_flag_impl(ti, 27) {
            if (*task).personality & 0x0800_0000 != 0 {
                0xc000_0000
            } else {
                0xffff_e000
            }
        } else {
            task_size_max()
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn task_size_max() -> c_ulong {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "movq $0x7ffffffff000, {out}\n",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 528\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "movq $0xfffffffffff000, {out}\n",
            "775:\n\t",
            ".popsection",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as c_ulong
}

#[inline(always)]
pub(crate) unsafe fn might_sleep() {}
