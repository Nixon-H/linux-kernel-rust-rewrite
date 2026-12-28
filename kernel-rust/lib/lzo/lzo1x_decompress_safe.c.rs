// SPDX-License-Identifier: GPL-2.0-only
//! Genuine Rust port of Linux 7.3.7 `lib/lzo/lzo1x_decompress_safe.c`.
//!
//! LZO1X safe decompressor — pure memory-to-memory decode logic.
//! Composition notes (object-verified against the migration oracle):
//! - CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y: COPY4/COPY8 fast paths live —
//!   unaligned u32/u64 copies exactly as upstream.
//! - M2_MAX_OFFSET=0x0800, MIN_ZERO_RUN_LENGTH=4, LZO_VERSION=1,
//!   MAX_255_COUNT = (~0usize/255)-2.
//! - Goto structure restructured: match_next is the loop-tail join,
//!   copy_literal_run a forward branch — control flow is isomorphic.
#![allow(unsafe_code)]

use core::ffi::c_int;

const LZO_E_OK: c_int = 0;
const LZO_E_ERROR: c_int = -4;
const LZO_E_INPUT_OVERRUN: c_int = -5;
const LZO_E_OUTPUT_OVERRUN: c_int = -6;
const LZO_E_LOOKBEHIND_OVERRUN: c_int = -7;
const LZO_E_INPUT_NOT_CONSUMED: c_int = -8;

const M2_MAX_OFFSET: usize = 0x0800;
const MIN_ZERO_RUN_LENGTH: usize = 4;
const MAX_255_COUNT: usize = (!0usize) / 255 - 2;

/// COPY4 — unaligned u32 copy (exact upstream composition).
#[inline(always)]
unsafe fn copy4(dst: *mut u8, src: *const u8) {
    unsafe {
        let v = core::ptr::read_unaligned(src as *const u32);
        core::ptr::write_unaligned(dst as *mut u32, v);
    }
}

/// COPY8 — unaligned u64 copy on x86_64 (exact upstream composition).
#[inline(always)]
unsafe fn copy8(dst: *mut u8, src: *const u8) {
    unsafe {
        let v = core::ptr::read_unaligned(src as *const u64);
        core::ptr::write_unaligned(dst as *mut u64, v);
    }
}

/// get_unaligned_le16.
#[inline(always)]
unsafe fn get_unaligned_le16(p: *const u8) -> u16 {
    unsafe { core::ptr::read_unaligned(p as *const u16).to_le() }
}

/// lzo1x_decompress_safe — exact transcription of the upstream decode loop.
///
/// # Safety
/// in/in_len/out/out_len per the upstream lzodefs contract.
#[no_mangle]
pub unsafe extern "C" fn lzo1x_decompress_safe(
    input: *const u8,
    in_len: usize,
    out: *mut u8,
    out_len: *mut usize,
) -> c_int {
    unsafe {
        let mut op: *mut u8;
        let mut ip: *const u8;
        let mut t: usize;
        let mut next: usize;
        let mut state: usize = 0;
        let mut m_pos: *const u8;
        let ip_end: *const u8 = input.add(in_len);
        let op_end: *mut u8 = out.add(core::ptr::read(out_len));
        let bitstream_version: u8;

        // enum for the structured exits — computed at goto sites
        macro_rules! have_ip {
            ($x:expr) => {
                (ip_end as usize).wrapping_sub(ip as usize) >= ($x) as usize
            };
        }
        macro_rules! have_op {
            ($x:expr) => {
                (op_end as usize).wrapping_sub(op as usize) >= ($x) as usize
            };
        }

        op = out;
        ip = input;

        if in_len < 3 {
            return finish_input_overrun(op, out, out_len);
        }

        if in_len >= 5 && core::ptr::read(ip) == 17 {
            bitstream_version = core::ptr::read(ip.add(1));
            ip = ip.add(2);
        } else {
            bitstream_version = 0;
        }

        // header literal-run shortcut: if *ip > 17, either a short match_next
        // or a full literal run begins the stream.
        let mut first_short_match: Option<usize> = None;
        let mut first_lit_run: Option<usize> = None;
        if core::ptr::read(ip) > 17 {
            t = (core::ptr::read(ip) - 17) as usize;
            ip = ip.add(1);
            if t < 4 {
                next = t;
                first_short_match = Some(next);
            } else {
                first_lit_run = Some(t);
            }
        }

        // main decode loop — upstream is a for(;;) with goto joins.
        // enter_loop flags drive the two irregular entries exactly once.
        'decode: loop {
            // ── loop-head: read control byte and dispatch ──
            // On irregular entries we skip directly to the target composition.
            if let Some(n) = first_short_match.take() {
                next = n;
                // goto match_next — jump straight to loop tail
                state = next;
                t = next;
                if have_ip!(6) && have_op!(4) {
                    copy4(op, ip);
                    op = op.add(t);
                    ip = ip.add(t);
                } else {
                    if !have_ip!(t + 3) {
                        return finish_input_overrun(op, out, out_len);
                    }
                    if !have_op!(t) {
                        return finish_output_overrun(op, out, out_len);
                    }
                    let mut tt = t;
                    while tt > 0 {
                        core::ptr::write(op, core::ptr::read(ip));
                        op = op.add(1);
                        ip = ip.add(1);
                        tt -= 1;
                    }
                }
                continue 'decode;
            }

            if let Some(lt) = first_lit_run.take() {
                match do_copy_literal_run(&mut ip, &mut op, lt, ip_end, op_end) {
                    LitRun::Ok => {}
                    LitRun::InputOverrun => return finish_input_overrun(op, out, out_len),
                    LitRun::OutputOverrun => return finish_output_overrun(op, out, out_len),
                }
                state = 4;
                continue 'decode;
            }

            t = core::ptr::read(ip) as usize;
            ip = ip.add(1);
            if t < 16 {
                if state == 0 {
                    if t == 0 {
                        let ip_last = ip;
                        while core::ptr::read(ip) == 0 {
                            ip = ip.add(1);
                            if !have_ip!(1) {
                                return finish_input_overrun(op, out, out_len);
                            }
                        }
                        let offset = (ip as usize).wrapping_sub(ip_last as usize);
                        if offset > MAX_255_COUNT {
                            return LZO_E_ERROR;
                        }
                        let offset2 = (offset << 8).wrapping_sub(offset);
                        t += offset2 + 15 + core::ptr::read(ip) as usize;
                        ip = ip.add(1);
                    }
                    t += 3;
                    // copy_literal_run — inline the exact composition
                    match do_copy_literal_run(&mut ip, &mut op, t, ip_end, op_end) {
                        LitRun::Ok => {}
                        LitRun::InputOverrun => return finish_input_overrun(op, out, out_len),
                        LitRun::OutputOverrun => return finish_output_overrun(op, out, out_len),
                    }
                    state = 4;
                    continue 'decode;
                } else if state != 4 {
                    next = t & 3;
                    m_pos = op.sub(1);
                    m_pos = m_pos.sub(t >> 2);
                    m_pos = m_pos.sub((core::ptr::read(ip) as usize) << 2);
                    ip = ip.add(1);
                    if m_pos < out as *const u8 {
                        return finish_lookbehind_overrun(op, out, out_len);
                    }
                    if !have_op!(2) {
                        return finish_output_overrun(op, out, out_len);
                    }
                    core::ptr::write(op, core::ptr::read(m_pos));
                    core::ptr::write(op.add(1), core::ptr::read(m_pos.add(1)));
                    op = op.add(2);
                    // goto match_next — tail
                    state = next;
                    t = next;
                    if have_ip!(6) && have_op!(4) {
                        copy4(op, ip);
                        op = op.add(t);
                        ip = ip.add(t);
                    } else {
                        if !have_ip!(t + 3) {
                            return finish_input_overrun(op, out, out_len);
                        }
                        if !have_op!(t) {
                            return finish_output_overrun(op, out, out_len);
                        }
                        let mut tt = t;
                        while tt > 0 {
                            core::ptr::write(op, core::ptr::read(ip));
                            op = op.add(1);
                            ip = ip.add(1);
                            tt -= 1;
                        }
                    }
                    continue 'decode;
                } else {
                    next = t & 3;
                    m_pos = op.sub(1 + M2_MAX_OFFSET);
                    m_pos = m_pos.sub(t >> 2);
                    m_pos = m_pos.sub((core::ptr::read(ip) as usize) << 2);
                    ip = ip.add(1);
                    t = 3;
                }
            } else if t >= 64 {
                next = t & 3;
                m_pos = op.sub(1);
                m_pos = m_pos.sub((t >> 2) & 7);
                m_pos = m_pos.sub((core::ptr::read(ip) as usize) << 3);
                ip = ip.add(1);
                t = (t >> 5) - 1 + (3 - 1);
            } else if t >= 32 {
                t = (t & 31) + (3 - 1);
                if t == 2 {
                    let ip_last = ip;
                    while core::ptr::read(ip) == 0 {
                        ip = ip.add(1);
                        if !have_ip!(1) {
                            return finish_input_overrun(op, out, out_len);
                        }
                    }
                    let offset = (ip as usize).wrapping_sub(ip_last as usize);
                    if offset > MAX_255_COUNT {
                        return LZO_E_ERROR;
                    }
                    let offset2 = (offset << 8).wrapping_sub(offset);
                    t += offset2 + 31 + core::ptr::read(ip) as usize;
                    ip = ip.add(1);
                    if !have_ip!(2) {
                        return finish_input_overrun(op, out, out_len);
                    }
                }
                m_pos = op.sub(1);
                next = get_unaligned_le16(ip) as usize;
                ip = ip.add(2);
                m_pos = m_pos.sub(next >> 2);
                next &= 3;
            } else {
                if !have_ip!(2) {
                    return finish_input_overrun(op, out, out_len);
                }
                next = get_unaligned_le16(ip) as usize;
                if (next & 0xfffc) == 0xfffc && (t & 0xf8) == 0x18 && bitstream_version != 0 {
                    if !have_ip!(3) {
                        return finish_input_overrun(op, out, out_len);
                    }
                    t &= 7;
                    t |= (core::ptr::read(ip.add(2)) as usize) << 3;
                    t += MIN_ZERO_RUN_LENGTH;
                    if !have_op!(t) {
                        return finish_output_overrun(op, out, out_len);
                    }
                    core::ptr::write_bytes(op, 0, t);
                    op = op.add(t);
                    next &= 3;
                    ip = ip.add(3);
                    // goto match_next
                    state = next;
                    t = next;
                    if have_ip!(6) && have_op!(4) {
                        copy4(op, ip);
                        op = op.add(t);
                        ip = ip.add(t);
                    } else {
                        if !have_ip!(t + 3) {
                            return finish_input_overrun(op, out, out_len);
                        }
                        if !have_op!(t) {
                            return finish_output_overrun(op, out, out_len);
                        }
                        let mut tt = t;
                        while tt > 0 {
                            core::ptr::write(op, core::ptr::read(ip));
                            op = op.add(1);
                            ip = ip.add(1);
                            tt -= 1;
                        }
                    }
                    continue 'decode;
                } else {
                    m_pos = op;
                    m_pos = m_pos.sub((t & 8) << 11);
                    t = (t & 7) + (3 - 1);
                    if t == 2 {
                        let ip_last = ip;
                        while core::ptr::read(ip) == 0 {
                            ip = ip.add(1);
                            if !have_ip!(1) {
                                return finish_input_overrun(op, out, out_len);
                            }
                        }
                        let offset = (ip as usize).wrapping_sub(ip_last as usize);
                        if offset > MAX_255_COUNT {
                            return LZO_E_ERROR;
                        }
                        let offset2 = (offset << 8).wrapping_sub(offset);
                        t += offset2 + 7 + core::ptr::read(ip) as usize;
                        ip = ip.add(1);
                        if !have_ip!(2) {
                            return finish_input_overrun(op, out, out_len);
                        }
                        next = get_unaligned_le16(ip) as usize;
                    }
                    ip = ip.add(2);
                    m_pos = m_pos.sub(next >> 2);
                    next &= 3;
                    if m_pos == op as *const u8 {
                        // eof_found
                        core::ptr::write(out_len, (op as usize).wrapping_sub(out as usize));
                        return if t != 3 {
                            LZO_E_ERROR
                        } else if ip == ip_end {
                            LZO_E_OK
                        } else if (ip as usize) < (ip_end as usize) {
                            LZO_E_INPUT_NOT_CONSUMED
                        } else {
                            LZO_E_INPUT_OVERRUN
                        };
                    }
                    m_pos = m_pos.sub(0x4000);
                }
            }

            // ── match copy — shared tail of all match forms ──
            if m_pos < out as *const u8 {
                return finish_lookbehind_overrun(op, out, out_len);
            }
            // CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS fast path
            if (op as usize).wrapping_sub(m_pos as usize) >= 8 {
                let oe = op.add(t);
                if have_op!(t + 15) {
                    loop {
                        copy8(op, m_pos);
                        op = op.add(8);
                        m_pos = m_pos.add(8);
                        copy8(op, m_pos);
                        op = op.add(8);
                        m_pos = m_pos.add(8);
                        if op >= oe {
                            break;
                        }
                    }
                    op = oe;
                    if have_ip!(6) {
                        state = next;
                        copy4(op, ip);
                        op = op.add(next);
                        ip = ip.add(next);
                        continue 'decode;
                    }
                } else {
                    if !have_op!(t) {
                        return finish_output_overrun(op, out, out_len);
                    }
                    while op < oe {
                        core::ptr::write(op, core::ptr::read(m_pos));
                        op = op.add(1);
                        m_pos = m_pos.add(1);
                    }
                }
            } else {
                let oe = op.add(t);
                if !have_op!(t) {
                    return finish_output_overrun(op, out, out_len);
                }
                core::ptr::write(op, core::ptr::read(m_pos));
                core::ptr::write(op.add(1), core::ptr::read(m_pos.add(1)));
                op = op.add(2);
                m_pos = m_pos.add(2);
                while op < oe {
                    core::ptr::write(op, core::ptr::read(m_pos));
                    op = op.add(1);
                    m_pos = m_pos.add(1);
                }
            }

            // match_next — loop tail
            state = next;
            t = next;
            if have_ip!(6) && have_op!(4) {
                copy4(op, ip);
                op = op.add(t);
                ip = ip.add(t);
            } else {
                if !have_ip!(t + 3) {
                    return finish_input_overrun(op, out, out_len);
                }
                if !have_op!(t) {
                    return finish_output_overrun(op, out, out_len);
                }
                let mut tt = t;
                while tt > 0 {
                    core::ptr::write(op, core::ptr::read(ip));
                    op = op.add(1);
                    ip = ip.add(1);
                    tt -= 1;
                }
            }
        }
    }
}

enum LitRun {
    Ok,
    InputOverrun,
    OutputOverrun,
}

/// The exact upstream copy_literal_run composition: unaligned fast path when
/// 15 bytes of slack exist both sides, else byte-wise with NEED checks.
#[inline(always)]
unsafe fn do_copy_literal_run(
    ip: &mut *const u8,
    op: &mut *mut u8,
    t: usize,
    ip_end: *const u8,
    op_end: *mut u8,
) -> LitRun {
    unsafe {
        let ip_avail = (ip_end as usize).wrapping_sub(*ip as usize);
        let op_avail = (op_end as usize).wrapping_sub(*op as usize);
        if ip_avail >= t + 15 && op_avail >= t + 15 {
            let ie = (*ip).add(t);
            let oe = (*op).add(t);
            loop {
                copy8(*op, *ip);
                *op = (*op).add(8);
                *ip = (*ip).add(8);
                copy8(*op, *ip);
                *op = (*op).add(8);
                *ip = (*ip).add(8);
                if *ip >= ie {
                    break;
                }
            }
            *ip = ie;
            *op = oe;
        } else {
            if op_avail < t {
                return LitRun::OutputOverrun;
            }
            if ip_avail < t + 3 {
                return LitRun::InputOverrun;
            }
            let mut tt = t;
            loop {
                core::ptr::write(*op, core::ptr::read(*ip));
                *op = (*op).add(1);
                *ip = (*ip).add(1);
                tt -= 1;
                if tt == 0 {
                    break;
                }
            }
        }
        LitRun::Ok
    }
}

#[inline(always)]
unsafe fn finish_input_overrun(op: *mut u8, out: *mut u8, out_len: *mut usize) -> c_int {
    unsafe {
        core::ptr::write(out_len, (op as usize).wrapping_sub(out as usize));
        LZO_E_INPUT_OVERRUN
    }
}

#[inline(always)]
unsafe fn finish_output_overrun(op: *mut u8, out: *mut u8, out_len: *mut usize) -> c_int {
    unsafe {
        core::ptr::write(out_len, (op as usize).wrapping_sub(out as usize));
        LZO_E_OUTPUT_OVERRUN
    }
}

#[inline(always)]
unsafe fn finish_lookbehind_overrun(op: *mut u8, out: *mut u8, out_len: *mut usize) -> c_int {
    unsafe {
        core::ptr::write(out_len, (op as usize).wrapping_sub(out as usize));
        LZO_E_LOOKBEHIND_OVERRUN
    }
}

// EXPORT_SYMBOL_GPL(lzo1x_decompress_safe) — exact oracle composition:
// .export_symbol section entry ("GPL\0" pad-to-8 + function quad) plus the
// .discard.addressable sentinel — identical structure to timecounter.
core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".balign 8",
    "__export_symbol_lzo1x_decompress_safe:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad lzo1x_decompress_safe",
    ".popsection",
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    "__UNIQUE_ID_addressable_lzo1x_decompress_safe_0:",
    ".quad __export_symbol_lzo1x_decompress_safe",
    ".popsection",
);
