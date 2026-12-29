// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for lib/math/int_pow, int_sqrt, and gcd.
 * It executes the renamed pristine C oracle objects and genuine Rust objects
 * across edge, structured, high-bit, wrapping, duplicate-factor, and
 * deterministic pseudo-random inputs.  For gcd it also forces the active
 * no-jump-label static-key enabled counter through positive, zero, and
 * negative states so both upstream algorithm branches are compared.
 * Validation-only tooling; not part of the kernel build.
 */
#include <limits.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

extern uint64_t int_pow_oracle(uint64_t base, unsigned int exp);
extern uint64_t int_pow(uint64_t base, unsigned int exp);
extern unsigned long int_sqrt_oracle(unsigned long x);
extern unsigned long int_sqrt(unsigned long x);
extern unsigned long gcd_oracle(unsigned long a, unsigned long b);
extern unsigned long gcd(unsigned long a, unsigned long b);

struct static_key_true_active {
    int counter;
};

extern struct static_key_true_active efficient_ffs_key_oracle;
extern struct static_key_true_active efficient_ffs_key;

static uint64_t pow_checks;
static uint64_t pow_failures;
static uint64_t sqrt_checks;
static uint64_t sqrt_failures;
static uint64_t gcd_checks;
static uint64_t gcd_failures;

static void check_pow(uint64_t base, unsigned int exp)
{
    uint64_t oracle = int_pow_oracle(base, exp);
    uint64_t rust = int_pow(base, exp);
    pow_checks++;
    if (oracle != rust) {
        if (pow_failures < 20)
            fprintf(stderr, "int_pow mismatch base=%llu exp=%u oracle=%llu rust=%llu\n",
                    (unsigned long long)base, exp,
                    (unsigned long long)oracle, (unsigned long long)rust);
        pow_failures++;
    }
}

static void check_sqrt(unsigned long x)
{
    unsigned long oracle = int_sqrt_oracle(x);
    unsigned long rust = int_sqrt(x);
    sqrt_checks++;
    if (oracle != rust) {
        if (sqrt_failures < 20)
            fprintf(stderr, "int_sqrt mismatch x=%lu oracle=%lu rust=%lu\n",
                    x, oracle, rust);
        sqrt_failures++;
    }
}

static void check_gcd_pair(unsigned long a, unsigned long b)
{
    unsigned long oracle = gcd_oracle(a, b);
    unsigned long rust = gcd(a, b);
    gcd_checks++;
    if (oracle != rust) {
        if (gcd_failures < 20)
            fprintf(stderr, "gcd mismatch a=%lu b=%lu oracle=%lu rust=%lu\n",
                    a, b, oracle, rust);
        gcd_failures++;
    }
}

static uint64_t rng_state = 0x243f6a8885a308d3ULL;

static uint64_t rnd64(void)
{
    uint64_t x = rng_state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    rng_state = x;
    return x * 0x2545f4914f6cdd1dULL;
}

static void test_int_pow(void)
{
    static const uint64_t bases[] = {
        0, 1, 2, 3, 5, 10, 16, 255, 256, 65535, 65536,
        0x100000000ULL, 0xffffffffULL, 0x100000001ULL,
        0x7fffffffffffffffULL, 0x8000000000000000ULL,
        0xffffffffffffffffULL, 0x5555555555555555ULL,
        0xaaaaaaaaaaaaaaaaULL, 0x0123456789abcdefULL,
        0xfedcba9876543210ULL, 0xdeadbeeff00d1234ULL,
    };
    size_t i;
    unsigned int exp;

    for (i = 0; i < sizeof(bases) / sizeof(bases[0]); i++) {
        for (exp = 0; exp <= 70; exp++)
            check_pow(bases[i], exp);
        check_pow(bases[i], 127);
        check_pow(bases[i], 128);
        check_pow(bases[i], 255);
        check_pow(bases[i], 256);
        check_pow(bases[i], UINT32_MAX);
    }
    for (i = 0; i < 200000; i++)
        check_pow(rnd64(), (unsigned int)rnd64());
}

static void test_int_sqrt(void)
{
    unsigned int bit;
    unsigned long delta;

    for (bit = 0; bit < sizeof(unsigned long) * 8; bit++) {
        unsigned long power = 1UL << bit;
        for (delta = 0; delta < 5; delta++) {
            check_sqrt(power + delta);
            check_sqrt(power - delta);
            check_sqrt(power + (power >> 1) + delta);
        }
    }
    check_sqrt(0);
    check_sqrt(1);
    check_sqrt(2);
    check_sqrt(3);
    check_sqrt(ULONG_MAX);
    check_sqrt(ULONG_MAX - 1);
    check_sqrt(0xffffffff00000000UL);
    check_sqrt(0xfffffffeffffffffUL);
    check_sqrt(0x4000000000000000UL);
    check_sqrt(0x3fffffffffffffffUL);

    rng_state = 0x452821e38d01377bULL;
    for (unsigned int i = 0; i < 200000; i++) {
        unsigned long x = (unsigned long)rnd64();
        if (i & 1)
            x &= (1UL << (rnd64() & 63)) - 1;
        check_sqrt(x);
    }
}

static void test_gcd_inputs_for_key_state(void)
{
    static const unsigned long structured[] = {
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 24, 32, 48, 64,
        81, 96, 105, 107, 255, 256, 257, 1024, 4095, 4096,
        65535, 65536, 65537, 0x100000000UL, 0xffffffffUL,
        0x100000001UL, 0x7fffffffffffffffUL, 0x8000000000000000UL,
        0xffffffffffffffffUL, 0x5555555555555555UL, 0xaaaaaaaaaaaaaaaaUL,
        0x0123456789abcdefUL, 0xfedcba9876543210UL,
    };
    size_t i, j;
    unsigned int bita, bitb;

    for (i = 0; i < sizeof(structured) / sizeof(structured[0]); i++) {
        for (j = 0; j < sizeof(structured) / sizeof(structured[0]); j++)
            check_gcd_pair(structured[i], structured[j]);
    }

    for (bita = 0; bita < 64; bita += 5) {
        for (bitb = 0; bitb < 64; bitb += 7)
            check_gcd_pair(1UL << bita, 1UL << bitb);
    }

    for (i = 0; i < 4096; i++) {
        unsigned long common = (unsigned long)(rnd64() | 1);
        unsigned long left = common * (unsigned long)((rnd64() & 0xffff) | 1);
        unsigned long right = common * (unsigned long)((rnd64() & 0xffff) | 1);
        check_gcd_pair(left, right);
        check_gcd_pair(right, left);
    }

    for (i = 0; i < 45000; i++) {
        unsigned long a = (unsigned long)rnd64();
        unsigned long b = (unsigned long)rnd64();
        if (i & 1)
            a <<= (rnd64() & 7);
        if (i & 2)
            b <<= (rnd64() & 7);
        check_gcd_pair(a, b);
    }
}

static void test_gcd(void)
{
    static const int states[] = { 1, 0, -1, 2 };
    size_t i;

    for (i = 0; i < sizeof(states) / sizeof(states[0]); i++) {
        efficient_ffs_key_oracle.counter = states[i];
        efficient_ffs_key.counter = states[i];
        rng_state = 0x13198a2e03707344ULL + (uint64_t)i * 0xabcdefULL;
        test_gcd_inputs_for_key_state();
    }

    efficient_ffs_key_oracle.counter = 1;
    efficient_ffs_key.counter = 1;
}

int main(void)
{
    test_int_pow();
    test_int_sqrt();
    test_gcd();

    printf("int_pow differential: checks=%llu failures=%llu\n",
           (unsigned long long)pow_checks, (unsigned long long)pow_failures);
    printf("int_sqrt differential: checks=%llu failures=%llu\n",
           (unsigned long long)sqrt_checks, (unsigned long long)sqrt_failures);
    printf("gcd differential: checks=%llu failures=%llu\n",
           (unsigned long long)gcd_checks, (unsigned long long)gcd_failures);
    printf("math differential total: checks=%llu failures=%llu\n",
           (unsigned long long)(pow_checks + sqrt_checks + gcd_checks),
           (unsigned long long)(pow_failures + sqrt_failures + gcd_failures));
    return (pow_failures || sqrt_failures || gcd_failures) ? 1 : 0;
}
