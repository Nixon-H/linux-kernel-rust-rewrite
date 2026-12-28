// SPDX-License-Identifier: GPL-2.0
/*
 * KUnit tests for the seq_buf API, migrated from lib/tests/seq_buf_kunit.c.
 *
 * Transcription adaptations (documented):
 * - seq_buf inline helpers (clear/init/has_overflowed/buffer_left/used/
 *   str/get_buf/commit/pop) are upstream header static inlines over the
 *   struct fields; transcribed as direct Rust equivalents with identical
 *   semantics. BUG_ON/WARN_ON inside them compile out under this config
 *   exactly as upstream (CONFIG_BUG unset).
 * - DECLARE_SEQ_BUF compound-literal buffers are transcribed as zeroed
 *   Rust arrays whose pointers initialize the seq_buf.
 * - KUNIT_EXPECT_STREQ transcribed as byte-wise C-string comparison.
 * - The capture console is upstream static mutable state written by the
 *   console subsystem from any CPU; transcribed as static mut with the
 *   same object-lifetime semantics, counters as atomics.
 */

//! KUnit tests for seq_buf.

use kernel::bindings;
use kernel::prelude::*;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

unsafe fn seq_buf_clear(s: *mut bindings::seq_buf) {
    unsafe {
        (*s).len = 0;
        if (*s).size != 0 {
            *((*s).buffer as *mut u8) = 0;
        }
    }
}

unsafe fn seq_buf_init(s: *mut bindings::seq_buf, buf: *mut u8, size: usize) {
    unsafe {
        (*s).buffer = buf as *mut _;
        (*s).size = size;
    }
    unsafe { seq_buf_clear(s) };
}

unsafe fn seq_buf_has_overflowed(s: *const bindings::seq_buf) -> bool {
    unsafe { (*s).len > (*s).size }
}

unsafe fn seq_buf_buffer_left(s: *const bindings::seq_buf) -> usize {
    if unsafe { seq_buf_has_overflowed(s) } {
        return 0;
    }
    unsafe { (*s).size - (*s).len }
}

unsafe fn seq_buf_used(s: *const bindings::seq_buf) -> usize {
    unsafe { core::cmp::min((*s).len, (*s).size) }
}

unsafe fn seq_buf_str<'a>(s: *mut bindings::seq_buf) -> &'a core::ffi::CStr {
    unsafe {
        if seq_buf_buffer_left(s) != 0 {
            *(((*s).buffer as *mut u8).add((*s).len)) = 0;
        } else {
            *(((*s).buffer as *mut u8).add((*s).size - 1)) = 0;
        }
        core::ffi::CStr::from_ptr((*s).buffer as *const _)
    }
}

unsafe fn seq_buf_get_buf(s: *mut bindings::seq_buf, bufp: *mut *mut u8) -> usize {
    unsafe {
        if (*s).len < (*s).size {
            *bufp = ((*s).buffer as *mut u8).add((*s).len);
            (*s).size - (*s).len
        } else {
            *bufp = core::ptr::null_mut();
            0
        }
    }
}

unsafe fn seq_buf_commit(s: *mut bindings::seq_buf, num: i32) {
    unsafe {
        if num < 0 {
            (*s).len = (*s).size + 1;
        } else {
            (*s).len += num as usize;
        }
    }
}

unsafe fn seq_buf_pop(s: *mut bindings::seq_buf) -> i32 {
    unsafe {
        if (*s).len == 0 || seq_buf_has_overflowed(s) {
            return -1;
        }
        (*s).len -= 1;
        *(((*s).buffer as *const u8).add((*s).len)) as i32
    }
}

unsafe fn puts(s: *mut bindings::seq_buf, text: &core::ffi::CStr) -> i32 {
    unsafe { bindings::seq_buf_puts(s, text.as_ptr() as *const u8) }
}

unsafe fn putc(s: *mut bindings::seq_buf, c: u8) -> i32 {
    unsafe { bindings::seq_buf_putc(s, c) }
}

unsafe fn str_eq(s: *mut bindings::seq_buf, expected: &core::ffi::CStr) -> bool {
    let got = unsafe { seq_buf_str(s) };
    got == expected
}

macro_rules! declare_seq_buf {
    ($name:ident, $bufname:ident, $size:expr) => {
        let mut $bufname = [0u8; $size];
        let mut $name = bindings::seq_buf {
            buffer: $bufname.as_mut_ptr() as *mut _,
            size: $size,
            len: 0,
        };
    };
}

static SEQ_BUF_PRINTK_MARKED: AtomicU32 = AtomicU32::new(0);
static SEQ_BUF_PRINTK_EMPTY: AtomicU32 = AtomicU32::new(0);
static SEQ_BUF_PRINTK_LAST_WAS_OURS: AtomicBool = AtomicBool::new(false);

const MARKER: &[u8] = b"sbdpkx";

unsafe extern "C" fn seq_buf_printk_capture(
    _con: *mut bindings::console,
    s: *const u8,
    count: core::ffi::c_uint,
) {
    let mut text = s;
    let mut count = count as usize;

    // Strip bracketed prefix groups (timestamp, caller id).
    while count != 0 && unsafe { *text } == b'[' {
        // SAFETY: memchr over the live record bytes.
        let prefix = unsafe { bindings::memchr(text as *const core::ffi::c_void, b']' as i32, count) };
        if prefix.is_null() {
            break;
        }
        let adv = unsafe { (prefix as *const u8).add(1).offset_from(text) } as usize;
        count -= adv;
        text = unsafe { text.add(adv) };
        if count != 0 && unsafe { *text } == b' ' {
            text = unsafe { text.add(1) };
            count -= 1;
        }
    }

    // strnstr over the record bytes for the marker.
    let hay = unsafe { core::slice::from_raw_parts(text, count) };
    if count >= MARKER.len() && hay.windows(MARKER.len()).any(|w| w == MARKER) {
        SEQ_BUF_PRINTK_MARKED.fetch_add(1, Ordering::Relaxed);
        SEQ_BUF_PRINTK_LAST_WAS_OURS.store(true, Ordering::Relaxed);
        return;
    }

    if SEQ_BUF_PRINTK_LAST_WAS_OURS.load(Ordering::Relaxed)
        && (count == 0 || (count == 1 && unsafe { *text } == b'\n'))
    {
        SEQ_BUF_PRINTK_EMPTY.fetch_add(1, Ordering::Relaxed);
    }
    SEQ_BUF_PRINTK_LAST_WAS_OURS.store(false, Ordering::Relaxed);
}

/* The capture console is a kernel-global object while registered: printk()
 * reaches it through the console list from any CPU and the console code
 * writes back into it. Upstream keeps it in static storage for that reason.
 * Here it is transcribed as a zeroed kernel allocation held for the whole
 * test and released after the final unregister, which provides the same
 * object-lifetime guarantees (allocation outlives every registration).
 */
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn seq_buf_printk_run(cap: *mut bindings::console, s: *mut bindings::seq_buf) {
    SEQ_BUF_PRINTK_MARKED.store(0, Ordering::Relaxed);
    SEQ_BUF_PRINTK_EMPTY.store(0, Ordering::Relaxed);
    SEQ_BUF_PRINTK_LAST_WAS_OURS.store(false, Ordering::Relaxed);

    unsafe {
        (*cap).write = Some(seq_buf_printk_capture);
        (*cap).index = -1;
        (*cap).flags = bindings::cons_flags_CON_ENABLED as i16;
        bindings::register_console(cap);
        bindings::seq_buf_do_printk(s, b"\x016".as_ptr() as *const u8);
        bindings::unregister_console(cap);
    }
}

#[kunit_tests(seq_buf_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn seq_buf_init_test() {
        let mut buf = [0u8; 32];
        let mut s = bindings::seq_buf {
            buffer: core::ptr::null_mut(),
            size: 0,
            len: 0,
        };
        unsafe { seq_buf_init(&mut s, buf.as_mut_ptr(), 32) };
        let mut failures = 0u32;
        unsafe {
            if s.size != 32 { failures += 1; }
            if s.len != 0 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_buffer_left(&s) != 32 { failures += 1; }
            if seq_buf_used(&s) != 0 { failures += 1; }
            if seq_buf_str(&mut s) != c"" { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_declare_test() {
        declare_seq_buf!(s, buf, 24);
        let mut failures = 0u32;
        unsafe {
            if s.size != 24 { failures += 1; }
            if s.len != 0 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_buffer_left(&s) != 24 { failures += 1; }
            if seq_buf_used(&s) != 0 { failures += 1; }
            if seq_buf_str(&mut s) != c"" { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_clear_test() {
        declare_seq_buf!(s, buf, 128);
        let mut failures = 0u32;
        unsafe {
            puts(&mut s, c"hello");
            if s.len != 5 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"hello") { failures += 1; }
            seq_buf_clear(&mut s);
            if s.len != 0 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_puts_test() {
        declare_seq_buf!(s, buf, 16);
        let mut failures = 0u32;
        unsafe {
            puts(&mut s, c"hello");
            if seq_buf_used(&s) != 5 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"hello") { failures += 1; }
            puts(&mut s, c" world");
            if seq_buf_used(&s) != 11 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"hello world") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_puts_overflow_test() {
        declare_seq_buf!(s, buf, 10);
        let mut failures = 0u32;
        unsafe {
            puts(&mut s, c"123456789");
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != 9 { failures += 1; }
            puts(&mut s, c"0");
            if !seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != 10 { failures += 1; }
            if !str_eq(&mut s, c"123456789") { failures += 1; }
            seq_buf_clear(&mut s);
            if s.len != 0 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_putc_test() {
        declare_seq_buf!(s, buf, 4);
        let mut failures = 0u32;
        unsafe {
            putc(&mut s, b'a');
            putc(&mut s, b'b');
            putc(&mut s, b'c');
            if seq_buf_used(&s) != 3 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"abc") { failures += 1; }
            putc(&mut s, b'd');
            if seq_buf_used(&s) != 4 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"abc") { failures += 1; }
            putc(&mut s, b'e');
            if seq_buf_used(&s) != 4 { failures += 1; }
            if !seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"abc") { failures += 1; }
            seq_buf_clear(&mut s);
            if s.len != 0 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_pop_test() {
        declare_seq_buf!(s, buf, 8);
        let mut failures = 0u32;
        unsafe {
            if seq_buf_pop(&mut s) != -1 { failures += 1; }
            if s.len != 0 { failures += 1; }
            puts(&mut s, c"hello");
            if seq_buf_pop(&mut s) != b'o' as i32 { failures += 1; }
            if seq_buf_used(&s) != 4 { failures += 1; }
            if !str_eq(&mut s, c"hell") { failures += 1; }
            putc(&mut s, 0xff);
            if seq_buf_pop(&mut s) != 0xff { failures += 1; }
            puts(&mut s, c"abc");
            putc(&mut s, b'd');
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != 8 { failures += 1; }
            if seq_buf_pop(&mut s) != b'd' as i32 { failures += 1; }
            if seq_buf_used(&s) != 7 { failures += 1; }
            if !str_eq(&mut s, c"hellabc") { failures += 1; }

            // Exact-size allocation for the overflow pop path.
            let tbuf = bindings::__kmalloc_noprof(16, bindings::GFP_KERNEL).cast::<u8>();
            if tbuf.is_null() {
                assert_eq!(failures + 1, 0);
                return;
            }
            let mut t = bindings::seq_buf {
                buffer: core::ptr::null_mut(),
                size: 0,
                len: 0,
            };
            seq_buf_init(&mut t, tbuf, 16);
            let fmt = c"%s".as_ptr() as *const u8;
            let arg = c"longer than sixteen".as_ptr() as *const u8;
            if bindings::seq_buf_printf(&mut t, fmt, arg) != -1 { failures += 1; }
            if seq_buf_pop(&mut t) != -1 { failures += 1; }
            if !seq_buf_has_overflowed(&t) { failures += 1; }
            bindings::kfree(tbuf as *const core::ffi::c_void);
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_printf_test() {
        declare_seq_buf!(s, buf, 32);
        let mut failures = 0u32;
        unsafe {
            bindings::seq_buf_printf(&mut s, c"hello %s".as_ptr() as *const u8, c"world".as_ptr() as *const u8);
            if seq_buf_used(&s) != 11 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"hello world") { failures += 1; }
            bindings::seq_buf_printf(&mut s, c" %d".as_ptr() as *const u8, 123);
            if seq_buf_used(&s) != 15 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"hello world 123") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_printf_overflow_test() {
        declare_seq_buf!(s, buf, 16);
        let mut failures = 0u32;
        unsafe {
            bindings::seq_buf_printf(&mut s, c"%lu".as_ptr() as *const u8, 1234567890usize);
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != 10 { failures += 1; }
            if !str_eq(&mut s, c"1234567890") { failures += 1; }
            bindings::seq_buf_printf(&mut s, c"%s".as_ptr() as *const u8, c"abcdefghij".as_ptr() as *const u8);
            if !seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != 16 { failures += 1; }
            if !str_eq(&mut s, c"1234567890abcde") { failures += 1; }
            seq_buf_clear(&mut s);
            if s.len != 0 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_get_buf_commit_test() {
        declare_seq_buf!(s, buf, 16);
        let mut failures = 0u32;
        unsafe {
            let mut p: *mut u8 = core::ptr::null_mut();
            let len = seq_buf_get_buf(&mut s, &mut p);
            if len != 16 { failures += 1; }
            if p.is_null() { failures += 1; }
            core::ptr::copy_nonoverlapping(b"hello".as_ptr(), p, 5);
            seq_buf_commit(&mut s, 5);
            if seq_buf_used(&s) != 5 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"hello") { failures += 1; }

            let len = seq_buf_get_buf(&mut s, &mut p);
            if len != 11 { failures += 1; }
            if p.is_null() { failures += 1; }
            core::ptr::copy_nonoverlapping(b" worlds!".as_ptr(), p, 8);
            seq_buf_commit(&mut s, 6);
            if seq_buf_used(&s) != 11 { failures += 1; }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if !str_eq(&mut s, c"hello world") { failures += 1; }

            let len = seq_buf_get_buf(&mut s, &mut p);
            if len != 5 { failures += 1; }
            if p.is_null() { failures += 1; }
            seq_buf_commit(&mut s, -1);
            if !seq_buf_has_overflowed(&s) { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_putmem_hex_test() {
        declare_seq_buf!(s, buf, 24);
        let data: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let expected = c"0706050403020100 0908 ";
        let mut failures = 0u32;
        unsafe {
            if bindings::seq_buf_putmem_hex(&mut s, data.as_ptr() as *const core::ffi::c_void, 10) != 0 {
                failures += 1;
            }
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != expected.to_bytes().len() { failures += 1; }
            if !str_eq(&mut s, expected) { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_putmem_hex_overflow_test() {
        declare_seq_buf!(s, buf, 20);
        let data: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let expected = c"0706050403020100 ";
        let mut failures = 0u32;
        unsafe {
            if bindings::seq_buf_putmem_hex(&mut s, data.as_ptr() as *const core::ffi::c_void, 10) != -1 {
                failures += 1;
            }
            if !seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != 20 { failures += 1; }
            if !str_eq(&mut s, expected) { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn seq_buf_do_printk_test() {
        declare_seq_buf!(s, sbuf, 8);
        declare_seq_buf!(t, tbuf, 16);
        declare_seq_buf!(u, ubuf, 8);
        let mut failures = 0u32;
        unsafe {
            let cap = bindings::__kmalloc_noprof(
                core::mem::size_of::<bindings::console>(),
                bindings::GFP_KERNEL,
            )
            .cast::<bindings::console>();
            assert!(!cap.is_null());
            core::ptr::write_bytes(cap as *mut u8, 0, core::mem::size_of::<bindings::console>());
            let nm = b"sbufcap\0";
            for (i, b) in nm.iter().enumerate() {
                (*cap).name[i] = *b as _;
            }
            puts(&mut s, c"sbdpkx");
            putc(&mut s, b'\n');
            putc(&mut s, b'!');
            if seq_buf_has_overflowed(&s) { failures += 1; }
            if seq_buf_used(&s) != 8 { failures += 1; }
            if bindings::strlen(seq_buf_str(&mut s).as_ptr() as *const u8) != 7 { failures += 1; }

            seq_buf_printk_run(cap, &mut s);
            if SEQ_BUF_PRINTK_MARKED.load(Ordering::Relaxed) != 1 { failures += 1; }
            if SEQ_BUF_PRINTK_EMPTY.load(Ordering::Relaxed) != 0 { failures += 1; }

            puts(&mut t, c"sbdpkx\nsbdpkx");
            if seq_buf_has_overflowed(&t) { failures += 1; }
            seq_buf_printk_run(cap, &mut t);
            if SEQ_BUF_PRINTK_MARKED.load(Ordering::Relaxed) != 2 { failures += 1; }
            if SEQ_BUF_PRINTK_EMPTY.load(Ordering::Relaxed) != 0 { failures += 1; }

            puts(&mut u, c"sbdpkx\n");
            if bindings::seq_buf_puts(&mut u, c"yy".as_ptr() as *const u8) != -1 { failures += 1; }
            if !seq_buf_has_overflowed(&u) { failures += 1; }
            if u.len != u.size + 1 { failures += 1; }
            seq_buf_printk_run(cap, &mut u);
            if SEQ_BUF_PRINTK_MARKED.load(Ordering::Relaxed) != 1 { failures += 1; }
            if SEQ_BUF_PRINTK_EMPTY.load(Ordering::Relaxed) != 0 { failures += 1; }
            bindings::kfree(cap as *const core::ffi::c_void);
        }
        assert_eq!(failures, 0);
    }
}

struct SeqBufKunitRust;

impl kernel::Module for SeqBufKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(SeqBufKunitRust)
    }
}

module! {
    type: SeqBufKunitRust,
    name: "seq_buf_kunit",
    authors: ["Linux kernel community"],
    description: "Runtime test cases for seq_buf string API",
    license: "GPL",
}
