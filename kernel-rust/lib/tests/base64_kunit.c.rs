// SPDX-License-Identifier: GPL-2.0
/*
 * KUnit tests for base64 encoding and decoding, migrated from
 * lib/tests/base64_kunit.c.
 *
 * Transcription adaptations (documented):
 * - KUNIT expectations transcribed as per-test failure counters; check
 *   coverage identical. KUNIT_EXPECT_STREQ transcribed as byte-wise
 *   comparison over the encoded length plus terminator.
 * - The performance test's kmalloc/kfree transcribed as fixed stack
 *   arrays (max 1024 bytes input / 1368 bytes output — the largest
 *   upstream case); allocation semantics irrelevant to what is measured.
 * - ktime_get_ns transcribed as ktime_get (ktime_t is the nanosecond
 *   scalar on this platform); div64_u64 transcribed as native u64
 *   division. Timings are informational only — no assertion depends on
 *   them.
 * - CONFIG_BASE64_KUNIT flipped from m to y for boot validation, same
 *   enablement pattern as batches 0157/0166.
 */

//! KUnit tests for base64.

use kernel::bindings;
use kernel::ffi::{c_char, c_int};
use kernel::prelude::*;

const STD: u32 = bindings::base64_variant_BASE64_STD;
const URLSAFE: u32 = bindings::base64_variant_BASE64_URLSAFE;
const IMAP: u32 = bindings::base64_variant_BASE64_IMAP;

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn expect_encode_ok(src: &[u8], expected: &str, padding: bool, variant: u32) -> u32 {
    unsafe {
        let mut failures = 0u32;
        let mut buf = [0u8; 128];
        let encoded_len = bindings::base64_encode(
            src.as_ptr(),
            src.len() as c_int,
            buf.as_mut_ptr(),
            padding,
            variant,
        );
        if encoded_len < 0 || encoded_len as usize >= 128 {
            return failures + 2;
        }
        *buf.as_mut_ptr().add(encoded_len as usize) = 0;
        if encoded_len as usize != expected.len() {
            failures += 1;
        }
        for (i, &b) in expected.as_bytes().iter().enumerate() {
            if i >= encoded_len as usize || buf[i] != b {
                failures += 1;
                break;
            }
        }
        // terminator-position byte must be NUL (i.e. string equality)
        if buf[encoded_len as usize] != 0 {
            failures += 1;
        }
        failures
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn expect_decode_ok(src: &[u8], expected: &[u8], padding: bool, variant: u32) -> u32 {
    unsafe {
        let mut failures = 0u32;
        let mut buf = [0u8; 128];
        let decoded_len = bindings::base64_decode(
            src.as_ptr() as *const c_char,
            src.len() as c_int,
            buf.as_mut_ptr(),
            padding,
            variant,
        );
        if decoded_len as usize != expected.len() || decoded_len < 0 {
            failures += 1;
        } else {
            for i in 0..expected.len() {
                if buf[i] != expected[i] {
                    failures += 1;
                    break;
                }
            }
        }
        failures
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn expect_decode_err(src: &[u8], srclen: c_int, padding: bool, variant: u32) -> u32 {
    unsafe {
        let mut failures = 0u32;
        let mut buf = [0u8; 64];
        let decoded_len = bindings::base64_decode(
            src.as_ptr() as *const c_char,
            srclen,
            buf.as_mut_ptr(),
            padding,
            variant,
        );
        if decoded_len != -1 {
            failures += 1;
        }
        failures
    }
}

fn memeq(a: &[u8], b: &[u8]) -> bool {
    a == b
}

#[kunit_tests(base64_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn base64_performance_tests() {
        // STD variant only, 64B and 1KB — identical structure to upstream.
        for size in [64usize, 1024] {
            let outlen = size.div_ceil(3) * 4;
            unsafe {
                let mut inbuf = [0u8; 1024];
                let mut enc = [0u8; 1368];
                let mut decoded = [0u8; 1024];
                bindings::get_random_bytes(inbuf.as_mut_ptr() as *mut core::ffi::c_void, size);
                let enc_len = bindings::base64_encode(
                    inbuf.as_ptr(),
                    size as c_int,
                    enc.as_mut_ptr(),
                    true,
                    STD,
                );
                let dec_len = bindings::base64_decode(
                    enc.as_ptr(),
                    enc_len,
                    decoded.as_mut_ptr(),
                    true,
                    STD,
                );
                let mut failures = 0u32;
                if dec_len != size as c_int {
                    failures += 1;
                }
                if !memeq(&decoded[..size], &inbuf[..size]) {
                    failures += 1;
                }
                assert_eq!(failures, 0);

                // Benchmark encode/decode — informational only.
                let reps: u64 = 1000;
                let t0 = bindings::ktime_get();
                for _ in 0..reps {
                    bindings::base64_encode(inbuf.as_ptr(), size as c_int, enc.as_mut_ptr(), true, STD);
                }
                let t1 = bindings::ktime_get();
                let enc_ns = (t1 - t0) as u64 / reps;

                let t0 = bindings::ktime_get();
                for _ in 0..reps {
                    bindings::base64_decode(enc.as_ptr(), enc_len, decoded.as_mut_ptr(), true, STD);
                }
                let t1 = bindings::ktime_get();
                let dec_ns = (t1 - t0) as u64 / reps;
                let _ = outlen;
                pr_info!("base64_kunit size {} encode {}ns decode {}ns\n", size, enc_ns, dec_ns);
            }
        }
    }

    #[test]
    fn base64_std_encode_tests() {
        let mut failures = 0u32;
        unsafe {
            // With padding.
            failures += expect_encode_ok(b"", "", true, STD);
            failures += expect_encode_ok(b"f", "Zg==", true, STD);
            failures += expect_encode_ok(b"fo", "Zm8=", true, STD);
            failures += expect_encode_ok(b"foo", "Zm9v", true, STD);
            failures += expect_encode_ok(b"foob", "Zm9vYg==", true, STD);
            failures += expect_encode_ok(b"fooba", "Zm9vYmE=", true, STD);
            failures += expect_encode_ok(b"foobar", "Zm9vYmFy", true, STD);

            failures += expect_encode_ok(b"Hello, world!", "SGVsbG8sIHdvcmxkIQ==", true, STD);
            failures += expect_encode_ok(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ", "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=", true, STD);
            failures += expect_encode_ok(b"abcdefghijklmnopqrstuvwxyz", "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo=", true, STD);
            failures += expect_encode_ok(b"0123456789+/", "MDEyMzQ1Njc4OSsv", true, STD);

            // Without padding.
            failures += expect_encode_ok(b"", "", false, STD);
            failures += expect_encode_ok(b"f", "Zg", false, STD);
            failures += expect_encode_ok(b"fo", "Zm8", false, STD);
            failures += expect_encode_ok(b"foo", "Zm9v", false, STD);
            failures += expect_encode_ok(b"foob", "Zm9vYg", false, STD);
            failures += expect_encode_ok(b"fooba", "Zm9vYmE", false, STD);
            failures += expect_encode_ok(b"foobar", "Zm9vYmFy", false, STD);

            failures += expect_encode_ok(b"Hello, world!", "SGVsbG8sIHdvcmxkIQ", false, STD);
            failures += expect_encode_ok(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ", "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo", false, STD);
            failures += expect_encode_ok(b"abcdefghijklmnopqrstuvwxyz", "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo", false, STD);
            failures += expect_encode_ok(b"0123456789+/", "MDEyMzQ1Njc4OSsv", false, STD);
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn base64_std_decode_tests() {
        let mut failures = 0u32;
        unsafe {
            // With padding.
            failures += expect_decode_ok(b"", b"", true, STD);
            failures += expect_decode_ok(b"Zg==", b"f", true, STD);
            failures += expect_decode_ok(b"Zm8=", b"fo", true, STD);
            failures += expect_decode_ok(b"Zm9v", b"foo", true, STD);
            failures += expect_decode_ok(b"Zm9vYg==", b"foob", true, STD);
            failures += expect_decode_ok(b"Zm9vYmE=", b"fooba", true, STD);
            failures += expect_decode_ok(b"Zm9vYmFy", b"foobar", true, STD);
            failures += expect_decode_ok(b"SGVsbG8sIHdvcmxkIQ==", b"Hello, world!", true, STD);
            failures += expect_decode_ok(b"QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=", b"ABCDEFGHIJKLMNOPQRSTUVWXYZ", true, STD);
            failures += expect_decode_ok(b"YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo=", b"abcdefghijklmnopqrstuvwxyz", true, STD);

            // Error cases.
            failures += expect_decode_err(b"Zg=!", 4, true, STD);
            failures += expect_decode_err(b"Zm$=", 4, true, STD);
            failures += expect_decode_err(b"Z===", 4, true, STD);
            failures += expect_decode_err(b"Zg", 2, true, STD);
            failures += expect_decode_err(b"Zm9v====", 8, true, STD);
            failures += expect_decode_err(b"Zm==A", 5, true, STD);
            failures += expect_decode_err(&[b'Z', b'g', 0, b'='], 4, true, STD);

            // Without padding.
            failures += expect_decode_ok(b"", b"", false, STD);
            failures += expect_decode_ok(b"Zg", b"f", false, STD);
            failures += expect_decode_ok(b"Zm8", b"fo", false, STD);
            failures += expect_decode_ok(b"Zm9v", b"foo", false, STD);
            failures += expect_decode_ok(b"Zm9vYg", b"foob", false, STD);
            failures += expect_decode_ok(b"Zm9vYmE", b"fooba", false, STD);
            failures += expect_decode_ok(b"Zm9vYmFy", b"foobar", false, STD);
            failures += expect_decode_ok(b"TWFu", b"Man", false, STD);
            failures += expect_decode_ok(b"SGVsbG8sIHdvcmxkIQ", b"Hello, world!", false, STD);
            failures += expect_decode_ok(b"QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo", b"ABCDEFGHIJKLMNOPQRSTUVWXYZ", false, STD);
            failures += expect_decode_ok(b"YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo", b"abcdefghijklmnopqrstuvwxyz", false, STD);
            failures += expect_decode_ok(b"MDEyMzQ1Njc4OSsv", b"0123456789+/", false, STD);

            // Error cases.
            failures += expect_decode_err(b"Zg=!", 4, false, STD);
            failures += expect_decode_err(b"Zm$=", 4, false, STD);
            failures += expect_decode_err(b"Z===", 4, false, STD);
            failures += expect_decode_err(b"Zg=", 3, false, STD);
            failures += expect_decode_err(b"Zm9v====", 8, false, STD);
            failures += expect_decode_err(b"Zm==v", 4, false, STD);
            failures += expect_decode_err(&[b'Z', b'g', 0, b'='], 4, false, STD);
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn base64_variant_tests() {
        let sample1: [u8; 5] = [0x00, 0xfb, 0xff, 0x7f, 0x80];
        let mut failures = 0u32;
        unsafe {
            let mut std_buf = [0u8; 128];
            let mut url_buf = [0u8; 128];
            let mut imap_buf = [0u8; 128];
            let mut back = [0u8; 128];

            let n_std = bindings::base64_encode(sample1.as_ptr(), 5, std_buf.as_mut_ptr(), false, STD);
            let n_url = bindings::base64_encode(sample1.as_ptr(), 5, url_buf.as_mut_ptr(), false, URLSAFE);
            *std_buf.as_mut_ptr().add(n_std as usize) = 0;
            *url_buf.as_mut_ptr().add(n_url as usize) = 0;

            for i in 0..n_std as usize {
                if std_buf[i] == b'+' {
                    std_buf[i] = b'-';
                } else if std_buf[i] == b'/' {
                    std_buf[i] = b'_';
                }
            }
            for i in 0..=(n_std.max(n_url)) as usize {
                if std_buf[i] != url_buf[i] {
                    failures += 1;
                    break;
                }
            }

            let m = bindings::base64_decode(url_buf.as_ptr(), n_url, back.as_mut_ptr(), false, URLSAFE);
            if m != 5 {
                failures += 1;
            }
            if !memeq(&back[..5], &sample1) {
                failures += 1;
            }

            let n_std = bindings::base64_encode(sample1.as_ptr(), 5, std_buf.as_mut_ptr(), false, STD);
            let n_imap = bindings::base64_encode(sample1.as_ptr(), 5, imap_buf.as_mut_ptr(), false, IMAP);
            *std_buf.as_mut_ptr().add(n_std as usize) = 0;
            *imap_buf.as_mut_ptr().add(n_imap as usize) = 0;

            for i in 0..n_std as usize {
                if std_buf[i] == b'/' {
                    std_buf[i] = b',';
                }
            }
            for i in 0..=(n_std.max(n_imap)) as usize {
                if std_buf[i] != imap_buf[i] {
                    failures += 1;
                    break;
                }
            }

            let m = bindings::base64_decode(imap_buf.as_ptr(), n_imap, back.as_mut_ptr(), false, IMAP);
            if m != 5 {
                failures += 1;
            }
            if !memeq(&back[..5], &sample1) {
                failures += 1;
            }

            let bad = b"Zg==";
            let mut tmp = [0u8; 8];
            let m = bindings::base64_decode(bad.as_ptr() as *const c_char, 4, tmp.as_mut_ptr(), false, URLSAFE);
            if m != -1 {
                failures += 1;
            }
            let m = bindings::base64_decode(bad.as_ptr() as *const c_char, 4, tmp.as_mut_ptr(), false, IMAP);
            if m != -1 {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }
}

struct Base64KunitRust;

impl kernel::Module for Base64KunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Base64KunitRust)
    }
}

module! {
    type: Base64KunitRust,
    name: "base64_kunit",
    authors: ["Guan-Chun Wu <409411716@gms.tku.edu.tw>"],
    description: "KUnit tests for Base64 encoding/decoding, including performance checks",
    license: "GPL",
}
