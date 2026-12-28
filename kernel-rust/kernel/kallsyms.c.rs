// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 `kernel/kallsyms.c` — exact source-level
//! transcription. No C fallback implementation and no C export shim.
//!
//! The kallsyms tables are produced by `scripts/kallsyms` after vmlinux linking.
//! Exactly as upstream's `kallsyms_internal.h`, they are therefore extern
//! interface edges here, not embedded or reconstructed data. Likewise `_stext`,
//! `_etext`, `_sinittext`, `_einittext`, and `_end` are linker-script boundary
//! symbols.
//!
//! Configuration structure is preserved rather than flattened. In the migration
//! validation configuration `CONFIG_KALLSYMS=y`, `CONFIG_KALLSYMS_ALL` is off,
//! `CONFIG_PROC_FS` is off, `CONFIG_BPF_SYSCALL` is off, `CONFIG_BPF_JIT` is
//! off, `CONFIG_FUNCTION_TRACER`/`CONFIG_DYNAMIC_FTRACE` are off,
//! `CONFIG_STACKTRACE_BUILD_ID` is off, `CONFIG_KGDB_KDB` is off,
//! `CONFIG_PREEMPTION=y`, and `CONFIG_PREEMPT_DYNAMIC`/`CONFIG_PREEMPT_RCU` are
//! off. Consequently the proc/seq iterator implementation is present in the
//! translation unit exactly as in C but has no live reference chain after the
//! upstream `proc_create` null-inline is folded; LLVM may discard those local
//! symbols in the same way GCC does. The RCU read-side guard is the migration
//! configuration's real preempt-count composition (`incq/decq` on the x86 `%gs`
//! per-cpu counter and a conditional `preempt_schedule_thunk` call), not a
//! Rust lock substitute.
//!
//! One object-verified compiler canonicalization is retained and documented at
//! its use site: upstream writes the closing bracket in `__sprint_symbol` with
//! `sprintf(buffer + len, "]")`; the validated C compiler emits `strcpy` for
//! that fixed one-character string. The Rust translation performs the same
//! explicit one-byte string copy operation so the extern interface and generated
//! behavior match the oracle exactly.

use core::mem::MaybeUninit;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_uchar, c_void};
use kernel::prelude::*;

const KSYM_NAME_LEN: usize = 512;
const MODULE_NAME_LEN: usize = 56;
const ESRCH: c_int = 3;
const ENOMEM: c_int = 12;
#[cfg(any(
    not(all(CONFIG_MODULES, CONFIG_KALLSYMS)),
    not(CONFIG_BPF_JIT),
    not(CONFIG_KPROBES)
))]
const ERANGE: c_int = 34;
const E2BIG: c_int = 7;

// Upstream `include/linux/kallsyms_internal.h` declarations. Every object is
// emitted into the final vmlinux by the post-link kallsyms generator; the
// extern declaration names the first element of each generated array.
unsafe extern "C" {
    static kallsyms_offsets: c_int;
    static kallsyms_names: u8;
    static kallsyms_num_syms: c_uint;
    static kallsyms_token_table: c_char;
    static kallsyms_token_index: u16;
    static kallsyms_markers: c_uint;
    static kallsyms_seqs_of_names: u8;

    // Linker-script section boundaries from asm-generic/sections.h.
    static _stext: c_char;
    static _etext: c_char;
    static _sinittext: c_char;
    static _einittext: c_char;
    static _end: c_char;
    static __init_begin: c_char;
    static __init_end: c_char;

    // `_ctype` is used through the generated bindings in the proc seq-display path.
}

#[cfg(CONFIG_PREEMPT_RCU)]
unsafe extern "C" {
    fn __rcu_read_lock();
    fn __rcu_read_unlock();
}

#[cfg(CONFIG_DEBUG_ATOMIC_SLEEP)]
unsafe extern "C" {
    fn __might_resched(file: *const c_char, line: c_int, offsets: c_uint);
}

#[cfg(any(not(CONFIG_PREEMPTION), CONFIG_PREEMPT_DYNAMIC))]
unsafe extern "C" {
    fn __cond_resched() -> c_int;
}

#[cfg(all(CONFIG_PREEMPT_DYNAMIC, not(CONFIG_HAVE_PREEMPT_DYNAMIC_CALL)))]
unsafe extern "C" {
    fn dynamic_cond_resched() -> c_int;
}

#[cfg(CONFIG_BPF_JIT)]
unsafe extern "C" {
    fn bpf_address_lookup(
        addr: c_ulong,
        size: *mut c_ulong,
        off: *mut c_ulong,
        sym: *mut c_char,
    ) -> c_int;
    fn bpf_get_kallsym(
        symnum: c_uint,
        value: *mut c_ulong,
        type_: *mut c_char,
        sym: *mut c_char,
    ) -> c_int;
}

#[cfg(all(CONFIG_FUNCTION_TRACER, CONFIG_MODULES, CONFIG_DYNAMIC_FTRACE))]
unsafe extern "C" {
    fn ftrace_mod_address_lookup(
        addr: c_ulong,
        size: *mut c_ulong,
        off: *mut c_ulong,
        modname: *mut *mut c_char,
        modbuildid: *mut *const c_uchar,
        sym: *mut c_char,
    ) -> c_int;
}

#[cfg(all(CONFIG_FUNCTION_TRACER, CONFIG_DYNAMIC_FTRACE))]
unsafe extern "C" {
    fn ftrace_mod_get_kallsym(
        symnum: c_uint,
        value: *mut c_ulong,
        type_: *mut c_char,
        name: *mut c_char,
        module_name: *mut c_char,
        exported: *mut c_int,
    ) -> c_int;
}

#[cfg(CONFIG_KPROBES)]
unsafe extern "C" {
    fn kprobe_get_kallsym(
        symnum: c_uint,
        value: *mut c_ulong,
        type_: *mut c_char,
        sym: *mut c_char,
    ) -> c_int;
}

#[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
unsafe extern "C" {
    fn lock_acquire(
        lock: *mut c_void,
        subclass: c_uint,
        trylock: c_int,
        read: c_int,
        check: c_int,
        nest_lock: *mut c_void,
        ip: c_ulong,
    );
    fn lock_release(lock: *mut c_void, ip: c_ulong);
}

#[cfg(CONFIG_PROVE_RCU)]
unsafe extern "C" {
    fn lockdep_rcu_suspicious(file: *const c_char, line: c_int, s: *const c_char);
}

#[cfg(all(CONFIG_PROVE_RCU, CONFIG_DEBUG_LOCK_ALLOC))]
unsafe extern "C" {
    fn debug_lockdep_rcu_enabled() -> c_int;
}

/// Compiler barrier used by the non-PREEMPT_RCU preempt-count compositions.
#[cfg(not(CONFIG_PREEMPT_RCU))]
#[inline(always)]
unsafe fn barrier() {
    // SAFETY: an empty volatile inline-asm sequence is the upstream compiler
    // barrier boundary; it has no machine output or input requirements.
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// x86 `_THIS_IP_` composition used by lockdep acquisition/release.
#[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
#[inline(always)]
unsafe fn this_ip() -> c_ulong {
    let ip: c_ulong;
    // SAFETY: reads the current instruction address exactly like the x86
    // `_THIS_IP_` macro; no memory or privileged state is touched.
    unsafe {
        core::arch::asm!(
            "lea 0(%rip), {out}",
            out = out(reg) ip,
            options(att_syntax, nostack, preserves_flags),
        );
    }
    ip
}

#[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
#[inline(always)]
unsafe fn rcu_lock_acquire_inline() {
    // SAFETY: `rcu_lock_map` is the upstream global lockdep map and the
    // argument tuple is exactly rcu_lock_acquire(&rcu_lock_map).
    unsafe {
        lock_acquire(
            (&raw const bindings::rcu_lock_map).cast::<c_void>() as *mut c_void,
            0,
            0,
            2,
            0,
            core::ptr::null_mut(),
            this_ip(),
        );
    }
}

#[cfg(not(CONFIG_DEBUG_LOCK_ALLOC))]
#[inline(always)]
fn rcu_lock_acquire_inline() {}

#[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
#[inline(always)]
unsafe fn rcu_lock_release_inline() {
    // SAFETY: same global lockdep-map contract as acquisition.
    unsafe {
        lock_release(
            (&raw const bindings::rcu_lock_map).cast::<c_void>() as *mut c_void,
            this_ip(),
        );
    }
}

#[cfg(not(CONFIG_DEBUG_LOCK_ALLOC))]
#[inline(always)]
fn rcu_lock_release_inline() {}

#[cfg(CONFIG_PROVE_RCU)]
#[link_section = ".data..unlikely"]
static RCU_READ_LOCK_WARNED: FFICell<bool> = FFICell::new(false);

#[cfg(CONFIG_PROVE_RCU)]
#[link_section = ".data..unlikely"]
static RCU_READ_UNLOCK_WARNED: FFICell<bool> = FFICell::new(false);

#[cfg(all(CONFIG_PROVE_RCU, CONFIG_DEBUG_LOCK_ALLOC))]
#[inline(always)]
unsafe fn debug_lockdep_rcu_enabled_inline() -> c_int {
    // SAFETY: upstream lockdep extern predicate.
    unsafe { debug_lockdep_rcu_enabled() }
}

#[cfg(all(CONFIG_PROVE_RCU, not(CONFIG_DEBUG_LOCK_ALLOC)))]
#[inline(always)]
fn debug_lockdep_rcu_enabled_inline() -> c_int {
    0
}

#[cfg(CONFIG_PROVE_RCU)]
#[inline(always)]
unsafe fn rcu_is_watching_inline() -> bool {
    #[cfg(CONFIG_TINY_RCU)]
    {
        true
    }
    #[cfg(not(CONFIG_TINY_RCU))]
    {
        // SAFETY: upstream tree-RCU extern predicate.
        unsafe { bindings::rcu_is_watching() }
    }
}

/// Upstream `RCU_LOCKDEP_WARN(!rcu_is_watching(), ...)` expansion.
#[cfg(CONFIG_PROVE_RCU)]
#[inline(always)]
unsafe fn rcu_lockdep_warn_not_watching(
    warned: *mut bool,
    line: c_int,
    message: *const c_char,
) {
    // SAFETY: `warned` is one of the two static once bytes above. The double
    // debug_lockdep_rcu_enabled check is intentional and upstream-exact.
    unsafe {
        if debug_lockdep_rcu_enabled_inline() != 0
            && !rcu_is_watching_inline()
            && debug_lockdep_rcu_enabled_inline() != 0
            && !*warned
        {
            *warned = true;
            lockdep_rcu_suspicious(
                c"include/linux/rcupdate.h".as_ptr().cast::<c_char>(),
                line,
                message,
            );
        }
    }
}

#[cfg(not(CONFIG_PROVE_RCU))]
#[inline(always)]
fn rcu_lockdep_warn_not_watching(
    _warned: *mut bool,
    _line: c_int,
    _message: *const c_char,
) {
}

/// Non-PREEMPT_RCU `__rcu_read_lock()`: preempt disable.
#[cfg(not(CONFIG_PREEMPT_RCU))]
#[inline(always)]
unsafe fn rcu_read_lock_core() {
    // SAFETY: exact x86 preempt-count operation used by the upstream inlined
    // RCU read-lock. Without PREEMPT_COUNT the upstream primitive is only a
    // compiler barrier.
    unsafe {
        #[cfg(all(CONFIG_PREEMPT_COUNT, CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS))]
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack)
        );
        #[cfg(all(CONFIG_PREEMPT_COUNT, not(CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS)))]
        core::arch::asm!(
            "incl %gs:__preempt_count(%rip)",
            options(att_syntax, nostack)
        );
        barrier();
    }
}

/// PREEMPT_RCU `__rcu_read_lock()`: real extern entry point.
#[cfg(CONFIG_PREEMPT_RCU)]
#[inline(always)]
unsafe fn rcu_read_lock_core() {
    // SAFETY: upstream preemptible-RCU extern entry point.
    unsafe {
        __rcu_read_lock();
    }
}

#[cfg(all(
    not(CONFIG_PREEMPT_RCU),
    CONFIG_RCU_STRICT_GRACE_PERIOD,
    not(CONFIG_TINY_RCU)
))]
#[inline(always)]
unsafe fn rcu_read_unlock_strict_inline() {
    // SAFETY: upstream strict-grace-period extern hook.
    unsafe {
        bindings::rcu_read_unlock_strict();
    }
}

#[cfg(all(
    not(CONFIG_PREEMPT_RCU),
    any(not(CONFIG_RCU_STRICT_GRACE_PERIOD), CONFIG_TINY_RCU)
))]
#[inline(always)]
fn rcu_read_unlock_strict_inline() {}

/// Non-PREEMPT_RCU `__rcu_read_unlock()`: optional strict hook plus preempt
/// enable. Keeping the flags-dependent branch inside one asm statement tests
/// the decrement's flags exactly as the C inline assembly does.
#[cfg(not(CONFIG_PREEMPT_RCU))]
#[inline(always)]
unsafe fn rcu_read_unlock_core() {
    // SAFETY: same CPU-local counter contract as the lock side. The exact
    // reschedule target is selected by PREEMPTION/PREEMPT_DYNAMIC as upstream.
    unsafe {
        rcu_read_unlock_strict_inline();
        barrier();
        #[cfg(CONFIG_PREEMPT_COUNT)]
        {
            #[cfg(all(
                CONFIG_PREEMPTION,
                CONFIG_PREEMPT_DYNAMIC,
                CONFIG_HAVE_PREEMPT_DYNAMIC_CALL,
                CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS
            ))]
            core::arch::asm!(
                "decq %gs:__preempt_count(%rip)",
                "jne 1f",
                "call __SCT__preempt_schedule",
                "1:",
                options(att_syntax, nostack),
                clobber_abi("C"),
            );
            #[cfg(all(
                CONFIG_PREEMPTION,
                CONFIG_PREEMPT_DYNAMIC,
                CONFIG_HAVE_PREEMPT_DYNAMIC_CALL,
                not(CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS)
            ))]
            core::arch::asm!(
                "decl %gs:__preempt_count(%rip)",
                "jne 1f",
                "call __SCT__preempt_schedule",
                "1:",
                options(att_syntax, nostack),
                clobber_abi("C"),
            );
            #[cfg(all(
                CONFIG_PREEMPTION,
                not(CONFIG_PREEMPT_DYNAMIC),
                CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS
            ))]
            core::arch::asm!(
                "decq %gs:__preempt_count(%rip)",
                "jne 1f",
                "call preempt_schedule_thunk",
                "1:",
                options(att_syntax, nostack),
                clobber_abi("C"),
            );
            #[cfg(all(
                CONFIG_PREEMPTION,
                not(CONFIG_PREEMPT_DYNAMIC),
                not(CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS)
            ))]
            core::arch::asm!(
                "decl %gs:__preempt_count(%rip)",
                "jne 1f",
                "call preempt_schedule_thunk",
                "1:",
                options(att_syntax, nostack),
                clobber_abi("C"),
            );
            #[cfg(all(not(CONFIG_PREEMPTION), CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS))]
            core::arch::asm!(
                "decq %gs:__preempt_count(%rip)",
                options(att_syntax, nostack)
            );
            #[cfg(all(not(CONFIG_PREEMPTION), not(CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS)))]
            core::arch::asm!(
                "decl %gs:__preempt_count(%rip)",
                options(att_syntax, nostack)
            );
        }
    }
}

/// PREEMPT_RCU `__rcu_read_unlock()`: real extern entry point.
#[cfg(CONFIG_PREEMPT_RCU)]
#[inline(always)]
unsafe fn rcu_read_unlock_core() {
    // SAFETY: upstream preemptible-RCU extern entry point.
    unsafe {
        __rcu_read_unlock();
    }
}

/// Upstream `rcu_read_lock()`, including its configuration-selected lockdep
/// acquisition and illegal-idle warning chain.
#[inline(always)]
unsafe fn rcu_read_lock() {
    // SAFETY: the core operation and lockdep operations use the exact upstream
    // ordering: core lock, sparse-no-op acquire annotation, lockdep acquire,
    // then RCU_LOCKDEP_WARN.
    unsafe {
        rcu_read_lock_core();
        rcu_lock_acquire_inline();
        #[cfg(CONFIG_PROVE_RCU)]
        rcu_lockdep_warn_not_watching(
            RCU_READ_LOCK_WARNED.get(),
            850,
            c"rcu_read_lock() used illegally while idle"
                .as_ptr()
                .cast::<c_char>(),
        );
        #[cfg(not(CONFIG_PROVE_RCU))]
        rcu_lockdep_warn_not_watching(
            core::ptr::null_mut(),
            850,
            core::ptr::null(),
        );
    }
}

/// Upstream `rcu_read_unlock()`, including warning, lockdep release, and the
/// configuration-selected core unlock in exact order.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    // SAFETY: exact upstream ordering: warn, lockdep release, sparse-no-op
    // release annotation, then core unlock.
    unsafe {
        #[cfg(CONFIG_PROVE_RCU)]
        rcu_lockdep_warn_not_watching(
            RCU_READ_UNLOCK_WARNED.get(),
            878,
            c"rcu_read_unlock() used illegally while idle"
                .as_ptr()
                .cast::<c_char>(),
        );
        #[cfg(not(CONFIG_PROVE_RCU))]
        rcu_lockdep_warn_not_watching(
            core::ptr::null_mut(),
            878,
            core::ptr::null(),
        );
        rcu_lock_release_inline();
        rcu_read_unlock_core();
    }
}

/// RAII encoding of upstream `guard(rcu)()` in `__sprint_symbol`.
struct RcuReadGuard;

impl RcuReadGuard {
    #[inline(always)]
    unsafe fn enter() -> Self {
        // SAFETY: entering the guard performs the matching upstream read-lock.
        unsafe {
            rcu_read_lock();
        }
        Self
    }
}

impl Drop for RcuReadGuard {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: this guard is only created by `enter`, so there is exactly
        // one matching RCU unlock for each successful lock acquisition.
        unsafe {
            rcu_read_unlock();
        }
    }
}

#[cfg(CONFIG_DEBUG_ATOMIC_SLEEP)]
#[inline(always)]
fn might_resched(file: *const c_char, line: c_int, offsets: c_uint) {
    // SAFETY: extern kernel annotation interface; string/line describe the
    // upstream call site.
    unsafe {
        __might_resched(file, line, offsets);
    }
}

#[cfg(not(CONFIG_DEBUG_ATOMIC_SLEEP))]
#[inline(always)]
fn might_resched(_file: *const c_char, _line: c_int, _offsets: c_uint) {}

#[cfg(all(CONFIG_PREEMPTION, not(CONFIG_PREEMPT_DYNAMIC)))]
#[inline(always)]
fn cond_resched_value() -> c_int {
    0
}

#[cfg(all(CONFIG_PREEMPT_DYNAMIC, CONFIG_HAVE_PREEMPT_DYNAMIC_CALL))]
#[inline(always)]
unsafe fn cond_resched_value() -> c_int {
    let ret: u64;
    // SAFETY: x86 static-call trampoline ABI. This is the exact direct call
    // site emitted for `static_call_mod(cond_resched)()`; the trampoline owns
    // patching and target selection.
    unsafe {
        core::arch::asm!(
            "call __SCT__cond_resched",
            out("rax") ret,
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
    ret as c_int
}

#[cfg(all(CONFIG_PREEMPT_DYNAMIC, not(CONFIG_HAVE_PREEMPT_DYNAMIC_CALL)))]
#[inline(always)]
unsafe fn cond_resched_value() -> c_int {
    // SAFETY: upstream dynamic-preemption extern composition.
    unsafe { dynamic_cond_resched() }
}

#[cfg(not(CONFIG_PREEMPTION))]
#[inline(always)]
unsafe fn cond_resched_value() -> c_int {
    // SAFETY: upstream non-preemptible-kernel extern composition.
    unsafe { __cond_resched() }
}

/// Upstream `cond_resched()`: debug atomic-sleep annotation plus the
/// configuration-selected `_cond_resched()` implementation. In the migration
/// configuration both sides fold to no machine code.
#[inline(always)]
unsafe fn cond_resched(file: *const c_char, line: c_int) {
    might_resched(file, line, 0);
    #[cfg(any(not(CONFIG_PREEMPTION), CONFIG_PREEMPT_DYNAMIC))]
    {
        // SAFETY: only these configurations have an extern/indirect resched
        // call boundary.
        unsafe {
            cond_resched_value();
        }
    }
    #[cfg(all(CONFIG_PREEMPTION, not(CONFIG_PREEMPT_DYNAMIC)))]
    {
        cond_resched_value();
    }
}

// `static_call_mod(cond_resched)` carries an `__ADDRESSABLE` reference to the
// static-call key in configurations using the x86 call trampoline.
#[cfg(all(CONFIG_PREEMPT_DYNAMIC, CONFIG_HAVE_PREEMPT_DYNAMIC_CALL))]
core::arch::global_asm!(
    ".pushsection .discard.addressable,\"a\",@progbits",
    ".quad __SCK__cond_resched",
    ".popsection",
);

#[cfg(all(
    not(CONFIG_PREEMPT_RCU),
    CONFIG_PREEMPT_COUNT,
    CONFIG_PREEMPTION,
    CONFIG_PREEMPT_DYNAMIC,
    CONFIG_HAVE_PREEMPT_DYNAMIC_CALL
))]
core::arch::global_asm!(
    ".pushsection .discard.addressable,\"a\",@progbits",
    ".quad __SCK__preempt_schedule",
    ".popsection",
);

#[inline(always)]
unsafe fn names_ptr() -> *const u8 {
    // Taking the raw address of the linker-generated array head is a safe
    // address-of operation; all indexed dereferences remain unsafe.
    &raw const kallsyms_names
}

#[inline(always)]
unsafe fn offsets_ptr() -> *const c_int {
    // Raw address-of only; indexed dereferences remain unsafe.
    &raw const kallsyms_offsets
}

#[inline(always)]
unsafe fn token_table_ptr() -> *const c_char {
    // Raw address-of only; indexed dereferences remain unsafe.
    &raw const kallsyms_token_table
}

#[inline(always)]
unsafe fn token_index_ptr() -> *const u16 {
    // Raw address-of only; indexed dereferences remain unsafe.
    &raw const kallsyms_token_index
}

#[inline(always)]
unsafe fn markers_ptr() -> *const c_uint {
    // Raw address-of only; indexed dereferences remain unsafe.
    &raw const kallsyms_markers
}

#[inline(always)]
unsafe fn seqs_of_names_ptr() -> *const u8 {
    // Raw address-of only; indexed dereferences remain unsafe.
    &raw const kallsyms_seqs_of_names
}

#[inline(always)]
unsafe fn num_syms() -> c_uint {
    // SAFETY: the linker-generated object is immutable after vmlinux final
    // linking.
    unsafe { kallsyms_num_syms }
}

/// Expand a compressed symbol into `result`, truncating at `maxlen`, and
/// return the compressed-stream offset of the following symbol.
#[inline(never)]
unsafe fn kallsyms_expand_symbol_impl(
    mut off: c_uint,
    mut result: *mut c_char,
    mut maxlen: usize,
) -> c_uint {
    // SAFETY: `off` is a valid compressed-stream offset produced by the
    // upstream table structure, and callers provide at least `maxlen` writable
    // bytes at `result`. The byte-walking logic below follows the compressed
    // lengths exactly and never advances outside a well-formed stream.
    unsafe {
        let mut len: c_int;
        let mut skipped_first: c_int = 0;
        let mut data = names_ptr().add(off as usize);

        len = c_int::from(*data);
        data = data.add(1);
        off = off.wrapping_add(1);

        if (len & 0x80) != 0 {
            len = (len & 0x7f) | (c_int::from(*data) << 7);
            data = data.add(1);
            off = off.wrapping_add(1);
        }

        off = off.wrapping_add(len as c_uint);

        'tail: {
            while len != 0 {
                let mut tptr = token_table_ptr()
                    .add(usize::from(*token_index_ptr().add(usize::from(*data))));
                data = data.add(1);
                len = len.wrapping_sub(1);

                while *tptr != 0 {
                    if skipped_first != 0 {
                        if maxlen <= 1 {
                            break 'tail;
                        }
                        *result = *tptr;
                        result = result.add(1);
                        maxlen = maxlen.wrapping_sub(1);
                    } else {
                        skipped_first = 1;
                    }
                    tptr = tptr.add(1);
                }
            }
        }

        if maxlen != 0 {
            *result = 0;
        }

        off
    }
}

/// Get the type character encoded as the first token of a compressed symbol.
#[inline(always)]
unsafe fn kallsyms_get_symbol_type(mut off: c_uint) -> c_char {
    // SAFETY: same compressed-stream validity contract as expansion.
    unsafe {
        if (*names_ptr().add(off as usize) & 0x80) != 0 {
            off = off.wrapping_add(1);
        }
        let code = usize::from(*names_ptr().add(off.wrapping_add(1) as usize));
        let token = usize::from(*token_index_ptr().add(code));
        *token_table_ptr().add(token)
    }
}

/// Find the compressed-stream offset for ordinal `pos`.
#[inline(never)]
unsafe fn get_symbol_offset_impl(pos: c_ulong) -> c_uint {
    // SAFETY: valid ordinals are bounded by the generated symbol count. The
    // 256-entry marker table and compressed lengths define all pointer steps.
    unsafe {
        let mut name = names_ptr().add(*markers_ptr().add((pos >> 8) as usize) as usize);
        let mut i: c_int = 0;
        while (i as c_ulong) < (pos & 0xff) {
            let mut len = c_int::from(*name);
            if (len & 0x80) != 0 {
                len = ((len & 0x7f) | (c_int::from(*name.add(1)) << 7)).wrapping_add(1);
            }
            name = name.add((len as usize).wrapping_add(1));
            i = i.wrapping_add(1);
        }
        name.offset_from(names_ptr()) as c_uint
    }
}

/// Return the sorted-sequence ordinal encoded in three bytes.
#[inline(never)]
unsafe fn get_symbol_seq_impl(index: c_int) -> c_uint {
    // SAFETY: callers pass an in-range sorted ordinal. The generated sequence
    // table contains three bytes for each ordinal.
    unsafe {
        let mut seq: c_uint = 0;
        let mut i: c_uint = 0;
        while i < 3 {
            let table_index = (index.wrapping_mul(3) as c_uint).wrapping_add(i) as usize;
            seq = (seq << 8) | c_uint::from(*seqs_of_names_ptr().add(table_index));
            i = i.wrapping_add(1);
        }
        seq
    }
}

/// Binary-search the sequence-sorted symbol-name index.
///
/// Returns zero and the inclusive match range on success, or `-ESRCH`.
#[inline(never)]
unsafe fn kallsyms_lookup_names_impl(
    name: *const c_char,
    start: *mut c_uint,
    end: *mut c_uint,
) -> c_int {
    // SAFETY: `name` is a NUL-terminated string; `start` is writable. `end`
    // may be null exactly as upstream. The temporary buffer follows the
    // expansion contract: expansion always terminates it before `strcmp` is
    // called for valid generated input.
    unsafe {
        let mut low: c_int = 0;
        let mut high: c_int = (num_syms() as c_int).wrapping_sub(1);
        let mut mid: c_int = 0;
        let mut namebuf = MaybeUninit::<[c_char; KSYM_NAME_LEN]>::uninit();
        let namebuf_ptr = namebuf.as_mut_ptr().cast::<c_char>();

        while low <= high {
            mid = low.wrapping_add(high.wrapping_sub(low) / 2);
            let seq = get_symbol_seq_impl(mid);
            let off = get_symbol_offset_impl(seq as c_ulong);
            kallsyms_expand_symbol_impl(off, namebuf_ptr, KSYM_NAME_LEN);
            let ret = bindings::strcmp(name, namebuf_ptr);
            if ret > 0 {
                low = mid.wrapping_add(1);
            } else if ret < 0 {
                high = mid.wrapping_sub(1);
            } else {
                break;
            }
        }

        if low > high {
            return -ESRCH;
        }

        low = mid;
        while low != 0 {
            let seq = get_symbol_seq_impl(low.wrapping_sub(1));
            let off = get_symbol_offset_impl(seq as c_ulong);
            kallsyms_expand_symbol_impl(off, namebuf_ptr, KSYM_NAME_LEN);
            if bindings::strcmp(name, namebuf_ptr) != 0 {
                break;
            }
            low = low.wrapping_sub(1);
        }
        *start = low as c_uint;

        if !end.is_null() {
            high = mid;
            while high < (num_syms() as c_int).wrapping_sub(1) {
                let seq = get_symbol_seq_impl(high.wrapping_add(1));
                let off = get_symbol_offset_impl(seq as c_ulong);
                kallsyms_expand_symbol_impl(off, namebuf_ptr, KSYM_NAME_LEN);
                if bindings::strcmp(name, namebuf_ptr) != 0 {
                    break;
                }
                high = high.wrapping_add(1);
            }
            *end = high as c_uint;
        }

        0
    }
}

/// Address of a core-kernel symbol by ordinal.
///
/// # Safety
///
/// Upstream kernel interface contract: the index must name a valid generated
/// kallsyms entry when the caller requires a meaningful result.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kallsyms_sym_address(idx: c_int) -> c_ulong {
    if !cfg!(CONFIG_64BIT = "y") && !cfg!(CONFIG_RELOCATABLE = "y") {
        // SAFETY: same generated-table indexing contract as upstream.
        return unsafe { (*offsets_ptr().offset(idx as isize)) as u32 as c_ulong };
    }

    // SAFETY: same generated-table indexing contract. This is exactly the
    // `offset_to_ptr` arithmetic: the element address plus its sign-extended
    // relative displacement.
    unsafe {
        let element = offsets_ptr().offset(idx as isize);
        let signed_displacement = (*element as i64) as c_ulong;
        (element as c_ulong).wrapping_add(signed_displacement)
    }
}

/// Look up a symbol address by name, including module kallsyms.
///
/// # Safety
///
/// Upstream kernel interface contract: `name` must be a valid NUL-terminated
/// string.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kallsyms_lookup_name(name: *const c_char) -> c_ulong {
    // SAFETY: upstream interface contract; a valid C string is required both
    // for the initial byte test and for the binary search.
    unsafe {
        if *name == 0 {
            return 0;
        }

        let mut i: c_uint = 0;
        let ret = kallsyms_lookup_names_impl(name, &mut i, core::ptr::null_mut());
        if ret == 0 {
            return kallsyms_sym_address(get_symbol_seq_impl(i as c_int) as c_int);
        }

        module_kallsyms_lookup_name_inline(name)
    }
}

/// Iterate all core-kernel kallsyms.
///
/// # Safety
///
/// Upstream kernel interface contract: `fn_` must be a valid callback and
/// `data` must satisfy that callback's ownership/lifetime requirements.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kallsyms_on_each_symbol(
    fn_: Option<unsafe extern "C" fn(*mut c_void, *const c_char, c_ulong) -> c_int>,
    data: *mut c_void,
) -> c_int {
    // SAFETY: the callback contract is upstream's. The name buffer is valid
    // for each synchronous callback invocation.
    unsafe {
        // Upstream calls the supplied function pointer unconditionally; a
        // null callback is outside the upstream contract, so do not add a
        // defensive null branch that the C object does not have.
        let callback = fn_.unwrap_unchecked();
        let mut namebuf = MaybeUninit::<[c_char; KSYM_NAME_LEN]>::uninit();
        let namebuf_ptr = namebuf.as_mut_ptr().cast::<c_char>();
        let mut i: c_ulong = 0;
        let mut off: c_uint = 0;

        while i < num_syms() as c_ulong {
            off = kallsyms_expand_symbol_impl(off, namebuf_ptr, KSYM_NAME_LEN);
            let ret = callback(data, namebuf_ptr, kallsyms_sym_address(i as c_int));
            if ret != 0 {
                return ret;
            }
            cond_resched(c"kernel/kallsyms.c".as_ptr().cast::<c_char>(), 260);
            i = i.wrapping_add(1);
        }
        0
    }
}

/// Iterate every exact-name match in sequence order.
///
/// # Safety
///
/// Upstream kernel interface contract: `fn_` must be a valid callback and
/// `name` a valid NUL-terminated string.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kallsyms_on_each_match_symbol(
    fn_: Option<unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int>,
    name: *const c_char,
    data: *mut c_void,
) -> c_int {
    // SAFETY: callback and string contracts are upstream's.
    unsafe {
        // As above, null callbacks are outside the upstream contract.
        let callback = fn_.unwrap_unchecked();
        let mut start: c_uint = 0;
        let mut end: c_uint = 0;
        let mut ret = kallsyms_lookup_names_impl(name, &mut start, &mut end);
        if ret != 0 {
            return 0;
        }

        let mut i = start;
        while ret == 0 && i <= end {
            ret = callback(
                data,
                kallsyms_sym_address(get_symbol_seq_impl(i as c_int) as c_int),
            );
            cond_resched(c"kernel/kallsyms.c".as_ptr().cast::<c_char>(), 277);
            i = i.wrapping_add(1);
        }
        ret
    }
}

#[inline(always)]
unsafe fn is_kernel_text(addr: c_ulong) -> c_int {
    // SAFETY: linker boundary symbols have stable address identity; only their
    // addresses, not object contents, are compared.
    unsafe {
        let stext = &raw const _stext as c_ulong;
        let etext = &raw const _etext as c_ulong;
        if addr >= stext && addr < etext {
            1
        } else {
            bindings::in_gate_area_no_mm(addr)
        }
    }
}

#[inline(always)]
unsafe fn is_kernel(addr: c_ulong) -> c_int {
    // SAFETY: linker boundary symbols have stable address identity; only
    // their addresses, not object contents, are compared.
    unsafe {
        let stext = &raw const _stext as c_ulong;
        let end = &raw const _end as c_ulong;
        let init_begin = &raw const __init_begin as c_ulong;
        let init_end = &raw const __init_end as c_ulong;
        if (addr >= stext && addr < end) || (addr >= init_begin && addr < init_end) {
            1
        } else {
            bindings::in_gate_area_no_mm(addr)
        }
    }
}

#[inline(always)]
unsafe fn is_kernel_inittext(addr: c_ulong) -> bool {
    // Only address identities of the linker init-section boundaries are used.
    addr >= (&raw const _sinittext as c_ulong) && addr < (&raw const _einittext as c_ulong)
}

/// Whether an address belongs to the symbolized kernel text/data regions.
#[inline(never)]
unsafe fn is_ksym_addr_impl(addr: c_ulong) -> c_int {
    // SAFETY: all inputs are plain address values.
    unsafe {
        if cfg!(CONFIG_KALLSYMS_ALL = "y") {
            return is_kernel(addr);
        }
        if is_kernel_text(addr) != 0 || is_kernel_inittext(addr) {
            1
        } else {
            0
        }
    }
}

/// Find the symbol position, size, and offset for `addr`.
#[allow(unused_assignments)] // upstream initializes symbol_start even though every path assigns it
#[inline(never)]
unsafe fn get_symbol_pos_impl(
    addr: c_ulong,
    symbolsize: *mut c_ulong,
    offset: *mut c_ulong,
) -> c_ulong {
    // SAFETY: output pointers are optional exactly as upstream; when non-null
    // callers provide writable unsigned-long storage.
    unsafe {
        let mut symbol_start: c_ulong = 0;
        let mut symbol_end: c_ulong = 0;
        let mut low: c_ulong = 0;
        let mut high: c_ulong = num_syms() as c_ulong;

        while high.wrapping_sub(low) > 1 {
            let mid = low.wrapping_add(high.wrapping_sub(low) / 2);
            if kallsyms_sym_address(mid as c_int) <= addr {
                low = mid;
            } else {
                high = mid;
            }
        }

        while low != 0
            && kallsyms_sym_address(low.wrapping_sub(1) as c_int)
                == kallsyms_sym_address(low as c_int)
        {
            low = low.wrapping_sub(1);
        }

        symbol_start = kallsyms_sym_address(low as c_int);

        let mut i = low.wrapping_add(1);
        while i < num_syms() as c_ulong {
            let sym = kallsyms_sym_address(i as c_int);
            if sym > symbol_start {
                symbol_end = sym;
                break;
            }
            i = i.wrapping_add(1);
        }

        if symbol_end == 0 {
            if is_kernel_inittext(addr) {
                symbol_end = &raw const _einittext as c_ulong;
            } else if cfg!(CONFIG_KALLSYMS_ALL = "y") {
                symbol_end = &raw const _end as c_ulong;
            } else {
                symbol_end = &raw const _etext as c_ulong;
            }
        }

        if !symbolsize.is_null() {
            *symbolsize = symbol_end.wrapping_sub(symbol_start);
        }
        if !offset.is_null() {
            *offset = addr.wrapping_sub(symbol_start);
        }
        low
    }
}

#[cfg(all(CONFIG_MODULES, CONFIG_KALLSYMS))]
#[inline(always)]
unsafe fn module_address_lookup_inline(
    addr: c_ulong,
    symbolsize: *mut c_ulong,
    offset: *mut c_ulong,
    modname: *mut *mut c_char,
    modbuildid: *mut *const c_uchar,
    namebuf: *mut c_char,
) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { bindings::module_address_lookup(addr, symbolsize, offset, modname, modbuildid, namebuf) }
}

#[cfg(not(all(CONFIG_MODULES, CONFIG_KALLSYMS)))]
#[inline(always)]
fn module_address_lookup_inline(
    _addr: c_ulong,
    _symbolsize: *mut c_ulong,
    _offset: *mut c_ulong,
    _modname: *mut *mut c_char,
    _modbuildid: *mut *const c_uchar,
    _namebuf: *mut c_char,
) -> c_int {
    0
}

#[cfg(all(CONFIG_MODULES, CONFIG_KALLSYMS))]
#[inline(always)]
unsafe fn lookup_module_symbol_name_inline(addr: c_ulong, symname: *mut c_char) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { bindings::lookup_module_symbol_name(addr, symname) }
}

#[cfg(not(all(CONFIG_MODULES, CONFIG_KALLSYMS)))]
#[inline(always)]
fn lookup_module_symbol_name_inline(_addr: c_ulong, _symname: *mut c_char) -> c_int {
    -ERANGE
}

#[cfg(all(CONFIG_MODULES, CONFIG_KALLSYMS))]
#[inline(always)]
unsafe fn module_kallsyms_lookup_name_inline(name: *const c_char) -> c_ulong {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { bindings::module_kallsyms_lookup_name(name) }
}

#[cfg(not(all(CONFIG_MODULES, CONFIG_KALLSYMS)))]
#[inline(always)]
fn module_kallsyms_lookup_name_inline(_name: *const c_char) -> c_ulong {
    0
}

#[cfg(CONFIG_BPF_JIT)]
#[inline(always)]
unsafe fn bpf_address_lookup_inline(
    addr: c_ulong,
    size: *mut c_ulong,
    off: *mut c_ulong,
    sym: *mut c_char,
) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { bpf_address_lookup(addr, size, off, sym) }
}

#[cfg(not(CONFIG_BPF_JIT))]
#[inline(always)]
fn bpf_address_lookup_inline(
    _addr: c_ulong,
    _size: *mut c_ulong,
    _off: *mut c_ulong,
    _sym: *mut c_char,
) -> c_int {
    0
}

/// Look up an address without resolving a name.
///
/// # Safety
///
/// Upstream kernel interface contract: output pointers may be null, otherwise
/// must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kallsyms_lookup_size_offset(
    addr: c_ulong,
    symbolsize: *mut c_ulong,
    offset: *mut c_ulong,
) -> c_int {
    // SAFETY: output-pointer contract is upstream's; the temporary name buffer
    // is valid writable storage.
    unsafe {
        let mut namebuf = MaybeUninit::<[c_char; KSYM_NAME_LEN]>::uninit();
        let namebuf_ptr = namebuf.as_mut_ptr().cast::<c_char>();

        if is_ksym_addr_impl(addr) != 0 {
            get_symbol_pos_impl(addr, symbolsize, offset);
            return 1;
        }

        if module_address_lookup_inline(
            addr,
            symbolsize,
            offset,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            namebuf_ptr,
        ) != 0
        {
            return 1;
        }
        (bpf_address_lookup_inline(addr, symbolsize, offset, namebuf_ptr) != 0) as c_int
    }
}

#[cfg(all(CONFIG_FUNCTION_TRACER, CONFIG_MODULES, CONFIG_DYNAMIC_FTRACE))]
#[inline(always)]
unsafe fn ftrace_mod_address_lookup_inline(
    addr: c_ulong,
    size: *mut c_ulong,
    off: *mut c_ulong,
    modname: *mut *mut c_char,
    modbuildid: *mut *const c_uchar,
    sym: *mut c_char,
) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { ftrace_mod_address_lookup(addr, size, off, modname, modbuildid, sym) }
}

#[cfg(not(all(CONFIG_FUNCTION_TRACER, CONFIG_MODULES, CONFIG_DYNAMIC_FTRACE)))]
#[inline(always)]
fn ftrace_mod_address_lookup_inline(
    _addr: c_ulong,
    _size: *mut c_ulong,
    _off: *mut c_ulong,
    _modname: *mut *mut c_char,
    _modbuildid: *mut *const c_uchar,
    _sym: *mut c_char,
) -> c_int {
    0
}

/// Core name lookup with optional module name/build-ID outputs.
#[inline(never)]
unsafe fn kallsyms_lookup_buildid_impl(
    addr: c_ulong,
    symbolsize: *mut c_ulong,
    offset: *mut c_ulong,
    modname: *mut *mut c_char,
    modbuildid: *mut *const c_uchar,
    namebuf: *mut c_char,
) -> c_int {
    // SAFETY: `namebuf` is writable KSYM_NAME_LEN storage; optional output
    // pointers are either null or valid writable objects, as upstream.
    unsafe {
        *namebuf = 0;
        if !modname.is_null() {
            *modname = core::ptr::null_mut();
        }
        if !modbuildid.is_null() {
            *modbuildid = core::ptr::null();
        }

        if is_ksym_addr_impl(addr) != 0 {
            let pos = get_symbol_pos_impl(addr, symbolsize, offset);
            kallsyms_expand_symbol_impl(
                get_symbol_offset_impl(pos),
                namebuf,
                KSYM_NAME_LEN,
            );
            return bindings::strlen(namebuf) as c_int;
        }

        let mut ret = module_address_lookup_inline(
            addr,
            symbolsize,
            offset,
            modname,
            modbuildid,
            namebuf,
        );
        if ret == 0 {
            ret = bpf_address_lookup_inline(addr, symbolsize, offset, namebuf);
        }
        if ret == 0 {
            ret = ftrace_mod_address_lookup_inline(
                addr, symbolsize, offset, modname, modbuildid, namebuf,
            );
        }
        ret
    }
}

/// Look up a symbol and return `namebuf` on success.
///
/// # Safety
///
/// Upstream kernel interface contract: output pointers follow the nullable
/// pointer conventions documented in `kallsyms.h`.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kallsyms_lookup(
    addr: c_ulong,
    symbolsize: *mut c_ulong,
    offset: *mut c_ulong,
    modname: *mut *mut c_char,
    namebuf: *mut c_char,
) -> *const c_char {
    // SAFETY: output and buffer contracts are upstream's.
    unsafe {
        let ret = kallsyms_lookup_buildid_impl(
            addr,
            symbolsize,
            offset,
            modname,
            core::ptr::null_mut(),
            namebuf,
        );
        if ret == 0 {
            core::ptr::null()
        } else {
            namebuf
        }
    }
}

/// Resolve only the symbol name for `addr`.
///
/// # Safety
///
/// Upstream kernel interface contract: `symname` is writable for
/// `KSYM_NAME_LEN` bytes.
#[export]
#[inline(never)]
pub unsafe extern "C" fn lookup_symbol_name(addr: c_ulong, symname: *mut c_char) -> c_int {
    // SAFETY: buffer contract is upstream's.
    unsafe {
        *symname = 0;
        *symname.add(KSYM_NAME_LEN - 1) = 0;

        if is_ksym_addr_impl(addr) != 0 {
            let pos = get_symbol_pos_impl(addr, core::ptr::null_mut(), core::ptr::null_mut());
            kallsyms_expand_symbol_impl(
                get_symbol_offset_impl(pos),
                symname,
                KSYM_NAME_LEN,
            );
            return 0;
        }
        lookup_module_symbol_name_inline(addr, symname)
    }
}

/// Interior-mutability wrapper used only by configuration-enabled static state.
#[allow(dead_code)]
#[repr(transparent)]
struct FFICell<T>(core::cell::UnsafeCell<T>);

// SAFETY: mutation of every instantiation is governed by the same non-atomic
// once/state rules as the corresponding upstream C static object.
unsafe impl<T> Sync for FFICell<T> {}

#[allow(dead_code)]
impl<T> FFICell<T> {
    const fn new(value: T) -> Self {
        Self(core::cell::UnsafeCell::new(value))
    }

    fn get(&self) -> *mut T {
        self.0.get()
    }
}

#[cfg(CONFIG_STACKTRACE_BUILD_ID)]
#[link_section = ".data..once"]
static BUILD_ID_WARNED: FFICell<bool> = FFICell::new(false);

#[cfg(all(CONFIG_STACKTRACE_BUILD_ID, CONFIG_PRINTK_INDEX))]
#[repr(C, packed)]
struct PiEntry {
    fmt: *const c_char,
    func: *const c_char,
    file: *const c_char,
    line: c_uint,
    level: *const c_char,
    subsys_fmt_prefix: *const c_char,
}

#[cfg(all(CONFIG_STACKTRACE_BUILD_ID, CONFIG_PRINTK_INDEX))]
const _: () = assert!(core::mem::size_of::<PiEntry>() == 44);

// SAFETY: the entry is immutable printk-index metadata.
#[cfg(all(CONFIG_STACKTRACE_BUILD_ID, CONFIG_PRINTK_INDEX))]
unsafe impl Sync for PiEntry {}

#[cfg(all(CONFIG_STACKTRACE_BUILD_ID, CONFIG_PRINTK_INDEX))]
#[link_section = ".rodata"]
static APPEND_BUILDID_FUNC_NAME: [u8; 15] = *b"append_buildid\0";

#[cfg(all(CONFIG_STACKTRACE_BUILD_ID, CONFIG_PRINTK_INDEX))]
#[used]
#[link_section = ".rodata"]
static BUILD_ID_PI_ENTRY: PiEntry = PiEntry {
    fmt: c"\u{4}Undefined buildid for the module %s\n"
        .as_ptr()
        .cast::<c_char>(),
    func: APPEND_BUILDID_FUNC_NAME.as_ptr().cast::<c_char>(),
    file: c"kernel/kallsyms.c".as_ptr().cast::<c_char>(),
    line: 448,
    level: core::ptr::null(),
    subsys_fmt_prefix: core::ptr::null(),
};

#[cfg(all(CONFIG_STACKTRACE_BUILD_ID, CONFIG_PRINTK_INDEX))]
core::arch::global_asm!(
    ".pushsection .printk_index,\"aw\",@progbits",
    ".balign 8",
    "_entry_ptr.3:",
    ".quad {entry}",
    ".popsection",
    ".type __func__.1,@object",
    ".set __func__.1, {func_name}",
    ".type _entry.2,@object",
    ".set _entry.2, {entry}",
    func_name = sym APPEND_BUILDID_FUNC_NAME,
    entry = sym BUILD_ID_PI_ENTRY,
);

#[cfg(CONFIG_STACKTRACE_BUILD_ID)]
core::arch::global_asm!(
    ".type __already_done.4,@object",
    ".set __already_done.4, {once}",
    once = sym BUILD_ID_WARNED,
);

#[cfg(CONFIG_PROVE_RCU)]
core::arch::global_asm!(
    ".type __warned.5,@object",
    ".set __warned.5, {lock_warned}",
    ".type __warned.6,@object",
    ".set __warned.6, {unlock_warned}",
    lock_warned = sym RCU_READ_LOCK_WARNED,
    unlock_warned = sym RCU_READ_UNLOCK_WARNED,
);

#[cfg(CONFIG_STACKTRACE_BUILD_ID)]
#[inline(always)]
unsafe fn append_buildid(
    buffer: *mut c_char,
    modname: *const c_char,
    buildid: *const c_uchar,
) -> c_int {
    // SAFETY: caller provides the tail of the sprint buffer and upstream's
    // module/build-id pointers. The once flag has the same deliberately
    // non-atomic printk-once behavior as upstream.
    unsafe {
        if modname.is_null() {
            return 0;
        }
        if buildid.is_null() {
            let warned = BUILD_ID_WARNED.get();
            if !*warned {
                *warned = true;
                #[cfg(CONFIG_PRINTK)]
                bindings::_printk(
                    c"\u{4}Undefined buildid for the module %s\n".as_ptr().cast::<c_char>(),
                    modname,
                );
                #[cfg(not(CONFIG_PRINTK))]
                let _ = modname;
            }
            return 0;
        }
        bindings::sprintf(buffer, c" %20phN".as_ptr().cast::<c_char>(), buildid)
    }
}

#[cfg(not(CONFIG_STACKTRACE_BUILD_ID))]
#[inline(always)]
fn append_buildid(
    _buffer: *mut c_char,
    _modname: *const c_char,
    _buildid: *const c_uchar,
) -> c_int {
    0
}

/// Shared implementation of the `sprint_*` family.
#[inline(never)]
unsafe fn sprint_symbol_impl(
    buffer: *mut c_char,
    address: c_ulong,
    symbol_offset: c_int,
    add_offset: c_int,
    add_buildid: c_int,
) -> c_int {
    // SAFETY: `buffer` is writable for the upstream sprint result. Entering
    // the RAII guard reproduces `guard(rcu)()` across every return path.
    unsafe {
        let _guard = RcuReadGuard::enter();

        let mut modname: *mut c_char = core::ptr::null_mut();
        let mut buildid: *const c_uchar = core::ptr::null();
        let mut offset: c_ulong = 0;
        let mut size: c_ulong = 0;
        let adjusted_address = address.wrapping_add(symbol_offset as c_ulong);
        let mut len = kallsyms_lookup_buildid_impl(
            adjusted_address,
            &mut size,
            &mut offset,
            &mut modname,
            &mut buildid,
            buffer,
        );
        if len == 0 {
            return bindings::sprintf(
                buffer,
                c"0x%lx".as_ptr().cast::<c_char>(),
                adjusted_address.wrapping_sub(symbol_offset as c_ulong),
            );
        }

        offset = offset.wrapping_sub(symbol_offset as c_ulong);
        if add_offset != 0 {
            len = len.wrapping_add(bindings::sprintf(
                buffer.offset(len as isize),
                c"+%#lx/%#lx".as_ptr().cast::<c_char>(),
                offset,
                size,
            ));
        }

        if !modname.is_null() {
            len = len.wrapping_add(bindings::sprintf(
                buffer.offset(len as isize),
                c" [%s".as_ptr().cast::<c_char>(),
                modname,
            ));
            if add_buildid != 0 {
                len = len.wrapping_add(append_buildid(
                    buffer.offset(len as isize),
                    modname,
                    buildid,
                ));
            }
            len = len.wrapping_add(append_closing_bracket(buffer, len));
        }

        len
    }
}


/// Append the closing bracket of the module suffix.
///
/// The upstream source is simply `sprintf(buffer + len, "]")`. GCC does not
/// canonicalize that fixed string the same way in the two reference builds:
/// the migration object emits a `strcpy` extern call, while the fortified
/// allyes object folds it to the two-byte `']', '\0'` store. LLVM does not
/// reproduce both target shapes from one Rust `sprintf` call, so this helper
/// isolates the target-specific canonicalization. Both branches perform the
/// exact source-level write and return the fixed length one.
#[cfg(not(CONFIG_FORTIFY_SOURCE))]
#[inline(always)]
unsafe fn append_closing_bracket(buffer: *mut c_char, len: c_int) -> c_int {
    // SAFETY: the caller's sprint buffer is writable at the current tail. The
    // explicit x86 ABI call preserves the migration object's strcpy canonicalization.
    unsafe {
        let strcpy_dst = buffer.offset(len as isize);
        let strcpy_src = c"]".as_ptr().cast::<c_char>();
        core::arch::asm!(
            "call strcpy",
            in("rdi") strcpy_dst,
            in("rsi") strcpy_src,
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
    1
}

/// Fortified-build canonicalization of the same fixed `sprintf(..., "]")`.
#[cfg(CONFIG_FORTIFY_SOURCE)]
#[inline(always)]
unsafe fn append_closing_bracket(buffer: *mut c_char, len: c_int) -> c_int {
    // SAFETY: the caller's sprint buffer is writable for the two-byte fixed
    // string terminator sequence at the current tail.
    unsafe {
        let tail = buffer.offset(len as isize);
        tail.write(b']' as c_char);
        tail.offset(1).write(0);
    }
    1
}

/// Look up a kernel symbol and format name, offset, size, and module.
///
/// # Safety
///
/// Upstream kernel interface contract: `buffer` must be large enough for the
/// formatted result.
#[export]
#[inline(never)]
pub unsafe extern "C" fn sprint_symbol(buffer: *mut c_char, address: c_ulong) -> c_int {
    // SAFETY: buffer contract is upstream's.
    unsafe { sprint_symbol_impl(buffer, address, 0, 1, 0) }
}
kernel::export_c_symbol_gpl!(sprint_symbol);

/// Like [`sprint_symbol`], additionally appending a module build ID when
/// configured.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[export]
#[inline(never)]
pub unsafe extern "C" fn sprint_symbol_build_id(
    buffer: *mut c_char,
    address: c_ulong,
) -> c_int {
    // SAFETY: buffer contract is upstream's.
    unsafe { sprint_symbol_impl(buffer, address, 0, 1, 1) }
}
kernel::export_c_symbol_gpl!(sprint_symbol_build_id);

/// Like [`sprint_symbol`], without the `+offset/size` suffix.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[export]
#[inline(never)]
pub unsafe extern "C" fn sprint_symbol_no_offset(
    buffer: *mut c_char,
    address: c_ulong,
) -> c_int {
    // SAFETY: buffer contract is upstream's.
    unsafe { sprint_symbol_impl(buffer, address, 0, 0, 0) }
}
kernel::export_c_symbol_gpl!(sprint_symbol_no_offset);

/// Format a backtrace address after upstream's one-byte downward adjustment.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[export]
#[inline(never)]
pub unsafe extern "C" fn sprint_backtrace(buffer: *mut c_char, address: c_ulong) -> c_int {
    // SAFETY: buffer contract is upstream's.
    unsafe { sprint_symbol_impl(buffer, address, -1, 1, 0) }
}

/// Backtrace formatting with the configured module build-ID suffix.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[export]
#[inline(never)]
pub unsafe extern "C" fn sprint_backtrace_build_id(
    buffer: *mut c_char,
    address: c_ulong,
) -> c_int {
    // SAFETY: buffer contract is upstream's.
    unsafe { sprint_symbol_impl(buffer, address, -1, 1, 1) }
}

/// Upstream iterator state carried in `seq_file::private`.
#[repr(C)]
struct kallsym_iter {
    pos: bindings::loff_t,
    pos_mod_end: bindings::loff_t,
    pos_ftrace_mod_end: bindings::loff_t,
    pos_bpf_end: bindings::loff_t,
    value: c_ulong,
    nameoff: c_uint,
    type_: c_char,
    name: [c_char; KSYM_NAME_LEN],
    module_name: [c_char; MODULE_NAME_LEN],
    exported: c_int,
    show_value: c_int,
}

// Compile-time layout witnesses for the upstream seq-private object. These
// assertions are constants only and emit no code; they protect the BPF/proc
// binary interface of the manually mirrored state.
const _: () = {
    assert!(core::mem::size_of::<kallsym_iter>() == 0x270);
    assert!(core::mem::align_of::<kallsym_iter>() == 8);
    assert!(core::mem::offset_of!(kallsym_iter, pos) == 0);
    assert!(core::mem::offset_of!(kallsym_iter, pos_mod_end) == 8);
    assert!(core::mem::offset_of!(kallsym_iter, pos_ftrace_mod_end) == 0x10);
    assert!(core::mem::offset_of!(kallsym_iter, pos_bpf_end) == 0x18);
    assert!(core::mem::offset_of!(kallsym_iter, value) == 0x20);
    assert!(core::mem::offset_of!(kallsym_iter, nameoff) == 0x28);
    assert!(core::mem::offset_of!(kallsym_iter, type_) == 0x2c);
    assert!(core::mem::offset_of!(kallsym_iter, name) == 0x2d);
    assert!(core::mem::offset_of!(kallsym_iter, module_name) == 0x22d);
    assert!(core::mem::offset_of!(kallsym_iter, exported) == 0x268);
    assert!(core::mem::offset_of!(kallsym_iter, show_value) == 0x26c);
};

impl kallsym_iter {
    #[cfg(CONFIG_KGDB_KDB)]
    const fn zeroed() -> Self {
        Self {
            pos: 0,
            pos_mod_end: 0,
            pos_ftrace_mod_end: 0,
            pos_bpf_end: 0,
            value: 0,
            nameoff: 0,
            type_: 0,
            name: [0; KSYM_NAME_LEN],
            module_name: [0; MODULE_NAME_LEN],
            exported: 0,
            show_value: 0,
        }
    }
}

#[cfg(all(CONFIG_MODULES, CONFIG_KALLSYMS))]
#[inline(always)]
unsafe fn module_get_kallsym_inline(
    symnum: c_uint,
    value: *mut c_ulong,
    type_: *mut c_char,
    name: *mut c_char,
    module_name: *mut c_char,
    exported: *mut c_int,
) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { bindings::module_get_kallsym(symnum, value, type_, name, module_name, exported) }
}

#[cfg(not(all(CONFIG_MODULES, CONFIG_KALLSYMS)))]
#[inline(always)]
fn module_get_kallsym_inline(
    _symnum: c_uint,
    _value: *mut c_ulong,
    _type_: *mut c_char,
    _name: *mut c_char,
    _module_name: *mut c_char,
    _exported: *mut c_int,
) -> c_int {
    -ERANGE
}

#[cfg(all(CONFIG_FUNCTION_TRACER, CONFIG_DYNAMIC_FTRACE))]
#[inline(always)]
unsafe fn ftrace_mod_get_kallsym_inline(
    symnum: c_uint,
    value: *mut c_ulong,
    type_: *mut c_char,
    name: *mut c_char,
    module_name: *mut c_char,
    exported: *mut c_int,
) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe {
        ftrace_mod_get_kallsym(symnum, value, type_, name, module_name, exported)
    }
}

#[cfg(not(all(CONFIG_FUNCTION_TRACER, CONFIG_DYNAMIC_FTRACE)))]
#[inline(always)]
fn ftrace_mod_get_kallsym_inline(
    _symnum: c_uint,
    _value: *mut c_ulong,
    _type_: *mut c_char,
    _name: *mut c_char,
    _module_name: *mut c_char,
    _exported: *mut c_int,
) -> c_int {
    -1
}

#[cfg(CONFIG_BPF_JIT)]
#[inline(always)]
unsafe fn bpf_get_kallsym_inline(
    symnum: c_uint,
    value: *mut c_ulong,
    type_: *mut c_char,
    sym: *mut c_char,
) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { bpf_get_kallsym(symnum, value, type_, sym) }
}

#[cfg(not(CONFIG_BPF_JIT))]
#[inline(always)]
fn bpf_get_kallsym_inline(
    _symnum: c_uint,
    _value: *mut c_ulong,
    _type_: *mut c_char,
    _sym: *mut c_char,
) -> c_int {
    -ERANGE
}

#[cfg(CONFIG_KPROBES)]
#[inline(always)]
unsafe fn kprobe_get_kallsym_inline(
    symnum: c_uint,
    value: *mut c_ulong,
    type_: *mut c_char,
    sym: *mut c_char,
) -> c_int {
    // SAFETY: extern implementation selected by upstream preprocessor.
    unsafe { kprobe_get_kallsym(symnum, value, type_, sym) }
}

#[cfg(not(CONFIG_KPROBES))]
#[inline(always)]
fn kprobe_get_kallsym_inline(
    _symnum: c_uint,
    _value: *mut c_ulong,
    _type_: *mut c_char,
    _sym: *mut c_char,
) -> c_int {
    -ERANGE
}

/// Upstream `strscpy` semantics for the fixed small copies in this file.
#[inline(always)]
unsafe fn strscpy(dest: *mut c_char, src: *const c_char, count: usize) -> isize {
    // SAFETY: callers supply writable `count` bytes and a valid C string. The
    // loop stops at the source terminator or truncates at count-1 exactly as
    // strscpy.
    unsafe {
        if count == 0 {
            return -E2BIG as isize;
        }
        let mut i = 0usize;
        while i < count {
            let ch = *src.add(i);
            *dest.add(i) = ch;
            if ch == 0 {
                return i as isize;
            }
            i = i.wrapping_add(1);
        }
        *dest.add(count - 1) = 0;
        -E2BIG as isize
    }
}

unsafe fn get_ksymbol_mod(iter: *mut kallsym_iter) -> c_int {
    // SAFETY: `iter` is valid iterator state owned by the seq operation.
    unsafe {
        let iter_ref = &mut *iter;
        let ret = module_get_kallsym_inline(
            iter_ref.pos.wrapping_sub(bindings::loff_t::from(num_syms())) as c_uint,
            &mut iter_ref.value,
            &mut iter_ref.type_,
            iter_ref.name.as_mut_ptr(),
            iter_ref.module_name.as_mut_ptr(),
            &mut iter_ref.exported,
        );
        if ret < 0 {
            iter_ref.pos_mod_end = iter_ref.pos;
            return 0;
        }
        1
    }
}

unsafe fn get_ksymbol_ftrace_mod(iter: *mut kallsym_iter) -> c_int {
    // SAFETY: as for `get_ksymbol_mod`.
    unsafe {
        let iter_ref = &mut *iter;
        let ret = ftrace_mod_get_kallsym_inline(
            iter_ref.pos.wrapping_sub(iter_ref.pos_mod_end) as c_uint,
            &mut iter_ref.value,
            &mut iter_ref.type_,
            iter_ref.name.as_mut_ptr(),
            iter_ref.module_name.as_mut_ptr(),
            &mut iter_ref.exported,
        );
        if ret < 0 {
            iter_ref.pos_ftrace_mod_end = iter_ref.pos;
            return 0;
        }
        1
    }
}

unsafe fn get_ksymbol_bpf(iter: *mut kallsym_iter) -> c_int {
    // SAFETY: as for `get_ksymbol_mod`.
    unsafe {
        let iter_ref = &mut *iter;
        strscpy(
            iter_ref.module_name.as_mut_ptr(),
            c"bpf".as_ptr().cast::<c_char>(),
            MODULE_NAME_LEN,
        );
        iter_ref.exported = 0;
        let ret = bpf_get_kallsym_inline(
            iter_ref.pos.wrapping_sub(iter_ref.pos_ftrace_mod_end) as c_uint,
            &mut iter_ref.value,
            &mut iter_ref.type_,
            iter_ref.name.as_mut_ptr(),
        );
        if ret < 0 {
            iter_ref.pos_bpf_end = iter_ref.pos;
            return 0;
        }
        1
    }
}

unsafe fn get_ksymbol_kprobe(iter: *mut kallsym_iter) -> c_int {
    // SAFETY: as for `get_ksymbol_mod`.
    unsafe {
        let iter_ref = &mut *iter;
        strscpy(
            iter_ref.module_name.as_mut_ptr(),
            c"__builtin__kprobes".as_ptr().cast::<c_char>(),
            MODULE_NAME_LEN,
        );
        iter_ref.exported = 0;
        if kprobe_get_kallsym_inline(
            iter_ref.pos.wrapping_sub(iter_ref.pos_bpf_end) as c_uint,
            &mut iter_ref.value,
            &mut iter_ref.type_,
            iter_ref.name.as_mut_ptr(),
        ) < 0
        {
            0
        } else {
            1
        }
    }
}

/// Decode one core-kernel iterator element and return space to the next name.
unsafe fn get_ksymbol_core(iter: *mut kallsym_iter) -> c_ulong {
    // SAFETY: as for `get_ksymbol_mod`; core positions are bounded by
    // `update_iter` before this function is called.
    unsafe {
        let iter_ref = &mut *iter;
        let mut off = iter_ref.nameoff;
        iter_ref.module_name[0] = 0;
        iter_ref.value = kallsyms_sym_address(iter_ref.pos as c_int);
        iter_ref.type_ = kallsyms_get_symbol_type(off);
        off = kallsyms_expand_symbol_impl(off, iter_ref.name.as_mut_ptr(), KSYM_NAME_LEN);
        (off.wrapping_sub(iter_ref.nameoff)) as c_ulong
    }
}

unsafe fn reset_iter(iter: *mut kallsym_iter, new_pos: bindings::loff_t) {
    // SAFETY: `iter` is valid mutable iterator state.
    unsafe {
        let iter_ref = &mut *iter;
        iter_ref.name[0] = 0;
        iter_ref.nameoff = get_symbol_offset_impl(new_pos as c_ulong);
        iter_ref.pos = new_pos;
        if new_pos == 0 {
            iter_ref.pos_mod_end = 0;
            iter_ref.pos_ftrace_mod_end = 0;
            iter_ref.pos_bpf_end = 0;
        }
    }
}

#[inline(never)]
unsafe fn update_iter_mod(iter: *mut kallsym_iter, pos: bindings::loff_t) -> c_int {
    // SAFETY: `iter` is valid mutable iterator state.
    unsafe {
        let iter_ref = &mut *iter;
        iter_ref.pos = pos;

        if (iter_ref.pos_mod_end == 0 || iter_ref.pos_mod_end > pos)
            && get_ksymbol_mod(iter) != 0
        {
            return 1;
        }
        if (iter_ref.pos_ftrace_mod_end == 0 || iter_ref.pos_ftrace_mod_end > pos)
            && get_ksymbol_ftrace_mod(iter) != 0
        {
            return 1;
        }
        if (iter_ref.pos_bpf_end == 0 || iter_ref.pos_bpf_end > pos)
            && get_ksymbol_bpf(iter) != 0
        {
            return 1;
        }
        get_ksymbol_kprobe(iter)
    }
}

unsafe fn update_iter(iter: *mut kallsym_iter, pos: bindings::loff_t) -> c_int {
    // SAFETY: `iter` is valid mutable iterator state.
    unsafe {
        if pos >= bindings::loff_t::from(num_syms()) {
            return update_iter_mod(iter, pos);
        }
        let iter_ref = &mut *iter;
        if pos != iter_ref.pos {
            reset_iter(iter, pos);
        }
        let iter_ref = &mut *iter;
        iter_ref.nameoff = iter_ref
            .nameoff
            .wrapping_add(get_ksymbol_core(iter) as c_uint);
        iter_ref.pos = iter_ref.pos.wrapping_add(1);
        1
    }
}

unsafe extern "C" fn s_next_impl(
    m: *mut bindings::seq_file,
    p: *mut c_void,
    pos: *mut bindings::loff_t,
) -> *mut c_void {
    // SAFETY: seq_file core callback contract supplies valid `m` and `pos`.
    unsafe {
        *pos = (*pos).wrapping_add(1);
        if update_iter((*m).private.cast::<kallsym_iter>(), *pos) == 0 {
            core::ptr::null_mut()
        } else {
            p
        }
    }
}

unsafe extern "C" fn s_start_impl(
    m: *mut bindings::seq_file,
    pos: *mut bindings::loff_t,
) -> *mut c_void {
    // SAFETY: seq_file core callback contract supplies valid `m` and `pos`.
    unsafe {
        if update_iter((*m).private.cast::<kallsym_iter>(), *pos) == 0 {
            core::ptr::null_mut()
        } else {
            (*m).private
        }
    }
}

unsafe extern "C" fn s_stop_impl(_m: *mut bindings::seq_file, _p: *mut c_void) {}

#[inline(always)]
unsafe fn ctype_mask(c: c_int) -> c_uchar {
    // SAFETY: indexing by `(unsigned char)c` is exactly the upstream ctype
    // macro contract and is bounded to the 256-entry table.
    unsafe { *_ctype_ptr().add((c as c_uchar) as usize) }
}

#[inline(always)]
unsafe fn _ctype_ptr() -> *const c_uchar {
    // SAFETY: taking the head address of the immutable extern table is the
    // same address-of operation as upstream; indexed dereference remains unsafe.
    unsafe { bindings::_ctype.as_ptr() }
}

#[inline(always)]
unsafe fn islower(c: c_int) -> bool {
    // SAFETY: table access contract as above.
    unsafe { (ctype_mask(c) & 0x02) != 0 }
}

#[inline(always)]
unsafe fn isupper(c: c_int) -> bool {
    // SAFETY: table access contract as above.
    unsafe { (ctype_mask(c) & 0x01) != 0 }
}

#[inline(always)]
unsafe fn tolower(c: c_int) -> c_char {
    // SAFETY: arithmetic is the exact upstream unsigned-char helper.
    unsafe {
        let mut ch = c as c_uchar;
        if isupper(c) {
            ch = ch.wrapping_add(0x20);
        }
        ch
    }
}

#[inline(always)]
unsafe fn toupper(c: c_int) -> c_char {
    // SAFETY: arithmetic is the exact upstream unsigned-char helper.
    unsafe {
        let mut ch = c as c_uchar;
        if islower(c) {
            ch = ch.wrapping_sub(0x20);
        }
        ch
    }
}

unsafe extern "C" fn s_show_impl(m: *mut bindings::seq_file, _p: *mut c_void) -> c_int {
    // SAFETY: seq_file core callback contract supplies valid `m`; private is
    // the iterator allocated by `kallsyms_open`.
    unsafe {
        let iter = (*m).private.cast::<kallsym_iter>();
        let iter_ref = &mut *iter;
        if iter_ref.name[0] == 0 {
            return 0;
        }

        let value = if iter_ref.show_value != 0 {
            iter_ref.value as *mut c_void
        } else {
            core::ptr::null_mut()
        };

        if iter_ref.module_name[0] != 0 {
            let type_ch = if iter_ref.exported != 0 {
                toupper(c_int::from(iter_ref.type_))
            } else {
                tolower(c_int::from(iter_ref.type_))
            };
            bindings::seq_printf(
                m,
                c"%px %c %s\t[%s]\n".as_ptr().cast::<c_char>(),
                value,
                c_int::from(type_ch),
                iter_ref.name.as_ptr(),
                iter_ref.module_name.as_ptr(),
            );
        } else {
            bindings::seq_printf(
                m,
                c"%px %c %s\n".as_ptr().cast::<c_char>(),
                value,
                c_int::from(iter_ref.type_),
                iter_ref.name.as_ptr(),
            );
        }
        0
    }
}

static KALLSYMS_OP: bindings::seq_operations = bindings::seq_operations {
    start: Some(s_start_impl),
    stop: Some(s_stop_impl),
    next: Some(s_next_impl),
    show: Some(s_show_impl),
};

/// Rust mirror of upstream `struct proc_ops` (absent from the current bindgen
/// surface). Fields retain upstream order; the object is only live when
/// CONFIG_PROC_FS is enabled.
#[allow(non_camel_case_types, dead_code)]
#[repr(C)]
struct proc_ops {
    proc_flags: c_uint,
    proc_open: Option<unsafe extern "C" fn(*mut bindings::inode, *mut bindings::file) -> c_int>,
    proc_read: Option<
        unsafe extern "C" fn(
            *mut bindings::file,
            *mut c_char,
            usize,
            *mut bindings::loff_t,
        ) -> isize,
    >,
    proc_read_iter: Option<
        unsafe extern "C" fn(*mut bindings::kiocb, *mut bindings::iov_iter) -> isize,
    >,
    proc_write: Option<
        unsafe extern "C" fn(
            *mut bindings::file,
            *const c_char,
            usize,
            *mut bindings::loff_t,
        ) -> isize,
    >,
    proc_lseek: Option<
        unsafe extern "C" fn(*mut bindings::file, bindings::loff_t, c_int) -> bindings::loff_t,
    >,
    proc_release:
        Option<unsafe extern "C" fn(*mut bindings::inode, *mut bindings::file) -> c_int>,
    proc_poll: Option<
        unsafe extern "C" fn(
            *mut bindings::file,
            *mut bindings::poll_table_struct,
        ) -> bindings::__poll_t,
    >,
    proc_ioctl: Option<unsafe extern "C" fn(*mut bindings::file, c_uint, c_ulong) -> c_long>,
    #[cfg(CONFIG_COMPAT)]
    proc_compat_ioctl:
        Option<unsafe extern "C" fn(*mut bindings::file, c_uint, c_ulong) -> c_long>,
    proc_mmap:
        Option<unsafe extern "C" fn(*mut bindings::file, *mut bindings::vm_area_struct) -> c_int>,
    proc_get_unmapped_area: Option<
        unsafe extern "C" fn(*mut bindings::file, c_ulong, c_ulong, c_ulong, c_ulong) -> c_ulong,
    >,
}

const _: () = {
    assert!(core::mem::offset_of!(proc_ops, proc_open) == 8);
    assert!(core::mem::offset_of!(proc_ops, proc_lseek) == 0x28);
    assert!(core::mem::offset_of!(proc_ops, proc_release) == 0x30);
    assert!(core::mem::size_of::<proc_ops>() == if cfg!(CONFIG_COMPAT) { 0x60 } else { 0x58 });
};

unsafe fn kallsyms_open_impl(inode: *mut bindings::inode, file: *mut bindings::file) -> c_int {
    let _ = inode;
    // SAFETY: `file` is the procfs open target. `__seq_open_private` returns
    // zeroed private storage of the requested size on success.
    unsafe {
        let iter = bindings::__seq_open_private(
            file,
            &raw const KALLSYMS_OP,
            core::mem::size_of::<kallsym_iter>() as c_int,
        )
        .cast::<kallsym_iter>();
        if iter.is_null() {
            return -ENOMEM;
        }
        reset_iter(iter, 0);
        (*iter).show_value = c_int::from(bindings::kallsyms_show_value((*file).f_cred));
        0
    }
}

/// C-callable shim carrying the exact upstream static callback type. Rust
/// keeps the implementation safe to cfg-strip while the callback itself is a
/// plain private extern function, matching the upstream static boundary.
unsafe extern "C" fn kallsyms_open(inode: *mut bindings::inode, file: *mut bindings::file) -> c_int {
    // SAFETY: forwards the exact callback contract.
    unsafe { kallsyms_open_impl(inode, file) }
}

static KALLSYMS_PROC_OPS: proc_ops = proc_ops {
    proc_flags: 0,
    proc_open: Some(kallsyms_open),
    proc_read: Some(bindings::seq_read),
    proc_read_iter: None,
    proc_write: None,
    proc_lseek: Some(bindings::seq_lseek),
    proc_release: Some(bindings::seq_release_private),
    proc_poll: None,
    proc_ioctl: None,
    #[cfg(CONFIG_COMPAT)]
    proc_compat_ioctl: None,
    proc_mmap: None,
    proc_get_unmapped_area: None,
};

#[cfg(CONFIG_PROC_FS)]
unsafe extern "C" {
    fn proc_create(
        name: *const c_char,
        mode: bindings::umode_t,
        parent: *mut bindings::proc_dir_entry,
        proc_ops: *const proc_ops,
    ) -> *mut bindings::proc_dir_entry;
}

#[cfg(not(CONFIG_PROC_FS))]
#[inline(always)]
fn proc_create(
    _name: *const c_char,
    _mode: bindings::umode_t,
    _parent: *mut bindings::proc_dir_entry,
    _proc_ops: *const proc_ops,
) -> *mut bindings::proc_dir_entry {
    core::ptr::null_mut()
}

/// device-initcall body: create `/proc/kallsyms` when procfs is enabled.
#[link_section = ".init.text"]
#[inline(never)]
unsafe extern "C" fn kallsyms_init_impl() -> c_int {
    // SAFETY: the procfs helper contract is upstream's. With CONFIG_PROC_FS
    // disabled this is the header inline null stub and both the call and its
    // argument chain fold away.
    #[cfg(CONFIG_PROC_FS)]
    // SAFETY: extern procfs creation interface.
    unsafe {
        proc_create(
            c"kallsyms".as_ptr().cast::<c_char>(),
            0o444,
            core::ptr::null_mut(),
            &raw const KALLSYMS_PROC_OPS,
        );
    }
    #[cfg(not(CONFIG_PROC_FS))]
    {
        proc_create(
            c"kallsyms".as_ptr().cast::<c_char>(),
            0o444,
            core::ptr::null_mut(),
            &raw const KALLSYMS_PROC_OPS,
        );
    }
    0
}

#[cfg(CONFIG_KGDB_KDB)]
static KDB_WALK_ITER: FFICell<kallsym_iter> = FFICell::new(kallsym_iter::zeroed());

/// kgdb sequential kallsyms walker.
///
/// # Safety
///
/// Upstream kgdb interface contract; `pos` is mutable caller state.
#[cfg(CONFIG_KGDB_KDB)]
#[no_mangle]
pub unsafe extern "C" fn kdb_walk_kallsyms(
    pos: *mut bindings::loff_t,
) -> *const c_char {
    // SAFETY: the static iterator is kgdb's upstream shared walker state; kgdb
    // serialization is external to this unit, exactly as in C.
    unsafe {
        let iter = KDB_WALK_ITER.get();
        if *pos == 0 {
            bindings::memset(
                iter.cast::<c_void>(),
                0,
                core::mem::size_of::<kallsym_iter>(),
            );
            reset_iter(iter, 0);
        }
        loop {
            if update_iter(iter, *pos) == 0 {
                return core::ptr::null();
            }
            *pos = (*pos).wrapping_add(1);
            if (*iter).name[0] != 0 {
                return (*iter).name.as_ptr();
            }
        }
    }
}

// File-local ELF aliases for upstream static functions whose object-interface
// names are part of the migration oracle. `.set` aliases genuine Rust bodies;
// no machine code or bytes are emitted by assembly. Proc/seq-only statics are
// deliberately not aliased in the migration configuration because upstream's
// null-inline proc_create chain lets the compiler discard them entirely.
core::arch::global_asm!(
    ".type get_symbol_offset,@function",
    ".set get_symbol_offset, {get_symbol_offset}",
    ".type get_symbol_seq,@function",
    ".set get_symbol_seq, {get_symbol_seq}",
    ".type kallsyms_expand_symbol.constprop.0,@function",
    ".set kallsyms_expand_symbol.constprop.0, {expand}",
    ".type kallsyms_lookup_names,@function",
    ".set kallsyms_lookup_names, {lookup_names}",
    ".type is_ksym_addr,@function",
    ".set is_ksym_addr, {is_ksym_addr}",
    ".type get_symbol_pos,@function",
    ".set get_symbol_pos, {get_symbol_pos}",
    ".type kallsyms_lookup_buildid,@function",
    ".set kallsyms_lookup_buildid, {lookup_buildid}",
    ".type __sprint_symbol.isra.0,@function",
    ".set __sprint_symbol.isra.0, {sprint_symbol}",
    ".type kallsyms_init,@function",
    ".set kallsyms_init, {init}",
    get_symbol_offset = sym get_symbol_offset_impl,
    get_symbol_seq = sym get_symbol_seq_impl,
    expand = sym kallsyms_expand_symbol_impl,
    lookup_names = sym kallsyms_lookup_names_impl,
    is_ksym_addr = sym is_ksym_addr_impl,
    get_symbol_pos = sym get_symbol_pos_impl,
    lookup_buildid = sym kallsyms_lookup_buildid_impl,
    sprint_symbol = sym sprint_symbol_impl,
    init = sym kallsyms_init_impl,
);

// Proc/BPF/kgdb-enabled configurations genuinely instantiate these upstream
// static seq/proc operations. Keep their upstream local object names as exact
// aliases to the Rust implementations/data. They are cfg-gated because the
// migration configuration legally lets the compiler discard the whole chain.
#[cfg(any(CONFIG_PROC_FS, CONFIG_BPF_SYSCALL, CONFIG_KGDB_KDB))]
core::arch::global_asm!(
    ".type update_iter_mod,@function",
    ".set update_iter_mod, {update_iter_mod}",
    ".type update_iter,@function",
    ".set update_iter, {update_iter}",
    ".type s_next,@function",
    ".set s_next, {s_next}",
    ".type s_start,@function",
    ".set s_start, {s_start}",
    ".type s_stop,@function",
    ".set s_stop, {s_stop}",
    ".type s_show,@function",
    ".set s_show, {s_show}",
    ".type kallsyms_op,@object",
    ".set kallsyms_op, {kallsyms_op}",
    update_iter_mod = sym update_iter_mod,
    update_iter = sym update_iter,
    s_next = sym s_next_impl,
    s_start = sym s_start_impl,
    s_stop = sym s_stop_impl,
    s_show = sym s_show_impl,
    kallsyms_op = sym KALLSYMS_OP,
);

// The open/proc-ops chain is referenced only when procfs is enabled. BPF and
// kgdb use the seq operations but leave these proc-only statics discardable,
// exactly as upstream's unreferenced static objects are compiler-eliminated.
#[cfg(CONFIG_PROC_FS)]
core::arch::global_asm!(
    ".type kallsyms_open,@function",
    ".set kallsyms_open, {kallsyms_open}",
    ".type kallsyms_proc_ops,@object",
    ".set kallsyms_proc_ops, {kallsyms_proc_ops}",
    kallsyms_open = sym kallsyms_open,
    kallsyms_proc_ops = sym KALLSYMS_PROC_OPS,
);

#[cfg(CONFIG_KGDB_KDB)]
core::arch::global_asm!(
    ".type kdb_walk_kallsyms_iter.0,@object",
    ".set kdb_walk_kallsyms_iter.0, {iter}",
    iter = sym KDB_WALK_ITER,
);

// device_initcall(kallsyms_init): upstream's six-level initcall tuple uses the
// translation unit name, this file's expansion-time __COUNTER__ value, the C
// line number, and the initcall level. The migration oracle records that exact
// object-interface label. The entry is a 32-bit PC-relative init-text offset,
// exactly as emitted by the upstream macro on x86-64.
core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    "__initcall__kmod_kallsyms__578_937_kallsyms_init6:",
    ".long kallsyms_init - .",
    ".popsection",
);

// `__ADDRESSABLE` side effect of EXPORT_SYMBOL_GPL and the initcall macro.
// These discard-section entries preserve upstream's force-reference semantics
// even though the oracle treats their compiler-unique labels as noise.
core::arch::global_asm!(
    ".pushsection .discard.addressable,\"a\",@progbits",
    "__UNIQUE_ID_addressable_kallsyms_init_579:",
    ".quad kallsyms_init",
    "__UNIQUE_ID_addressable_sprint_symbol_no_offset_577:",
    ".quad sprint_symbol_no_offset",
    "__UNIQUE_ID_addressable_sprint_symbol_build_id_576:",
    ".quad sprint_symbol_build_id",
    "__UNIQUE_ID_addressable_sprint_symbol_575:",
    ".quad sprint_symbol",
    ".popsection",
);

#[cfg(CONFIG_BPF_SYSCALL = "y")]
mod bpf_iter_ksym_impl {
    #![allow(non_camel_case_types)]

    //! CONFIG_BPF_SYSCALL iterator block. This branch is absent in the
    //! migration object and is cfg-exact rather than exercised there.

    use super::*;

    #[repr(C, align(8))]
    union bpf_md_ptr<T> {
        ptr: *mut T,
        bits: u64,
    }

    #[repr(C)]
    struct bpf_iter_meta {
        seq: bpf_md_ptr<bindings::seq_file>,
        session_id: u64,
        seq_num: u64,
    }

    #[repr(C)]
    struct bpf_iter__ksym {
        meta: bpf_md_ptr<bpf_iter_meta>,
        ksym: bpf_md_ptr<kallsym_iter>,
    }

    #[repr(C)]
    struct bpf_prog {
        _unused: [u8; 0],
    }

    #[repr(C)]
    struct btf {
        _unused: [u8; 0],
    }

    #[repr(C)]
    struct bpf_iter_aux_info {
        _unused: [u8; 0],
    }

    #[repr(C)]
    struct bpf_iter_link_info {
        _unused: [u8; 0],
    }

    #[repr(C)]
    struct bpf_link_info {
        _unused: [u8; 0],
    }

    #[repr(C)]
    struct bpf_func_proto {
        _unused: [u8; 0],
    }

    #[repr(C)]
    struct bpf_ctx_arg_aux {
        offset: u32,
        reg_type: u32,
        btf: *mut btf,
        btf_id: u32,
        ref_id: u32,
        refcounted: bool,
    }

    type bpf_iter_init_seq_priv_t =
        Option<unsafe extern "C" fn(*mut c_void, *mut bpf_iter_aux_info) -> c_int>;
    type bpf_iter_fini_seq_priv_t = Option<unsafe extern "C" fn(*mut c_void)>;

    #[repr(C)]
    struct bpf_iter_seq_info {
        seq_ops: *const bindings::seq_operations,
        init_seq_private: bpf_iter_init_seq_priv_t,
        fini_seq_private: bpf_iter_fini_seq_priv_t,
        seq_priv_size: u32,
    }

    // SAFETY: this mirrors an upstream immutable static descriptor. It is
    // initialized before registration and never mutated through Rust.
    unsafe impl Sync for bpf_iter_seq_info {}

    type bpf_iter_attach_target_t = Option<
        unsafe extern "C" fn(
            *mut bpf_prog,
            *mut bpf_iter_link_info,
            *mut bpf_iter_aux_info,
        ) -> c_int,
    >;
    type bpf_iter_detach_target_t = Option<unsafe extern "C" fn(*mut bpf_iter_aux_info)>;
    type bpf_iter_show_fdinfo_t = Option<
        unsafe extern "C" fn(*const bpf_iter_aux_info, *mut bindings::seq_file),
    >;
    type bpf_iter_fill_link_info_t = Option<
        unsafe extern "C" fn(*const bpf_iter_aux_info, *mut bpf_link_info) -> c_int,
    >;
    type bpf_iter_get_func_proto_t = Option<
        unsafe extern "C" fn(c_int, *const bpf_prog) -> *const bpf_func_proto,
    >;

    #[repr(C)]
    struct bpf_iter_reg {
        target: *const c_char,
        attach_target: bpf_iter_attach_target_t,
        detach_target: bpf_iter_detach_target_t,
        show_fdinfo: bpf_iter_show_fdinfo_t,
        fill_link_info: bpf_iter_fill_link_info_t,
        get_func_proto: bpf_iter_get_func_proto_t,
        ctx_arg_info_size: u32,
        feature: u32,
        ctx_arg_info: [bpf_ctx_arg_aux; 2],
        seq_info: *const bpf_iter_seq_info,
    }

    const _: () = {
        assert!(core::mem::size_of::<bpf_iter_meta>() == 0x18);
        assert!(core::mem::size_of::<bpf_iter__ksym>() == 0x10);
        assert!(core::mem::size_of::<bpf_ctx_arg_aux>() == 0x20);
        assert!(core::mem::offset_of!(bpf_ctx_arg_aux, btf) == 8);
        assert!(core::mem::offset_of!(bpf_ctx_arg_aux, btf_id) == 0x10);
        assert!(core::mem::size_of::<bpf_iter_seq_info>() == 0x20);
        assert!(core::mem::offset_of!(bpf_iter_reg, ctx_arg_info) == 0x38);
        assert!(core::mem::offset_of!(bpf_iter_reg, seq_info) == 0x78);
        assert!(core::mem::size_of::<bpf_iter_reg>() == 0x80);
    };

    unsafe extern "C" {
        fn bpf_iter_get_info(meta: *mut c_void, in_stop: bool) -> *mut c_void;
        fn bpf_iter_run_prog(prog: *mut c_void, ctx: *mut c_void) -> c_int;
        fn bpf_iter_reg_target(reg_info: *const c_void) -> c_int;
    }

    const BPF_ITER_RESCHED: u32 = 1;
    const PTR_TO_BTF_ID_OR_NULL: u32 = 0x100 | 16;

    unsafe fn ksym_prog_seq_show(m: *mut bindings::seq_file, in_stop: bool) -> c_int {
        // SAFETY: seq/bpf iterator callback contract; ctx is stack-owned for
        // the synchronous BPF program invocation.
        unsafe {
            let mut meta = bpf_iter_meta {
                seq: bpf_md_ptr { ptr: m },
                session_id: 0,
                seq_num: 0,
            };
            let prog = bpf_iter_get_info((&mut meta as *mut bpf_iter_meta).cast::<c_void>(), in_stop);
            if prog.is_null() {
                return 0;
            }
            let mut ctx = bpf_iter__ksym {
                meta: bpf_md_ptr { ptr: &mut meta },
                ksym: bpf_md_ptr {
                    ptr: if m.is_null() {
                        core::ptr::null_mut()
                    } else {
                        (*m).private.cast::<kallsym_iter>()
                    },
                },
            };
            bpf_iter_run_prog(prog, (&mut ctx as *mut bpf_iter__ksym).cast::<c_void>())
        }
    }

    unsafe extern "C" fn bpf_iter_ksym_seq_show_impl(
        m: *mut bindings::seq_file,
        _p: *mut c_void,
    ) -> c_int {
        // SAFETY: callback contract.
        unsafe { ksym_prog_seq_show(m, false) }
    }

    unsafe extern "C" fn bpf_iter_ksym_seq_stop_impl(
        m: *mut bindings::seq_file,
        p: *mut c_void,
    ) {
        // SAFETY: callback contract.
        unsafe {
            if p.is_null() {
                ksym_prog_seq_show(m, true);
            } else {
                s_stop_impl(m, p);
            }
        }
    }

    static BPF_ITER_KSYM_OPS: bindings::seq_operations = bindings::seq_operations {
        start: Some(s_start_impl),
        stop: Some(bpf_iter_ksym_seq_stop_impl),
        next: Some(s_next_impl),
        show: Some(bpf_iter_ksym_seq_show_impl),
    };

    unsafe extern "C" fn bpf_iter_ksym_init_impl(
        priv_data: *mut c_void,
        _aux: *mut bpf_iter_aux_info,
    ) -> c_int {
        // SAFETY: BPF iterator infrastructure supplies kallsym_iter-sized
        // private storage.
        unsafe {
            let iter = priv_data.cast::<kallsym_iter>();
            reset_iter(iter, 0);
            (*iter).show_value = c_int::from(bindings::kallsyms_show_value(current_cred()));
            0
        }
    }

    /// x86 `current_cred()` composition for the BPF-enabled configuration.
    #[inline(always)]
    unsafe fn current_cred() -> *const bindings::cred {
        let task: *mut bindings::task_struct;
        // SAFETY: `%gs:const_current_task` is the x86 current-task percpu
        // alias used by upstream's current composition.
        unsafe {
            // `rcu_dereference_protected(current->cred, 1)` still performs the
            // first debug_lockdep_rcu_enabled() half of RCU_LOCKDEP_WARN when
            // PROVE_RCU is enabled; the constant-true protection predicate
            // then short-circuits the warning body.
            #[cfg(CONFIG_PROVE_RCU)]
            {
                debug_lockdep_rcu_enabled_inline();
            }
            core::arch::asm!(
                "movq %gs:const_current_task(%rip), {out}",
                out = out(reg) task,
                options(att_syntax, nostack),
            );
            (*task).cred
        }
    }

    /// DEFINE_BPF_ITER_FUNC(ksym, ...): init-text dummy implementation.
    #[link_section = ".init.text"]
    #[no_mangle]
    unsafe extern "C" fn bpf_iter_ksym(
        _meta: *mut bpf_iter_meta,
        _ksym: *mut kallsym_iter,
    ) -> c_int {
        0
    }

    static KSYM_ITER_SEQ_INFO: bpf_iter_seq_info = bpf_iter_seq_info {
        seq_ops: &raw const BPF_ITER_KSYM_OPS,
        init_seq_private: Some(bpf_iter_ksym_init_impl),
        fini_seq_private: None,
        seq_priv_size: core::mem::size_of::<kallsym_iter>() as u32,
    };

    static mut KSYM_ITER_REG_INFO: bpf_iter_reg = bpf_iter_reg {
        target: c"ksym".as_ptr().cast::<c_char>(),
        attach_target: None,
        detach_target: None,
        show_fdinfo: None,
        fill_link_info: None,
        get_func_proto: None,
        ctx_arg_info_size: 1,
        feature: BPF_ITER_RESCHED,
        ctx_arg_info: [
            bpf_ctx_arg_aux {
                offset: core::mem::offset_of!(bpf_iter__ksym, ksym) as u32,
                reg_type: PTR_TO_BTF_ID_OR_NULL,
                btf: core::ptr::null_mut(),
                btf_id: 0,
                ref_id: 0,
                refcounted: false,
            },
            bpf_ctx_arg_aux {
                offset: 0,
                reg_type: 0,
                btf: core::ptr::null_mut(),
                btf_id: 0,
                ref_id: 0,
                refcounted: false,
            },
        ],
        seq_info: &raw const KSYM_ITER_SEQ_INFO,
    };

    #[cfg(CONFIG_DEBUG_INFO_BTF)]
    #[allow(non_upper_case_globals)]
    unsafe extern "C" {
        static btf_ksym_iter_id: u32;
    }

    // With CONFIG_DEBUG_INFO_BTF, BTF_ID_LIST_SINGLE creates the list label
    // followed by the resolve_btfids-recognized struct/kallsym_iter entry (allyes counter/line suffix 1422872).
    #[cfg(CONFIG_DEBUG_INFO_BTF)]
    core::arch::global_asm!(
        ".pushsection .BTF_ids,\"a\",@progbits",
        ".local btf_ksym_iter_id",
        "btf_ksym_iter_id:",
        ".local __BTF_ID__struct__kallsym_iter__1422872",
        ".type __BTF_ID__struct__kallsym_iter__1422872, STT_OBJECT",
        ".size __BTF_ID__struct__kallsym_iter__1422872, 4",
        "__BTF_ID__struct__kallsym_iter__1422872:",
        ".zero 4",
        ".popsection",
    );

    // Without BTF debug info the upstream macro degrades to one zeroed u32.
    #[cfg(not(CONFIG_DEBUG_INFO_BTF))]
    static mut BTF_KSYM_ITER_ID: [u32; 1] = [0];

    unsafe fn first_btf_ksym_iter_id() -> u32 {
        #[cfg(CONFIG_DEBUG_INFO_BTF)]
        // SAFETY: read-only access to the resolve_btfids-generated list word.
        unsafe {
            btf_ksym_iter_id
        }
        #[cfg(not(CONFIG_DEBUG_INFO_BTF))]
        // SAFETY: single-word immutable-after-initialization fallback storage,
        // exactly the upstream no-DEBUG_INFO_BTF macro expansion.
        unsafe {
            BTF_KSYM_ITER_ID[0]
        }
    }

    #[link_section = ".init.text"]
    unsafe extern "C" fn bpf_ksym_iter_register_impl() -> c_int {
        // SAFETY: registration mutates the static registration record during
        // late init, exactly as upstream.
        unsafe {
            KSYM_ITER_REG_INFO.ctx_arg_info[0].btf_id = first_btf_ksym_iter_id();
            bpf_iter_reg_target((&raw const KSYM_ITER_REG_INFO).cast::<c_void>())
        }
    }

    core::arch::global_asm!(
        ".type bpf_ksym_iter_register,@function",
        ".set bpf_ksym_iter_register, {register_impl}",
        ".pushsection .initcall7.init,\"a\",@progbits",
        "__initcall__kmod_kallsyms__1422_880_bpf_ksym_iter_register7:",
        ".long bpf_ksym_iter_register - .",
        ".popsection",
        ".pushsection .discard.addressable,\"a\",@progbits",
        "__UNIQUE_ID_addressable_bpf_ksym_iter_register_1423:",
        ".quad bpf_ksym_iter_register",
        ".popsection",
        ".type bpf_iter_ksym_seq_show,@function",
        ".set bpf_iter_ksym_seq_show, {seq_show}",
        ".type bpf_iter_ksym_seq_stop,@function",
        ".set bpf_iter_ksym_seq_stop, {seq_stop}",
        ".type bpf_iter_ksym_init,@function",
        ".set bpf_iter_ksym_init, {init}",
        ".type bpf_iter_ksym_ops,@object",
        ".set bpf_iter_ksym_ops, {ops}",
        ".type ksym_iter_seq_info,@object",
        ".set ksym_iter_seq_info, {seq_info}",
        ".type ksym_iter_reg_info,@object",
        ".set ksym_iter_reg_info, {reg_info}",
        seq_show = sym bpf_iter_ksym_seq_show_impl,
        seq_stop = sym bpf_iter_ksym_seq_stop_impl,
        init = sym bpf_iter_ksym_init_impl,
        ops = sym BPF_ITER_KSYM_OPS,
        seq_info = sym KSYM_ITER_SEQ_INFO,
        reg_info = sym KSYM_ITER_REG_INFO,
        register_impl = sym bpf_ksym_iter_register_impl,
    );
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(kallsyms_rust)]
mod tests {
    use super::*;

    unsafe extern "C" fn count_symbols(
        data: *mut c_void,
        _name: *const c_char,
        _addr: c_ulong,
    ) -> c_int {
        // SAFETY: the callback data is the test's usize counter and lives for
        // the entire synchronous iteration.
        unsafe {
            let count = data.cast::<usize>();
            *count = (*count).wrapping_add(1);
        }
        0
    }

    struct MatchState {
        first_address: c_ulong,
        count: usize,
    }

    unsafe extern "C" fn count_match(data: *mut c_void, address: c_ulong) -> c_int {
        // SAFETY: the callback data is the test's MatchState and lives for the
        // entire synchronous iteration.
        unsafe {
            let state = data.cast::<MatchState>();
            if (*state).count == 0 {
                (*state).first_address = address;
            }
            (*state).count = (*state).count.wrapping_add(1);
        }
        0
    }

    fn buf_has_text(buf: &[c_char; KSYM_NAME_LEN]) -> bool {
        buf[0] != 0
    }

    #[test]
    fn empty_name_lookup_is_zero() {
        // SAFETY: the literal is a valid NUL-terminated string.
        unsafe {
            assert_eq!(
                kallsyms_lookup_name(c"".as_ptr().cast::<c_char>()),
                0 as c_ulong
            );
        }
    }

    #[test]
    fn core_symbol_roundtrip() {
        // SAFETY: all output buffers are live writable storage and the input
        // literal is NUL-terminated. The queried global text symbol is part of
        // the integrated kernel's generated kallsyms table.
        unsafe {
            let name = c"kallsyms_lookup_name".as_ptr().cast::<c_char>();
            let address = kallsyms_lookup_name(name);
            assert_ne!(address, 0 as c_ulong);

            let mut size: c_ulong = 0;
            let mut offset: c_ulong = 0;
            assert_eq!(
                kallsyms_lookup_size_offset(address, &mut size, &mut offset),
                1
            );
            assert_eq!(offset, 0 as c_ulong);
            assert_ne!(size, 0 as c_ulong);

            let mut symname = [0 as c_char; KSYM_NAME_LEN];
            assert_eq!(lookup_symbol_name(address, symname.as_mut_ptr()), 0);
            assert!(buf_has_text(&symname));
            assert_eq!(kallsyms_lookup_name(symname.as_ptr()), address);

            let mut lookupbuf = [0 as c_char; KSYM_NAME_LEN];
            let mut modname: *mut c_char = core::ptr::null_mut();
            let result = kallsyms_lookup(
                address,
                &mut size,
                &mut offset,
                &mut modname,
                lookupbuf.as_mut_ptr(),
            );
            assert_eq!(result as usize, lookupbuf.as_ptr() as usize);
            assert!(modname.is_null());
            assert!(buf_has_text(&lookupbuf));
        }
    }

    #[test]
    fn on_each_symbol_visits_generated_count() {
        let mut count = 0usize;
        // SAFETY: count outlives the synchronous callback iteration.
        unsafe {
            assert_eq!(
                kallsyms_on_each_symbol(
                    Some(count_symbols),
                    (&mut count as *mut usize).cast::<c_void>(),
                ),
                0
            );
            assert_eq!(count, num_syms() as usize);
        }
    }

    #[test]
    fn match_iteration_finds_lookup_name() {
        // SAFETY: the input literal is NUL-terminated and state outlives the
        // synchronous callback iteration.
        unsafe {
            let name = c"kallsyms_lookup_name".as_ptr().cast::<c_char>();
            let expected = kallsyms_lookup_name(name);
            assert_ne!(expected, 0 as c_ulong);
            let mut state = MatchState {
                first_address: 0,
                count: 0,
            };
            assert_eq!(
                kallsyms_on_each_match_symbol(
                    Some(count_match),
                    name,
                    (&mut state as *mut MatchState).cast::<c_void>(),
                ),
                0
            );
            assert_ne!(state.count, 0);
            assert_eq!(state.first_address, expected);
        }
    }

    #[test]
    fn sprint_zero_falls_back_to_hex_address() {
        let mut buffer = [0 as c_char; 64];
        // SAFETY: buffer is writable and far larger than the fixed fallback
        // string. Address zero is outside every migration-config symbol area.
        unsafe {
            let len = sprint_symbol(buffer.as_mut_ptr(), 0);
            assert_eq!(len, 3);
            assert_eq!(buffer[0], b'0');
            assert_eq!(buffer[1], b'x');
            assert_eq!(buffer[2], b'0');
            assert_eq!(buffer[3], 0);
        }
    }

    #[test]
    fn sprint_and_backtrace_emit_text() {
        // SAFETY: both buffers are writable sprint destinations and the input
        // literal is NUL-terminated.
        unsafe {
            let address = kallsyms_lookup_name(c"kallsyms_lookup_name".as_ptr().cast::<c_char>());
            assert_ne!(address, 0 as c_ulong);

            let mut direct = [0 as c_char; KSYM_NAME_LEN];
            let len = sprint_symbol(direct.as_mut_ptr(), address);
            assert!(len > 0);
            assert!(buf_has_text(&direct));

            let mut backtrace = [0 as c_char; KSYM_NAME_LEN];
            let bt_len = sprint_backtrace(backtrace.as_mut_ptr(), address.wrapping_add(1));
            assert!(bt_len > 0);
            assert!(buf_has_text(&backtrace));
        }
    }
}
