// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for lib/once.  It executes the exact machine
 * code in the renamed GCC oracle object and in the genuine Rust object against
 * a harness-controlled allocation, locking, static-key, and workqueue
 * environment.  Validation-only tooling; not part of the kernel build.
 */
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <sys/mman.h>

#define WORK_DATA_INIT_NO_POOL 0x000fffffffe00000ULL
#define WORK_CPU_UNBOUND_C 2
#define MAX_EVENTS 512
#define MAX_THREADS 8

/* ---- harness-controlled execution environment ------------------------- */

void *kmalloc_caches[2][14];
void *system_percpu_wq = (void *)0x5a5a5a5a;

struct event {
    int code;
    uint64_t a;
    uint64_t b;
    uint64_t c;
};

enum {
    EV_ALLOC = 1,
    EV_FREE = 2,
    EV_QUEUE = 3,
    EV_MUTEX_LOCK = 4,
    EV_MUTEX_UNLOCK = 5,
    EV_SPIN_LOCK = 6,
    EV_SPIN_UNLOCK = 7,
    EV_WORK_SHAPE = 8,
};

static struct event events[MAX_EVENTS];
static uint32_t event_count;
static uint32_t alloc_events;
static uint32_t free_events;
static uint32_t queue_events;
static int fail_next_allocation;
static int queue_autodrain;

static void record_event(int code, uint64_t a, uint64_t b, uint64_t c)
{
    uint32_t n = __atomic_add_fetch(&event_count, 1, __ATOMIC_RELAXED) - 1;
    if (n < MAX_EVENTS) {
        events[n].code = code;
        events[n].a = a;
        events[n].b = b;
        events[n].c = c;
    }
}

/* Guarded validation allocator.  once_work is 48 bytes; place the object at
 * the end of a writable page followed directly by a PROT_NONE page.  This is
 * harness infrastructure only: it avoids depending on libc heap layout while
 * also catching any out-of-object trailing write in either implementation.
 */
static void *guarded_alloc(size_t size)
{
    size_t len;
    void *base;
    void *obj;

    if (!size)
        size = 1;
    len = (size + 4095 + 4096) & ~(size_t)4095;
    base = mmap(NULL, len, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (base == MAP_FAILED)
        return NULL;
    if (mprotect((char *)base + len - 4096, 4096, PROT_NONE)) {
        munmap(base, len);
        return NULL;
    }
    obj = (char *)base + (len - 4096) - size;
    memset(obj, 0, size);
    return obj;
}

static void guarded_free(void *ptr)
{
    uintptr_t base = (uintptr_t)ptr & ~(uintptr_t)4095;

    /* All allocations made by the kmalloc caller in this unit are smaller
     * than one page and are placed at the end of their first writable page.
     */
    munmap((void *)base, 8192);
}

void *__kmalloc_cache_noprof(void *cache, unsigned int flags, size_t size)
{
    record_event(EV_ALLOC, (uint64_t)(uintptr_t)cache, flags, size);
    __atomic_add_fetch(&alloc_events, 1, __ATOMIC_RELAXED);
    if (__atomic_exchange_n(&fail_next_allocation, 0, __ATOMIC_ACQUIRE))
        return NULL;
    return guarded_alloc(size);
}

void kfree(const void *ptr)
{
    record_event(EV_FREE, (uint64_t)(uintptr_t)ptr, 0, 0);
    __atomic_add_fetch(&free_events, 1, __ATOMIC_RELAXED);
    if (ptr)
        guarded_free((void *)ptr);
}

/* The lock implementations model the active zero-unlocked four-byte machine
 * word.  They are shared validation doubles for both objects; each object has
 * its own private static lock storage, so no cross-implementation state leaks.
 */
static void spinlock_acquire(uint32_t *lock)
{
    uint32_t expected = 0;
    unsigned int spins = 0;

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

static void spinlock_release(uint32_t *lock)
{
    __atomic_store_n(lock, 0, __ATOMIC_RELEASE);
}

unsigned long _raw_spin_lock_irqsave(void *lock)
{
    record_event(EV_SPIN_LOCK, (uint64_t)(uintptr_t)lock, 0, 0);
    spinlock_acquire((uint32_t *)lock);
    return 0x202UL;
}

void _raw_spin_unlock_irqrestore(void *lock, unsigned long flags)
{
    record_event(EV_SPIN_UNLOCK, (uint64_t)(uintptr_t)lock, flags, 0);
    if (flags != 0x202UL) {
        fprintf(stderr, "once harness: corrupt irq flags 0x%lx\n", flags);
        abort();
    }
    spinlock_release((uint32_t *)lock);
}

void mutex_lock(void *lock)
{
    record_event(EV_MUTEX_LOCK, (uint64_t)(uintptr_t)lock, 0, 0);
    spinlock_acquire((uint32_t *)lock);
}

void mutex_unlock(void *lock)
{
    record_event(EV_MUTEX_UNLOCK, (uint64_t)(uintptr_t)lock, 0, 0);
    spinlock_release((uint32_t *)lock);
}

/* work_struct layout in the active object: qword data at 0, list next/prev at
 * 8/16, callback pointer at 24; once_work key/module are at 32/40.
 */
struct work_capture {
    uint64_t data;
    uint64_t next;
    uint64_t prev;
    uint64_t func;
    uint64_t key;
    uint64_t module;
    uint64_t selfref;
    int cpu_matches;
    int wq_matches;
};

static struct work_capture last_work;
static int have_queued_work;
static void *queued_work;

static uint64_t load64(void *p, size_t off)
{
    uint64_t v;
    memcpy(&v, (unsigned char *)p + off, sizeof(v));
    return v;
}

static void capture_work(int cpu, void *wq, void *work)
{
    last_work.data = load64(work, 0);
    last_work.next = load64(work, 8);
    last_work.prev = load64(work, 16);
    last_work.func = load64(work, 24);
    last_work.key = load64(work, 32);
    last_work.module = load64(work, 40);
    last_work.selfref = ((uint64_t)(uintptr_t)work + 8 == last_work.next &&
                         (uint64_t)(uintptr_t)work + 8 == last_work.prev);
    last_work.cpu_matches = cpu == WORK_CPU_UNBOUND_C;
    last_work.wq_matches = wq == system_percpu_wq;
}

static void call_deferred(void *work)
{
    void (*func)(void *) = (void (*)(void *))(uintptr_t)load64(work, 24);
    func(work);
}

bool queue_work_on(int cpu, void *wq, void *work)
{
    record_event(EV_QUEUE, (uint64_t)(uintptr_t)work, (uint64_t)cpu,
                 (uint64_t)(uintptr_t)wq);
    __atomic_add_fetch(&queue_events, 1, __ATOMIC_RELAXED);
    capture_work(cpu, wq, work);
    if (queue_autodrain) {
        call_deferred(work);
    } else {
        queued_work = work;
        have_queued_work = 1;
    }
    return true;
}

/* ---- implementation entry points --------------------------------------- */

extern bool __do_once_start_oracle(bool *done, unsigned long *flags);
extern void __do_once_done_oracle(bool *done, void *key, unsigned long *flags,
                                  void *module);
extern bool __do_once_sleepable_start_oracle(bool *done);
extern void __do_once_sleepable_done_oracle(bool *done, void *key, void *module);

extern bool __do_once_start(bool *done, unsigned long *flags);
extern void __do_once_done(bool *done, void *key, unsigned long *flags,
                           void *module);
extern bool __do_once_sleepable_start(bool *done);
extern void __do_once_sleepable_done(bool *done, void *key, void *module);

struct implementation {
    const char *name;
    bool (*start)(bool *, unsigned long *);
    void (*done)(bool *, void *, unsigned long *, void *);
    bool (*sleep_start)(bool *);
    void (*sleep_done)(bool *, void *, void *);
};

static const struct implementation implementations[] = {
    { "oracle", __do_once_start_oracle, __do_once_done_oracle,
      __do_once_sleepable_start_oracle, __do_once_sleepable_done_oracle },
    { "rust", __do_once_start, __do_once_done,
      __do_once_sleepable_start, __do_once_sleepable_done },
};

/* ---- comparison/check infrastructure ------------------------------------ */

static uint64_t checks;
static uint64_t failures;

static void fail_u64(const char *what, uint64_t oracle, uint64_t rust)
{
    if (failures < 40)
        fprintf(stderr, "once mismatch: %s oracle=0x%llx rust=0x%llx\n",
                what, (unsigned long long)oracle, (unsigned long long)rust);
    failures++;
}

static void check_u64(uint64_t oracle, uint64_t rust, const char *what)
{
    checks++;
    if (oracle != rust)
        fail_u64(what, oracle, rust);
}

static void check_true(int condition, const char *what)
{
    checks++;
    if (!condition) {
        if (failures < 40)
            fprintf(stderr, "once harness invariant failed: %s\n", what);
        failures++;
    }
}

static uint64_t event_signature(void)
{
    uint64_t sig = 1469598103934665603ULL;
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;

    for (uint32_t i = 0; i < n; i++) {
        uint64_t vals[4] = {
            (uint64_t)events[i].code, events[i].a, events[i].b, events[i].c
        };
        /* Addresses are intentionally folded to classes: allocation/work
         * pointers differ between implementations, while flags/sizes/cpu/key
         * payload classes remain exact.
         */
        if (events[i].code == EV_ALLOC) {
            vals[0] = 1;
            vals[1] = 0x64cac4e; /* cache object class, payload is flags/size */
        } else if (events[i].code == EV_FREE || events[i].code == EV_QUEUE) {
            vals[1] = 0;
        } else if (events[i].code == EV_MUTEX_LOCK || events[i].code == EV_MUTEX_UNLOCK ||
                   events[i].code == EV_SPIN_LOCK || events[i].code == EV_SPIN_UNLOCK) {
            vals[1] = 0;
        }
        for (int j = 0; j < 4; j++) {
            sig ^= vals[j] + 0x9e3779b97f4a7c15ULL + (sig << 6) + (sig >> 2);
            sig *= 1099511628211ULL;
        }
    }
    return sig;
}

static void reset_environment(void)
{
    memset(events, 0, sizeof(events));
    event_count = 0;
    alloc_events = 0;
    free_events = 0;
    queue_events = 0;
    fail_next_allocation = 0;
    queue_autodrain = 0;
    memset(&last_work, 0, sizeof(last_work));
    have_queued_work = 0;
    queued_work = NULL;
    memset(kmalloc_caches, 0, sizeof(kmalloc_caches));
    kmalloc_caches[0][6] = (void *)0x64cac4e;
}

static uint64_t work_shape_score(const struct work_capture *w,
                                 const void *expected_key,
                                 const void *expected_module)
{
    uint64_t score = 0;

    if (w->data == WORK_DATA_INIT_NO_POOL)
        score |= 1ULL << 0;
    if (w->selfref)
        score |= 1ULL << 1;
    if ((w->next & 7) == 0)
        score |= 1ULL << 2;
    if (w->func != 0)
        score |= 1ULL << 3;
    if (w->key == (uint64_t)(uintptr_t)expected_key)
        score |= 1ULL << 4;
    if (w->module == (uint64_t)(uintptr_t)expected_module)
        score |= 1ULL << 5;
    if (w->cpu_matches)
        score |= 1ULL << 6;
    if (w->wq_matches)
        score |= 1ULL << 7;
    return score;
}

struct serialized_result {
    uint64_t first_start;
    uint64_t flags_after_start;
    uint64_t second_start;
    uint64_t second_flags;
    uint64_t key_final;
    uint64_t alloc_events;
    uint64_t free_events;
    uint64_t queue_events;
    uint64_t events_sig;
    uint64_t work_shape;
};

static struct serialized_result run_serialized(const struct implementation *impl,
                                               int sleepable, int inject_failure,
                                               int key_after_queue)
{
    struct serialized_result r;
    bool done = false;
    int key = 1;
    unsigned long flags = 0xdeadbeefUL;
    int module_dummy = 0;
    void *module = &module_dummy;
    bool first;

    reset_environment();
    memset(&r, 0, sizeof(r));
    fail_next_allocation = inject_failure;

    if (sleepable)
        first = impl->sleep_start(&done);
    else
        first = impl->start(&done, &flags);
    r.first_start = first;
    r.flags_after_start = flags;
    check_true(first, "initial start admits the initializer");

    if (sleepable) {
        impl->sleep_done(&done, &key, module);
    } else {
        impl->done(&done, &key, &flags, module);
    }

    if (!inject_failure) {
        check_true(queue_events == 1, "successful allocation queues exactly one work item");
        if (key_after_queue >= 0)
            key = key_after_queue;
        if (!queue_autodrain && have_queued_work) {
            r.work_shape = work_shape_score(&last_work, &key, module);
            call_deferred(queued_work);
            have_queued_work = 0;
        }
    } else {
        check_true(queue_events == 0, "allocation failure queues no work item");
    }

    flags = 0xdeadbeefUL;
    if (sleepable)
        r.second_start = impl->sleep_start(&done);
    else
        r.second_start = impl->start(&done, &flags);
    r.second_flags = flags;
    r.key_final = (uint32_t)key;
    r.alloc_events = alloc_events;
    r.free_events = free_events;
    r.queue_events = queue_events;
    r.events_sig = event_signature();
    return r;
}

static void compare_serialized(void)
{
    for (int sleepable = 0; sleepable <= 1; sleepable++) {
        for (int failure = 0; failure <= 1; failure++) {
            struct serialized_result o = {0}, r = {0};
            struct work_capture wo = last_work, wr = last_work;
            (void)wo; (void)wr;
            o = run_serialized(&implementations[0], sleepable, failure, -1);
            r = run_serialized(&implementations[1], sleepable, failure, -1);
            check_u64(o.first_start, r.first_start, "serialized first start");
            check_u64(o.flags_after_start, r.flags_after_start, "serialized flags after start");
            check_u64(o.second_start, r.second_start, "serialized repeat start");
            check_u64(o.second_flags, r.second_flags, "serialized repeat flags");
            check_u64(o.key_final, r.key_final, "serialized final key");
            check_u64(o.alloc_events, r.alloc_events, "serialized allocation count");
            check_u64(o.free_events, r.free_events, "serialized free count");
            check_u64(o.queue_events, r.queue_events, "serialized queue count");
            check_u64(o.events_sig, r.events_sig, "serialized event stream");
            if (!failure)
                check_u64(o.work_shape, r.work_shape, "serialized work shape");
        }
    }

    /* Deferred-disable edge: if the enabled count is no longer exactly one by
     * callback time, the no-jump-label static_branch_disable leaves it unchanged.
     */
    for (int sleepable = 0; sleepable <= 1; sleepable++) {
        struct serialized_result o = run_serialized(&implementations[0], sleepable, 0, 2);
        struct serialized_result r = run_serialized(&implementations[1], sleepable, 0, 2);
        check_u64(o.key_final, r.key_final, "deferred enabled-count-two final key");
        check_u64(2, o.key_final, "deferred enabled-count-two remains enabled");
        check_u64(o.events_sig, r.events_sig, "deferred count-two event stream");
    }
}

/* ---- exactly-once contention -------------------------------------------- */

struct race_context {
    const struct implementation *impl;
    bool done;
    int key;
    uint32_t winners;
    uint32_t losers;
    int sleepable;
    pthread_barrier_t start_barrier;
};

static void *race_thread(void *arg)
{
    struct race_context *ctx = arg;
    unsigned long flags = 0;
    bool won;

    pthread_barrier_wait(&ctx->start_barrier);
    if (ctx->sleepable)
        won = ctx->impl->sleep_start(&ctx->done);
    else
        won = ctx->impl->start(&ctx->done, &flags);
    if (won) {
        __atomic_add_fetch(&ctx->winners, 1, __ATOMIC_RELAXED);
        if (ctx->sleepable)
            ctx->impl->sleep_done(&ctx->done, &ctx->key, NULL);
        else
            ctx->impl->done(&ctx->done, &ctx->key, &flags, NULL);
    } else {
        __atomic_add_fetch(&ctx->losers, 1, __ATOMIC_RELAXED);
    }
    return NULL;
}

static uint64_t run_contention(const struct implementation *impl, int rounds, int sleepable)
{
    uint64_t score = 0;

    for (int round = 0; round < rounds; round++) {
        struct race_context ctx;
        pthread_t threads[MAX_THREADS];

        reset_environment();
        queue_autodrain = 1;
        memset(&ctx, 0, sizeof(ctx));
        ctx.impl = impl;
        ctx.key = 1;
        ctx.sleepable = sleepable;
        pthread_barrier_init(&ctx.start_barrier, NULL, MAX_THREADS);

        for (int i = 0; i < MAX_THREADS; i++) {
            int rc = pthread_create(&threads[i], NULL, race_thread, &ctx);
            if (rc) {
                fprintf(stderr, "pthread_create failed: %d\n", rc);
                abort();
            }
        }
        for (int i = 0; i < MAX_THREADS; i++)
            pthread_join(threads[i], NULL);
        pthread_barrier_destroy(&ctx.start_barrier);

        checks += 5;
        if (ctx.winners != 1 || ctx.losers != MAX_THREADS - 1 || ctx.key != 0 ||
            alloc_events != 1 || free_events != 1) {
            if (failures < 40)
                fprintf(stderr,
                        "once contention mismatch impl=%s round=%d winners=%u losers=%u key=%d alloc=%u free=%u\n",
                        impl->name, round, ctx.winners, ctx.losers, ctx.key,
                        alloc_events, free_events);
            failures++;
        } else {
            score++;
        }
    }
    return score;
}

/* ---- serialized-caller wait behavior ------------------------------------ */

struct wait_context {
    const struct implementation *impl;
    bool done;
    int key;
    volatile uint32_t second_returned;
    volatile uint32_t second_result;
    int sleepable;
};

static void *waiting_second_thread(void *arg)
{
    struct wait_context *ctx = arg;
    unsigned long flags = 0;
    bool ret;

    if (ctx->sleepable)
        ret = ctx->impl->sleep_start(&ctx->done);
    else
        ret = ctx->impl->start(&ctx->done, &flags);
    __atomic_store_n(&ctx->second_result, ret, __ATOMIC_RELEASE);
    __atomic_store_n(&ctx->second_returned, 1, __ATOMIC_RELEASE);
    return NULL;
}

static void tiny_sleep_ms(int ms)
{
    struct timespec ts = { .tv_sec = ms / 1000, .tv_nsec = (long)(ms % 1000) * 1000000L };
    nanosleep(&ts, NULL);
}

static uint64_t run_wait_probe(const struct implementation *impl, int sleepable)
{
    struct wait_context ctx;
    pthread_t second;
    unsigned long flags = 0;
    bool first;
    uint64_t bits = 0;

    reset_environment();
    queue_autodrain = 1;
    memset(&ctx, 0, sizeof(ctx));
    ctx.impl = impl;
    ctx.key = 1;
    ctx.sleepable = sleepable;

    if (sleepable)
        first = impl->sleep_start(&ctx.done);
    else
        first = impl->start(&ctx.done, &flags);
    check_true(first, "wait-probe first start wins");

    if (pthread_create(&second, NULL, waiting_second_thread, &ctx)) {
        fprintf(stderr, "pthread_create wait probe failed\n");
        abort();
    }

    tiny_sleep_ms(30);
    if (!__atomic_load_n(&ctx.second_returned, __ATOMIC_ACQUIRE))
        bits |= 1ULL << 0; /* still waiting, as required */

    if (sleepable)
        impl->sleep_done(&ctx.done, &ctx.key, NULL);
    else
        impl->done(&ctx.done, &ctx.key, &flags, NULL);
    pthread_join(second, NULL);

    if (__atomic_load_n(&ctx.second_returned, __ATOMIC_ACQUIRE) == 1)
        bits |= 1ULL << 1;
    if (__atomic_load_n(&ctx.second_result, __ATOMIC_ACQUIRE) == 0)
        bits |= 1ULL << 2;
    if (ctx.key == 0)
        bits |= 1ULL << 3;
    if (alloc_events == 1 && free_events == 1)
        bits |= 1ULL << 4;
    return bits;
}

int main(void)
{
    compare_serialized();

    for (int sleepable = 0; sleepable <= 1; sleepable++) {
        uint64_t oracle_race = run_contention(&implementations[0], 240, sleepable);
        uint64_t rust_race = run_contention(&implementations[1], 240, sleepable);
        check_u64(oracle_race, rust_race, "exactly-once contention rounds");
        check_u64(240, oracle_race, "oracle exactly-once rounds all valid");
        check_u64(240, rust_race, "rust exactly-once rounds all valid");
    }

    for (int sleepable = 0; sleepable <= 1; sleepable++) {
        uint64_t o = run_wait_probe(&implementations[0], sleepable);
        uint64_t r = run_wait_probe(&implementations[1], sleepable);
        check_u64(o, r, sleepable ? "sleepable wait behavior" : "irqsafe wait behavior");
        check_u64(0x1f, o, sleepable ? "sleepable oracle wait bits" : "irqsafe oracle wait bits");
    }

    if (failures) {
        fprintf(stderr, "once differential FAIL: checks=%llu failures=%llu\n",
                (unsigned long long)checks, (unsigned long long)failures);
        return 1;
    }
    fprintf(stderr, "once differential PASS: checks=%llu failures=0\n",
            (unsigned long long)checks);
    return 0;
}
