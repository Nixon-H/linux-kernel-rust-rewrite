// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for lib/ucs2_string.  It executes the exact
 * machine code in the renamed GCC oracle object and the genuine Rust object.
 * The checks compare return values and complete output-buffer bytes against
 * each other and against an independent C model of the upstream state machine.
 * Validation-only tooling; not part of the kernel build.
 */
#include <limits.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>

extern unsigned long ucs2_strnlen_oracle(const uint16_t *s, size_t maxlength);
extern unsigned long ucs2_strlen_oracle(const uint16_t *s);
extern unsigned long ucs2_strsize_oracle(const uint16_t *data, unsigned long maxlength);
extern ssize_t ucs2_strscpy_oracle(uint16_t *dst, const uint16_t *src, size_t count);
extern int ucs2_strncmp_oracle(const uint16_t *a, const uint16_t *b, size_t len);
extern unsigned long ucs2_utf8size_oracle(const uint16_t *src);
extern unsigned long ucs2_as_utf8_oracle(uint8_t *dest, const uint16_t *src,
                                          unsigned long maxlength);

extern unsigned long ucs2_strnlen(const uint16_t *s, size_t maxlength);
extern unsigned long ucs2_strlen(const uint16_t *s);
extern unsigned long ucs2_strsize(const uint16_t *data, unsigned long maxlength);
extern ssize_t ucs2_strscpy(uint16_t *dst, const uint16_t *src, size_t count);
extern int ucs2_strncmp(const uint16_t *a, const uint16_t *b, size_t len);
extern unsigned long ucs2_utf8size(const uint16_t *src);
extern unsigned long ucs2_as_utf8(uint8_t *dest, const uint16_t *src,
                                   unsigned long maxlength);

static uint64_t checks;
static uint64_t failures;

static void fail_u64(const char *what, uint64_t tag, uint64_t oracle, uint64_t rust)
{
    if (failures < 40) {
        fprintf(stderr,
                "ucs2 mismatch: %s tag=%llu oracle=0x%llx rust=0x%llx\n",
                what, (unsigned long long)tag,
                (unsigned long long)oracle, (unsigned long long)rust);
    }
    failures++;
}

static void check_equal_u64(const char *what, uint64_t tag, uint64_t oracle,
                            uint64_t rust)
{
    checks++;
    if (oracle != rust)
        fail_u64(what, tag, oracle, rust);
}

static void check_true(bool condition, const char *what, uint64_t tag)
{
    checks++;
    if (!condition)
        fail_u64(what, tag, 0, 1);
}

static uint32_t xorshift32(uint32_t *state)
{
    uint32_t x = *state;

    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    return x;
}

static unsigned long model_strnlen(const uint16_t *s, size_t maxlength)
{
    unsigned long length = 0;

    while (length < maxlength && s[length] != 0)
        length++;
    return length;
}

static void make_string(uint16_t *out, size_t length, uint32_t *state)
{
    size_t i;

    for (i = 0; i < length; i++) {
        uint16_t c = (uint16_t)(xorshift32(state) % 65535u + 1u);
        out[i] = c;
    }
    out[length] = 0;
}

static void compare_length_functions(const uint16_t *s, size_t length,
                                     unsigned long maxlength, uint64_t tag)
{
    unsigned long oracle_nlen = ucs2_strnlen_oracle(s, maxlength);
    unsigned long rust_nlen = ucs2_strnlen(s, maxlength);
    unsigned long oracle_len = ucs2_strlen_oracle(s);
    unsigned long rust_len = ucs2_strlen(s);
    unsigned long oracle_size = ucs2_strsize_oracle(s, maxlength);
    unsigned long rust_size = ucs2_strsize(s, maxlength);
    unsigned long model_nlen = model_strnlen(s, maxlength);
    unsigned long model_size = model_strnlen(s, maxlength / 2) * 2;

    (void)length;
    check_equal_u64("strnlen oracle-rust", tag, oracle_nlen, rust_nlen);
    check_equal_u64("strlen oracle-rust", tag, oracle_len, rust_len);
    check_equal_u64("strsize oracle-rust", tag, oracle_size, rust_size);
    check_true(oracle_nlen == model_nlen, "strnlen oracle-model", tag);
    check_true(oracle_len == model_strnlen(s, ~(unsigned long)0),
               "strlen oracle-model", tag);
    check_true(oracle_size == model_size, "strsize oracle-model", tag);
}

static void run_length_matrix(void)
{
    uint16_t s[80];
    static const unsigned long maxima[] = {
        0, 1, 2, 3, 4, 5, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 1000,
    };
    uint32_t state = 0x31a9d47bu;
    size_t length;
    size_t mi;

    for (length = 0; length <= 64; length++) {
        make_string(s, length, &state);
        for (mi = 0; mi < sizeof(maxima) / sizeof(maxima[0]); mi++)
            compare_length_functions(s, length, maxima[mi],
                                     ((uint64_t)length << 32) | maxima[mi]);
    }

    /* Interior NUL dominates all later nonzero characters. */
    for (length = 1; length <= 32; length++) {
        size_t zero_at;

        make_string(s, length, &state);
        for (zero_at = 0; zero_at < length; zero_at++) {
            uint16_t saved = s[zero_at];
            s[zero_at] = 0;
            compare_length_functions(s, length, 64, 0x100000000ULL + zero_at);
            s[zero_at] = saved;
        }
    }
}

static ssize_t model_strscpy(uint16_t *dst, const uint16_t *src, size_t count)
{
    size_t res;

    if (count == 0 || count > (size_t)INT_MAX / 2)
        return -7;
    for (res = 0; res < count; res++) {
        uint16_t c = src[res];
        dst[res] = c;
        if (c == 0)
            return (ssize_t)res;
    }
    dst[count - 1] = 0;
    return -7;
}

static void compare_strscpy(const uint16_t *src, size_t count, uint64_t tag)
{
    uint16_t oracle_dst[80];
    uint16_t rust_dst[80];
    uint16_t model_dst[80];
    ssize_t oracle_ret;
    ssize_t rust_ret;
    ssize_t model_ret;
    size_t i;
    bool same_oracle_rust;
    bool same_oracle_model;

    memset(oracle_dst, 0xa5, sizeof(oracle_dst));
    memset(rust_dst, 0xa5, sizeof(rust_dst));
    memset(model_dst, 0xa5, sizeof(model_dst));

    oracle_ret = ucs2_strscpy_oracle(oracle_dst, src, count);
    rust_ret = ucs2_strscpy(rust_dst, src, count);
    model_ret = model_strscpy(model_dst, src, count);

    check_equal_u64("strscpy return oracle-rust", tag,
                    (uint64_t)oracle_ret, (uint64_t)rust_ret);
    check_true(oracle_ret == model_ret, "strscpy return oracle-model", tag);

    same_oracle_rust = true;
    same_oracle_model = true;
    for (i = 0; i < 80; i++) {
        if (oracle_dst[i] != rust_dst[i])
            same_oracle_rust = false;
        if (oracle_dst[i] != model_dst[i])
            same_oracle_model = false;
    }
    check_true(same_oracle_rust, "strscpy bytes oracle-rust", tag);
    check_true(same_oracle_model, "strscpy bytes oracle-model", tag);
}

static void run_strscpy_matrix(void)
{
    uint16_t src[80];
    uint32_t state = 0xc81f73d5u;
    size_t length;
    size_t count;

    for (length = 0; length <= 48; length++) {
        make_string(src, length, &state);
        for (count = 0; count <= 56; count++)
            compare_strscpy(src, count, ((uint64_t)length << 32) | count);
    }

    /* These overflow/invalid counts return before any source or destination
     * access, so they need no large allocation.
     */
    compare_strscpy(src, (size_t)INT_MAX / 2 + 1, 0x100000001ULL);
    compare_strscpy(src, (size_t)INT_MAX, 0x100000002ULL);
    compare_strscpy(src, SIZE_MAX, 0x100000003ULL);
}

static int model_strncmp(const uint16_t *a, const uint16_t *b, size_t len)
{
    for (;;) {
        if (len == 0)
            return 0;
        if (*a < *b)
            return -1;
        if (*a > *b)
            return 1;
        if (*a == 0)
            return 0;
        a++;
        b++;
        len--;
    }
}

static void compare_strncmp(const uint16_t *a, const uint16_t *b, size_t len,
                            uint64_t tag)
{
    int oracle = ucs2_strncmp_oracle(a, b, len);
    int rust = ucs2_strncmp(a, b, len);
    int model = model_strncmp(a, b, len);

    check_equal_u64("strncmp oracle-rust", tag, (uint64_t)(int64_t)oracle,
                    (uint64_t)(int64_t)rust);
    check_true(oracle == model, "strncmp oracle-model", tag);
}

static void run_strncmp_matrix(void)
{
    uint16_t a[72];
    uint16_t b[72];
    uint32_t state = 0x8bd92317u;
    size_t len;
    unsigned int iteration;

    for (iteration = 0; iteration < 20000; iteration++) {
        size_t alen = xorshift32(&state) % 33;
        size_t blen = xorshift32(&state) % 33;
        size_t i;

        make_string(a, alen, &state);
        make_string(b, blen, &state);
        /* Occasionally force shared prefixes, interior NULs, and high-bit
         * unsigned ordering cases.
         */
        if ((iteration & 3) == 0) {
            size_t shared = alen < blen ? alen : blen;
            for (i = 0; i < shared; i++)
                b[i] = a[i];
        }
        if ((iteration & 7) == 1 && alen > 2)
            a[1] = 0;
        if ((iteration & 7) == 2 && blen > 2)
            b[1] = 0;
        if ((iteration & 7) == 3) {
            a[0] = 0x8000;
            b[0] = 0x7fff;
        }
        len = xorshift32(&state) % 70;
        compare_strncmp(a, b, len, iteration);
    }

    for (len = 0; len < 70; len++) {
        static const uint16_t high_a[] = { 0xffff, 0x8000, 0x0001, 0 };
        static const uint16_t high_b[] = { 0x8000, 0xffff, 0x0001, 0 };
        compare_strncmp(high_a, high_b, len, 0x200000000ULL + len);
    }
}

static unsigned long model_utf8size(const uint16_t *src)
{
    unsigned long i;
    unsigned long j = 0;

    for (i = 0; src[i]; i++) {
        uint16_t c = src[i];
        if (c >= 0x800)
            j += 3;
        else if (c >= 0x80)
            j += 2;
        else
            j += 1;
    }
    return j;
}

static void compare_utf8size(const uint16_t *src, uint64_t tag)
{
    unsigned long oracle = ucs2_utf8size_oracle(src);
    unsigned long rust = ucs2_utf8size(src);
    unsigned long model = model_utf8size(src);

    check_equal_u64("utf8size oracle-rust", tag, oracle, rust);
    check_true(oracle == model, "utf8size oracle-model", tag);
}

static void run_utf8size_matrix(void)
{
    uint16_t s[80];
    uint32_t state = 0x57ca1093u;
    uint32_t c;
    unsigned int iteration;

    /* Every nonzero u16 value as a one-character string. */
    s[1] = 0;
    for (c = 1; c <= 0xffff; c++) {
        s[0] = (uint16_t)c;
        compare_utf8size(s, c);
    }

    for (iteration = 0; iteration < 12000; iteration++) {
        size_t length = xorshift32(&state) % 65;
        make_string(s, length, &state);
        compare_utf8size(s, 0x100000000ULL + iteration);
    }
}

static unsigned long model_as_utf8(uint8_t *dest, const uint16_t *src,
                                   unsigned long maxlength)
{
    unsigned int i;
    unsigned long j = 0;
    unsigned long limit = model_strnlen(src, maxlength);

    for (i = 0; maxlength && i < limit; i++) {
        uint16_t c = src[i];

        if (c >= 0x800) {
            if (maxlength < 3)
                break;
            maxlength -= 3;
            dest[j++] = (uint8_t)(0xe0 | ((c & 0xf000) >> 12));
            dest[j++] = (uint8_t)(0x80 | ((c & 0x0fc0) >> 6));
            dest[j++] = (uint8_t)(0x80 | (c & 0x003f));
        } else if (c >= 0x80) {
            if (maxlength < 2)
                break;
            maxlength -= 2;
            dest[j++] = (uint8_t)(0xc0 | ((c & 0x07c0) >> 6));
            dest[j++] = (uint8_t)(0x80 | (c & 0x003f));
        } else {
            maxlength -= 1;
            dest[j++] = (uint8_t)(c & 0x7f);
        }
    }
    if (maxlength)
        dest[j] = '\0';
    return j;
}

static void compare_as_utf8(const uint16_t *src, unsigned long maxlength,
                            uint64_t tag)
{
    uint8_t oracle_dest[128];
    uint8_t rust_dest[128];
    uint8_t model_dest[128];
    unsigned long oracle_ret;
    unsigned long rust_ret;
    unsigned long model_ret;
    bool same_oracle_rust;
    bool same_oracle_model;
    size_t i;

    memset(oracle_dest, 0xa5, sizeof(oracle_dest));
    memset(rust_dest, 0xa5, sizeof(rust_dest));
    memset(model_dest, 0xa5, sizeof(model_dest));

    oracle_ret = ucs2_as_utf8_oracle(oracle_dest, src, maxlength);
    rust_ret = ucs2_as_utf8(rust_dest, src, maxlength);
    model_ret = model_as_utf8(model_dest, src, maxlength);

    check_equal_u64("as_utf8 return oracle-rust", tag, oracle_ret, rust_ret);
    check_true(oracle_ret == model_ret, "as_utf8 return oracle-model", tag);

    same_oracle_rust = true;
    same_oracle_model = true;
    for (i = 0; i < sizeof(oracle_dest); i++) {
        if (oracle_dest[i] != rust_dest[i])
            same_oracle_rust = false;
        if (oracle_dest[i] != model_dest[i])
            same_oracle_model = false;
    }
    check_true(same_oracle_rust, "as_utf8 bytes oracle-rust", tag);
    check_true(same_oracle_model, "as_utf8 bytes oracle-model", tag);
}

static void run_as_utf8_matrix(void)
{
    uint16_t s[80];
    uint32_t state = 0x91d3aa55u;
    unsigned int iteration;
    unsigned long maxlength;
    uint32_t c;

    /* Single-character exhaustive values crossed with truncation budgets. */
    s[1] = 0;
    for (c = 1; c <= 0xffff; c += 17) {
        s[0] = (uint16_t)c;
        for (maxlength = 0; maxlength <= 5; maxlength++)
            compare_as_utf8(s, maxlength, ((uint64_t)c << 8) | maxlength);
    }

    for (iteration = 0; iteration < 900; iteration++) {
        size_t length = xorshift32(&state) % 33;
        size_t i;

        make_string(s, length, &state);
        /* Force all three encoding classes into most strings. */
        if (length >= 3) {
            s[0] = 1 + (xorshift32(&state) % 0x7f);
            s[1] = 0x80 + (xorshift32(&state) % 0x780);
            s[2] = 0x800 + (xorshift32(&state) % 0xf800);
        }
        if ((iteration % 11) == 0 && length > 4)
            s[3] = 0;
        for (i = 0; i < length; i++) {
            if (s[i] == 0)
                break;
        }
        for (maxlength = 0; maxlength <= 76; maxlength++)
            compare_as_utf8(s, maxlength,
                            0x100000000ULL + iteration * 128 + maxlength);
    }
}

int main(void)
{
    run_length_matrix();
    run_strscpy_matrix();
    run_strncmp_matrix();
    run_utf8size_matrix();
    run_as_utf8_matrix();

    printf("ucs2 differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures == 0 ? 0 : 1;
}
