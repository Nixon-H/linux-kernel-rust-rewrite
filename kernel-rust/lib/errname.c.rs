// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's symbolic errno-name lookup.
//!
//! The lookup tables use the errno values imported from the same generated bindings that the rest
//! of the kernel's Rust code uses. This preserves the architecture-dependent numbering in the C
//! UAPI headers, including the special alpha/mips/parisc/powerpc/sparc layouts, the mips-only
//! `EDQUOT` special case, and errno names that exist only on particular architectures. Table holes
//! are null pointers exactly as in upstream's designated initializers. No C fallback implementation
//! or export shim is used.

use kernel::bindings;
use kernel::ffi::c_char;
use kernel::prelude::*;

/// Thin static-string pointer matching the element type of upstream's `const char *` tables.
#[repr(transparent)]
#[derive(Clone, Copy)]
struct ErrName(*const c_char);

// SAFETY: every `ErrName` in the immutable tables points at a statically allocated string literal
// or is null. The pointed-to bytes are never mutated, so shared references to the tables are
// thread-safe even though raw pointers are not automatically `Sync`.
unsafe impl Sync for ErrName {}

impl ErrName {
    const NULL: Self = Self(core::ptr::null());

    /// Create a table pointer from a string literal that already contains its trailing NUL.
    const fn new(s: &'static str) -> Self {
        Self(s.as_ptr().cast())
    }
}

macro_rules! err_name {
    ($err:ident) => {
        ErrName::new(concat!("-", stringify!($err), "\0"))
    };
}

macro_rules! put_name_0 {
    ($table:ident, $err:ident) => {
        $table[errno0_index(bindings::$err)] = err_name!($err);
    };
}

macro_rules! put_name_512 {
    ($table:ident, $err:ident) => {
        $table[errno512_index(bindings::$err)] = err_name!($err);
    };
}

const NAMES_0_LEN: usize = bindings::EHWPOISON as usize + 1;
const NAMES_512_LEN: usize = (bindings::ERECALLCONFLICT - 512 + 1) as usize;

/// Reproduce upstream's `BUILD_BUG_ON_ZERO(err <= 0 || err > 300)` range check.
const fn errno0_index(err: u32) -> usize {
    assert!(err != 0 && err <= 300);
    err as usize
}

/// Reproduce upstream's `BUILD_BUG_ON_ZERO(err < 512 || err > 550)` range check.
const fn errno512_index(err: u32) -> usize {
    assert!(err >= 512 && err <= 550);
    (err - 512) as usize
}

const fn build_names_0() -> [ErrName; NAMES_0_LEN] {
    let mut names = [ErrName::NULL; NAMES_0_LEN];

    put_name_0!(names, E2BIG);
    put_name_0!(names, EACCES);
    put_name_0!(names, EADDRINUSE);
    put_name_0!(names, EADDRNOTAVAIL);
    put_name_0!(names, EADV);
    put_name_0!(names, EAFNOSUPPORT);
    put_name_0!(names, EAGAIN);
    put_name_0!(names, EALREADY);
    put_name_0!(names, EBADE);
    put_name_0!(names, EBADF);
    put_name_0!(names, EBADFD);
    put_name_0!(names, EBADMSG);
    put_name_0!(names, EBADR);
    put_name_0!(names, EBADRQC);
    put_name_0!(names, EBADSLT);
    put_name_0!(names, EBFONT);
    put_name_0!(names, EBUSY);
    put_name_0!(names, ECANCELED);
    put_name_0!(names, ECHILD);
    put_name_0!(names, ECHRNG);
    put_name_0!(names, ECOMM);
    put_name_0!(names, ECONNABORTED);
    put_name_0!(names, ECONNREFUSED);
    put_name_0!(names, ECONNRESET);
    put_name_0!(names, EDEADLK);
    if bindings::EDEADLK != bindings::EDEADLOCK {
        put_name_0!(names, EDEADLOCK);
    }
    put_name_0!(names, EDESTADDRREQ);
    put_name_0!(names, EDOM);
    put_name_0!(names, EDOTDOT);
    #[cfg(not(CONFIG_MIPS))]
    {
        put_name_0!(names, EDQUOT);
    }
    put_name_0!(names, EEXIST);
    put_name_0!(names, EFAULT);
    put_name_0!(names, EFBIG);
    put_name_0!(names, EHOSTDOWN);
    put_name_0!(names, EHOSTUNREACH);
    put_name_0!(names, EHWPOISON);
    put_name_0!(names, EIDRM);
    put_name_0!(names, EILSEQ);
    #[cfg(CONFIG_MIPS)]
    {
        put_name_0!(names, EINIT);
    }
    put_name_0!(names, EINPROGRESS);
    put_name_0!(names, EINTR);
    put_name_0!(names, EINVAL);
    put_name_0!(names, EIO);
    put_name_0!(names, EISCONN);
    put_name_0!(names, EISDIR);
    put_name_0!(names, EISNAM);
    put_name_0!(names, EKEYEXPIRED);
    put_name_0!(names, EKEYREJECTED);
    put_name_0!(names, EKEYREVOKED);
    put_name_0!(names, EL2HLT);
    put_name_0!(names, EL2NSYNC);
    put_name_0!(names, EL3HLT);
    put_name_0!(names, EL3RST);
    put_name_0!(names, ELIBACC);
    put_name_0!(names, ELIBBAD);
    put_name_0!(names, ELIBEXEC);
    put_name_0!(names, ELIBMAX);
    put_name_0!(names, ELIBSCN);
    put_name_0!(names, ELNRNG);
    put_name_0!(names, ELOOP);
    put_name_0!(names, EMEDIUMTYPE);
    put_name_0!(names, EMFILE);
    put_name_0!(names, EMLINK);
    put_name_0!(names, EMSGSIZE);
    put_name_0!(names, EMULTIHOP);
    put_name_0!(names, ENAMETOOLONG);
    put_name_0!(names, ENAVAIL);
    put_name_0!(names, ENETDOWN);
    put_name_0!(names, ENETRESET);
    put_name_0!(names, ENETUNREACH);
    put_name_0!(names, ENFILE);
    put_name_0!(names, ENOANO);
    put_name_0!(names, ENOBUFS);
    put_name_0!(names, ENOCSI);
    put_name_0!(names, ENODATA);
    put_name_0!(names, ENODEV);
    put_name_0!(names, ENOENT);
    put_name_0!(names, ENOEXEC);
    put_name_0!(names, ENOKEY);
    put_name_0!(names, ENOLCK);
    put_name_0!(names, ENOLINK);
    put_name_0!(names, ENOMEDIUM);
    put_name_0!(names, ENOMEM);
    put_name_0!(names, ENOMSG);
    put_name_0!(names, ENONET);
    put_name_0!(names, ENOPKG);
    put_name_0!(names, ENOPROTOOPT);
    put_name_0!(names, ENOSPC);
    put_name_0!(names, ENOSR);
    put_name_0!(names, ENOSTR);
    put_name_0!(names, ENOSYS);
    put_name_0!(names, ENOTBLK);
    put_name_0!(names, ENOTCONN);
    put_name_0!(names, ENOTDIR);
    put_name_0!(names, ENOTEMPTY);
    put_name_0!(names, ENOTNAM);
    put_name_0!(names, ENOTRECOVERABLE);
    put_name_0!(names, ENOTSOCK);
    put_name_0!(names, ENOTTY);
    put_name_0!(names, ENOTUNIQ);
    put_name_0!(names, ENXIO);
    put_name_0!(names, EOPNOTSUPP);
    put_name_0!(names, EOVERFLOW);
    put_name_0!(names, EOWNERDEAD);
    put_name_0!(names, EPERM);
    put_name_0!(names, EPFNOSUPPORT);
    put_name_0!(names, EPIPE);
    #[cfg(CONFIG_SPARC)]
    {
        put_name_0!(names, EPROCLIM);
    }
    put_name_0!(names, EPROTO);
    put_name_0!(names, EPROTONOSUPPORT);
    put_name_0!(names, EPROTOTYPE);
    put_name_0!(names, ERANGE);
    put_name_0!(names, EREMCHG);
    #[cfg(CONFIG_MIPS)]
    {
        put_name_0!(names, EREMDEV);
    }
    put_name_0!(names, EREMOTE);
    put_name_0!(names, EREMOTEIO);
    put_name_0!(names, ERESTART);
    put_name_0!(names, ERFKILL);
    put_name_0!(names, EROFS);
    #[cfg(CONFIG_SPARC)]
    {
        put_name_0!(names, ERREMOTE);
    }
    put_name_0!(names, ESHUTDOWN);
    put_name_0!(names, ESOCKTNOSUPPORT);
    put_name_0!(names, ESPIPE);
    put_name_0!(names, ESRCH);
    put_name_0!(names, ESRMNT);
    put_name_0!(names, ESTALE);
    put_name_0!(names, ESTRPIPE);
    put_name_0!(names, ETIME);
    put_name_0!(names, ETIMEDOUT);
    put_name_0!(names, ETOOMANYREFS);
    put_name_0!(names, ETXTBSY);
    put_name_0!(names, EUCLEAN);
    put_name_0!(names, EUNATCH);
    put_name_0!(names, EUSERS);
    put_name_0!(names, EXDEV);
    put_name_0!(names, EXFULL);

    names
}

const fn build_names_512() -> [ErrName; NAMES_512_LEN] {
    let mut names = [ErrName::NULL; NAMES_512_LEN];

    put_name_512!(names, ERESTARTSYS);
    put_name_512!(names, ERESTARTNOINTR);
    put_name_512!(names, ERESTARTNOHAND);
    put_name_512!(names, ENOIOCTLCMD);
    put_name_512!(names, ERESTART_RESTARTBLOCK);
    put_name_512!(names, EPROBE_DEFER);
    put_name_512!(names, EOPENSTALE);
    put_name_512!(names, ENOPARAM);
    put_name_512!(names, EBADHANDLE);
    put_name_512!(names, ENOTSYNC);
    put_name_512!(names, EBADCOOKIE);
    put_name_512!(names, ENOTSUPP);
    put_name_512!(names, ETOOSMALL);
    put_name_512!(names, ESERVERFAULT);
    put_name_512!(names, EBADTYPE);
    put_name_512!(names, EJUKEBOX);
    put_name_512!(names, EIOCBQUEUED);
    put_name_512!(names, ERECALLCONFLICT);

    names
}

static NAMES_0: [ErrName; NAMES_0_LEN] = build_names_0();
static NAMES_512: [ErrName; NAMES_512_LEN] = build_names_512();

fn errname_for_errno(err: u32) -> *const c_char {
    if err < NAMES_0.len() as u32 {
        return NAMES_0[err as usize].0;
    }
    if err >= 512 && err - 512 < NAMES_512.len() as u32 {
        return NAMES_512[(err - 512) as usize].0;
    }
    if cfg!(CONFIG_MIPS) && err == bindings::EDQUOT {
        return err_name!(EDQUOT).0;
    }
    core::ptr::null()
}

fn errname_impl(err: i32) -> *const c_char {
    // For every input except `i32::MIN` this is exactly the kernel's `abs(err)`. Upstream declares
    // the minimum negative input undefined; using the wrapping bit pattern here avoids introducing
    // a Rust overflow-check panic into an otherwise unspecified case.
    let name = errname_for_errno(err.unsigned_abs());
    if name.is_null() {
        return core::ptr::null();
    }

    if err > 0 {
        // SAFETY: all table strings are static literals of the form "-ENAME\0", so advancing by
        // one byte remains inside the string allocation and skips only the leading '-'.
        unsafe { name.add(1) }
    } else {
        name
    }
}

/// Return the symbolic name of a positive or negative errno value.
///
/// This function has no pointer input, lifetime, aliasing, or concurrency requirements. Returned
/// pointers refer to immutable static strings.
#[export]
pub unsafe extern "C" fn errname(err: i32) -> *const c_char {
    errname_impl(err)
}

kernel::export_c_symbol!(errname);

const _: () = assert!(bindings::EAGAIN == bindings::EWOULDBLOCK);

#[cfg(CONFIG_PARISC)]
const _: () = {
    assert!(bindings::EREFUSED == bindings::ECONNREFUSED);
    assert!(bindings::ECANCELLED == bindings::ECANCELED);
};

struct ErrnameModule;

impl kernel::Module for ErrnameModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ErrnameModule,
    name: "errname",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Symbolic errno names implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(errname_rust)]
mod tests {
    use super::*;

    unsafe fn expect_cstr(ptr: *const c_char, expected: &[u8]) {
        assert!(!ptr.is_null());
        for (index, &byte) in expected.iter().enumerate() {
            // SAFETY: all test inputs are names in the immutable static errno tables.
            assert_eq!(unsafe { *ptr.cast::<u8>().add(index) }, byte);
        }
        // SAFETY: all test inputs are NUL-terminated static errno names.
        assert_eq!(unsafe { *ptr.cast::<u8>().add(expected.len()) }, 0);
    }

    #[test]
    fn positive_and_negative_errno_names_are_exact() {
        let eio = bindings::EIO as i32;
        unsafe {
            expect_cstr(errname_impl(-eio), b"-EIO");
            expect_cstr(errname_impl(eio), b"EIO");
        }
    }

    #[test]
    fn internal_restart_errors_are_named() {
        let err = bindings::ERESTARTSYS as i32;
        unsafe {
            expect_cstr(errname_impl(-err), b"-ERESTARTSYS");
            expect_cstr(errname_impl(err), b"ERESTARTSYS");
        }
    }

    #[test]
    fn holes_and_unknown_values_are_null() {
        assert!(errname_impl(0).is_null());
        assert!(errname_impl(-999_999).is_null());
        assert!(errname_impl(-(bindings::ENOGRACE as i32)).is_null());
    }

    #[test]
    fn edquot_is_named_on_all_architectures() {
        unsafe {
            expect_cstr(errname_impl(-(bindings::EDQUOT as i32)), b"-EDQUOT");
        }
    }

    #[test]
    fn edeadlock_conditional_alias_matches_upstream() {
        if bindings::EDEADLK != bindings::EDEADLOCK {
            unsafe {
                expect_cstr(errname_impl(-(bindings::EDEADLOCK as i32)), b"-EDEADLOCK");
            }
        } else {
            unsafe {
                expect_cstr(errname_impl(-(bindings::EDEADLOCK as i32)), b"-EDEADLK");
            }
        }
    }
}
