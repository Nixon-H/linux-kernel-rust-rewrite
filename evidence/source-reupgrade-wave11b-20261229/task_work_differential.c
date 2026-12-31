// SPDX-License-Identifier: GPL-2.0-only
/* Host-only differential harness for kernel/task_work.  It executes the exact
 * machine code in the renamed GCC oracle object and in the genuine Rust object
 * against a harness-controlled fake task_struct whose layout matches the
 * oracle-validated byte offsets: embedded thread_info.flags qword at +0,
 * __state at +0x18, flags dword at +0x2c, task_works at +0x628, pi_lock at
 * +0x644.  %gs base is zero in userspace, so the objects' %gs-relative percpu
 * accesses resolve onto the harness's ordinary extern variables exactly like
 * the zero-based kernel percpu composition with this_cpu_off == 0.
 * Validation-only tooling; not part of the kernel build.
 */
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define TIF_NOTIFY_RESUME_BIT 0
#define TIF_NOTIFY_SIGNAL_BIT 2
#define PF_EXITING_MASK 0x4u
#define TASK_INTERRUPTIBLE 1

#define TASK_BYTES 0x700
#define OFF_TIF_FLAGS 0x00
#define OFF_STATE     0x18
#define OFF_FLAGS     0x2c
#define OFF_TASK_WORKS 0x628
#define OFF_PI_LOCK   0x644

struct callback_head {
    struct callback_head *next;
    void (*func)(struct callback_head *);
};

enum task_work_notify_mode {
    TWA_NONE = 0,
    TWA_RESUME,
    TWA_SIGNAL,
    TWA_SIGNAL_NO_IPI,
    TWA_NMI_CURRENT,
};

/* ---- harness-controlled execution environment ------------------------ */

static unsigned char task_storage[TASK_BYTES] __attribute__((aligned(64)));

/* The objects read current_task through %gs; with user %gs base zero the
 * harness variable itself is the target. */
void *current_task = task_storage;
unsigned long this_cpu_off;

static uint64_t wake_up_state_calls;
static uint64_t kick_process_calls;
static uint64_t irq_work_queue_calls;
static void *irq_work_queue_last_arg;
static int wake_up_state_return;

/* Validation-only spinlock composition mirroring the lockref harness. */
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

void _raw_spin_lock_irq(uint32_t *lock)
{
    _raw_spin_lock(lock);
}

void _raw_spin_unlock_irq(uint32_t *lock)
{
    _raw_spin_unlock(lock);
}

int wake_up_state(void *task, unsigned int state)
{
    (void)task;
    (void)state;
    __atomic_add_fetch(&wake_up_state_calls, 1, __ATOMIC_RELAXED);
    return wake_up_state_return;
}

void kick_process(void *task)
{
    (void)task;
    __atomic_add_fetch(&kick_process_calls, 1, __ATOMIC_RELAXED);
}

bool irq_work_queue(void *work)
{
    irq_work_queue_last_arg = work;
    __atomic_add_fetch(&irq_work_queue_calls, 1, __ATOMIC_RELAXED);
    return true;
}

/* ---- implementation entry points -------------------------------------- */

extern int task_work_add_oracle(void *task, struct callback_head *work, int notify);
extern void task_work_run_oracle(void);
extern bool task_work_cancel_oracle(void *task, struct callback_head *cb);
extern struct callback_head *task_work_cancel_func_oracle(void *task, void *func);

extern int task_work_add(void *task, struct callback_head *work, int notify);
extern void task_work_run(void);
extern bool task_work_cancel(void *task, struct callback_head *cb);
extern struct callback_head *task_work_cancel_func(void *task, void *func);

struct implementation {
    const char *name;
    int (*add)(void *, struct callback_head *, int);
    void (*run)(void);
    bool (*cancel)(void *, struct callback_head *);
    struct callback_head *(*cancel_func)(void *, void *);
};

static const struct implementation implementations[] = {
    { "oracle", task_work_add_oracle, task_work_run_oracle,
      task_work_cancel_oracle, task_work_cancel_func_oracle },
    { "rust", task_work_add, task_work_run,
      task_work_cancel, task_work_cancel_func },
};

/* ---- harness state capture -------------------------------------------- */

static uint64_t checks;
static uint64_t failures;

static void note_failure(const char *what, const char *detail,
                         uint64_t oracle, uint64_t rust)
{
    if (failures < 40)
        fprintf(stderr, "task_work mismatch: %s %s oracle=0x%llx rust=0x%llx\n",
                what, detail, (unsigned long long)oracle, (unsigned long long)rust);
    failures++;
}

/* Callback bookkeeping: each work item records its invocation into a shared
 * ordered log. */
#define MAX_WORKS 8
#define MAX_EVENTS 256

struct work_item {
    struct callback_head head;
    int tag;
    int requeue_notify;   /* if >= 0, the callback re-adds requeue_target */
    struct work_item *requeue_target;
    const struct implementation *impl;
    int requeue_limit;
};

static int event_log[MAX_EVENTS];
static unsigned int event_count;
static struct work_item work_items[MAX_WORKS];

static void recording_callback(struct callback_head *head)
{
    struct work_item *item = (struct work_item *)head;  /* head is first member */

    if (event_count < MAX_EVENTS)
        event_log[event_count] = item->tag;
    event_count++;
    if (item->requeue_notify >= 0 && item->requeue_target &&
        item->requeue_target->requeue_limit > 0) {
        item->requeue_target->requeue_limit--;
        item->impl->add(task_storage, &item->requeue_target->head,
                        item->requeue_notify);
    }
}

static void reset_environment(void)
{
    memset(task_storage, 0, sizeof(task_storage));
    memset(work_items, 0, sizeof(work_items));
    for (int i = 0; i < MAX_WORKS; i++) {
        work_items[i].head.next = NULL;
        work_items[i].head.func = recording_callback;
        work_items[i].tag = i + 1;
        work_items[i].requeue_notify = -1;
        work_items[i].requeue_target = NULL;
        work_items[i].requeue_limit = 0;
    }
    event_count = 0;
    wake_up_state_calls = 0;
    kick_process_calls = 0;
    irq_work_queue_calls = 0;
    irq_work_queue_last_arg = NULL;
    wake_up_state_return = 0;
    raw_spin_lock_entries = 0;
}

static uint64_t tif_flags(void)
{
    uint64_t v;
    memcpy(&v, task_storage + OFF_TIF_FLAGS, sizeof(v));
    return v;
}

static uint32_t task_flags(void)
{
    uint32_t v;
    memcpy(&v, task_storage + OFF_FLAGS, sizeof(v));
    return v;
}

static void set_task_flags(uint32_t v)
{
    memcpy(task_storage + OFF_FLAGS, &v, sizeof(v));
}

static void *task_works_head(void)
{
    void *v;
    memcpy(&v, task_storage + OFF_TASK_WORKS, sizeof(v));
    return v;
}

/* Capture the chain of harness work-item tags starting at the task head. */
static uint64_t chain_signature(void)
{
    uint64_t sig = 1469598103934665603ULL;
    struct callback_head *node = task_works_head();
    unsigned int hops = 0;

    while (node && hops < 64) {
        int tag = -1;
        for (int i = 0; i < MAX_WORKS; i++) {
            if (node == &work_items[i].head) {
                tag = work_items[i].tag;
                break;
            }
        }
        sig ^= (uint64_t)(tag + 2);
        sig *= 1099511628211ULL;
        node = node->next;
        hops++;
    }
    sig ^= hops;
    sig *= 1099511628211ULL;
    return sig;
}

static uint64_t event_signature(void)
{
    uint64_t sig = 1469598103934665603ULL;
    unsigned int n = event_count < MAX_EVENTS ? event_count : MAX_EVENTS;

    for (unsigned int i = 0; i < n; i++) {
        sig ^= (uint64_t)(event_log[i] + 2);
        sig *= 1099511628211ULL;
    }
    sig ^= event_count;
    sig *= 1099511628211ULL;
    return sig;
}

struct snapshot {
    int add_ret;
    bool cancel_ret;
    void *cancel_func_ret;
    uint64_t chain;
    uint64_t events;
    uint64_t tif;
    uint64_t wake;
    uint64_t kick;
    uint64_t irqwork;
    unsigned int event_count;
    void *head;
};

static struct snapshot take_snapshot(void)
{
    struct snapshot s;
    s.add_ret = 0;
    s.cancel_ret = false;
    s.cancel_func_ret = NULL;
    s.chain = chain_signature();
    s.events = event_signature();
    s.tif = tif_flags();
    s.wake = wake_up_state_calls;
    s.kick = kick_process_calls;
    s.irqwork = irq_work_queue_calls;
    s.event_count = event_count;
    s.head = task_works_head();
    return s;
}

static void compare_snapshots(const char *scenario, const struct snapshot *oracle,
                              const struct snapshot *rust)
{
    checks++;
    if (oracle->add_ret != rust->add_ret)
        note_failure(scenario, "add-ret", oracle->add_ret, rust->add_ret);
    checks++;
    if (oracle->cancel_ret != rust->cancel_ret)
        note_failure(scenario, "cancel-ret", oracle->cancel_ret, rust->cancel_ret);
    checks++;
    if (oracle->cancel_func_ret != rust->cancel_func_ret)
        note_failure(scenario, "cancel-func-ret",
                     (uint64_t)oracle->cancel_func_ret, (uint64_t)rust->cancel_func_ret);
    checks++;
    if (oracle->chain != rust->chain)
        note_failure(scenario, "chain", oracle->chain, rust->chain);
    checks++;
    if (oracle->events != rust->events)
        note_failure(scenario, "events", oracle->events, rust->events);
    checks++;
    if (oracle->tif != rust->tif)
        note_failure(scenario, "tif-flags", oracle->tif, rust->tif);
    checks++;
    if (oracle->wake != rust->wake)
        note_failure(scenario, "wake-count", oracle->wake, rust->wake);
    checks++;
    if (oracle->kick != rust->kick)
        note_failure(scenario, "kick-count", oracle->kick, rust->kick);
    checks++;
    if (oracle->irqwork != rust->irqwork)
        note_failure(scenario, "irqwork-count", oracle->irqwork, rust->irqwork);
    checks++;
    /* Head equality is relational: both implementations must terminate the
     * chain identically — NULL for a drained or normal list, or the object's
     * own work_exited sentinel after exit processing.  The sentinel addresses
     * differ across objects, so compare NULL-ness only; the exited-state
     * scenario additionally verifies ESRCH behaviour which pins it down. */
    checks++;
    if ((oracle->head == NULL) != (rust->head == NULL))
        note_failure(scenario, "head-null", (uint64_t)oracle->head, (uint64_t)rust->head);
}

/* Run one scenario function against both implementations with a fresh
 * environment each time and compare the resulting snapshots bit-for-bit. */
typedef void (*scenario_fn)(const struct implementation *impl, struct snapshot *out);

static void run_scenario(const char *name, scenario_fn fn)
{
    struct snapshot snaps[2];

    for (int i = 0; i < 2; i++) {
        reset_environment();
        for (int w = 0; w < MAX_WORKS; w++)
            work_items[w].impl = &implementations[i];
        fn(&implementations[i], &snaps[i]);
        /* Counters captured inside the scenario via take_snapshot */
    }
    compare_snapshots(name, &snaps[0], &snaps[1]);
}

/* ---- scenarios --------------------------------------------------------- */

static void sc_add_each_mode(const struct implementation *impl, struct snapshot *out)
{
    int rets[5];
    /* TWA_NONE/TWA_RESUME/TWA_SIGNAL/TWA_SIGNAL_NO_IPI/TWA_NMI_CURRENT.
     * NMI_CURRENT requires task == current — it is, since the harness's only
     * task storage is current. */
    for (int mode = 0; mode <= 4; mode++)
        rets[mode] = impl->add(task_storage, &work_items[mode].head, mode);
    impl->run();
    /* Fold all returns into the snapshot through a simple checksum. */
    out->add_ret = rets[0] + rets[1] * 3 + rets[2] * 7 + rets[3] * 13 + rets[4] * 17;
    struct snapshot s = take_snapshot();
    *out = s;
    out->add_ret = rets[0] + rets[1] * 3 + rets[2] * 7 + rets[3] * 13 + rets[4] * 17;
}

static void sc_signal_wake_variants(const struct implementation *impl, struct snapshot *out)
{
    /* wake_up_state returning nonzero suppresses the kick for TWA_SIGNAL */
    wake_up_state_return = 1;
    int r1 = impl->add(task_storage, &work_items[0].head, TWA_SIGNAL);
    wake_up_state_return = 0;
    int r2 = impl->add(task_storage, &work_items[1].head, TWA_SIGNAL);
    /* second add: TIF bit already set — no wake/kick regardless */
    int r3 = impl->add(task_storage, &work_items[2].head, TWA_SIGNAL_NO_IPI);
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
    out->add_ret = r1 + r2 * 3 + r3 * 7;
}

static void sc_resume_kick_once(const struct implementation *impl, struct snapshot *out)
{
    /* First TWA_RESUME sets the bit and kicks; second must not kick again. */
    int r1 = impl->add(task_storage, &work_items[0].head, TWA_RESUME);
    int r2 = impl->add(task_storage, &work_items[1].head, TWA_RESUME);
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
    out->add_ret = r1 + r2 * 3;
}

static void sc_lifo_order(const struct implementation *impl, struct snapshot *out)
{
    for (int i = 0; i < 6; i++)
        impl->add(task_storage, &work_items[i].head, TWA_NONE);
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
}

static void sc_requeue_during_run(const struct implementation *impl, struct snapshot *out)
{
    /* work 0 re-queues work 1 (up to 3 times) while running: upstream
     * supports func() performing task_work_add; run loops until drained. */
    work_items[0].requeue_notify = TWA_NONE;
    work_items[0].requeue_target = &work_items[1];
    work_items[1].requeue_limit = 3;
    impl->add(task_storage, &work_items[0].head, TWA_NONE);
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
}

static void sc_cancel_positions(const struct implementation *impl, struct snapshot *out)
{
    bool results = false;
    /* Queue four entries: order head->3,2,1,0 (LIFO insertion) */
    for (int i = 0; i < 4; i++)
        impl->add(task_storage, &work_items[i].head, TWA_NONE);
    /* Cancel middle entry (work 1), then head entry (work 3), then absent. */
    results |= impl->cancel(task_storage, &work_items[1].head) ? 1 : 0;
    results |= impl->cancel(task_storage, &work_items[3].head) ? 2 : 0;
    results |= impl->cancel(task_storage, &work_items[7].head) ? 4 : 0;
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
    out->cancel_ret = results;
}

static void sc_cancel_func_match(const struct implementation *impl, struct snapshot *out)
{
    for (int i = 0; i < 4; i++)
        impl->add(task_storage, &work_items[i].head, TWA_NONE);
    void *found = impl->cancel_func(task_storage, (void *)recording_callback);
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
    out->cancel_func_ret = found;
}

static void sc_cancel_empty(const struct implementation *impl, struct snapshot *out)
{
    bool r1 = impl->cancel(task_storage, &work_items[0].head);
    void *found = impl->cancel_func(task_storage, (void *)recording_callback);
    struct snapshot s = take_snapshot();
    *out = s;
    out->cancel_ret = r1;
    out->cancel_func_ret = found;
}

static void sc_exiting_run(const struct implementation *impl, struct snapshot *out)
{
    /* PF_EXITING set: run drains existing works then installs the work_exited
     * sentinel; subsequent adds must fail with -ESRCH (-3). */
    impl->add(task_storage, &work_items[0].head, TWA_NONE);
    impl->add(task_storage, &work_items[1].head, TWA_NONE);
    set_task_flags(task_flags() | PF_EXITING_MASK);
    impl->run();
    int r_after = impl->add(task_storage, &work_items[2].head, TWA_NONE);
    /* The sentinel persists and adds keep failing.  Upstream never runs
     * task_work_run() again after the sentinel is installed — the task is
     * exiting — so the harness must not either. */
    int r_after2 = impl->add(task_storage, &work_items[3].head, TWA_NONE);
    struct snapshot s = take_snapshot();
    *out = s;
    out->add_ret = r_after + r_after2 * 3;
}

static void sc_exiting_empty(const struct implementation *impl, struct snapshot *out)
{
    /* Exiting with an empty list: run installs the sentinel immediately. */
    set_task_flags(task_flags() | PF_EXITING_MASK);
    impl->run();
    int r = impl->add(task_storage, &work_items[0].head, TWA_NONE);
    struct snapshot s = take_snapshot();
    *out = s;
    out->add_ret = r;
}

static void sc_nmi_current_wrong_task(const struct implementation *impl, struct snapshot *out)
{
    /* TWA_NMI_CURRENT with task != current returns -EINVAL (-22) and does
     * not queue.  The harness only has one task storage, so use a second
     * buffer as the non-current task. */
    static unsigned char other_task[TASK_BYTES] __attribute__((aligned(64)));
    memset(other_task, 0, sizeof(other_task));
    int r = impl->add(other_task, &work_items[0].head, TWA_NMI_CURRENT);
    struct snapshot s = take_snapshot();
    *out = s;
    out->add_ret = r;
}

static void sc_nmi_current_self(const struct implementation *impl, struct snapshot *out)
{
    int r = impl->add(task_storage, &work_items[0].head, TWA_NMI_CURRENT);
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
    out->add_ret = r;
}

static void sc_run_empty(const struct implementation *impl, struct snapshot *out)
{
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
}

static void sc_mixed_cancel_run(const struct implementation *impl, struct snapshot *out)
{
    /* Interleave adds and cancels then drain. */
    impl->add(task_storage, &work_items[0].head, TWA_NONE);
    impl->add(task_storage, &work_items[1].head, TWA_NONE);
    impl->add(task_storage, &work_items[2].head, TWA_NONE);
    bool c1 = impl->cancel(task_storage, &work_items[2].head);
    impl->add(task_storage, &work_items[3].head, TWA_NONE);
    bool c2 = impl->cancel(task_storage, &work_items[0].head);
    impl->run();
    struct snapshot s = take_snapshot();
    *out = s;
    out->cancel_ret = (c1 ? 1 : 0) | (c2 ? 2 : 0);
}

int main(void)
{
    run_scenario("add-each-mode", sc_add_each_mode);
    run_scenario("signal-wake-variants", sc_signal_wake_variants);
    run_scenario("resume-kick-once", sc_resume_kick_once);
    run_scenario("lifo-order", sc_lifo_order);
    run_scenario("requeue-during-run", sc_requeue_during_run);
    run_scenario("cancel-positions", sc_cancel_positions);
    run_scenario("cancel-func-match", sc_cancel_func_match);
    run_scenario("cancel-empty", sc_cancel_empty);
    run_scenario("exiting-run", sc_exiting_run);
    run_scenario("exiting-empty", sc_exiting_empty);
    run_scenario("nmi-current-wrong-task", sc_nmi_current_wrong_task);
    run_scenario("nmi-current-self", sc_nmi_current_self);
    run_scenario("run-empty", sc_run_empty);
    run_scenario("mixed-cancel-run", sc_mixed_cancel_run);

    fprintf(stderr, "task_work differential: %llu checks, %llu failures\n",
            (unsigned long long)checks, (unsigned long long)failures);
    if (failures) {
        fprintf(stderr, "FAIL\n");
        return 1;
    }
    fprintf(stderr, "PASS\n");
    return 0;
}
