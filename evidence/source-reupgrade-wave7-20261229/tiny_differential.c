// SPDX-License-Identifier: GPL-2.0-only
/*
 * Host differential harness for the wave-7 tiny genuine ports:
 * lib/bcd.c, lib/check_signature.c, and lib/clz_ctz.c.
 *
 * The oracle objects are linked with all symbols prefixed by oracle_; the
 * genuine Rust objects retain the production names.  Every case calls both
 * implementations on the same input and compares exact return values.  These
 * units are self-contained in the active object composition, so there is no
 * dependency-event stream analogous to the IDR harness; the meaningful oracle
 * comparison is exhaustive/structured input-output equality plus exact object
 * interface/export metadata.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern unsigned oracle__bcd2bin(unsigned char val);
extern unsigned char oracle__bin2bcd(unsigned val);
extern int oracle_check_signature(const volatile void *io_addr,
                                  const unsigned char *signature, int length);
extern int oracle___ctzsi2(int val);
extern int oracle___clzsi2(int val);
extern int oracle___clzdi2(uint64_t val);
extern int oracle___ctzdi2(uint64_t val);

extern unsigned _bcd2bin(unsigned char val);
extern unsigned char _bin2bcd(unsigned val);
extern int check_signature(const volatile void *io_addr,
                           const unsigned char *signature, int length);
extern int __ctzsi2(int val);
extern int __clzsi2(int val);
extern int __clzdi2(uint64_t val);
extern int __ctzdi2(uint64_t val);

static uint64_t comparisons;
static uint64_t mismatches;
static uint64_t printed_mismatches;
static uint64_t rng_state = UINT64_C(0x9e3779b97f4a7c15);

static uint64_t next_u64(void)
{
    uint64_t z;

    rng_state += UINT64_C(0x9e3779b97f4a7c15);
    z = rng_state;
    z = (z ^ (z >> 30)) * UINT64_C(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)) * UINT64_C(0x94d049bb133111eb);
    return z ^ (z >> 31);
}

static void mismatch_u32(const char *case_name, const char *function,
                         uint32_t input, uint32_t oracle, uint32_t rust)
{
    mismatches++;
    if (printed_mismatches < 20) {
        printf("MISMATCH case=%s fn=%s input=0x%08x oracle=0x%08x rust=0x%08x\n",
               case_name, function, input, oracle, rust);
        printed_mismatches++;
    }
}

static void mismatch_u64(const char *case_name, const char *function,
                         uint64_t input, uint64_t oracle, uint64_t rust)
{
    mismatches++;
    if (printed_mismatches < 20) {
        printf("MISMATCH case=%s fn=%s input=0x%016llx oracle=0x%llx rust=0x%llx\n",
               case_name, function, (unsigned long long)input,
               (unsigned long long)oracle, (unsigned long long)rust);
        printed_mismatches++;
    }
}

static void compare_u32(const char *case_name, const char *function,
                        uint32_t input, uint32_t oracle, uint32_t rust)
{
    comparisons++;
    if (oracle != rust)
        mismatch_u32(case_name, function, input, oracle, rust);
}

static void compare_u64(const char *case_name, const char *function,
                        uint64_t input, uint64_t oracle, uint64_t rust)
{
    comparisons++;
    if (oracle != rust)
        mismatch_u64(case_name, function, input, oracle, rust);
}

static uint64_t run_bcd(void)
{
    static const uint32_t edges[] = {
        0u, 1u, 9u, 10u, 15u, 16u, 99u, 100u, 153u, 154u, 255u, 256u,
        999u, 1000u, 4095u, 4096u, 9999u, 10000u, 65535u, 65536u,
        999999u, 1000000u, 0x3fffffffu, 0x40000000u, 0x7ffffff0u,
        0x7fffffffu, 0x80000000u, 0x80000001u, 0xffff0000u,
        0xfffffff0u, 0xfffffffeu, 0xffffffffu,
        /* Neighbors around wrap-sensitive products of the upstream *103 path. */
        41350120u, 41350121u, 82700241u, 124050361u, 165400481u,
        206750602u, 248100722u, 289450842u, 330800962u, 372151082u,
    };
    uint64_t start = comparisons;
    uint64_t mismatches_start = mismatches;
    uint32_t v;
    size_t i;

    for (v = 0; v < 256; v++)
        compare_u32("bcd", "_bcd2bin-exhaustive-u8", v,
                    oracle__bcd2bin((unsigned char)v), _bcd2bin((unsigned char)v));

    for (v = 0; v < 65536; v++)
        compare_u32("bcd", "_bin2bcd-exhaustive-low16", v,
                    oracle__bin2bcd(v), _bin2bcd(v));

    for (i = 0; i < sizeof(edges) / sizeof(edges[0]); i++)
        compare_u32("bcd", "_bin2bcd-boundaries", edges[i],
                    oracle__bin2bcd(edges[i]), _bin2bcd(edges[i]));

    for (i = 0; i < 1000000; i++) {
        v = (uint32_t)next_u64();
        compare_u32("bcd", "_bin2bcd-random", v,
                    oracle__bin2bcd(v), _bin2bcd(v));
    }

    printf("case=bcd comparisons=%llu mismatches=%llu result=%s\n",
           (unsigned long long)(comparisons - start),
           (unsigned long long)(mismatches - mismatches_start),
           mismatches == mismatches_start ? "PASS" : "FAIL");
    return comparisons - start;
}

static uint64_t run_check_signature(void)
{
    unsigned char io[1024];
    unsigned char sig[1024];
    uint64_t start = comparisons;
    uint64_t mismatches_start = mismatches;
    int len;
    int pos;
    int iter;
    int oracle_rc;
    int rust_rc;

    for (size_t i = 0; i < sizeof(io); i++) {
        io[i] = (unsigned char)((i * 37u + 11u) & 0xffu);
        sig[i] = io[i];
    }

    /* length zero is a vacuous match and does not dereference either pointer. */
    oracle_rc = oracle_check_signature(NULL, NULL, 0);
    rust_rc = check_signature(NULL, NULL, 0);
    compare_u32("check-signature", "null-zero-length", 0,
                (uint32_t)oracle_rc, (uint32_t)rust_rc);

    for (len = 1; len <= 256; len++) {
        memcpy(sig, io, sizeof(sig));
        oracle_rc = oracle_check_signature(io, sig, len);
        rust_rc = check_signature(io, sig, len);
        compare_u32("check-signature", "exact-match", (uint32_t)len,
                    (uint32_t)oracle_rc, (uint32_t)rust_rc);

        for (pos = 0; pos < len; pos++) {
            memcpy(sig, io, sizeof(sig));
            sig[pos] ^= 0x5a;
            oracle_rc = oracle_check_signature(io, sig, len);
            rust_rc = check_signature(io, sig, len);
            compare_u32("check-signature", "single-mismatch-position",
                        ((uint32_t)len << 16) | (uint32_t)pos,
                        (uint32_t)oracle_rc, (uint32_t)rust_rc);
        }
    }

    for (iter = 0; iter < 20000; iter++) {
        uint64_t r = next_u64();
        len = (int)(r & 511u);
        pos = len ? (int)((r >> 16) % (uint64_t)len) : 0;
        memcpy(sig, io, sizeof(sig));
        if (len && (r & 0x8000u))
            sig[pos] ^= (unsigned char)(1u + ((r >> 32) & 0xfeu));
        oracle_rc = oracle_check_signature(io, sig, len);
        rust_rc = check_signature(io, sig, len);
        compare_u32("check-signature", "randomized-length-and-content",
                    (uint32_t)len, (uint32_t)oracle_rc, (uint32_t)rust_rc);
    }

    printf("case=check-signature comparisons=%llu mismatches=%llu result=%s\n",
           (unsigned long long)(comparisons - start),
           (unsigned long long)(mismatches - mismatches_start),
           mismatches == mismatches_start ? "PASS" : "FAIL");
    return comparisons - start;
}

static void compare_clz32(uint32_t v, const char *kind)
{
    int si = (int)v;

    compare_u32("clz-ctz", "__ctzsi2", v, (uint32_t)oracle___ctzsi2(si),
                (uint32_t)__ctzsi2(si));
    compare_u32("clz-ctz", "__clzsi2", v, (uint32_t)oracle___clzsi2(si),
                (uint32_t)__clzsi2(si));
    (void)kind;
}

static void compare_clz64(uint64_t v, const char *kind)
{
    compare_u64("clz-ctz", "__ctzdi2", v, (uint64_t)oracle___ctzdi2(v),
                (uint64_t)__ctzdi2(v));
    compare_u64("clz-ctz", "__clzdi2", v, (uint64_t)oracle___clzdi2(v),
                (uint64_t)__clzdi2(v));
    (void)kind;
}

static uint64_t run_clz_ctz(void)
{
    uint64_t start = comparisons;
    uint64_t mismatches_start = mismatches;
    int bit;
    int i;

    compare_clz32(0, "zero32");
    compare_clz64(0, "zero64");
    compare_clz32(UINT32_MAX, "ones32");
    compare_clz64(UINT64_MAX, "ones64");
    compare_clz32(0x80000000u, "sign32");
    compare_clz64(UINT64_C(0x8000000000000000), "sign64");

    for (bit = 0; bit < 32; bit++) {
        compare_clz32(1u << bit, "single-bit32");
        compare_clz32((1u << bit) - 1u, "low-mask32");
        compare_clz32(0xffffffffu << bit, "high-mask32");
        compare_clz32((0xaaaaaaaau >> bit) | (1u << bit), "alternating32");
    }

    for (bit = 0; bit < 64; bit++) {
        compare_clz64(UINT64_C(1) << bit, "single-bit64");
        compare_clz64((UINT64_C(1) << bit) - 1u, "low-mask64");
        compare_clz64(UINT64_MAX << bit, "high-mask64");
        compare_clz64((UINT64_C(0xaaaaaaaaaaaaaaaa) >> bit) |
                      (UINT64_C(1) << bit), "alternating64");
    }

    for (i = 0; i < 500000; i++)
        compare_clz32((uint32_t)next_u64(), "random32");
    for (i = 0; i < 500000; i++)
        compare_clz64(next_u64(), "random64");

    printf("case=clz-ctz comparisons=%llu mismatches=%llu result=%s\n",
           (unsigned long long)(comparisons - start),
           (unsigned long long)(mismatches - mismatches_start),
           mismatches == mismatches_start ? "PASS" : "FAIL");
    return comparisons - start;
}

int main(void)
{
    uint64_t bcd_count = run_bcd();
    uint64_t sig_count = run_check_signature();
    uint64_t clz_count = run_clz_ctz();

    printf("TINY_DIFFERENTIAL_RESULT cases=3 comparisons=%llu bcd=%llu check_signature=%llu clz_ctz=%llu mismatches=%llu result=%s\n",
           (unsigned long long)comparisons,
           (unsigned long long)bcd_count,
           (unsigned long long)sig_count,
           (unsigned long long)clz_count,
           (unsigned long long)mismatches,
           mismatches == 0 ? "PASS" : "FAIL");
    return mismatches == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
}
