// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for lib/percpu_counter.  It executes the
 * exact machine code in the renamed GCC oracle object and in the genuine Rust
 * object against a harness-controlled percpu, cpumask, spinlock, list-debug,
 * allocation, and cpuhotplug environment.  Validation-only tooling; neither
 * the harness nor the renamed/patched object copies participates in the
 * kernel build.
 *
 * x86-64 userspace starts with %gs base zero.  The harness returns ordinary
 * user virtual addresses from pcpu_alloc_noprof(), so the objects' `%gs:(ptr)`
 * accesses hit CPU0 storage directly.  Worker threads use ARCH_SET_GS to add
 * the CPU1 stride, reproducing the kernel's segment-based current-CPU
 * composition.  cli/sti in __percpu_counter_limited_add are privileged in
 * userspace and are NOPed byte-identically in both object copies by the outer
 * script; the irq-state composition is reviewed separately.
 */
#define _GNU_SOURCE
#include <asm/prctl.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sched.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <unistd.h>

#define PERCPU_STRIDE 0x100000UL
#define PERCPU_REGION_SIZE (2UL * PERCPU_STRIDE)
#define ALLOC_START 0x1000UL
#define MAX_EVENTS 200000
#define MAX_VALUES 200000
#define GFP_KERNEL_C 0xcc0U
#define ENOMEM_C 12
#define LIST_POISON1_C 0xdead000000000100UL
#define LIST_POISON2_C 0xdead000000000122UL

struct list_head {
    void *next;
    void *prev;
};

struct percpu_counter {
    uint32_t lock;
    uint32_t pad;
    int64_t count;
    struct list_head list;
    int32_t *counters;
};

_Static_assert(sizeof(struct percpu_counter) == 40, "percpu_counter size");
_Static_assert(__builtin_offsetof(struct percpu_counter, count) == 8, "count offset");
_Static_assert(__builtin_offsetof(struct percpu_counter, list) == 16, "list offset");
_Static_assert(__builtin_offsetof(struct percpu_counter, counters) == 32, "counters offset");

typedef int (*cpuhp_callback)(unsigned int cpu);

struct implementation {
    const char *name;
    void (*set)(void *fbc, int64_t amount);
    void (*add_batch)(void *fbc, int64_t amount, int32_t batch);
    void (*sync)(void *fbc);
    int64_t (*sum)(void *fbc);
    int (*init_many)(void *fbc, int64_t amount, uint32_t gfp, uint32_t nr, void *key);
    void (*destroy_many)(void *fbc, uint32_t nr);
    int (*compare)(void *fbc, int64_t rhs, int32_t batch);
    bool (*limited_add)(void *fbc, int64_t limit, int64_t amount, int32_t batch);
    int (*startup)(void);
    int *batch_object;
};

extern void oracle_percpu_counter_set(void *fbc, int64_t amount);
extern void oracle_percpu_counter_add_batch(void *fbc, int64_t amount, int32_t batch);
extern void oracle_percpu_counter_sync(void *fbc);
extern int64_t oracle___percpu_counter_sum(void *fbc);
extern int oracle___percpu_counter_init_many(void *fbc, int64_t amount, uint32_t gfp, uint32_t nr, void *key);
extern void oracle_percpu_counter_destroy_many(void *fbc, uint32_t nr);
extern int oracle___percpu_counter_compare(void *fbc, int64_t rhs, int32_t batch);
extern bool oracle___percpu_counter_limited_add(void *fbc, int64_t limit, int64_t amount, int32_t batch);
extern int oracle_percpu_counter_startup(void);
extern int oracle_percpu_counter_batch;

extern void percpu_counter_set(void *fbc, int64_t amount);
extern void percpu_counter_add_batch(void *fbc, int64_t amount, int32_t batch);
extern void percpu_counter_sync(void *fbc);
extern int64_t __percpu_counter_sum(void *fbc);
extern int __percpu_counter_init_many(void *fbc, int64_t amount, uint32_t gfp, uint32_t nr, void *key);
extern void percpu_counter_destroy_many(void *fbc, uint32_t nr);
extern int __percpu_counter_compare(void *fbc, int64_t rhs, int32_t batch);
extern bool __percpu_counter_limited_add(void *fbc, int64_t limit, int64_t amount, int32_t batch);
extern int percpu_counter_startup(void);
extern int percpu_counter_batch;

/* ---- harness-controlled execution environment ------------------------- */

uint64_t __cpu_possible_mask;
uint64_t __cpu_online_mask;
uint64_t __cpu_dying_mask;
int __num_online_cpus;
unsigned long __per_cpu_offset[2];

static unsigned char *percpu_region;
static size_t pcpu_alloc_off;
static int fail_next_pcpu_alloc;
static int cpuhp_fail_call; /* 1 means first registration fails, 2 second. */

enum event_code {
    EV_ALLOC = 1,
    EV_FREE = 2,
    EV_LOCK_SAVE = 3,
    EV_UNLOCK_SAVE = 4,
    EV_LOCK_IRQ = 5,
    EV_UNLOCK_IRQ = 6,
    EV_LOCK = 7,
    EV_UNLOCK = 8,
    EV_LIST_ADD_VALID = 9,
    EV_LIST_DEL_VALID = 10,
    EV_CPUHP = 11,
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

static void record_event(uint16_t code, uint64_t a, uint64_t b, uint64_t c)
{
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

/* Lock doubles model the active zero-unlocked dword raw spinlock word.  They
 * are validation doubles only; the algorithms under test remain the exact
 * oracle/Rust machine code.
 */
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

void _raw_spin_lock(void *lock)
{
    record_event(EV_LOCK, 0, 0, 0);
    raw_lock_impl(lock);
}

void _raw_spin_unlock(void *lock)
{
    record_event(EV_UNLOCK, 0, 0, 0);
    raw_unlock_impl(lock);
}

/* Exact DEBUG_LIST validation predicates, without diagnostic output.  The
 * first add-validation prev argument is also the object's private global list
 * head; capture it so the harness can inspect and later reset topology.
 */
static struct list_head *captured_list_head;

bool __list_add_valid_or_report(struct list_head *new, struct list_head *prev,
                                struct list_head *next)
{
    bool ok = prev != NULL && next != NULL && next->prev == prev &&
              prev->next == next && new != prev && new != next;

    if (prev != NULL)
        captured_list_head = prev;
    record_event(EV_LIST_ADD_VALID, ok, 0, 0);
    return ok;
}

bool __list_del_entry_valid_or_report(struct list_head *entry)
{
    struct list_head *prev = entry->prev;
    struct list_head *next = entry->next;
    bool ok = next != NULL && prev != NULL &&
              (uintptr_t)next != LIST_POISON1_C &&
              (uintptr_t)prev != LIST_POISON2_C &&
              prev->next == entry && next->prev == entry;

    record_event(EV_LIST_DEL_VALID, ok, 0, 0);
    return ok;
}

void *pcpu_alloc_noprof(size_t size, size_t align, bool reserved, uint32_t gfp)
{
    size_t masked_align = align ? align : 1;
    size_t start;

    record_event(EV_ALLOC, size, align, ((uint64_t)gfp << 1) | reserved);
    if (__atomic_exchange_n(&fail_next_pcpu_alloc, 0, __ATOMIC_ACQUIRE))
        return NULL;

    start = (pcpu_alloc_off + masked_align - 1) & ~(masked_align - 1);
    if (start + size > PERCPU_STRIDE)
        return NULL;

    unsigned char *p = percpu_region + start;
    memset(p, 0, size);
    memset(p + PERCPU_STRIDE, 0, size);
    pcpu_alloc_off = (start + size + 15) & ~(size_t)15;
    return p;
}

void free_percpu(void *ptr)
{
    record_event(EV_FREE, 0, 0, 0);
    (void)ptr;
}

struct cpuhp_registration {
    int state;
    char name[64];
    bool invoke;
    bool has_startup;
    bool has_teardown;
    bool multi;
    cpuhp_callback startup;
    cpuhp_callback teardown;
};

#define MAX_CPUHP 8
static struct cpuhp_registration cpuhp_regs[MAX_CPUHP];
static unsigned int cpuhp_count;

int __cpuhp_setup_state(int state, const char *name, bool invoke,
                        cpuhp_callback startup, cpuhp_callback teardown,
                        bool multi)
{
    unsigned int n = cpuhp_count;

    record_event(EV_CPUHP, (uint32_t)state,
                 ((uint64_t)invoke << 0) | ((uint64_t)(startup != NULL) << 1) |
                 ((uint64_t)(teardown != NULL) << 2) | ((uint64_t)multi << 3),
                 0);
    if (n < MAX_CPUHP) {
        memset(&cpuhp_regs[n], 0, sizeof(cpuhp_regs[n]));
        cpuhp_regs[n].state = state;
        size_t name_len = strlen(name);
        if (name_len >= sizeof(cpuhp_regs[n].name))
            name_len = sizeof(cpuhp_regs[n].name) - 1;
        memcpy(cpuhp_regs[n].name, name, name_len);
        cpuhp_regs[n].name[name_len] = '\0';
        cpuhp_regs[n].invoke = invoke;
        cpuhp_regs[n].has_startup = startup != NULL;
        cpuhp_regs[n].has_teardown = teardown != NULL;
        cpuhp_regs[n].multi = multi;
        cpuhp_regs[n].startup = startup;
        cpuhp_regs[n].teardown = teardown;
    }
    cpuhp_count++;
    if ((int)cpuhp_count == cpuhp_fail_call)
        return -28;
    return state;
}

/* ---- comparison infrastructure ---------------------------------------- */

static uint64_t checks;
static uint64_t failures;

static void check_u64(uint64_t oracle, uint64_t rust, const char *what)
{
    checks++;
    if (oracle != rust) {
        if (failures < 80)
            fprintf(stderr, "FAIL %s: oracle=0x%llx rust=0x%llx\n", what,
                    (unsigned long long)oracle, (unsigned long long)rust);
        failures++;
    }
}

static void require_true(bool condition, const char *what)
{
    checks++;
    if (!condition) {
        if (failures < 80)
            fprintf(stderr, "HARNESS/SPEC FAIL %s\n", what);
        failures++;
    }
}

struct result {
    int64_t values[MAX_VALUES];
    uint32_t nvalues;
    struct event events[MAX_EVENTS];
    uint32_t nevents;
    uint32_t overflow;
};

static void putv(struct result *r, int64_t value)
{
    if (r->nvalues >= MAX_VALUES) {
        fprintf(stderr, "result value overflow\n");
        abort();
    }
    r->values[r->nvalues++] = value;
}

static void capture_events(struct result *r)
{
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    memcpy(r->events, events, n * sizeof(events[0]));
    r->nevents = n;
    r->overflow = event_overflow;
}

static bool event_payload_equal(const struct event *a, const struct event *b)
{
    switch (a->code) {
    case EV_ALLOC:
    case EV_CPUHP:
        return a->a == b->a && a->b == b->b && a->c == b->c;
    case EV_LIST_ADD_VALID:
    case EV_LIST_DEL_VALID:
        return a->a == b->a;
    case EV_UNLOCK_SAVE:
        return a->a == b->a;
    default:
        return true;
    }
}

static void compare_results(const struct result *o, const struct result *r, const char *name)
{
    check_u64(o->nvalues, r->nvalues, name);
    uint32_t n = o->nvalues < r->nvalues ? o->nvalues : r->nvalues;
    for (uint32_t i = 0; i < n; i++)
        check_u64((uint64_t)o->values[i], (uint64_t)r->values[i], name);

    check_u64(o->nevents, r->nevents, "event count");
    check_u64(o->overflow, r->overflow, "event overflow");
    n = o->nevents < r->nevents ? o->nevents : r->nevents;
    for (uint32_t i = 0; i < n; i++) {
        check_u64(o->events[i].code, r->events[i].code, "event code");
        if (o->events[i].code == r->events[i].code) {
            checks++;
            if (!event_payload_equal(&o->events[i], &r->events[i])) {
                if (failures < 80)
                    fprintf(stderr, "FAIL event payload index %u code %u\n", i, o->events[i].code);
                failures++;
            }
        }
    }
}

static void reset_env(void)
{
    __cpu_possible_mask = 3;
    __cpu_online_mask = 3;
    __cpu_dying_mask = 0;
    __num_online_cpus = 2;
    __per_cpu_offset[0] = 0;
    __per_cpu_offset[1] = PERCPU_STRIDE;
    pcpu_alloc_off = ALLOC_START;
    fail_next_pcpu_alloc = 0;
    cpuhp_fail_call = 0;
    memset(cpuhp_regs, 0, sizeof(cpuhp_regs));
    cpuhp_count = 0;
    memset(percpu_region, 0, PERCPU_REGION_SIZE);
    memset(events, 0, sizeof(events));
    event_count = 0;
    event_overflow = 0;
    captured_list_head = NULL;
}

static void reset_captured_head(void)
{
    if (captured_list_head) {
        captured_list_head->next = captured_list_head;
        captured_list_head->prev = captured_list_head;
    }
}

typedef void (*scenario_fn)(const struct implementation *impl, struct result *out);

static void run_scenario(const char *name, scenario_fn fn)
{
    struct result *oracle = calloc(1, sizeof(*oracle));
    struct result *rust = calloc(1, sizeof(*rust));

    require_true(oracle != NULL && rust != NULL, "scenario result allocation");

    reset_env();
    fn(&((struct implementation){
        .name = "oracle",
        .set = oracle_percpu_counter_set,
        .add_batch = oracle_percpu_counter_add_batch,
        .sync = oracle_percpu_counter_sync,
        .sum = oracle___percpu_counter_sum,
        .init_many = oracle___percpu_counter_init_many,
        .destroy_many = oracle_percpu_counter_destroy_many,
        .compare = oracle___percpu_counter_compare,
        .limited_add = oracle___percpu_counter_limited_add,
        .startup = oracle_percpu_counter_startup,
        .batch_object = &oracle_percpu_counter_batch,
    }), oracle);
    capture_events(oracle);
    reset_captured_head();

    reset_env();
    fn(&((struct implementation){
        .name = "rust",
        .set = percpu_counter_set,
        .add_batch = percpu_counter_add_batch,
        .sync = percpu_counter_sync,
        .sum = __percpu_counter_sum,
        .init_many = __percpu_counter_init_many,
        .destroy_many = percpu_counter_destroy_many,
        .compare = __percpu_counter_compare,
        .limited_add = __percpu_counter_limited_add,
        .startup = percpu_counter_startup,
        .batch_object = &percpu_counter_batch,
    }), rust);
    capture_events(rust);
    reset_captured_head();

    compare_results(oracle, rust, name);
    free(oracle);
    free(rust);
}

/* ---- helpers used by scenarios ---------------------------------------- */

static int32_t *cpu_slot(int32_t *base, unsigned int cpu)
{
    return (int32_t *)((unsigned char *)base + __per_cpu_offset[cpu]);
}

static int64_t wrap_add64(int64_t a, int64_t b)
{
    return (int64_t)((uint64_t)a + (uint64_t)b);
}

static int64_t wrap_sub64(int64_t a, int64_t b)
{
    return (int64_t)((uint64_t)a - (uint64_t)b);
}

static int64_t abs64_wrap(int64_t x)
{
    return x < 0 ? (int64_t)(0ULL - (uint64_t)x) : x;
}

static int64_t batch_unknown_model(int32_t batch, uint32_t online)
{
    return (int64_t)(uint64_t)((uint32_t)batch * online);
}

static int64_t arena_index(const void *ptr)
{
    const unsigned char *p = ptr;
    if (!ptr)
        return -1;
    if (p < percpu_region || p >= percpu_region + PERCPU_STRIDE)
        return -2;
    return (int64_t)(p - percpu_region);
}

static void encode_list_topology(struct result *out, struct percpu_counter *fbcs, uint32_t nr)
{
    uint32_t count = 0;
    bool complete = captured_list_head != NULL;

    if (!captured_list_head) {
        putv(out, -999);
        return;
    }

    struct list_head *pos = captured_list_head->next;
    while (pos != captured_list_head && count < 32) {
        int index = -1;
        for (uint32_t i = 0; i < nr; i++) {
            if ((struct list_head *)&fbcs[i].list == pos)
                index = (int)i;
        }
        putv(out, index);
        count++;
        pos = pos->next;
    }
    if (pos != captured_list_head)
        complete = false;
    putv(out, count);
    putv(out, complete);
}

static bool normal_reverse_topology(struct percpu_counter *fbcs, uint32_t nr)
{
    if (!captured_list_head)
        return false;
    struct list_head *pos = captured_list_head->next;
    for (uint32_t reverse = 0; reverse < nr; reverse++) {
        uint32_t expect = nr - 1 - reverse;
        if (pos == captured_list_head || pos != &fbcs[expect].list)
            return false;
        pos = pos->next;
    }
    return pos == captured_list_head;
}

static void encode_fbc(struct result *out, struct percpu_counter *fbc, uint32_t nr, uint32_t cpus)
{
    for (uint32_t i = 0; i < nr; i++) {
        putv(out, fbc[i].lock);
        putv(out, fbc[i].count);
        putv(out, arena_index(fbc[i].counters));
        putv(out, (uintptr_t)fbc[i].list.next == LIST_POISON1_C);
        putv(out, (uintptr_t)fbc[i].list.prev == LIST_POISON2_C);
        if (fbc[i].counters) {
            for (uint32_t cpu = 0; cpu < cpus; cpu++)
                putv(out, *cpu_slot(fbc[i].counters, cpu));
        }
    }
}

/* ---- init/destroy/list/allocation scenarios --------------------------- */

static void sc_init_destroy(const struct implementation *impl, struct result *out)
{
    static const uint32_t nrs[] = { 1, 2, 4 };
    static const int64_t amounts[] = { 0, 123, -77 };

    for (uint32_t round = 0; round < 3; round++) {
        uint32_t nr = nrs[round];
        struct percpu_counter *fbcs = calloc(nr, sizeof(*fbcs));
        require_true(fbcs != NULL, "calloc fbcs");
        int rc = impl->init_many(fbcs, amounts[round], GFP_KERNEL_C, nr, NULL);
        putv(out, rc);
        require_true(rc == 0, "init success");
        require_true(normal_reverse_topology(fbcs, nr), "reverse list insertion topology");
        encode_fbc(out, fbcs, nr, 2);
        encode_list_topology(out, fbcs, nr);

        impl->destroy_many(fbcs, nr);
        for (uint32_t i = 0; i < nr; i++) {
            putv(out, fbcs[i].counters == NULL);
            putv(out, (uintptr_t)fbcs[i].list.next == LIST_POISON1_C);
            putv(out, (uintptr_t)fbcs[i].list.prev == LIST_POISON2_C);
        }
        putv(out, captured_list_head->next == captured_list_head);
        putv(out, captured_list_head->prev == captured_list_head);
        free(fbcs);
    }

    /* Allocation failure: exact size/flags are still visible in events, the
     * first counters pointer is nulled, and no list operation occurs.
     */
    struct percpu_counter *fbcs = calloc(3, sizeof(*fbcs));
    fail_next_pcpu_alloc = 1;
    int rc = impl->init_many(fbcs, 55, GFP_KERNEL_C, 3, NULL);
    putv(out, rc);
    putv(out, -ENOMEM_C);
    putv(out, fbcs[0].counters == NULL);
    putv(out, event_count);
    free(fbcs);

    /* Zero-count initialization remains a successful lock/unlock round trip
     * when the zero-sized allocation succeeds in the harness environment.
     */
    fbcs = calloc(1, sizeof(*fbcs));
    rc = impl->init_many(fbcs, 9, GFP_KERNEL_C, 0, NULL);
    putv(out, rc);
    putv(out, arena_index(fbcs[0].counters));
    impl->destroy_many(fbcs, 0);
    free(fbcs);

    /* Corrupted-link deletion: the validator must refuse unlinking while the
     * upstream poison stores still happen.  Both objects execute the same
     * DEBUG_LIST composition.
     */
    fbcs = calloc(2, sizeof(*fbcs));
    rc = impl->init_many(fbcs, 1, GFP_KERNEL_C, 2, NULL);
    require_true(rc == 0, "corruption setup init");
    fbcs[0].list.next = &fbcs[1].list;
    impl->destroy_many(fbcs, 2);
    putv(out, (uintptr_t)fbcs[0].list.next == LIST_POISON1_C);
    putv(out, (uintptr_t)fbcs[0].list.prev == LIST_POISON2_C);
    free(fbcs);
}

/* ---- set/sum/sync scenarios ------------------------------------------- */

static void sc_set_sum_sync(const struct implementation *impl, struct result *out)
{
    struct percpu_counter *fbc = calloc(1, sizeof(*fbc));
    int rc = impl->init_many(fbc, 5, GFP_KERNEL_C, 1, NULL);
    require_true(rc == 0, "set/sum init");

    static const uint64_t possible_masks[] = { 3, 1, 2, 0 };
    static const int64_t set_amounts[] = { 0, 17, -33, INT64_C(0x123456789) };
    for (uint32_t m = 0; m < 4; m++) {
        for (uint32_t a = 0; a < 4; a++) {
            __cpu_possible_mask = possible_masks[m];
            fbc->count = 99;
            *cpu_slot(fbc->counters, 0) = 11;
            *cpu_slot(fbc->counters, 1) = -7;
            impl->set(fbc, set_amounts[a]);
            putv(out, fbc->count);
            putv(out, *cpu_slot(fbc->counters, 0));
            putv(out, *cpu_slot(fbc->counters, 1));
            putv(out, fbc->lock);
            require_true(fbc->count == set_amounts[a], "set count exact");
            if (__cpu_possible_mask & 1)
                require_true(*cpu_slot(fbc->counters, 0) == 0, "set zero cpu0");
            if (__cpu_possible_mask & 2)
                require_true(*cpu_slot(fbc->counters, 1) == 0, "set zero cpu1");
        }
    }
    __cpu_possible_mask = 3;

    static const uint64_t online[] = { 3, 1, 2, 0, 1 };
    static const uint64_t dying[] = { 0, 2, 1, 3, 2 };
    for (uint32_t m = 0; m < 5; m++) {
        __cpu_online_mask = online[m];
        __cpu_dying_mask = dying[m];
        fbc->count = 100;
        *cpu_slot(fbc->counters, 0) = 5;
        *cpu_slot(fbc->counters, 1) = -8;
        int64_t got = impl->sum(fbc);
        int64_t expect = 100;
        if ((online[m] | dying[m]) & 1)
            expect += 5;
        if ((online[m] | dying[m]) & 2)
            expect -= 8;
        putv(out, got);
        require_true(got == expect, "sum exact mask result");
    }

    static const int32_t sync_values[] = { -20, 0, 37, INT32_MAX, INT32_MIN };
    for (uint32_t i = 0; i < 5; i++) {
        fbc->count = -1000 + (int64_t)i * 100;
        *cpu_slot(fbc->counters, 0) = sync_values[i];
        *cpu_slot(fbc->counters, 1) = 77;
        impl->sync(fbc);
        putv(out, fbc->count);
        putv(out, *cpu_slot(fbc->counters, 0));
        putv(out, *cpu_slot(fbc->counters, 1));
        require_true(*cpu_slot(fbc->counters, 0) == 0, "sync zeroes current cpu");
    }

    impl->destroy_many(fbc, 1);
    free(fbc);
}

/* ---- add-batch scenarios ---------------------------------------------- */

static void model_add_batch(int64_t *count, int32_t *local, int64_t amount, int32_t batch)
{
    int64_t sum = wrap_add64((int64_t)*local, amount);
    if (abs64_wrap(sum) >= batch) {
        *count = wrap_add64(*count, sum);
        *local = 0;
    } else {
        *local = (int32_t)(uint32_t)sum;
    }
}

static void sc_add_batch(const struct implementation *impl, struct result *out)
{
    struct percpu_counter *fbc = calloc(1, sizeof(*fbc));
    int rc = impl->init_many(fbc, 0, GFP_KERNEL_C, 1, NULL);
    require_true(rc == 0, "add init");

    static const struct {
        int32_t local;
        int64_t amount;
        int32_t batch;
    } cases[] = {
        { 0, 1, 32 }, { 30, 1, 32 }, { 31, 1, 32 },
        { -30, -1, 32 }, { -31, -1, 32 }, { 0, -33, 32 },
        { 5, 20, 32 }, { -5, -20, 32 }, { 7, 25, 32 },
        { INT32_MAX, 1, 32 }, { INT32_MIN, -1, 32 },
        { 5, INT64_C(0x100000000), 32 }, { 5, -INT64_C(0x100000000), 32 },
        { 0, 0, 1 }, { 0, 1, 1 }, { -1, -1, 1 },
        { 12, 9, -1 }, { INT32_MAX - 3, 2, 100 }, { INT32_MIN + 4, -3, 100 },
    };

    for (uint32_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        int64_t model_count = 1000 + (int64_t)i * 17;
        int32_t model_local = cases[i].local;

        fbc->count = model_count;
        *cpu_slot(fbc->counters, 0) = cases[i].local;
        *cpu_slot(fbc->counters, 1) = -123;
        impl->add_batch(fbc, cases[i].amount, cases[i].batch);
        model_add_batch(&model_count, &model_local, cases[i].amount, cases[i].batch);

        putv(out, fbc->count);
        putv(out, *cpu_slot(fbc->counters, 0));
        putv(out, *cpu_slot(fbc->counters, 1));
        require_true(fbc->count == model_count, "add count model");
        require_true(*cpu_slot(fbc->counters, 0) == model_local, "add local model");
        require_true(*cpu_slot(fbc->counters, 1) == -123, "add other cpu untouched");
    }

    impl->destroy_many(fbc, 1);
    free(fbc);
}

/* ---- compare scenarios ------------------------------------------------- */

static int compare_model(int64_t count, int32_t local0, int32_t local1,
                         uint32_t online, int64_t rhs, int32_t batch)
{
    int64_t unknown = batch_unknown_model(batch, online);
    if (abs64_wrap(wrap_sub64(count, rhs)) > unknown)
        return count > rhs ? 1 : -1;
    int64_t sum = count;
    if (online & 1)
        sum = wrap_add64(sum, local0);
    if (online & 2)
        sum = wrap_add64(sum, local1);
    if (sum > rhs)
        return 1;
    if (sum < rhs)
        return -1;
    return 0;
}

static void sc_compare(const struct implementation *impl, struct result *out)
{
    struct percpu_counter *fbc = calloc(1, sizeof(*fbc));
    int rc = impl->init_many(fbc, 0, GFP_KERNEL_C, 1, NULL);
    require_true(rc == 0, "compare init");

    static const int64_t counts[] = { -100, 0, 50 };
    static const int64_t rhses[] = { -101, -100, 0, 49, 50 };
    static const int32_t locals0[] = { 0, 7, -13 };
    static const int32_t locals1[] = { 0, -5, 19 };
    static const int32_t batches[] = { 1, 32, -1, INT32_C(0x40000000) };
    static const uint32_t onlines[] = { 1, 2 };

    __cpu_dying_mask = 0;
    for (uint32_t ci = 0; ci < 3; ci++)
    for (uint32_t ri = 0; ri < 5; ri++)
    for (uint32_t l0 = 0; l0 < 3; l0++)
    for (uint32_t l1 = 0; l1 < 3; l1++)
    for (uint32_t bi = 0; bi < 4; bi++)
    for (uint32_t oi = 0; oi < 2; oi++) {
        int64_t count = counts[ci];
        int64_t rhs = rhses[ri];
        int32_t local0 = locals0[l0];
        int32_t local1 = locals1[l1];
        int32_t batch = batches[bi];
        uint32_t online = onlines[oi];

        __cpu_online_mask = online;
        __num_online_cpus = online == 2 ? 2 : 1;
        fbc->count = count;
        *cpu_slot(fbc->counters, 0) = local0;
        *cpu_slot(fbc->counters, 1) = local1;
        int got = impl->compare(fbc, rhs, batch);
        int expect = compare_model(count, local0, local1, online, rhs, batch);
        putv(out, got);
        require_true(got == expect, "compare model result");
        putv(out, fbc->count);
        putv(out, *cpu_slot(fbc->counters, 0));
        putv(out, *cpu_slot(fbc->counters, 1));
    }

    impl->destroy_many(fbc, 1);
    free(fbc);
}

/* ---- limited-add scenarios -------------------------------------------- */

static void sc_limited(const struct implementation *impl, struct result *out)
{
    struct percpu_counter *fbc = calloc(1, sizeof(*fbc));
    int rc = impl->init_many(fbc, 0, GFP_KERNEL_C, 1, NULL);
    require_true(rc == 0, "limited init");

    static const struct {
        int64_t shared;
        int32_t local0;
        int32_t local1;
        uint32_t online;
        int32_t batch;
        int64_t limit;
        int64_t amount;
    } cases[] = {
        /* zero amount is accepted without touching state */
        { 10, 3, 4, 3, 32, 100, 0 },
        /* local fast-path positive/negative acceptance */
        { 10, 0, 0, 3, 32, 100, 5 },
        { 10, 0, 0, 3, 32, 0, -5 },
        /* exact local-batch boundary remains fast when uncertainty proves safe */
        { 10, 20, 0, 1, 32, 100, 12 },
        { 10, -20, 0, 1, 32, -100, -12 },
        /* over batch requires the locked path but is accepted and folded */
        { 10, 31, 0, 1, 32, 100, 1 },
        { 10, -31, 0, 1, 32, -100, -1 },
        /* positive uncertainty: clearly impossible, clearly safe, precise-only */
        { 90, 0, 0, 1, 32, 100, 20 },
        { 10, 0, 0, 1, 32, 100, 5 },
        { 70, 10, 20, 3, 16, 100, 20 },
        { 70, 10, 20, 3, 16, 89, 20 },
        /* negative uncertainty symmetric cases */
        { -90, 0, 0, 1, 32, -100, -20 },
        { -10, 0, 0, 1, 32, -100, -5 },
        { -70, -10, -20, 3, 16, -100, -20 },
        { -70, -10, -20, 3, 16, -89, -20 },
        /* width-sensitive unsigned batch multiplication cases */
        { 0, 0, 0, 3, INT32_C(0x40000000), 100, 1 },
        { 0, 0, 0, 3, -1, 100, 1 },
        { 0, 0, 0, 1, -1, -100, -1 },
        /* exact-limit acceptance/rejection boundaries */
        { 90, 0, 0, 1, 1, 100, 10 },
        { 91, 0, 0, 1, 1, 100, 10 },
        { -90, 0, 0, 1, 1, -100, -10 },
        { -91, 0, 0, 1, 1, -100, -10 },
    };

    for (uint32_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        __cpu_online_mask = cases[i].online;
        __cpu_dying_mask = 0;
        __num_online_cpus = cases[i].online == 3 ? 2 : (cases[i].online ? 1 : 0);
        fbc->count = cases[i].shared;
        *cpu_slot(fbc->counters, 0) = cases[i].local0;
        *cpu_slot(fbc->counters, 1) = cases[i].local1;
        int64_t before_total = cases[i].shared;
        if (cases[i].online & 1)
            before_total = wrap_add64(before_total, cases[i].local0);
        if (cases[i].online & 2)
            before_total = wrap_add64(before_total, cases[i].local1);

        bool got = impl->limited_add(fbc, cases[i].limit, cases[i].amount, cases[i].batch);
        int64_t after_total = fbc->count;
        if (cases[i].online & 1)
            after_total = wrap_add64(after_total, *cpu_slot(fbc->counters, 0));
        if (cases[i].online & 2)
            after_total = wrap_add64(after_total, *cpu_slot(fbc->counters, 1));

        putv(out, got);
        putv(out, fbc->count);
        putv(out, *cpu_slot(fbc->counters, 0));
        putv(out, *cpu_slot(fbc->counters, 1));
        if (got)
            require_true(after_total == wrap_add64(before_total, cases[i].amount),
                         "accepted limited add exact conservation");
        else
            require_true(after_total == before_total,
                         "rejected limited add preserves exact total");
    }

    impl->destroy_many(fbc, 1);
    free(fbc);
}

/* ---- cpuhotplug startup/dead scenarios -------------------------------- */

static void encode_cpuhp(struct result *out)
{
    putv(out, cpuhp_count);
    uint32_t n = cpuhp_count < MAX_CPUHP ? cpuhp_count : MAX_CPUHP;
    for (uint32_t i = 0; i < n; i++) {
        putv(out, cpuhp_regs[i].state);
        putv(out, strcmp(cpuhp_regs[i].name,
                         i == 0 ? "lib/percpu_cnt:online" : "lib/percpu_cnt:dead") == 0);
        putv(out, cpuhp_regs[i].invoke);
        putv(out, cpuhp_regs[i].has_startup);
        putv(out, cpuhp_regs[i].has_teardown);
        putv(out, cpuhp_regs[i].multi);
    }
}

static void sc_startup_dead(const struct implementation *impl, struct result *out)
{
    __num_online_cpus = 2;
    *impl->batch_object = 32;
    int rc = impl->startup();
    putv(out, rc);
    require_true(rc == 0, "startup returns zero");
    encode_cpuhp(out);
    require_true(cpuhp_count == 2, "two cpuhp registrations");
    require_true(cpuhp_regs[0].state == 191 && cpuhp_regs[0].invoke &&
                 cpuhp_regs[0].has_startup && !cpuhp_regs[0].has_teardown &&
                 !cpuhp_regs[0].multi, "online registration shape");
    require_true(cpuhp_regs[1].state == 28 && !cpuhp_regs[1].invoke &&
                 !cpuhp_regs[1].has_startup && cpuhp_regs[1].has_teardown &&
                 !cpuhp_regs[1].multi, "dead registration shape");

    rc = cpuhp_regs[0].startup(0);
    putv(out, rc);
    putv(out, *impl->batch_object);
    require_true(*impl->batch_object == 32, "batch max floor");

    static const uint32_t online_cases[] = {
        0, 1, 15, 16, 17, 0x3fffffffU, 0x40000000U, 0xffffffffU
    };
    for (uint32_t i = 0; i < sizeof(online_cases) / sizeof(online_cases[0]); i++) {
        __num_online_cpus = (int32_t)online_cases[i];
        rc = cpuhp_regs[0].startup(0);
        int32_t nr = (int32_t)online_cases[i];
        int32_t doubled = (int32_t)((uint32_t)nr * 2U);
        int32_t expect = doubled < 32 ? 32 : doubled;
        putv(out, rc);
        putv(out, *impl->batch_object);
        require_true(*impl->batch_object == expect, "compute batch exact width matrix");
    }
    __num_online_cpus = 2;

    struct percpu_counter *fbcs = calloc(3, sizeof(*fbcs));
    rc = impl->init_many(fbcs, 100, GFP_KERNEL_C, 3, NULL);
    require_true(rc == 0, "dead test init");
    for (uint32_t i = 0; i < 3; i++) {
        fbcs[i].count = 100 + i * 10;
        *cpu_slot(fbcs[i].counters, 0) = 1000 + (int32_t)i;
        *cpu_slot(fbcs[i].counters, 1) = -20 + (int32_t)i * 7;
    }
    rc = cpuhp_regs[1].teardown(1);
    putv(out, rc);
    for (uint32_t i = 0; i < 3; i++) {
        putv(out, fbcs[i].count);
        putv(out, *cpu_slot(fbcs[i].counters, 0));
        putv(out, *cpu_slot(fbcs[i].counters, 1));
        require_true(*cpu_slot(fbcs[i].counters, 1) == 0, "dead cpu slot zeroed");
        require_true(fbcs[i].count == 100 + i * 10 + (-20 + (int32_t)i * 7),
                     "dead cpu fold exact");
    }
    putv(out, *impl->batch_object);
    encode_list_topology(out, fbcs, 3);
    impl->destroy_many(fbcs, 3);
    free(fbcs);

    /* Negative cpuhp returns only feed compiled-out WARN conditions. */
    memset(cpuhp_regs, 0, sizeof(cpuhp_regs));
    cpuhp_count = 0;
    cpuhp_fail_call = 1;
    rc = impl->startup();
    putv(out, rc);
    encode_cpuhp(out);
    memset(cpuhp_regs, 0, sizeof(cpuhp_regs));
    cpuhp_count = 0;
    cpuhp_fail_call = 2;
    rc = impl->startup();
    putv(out, rc);
    encode_cpuhp(out);
}

/* ---- two-current-CPU segment stress ------------------------------------ */

struct stress_context {
    const struct implementation *impl;
    struct percpu_counter *fbc;
    unsigned int cpu;
    uint32_t iterations;
};

static void set_gs_base(unsigned long base)
{
    long rc = syscall(SYS_arch_prctl, ARCH_SET_GS, base);
    if (rc != 0) {
        fprintf(stderr, "ARCH_SET_GS failed: %ld\n", rc);
        abort();
    }
}

static void *stress_thread(void *arg)
{
    struct stress_context *ctx = arg;
    set_gs_base(ctx->cpu == 0 ? 0UL : PERCPU_STRIDE);

    for (uint32_t i = 0; i < ctx->iterations; i++) {
        ctx->impl->add_batch(ctx->fbc, 1, 1000000);
        if ((i & 0xfff) == 0xfff)
            ctx->impl->sync(ctx->fbc);
    }
    return NULL;
}

static uint64_t stress_one(const struct implementation *impl, int64_t *count_out,
                           int64_t *slot_total)
{
    struct percpu_counter *fbc = calloc(1, sizeof(*fbc));
    pthread_t threads[2];
    struct stress_context contexts[2];

    reset_env();
    int rc = impl->init_many(fbc, 0, GFP_KERNEL_C, 1, NULL);
    require_true(rc == 0, "stress init");

    for (unsigned int cpu = 0; cpu < 2; cpu++) {
        contexts[cpu].impl = impl;
        contexts[cpu].fbc = fbc;
        contexts[cpu].cpu = cpu;
        contexts[cpu].iterations = 20000;
        rc = pthread_create(&threads[cpu], NULL, stress_thread, &contexts[cpu]);
        if (rc) {
            fprintf(stderr, "pthread_create failed: %d\n", rc);
            abort();
        }
    }
    for (unsigned int cpu = 0; cpu < 2; cpu++)
        pthread_join(threads[cpu], NULL);

    set_gs_base(0);
    int64_t sum = impl->sum(fbc);
    *count_out = fbc->count;
    *slot_total = *cpu_slot(fbc->counters, 0) + (int64_t)*cpu_slot(fbc->counters, 1);
    require_true(sum == 40000, "stress exact conservation");
    impl->destroy_many(fbc, 1);
    free(fbc);
    reset_captured_head();
    return (uint64_t)sum;
}

static void run_stress(const struct implementation *oracle_impl,
                       const struct implementation *rust_impl)
{
    int64_t ocount = 0, rcount = 0, oslots = 0, rslots = 0;
    uint64_t osum = stress_one(oracle_impl, &ocount, &oslots);
    uint64_t rsum = stress_one(rust_impl, &rcount, &rslots);
    check_u64(osum, rsum, "stress sum");
    check_u64((uint64_t)ocount, (uint64_t)rcount, "stress shared count");
    check_u64((uint64_t)oslots, (uint64_t)rslots, "stress residual slots");
    require_true(ocount + oslots == 40000, "oracle stress decomposition");
    require_true(rcount + rslots == 40000, "rust stress decomposition");
}

int main(void)
{
    percpu_region = mmap(NULL, PERCPU_REGION_SIZE, PROT_READ | PROT_WRITE,
                         MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (percpu_region == MAP_FAILED) {
        perror("mmap percpu region");
        return 2;
    }

    run_scenario("init-destroy-list-allocation", sc_init_destroy);
    run_scenario("set-sum-sync", sc_set_sum_sync);
    run_scenario("add-batch-fast-slow", sc_add_batch);
    run_scenario("compare-approximate-precise", sc_compare);
    run_scenario("limited-add-boundaries", sc_limited);
    run_scenario("cpuhp-startup-dead", sc_startup_dead);

    const struct implementation oracle_impl = {
        .name = "oracle",
        .set = oracle_percpu_counter_set,
        .add_batch = oracle_percpu_counter_add_batch,
        .sync = oracle_percpu_counter_sync,
        .sum = oracle___percpu_counter_sum,
        .init_many = oracle___percpu_counter_init_many,
        .destroy_many = oracle_percpu_counter_destroy_many,
        .compare = oracle___percpu_counter_compare,
        .limited_add = oracle___percpu_counter_limited_add,
        .startup = oracle_percpu_counter_startup,
        .batch_object = &oracle_percpu_counter_batch,
    };
    const struct implementation rust_impl = {
        .name = "rust",
        .set = percpu_counter_set,
        .add_batch = percpu_counter_add_batch,
        .sync = percpu_counter_sync,
        .sum = __percpu_counter_sum,
        .init_many = __percpu_counter_init_many,
        .destroy_many = percpu_counter_destroy_many,
        .compare = __percpu_counter_compare,
        .limited_add = __percpu_counter_limited_add,
        .startup = percpu_counter_startup,
        .batch_object = &percpu_counter_batch,
    };
    run_stress(&oracle_impl, &rust_impl);

    if (failures) {
        fprintf(stderr, "percpu_counter differential FAIL: checks=%llu failures=%llu\n",
                (unsigned long long)checks, (unsigned long long)failures);
        return 1;
    }
    fprintf(stderr, "percpu_counter differential PASS: checks=%llu failures=0\n",
            (unsigned long long)checks);
    return 0;
}
