// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential and concurrency harness for lib/dec_and_lock.  It
 * executes the exact machine code in the renamed GCC oracle object and in the
 * genuine Rust object, with validation-only raw spinlock externs.  Sequential
 * boundary cases and orchestrated lock-holder transitions are bit-exact; true
 * concurrent fast-path runs verify exact refcount conservation under races.
 * Not part of the kernel build.
 */
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <limits.h>

struct atomic_word {
    int32_t counter;
};

extern int atomic_dec_and_lock_oracle(struct atomic_word *atomic, uint32_t *lock);
extern int _atomic_dec_and_lock_irqsave_oracle(struct atomic_word *atomic,
                                                uint32_t *lock,
                                                unsigned long *flags);
extern int atomic_dec_and_raw_lock_oracle(struct atomic_word *atomic, uint32_t *lock);
extern int _atomic_dec_and_raw_lock_irqsave_oracle(struct atomic_word *atomic,
                                                    uint32_t *lock,
                                                    unsigned long *flags);

extern int atomic_dec_and_lock(struct atomic_word *atomic, uint32_t *lock);
extern int _atomic_dec_and_lock_irqsave(struct atomic_word *atomic,
                                         uint32_t *lock,
                                         unsigned long *flags);
extern int atomic_dec_and_raw_lock(struct atomic_word *atomic, uint32_t *lock);
extern int _atomic_dec_and_raw_lock_irqsave(struct atomic_word *atomic,
                                             uint32_t *lock,
                                             unsigned long *flags);

/* Validation-only qspinlock-shaped raw spinlock externs.  Zero is unlocked;
 * one is the uncontended locked state used by the active x86 qspinlock layout.
 */
static unsigned int raw_spin_lock_entries;

void _raw_spin_lock(uint32_t *lock)
{
    uint32_t expected = 0;
    unsigned int spins = 0;

    __atomic_add_fetch(&raw_spin_lock_entries, 1, __ATOMIC_RELAXED);
    for (;;) {
        if (__atomic_compare_exchange_n(lock, &expected, 1, true,
                                        __ATOMIC_ACQUIRE, __ATOMIC_RELAXED))
            return;
        expected = 0;
        if ((++spins & 0xff) == 0)
            sched_yield();
        else
            __asm__ __volatile__("pause" ::: "memory");
    }
}

void _raw_spin_unlock(uint32_t *lock)
{
    __atomic_store_n(lock, 0, __ATOMIC_RELEASE);
}

unsigned long _raw_spin_lock_irqsave(uint32_t *lock)
{
    _raw_spin_lock(lock);
    return 0x202UL;
}

void _raw_spin_unlock_irqrestore(uint32_t *lock, unsigned long flags)
{
    (void)flags;
    _raw_spin_unlock(lock);
}

typedef int (*plain_fn)(struct atomic_word *, uint32_t *);
typedef int (*irqsave_fn)(struct atomic_word *, uint32_t *, unsigned long *);

struct implementation {
    const char *name;
    plain_fn plain;
    irqsave_fn irqsave;
    plain_fn raw;
    irqsave_fn raw_irqsave;
};

static const struct implementation implementations[] = {
    { "oracle", atomic_dec_and_lock_oracle, _atomic_dec_and_lock_irqsave_oracle,
      atomic_dec_and_raw_lock_oracle, _atomic_dec_and_raw_lock_irqsave_oracle },
    { "rust", atomic_dec_and_lock, _atomic_dec_and_lock_irqsave,
      atomic_dec_and_raw_lock, _atomic_dec_and_raw_lock_irqsave },
};

static uint64_t checks;
static uint64_t failures;

static void note_failure(const char *what, const char *implementation,
                         int32_t input, uint64_t oracle, uint64_t rust)
{
    if (failures < 30) {
        fprintf(stderr,
                "dec_and_lock mismatch: %s implementation=%s input=%d oracle=0x%llx rust=0x%llx\n",
                what, implementation, input,
                (unsigned long long)oracle, (unsigned long long)rust);
    }
    failures++;
}

static void check_bool(bool condition, const char *what, const char *implementation,
                       int32_t input)
{
    checks++;
    if (!condition)
        note_failure(what, implementation, input, 0, 1);
}

enum variant {
    VARIANT_PLAIN,
    VARIANT_IRQSAVE,
    VARIANT_RAW,
    VARIANT_RAW_IRQSAVE,
};

struct result {
    int ret;
    int32_t counter;
    uint32_t lock;
    unsigned long flags;
};

static const char *variant_name(enum variant variant)
{
    switch (variant) {
    case VARIANT_PLAIN: return "atomic_dec_and_lock";
    case VARIANT_IRQSAVE: return "_atomic_dec_and_lock_irqsave";
    case VARIANT_RAW: return "atomic_dec_and_raw_lock";
    case VARIANT_RAW_IRQSAVE: return "_atomic_dec_and_raw_lock_irqsave";
    }
    return "unknown";
}

static int call_variant(const struct implementation *implementation,
                        enum variant variant, struct atomic_word *atomic,
                        uint32_t *lock, unsigned long *flags)
{
    switch (variant) {
    case VARIANT_PLAIN:
        return implementation->plain(atomic, lock);
    case VARIANT_IRQSAVE:
        return implementation->irqsave(atomic, lock, flags);
    case VARIANT_RAW:
        return implementation->raw(atomic, lock);
    case VARIANT_RAW_IRQSAVE:
        return implementation->raw_irqsave(atomic, lock, flags);
    }
    fprintf(stderr, "internal harness error: bad variant\n");
    exit(2);
}

static void capture_result(int ret, struct atomic_word *atomic, uint32_t *lock,
                           unsigned long flags, struct result *out)
{
    out->ret = ret;
    out->counter = __atomic_load_n(&atomic->counter, __ATOMIC_RELAXED);
    out->lock = __atomic_load_n(lock, __ATOMIC_RELAXED);
    out->flags = flags;
}

static void execute_simple(const struct implementation *implementation,
                           enum variant variant, int32_t input, struct result *out)
{
    struct atomic_word atomic = { input };
    uint32_t lock = 0;
    unsigned long flags = 0xdeadbeefcafebabeUL;
    int ret = call_variant(implementation, variant, &atomic, &lock, &flags);

    capture_result(ret, &atomic, &lock, flags, out);
}

static int32_t wrapping_dec(int32_t value)
{
    return (int32_t)((uint32_t)value - 1U);
}

static void model_simple(enum variant variant, int32_t input, struct result *expected)
{
    bool irqsave = variant == VARIANT_IRQSAVE || variant == VARIANT_RAW_IRQSAVE;

    if (input != 1) {
        expected->ret = 0;
        expected->counter = wrapping_dec(input);
        expected->lock = 0;
        expected->flags = 0xdeadbeefcafebabeUL;
    } else {
        expected->ret = 1;
        expected->counter = 0;
        expected->lock = 1;
        expected->flags = irqsave ? 0x202UL : 0xdeadbeefcafebabeUL;
    }
}

static bool same_result(const struct result *left, const struct result *right)
{
    return left->ret == right->ret && left->counter == right->counter &&
        left->lock == right->lock && left->flags == right->flags;
}

static uint64_t result_bits(const struct result *result)
{
    return ((uint64_t)(uint32_t)result->counter << 32) | result->lock;
}

static void compare_simple(enum variant variant, int32_t input)
{
    struct result oracle;
    struct result rust;
    struct result expected;
    const char *name = variant_name(variant);

    execute_simple(&implementations[0], variant, input, &oracle);
    execute_simple(&implementations[1], variant, input, &rust);
    model_simple(variant, input, &expected);

    checks++;
    if (!same_result(&oracle, &rust))
        note_failure(name, "final-state", input,
                     result_bits(&oracle), result_bits(&rust));
    check_bool(same_result(&oracle, &expected), name, "oracle-model", input);
}

struct release_context {
    struct atomic_word *atomic;
    uint32_t *lock;
    unsigned int baseline;
    int32_t delta;
};

static void *release_after_lock_entry(void *arg)
{
    struct release_context *context = arg;

    while (__atomic_load_n(&raw_spin_lock_entries, __ATOMIC_RELAXED) == context->baseline)
        sched_yield();

    if (context->delta != 0)
        __atomic_add_fetch(&context->atomic->counter, context->delta, __ATOMIC_RELAXED);
    __atomic_store_n(context->lock, 0, __ATOMIC_RELEASE);
    return NULL;
}

struct forced_case {
    enum variant variant;
    int32_t delta;
    int expected_ret;
    int32_t expected_counter;
    uint32_t expected_lock;
};

static void execute_forced(const struct implementation *implementation,
                           const struct forced_case *test, struct result *out)
{
    struct atomic_word atomic = { 1 };
    uint32_t lock = 0;
    unsigned long flags = 0xdeadbeefcafebabeUL;
    struct release_context context;
    pthread_t release_thread;
    int ret;
    int rc;

    /* An external lock owner blocks the slow path deterministically. */
    _raw_spin_lock(&lock);
    context.atomic = &atomic;
    context.lock = &lock;
    context.baseline = __atomic_load_n(&raw_spin_lock_entries, __ATOMIC_RELAXED);
    context.delta = test->delta;

    rc = pthread_create(&release_thread, NULL, release_after_lock_entry, &context);
    if (rc != 0) {
        fprintf(stderr, "pthread_create release failed: %d\n", rc);
        exit(2);
    }

    ret = call_variant(implementation, test->variant, &atomic, &lock, &flags);
    rc = pthread_join(release_thread, NULL);
    if (rc != 0) {
        fprintf(stderr, "pthread_join release failed: %d\n", rc);
        exit(2);
    }
    capture_result(ret, &atomic, &lock, flags, out);
}

static void compare_forced(const struct forced_case *test)
{
    struct result oracle;
    struct result rust;
    bool irqsave = test->variant == VARIANT_IRQSAVE || test->variant == VARIANT_RAW_IRQSAVE;
    unsigned long expected_flags = irqsave ? 0x202UL : 0xdeadbeefcafebabeUL;
    const char *name = variant_name(test->variant);

    execute_forced(&implementations[0], test, &oracle);
    execute_forced(&implementations[1], test, &rust);

    checks++;
    if (!same_result(&oracle, &rust))
        note_failure(name, "forced-final-state", test->delta,
                     result_bits(&oracle), result_bits(&rust));
    check_bool(oracle.ret == test->expected_ret, name, "forced-return-model", test->delta);
    check_bool(oracle.counter == test->expected_counter, name,
               "forced-counter-model", test->delta);
    check_bool(oracle.lock == test->expected_lock, name, "forced-lock-model", test->delta);
    check_bool(oracle.flags == expected_flags, name, "forced-flags-model", test->delta);
}

struct lifecycle_event {
    int ret;
    int32_t counter;
    uint32_t lock;
    unsigned long flags;
};

static void capture_lifecycle(int ret, struct atomic_word *atomic, uint32_t *lock,
                              unsigned long flags, struct lifecycle_event *out)
{
    out->ret = ret;
    out->counter = __atomic_load_n(&atomic->counter, __ATOMIC_RELAXED);
    out->lock = __atomic_load_n(lock, __ATOMIC_RELAXED);
    out->flags = flags;
}

/* Deterministic cross-call state-transition trace.  The harness manipulates
 * the atomic word only between calls, representing races already won or lost
 * before the next entry point starts.  This makes fast-path/slow-path edges
 * reproducible without pretending to interpose inside one architectural RMW.
 */
static void run_lifecycle_trace(const struct implementation *implementation,
                                struct lifecycle_event trace[5])
{
    struct atomic_word atomic = { 2 };
    uint32_t lock = 0;
    unsigned long flags;
    int ret;

    flags = 0xdeadbeefcafebabeUL;
    ret = implementation->plain(&atomic, &lock);
    capture_lifecycle(ret, &atomic, &lock, flags, &trace[0]);

    /* Simulate a refcount reinstatement that completed before the next call. */
    __atomic_store_n(&atomic.counter, 3, __ATOMIC_RELAXED);
    flags = 0xdeadbeefcafebabeUL;
    ret = implementation->irqsave(&atomic, &lock, &flags);
    capture_lifecycle(ret, &atomic, &lock, flags, &trace[1]);

    /* The next sole reference transitions through the raw-lock slow path. */
    __atomic_store_n(&atomic.counter, 1, __ATOMIC_RELAXED);
    flags = 0xdeadbeefcafebabeUL;
    ret = implementation->raw(&atomic, &lock);
    capture_lifecycle(ret, &atomic, &lock, flags, &trace[2]);

    /* Reinitialize the reference while the winner still owns the lock, release
     * it, and verify that the next raw irqsave operation sees the new state.
     */
    __atomic_store_n(&atomic.counter, 2, __ATOMIC_RELAXED);
    _raw_spin_unlock(&lock);
    flags = 0xdeadbeefcafebabeUL;
    ret = implementation->raw_irqsave(&atomic, &lock, &flags);
    capture_lifecycle(ret, &atomic, &lock, flags, &trace[3]);

    __atomic_store_n(&atomic.counter, 1, __ATOMIC_RELAXED);
    flags = 0xdeadbeefcafebabeUL;
    ret = implementation->plain(&atomic, &lock);
    capture_lifecycle(ret, &atomic, &lock, flags, &trace[4]);
}

static void compare_lifecycle_trace(void)
{
    static const struct lifecycle_event expected[5] = {
        { 0, 1, 0, 0xdeadbeefcafebabeUL },
        { 0, 2, 0, 0xdeadbeefcafebabeUL },
        { 1, 0, 1, 0xdeadbeefcafebabeUL },
        { 0, 1, 0, 0xdeadbeefcafebabeUL },
        { 1, 0, 1, 0xdeadbeefcafebabeUL },
    };
    struct lifecycle_event oracle[5];
    struct lifecycle_event rust[5];
    size_t i;

    run_lifecycle_trace(&implementations[0], oracle);
    run_lifecycle_trace(&implementations[1], rust);
    for (i = 0; i < 5; i++) {
        bool same = oracle[i].ret == rust[i].ret &&
            oracle[i].counter == rust[i].counter &&
            oracle[i].lock == rust[i].lock &&
            oracle[i].flags == rust[i].flags;
        bool model = oracle[i].ret == expected[i].ret &&
            oracle[i].counter == expected[i].counter &&
            oracle[i].lock == expected[i].lock &&
            oracle[i].flags == expected[i].flags;

        checks++;
        if (!same)
            note_failure("lifecycle trace", "oracle-rust", (int32_t)i,
                         (uint64_t)oracle[i].counter, (uint64_t)rust[i].counter);
        check_bool(model, "lifecycle model", "trace", (int32_t)i);
    }
}

#define DEC_THREADS 4
#define DEC_ROUNDS 100000

struct dec_worker {
    const struct implementation *implementation;
    enum variant variant;
    struct atomic_word *atomic;
    uint32_t *lock;
    pthread_barrier_t *barrier;
    int rounds;
    uint64_t nonzero_returns;
};

static void *dec_worker_main(void *arg)
{
    struct dec_worker *worker = arg;
    int i;

    pthread_barrier_wait(worker->barrier);
    for (i = 0; i < worker->rounds; i++) {
        unsigned long flags = 0;
        int ret = call_variant(worker->implementation, worker->variant,
                               worker->atomic, worker->lock, &flags);
        if (ret != 0)
            worker->nonzero_returns++;
    }
    return NULL;
}

static bool run_concurrent_fastpath(const struct implementation *implementation,
                                    enum variant variant, int32_t *final_counter)
{
    struct atomic_word atomic;
    pthread_t threads[DEC_THREADS];
    struct dec_worker workers[DEC_THREADS];
    pthread_barrier_t barrier;
    uint32_t lock = 0;
    size_t i;
    bool ok = true;

    /* Keep the terminal value above one so this valid concurrent fast-path
     * workload never enters the ownership-transfer slow path.  Every worker
     * decrement must still be conserved exactly.
     */
    atomic.counter = DEC_THREADS * DEC_ROUNDS + 2;
    pthread_barrier_init(&barrier, NULL, DEC_THREADS);
    for (i = 0; i < DEC_THREADS; i++) {
        workers[i].implementation = implementation;
        workers[i].variant = variant;
        workers[i].atomic = &atomic;
        workers[i].lock = &lock;
        workers[i].barrier = &barrier;
        workers[i].rounds = DEC_ROUNDS;
        workers[i].nonzero_returns = 0;
        if (pthread_create(&threads[i], NULL, dec_worker_main, &workers[i]) != 0) {
            fprintf(stderr, "pthread_create dec worker failed\n");
            exit(2);
        }
    }
    for (i = 0; i < DEC_THREADS; i++) {
        if (pthread_join(threads[i], NULL) != 0) {
            fprintf(stderr, "pthread_join dec worker failed\n");
            exit(2);
        }
        checks++;
        if (workers[i].nonzero_returns != 0)
            ok = false;
    }
    pthread_barrier_destroy(&barrier);

    *final_counter = atomic.counter;
    checks++;
    if (*final_counter != 2)
        ok = false;
    checks++;
    if (__atomic_load_n(&lock, __ATOMIC_RELAXED) != 0)
        ok = false;
    return ok;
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

int main(void)
{
    static const int32_t boundaries[] = {
        INT_MIN, INT_MIN + 1, -128, -2, -1, 0,
        1, 2, 3, 4, 7, 128, INT_MAX - 1, INT_MAX,
    };
    static const enum variant variants[] = {
        VARIANT_PLAIN, VARIANT_IRQSAVE, VARIANT_RAW, VARIANT_RAW_IRQSAVE,
    };
    size_t i;
    size_t j;
    uint32_t random_state = 0x4d2c79a5;
    int32_t oracle_final = 0;
    int32_t rust_final = 0;
    bool oracle_ok;
    bool rust_ok;

    for (i = 0; i < sizeof(boundaries) / sizeof(boundaries[0]); i++) {
        for (j = 0; j < sizeof(variants) / sizeof(variants[0]); j++)
            compare_simple(variants[j], boundaries[i]);
    }

    for (i = 0; i < 16000; i++) {
        int32_t input = (int32_t)xorshift32(&random_state);
        for (j = 0; j < sizeof(variants) / sizeof(variants[0]); j++)
            compare_simple(variants[j], input);
    }

    for (j = 0; j < sizeof(variants) / sizeof(variants[0]); j++) {
        static const int32_t deltas[] = { 0, 1, 3, -1 };
        for (i = 0; i < sizeof(deltas) / sizeof(deltas[0]); i++) {
            struct forced_case test;
            int32_t changed = 1 + deltas[i];

            test.variant = variants[j];
            test.delta = deltas[i];
            if (deltas[i] == 0) {
                test.expected_ret = 1;
                test.expected_counter = 0;
                test.expected_lock = 1;
            } else {
                test.expected_ret = 0;
                test.expected_counter = wrapping_dec(changed);
                test.expected_lock = 0;
            }
            compare_forced(&test);
        }
    }

    compare_lifecycle_trace();

    for (j = 0; j < sizeof(variants) / sizeof(variants[0]); j++) {
        oracle_ok = run_concurrent_fastpath(&implementations[0], variants[j], &oracle_final);
        rust_ok = run_concurrent_fastpath(&implementations[1], variants[j], &rust_final);
        checks++;
        if (!oracle_ok || !rust_ok || oracle_final != rust_final)
            note_failure(variant_name(variants[j]), "concurrent-fastpath", 0,
                         (uint64_t)oracle_final, (uint64_t)rust_final);
    }

    printf("dec_and_lock differential: checks=%llu failures=%llu concurrent_final=%d\n",
           (unsigned long long)checks, (unsigned long long)failures,
           oracle_final);
    return failures == 0 ? 0 : 1;
}
