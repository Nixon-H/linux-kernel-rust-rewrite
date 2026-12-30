// SPDX-License-Identifier: GPL-2.0
/* Host differential harness for lib/refcount.c oracle vs genuine Rust.
 * Validation-only tooling; it is not part of the kernel build.
 */
#define _GNU_SOURCE
#include <inttypes.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { int counter; } atomic_t;
typedef struct { atomic_t refs; } refcount_t;
typedef unsigned int refcount_saturation_type;
typedef struct { unsigned int lock; } raw_spinlock_t;
typedef struct { raw_spinlock_t raw_lock; } spinlock_t;
typedef struct mutex mutex;

extern void refcount_warn_saturate_oracle(refcount_t *, refcount_saturation_type);
extern bool refcount_dec_if_one_oracle(refcount_t *);
extern bool refcount_dec_not_one_oracle(refcount_t *);
extern bool refcount_dec_and_mutex_lock_oracle(refcount_t *, mutex *);
extern bool refcount_dec_and_lock_oracle(refcount_t *, spinlock_t *);
extern bool refcount_dec_and_lock_irqsave_oracle(refcount_t *, spinlock_t *, unsigned long *);

extern void refcount_warn_saturate(refcount_t *, refcount_saturation_type);
extern bool refcount_dec_if_one(refcount_t *);
extern bool refcount_dec_not_one(refcount_t *);
extern bool refcount_dec_and_mutex_lock(refcount_t *, mutex *);
extern bool refcount_dec_and_lock(refcount_t *, spinlock_t *);
extern bool refcount_dec_and_lock_irqsave(refcount_t *, spinlock_t *, unsigned long *);

#define SATURATED ((int)0xc0000000)
#define MAX_EVENTS 256

struct mutex {
    pthread_mutex_t lock;
};

static pthread_mutex_t event_lock = PTHREAD_MUTEX_INITIALIZER;
static char events[MAX_EVENTS];
static unsigned event_count;
static unsigned long flags_counter;
static uint64_t checks;
static uint64_t failures;

static void event_add(char c)
{
    pthread_mutex_lock(&event_lock);
    if (event_count < MAX_EVENTS)
        events[event_count++] = c;
    pthread_mutex_unlock(&event_lock);
}

static void event_reset(void)
{
    pthread_mutex_lock(&event_lock);
    event_count = 0;
    memset(events, 0, sizeof(events));
    flags_counter = 0;
    pthread_mutex_unlock(&event_lock);
}

static void event_copy(char *dst, unsigned *count)
{
    pthread_mutex_lock(&event_lock);
    *count = event_count;
    memcpy(dst, events, MAX_EVENTS);
    pthread_mutex_unlock(&event_lock);
}

void _raw_spin_lock(raw_spinlock_t *lock)
{
    event_add('L');
    while (__sync_lock_test_and_set(&lock->lock, 1))
        ;
}

void _raw_spin_unlock(raw_spinlock_t *lock)
{
    event_add('U');
    __sync_lock_release(&lock->lock);
}

unsigned long _raw_spin_lock_irqsave(raw_spinlock_t *lock)
{
    unsigned long state;
    event_add('I');
    while (__sync_lock_test_and_set(&lock->lock, 1))
        ;
    pthread_mutex_lock(&event_lock);
    state = 0x200UL + (++flags_counter);
    pthread_mutex_unlock(&event_lock);
    return state;
}

void _raw_spin_unlock_irqrestore(raw_spinlock_t *lock, unsigned long flags)
{
    (void)flags;
    event_add('R');
    __sync_lock_release(&lock->lock);
}

void mutex_lock(mutex *lock)
{
    event_add('M');
    pthread_mutex_lock(&lock->lock);
}

void mutex_unlock(mutex *lock)
{
    event_add('N');
    pthread_mutex_unlock(&lock->lock);
}

static void fail_msg(const char *what, int initial)
{
    failures++;
    if (failures < 40)
        fprintf(stderr, "%s mismatch initial=%d\n", what, initial);
}

static void check_bool_final(const char *what, int initial, bool ro, bool rr, int fo, int fr)
{
    checks++;
    if (ro != rr || fo != fr) {
        fail_msg(what, initial);
        fprintf(stderr, "  oracle ret=%d final=%d rust ret=%d final=%d\n",
                (int)ro, fo, (int)rr, fr);
    }
}

static uint64_t scalar_rng = 0x9e3779b97f4a7c15ULL;
static uint64_t race_operations;

static uint64_t scalar_next(void)
{
    uint64_t x = scalar_rng;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    scalar_rng = x;
    return x;
}

static void scalar_case(int state)
{
    refcount_saturation_type t;

    for (t = 0; t <= 5; t++) {
        refcount_t a = { { state } }, b = { { state } };
        refcount_warn_saturate_oracle(&a, t);
        refcount_warn_saturate(&b, t);
        checks++;
        if (a.refs.counter != b.refs.counter) {
            fail_msg("warn_saturate final", state);
            fprintf(stderr, "  t=%u oracle=%d rust=%d\n", t, a.refs.counter, b.refs.counter);
        }
    }

    {
        refcount_t a = { { state } }, b = { { state } };
        bool ro = refcount_dec_if_one_oracle(&a);
        bool rr = refcount_dec_if_one(&b);
        check_bool_final("dec_if_one", state, ro, rr, a.refs.counter, b.refs.counter);
    }
    {
        refcount_t a = { { state } }, b = { { state } };
        bool ro = refcount_dec_not_one_oracle(&a);
        bool rr = refcount_dec_not_one(&b);
        check_bool_final("dec_not_one", state, ro, rr, a.refs.counter, b.refs.counter);
    }
}

static void sequential_scalar_tests(void)
{
    static const int states[] = {
        INT32_MIN, INT32_MIN + 1, SATURATED - 1, SATURATED, SATURATED + 1,
        -3, -2, -1, 0, 1, 2, 3, 7, 0x40000000, INT32_MAX - 1, INT32_MAX
    };
    unsigned i, round;

    for (i = 0; i < sizeof(states) / sizeof(states[0]); i++)
        scalar_case(states[i]);

    /* Dense deterministic machine-word states: random values plus mutations
     * around zero, one, the exact saturation midpoint, and signed extremes.
     */
    for (round = 0; round < 384; round++) {
        uint32_t x = (uint32_t)scalar_next();
        int state;
        switch (round % 12) {
        case 0: state = (int)x; break;
        case 1: state = (int)(0u - x); break;
        case 2: state = SATURATED + (int)(x % 7) - 3; break;
        case 3: state = (int)(x & 3); break;
        case 4: state = INT32_MIN + (int)(x % 5); break;
        case 5: state = INT32_MAX - (int)(x % 5); break;
        case 6: state = (int)(0x80000000u | (x & 0xffff)); break;
        case 7: state = (int)(0x7fffffffu & x); break;
        case 8: state = (int)((x << 1) ^ (x >> 3)); break;
        case 9: state = (int)(x | 0xffff0000u); break;
        case 10: state = (int)(x & 0xffffu); break;
        default: state = (int)(x ^ 0xc0000000u); break;
        }
        scalar_case(state);
    }
}

static void lock_case_mutex(int initial)
{
    mutex mo, mr;
    refcount_t a = { { initial } }, b = { { initial } };
    char eo[MAX_EVENTS], er[MAX_EVENTS];
    unsigned no, nr;
    bool ro, rr;

    pthread_mutex_init(&mo.lock, NULL);
    pthread_mutex_init(&mr.lock, NULL);

    event_reset();
    ro = refcount_dec_and_mutex_lock_oracle(&a, &mo);
    event_copy(eo, &no);
    if (ro)
        mutex_unlock(&mo);

    event_reset();
    rr = refcount_dec_and_mutex_lock(&b, &mr);
    event_copy(er, &nr);
    if (rr)
        mutex_unlock(&mr);

    checks++;
    if (ro != rr || a.refs.counter != b.refs.counter || no != nr ||
        memcmp(eo, er, no < nr ? no : nr) != 0) {
        fail_msg("dec_and_mutex_lock", initial);
        fprintf(stderr, "  oracle ret=%d final=%d events=%u rust ret=%d final=%d events=%u\n",
                (int)ro, a.refs.counter, no, (int)rr, b.refs.counter, nr);
    }

    pthread_mutex_destroy(&mo.lock);
    pthread_mutex_destroy(&mr.lock);
}

static void lock_case_spin(int initial)
{
    spinlock_t so = { { 0 } }, sr = { { 0 } };
    refcount_t a = { { initial } }, b = { { initial } };
    char eo[MAX_EVENTS], er[MAX_EVENTS];
    unsigned no, nr;
    bool ro, rr;

    event_reset();
    ro = refcount_dec_and_lock_oracle(&a, &so);
    event_copy(eo, &no);
    if (ro)
        _raw_spin_unlock(&so.raw_lock);

    event_reset();
    rr = refcount_dec_and_lock(&b, &sr);
    event_copy(er, &nr);
    if (rr)
        _raw_spin_unlock(&sr.raw_lock);

    checks++;
    if (ro != rr || a.refs.counter != b.refs.counter || no != nr ||
        memcmp(eo, er, no < nr ? no : nr) != 0) {
        fail_msg("dec_and_lock", initial);
        fprintf(stderr, "  oracle ret=%d final=%d events=%u rust ret=%d final=%d events=%u\n",
                (int)ro, a.refs.counter, no, (int)rr, b.refs.counter, nr);
    }
}

static void lock_case_irqsave(int initial)
{
    spinlock_t so = { { 0 } }, sr = { { 0 } };
    refcount_t a = { { initial } }, b = { { initial } };
    unsigned long fo = 0xdeadbeefUL, fr = 0xdeadbeefUL;
    char eo[MAX_EVENTS], er[MAX_EVENTS];
    unsigned no, nr;
    bool ro, rr;

    event_reset();
    ro = refcount_dec_and_lock_irqsave_oracle(&a, &so, &fo);
    event_copy(eo, &no);
    if (ro)
        _raw_spin_unlock_irqrestore(&so.raw_lock, fo);

    event_reset();
    rr = refcount_dec_and_lock_irqsave(&b, &sr, &fr);
    event_copy(er, &nr);
    if (rr)
        _raw_spin_unlock_irqrestore(&sr.raw_lock, fr);

    checks++;
    if (ro != rr || a.refs.counter != b.refs.counter || fo != fr || no != nr ||
        memcmp(eo, er, no < nr ? no : nr) != 0) {
        fail_msg("dec_and_lock_irqsave", initial);
        fprintf(stderr, "  oracle ret=%d final=%d flags=%lx events=%u rust ret=%d final=%d flags=%lx events=%u\n",
                (int)ro, a.refs.counter, fo, no, (int)rr, b.refs.counter, fr, nr);
    }
}

static void sequential_lock_tests(void)
{
    static const int states[] = {
        INT32_MIN, SATURATED, -2, -1, 0, 1, 2, 3, 7, INT32_MAX
    };
    unsigned i;
    for (i = 0; i < sizeof(states) / sizeof(states[0]); i++) {
        lock_case_mutex(states[i]);
        lock_case_spin(states[i]);
        lock_case_irqsave(states[i]);
    }
}

#define THREADS 8
#define ROUNDS 256

typedef bool (*dec_if_one_fn)(refcount_t *);
typedef bool (*dec_not_one_fn)(refcount_t *);
typedef bool (*dec_lock_fn)(refcount_t *, spinlock_t *);
typedef bool (*dec_irqsave_fn)(refcount_t *, spinlock_t *, unsigned long *);
typedef bool (*dec_mutex_fn)(refcount_t *, mutex *);

struct race_args {
    refcount_t *count;
    spinlock_t *lock;
    mutex *mut;
    int rounds;
    unsigned long final_flags;
    int true_count;
    union {
        dec_if_one_fn if_one;
        dec_not_one_fn not_one;
        dec_lock_fn lock;
        dec_irqsave_fn irqsave;
        dec_mutex_fn mutex_fn;
    } fn;
    int kind;
};

static void *race_worker(void *argp)
{
    struct race_args *args = argp;
    int i;
    for (i = 0; i < args->rounds; i++) {
        bool ret = false;
        switch (args->kind) {
        case 0:
            ret = args->fn.if_one(args->count);
            break;
        case 1:
            ret = args->fn.not_one(args->count);
            break;
        case 2:
            ret = args->fn.lock(args->count, args->lock);
            if (ret)
                _raw_spin_unlock(&args->lock->raw_lock);
            break;
        case 3: {
            unsigned long flags = 0;
            ret = args->fn.irqsave(args->count, args->lock, &flags);
            args->final_flags = flags;
            if (ret)
                _raw_spin_unlock_irqrestore(&args->lock->raw_lock, flags);
            break;
        }
        case 4:
            ret = args->fn.mutex_fn(args->count, args->mut);
            if (ret)
                mutex_unlock(args->mut);
            break;
        }
        __sync_add_and_fetch(&race_operations, 1);
        if (ret)
            __sync_add_and_fetch(&args->true_count, 1);
    }
    return NULL;
}

static void run_race(const char *what, int initial, int kind, int rounds,
                     void *oracle_fn, void *rust_fn)
{
    pthread_t threads[THREADS];
    struct race_args ao[THREADS], ar[THREADS];
    refcount_t co = { { initial } }, cr = { { initial } };
    spinlock_t lo = { { 0 } }, lr = { { 0 } };
    mutex mo, mr;
    int total_o = 0, total_r = 0;
    int i;

    pthread_mutex_init(&mo.lock, NULL);
    pthread_mutex_init(&mr.lock, NULL);
    for (i = 0; i < THREADS; i++) {
        memset(&ao[i], 0, sizeof(ao[i]));
        memset(&ar[i], 0, sizeof(ar[i]));
        ao[i].count = &co;
        ao[i].lock = &lo;
        ao[i].mut = &mo;
        ao[i].rounds = rounds;
        ao[i].kind = kind;
        ar[i].count = &cr;
        ar[i].lock = &lr;
        ar[i].mut = &mr;
        ar[i].rounds = rounds;
        ar[i].kind = kind;
        switch (kind) {
        case 0:
            ao[i].fn.if_one = oracle_fn;
            ar[i].fn.if_one = rust_fn;
            break;
        case 1:
            ao[i].fn.not_one = oracle_fn;
            ar[i].fn.not_one = rust_fn;
            break;
        case 2:
            ao[i].fn.lock = oracle_fn;
            ar[i].fn.lock = rust_fn;
            break;
        case 3:
            ao[i].fn.irqsave = oracle_fn;
            ar[i].fn.irqsave = rust_fn;
            break;
        case 4:
            ao[i].fn.mutex_fn = oracle_fn;
            ar[i].fn.mutex_fn = rust_fn;
            break;
        }
    }

    for (i = 0; i < THREADS; i++) {
        if (pthread_create(&threads[i], NULL, race_worker, &ao[i]))
            abort();
    }
    for (i = 0; i < THREADS; i++)
        pthread_join(threads[i], NULL);
    for (i = 0; i < THREADS; i++)
        total_o += ao[i].true_count;

    for (i = 0; i < THREADS; i++) {
        if (pthread_create(&threads[i], NULL, race_worker, &ar[i]))
            abort();
    }
    for (i = 0; i < THREADS; i++)
        pthread_join(threads[i], NULL);
    for (i = 0; i < THREADS; i++)
        total_r += ar[i].true_count;

    checks++;
    if (total_o != total_r || co.refs.counter != cr.refs.counter) {
        fail_msg(what, initial);
        fprintf(stderr, "  oracle true=%d final=%d rust true=%d final=%d\n",
                total_o, co.refs.counter, total_r, cr.refs.counter);
    }
    pthread_mutex_destroy(&mo.lock);
    pthread_mutex_destroy(&mr.lock);
}

static void race_tests(void)
{
    static const int positive[] = { 1, 2, 3, 4, 8, 64 };
    static const int nonpositive[] = { 0, -1, SATURATED, INT32_MIN };
    unsigned i;

    run_race("race dec_if_one one", 1, 0, ROUNDS,
             (void *)refcount_dec_if_one_oracle, (void *)refcount_dec_if_one);
    run_race("race dec_if_one two", 2, 0, ROUNDS,
             (void *)refcount_dec_if_one_oracle, (void *)refcount_dec_if_one);
    run_race("race dec_not_one two", 2, 1, ROUNDS,
             (void *)refcount_dec_not_one_oracle, (void *)refcount_dec_not_one);
    run_race("race dec_not_one three", 3, 1, ROUNDS,
             (void *)refcount_dec_not_one_oracle, (void *)refcount_dec_not_one);
    run_race("race dec_not_one eight", 8, 1, ROUNDS,
             (void *)refcount_dec_not_one_oracle, (void *)refcount_dec_not_one);
    run_race("race dec_not_one many", THREADS * ROUNDS, 1, ROUNDS,
             (void *)refcount_dec_not_one_oracle, (void *)refcount_dec_not_one);

    for (i = 0; i < sizeof(positive) / sizeof(positive[0]); i++) {
        run_race("race dec_and_lock positive", positive[i], 2, 64,
                 (void *)refcount_dec_and_lock_oracle, (void *)refcount_dec_and_lock);
        run_race("race irqsave positive", positive[i], 3, 64,
                 (void *)refcount_dec_and_lock_irqsave_oracle, (void *)refcount_dec_and_lock_irqsave);
        run_race("race mutex positive", positive[i], 4, 64,
                 (void *)refcount_dec_and_mutex_lock_oracle, (void *)refcount_dec_and_mutex_lock);
    }
    for (i = 0; i < sizeof(nonpositive) / sizeof(nonpositive[0]); i++) {
        run_race("race dec_and_lock nonpositive", nonpositive[i], 2, 32,
                 (void *)refcount_dec_and_lock_oracle, (void *)refcount_dec_and_lock);
        run_race("race irqsave nonpositive", nonpositive[i], 3, 32,
                 (void *)refcount_dec_and_lock_irqsave_oracle, (void *)refcount_dec_and_lock_irqsave);
        run_race("race mutex nonpositive", nonpositive[i], 4, 32,
                 (void *)refcount_dec_and_mutex_lock_oracle, (void *)refcount_dec_and_mutex_lock);
    }
}

int main(void)
{
    sequential_scalar_tests();
    sequential_lock_tests();
    race_tests();

    if (failures) {
        fprintf(stderr, "FAIL: %" PRIu64 " failures out of %" PRIu64 " checks\n", failures, checks);
        return 1;
    }
    printf("PASS: %" PRIu64 " checks, zero failures; race_operations=%" PRIu64 "\n", checks, race_operations);
    return 0;
}
