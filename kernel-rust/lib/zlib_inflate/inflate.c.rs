// SPDX-License-Identifier: GPL-2.0-only
//! zlib decompression state machine.
//!
//! Pure-Rust migration of `lib/zlib_inflate/inflate.c` (batch B,
//! zlib_inflate family). Exact upstream semantics: wrapping arithmetic,
//! exact constants, exact control flow, exact struct layouts.
//! Config gates: CONFIG_ZLIB_DFLTCC unset (all hooks no-ops,
//! INFLATE_NEED_UPDATEWINDOW/INFLATE_NEED_CHECKSUM are 1), INFLATE_STRICT
//! unset, PKZIP_BUG_WORKAROUND undefined. Struct offsets object-verified
//! against pristine `inflate.o` disassembly: sizeof(inflate_state)=0x2548,
//! sizeof(inflate_workspace)=0xa548, working_window at +0x2548.
//! All exported symbols here are composite-internal; EXPORT_SYMBOL entries
//! live in `inflate_syms.o`, matching the pristine composition.

/// C-layout decoding table entry mirrored from `inftrees.h`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Code {
    op: u8,
    bits: u8,
    val: u16,
}

/// C-layout stream mirrored from `include/linux/zlib.h`.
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

/// C-layout inflate state mirrored from `inflate.h` (sizeof 0x2548,
/// object-verified).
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

/// C-layout workspace mirrored from `infutil.h`: inflate_state at offset 0,
/// working_window at 0x2548 (CONFIG_ZLIB_DFLTCC unset).
#[repr(C)]
pub struct InflateWorkspace {
    inflate_state: InflateState,
    working_window: [u8; 32768], // 1 << MAX_WBITS
}

/* inflate_mode values (exact upstream enum order) */
const HEAD: i32 = 0;
const DICTID: i32 = 9;
const DICT: i32 = 10;
const TYPE: i32 = 11;
const TYPEDO: i32 = 12;
const STORED: i32 = 13;
const COPY: i32 = 14;
const TABLE: i32 = 15;
const LENLENS: i32 = 16;
const CODELENS: i32 = 17;
const LEN: i32 = 18;
const LENEXT: i32 = 19;
const DIST: i32 = 20;
const DISTEXT: i32 = 21;
const MATCH: i32 = 22;
const LIT: i32 = 23;
const CHECK: i32 = 24;
const DONE: i32 = 26;
const BAD: i32 = 27;
const MEM: i32 = 28;

/* zlib return codes / constants */
const Z_OK: i32 = 0;
const Z_STREAM_END: i32 = 1;
const Z_NEED_DICT: i32 = 2;
const Z_STREAM_ERROR: i32 = -2;
const Z_DATA_ERROR: i32 = -3;
const Z_MEM_ERROR: i32 = -4;
const Z_BUF_ERROR: i32 = -5;
const Z_PACKET_FLUSH: i32 = 2;
const Z_FINISH: i32 = 5;
const Z_BLOCK: i32 = 6;
const Z_DEFLATED: u32 = 8;

/* inftrees codetype values */
const CODES: i32 = 0;
const LENS: i32 = 1;
const DISTS: i32 = 2;

unsafe extern "C" {
    fn inflate_fast(strm: *mut ZStream, start: u32);
    fn zlib_inflate_table(
        type_: i32,
        lens: *mut u16,
        codes: u32,
        table: *mut *mut Code,
        bits: *mut u32,
        work: *mut u16,
    ) -> i32;
}

/* adler32 helpers from zutil.h */
const BASE: u64 = 65521;
const NMAX: u32 = 5552;

/// Exact upstream `zlib_adler32` semantics (static inline in zutil.h).
///
/// # Safety
///
/// `buf` must be valid for `len` readable bytes unless null.
#[inline(never)]
#[no_mangle]
unsafe fn zlib_adler32(adler: u64, buf: *const u8, len: u32) -> u64 {
    unsafe {
        let mut s1: u64 = adler & 0xffff;
        let mut s2: u64 = (adler >> 16) & 0xffff;
        let mut k: i32;
        let mut len = len;
        let mut buf = buf;

        if buf.is_null() {
            return 1;
        }

        while len > 0 {
            k = if len < NMAX { len as i32 } else { NMAX as i32 };
            len = len.wrapping_sub(k as u32);
            while k >= 16 {
                /* DO16(buf) */
                let mut i = 0usize;
                while i < 16 {
                    s1 = s1.wrapping_add(*buf.add(i) as u64);
                    s2 = s2.wrapping_add(s1);
                    i += 1;
                }
                buf = buf.add(16);
                k -= 16;
            }
            if k != 0 {
                loop {
                    s1 = s1.wrapping_add(*buf as u64);
                    buf = buf.add(1);
                    s2 = s2.wrapping_add(s1);
                    k -= 1;
                    if k == 0 {
                        break;
                    }
                }
            }
            s1 %= BASE;
            s2 %= BASE;
        }
        (s2 << 16) | s1
    }
}

/// Exact upstream `zlib_inflate_workspacesize`.
///
/// # Safety
///
/// No pointer inputs; always safe to call.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflate_workspacesize() -> i32 {
    core::mem::size_of::<InflateWorkspace>() as i32
}

/// Exact upstream `zlib_inflateReset` semantics.
///
/// # Safety
///
/// Caller must uphold the upstream contract: `strm` valid or null.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflateReset(strm: *mut ZStream) -> i32 {
    unsafe {
        if strm.is_null() || (*strm).state.is_null() {
            return Z_STREAM_ERROR;
        }
        let state: *mut InflateState = (*strm).state as *mut InflateState;
        (*strm).total_in = 0;
        (*strm).total_out = 0;
        (*state).total = 0;
        (*strm).msg = core::ptr::null_mut();
        (*strm).adler = 1; /* to support ill-conceived Java test suite */
        (*state).mode = HEAD;
        (*state).last = 0;
        (*state).havedict = 0;
        (*state).dmax = 32768;
        (*state).hold = 0;
        (*state).bits = 0;
        (*state).lencode = (*state).codes.as_ptr();
        (*state).distcode = (*state).codes.as_ptr();
        (*state).next = (*state).codes.as_mut_ptr();

        /* Initialise Window */
        (*state).wsize = 1u32.wrapping_shl((*state).wbits);
        (*state).write = 0;
        (*state).whave = 0;

        /* INFLATE_RESET_HOOK(strm) is a no-op (CONFIG_ZLIB_DFLTCC unset) */
        Z_OK
    }
}

/// Exact upstream `zlib_inflateInit2` semantics.
///
/// # Safety
///
/// Caller must uphold the upstream contract: `strm` valid or null, with
/// `strm->workspace` pointing at a workspace of `zlib_inflate_workspacesize()`
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflateInit2(strm: *mut ZStream, window_bits: i32) -> i32 {
    unsafe {
        let mut window_bits = window_bits;
        if strm.is_null() {
            return Z_STREAM_ERROR;
        }
        (*strm).msg = core::ptr::null_mut(); /* in case we return an error */

        /* state = &WS(strm)->inflate_state — inflate_state is at offset 0 */
        let state: *mut InflateState = (*strm).workspace as *mut InflateState;
        (*strm).state = state as *mut core::ffi::c_void;

        if window_bits < 0 {
            (*state).wrap = 0;
            window_bits = window_bits.wrapping_neg();
        } else {
            (*state).wrap = (window_bits >> 4).wrapping_add(1);
        }
        if window_bits < 8 || window_bits > 15 {
            return Z_STREAM_ERROR;
        }
        (*state).wbits = window_bits as u32;
        /* CONFIG_ZLIB_DFLTCC unset: window is the plain working_window at +0x2548 */
        (*state).window = ((*strm).workspace as *mut u8).add(0x2548);

        zlib_inflateReset(strm)
    }
}

/// Exact upstream `zlib_fixedtables` semantics.
///
/// # Safety
///
/// `state` must be valid.
unsafe fn zlib_fixedtables(state: *mut InflateState) {
    #[export_name = "lenfix.1"]
    static LENFIX: [Code; 512] = [
        Code { op: 96, bits: 7, val: 0 }, Code { op: 0, bits: 8, val: 80 }, Code { op: 0, bits: 8, val: 16 }, Code { op: 20, bits: 8, val: 115 },
        Code { op: 18, bits: 7, val: 31 }, Code { op: 0, bits: 8, val: 112 }, Code { op: 0, bits: 8, val: 48 }, Code { op: 0, bits: 9, val: 192 },
        Code { op: 16, bits: 7, val: 10 }, Code { op: 0, bits: 8, val: 96 }, Code { op: 0, bits: 8, val: 32 }, Code { op: 0, bits: 9, val: 160 },
        Code { op: 0, bits: 8, val: 0 }, Code { op: 0, bits: 8, val: 128 }, Code { op: 0, bits: 8, val: 64 }, Code { op: 0, bits: 9, val: 224 },
        Code { op: 16, bits: 7, val: 6 }, Code { op: 0, bits: 8, val: 88 }, Code { op: 0, bits: 8, val: 24 }, Code { op: 0, bits: 9, val: 144 },
        Code { op: 19, bits: 7, val: 59 }, Code { op: 0, bits: 8, val: 120 }, Code { op: 0, bits: 8, val: 56 }, Code { op: 0, bits: 9, val: 208 },
        Code { op: 17, bits: 7, val: 17 }, Code { op: 0, bits: 8, val: 104 }, Code { op: 0, bits: 8, val: 40 }, Code { op: 0, bits: 9, val: 176 },
        Code { op: 0, bits: 8, val: 8 }, Code { op: 0, bits: 8, val: 136 }, Code { op: 0, bits: 8, val: 72 }, Code { op: 0, bits: 9, val: 240 },
        Code { op: 16, bits: 7, val: 4 }, Code { op: 0, bits: 8, val: 84 }, Code { op: 0, bits: 8, val: 20 }, Code { op: 21, bits: 8, val: 227 },
        Code { op: 19, bits: 7, val: 43 }, Code { op: 0, bits: 8, val: 116 }, Code { op: 0, bits: 8, val: 52 }, Code { op: 0, bits: 9, val: 200 },
        Code { op: 17, bits: 7, val: 13 }, Code { op: 0, bits: 8, val: 100 }, Code { op: 0, bits: 8, val: 36 }, Code { op: 0, bits: 9, val: 168 },
        Code { op: 0, bits: 8, val: 4 }, Code { op: 0, bits: 8, val: 132 }, Code { op: 0, bits: 8, val: 68 }, Code { op: 0, bits: 9, val: 232 },
        Code { op: 16, bits: 7, val: 8 }, Code { op: 0, bits: 8, val: 92 }, Code { op: 0, bits: 8, val: 28 }, Code { op: 0, bits: 9, val: 152 },
        Code { op: 20, bits: 7, val: 83 }, Code { op: 0, bits: 8, val: 124 }, Code { op: 0, bits: 8, val: 60 }, Code { op: 0, bits: 9, val: 216 },
        Code { op: 18, bits: 7, val: 23 }, Code { op: 0, bits: 8, val: 108 }, Code { op: 0, bits: 8, val: 44 }, Code { op: 0, bits: 9, val: 184 },
        Code { op: 0, bits: 8, val: 12 }, Code { op: 0, bits: 8, val: 140 }, Code { op: 0, bits: 8, val: 76 }, Code { op: 0, bits: 9, val: 248 },
        Code { op: 16, bits: 7, val: 3 }, Code { op: 0, bits: 8, val: 82 }, Code { op: 0, bits: 8, val: 18 }, Code { op: 21, bits: 8, val: 163 },
        Code { op: 19, bits: 7, val: 35 }, Code { op: 0, bits: 8, val: 114 }, Code { op: 0, bits: 8, val: 50 }, Code { op: 0, bits: 9, val: 196 },
        Code { op: 17, bits: 7, val: 11 }, Code { op: 0, bits: 8, val: 98 }, Code { op: 0, bits: 8, val: 34 }, Code { op: 0, bits: 9, val: 164 },
        Code { op: 0, bits: 8, val: 2 }, Code { op: 0, bits: 8, val: 130 }, Code { op: 0, bits: 8, val: 66 }, Code { op: 0, bits: 9, val: 228 },
        Code { op: 16, bits: 7, val: 7 }, Code { op: 0, bits: 8, val: 90 }, Code { op: 0, bits: 8, val: 26 }, Code { op: 0, bits: 9, val: 148 },
        Code { op: 20, bits: 7, val: 67 }, Code { op: 0, bits: 8, val: 122 }, Code { op: 0, bits: 8, val: 58 }, Code { op: 0, bits: 9, val: 212 },
        Code { op: 18, bits: 7, val: 19 }, Code { op: 0, bits: 8, val: 106 }, Code { op: 0, bits: 8, val: 42 }, Code { op: 0, bits: 9, val: 180 },
        Code { op: 0, bits: 8, val: 10 }, Code { op: 0, bits: 8, val: 138 }, Code { op: 0, bits: 8, val: 74 }, Code { op: 0, bits: 9, val: 244 },
        Code { op: 16, bits: 7, val: 5 }, Code { op: 0, bits: 8, val: 86 }, Code { op: 0, bits: 8, val: 22 }, Code { op: 64, bits: 8, val: 0 },
        Code { op: 19, bits: 7, val: 51 }, Code { op: 0, bits: 8, val: 118 }, Code { op: 0, bits: 8, val: 54 }, Code { op: 0, bits: 9, val: 204 },
        Code { op: 17, bits: 7, val: 15 }, Code { op: 0, bits: 8, val: 102 }, Code { op: 0, bits: 8, val: 38 }, Code { op: 0, bits: 9, val: 172 },
        Code { op: 0, bits: 8, val: 6 }, Code { op: 0, bits: 8, val: 134 }, Code { op: 0, bits: 8, val: 70 }, Code { op: 0, bits: 9, val: 236 },
        Code { op: 16, bits: 7, val: 9 }, Code { op: 0, bits: 8, val: 94 }, Code { op: 0, bits: 8, val: 30 }, Code { op: 0, bits: 9, val: 156 },
        Code { op: 20, bits: 7, val: 99 }, Code { op: 0, bits: 8, val: 126 }, Code { op: 0, bits: 8, val: 62 }, Code { op: 0, bits: 9, val: 220 },
        Code { op: 18, bits: 7, val: 27 }, Code { op: 0, bits: 8, val: 110 }, Code { op: 0, bits: 8, val: 46 }, Code { op: 0, bits: 9, val: 188 },
        Code { op: 0, bits: 8, val: 14 }, Code { op: 0, bits: 8, val: 142 }, Code { op: 0, bits: 8, val: 78 }, Code { op: 0, bits: 9, val: 252 },
        Code { op: 96, bits: 7, val: 0 }, Code { op: 0, bits: 8, val: 81 }, Code { op: 0, bits: 8, val: 17 }, Code { op: 21, bits: 8, val: 131 },
        Code { op: 18, bits: 7, val: 31 }, Code { op: 0, bits: 8, val: 113 }, Code { op: 0, bits: 8, val: 49 }, Code { op: 0, bits: 9, val: 194 },
        Code { op: 16, bits: 7, val: 10 }, Code { op: 0, bits: 8, val: 97 }, Code { op: 0, bits: 8, val: 33 }, Code { op: 0, bits: 9, val: 162 },
        Code { op: 0, bits: 8, val: 1 }, Code { op: 0, bits: 8, val: 129 }, Code { op: 0, bits: 8, val: 65 }, Code { op: 0, bits: 9, val: 226 },
        Code { op: 16, bits: 7, val: 6 }, Code { op: 0, bits: 8, val: 89 }, Code { op: 0, bits: 8, val: 25 }, Code { op: 0, bits: 9, val: 146 },
        Code { op: 19, bits: 7, val: 59 }, Code { op: 0, bits: 8, val: 121 }, Code { op: 0, bits: 8, val: 57 }, Code { op: 0, bits: 9, val: 210 },
        Code { op: 17, bits: 7, val: 17 }, Code { op: 0, bits: 8, val: 105 }, Code { op: 0, bits: 8, val: 41 }, Code { op: 0, bits: 9, val: 178 },
        Code { op: 0, bits: 8, val: 9 }, Code { op: 0, bits: 8, val: 137 }, Code { op: 0, bits: 8, val: 73 }, Code { op: 0, bits: 9, val: 242 },
        Code { op: 16, bits: 7, val: 4 }, Code { op: 0, bits: 8, val: 85 }, Code { op: 0, bits: 8, val: 21 }, Code { op: 16, bits: 8, val: 258 },
        Code { op: 19, bits: 7, val: 43 }, Code { op: 0, bits: 8, val: 117 }, Code { op: 0, bits: 8, val: 53 }, Code { op: 0, bits: 9, val: 202 },
        Code { op: 17, bits: 7, val: 13 }, Code { op: 0, bits: 8, val: 101 }, Code { op: 0, bits: 8, val: 37 }, Code { op: 0, bits: 9, val: 170 },
        Code { op: 0, bits: 8, val: 5 }, Code { op: 0, bits: 8, val: 133 }, Code { op: 0, bits: 8, val: 69 }, Code { op: 0, bits: 9, val: 234 },
        Code { op: 16, bits: 7, val: 8 }, Code { op: 0, bits: 8, val: 93 }, Code { op: 0, bits: 8, val: 29 }, Code { op: 0, bits: 9, val: 154 },
        Code { op: 20, bits: 7, val: 83 }, Code { op: 0, bits: 8, val: 125 }, Code { op: 0, bits: 8, val: 61 }, Code { op: 0, bits: 9, val: 218 },
        Code { op: 18, bits: 7, val: 23 }, Code { op: 0, bits: 8, val: 109 }, Code { op: 0, bits: 8, val: 45 }, Code { op: 0, bits: 9, val: 186 },
        Code { op: 0, bits: 8, val: 13 }, Code { op: 0, bits: 8, val: 141 }, Code { op: 0, bits: 8, val: 77 }, Code { op: 0, bits: 9, val: 250 },
        Code { op: 16, bits: 7, val: 3 }, Code { op: 0, bits: 8, val: 83 }, Code { op: 0, bits: 8, val: 19 }, Code { op: 21, bits: 8, val: 195 },
        Code { op: 19, bits: 7, val: 35 }, Code { op: 0, bits: 8, val: 115 }, Code { op: 0, bits: 8, val: 51 }, Code { op: 0, bits: 9, val: 198 },
        Code { op: 17, bits: 7, val: 11 }, Code { op: 0, bits: 8, val: 99 }, Code { op: 0, bits: 8, val: 35 }, Code { op: 0, bits: 9, val: 166 },
        Code { op: 0, bits: 8, val: 3 }, Code { op: 0, bits: 8, val: 131 }, Code { op: 0, bits: 8, val: 67 }, Code { op: 0, bits: 9, val: 230 },
        Code { op: 16, bits: 7, val: 7 }, Code { op: 0, bits: 8, val: 91 }, Code { op: 0, bits: 8, val: 27 }, Code { op: 0, bits: 9, val: 150 },
        Code { op: 20, bits: 7, val: 67 }, Code { op: 0, bits: 8, val: 123 }, Code { op: 0, bits: 8, val: 59 }, Code { op: 0, bits: 9, val: 214 },
        Code { op: 18, bits: 7, val: 19 }, Code { op: 0, bits: 8, val: 107 }, Code { op: 0, bits: 8, val: 43 }, Code { op: 0, bits: 9, val: 182 },
        Code { op: 0, bits: 8, val: 11 }, Code { op: 0, bits: 8, val: 139 }, Code { op: 0, bits: 8, val: 75 }, Code { op: 0, bits: 9, val: 246 },
        Code { op: 16, bits: 7, val: 5 }, Code { op: 0, bits: 8, val: 87 }, Code { op: 0, bits: 8, val: 23 }, Code { op: 64, bits: 8, val: 0 },
        Code { op: 19, bits: 7, val: 51 }, Code { op: 0, bits: 8, val: 119 }, Code { op: 0, bits: 8, val: 55 }, Code { op: 0, bits: 9, val: 206 },
        Code { op: 17, bits: 7, val: 15 }, Code { op: 0, bits: 8, val: 103 }, Code { op: 0, bits: 8, val: 39 }, Code { op: 0, bits: 9, val: 174 },
        Code { op: 0, bits: 8, val: 7 }, Code { op: 0, bits: 8, val: 135 }, Code { op: 0, bits: 8, val: 71 }, Code { op: 0, bits: 9, val: 238 },
        Code { op: 16, bits: 7, val: 9 }, Code { op: 0, bits: 8, val: 95 }, Code { op: 0, bits: 8, val: 31 }, Code { op: 0, bits: 9, val: 158 },
        Code { op: 20, bits: 7, val: 99 }, Code { op: 0, bits: 8, val: 127 }, Code { op: 0, bits: 8, val: 63 }, Code { op: 0, bits: 9, val: 222 },
        Code { op: 18, bits: 7, val: 27 }, Code { op: 0, bits: 8, val: 111 }, Code { op: 0, bits: 8, val: 47 }, Code { op: 0, bits: 9, val: 190 },
        Code { op: 0, bits: 8, val: 15 }, Code { op: 0, bits: 8, val: 143 }, Code { op: 0, bits: 8, val: 79 }, Code { op: 0, bits: 9, val: 254 },
        Code { op: 96, bits: 7, val: 0 }, Code { op: 0, bits: 8, val: 80 }, Code { op: 0, bits: 8, val: 16 }, Code { op: 20, bits: 8, val: 115 },
        Code { op: 18, bits: 7, val: 31 }, Code { op: 0, bits: 8, val: 112 }, Code { op: 0, bits: 8, val: 48 }, Code { op: 0, bits: 9, val: 193 },
        Code { op: 16, bits: 7, val: 10 }, Code { op: 0, bits: 8, val: 96 }, Code { op: 0, bits: 8, val: 32 }, Code { op: 0, bits: 9, val: 161 },
        Code { op: 0, bits: 8, val: 0 }, Code { op: 0, bits: 8, val: 128 }, Code { op: 0, bits: 8, val: 64 }, Code { op: 0, bits: 9, val: 225 },
        Code { op: 16, bits: 7, val: 6 }, Code { op: 0, bits: 8, val: 88 }, Code { op: 0, bits: 8, val: 24 }, Code { op: 0, bits: 9, val: 145 },
        Code { op: 19, bits: 7, val: 59 }, Code { op: 0, bits: 8, val: 120 }, Code { op: 0, bits: 8, val: 56 }, Code { op: 0, bits: 9, val: 209 },
        Code { op: 17, bits: 7, val: 17 }, Code { op: 0, bits: 8, val: 104 }, Code { op: 0, bits: 8, val: 40 }, Code { op: 0, bits: 9, val: 177 },
        Code { op: 0, bits: 8, val: 8 }, Code { op: 0, bits: 8, val: 136 }, Code { op: 0, bits: 8, val: 72 }, Code { op: 0, bits: 9, val: 241 },
        Code { op: 16, bits: 7, val: 4 }, Code { op: 0, bits: 8, val: 84 }, Code { op: 0, bits: 8, val: 20 }, Code { op: 21, bits: 8, val: 227 },
        Code { op: 19, bits: 7, val: 43 }, Code { op: 0, bits: 8, val: 116 }, Code { op: 0, bits: 8, val: 52 }, Code { op: 0, bits: 9, val: 201 },
        Code { op: 17, bits: 7, val: 13 }, Code { op: 0, bits: 8, val: 100 }, Code { op: 0, bits: 8, val: 36 }, Code { op: 0, bits: 9, val: 169 },
        Code { op: 0, bits: 8, val: 4 }, Code { op: 0, bits: 8, val: 132 }, Code { op: 0, bits: 8, val: 68 }, Code { op: 0, bits: 9, val: 233 },
        Code { op: 16, bits: 7, val: 8 }, Code { op: 0, bits: 8, val: 92 }, Code { op: 0, bits: 8, val: 28 }, Code { op: 0, bits: 9, val: 153 },
        Code { op: 20, bits: 7, val: 83 }, Code { op: 0, bits: 8, val: 124 }, Code { op: 0, bits: 8, val: 60 }, Code { op: 0, bits: 9, val: 217 },
        Code { op: 18, bits: 7, val: 23 }, Code { op: 0, bits: 8, val: 108 }, Code { op: 0, bits: 8, val: 44 }, Code { op: 0, bits: 9, val: 185 },
        Code { op: 0, bits: 8, val: 12 }, Code { op: 0, bits: 8, val: 140 }, Code { op: 0, bits: 8, val: 76 }, Code { op: 0, bits: 9, val: 249 },
        Code { op: 16, bits: 7, val: 3 }, Code { op: 0, bits: 8, val: 82 }, Code { op: 0, bits: 8, val: 18 }, Code { op: 21, bits: 8, val: 163 },
        Code { op: 19, bits: 7, val: 35 }, Code { op: 0, bits: 8, val: 114 }, Code { op: 0, bits: 8, val: 50 }, Code { op: 0, bits: 9, val: 197 },
        Code { op: 17, bits: 7, val: 11 }, Code { op: 0, bits: 8, val: 98 }, Code { op: 0, bits: 8, val: 34 }, Code { op: 0, bits: 9, val: 165 },
        Code { op: 0, bits: 8, val: 2 }, Code { op: 0, bits: 8, val: 130 }, Code { op: 0, bits: 8, val: 66 }, Code { op: 0, bits: 9, val: 229 },
        Code { op: 16, bits: 7, val: 7 }, Code { op: 0, bits: 8, val: 90 }, Code { op: 0, bits: 8, val: 26 }, Code { op: 0, bits: 9, val: 149 },
        Code { op: 20, bits: 7, val: 67 }, Code { op: 0, bits: 8, val: 122 }, Code { op: 0, bits: 8, val: 58 }, Code { op: 0, bits: 9, val: 213 },
        Code { op: 18, bits: 7, val: 19 }, Code { op: 0, bits: 8, val: 106 }, Code { op: 0, bits: 8, val: 42 }, Code { op: 0, bits: 9, val: 181 },
        Code { op: 0, bits: 8, val: 10 }, Code { op: 0, bits: 8, val: 138 }, Code { op: 0, bits: 8, val: 74 }, Code { op: 0, bits: 9, val: 245 },
        Code { op: 16, bits: 7, val: 5 }, Code { op: 0, bits: 8, val: 86 }, Code { op: 0, bits: 8, val: 22 }, Code { op: 64, bits: 8, val: 0 },
        Code { op: 19, bits: 7, val: 51 }, Code { op: 0, bits: 8, val: 118 }, Code { op: 0, bits: 8, val: 54 }, Code { op: 0, bits: 9, val: 205 },
        Code { op: 17, bits: 7, val: 15 }, Code { op: 0, bits: 8, val: 102 }, Code { op: 0, bits: 8, val: 38 }, Code { op: 0, bits: 9, val: 173 },
        Code { op: 0, bits: 8, val: 6 }, Code { op: 0, bits: 8, val: 134 }, Code { op: 0, bits: 8, val: 70 }, Code { op: 0, bits: 9, val: 237 },
        Code { op: 16, bits: 7, val: 9 }, Code { op: 0, bits: 8, val: 94 }, Code { op: 0, bits: 8, val: 30 }, Code { op: 0, bits: 9, val: 157 },
        Code { op: 20, bits: 7, val: 99 }, Code { op: 0, bits: 8, val: 126 }, Code { op: 0, bits: 8, val: 62 }, Code { op: 0, bits: 9, val: 221 },
        Code { op: 18, bits: 7, val: 27 }, Code { op: 0, bits: 8, val: 110 }, Code { op: 0, bits: 8, val: 46 }, Code { op: 0, bits: 9, val: 189 },
        Code { op: 0, bits: 8, val: 14 }, Code { op: 0, bits: 8, val: 142 }, Code { op: 0, bits: 8, val: 78 }, Code { op: 0, bits: 9, val: 253 },
        Code { op: 96, bits: 7, val: 0 }, Code { op: 0, bits: 8, val: 81 }, Code { op: 0, bits: 8, val: 17 }, Code { op: 21, bits: 8, val: 131 },
        Code { op: 18, bits: 7, val: 31 }, Code { op: 0, bits: 8, val: 113 }, Code { op: 0, bits: 8, val: 49 }, Code { op: 0, bits: 9, val: 195 },
        Code { op: 16, bits: 7, val: 10 }, Code { op: 0, bits: 8, val: 97 }, Code { op: 0, bits: 8, val: 33 }, Code { op: 0, bits: 9, val: 163 },
        Code { op: 0, bits: 8, val: 1 }, Code { op: 0, bits: 8, val: 129 }, Code { op: 0, bits: 8, val: 65 }, Code { op: 0, bits: 9, val: 227 },
        Code { op: 16, bits: 7, val: 6 }, Code { op: 0, bits: 8, val: 89 }, Code { op: 0, bits: 8, val: 25 }, Code { op: 0, bits: 9, val: 147 },
        Code { op: 19, bits: 7, val: 59 }, Code { op: 0, bits: 8, val: 121 }, Code { op: 0, bits: 8, val: 57 }, Code { op: 0, bits: 9, val: 211 },
        Code { op: 17, bits: 7, val: 17 }, Code { op: 0, bits: 8, val: 105 }, Code { op: 0, bits: 8, val: 41 }, Code { op: 0, bits: 9, val: 179 },
        Code { op: 0, bits: 8, val: 9 }, Code { op: 0, bits: 8, val: 137 }, Code { op: 0, bits: 8, val: 73 }, Code { op: 0, bits: 9, val: 243 },
        Code { op: 16, bits: 7, val: 4 }, Code { op: 0, bits: 8, val: 85 }, Code { op: 0, bits: 8, val: 21 }, Code { op: 16, bits: 8, val: 258 },
        Code { op: 19, bits: 7, val: 43 }, Code { op: 0, bits: 8, val: 117 }, Code { op: 0, bits: 8, val: 53 }, Code { op: 0, bits: 9, val: 203 },
        Code { op: 17, bits: 7, val: 13 }, Code { op: 0, bits: 8, val: 101 }, Code { op: 0, bits: 8, val: 37 }, Code { op: 0, bits: 9, val: 171 },
        Code { op: 0, bits: 8, val: 5 }, Code { op: 0, bits: 8, val: 133 }, Code { op: 0, bits: 8, val: 69 }, Code { op: 0, bits: 9, val: 235 },
        Code { op: 16, bits: 7, val: 8 }, Code { op: 0, bits: 8, val: 93 }, Code { op: 0, bits: 8, val: 29 }, Code { op: 0, bits: 9, val: 155 },
        Code { op: 20, bits: 7, val: 83 }, Code { op: 0, bits: 8, val: 125 }, Code { op: 0, bits: 8, val: 61 }, Code { op: 0, bits: 9, val: 219 },
        Code { op: 18, bits: 7, val: 23 }, Code { op: 0, bits: 8, val: 109 }, Code { op: 0, bits: 8, val: 45 }, Code { op: 0, bits: 9, val: 187 },
        Code { op: 0, bits: 8, val: 13 }, Code { op: 0, bits: 8, val: 141 }, Code { op: 0, bits: 8, val: 77 }, Code { op: 0, bits: 9, val: 251 },
        Code { op: 16, bits: 7, val: 3 }, Code { op: 0, bits: 8, val: 83 }, Code { op: 0, bits: 8, val: 19 }, Code { op: 21, bits: 8, val: 195 },
        Code { op: 19, bits: 7, val: 35 }, Code { op: 0, bits: 8, val: 115 }, Code { op: 0, bits: 8, val: 51 }, Code { op: 0, bits: 9, val: 199 },
        Code { op: 17, bits: 7, val: 11 }, Code { op: 0, bits: 8, val: 99 }, Code { op: 0, bits: 8, val: 35 }, Code { op: 0, bits: 9, val: 167 },
        Code { op: 0, bits: 8, val: 3 }, Code { op: 0, bits: 8, val: 131 }, Code { op: 0, bits: 8, val: 67 }, Code { op: 0, bits: 9, val: 231 },
        Code { op: 16, bits: 7, val: 7 }, Code { op: 0, bits: 8, val: 91 }, Code { op: 0, bits: 8, val: 27 }, Code { op: 0, bits: 9, val: 151 },
        Code { op: 20, bits: 7, val: 67 }, Code { op: 0, bits: 8, val: 123 }, Code { op: 0, bits: 8, val: 59 }, Code { op: 0, bits: 9, val: 215 },
        Code { op: 18, bits: 7, val: 19 }, Code { op: 0, bits: 8, val: 107 }, Code { op: 0, bits: 8, val: 43 }, Code { op: 0, bits: 9, val: 183 },
        Code { op: 0, bits: 8, val: 11 }, Code { op: 0, bits: 8, val: 139 }, Code { op: 0, bits: 8, val: 75 }, Code { op: 0, bits: 9, val: 247 },
        Code { op: 16, bits: 7, val: 5 }, Code { op: 0, bits: 8, val: 87 }, Code { op: 0, bits: 8, val: 23 }, Code { op: 64, bits: 8, val: 0 },
        Code { op: 19, bits: 7, val: 51 }, Code { op: 0, bits: 8, val: 119 }, Code { op: 0, bits: 8, val: 55 }, Code { op: 0, bits: 9, val: 207 },
        Code { op: 17, bits: 7, val: 15 }, Code { op: 0, bits: 8, val: 103 }, Code { op: 0, bits: 8, val: 39 }, Code { op: 0, bits: 9, val: 175 },
        Code { op: 0, bits: 8, val: 7 }, Code { op: 0, bits: 8, val: 135 }, Code { op: 0, bits: 8, val: 71 }, Code { op: 0, bits: 9, val: 239 },
        Code { op: 16, bits: 7, val: 9 }, Code { op: 0, bits: 8, val: 95 }, Code { op: 0, bits: 8, val: 31 }, Code { op: 0, bits: 9, val: 159 },
        Code { op: 20, bits: 7, val: 99 }, Code { op: 0, bits: 8, val: 127 }, Code { op: 0, bits: 8, val: 63 }, Code { op: 0, bits: 9, val: 223 },
        Code { op: 18, bits: 7, val: 27 }, Code { op: 0, bits: 8, val: 111 }, Code { op: 0, bits: 8, val: 47 }, Code { op: 0, bits: 9, val: 191 },
        Code { op: 0, bits: 8, val: 15 }, Code { op: 0, bits: 8, val: 143 }, Code { op: 0, bits: 8, val: 79 }, Code { op: 0, bits: 9, val: 255 },
    ];
    #[export_name = "distfix.0"]
    static DISTFIX: [Code; 32] = [
        Code { op: 16, bits: 5, val: 1 }, Code { op: 23, bits: 5, val: 257 }, Code { op: 19, bits: 5, val: 17 }, Code { op: 27, bits: 5, val: 4097 },
        Code { op: 17, bits: 5, val: 5 }, Code { op: 25, bits: 5, val: 1025 }, Code { op: 21, bits: 5, val: 65 }, Code { op: 29, bits: 5, val: 16385 },
        Code { op: 16, bits: 5, val: 3 }, Code { op: 24, bits: 5, val: 513 }, Code { op: 20, bits: 5, val: 33 }, Code { op: 28, bits: 5, val: 8193 },
        Code { op: 18, bits: 5, val: 9 }, Code { op: 26, bits: 5, val: 2049 }, Code { op: 22, bits: 5, val: 129 }, Code { op: 64, bits: 5, val: 0 },
        Code { op: 16, bits: 5, val: 2 }, Code { op: 23, bits: 5, val: 385 }, Code { op: 19, bits: 5, val: 25 }, Code { op: 27, bits: 5, val: 6145 },
        Code { op: 17, bits: 5, val: 7 }, Code { op: 25, bits: 5, val: 1537 }, Code { op: 21, bits: 5, val: 97 }, Code { op: 29, bits: 5, val: 24577 },
        Code { op: 16, bits: 5, val: 4 }, Code { op: 24, bits: 5, val: 769 }, Code { op: 20, bits: 5, val: 49 }, Code { op: 28, bits: 5, val: 12289 },
        Code { op: 18, bits: 5, val: 13 }, Code { op: 26, bits: 5, val: 3073 }, Code { op: 22, bits: 5, val: 193 }, Code { op: 64, bits: 5, val: 0 },
    ];
    unsafe {
        (*state).lencode = LENFIX.as_ptr();
        (*state).lenbits = 9;
        (*state).distcode = DISTFIX.as_ptr();
        (*state).distbits = 5;
    }
}

/// Exact upstream `zlib_updatewindow` semantics.
///
/// # Safety
///
/// Caller must uphold the upstream contract: `strm` valid with a live state
/// and window.
#[inline(never)]
#[no_mangle]
unsafe fn zlib_updatewindow(strm: *mut ZStream, out: u32) {
    unsafe {
        let state: *mut InflateState = (*strm).state as *mut InflateState;
        let mut copy: u32;
        let mut dist: u32;

        /* copy state->wsize or less output bytes into the circular window */
        copy = (out as u64).wrapping_sub((*strm).avail_out) as u32;
        if copy >= (*state).wsize {
            core::ptr::copy_nonoverlapping(
                (*strm).next_out.sub((*state).wsize as usize) as *const u8,
                (*state).window,
                (*state).wsize as usize,
            );
            (*state).write = 0;
            (*state).whave = (*state).wsize;
        } else {
            dist = (*state).wsize.wrapping_sub((*state).write);
            if dist > copy {
                dist = copy;
            }
            core::ptr::copy_nonoverlapping(
                (*strm).next_out.sub(copy as usize) as *const u8,
                (*state).window.add((*state).write as usize),
                dist as usize,
            );
            copy = copy.wrapping_sub(dist);
            if copy != 0 {
                core::ptr::copy_nonoverlapping(
                    (*strm).next_out.sub(copy as usize) as *const u8,
                    (*state).window,
                    copy as usize,
                );
                (*state).write = copy;
                (*state).whave = (*state).wsize;
            } else {
                (*state).write = (*state).write.wrapping_add(dist);
                if (*state).write == (*state).wsize {
                    (*state).write = 0;
                }
                if (*state).whave < (*state).wsize {
                    (*state).whave = (*state).whave.wrapping_add(dist);
                }
            }
        }
    }
}

/// Exact upstream `zlib_inflateSyncPacket` semantics.
///
/// # Safety
///
/// `strm` valid or null.
unsafe fn zlib_inflate_sync_packet(strm: *mut ZStream) -> i32 {
    unsafe {
        if strm.is_null() || (*strm).state.is_null() {
            return Z_STREAM_ERROR;
        }
        let state: *mut InflateState = (*strm).state as *mut InflateState;

        if (*state).mode == STORED && (*state).bits == 0 {
            (*state).mode = TYPE;
            return Z_OK;
        }
        Z_DATA_ERROR
    }
}

static MSG_INCORRECT_HEADER_CHECK: &[u8; 23] = b"incorrect header check\0";
static MSG_UNKNOWN_COMPRESSION: &[u8; 27] = b"unknown compression method\0";
static MSG_INVALID_WINDOW_SIZE: &[u8; 20] = b"invalid window size\0";
static MSG_INVALID_BLOCK_TYPE: &[u8; 19] = b"invalid block type\0";
static MSG_INVALID_STORED_LENGTHS: &[u8; 29] = b"invalid stored block lengths\0";
static MSG_TOO_MANY_SYMBOLS: &[u8; 36] = b"too many length or distance symbols\0";
static MSG_INVALID_CODE_LENGTHS: &[u8; 25] = b"invalid code lengths set\0";
static MSG_INVALID_BIT_LENGTH_REPEAT: &[u8; 26] = b"invalid bit length repeat\0";
static MSG_INVALID_LITERAL_LENGTHS_SET: &[u8; 28] = b"invalid literal/lengths set\0";
static MSG_INVALID_DISTANCES_SET: &[u8; 22] = b"invalid distances set\0";
static MSG_INVALID_LITERAL_LENGTH_CODE: &[u8; 28] = b"invalid literal/length code\0";
static MSG_INVALID_DISTANCE_CODE: &[u8; 22] = b"invalid distance code\0";
static MSG_INVALID_DISTANCE_TOO_FAR: &[u8; 30] = b"invalid distance too far back\0";
static MSG_INCORRECT_DATA_CHECK: &[u8; 21] = b"incorrect data check\0";

/// Exact upstream `zlib_inflate` semantics.
///
/// # Safety
///
/// Caller must uphold the upstream contract of `inflate()`: `strm` valid with
/// a live state; input/output buffer pointers valid for their avail counts.
#[allow(unused_assignments)]
#[no_mangle]
pub unsafe extern "C" fn zlib_inflate(strm: *mut ZStream, flush: i32) -> i32 {
    unsafe {
        #[export_name = "order.2"]
    static ORDER: [u16; 19] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];

        let state: *mut InflateState;
        let mut next: *const u8; /* next input */
        let mut put: *mut u8; /* next output */
        let mut have: u32;
        let mut left: u32; /* available input and output */
        let mut hold: u64; /* bit buffer */
        let mut bits: u32; /* bits in bit buffer */
        let mut in_: u32;
        let mut out: u32; /* save starting available input and output */
        let mut copy: u32; /* number of stored or match bytes to copy */
        let mut from: *mut u8; /* where to copy match bytes from */
        let mut this: Code; /* current decoding table entry */
        let mut last: Code; /* parent table entry */
        let mut len: u32; /* length to copy for repeats, bits to drop */
        let mut ret: i32; /* return code */

        /* Do not check for strm->next_out == NULL here as ppc zImage
           inflates to strm->next_out = 0 */

        if strm.is_null()
            || (*strm).state.is_null()
            || ((*strm).next_in.is_null() && (*strm).avail_in != 0)
        {
            return Z_STREAM_ERROR;
        }

        state = (*strm).state as *mut InflateState;

        if (*state).mode == TYPE {
            (*state).mode = TYPEDO; /* skip check */
        }
        /* LOAD() */
        put = (*strm).next_out;
        left = (*strm).avail_out as u32;
        next = (*strm).next_in;
        have = (*strm).avail_in as u32;
        hold = (*state).hold;
        bits = (*state).bits;

        in_ = have;
        out = left;
        ret = Z_OK;

        'inf_leave: {
            loop {
                match (*state).mode {
                    HEAD => {
                        if (*state).wrap == 0 {
                            (*state).mode = TYPEDO;
                            continue;
                        }
                        /* NEEDBITS(16) */
                        while bits < 16 {
                            if have == 0 {
                                break 'inf_leave;
                            }
                            have = have.wrapping_sub(1);
                            hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                            next = next.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        if (((hold as u32 & 0xff).wrapping_shl(8) as u64)
                            .wrapping_add(hold.wrapping_shr(8)))
                            % 31
                            != 0
                        {
                            (*strm).msg =
                                MSG_INCORRECT_HEADER_CHECK.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        if (hold as u32 & 0xf) != Z_DEFLATED {
                            (*strm).msg =
                                MSG_UNKNOWN_COMPRESSION.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        /* DROPBITS(4) */
                        hold = hold.wrapping_shr(4);
                        bits = bits.wrapping_sub(4);
                        len = (hold as u32 & 0xf).wrapping_add(8);
                        if len > (*state).wbits {
                            (*strm).msg =
                                MSG_INVALID_WINDOW_SIZE.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).dmax = 1u32.wrapping_shl(len);
                        (*strm).adler = zlib_adler32(0, core::ptr::null(), 0);
                        (*state).check = (*strm).adler;
                        (*state).mode = if hold & 0x200 != 0 { DICTID } else { TYPE };
                        /* INITBITS */
                        hold = 0;
                        bits = 0;
                    }
                    DICTID => {
                        /* NEEDBITS(32) */
                        while bits < 32 {
                            if have == 0 {
                                break 'inf_leave;
                            }
                            have = have.wrapping_sub(1);
                            hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                            next = next.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        /* REVERSE(hold) */
                        (*strm).adler = ((hold.wrapping_shr(24) & 0xff)
                            .wrapping_add(hold.wrapping_shr(8) & 0xff00))
                        .wrapping_add((hold & 0xff00).wrapping_shl(8))
                        .wrapping_add((hold & 0xff).wrapping_shl(24));
                        (*state).check = (*strm).adler;
                        hold = 0;
                        bits = 0;
                        (*state).mode = DICT;
                    }
                    DICT => {
                        if (*state).havedict == 0 {
                            /* RESTORE */
                            (*strm).next_out = put;
                            (*strm).avail_out = left as u64;
                            (*strm).next_in = next;
                            (*strm).avail_in = have as u64;
                            (*state).hold = hold;
                            (*state).bits = bits;
                            return Z_NEED_DICT;
                        }
                        (*strm).adler = zlib_adler32(0, core::ptr::null(), 0);
                        (*state).check = (*strm).adler;
                        (*state).mode = TYPE;
                    }
                    m if m == TYPE || m == TYPEDO => {
                        if m == TYPE && flush == Z_BLOCK {
                            break 'inf_leave;
                        }
                        /* INFLATE_TYPEDO_HOOK is a no-op */
                        if (*state).last != 0 {
                            /* BYTEBITS */
                            let drop = bits & 7;
                            hold = hold.wrapping_shr(drop);
                            bits = bits.wrapping_sub(drop);
                            (*state).mode = CHECK;
                            continue;
                        }
                        /* NEEDBITS(3) */
                        while bits < 3 {
                            if have == 0 {
                                break 'inf_leave;
                            }
                            have = have.wrapping_sub(1);
                            hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                            next = next.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        (*state).last = ((hold as u32) & 1) as i32;
                        /* DROPBITS(1) */
                        hold = hold.wrapping_shr(1);
                        bits = bits.wrapping_sub(1);
                        match hold as u32 & 3 {
                            0 => {
                                /* stored block */
                                (*state).mode = STORED;
                            }
                            1 => {
                                /* fixed block */
                                zlib_fixedtables(state);
                                (*state).mode = LEN; /* decode codes */
                            }
                            2 => {
                                /* dynamic block */
                                (*state).mode = TABLE;
                            }
                            _ => {
                                (*strm).msg =
                                    MSG_INVALID_BLOCK_TYPE.as_ptr() as *mut core::ffi::c_char;
                                (*state).mode = BAD;
                            }
                        }
                        /* DROPBITS(2) */
                        hold = hold.wrapping_shr(2);
                        bits = bits.wrapping_sub(2);
                    }
                    STORED => {
                        /* BYTEBITS */
                        let drop = bits & 7;
                        hold = hold.wrapping_shr(drop);
                        bits = bits.wrapping_sub(drop);
                        /* NEEDBITS(32) */
                        while bits < 32 {
                            if have == 0 {
                                break 'inf_leave;
                            }
                            have = have.wrapping_sub(1);
                            hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                            next = next.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        if (hold & 0xffff) != (hold.wrapping_shr(16) ^ 0xffff) {
                            (*strm).msg =
                                MSG_INVALID_STORED_LENGTHS.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).length = (hold as u32) & 0xffff;
                        hold = 0;
                        bits = 0;
                        (*state).mode = COPY;
                    }
                    COPY => {
                        copy = (*state).length;
                        if copy != 0 {
                            if copy > have {
                                copy = have;
                            }
                            if copy > left {
                                copy = left;
                            }
                            if copy == 0 {
                                break 'inf_leave;
                            }
                            core::ptr::copy_nonoverlapping(next, put, copy as usize);
                            have = have.wrapping_sub(copy);
                            next = next.add(copy as usize);
                            left = left.wrapping_sub(copy);
                            put = put.add(copy as usize);
                            (*state).length = (*state).length.wrapping_sub(copy);
                            continue;
                        }
                        (*state).mode = TYPE;
                    }
                    TABLE => {
                        /* NEEDBITS(14) */
                        while bits < 14 {
                            if have == 0 {
                                break 'inf_leave;
                            }
                            have = have.wrapping_sub(1);
                            hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                            next = next.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        (*state).nlen = (hold as u32 & 0x1f).wrapping_add(257);
                        hold = hold.wrapping_shr(5);
                        bits = bits.wrapping_sub(5);
                        (*state).ndist = (hold as u32 & 0x1f).wrapping_add(1);
                        hold = hold.wrapping_shr(5);
                        bits = bits.wrapping_sub(5);
                        (*state).ncode = (hold as u32 & 0xf).wrapping_add(4);
                        hold = hold.wrapping_shr(4);
                        bits = bits.wrapping_sub(4);
                        /* PKZIP_BUG_WORKAROUND undefined: check present */
                        if (*state).nlen > 286 || (*state).ndist > 30 {
                            (*strm).msg =
                                MSG_TOO_MANY_SYMBOLS.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).have = 0;
                        (*state).mode = LENLENS;
                    }
                    LENLENS => {
                        while (*state).have < (*state).ncode {
                            /* NEEDBITS(3) */
                            while bits < 3 {
                                if have == 0 {
                                    break 'inf_leave;
                                }
                                have = have.wrapping_sub(1);
                                hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                next = next.add(1);
                                bits = bits.wrapping_add(8);
                            }
                            let idx =
                                *ORDER.as_ptr().add((*state).have as usize) as usize;
                            *(*state).lens.as_mut_ptr().add(idx) = (hold as u32 & 7) as u16;
                            (*state).have = (*state).have.wrapping_add(1);
                            hold = hold.wrapping_shr(3);
                            bits = bits.wrapping_sub(3);
                        }
                        while (*state).have < 19 {
                            let idx =
                                *ORDER.as_ptr().add((*state).have as usize) as usize;
                            *(*state).lens.as_mut_ptr().add(idx) = 0;
                            (*state).have = (*state).have.wrapping_add(1);
                        }
                        (*state).next = (*state).codes.as_mut_ptr();
                        (*state).lencode = (*state).next;
                        (*state).lenbits = 7;
                        ret = zlib_inflate_table(
                            CODES,
                            (*state).lens.as_mut_ptr(),
                            19,
                            &mut (*state).next,
                            &mut (*state).lenbits,
                            (*state).work.as_mut_ptr(),
                        );
                        if ret != 0 {
                            (*strm).msg =
                                MSG_INVALID_CODE_LENGTHS.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).have = 0;
                        (*state).mode = CODELENS;
                    }
                    CODELENS => {
                        while (*state).have < (*state).nlen.wrapping_add((*state).ndist) {
                            loop {
                                this = *(*state).lencode.add(
                                    ((hold as u32) & (1u32.wrapping_shl((*state).lenbits)).wrapping_sub(1))
                                        as usize,
                                );
                                if (this.bits as u32) <= bits {
                                    break;
                                }
                                /* PULLBYTE */
                                if have == 0 {
                                    break 'inf_leave;
                                }
                                have = have.wrapping_sub(1);
                                hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                next = next.add(1);
                                bits = bits.wrapping_add(8);
                            }
                            if this.val < 16 {
                                /* NEEDBITS(this.bits) */
                                while bits < this.bits as u32 {
                                    if have == 0 {
                                        break 'inf_leave;
                                    }
                                    have = have.wrapping_sub(1);
                                    hold =
                                        hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                    next = next.add(1);
                                    bits = bits.wrapping_add(8);
                                }
                                /* DROPBITS(this.bits) */
                                hold = hold.wrapping_shr(this.bits as u32);
                                bits = bits.wrapping_sub(this.bits as u32);
                                *(*state)
                                    .lens
                                    .as_mut_ptr()
                                    .add((*state).have as usize) = this.val;
                                (*state).have = (*state).have.wrapping_add(1);
                            } else {
                                if this.val == 16 {
                                    /* NEEDBITS(this.bits + 2) */
                                    while bits < (this.bits as u32).wrapping_add(2) {
                                        if have == 0 {
                                            break 'inf_leave;
                                        }
                                        have = have.wrapping_sub(1);
                                        hold = hold
                                            .wrapping_add((*next as u64).wrapping_shl(bits));
                                        next = next.add(1);
                                        bits = bits.wrapping_add(8);
                                    }
                                    hold = hold.wrapping_shr(this.bits as u32);
                                    bits = bits.wrapping_sub(this.bits as u32);
                                    if (*state).have == 0 {
                                        (*strm).msg = MSG_INVALID_BIT_LENGTH_REPEAT.as_ptr()
                                            as *mut core::ffi::c_char;
                                        (*state).mode = BAD;
                                        break;
                                    }
                                    len = *(*state)
                                        .lens
                                        .as_ptr()
                                        .add(((*state).have).wrapping_sub(1) as usize)
                                        as u32;
                                    copy = 3u32.wrapping_add((hold as u32) & 3);
                                    hold = hold.wrapping_shr(2);
                                    bits = bits.wrapping_sub(2);
                                } else if this.val == 17 {
                                    /* NEEDBITS(this.bits + 3) */
                                    while bits < (this.bits as u32).wrapping_add(3) {
                                        if have == 0 {
                                            break 'inf_leave;
                                        }
                                        have = have.wrapping_sub(1);
                                        hold = hold
                                            .wrapping_add((*next as u64).wrapping_shl(bits));
                                        next = next.add(1);
                                        bits = bits.wrapping_add(8);
                                    }
                                    hold = hold.wrapping_shr(this.bits as u32);
                                    bits = bits.wrapping_sub(this.bits as u32);
                                    len = 0;
                                    copy = 3u32.wrapping_add((hold as u32) & 7);
                                    hold = hold.wrapping_shr(3);
                                    bits = bits.wrapping_sub(3);
                                } else {
                                    /* NEEDBITS(this.bits + 7) */
                                    while bits < (this.bits as u32).wrapping_add(7) {
                                        if have == 0 {
                                            break 'inf_leave;
                                        }
                                        have = have.wrapping_sub(1);
                                        hold = hold
                                            .wrapping_add((*next as u64).wrapping_shl(bits));
                                        next = next.add(1);
                                        bits = bits.wrapping_add(8);
                                    }
                                    hold = hold.wrapping_shr(this.bits as u32);
                                    bits = bits.wrapping_sub(this.bits as u32);
                                    len = 0;
                                    copy = 11u32.wrapping_add((hold as u32) & 0x7f);
                                    hold = hold.wrapping_shr(7);
                                    bits = bits.wrapping_sub(7);
                                }
                                if (*state).have.wrapping_add(copy)
                                    > (*state).nlen.wrapping_add((*state).ndist)
                                {
                                    (*strm).msg = MSG_INVALID_BIT_LENGTH_REPEAT.as_ptr()
                                        as *mut core::ffi::c_char;
                                    (*state).mode = BAD;
                                    break;
                                }
                                /* while (copy--) lens[have++] = len */
                                loop {
                                    let c = copy;
                                    copy = copy.wrapping_sub(1);
                                    if c == 0 {
                                        break;
                                    }
                                    *(*state)
                                        .lens
                                        .as_mut_ptr()
                                        .add((*state).have as usize) = len as u16;
                                    (*state).have = (*state).have.wrapping_add(1);
                                }
                            }
                        }

                        /* handle error breaks in while */
                        if (*state).mode == BAD {
                            continue;
                        }

                        /* build code tables */
                        (*state).next = (*state).codes.as_mut_ptr();
                        (*state).lencode = (*state).next;
                        (*state).lenbits = 9;
                        ret = zlib_inflate_table(
                            LENS,
                            (*state).lens.as_mut_ptr(),
                            (*state).nlen,
                            &mut (*state).next,
                            &mut (*state).lenbits,
                            (*state).work.as_mut_ptr(),
                        );
                        if ret != 0 {
                            (*strm).msg = MSG_INVALID_LITERAL_LENGTHS_SET.as_ptr()
                                as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).distcode = (*state).next;
                        (*state).distbits = 6;
                        ret = zlib_inflate_table(
                            DISTS,
                            (*state).lens.as_mut_ptr().add((*state).nlen as usize),
                            (*state).ndist,
                            &mut (*state).next,
                            &mut (*state).distbits,
                            (*state).work.as_mut_ptr(),
                        );
                        if ret != 0 {
                            (*strm).msg =
                                MSG_INVALID_DISTANCES_SET.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).mode = LEN;
                    }
                    LEN => {
                        if have >= 6 && left >= 258 {
                            /* RESTORE */
                            (*strm).next_out = put;
                            (*strm).avail_out = left as u64;
                            (*strm).next_in = next;
                            (*strm).avail_in = have as u64;
                            (*state).hold = hold;
                            (*state).bits = bits;
                            inflate_fast(strm, out);
                            /* LOAD */
                            put = (*strm).next_out;
                            left = (*strm).avail_out as u32;
                            next = (*strm).next_in;
                            have = (*strm).avail_in as u32;
                            hold = (*state).hold;
                            bits = (*state).bits;
                            continue;
                        }
                        loop {
                            this = *(*state).lencode.add(
                                ((hold as u32) & (1u32.wrapping_shl((*state).lenbits)).wrapping_sub(1))
                                    as usize,
                            );
                            if (this.bits as u32) <= bits {
                                break;
                            }
                            if have == 0 {
                                break 'inf_leave;
                            }
                            have = have.wrapping_sub(1);
                            hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                            next = next.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        if this.op != 0 && (this.op & 0xf0) == 0 {
                            last = this;
                            loop {
                                let nbits =
                                    (last.bits as u32).wrapping_add(last.op as u32);
                                this = *(*state).lencode.add(
                                    ((last.val as u32).wrapping_add(
                                        ((hold as u32)
                                            & (1u32.wrapping_shl(nbits)).wrapping_sub(1))
                                            .wrapping_shr(last.bits as u32),
                                    )) as usize,
                                );
                                if ((last.bits as u32).wrapping_add(this.bits as u32)) <= bits
                                {
                                    break;
                                }
                                if have == 0 {
                                    break 'inf_leave;
                                }
                                have = have.wrapping_sub(1);
                                hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                next = next.add(1);
                                bits = bits.wrapping_add(8);
                            }
                            /* DROPBITS(last.bits) */
                            hold = hold.wrapping_shr(last.bits as u32);
                            bits = bits.wrapping_sub(last.bits as u32);
                        }
                        /* DROPBITS(this.bits) */
                        hold = hold.wrapping_shr(this.bits as u32);
                        bits = bits.wrapping_sub(this.bits as u32);
                        (*state).length = this.val as u32;
                        if this.op == 0 {
                            (*state).mode = LIT;
                            continue;
                        }
                        if this.op & 32 != 0 {
                            (*state).mode = TYPE;
                            continue;
                        }
                        if this.op & 64 != 0 {
                            (*strm).msg = MSG_INVALID_LITERAL_LENGTH_CODE.as_ptr()
                                as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).extra = (this.op as u32) & 15;
                        (*state).mode = LENEXT;
                    }
                    LENEXT => {
                        if (*state).extra != 0 {
                            /* NEEDBITS(state->extra) */
                            while bits < (*state).extra {
                                if have == 0 {
                                    break 'inf_leave;
                                }
                                have = have.wrapping_sub(1);
                                hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                next = next.add(1);
                                bits = bits.wrapping_add(8);
                            }
                            (*state).length = (*state).length.wrapping_add(
                                (hold as u32)
                                    & (1u32.wrapping_shl((*state).extra)).wrapping_sub(1),
                            );
                            hold = hold.wrapping_shr((*state).extra);
                            bits = bits.wrapping_sub((*state).extra);
                        }
                        (*state).mode = DIST;
                    }
                    DIST => {
                        loop {
                            this = *(*state).distcode.add(
                                ((hold as u32)
                                    & (1u32.wrapping_shl((*state).distbits)).wrapping_sub(1))
                                    as usize,
                            );
                            if (this.bits as u32) <= bits {
                                break;
                            }
                            if have == 0 {
                                break 'inf_leave;
                            }
                            have = have.wrapping_sub(1);
                            hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                            next = next.add(1);
                            bits = bits.wrapping_add(8);
                        }
                        if (this.op & 0xf0) == 0 {
                            last = this;
                            loop {
                                let nbits =
                                    (last.bits as u32).wrapping_add(last.op as u32);
                                this = *(*state).distcode.add(
                                    ((last.val as u32).wrapping_add(
                                        ((hold as u32)
                                            & (1u32.wrapping_shl(nbits)).wrapping_sub(1))
                                            .wrapping_shr(last.bits as u32),
                                    )) as usize,
                                );
                                if ((last.bits as u32).wrapping_add(this.bits as u32)) <= bits
                                {
                                    break;
                                }
                                if have == 0 {
                                    break 'inf_leave;
                                }
                                have = have.wrapping_sub(1);
                                hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                next = next.add(1);
                                bits = bits.wrapping_add(8);
                            }
                            /* DROPBITS(last.bits) */
                            hold = hold.wrapping_shr(last.bits as u32);
                            bits = bits.wrapping_sub(last.bits as u32);
                        }
                        /* DROPBITS(this.bits) */
                        hold = hold.wrapping_shr(this.bits as u32);
                        bits = bits.wrapping_sub(this.bits as u32);
                        if this.op & 64 != 0 {
                            (*strm).msg =
                                MSG_INVALID_DISTANCE_CODE.as_ptr() as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).offset = this.val as u32;
                        (*state).extra = (this.op as u32) & 15;
                        (*state).mode = DISTEXT;
                    }
                    DISTEXT => {
                        if (*state).extra != 0 {
                            /* NEEDBITS(state->extra) */
                            while bits < (*state).extra {
                                if have == 0 {
                                    break 'inf_leave;
                                }
                                have = have.wrapping_sub(1);
                                hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                next = next.add(1);
                                bits = bits.wrapping_add(8);
                            }
                            (*state).offset = (*state).offset.wrapping_add(
                                (hold as u32)
                                    & (1u32.wrapping_shl((*state).extra)).wrapping_sub(1),
                            );
                            hold = hold.wrapping_shr((*state).extra);
                            bits = bits.wrapping_sub((*state).extra);
                        }
                        /* INFLATE_STRICT undefined: no dmax check */
                        if (*state).offset
                            > (*state).whave.wrapping_add(out).wrapping_sub(left)
                        {
                            (*strm).msg = MSG_INVALID_DISTANCE_TOO_FAR.as_ptr()
                                as *mut core::ffi::c_char;
                            (*state).mode = BAD;
                            continue;
                        }
                        (*state).mode = MATCH;
                    }
                    MATCH => {
                        if left == 0 {
                            break 'inf_leave;
                        }
                        copy = out.wrapping_sub(left);
                        if (*state).offset > copy {
                            /* copy from window */
                            copy = (*state).offset.wrapping_sub(copy);
                            if copy > (*state).write {
                                copy = copy.wrapping_sub((*state).write);
                                from = (*state)
                                    .window
                                    .add(((*state).wsize.wrapping_sub(copy)) as usize);
                            } else {
                                from = (*state)
                                    .window
                                    .add(((*state).write.wrapping_sub(copy)) as usize);
                            }
                            if copy > (*state).length {
                                copy = (*state).length;
                            }
                        } else {
                            /* copy from output */
                            from = put.sub((*state).offset as usize);
                            copy = (*state).length;
                        }
                        if copy > left {
                            copy = left;
                        }
                        left = left.wrapping_sub(copy);
                        (*state).length = (*state).length.wrapping_sub(copy);
                        loop {
                            *put = *from;
                            put = put.add(1);
                            from = from.add(1);
                            copy = copy.wrapping_sub(1);
                            if copy == 0 {
                                break;
                            }
                        }
                        if (*state).length == 0 {
                            (*state).mode = LEN;
                        }
                    }
                    LIT => {
                        if left == 0 {
                            break 'inf_leave;
                        }
                        *put = (*state).length as u8;
                        put = put.add(1);
                        left = left.wrapping_sub(1);
                        (*state).mode = LEN;
                    }
                    CHECK => {
                        if (*state).wrap != 0 {
                            /* NEEDBITS(32) */
                            while bits < 32 {
                                if have == 0 {
                                    break 'inf_leave;
                                }
                                have = have.wrapping_sub(1);
                                hold = hold.wrapping_add((*next as u64).wrapping_shl(bits));
                                next = next.add(1);
                                bits = bits.wrapping_add(8);
                            }
                            out = out.wrapping_sub(left);
                            (*strm).total_out = (*strm).total_out.wrapping_add(out as u64);
                            (*state).total = (*state).total.wrapping_add(out as u64);
                            if out != 0 {
                                (*strm).adler = zlib_adler32(
                                    (*state).check,
                                    put.sub(out as usize),
                                    out,
                                );
                                (*state).check = (*strm).adler;
                            }
                            out = left;
                            /* REVERSE(hold) != state->check */
                            let rev = ((hold.wrapping_shr(24) & 0xff)
                                .wrapping_add(hold.wrapping_shr(8) & 0xff00))
                            .wrapping_add((hold & 0xff00).wrapping_shl(8))
                            .wrapping_add((hold & 0xff).wrapping_shl(24));
                            if rev != (*state).check {
                                (*strm).msg = MSG_INCORRECT_DATA_CHECK.as_ptr()
                                    as *mut core::ffi::c_char;
                                (*state).mode = BAD;
                                continue;
                            }
                            hold = 0;
                            bits = 0;
                        }
                        (*state).mode = DONE;
                    }
                    DONE => {
                        ret = Z_STREAM_END;
                        break 'inf_leave;
                    }
                    BAD => {
                        ret = Z_DATA_ERROR;
                        break 'inf_leave;
                    }
                    MEM => {
                        return Z_MEM_ERROR;
                    }
                    _ => {
                        /* SYNC and default */
                        return Z_STREAM_ERROR;
                    }
                }
            }
        }

        /*
           Return from inflate(), updating the total counts and the check value.
         */
        /* inf_leave: */
        /* RESTORE */
        (*strm).next_out = put;
        (*strm).avail_out = left as u64;
        (*strm).next_in = next;
        (*strm).avail_in = have as u64;
        (*state).hold = hold;
        (*state).bits = bits;
        if (*state).wsize != 0
            || ((*state).mode < CHECK && (out as u64) != (*strm).avail_out)
        {
            zlib_updatewindow(strm, out);
        }

        in_ = ((in_ as u64).wrapping_sub((*strm).avail_in)) as u32;
        out = ((out as u64).wrapping_sub((*strm).avail_out)) as u32;
        (*strm).total_in = (*strm).total_in.wrapping_add(in_ as u64);
        (*strm).total_out = (*strm).total_out.wrapping_add(out as u64);
        (*state).total = (*state).total.wrapping_add(out as u64);
        if (*state).wrap != 0 && out != 0 {
            (*strm).adler = zlib_adler32(
                (*state).check,
                (*strm).next_out.sub(out as usize),
                out,
            );
            (*state).check = (*strm).adler;
        }

        (*strm).data_type = ((*state).bits)
            .wrapping_add(if (*state).last != 0 { 64 } else { 0 })
            .wrapping_add(if (*state).mode == TYPE { 128 } else { 0 })
            as i32;

        if flush == Z_PACKET_FLUSH
            && ret == Z_OK
            && (*strm).avail_out != 0
            && (*strm).avail_in == 0
        {
            return zlib_inflate_sync_packet(strm);
        }

        if ((in_ == 0 && out == 0) || flush == Z_FINISH) && ret == Z_OK {
            ret = Z_BUF_ERROR;
        }

        ret
    }
}

/// Exact upstream `zlib_inflateEnd` semantics.
///
/// # Safety
///
/// `strm` valid or null.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflateEnd(strm: *mut ZStream) -> i32 {
    unsafe {
        if strm.is_null() || (*strm).state.is_null() {
            return Z_STREAM_ERROR;
        }
        Z_OK
    }
}

/// Exact upstream `zlib_inflateIncomp` semantics.
///
/// # Safety
///
/// Caller must uphold the upstream contract: `z` valid with live state, and
/// output history caught up.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflateIncomp(z: *mut ZStream) -> i32 {
    unsafe {
        let state: *mut InflateState = (*z).state as *mut InflateState;
        let saved_no: *mut u8 = (*z).next_out;
        let saved_ao: u32 = (*z).avail_out as u32; /* uInt truncation */

        if (*state).mode != TYPE && (*state).mode != HEAD {
            return Z_DATA_ERROR;
        }

        /* Setup some variables to allow misuse of updateWindow */
        (*z).avail_out = 0;
        (*z).next_out = ((*z).next_in as *mut u8).add((*z).avail_in as usize);

        zlib_updatewindow(z, (*z).avail_in as u32);

        /* Restore saved variables */
        (*z).avail_out = saved_ao as u64;
        (*z).next_out = saved_no;

        (*z).adler = zlib_adler32((*state).check, (*z).next_in, (*z).avail_in as u32);
        (*state).check = (*z).adler;

        (*z).total_out = (*z).total_out.wrapping_add((*z).avail_in);
        (*z).total_in = (*z).total_in.wrapping_add((*z).avail_in);
        (*z).next_in = (*z).next_in.add((*z).avail_in as usize);
        (*state).total = (*state).total.wrapping_add((*z).avail_in);
        (*z).avail_in = 0;

        Z_OK
    }
}
