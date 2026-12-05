// SPDX-License-Identifier: GPL-2.0

//! Scatterlist splitting helpers.
//!
//! Pure-Rust migration of `lib/sg_split.c`.
//!
//! This preserves the original algorithm, error paths, allocation behavior,
//! and exported symbol semantics. It does not provide a C fallback or shim.

use core::ffi::{c_int, c_long, c_uint, c_void};
use core::ptr;

use kernel::bindings;
use kernel::prelude::*;

#[allow(non_camel_case_types)]
type dma_addr_t = bindings::dma_addr_t;
#[allow(non_camel_case_types)]
type gfp_t = bindings::gfp_t;
#[allow(non_camel_case_types)]
type off_t = c_long;

const SG_CHAIN: usize = 0x01;
const SG_END: usize = 0x02;
const SG_PAGE_LINK_MASK: usize = SG_CHAIN | SG_END;

#[allow(non_camel_case_types)]
type Scatterlist = bindings::scatterlist;

#[repr(C)]
struct SgSplitter {
    in_sg0: *mut Scatterlist,
    nents: c_int,
    skip_sg0: off_t,
    length_last_sg: c_uint,
    out_sg: *mut Scatterlist,
}

extern "C" {
    fn sg_nents(sg: *mut Scatterlist) -> c_int;
}

#[inline]
unsafe fn sg_is_chain(sg: *const Scatterlist) -> bool {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe { ((*sg).page_link & SG_CHAIN) != 0 }
}

#[inline]
unsafe fn sg_is_last(sg: *const Scatterlist) -> bool {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe { ((*sg).page_link & SG_END) != 0 }
}

#[inline]
unsafe fn sg_chain_ptr(sg: *mut Scatterlist) -> *mut Scatterlist {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe { ((*sg).page_link & !SG_PAGE_LINK_MASK) as *mut Scatterlist }
}

#[inline]
unsafe fn sg_next(sg: *mut Scatterlist) -> *mut Scatterlist {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    if unsafe { sg_is_last(sg) } {
        return ptr::null_mut();
    }

    // SAFETY: A non-last scatterlist entry has a next entry in the same table
    // or a chain pointer.
    let mut next = unsafe { sg.add(1) };
    // SAFETY: `next` points to a valid scatterlist entry.
    if unsafe { sg_is_chain(next) } {
        // SAFETY: Chain entries store a valid pointer to the next table.
        next = unsafe { sg_chain_ptr(next) };
    }
    next
}

#[inline]
unsafe fn sg_mark_end(sg: *mut Scatterlist) {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe {
        (*sg).page_link |= SG_END;
        (*sg).page_link &= !SG_CHAIN;
    }
}

#[inline]
unsafe fn sg_dma_address(sg: *const Scatterlist) -> dma_addr_t {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe { (*sg).dma_address }
}

#[inline]
unsafe fn set_sg_dma_address(sg: *mut Scatterlist, val: dma_addr_t) {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe {
        (*sg).dma_address = val;
    }
}

#[inline]
unsafe fn sg_dma_len(sg: *const Scatterlist) -> c_uint {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe { (*sg).dma_length }
}

#[inline]
unsafe fn set_sg_dma_len(sg: *mut Scatterlist, val: c_uint) {
    // SAFETY: Caller guarantees `sg` is a valid scatterlist pointer.
    unsafe {
        (*sg).dma_length = val;
    }
}

#[inline]
unsafe fn kzalloc(size: usize, flags: gfp_t) -> *mut c_void {
    // `kzalloc` is a static inline in the C headers, so use the underlying
    // allocator and clear the result explicitly.
    let p = unsafe { bindings::__kmalloc_noprof(size, flags) };
    if !p.is_null() {
        // SAFETY: `p` points to `size` writable bytes from the allocator.
        unsafe {
            ptr::write_bytes(p as *mut u8, 0, size);
        }
    }
    p
}

#[inline]
unsafe fn kzalloc_array<T>(n: usize, gfp: gfp_t) -> *mut T {
    if n == 0 {
        return ptr::null_mut();
    }

    let Some(size) = n.checked_mul(core::mem::size_of::<T>()) else {
        return ptr::null_mut();
    };

    // SAFETY: `kzalloc` allocates `size` zeroed bytes or returns null.
    unsafe { kzalloc(size, gfp) as *mut T }
}

#[inline]
unsafe fn kmalloc_array<T>(n: usize, gfp: gfp_t) -> *mut T {
    if n == 0 {
        return ptr::null_mut();
    }

    let Some(size) = n.checked_mul(core::mem::size_of::<T>()) else {
        return ptr::null_mut();
    };

    // SAFETY: `__kmalloc_noprof` allocates `size` bytes or returns null.
    unsafe { bindings::__kmalloc_noprof(size, gfp) as *mut T }
}

#[inline]
unsafe fn kfree_ptr<T>(p: *mut T) {
    // SAFETY: `kfree` accepts null and pointers returned by kernel allocators.
    unsafe {
        bindings::kfree(p as *const c_void);
    }
}

unsafe fn sg_calculate_split(
    input: *mut Scatterlist,
    nents: c_int,
    mut nb_splits: c_int,
    mut skip: off_t,
    mut sizes: *const usize,
    splitters: *mut SgSplitter,
    mapped: bool,
) -> c_int {
    let mut i: c_int = 0;
    // SAFETY: Caller provides a valid `sizes` pointer for the first split.
    let mut size: usize = unsafe { ptr::read_unaligned(sizes) };
    let mut curr: *mut SgSplitter = splitters;
    let mut sg: *mut Scatterlist = input;

    while i < nb_splits {
        // SAFETY: `splitters` points to `nb_splits` allocated entries.
        let s = unsafe { splitters.add(i as usize) };
        // SAFETY: `s` is a valid splitter entry.
        unsafe {
            (*s).in_sg0 = ptr::null_mut();
            (*s).nents = 0;
        }
        i += 1;
    }

    i = 0;
    while i < nents {
        // SAFETY: `sg` is a valid scatterlist entry in the input list.
        let sglen: c_uint = if mapped {
            // SAFETY: `sg` is valid.
            unsafe { sg_dma_len(sg) }
        } else {
            // SAFETY: `sg` is valid.
            unsafe { (*sg).length }
        };

        if skip > sglen as off_t {
            skip -= sglen as off_t;
            i += 1;
            // SAFETY: `sg` is valid; `sg_next` returns the next entry or null.
            sg = unsafe { sg_next(sg) };
            continue;
        }

        let mut len: usize = core::cmp::min(size, ((sglen as off_t) - skip) as usize);

        // SAFETY: `curr` points to the current splitter entry.
        if unsafe { (*curr).in_sg0.is_null() } {
            // SAFETY: `curr` is valid for writes.
            unsafe {
                (*curr).in_sg0 = sg;
                (*curr).skip_sg0 = skip;
            }
        }

        size -= len;
        // SAFETY: `curr` is valid for writes.
        unsafe {
            (*curr).nents += 1;
            (*curr).length_last_sg = len as c_uint;
        }

        while size == 0 && ((skip as usize) + len) < (sglen as usize) {
            nb_splits -= 1;
            if nb_splits <= 0 {
                break;
            }

            // SAFETY: There is another splitter entry available.
            curr = unsafe { curr.add(1) };
            // SAFETY: There is another split size available.
            sizes = unsafe { sizes.add(1) };
            // SAFETY: `sizes` points to a valid size entry.
            size = unsafe { ptr::read_unaligned(sizes) };
            skip += len as off_t;
            len = core::cmp::min(size, ((sglen as off_t) - skip) as usize);

            // SAFETY: `curr` is valid for writes.
            unsafe {
                (*curr).in_sg0 = sg;
                (*curr).skip_sg0 = skip;
                (*curr).nents = 1;
                (*curr).length_last_sg = len as c_uint;
            }
            size -= len;
        }

        skip = 0;

        if size == 0 {
            nb_splits -= 1;
            if nb_splits > 0 {
                // SAFETY: There is another splitter entry available.
                curr = unsafe { curr.add(1) };
                // SAFETY: There is another split size available.
                sizes = unsafe { sizes.add(1) };
                // SAFETY: `sizes` points to a valid size entry.
                size = unsafe { ptr::read_unaligned(sizes) };
            }
        }

        if nb_splits == 0 {
            break;
        }

        i += 1;
        // SAFETY: `sg` is valid; `sg_next` returns the next entry or null.
        sg = unsafe { sg_next(sg) };
    }

    // SAFETY: `splitters` points to at least one splitter entry.
    let first_in_sg0 = unsafe { (*splitters).in_sg0 };
    if size != 0 || first_in_sg0.is_null() {
        return -(bindings::EINVAL as c_int);
    }

    0
}

unsafe fn sg_split_phys(splitters: *mut SgSplitter, nb_splits: c_int) {
    let mut i: c_int = 0;
    let mut split = splitters;

    while i < nb_splits {
        // SAFETY: `split` points to a valid splitter entry.
        let mut in_sg = unsafe { (*split).in_sg0 };
        // SAFETY: `split` points to a valid splitter entry.
        let mut out_sg = unsafe { (*split).out_sg };
        let mut j: c_int = 0;

        // SAFETY: `split` points to a valid splitter entry.
        let nents = unsafe { (*split).nents };
        while j < nents {
            // SAFETY: `in_sg` and `out_sg` point to valid scatterlist entries.
            unsafe {
                ptr::copy_nonoverlapping(in_sg, out_sg, 1);
                if j == 0 {
                    (*out_sg).offset += (*split).skip_sg0 as c_uint;
                    (*out_sg).length -= (*split).skip_sg0 as c_uint;
                }
                set_sg_dma_address(out_sg, 0 as dma_addr_t);
                set_sg_dma_len(out_sg, 0);
                in_sg = sg_next(in_sg);
            }

            j += 1;
            // SAFETY: Output scatterlist arrays are contiguous and have `nents` entries.
            out_sg = unsafe { out_sg.add(1) };
        }

        // SAFETY: `out_sg` has advanced by `nents` entries, so `out_sg - 1` is valid.
        unsafe {
            let last = out_sg.sub(1);
            (*last).length = (*split).length_last_sg;
            sg_mark_end(last);
        }

        i += 1;
        // SAFETY: `splitters` has `nb_splits` entries.
        split = unsafe { split.add(1) };
    }
}

unsafe fn sg_split_mapped(splitters: *mut SgSplitter, nb_splits: c_int) {
    let mut i: c_int = 0;
    let mut split = splitters;

    while i < nb_splits {
        // SAFETY: `split` points to a valid splitter entry.
        let mut in_sg = unsafe { (*split).in_sg0 };
        // SAFETY: `split` points to a valid splitter entry.
        let mut out_sg = unsafe { (*split).out_sg };
        let mut j: c_int = 0;

        // SAFETY: `split` points to a valid splitter entry.
        let nents = unsafe { (*split).nents };
        while j < nents {
            // SAFETY: `in_sg` and `out_sg` point to valid scatterlist entries.
            unsafe {
                let mut addr = sg_dma_address(in_sg);
                let mut len = sg_dma_len(in_sg);
                if j == 0 {
                    addr = addr + ((*split).skip_sg0 as dma_addr_t);
                    len = len - ((*split).skip_sg0 as c_uint);
                }
                set_sg_dma_address(out_sg, addr);
                set_sg_dma_len(out_sg, len);
                in_sg = sg_next(in_sg);
            }

            j += 1;
            // SAFETY: Output scatterlist arrays are contiguous and have `nents` entries.
            out_sg = unsafe { out_sg.add(1) };
        }

        // SAFETY: `out_sg` has advanced by `nents` entries, so `out_sg - 1` is valid.
        unsafe {
            let last = out_sg.sub(1);
            set_sg_dma_len(last, (*split).length_last_sg);
        }

        i += 1;
        // SAFETY: `splitters` has `nb_splits` entries.
        split = unsafe { split.add(1) };
    }
}

/// Split a scatterlist into several scatterlists.
///
/// # Safety
///
/// - `input` must point to a valid scatterlist chain/list compatible with
///   `sg_nents()` / `sg_next()`.
/// - `split_sizes` must point to `nb_splits` readable `usize` values.
/// - `out` must point to `nb_splits` writable `*mut Scatterlist` slots.
/// - `out_mapped_nents` must be null or point to `nb_splits` writable `c_int` slots.
/// - `in_mapped_nents`, when non-zero, must describe the mapped input nents as
///   expected by the original C API.
/// - On success, each `out[i]` is allocated by the kernel allocator and must be
///   freed by the caller with `kfree()`.
#[no_mangle]
pub unsafe extern "C" fn sg_split(
    input: *mut Scatterlist,
    in_mapped_nents: c_int,
    skip: off_t,
    nb_splits: c_int,
    split_sizes: *const usize,
    out: *mut *mut Scatterlist,
    out_mapped_nents: *mut c_int,
    gfp_mask: gfp_t,
) -> c_int {
    // SAFETY: All pointer dereferences in this function require the caller to
    // satisfy the contract documented above.
    unsafe {
        let splitters = kzalloc_array::<SgSplitter>(nb_splits as usize, gfp_mask);
        if splitters.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        let mut ret = sg_calculate_split(
            input,
            sg_nents(input),
            nb_splits,
            skip,
            split_sizes,
            splitters,
            false,
        );
        if ret < 0 {
            kfree_ptr(splitters);
            return ret;
        }

        ret = -(bindings::ENOMEM as c_int);
        let mut i: c_int = 0;
        while i < nb_splits {
            let nents = (*splitters.add(i as usize)).nents as usize;
            let out_sg = kmalloc_array::<Scatterlist>(nents, gfp_mask);
            (*splitters.add(i as usize)).out_sg = out_sg;
            if out_sg.is_null() {
                let mut j: c_int = 0;
                while j < nb_splits {
                    kfree_ptr((*splitters.add(j as usize)).out_sg);
                    j += 1;
                }
                kfree_ptr(splitters);
                return ret;
            }
            i += 1;
        }

        /*
         * The order of these 3 calls is important and should be kept.
         */
        sg_split_phys(splitters, nb_splits);
        if in_mapped_nents != 0 {
            ret = sg_calculate_split(
                input,
                in_mapped_nents,
                nb_splits,
                skip,
                split_sizes,
                splitters,
                true,
            );
            if ret < 0 {
                let mut j: c_int = 0;
                while j < nb_splits {
                    kfree_ptr((*splitters.add(j as usize)).out_sg);
                    j += 1;
                }
                kfree_ptr(splitters);
                return ret;
            }
            sg_split_mapped(splitters, nb_splits);
        }

        i = 0;
        while i < nb_splits {
            *out.add(i as usize) = (*splitters.add(i as usize)).out_sg;
            if !out_mapped_nents.is_null() {
                *out_mapped_nents.add(i as usize) = (*splitters.add(i as usize)).nents;
            }
            i += 1;
        }

        kfree_ptr(splitters);
        0
    }
}

kernel::export_c_symbol!(sg_split);

#[kunit_tests(sg_split)]
mod tests {
    use super::*;

    unsafe fn sg_init_table_manual(sgl: *mut Scatterlist, nents: usize) {
        // SAFETY: Caller provides a writable scatterlist array of `nents` entries.
        unsafe {
            ptr::write_bytes(sgl as *mut u8, 0, nents * core::mem::size_of::<Scatterlist>());
            if nents > 0 {
                sg_mark_end(sgl.add(nents - 1));
            }
        }
    }

    #[test]
    fn split_two_entries_with_skip() {
        let mut input: [Scatterlist; 2] = unsafe { core::mem::zeroed() };

        // SAFETY: `input` is a valid 2-entry scatterlist array.
        unsafe {
            sg_init_table_manual(input.as_mut_ptr(), 2);
        }

        input[0].offset = 0;
        input[0].length = 100;
        input[1].offset = 10;
        input[1].length = 200;

        let split_sizes: [usize; 2] = [100, 150];
        let mut out: [*mut Scatterlist; 2] = [ptr::null_mut(); 2];
        let mut out_mapped_nents: [c_int; 2] = [0; 2];

        // SAFETY: All pointers passed are valid for the requested split.
        let ret = unsafe {
            sg_split(
                input.as_mut_ptr(),
                0,
                50,
                2,
                split_sizes.as_ptr(),
                out.as_mut_ptr(),
                out_mapped_nents.as_mut_ptr(),
                bindings::GFP_KERNEL,
            )
        };

        assert_eq!(ret, 0);
        assert!(!out[0].is_null());
        assert!(!out[1].is_null());
        assert_eq!(out_mapped_nents[0], 2);
        assert_eq!(out_mapped_nents[1], 1);

        // SAFETY: `sg_split` returned success and allocated these arrays.
        unsafe {
            let o0_0 = &*out[0].add(0);
            let o0_1 = &*out[0].add(1);
            let o1_0 = &*out[1].add(0);

            assert_eq!(o0_0.offset, 50);
            assert_eq!(o0_0.length, 50);
            assert_eq!(o0_1.offset, 10);
            assert_eq!(o0_1.length, 50);

            assert!(!sg_is_last(out[0].add(0)));
            assert!(sg_is_last(out[0].add(1)));

            assert_eq!(o1_0.offset, 60);
            assert_eq!(o1_0.length, 150);
            assert!(sg_is_last(out[1].add(0)));

            // The physical split clears DMA address/length.
            assert_eq!(sg_dma_address(out[0].add(0)) as u64, 0u64);
            assert_eq!(sg_dma_len(out[0].add(0)), 0);
            assert_eq!(sg_dma_address(out[0].add(1)) as u64, 0u64);
            assert_eq!(sg_dma_len(out[0].add(1)), 0);
            assert_eq!(sg_dma_address(out[1].add(0)) as u64, 0u64);
            assert_eq!(sg_dma_len(out[1].add(0)), 0);
        }

        // SAFETY: Pointers were allocated by `sg_split` via kernel allocators.
        unsafe {
            bindings::kfree(out[0] as *const c_void);
            bindings::kfree(out[1] as *const c_void);
        }
    }

    #[test]
    fn split_two_entries_with_skip_mapped() {
        let mut input: [Scatterlist; 2] = unsafe { core::mem::zeroed() };

        // SAFETY: `input` is a valid 2-entry scatterlist array.
        unsafe {
            sg_init_table_manual(input.as_mut_ptr(), 2);
        }

        input[0].offset = 0;
        input[0].length = 100;
        input[0].dma_address = 0x1000;
        input[0].dma_length = 100;
        input[1].offset = 10;
        input[1].length = 200;
        input[1].dma_address = 0x2000;
        input[1].dma_length = 200;

        let split_sizes: [usize; 2] = [100, 150];
        let mut out: [*mut Scatterlist; 2] = [ptr::null_mut(); 2];
        let mut out_mapped_nents: [c_int; 2] = [0; 2];

        // SAFETY: All pointers passed are valid for the requested split.
        let ret = unsafe {
            sg_split(
                input.as_mut_ptr(),
                2,
                50,
                2,
                split_sizes.as_ptr(),
                out.as_mut_ptr(),
                out_mapped_nents.as_mut_ptr(),
                bindings::GFP_KERNEL,
            )
        };

        assert_eq!(ret, 0);
        assert!(!out[0].is_null());
        assert!(!out[1].is_null());
        assert_eq!(out_mapped_nents[0], 2);
        assert_eq!(out_mapped_nents[1], 1);

        // SAFETY: `sg_split` returned success and allocated these arrays.
        unsafe {
            // Physical view stays the same as the unmapped case.
            assert_eq!((*out[0].add(0)).offset, 50);
            assert_eq!((*out[0].add(0)).length, 50);
            assert_eq!((*out[0].add(1)).offset, 10);
            assert_eq!((*out[0].add(1)).length, 50);
            assert_eq!((*out[1].add(0)).offset, 60);
            assert_eq!((*out[1].add(0)).length, 150);

            // Mapped view: first entry skips 50 bytes, last is clamped to the
            // computed split length.
            assert_eq!(sg_dma_address(out[0].add(0)), 0x1032);
            assert_eq!(sg_dma_len(out[0].add(0)), 50);
            assert_eq!(sg_dma_address(out[0].add(1)), 0x2000);
            assert_eq!(sg_dma_len(out[0].add(1)), 50);
            assert_eq!(sg_dma_address(out[1].add(0)), 0x2032);
            assert_eq!(sg_dma_len(out[1].add(0)), 150);
        }

        // SAFETY: Pointers were allocated by `sg_split` via kernel allocators.
        unsafe {
            bindings::kfree(out[0] as *const c_void);
            bindings::kfree(out[1] as *const c_void);
        }
    }
}
