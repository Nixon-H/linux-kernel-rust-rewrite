// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/vsprintf.c` in the
//! active x86-64 validation configuration.
//!
//! The crate is modular because the upstream compilation unit is the kernel's
//! complete format/parse engine:
//!
//! - `vsprintf_core`: simple numeric parsing, decimal composition, the format
//!   state machine, integer/string output, and the printf entry points;
//! - `vsprintf_pointer`: hashed/restricted pointers and the kernel-specific
//!   `%p` extension family;
//! - `vsprintf_scan`: the scanf state machine and entry points.
//!
//! Active configuration facts include x86-64 LP64 little-endian types,
//! `CONFIG_KALLSYMS=y`, `CONFIG_RUST=y`, `CONFIG_PRINTK=y`,
//! `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y`, `CONFIG_MULTIUSER` unset,
//! `CONFIG_SYMBOLIC_ERRNAME` unset, `CONFIG_BINARY_PRINTF` unset,
//! `CONFIG_BLOCK` unset, `CONFIG_OF` unset, `CONFIG_COMMON_CLK` unset,
//! `CONFIG_HAVE_CLK` unset, and `CONFIG_BUG`/warning diagnostics inactive.
//! The config-inactive device-tree, block-device, symbolic-errname, and clock
//! name paths therefore collapse exactly as in the GCC oracle.  The binary
//! printf pair is part of upstream source but is not part of the active object
//! interface because `CONFIG_BINARY_PRINTF` is unset.
//!
//! This is a library object, not a module.  There is deliberately no `module!`
//! glue, no `rust_helper_*` edge, no C fallback, and no object-level payload.
//! Compiler-generated `.discard.addressable` records in the C oracle are dead
//! link-discarded metadata and are intentionally not reproduced.

#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};

mod vsprintf_core;
mod vsprintf_pointer;
mod vsprintf_scan;

pub(crate) const SIGN: u8 = 1;
pub(crate) const LEFT: u8 = 2;
pub(crate) const PLUS: u8 = 4;
pub(crate) const SPACE: u8 = 8;
pub(crate) const ZEROPAD: u8 = 16;
pub(crate) const SMALL: u8 = 32;
pub(crate) const SPECIAL: u8 = 64;

pub(crate) const FIELD_WIDTH_MAX: c_int = (1 << 23) - 1;
pub(crate) const PRECISION_MAX: c_int = (1 << 15) - 1;
pub(crate) const INT_MAX: c_int = c_int::MAX;
pub(crate) const SHRT_MAX: c_int = i16::MAX as c_int;
pub(crate) const PAGE_SIZE: usize = bindings::PAGE_SIZE;
pub(crate) const EBUSY: c_int = bindings::EBUSY as c_int;
pub(crate) const EFAULT: c_int = bindings::EFAULT as c_int;
pub(crate) const MAX_ERRNO: usize = 4095;

const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);
const _: () = assert!(core::mem::size_of::<*mut c_void>() == 8);
const _: () = assert!(PAGE_SIZE == 4096);
const _: () = assert!(ZEROPAD == b'0' - b' ');
const _: () = assert!(SMALL == (b'a' ^ b'A'));

/// Upstream `struct printf_spec`, packed to exactly eight bytes.
#[repr(C, packed)]
#[derive(Clone, Copy, Default)]
pub(crate) struct PrintfSpec {
    /// Flags consumed by `number()`.
    pub(crate) flags: u8,
    /// Number base (8, 10, or 16 for numeric output).
    pub(crate) base: u8,
    /// Precision, with -1 meaning unspecified.
    pub(crate) precision: i16,
    /// Field width, with -1 meaning unspecified.
    pub(crate) field_width: c_int,
}

const _: () = assert!(core::mem::size_of::<PrintfSpec>() == 8);

impl PrintfSpec {
    pub(crate) const fn new() -> Self {
        Self {
            flags: 0,
            base: 0,
            precision: 0,
            field_width: 0,
        }
    }
}

/// Upstream format-token state.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormatState {
    None = 0,
    Num = 1,
    Width = 2,
    Precision = 3,
    Char = 4,
    Str = 5,
    Ptr = 6,
    PercentChar = 7,
    Invalid = 8,
}

/// Upstream `struct fmt` tokenizer cursor.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct FmtCursor {
    /// Current format-string position.
    pub(crate) str: *const c_char,
    /// Token state as upstream's unsigned char.
    pub(crate) state: u8,
    /// Numeric argument size in bytes.
    pub(crate) size: u8,
}

impl FmtCursor {
    pub(crate) const fn new(str: *const c_char) -> Self {
        Self {
            str,
            state: FormatState::None as u8,
            size: 0,
        }
    }
}

/// Kernel ctype mask lookup.
///
/// # Safety
///
/// The exported `_ctype` object has entries for every unsigned byte.  `c` is
/// reduced to that domain before indexing.
#[inline(always)]
pub(crate) unsafe fn ctype_mask(c: u8) -> u8 {
    // SAFETY: `_ctype` is the immutable 256-entry upstream table.  Bindgen
    // models extern arrays as length zero, so the object address is used
    // directly, exactly like the C array-decay expression.
    unsafe { bindings::_ctype.as_ptr().add(c as usize).read() }
}

/// Upstream `isalnum`.
#[inline(always)]
pub(crate) unsafe fn isalnum(c: u8) -> bool {
    // SAFETY: byte-domain table lookup.
    unsafe { ctype_mask(c) & (0x01 | 0x02 | 0x04) != 0 }
}

/// Upstream `isalpha`.
#[inline(always)]
pub(crate) unsafe fn isalpha(c: u8) -> bool {
    // SAFETY: byte-domain table lookup.
    unsafe { ctype_mask(c) & (0x01 | 0x02) != 0 }
}

/// Upstream `isprint`.
#[inline(always)]
pub(crate) unsafe fn isprint(c: u8) -> bool {
    // SAFETY: byte-domain table lookup.
    unsafe { ctype_mask(c) & (0x10 | 0x01 | 0x02 | 0x04 | 0x80) != 0 }
}

/// Upstream `isspace` (false for NUL).
#[inline(always)]
pub(crate) unsafe fn isspace(c: u8) -> bool {
    // SAFETY: byte-domain table lookup.
    unsafe { ctype_mask(c) & 0x20 != 0 }
}

/// Upstream `isxdigit`.
#[inline(always)]
pub(crate) unsafe fn isxdigit(c: u8) -> bool {
    // SAFETY: byte-domain table lookup.
    unsafe { ctype_mask(c) & (0x04 | 0x40) != 0 }
}

/// Upstream builtin `isdigit`.
#[inline(always)]
pub(crate) fn isdigit(c: u8) -> bool {
    c.is_ascii_digit()
}

/// Upstream fast bitwise `_tolower` used by the parsers.
#[inline(always)]
pub(crate) fn fast_tolower(c: u8) -> u8 {
    c | 0x20
}

/// Upstream `isodigit`.
#[inline(always)]
pub(crate) fn isodigit(c: u8) -> bool {
    (b'0'..=b'7').contains(&c)
}

/// Upstream `isascii`.
#[inline(always)]
pub(crate) fn isascii(c: u8) -> bool {
    c <= 0x7f
}

/// Compare two kernel data pointers using the address ordering used by the C
/// arithmetic in this translation unit.
#[inline(always)]
pub(crate) fn ptr_lt(a: *mut c_char, b: *mut c_char) -> bool {
    (a as usize) < (b as usize)
}

/// Upstream wrapping byte-distance subtraction between two character pointers.
#[inline(always)]
pub(crate) fn ptr_distance(a: *const c_char, b: *const c_char) -> isize {
    (a as usize).wrapping_sub(b as usize) as isize
}

/// Read a byte at an upstream C-string position.
///
/// # Safety
///
/// The caller must uphold the same readable-storage contract as the upstream
/// use site.  This helper performs exactly one byte load.
#[inline(always)]
pub(crate) unsafe fn read_char(p: *const c_char) -> u8 {
    // SAFETY: caller contract documented at the helper.
    unsafe { core::ptr::read(p.cast::<u8>()) }
}

/// Write a byte at an upstream output position.
///
/// # Safety
///
/// The caller must ensure that `p` is writable for one byte.  All call sites
/// first perform upstream's output-limit check.
#[inline(always)]
pub(crate) unsafe fn write_char(p: *mut c_char, c: u8) {
    // SAFETY: caller contract documented at the helper.
    unsafe { core::ptr::write(p.cast::<u8>(), c) }
}

/// Volatile single-copy read used for upstream `READ_ONCE` scalar state.
///
/// # Safety
///
/// `p` must be valid for reading `T` and correctly aligned.
#[inline(always)]
pub(crate) unsafe fn read_once<T: Copy>(p: *const T) -> T {
    // SAFETY: caller supplies a valid aligned object; volatile single-copy is
    // the active x86 READ_ONCE composition.
    unsafe { core::ptr::read_volatile(p) }
}

/// Volatile single-copy write used for upstream `WRITE_ONCE` scalar state.
///
/// # Safety
///
/// `p` must be valid for writing `T` and correctly aligned.
#[inline(always)]
pub(crate) unsafe fn write_once<T: Copy>(p: *mut T, value: T) {
    // SAFETY: caller supplies a valid aligned object; volatile single-copy is
    // the active x86 WRITE_ONCE composition.
    unsafe { core::ptr::write_volatile(p, value) }
}

/// x86-64 current-CPU preempt-count load with the need-resched bit removed.
///
/// # Safety
///
/// Must execute in kernel context where `%gs` names the current per-CPU area.
#[inline(always)]
pub(crate) unsafe fn preempt_count() -> usize {
    let value: usize;
    // SAFETY: exact x86 qword per-CPU read composition with
    // CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS=y.  The MSB is the inverted
    // need-resched bit and is masked exactly like upstream preempt_count().
    unsafe {
        core::arch::asm!(
            "movq %gs:__preempt_count(%rip), {out}",
            out = out(reg) value,
            options(nostack, att_syntax),
        );
    }
    value & !(1usize << 63)
}

/// Interrupt-context test used by restricted-pointer formatting.
#[inline(always)]
pub(crate) unsafe fn in_hardirq() -> bool {
    const HARDIRQ_MASK: usize = 0x0f00_0000;
    // SAFETY: kernel per-CPU context contract.
    unsafe { preempt_count() & HARDIRQ_MASK != 0 }
}

/// Serving-softirq test used by restricted-pointer formatting.
#[inline(always)]
pub(crate) unsafe fn in_serving_softirq() -> bool {
    const SOFTIRQ_MASK: usize = 0x0000_ff00;
    const SOFTIRQ_OFFSET: usize = 0x0000_0100;
    // SAFETY: kernel per-CPU context contract.
    unsafe { preempt_count() & SOFTIRQ_MASK & SOFTIRQ_OFFSET != 0 }
}

/// NMI-context test used by restricted-pointer formatting.
#[inline(always)]
pub(crate) unsafe fn in_nmi() -> bool {
    // CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS=y makes all four high bits the
    // NMI mask in the low-int portion of the per-CPU count word.
    const NMI_MASK: usize = 0xf000_0000;
    // SAFETY: kernel per-CPU context contract.
    unsafe { preempt_count() & NMI_MASK != 0 }
}

/// Exported switch disabling hashed pointer formatting.
#[no_mangle]
#[link_section = ".data..ro_after_init"]
pub(crate) static mut no_hash_pointers: bool = false;

/// Early-boot weak-hash switch, upstream `static int debug_boot_weak_hash`.
#[link_section = ".data..ro_after_init"]
#[allow(non_upper_case_globals)]
#[export_name = "debug_boot_weak_hash"]
static mut debug_boot_weak_hash: c_int = 0;

/// Exported `%pK` restriction policy.
#[no_mangle]
#[link_section = ".data..read_mostly"]
pub(crate) static mut kptr_restrict: c_int = 0;

/// Whether the random pointer key has been published.
#[link_section = ".data..read_mostly"]
#[allow(non_upper_case_globals)]
#[export_name = "filled_random_ptr_key"]
static mut filled_random_ptr_key: bool = false;

/// SipHash key used for hashed kernel pointers.
#[link_section = ".data..read_mostly"]
#[allow(non_upper_case_globals)]
#[export_name = "ptr_key"]
static mut ptr_key: bindings::siphash_key_t = bindings::siphash_key_t { key: [0; 2] };

/// Boot-selected hash-pointer policy, upstream `enum hash_pointers_policy`.
#[link_section = ".init.data"]
#[allow(non_upper_case_globals)]
#[export_name = "hash_pointers_mode"]
static mut hash_pointers_mode: c_int = 0;

const HASH_PTR_AUTO: c_int = 0;
const HASH_PTR_ALWAYS: c_int = 1;
const HASH_PTR_NEVER: c_int = 2;

/// Access the early-boot weak-hash flag.
#[inline(always)]
pub(crate) unsafe fn debug_weak_hash_enabled() -> bool {
    // SAFETY: read-only access to the upstream static scalar.
    unsafe { core::ptr::read_volatile(&raw const debug_boot_weak_hash) != 0 }
}

/// Access the exported no-hash flag without forming a long-lived reference.
#[inline(always)]
pub(crate) unsafe fn no_hash_pointers_enabled() -> bool {
    // SAFETY: read-only volatile scalar access; upstream reads this mutable
    // policy word as a plain single-copy scalar.
    unsafe { core::ptr::read_volatile(&raw const no_hash_pointers) }
}

/// Access the exported `%pK` restriction value.
#[inline(always)]
pub(crate) unsafe fn kptr_restrict_value() -> c_int {
    // SAFETY: read-only volatile scalar access to the exported policy word.
    unsafe { core::ptr::read_volatile(&raw const kptr_restrict) }
}

/// Fill and publish the random pointer key, upstream `fill_ptr_key`.
///
/// # Safety
///
/// Called through the kernel notifier interface.  `nb`, `action`, and `data`
/// are unused exactly as upstream.
#[export_name = "fill_ptr_key"]
pub(crate) unsafe extern "C" fn fill_ptr_key(
    _nb: *mut bindings::notifier_block,
    _action: c_ulong,
    _data: *mut c_void,
) -> c_int {
    // SAFETY: `ptr_key` is upstream's static writable key storage and the RNG
    // extern writes exactly its object size.  The compiler fence plus volatile
    // publication is the x86 composition of smp_wmb()/WRITE_ONCE().
    unsafe {
        bindings::get_random_bytes(
            &raw mut ptr_key as *mut c_void,
            core::mem::size_of::<bindings::siphash_key_t>(),
        );
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        write_once(&raw mut filled_random_ptr_key, true);
    }
    bindings::NOTIFY_DONE as c_int
}

/// Static notifier block used by upstream `vsprintf_init_hashval()`.
#[export_name = "vsprintf_init_hashval.fill_ptr_key_nb"]
#[allow(non_upper_case_globals)]
static mut fill_ptr_key_nb: bindings::notifier_block = bindings::notifier_block {
    notifier_call: Some(fill_ptr_key),
    next: core::ptr::null_mut(),
    priority: 0,
};

/// Register the pointer-key notifier, upstream `vsprintf_init_hashval`.
///
/// # Safety
///
/// Runs as an initcall in kernel context.
#[link_section = ".init.text"]
#[export_name = "vsprintf_init_hashval"]
pub(crate) unsafe extern "C" fn vsprintf_init_hashval() -> c_int {
    // SAFETY: the static notifier object is upstream's initialized persistent
    // notifier block; execute_with_initialized_rng owns registration/callback
    // dispatch behavior.
    unsafe {
        bindings::execute_with_initialized_rng(&raw mut fill_ptr_key_nb);
    }
    0
}

/// Readiness/hash implementation shared by exported and formatting users.
///
/// # Safety
///
/// `hashval_out` must be writable for one unsigned long when success is
/// returned.
pub(crate) unsafe fn ptr_to_hashval_impl(
    ptr: *const c_void,
    hashval_out: *mut c_ulong,
) -> c_int {
    // SAFETY: volatile flag/key accesses implement upstream's publication
    // protocol.  On x86 the smp_rmb() after the flag load is a compiler
    // barrier; the dependent data reads are ordered by the same fence here.
    unsafe {
        if !read_once(&raw const filled_random_ptr_key) {
            return -EBUSY;
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        let hashval = bindings::siphash_1u64(ptr as u64, &raw const ptr_key) & 0xffff_ffff;
        core::ptr::write(hashval_out, hashval as c_ulong);
    }
    0
}

/// Map a pointer to its stable 32-bit public identifier.
///
/// # Safety
///
/// `hashval_out` must be writable for one unsigned long.  This is the exact
/// upstream public helper; it is globally visible but intentionally has no
/// export record, matching `lib/vsprintf.o`.
#[no_mangle]
pub(crate) unsafe extern "C" fn ptr_to_hashval(
    ptr: *const c_void,
    hashval_out: *mut c_ulong,
) -> c_int {
    // SAFETY: forwarded caller contract.
    unsafe { ptr_to_hashval_impl(ptr, hashval_out) }
}

/// Print one fixed kernel message without arguments.
///
/// # Safety
///
/// `msg` must be a valid NUL-terminated printk format string containing no
/// conversions.
#[inline(always)]
unsafe fn printk_fixed(msg: *const c_char) {
    // SAFETY: the static messages in this unit are valid format strings with
    // no conversions; _printk consumes only the format argument.
    unsafe {
        bindings::_printk(msg);
    }
}

/// Early-param enable for weak boot hashing, upstream function of the same name.
///
/// # Safety
///
/// `str` follows the kernel early-parameter callback contract and is unused.
#[link_section = ".init.text"]
#[export_name = "debug_boot_weak_hash_enable"]
pub(crate) unsafe extern "C" fn debug_boot_weak_hash_enable(_str: *mut c_char) -> c_int {
    // SAFETY: writable init-time static and valid static printk string.
    unsafe {
        core::ptr::write(&raw mut debug_boot_weak_hash, 1);
        printk_fixed(c"\x016debug_boot_weak_hash enabled\n".as_ptr().cast::<c_char>());
    }
    0
}

/// Parse and apply the `hash_pointers=` mode, upstream helper.
///
/// # Safety
///
/// `str` is either NULL or a valid NUL-terminated early-parameter string.
#[link_section = ".init.text"]
#[export_name = "hash_pointers_mode_parse"]
pub(crate) unsafe extern "C" fn hash_pointers_mode_parse(str: *mut c_char) -> c_int {
    // SAFETY: all string pointers are valid static NUL-terminated strings or
    // the valid early-parameter input supplied by the caller.  strcmp is the
    // exact upstream extern and no mutation of string memory occurs.
    unsafe {
        core::ptr::write(&raw mut no_hash_pointers, false);
        if str.is_null() {
            printk_fixed(c"\x014Hash pointers mode empty; falling back to auto.\n".as_ptr().cast::<c_char>());
            core::ptr::write(&raw mut hash_pointers_mode, HASH_PTR_AUTO);
        } else if bindings::strcmp(str, c"auto".as_ptr().cast::<c_char>()) == 0 {
            printk_fixed(c"\x016Hash pointers mode set to auto.\n".as_ptr().cast::<c_char>());
            core::ptr::write(&raw mut hash_pointers_mode, HASH_PTR_AUTO);
        } else if bindings::strcmp(str, c"never".as_ptr().cast::<c_char>()) == 0 {
            printk_fixed(c"\x016Hash pointers mode set to never.\n".as_ptr().cast::<c_char>());
            core::ptr::write(&raw mut hash_pointers_mode, HASH_PTR_NEVER);
            core::ptr::write(&raw mut no_hash_pointers, true);
        } else if bindings::strcmp(str, c"always".as_ptr().cast::<c_char>()) == 0 {
            printk_fixed(c"\x016Hash pointers mode set to always.\n".as_ptr().cast::<c_char>());
            core::ptr::write(&raw mut hash_pointers_mode, HASH_PTR_ALWAYS);
        } else {
            bindings::_printk(
                c"\x014Unknown hash_pointers mode '%s' specified; assuming auto.\n".as_ptr().cast::<c_char>(),
                str,
            );
            core::ptr::write(&raw mut hash_pointers_mode, HASH_PTR_AUTO);
        }
    }
    0
}

/// Early-param compatibility spelling for `hash_pointers=never`.
///
/// # Safety
///
/// `str` follows the early-parameter callback contract and is unused.
#[link_section = ".init.text"]
#[export_name = "no_hash_pointers_enable"]
pub(crate) unsafe extern "C" fn no_hash_pointers_enable(_str: *mut c_char) -> c_int {
    // SAFETY: the static string is a valid mode input.
    unsafe { hash_pointers_mode_parse(c"never".as_ptr().cast::<c_char>() as *mut c_char) }
}

/// Finalize hash-pointer policy after SLUB debug selection.
///
/// # Safety
///
/// Called during kernel initialization exactly as upstream.
#[link_section = ".init.text"]
#[no_mangle]
pub(crate) unsafe extern "C" fn hash_pointers_finalize(slub_debug: bool) {
    // SAFETY: init-time scalar writes and fixed valid printk strings; control
    // flow and message sequence match upstream exactly.
    unsafe {
        match core::ptr::read(&raw const hash_pointers_mode) {
            HASH_PTR_ALWAYS => core::ptr::write(&raw mut no_hash_pointers, false),
            HASH_PTR_NEVER => core::ptr::write(&raw mut no_hash_pointers, true),
            _ => core::ptr::write(&raw mut no_hash_pointers, slub_debug),
        }

        if !core::ptr::read(&raw const no_hash_pointers) {
            return;
        }

        printk_fixed(c"\x014**********************************************************\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014**   NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE   **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014**                                                      **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014** This system shows unhashed kernel memory addresses   **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014** via the console, logs, and other interfaces. This    **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014** might reduce the security of your system.            **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014**                                                      **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014** If you see this message and you are not debugging    **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014** the kernel, report this immediately to your system   **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014** administrator!                                       **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014**                                                      **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014** Use hash_pointers=always to force this mode off      **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014**                                                      **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014**   NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE   **\n".as_ptr().cast::<c_char>());
        printk_fixed(c"\x014**********************************************************\n".as_ptr().cast::<c_char>());
    }
}

// Early-parameter and subsys-initcall metadata.  These are data/link records
// rather than translated logic.  x86 uses PREL32 initcall entries, hence the
// four-byte program-counter-relative `.long` in .initcall4.init.
core::arch::global_asm!(
    ".section \".init.rodata\", \"a\"",
    "__setup_str_debug_boot_weak_hash_enable:",
    ".asciz \"debug_boot_weak_hash\"",
    "__setup_str_hash_pointers_mode_parse:",
    ".asciz \"hash_pointers\"",
    "__setup_str_no_hash_pointers_enable:",
    ".asciz \"no_hash_pointers\"",
    ".previous",
    ".section \".init.setup\", \"a\"",
    ".balign 8",
    "__setup_debug_boot_weak_hash_enable:",
    ".quad __setup_str_debug_boot_weak_hash_enable",
    ".quad debug_boot_weak_hash_enable",
    ".long 1",
    ".zero 4",
    "__setup_hash_pointers_mode_parse:",
    ".quad __setup_str_hash_pointers_mode_parse",
    ".quad hash_pointers_mode_parse",
    ".long 1",
    ".zero 4",
    "__setup_no_hash_pointers_enable:",
    ".quad __setup_str_no_hash_pointers_enable",
    ".quad no_hash_pointers_enable",
    ".long 1",
    ".zero 4",
    ".previous",
    ".section \".initcall4.init\", \"a\"",
    "__initcall__kmod_vsprintf__762_777_vsprintf_init_hashval4:",
    ".long vsprintf_init_hashval - .",
    ".previous",
);

// Upstream active-object export order.  CONFIG_BINARY_PRINTF is unset, so the
// upstream vbin_printf/bstr_printf conditional exports are absent exactly as
// in the oracle.  no_hash_pointers and kptr_restrict use the special
// GPL+printf_kunit module-namespace record form.  One assembly item preserves
// record order; these records are link metadata rather than translated logic.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_no_hash_pointers:", ".asciz \"GPL\"", ".ascii \"module:printf_kunit\\0\"", ".balign 8", ".quad no_hash_pointers",
    "__export_symbol_simple_strtoull:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad simple_strtoull",
    "__export_symbol_simple_strtoul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad simple_strtoul",
    "__export_symbol_simple_strtol:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad simple_strtol",
    "__export_symbol_simple_strtoll:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad simple_strtoll",
    "__export_symbol_kptr_restrict:", ".asciz \"GPL\"", ".ascii \"module:printf_kunit\\0\"", ".balign 8", ".quad kptr_restrict",
    "__export_symbol_vsnprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vsnprintf",
    "__export_symbol_vscnprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vscnprintf",
    "__export_symbol_snprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad snprintf",
    "__export_symbol_scnprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad scnprintf",
    "__export_symbol_vsprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vsprintf",
    "__export_symbol_sprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sprintf",
    "__export_symbol_vsscanf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad vsscanf",
    "__export_symbol_sscanf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sscanf",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_no_hash_pointers:", ".asciz \"GPL\"", ".ascii \"module:printf_kunit\\0\"", ".balign 4", ".long no_hash_pointers",
    "__export_symbol_simple_strtoull:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long simple_strtoull",
    "__export_symbol_simple_strtoul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long simple_strtoul",
    "__export_symbol_simple_strtol:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long simple_strtol",
    "__export_symbol_simple_strtoll:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long simple_strtoll",
    "__export_symbol_kptr_restrict:", ".asciz \"GPL\"", ".ascii \"module:printf_kunit\\0\"", ".balign 4", ".long kptr_restrict",
    "__export_symbol_vsnprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long vsnprintf",
    "__export_symbol_vscnprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long vscnprintf",
    "__export_symbol_snprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long snprintf",
    "__export_symbol_scnprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long scnprintf",
    "__export_symbol_vsprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long vsprintf",
    "__export_symbol_sprintf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sprintf",
    "__export_symbol_vsscanf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long vsscanf",
    "__export_symbol_sscanf:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sscanf",
    ".previous",
);
