// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 fs/binfmt_script.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition fidelity analysis:
//! - struct linux_binprm is `__randomize_layout` AND opaque in generated bindings
//!   (zero-sized degradation) — member accesses compose through oracle-verified
//!   byte offsets taken directly from migration-object disassembly:
//!     interpreter  ptr @ 0x48   (mov %rax,0x48(%rbp) evidence)
//!     argc         int @ 0x70   (incl 0x70(%rbp) ×3 evidence)
//!     interp       ptr @ 0x80   (mov 0x80(%rbp),%rdi evidence)
//!     interp_flags uint @ 0xb8  (testb $0x4,0xb8(%rbp) evidence)
//!     buf[256]         @ 0xd8   (cmpw $0x2123,0xd8(%rdi) + lea 0x1d7 end evidence)
//!   These are migration-config truths (randstruct seed included), not portable
//!   constants — the composition class the briefing documents for opaque types.
//! - struct linux_binfmt likewise opaque — mirror with oracle-verified layout:
//!   32 bytes total, lh@0, module@0x10, load_binary@0x18 (reloc-position evidence).
//!   CONFIG_COREDUMP absent in migration — the coredump members compile out.
//! - core_initcall → level-1 PREL32 initcall entry (doctrine: `.long target - .`).
//! - module_exit for built-in compiles to a type-check shell only — no exitcall
//!   emission (doctrine); the exit function still emits as .exit.text.

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

#[allow(improper_ctypes)]
extern "C" {
    fn remove_arg_zero(bprm: *mut bindings::linux_binprm) -> c_int;
    fn copy_string_kernel(s: *const u8, bprm: *mut bindings::linux_binprm) -> c_int;
    fn bprm_change_interp(interp: *const u8, bprm: *mut bindings::linux_binprm) -> c_int;
    fn open_exec(name: *const u8) -> *mut bindings::file;
    fn __register_binfmt(fmt: *mut LinuxBinfmt, insert: c_int);
    fn unregister_binfmt(fmt: *mut LinuxBinfmt);
    fn strnchr(s: *const u8, count: usize, c: c_int) -> *const u8;
}

// migration-verified linux_binprm member offsets (randstruct-layout truth)
const BPRM_INTERPRETER_OFF: usize = 0x48;
const BPRM_ARGC_OFF: usize = 0x70;
const BPRM_INTERP_OFF: usize = 0x80;
const BPRM_INTERP_FLAGS_OFF: usize = 0xb8;
const BPRM_BUF_OFF: usize = 0xd8;
const BINPRM_BUF_SIZE: usize = 256;

const BINPRM_FLAGS_PATH_INACCESSIBLE: core::ffi::c_uint = 1 << 2;
const ENOEXEC: c_int = 8;
const ENOENT: c_int = 2;

/// Mirror of migration-config struct linux_binfmt — oracle-verified 32 bytes.
#[repr(C)]
pub struct LinuxBinfmt {
    lh: [*mut core::ffi::c_void; 2],
    module: *mut core::ffi::c_void,
    load_binary: Option<unsafe extern "C" fn(*mut bindings::linux_binprm) -> c_int>,
}

const _: () = assert!(core::mem::size_of::<LinuxBinfmt>() == 32);
const _: () = assert!(core::mem::offset_of!(LinuxBinfmt, load_binary) == 0x18);

// ── binprm member access through verified offsets ─────────────────────────────

#[inline(always)]
unsafe fn bprm_buf(bprm: *mut bindings::linux_binprm) -> *mut u8 {
    unsafe { (bprm as *mut u8).add(BPRM_BUF_OFF) }
}
#[inline(always)]
unsafe fn bprm_argc(bprm: *mut bindings::linux_binprm) -> *mut c_int {
    unsafe { (bprm as *mut u8).add(BPRM_ARGC_OFF) as *mut c_int }
}
#[inline(always)]
unsafe fn bprm_interp(bprm: *mut bindings::linux_binprm) -> *const u8 {
    unsafe { *((bprm as *mut u8).add(BPRM_INTERP_OFF) as *const *const u8) }
}
#[inline(always)]
unsafe fn bprm_interp_flags(bprm: *mut bindings::linux_binprm) -> core::ffi::c_uint {
    unsafe { *((bprm as *mut u8).add(BPRM_INTERP_FLAGS_OFF) as *const core::ffi::c_uint) }
}
#[inline(always)]
unsafe fn bprm_interpreter_ptr(bprm: *mut bindings::linux_binprm) -> *mut *mut bindings::file {
    unsafe { (bprm as *mut u8).add(BPRM_INTERPRETER_OFF) as *mut *mut bindings::file }
}

// ── pure parsing helpers (static upstream — global ELF documented) ────────────

/// Upstream spacetab inline.
#[inline(always)]
fn spacetab(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

/// Upstream next_non_spacetab — scan to first non-blank or NULL.
#[no_mangle]
unsafe extern "C" fn next_non_spacetab(first: *const u8, last: *const u8) -> *const u8 {
    let mut p = first;
    while p <= last {
        if !spacetab(unsafe { *p }) {
            return p;
        }
        p = unsafe { p.add(1) };
    }
    core::ptr::null()
}

/// Upstream next_terminator — scan to first blank/NUL or NULL.
#[no_mangle]
unsafe extern "C" fn next_terminator(first: *const u8, last: *const u8) -> *const u8 {
    let mut p = first;
    while p <= last {
        let c = unsafe { *p };
        if spacetab(c) || c == 0 {
            return p;
        }
        p = unsafe { p.add(1) };
    }
    core::ptr::null()
}

// ── the loader ────────────────────────────────────────────────────────────────

/// Upstream load_script — the #! interpreter parser, exact.
#[no_mangle]
unsafe extern "C" fn load_script(bprm: *mut bindings::linux_binprm) -> c_int {
    let buf = unsafe { bprm_buf(bprm) };

    if unsafe { *buf } != b'#' || unsafe { *buf.add(1) } != b'!' {
        return -ENOEXEC;
    }

    let buf_end = unsafe { buf.add(BINPRM_BUF_SIZE - 1) };
    let mut i_end = unsafe { strnchr(buf, BINPRM_BUF_SIZE, b'\n' as c_int) };
    if i_end.is_null() {
        i_end = unsafe { next_non_spacetab(buf.add(2), buf_end) };
        if i_end.is_null() {
            return -ENOEXEC; // entire buf spaces/tabs
        }
        if unsafe { next_terminator(i_end, buf_end) }.is_null() {
            return -ENOEXEC;
        }
        i_end = buf_end;
    }
    while spacetab(unsafe { *i_end.sub(1) }) {
        i_end = unsafe { i_end.sub(1) };
    }

    let i_name = unsafe { next_non_spacetab(buf.add(2), i_end) };
    if i_name.is_null() || i_name == i_end {
        return -ENOEXEC; // no interpreter name
    }

    let mut i_arg: *const u8 = core::ptr::null();
    let i_sep = unsafe { next_terminator(i_name, i_end) };
    if !i_sep.is_null() && unsafe { *i_sep } != 0 {
        i_arg = unsafe { next_non_spacetab(i_sep, i_end) };
    }

    if unsafe { bprm_interp_flags(bprm) } & BINPRM_FLAGS_PATH_INACCESSIBLE != 0 {
        return -ENOENT;
    }

    let mut retval = unsafe { remove_arg_zero(bprm) };
    if retval != 0 {
        return retval;
    }
    retval = unsafe { copy_string_kernel(bprm_interp(bprm), bprm) };
    if retval < 0 {
        return retval;
    }
    unsafe { *bprm_argc(bprm) += 1 };
    // upstream terminates the interpreter name/argument in-place
    unsafe { *(i_end as *mut u8) = 0 };
    if !i_arg.is_null() {
        unsafe { *(i_sep as *mut u8) = 0 };
        retval = unsafe { copy_string_kernel(i_arg, bprm) };
        if retval < 0 {
            return retval;
        }
        unsafe { *bprm_argc(bprm) += 1 };
    }
    retval = unsafe { copy_string_kernel(i_name, bprm) };
    if retval != 0 {
        return retval;
    }
    unsafe { *bprm_argc(bprm) += 1 };
    retval = unsafe { bprm_change_interp(i_name, bprm) };
    if retval < 0 {
        return retval;
    }

    let file = unsafe { open_exec(i_name) };
    // IS_ERR/PTR_ERR composition: error pointers are the top page of addresses.
    if (file as usize) >= (-4096isize) as usize {
        return (file as isize) as c_int;
    }

    unsafe { *bprm_interpreter_ptr(bprm) = file };
    0
}

// ── registration table (.data — non-const upstream static) ────────────────────

/// Interior-sync wrapper.
#[repr(transparent)]
pub struct ScriptFormatSync(core::cell::UnsafeCell<LinuxBinfmt>);
unsafe impl Sync for ScriptFormatSync {}

/// Upstream `static struct linux_binfmt script_format` — module NULL built-in,
/// load_binary = load_script, everything else zero.
#[no_mangle]
#[allow(non_upper_case_globals)]
static script_format: ScriptFormatSync = ScriptFormatSync(core::cell::UnsafeCell::new(LinuxBinfmt {
    lh: [core::ptr::null_mut(); 2],
    module: core::ptr::null_mut(),
    load_binary: Some(load_script as unsafe extern "C" fn(_) -> _),
}));

// ── init/exit ─────────────────────────────────────────────────────────────────

/// Upstream init_script_binfmt — register the format.
#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn init_script_binfmt() -> c_int {
    unsafe {
        // register_binfmt inline chain: __register_binfmt(fmt, 0) — exact.
        __register_binfmt(core::ptr::addr_of!(script_format) as *mut LinuxBinfmt, 0);
    }
    0
}

/// Upstream exit_script_binfmt — built-in module_exit is a type-check shell;
/// the function still compiles into .exit.text exactly as the oracle shows.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn exit_script_binfmt() {
    unsafe {
        unregister_binfmt(core::ptr::addr_of!(script_format) as *mut LinuxBinfmt);
    }
}

// core_initcall — level-1 PREL32 entry (migration doctrine).
core::arch::global_asm!(
    ".pushsection .initcall1.init,\"a\",@progbits",
    "__initcall__kmod_binfmt_script__318_156_init_script_binfmt1:",
    ".long init_script_binfmt - .",
    ".popsection",
);

// modinfo — exact oracle order/bytes
core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"binfmt_script.license=GPL\"",
    ".asciz \"binfmt_script.file=fs/binfmt_script\"",
    ".asciz \"binfmt_script.description=Kernel support for scripts starting with #!\"",
    ".popsection",
);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(binfmt_script_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: next_non_spacetab scanning exact — blanks skipped, first content returned.
    #[test]
    fn non_spacetab_scan() {
        let s = b" \t \tabc\0";
        unsafe {
            let r = next_non_spacetab(s.as_ptr(), s.as_ptr().add(7));
            assert_eq!(r, s.as_ptr().add(4));
        }
    }

    // Test 2: next_non_spacetab returns NULL for all-blank range.
    #[test]
    fn non_spacetab_all_blank() {
        let s = b"    \0";
        unsafe {
            let r = next_non_spacetab(s.as_ptr(), s.as_ptr().add(3));
            // blanks only — scans past end → NULL
            assert!(r.is_null());
        }
    }

    // Test 3: next_terminator stops at blank and at NUL.
    #[test]
    fn terminator_scan() {
        let s = b"abc def\0";
        unsafe {
            let r = next_terminator(s.as_ptr(), s.as_ptr().add(7));
            assert_eq!(r, s.as_ptr().add(3));
        }
        let t = b"abc\0xx";
        unsafe {
            let r = next_terminator(t.as_ptr(), t.as_ptr().add(5));
            assert_eq!(r, t.as_ptr().add(3));
        }
    }

    // Test 4: spacetab classification boundary.
    #[test]
    fn spacetab_boundary() {
        assert!(spacetab(b' '));
        assert!(spacetab(b'\t'));
        assert!(!spacetab(b'\n'));
        assert!(!spacetab(b'a'));
        assert!(!spacetab(0));
    }
}
