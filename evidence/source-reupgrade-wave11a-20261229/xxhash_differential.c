// Differential host harness: pristine C oracle xxhash.o vs genuine Rust
// port.  Validation-only tooling; neither the harness nor the renamed
// oracle participates in the kernel build.  The unit is a pure zero-extern
// computational object, so the harness links both objects directly.
#include <stdint.h>
#include <stdio.h>
#include <string.h>

struct xxh64_state {
    uint64_t total_len;
    uint64_t v1;
    uint64_t v2;
    uint64_t v3;
    uint64_t v4;
    uint64_t mem64[4];
    uint32_t memsize;
    uint32_t padding;
};

// rust port symbols
extern uint32_t xxh32(const void *input, size_t len, uint32_t seed);
extern uint64_t xxh64(const void *input, size_t len, uint64_t seed);
extern void xxh64_reset(struct xxh64_state *state, uint64_t seed);
extern int xxh64_update(struct xxh64_state *state, const void *input, size_t len);
extern uint64_t xxh64_digest(const struct xxh64_state *state);

// oracle symbols (renamed by objcopy)
extern uint32_t xxh32_oracle(const void *input, size_t len, uint32_t seed);
extern uint64_t xxh64_oracle(const void *input, size_t len, uint64_t seed);
extern void xxh64_reset_oracle(struct xxh64_state *state, uint64_t seed);
extern int xxh64_update_oracle(struct xxh64_state *state, const void *input, size_t len);
extern uint64_t xxh64_digest_oracle(const struct xxh64_state *state);

static unsigned long long checks;
static unsigned long long failures;

static void check_int(const char *what, unsigned long long oracle, unsigned long long rust)
{
    checks++;
    if (oracle != rust) {
        failures++;
        if (failures < 30)
            printf("FAIL %s: oracle=%llu rust=%llu\n", what, oracle, rust);
    }
}

static void check_mem(const char *what, const void *oracle, const void *rust, size_t n)
{
    checks++;
    if (memcmp(oracle, rust, n) != 0) {
        failures++;
        if (failures < 30) {
            const unsigned char *a = oracle, *b = rust;
            printf("FAIL %s: memory differs:", what);
            for (size_t i = 0; i < n; i++)
                if (a[i] != b[i])
                    printf(" [%zu]%02x!=%02x", i, a[i], b[i]);
            printf("\n");
        }
    }
}

// 300 bytes of deterministic input material, deliberately offset-usable for
// unaligned access matrix entries
static uint8_t data[512];

static void fill(void)
{
    uint32_t x = 0xdeadbeefu;
    for (size_t i = 0; i < sizeof(data); i++) {
        x = x * 1664525u + 1013904223u;
        data[i] = (uint8_t)(x >> 24);
    }
}

int main(void)
{
    fill();

    // 1. one-shot hashes: full length matrix over block boundaries, byte
    //    tails, unaligned base offsets, and seed matrix
    static const uint32_t seeds32[] = { 0, 1, 2654435761u, 0xffffffffu, 12345 };
    static const uint64_t seeds64[] = { 0, 1, 11400714785074694791ull, 0xffffffffffffffffull, 42 };
    for (size_t off = 0; off < 8; off++) {
        for (size_t len = 0; len <= 130; len++) {
            for (size_t si = 0; si < sizeof(seeds32) / sizeof(seeds32[0]); si++)
                check_int("xxh32", xxh32_oracle(data + off, len, seeds32[si]),
                          xxh32(data + off, len, seeds32[si]));
            for (size_t si = 0; si < sizeof(seeds64) / sizeof(seeds64[0]); si++)
                check_int("xxh64", (unsigned long long)xxh64_oracle(data + off, len, seeds64[si]),
                          (unsigned long long)xxh64(data + off, len, seeds64[si]));
        }
    }

    // large lengths crossing many 32-byte blocks
    for (size_t len = 128; len <= 512; len += 17) {
        check_int("xxh32 big", xxh32_oracle(data, len, 7), xxh32(data, len, 7));
        check_int("xxh64 big", (unsigned long long)xxh64_oracle(data, len, 7),
                  (unsigned long long)xxh64(data, len, 7));
    }

    // 2. reset image: full 80-byte object comparison including padding
    for (size_t si = 0; si < sizeof(seeds64) / sizeof(seeds64[0]); si++) {
        struct xxh64_state o, r;
        memset(&o, 0xa5, sizeof(o));
        memset(&r, 0xa5, sizeof(r));
        xxh64_reset_oracle(&o, seeds64[si]);
        xxh64_reset(&r, seeds64[si]);
        check_mem("xxh64_reset image", &o, &r, sizeof(o));
    }

    // 3. streaming update/digest: chunked feeding matrix vs oracle, plus
    //    streaming-vs-oneshot equivalence inside each implementation
    static const size_t chunksets[][4] = {
        { 1, 0, 0, 0 }, { 7, 0, 0, 0 }, { 16, 0, 0, 0 }, { 32, 0, 0, 0 },
        { 33, 0, 0, 0 }, { 1, 32, 1, 0 }, { 5, 27, 64, 3 }, { 100, 1, 40, 0 },
        { 31, 31, 31, 31 }, { 13, 90, 2, 25 },
    };
    for (size_t total = 0; total <= 130; total++) {
        for (size_t cs = 0; cs < sizeof(chunksets) / sizeof(chunksets[0]); cs++) {
            struct xxh64_state so, sr;
            memset(&so, 0, sizeof(so));
            memset(&sr, 0, sizeof(sr));
            xxh64_reset_oracle(&so, 99);
            xxh64_reset(&sr, 99);
            size_t pos = 0;
            int ci = 0;
            while (pos < total) {
                size_t chunk = chunksets[cs][ci % 4];
                ci++;
                if (!chunk)
                    chunk = 1;
                if (chunk > total - pos)
                    chunk = total - pos;
                int ro = xxh64_update_oracle(&so, data + pos, chunk);
                int rr = xxh64_update(&sr, data + pos, chunk);
                check_int("update ret", (unsigned int)ro, (unsigned int)rr);
                // full state image after every chunk, padding included
                check_mem("update state", &so, &sr, sizeof(so));
                pos += chunk;
            }
            check_int("digest", (unsigned long long)xxh64_digest_oracle(&so),
                      (unsigned long long)xxh64_digest(&sr));
            // streaming digest must equal one-shot in each implementation
            check_int("oracle stream==oneshot", (unsigned long long)xxh64_oracle(data, total, 99),
                      (unsigned long long)xxh64_digest_oracle(&so));
            check_int("rust stream==oneshot", (unsigned long long)xxh64(data, total, 99),
                      (unsigned long long)xxh64_digest(&sr));
        }
    }

    // 4. NULL-input error contract of xxh64_update, and zero-length update
    {
        struct xxh64_state so, sr;
        xxh64_reset_oracle(&so, 5);
        xxh64_reset(&sr, 5);
        check_int("null update ret", (unsigned int)xxh64_update_oracle(&so, (const void *)0, 3),
                  (unsigned int)xxh64_update(&sr, (const void *)0, 3));
        check_mem("null update state", &so, &sr, sizeof(so));
        check_int("zero update ret", (unsigned int)xxh64_update_oracle(&so, data, 0),
                  (unsigned int)xxh64_update(&sr, data, 0));
        check_mem("zero update state", &so, &sr, sizeof(so));
    }

    printf("xxhash differential: %llu checks, %llu failures\n", checks, failures);
    return failures ? 1 : 0;
}
