// SPDX-License-Identifier: GPL-2.0-only
//! lib/lzo/lzo1x_decompress_safe.c — exact Rust transcription.
//!
//! Object-verified configuration: `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS`
//! and `CONFIG_X86_64` are set, so COPY8/COPY4 are single unaligned u64/u32
//! copies and the fast literal/match paths are live. `CONFIG_BUG` is unset,
//! but this file has no bug machinery. The pristine object is self-contained
//! (zero undefined symbols), has one GPL export, and uses composite-module
//! modinfo for `lzo_decompress`.

#![allow(missing_docs)]

const M2_MAX_OFFSET: usize = 0x0800;
const MIN_ZERO_RUN_LENGTH: usize = 4;
const LZO_E_OK: i32 = 0;
const LZO_E_ERROR: i32 = -1;
const LZO_E_INPUT_OVERRUN: i32 = -4;
const LZO_E_OUTPUT_OVERRUN: i32 = -5;
const LZO_E_LOOKBEHIND_OVERRUN: i32 = -6;
const LZO_E_INPUT_NOT_CONSUMED: i32 = -8;
const MAX_255_COUNT: usize = (!0usize) / 255 - 2;

// Byte-exact pristine `.modinfo` as one concatenated static:
// description at 0x00 (46 bytes), license at 0x2e (27), file at 0x49 (43).
#[used]
#[link_section = ".modinfo"]
static LZO1X_DECOMPRESS_SAFE_MODINFO: [u8; 0x74] = *b"lzo_decompress.description=LZO1X Decompressor\0lzo_decompress.license=GPL\0lzo_decompress.file=lib/lzo/lzo_decompress\0";

/// COPY8 — x86-64 unaligned u64 load/store, exactly as lzodefs.h.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for eight bytes, as required by
/// the upstream macro. The ranges may be adjacent but not overlapping; the
/// decompressor only uses this on non-overlapping fast paths.
#[inline(always)]
unsafe fn copy8(dst: *mut u8, src: *const u8) {
    // SAFETY: caller upholds the upstream COPY8 memory contract.
    unsafe {
        let v = core::ptr::read_unaligned(src as *const u64);
        core::ptr::write_unaligned(dst as *mut u64, v);
    }
}

/// COPY4 — unaligned u32 load/store, exactly as lzodefs.h.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for four bytes, as required by
/// the upstream macro.
#[inline(always)]
unsafe fn copy4(dst: *mut u8, src: *const u8) {
    // SAFETY: caller upholds the upstream COPY4 memory contract.
    unsafe {
        let v = core::ptr::read_unaligned(src as *const u32);
        core::ptr::write_unaligned(dst as *mut u32, v);
    }
}

/// get_unaligned_le16 — one unaligned little-endian u16 load.
///
/// # Safety
///
/// `p` must be readable for two bytes.
#[inline(always)]
unsafe fn get_unaligned_le16(p: *const u8) -> u16 {
    // SAFETY: caller upholds the upstream unaligned-load memory contract.
    u16::from_le(unsafe { core::ptr::read_unaligned(p as *const u16) })
}

/// lzo1x_decompress_safe — safe LZO1X decompressor.
///
/// # Safety
///
/// `in_` must be valid for `in_len` bytes, `out` for the initial `*out_len`
/// bytes, and `out_len` must be a valid pointer, exactly as upstream. The
/// decompressor's upstream-specified fast paths may copy full machine words
/// inside those already-validated input/output windows.
#[no_mangle]
pub unsafe extern "C" fn lzo1x_decompress_safe(
    in_: *const u8,
    in_len: usize,
    out: *mut u8,
    out_len: *mut usize,
) -> i32 {
    // SAFETY: this is the upstream raw-pointer decompressor transcription;
    // the caller contract above is the exact C entry-point contract.
    unsafe {
        let mut op = out;
        let mut ip = in_;
        let mut t: usize;
        let mut next: usize;
        let mut state: usize = 0;
        let ip_end = in_.wrapping_add(in_len);
        let op_end = out.wrapping_add(*out_len);
        let bitstream_version: u8;

        macro_rules! have_ip {
            ($x:expr) => {
                (ip_end as usize).wrapping_sub(ip as usize) >= ($x)
            };
        }
        macro_rules! have_op {
            ($x:expr) => {
                (op_end as usize).wrapping_sub(op as usize) >= ($x)
            };
        }
        macro_rules! input_overrun {
            () => {{
                *out_len = (op as usize).wrapping_sub(out as usize);
                return LZO_E_INPUT_OVERRUN;
            }};
        }
        macro_rules! output_overrun {
            () => {{
                *out_len = (op as usize).wrapping_sub(out as usize);
                return LZO_E_OUTPUT_OVERRUN;
            }};
        }
        macro_rules! lookbehind_overrun {
            () => {{
                *out_len = (op as usize).wrapping_sub(out as usize);
                return LZO_E_LOOKBEHIND_OVERRUN;
            }};
        }
        macro_rules! need_ip {
            ($x:expr) => {
                if !have_ip!($x) {
                    input_overrun!();
                }
            };
        }
        macro_rules! need_op {
            ($x:expr) => {
                if !have_op!($x) {
                    output_overrun!();
                }
            };
        }
        macro_rules! test_lb {
            ($m_pos:expr) => {
                if ($m_pos as usize) < (out as usize) {
                    lookbehind_overrun!();
                }
            };
        }

        // copy_literal_run: the fast form always copies whole 16-byte steps
        // inside the upstream t+15 input/output margin; the slow form copies
        // exactly t bytes with the C do/while (--t) wrap semantics.
        macro_rules! copy_literal_run {
            () => {{
                if have_ip!(t.wrapping_add(15)) && have_op!(t.wrapping_add(15)) {
                    let ie = ip.wrapping_add(t);
                    let oe = op.wrapping_add(t);
                    loop {
                        copy8(op, ip);
                        op = op.wrapping_add(8);
                        ip = ip.wrapping_add(8);
                        copy8(op, ip);
                        op = op.wrapping_add(8);
                        ip = ip.wrapping_add(8);
                        if !((ip as usize) < (ie as usize)) {
                            break;
                        }
                    }
                    ip = ie;
                    op = oe;
                } else {
                    need_op!(t);
                    need_ip!(t.wrapping_add(3));
                    let literal_len = t;
                    let mut copy_index: usize = 0;
                    loop {
                        *op.wrapping_add(copy_index) = *ip.wrapping_add(copy_index);
                        copy_index = copy_index.wrapping_add(1);
                        t = t.wrapping_sub(1);
                        if t == 0 {
                            break;
                        }
                    }
                    op = op.wrapping_add(literal_len);
                    ip = ip.wrapping_add(literal_len);
                }
            }};
        }

        // match_next: state/t assignment followed by the speculative COPY4
        // fast literal tail or the checked byte-copy tail.
        macro_rules! match_next_tail {
            () => {{
                state = next;
                t = next;
                if have_ip!(6) && have_op!(4) {
                    copy4(op, ip);
                    op = op.wrapping_add(t);
                    ip = ip.wrapping_add(t);
                } else {
                    need_ip!(t.wrapping_add(3));
                    need_op!(t);
                    while t > 0 {
                        *op = *ip;
                        op = op.wrapping_add(1);
                        ip = ip.wrapping_add(1);
                        t = t.wrapping_sub(1);
                    }
                }
            }};
        }

        // Shared match copy. The loop label and m_pos are macro parameters
        // because Rust macro hygiene deliberately does not capture either
        // loop labels or block-local variables from the invocation site.
        macro_rules! match_copy {
            ($main_loop:lifetime, $m_pos:ident) => {{
                test_lb!($m_pos);
                if (((op as usize).wrapping_sub($m_pos as usize)) as isize) >= 8 {
                    let oe = op.wrapping_add(t);
                    if have_op!(t.wrapping_add(15)) {
                        loop {
                            copy8(op, $m_pos);
                            op = op.wrapping_add(8);
                            $m_pos = $m_pos.wrapping_add(8);
                            copy8(op, $m_pos);
                            op = op.wrapping_add(8);
                            $m_pos = $m_pos.wrapping_add(8);
                            if !((op as usize) < (oe as usize)) {
                                break;
                            }
                        }
                        op = oe;
                        if have_ip!(6) {
                            state = next;
                            copy4(op, ip);
                            op = op.wrapping_add(next);
                            ip = ip.wrapping_add(next);
                            continue $main_loop;
                        }
                    } else {
                        need_op!(t);
                        loop {
                            *op = *$m_pos;
                            op = op.wrapping_add(1);
                            $m_pos = $m_pos.wrapping_add(1);
                            if !((op as usize) < (oe as usize)) {
                                break;
                            }
                        }
                    }
                } else {
                    let oe = op.wrapping_add(t);
                    need_op!(t);
                    *op = *$m_pos;
                    *op.wrapping_add(1) = *$m_pos.wrapping_add(1);
                    op = op.wrapping_add(2);
                    $m_pos = $m_pos.wrapping_add(2);
                    loop {
                        *op = *$m_pos;
                        op = op.wrapping_add(1);
                        $m_pos = $m_pos.wrapping_add(1);
                        if !((op as usize) < (oe as usize)) {
                            break;
                        }
                    }
                }
            }};
        }

        // Zero-count length extension scan. It intentionally performs the
        // upstream read before the input check in the loop, then applies the
        // MAX_255_COUNT overflow defense and the (x << 8) - x multiply.
        macro_rules! scan_zero_count {
            () => {{
                let ip_last = ip;
                while *ip == 0 {
                    ip = ip.wrapping_add(1);
                    need_ip!(1);
                }
                let offset_len = (ip as usize).wrapping_sub(ip_last as usize);
                if offset_len > MAX_255_COUNT {
                    return LZO_E_ERROR;
                }
                (offset_len << 8).wrapping_sub(offset_len)
            }};
        }

        if in_len < 3 {
            input_overrun!();
        }

        if in_len >= 5 && *ip == 17 {
            bitstream_version = *ip.wrapping_add(1);
            ip = ip.wrapping_add(2);
        } else {
            bitstream_version = 0;
        }

        // The two initial gotos are peeled once before the main loop. This
        // is exact because both copy_literal_run and match_next fall back
        // into the same loop after completing their first sequence.
        if *ip > 17 {
            t = (*ip as usize).wrapping_sub(17);
            ip = ip.wrapping_add(1);
            if t < 4 {
                next = t;
                match_next_tail!();
            } else {
                copy_literal_run!();
                state = 4;
            }
        }

        'main: loop {
            t = *ip as usize;
            ip = ip.wrapping_add(1);
            let mut m_pos: *const u8;

            if t < 16 {
                if state == 0 {
                    if t == 0 {
                        let offset = scan_zero_count!();
                        t = t
                            .wrapping_add(offset)
                            .wrapping_add(15)
                            .wrapping_add(*ip as usize);
                        ip = ip.wrapping_add(1);
                    }
                    t = t.wrapping_add(3);
                    copy_literal_run!();
                    state = 4;
                    continue 'main;
                } else if state != 4 {
                    next = t & 3;
                    let mut mp = (op as usize).wrapping_sub(1);
                    mp = mp.wrapping_sub(t >> 2);
                    mp = mp.wrapping_sub(((*ip) as usize) << 2);
                    ip = ip.wrapping_add(1);
                    let fixed_m_pos = mp as *const u8;
                    test_lb!(fixed_m_pos);
                    need_op!(2);
                    *op = *fixed_m_pos;
                    *op.wrapping_add(1) = *fixed_m_pos.wrapping_add(1);
                    op = op.wrapping_add(2);
                    match_next_tail!();
                    continue 'main;
                } else {
                    next = t & 3;
                    let mut mp = (op as usize).wrapping_sub(1usize.wrapping_add(M2_MAX_OFFSET));
                    mp = mp.wrapping_sub(t >> 2);
                    mp = mp.wrapping_sub(((*ip) as usize) << 2);
                    ip = ip.wrapping_add(1);
                    t = 3;
                    m_pos = mp as *const u8;
                }
            } else if t >= 64 {
                next = t & 3;
                let mut mp = (op as usize).wrapping_sub(1);
                mp = mp.wrapping_sub((t >> 2) & 7);
                mp = mp.wrapping_sub(((*ip) as usize) << 3);
                ip = ip.wrapping_add(1);
                t = (t >> 5).wrapping_sub(1).wrapping_add(3usize.wrapping_sub(1));
                m_pos = mp as *const u8;
            } else if t >= 32 {
                t = (t & 31).wrapping_add(3usize.wrapping_sub(1));
                if t == 2 {
                    let offset = scan_zero_count!();
                    t = t
                        .wrapping_add(offset)
                        .wrapping_add(31)
                        .wrapping_add(*ip as usize);
                    ip = ip.wrapping_add(1);
                    need_ip!(2);
                }
                let mut mp = (op as usize).wrapping_sub(1);
                next = get_unaligned_le16(ip) as usize;
                ip = ip.wrapping_add(2);
                mp = mp.wrapping_sub(next >> 2);
                next &= 3;
                m_pos = mp as *const u8;
            } else {
                need_ip!(2);
                next = get_unaligned_le16(ip) as usize;
                if ((next & 0xfffc) == 0xfffc)
                    && ((t & 0xf8) == 0x18)
                    && bitstream_version != 0
                {
                    need_ip!(3);
                    t &= 7;
                    t |= ((*ip.wrapping_add(2)) as usize) << 3;
                    t = t.wrapping_add(MIN_ZERO_RUN_LENGTH);
                    need_op!(t);

                    // Upstream memset(op, 0, t) lowers to the kernel object's
                    // inline byte rep-stos in this configuration. Preserve
                    // both the memory effect and op = op + t result exactly.
                    core::arch::asm!(
                        "xor %eax,%eax",
                        "rep stos %al,%es:(%rdi)",
                        inout("rdi") op,
                        inout("rcx") t => _,
                        out("rax") _,
                        options(nostack, att_syntax),
                    );

                    next &= 3;
                    ip = ip.wrapping_add(3);
                    match_next_tail!();
                    continue 'main;
                } else {
                    let mut mp = op as usize;
                    mp = mp.wrapping_sub((t & 8) << 11);
                    t = (t & 7).wrapping_add(3usize.wrapping_sub(1));
                    if t == 2 {
                        let offset = scan_zero_count!();
                        t = t
                            .wrapping_add(offset)
                            .wrapping_add(7)
                            .wrapping_add(*ip as usize);
                        ip = ip.wrapping_add(1);
                        need_ip!(2);
                        next = get_unaligned_le16(ip) as usize;
                    }
                    ip = ip.wrapping_add(2);
                    mp = mp.wrapping_sub(next >> 2);
                    next &= 3;
                    if mp == (op as usize) {
                        // eof_found — out_len stores first, then the exact
                        // t/input-consumption result cascade.
                        *out_len = (op as usize).wrapping_sub(out as usize);
                        return if t != 3 {
                            LZO_E_ERROR
                        } else if (ip as usize) == (ip_end as usize) {
                            LZO_E_OK
                        } else if (ip as usize) < (ip_end as usize) {
                            LZO_E_INPUT_NOT_CONSUMED
                        } else {
                            LZO_E_INPUT_OVERRUN
                        };
                    }
                    mp = mp.wrapping_sub(0x4000);
                    m_pos = mp as *const u8;
                }
            }

            // Every match-token path converges here exactly as upstream's
            // shared TEST_LB/match-copy sequence. The special eight-byte
            // fast-match continuation may jump directly back to 'main.
            match_copy!('main, m_pos);

            // All non-literal match paths that did not take the special
            // eight-byte fast-match continuation land here, exactly as the
            // upstream match_next label.
            match_next_tail!();
        }
    }
}

// Export metadata: one EXPORT_SYMBOL_GPL record, then the reverse-order
// __ADDRESSABLE anti-elimination record with pristine UNIQUE_ID 215.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_lzo1x_decompress_safe:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad lzo1x_decompress_safe",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_lzo1x_decompress_safe_215:",
    ".quad lzo1x_decompress_safe",
    ".previous",
);
