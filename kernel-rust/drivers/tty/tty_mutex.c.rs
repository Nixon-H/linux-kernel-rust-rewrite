// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/tty/tty_mutex.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-byte payload.
//!
//! Legacy TTY mutex glue. The port preserves the upstream extern/inline
//! boundary for the x86-64 validation target:
//!
//! - `tty_kref_get()` is upstream static-inline: its null guard is part of
//!   this unit, while `kref_get()` composes the exact relaxed atomic
//!   `refcount_inc()` operation, its instrumentation-layer cfgs, and its
//!   saturation diagnostics. `tty_kref_put()` is an extern interface edge and
//!   is never reimplemented here.
//! - `mutex_lock()`, `mutex_lock_interruptible()`, and `mutex_unlock()` are
//!   extern interface edges in the migration configuration. Their
//!   `CONFIG_DEBUG_LOCK_ALLOC` nested-lock spellings remain cfg-conditional,
//!   exactly as upstream's macros in `include/linux/mutex.h`.
//! - `lockdep_set_subclass()` is a no-op when `CONFIG_LOCKDEP` is disabled
//!   (the migration configuration). The lockdep-enabled branch preserves the
//!   upstream `lockdep_init_map_type()` composition rather than treating the
//!   function as unconditionally empty.
//!
//! Layout truth is migration-config truth. The assertions below use offsets
//! visible directly in the migration object: `legacy_mutex` at 0x78 and
//! `link` at 0x1b8. They intentionally do not copy the larger lockdep/debug
//! allyes layout.

use kernel::bindings;
use kernel::ffi::c_int;
use kernel::prelude::*;

// Migration-config layout assertions. These types come from bindgen generated
// for the same configuration; the constants make the object-derived layout
// contract explicit and reject accidental use of allyes offsets.
const _: () = {
    assert!(core::mem::offset_of!(bindings::tty_struct, kref) == 0x0);
    assert!(core::mem::offset_of!(bindings::tty_struct, legacy_mutex) == 0x78);
    assert!(core::mem::offset_of!(bindings::tty_struct, link) == 0x1b8);
    assert!(core::mem::size_of::<bindings::mutex>() == 0x18);
    assert!(core::mem::offset_of!(bindings::kref, refcount) == 0);
    assert!(core::mem::offset_of!(bindings::refcount_t, refs) == 0);
    assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);
    assert!(core::mem::size_of::<bindings::refcount_t>() == 4);
    assert!(core::mem::align_of::<bindings::refcount_t>() == 4);
};

/// Upstream private `TTY_LOCK_SLAVE` enumerator from drivers/tty/tty.h.
///
/// The migration configuration compiles the only consumer away with lockdep;
/// the value is retained unconditionally because the upstream enum itself is
/// unconditional.
#[allow(dead_code)]
const TTY_LOCK_SLAVE: c_int = 1;

/// KASAN write checking for `atomic_fetch_add_relaxed()`. Upstream exposes
/// the extern only for the instrumentation modes that use compiler-generated
/// shadow-memory checks; every other configuration has the inline true result.
#[cfg(any(CONFIG_KASAN_GENERIC, CONFIG_KASAN_SW_TAGS))]
unsafe extern "C" {
    fn __kasan_check_write(
        p: *const kernel::ffi::c_void,
        size: kernel::ffi::c_uint,
    ) -> bool;
}

/// KCSAN compound atomic read-write checking. The access-type bits are
/// KCSAN_ACCESS_WRITE|KCSAN_ACCESS_COMPOUND|KCSAN_ACCESS_ATOMIC = 7.
#[cfg(all(CONFIG_KCSAN, not(CONFIG_KCSAN_IGNORE_ATOMICS)))]
unsafe extern "C" {
    fn __kcsan_check_access(
        ptr: *const kernel::ffi::c_void,
        size: usize,
        type_: kernel::ffi::c_int,
    );
}

/// x86-64 `WARN_ON_ONCE` used by DEBUG_ATOMIC alignment validation.
///
/// The upstream warning site is include/linux/instrumented.h:67 because the
/// check is expanded from that header. This module preserves the architecture
/// composition rather than replacing it with a printk or panic: UD2 plus a
/// relative-pointer `struct bug_entry` whose flags are
/// BUGFLAG_WARNING|BUGFLAG_ONCE|BUGFLAG_TAINT(TAINT_WARN) (0x0903).
/// Objtool's special-data, reachability, and instrumentation annotations are
/// metadata only; no object bytes are copied here.
#[cfg(CONFIG_DEBUG_ATOMIC)]
mod atomic_alignment_warn {
    /// With DEBUG_BUGVERBOSE_DETAILED, x86 carries the stringified condition.
    /// Otherwise the required format slot points at the empty string.
    #[cfg(all(CONFIG_BUG, CONFIG_DEBUG_BUGVERBOSE_DETAILED))]
    #[link_section = ".rodata.str1.1"]
    static CONDITION_STR: [u8; 24] = *b"(unsigned long)v & mask\0";

    /// Non-detailed verbose builds use an empty condition string in the same
    /// format slot.
    #[cfg(all(CONFIG_BUG, not(CONFIG_DEBUG_BUGVERBOSE_DETAILED)))]
    #[link_section = ".rodata.str1.1"]
    static CONDITION_STR: [u8; 1] = *b"\0";

    /// `__FILE__` at the upstream header expansion site.
    #[cfg(CONFIG_DEBUG_BUGVERBOSE)]
    #[link_section = ".rodata.str1.1"]
    static INSTRUMENTED_FILE: [u8; 29] = *b"include/linux/instrumented.h\0";

    /// instrumentation_begin(): a nop annotated as ANNOTYPE_INSTR_BEGIN (3).
    #[cfg(CONFIG_NOINSTR_VALIDATION)]
    #[inline(always)]
    unsafe fn instrumentation_begin() {
        unsafe {
            core::arch::asm!(
                "0: nop",
                ".pushsection .discard.annotate_insn,\"M\",@progbits,8",
                ".long 0b - ., 3",
                ".popsection",
                options(att_syntax, nostack, preserves_flags)
            );
        }
    }

    /// Without NOINSTR validation the upstream macro is empty.
    #[cfg(not(CONFIG_NOINSTR_VALIDATION))]
    #[inline(always)]
    unsafe fn instrumentation_begin() {}

    /// instrumentation_end(): a nop annotated as ANNOTYPE_INSTR_END (4).
    #[cfg(CONFIG_NOINSTR_VALIDATION)]
    #[inline(always)]
    unsafe fn instrumentation_end() {
        unsafe {
            core::arch::asm!(
                "0: nop",
                ".pushsection .discard.annotate_insn,\"M\",@progbits,8",
                ".long 0b - ., 4",
                ".popsection",
                options(att_syntax, nostack, preserves_flags)
            );
        }
    }

    /// Without NOINSTR validation the upstream macro is empty.
    #[cfg(not(CONFIG_NOINSTR_VALIDATION))]
    #[inline(always)]
    unsafe fn instrumentation_end() {}

    /// Verbose x86 bug entries carry format, file, line, and flags: 16 bytes.
    #[cfg(all(CONFIG_BUG, CONFIG_DEBUG_BUGVERBOSE))]
    #[inline(always)]
    pub(super) unsafe fn warn_once() {
        unsafe {
            core::arch::asm!(
                "1: ud2",
                ".pushsection __bug_table,\"aw\"",
                "912:",
                ".pushsection .discard.annotate_data,\"M\",@progbits,8",
                ".long 912b - ., 1",
                ".popsection",
                "2:",
                ".long 1b - .",
                ".long {format} - .",
                ".long {file} - .",
                ".word {line}",
                ".word {flags}",
                ".org 2b + {size}",
                ".popsection",
                ".pushsection .discard.annotate_insn,\"M\",@progbits,8",
                ".long 1b - ., 8",
                ".popsection",
                format = sym CONDITION_STR,
                file = sym INSTRUMENTED_FILE,
                line = const 67usize,
                flags = const 0x0903usize,
                size = const 16usize,
                options(att_syntax, nostack, preserves_flags)
            );
        }
    }

    /// Non-verbose x86 bug entries omit file and line: 12 bytes including
    /// structure tail padding.
    #[cfg(all(CONFIG_BUG, not(CONFIG_DEBUG_BUGVERBOSE)))]
    #[inline(always)]
    pub(super) unsafe fn warn_once() {
        unsafe {
            core::arch::asm!(
                "1: ud2",
                ".pushsection __bug_table,\"aw\"",
                "912:",
                ".pushsection .discard.annotate_data,\"M\",@progbits,8",
                ".long 912b - ., 1",
                ".popsection",
                "2:",
                ".long 1b - .",
                ".long {format} - .",
                ".word {flags}",
                ".org 2b + {size}",
                ".popsection",
                ".pushsection .discard.annotate_insn,\"M\",@progbits,8",
                ".long 1b - ., 8",
                ".popsection",
                format = sym CONDITION_STR,
                flags = const 0x0903usize,
                size = const 12usize,
                options(att_syntax, nostack, preserves_flags)
            );
        }
    }

    /// CONFIG_BUG=y warning emission with the exact instrumentation region.
    #[cfg(CONFIG_BUG)]
    #[inline(always)]
    pub(super) unsafe fn warn_misaligned() {
        unsafe {
            instrumentation_begin();
            warn_once();
            instrumentation_end();
        }
    }

    /// With CONFIG_BUG=n, WARN_ON_ONCE contributes only its pure condition.
    /// Since the condition is integer arithmetic on the already-computed
    /// address/mask, there is no output-side effect to reproduce here.
    #[cfg(not(CONFIG_BUG))]
    #[inline(always)]
    pub(super) unsafe fn warn_misaligned() {}
}

/// Upstream `kasan_check_write()` / `kcsan_check_atomic_read_write()` /
/// `instrument_atomic_check_alignment()` composition for atomic read-write
/// operations. In the migration configuration every constituent is compiled
/// out, so this inlines to nothing exactly as in the C object.
#[inline(always)]
unsafe fn instrument_atomic_read_write(v: *const kernel::ffi::c_void, size: usize) {
    // These parameter uses are semantically inert and disappear in every
    // configuration; they also keep the cfg-disabled compositions exact.
    let _ = (v, size);

    #[cfg(any(CONFIG_KASAN_GENERIC, CONFIG_KASAN_SW_TAGS))]
    // SAFETY: the caller supplies the atomic object's address and size exactly
    // as upstream instrument_atomic_read_write() does.
    unsafe {
        let _ = __kasan_check_write(v, size as kernel::ffi::c_uint);
    }

    #[cfg(all(CONFIG_KCSAN, not(CONFIG_KCSAN_IGNORE_ATOMICS)))]
    // SAFETY: as above; access type 7 is WRITE|COMPOUND|ATOMIC.
    unsafe {
        __kcsan_check_access(v, size, 7);
    }

    #[cfg(CONFIG_DEBUG_ATOMIC)]
    {
        let mask = size.wrapping_sub(1);
        #[cfg(CONFIG_DEBUG_ATOMIC_LARGEST_ALIGN)]
        let mask = {
            // x86-64's largest alignment container is 16 bytes here. For the
            // 4-byte atomic_t used below this bitwise-and is exactly a no-op;
            // retaining it preserves the upstream arithmetic.
            mask & 16usize.wrapping_sub(1)
        };
        if (v as usize) & mask != 0 {
            // SAFETY: this is the exact WARN_ON_ONCE path for the detected
            // misalignment; execution continues after the warning trap.
            unsafe { atomic_alignment_warn::warn_misaligned() };
        }
    }
}

/// The shared body of `__refcount_add(1, r, NULL)` in
/// include/linux/refcount.h.
///
/// The raw atomic operation is `atomic_fetch_add_relaxed`: a wrapping relaxed
/// fetch-add returning the previous value, preceded by upstream's atomic
/// instrumentation layer. The two saturation checks and their enum arguments
/// are upstream's exact `REFCOUNT_ADD_UAF` and `REFCOUNT_ADD_OVF` cases.
macro_rules! refcount_inc_body {
    ($r:expr) => {{
        // `raw_atomic_fetch_add_relaxed()` receives `&r->refs`, not the
        // enclosing refcount object. Preserve that nested field composition
        // explicitly even though the field is at offset zero.
        let refs = core::ptr::addr_of_mut!((*$r).refs);
        instrument_atomic_read_write(
            refs as *const kernel::ffi::c_void,
            core::mem::size_of::<bindings::atomic_t>(),
        );

        // `atomic_t` is a 32-bit atomic counter at offset zero on this target,
        // as asserted above. Atomics are interior-mutable by design, so a
        // shared atomic view is the correct type-punned access for the
        // relaxed fetch-add.
        let atomic = &*(refs as *const core::sync::atomic::AtomicI32);
        let old = atomic.fetch_add(1, core::sync::atomic::Ordering::Relaxed);

        if old == 0 {
            bindings::refcount_warn_saturate(
                $r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_UAF,
            );
        } else if old < 0 || old.wrapping_add(1) < 0 {
            bindings::refcount_warn_saturate(
                $r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_OVF,
            );
        }
    }};
}

/// Migration-config refcount body. The migration compiler outlines this
/// constant-folded code into a translation-unit-local helper named
/// `__refcount_add.constprop.0`; `inline(never)` preserves that genuine
/// object-interface shape while the implementation remains Rust source.
///
/// # Safety
///
/// `r` must be a valid writable refcount whose owning object is kept alive by
/// the caller, exactly as required by upstream `refcount_inc()`.
#[cfg(not(CONFIG_DEBUG_ATOMIC))]
#[inline(never)]
unsafe fn refcount_inc_exact(r: *mut bindings::refcount_t) {
    // SAFETY: the type layout and ownership contract are those documented on
    // the macro body and asserted at the top of this unit.
    unsafe { refcount_inc_body!(r) }
}

/// DEBUG_ATOMIC-enabled refcount body. The allyes C compiler keeps the
/// per-call-site inline expansion, which also preserves distinct warning
/// sites in the bug table; `inline(always)` reproduces that source-level
/// composition rather than funneling all warning sites through one helper.
///
/// # Safety
///
/// Same contract as the migration-config body above.
#[cfg(CONFIG_DEBUG_ATOMIC)]
#[inline(always)]
unsafe fn refcount_inc_exact(r: *mut bindings::refcount_t) {
    // SAFETY: the type layout and ownership contract are those documented on
    // the macro body and asserted at the top of this unit.
    unsafe { refcount_inc_body!(r) }
}

// Preserve the migration compiler's translation-unit-local symbol spelling as
// an alias to the genuine Rust helper above. `.set` creates no implementation
// bytes or machine-code payload; it is solely object-interface metadata.
#[cfg(not(CONFIG_DEBUG_ATOMIC))]
core::arch::global_asm!(
    ".set __refcount_add.constprop.0, {refcount_inc}",
    refcount_inc = sym refcount_inc_exact,
);

/// Upstream `kref_get()` static-inline composition.
///
/// # Safety
///
/// `kref` must be valid and the caller must already hold a stable reference
/// to the containing object.
#[inline(always)]
unsafe fn kref_get_inline(kref: *mut bindings::kref) {
    // SAFETY: the caller upholds the upstream valid-kref contract.
    unsafe { refcount_inc_exact(core::ptr::addr_of_mut!((*kref).refcount)) };
}

/// Upstream `tty_kref_get()` static-inline composition, including its null
/// guard. The return value is part of the upstream helper contract even
/// though this unit's callers discard it.
///
/// # Safety
///
/// If non-null, `tty` must be valid and the caller must hold sufficient
/// locks/counts to ensure that its existing reference cannot go away.
#[inline(always)]
unsafe fn tty_kref_get_inline(tty: *mut bindings::tty_struct) -> *mut bindings::tty_struct {
    // SAFETY: the null guard is upstream's own guard; the non-null path uses
    // the caller's stable-reference contract.
    unsafe {
        if !tty.is_null() {
            kref_get_inline(core::ptr::addr_of_mut!((*tty).kref));
        }
    }
    tty
}

/// Upstream `mutex_lock(lock)` with subclass zero.
///
/// # Safety
///
/// `lock` must be a valid initialized mutex and obey the upstream mutex
/// sleeping-context contract.
#[inline(always)]
unsafe fn mutex_lock_zero(lock: *mut bindings::mutex) {
    #[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
    // SAFETY: the caller upholds the upstream mutex contract.
    unsafe {
        bindings::mutex_lock_nested(lock, 0)
    };

    #[cfg(not(CONFIG_DEBUG_LOCK_ALLOC))]
    // SAFETY: the caller upholds the upstream mutex contract.
    unsafe {
        bindings::mutex_lock(lock)
    };
}

/// Upstream `mutex_lock_interruptible(lock)` with subclass zero.
///
/// # Safety
///
/// `lock` must be a valid initialized mutex and obey the upstream mutex
/// sleeping-context contract.
#[inline(always)]
unsafe fn mutex_lock_interruptible_zero(lock: *mut bindings::mutex) -> c_int {
    #[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
    // SAFETY: the caller upholds the upstream mutex contract.
    unsafe {
        return bindings::mutex_lock_interruptible_nested(lock, 0);
    }

    #[cfg(not(CONFIG_DEBUG_LOCK_ALLOC))]
    // SAFETY: the caller upholds the upstream mutex contract.
    unsafe {
        bindings::mutex_lock_interruptible(lock)
    }
}

/// Get the big TTY mutex.
///
/// # Safety
///
/// Upstream contract: `tty` must be valid. As in upstream, a null argument
/// skips only the kref increment inside `tty_kref_get()`; forming the mutex
/// address remains the caller's responsibility.
#[export]
pub unsafe extern "C" fn tty_lock(tty: *mut bindings::tty_struct) {
    // SAFETY: the caller upholds the upstream valid-tty and locking contract.
    unsafe {
        tty_kref_get_inline(tty);
        mutex_lock_zero(core::ptr::addr_of_mut!((*tty).legacy_mutex));
    }
}
kernel::export_c_symbol!(tty_lock);

// `EXPORT_SYMBOL` upstream also emits `__ADDRESSABLE(tty_lock)`: a compiler-
// visible function reference in a discard section so LTO cannot treat the
// exported entry point as unreferenced merely because the export record is
// assembly metadata. This is the same retention mechanism, not code.
#[used(compiler)]
#[link_section = ".discard.addressable"]
static mut ADDRESSABLE_TTY_LOCK: unsafe extern "C" fn(*mut bindings::tty_struct) = tty_lock;

/// Get the big TTY mutex, interruptibly.
///
/// # Safety
///
/// Upstream contract: `tty` must be valid. If locking is interrupted, this
/// function drops the reference acquired by its inline `tty_kref_get()` half.
#[export]
pub unsafe extern "C" fn tty_lock_interruptible(tty: *mut bindings::tty_struct) -> c_int {
    // SAFETY: the caller upholds the upstream valid-tty and locking contract.
    unsafe {
        tty_kref_get_inline(tty);
        let ret = mutex_lock_interruptible_zero(core::ptr::addr_of_mut!((*tty).legacy_mutex));
        if ret != 0 {
            bindings::tty_kref_put(tty);
        }
        ret
    }
}

/// Drop the big TTY mutex.
///
/// # Safety
///
/// Upstream contract: `tty` must be valid and its legacy mutex must be held
/// by the current task.
#[export]
pub unsafe extern "C" fn tty_unlock(tty: *mut bindings::tty_struct) {
    // SAFETY: the caller upholds the upstream valid-tty and held-lock contract.
    unsafe {
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*tty).legacy_mutex));
        bindings::tty_kref_put(tty);
    }
}
kernel::export_c_symbol!(tty_unlock);

// Same upstream `__ADDRESSABLE` retention mechanism for tty_unlock.
#[used(compiler)]
#[link_section = ".discard.addressable"]
static mut ADDRESSABLE_TTY_UNLOCK: unsafe extern "C" fn(*mut bindings::tty_struct) = tty_unlock;

/// Lock a slave TTY when it is not the peer link itself.
///
/// # Safety
///
/// Upstream contract: if non-null, `tty` must be valid. Null is explicitly
/// ignored by the upstream short-circuit guard.
#[export]
pub unsafe extern "C" fn tty_lock_slave(tty: *mut bindings::tty_struct) {
    // SAFETY: the `&&` preserves upstream's short-circuit order exactly: the
    // link field is read only after null has been excluded.
    unsafe {
        if !tty.is_null() && tty != (*tty).link {
            tty_lock(tty);
        }
    }
}

/// Unlock a slave TTY when it is not the peer link itself.
///
/// # Safety
///
/// Upstream contract: if non-null, `tty` must be valid. Null is explicitly
/// ignored by the upstream short-circuit guard.
#[export]
pub unsafe extern "C" fn tty_unlock_slave(tty: *mut bindings::tty_struct) {
    // SAFETY: the `&&` preserves upstream's short-circuit order exactly: the
    // link field is read only after null has been excluded.
    unsafe {
        if !tty.is_null() && tty != (*tty).link {
            tty_unlock(tty);
        }
    }
}

/// Mark the legacy mutex as belonging to the slave lock subclass.
///
/// # Safety
///
/// Upstream contract: `tty` must be valid when lockdep is enabled. In the
/// migration configuration the upstream macro expansion is a no-op and does
/// not evaluate the mutex address.
#[export]
pub unsafe extern "C" fn tty_set_lock_subclass(tty: *mut bindings::tty_struct) {
    #[cfg(CONFIG_LOCKDEP)]
    // SAFETY: the caller upholds the upstream valid-tty contract. The field
    // reads are exactly those of lockdep_set_subclass(): preserve the current
    // name, key, wait types, and lock type while replacing only the subclass.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*tty).legacy_mutex);
        let dep_map = core::ptr::addr_of_mut!((*lock).dep_map);
        bindings::lockdep_init_map_type(
            dep_map,
            (*dep_map).name,
            (*dep_map).key,
            TTY_LOCK_SLAVE,
            (*dep_map).wait_type_inner,
            (*dep_map).wait_type_outer,
            (*dep_map).lock_type,
        );
    }

    #[cfg(not(CONFIG_LOCKDEP))]
    let _ = tty;
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(tty_mutex_rust)]
mod tests {
    use super::*;

    /// Migration-config fixture initializer. A zeroed `tty_struct` is not a
    /// generally valid tty, but this fixture initializes every field the unit
    /// under test can reach before use: a positive kref and a properly
    /// initialized legacy mutex. `link` is explicitly controlled per test.
    /// Most importantly, each test leaves the kref at one so `tty_kref_put()`
    /// never reaches the real tty destructor for this stack object.
    fn init_fixture(tty: &mut bindings::tty_struct) {
        tty.kref.refcount.refs.counter = 1;
        // SAFETY: `legacy_mutex` is valid writable storage in the fixture and
        // is initialized before any lock operation. In the migration config
        // mutex_init() composes to the extern mutex_init_generic() edge.
        unsafe {
            bindings::mutex_init_generic(core::ptr::addr_of_mut!(tty.legacy_mutex));
        }
    }

    /// Read the fixture kref without tearing.
    fn kref_count(tty: *const bindings::tty_struct) -> c_int {
        // SAFETY: tests pass a live fixture pointer; atomic_t counter is a
        // single aligned 32-bit word at nested offset zero.
        unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tty).kref.refcount.refs.counter)) }
    }

    /// Mutex ownership storage is zero when unlocked and nonzero when owned,
    /// including any upstream low flag bits.
    fn legacy_is_locked(tty: *const bindings::tty_struct) -> bool {
        // SAFETY: tests pass a live fixture pointer whose legacy mutex was
        // initialized before use.
        unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!(
                (*tty).legacy_mutex.owner.counter
            )) != 0
        }
    }

    #[test]
    fn lock_and_unlock_pair_reference_and_mutex_exactly() {
        let mut tty = bindings::tty_struct::default();
        init_fixture(&mut tty);
        let ptr = core::ptr::addr_of_mut!(tty);

        // SAFETY: the fixture is live, has a positive reference, and has an
        // initialized legacy mutex; unlock is paired with the successful lock.
        unsafe {
            tty_lock(ptr);
            assert_eq!(kref_count(ptr), 2);
            assert!(legacy_is_locked(ptr));

            tty_unlock(ptr);
            assert_eq!(kref_count(ptr), 1);
            assert!(!legacy_is_locked(ptr));
        }
    }

    #[test]
    fn interruptible_success_retains_reference_until_unlock() {
        let mut tty = bindings::tty_struct::default();
        init_fixture(&mut tty);
        let ptr = core::ptr::addr_of_mut!(tty);

        // SAFETY: the fixture is live, has a positive reference, and has an
        // initialized legacy mutex; the KUnit thread is not sent a test
        // signal, so the uncontended acquisition is deterministic.
        unsafe {
            assert_eq!(tty_lock_interruptible(ptr), 0);
            assert_eq!(kref_count(ptr), 2);
            assert!(legacy_is_locked(ptr));

            tty_unlock(ptr);
            assert_eq!(kref_count(ptr), 1);
            assert!(!legacy_is_locked(ptr));
        }
    }

    #[test]
    fn slave_helpers_skip_null_and_self_linked_tty() {
        let mut tty = bindings::tty_struct::default();
        init_fixture(&mut tty);
        let ptr = core::ptr::addr_of_mut!(tty);
        // SAFETY: write the self link through the live fixture pointer.
        unsafe { (*ptr).link = ptr };

        // SAFETY: null is explicitly permitted by both slave helpers. For the
        // self-linked fixture, no lock or reference operation may occur.
        unsafe {
            tty_lock_slave(core::ptr::null_mut());
            tty_unlock_slave(core::ptr::null_mut());

            tty_lock_slave(ptr);
            assert_eq!(kref_count(ptr), 1);
            assert!(!legacy_is_locked(ptr));

            tty_unlock_slave(ptr);
            assert_eq!(kref_count(ptr), 1);
            assert!(!legacy_is_locked(ptr));
        }
    }

    #[test]
    fn slave_helpers_operate_when_peer_differs() {
        let mut tty = bindings::tty_struct::default();
        init_fixture(&mut tty);
        let mut peer = bindings::tty_struct::default();
        init_fixture(&mut peer);
        let ptr = core::ptr::addr_of_mut!(tty);
        // SAFETY: write the peer link through the live fixture pointer.
        unsafe { (*ptr).link = core::ptr::addr_of_mut!(peer) };

        // SAFETY: both fixtures are live and initialized. The slave differs
        // from its link, so lock and unlock must each be forwarded exactly
        // once and must preserve the fixture reference at completion.
        unsafe {
            tty_lock_slave(ptr);
            assert_eq!(kref_count(ptr), 2);
            assert!(legacy_is_locked(ptr));

            tty_unlock_slave(ptr);
            assert_eq!(kref_count(ptr), 1);
            assert!(!legacy_is_locked(ptr));
        }
    }

    #[test]
    fn set_lock_subclass_preserves_lock_and_reference_state() {
        let mut tty = bindings::tty_struct::default();
        init_fixture(&mut tty);
        let ptr = core::ptr::addr_of_mut!(tty);

        // SAFETY: the fixture is live. Migration-config lockdep is disabled,
        // making this an exact no-op; even in the lockdep-enabled upstream
        // composition it changes dep-map metadata only, never ownership or
        // refcount state.
        unsafe {
            tty_set_lock_subclass(ptr);
            assert_eq!(kref_count(ptr), 1);
            assert!(!legacy_is_locked(ptr));
        }
    }
}
