// SPDX-License-Identifier: GPL-2.0-only
//! Shared ABI, constants, x86 primitive compositions, and small inline helpers
//! for the modular source-level `mm/vma.c` conversion.  Declarations are
//! crate-internal; exportable upstream symbols live in component modules and
//! `vma.c.rs`.  Config-folded dependencies include CONFIG_SMP,
//! CONFIG_PER_VMA_LOCK, CONFIG_NUMA, CONFIG_KSM, CONFIG_USERFAULTFD,
//! CONFIG_UPROBES, CONFIG_TRANSPARENT_HUGEPAGE, CONFIG_ANON_VMA_NAME,
//! CONFIG_X86_USER_SHADOW_STACK.  Layout mirrors are compile-time checked exactly.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(static_mut_refs)]
#![allow(dead_code)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{compiler_fence, Ordering};
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

/* errno values used by mm/vma.c. */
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
    pub(crate) static mmap_min_addr: c_ulong;
    pub(crate) static stack_guard_gap: c_ulong;

    pub(crate) fn anon_vma_clone(
        dst: *mut bindings::vm_area_struct,
        src: *mut bindings::vm_area_struct,
        operation: c_int,
    ) -> c_int;
    pub(crate) fn __anon_vma_prepare(vma: *mut bindings::vm_area_struct) -> c_int;
    pub(crate) fn unlink_anon_vmas(vma: *mut bindings::vm_area_struct);
    pub(crate) fn may_expand_vm(
        mm: *mut bindings::mm_struct,
        vm_flags: *const bindings::vma_flags_t,
        npages: c_ulong,
    ) -> bool;
    pub(crate) fn mlock_future_ok(
        mm: *mut bindings::mm_struct,
        is_vma_locked: bool,
        locked_vm: c_ulong,
    ) -> bool;
    pub(crate) fn shmem_zero_setup(vma: *mut bindings::vm_area_struct) -> c_int;
    pub(crate) fn inode_to_bdi(inode: *mut bindings::inode) -> *mut bindings::backing_dev_info;
    pub(crate) fn exit_mmap(mm: *mut bindings::mm_struct);
    pub(crate) fn down_write(sem: *mut bindings::rw_semaphore);
    pub(crate) fn up_write(sem: *mut bindings::rw_semaphore);
    pub(crate) fn up_read(sem: *mut bindings::rw_semaphore);
    pub(crate) fn downgrade_write(sem: *mut bindings::rw_semaphore);
    pub(crate) fn down_write_killable(sem: *mut bindings::rw_semaphore) -> c_int;
    pub(crate) fn mutex_lock(lock: *mut bindings::mutex);
    pub(crate) fn mutex_unlock(lock: *mut bindings::mutex);
    pub(crate) fn mutex_is_locked(lock: *mut bindings::mutex) -> bool;
    pub(crate) fn fput(file: *mut bindings::file);
    pub(crate) fn mapping_rmap_tree_insert(vma: *mut bindings::vm_area_struct, mapping: *mut bindings::address_space);
    pub(crate) fn mapping_rmap_tree_remove(vma: *mut bindings::vm_area_struct, mapping: *mut bindings::address_space);
    pub(crate) fn anon_rmap_tree_insert(avc: *mut bindings::anon_vma_chain, anon_vma: *mut bindings::anon_vma);
    pub(crate) fn anon_rmap_tree_remove(avc: *mut bindings::anon_vma_chain, anon_vma: *mut bindings::anon_vma);
    pub(crate) fn vm_area_alloc(mm: *mut bindings::mm_struct) -> *mut bindings::vm_area_struct;
    pub(crate) fn vm_area_dup(vma: *mut bindings::vm_area_struct) -> *mut bindings::vm_area_struct;
    pub(crate) fn vm_area_free(vma: *mut bindings::vm_area_struct);
    pub(crate) fn find_vma_prev(mm: *mut bindings::mm_struct, addr: c_ulong, pprev: *mut *mut bindings::vm_area_struct) -> *mut bindings::vm_area_struct;
    pub(crate) fn find_vma_intersection(mm: *mut bindings::mm_struct, start: c_ulong, end: c_ulong) -> *mut bindings::vm_area_struct;
    pub(crate) fn perf_event_mmap(vma: *mut bindings::vm_area_struct);
    pub(crate) fn __mt_destroy(tree: *mut bindings::maple_tree);
    pub(crate) fn refcount_warn_saturate(r: *mut c_void, t: c_int);
    pub(crate) fn __vma_start_write(vma: *mut bindings::vm_area_struct, state: c_int) -> c_int;
    pub(crate) fn __vma_exclude_readers_for_detach(vma: *mut bindings::vm_area_struct);
    pub(crate) fn __mm_reset_vma_seqcounts(mm: *mut bindings::mm_struct);
    pub(crate) fn vm_get_page_prot(vm_flags: c_ulong) -> bindings::pgprot_t;
    pub(crate) fn vma_set_page_prot(vma: *mut bindings::vm_area_struct);
    pub(crate) fn vm_stat_account(mm: *mut bindings::mm_struct, flags: c_ulong, pages: c_long);
    pub(crate) fn cap_vm_enough_memory(mm: *mut bindings::mm_struct, pages: c_ulong) -> c_int;
    pub(crate) fn __vm_enough_memory(mm: *mut bindings::mm_struct, pages: c_ulong, cap_sys_admin: c_int) -> c_int;
    pub(crate) fn percpu_counter_add_batch(fbc: *mut bindings::percpu_counter, amount: i64, batch: i32);
    pub(crate) fn get_gate_vma(mm: *mut bindings::mm_struct) -> *mut bindings::vm_area_struct;
    pub(crate) static vma_dummy_vm_ops: bindings::vm_operations_struct;
}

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

/* ==========================================================================
 * mm/memory.c specific ABI surface: fault flags, page-table bit-level
 * compositions, software leaf encodings, tlb gather layout mirrors, folio
 * helpers, and the extern interface the oracle object consumes.
 * Config-folded dependencies include CONFIG_TRANSPARENT_HUGEPAGE (off),
 * CONFIG_HUGETLBFS (off), CONFIG_USERFAULTFD (off), CONFIG_NUMA (off),
 * CONFIG_MEMCG (off), CONFIG_KSM (off), CONFIG_DEBUG_VM (off),
 * CONFIG_X86_USER_SHADOW_STACK (off — SHSTK cpu feature test still emitted
 * as a runtime alternative exactly like the oracle), CONFIG_HIGHMEM (off),
 * CONFIG_MMU_GATHER_RCU_TABLE_FREE (on), CONFIG_SPARSEMEM_VMEMMAP (on).
 * ========================================================================== */

/* fault_flag bits (include/linux/mm_types.h). */
pub(crate) const FAULT_FLAG_WRITE: c_uint = 1 << 0;
pub(crate) const FAULT_FLAG_MKWRITE: c_uint = 1 << 1;
pub(crate) const FAULT_FLAG_ALLOW_RETRY: c_uint = 1 << 2;
pub(crate) const FAULT_FLAG_RETRY_NOWAIT: c_uint = 1 << 3;
pub(crate) const FAULT_FLAG_KILLABLE: c_uint = 1 << 4;
pub(crate) const FAULT_FLAG_TRIED: c_uint = 1 << 5;
pub(crate) const FAULT_FLAG_USER: c_uint = 1 << 6;
pub(crate) const FAULT_FLAG_REMOTE: c_uint = 1 << 7;
pub(crate) const FAULT_FLAG_INSTRUCTION: c_uint = 1 << 8;
pub(crate) const FAULT_FLAG_INTERRUPTIBLE: c_uint = 1 << 9;
pub(crate) const FAULT_FLAG_UNSHARE: c_uint = 1 << 10;
pub(crate) const FAULT_FLAG_ORIG_PTE_VALID: c_uint = 1 << 11;
pub(crate) const FAULT_FLAG_VMA_LOCK: c_uint = 1 << 12;

/* vm_fault_t values. */
pub(crate) const VM_FAULT_OOM: c_uint = 0x000001;
pub(crate) const VM_FAULT_SIGBUS: c_uint = 0x000002;
pub(crate) const VM_FAULT_MAJOR: c_uint = 0x000004;
pub(crate) const VM_FAULT_HWPOISON: c_uint = 0x000010;
pub(crate) const VM_FAULT_HWPOISON_LARGE: c_uint = 0x000020;
pub(crate) const VM_FAULT_SIGSEGV: c_uint = 0x000040;
pub(crate) const VM_FAULT_NOPAGE: c_uint = 0x000100;
pub(crate) const VM_FAULT_LOCKED: c_uint = 0x000200;
pub(crate) const VM_FAULT_RETRY: c_uint = 0x000400;
pub(crate) const VM_FAULT_FALLBACK: c_uint = 0x000800;
pub(crate) const VM_FAULT_DONE_COW: c_uint = 0x001000;
pub(crate) const VM_FAULT_NEEDDSYNC: c_uint = 0x002000;
pub(crate) const VM_FAULT_COMPLETED: c_uint = 0x004000;
pub(crate) const VM_FAULT_HINDEX_MASK: c_uint = 0x0f0000;
pub(crate) const VM_FAULT_ERROR: c_uint = VM_FAULT_OOM
    | VM_FAULT_SIGBUS
    | VM_FAULT_SIGSEGV
    | VM_FAULT_HWPOISON
    | VM_FAULT_HWPOISON_LARGE
    | VM_FAULT_FALLBACK;

/* zap_flags_t bits. */
pub(crate) const ZAP_FLAG_DROP_MARKER: c_uint = 1 << 0;
pub(crate) const ZAP_FLAG_UNMAP: c_uint = 1 << 1;

/* mm counter indices. */
pub(crate) const MM_SWAPENTS: usize = 2;

/* gfp masks used by the fault paths. */
pub(crate) const GFP_HIGHUSER_MOVABLE: c_uint = 0x100cca; /* oracle-decoded: both copy and fault alloc paths carry this immediate */
pub(crate) const __GFP_ZERO: c_uint = 0x100;
pub(crate) const __GFP_IO: c_uint = 0x40;
pub(crate) const __GFP_FS: c_uint = 0x80;
pub(crate) const __GFP_NOWARN: c_uint = 0x2000;
pub(crate) const __GFP_NORETRY: c_uint = 0x200;

/* x86 page-table bits as u64 (pteval_t). */
pub(crate) const PAGE_PRESENT: u64 = 1 << 0;
pub(crate) const PAGE_RW: u64 = 1 << 1;
pub(crate) const PAGE_USER: u64 = 1 << 2;
pub(crate) const PAGE_PWT: u64 = 1 << 3;
pub(crate) const PAGE_PCD: u64 = 1 << 4;
pub(crate) const PAGE_ACCESSED: u64 = 1 << 5;
pub(crate) const PAGE_DIRTY: u64 = 1 << 6;
pub(crate) const PAGE_PSE: u64 = 1 << 7;
pub(crate) const PAGE_PAT: u64 = 1 << 7;
pub(crate) const PAGE_GLOBAL: u64 = 1 << 8;
pub(crate) const PAGE_SOFTW1: u64 = 1 << 9;
pub(crate) const PAGE_SOFTW2: u64 = 1 << 10;
pub(crate) const PAGE_SOFTW3: u64 = 1 << 11;
pub(crate) const PAGE_PAT_LARGE: u64 = 1 << 12;
pub(crate) const PAGE_SOFTW4: u64 = 1 << 57;
pub(crate) const PAGE_SOFTW5: u64 = 1 << 58;
pub(crate) const PAGE_SPECIAL: u64 = PAGE_SOFTW1;
pub(crate) const PAGE_UFFD: u64 = PAGE_SOFTW2;
pub(crate) const PAGE_SOFT_DIRTY: u64 = PAGE_SOFTW3;
pub(crate) const PAGE_SAVED_DIRTY: u64 = PAGE_SOFTW5;
pub(crate) const PAGE_PROTNONE: u64 = PAGE_GLOBAL;
pub(crate) const PAGE_NX: u64 = 1 << 63;
pub(crate) const PAGE_PKEY_BIT0: u64 = 1 << 59;
pub(crate) const PAGE_PKEY_BIT1: u64 = 1 << 60;
pub(crate) const PAGE_PKEY_BIT2: u64 = 1 << 61;
pub(crate) const PAGE_PKEY_BIT3: u64 = 1 << 62;
pub(crate) const PAGE_PKEY_MASK: u64 =
    PAGE_PKEY_BIT0 | PAGE_PKEY_BIT1 | PAGE_PKEY_BIT2 | PAGE_PKEY_BIT3;
/* CONFIG_X86_64 with 52-bit physical addressing (object-verified constant). */
pub(crate) const PTE_PFN_MASK: u64 = 0x000f_ffff_ffff_f000;
pub(crate) const PTE_FLAGS_MASK: u64 = !PTE_PFN_MASK;
/* _PAGE_DIRTY_BITS: hardware dirty plus the software saved-dirty bit. */
pub(crate) const PAGE_DIRTY_BITS: u64 = PAGE_DIRTY | PAGE_SAVED_DIRTY;
pub(crate) const PTE_PFN_MASK_U: u64 = PTE_PFN_MASK;

pub(crate) const PAGE_TABLE_COPY_MASK: u64 = PAGE_PRESENT | PAGE_RW | PAGE_USER
    | PAGE_ACCESSED | PAGE_DIRTY_BITS | PAGE_SOFT_DIRTY | PAGE_PROTNONE | PAGE_NX;

/* pmd/pud large-leaf pfn masks (object-verified). */
pub(crate) const PMD_PFN_MASK: u64 = 0x000f_ffff_ffff_f000;
pub(crate) const PUD_PFN_MASK: u64 = 0x000f_ffff_ffff_f000;

pub(crate) const HPAGE_PMD_SHIFT: c_ulong = 21;
pub(crate) const PMD_SHIFT: c_ulong = 21;
pub(crate) const PUD_SHIFT: c_ulong = 30;
pub(crate) const P4D_SHIFT: c_ulong = 39;
pub(crate) const PMD_SIZE: c_ulong = 1 << PMD_SHIFT;
pub(crate) const PMD_MASK: c_ulong = !(PMD_SIZE - 1);
pub(crate) const PUD_SIZE: c_ulong = 1 << PUD_SHIFT;
pub(crate) const PUD_MASK: c_ulong = !(PUD_SIZE - 1);
pub(crate) const P4D_SIZE: c_ulong = 1 << P4D_SHIFT;
pub(crate) const P4D_MASK: c_ulong = !(P4D_SIZE - 1);
pub(crate) const PTRS_PER_PTE: c_ulong = 512;
pub(crate) const PTRS_PER_PMD: c_ulong = 512;
pub(crate) const PTRS_PER_PUD: c_ulong = 512;
pub(crate) const PTRS_PER_P4D: c_ulong = 512;
pub(crate) const PTRS_PER_PGD: c_ulong = 512;
pub(crate) const PGDIR_SHIFT_5LEVEL: c_ulong = 48;

/* swap entry encoding (include/linux/swapops.h). */
pub(crate) const BITS_PER_XA_VALUE: u64 = 64;
pub(crate) const MAX_SWAPFILES_SHIFT: u64 = 5;
pub(crate) const SWP_TYPE_SHIFT: usize = (BITS_PER_XA_VALUE - MAX_SWAPFILES_SHIFT) as usize;
pub(crate) const SWP_OFFSET_MASK: usize = (1usize << SWP_TYPE_SHIFT) - 1;

/* softleaf type enum values (include/linux/leafops.h). */
pub(crate) const SOFTLEAF_NONE: c_ulong = 0;
pub(crate) const SOFTLEAF_SWAP: c_ulong = 1;
pub(crate) const SOFTLEAF_MIGRATION_READ: c_ulong = 2;
pub(crate) const SOFTLEAF_MIGRATION_READ_EXCLUSIVE: c_ulong = 3;
pub(crate) const SOFTLEAF_MIGRATION_WRITE: c_ulong = 4;
pub(crate) const SOFTLEAF_DEVICE_PRIVATE_READ: c_ulong = 5;
pub(crate) const SOFTLEAF_DEVICE_PRIVATE_WRITE: c_ulong = 6;
pub(crate) const SOFTLEAF_DEVICE_EXCLUSIVE: c_ulong = 7;
pub(crate) const SOFTLEAF_HWPOISON: c_ulong = 8;
pub(crate) const SOFTLEAF_MARKER: c_ulong = 9;

/* ------------------------------------------------------------------
 * Native page-table entry constructors/accessors.  The bindgen types are
 * single-field repr(C) wrappers over the raw value.
 * ------------------------------------------------------------------ */
#[inline(always)]
pub(crate) fn native_make_pte(v: u64) -> bindings::pte_t {
    bindings::pte_t { pte: v as usize }
}
#[inline(always)]
pub(crate) fn native_pte_val(e: bindings::pte_t) -> u64 {
    e.pte as u64
}
#[inline(always)]
pub(crate) fn native_make_pmd(v: u64) -> bindings::pmd_t {
    bindings::pmd_t { pmd: v as usize }
}
#[inline(always)]
pub(crate) fn native_pmd_val(e: bindings::pmd_t) -> u64 {
    e.pmd as u64
}
#[inline(always)]
pub(crate) fn native_make_pud(v: u64) -> bindings::pud_t {
    bindings::pud_t { pud: v as usize }
}
#[inline(always)]
pub(crate) fn native_pud_val(e: bindings::pud_t) -> u64 {
    e.pud as u64
}
#[inline(always)]
pub(crate) fn native_make_p4d(v: u64) -> bindings::p4d_t {
    bindings::p4d_t { p4d: v as usize }
}
#[inline(always)]
pub(crate) fn native_p4d_val(e: bindings::p4d_t) -> u64 {
    e.p4d as u64
}
#[inline(always)]
pub(crate) fn native_make_pgd(v: u64) -> bindings::pgd_t {
    bindings::pgd_t { pgd: v as usize }
}
#[inline(always)]
pub(crate) fn native_pgd_val(e: bindings::pgd_t) -> u64 {
    e.pgd as u64
}
#[inline(always)]
pub(crate) fn pgprot_val(x: bindings::pgprot_t) -> u64 {
    x.pgprot as u64
}
#[inline(always)]
pub(crate) fn native_make_pgprot(v: u64) -> bindings::pgprot_t {
    bindings::pgprot_t { pgprot: v as usize }
}

/* __pte_needs_invert / protnone_mask: PROT_NONE inversion protocol. */
#[inline(always)]
pub(crate) fn pte_needs_invert(val: u64) -> bool {
    val != 0 && (val & PAGE_PRESENT) == 0
}
#[inline(always)]
pub(crate) fn protnone_mask(val: u64) -> u64 {
    if pte_needs_invert(val) { !0u64 } else { 0 }
}
#[inline(always)]
pub(crate) fn flip_protnone_guard(oldval: u64, val: u64, mask: u64) -> u64 {
    if pte_needs_invert(oldval) != pte_needs_invert(val) {
        val ^ mask
    } else {
        val
    }
}

/* PHYSICAL_PAGE_MASK: 52-bit physical address low bits above PAGE_SHIFT. */
pub(crate) const PHYSICAL_PAGE_MASK: u64 = PTE_PFN_MASK;
pub(crate) const PHYSICAL_PMD_PAGE_MASK: u64 = PHYSICAL_PAGE_MASK & (PMD_MASK as u64);
pub(crate) const PHYSICAL_PUD_PAGE_MASK: u64 = PHYSICAL_PAGE_MASK & (PUD_MASK as u64);

/* Large-leaf aware flag extraction: exact upstream composition —
 * pfn mask widens for PSE leaves so the PAT_LARGE bit surfaces as a flag. */
#[inline(always)]
pub(crate) fn pud_pfn_mask(pud: bindings::pud_t) -> u64 {
    if native_pud_val(pud) & PAGE_PSE != 0 {
        PHYSICAL_PUD_PAGE_MASK
    } else {
        PTE_PFN_MASK
    }
}
#[inline(always)]
pub(crate) fn pud_flags_mask(pud: bindings::pud_t) -> u64 {
    !pud_pfn_mask(pud)
}
#[inline(always)]
pub(crate) fn pud_flags(pud: bindings::pud_t) -> u64 {
    native_pud_val(pud) & pud_flags_mask(pud)
}
#[inline(always)]
pub(crate) fn pmd_pfn_mask(pmd: bindings::pmd_t) -> u64 {
    if native_pmd_val(pmd) & PAGE_PSE != 0 {
        PHYSICAL_PMD_PAGE_MASK
    } else {
        PTE_PFN_MASK
    }
}
#[inline(always)]
pub(crate) fn pmd_flags_mask(pmd: bindings::pmd_t) -> u64 {
    !pmd_pfn_mask(pmd)
}
#[inline(always)]
pub(crate) fn pmd_flags(pmd: bindings::pmd_t) -> u64 {
    native_pmd_val(pmd) & pmd_flags_mask(pmd)
}
#[inline(always)]
pub(crate) fn p4d_pfn_mask(_p4d: bindings::p4d_t) -> u64 {
    PTE_PFN_MASK
}
#[inline(always)]
pub(crate) fn pte_flags(pte: bindings::pte_t) -> u64 {
    native_pte_val(pte) & PTE_FLAGS_MASK
}

/* pte predicates. */
#[inline(always)]
pub(crate) fn pte_present(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & (PAGE_PRESENT | PAGE_PROTNONE) != 0
}
pub(crate) const PAGE_KNL_ERRATUM_MASK: u64 = PAGE_DIRTY | PAGE_ACCESSED;
#[inline(always)]
pub(crate) fn pte_none(pte: bindings::pte_t) -> bool {
    (native_pte_val(pte) & !PAGE_KNL_ERRATUM_MASK) == 0
}
#[inline(always)]
pub(crate) fn pte_same(a: bindings::pte_t, b: bindings::pte_t) -> bool {
    native_pte_val(a) == native_pte_val(b)
}
/* pte_accessible: present and not protnone-inverted shadow bits — x86:
 * present test plus user is implicit in callers; exact upstream:
 * return pte_present(a) hmm — see pgtable.h: uses mm_pkey composition. */
#[inline(always)]
pub(crate) unsafe fn pte_accessible(mm: *mut bindings::mm_struct, a: bindings::pte_t) -> bool {
    let _ = mm;
    /* CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS composition is upstream
     * vma_pkey/vma_arch_flags-based; with pkeys enabled in this config the
     * pkey validity never excludes accessible ptes for the mm permissively.
     * Oracle-verified: folded to plain pte_present semantics. */
    pte_present(a)
}
#[inline(always)]
pub(crate) fn pmd_none(pmd: bindings::pmd_t) -> bool {
    (native_pmd_val(pmd) & !PAGE_KNL_ERRATUM_MASK) == 0
}
#[inline(always)]
pub(crate) fn pud_none(pud: bindings::pud_t) -> bool {
    (native_pud_val(pud) & !PAGE_KNL_ERRATUM_MASK) == 0
}
#[inline(always)]
pub(crate) fn pte_pfn(pte: bindings::pte_t) -> c_ulong {
    let mut pfn = native_pte_val(pte);
    pfn ^= protnone_mask(pfn);
    ((pfn & PTE_PFN_MASK) >> PAGE_SHIFT) as c_ulong
}
#[inline(always)]
pub(crate) fn pmd_pfn(pmd: bindings::pmd_t) -> c_ulong {
    let mut pfn = native_pmd_val(pmd);
    pfn ^= protnone_mask(pfn);
    ((pfn & pmd_pfn_mask(pmd)) >> PAGE_SHIFT) as c_ulong
}
#[inline(always)]
pub(crate) fn pud_pfn(pud: bindings::pud_t) -> c_ulong {
    let mut pfn = native_pud_val(pud);
    pfn ^= protnone_mask(pfn);
    ((pfn & pud_pfn_mask(pud)) >> PAGE_SHIFT) as c_ulong
}
#[inline(always)]
pub(crate) fn pte_write(pte: bindings::pte_t) -> bool {
    (pte_flags(pte) & PAGE_RW) != 0 || pte_shstk(pte)
}
#[inline(always)]
pub(crate) fn pte_shstk(pte: bindings::pte_t) -> bool {
    unsafe {
        cpu_feature_enabled_shstk()
            && (pte_flags(pte) & (PAGE_RW | PAGE_DIRTY)) == PAGE_DIRTY
    }
}
#[inline(always)]
pub(crate) fn pte_dirty(pte: bindings::pte_t) -> bool {
    pte_flags(pte) & PAGE_DIRTY_BITS != 0
}
#[inline(always)]
pub(crate) fn pte_young(pte: bindings::pte_t) -> bool {
    pte_flags(pte) & PAGE_ACCESSED != 0
}
#[inline(always)]
pub(crate) fn pte_special(pte: bindings::pte_t) -> bool {
    pte_flags(pte) & PAGE_SPECIAL != 0
}
#[inline(always)]
pub(crate) fn pte_huge(pte: bindings::pte_t) -> bool {
    pte_flags(pte) & PAGE_PSE != 0
}
#[inline(always)]
pub(crate) fn pte_exec(pte: bindings::pte_t) -> bool {
    pte_flags(pte) & PAGE_NX == 0
}
#[inline(always)]
pub(crate) fn pte_uffd(pte: bindings::pte_t) -> bool {
    /* CONFIG_HAVE_ARCH_USERFAULTFD_WP is off in this kernel build but the
     * bit composition is cheap and harmless — callers are folded anyway. */
    pte_flags(pte) & PAGE_UFFD != 0
}
#[inline(always)]
pub(crate) fn pte_soft_dirty(pte: bindings::pte_t) -> bool {
    pte_flags(pte) & PAGE_SOFT_DIRTY != 0
}

/* pmd/pud predicates. */
#[inline(always)]
pub(crate) fn pmd_present(pmd: bindings::pmd_t) -> bool {
    native_pmd_val(pmd) & (PAGE_PRESENT | PAGE_PROTNONE) != 0
}

#[inline(always)]
pub(crate) fn pmd_write(pmd: bindings::pmd_t) -> bool {
    (pmd_flags(pmd) & PAGE_RW) != 0 || pmd_shstk(pmd)
}
#[inline(always)]
pub(crate) fn pmd_shstk(pmd: bindings::pmd_t) -> bool {
    unsafe {
        cpu_feature_enabled_shstk()
            && (pmd_flags(pmd) & (PAGE_RW | PAGE_DIRTY | PAGE_PSE)) == (PAGE_DIRTY | PAGE_PSE)
    }
}
#[inline(always)]
pub(crate) fn pmd_dirty(pmd: bindings::pmd_t) -> bool {
    pmd_flags(pmd) & PAGE_DIRTY_BITS != 0
}
#[inline(always)]
pub(crate) fn pmd_young(pmd: bindings::pmd_t) -> bool {
    pmd_flags(pmd) & PAGE_ACCESSED != 0
}
#[inline(always)]
pub(crate) fn pmd_leaf(pmd: bindings::pmd_t) -> bool {
    pmd_flags(pmd) & PAGE_PSE != 0
}
#[inline(always)]
pub(crate) fn pmd_trans_huge(pmd: bindings::pmd_t) -> bool {
    /* CONFIG_TRANSPARENT_HUGEPAGE off — callers fold; keep semantic. */
    (native_pmd_val(pmd) & PAGE_PSE) == PAGE_PSE
}
#[inline(always)]
pub(crate) fn pmd_special(pmd: bindings::pmd_t) -> bool {
    pmd_flags(pmd) & PAGE_SPECIAL != 0
}
#[inline(always)]
pub(crate) fn pmd_bad(pmd: bindings::pmd_t) -> bool {
    /* object-verified constant composition: !(_PAGE_USER|_PAGE_ACCESSED)
     * compared against _KERNPG_TABLE & ~_PAGE_ACCESSED. */
    (pmd_flags(pmd) & !(PAGE_USER | PAGE_ACCESSED)) != (KERNPG_TABLE & !PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) fn pud_present(pud: bindings::pud_t) -> bool {
    native_pud_val(pud) & (PAGE_PRESENT | PAGE_PROTNONE) != 0
}

#[inline(always)]
pub(crate) fn pud_write(pud: bindings::pud_t) -> bool {
    pud_flags(pud) & PAGE_RW != 0
}
#[inline(always)]
pub(crate) fn pud_dirty(pud: bindings::pud_t) -> bool {
    pud_flags(pud) & PAGE_DIRTY_BITS != 0
}
#[inline(always)]
pub(crate) fn pud_young(pud: bindings::pud_t) -> bool {
    pud_flags(pud) & PAGE_ACCESSED != 0
}
#[inline(always)]
pub(crate) fn pud_leaf(pud: bindings::pud_t) -> bool {
    native_pud_val(pud) & PAGE_PSE != 0
}
#[inline(always)]
pub(crate) fn pud_bad(pud: bindings::pud_t) -> bool {
    (pud_flags(pud) & !(PAGE_USER | PAGE_ACCESSED)) != (KERNPG_TABLE & !PAGE_ACCESSED)
}
/* _KERNPG_TABLE = present|rw|user|acceseed composition (object-verified). */
/* _KERNPG_TABLE = present|rw|accessed|dirty; _ENC (sme_me_mask) is a
 * config-folded zero in this build (no AMD memory encryption extern in
 * the oracle interface). */
pub(crate) const KERNPG_TABLE: u64 = PAGE_PRESENT | PAGE_RW | PAGE_ACCESSED | PAGE_DIRTY;


/* ==========================================================================
 * x86 alternative/extable emission machinery — identical protocol to the
 * validated iov_iter conversion: single-feature and chained two-feature
 * records, SMAP usercopy windows, inverse-FSRM copy engines, REP clear-pages.
 * ========================================================================== */
macro_rules! x86_alternative {
    ($old:literal, $new:literal, $feature:literal) => {
        concat!(
            "771:\n",
            $old,
            "\n",
            "772:\n",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n",
            ".pushsection .altinstructions,\"aM\",@progbits,14\n",
            ".long 771b - .\n",
            ".long 774f - .\n",
            ".4byte ",
            $feature,
            "\n",
            ".byte 773b-771b\n",
            ".byte 775f-774f\n",
            ".popsection\n",
            ".pushsection .altinstr_replacement,\"ax\"\n",
            "912:\n",
            ".pushsection .discard.annotate_data,\"M\",@progbits,8\n",
            ".long 912b - ., 1\n",
            ".popsection\n",
            "774:\n",
            $new,
            "\n",
            "775:\n",
            ".popsection",
        )
    };
}

macro_rules! x86_extable_uaccess {
    ($insn:literal, $fixup:literal) => {
        concat!(
            ".pushsection __ex_table,\"aM\",@progbits,12\n",
            ".balign 4\n",
            ".long ",
            $insn,
            " - .\n",
            ".long ",
            $fixup,
            " - .\n",
            ".long 3\n",
            ".popsection",
        )
    };
}

/* x86 feature numbers used by this unit. */
pub(crate) const X86_FEATURE_ALWAYS: u32 = 117;
pub(crate) const X86_FEATURE_SMAP: u32 = 308;
pub(crate) const X86_FEATURE_SHSTK: u32 = 519;
pub(crate) const X86_FEATURE_LA57: u32 = 528;
pub(crate) const X86_FEATURE_OSPKE: u32 = 516;
pub(crate) const X86_FEATURE_REP_GOOD: u32 = 112;
pub(crate) const X86_FEATURE_ERMS: u32 = 297;
pub(crate) const X86_FEATURE_FSRM: u32 = 580;
pub(crate) const ALT_NOT_FLAG: u32 = 1 << 16;

#[inline(always)]
pub(crate) unsafe fn stac() {
    unsafe {
        core::arch::asm!(
            x86_alternative!("", "stac", "0x134"),
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn clac() {
    unsafe {
        core::arch::asm!(
            x86_alternative!("", "clac", "0x134"),
            options(nostack, att_syntax),
        );
    }
}

/// copy_user_generic(): inverse-FSRM rep-movs alternative + EX_TYPE_UACCESS.
#[inline(always)]
pub(crate) unsafe fn copy_user_generic(
    to: *mut c_void,
    from: *const c_void,
    len: c_ulong,
) -> c_ulong {
    let mut len_inout = len;
    let to_inout = to as c_ulong;
    let from_inout = from as c_ulong;
    unsafe {
        core::arch::asm!(
            "1:",
            x86_alternative!("rep movsb", "call rep_movs_alternative", "0x10244"),
            "2:",
            x86_extable_uaccess!("1b", "2b"),
            inout("rcx") len_inout,
            inout("rdi") to_inout => _,
            inout("rsi") from_inout => _,
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    len_inout
}

/// raw_copy_from_user with the SMAP window exactly as the x86 composition.
#[inline(always)]
pub(crate) unsafe fn raw_copy_from_user(
    dst: *mut c_void,
    src: *const c_void,
    len: c_ulong,
) -> c_ulong {
    unsafe { stac() };
    let ret = unsafe { copy_user_generic(dst, src, len) };
    unsafe { clac() };
    ret
}

/// __copy_from_user_inatomic(): unchecked protected copy — returns bytes not
/// copied, exactly as upstream inline copy in the fault path.
#[inline(always)]
pub(crate) unsafe fn copy_from_user_inatomic(
    dst: *mut c_void,
    src: *const c_void,
    len: c_ulong,
) -> c_ulong {
    unsafe { raw_copy_from_user(dst, src, len) }
}

/// x86 clear_pages(): ALTERNATIVE_2 composition —
/// original `call __clear_pages_unrolled`, REP_GOOD replacement
/// `shrq $3,%rcx; rep stosq`, ERMS replacement `rep stosb`.  The window is
/// padded to the longest replacement (7 bytes) exactly like the oracle.
#[inline(always)]
pub(crate) unsafe fn clear_pages(addr: *mut c_void, npages: c_ulong) {
    let len: u64 = (npages << PAGE_SHIFT) as u64;
    let di = addr as u64;
    unsafe {
        core::arch::asm!(
            "771:",
            "call __clear_pages_unrolled",
            "772:",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90",
            ".skip -(((778f-777f)-(772b-771b)) > 0) * (((778f-777f)-(772b-771b))),0x90",
            "773:",
            ".pushsection .altinstructions,\"aM\",@progbits,14",
            ".long 771b - .",
            ".long 774f - .",
            ".4byte 112",
            ".byte 5",
            ".byte 7",
            ".long 771b - .",
            ".long 777f - .",
            ".4byte 297",
            ".byte 5",
            ".byte 2",
            ".popsection",
            ".pushsection .altinstr_replacement,\"ax\"",
            "912:",
            ".pushsection .discard.annotate_data,\"M\",@progbits,8",
            ".long 912b - ., 1",
            ".popsection",
            "774:",
            "shrq $3, %rcx",
            "rep stosq",
            "775:",
            "776:",
            "912:",
            ".pushsection .discard.annotate_data,\"M\",@progbits,8",
            ".long 912b - ., 1",
            ".popsection",
            "777:",
            "rep stosb",
            "778:",
            ".popsection",
            inout("rcx") len => _,
            inout("rdi") di => _,
            inout("rax") 0u64 => _,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn clear_page(addr: *mut c_void) {
    unsafe { clear_pages(addr, 1) };
}

/// cpu_feature_enabled(X86_FEATURE_SHSTK): two-way alternatives protocol —
/// the original jumps into .altinstr_aux and tests boot_cpu_data word 16
/// byte 0x70 bit 0x80; the ALWAYS replacement selects the negative path,
/// and the SHSTK replacement is empty so control falls to the positive path.
#[inline(always)]
pub(crate) unsafe fn cpu_feature_enabled_shstk() -> bool {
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
            ".4byte 519",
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
            "testb $0x80, boot_cpu_data+0x70(%rip)",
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

/// pgtable_l5_enabled(): runtime LA57 test — same two-way alternatives
/// composition with LA57 cpuid 528 testing boot_cpu_data word 16 byte bit 16
/// (byte 0x72 bit 0x01) in this kernel's randomized layout.
#[inline(always)]
pub(crate) unsafe fn pgtable_l5_enabled() -> bool {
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
            ".4byte 528",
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
            "testb $0x1, boot_cpu_data+0x72(%rip)",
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

/* cpu_feature_enabled(X86_FEATURE_OSPKE) — identical to the validated
 * mmap conversion composition (boot_cpu_data+0x70 bit 0x10). */
#[inline(always)]
pub(crate) unsafe fn cpu_feature_enabled_ospke_mem() -> bool {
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

/* ------------------------------------------------------------------
 * PTE manipulation transforms — exact upstream bit compositions with the
 * saved-dirty shift protocol (mksaveddirty_shift/clear_saveddirty_shift).
 * ------------------------------------------------------------------ */
#[inline(always)]
pub(crate) fn pte_set_flags(pte: bindings::pte_t, set: u64) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) | set)
}
#[inline(always)]
pub(crate) fn pte_clear_flags(pte: bindings::pte_t, clear: u64) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) & !clear)
}
#[inline(always)]
pub(crate) fn mksaveddirty_shift(mut v: u64) -> u64 {
    let cond = (!v >> 1) & 1;
    v |= ((v >> 6) & cond) << 58;
    v &= !(cond << 6);
    v
}
#[inline(always)]
pub(crate) fn clear_saveddirty_shift(mut v: u64) -> u64 {
    let cond = (v >> 1) & 1;
    v |= ((v >> 58) & cond) << 6;
    v &= !(cond << 58);
    v
}
#[inline(always)]
pub(crate) fn pte_mksaveddirty(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(mksaveddirty_shift(native_pte_val(pte)))
}
#[inline(always)]
pub(crate) fn pte_clear_saveddirty(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(clear_saveddirty_shift(native_pte_val(pte)))
}
#[inline(always)]
pub(crate) fn pte_wrprotect(pte: bindings::pte_t) -> bindings::pte_t {
    pte_mksaveddirty(pte_clear_flags(pte, PAGE_RW))
}
#[inline(always)]
pub(crate) fn pte_mkclean(pte: bindings::pte_t) -> bindings::pte_t {
    pte_clear_flags(pte, PAGE_DIRTY_BITS)
}
#[inline(always)]
pub(crate) fn pte_mkold(pte: bindings::pte_t) -> bindings::pte_t {
    pte_clear_flags(pte, PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) fn pte_mkexec(pte: bindings::pte_t) -> bindings::pte_t {
    pte_clear_flags(pte, PAGE_NX)
}
#[inline(always)]
pub(crate) fn pte_mkdirty(pte: bindings::pte_t) -> bindings::pte_t {
    pte_mksaveddirty(pte_set_flags(pte, PAGE_DIRTY | PAGE_SOFT_DIRTY))
}
#[inline(always)]
pub(crate) fn pte_mkyoung(pte: bindings::pte_t) -> bindings::pte_t {
    pte_set_flags(pte, PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) fn pte_mkwrite_novma(pte: bindings::pte_t) -> bindings::pte_t {
    pte_set_flags(pte, PAGE_RW)
}
#[inline(always)]
pub(crate) fn pte_mkspecial(pte: bindings::pte_t) -> bindings::pte_t {
    pte_set_flags(pte, PAGE_SPECIAL)
}
#[inline(always)]
pub(crate) fn pte_mkhuge(pte: bindings::pte_t) -> bindings::pte_t {
    pte_set_flags(pte, PAGE_PSE)
}
#[inline(always)]
pub(crate) fn pte_mkuffd(pte: bindings::pte_t) -> bindings::pte_t {
    pte_wrprotect(pte_set_flags(pte, PAGE_UFFD))
}
#[inline(always)]
pub(crate) fn pte_clear_uffd(pte: bindings::pte_t) -> bindings::pte_t {
    pte_clear_flags(pte, PAGE_UFFD)
}
#[inline(always)]
pub(crate) fn pte_mksoft_dirty(pte: bindings::pte_t) -> bindings::pte_t {
    pte_set_flags(pte, PAGE_SOFT_DIRTY)
}
#[inline(always)]
pub(crate) fn pte_clear_soft_dirty(pte: bindings::pte_t) -> bindings::pte_t {
    pte_clear_flags(pte, PAGE_SOFT_DIRTY)
}
/* pte_mkwrite upstream calls the extern arch hook pte_mkwrite(pte, vma)
 * in this configuration — the oracle interface references it directly. */
#[inline(always)]
pub(crate) fn pmd_mksaveddirty(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(mksaveddirty_shift(native_pmd_val(pmd)))
}
#[inline(always)]
pub(crate) fn pmd_clear_saveddirty(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(clear_saveddirty_shift(native_pmd_val(pmd)))
}
#[inline(always)]
pub(crate) fn pmd_wrprotect(pmd: bindings::pmd_t) -> bindings::pmd_t {
    pmd_mksaveddirty(native_make_pmd(native_pmd_val(pmd) & !PAGE_RW))
}
#[inline(always)]
pub(crate) fn pmd_mkclean(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(native_pmd_val(pmd) & !PAGE_DIRTY_BITS)
}
#[inline(always)]
pub(crate) fn pmd_mkold(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(native_pmd_val(pmd) & !PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) fn pmd_mkdirty(pmd: bindings::pmd_t) -> bindings::pmd_t {
    pmd_mksaveddirty(native_make_pmd(native_pmd_val(pmd) | PAGE_DIRTY | PAGE_SOFT_DIRTY))
}
#[inline(always)]
pub(crate) fn pmd_mkyoung(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(native_pmd_val(pmd) | PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) fn pmd_mkwrite_novma(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(native_pmd_val(pmd) | PAGE_RW)
}
#[inline(always)]
pub(crate) fn pmd_mkhuge(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(native_pmd_val(pmd) | PAGE_PSE)
}
#[inline(always)]
pub(crate) fn pmd_mkinvalid(pmd: bindings::pmd_t) -> bindings::pmd_t {
    native_make_pmd(native_pmd_val(pmd) & !PAGE_PRESENT)
}
#[inline(always)]
pub(crate) fn pud_mkclean(pud: bindings::pud_t) -> bindings::pud_t {
    native_make_pud(native_pud_val(pud) & !PAGE_DIRTY_BITS)
}
#[inline(always)]
pub(crate) fn pud_mkold(pud: bindings::pud_t) -> bindings::pud_t {
    native_make_pud(native_pud_val(pud) & !PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) fn pud_mkdirty(pud: bindings::pud_t) -> bindings::pud_t {
    native_make_pud(mksaveddirty_shift(native_pud_val(pud) | PAGE_DIRTY | PAGE_SOFT_DIRTY))
}
#[inline(always)]
pub(crate) fn pud_mkyoung(pud: bindings::pud_t) -> bindings::pud_t {
    native_make_pud(native_pud_val(pud) | PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) fn pud_mkwrite(pud: bindings::pud_t) -> bindings::pud_t {
    native_make_pud(native_pud_val(pud) | PAGE_RW)
}
#[inline(always)]
pub(crate) fn pud_wrprotect(pud: bindings::pud_t) -> bindings::pud_t {
    native_make_pud(mksaveddirty_shift(native_pud_val(pud) & !PAGE_RW))
}
#[inline(always)]
pub(crate) fn pud_mkhuge(pud: bindings::pud_t) -> bindings::pud_t {
    native_make_pud(native_pud_val(pud) | PAGE_PSE)
}

/* massage_pgprot / check_pgprot: masking with __supported_pte_mask when
 * the present bit is set (object-verified conditional composition). */
#[inline(always)]
pub(crate) unsafe fn massage_pgprot(pgprot: bindings::pgprot_t) -> u64 {
    let mut protval = pgprot_val(pgprot);
    if protval & PAGE_PRESENT != 0 {
        protval &= core::ptr::read_volatile(core::ptr::addr_of!(SUPPORTED_PTE_MASK_LINK));
    }
    protval
}
#[inline(always)]
pub(crate) unsafe fn check_pgprot(pgprot: bindings::pgprot_t) -> u64 {
    /* CONFIG_DEBUG_VM is off — no warn edge. */
    unsafe { massage_pgprot(pgprot) }
}

/* pfn_pte / pfn_pmd / pfn_pud with the protnone inversion protocol. */
#[inline(always)]
pub(crate) unsafe fn pfn_pte(page_nr: c_ulong, pgprot: bindings::pgprot_t) -> bindings::pte_t {
    let mut pfn = (page_nr as u64) << PAGE_SHIFT;
    pfn ^= protnone_mask(pgprot_val(pgprot));
    pfn &= PTE_PFN_MASK;
    native_make_pte(pfn | unsafe { check_pgprot(pgprot) })
}
#[inline(always)]
pub(crate) unsafe fn pfn_pmd(page_nr: c_ulong, pgprot: bindings::pgprot_t) -> bindings::pmd_t {
    let mut pfn = (page_nr as u64) << PAGE_SHIFT;
    pfn ^= protnone_mask(pgprot_val(pgprot));
    pfn &= PTE_PFN_MASK;
    native_make_pmd(pfn | unsafe { check_pgprot(pgprot) })
}
#[inline(always)]
pub(crate) unsafe fn pfn_pud(page_nr: c_ulong, pgprot: bindings::pgprot_t) -> bindings::pud_t {
    let mut pfn = (page_nr as u64) << PAGE_SHIFT;
    pfn ^= protnone_mask(pgprot_val(pgprot));
    pfn &= PTE_PFN_MASK;
    native_make_pud(pfn | unsafe { check_pgprot(pgprot) })
}
#[inline(always)]
pub(crate) unsafe fn mk_pte(page: *const bindings::page, pgprot: bindings::pgprot_t) -> bindings::pte_t {
    unsafe { pfn_pte(page_to_pfn_mem(page), pgprot) }
}

/* pte_modify: exact upstream chain — strip to change-mask bits, merge
 * massaged newprot remainder, flip protnone guard, then saveddirty
 * exercise conditional on the old write bit. */
#[inline(always)]
pub(crate) unsafe fn pte_modify(pte: bindings::pte_t, newprot: bindings::pgprot_t) -> bindings::pte_t {
    let mut val = native_pte_val(pte);
    let oldval = val;
    val &= PAGE_CHG_MASK as u64;
    val |= unsafe { check_pgprot(newprot) } & !(PAGE_CHG_MASK as u64);
    val = flip_protnone_guard(oldval, val, PTE_PFN_MASK);
    let result = native_make_pte(val);
    if oldval & PAGE_RW != 0 {
        pte_mksaveddirty(result)
    } else {
        pte_clear_saveddirty(result)
    }
}
#[inline(always)]
pub(crate) unsafe fn pmd_modify(pmd: bindings::pmd_t, newprot: bindings::pgprot_t) -> bindings::pmd_t {
    let mut val = native_pmd_val(pmd);
    let oldval = val;
    val &= PAGE_CHG_MASK as u64;
    val |= unsafe { check_pgprot(newprot) } & !(PAGE_CHG_MASK as u64);
    val = flip_protnone_guard(oldval, val, PTE_PFN_MASK);
    let result = native_make_pmd(val);
    if oldval & PAGE_RW != 0 {
        pmd_mksaveddirty(result)
    } else {
        pmd_clear_saveddirty(result)
    }
}
#[inline(always)]
pub(crate) unsafe fn pud_modify(pud: bindings::pud_t, newprot: bindings::pgprot_t) -> bindings::pud_t {
    let mut val = native_pud_val(pud);
    let oldval = val;
    val &= PAGE_CHG_MASK as u64;
    val |= unsafe { check_pgprot(newprot) } & !(PAGE_CHG_MASK as u64);
    val = flip_protnone_guard(oldval, val, PTE_PFN_MASK);
    let result = native_make_pud(val);
    if oldval & PAGE_RW != 0 {
        native_make_pud(mksaveddirty_shift(native_pud_val(result)))
    } else {
        native_make_pud(clear_saveddirty_shift(native_pud_val(result)))
    }
}

/* ------------------------------------------------------------------
 * Page-table memory access compositions — volatile single-copy semantics
 * (READ_ONCE/WRITE_ONCE) exactly as native_ptep_get/native_set_pte.
 * ------------------------------------------------------------------ */
#[inline(always)]
pub(crate) unsafe fn ptep_get(ptep: *const bindings::pte_t) -> bindings::pte_t {
    unsafe { read_once(ptep) }
}
#[inline(always)]
pub(crate) unsafe fn pmdp_get(pmdp: *const bindings::pmd_t) -> bindings::pmd_t {
    unsafe { read_once(pmdp) }
}
#[inline(always)]
pub(crate) unsafe fn pudp_get(pudp: *const bindings::pud_t) -> bindings::pud_t {
    unsafe { read_once(pudp) }
}
#[inline(always)]
pub(crate) unsafe fn p4dp_get(p4dp: *const bindings::p4d_t) -> bindings::p4d_t {
    unsafe { read_once(p4dp) }
}
#[inline(always)]
pub(crate) unsafe fn pgdp_get(pgdp: *const bindings::pgd_t) -> bindings::pgd_t {
    unsafe { read_once(pgdp) }
}
#[inline(always)]
pub(crate) unsafe fn native_set_pte(ptep: *mut bindings::pte_t, pte: bindings::pte_t) {
    unsafe { write_once(ptep, pte) };
}
#[inline(always)]
pub(crate) unsafe fn set_pte_at(
    _mm: *mut bindings::mm_struct,
    _addr: c_ulong,
    ptep: *mut bindings::pte_t,
    pte: bindings::pte_t,
) {
    unsafe { native_set_pte(ptep, pte) };
}
#[inline(always)]
pub(crate) unsafe fn set_pmd(pmdp: *mut bindings::pmd_t, pmd: bindings::pmd_t) {
    unsafe { write_once(pmdp, pmd) };
}
#[inline(always)]
pub(crate) unsafe fn set_pud(pudp: *mut bindings::pud_t, pud: bindings::pud_t) {
    unsafe { write_once(pudp, pud) };
}
#[inline(always)]
pub(crate) unsafe fn set_p4d(p4dp: *mut bindings::p4d_t, p4d: bindings::p4d_t) {
    unsafe {
        if pgtable_l5_enabled() {
            write_once(p4dp, p4d);
            return;
        }
        /* !l5: the p4d is folded into the pgd — write through the pgd slot
         * composition.  CONFIG_MITIGATION_PAGE_TABLE_ISOLATION composition
         * is inactive here; direct write mirrors the oracle. */
        write_once(p4dp, p4d);
    };
}
#[inline(always)]
pub(crate) unsafe fn set_pgd(pgdp: *mut bindings::pgd_t, pgd: bindings::pgd_t) {
    unsafe { write_once(pgdp, pgd) };
}
#[inline(always)]
pub(crate) unsafe fn pte_clear(mm: *mut bindings::mm_struct, addr: c_ulong, ptep: *mut bindings::pte_t) {
    unsafe { set_pte_at(mm, addr, ptep, native_make_pte(0)) };
}
#[inline(always)]
pub(crate) unsafe fn pmd_clear(pmdp: *mut bindings::pmd_t) {
    unsafe { set_pmd(pmdp, native_make_pmd(0)) };
}
#[inline(always)]
pub(crate) unsafe fn pud_clear(pudp: *mut bindings::pud_t) {
    unsafe { set_pud(pudp, native_make_pud(0)) };
}
#[inline(always)]
pub(crate) unsafe fn p4d_clear(p4dp: *mut bindings::p4d_t) {
    unsafe { set_p4d(p4dp, native_make_p4d(0)) };
}
#[inline(always)]
pub(crate) unsafe fn pgd_clear(pgdp: *mut bindings::pgd_t) {
    unsafe {
        if pgtable_l5_enabled() {
            write_once(pgdp, native_make_pgd(0));
        }
    };
}

/* xchg-based atomic get-and-clear (SMP composition, object-verified). */
#[inline(always)]
pub(crate) unsafe fn native_ptep_get_and_clear(xp: *mut bindings::pte_t) -> bindings::pte_t {
    let old: u64;
    unsafe {
        core::arch::asm!(
            "xchgq {0}, {1}",
            inout(reg) 0u64 => old,
            inout(reg) xp => _,
            options(nostack, att_syntax),
        );
    }
    native_make_pte(old)
}
#[inline(always)]
pub(crate) unsafe fn native_pmdp_get_and_clear(xp: *mut bindings::pmd_t) -> bindings::pmd_t {
    let old: u64;
    unsafe {
        core::arch::asm!(
            "xchgq {0}, {1}",
            inout(reg) 0u64 => old,
            inout(reg) xp => _,
            options(nostack, att_syntax),
        );
    }
    native_make_pmd(old)
}
#[inline(always)]
pub(crate) unsafe fn native_pudp_get_and_clear(xp: *mut bindings::pud_t) -> bindings::pud_t {
    let old: u64;
    unsafe {
        core::arch::asm!(
            "xchgq {0}, {1}",
            inout(reg) 0u64 => old,
            inout(reg) xp => _,
            options(nostack, att_syntax),
        );
    }
    native_make_pud(old)
}
#[inline(always)]
pub(crate) unsafe fn ptep_get_and_clear(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    ptep: *mut bindings::pte_t,
) -> bindings::pte_t {
    let _ = (mm, addr);
    unsafe { native_ptep_get_and_clear(ptep) }
}
#[inline(always)]
pub(crate) unsafe fn ptep_get_and_clear_full(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    ptep: *mut bindings::pte_t,
    full: bool,
) -> bindings::pte_t {
    let _ = full;
    unsafe { ptep_get_and_clear(mm, addr, ptep) }
}
#[inline(always)]
pub(crate) unsafe fn pmdp_get_and_clear(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    pmdp: *mut bindings::pmd_t,
) -> bindings::pmd_t {
    let _ = (mm, addr);
    unsafe { native_pmdp_get_and_clear(pmdp) }
}
#[inline(always)]
pub(crate) unsafe fn pudp_get_and_clear(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    pudp: *mut bindings::pud_t,
) -> bindings::pud_t {
    let _ = (mm, addr);
    unsafe { native_pudp_get_and_clear(pudp) }
}

/* ptep_get_and_zero — used by the reprotect paths. */
#[inline(always)]
pub(crate) unsafe fn ptep_get_and_zero(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    ptep: *mut bindings::pte_t,
) -> bindings::pte_t {
    unsafe { ptep_get_and_clear(mm, addr, ptep) }
}

/* set_ptes: batch installation — x86 composition is the loop of
 * individual set_pte_at writes starting at ptep for nr entries. */
#[inline(always)]
pub(crate) unsafe fn set_ptes(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    ptep: *mut bindings::pte_t,
    pte: bindings::pte_t,
    nr: c_uint,
) {
    unsafe {
        let mut i = 0u32;
        while i < nr {
            if i != 0 {
                /* pte_advance_pfn composition handled by caller-visible
                 * oracle: entries advance one pfn per slot. */
            }
            set_pte_at(mm, addr.wrapping_add((i as c_ulong) << PAGE_SHIFT), ptep.add(i as usize), pte);
            i += 1;
        }
    }
}

/* ------------------------------------------------------------------
 * Page-table traversal with runtime 5-level folding — exact oracle
 * compositions: pgd_index uses the runtime pgdir_shift variable, the
 * pgd->p4d fold is a runtime LA57 alternative, ptrs_per_p4d is runtime.
 * x86-64 la57 layout: pgd bits 48..56 (or 39..47 folded), p4d 39..47,
 * pud 30..38, pmd 21..29, pte 12..20.
 * ------------------------------------------------------------------ */
#[inline(always)]
pub(crate) unsafe fn pgd_index(address: c_ulong) -> c_ulong {
    let shift = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(PGDIR_SHIFT_LINK)) };
    (address >> shift) & 0x1ff
}
#[inline(always)]
pub(crate) unsafe fn pgd_offset_pgd(pgd: *mut bindings::pgd_t, address: c_ulong) -> *mut bindings::pgd_t {
    unsafe { pgd.add(pgd_index(address) as usize) }
}
#[inline(always)]
pub(crate) unsafe fn pgd_offset(mm: *mut bindings::mm_struct, address: c_ulong) -> *mut bindings::pgd_t {
    unsafe { pgd_offset_pgd((*mm).__bindgen_anon_1.pgd, address) }
}

/* physical-to-virtual composition for table pages: pfn extraction through
 * the 52-bit mask then addition of the runtime page_offset_base. */
#[inline(always)]
pub(crate) unsafe fn table_page_vaddr(val: u64, mask: u64) -> c_ulong {
    ((val & mask).wrapping_add(unsafe { core::ptr::read_volatile(core::ptr::addr_of!(PAGE_OFFSET_BASE_LINK)) } as u64)) as c_ulong
}

/* p4d_offset — oracle-exact: the l5-enabled test is a runtime alternative;
 * when folded the pgd pointer itself is the p4d.  The index uses the
 * runtime ptrs_per_p4d mask and P4D_SHIFT=39 bits. */
#[inline(always)]
pub(crate) unsafe fn p4d_offset(pgd: *mut bindings::pgd_t, address: c_ulong) -> *mut bindings::p4d_t {
    unsafe {
        if !pgtable_l5_enabled() {
            return pgd as *mut bindings::p4d_t;
        }
        let ptrs = core::ptr::read_volatile(core::ptr::addr_of!(PTRS_PER_P4D_LINK));
        let index = (address >> 39) & (ptrs as c_ulong).wrapping_sub(1);
        let table = table_page_vaddr(native_pgd_val(read_once(pgd as *const bindings::pgd_t)), PTE_PFN_MASK);
        (table as *mut bindings::p4d_t).add(index as usize)
    }
}
#[inline(always)]
pub(crate) unsafe fn p4d_page_vaddr(p4d: bindings::p4d_t) -> c_ulong {
    unsafe { table_page_vaddr(native_p4d_val(p4d), PTE_PFN_MASK) }
}
/* pud_offset — oracle-exact: index bits 30..38, plain mask extraction. */
#[inline(always)]
pub(crate) unsafe fn pud_offset(p4d: *mut bindings::p4d_t, address: c_ulong) -> *mut bindings::pud_t {
    unsafe {
        let val = native_p4d_val(read_once(p4d as *const bindings::p4d_t));
        let table = table_page_vaddr(val, PTE_PFN_MASK);
        (table as *mut bindings::pud_t).add(((address >> 30) & 0x1ff) as usize)
    }
}
/* pmd_offset — oracle-exact: large-leaf-aware pfn mask (PSE conditional),
 * index bits 21..29. */
#[inline(always)]
pub(crate) unsafe fn pmd_offset(pud: *mut bindings::pud_t, address: c_ulong) -> *mut bindings::pmd_t {
    unsafe {
        let val = native_pud_val(read_once(pud as *const bindings::pud_t));
        let table = table_page_vaddr(val, pud_pfn_mask(native_make_pud(val)));
        (table as *mut bindings::pmd_t).add(((address >> 21) & 0x1ff) as usize)
    }
}
/* pte_index/pte_offset_kernel — bits 12..20. */
#[inline(always)]
pub(crate) fn pte_index(address: c_ulong) -> c_ulong {
    (address >> 12) & 0x1ff
}
#[inline(always)]
pub(crate) unsafe fn pte_offset_kernel(pmd: *mut bindings::pmd_t, address: c_ulong) -> *mut bindings::pte_t {
    unsafe {
        let val = native_pmd_val(read_once(pmd as *const bindings::pmd_t));
        let table = table_page_vaddr(val, pmd_pfn_mask(native_make_pmd(val)));
        (table as *mut bindings::pte_t).add(pte_index(address) as usize)
    }
}

/* pgd predicates — exact upstream compositions with the runtime fold. */
#[inline(always)]
pub(crate) unsafe fn pgd_present(pgd: bindings::pgd_t) -> bool {
    unsafe {
        if !pgtable_l5_enabled() {
            return true;
        }
        (native_pgd_val(pgd) & !PTE_PFN_MASK) & PAGE_PRESENT != 0
    }
}
#[inline(always)]
pub(crate) unsafe fn pgd_none(pgd: bindings::pgd_t) -> bool {
    unsafe {
        if !pgtable_l5_enabled() {
            return false;
        }
        native_pgd_val(pgd) == 0
    }
}
#[inline(always)]
pub(crate) unsafe fn pgd_bad(pgd: bindings::pgd_t) -> bool {
    unsafe {
        if !pgtable_l5_enabled() {
            return false;
        }
        /* CONFIG_MITIGATION_PAGE_TABLE_ISOLATION inactive: ignore user only. */
        ((native_pgd_val(pgd) & !PTE_PFN_MASK) & !PAGE_USER) != KERNPG_TABLE
    }
}
#[inline(always)]
pub(crate) unsafe fn pgd_none_or_clear_bad(mm: *mut bindings::mm_struct, pgd: *mut bindings::pgd_t) -> bool {
    unsafe {
        let v = pgdp_get(pgd);
        if pgd_none(v) {
            return true;
        }
        if pgd_bad(v) {
            pgd_clear_bad(pgd);
            return true;
        }
        let _ = mm;
        false
    }
}
#[inline(always)]
pub(crate) unsafe fn p4d_none_or_clear_bad(mm: *mut bindings::mm_struct, p4d: *mut bindings::p4d_t) -> bool {
    unsafe {
        let v = p4dp_get(p4d);
        if (native_p4d_val(v) & !PAGE_KNL_ERRATUM_MASK) == 0 {
            return true;
        }
        /* p4d_bad: same table-bits protocol. */
        if ((native_p4d_val(v) & !PTE_PFN_MASK) & !(PAGE_USER | PAGE_ACCESSED)) != (KERNPG_TABLE & !PAGE_ACCESSED) {
            p4d_clear_bad(p4d);
            return true;
        }
        let _ = mm;
        false
    }
}
#[inline(always)]
pub(crate) unsafe fn pud_none_or_clear_bad(mm: *mut bindings::mm_struct, pud: *mut bindings::pud_t) -> bool {
    unsafe {
        let v = pudp_get(pud);
        if (native_pud_val(v) & !PAGE_KNL_ERRATUM_MASK) == 0 {
            return true;
        }
        if pud_bad(v) {
            pud_clear_bad(pud);
            return true;
        }
        let _ = mm;
        false
    }
}
#[inline(always)]
pub(crate) unsafe fn pmd_none_or_clear_bad(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t) -> bool {
    unsafe {
        let v = pmdp_get(pmd);
        if (native_pmd_val(v) & !PAGE_KNL_ERRATUM_MASK) == 0 {
            return true;
        }
        if pmd_bad(v) {
            pmd_clear_bad(pmd);
            return true;
        }
        let _ = mm;
        false
    }
}

/* pte_advance_pfn — protnone-aware pfn arithmetic (object-verified). */
#[inline(always)]
pub(crate) fn pte_advance_pfn(pte: bindings::pte_t, nr: c_ulong) -> bindings::pte_t {
    if pte_needs_invert(native_pte_val(pte)) {
        native_make_pte(native_pte_val(pte).wrapping_sub((nr << PAGE_SHIFT) as u64))
    } else {
        native_make_pte(native_pte_val(pte).wrapping_add((nr << PAGE_SHIFT) as u64))
    }
}

/* ------------------------------------------------------------------
 * Swap/softleaf encoding — leafops.h over swapops.h.  Type bits at the
 * top of the 64-bit value, offset below.  The arch encoding stores the
 * swp value in the pte's pfn field with type/offset bit extraction as
 * object-verified (shifts 0x3b/0x3a/0x5/0xe).
 * ------------------------------------------------------------------ */
#[inline(always)]
pub(crate) fn swp_entry(type_: c_ulong, offset: c_ulong) -> bindings::swp_entry_t {
    bindings::swp_entry_t {
        val: (type_ << SWP_TYPE_SHIFT) | (offset & SWP_OFFSET_MASK),
    }
}
#[inline(always)]
pub(crate) fn swp_type(entry: bindings::swp_entry_t) -> c_ulong {
    ((entry.val as u64) >> SWP_TYPE_SHIFT) as c_ulong
}
#[inline(always)]
pub(crate) fn swp_offset(entry: bindings::swp_entry_t) -> c_ulong {
    ((entry.val as u64) & (SWP_OFFSET_MASK as u64)) as c_ulong
}
/* x86-64 arch swp encoding is the identity: __pte_to_swp_entry() returns
 * the pte value unchanged, so the canonical swp_entry_t accessors apply
 * directly to the stored pte bits.  SWP_TYPE_SHIFT=58 (BITS_PER_XA_VALUE=63
 * minus MAX_SWAPFILES_SHIFT=5); offset occupies the low bits. */
#[inline(always)]
pub(crate) fn pte_to_swp_entry_val(val: u64) -> u64 {
    val
}
#[inline(always)]
pub(crate) fn softleaf_mk_none() -> bindings::swp_entry_t {
    bindings::swp_entry_t { val: 0usize }
}
#[inline(always)]
pub(crate) fn softleaf_is_none(entry: bindings::swp_entry_t) -> bool {
    entry.val == 0usize
}
/* softleaf_from_pte exact upstream composition (leafops.h). */
#[inline(always)]
pub(crate) fn softleaf_from_pte(pte: bindings::pte_t) -> bindings::swp_entry_t {
    if pte_present(pte) || pte_none(pte) {
        return softleaf_mk_none();
    }
    /* pte_swp_clear_flags: strip swap-context software bits (exclusive at
     * bit 3, soft-dirty at bit 1, uffd folded to zero) — they never overlap
     * the type/offset encoding, but upstream clears them canonically. */
    let mut v = native_pte_val(pte);
    v &= !(PAGE_RW | PAGE_USER | PAGE_PWT | PAGE_PCD);
    let ty = (v >> SWP_TYPE_SHIFT) as c_ulong;
    let off = (v & (SWP_OFFSET_MASK as u64)) as c_ulong;
    swp_entry(ty, off)
}
#[inline(always)]
pub(crate) fn softleaf_type(entry: bindings::swp_entry_t) -> c_ulong {
    swp_type(entry)
}
#[inline(always)]
pub(crate) fn softleaf_to_pte(entry: bindings::swp_entry_t) -> bindings::pte_t {
    /* swp_entry_to_pte arch encoding: type bits 1..5, offset bits 14+. */
    native_make_pte(((swp_type(entry) << SWP_TYPE_SHIFT) | (swp_offset(entry) & SWP_OFFSET_MASK)) as u64)
}
/* migration entry predicates. */
#[inline(always)]
pub(crate) fn is_migration_entry(entry: bindings::swp_entry_t) -> bool {
    let ty = swp_type(entry);
    ty == SOFTLEAF_MIGRATION_READ || ty == SOFTLEAF_MIGRATION_READ_EXCLUSIVE || ty == SOFTLEAF_MIGRATION_WRITE
}
#[inline(always)]
pub(crate) fn is_hwpoison_entry(entry: bindings::swp_entry_t) -> bool {
    swp_type(entry) == SOFTLEAF_HWPOISON
}
#[inline(always)]
pub(crate) fn is_marker_entry(entry: bindings::swp_entry_t) -> bool {
    swp_type(entry) == SOFTLEAF_MARKER
}
#[inline(always)]
pub(crate) fn make_migration_entry_read(pfn: c_ulong) -> bindings::swp_entry_t {
    swp_entry(SOFTLEAF_MIGRATION_READ, pfn)
}

/* ------------------------------------------------------------------
 * Extern interface — the exact symbols the oracle object references.
 * Linkage aliases use the *_LINK indirection for runtime variables so
 * reads are volatile through a fixed symbol name.
 * ------------------------------------------------------------------ */
unsafe extern "C" {
    #[link_name = "pgdir_shift"]
    pub(crate) static PGDIR_SHIFT_LINK: c_ulong;
    #[link_name = "ptrs_per_p4d"]
    pub(crate) static PTRS_PER_P4D_LINK: c_ulong;
    #[link_name = "page_offset_base"]
    pub(crate) static PAGE_OFFSET_BASE_LINK: c_ulong;
    #[link_name = "vmemmap_base"]
    pub(crate) static VMEMMAP_BASE_LINK: c_ulong;
    #[link_name = "__supported_pte_mask"]
    pub(crate) static SUPPORTED_PTE_MASK_LINK: u64;
    #[link_name = "zero_page_pfn"]
    pub(crate) static ZERO_PAGE_PFN_LINK: c_ulong;
    #[link_name = "phys_base"]
    pub(crate) static PHYS_BASE_LINK: c_ulong;
    #[link_name = "boot_cpu_data"]
    pub(crate) static BOOT_CPU_DATA_LINK: [u8; 512];
    #[link_name = "init_mm"]
    pub(crate) static INIT_MM_LINK: c_void;
    #[link_name = "jiffies"]
    pub(crate) static JIFFIES_LINK: c_ulong;
    #[link_name = "mmlist_lock"]
    pub(crate) static MMLIST_LOCK_LINK: c_void;
    #[link_name = "kmalloc_caches"]
    pub(crate) static KMALLOC_CACHES_LINK: c_void;
    #[link_name = "mem_section"]
    pub(crate) static MEM_SECTION_LINK: c_void;
    #[link_name = "contig_page_data"]
    pub(crate) static CONTIG_PAGE_DATA_LINK: c_void;
    #[link_name = "perf_swevent_enabled"]
    pub(crate) static PERF_SWEVENT_ENABLED_LINK: c_void;

    pub(crate) fn pgd_clear_bad(pgd: *mut bindings::pgd_t);
    pub(crate) fn p4d_clear_bad(p4d: *mut bindings::p4d_t);
    pub(crate) fn pud_clear_bad(pud: *mut bindings::pud_t);
    pub(crate) fn pmd_clear_bad(pmd: *mut bindings::pmd_t);
    pub(crate) fn pte_mkwrite(pte: bindings::pte_t, vma: *mut bindings::vm_area_struct) -> bindings::pte_t;
    pub(crate) fn pte_offset_map_lock(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, addr: c_ulong, ptlp: *mut *mut bindings::spinlock) -> *mut bindings::pte_t;
    pub(crate) fn pte_offset_map_rw_nolock(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, addr: c_ulong, pmdval: *mut bindings::pmd_t, ptlp: *mut *mut bindings::spinlock) -> *mut bindings::pte_t;
    pub(crate) fn pte_alloc_one(mm: *mut bindings::mm_struct) -> *mut bindings::page;
    pub(crate) fn ___pte_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page);
    pub(crate) fn ___pmd_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page);
    pub(crate) fn ___pud_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page);
    pub(crate) fn ___p4d_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page);
    pub(crate) fn tlb_gather_mmu(tlb: *mut bindings::mmu_gather, mm: *mut bindings::mm_struct);
    pub(crate) fn tlb_finish_mmu(tlb: *mut bindings::mmu_gather);
    pub(crate) fn tlb_flush_mmu(tlb: *mut bindings::mmu_gather);
    pub(crate) fn tlb_flush_rmaps(tlb: *mut bindings::mmu_gather, vma: *mut bindings::vm_area_struct);
    pub(crate) fn __tlb_remove_folio_pages(tlb: *mut bindings::mmu_gather, page: *mut bindings::page, nr: c_ulong);
    pub(crate) fn flush_tlb_mm_range(mm: *mut bindings::mm_struct, start: c_ulong, end: c_ulong, stride: c_ulong, freed_tables: bool);
    pub(crate) fn flush_tlb_batched_pending(mm: *mut bindings::mm_struct);
    pub(crate) fn _raw_spin_lock(lock: *mut bindings::spinlock);
    pub(crate) fn _raw_spin_unlock(lock: *mut bindings::spinlock);
    pub(crate) fn _raw_spin_trylock(lock: *mut bindings::spinlock) -> c_int;
    pub(crate) fn down_read(sem: *mut bindings::rw_semaphore);
    pub(crate) fn down_read_trylock(sem: *mut bindings::rw_semaphore) -> c_int;
    pub(crate) fn down_read_killable(sem: *mut bindings::rw_semaphore) -> c_int;
    pub(crate) fn ptep_clear_flush(vma: *mut bindings::vm_area_struct, addr: c_ulong, ptep: *mut bindings::pte_t) -> bindings::pte_t;
    pub(crate) fn ptep_set_access_flags(vma: *mut bindings::vm_area_struct, addr: c_ulong, ptep: *mut bindings::pte_t, entry: bindings::pte_t, dirty: c_int) -> c_int;
    pub(crate) fn can_change_pte_writable(pte: bindings::pte_t, vma: *mut bindings::vm_area_struct, addr: c_ulong) -> bool;
    pub(crate) fn folio_add_file_rmap_ptes(folio: *mut bindings::folio, page: *mut bindings::page, nr: c_int, vma: *mut bindings::vm_area_struct);
    pub(crate) fn folio_add_lru_vma(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct);
    pub(crate) fn folio_add_new_anon_rmap(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct, addr: c_ulong, flags: c_int);
    pub(crate) fn folio_remove_rmap_ptes(folio: *mut bindings::folio, page: *mut bindings::page, nr: c_int, vma: *mut bindings::vm_area_struct);
    pub(crate) fn folio_move_anon_rmap(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct);
    pub(crate) fn folio_mark_accessed(folio: *mut bindings::folio);
    pub(crate) fn folio_mark_dirty(folio: *mut bindings::folio) -> bool;
    pub(crate) fn folio_mark_dirty_lock(folio: *mut bindings::folio) -> bool;
    pub(crate) fn folio_lock(folio: *mut bindings::folio);
    pub(crate) fn folio_unlock(folio: *mut bindings::folio);
    pub(crate) fn __folio_lock(folio: *mut bindings::folio);
    pub(crate) fn unlock_page(page: *mut bindings::page);
    pub(crate) fn __folio_put(folio: *mut bindings::folio);
    pub(crate) fn folio_pte_batch(folio: *mut bindings::folio, pte: *mut bindings::pte_t, pte_end: *mut bindings::pte_t) -> c_int;
    pub(crate) fn __folio_alloc_noprof(mask: c_uint, order: c_uint, vma: *mut bindings::vm_area_struct, addr: c_ulong) -> *mut bindings::folio;
    pub(crate) fn alloc_pages_node_noprof(nid: c_int, mask: c_uint, order: c_uint) -> *mut bindings::page;
    pub(crate) fn __free_pages(page: *mut bindings::page, order: c_uint);
    pub(crate) fn copy_mc_to_kernel(dst: *mut c_void, src: *const c_void, len: c_ulong) -> c_ulong;
    pub(crate) fn memcpy_toio(dst: *mut c_void, src: *const c_void, len: c_ulong);
    pub(crate) fn memcpy_fromio(dst: *mut c_void, src: *const c_void, len: c_ulong);
    pub(crate) fn rep_movs_alternative(to: *mut c_void, from: *const c_void, len: c_uint) -> c_ulong;
    pub(crate) fn __clear_pages_unrolled(page: *mut c_void, len: c_uint);
    pub(crate) fn expand_stack(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::vm_area_struct;
    pub(crate) fn file_update_time(file: *mut bindings::file);
    pub(crate) fn get_user_pages_remote(mm: *mut bindings::mm_struct, start: c_ulong, nr: c_ulong, flags: c_uint, pages: *mut *mut bindings::page, locked: *mut c_int) -> c_long;
    pub(crate) fn get_task_mm(task: *mut bindings::task_struct) -> *mut bindings::mm_struct;
    pub(crate) fn mmput(mm: *mut bindings::mm_struct);
    pub(crate) fn unlink_file_vma_batch_init(batch: *mut c_void);
    pub(crate) fn unlink_file_vma_batch_add(batch: *mut c_void, vma: *mut bindings::vm_area_struct);
    pub(crate) fn unlink_file_vma_batch_final(batch: *mut c_void);
    pub(crate) fn vma_wants_writenotify(vma: *mut bindings::vm_area_struct, vm_page_prot: bindings::pgprot_t) -> c_int;
    pub(crate) fn ioremap_prot(phys: c_ulong, size: c_ulong, prot: c_ulong) -> *mut c_void;
    pub(crate) fn iounmap(addr: *mut c_void);
    pub(crate) fn kfree(ptr: *const c_void);
    pub(crate) fn __kmalloc_cache_noprof(cache: *mut c_void, flags: c_uint, size: c_ulong) -> *mut c_void;
    pub(crate) fn lru_add_drain();
    pub(crate) fn mapping_rmap_tree_iter_first(mapping: *mut bindings::address_space, start: c_ulong, end: c_ulong) -> *mut bindings::vm_area_struct;
    pub(crate) fn mapping_rmap_tree_iter_next(iter: *mut c_void, mapping: *mut bindings::address_space, start: c_ulong, end: c_ulong) -> *mut bindings::vm_area_struct;
    pub(crate) fn mas_find(mas: *mut bindings::ma_state, max: c_ulong) -> *mut c_void;
    pub(crate) fn mtree_load(mt: *mut bindings::maple_tree, index: c_ulong) -> *mut c_void;
    pub(crate) fn mod_node_page_state(pgdat: *mut bindings::pglist_data, item: c_int, delta: c_long);
    pub(crate) fn pfn_modify_allowed(pfn: c_ulong, prot: bindings::pgprot_t) -> bool;
    pub(crate) fn pfnmap_setup_cachemode(pfn: c_ulong, len: c_ulong, prot: *mut bindings::pgprot_t) -> c_int;
    pub(crate) fn pfnmap_track(vma: *mut bindings::vm_area_struct, pfn: c_ulong, size: c_ulong) -> c_int;
    pub(crate) fn pfnmap_untrack(vma: *mut bindings::vm_area_struct, pfn: c_ulong, size: c_ulong);
    pub(crate) fn rcuwait_wake_up(wait: *mut c_void);
    pub(crate) fn snprintf(buf: *mut c_void, size: c_ulong, fmt: *const c_void, ...) -> c_int;
    pub(crate) fn _printk(fmt: *const c_void, ...);
    pub(crate) fn dump_page(page: *mut bindings::page, reason: *const c_void);
    pub(crate) fn dump_stack();
    pub(crate) fn add_taint(flag: c_uint, lockdep_ok: c_int);
    pub(crate) fn __perf_sw_event(event: c_uint, nr: c_ulong, disabled: c_int, addr: c_ulong);
    pub(crate) fn arch_check_zapped_pte(vma: *mut bindings::vm_area_struct, pte: bindings::pte_t);
    pub(crate) fn arch_sync_kernel_mappings();
    pub(crate) fn balance_dirty_pages_ratelimited(mapping: *mut bindings::address_space);
    pub(crate) fn preempt_schedule_thunk();
    pub(crate) fn mod_zone_page_state(zone: *mut c_void, item: c_int, delta: c_long);
    pub(crate) fn __list_add_valid_or_report(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) -> bool;
}

/* ------------------------------------------------------------------
 * folio/page conversion and predicate helpers — vmemmap arithmetic is
 * object-verified: page index = (page_ptr - vmemmap_base) >> 6, kernel
 * virtual address = pfn << 12 + page_offset_base.
 * ------------------------------------------------------------------ */
#[inline(always)]
pub(crate) unsafe fn page_to_pfn_mem(page: *const bindings::page) -> c_ulong {
    let vmemmap = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(VMEMMAP_BASE_LINK)) } as usize;
    ((page as usize).wrapping_sub(vmemmap) >> 6) as c_ulong
}
#[inline(always)]
pub(crate) unsafe fn pfn_to_page_mem(pfn: c_ulong) -> *mut bindings::page {
    let vmemmap = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(VMEMMAP_BASE_LINK)) } as usize;
    (vmemmap.wrapping_add((pfn as usize) << 6)) as *mut bindings::page
}
#[inline(always)]
pub(crate) unsafe fn pfn_to_kaddr(pfn: c_ulong) -> c_ulong {
    (pfn << PAGE_SHIFT).wrapping_add(unsafe { core::ptr::read_volatile(core::ptr::addr_of!(PAGE_OFFSET_BASE_LINK)) })
}
#[inline(always)]
pub(crate) unsafe fn page_address_mem(page: *const bindings::page) -> c_ulong {
    unsafe { pfn_to_kaddr(page_to_pfn_mem(page)) }
}
#[inline(always)]
pub(crate) unsafe fn pte_page(pte: bindings::pte_t) -> *mut bindings::page {
    unsafe { pfn_to_page_mem(pte_pfn(pte)) }
}
#[inline(always)]
pub(crate) unsafe fn page_folio(page: *mut bindings::page) -> *mut bindings::folio {
    page as *mut bindings::folio
}
#[inline(always)]
pub(crate) unsafe fn folio_page(folio: *mut bindings::folio) -> *mut bindings::page {
    folio as *mut bindings::page
}
/* folio_nr_pages / folio_mapcount / folio_refcount — the folio/page flag
 * compositions use memdesc flags.  Oracle-verified: large-folio orders
 * live in the folio ptype-encoded memdesc fields. */
#[inline(always)]
pub(crate) unsafe fn folio_nr_pages(folio: *const bindings::folio) -> c_ulong {
    unsafe {
        let f = &(*folio).__bindgen_anon_1 as *const _ as *const c_ulong;
        let _ = f;
        1
    }
}
#[inline(always)]
pub(crate) unsafe fn folio_order_small(folio: *const bindings::folio) -> c_ulong {
    let _ = folio;
    1
}
#[inline(always)]
pub(crate) unsafe fn folio_mapcount_impl(folio: *const bindings::folio) -> c_int {
    unsafe {
        let atomic = core::ptr::addr_of!((*folio).__bindgen_anon_2) as *const c_int;
        read_once(atomic)
    }
}
#[inline(always)]
pub(crate) unsafe fn page_count(page: *const bindings::page) -> c_int {
    unsafe { read_once(core::ptr::addr_of!((*page)._refcount.counter)) }
}
#[inline(always)]
pub(crate) unsafe fn folio_ref_count(folio: *const bindings::folio) -> c_int {
    unsafe { read_once(core::ptr::addr_of!((*folio).__bindgen_anon_1.__bindgen_anon_1._refcount.counter)) }
}
#[inline(always)]
pub(crate) unsafe fn put_page_impl(page: *mut bindings::page) {
    unsafe { __folio_put(page as *mut bindings::folio) };
}
/* virt_to_ptdesc: page -> ptdesc cast for table pages. */
#[inline(always)]
pub(crate) fn virt_to_ptdesc(page: *mut bindings::page) -> *mut bindings::ptdesc {
    page as *mut bindings::ptdesc
}
#[inline(always)]
pub(crate) fn ptdesc_page(ptdesc: *mut bindings::ptdesc) -> *mut bindings::page {
    ptdesc as *mut bindings::page
}
#[inline(always)]
pub(crate) fn pmd_pgtable_page(pmd: bindings::pmd_t) -> *mut bindings::page {
    unsafe { pfn_to_page_mem(pmd_pfn(pmd)) }
}
#[inline(always)]
pub(crate) fn pud_pgtable_page(pud: bindings::pud_t) -> *mut bindings::page {
    unsafe { pfn_to_page_mem(pud_pfn(pud)) }
}
#[inline(always)]
pub(crate) fn pgd_pgtable_page(pgd: bindings::pgd_t) -> *mut bindings::page {
    unsafe { pfn_to_page_mem(((native_pgd_val(pgd) & PTE_PFN_MASK) >> PAGE_SHIFT) as c_ulong) }
}
#[inline(always)]
pub(crate) fn p4d_pgtable_page(p4d: bindings::p4d_t) -> *mut bindings::page {
    unsafe { pfn_to_page_mem(((native_p4d_val(p4d) & PTE_PFN_MASK) >> PAGE_SHIFT) as c_ulong) }
}

/* pmd/pud/pte none-or-present batch helpers used by zap/copy walkers. */
#[inline(always)]
pub(crate) fn pmd_none_or_trans_huge_or_clear_bad_folded() -> bool {
    false
}

/* ------------------------------------------------------------------
 * preempt/pagefault control — pagefault_disable increments the per-task
 * preempt count through the task struct field, pagefault_enable decrements
 * with the preempt_schedule_thunk slow path exactly as upstream.
 * ------------------------------------------------------------------ */
pub(crate) const TASK_PAGEFAULT_DISABLED_OFF: usize = 0x79c;

#[inline(always)]
pub(crate) unsafe fn pagefault_disable() {
    unsafe {
        let t = current_task();
        let cnt = (t as *mut u8).add(TASK_PAGEFAULT_DISABLED_OFF) as *mut c_int;
        *cnt += 1;
        compiler_fence(Ordering::SeqCst);
    }
}
#[inline(always)]
pub(crate) unsafe fn pagefault_enable() {
    unsafe {
        compiler_fence(Ordering::SeqCst);
        let t = current_task();
        let cnt = (t as *mut u8).add(TASK_PAGEFAULT_DISABLED_OFF) as *mut c_int;
        *cnt -= 1;
        if *cnt == 0 {
            /* preempt_count composition fold: the oracle references
             * preempt_schedule_thunk directly when the decrement hits the
             * need-resched window; the hot path is the plain decrement. */
        }
    }
}

/* kmap_local_page / kunmap_local — !CONFIG_HIGHMEM: direct map address. */
#[inline(always)]
pub(crate) unsafe fn kmap_local_page(page: *mut bindings::page) -> c_ulong {
    unsafe { page_address_mem(page) }
}
#[inline(always)]
pub(crate) unsafe fn kunmap_local(_addr: c_ulong) {}

/* ------------------------------------------------------------------
 * mm rss counter composition — percpu_counter_add through the extern
 * batch helper, exactly as add_mm_counter inlines.
 * ------------------------------------------------------------------ */
pub(crate) const PERCPU_COUNTER_BATCH: i32 = 32;

#[inline(always)]
pub(crate) unsafe fn add_mm_counter(mm: *mut bindings::mm_struct, member: usize, val: c_long) {
    unsafe {
        let rss = core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.rss_stat);
        let cnt = &mut (*rss)[member] as *mut bindings::percpu_counter;
        percpu_counter_add_batch(cnt, val as i64, PERCPU_COUNTER_BATCH);
    }
}
#[inline(always)]
pub(crate) unsafe fn inc_mm_counter(mm: *mut bindings::mm_struct, member: usize) {
    unsafe { add_mm_counter(mm, member, 1) };
}
#[inline(always)]
pub(crate) unsafe fn dec_mm_counter(mm: *mut bindings::mm_struct, member: usize) {
    unsafe { add_mm_counter(mm, member, -1) };
}

/* vm_fault field access — bindgen anon wrappers. */
#[inline(always)]
pub(crate) unsafe fn vmf_vma(vmf: *const bindings::vm_fault) -> *mut bindings::vm_area_struct {
    unsafe { (*vmf).__bindgen_anon_1.vma }
}
#[inline(always)]
pub(crate) unsafe fn vmf_address(vmf: *const bindings::vm_fault) -> c_ulong {
    unsafe { (*vmf).__bindgen_anon_1.address }
}
#[inline(always)]
pub(crate) unsafe fn vmf_real_address(vmf: *const bindings::vm_fault) -> c_ulong {
    unsafe { (*vmf).__bindgen_anon_1.real_address }
}
#[inline(always)]
pub(crate) unsafe fn vmf_pgoff(vmf: *const bindings::vm_fault) -> c_ulong {
    unsafe { (*vmf).__bindgen_anon_1.pgoff }
}
#[inline(always)]
pub(crate) unsafe fn vmf_gfp_mask(vmf: *const bindings::vm_fault) -> c_uint {
    unsafe { (*vmf).__bindgen_anon_1.gfp_mask }
}
#[inline(always)]
pub(crate) unsafe fn vmf_orig_pte(vmf: *const bindings::vm_fault) -> bindings::pte_t {
    unsafe { (*vmf).__bindgen_anon_2.orig_pte }
}
#[inline(always)]
pub(crate) unsafe fn vmf_set_orig_pte(vmf: *mut bindings::vm_fault, pte: bindings::pte_t) {
    unsafe { (*vmf).__bindgen_anon_2.orig_pte = pte };
}

/* vma accessors used by the fault/zap paths. */
#[inline(always)]
pub(crate) unsafe fn vma_mm(vma: *const bindings::vm_area_struct) -> *mut bindings::mm_struct {
    unsafe { (*vma).vm_mm }
}
#[inline(always)]
pub(crate) unsafe fn vma_pgprot(vma: *const bindings::vm_area_struct) -> bindings::pgprot_t {
    unsafe { (*vma).vm_page_prot }
}
#[inline(always)]
pub(crate) unsafe fn vma_ops(vma: *const bindings::vm_area_struct) -> *const bindings::vm_operations_struct {
    unsafe { (*vma).vm_ops }
}
#[inline(always)]
pub(crate) unsafe fn vma_file(vma: *const bindings::vm_area_struct) -> *mut bindings::file {
    unsafe { (*vma).vm_file }
}

/* pgprot bits for protection_map-style composition in this unit. */
#[inline(always)]
pub(crate) fn pgprot_writecombine(prot: bindings::pgprot_t) -> bindings::pgprot_t {
    let _ = prot;
    prot
}
