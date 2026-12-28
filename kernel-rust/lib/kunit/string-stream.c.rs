// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/string-stream.c — KUnit string-stream builder — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y, CONFIG_DEBUG_LIST=y,
//! CONFIG_LIST_HARDENED=y, CONFIG_PREEMPTION=y, CONFIG_JUMP_LABEL is unset.
//! Object-verified layout: string_stream length=0x0, fragments=0x8,
//! lock=0x18, gfp=0x1c, append_newlines=0x20, size=0x28; fragment node=0x0,
//! fragment=0x10, size=0x18. task kunit_test=0x780. List poisons are
//! 0xdead000000000100 and 0xdead000000000122. Allocations use the variable-size
//! __kmalloc_noprof path, exactly like upstream when size/gfp are not both
//! compile-time constant. The pristine object has no exports or .modinfo.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};

const ENOMEM: c_int = 12;
const MAX_ERRNO_RANGE_START: usize = 0xfffffffffffff000;
const LIST_POISON1: usize = 0xdead000000000100;
const LIST_POISON2: usize = 0xdead000000000122;

const _: () = assert!(core::mem::size_of::<StringStream>() == 0x28);
const _: () = assert!(core::mem::offset_of!(StringStream, fragments) == 0x8);
const _: () = assert!(core::mem::offset_of!(StringStream, lock) == 0x18);
const _: () = assert!(core::mem::offset_of!(StringStream, gfp) == 0x1c);
const _: () = assert!(core::mem::offset_of!(StringStream, append_newlines) == 0x20);
const _: () = assert!(core::mem::size_of::<StringStreamFragment>() == 0x18);
const _: () = assert!(core::mem::offset_of!(StringStreamFragment, fragment) == 0x10);
const _: () = assert!(core::mem::size_of::<bindings::__va_list_tag>() == 0x18);
const _: () = assert!(core::mem::align_of::<bindings::__va_list_tag>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, kunit_test) == 0x780);

unsafe extern "C" {
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

/// Internal string-stream fragment layout from lib/kunit/string-stream.h.
#[repr(C)]
pub struct StringStreamFragment {
    node: bindings::list_head,
    fragment: *mut c_char,
}

/// Internal string-stream layout from lib/kunit/string-stream.h.
#[repr(C)]
pub struct StringStream {
    length: usize,
    fragments: bindings::list_head,
    lock: bindings::spinlock_t,
    gfp: bindings::gfp_t,
    append_newlines: bool,
}

type GetStaticStubAddress =
    unsafe extern "C" fn(*mut bindings::kunit, *mut c_void) -> *mut c_void;

/// Exact kunit_hooks_table layout used by hooks.c.
#[repr(C)]
struct KunitHooksTable {
    fail_current_test: *mut c_void,
    get_static_stub_address: Option<GetStaticStubAddress>,
    is_suppressed_warning: *mut c_void,
}

unsafe extern "C" {
    #[link_name = "kunit_hooks"]
    static KUNIT_HOOKS: KunitHooksTable;
}

/// Exact two-byte .rodata.str1.1 contents: newline plus its NUL terminator.
#[link_section = ".rodata.str1.1"]
static STRING_STREAM_STRINGS: [u8; 2] = *b"\n\0";

#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    ptr as usize > MAX_ERRNO_RANGE_START
}

#[inline(always)]
fn is_err_or_null(ptr: *const c_void) -> bool {
    ptr.is_null() || is_err(ptr)
}

#[inline(always)]
fn err_ptr<T>(err: c_int) -> *mut T {
    (err as isize as usize) as *mut T
}

#[inline(always)]
unsafe fn kmalloc(size: usize, gfp: bindings::gfp_t) -> *mut c_void {
    // SAFETY: size and flags are forwarded from the upstream allocation site;
    // the caller handles a null result exactly as in C.
    unsafe { bindings::__kmalloc_noprof(size, gfp) }
}

#[inline(always)]
unsafe fn kzalloc(size: usize, gfp: bindings::gfp_t) -> *mut c_void {
    // SAFETY: size and flags are forwarded from the upstream allocation site;
    // __GFP_ZERO is the exact kzalloc composition.
    unsafe { bindings::__kmalloc_noprof(size, gfp | bindings::__GFP_ZERO) }
}

#[inline(always)]
unsafe fn spin_lock(lock: *mut bindings::spinlock_t) {
    // SAFETY: caller supplies a valid initialized spinlock. spinlock_t begins
    // with the raw spinlock representation in this configuration.
    unsafe { bindings::_raw_spin_lock(lock as *mut bindings::raw_spinlock_t) }
}

#[inline(always)]
unsafe fn spin_unlock(lock: *mut bindings::spinlock_t) {
    // SAFETY: caller owns the lock acquired by the matching spin_lock().
    unsafe { bindings::_raw_spin_unlock(lock as *mut bindings::raw_spinlock_t) }
}

#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: caller supplies live list nodes and serializes insertion with
    // the stream lock.
    unsafe {
        let prev = (*head).prev;
        if !__list_add_valid_or_report(new, prev, head) {
            return;
        }
        (*new).next = head;
        (*new).prev = prev;
        (*head).prev = new;
        (*prev).next = new;
    }
}

#[inline(always)]
unsafe fn list_del(entry: *mut bindings::list_head) {
    // SAFETY: caller supplies a live linked list node protected by the stream
    // lock. Poison stores are unconditional exactly as upstream list_del().
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            (*next).prev = prev;
            (*prev).next = next;
        }
        (*entry).next = LIST_POISON1 as *mut bindings::list_head;
        (*entry).prev = LIST_POISON2 as *mut bindings::list_head;
    }
}

/// Read the current task through the x86 `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: exact x86 const current-task per-cpu read; no state is mutated.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// kunit_get_current_test composition for CONFIG_JUMP_LABEL=n.
#[inline(always)]
unsafe fn kunit_get_current_test() -> *mut bindings::kunit {
    // SAFETY: kunit_running is a static key whose atomic counter is positive
    // exactly when the branch is enabled in this no-jump-label configuration.
    unsafe {
        let enabled = core::ptr::read_volatile(core::ptr::addr_of!(
            bindings::kunit_running.key.enabled.counter
        ));
        if enabled <= 0 {
            return core::ptr::null_mut();
        }
        (*get_current()).kunit_test
    }
}

unsafe fn alloc_string_stream_fragment(
    len: c_int,
    gfp: bindings::gfp_t,
) -> *mut StringStreamFragment {
    // SAFETY: allocation results are checked before use. The int length is
    // sign-extended to size_t exactly as in the upstream kmalloc call.
    unsafe {
        let frag = kzalloc(
            core::mem::size_of::<StringStreamFragment>(),
            gfp,
        ) as *mut StringStreamFragment;
        if frag.is_null() {
            return err_ptr(-ENOMEM);
        }

        (*frag).fragment = kmalloc(len as isize as usize, gfp) as *mut c_char;
        if (*frag).fragment.is_null() {
            bindings::kfree(frag as *const c_void);
            return err_ptr(-ENOMEM);
        }

        frag
    }
}

unsafe fn string_stream_fragment_destroy(frag: *mut StringStreamFragment) {
    // SAFETY: the stream lock protects this node, and the fragment/string
    // allocations are owned by the fragment being destroyed.
    unsafe {
        list_del(core::ptr::addr_of_mut!((*frag).node));
        bindings::kfree((*frag).fragment as *const c_void);
        bindings::kfree(frag as *const c_void);
    }
}

/// Add a formatted string to a string stream using an existing va_list.
///
/// # Safety
///
/// `stream`, `fmt`, and `args` must satisfy the upstream C printf/va_list
/// contracts.
#[no_mangle]
pub unsafe extern "C" fn string_stream_vadd(
    stream: *mut StringStream,
    fmt: *const c_char,
    args: *mut bindings::__va_list_tag,
) -> c_int {
    // SAFETY: forwarded upstream API contract. The first va_list copy is a
    // bitwise copy of the 24-byte x86-64 va object; va_end is a no-op here.
    unsafe {
        let mut args_for_counting = bindings::__va_list_tag {
            gp_offset: (*args).gp_offset,
            fp_offset: (*args).fp_offset,
            overflow_arg_area: (*args).overflow_arg_area,
            reg_save_area: (*args).reg_save_area,
        };

        let mut buf_len = bindings::vsnprintf(
            core::ptr::null_mut(),
            0,
            fmt,
            core::ptr::addr_of_mut!(args_for_counting),
        );
        if buf_len == 0 {
            return 0;
        }

        if (*stream).append_newlines {
            buf_len = buf_len.wrapping_add(1);
        }
        buf_len = buf_len.wrapping_add(1);

        let frag_container = alloc_string_stream_fragment(buf_len, (*stream).gfp);
        if is_err(frag_container as *const c_void) {
            return frag_container as isize as c_int;
        }

        let fragment = (*frag_container).fragment;
        let result_len = if (*stream).append_newlines {
            let mut result_len = bindings::vsnprintf(
                fragment,
                buf_len.wrapping_sub(1) as isize as usize,
                fmt,
                args,
            );

            if *fragment.offset(result_len as isize - 1) != b'\n' as c_char {
                let copied = bindings::sized_strscpy(
                    fragment.offset(result_len as isize),
                    STRING_STREAM_STRINGS.as_ptr() as *const c_char,
                    buf_len.wrapping_sub(result_len) as isize as usize,
                );
                result_len = result_len.wrapping_add(copied as c_int);
            }
            result_len
        } else {
            bindings::vsnprintf(fragment, buf_len as isize as usize, fmt, args)
        };

        spin_lock(core::ptr::addr_of_mut!((*stream).lock));
        (*stream).length = (*stream)
            .length
            .wrapping_add(result_len as isize as usize);
        list_add_tail(
            core::ptr::addr_of_mut!((*frag_container).node),
            core::ptr::addr_of_mut!((*stream).fragments),
        );
        spin_unlock(core::ptr::addr_of_mut!((*stream).lock));

        0
    }
}

/// Add a formatted string to a string stream.
///
/// # Safety
///
/// `stream` and `fmt` must satisfy the upstream C printf contract, and the
/// variadic arguments must match `fmt`.
#[no_mangle]
pub unsafe extern "C" fn string_stream_add(
    stream: *mut StringStream,
    fmt: *const c_char,
    mut args: ...
) -> c_int {
    // SAFETY: Rust's VaList is ABI-compatible with the x86-64 C va_list and
    // has the same 24-byte transparent representation as __va_list_tag. It is
    // live for the entire forwarded call; dropping it performs the no-op
    // va_end intrinsic.
    unsafe {
        string_stream_vadd(
            stream,
            fmt,
            core::ptr::addr_of_mut!(args) as *mut bindings::__va_list_tag,
        )
    }
}

/// Clear all fragments and reset the length of a string stream.
///
/// # Safety
///
/// `stream` must be a live string-stream object.
#[no_mangle]
pub unsafe extern "C" fn string_stream_clear(stream: *mut StringStream) {
    // SAFETY: forwarded upstream API contract. The safe iterator's next node
    // is sampled before each destruction exactly as list_for_each_entry_safe.
    unsafe {
        spin_lock(core::ptr::addr_of_mut!((*stream).lock));
        let head = core::ptr::addr_of_mut!((*stream).fragments);
        let mut node = (*head).next;
        let mut next = (*node).next;

        while node != head {
            string_stream_fragment_destroy(node as *mut StringStreamFragment);
            node = next;
            next = (*node).next;
        }

        (*stream).length = 0;
        spin_unlock(core::ptr::addr_of_mut!((*stream).lock));
    }
}

/// Destroy a string stream, first honoring KUnit static-stub redirection.
///
/// # Safety
///
/// `stream` must be null, an error pointer, or a live string-stream object,
/// exactly as accepted by the upstream C API.
#[no_mangle]
pub unsafe extern "C" fn string_stream_destroy(stream: *mut StringStream) {
    // SAFETY: forwarded upstream API contract. The hooks table entry is the
    // upstream get_static_stub_address function pointer; replacement is only
    // transmuted to a function pointer after the non-null check.
    unsafe {
        let current_test = kunit_get_current_test();
        if !current_test.is_null() {
            let get_static_stub = core::ptr::read(core::ptr::addr_of!(
                KUNIT_HOOKS.get_static_stub_address
            ))
            .unwrap_unchecked();
            let replacement = get_static_stub(
                current_test,
                string_stream_destroy as *mut c_void,
            );
            if !replacement.is_null() {
                let replacement_fn = core::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(*mut StringStream),
                >(replacement);
                replacement_fn(stream);
                return;
            }
        }

        if is_err_or_null(stream as *const c_void) {
            return;
        }

        string_stream_clear(stream);
        bindings::kfree(stream as *const c_void);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn resource_free_string_stream(p: *mut c_void) {
    // SAFETY: KUnit passes the string stream registered as this action's
    // context.
    unsafe { string_stream_destroy(p as *mut StringStream) }
}

/// Concatenate a string stream into a newly allocated NUL-terminated string.
///
/// # Safety
///
/// `stream` must be a live string-stream object.
#[no_mangle]
pub unsafe extern "C" fn string_stream_get_string(
    stream: *mut StringStream,
) -> *mut c_char {
    // SAFETY: forwarded upstream API contract. seq_buf initialization and the
    // locked forward list traversal mirror the C implementation.
    unsafe {
        let buf_len = (*stream).length.wrapping_add(1);
        let buf = kzalloc(buf_len, (*stream).gfp) as *mut c_char;
        if buf.is_null() {
            return core::ptr::null_mut();
        }

        let mut sb = bindings::seq_buf {
            buffer: buf,
            size: buf_len,
            len: 0,
        };
        if buf_len != 0 {
            *buf = 0;
        }

        spin_lock(core::ptr::addr_of_mut!((*stream).lock));
        let head = core::ptr::addr_of_mut!((*stream).fragments);
        let mut node = (*head).next;
        while node != head {
            let frag = node as *mut StringStreamFragment;
            bindings::seq_buf_puts(core::ptr::addr_of_mut!(sb), (*frag).fragment);
            node = (*node).next;
        }
        spin_unlock(core::ptr::addr_of_mut!((*stream).lock));

        buf
    }
}

/// Append the contents of one string stream to another.
///
/// # Safety
///
/// Both streams must be live string-stream objects.
#[no_mangle]
pub unsafe extern "C" fn string_stream_append(
    stream: *mut StringStream,
    other: *mut StringStream,
) -> c_int {
    // SAFETY: forwarded upstream API contract. `other_content` is a kzalloc'd
    // string owned by this function and is freed before returning.
    unsafe {
        let other_content = string_stream_get_string(other);
        if other_content.is_null() {
            return -ENOMEM;
        }

        let ret = string_stream_add(stream, other_content);
        bindings::kfree(other_content as *const c_void);
        ret
    }
}

/// Return whether a string stream has no fragments.
///
/// # Safety
///
/// `stream` must be a live string-stream object.
#[no_mangle]
pub unsafe extern "C" fn string_stream_is_empty(stream: *mut StringStream) -> bool {
    // SAFETY: forwarded upstream API contract; the list head is valid for the
    // empty comparison.
    unsafe {
        let head = core::ptr::addr_of_mut!((*stream).fragments);
        (*head).next == head
    }
}

/// Allocate and initialize a string stream.
///
/// # Safety
///
/// `gfp` must be a valid GFP mask for the caller's context.
#[no_mangle]
pub unsafe extern "C" fn alloc_string_stream(gfp: bindings::gfp_t) -> *mut StringStream {
    // SAFETY: allocation is checked before use. Initialization performs the
    // exact gfp store, self-referential list-head stores, and zero spinlock
    // initialization of the C implementation.
    unsafe {
        let stream = kzalloc(core::mem::size_of::<StringStream>(), gfp) as *mut StringStream;
        if stream.is_null() {
            return err_ptr(-ENOMEM);
        }

        (*stream).gfp = gfp;
        let head = core::ptr::addr_of_mut!((*stream).fragments);
        (*head).next = head;
        (*head).prev = head;
        (*stream).lock = core::mem::zeroed();

        stream
    }
}

/// Allocate a KUnit-managed string stream.
///
/// # Safety
///
/// `test` must be a live KUnit test object and `gfp` must be valid.
#[no_mangle]
pub unsafe extern "C" fn kunit_alloc_string_stream(
    test: *mut bindings::kunit,
    gfp: bindings::gfp_t,
) -> *mut StringStream {
    // SAFETY: forwarded upstream API contract. The action-reset path performs
    // immediate destruction on registration failure through the registered
    // resource_free_string_stream action, exactly as in C.
    unsafe {
        let stream = alloc_string_stream(gfp);
        if is_err(stream as *const c_void) {
            return stream;
        }

        if bindings::kunit_add_action_or_reset(
            test,
            Some(resource_free_string_stream),
            stream as *mut c_void,
        ) != 0
        {
            return err_ptr(-ENOMEM);
        }

        stream
    }
}

/// Free a KUnit-managed string stream early.
///
/// # Safety
///
/// `test` and `stream` must satisfy the upstream C API ownership contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_free_string_stream(
    test: *mut bindings::kunit,
    stream: *mut StringStream,
) {
    // SAFETY: forwarded upstream API contract.
    unsafe {
        bindings::kunit_release_action(
            test,
            Some(resource_free_string_stream),
            stream as *mut c_void,
        )
    }
}
