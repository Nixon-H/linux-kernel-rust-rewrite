// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's early uncompressed-cpio parser.
//!
//! This preserves the upstream byte-oriented `newc` parser, including malformed-input behavior,
//! exact four-byte alignment and padding rules, non-regular-file skipping, name truncation, the
//! warning record format, and the `nextoff` write-only-on-success contract. It performs no
//! allocation and contains no Rust indexing/slicing panic path in the parser, as required by its
//! pre-slab and pre-initramfs early-boot callers. The C sources are fully replaced; there is no C
//! fallback implementation or C export shim. The function is not module-exported upstream, so this
//! file emits no module export metadata.

use kernel::bindings;
use kernel::ffi::{c_char, c_long, c_void};
use kernel::prelude::*;

const C_NFIELDS: usize = 14;
const C_MAGIC: usize = 0;
const C_MODE: usize = 2;
const C_FILESIZE: usize = 7;
const C_NAMESIZE: usize = 12;
const CPIO_HEADER_LEN: usize = 8 * C_NFIELDS - 2;
const MAX_CPIO_FILE_NAME: usize = bindings::MAX_CPIO_FILE_NAME as usize;

#[inline]
fn parse_hex_digit(c: u8) -> Option<u32> {
    // Deliberately reproduce the unsigned-char conversion in the upstream parser. In particular,
    // bytes below '0' and below 'a' wrap rather than becoming negative in Rust.
    let x = c.wrapping_sub(b'0');
    if x < 10 {
        return Some(x as u32);
    }

    let x = (c | 0x20).wrapping_sub(b'a');
    if x < 6 {
        return Some((x as u32).wrapping_add(10));
    }

    None
}

unsafe fn parse_cpio_header(p: *const u8, ch: &mut [u32; C_NFIELDS]) -> bool {
    for (i, field) in ch.iter_mut().enumerate() {
        let len = if i == C_MAGIC { 6 } else { 8 };
        let mut v = 0u32;

        for j in 0..len {
            // SAFETY: the caller guarantees at least CPIO_HEADER_LEN readable bytes at `p`. The
            // six-character magic occupies bytes 0..6 and each following eight-character field is
            // contiguous, so the largest offset used here is 109, exactly as upstream.
            let offset = if i == C_MAGIC { j } else { 6 + (i - 1) * 8 + j };
            let c = unsafe { core::ptr::read(p.add(offset)) };
            let Some(x) = parse_hex_digit(c) else {
                return false;
            };
            v = v.wrapping_shl(4).wrapping_add(x);
        }
        *field = v;
    }

    true
}

unsafe fn strlen_c(mut s: *const c_char) -> usize {
    let mut len = 0usize;
    // SAFETY: the caller contract requires `path` to be a valid NUL-terminated C string. The loop
    // never reads beyond that terminator.
    while unsafe { core::ptr::read(s) } != 0 {
        len = len.wrapping_add(1);
        // SAFETY: the next byte is still within the same C string because the terminator has not
        // been reached.
        s = unsafe { s.add(1) };
    }
    len
}

#[inline]
fn ptr_align4(p: *const u8) -> *const u8 {
    ((p as usize).wrapping_add(3) & !3usize) as *const u8
}

unsafe fn strscpy_18(dest: *mut c_char, src: *const c_char) {
    // Copy at most MAX_CPIO_FILE_NAME - 1 source bytes and always NUL-terminate. This is the
    // externally visible behavior of upstream `strscpy`; its return value is ignored by the caller.
    for i in 0..MAX_CPIO_FILE_NAME - 1 {
        // SAFETY: the source string is valid through its NUL terminator. If no terminator occurs
        // in the copied prefix, the loop does not read byte 17 and the terminator is synthesized
        // below, matching strscpy.
        let byte = unsafe { core::ptr::read(src.add(i)) };
        // SAFETY: `dest` points to the fixed 18-byte name array and `i` is within 0..17.
        unsafe { core::ptr::write(dest.add(i), byte) };
        if byte == 0 {
            return;
        }
    }

    // SAFETY: index 17 is in the fixed 18-byte destination array.
    unsafe { core::ptr::write(dest.add(MAX_CPIO_FILE_NAME - 1), 0) };
}

/// Search for files in an uncompressed cpio archive.
///
/// # Safety
///
/// This has the upstream C contract: `path` must be a valid NUL-terminated string; `data..data+len`
/// must be readable memory when `len` is nonzero; `nextoff`, when non-null, must be valid for a
/// write. The archive bytes must remain immutable for the duration of the call. Returned `data`
/// pointers borrow from the caller-provided archive and have no independent lifetime. No allocation
/// or sleeping facility is used, so the function remains suitable for early boot.
#[export]
pub unsafe extern "C" fn find_cpio_data(
    path: *const c_char,
    data: *mut c_void,
    len: usize,
    nextoff: *mut c_long,
) -> bindings::cpio_data {
    let mut cd = bindings::cpio_data {
        data: core::ptr::null_mut(),
        size: 0,
        name: [0; MAX_CPIO_FILE_NAME],
    };

    // SAFETY: `path` is a valid C string under the caller contract.
    let mypathsize = unsafe { strlen_c(path) };
    let start = data.cast::<u8>() as *const u8;
    let mut p = start;
    let mut remaining = len;
    let end_addr = (start as usize).wrapping_add(len);

    while remaining > CPIO_HEADER_LEN {
        let mut ch = [0u32; C_NFIELDS];

        // SAFETY: `remaining > CPIO_HEADER_LEN`, so this byte is inside the caller-provided range.
        if unsafe { core::ptr::read(p) } == 0 {
            // Upstream skips exactly four bytes at a NUL header position; it does not realign.
            p = p.wrapping_add(4);
            remaining = remaining.wrapping_sub(4);
            continue;
        }

        // SAFETY: the loop condition guarantees the 110-byte fixed header is readable.
        if !unsafe { parse_cpio_header(p, &mut ch) }
            || ch[C_MAGIC].wrapping_sub(0x070701) > 1
        {
            break;
        }

        let namesize = ch[C_NAMESIZE] as usize;
        let filesize = ch[C_FILESIZE] as usize;
        // SAFETY: `p` is in the input range and the arithmetic is intentionally wrapping to model
        // upstream flat-address arithmetic even for malformed oversized fields.
        let dptr = ptr_align4(p.wrapping_add(CPIO_HEADER_LEN.wrapping_add(namesize)));
        let nptr = ptr_align4(dptr.wrapping_add(filesize));

        if (nptr as usize) > end_addr
            || (dptr as usize) < (p as usize)
            || (nptr as usize) < (dptr as usize)
        {
            break;
        }

        if (ch[C_MODE] & 0o170000) == 0o100000
            && namesize >= mypathsize
        {
            let mut matches = true;
            for i in 0..mypathsize {
                // SAFETY: both sides have at least `mypathsize` readable bytes: `path` by contract
                // and the archive name field because `namesize >= mypathsize` plus the fixed header.
                let archive_byte = unsafe { core::ptr::read(p.add(CPIO_HEADER_LEN + i)) };
                // SAFETY: `path` is a valid C string and `i < strlen(path)`.
                let path_byte = unsafe { core::ptr::read(path.add(i)) } as u8;
                if archive_byte != path_byte {
                    matches = false;
                    break;
                }
            }

            if matches {
                let leftover = namesize.wrapping_sub(mypathsize);
                if leftover >= MAX_CPIO_FILE_NAME {
                    // SAFETY: the format string is the exact static NUL-terminated upstream format.
                    // `%s` receives the archive name-start pointer; it is NUL-terminated because the
                    // cpio namesize field includes the terminator and was bounds-checked above. `%d`
                    // receives a C int.
                    unsafe {
                        bindings::_printk(
                            b"\x014File %s exceeding MAX_CPIO_FILE_NAME [%d]\n\0"
                                .as_ptr()
                                .cast::<c_char>(),
                            p.add(CPIO_HEADER_LEN).cast::<c_char>(),
                            bindings::MAX_CPIO_FILE_NAME as i32,
                        )
                    };
                }

                cd.data = (dptr as *mut u8).cast::<c_void>();
                cd.size = filesize;
                // SAFETY: `cd.name` is the fixed 18-byte destination and the cpio name is a valid
                // NUL-terminated field whose bounds were checked above.
                unsafe {
                    strscpy_18(
                        core::ptr::addr_of_mut!(cd.name).cast::<c_char>(),
                        p.add(CPIO_HEADER_LEN + mypathsize).cast::<c_char>(),
                    )
                };

                // SAFETY: `nextoff` is either null or valid for a write under the caller contract.
                // Upstream casts both pointers to long before subtraction; wrapping preserves the
                // same two's-complement machine behavior.
                unsafe {
                    if !nextoff.is_null() {
                        *nextoff = ((nptr as usize) as c_long).wrapping_sub((start as usize) as c_long);
                    }
                }
                return cd;
            }
        }

        let consumed = (nptr as usize).wrapping_sub(p as usize);
        remaining = remaining.wrapping_sub(consumed);
        p = nptr;
    }

    cd
}

struct EarlyCpioModule;

impl kernel::Module for EarlyCpioModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: EarlyCpioModule,
    name: "earlycpio",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "early uncompressed cpio parser implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(earlycpio_rust)]
mod tests {
    use super::*;

    #[repr(align(4))]
    struct AlignedArchive([u8; 1024]);

    fn put_hex8(buf: &mut [u8], pos: usize, value: u32) {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        for n in 0..8 {
            buf[pos + n] = HEX[((value >> (28 - n * 4)) & 0xf) as usize];
        }
    }

    fn append_entry(
        buf: &mut [u8],
        mut pos: usize,
        name: &[u8],
        mode: u32,
        data: &[u8],
    ) -> usize {
        buf[pos..pos + 6].copy_from_slice(b"070701");
        pos += 6;
        let namesize = name.len() as u32 + 1;
        let fields = [
            1u32,
            mode,
            0,
            0,
            0,
            1,
            data.len() as u32,
            0,
            0,
            0,
            0,
            namesize,
            0,
        ];
        for field in fields {
            put_hex8(buf, pos, field);
            pos += 8;
        }
        buf[pos..pos + name.len()].copy_from_slice(name);
        pos += name.len();
        buf[pos] = 0;
        pos += 1;
        pos = (pos + 3) & !3;
        buf[pos..pos + data.len()].copy_from_slice(data);
        pos += data.len();
        (pos + 3) & !3
    }

    fn build_archive(buf: &mut [u8]) -> (usize, usize) {
        let first = 0;
        let second = append_entry(
            buf,
            first,
            b"kernel/firmware/acpi/foo",
            0o100000,
            b"abc",
        );
        let end = append_entry(
            buf,
            second,
            b"kernel/firmware/acpi/bar",
            0o100000,
            b"defgh",
        );
        (second, end)
    }

    fn cd_name(cd: &bindings::cpio_data) -> [u8; MAX_CPIO_FILE_NAME] {
        let mut out = [0u8; MAX_CPIO_FILE_NAME];
        for i in 0..MAX_CPIO_FILE_NAME {
            out[i] = cd.name[i] as u8;
        }
        out
    }

    #[test]
    fn hex_parser_accepts_upper_lower_and_rejects_invalid() {
        assert_eq!(parse_hex_digit(b'0'), Some(0));
        assert_eq!(parse_hex_digit(b'9'), Some(9));
        assert_eq!(parse_hex_digit(b'a'), Some(10));
        assert_eq!(parse_hex_digit(b'F'), Some(15));
        assert_eq!(parse_hex_digit(b'g'), None);
        assert_eq!(parse_hex_digit(b'/'), None);
    }

    #[test]
    fn finds_regular_entries_and_reports_nextoff() {
        let mut storage = AlignedArchive([0u8; 1024]);
        let buf = &mut storage.0;
        let (second, end) = build_archive(buf);
        let mut nextoff = -1 as c_long;

        // SAFETY: `buf` is a valid archive image and `nextoff` is valid writable storage.
        let cd = unsafe {
            find_cpio_data(
                b"kernel/firmware/acpi/\0".as_ptr().cast::<c_char>(),
                buf.as_mut_ptr().cast::<c_void>(),
                end,
                &mut nextoff,
            )
        };
        assert!(!cd.data.is_null());
        assert_eq!(cd.size, 3);
        assert_eq!(&cd_name(&cd)[..4], b"foo\0");
        assert_eq!(nextoff as usize, second);
        // SAFETY: the returned data pointer is inside `buf` and three bytes long.
        unsafe {
            assert_eq!(core::slice::from_raw_parts(cd.data.cast::<u8>(), 3), b"abc");
        }

        let mut second_off = -1 as c_long;
        // SAFETY: advancing by nextoff is the upstream caller iteration contract.
        let cd2 = unsafe {
            find_cpio_data(
                b"kernel/firmware/acpi/\0".as_ptr().cast::<c_char>(),
                buf.as_mut_ptr().add(nextoff as usize).cast::<c_void>(),
                end - nextoff as usize,
                &mut second_off,
            )
        };
        assert_eq!(cd2.size, 5);
        assert_eq!(&cd_name(&cd2)[..4], b"bar\0");
        // SAFETY: the returned data pointer is inside `buf` and five bytes long.
        unsafe {
            assert_eq!(core::slice::from_raw_parts(cd2.data.cast::<u8>(), 5), b"defgh");
        }
    }

    #[test]
    fn exact_file_path_returns_empty_suffix() {
        let mut storage = AlignedArchive([0u8; 1024]);
        let buf = &mut storage.0;
        let (_second, end) = build_archive(buf);
        let mut nextoff = -1 as c_long;
        // SAFETY: `buf` is a valid archive image and `nextoff` is valid writable storage.
        let cd = unsafe {
            find_cpio_data(
                b"kernel/firmware/acpi/foo\0".as_ptr().cast::<c_char>(),
                buf.as_mut_ptr().cast::<c_void>(),
                end,
                &mut nextoff,
            )
        };
        assert_eq!(cd.size, 3);
        assert_eq!(cd_name(&cd)[0], 0);
    }

    #[test]
    fn skips_non_regular_entries_and_nul_padding() {
        let mut storage = AlignedArchive([0u8; 1024]);
        let buf = &mut storage.0;
        let mut pos = 4; // first four bytes remain NUL padding
        pos = append_entry(buf, pos, b"kernel/firmware/acpi/dir", 0o040000, b"");
        let end = append_entry(buf, pos, b"kernel/firmware/acpi/ok", 0o100000, b"z");
        let mut nextoff = -1 as c_long;
        // SAFETY: `buf` is a valid padded archive image and `nextoff` is valid writable storage.
        let cd = unsafe {
            find_cpio_data(
                b"kernel/firmware/acpi/\0".as_ptr().cast::<c_char>(),
                buf.as_mut_ptr().cast::<c_void>(),
                end,
                &mut nextoff,
            )
        };
        assert_eq!(cd.size, 1);
        assert_eq!(&cd_name(&cd)[..3], b"ok\0");
    }

    #[test]
    fn malformed_or_truncated_input_returns_zeroed_cd_and_keeps_nextoff() {
        let mut storage = AlignedArchive([0u8; 1024]);
        let buf = &mut storage.0;
        let (_second, end) = build_archive(buf);
        buf[0] = b'X'; // invalid magic first nibble
        let mut nextoff = 12345 as c_long;
        // SAFETY: malformed input is intentionally passed to exercise the parser contract.
        let cd = unsafe {
            find_cpio_data(
                b"kernel/firmware/acpi/\0".as_ptr().cast::<c_char>(),
                buf.as_mut_ptr().cast::<c_void>(),
                end,
                &mut nextoff,
            )
        };
        assert!(cd.data.is_null());
        assert_eq!(cd.size, 0);
        assert!(cd_name(&cd).iter().all(|x| *x == 0));
        assert_eq!(nextoff, 12345);

        let mut nextoff = 12345 as c_long;
        // SAFETY: the truncated length exercises upstream overrun behavior without touching memory
        // outside the still-live backing buffer.
        let cd = unsafe {
            find_cpio_data(
                b"kernel/firmware/acpi/\0".as_ptr().cast::<c_char>(),
                buf.as_mut_ptr().cast::<c_void>(),
                CPIO_HEADER_LEN,
                &mut nextoff,
            )
        };
        assert!(cd.data.is_null());
        assert_eq!(nextoff, 12345);
    }

    #[test]
    fn long_names_are_truncated_like_strscpy() {
        let mut storage = AlignedArchive([0u8; 1024]);
        let buf = &mut storage.0;
        let end = append_entry(
            buf,
            0,
            b"kernel/firmware/acpi/abcdefghijklmnopqrstuvwxyz",
            0o100000,
            b"x",
        );
        let mut nextoff = -1 as c_long;
        // SAFETY: `buf` is a valid archive image and `nextoff` is valid writable storage.
        let cd = unsafe {
            find_cpio_data(
                b"kernel/firmware/acpi/\0".as_ptr().cast::<c_char>(),
                buf.as_mut_ptr().cast::<c_void>(),
                end,
                &mut nextoff,
            )
        };
        assert_eq!(&cd_name(&cd)[..17], b"abcdefghijklmnopq");
        assert_eq!(cd_name(&cd)[17], 0);
        assert_eq!(cd.size, 1);
    }
}
