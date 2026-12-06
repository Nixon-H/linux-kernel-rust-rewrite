// SPDX-License-Identifier: GPL-2.0-or-later
//! Generic text search interface.
//!
//! Pure-Rust migration of `lib/textsearch.c`. The algorithm registry is a
//! fixed-size pointer table protected by a raw spinlock, replacing the C
//! RCU-list walk. Registration/unregistration and lookup are serialized; the
//! algorithm callbacks run outside the lock. `CONFIG_MODULE_UNLOAD` is
//! disabled in this build, so the C module-reference operations are no-ops and
//! are not reproduced; `TS_AUTOLOAD` is supported through `__request_module`.
//!
//! The C algorithms (`ts_kmp`, `ts_bm`, `ts_fsm`) remain consumers of this
//! core in this wave and register through the exported functions.

use core::ffi::{c_char, c_int, c_uint, c_void};
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

use kernel::bindings;
use kernel::prelude::*;

const MAX_TS_OPS: usize = 16;
const TS_AUTOLOAD: c_int = 1;
const UINT_MAX: c_uint = c_uint::MAX;

const EEXIST: c_int = -17;
const EINVAL: c_int = -22;
const ENOENT: c_int = -2;
const ENOMEM: c_int = -12;
const MAX_ERRNO: usize = 4095;

static mut TS_REGISTRY: [usize; MAX_TS_OPS] = [0; MAX_TS_OPS];
static mut TS_LOCK: bindings::spinlock_t = unsafe { core::mem::zeroed() };

static ALGOS_REGISTERED: AtomicBool = AtomicBool::new(false);

extern "C" {
    fn ts_kmp_init() -> c_int;
    fn ts_bm_init() -> c_int;
    fn ts_fsm_init() -> c_int;
}

/// Register the built-in Rust algorithms once, before the first lookup.
fn ensure_builtin_algorithms() {
    if !ALGOS_REGISTERED.swap(true, Ordering::AcqRel) {
        unsafe {
            let _ = ts_kmp_init();
            let _ = ts_bm_init();
            let _ = ts_fsm_init();
        }
    }
}

const TS_CB_LEN_OFF: usize = 0;
const TS_CB_DATA_OFF: usize = 8;

type TsInitFn = unsafe extern "C" fn(*const c_void, c_uint, bindings::gfp_t, c_int) -> *mut TsConfig;
type TsFindFn = unsafe extern "C" fn(*mut TsConfig, *mut TsState) -> c_uint;
type TsDestroyFn = unsafe extern "C" fn(*mut TsConfig);
type TsGetPatternFn = unsafe extern "C" fn(*mut TsConfig) -> *mut c_void;
type TsGetPatternLenFn = unsafe extern "C" fn(*mut TsConfig) -> c_uint;
type GetNextBlockFn =
    unsafe extern "C" fn(c_uint, *mut *const u8, *mut TsConfig, *mut TsState) -> c_uint;
type FinishFn = unsafe extern "C" fn(*mut TsConfig, *mut TsState);

#[repr(C)]
struct TsListHead {
    next: *mut TsListHead,
    prev: *mut TsListHead,
}

#[repr(C)]
/// Opaque C `struct ts_ops` layout used across the FFI boundary.
pub struct TsOps {
    name: *const c_char,
    init: Option<TsInitFn>,
    find: Option<TsFindFn>,
    destroy: Option<TsDestroyFn>,
    get_pattern: Option<TsGetPatternFn>,
    get_pattern_len: Option<TsGetPatternLenFn>,
    owner: *mut c_void,
    list: TsListHead,
}

#[repr(C)]
/// Opaque C `struct ts_config` layout used across the FFI boundary.
pub struct TsConfig {
    ops: *mut TsOps,
    flags: c_int,
    get_next_block: Option<GetNextBlockFn>,
    finish: Option<FinishFn>,
}

#[repr(C)]
/// Opaque C `struct ts_state` layout used across the FFI boundary.
pub struct TsState {
    offset: c_uint,
    cb: [c_char; 48],
}

const _: () = assert!(core::mem::size_of::<TsOps>() == 72);
const _: () = assert!(core::mem::size_of::<TsConfig>() == 32);
const _: () = assert!(core::mem::size_of::<TsState>() == 52);
const _: () = assert!(core::mem::offset_of!(TsState, cb) == 4);

// The raw spinlock is initialized by zeroing, which is only the unlocked
// representation without lock debugging. Refuse to build in that case.
#[cfg(any(CONFIG_DEBUG_SPINLOCK, CONFIG_PROVE_LOCKING, CONFIG_LOCKDEP))]
compile_error!("textsearch_rust requires CONFIG_DEBUG_SPINLOCK/PROVE_LOCKING/LOCKDEP=n");

#[inline(always)]
unsafe fn ts_lock() {
    unsafe {
        bindings::_raw_spin_lock(ptr::addr_of_mut!(TS_LOCK).cast::<bindings::raw_spinlock_t>());
    }
}

#[inline(always)]
unsafe fn ts_unlock() {
    unsafe {
        bindings::_raw_spin_unlock(ptr::addr_of_mut!(TS_LOCK).cast::<bindings::raw_spinlock_t>());
    }
}

/// Compare two NUL-terminated C strings.
///
/// # Safety
/// Both pointers must point to valid NUL-terminated strings.
unsafe fn c_str_eq(a: *const u8, b: *const u8) -> bool {
    let mut i = 0isize;
    loop {
        // SAFETY: caller guarantees both strings are NUL-terminated.
        let ca = unsafe { *a.offset(i) };
        let cb = unsafe { *b.offset(i) };
        if ca != cb || ca == 0 {
            return ca == cb;
        }
        i += 1;
    }
}

#[inline]
fn is_err(p: *const c_void) -> bool {
    p as usize >= usize::MAX - MAX_ERRNO + 1
}

#[inline]
fn err_ptr(err: c_int) -> *mut c_void {
    (err as isize) as *mut c_void
}

#[inline]
fn ptr_err(p: *const c_void) -> c_int {
    (p as isize) as c_int
}

/// Callback used by `textsearch_find_continuous`.
///
/// # Safety
/// `dst`, `conf` and `state` follow the C `get_next_block` contract.
unsafe extern "C" fn get_linear_data(
    consumed: c_uint,
    dst: *mut *const u8,
    _conf: *mut TsConfig,
    state: *mut TsState,
) -> c_uint {
    unsafe {
        let cb = (*state).cb.as_mut_ptr().cast::<u8>();
        let len = ptr::read_unaligned(cb.add(TS_CB_LEN_OFF).cast::<c_uint>());
        let data = ptr::read_unaligned(cb.add(TS_CB_DATA_OFF).cast::<*const c_void>());
        if consumed < len {
            *dst = (data as *const u8).add(consumed as usize);
            return len - consumed;
        }
        0
    }
}

/// Find an algorithm by name. Caller must hold `TS_LOCK`.
///
/// # Safety
/// `algo` must be a valid NUL-terminated string.
unsafe fn lookup_locked(algo: *const u8) -> *mut TsOps {
    let mut i = 0usize;
    while i < MAX_TS_OPS {
        // SAFETY: the registry is only accessed under `TS_LOCK`.
        let raw = unsafe { ptr::read_volatile(ptr::addr_of!(TS_REGISTRY[i])) };
        let ops = raw as *mut TsOps;
        if !ops.is_null() {
            // SAFETY: registered pointers remain valid until unregister.
            let name = unsafe { (*ops).name };
            if !name.is_null() && unsafe { c_str_eq(name.cast::<u8>(), algo) } {
                return ops;
            }
        }
        i += 1;
    }
    ptr::null_mut()
}

/// Register a textsearch module.
///
/// # Safety
/// `ops` must point to a valid `ts_ops` that outlives the registration.
#[no_mangle]
pub unsafe extern "C" fn textsearch_register(ops: *mut TsOps) -> c_int {
    if ops.is_null() {
        return EINVAL;
    }
    unsafe {
        if (*ops).name.is_null()
            || (*ops).find.is_none()
            || (*ops).init.is_none()
            || (*ops).get_pattern.is_none()
            || (*ops).get_pattern_len.is_none()
        {
            return EINVAL;
        }

        ts_lock();
        let mut free: isize = -1;
        let mut i = 0usize;
        while i < MAX_TS_OPS {
            let raw = ptr::read_volatile(ptr::addr_of!(TS_REGISTRY[i]));
            let entry = raw as *mut TsOps;
            if entry.is_null() {
                if free < 0 {
                    free = i as isize;
                }
            } else if !(*entry).name.is_null()
                && c_str_eq((*entry).name.cast::<u8>(), (*ops).name.cast::<u8>())
            {
                ts_unlock();
                return EEXIST;
            }
            i += 1;
        }
        if free < 0 {
            ts_unlock();
            return ENOMEM;
        }
        ptr::write_volatile(
            ptr::addr_of_mut!(TS_REGISTRY[free as usize]),
            ops as usize,
        );
        ts_unlock();
        0
    }
}
kernel::export_c_symbol!(textsearch_register);

/// Unregister a textsearch module.
///
/// # Safety
/// `ops` must be the pointer passed to `textsearch_register`.
#[no_mangle]
pub unsafe extern "C" fn textsearch_unregister(ops: *mut TsOps) -> c_int {
    if ops.is_null() {
        return ENOENT;
    }
    unsafe {
        ts_lock();
        let mut i = 0usize;
        while i < MAX_TS_OPS {
            let raw = ptr::read_volatile(ptr::addr_of!(TS_REGISTRY[i]));
            if raw as *mut TsOps == ops {
                ptr::write_volatile(ptr::addr_of_mut!(TS_REGISTRY[i]), 0usize);
                ts_unlock();
                return 0;
            }
            i += 1;
        }
        ts_unlock();
        ENOENT
    }
}
kernel::export_c_symbol!(textsearch_unregister);

/// Continue searching for a pattern.
///
/// # Safety
/// `conf` must be a valid configuration; `state` must be a valid search state.
unsafe fn ts_next(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    unsafe {
        let ops = (*conf).ops;
        if ops.is_null() {
            return UINT_MAX;
        }
        let find = match (*ops).find {
            Some(f) => f,
            None => return UINT_MAX,
        };
        let ret = find(conf, state);
        if let Some(finish) = (*conf).finish {
            finish(conf, state);
        }
        ret
    }
}

/// Start a new search.
///
/// # Safety
/// `conf` and `state` must be valid.
unsafe fn ts_find(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    unsafe {
        (*state).offset = 0;
        ts_next(conf, state)
    }
}

/// Search a pattern in continuous/linear data.
///
/// # Safety
/// `conf`/`state` must be valid; `data` must be readable for `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn textsearch_find_continuous(
    conf: *mut TsConfig,
    state: *mut TsState,
    data: *const c_void,
    len: c_uint,
) -> c_uint {
    unsafe {
        let cb = (*state).cb.as_mut_ptr().cast::<u8>();
        (*conf).get_next_block = Some(get_linear_data);
        ptr::write_unaligned(cb.add(TS_CB_LEN_OFF).cast::<c_uint>(), len);
        ptr::write_unaligned(cb.add(TS_CB_DATA_OFF).cast::<*const c_void>(), data);
        ts_find(conf, state)
    }
}
kernel::export_c_symbol!(textsearch_find_continuous);

/// Prepare a search configuration.
///
/// # Safety
/// `algo` must be a NUL-terminated string; `pattern` must be readable for
/// `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn textsearch_prepare(
    algo: *const c_char,
    pattern: *const c_void,
    len: c_uint,
    gfp_mask: bindings::gfp_t,
    flags: c_int,
) -> *mut TsConfig {
    if len == 0 || algo.is_null() {
        return err_ptr(EINVAL) as *mut TsConfig;
    }
    ensure_builtin_algorithms();
    unsafe {
        let algo_b = algo.cast::<u8>();
        ts_lock();
        let mut ops = lookup_locked(algo_b);
        ts_unlock();

        if ops.is_null() && (flags & TS_AUTOLOAD) != 0 {
            let mut name = [0u8; 64];
            name[0] = b't';
            name[1] = b's';
            name[2] = b'_';
            let mut i = 0usize;
            while i < 60 {
                let ch = *algo_b.add(i);
                if ch == 0 {
                    break;
                }
                name[3 + i] = ch;
                i += 1;
            }
            name[3 + i] = 0;
            // SAFETY: the format and name are valid C strings.
            bindings::__request_module(true, b"%s\0".as_ptr().cast(), name.as_ptr());
            ts_lock();
            ops = lookup_locked(algo_b);
            ts_unlock();
        }

        if ops.is_null() {
            return err_ptr(ENOENT) as *mut TsConfig;
        }

        let init = match (*ops).init {
            Some(f) => f,
            None => return err_ptr(EINVAL) as *mut TsConfig,
        };
        let conf = init(pattern, len, gfp_mask, flags);
        let conf_ptr = conf as *const c_void;
        if is_err(conf_ptr) {
            return conf;
        }
        if conf.is_null() {
            return err_ptr(ENOMEM) as *mut TsConfig;
        }
        (*conf).ops = ops;
        conf
    }
}
kernel::export_c_symbol!(textsearch_prepare);

/// Destroy a search configuration.
///
/// # Safety
/// `conf` must be a configuration returned by `textsearch_prepare`.
#[no_mangle]
pub unsafe extern "C" fn textsearch_destroy(conf: *mut TsConfig) {
    if conf.is_null() {
        return;
    }
    unsafe {
        let ops = (*conf).ops;
        if !ops.is_null() {
            if let Some(destroy) = (*ops).destroy {
                destroy(conf);
            }
        }
        bindings::kfree(conf as *const c_void);
    }
}
kernel::export_c_symbol!(textsearch_destroy);

/// Null pointer / error helper for tests.
fn errno_of(p: *mut TsConfig) -> c_int {
    if p.is_null() {
        return c_int::MIN;
    }
    if is_err(p as *const c_void) {
        ptr_err(p as *const c_void)
    } else {
        0
    }
}

#[kunit_tests(textsearch_rust)]
mod tests {
    use super::*;

    #[test]
    fn find_kmp_and_bm() {
        let pattern = b"chicken";
        let data = b"We dance the funky chicken";
        unsafe {
            for algo in [b"kmp\0".as_ptr(), b"bm\0".as_ptr()] {
                let conf = textsearch_prepare(
                    algo.cast(),
                    pattern.as_ptr().cast(),
                    pattern.len() as c_uint,
                    bindings::GFP_KERNEL,
                    0,
                );
                assert_eq!(errno_of(conf), 0);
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
    }

    #[test]
    fn next_occurrence() {
        let pattern = b"chicken";
        let data = b"chicken chicken";
        unsafe {
            let conf = textsearch_prepare(
                b"kmp\0".as_ptr().cast(),
                pattern.as_ptr().cast(),
                pattern.len() as c_uint,
                bindings::GFP_KERNEL,
                0,
            );
            assert_eq!(errno_of(conf), 0);
            let mut state: TsState = core::mem::zeroed();
            let first = textsearch_find_continuous(
                conf,
                &mut state,
                data.as_ptr().cast(),
                data.len() as c_uint,
            );
            assert_eq!(first, 0);
            let second = ts_next(conf, &mut state);
            assert_eq!(second, 8);
            textsearch_destroy(conf);
        }
    }

    #[test]
    fn empty_pattern_rejected() {
        unsafe {
            let conf = textsearch_prepare(
                b"kmp\0".as_ptr().cast(),
                core::ptr::null(),
                0,
                bindings::GFP_KERNEL,
                0,
            );
            assert_eq!(errno_of(conf), EINVAL);
        }
    }

    #[test]
    fn register_duplicate_and_unknown() {
        unsafe extern "C" fn dummy_init(
            _p: *const c_void,
            _l: c_uint,
            _g: bindings::gfp_t,
            _f: c_int,
        ) -> *mut TsConfig {
            ptr::null_mut()
        }
        unsafe extern "C" fn dummy_find(
            _c: *mut TsConfig,
            _s: *mut TsState,
        ) -> c_uint {
            UINT_MAX
        }
        unsafe extern "C" fn dummy_pat(_c: *mut TsConfig) -> *mut c_void {
            ptr::null_mut()
        }
        unsafe extern "C" fn dummy_len(_c: *mut TsConfig) -> c_uint {
            0
        }

        unsafe {
            let mut ops: TsOps = core::mem::zeroed();
            ops.name = b"zcode-dummy\0".as_ptr().cast();
            ops.init = Some(dummy_init);
            ops.find = Some(dummy_find);
            ops.get_pattern = Some(dummy_pat);
            ops.get_pattern_len = Some(dummy_len);

            assert_eq!(textsearch_register(&mut ops), 0);
            assert_eq!(textsearch_register(&mut ops), EEXIST);
            assert_eq!(textsearch_unregister(&mut ops), 0);
            assert_eq!(textsearch_unregister(&mut ops), ENOENT);
        }
    }
}
