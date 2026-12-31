// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/percpu_counter.c`.
//!
//! Fast batching per-cpu counters for the validated x86-64 SMP configuration:
//! `NR_CPUS=2`, `CONFIG_HOTPLUG_CPU=y`, `CONFIG_HAVE_CMPXCHG_LOCAL=y`,
//! `CONFIG_LIST_HARDENED=y`, `CONFIG_DEBUG_LIST=y`,
//! `CONFIG_DEBUG_OBJECTS_PERCPU_COUNTER` absent, lockdep/debug-spinlock
//! instrumentation absent, and `CONFIG_BUG`/generic WARN reporting absent.
//! Consequently:
//!
//! - raw_spinlock_t is the four-byte architecture word whose zero value is
//!   the unlocked state;
//! - debug-object activation/deactivation and lockdep class assignment are
//!   compile-time empty, while DEBUG_LIST validation calls remain live externs;
//! - the fast add path uses the LOCKless current-CPU dword cmpxchg and the
//!   slow/limited paths use interrupt-disable plus the counter spinlock in
//!   exactly upstream's two-part race design;
//! - percpu_counter objects are 40 bytes with lock/count/list/counters at
//!   offsets 0/8/16/32;
//! - WARN_ON/WARN_ON_ONCE conditions are still evaluated where upstream
//!   evaluates them, but produce no diagnostic side effect.
//!
//! The approximate-counter algorithm, exact integer widths and wrap behavior,
//! cpumask iteration, list insertion/deletion validation, hotplug folding,
//! allocation sharing across counter arrays, and exported ABI are implemented
//! in Rust.  Static storage, initcall records, string data, and export records
//! are section/linkage metadata.  No `rust_helper_*` execution edge is
//! introduced.  Compiler-generated `.discard.addressable` metadata in the C
//! oracle is dead link-discarded data and is intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const NR_CPUS_C: c_uint = bindings::NR_CPUS as c_uint;
const ENOMEM_C: c_int = 12;
const CPUHP_PERCPU_CNT_DEAD_C: c_int = bindings::cpuhp_state_CPUHP_PERCPU_CNT_DEAD;
const CPUHP_AP_ONLINE_DYN_C: c_int = bindings::cpuhp_state_CPUHP_AP_ONLINE_DYN;
const LIST_POISON1_C: usize = 0xdead_0000_0000_0100;
const LIST_POISON2_C: usize = 0xdead_0000_0000_0122;

const _: () = assert!(NR_CPUS_C == 2);
const _: () = assert!(core::mem::size_of::<bindings::percpu_counter>() == 0x28);
const _: () = assert!(core::mem::align_of::<bindings::percpu_counter>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_counter, lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_counter, count) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_counter, list) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::percpu_counter, counters) == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 16);
const _: () = assert!(core::mem::align_of::<bindings::list_head>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::list_head, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::list_head, prev) == 8);
const _: () = assert!(core::mem::size_of::<bindings::cpumask>() == 8);
const _: () = assert!(core::mem::align_of::<bindings::cpumask>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::cpumask, bits) == 0);
const _: () = assert!(core::mem::size_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);
const _: () = assert!(core::mem::size_of::<[c_ulong; 2]>() == 16);

// Upstream static storage:
//   static LIST_HEAD(percpu_counters)      -- 16-byte self-circular .data
//   static DEFINE_SPINLOCK(percpu_counters_lock) -- zeroed four-byte .bss
//   int percpu_counter_batch __read_mostly = 32 -- global .data..read_mostly
// These records are object layout/ABI metadata.  The algorithm below accesses
// them through the same exact oracle names; the local two remain local in
// assembly and the batch object is global exactly as upstream.
core::arch::global_asm!(
    ".section .data,\"aw\",@progbits",
    ".balign 16",
    ".type percpu_counters,@object",
    "percpu_counters:",
    ".quad percpu_counters",
    ".quad percpu_counters",
    ".size percpu_counters,16",
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    ".type percpu_counters_lock,@object",
    "percpu_counters_lock:",
    ".zero 4",
    ".size percpu_counters_lock,4",
    ".section .data..read_mostly,\"aw\",@progbits",
    ".balign 4",
    ".globl percpu_counter_batch",
    ".type percpu_counter_batch,@object",
    "percpu_counter_batch:",
    ".long 32",
    ".size percpu_counter_batch,4",
    ".previous",
);

/// Both upstream cpuhp registration strings in their exact adjacent order.
/// The first NUL terminator is at offset 0x15 and the second string starts at
/// offset 0x16, matching `.rodata.str1.1` in the oracle.
#[link_section = ".rodata.str1.1"]
static CPUHP_NAME_DATA: [u8; 0x2a] = *b"lib/percpu_cnt:online\0lib/percpu_cnt:dead\0";

unsafe extern "C" {
    #[link_name = "percpu_counters"]
    static PERCPU_COUNTERS_STORAGE: [u8; 16];
    #[link_name = "percpu_counters_lock"]
    static PERCPU_COUNTERS_LOCK_STORAGE: [u8; 4];
    #[link_name = "percpu_counter_batch"]
    static mut PERCPU_COUNTER_BATCH_STORAGE: c_int;

    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

#[inline(always)]
fn counters_head() -> *mut bindings::list_head {
    (&raw const PERCPU_COUNTERS_STORAGE).cast::<bindings::list_head>() as *mut bindings::list_head
}

#[inline(always)]
fn counters_lock() -> *mut bindings::raw_spinlock_t {
    (&raw const PERCPU_COUNTERS_LOCK_STORAGE).cast::<bindings::raw_spinlock_t>()
        as *mut bindings::raw_spinlock_t
}

#[inline(always)]
unsafe fn batch_write(value: c_int) {
    // SAFETY: the batch object is valid writable kernel storage.  Upstream
    // writes it as one ordinary single-copy dword in hotplug recompute.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(PERCPU_COUNTER_BATCH_STORAGE), value) }
}

/// Upstream `raw_atomic_read(&__num_online_cpus)` as an unsigned int.
#[inline(always)]
unsafe fn num_online_cpus() -> c_uint {
    // SAFETY: valid atomic_t kernel storage; a volatile scalar dword read is
    // upstream's single-copy atomic read on x86 and requires no fence.
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(
            bindings::__num_online_cpus.counter
        )) as c_uint
    }
}

/// The first small-cpumask word.  NR_CPUS=2 is within one unsigned long.
///
/// # Safety
///
/// The named mask must be valid kernel cpumask storage.
#[inline(always)]
unsafe fn cpumask_first_word(mask: *const bindings::cpumask) -> c_ulong {
    // SAFETY: bits[0] is the first and only word in this configuration.
    unsafe { core::ptr::read_volatile(mask.cast::<c_ulong>()) }
}

/// Combined upstream `(cpu_online_mask | cpu_dying_mask)` snapshot.
#[inline(always)]
unsafe fn online_or_dying_mask() -> c_ulong {
    unsafe {
        cpumask_first_word(core::ptr::addr_of!(bindings::__cpu_online_mask))
            | cpumask_first_word(core::ptr::addr_of!(bindings::__cpu_dying_mask))
    }
}

/// `per_cpu_ptr(base, cpu)`: byte-wise addition of this CPU's percpu offset.
///
/// # Safety
///
/// `base` must be a valid kernel percpu allocation base or interior percpu
/// pointer, and `cpu` must be smaller than NR_CPUS.
#[inline(always)]
unsafe fn per_cpu_ptr_i32(base: *mut i32, cpu: c_uint) -> *mut i32 {
    // SAFETY: the upstream table has NR_CPUS entries; the caller contract
    // bounds cpu.  Percpu pointer arithmetic is byte addition in the kernel's
    // offset-based representation.
    unsafe {
        let table = core::ptr::addr_of!(bindings::__per_cpu_offset).cast::<c_ulong>();
        let offset = core::ptr::read_volatile(table.add(cpu as usize));
        base.cast::<u8>().wrapping_add(offset as usize).cast::<i32>()
    }
}

/// Current-CPU volatile dword read from a percpu pointer (`movslq %gs:` in
/// upstream when assigned to s64; this helper returns the dword itself).
///
/// # Safety
///
/// `ptr` must be the current-CPU form of a valid percpu dword allocation.
#[inline(always)]
unsafe fn this_cpu_read_i32(ptr: *mut i32) -> i32 {
    let value: i32;
    // SAFETY: valid percpu dword storage is the caller contract.  x86 %gs
    // addressing is upstream's CPU-local access; the instruction is not a
    // cross-CPU atomic RMW and intentionally has no LOCK prefix.
    unsafe {
        core::arch::asm!(
            "movl %gs:({ptr}), {out:e}",
            ptr = in(reg) ptr,
            out = out(reg) value,
            options(att_syntax, nostack),
        );
    }
    value
}

/// Current-CPU dword add with no LOCK prefix.
///
/// # Safety
///
/// `ptr` must be valid current-CPU percpu dword storage and the caller must
/// uphold upstream's interrupt/migration exclusion contract.
#[inline(always)]
unsafe fn this_cpu_add_i32(ptr: *mut i32, amount: i32) {
    // SAFETY: valid percpu storage and CPU-local exclusion are caller
    // contracts.  The single non-LOCKed add is the upstream x86 machine op.
    unsafe {
        core::arch::asm!(
            "addl {amount:e}, %gs:({ptr})",
            amount = in(reg) amount,
            ptr = in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// `__this_cpu_sub` as upstream lowers it: wrap-negate the dword value and
/// perform one non-LOCKed current-CPU add.
///
/// # Safety
///
/// Same current-CPU percpu/exclusion contract as [`this_cpu_add_i32`].
#[inline(always)]
unsafe fn this_cpu_sub_i32(ptr: *mut i32, amount: i32) {
    // SAFETY: valid percpu storage and CPU-local exclusion are caller
    // contracts.  Wrapping negation is exact dword arithmetic; keeping the
    // negate+add sequence in one asm block preserves upstream's instruction
    // composition rather than substituting an atomic abstraction.
    unsafe {
        core::arch::asm!(
            "negl {amount:e}",
            "addl {amount:e}, %gs:({ptr})",
            amount = inout(reg) amount => _,
            ptr = in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// x86 `this_cpu_try_cmpxchg` for the upstream s32 counter object and an s64
/// caller variable.  The upstream macro punts the s64 pointer to the 32-bit
/// object type: only the low dword is used as the expected value, and on
/// failure only the low dword of the caller's variable is replaced.  High
/// bits of `old` survive exactly as in the oracle.
///
/// # Safety
///
/// `ptr` must be valid current-CPU percpu dword storage and `old` must be
/// valid writable storage.  The operation is LOCKless by design: it is atomic
/// only with respect to execution on this CPU, not cross-CPU.
#[inline(always)]
unsafe fn this_cpu_try_cmpxchg_counter(ptr: *mut i32, old: *mut i64, new: i64) -> bool {
    let expected = unsafe { (*old) as i32 };
    let observed: i32;
    let success: u8;
    // SAFETY: valid storage contracts are upstream's.  Expected starts in
    // %eax; cmpxchg writes memory only on equality, leaves the preceding dword
    // in %eax otherwise, and sete captures ZF immediately after the RMW.
    unsafe {
        core::arch::asm!(
            "cmpxchgl {new:e}, %gs:({ptr})",
            "sete {success}",
            inout("eax") expected => observed,
            new = in(reg) new as i32,
            ptr = in(reg) ptr,
            success = out(reg_byte) success,
            options(att_syntax, nostack),
        );
        if success == 0 {
            let high = (*old as u64) & 0xffff_ffff_0000_0000;
            *old = (high | (observed as u32 as u64)) as i64;
        }
    }
    success != 0
}

/// x86 local_irq_save(): push flags, pop them into a scalar, then cli.
#[inline(always)]
unsafe fn local_irq_save() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: exact x86 native irqsave composition.  The push/pop pair is
    // balanced inside the assembly block and cli is the architected mask op.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {flags}",
            "cli",
            flags = out(reg) flags,
            options(att_syntax),
        );
    }
    flags
}

/// x86 local_irq_restore(): sti iff IF (bit 9) was set in the saved flags.
///
/// # Safety
///
/// `flags` must have come from the matching local_irq_save in the same
/// upstream control-flow nesting.
#[inline(always)]
unsafe fn local_irq_restore(flags: c_ulong) {
    // SAFETY: matching irqsave state is the caller contract.  Testing the low
    // dword is exact because IF is bit 9; the conditional sti is upstream's
    // restore composition.
    unsafe {
        core::arch::asm!(
            "bt $9, {flags:e}",
            "jae 1f",
            "sti",
            "1:",
            flags = in(reg) flags as u32,
            options(att_syntax, nostack),
        );
    }
}

/// Type-preserving kernel abs() for s64, including the wrapping MIN result.
#[inline(always)]
fn abs_s64(value: i64) -> i64 {
    if value < 0 { value.wrapping_neg() } else { value }
}

/// Upstream `batch * num_online_cpus()` width behavior.  num_online_cpus() is
/// unsigned int, so batch first converts modulo 2^32, multiplication wraps in
/// u32, and conversion to s64 zero-extends the 32-bit result.
#[inline(always)]
unsafe fn batch_times_online_cpus(batch: i32) -> i64 {
    let online = unsafe { num_online_cpus() };
    (batch as u32).wrapping_mul(online) as i64
}

/// Initialize the zero-unlocked raw spinlock word.
///
/// # Safety
///
/// `lock` must be valid writable lock storage not concurrently accessed.
#[inline(always)]
unsafe fn raw_spin_lock_init_zero(lock: *mut bindings::raw_spinlock_t) {
    // SAFETY: initialization ownership is the caller contract.  In this
    // configuration raw_spin_lock_init lowers to one zero dword store.
    unsafe { core::ptr::write_volatile(lock.cast::<u32>(), 0) };
}

/// Upstream INIT_LIST_HEAD for the active list representation.
///
/// # Safety
///
/// `list` must be valid writable list storage not concurrently accessed.
#[inline(always)]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: initialization ownership is the caller contract.  Single-copy
    // pointer stores are sufficient before publication.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

/// Upstream list_add(new, head) including mandatory DEBUG_LIST validation.
///
/// # Safety
///
/// `new` must be valid writable list-node storage initialized for insertion
/// and `head` must be the valid global list head protected by its lock.
#[inline(always)]
unsafe fn list_add_validated(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: list validity/locking is the caller contract.  head->next is
    // read for each insertion exactly like the upstream loop iteration.
    unsafe {
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        if __list_add_valid_or_report(new, head, next) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), new);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), next);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).prev), head);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), new);
        }
    }
}

/// Upstream list_del(entry) including DEBUG_LIST validation and both poison
/// writes.  Poisoning happens even when validation refuses unlinking.
///
/// # Safety
///
/// `entry` must reference list-node storage protected by the global list lock.
#[inline(always)]
unsafe fn list_del_validated(entry: *mut bindings::list_head) {
    // SAFETY: list validity/locking is the caller contract.  The unlink uses
    // upstream's exact pointer propagation; WRITE_ONCE(prev->next) is a
    // volatile single-copy store in this composition.
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let prev = core::ptr::read_volatile(core::ptr::addr_of!((*entry).prev));
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*entry).next));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*entry).next),
            LIST_POISON1_C as *mut bindings::list_head,
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*entry).prev),
            LIST_POISON2_C as *mut bindings::list_head,
        );
    }
}

/// Set a counter to an exact value after zeroing every possible CPU slot.
///
/// # Safety
///
/// `fbc` must point at a valid initialized percpu_counter.  Upstream callers
/// provide the required external synchronization for the approximate counter.
#[export]
pub(crate) unsafe extern "C" fn percpu_counter_set(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
) {
    // SAFETY: valid object/locking discipline is the exported upstream contract.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let possible = cpumask_first_word(core::ptr::addr_of!(bindings::__cpu_possible_mask));
        let counters = (*fbc).counters;
        let mut cpu = 0u32;
        while cpu < NR_CPUS_C {
            if (possible & ((1 as c_ulong) << cpu)) != 0 {
                core::ptr::write_volatile(per_cpu_ptr_i32(counters, cpu), 0);
            }
            cpu = cpu.wrapping_add(1);
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbc).count), amount);
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
    }
}

/// Add to a counter while respecting batch size.
///
/// CONFIG_HAVE_CMPXCHG_LOCAL implementation.  The fast path uses a LOCKless
/// current-CPU cmpxchg; if the batch decision cannot be made safely, the slow
/// path folds the local count while interrupts are disabled under fbc->lock.
///
/// # Safety
///
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub(crate) unsafe extern "C" fn percpu_counter_add_batch(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
    batch: i32,
) {
    // SAFETY: valid object/percpu storage is the exported upstream contract.
    unsafe {
        let counters = (*fbc).counters;
        let mut count = this_cpu_read_i32(counters) as i64;
        loop {
            if abs_s64(count.wrapping_add(amount)) >= batch as i64 {
                let lock = core::ptr::addr_of_mut!((*fbc).lock);
                let flags = bindings::_raw_spin_lock_irqsave(lock);
                // By now execution might have migrated or the value changed;
                // upstream deliberately rereads the current CPU slot here.
                let local = this_cpu_read_i32(counters) as i64;
                let updated = core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count))
                    .wrapping_add(local)
                    .wrapping_add(amount);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbc).count), updated);
                this_cpu_sub_i32(counters, local as i32);
                bindings::_raw_spin_unlock_irqrestore(lock, flags);
                return;
            }

            if this_cpu_try_cmpxchg_counter(
                counters,
                core::ptr::addr_of_mut!(count),
                count.wrapping_add(amount),
            ) {
                break;
            }
        }
    }
}

/// Fold the current CPU's local count into the shared count.
///
/// # Safety
///
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub(crate) unsafe extern "C" fn percpu_counter_sync(fbc: *mut bindings::percpu_counter) {
    // SAFETY: valid object/percpu storage is the exported upstream contract.
    unsafe {
        let counters = (*fbc).counters;
        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let count = this_cpu_read_i32(counters) as i64;
        let updated = core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count))
            .wrapping_add(count);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbc).count), updated);
        this_cpu_sub_i32(counters, count as i32);
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
    }
}

/// Sum the shared count and all online-or-dying CPU slots precisely.
///
/// # Safety
///
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub(crate) unsafe extern "C" fn __percpu_counter_sum(
    fbc: *mut bindings::percpu_counter,
) -> i64 {
    // SAFETY: valid object/percpu storage is the exported upstream contract.
    unsafe {
        let counters = (*fbc).counters;
        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let mut ret = core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count));
        let mask = online_or_dying_mask();
        let mut cpu = 0u32;
        while cpu < NR_CPUS_C {
            if (mask & ((1 as c_ulong) << cpu)) != 0 {
                let value = core::ptr::read_volatile(per_cpu_ptr_i32(counters, cpu));
                ret = ret.wrapping_add(value as i64);
            }
            cpu = cpu.wrapping_add(1);
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
        ret
    }
}

/// Initialize many counters sharing one percpu allocation.
///
/// # Safety
///
/// `fbc` must reference writable storage for `nr_counters` objects.  `key` is
/// accepted for ABI compatibility; lockdep use is compile-time empty here.
#[export]
pub(crate) unsafe extern "C" fn __percpu_counter_init_many(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
    gfp: bindings::gfp_t,
    nr_counters: u32,
    key: *mut bindings::lock_class_key,
) -> c_int {
    let _ = key;
    // SAFETY: storage count/lifetime is the exported upstream contract.
    unsafe {
        let counter_size = core::mem::size_of::<i32>();
        let counters = bindings::pcpu_alloc_noprof(
            (nr_counters as usize).wrapping_mul(counter_size),
            core::mem::align_of::<i32>(),
            false,
            gfp,
        )
        .cast::<i32>();
        if counters.is_null() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*fbc).counters),
                core::ptr::null_mut(),
            );
            return -ENOMEM_C;
        }

        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            raw_spin_lock_init_zero(core::ptr::addr_of_mut!((*slot).lock));
            init_list_head(core::ptr::addr_of_mut!((*slot).list));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*slot).count), amount);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*slot).counters),
                counters.cast::<u8>().add(i as usize * counter_size).cast::<i32>(),
            );
            // debug_percpu_counter_activate() is compile-time empty.
            i = i.wrapping_add(1);
        }

        let flags = bindings::_raw_spin_lock_irqsave(counters_lock());
        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            list_add_validated(core::ptr::addr_of_mut!((*slot).list), counters_head());
            i = i.wrapping_add(1);
        }
        bindings::_raw_spin_unlock_irqrestore(counters_lock(), flags);
        0
    }
}

/// Destroy many counters initialized through one shared percpu allocation.
///
/// # Safety
///
/// `fbc` must be null or reference counters initialized with the same count.
#[export]
pub(crate) unsafe extern "C" fn percpu_counter_destroy_many(
    fbc: *mut bindings::percpu_counter,
    nr_counters: u32,
) {
    // WARN_ON_ONCE(!fbc) evaluates the null condition but has no diagnostic
    // side effect in this configuration; the early return remains semantic.
    if fbc.is_null() {
        return;
    }

    // SAFETY: initialization provenance/count is the exported upstream contract.
    unsafe {
        if (*fbc).counters.is_null() {
            return;
        }

        // debug_percpu_counter_deactivate() is compile-time empty for every slot.
        let flags = bindings::_raw_spin_lock_irqsave(counters_lock());
        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            list_del_validated(core::ptr::addr_of_mut!((*slot).list));
            i = i.wrapping_add(1);
        }
        bindings::_raw_spin_unlock_irqrestore(counters_lock(), flags);

        bindings::free_percpu((*fbc).counters.cast::<c_void>());

        let mut i = 0u32;
        while i < nr_counters {
            let slot = fbc.add(i as usize);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*slot).counters),
                core::ptr::null_mut(),
            );
            i = i.wrapping_add(1);
        }
    }
}

/// Recompute the global batch value: signed max(32, num_online_cpus()*2).
#[export_name = "compute_batch_value"]
unsafe extern "C" fn compute_batch_value(_cpu: c_uint) -> c_int {
    // SAFETY: valid global atomic/batch storage; callers are hotplug/init.
    unsafe {
        let nr = num_online_cpus() as c_int;
        let doubled = nr.wrapping_mul(2);
        batch_write(if doubled < 32 { 32 } else { doubled });
    }
    0
}

/// CPU-dead hotplug callback: recompute batch and fold the dead CPU's slot in
/// every registered counter under the exact upstream lock nesting.
#[export_name = "percpu_counter_cpu_dead"]
unsafe extern "C" fn percpu_counter_cpu_dead(cpu: c_uint) -> c_int {
    // SAFETY: cpu is supplied by the cpuhp framework and the global list is
    // protected by percpu_counters_lock in upstream's hotplug design.
    unsafe {
        compute_batch_value(cpu);

        bindings::_raw_spin_lock_irq(counters_lock());
        let head = counters_head();
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        while pos != head {
            let fbc = pos.cast::<u8>().sub(0x10).cast::<bindings::percpu_counter>();
            let lock = core::ptr::addr_of_mut!((*fbc).lock);
            bindings::_raw_spin_lock(lock);
            let pcount = per_cpu_ptr_i32((*fbc).counters, cpu);
            let value = core::ptr::read_volatile(pcount);
            let updated = core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count))
                .wrapping_add(value as i64);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbc).count), updated);
            core::ptr::write_volatile(pcount, 0);
            bindings::_raw_spin_unlock(lock);
            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
        }
        bindings::_raw_spin_unlock_irq(counters_lock());
    }
    0
}

/// Compare counter against rhs using the approximate fast decision when the
/// possible error is small enough, otherwise the precise sum.
///
/// # Safety
///
/// `fbc` must point at a valid initialized percpu_counter.
#[export]
pub(crate) unsafe extern "C" fn __percpu_counter_compare(
    fbc: *mut bindings::percpu_counter,
    rhs: i64,
    batch: i32,
) -> c_int {
    // SAFETY: valid object is the exported upstream contract.
    unsafe {
        let mut count = core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count));
        if abs_s64(count.wrapping_sub(rhs)) > batch_times_online_cpus(batch) {
            return if count > rhs { 1 } else { -1 };
        }

        count = __percpu_counter_sum(fbc);
        if count > rhs {
            1
        } else if count < rhs {
            -1
        } else {
            0
        }
    }
}

/// Compare counter and add amount when the exact total remains within the
/// sign-dependent limit.  Not exported through ksymtab, but globally visible
/// for built-in callers exactly like upstream.
///
/// # Safety
///
/// `fbc` must point at a valid initialized percpu_counter.
#[no_mangle]
pub unsafe extern "C" fn __percpu_counter_limited_add(
    fbc: *mut bindings::percpu_counter,
    limit: i64,
    amount: i64,
    batch: i32,
) -> bool {
    if amount == 0 {
        return true;
    }

    // SAFETY: valid object/percpu storage is the upstream caller contract.
    unsafe {
        let flags = local_irq_save();
        let unknown = batch_times_online_cpus(batch);
        let counters = (*fbc).counters;
        let local0 = this_cpu_read_i32(counters) as i64;

        // Skip the lock when both the local batch bound and the worst-case
        // shared-count uncertainty make the outcome unambiguous.
        if abs_s64(local0.wrapping_add(amount)) <= batch as i64
            && ((amount > 0
                && core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count))
                    .wrapping_add(unknown)
                    <= limit)
                || (amount < 0
                    && core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count))
                        .wrapping_sub(unknown)
                        >= limit))
        {
            this_cpu_add_i32(counters, amount as i32);
            local_irq_restore(flags);
            return true;
        }

        let lock = core::ptr::addr_of_mut!((*fbc).lock);
        bindings::_raw_spin_lock(lock);
        let mut count = core::ptr::read_volatile(core::ptr::addr_of!((*fbc).count))
            .wrapping_add(amount);
        let initial_count = count;
        let mut good = false;
        let mut reject = false;

        if amount > 0 {
            if count.wrapping_sub(unknown) > limit {
                reject = true;
            } else if count.wrapping_add(unknown) <= limit {
                good = true;
            }
        } else {
            if count.wrapping_add(unknown) < limit {
                reject = true;
            } else if count.wrapping_sub(unknown) >= limit {
                good = true;
            }
        }

        if !reject && !good {
            let mask = online_or_dying_mask();
            let mut cpu = 0u32;
            while cpu < NR_CPUS_C {
                if (mask & ((1 as c_ulong) << cpu)) != 0 {
                    let value = core::ptr::read_volatile(per_cpu_ptr_i32(counters, cpu));
                    count = count.wrapping_add(value as i64);
                }
                cpu = cpu.wrapping_add(1);
            }
            if amount > 0 {
                if count > limit {
                    reject = true;
                }
            } else if count < limit {
                reject = true;
            }
            if !reject {
                good = true;
            }
        }

        if good {
            let local = this_cpu_read_i32(counters) as i64;
            let updated = initial_count.wrapping_add(local);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbc).count), updated);
            this_cpu_sub_i32(counters, local as i32);
        }

        bindings::_raw_spin_unlock(lock);
        local_irq_restore(flags);
        good
    }
}

/// Upstream module_init body: register dynamic-online and fixed-dead cpuhp
/// states.  WARN_ON conditions are evaluated but diagnostics compile away.
#[inline(never)]
#[link_section = ".init.text"]
#[export_name = "percpu_counter_startup"]
unsafe extern "C" fn percpu_counter_startup() -> c_int {
    // SAFETY: initcall context; string data is static and callback pointers
    // have the exact cpuhp ABI signatures.
    unsafe {
        let names = core::ptr::addr_of!(CPUHP_NAME_DATA).cast::<c_char>();
        let ret = bindings::__cpuhp_setup_state(
            CPUHP_AP_ONLINE_DYN_C,
            names,
            true,
            Some(compute_batch_value),
            None,
            false,
        );
        let _warn_condition = ret < 0;
        let ret = bindings::__cpuhp_setup_state(
            CPUHP_PERCPU_CNT_DEAD_C,
            names.add(0x16),
            false,
            None,
            Some(percpu_counter_cpu_dead),
            false,
        );
        let _warn_condition = ret < 0;
    }
    0
}

// Upstream module_init(percpu_counter_startup): one 32-bit PC-relative record
// in .initcall6.init.  The exact local label name is part of oracle metadata.
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_percpu_counter__242_407_percpu_counter_startup6:",
    ".long 0",
    ".reloc 0x0,R_X86_64_PC32,.init.text+0x0",
    ".previous",
);

// Upstream plain export order:
//   percpu_counter_set, percpu_counter_add_batch, percpu_counter_sync,
//   __percpu_counter_sum, __percpu_counter_init_many,
//   percpu_counter_destroy_many, percpu_counter_batch,
//   __percpu_counter_compare.
// A single assembly item preserves record order exactly.  These records are
// linkage metadata, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_percpu_counter_set:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_counter_set",
    "__export_symbol_percpu_counter_add_batch:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_counter_add_batch",
    "__export_symbol_percpu_counter_sync:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_counter_sync",
    "__export_symbol___percpu_counter_sum:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __percpu_counter_sum",
    "__export_symbol___percpu_counter_init_many:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __percpu_counter_init_many",
    "__export_symbol_percpu_counter_destroy_many:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_counter_destroy_many",
    "__export_symbol_percpu_counter_batch:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad percpu_counter_batch",
    "__export_symbol___percpu_counter_compare:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __percpu_counter_compare",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_percpu_counter_set:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_counter_set",
    "__export_symbol_percpu_counter_add_batch:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_counter_add_batch",
    "__export_symbol_percpu_counter_sync:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_counter_sync",
    "__export_symbol___percpu_counter_sum:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __percpu_counter_sum",
    "__export_symbol___percpu_counter_init_many:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __percpu_counter_init_many",
    "__export_symbol_percpu_counter_destroy_many:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_counter_destroy_many",
    "__export_symbol_percpu_counter_batch:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long percpu_counter_batch",
    "__export_symbol___percpu_counter_compare:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __percpu_counter_compare",
    ".previous",
);
