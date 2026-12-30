// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for lib/iomap_copy.  It executes the exact
 * machine code in the renamed GCC oracle object and genuine Rust object using
 * host memory to stand for aligned MMIO storage.  It compares complete output
 * bytes, input preservation, boundary counts, and canaries; instruction-level
 * MMIO access composition is reviewed separately in the wave evidence.  Not
 * part of the kernel build.
 */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern void __ioread32_copy_oracle(void *to, const void *from, size_t count);
extern void __iowrite64_copy_oracle(void *to, const void *from, size_t count);
extern void __ioread32_copy(void *to, const void *from, size_t count);
extern void __iowrite64_copy(void *to, const void *from, size_t count);

static uint64_t checks;
static uint64_t failures;

static void fail_u64(const char *what, uint64_t tag, uint64_t oracle, uint64_t rust)
{
    if (failures < 30) {
        fprintf(stderr,
                "iomap_copy mismatch: %s tag=%llu oracle=0x%llx rust=0x%llx\n",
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

#define MAX32_UNITS 1050
#define MAX64_UNITS 1050

static void fill32(uint32_t *buf, size_t units, uint32_t *state)
{
    size_t i;

    for (i = 0; i < units; i++)
        buf[i] = xorshift32(state);
}

static void fill64(uint64_t *buf, size_t units, uint32_t *state)
{
    size_t i;

    for (i = 0; i < units; i++) {
        uint64_t hi = xorshift32(state);
        uint64_t lo = xorshift32(state);
        buf[i] = (hi << 32) | lo;
    }
}

static void compare_read32(size_t count, uint32_t *state, uint64_t tag)
{
    static uint32_t src[MAX32_UNITS];
    static uint32_t oracle_before[MAX32_UNITS];
    static uint32_t oracle_dst[MAX32_UNITS];
    static uint32_t rust_dst[MAX32_UNITS];
    size_t i;
    bool same_output = true;
    bool same_input = true;

    fill32(src, MAX32_UNITS, state);
    memcpy(oracle_before, src, sizeof(src));
    memset(oracle_dst, 0xa5, sizeof(oracle_dst));
    memset(rust_dst, 0xa5, sizeof(rust_dst));

    __ioread32_copy_oracle(oracle_dst, src, count);
    __ioread32_copy(rust_dst, src, count);

    for (i = 0; i < MAX32_UNITS; i++) {
        if (oracle_dst[i] != rust_dst[i])
            same_output = false;
        if (src[i] != oracle_before[i])
            same_input = false;
    }

    check_true(same_output, "read32 complete output oracle-rust", tag);
    check_true(same_input, "read32 input preserved", tag);
    for (i = 0; i < count; i++)
        check_equal_u64("read32 copied unit", (tag << 16) | i,
                        oracle_dst[i], src[i]);
    if (count < MAX32_UNITS)
        check_equal_u64("read32 first untouched canary", tag,
                        oracle_dst[count], rust_dst[count]);
}

static void compare_write64(size_t count, uint32_t *state, uint64_t tag)
{
    static uint64_t src[MAX64_UNITS];
    static uint64_t oracle_before[MAX64_UNITS];
    static uint64_t oracle_dst[MAX64_UNITS];
    static uint64_t rust_dst[MAX64_UNITS];
    size_t i;
    bool same_output = true;
    bool same_input = true;

    fill64(src, MAX64_UNITS, state);
    memcpy(oracle_before, src, sizeof(src));
    memset(oracle_dst, 0x5a, sizeof(oracle_dst));
    memset(rust_dst, 0x5a, sizeof(rust_dst));

    __iowrite64_copy_oracle(oracle_dst, src, count);
    __iowrite64_copy(rust_dst, src, count);

    for (i = 0; i < MAX64_UNITS; i++) {
        if (oracle_dst[i] != rust_dst[i])
            same_output = false;
        if (src[i] != oracle_before[i])
            same_input = false;
    }

    check_true(same_output, "write64 complete output oracle-rust", tag);
    check_true(same_input, "write64 input preserved", tag);
    for (i = 0; i < count; i++)
        check_equal_u64("write64 copied unit", (tag << 16) | i,
                        oracle_dst[i], src[i]);
    if (count < MAX64_UNITS)
        check_equal_u64("write64 first untouched canary", tag,
                        oracle_dst[count], rust_dst[count]);
}

int main(void)
{
    static const size_t boundaries[] = {
        0, 1, 2, 3, 4, 5, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64,
        65, 127, 128, 255, 256, 511, 512, 1024,
    };
    uint32_t state = 0xc34a8917u;
    size_t i;
    unsigned int round;

    for (i = 0; i < sizeof(boundaries) / sizeof(boundaries[0]); i++) {
        compare_read32(boundaries[i], &state, i);
        compare_write64(boundaries[i], &state, i);
    }

    for (round = 0; round < 400; round++) {
        size_t count32 = xorshift32(&state) % MAX32_UNITS;
        size_t count64 = xorshift32(&state) % MAX64_UNITS;
        compare_read32(count32, &state, 0x1000 + round);
        compare_write64(count64, &state, 0x2000 + round);
    }

    printf("iomap_copy differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    return failures == 0 ? 0 : 1;
}
