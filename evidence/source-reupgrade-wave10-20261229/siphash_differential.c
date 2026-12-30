// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for lib/siphash.c oracle vs genuine Rust.
 * Validation-only tooling; it is not part of the kernel build.
 */
#define _GNU_SOURCE
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { uint64_t key[2]; } siphash_key_t;
typedef struct { unsigned long key[2]; } hsiphash_key_t;

extern uint64_t __siphash_unaligned_oracle(const void *, size_t, const siphash_key_t *);
extern uint64_t siphash_1u64_oracle(uint64_t, const siphash_key_t *);
extern uint64_t siphash_2u64_oracle(uint64_t, uint64_t, const siphash_key_t *);
extern uint64_t siphash_3u64_oracle(uint64_t, uint64_t, uint64_t, const siphash_key_t *);
extern uint64_t siphash_4u64_oracle(uint64_t, uint64_t, uint64_t, uint64_t, const siphash_key_t *);
extern uint64_t siphash_1u32_oracle(uint32_t, const siphash_key_t *);
extern uint64_t siphash_3u32_oracle(uint32_t, uint32_t, uint32_t, const siphash_key_t *);
extern uint32_t __hsiphash_unaligned_oracle(const void *, size_t, const hsiphash_key_t *);
extern uint32_t hsiphash_1u32_oracle(uint32_t, const hsiphash_key_t *);
extern uint32_t hsiphash_2u32_oracle(uint32_t, uint32_t, const hsiphash_key_t *);
extern uint32_t hsiphash_3u32_oracle(uint32_t, uint32_t, uint32_t, const hsiphash_key_t *);
extern uint32_t hsiphash_4u32_oracle(uint32_t, uint32_t, uint32_t, uint32_t, const hsiphash_key_t *);

extern uint64_t __siphash_unaligned(const void *, size_t, const siphash_key_t *);
extern uint64_t siphash_1u64(uint64_t, const siphash_key_t *);
extern uint64_t siphash_2u64(uint64_t, uint64_t, const siphash_key_t *);
extern uint64_t siphash_3u64(uint64_t, uint64_t, uint64_t, const siphash_key_t *);
extern uint64_t siphash_4u64(uint64_t, uint64_t, uint64_t, uint64_t, const siphash_key_t *);
extern uint64_t siphash_1u32(uint32_t, const siphash_key_t *);
extern uint64_t siphash_3u32(uint32_t, uint32_t, uint32_t, const siphash_key_t *);
extern uint32_t __hsiphash_unaligned(const void *, size_t, const hsiphash_key_t *);
extern uint32_t hsiphash_1u32(uint32_t, const hsiphash_key_t *);
extern uint32_t hsiphash_2u32(uint32_t, uint32_t, const hsiphash_key_t *);
extern uint32_t hsiphash_3u32(uint32_t, uint32_t, uint32_t, const hsiphash_key_t *);
extern uint32_t hsiphash_4u32(uint32_t, uint32_t, uint32_t, uint32_t, const hsiphash_key_t *);

static uint64_t checks;
static uint64_t failures;

static void check64(uint64_t oracle, uint64_t rust, const char *what,
                    size_t len, unsigned offset, unsigned pattern, unsigned keyix)
{
    checks++;
    if (oracle != rust) {
        failures++;
        if (failures < 20)
            fprintf(stderr, "%s mismatch len=%zu off=%u pattern=%u key=%u: oracle=%016" PRIx64 " rust=%016" PRIx64 "\n",
                    what, len, offset, pattern, keyix, oracle, rust);
    }
}

static void check32(uint32_t oracle, uint32_t rust, const char *what,
                    size_t len, unsigned offset, unsigned pattern, unsigned keyix)
{
    checks++;
    if (oracle != rust) {
        failures++;
        if (failures < 20)
            fprintf(stderr, "%s mismatch len=%zu off=%u pattern=%u key=%u: oracle=%08x rust=%08x\n",
                    what, len, offset, pattern, keyix, oracle, rust);
    }
}

static uint64_t xorshift64(uint64_t *state)
{
    uint64_t x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    return x;
}

static void fill_pattern(uint8_t *dst, size_t len, unsigned pattern, uint64_t seed)
{
    size_t i;
    switch (pattern) {
    case 0:
        memset(dst, 0, len);
        break;
    case 1:
        memset(dst, 0xff, len);
        break;
    case 2:
        for (i = 0; i < len; i++)
            dst[i] = (uint8_t)i;
        break;
    case 3:
        for (i = 0; i < len; i++)
            dst[i] = (uint8_t)(255 - i);
        break;
    default:
        for (i = 0; i < len; i++)
            dst[i] = (uint8_t)xorshift64(&seed);
        break;
    }
}

static const uint64_t test_vectors_siphash[64] = {
    0x726fdb47dd0e0e31ULL, 0x74f839c593dc67fdULL, 0x0d6c8009d9a94f5aULL,
    0x85676696d7fb7e2dULL, 0xcf2794e0277187b7ULL, 0x18765564cd99a68dULL,
    0xcbc9466e58fee3ceULL, 0xab0200f58b01d137ULL, 0x93f5f5799a932462ULL,
    0x9e0082df0ba9e4b0ULL, 0x7a5dbbc594ddb9f3ULL, 0xf4b32f46226bada7ULL,
    0x751e8fbc860ee5fbULL, 0x14ea5627c0843d90ULL, 0xf723ca908e7af2eeULL,
    0xa129ca6149be45e5ULL, 0x3f2acc7f57c29bdbULL, 0x699ae9f52cbe4794ULL,
    0x4bc1b3f0968dd39cULL, 0xbb6dc91da77961bdULL, 0xbed65cf21aa2ee98ULL,
    0xd0f2cbb02e3b67c7ULL, 0x93536795e3a33e88ULL, 0xa80c038ccd5ccec8ULL,
    0xb8ad50c6f649af94ULL, 0xbce192de8a85b8eaULL, 0x17d835b85bbb15f3ULL,
    0x2f2e6163076bcfadULL, 0xde4daaaca71dc9a5ULL, 0xa6a2506687956571ULL,
    0xad87a3535c49ef28ULL, 0x32d892fad841c342ULL, 0x7127512f72f27cceULL,
    0xa7f32346f95978e3ULL, 0x12e0b01abb051238ULL, 0x15e034d40fa197aeULL,
    0x314dffbe0815a3b4ULL, 0x027990f029623981ULL, 0xcadcd4e59ef40c4dULL,
    0x9abfd8766a33735cULL, 0x0e3ea96b5304a7d0ULL, 0xad0c42d6fc585992ULL,
    0x187306c89bc215a9ULL, 0xd4a60abcf3792b95ULL, 0xf935451de4f21df2ULL,
    0xa9538f0419755787ULL, 0xdb9acddff56ca510ULL, 0xd06c98cd5c0975ebULL,
    0xe612a3cb9ecba951ULL, 0xc766e62cfcadaf96ULL, 0xee64435a9752fe72ULL,
    0xa192d576b245165aULL, 0x0a8787bf8ecb74b2ULL, 0x81b3e73d20b49b6fULL,
    0x7fa8220ba3b2eceaULL, 0x245731c13ca42499ULL, 0xb78dbfaf3a8d83bdULL,
    0xea1ad565322a1a0bULL, 0x60e61c23a3795013ULL, 0x6606d7e446282b93ULL,
    0x6ca4ecb15c5f91e1ULL, 0x9f626da15c9625f3ULL, 0xe51b38608ef25f57ULL,
    0x958a324ceb064572ULL
};

static const uint32_t test_vectors_hsiphash[64] = {
    0x050fc4dcU, 0x7d57ca93U, 0x4dc7d44dU,
    0xe7ddf7fbU, 0x88d38328U, 0x49533b67U,
    0xc59f22a7U, 0x9bb11140U, 0x8d299a8eU,
    0x6c063de4U, 0x92ff097fU, 0xf94dc352U,
    0x57b4d9a2U, 0x1229ffa7U, 0xc0f95d34U,
    0x2a519956U, 0x7d908b66U, 0x63dbd80cU,
    0xb473e63eU, 0x8d297d1cU, 0xa6cce040U,
    0x2b45f844U, 0xa320872eU, 0xdae6c123U,
    0x67349c8cU, 0x705b0979U, 0xca9913a5U,
    0x4ade3b35U, 0xef6cd00dU, 0x4ab1e1f4U,
    0x43c5e663U, 0x8c21d1bcU, 0x16a7b60dU,
    0x7a8ff9bfU, 0x1f2a753eU, 0xbf186b91U,
    0xada26206U, 0xa3c33057U, 0xae3a36a1U,
    0x7b108392U, 0x99e41531U, 0x3f1ad944U,
    0xc8138825U, 0xc28949a6U, 0xfaf8876bU,
    0x9f042196U, 0x68b1d623U, 0x8b5114fdU,
    0xdf074c46U, 0x12cc86b3U, 0x0a52098fU,
    0x9d292f9aU, 0xa2f41f12U, 0x43a71ed0U,
    0x73f0bce6U, 0x70a7e980U, 0x243c6d75U,
    0xfdb71513U, 0xa67d8a08U, 0xb7e8f148U,
    0xf7a644eeU, 0x0f1837f2U, 0x4b6694e0U,
    0xb7bbb3a8U
};

static void expect64(uint64_t got, uint64_t want, const char *what, unsigned i)
{
    checks++;
    if (got != want) {
        failures++;
        fprintf(stderr, "%s vector %u mismatch: got=%016" PRIx64 " want=%016" PRIx64 "\n",
                what, i, got, want);
    }
}

static void expect32(uint32_t got, uint32_t want, const char *what, unsigned i)
{
    checks++;
    if (got != want) {
        failures++;
        fprintf(stderr, "%s vector %u mismatch: got=%08x want=%08x\n",
                what, i, got, want);
    }
}

int main(void)
{
    static uint8_t backing[2048];
    static const siphash_key_t keys[] = {
        {{ 0x0706050403020100ULL, 0x0f0e0d0c0b0a0908ULL }},
        {{ 0, 0 }},
        {{ UINT64_MAX, UINT64_MAX }},
        {{ 0x0123456789abcdefULL, 0xfedcba9876543210ULL }},
    };
    size_t len;
    unsigned off, pattern, keyix;

    /* Upstream reference vectors, checked against both implementations and
     * against their published values.  Inputs are the byte string 0..len-1.
     */
    for (len = 0; len < 64; len++) {
        uint8_t in[80] __attribute__((aligned(16)));
        uint8_t unaligned_backing[80] __attribute__((aligned(16)));
        uint8_t *unaligned = unaligned_backing + 1;
        unsigned i;
        for (i = 0; i < len; i++) {
            in[i] = (uint8_t)i;
            unaligned[i] = (uint8_t)i;
        }
        expect64(__siphash_unaligned_oracle(in, len, &keys[0]), test_vectors_siphash[len], "oracle siphash aligned", (unsigned)len);
        expect64(__siphash_unaligned(in, len, &keys[0]), test_vectors_siphash[len], "rust siphash aligned", (unsigned)len);
        expect64(__siphash_unaligned_oracle(unaligned, len, &keys[0]), test_vectors_siphash[len], "oracle siphash unaligned", (unsigned)len);
        expect64(__siphash_unaligned(unaligned, len, &keys[0]), test_vectors_siphash[len], "rust siphash unaligned", (unsigned)len);
        expect32(__hsiphash_unaligned_oracle(in, len, (const hsiphash_key_t *)&keys[0]), test_vectors_hsiphash[len], "oracle hsiphash aligned", (unsigned)len);
        expect32(__hsiphash_unaligned(in, len, (const hsiphash_key_t *)&keys[0]), test_vectors_hsiphash[len], "rust hsiphash aligned", (unsigned)len);
        expect32(__hsiphash_unaligned_oracle(unaligned, len, (const hsiphash_key_t *)&keys[0]), test_vectors_hsiphash[len], "oracle hsiphash unaligned", (unsigned)len);
        expect32(__hsiphash_unaligned(unaligned, len, (const hsiphash_key_t *)&keys[0]), test_vectors_hsiphash[len], "rust hsiphash unaligned", (unsigned)len);
    }

    /* len=0 must not dereference the base at all. */
    check64(__siphash_unaligned_oracle(NULL, 0, &keys[0]), __siphash_unaligned(NULL, 0, &keys[0]),
            "null zero siphash", 0, 0, 0, 0);
    check32(__hsiphash_unaligned_oracle(NULL, 0, (const hsiphash_key_t *)&keys[0]),
            __hsiphash_unaligned(NULL, 0, (const hsiphash_key_t *)&keys[0]),
            "null zero hsiphash", 0, 0, 0, 0);

    /* Broad byte-input matrix: all tail classes, multi-block inputs, aligned
     * and deliberately unaligned bases, empty/zero/all-one/ordered/reversed/
     * xorshift data, and zero/extreme/patterned keys.  The allocation is
     * padded because upstream's active zeropad primitive deliberately performs
     * a full word load at the tail address; userspace cannot test the kernel
     * extable page-fault fixup path.
     */
    for (len = 0; len <= 513; len++) {
        for (off = 0; off < 16; off++) {
            for (pattern = 0; pattern < 5; pattern++) {
                uint8_t *base = backing + off;
                fill_pattern(base, len, pattern, 0x9e3779b97f4a7c15ULL + len * 0x100000001b3ULL + pattern);
                for (keyix = 0; keyix < sizeof(keys) / sizeof(keys[0]); keyix++) {
                    check64(__siphash_unaligned_oracle(base, len, &keys[keyix]),
                            __siphash_unaligned(base, len, &keys[keyix]),
                            "siphash bytes", len, off, pattern, keyix);
                    check32(__hsiphash_unaligned_oracle(base, len, (const hsiphash_key_t *)&keys[keyix]),
                            __hsiphash_unaligned(base, len, (const hsiphash_key_t *)&keys[keyix]),
                            "hsiphash bytes", len, off, pattern, keyix);
                }
            }
        }
    }

    /* Exact specialized-word entry points, including canonical sequence values
     * and extreme/xorshift inputs.  siphash_2u32/4u32 are header inline
     * compositions, not object entry points, so they are intentionally absent.
     */
    {
        static const uint64_t fixed64[] = {
            0, 1, 0x0706050403020100ULL, UINT32_MAX, UINT64_MAX,
            0x8000000000000000ULL, 0xfedcba9876543210ULL
        };
        static const uint32_t fixed32[] = {
            0, 1, 0x03020100U, 0x7fffffffU, 0x80000000U, UINT32_MAX
        };
        uint64_t state = 0x243f6a8885a308d3ULL;
        unsigned round;
        for (round = 0; round < 512; round++) {
            uint64_t a = fixed64[round % 7] ^ xorshift64(&state);
            uint64_t b = fixed64[(round + 3) % 7] ^ xorshift64(&state);
            uint64_t c = fixed64[(round + 5) % 7] ^ xorshift64(&state);
            uint64_t d = fixed64[(round + 1) % 7] ^ xorshift64(&state);
            uint32_t x = fixed32[round % 6] ^ (uint32_t)xorshift64(&state);
            uint32_t y = fixed32[(round + 2) % 6] ^ (uint32_t)xorshift64(&state);
            uint32_t z = fixed32[(round + 4) % 6] ^ (uint32_t)xorshift64(&state);
            uint32_t w = fixed32[(round + 1) % 6] ^ (uint32_t)xorshift64(&state);
            const siphash_key_t *sk = &keys[round % 4];
            const hsiphash_key_t *hk = (const hsiphash_key_t *)sk;

            check64(siphash_1u64_oracle(a, sk), siphash_1u64(a, sk), "siphash_1u64", round, 0, 0, 0);
            check64(siphash_2u64_oracle(a, b, sk), siphash_2u64(a, b, sk), "siphash_2u64", round, 0, 0, 0);
            check64(siphash_3u64_oracle(a, b, c, sk), siphash_3u64(a, b, c, sk), "siphash_3u64", round, 0, 0, 0);
            check64(siphash_4u64_oracle(a, b, c, d, sk), siphash_4u64(a, b, c, d, sk), "siphash_4u64", round, 0, 0, 0);
            check64(siphash_1u32_oracle(x, sk), siphash_1u32(x, sk), "siphash_1u32", round, 0, 0, 0);
            check64(siphash_3u32_oracle(x, y, z, sk), siphash_3u32(x, y, z, sk), "siphash_3u32", round, 0, 0, 0);
            check32(hsiphash_1u32_oracle(x, hk), hsiphash_1u32(x, hk), "hsiphash_1u32", round, 0, 0, 0);
            check32(hsiphash_2u32_oracle(x, y, hk), hsiphash_2u32(x, y, hk), "hsiphash_2u32", round, 0, 0, 0);
            check32(hsiphash_3u32_oracle(x, y, z, hk), hsiphash_3u32(x, y, z, hk), "hsiphash_3u32", round, 0, 0, 0);
            check32(hsiphash_4u32_oracle(x, y, z, w, hk), hsiphash_4u32(x, y, z, w, hk), "hsiphash_4u32", round, 0, 0, 0);
        }
    }

    if (failures) {
        fprintf(stderr, "FAIL: %" PRIu64 " failures out of %" PRIu64 " checks\n", failures, checks);
        return 1;
    }
    printf("PASS: %" PRIu64 " checks, zero failures\n", checks);
    return 0;
}
