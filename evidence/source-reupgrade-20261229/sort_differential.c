#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
#include <limits.h>

typedef int (*cmp_func_t)(const void *, const void *);
typedef void (*swap_func_t)(void *, void *, int);
typedef int (*cmp_r_func_t)(const void *, const void *, const void *);
typedef void (*swap_r_func_t)(void *, void *, int, const void *);

typedef void (*sort_fn)(void *, size_t, size_t, cmp_func_t, swap_func_t);
typedef void (*sort_r_fn)(void *, size_t, size_t, cmp_r_func_t, swap_r_func_t, const void *);

extern void sort(void *, size_t, size_t, cmp_func_t, swap_func_t);
extern void sort_nonatomic(void *, size_t, size_t, cmp_func_t, swap_func_t);
extern void sort_r(void *, size_t, size_t, cmp_r_func_t, swap_r_func_t, const void *);
extern void sort_r_nonatomic(void *, size_t, size_t, cmp_r_func_t, swap_r_func_t, const void *);
extern void sort_oracle(void *, size_t, size_t, cmp_func_t, swap_func_t);
extern void sort_nonatomic_oracle(void *, size_t, size_t, cmp_func_t, swap_func_t);
extern void sort_r_oracle(void *, size_t, size_t, cmp_r_func_t, swap_r_func_t, const void *);
extern void sort_r_nonatomic_oracle(void *, size_t, size_t, cmp_r_func_t, swap_r_func_t, const void *);

#define MAX_EVENTS 65536
#define INPUT_BYTES 32768

typedef struct {
    uint64_t av;
    uint64_t bv;
    uint32_t aoff;
    uint32_t boff;
    uint32_t type;
    uint32_t flags;
} Event;

static Event events[MAX_EVENTS];
static Event oracle_events[MAX_EVENTS];
static size_t nevents;
static int event_overflow;
static const unsigned char *current_base;
static size_t current_size;
static int cmp_mode;
static const void *expected_priv;

enum {
    EVENT_CMP = 1,
    EVENT_CMP_R = 2,
    EVENT_SWAP = 3,
    EVENT_SWAP_R = 4,
};

static void record_event(uint32_t type, const void *a, const void *b,
                         uint64_t av, uint64_t bv, uint32_t flags)
{
    if (nevents < MAX_EVENTS) {
        Event *e = &events[nevents];
        e->av = av;
        e->bv = bv;
        e->aoff = (uint32_t)((const unsigned char *)a - current_base);
        e->boff = (uint32_t)((const unsigned char *)b - current_base);
        e->type = type;
        e->flags = flags;
    } else {
        event_overflow = 1;
    }
    nevents++;
}

static uint64_t read_le(const void *p, size_t n)
{
    const unsigned char *b = p;
    uint64_t v = 0;
    if (n > 8) n = 8;
    for (size_t i = 0; i < n; i++) v |= (uint64_t)b[i] << (8 * i);
    return v;
}

static void write_le(void *p, uint64_t v, size_t n)
{
    unsigned char *b = p;
    if (n > 8) n = 8;
    for (size_t i = 0; i < n; i++) b[i] = (unsigned char)(v >> (8 * i));
}

static int cmp_result(uint64_t a, uint64_t b)
{
    if (a > b) return cmp_mode ? INT_MAX : 1;
    if (a < b) return cmp_mode ? INT_MIN : -1;
    return 0;
}

static int cmp_trace(const void *a, const void *b)
{
    uint64_t av = read_le(a, current_size);
    uint64_t bv = read_le(b, current_size);
    record_event(EVENT_CMP, a, b, av, bv, 0);
    return cmp_result(av, bv);
}

static int cmp_r_trace(const void *a, const void *b, const void *priv)
{
    uint64_t av = read_le(a, current_size);
    uint64_t bv = read_le(b, current_size);
    record_event(EVENT_CMP_R, a, b, av, bv, priv == expected_priv ? 0 : 1);
    return cmp_result(av, bv);
}

static void swap_bytes_forward(void *a, void *b, int size)
{
    unsigned char *aa = a, *bb = b;
    for (int i = 0; i < size; i++) {
        unsigned char t = aa[i];
        aa[i] = bb[i];
        bb[i] = t;
    }
}

static void swap_trace(void *a, void *b, int size)
{
    record_event(EVENT_SWAP, a, b, (uint64_t)(uint32_t)size, 0, 0);
    swap_bytes_forward(a, b, size);
}

static void swap_r_trace(void *a, void *b, int size, const void *priv)
{
    record_event(EVENT_SWAP_R, a, b, (uint64_t)(uint32_t)size, 0,
                 priv == expected_priv ? 0 : 1);
    swap_bytes_forward(a, b, size);
}

static void reset_events(const void *base, size_t size)
{
    nevents = 0;
    event_overflow = 0;
    current_base = base;
    current_size = size;
}

static uint64_t pattern_value(unsigned pattern, size_t i, size_t n, uint64_t *state)
{
    switch (pattern) {
    case 0: /* ascending unique */
        return 2 * (uint64_t)i + 4;
    case 1: /* descending unique */
        return 2 * (uint64_t)(n - i) + 4;
    case 2: /* all equal */
        return 42;
    case 3: /* duplicate triples */
        return (uint64_t)(i / 3) * 2;
    case 4: /* low/high sawtooth */
        return (i & 1) ? 0xffff0000u + (uint64_t)i : (uint64_t)i;
    default: /* deterministic xorshift noise */
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        return *state % 257;
    }
}

static void make_input(unsigned char *buf, size_t n, size_t size, unsigned pattern,
                       size_t align_offset)
{
    uint64_t state = 0x9e3779b97f4a7c15ULL ^ ((uint64_t)n << 32) ^
                     ((uint64_t)size << 16) ^ pattern;
    memset(buf, 0xa5, INPUT_BYTES);
    for (size_t i = 0; i < n; i++) {
        unsigned char *elt = buf + align_offset + i * size;
        uint64_t v = pattern_value(pattern, i, n, &state);
        memset(elt, (unsigned char)(0x30 + i * 11 + size), size);
        write_le(elt, v, size);
        for (size_t j = 8; j < size; j++)
            elt[j] = (unsigned char)(elt[j] ^ (0x5a + j + i));
    }
}

typedef void (*invoke_fn)(void *, size_t, size_t);

typedef struct {
    sort_fn plain;
    sort_r_fn r;
    sort_fn plain_nonatomic;
    sort_r_fn r_nonatomic;
} Api;

static void invoke_api(const Api *api, unsigned which, void *base, size_t n, size_t size)
{
    switch (which) {
    case 0:
        api->plain(base, n, size, cmp_trace, NULL);
        break;
    case 1:
        api->r(base, n, size, cmp_r_trace, NULL, expected_priv);
        break;
    case 2:
        api->plain(base, n, size, cmp_trace, swap_trace);
        break;
    case 3:
        api->r(base, n, size, cmp_r_trace, swap_r_trace, expected_priv);
        break;
    case 4:
        api->plain_nonatomic(base, n, size, cmp_trace, NULL);
        break;
    default:
        api->r_nonatomic(base, n, size, cmp_r_trace, swap_r_trace, expected_priv);
        break;
    }
}

static unsigned long long checks;
static int failures;

static void check_one(const Api *oracle, const Api *rust, unsigned which,
                      size_t n, size_t size, unsigned pattern, size_t align_offset,
                      const char *label)
{
    static unsigned char input[INPUT_BYTES], oracle_buf[INPUT_BYTES], rust_buf[INPUT_BYTES];
    size_t used_bytes;
    size_t oracle_nevents;
    int oracle_overflow;

    if (align_offset + n * size > sizeof(input)) return;
    make_input(input, n, size, pattern, align_offset);
    memcpy(oracle_buf, input, sizeof(input));
    memcpy(rust_buf, input, sizeof(input));

    reset_events(oracle_buf + align_offset, size);
    invoke_api(oracle, which, oracle_buf + align_offset, n, size);
    oracle_nevents = nevents;
    oracle_overflow = event_overflow;
    memcpy(oracle_events, events, oracle_nevents < MAX_EVENTS ? oracle_nevents * sizeof(Event) : sizeof(oracle_events));

    reset_events(rust_buf + align_offset, size);
    invoke_api(rust, which, rust_buf + align_offset, n, size);

    checks++;
    used_bytes = n * size;
    if (memcmp(oracle_buf + align_offset, rust_buf + align_offset, used_bytes) != 0 ||
        oracle_nevents != nevents || oracle_overflow != event_overflow ||
        memcmp(oracle_events, events,
               (oracle_nevents < MAX_EVENTS ? oracle_nevents : MAX_EVENTS) * sizeof(Event)) != 0) {
        printf("FAIL %s api=%u n=%zu size=%zu pattern=%u align=%zu oracle_events=%zu rust_events=%zu\n",
               label, which, n, size, pattern, align_offset, oracle_nevents, nevents);
        failures++;
    }
}

int main(void)
{
    static const size_t sizes[] = {1, 2, 3, 4, 5, 7, 8, 12, 16, 24, 32};
    static const size_t subset_sizes[] = {1, 2, 3, 4, 5, 8, 16, 24};
    static const size_t subset_ns[] = {0, 1, 2, 3, 4, 5, 7, 8, 15, 16, 31, 32, 63, 64};
    static const size_t aligns[] = {0, 1, 3, 7};
    Api oracle = {sort_oracle, sort_r_oracle, sort_nonatomic_oracle, sort_r_nonatomic_oracle};
    Api rust = {sort, sort_r, sort_nonatomic, sort_r_nonatomic};
    int priv_cookie = 0x5150;
    expected_priv = &priv_cookie;

    /* Broad default-swap matrix for the two primary APIs. */
    for (cmp_mode = 0; cmp_mode <= 1; cmp_mode++)
        for (unsigned api = 0; api < 2; api++)
            for (size_t si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++)
                for (size_t n = 0; n <= 64; n++)
                    for (unsigned pattern = 0; pattern < 6; pattern++)
                        for (size_t ai = 0; ai < sizeof(aligns) / sizeof(aligns[0]); ai++)
                            check_one(&oracle, &rust, api, n, sizes[si], pattern, aligns[ai], "default-matrix");

    /* Custom callback matrix, including private-data propagation for sort_r. */
    cmp_mode = 0;
    for (unsigned api = 2; api < 4; api++)
        for (size_t si = 0; si < sizeof(subset_sizes) / sizeof(subset_sizes[0]); si++)
            for (size_t ni = 0; ni < sizeof(subset_ns) / sizeof(subset_ns[0]); ni++)
                for (unsigned pattern = 0; pattern < 6; pattern++)
                    for (size_t ai = 0; ai < 2; ai++)
                        check_one(&oracle, &rust, api, subset_ns[ni], subset_sizes[si], pattern, aligns[ai], "custom-matrix");

    /* Deeper heap paths: the broad matrix reaches depth six, while in-tree
       users such as test_sort and exception tables can be much deeper.  These
       exact-oracle comparisons exercise longer parent/backtracking chains
       without multiplying the full matrix by large lengths. */
    {
        static const size_t deep_ns[] = {65, 96, 127, 128, 191, 256, 511, 512};
        static const size_t deep_sizes[] = {4, 12, 16, 24};
        for (unsigned api = 0; api < 2; api++)
            for (size_t si = 0; si < sizeof(deep_sizes) / sizeof(deep_sizes[0]); si++)
                for (size_t ni = 0; ni < sizeof(deep_ns) / sizeof(deep_ns[0]); ni++)
                    for (unsigned pattern = 1; pattern < 6; pattern += 2)
                        for (size_t ai = 0; ai < 2; ai++)
                            check_one(&oracle, &rust, api, deep_ns[ni], deep_sizes[si], pattern, aligns[ai], "deep-heap-matrix");

        static const size_t deep_custom_ns[] = {127, 256, 511};
        static const size_t deep_custom_sizes[] = {4, 12};
        for (unsigned api = 2; api < 4; api++)
            for (size_t si = 0; si < sizeof(deep_custom_sizes) / sizeof(deep_custom_sizes[0]); si++)
                for (size_t ni = 0; ni < sizeof(deep_custom_ns) / sizeof(deep_custom_ns[0]); ni++)
                    check_one(&oracle, &rust, api, deep_custom_ns[ni], deep_custom_sizes[si], 3, 0, "deep-custom-matrix");
    }

    /* Nonempty-scheduling exported variants: active config compiles rescheduling
       away, but symbol-level behavior must remain exact. */
    for (unsigned api = 4; api < 6; api++)
        for (size_t si = 0; si < 4; si++)
            for (size_t ni = 0; ni < 8; ni++)
                for (unsigned pattern = 0; pattern < 3; pattern++)
                    check_one(&oracle, &rust, api, subset_ns[ni], subset_sizes[si], pattern, aligns[si & 1], "nonatomic-matrix");

    /* Upstream explicitly treats size==0 as an empty sort because the
       pre-scaled heap offset is zero.  All entry points must return without
       touching memory or invoking callbacks. */
    for (unsigned api = 0; api < 6; api++)
        for (size_t ni = 0; ni < 4; ni++)
            check_one(&oracle, &rust, api, subset_ns[ni], 0, 0, 0, "zero-size");

    printf("sort differential: checks=%llu failures=%d\n", checks, failures);
    return failures != 0;
}
