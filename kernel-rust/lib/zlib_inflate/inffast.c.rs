// SPDX-License-Identifier: GPL-2.0
//! Genuine Rust port of Linux 7.3.7 `lib/zlib_inflate/inffast.c`.
//!
//! Fast literal/length/distance decoding loop. Composition notes, all
//! object-verified against the migration oracle `lib/zlib_inflate/inffast.o`:
//! - `z_stream` member offsets used here: next_in+0x00, avail_in+0x08,
//!   next_out+0x18, avail_out+0x20, msg+0x30, state+0x38. Kernel `uLong` is
//!   64-bit in this object.
//! - `inflate_state` member offsets used here: mode+0x00, wsize+0x2c,
//!   whave+0x30, write+0x34, window+0x38, hold+0x40, bits+0x48,
//!   lencode+0x58, distcode+0x60, lenbits+0x68, distbits+0x6c. The same
//!   offsets occur throughout oracle `inflate.o`; the struct is not
//!   randstruct-randomized in this configuration.
//! - `code` table entry layout: op+0(u8), bits+1(u8), val+2(u16), 4-byte
//!   entries. Table indexing scales by four exactly as the oracle does.
//! - The three diagnostic strings occupy `.rodata.str1.1` in oracle order:
//!   "invalid distance too far back" at +0x00, "invalid distance code" at
//!   +0x1e, "invalid literal/length code" at +0x34. Message stores use the
//!   oracle's absolute-store relocation form (`R_X86_64_32S` to the merged
//!   string section), avoiding LLVM string-pool reordering.
//! - Config gates: INFLATE_STRICT unset, CONFIG_ZLIB_DFLTCC unset,
//!   CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y (direct u16 copies).
#![allow(unsafe_code)]

use core::ffi::c_void;

/* z_stream offsets */
const ZS_NEXT_IN: usize = 0x00;
const ZS_AVAIL_IN: usize = 0x08;
const ZS_NEXT_OUT: usize = 0x18;
const ZS_AVAIL_OUT: usize = 0x20;
const ZS_MSG: usize = 0x30;
const ZS_STATE: usize = 0x38;

/* inflate_state offsets */
const IS_MODE: usize = 0x00;
const IS_WSIZE: usize = 0x2c;
const IS_WHAVE: usize = 0x30;
const IS_WRITE: usize = 0x34;
const IS_WINDOW: usize = 0x38;
const IS_HOLD: usize = 0x40;
const IS_BITS: usize = 0x48;
const IS_LENCODE: usize = 0x58;
const IS_DISTCODE: usize = 0x60;
const IS_LENBITS: usize = 0x68;
const IS_DISTBITS: usize = 0x6c;

/* inflate_mode values used here */
const TYPE: i32 = 11;
const BAD: i32 = 27;

/* Merged-string section bytes and ordering exactly as the oracle. The labels
 * are deliberately absent: text relocations reference the section symbol plus
 * constants, which is the oracle composition and leaves no extra Rust data
 * symbols in the object interface. */
core::arch::global_asm!(
    ".pushsection .rodata.str1.1,\"aMS\",@progbits,1",
    ".asciz \"invalid distance too far back\"",
    ".asciz \"invalid distance code\"",
    ".asciz \"invalid literal/length code\"",
    ".popsection",
);

#[inline(always)]
unsafe fn load_u32(base: *const u8, offset: usize) -> u32 {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified member offset is in bounds and naturally aligned.
    unsafe { core::ptr::read(base.add(offset) as *const u32) }
}

#[inline(always)]
unsafe fn store_u32(base: *mut u8, offset: usize, value: u32) {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified member offset is in bounds and naturally aligned.
    unsafe { core::ptr::write(base.add(offset) as *mut u32, value) }
}

#[inline(always)]
unsafe fn store_i32(base: *mut u8, offset: usize, value: i32) {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified member offset is in bounds and naturally aligned.
    unsafe { core::ptr::write(base.add(offset) as *mut i32, value) }
}

#[inline(always)]
unsafe fn load_u64(base: *const u8, offset: usize) -> u64 {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified member offset is in bounds and naturally aligned.
    unsafe { core::ptr::read(base.add(offset) as *const u64) }
}

#[inline(always)]
unsafe fn store_u64(base: *mut u8, offset: usize, value: u64) {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified member offset is in bounds and naturally aligned.
    unsafe { core::ptr::write(base.add(offset) as *mut u64, value) }
}

#[inline(always)]
unsafe fn load_ptr(base: *const u8, offset: usize) -> *mut u8 {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified pointer-member offset is in bounds and naturally aligned.
    unsafe { core::ptr::read(base.add(offset) as *const *mut u8) }
}

#[inline(always)]
unsafe fn store_ptr(base: *mut u8, offset: usize, value: *mut u8) {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified pointer-member offset is in bounds and naturally aligned.
    unsafe { core::ptr::write(base.add(offset) as *mut *mut u8, value) }
}

#[inline(always)]
unsafe fn load_const_ptr(base: *const u8, offset: usize) -> *const u8 {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified pointer-member offset is in bounds and naturally aligned.
    unsafe { core::ptr::read(base.add(offset) as *const *const u8) }
}

#[inline(always)]
unsafe fn store_const_ptr(base: *mut u8, offset: usize, value: *const u8) {
    // SAFETY: the caller supplies an object pointer for which this oracle-
    // verified pointer-member offset is in bounds and naturally aligned.
    unsafe { core::ptr::write(base.add(offset) as *mut *const u8, value) }
}

/// C-layout decoding-table entry mirrored from `inftrees.h`: op+0, bits+1,
/// val+2, four bytes total with two-byte alignment. This is a fixed zlib ABI
/// layout, not a kernel randstruct layout.
#[repr(C)]
#[derive(Copy, Clone)]
struct CodeEntry {
    op: u8,
    bits: u8,
    val: u16,
}

const _: () = assert!(core::mem::size_of::<CodeEntry>() == 4);
const _: () = assert!(core::mem::align_of::<CodeEntry>() == 2);
const _: () = assert!(core::mem::offset_of!(CodeEntry, op) == 0);
const _: () = assert!(core::mem::offset_of!(CodeEntry, bits) == 1);
const _: () = assert!(core::mem::offset_of!(CodeEntry, val) == 2);

/// Exact upstream `inflate_fast` semantics.
///
/// Decode literal, length, and distance codes until end-of-block, insufficient
/// input/output slack, or a data error. On return the stream and state members
/// are updated exactly as upstream.
///
/// # Safety
///
/// The caller must uphold the upstream entry contract: `strm` is a valid
/// `z_stream`, its state is an `inflate_state` in mode LEN, `avail_in >= 6`,
/// `avail_out >= 258`, `start >= avail_out`, and the state bit count is below
/// eight. Input, output, window, and decoding-table storage must satisfy the
/// upstream zlib layout invariants.
#[no_mangle]
pub unsafe extern "C" fn inflate_fast(strm: *mut c_void, start: u32) {
    // SAFETY: the caller upholds the upstream contract above. All structure
    // accesses use the oracle-verified offsets documented at file scope, and
    // every input/output/window dereference follows the upstream control flow.
    unsafe {
        let strm = strm as *mut u8;
        let state = load_ptr(strm, ZS_STATE);
        let mut in_ = load_const_ptr(strm, ZS_NEXT_IN);
        let last = in_.add(load_u64(strm, ZS_AVAIL_IN).wrapping_sub(5) as usize);
        let mut out = load_ptr(strm, ZS_NEXT_OUT);
        let avail_out = load_u64(strm, ZS_AVAIL_OUT);
        let beg = out.wrapping_sub((start as u64).wrapping_sub(avail_out) as usize);
        let end = out.add(avail_out.wrapping_sub(257) as usize);
        let wsize = load_u32(state, IS_WSIZE);
        let whave = load_u32(state, IS_WHAVE);
        let write = load_u32(state, IS_WRITE);
        let window = load_ptr(state, IS_WINDOW);
        let mut hold = load_u64(state, IS_HOLD);
        let mut bits = load_u32(state, IS_BITS);
        let lcode = load_const_ptr(state, IS_LENCODE) as *const CodeEntry;
        let dcode = load_const_ptr(state, IS_DISTCODE) as *const CodeEntry;
        let lmask = 1u32.wrapping_shl(load_u32(state, IS_LENBITS)).wrapping_sub(1);
        let dmask = 1u32.wrapping_shl(load_u32(state, IS_DISTBITS)).wrapping_sub(1);
        let mut this: CodeEntry;
        let mut op: u32;
        let mut len: u32;
        let mut dist: u32;
        let mut from: *mut u8;

        /* Decode literals and length/distance pairs until end-of-block or
           insufficient input data or output space. */
        'outer: loop {
            if bits < 15 {
                hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                in_ = in_.add(1);
                bits = bits.wrapping_add(8);
                hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                in_ = in_.add(1);
                bits = bits.wrapping_add(8);
            }
            this = *lcode.add((hold as u32 & lmask) as usize);
            'dolen: loop {
                op = this.bits as u32;
                hold = hold.wrapping_shr(op);
                bits = bits.wrapping_sub(op);
                op = this.op as u32;
                if op == 0 {
                    /* literal */
                    *out = this.val as u8;
                    out = out.add(1);
                } else if op & 16 != 0 {
                    /* length base */
                    len = this.val as u32;
                    op &= 15;
                    if op != 0 {
                        if bits < op {
                            hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                            in_ = in_.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        len = len.wrapping_add(
                            (hold as u32) & 1u32.wrapping_shl(op).wrapping_sub(1),
                        );
                        hold = hold.wrapping_shr(op);
                        bits = bits.wrapping_sub(op);
                    }
                    if bits < 15 {
                        hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                        in_ = in_.add(1);
                        bits = bits.wrapping_add(8);
                        hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                        in_ = in_.add(1);
                        bits = bits.wrapping_add(8);
                    }
                    this = *dcode.add((hold as u32 & dmask) as usize);
                    /* dodist: */
                    loop {
                        op = this.bits as u32;
                        hold = hold.wrapping_shr(op);
                        bits = bits.wrapping_sub(op);
                        op = this.op as u32;
                        if op & 16 != 0 {
                            /* distance base */
                            dist = this.val as u32;
                            op &= 15;
                            if bits < op {
                                hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                                in_ = in_.add(1);
                                bits = bits.wrapping_add(8);
                                if bits < op {
                                    hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                                    in_ = in_.add(1);
                                    bits = bits.wrapping_add(8);
                                }
                            }
                            dist = dist.wrapping_add(
                                (hold as u32) & 1u32.wrapping_shl(op).wrapping_sub(1),
                            );
                            hold = hold.wrapping_shr(op);
                            bits = bits.wrapping_sub(op);
                            op = (out as usize).wrapping_sub(beg as usize) as u32;
                            if dist > op {
                                /* copy some or all of the match from the window */
                                op = dist.wrapping_sub(op);
                                if op > whave {
                                    core::arch::asm!(
                                        "mov qword ptr [{0}+{off}], offset .rodata.str1.1",
                                        in(reg) strm,
                                        off = const ZS_MSG,
                                        options(nostack)
                                    );
                                    store_i32(state, IS_MODE, BAD);
                                    break 'outer;
                                }
                                from = window;
                                if write == 0 {
                                    /* very common case */
                                    from = from.add(wsize.wrapping_sub(op) as usize);
                                    if op < len {
                                        /* some from window */
                                        len = len.wrapping_sub(op);
                                        /* GCC's oracle composition uses a
                                           zero-based indexed copy and batches
                                           the output-pointer advance. */
                                        let mut copy_index = 0usize;
                                        loop {
                                            *out.add(copy_index) = *from.add(copy_index);
                                            copy_index = copy_index.wrapping_add(1);
                                            if copy_index == op as usize {
                                                break;
                                            }
                                        }
                                        out = out.add(op as usize);
                                        from = out.sub(dist as usize);
                                    }
                                } else if write < op {
                                    /* wrap around window */
                                    from = from.add(
                                        wsize.wrapping_add(write).wrapping_sub(op) as usize,
                                    );
                                    op = op.wrapping_sub(write);
                                    if op < len {
                                        /* some from end of window */
                                        len = len.wrapping_sub(op);
                                        let mut copy_index = 0usize;
                                        loop {
                                            *out.add(copy_index) = *from.add(copy_index);
                                            copy_index = copy_index.wrapping_add(1);
                                            if copy_index == op as usize {
                                                break;
                                            }
                                        }
                                        out = out.add(op as usize);
                                        from = window;
                                        if write < len {
                                            /* some from start of window */
                                            op = write;
                                            len = len.wrapping_sub(op);
                                            loop {
                                                *out = *from;
                                                out = out.add(1);
                                                from = from.add(1);
                                                op = op.wrapping_sub(1);
                                                if op == 0 {
                                                    break;
                                                }
                                            }
                                            from = out.sub(dist as usize);
                                        }
                                    }
                                } else {
                                    /* contiguous in window */
                                    from = from.add(write.wrapping_sub(op) as usize);
                                    if op < len {
                                        /* some from window */
                                        len = len.wrapping_sub(op);
                                        /* GCC's oracle composition uses a
                                           zero-based indexed copy and batches
                                           the output-pointer advance. */
                                        let mut copy_index = 0usize;
                                        loop {
                                            *out.add(copy_index) = *from.add(copy_index);
                                            copy_index = copy_index.wrapping_add(1);
                                            if copy_index == op as usize {
                                                break;
                                            }
                                        }
                                        out = out.add(op as usize);
                                        from = out.sub(dist as usize);
                                    }
                                }
                                while len > 2 {
                                    *out = *from;
                                    out = out.add(1);
                                    from = from.add(1);
                                    *out = *from;
                                    out = out.add(1);
                                    from = from.add(1);
                                    *out = *from;
                                    out = out.add(1);
                                    from = from.add(1);
                                    len = len.wrapping_sub(3);
                                }
                                if len != 0 {
                                    *out = *from;
                                    out = out.add(1);
                                    from = from.add(1);
                                    if len > 1 {
                                        *out = *from;
                                        out = out.add(1);
                                    }
                                }
                            } else {
                                /* copy direct from output, using the oracle's
                                   CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS u16 path */
                                let sout: *mut u16;
                                let loops: u64;

                                from = out.sub(dist as usize);
                                if (out as usize).wrapping_sub(1) & 1 == 0 {
                                    *out = *from;
                                    out = out.add(1);
                                    from = from.add(1);
                                    len = len.wrapping_sub(1);
                                }
                                sout = out as *mut u16;
                                /* GCC hoists the common len>>1 loop count ahead
                                   of the dist>2 dispatch in the oracle; replicate
                                   that algebraic composition rather than the
                                   naive per-branch duplicate. */
                                loops = (len >> 1) as u64;
                                if dist > 2 {
                                    let sfrom = from as *mut u16;
                                    /* Indexed copy plus batched pointer update:
                                       the exact algebraic form visible in the
                                       oracle (loop index to `loops`, then
                                       out/from advance by 2*loops). */
                                    let mut copy_index = 0u64;
                                    loop {
                                        core::ptr::write_unaligned(
                                            sout.add(copy_index as usize),
                                            core::ptr::read_unaligned(sfrom.add(copy_index as usize)),
                                        );
                                        copy_index = copy_index.wrapping_add(1);
                                        if copy_index == loops {
                                            break;
                                        }
                                    }
                                    let copy_bytes = (loops as usize).wrapping_mul(2);
                                    out = out.add(copy_bytes);
                                    from = from.add(copy_bytes);
                                } else {
                                    /* dist == 1 or dist == 2: repeated pattern */
                                    let mut pat16 = core::ptr::read_unaligned(sout.sub(1));
                                    if dist == 1 {
                                        /* Upstream's union-byte composition:
                                           copy byte 1 (the high byte on this
                                           little-endian target) into byte 0. */
                                        let mut pattern_bytes = pat16.to_ne_bytes();
                                        pattern_bytes[0] = pattern_bytes[1];
                                        pat16 = u16::from_ne_bytes(pattern_bytes);
                                    }
                                    let mut copy_index = 0u64;
                                    loop {
                                        core::ptr::write_unaligned(
                                            sout.add(copy_index as usize),
                                            pat16,
                                        );
                                        copy_index = copy_index.wrapping_add(1);
                                        if copy_index == loops {
                                            break;
                                        }
                                    }
                                    out = out.add((loops as usize).wrapping_mul(2));
                                }
                                if len & 1 != 0 {
                                    *out = *from;
                                    out = out.add(1);
                                }
                            }
                            break;
                        } else if op & 64 == 0 {
                            /* second-level distance code */
                            this = *dcode.add(
                                (this.val as u32).wrapping_add(
                                    (hold as u32) & 1u32.wrapping_shl(op).wrapping_sub(1),
                                ) as usize,
                            );
                            continue;
                        } else {
                            core::arch::asm!(
                                "mov qword ptr [{0}+{off}], offset .rodata.str1.1+0x1e",
                                in(reg) strm,
                                off = const ZS_MSG,
                                options(nostack)
                            );
                            store_i32(state, IS_MODE, BAD);
                            break 'outer;
                        }
                    }
                } else if op & 64 == 0 {
                    /* second-level length code */
                    this = *lcode.add(
                        (this.val as u32).wrapping_add(
                            (hold as u32) & 1u32.wrapping_shl(op).wrapping_sub(1),
                        ) as usize,
                    );
                    continue 'dolen;
                } else if op & 32 != 0 {
                    /* end-of-block */
                    store_i32(state, IS_MODE, TYPE);
                    break 'outer;
                } else {
                    core::arch::asm!(
                        "mov qword ptr [{0}+{off}], offset .rodata.str1.1+0x34",
                        in(reg) strm,
                        off = const ZS_MSG,
                        options(nostack)
                    );
                    store_i32(state, IS_MODE, BAD);
                    break 'outer;
                }
                break 'dolen;
            }
            if !(in_ < last && out < end) {
                break;
            }
        }

        /* Return unused bytes. Entry bits are below eight, so `in` cannot go
           too far back; arithmetic is the upstream wrapping composition. */
        len = bits >> 3;
        in_ = in_.sub(len as usize);
        bits = bits.wrapping_sub(len.wrapping_shl(3));
        hold &= (1u32.wrapping_shl(bits).wrapping_sub(1)) as u64;

        /* Update state and stream. The avail_in/avail_out conditional forms
           are algebraic modulo-u32 identities; retain the oracle conditionals
           rather than relying on LLVM's stronger transform. */
        store_const_ptr(strm, ZS_NEXT_IN, in_);
        store_ptr(strm, ZS_NEXT_OUT, out);
        let avail_in = if in_ < last {
            5usize.wrapping_add((last as usize).wrapping_sub(in_ as usize))
        } else {
            5usize.wrapping_sub((in_ as usize).wrapping_sub(last as usize))
        };
        store_u64(strm, ZS_AVAIL_IN, avail_in as u32 as u64);
        let avail_out = if out < end {
            257usize.wrapping_add((end as usize).wrapping_sub(out as usize))
        } else {
            257usize.wrapping_sub((out as usize).wrapping_sub(end as usize))
        };
        store_u64(strm, ZS_AVAIL_OUT, avail_out as u32 as u64);
        store_u64(state, IS_HOLD, hold);
        store_u32(state, IS_BITS, bits);
    }
}
