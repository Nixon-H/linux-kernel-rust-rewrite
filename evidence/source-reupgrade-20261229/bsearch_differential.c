#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
#include <limits.h>

typedef int (*cmp_func_t)(const void *, const void *);
extern void *bsearch(const void *, const void *, size_t, size_t, cmp_func_t);
extern void *bsearch_oracle(const void *, const void *, size_t, size_t, cmp_func_t);

static const unsigned char *current_base;
static size_t current_size;
static size_t trace[128];
static size_t trace_len;
static int cmp_mode;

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

static int cmp_u64_trace(const void *key, const void *elt)
{
    uint64_t k = *(const uint64_t *)key;
    uint64_t v = read_le(elt, current_size);
    if (trace_len < sizeof(trace) / sizeof(trace[0]))
        trace[trace_len] = (size_t)((const unsigned char *)elt - current_base);
    trace_len++;
    if (k > v) return cmp_mode ? INT_MAX : 1;
    if (k < v) return cmp_mode ? INT_MIN : -1;
    return 0;
}

static int cmp_const(const void *key, const void *elt)
{
    (void)key;
    if (trace_len < sizeof(trace) / sizeof(trace[0]))
        trace[trace_len] = (size_t)((const unsigned char *)elt - current_base);
    trace_len++;
    return cmp_mode;
}

typedef void *(*bsearch_fn)(const void *, const void *, size_t, size_t, cmp_func_t);

static int run_one(bsearch_fn fn, const void *key, const void *base, size_t num, size_t size,
                   cmp_func_t cmp, ptrdiff_t *ret_off, size_t *out_len, size_t *out_trace)
{
    memset(trace, 0, sizeof(trace));
    trace_len = 0;
    current_base = base;
    current_size = size;
    void *r = fn(key, base, num, size, cmp);
    *ret_off = r ? (ptrdiff_t)((const unsigned char *)r - (const unsigned char *)base) : -1;
    *out_len = trace_len;
    memcpy(out_trace, trace, sizeof(trace));
    return 0;
}

static int failures;
static unsigned long long checks;

static void check_case(const char *label, const void *key, const void *base, size_t num, size_t size,
                       cmp_func_t cmp)
{
    ptrdiff_t ro, rr;
    size_t lo, lr, to[128], tr[128];
    run_one(bsearch_oracle, key, base, num, size, cmp, &ro, &lo, to);
    run_one(bsearch, key, base, num, size, cmp, &rr, &lr, tr);
    checks++;
    if (ro != rr || lo != lr || memcmp(to, tr, sizeof(to)) != 0) {
        printf("FAIL %s: oracle off=%ld len=%zu rust off=%ld len=%zu\n", label, (long)ro, lo, (long)rr, lr);
        failures++;
    }
}

int main(void)
{
    static unsigned char buf[4096];
    static const size_t sizes[] = {0, 1, 2, 3, 4, 7, 8, 12, 16, 24, 32};
    uint64_t key;

    for (size_t smode = 0; smode < 2; smode++) {
        cmp_mode = (int)smode;
        for (size_t si = 1; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
            size_t size = sizes[si];
            for (size_t n = 1; n <= 129; n++) {
                if (n * size > sizeof(buf)) break;
                memset(buf, 0, sizeof(buf));
                for (size_t i = 0; i < n; i++) write_le(buf + i * size, 2 * i + 4, size);
                for (uint64_t k = 0; k < 2 * n + 8 && k < 280; k++) {
                    key = k;
                    check_case("unique", &key, buf, n, size, cmp_u64_trace);
                }
            }
        }
    }

    /* Duplicate-heavy arrays: equality may terminate at different positions if
       the probe ordering deviates, so exact return identity and probe traces matter. */
    current_size = 8;
    for (size_t n = 1; n <= 256; n++) {
        memset(buf, 0, sizeof(buf));
        for (size_t i = 0; i < n; i++) write_le(buf + i * 8, (i / 3) * 2, 8);
        for (uint64_t k = 0; k < 180; k++) {
            key = k;
            check_case("duplicates", &key, buf, n, 8, cmp_u64_trace);
        }
    }

    /* Degenerate zero-sized elements are outside meaningful array ordering but
       terminate in the upstream state machine.  Constant comparator signs check
       the exact positive/negative num-update ordering without memory traffic. */
    key = 0;
    for (size_t n = 0; n <= 64; n++) {
        cmp_mode = 1; check_case("zero-positive", &key, buf, n, 0, cmp_const);
        cmp_mode = -1; check_case("zero-negative", &key, buf, n, 0, cmp_const);
        cmp_mode = 0; check_case("zero-equal", &key, buf, n, 0, cmp_const);
    }

    /* num == 0 must not invoke the comparator even for a null base. */
    key = 1;
    cmp_mode = 0;
    check_case("empty-null-base", &key, NULL, 0, 8, cmp_const);

    printf("bsearch differential: checks=%llu failures=%d\n", checks, failures);
    return failures != 0;
}
