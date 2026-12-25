// SPDX-License-Identifier: GPL-2.0-only
//! Fast literal/length/distance decoding loop for zlib inflate.
//!
//! Pure-Rust migration of `lib/zlib_inflate/inffast.c` (batch B,
//! zlib_inflate family). Exact upstream semantics: wrapping arithmetic,
//! exact constants, exact control flow, exact struct layouts.
//! `inflate_fast` is composite-internal (linked into `zlib_inflate.o`
//! without EXPORT_SYMBOL, matching the pristine object).
//! Config gates: INFLATE_STRICT unset; CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y
//! (direct u16 copy path); CONFIG_ZLIB_DFLTCC unset.

/// C-layout decoding table entry mirrored from `inftrees.h`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Code {
    op: u8,
    bits: u8,
    val: u16,
}

/// C-layout stream mirrored from `include/linux/zlib.h` (offsets object-
/// verified against the pristine objects: avail_in/avail_out/total_in/
/// total_out/adler are u64 `uLong` in this kernel).
#[repr(C)]
pub struct ZStream {
    next_in: *const u8,
    avail_in: u64,
    total_in: u64,
    next_out: *mut u8,
    avail_out: u64,
    total_out: u64,
    msg: *mut core::ffi::c_char,
    state: *mut core::ffi::c_void,
    workspace: *mut core::ffi::c_void,
    data_type: i32,
    adler: u64,
    reserved: u64,
}

/// C-layout inflate state mirrored from `inflate.h` (offsets object-verified
/// against pristine `inflate.o` disassembly).
#[repr(C)]
pub struct InflateState {
    mode: i32,
    last: i32,
    wrap: i32,
    havedict: i32,
    flags: i32,
    dmax: u32,
    check: u64,
    total: u64,
    wbits: u32,
    wsize: u32,
    whave: u32,
    write: u32,
    window: *mut u8,
    hold: u64,
    bits: u32,
    length: u32,
    offset: u32,
    extra: u32,
    lencode: *const Code,
    distcode: *const Code,
    lenbits: u32,
    distbits: u32,
    ncode: u32,
    nlen: u32,
    ndist: u32,
    have: u32,
    next: *mut Code,
    lens: [u16; 320],
    work: [u16; 288],
    codes: [Code; 2048], // ENOUGH
}

/* inflate_mode values used here */
const TYPE: i32 = 11;
const BAD: i32 = 27;

static MSG_INVALID_DISTANCE_TOO_FAR: &[u8; 30] = b"invalid distance too far back\0";
static MSG_INVALID_DISTANCE_CODE: &[u8; 22] = b"invalid distance code\0";
static MSG_INVALID_LITERAL_LENGTH: &[u8; 28] = b"invalid literal/length code\0";

/// Exact upstream `inflate_fast` semantics.
///
/// # Safety
///
/// Caller must uphold the upstream entry contract: `strm` valid, state mode
/// LEN, avail_in >= 6, avail_out >= 258, `start` >= avail_out, bits < 8.
#[allow(unused_assignments)]
#[no_mangle]
pub unsafe extern "C" fn inflate_fast(strm: *mut ZStream, start: u32) {
    // SAFETY: the caller upholds the upstream entry assumptions; every
    // pointer dereference below stays within the input, output, or window
    // buffers exactly as in the C control flow.
    unsafe {
        let state: *mut InflateState = (*strm).state as *mut InflateState;
        let mut in_: *const u8 = (*strm).next_in;
        let last: *const u8 = in_.add(((*strm).avail_in).wrapping_sub(5) as usize);
        let mut out: *mut u8 = (*strm).next_out;
        let beg: *mut u8 = out.wrapping_sub((start as u64).wrapping_sub((*strm).avail_out) as usize);
        let end: *mut u8 = out.add(((*strm).avail_out).wrapping_sub(257) as usize);
        let wsize: u32 = (*state).wsize;
        let whave: u32 = (*state).whave;
        let write: u32 = (*state).write;
        let window: *mut u8 = (*state).window;
        let mut hold: u64 = (*state).hold;
        let mut bits: u32 = (*state).bits;
        let lcode: *const Code = (*state).lencode;
        let dcode: *const Code = (*state).distcode;
        let lmask: u32 = (1u32.wrapping_shl((*state).lenbits)).wrapping_sub(1);
        let dmask: u32 = (1u32.wrapping_shl((*state).distbits)).wrapping_sub(1);
        let mut this: Code;
        let mut op: u32;
        let mut len: u32;
        let mut dist: u32;
        let mut from: *mut u8;

        /* decode literals and length/distances until end-of-block or not enough
           input data or output space */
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
                    op &= 15; /* number of extra bits */
                    if op != 0 {
                        if bits < op {
                            hold = hold.wrapping_add((*in_ as u64).wrapping_shl(bits));
                            in_ = in_.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        len = len.wrapping_add((hold as u32) & (1u32.wrapping_shl(op)).wrapping_sub(1));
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
                            op &= 15; /* number of extra bits */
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
                            dist = dist.wrapping_add((hold as u32) & (1u32.wrapping_shl(op)).wrapping_sub(1));
                            hold = hold.wrapping_shr(op);
                            bits = bits.wrapping_sub(op);
                            op = (out as usize).wrapping_sub(beg as usize) as u32; /* max distance in output */
                            if dist > op {
                                /* see if copy from window */
                                op = dist.wrapping_sub(op); /* distance back in window */
                                if op > whave {
                                    (*strm).msg = MSG_INVALID_DISTANCE_TOO_FAR.as_ptr() as *mut core::ffi::c_char;
                                    (*state).mode = BAD;
                                    break 'outer;
                                }
                                from = window;
                                if write == 0 {
                                    /* very common case */
                                    from = from.add((wsize.wrapping_sub(op)) as usize);
                                    if op < len {
                                        /* some from window */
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
                                        from = out.sub(dist as usize); /* rest from output */
                                    }
                                } else if write < op {
                                    /* wrap around window */
                                    from = from.add((wsize.wrapping_add(write).wrapping_sub(op)) as usize);
                                    op = op.wrapping_sub(write);
                                    if op < len {
                                        /* some from end of window */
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
                                            from = out.sub(dist as usize); /* rest from output */
                                        }
                                    }
                                } else {
                                    /* contiguous in window */
                                    from = from.add((write.wrapping_sub(op)) as usize);
                                    if op < len {
                                        /* some from window */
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
                                        from = out.sub(dist as usize); /* rest from output */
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
                                        from = from.add(1);
                                    }
                                }
                            } else {
                                let mut sout: *mut u16;
                                let mut loops: u64;

                                from = out.sub(dist as usize); /* copy direct from output */
                                /* minimum length is three */
                                /* Align out addr */
                                if ((out as usize).wrapping_sub(1) & 1) == 0 {
                                    *out = *from;
                                    out = out.add(1);
                                    from = from.add(1);
                                    len = len.wrapping_sub(1);
                                }
                                sout = out as *mut u16;
                                if dist > 2 {
                                    let mut sfrom: *mut u16 = from as *mut u16;
                                    loops = (len >> 1) as u64;
                                    loop {
                                        /* CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y:
                                           direct u16 copy */
                                        core::ptr::write_unaligned(sout, core::ptr::read_unaligned(sfrom));
                                        sout = sout.add(1);
                                        sfrom = sfrom.add(1);
                                        loops = loops.wrapping_sub(1);
                                        if loops == 0 {
                                            break;
                                        }
                                    }
                                    out = sout as *mut u8;
                                    from = sfrom as *mut u8;
                                } else {
                                    /* dist == 1 or dist == 2 */
                                    let mut pat16: u16;

                                    pat16 = core::ptr::read_unaligned(sout.sub(1));
                                    if dist == 1 {
                                        /* copy one char pattern to both bytes */
                                        let hi = (pat16 >> 8) & 0xff;
                                        pat16 = (hi << 8) | hi;
                                    }
                                    loops = (len >> 1) as u64;
                                    loop {
                                        core::ptr::write_unaligned(sout, pat16);
                                        sout = sout.add(1);
                                        loops = loops.wrapping_sub(1);
                                        if loops == 0 {
                                            break;
                                        }
                                    }
                                    out = sout as *mut u8;
                                }
                                if len & 1 != 0 {
                                    *out = *from;
                                    out = out.add(1);
                                    from = from.add(1);
                                }
                            }
                            break; /* break out of dodist loop */
                        } else if op & 64 == 0 {
                            /* 2nd level distance code */
                            this = *dcode.add(
                                (this.val as u32).wrapping_add((hold as u32) & (1u32.wrapping_shl(op)).wrapping_sub(1))
                                    as usize,
                            );
                            continue; /* goto dodist */
                        } else {
                            (*strm).msg = MSG_INVALID_DISTANCE_CODE.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            break 'outer;
                        }
                    }
                } else if op & 64 == 0 {
                    /* 2nd level length code */
                    this = *lcode.add(
                        (this.val as u32).wrapping_add((hold as u32) & (1u32.wrapping_shl(op)).wrapping_sub(1))
                            as usize,
                    );
                    continue 'dolen;
                } else if op & 32 != 0 {
                    /* end-of-block */
                    (*state).mode = TYPE;
                    break 'outer;
                } else {
                    (*strm).msg = MSG_INVALID_LITERAL_LENGTH.as_ptr() as *mut core::ffi::c_char;
                    (*state).mode = BAD;
                    break 'outer;
                }
                break 'dolen;
            }
            if !(in_ < last && out < end) {
                break;
            }
        }

        /* return unused bytes (on entry, bits < 8, so in won't go too far back) */
        len = bits >> 3;
        in_ = in_.sub(len as usize);
        bits = bits.wrapping_sub(len.wrapping_shl(3));
        hold &= (1u32.wrapping_shl(bits)).wrapping_sub(1) as u64;

        /* update state and return */
        (*strm).next_in = in_;
        (*strm).next_out = out;
        (*strm).avail_in = (if in_ < last {
            5usize.wrapping_add((last as usize).wrapping_sub(in_ as usize))
        } else {
            5usize.wrapping_sub((in_ as usize).wrapping_sub(last as usize))
        }) as u32 as u64;
        (*strm).avail_out = (if out < end {
            257usize.wrapping_add((end as usize).wrapping_sub(out as usize))
        } else {
            257usize.wrapping_sub((out as usize).wrapping_sub(end as usize))
        }) as u32 as u64;
        (*state).hold = hold;
        (*state).bits = bits;
    }
}
