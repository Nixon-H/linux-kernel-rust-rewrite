// SPDX-License-Identifier: GPL-2.0-or-later
//! Boyer-Moore text search algorithm.
//!
//! Pure-Rust migration of `lib/ts_bm.c`. Registers lazily through the Rust
//! textsearch core (`ts_bm_init` is called once by `textsearch_prepare`).

use core::ffi::{c_char, c_int, c_uint, c_void};
use core::ptr;

use kernel::bindings;
use kernel::prelude::*;

const TS_IGNORECASE: c_int = 2;
const UINT_MAX: c_uint = c_uint::MAX;
const EINVAL: c_int = -22;
const ENOMEM: c_int = -12;
const MAX_ERRNO: usize = 4095;
const TS_CONFIG_ALIGN: usize = 32;
const ASIZE: usize = 256;
const BM_HEADER: usize = 16 + ASIZE * core::mem::size_of::<c_uint>();

type TsInitFn = unsafe extern "C" fn(*const c_void, c_uint, bindings::gfp_t, c_int) -> *mut TsConfig;
type TsFindFn = unsafe extern "C" fn(*mut TsConfig, *mut TsState) -> c_uint;
type TsGetPatternFn = unsafe extern "C" fn(*mut TsConfig) -> *mut c_void;
type TsGetPatternLenFn = unsafe extern "C" fn(*mut TsConfig) -> c_uint;
type GetNextBlockFn =
    unsafe extern "C" fn(c_uint, *mut *const u8, *mut TsConfig, *mut TsState) -> c_uint;

#[repr(C)]
struct TsListHead {
    next: *mut TsListHead,
    prev: *mut TsListHead,
}

#[repr(C)]
struct TsOps {
    name: *const c_char,
    init: Option<TsInitFn>,
    find: Option<TsFindFn>,
    destroy: Option<unsafe extern "C" fn(*mut TsConfig)>,
    get_pattern: Option<TsGetPatternFn>,
    get_pattern_len: Option<TsGetPatternLenFn>,
    owner: *mut c_void,
    list: TsListHead,
}

#[repr(C)]
struct TsConfig {
    ops: *mut TsOps,
    flags: c_int,
    get_next_block: Option<GetNextBlockFn>,
    finish: Option<unsafe extern "C" fn(*mut TsConfig, *mut TsState)>,
}

#[repr(C)]
struct TsState {
    offset: c_uint,
    cb: [c_char; 48],
}

#[repr(C)]
struct TsBm {
    pattern: *mut u8,
    patlen: c_uint,
    bad_shift: [c_uint; ASIZE],
    good_shift: [c_uint; 0],
}

const _: () = assert!(core::mem::size_of::<TsBm>() == BM_HEADER);
const _: () = assert!(core::mem::size_of::<TsConfig>() == 32);
const _: () = assert!(core::mem::size_of::<TsState>() == 52);

extern "C" {
    fn textsearch_register(ops: *mut TsOps) -> c_int;
}

#[inline]
fn is_err(p: *const c_void) -> bool {
    p as usize >= usize::MAX - MAX_ERRNO + 1
}

#[inline]
fn err_ptr(err: c_int) -> *mut TsConfig {
    (err as isize) as *mut TsConfig
}

#[inline]
fn ascii_upper(b: u8) -> u8 {
    if b.is_ascii_lowercase() {
        b - (b'a' - b'A')
    } else {
        b
    }
}

#[inline]
fn ascii_lower(b: u8) -> u8 {
    if b.is_ascii_uppercase() {
        b + (b'a' - b'A')
    } else {
        b
    }
}

unsafe fn alloc_ts_config(payload: usize, gfp: bindings::gfp_t) -> *mut TsConfig {
    let total = match TS_CONFIG_ALIGN.checked_add(payload) {
        Some(v) => v,
        None => return err_ptr(EINVAL),
    };
    let p = unsafe { bindings::__kmalloc_noprof(total, gfp) };
    if p.is_null() {
        return err_ptr(ENOMEM);
    }
    unsafe {
        ptr::write_bytes(p as *mut u8, 0, total);
    }
    p as *mut TsConfig
}

#[inline]
unsafe fn config_priv(conf: *mut TsConfig) -> *mut u8 {
    unsafe { (conf as *mut u8).add(TS_CONFIG_ALIGN) }
}

/// Number of characters matching from the pattern tail backwards.
///
/// # Safety
/// `pattern` must be readable for `patlen` bytes; `text` must point at a
/// character with `patlen` readable bytes before it.
unsafe fn matchpat(
    pattern: *const u8,
    patlen: c_uint,
    text: *const u8,
    icase: bool,
) -> c_uint {
    let mut i: c_uint = 0;
    while i < patlen {
        unsafe {
            let mut t = *text.sub(i as usize);
            if icase {
                t = ascii_upper(t);
            }
            if t != *pattern.sub(i as usize) {
                break;
            }
        }
        i += 1;
    }
    i
}

unsafe fn subpattern(pattern: *const u8, i: c_int, j: c_int, mut g: c_int) -> bool {
    let mut x = i + g - 1;
    let mut y = j + g - 1;
    unsafe {
        while *pattern.offset(x as isize) == *pattern.offset(y as isize) {
            x -= 1;
            y -= 1;
            if y < 0 {
                return true;
            }
            g -= 1;
            if g == 0 {
                return *pattern.offset(i as isize - 1) != *pattern.offset(j as isize - 1);
            }
        }
    }
    false
}

unsafe fn compute_prefix_tbl(bm: *mut TsBm, flags: c_int) {
    unsafe {
        let patlen = (*bm).patlen;
        let pattern = (*bm).pattern;
        let mut i: usize = 0;
        while i < ASIZE {
            (*bm).bad_shift[i] = patlen;
            i += 1;
        }
        i = 0;
        while i + 1 < patlen as usize {
            let c = *pattern.add(i);
            (*bm).bad_shift[c as usize] = patlen - 1 - i as c_uint;
            if (flags & TS_IGNORECASE) != 0 {
                (*bm).bad_shift[ascii_lower(c) as usize] = patlen - 1 - i as c_uint;
            }
            i += 1;
        }

        let good = (*bm).good_shift.as_mut_ptr();
        *good = 1;
        let mut k: usize = 1;
        while k < patlen as usize {
            *good.add(k) = patlen;
            k += 1;
        }
        let mut idx: c_int = patlen as c_int - 1;
        let mut g: c_int = 1;
        while idx > 0 {
            let mut j: c_int = idx - 1;
            while j >= 1 - g {
                if subpattern(pattern, idx, j, g) {
                    *good.add(g as usize) = patlen - j as c_uint - g as c_uint;
                    break;
                }
                j -= 1;
            }
            idx -= 1;
            g += 1;
        }
    }
}

unsafe extern "C" fn bm_find(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    unsafe {
        let bm = config_priv(conf).cast::<TsBm>();
        let patlen = (*bm).patlen;
        let icase = ((*conf).flags & TS_IGNORECASE) != 0;
        let get_next = match (*conf).get_next_block {
            Some(f) => f,
            None => return UINT_MAX,
        };
        let mut consumed = (*state).offset;

        loop {
            let mut shift: c_int = patlen as c_int - 1;
            let mut text: *const u8 = ptr::null();
            let text_len = get_next(consumed, &mut text, conf, state);
            if text_len == 0 {
                break;
            }

            while shift < text_len as c_int {
                let i = matchpat(
                    (*bm).pattern.add(patlen as usize - 1),
                    patlen,
                    text.add(shift as usize),
                    icase,
                );
                if i == patlen {
                    return consumed + (shift as c_uint - (patlen - 1));
                }
                let bs = (*bm).bad_shift[*text.add((shift - i as c_int) as usize) as usize] as c_int;
                let good = *(*bm).good_shift.as_ptr().add(i as usize) as c_int;
                shift = core::cmp::max(shift - i as c_int + bs, shift + good);
            }
            consumed += text_len;
        }
        UINT_MAX
    }
}

unsafe extern "C" fn bm_get_pattern(conf: *mut TsConfig) -> *mut c_void {
    unsafe {
        let bm = config_priv(conf).cast::<TsBm>();
        (*bm).pattern.cast::<c_void>()
    }
}

unsafe extern "C" fn bm_get_pattern_len(conf: *mut TsConfig) -> c_uint {
    unsafe {
        let bm = config_priv(conf).cast::<TsBm>();
        (*bm).patlen
    }
}

unsafe extern "C" fn bm_init(
    pattern: *const c_void,
    len: c_uint,
    gfp_mask: bindings::gfp_t,
    flags: c_int,
) -> *mut TsConfig {
    if len == 0 || pattern.is_null() {
        return err_ptr(EINVAL);
    }
    unsafe {
        let good_len = match (len as usize).checked_mul(core::mem::size_of::<c_uint>()) {
            Some(v) => v,
            None => return err_ptr(EINVAL),
        };
        let priv_size = match BM_HEADER.checked_add(len as usize) {
            Some(v) => v,
            None => return err_ptr(EINVAL),
        };
        let priv_size = match priv_size.checked_add(good_len) {
            Some(v) => v,
            None => return err_ptr(EINVAL),
        };

        let conf = alloc_ts_config(priv_size, gfp_mask);
        if is_err(conf as *const c_void) {
            return conf;
        }
        (*conf).flags = flags;

        let base = config_priv(conf);
        let bm = base.cast::<TsBm>();
        (*bm).patlen = len;
        (*bm).pattern = base.add(BM_HEADER).add(good_len);

        let mut i = 0usize;
        while i < len as usize {
            let b = *pattern.cast::<u8>().add(i);
            *(*bm).pattern.add(i) = if (flags & TS_IGNORECASE) != 0 {
                ascii_upper(b)
            } else {
                b
            };
            i += 1;
        }
        compute_prefix_tbl(bm, flags);
        conf
    }
}

static mut BM_OPS: TsOps = TsOps {
    name: b"bm\0".as_ptr().cast(),
    init: Some(bm_init),
    find: Some(bm_find),
    destroy: None,
    get_pattern: Some(bm_get_pattern),
    get_pattern_len: Some(bm_get_pattern_len),
    owner: ptr::null_mut(),
    list: TsListHead {
        next: ptr::null_mut(),
        prev: ptr::null_mut(),
    },
};

/// Register the BM algorithm with the textsearch core.
#[no_mangle]
pub extern "C" fn ts_bm_init() -> c_int {
    unsafe { textsearch_register(ptr::addr_of_mut!(BM_OPS)) }
}

#[kunit_tests(ts_bm_rust)]
mod tests {
    use super::*;

    extern "C" {
        fn textsearch_prepare(
            algo: *const c_char,
            pattern: *const c_void,
            len: c_uint,
            gfp: bindings::gfp_t,
            flags: c_int,
        ) -> *mut TsConfig;
        fn textsearch_find_continuous(
            conf: *mut TsConfig,
            state: *mut TsState,
            data: *const c_void,
            len: c_uint,
        ) -> c_uint;
        fn textsearch_destroy(conf: *mut TsConfig);
    }

    #[test]
    fn find_in_text() {
        let pattern = b"chicken";
        let data = b"We dance the funky chicken";
        unsafe {
            let conf = textsearch_prepare(
                b"bm\0".as_ptr().cast(),
                pattern.as_ptr().cast(),
                pattern.len() as c_uint,
                bindings::GFP_KERNEL,
                0,
            );
            assert!(!conf.is_null());
            assert!(!is_err(conf as *const c_void));
            let mut state: TsState = core::mem::zeroed();
            let pos = textsearch_find_continuous(
                conf,
                &mut state,
                data.as_ptr().cast(),
                data.len() as c_uint,
            );
            assert_eq!(pos, 19);
            textsearch_destroy(conf);
        }
    }

    #[test]
    fn icase_find() {
        let pattern = b"Chicken";
        let data = b"the CHICKEN";
        unsafe {
            let conf = textsearch_prepare(
                b"bm\0".as_ptr().cast(),
                pattern.as_ptr().cast(),
                pattern.len() as c_uint,
                bindings::GFP_KERNEL,
                TS_IGNORECASE,
            );
            assert!(!conf.is_null());
            let mut state: TsState = core::mem::zeroed();
            let pos = textsearch_find_continuous(
                conf,
                &mut state,
                data.as_ptr().cast(),
                data.len() as c_uint,
            );
            assert_eq!(pos, 4);
            textsearch_destroy(conf);
        }
    }
}
