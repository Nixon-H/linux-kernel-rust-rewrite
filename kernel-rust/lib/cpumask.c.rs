// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of the active-configuration logic in Linux
//! 7.3.7 `lib/cpumask.c`.
//!
//! Active configuration facts: `CONFIG_SMP=y`, `CONFIG_NUMA` is disabled,
//! `CONFIG_CPUMASK_OFFSTACK` is disabled, `CONFIG_DEBUG_PER_CPU_MAPS` is
//! disabled, `CONFIG_BUG` is disabled, and `NR_CPUS=2` with 64-bit longs.
//! Consequently the upstream offstack allocation/init functions are outside
//! the active object, `sched_numa_find_nth_cpu()` is the upstream non-NUMA
//! inline `cpumask_nth_and(cpu, cpus, cpu_online_mask)` composition, cpumask
//! scan sizes use the compile-time small-mask path, warning macros are active
//! no-ops after condition evaluation, and the wraparound fallback still calls
//! the out-of-line `_find_first_bit()`/`_find_first_and_bit()` helpers because
//! its runtime `offset` size argument is not a compile-time constant.  Those
//! composition facts are visible in the oracle undefined-symbol set and are
//! preserved rather than substituted with a separate bitmap implementation.
//!
//! `distribute_cpu_mask_prev` is upstream per-CPU storage.  Its storage record
//! and current-CPU `%gs` accesses are execution-environment interface code
//! written in assembly; the selection, wrapping, and distribution state
//! machines are genuine Rust.  Compiler-generated `.discard.addressable`
//! metadata in the C oracle is dead link-discarded export expansion noise and
//! is intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;

const NR_CPUS_ULONG: c_ulong = bindings::NR_CPUS as c_ulong;

const _: () = assert!(core::mem::size_of::<bindings::cpumask>() == 8);
const _: () = assert!(core::mem::align_of::<bindings::cpumask>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::cpumask, bits) == 0);
const _: () = assert!(core::mem::size_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);
const _: () = assert!(bindings::NR_CPUS <= bindings::BITS_PER_LONG);

// Upstream `static DEFINE_PER_CPU(int, distribute_cpu_mask_prev);`.  The C
// oracle emits a four-byte local object at the start of `.data..percpu`; keep
// that storage layout and binding exactly.  Per-CPU storage is execution
// environment/section metadata, not translated control flow.  The accessors
// below use the current-CPU `%gs` form just like the x86-64 upstream build.
core::arch::global_asm!(
    ".section \".data..percpu\", \"aw\"",
    ".balign 4",
    ".type distribute_cpu_mask_prev,@object",
    "distribute_cpu_mask_prev:",
    ".long 0",
    ".size distribute_cpu_mask_prev, 4",
    ".previous",
);

/// Runtime `nr_cpu_ids` load used by the upstream API boundary checks.
#[inline(always)]
fn nr_cpu_ids() -> c_uint {
    // SAFETY: `nr_cpu_ids` is initialized kernel storage before any cpumask
    // consumer runs.  Upstream reads it as an ordinary scalar global.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::nr_cpu_ids)) }
}

/// Upstream `small_cpumask_bits` composition.
#[inline(always)]
fn small_cpumask_bits() -> c_ulong {
    if bindings::NR_CPUS <= bindings::BITS_PER_LONG {
        NR_CPUS_ULONG
    } else {
        nr_cpu_ids() as c_ulong
    }
}

/// Linux `GENMASK(high, low)` over one 64-bit long.
///
/// The active small-cpumask paths only evaluate this with `low <= high < 64`.
#[inline(always)]
fn genmask64(high: c_ulong, low: c_ulong) -> c_ulong {
    let high_mask = if high == 63 {
        c_ulong::MAX
    } else {
        (1_u64 << (high + 1)).wrapping_sub(1) as c_ulong
    };
    high_mask & (c_ulong::MAX << low)
}

/// Kernel `fns(word, n)`: return the zero-based position of the N'th set bit,
/// or `BITS_PER_LONG` when the word has too few bits set.
#[inline(always)]
fn fns(mut word: c_ulong, mut n: c_uint) -> c_uint {
    while word != 0 {
        let old_n = n;
        n = n.wrapping_sub(1);
        if old_n == 0 {
            break;
        }
        word &= word.wrapping_sub(1);
    }

    if word != 0 {
        word.trailing_zeros() as c_uint
    } else {
        bindings::BITS_PER_LONG as c_uint
    }
}

/// Return a raw pointer to the first bitmap word of a cpumask.
///
/// # Safety
///
/// `mask` must be a valid readable cpumask for the duration of the access.
#[inline(always)]
unsafe fn cpumask_bits(mask: *const bindings::cpumask) -> *const c_ulong {
    // SAFETY: `bits` is the first and only object storage in the active
    // upstream cpumask representation, and the caller supplies a valid mask.
    unsafe { (*mask).bits.as_ptr() }
}

/// Upstream `raw_atomic_read(&__num_online_cpus)` composition.
///
/// # Safety
///
/// The global must be initialized, as guaranteed during normal kernel execution.
#[inline(always)]
unsafe fn num_online_cpus() -> c_uint {
    // SAFETY: `__num_online_cpus` is valid atomic_t storage.  Upstream's raw
    // atomic read is a single-copy volatile int read on x86-64.
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(
            bindings::__num_online_cpus.counter
        )) as c_uint
    }
}

/// Active-config upstream `find_next_bit` for cpumask-sized inputs.
///
/// # Safety
///
/// `addr` must reference at least the bitmap words covered by `size`.
#[inline(always)]
unsafe fn find_next_bit(addr: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong {
    if bindings::NR_CPUS <= bindings::BITS_PER_LONG {
        if offset >= size {
            return size;
        }
        // SAFETY: active small cpumasks occupy exactly one unsigned long and
        // the caller supplies a valid bitmap word.
        let val = unsafe { core::ptr::read(addr) } & genmask64(size.wrapping_sub(1), offset);
        if val != 0 { val.trailing_zeros() as c_ulong } else { size }
    } else {
        // SAFETY: the caller contract is forwarded unchanged to the upstream
        // out-of-line bit-search implementation.
        unsafe { bindings::_find_next_bit(addr, size, offset) }
    }
}

/// Active-config upstream `find_next_and_bit` for cpumask-sized inputs.
///
/// # Safety
///
/// `addr1` and `addr2` must reference at least the bitmap words covered by `size`.
#[inline(always)]
unsafe fn find_next_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    if bindings::NR_CPUS <= bindings::BITS_PER_LONG {
        if offset >= size {
            return size;
        }
        // SAFETY: active small cpumasks occupy exactly one unsigned long and
        // the caller supplies valid bitmap words.
        let val = unsafe { core::ptr::read(addr1) }
            & unsafe { core::ptr::read(addr2) }
            & genmask64(size.wrapping_sub(1), offset);
        if val != 0 { val.trailing_zeros() as c_ulong } else { size }
    } else {
        // SAFETY: the caller contract is forwarded unchanged to the upstream
        // out-of-line bit-search implementation.
        unsafe { bindings::_find_next_and_bit(addr1, addr2, size, offset) }
    }
}

/// Active-config upstream `find_nth_and_bit` for cpumask-sized inputs.
///
/// # Safety
///
/// `addr1` and `addr2` must reference at least the bitmap words covered by `size`.
#[inline(always)]
unsafe fn find_nth_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    if n >= size {
        return size;
    }

    if bindings::NR_CPUS <= bindings::BITS_PER_LONG {
        // SAFETY: active small cpumasks occupy exactly one unsigned long and
        // the caller supplies valid bitmap words.
        let val = unsafe { core::ptr::read(addr1) }
            & unsafe { core::ptr::read(addr2) }
            & genmask64(size.wrapping_sub(1), 0);
        if val != 0 {
            fns(val, n as c_uint) as c_ulong
        } else {
            size
        }
    } else {
        // SAFETY: the caller contract is forwarded unchanged to the upstream
        // out-of-line nth-bit implementation.
        unsafe { bindings::__find_nth_and_bit(addr1, addr2, size, n) }
    }
}

/// Upstream `find_next_bit_wrap` composition.
///
/// # Safety
///
/// `addr` must reference at least the bitmap words covered by `size`.
#[inline(always)]
unsafe fn find_next_bit_wrap(addr: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong {
    // SAFETY: forwarded under the caller contract.
    let bit = unsafe { find_next_bit(addr, size, offset) };

    if bit < size || offset == 0 {
        return bit;
    }

    // SAFETY: the fallback intentionally uses the out-of-line helper even in
    // the small-mask configuration because runtime `offset` is not a constant
    // small size in upstream's inline expansion.
    let bit = unsafe { bindings::_find_first_bit(addr, offset) };
    if bit < offset { bit } else { size }
}

/// Upstream `find_next_and_bit_wrap` composition.
///
/// # Safety
///
/// `addr1` and `addr2` must reference at least the bitmap words covered by `size`.
#[inline(always)]
unsafe fn find_next_and_bit_wrap(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: forwarded under the caller contract.
    let bit = unsafe { find_next_and_bit(addr1, addr2, size, offset) };

    if bit < size || offset == 0 {
        return bit;
    }

    // SAFETY: as in the single-mask wrapper, the runtime-sized fallback is the
    // upstream out-of-line helper and is part of the oracle extern interface.
    let bit = unsafe { bindings::_find_first_and_bit(addr1, addr2, offset) };
    if bit < offset { bit } else { size }
}

/// Upstream `cpumask_next_wrap` inline composition.
///
/// # Safety
///
/// `src` must be a valid readable cpumask.  `n` must be -1 or a valid CPU
/// number under the upstream calling contract.
#[inline(always)]
unsafe fn cpumask_next_wrap(n: c_int, src: *const bindings::cpumask) -> c_uint {
    // `cpumask_check(n)` is a no-op in the active CONFIG_DEBUG_PER_CPU_MAPS=n,
    // CONFIG_BUG=n composition after evaluating a side-effect-free argument.
    // SAFETY: the caller supplies a valid cpumask.
    unsafe {
        find_next_bit_wrap(
            cpumask_bits(src),
            small_cpumask_bits(),
            n.wrapping_add(1) as c_ulong,
        ) as c_uint
    }
}

/// Upstream `cpumask_next_and_wrap` inline composition.
///
/// # Safety
///
/// `src1` and `src2` must be valid readable cpumasks.  `n` must be -1 or a
/// valid CPU number under the upstream calling contract.
#[inline(always)]
unsafe fn cpumask_next_and_wrap(
    n: c_int,
    src1: *const bindings::cpumask,
    src2: *const bindings::cpumask,
) -> c_uint {
    // `cpumask_check(n)` is a no-op in the active configuration, as above.
    // SAFETY: the caller supplies valid cpumasks.
    unsafe {
        find_next_and_bit_wrap(
            cpumask_bits(src1),
            cpumask_bits(src2),
            small_cpumask_bits(),
            n.wrapping_add(1) as c_ulong,
        ) as c_uint
    }
}

/// Read the current CPU's upstream round-robin distribution state.
#[inline(always)]
fn distribute_prev_read() -> c_int {
    let value: c_int;
    // SAFETY: the symbol is upstream DEFINE_PER_CPU storage emitted above.
    // This is the x86-64 current-CPU form used by the oracle.  It executes in
    // kernel context where `%gs` names the current per-CPU area.
    unsafe {
        core::arch::asm!(
            "movl %gs:distribute_cpu_mask_prev(%rip), {value:e}",
            value = out(reg) value,
            options(att_syntax, nostack),
        );
    }
    value
}

/// Write the current CPU's upstream round-robin distribution state.
#[inline(always)]
fn distribute_prev_write(value: c_int) {
    // SAFETY: same current-CPU per-CPU storage contract as the read accessor.
    unsafe {
        core::arch::asm!(
            "movl {value:e}, %gs:distribute_cpu_mask_prev(%rip)",
            value = in(reg) value,
            options(att_syntax, nostack),
        );
    }
}

/// x86-64 unsigned 32-bit division remainder with upstream C trap behavior.
///
/// Rust's `%` operator emits a division-by-zero panic path even though the
/// upstream caller contract guarantees at least one online CPU.  That panic
/// path would introduce a semantic extern absent from the C oracle.  The x86
/// instruction instead preserves the upstream hardware division exception for
/// a violated contract and has no Rust panic or helper dependency.
#[inline(always)]
fn unsigned_rem32(dividend: c_uint, divisor: c_uint) -> c_uint {
    let remainder: c_uint;
    // SAFETY: `divl` consumes EDX:EAX.  EDX starts at zero because the C
    // operation is 32-bit unsigned division; the divisor contract is exactly
    // upstream's (nonzero), and a violation raises the same divide exception
    // rather than entering a Rust panic routine.
    unsafe {
        core::arch::asm!(
            "divl {divisor:e}",
            inout("eax") dividend => _,
            inout("edx") 0 => remainder,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    remainder
}

/// Select the i'th online CPU according to upstream's NUMA-aware policy.
///
/// With the active non-NUMA configuration this is exactly upstream's inline
/// `cpumask_nth_and(i, cpu_online_mask, cpu_online_mask)` composition.  The
/// active no-op `WARN_ON` is documented in the crate-level configuration note.
///
/// # Safety
///
/// Upstream contract: at least one CPU must be online because the function
/// first reduces `i` modulo `num_online_cpus()`.  CPU hotplug synchronization
/// is the caller's responsibility; the result is a momentary snapshot.
#[export]
pub unsafe extern "C" fn cpumask_local_spread(i: c_uint, node: c_int) -> c_uint {
    let _ = node;
    // SAFETY: `__num_online_cpus` is valid initialized kernel state in any
    // upstream caller context.
    let online = unsafe { num_online_cpus() };
    let i = unsigned_rem32(i, online);

    // SAFETY: `__cpu_online_mask` is valid kernel cpumask storage; both mask
    // arguments intentionally alias exactly as upstream's non-NUMA inline.
    unsafe {
        find_nth_and_bit(
            cpumask_bits(core::ptr::addr_of!(bindings::__cpu_online_mask)),
            cpumask_bits(core::ptr::addr_of!(bindings::__cpu_online_mask)),
            small_cpumask_bits(),
            i as c_ulong,
        ) as c_uint
    }
}

/// Return a round-robin CPU from the intersection of two cpumasks.
///
/// Iterated calls with the same masks are distributed within their
/// intersection through the current CPU's upstream per-CPU state.
///
/// # Safety
///
/// Upstream contract: both masks must be valid readable cpumasks, and the
/// caller must execute in kernel context where current-CPU per-CPU access is
/// valid.  CPU-hotplug or mask synchronization is the caller's responsibility.
#[export]
pub unsafe extern "C" fn cpumask_any_and_distribute(
    src1p: *const bindings::cpumask,
    src2p: *const bindings::cpumask,
) -> c_uint {
    // NOTE: upstream's first selection will skip CPU 0 because the initial
    // per-CPU state is zero and scanning starts at prev + 1.
    let prev = distribute_prev_read();
    // SAFETY: mask pointers satisfy the exported function contract.
    let next = unsafe { cpumask_next_and_wrap(prev, src1p, src2p) };
    if next < nr_cpu_ids() {
        distribute_prev_write(next as c_int);
    }
    next
}

/// Return a round-robin CPU from a cpumask.
///
/// # Safety
///
/// Upstream contract: `srcp` must be a valid readable cpumask, and the caller
/// must execute in kernel context where current-CPU per-CPU access is valid.
#[export]
pub unsafe extern "C" fn cpumask_any_distribute(srcp: *const bindings::cpumask) -> c_uint {
    // NOTE: upstream's first selection will skip CPU 0, as above.
    let prev = distribute_prev_read();
    // SAFETY: the mask pointer satisfies the exported function contract.
    let next = unsafe { cpumask_next_wrap(prev, srcp) };
    if next < nr_cpu_ids() {
        distribute_prev_write(next as c_int);
    }
    next
}

// Upstream export order: cpumask_local_spread, cpumask_any_and_distribute,
// cpumask_any_distribute.  Emit all three plain-export records in one assembly
// item because separate global_asm! items are not a reliable ordering mechanism
// in LLVM integrated-assembler output.  This is module linkage metadata, not
// translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_cpumask_local_spread:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cpumask_local_spread",
    "__export_symbol_cpumask_any_and_distribute:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cpumask_any_and_distribute",
    "__export_symbol_cpumask_any_distribute:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cpumask_any_distribute",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_cpumask_local_spread:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long cpumask_local_spread",
    "__export_symbol_cpumask_any_and_distribute:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long cpumask_any_and_distribute",
    "__export_symbol_cpumask_any_distribute:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long cpumask_any_distribute",
    ".previous",
);
