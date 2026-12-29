// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/find_bit.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <limits.h>

#define MAX_WORDS 40
#define MAX_EVENTS 8192

typedef unsigned long ul;

struct event {
    int kind;
    ul a, b;
};

static struct event events[MAX_EVENTS];
static size_t nevents;
static int event_overflow;
static struct event oracle_events[MAX_EVENTS];
static size_t oracle_nevents;
static int oracle_event_overflow;
static unsigned long long checks;
static unsigned long long failures;
static uint32_t random_state;
static ul cur_size, cur_start, cur_n, cur_pattern, cur_seed;

static void event_log(int kind, ul a, ul b)
{
    if (nevents < MAX_EVENTS) {
        events[nevents].kind = kind;
        events[nevents].a = a;
        events[nevents].b = b;
    } else {
        event_overflow = 1;
    }
    nevents++;
}

static void events_reset(void)
{
    nevents = 0;
    event_overflow = 0;
}

static void events_snapshot(void)
{
    oracle_nevents = nevents;
    oracle_event_overflow = event_overflow;
    if (oracle_nevents > MAX_EVENTS)
        oracle_nevents = MAX_EVENTS;
    memcpy(oracle_events, events, oracle_nevents * sizeof(events[0]));
}

static void fail(const char *what, unsigned long long a, unsigned long long b)
{
    if (failures < 40)
        fprintf(stderr, "FAIL %s: oracle=%llu rust=%llu size=%lu start=%lu n=%lu pattern=%lu seed=%lu\n", what, a, b, cur_size, cur_start, cur_n, cur_pattern, cur_seed);
    failures++;
}

static void check_u64(const char *what, ul a, ul b)
{
    checks++;
    if (a != b)
        fail(what, a, b);
}

static void check_events(const char *what)
{
    size_t n = nevents < oracle_nevents ? nevents : oracle_nevents;
    size_t i;

    checks++;
    if (event_overflow != oracle_event_overflow || nevents != oracle_nevents) {
        fail(what, (ul)oracle_nevents, (ul)nevents);
        return;
    }
    for (i = 0; i < n; i++) {
        if (events[i].kind != oracle_events[i].kind ||
            events[i].a != oracle_events[i].a ||
            events[i].b != oracle_events[i].b) {
            fail(what, (ul)i, (ul)events[i].kind);
            return;
        }
    }
}

static uint32_t xr32(void)
{
    uint32_t x = random_state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    random_state = x ? x : 0x9e3779b9u;
    return random_state;
}

static void random_reset(void)
{
    random_state = 0x2468ace0u;
}

/* Extern composition required by both objects.  The oracle reaches
 * __sw_hweight64 through x86 ALTERNATIVE inline asm.  That asm does not use a
 * normal C-visible callsite, so a validation stub must not clobber ordinary
 * caller-saved integer registers.  This wrapper saves them around a logging
 * helper; the helper itself is ordinary host C.
 */
static __attribute__((used)) unsigned long sw_hweight64_logged(uint64_t w)
{
    event_log(1, w, 0);
    return (unsigned long)__builtin_popcountll(w);
}

__asm__(
    ".text\n"
    ".globl __sw_hweight64\n"
    ".type __sw_hweight64,@function\n"
    "__sw_hweight64:\n"
    "push %rdx\n"
    "push %rcx\n"
    "push %rsi\n"
    "push %rdi\n"
    "push %r8\n"
    "push %r9\n"
    "push %r10\n"
    "push %r11\n"
    "sub $8, %rsp\n"
    "call sw_hweight64_logged\n"
    "add $8, %rsp\n"
    "pop %r11\n"
    "pop %r10\n"
    "pop %r9\n"
    "pop %r8\n"
    "pop %rdi\n"
    "pop %rsi\n"
    "pop %rcx\n"
    "pop %rdx\n"
    "ret\n"
    ".size __sw_hweight64,.-__sw_hweight64\n"
);

unsigned int __bitmap_weight(const unsigned long *bitmap, unsigned int bits)
{
    unsigned int idx, w = 0;

    event_log(2, bits, 0);
    for (idx = 0; idx < bits; idx++)
        if ((bitmap[idx / 64] >> (idx % 64)) & 1)
            w++;
    return w;
}

uint32_t __get_random_u32_below(uint32_t ceil)
{
    uint32_t x;

    event_log(3, ceil, 0);
    x = xr32();
    return ceil ? x % ceil : 0;
}

/* Oracle-renamed implementation entry points. */
ul _find_first_bit_oracle(const ul *, ul);
ul _find_first_and_bit_oracle(const ul *, const ul *, ul);
ul _find_first_andnot_bit_oracle(const ul *, const ul *, ul);
ul _find_first_and_and_bit_oracle(const ul *, const ul *, const ul *, ul);
ul _find_first_zero_bit_oracle(const ul *, ul);
ul _find_next_bit_oracle(const ul *, ul, ul);
ul __find_nth_bit_oracle(const ul *, ul, ul);
ul __find_nth_and_bit_oracle(const ul *, const ul *, ul, ul);
ul __find_nth_and_andnot_bit_oracle(const ul *, const ul *, const ul *, ul, ul);
ul _find_next_and_bit_oracle(const ul *, const ul *, ul, ul);
ul _find_next_andnot_bit_oracle(const ul *, const ul *, ul, ul);
ul _find_next_or_bit_oracle(const ul *, const ul *, ul, ul);
ul _find_next_zero_bit_oracle(const ul *, ul, ul);
ul _find_last_bit_oracle(const ul *, ul);
ul find_next_clump8_oracle(ul *, const ul *, ul, ul);
ul find_random_bit_oracle(const ul *, ul);

/* Genuine Rust implementation entry points. */
ul _find_first_bit(const ul *, ul);
ul _find_first_and_bit(const ul *, const ul *, ul);
ul _find_first_andnot_bit(const ul *, const ul *, ul);
ul _find_first_and_and_bit(const ul *, const ul *, const ul *, ul);
ul _find_first_zero_bit(const ul *, ul);
ul _find_next_bit(const ul *, ul, ul);
ul __find_nth_bit(const ul *, ul, ul);
ul __find_nth_and_bit(const ul *, const ul *, ul, ul);
ul __find_nth_and_andnot_bit(const ul *, const ul *, const ul *, ul, ul);
ul _find_next_and_bit(const ul *, const ul *, ul, ul);
ul _find_next_andnot_bit(const ul *, const ul *, ul, ul);
ul _find_next_or_bit(const ul *, const ul *, ul, ul);
ul _find_next_zero_bit(const ul *, ul, ul);
ul _find_last_bit(const ul *, ul);
ul find_next_clump8(ul *, const ul *, ul, ul);
ul find_random_bit(const ul *, ul);

static void run_one(const char *what, ul oracle_result, ul rust_result)
{
    check_u64(what, oracle_result, rust_result);
    check_events(what);
}

#define CALL1(oracle_call, rust_call) ({ \
    ul _or, _rr; \
    events_reset(); random_reset(); _or = (oracle_call); events_snapshot(); \
    events_reset(); random_reset(); _rr = (rust_call); \
    run_one(__func__, _or, _rr); \
})

static void compare_unary(const ul *a, const ul *b, const ul *c, ul size, ul start, ul n)
{
    ul orv, rrv;

    events_reset(); random_reset(); orv = _find_first_bit_oracle(a, size); events_snapshot();
    events_reset(); random_reset(); rrv = _find_first_bit(a, size);
    run_one("_find_first_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_first_and_bit_oracle(a, b, size); events_snapshot();
    events_reset(); random_reset(); rrv = _find_first_and_bit(a, b, size);
    run_one("_find_first_and_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_first_andnot_bit_oracle(a, b, size); events_snapshot();
    events_reset(); random_reset(); rrv = _find_first_andnot_bit(a, b, size);
    run_one("_find_first_andnot_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_first_and_and_bit_oracle(a, b, c, size); events_snapshot();
    events_reset(); random_reset(); rrv = _find_first_and_and_bit(a, b, c, size);
    run_one("_find_first_and_and_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_first_zero_bit_oracle(a, size); events_snapshot();
    events_reset(); random_reset(); rrv = _find_first_zero_bit(a, size);
    run_one("_find_first_zero_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_next_bit_oracle(a, size, start); events_snapshot();
    events_reset(); random_reset(); rrv = _find_next_bit(a, size, start);
    run_one("_find_next_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_next_and_bit_oracle(a, b, size, start); events_snapshot();
    events_reset(); random_reset(); rrv = _find_next_and_bit(a, b, size, start);
    run_one("_find_next_and_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_next_andnot_bit_oracle(a, b, size, start); events_snapshot();
    events_reset(); random_reset(); rrv = _find_next_andnot_bit(a, b, size, start);
    run_one("_find_next_andnot_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_next_or_bit_oracle(a, b, size, start); events_snapshot();
    events_reset(); random_reset(); rrv = _find_next_or_bit(a, b, size, start);
    run_one("_find_next_or_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_next_zero_bit_oracle(a, size, start); events_snapshot();
    events_reset(); random_reset(); rrv = _find_next_zero_bit(a, size, start);
    run_one("_find_next_zero_bit", orv, rrv);

    events_reset(); random_reset(); orv = __find_nth_bit_oracle(a, size, n); events_snapshot();
    events_reset(); random_reset(); rrv = __find_nth_bit(a, size, n);
    run_one("__find_nth_bit", orv, rrv);

    events_reset(); random_reset(); orv = __find_nth_and_bit_oracle(a, b, size, n); events_snapshot();
    events_reset(); random_reset(); rrv = __find_nth_and_bit(a, b, size, n);
    run_one("__find_nth_and_bit", orv, rrv);

    events_reset(); random_reset(); orv = __find_nth_and_andnot_bit_oracle(a, b, c, size, n); events_snapshot();
    events_reset(); random_reset(); rrv = __find_nth_and_andnot_bit(a, b, c, size, n);
    run_one("__find_nth_and_andnot_bit", orv, rrv);

    events_reset(); random_reset(); orv = _find_last_bit_oracle(a, size); events_snapshot();
    events_reset(); random_reset(); rrv = _find_last_bit(a, size);
    run_one("_find_last_bit", orv, rrv);
}

static void compare_clump_and_random(const ul *a, ul size, ul offset)
{
    ul clump_o = 0xfeedfacefeedfaceUL, clump_r = 0xfeedfacefeedfaceUL;
    ul orv, rrv;

    events_reset(); random_reset(); orv = find_next_clump8_oracle(&clump_o, a, size, offset); events_snapshot();
    events_reset(); random_reset(); rrv = find_next_clump8(&clump_r, a, size, offset);
    run_one("find_next_clump8 result", orv, rrv);
    check_u64("find_next_clump8 clump", clump_o, clump_r);

    events_reset(); random_reset(); orv = find_random_bit_oracle(a, size); events_snapshot();
    events_reset(); random_reset(); rrv = find_random_bit(a, size);
    run_one("find_random_bit", orv, rrv);
}

static void fill_random(ul *w, uint32_t seed)
{
    uint32_t x = seed;
    size_t i;

    for (i = 0; i < MAX_WORDS; i++) {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        w[i] = ((ul)x << 32) ^ (ul)(x * 0x9e3779b9u) ^ (i * 0x100000001b3UL);
    }
}

static void fill_pattern(ul *w, int pattern, uint32_t seed)
{
    size_t i;

    switch (pattern) {
    case 0:
        for (i = 0; i < MAX_WORDS; i++)
            w[i] = 0;
        break;
    case 1:
        for (i = 0; i < MAX_WORDS; i++)
            w[i] = ~0UL;
        break;
    case 2:
        for (i = 0; i < MAX_WORDS; i++)
            w[i] = (i & 1) ? 0x5555555555555555UL : 0xaaaaaaaaaaaaaaaaUL;
        break;
    default:
        fill_random(w, seed);
        break;
    }
}

static void test_case(ul size, ul start, ul n, int pattern, uint32_t seed)
{
    cur_size = size; cur_start = start; cur_n = n; cur_pattern = (ul)pattern; cur_seed = seed;
    ul a[MAX_WORDS], b[MAX_WORDS], c[MAX_WORDS];

    fill_pattern(a, pattern, seed);
    fill_pattern(b, pattern == 0 ? 1 : pattern + 1, seed ^ 0x51f15eedu);
    fill_pattern(c, pattern == 1 ? 2 : pattern, seed ^ 0xa5a5a5a5u);
    compare_unary(a, b, c, size, start, n);
    compare_clump_and_random(a, size, start);
}

static void exhaustive_small(void)
{
    ul size;

    for (size = 0; size <= 130; size++) {
        int pattern;
        for (pattern = 0; pattern < 4; pattern++) {
            ul start;
            for (start = 0; start <= size + 2; start++) {
                ul n0 = start / 2;
                test_case(size, start, n0, pattern, (uint32_t)(0x1000 + size * 17 + start));
            }
        }
    }
}

static void single_bit_matrix(void)
{
    ul sizes[] = {1, 2, 7, 8, 9, 31, 32, 33, 63, 64, 65, 66, 127, 128, 129, 130, 191, 192, 193, 255, 256, 257, 511, 512, 513};
    size_t si;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        ul size = sizes[si];
        ul positions[16];
        size_t np = 0, pi;

        positions[np++] = 0;
        if (size > 1) positions[np++] = 1;
        if (size > 7) positions[np++] = 7;
        if (size > 8) positions[np++] = 8;
        if (size > 31) positions[np++] = 31;
        if (size > 32) positions[np++] = 32;
        if (size > 63) positions[np++] = 63;
        if (size > 64) positions[np++] = 64;
        if (size > 65) positions[np++] = 65;
        if (size > 2) positions[np++] = size / 2;
        if (size > 1) positions[np++] = size - 1;
        for (pi = 0; pi < np; pi++) {
            if (positions[pi] >= size)
                continue;
            ul a[MAX_WORDS] = {0};
            ul bit = positions[pi];
            ul starts[] = {0, 1, 7, 8, 9, 31, 32, 33, 63, 64, 65, size / 2,
                           size ? size - 1 : 0, size, size + 1};
            size_t sti;

            a[bit / 64] = 1UL << (bit % 64);
            for (sti = 0; sti < sizeof(starts) / sizeof(starts[0]); sti++) {
                ul b[MAX_WORDS], c[MAX_WORDS];
                fill_pattern(b, (int)(pi + 3), (uint32_t)(0x6000 + pi));
                fill_pattern(c, (int)(pi + 4), (uint32_t)(0x7000 + pi));
                cur_size = size; cur_start = starts[sti]; cur_n = pi % (size + 1); cur_pattern = 100 + pi; cur_seed = sti;
                compare_unary(a, b, c, size, starts[sti], pi % (size + 1));
                compare_clump_and_random(a, size, starts[sti]);
            }
        }
    }
}

static void nth_distribution_matrix(void)
{
    ul sizes[] = {0, 1, 63, 64, 65, 127, 128, 129, 192, 193, 511, 512, 513, 1024};
    ul multipliers[] = {0, 1, 2, 3, 7, 63, 64, 65, 1024, ULONG_MAX - 1, ULONG_MAX};
    size_t si, mi;
    ul a[MAX_WORDS], b[MAX_WORDS], c[MAX_WORDS];

    fill_pattern(a, 3, 0xabcdef01u);
    fill_pattern(b, 2, 0);
    fill_pattern(c, 3, 0x12345678u);
    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        for (mi = 0; mi < sizeof(multipliers) / sizeof(multipliers[0]); mi++) {
            ul size = sizes[si];
            ul n = multipliers[mi];
            if (n < 1024 && size)
                n = (n * 1103515245UL + 12345UL) % (size + 2);
            cur_size = size; cur_start = size / 2; cur_n = n; cur_pattern = 200; cur_seed = mi;
            compare_unary(a, b, c, size, size / 2, n);
        }
    }
}

static void random_wide_matrix(void)
{
    ul sizes[] = {131, 190, 191, 192, 193, 254, 255, 256, 257, 318, 319, 320, 321,
                  511, 512, 513, 767, 768, 769, 1023, 1024, 1025};
    ul starts[] = {0, 1, 2, 7, 8, 9, 31, 32, 33, 62, 63, 64, 65, 126, 127, 128, 129, 255, 256, 511, 512, 1023};
    size_t si, sti, rep;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        for (sti = 0; sti < sizeof(starts) / sizeof(starts[0]); sti++) {
            for (rep = 0; rep < 3; rep++) {
                ul size = sizes[si];
                ul start = starts[sti];
                if (start > size + 64)
                    start = size + 1;
                test_case(size, start, (rep * 17 + start) % (size + 3),
                          3 + (int)rep, (uint32_t)(0xabc000 + size * 31 + start + rep));
            }
        }
    }
}

int main(void)
{
    exhaustive_small();
    single_bit_matrix();
    nth_distribution_matrix();
    random_wide_matrix();

    printf("find_bit differential: checks=%llu failures=%llu\n", checks, failures);
    return failures ? 1 : 0;
}
