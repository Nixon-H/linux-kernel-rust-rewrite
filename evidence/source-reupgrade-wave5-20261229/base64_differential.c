// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/base64.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdbool.h>
#include <limits.h>

#define ENC_OUT_LEN 1500
/* Must cover the maximum valid round-trip decode length (180 bytes here);
 * sizing this window too small is harness memory corruption, not an object
 * defect.  Fixed sentinel comparison catches partial-output exactness.
 */
#define DEC_OUT_LEN 256

static unsigned long long checks;
static unsigned long long failures;
static size_t cur_case;
static int cur_len;
static unsigned int cur_variant;
static int cur_padding;

int base64_encode_oracle(const uint8_t *, int, char *, bool, unsigned int);
int base64_decode_oracle(const char *, int, uint8_t *, bool, unsigned int);
int base64_encode(const uint8_t *, int, char *, bool, unsigned int);
int base64_decode(const char *, int, uint8_t *, bool, unsigned int);

static void fail_case(const char *what, long long oracle, long long rust)
{
    if (failures < 80) {
        fprintf(stderr,
                "FAIL %s: oracle=%lld rust=%lld len=%d variant=%u padding=%d case=%zu\n",
                what, oracle, rust, cur_len, cur_variant, cur_padding, cur_case);
    }
    failures++;
}

static void check_i64(const char *what, long long oracle, long long rust)
{
    checks++;
    if (oracle != rust)
        fail_case(what, oracle, rust);
}

static void check_bytes(const char *what, const void *oracle, const void *rust, size_t len)
{
    size_t i;

    checks++;
    if (memcmp(oracle, rust, len) == 0)
        return;
    for (i = 0; i < len; i++) {
        if (((const unsigned char *)oracle)[i] != ((const unsigned char *)rust)[i]) {
            fail_case(what, i, ((const unsigned char *)oracle)[i] * 256LL +
                               ((const unsigned char *)rust)[i]);
            return;
        }
    }
}

static void compare_encode(const uint8_t *src, int len, bool padding,
                           unsigned int variant, size_t tag)
{
    char odst[ENC_OUT_LEN], rdst[ENC_OUT_LEN];
    int orv, rrv;

    memset(odst, 0xa5, sizeof(odst));
    memset(rdst, 0xa5, sizeof(rdst));
    cur_len = len;
    cur_variant = variant;
    cur_padding = padding != 0;
    cur_case = tag;
    orv = base64_encode_oracle(src, len, odst, padding, variant);
    rrv = base64_encode(src, len, rdst, padding, variant);
    check_i64("encode return", orv, rrv);
    check_bytes("encode output", odst, rdst, sizeof(odst));
}

static void compare_decode_tail(const void *src, int len, bool padding,
                                unsigned int variant, size_t tag)
{
    uint8_t odst[16], rdst[16];
    int orv, rrv;

    memset(odst, 0xa5, sizeof(odst));
    memset(rdst, 0xa5, sizeof(rdst));
    cur_len = len;
    cur_variant = variant;
    cur_padding = padding != 0;
    cur_case = tag;
    orv = base64_decode_oracle((const char *)src, len, odst, padding, variant);
    rrv = base64_decode((const char *)src, len, rdst, padding, variant);
    check_i64("decode-tail return", orv, rrv);
    check_bytes("decode-tail output", odst, rdst, sizeof(odst));
}

static void compare_decode(const void *src, int len, bool padding,
                           unsigned int variant, size_t tag)
{
    uint8_t odst[DEC_OUT_LEN], rdst[DEC_OUT_LEN];
    int orv, rrv;

    memset(odst, 0xa5, sizeof(odst));
    memset(rdst, 0xa5, sizeof(rdst));
    cur_len = len;
    cur_variant = variant;
    cur_padding = padding != 0;
    cur_case = tag;
    orv = base64_decode_oracle((const char *)src, len, odst, padding, variant);
    rrv = base64_decode((const char *)src, len, rdst, padding, variant);
    check_i64("decode return", orv, rrv);
    check_bytes("decode output", odst, rdst, sizeof(odst));
}

static uint64_t rng_state = 0x243f6a8885a308d3ULL;
static uint64_t xr64(void)
{
    uint64_t x = rng_state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    rng_state = x;
    return x;
}

static void test_encode_matrix(void)
{
    static uint8_t input[1024];
    size_t i;
    unsigned int variant;
    int padding;

    for (i = 0; i < sizeof(input); i++)
        input[i] = (uint8_t)(i * 167u + 13u);

    /* Every residue class and all byte values across grouped quanta. */
    for (i = 0; i <= 130; i++) {
        for (variant = 0; variant < 3; variant++) {
            for (padding = 0; padding < 2; padding++)
                compare_encode(input, (int)i, padding != 0, variant,
                               0x100000 + (i << 4) + (variant << 1) + padding);
        }
    }

    /* All single-byte values exercise every high-bit/sign combination. */
    for (i = 0; i < 256; i++) {
        uint8_t one = (uint8_t)i;
        for (variant = 0; variant < 3; variant++)
            compare_encode(&one, 1, (i & 1) != 0, variant,
                           0x200000 + (i << 4) + variant);
    }

    /* Deterministic long inputs cover carry-less grouping across hundreds of
     * complete triples plus every tail residue.
     */
    for (i = 0; i < 48; i++) {
        size_t len = (size_t)(xr64() % sizeof(input));
        size_t j;
        for (j = 0; j < len; j++)
            input[j] = (uint8_t)xr64();
        for (variant = 0; variant < 3; variant++) {
            for (padding = 0; padding < 2; padding++)
                compare_encode(input, (int)len, padding != 0, variant,
                               0x300000 + (i << 4) + (variant << 1) + padding);
        }
    }
}

static void test_decode_exhaustive_tails(void)
{
    static const char alphabet[] =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    unsigned char buf[3];
    size_t a, b, c;
    unsigned int variant;
    int padding;

    /* All two-character tails over the standard alphabet.  Depending on the
     * variant, + and / may be invalid; that variant dependence is intentional.
     */
    for (a = 0; a < 64; a++) {
        for (b = 0; b < 64; b++) {
            buf[0] = (unsigned char)alphabet[a];
            buf[1] = (unsigned char)alphabet[b];
            for (variant = 0; variant < 3; variant++) {
                for (padding = 0; padding < 2; padding++)
                    compare_decode_tail(buf, 2, padding != 0, variant,
                                        0x400000 + (a << 12) + (b << 4) +
                                        (variant << 1) + padding);
            }
        }
    }

    /* All three-character tails.  This exhaustively covers the low-bit
     * rejection masks and signed-invalid reverse-table propagation.
     */
    for (a = 0; a < 64; a++) {
        for (b = 0; b < 64; b++) {
            for (c = 0; c < 64; c++) {
                buf[0] = (unsigned char)alphabet[a];
                buf[1] = (unsigned char)alphabet[b];
                buf[2] = (unsigned char)alphabet[c];
                for (variant = 0; variant < 3; variant++) {
                    for (padding = 0; padding < 2; padding++)
                        compare_decode_tail(buf, 3, padding != 0, variant,
                                            0x500000 + (a << 18) + (b << 12) +
                                            (c << 4) + (variant << 1) + padding);
                }
            }
        }
    }
}

static void test_decode_quantum_subset(void)
{
    static const unsigned char chars[] = {
        'A', 'B', 'C', 'Z', 'a', 'z', '0', '9', '+', '/', '=',
        '-', '_', ',', '!', ' ', 0x00, 0x80, 0xff
    };
    unsigned char buf[4];
    size_t a, b, c, d;
    unsigned int variant;
    int padding;
    const size_t n = sizeof(chars);

    /* Representative four-character quantum matrix: valid high/low sextets,
     * padding in every position, variant-only punctuation, controls, NUL, and
     * high bytes.  19^4 x 3 variants x 2 padding modes.
     */
    for (a = 0; a < n; a++) {
        for (b = 0; b < n; b++) {
            for (c = 0; c < n; c++) {
                for (d = 0; d < n; d++) {
                    buf[0] = chars[a];
                    buf[1] = chars[b];
                    buf[2] = chars[c];
                    buf[3] = chars[d];
                    for (variant = 0; variant < 3; variant++) {
                        for (padding = 0; padding < 2; padding++)
                            compare_decode_tail(buf, 4, padding != 0, variant,
                                                0x600000 + (a << 16) + (b << 12) +
                                                (c << 8) + (d << 4) +
                                                (variant << 1) + padding);
                    }
                }
            }
        }
    }
}

static void test_decode_targeted_and_random(void)
{
    static const unsigned char targeted[][16] = {
        "", "A", "AA", "AAA", "AAAA", "AA==", "AAA=", "A===", "====",
        "AB==", "AC==", "AD==", "AQ==", "AR==", "AAB=", "AAC=", "AAE=",
        "TWFu", "TWE=", "TWEA", "TWE==", "TWFuTWFu", "TWFu!!!!",
        "!!!!TWFu", "TWFuAA==", "TWFuAAA=", "TWFuA", "TWFuAA",
        "+/+/", "-_-_", "+,+,", ",+,+", "AA-A", "AA_A", "AA,A",
        "\x80\x80\x80\x80", "\xff\xff\xff\xff", "A\x80" "AA", "AA\xff" "A"
    };
    unsigned char rnd[96];
    size_t i, j;
    unsigned int variant;
    int padding;

    for (i = 0; i < sizeof(targeted) / sizeof(targeted[0]); i++) {
        size_t len = strnlen((const char *)targeted[i], sizeof(targeted[i]));
        /* Explicit length classes also test trailing NUL bytes as input data. */
        for (j = 0; j < 2; j++) {
            int use_len = j ? (int)sizeof(targeted[i]) : (int)len;
            for (variant = 0; variant < 3; variant++) {
                for (padding = 0; padding < 2; padding++)
                    compare_decode(targeted[i], use_len, padding != 0, variant,
                                   0x700000 + (i << 6) + (j << 5) +
                                   (variant << 1) + padding);
            }
        }
    }

    /* Full-byte random strings cover invalid high bytes and every length mod
     * class in long/short combinations.  Valid output length remains under the
     * fixed comparison window for these cases.
     */
    for (i = 0; i < 240; i++) {
        int len = (int)(xr64() % sizeof(rnd));
        for (j = 0; j < (size_t)len; j++)
            rnd[j] = (uint8_t)xr64();
        for (variant = 0; variant < 3; variant++) {
            for (padding = 0; padding < 2; padding++)
                compare_decode(rnd, len, padding != 0, variant,
                               0x800000 + (i << 4) + (variant << 1) + padding);
        }
    }
}

static void test_decode_valid_roundtrips(void)
{
    uint8_t input[180];
    char encoded[256];
    size_t len;
    unsigned int variant;
    int padding;

    for (len = 0; len <= sizeof(input); len++) {
        size_t i;
        for (i = 0; i < len; i++)
            input[i] = (uint8_t)(len * 31u + i * 17u + 3u);
        for (variant = 0; variant < 3; variant++) {
            for (padding = 0; padding < 2; padding++) {
                int elen = base64_encode_oracle(input, (int)len, encoded,
                                                padding != 0, variant);
                compare_decode(encoded, elen, padding != 0, variant,
                               0x900000 + (len << 4) + (variant << 1) + padding);
            }
        }
    }
}

int main(void)
{
    test_encode_matrix();
    test_decode_valid_roundtrips();
    test_decode_exhaustive_tails();
    test_decode_quantum_subset();
    test_decode_targeted_and_random();

    printf("base64 differential: checks=%llu failures=%llu\n", checks, failures);
    return failures ? 1 : 0;
}
