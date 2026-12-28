// SPDX-License-Identifier: GPL-2.0
//! Composition-fidelity migration of `lib/usercopy.c` for the x86-64 oracle
//! configuration.
//!
//! The upstream C file is small, but almost none of its compiled meaning is a
//! plain memory access: the copy engine is the x86 `rep movsb` /
//! `rep_movs_alternative` alternative, user-access windows are SMAP
//! alternatives, the speculation barrier is an LFENCE alternative, invalid
//! accesses recover through `__ex_table`, and `USER_PTR_MAX` is a
//! runtime-patched immediate. Those control-transfer and patching contracts
//! are part of the implementation, not optional architecture glue.
//!
//! Stable Rust cannot express the required exception-table control flow as an
//! ordinary load or store: the fault handler changes RIP directly to the
//! kernel fixup label, and the kernel rustc feature whitelist does not permit
//! `asm_goto_with_outputs`. Splitting the primitives into `rust_helper_*`
//! functions would both add a non-oracle interface and hide the migration's
//! central logic. The three exported functions are therefore naked Rust
//! functions whose assembly explicitly composes the complete upstream logic:
//! address masking/access validation, alternatives metadata, exception-table
//! metadata, residual-count handling, copy-from zero padding, and the aligned
//! word-at-a-time zero scan. No copy or scan logic is delegated to a helper.
//!
//! Config-resolution notes verified against the oracle: `might_fault()`,
//! usercopy fault injection, and the instrumentation hooks compile to no
//! instructions in this configuration. x86 `can_do_masked_user_access()` is
//! constant true, so `_copy_from_user()` uses `mask_user_address()` rather
//! than the `access_ok()+barrier_nospec()` fallback. `_copy_to_user()` uses
//! the upstream `access_ok()` range test. The exception-table type here is
//! `EX_TYPE_UACCESS` (3); `EX_TYPE_ZEROPAD` (20) belongs to the separate
//! `load_unaligned_zeropad()` primitive and is not what this oracle emits.

use kernel::ffi::{c_int, c_ulong, c_void};

/// Expand one x86 `ALTERNATIVE` exactly as the kernel assembly macros do.
///
/// The records are 14-byte `struct alt_instr` entries. Feature values used at
/// the call sites are taken from `arch/x86/include/asm/cpufeatures.h` and
/// `alternative.h` in the integration tree:
///
/// - `X86_FEATURE_SMAP`: `0x134`;
/// - `X86_FEATURE_LFENCE_RDTSC`: `0x282`;
/// - `ALT_NOT(X86_FEATURE_FSRM)`: `0x10244` (feature `0x244` plus the NOT
///   flag in the upper 16 bits).
///
/// The `.skip` expression is the upstream padding calculation: the original
/// instruction window is padded with `0x90` up to the replacement length. The
/// `.discard.annotate_data` record is `ANNOTYPE_DATA_SPECIAL` (1), required by
/// objtool's special-section handling. Numeric labels are local to each macro
/// expansion and may therefore be reused safely, just as in the C macro.
macro_rules! x86_alternative {
    ($old:literal, $new:literal, $feature:literal) => {
        concat!(
            "771:\n",
            $old,
            "\n",
            "772:\n",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n",
            ".pushsection .altinstructions,\"aM\",@progbits,14\n",
            ".long 771b - .\n",
            ".long 774f - .\n",
            ".4byte ",
            $feature,
            "\n",
            ".byte 773b-771b\n",
            ".byte 775f-774f\n",
            ".popsection\n",
            ".pushsection .altinstr_replacement,\"ax\"\n",
            "912:\n",
            ".pushsection .discard.annotate_data,\"M\",@progbits,8\n",
            ".long 912b - ., 1\n",
            ".popsection\n",
            "774:\n",
            $new,
            "\n",
            "775:\n",
            ".popsection",
        )
    };
}

/// Emit one 12-byte x86 exception-table record of type `EX_TYPE_UACCESS` (3).
///
/// The first two words are self-relative offsets from their own locations to
/// the faulting instruction and to its fixup target. This is the exact
/// `_ASM_EXTABLE_UA` layout: three u32 words, with the type in the third word.
macro_rules! x86_extable_uaccess {
    ($insn:literal, $fixup:literal) => {
        concat!(
            ".pushsection __ex_table,\"aM\",@progbits,12\n",
            ".balign 4\n",
            ".long ",
            $insn,
            " - .\n",
            ".long ",
            $fixup,
            " - .\n",
            ".long 3\n",
            ".popsection",
        )
    };
}

/// Emit x86's runtime-patched `USER_PTR_MAX` immediate load.
///
/// The immediate is the upstream placeholder `0x0123456789abcdef`. The label
/// is after the 10-byte `mov r64,imm64`; subtracting 8 therefore records the
/// address of the immediate itself in `runtime_ptr_USER_PTR_MAX`, matching
/// `RUNTIME_CONST_PTR`/`runtime_const_ptr()` exactly.
macro_rules! runtime_const_user_ptr_max {
    ($reg:literal) => {
        concat!(
            "mov ",
            $reg,
            ", 0x0123456789abcdef\n",
            "200:\n",
            ".pushsection runtime_ptr_USER_PTR_MAX,\"a\"\n",
            ".long 200b - 8 - .\n",
            ".popsection",
        )
    };
}

/// Out-of-line copy from user memory, with zero padding of the uncopied tail.
///
/// This is the complete upstream `_inline_copy_from_user()` composition for
/// the oracle configuration. The source is first clamped with
/// `mask_user_address()`. The copy is `rep movsb` in the baseline instruction
/// stream and may be patched to `call rep_movs_alternative` on CPUs without
/// FSRM. The instruction window is bracketed by SMAP alternatives. A fault in
/// the copy resumes after the copy instruction with `rcx` holding the
/// uncopied byte count, exactly as the x86 exception-table contract requires.
/// A nonzero residual zeroes `res` bytes at `to + (n - res)` through the
/// kernel's `memset` and returns `res`; otherwise it returns zero.
///
/// # Safety
///
/// The ABI and memory-safety contract are the upstream `_copy_from_user()`
/// contract: `to` must name a kernel writable range of `n` bytes and `from`
/// is a user address. User-memory faults are represented in the return value;
/// invalid kernel memory remains invalid. This function may only be used in a
/// context in which the kernel user-access rules permit the copy.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn _copy_from_user(
    to: *mut c_void,
    from: *const c_void,
    n: c_ulong,
) -> c_ulong {
    core::arch::naked_asm!(
        "endbr64",
        "push rbx",
        "mov r8, rdi",
        runtime_const_user_ptr_max!("rax"),
        // cmp/cmova implements mask_user_address(): if the source is above
        // USER_PTR_MAX, replace it with USER_PTR_MAX so every dense access
        // faults in a controlled way.
        "cmp rsi, rax",
        "cmova rsi, rax",
        x86_alternative!("", "stac", "0x134"),
        "mov rcx, rdx",
        "20:",
        x86_alternative!("rep movsb", "call rep_movs_alternative", "0x10244"),
        "21:",
        x86_extable_uaccess!("20b", "21b"),
        // The oracle's scheduler moves the residual-count save before the
        // clac alternative. This register move has no memory or flag effect,
        // so this is the same program order for the user-access window.
        "mov rbx, rcx",
        x86_alternative!("", "clac", "0x134"),
        "test rcx, rcx",
        "jne 30f",
        "31:",
        "mov rax, rbx",
        "pop rbx",
        "ret",
        "30:",
        // memset(to + (n - res), 0, res), then return res.
        "sub rdx, rbx",
        "add r8, rdx",
        "mov rdi, r8",
        "xor esi, esi",
        "mov rdx, rbx",
        "call memset",
        "jmp 31b",
    );
}

/// Out-of-line copy to user memory.
///
/// This is the upstream `_inline_copy_to_user()` composition for the oracle
/// configuration. The widened end address `to + n` must neither wrap below
/// `to` nor exceed `USER_PTR_MAX`. A valid range enters the same
/// SMAP-protected alternative copy sequence as the from-user path; an invalid
/// range skips it with `rcx` still equal to `n`. The exception-table fixup is
/// the instruction after the copy window, so the architecture residual count
/// in `rcx` becomes the return value on both complete and partial copies.
///
/// # Safety
///
/// The ABI and memory-safety contract are the upstream `_copy_to_user()`
/// contract: `from` must name a kernel readable range of `n` bytes and `to`
/// is a user address. User-memory faults are represented in the return value;
/// invalid kernel memory remains invalid.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn _copy_to_user(
    to: *mut c_void,
    from: *const c_void,
    n: c_ulong,
) -> c_ulong {
    core::arch::naked_asm!(
        "endbr64",
        "mov rcx, rdx",
        "lea rax, [rdx + rdi]",
        runtime_const_user_ptr_max!("rdx"),
        // __access_ok(): end >= start && end <= USER_PTR_MAX, with
        // wraparound deliberately detected by the first unsigned compare.
        "cmp rax, rdi",
        "jb 30f",
        "cmp rax, rdx",
        "ja 30f",
        x86_alternative!("", "stac", "0x134"),
        "20:",
        x86_alternative!("rep movsb", "call rep_movs_alternative", "0x10244"),
        "21:",
        x86_extable_uaccess!("20b", "21b"),
        x86_alternative!("", "clac", "0x134"),
        "30:",
        "mov rax, rcx",
        "ret",
    );
}

/// Check whether a userspace buffer contains only zero bytes.
///
/// The implementation is the upstream word-at-a-time scan, including the
/// intentionally widened access window: `from` is rounded down to an
/// unsigned-long boundary and `size` is increased by the same alignment
/// amount before `user_access_begin()` validates it. The first loaded word is
/// shifted to discard bytes before the original unaligned address. Complete
/// words are scanned in the loop. When fewer than eight bytes remain, the
/// final word is masked with the little-endian `aligned_byte_mask()` algebra
/// so bytes after the requested range do not affect the result.
///
/// Both user-word loads carry `EX_TYPE_UACCESS` records whose fixup target is
/// the shared fault epilogue. On a load fault, `eax` still contains `-EFAULT`
/// from the access-check prologue; the epilogue closes the user-access window
/// and returns that value. Successful completion returns the C tri-state in
/// `eax`: 0 for nonzero data, 1 for all-zero input (including zero length),
/// or `-EFAULT` for an access failure.
///
/// # Safety
///
/// `from` is interpreted as a userspace pointer under the upstream
/// `check_zeroed_user()` contract. The implementation deliberately performs
/// the same aligned word reads as upstream, including padding bytes in the
/// first and final machine words after the widened range has passed the
/// access check.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn check_zeroed_user(from: *const c_void, size: usize) -> c_int {
    core::arch::naked_asm!(
        "endbr64",
        "test rsi, rsi",
        "je 80f",
        // align = (uintptr_t)from % sizeof(unsigned long);
        // from -= align; size += align;
        "mov ecx, edi",
        "and ecx, 7",
        "sub rdi, rcx",
        "add rsi, rcx",
        // user_access_begin(): validate the widened end, then STAC and the
        // speculation barrier. eax is preloaded with -EFAULT and is preserved
        // until either an access-check exit or a load-fixup exit needs it.
        "lea rdx, [rsi + rdi]",
        runtime_const_user_ptr_max!("r8"),
        "mov eax, -14",
        "cmp rdx, rdi",
        "jb 82f",
        "cmp rdx, r8",
        "ja 82f",
        x86_alternative!("", "stac", "0x134"),
        x86_alternative!("", "lfence", "0x282"),
        // unsafe_get_user(val, (unsigned long __user *)from, err_fault)
        "20:",
        "mov rdx, qword ptr [rdi]",
        x86_extable_uaccess!("20b", "83f"),
        // if (align) val &= ~aligned_byte_mask(align). On little-endian
        // x86-64 the compiler's shift-right/shift-left pair is the exact
        // algebra: align has already been scaled to bits in ecx.
        "shl ecx, 3",
        "shr rdx, cl",
        "shl rdx, cl",
        "cmp rsi, 9",
        "jb 50f",
        "add rdi, 8",
        "40:",
        "test rdx, rdx",
        "jne 70f",
        "30:",
        "mov rdx, qword ptr [rdi]",
        // The loop load's asm-goto edge enters the shared fault epilogue
        // directly; only the first load uses the compiler's jump-threading
        // trampoline at 83. This distinction is visible in the oracle's
        // __ex_table relocations even though both paths are equivalent.
        x86_extable_uaccess!("30b", "81f"),
        "add rsi, -8",
        "add rdi, 8",
        "cmp rsi, 8",
        "ja 40b",
        "50:",
        "cmp rsi, 8",
        "je 60f",
        // if (size < sizeof(long)) val &= aligned_byte_mask(size).
        // (1UL << (size * 8)) - 1 is emitted as ~( -1UL << (size * 8)),
        // avoiding the undefined word-width shift while preserving the exact
        // upstream mask for size in 1..7.
        "shl esi, 3",
        "mov rax, -1",
        "mov ecx, esi",
        "shl rax, cl",
        "not rax",
        "and rdx, rax",
        "60:",
        x86_alternative!("", "clac", "0x134"),
        "xor eax, eax",
        "test rdx, rdx",
        "sete al",
        "ret",
        "70:",
        // The compiler represents a known-nonzero val with edx=1 on this
        // out-of-line branch, then reuses the common test/sete epilogue.
        "mov edx, 1",
        "jmp 60b",
        "80:",
        "mov eax, 1",
        "ret",
        "81:",
        // Fault epilogue: close the user-access window before returning the
        // -EFAULT already present in eax.
        x86_alternative!("", "clac", "0x134"),
        "82:",
        "ret",
        "83:",
        "jmp 81b",
    );
}

// rustc emits the first top-level `global_asm!` item first and subsequent
// items in reverse source order. The invocations below are therefore ordered
// so that the emitted `.export_symbol` records are in the same order as the
// oracle's C `EXPORT_SYMBOL()` lines: from-user, to-user, check-zeroed.
kernel::export_c_symbol!(_copy_from_user);
kernel::export_c_symbol!(check_zeroed_user);
kernel::export_c_symbol!(_copy_to_user);

// `EXPORT_SYMBOL()` in C also creates one discarded addressable reference per
// exported symbol. Recreate those references explicitly; they keep the symbol
// visible to the same link/modpost machinery without becoming runtime data.
core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable__copy_from_user_237,@object",
    "__UNIQUE_ID_addressable__copy_from_user_237:",
    ".quad _copy_from_user",
    ".size __UNIQUE_ID_addressable__copy_from_user_237,8",
    ".type __UNIQUE_ID_addressable__copy_to_user_238,@object",
    "__UNIQUE_ID_addressable__copy_to_user_238:",
    ".quad _copy_to_user",
    ".size __UNIQUE_ID_addressable__copy_to_user_238,8",
    ".type __UNIQUE_ID_addressable_check_zeroed_user_239,@object",
    "__UNIQUE_ID_addressable_check_zeroed_user_239:",
    ".quad check_zeroed_user",
    ".size __UNIQUE_ID_addressable_check_zeroed_user_239,8",
    ".popsection",
);

// rustc emits naked-function bodies in a `.text` input section with only
// four-byte alignment. The oracle translation unit's `.text` input section is
// 16-byte aligned, which also preserves the intended function placement when
// the linker concatenates input sections. This empty directive changes only
// the section alignment requirement; it emits no bytes here.
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".popsection",
);
