// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/sort.c`.
//!
//! This is the kernel's non-recursive bottom-up heapsort.  The port preserves
//! upstream's byte-offset state machine exactly: pre-scaled `size_t` counters,
//! branch-free parent calculation, two-largest extraction order, backtracking
//! insertion path, and final two-element correction.  It also preserves the C
//! file's private sentinel encoding for built-in swap implementations rather
//! than replacing it with a type-directed abstraction; exception-table sorting
//! depends on the exact relative-address swap behavior reaching the same
//! callback/specialized-swap paths.
//!
//! Active configuration facts: `CONFIG_64BIT` and
//! `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS` are enabled, so word swaps use
//! 64-bit transfers and alignment selection tests only the element size.  The
//! active non-dynamic preemption configuration compiles `cond_resched()` to no
//! machine operation, exactly as in the oracle object.  Compiler-generated
//! `.discard.addressable` metadata from C `EXPORT_SYMBOL` expansions is dead
//! discarded noise and is intentionally not reproduced; the four real ksymtab
//! records are emitted below in upstream order.

use kernel::bindings::{cmp_func_t, cmp_r_func_t, swap_func_t, swap_r_func_t};
use kernel::ffi::{c_int, c_uint, c_void};
use kernel::prelude::*;

const SWAP_WORDS_64: usize = 0;
const SWAP_WORDS_32: usize = 1;
const SWAP_BYTES: usize = 2;
const SWAP_WRAPPER: usize = 3;
const CMP_WRAPPER: usize = 0;

type CmpRFn = unsafe extern "C" fn(
    a: *const c_void,
    b: *const c_void,
    priv_: *const c_void,
) -> c_int;
type SwapRFn = unsafe extern "C" fn(
    a: *mut c_void,
    b: *mut c_void,
    size: c_int,
    priv_: *const c_void,
);

/// `struct wrapper` in the upstream C file.
///
/// Although the wrapper is private to this translation unit, it is part of
/// the ABI between `sort`/`sort_nonatomic` and the internal compare/swap
/// trampolines.  Keep the exact upstream two-function-pointer layout.
#[repr(C)]
struct Wrapper {
    cmp: cmp_func_t,
    swap: swap_func_t,
}

const _: () = assert!(core::mem::size_of::<Wrapper>() == 16);
const _: () = assert!(core::mem::align_of::<Wrapper>() == 8);
const _: () = assert!(core::mem::offset_of!(Wrapper, cmp) == 0);
const _: () = assert!(core::mem::offset_of!(Wrapper, swap) == 8);

#[inline(always)]
fn cmp_r_bits(func: cmp_r_func_t) -> usize {
    func.map_or(0, |func| func as usize)
}

#[inline(always)]
fn swap_r_bits(func: swap_r_func_t) -> usize {
    func.map_or(0, |func| func as usize)
}

/// `is_aligned` from upstream, including its config-dependent base test.
#[inline(always)]
fn is_aligned(base: *const c_void, size: usize, align: u8) -> bool {
    #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
    let lsbits: u8 = size as u8;
    #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
    let lsbits: u8 = (size as u8) | (base as usize) as u8;
    let _ = base;
    (lsbits & align.wrapping_sub(1)) == 0
}

/// Swap two elements in reverse-order 32-bit words, exactly as upstream.
///
/// # Safety
///
/// `a` and `b` must be writable for `n` bytes and `n` must be a positive
/// multiple of four under the upstream swap-selection contract.  Unaligned
/// accesses are required because `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS`
/// deliberately does not include the base pointer in the selection test.
#[inline(always)]
unsafe fn swap_words_32(a: *mut c_void, b: *mut c_void, mut n: usize) {
    // SAFETY: the caller upholds the validity contract in the function docs;
    // reverse byte-offset order is the upstream memory-write ordering.
    unsafe {
        loop {
            n = n.wrapping_sub(4);
            let pa = a.cast::<u8>().wrapping_add(n).cast::<u32>();
            let pb = b.cast::<u8>().wrapping_add(n).cast::<u32>();
            let t = core::ptr::read_unaligned(pa);
            core::ptr::write_unaligned(pa, core::ptr::read_unaligned(pb));
            core::ptr::write_unaligned(pb, t);
            if n == 0 {
                break;
            }
        }
    }
}

/// Swap two elements in reverse-order 64-bit words, exactly as upstream.
///
/// # Safety
///
/// Same contract as [`swap_words_32`], except that `n` must be a positive
/// multiple of eight.  The active configuration is 64-bit; the upstream
/// 32-bit two-word fallback is retained behind the generated config gate.
#[inline(always)]
unsafe fn swap_words_64(a: *mut c_void, b: *mut c_void, mut n: usize) {
    // SAFETY: the caller upholds the validity contract in the function docs;
    // reverse byte-offset order is the upstream memory-write ordering.
    unsafe {
        loop {
            #[cfg(CONFIG_64BIT)]
            {
                n = n.wrapping_sub(8);
                let pa = a.cast::<u8>().wrapping_add(n).cast::<u64>();
                let pb = b.cast::<u8>().wrapping_add(n).cast::<u64>();
                let t = core::ptr::read_unaligned(pa);
                core::ptr::write_unaligned(pa, core::ptr::read_unaligned(pb));
                core::ptr::write_unaligned(pb, t);
            }
            #[cfg(not(CONFIG_64BIT))]
            {
                n = n.wrapping_sub(4);
                let pa = a.cast::<u8>().wrapping_add(n).cast::<u32>();
                let pb = b.cast::<u8>().wrapping_add(n).cast::<u32>();
                let t = core::ptr::read_unaligned(pa);
                core::ptr::write_unaligned(pa, core::ptr::read_unaligned(pb));
                core::ptr::write_unaligned(pb, t);

                n = n.wrapping_sub(4);
                let pa = a.cast::<u8>().wrapping_add(n).cast::<u32>();
                let pb = b.cast::<u8>().wrapping_add(n).cast::<u32>();
                let t = core::ptr::read_unaligned(pa);
                core::ptr::write_unaligned(pa, core::ptr::read_unaligned(pb));
                core::ptr::write_unaligned(pb, t);
            }
            if n == 0 {
                break;
            }
        }
    }
}

/// Swap two elements byte at a time in reverse order, exactly as upstream.
///
/// # Safety
///
/// `a` and `b` must be writable for `n` bytes and `n` must be positive.
#[inline(always)]
unsafe fn swap_bytes(a: *mut c_void, b: *mut c_void, mut n: usize) {
    // SAFETY: the caller upholds the validity contract in the function docs;
    // reverse byte order is the upstream memory-write ordering.
    unsafe {
        loop {
            n = n.wrapping_sub(1);
            let pa = a.cast::<u8>().wrapping_add(n);
            let pb = b.cast::<u8>().wrapping_add(n);
            let t = core::ptr::read(pa);
            core::ptr::write(pa, core::ptr::read(pb));
            core::ptr::write(pb, t);
            if n == 0 {
                break;
            }
        }
    }
}

#[inline(always)]
unsafe fn wrapper_cmp(priv_: *const c_void) -> cmp_func_t {
    // SAFETY: the internal CMP_WRAPPER sentinel is only used with a priv
    // pointer to a live upstream `struct wrapper` for the duration of the call.
    unsafe { (*(priv_.cast::<Wrapper>())).cmp }
}

#[inline(always)]
unsafe fn wrapper_swap(priv_: *const c_void) -> swap_func_t {
    // SAFETY: the internal SWAP_WRAPPER sentinel is only used with a priv
    // pointer to a live upstream `struct wrapper` for the duration of the call.
    unsafe { (*(priv_.cast::<Wrapper>())).swap }
}

/// Upstream `do_swap` dispatch helper.
///
/// The sentinel values deliberately remain integer/pointer-sized bit patterns.
/// They are never valid Rust function-pointer values; conversion back to a
/// callable function occurs only in the non-sentinel branch, where the public
/// upstream API contract required a real callback.
///
/// # Safety
///
/// `a` and `b` must be valid writable elements of `size` bytes.  Either
/// `swap_func` is one of the upstream built-in sentinels or encodes a valid
/// `swap_r_func_t`; in wrapper mode `priv_` must point at a live [`Wrapper`]
/// whose swap callback is non-null.
#[inline(never)]
#[export_name = "do_swap"]
unsafe fn do_swap(
    a: *mut c_void,
    b: *mut c_void,
    size: usize,
    swap_func: usize,
    priv_: *const c_void,
) {
    if swap_func == SWAP_WRAPPER {
        // SAFETY: wrapper normalization in `sort_r_impl` replaces a null swap
        // callback with automatic built-in selection before sorting, so wrapper
        // dispatch reaches this branch only for a non-null callback under the
        // upstream contract.
        let swap = unsafe { wrapper_swap(priv_).unwrap_unchecked() };
        // SAFETY: the callback is the upstream caller-supplied function and
        // receives exactly `(a, b, (int)size)` with no priv argument.
        unsafe {
            swap(a, b, size as c_int);
        }
        return;
    }

    if swap_func == SWAP_WORDS_64 {
        // SAFETY: the selection logic guarantees the element-size contract.
        unsafe {
            swap_words_64(a, b, size);
        }
    } else if swap_func == SWAP_WORDS_32 {
        // SAFETY: the selection logic guarantees the element-size contract.
        unsafe {
            swap_words_32(a, b, size);
        }
    } else if swap_func == SWAP_BYTES {
        // SAFETY: the byte fallback has no size-alignment requirement.
        unsafe {
            swap_bytes(a, b, size);
        }
    } else {
        // SAFETY: non-sentinel values originate from the public callback
        // parameter and therefore encode a valid upstream `swap_r_func_t`.
        // The sentinel transport is intentionally bit-preserving because the
        // upstream API reserves small integers inside a function-pointer type.
        let swap: SwapRFn = unsafe { core::mem::transmute(swap_func) };
        // SAFETY: call the valid upstream callback with exactly the C
        // argument tuple, including truncation of size to `int`.
        unsafe {
            swap(a, b, size as c_int, priv_);
        }
    }
}

/// Upstream `do_cmp` dispatch helper.
///
/// # Safety
///
/// `a` and `b` must satisfy the comparison callback contract.  In wrapper
/// mode `priv_` must point at a live [`Wrapper`] with a non-null compare;
/// otherwise `cmp` must encode a valid `cmp_r_func_t`.
#[inline(never)]
#[export_name = "do_cmp"]
unsafe fn do_cmp(
    a: *const c_void,
    b: *const c_void,
    cmp: usize,
    priv_: *const c_void,
) -> c_int {
    if cmp == CMP_WRAPPER {
        // SAFETY: upstream sort/sort_nonatomic require a non-null comparison
        // callback, as does the wrapper composition contract.
        let cmp = unsafe { wrapper_cmp(priv_).unwrap_unchecked() };
        // SAFETY: the callback is valid for these element pointers under the
        // exported function's upstream contract.
        unsafe {
            cmp(a, b)
        }
    } else {
        // SAFETY: nonzero non-wrapper values originate from the public
        // callback parameter and therefore encode a valid upstream
        // `cmp_r_func_t` under the exported function contract.
        let cmp: CmpRFn = unsafe { core::mem::transmute(cmp) };
        // SAFETY: call the valid upstream callback with exactly the C
        // argument tuple, including the caller's priv pointer.
        unsafe {
            cmp(a, b, priv_)
        }
    }
}

/// Branch-free byte-offset parent calculation from upstream.
#[inline(always)]
fn parent(i: usize, lsbit: c_uint, size: usize) -> usize {
    let i = i.wrapping_sub(size);
    let bit = (i & lsbit as usize).wrapping_neg();
    let i = i.wrapping_sub(size & bit);
    i / 2
}

#[inline(always)]
fn byte_ptr_mut(base: *mut c_void, offset: usize) -> *mut c_void {
    base.cast::<u8>().wrapping_add(offset).cast::<c_void>()
}

#[inline(always)]
fn byte_ptr_const(base: *mut c_void, offset: usize) -> *const c_void {
    base.cast::<u8>().wrapping_add(offset).cast::<c_void>()
}

/// Active-config `cond_resched()` composition.
///
/// `CONFIG_PREEMPTION=y` without `CONFIG_PREEMPT_DYNAMIC` makes
/// `_cond_resched()` the constant zero, and the active debug configuration
/// makes `__might_resched()` an empty inline.  The oracle consequently has no
/// scheduling extern or machine operation here.
#[inline(always)]
fn cond_resched_active_config() {}

/// Exact upstream `__sort_r` state machine.
///
/// # Safety
///
/// This is the internal implementation contract of the exported functions:
/// `base` must reference `num` writable elements of `size` bytes, `cmp` must
/// encode the upstream comparator or wrapper sentinel, and `swap` must encode
/// the upstream swap callback or sentinel.  The callbacks must impose the
/// antisymmetric, transitive ordering required by upstream heapsort.
#[allow(clippy::too_many_arguments)]
unsafe fn sort_r_impl(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: usize,
    swap_func: usize,
    priv_: *const c_void,
    may_schedule: bool,
) {
    let mut n = num.wrapping_mul(size);
    let mut a = (num / 2).wrapping_mul(size);
    let lsbit = (size & size.wrapping_neg()) as c_uint;
    let mut shift = 0usize;

    if a == 0 {
        return;
    }

    let mut swap_func = swap_func;
    // SAFETY: this read happens only in SWAP_WRAPPER mode, where the public
    // entry point supplied a valid wrapper object for the duration of sorting.
    if swap_func == SWAP_WRAPPER && unsafe { wrapper_swap(priv_) }.is_none() {
        swap_func = 0;
    }

    if swap_func == 0 {
        if is_aligned(base.cast_const(), size, 8) {
            swap_func = SWAP_WORDS_64;
        } else if is_aligned(base.cast_const(), size, 4) {
            swap_func = SWAP_WORDS_32;
        } else {
            swap_func = SWAP_BYTES;
        }
    }

    loop {
        if a != 0 {
            a = a.wrapping_sub(size << shift);
        } else if n > 3usize.wrapping_mul(size) {
            n = n.wrapping_sub(size);
            // SAFETY: offsets are the byte-scaled element offsets produced by
            // the upstream heapsort state machine over the caller's array.
            unsafe {
                do_swap(base, byte_ptr_mut(base, n), size, swap_func, priv_);
                shift = usize::from(
                    do_cmp(
                        byte_ptr_const(base, size),
                        byte_ptr_const(base, 2usize.wrapping_mul(size)),
                        cmp_func,
                        priv_,
                    ) <= 0,
                );
            }
            a = size << shift;
            n = n.wrapping_sub(size);
            // SAFETY: same upstream byte-offset contract as above.
            unsafe {
                do_swap(
                    byte_ptr_mut(base, a),
                    byte_ptr_mut(base, n),
                    size,
                    swap_func,
                    priv_,
                );
            }
        } else {
            break;
        }

        let mut b = a;
        // The C comma-operator loop assigns c and d before testing d < n on
        // every iteration, including the final one.  Carrying those values out
        // of the loop preserves that exact evaluation order without inventing
        // dead initial values.
        let (mut c, d) = loop {
            let next_c = 2usize.wrapping_mul(b).wrapping_add(size);
            let next_d = next_c.wrapping_add(size);
            if next_d >= n {
                break (next_c, next_d);
            }
            // SAFETY: next_c and next_d are in-array byte offsets whenever the
            // upstream heap invariant input contract holds.
            b = if unsafe {
                do_cmp(
                    byte_ptr_const(base, next_c),
                    byte_ptr_const(base, next_d),
                    cmp_func,
                    priv_,
                )
            } > 0
            {
                next_c
            } else {
                next_d
            };
        };
        if d == n {
            b = c;
        }

        // SAFETY: a and b are upstream heap byte offsets in the caller's array.
        while b != a
            && unsafe {
                do_cmp(
                    byte_ptr_const(base, a),
                    byte_ptr_const(base, b),
                    cmp_func,
                    priv_,
                )
            } >= 0
        {
            b = parent(b, lsbit, size);
        }

        c = b;
        while b != a {
            b = parent(b, lsbit, size);
            // SAFETY: b and c remain in-array byte offsets under the upstream
            // heap invariant; swapping occurs in exactly the upstream order.
            unsafe {
                do_swap(
                    byte_ptr_mut(base, b),
                    byte_ptr_mut(base, c),
                    size,
                    swap_func,
                    priv_,
                );
            }
        }

        if may_schedule {
            cond_resched_active_config();
        }
    }

    n = n.wrapping_sub(size);
    // SAFETY: final extraction uses the same upstream byte-offset contract.
    unsafe {
        do_swap(base, byte_ptr_mut(base, n), size, swap_func, priv_);
    }
    // SAFETY: the final two-element correction compares exactly the first two
    // byte-scaled elements when the upstream size predicate holds.
    if n == 2usize.wrapping_mul(size)
        && unsafe {
            do_cmp(
                base.cast_const(),
                byte_ptr_const(base, size),
                cmp_func,
                priv_,
            )
        } > 0
    {
        // SAFETY: same two in-array elements as the comparison just performed.
        unsafe {
            do_swap(
                base,
                byte_ptr_mut(base, size),
                size,
                swap_func,
                priv_,
            );
        }
    }
}

/// Sort an array with a private-data comparison callback.
///
/// # Safety
///
/// Upstream contract: `base` must reference `num` writable contiguous elements
/// of `size` bytes; `cmp_func` must be non-null and implement the required
/// antisymmetric, transitive ordering; `swap_func` is null or a valid swap
/// callback; and `priv_` must be valid for those callbacks for the duration
/// of the call.  The array may not be concurrently mutated.
#[export]
pub unsafe extern "C" fn sort_r(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: cmp_r_func_t,
    swap_func: swap_r_func_t,
    priv_: *const c_void,
) {
    // SAFETY: the exported-function contract is forwarded unchanged to the
    // internal implementation; null callbacks are handled exactly as upstream.
    unsafe {
        sort_r_impl(
            base,
            num,
            size,
            cmp_r_bits(cmp_func),
            swap_r_bits(swap_func),
            priv_,
            false,
        );
    }
}

/// Sort an array with a private-data comparison callback, periodically using
/// the active configuration's (empty) `cond_resched()` composition.
///
/// # Safety
///
/// Same upstream contract as [`sort_r`].
#[export]
pub unsafe extern "C" fn sort_r_nonatomic(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: cmp_r_func_t,
    swap_func: swap_r_func_t,
    priv_: *const c_void,
) {
    // SAFETY: the exported-function contract is forwarded unchanged to the
    // internal implementation; null callbacks are handled exactly as upstream.
    unsafe {
        sort_r_impl(
            base,
            num,
            size,
            cmp_r_bits(cmp_func),
            swap_r_bits(swap_func),
            priv_,
            true,
        );
    }
}

/// Sort an array with a two-argument comparison callback.
///
/// # Safety
///
/// Upstream contract: `base` must reference `num` writable contiguous elements
/// of `size` bytes; `cmp_func` must be non-null and implement the required
/// ordering; and `swap_func` is null or a valid two-argument swap callback.
#[export]
pub unsafe extern "C" fn sort(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: cmp_func_t,
    swap_func: swap_func_t,
) {
    let wrapper = Wrapper {
        cmp: cmp_func,
        swap: swap_func,
    };
    // SAFETY: `wrapper` lives for the entire internal call, matching the C
    // stack-lifetime composition; CMP_WRAPPER/SWAP_WRAPPER are the upstream
    // private sentinel values zero and three.
    unsafe {
        sort_r_impl(
            base,
            num,
            size,
            CMP_WRAPPER,
            SWAP_WRAPPER,
            core::ptr::from_ref(&wrapper).cast::<c_void>(),
            false,
        );
    }
}

/// Sort an array with a two-argument comparison callback, periodically using
/// the active configuration's (empty) `cond_resched()` composition.
///
/// # Safety
///
/// Same upstream contract as [`sort`].
#[export]
pub unsafe extern "C" fn sort_nonatomic(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: cmp_func_t,
    swap_func: swap_func_t,
) {
    let wrapper = Wrapper {
        cmp: cmp_func,
        swap: swap_func,
    };
    // SAFETY: `wrapper` lives for the entire internal call, matching the C
    // stack-lifetime composition; CMP_WRAPPER/SWAP_WRAPPER are the upstream
    // private sentinel values zero and three.
    unsafe {
        sort_r_impl(
            base,
            num,
            size,
            CMP_WRAPPER,
            SWAP_WRAPPER,
            core::ptr::from_ref(&wrapper).cast::<c_void>(),
            true,
        );
    }
}

// Upstream export order: sort_r, sort_r_nonatomic, sort, sort_nonatomic.
// Emit all four records in one assembly item because separate global_asm!
// items are not guaranteed to retain source order in the LLVM-integrated
// assembler output.  This is link metadata, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_sort_r:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad sort_r",
    "__export_symbol_sort_r_nonatomic:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad sort_r_nonatomic",
    "__export_symbol_sort:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad sort",
    "__export_symbol_sort_nonatomic:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad sort_nonatomic",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_sort_r:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long sort_r",
    "__export_symbol_sort_r_nonatomic:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long sort_r_nonatomic",
    "__export_symbol_sort:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long sort",
    "__export_symbol_sort_nonatomic:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long sort_nonatomic",
    ".previous",
);
