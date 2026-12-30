// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential and concurrency harness for lib/lockref.  It executes
 * the exact machine code in the renamed GCC oracle object and in the genuine
 * Rust object, with a small validation-only implementation of the raw spinlock
 * externs.  Sequential and orchestrated lock-holder transitions are compared
 * bit-for-bit; true concurrent runs verify ownership/count invariants because
 * their interleavings are intentionally timing dependent.  Not part of the
 * kernel build.
 */
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <limits.h>

struct lockref {
    union {
        uint64_t lock_count;
        struct {
            uint32_t lock;
            int32_t count;
        };
    };
};

_Static_assert(sizeof(struct lockref) == 8, "lockref size");
_Static_assert(_Alignof(struct lockref) == 8, "lockref alignment");

extern void lockref_get_oracle(struct lockref *lockref);
extern bool lockref_get_not_zero_oracle(struct lockref *lockref);
extern int lockref_put_return_oracle(struct lockref *lockref);
extern bool lockref_put_or_lock_oracle(struct lockref *lockref);
extern void lockref_mark_dead_oracle(struct lockref *lockref);
extern bool lockref_get_not_dead_oracle(struct lockref *lockref);

extern void lockref_get(struct lockref *lockref);
extern bool lockref_get_not_zero(struct lockref *lockref);
extern int lockref_put_return(struct lockref *lockref);
extern bool lockref_put_or_lock(struct lockref *lockref);
extern void lockref_mark_dead(struct lockref *lockref);
extern bool lockref_get_not_dead(struct lockref *lockref);

/* Validation-only raw spinlock composition.  The active qspinlock unlocked
 * state is a zero dword and any nonzero value is unavailable to lockref's
 * fast path.  Value one is the uncontended locked state.  GCC atomics give
 * ordinary host acquire/release ordering for the orchestration below.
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

typedef void (*get_fn)(struct lockref *);
typedef bool (*bool_fn)(struct lockref *);
typedef int (*put_return_fn)(struct lockref *);

struct implementation {
    const char *name;
    get_fn get;
    bool_fn get_not_zero;
    put_return_fn put_return;
    bool_fn put_or_lock;
    get_fn mark_dead;
    bool_fn get_not_dead;
};

static const struct implementation implementations[] = {
    { "oracle", lockref_get_oracle, lockref_get_not_zero_oracle,
      lockref_put_return_oracle, lockref_put_or_lock_oracle,
      lockref_mark_dead_oracle, lockref_get_not_dead_oracle },
    { "rust", lockref_get, lockref_get_not_zero, lockref_put_return,
      lockref_put_or_lock, lockref_mark_dead, lockref_get_not_dead },
};

static uint64_t checks;
static uint64_t failures;

static void note_failure(const char *what, const char *implementation,
                         int32_t input, uint64_t oracle, uint64_t rust)
{
    if (failures < 30) {
        fprintf(stderr,
                "lockref mismatch: %s implementation=%s input=%d oracle=0x%llx rust=0x%llx\n",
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

static int32_t count_from_word(uint64_t word)
{
    return (int32_t)(uint32_t)(word >> 32);
}

static uint32_t lock_from_word(uint64_t word)
{
    return (uint32_t)word;
}

static uint64_t make_word(int32_t count, uint32_t lock)
{
    return ((uint64_t)(uint32_t)count << 32) | lock;
}

static int32_t wrapping_add_count(int32_t count, int32_t delta)
{
    return (int32_t)((uint32_t)count + (uint32_t)delta);
}

enum operation {
    OP_GET,
    OP_GET_NOT_ZERO,
    OP_PUT_RETURN,
    OP_PUT_OR_LOCK,
    OP_GET_NOT_DEAD,
};

struct result {
    int ret;
    bool has_ret;
    uint64_t word;
};

static void capture_result(struct lockref *lockref, int ret, bool has_ret,
                           struct result *out)
{
    out->ret = ret;
    out->has_ret = has_ret;
    out->word = __atomic_load_n(&lockref->lock_count, __ATOMIC_RELAXED);
}

static void execute_simple(const struct implementation *implementation,
                           enum operation operation, int32_t count,
                           struct result *out)
{
    struct lockref lockref;

    __atomic_store_n(&lockref.lock_count, make_word(count, 0), __ATOMIC_RELAXED);
    switch (operation) {
    case OP_GET:
        implementation->get(&lockref);
        capture_result(&lockref, 0, false, out);
        break;
    case OP_GET_NOT_ZERO:
        capture_result(&lockref, implementation->get_not_zero(&lockref), true, out);
        break;
    case OP_PUT_RETURN:
        capture_result(&lockref, implementation->put_return(&lockref), true, out);
        break;
    case OP_PUT_OR_LOCK:
        capture_result(&lockref, implementation->put_or_lock(&lockref), true, out);
        break;
    case OP_GET_NOT_DEAD:
        capture_result(&lockref, implementation->get_not_dead(&lockref), true, out);
        break;
    }
}

static const char *operation_name(enum operation operation)
{
    switch (operation) {
    case OP_GET: return "lockref_get";
    case OP_GET_NOT_ZERO: return "lockref_get_not_zero";
    case OP_PUT_RETURN: return "lockref_put_return";
    case OP_PUT_OR_LOCK: return "lockref_put_or_lock";
    case OP_GET_NOT_DEAD: return "lockref_get_not_dead";
    }
    return "unknown";
}

static void model_simple(enum operation operation, int32_t count,
                         int *expected_ret, bool *expected_has_ret,
                         uint64_t *expected_word)
{
    int32_t new_count = count;
    uint32_t lock = 0;
    bool has_ret = true;
    int ret = 0;

    switch (operation) {
    case OP_GET:
        new_count = wrapping_add_count(count, 1);
        has_ret = false;
        break;
    case OP_GET_NOT_ZERO:
        ret = count > 0;
        if (count > 0)
            new_count = wrapping_add_count(count, 1);
        break;
    case OP_PUT_RETURN:
        if (count > 0) {
            new_count = wrapping_add_count(count, -1);
            ret = new_count;
        } else {
            ret = -1;
        }
        break;
    case OP_PUT_OR_LOCK:
        if (count > 1) {
            new_count = wrapping_add_count(count, -1);
            ret = 1;
        } else {
            /* The uncontended fallback acquires and deliberately retains it. */
            lock = 1;
            ret = 0;
        }
        break;
    case OP_GET_NOT_DEAD:
        ret = count >= 0;
        if (count >= 0)
            new_count = wrapping_add_count(count, 1);
        break;
    }

    *expected_ret = ret;
    *expected_has_ret = has_ret;
    *expected_word = make_word(new_count, lock);
}

static void compare_simple(enum operation operation, int32_t count)
{
    struct result oracle;
    struct result rust;
    int expected_ret;
    bool expected_has_ret;
    uint64_t expected_word;
    const char *name = operation_name(operation);

    execute_simple(&implementations[0], operation, count, &oracle);
    execute_simple(&implementations[1], operation, count, &rust);
    model_simple(operation, count, &expected_ret, &expected_has_ret, &expected_word);

    checks++;
    if (oracle.word != rust.word)
        note_failure(name, "final-word", count, oracle.word, rust.word);
    checks++;
    if (oracle.has_ret != rust.has_ret || oracle.ret != rust.ret)
        note_failure(name, "return", count, (uint64_t)oracle.ret, (uint64_t)rust.ret);
    check_bool(oracle.word == expected_word, name, "oracle-model", count);
    if (expected_has_ret)
        check_bool(oracle.ret == expected_ret, name, "oracle-return-model", count);
}

static void compare_mark_dead(int32_t count)
{
    struct result results[2];
    size_t i;

    for (i = 0; i < 2; i++) {
        struct lockref lockref;

        __atomic_store_n(&lockref.lock_count, make_word(count, 0), __ATOMIC_RELAXED);
        _raw_spin_lock(&lockref.lock);
        implementations[i].mark_dead(&lockref);
        capture_result(&lockref, 0, false, &results[i]);
        _raw_spin_unlock(&lockref.lock);
    }

    checks++;
    if (results[0].word != results[1].word)
        note_failure("lockref_mark_dead", "final-word", count,
                     results[0].word, results[1].word);
    check_bool(count_from_word(results[0].word) == -128,
               "lockref_mark_dead", "oracle-model", count);
    check_bool(lock_from_word(results[0].word) != 0,
               "lockref_mark_dead lock-retained-during-call", "oracle-model", count);
}

struct release_context {
    struct lockref *lockref;
    unsigned int baseline;
    bool change_count;
    int32_t new_count;
};

static void *release_after_lock_entry(void *arg)
{
    struct release_context *context = arg;

    while (__atomic_load_n(&raw_spin_lock_entries, __ATOMIC_RELAXED) == context->baseline)
        sched_yield();

    if (context->change_count) {
        uint64_t old = __atomic_load_n(&context->lockref->lock_count, __ATOMIC_RELAXED);
        uint64_t changed = (old & 0xffffffffULL) |
            ((uint64_t)(uint32_t)context->new_count << 32);
        __atomic_store_n(&context->lockref->lock_count, changed, __ATOMIC_RELAXED);
    }
    __atomic_store_n(&context->lockref->lock, 0, __ATOMIC_RELEASE);
    return NULL;
}

struct forced_case {
    enum operation operation;
    int32_t initial;
    bool change_count;
    int32_t new_count;
    int expected_ret;
    bool check_ret;
    int32_t expected_count;
    uint32_t expected_lock;
};

static void execute_forced(const struct implementation *implementation,
                           const struct forced_case *test, struct result *out)
{
    struct lockref lockref;
    struct release_context context;
    pthread_t release_thread;
    int rc;

    __atomic_store_n(&lockref.lock_count, make_word(test->initial, 1), __ATOMIC_RELAXED);
    context.lockref = &lockref;
    context.baseline = __atomic_load_n(&raw_spin_lock_entries, __ATOMIC_RELAXED);
    context.change_count = test->change_count;
    context.new_count = test->new_count;

    rc = pthread_create(&release_thread, NULL, release_after_lock_entry, &context);
    if (rc != 0) {
        fprintf(stderr, "pthread_create release failed: %d\n", rc);
        exit(2);
    }

    switch (test->operation) {
    case OP_GET:
        implementation->get(&lockref);
        capture_result(&lockref, 0, false, out);
        break;
    case OP_GET_NOT_ZERO:
        capture_result(&lockref, implementation->get_not_zero(&lockref), true, out);
        break;
    case OP_PUT_OR_LOCK:
        capture_result(&lockref, implementation->put_or_lock(&lockref), true, out);
        break;
    case OP_GET_NOT_DEAD:
        capture_result(&lockref, implementation->get_not_dead(&lockref), true, out);
        break;
    case OP_PUT_RETURN:
        fprintf(stderr, "internal harness error: put_return does not enter the lock\n");
        exit(2);
    }

    rc = pthread_join(release_thread, NULL);
    if (rc != 0) {
        fprintf(stderr, "pthread_join release failed: %d\n", rc);
        exit(2);
    }
}

static void compare_forced(const struct forced_case *test)
{
    struct result oracle;
    struct result rust;
    const char *name = operation_name(test->operation);

    execute_forced(&implementations[0], test, &oracle);
    execute_forced(&implementations[1], test, &rust);

    checks++;
    if (oracle.word != rust.word)
        note_failure(name, "forced-final-word", test->initial, oracle.word, rust.word);
    checks++;
    if (oracle.ret != rust.ret)
        note_failure(name, "forced-return", test->initial,
                     (uint64_t)oracle.ret, (uint64_t)rust.ret);
    check_bool(count_from_word(oracle.word) == test->expected_count,
               name, "forced-count-model", test->initial);
    check_bool(lock_from_word(oracle.word) == test->expected_lock,
               name, "forced-lock-model", test->initial);
    if (test->check_ret)
        check_bool(oracle.ret == test->expected_ret, name,
                   "forced-return-model", test->initial);
}

static void compare_locked_put_return(int32_t count)
{
    struct result results[2];
    size_t i;

    for (i = 0; i < 2; i++) {
        struct lockref lockref;

        __atomic_store_n(&lockref.lock_count, make_word(count, 1), __ATOMIC_RELAXED);
        capture_result(&lockref, implementations[i].put_return(&lockref), true,
                       &results[i]);
    }

    checks++;
    if (results[0].word != results[1].word)
        note_failure("lockref_put_return locked", "final-word", count,
                     results[0].word, results[1].word);
    checks++;
    if (results[0].ret != results[1].ret)
        note_failure("lockref_put_return locked", "return", count,
                     (uint64_t)results[0].ret, (uint64_t)results[1].ret);
    check_bool(results[0].ret == -1, "locked put_return return", "model", count);
    check_bool(results[0].word == make_word(count, 1),
               "locked put_return unchanged", "model", count);
}

struct trace_event {
    uint64_t word;
    int ret;
};

/* A deterministic lifecycle trace in which the harness manipulates the shared
 * word between calls.  Those writes stand for races that have already been
 * won or lost before the next out-of-line operation starts; they make the
 * resulting fallback/fast-path state transitions deterministic even though a
 * single-threaded host cannot interpose inside one architectural cmpxchg.
 */
static void run_lifecycle_trace(const struct implementation *implementation,
                                struct trace_event trace[9])
{
    struct lockref lockref;

    __atomic_store_n(&lockref.lock_count, make_word(2, 0), __ATOMIC_RELAXED);

    /* count 2 -> 1 through the cmpxchg fast path. */
    trace[0].ret = implementation->put_or_lock(&lockref);
    trace[0].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);

    /* count 1 cannot be put: fallback acquires and retains the lock. */
    trace[1].ret = implementation->put_or_lock(&lockref);
    trace[1].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);

    /* Simulate a reference reinstatement that happens before the retained
     * lock is released, then release it.  The next operation must observe the
     * changed count rather than the stale pre-lock count.
     */
    __atomic_store_n(&lockref.lock_count, make_word(2, 1), __ATOMIC_RELAXED);
    _raw_spin_unlock(&lockref.lock);
    trace[2].ret = implementation->put_or_lock(&lockref);
    trace[2].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);

    /* A locked combined word makes put_return lose immediately without taking
     * the lock or changing the count.
     */
    __atomic_store_n(&lockref.lock_count, make_word(1, 1), __ATOMIC_RELAXED);
    trace[3].ret = implementation->put_return(&lockref);
    trace[3].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);

    /* After the simulated locker departs, count 1 again transfers lock
     * ownership to the caller.
     */
    __atomic_store_n(&lockref.lock_count, make_word(1, 0), __ATOMIC_RELAXED);
    trace[4].ret = implementation->put_or_lock(&lockref);
    trace[4].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);

    /* Mark dead while that lock is legitimately held, then release it. */
    implementation->mark_dead(&lockref);
    trace[5].ret = 0;
    trace[5].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);
    _raw_spin_unlock(&lockref.lock);

    trace[6].ret = implementation->get_not_zero(&lockref);
    trace[6].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);
    trace[7].ret = implementation->get_not_dead(&lockref);
    trace[7].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);
    trace[8].ret = implementation->put_return(&lockref);
    trace[8].word = __atomic_load_n(&lockref.lock_count, __ATOMIC_RELAXED);
}

static void compare_lifecycle_trace(void)
{
    static const struct trace_event expected[9] = {
        { 0, 1 }, { 0, 0 }, { 0, 1 }, { 0, -1 }, { 0, 0 },
        { 0, 0 }, { 0, 0 }, { 0, 0 }, { 0, -1 },
    };
    static const int32_t expected_counts[9] = {
        1, 1, 1, 1, 1, -128, -128, -128, -128,
    };
    static const uint32_t expected_locks[9] = {
        0, 1, 0, 1, 1, 1, 0, 0, 0,
    };
    struct trace_event oracle[9];
    struct trace_event rust[9];
    size_t i;

    run_lifecycle_trace(&implementations[0], oracle);
    run_lifecycle_trace(&implementations[1], rust);
    for (i = 0; i < 9; i++) {
        checks++;
        if (oracle[i].word != rust[i].word || oracle[i].ret != rust[i].ret)
            note_failure("lifecycle trace", "oracle-rust", (int32_t)i,
                         oracle[i].word, rust[i].word);
        check_bool(oracle[i].ret == expected[i].ret,
                   "lifecycle return model", "trace", (int32_t)i);
        check_bool(count_from_word(oracle[i].word) == expected_counts[i],
                   "lifecycle count model", "trace", (int32_t)i);
        check_bool(lock_from_word(oracle[i].word) == expected_locks[i],
                   "lifecycle lock model", "trace", (int32_t)i);
    }
}

#define CONCURRENT_THREADS 4
#define GET_ROUNDS 60000
#define MIXED_ROUNDS 35000

struct get_worker {
    get_fn get;
    struct lockref *lockref;
    pthread_barrier_t *barrier;
    int rounds;
};

static void *get_worker_main(void *arg)
{
    struct get_worker *worker = arg;
    int i;

    pthread_barrier_wait(worker->barrier);
    for (i = 0; i < worker->rounds; i++)
        worker->get(worker->lockref);
    return NULL;
}

static bool run_concurrent_get(const struct implementation *implementation,
                               uint64_t *final_count)
{
    struct lockref lockref;
    pthread_t threads[CONCURRENT_THREADS];
    struct get_worker workers[CONCURRENT_THREADS];
    pthread_barrier_t barrier;
    int base_count = 7;
    size_t i;
    bool ok = true;

    __atomic_store_n(&lockref.lock_count, make_word(base_count, 0), __ATOMIC_RELAXED);
    pthread_barrier_init(&barrier, NULL, CONCURRENT_THREADS);
    for (i = 0; i < CONCURRENT_THREADS; i++) {
        workers[i].get = implementation->get;
        workers[i].lockref = &lockref;
        workers[i].barrier = &barrier;
        workers[i].rounds = GET_ROUNDS;
        if (pthread_create(&threads[i], NULL, get_worker_main, &workers[i]) != 0) {
            fprintf(stderr, "pthread_create get worker failed\n");
            exit(2);
        }
    }
    for (i = 0; i < CONCURRENT_THREADS; i++) {
        if (pthread_join(threads[i], NULL) != 0) {
            fprintf(stderr, "pthread_join get worker failed\n");
            exit(2);
        }
    }
    pthread_barrier_destroy(&barrier);

    *final_count = (uint32_t)count_from_word(lockref.lock_count);
    checks++;
    if (*final_count != (uint64_t)base_count + CONCURRENT_THREADS * GET_ROUNDS)
        ok = false;
    checks++;
    if (lock_from_word(lockref.lock_count) != 0)
        ok = false;
    return ok;
}

struct mixed_worker {
    get_fn get;
    put_return_fn put_return;
    struct lockref *lockref;
    pthread_barrier_t *barrier;
    int rounds;
    uint64_t successful_puts;
    uint64_t bad_returns;
};

static void *mixed_worker_main(void *arg)
{
    struct mixed_worker *worker = arg;
    int i;

    pthread_barrier_wait(worker->barrier);
    for (i = 0; i < worker->rounds; i++) {
        int ret;

        worker->get(worker->lockref);
        ret = worker->put_return(worker->lockref);
        if (ret >= 0)
            worker->successful_puts++;
        else if (ret != -1)
            worker->bad_returns++;
    }
    return NULL;
}

static bool run_concurrent_mixed(const struct implementation *implementation,
                                 uint64_t *final_count, uint64_t *successful_puts)
{
    struct lockref lockref;
    pthread_t threads[CONCURRENT_THREADS];
    struct mixed_worker workers[CONCURRENT_THREADS];
    pthread_barrier_t barrier;
    uint64_t expected;
    size_t i;
    bool ok = true;

    __atomic_store_n(&lockref.lock_count, make_word(1, 0), __ATOMIC_RELAXED);
    pthread_barrier_init(&barrier, NULL, CONCURRENT_THREADS);
    *successful_puts = 0;
    for (i = 0; i < CONCURRENT_THREADS; i++) {
        workers[i].get = implementation->get;
        workers[i].put_return = implementation->put_return;
        workers[i].lockref = &lockref;
        workers[i].barrier = &barrier;
        workers[i].rounds = MIXED_ROUNDS;
        workers[i].successful_puts = 0;
        workers[i].bad_returns = 0;
        if (pthread_create(&threads[i], NULL, mixed_worker_main, &workers[i]) != 0) {
            fprintf(stderr, "pthread_create mixed worker failed\n");
            exit(2);
        }
    }
    for (i = 0; i < CONCURRENT_THREADS; i++) {
        if (pthread_join(threads[i], NULL) != 0) {
            fprintf(stderr, "pthread_join mixed worker failed\n");
            exit(2);
        }
        *successful_puts += workers[i].successful_puts;
        checks++;
        if (workers[i].bad_returns != 0)
            ok = false;
    }
    pthread_barrier_destroy(&barrier);

    *final_count = (uint32_t)count_from_word(lockref.lock_count);
    expected = 1 + (uint64_t)CONCURRENT_THREADS * MIXED_ROUNDS - *successful_puts;
    checks++;
    if (*final_count != expected)
        ok = false;
    checks++;
    if (*final_count == 0 || lock_from_word(lockref.lock_count) != 0)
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
        INT_MIN, INT_MIN + 1, -129, -128, -127, -2, -1, 0,
        1, 2, 3, 7, 127, 128, INT_MAX - 1, INT_MAX,
    };
    static const enum operation operations[] = {
        OP_GET, OP_GET_NOT_ZERO, OP_PUT_RETURN, OP_PUT_OR_LOCK, OP_GET_NOT_DEAD,
    };
    static const struct forced_case forced_cases[] = {
        { OP_GET, 3, false, 0, 0, false, 4, 0 },
        { OP_GET_NOT_ZERO, 3, false, 0, 1, true, 4, 0 },
        { OP_GET_NOT_ZERO, 0, false, 0, 0, true, 0, 0 },
        { OP_GET_NOT_ZERO, 0, true, 1, 1, true, 2, 0 },
        { OP_GET_NOT_ZERO, 1, true, 0, 0, true, 0, 0 },
        { OP_PUT_OR_LOCK, 3, false, 0, 1, true, 2, 0 },
        { OP_PUT_OR_LOCK, 1, false, 0, 0, true, 1, 1 },
        { OP_PUT_OR_LOCK, 1, true, 2, 1, true, 1, 0 },
        { OP_PUT_OR_LOCK, 2, true, 1, 0, true, 1, 1 },
        { OP_GET_NOT_DEAD, -128, false, 0, 0, true, -128, 0 },
        { OP_GET_NOT_DEAD, -128, true, 0, 1, true, 1, 0 },
        { OP_GET_NOT_DEAD, 0, true, -128, 0, true, -128, 0 },
    };
    size_t i;
    size_t j;
    uint32_t random_state = 0x8f3a2c19;
    uint64_t oracle_final;
    uint64_t rust_final;
    uint64_t oracle_mixed_final;
    uint64_t rust_mixed_final;
    uint64_t oracle_puts;
    uint64_t rust_puts;
    bool oracle_ok;
    bool rust_ok;

    for (i = 0; i < sizeof(boundaries) / sizeof(boundaries[0]); i++) {
        for (j = 0; j < sizeof(operations) / sizeof(operations[0]); j++)
            compare_simple(operations[j], boundaries[i]);
        compare_mark_dead(boundaries[i]);
    }

    for (i = 0; i < 12000; i++) {
        int32_t count = (int32_t)xorshift32(&random_state);
        for (j = 0; j < sizeof(operations) / sizeof(operations[0]); j++)
            compare_simple(operations[j], count);
    }

    for (i = 0; i < sizeof(forced_cases) / sizeof(forced_cases[0]); i++)
        compare_forced(&forced_cases[i]);

    compare_locked_put_return(1);
    compare_locked_put_return(7);
    compare_locked_put_return(-128);
    compare_lifecycle_trace();

    oracle_ok = run_concurrent_get(&implementations[0], &oracle_final);
    rust_ok = run_concurrent_get(&implementations[1], &rust_final);
    checks++;
    if (!oracle_ok || !rust_ok || oracle_final != rust_final)
        note_failure("concurrent lockref_get count", "invariant", 0,
                     oracle_final, rust_final);

    oracle_ok = run_concurrent_mixed(&implementations[0], &oracle_mixed_final, &oracle_puts);
    rust_ok = run_concurrent_mixed(&implementations[1], &rust_mixed_final, &rust_puts);
    checks++;
    if (!oracle_ok || !rust_ok)
        note_failure("concurrent mixed count ownership", "invariant", 0,
                     oracle_mixed_final, rust_mixed_final);

    printf("lockref differential: checks=%llu failures=%llu concurrent_get_final oracle=%llu rust=%llu mixed_final oracle=%llu rust=%llu mixed_successful_puts oracle=%llu rust=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures,
           (unsigned long long)oracle_final, (unsigned long long)rust_final,
           (unsigned long long)oracle_mixed_final, (unsigned long long)rust_mixed_final,
           (unsigned long long)oracle_puts, (unsigned long long)rust_puts);
    return failures == 0 ? 0 : 1;
}
