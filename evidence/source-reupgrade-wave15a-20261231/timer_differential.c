// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for kernel/time/timer.c.  It executes the
 * exact machine code of one implementation object per executable (GCC oracle
 * or genuine Rust) under an identical controlled execution environment.
 * Validation-only tooling; neither the harness nor object copies participate
 * in the kernel build.
 *
 * The wheel is environment-sensitive, so the harness supplies the exact extern
 * surface: spinlocks, find_bit, jiffies, per-CPU displacement/cpu/current/
 * preempt-count state, timer-tick externs, and softirq endpoints.  CPU0 uses
 * userspace's zero GS base.  CPU1 pthreads may use ARCH_SET_GS=TIMER_BASE_SIZE;
 * the per-CPU fixed variables are laid out at the same stride.  The timer
 * object's one-template `.data..percpu` section is followed immediately by a
 * controlled padding page of the same size, making CPU1's base contiguous in
 * the upstream per-CPU replication shape.
 */
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <stddef.h>
#include <unistd.h>

#ifndef ARCH_SET_GS
#define ARCH_SET_GS 0x1001
#endif
#ifndef ARCH_GET_GS
#define ARCH_GET_GS 0x1004
#endif

#define TB_SIZE 0x1280UL
#define PCPU_STRIDE TB_SIZE
#define WHEEL_SIZE 576U
#define LVL_DEPTH 9U
#define TIMER_BASES_CPUS 2U
#define MAX_TIMERS 32U
#define MAX_EVENTS 30000U
#define INITIAL_JIFFIES 0xfffedb08UL
#define TIMER_NEXT_MAX_DELTA ((1UL << 30) - 1)
#define PREEMPT_ENABLED (1UL << 63)
#define HZ 250UL

#define TIMER_CPUMASK 0x0003ffffU
#define TIMER_MIGRATING 0x00040000U
#define TIMER_DEFERRABLE 0x00080000U
#define TIMER_PINNED 0x00100000U
#define TIMER_IRQSAFE 0x00200000U
#define TIMER_ARRAYSHIFT 22U
#define TIMER_ARRAYMASK 0xffc00000U
#define LIST_POISON2 0xdead000000000122UL

#define PC_CPU_NUMBER 0x40UL
#define PC_THIS_CPU_OFF 0x48UL
#define PC_PREEMPT_COUNT 0x50UL
#define PC_CURRENT_TASK 0x58UL

struct hlist_node {
    struct hlist_node *next;
    struct hlist_node **pprev;
};
struct hlist_head {
    struct hlist_node *first;
};
struct timer_list {
    struct hlist_node entry;
    unsigned long expires;
    void (*function)(struct timer_list *);
    uint32_t flags;
    uint32_t pad;
};
struct timer_base {
    uint32_t lock;
    uint32_t lock_pad;
    struct timer_list *running_timer;
    unsigned long clk;
    unsigned long next_expiry;
    uint32_t cpu;
    uint8_t next_expiry_recalc;
    uint8_t is_idle;
    uint8_t timers_pending;
    uint8_t state_pad;
    unsigned long pending_map[9];
    struct hlist_head vectors[WHEEL_SIZE];
} __attribute__((aligned(64)));

_Static_assert(sizeof(struct timer_list) == 0x28, "timer_list size");
_Static_assert(sizeof(struct timer_base) == TB_SIZE, "timer_base size");
_Static_assert(__builtin_offsetof(struct timer_base, pending_map) == 0x28, "pending map");
_Static_assert(__builtin_offsetof(struct timer_base, vectors) == 0x70, "vectors");

/* Fixed per-CPU variables are aliases into this area by linker --defsym. */
unsigned char harness_percpu_area[2 * PCPU_STRIDE] __attribute__((aligned(4096)));
volatile unsigned long jiffies;
uint64_t __per_cpu_offset[2] = { 0, PCPU_STRIDE };
uint64_t __cpu_possible_mask = 3;
int force_irqthreads_key;
/* Validation-copy export relocation target; the wheel reads harness jiffies. */
uint64_t jiffies_64 = INITIAL_JIFFIES;

/* CPU1 timer-base backing immediately after the object's CPU0 template.
 * This definition lives in a separate validation padding object so its
 * section contribution is adjacent to the implementation object at link time. */
extern unsigned char timer_cpu1_padding[TB_SIZE];

/* Object interface.  One implementation is linked per executable. */
extern unsigned int calc_wheel_index(unsigned long expires, unsigned long clk,
                                     unsigned long *bucket_expiry);
extern void run_timer_softirq(void);
extern unsigned char timer_bases[];
extern void timers_init(void);
extern int timers_prepare_cpu(unsigned int cpu);
extern int timers_dead_cpu(unsigned int cpu);
extern void update_process_times(int user_tick);
extern void timer_init_key(struct timer_list *, void (*)(struct timer_list *),
                           unsigned int, const char *, void *);
extern int mod_timer_pending(struct timer_list *, unsigned long);
extern int mod_timer(struct timer_list *, unsigned long);
extern int timer_reduce(struct timer_list *, unsigned long);
extern void add_timer(struct timer_list *);
extern void add_timer_local(struct timer_list *);
extern void add_timer_global(struct timer_list *);
extern void add_timer_on(struct timer_list *, int);
extern int harness_timer_delete(struct timer_list *) __asm__("timer_delete");
extern int timer_shutdown(struct timer_list *);
extern int harness_timer_delete_sync_try(struct timer_list *) __asm__("timer_delete_sync_try");
extern int harness_timer_delete_sync(struct timer_list *) __asm__("timer_delete_sync");
extern int timer_shutdown_sync(struct timer_list *);
extern unsigned long __round_jiffies_relative(unsigned long, int);
extern unsigned long round_jiffies(unsigned long);
extern unsigned long round_jiffies_relative(unsigned long);
extern unsigned long __round_jiffies_up_relative(unsigned long, int);
extern unsigned long round_jiffies_up(unsigned long);
extern unsigned long round_jiffies_up_relative(unsigned long);

/* ---- deterministic event and output plumbing --------------------------- */

enum event_code {
    EV_LOCK_SAVE = 1,
    EV_UNLOCK_SAVE = 2,
    EV_LOCK = 3,
    EV_UNLOCK = 4,
    EV_LOCK_IRQ = 5,
    EV_UNLOCK_IRQ = 6,
    EV_CALLBACK = 7,
    EV_OPEN_SOFTIRQ = 8,
    EV_RAISE_KTIMERS = 9,
    EV_RAISE_SOFTIRQ = 10,
    EV_PREEMPT_THUNK = 11,
    EV_ACCOUNT = 12,
    EV_HRTIMER = 13,
    EV_RCU = 14,
    EV_IRQWORK = 15,
    EV_SCHED = 16,
};

struct event {
    uint16_t code;
    uint16_t cpu;
    uint32_t arg;
    uint32_t pad;
};

static struct event events[MAX_EVENTS];
static uint32_t event_count;
static uint32_t event_overflow;
static bool events_enabled = true;
static uint64_t checks;
static uint64_t harness_failures;
static struct timer_list timers[MAX_TIMERS];
static unsigned long callback_preempt_low[MAX_TIMERS];
static uint64_t callback_sequence;
static unsigned char task_storage[2][0x100] __attribute__((aligned(64)));

static void record_event(uint16_t code, uint16_t cpu, uint32_t arg)
{
    if (!events_enabled)
        return;
    uint32_t n = __atomic_add_fetch(&event_count, 1, __ATOMIC_RELAXED) - 1;
    if (n < MAX_EVENTS) {
        events[n].code = code;
        events[n].cpu = cpu;
        events[n].arg = arg;
        events[n].pad = 0;
    } else {
        __atomic_store_n(&event_overflow, 1, __ATOMIC_RELAXED);
    }
}

static void out_u64(const char *tag, uint64_t value)
{
    printf("%s=0x%llx\n", tag, (unsigned long long)value);
    checks++;
}

static void out_i64(const char *tag, int64_t value)
{
    printf("%s=%lld\n", tag, (long long)value);
    checks++;
}

static void harness_require(bool condition, const char *what)
{
    checks++;
    if (!condition) {
        printf("HARNESS_FAILURE_%s=1\n", what);
        harness_failures++;
    }
}

static void clear_events(void)
{
    __atomic_store_n(&event_count, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&event_overflow, 0, __ATOMIC_RELAXED);
}

static void dump_events(const char *tag)
{
    printf("%s_count=%u overflow=%u\n", tag, event_count, event_overflow);
    checks += 2;
    for (uint32_t i = 0; i < event_count && i < MAX_EVENTS; i++) {
        printf("%s_%u=%u:%u:%u\n", tag, i, events[i].code, events[i].cpu, events[i].arg);
        checks++;
    }
    clear_events();
}

/* ---- controlled execution environment ---------------------------------- */

static struct timer_base *cpu_base(unsigned int cpu)
{
    return (struct timer_base *)(void *)(timer_bases + (size_t)cpu * TB_SIZE);
}

static uint16_t lock_cpu(const void *lock)
{
    if (lock == (const void *)cpu_base(0))
        return 0;
    if (lock == (const void *)cpu_base(1))
        return 1;
    return 15;
}

static void raw_lock_impl(uint32_t *lock)
{
    unsigned int spins = 0;
    while (__atomic_exchange_n(lock, 1, __ATOMIC_ACQUIRE) != 0) {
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
    raw_lock_impl(lock);
    record_event(EV_LOCK_SAVE, lock_cpu(lock), 0x202);
    return 0x202UL;
}

void _raw_spin_unlock_irqrestore(void *lock, unsigned long flags)
{
    record_event(EV_UNLOCK_SAVE, lock_cpu(lock), (uint32_t)flags);
    raw_unlock_impl(lock);
}

void _raw_spin_lock(void *lock)
{
    raw_lock_impl(lock);
    record_event(EV_LOCK, lock_cpu(lock), 0);
}

void _raw_spin_unlock(void *lock)
{
    record_event(EV_UNLOCK, lock_cpu(lock), 0);
    raw_unlock_impl(lock);
}

void _raw_spin_lock_irq(void *lock)
{
    raw_lock_impl(lock);
    record_event(EV_LOCK_IRQ, lock_cpu(lock), 0);
}

void _raw_spin_unlock_irq(void *lock)
{
    record_event(EV_UNLOCK_IRQ, lock_cpu(lock), 0);
    raw_unlock_impl(lock);
}

unsigned long _find_next_bit(const unsigned long *addr, unsigned long nbits,
                             unsigned long start)
{
    for (unsigned long bit = start; bit < nbits; bit++) {
        if (addr[bit / 64] & (1UL << (bit % 64)))
            return bit;
    }
    return nbits;
}

void open_softirq(int nr, void (*action)(void))
{
    record_event(EV_OPEN_SOFTIRQ, 15, (uint32_t)nr);
    harness_require(action == run_timer_softirq, "open_action");
}

void raise_ktimers_thread(unsigned int nr)
{
    record_event(EV_RAISE_KTIMERS, 15, nr);
}

void __raise_softirq_irqoff(unsigned int nr)
{
    record_event(EV_RAISE_SOFTIRQ, 15, nr);
}

void preempt_schedule_thunk(void)
{
    record_event(EV_PREEMPT_THUNK, 15, 0);
}

void account_process_tick(void *task, int user_tick)
{
    (void)task;
    record_event(EV_ACCOUNT, 15, (uint32_t)user_tick);
}

void hrtimer_run_queues(void)
{
    record_event(EV_HRTIMER, 15, 0);
}

void rcu_sched_clock_irq(int user_tick)
{
    record_event(EV_RCU, 15, (uint32_t)user_tick);
}

void irq_work_tick(void)
{
    record_event(EV_IRQWORK, 15, 0);
}

void sched_tick(void)
{
    record_event(EV_SCHED, 15, 0);
}

/* ---- per-CPU fixed-variable control ------------------------------------- */

static void pcpu_write64(unsigned int cpu, unsigned long off, uint64_t value)
{
    uint64_t *p = (uint64_t *)(void *)(harness_percpu_area + cpu * PCPU_STRIDE + off);
    *p = value;
}

static void pcpu_write32(unsigned int cpu, unsigned long off, uint32_t value)
{
    uint32_t *p = (uint32_t *)(void *)(harness_percpu_area + cpu * PCPU_STRIDE + off);
    *p = value;
}

static uint64_t pcpu_read64(unsigned int cpu, unsigned long off)
{
    const uint64_t *p = (const uint64_t *)(const void *)(harness_percpu_area + cpu * PCPU_STRIDE + off);
    return *p;
}

static void init_cpu_environment(void)
{
    memset(harness_percpu_area, 0, sizeof(harness_percpu_area));
    for (unsigned int cpu = 0; cpu < 2; cpu++) {
        pcpu_write32(cpu, PC_CPU_NUMBER, cpu);
        pcpu_write64(cpu, PC_THIS_CPU_OFF, cpu * PCPU_STRIDE);
        pcpu_write64(cpu, PC_PREEMPT_COUNT, PREEMPT_ENABLED);
        pcpu_write64(cpu, PC_CURRENT_TASK, (uint64_t)(uintptr_t)task_storage[cpu]);
    }
    unsigned long gsbase = 1;
    long rc = syscall(SYS_arch_prctl, ARCH_GET_GS, &gsbase);
    harness_require(rc == 0 && gsbase == 0, "gs0");
}

static void reset_preempt(void)
{
    for (unsigned int cpu = 0; cpu < 2; cpu++)
        pcpu_write64(cpu, PC_PREEMPT_COUNT, PREEMPT_ENABLED);
}

/* ---- timer helpers and normalized state --------------------------------- */

static int timer_id(const struct timer_list *timer)
{
    if (!timer)
        return -1;
    uintptr_t base = (uintptr_t)timers;
    uintptr_t p = (uintptr_t)timer;
    if (p < base || p >= base + sizeof(timers) || (p - base) % sizeof(timers[0]))
        return 90;
    return (int)((p - base) / sizeof(timers[0]));
}

static void test_callback(struct timer_list *timer)
{
    int id = timer_id(timer);
    uint64_t seq = __atomic_add_fetch(&callback_sequence, 1, __ATOMIC_RELAXED);
    if (id >= 0 && id < (int)MAX_TIMERS)
        callback_preempt_low[id] = pcpu_read64(0, PC_PREEMPT_COUNT) & 0xffffffffUL;
    record_event(EV_CALLBACK, 15, (uint32_t)((id << 8) | (int)(seq & 0xff)));
}

static void leaky_test_callback(struct timer_list *timer)
{
    int id = timer_id(timer);
    /* Deliberately leak three low preempt-count bits.  The upstream callback
     * wrapper must restore the original low bits while preserving the high
     * need-resched bit; this is host validation of that recovery edge. */
    uint64_t old = pcpu_read64(0, PC_PREEMPT_COUNT);
    pcpu_write64(0, PC_PREEMPT_COUNT, old + 3);
    record_event(EV_CALLBACK, 15, (uint32_t)(0x8000 | (id < 0 ? 0xff : id)));
}

static void init_test_timer(unsigned int id, unsigned long expires, uint32_t flags)
{
    timer_init_key(&timers[id], test_callback, flags, "harness", NULL);
    timers[id].expires = expires;
}

static void reset_timer_system(unsigned long start_jiffies)
{
    events_enabled = false;
    jiffies = start_jiffies;
    memset(timer_bases, 0, 2 * TB_SIZE);
    memset(timers, 0, sizeof(timers));
    memset(callback_preempt_low, 0, sizeof(callback_preempt_low));
    callback_sequence = 0;
    force_irqthreads_key = 0;
    reset_preempt();
    timers_init();
    clear_events();
    events_enabled = true;
}

static uint32_t timer_bucket_index(const struct timer_list *timer)
{
    return timer->flags >> TIMER_ARRAYSHIFT;
}

static void emit_timer_states(unsigned int count, const char *tag)
{
    for (unsigned int i = 0; i < count; i++) {
        const struct timer_list *t = &timers[i];
        int next_class = 2;
        if (!t->entry.next)
            next_class = 0;
        else if ((uintptr_t)t->entry.next == LIST_POISON2)
            next_class = 1;
        printf("%s_t%u_exp=0x%lx flags=0x%x idx=%u cpu=%u fn=%u pend=%u next=%u pprevnull=%u cbpc=0x%lx\n",
               tag, i, t->expires, t->flags, timer_bucket_index(t),
               t->flags & TIMER_CPUMASK, t->function != NULL,
               t->entry.pprev != NULL, next_class, t->entry.pprev == NULL,
               callback_preempt_low[i]);
        checks += 9;
    }
}

static void emit_base_state(unsigned int cpu, const char *tag)
{
    const struct timer_base *base = cpu_base(cpu);
    printf("%s_b%u_clk=0x%lx next=0x%lx cpu=%u recalc=%u idle=%u pending=%u running=%d\n",
           tag, cpu, base->clk, base->next_expiry, base->cpu,
           base->next_expiry_recalc, base->is_idle, base->timers_pending,
           timer_id(base->running_timer));
    checks += 8;
    for (unsigned int w = 0; w < 9; w++) {
        printf("%s_b%u_map%u=0x%lx\n", tag, cpu, w, base->pending_map[w]);
        checks++;
    }
    for (unsigned int i = 0; i < WHEEL_SIZE; i++) {
        const struct hlist_node *node = base->vectors[i].first;
        if (!node)
            continue;
        printf("%s_b%u_bucket%u=", tag, cpu, i);
        unsigned int count = 0;
        while (node && count++ < MAX_TIMERS + 2) {
            const struct timer_list *t = (const struct timer_list *)(const void *)node;
            printf("%d,", timer_id(t));
            node = node->next;
        }
        printf(";\n");
        checks++;
    }
}

static void emit_full_state(const char *tag, unsigned int timer_count)
{
    emit_timer_states(timer_count, tag);
    emit_base_state(0, tag);
    emit_base_state(1, tag);
    dump_events(tag);
}

/* ---- matrix 1: direct wheel arithmetic ---------------------------------- */

static uint64_t xorshift64(uint64_t *state)
{
    uint64_t x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    return x;
}

static void wheel_arithmetic_matrix(void)
{
    static const unsigned long fixed_clk[] = {
        0, 1, 2, 7, 8, 63, 64, 65, 1000, INITIAL_JIFFIES,
        0xffffff00UL, 0xffffffffUL, 0x100000000UL,
        0xffffffffffffff00UL, 0xffffffffffffffc0UL,
    };
    static const unsigned long boundary_delta[] = {
        0, 1, 2, 61, 62, 63, 64, 65, 66,
        502, 503, 504, 505, 511, 512, 513,
        4031, 4032, 4033, 4095, 4096, 4097,
        32766, 32767, 32768, 32769,
        262143, 262144, 262145,
        2097151, 2097152, 2097153,
        16777215, 16777216, 16777217,
        134217727, 134217728, 134217729,
        0x3effffffUL, 0x3f000000UL, 0x3f000001UL,
        0x40000000UL, 0x7fffffffUL, 0x80000000UL,
        0xffffffffUL, 0x100000000UL, 0xffffffffffffffUL,
    };

    printf("wheel_matrix_begin=1\n");
    for (unsigned int c = 0; c < sizeof(fixed_clk) / sizeof(fixed_clk[0]); c++) {
        unsigned long clk = fixed_clk[c];
        for (unsigned int d = 0; d < sizeof(boundary_delta) / sizeof(boundary_delta[0]); d++) {
            unsigned long bucket = 0;
            unsigned long expires = clk + boundary_delta[d];
            unsigned int idx = calc_wheel_index(expires, clk, &bucket);
            printf("wm_c%u_d%u_clk=0x%lx_exp=0x%lx_idx=0x%x_bucket=0x%lx\n",
                   c, d, clk, expires, idx, bucket);
            checks += 2;
        }
        for (unsigned long back = 1; back <= 0x100000000UL; back *= 0x100) {
            unsigned long bucket = 0;
            unsigned long expires = clk - back;
            unsigned int idx = calc_wheel_index(expires, clk, &bucket);
            printf("wm_past_c%u_b%lx_idx=0x%x_bucket=0x%lx\n", c, back, idx, bucket);
            checks += 2;
        }
    }

    uint64_t rng = 0x243f6a8885a308d3ULL;
    for (unsigned int i = 0; i < 6000; i++) {
        unsigned long clk = xorshift64(&rng);
        unsigned long expires = clk + xorshift64(&rng);
        if (i & 1)
            expires = clk - xorshift64(&rng);
        unsigned long bucket = 0;
        unsigned int idx = calc_wheel_index(expires, clk, &bucket);
        printf("wmr_%u_idx=0x%x_bucket=0x%lx\n", i, idx, bucket);
        checks += 2;
    }
    printf("wheel_matrix_end=1\n");
}

/* ---- matrix 2: rounding arithmetic -------------------------------------- */

static void rounding_matrix(void)
{
    static const unsigned long jvalues[] = {
        0, 1, 2, 61, 62, 63, 124, 125, 249, 250, 251, 499, 500,
        1000, 10000, 0x7fffffffUL, 0xffff0000UL, 0xffffffffUL,
        0x100000000UL, 0xfffffffffffff000UL,
    };
    static const unsigned long j0values[] = {
        0, 1, INITIAL_JIFFIES, 0xffffff00UL, 0xffffffffUL,
        0x100000000UL, 0xfffffffffffff000UL,
    };

    printf("rounding_matrix_begin=1\n");
    for (unsigned int z = 0; z < sizeof(j0values) / sizeof(j0values[0]); z++) {
        jiffies = j0values[z];
        for (unsigned int v = 0; v < sizeof(jvalues) / sizeof(jvalues[0]); v++) {
            unsigned long j = jvalues[v];
            printf("rj_z%u_v%u_a=0x%lx b=0x%lx c=0x%lx d=0x%lx e=0x%lx f=0x%lx g=0x%lx h=0x%lx\n",
                   z, v,
                   __round_jiffies_relative(j, 0), __round_jiffies_relative(j, 1),
                   round_jiffies(j), round_jiffies_relative(j),
                   __round_jiffies_up_relative(j, 0), __round_jiffies_up_relative(j, 1),
                   round_jiffies_up(j), round_jiffies_up_relative(j));
            checks += 8;
        }
    }
    uint64_t rng = 0x452821e638d01377ULL;
    for (unsigned int i = 0; i < 2500; i++) {
        unsigned long j = xorshift64(&rng);
        jiffies = xorshift64(&rng);
        printf("rjr_%u_a=0x%lx b=0x%lx c=0x%lx d=0x%lx\n", i,
               __round_jiffies_relative(j, 0), __round_jiffies_relative(j, 1),
               __round_jiffies_up_relative(j, 0), __round_jiffies_up_relative(j, 1));
        checks += 4;
    }
    printf("rounding_matrix_end=1\n");
}

/* ---- matrix 3: enqueue/modify/delete/shutdown state machine ------------- */

static void enqueue_matrix(void)
{
    static const unsigned long deltas[] = {
        0, 1, 2, 62, 63, 64, 503, 504, 4095, 32768, 262144, 2097152
    };
    reset_timer_system(1000);
    printf("enqueue_matrix_begin=1\n");
    for (unsigned int i = 0; i < 12; i++) {
        uint32_t flags = 0;
        if (i & 1)
            flags |= TIMER_DEFERRABLE;
        if (i & 2)
            flags |= TIMER_PINNED;
        if (i & 4)
            flags |= TIMER_IRQSAFE;
        init_test_timer(i, jiffies + deltas[i], flags);
        add_timer(&timers[i]);
    }
    emit_full_state("enqueue_matrix", 12);
    printf("enqueue_matrix_end=1\n");
}

static void state_api_matrix(void)
{
    reset_timer_system(4096);
    printf("state_api_begin=1\n");
    for (unsigned int i = 0; i < 8; i++)
        init_test_timer(i, jiffies + 20 + i, 0);

    add_timer(&timers[0]);
    out_i64("sa_add0", 1);
    out_i64("sa_mod_same", mod_timer(&timers[0], timers[0].expires));
    out_i64("sa_mod_bucket", mod_timer(&timers[0], timers[0].expires + 1));
    out_i64("sa_reduce_later", timer_reduce(&timers[0], timers[0].expires + 3));
    out_i64("sa_reduce_earlier", timer_reduce(&timers[0], timers[0].expires - 2));
    out_i64("sa_pending_active", mod_timer_pending(&timers[0], timers[0].expires + 5));
    out_i64("sa_pending_inactive", mod_timer_pending(&timers[1], timers[1].expires + 5));
    out_i64("sa_mod_inactive", mod_timer(&timers[1], timers[1].expires + 5));
    out_i64("sa_delete_inactive", harness_timer_delete(&timers[2]));
    add_timer(&timers[2]);
    out_i64("sa_delete_pending", harness_timer_delete(&timers[2]));
    add_timer(&timers[3]);
    out_i64("sa_try_pending", harness_timer_delete_sync_try(&timers[3]));
    add_timer(&timers[4]);
    out_i64("sa_shutdown_pending", timer_shutdown(&timers[4]));
    out_i64("sa_rearm_shutdown", mod_timer(&timers[4], jiffies + 100));
    out_i64("sa_shutdown_inactive", timer_shutdown(&timers[5]));
    out_i64("sa_shutdown_sync", timer_shutdown_sync(&timers[6]));
    out_i64("sa_delete_sync_inactive", harness_timer_delete_sync(&timers[7]));
    init_test_timer(4, jiffies + 33, TIMER_DEFERRABLE);
    out_i64("sa_reinit_rearm", mod_timer(&timers[4], jiffies + 33));
    add_timer(&timers[5]);
    emit_full_state("state_api", 8);
    printf("state_api_end=1\n");
}

static void pseudo_random_state_matrix(void)
{
    uint64_t rng = 0x9e3779b97f4a7c15ULL;
    reset_timer_system(INITIAL_JIFFIES);
    printf("prstate_begin=1\n");
    for (unsigned int i = 0; i < 16; i++)
        init_test_timer(i, jiffies + 1 + (i * 3), (i & 7) << 19);

    for (unsigned int step = 0; step < 260; step++) {
        unsigned int id = (unsigned int)(xorshift64(&rng) & 15);
        unsigned int op = (unsigned int)(xorshift64(&rng) % 11);
        unsigned long delta = xorshift64(&rng) % 700;
        if (step % 37 == 0)
            delta = xorshift64(&rng) & 0xffffff;
        int rc = -99;
        switch (op) {
        case 0: rc = mod_timer(&timers[id], jiffies + delta); break;
        case 1: rc = mod_timer_pending(&timers[id], jiffies + delta); break;
        case 2: rc = timer_reduce(&timers[id], jiffies + delta); break;
        case 3: add_timer(&timers[id]); rc = 100; break;
        case 4: add_timer_local(&timers[id]); rc = 101; break;
        case 5: add_timer_global(&timers[id]); rc = 102; break;
        case 6: add_timer_on(&timers[id], (int)(step & 1)); rc = 103; break;
        case 7: rc = harness_timer_delete(&timers[id]); break;
        case 8: rc = timer_shutdown(&timers[id]); break;
        case 9: rc = harness_timer_delete_sync_try(&timers[id]); break;
        default:
            /* init_timer_key() is upstream-valid only for inactive timers;
             * use it as the shutdown recovery path, never to overwrite a live
             * hlist node. */
            if (!timers[id].entry.pprev) {
                init_test_timer(id, jiffies + delta, (uint32_t)(step & 7) << 19);
                rc = 104;
            } else {
                rc = 105;
            }
            break;
        }
        printf("prstate_step%u_id%u_op%u_rc=%d\n", step, id, op, rc);
        checks++;
        if ((step % 40) == 39) {
            jiffies += 3 + (step % 5);
            printf("prstate_clock%u_jiffies=0x%lx\n", step, jiffies);
            checks++;
        }
    }
    emit_full_state("prstate", 16);
    printf("prstate_end=1\n");
}

/* ---- matrix 4: controlled expiry, ordering, IRQ-safe composition -------- */

static void expiry_same_tick_matrix(void)
{
    reset_timer_system(8192);
    printf("expiry_same_begin=1\n");
    for (unsigned int i = 0; i < 6; i++) {
        uint32_t flags = (i == 2 || i == 5) ? TIMER_IRQSAFE : 0;
        init_test_timer(i, jiffies + 1, flags);
        add_timer(&timers[i]);
    }
    /* Level-zero bucket expiry is rounded one tick above the requested
     * expiry; advance to the wheel-published next expiry exactly. */
    jiffies = cpu_base(0)->next_expiry;
    clear_events();
    run_timer_softirq();
    emit_full_state("expiry_same", 6);
    printf("expiry_same_end=1\n");
}

static void expiry_levels_matrix(void)
{
    static const unsigned long deltas[] = { 1, 20, 63, 100, 600, 5000, 40000, 300000 };
    reset_timer_system(0x2000);
    printf("expiry_levels_begin=1\n");
    for (unsigned int i = 0; i < 8; i++) {
        init_test_timer(i, jiffies + deltas[i], i == 7 ? TIMER_DEFERRABLE : 0);
        add_timer(&timers[i]);
    }
    emit_base_state(0, "expiry_pre");
    for (unsigned int round = 0; round < 8; round++) {
        /* Jump to the next event exactly; the wheel's next-expiry state makes
         * this controlled advancement deterministic without simulating empty ticks. */
        struct timer_base *base = cpu_base(0);
        unsigned long next = base->next_expiry;
        if (!base->timers_pending)
            break;
        jiffies = next;
        printf("expiry_round%u_jiffies=0x%lx\n", round, jiffies);
        checks++;
        clear_events();
        run_timer_softirq();
        dump_events("expiry_round");
    }
    emit_full_state("expiry_levels", 8);
    printf("expiry_levels_end=1\n");
}

/* Construct a multi-level collection by inserting at controlled base clocks.
 * This is deliberate harness clock control: each insertion is made through the
 * real implementation, while base->clk is advanced as a timer interrupt would
 * have advanced it before the insertion. */
static void expiry_cascade_matrix(void)
{
    reset_timer_system(1024);
    printf("expiry_cascade_begin=1\n");
    struct timer_base *base = cpu_base(0);

    /* Insert a spread of short and longer timers at successive controlled
     * clocks, then align their effective bucket expiry classes by direct
     * clock advancement.  The state remains a valid wheel because insertion
     * itself performs the upstream bucket calculation. */
    init_test_timer(0, 1024 + 20, 0);
    add_timer(&timers[0]);
    base->clk = 1040;
    base->next_expiry = 1040 + TIMER_NEXT_MAX_DELTA;
    init_test_timer(1, 1040 + 65, 0);
    add_timer(&timers[1]);
    base->clk = 1056;
    base->next_expiry = 1056 + TIMER_NEXT_MAX_DELTA;
    init_test_timer(2, 1056 + 520, 0);
    add_timer(&timers[2]);
    base->clk = 1064;
    base->next_expiry = 1064 + TIMER_NEXT_MAX_DELTA;
    init_test_timer(3, 1064 + 4200, 0);
    add_timer(&timers[3]);

    /* Expire in controlled steps through the first several distinct events. */
    for (unsigned int round = 0; round < 5; round++) {
        if (!base->timers_pending)
            break;
        jiffies = base->next_expiry;
        printf("cascade_round%u_jiffies=0x%lx_nextidxclk=0x%lx\n", round, jiffies, base->clk);
        checks++;
        clear_events();
        run_timer_softirq();
        dump_events("cascade_round");
        emit_base_state(0, "cascade_mid");
    }
    emit_full_state("expiry_cascade", 4);
    printf("expiry_cascade_end=1\n");
}

static void expiry_preempt_repair_matrix(void)
{
    reset_timer_system(7168);
    printf("expiry_preempt_begin=1\n");
    init_test_timer(0, jiffies + 1, 0);
    timers[0].function = leaky_test_callback;
    add_timer(&timers[0]);
    jiffies = cpu_base(0)->next_expiry;
    clear_events();
    run_timer_softirq();
    out_u64("expiry_preempt_count_after", pcpu_read64(0, PC_PREEMPT_COUNT));
    emit_full_state("expiry_preempt", 1);
    printf("expiry_preempt_end=1\n");
}

/* Running-callback synchronization is deliberately exercised with logical
 * CPU1 expiry and a CPU0 deleting thread.  Events are suppressed inside the
 * raced critical handoff because host thread interleaving is not itself an
 * oracle/Rust ordering input; return discrimination and final state are exact. */
static uint32_t running_cb_entered;
static uint32_t running_cb_release;
static uint32_t running_cb_done;
static uint32_t delete_started;
static int delete_sync_result;

static void blocking_test_callback(struct timer_list *timer)
{
    (void)timer;
    __atomic_store_n(&running_cb_entered, 1, __ATOMIC_RELEASE);
    while (__atomic_load_n(&running_cb_release, __ATOMIC_ACQUIRE) == 0) {
        __asm__ __volatile__("pause" ::: "memory");
    }
    __atomic_store_n(&running_cb_done, 1, __ATOMIC_RELEASE);
}

struct running_expiry_op {
    long gs_rc;
};

static void *running_expiry_trampoline(void *opaque)
{
    struct running_expiry_op *op = opaque;
    op->gs_rc = syscall(SYS_arch_prctl, ARCH_SET_GS, (unsigned long)PCPU_STRIDE);
    if (op->gs_rc == 0)
        run_timer_softirq();
    return NULL;
}

static void *cpu0_delete_thread(void *opaque)
{
    (void)opaque;
    __atomic_store_n(&delete_started, 1, __ATOMIC_RELEASE);
    delete_sync_result = harness_timer_delete_sync(&timers[0]);
    return NULL;
}

static void running_delete_sync_matrix(void)
{
    reset_timer_system(9216);
    printf("running_delete_begin=1\n");
    init_test_timer(0, jiffies + 1, 0);
    timers[0].function = blocking_test_callback;
    add_timer_on(&timers[0], 1);
    jiffies = cpu_base(1)->next_expiry;

    running_cb_entered = 0;
    running_cb_release = 0;
    running_cb_done = 0;
    delete_started = 0;
    delete_sync_result = -99;
    events_enabled = false;

    struct running_expiry_op expiry_op = { .gs_rc = -1 };
    pthread_t expiry_thread;
    int create_rc = pthread_create(&expiry_thread, NULL, running_expiry_trampoline, &expiry_op);
    harness_require(create_rc == 0, "running_expiry_create");
    uint64_t spins = 0;
    while (__atomic_load_n(&running_cb_entered, __ATOMIC_ACQUIRE) == 0 && ++spins < 100000000ULL)
        sched_yield();
    out_i64("running_callback_entered", __atomic_load_n(&running_cb_entered, __ATOMIC_ACQUIRE));
    out_i64("running_delete_try", harness_timer_delete_sync_try(&timers[0]));

    pthread_t delete_thread;
    create_rc = pthread_create(&delete_thread, NULL, cpu0_delete_thread, NULL);
    harness_require(create_rc == 0, "running_delete_create");
    spins = 0;
    while (__atomic_load_n(&delete_started, __ATOMIC_ACQUIRE) == 0 && ++spins < 100000000ULL)
        sched_yield();
    /* Give the deleter a bounded opportunity to enter the upstream running
     * wait loop before allowing the callback to return. */
    for (unsigned int i = 0; i < 200; i++)
        sched_yield();
    __atomic_store_n(&running_cb_release, 1, __ATOMIC_RELEASE);
    pthread_join(expiry_thread, NULL);
    pthread_join(delete_thread, NULL);
    out_i64("running_expiry_gs", expiry_op.gs_rc);
    out_i64("running_callback_done", __atomic_load_n(&running_cb_done, __ATOMIC_ACQUIRE));
    out_i64("running_delete_sync_rc", delete_sync_result);
    clear_events();
    events_enabled = true;
    emit_full_state("running_delete", 1);
    printf("running_delete_end=1\n");
}

/* ---- matrix 5: hotplug migration ---------------------------------------- */

static void hotplug_matrix(void)
{
    reset_timer_system(2048);
    printf("hotplug_begin=1\n");
    for (unsigned int i = 0; i < 6; i++) {
        init_test_timer(i, jiffies + 10 + i * 20, 0);
        add_timer_on(&timers[i], 1);
    }
    init_test_timer(6, jiffies + 15, 0);
    add_timer_on(&timers[6], 0);
    emit_full_state("hotplug_pre", 7);
    out_i64("hotplug_prepare0", timers_prepare_cpu(0));
    out_i64("hotplug_dead1", timers_dead_cpu(1));
    emit_full_state("hotplug_post", 7);
    printf("hotplug_end=1\n");
}


/* ---- matrix 5b: deterministic logical-CPU1 execution -------------------- */

typedef void (*cpu1_op_fn)(void *);

struct cpu1_op {
    cpu1_op_fn fn;
    void *arg;
    long gs_rc;
};

static void *cpu1_trampoline(void *opaque)
{
    struct cpu1_op *op = opaque;
    op->gs_rc = syscall(SYS_arch_prctl, ARCH_SET_GS, (unsigned long)PCPU_STRIDE);
    if (op->gs_rc == 0)
        op->fn(op->arg);
    return NULL;
}

static long run_on_cpu1(cpu1_op_fn fn, void *arg)
{
    struct cpu1_op op = { .fn = fn, .arg = arg, .gs_rc = -1 };
    pthread_t thread;
    int create_rc = pthread_create(&thread, NULL, cpu1_trampoline, &op);
    harness_require(create_rc == 0, "cpu1_create");
    if (create_rc)
        return -1;
    pthread_join(thread, NULL);
    return op.gs_rc;
}

static void cpu1_init_and_arm(void *opaque)
{
    int *rcs = opaque;
    init_test_timer(0, jiffies + 1, 0);
    add_timer(&timers[0]);
    init_test_timer(1, jiffies + 20, TIMER_PINNED | TIMER_IRQSAFE);
    add_timer(&timers[1]);
    rcs[0] = timers[0].entry.pprev != NULL;
    rcs[1] = timers[1].entry.pprev != NULL;
}

static void cpu1_run_softirq(void *opaque)
{
    (void)opaque;
    run_timer_softirq();
}

struct cpu1_mod_result {
    int mod0;
    int reduce1;
    int dead0;
};

static void cpu1_mod_migration(void *opaque)
{
    struct cpu1_mod_result *r = opaque;
    r->mod0 = mod_timer(&timers[0], jiffies + 130);
    r->reduce1 = timer_reduce(&timers[1], jiffies + 90);
}

static void cpu1_dead0(void *opaque)
{
    struct cpu1_mod_result *r = opaque;
    r->dead0 = timers_dead_cpu(0);
}

static void smp_cpu1_matrix(void)
{
    reset_timer_system(5000);
    printf("smp_cpu1_begin=1\n");
    int rcs[2] = { -1, -1 };
    out_i64("smp_cpu1_gs_init", run_on_cpu1(cpu1_init_and_arm, rcs));
    out_i64("smp_cpu1_init_pend0", rcs[0]);
    out_i64("smp_cpu1_init_pend1", rcs[1]);
    emit_full_state("smp_cpu1_pre", 2);

    jiffies = cpu_base(1)->next_expiry;
    clear_events();
    out_i64("smp_cpu1_gs_softirq", run_on_cpu1(cpu1_run_softirq, NULL));
    dump_events("smp_cpu1_expiry");
    emit_full_state("smp_cpu1_post", 2);

    /* Cross-CPU modification: both timers start on CPU0, then logical CPU1
     * mod/reduce operations must use upstream's migration protocol. */
    reset_timer_system(6000);
    init_test_timer(0, jiffies + 100, 0);
    init_test_timer(1, jiffies + 120, 0);
    add_timer(&timers[0]);
    add_timer(&timers[1]);
    struct cpu1_mod_result mr = { -1, -1, -1 };
    out_i64("smp_migrate_gs_mod", run_on_cpu1(cpu1_mod_migration, &mr));
    out_i64("smp_migrate_mod0", mr.mod0);
    out_i64("smp_migrate_reduce1", mr.reduce1);
    emit_full_state("smp_migrate_post", 2);

    out_i64("smp_migrate_gs_dead0", run_on_cpu1(cpu1_dead0, &mr));
    out_i64("smp_migrate_dead0", mr.dead0);
    emit_full_state("smp_migrate_dead", 2);
    printf("smp_cpu1_end=1\n");
}

/* ---- matrix 6: process-tick composition ---------------------------------- */

static void process_tick_matrix(void)
{
    reset_timer_system(3000);
    printf("process_tick_begin=1\n");
    init_test_timer(0, jiffies + 1, 0);
    add_timer(&timers[0]);
    jiffies += 1;
    clear_events();
    update_process_times(1);
    dump_events("process_tick_due");

    jiffies += 1;
    force_irqthreads_key = 1;
    clear_events();
    update_process_times(0);
    dump_events("process_tick_forced");

    force_irqthreads_key = 0;
    /* Set hardirq bit 24 in CPU0's preempt count to enable irq_work_tick. */
    pcpu_write64(0, PC_PREEMPT_COUNT, PREEMPT_ENABLED | (1UL << 24));
    clear_events();
    update_process_times(2);
    dump_events("process_tick_hardirq");
    reset_preempt();
    printf("process_tick_end=1\n");
}

/* ---- driver -------------------------------------------------------------- */

static void validate_layout(void)
{
    ptrdiff_t delta = timer_cpu1_padding - timer_bases;
    printf("layout_delta=0x%lx\n", (unsigned long)delta);
    harness_require(delta == (ptrdiff_t)TB_SIZE, "percpu_contiguous");
    harness_require((uintptr_t)timer_bases % 64 == 0, "base_align");
    harness_require((uintptr_t)timer_cpu1_padding % 64 == 0, "pad_align");
}

int main(void)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    init_cpu_environment();
    validate_layout();

    wheel_arithmetic_matrix();
    rounding_matrix();
    enqueue_matrix();
    state_api_matrix();
    pseudo_random_state_matrix();
    expiry_same_tick_matrix();
    expiry_levels_matrix();
    expiry_cascade_matrix();
    expiry_preempt_repair_matrix();
    running_delete_sync_matrix();
    hotplug_matrix();
    smp_cpu1_matrix();
    process_tick_matrix();

    printf("TIMER_DIFFERENTIAL_CHECKS=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)harness_failures);
    return harness_failures ? 1 : 0;
}
