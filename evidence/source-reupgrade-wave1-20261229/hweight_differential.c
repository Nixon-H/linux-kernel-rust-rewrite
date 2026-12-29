// SPDX-License-Identifier: GPL-2.0
/* Host-only differential harness for lib/hweight.  Links the renamed pristine
 * oracle object and the genuine Rust object together and compares exact return
 * values across edge, exhaustive low-width, single-bit, complement, structured,
 * and deterministic pseudo-random input classes.  Not part of the kernel build.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

extern unsigned int __sw_hweight32_oracle(unsigned int w);
extern unsigned int __sw_hweight16_oracle(unsigned int w);
extern unsigned int __sw_hweight8_oracle(unsigned int w);
extern unsigned long __sw_hweight64_oracle(uint64_t w);

extern unsigned int __sw_hweight32(unsigned int w);
extern unsigned int __sw_hweight16(unsigned int w);
extern unsigned int __sw_hweight8(unsigned int w);
extern unsigned long __sw_hweight64(uint64_t w);

static uint64_t checks;
static uint64_t failures;

static void check32(uint32_t w)
{
    unsigned int oracle = __sw_hweight32_oracle(w);
    unsigned int rust = __sw_hweight32(w);
    checks++;
    if (oracle != rust) {
        if (failures < 10)
            fprintf(stderr, "hweight32 mismatch w=%#x oracle=%u rust=%u\n", w, oracle, rust);
        failures++;
    }
}

static void check16(uint32_t w)
{
    unsigned int oracle = __sw_hweight16_oracle(w);
    unsigned int rust = __sw_hweight16(w);
    checks++;
    if (oracle != rust) {
        if (failures < 10)
            fprintf(stderr, "hweight16 mismatch w=%#x oracle=%u rust=%u\n", w, oracle, rust);
        failures++;
    }
}

static void check8(uint32_t w)
{
    unsigned int oracle = __sw_hweight8_oracle(w);
    unsigned int rust = __sw_hweight8(w);
    checks++;
    if (oracle != rust) {
        if (failures < 10)
            fprintf(stderr, "hweight8 mismatch w=%#x oracle=%u rust=%u\n", w, oracle, rust);
        failures++;
    }
}

static void check64(uint64_t w)
{
    unsigned long oracle = __sw_hweight64_oracle(w);
    unsigned long rust = __sw_hweight64(w);
    checks++;
    if (oracle != rust) {
        if (failures < 10)
            fprintf(stderr, "hweight64 mismatch w=%#llx oracle=%lu rust=%lu\n",
                    (unsigned long long)w, oracle, rust);
        failures++;
    }
}

static void check_all32(uint32_t w)
{
    check32(w);
    check16(w);
    check8(w);
}

static void fixed_edges(void)
{
    static const uint32_t edges32[] = {
        0u, 1u, 2u, 3u, 0xffu, 0x100u, 0x5555u, 0xaaaau,
        0xffffu, 0x10000u, 0x55555555u, 0xaaaaaaaau, 0x7fffffffu,
        0x80000000u, 0xffff0000u, 0x0000ffffu, 0xffffffffu,
    };
    static const uint64_t edges64[] = {
        0ull, 1ull, 2ull, 3ull, 0xffull, 0x100ull, 0xffffffffull,
        0x100000000ull, 0x5555555555555555ull, 0xaaaaaaaaaaaaaaaaull,
        0x7fffffffffffffffull, 0x8000000000000000ull,
        0xffffffff00000000ull, 0x00000000ffffffffull,
        0xffffffffffffffffull,
    };
    size_t i;

    for (i = 0; i < sizeof(edges32) / sizeof(edges32[0]); i++)
        check_all32(edges32[i]);
    for (i = 0; i < sizeof(edges64) / sizeof(edges64[0]); i++)
        check64(edges64[i]);
}

static void bit_classes(void)
{
    unsigned int bit;

    for (bit = 0; bit < 32; bit++) {
        uint32_t one = 1u << bit;
        check_all32(one);
        check_all32(~one);
        check_all32(one - 1u);
        check_all32(0xffffffffu << bit);
    }
    for (bit = 0; bit < 64; bit++) {
        uint64_t one = 1ull << bit;
        check64(one);
        check64(~one);
        check64(one - 1ull);
        check64(~0ull << bit);
    }
}

static void exhaustive_low16(void)
{
    uint32_t w;

    /* The narrow functions' ABI takes unsigned int.  Exhaust the full low
     * 16-bit input cube for all three width variants, and also exercise the
     * same low bits replicated into high halves so high-bit leakage through
     * upstream's unmasked arithmetic is covered.
     */
    for (w = 0; w <= 0xffff; w++) {
        check_all32(w);
        check16(w << 16);
        check8(w << 24);
        check16((w << 16) | (0xffffu - w));
    }
}

static void deterministic_random(void)
{
    uint32_t x32 = 0x12345678u;
    uint64_t x64 = 0x123456789abcdef0ull;
    int i;

    for (i = 0; i < 500000; i++) {
        x32 ^= x32 << 13;
        x32 ^= x32 >> 17;
        x32 ^= x32 << 5;
        check_all32(x32);

        x64 ^= x64 << 13;
        x64 ^= x64 >> 7;
        x64 ^= x64 << 17;
        check64(x64);
    }
}

int main(void)
{
    fixed_edges();
    bit_classes();
    exhaustive_low16();
    deterministic_random();

    printf("hweight differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures ? EXIT_FAILURE : EXIT_SUCCESS;
}
