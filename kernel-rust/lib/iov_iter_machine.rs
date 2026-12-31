// SPDX-License-Identifier: GPL-2.0-only
//! Machine and header-inline composition for the genuine `lib/iov_iter.c`
//! Rust port.
//!
//! This component contains the exact x86-64 contracts that stable Rust cannot
//! express as ordinary memory operations: runtime-patched `USER_PTR_MAX`,
//! SMAP and LFENCE alternatives, `rep movsb`/`rep stosb` user-copy engines
//! with EX_TYPE_UACCESS exception records, RCU/preempt entry points, direct
//! map/vmemmap arithmetic, folio queue layout access, and XArray slot access.
//! These are implementation primitives, not helper shims: the instruction
//! windows and metadata are emitted here in the same object.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

pub(crate) const PAGE_SHIFT: u32 = 12;
pub(crate) const PAGE_SIZE: usize = 1 << PAGE_SHIFT;
pub(crate) const PAGE_MASK: usize = PAGE_SIZE - 1;
pub(crate) const MAX_RW_COUNT: usize = 0x7fff_f000;
pub(crate) const UIO_MAXIOV: c_ulong = 1024;
pub(crate) const READ: c_uint = 0;
pub(crate) const ITER_DEST: c_uint = 0;
pub(crate) const ITER_UBUF: u8 = 0;
pub(crate) const ITER_IOVEC: u8 = 1;
pub(crate) const ITER_BVEC: u8 = 2;
pub(crate) const ITER_KVEC: u8 = 3;
pub(crate) const ITER_FOLIOQ: u8 = 4;
pub(crate) const ITER_XARRAY: u8 = 5;
pub(crate) const ITER_DISCARD: u8 = 6;
pub(crate) const EFAULT: c_long = 14;
pub(crate) const ENOMEM: c_long = 12;
pub(crate) const EINVAL: c_long = 22;
pub(crate) const EIO: c_long = 5;
pub(crate) const MAX_ERRNO: usize = 4095;
pub(crate) const FOLL_WRITE: c_uint = 1;
pub(crate) const FOLL_NOFAULT: c_uint = 32;
pub(crate) const FOLL_PCI_P2PDMA: c_uint = 1024;
pub(crate) const ITER_ALLOW_P2PDMA: c_uint = 1;
pub(crate) const GFP_KERNEL: bindings::gfp_t = bindings::GFP_KERNEL;
pub(crate) const NUMA_NO_NODE: c_int = -1;
pub(crate) const SIZEOF_STRUCT_PAGE: usize = 64;
pub(crate) const START_KERNEL_MAP: usize = 0xffff_8000_0000_0000;
pub(crate) const PG_HEAD_BIT: c_ulong = 1 << 6;
pub(crate) const PGTY_SLAB: c_uint = 0xf5;
pub(crate) const PGTY_LARGE_KMALLOC: c_uint = 0xf8;
pub(crate) const FOLIO_BATCH_SIZE: c_uint = 31;
pub(crate) const XA_CHUNK_MASK: usize = 63;
pub(crate) const XAS_RESTART: usize = 3;
pub(crate) const XA_RETRY_ENTRY: usize = (256usize << 2) | 2;
pub(crate) const XA_ZERO_ENTRY: usize = (257usize << 2) | 2;
pub(crate) const FOLIO_REFCOUNT_OFF: usize = 0x34;
pub(crate) const TASK_PAGEFAULT_DISABLED_OFF: usize = 0x79c;

// ---------------------------------------------------------------------------
// x86 alternative/runtime-const/exception-table assembly fragments.
// ---------------------------------------------------------------------------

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

/// Upstream `BUG()` in this configuration: a bare UD2 with the same
/// unreachable control-flow contract. Diagnostic bug-table generation is off.
#[inline(always)]
pub(crate) unsafe fn bug() -> ! {
    unsafe {
        core::arch::asm!("ud2", options(noreturn, nostack));
    }
}

/// Warning macros have no diagnostic edge with CONFIG_BUG/CONFIG_GENERIC_BUG
/// inactive, but the condition remains the value returned to upstream control
/// flow.
#[inline(always)]
pub(crate) fn warn_on(condition: bool) -> bool {
    condition
}

/// x86-64 unsigned division with the exact C/hardware #DE contract for a zero
/// divisor. Using Rust `/` would create a panic interface absent from C.
#[inline(always)]
pub(crate) fn udiv64(dividend: usize, divisor: usize) -> usize {
    let quotient: usize;
    unsafe {
        core::arch::asm!(
            "div {divisor}",
            inout("rax") dividend => quotient,
            inout("rdx") 0u64 => _,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    quotient
}

/// `DIV_ROUND_UP(n, d)` in wrapping size_t arithmetic.
#[inline(always)]
pub(crate) fn div_round_up(n: usize, d: usize) -> usize {
    udiv64(n.wrapping_add(d).wrapping_sub(1), d)
}

/// Compiler barrier with no machine instructions.
#[inline(always)]
pub(crate) fn compiler_barrier() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// Kernel memcpy composition for variable-sized objects: x86 `rep movsb`.
#[inline(always)]
pub(crate) unsafe fn rep_movsb(dst: *mut c_void, src: *const c_void, len: usize) {
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rsi") src => _,
            options(nostack, att_syntax),
        );
    }
}

/// Kernel memset composition for variable-sized objects: x86 `rep stosb`.
#[inline(always)]
pub(crate) unsafe fn rep_stosb(dst: *mut c_void, value: usize, len: usize) {
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rax") value => _,
            options(nostack, att_syntax),
        );
    }
}

/// Runtime-patched USER_PTR_MAX load. The section entry names the immediate
/// byte location exactly as RUNTIME_CONST_PTR does.
#[inline(always)]
pub(crate) unsafe fn user_ptr_max() -> usize {
    let out: usize;
    unsafe {
        core::arch::asm!(
            "movabs $0x123456789abcdef, {out}",
            "200:",
            ".pushsection runtime_ptr_USER_PTR_MAX,\"a\"",
            ".long 200b - 8 - .",
            ".popsection",
            out = lateout(reg) out,
            options(nostack, att_syntax),
        );
    }
    out
}

/// Exact x86 `__access_ok` range test. Addition is wrapping unsigned machine
/// arithmetic; a wrap makes the range invalid.
#[no_mangle]
pub unsafe extern "C" fn __access_ok(ptr: *const c_void, size: c_ulong) -> bool {
    let start = ptr as usize;
    let end = start.wrapping_add(size as usize);
    end >= start && end <= unsafe { user_ptr_max() }
}

/// x86 masked user address: addresses above USER_PTR_MAX are replaced by
/// USER_PTR_MAX so the dense copy faults in controlled form.
#[inline(always)]
pub(crate) unsafe fn mask_user_address(addr: *const c_void) -> *const c_void {
    let mut value = addr as usize;
    let max = unsafe { user_ptr_max() };
    unsafe {
        core::arch::asm!(
            "cmp {max}, {value}",
            "cmova {max}, {value}",
            max = in(reg) max,
            value = inout(reg) value,
            options(nostack, att_syntax),
        );
    }
    value as *const c_void
}

#[inline(always)]
pub(crate) unsafe fn stac() {
    unsafe {
        core::arch::asm!(
            x86_alternative!("", "stac", "0x134"),
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
pub(crate) unsafe fn clac() {
    unsafe {
        core::arch::asm!(
            x86_alternative!("", "clac", "0x134"),
            options(nostack, att_syntax),
        );
    }
}

/// copy_user_generic(): the inverse-FSRM rep-movs alternative and one
/// EX_TYPE_UACCESS entry. RCX is the architectural residual count.
#[inline(always)]
pub(crate) unsafe fn copy_user_generic(
    to: *mut c_void,
    from: *const c_void,
    len: c_ulong,
) -> c_ulong {
    let mut len_inout = len;
    let to_inout = to as c_ulong;
    let from_inout = from as c_ulong;
    unsafe {
        core::arch::asm!(
            "1:",
            x86_alternative!("rep movsb", "call rep_movs_alternative", "0x10244"),
            "2:",
            x86_extable_uaccess!("1b", "2b"),
            inout("rcx") len_inout,
            inout("rdi") to_inout => _,
            inout("rsi") from_inout => _,
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
    len_inout
}

/// raw_copy_to_user() in the active x86 composition.
#[inline(always)]
pub(crate) unsafe fn raw_copy_to_user(
    dst: *mut c_void,
    src: *const c_void,
    len: usize,
) -> usize {
    unsafe { stac() };
    let ret = unsafe { copy_user_generic(dst, src, len as c_ulong) };
    unsafe { clac() };
    ret as usize
}

/// raw_copy_from_user() in the active x86 composition.
#[inline(always)]
pub(crate) unsafe fn raw_copy_from_user(
    dst: *mut c_void,
    src: *const c_void,
    len: usize,
) -> usize {
    unsafe { stac() };
    let ret = unsafe { copy_user_generic(dst, src, len as c_ulong) };
    unsafe { clac() };
    ret as usize
}

/// `__clear_user`: SMAP window plus inverse-FSRS rep-stos alternative and
/// EX_TYPE_UACCESS metadata. Returns the architectural residual count.
#[inline(always)]
unsafe fn __clear_user(addr: *mut c_void, len: usize) -> usize {
    let mut len_inout = len as c_ulong;
    let addr_inout = addr as c_ulong;
    let zero = 0usize;
    unsafe {
        stac();
        core::arch::asm!(
            "1:",
            x86_alternative!("rep stosb", "call rep_stos_alternative", "0x1018b"),
            "2:",
            x86_extable_uaccess!("1b", "2b"),
            inout("rcx") len_inout,
            inout("rdi") addr_inout => _,
            inout("rax") zero => _,
            options(nostack, att_syntax),
        );
        clac();
    }
    len_inout as usize
}

/// x86 clear_user(): access check then protected rep-stos window.
#[inline(always)]
pub(crate) unsafe fn clear_user(addr: *mut c_void, len: usize) -> usize {
    if unsafe { __access_ok(addr as *const c_void, len as c_ulong) } {
        unsafe { __clear_user(addr, len) }
    } else {
        len
    }
}

// ---------------------------------------------------------------------------
// iovec user-array copy routines. Their fault recovery is genuine exception
// control flow: the kernel handler changes RIP to the error path. Stable Rust
// cannot express that cross-function asm-goto contract, so these two oracle
// local routines are naked assembly just as in the usercopy conversion.
// ---------------------------------------------------------------------------

/// Copy 64-bit userspace iovecs into kernel iovec storage.
///
/// # Safety
///
/// `iov` must be writable for `nr_segs` entries. `uiov` is the user array;
/// faults are recovered through the exact EX_TYPE_UACCESS entries.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn copy_iovec_from_user(
    iov: *mut bindings::iovec,
    uiov: *const bindings::iovec,
    nr_segs: c_ulong,
) -> c_int {
    core::arch::naked_asm!(
        // access_ok(uiov, nr_segs * sizeof(*uiov)).
        "mov r8, rsi",
        "mov r9, rdx",
        "mov rcx, rdx",
        "shl rcx, 4",
        "mov r10, rdi",
        "mov rdi, r8",
        "mov rsi, rcx",
        "call __access_ok",
        "mov rdi, r10",
        "test al, al",
        "je 30f",
        x86_alternative!("", "stac", "0x134"),
        x86_alternative!("", "lfence", "0x282"),
        "10:",
        // unsafe_get_user(len, &uiov->iov_len), then iov_base.
        "mov rax, [r8 + 8]",
        x86_extable_uaccess!("10b", "40f"),
        "11:",
        "mov rdx, [r8]",
        x86_extable_uaccess!("11b", "40f"),
        // ssize_t sign discipline: negative lengths are -EINVAL.
        "test rax, rax",
        "js 41f",
        "mov [rdi], rdx",
        "mov [rdi + 8], rax",
        "add r8, 16",
        "add rdi, 16",
        "dec r9",
        "jne 10b",
        "xor eax, eax",
        "jmp 50f",
        "40:",
        "mov eax, -14",
        "jmp 50f",
        "41:",
        "mov eax, -22",
        "50:",
        x86_alternative!("", "clac", "0x134"),
        "ret",
        "30:",
        "mov eax, -14",
        "ret",
    );
}

/// Copy 32-bit compat userspace iovecs into 64-bit kernel iovec storage.
///
/// # Safety
///
/// Same upstream contract as `copy_iovec_from_user`, with eight-byte compat
/// source records and zero-extended compat pointers.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn copy_compat_iovec_from_user(
    iov: *mut bindings::iovec,
    uvec: *const bindings::iovec,
    nr_segs: c_uint,
) -> c_int {
    core::arch::naked_asm!(
        // access_ok(uiov, nr_segs * sizeof(struct compat_iovec)).
        "mov ecx, edx",
        "shl rcx, 3",
        "mov r8, rsi",
        "mov r9, rdx",
        "mov r10, rdi",
        "mov rdi, rsi",
        "mov rsi, rcx",
        "call __access_ok",
        "mov rdi, r10",
        "test al, al",
        "je 30f",
        x86_alternative!("", "stac", "0x134"),
        x86_alternative!("", "lfence", "0x282"),
        // r9 is the compat-record byte index/countdown base.  The loop
        // indexes the compat source by rcx and the kernel destination by
        // twice that index, matching sizeof(iovec)/sizeof(compat_iovec)=2.
        "xor r9d, r9d",
        "12:",
        "cmp r9, rcx",
        "je 42f",
        "10:",
        "mov edx, [r8 + r9 + 4]",
        x86_extable_uaccess!("10b", "40f"),
        "11:",
        "mov esi, [r8 + r9]",
        x86_extable_uaccess!("11b", "40f"),
        "test edx, edx",
        "js 41f",
        // Writing esi/edi zero-extends the compat words into rdx/rdi as the
        // upstream compat_ptr/size conversion requires.
        "mov edi, esi",
        "mov esi, edx",
        "mov [r10 + r9*2], rdi",
        "mov [r10 + r9*2 + 8], rsi",
        "add r9, 8",
        "jmp 12b",
        "42:",
        "xor eax, eax",
        "jmp 50f",
        "40:",
        "mov eax, -14",
        "jmp 50f",
        "41:",
        "mov eax, -22",
        "50:",
        x86_alternative!("", "clac", "0x134"),
        "ret",
        "30:",
        "mov eax, -14",
        "ret",
    );
}

// ---------------------------------------------------------------------------
// RCU/preempt and pagefault-disable machine composition.
// ---------------------------------------------------------------------------

/// Non-PREEMPT_RCU rcu_read_lock(): preempt count increment only.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn __rcu_read_lock() {
    core::arch::naked_asm!(
        "incq %gs:__preempt_count(%rip)",
        "ret",
        options(att_syntax),
    );
}

/// Non-PREEMPT_RCU rcu_read_unlock(): decrement and schedule edge.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn __rcu_read_unlock() {
    core::arch::naked_asm!(
        "decq %gs:__preempt_count(%rip)",
        "jne 1f",
        "call preempt_schedule_thunk",
        "1:",
        "ret",
        options(att_syntax),
    );
}

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
pub(crate) unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// pagefault_disable(): increment current->pagefault_disabled then barrier.
#[inline(always)]
pub(crate) unsafe fn pagefault_disable() {
    unsafe {
        core::arch::asm!(
            "incl {off}({cur})",
            off = const TASK_PAGEFAULT_DISABLED_OFF,
            cur = in(reg) get_current(),
            options(nostack, att_syntax),
        );
    }
    compiler_barrier();
}

/// pagefault_enable(): barrier then decrement current->pagefault_disabled.
#[inline(always)]
pub(crate) unsafe fn pagefault_enable() {
    compiler_barrier();
    unsafe {
        core::arch::asm!(
            "decl {off}({cur})",
            off = const TASK_PAGEFAULT_DISABLED_OFF,
            cur = in(reg) get_current(),
            options(nostack, att_syntax),
        );
    }
}

// ---------------------------------------------------------------------------
// iov_iter representation access.
// ---------------------------------------------------------------------------

#[inline(always)]
pub(crate) unsafe fn iter_count(i: *const bindings::iov_iter) -> usize {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_ref().count }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_count(i: *mut bindings::iov_iter, count: usize) {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_mut().count = count };
}

#[inline(always)]
pub(crate) unsafe fn iter_iov(i: *const bindings::iov_iter) -> *const bindings::iovec {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.__iov }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_iov(i: *mut bindings::iov_iter, iov: *const bindings::iovec) {
    unsafe {
        (*i).__bindgen_anon_1.__bindgen_anon_1.as_mut().__bindgen_anon_1.__iov = iov;
    }
}

#[inline(always)]
pub(crate) unsafe fn iter_kvec(i: *const bindings::iov_iter) -> *const bindings::kvec {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.kvec }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_kvec(i: *mut bindings::iov_iter, kvec: *const bindings::kvec) {
    unsafe {
        (*i).__bindgen_anon_1.__bindgen_anon_1.as_mut().__bindgen_anon_1.kvec = kvec;
    }
}

#[inline(always)]
pub(crate) unsafe fn iter_bvec(i: *const bindings::iov_iter) -> *const bindings::bio_vec {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.bvec }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_bvec(i: *mut bindings::iov_iter, bvec: *const bindings::bio_vec) {
    unsafe {
        (*i).__bindgen_anon_1.__bindgen_anon_1.as_mut().__bindgen_anon_1.bvec = bvec;
    }
}

#[inline(always)]
pub(crate) unsafe fn iter_folioq(i: *const bindings::iov_iter) -> *const bindings::folio_queue {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.folioq }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_folioq(
    i: *mut bindings::iov_iter,
    folioq: *const bindings::folio_queue,
) {
    unsafe {
        (*i).__bindgen_anon_1.__bindgen_anon_1.as_mut().__bindgen_anon_1.folioq = folioq;
    }
}

#[inline(always)]
pub(crate) unsafe fn iter_xarray(i: *const bindings::iov_iter) -> *mut bindings::xarray {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.xarray }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_xarray(i: *mut bindings::iov_iter, xarray: *mut bindings::xarray) {
    unsafe {
        (*i).__bindgen_anon_1.__bindgen_anon_1.as_mut().__bindgen_anon_1.xarray = xarray;
    }
}

#[inline(always)]
pub(crate) unsafe fn iter_ubuf(i: *const bindings::iov_iter) -> *mut c_void {
    unsafe { (*i).__bindgen_anon_1.__bindgen_anon_1.as_ref().__bindgen_anon_1.ubuf }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_ubuf(i: *mut bindings::iov_iter, ubuf: *mut c_void) {
    unsafe {
        (*i).__bindgen_anon_1.__bindgen_anon_1.as_mut().__bindgen_anon_1.ubuf = ubuf;
    }
}

#[inline(always)]
pub(crate) unsafe fn iter_nr_segs(i: *const bindings::iov_iter) -> c_ulong {
    unsafe { (*i).__bindgen_anon_2.nr_segs }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_nr_segs(i: *mut bindings::iov_iter, nr: c_ulong) {
    unsafe { (*i).__bindgen_anon_2.nr_segs = nr };
}

#[inline(always)]
pub(crate) unsafe fn iter_folioq_slot(i: *const bindings::iov_iter) -> u8 {
    unsafe { (*i).__bindgen_anon_2.folioq_slot }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_folioq_slot(i: *mut bindings::iov_iter, slot: u8) {
    unsafe { (*i).__bindgen_anon_2.folioq_slot = slot };
}

#[inline(always)]
pub(crate) unsafe fn iter_xarray_start(i: *const bindings::iov_iter) -> i64 {
    unsafe { (*i).__bindgen_anon_2.xarray_start }
}

#[inline(always)]
pub(crate) unsafe fn set_iter_xarray_start(i: *mut bindings::iov_iter, start: i64) {
    unsafe { (*i).__bindgen_anon_2.xarray_start = start };
}

#[inline(always)]
pub(crate) unsafe fn iter_type(i: *const bindings::iov_iter) -> u8 {
    unsafe { (*i).iter_type }
}

#[inline(always)]
pub(crate) unsafe fn iter_is_ubuf(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_type(i) == ITER_UBUF }
}

#[inline(always)]
pub(crate) unsafe fn iter_is_iovec(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_type(i) == ITER_IOVEC }
}

#[inline(always)]
pub(crate) unsafe fn iov_iter_is_bvec(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_type(i) == ITER_BVEC }
}

#[inline(always)]
pub(crate) unsafe fn iov_iter_is_kvec(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_type(i) == ITER_KVEC }
}

#[inline(always)]
pub(crate) unsafe fn iov_iter_is_folioq(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_type(i) == ITER_FOLIOQ }
}

#[inline(always)]
pub(crate) unsafe fn iov_iter_is_xarray(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_type(i) == ITER_XARRAY }
}

#[inline(always)]
pub(crate) unsafe fn iov_iter_is_discard(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_type(i) == ITER_DISCARD }
}

#[inline(always)]
pub(crate) unsafe fn user_backed_iter(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_is_ubuf(i) || iter_is_iovec(i) }
}

/// Zero the complete iterator storage and then initialize scalar type fields.
/// This is the deterministic form of upstream's full struct initializer.
#[inline(always)]
pub(crate) unsafe fn zero_iter_storage(i: *mut bindings::iov_iter) {
    unsafe { rep_stosb(i.cast::<c_void>(), 0, core::mem::size_of::<bindings::iov_iter>()) };
}

// ---------------------------------------------------------------------------
// folio_queue exact representation (opaque in bindgen).
// ---------------------------------------------------------------------------

#[repr(C)]
pub(crate) struct FolioQueueExact {
    pub(crate) vec: bindings::folio_batch,
    pub(crate) orders: [u8; 31],
    pub(crate) next: *mut bindings::folio_queue,
    pub(crate) prev: *mut bindings::folio_queue,
    pub(crate) marks: c_ulong,
    pub(crate) marks2: c_ulong,
    pub(crate) rreq_id: c_uint,
    pub(crate) debug_id: c_uint,
}

#[inline(always)]
pub(crate) unsafe fn folioq_exact(
    folioq: *const bindings::folio_queue,
) -> *const FolioQueueExact {
    folioq.cast::<FolioQueueExact>()
}

#[inline(always)]
pub(crate) fn folioq_nr_slots(_folioq: *const bindings::folio_queue) -> c_uint {
    FOLIO_BATCH_SIZE
}

#[inline(always)]
pub(crate) unsafe fn folioq_folio(
    folioq: *const bindings::folio_queue,
    slot: c_uint,
) -> *mut bindings::folio {
    unsafe {
        let exact = folioq_exact(folioq);
        let base = core::ptr::addr_of!((*exact).vec.folios).cast::<*mut bindings::folio>();
        core::ptr::read(base.add(slot as usize))
    }
}

#[inline(always)]
pub(crate) unsafe fn folioq_order(
    folioq: *const bindings::folio_queue,
    slot: c_uint,
) -> c_uint {
    unsafe {
        let exact = folioq_exact(folioq);
        core::ptr::read(core::ptr::addr_of!((*exact).orders).cast::<u8>().add(slot as usize))
            as c_uint
    }
}

#[inline(always)]
pub(crate) unsafe fn folioq_folio_size(
    folioq: *const bindings::folio_queue,
    slot: c_uint,
) -> usize {
    unsafe { PAGE_SIZE.wrapping_shl(folioq_order(folioq, slot)) }
}

#[inline(always)]
pub(crate) unsafe fn folioq_next(
    folioq: *const bindings::folio_queue,
) -> *const bindings::folio_queue {
    unsafe { (*folioq_exact(folioq)).next }
}

#[inline(always)]
pub(crate) unsafe fn folioq_prev(
    folioq: *const bindings::folio_queue,
) -> *const bindings::folio_queue {
    unsafe { (*folioq_exact(folioq)).prev }
}

// ---------------------------------------------------------------------------
// Direct-map, vmemmap, page and folio primitives.
// ---------------------------------------------------------------------------

/// x86 `__phys_addr_nodebug` carry-trick composition.
#[inline(always)]
pub(crate) unsafe fn virt_to_phys(addr: usize) -> usize {
    let y = addr.wrapping_sub(START_KERNEL_MAP);
    let (phys_base, page_offset_base) = unsafe { (bindings::phys_base, bindings::page_offset_base) };
    let base = if addr > y {
        phys_base
    } else {
        START_KERNEL_MAP.wrapping_sub(page_offset_base)
    };
    y.wrapping_add(base) as usize
}

#[inline(always)]
pub(crate) unsafe fn virt_to_page(addr: *const c_void) -> *mut bindings::page {
    unsafe {
        let phys = virt_to_phys(addr as usize);
        let pfn = phys >> PAGE_SHIFT;
        (bindings::vmemmap_base as usize)
            .wrapping_add(pfn.wrapping_mul(SIZEOF_STRUCT_PAGE)) as *mut bindings::page
    }
}

#[inline(always)]
pub(crate) unsafe fn page_to_pfn(page: *mut bindings::page) -> usize {
    unsafe {
        let diff = (page as usize).wrapping_sub(bindings::vmemmap_base as usize);
        ((diff as isize) >> 6) as usize
    }
}

#[inline(always)]
pub(crate) unsafe fn page_to_phys(page: *mut bindings::page) -> usize {
    unsafe { page_to_pfn(page).wrapping_shl(PAGE_SHIFT) }
}

#[inline(always)]
pub(crate) unsafe fn page_address(page: *mut bindings::page) -> *mut c_void {
    unsafe {
        page_to_phys(page)
            .wrapping_add(bindings::page_offset_base as usize) as *mut c_void
    }
}

/// Exact oracle-local folio size helper.
#[no_mangle]
pub unsafe extern "C" fn folio_size(folio: *const bindings::folio) -> usize {
    unsafe { PAGE_SIZE.wrapping_shl(folio_order(folio)) }
}

/// Exact oracle-local non-highmem folio_address helper.
#[no_mangle]
pub unsafe extern "C" fn folio_address(folio: *const bindings::folio) -> *mut c_void {
    unsafe { page_address(folio as *mut bindings::page) }
}

/// Exact oracle-local non-highmem kmap_local_page helper.
#[no_mangle]
pub unsafe extern "C" fn kmap_local_page(page: *mut bindings::page) -> *mut c_void {
    unsafe { page_address(page) }
}

#[inline(always)]
pub(crate) unsafe fn kmap_local_folio(
    folio: *mut bindings::folio,
    offset: usize,
) -> *mut c_void {
    unsafe { (folio_address(folio) as usize).wrapping_add(offset) as *mut c_void }
}

#[inline(always)]
pub(crate) unsafe fn kunmap_local(_addr: *mut c_void) {}

#[inline(always)]
pub(crate) unsafe fn folio_page(
    folio: *mut bindings::folio,
    n: usize,
) -> *mut bindings::page {
    unsafe { (folio as *mut bindings::page).add(n) }
}

#[inline(always)]
pub(crate) unsafe fn folio_test_large(folio: *const bindings::folio) -> bool {
    unsafe { ((*folio).__bindgen_anon_1.page.flags.f & PG_HEAD_BIT) != 0 }
}

#[inline(always)]
pub(crate) unsafe fn folio_order(folio: *const bindings::folio) -> c_uint {
    unsafe {
        if !folio_test_large(folio) {
            0
        } else {
            ((*folio).__bindgen_anon_2.__bindgen_anon_1._flags_1 & 0xff) as c_uint
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn folio_nr_pages(folio: *const bindings::folio) -> usize {
    unsafe { 1usize.wrapping_shl(folio_order(folio)) }
}

#[inline(always)]
pub(crate) unsafe fn compound_head(page: *mut bindings::page) -> *mut bindings::page {
    unsafe {
        let info = core::ptr::read_volatile(core::ptr::addr_of!(
            (*page).__bindgen_anon_1.__bindgen_anon_3.compound_info
        ));
        if info & 1 != 0 {
            info.wrapping_sub(1) as *mut bindings::page
        } else {
            page
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn page_folio(page: *mut bindings::page) -> *mut bindings::folio {
    unsafe { compound_head(page).cast::<bindings::folio>() }
}

#[inline(always)]
unsafe fn compound_order(page: *mut bindings::page) -> c_uint {
    unsafe {
        let folio = page.cast::<bindings::folio>();
        if (*folio).__bindgen_anon_1.page.flags.f & PG_HEAD_BIT == 0 {
            0
        } else {
            ((*folio).__bindgen_anon_2.__bindgen_anon_1._flags_1 & 0xff) as c_uint
        }
    }
}

#[inline(always)]
unsafe fn page_size(page: *mut bindings::page) -> usize {
    unsafe { PAGE_SIZE.wrapping_shl(compound_order(page)) }
}

/// Exact oracle-local page_copy_sane helper, including the order-zero fast
/// acceptance and compound-page range arithmetic.
#[no_mangle]
pub unsafe extern "C" fn page_copy_sane(
    page: *mut bindings::page,
    offset: usize,
    n: usize,
) -> bool {
    let mut v = n.wrapping_add(offset);
    if n <= v && v <= PAGE_SIZE {
        return true;
    }
    unsafe {
        let head = compound_head(page);
        let idx = ((page as usize).wrapping_sub(head as usize) as isize >> 6) as usize;
        v = v.wrapping_add(idx.wrapping_shl(PAGE_SHIFT));
        if n > v || v > page_size(head) {
            return false;
        }
    }
    true
}

#[inline(always)]
pub(crate) unsafe fn folio_file_page(
    folio: *mut bindings::folio,
    index: c_ulong,
) -> *mut bindings::page {
    unsafe {
        let nr = folio_nr_pages(folio) as c_ulong;
        folio_page(folio, (index & nr.wrapping_sub(1)) as usize)
    }
}

#[inline(always)]
pub(crate) unsafe fn folio_page_idx(
    folio: *const bindings::folio,
    page: *const bindings::page,
) -> usize {
    ((page as usize).wrapping_sub(folio as usize) as isize >> 6) as usize
}

#[inline(always)]
pub(crate) unsafe fn folio_test_slab(folio: *const bindings::folio) -> bool {
    unsafe {
        ((*folio).__bindgen_anon_1.page.__bindgen_anon_2.page_type >> 24) == PGTY_SLAB
    }
}

#[inline(always)]
pub(crate) unsafe fn folio_test_large_kmalloc(folio: *const bindings::folio) -> bool {
    unsafe {
        ((*folio).__bindgen_anon_1.page.__bindgen_anon_2.page_type >> 24)
            == PGTY_LARGE_KMALLOC
    }
}

/// folio_get(): LOCKed increment of the refcount dword.
#[inline(always)]
pub(crate) unsafe fn folio_get(folio: *mut bindings::folio) {
    unsafe {
        core::arch::asm!(
            "lock incl {off}({folio})",
            off = const FOLIO_REFCOUNT_OFF,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

/// get_page(): upstream slab/large-kmalloc warning gates then folio_get.
#[inline(always)]
pub(crate) unsafe fn get_page(page: *mut bindings::page) {
    unsafe {
        let folio = page_folio(page);
        if folio_test_slab(folio) {
            return;
        }
        if folio_test_large_kmalloc(folio) {
            return;
        }
        folio_get(folio);
    }
}

#[inline(always)]
pub(crate) unsafe fn offset_in_folio(folio: *const bindings::folio, pos: i64) -> usize {
    unsafe { (pos as usize) & folio_size(folio).wrapping_sub(1) }
}

#[inline(always)]
pub(crate) fn offset_in_page_addr(addr: usize) -> usize {
    addr & PAGE_MASK
}

// ---------------------------------------------------------------------------
// XArray state and slot primitives.
// ---------------------------------------------------------------------------

#[inline(always)]
pub(crate) fn xa_is_internal(entry: usize) -> bool {
    entry & 3 == 2
}

#[inline(always)]
pub(crate) fn xa_is_value(entry: usize) -> bool {
    entry & 1 != 0
}

#[inline(always)]
fn xa_mk_sibling(offset: u32) -> usize {
    ((offset as usize) << 2) | 2
}

#[inline(always)]
fn xa_to_sibling(entry: usize) -> u32 {
    (entry >> 2) as u32
}

#[inline(always)]
fn xa_is_sibling(entry: usize) -> bool {
    xa_is_internal(entry) && entry < xa_mk_sibling(63)
}

#[inline(always)]
fn xas_not_node(node: *mut bindings::xa_node) -> bool {
    ((node as usize) & 3 != 0) || node.is_null()
}

/// RCU single-copy load of one xarray node slot.
#[inline(always)]
unsafe fn xa_entry(node: *mut bindings::xa_node, offset: c_uint) -> usize {
    unsafe {
        let slots = core::ptr::addr_of_mut!((*node).slots).cast::<*mut c_void>();
        core::ptr::read_volatile(slots.add(offset as usize)) as usize
    }
}

/// RCU single-copy load of an xarray head.
#[inline(always)]
unsafe fn xa_head(xa: *mut bindings::xarray) -> usize {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of_mut!((*xa).xa_head)) as usize }
}

/// Exact header-inline `xas_reload` expansion.
#[no_mangle]
pub unsafe extern "C" fn xas_reload(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let node = (*xas).xa_node;
        if node.is_null() {
            return xa_head((*xas).xa) as *mut c_void;
        }
        let mut offset = (((*xas).xa_index as usize)
            .wrapping_shr((*node).shift as u32)
            & XA_CHUNK_MASK) as c_uint;
        let mut entry = xa_entry(node, offset);
        if !xa_is_sibling(entry) {
            return entry as *mut c_void;
        }
        offset = xa_to_sibling(entry);
        entry = xa_entry(node, offset);
        entry as *mut c_void
    }
}

#[inline(always)]
pub(crate) unsafe fn xas_reset(xas: *mut bindings::xa_state) {
    unsafe { (*xas).xa_node = XAS_RESTART as *mut bindings::xa_node };
}

#[inline(always)]
pub(crate) unsafe fn xas_retry(xas: *mut bindings::xa_state, entry: *mut c_void) -> bool {
    if entry as usize == XA_ZERO_ENTRY {
        return true;
    }
    if entry as usize != XA_RETRY_ENTRY {
        return false;
    }
    unsafe { xas_reset(xas) };
    true
}

/// Exact header-inline xas_next fast path with out-of-line __xas_next fallback.
#[no_mangle]
pub unsafe extern "C" fn xas_next(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node) || (*node).shift != 0 || (*xas).xa_offset as usize == XA_CHUNK_MASK {
            return bindings::__xas_next(xas);
        }
        (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
        (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
        xa_entry(node, (*xas).xa_offset as c_uint) as *mut c_void
    }
}

/// Header-inline xas_next_entry fast path used by xas_for_each.
#[inline(always)]
pub(crate) unsafe fn xas_next_entry(
    xas: *mut bindings::xa_state,
    max: c_ulong,
) -> *mut c_void {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node)
            || (*node).shift != 0
            || (*xas).xa_offset as usize != ((*xas).xa_index as usize & XA_CHUNK_MASK)
        {
            return bindings::xas_find(xas, max);
        }
        loop {
            if (*xas).xa_index >= max {
                return bindings::xas_find(xas, max);
            }
            if (*xas).xa_offset as usize == XA_CHUNK_MASK {
                return bindings::xas_find(xas, max);
            }
            let entry = xa_entry(node, (*xas).xa_offset as c_uint + 1);
            if xa_is_internal(entry) {
                return bindings::xas_find(xas, max);
            }
            (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
            if entry != 0 {
                return entry as *mut c_void;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Miscellaneous exact arithmetic/conversion helpers.
// ---------------------------------------------------------------------------

#[inline(always)]
pub(crate) fn min_usize(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

#[inline(always)]
pub(crate) fn min3_usize(a: usize, b: usize, c: usize) -> usize {
    min_usize(min_usize(a, b), c)
}

#[inline(always)]
pub(crate) fn err_ptr(err: c_long) -> *mut c_void {
    err as usize as *mut c_void
}

#[inline(always)]
pub(crate) fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= (-(MAX_ERRNO as isize)) as usize
}

#[inline(always)]
pub(crate) fn ptr_err(ptr: *const c_void) -> c_long {
    (ptr as isize) as c_long
}

/// `size_mul` saturation used by kmalloc_objs/kvmalloc_objs.
#[inline(always)]
pub(crate) fn size_mul(a: usize, b: usize) -> usize {
    a.checked_mul(b).unwrap_or(usize::MAX)
}
