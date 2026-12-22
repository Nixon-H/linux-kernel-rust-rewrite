// SPDX-License-Identifier: GPL-2.0-or-later
//! Decoder for ASN.1 BER/DER/CER encoded bytestream
//!
//! Copyright (C) 2012 Red Hat, Inc. All Rights Reserved.
//! Written by David Howells (dhowells@redhat.com)
//!
//! Rust migration of upstream Linux 7.3.7 `lib/asn1_decoder.c`.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_uchar, c_void};
use kernel::prelude::*;
use kernel::str::CStrExt;

const ASN1_EOC: c_uchar = 0x00;
const ASN1_LONG_TAG: c_uchar = 0x1f;
const ASN1_INDEFINITE_LENGTH: c_uchar = 0x80;
const ASN1_CONS_BIT: c_uchar = 0x20;
const ASN1_PRIM: c_uchar = 0x00;

const ASN1_OP_MATCH__SKIP: u8 = 0x01;
const ASN1_OP_MATCH__ACT: u8 = 0x02;
#[allow(dead_code)]
const ASN1_OP_MATCH__JUMP: u8 = 0x04;
const ASN1_OP_MATCH__ANY: u8 = 0x08;
const ASN1_OP_MATCH__COND: u8 = 0x10;

const ASN1_OP_MATCH: u8 = 0x00;
const ASN1_OP_MATCH_OR_SKIP: u8 = 0x01;
const ASN1_OP_MATCH_ACT: u8 = 0x02;
const ASN1_OP_MATCH_ACT_OR_SKIP: u8 = 0x03;
const ASN1_OP_MATCH_JUMP: u8 = 0x04;
const ASN1_OP_MATCH_JUMP_OR_SKIP: u8 = 0x05;
const ASN1_OP_MATCH_ANY: u8 = 0x08;
const ASN1_OP_MATCH_ANY_OR_SKIP: u8 = 0x09;
const ASN1_OP_MATCH_ANY_ACT: u8 = 0x0a;
const ASN1_OP_MATCH_ANY_ACT_OR_SKIP: u8 = 0x0b;

const ASN1_OP_COND_MATCH_OR_SKIP: u8 = 0x11;
const ASN1_OP_COND_MATCH_ACT_OR_SKIP: u8 = 0x13;
const ASN1_OP_COND_MATCH_JUMP_OR_SKIP: u8 = 0x15;
const ASN1_OP_COND_MATCH_ANY: u8 = 0x18;
const ASN1_OP_COND_MATCH_ANY_OR_SKIP: u8 = 0x19;
const ASN1_OP_COND_MATCH_ANY_ACT: u8 = 0x1a;
const ASN1_OP_COND_MATCH_ANY_ACT_OR_SKIP: u8 = 0x1b;

const ASN1_OP__MATCHES_TAG: u8 = ASN1_OP_COND_MATCH_ANY_ACT_OR_SKIP;

const ASN1_OP_COND_FAIL: u8 = 0x1c;
const ASN1_OP_COMPLETE: u8 = 0x1d;
const ASN1_OP_ACT: u8 = 0x1e;
const ASN1_OP_MAYBE_ACT: u8 = 0x1f;

const ASN1_OP_END_SEQ: u8 = 0x20;
const ASN1_OP_END_SET: u8 = 0x21;
const ASN1_OP_END_SEQ_OF: u8 = 0x22;
const ASN1_OP_END_SET_OF: u8 = 0x23;
const ASN1_OP_END_SEQ_ACT: u8 = 0x24;
const ASN1_OP_END_SET_ACT: u8 = 0x25;
const ASN1_OP_END_SEQ_OF_ACT: u8 = 0x26;
const ASN1_OP_END_SET_OF_ACT: u8 = 0x27;

const ASN1_OP_END__OF: u8 = 0x02;
const ASN1_OP_END__ACT: u8 = 0x04;

const ASN1_OP_RETURN: u8 = 0x28;
const ASN1_OP__NR: usize = (ASN1_OP_RETURN as usize) + 1;

const FLAG_INDEFINITE_LENGTH: c_uchar = 0x01;
const FLAG_MATCHED: c_uchar = 0x02;
const FLAG_LAST_MATCHED: c_uchar = 0x04; /* Last tag matched */
const FLAG_CONS: c_uchar = 0x20; /* Corresponds to CONS bit in the opcode tag
                                  * - ie. whether or not we are going to parse
                                  *   a compound type.
                                  */

const NR_CONS_STACK: usize = 10;
const NR_JUMP_STACK: usize = 10;

const EMSGSIZE: c_int = -(bindings::EMSGSIZE as c_int);
const EBADMSG: c_int = -(bindings::EBADMSG as c_int);

// Required by the kernel Rust printing macros for built-in Rust crates.
const __LOG_PREFIX: &[u8] = b"asn1\0";

static ASN1_OP_LENGTHS: [c_uchar; ASN1_OP__NR] = {
    let mut t = [0 as c_uchar; ASN1_OP__NR];
    /*					OPC TAG JMP ACT */
    t[ASN1_OP_MATCH as usize] = 1 + 1;
    t[ASN1_OP_MATCH_OR_SKIP as usize] = 1 + 1;
    t[ASN1_OP_MATCH_ACT as usize] = 1 + 1 + 1;
    t[ASN1_OP_MATCH_ACT_OR_SKIP as usize] = 1 + 1 + 1;
    t[ASN1_OP_MATCH_JUMP as usize] = 1 + 1 + 1;
    t[ASN1_OP_MATCH_JUMP_OR_SKIP as usize] = 1 + 1 + 1;
    t[ASN1_OP_MATCH_ANY as usize] = 1;
    t[ASN1_OP_MATCH_ANY_OR_SKIP as usize] = 1;
    t[ASN1_OP_MATCH_ANY_ACT as usize] = 1 + 1;
    t[ASN1_OP_MATCH_ANY_ACT_OR_SKIP as usize] = 1 + 1;
    t[ASN1_OP_COND_MATCH_OR_SKIP as usize] = 1 + 1;
    t[ASN1_OP_COND_MATCH_ACT_OR_SKIP as usize] = 1 + 1 + 1;
    t[ASN1_OP_COND_MATCH_JUMP_OR_SKIP as usize] = 1 + 1 + 1;
    t[ASN1_OP_COND_MATCH_ANY as usize] = 1;
    t[ASN1_OP_COND_MATCH_ANY_OR_SKIP as usize] = 1;
    t[ASN1_OP_COND_MATCH_ANY_ACT as usize] = 1 + 1;
    t[ASN1_OP_COND_MATCH_ANY_ACT_OR_SKIP as usize] = 1 + 1;
    t[ASN1_OP_COND_FAIL as usize] = 1;
    t[ASN1_OP_COMPLETE as usize] = 1;
    t[ASN1_OP_ACT as usize] = 1 + 1;
    t[ASN1_OP_MAYBE_ACT as usize] = 1 + 1;
    t[ASN1_OP_RETURN as usize] = 1;
    t[ASN1_OP_END_SEQ as usize] = 1;
    t[ASN1_OP_END_SEQ_OF as usize] = 1 + 1;
    t[ASN1_OP_END_SET as usize] = 1;
    t[ASN1_OP_END_SET_OF as usize] = 1 + 1;
    t[ASN1_OP_END_SEQ_ACT as usize] = 1 + 1;
    t[ASN1_OP_END_SEQ_OF_ACT as usize] = 1 + 1 + 1;
    t[ASN1_OP_END_SET_ACT as usize] = 1 + 1;
    t[ASN1_OP_END_SET_OF_ACT as usize] = 1 + 1 + 1;
    t
};

/*
 * Find the length of an indefinite length object
 * @data: The data buffer
 * @datalen: The end of the innermost containing element in the buffer
 * @_dp: The data parse cursor (updated before returning)
 * @_len: Where to return the size of the element.
 * @_errmsg: Where to return a pointer to an error message on error
 */
unsafe fn asn1_find_indefinite_length(
    data: *const c_uchar,
    datalen: usize,
    dp_io: &mut usize,
    len_out: &mut usize,
    errmsg_out: &mut *const c_char,
) -> c_int {
    // SAFETY: this helper is a raw-pointer transcription of the upstream C
    // helper; every operation inside the single unsafe block relies on the
    // caller-upheld decoder input contract documented at the public entry point.
    unsafe {
    let mut dp: usize = *dp_io;
    let mut len: usize;
    let mut indef_level: c_int = 1;

    let errmsg: *const c_char = 'next_tag: loop {
        if datalen.wrapping_sub(dp) < 2 {
            if datalen == dp {
                break 'next_tag b"Missing EOC in indefinite len cons\0".as_ptr() as *const c_char;
            }
            break 'next_tag b"Data overrun error\0".as_ptr() as *const c_char;
        }

        /* Extract a tag from the data */
        let tag: c_uchar = *data.add(dp);
        dp += 1;
        if tag == ASN1_EOC {
            /* It appears to be an EOC. */
            let eoc_len_byte = *data.add(dp);
            dp += 1;
            if eoc_len_byte != 0 {
                break 'next_tag b"Invalid length EOC\0".as_ptr() as *const c_char;
            }
            indef_level -= 1;
            if indef_level <= 0 {
                *len_out = dp.wrapping_sub(*dp_io);
                *dp_io = dp;
                return 0;
            }
            continue 'next_tag;
        }

        if (tag & 0x1f) == ASN1_LONG_TAG {
            loop {
                if datalen.wrapping_sub(dp) < 2 {
                    break 'next_tag b"Data overrun error\0".as_ptr() as *const c_char;
                }
                let tmp: c_uchar = *data.add(dp);
                dp += 1;
                if (tmp & 0x80) == 0 {
                    break;
                }
            }
        }

        /* Extract the length */
        len = *data.add(dp) as usize;
        dp += 1;
        if len <= 0x7f {
            // check_length:
            if len > datalen.wrapping_sub(dp) {
                break 'next_tag b"Data overrun error\0".as_ptr() as *const c_char;
            }
            dp = dp.wrapping_add(len);
            continue 'next_tag;
        }

        if (len as c_uchar) == ASN1_INDEFINITE_LENGTH {
            /* Indefinite length */
            if (tag & ASN1_CONS_BIT) == ((ASN1_PRIM << 5) as c_uchar) {
                break 'next_tag b"Indefinite len primitive not permitted\0".as_ptr()
                    as *const c_char;
            }
            indef_level += 1;
            continue 'next_tag;
        }

        let mut n: usize = len - 0x80;
        if n > core::mem::size_of::<usize>() - 1 {
            break 'next_tag b"Unsupported length\0".as_ptr() as *const c_char;
        }
        if n > datalen.wrapping_sub(dp) {
            break 'next_tag b"Data overrun error\0".as_ptr() as *const c_char;
        }
        len = 0;
        while n > 0 {
            len <<= 8;
            len |= *data.add(dp) as usize;
            dp += 1;
            n -= 1;
        }
        // check_length:
        if len > datalen.wrapping_sub(dp) {
            break 'next_tag b"Data overrun error\0".as_ptr() as *const c_char;
        }
        dp = dp.wrapping_add(len);
        continue 'next_tag;
    };

    // error:
    *dp_io = dp;
    *errmsg_out = errmsg;
    -1
    }
}

/// Decoder BER/DER/CER ASN.1 according to pattern
///
/// # Safety
///
/// `decoder` must point to a valid `struct asn1_decoder` with a valid `machine`
/// table of `machlen` bytes and a valid `actions` table indexed by the bytecode.
/// `data` must point to `datalen` readable bytes. `context` must be valid for the
/// action callbacks expected by the bytecode.
#[no_mangle]
pub unsafe extern "C" fn asn1_ber_decoder(
    decoder: *const bindings::asn1_decoder,
    context: *mut c_void,
    data: *const c_uchar,
    mut datalen: usize,
) -> c_int {
    // SAFETY: this function is the raw-pointer C ABI boundary described in the
    // function safety contract. The body is a control-flow transcription of
    // upstream and performs pointer operations only under that contract.
    unsafe {
    let machine: *const c_uchar = (*decoder).machine as *const c_uchar;
    let actions: *const bindings::asn1_action_t = (*decoder).actions;
    let machlen: usize = (*decoder).machlen as usize;

    let mut op: u8;
    let mut tag: c_uchar = 0;
    let mut csp: c_uchar = 0;
    let mut jsp: c_uchar = 0;
    let mut optag: c_uchar = 0;
    let mut hdr: c_uchar = 0;
    let mut pc: usize = 0;
    let mut dp: usize = 0;
    let mut tdp: usize = 0;
    let mut len: usize = 0;

    let mut flags: c_uchar = 0;

    let mut cons_dp_stack: [u16; NR_CONS_STACK] = [0; NR_CONS_STACK];
    let mut cons_datalen_stack: [u16; NR_CONS_STACK] = [0; NR_CONS_STACK];
    let mut cons_hdrlen_stack: [c_uchar; NR_CONS_STACK] = [0; NR_CONS_STACK];
    let mut jump_stack: [c_uchar; NR_JUMP_STACK] = [0; NR_JUMP_STACK];

    if datalen > 65535 {
        return EMSGSIZE;
    }

    let errmsg: *const c_char = 'main: {
        'next_op: loop {
            pr_debug!(
                "next_op: pc=\x1b[32m{}\x1b[m/{} dp=\x1b[33m{}\x1b[m/{} C={} J={}\n",
                pc,
                machlen,
                dp,
                datalen,
                csp as c_int,
                jsp as c_int
            );
            if pc >= machlen {
                break 'main b"Machine overrun error\0".as_ptr() as *const c_char;
            }
            op = *machine.add(pc);
            if (op as usize) >= ASN1_OP__NR {
                /* C would index the length table out of bounds for this malformed
                 * bytecode byte. Rust cannot reproduce that UB; take the same
                 * reserved-opcode failure the decoder uses for defined-table holes. */
                pr_err!(
                    "ASN.1 decoder error: Found reserved opcode ({}) pc={}\n",
                    op as c_uint,
                    pc
                );
                return EBADMSG;
            }
            let op_len = ASN1_OP_LENGTHS[op as usize] as usize;
            if op_len > machlen - pc {
                break 'main b"Machine overrun error\0".as_ptr() as *const c_char;
            }

            /* If this command is meant to match a tag, then do that before
             * evaluating the command.
             */
            if op <= ASN1_OP__MATCHES_TAG {
                let tmp: c_uchar;

                /* Skip conditional matches if possible */
                if ((op & ASN1_OP_MATCH__COND) != 0 && (flags & FLAG_MATCHED) != 0)
                    || ((op & ASN1_OP_MATCH__SKIP) != 0 && dp == datalen)
                {
                    flags &= !FLAG_LAST_MATCHED;
                    pc += ASN1_OP_LENGTHS[op as usize] as usize;
                    continue 'next_op;
                }

                flags = 0;
                hdr = 2;

                /* Extract a tag from the data */
                if datalen.wrapping_sub(dp) < 2 {
                    break 'main b"Data overrun error\0".as_ptr() as *const c_char;
                }
                tag = *data.add(dp);
                dp += 1;
                if (tag & 0x1f) == ASN1_LONG_TAG {
                    break 'main b"Long tag not supported\0".as_ptr() as *const c_char;
                }

                if (op & ASN1_OP_MATCH__ANY) != 0 {
                    pr_debug!("- any {:02x}\n", tag as c_uint);
                } else {
                    /* Extract the tag from the machine
                     * - Either CONS or PRIM are permitted in the data if
                     *   CONS is not set in the op stream, otherwise CONS
                     *   is mandatory.
                     */
                    optag = *machine.add(pc + 1);
                    flags |= optag & FLAG_CONS;

                    /* Determine whether the tag matched */
                    tmp = (optag ^ tag) & !(optag & ASN1_CONS_BIT);
                    pr_debug!(
                        "- match? {:02x} {:02x} {:02x}\n",
                        tag as c_uint,
                        optag as c_uint,
                        tmp as c_uint
                    );
                    if tmp != 0 {
                        /* All odd-numbered tags are MATCH_OR_SKIP. */
                        if (op & ASN1_OP_MATCH__SKIP) != 0 {
                            pc += ASN1_OP_LENGTHS[op as usize] as usize;
                            dp -= 1;
                            continue 'next_op;
                        }
                        break 'main b"Unexpected tag\0".as_ptr() as *const c_char;
                    }
                }
                flags |= FLAG_MATCHED;

                len = *data.add(dp) as usize;
                dp += 1;
                if len > 0x7f {
                    if (len as c_uchar) == ASN1_INDEFINITE_LENGTH {
                        /* Indefinite length */
                        if (tag & ASN1_CONS_BIT) == 0 {
                            break 'main b"Indefinite len primitive not permitted\0".as_ptr()
                                as *const c_char;
                        }
                        flags |= FLAG_INDEFINITE_LENGTH;
                        if 2 > datalen.wrapping_sub(dp) {
                            break 'main b"Data overrun error\0".as_ptr() as *const c_char;
                        }
                    } else {
                        let mut n: c_int = (len as c_int) - 0x80;
                        if n > 2 {
                            break 'main b"Unsupported length\0".as_ptr() as *const c_char;
                        }
                        if (n as usize) > datalen.wrapping_sub(dp) {
                            break 'main b"Data overrun error\0".as_ptr() as *const c_char;
                        }
                        hdr = hdr.wrapping_add(n as c_uchar);
                        len = 0;
                        while n > 0 {
                            len <<= 8;
                            len |= *data.add(dp) as usize;
                            dp += 1;
                            n -= 1;
                        }
                        if len > datalen.wrapping_sub(dp) {
                            break 'main b"Data overrun error\0".as_ptr() as *const c_char;
                        }
                    }
                } else {
                    if len > datalen.wrapping_sub(dp) {
                        break 'main b"Data overrun error\0".as_ptr() as *const c_char;
                    }
                }

                if (flags & FLAG_CONS) != 0 {
                    /* For expected compound forms, we stack the positions
                     * of the start and end of the data.
                     */
                    if (csp as usize) >= NR_CONS_STACK {
                        break 'main b"Cons stack overflow\0".as_ptr() as *const c_char;
                    }
                    cons_dp_stack[csp as usize] = dp as u16;
                    cons_hdrlen_stack[csp as usize] = hdr;
                    if (flags & FLAG_INDEFINITE_LENGTH) == 0 {
                        cons_datalen_stack[csp as usize] = datalen as u16;
                        datalen = dp.wrapping_add(len);
                    } else {
                        cons_datalen_stack[csp as usize] = 0;
                    }
                    csp = csp.wrapping_add(1);
                }

                pr_debug!(
                    "- TAG: {:02x} {}{}\n",
                    tag as c_uint,
                    len,
                    (if (flags & FLAG_CONS) != 0 { " CONS" } else { "" })
                );
                tdp = dp;
            }

            /* Decide how to handle the operation */
            match op {
                ASN1_OP_MATCH
                | ASN1_OP_MATCH_OR_SKIP
                | ASN1_OP_MATCH_ACT
                | ASN1_OP_MATCH_ACT_OR_SKIP
                | ASN1_OP_MATCH_ANY
                | ASN1_OP_MATCH_ANY_OR_SKIP
                | ASN1_OP_MATCH_ANY_ACT
                | ASN1_OP_MATCH_ANY_ACT_OR_SKIP
                | ASN1_OP_COND_MATCH_OR_SKIP
                | ASN1_OP_COND_MATCH_ACT_OR_SKIP
                | ASN1_OP_COND_MATCH_ANY
                | ASN1_OP_COND_MATCH_ANY_OR_SKIP
                | ASN1_OP_COND_MATCH_ANY_ACT
                | ASN1_OP_COND_MATCH_ANY_ACT_OR_SKIP => {
                    if (flags & FLAG_CONS) == 0 {
                        if (flags & FLAG_INDEFINITE_LENGTH) != 0 {
                            let mut tmp_dp: usize = dp;
                            let mut e: *const c_char = core::ptr::null();
                            let ret = asn1_find_indefinite_length(
                                data,
                                datalen,
                                &mut tmp_dp,
                                &mut len,
                                &mut e,
                            );
                            if ret < 0 {
                                break 'main e;
                            }
                        }
                        pr_debug!("- LEAF: {}\n", len);
                    }

                    if (op & ASN1_OP_MATCH__ACT) != 0 {
                        let act: c_uchar;
                        if (op & ASN1_OP_MATCH__ANY) != 0 {
                            act = *machine.add(pc + 1);
                        } else {
                            act = *machine.add(pc + 2);
                        }
                        let Some(act_fn) = core::ptr::read(actions.add(act as usize)) else {
                            /* A NULL action entry would be a wild indirect call in C;
                             * reject malformed decoder tables instead of reproducing UB. */
                            return EBADMSG;
                        };
                        let ret = act_fn(
                            context,
                            hdr as usize,
                            tag,
                            data.add(dp) as *const c_void,
                            len,
                        );
                        if ret < 0 {
                            return ret;
                        }
                    }

                    if (flags & FLAG_CONS) == 0 {
                        dp = dp.wrapping_add(len);
                    }
                    pc += ASN1_OP_LENGTHS[op as usize] as usize;
                    continue 'next_op;
                }

                ASN1_OP_MATCH_JUMP
                | ASN1_OP_MATCH_JUMP_OR_SKIP
                | ASN1_OP_COND_MATCH_JUMP_OR_SKIP => {
                    pr_debug!("- MATCH_JUMP\n");
                    if (jsp as usize) == NR_JUMP_STACK {
                        break 'main b"Jump stack overflow\0".as_ptr() as *const c_char;
                    }
                    jump_stack[jsp as usize] = (pc + (ASN1_OP_LENGTHS[op as usize] as usize)) as c_uchar;
                    jsp = jsp.wrapping_add(1);
                    pc = *machine.add(pc + 2) as usize;
                    continue 'next_op;
                }

                ASN1_OP_COND_FAIL => {
                    if (flags & FLAG_MATCHED) == 0 {
                        break 'main b"Unexpected tag\0".as_ptr() as *const c_char;
                    }
                    pc += ASN1_OP_LENGTHS[op as usize] as usize;
                    continue 'next_op;
                }

                ASN1_OP_COMPLETE => {
                    if jsp != 0 || csp != 0 {
                        pr_err!(
                            "ASN.1 decoder error: Stacks not empty at completion ({}, {})\n",
                            jsp as c_uint,
                            csp as c_uint
                        );
                        return EBADMSG;
                    }
                    return 0;
                }

                ASN1_OP_END_SET
                | ASN1_OP_END_SET_ACT
                | ASN1_OP_END_SEQ
                | ASN1_OP_END_SET_OF
                | ASN1_OP_END_SEQ_OF
                | ASN1_OP_END_SEQ_ACT
                | ASN1_OP_END_SET_OF_ACT
                | ASN1_OP_END_SEQ_OF_ACT => {
                    if op == ASN1_OP_END_SET || op == ASN1_OP_END_SET_ACT {
                        if (flags & FLAG_MATCHED) == 0 {
                            break 'main b"Unexpected tag\0".as_ptr() as *const c_char;
                        }
                    }

                    if (csp as usize) <= 0 {
                        break 'main b"Cons stack underflow\0".as_ptr() as *const c_char;
                    }
                    csp = csp.wrapping_sub(1);
                    tdp = cons_dp_stack[csp as usize] as usize;
                    hdr = cons_hdrlen_stack[csp as usize];
                    len = datalen;
                    datalen = cons_datalen_stack[csp as usize] as usize;
                    pr_debug!(
                        "- end cons t={} dp={} l={}/{}\n",
                        tdp,
                        dp,
                        len,
                        datalen
                    );
                    if datalen == 0 {
                        /* Indefinite length - check for the EOC. */
                        datalen = len;
                        if datalen.wrapping_sub(dp) < 2 {
                            break 'main b"Data overrun error\0".as_ptr() as *const c_char;
                        }
                        let first_eoc_byte = *data.add(dp);
                        dp += 1;
                        if first_eoc_byte != 0 {
                            if (op & ASN1_OP_END__OF) != 0 {
                                dp -= 1;
                                csp = csp.wrapping_add(1);
                                pc = *machine.add(pc + 1) as usize;
                                pr_debug!("- continue\n");
                                continue 'next_op;
                            }
                            break 'main b"Missing EOC in indefinite len cons\0".as_ptr()
                                as *const c_char;
                        }
                        let second_eoc_byte = *data.add(dp);
                        dp += 1;
                        if second_eoc_byte != 0 {
                            break 'main b"Invalid length EOC\0".as_ptr() as *const c_char;
                        }
                        len = dp.wrapping_sub(tdp).wrapping_sub(2);
                    } else {
                        if dp < len && (op & ASN1_OP_END__OF) != 0 {
                            datalen = len;
                            csp = csp.wrapping_add(1);
                            pc = *machine.add(pc + 1) as usize;
                            pr_debug!("- continue\n");
                            continue 'next_op;
                        }
                        if dp != len {
                            break 'main b"Cons length error\0".as_ptr() as *const c_char;
                        }
                        len = len.wrapping_sub(tdp);
                        pr_debug!("- cons len l={} d={}\n", len, dp.wrapping_sub(tdp));
                    }

                    if (op & ASN1_OP_END__ACT) != 0 {
                        let act: c_uchar;
                        if (op & ASN1_OP_END__OF) != 0 {
                            act = *machine.add(pc + 2);
                        } else {
                            act = *machine.add(pc + 1);
                        }
                        let Some(act_fn) = core::ptr::read(actions.add(act as usize)) else {
                            /* A NULL action entry would be a wild indirect call in C;
                             * reject malformed decoder tables instead of reproducing UB. */
                            return EBADMSG;
                        };
                        let ret = act_fn(
                            context,
                            hdr as usize,
                            0,
                            data.add(tdp) as *const c_void,
                            len,
                        );
                        if ret < 0 {
                            return ret;
                        }
                    }
                    pc += ASN1_OP_LENGTHS[op as usize] as usize;
                    continue 'next_op;
                }

                ASN1_OP_MAYBE_ACT | ASN1_OP_ACT => {
                    if op == ASN1_OP_MAYBE_ACT && (flags & FLAG_LAST_MATCHED) == 0 {
                        pc += ASN1_OP_LENGTHS[op as usize] as usize;
                        continue 'next_op;
                    }
                    let act: c_uchar = *machine.add(pc + 1);
                    let Some(act_fn) = core::ptr::read(actions.add(act as usize)) else {
                        /* A NULL action entry would be a wild indirect call in C;
                         * reject malformed decoder tables instead of reproducing UB. */
                        return EBADMSG;
                    };
                    let ret = act_fn(
                        context,
                        hdr as usize,
                        tag,
                        data.add(tdp) as *const c_void,
                        len,
                    );
                    if ret < 0 {
                        return ret;
                    }
                    pc += ASN1_OP_LENGTHS[op as usize] as usize;
                    continue 'next_op;
                }

                ASN1_OP_RETURN => {
                    if (jsp as usize) <= 0 {
                        break 'main b"Jump stack underflow\0".as_ptr() as *const c_char;
                    }
                    jsp = jsp.wrapping_sub(1);
                    pc = jump_stack[jsp as usize] as usize;
                    flags |= FLAG_MATCHED | FLAG_LAST_MATCHED;
                    continue 'next_op;
                }

                _ => {
                    /* Shouldn't reach here */
                    pr_err!(
                        "ASN.1 decoder error: Found reserved opcode ({}) pc={}\n",
                        op as c_uint,
                        pc
                    );
                    return EBADMSG;
                }
            }
        }
    };

    // error:
    pr_debug!(
        "\nASN1: {:} [m={} d={} ot={:02x} t={:02x} l={}]\n",
        // SAFETY: errmsg points to a static NUL-terminated byte string.
        CStr::from_char_ptr(errmsg),
        pc,
        dp,
        optag as c_uint,
        tag as c_uint,
        len
    );
    EBADMSG
    }
}
kernel::export_c_symbol_gpl!(asn1_ber_decoder);

// Upstream module metadata:
// MODULE_DESCRIPTION("Decoder for ASN.1 BER/DER/CER encoded bytestream");
// MODULE_LICENSE("GPL");
// This artifact is linked as the replacement library object; no separate Rust
// module object or invented module initialization is introduced.

#[kunit_tests(asn1_decoder_rust)]
mod tests {
    use super::*;

    const EIO: c_int = -(bindings::EIO as c_int);

    #[repr(C)]
    struct ActionCtx {
        calls: c_int,
        ret: c_int,
        hdrlen: usize,
        tag: c_uchar,
        vlen: usize,
        bytes: [u8; 8],
    }

    unsafe extern "C" fn record_action(
        context: *mut c_void,
        hdrlen: usize,
        tag: c_uchar,
        value: *const c_void,
        vlen: usize,
    ) -> c_int {
        unsafe {
            let ctx = &mut *(context as *mut ActionCtx);
            ctx.calls += 1;
            ctx.hdrlen = hdrlen;
            ctx.tag = tag;
            ctx.vlen = vlen;
            ctx.bytes = [0; 8];
            if !value.is_null() && vlen != 0 {
                let n = core::cmp::min(vlen, ctx.bytes.len());
                core::ptr::copy_nonoverlapping(value as *const u8, ctx.bytes.as_mut_ptr(), n);
            }
            ctx.ret
        }
    }

    static ACTIONS: [bindings::asn1_action_t; 1] = [Some(record_action)];

    fn make_decoder<'a>(
        machine: &'a [u8],
        actions: &'a [bindings::asn1_action_t],
    ) -> bindings::asn1_decoder {
        bindings::asn1_decoder {
            machine: machine.as_ptr(),
            machlen: machine.len(),
            actions: actions.as_ptr(),
        }
    }

    fn ctx() -> ActionCtx {
        ActionCtx {
            calls: 0,
            ret: 0,
            hdrlen: 0,
            tag: 0,
            vlen: 0,
            bytes: [0; 8],
        }
    }

    #[test]
    fn primitive_match_action_and_error_propagation() {
        /* MATCH_ACT INTEGER action0; COMPLETE */
        let machine = [ASN1_OP_MATCH_ACT, 0x02, 0, ASN1_OP_COMPLETE];
        let data = [0x02, 0x03, 0xaa, 0xbb, 0xcc];
        let decoder = make_decoder(&machine, &ACTIONS);
        let mut ctx = ctx();

        let ret = unsafe {
            asn1_ber_decoder(
                &decoder,
                &mut ctx as *mut ActionCtx as *mut c_void,
                data.as_ptr(),
                data.len(),
            )
        };
        assert_eq!(ret, 0);
        assert_eq!(ctx.calls, 1);
        assert_eq!(ctx.hdrlen, 2);
        assert_eq!(ctx.tag, 0x02);
        assert_eq!(ctx.vlen, 3);
        assert_eq!(&ctx.bytes[..3], &[0xaa, 0xbb, 0xcc]);

        ctx.ret = EIO;
        let ret = unsafe {
            asn1_ber_decoder(
                &decoder,
                &mut ctx as *mut ActionCtx as *mut c_void,
                data.as_ptr(),
                data.len(),
            )
        };
        assert_eq!(ret, EIO);
        assert_eq!(ctx.calls, 2);
    }

    #[test]
    fn definite_sequence_end_action() {
        /* MATCH SEQUENCE; MATCH INTEGER; END_SEQ_ACT action0; COMPLETE */
        let machine = [
            ASN1_OP_MATCH,
            0x30,
            ASN1_OP_MATCH,
            0x02,
            ASN1_OP_END_SEQ_ACT,
            0,
            ASN1_OP_COMPLETE,
        ];
        let data = [0x30, 0x03, 0x02, 0x01, 0x05];
        let decoder = make_decoder(&machine, &ACTIONS);
        let mut ctx = ctx();

        let ret = unsafe {
            asn1_ber_decoder(
                &decoder,
                &mut ctx as *mut ActionCtx as *mut c_void,
                data.as_ptr(),
                data.len(),
            )
        };
        assert_eq!(ret, 0);
        assert_eq!(ctx.calls, 1);
        assert_eq!(ctx.hdrlen, 2);
        assert_eq!(ctx.tag, 0);
        assert_eq!(ctx.vlen, 3);
        assert_eq!(&ctx.bytes[..3], &[0x02, 0x01, 0x05]);
    }

    #[test]
    fn indefinite_sequence_eoc() {
        /* MATCH SEQUENCE; MATCH INTEGER; END_SEQ; COMPLETE */
        let machine = [
            ASN1_OP_MATCH,
            0x30,
            ASN1_OP_MATCH,
            0x02,
            ASN1_OP_END_SEQ,
            ASN1_OP_COMPLETE,
        ];
        let data = [0x30, 0x80, 0x02, 0x01, 0x05, 0x00, 0x00];
        let decoder = make_decoder(&machine, &ACTIONS);
        let mut ctx = ctx();

        let ret = unsafe {
            asn1_ber_decoder(
                &decoder,
                &mut ctx as *mut ActionCtx as *mut c_void,
                data.as_ptr(),
                data.len(),
            )
        };
        assert_eq!(ret, 0);
        assert_eq!(ctx.calls, 0);
    }

    #[test]
    fn optional_skip_empty_and_mismatched_tag() {
        /* MATCH_OR_SKIP INTEGER; COMPLETE */
        let machine = [ASN1_OP_MATCH_OR_SKIP, 0x02, ASN1_OP_COMPLETE];
        let wrong = [0x04, 0x00];
        let decoder = make_decoder(&machine, &ACTIONS);
        let mut ctx = ctx();

        let ret = unsafe {
            asn1_ber_decoder(
                &decoder,
                &mut ctx as *mut ActionCtx as *mut c_void,
                core::ptr::null(),
                0,
            )
        };
        assert_eq!(ret, 0);

        let ret = unsafe {
            asn1_ber_decoder(
                &decoder,
                &mut ctx as *mut ActionCtx as *mut c_void,
                wrong.as_ptr(),
                wrong.len(),
            )
        };
        assert_eq!(ret, 0);
        assert_eq!(ctx.calls, 0);
    }

    #[test]
    fn truncated_data_is_ebadmsg() {
        let machine = [ASN1_OP_MATCH, 0x02, ASN1_OP_COMPLETE];
        let data = [0x02];
        let decoder = make_decoder(&machine, &ACTIONS);
        let mut ctx = ctx();

        let ret = unsafe {
            asn1_ber_decoder(
                &decoder,
                &mut ctx as *mut ActionCtx as *mut c_void,
                data.as_ptr(),
                data.len(),
            )
        };
        assert_eq!(ret, EBADMSG);
    }
}
