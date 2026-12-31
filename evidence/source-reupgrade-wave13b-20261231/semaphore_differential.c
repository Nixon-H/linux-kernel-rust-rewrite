// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential/state-machine harness for kernel/locking/semaphore.
 * It executes the exact machine code in the renamed GCC oracle object and in
 * the genuine Rust object against a harness-controlled scheduler, wake-q,
 * list-validation, current-task, and spinlock environment.  Userspace %gs
 * base is zero, so the objects' `%gs:const_current_task` reads resolve onto
 * the harness variable of that exact name.  Validation-only tooling; neither
 * the harness nor the renamed object copies participates in the kernel build.
 */
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define TASK_BYTES 0x700UL
#define TASK_STATE_OFF 0x18UL
#define TASK_FLAGS_OFF 0x2cUL
#define TASK_SIGSET_OFF 0x608UL
#define THREAD_FLAGS_OFF 0x0UL
#define TIF_SIGPENDING_BIT (1UL << 1)
#define TIF_NOTIFY_BIT (1UL << 2)
#define PF_NO_NOTIFY_SIGNAL 0x00800000U
#define SIGKILL_BIT (1UL << (9 - 1))
#define MAX_SCHEDULE_TIMEOUT_C LONG_MAX
#define EINTR_C 4
#define ETIME_C 62
#define LIST_POISON1_C 0xdead000000000100UL
#define LIST_POISON2_C 0xdead000000000122UL
#define MAX_EVENTS 30000
#define MAX_VALUES 30000

#include <limits.h>

struct list_head {
    struct list_head *next;
    struct list_head *prev;
};

struct semaphore {
    uint32_t lock;
    uint32_t count;
    void *first_waiter;
};

struct semaphore_waiter {
    struct list_head list;
    void *task;
    bool up;
};

struct wake_q_head {
    void *first;
    void **lastp;
};

_Static_assert(sizeof(struct semaphore) == 16, "semaphore size");
_Static_assert(__builtin_offsetof(struct semaphore, count) == 4, "count offset");
_Static_assert(__builtin_offsetof(struct semaphore, first_waiter) == 8, "first_waiter offset");
_Static_assert(sizeof(struct semaphore_waiter) == 32, "waiter size");
_Static_assert(__builtin_offsetof(struct semaphore_waiter, task) == 16, "waiter task offset");
_Static_assert(__builtin_offsetof(struct semaphore_waiter, up) == 24, "waiter up offset");
_Static_assert(sizeof(struct wake_q_head) == 16, "wake_q size");

/* ---- harness-controlled execution environment ------------------------- */

static unsigned char task_a[TASK_BYTES] __attribute__((aligned(64)));
static unsigned char task_b[TASK_BYTES] __attribute__((aligned(64)));
static unsigned char task_c[TASK_BYTES] __attribute__((aligned(64)));

/* The objects read the contents of this percpu variable through %gs.  With
 * user %gs base zero the variable itself is the target. */
void *const_current_task = task_a;

enum event_code {
    EV_LOCK_SAVE = 1,
    EV_UNLOCK_SAVE = 2,
    EV_LOCK_IRQ = 3,
    EV_UNLOCK_IRQ = 4,
    EV_SCHED_ENTER = 5,
    EV_SCHED_RETURN = 6,
    EV_WAKE_ADD = 7,
    EV_WAKE_UP = 8,
    EV_LIST_ADD_VALID = 9,
    EV_LIST_DEL_VALID = 10,
};

struct event {
    uint16_t code;
    uint64_t a;
    uint64_t b;
};

static struct event events[MAX_EVENTS];
static uint32_t event_count;
static uint32_t event_overflow;
static bool events_enabled = true;
static uint64_t values[MAX_VALUES];
static uint32_t value_count;
static uint64_t checks;
static uint64_t failures;

static void record_event(uint16_t code, uint64_t a, uint64_t b)
{
    if (!events_enabled)
        return;
    uint32_t n = __atomic_add_fetch(&event_count, 1, __ATOMIC_RELAXED) - 1;
    if (n < MAX_EVENTS) {
        events[n].code = code;
        events[n].a = a;
        events[n].b = b;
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
        if (failures < 100)
            fprintf(stderr, "FAIL %s: oracle=0x%llx rust=0x%llx\n", what,
                    (unsigned long long)oracle, (unsigned long long)rust);
        failures++;
    }
}

static void require_true(bool condition, const char *what)
{
    checks++;
    if (!condition) {
        if (failures < 100)
            fprintf(stderr, "HARNESS/SPEC FAIL %s\n", what);
        failures++;
    }
}

static int task_id(const void *task)
{
    if (task == task_a)
        return 1;
    if (task == task_b)
        return 2;
    if (task == task_c)
        return 3;
    return 0;
}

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
    record_event(EV_LOCK_SAVE, 0, 0);
    raw_lock_impl(lock);
    return 0x202UL;
}

void _raw_spin_unlock_irqrestore(void *lock, unsigned long flags)
{
    record_event(EV_UNLOCK_SAVE, flags == 0x202UL, 0);
    raw_unlock_impl(lock);
}

void _raw_spin_lock_irq(void *lock)
{
    record_event(EV_LOCK_IRQ, 0, 0);
    raw_lock_impl(lock);
}

void _raw_spin_unlock_irq(void *lock)
{
    record_event(EV_UNLOCK_IRQ, 0, 0);
    raw_unlock_impl(lock);
}

bool __list_add_valid_or_report(struct list_head *new, struct list_head *prev,
                                struct list_head *next)
{
    bool ok = new != NULL && prev != NULL && next != NULL &&
              next->prev == prev && prev->next == next &&
              new != prev && new != next;
    record_event(EV_LIST_ADD_VALID, ok, 0);
    return ok;
}

bool __list_del_entry_valid_or_report(struct list_head *entry)
{
    bool ok = false;
    if (entry != NULL) {
        struct list_head *prev = entry->prev;
        struct list_head *next = entry->next;
        ok = prev != NULL && next != NULL &&
             (uintptr_t)prev != LIST_POISON2_C &&
             (uintptr_t)next != LIST_POISON1_C &&
             prev->next == entry && next->prev == entry;
    }
    record_event(EV_LIST_DEL_VALID, ok, 0);
    return ok;
}

#define MAX_WAKE_SEQUENCE 32
static int wake_sequence[MAX_WAKE_SEQUENCE];
static uint32_t wake_sequence_len;
static void *last_wake_task;

void wake_q_add(struct wake_q_head *head, void *task)
{
    int id = task_id(task);
    record_event(EV_WAKE_ADD, (uint64_t)id, 0);
    last_wake_task = task;
    if (wake_sequence_len < MAX_WAKE_SEQUENCE)
        wake_sequence[wake_sequence_len++] = id;
    /* The semaphore algorithm adds at most one task to each stack-local wake
     * queue.  A non-WAKE_Q_TAIL first pointer is sufficient for the exact
     * wake_q_empty() decision made by the machine code under test. */
    head->first = task == NULL ? (void *)2 : task;
    head->lastp = &head->first;
}

void wake_up_q(struct wake_q_head *head)
{
    (void)head;
    record_event(EV_WAKE_UP, (uint64_t)task_id(last_wake_task), 0);
}

/* ---- controlled scheduler --------------------------------------------- */

enum schedule_action {
    SCHED_ACTION_NONE = 0,
    SCHED_ACTION_WAKE_ONCE = 1,
    SCHED_ACTION_WAKE_TWICE = 2,
    SCHED_ACTION_WAKE_AND_SIGNAL = 3,
    SCHED_ACTION_CORRUPT_DELETE = 4,
};

struct implementation {
    const char *name;
    void (*down)(void *sem);
    int (*down_interruptible)(void *sem);
    int (*down_killable)(void *sem);
    int (*down_trylock)(void *sem);
    int (*down_timeout)(void *sem, long timeout);
    void (*up)(void *sem);
    unsigned long (*sem_last_holder)(void *sem);
};

static const struct implementation *active_impl;
static enum schedule_action sched_action;
static void *sched_sem;
static long sched_return;
static bool sched_blocking;
static long sched_blocking_return = MAX_SCHEDULE_TIMEOUT_C;

static pthread_mutex_t sleep_mutex = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t sleep_cond = PTHREAD_COND_INITIALIZER;
static uint32_t sleeper_count;
static uint32_t sleep_generation;

static struct list_head corrupt_a;
static struct list_head corrupt_b;

static void signal_task_sigpending(void)
{
    unsigned long *tif = (unsigned long *)(task_a + THREAD_FLAGS_OFF);
    *tif |= TIF_SIGPENDING_BIT;
}

long schedule_timeout(long timeout)
{
    record_event(EV_SCHED_ENTER, (uint64_t)timeout, 0);

    if (sched_blocking) {
        uint32_t start_generation;
        pthread_mutex_lock(&sleep_mutex);
        start_generation = sleep_generation;
        sleeper_count++;
        while (sleep_generation == start_generation)
            pthread_cond_wait(&sleep_cond, &sleep_mutex);
        sleeper_count--;
        pthread_mutex_unlock(&sleep_mutex);
        record_event(EV_SCHED_RETURN, (uint64_t)sched_blocking_return, 0);
        return sched_blocking_return;
    }

    switch (sched_action) {
    case SCHED_ACTION_WAKE_ONCE:
        sched_action = SCHED_ACTION_NONE;
        active_impl->up(sched_sem);
        break;
    case SCHED_ACTION_WAKE_TWICE:
        sched_action = SCHED_ACTION_NONE;
        active_impl->up(sched_sem);
        active_impl->up(sched_sem);
        break;
    case SCHED_ACTION_WAKE_AND_SIGNAL:
        sched_action = SCHED_ACTION_NONE;
        signal_task_sigpending();
        active_impl->up(sched_sem);
        break;
    case SCHED_ACTION_CORRUPT_DELETE: {
        struct semaphore *sem = sched_sem;
        struct semaphore_waiter *waiter = sem->first_waiter;
        sched_action = SCHED_ACTION_NONE;
        corrupt_a.next = &corrupt_b;
        corrupt_a.prev = &corrupt_b;
        corrupt_b.next = &corrupt_a;
        corrupt_b.prev = &corrupt_a;
        waiter->list.next = &corrupt_a;
        waiter->list.prev = &corrupt_b;
        break;
    }
    case SCHED_ACTION_NONE:
        break;
    }

    record_event(EV_SCHED_RETURN, (uint64_t)sched_return, 0);
    return sched_return;
}

/* ---- implementation entry points -------------------------------------- */

extern void oracle_down(void *sem);
extern int oracle_down_interruptible(void *sem);
extern int oracle_down_killable(void *sem);
extern int oracle_down_trylock(void *sem);
extern int oracle_down_timeout(void *sem, long timeout);
extern void oracle_up(void *sem);
extern unsigned long oracle_sem_last_holder(void *sem);

extern void down(void *sem);
extern int down_interruptible(void *sem);
extern int down_killable(void *sem);
extern int down_trylock(void *sem);
extern int down_timeout(void *sem, long timeout);
extern void up(void *sem);
extern unsigned long sem_last_holder(void *sem);

static const struct implementation implementations[] = {
    {
        "oracle", oracle_down, oracle_down_interruptible, oracle_down_killable,
        oracle_down_trylock, oracle_down_timeout, oracle_up, oracle_sem_last_holder,
    },
    {
        "rust", down, down_interruptible, down_killable,
        down_trylock, down_timeout, up, sem_last_holder,
    },
};

/* ---- comparison infrastructure ----------------------------------------- */

struct result {
    uint64_t values[MAX_VALUES];
    uint32_t nvalues;
    struct event events[MAX_EVENTS];
    uint32_t nevents;
    uint32_t overflow;
    int wake_sequence[MAX_WAKE_SEQUENCE];
    uint32_t nwake;
};

static void capture_result(struct result *r)
{
    uint32_t n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;
    memcpy(r->values, values, value_count * sizeof(values[0]));
    r->nvalues = value_count;
    memcpy(r->events, events, n * sizeof(events[0]));
    r->nevents = n;
    r->overflow = event_overflow;
    memcpy(r->wake_sequence, wake_sequence,
           wake_sequence_len * sizeof(wake_sequence[0]));
    r->nwake = wake_sequence_len;
}

static void compare_results(const struct result *o, const struct result *r,
                            const char *name, bool compare_event_order)
{
    check_u64(o->nvalues, r->nvalues, name);
    uint32_t n = o->nvalues < r->nvalues ? o->nvalues : r->nvalues;
    for (uint32_t i = 0; i < n; i++)
        check_u64(o->values[i], r->values[i], name);

    check_u64(o->nwake, r->nwake, "wake sequence length");
    n = o->nwake < r->nwake ? o->nwake : r->nwake;
    for (uint32_t i = 0; i < n; i++)
        check_u64((uint64_t)o->wake_sequence[i], (uint64_t)r->wake_sequence[i],
                  "wake sequence task");

    if (!compare_event_order)
        return;
    check_u64(o->nevents, r->nevents, "event count");
    check_u64(o->overflow, r->overflow, "event overflow");
    n = o->nevents < r->nevents ? o->nevents : r->nevents;
    for (uint32_t i = 0; i < n; i++) {
        check_u64(o->events[i].code, r->events[i].code, "event code");
        if (o->events[i].code == r->events[i].code) {
            check_u64(o->events[i].a, r->events[i].a, "event payload a");
            check_u64(o->events[i].b, r->events[i].b, "event payload b");
        }
    }
}

static void clear_task(unsigned char *task)
{
    memset(task, 0, TASK_BYTES);
}

static void reset_env(void)
{
    memset(events, 0, sizeof(events));
    event_count = 0;
    event_overflow = 0;
    events_enabled = true;
    memset(values, 0, sizeof(values));
    value_count = 0;
    memset(wake_sequence, 0, sizeof(wake_sequence));
    wake_sequence_len = 0;
    last_wake_task = NULL;
    clear_task(task_a);
    clear_task(task_b);
    clear_task(task_c);
    const_current_task = task_a;
    sched_action = SCHED_ACTION_NONE;
    sched_sem = NULL;
    sched_return = 0;
    sched_blocking = false;
    sched_blocking_return = MAX_SCHEDULE_TIMEOUT_C;
    memset(&corrupt_a, 0, sizeof(corrupt_a));
    memset(&corrupt_b, 0, sizeof(corrupt_b));
    pthread_mutex_lock(&sleep_mutex);
    sleeper_count = 0;
    sleep_generation++;
    pthread_cond_broadcast(&sleep_cond);
    pthread_mutex_unlock(&sleep_mutex);
}

static void sem_init(struct semaphore *sem, uint32_t count)
{
    sem->lock = 0;
    sem->count = count;
    sem->first_waiter = NULL;
}

static void prepare_single_waiter(struct semaphore *sem)
{
    sem_init(sem, 0);
    sched_sem = sem;
    sched_return = 0;
    sched_action = SCHED_ACTION_NONE;
    clear_task(task_a);
    const_current_task = task_a;
}

static int call_down_kind(const struct implementation *impl, int kind,
                          void *sem, long timeout)
{
    switch (kind) {
    case 0:
        impl->down(sem);
        return 0;
    case 1:
        return impl->down_interruptible(sem);
    case 2:
        return impl->down_killable(sem);
    default:
        return impl->down_timeout(sem, timeout);
    }
}

/* ---- deterministic state-machine scenarios ----------------------------- */

static void scenario_fast_matrix(const struct implementation *impl)
{
    static const uint32_t positive_counts[] = {
        1, 2, 7, 0x7fffffffU, 0x80000000U, 0xffffffffU,
    };
    static const uint32_t try_counts[] = {
        0, 1, 2, 7, 0x7fffffffU, 0x80000000U, 0xffffffffU,
    };
    struct semaphore sem;

    active_impl = impl;
    for (size_t i = 0; i < sizeof(positive_counts) / sizeof(positive_counts[0]); i++) {
        uint32_t c = positive_counts[i];

        sem_init(&sem, c);
        impl->down(&sem);
        putv(sem.count);
        putv(sem.first_waiter != NULL);
        putv(sem.lock);

        sem_init(&sem, c);
        putv((uint32_t)impl->down_interruptible(&sem));
        putv(sem.count);

        sem_init(&sem, c);
        putv((uint32_t)impl->down_killable(&sem));
        putv(sem.count);

        sem_init(&sem, c);
        putv((uint32_t)impl->down_timeout(&sem, -77));
        putv(sem.count);

        sem_init(&sem, c);
        putv((uint32_t)impl->down_timeout(&sem, 0));
        putv(sem.count);

        sem_init(&sem, c);
        putv((uint32_t)impl->down_timeout(&sem, MAX_SCHEDULE_TIMEOUT_C));
        putv(sem.count);
    }

    for (size_t i = 0; i < sizeof(try_counts) / sizeof(try_counts[0]); i++) {
        uint32_t c = try_counts[i];
        sem_init(&sem, c);
        putv((uint32_t)impl->down_trylock(&sem));
        putv(sem.count);
        putv(sem.first_waiter != NULL);
    }

    for (size_t i = 0; i < sizeof(try_counts) / sizeof(try_counts[0]); i++) {
        uint32_t c = try_counts[i];
        sem_init(&sem, c);
        impl->up(&sem);
        putv(sem.count);
        putv(sem.first_waiter != NULL);
    }

    sem_init(&sem, 0);
    putv(impl->sem_last_holder(&sem));
}

static void scenario_timeout_edges(const struct implementation *impl)
{
    static const long immediate_timeouts[] = { -5, -1, 0 };
    static const long positive_timeouts[] = { 1, 2, 17, MAX_SCHEDULE_TIMEOUT_C };
    struct semaphore sem;

    active_impl = impl;
    for (size_t i = 0; i < sizeof(immediate_timeouts) / sizeof(immediate_timeouts[0]); i++) {
        prepare_single_waiter(&sem);
        putv((uint32_t)impl->down_timeout(&sem, immediate_timeouts[i]));
        putv(sem.count);
        putv(sem.first_waiter != NULL);
    }

    for (size_t i = 0; i < sizeof(positive_timeouts) / sizeof(positive_timeouts[0]); i++) {
        prepare_single_waiter(&sem);
        sched_return = 0;
        putv((uint32_t)impl->down_timeout(&sem, positive_timeouts[i]));
        putv(sem.count);
        putv(sem.first_waiter != NULL);
    }
}

static void scenario_wake_controlled(const struct implementation *impl)
{
    static const long returns[] = { 0, 1, 7, MAX_SCHEDULE_TIMEOUT_C };
    struct semaphore sem;

    active_impl = impl;
    for (int kind = 0; kind < 4; kind++) {
        for (size_t i = 0; i < sizeof(returns) / sizeof(returns[0]); i++) {
            prepare_single_waiter(&sem);
            sched_action = SCHED_ACTION_WAKE_ONCE;
            sched_return = returns[i];
            putv((uint32_t)call_down_kind(impl, kind, &sem, 19));
            putv(sem.count);
            putv(sem.first_waiter != NULL);
        }
    }

    /* A second up() after dequeuing the single sleeper increments count; the
     * already-marked waiter still succeeds when it reacquires the lock. */
    prepare_single_waiter(&sem);
    sched_action = SCHED_ACTION_WAKE_TWICE;
    sched_return = 0;
    putv((uint32_t)impl->down_timeout(&sem, 3));
    putv(sem.count);
    putv(sem.first_waiter != NULL);

    /* Wakeup wins over a signal that arrives while the task is in the
     * schedule_timeout window: waiter.up is tested before looping back to the
     * signal predicate. */
    prepare_single_waiter(&sem);
    sched_action = SCHED_ACTION_WAKE_AND_SIGNAL;
    sched_return = 1;
    putv((uint32_t)impl->down_interruptible(&sem));
    putv(sem.count);
    putv(sem.first_waiter != NULL);
}

struct signal_case {
    unsigned long tif_bits;
    uint32_t task_flags;
    unsigned long sigword;
    const char *name;
};

static void scenario_signal_matrix(const struct implementation *impl)
{
    static const struct signal_case cases[] = {
        { 0, 0, 0, "none" },
        { TIF_SIGPENDING_BIT, 0, 0, "sig-nonfatal" },
        { TIF_SIGPENDING_BIT, 0, SIGKILL_BIT, "sig-fatal" },
        { TIF_NOTIFY_BIT, 0, 0, "notify" },
        { TIF_NOTIFY_BIT, PF_NO_NOTIFY_SIGNAL, 0, "notify-suppressed" },
        { TIF_NOTIFY_BIT | TIF_SIGPENDING_BIT, PF_NO_NOTIFY_SIGNAL, 0, "notify-suppressed-sig" },
        { TIF_NOTIFY_BIT | TIF_SIGPENDING_BIT, PF_NO_NOTIFY_SIGNAL, SIGKILL_BIT, "notify-suppressed-fatal" },
        { TIF_NOTIFY_BIT, PF_NO_NOTIFY_SIGNAL, SIGKILL_BIT, "fatal-without-pending" },
    };
    struct semaphore sem;

    active_impl = impl;
    (void)cases[0].name;
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        for (int kind = 0; kind < 4; kind++) {
            prepare_single_waiter(&sem);
            *(unsigned long *)(task_a + THREAD_FLAGS_OFF) = cases[i].tif_bits;
            *(uint32_t *)(task_a + TASK_FLAGS_OFF) = cases[i].task_flags;
            *(unsigned long *)(task_a + TASK_SIGSET_OFF) = cases[i].sigword;
            sched_return = 0;
            putv((uint32_t)call_down_kind(impl, kind, &sem, 11));
            putv(sem.count);
            putv(sem.first_waiter != NULL);
        }
    }
}

static void scenario_corrupt_delete(const struct implementation *impl)
{
    struct semaphore sem;

    active_impl = impl;
    prepare_single_waiter(&sem);
    sched_action = SCHED_ACTION_CORRUPT_DELETE;
    sched_return = 0;
    putv((uint32_t)impl->down_timeout(&sem, 5));
    putv(sem.count);
    /* The corruption probe deliberately leaves first_waiter pointing into the
     * harness fake chain.  Canonicalize only whether it is null. */
    putv(sem.first_waiter != NULL);
}

/* ---- controlled FIFO waiters ------------------------------------------- */

struct fifo_ctx {
    const struct implementation *impl;
    struct semaphore *sem;
    int index;
    volatile int done;
};

static void *fifo_thread_main(void *arg)
{
    struct fifo_ctx *ctx = arg;
    ctx->impl->down(ctx->sem);
    __atomic_store_n(&ctx->done, 1, __ATOMIC_RELEASE);
    return NULL;
}

static bool wait_sleeper_count(uint32_t target, int milliseconds)
{
    struct timespec ts = { 0, 1000000 };
    for (int i = 0; i < milliseconds; i++) {
        uint32_t n;
        pthread_mutex_lock(&sleep_mutex);
        n = sleeper_count;
        pthread_mutex_unlock(&sleep_mutex);
        if (n == target)
            return true;
        nanosleep(&ts, NULL);
    }
    return false;
}

static void release_sleepers(void)
{
    pthread_mutex_lock(&sleep_mutex);
    sleep_generation++;
    pthread_cond_broadcast(&sleep_cond);
    pthread_mutex_unlock(&sleep_mutex);
}

static int wait_new_fifo_done(struct fifo_ctx *ctx, int already_done, int milliseconds)
{
    struct timespec ts = { 0, 1000000 };
    for (int i = 0; i < milliseconds; i++) {
        for (int n = 0; n < 3; n++) {
            if ((already_done & (1 << n)) == 0 && __atomic_load_n(&ctx[n].done, __ATOMIC_ACQUIRE))
                return n;
        }
        nanosleep(&ts, NULL);
    }
    return -1;
}

static void scenario_fifo_waiters(const struct implementation *impl)
{
    struct semaphore sem;
    struct fifo_ctx ctx[3];
    pthread_t threads[3];
    unsigned char *tasks[3] = { task_a, task_b, task_c };
    int done_mask = 0;
    bool started[3] = { false, false, false };
    int finish_order[3] = { 0, 0, 0 };

    active_impl = impl;
    sem_init(&sem, 0);
    events_enabled = false;
    sched_blocking = true;
    sched_blocking_return = MAX_SCHEDULE_TIMEOUT_C;

    for (int i = 0; i < 3; i++) {
        clear_task(tasks[i]);
        const_current_task = tasks[i];
        ctx[i].impl = impl;
        ctx[i].sem = &sem;
        ctx[i].index = i;
        ctx[i].done = 0;
        int rc = pthread_create(&threads[i], NULL, fifo_thread_main, &ctx[i]);
        require_true(rc == 0, "fifo pthread_create");
        started[i] = rc == 0;
        require_true(wait_sleeper_count((uint32_t)i + 1, 2000), "fifo sleeper enqueue");
    }

    /* Each up() must remove and publish the oldest waiter.  Releasing the
     * scheduler gate wakes every thread transiently; non-marked waiters loop
     * and sleep again, while exactly the FIFO-marked thread can exit. */
    for (int round = 0; round < 3; round++) {
        impl->up(&sem);
        release_sleepers();
        int finished = wait_new_fifo_done(ctx, done_mask, 2000);
        finish_order[round] = finished + 1;
        putv((uint64_t)(finished + 1));
        if (finished >= 0)
            done_mask |= 1 << finished;
        require_true(wait_sleeper_count(round == 2 ? 0 : (uint32_t)(2 - round), 2000),
                     "fifo re-sleep quiescence");
    }

    release_sleepers();
    for (int i = 0; i < 3; i++) {
        if (!started[i])
            continue;
        struct timespec deadline;
        clock_gettime(CLOCK_REALTIME, &deadline);
        deadline.tv_sec += 1;
        int rc = pthread_timedjoin_np(threads[i], NULL, &deadline);
        if (rc != 0) {
            release_sleepers();
            clock_gettime(CLOCK_REALTIME, &deadline);
            deadline.tv_sec += 1;
            rc = pthread_timedjoin_np(threads[i], NULL, &deadline);
        }
        putv(rc == 0);
    }
    putv(sem.count);
    putv(sem.first_waiter != NULL);
    fprintf(stderr,
            "%s fifo probe: wake-order=%d,%d,%d wake-q-order=%d,%d,%d final-count=%u\n",
            impl->name, finish_order[0], finish_order[1], finish_order[2],
            wake_sequence_len > 0 ? wake_sequence[0] : 0,
            wake_sequence_len > 1 ? wake_sequence[1] : 0,
            wake_sequence_len > 2 ? wake_sequence[2] : 0,
            sem.count);
    sched_blocking = false;
}

/* ---- true pthread trylock/up concurrency -------------------------------- */

struct race_ctx {
    const struct implementation *impl;
    struct semaphore *sem;
    volatile uint32_t *successes;
};

static void *race_consumer_main(void *arg)
{
    struct race_ctx *ctx = arg;
    for (;;) {
        uint32_t got = __atomic_load_n(ctx->successes, __ATOMIC_RELAXED);
        if (got >= 2000)
            break;
        if (ctx->impl->down_trylock(ctx->sem) == 0) {
            __atomic_add_fetch(ctx->successes, 1, __ATOMIC_RELAXED);
            /* Deliberately do not up(): this consumes one produced token so
             * final count conservation is exact. */
        } else if ((got & 0x1f) == 0) {
            sched_yield();
        }
    }
    return NULL;
}

static void *race_producer_main(void *arg)
{
    struct race_ctx *ctx = arg;
    for (int i = 0; i < 2000; i++)
        ctx->impl->up(ctx->sem);
    return NULL;
}

static void scenario_trylock_race(const struct implementation *impl)
{
    struct semaphore sem;
    pthread_t consumers[4];
    pthread_t producer;
    volatile uint32_t successes = 0;
    struct race_ctx ctx = { impl, &sem, &successes };

    active_impl = impl;
    sem_init(&sem, 0);
    events_enabled = false;
    for (int i = 0; i < 4; i++)
        require_true(pthread_create(&consumers[i], NULL, race_consumer_main, &ctx) == 0,
                     "race consumer create");
    require_true(pthread_create(&producer, NULL, race_producer_main, &ctx) == 0,
                 "race producer create");
    require_true(pthread_join(producer, NULL) == 0, "race producer join");
    for (int i = 0; i < 4; i++)
        require_true(pthread_join(consumers[i], NULL) == 0, "race consumer join");
    putv(successes);
    putv(sem.count);
    putv(sem.first_waiter != NULL);
    putv(sem.lock);
    fprintf(stderr, "%s trylock race probe: successes=%u final-count=%u\n",
            impl->name, successes, sem.count);
}

typedef void (*scenario_fn)(const struct implementation *impl);

static void run_differential_scenario(const char *name, scenario_fn fn,
                                      bool compare_event_order)
{
    struct result oracle_result;
    struct result rust_result;

    reset_env();
    active_impl = &implementations[0];
    fn(&implementations[0]);
    capture_result(&oracle_result);

    reset_env();
    active_impl = &implementations[1];
    fn(&implementations[1]);
    capture_result(&rust_result);

    compare_results(&oracle_result, &rust_result, name, compare_event_order);
    printf("%s complete\n", name);
}

int main(void)
{
    run_differential_scenario("fast-matrix", scenario_fast_matrix, true);
    run_differential_scenario("timeout-edges", scenario_timeout_edges, true);
    run_differential_scenario("wake-controlled", scenario_wake_controlled, true);
    run_differential_scenario("signal-matrix", scenario_signal_matrix, true);
    run_differential_scenario("corrupt-delete", scenario_corrupt_delete, true);
    run_differential_scenario("fifo-waiters", scenario_fifo_waiters, false);
    run_differential_scenario("trylock-race", scenario_trylock_race, false);

    printf("semaphore differential: checks=%llu failures=%llu\n",
           (unsigned long long)checks, (unsigned long long)failures);
    if (failures) {
        fprintf(stderr, "FAILURES %llu\n", (unsigned long long)failures);
        return 1;
    }
    return 0;
}
