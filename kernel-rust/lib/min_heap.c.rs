// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of `lib/min_heap.c` (Linux 7.3.7).

use core::ffi::{c_ulong, c_void};
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

use kernel::bindings;
use kernel::prelude::*;

// Bindgen declarations from `linux/min_heap.h`; using them makes `#[export]`
// check the exact C signature instead of a local layout lookalike.
/// Callbacks struct generated from `linux/min_heap.h`.
pub type MinHeapCallbacks = bindings::min_heap_callbacks;
/// Min-heap header generated from `linux/min_heap.h`.
pub type MinHeapChar = bindings::min_heap_char;

type SwpFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);

const SWAP_WORDS_64: *mut c_void = 0usize as *mut c_void;
const SWAP_WORDS_32: *mut c_void = 1usize as *mut c_void;
const SWAP_BYTES: *mut c_void = 2usize as *mut c_void;

#[inline(always)]
fn warn_once_per_callsite(fired: &AtomicBool, _msg: &'static str) {
    if !fired.swap(true, Ordering::Relaxed) {
        // `kernel::warn_on!` is the closest supported Rust kernel warning primitive.
        // Upstream uses `WARN_ONCE(condition, msg)` which prints `msg` and applies
        // WARN_ONCE taint/panic behavior. The Rust kernel crate used here exposes
        // `warn_on!` but no message-bearing WARN_ONCE binding is used in this code;
        // inventing bindings is disallowed. We preserve per-site once semantics and
        // delegate warning/taint/panic behavior to `warn_on!`, but the exact upstream
        // message text is not emitted at runtime.
        let _ = kernel::warn_on!(true);
    }
}

#[inline(always)]
unsafe fn byte_ptr(base: *mut u8, offset: usize) -> *mut c_void {
    // SAFETY: caller guarantees `base.add(offset)` is within or one-past the heap storage as
    // required by the original byte-offset arithmetic.
    unsafe { base.cast::<u8>().add(offset).cast::<c_void>() }
}

#[inline(always)]
unsafe fn byte_ptr_const(base: *mut u8, offset: usize) -> *const c_void {
    // SAFETY: caller guarantees `base.add(offset)` is within or one-past the heap storage as
    // required by the original byte-offset arithmetic.
    unsafe { base.cast::<u8>().add(offset).cast::<c_void>() as *const c_void }
}

#[inline(always)]
fn is_aligned(base: *const c_void, size: usize, align: u8) -> bool {
    #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
    let lsbits: u8 = size as u8;
    #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
    let lsbits: u8 = (size as u8) | ((base as usize) as u8);
    let _ = base;
    (lsbits & (align.wrapping_sub(1))) == 0
}

#[inline(always)]
unsafe fn swap_words_32(a: *mut c_void, b: *mut c_void, mut n: usize) {
    // SAFETY: caller guarantees `a` and `b` point to writable objects of at least `n` bytes.
    // `n` is a multiple of 4. Accesses use unaligned reads/writes because the base may be
    // misaligned when `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS` is enabled (only size alignment
    // is required in that case).
    unsafe {
        loop {
            n = n.wrapping_sub(4);
            let pa = a.cast::<u8>().add(n).cast::<u32>();
            let pb = b.cast::<u8>().add(n).cast::<u32>();
            let t: u32 = ptr::read_unaligned(pa);
            ptr::write_unaligned(pa, ptr::read_unaligned(pb));
            ptr::write_unaligned(pb, t);
            if n == 0 {
                break;
            }
        }
    }
}

#[inline(always)]
unsafe fn swap_words_64(a: *mut c_void, b: *mut c_void, mut n: usize) {
    // SAFETY: caller guarantees `a` and `b` point to writable objects of at least `n` bytes.
    // `n` is a multiple of 8. Accesses use unaligned reads/writes because the base may be
    // misaligned when `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS` is enabled (only size alignment
    // is required in that case).
    unsafe {
        loop {
            #[cfg(CONFIG_64BIT)]
            {
                n = n.wrapping_sub(8);
                let pa = a.cast::<u8>().add(n).cast::<u64>();
                let pb = b.cast::<u8>().add(n).cast::<u64>();
                let t: u64 = ptr::read_unaligned(pa);
                ptr::write_unaligned(pa, ptr::read_unaligned(pb));
                ptr::write_unaligned(pb, t);
            }
            #[cfg(not(CONFIG_64BIT))]
            {
                // Use two 32-bit transfers to avoid base+index+4 addressing.
                n = n.wrapping_sub(4);
                let pa = a.cast::<u8>().add(n).cast::<u32>();
                let pb = b.cast::<u8>().add(n).cast::<u32>();
                let t: u32 = ptr::read_unaligned(pa);
                ptr::write_unaligned(pa, ptr::read_unaligned(pb));
                ptr::write_unaligned(pb, t);

                n = n.wrapping_sub(4);
                let pa2 = a.cast::<u8>().add(n).cast::<u32>();
                let pb2 = b.cast::<u8>().add(n).cast::<u32>();
                let t2: u32 = ptr::read_unaligned(pa2);
                ptr::write_unaligned(pa2, ptr::read_unaligned(pb2));
                ptr::write_unaligned(pb2, t2);
            }
            if n == 0 {
                break;
            }
        }
    }
}

#[inline(always)]
unsafe fn swap_bytes(a: *mut c_void, b: *mut c_void, mut n: usize) {
    // SAFETY: caller guarantees `a` and `b` point to writable objects of at least `n` bytes.
    unsafe {
        loop {
            n = n.wrapping_sub(1);
            let pa = a.cast::<u8>().add(n);
            let pb = b.cast::<u8>().add(n);
            let t: u8 = ptr::read(pa);
            ptr::write(pa, ptr::read(pb));
            ptr::write(pb, t);
            if n == 0 {
                break;
            }
        }
    }
}

#[inline(always)]
fn select_swap_func(base: *const c_void, size: usize) -> *mut c_void {
    if is_aligned(base, size, 8) {
        SWAP_WORDS_64
    } else if is_aligned(base, size, 4) {
        SWAP_WORDS_32
    } else {
        SWAP_BYTES
    }
}

#[inline(always)]
unsafe fn do_swap(
    a: *mut c_void,
    b: *mut c_void,
    size: usize,
    swap_func: *mut c_void,
    priv_: *mut c_void,
) {
    if swap_func == SWAP_WORDS_64 {
        // SAFETY: sentinel 0 selects the 64-bit/word swap path; caller provides valid pointers.
        unsafe {
            swap_words_64(a, b, size);
        }
    } else if swap_func == SWAP_WORDS_32 {
        // SAFETY: sentinel 1 selects the 32-bit word swap path; caller provides valid pointers.
        unsafe {
            swap_words_32(a, b, size);
        }
    } else if swap_func == SWAP_BYTES {
        // SAFETY: sentinel 2 selects the byte swap path; caller provides valid pointers.
        unsafe {
            swap_bytes(a, b, size);
        }
    } else {
        // SAFETY: any value > 2 is treated as a real function pointer, matching the upstream
        // sentinel convention; caller provides a valid callback and valid element pointers.
        let f: SwpFn = unsafe { core::mem::transmute(swap_func) };
        // SAFETY: calling the provided swap callback with the two element pointers and priv.
        unsafe {
            f(a, b, priv_);
        }
    }
}

#[inline(always)]
fn parent(i: usize, lsbit: c_ulong, size: usize) -> usize {
    let mut p = i.wrapping_sub(size);
    let mask = if (p & (lsbit as usize)) != 0 {
        usize::MAX
    } else {
        0usize
    };
    p = p.wrapping_sub(size & mask);
    p / 2
}

#[inline(always)]
unsafe fn heap_less(
    func: *const MinHeapCallbacks,
    lhs: *const c_void,
    rhs: *const c_void,
    args: *mut c_void,
) -> bool {
    // SAFETY: caller guarantees `func` points to a valid callbacks struct.
    let less = unsafe { (*func).less };
    // SAFETY: caller guarantees the `less` callback is valid for the element pointers and args.
    unsafe { (less.expect("min_heap less callback"))(lhs, rhs, args) }
}

#[inline(always)]
unsafe fn heap_swp(func: *const MinHeapCallbacks) -> *mut c_void {
    // SAFETY: caller guarantees `func` points to a valid callbacks struct. Upstream stores the
    // SWAP_WORDS_64/32/BYTES sentinels (0/1/2) in this function-pointer slot, so read the raw
    // pointer-sized bits instead of requiring a valid function-pointer value.
    unsafe { core::ptr::addr_of!((*func).swp).cast::<usize>().read() as *mut c_void }
}

#[inline(always)]
unsafe fn min_heap_init_inline(heap: *mut MinHeapChar, data: *mut c_void, size: usize) {
    // SAFETY: caller guarantees `heap` is a valid writable min_heap_char object.
    unsafe {
        (*heap).nr = 0;
        (*heap).size = size;
        if !data.is_null() {
            (*heap).data = data.cast::<u8>();
        } else {
            (*heap).data = ptr::addr_of_mut!((*heap).preallocated).cast::<u8>();
        }
    }
}

#[inline(always)]
unsafe fn min_heap_peek_inline(heap: *mut MinHeapChar) -> *mut c_void {
    // SAFETY: caller guarantees `heap` is a valid readable min_heap_char object.
    unsafe {
        if (*heap).nr != 0 {
            (*heap).data.cast::<c_void>()
        } else {
            ptr::null_mut()
        }
    }
}

#[inline(always)]
unsafe fn min_heap_full_inline(heap: *mut MinHeapChar) -> bool {
    // SAFETY: caller guarantees `heap` is a valid readable min_heap_char object.
    unsafe { (*heap).nr == (*heap).size }
}

#[inline(always)]
unsafe fn min_heap_sift_down_inline(
    heap: *mut MinHeapChar,
    pos: usize,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller guarantees `heap` and `func` are valid and the heap storage is valid.
    unsafe {
        let lsbit: c_ulong = (elem_size & elem_size.wrapping_neg()) as c_ulong;
        let data: *mut u8 = (*heap).data;
        let mut swp: *mut c_void = heap_swp(func);
        // pre-scale counters for performance
        let a: usize = pos.wrapping_mul(elem_size);
        let mut b: usize;
        let mut c: usize;
        let mut d: usize;
        let n: usize = (*heap).nr.wrapping_mul(elem_size);

        if swp.is_null() {
            swp = select_swap_func(data.cast::<c_void>() as *const c_void, elem_size);
        }

        // Find the sift-down path all the way to the leaves.
        b = a;
        loop {
            c = b.wrapping_mul(2).wrapping_add(elem_size);
            d = c.wrapping_add(elem_size);
            if !(d < n) {
                break;
            }
            let lc = byte_ptr_const(data, c);
            let ld = byte_ptr_const(data, d);
            b = if heap_less(func, lc, ld, args) { c } else { d };
        }

        // Special case for the last leaf with no sibling.
        if d == n {
            b = c;
        }

        // Backtrack to the correct location.
        while b != a {
            let la = byte_ptr_const(data, a);
            let lb = byte_ptr_const(data, b);
            if !heap_less(func, la, lb, args) {
                break;
            }
            b = parent(b, lsbit, elem_size);
        }

        // Shift the element into its correct place.
        c = b;
        while b != a {
            b = parent(b, lsbit, elem_size);
            let pb = byte_ptr(data, b);
            let pc = byte_ptr(data, c);
            do_swap(pb, pc, elem_size, swp, args);
        }
    }
}

#[inline(always)]
unsafe fn min_heap_sift_up_inline(
    heap: *mut MinHeapChar,
    elem_size: usize,
    idx: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller guarantees `heap` and `func` are valid and the heap storage is valid.
    unsafe {
        let lsbit: c_ulong = (elem_size & elem_size.wrapping_neg()) as c_ulong;
        let data: *mut u8 = (*heap).data;
        let mut swp: *mut c_void = heap_swp(func);
        // pre-scale counters for performance
        let mut a: usize = idx.wrapping_mul(elem_size);
        let mut b: usize;

        if swp.is_null() {
            swp = select_swap_func(data.cast::<c_void>() as *const c_void, elem_size);
        }

        while a != 0 {
            b = parent(a, lsbit, elem_size);
            let lb = byte_ptr_const(data, b);
            let la = byte_ptr_const(data, a);
            if heap_less(func, lb, la, args) {
                break;
            }
            let pa = byte_ptr(data, a);
            let pb = byte_ptr(data, b);
            do_swap(pa, pb, elem_size, swp, args);
            a = b;
        }
    }
}

#[inline(always)]
unsafe fn min_heapify_all_inline(
    heap: *mut MinHeapChar,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller guarantees `heap` and `func` are valid for the heapify operation.
    unsafe {
        let nr = (*heap).nr;
        let mut i: isize = ((nr / 2).wrapping_sub(1)) as isize;
        while i >= 0 {
            min_heap_sift_down_inline(heap, i as usize, elem_size, func, args);
            i -= 1;
        }
    }
}

#[inline(always)]
unsafe fn min_heap_pop_inline(
    heap: *mut MinHeapChar,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    static WARNED: AtomicBool = AtomicBool::new(false);
    // SAFETY: caller guarantees `heap` is a valid writable min_heap_char object.
    unsafe {
        let data: *mut u8 = (*heap).data;
        if (*heap).nr <= 0 {
            // Upstream: WARN_ONCE(1, "Popping an empty heap");
            warn_once_per_callsite(&WARNED, "Popping an empty heap");
            return false;
        }

        // Place last element at the root (position 0) and then sift down.
        (*heap).nr = (*heap).nr.wrapping_sub(1);
        let src = byte_ptr_const(data, (*heap).nr.wrapping_mul(elem_size));
        let dst = data.cast::<c_void>();
        // SAFETY: `src` and `dst` are valid element pointers. Use `ptr::copy` (memmove
        // semantics) because upstream memcpy receives identical src/dst when nr==1, which is
        // undefined for `copy_nonoverlapping`.
        ptr::copy(src.cast::<u8>(), dst.cast::<u8>(), elem_size);
        min_heap_sift_down_inline(heap, 0, elem_size, func, args);
        true
    }
}

#[inline(always)]
unsafe fn min_heap_pop_push_inline(
    heap: *mut MinHeapChar,
    element: *const c_void,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller guarantees `heap` is valid and `element` points to an object of elem_size.
    unsafe {
        let dst = (*heap).data.cast::<u8>();
        let src = element.cast::<u8>();
        // SAFETY: memcpy semantics; element does not overlap heap root in normal use.
        ptr::copy_nonoverlapping(src, dst, elem_size);
        min_heap_sift_down_inline(heap, 0, elem_size, func, args);
    }
}

#[inline(always)]
unsafe fn min_heap_push_inline(
    heap: *mut MinHeapChar,
    element: *const c_void,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    static WARNED: AtomicBool = AtomicBool::new(false);
    // SAFETY: caller guarantees `heap` is a valid writable min_heap_char object.
    unsafe {
        let data: *mut u8 = (*heap).data;
        if (*heap).nr >= (*heap).size {
            // Upstream: WARN_ONCE(1, "Pushing on a full heap");
            warn_once_per_callsite(&WARNED, "Pushing on a full heap");
            return false;
        }

        // Place at the end of data.
        let pos: usize = (*heap).nr;
        let dst = byte_ptr(data, pos.wrapping_mul(elem_size));
        // SAFETY: memcpy semantics; destination is within heap storage and source is element.
        ptr::copy_nonoverlapping(element.cast::<u8>(), dst.cast::<u8>(), elem_size);
        (*heap).nr = (*heap).nr.wrapping_add(1);

        // Sift child at pos up.
        min_heap_sift_up_inline(heap, elem_size, pos, func, args);
        true
    }
}

#[inline(always)]
unsafe fn min_heap_del_inline(
    heap: *mut MinHeapChar,
    elem_size: usize,
    idx: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    static WARNED: AtomicBool = AtomicBool::new(false);
    // SAFETY: caller guarantees `heap` and `func` are valid.
    unsafe {
        let data: *mut u8 = (*heap).data;
        let mut swp: *mut c_void = heap_swp(func);

        if (*heap).nr <= 0 {
            // Upstream: WARN_ONCE(1, "Popping an empty heap");
            warn_once_per_callsite(&WARNED, "Popping an empty heap");
            return false;
        }

        if swp.is_null() {
            swp = select_swap_func(data.cast::<c_void>() as *const c_void, elem_size);
        }

        // Place last element at the root (position 0) and then sift down.
        (*heap).nr = (*heap).nr.wrapping_sub(1);
        if idx == (*heap).nr {
            return true;
        }
        let a = byte_ptr(data, idx.wrapping_mul(elem_size));
        let b = byte_ptr(data, (*heap).nr.wrapping_mul(elem_size));
        do_swap(a, b, elem_size, swp, args);
        min_heap_sift_up_inline(heap, elem_size, idx, func, args);
        min_heap_sift_down_inline(heap, idx, elem_size, func, args);
        true
    }
}

/// Initialize a heap with external storage or its preallocated array.
#[export]
pub unsafe extern "C" fn __min_heap_init(heap: *mut MinHeapChar, data: *mut c_void, size: usize) {
    // SAFETY: caller provides a valid heap pointer as required by the C API.
    unsafe {
        min_heap_init_inline(heap, data, size);
    }
}
kernel::export_c_symbol!(__min_heap_init);

/// Return the minimum element, or NULL when the heap is empty.
#[export]
pub unsafe extern "C" fn __min_heap_peek(heap: *mut MinHeapChar) -> *mut c_void {
    // SAFETY: caller provides a valid heap pointer as required by the C API.
    unsafe { min_heap_peek_inline(heap) }
}
kernel::export_c_symbol!(__min_heap_peek);

/// Return whether the heap is at capacity.
#[export]
pub unsafe extern "C" fn __min_heap_full(heap: *mut MinHeapChar) -> bool {
    // SAFETY: caller provides a valid heap pointer as required by the C API.
    unsafe { min_heap_full_inline(heap) }
}
kernel::export_c_symbol!(__min_heap_full);

/// Sift the element at `pos` down to restore the heap property.
#[export]
pub unsafe extern "C" fn __min_heap_sift_down(
    heap: *mut MinHeapChar,
    pos: usize,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller provides valid heap/callback pointers and arguments as required by the C API.
    unsafe {
        min_heap_sift_down_inline(heap, pos, elem_size, func, args);
    }
}
kernel::export_c_symbol!(__min_heap_sift_down);

/// Sift the element at `idx` up to restore the heap property.
#[export]
pub unsafe extern "C" fn __min_heap_sift_up(
    heap: *mut MinHeapChar,
    elem_size: usize,
    idx: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller provides valid heap/callback pointers and arguments as required by the C API.
    unsafe {
        min_heap_sift_up_inline(heap, elem_size, idx, func, args);
    }
}
kernel::export_c_symbol!(__min_heap_sift_up);

/// Heapify all elements in place (Floyd's algorithm).
#[export]
pub unsafe extern "C" fn __min_heapify_all(
    heap: *mut MinHeapChar,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller provides valid heap/callback pointers and arguments as required by the C API.
    unsafe {
        min_heapify_all_inline(heap, elem_size, func, args);
    }
}
kernel::export_c_symbol!(__min_heapify_all);

/// Remove the minimum element; returns false when the heap is empty.
#[export]
pub unsafe extern "C" fn __min_heap_pop(
    heap: *mut MinHeapChar,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    // SAFETY: caller provides valid heap/callback pointers and arguments as required by the C API.
    unsafe { min_heap_pop_inline(heap, elem_size, func, args) }
}
kernel::export_c_symbol!(__min_heap_pop);

/// Replace the minimum element with `element` using one sift.
#[export]
pub unsafe extern "C" fn __min_heap_pop_push(
    heap: *mut MinHeapChar,
    element: *const c_void,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    // SAFETY: caller provides valid heap/element/callback pointers as required by the C API.
    unsafe {
        min_heap_pop_push_inline(heap, element, elem_size, func, args);
    }
}
kernel::export_c_symbol!(__min_heap_pop_push);

/// Insert `element`; returns false when the heap is full.
#[export]
pub unsafe extern "C" fn __min_heap_push(
    heap: *mut MinHeapChar,
    element: *const c_void,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    // SAFETY: caller provides valid heap/element/callback pointers as required by the C API.
    unsafe { min_heap_push_inline(heap, element, elem_size, func, args) }
}
kernel::export_c_symbol!(__min_heap_push);

/// Remove the element at `idx`; returns false when the heap is empty.
#[export]
pub unsafe extern "C" fn __min_heap_del(
    heap: *mut MinHeapChar,
    elem_size: usize,
    idx: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    // SAFETY: caller provides valid heap/callback pointers and arguments as required by the C API.
    unsafe { min_heap_del_inline(heap, elem_size, idx, func, args) }
}
kernel::export_c_symbol!(__min_heap_del);

#[kunit_tests(min_heap_rust)]
mod tests {
    use super::*;
    use core::ffi::{c_int, c_void};
    use core::ptr;
    use core::sync::atomic::{AtomicUsize, Ordering};

    #[repr(C)]
    struct IntHeap {
        nr: usize,
        size: usize,
        data: *mut c_int,
        preallocated: [c_int; 0],
    }

    #[repr(C)]
    struct IntHeapPrealloc {
        nr: usize,
        size: usize,
        data: *mut c_int,
        preallocated: [c_int; 16],
    }

    unsafe extern "C" fn less_int(lhs: *const c_void, rhs: *const c_void, _args: *mut c_void) -> bool {
        // SAFETY: test passes pointers to valid c_int elements.
        unsafe { *(lhs as *const c_int) < *(rhs as *const c_int) }
    }

    static SWP_COUNT: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn swp_int_count(lhs: *mut c_void, rhs: *mut c_void, _args: *mut c_void) {
        // SAFETY: test passes pointers to valid c_int elements.
        unsafe {
            let a = lhs as *mut c_int;
            let b = rhs as *mut c_int;
            let t = *a;
            *a = *b;
            *b = t;
        }
        SWP_COUNT.fetch_add(1, Ordering::Relaxed);
    }

    fn int_callbacks() -> MinHeapCallbacks {
        MinHeapCallbacks {
            less: Some(less_int),
            swp: None,
        }
    }

    fn int_callbacks_counting() -> MinHeapCallbacks {
        MinHeapCallbacks {
            less: Some(less_int),
            swp: Some(swp_int_count),
        }
    }

    fn as_heap_char(h: *mut IntHeap) -> *mut MinHeapChar {
        h.cast::<MinHeapChar>()
    }

    fn as_heap_char_prealloc(h: *mut IntHeapPrealloc) -> *mut MinHeapChar {
        h.cast::<MinHeapChar>()
    }

    #[test]
    fn test_empty_peek_full() {
        let mut storage: [c_int; 4] = [0; 4];
        let mut h = IntHeap {
            nr: 99,
            size: 99,
            data: ptr::null_mut(),
            preallocated: [],
        };
        let cbs = int_callbacks();
        // SAFETY: heap and storage are valid; callbacks are valid.
        unsafe {
            __min_heap_init(
                as_heap_char(&mut h as *mut IntHeap),
                storage.as_mut_ptr().cast::<c_void>(),
                4,
            );
            let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap));
            assert!(p.is_null());
            assert!(!__min_heap_full(as_heap_char(&mut h as *mut IntHeap)));
            assert_eq!(h.nr, 0);
            assert_eq!(h.size, 4);
            assert_eq!(h.data, storage.as_mut_ptr());
        }
        let _ = cbs;
    }

    #[test]
    fn test_init_external_and_null() {
        let mut storage: [c_int; 8] = [0; 8];
        let mut ext = IntHeap {
            nr: 1,
            size: 1,
            data: ptr::null_mut(),
            preallocated: [],
        };
        // SAFETY: valid heap and external storage.
        unsafe {
            __min_heap_init(
                as_heap_char(&mut ext as *mut IntHeap),
                storage.as_mut_ptr().cast::<c_void>(),
                8,
            );
            assert_eq!(ext.nr, 0);
            assert_eq!(ext.size, 8);
            assert_eq!(ext.data, storage.as_mut_ptr());
        }

        let mut pre = IntHeapPrealloc {
            nr: 1,
            size: 1,
            data: ptr::null_mut(),
            preallocated: [0; 16],
        };
        // SAFETY: valid heap; NULL data selects preallocated.
        unsafe {
            __min_heap_init(as_heap_char_prealloc(&mut pre as *mut IntHeapPrealloc), ptr::null_mut(), 16);
            assert_eq!(pre.nr, 0);
            assert_eq!(pre.size, 16);
            assert_eq!(pre.data, pre.preallocated.as_mut_ptr());
        }
    }

    #[test]
    fn test_push_pop_ordering() {
        let mut storage: [c_int; 8] = [0; 8];
        let mut h = IntHeap {
            nr: 0,
            size: 0,
            data: ptr::null_mut(),
            preallocated: [],
        };
        let cbs = int_callbacks();
        let vals: [c_int; 7] = [5, 3, 7, 1, 6, 2, 4];
        // SAFETY: all pointers are valid and heap has capacity.
        unsafe {
            __min_heap_init(
                as_heap_char(&mut h as *mut IntHeap),
                storage.as_mut_ptr().cast::<c_void>(),
                8,
            );
            for v in vals.iter() {
                let ok = __min_heap_push(
                    as_heap_char(&mut h as *mut IntHeap),
                    (v as *const c_int).cast::<c_void>(),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                );
                assert!(ok);
            }
            assert!(!__min_heap_full(as_heap_char(&mut h as *mut IntHeap)));
            let one: c_int = 8;
            let ok = __min_heap_push(
                as_heap_char(&mut h as *mut IntHeap),
                (&one as *const c_int).cast::<c_void>(),
                core::mem::size_of::<c_int>(),
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            );
            assert!(ok);
            assert!(__min_heap_full(as_heap_char(&mut h as *mut IntHeap)));

            let mut out: [c_int; 8] = [0; 8];
            for i in 0..8 {
                let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
                assert!(!p.is_null());
                out[i] = *p;
                let ok = __min_heap_pop(
                    as_heap_char(&mut h as *mut IntHeap),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                );
                assert!(ok);
            }
            assert_eq!(out, [1, 2, 3, 4, 5, 6, 7, 8]);
            assert!(__min_heap_peek(as_heap_char(&mut h as *mut IntHeap)).is_null());
        }
    }

    #[test]
    fn test_pop_push() {
        let mut storage: [c_int; 4] = [0; 4];
        let mut h = IntHeap {
            nr: 0,
            size: 0,
            data: ptr::null_mut(),
            preallocated: [],
        };
        let cbs = int_callbacks();
        let vals: [c_int; 4] = [10, 20, 30, 40];
        // SAFETY: valid heap/callbacks/elements.
        unsafe {
            __min_heap_init(
                as_heap_char(&mut h as *mut IntHeap),
                storage.as_mut_ptr().cast::<c_void>(),
                4,
            );
            for v in vals.iter() {
                assert!(__min_heap_push(
                    as_heap_char(&mut h as *mut IntHeap),
                    (v as *const c_int).cast::<c_void>(),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }

            let newv: c_int = 5;
            __min_heap_pop_push(
                as_heap_char(&mut h as *mut IntHeap),
                (&newv as *const c_int).cast::<c_void>(),
                core::mem::size_of::<c_int>(),
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            );
            let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
            assert_eq!(*p, 5);

            let newv2: c_int = 35;
            __min_heap_pop_push(
                as_heap_char(&mut h as *mut IntHeap),
                (&newv2 as *const c_int).cast::<c_void>(),
                core::mem::size_of::<c_int>(),
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            );
            let mut out: [c_int; 4] = [0; 4];
            for i in 0..4 {
                let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
                out[i] = *p;
                assert!(__min_heap_pop(
                    as_heap_char(&mut h as *mut IntHeap),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }
            assert_eq!(out, [20, 30, 35, 40]);
        }
    }

    #[test]
    fn test_del_first_middle_last() {
        let mut storage: [c_int; 8] = [0; 8];
        let mut h = IntHeap {
            nr: 0,
            size: 0,
            data: ptr::null_mut(),
            preallocated: [],
        };
        let cbs = int_callbacks();
        let vals: [c_int; 6] = [1, 3, 2, 6, 5, 4];
        // SAFETY: valid heap/callbacks/elements.
        unsafe {
            __min_heap_init(
                as_heap_char(&mut h as *mut IntHeap),
                storage.as_mut_ptr().cast::<c_void>(),
                8,
            );
            for v in vals.iter() {
                assert!(__min_heap_push(
                    as_heap_char(&mut h as *mut IntHeap),
                    (v as *const c_int).cast::<c_void>(),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }

            // Delete first (root).
            assert!(__min_heap_del(
                as_heap_char(&mut h as *mut IntHeap),
                core::mem::size_of::<c_int>(),
                0,
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            ));
            let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
            assert_eq!(*p, 2);

            // Delete middle (index 1).
            assert!(__min_heap_del(
                as_heap_char(&mut h as *mut IntHeap),
                core::mem::size_of::<c_int>(),
                1,
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            ));

            // Delete last element (idx == nr-1 after decrement inside del).
            let last_idx = h.nr - 1;
            assert!(__min_heap_del(
                as_heap_char(&mut h as *mut IntHeap),
                core::mem::size_of::<c_int>(),
                last_idx,
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            ));

            let mut out: [c_int; 3] = [0; 3];
            let mut n = 0usize;
            while h.nr > 0 {
                let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
                out[n] = *p;
                n += 1;
                assert!(__min_heap_pop(
                    as_heap_char(&mut h as *mut IntHeap),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }
            assert_eq!(n, 3);
            assert_eq!(out, [2, 4, 5]);
        }
    }

    #[test]
    fn test_heapify_all() {
        let mut storage: [c_int; 8] = [9, 4, 7, 1, 8, 3, 6, 2];
        let mut h = IntHeap {
            nr: 8,
            size: 8,
            data: storage.as_mut_ptr(),
            preallocated: [],
        };
        let cbs = int_callbacks();
        // SAFETY: heap contains 8 valid elements.
        unsafe {
            __min_heapify_all(
                as_heap_char(&mut h as *mut IntHeap),
                core::mem::size_of::<c_int>(),
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            );
            let mut out: [c_int; 8] = [0; 8];
            for i in 0..8 {
                let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
                out[i] = *p;
                assert!(__min_heap_pop(
                    as_heap_char(&mut h as *mut IntHeap),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }
            assert_eq!(out, [1, 2, 3, 4, 6, 7, 8, 9]);
        }
    }

    #[test]
    fn test_custom_swp_callback() {
        let mut storage: [c_int; 4] = [0; 4];
        let mut h = IntHeap {
            nr: 0,
            size: 0,
            data: ptr::null_mut(),
            preallocated: [],
        };
        let cbs = int_callbacks_counting();
        SWP_COUNT.store(0, Ordering::Relaxed);
        let vals: [c_int; 4] = [4, 3, 2, 1];
        // SAFETY: valid heap/callbacks/elements.
        unsafe {
            __min_heap_init(
                as_heap_char(&mut h as *mut IntHeap),
                storage.as_mut_ptr().cast::<c_void>(),
                4,
            );
            for v in vals.iter() {
                assert!(__min_heap_push(
                    as_heap_char(&mut h as *mut IntHeap),
                    (v as *const c_int).cast::<c_void>(),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }
            assert!(SWP_COUNT.load(Ordering::Relaxed) > 0);
            let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
            assert_eq!(*p, 1);
        }
    }

    #[test]
    fn test_mixed_operations() {
        let mut storage: [c_int; 16] = [0; 16];
        let mut h = IntHeap {
            nr: 0,
            size: 0,
            data: ptr::null_mut(),
            preallocated: [],
        };
        let cbs = int_callbacks();
        // Simple sorted reference model (ascending), fixed capacity.
        let mut model: [c_int; 16] = [0; 16];
        let mut model_nr: usize = 0;

        fn model_insert(model: &mut [c_int; 16], model_nr: &mut usize, v: c_int) {
            let mut i = *model_nr;
            while i > 0 && model[i - 1] > v {
                model[i] = model[i - 1];
                i -= 1;
            }
            model[i] = v;
            *model_nr += 1;
        }
        fn model_pop_min(model: &mut [c_int; 16], model_nr: &mut usize) -> c_int {
            let v = model[0];
            let mut i = 0usize;
            while i + 1 < *model_nr {
                model[i] = model[i + 1];
                i += 1;
            }
            *model_nr -= 1;
            v
        }

        let ops: [c_int; 12] = [9, 1, 5, 3, 8, 2, 7, 4, 6, 0, 10, -1];
        // SAFETY: valid heap/callbacks/elements; operations stay within capacity and non-empty.
        unsafe {
            __min_heap_init(
                as_heap_char(&mut h as *mut IntHeap),
                storage.as_mut_ptr().cast::<c_void>(),
                16,
            );

            // Push 6 values.
            for i in 0..6 {
                let v = ops[i];
                assert!(__min_heap_push(
                    as_heap_char(&mut h as *mut IntHeap),
                    (&v as *const c_int).cast::<c_void>(),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
                model_insert(&mut model, &mut model_nr, v);
            }

            // Pop two mins.
            for _ in 0..2 {
                let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
                let got = *p;
                let exp = model_pop_min(&mut model, &mut model_nr);
                assert_eq!(got, exp);
                assert!(__min_heap_pop(
                    as_heap_char(&mut h as *mut IntHeap),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }

            // Push remaining values.
            for i in 6..12 {
                let v = ops[i];
                assert!(__min_heap_push(
                    as_heap_char(&mut h as *mut IntHeap),
                    (&v as *const c_int).cast::<c_void>(),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
                model_insert(&mut model, &mut model_nr, v);
            }

            // Pop-push: replace min with 11.
            let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
            let got = *p;
            let exp = model_pop_min(&mut model, &mut model_nr);
            assert_eq!(got, exp);
            let newv: c_int = 11;
            __min_heap_pop_push(
                as_heap_char(&mut h as *mut IntHeap),
                (&newv as *const c_int).cast::<c_void>(),
                core::mem::size_of::<c_int>(),
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            );
            model_insert(&mut model, &mut model_nr, newv);

            // Delete middle element (index 2) from heap and model.
            let del_idx: usize = 2;
            let del_val = *storage.as_ptr().add(del_idx);
            assert!(__min_heap_del(
                as_heap_char(&mut h as *mut IntHeap),
                core::mem::size_of::<c_int>(),
                del_idx,
                &cbs as *const MinHeapCallbacks,
                ptr::null_mut(),
            ));
            // Remove one occurrence of del_val from model.
            let mut j = 0usize;
            while j < model_nr {
                if model[j] == del_val {
                    let mut k = j;
                    while k + 1 < model_nr {
                        model[k] = model[k + 1];
                        k += 1;
                    }
                    model_nr -= 1;
                    break;
                }
                j += 1;
            }

            // Drain and compare.
            let mut out: [c_int; 16] = [0; 16];
            let mut out_nr: usize = 0;
            while h.nr > 0 {
                let p = __min_heap_peek(as_heap_char(&mut h as *mut IntHeap)) as *const c_int;
                out[out_nr] = *p;
                out_nr += 1;
                assert!(__min_heap_pop(
                    as_heap_char(&mut h as *mut IntHeap),
                    core::mem::size_of::<c_int>(),
                    &cbs as *const MinHeapCallbacks,
                    ptr::null_mut(),
                ));
            }
            assert_eq!(out_nr, model_nr);
            let mut i = 0usize;
            while i < out_nr {
                assert_eq!(out[i], model[i]);
                i += 1;
            }
        }
    }
}
