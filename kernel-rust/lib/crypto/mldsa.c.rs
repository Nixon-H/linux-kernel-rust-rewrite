// SPDX-License-Identifier: GPL-2.0-or-later
//! Support for verifying ML-DSA signatures.
//!
//! This is a Rust transcription of `lib/crypto/mldsa.c` for the kernel's
//! validated migration pipeline. It preserves the upstream generic software
//! control flow, integer width/signedness, endianness, error returns,
//! allocation failure behavior, sensitive-zeroization behavior, and exported
//! symbol names/types. The SHAKE/SHA-3 ABI layout is derived from the verified
//! in-tree Rust SHA-3 implementation, not assumed from an external implementation.
//!
//! Out of scope for this transcription: architecture-specific acceleration,
//! FIPS/module init behavior, non-x86 validation, and performance parity.
//! The generic software implementation itself is complete.


use core::ffi::{c_int, c_void};
use core::mem::size_of;
use core::ptr;

use kernel::bindings;
use kernel::prelude::*;

const EINVAL: c_int = -(bindings::EINVAL as c_int);
const EBADMSG: c_int = -(bindings::EBADMSG as c_int);
const EKEYREJECTED: c_int = -(bindings::EKEYREJECTED as c_int);
const ENOMEM: c_int = -(bindings::ENOMEM as c_int);

const Q: i32 = 8_380_417; /* The prime q = 2^23 - 2^13 + 1 */
const QINV_MOD_2_32: i32 = 58_728_449; /* Multiplicative inverse of q mod 2^32 */
const N: usize = 256; /* Number of components per ring element */
const D: i32 = 13; /* Number of bits dropped from the public key vector t */
const RHO_LEN: usize = 32; /* Length of the public random seed in bytes */
const MAX_W1_ENCODED_LEN: usize = 192; /* Max encoded length of one element of w'_1 */

const SHAKE128_BLOCK_SIZE: usize = 168;
const SHAKE256_BLOCK_SIZE: usize = 136;

/* Lengths of ML-DSA public keys and signatures in bytes. */
const MLDSA44_PUBLIC_KEY_SIZE: usize = 1312;
const MLDSA65_PUBLIC_KEY_SIZE: usize = 1952;
const MLDSA87_PUBLIC_KEY_SIZE: usize = 2592;
const MLDSA44_SIGNATURE_SIZE: usize = 2420;
const MLDSA65_SIGNATURE_SIZE: usize = 3309;
const MLDSA87_SIGNATURE_SIZE: usize = 4627;

/*
 * The zetas array in Montgomery form, i.e. with extra factor of 2^32.
 * Reference: FIPS 204 Section 7.5 "NTT and NTT^-1"
 * Generated as in the upstream C source.
 */
static ZETAS_TIMES_2_32: [i32; N] = [
    -4_186_625, 25_847, -2_608_894, -518_909, 237_124, -777_960, -876_248, 466_468, 1_826_347,
    2_353_451, -359_251, -2_091_905, 3_119_733, -2_884_855, 3_111_497, 2_680_103, 2_725_464,
    1_024_112, -1_079_900, 3_585_928, -549_488, -1_119_584, 2_619_752, -2_108_549, -2_118_186,
    -3_859_737, -1_399_561, -3_277_672, 1_757_237, -19_422, 4_010_497, 280_005, 2_706_023, 95_776,
    3_077_325, 3_530_437, -1_661_693, -3_592_148, -2_537_516, 3_915_439, -3_861_115, -3_043_716,
    3_574_422, -2_867_647, 3_539_968, -300_467, 2_348_700, -539_299, -1_699_267, -1_643_818,
    3_505_694, -3_821_735, 3_507_263, -2_140_649, -1_600_420, 3_699_596, 811_944, 531_354, 954_230,
    3_881_043, 3_900_724, -2_556_880, 2_071_892, -2_797_779, -3_930_395, -1_528_703, -3_677_745,
    -3_041_255, -1_452_451, 3_475_950, 2_176_455, -1_585_221, -1_257_611, 1_939_314, -4_083_598,
    -1_000_202, -3_190_144, -3_157_330, -3_632_928, 126_922, 3_412_210, -983_419, 2_147_896,
    2_715_295, -2_967_645, -3_693_493, -411_027, -2_477_047, -671_102, -1_228_525, -22_981,
    -1_308_169, -381_987, 1_349_076, 1_852_771, -1_430_430, -3_343_383, 264_944, 508_951, 3_097_992,
    44_288, -1_100_098, 904_516, 3_958_618, -3_724_342, -8_578, 1_653_064, -3_249_728, 2_389_356,
    -210_977, 759_969, -1_316_856, 189_548, -3_553_272, 3_159_746, -1_851_402, -2_409_325,
    -177_440, 1_315_589, 1_341_330, 1_285_669, -1_584_928, -812_732, -1_439_742, -3_019_102,
    -3_881_060, -3_628_969, 3_839_961, 2_091_667, 3_407_706, 2_316_500, 3_817_976, -3_342_478,
    2_244_091, -2_446_433, -3_562_462, 266_997, 2_434_439, -1_235_728, 3_513_181, -3_520_352,
    -3_759_364, -1_197_226, -3_193_378, 900_702, 1_859_098, 909_542, 819_034, 495_491, -1_613_174,
    -43_260, -522_500, -655_327, -3_122_442, 2_031_748, 3_207_046, -3_556_995, -525_098, -768_622,
    -3_595_838, 342_297, 286_988, -2_437_823, 4_108_315, 3_437_287, -3_342_277, 1_735_879, 203_044,
    2_842_341, 2_691_481, -2_590_150, 1_265_009, 4_055_324, 1_247_620, 2_486_353, 1_595_974,
    -3_767_016, 1_250_494, 2_635_921, -3_548_272, -2_994_039, 1_869_119, 1_903_435, -1_050_970,
    -1_333_058, 1_237_275, -3_318_210, -1_430_225, -451_100, 1_312_455, 3_306_115, -1_962_642,
    -1_279_661, 1_917_081, -2_546_312, -1_374_803, 1_500_165, 777_191, 2_235_880, 3_406_031,
    -542_412, -2_831_860, -1_671_176, -1_846_953, -2_584_293, -3_724_270, 594_136, -3_776_993,
    -2_013_608, 2_432_395, 2_454_455, -164_721, 1_957_272, 3_369_112, 185_531, -1_207_385,
    -3_183_426, 162_844, 1_616_392, 3_014_001, 810_149, 1_652_634, -3_694_233, -1_799_107,
    -3_038_916, 3_523_897, 3_866_901, 269_760, 2_213_111, -975_884, 1_717_735, 472_078, -426_683,
    1_723_600, -1_803_090, 1_910_376, -1_667_432, -1_104_333, -260_646, -3_833_893, -2_939_036,
    -2_235_985, -420_899, -2_286_327, 183_443, -976_891, 1_612_842, -3_545_687, -554_416,
    3_919_660, -48_306, -1_362_209, 3_937_738, 1_400_424, -846_154, 1_976_782,
];

/// Identifier for an ML-DSA parameter set.
#[repr(C)]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MldsaAlg {
    /// ML-DSA-44.
    Mldsa44 = 0,
    /// ML-DSA-65.
    Mldsa65 = 1,
    /// ML-DSA-87.
    Mldsa87 = 2,
}

/* Reference: FIPS 204 Section 4 "Parameter Sets" */
#[derive(Copy, Clone)]
struct MldsaParameterSet {
    k: u8,         /* num rows in the matrix A */
    l: u8,         /* num columns in the matrix A */
    ctilde_len: u8, /* length of commitment hash ctilde in bytes; lambda/4 */
    omega: u8,     /* max num of 1's in the hint vector h */
    tau: u8,       /* num of +-1's in challenge c */
    beta: u8,      /* tau times eta */
    pk_len: u16,   /* length of public keys in bytes */
    sig_len: u16,  /* length of signatures in bytes */
    gamma1: i32,   /* coefficient range of y */
}

static MLDSA_PARAMETER_SETS: [MldsaParameterSet; 3] = [
    MldsaParameterSet {
        k: 4,
        l: 4,
        ctilde_len: 32,
        omega: 80,
        tau: 39,
        beta: 78,
        pk_len: MLDSA44_PUBLIC_KEY_SIZE as u16,
        sig_len: MLDSA44_SIGNATURE_SIZE as u16,
        gamma1: 1 << 17,
    },
    MldsaParameterSet {
        k: 6,
        l: 5,
        ctilde_len: 48,
        omega: 55,
        tau: 49,
        beta: 196,
        pk_len: MLDSA65_PUBLIC_KEY_SIZE as u16,
        sig_len: MLDSA65_SIGNATURE_SIZE as u16,
        gamma1: 1 << 19,
    },
    MldsaParameterSet {
        k: 8,
        l: 7,
        ctilde_len: 64,
        omega: 75,
        tau: 60,
        beta: 120,
        pk_len: MLDSA87_PUBLIC_KEY_SIZE as u16,
        sig_len: MLDSA87_SIGNATURE_SIZE as u16,
        gamma1: 1 << 19,
    },
];

/*
 * An element of the ring R_q (normal form) or the ring T_q (NTT form).  It
 * consists of N integers mod q: either the polynomial coefficients of the R_q
 * element or the components of the T_q element.  In either case, whether they
 * are fully reduced to [0, q - 1] varies in the different parts of the code.
 */
#[repr(C)]
#[derive(Copy, Clone)]
struct MldsaRingElem {
    x: [i32; N],
}

impl MldsaRingElem {
    const fn zeroed() -> Self {
        Self { x: [0; N] }
    }
}

/// SHAKE context type generated from this tree's exact `<crypto/sha3.h>` ABI.
///
/// The implementation below uses generated bindings for `struct shake_ctx`,
/// `__sha3_update`, `shake_squeeze`, and one-shot `shake256`. Only the small
/// static-inline init/update wrappers are transcribed locally.
type ShakeCtx = bindings::shake_ctx;

#[repr(C)]
union WorkspaceScratch {
    /* The hash of the public key */
    tr: [u8; 64],
    /* The message representative mu */
    mu: [u8; 64],
    /* Temporary space for rej_ntt_poly() */
    block: [u8; SHAKE128_BLOCK_SIZE + 1],
    /* Encoded element of w'_1 */
    w1_encoded: [u8; MAX_W1_ENCODED_LEN],
    /* The commitment hash.  Real length is params->ctilde_len */
    ctildeprime: [u8; 64],
}

#[repr(C)]
union WorkspaceAOrT1 {
    /*
     * An element of the matrix A generated from the public seed, or an
     * element of the vector t_1 decoded from the public key and pre-scaled
     * by 2^d.  Both are in NTT form.
     */
    a: MldsaRingElem,
    t1_scaled: MldsaRingElem,
}

#[repr(C)]
struct MldsaVerificationWorkspace {
    /* SHAKE context for computing c, mu, and ctildeprime */
    shake: ShakeCtx,
    /* The fields in this union are used in their order of declaration. */
    scratch: WorkspaceScratch,
    /* SHAKE context for generating elements of the matrix A */
    a_shake: ShakeCtx,
    a_or_t1: WorkspaceAOrT1,
    /* The challenge c, generated from ctilde */
    c: MldsaRingElem,
    /* A temporary element used during calculations */
    tmp: MldsaRingElem,
    /* The following fields are variable-length:
     * struct mldsa_ring_elem z[l];
     * u8 h[k * N];
     */
}

struct KfreeSensitiveGuard {
    ptr: *mut c_void,
}

impl KfreeSensitiveGuard {
    fn new(ptr: *mut c_void) -> Self {
        Self { ptr }
    }
}

impl Drop for KfreeSensitiveGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was allocated by `kmalloc` or is null-checked above.
            // `kfree_sensitive` matches the upstream sensitive-free path.
            unsafe {
                bindings::kfree_sensitive(self.ptr);
            }
        }
    }
}

/* Transcribed header-inline helper: shake256_init(). */
#[inline(always)]
fn shake256_init(ctx: *mut ShakeCtx) {
    // SAFETY: caller provides a valid writable ShakeCtx pointer.  This is
    // exactly `*ctx = (struct shake_ctx){ .ctx.block_size = SHAKE256_BLOCK_SIZE }`:
    // zero the complete context, then set the block size.
    unsafe {
        ptr::write_bytes(ctx, 0, 1);
        (*ctx).ctx.block_size = SHAKE256_BLOCK_SIZE as u8;
    }
}

/* Transcribed header-inline helper: shake128_init(). */
#[inline(always)]
fn shake128_init(ctx: *mut ShakeCtx) {
    // SAFETY: caller provides a valid writable ShakeCtx pointer.  This is
    // exactly `*ctx = (struct shake_ctx){ .ctx.block_size = SHAKE128_BLOCK_SIZE }`:
    // zero the complete context, then set the block size.
    unsafe {
        ptr::write_bytes(ctx, 0, 1);
        (*ctx).ctx.block_size = SHAKE128_BLOCK_SIZE as u8;
    }
}

/* Transcribed header-inline helper: shake_update(). */
#[inline(always)]
fn shake_update(ctx: *mut ShakeCtx, msg: *const u8, len: usize) {
    // SAFETY: caller provides valid pointers/length; this forwards to the
    // exported migrated SHA-3 implementation using its exact ABI.
    unsafe {
        bindings::__sha3_update(&mut (*ctx).ctx, msg, len);
    }
}

#[inline(always)]
unsafe fn get_unaligned_le16(p: *const u8) -> u16 {
    // SAFETY: caller provides a readable pointer for 2 bytes; unaligned read is allowed.
    let v = unsafe { ptr::read_unaligned(p.cast::<u16>()) };
    u16::from_le(v)
}

#[inline(always)]
unsafe fn get_unaligned_le32(p: *const u8) -> u32 {
    // SAFETY: caller provides a readable pointer for 4 bytes; unaligned read is allowed.
    let v = unsafe { ptr::read_unaligned(p.cast::<u32>()) };
    u32::from_le(v)
}

#[inline(always)]
unsafe fn get_unaligned_le64(p: *const u8) -> u64 {
    // SAFETY: caller provides a readable pointer for 8 bytes; unaligned read is allowed.
    let v = unsafe { ptr::read_unaligned(p.cast::<u64>()) };
    u64::from_le(v)
}

#[inline(always)]
fn cpu_to_le16(v: u16) -> u16 {
    v.to_le()
}

#[inline(always)]
unsafe fn le64_to_cpus(v: *mut u64) {
    // SAFETY: caller provides a valid writable u64 pointer.
    unsafe {
        let cur = ptr::read_unaligned(v);
        ptr::write_unaligned(v, u64::from_le(cur));
    }
}

#[inline(always)]
fn mem_is_zero(ptr: *const u8, len: usize) -> bool {
    // SAFETY: caller provides a readable region of `len` bytes.
    unsafe {
        let slice = core::slice::from_raw_parts(ptr, len);
        slice.iter().all(|&b| b == 0)
    }
}

/*
 * Compute a * b * 2^-32 mod q.  a * b must be in the range [-2^31 * q, 2^31 * q
 * - 1] before reduction.  The return value is in the range [-q + 1, q - 1].
 */
#[inline(always)]
fn zq_mult(a: i32, b: i32) -> i32 {
    /* Compute the unreduced product c. */
    let c: i64 = (a as i64) * (b as i64);

    /*
     * Compute d = c * q^-1 mod 2^32.  Generate a signed result, but do the
     * actual multiplication using an unsigned type to avoid signed integer
     * overflow which is undefined behavior.
     */
    let d: i32 = ((c as u32).wrapping_mul(QINV_MOD_2_32 as u32)) as i32;

    /*
     * Compute e = c - d * q.  This makes the low 32 bits zero.
     */
    let e: i64 = c - (d as i64) * (Q as i64);

    /* Finally, return e * 2^-32. */
    (e >> 32) as i32
}

/*
 * Convert @w to its number-theoretically-transformed representation in-place.
 * Reference: FIPS 204 Algorithm 41, NTT
 */
fn ntt(w: &mut MldsaRingElem) {
    let mut m: usize = 0; /* index in zetas_times_2_32 */
    let mut len: usize = 128;
    while len >= 1 {
        let mut start: usize = 0;
        while start < 256 {
            m += 1;
            let z = ZETAS_TIMES_2_32[m];
            let mut j = start;
            while j < start + len {
                let t = zq_mult(z, w.x[j + len]);
                w.x[j + len] = w.x[j] - t;
                w.x[j] += t;
                j += 1;
            }
            start += 2 * len;
        }
        len /= 2;
    }
}

/*
 * Convert @w from its number-theoretically-transformed representation in-place.
 * Reference: FIPS 204 Algorithm 42, NTT^-1
 */
fn invntt_and_mul_2_32(w: &mut MldsaRingElem) {
    let mut m: usize = 256; /* index in zetas_times_2_32 */

    /* Prevent intermediate overflows. */
    let mut j: usize = 0;
    while j < 256 {
        w.x[j] %= Q;
        j += 1;
    }

    let mut len: usize = 1;
    while len < 256 {
        let mut start: usize = 0;
        while start < 256 {
            m -= 1;
            let z = -ZETAS_TIMES_2_32[m];
            let mut j = start;
            while j < start + len {
                let t = w.x[j];
                w.x[j] = t + w.x[j + len];
                w.x[j + len] = zq_mult(z, t - w.x[j + len]);
                j += 1;
            }
            start += 2 * len;
        }
        len *= 2;
    }

    /*
     * Multiply by 2^32 * 256^-1.  This cancels earlier 2^-32 factors and
     * applies NTT^-1 scaling.  The multiplicand is 41978.
     * Also reduce from [-q + 1, q - 1] to [0, q - 1].
     */
    let mut j: usize = 0;
    while j < 256 {
        w.x[j] = zq_mult(w.x[j], 41_978);
        w.x[j] += (w.x[j] >> 31) & Q;
        j += 1;
    }
}

/*
 * Decode an element of t_1, i.e. the high d bits of t = A*s_1 + s_2.
 * Reference: FIPS 204 Algorithm 23, pkDecode.
 * Also multiply it by 2^d and convert it to NTT form.
 */
unsafe fn decode_t1_elem(out: &mut MldsaRingElem, mut t1_encoded: *const u8) -> *const u8 {
    let mut j: usize = 0;
    while j < N {
        // SAFETY: caller provides a valid encoded public-key pointer with enough bytes.
        let v = unsafe { get_unaligned_le32(t1_encoded) };
        out.x[j + 0] = (((v >> 0) & 0x3ff) as i32) << D;
        out.x[j + 1] = (((v >> 10) & 0x3ff) as i32) << D;
        out.x[j + 2] = (((v >> 20) & 0x3ff) as i32) << D;
        // SAFETY: reading the 5th byte of the 5-byte group.
        let b4 = unsafe { *t1_encoded.add(4) } as u32;
        out.x[j + 3] = (((v >> 30) | (b4 << 2)) as i32) << D;
        const _: () = assert!((0x3ff_i32 << D) < Q); /* All coefficients < q. */
        j += 4;
        // SAFETY: pointer advances within the encoded public key buffer.
        t1_encoded = unsafe { t1_encoded.add(5) };
    }
    ntt(out);
    t1_encoded /* Return updated pointer. */
}

/*
 * Decode the signer's response vector 'z' from the signature.
 * Reference: FIPS 204 Algorithm 27, sigDecode.
 */
unsafe fn decode_z(
    z: *mut MldsaRingElem,
    l: usize,
    gamma1: i32,
    beta: i32,
    sig_ptr: &mut *const u8,
) -> bool {
    let mut sig = *sig_ptr;
    let mut i: usize = 0;
    while i < l {
        // SAFETY: caller provides a valid workspace z vector with l elements.
        let zi = unsafe { &mut *z.add(i) };
        if l == 4 {
            /* 18-bit coefficients: decode 4 from 9 bytes. */
            let mut j: usize = 0;
            while j < N {
                // SAFETY: caller provides a valid signature pointer with enough bytes.
                let v = unsafe { get_unaligned_le64(sig) };
                zi.x[j + 0] = ((v >> 0) & 0x3ffff) as i32;
                zi.x[j + 1] = ((v >> 18) & 0x3ffff) as i32;
                zi.x[j + 2] = ((v >> 36) & 0x3ffff) as i32;
                // SAFETY: reading the 9th byte of the 9-byte group.
                let b8 = unsafe { *sig.add(8) } as u64;
                zi.x[j + 3] = ((v >> 54) | (b8 << 10)) as i32;
                j += 4;
                // SAFETY: pointer advances within the signature buffer.
                sig = unsafe { sig.add(9) };
            }
        } else {
            /* 20-bit coefficients: decode 4 from 10 bytes. */
            let mut j: usize = 0;
            while j < N {
                // SAFETY: caller provides a valid signature pointer with enough bytes.
                let v = unsafe { get_unaligned_le64(sig) };
                zi.x[j + 0] = ((v >> 0) & 0xfffff) as i32;
                zi.x[j + 1] = ((v >> 20) & 0xfffff) as i32;
                zi.x[j + 2] = ((v >> 40) & 0xfffff) as i32;
                // SAFETY: reading the final 2 bytes of the 10-byte group.
                let tail = unsafe { get_unaligned_le16(sig.add(8)) } as u64;
                zi.x[j + 3] = ((v >> 60) | (tail << 4)) as i32;
                j += 4;
                // SAFETY: pointer advances within the signature buffer.
                sig = unsafe { sig.add(10) };
            }
        }
        let mut j: usize = 0;
        while j < N {
            zi.x[j] = gamma1 - zi.x[j];
            if zi.x[j] <= -(gamma1 - (beta as i32)) || zi.x[j] >= gamma1 - (beta as i32) {
                return false;
            }
            j += 1;
        }
        ntt(zi);
        i += 1;
    }
    *sig_ptr = sig; /* Return updated pointer. */
    true
}

/*
 * Decode the signer's hint vector 'h' from the signature.
 * Reference: FIPS 204 Algorithm 21, HintBitUnpack
 */
unsafe fn decode_hint_vector(h: *mut u8, k: usize, omega: usize, y: *const u8) -> bool {
    let mut index: usize = 0;

    // SAFETY: caller provides writable h of k * N bytes.
    unsafe {
        ptr::write_bytes(h, 0, k * N);
    }

    let mut i: usize = 0;
    while i < k {
        // SAFETY: y has omega + k bytes per signature layout validation by caller.
        let count = unsafe { *y.add(omega + i) } as usize; /* num 1's in elems 0 through i */
        let mut prev: i32 = -1;

        /* Cumulative count mustn't decrease or exceed omega. */
        if count < index || count > omega {
            return false;
        }
        while index < count {
            // SAFETY: index < count <= omega and y has omega bytes for indices.
            let y_index = unsafe { *y.add(index) } as i32;
            if prev >= y_index {
                /* Coefficients out of order? */
                return false;
            }
            prev = y_index;
            // SAFETY: y_index is validated by ordering/length constraints below only after assignment;
            // upstream assumes well-formed indices in range [0, N). Preserve behavior by writing as C does.
            unsafe {
                *h.add(i * N + (y_index as usize)) = 1;
            }
            index += 1;
        }
        i += 1;
    }
    // SAFETY: y has omega bytes for indices; remaining bytes checked for zero.
    unsafe { mem_is_zero(y.add(index), omega - index) }
}

/*
 * Expand @seed into an element of R_q @c with coefficients in {-1, 0, 1},
 * exactly @tau of them nonzero.  Reference: FIPS 204 Algorithm 29, SampleInBall
 */
fn sample_in_ball(
    c_out: &mut MldsaRingElem,
    seed: *const u8,
    seed_len: usize,
    tau: usize,
    shake: *mut ShakeCtx,
) {
    let mut signs: u64 = 0;
    let mut j_byte: u8 = 0;

    shake256_init(shake);
    shake_update(shake, seed, seed_len);
    // SAFETY: signs is a writable 8-byte buffer; shake context is initialized.
    unsafe {
        bindings::shake_squeeze(shake, (&mut signs as *mut u64).cast::<u8>(), size_of::<u64>());
        le64_to_cpus(&mut signs as *mut u64);
    }

    *c_out = MldsaRingElem::zeroed();
    let mut i: usize = N - tau;
    let mut signs_local = signs;
    while i < N {
        loop {
            // SAFETY: j_byte is writable; shake context is initialized.
            unsafe {
                bindings::shake_squeeze(shake, &mut j_byte as *mut u8, 1);
            }
            if (j_byte as usize) <= i {
                break;
            }
        }
        let j = j_byte as usize;
        c_out.x[i] = c_out.x[j];
        c_out.x[j] = 1 - 2 * ((signs_local & 1) as i32);
        signs_local >>= 1;
        i += 1;
    }
}

/*
 * Expand the public seed @rho and @row_and_column into an element of T_q @out.
 * Reference: FIPS 204 Algorithm 30, RejNTTPoly
 */
unsafe fn rej_ntt_poly(
    out: &mut MldsaRingElem,
    rho: *const u8,
    row_and_column: u16,
    shake: *mut ShakeCtx,
    block: *mut u8,
) {
    shake128_init(shake);
    shake_update(shake, rho, RHO_LEN);
    let rc = cpu_to_le16(row_and_column);
    shake_update(shake, (&rc as *const u16).cast::<u8>(), size_of::<u16>());

    let mut i: usize = 0;
    while i < N {
        // SAFETY: block has SHAKE128_BLOCK_SIZE + 1 bytes.
        unsafe {
            bindings::shake_squeeze(shake, block, SHAKE128_BLOCK_SIZE);
            *block.add(SHAKE128_BLOCK_SIZE) = 0; /* for KMSAN */
        }
        const _: () = assert!(SHAKE128_BLOCK_SIZE % 3 == 0);

        let mut j_off: usize = 0;
        while j_off < SHAKE128_BLOCK_SIZE && i < N {
            // SAFETY: block[j_off..j_off+4] is readable; final byte is zero-padded.
            let x = unsafe { get_unaligned_le32(block.add(j_off)) } & 0x7f_ffff;
            if x < (Q as u32) {
                /* Ignore values >= q. */
                out.x[i] = x as i32;
                i += 1;
            }
            j_off += 3;
        }
    }
}

/*
 * Return the HighBits of r adjusted according to hint h
 * Reference: FIPS 204 Algorithm 40, UseHint
 */
#[inline(always)]
fn use_hint(h: u8, r: i32, gamma2: i32) -> i32 {
    let m: i32 = (Q - 1) / (2 * gamma2); /* 44 or 16, compile-time const in C uses */

    /*
     * Handle the special case where r - (r mod+- (2 * gamma2)) == q - 1,
     * i.e. r >= q - gamma2.
     */
    if r >= Q - gamma2 {
        return if h == 0 { 0 } else { m - 1 };
    }

    /*
     * Compute the (non-hint-adjusted) HighBits r1.
     */
    let r1 = (((r + gamma2 - 1) as u32) / ((2 * gamma2) as u32)) as i32;

    /*
     * Return the HighBits r1 adjusted by hint.
     */
    if h == 0 {
        return r1;
    }
    if r > r1 * (2 * gamma2) {
        return (((r1 + 1) as u32) % (m as u32)) as i32;
    }
    (((r1 + m - 1) as u32) % (m as u32)) as i32
}

#[inline(always)]
fn use_hint_elem(w: &mut MldsaRingElem, h: *const u8, gamma2: i32) {
    let mut j: usize = 0;
    while j < N {
        // SAFETY: caller provides h with N readable bytes.
        let hj = unsafe { *h.add(j) };
        w.x[j] = use_hint(hj, w.x[j], gamma2);
        j += 1;
    }
}

/// Internal function, exposed only for unit testing under the KUnit config.
#[cfg(any(CONFIG_CRYPTO_LIB_MLDSA_KUNIT_TEST = "y", CONFIG_CRYPTO_LIB_MLDSA_KUNIT_TEST = "m"))]
#[no_mangle]
pub extern "C" fn mldsa_use_hint(h: u8, r: i32, gamma2: i32) -> i32 {
    use_hint(h, r, gamma2)
}

#[cfg(any(CONFIG_CRYPTO_LIB_MLDSA_KUNIT_TEST = "y", CONFIG_CRYPTO_LIB_MLDSA_KUNIT_TEST = "m"))]
kernel::export_c_symbol_ns!(mldsa_use_hint, "EXPORTED_FOR_KUNIT_TESTING");

/*
 * Encode one element of the commitment vector w'_1 into a byte string.
 * Reference: FIPS 204 Algorithm 28, w1Encode.
 * Return the number of bytes used: 192 for ML-DSA-44 and 128 for the others.
 */
fn encode_w1(out: *mut u8, w1: &MldsaRingElem, k: usize) -> usize {
    let mut pos: usize = 0;
    const _: () = assert!(N * 6 / 8 == MAX_W1_ENCODED_LEN);

    if k == 4 {
        /* 6 bits per coefficient.  Pack 4 at a time. */
        let mut j: usize = 0;
        while j < N {
            let v: u32 = ((w1.x[j + 0] as u32) << 0)
                | ((w1.x[j + 1] as u32) << 6)
                | ((w1.x[j + 2] as u32) << 12)
                | ((w1.x[j + 3] as u32) << 18);
            // SAFETY: caller provides output buffer with MAX_W1_ENCODED_LEN bytes.
            unsafe {
                *out.add(pos) = (v >> 0) as u8;
                pos += 1;
                *out.add(pos) = (v >> 8) as u8;
                pos += 1;
                *out.add(pos) = (v >> 16) as u8;
                pos += 1;
            }
            j += 4;
        }
    } else {
        /* 4 bits per coefficient.  Pack 2 at a time. */
        let mut j: usize = 0;
        while j < N {
            // SAFETY: caller provides output buffer with enough bytes.
            unsafe {
                *out.add(pos) = (w1.x[j] as u8) | ((w1.x[j + 1] as u8) << 4);
            }
            pos += 1;
            j += 2;
        }
    }
    pos
}

/// Verify an ML-DSA signature.
///
/// This verifies a signature using pure ML-DSA with the specified parameter set.
/// The context string is assumed to be empty.  This corresponds to FIPS 204
/// Algorithm 3 "ML-DSA.Verify" with the ctx parameter set to the empty string
/// and the lengths of the signature and key given explicitly by the caller.
///
/// # Safety
///
/// `sig` must point to `sig_len` readable bytes, `msg` must point to `msg_len`
/// readable bytes, and `pk` must point to `pk_len` readable bytes when the
/// corresponding lengths are non-zero, as required by the C ABI contract.
///
/// # Returns
///
/// * `0` if the signature is valid
/// * `-EBADMSG` if the signature and/or public key is malformed
/// * `-EINVAL` if `alg` is not a valid value
/// * `-EKEYREJECTED` if the signature is invalid but otherwise well-formed
/// * `-ENOMEM` if out of memory so the validity of the signature is unknown
#[no_mangle]
pub unsafe extern "C" fn mldsa_verify(
    alg: c_int,
    sig: *const u8,
    sig_len: usize,
    msg: *const u8,
    msg_len: usize,
    pk: *const u8,
    pk_len: usize,
) -> c_int {
    /* For now this just does pure ML-DSA with an empty context string. */
    static MSG_PREFIX: [u8; 2] = [/* dom_sep= */ 0, /* ctx_len= */ 0];

    let alg_idx = alg as i32;
    if alg_idx != MldsaAlg::Mldsa44 as i32
        && alg_idx != MldsaAlg::Mldsa65 as i32
        && alg_idx != MldsaAlg::Mldsa87 as i32
    {
        return EINVAL;
    }
    let params = &MLDSA_PARAMETER_SETS[alg_idx as usize];
    let k = params.k as usize;
    let l = params.l as usize;

    /* Validate the public key and signature lengths. */
    if pk_len != params.pk_len as usize || sig_len != params.sig_len as usize {
        return EBADMSG;
    }

    /*
     * Allocate the workspace, including variable-length fields.  Its size
     * depends only on the ML-DSA parameter set, not the other inputs.
     *
     * For freeing it, use kfree_sensitive() rather than kfree().
     */
    let ws_size = size_of::<MldsaVerificationWorkspace>() + (l * size_of::<MldsaRingElem>()) + (k * N);
    // SAFETY: calling kmalloc with a computed size and GFP_KERNEL, matching upstream.
    let ws_ptr = unsafe { bindings::kmalloc(ws_size, bindings::GFP_KERNEL as _) } as *mut MldsaVerificationWorkspace;
    if ws_ptr.is_null() {
        return ENOMEM;
    }
    let _guard = KfreeSensitiveGuard::new(ws_ptr.cast::<c_void>());

    /* Initialize the fixed workspace before forming a Rust reference.  Upstream
     * uses raw C allocation memory directly; Rust requires the object behind
     * `&mut` to be initialized.  The variable-length z/h regions are still
     * first written by their decoders, exactly as upstream. */
    // SAFETY: ws_ptr is a valid writable allocation of at least the fixed workspace size.
    unsafe {
        ptr::write_bytes(ws_ptr, 0, 1);
    }
    // SAFETY: the fixed workspace allocation is valid and was initialized above.
    let ws = unsafe { &mut *ws_ptr };
    let z_ptr = unsafe {
        (ws_ptr as *mut u8)
            .add(size_of::<MldsaVerificationWorkspace>())
            .cast::<MldsaRingElem>()
    };
    let h_ptr = unsafe { z_ptr.add(l).cast::<u8>() };

    /* Decode the signature.  Reference: FIPS 204 Algorithm 27, sigDecode */
    let ctilde = sig;
    let mut sig_cur = unsafe { sig.add(params.ctilde_len as usize) };
    // SAFETY: z_ptr points to l ring elements in the workspace allocation.
    let z_ok = unsafe { decode_z(z_ptr, l, params.gamma1, params.beta as i32, &mut sig_cur) };
    if !z_ok {
        return EBADMSG;
    }
    // SAFETY: h_ptr points to k*N bytes in the workspace allocation.
    let h_ok = unsafe { decode_hint_vector(h_ptr, k, params.omega as usize, sig_cur) };
    if !h_ok {
        return EBADMSG;
    }

    /* Recreate the challenge c from the signer's commitment hash. */
    sample_in_ball(
        &mut ws.c,
        ctilde,
        params.ctilde_len as usize,
        params.tau as usize,
        &mut ws.shake as *mut ShakeCtx,
    );
    ntt(&mut ws.c);

    /* Compute the message representative mu. */
    // SAFETY: tr is a 64-byte writable buffer in the workspace union.
    unsafe {
        bindings::shake256(pk, pk_len, ws.scratch.tr.as_mut_ptr(), size_of::<[u8; 64]>());
    }
    shake256_init(&mut ws.shake as *mut ShakeCtx);
    // SAFETY: tr contains the hash of the public key.
    unsafe {
        shake_update(
            &mut ws.shake as *mut ShakeCtx,
            ws.scratch.tr.as_ptr(),
            size_of::<[u8; 64]>(),
        );
    }
    shake_update(
        &mut ws.shake as *mut ShakeCtx,
        MSG_PREFIX.as_ptr(),
        MSG_PREFIX.len(),
    );
    shake_update(&mut ws.shake as *mut ShakeCtx, msg, msg_len);
    // SAFETY: mu is a 64-byte writable buffer in the same union slot.
    unsafe {
        bindings::shake_squeeze(
            &mut ws.shake as *mut ShakeCtx,
            ws.scratch.mu.as_mut_ptr(),
            size_of::<[u8; 64]>(),
        );
    }

    /* Start computing ctildeprime = H(mu || w1Encode(w'_1)). */
    shake256_init(&mut ws.shake as *mut ShakeCtx);
    // SAFETY: mu was just written and is still active in the union.
    unsafe {
        shake_update(
            &mut ws.shake as *mut ShakeCtx,
            ws.scratch.mu.as_ptr(),
            size_of::<[u8; 64]>(),
        );
    }

    /*
     * Compute the commitment w'_1 from A, z, c, t_1, and h.
     */
    let mut t1_encoded = unsafe { pk.add(RHO_LEN) };
    let mut i_row: usize = 0;
    while i_row < k {
        /*
         * tmp = NTT(A) * NTT(z) * 2^-32
         */
        ws.tmp = MldsaRingElem::zeroed();
        let mut j_col: usize = 0;
        while j_col < l {
            // SAFETY: block is a writable scratch buffer in the union.
            unsafe {
                let block_ptr = ws.scratch.block.as_mut_ptr();
                let rho_ptr = pk; /* rho is first field of pk */
                let row_and_column = (((i_row as u16) << 8) | (j_col as u16)) as u16;
                rej_ntt_poly(
                    &mut ws.a_or_t1.a,
                    rho_ptr,
                    row_and_column,
                    &mut ws.a_shake as *mut ShakeCtx,
                    block_ptr,
                );
            }
            let mut n_idx: usize = 0;
            while n_idx < N {
                // SAFETY: z_ptr has l elements.
                let zj = unsafe { &*z_ptr.add(j_col) };
                // SAFETY: a is the active union field after rej_ntt_poly.
                let a_x = unsafe { ws.a_or_t1.a.x[n_idx] };
                ws.tmp.x[n_idx] += zq_mult(a_x, zj.x[n_idx]);
                n_idx += 1;
            }
            j_col += 1;
        }
        /* All components of tmp now have abs value < l*q. */

        /* Decode the next element of t_1. */
        // SAFETY: t1_encoded points into the public key buffer.
        t1_encoded = unsafe { decode_t1_elem(&mut ws.a_or_t1.t1_scaled, t1_encoded) };

        /*
         * tmp -= NTT(c) * NTT(t_1 * 2^d) * 2^-32
         */
        let mut j_idx: usize = 0;
        while j_idx < N {
            // SAFETY: t1_scaled is the active union field after decode_t1_elem.
            let t1x = unsafe { ws.a_or_t1.t1_scaled.x[j_idx] };
            ws.tmp.x[j_idx] -= zq_mult(ws.c.x[j_idx], t1x);
            j_idx += 1;
        }
        /* All components of tmp now have abs value < (l+1)*q. */

        /* tmp = w'_Approx = NTT^-1(tmp) * 2^32 */
        invntt_and_mul_2_32(&mut ws.tmp);
        /* All coefficients of tmp are now in [0, q - 1]. */

        /*
         * tmp = w'_1 = UseHint(h, w'_Approx)
         */
        // SAFETY: h_ptr has k*N bytes.
        let h_row = unsafe { h_ptr.add(i_row * N) };
        if k == 4 {
            use_hint_elem(&mut ws.tmp, h_row, (Q - 1) / 88);
        } else {
            use_hint_elem(&mut ws.tmp, h_row, (Q - 1) / 32);
        }

        /* Encode and hash the next element of w'_1. */
        // SAFETY: w1_encoded is a writable scratch buffer in the union.
        let w1_enc_len = unsafe { encode_w1(ws.scratch.w1_encoded.as_mut_ptr(), &ws.tmp, k) };
        // SAFETY: w1_encoded contains w1_enc_len bytes.
        unsafe {
            shake_update(
                &mut ws.shake as *mut ShakeCtx,
                ws.scratch.w1_encoded.as_ptr(),
                w1_enc_len,
            );
        }

        i_row += 1;
    }

    /* Finish computing ctildeprime. */
    // SAFETY: ctildeprime is a writable 64-byte scratch buffer in the union.
    unsafe {
        bindings::shake_squeeze(
            &mut ws.shake as *mut ShakeCtx,
            ws.scratch.ctildeprime.as_mut_ptr(),
            params.ctilde_len as usize,
        );
    }

    /* Verify that ctilde == ctildeprime. */
    // SAFETY: ctildeprime and ctilde have params->ctilde_len bytes.
    let mut cmp_idx: usize = 0;
    let mut differs = false;
    while cmp_idx < params.ctilde_len as usize {
        let a = unsafe { ws.scratch.ctildeprime[cmp_idx] };
        let b = unsafe { *ctilde.add(cmp_idx) };
        if a != b {
            differs = true;
            break;
        }
        cmp_idx += 1;
    }
    if differs {
        return EKEYREJECTED;
    }
    /* ||z||_infinity < gamma1 - beta was already checked in decode_z(). */
    0
}

kernel::export_c_symbol_gpl!(mldsa_verify);

#[kunit_tests(mldsa_rust)]
mod tests {
    use super::*;

    #[test]
    fn use_hint_special_case() {
        let gamma2 = (Q - 1) / 88;
        assert_eq!(use_hint(0, Q - gamma2, gamma2), 0);
        assert_eq!(use_hint(1, Q - gamma2, gamma2), (Q - 1) / (2 * gamma2) - 1);
    }

    #[test]
    fn zq_mult_zero_and_sign_cases() {
        assert_eq!(zq_mult(0, 12345), 0);
        assert_eq!(zq_mult(12345, 0), 0);
        assert_eq!(zq_mult(1, 41978), 16382); // 2^32 * 256^-1 Montgomery scaling constant
    }

    #[test]
    fn encode_w1_mldsa44_zero() {
        let w1 = MldsaRingElem::zeroed();
        let mut out = [0xffu8; MAX_W1_ENCODED_LEN];
        let len = encode_w1(out.as_mut_ptr(), &w1, 4);
        assert_eq!(len, 192);
        assert!(out.iter().all(|&b| b == 0));
    }

    #[test]
    fn encode_w1_mldsa65_zero() {
        let w1 = MldsaRingElem::zeroed();
        let mut out = [0xffu8; 128];
        let len = encode_w1(out.as_mut_ptr(), &w1, 6);
        assert_eq!(len, 128);
        assert!(out.iter().all(|&b| b == 0));
    }
}
