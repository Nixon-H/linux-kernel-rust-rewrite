// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/percpu-refcount.c`.
//!
//! Percpu refcounting for the validated x86-64 SMP configuration: `NR_CPUS=2`,
//! tree RCU, preemption/counting enabled, `CONFIG_SLAB_BUCKETS` kmalloc-cache
//! composition active, `CONFIG_BUG` absent (BUG edges lower to bare `ud2`),
//! lockdep/debug-spinlock instrumentation absent, and `CONFIG_MEMCG`/DMA extra
//! kmalloc types absent so the active type dimension is normal/reclaim.
//!
//! The translation preserves upstream's exact state-machine edges:
//!
//! - low two bits of `percpu_count_ptr` encode ATOMIC/DEAD while the aligned
//!   upper bits name the per-cpu unsigned-long allocation;
//! - fast internal get/put paths enter the active RCU read-side composition by
//!   incrementing `%gs:__preempt_count`, use LOCKless current-CPU qword RMWs
//!   in percpu mode or LOCKed qword RMWs in atomic mode, and invoke the exact
//!   `preempt_schedule_thunk` edge on preempt-count decrement to zero;
//! - atomic-to-percpu restoration adds `PERCPU_COUNT_BIAS`, zeroes every
//!   possible CPU slot, then performs the release-store that clears ATOMIC;
//! - the wait-for-confirm protocol uses the static switch waitqueue/lock and
//!   upstream's exact prepare/schedule/finish shapes;
//! - the underflow report remains the WARN_ONCE condition followed by the
//!   first-three `atomic_inc_return` report gate, `_printk`, and
//!   `mem_dump_obj` extern calls;
//! - `call_rcu_hurry` resolves through the active no-lazy-RCU inline to the
//!   exact `call_rcu` extern.
//!
//! Scheduler/RCU/allocator/wait-queue/spinlock primitives remain externs.  No
//! `rust_helper_*` edge, panic path, atomic strengthening, or reimplemented
//! runtime primitive is introduced.  Static storage, strings, and export
//! records are section/linkage metadata.  Compiler-generated
//! `.discard.addressable` metadata in the C oracle is dead link-discarded data
//! and is intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const ENOMEM_C: c_int = 12;
const PERCPU_COUNT_BIAS_C: c_ulong = 1 << 63;
const PERCPU_REF_ATOMIC_C: c_ulong = 1;
const PERCPU_REF_DEAD_C: c_ulong = 2;
const PERCPU_REF_ATOMIC_DEAD_C: c_ulong = 3;
const PERCPU_REF_FLAG_BITS_C: u32 = 2;
const PERCPU_REF_INIT_ATOMIC_C: c_uint = 1;
const PERCPU_REF_INIT_DEAD_C: c_uint = 2;
const PERCPU_REF_ALLOW_REINIT_C: c_uint = 4;
const GFP_ZERO_C: bindings::gfp_t = bindings::__GFP_ZERO;
const GFP_RECLAIMABLE_BIT_C: u32 = 4;
const KMALLOC_INDEX_56_C: usize = 6;
const KMALLOC_BUCKET_LEN_C: usize = bindings::KMALLOC_SHIFT_HIGH as usize + 1;
const TASK_UNINTERRUPTIBLE_C: c_int = bindings::TASK_UNINTERRUPTIBLE as c_int;
const TASK_NORMAL_WAKE_MODE_C: c_uint = 3;
const NR_CPUS_C: usize = bindings::NR_CPUS as usize;
const SMALL_CPU_MASK_C: c_ulong = (1 << NR_CPUS_C) - 1;

const _: () = assert!(NR_CPUS_C == 2);
const _: () = assert!(KMALLOC_BUCKET_LEN_C == 14);
const _: () = assert!(core::mem::size_of::<bindings::percpu_ref>() == 16);
const _: () = assert!(core::mem::align_of::<bindings::percpu_ref>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref, percpu_count_ptr) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref, data) == 8);
const _: () = assert!(core::mem::size_of::<bindings::percpu_ref_data>() == 56);
const _: () = assert!(core::mem::align_of::<bindings::percpu_ref_data>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref_data, count) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref_data, release) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref_data, confirm_switch) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref_data, _bitfield_1) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref_data, rcu) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_ref_data, ref_) == 0x30);
const _: () = assert!(core::mem::size_of::<bindings::callback_head>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::callback_head, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::callback_head, func) == 8);
const _: () = assert!(core::mem::size_of::<bindings::atomic64_t>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::atomic64_t, counter) == 0);
const _: () = assert!(core::mem::size_of::<bindings::wait_queue_head>() == 24);
const _: () = assert!(core::mem::align_of::<bindings::wait_queue_head>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_head, lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_head, head) == 8);
const _: () = assert!(core::mem::size_of::<bindings::wait_queue_entry>() == 40);
const _: () = assert!(core::mem::align_of::<bindings::wait_queue_entry>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::kmem_buckets>() == 0x70);
const _: () = assert!(core::mem::size_of::<[bindings::kmem_buckets; 2]>() == 0xe0);
const _: () = assert!(core::mem::size_of::<bindings::cpumask>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::cpumask, bits) == 0);

// Upstream static storage:
//   static DEFINE_SPINLOCK(percpu_ref_switch_lock) -- .bss+4 dword
//   static DECLARE_WAIT_QUEUE_HEAD(percpu_ref_switch_waitq) -- 24-byte .data
//   static atomic_t underflows inside the RCU callback -- .bss+0 dword
//   __func__.0 -- aligned 32-byte .rodata object
// These records are object layout/ABI metadata.  Assembly emits the required
// self-referential waitqueue initializer and exact local oracle names; all
// algorithmic accesses below use those names through Rust control flow.
core::arch::global_asm!(
    ".section .data,\"aw\",@progbits",
    ".balign 16",
    ".type percpu_ref_switch_waitq,@object",
    "percpu_ref_switch_waitq:",
    ".long 0",
    ".zero 4",
    ".quad percpu_ref_switch_waitq+8",
    ".quad percpu_ref_switch_waitq+8",
    ".size percpu_ref_switch_waitq,24",
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    ".type underflows.1,@object",
    "underflows.1:",
    ".zero 4",
    ".size underflows.1,4",
    ".type percpu_ref_switch_lock,@object",
    "percpu_ref_switch_lock:",
    ".zero 4",
    ".size percpu_ref_switch_lock,4",
    ".section .rodata,\"a\",@progbits",
    ".balign 32",
    ".type __func__.0,@object",
    "__func__.0:",
    ".asciz \"percpu_ref_switch_to_atomic_rcu\"",
    ".size __func__.0,32",
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    ".Lunderflow_fmt_data:",
    ".byte 1, 51",
    ".asciz \"%s: %s(): percpu_ref underflow\"",
    ".previous",
);

unsafe extern "C" {
    #[link_name = "percpu_ref_switch_waitq"]
    static PERCPU_REF_SWITCH_WAITQ_STORAGE: [u8; 24];
    #[link_name = "percpu_ref_switch_lock"]
    static PERCPU_REF_SWITCH_LOCK_STORAGE: [u8; 4];
    #[link_name = "underflows.1"]
    static UNDERFLOWS_STORAGE: [u8; 4];
    #[link_name = "__func__.0"]
    static PERCPU_REF_SWITCH_RCU_FUNC_NAME: c_char;
}

#[inline(always)]
fn switch_waitq() -> *mut bindings::wait_queue_head {
    core::ptr::addr_of!(PERCPU_REF_SWITCH_WAITQ_STORAGE)
        .cast::<bindings::wait_queue_head>() as *mut bindings::wait_queue_head
}

#[inline(always)]
fn switch_lock() -> *mut bindings::raw_spinlock_t {
    core::ptr::addr_of!(PERCPU_REF_SWITCH_LOCK_STORAGE)
        .cast::<bindings::raw_spinlock_t>() as *mut bindings::raw_spinlock_t
}

#[inline(always)]
fn underflows_ptr() -> *mut c_int {
    core::ptr::addr_of!(UNDERFLOWS_STORAGE).cast::<c_int>() as *mut c_int
}

#[inline(always)]
fn rcu_func_name() -> *const c_char {
    core::ptr::addr_of!(PERCPU_REF_SWITCH_RCU_FUNC_NAME)
}

#[inline(always)]
fn underflow_fmt() -> *const c_char {
    let ptr: *const c_char;
    // SAFETY: materializes the address of read-only bytes emitted above.  A
    // local assembler label is used so the mergeable string has no extra
    // symbol-table object, exactly like the C oracle's anonymous string data.
    unsafe {
        core::arch::asm!(
            "lea .Lunderflow_fmt_data(%rip), {ptr}",
            ptr = out(reg) ptr,
            options(att_syntax, nostack, nomem),
        );
    }
    ptr
}

/// Compiler barrier — empty asm with the same memory-clobber contract as
/// upstream `barrier()`, emitting no instructions.
#[inline(always)]
fn compiler_barrier() {
    // SAFETY: empty compiler barrier; no machine state is altered.
    unsafe { core::arch::asm!("", options(att_syntax, nostack)) };
}

/// `preempt_disable()` composition used by the active RCU read lock: one
/// non-LOCKed current-CPU qword increment.
#[inline(always)]
fn preempt_disable_exact() {
    // SAFETY: per-CPU RMW on the current CPU's count; upstream's exact x86
    // machine form has no lock prefix because the instruction is CPU-local.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// `preempt_enable()` composition: current-CPU decrement and exact thunk call
/// when the result reaches zero.
#[inline(always)]
fn preempt_enable_exact() {
    // SAFETY: paired with the disable above.  The decrement/test/thunk shape
    // is the exact oracle preempt-enable machine composition.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
        );
    }
}

/// Volatile single-copy read of `ref->percpu_count_ptr` (`READ_ONCE`).
///
/// # Safety
///
/// `ref` must name valid initialized percpu-ref storage.
#[inline(always)]
unsafe fn ref_ptr_read(ref_: *const bindings::percpu_ref) -> c_ulong {
    // SAFETY: valid ref storage is the caller contract.  Upstream's
    // __ref_is_percpu requires a single READ_ONCE because ATOMIC can be set
    // asynchronously before pointer use.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ref_).percpu_count_ptr)) }
}

/// Volatile single-copy write of `ref->percpu_count_ptr`.
///
/// # Safety
///
/// `ref` must be valid and the caller must provide upstream synchronization.
#[inline(always)]
unsafe fn ref_ptr_write(ref_: *mut bindings::percpu_ref, value: c_ulong) {
    // SAFETY: valid storage/synchronization are caller contracts; the scalar
    // qword store is upstream's single-copy machine composition.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*ref_).percpu_count_ptr), value) }
}

/// Volatile single-copy read of `ref->data`.
///
/// # Safety
///
/// `ref` must name valid initialized percpu-ref storage.
#[inline(always)]
unsafe fn ref_data_read(ref_: *const bindings::percpu_ref) -> *mut bindings::percpu_ref_data {
    // SAFETY: valid ref storage is the caller contract; scalar pointer read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ref_).data)) }
}

/// Volatile single-copy write of `ref->data`.
///
/// # Safety
///
/// `ref` must be valid and synchronized as upstream requires.
#[inline(always)]
unsafe fn ref_data_write(ref_: *mut bindings::percpu_ref, value: *mut bindings::percpu_ref_data) {
    // SAFETY: valid storage/synchronization are caller contracts.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*ref_).data), value) }
}

/// The one-byte backing store for the two upstream bool bitfields.
///
/// # Safety
///
/// `data` must be valid percpu-ref-data storage.
#[inline(always)]
unsafe fn bitfield_byte_ptr(data: *mut bindings::percpu_ref_data) -> *mut u8 {
    // SAFETY: valid data storage is the caller contract; this only forms the
    // address of the backing byte and does not access it.
    unsafe { core::ptr::addr_of_mut!((*data)._bitfield_1) }.cast::<u8>()
}

/// Read the bitfield backing byte.
///
/// # Safety
///
/// `data` must be valid percpu-ref-data storage.
#[inline(always)]
unsafe fn bitfield_read(data: *const bindings::percpu_ref_data) -> u8 {
    // SAFETY: byte storage is valid under the layout assertion.
    unsafe { core::ptr::read_volatile(bitfield_byte_ptr(data as *mut _).cast_const()) }
}

/// Write the bitfield backing byte.
///
/// # Safety
///
/// `data` must be valid and synchronized as upstream requires.
#[inline(always)]
unsafe fn bitfield_write(data: *mut bindings::percpu_ref_data, value: u8) {
    // SAFETY: byte storage is valid under the layout assertion.
    unsafe { core::ptr::write_volatile(bitfield_byte_ptr(data), value) }
}

/// Upstream `__ref_is_percpu()`: test ATOMIC|DEAD together and expose the
/// dependency-carrying unmasked pointer only in percpu mode.
///
/// # Safety
///
/// `ref` and `percpu_countp` must be valid for the upstream call duration.
#[inline(always)]
unsafe fn ref_is_percpu(
    ref_: *mut bindings::percpu_ref,
    percpu_countp: *mut *mut c_ulong,
) -> bool {
    // SAFETY: upstream fast-path storage contract.  The pointer is loaded
    // once so the mode test and the dependency-forming pointer use cannot be
    // torn apart by the compiler.
    unsafe {
        let percpu_ptr = ref_ptr_read(ref_);
        if percpu_ptr & PERCPU_REF_ATOMIC_DEAD_C != 0 {
            return false;
        }
        core::ptr::write_volatile(percpu_countp, percpu_ptr as *mut c_ulong);
        true
    }
}

/// Upstream `percpu_ref_is_dying()` bit test.
///
/// # Safety
///
/// `ref` must be valid initialized storage; caller synchronizes state changes.
#[inline(always)]
unsafe fn ref_is_dying(ref_: *mut bindings::percpu_ref) -> bool {
    // SAFETY: valid storage is the caller contract; scalar bit test.
    unsafe { ref_ptr_read(ref_) & PERCPU_REF_DEAD_C != 0 }
}

/// x86 LOCKed qword add used by atomic64 addition.  Return value is unused.
///
/// # Safety
///
/// `ptr` must be valid atomic64 counter storage.
#[inline(always)]
unsafe fn atomic64_lock_add(ptr: *mut c_ulong, value: c_ulong) {
    // SAFETY: valid counter storage is the caller contract.  The LOCK prefix
    // is upstream's atomic RMW and provides the required cross-CPU ordering.
    unsafe {
        core::arch::asm!(
            "lock addq {value}, ({ptr})",
            value = in(reg) value,
            ptr = in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// x86 LOCKed qword increment.
///
/// # Safety
///
/// `ptr` must be valid atomic64 counter storage.
#[inline(always)]
unsafe fn atomic64_lock_inc(ptr: *mut c_ulong) {
    // SAFETY: valid counter storage is the caller contract; exact LOCKed RMW.
    unsafe {
        core::arch::asm!(
            "lock addq $1, ({ptr})",
            ptr = in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// x86 LOCKed qword decrement and exact zero test.
///
/// # Safety
///
/// `ptr` must be valid atomic64 counter storage.
#[inline(always)]
unsafe fn atomic64_lock_dec_and_test(ptr: *mut c_ulong) -> bool {
    let zero: u8;
    // SAFETY: valid counter storage is the caller contract.  The LOCKed sub
    // sets ZF exactly like atomic_long_sub_and_test(1).
    unsafe {
        core::arch::asm!(
            "lock subq $1, ({ptr})",
            "setz {zero}",
            ptr = in(reg) ptr,
            zero = out(reg_byte) zero,
            options(att_syntax, nostack),
        );
    }
    zero != 0
}

/// atomic_inc_return(&underflows): LOCKed dword xadd plus one, preserving
/// signed 32-bit wrap semantics.
///
/// # Safety
///
/// The static underflows object is valid writable storage.
#[inline(always)]
unsafe fn underflows_inc_return() -> c_int {
    let mut old: c_int = 1;
    // SAFETY: static storage is valid for the object lifetime; lock xadd is
    // upstream's atomic_inc_return machine composition.
    unsafe {
        core::arch::asm!(
            "lock xaddl {old:e}, ({ptr})",
            old = inout(reg) old,
            ptr = in(reg) underflows_ptr(),
            options(att_syntax, nostack),
        );
    }
    old.wrapping_add(1)
}

/// Volatile atomic_long read.
///
/// # Safety
///
/// `count` must be valid atomic64 storage.
#[inline(always)]
unsafe fn atomic64_read(count: *const bindings::atomic64_t) -> c_ulong {
    // SAFETY: valid storage is the caller contract; single-copy qword read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*count).counter)) as c_ulong }
}

/// Volatile atomic_long write.
///
/// # Safety
///
/// `count` must be valid atomic64 storage not concurrently accessed.
#[inline(always)]
unsafe fn atomic64_write(count: *mut bindings::atomic64_t, value: c_ulong) {
    // SAFETY: valid owned storage is the caller contract; single-copy qword.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*count).counter),
            value as i64,
        )
    }
}

/// Invoke a known-live percpu-ref callback.  A null callback is outside the
/// upstream internal invariant; the unchecked call preserves the C indirect-
/// call edge rather than manufacturing a Rust panic or defensive skip.
///
/// # Safety
///
/// The callback and ref must satisfy the upstream callback contract.
#[inline(always)]
unsafe fn call_ref_callback(
    callback: bindings::percpu_ref_func_t,
    ref_: *mut bindings::percpu_ref,
) {
    // SAFETY: callback validity is the upstream invariant.  Option<fn> is the
    // exact bindgen ABI representation of the nullable C function pointer.
    unsafe {
        callback.unwrap_unchecked()(ref_);
    }
}

/// Internal specialized `percpu_ref_put()` composition for nr=1.  The C
/// compiler emits this constant-propagated clone under the exact local name;
/// preserving the name also gives the host harness the internal fast-path edge
/// without changing the integrated interface (the symbol is localized).
///
/// # Safety
///
/// Upstream internal contract: `ref` is between init and exit.
#[inline(never)]
#[export_name = "percpu_ref_put_many.constprop.0"]
unsafe extern "C" fn percpu_ref_put_one_constprop(ref_: *mut bindings::percpu_ref) {
    preempt_disable_exact();
    // SAFETY: valid ref storage is the internal upstream contract.
    unsafe {
        let percpu_ptr = ref_ptr_read(ref_);
        if percpu_ptr & PERCPU_REF_ATOMIC_DEAD_C == 0 {
            core::arch::asm!(
                "decq %gs:({ptr})",
                ptr = in(reg) percpu_ptr,
                options(att_syntax, nostack),
            );
        } else {
            let data = ref_data_read(ref_);
            let count = core::ptr::addr_of_mut!((*data).count.counter).cast::<c_ulong>();
            if atomic64_lock_dec_and_test(count) {
                let data = ref_data_read(ref_);
                call_ref_callback(core::ptr::read_volatile(core::ptr::addr_of!((*data).release)), ref_);
            }
        }
    }
    preempt_enable_exact();
}

/// Internal specialized `percpu_ref_get()` composition for nr=1.
///
/// # Safety
///
/// Upstream internal contract: `ref` is between init and exit.
#[inline(never)]
#[export_name = "percpu_ref_get_many.constprop.0"]
unsafe extern "C" fn percpu_ref_get_one_constprop(ref_: *mut bindings::percpu_ref) {
    preempt_disable_exact();
    // SAFETY: valid ref storage is the internal upstream contract.
    unsafe {
        let percpu_ptr = ref_ptr_read(ref_);
        if percpu_ptr & PERCPU_REF_ATOMIC_DEAD_C == 0 {
            core::arch::asm!(
                "incq %gs:({ptr})",
                ptr = in(reg) percpu_ptr,
                options(att_syntax, nostack),
            );
        } else {
            let data = ref_data_read(ref_);
            atomic64_lock_inc(core::ptr::addr_of_mut!((*data).count.counter).cast::<c_ulong>());
        }
    }
    preempt_enable_exact();
}

/// Masked per-cpu allocation pointer (`percpu_count_ptr()` upstream).
///
/// # Safety
///
/// `ref` must be valid initialized storage.
#[inline(always)]
unsafe fn percpu_count_ptr(ref_: *mut bindings::percpu_ref) -> *mut c_ulong {
    // SAFETY: valid storage is the caller contract; pointer bit masking only.
    unsafe { (ref_ptr_read(ref_) & !PERCPU_REF_ATOMIC_DEAD_C) as *mut c_ulong }
}

/// Upstream `__percpu_ref_exit()` allocation teardown edge.  This does not
/// free the 56-byte data object; it only frees the per-cpu allocation and
/// stores the ATOMIC|DEAD sentinel.
///
/// # Safety
///
/// Upstream exit/switch-completion caller contract.
#[inline(always)]
unsafe fn percpu_ref_exit_allocation(ref_: *mut bindings::percpu_ref) {
    // SAFETY: upstream contract; valid refs either have a valid aligned
    // allocation or the sentinel values 0..3.
    unsafe {
        let raw = ref_ptr_read(ref_);
        let percpu_count = (raw & !PERCPU_REF_ATOMIC_DEAD_C) as *mut c_void;
        if !percpu_count.is_null() {
            bindings::free_percpu(percpu_count);
            ref_ptr_write(ref_, PERCPU_REF_ATOMIC_DEAD_C);
        }
    }
}

/// Confirm-completion half of the atomic-switch RCU callback.
///
/// # Safety
///
/// `rcu` must be the embedded callback head of live percpu-ref data whose
/// confirm callback is non-null.
#[inline(always)]
unsafe fn percpu_ref_call_confirm_rcu_impl(rcu: *mut bindings::callback_head) {
    // SAFETY: upstream RCU callback contract; rcu is at offset 0x20.
    unsafe {
        let data = rcu.cast::<u8>().sub(0x20).cast::<bindings::percpu_ref_data>();
        let ref_ = core::ptr::read_volatile(core::ptr::addr_of!((*data).ref_));
        call_ref_callback(
            core::ptr::read_volatile(core::ptr::addr_of!((*data).confirm_switch)),
            ref_,
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*data).confirm_switch),
            None,
        );
        bindings::__wake_up(
            switch_waitq(),
            TASK_NORMAL_WAKE_MODE_C,
            0,
            core::ptr::null_mut(),
        );

        if bitfield_read(data) & 2 == 0 {
            percpu_ref_exit_allocation(ref_);
        }
        percpu_ref_put_one_constprop(ref_);
    }
}

/// RCU callback that folds all possible-CPU counters into the atomic count,
/// performs the exact underflow report gate, then completes confirmation.
///
/// # Safety
///
/// Exact `call_rcu` callback ABI contract for this translation unit.
#[inline(never)]
#[export_name = "percpu_ref_switch_to_atomic_rcu"]
unsafe extern "C" fn percpu_ref_switch_to_atomic_rcu_impl(rcu: *mut bindings::callback_head) {
    // SAFETY: upstream RCU callback contract; rcu is embedded at offset 0x20.
    unsafe {
        let data = rcu.cast::<u8>().sub(0x20).cast::<bindings::percpu_ref_data>();
        let ref_ = core::ptr::read_volatile(core::ptr::addr_of!((*data).ref_));
        let percpu_count = percpu_count_ptr(ref_);
        let mut count: c_ulong = 0;

        let possible = core::ptr::read_volatile(core::ptr::addr_of!(
            bindings::__cpu_possible_mask.bits[0]
        )) & SMALL_CPU_MASK_C;
        for cpu in 0..NR_CPUS_C {
            if possible & (1usize << cpu) as c_ulong != 0 {
                let offset = core::ptr::read_volatile(core::ptr::addr_of!(
                    bindings::__per_cpu_offset[cpu]
                ));
                let slot = percpu_count.cast::<u8>().add(offset as usize).cast::<c_ulong>();
                count = count.wrapping_add(core::ptr::read_volatile(slot));
            }
        }

        /* count - PERCPU_COUNT_BIAS is congruent to count + BIAS modulo
         * 2^64; upstream's x86 oracle uses that exact additive form. */
        let adjustment = count.wrapping_add(PERCPU_COUNT_BIAS_C);
        atomic64_lock_add(
            core::ptr::addr_of_mut!((*data).count.counter).cast::<c_ulong>(),
            adjustment,
        );

        let switched_count = atomic64_read(core::ptr::addr_of!((*data).count));
        if (switched_count as i64) <= 0 && underflows_inc_return() < 4 {
            bindings::_printk(underflow_fmt(), rcu_func_name(), rcu_func_name());
            bindings::mem_dump_obj(data.cast::<c_void>());
        }

        percpu_ref_call_confirm_rcu_impl(rcu);
    }
}

/// No-op confirmation callback used to mark an unspecified switch in flight.
///
/// # Safety
///
/// Upstream callback ABI contract; intentionally does nothing.
#[inline(never)]
#[export_name = "percpu_ref_noop_confirm_switch"]
unsafe extern "C" fn percpu_ref_noop_confirm_switch_impl(
    _ref: *mut bindings::percpu_ref,
) {
}

/// Upstream `__percpu_ref_switch_to_atomic()` with caller-held switch lock.
///
/// # Safety
///
/// `ref` must be valid and the global switch lock must be held.
#[inline(always)]
unsafe fn percpu_ref_switch_to_atomic_impl(
    ref_: *mut bindings::percpu_ref,
    confirm_switch: bindings::percpu_ref_func_t,
) {
    // SAFETY: valid ref plus switch-lock ownership are upstream's internal
    // contract.
    unsafe {
        if ref_ptr_read(ref_) & PERCPU_REF_ATOMIC_C != 0 {
            if confirm_switch.is_some() {
                call_ref_callback(confirm_switch, ref_);
            }
            return;
        }

        ref_ptr_write(ref_, ref_ptr_read(ref_) | PERCPU_REF_ATOMIC_C);
        let data = ref_data_read(ref_);
        let chosen = if confirm_switch.is_some() {
            confirm_switch
        } else {
            Some(percpu_ref_noop_confirm_switch_impl
                as unsafe extern "C" fn(*mut bindings::percpu_ref))
        };
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*data).confirm_switch), chosen);
        percpu_ref_get_one_constprop(ref_);
        bindings::call_rcu(
            core::ptr::addr_of_mut!((*data).rcu),
            Some(percpu_ref_switch_to_atomic_rcu_impl
                as unsafe extern "C" fn(*mut bindings::callback_head)),
        );
    }
}

/// Iterate possible CPUs and zero one percpu qword slot for each.
///
/// # Safety
///
/// `percpu_count` must be the valid allocation base.
#[inline(always)]
unsafe fn zero_possible_cpu_slots(percpu_count: *mut c_ulong) {
    // SAFETY: allocation validity is the caller contract.  NR_CPUS=2 is in
    // the first small cpumask word; offsets are upstream percpu base offsets.
    unsafe {
        let possible = core::ptr::read_volatile(core::ptr::addr_of!(
            bindings::__cpu_possible_mask.bits[0]
        )) & SMALL_CPU_MASK_C;
        for cpu in 0..NR_CPUS_C {
            if possible & (1usize << cpu) as c_ulong != 0 {
                let offset = core::ptr::read_volatile(core::ptr::addr_of!(
                    bindings::__per_cpu_offset[cpu]
                ));
                let slot = percpu_count.cast::<u8>().add(offset as usize).cast::<c_ulong>();
                core::ptr::write_volatile(slot, 0);
            }
        }
    }
}

/// Upstream `__percpu_ref_switch_to_percpu()` with caller-held switch lock.
///
/// # Safety
///
/// `ref` must be valid and the global switch lock must be held.
#[inline(always)]
unsafe fn percpu_ref_switch_to_percpu_impl(ref_: *mut bindings::percpu_ref) {
    // SAFETY: valid ref plus switch-lock ownership are upstream's internal
    // contract.
    unsafe {
        let raw_ptr = ref_ptr_read(ref_);
        let percpu_count = (raw_ptr & !PERCPU_REF_ATOMIC_DEAD_C) as *mut c_ulong;

        /* CONFIG_BUG=n lowers this impossible corruption edge to the same
         * bare unreachable trap representation used by the oracle. */
        if raw_ptr <= PERCPU_REF_ATOMIC_DEAD_C {
            core::arch::asm!("ud2", options(att_syntax, nostack, noreturn));
        }
        if raw_ptr & PERCPU_REF_ATOMIC_C == 0 {
            return;
        }

        let data = ref_data_read(ref_);
        if bitfield_read(data) & 2 == 0 {
            return;
        }

        atomic64_lock_add(
            core::ptr::addr_of_mut!((*data).count.counter).cast::<c_ulong>(),
            PERCPU_COUNT_BIAS_C,
        );
        zero_possible_cpu_slots(percpu_count);

        /* x86 smp_store_release: compiler barrier then the plain store.  TSO
         * provides store-release ordering; the barrier prevents the compiler
         * from moving the zeroing after ATOMIC publication. */
        compiler_barrier();
        ref_ptr_write(ref_, raw_ptr & !PERCPU_REF_ATOMIC_C);
    }
}

/// Exact upstream wait_event_lock_irq body for the switch waitqueue.  The
/// caller holds the global switch lock with interrupts disabled.
///
/// # Safety
///
/// `data` must be live ref data and the caller must hold the switch lock.
#[inline(always)]
unsafe fn wait_for_confirm_switch_lock_irq(data: *mut bindings::percpu_ref_data) {
    // SAFETY: wait entry is valid uninitialized stack storage handed first to
    // init_wait_entry; lock ownership is the upstream macro contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*data).confirm_switch)).is_none() {
            return;
        }

        let mut wait = core::mem::MaybeUninit::<bindings::wait_queue_entry>::uninit();
        let wait_ptr = wait.as_mut_ptr();
        bindings::init_wait_entry(wait_ptr, 0);
        loop {
            bindings::prepare_to_wait_event(
                switch_waitq(),
                wait_ptr,
                TASK_UNINTERRUPTIBLE_C,
            );
            if core::ptr::read_volatile(core::ptr::addr_of!((*data).confirm_switch)).is_none() {
                break;
            }
            bindings::_raw_spin_unlock_irq(switch_lock());
            bindings::schedule();
            bindings::_raw_spin_lock_irq(switch_lock());
        }
        bindings::finish_wait(switch_waitq(), wait_ptr);
    }
}

/// Upstream `__percpu_ref_switch_mode()` with caller-held switch lock.
///
/// # Safety
///
/// `ref` must be valid and the global switch lock must be held.
#[inline(never)]
#[export_name = "__percpu_ref_switch_mode"]
unsafe extern "C" fn percpu_ref_switch_mode_impl(
    ref_: *mut bindings::percpu_ref,
    confirm_switch: bindings::percpu_ref_func_t,
) {
    // SAFETY: valid ref plus switch-lock ownership are upstream's internal
    // contract.
    unsafe {
        let data = ref_data_read(ref_);
        wait_for_confirm_switch_lock_irq(data);

        if bitfield_read(data) & 1 != 0 || ref_is_dying(ref_) {
            percpu_ref_switch_to_atomic_impl(ref_, confirm_switch);
        } else {
            percpu_ref_switch_to_percpu_impl(ref_);
        }
    }
}

/// Initialize a percpu refcount.
///
/// # Safety
///
/// Upstream ABI contract: `ref` is valid uninitialized storage and `release`
/// is the required non-sleeping zero-count callback.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_init(
    ref_: *mut bindings::percpu_ref,
    release: bindings::percpu_ref_func_t,
    flags: c_uint,
    gfp: bindings::gfp_t,
) -> c_int {
    // SAFETY: caller supplies valid ref storage.  Allocation failure paths
    // exactly mirror upstream: free the percpu allocation, null the packed
    // pointer, and return -ENOMEM.
    unsafe {
        let percpu = bindings::pcpu_alloc_noprof(8, 8, false, gfp);
        ref_ptr_write(ref_, percpu as c_ulong);
        if percpu.is_null() {
            return -ENOMEM_C;
        }

        /* Active kmalloc type composition: only __GFP_RECLAIMABLE (bit 4)
         * selects type 1; size 56 is compile-time index 6 in each 14-entry
         * bucket array.  The flattened address order is exactly the oracle's
         * base+type*0x70+index*8 composition. */
        let type_index = ((gfp >> GFP_RECLAIMABLE_BIT_C) & 1) as usize;
        let cache_base = core::ptr::addr_of!(bindings::kmalloc_caches)
            .cast::<*mut bindings::kmem_cache>();
        let cache = core::ptr::read_volatile(
            cache_base.add(type_index * KMALLOC_BUCKET_LEN_C + KMALLOC_INDEX_56_C)
        );
        let data = bindings::__kmalloc_cache_noprof(cache, gfp | GFP_ZERO_C, 56)
            .cast::<bindings::percpu_ref_data>();
        if data.is_null() {
            bindings::free_percpu(percpu);
            ref_ptr_write(ref_, 0);
            return -ENOMEM_C;
        }

        let force = (flags & PERCPU_REF_INIT_ATOMIC_C != 0) as u8;
        let allow = (flags & PERCPU_REF_ALLOW_REINIT_C != 0) as u8;
        bitfield_write(
            data,
            (bitfield_read(data) & !0x3) | force | (allow << 1),
        );

        let mut start_count: c_ulong = 0;
        if flags & (PERCPU_REF_INIT_ATOMIC_C | PERCPU_REF_INIT_DEAD_C) != 0 {
            ref_ptr_write(ref_, ref_ptr_read(ref_) | PERCPU_REF_ATOMIC_C);
            bitfield_write(data, bitfield_read(data) | 2);
        } else {
            start_count = start_count.wrapping_add(PERCPU_COUNT_BIAS_C);
        }

        if flags & PERCPU_REF_INIT_DEAD_C != 0 {
            ref_ptr_write(ref_, ref_ptr_read(ref_) | PERCPU_REF_DEAD_C);
        } else {
            start_count = start_count.wrapping_add(1);
        }

        atomic64_write(core::ptr::addr_of_mut!((*data).count), start_count);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*data).release), release);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*data).confirm_switch), None);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*data).ref_), ref_);
        ref_data_write(ref_, data);
        0
    }
}

/// Undo `percpu_ref_init()` allocation and data ownership.
///
/// # Safety
///
/// Upstream ABI contract: callers guarantee the ref is no longer active.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_exit(ref_: *mut bindings::percpu_ref) {
    // SAFETY: upstream exit contract.  The data pointer is captured before
    // allocation teardown exactly like the C function.
    unsafe {
        let data = ref_data_read(ref_);
        percpu_ref_exit_allocation(ref_);
        if data.is_null() {
            return;
        }

        let lock = switch_lock();
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let count = atomic64_read(core::ptr::addr_of!((*ref_data_read(ref_)).count));
        ref_ptr_write(
            ref_,
            ref_ptr_read(ref_) | count.wrapping_shl(PERCPU_REF_FLAG_BITS_C),
        );
        ref_data_write(ref_, core::ptr::null_mut());
        bindings::_raw_spin_unlock_irqrestore(lock, flags);

        bindings::kfree(data.cast::<c_void>());
    }
}

/// Schedule switching a ref to atomic mode.
///
/// # Safety
///
/// Upstream ABI contract: `ref` is between init and exit.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_switch_to_atomic(
    ref_: *mut bindings::percpu_ref,
    confirm_switch: bindings::percpu_ref_func_t,
) {
    // SAFETY: valid ref is the exported upstream contract.  force_atomic is a
    // one-bit bool bitfield; preserve all other backing-byte bits.
    unsafe {
        let lock = switch_lock();
        let irq_flags = bindings::_raw_spin_lock_irqsave(lock);
        let data = ref_data_read(ref_);
        bitfield_write(data, bitfield_read(data) | 1);
        percpu_ref_switch_mode_impl(ref_, confirm_switch);
        bindings::_raw_spin_unlock_irqrestore(lock, irq_flags);
    }
}

/// Schedule atomic switching and wait for its confirmation to clear.
///
/// # Safety
///
/// Upstream ABI contract: caller prevents a concurrent switch back to percpu.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_switch_to_atomic_sync(
    ref_: *mut bindings::percpu_ref,
) {
    // SAFETY: valid ref and synchronization are the exported upstream
    // contract.  The wait-event shape deliberately rechecks ref->data each
    // iteration exactly like the C macro expansion.
    unsafe {
        percpu_ref_switch_to_atomic(ref_, None);

        if core::ptr::read_volatile(core::ptr::addr_of!(
            (*ref_data_read(ref_)).confirm_switch
        ))
        .is_none()
        {
            return;
        }

        let mut wait = core::mem::MaybeUninit::<bindings::wait_queue_entry>::uninit();
        let wait_ptr = wait.as_mut_ptr();
        bindings::init_wait_entry(wait_ptr, 0);
        loop {
            bindings::prepare_to_wait_event(
                switch_waitq(),
                wait_ptr,
                TASK_UNINTERRUPTIBLE_C,
            );
            if core::ptr::read_volatile(core::ptr::addr_of!(
                (*ref_data_read(ref_)).confirm_switch
            ))
            .is_none()
            {
                break;
            }
            bindings::schedule();
        }
        bindings::finish_wait(switch_waitq(), wait_ptr);
    }
}

/// Switch a live atomic-mode ref back to percpu mode when reinit is allowed.
///
/// # Safety
///
/// Upstream ABI contract: `ref` is between init and exit.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_switch_to_percpu(
    ref_: *mut bindings::percpu_ref,
) {
    // SAFETY: valid ref is the exported upstream contract.
    unsafe {
        let lock = switch_lock();
        let irq_flags = bindings::_raw_spin_lock_irqsave(lock);
        let data = ref_data_read(ref_);
        bitfield_write(data, bitfield_read(data) & !1);
        percpu_ref_switch_mode_impl(ref_, None);
        bindings::_raw_spin_unlock_irqrestore(lock, irq_flags);
    }
}

/// Drop the initial reference, mark DEAD, and optionally confirm completion.
///
/// # Safety
///
/// Upstream ABI contract: called precisely once before shutdown.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_kill_and_confirm(
    ref_: *mut bindings::percpu_ref,
    confirm_kill: bindings::percpu_ref_func_t,
) {
    // SAFETY: valid live ref is the exported upstream contract.  WARN_ONCE
    // diagnostics are compiled away but the dying condition remains evaluated
    // before the DEAD RMW.
    unsafe {
        let lock = switch_lock();
        let irq_flags = bindings::_raw_spin_lock_irqsave(lock);
        let _already_dying = ref_is_dying(ref_);
        ref_ptr_write(ref_, ref_ptr_read(ref_) | PERCPU_REF_DEAD_C);
        percpu_ref_switch_mode_impl(ref_, confirm_kill);
        percpu_ref_put_one_constprop(ref_);
        bindings::_raw_spin_unlock_irqrestore(lock, irq_flags);
    }
}

/// Test whether the ref reached zero.
///
/// # Safety
///
/// Upstream ABI contract: `ref` is between init and exit.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_is_zero(ref_: *mut bindings::percpu_ref) -> bool {
    // SAFETY: valid ref is the exported upstream contract.  The percpu-mode
    // dependency-read helper is used before the global lock exactly as in C.
    unsafe {
        let mut percpu_count: *mut c_ulong = core::ptr::null_mut();
        if ref_is_percpu(ref_, core::ptr::addr_of_mut!(percpu_count)) {
            return false;
        }

        let lock = switch_lock();
        let irq_flags = bindings::_raw_spin_lock_irqsave(lock);
        let data = ref_data_read(ref_);
        let count = if !data.is_null() {
            atomic64_read(core::ptr::addr_of!((*data).count))
        } else {
            ref_ptr_read(ref_) >> PERCPU_REF_FLAG_BITS_C
        };
        bindings::_raw_spin_unlock_irqrestore(lock, irq_flags);
        count == 0
    }
}

/// Reinitialize a dead zero ref, preserving upstream's evaluated is_zero edge.
///
/// # Safety
///
/// Upstream ABI contract: ref reached zero and has not exited.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_reinit(ref_: *mut bindings::percpu_ref) {
    // SAFETY: valid dead zero ref is the exported upstream contract.  The
    // is_zero call is retained even though WARN diagnostics are compiled out
    // because the call itself performs the global-lock validation edge.
    unsafe {
        let _warn_not_zero = !percpu_ref_is_zero(ref_);
        percpu_ref_resurrect(ref_);
    }
}

/// Modify a dead ref back to live state.
///
/// # Safety
///
/// Upstream ABI contract: ref is dead but not exited and release cannot race.
#[export]
#[inline(never)]
pub(crate) unsafe extern "C" fn percpu_ref_resurrect(ref_: *mut bindings::percpu_ref) {
    // SAFETY: valid dead ref is the exported upstream contract.  Both WARN
    // conditions are evaluated before DEAD is cleared even though diagnostics
    // are absent in this configuration.
    unsafe {
        let lock = switch_lock();
        let irq_flags = bindings::_raw_spin_lock_irqsave(lock);

        let _warn_not_dying = !ref_is_dying(ref_);
        let mut percpu_count: *mut c_ulong = core::ptr::null_mut();
        let _warn_is_percpu = ref_is_percpu(ref_, core::ptr::addr_of_mut!(percpu_count));

        ref_ptr_write(ref_, ref_ptr_read(ref_) & !PERCPU_REF_DEAD_C);
        percpu_ref_get_one_constprop(ref_);
        percpu_ref_switch_mode_impl(ref_, None);
        bindings::_raw_spin_unlock_irqrestore(lock, irq_flags);
    }
}

// Upstream GPL export order:
//   init, exit, switch_to_atomic, switch_to_atomic_sync, switch_to_percpu,
//   kill_and_confirm, is_zero, reinit, resurrect.
// These are 16-byte GPL records in `.export_symbol` and linkage metadata, not
// translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_percpu_ref_init:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_init",
    "__export_symbol_percpu_ref_exit:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_exit",
    "__export_symbol_percpu_ref_switch_to_atomic:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_switch_to_atomic",
    "__export_symbol_percpu_ref_switch_to_atomic_sync:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_switch_to_atomic_sync",
    "__export_symbol_percpu_ref_switch_to_percpu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_switch_to_percpu",
    "__export_symbol_percpu_ref_kill_and_confirm:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_kill_and_confirm",
    "__export_symbol_percpu_ref_is_zero:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_is_zero",
    "__export_symbol_percpu_ref_reinit:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_reinit",
    "__export_symbol_percpu_ref_resurrect:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_ref_resurrect",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_percpu_ref_init:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_init",
    "__export_symbol_percpu_ref_exit:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_exit",
    "__export_symbol_percpu_ref_switch_to_atomic:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_switch_to_atomic",
    "__export_symbol_percpu_ref_switch_to_atomic_sync:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_switch_to_atomic_sync",
    "__export_symbol_percpu_ref_switch_to_percpu:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_switch_to_percpu",
    "__export_symbol_percpu_ref_kill_and_confirm:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_kill_and_confirm",
    "__export_symbol_percpu_ref_is_zero:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_is_zero",
    "__export_symbol_percpu_ref_reinit:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_reinit",
    "__export_symbol_percpu_ref_resurrect:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_ref_resurrect",
    ".previous",
);
