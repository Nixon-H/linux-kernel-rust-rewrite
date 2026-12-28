// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 drivers/input/input-compat.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-byte payload.
//!
//! This unit carries the input subsystem's usercopy wrappers. Its upstream
//! preprocessor structure is a single `CONFIG_COMPAT` selection between the
//! compat-aware and native-only bodies, while the three GPL exports are
//! unconditional. That structure is preserved here with Rust `cfg` blocks. The
//! migration validation configuration has no `CONFIG_COMPAT`, so the active
//! object is intentionally the native-only composition; the compat composition
//! is retained behind the same configuration predicate rather than being
//! folded into unconditional code.
//!
//! Helper-boundary notes:
//!
//! - `copy_from_user`/`copy_to_user` are upstream `__always_inline` wrappers
//!   around `_copy_from_user`/`_copy_to_user`. Every copy size in this unit is
//!   a small compile-time constant, so `check_copy_size`'s object-size and
//!   `INT_MAX` checks fold exactly as they do in the C objects. The extern
//!   boundary remains `_copy_from_user`/`_copy_to_user`.
//! - `in_compat_syscall` is upstream-inline on x86, not an extern. Under
//!   `CONFIG_COMPAT` it composes the IA32 thread-status test and, when
//!   `CONFIG_X86_X32_ABI` is enabled, the x32 syscall-bit test. The composition
//!   uses the x86 `%gs:const_current_task` current-task read and the same
//!   config-adaptive top-of-stack `pt_regs` calculation as upstream.
//! - `compat_ptr` is upstream-inline zero extension of the 32-bit compat
//!   pointer. No extern helper is substituted for it.
//! - x86 declares `memset` as an extern, but this unit's only call fills a
//!   constant 0x30-byte native effect. The allyes pristine object lowers that
//!   call to inline stores; the migration pristine object excises the whole
//!   compat branch. Neither carries a `memset` undefined. `ptr::write_bytes`
//!   is the corresponding Rust memory-fill primitive and therefore preserves
//!   the object-visible helper boundary; adding a Rust extern `memset` call
//!   would invent a divergence.
//!
//! The compat-only structures are exact layout transcriptions of
//! drivers/input/input-compat.h. Their compile-time assertions cover the
//! ABI-critical facts: `input_event_compat` is 16 bytes, `ff_effect_compat` is
//! 44 bytes, and the compat/custom pointer overlay byte at effect offset 0x28
//! coincides with the native 64-bit pointer field.
//!
//! Binding debt: drivers/input/input-compat.h is not in the bindgen
//! helper-header allowlist, so these four prototypes are unavailable for the
//! `#[export]` macro's parity checking. The functions therefore use
//! `#[no_mangle]` plus the explicit Rust export-section macros; the native
//! input/ff types themselves are generated bindings.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};
// Needed only to resolve the configuration-gated KUnit attribute macro.
#[allow(unused_imports)]
use kernel::prelude::kunit_tests;

// The errno numbers are generated bindings; these aliases preserve the exact
// upstream signed `-EFAULT`/`-EINVAL` expressions without hard-coding values.
const EFAULT: c_int = bindings::EFAULT as c_int;
const EINVAL: c_int = bindings::EINVAL as c_int;

const _: () = assert!(core::mem::size_of::<bindings::input_event>() == 0x18);
const _: () = assert!(core::mem::align_of::<bindings::input_event>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::ff_effect>() == 0x30);
const _: () = assert!(core::mem::align_of::<bindings::ff_effect>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::ff_effect, u) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::ff_periodic_effect, custom_data) == 0x18);

/// Upstream constant-size `copy_from_user` composition for this unit.
///
/// `check_copy_size(to, n, false)` is true after constant folding for every
/// call site here: `n` is 0x10, 0x18, 0x2c, or 0x30, and the object size of a
/// pointer parameter is unknown rather than a too-small positive constant.
/// `check_object_size` likewise has no runtime invocation for constant sizes.
/// The remaining operation is the same extern `_copy_from_user` call emitted
/// by the C translation unit.
#[inline(always)]
unsafe fn copy_from_user(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong {
    // SAFETY: forwarded upstream usercopy contract. The caller supplies a
    // valid kernel destination and a user pointer valid for up to `n` bytes;
    // the arch copy primitive reports the uncopied byte count.
    unsafe { bindings::_copy_from_user(to, from, n) }
}

/// Upstream constant-size `copy_to_user` composition for this unit.
///
/// The constant-size folding is identical to `copy_from_user`; the extern
/// boundary is `_copy_to_user` exactly as in the pristine object.
#[inline(always)]
unsafe fn copy_to_user(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong {
    // SAFETY: forwarded upstream usercopy contract. The caller supplies a
    // valid user destination and a kernel source valid for `n` bytes; the arch
    // copy primitive reports the uncopied byte count.
    unsafe { bindings::_copy_to_user(to, from, n) }
}

/// Compat-only types and inline helper compositions from linux/compat.h,
/// arch/x86/include/asm/compat.h, and drivers/input/input-compat.h.
#[cfg(CONFIG_COMPAT)]
mod compat_impl {
    use super::*;

    // Generated binding for the config-independent thread_info status bit.
    const TS_COMPAT: u32 = bindings::TS_COMPAT;
    #[cfg(CONFIG_X86_X32_ABI)]
    const X32_SYSCALL_BIT: c_ulong = 0x4000_0000;

    #[cfg(all(
        CONFIG_X86_X32_ABI,
        CONFIG_X86_FRED
    ))]
    const TOP_OF_KERNEL_STACK_PADDING: usize = 2 * 8;
    #[cfg(all(
        CONFIG_X86_X32_ABI,
        not(CONFIG_X86_FRED)
    ))]
    const TOP_OF_KERNEL_STACK_PADDING: usize = 0;

    #[cfg(all(
        CONFIG_X86_X32_ABI,
        CONFIG_KASAN
    ))]
    const KASAN_STACK_ORDER: usize = 1;
    #[cfg(all(
        CONFIG_X86_X32_ABI,
        not(CONFIG_KASAN)
    ))]
    const KASAN_STACK_ORDER: usize = 0;

    #[cfg(CONFIG_X86_X32_ABI)]
    const THREAD_SIZE_ORDER: usize = 2 + KASAN_STACK_ORDER;
    #[cfg(CONFIG_X86_X32_ABI)]
    const THREAD_SIZE: usize = bindings::PAGE_SIZE << THREAD_SIZE_ORDER;

    /// `struct input_event_compat` from drivers/input/input-compat.h.
    #[allow(non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub(crate) struct input_event_compat {
        pub sec: bindings::compat_ulong_t,
        pub usec: bindings::compat_ulong_t,
        pub r#type: bindings::__u16,
        pub code: bindings::__u16,
        pub value: bindings::__s32,
    }

    /// `struct ff_periodic_effect_compat` from drivers/input/input-compat.h.
    #[allow(non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub(crate) struct ff_periodic_effect_compat {
        pub waveform: bindings::__u16,
        pub period: bindings::__u16,
        pub magnitude: bindings::__s16,
        pub offset: bindings::__s16,
        pub phase: bindings::__u16,
        pub envelope: bindings::ff_envelope,
        pub custom_len: bindings::__u32,
        pub custom_data: bindings::compat_uptr_t,
    }

    /// Upstream anonymous union in `struct ff_effect_compat`.
    #[allow(non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub(crate) union ff_effect_compat_u {
        pub constant: bindings::ff_constant_effect,
        pub ramp: bindings::ff_ramp_effect,
        pub periodic: ff_periodic_effect_compat,
        pub condition: [bindings::ff_condition_effect; 2],
        pub rumble: bindings::ff_rumble_effect,
    }

    /// `struct ff_effect_compat` from drivers/input/input-compat.h.
    #[allow(non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub(crate) struct ff_effect_compat {
        pub r#type: bindings::__u16,
        pub id: bindings::__s16,
        pub direction: bindings::__u16,
        pub trigger: bindings::ff_trigger,
        pub replay: bindings::ff_replay,
        pub u: ff_effect_compat_u,
    }

    const _: () = assert!(core::mem::size_of::<input_event_compat>() == 0x10);
    const _: () = assert!(core::mem::align_of::<input_event_compat>() == 4);
    const _: () = assert!(core::mem::size_of::<ff_periodic_effect_compat>() == 0x1c);
    const _: () = assert!(core::mem::align_of::<ff_periodic_effect_compat>() == 4);
    const _: () = assert!(core::mem::offset_of!(ff_periodic_effect_compat, custom_len) == 0x14);
    const _: () = assert!(core::mem::offset_of!(ff_periodic_effect_compat, custom_data) == 0x18);
    const _: () = assert!(core::mem::size_of::<ff_effect_compat>() == 0x2c);
    const _: () = assert!(core::mem::align_of::<ff_effect_compat>() == 4);
    const _: () = assert!(core::mem::offset_of!(ff_effect_compat, u) == 0x10);

    /// Read current through the x86 `%gs`-based const per-cpu alias, exactly
    /// the `current` composition used when CONFIG_USE_X86_SEG_SUPPORT=y.
    #[inline(always)]
    unsafe fn current() -> *mut bindings::task_struct {
        let out: u64;
        // SAFETY: this reads the current CPU's current-task pointer through
        // the same banked per-cpu alias as x86 C code. It mutates no state.
        unsafe {
            core::arch::asm!(
                "movq %gs:const_current_task(%rip), {out}",
                out = out(reg) out,
                options(nostack, att_syntax),
            );
        }
        out as *mut bindings::task_struct
    }

    /// Upstream x86 `task_pt_regs()` address computation. It is needed in this
    /// unit only for the x32 syscall-bit test, so it is cfg-gated with that use
    /// to preserve warning-free composition when x32 is disabled.
    #[cfg(CONFIG_X86_X32_ABI)]
    #[inline(always)]
    unsafe fn task_pt_regs(task: *mut bindings::task_struct) -> *mut bindings::pt_regs {
        // SAFETY: the caller passes a live task. This reads only its stack
        // pointer; the resulting register-frame address is dereferenced by
        // callers only in syscall context exactly as upstream.
        let stack = unsafe { (*task).stack } as usize;
        let top = stack.wrapping_add(THREAD_SIZE.wrapping_sub(TOP_OF_KERNEL_STACK_PADDING));
        top.wrapping_sub(core::mem::size_of::<bindings::pt_regs>()) as *mut bindings::pt_regs
    }

    /// Upstream x86-64 `in_ia32_syscall()` inline composition.
    #[inline(always)]
    unsafe fn in_ia32_syscall() -> bool {
        if cfg!(any(CONFIG_IA32_EMULATION = "y", CONFIG_IA32_EMULATION = "m")) {
            // SAFETY: `current` is always a live task in syscall context; the
            // status word is the thread_info member embedded at task offset 0.
            unsafe { (*current()).thread_info.status & TS_COMPAT != 0 }
        } else {
            false
        }
    }

    /// Upstream x86 `in_x32_syscall()` inline composition.
    #[inline(always)]
    unsafe fn in_x32_syscall() -> bool {
        #[cfg(CONFIG_X86_X32_ABI)]
        {
            // SAFETY: in syscall context the current task has the pt_regs
            // frame at the top of its kernel stack. `orig_ax` is the upstream
            // syscall-number word tested by in_x32_syscall.
            if unsafe { (*task_pt_regs(current())).orig_ax & X32_SYSCALL_BIT != 0 } {
                return true;
            }
        }
        false
    }

    /// x86 override of upstream `in_compat_syscall()`:
    /// `in_ia32_syscall() || in_x32_syscall()`.
    #[inline(always)]
    pub(crate) unsafe fn in_compat_syscall() -> bool {
        // SAFETY: both helpers only read current-task syscall state.
        unsafe { in_ia32_syscall() || in_x32_syscall() }
    }

    /// x86 `COMPAT_USE_64BIT_TIME` when x32 is enabled; otherwise the generic
    /// linux/compat.h default of zero. The expression is dynamic, not a cfg
    /// constant: an x32 syscall uses 64-bit time layout even in a compat task.
    #[inline(always)]
    pub(crate) unsafe fn compat_use_64bit_time() -> bool {
        #[cfg(CONFIG_X86_X32_ABI)]
        {
            // SAFETY: identical pt_regs/current contract to in_x32_syscall.
            return unsafe { (*task_pt_regs(current())).orig_ax & X32_SYSCALL_BIT != 0 };
        }
        #[cfg(not(CONFIG_X86_X32_ABI))]
        {
            false
        }
    }

    /// Generic upstream `compat_ptr`: zero-extend the compat user pointer.
    #[inline(always)]
    pub(crate) fn compat_ptr(uptr: bindings::compat_uptr_t) -> *mut c_void {
        uptr as usize as *mut c_void
    }
}

/// Copy an input event from userspace, translating the 32-bit compat layout
/// when the active syscall requires it.
///
/// # Safety
///
/// Upstream contract: `buffer` is a userspace input-event pointer and `event`
/// is valid for a complete kernel `struct input_event`.
#[cfg(CONFIG_COMPAT)]
#[no_mangle]
pub unsafe extern "C" fn input_event_from_user(
    buffer: *const c_char,
    event: *mut bindings::input_event,
) -> c_int {
    // SAFETY: the compat helpers only inspect current syscall state.
    if unsafe { compat_impl::in_compat_syscall() && !compat_impl::compat_use_64bit_time() } {
        let mut compat_event = core::mem::MaybeUninit::<compat_impl::input_event_compat>::uninit();

        // SAFETY: the destination is valid for sizeof(input_event_compat)
        // bytes and `buffer` carries the upstream userspace contract.
        if unsafe {
            copy_from_user(
                compat_event.as_mut_ptr().cast::<c_void>(),
                buffer.cast::<c_void>(),
                core::mem::size_of::<compat_impl::input_event_compat>() as c_ulong,
            )
        } != 0
        {
            return -EFAULT;
        }

        // SAFETY: a zero uncopied byte count means the complete compat event
        // was initialized by the copy above.
        let compat_event = unsafe { compat_event.assume_init() };
        // SAFETY: `event` is valid for all native input_event fields.
        unsafe {
            (*event).__sec = compat_event.sec as c_ulong;
            (*event).__usec = compat_event.usec as c_ulong;
            (*event).type_ = compat_event.r#type;
            (*event).code = compat_event.code;
            (*event).value = compat_event.value;
        }
    } else {
        // SAFETY: forwarded upstream usercopy contract.
        if unsafe {
            copy_from_user(
                event.cast::<c_void>(),
                buffer.cast::<c_void>(),
                core::mem::size_of::<bindings::input_event>() as c_ulong,
            )
        } != 0
        {
            return -EFAULT;
        }
    }

    0
}
#[cfg(CONFIG_COMPAT)]
kernel::export_c_symbol_gpl!(input_event_from_user);

/// Copy a native input event from userspace.
///
/// # Safety
///
/// Upstream contract: `buffer` is a userspace input-event pointer and `event`
/// is valid for a complete kernel `struct input_event`.
#[cfg(not(CONFIG_COMPAT))]
#[no_mangle]
pub unsafe extern "C" fn input_event_from_user(
    buffer: *const c_char,
    event: *mut bindings::input_event,
) -> c_int {
    // SAFETY: forwarded upstream usercopy contract.
    if unsafe {
        copy_from_user(
            event.cast::<c_void>(),
            buffer.cast::<c_void>(),
            core::mem::size_of::<bindings::input_event>() as c_ulong,
        )
    } != 0
    {
        return -EFAULT;
    }

    0
}
#[cfg(not(CONFIG_COMPAT))]
kernel::export_c_symbol_gpl!(input_event_from_user);

/// Copy an input event to userspace, translating to the 32-bit compat layout
/// when the active syscall requires it.
///
/// # Safety
///
/// Upstream contract: `buffer` is a userspace input-event destination and
/// `event` is a valid native input event.
#[cfg(CONFIG_COMPAT)]
#[no_mangle]
pub unsafe extern "C" fn input_event_to_user(
    buffer: *mut c_char,
    event: *const bindings::input_event,
) -> c_int {
    // SAFETY: the compat helpers only inspect current syscall state.
    if unsafe { compat_impl::in_compat_syscall() && !compat_impl::compat_use_64bit_time() } {
        // SAFETY: `event` is valid for all native input_event fields. The
        // unsigned-long-to-compat-long conversions intentionally truncate
        // exactly as C integer conversion does.
        let compat_event = unsafe {
            compat_impl::input_event_compat {
                sec: (*event).__sec as bindings::compat_ulong_t,
                usec: (*event).__usec as bindings::compat_ulong_t,
                r#type: (*event).type_,
                code: (*event).code,
                value: (*event).value,
            }
        };

        // SAFETY: the source is the fully initialized compat event and
        // `buffer` carries the upstream userspace destination contract.
        if unsafe {
            copy_to_user(
                buffer.cast::<c_void>(),
                core::ptr::addr_of!(compat_event).cast::<c_void>(),
                core::mem::size_of::<compat_impl::input_event_compat>() as c_ulong,
            )
        } != 0
        {
            return -EFAULT;
        }
    } else {
        // SAFETY: forwarded upstream usercopy contract.
        if unsafe {
            copy_to_user(
                buffer.cast::<c_void>(),
                event.cast::<c_void>(),
                core::mem::size_of::<bindings::input_event>() as c_ulong,
            )
        } != 0
        {
            return -EFAULT;
        }
    }

    0
}
#[cfg(CONFIG_COMPAT)]
kernel::export_c_symbol_gpl!(input_event_to_user);

/// Copy a native input event to userspace.
///
/// # Safety
///
/// Upstream contract: `buffer` is a userspace input-event destination and
/// `event` is a valid native input event.
#[cfg(not(CONFIG_COMPAT))]
#[no_mangle]
pub unsafe extern "C" fn input_event_to_user(
    buffer: *mut c_char,
    event: *const bindings::input_event,
) -> c_int {
    // SAFETY: forwarded upstream usercopy contract.
    if unsafe {
        copy_to_user(
            buffer.cast::<c_void>(),
            event.cast::<c_void>(),
            core::mem::size_of::<bindings::input_event>() as c_ulong,
        )
    } != 0
    {
        return -EFAULT;
    }

    0
}
#[cfg(not(CONFIG_COMPAT))]
kernel::export_c_symbol_gpl!(input_event_to_user);

/// Copy a force-feedback effect from userspace, including the compat custom
/// pointer widening overlay used by 32-bit callers.
///
/// # Safety
///
/// Upstream contract: `buffer` is a userspace effect buffer of size `size`,
/// and `effect` is valid for a complete native `struct ff_effect`.
#[cfg(CONFIG_COMPAT)]
#[no_mangle]
pub unsafe extern "C" fn input_ff_effect_from_user(
    buffer: *const c_char,
    size: usize,
    effect: *mut bindings::ff_effect,
) -> c_int {
    // SAFETY: the helper only inspects current syscall state.
    if unsafe { compat_impl::in_compat_syscall() } {
        if size != core::mem::size_of::<compat_impl::ff_effect_compat>() {
            return -EINVAL;
        }

        let compat_effect = effect.cast::<compat_impl::ff_effect_compat>();

        // SAFETY: `effect` is valid for sizeof(ff_effect) bytes, exactly the
        // upstream memset destination. The first sizeof(ff_effect_compat)
        // bytes are then valid storage for the overlaying compat layout.
        unsafe {
            core::ptr::write_bytes(
                effect.cast::<u8>(),
                0,
                core::mem::size_of::<bindings::ff_effect>(),
            );
        }

        // SAFETY: forwarded upstream usercopy contract; the overlapping
        // layout is the deliberate upstream aliasing composition.
        if unsafe {
            copy_from_user(
                compat_effect.cast::<c_void>(),
                buffer.cast::<c_void>(),
                core::mem::size_of::<compat_impl::ff_effect_compat>() as c_ulong,
            )
        } != 0
        {
            return -EFAULT;
        }

        // SAFETY: after a complete copy the compat overlay is initialized.
        // The native and compat periodic members share the same union offset;
        // the u32 compat pointer at effect offset 0x28 is widened in place
        // exactly as upstream.
        unsafe {
            if (*compat_effect).r#type == bindings::FF_PERIODIC as bindings::__u16
                && (*compat_effect).u.periodic.waveform == bindings::FF_CUSTOM as bindings::__u16
            {
                (*effect).u.periodic.custom_data =
                    compat_impl::compat_ptr((*compat_effect).u.periodic.custom_data).cast::<bindings::__s16>();
            }
        }
    } else {
        if size != core::mem::size_of::<bindings::ff_effect>() {
            return -EINVAL;
        }

        // SAFETY: forwarded upstream usercopy contract.
        if unsafe {
            copy_from_user(
                effect.cast::<c_void>(),
                buffer.cast::<c_void>(),
                core::mem::size_of::<bindings::ff_effect>() as c_ulong,
            )
        } != 0
        {
            return -EFAULT;
        }
    }

    0
}
#[cfg(CONFIG_COMPAT)]
kernel::export_c_symbol_gpl!(input_ff_effect_from_user);

/// Copy a native force-feedback effect from userspace.
///
/// # Safety
///
/// Upstream contract: `buffer` is a userspace native effect buffer of size
/// `size`, and `effect` is valid for a complete native `struct ff_effect`.
#[cfg(not(CONFIG_COMPAT))]
#[no_mangle]
pub unsafe extern "C" fn input_ff_effect_from_user(
    buffer: *const c_char,
    size: usize,
    effect: *mut bindings::ff_effect,
) -> c_int {
    if size != core::mem::size_of::<bindings::ff_effect>() {
        return -EINVAL;
    }

    // SAFETY: forwarded upstream usercopy contract.
    if unsafe {
        copy_from_user(
            effect.cast::<c_void>(),
            buffer.cast::<c_void>(),
            core::mem::size_of::<bindings::ff_effect>() as c_ulong,
        )
    } != 0
    {
        return -EFAULT;
    }

    0
}
#[cfg(not(CONFIG_COMPAT))]
kernel::export_c_symbol_gpl!(input_ff_effect_from_user);

/// Format a bitmask word for the input sysfs/debug interfaces, splitting the
/// 64-bit word into two 32-bit hex words for compat tasks.
///
/// # Safety
///
/// Upstream contract: `buf` is valid for `buf_size` bytes when `buf_size` is
/// positive, with the usual `snprintf` size-zero contract otherwise.
#[cfg(CONFIG_COMPAT)]
#[no_mangle]
pub unsafe extern "C" fn input_bits_to_string(
    buf: *mut c_char,
    buf_size: c_int,
    bits: c_ulong,
    skip_empty: bool,
) -> c_int {
    let mut len: c_int = 0;

    // SAFETY: the helper only inspects current syscall state.
    if unsafe { compat_impl::in_compat_syscall() } {
        let mut dword = (bits >> 32) as u32;
        if dword != 0 || !skip_empty {
            // SAFETY: forwarded upstream snprintf contract.
            len = len.wrapping_add(unsafe {
                bindings::snprintf(
                    buf,
                    buf_size as usize,
                    c"%x ".as_ptr().cast::<c_char>(),
                    dword,
                )
            });
        }

        dword = (bits & 0xffff_ffff as c_ulong) as u32;
        if dword != 0 || !skip_empty || len != 0 {
            let remaining = core::cmp::max(buf_size.wrapping_sub(len), 0);
            // SAFETY: `buf + len` is the upstream arithmetic for the
            // continuation buffer. Kernel snprintf never returns a negative
            // length; wrapping pointer arithmetic preserves the exact C byte
            // computation even for pathological foreign snprintf implementations.
            len = len.wrapping_add(unsafe {
                bindings::snprintf(
                    buf.wrapping_add(len as usize),
                    remaining as usize,
                    c"%x".as_ptr().cast::<c_char>(),
                    dword,
                )
            });
        }
    } else {
        if bits != 0 || !skip_empty {
            // SAFETY: forwarded upstream snprintf contract.
            len = len.wrapping_add(unsafe {
                bindings::snprintf(
                    buf,
                    buf_size as usize,
                    c"%lx".as_ptr().cast::<c_char>(),
                    bits,
                )
            });
        }
    }

    len
}

/// Format a native bitmask word as one hexadecimal long.
///
/// # Safety
///
/// Upstream contract: `buf` is valid for `buf_size` bytes when `buf_size` is
/// positive, with the usual `snprintf` size-zero contract otherwise.
#[cfg(not(CONFIG_COMPAT))]
#[no_mangle]
pub unsafe extern "C" fn input_bits_to_string(
    buf: *mut c_char,
    buf_size: c_int,
    bits: c_ulong,
    skip_empty: bool,
) -> c_int {
    if bits != 0 || !skip_empty {
        // SAFETY: forwarded upstream snprintf contract.
        unsafe {
            bindings::snprintf(
                buf,
                buf_size as usize,
                c"%lx".as_ptr().cast::<c_char>(),
                bits,
            )
        }
    } else {
        0
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(input_compat_rust)]
mod tests {
    use super::*;

    /// Byte-exact comparison written as per-byte assertions so the test code
    /// does not introduce an otherwise unrelated libc-style `bcmp` boundary.
    #[cfg(not(CONFIG_COMPAT))]
    fn assert_bytes_eq(actual: &[u8], expected: &[u8]) {
        assert_eq!(actual.len(), expected.len());
        if actual.len() != expected.len() {
            return;
        }
        let mut i = 0usize;
        while i < actual.len() {
            assert_eq!(actual[i], expected[i]);
            i += 1;
        }
    }

    /// Native 64-bit formatting emits one hexadecimal long with no padding.
    /// This expectation is valid only for the native-only composition; a
    /// direct KUnit-thread call is not a compat syscall context in which the
    /// compat formatting branch can be tested deterministically.
    #[cfg(not(CONFIG_COMPAT))]
    #[test]
    fn bits_to_string_formats_native_hex() {
        let mut buf = [0u8; 64];
        // SAFETY: the kernel byte buffer is valid for its full length.
        let len = unsafe {
            input_bits_to_string(
                buf.as_mut_ptr().cast::<c_char>(),
                buf.len() as c_int,
                0x1234_5678_9abc_def0,
                false,
            )
        };
        assert_eq!(len, 16);
        assert_bytes_eq(&buf[..17], b"123456789abcdef0\0");
    }

    /// A zero bits value honors skip_empty without touching the buffer, while
    /// skip_empty=false still formats the single zero digit. As above, this is
    /// the native-composition expectation.
    #[cfg(not(CONFIG_COMPAT))]
    #[test]
    fn bits_to_string_zero_and_skip_empty() {
        let mut buf = [0xa5u8; 8];
        // SAFETY: the kernel byte buffer is valid for its full length.
        let len = unsafe {
            input_bits_to_string(
                buf.as_mut_ptr().cast::<c_char>(),
                buf.len() as c_int,
                0,
                true,
            )
        };
        assert_eq!(len, 0);
        assert_eq!(buf[0], 0xa5);

        // SAFETY: same valid kernel buffer.
        let len = unsafe {
            input_bits_to_string(
                buf.as_mut_ptr().cast::<c_char>(),
                buf.len() as c_int,
                0,
                false,
            )
        };
        assert_eq!(len, 1);
        assert_bytes_eq(&buf[..2], b"0\0");
    }

    /// The size check precedes usercopy for force-feedback uploads. Size zero
    /// is invalid in both the native and compat compositions, so this ordering
    /// is configuration-independent.
    #[test]
    fn ff_effect_invalid_size_precedes_usercopy() {
        // SAFETY: ff_effect is plain ioctl data with no embedded ownership
        // pointers, so a zeroed fixture is a valid structurally complete double.
        let mut effect: bindings::ff_effect = unsafe { core::mem::zeroed() };

        // SAFETY: size zero is rejected before the null userspace pointer is
        // dereferenced, exactly the upstream ordering under test.
        let ret = unsafe {
            input_ff_effect_from_user(
                core::ptr::null(),
                0,
                core::ptr::addr_of_mut!(effect),
            )
        };
        assert_eq!(ret, -EINVAL);
    }

    /// With the correct native size, a null userspace pointer is reported as
    /// EFAULT rather than faulting the test. The corresponding correct size in
    /// the compat composition is 0x2c rather than the native 0x30, so this
    /// native-size expectation is gated to the native-only composition.
    #[cfg(not(CONFIG_COMPAT))]
    #[test]
    fn ff_effect_null_usercopy_faults_native_size() {
        // SAFETY: ff_effect is plain ioctl data with no embedded ownership
        // pointers, so a zeroed fixture is a valid structurally complete double.
        let mut effect: bindings::ff_effect = unsafe { core::mem::zeroed() };

        // SAFETY: with the correct native size the null userspace source is
        // passed to the architecture usercopy primitive and must produce EFAULT.
        let ret = unsafe {
            input_ff_effect_from_user(
                core::ptr::null(),
                core::mem::size_of::<bindings::ff_effect>(),
                core::ptr::addr_of_mut!(effect),
            )
        };
        assert_eq!(ret, -EFAULT);
    }

    /// Event wrappers convert usercopy failure to -EFAULT on both directions.
    #[test]
    fn event_usercopy_fault_paths() {
        // SAFETY: input_event is plain ioctl data; zeroing is a valid fixture.
        let mut event: bindings::input_event = unsafe { core::mem::zeroed() };

        // SAFETY: null is an invalid userspace source; the primitive reports
        // failure through its byte-count return rather than dereferencing in
        // kernel mode.
        let ret = unsafe {
            input_event_from_user(
                core::ptr::null(),
                core::ptr::addr_of_mut!(event),
            )
        };
        assert_eq!(ret, -EFAULT);

        // SAFETY: null is an invalid userspace destination for the complete
        // native event fixture.
        let ret = unsafe {
            input_event_to_user(
                core::ptr::null_mut(),
                core::ptr::addr_of!(event),
            )
        };
        assert_eq!(ret, -EFAULT);
    }
}
