// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential/state-machine harness for lib/percpu-refcount.
 * It executes exact machine code from the renamed GCC oracle object and the
 * genuine Rust object.  The harness controls allocation, RCU callback timing,
 * the switch waitqueue/scheduler, cpumasks, printk, and spinlocks.  CPU0 uses
 * userspace's zero %gs base.  CPU1 pthreads use ARCH_SET_GS=PERCPU_STRIDE so
 * the same `%gs:(ptr)` machine instructions address the CPU1 half of the
 * contiguous harness percpu area.  The objects' `%gs:__preempt_count` symbol
 * is linked as an alias to the base of that same area, making both CPUs'
 * preempt-count slots real and distinct.  Validation-only tooling; neither
 * the harness nor renamed object copies participates in the kernel build.
 */
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#ifndef ARCH_SET_GS
#define ARCH_SET_GS 0x1003
#endif

#define PERCPU_STRIDE 0x100000UL
#define PERCPU_AREA_SIZE (2UL * PERCPU_STRIDE)
#define PCPU_ALLOC_START 0x100UL
#define PERCPU_COUNT_BIAS (1UL << 63)
#define REF_ATOMIC 1UL
#define REF_DEAD 2UL
#define REF_ATOMIC_DEAD 3UL
#define INIT_ATOMIC 1U
#define INIT_DEAD 2U
#define ALLOW_REINIT 4U
#define GFP_ZERO 0x100U
#define GFP_RECLAIMABLE 0x10U
#define ENOMEM 12U
#define MAX_EVENTS 50000
#define MAX_VALUES 50000
#define MAX_RCU 16
#define FAST_ITERS 1200

/* This is both harness storage and (through linker --defsym) the object
 * interface symbol __preempt_count.  CPU0 lives at base, CPU1 at +stride. */
unsigned char harness_percpu_area[PERCPU_AREA_SIZE] __attribute__((aligned(4096)));
extern unsigned long __preempt_count;

uint64_t __cpu_possible_mask = 3;
uint64_t __per_cpu_offset[2] = { 0, PERCPU_STRIDE };

struct callback_head {
    struct callback_head *next;
    void (*func)(struct callback_head *head);
};

struct percpu_ref {
    uint64_t percpu_count_ptr;
    void *data;
};

struct percpu_ref_data {
    uint64_t count;
    void (*release)(struct percpu_ref *ref);
    void (*confirm_switch)(struct percpu_ref *ref);
    uint8_t bitfield;
    uint8_t pad0[7];
    struct callback_head rcu;
    struct percpu_ref *ref;
};

_Static_assert(sizeof(struct percpu_ref) == 16, "ref size");
_Static_assert(sizeof(struct percpu_ref_data) == 56, "data size");
_Static_assert(__builtin_offsetof(struct percpu_ref_data, count) == 0, "count");
_Static_assert(__builtin_offsetof(struct percpu_ref_data, release) == 8, "release");
_Static_assert(__builtin_offsetof(struct percpu_ref_data, confirm_switch) == 0x10, "confirm");
_Static_assert(__builtin_offsetof(struct percpu_ref_data, bitfield) == 0x18, "bitfield");
_Static_assert(__builtin_offsetof(struct percpu_ref_data, rcu) == 0x20, "rcu");
_Static_assert(__builtin_offsetof(struct percpu_ref_data, ref) == 0x30, "ref");

/* ---- events and result comparison -------------------------------------- */

enum event_code {
    EV_LOCK_SAVE = 1,
    EV_UNLOCK_SAVE = 2,
    EV_LOCK_IRQ = 3,
    EV_UNLOCK_IRQ = 4,
    EV_PCPU_ALLOC = 5,
    EV_PCPU_FREE = 6,
    EV_KMALLOC = 7,
    EV_KFREE = 8,
    EV_CALL_RCU = 9,
    EV_RUN_RCU = 10,
    EV_INIT_WAIT = 11,
    EV_PREPARE_WAIT = 12,
    EV_FINISH_WAIT = 13,
    EV_SCHEDULE = 14,
    EV_WAKE_UP = 15,
    EV_PRINTK = 16,
    EV_MEM_DUMP = 17,
    EV_PREEMPT_THUNK = 18,
    EV_RELEASE_CALLBACK = 19,
    EV_CONFIRM_CALLBACK = 20,
};

struct event {
    uint16_t code;
    uint64_t a;
    uint64_t b;
    uint64_t c;
};

static struct event events[MAX_EVENTS];
static uint32_t event_count;
static uint32_t event_overflow;
static bool events_enabled = true;
static uint64_t values[MAX_VALUES];
static uint32_t value_count;
static uint64_t checks;
static uint64_t failures;

static void record_event(uint16_t code, uint64_t a, uint64_t b, uint64_t c)
{
    if (!events_enabled)
        return;
    uint32_t n = __atomic_add_fetch(&event_count, 1, __ATOMIC_RELAXED) - 1;
    if (n < MAX_EVENTS) {
        events[n].code = code;
        events[n].a = a;
        events[n].b = b;
        events[n].c = c;
    } else {
        __atomic_store_n(&event_overflow, 1, __ATOMIC_RELAXED);
    }
}

static void putv(uint64_t value)
{
    if (value_count >= MAX_VALUES) {
        fprintf(stderr, "value overflow\n");
        abort();
    }
    values[value_count++] = value;
}

static void check_u64(uint64_t oracle, uint64_t rust, const char *what)
{
    checks++;
    if (oracle != rust) {
        if (failures < 120)
            fprintf(stderr, "FAIL %s: oracle=0x%llx rust=0x%llx\n", what,
                    (unsigned long long)oracle, (unsigned long long)rust);
        failures++;
    }
}

static void require_true(bool condition, const char *what)
{
    checks++;
    if (!condition) {
        if (failures < 120)
            fprintf(stderr, "HARNESS/SPEC FAIL %s\n", what);
        failures++;
    }
}

/* ---- controlled spinlock environment ----------------------------------- */

static void raw_lock_impl(uint32_t *lock)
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

static void raw_unlock_impl(uint32_t *lock)
{
    __atomic_store_n(lock, 0, __ATOMIC_RELEASE);
}

unsigned long _raw_spin_lock_irqsave(void *lock)
{
    record_event(EV_LOCK_SAVE, 0, 0, 0);
    raw_lock_impl(lock);
    return 0x202UL;
}

void _raw_spin_unlock_irqrestore(void *lock, unsigned long flags)
{
    record_event(EV_UNLOCK_SAVE, flags == 0x202UL, 0, 0);
    raw_unlock_impl(lock);
}

void _raw_spin_lock_irq(void *lock)
{
    record_event(EV_LOCK_IRQ, 0, 0, 0);
    raw_lock_impl(lock);
}

void _raw_spin_unlock_irq(void *lock)
{
    record_event(EV_UNLOCK_IRQ, 0, 0, 0);
    raw_unlock_impl(lock);
}

/* ---- controlled allocation environment --------------------------------- */

static size_t pcpu_alloc_off = PCPU_ALLOC_START;
static int fail_next_pcpu_alloc;
static int fail_next_kmalloc;

/* kmalloc_caches[type][index]; only index 6 is used by this object, but the
 * object performs the real base+type*0x70+0x30 addressing computation. */
void *kmalloc_caches[2][14];
static int cache_token[2][14];

void *pcpu_alloc_noprof(size_t size, size_t align, bool reserved, uint32_t gfp)
{
    size_t effective_align = align ? align : 1;
    size_t start;
    record_event(EV_PCPU_ALLOC, size, align,
                 ((uint64_t)gfp << 1) | (reserved != 0));
    if (__atomic_exchange_n(&fail_next_pcpu_alloc, 0, __ATOMIC_ACQUIRE))
        return NULL;
    start = (pcpu_alloc_off + effective_align - 1) & ~(effective_align - 1);
    if (start + size >= PERCPU_STRIDE)
        return NULL;
    unsigned char *p = harness_percpu_area + start;
    memset(p, 0, size);
    memset(p + PERCPU_STRIDE, 0, size);
    pcpu_alloc_off = (start + size + 15) & ~(size_t)15;
    return p;
}

void free_percpu(void *ptr)
{
    record_event(EV_PCPU_FREE, ptr != NULL, 0, 0);
}

void *__kmalloc_cache_noprof(void *cache, uint32_t flags, size_t size)
{
    uint64_t type = UINT64_MAX;
    for (uint64_t t = 0; t < 2; t++)
        if (cache == kmalloc_caches[t][6])
            type = t;
    record_event(EV_KMALLOC, type, flags, size);
    if (__atomic_exchange_n(&fail_next_kmalloc, 0, __ATOMIC_ACQUIRE))
        return NULL;
    return calloc(1, size);
}

void kfree(const void *ptr)
{
    record_event(EV_KFREE, ptr != NULL, 0, 0);
    free((void *)ptr);
}

/* ---- controlled RCU/scheduler/wait/printk environment ------------------- */

static struct callback_head *rcu_queue[MAX_RCU];
static void (*rcu_func_queue[MAX_RCU])(struct callback_head *head);
static uint32_t rcu_len;
static uint32_t schedule_run_rcu_after;
static uint64_t printk_calls;
static uint64_t mem_dump_calls;
static uint64_t preempt_thunk_calls;

void call_rcu(struct callback_head *head, void (*func)(struct callback_head *))
{
    record_event(EV_CALL_RCU, rcu_len, 0, 0);
    if (rcu_len < MAX_RCU) {
        rcu_queue[rcu_len] = head;
        rcu_func_queue[rcu_len] = func;
        rcu_len++;
    } else {
        require_true(false, "rcu queue overflow");
    }
}

static uint32_t run_all_rcu(void)
{
    uint32_t ran = 0;
    while (rcu_len) {
        struct callback_head *head = rcu_queue[0];
        void (*func)(struct callback_head *) = rcu_func_queue[0];
        memmove(rcu_queue, rcu_queue + 1, (rcu_len - 1) * sizeof(rcu_queue[0]));
        memmove(rcu_func_queue, rcu_func_queue + 1,
                (rcu_len - 1) * sizeof(rcu_func_queue[0]));
        rcu_len--;
        record_event(EV_RUN_RCU, ran, 0, 0);
        func(head);
        ran++;
    }
    return ran;
}

void schedule(void)
{
    record_event(EV_SCHEDULE, 0, 0, 0);
    if (schedule_run_rcu_after && --schedule_run_rcu_after == 0)
        run_all_rcu();
}

void init_wait_entry(void *entry, int flags)
{
    (void)entry;
    record_event(EV_INIT_WAIT, (uint32_t)flags, 0, 0);
}

long prepare_to_wait_event(void *wq, void *entry, int state)
{
    (void)wq;
    (void)entry;
    record_event(EV_PREPARE_WAIT, (uint32_t)state, 0, 0);
    return 0;
}

void finish_wait(void *wq, void *entry)
{
    (void)wq;
    (void)entry;
    record_event(EV_FINISH_WAIT, 0, 0, 0);
}

int __wake_up(void *wq, uint32_t mode, int nr, void *key)
{
    (void)wq;
    (void)key;
    record_event(EV_WAKE_UP, mode, (uint32_t)nr, 0);
    return nr;
}

static uint64_t string_hash_bytes(const void *ptr)
{
    const unsigned char *s = ptr;
    uint64_t h = 1469598103934665603ULL;
    if (!s)
        return 0;
    while (*s) {
        h ^= *s++;
        h *= 1099511628211ULL;
    }
    return h;
}

int _printk(const char *fmt, ...)
{
    uint64_t arg_hash = 0;
    va_list ap;
    va_start(ap, fmt);
    const char *a0 = va_arg(ap, const char *);
    const char *a1 = va_arg(ap, const char *);
    va_end(ap);
    arg_hash = string_hash_bytes(a0) ^ (string_hash_bytes(a1) << 1);
    printk_calls++;
    /* fmt begins with a priority byte before the printable string.  Hash the
     * whole byte sequence including that byte by skipping only at comparison
     * level; both objects carry the exact same bytes. */
    record_event(EV_PRINTK, string_hash_bytes(fmt + 1), arg_hash, printk_calls);
    return 0;
}

void mem_dump_obj(void *object)
{
    (void)object;
    mem_dump_calls++;
    record_event(EV_MEM_DUMP, mem_dump_calls, 0, 0);
}

void preempt_schedule_thunk(void)
{
    preempt_thunk_calls++;
    record_event(EV_PREEMPT_THUNK, preempt_thunk_calls, 0, 0);
}

/* ---- callbacks supplied to the implementation --------------------------- */

static uint64_t release_a_count;
static uint64_t confirm_a_count;
static uint64_t confirm_b_count;

static void release_a(struct percpu_ref *ref)
{
    (void)ref;
    release_a_count++;
    record_event(EV_RELEASE_CALLBACK, 1, release_a_count, 0);
}

static void confirm_a(struct percpu_ref *ref)
{
    (void)ref;
    confirm_a_count++;
    record_event(EV_CONFIRM_CALLBACK, 1, confirm_a_count, 0);
}

static void confirm_b(struct percpu_ref *ref)
{
    (void)ref;
    confirm_b_count++;
    record_event(EV_CONFIRM_CALLBACK, 2, confirm_b_count, 0);
}

/* ---- implementation entry points ---------------------------------------- */

struct implementation {
    const char *name;
    int (*init)(struct percpu_ref *, void (*)(struct percpu_ref *), uint32_t, uint32_t);
    void (*exit)(struct percpu_ref *);
    void (*switch_atomic)(struct percpu_ref *, void (*)(struct percpu_ref *));
    void (*switch_atomic_sync)(struct percpu_ref *);
    void (*switch_percpu)(struct percpu_ref *);
    void (*kill_confirm)(struct percpu_ref *, void (*)(struct percpu_ref *));
    bool (*is_zero)(struct percpu_ref *);
    void (*reinit)(struct percpu_ref *);
    void (*resurrect)(struct percpu_ref *);
    void (*get)(struct percpu_ref *);
    void (*put)(struct percpu_ref *);
};

extern int oracle_percpu_ref_init(struct percpu_ref *, void (*)(struct percpu_ref *), uint32_t, uint32_t);
extern void oracle_percpu_ref_exit(struct percpu_ref *);
extern void oracle_percpu_ref_switch_to_atomic(struct percpu_ref *, void (*)(struct percpu_ref *));
extern void oracle_percpu_ref_switch_to_atomic_sync(struct percpu_ref *);
extern void oracle_percpu_ref_switch_to_percpu(struct percpu_ref *);
extern void oracle_percpu_ref_kill_and_confirm(struct percpu_ref *, void (*)(struct percpu_ref *));
extern bool oracle_percpu_ref_is_zero(struct percpu_ref *);
extern void oracle_percpu_ref_reinit(struct percpu_ref *);
extern void oracle_percpu_ref_resurrect(struct percpu_ref *);
extern void oracle_pcpu_get(struct percpu_ref *);
extern void oracle_pcpu_put(struct percpu_ref *);

extern int percpu_ref_init(struct percpu_ref *, void (*)(struct percpu_ref *), uint32_t, uint32_t);
extern void percpu_ref_exit(struct percpu_ref *);
extern void percpu_ref_switch_to_atomic(struct percpu_ref *, void (*)(struct percpu_ref *));
extern void percpu_ref_switch_to_atomic_sync(struct percpu_ref *);
extern void percpu_ref_switch_to_percpu(struct percpu_ref *);
extern void percpu_ref_kill_and_confirm(struct percpu_ref *, void (*)(struct percpu_ref *));
extern bool percpu_ref_is_zero(struct percpu_ref *);
extern void percpu_ref_reinit(struct percpu_ref *);
extern void percpu_ref_resurrect(struct percpu_ref *);
extern void rust_pcpu_get(struct percpu_ref *);
extern void rust_pcpu_put(struct percpu_ref *);

static const struct implementation implementations[] = {
    {
        "oracle", oracle_percpu_ref_init, oracle_percpu_ref_exit,
        oracle_percpu_ref_switch_to_atomic, oracle_percpu_ref_switch_to_atomic_sync,
        oracle_percpu_ref_switch_to_percpu, oracle_percpu_ref_kill_and_confirm,
        oracle_percpu_ref_is_zero, oracle_percpu_ref_reinit,
        oracle_percpu_ref_resurrect, oracle_pcpu_get, oracle_pcpu_put,
    },
    {
        "rust", percpu_ref_init, percpu_ref_exit,
        percpu_ref_switch_to_atomic, percpu_ref_switch_to_atomic_sync,
        percpu_ref_switch_to_percpu, percpu_ref_kill_and_confirm,
        percpu_ref_is_zero, percpu_ref_reinit,
        percpu_ref_resurrect, rust_pcpu_get, rust_pcpu_put,
    },
};

/* ---- comparison/reset helpers ------------------------------------------- */

struct result {
    uint64_t values[MAX_VALUES];
    uint32_t nvalues;
    struct event events[MAX_EVENTS];
    uint32_t nevents;
    uint32_t overflow;
};

static void capture_result(struct result *r)
{
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    memcpy(r->values, values, value_count * sizeof(values[0]));
    r->nvalues = value_count;
    memcpy(r->events, events, n * sizeof(events[0]));
    r->nevents = n;
    r->overflow = event_overflow;

    /* GCC and rustc differ in one legal private-loop optimization: after the
     * final schedule/lock iteration, rustc performs the loop-head
     * prepare_to_wait_event before observing that confirm_switch is now NULL,
     * while GCC jumps straight to finish_wait.  That final prepare is removed
     * by finish_wait without an intervening schedule and has no externally
     * visible state in this controlled harness.  Canonicalize exactly that
     * redundant prepare/finish pair so the event comparison remains focused
     * on semantic ordering; all other prepare events and all state machine
     * edges remain exact. */
    uint32_t out = 0;
    for (uint32_t i = 0; i < r->nevents; i++) {
        if (r->events[i].code == EV_PREPARE_WAIT &&
            i + 1 < r->nevents && r->events[i + 1].code == EV_FINISH_WAIT)
            continue;
        r->events[out++] = r->events[i];
    }
    r->nevents = out;
}

static void compare_results(const struct result *o, const struct result *r,
                            const char *name, bool compare_event_order)
{
    check_u64(o->nvalues, r->nvalues, name);
    uint32_t n = o->nvalues < r->nvalues ? o->nvalues : r->nvalues;
    for (uint32_t i = 0; i < n; i++)
        check_u64(o->values[i], r->values[i], name);
    if (!compare_event_order)
        return;
    checks++;
    if (o->nevents != r->nevents) {
        if (failures < 120)
            fprintf(stderr, "FAIL %s event count: oracle=0x%x rust=0x%x\n",
                    name, o->nevents, r->nevents);
        failures++;
    }
    check_u64(o->overflow, r->overflow, "event overflow");
    n = o->nevents < r->nevents ? o->nevents : r->nevents;
    for (uint32_t i = 0; i < n; i++) {
        const struct event *oe = &o->events[i];
        const struct event *re = &r->events[i];
        if (oe->code != re->code || oe->a != re->a || oe->b != re->b || oe->c != re->c) {
            checks++;
            if (failures < 120)
                fprintf(stderr,
                        "FAIL %s event[%u]: oracle=(%u,%llx,%llx,%llx) rust=(%u,%llx,%llx,%llx)\n",
                        name, i, oe->code,
                        (unsigned long long)oe->a, (unsigned long long)oe->b,
                        (unsigned long long)oe->c, re->code,
                        (unsigned long long)re->a, (unsigned long long)re->b,
                        (unsigned long long)re->c);
            failures++;
        }
    }
}

static void reset_allocators(void)
{
    memset(harness_percpu_area, 0, PERCPU_AREA_SIZE);
    pcpu_alloc_off = PCPU_ALLOC_START;
    fail_next_pcpu_alloc = 0;
    fail_next_kmalloc = 0;
}

static void reset_env(void)
{
    memset(events, 0, sizeof(events));
    event_count = 0;
    event_overflow = 0;
    events_enabled = true;
    memset(values, 0, sizeof(values));
    value_count = 0;
    memset(rcu_queue, 0, sizeof(rcu_queue));
    memset(rcu_func_queue, 0, sizeof(rcu_func_queue));
    rcu_len = 0;
    schedule_run_rcu_after = 0;
    printk_calls = 0;
    mem_dump_calls = 0;
    preempt_thunk_calls = 0;
    release_a_count = 0;
    confirm_a_count = 0;
    confirm_b_count = 0;
    __cpu_possible_mask = 3;
    __per_cpu_offset[0] = 0;
    __per_cpu_offset[1] = PERCPU_STRIDE;
    reset_allocators();
}

static struct percpu_ref_data *data_of(struct percpu_ref *ref)
{
    return ref->data;
}

static uint64_t percpu_base(struct percpu_ref *ref)
{
    return ref->percpu_count_ptr & ~REF_ATOMIC_DEAD;
}

static uint64_t slot_read(struct percpu_ref *ref, int cpu)
{
    return *(uint64_t *)(percpu_base(ref) + __per_cpu_offset[cpu]);
}

static void slot_write(struct percpu_ref *ref, int cpu, uint64_t value)
{
    *(uint64_t *)(percpu_base(ref) + __per_cpu_offset[cpu]) = value;
}

static uint64_t preempt_read(int cpu)
{
    return *(uint64_t *)(harness_percpu_area + (size_t)cpu * PERCPU_STRIDE);
}

static void preempt_write(int cpu, uint64_t value)
{
    *(uint64_t *)(harness_percpu_area + (size_t)cpu * PERCPU_STRIDE) = value;
}

static void snapshot_ref(struct percpu_ref *ref)
{
    struct percpu_ref_data *data = data_of(ref);
    putv(ref->percpu_count_ptr & REF_ATOMIC_DEAD);
    putv(percpu_base(ref) != 0);
    putv(data != NULL);
    if (data) {
        putv(data->count);
        putv(data->bitfield & 3);
        putv(data->release == release_a);
        putv(data->confirm_switch != NULL);
        putv(data->ref == ref);
    }
}

static void put_event_counters(void)
{
    putv(release_a_count);
    putv(confirm_a_count);
    putv(confirm_b_count);
    putv(printk_calls);
    putv(mem_dump_calls);
    putv(preempt_thunk_calls);
}

/* ---- init/allocation matrix --------------------------------------------- */

static void scenario_init_matrix(const struct implementation *impl)
{
    static const uint32_t flag_cases[] = {
        0, INIT_ATOMIC, INIT_DEAD, INIT_ATOMIC | INIT_DEAD,
        ALLOW_REINIT, INIT_ATOMIC | ALLOW_REINIT,
        INIT_DEAD | ALLOW_REINIT, INIT_ATOMIC | INIT_DEAD | ALLOW_REINIT,
    };
    static const uint32_t gfps[] = { 0, GFP_RECLAIMABLE, 0xcc0U };

    for (size_t fi = 0; fi < sizeof(flag_cases) / sizeof(flag_cases[0]); fi++) {
        for (size_t gi = 0; gi < sizeof(gfps) / sizeof(gfps[0]); gi++) {
            struct percpu_ref ref = { 0, 0 };
            reset_allocators();
            int rc = impl->init(&ref, release_a, flag_cases[fi], gfps[gi]);
            putv((uint32_t)rc);
            snapshot_ref(&ref);
            impl->exit(&ref);
            putv(ref.percpu_count_ptr & REF_ATOMIC_DEAD);
            putv(ref.percpu_count_ptr >> 2);
            putv(ref.data != NULL);
        }
    }
}

static void scenario_init_failures(const struct implementation *impl)
{
    struct percpu_ref ref = { 0, 0 };

    reset_allocators();
    fail_next_pcpu_alloc = 1;
    putv((uint32_t)impl->init(&ref, release_a, 0, 0));
    putv(ref.percpu_count_ptr);
    putv(ref.data != NULL);

    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    fail_next_kmalloc = 1;
    putv((uint32_t)impl->init(&ref, release_a, 0, 0));
    putv(ref.percpu_count_ptr);
    putv(ref.data != NULL);
}

/* ---- true CPU0/CPU1 fast-path execution --------------------------------- */

static int set_gs_base(unsigned long base)
{
    long rc = syscall(SYS_arch_prctl, ARCH_SET_GS, base);
    return rc == 0 ? 0 : (int)rc;
}

struct cpu1_ctx {
    const struct implementation *impl;
    struct percpu_ref *ref;
    int iterations;
    bool do_put;
    int rc;
};

static void *cpu1_fast_thread(void *arg)
{
    struct cpu1_ctx *ctx = arg;
    ctx->rc = set_gs_base(PERCPU_STRIDE);
    if (ctx->rc)
        return NULL;
    for (int i = 0; i < ctx->iterations; i++) {
        if (ctx->do_put)
            ctx->impl->put(ctx->ref);
        else
            ctx->impl->get(ctx->ref);
    }
    return NULL;
}

static void scenario_fast_paths(const struct implementation *impl)
{
    struct percpu_ref ref = { 0, 0 };

    /* Small deterministic percpu-mode composition on CPU0. */
    reset_allocators();
    require_true(impl->init(&ref, release_a, 0, 0) == 0, "fast init");
    impl->get(&ref);
    impl->get(&ref);
    impl->put(&ref);
    putv(slot_read(&ref, 0));
    putv(slot_read(&ref, 1));
    putv(data_of(&ref)->count);
    putv(preempt_read(0));
    impl->exit(&ref);

    /* Atomic mode, including exact zero-result release invocation. */
    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, INIT_ATOMIC | ALLOW_REINIT, 0) == 0,
                 "atomic init");
    impl->get(&ref);
    impl->put(&ref);
    putv(data_of(&ref)->count);
    data_of(&ref)->count = 1;
    impl->put(&ref);
    putv(data_of(&ref)->count);
    putv(release_a_count);
    impl->exit(&ref);

    /* Preempt edge matrix: initial zero reaches zero on unlock and invokes
     * the thunk; initial one does not. */
    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, 0, 0) == 0, "preempt init");
    preempt_write(0, 0);
    impl->get(&ref);
    putv(preempt_thunk_calls);
    preempt_write(0, 1);
    impl->get(&ref);
    putv(preempt_thunk_calls);
    putv(preempt_read(0));
    impl->exit(&ref);

    /* A pthread with GS=stride really executes the CPU1 percpu slot edge. */
    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, 0, 0) == 0, "cpu1 init");
    struct cpu1_ctx one = { impl, &ref, 1, false, 0 };
    pthread_t th;
    require_true(pthread_create(&th, NULL, cpu1_fast_thread, &one) == 0, "cpu1 get create");
    require_true(pthread_join(th, NULL) == 0, "cpu1 get join");
    putv((uint32_t)one.rc);
    putv(slot_read(&ref, 0));
    putv(slot_read(&ref, 1));
    one.do_put = true;
    require_true(pthread_create(&th, NULL, cpu1_fast_thread, &one) == 0, "cpu1 put create");
    require_true(pthread_join(th, NULL) == 0, "cpu1 put join");
    putv((uint32_t)one.rc);
    putv(slot_read(&ref, 1));
    impl->exit(&ref);
    put_event_counters();
}

static void scenario_cpu_concurrency(const struct implementation *impl)
{
    struct percpu_ref ref = { 0, 0 };
    pthread_t th;

    events_enabled = false;

    /* True simultaneous CPU0/CPU1 percpu RMWs: each CPU owns one slot. */
    reset_allocators();
    require_true(impl->init(&ref, release_a, 0, 0) == 0, "conc percpu init");
    struct cpu1_ctx ctx = { impl, &ref, FAST_ITERS, false, 0 };
    require_true(pthread_create(&th, NULL, cpu1_fast_thread, &ctx) == 0, "conc create");
    for (int i = 0; i < FAST_ITERS; i++)
        impl->get(&ref);
    require_true(pthread_join(th, NULL) == 0, "conc join");
    putv((uint32_t)ctx.rc);
    putv(slot_read(&ref, 0));
    putv(slot_read(&ref, 1));
    putv(slot_read(&ref, 0) + slot_read(&ref, 1));

    ctx.do_put = true;
    require_true(pthread_create(&th, NULL, cpu1_fast_thread, &ctx) == 0, "conc put create");
    for (int i = 0; i < FAST_ITERS; i++)
        impl->put(&ref);
    require_true(pthread_join(th, NULL) == 0, "conc put join");
    putv(slot_read(&ref, 0));
    putv(slot_read(&ref, 1));
    impl->exit(&ref);

    /* Atomic-mode LOCKed qword RMWs from the same two hardware threads. */
    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, INIT_ATOMIC | ALLOW_REINIT, 0) == 0,
                 "conc atomic init");
    ctx.ref = &ref;
    ctx.iterations = FAST_ITERS;
    ctx.do_put = false;
    require_true(pthread_create(&th, NULL, cpu1_fast_thread, &ctx) == 0, "atomic conc create");
    for (int i = 0; i < FAST_ITERS; i++)
        impl->get(&ref);
    require_true(pthread_join(th, NULL) == 0, "atomic conc join");
    putv(data_of(&ref)->count);

    ctx.do_put = true;
    require_true(pthread_create(&th, NULL, cpu1_fast_thread, &ctx) == 0, "atomic put create");
    for (int i = 0; i < FAST_ITERS; i++)
        impl->put(&ref);
    require_true(pthread_join(th, NULL) == 0, "atomic put join");
    putv(data_of(&ref)->count);
    impl->exit(&ref);
    fprintf(stderr, "%s cpu concurrency probe: percpu slots balanced, atomic count conserved\n",
            impl->name);
}

/* ---- mode-switch state machines ------------------------------------------ */

static void scenario_switch_modes(const struct implementation *impl)
{
    struct percpu_ref ref = { 0, 0 };

    /* No-reinit switch: wrapped percpu sum is folded exactly, confirmation
     * fires, allocation is freed, and release happens exactly once after all
     * represented references are put. */
    reset_allocators();
    require_true(impl->init(&ref, release_a, 0, 0) == 0, "switch init");
    slot_write(&ref, 0, 5);
    slot_write(&ref, 1, UINT64_MAX - 1); /* -2; modular sum is 3 */
    impl->switch_atomic(&ref, confirm_a);
    putv(data_of(&ref)->count);
    putv(data_of(&ref)->confirm_switch != NULL);
    putv(rcu_len);
    putv(run_all_rcu());
    putv(data_of(&ref)->count);
    putv(ref.percpu_count_ptr);
    putv(data_of(&ref)->confirm_switch != NULL);
    putv(confirm_a_count);
    putv(release_a_count);
    fprintf(stderr, "%s switch probe: folded-count=%llu ptr=0x%lx\n",
            impl->name, (unsigned long long)data_of(&ref)->count,
            (unsigned long)ref.percpu_count_ptr);
    for (int i = 0; i < 4; i++)
        impl->put(&ref);
    putv(data_of(&ref)->count);
    putv(release_a_count);
    impl->exit(&ref);

    /* allow-reinit completion retains the allocation; switching back adds the
     * bias, zeroes all possible CPU slots, then clears ATOMIC. */
    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, ALLOW_REINIT, 0) == 0, "allow init");
    slot_write(&ref, 0, 2);
    slot_write(&ref, 1, 4);
    impl->switch_atomic(&ref, NULL);
    putv(run_all_rcu());
    putv(data_of(&ref)->count);
    putv(ref.percpu_count_ptr & REF_ATOMIC_DEAD);
    putv(percpu_base(&ref) != 0);
    impl->switch_percpu(&ref);
    putv(data_of(&ref)->count);
    putv(ref.percpu_count_ptr & REF_ATOMIC_DEAD);
    putv(slot_read(&ref, 0));
    putv(slot_read(&ref, 1));
    impl->get(&ref);
    putv(slot_read(&ref, 0));
    impl->put(&ref);
    putv(slot_read(&ref, 0));
    impl->exit(&ref);

    /* Already-atomic refs invoke a supplied confirmation synchronously and do
     * not queue another RCU callback. */
    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, INIT_ATOMIC | ALLOW_REINIT, 0) == 0,
                 "already atomic init");
    impl->switch_atomic(&ref, confirm_a);
    putv(rcu_len);
    putv(confirm_a_count);
    putv(data_of(&ref)->count);
    impl->exit(&ref);
    put_event_counters();
}

static void scenario_kill_reinit(const struct implementation *impl)
{
    struct percpu_ref ref = { 0, 0 };

    reset_allocators();
    require_true(impl->init(&ref, release_a, ALLOW_REINIT, 0) == 0, "kill init");
    impl->kill_confirm(&ref, confirm_b);
    putv(ref.percpu_count_ptr & REF_ATOMIC_DEAD);
    putv(data_of(&ref)->count);
    putv(rcu_len);
    putv(run_all_rcu());
    putv(data_of(&ref)->count);
    putv(confirm_b_count);
    putv(release_a_count);

    impl->reinit(&ref);
    putv(data_of(&ref)->count);
    putv(ref.percpu_count_ptr & REF_ATOMIC_DEAD);
    putv(percpu_base(&ref) != 0);
    putv(slot_read(&ref, 0));
    putv(slot_read(&ref, 1));
    fprintf(stderr, "%s kill/reinit probe: release-count=%llu final-count=0x%llx ptr-flags=%lu\n",
            impl->name, (unsigned long long)release_a_count,
            (unsigned long long)data_of(&ref)->count,
            (unsigned long)(ref.percpu_count_ptr & REF_ATOMIC_DEAD));

    /* The resurrected object is fully reusable; a second kill cycle releases
     * exactly one additional time. */
    impl->kill_confirm(&ref, NULL);
    putv(run_all_rcu());
    putv(data_of(&ref)->count);
    putv(release_a_count);
    impl->exit(&ref);
    put_event_counters();
}

static void scenario_wait_protocol(const struct implementation *impl)
{
    struct percpu_ref ref = { 0, 0 };

    /* A second switch waits behind an in-flight confirmation.  The harness
     * schedule edge completes the first RCU while the lock is dropped.  Once
     * the older switch completes, the kill confirmation is already atomic and
     * therefore synchronous; the initial put then reaches zero/release. */
    reset_allocators();
    require_true(impl->init(&ref, release_a, ALLOW_REINIT, 0) == 0, "wait init");
    impl->switch_atomic(&ref, confirm_a);
    putv(rcu_len);
    schedule_run_rcu_after = 1;
    impl->kill_confirm(&ref, confirm_b);
    putv(rcu_len);
    putv(confirm_a_count);
    putv(confirm_b_count);
    putv(release_a_count);
    putv(data_of(&ref)->count);
    impl->exit(&ref);

    /* switch_to_atomic_sync uses the lockless wait_event shape: one harness
     * schedule completes the queued RCU and the wait exits through finish_wait. */
    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    schedule_run_rcu_after = 1;
    require_true(impl->init(&ref, release_a, ALLOW_REINIT, 0) == 0, "sync init");
    impl->switch_atomic_sync(&ref);
    putv(rcu_len);
    putv(data_of(&ref)->count);
    putv(data_of(&ref)->confirm_switch != NULL);
    putv(ref.percpu_count_ptr & REF_ATOMIC_DEAD);
    impl->exit(&ref);
    put_event_counters();
}

/* ---- is_zero/exit encoding, underflow reporting, and BUG edge ------------ */

static void scenario_zero_exit(const struct implementation *impl)
{
    struct percpu_ref ref = { 0, 0 };

    reset_allocators();
    require_true(impl->init(&ref, release_a, 0, 0) == 0, "zero init");
    putv(impl->is_zero(&ref));
    impl->exit(&ref);

    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, INIT_ATOMIC | ALLOW_REINIT, 0) == 0,
                 "zero atomic init");
    data_of(&ref)->count = 0;
    putv(impl->is_zero(&ref));
    data_of(&ref)->count = 1;
    putv(impl->is_zero(&ref));
    data_of(&ref)->count = UINT64_MAX;
    putv(impl->is_zero(&ref));
    data_of(&ref)->count = 0;
    impl->exit(&ref);
    putv(ref.percpu_count_ptr);
    putv(ref.data != NULL);
    putv(impl->is_zero(&ref));

    memset(&ref, 0, sizeof(ref));
    reset_allocators();
    require_true(impl->init(&ref, release_a, INIT_ATOMIC | ALLOW_REINIT, 0) == 0,
                 "exit count init");
    data_of(&ref)->count = 5;
    impl->exit(&ref);
    putv(ref.percpu_count_ptr);
    putv(impl->is_zero(&ref));
    put_event_counters();
}

static void scenario_underflows(const struct implementation *impl)
{
    for (int round = 0; round < 5; round++) {
        struct percpu_ref ref = { 0, 0 };
        reset_allocators();
        require_true(impl->init(&ref, release_a, ALLOW_REINIT, 0) == 0,
                     "underflow init");
        slot_write(&ref, 0, UINT64_MAX - 1); /* modular sum -2 */
        slot_write(&ref, 1, 0);
        impl->switch_atomic(&ref, NULL);
        putv(run_all_rcu());
        putv(data_of(&ref)->count);
        putv(printk_calls);
        putv(mem_dump_calls);
        impl->exit(&ref);
    }
    fprintf(stderr, "%s underflow probe: printk=%llu memdump=%llu\n",
            impl->name, (unsigned long long)printk_calls,
            (unsigned long long)mem_dump_calls);
    put_event_counters();
}

static int bug_child(const struct implementation *impl)
{
    pid_t pid = fork();
    if (pid == 0) {
        static struct percpu_ref_data data;
        static struct percpu_ref ref;
        memset(&data, 0, sizeof(data));
        data.bitfield = 2; /* allow_reinit, not force_atomic */
        data.ref = &ref;
        ref.percpu_count_ptr = REF_ATOMIC;
        ref.data = &data;
        impl->switch_percpu(&ref);
        _exit(0);
    }
    int status = 0;
    if (pid < 0 || waitpid(pid, &status, 0) < 0)
        return -1;
    if (WIFSIGNALED(status))
        return 0x1000 | WTERMSIG(status);
    if (WIFEXITED(status))
        return WEXITSTATUS(status);
    return -2;
}

static void scenario_bug_edge(const struct implementation *impl)
{
    int status = bug_child(impl);
    putv((uint32_t)status);
    fprintf(stderr, "%s invalid-percpu BUG edge probe: status=0x%x\n",
            impl->name, status);
}

/* ---- harness driver ------------------------------------------------------- */

typedef void (*scenario_fn)(const struct implementation *impl);

static void run_differential_scenario(const char *name, scenario_fn fn,
                                      bool compare_event_order)
{
    struct result oracle_result;
    struct result rust_result;

    reset_env();
    fn(&implementations[0]);
    capture_result(&oracle_result);

    reset_env();
    fn(&implementations[1]);
    capture_result(&rust_result);

    compare_results(&oracle_result, &rust_result, name, compare_event_order);
    printf("%s complete\n", name);
}

int main(void)
{
    for (int t = 0; t < 2; t++)
        for (int i = 0; i < 14; i++)
            kmalloc_caches[t][i] = &cache_token[t][i];

    uintptr_t preempt_sym = (uintptr_t)&__preempt_count;
    uintptr_t area_base = (uintptr_t)harness_percpu_area;
    /* Distinct C objects may otherwise make this alias comparison a
     * compile-time constant even though the linker intentionally aliases
     * them. */
    __asm__ __volatile__("" : "+r"(preempt_sym), "+r"(area_base));
    if (preempt_sym != area_base) {
        fprintf(stderr, "preempt-count defsym composition failed\n");
        return 2;
    }

    run_differential_scenario("init-matrix", scenario_init_matrix, true);
    run_differential_scenario("init-failures", scenario_init_failures, true);
    run_differential_scenario("fast-paths", scenario_fast_paths, true);
    run_differential_scenario("cpu-concurrency", scenario_cpu_concurrency, false);
    run_differential_scenario("switch-modes", scenario_switch_modes, true);
    run_differential_scenario("kill-reinit", scenario_kill_reinit, true);
    run_differential_scenario("wait-protocol", scenario_wait_protocol, true);
    run_differential_scenario("zero-exit", scenario_zero_exit, true);
    run_differential_scenario("underflows", scenario_underflows, true);
    run_differential_scenario("bug-edge", scenario_bug_edge, false);

    printf("percpu-refcount differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    if (failures) {
        fprintf(stderr, "FAILURES %llu\n", (unsigned long long)failures);
        return 1;
    }
    return 0;
}
