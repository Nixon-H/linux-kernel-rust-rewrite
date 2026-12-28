// SPDX-License-Identifier: GPL-2.0
//! Migration of lib/string.c — the generic string/memory function family.
//!
//! Arch-overlap reality documented: on x86-64 the hot copy/set path
//! (memcpy/memset/memset16/32/64/memmove) comes from arch/x86/lib asm and is
//! NOT part of this file's compiled surface. This migration covers the exact
//! live surface verified in the reference vmlinux string.o: the str* family,
//! sized_strscpy (word-at-a-time exact), memcmp/bcmp/memchr/memscan/
//! memchr_inv, strstr/strnstr, skip_spaces/strim.
//!
//! tolower composition: the upstream table-driven isupper() is mathematically
//! identical to the ASCII range test for all 256 byte values (the kernel
//! _ctype high half is zero-filled); transcribed as the range test with this
//! note.
#![allow(dead_code)]
// The migration intentionally redefines compiler-runtime symbols (strlen,
// memcmp, memchr and family) with exact upstream semantics — that IS the
// migration. rustc's redefining_runtime_symbols lint is designed for
// accidental userland clashes; silenced here with justification.
#![allow(unknown_lints)]
#![allow(suspicious_runtime_symbol_definitions)]
use kernel::ffi::{c_char, c_int, c_uchar, c_void};
use kernel::prelude::*;

const __LOG_PREFIX: &[u8] = b"string\0";

// ---------- primitives ----------

#[inline(always)]
unsafe fn rd8(p: *const c_uchar) -> u8 {
    unsafe { core::ptr::read_volatile(p) }
}

#[inline(always)]
unsafe fn wr8(p: *mut c_uchar, v: u8) {
    unsafe { core::ptr::write_volatile(p, v) }
}

// exact upstream composition: tolower is a direct indexed byte load from
// the exported _ctype table (oracle: mov (%rcx-indexed),%r8b with R_X86_64_32S
// _ctype relocation) — NOT an arithmetic fold.
extern "C" {
    static _ctype: [u8; 256];
}

/// upstream tolower — exact bit-trick composition, oracle-verified:
/// _ctype[c] is the classification BITMASK; _U (uppercase) is bit 0x01.
/// (mask << 5) & 0x20 isolates 0x20 exactly when uppercase; adding folds
/// 'A'→'a' — GCC compiles the isupper?c+32:c select into this branchless
/// form. NOT a lowercase-mapping table — verified against oracle disassembly
/// after wave-8 boot caught strcasecmp semantic failures.
#[inline(always)]
unsafe fn tolower_lower(c: u8) -> u8 {
    unsafe {
        let mask = _ctype[c as usize];
        c.wrapping_add((mask << 5) & 0x20)
    }
}

// ---------- case-insensitive comparison ----------

/// upstream strncasecmp — exact do-while with --len termination.
#[export]
pub unsafe extern "C" fn strncasecmp(s1: *const c_char, s2: *const c_char, len: usize) -> c_int {
    unsafe {
        if len == 0 {
            return 0;
        }
        let mut a = s1 as *const c_uchar;
        let mut b = s2 as *const c_uchar;
        let mut c1: u8;
        let mut c2: u8;
        let mut len = len;
        loop {
            c1 = rd8(a); a = a.add(1);
            c2 = rd8(b); b = b.add(1);
            if c1 == 0 || c2 == 0 {
                break;
            }
            if c1 != c2 {
                c1 = tolower_lower(c1);
                c2 = tolower_lower(c2);
                if c1 != c2 {
                    break;
                }
            }
            len -= 1;
            if len == 0 {
                break;
            }
        }
        c1 as c_int - c2 as c_int
    }
}

/// upstream strcasecmp.
#[export]
pub unsafe extern "C" fn strcasecmp(s1: *const c_char, s2: *const c_char) -> c_int {
    unsafe {
        let mut a = s1 as *const c_uchar;
        let mut b = s2 as *const c_uchar;
        loop {
            let c1 = tolower_lower(rd8(a)); a = a.add(1);
            let c2 = tolower_lower(rd8(b)); b = b.add(1);
            if !(c1 == c2 && c1 != 0) {
                return c1 as c_int - c2 as c_int;
            }
        }
    }
}

// ---------- sized_strscpy — word-at-a-time exact ----------

// Word-at-a-time constants — x86-64 little-endian branch, verified against
// asm-generic/word-at-a-time.h: REPEAT_BYTE(x) = (~0ul/0xff)*x.
const WAAT_ONE_BITS: u64 = 0x0101010101010101;
const WAAT_HIGH_BITS: u64 = 0x8080808080808080;
// LE branch of ALLBUTLAST_BYTE_MASK: ~0ul >> 8.
const ALLBUTLAST_BYTE_MASK: u64 = !0u64 >> 8;

/// upstream has_zero — LE exact.
#[inline(always)]
fn waat_has_zero(a: u64) -> u64 {
    (a.wrapping_sub(WAAT_ONE_BITS) & !a) & WAAT_HIGH_BITS
}

/// upstream create_zero_mask — LE exact (prep_zero_mask is identity on LE).
#[inline(always)]
fn waat_create_zero_mask(bits: u64) -> u64 {
    (bits.wrapping_sub(1) & !bits) >> 7
}

/// upstream find_zero via count_masked_bytes — 64-bit exact.
#[inline(always)]
fn waat_find_zero(mask: u64) -> u64 {
    mask.wrapping_mul(0x0001020304050608u64) >> 56
}

/// upstream sized_strscpy — exact transcription of the live config path.
///
/// Config resolution documented: CONFIG_DCACHE_WORD_ACCESS=y on x86-64, so
/// both unaligned-access max-adjustment blocks (`#ifndef
/// CONFIG_DCACHE_WORD_ACCESS`) compile away and `max` is always `count`;
/// CONFIG_KMSAN is unset so the KMSAN max=0 guard is inert. The zeropad
/// load — the single asm primitive carrying an exception-table entry — is
/// composed through rust_helper_load_unaligned_zeropad; every other element
/// of the word-at-a-time machinery is transcribed exactly.
#[export]
pub unsafe extern "C" fn sized_strscpy(dest: *mut c_char, src: *const c_char, count: usize) -> isize {
    unsafe {
        let max = count;
        let mut res: usize = 0;
        let mut count = count;

        // count == 0 || WARN_ON_ONCE(count > INT_MAX) — control flow exact;
        // the WARN diagnostic composition is documented (returns true once).
        if count == 0 || count > i32::MAX as usize {
            return -(7i32) as isize; // -E2BIG
        }

        let mut max = max;
        while max >= core::mem::size_of::<usize>() {
            let c = rust_helper_load_unaligned_zeropad(
                (src as *const c_uchar).add(res) as *const c_void
            ) as u64;
            let data = waat_has_zero(c);
            if data != 0 {
                let data = waat_create_zero_mask(data);
                // zero_bytemask is identity on LE
                let out = c & data;
                core::ptr::write_volatile((dest as *mut c_uchar).add(res) as *mut u64, out);
                return (res + waat_find_zero(data) as usize) as isize;
            }
            count -= core::mem::size_of::<usize>();
            if count == 0 {
                // upstream unlikely(!count) — exact
                let c = c & ALLBUTLAST_BYTE_MASK;
                core::ptr::write_volatile((dest as *mut c_uchar).add(res) as *mut u64, c);
                return -(7i32) as isize; // -E2BIG
            }
            core::ptr::write_volatile((dest as *mut c_uchar).add(res) as *mut u64, c);
            res += core::mem::size_of::<usize>();
            max -= core::mem::size_of::<usize>();
        }

        while count > 1 {
            let c = rd8((src as *const c_uchar).add(res));
            wr8((dest as *mut c_uchar).add(res), c);
            if c == 0 {
                return res as isize;
            }
            res += 1;
            count -= 1;
        }

        // Force NUL-termination.
        wr8((dest as *mut c_uchar).add(res), 0);

        // Return E2BIG if the source didn't stop
        if rd8((src as *const c_uchar).add(res)) != 0 {
            -(7i32) as isize // -E2BIG
        } else {
            res as isize
        }
    }
}

// ---------- copy/concatenate family ----------

/// upstream strcpy.
#[export]
pub unsafe extern "C" fn strcpy(dest: *mut c_char, src: *const c_char) -> *mut c_char {
    unsafe {
        let tmp = dest;
        let mut d = dest as *mut c_uchar;
        let mut s = src as *const c_uchar;
        loop {
            let v = rd8(s); s = s.add(1);
            wr8(d, v); d = d.add(1);
            if v == 0 {
                break;
            }
        }
        tmp
    }
}

/// upstream stpcpy — returns pointer to the new NUL terminator.
/// Exported via export_c_symbol: stpcpy has no bindgen-visible declaration
/// in this tree (arch header arrangement), so signature verification is
/// against the exact upstream prototype documented here:
/// `char *stpcpy(char *dest, const char *src)`.
#[no_mangle]
pub unsafe extern "C" fn stpcpy(dest: *mut c_char, src: *const c_char) -> *mut c_char {
    unsafe {
        let mut d = dest as *mut c_uchar;
        let mut s = src as *const c_uchar;
        loop {
            let v = rd8(s); s = s.add(1);
            wr8(d, v); d = d.add(1);
            if v == 0 {
                break;
            }
        }
        (d.sub(1)) as *mut c_char
    }
}

/// upstream strcat.
#[export]
pub unsafe extern "C" fn strcat(dest: *mut c_char, src: *const c_char) -> *mut c_char {
    unsafe {
        let tmp = dest;
        let mut d = dest as *mut c_uchar;
        let mut s = src as *const c_uchar;
        while rd8(d) != 0 {
            d = d.add(1);
        }
        loop {
            let v = rd8(s); s = s.add(1);
            wr8(d, v); d = d.add(1);
            if v == 0 {
                break;
            }
        }
        tmp
    }
}

/// upstream strncat — exact --count break inside the copy loop.
#[export]
pub unsafe extern "C" fn strncat(dest: *mut c_char, src: *const c_char, count: usize) -> *mut c_char {
    unsafe {
        let tmp = dest;
        let mut count = count;
        if count != 0 {
            let mut d = dest as *mut c_uchar;
            let mut s = src as *const c_uchar;
            while rd8(d) != 0 {
                d = d.add(1);
            }
            loop {
                let v = rd8(s); s = s.add(1);
                wr8(d, v); d = d.add(1);
                if v == 0 {
                    break;
                }
                count -= 1;
                if count == 0 {
                    break;
                }
            }
        }
        tmp
    }
}

/// upstream strlcat — strlen composition + builtin memcpy copyback.
#[export]
pub unsafe extern "C" fn strlcat(dest: *mut c_char, src: *const c_char, count: usize) -> usize {
    unsafe {
        let dsize = strlen(dest);
        let len = strlen(src);
        let res = dsize.wrapping_add(len);
        // upstream BUG_ON(dsize >= count) — exact bare-ud2 composition for
        // this config (CONFIG_BUG off: no bug table, conditional trap only —
        // oracle-verified jae→ud2 layout).
        if dsize >= count {
            core::arch::asm!("ud2", options(noreturn, nostack));
        }
        let d = (dest as *mut c_uchar).add(dsize);
        let count2 = count - dsize;
        let mut len = len;
        if len >= count2 {
            len = count2 - 1;
        }
        // __builtin_memcpy composition — arch memcpy extern
        memcpy_arch(d as *mut c_void, src as *const c_void, len);
        wr8(d.add(len), 0);
        res
    }
}

extern "C" {
    fn memcpy(dest: *mut c_void, src: *const c_void, count: usize) -> *mut c_void;
    fn rust_helper_load_unaligned_zeropad(addr: *const c_void) -> usize;
}

unsafe fn memcpy_arch(dest: *mut c_void, src: *const c_void, count: usize) {
    unsafe { memcpy(dest, src, count) };
}

// ---------- comparison family ----------

/// upstream strcmp — exact sign normalization.
#[export]
pub unsafe extern "C" fn strcmp(cs: *const c_char, ct: *const c_char) -> c_int {
    unsafe {
        let mut a = cs as *const c_uchar;
        let mut b = ct as *const c_uchar;
        loop {
            let c1 = rd8(a); a = a.add(1);
            let c2 = rd8(b); b = b.add(1);
            if c1 != c2 {
                return if c1 < c2 { -1 } else { 1 };
            }
            if c1 == 0 {
                break;
            }
        }
        0
    }
}

/// upstream strncmp.
#[export]
pub unsafe extern "C" fn strncmp(cs: *const c_char, ct: *const c_char, count: usize) -> c_int {
    unsafe {
        let mut a = cs as *const c_uchar;
        let mut b = ct as *const c_uchar;
        let mut count = count;
        while count != 0 {
            let c1 = rd8(a); a = a.add(1);
            let c2 = rd8(b); b = b.add(1);
            if c1 != c2 {
                return if c1 < c2 { -1 } else { 1 };
            }
            if c1 == 0 {
                break;
            }
            count -= 1;
        }
        0
    }
}

// ---------- search family ----------

/// upstream strchr.
#[export]
pub unsafe extern "C" fn strchr(s: *const c_char, c: c_int) -> *mut c_char {
    unsafe {
        let mut p = s as *const c_uchar;
        let target = c as u8;
        loop {
            let v = rd8(p);
            if v == target {
                return p as *mut c_char;
            }
            if v == 0 {
                return core::ptr::null_mut();
            }
            p = p.add(1);
        }
    }
}

/// upstream strchrnul.
#[export]
pub unsafe extern "C" fn strchrnul(s: *const c_char, c: c_int) -> *mut c_char {
    unsafe {
        let mut p = s as *const c_uchar;
        let target = c as u8;
        while rd8(p) != 0 && rd8(p) != target {
            p = p.add(1);
        }
        p as *mut c_char
    }
}

/// upstream strnchrnul — exact count-- sequencing.
#[export]
pub unsafe extern "C" fn strnchrnul(s: *const c_char, count: usize, c: c_int) -> *mut c_char {
    unsafe {
        let mut p = s as *const c_uchar;
        let target = c as u8;
        let mut count = count;
        loop {
            if count == 0 {
                break;
            }
            count -= 1;
            if !(rd8(p) != 0 && rd8(p) != target) {
                break;
            }
            p = p.add(1);
        }
        p as *mut c_char
    }
}

/// upstream strrchr.
#[export]
pub unsafe extern "C" fn strrchr(s: *const c_char, c: c_int) -> *mut c_char {
    unsafe {
        let mut last: *const c_uchar = core::ptr::null();
        let mut p = s as *const c_uchar;
        let target = c as u8;
        loop {
            if rd8(p) == target {
                last = p;
            }
            let v = rd8(p);
            p = p.add(1);
            if v == 0 {
                break;
            }
        }
        last as *mut c_char
    }
}

/// upstream strnchr.
#[export]
pub unsafe extern "C" fn strnchr(s: *const c_char, count: usize, c: c_int) -> *mut c_char {
    unsafe {
        let mut p = s as *const c_uchar;
        let target = c as u8;
        let mut count = count;
        while count != 0 {
            count -= 1;
            let v = rd8(p);
            if v == target {
                return p as *mut c_char;
            }
            if v == 0 {
                break;
            }
            p = p.add(1);
        }
        core::ptr::null_mut()
    }
}

// ---------- length family ----------

/// upstream strlen.
#[export]
pub unsafe extern "C" fn strlen(s: *const c_char) -> usize {
    unsafe {
        let mut p = s as *const c_uchar;
        let mut n = 0usize;
        while rd8(p) != 0 {
            p = p.add(1);
            n += 1;
        }
        n
    }
}

/// upstream strnlen.
#[export]
pub unsafe extern "C" fn strnlen(s: *const c_char, count: usize) -> usize {
    unsafe {
        let mut p = s as *const c_uchar;
        let mut n = 0usize;
        while n < count && rd8(p) != 0 {
            p = p.add(1);
            n += 1;
        }
        n
    }
}

// ---------- span family — exact upstream table-driven composition ----------

/// upstream strspn — exact strchr-composed nested loop.
#[export]
pub unsafe extern "C" fn strspn(s: *const c_char, accept: *const c_char) -> usize {
    unsafe {
        let mut p = s;
        while rd8(p as *const c_uchar) != 0 {
            if strchr(accept, rd8(p as *const c_uchar) as c_int).is_null() {
                break;
            }
            p = p.add(1);
        }
        (p as usize) - (s as usize)
    }
}

/// upstream strcspn — exact strchr-composed nested loop.
#[export]
pub unsafe extern "C" fn strcspn(s: *const c_char, reject: *const c_char) -> usize {
    unsafe {
        let mut p = s;
        while rd8(p as *const c_uchar) != 0 {
            if !strchr(reject, rd8(p as *const c_uchar) as c_int).is_null() {
                break;
            }
            p = p.add(1);
        }
        (p as usize) - (s as usize)
    }
}

/// upstream strpbrk — exact strchr-composed loop.
#[export]
pub unsafe extern "C" fn strpbrk(cs: *const c_char, ct: *const c_char) -> *mut c_char {
    unsafe {
        let mut sc = cs;
        while rd8(sc as *const c_uchar) != 0 {
            if !strchr(ct, rd8(sc as *const c_uchar) as c_int).is_null() {
                return sc as *mut c_char;
            }
            sc = sc.add(1);
        }
        core::ptr::null_mut()
    }
}

/// upstream strsep — exact: end advanced past NUL when found, cursor set
/// unconditionally (NULL when no match).
#[export]
pub unsafe extern "C" fn strsep(s: *mut *mut c_char, ct: *const c_char) -> *mut c_char {
    unsafe {
        let sbegin = *s;
        if sbegin.is_null() {
            return core::ptr::null_mut();
        }
        let mut end = strpbrk(sbegin, ct);
        if !end.is_null() {
            wr8(end as *mut c_uchar, 0);
            end = (end as *mut c_char).add(1);
        }
        *s = end;
        sbegin
    }
}

// ---------- memory comparison/search family ----------

/// upstream memcmp — exact with the HAVE_EFFICIENT_UNALIGNED_ACCESS
/// word-accelerated first pass (live in this config): word mismatches fall
/// through to the byte loop at the exact position, reproducing the exact
/// byte-level difference value.
#[export]
pub unsafe extern "C" fn memcmp(cs: *const c_void, ct: *const c_void, count: usize) -> c_int {
    unsafe {
        let mut a = cs as *const c_uchar;
        let mut b = ct as *const c_uchar;
        let mut count = count;
        // word pass — get_unaligned is a plain load on x86
        if count >= core::mem::size_of::<usize>() {
            let mut u1 = a as *const usize;
            let mut u2 = b as *const usize;
            loop {
                let v1 = core::ptr::read_volatile(u1);
                let v2 = core::ptr::read_volatile(u2);
                if v1 != v2 {
                    break;
                }
                u1 = u1.add(1);
                u2 = u2.add(1);
                count -= core::mem::size_of::<usize>();
                if count < core::mem::size_of::<usize>() {
                    break;
                }
            }
            a = u1 as *const c_uchar;
            b = u2 as *const c_uchar;
        }
        let mut res: c_int = 0;
        while count > 0 {
            res = rd8(a) as c_int - rd8(b) as c_int;
            if res != 0 {
                break;
            }
            a = a.add(1);
            b = b.add(1);
            count -= 1;
        }
        res
    }
}

/// upstream bcmp.
#[export]
pub unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, len: usize) -> c_int {
    unsafe { memcmp(a, b, len) }
}

/// upstream memscan — returns end position when not found.
#[export]
pub unsafe extern "C" fn memscan(addr: *mut c_void, c: c_int, size: usize) -> *mut c_void {
    unsafe {
        let mut p = addr as *mut c_uchar;
        let target = c as u8;
        let mut size = size;
        while size != 0 {
            if rd8(p) == target {
                return p as *mut c_void;
            }
            p = p.add(1);
            size -= 1;
        }
        p as *mut c_void
    }
}

/// upstream strstr.
#[export]
pub unsafe extern "C" fn strstr(s1: *const c_char, s2: *const c_char) -> *mut c_char {
    unsafe {
        let l2 = strlen(s2);
        if l2 == 0 {
            return s1 as *mut c_char;
        }
        let mut l1 = strlen(s1);
        let mut p = s1;
        while l1 >= l2 {
            l1 -= 1;
            if memcmp(p as *const c_void, s2 as *const c_void, l2) == 0 {
                return p as *mut c_char;
            }
            p = p.add(1);
        }
        core::ptr::null_mut()
    }
}

/// upstream strnstr.
#[export]
pub unsafe extern "C" fn strnstr(s1: *const c_char, s2: *const c_char, len: usize) -> *mut c_char {
    unsafe {
        let l2 = strlen(s2);
        if l2 == 0 {
            return s1 as *mut c_char;
        }
        let mut len = len;
        let mut p = s1;
        while len >= l2 {
            len -= 1;
            if memcmp(p as *const c_void, s2 as *const c_void, l2) == 0 {
                return p as *mut c_char;
            }
            p = p.add(1);
        }
        core::ptr::null_mut()
    }
}

/// upstream memchr.
#[export]
pub unsafe extern "C" fn memchr(s: *const c_void, c: c_int, n: usize) -> *mut c_void {
    unsafe {
        let mut p = s as *const c_uchar;
        let target = c as u8;
        let mut n = n;
        while n != 0 {
            n -= 1;
            let v = rd8(p);
            p = p.add(1);
            if v == target {
                return (p.sub(1)) as *mut c_void;
            }
        }
        core::ptr::null_mut()
    }
}

/// upstream check_bytes8.
unsafe fn check_bytes8(start: *const u8, value: u8, bytes: u32) -> *mut c_void {
    unsafe {
        let mut p = start;
        let mut bytes = bytes;
        while bytes != 0 {
            if rd8(p) != value {
                return p as *mut c_void;
            }
            p = p.add(1);
            bytes -= 1;
        }
        core::ptr::null_mut()
    }
}

/// upstream memchr_inv — exact with ARCH_HAS_FAST_MULTIPLIER + 64-bit
/// composition live in this config.
#[export]
pub unsafe extern "C" fn memchr_inv(start: *const c_void, c: c_int, bytes: usize) -> *mut c_void {
    unsafe {
        let value = c as u8;
        let mut start = start as *const u8;
        let mut bytes = bytes;
        if bytes <= 16 {
            return check_bytes8(start, value, bytes as u32);
        }
        // CONFIG_ARCH_HAS_FAST_MULTIPLIER && BITS_PER_LONG == 64 branch
        let value64: u64 = (value as u64).wrapping_mul(0x0101010101010101u64);
        let mut prefix = (start as usize) % 8;
        if prefix != 0 {
            prefix = 8 - prefix;
            let r = check_bytes8(start, value, prefix as u32);
            if !r.is_null() {
                return r;
            }
            start = start.add(prefix);
            bytes -= prefix;
        }
        let mut words = bytes / 8;
        while words != 0 {
            let w = core::ptr::read_volatile(start as *const u64);
            if w != value64 {
                return check_bytes8(start, value, 8);
            }
            start = start.add(8);
            words -= 1;
        }
        check_bytes8(start, value, (bytes % 8) as u32)
    }
}

// EXPORT_SYMBOL registrations — exact upstream set for the live x86-64
// surface (memcpy/memmove/memset/memset16/32/64 are arch-provided and not
// part of this file; strnchrnul is unexported upstream). #[export] provides
// symbol visibility; export_c_symbol! registers the ksymtab entry that
// module linkage (modpost) requires.
kernel::export_c_symbol!(bcmp);
kernel::export_c_symbol!(memchr);
kernel::export_c_symbol!(memchr_inv);
kernel::export_c_symbol!(memcmp);
kernel::export_c_symbol!(memscan);
kernel::export_c_symbol!(sized_strscpy);
kernel::export_c_symbol!(stpcpy);
kernel::export_c_symbol!(strcasecmp);
kernel::export_c_symbol!(strcat);
kernel::export_c_symbol!(strchr);
kernel::export_c_symbol!(strchrnul);
kernel::export_c_symbol!(strcmp);
kernel::export_c_symbol!(strcpy);
kernel::export_c_symbol!(strcspn);
kernel::export_c_symbol!(strlcat);
kernel::export_c_symbol!(strlen);
kernel::export_c_symbol!(strncasecmp);
kernel::export_c_symbol!(strncat);
kernel::export_c_symbol!(strnchr);
kernel::export_c_symbol!(strncmp);
kernel::export_c_symbol!(strnlen);
kernel::export_c_symbol!(strnstr);
kernel::export_c_symbol!(strpbrk);
kernel::export_c_symbol!(strrchr);
kernel::export_c_symbol!(strsep);
kernel::export_c_symbol!(strspn);
kernel::export_c_symbol!(strstr);
