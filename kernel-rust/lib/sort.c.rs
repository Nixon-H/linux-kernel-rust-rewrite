// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel's type-erased array heapsort.
//!
//! The heap construction, bottom-up sift-down, element swapping and callback dispatch are
//! implemented in Rust. Unsafe code is unavoidable at the C ABI because callers provide type-erased
//! raw memory and C comparison/swap callbacks. The implementation isolates raw memory accesses in
//! small operations and keeps index arithmetic explicit. No C fallback or C export shim is used.

use kernel::bindings;
use kernel::prelude::*;

type CmpRFn = unsafe extern "C" fn(*const c_void, *const c_void, *const c_void) -> c_int;
type SwapRFn = unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *const c_void);

#[repr(C)]
struct SortWrapper {
    cmp: bindings::cmp_func_t,
    swap: bindings::swap_func_t,
}

#[derive(Copy, Clone)]
enum CmpImpl {
    Raw(CmpRFn, *const c_void),
    Legacy(*const SortWrapper),
}

#[derive(Copy, Clone)]
enum SwapImpl {
    Words64,
    Words32,
    Bytes,
    Raw(SwapRFn, *const c_void),
    Legacy(*const SortWrapper),
}

/// Call the selected comparison callback.
///
/// # Safety
///
/// The callback and its private data must satisfy the caller's C ABI contract. The compared
/// pointers must be valid element pointers for the duration of the callback.
unsafe fn compare(a: *const c_void, b: *const c_void, cmp: CmpImpl) -> c_int {
    match cmp {
        CmpImpl::Raw(function, priv_) => unsafe { function(a, b, priv_) },
        CmpImpl::Legacy(wrapper) => {
            // SAFETY: `wrapper` points to the live stack wrapper for the duration of the sort.
            let function = unsafe { (*wrapper).cmp };
            match function {
                Some(function) => unsafe { function(a, b) },
                // A null comparison callback is already outside the API contract. Keep that
                // invalid input deterministic rather than branching through a null pointer.
                None => 0,
            }
        }
    }
}

/// Return `base + offset` as a type-erased byte pointer.
///
/// # Safety
///
/// The resulting pointer must remain within the caller-provided array allocation. The sorting
/// algorithm only passes offsets below `num * size` for valid inputs.
unsafe fn byte_offset(base: *mut c_void, offset: usize) -> *mut c_void {
    unsafe { base.cast::<u8>().add(offset).cast::<c_void>() }
}

/// Return `base + offset` as a type-erased const byte pointer.
///
/// # Safety
///
/// Same allocation requirement as [`byte_offset`].
unsafe fn byte_offset_const(base: *mut c_void, offset: usize) -> *const c_void {
    unsafe { base.cast::<u8>().add(offset).cast::<c_void>() }
}

/// Exchange two elements using 32-bit words.
///
/// # Safety
///
/// `a` and `b` must be valid for reading and writing `n` bytes, `n` must be nonzero and a multiple
/// of four, and the element storage must satisfy the alignment contract used by the caller.
unsafe fn swap_words_32(a: *mut c_void, b: *mut c_void, n: usize) {
    let mut remaining = n;
    loop {
        remaining = remaining.wrapping_sub(4);
        // SAFETY: The caller guarantees that both element regions are valid for `n` bytes and
        // that word accesses are valid for this selected alignment mode.
        unsafe {
            let a_word = a.cast::<u8>().add(remaining).cast::<u32>();
            let b_word = b.cast::<u8>().add(remaining).cast::<u32>();
            let temporary = a_word.read();
            a_word.write(b_word.read());
            b_word.write(temporary);
        }
        if remaining == 0 {
            break;
        }
    }
}

/// Exchange two elements using 64-bit words where the target supports them.
///
/// # Safety
///
/// Same requirements as [`swap_words_32`], except that `n` must be a multiple of eight.
unsafe fn swap_words_64(a: *mut c_void, b: *mut c_void, n: usize) {
    let mut remaining = n;
    loop {
        #[cfg(CONFIG_64BIT)]
        {
            remaining = remaining.wrapping_sub(8);
            // SAFETY: The caller guarantees validity and alignment for these word accesses.
            unsafe {
                let a_word = a.cast::<u8>().add(remaining).cast::<u64>();
                let b_word = b.cast::<u8>().add(remaining).cast::<u64>();
                let temporary = a_word.read();
                a_word.write(b_word.read());
                b_word.write(temporary);
            }
        }

        #[cfg(not(CONFIG_64BIT))]
        {
            // Use two 32-bit transfers, matching the upstream C implementation on 32-bit targets.
            for _ in 0..2 {
                remaining = remaining.wrapping_sub(4);
                // SAFETY: The caller guarantees validity and alignment for these word accesses.
                unsafe {
                    let a_word = a.cast::<u8>().add(remaining).cast::<u32>();
                    let b_word = b.cast::<u8>().add(remaining).cast::<u32>();
                    let temporary = a_word.read();
                    a_word.write(b_word.read());
                    b_word.write(temporary);
                }
            }
        }

        if remaining == 0 {
            break;
        }
    }
}

/// Exchange two elements one byte at a time.
///
/// # Safety
///
/// `a` and `b` must be valid for reading and writing `n` bytes and `n` must be nonzero.
unsafe fn swap_bytes(a: *mut c_void, b: *mut c_void, n: usize) {
    let mut remaining = n;
    loop {
        remaining = remaining.wrapping_sub(1);
        // SAFETY: The caller guarantees both byte ranges are valid for `n` bytes.
        unsafe {
            let a_byte = a.cast::<u8>().add(remaining);
            let b_byte = b.cast::<u8>().add(remaining);
            let temporary = a_byte.read();
            a_byte.write(b_byte.read());
            b_byte.write(temporary);
        }
        if remaining == 0 {
            break;
        }
    }
}

fn is_aligned(base: *mut c_void, size: usize, align: usize) -> bool {
    #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
    let lsbits = (size as u8) | (base as usize) as u8;
    #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
    let lsbits = {
        let _ = base;
        size as u8
    };
    (lsbits & (align as u8).wrapping_sub(1)) == 0
}

fn default_swap(base: *mut c_void, size: usize) -> SwapImpl {
    if is_aligned(base, size, 8) {
        SwapImpl::Words64
    } else if is_aligned(base, size, 4) {
        SwapImpl::Words32
    } else {
        SwapImpl::Bytes
    }
}

/// Perform one element exchange through the selected mechanism.
///
/// # Safety
///
/// `a` and `b` must designate valid element storage of `size` bytes. Custom callbacks must uphold
/// their C ABI contracts.
unsafe fn do_swap(a: *mut c_void, b: *mut c_void, size: usize, swap: SwapImpl) {
    match swap {
        SwapImpl::Words64 => unsafe { swap_words_64(a, b, size) },
        SwapImpl::Words32 => unsafe { swap_words_32(a, b, size) },
        SwapImpl::Bytes => unsafe { swap_bytes(a, b, size) },
        SwapImpl::Raw(function, priv_) => unsafe { function(a, b, size as c_int, priv_) },
        SwapImpl::Legacy(wrapper) => {
            // SAFETY: `wrapper` points to the live stack wrapper for the duration of the sort.
            let function = unsafe { (*wrapper).swap };
            if let Some(function) = function {
                unsafe { function(a, b, size as c_int) };
            }
        }
    }
}

fn parent(mut index: usize, lsbit: usize, size: usize) -> usize {
    index = index.wrapping_sub(size);
    index = index.wrapping_sub(size & (0usize.wrapping_sub(index & lsbit)));
    index / 2
}

#[inline]
fn reschedule_point() {
    #[cfg(CONFIG_DEBUG_ATOMIC_SLEEP)]
    unsafe {
        // SAFETY: This is a scheduler debug annotation. The file string is static and NUL
        // terminated; the exact line is diagnostic metadata rather than a correctness input.
        bindings::__might_resched(c"sort_rust.rs".as_ptr().cast(), line!() as c_int, 0);
    }

    #[cfg(any(not(CONFIG_PREEMPTION), CONFIG_PREEMPT_DYNAMIC))]
    unsafe {
        // SAFETY: `__cond_resched` is a kernel scheduler entry point with no caller-owned data
        // contract. In configurations using a dynamic static call this direct call is
        // conservative: `cond_resched` is a scheduling hint, and performing the underlying check
        // is safe even if the static call would have selected a cheaper implementation.
        bindings::__cond_resched();
    }
}

/// Sort type-erased memory using the same bottom-up heapsort algorithm as upstream Linux.
///
/// # Safety
///
/// `base` must point to `num` contiguous elements of `size` bytes and must be valid for reads and
/// writes for the entire call. The comparison callback must impose a transitive antisymmetric
/// ordering. Custom swap callbacks must exchange complete elements. These are the upstream C ABI
/// requirements; violating them can corrupt memory just as in C.
unsafe fn sort_impl(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp: CmpImpl,
    swap: SwapImpl,
    may_schedule: bool,
) {
    let mut n = num.wrapping_mul(size);
    let mut a = (num / 2).wrapping_mul(size);
    let lsbit = size & size.wrapping_neg();
    let mut shift = 0usize;

    if a == 0 {
        return;
    }

    loop {
        let mut b;
        let mut c;
        let mut d;

        if a != 0 {
            a = a.wrapping_sub(size << shift);
        } else if n > size.wrapping_mul(3) {
            n = n.wrapping_sub(size);
            unsafe {
                do_swap(base, byte_offset(base, n), size, swap);
            }
            shift = usize::from(
                unsafe {
                    compare(
                        byte_offset_const(base, size),
                        byte_offset_const(base, size.wrapping_mul(2)),
                        cmp,
                    )
                } <= 0,
            );
            a = size << shift;
            n = n.wrapping_sub(size);
            unsafe {
                do_swap(byte_offset(base, a), byte_offset(base, n), size, swap);
            }
        } else {
            break;
        }

        b = a;
        loop {
            c = b.wrapping_mul(2).wrapping_add(size);
            d = c.wrapping_add(size);
            if d >= n {
                if d == n {
                    b = c;
                }
                break;
            }
            b = if unsafe { compare(byte_offset_const(base, c), byte_offset_const(base, d), cmp) }
                > 0
            {
                c
            } else {
                d
            };
        }

        while b != a
            && unsafe { compare(byte_offset_const(base, a), byte_offset_const(base, b), cmp) } >= 0
        {
            b = parent(b, lsbit, size);
        }

        c = b;
        while b != a {
            b = parent(b, lsbit, size);
            unsafe {
                do_swap(byte_offset(base, b), byte_offset(base, c), size, swap);
            }
        }

        if may_schedule {
            reschedule_point();
        }
    }

    n = n.wrapping_sub(size);
    unsafe {
        do_swap(base, byte_offset(base, n), size, swap);
    }
    if n == size.wrapping_mul(2)
        && unsafe {
            compare(
                byte_offset_const(base, 0),
                byte_offset_const(base, size),
                cmp,
            )
        } > 0
    {
        unsafe {
            do_swap(base, byte_offset(base, size), size, swap);
        }
    }
}

fn raw_swap(swap_func: bindings::swap_r_func_t, priv_: *const c_void) -> Option<SwapImpl> {
    swap_func.map(|function| SwapImpl::Raw(function as SwapRFn, priv_))
}

fn legacy_cmp(wrapper: *const SortWrapper) -> CmpImpl {
    CmpImpl::Legacy(wrapper)
}

fn legacy_swap(wrapper: *const SortWrapper, has_swap: bool) -> Option<SwapImpl> {
    has_swap.then_some(SwapImpl::Legacy(wrapper))
}

unsafe fn sort_r_impl(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_r_func_t,
    swap_func: bindings::swap_r_func_t,
    priv_: *const c_void,
    may_schedule: bool,
) {
    let cmp = cmp_func.map(|function| CmpImpl::Raw(function as CmpRFn, priv_));
    let Some(cmp) = cmp else {
        // A null comparison callback is invalid input. Returning without touching the caller's
        // memory is deterministic hardening for that API violation.
        return;
    };
    let swap = raw_swap(swap_func, priv_).unwrap_or_else(|| default_swap(base, size));
    unsafe { sort_impl(base, num, size, cmp, swap, may_schedule) };
}

unsafe fn sort_legacy_impl(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_func_t,
    swap_func: bindings::swap_func_t,
    may_schedule: bool,
) {
    let wrapper = SortWrapper {
        cmp: cmp_func,
        swap: swap_func,
    };
    let cmp = legacy_cmp(&wrapper);
    let swap =
        legacy_swap(&wrapper, swap_func.is_some()).unwrap_or_else(|| default_swap(base, size));
    unsafe { sort_impl(base, num, size, cmp, swap, may_schedule) };
}

/// Sort an array with a comparison callback that receives caller-private data.
///
/// # Safety
///
/// The caller must uphold the type-erased memory, callback and private-data contracts documented
/// for [`sort_impl`] and by `include/linux/sort.h`.
#[export]
pub unsafe extern "C" fn sort_r(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_r_func_t,
    swap_func: bindings::swap_r_func_t,
    priv_: *const c_void,
) {
    unsafe { sort_r_impl(base, num, size, cmp_func, swap_func, priv_, false) };
}

/// Sort an array with a comparison callback and allow scheduler opportunity checks.
///
/// # Safety
///
/// Same contract as [`sort_r`].
#[export]
pub unsafe extern "C" fn sort_r_nonatomic(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_r_func_t,
    swap_func: bindings::swap_r_func_t,
    priv_: *const c_void,
) {
    unsafe { sort_r_impl(base, num, size, cmp_func, swap_func, priv_, true) };
}

/// Sort an array through the legacy two-argument comparison callback ABI.
///
/// # Safety
///
/// Same memory and callback contract as [`sort_r`], with the legacy callback signatures.
#[export]
pub unsafe extern "C" fn sort(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_func_t,
    swap_func: bindings::swap_func_t,
) {
    unsafe { sort_legacy_impl(base, num, size, cmp_func, swap_func, false) };
}

/// Legacy-ABI sort variant that permits scheduler opportunity checks.
///
/// # Safety
///
/// Same contract as [`sort`].
#[export]
pub unsafe extern "C" fn sort_nonatomic(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_func_t,
    swap_func: bindings::swap_func_t,
) {
    unsafe { sort_legacy_impl(base, num, size, cmp_func, swap_func, true) };
}

kernel::export_c_symbol!(sort_r);
kernel::export_c_symbol!(sort_r_nonatomic);
kernel::export_c_symbol!(sort);
kernel::export_c_symbol!(sort_nonatomic);

struct SortModule;

impl kernel::Module for SortModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: SortModule,
    name: "sort",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Type-erased array heapsort implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(sort_rust)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering};

    unsafe extern "C" fn cmp_i32(a: *const c_void, b: *const c_void) -> c_int {
        // SAFETY: These tests only pass pointers to `i32` elements.
        let left = unsafe { *(a.cast::<i32>()) };
        let right = unsafe { *(b.cast::<i32>()) };
        cmp_int(left, right)
    }

    fn cmp_int(left: i32, right: i32) -> c_int {
        if left > right {
            1
        } else if left < right {
            -1
        } else {
            0
        }
    }

    static PRIV_SENTINEL: u8 = 0x5a;

    unsafe extern "C" fn cmp_i32_with_priv(
        a: *const c_void,
        b: *const c_void,
        priv_: *const c_void,
    ) -> c_int {
        if priv_.is_null() || unsafe { *(priv_.cast::<u8>()) } != PRIV_SENTINEL {
            return c_int::MAX;
        }
        unsafe { cmp_i32(a, b) }
    }

    static CUSTOM_SWAP_COUNT: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn swap_bytes_counted(a: *mut c_void, b: *mut c_void, size: c_int) {
        CUSTOM_SWAP_COUNT.fetch_add(1, Ordering::Relaxed);
        for index in 0..size as usize {
            // SAFETY: The test callback is used only with valid `i32` elements and receives the
            // correct element size from the sort implementation.
            unsafe {
                let a_byte = a.cast::<u8>().add(index);
                let b_byte = b.cast::<u8>().add(index);
                let temporary = a_byte.read();
                a_byte.write(b_byte.read());
                b_byte.write(temporary);
            }
        }
    }

    fn assert_sorted(values: &[i32]) {
        for pair in values.windows(2) {
            assert!(pair[0] <= pair[1], "array is not sorted: {values:?}");
        }
    }

    #[test]
    fn legacy_sort_orders_pseudorandom_i32_values() {
        let mut values = [0i32; 100];
        let mut state = 1i32;
        for value in &mut values {
            state = state.wrapping_mul(725_861) % 6_599;
            *value = state;
        }

        unsafe {
            sort(
                values.as_mut_ptr().cast(),
                values.len(),
                size_of::<i32>(),
                Some(cmp_i32),
                None,
            )
        };
        assert_sorted(&values);
    }

    #[test]
    fn sort_r_receives_private_data_and_sorts_reverse_input() {
        let mut values = [9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        unsafe {
            sort_r(
                values.as_mut_ptr().cast(),
                values.len(),
                size_of::<i32>(),
                Some(cmp_i32_with_priv),
                None,
                (&PRIV_SENTINEL as *const u8).cast(),
            )
        };
        assert_sorted(&values);
    }

    #[test]
    fn legacy_custom_swap_callback_is_used() {
        CUSTOM_SWAP_COUNT.store(0, Ordering::Relaxed);
        let mut values = [4, 1, 3, 2];
        unsafe {
            sort(
                values.as_mut_ptr().cast(),
                values.len(),
                size_of::<i32>(),
                Some(cmp_i32),
                Some(swap_bytes_counted),
            )
        };
        assert_sorted(&values);
        assert!(CUSTOM_SWAP_COUNT.load(Ordering::Relaxed) > 0);
    }

    #[test]
    fn empty_singleton_and_zero_size_inputs_are_noops() {
        let mut values = [1i32];
        unsafe {
            sort(
                values.as_mut_ptr().cast(),
                0,
                size_of::<i32>(),
                Some(cmp_i32),
                None,
            );
            sort(
                values.as_mut_ptr().cast(),
                1,
                size_of::<i32>(),
                Some(cmp_i32),
                None,
            );
            sort(values.as_mut_ptr().cast(), 4, 0, Some(cmp_i32), None);
        }
        assert_eq!(values[0], 1);
    }
}
