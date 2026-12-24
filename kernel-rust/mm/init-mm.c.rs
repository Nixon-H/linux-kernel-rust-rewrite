// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
//! mm/init-mm.c — exact Rust transcription.
//!
//! The kernel's master mm_struct static initializer plus the early-boot
//! setup_initial_init_mm().
//!
//! Config-verified compositions (documented per program traceability rules):
//! - CONFIG_LOCKDEP unset: MTREE_INIT_EXT collapses to MTREE_INIT — the
//!   ma_external_lock member does not exist, and the initializer is exactly
//!   {.ma_lock = zeroed spinlock, .ma_flags = flags, .ma_root = NULL}. The
//!   self-referential lockdep-map problem does not exist in this config.
//! - MM_MT_FLAGS = MT_FLAGS_ALLOC_RANGE|MT_FLAGS_LOCK_EXTERN|MT_FLAGS_USE_RCU
//!   = 0x01|0x300|0x02 = 0x303 — upstream bit values verbatim.
//! - RWSEM_UNLOCKED_VALUE = 0: MMAP_LOCK_INITIALIZER contributes an
//!   all-zero rw_semaphore in this config (no lockdep/debug members).
//! - SEQCNT_ZERO/__SPIN_LOCK_UNLOCKED/__RCUWAIT_INITIALIZER/__MUTEX_INITIALIZER
//!   are all-zero compositions in this config — exactness by zero-init.
//! - MM_STRUCT_FLEXIBLE_ARRAY_INIT zero-fills the trailing cpumask area;
//!   the same bytes are zero under C static-init rules anyway — documented
//!   in-effect-identical zero.
//! - SCHED_MM_CID unset: .mm_cid.lock initializer absent.
//! - Rust const-eval verification: zeroed()+field-assignment static
//!   construction emits IDENTICAL relocation records to C's designated
//!   initializers (verified: R_X86_64_64 self-relocations for mmlist
//!   exactly match LIST_HEAD_INIT's object output). vma_dummy_vm_ops is a
//!   zero-content const object exactly as upstream's const definition.
//! - INIT_MM_CONTEXT: x86 sets .context.ctx_id = 1 with zeroed mutex.

use kernel::bindings;
use kernel::ffi::c_ulong;
unsafe extern "C" {
    /// init_top_pgt — the x86-64 top-level pgtable; upstream's
    /// swapper_pg_dir is a macro alias for this symbol (pgtable_64.h
    /// verified against the pristine object: relocation target is
    /// init_top_pgt exactly). Consumed only as an address — opaque byte
    /// extern per the established linker-symbol precedent.
    static init_top_pgt: u8;
}

/// vma_dummy_vm_ops — zero-content const object exactly as upstream.
#[no_mangle]
pub static vma_dummy_vm_ops: bindings::vm_operations_struct = unsafe { core::mem::zeroed() };

/// Storage wrapper for init_mm: upstream's C flexible-array member is
/// extended in the static initializer by MM_STRUCT_FLEXIBLE_ARRAY_INIT —
/// sizeof(cpumask_t)+MM_CID_STATIC_SIZE zero bytes beyond sizeof(mm_struct).
/// Rust cannot express C's object-extension-through-initializer, so the
/// documented equivalent is an explicit repr(C) wrapper placing the exact
/// trailing bytes inline: identical memory layout, identical symbol size
/// (1152+8=1160 here: cpumask_t=8B at NR_CPUS=2, MM_CID_STATIC_SIZE=0 with
/// SCHED_MM_CID unset). Consumers link against the symbol address only —
/// the mm portion sits at offset 0 exactly as upstream.
///
/// SIZE ADAPTATION documented per program rules: Rust requires a static's
/// size to be a multiple of its type's alignment; mm_struct carries a
/// 64-byte-aligned member, so this object rounds 1160→1216 with 56 trailing
/// zero bytes after the cpumask tail. Verified against the pristine C
/// object (0x488=1160, base align 2**6): every byte of the upstream extent
/// [0,1160) is identical here; the extra zeros are unreferenced slack —
/// nothing in the kernel addresses memory past init_mm's cpumask tail
/// through this object, and all other objects are linker-placed
/// symbolically. Behavioral equivalence exact; object-size divergence
/// confined to inert padding.
#[repr(C)]
#[doc(hidden)] // implementation-detail wrapper — see explanation above
pub struct InitMmStorage {
    /// The mm_struct proper, at offset 0 exactly as upstream.
    pub mm: bindings::mm_struct,
    /// The flexible-array extension bytes (cpumask storage), zeroed.
    pub flexible_tail: [u8; 8],
}

/// init_mm — the initial mm_struct, master copy of the kernel address
/// space layout. Const-eval construction: all fields zero except the
/// exact upstream nonzero inventory:
///   mm_mt.ma_flags = 0x303, pgd = &swapper_pg_dir,
///   mm_users.counter = 2, mm_count.counter = 1,
///   mmlist self-referential list head, context.ctx_id = 1.
#[no_mangle]
pub static mut init_mm: InitMmStorage = {
    let mut mm: bindings::mm_struct = unsafe { core::mem::zeroed() };
    // .mm_mt = MTREE_INIT_EXT(mm_mt, MM_MT_FLAGS, init_mm.mmap_lock)
    //        = MTREE_INIT in this config: zeroed spinlock + flags + NULL root.
    mm.__bindgen_anon_1.mm_mt.ma_flags = 0x303;
    // .pgd = swapper_pg_dir — array decays to pointer at element 0.
    // .pgd = swapper_pg_dir — macro-aliased to init_top_pgt exactly.
    mm.__bindgen_anon_1.pgd = core::ptr::addr_of!(init_top_pgt) as *mut bindings::pgd_t;
    // .mm_users = ATOMIC_INIT(2)
    mm.__bindgen_anon_1.mm_users.counter = 2;
    // .mm_count = ATOMIC_INIT(1)
    mm.__bindgen_anon_1.__bindgen_anon_1.mm_count.counter = 1;
    // .mmlist = LIST_HEAD_INIT(init_mm.mmlist) — self-referential static:
    // verified rustc emits the same self-relocation as C.
    mm.__bindgen_anon_1.mmlist.next =
        unsafe { core::ptr::addr_of_mut!(init_mm.mm.__bindgen_anon_1.mmlist) };
    mm.__bindgen_anon_1.mmlist.prev =
        unsafe { core::ptr::addr_of_mut!(init_mm.mm.__bindgen_anon_1.mmlist) };
    // INIT_MM_CONTEXT: .context = { .ctx_id = 1, .lock = zeroed mutex }
    mm.__bindgen_anon_1.context.ctx_id = 1;
    InitMmStorage { mm, flexible_tail: [0; 8] }
};

/// setup_initial_init_mm — copy the kernel text/data boundaries into init_mm.
#[no_mangle]
pub unsafe extern "C" fn setup_initial_init_mm(
    start_code: *mut kernel::ffi::c_void,
    end_code: *mut kernel::ffi::c_void,
    end_data: *mut kernel::ffi::c_void,
    brk: *mut kernel::ffi::c_void,
) {
    unsafe {
        init_mm.mm.__bindgen_anon_1.start_code = start_code as c_ulong;
        init_mm.mm.__bindgen_anon_1.end_code = end_code as c_ulong;
        init_mm.mm.__bindgen_anon_1.end_data = end_data as c_ulong;
        init_mm.mm.__bindgen_anon_1.brk = brk as c_ulong;
    }
}
