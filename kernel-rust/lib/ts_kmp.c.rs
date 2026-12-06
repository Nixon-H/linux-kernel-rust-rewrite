// SPDX-License-Identifier: GPL-2.0-or-later
//! Knuth-Morris-Pratt text search algorithm.
//!
//! Pure-Rust migration of `lib/ts_kmp.c`. Registers lazily through the Rust
//! textsearch core (`ts_kmp_init` is called once by `textsearch_prepare`).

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
struct TsKmp {
    pattern: *mut u8,
    pattern_len: c_uint,
    prefix_tbl: [c_uint; 0],
}

const _: () = assert!(core::mem::size_of::<TsOps>() == 72);
const _: () = assert!(core::mem::size_of::<TsConfig>() == 32);
const _: () = assert!(core::mem::size_of::<TsState>() == 52);
const _: () = assert!(core::mem::size_of::<TsKmp>() == 16);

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

/// Allocate a zeroed `ts_config` with `payload` private bytes.
///
/// # Safety
/// `gfp` must be a valid allocation mask.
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

/// Compute the KMP prefix table.
///
/// # Safety
/// `pattern` must be readable for `len` bytes; `tbl` writable for `len` u32s.
unsafe fn compute_prefix_tbl(pattern: *const u8, len: c_uint, tbl: *mut c_uint, icase: bool) {
    #[inline(always)]
    unsafe fn fold(pattern: *const u8, idx: c_uint, icase: bool) -> u8 {
        let b = unsafe { *pattern.add(idx as usize) };
        if icase {
            ascii_upper(b)
        } else {
            b
        }
    }

    let mut k: c_uint = 0;
    let mut q: c_uint = 1;
    while q < len {
        unsafe {
            let pq = fold(pattern, q, icase);
            while k > 0 && fold(pattern, k, icase) != pq {
                k = *tbl.add(k as usize - 1);
            }
            if fold(pattern, k, icase) == pq {
                k += 1;
            }
            *tbl.add(q as usize) = k;
        }
        q += 1;
    }
}


/// # Safety
/// `conf` must be a configuration created by `kmp_init`.
unsafe extern "C" fn kmp_find(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    unsafe {
        let kmp = config_priv(conf).cast::<TsKmp>();
        let patlen = (*kmp).pattern_len;
        let pattern = (*kmp).pattern;
        let icase = ((*conf).flags & TS_IGNORECASE) != 0;
        let get_next = match (*conf).get_next_block {
            Some(f) => f,
            None => return UINT_MAX,
        };
        let mut consumed = (*state).offset;
        let mut q: c_uint = 0;

        loop {
            let mut text: *const u8 = ptr::null();
            let text_len = get_next(consumed, &mut text, conf, state);
            if text_len == 0 {
                break;
            }

            let mut i: c_uint = 0;
            while i < text_len {
                let mut t = *text.add(i as usize);
                if icase {
                    t = ascii_upper(t);
                }
                while q > 0 && *pattern.add(q as usize) != t {
                    q = *(*kmp).prefix_tbl.as_ptr().add(q as usize - 1);
                }
                if *pattern.add(q as usize) == t {
                    q += 1;
                }
                if q == patlen {
                    (*state).offset = consumed + i + 1;
                    return (*state).offset - patlen;
                }
                i += 1;
            }
            consumed += text_len;
        }
        UINT_MAX
    }
}

/// # Safety
/// `conf` must be a kmp configuration.
unsafe extern "C" fn kmp_get_pattern(conf: *mut TsConfig) -> *mut c_void {
    unsafe {
        let kmp = config_priv(conf).cast::<TsKmp>();
        (*kmp).pattern.cast::<c_void>()
    }
}

/// # Safety
/// `conf` must be a kmp configuration.
unsafe extern "C" fn kmp_get_pattern_len(conf: *mut TsConfig) -> c_uint {
    unsafe {
        let kmp = config_priv(conf).cast::<TsKmp>();
        (*kmp).pattern_len
    }
}

/// # Safety
/// `pattern` must be readable for `len` bytes.
unsafe extern "C" fn kmp_init(
    pattern: *const c_void,
    len: c_uint,
    gfp_mask: bindings::gfp_t,
    flags: c_int,
) -> *mut TsConfig {
    if len == 0 || pattern.is_null() {
        return err_ptr(EINVAL);
    }
    unsafe {
        let prefix_len = match (len as usize).checked_mul(core::mem::size_of::<c_uint>()) {
            Some(v) => v,
            None => return err_ptr(EINVAL),
        };
        let priv_size = match 16usize.checked_add(len as usize) {
            Some(v) => v,
            None => return err_ptr(EINVAL),
        };
        let priv_size = match priv_size.checked_add(prefix_len) {
            Some(v) => v,
            None => return err_ptr(EINVAL),
        };

        let conf = alloc_ts_config(priv_size, gfp_mask);
        if is_err(conf as *const c_void) {
            return conf;
        }
        (*conf).flags = flags;

        let base = config_priv(conf);
        let kmp = base.cast::<TsKmp>();
        (*kmp).pattern_len = len;
        (*kmp).pattern = base.add(16).add(prefix_len);

        let icase = (flags & TS_IGNORECASE) != 0;
        compute_prefix_tbl(
            pattern.cast::<u8>(),
            len,
            base.add(16).cast::<c_uint>(),
            icase,
        );

        let mut i = 0usize;
        while i < len as usize {
            let b = *pattern.cast::<u8>().add(i);
            *(*kmp).pattern.add(i) = if icase { ascii_upper(b) } else { b };
            i += 1;
        }
        conf
    }
}

static mut KMP_OPS: TsOps = TsOps {
    name: b"kmp\0".as_ptr().cast(),
    init: Some(kmp_init),
    find: Some(kmp_find),
    destroy: None,
    get_pattern: Some(kmp_get_pattern),
    get_pattern_len: Some(kmp_get_pattern_len),
    owner: ptr::null_mut(),
    list: TsListHead {
        next: ptr::null_mut(),
        prev: ptr::null_mut(),
    },
};

/// Register the KMP algorithm with the textsearch core.
#[no_mangle]
pub extern "C" fn ts_kmp_init() -> c_int {
    unsafe { textsearch_register(ptr::addr_of_mut!(KMP_OPS)) }
}

#[kunit_tests(ts_kmp_rust)]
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
    fn icase_match() {
        let pattern = b"Chicken";
        let data = b"the CHICKEN crossed";
        unsafe {
            let conf = textsearch_prepare(
                b"kmp\0".as_ptr().cast(),
                pattern.as_ptr().cast(),
                pattern.len() as c_uint,
                bindings::GFP_KERNEL,
                TS_IGNORECASE,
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
            assert_eq!(pos, 4);
            textsearch_destroy(conf);
        }
    }

    #[test]
    fn pattern_round_trip() {
        let pattern = b"abcabc";
        unsafe {
            let conf = textsearch_prepare(
                b"kmp\0".as_ptr().cast(),
                pattern.as_ptr().cast(),
                pattern.len() as c_uint,
                bindings::GFP_KERNEL,
                0,
            );
            assert!(!conf.is_null());
            let got = kmp_get_pattern(conf) as *const u8;
            let len = kmp_get_pattern_len(conf);
            assert_eq!(len as usize, pattern.len());
            let mut i = 0usize;
            while i < pattern.len() {
                assert_eq!(*got.add(i), pattern[i]);
                i += 1;
            }
            textsearch_destroy(conf);
        }
    }
}
