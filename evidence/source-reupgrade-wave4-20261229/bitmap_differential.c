// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for Linux lib/bitmap.c oracle vs genuine Rust.
 * Validation-only; not part of the kernel build.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <limits.h>

#define MAX_WORDS 40
#define MAX_EVENTS 16384
#define MAX_ALLOCS 1024

typedef unsigned long ul;
typedef uint32_t u32;

struct event {
    int kind;
    ul a, b, c;
};

static struct event events[MAX_EVENTS];
static struct event oracle_events[MAX_EVENTS];
static size_t nevents, oracle_nevents, oracle_nevents_total;
static int event_overflow, oracle_event_overflow;
static unsigned long long checks;
static unsigned long long failures;
static ul cur_size, cur_aux1, cur_aux2, cur_pattern, cur_seed;
static int force_kmalloc_failure;
static int force_devm_failure;

static void event_log(int kind, ul a, ul b, ul c)
{
    if (nevents < MAX_EVENTS) {
        events[nevents].kind = kind;
        events[nevents].a = a;
        events[nevents].b = b;
        events[nevents].c = c;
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
    oracle_nevents_total = nevents;
    oracle_event_overflow = event_overflow;
    oracle_nevents = nevents;
    if (oracle_nevents > MAX_EVENTS)
        oracle_nevents = MAX_EVENTS;
    memcpy(oracle_events, events, oracle_nevents * sizeof(events[0]));
}

static void fail(const char *what, unsigned long long a, unsigned long long b)
{
    if (failures < 60)
        fprintf(stderr,
                "FAIL %s: oracle=%llu rust=%llu size=%lu aux1=%lu aux2=%lu pattern=%lu seed=%lu\n",
                what, a, b, cur_size, cur_aux1, cur_aux2, cur_pattern, cur_seed);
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
    if (event_overflow != oracle_event_overflow || nevents != oracle_nevents_total) {
        fail(what, (ul)oracle_nevents_total, (ul)nevents);
        return;
    }
    for (i = 0; i < n; i++) {
        if (events[i].kind != oracle_events[i].kind ||
            events[i].a != oracle_events[i].a ||
            events[i].b != oracle_events[i].b ||
            events[i].c != oracle_events[i].c) {
            fail(what, (ul)i, (ul)(events[i].kind ^ oracle_events[i].kind));
            return;
        }
    }
}

static int test_bit_host(ul bit, const ul *addr)
{
    return (int)((addr[bit / 64] >> (bit % 64)) & 1);
}

/* Extern scan composition used by both implementations. */
unsigned long _find_next_bit(const unsigned long *addr, unsigned long size,
                             unsigned long offset)
{
    unsigned long bit;

    event_log(10, size, offset, 0);
    if (offset >= size)
        return size;
    for (bit = offset; bit < size; bit++)
        if (test_bit_host(bit, addr))
            return bit;
    return size;
}

unsigned long _find_next_zero_bit(const unsigned long *addr, unsigned long size,
                                  unsigned long offset)
{
    unsigned long bit;

    event_log(11, size, offset, 0);
    if (offset >= size)
        return size;
    for (bit = offset; bit < size; bit++)
        if (!test_bit_host(bit, addr))
            return bit;
    return size;
}

unsigned long _find_last_bit(const unsigned long *addr, unsigned long size)
{
    unsigned long bit;

    event_log(12, size, 0, 0);
    for (bit = size; bit > 0; bit--)
        if (test_bit_host(bit - 1, addr))
            return bit - 1;
    return size;
}

unsigned long __find_nth_bit(const unsigned long *addr, unsigned long size,
                             unsigned long n)
{
    unsigned long bit, seen = 0;

    event_log(13, size, n, 0);
    for (bit = 0; bit < size; bit++) {
        if (test_bit_host(bit, addr)) {
            if (seen == n)
                return bit;
            seen++;
        }
    }
    return size;
}

/* The oracle reaches __sw_hweight64 through x86 ALTERNATIVE inline asm.  Keep
 * all ordinary caller-saved integer registers intact around the logging host
 * helper so the oracle executes under the same register contract.
 */
static __attribute__((used)) unsigned long sw_hweight64_logged(uint64_t w)
{
    event_log(1, w, 0, 0);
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

void *memmove(void *dest, const void *src, size_t n)
{
    unsigned char *d = dest;
    const unsigned char *s = src;
    size_t i;

    event_log(2, (ul)n, 0, 0);
    if (d == s || n == 0)
        return dest;
    if ((ul)(uintptr_t)d < (ul)(uintptr_t)s) {
        for (i = 0; i < n; i++)
            d[i] = s[i];
    } else {
        for (i = n; i > 0; i--)
            d[i - 1] = s[i - 1];
    }
    return dest;
}

struct alloc_rec {
    void *user;
    void *base;
    int active;
};
static struct alloc_rec allocs[MAX_ALLOCS];

static void alloc_register(void *base, void *user)
{
    size_t i;

    for (i = 0; i < MAX_ALLOCS; i++) {
        if (!allocs[i].active) {
            allocs[i].base = base;
            allocs[i].user = user;
            allocs[i].active = 1;
            return;
        }
    }
    fprintf(stderr, "allocation tracking overflow\n");
    failures++;
}

static struct alloc_rec *alloc_find(const void *user)
{
    size_t i;

    for (i = 0; i < MAX_ALLOCS; i++)
        if (allocs[i].active && allocs[i].user == user)
            return &allocs[i];
    return NULL;
}

static void *kmalloc_common(size_t size, unsigned int flags, int node, int node_kind)
{
    void *base;
    ul *user;

    event_log(node_kind ? 4 : 3, (ul)size, (ul)flags, (ul)(uint32_t)node);
    if (force_kmalloc_failure || size > (1UL << 20))
        return NULL;
    base = malloc(size + 32);
    if (!base)
        return NULL;
    user = (ul *)((uintptr_t)base + 16);
    user[-1] = 0x626d61706d616769UL;
    alloc_register(base, user);
    return user;
}

void *__kmalloc_noprof(size_t size, unsigned int flags)
{
    return kmalloc_common(size, flags, 0, 0);
}

void *__kmalloc_node_noprof(size_t size, unsigned int flags, int node)
{
    return kmalloc_common(size, flags, node, 1);
}

void kfree(const void *ptr)
{
    struct alloc_rec *rec;

    event_log(5, 0, 0, 0);
    if (!ptr)
        return;
    rec = alloc_find(ptr);
    if (!rec) {
        fprintf(stderr, "kfree of unknown pointer\n");
        failures++;
        return;
    }
    rec->active = 0;
    free(rec->base);
}

static void sweep_allocations(void)
{
    size_t i;

    for (i = 0; i < MAX_ALLOCS; i++) {
        if (allocs[i].active) {
            allocs[i].active = 0;
            free(allocs[i].base);
        }
    }
}

static ul name_hash(const char *s)
{
    ul h = 1469598103934665603UL;

    while (*s) {
        h ^= (unsigned char)*s++;
        h *= 1099511628211UL;
    }
    return h;
}

int __devm_add_action(void *dev, void (*action)(void *), void *data,
                      const char *name)
{
    (void)dev;
    (void)action;
    (void)data;
    event_log(6, name_hash(name), (ul)(force_devm_failure != 0), 0);
    return force_devm_failure ? -12 : 0;
}

/* Oracle-renamed exports. */
_Bool __bitmap_equal_oracle(const ul *, const ul *, unsigned int);
_Bool __bitmap_or_equal_oracle(const ul *, const ul *, const ul *, unsigned int);
void __bitmap_complement_oracle(ul *, const ul *, unsigned int);
void __bitmap_shift_right_oracle(ul *, const ul *, unsigned int, unsigned int);
void __bitmap_shift_left_oracle(ul *, const ul *, unsigned int, unsigned int);
void bitmap_cut_oracle(ul *, const ul *, unsigned int, unsigned int, unsigned int);
_Bool __bitmap_and_oracle(ul *, const ul *, const ul *, unsigned int);
void __bitmap_or_oracle(ul *, const ul *, const ul *, unsigned int);
void __bitmap_xor_oracle(ul *, const ul *, const ul *, unsigned int);
_Bool __bitmap_andnot_oracle(ul *, const ul *, const ul *, unsigned int);
void __bitmap_replace_oracle(ul *, const ul *, const ul *, const ul *, unsigned int);
_Bool __bitmap_intersects_oracle(const ul *, const ul *, unsigned int);
_Bool __bitmap_subset_oracle(const ul *, const ul *, unsigned int);
unsigned int __bitmap_weight_oracle(const ul *, unsigned int);
unsigned int __bitmap_weight_and_oracle(const ul *, const ul *, unsigned int);
unsigned int __bitmap_weight_andnot_oracle(const ul *, const ul *, unsigned int);
unsigned int __bitmap_weighted_or_oracle(ul *, const ul *, const ul *, unsigned int);
unsigned int __bitmap_weighted_xor_oracle(ul *, const ul *, const ul *, unsigned int);
void __bitmap_set_oracle(ul *, unsigned int, int);
void __bitmap_clear_oracle(ul *, unsigned int, int);
ul bitmap_find_next_zero_area_off_oracle(ul *, ul, ul, unsigned int, ul, ul);
int bitmap_bitremap_oracle(int, const ul *, const ul *, int);
void bitmap_remap_oracle(ul *, const ul *, const ul *, const ul *, unsigned int);
ul *bitmap_alloc_oracle(unsigned int, unsigned int);
ul *bitmap_zalloc_oracle(unsigned int, unsigned int);
ul *bitmap_alloc_node_oracle(unsigned int, unsigned int, int);
ul *bitmap_zalloc_node_oracle(unsigned int, unsigned int, int);
void bitmap_free_oracle(const ul *);
ul *devm_bitmap_alloc_oracle(void *, unsigned int, unsigned int);
ul *devm_bitmap_zalloc_oracle(void *, unsigned int, unsigned int);
void bitmap_from_arr32_oracle(ul *, const u32 *, unsigned int);
void bitmap_to_arr32_oracle(u32 *, const ul *, unsigned int);

/* Genuine Rust exports. */
_Bool __bitmap_equal(const ul *, const ul *, unsigned int);
_Bool __bitmap_or_equal(const ul *, const ul *, const ul *, unsigned int);
void __bitmap_complement(ul *, const ul *, unsigned int);
void __bitmap_shift_right(ul *, const ul *, unsigned int, unsigned int);
void __bitmap_shift_left(ul *, const ul *, unsigned int, unsigned int);
void bitmap_cut(ul *, const ul *, unsigned int, unsigned int, unsigned int);
_Bool __bitmap_and(ul *, const ul *, const ul *, unsigned int);
void __bitmap_or(ul *, const ul *, const ul *, unsigned int);
void __bitmap_xor(ul *, const ul *, const ul *, unsigned int);
_Bool __bitmap_andnot(ul *, const ul *, const ul *, unsigned int);
void __bitmap_replace(ul *, const ul *, const ul *, const ul *, unsigned int);
_Bool __bitmap_intersects(const ul *, const ul *, unsigned int);
_Bool __bitmap_subset(const ul *, const ul *, unsigned int);
unsigned int __bitmap_weight(const ul *, unsigned int);
unsigned int __bitmap_weight_and(const ul *, const ul *, unsigned int);
unsigned int __bitmap_weight_andnot(const ul *, const ul *, unsigned int);
unsigned int __bitmap_weighted_or(ul *, const ul *, const ul *, unsigned int);
unsigned int __bitmap_weighted_xor(ul *, const ul *, const ul *, unsigned int);
void __bitmap_set(ul *, unsigned int, int);
void __bitmap_clear(ul *, unsigned int, int);
ul bitmap_find_next_zero_area_off(ul *, ul, ul, unsigned int, ul, ul);
int bitmap_bitremap(int, const ul *, const ul *, int);
void bitmap_remap(ul *, const ul *, const ul *, const ul *, unsigned int);
ul *bitmap_alloc(unsigned int, unsigned int);
ul *bitmap_zalloc(unsigned int, unsigned int);
ul *bitmap_alloc_node(unsigned int, unsigned int, int);
ul *bitmap_zalloc_node(unsigned int, unsigned int, int);
void bitmap_free(const ul *);
ul *devm_bitmap_alloc(void *, unsigned int, unsigned int);
ul *devm_bitmap_zalloc(void *, unsigned int, unsigned int);
void bitmap_from_arr32(ul *, const u32 *, unsigned int);
void bitmap_to_arr32(u32 *, const ul *, unsigned int);

static ul ga[MAX_WORDS], gb[MAX_WORDS], gc[MAX_WORDS];
static ul oa[MAX_WORDS], ob[MAX_WORDS], oc[MAX_WORDS];
static ul ra[MAX_WORDS], rb[MAX_WORDS], rc[MAX_WORDS];
static ul odst[MAX_WORDS], rdst[MAX_WORDS];

static void fill_random_words(ul *w, uint32_t seed)
{
    uint32_t x = seed ? seed : 0x9e3779b9u;
    size_t i;

    for (i = 0; i < MAX_WORDS; i++) {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        w[i] = ((ul)x << 32) ^ (ul)(x * 0x9e3779b9u) ^ (i * 0x100000001b3UL);
    }
}

static void fill_pattern(ul *w, int pattern, ul bits, uint32_t seed)
{
    size_t i;
    ul bit;

    switch (pattern & 7) {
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
    case 4:
        fill_random_words(w, seed ^ 0x44aa11bbU);
        for (bit = 0; bit < bits; bit++)
            w[bit / 64] &= ~(1UL << (bit % 64));
        break;
    case 5:
        fill_random_words(w, seed ^ 0x55bb22ccU);
        for (bit = 0; bit < bits; bit++)
            w[bit / 64] |= 1UL << (bit % 64);
        break;
    default:
        fill_random_words(w, seed);
        break;
    }
}

static void make_inputs(int pattern, ul bits, uint32_t seed)
{
    fill_pattern(ga, pattern, bits, seed);
    fill_pattern(gb, pattern + 1, bits, seed ^ 0x5150abcdU);
    fill_pattern(gc, pattern + 2, bits, seed ^ 0xa5a51357U);
}

static void prep_inputs(void)
{
    size_t i;

    memcpy(oa, ga, sizeof(oa));
    memcpy(ob, gb, sizeof(ob));
    memcpy(oc, gc, sizeof(oc));
    memcpy(ra, ga, sizeof(ra));
    memcpy(rb, gb, sizeof(rb));
    memcpy(rc, gc, sizeof(rc));
    for (i = 0; i < MAX_WORDS; i++) {
        odst[i] = 0xdeadbeef00000000UL ^ (i * 0x100000001b3UL);
        rdst[i] = odst[i];
    }
}

static void compare_words(const char *what, const ul *o, const ul *r)
{
    size_t i;

    for (i = 0; i < MAX_WORDS; i++) {
        checks++;
        if (o[i] != r[i])
            fail(what, i, o[i] ^ r[i]);
    }
}

static void finish_memory(const char *what)
{
    compare_words(what, oa, ra);
    compare_words(what, ob, rb);
    compare_words(what, oc, rc);
    compare_words(what, odst, rdst);
}

typedef void (*void_binop_t)(ul *, const ul *, const ul *, unsigned int);
typedef _Bool (*bool_binop_t)(ul *, const ul *, const ul *, unsigned int);
typedef unsigned int (*weight_binop_t)(ul *, const ul *, const ul *, unsigned int);
typedef _Bool (*pred_binop_t)(const ul *, const ul *, unsigned int);

static void run_void_binop(const char *what, void_binop_t ofn, void_binop_t rfn,
                           unsigned int bits)
{
    prep_inputs();
    events_reset(); ofn(odst, oa, ob, bits); events_snapshot();
    events_reset(); rfn(rdst, ra, rb, bits);
    check_events(what);
    finish_memory(what);
}

static void run_bool_binop(const char *what, bool_binop_t ofn, bool_binop_t rfn,
                           unsigned int bits)
{
    int ov, rv;

    prep_inputs();
    events_reset(); ov = ofn(odst, oa, ob, bits); events_snapshot();
    events_reset(); rv = rfn(rdst, ra, rb, bits);
    check_u64(what, (ul)!!ov, (ul)!!rv);
    check_events(what);
    finish_memory(what);
}

static void run_weight_binop(const char *what, weight_binop_t ofn, weight_binop_t rfn,
                             unsigned int bits)
{
    unsigned int ov, rv;

    prep_inputs();
    events_reset(); ov = ofn(odst, oa, ob, bits); events_snapshot();
    events_reset(); rv = rfn(rdst, ra, rb, bits);
    check_u64(what, ov, rv);
    check_events(what);
    finish_memory(what);
}

static void run_pred_binop(const char *what, pred_binop_t ofn, pred_binop_t rfn,
                           unsigned int bits)
{
    int ov, rv;

    prep_inputs();
    events_reset(); ov = ofn(oa, ob, bits); events_snapshot();
    events_reset(); rv = rfn(ra, rb, bits);
    check_u64(what, (ul)!!ov, (ul)!!rv);
    check_events(what);
    finish_memory(what);
}

static void compare_basic_ops(unsigned int bits)
{
    int ov, rv;
    unsigned int ow, rw;

    prep_inputs();
    events_reset(); ov = __bitmap_equal_oracle(oa, ob, bits); events_snapshot();
    events_reset(); rv = __bitmap_equal(ra, rb, bits);
    check_u64("__bitmap_equal", (ul)!!ov, (ul)!!rv);
    check_events("__bitmap_equal");
    finish_memory("__bitmap_equal");

    prep_inputs();
    events_reset(); ov = __bitmap_or_equal_oracle(oa, ob, oc, bits); events_snapshot();
    events_reset(); rv = __bitmap_or_equal(ra, rb, rc, bits);
    check_u64("__bitmap_or_equal", (ul)!!ov, (ul)!!rv);
    check_events("__bitmap_or_equal");
    finish_memory("__bitmap_or_equal");

    prep_inputs();
    events_reset(); __bitmap_complement_oracle(odst, oa, bits); events_snapshot();
    events_reset(); __bitmap_complement(rdst, ra, bits);
    check_events("__bitmap_complement");
    finish_memory("__bitmap_complement");

    run_bool_binop("__bitmap_and", __bitmap_and_oracle, __bitmap_and, bits);
    run_void_binop("__bitmap_or", __bitmap_or_oracle, __bitmap_or, bits);
    run_void_binop("__bitmap_xor", __bitmap_xor_oracle, __bitmap_xor, bits);
    run_bool_binop("__bitmap_andnot", __bitmap_andnot_oracle, __bitmap_andnot, bits);

    prep_inputs();
    events_reset(); __bitmap_replace_oracle(odst, oa, ob, oc, bits); events_snapshot();
    events_reset(); __bitmap_replace(rdst, ra, rb, rc, bits);
    check_events("__bitmap_replace");
    finish_memory("__bitmap_replace");

    run_pred_binop("__bitmap_intersects", __bitmap_intersects_oracle,
                   __bitmap_intersects, bits);
    run_pred_binop("__bitmap_subset", __bitmap_subset_oracle, __bitmap_subset, bits);

    prep_inputs();
    events_reset(); ow = __bitmap_weight_oracle(oa, bits); events_snapshot();
    events_reset(); rw = __bitmap_weight(ra, bits);
    check_u64("__bitmap_weight", ow, rw);
    check_events("__bitmap_weight");
    finish_memory("__bitmap_weight");

    prep_inputs();
    events_reset(); ow = __bitmap_weight_and_oracle(oa, ob, bits); events_snapshot();
    events_reset(); rw = __bitmap_weight_and(ra, rb, bits);
    check_u64("__bitmap_weight_and", ow, rw);
    check_events("__bitmap_weight_and");
    finish_memory("__bitmap_weight_and");

    prep_inputs();
    events_reset(); ow = __bitmap_weight_andnot_oracle(oa, ob, bits); events_snapshot();
    events_reset(); rw = __bitmap_weight_andnot(ra, rb, bits);
    check_u64("__bitmap_weight_andnot", ow, rw);
    check_events("__bitmap_weight_andnot");
    finish_memory("__bitmap_weight_andnot");

    run_weight_binop("__bitmap_weighted_or", __bitmap_weighted_or_oracle,
                     __bitmap_weighted_or, bits);
    run_weight_binop("__bitmap_weighted_xor", __bitmap_weighted_xor_oracle,
                     __bitmap_weighted_xor, bits);
}

static void compare_shift(unsigned int bits, unsigned int shift)
{
    cur_size = bits; cur_aux1 = shift;

    prep_inputs();
    events_reset(); __bitmap_shift_right_oracle(odst, oa, shift, bits); events_snapshot();
    events_reset(); __bitmap_shift_right(rdst, ra, shift, bits);
    check_events("__bitmap_shift_right");
    finish_memory("__bitmap_shift_right");

    prep_inputs();
    events_reset(); __bitmap_shift_left_oracle(odst, oa, shift, bits); events_snapshot();
    events_reset(); __bitmap_shift_left(rdst, ra, shift, bits);
    check_events("__bitmap_shift_left");
    finish_memory("__bitmap_shift_left");
}

static void compare_region(unsigned int start, int len)
{
    cur_size = len < 0 ? (ul)-(long long)len : (ul)len;
    cur_aux1 = start; cur_aux2 = 1;

    prep_inputs();
    events_reset(); __bitmap_set_oracle(odst, start, len); events_snapshot();
    events_reset(); __bitmap_set(rdst, start, len);
    check_events("__bitmap_set");
    compare_words("__bitmap_set", odst, rdst);

    prep_inputs();
    events_reset(); __bitmap_clear_oracle(odst, start, len); events_snapshot();
    events_reset(); __bitmap_clear(rdst, start, len);
    check_events("__bitmap_clear");
    compare_words("__bitmap_clear", odst, rdst);
}

static void compare_cut(unsigned int bits, unsigned int first, unsigned int cut,
                        int inplace)
{
    cur_size = bits; cur_aux1 = first; cur_aux2 = cut;

    prep_inputs();
    if (inplace) {
        memcpy(odst, oa, sizeof(odst));
        memcpy(rdst, ra, sizeof(rdst));
        events_reset(); bitmap_cut_oracle(odst, odst, first, cut, bits); events_snapshot();
        events_reset(); bitmap_cut(rdst, rdst, first, cut, bits);
    } else {
        events_reset(); bitmap_cut_oracle(odst, oa, first, cut, bits); events_snapshot();
        events_reset(); bitmap_cut(rdst, ra, first, cut, bits);
    }
    check_events(inplace ? "bitmap_cut inplace" : "bitmap_cut");
    finish_memory(inplace ? "bitmap_cut inplace" : "bitmap_cut");
}

static void compare_zero_area(unsigned int bits, ul start, unsigned int nr,
                              ul align_mask, ul align_offset)
{
    ul ov, rv;

    cur_size = bits; cur_aux1 = start; cur_aux2 = nr;
    prep_inputs();
    events_reset(); ov = bitmap_find_next_zero_area_off_oracle(oa, bits, start, nr, align_mask, align_offset); events_snapshot();
    events_reset(); rv = bitmap_find_next_zero_area_off(ra, bits, start, nr, align_mask, align_offset);
    check_u64("bitmap_find_next_zero_area_off", ov, rv);
    check_events("bitmap_find_next_zero_area_off");
    finish_memory("bitmap_find_next_zero_area_off");
}

static void compare_remap(unsigned int bits, int inplace)
{
    cur_size = bits; cur_aux2 = (ul)inplace;
    prep_inputs();
    if (inplace) {
        memcpy(odst, oa, sizeof(odst));
        memcpy(rdst, ra, sizeof(rdst));
        events_reset(); bitmap_remap_oracle(odst, odst, ob, oc, bits); events_snapshot();
        events_reset(); bitmap_remap(rdst, rdst, rb, rc, bits);
    } else {
        events_reset(); bitmap_remap_oracle(odst, oa, ob, oc, bits); events_snapshot();
        events_reset(); bitmap_remap(rdst, ra, rb, rc, bits);
    }
    check_events(inplace ? "bitmap_remap inplace" : "bitmap_remap");
    finish_memory(inplace ? "bitmap_remap inplace" : "bitmap_remap");
}

static void compare_bitremap(unsigned int bits, int oldbit)
{
    int ov, rv;

    cur_size = bits; cur_aux1 = (ul)(uint32_t)oldbit;
    prep_inputs();
    events_reset(); ov = bitmap_bitremap_oracle(oldbit, ob, oc, (int)bits); events_snapshot();
    events_reset(); rv = bitmap_bitremap(oldbit, rb, rc, (int)bits);
    check_u64("bitmap_bitremap", (ul)(uint32_t)ov, (ul)(uint32_t)rv);
    check_events("bitmap_bitremap");
    finish_memory("bitmap_bitremap");
}

static void compare_arr32(unsigned int bits)
{
    u32 obuf[2 * MAX_WORDS], rbuf[2 * MAX_WORDS];
    size_t i;

    cur_size = bits;
    for (i = 0; i < 2 * MAX_WORDS; i++) {
        uint32_t x = 0x5a000000U ^ (uint32_t)(bits * 0x9e3779b9U) ^ (uint32_t)i;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        obuf[i] = rbuf[i] = x;
    }

    prep_inputs();
    events_reset(); bitmap_from_arr32_oracle(odst, obuf, bits); events_snapshot();
    events_reset(); bitmap_from_arr32(rdst, rbuf, bits);
    check_events("bitmap_from_arr32");
    compare_words("bitmap_from_arr32", odst, rdst);

    prep_inputs();
    for (i = 0; i < 2 * MAX_WORDS; i++) {
        uint32_t x = 0x5a000000U ^ (uint32_t)(bits * 0x9e3779b9U) ^ (uint32_t)i;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        obuf[i] = rbuf[i] = x;
    }
    events_reset(); bitmap_to_arr32_oracle(obuf, oa, bits); events_snapshot();
    events_reset(); bitmap_to_arr32(rbuf, ra, bits);
    check_events("bitmap_to_arr32");
    for (i = 0; i < 2 * MAX_WORDS; i++) {
        checks++;
        if (obuf[i] != rbuf[i])
            fail("bitmap_to_arr32", i, obuf[i] ^ rbuf[i]);
    }
    compare_words("bitmap_to_arr32 inputs", oa, ra);
}

static void compare_alloc_one(unsigned int nbits, unsigned int flags, int node,
                              int fail_mode)
{
    ul *op, *rp;
    int on, rn;

    cur_size = nbits; cur_aux1 = flags; cur_aux2 = (ul)(uint32_t)node;
    force_kmalloc_failure = fail_mode;

    events_reset(); op = bitmap_alloc_oracle(nbits, flags); events_snapshot();
    events_reset(); rp = bitmap_alloc(nbits, flags);
    on = op != NULL; rn = rp != NULL;
    check_u64("bitmap_alloc nullness", (ul)on, (ul)rn);
    check_events("bitmap_alloc");
    sweep_allocations();

    events_reset(); op = bitmap_zalloc_oracle(nbits, flags); events_snapshot();
    events_reset(); rp = bitmap_zalloc(nbits, flags);
    on = op != NULL; rn = rp != NULL;
    check_u64("bitmap_zalloc nullness", (ul)on, (ul)rn);
    check_events("bitmap_zalloc");
    sweep_allocations();

    events_reset(); op = bitmap_alloc_node_oracle(nbits, flags, node); events_snapshot();
    events_reset(); rp = bitmap_alloc_node(nbits, flags, node);
    on = op != NULL; rn = rp != NULL;
    check_u64("bitmap_alloc_node nullness", (ul)on, (ul)rn);
    check_events("bitmap_alloc_node");
    sweep_allocations();

    events_reset(); op = bitmap_zalloc_node_oracle(nbits, flags, node); events_snapshot();
    events_reset(); rp = bitmap_zalloc_node(nbits, flags, node);
    on = op != NULL; rn = rp != NULL;
    check_u64("bitmap_zalloc_node nullness", (ul)on, (ul)rn);
    check_events("bitmap_zalloc_node");
    sweep_allocations();

    force_kmalloc_failure = 0;
}

static void compare_free_and_devm(unsigned int nbits, unsigned int flags)
{
    ul *op, *rp;
    int on, rn;
    void *fake_dev = (void *)(uintptr_t)0xdead0000UL;
    int devm_mode;

    cur_size = nbits; cur_aux1 = flags;

    for (devm_mode = 0; devm_mode < 2; devm_mode++) {
        force_devm_failure = devm_mode;
        events_reset(); op = devm_bitmap_alloc_oracle(fake_dev, nbits, flags); events_snapshot();
        events_reset(); rp = devm_bitmap_alloc(fake_dev, nbits, flags);
        on = op != NULL; rn = rp != NULL;
        check_u64("devm_bitmap_alloc nullness", (ul)on, (ul)rn);
        check_events("devm_bitmap_alloc");
        sweep_allocations();

        events_reset(); op = devm_bitmap_zalloc_oracle(fake_dev, nbits, flags); events_snapshot();
        events_reset(); rp = devm_bitmap_zalloc(fake_dev, nbits, flags);
        on = op != NULL; rn = rp != NULL;
        check_u64("devm_bitmap_zalloc nullness", (ul)on, (ul)rn);
        check_events("devm_bitmap_zalloc");
        sweep_allocations();
    }
    force_devm_failure = 0;

    force_kmalloc_failure = 0;
    op = bitmap_alloc_oracle(nbits, flags);
    rp = bitmap_alloc(nbits, flags);
    events_reset(); bitmap_free_oracle(op); events_snapshot();
    events_reset(); bitmap_free(rp);
    check_events("bitmap_free");
    sweep_allocations();

    events_reset(); bitmap_free_oracle(NULL); events_snapshot();
    events_reset(); bitmap_free(NULL);
    check_events("bitmap_free null");
}

static void basic_matrix(void)
{
    unsigned int bits;
    int pattern;

    for (bits = 0; bits <= 130; bits++) {
        for (pattern = 0; pattern < 6; pattern++) {
            cur_size = bits; cur_pattern = (ul)pattern; cur_seed = 0x1000 + bits * 17 + (ul)pattern;
            make_inputs(pattern, bits, (uint32_t)cur_seed);
            compare_basic_ops(bits);
        }
    }
}

static void relational_matrix(void)
{
    unsigned int sizes[] = {1, 2, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 511, 512, 513};
    size_t si;
    int relation;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        unsigned int bits = sizes[si];
        for (relation = 0; relation < 4; relation++) {
            ul bit;
            cur_size = bits; cur_pattern = 20 + (ul)relation; cur_seed = 0x7000 + bits + (ul)relation;
            fill_pattern(ga, 3, bits, (uint32_t)cur_seed);
            memcpy(gb, ga, sizeof(gb));
            memcpy(gc, ga, sizeof(gc));
            if (relation == 1) {
                /* exact equality */
            } else if (relation == 2) {
                for (bit = 0; bit < bits; bit++)
                    gb[bit / 64] ^= 1UL << (bit % 64);
            } else if (relation == 3) {
                for (bit = 0; bit < bits; bit++)
                    if (bit % 3)
                        gb[bit / 64] &= ~(1UL << (bit % 64));
            } else {
                fill_pattern(gb, 2, bits, 0);
            }
            compare_basic_ops(bits);
        }
    }
}

static void shift_matrix(void)
{
    unsigned int sizes[] = {0, 1, 2, 31, 32, 33, 63, 64, 65, 66, 127, 128, 129, 191, 192, 193, 255, 256, 257, 511, 512, 513, 1024};
    unsigned int fixed[] = {0, 1, 2, 7, 8, 31, 32, 33, 63, 64, 65, 66, 127, 128, 129};
    size_t si, fi;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        unsigned int bits = sizes[si];
        make_inputs(3, bits, (uint32_t)(0x8100 + bits));
        cur_pattern = 30; cur_seed = 0x8100 + bits;
        for (fi = 0; fi < sizeof(fixed) / sizeof(fixed[0]); fi++) {
            if (fixed[fi] <= bits)
                compare_shift(bits, fixed[fi]);
        }
        if (bits) {
            compare_shift(bits, bits / 2);
            compare_shift(bits, bits - 1);
            compare_shift(bits, bits);
        }
    }
}

static void region_matrix(void)
{
    unsigned int starts[] = {0, 1, 2, 7, 8, 31, 32, 33, 62, 63, 64, 65, 66, 126, 127, 128, 129, 255, 256, 511, 512, 1023};
    int lens[] = {0, 1, 2, 3, 7, 8, 9, 31, 32, 33, 63, 64, 65, 127, 128, 129,
                  -1, -2, -3, -31, -32, -33, -63, -64, -65};
    size_t si, li;

    make_inputs(3, 1024, 0x91827364U);
    cur_pattern = 40; cur_seed = 0x91827364U;
    for (si = 0; si < sizeof(starts) / sizeof(starts[0]); si++)
        for (li = 0; li < sizeof(lens) / sizeof(lens[0]); li++)
            compare_region(starts[si], lens[li]);
}

static void cut_matrix(void)
{
    unsigned int sizes[] = {1, 2, 8, 31, 32, 33, 63, 64, 65, 66, 127, 128, 129, 192, 193, 255, 256, 257, 511, 512, 513};
    unsigned int firsts[] = {0, 1, 2, 7, 8, 14, 31, 32, 33, 62, 63, 64, 65, 127, 128, 129};
    unsigned int cuts[] = {0, 1, 2, 3, 7, 8, 31, 32, 33, 63, 64, 65, 127};
    size_t si, fi, ci;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        unsigned int bits = sizes[si];
        make_inputs(3, bits, (uint32_t)(0xa100 + bits));
        cur_pattern = 50; cur_seed = 0xa100 + bits;
        for (fi = 0; fi < sizeof(firsts) / sizeof(firsts[0]); fi++) {
            if (firsts[fi] >= bits)
                continue;
            for (ci = 0; ci < sizeof(cuts) / sizeof(cuts[0]); ci++) {
                compare_cut(bits, firsts[fi], cuts[ci], 0);
                compare_cut(bits, firsts[fi], cuts[ci], 1);
            }
        }
        compare_cut(bits, bits - 1, 1, 0);
        compare_cut(bits, bits - 1, bits, 1);
    }
}

static void zero_area_matrix(void)
{
    unsigned int sizes[] = {0, 1, 8, 63, 64, 65, 127, 128, 129, 255, 256, 257, 511, 512, 513, 1024};
    ul starts[] = {0, 1, 2, 7, 8, 31, 32, 33, 63, 64, 65, 127, 128, 255, 511, 1023, 1024};
    unsigned int nrs[] = {0, 1, 2, 3, 8, 9, 63, 64, 65, 128};
    ul masks[] = {0, 1, 3, 7, 15, 31, 63};
    size_t si, sti, ni, mi;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        unsigned int bits = sizes[si];
        make_inputs(3, bits, (uint32_t)(0xb100 + bits));
        cur_pattern = 60; cur_seed = 0xb100 + bits;
        for (sti = 0; sti < sizeof(starts) / sizeof(starts[0]); sti++) {
            if (starts[sti] > bits + 1)
                continue;
            for (ni = 0; ni < sizeof(nrs) / sizeof(nrs[0]); ni++) {
                for (mi = 0; mi < sizeof(masks) / sizeof(masks[0]); mi += 3) {
                    ul off = (masks[mi] + 1) / 2;
                    compare_zero_area(bits, starts[sti], nrs[ni], masks[mi], off);
                }
            }
        }
    }
}

static void remap_matrix(void)
{
    unsigned int sizes[] = {0, 1, 2, 8, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 511, 512, 513};
    size_t si;
    int pattern;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        unsigned int bits = sizes[si];
        for (pattern = 0; pattern < 6; pattern++) {
            cur_size = bits; cur_pattern = 70 + (ul)pattern; cur_seed = 0xc000 + bits * 7 + (ul)pattern;
            make_inputs(pattern, bits, (uint32_t)cur_seed);
            compare_remap(bits, 0);
            compare_remap(bits, 1);
        }
    }
}

static void bitremap_matrix(void)
{
    unsigned int sizes[] = {0, 1, 2, 8, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 511, 512, 513};
    int fixed[] = {-65, -64, -2, -1, 0, 1, 2, 7, 31, 32, 63, 64, 65, 127, 128, 129, 511, 512, 1024, INT_MAX};
    size_t si, oi;
    int pattern;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        unsigned int bits = sizes[si];
        for (pattern = 0; pattern < 3; pattern++) {
            cur_size = bits; cur_pattern = 80 + (ul)pattern; cur_seed = 0xd000 + bits * 3 + (ul)pattern;
            make_inputs(pattern + 3, bits, (uint32_t)cur_seed);
            for (oi = 0; oi < sizeof(fixed) / sizeof(fixed[0]); oi++)
                compare_bitremap(bits, fixed[oi]);
            if (bits) {
                compare_bitremap(bits, (int)bits / 2);
                compare_bitremap(bits, (int)bits - 1);
                compare_bitremap(bits, (int)bits);
                compare_bitremap(bits, (int)bits + 1);
            }
        }
    }
}

static void arr32_matrix(void)
{
    unsigned int sizes[] = {0, 1, 2, 7, 8, 9, 31, 32, 33, 34, 63, 64, 65, 66, 95, 96, 97,
                            127, 128, 129, 130, 191, 192, 193, 255, 256, 257, 511, 512, 513, 1024};
    size_t si;
    int pattern;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        unsigned int bits = sizes[si];
        for (pattern = 0; pattern < 6; pattern++) {
            cur_size = bits; cur_pattern = 90 + (ul)pattern; cur_seed = 0xe000 + bits + (ul)pattern;
            make_inputs(pattern, bits, (uint32_t)cur_seed);
            compare_arr32(bits);
        }
    }
}

static void allocation_matrix(void)
{
    unsigned int sizes[] = {0, 1, 2, 31, 32, 33, 63, 64, 65, 66, 127, 128, 129, 1024,
                            UINT_MAX - 63, UINT_MAX};
    unsigned int flags[] = {0, 1, 0x40, 0x1000, 0xffffffffU};
    int nodes[] = {-1, 0, 1, 1024};
    size_t si, fi, ni;

    for (si = 0; si < sizeof(sizes) / sizeof(sizes[0]); si++) {
        for (fi = 0; fi < sizeof(flags) / sizeof(flags[0]); fi++) {
            for (ni = 0; ni < sizeof(nodes) / sizeof(nodes[0]); ni++) {
                compare_alloc_one(sizes[si], flags[fi], nodes[ni], 0);
                compare_alloc_one(sizes[si], flags[fi], nodes[ni], 1);
            }
            compare_free_and_devm(sizes[si], flags[fi]);
        }
    }
}

int main(void)
{
    basic_matrix();
    relational_matrix();
    shift_matrix();
    region_matrix();
    cut_matrix();
    zero_area_matrix();
    remap_matrix();
    bitremap_matrix();
    arr32_matrix();
    allocation_matrix();
    sweep_allocations();

    printf("bitmap differential: checks=%llu failures=%llu\n", checks, failures);
    return failures ? 1 : 0;
}
