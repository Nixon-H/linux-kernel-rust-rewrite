// SPDX-License-Identifier: GPL-2.0-or-later
//! Naive finite-state-machine text search.
//!
//! Pure-Rust migration of `lib/ts_fsm.c`. Registers lazily through the Rust
//! textsearch core (`ts_fsm_init` is called once by `textsearch_prepare`).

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
const FSM_HEADER: usize = 4;

// Token types (enum order from include/linux/textsearch_fsm.h).
const FSM_SPECIFIC: u16 = 0;
const FSM_WILDCARD: u16 = 1;
const FSM_DIGIT: u16 = 2;
const FSM_XDIGIT: u16 = 3;
const FSM_PRINT: u16 = 4;
const FSM_ALPHA: u16 = 5;
const FSM_ALNUM: u16 = 6;
const FSM_ASCII: u16 = 7;
const FSM_CNTRL: u16 = 8;
const FSM_GRAPH: u16 = 9;
const FSM_LOWER: u16 = 10;
const FSM_UPPER: u16 = 11;
const FSM_PUNCT: u16 = 12;
const FSM_SPACE: u16 = 13;
const FSM_TYPE_MAX: u16 = 13;

// Recurrence modes.
const FSM_SINGLE: u8 = 0;
const FSM_PERHAPS: u8 = 1;
const FSM_ANY: u8 = 2;
const FSM_MULTI: u8 = 3;
const FSM_HEAD_IGNORE: u8 = 4;
const FSM_RECUR_MAX: u8 = 4;

// ctype flags (include/linux/ctype.h).
const C_U: u16 = 0x01;
const C_L: u16 = 0x02;
const C_D: u16 = 0x04;
const C_C: u16 = 0x08;
const C_P: u16 = 0x10;
const C_S: u16 = 0x20;
const C_X: u16 = 0x40;
const C_SP: u16 = 0x80;
const C_A: u16 = 0x100;
const C_W: u16 = 0x200;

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
#[derive(Copy, Clone)]
struct TsFsmToken {
    type_: u16,
    recur: u8,
    value: u8,
}

#[repr(C)]
struct TsFsm {
    ntokens: c_uint,
    tokens: [TsFsmToken; 0],
}

const _: () = assert!(core::mem::size_of::<TsOps>() == 72);
const _: () = assert!(core::mem::size_of::<TsConfig>() == 32);
const _: () = assert!(core::mem::size_of::<TsState>() == 52);
const _: () = assert!(core::mem::size_of::<TsFsmToken>() == 4);
const _: () = assert!(core::mem::size_of::<TsFsm>() == FSM_HEADER);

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

/// Map an FSM token type to its ctype flag mask.
const fn token_map(t: u16) -> u16 {
    match t {
        FSM_SPECIFIC => 0,
        FSM_WILDCARD => C_W,
        FSM_CNTRL => C_C,
        FSM_LOWER => C_L,
        FSM_UPPER => C_U,
        FSM_PUNCT => C_P,
        FSM_SPACE => C_S,
        FSM_DIGIT => C_D,
        FSM_XDIGIT => C_D | C_X,
        FSM_ALPHA => C_U | C_L,
        FSM_ALNUM => C_U | C_L | C_D,
        FSM_PRINT => C_P | C_U | C_L | C_D | C_SP,
        FSM_GRAPH => C_P | C_U | C_L | C_D,
        FSM_ASCII => C_A,
        _ => 0,
    }
}

/// Build the 256-entry ctype table used for token matching.
const fn build_lookup() -> [u16; 256] {
    let mut table = [0u16; 256];
    let mut i = 0usize;
    while i < 256 {
        let v: u16;
        if i >= 128 {
            let mut w = C_W;
            if i >= 160 {
                if i == 160 {
                    w |= C_S | C_SP;
                } else if i <= 191 {
                    w |= C_P;
                } else if i <= 214 {
                    w |= C_U;
                } else if i == 215 {
                    w |= C_P;
                } else if i <= 222 {
                    w |= C_U;
                } else if i <= 246 {
                    w |= C_L;
                } else if i == 247 {
                    w |= C_P;
                } else {
                    w |= C_L;
                }
            }
            v = w;
        } else {
            let mut w = C_W | C_A;
            if i < 0x20 || i == 0x7f {
                w |= C_C;
            }
            if i == 0x20 || (i >= 0x09 && i <= 0x0d) {
                w |= C_S;
            }
            if i == 0x20 {
                w |= C_SP;
            }
            if i >= 0x30 && i <= 0x39 {
                w |= C_D;
            }
            if i >= 0x41 && i <= 0x5a {
                w |= C_U;
            }
            if i >= 0x61 && i <= 0x7a {
                w |= C_L;
            }
            if (i >= 0x41 && i <= 0x46) || (i >= 0x61 && i <= 0x66) {
                w |= C_X;
            }
            if i >= 0x21
                && i <= 0x7e
                && !(i >= 0x30 && i <= 0x39)
                && !(i >= 0x41 && i <= 0x5a)
                && !(i >= 0x61 && i <= 0x7a)
            {
                w |= C_P;
            }
            v = w;
        }
        table[i] = v;
        i += 1;
    }
    table
}

static TOKEN_LOOKUP: [u16; 256] = build_lookup();

#[inline]
unsafe fn match_token(t: *const TsFsmToken, d: u8) -> bool {
    unsafe {
        if (*t).type_ != 0 {
            (TOKEN_LOOKUP[d as usize] & (*t).type_) != 0
        } else {
            (*t).value == d
        }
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

unsafe extern "C" fn fsm_find(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    unsafe {
        let fsm = config_priv(conf).cast::<TsFsm>();
        let ntokens = (*fsm).ntokens;
        let tokens = (*fsm).tokens.as_ptr();
        let get_next = match (*conf).get_next_block {
            Some(f) => f,
            None => return UINT_MAX,
        };

        let mut consumed: c_uint = (*state).offset;
        let mut data: *const u8 = ptr::null();
        let mut block_idx: c_uint = 0;
        let mut block_len: c_uint = 0;
        let strict = (*tokens).recur != FSM_HEAD_IGNORE;

        macro_rules! end_of_data {
            () => {{
                if block_idx >= block_len {
                    consumed += block_idx;
                    block_idx = 0;
                    block_len = get_next(consumed, &mut data, conf, state);
                    block_len == 0
                } else {
                    false
                }
            }};
        }

        if end_of_data!() {
            return UINT_MAX;
        }

        'startover: loop {
            let match_start = consumed + block_idx;
            let mut tok_idx: c_uint = 0;

            while tok_idx < ntokens {
                let cur = tokens.add(tok_idx as usize);
                let next = if tok_idx + 1 < ntokens {
                    tokens.add(tok_idx as usize + 1)
                } else {
                    ptr::null()
                };

                match (*cur).recur {
                    FSM_SINGLE => {
                        if end_of_data!() {
                            return UINT_MAX;
                        }
                        if !match_token(cur, *data.add(block_idx as usize)) {
                            if strict {
                                return UINT_MAX;
                            }
                            block_idx += 1;
                            continue 'startover;
                        }
                    }
                    FSM_PERHAPS => {
                        if end_of_data!() || !match_token(cur, *data.add(block_idx as usize)) {
                            tok_idx += 1;
                            continue;
                        }
                    }
                    FSM_MULTI => {
                        if end_of_data!() {
                            return UINT_MAX;
                        }
                        if !match_token(cur, *data.add(block_idx as usize)) {
                            if strict {
                                return UINT_MAX;
                            }
                            block_idx += 1;
                            continue 'startover;
                        }
                        block_idx += 1;
                        // Fall through to the ANY handling below.
                        if next.is_null() {
                            (*state).offset = consumed + block_idx;
                            return match_start;
                        }
                        if end_of_data!() {
                            tok_idx += 1;
                            continue;
                        }
                        while !match_token(next, *data.add(block_idx as usize)) {
                            if !match_token(cur, *data.add(block_idx as usize)) {
                                if strict {
                                    return UINT_MAX;
                                }
                                block_idx += 1;
                                continue 'startover;
                            }
                            block_idx += 1;
                            if end_of_data!() {
                                return UINT_MAX;
                            }
                        }
                        tok_idx += 1;
                        continue;
                    }
                    FSM_ANY => {
                        if next.is_null() {
                            (*state).offset = consumed + block_idx;
                            return match_start;
                        }
                        if end_of_data!() {
                            tok_idx += 1;
                            continue;
                        }
                        while !match_token(next, *data.add(block_idx as usize)) {
                            if !match_token(cur, *data.add(block_idx as usize)) {
                                if strict {
                                    return UINT_MAX;
                                }
                                block_idx += 1;
                                continue 'startover;
                            }
                            block_idx += 1;
                            if end_of_data!() {
                                return UINT_MAX;
                            }
                        }
                        tok_idx += 1;
                        continue;
                    }
                    FSM_HEAD_IGNORE => {
                        if end_of_data!() {
                            tok_idx += 1;
                            continue;
                        }
                        while !match_token(next, *data.add(block_idx as usize)) {
                            if !match_token(cur, *data.add(block_idx as usize)) {
                                return UINT_MAX;
                            }
                            block_idx += 1;
                            if end_of_data!() {
                                return UINT_MAX;
                            }
                        }
                        tok_idx += 1;
                        continue;
                    }
                    _ => return UINT_MAX,
                }
                block_idx += 1;
                tok_idx += 1;
            }

            if end_of_data!() {
                (*state).offset = consumed + block_idx;
                return match_start;
            }
            return UINT_MAX;
        }
    }
}

unsafe extern "C" fn fsm_get_pattern(conf: *mut TsConfig) -> *mut c_void {
    unsafe {
        let fsm = config_priv(conf).cast::<TsFsm>();
        (*fsm).tokens.as_mut_ptr().cast::<c_void>()
    }
}

unsafe extern "C" fn fsm_get_pattern_len(conf: *mut TsConfig) -> c_uint {
    unsafe {
        let fsm = config_priv(conf).cast::<TsFsm>();
        (*fsm).ntokens * core::mem::size_of::<TsFsmToken>() as c_uint
    }
}

unsafe extern "C" fn fsm_init(
    pattern: *const c_void,
    len: c_uint,
    gfp_mask: bindings::gfp_t,
    flags: c_int,
) -> *mut TsConfig {
    if pattern.is_null()
        || (len as usize) % core::mem::size_of::<TsFsmToken>() != 0
        || len < core::mem::size_of::<TsFsmToken>() as c_uint
        || (flags & TS_IGNORECASE) != 0
    {
        return err_ptr(EINVAL);
    }
    unsafe {
        let ntokens = len / core::mem::size_of::<TsFsmToken>() as c_uint;
        let tokens = pattern.cast::<TsFsmToken>();
        let mut i: c_uint = 0;
        while i < ntokens {
            let t = tokens.add(i as usize);
            if (*t).type_ > FSM_TYPE_MAX || (*t).recur > FSM_RECUR_MAX {
                return err_ptr(EINVAL);
            }
            if (*t).recur == FSM_HEAD_IGNORE && (i != 0 || i == ntokens - 1) {
                return err_ptr(EINVAL);
            }
            i += 1;
        }

        let priv_size = match FSM_HEADER.checked_add(len as usize) {
            Some(v) => v,
            None => return err_ptr(EINVAL),
        };
        let conf = alloc_ts_config(priv_size, gfp_mask);
        if is_err(conf as *const c_void) {
            return conf;
        }
        (*conf).flags = flags;

        let base = config_priv(conf);
        let fsm = base.cast::<TsFsm>();
        (*fsm).ntokens = ntokens;
        ptr::copy_nonoverlapping(
            pattern.cast::<u8>(),
            (*fsm).tokens.as_mut_ptr().cast::<u8>(),
            len as usize,
        );
        i = 0;
        while i < ntokens {
            let t = (*fsm).tokens.as_mut_ptr().add(i as usize);
            (*t).type_ = token_map((*t).type_);
            i += 1;
        }
        conf
    }
}

static mut FSM_OPS: TsOps = TsOps {
    name: b"fsm\0".as_ptr().cast(),
    init: Some(fsm_init),
    find: Some(fsm_find),
    destroy: None,
    get_pattern: Some(fsm_get_pattern),
    get_pattern_len: Some(fsm_get_pattern_len),
    owner: ptr::null_mut(),
    list: TsListHead {
        next: ptr::null_mut(),
        prev: ptr::null_mut(),
    },
};

/// Register the FSM algorithm with the textsearch core.
#[no_mangle]
pub extern "C" fn ts_fsm_init() -> c_int {
    unsafe { textsearch_register(ptr::addr_of_mut!(FSM_OPS)) }
}

#[kunit_tests(ts_fsm_rust)]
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

    fn specific(value: u8) -> TsFsmToken {
        TsFsmToken {
            type_: FSM_SPECIFIC,
            recur: FSM_SINGLE,
            value,
        }
    }

    #[test]
    fn strict_specific_match() {
        let tokens = [specific(b'a'), specific(b'b'), specific(b'c')];
        let data = b"xxabc";
        unsafe {
            let conf = textsearch_prepare(
                b"fsm\0".as_ptr().cast(),
                tokens.as_ptr().cast(),
                core::mem::size_of_val(&tokens) as c_uint,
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
            // Strict mode requires the match at offset 0.
            assert_eq!(pos, UINT_MAX);
            textsearch_destroy(conf);
        }
    }

    #[test]
    fn wildcard_match() {
        let mut tokens = [specific(b'a'), specific(b'b'), specific(b'c')];
        tokens[1].type_ = FSM_WILDCARD;
        let data = b"axc";
        unsafe {
            let conf = textsearch_prepare(
                b"fsm\0".as_ptr().cast(),
                tokens.as_ptr().cast(),
                core::mem::size_of_val(&tokens) as c_uint,
                bindings::GFP_KERNEL,
                0,
            );
            assert!(!conf.is_null());
            let mut state: TsState = core::mem::zeroed();
            let pos = textsearch_find_continuous(
                conf,
                &mut state,
                data.as_ptr().cast(),
                data.len() as c_uint,
            );
            assert_eq!(pos, 0);
            textsearch_destroy(conf);
        }
    }
}
